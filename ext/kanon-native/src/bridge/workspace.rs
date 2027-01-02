//! `KanonWorkspace` native class wrapping Kanon's SQLite domain facade,
//! reactive revision/clock signals, blocking-offloaded backup/import/export
//! operations, and single-editor lock coordination.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use nsh_core::element::{Instance, Signal, blocking};
use nsh_core::prelude::*;

use crate::clock::workspace_clock;
use crate::domain::{
    Clock, FixedClock, KnowledgeBasePatch, LocalDateTime, Workspace, WorkspaceError,
};
use crate::text_import::{portable_markdown, read_text};

use super::dto::{
    BackupInspectionDto, BookStatsDto, CatalogEntryDto, CatalogNodeDto, ClockSnapshotDto,
    ConflictResolutionDto, CustomTemplateDto, DocumentAssetMetaDto, DocumentBacklinkDto,
    DocumentDto, DocumentReferenceDto, DocumentRevisionDto, EditorLockInfoDto,
    EditorLockOutcomeDto, FavoriteEntryDto, FlushAllResultDto, GlobalSearchResultDto,
    KnowledgeBaseDto, KnowledgeBasePatchDto, LeaveTabCheckDto, MilestoneDto, NewTaskDto,
    PriorityDto, ProjectBindingDto, ProjectDocsTargetDto, ProjectDto, ProjectPatchDto,
    PromotionDto, QuickNoteDto, QuickNoteRowDto, RecentDocumentDto, RecentScopeDto, SearchHitDto,
    SubtaskDto, TagDto, TagUsageDto, TaskAggregateDto, TaskDto, TaskGroupsDto, TaskPatchDto,
    TaskQueryDto, WorkspaceStatusDto, parse_date, parse_datetime,
};
use super::registry::{
    format_workspace_error, register_workspace, unregister_workspace, with_workspace,
    with_workspace_mut,
};

/// Instance-scoped local-first SQLite workspace exported to TSX.
///
/// Each live instance registers under a unique numeric `id` so Rust components
/// (such as `DocumentCanvas`) can share the active workspace without hidden
/// global singletons. Disposing the instance removes it from the registry and
/// frees its SQLite connection and reactive signal root.
#[class]
pub struct KanonWorkspace {
    id: u32,
    db_path: Option<String>,
}

impl Drop for KanonWorkspace {
    fn drop(&mut self) {
        unregister_workspace(self.id);
    }
}

#[class]
impl KanonWorkspace {
    /// Opens a disk or in-memory SQLite workspace.
    ///
    /// Pass `path = null` to open an isolated in-memory workspace. Pass
    /// `fixedNow = "YYYY-MM-DD HH:MM"` for a deterministic floating local clock.
    /// Foreign, unknown, and newer-format database files fail with a typed error
    /// prefix without altering the file on disk.
    pub fn open(path: Option<String>, fixed_now: Option<String>) -> Result<Self, String> {
        let resolved = resolve_clock(fixed_now.as_deref())?;
        let workspace = match path.as_deref() {
            Some(file_path) => Workspace::open(Path::new(file_path), resolved.clock.clone()),
            None => Workspace::open_in_memory_with_clock(resolved.clock.clone()),
        }
        .map_err(format_workspace_error)?;
        let db_path = workspace.db_path();
        let id = register_workspace(
            workspace,
            resolved.clock,
            resolved.fixed_clock,
            resolved.is_manual,
        );
        Ok(Self { id, db_path })
    }

    /// Opens an isolated in-memory SQLite workspace with an optional fixed clock.
    pub fn open_in_memory(fixed_now: Option<String>) -> Result<Self, String> {
        Self::open(None, fixed_now)
    }

    /// Unique numeric registry ID identifying this live workspace instance.
    #[getter]
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Absolute SQLite database path on disk, or `null` for an in-memory workspace.
    #[getter]
    pub fn db_path(&self) -> Option<String> {
        self.db_path.clone()
    }

    // -----------------------------------------------------------------
    // Reactive signals (async because NSH #[class] runs Signal bridging
    // inside the reactive runtime on the engine thread)
    // -----------------------------------------------------------------

    /// Returns a read-only tracked accessor that increments on every domain write mutation.
    ///
    /// # Rust
    ///
    /// `nsh-macros 0.12.0` disallows `cx: &mut ModuleCx` on `#[class]` members;
    /// an `async` method runs inside Rust's reactive runtime and yields the exact
    /// same `Promise<Accessor<number>>` contract to TSX.
    pub async fn revision(this: Instance<Self>) -> Result<Signal<u64>, String> {
        let id = this.with(|ws| ws.id);
        with_workspace_mut(id, |entry| entry.ensure_reactive().revision)
    }

    /// Returns a read-only tracked accessor that increments when workspace
    /// preferences change, decoupled from domain entity mutations.
    ///
    /// # Rust
    ///
    /// Runs asynchronously inside Rust's reactive runtime because `#[class]`
    /// members cannot take `ModuleCx`.
    pub async fn preferences_revision(this: Instance<Self>) -> Result<Signal<u64>, String> {
        let id = this.with(|ws| ws.id);
        with_workspace_mut(id, |entry| entry.ensure_reactive().preferences_revision)
    }

    /// Returns a read-only tracked accessor exposing the floating local clock snapshot.
    ///
    /// # Rust
    ///
    /// Runs asynchronously inside Rust's reactive runtime because `#[class]`
    /// members cannot take `ModuleCx`.
    pub async fn clock_now(this: Instance<Self>) -> Result<Signal<ClockSnapshotDto>, String> {
        let id = this.with(|ws| ws.id);
        with_workspace_mut(id, |entry| {
            let clock_sig = entry.ensure_reactive().clock;
            entry.sync_clock_signal();
            clock_sig
        })
    }

    /// Returns a read-only tracked accessor that increments on editor lock/draft changes.
    ///
    /// # Rust
    ///
    /// Runs asynchronously inside Rust's reactive runtime because `#[class]`
    /// members cannot take `ModuleCx`.
    pub async fn editor_revision(this: Instance<Self>) -> Result<Signal<u64>, String> {
        let id = this.with(|ws| ws.id);
        with_workspace_mut(id, |entry| entry.ensure_reactive().editor_revision)
    }

    // -----------------------------------------------------------------
    // Clock & status
    // -----------------------------------------------------------------

    /// Returns the current floating local clock snapshot.
    pub fn clock_snapshot(&self) -> Result<ClockSnapshotDto, String> {
        with_workspace(self.id, |entry| entry.clock_snapshot())
    }

    /// Refreshes the reactive `clockNow` signal from the underlying host or system clock.
    pub fn refresh_clock(&self) -> Result<ClockSnapshotDto, String> {
        with_workspace(self.id, |entry| entry.sync_clock_signal())
    }

    /// Advances a fixed test clock to `datetime` (`YYYY-MM-DD HH:MM`) and notifies listeners.
    pub fn advance_clock(&self, datetime: String) -> Result<ClockSnapshotDto, String> {
        let target = parse_datetime(&datetime)?;
        with_workspace(self.id, |entry| {
            let fixed = entry.fixed_clock.as_ref().ok_or_else(|| {
                "[InvalidOperation] advanceClock requires a workspace opened with fixedNow"
                    .to_owned()
            })?;
            fixed.advance_to(target);
            Ok(entry.sync_clock_signal())
        })?
    }

    /// Returns live (non-trashed) top-level object counts.
    pub fn workspace_status(&self) -> Result<WorkspaceStatusDto, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .workspace_status()
                .map(Into::into)
                .map_err(format_workspace_error)
        })?
    }

    // -----------------------------------------------------------------
    // Tasks & subtasks
    // -----------------------------------------------------------------

    /// Creates a new Task and returns its full aggregate.
    pub fn create_task(&mut self, input: NewTaskDto) -> Result<TaskAggregateDto, String> {
        let new_task = input.try_into_domain()?;
        with_workspace_mut(self.id, |entry| {
            let created = entry
                .workspace
                .create_task(&new_task)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(created.into())
        })?
    }

    /// Loads one Task aggregate by ID, or `null` if missing.
    pub fn task(&self, task_id: i64) -> Result<Option<TaskAggregateDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .task(task_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Lists live Tasks scheduled on `date` (`YYYY-MM-DD`).
    pub fn tasks_for_date(&self, date: String) -> Result<Vec<TaskAggregateDto>, String> {
        let parsed = parse_date(&date)?;
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .tasks_for_date(parsed)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Applies a partial patch to an existing Task.
    pub fn update_task(&mut self, task_id: i64, patch: TaskPatchDto) -> Result<TaskDto, String> {
        let domain_patch = patch.try_into_domain()?;
        with_workspace_mut(self.id, |entry| {
            let updated = entry
                .workspace
                .update_task(task_id, &domain_patch)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(updated.into())
        })?
    }

    /// Toggles a Task's completion circle strictly between `done` and `todo`.
    pub fn toggle_task_circle(&mut self, task_id: i64) -> Result<TaskDto, String> {
        with_workspace_mut(self.id, |entry| {
            let updated = entry
                .workspace
                .toggle_task_circle(task_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(updated.into())
        })?
    }

    /// Returns the count of active carryover Tasks scheduled before today.
    pub fn carryover_count(&self) -> Result<u64, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .carryover_count()
                .map(|n| n as u64)
                .map_err(format_workspace_error)
        })?
    }

    /// Returns the IDs of active carryover Tasks scheduled before `date` (`YYYY-MM-DD`).
    pub fn carryover_task_ids(&self, before_date: Option<String>) -> Result<Vec<i64>, String> {
        let parsed = match before_date.as_deref() {
            Some(s) => Some(parse_date(s)?),
            None => None,
        };
        with_workspace(self.id, |entry| {
            let date = parsed.unwrap_or_else(|| entry.workspace.today());
            entry
                .workspace
                .carryover_task_ids_before(date)
                .map_err(format_workspace_error)
        })?
    }

    /// Moves all overdue scheduled Tasks to today (clearing `scheduledTime`, keeping Due fields).
    pub fn carryover(&mut self) -> Result<u64, String> {
        with_workspace_mut(self.id, |entry| {
            let moved = entry
                .workspace
                .carryover()
                .map_err(format_workspace_error)?;
            if moved > 0 {
                entry.bump_revision();
            }
            Ok(moved as u64)
        })?
    }

    /// Lists all active Inbox Tasks (no Project, no Scheduled Date, no Due Date).
    pub fn inbox_tasks(&self) -> Result<Vec<TaskAggregateDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .inbox_tasks()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Returns the count of active Inbox Tasks.
    pub fn inbox_count(&self) -> Result<u64, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .inbox_count()
                .map(|n| n as u64)
                .map_err(format_workspace_error)
        })?
    }

    /// Lists active upcoming Tasks scheduled after today.
    pub fn upcoming_tasks(&self) -> Result<Vec<TaskAggregateDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .upcoming_tasks()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Returns mutually exclusive Task groups, optionally filtered and sorted.
    pub fn task_groups(&self, query: Option<TaskQueryDto>) -> Result<TaskGroupsDto, String> {
        with_workspace(self.id, |entry| {
            let groups = entry
                .workspace
                .task_groups()
                .map_err(format_workspace_error)?;
            let out = match query {
                Some(q) => {
                    let (filter, sort) = q.into_domain();
                    groups.filtered(&filter).sorted(sort)
                }
                None => groups,
            };
            Ok(out.into())
        })?
    }

    /// Lists live Tasks belonging to a Project.
    pub fn project_tasks(&self, project_id: i64) -> Result<Vec<TaskAggregateDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .project_tasks(project_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Adds a subtask to a Task.
    pub fn add_subtask(&mut self, task_id: i64, title: String) -> Result<SubtaskDto, String> {
        with_workspace_mut(self.id, |entry| {
            let created = entry
                .workspace
                .add_subtask(task_id, &title)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(created.into())
        })?
    }

    /// Sets a subtask's checked state.
    pub fn set_subtask_done(&mut self, subtask_id: i64, done: bool) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_subtask_done(subtask_id, done)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Deletes a subtask by ID.
    pub fn remove_subtask(&mut self, subtask_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .remove_subtask(subtask_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Moves a Task to Trash.
    pub fn move_task_to_trash(&mut self, task_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .move_task_to_trash(task_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Restores a trashed Task.
    pub fn restore_task(&mut self, task_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .restore_task(task_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Permanently deletes a Task from Trash.
    pub fn delete_task_permanent(&mut self, task_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_task_permanent(task_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Lists all Tasks currently in Trash.
    pub fn trashed_tasks(&self) -> Result<Vec<TaskAggregateDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .trashed_tasks()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    // -----------------------------------------------------------------
    // Projects & milestones
    // -----------------------------------------------------------------

    /// Creates a new Project with an explicit Knowledge Base binding mode.
    pub fn create_project_with_binding(
        &mut self,
        name: String,
        color: String,
        emoji: String,
        binding: ProjectBindingDto,
    ) -> Result<ProjectDto, String> {
        with_workspace_mut(self.id, |entry| {
            let project = entry
                .workspace
                .create_project_with_binding(&name, &color, &emoji, binding.into())
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(project.into())
        })?
    }

    /// Creates a new Project with optional direct book/node identifiers.
    pub fn create_project(
        &mut self,
        name: String,
        color: String,
        emoji: String,
        linked_book_id: Option<i64>,
        linked_group_node_id: Option<i64>,
    ) -> Result<ProjectDto, String> {
        with_workspace_mut(self.id, |entry| {
            let project = entry
                .workspace
                .create_project(&name, &color, &emoji, linked_book_id, linked_group_node_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(project.into())
        })?
    }

    /// Lists all live Projects.
    pub fn projects(&self) -> Result<Vec<ProjectDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .projects()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Fetches a Project by ID regardless of trash state, or `null` if missing.
    pub fn project(&self, project_id: i64) -> Result<Option<ProjectDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .project(project_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Applies a partial update to an existing Project.
    pub fn update_project(
        &mut self,
        project_id: i64,
        patch: ProjectPatchDto,
    ) -> Result<ProjectDto, String> {
        with_workspace_mut(self.id, |entry| {
            let updated = entry
                .workspace
                .update_project(project_id, &patch.into_domain())
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(updated.into())
        })?
    }

    /// Atomically creates and binds a new same-named Knowledge Base to a Project.
    pub fn bind_new_book(&mut self, project_id: i64) -> Result<ProjectDto, String> {
        with_workspace_mut(self.id, |entry| {
            let updated = entry
                .workspace
                .bind_new_book(project_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(updated.into())
        })?
    }

    /// Returns the number of live Documents accessible under a Project's binding.
    pub fn project_document_count(&self, project_id: i64) -> Result<u64, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .project_document_count(project_id)
                .map(|n| n as u64)
                .map_err(format_workspace_error)
        })?
    }

    /// Resolves a Project's linked Document target, or `null` if unbound.
    pub fn project_document_target(
        &self,
        project_id: i64,
    ) -> Result<Option<ProjectDocsTargetDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .project_document_target(project_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Creates a new Document inside a bound Project's Knowledge Base target.
    pub fn create_document_for_project(
        &mut self,
        project_id: i64,
        title: String,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .create_document_for_project(project_id, &title)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc.into())
        })?
    }

    /// Moves a Project to Trash while preserving its Tasks.
    pub fn trash_project(&mut self, project_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .trash_project(project_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Restores a trashed Project.
    pub fn restore_project(&mut self, project_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .restore_project(project_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Permanently deletes a Project from Trash (detaching Tasks and deleting Milestones).
    pub fn delete_project_permanent(&mut self, project_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_project_permanent(project_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Lists all Projects currently in Trash.
    pub fn trashed_projects(&self) -> Result<Vec<ProjectDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .trashed_projects()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Returns whether a Project is starred in Favorites.
    pub fn project_is_favorite(&self, project_id: i64) -> Result<bool, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .project_is_favorite(project_id)
                .map_err(format_workspace_error)
        })?
    }

    /// Stars or unstars a Project in Favorites.
    pub fn set_project_favorite(&mut self, project_id: i64, favorited: bool) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_project_favorite(project_id, favorited)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Creates a Milestone inside a Project.
    pub fn create_milestone(
        &mut self,
        project_id: i64,
        title: String,
        target_date: Option<String>,
    ) -> Result<MilestoneDto, String> {
        let parsed = target_date.as_deref().map(parse_date).transpose()?;
        with_workspace_mut(self.id, |entry| {
            let milestone = entry
                .workspace
                .create_milestone(project_id, &title, parsed)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(milestone.into())
        })?
    }

    /// Updates a Milestone's title and optional target date (`YYYY-MM-DD`).
    pub fn update_milestone(
        &mut self,
        milestone_id: i64,
        title: String,
        target_date: Option<String>,
    ) -> Result<(), String> {
        let parsed = target_date.as_deref().map(parse_date).transpose()?;
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .update_milestone(milestone_id, &title, parsed)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Lists all Milestones belonging to a Project.
    pub fn milestones(&self, project_id: i64) -> Result<Vec<MilestoneDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .milestones(project_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Deletes a Milestone while leaving assigned Tasks intact.
    pub fn delete_milestone(&mut self, milestone_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_milestone(milestone_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    // -----------------------------------------------------------------
    // Knowledge Bases & Catalog Nodes
    // -----------------------------------------------------------------

    /// Creates a new Knowledge Base.
    pub fn create_knowledge_base(&mut self, name: String) -> Result<KnowledgeBaseDto, String> {
        with_workspace_mut(self.id, |entry| {
            let book = entry
                .workspace
                .create_knowledge_base(&name)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(book.into())
        })?
    }

    /// Lists all live Knowledge Bases (favorites first).
    pub fn knowledge_bases(&self) -> Result<Vec<KnowledgeBaseDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .knowledge_bases()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Loads a Knowledge Base by ID regardless of trash state, or `null`.
    pub fn knowledge_base(&self, book_id: i64) -> Result<Option<KnowledgeBaseDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .knowledge_base(book_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Updates a Knowledge Base's metadata fields.
    pub fn update_knowledge_base(
        &mut self,
        book_id: i64,
        patch: KnowledgeBasePatchDto,
    ) -> Result<KnowledgeBaseDto, String> {
        let domain_patch = KnowledgeBasePatch {
            name: patch.name,
            description: patch.description,
            icon: patch.icon,
            color: patch.color,
            group_name: patch.group_name,
        };
        with_workspace_mut(self.id, |entry| {
            let updated = entry
                .workspace
                .update_knowledge_base(book_id, &domain_patch)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(updated.into())
        })?
    }

    /// Stars or unstars a Knowledge Base.
    pub fn set_knowledge_base_favorite(
        &mut self,
        book_id: i64,
        favorited: bool,
    ) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_knowledge_base_favorite(book_id, favorited)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Returns live document and word count statistics for a Knowledge Base.
    pub fn book_stats(&self, book_id: i64) -> Result<BookStatsDto, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .book_stats(book_id)
                .map(Into::into)
                .map_err(format_workspace_error)
        })?
    }

    /// Moves a Knowledge Base and its Catalog/Documents atomically to Trash.
    pub fn trash_knowledge_base(&mut self, book_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .trash_knowledge_base(book_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Restores a trashed Knowledge Base and its subtree.
    pub fn restore_knowledge_base(&mut self, book_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .restore_knowledge_base(book_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Permanently deletes a Knowledge Base from Trash.
    pub fn delete_knowledge_base_permanent(&mut self, book_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_knowledge_base_permanent(book_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Lists all Knowledge Bases currently in Trash.
    pub fn trashed_knowledge_bases(&self) -> Result<Vec<KnowledgeBaseDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .trashed_knowledge_bases()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Creates a grouping Catalog Node at the top of the target level.
    pub fn create_catalog_node(
        &mut self,
        book_id: i64,
        parent_id: Option<i64>,
        title: String,
    ) -> Result<CatalogNodeDto, String> {
        with_workspace_mut(self.id, |entry| {
            let node = entry
                .workspace
                .create_catalog_node(book_id, parent_id, &title)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(node.into())
        })?
    }

    /// Returns the Catalog Node attached to a Document, or `null`.
    pub fn catalog_node_of_document(
        &self,
        document_id: i64,
    ) -> Result<Option<CatalogNodeDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .catalog_node_of_document(document_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Returns a Catalog Node by ID, or `null`.
    pub fn catalog_node(&self, node_id: i64) -> Result<Option<CatalogNodeDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .catalog_node(node_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Returns the pre-order flattened Catalog outline for a Knowledge Base.
    pub fn catalog_outline(&self, book_id: i64) -> Result<Vec<CatalogEntryDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .catalog_outline(book_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Sets the expanded state of one Catalog Node.
    pub fn set_catalog_node_expanded(
        &mut self,
        node_id: i64,
        expanded: bool,
    ) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_catalog_node_expanded(node_id, expanded)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Pins or unpins one live Catalog Node so pinned siblings appear first.
    pub fn set_catalog_node_pinned(&mut self, node_id: i64, pinned: bool) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_catalog_node_pinned(node_id, pinned)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Duplicates a live Document (title, body, tags, assets, references) in the same parent.
    pub fn duplicate_document(&mut self, document_id: i64) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let copy = entry
                .workspace
                .duplicate_document(document_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(copy.into())
        })?
    }

    /// Moves a live Document and its catalog subtree to the top of another live Knowledge Base.
    ///
    /// Rejects the move if the Document or any descendant currently holds an active editor lock.
    pub fn move_document_to_book(
        &mut self,
        document_id: i64,
        target_book_id: i64,
    ) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            let subtree_docs = entry
                .workspace
                .catalog_subtree_document_ids(document_id)
                .map_err(format_workspace_error)?;
            if entry
                .drafts
                .iter()
                .any(|d| subtree_docs.contains(&d.document_id))
            {
                return Err("[InvalidOperation] 请先完成此文档及其子文档的编辑后再移动".to_owned());
            }
            entry
                .workspace
                .move_document_to_book(document_id, target_book_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Expands or collapses every Catalog Node in a Knowledge Base.
    pub fn set_catalog_expanded_all(&mut self, book_id: i64, expanded: bool) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_catalog_expanded_all(book_id, expanded)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Returns whether a Catalog Node is currently in Trash.
    pub fn catalog_node_is_trashed(&self, node_id: i64) -> Result<bool, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .catalog_node_is_trashed(node_id)
                .map_err(format_workspace_error)
        })?
    }

    /// Renames a Catalog Node (updating the attached Document title when present).
    pub fn rename_catalog_node(&mut self, node_id: i64, title: String) -> Result<bool, String> {
        with_workspace_mut(self.id, |entry| {
            let changed = entry
                .workspace
                .rename_catalog_node(node_id, &title)
                .map_err(format_workspace_error)?;
            if changed {
                entry.bump_revision();
            }
            Ok(changed)
        })?
    }

    /// Moves a Catalog Node under `newParentId` at sibling `index`, rejecting cycles and cross-book moves.
    pub fn move_catalog_node(
        &mut self,
        node_id: i64,
        new_parent_id: Option<i64>,
        index: u32,
    ) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .move_catalog_node(node_id, new_parent_id, index as usize)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Moves a Catalog Node subtree and attached Documents to Trash.
    pub fn trash_catalog_node(&mut self, node_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .trash_catalog_node(node_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Restores a trashed Catalog Node (detaching to root if its parent remains trashed).
    pub fn restore_catalog_node(&mut self, node_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .restore_catalog_node(node_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Permanently deletes a trashed Catalog Node.
    pub fn delete_catalog_node_permanent(&mut self, node_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_catalog_node_permanent(node_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Lists trashed Catalog Nodes in one Knowledge Base.
    pub fn trashed_catalog_nodes(&self, book_id: i64) -> Result<Vec<CatalogNodeDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .trashed_catalog_nodes(book_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists trashed Catalog Nodes across all Knowledge Bases.
    pub fn trashed_catalog_nodes_all(&self) -> Result<Vec<CatalogNodeDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .trashed_catalog_nodes_all()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    // -----------------------------------------------------------------
    // Documents, References, Checklist Promotion & Revisions
    // -----------------------------------------------------------------

    /// Creates a new empty Document in a Knowledge Base.
    pub fn create_document(
        &mut self,
        book_id: i64,
        parent_node_id: Option<i64>,
        title: String,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .create_document(book_id, parent_node_id, &title)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc.into())
        })?
    }

    /// Creates a new Document pre-populated with a Markdown body.
    pub fn create_document_with_body(
        &mut self,
        book_id: i64,
        parent_node_id: Option<i64>,
        title: String,
        body: String,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .create_document_with_body(book_id, parent_node_id, &title, &body)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc.into())
        })?
    }

    /// Loads a Document by ID, or `null` if missing.
    pub fn document(&self, document_id: i64) -> Result<Option<DocumentDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .document(document_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Unconditionally saves a Document's title and body, bumping its version.
    pub fn save_document(
        &mut self,
        document_id: i64,
        title: String,
        body: String,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .save_document(document_id, &title, &body)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc.into())
        })?
    }

    /// Saves a Document body with optional optimistic-locking version check.
    pub fn update_document_body(
        &mut self,
        document_id: i64,
        title: String,
        body: String,
        base_version: Option<i64>,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .update_document_body(document_id, &title, &body, base_version)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc.into())
        })?
    }

    /// Saves a Document body and reconciles its reference index atomically.
    pub fn update_document_body_and_references(
        &mut self,
        document_id: i64,
        title: String,
        body: String,
        base_version: Option<i64>,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .update_document_body_and_references(document_id, &title, &body, base_version)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc.into())
        })?
    }

    /// Toggles a Checklist Item in reading mode (body-only update; never creates Tasks).
    pub fn toggle_reading_checklist(
        &mut self,
        document_id: i64,
        new_body: String,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .document(document_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] document {document_id} not found"))?;
            let updated = entry
                .workspace
                .update_document_body(document_id, &doc.title, &new_body, None)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(updated.into())
        })?
    }

    /// Indexes an explicit Document reference row.
    pub fn add_document_reference(
        &mut self,
        document_id: i64,
        ref_type: String,
        target_kind: String,
        target_id: Option<i64>,
        target_label: String,
        position: i64,
    ) -> Result<DocumentReferenceDto, String> {
        with_workspace_mut(self.id, |entry| {
            let reference = entry
                .workspace
                .add_document_reference(
                    document_id,
                    &ref_type,
                    &target_kind,
                    target_id,
                    &target_label,
                    position,
                )
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(reference.into())
        })?
    }

    /// Lists all indexed references originating inside a Document.
    pub fn document_references(
        &self,
        document_id: i64,
    ) -> Result<Vec<DocumentReferenceDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .document_references(document_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists all backlinks referencing a target entity.
    pub fn documents_referencing(
        &self,
        target_kind: String,
        target_id: i64,
    ) -> Result<Vec<DocumentBacklinkDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .documents_referencing(&target_kind, target_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists Documents containing a Linked Task Card for `taskId`.
    pub fn task_card_documents(
        &self,
        task_id: i64,
        limit: Option<i64>,
    ) -> Result<Vec<SearchHitDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .task_card_documents(task_id, limit)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Atomically promotes a Document Checklist Item into a Task and replaces `@task(0)`.
    pub fn promote_checklist_item(
        &mut self,
        document_id: i64,
        base_version: Option<i64>,
        editor_body: String,
        title: String,
        project_id: Option<i64>,
    ) -> Result<PromotionDto, String> {
        with_workspace_mut(self.id, |entry| {
            let promotion = entry
                .workspace
                .promote_checklist_item(document_id, base_version, &editor_body, &title, project_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(promotion.into())
        })?
    }

    /// Records a visit to a Document for the Start page's recently-viewed list.
    pub fn record_document_visit(&mut self, document_id: i64) -> Result<bool, String> {
        with_workspace_mut(self.id, |entry| {
            let changed = entry
                .workspace
                .record_document_visit(document_id)
                .map_err(format_workspace_error)?;
            if changed {
                entry.bump_revision();
            }
            Ok(changed)
        })?
    }

    /// Lists recent Documents scoped to `edited`, `viewed`, or `favorites`.
    pub fn recent_documents(
        &self,
        book_id: Option<i64>,
        scope: RecentScopeDto,
        limit: u32,
    ) -> Result<Vec<RecentDocumentDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .recent_documents(book_id, scope.into(), limit as usize)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Saves a snapshot revision of a Document.
    pub fn save_document_revision(
        &mut self,
        document_id: i64,
        name: Option<String>,
    ) -> Result<DocumentRevisionDto, String> {
        with_workspace_mut(self.id, |entry| {
            let rev = entry
                .workspace
                .save_document_revision(document_id, name.as_deref())
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(rev.into())
        })?
    }

    /// Lists saved revisions for a Document, newest first.
    pub fn document_revisions(&self, document_id: i64) -> Result<Vec<DocumentRevisionDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .document_revisions(document_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Loads a single Document revision by ID, or `null`.
    pub fn document_revision(
        &self,
        revision_id: i64,
    ) -> Result<Option<DocumentRevisionDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .document_revision(revision_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Deletes one saved Document revision by ID.
    pub fn delete_document_revision(&mut self, revision_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_document_revision(revision_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Archives the current Document state and restores the specified revision without touching Tasks.
    pub fn restore_document_revision(&mut self, revision_id: i64) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            let revision = entry
                .workspace
                .document_revision(revision_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] revision {revision_id} not found"))?;
            entry
                .workspace
                .save_document_revision(revision.document_id, None)
                .map_err(format_workspace_error)?;
            let restored = entry
                .workspace
                .restore_document_revision(revision_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(restored.into())
        })?
    }

    /// Returns whether a Document is starred in Favorites.
    pub fn document_is_favorite(&self, document_id: i64) -> Result<bool, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .document_is_favorite(document_id)
                .map_err(format_workspace_error)
        })?
    }

    /// Stars or unstars a Document without touching `updatedAt`.
    pub fn set_document_favorite(
        &mut self,
        document_id: i64,
        favorited: bool,
    ) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_document_favorite(document_id, favorited)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    // -----------------------------------------------------------------
    // Quick Notes
    // -----------------------------------------------------------------

    /// Creates a bare Quick Note without tags.
    pub fn create_quick_note(&mut self, content: String) -> Result<QuickNoteDto, String> {
        with_workspace_mut(self.id, |entry| {
            let note = entry
                .workspace
                .create_quick_note(&content)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(note.into())
        })?
    }

    /// Lists active non-archived Quick Notes (pinned first, newest first).
    pub fn quick_notes(&self) -> Result<Vec<QuickNoteRowDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .quick_notes()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists up to `limit` most recent active Quick Notes.
    pub fn recent_quick_notes(&self, limit: u32) -> Result<Vec<QuickNoteRowDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .recent_quick_notes(limit)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists archived Quick Notes.
    pub fn archived_quick_notes(&self) -> Result<Vec<QuickNoteRowDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .archived_quick_notes()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Loads a Quick Note by ID regardless of trash state, or `null`.
    pub fn quick_note(&self, note_id: i64) -> Result<Option<QuickNoteRowDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .quick_note(note_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Loads a live Quick Note (including archived, excluding Trash), or `null`.
    pub fn live_quick_note(&self, note_id: i64) -> Result<Option<QuickNoteRowDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .live_quick_note(note_id)
                .map(|opt| opt.map(Into::into))
                .map_err(format_workspace_error)
        })?
    }

    /// Publishes a new Quick Note with attached tag names.
    pub fn publish_quick_note(
        &mut self,
        content: String,
        tags: Vec<String>,
    ) -> Result<QuickNoteRowDto, String> {
        with_workspace_mut(self.id, |entry| {
            let note = entry
                .workspace
                .publish_quick_note(&content, &tags)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(note.into())
        })?
    }

    /// Updates an active non-archived Quick Note's content and tags.
    pub fn update_quick_note(
        &mut self,
        note_id: i64,
        content: String,
        tags: Vec<String>,
    ) -> Result<QuickNoteRowDto, String> {
        with_workspace_mut(self.id, |entry| {
            let note = entry
                .workspace
                .update_quick_note(note_id, &content, &tags)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(note.into())
        })?
    }

    /// Pins or unpins a Quick Note.
    pub fn set_quick_note_pinned(&mut self, note_id: i64, pinned: bool) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_quick_note_pinned(note_id, pinned)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Toggles a checklist line inside a Quick Note.
    pub fn toggle_quick_note_check(&mut self, note_id: i64, line: u32) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .toggle_quick_note_check(note_id, line as usize)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Converts a Quick Note into a new Document inside `bookId` and archives the note.
    pub fn convert_quick_note_to_document(
        &mut self,
        note_id: i64,
        book_id: i64,
    ) -> Result<i64, String> {
        with_workspace_mut(self.id, |entry| {
            let doc_id = entry
                .workspace
                .convert_quick_note_to_document(note_id, book_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc_id)
        })?
    }

    /// Extracts a new Inbox Task from a Quick Note while keeping the note active.
    pub fn extract_quick_note_task(&mut self, note_id: i64) -> Result<i64, String> {
        with_workspace_mut(self.id, |entry| {
            let task_id = entry
                .workspace
                .extract_quick_note_task(note_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(task_id)
        })?
    }

    /// Moves a Quick Note to Trash.
    pub fn trash_quick_note(&mut self, note_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .trash_quick_note(note_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Restores a trashed Quick Note.
    pub fn restore_quick_note(&mut self, note_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .restore_quick_note(note_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Permanently deletes a Quick Note from Trash.
    pub fn delete_quick_note_permanent(&mut self, note_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_quick_note_permanent(note_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Lists all Quick Notes currently in Trash.
    pub fn trashed_quick_notes(&self) -> Result<Vec<QuickNoteRowDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .trashed_quick_notes()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    // -----------------------------------------------------------------
    // Tags & Favorites
    // -----------------------------------------------------------------

    /// Ensures a Tag with `name` exists and returns it.
    pub fn ensure_tag(&mut self, name: String) -> Result<TagDto, String> {
        with_workspace_mut(self.id, |entry| {
            let tag = entry
                .workspace
                .ensure_tag(&name)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(tag.into())
        })?
    }

    /// Attaches a Tag to a Task.
    pub fn attach_tag(&mut self, task_id: i64, tag_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .attach_tag(task_id, tag_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Detaches a Tag from a Task.
    pub fn detach_tag(&mut self, task_id: i64, tag_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .detach_tag(task_id, tag_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Returns the name of a Tag by ID, or `null`.
    pub fn tag_name(&self, tag_id: i64) -> Result<Option<String>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .tag_name(tag_id)
                .map_err(format_workspace_error)
        })?
    }

    /// Renames a Tag, merging associations across all modules if `newName` already exists.
    pub fn rename_tag(&mut self, old_id: i64, new_name: String) -> Result<i64, String> {
        with_workspace_mut(self.id, |entry| {
            let survivor = entry
                .workspace
                .rename_tag(old_id, &new_name)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(survivor)
        })?
    }

    /// Lists live usage counts for every Tag.
    pub fn tag_usages(&self) -> Result<Vec<TagUsageDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .tag_usages()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists live Tasks carrying `tagId`.
    pub fn tasks_for_tag(&self, tag_id: i64) -> Result<Vec<TaskAggregateDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .tasks_for_tag(tag_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists live Documents carrying `tagId`.
    pub fn documents_for_tag(&self, tag_id: i64) -> Result<Vec<DocumentDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .documents_for_tag(tag_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists Tags attached to `documentId`, sorted by tag name.
    pub fn document_tags(&self, document_id: i64) -> Result<Vec<TagDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .document_tags(document_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Attaches an existing Tag to a live Document.
    pub fn attach_document_tag(&mut self, document_id: i64, tag_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .attach_document_tag(document_id, tag_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Detaches a Tag from a Document.
    pub fn detach_document_tag(&mut self, document_id: i64, tag_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .detach_document_tag(document_id, tag_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Replaces the Tag list on a live Document atomically (trimming, deduplicating, ignoring blanks).
    pub fn set_document_tags(
        &mut self,
        document_id: i64,
        names: Vec<String>,
    ) -> Result<Vec<TagDto>, String> {
        with_workspace_mut(self.id, |entry| {
            let tags = entry
                .workspace
                .set_document_tags(document_id, &names)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(tags.into_iter().map(Into::into).collect())
        })?
    }

    /// Lists live Quick Notes carrying `tagId`.
    pub fn quick_notes_for_tag(&self, tag_id: i64) -> Result<Vec<QuickNoteDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .quick_notes_for_tag(tag_id)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Lists all favorited Knowledge Bases, Documents, and Projects.
    pub fn favorites(&self) -> Result<Vec<FavoriteEntryDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .favorites()
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    // -----------------------------------------------------------------
    // Preferences
    // -----------------------------------------------------------------

    /// Reads a persisted workspace preference value by key, or `null`.
    pub fn preference(&self, key: String) -> Result<Option<String>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .preference(&key)
                .map_err(format_workspace_error)
        })?
    }

    /// Persists a workspace preference key/value pair and bumps `preferencesRevision`.
    pub fn set_preference(&mut self, key: String, value: String) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .set_preference(&key, &value)
                .map_err(format_workspace_error)?;
            entry.bump_preferences_revision();
            Ok(())
        })?
    }

    // -----------------------------------------------------------------
    // Search
    // -----------------------------------------------------------------

    /// Lists live Document titles matching `query` via escaped `LIKE` matching.
    pub fn document_titles_matching(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<SearchHitDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .document_titles_matching(&query, limit as usize)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Searches live Documents by lowercased literal substring across title, body, and tags.
    pub fn search_documents(&self, query: String, limit: u32) -> Result<Vec<SearchHitDto>, String> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .search_documents(&needle, limit)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Searches live Tasks by lowercased literal substring across title, memo, and tags.
    pub fn search_tasks(&self, query: String, limit: u32) -> Result<Vec<SearchHitDto>, String> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .search_tasks(&needle, limit)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Searches active Quick Notes by lowercased literal substring across content and tags.
    pub fn search_quick_notes(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<SearchHitDto>, String> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        with_workspace(self.id, |entry| {
            entry
                .workspace
                .search_quick_notes(&needle, limit)
                .map(|rows| rows.into_iter().map(Into::into).collect())
                .map_err(format_workspace_error)
        })?
    }

    /// Performs a global literal search across Documents, Tasks, Quick Notes, Knowledge Bases, and Projects.
    pub fn search_all(&self, query: String, limit: u32) -> Result<GlobalSearchResultDto, String> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(GlobalSearchResultDto {
                documents: Vec::new(),
                tasks: Vec::new(),
                quick_notes: Vec::new(),
                knowledge_bases: Vec::new(),
                projects: Vec::new(),
            });
        }
        with_workspace(self.id, |entry| {
            let max = limit as usize;
            let documents = entry
                .workspace
                .search_documents(&needle, limit)
                .map_err(format_workspace_error)?
                .into_iter()
                .map(Into::into)
                .collect();
            let tasks = entry
                .workspace
                .search_tasks(&needle, limit)
                .map_err(format_workspace_error)?
                .into_iter()
                .map(Into::into)
                .collect();
            let quick_notes = entry
                .workspace
                .search_quick_notes(&needle, limit)
                .map_err(format_workspace_error)?
                .into_iter()
                .map(Into::into)
                .collect();
            let knowledge_bases = entry
                .workspace
                .knowledge_bases()
                .map_err(format_workspace_error)?
                .into_iter()
                .filter(|b| {
                    b.name.to_lowercase().contains(&needle)
                        || b.description.to_lowercase().contains(&needle)
                })
                .take(max)
                .map(|b| SearchHitDto {
                    id: b.id,
                    title: b.name,
                })
                .collect();
            let projects = entry
                .workspace
                .projects()
                .map_err(format_workspace_error)?
                .into_iter()
                .filter(|p| {
                    p.name.to_lowercase().contains(&needle)
                        || p.description.to_lowercase().contains(&needle)
                })
                .take(max)
                .map(|p| SearchHitDto {
                    id: p.id,
                    title: p.name,
                })
                .collect();
            Ok(GlobalSearchResultDto {
                documents,
                tasks,
                quick_notes,
                knowledge_bases,
                projects,
            })
        })?
    }

    /// Returns the priority label order for convenience when validating task sorting.
    pub fn priority_order() -> Vec<PriorityDto> {
        vec![
            PriorityDto::None,
            PriorityDto::Low,
            PriorityDto::Medium,
            PriorityDto::High,
        ]
    }

    // -----------------------------------------------------------------
    // Async blocking-offloaded backup, import, and export operations
    // -----------------------------------------------------------------

    /// Exports a consistent SQLite backup snapshot to `destination` on a blocking thread.
    ///
    /// Rejects pre-existing destination files without overwriting them.
    pub async fn export_backup(this: Instance<Self>, destination: String) -> Result<(), String> {
        let id = this.with(|ws| ws.id);
        let source_path = with_workspace(id, |entry| entry.workspace.db_path())?;
        let dest = PathBuf::from(destination);
        if let Some(source) = source_path {
            blocking(move || {
                // Open a snapshot connection for the blocking thread while keeping
                // the live workspace free on the engine thread.
                let ws = Workspace::open(Path::new(&source), workspace_clock())
                    .map_err(format_workspace_error)?;
                ws.export_backup(&dest).map_err(format_workspace_error)
            })
            .await
            .map_err(|err| format!("[Internal] backup export task failed: {err}"))?
        } else {
            // In-memory workspaces cannot be reopened from another thread; snapshot directly.
            with_workspace(id, |entry| {
                entry
                    .workspace
                    .export_backup(&dest)
                    .map_err(format_workspace_error)
            })?
        }
    }

    /// Inspects a candidate backup SQLite file on a blocking thread without altering it.
    pub async fn inspect_backup(path: String) -> BackupInspectionDto {
        match blocking(move || inspect_backup_blocking(Path::new(&path))).await {
            Ok(dto) => dto,
            Err(err) => BackupInspectionDto {
                valid: false,
                schema_version: None,
                status: None,
                error: Some(format!("[Internal] backup inspect task failed: {err}")),
            },
        }
    }

    /// Restores and verifies a backup copy into a brand-new `destination` file on a blocking thread.
    ///
    /// Never modifies the source backup or overwrites an existing destination file.
    pub async fn restore_backup_copy(backup: String, destination: String) -> Result<(), String> {
        let backup_path = PathBuf::from(backup);
        let dest_path = PathBuf::from(destination);
        blocking(move || {
            Workspace::restore_backup_copy(&backup_path, &dest_path).map_err(format_workspace_error)
        })
        .await
        .map_err(|err| format!("[Internal] backup restore task failed: {err}"))?
    }

    /// Imports a local `.md`, `.markdown`, or `.txt` UTF-8 file (<= 4 MiB) into a Knowledge Base.
    ///
    /// Reads and sanitizes the file on a blocking thread (stripping BOM and neutralizing
    /// external `@task(` / `@m{` markers) before inserting the Document into SQLite.
    pub async fn import_text_document(
        this: Instance<Self>,
        book_id: i64,
        parent_node_id: Option<i64>,
        file_path: String,
        title_override: Option<String>,
    ) -> Result<DocumentDto, String> {
        let path = PathBuf::from(file_path);
        let (title, body) = blocking(move || read_import_file(&path, title_override))
            .await
            .map_err(|err| format!("[Internal] document import task failed: {err}"))??;
        let id = this.with(|ws| ws.id);
        with_workspace_mut(id, |entry| {
            let doc = entry
                .workspace
                .create_document_with_body(book_id, parent_node_id, &title, &body)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(doc.into())
        })?
    }

    /// Exports a committed Document to a Markdown file on a blocking thread.
    pub async fn export_document_markdown(
        this: Instance<Self>,
        document_id: i64,
        destination: String,
    ) -> Result<String, String> {
        let id = this.with(|ws| ws.id);
        let doc = with_workspace(id, |entry| {
            entry
                .workspace
                .document(document_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] document {document_id} not found"))
        })??;
        let dest = PathBuf::from(&destination);
        blocking(move || {
            if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|err| format!("[Io] {err}"))?;
            }
            let mut markdown = format!("# {}\n\n{}", doc.title, doc.body);
            if !markdown.ends_with('\n') {
                markdown.push('\n');
            }
            std::fs::write(&dest, markdown).map_err(|err| format!("[Io] {err}"))?;
            Ok(destination)
        })
        .await
        .map_err(|err| format!("[Internal] markdown export task failed: {err}"))?
    }

    /// Stores a local file as a Document image or attachment BLOB inside SQLite.
    pub fn save_document_asset_from_file(
        &mut self,
        document_id: i64,
        source_path: String,
    ) -> Result<DocumentAssetMetaDto, String> {
        let (file_name, mime, bytes) = read_asset_file(&source_path)?;
        with_workspace_mut(self.id, |entry| {
            let stored = entry
                .workspace
                .save_document_asset(document_id, &file_name, mime, &bytes)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(stored.into())
        })?
    }

    /// Exports a stored Document asset BLOB to `destination` on disk.
    pub async fn export_document_asset(
        this: Instance<Self>,
        asset_id: i64,
        destination: String,
    ) -> Result<String, String> {
        let id = this.with(|ws| ws.id);
        let asset = with_workspace(id, |entry| {
            entry
                .workspace
                .document_asset(asset_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] asset {asset_id} not found"))
        })??;
        let dest = PathBuf::from(&destination);
        blocking(move || {
            if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|err| format!("[Io] {err}"))?;
            }
            std::fs::write(&dest, asset.data).map_err(|err| format!("[Io] {err}"))?;
            Ok(destination)
        })
        .await
        .map_err(|err| format!("[Internal] asset export task failed: {err}"))?
    }

    /// Lists metadata for all stored images and attachments owned by `documentId`.
    pub fn list_document_assets(
        &self,
        document_id: i64,
    ) -> Result<Vec<DocumentAssetMetaDto>, String> {
        with_workspace(self.id, |entry| {
            Ok(entry
                .workspace
                .document_assets(document_id)
                .map_err(format_workspace_error)?
                .into_iter()
                .map(Into::into)
                .collect())
        })?
    }

    /// Deletes one stored Document asset by ID.
    pub fn delete_document_asset(&mut self, asset_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_document_asset(asset_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Lists all user-saved custom Document templates, newest first.
    pub fn custom_templates(&self) -> Result<Vec<CustomTemplateDto>, String> {
        with_workspace(self.id, |entry| {
            Ok(entry
                .workspace
                .document_templates()
                .map_err(format_workspace_error)?
                .into_iter()
                .map(Into::into)
                .collect())
        })?
    }

    /// Saves a live Document's Markdown body as a reusable custom template.
    pub fn save_document_as_template(
        &mut self,
        document_id: i64,
        title: Option<String>,
    ) -> Result<CustomTemplateDto, String> {
        with_workspace_mut(self.id, |entry| {
            let doc = entry
                .workspace
                .document(document_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] document {document_id} not found"))?;
            let draft_override = entry
                .drafts
                .iter()
                .find(|d| d.document_id == document_id)
                .map(|d| (d.title.clone(), d.body.clone()));
            let (draft_title, body) = draft_override.unwrap_or((doc.title.clone(), doc.body));
            let chosen_title = title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    let t = draft_title.trim();
                    (!t.is_empty()).then_some(t)
                })
                .or_else(|| {
                    let t = doc.title.trim();
                    (!t.is_empty()).then_some(t)
                })
                .unwrap_or("未命名模板");
            let created = entry
                .workspace
                .create_document_template(chosen_title, &body)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(created.into())
        })?
    }

    /// Creates a custom Document template from an explicit title and Markdown body.
    pub fn create_custom_template(
        &mut self,
        title: String,
        markdown: String,
    ) -> Result<CustomTemplateDto, String> {
        with_workspace_mut(self.id, |entry| {
            let created = entry
                .workspace
                .create_document_template(&title, &markdown)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(created.into())
        })?
    }

    /// Deletes one user-saved custom Document template by ID.
    pub fn delete_custom_template(&mut self, template_id: i64) -> Result<(), String> {
        with_workspace_mut(self.id, |entry| {
            entry
                .workspace
                .delete_document_template(template_id)
                .map_err(format_workspace_error)?;
            entry.bump_revision();
            Ok(())
        })?
    }

    /// Exports every live Document in a Knowledge Base to `destinationDir` preserving
    /// its Catalog Node directory hierarchy as `.md` or standalone `.html` files.
    pub async fn export_knowledge_base(
        this: Instance<Self>,
        book_id: i64,
        destination_dir: String,
        format: String,
    ) -> Result<u32, String> {
        let ext = match format.as_str() {
            "md" => "md",
            "html" => "html",
            _ => return Err("[InvalidOperation] 不支持的导出格式".to_owned()),
        };
        let id = this.with(|ws| ws.id);
        let jobs = with_workspace(id, |entry| {
            let _book = entry
                .workspace
                .knowledge_base(book_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] knowledge base {book_id} not found"))?;
            let outline = entry
                .workspace
                .catalog_outline(book_id)
                .map_err(format_workspace_error)?;
            let mut node_by_id = std::collections::HashMap::new();
            for item in &outline {
                node_by_id.insert(item.node.id, &item.node);
            }
            let mut used_paths = std::collections::HashSet::new();
            let mut exports = Vec::new();
            for item in &outline {
                let Some(doc_id) = item.node.document_id else {
                    continue;
                };
                let Some(doc) = entry
                    .workspace
                    .document(doc_id)
                    .map_err(format_workspace_error)?
                else {
                    continue;
                };
                let mut rel_dirs = Vec::new();
                let mut parent_cursor = item.node.parent_id;
                while let Some(pid) = parent_cursor {
                    if let Some(pnode) = node_by_id.get(&pid) {
                        rel_dirs.push(sanitize_export_segment(&pnode.title));
                        parent_cursor = pnode.parent_id;
                    } else {
                        break;
                    }
                }
                rel_dirs.reverse();
                let base_name = sanitize_export_segment(&doc.title);
                let mut candidate_rel = rel_dirs.clone();
                let mut suffix = 1_usize;
                let final_name = loop {
                    let name = if suffix == 1 {
                        format!("{base_name}.{ext}")
                    } else {
                        format!("{base_name} ({suffix}).{ext}")
                    };
                    let mut key = rel_dirs.clone();
                    key.push(name.clone());
                    let key_lower = key.join("/").to_ascii_lowercase();
                    if used_paths.insert(key_lower) {
                        break name;
                    }
                    suffix += 1;
                };
                candidate_rel.push(final_name);

                let mut tasks = std::collections::HashMap::new();
                let mut assets = std::collections::HashMap::new();
                if ext == "html" {
                    for (task_id, _) in crate::domain::scan_task_card_markers(&doc.body) {
                        if let Some(agg) = entry
                            .workspace
                            .task(task_id)
                            .map_err(format_workspace_error)?
                            && agg.task.trashed_at.is_none()
                        {
                            tasks.insert(
                                task_id,
                                (
                                    agg.task.title,
                                    agg.task.status == crate::domain::TaskStatus::Done,
                                ),
                            );
                        }
                    }
                    for meta in entry
                        .workspace
                        .document_assets(doc_id)
                        .map_err(format_workspace_error)?
                    {
                        let is_safe_raster = matches!(
                            meta.mime_type.as_str(),
                            "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/bmp"
                        );
                        let data_uri = if is_safe_raster {
                            entry
                                .workspace
                                .document_asset(meta.id)
                                .map_err(format_workspace_error)?
                                .map(|full| {
                                    format!(
                                        "data:{};base64,{}",
                                        full.mime_type,
                                        encode_base64(&full.data)
                                    )
                                })
                        } else {
                            None
                        };
                        assets.insert(
                            meta.id,
                            crate::document::ResolvedExportAsset {
                                file_name: meta.file_name,
                                byte_size: meta.byte_size,
                                data_uri,
                            },
                        );
                    }
                }
                exports.push((candidate_rel, doc.title, doc.body, tasks, assets));
            }
            Ok::<_, String>(exports)
        })??;
        let root = PathBuf::from(&destination_dir);
        let is_html = ext == "html";
        blocking(move || {
            std::fs::create_dir_all(&root).map_err(|err| format!("[Io] {err}"))?;
            let mut count = 0_u32;
            for (rel, title, body, tasks, assets) in jobs {
                let mut dest = root.clone();
                for seg in rel {
                    dest.push(seg);
                }
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent).map_err(|err| format!("[Io] {err}"))?;
                }
                let content = if is_html {
                    render_document_html_with_context(&title, &body, &tasks, &assets)
                } else {
                    let mut md = format!("# {title}\n\n{body}");
                    if !md.ends_with('\n') {
                        md.push('\n');
                    }
                    md
                };
                std::fs::write(&dest, content).map_err(|err| format!("[Io] {err}"))?;
                count += 1;
            }
            Ok(count)
        })
        .await
        .map_err(|err| format!("[Internal] knowledge base export task failed: {err}"))?
    }

    /// Exports a committed Document to a safe standalone HTML file on a blocking thread.
    pub async fn export_document_html(
        this: Instance<Self>,
        document_id: i64,
        destination: String,
    ) -> Result<String, String> {
        let id = this.with(|ws| ws.id);
        let (doc, tasks, assets) = with_workspace(id, |entry| {
            let doc = entry
                .workspace
                .document(document_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] document {document_id} not found"))?;
            let mut tasks = std::collections::HashMap::new();
            for (task_id, _) in crate::domain::scan_task_card_markers(&doc.body) {
                if let Some(agg) = entry
                    .workspace
                    .task(task_id)
                    .map_err(format_workspace_error)?
                    && agg.task.trashed_at.is_none()
                {
                    tasks.insert(
                        task_id,
                        (
                            agg.task.title,
                            agg.task.status == crate::domain::TaskStatus::Done,
                        ),
                    );
                }
            }
            let mut assets = std::collections::HashMap::new();
            for meta in entry
                .workspace
                .document_assets(document_id)
                .map_err(format_workspace_error)?
            {
                let is_safe_raster = matches!(
                    meta.mime_type.as_str(),
                    "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/bmp"
                );
                let data_uri = if is_safe_raster {
                    entry
                        .workspace
                        .document_asset(meta.id)
                        .map_err(format_workspace_error)?
                        .map(|full| {
                            format!(
                                "data:{};base64,{}",
                                full.mime_type,
                                encode_base64(&full.data)
                            )
                        })
                } else {
                    None
                };
                assets.insert(
                    meta.id,
                    crate::document::ResolvedExportAsset {
                        file_name: meta.file_name,
                        byte_size: meta.byte_size,
                        data_uri,
                    },
                );
            }
            Ok::<_, String>((doc, tasks, assets))
        })??;
        let dest = PathBuf::from(&destination);
        blocking(move || {
            if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|err| format!("[Io] {err}"))?;
            }
            let html = render_document_html_with_context(&doc.title, &doc.body, &tasks, &assets);
            std::fs::write(&dest, html).map_err(|err| format!("[Io] {err}"))?;
            Ok(destination)
        })
        .await
        .map_err(|err| format!("[Internal] html export task failed: {err}"))?
    }

    // -----------------------------------------------------------------
    // Document single-editor lock & auto-save coordination
    // -----------------------------------------------------------------

    /// Attempts to acquire the exclusive single-editor lock for `documentId` in `tabId`.
    pub fn acquire_editor_lock(
        &mut self,
        tab_id: u32,
        document_id: i64,
    ) -> Result<EditorLockOutcomeDto, String> {
        with_workspace_mut(self.id, |entry| entry.acquire_lock(tab_id, document_id))
    }

    /// Releases the single-editor lock held by `tabId` on `documentId`.
    pub fn release_editor_lock(&mut self, tab_id: u32, document_id: i64) -> Result<bool, String> {
        with_workspace_mut(self.id, |entry| entry.release_lock(tab_id, document_id))
    }

    /// Returns active lock info for `documentId`, or `null` when unlocked.
    pub fn editor_lock_for(&self, document_id: i64) -> Result<Option<EditorLockInfoDto>, String> {
        with_workspace(self.id, |entry| {
            entry
                .drafts
                .iter()
                .find(|d| d.document_id == document_id)
                .map(|d| d.to_dto())
        })
    }

    /// Lists all active editor locks on this workspace.
    pub fn editor_locks(&self) -> Result<Vec<EditorLockInfoDto>, String> {
        with_workspace(self.id, |entry| {
            entry.drafts.iter().map(|d| d.to_dto()).collect()
        })
    }

    /// Updates confirmed draft title/body for an active lock and marks it dirty.
    pub fn update_editor_draft(
        &mut self,
        tab_id: u32,
        document_id: i64,
        title: String,
        body: String,
    ) -> Result<EditorLockInfoDto, String> {
        with_workspace_mut(self.id, |entry| {
            let draft = entry
                .drafts
                .iter_mut()
                .find(|d| d.tab_id == tab_id && d.document_id == document_id)
                .ok_or_else(|| {
                    format!("[NotFound] no editor lock for document {document_id} in tab {tab_id}")
                })?;
            let changed = draft.title != title || draft.body != body;
            if changed {
                let now_ms = nsh_core::time::unix_ms() as u64;
                draft.title = title;
                draft.body = body;
                draft.last_edit_ms = Some(now_ms);
                draft.dirty_since_ms.get_or_insert(now_ms);
                draft.history_since_ms.get_or_insert(now_ms);
                if matches!(
                    draft.save_state,
                    super::dto::EditorSaveStateDto::Saved | super::dto::EditorSaveStateDto::Failed
                ) {
                    draft.save_state = super::dto::EditorSaveStateDto::Dirty;
                }
            }
            let dto = draft.to_dto();
            if changed {
                entry.bump_editor_revision();
            }
            Ok(dto)
        })?
    }

    /// Tracks active IME composition on the locked Document's title or body field.
    pub fn set_editor_composing(
        &mut self,
        tab_id: u32,
        document_id: i64,
        title_composing: bool,
        body_composing: bool,
    ) -> Result<bool, String> {
        with_workspace_mut(self.id, |entry| {
            let Some(draft) = entry
                .drafts
                .iter_mut()
                .find(|d| d.tab_id == tab_id && d.document_id == document_id)
            else {
                return false;
            };
            let changed =
                draft.composing_title != title_composing || draft.composing_body != body_composing;
            draft.composing_title = title_composing;
            draft.composing_body = body_composing;
            if changed {
                entry.bump_editor_revision();
            }
            true
        })
    }

    /// Evaluates whether a work tab can safely leave or close without losing edits.
    pub fn can_leave_tab(&self, tab_id: u32) -> Result<LeaveTabCheckDto, String> {
        with_workspace(self.id, |entry| entry.can_leave_tab(tab_id))
    }

    /// Saves a named Document revision, committing the tab's draft atomically when dirty.
    pub fn save_named_editor_revision(
        &mut self,
        tab_id: u32,
        document_id: i64,
        name: String,
        shown_version: Option<i64>,
    ) -> Result<DocumentDto, String> {
        with_workspace_mut(self.id, |entry| {
            entry.save_named_revision_for_tab(tab_id, document_id, &name, shown_version)
        })?
    }

    /// Resolves a version conflict on an active editor lock (`overwrite` or `discard`).
    pub fn resolve_editor_conflict(
        &mut self,
        tab_id: u32,
        document_id: i64,
        resolution: ConflictResolutionDto,
    ) -> Result<Option<DocumentDto>, String> {
        with_workspace_mut(self.id, |entry| {
            entry.resolve_conflict(tab_id, document_id, resolution)
        })?
    }

    /// Flushes a single active editor draft to SQLite.
    pub fn flush_editor(&mut self, tab_id: u32, document_id: i64) -> Result<bool, String> {
        with_workspace_mut(self.id, |entry| entry.flush_one(tab_id, document_id))?
    }

    /// Flushes a single active editor draft, writes any due automatic revision checkpoint,
    /// and releases the single-editor lock when saved cleanly.
    pub fn finish_editor(&mut self, tab_id: u32, document_id: i64) -> Result<bool, String> {
        let now_ms = nsh_core::time::unix_ms() as u64;
        with_workspace_mut(self.id, |entry| {
            entry.finish_editor_lock(tab_id, document_id, now_ms)
        })?
    }

    /// Flushes every active editor draft across all tabs and reports any blockers.
    pub fn flush_all_editors(&mut self) -> Result<FlushAllResultDto, String> {
        with_workspace_mut(self.id, |entry| entry.flush_all())
    }
}

struct ResolvedClock {
    clock: Arc<dyn Clock>,
    fixed_clock: Option<Arc<FixedClock>>,
    is_manual: bool,
}

fn resolve_clock(fixed_now: Option<&str>) -> Result<ResolvedClock, String> {
    match fixed_now {
        Some(text) => {
            let dt: LocalDateTime = parse_datetime(text)?;
            let fixed = FixedClock::at(dt);
            Ok(ResolvedClock {
                clock: fixed.clone(),
                fixed_clock: Some(fixed),
                is_manual: true,
            })
        }
        None => Ok(ResolvedClock {
            clock: workspace_clock(),
            fixed_clock: None,
            is_manual: nsh_core::time::current().is_manual(),
        }),
    }
}

fn inspect_backup_blocking(path: &Path) -> BackupInspectionDto {
    if !path.is_file() {
        return BackupInspectionDto {
            valid: false,
            schema_version: None,
            status: None,
            error: Some("[Io] backup file does not exist".to_owned()),
        };
    }
    let conn = match rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) {
        Ok(conn) => conn,
        Err(err) => {
            return BackupInspectionDto {
                valid: false,
                schema_version: None,
                status: None,
                error: Some(format_workspace_error(WorkspaceError::Sqlite(err))),
            };
        }
    };
    let app_id: Option<i32> = conn
        .pragma_query_value(Some("main"), "application_id", |row| row.get(0))
        .ok();
    let user_version: Option<i64> = conn
        .pragma_query_value(Some("main"), "user_version", |row| row.get(0))
        .ok();
    drop(conn);

    // Run full read-only validation by staging a temp restore via `Workspace::restore_backup_copy`.
    let temp_dir = match tempfile::TempDir::new() {
        Ok(dir) => dir,
        Err(err) => {
            return BackupInspectionDto {
                valid: false,
                schema_version: user_version,
                status: None,
                error: Some(format!("[Io] {err}")),
            };
        }
    };
    let staged = temp_dir.path().join("inspect.sqlite3");
    if let Err(err) = Workspace::restore_backup_copy(path, &staged) {
        return BackupInspectionDto {
            valid: false,
            schema_version: if app_id == Some(0x4b41_4e4f) {
                user_version
            } else {
                None
            },
            status: None,
            error: Some(format_workspace_error(err)),
        };
    }
    match Workspace::open(&staged, Arc::new(crate::domain::SystemClock))
        .and_then(|ws| ws.workspace_status())
    {
        Ok(status) => BackupInspectionDto {
            valid: true,
            schema_version: user_version,
            status: Some(status.into()),
            error: None,
        },
        Err(err) => BackupInspectionDto {
            valid: false,
            schema_version: user_version,
            status: None,
            error: Some(format_workspace_error(err)),
        },
    }
}

fn read_import_file(
    path: &Path,
    title_override: Option<String>,
) -> Result<(String, String), String> {
    const EXTENSIONS: [&str; 3] = ["md", "markdown", "txt"];
    let ext_ok = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            EXTENSIONS
                .iter()
                .any(|expected| expected.eq_ignore_ascii_case(ext))
        });
    if !ext_ok {
        return Err(
            "[InvalidOperation] unsupported file extension; choose .md, .markdown, or .txt"
                .to_owned(),
        );
    }
    let raw = read_text(path).map_err(|msg| format!("[Io] {msg}"))?;
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let body = portable_markdown(stripped).into_owned();
    let title = title_override
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "导入的文档".to_owned());
    Ok((title, body))
}

const EXPORT_HTML_CSS: &str = r#"
:root { color-scheme: light; }
body {
  margin: 0;
  padding: 40px 24px 64px;
  font-family: "PingFang SC", "Microsoft YaHei", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  font-size: 15px;
  line-height: 1.78;
  color: #232620;
  background: #fdfdfb;
}
article {
  max-width: 820px;
  margin: 0 auto;
}
h1, h2, h3, h4, h5, h6 {
  color: #1f231c;
  line-height: 1.35;
  margin: 1.5em 0 0.6em;
  font-weight: 700;
}
h1.doc-title { margin-top: 0; font-size: 32px; border-bottom: 1px solid #e4e7de; padding-bottom: 12px; }
p { margin: 0.7em 0; }
blockquote {
  margin: 1em 0;
  padding: 6px 14px;
  border-left: 3px solid #cfd4c8;
  color: #5f665a;
  background: #f5f6f1;
  border-radius: 0 6px 6px 0;
}
code {
  font-family: ui-monospace, "JetBrains Mono", "Cascadia Code", Menlo, Consolas, monospace;
  font-size: 0.9em;
  padding: 1px 5px;
  background: #eef0e9;
  border-radius: 4px;
}
pre {
  margin: 1em 0;
  padding: 14px 16px;
  overflow-x: auto;
  background: #f5f6f1;
  border: 1px solid #e4e7de;
  border-radius: 8px;
}
pre code { padding: 0; background: transparent; font-size: 13px; line-height: 1.6; }
a { color: #365f91; text-decoration: underline; }
hr { border: none; border-top: 1px solid #e4e7de; margin: 1.5em 0; }
table { border-collapse: collapse; width: 100%; margin: 1em 0; }
th, td { border: 1px solid #d2d6c9; padding: 8px 12px; text-align: left; }
th { background: #f5f6f1; font-weight: 600; }
ul.task-list { list-style: none; padding-left: 4px; }
li.task-item p { display: inline; margin: 0; }
li.task-item.is-done { color: #656c61; text-decoration: line-through; }
details {
  margin: 1em 0;
  padding: 10px 14px;
  border: 1px solid #e4e7de;
  border-radius: 8px;
  background: #f5f6f1;
}
summary { font-weight: 600; cursor: pointer; }
.details-content { margin-top: 8px; padding-left: 12px; }
.kanon-task-card {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0.8em 0;
  padding: 10px 14px;
  border: 1px solid #d2d6c9;
  border-radius: 8px;
  background: #f5f6f1;
}
.kanon-task-card.is-done { color: #656c61; text-decoration: line-through; }
.kanon-task-card.is-missing { color: #656c61; font-style: italic; }
.kanon-mention {
  display: inline-block;
  padding: 0 6px;
  border-radius: 5px;
  border: 1px solid #b9cae0;
  background: #edf2fb;
  color: #365f91;
  font-size: 0.92em;
}
.kanon-callout {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  margin: 1em 0;
  padding: 12px 14px;
  border: 1px solid #d2d6c9;
  border-radius: 8px;
  background: #f5f6f1;
}
.kanon-callout-info { background: #edf2fb; border-color: #b9cae0; }
.kanon-callout-tip { background: #e6f4e9; border-color: #b5dfc0; }
.kanon-callout-warning { background: #fff6d9; border-color: #ebd38a; }
.kanon-callout-danger { background: #fdecec; border-color: #efb8b6; }
.kanon-callout-note { background: #f5f6f1; border-color: #d2d6c9; }
.callout-icon { font-size: 1.05em; line-height: 1.5; }
.callout-body { flex: 1; min-width: 0; }
.callout-body > :first-child { margin-top: 0; }
.callout-body > :last-child { margin-bottom: 0; }
.kanon-asset {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0.8em 0;
  padding: 10px 14px;
  border: 1px solid #d2d6c9;
  border-radius: 8px;
  background: #f5f6f1;
}
.kanon-asset .asset-size { color: #656c61; font-size: 0.88em; margin-left: auto; }
.kanon-asset.is-missing { color: #656c61; font-style: italic; }
.kanon-math {
  margin: 0.8em 0;
  padding: 12px 16px;
  border: 1px solid #e4e7de;
  border-radius: 8px;
  background: #f5f6f1;
  text-align: center;
  overflow-x: auto;
}
.kanon-math code { background: none; padding: 0; font-size: 0.95em; }
img { max-width: 100%; border-radius: 6px; }
@media print {
  body { padding: 0; background: #fff; color: #000; font-size: 13px; }
  article { max-width: none; }
  pre, blockquote, details, .kanon-task-card, .kanon-callout, .kanon-asset { break-inside: avoid; }
  a { color: #000; text-decoration: none; }
}
"#;

pub(crate) fn sanitize_export_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .map(|ch| {
            if matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim_end_matches(['.', ' ']).trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return "未命名".to_owned();
    }
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or(trimmed)
        .to_ascii_uppercase();
    let is_windows_reserved = matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if is_windows_reserved {
        format!("_{trimmed}")
    } else {
        trimmed.to_owned()
    }
}

pub(crate) fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) & 0x3f] as char);
        out.push(TABLE[(n >> 12) & 0x3f] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) & 0x3f] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n & 0x3f] as char
        } else {
            '='
        });
    }
    out
}

pub(crate) fn mime_from_extension(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("bmp") => "image/bmp",
        Some("pdf") => "application/pdf",
        Some("txt" | "log") => "text/plain",
        Some("md" | "markdown") => "text/markdown",
        Some("json") => "application/json",
        Some("csv") => "text/csv",
        Some("zip") => "application/zip",
        Some("doc") => "application/msword",
        Some("docx") => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        Some("xls") => "application/vnd.ms-excel",
        Some("xlsx") => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        Some("ppt") => "application/vnd.ms-powerpoint",
        Some("pptx") => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

pub(crate) fn read_asset_file(path_str: &str) -> Result<(String, &'static str, Vec<u8>), String> {
    if path_str.trim().is_empty() {
        return Err("[InvalidOperation] 文件路径不能为空".to_owned());
    }
    let path = PathBuf::from(path_str);
    let meta = std::fs::metadata(&path).map_err(|err| format!("[Io] {err}"))?;
    if !meta.is_file() {
        return Err("[InvalidOperation] 请选择有效的本地文件".to_owned());
    }
    if meta.len() as usize > crate::domain::MAX_DOCUMENT_ASSET_BYTES {
        return Err(format!(
            "[InvalidOperation] 文件大小超过 {} MB 上限",
            crate::domain::MAX_DOCUMENT_ASSET_BYTES / (1024 * 1024)
        ));
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("attachment")
        .to_owned();
    let bytes = std::fs::read(&path).map_err(|err| format!("[Io] {err}"))?;
    let mime = mime_from_extension(&path);
    Ok((file_name, mime, bytes))
}

fn render_document_html_with_context(
    title: &str,
    body: &str,
    tasks: &std::collections::HashMap<i64, (String, bool)>,
    assets: &std::collections::HashMap<i64, crate::document::ResolvedExportAsset>,
) -> String {
    let escaped_title = crate::document::escape_html(title);
    let content = crate::document::render_markdown_body_html_with_assets(
        body,
        &|task_id| tasks.get(&task_id).cloned(),
        &|asset_id| assets.get(&asset_id).cloned(),
    );
    format!(
        "<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{escaped_title}</title>\n<style>{EXPORT_HTML_CSS}</style>\n</head>\n<body>\n<article>\n<h1 class=\"doc-title\">{escaped_title}</h1>\n{content}</article>\n</body>\n</html>\n"
    )
}

#[cfg(test)]
fn render_document_html(title: &str, body: &str) -> String {
    render_document_html_with_context(
        title,
        body,
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_export_escapes_script_tags_and_renders_headings() {
        let html = render_document_html(
            "标题 <1>",
            "# 一级\n## 二级\n### 三级\n\n<script>alert('x')</script>",
        );
        assert!(html.contains("<title>标题 &lt;1&gt;</title>"));
        assert!(html.contains("<h1>一级</h1>"));
        assert!(html.contains("<h2>二级</h2>"));
        assert!(html.contains("<h3>三级</h3>"));
        assert!(html.contains("&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn html_export_renders_callout_embedded_image_and_asset_card() {
        let mut assets = std::collections::HashMap::new();
        assets.insert(
            1,
            crate::document::ResolvedExportAsset {
                file_name: "pic.png".to_owned(),
                byte_size: 4,
                data_uri: Some(format!("data:image/png;base64,{}", encode_base64(b"PNG!"))),
            },
        );
        assets.insert(
            2,
            crate::document::ResolvedExportAsset {
                file_name: "spec.pdf".to_owned(),
                byte_size: 2048,
                data_uri: None,
            },
        );
        let body = [
            "> [!callout:warning:⚠️]",
            ">",
            "> 导出高亮块",
            "",
            "![示例图](kanon-asset://1)",
            "",
            "@asset(2)",
        ]
        .join("\n");
        let html = render_document_html_with_context(
            "资产导出",
            &body,
            &std::collections::HashMap::new(),
            &assets,
        );
        assert!(html.contains("class=\"kanon-callout kanon-callout-warning\""));
        assert!(html.contains("导出高亮块"));
        assert!(html.contains("src=\"data:image/png;base64,UE5HIQ==\""));
        assert!(html.contains("class=\"kanon-asset\""));
        assert!(html.contains("spec.pdf"));
        assert!(html.contains("2.0 KB"));
    }

    #[test]
    fn html_export_renders_math_block_and_sanitizes_segments() {
        let html = render_document_html("公式文档", "```math\nE = mc^2\n```");
        assert!(html.contains("class=\"kanon-math\""));
        assert!(html.contains("$$E = mc^2$$"));
        assert_eq!(sanitize_export_segment("a/b:c*d?"), "a_b_c_d_");
        assert_eq!(sanitize_export_segment(".."), "未命名");
        assert_eq!(sanitize_export_segment("CON"), "_CON");
        assert_eq!(sanitize_export_segment("nul"), "_nul");
    }

    #[test]
    fn html_export_renders_full_markdown_blocks_markers_and_print_styles() {
        let body = [
            "正文 **粗体** *斜体* ~~删除~~ `code` [链接](https://example.com)",
            "",
            "- 项一",
            "- 项二",
            "",
            "- [ ] 清单项",
            "",
            "1. 步骤一",
            "2. 步骤二",
            "",
            "> 引用内容",
            "",
            "![示例图](https://example.com/pic.png)",
            "",
            "[恶链](javascript:alert(1)) [协议相对](//evil.example/x)",
            "",
            "```rust",
            "fn main() {}",
            "```",
            "",
            "| A | B |",
            "| --- | --- |",
            "| 1 | 2 |",
            "",
            "<details open>",
            "<summary>折叠标题</summary>",
            "",
            "内部正文",
            "",
            "</details>",
            "",
            "参见 @m{document:7}(设计手册)",
            "",
            "@task(3)",
        ]
        .join("\n");

        let mut tasks = std::collections::HashMap::new();
        tasks.insert(3, ("联调接口 <v2>".to_owned(), true));
        let html = render_document_html_with_context(
            "完整导出",
            &body,
            &tasks,
            &std::collections::HashMap::new(),
        );

        assert!(html.contains("<style>") && html.contains("@media print"));
        assert!(html.contains("<strong>粗体</strong>"), "bold: {html}");
        assert!(html.contains("<em>斜体</em>"), "italic: {html}");
        assert!(
            html.contains("<s>删除</s>") || html.contains("<del>删除</del>"),
            "strike: {html}"
        );
        assert!(html.contains("<code>code</code>"), "inline code: {html}");
        assert!(
            html.contains("<a href=\"https://example.com\""),
            "link: {html}"
        );
        assert!(html.contains("<ul>") && html.contains("<li>"), "ul: {html}");
        assert!(html.contains("<ol>"), "ol: {html}");
        assert!(html.contains("task-list"), "task list: {html}");
        assert!(
            html.contains("<img src=\"https://example.com/pic.png\""),
            "img: {html}"
        );
        assert!(
            !html.contains("javascript:") && !html.contains("//evil.example"),
            "unsafe URLs stripped: {html}"
        );
        assert!(html.contains("<blockquote>"), "blockquote: {html}");
        assert!(html.contains("<pre><code"), "code block: {html}");
        assert!(
            html.contains("<table>") && html.contains("<th>") && html.contains("<td>"),
            "table: {html}"
        );
        assert!(
            html.contains("<details") && html.contains("<summary>折叠标题</summary>"),
            "details: {html}"
        );
        assert!(
            html.contains("设计手册") && !html.contains("@m{document:7}"),
            "mention rendered cleanly: {html}"
        );
        assert!(
            html.contains("联调接口 &lt;v2&gt;") && !html.contains("@task(3)"),
            "task card rendered cleanly and escaped: {html}"
        );
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn read_import_file_strips_bom_neutralizes_markers_and_rejects_bad_ext() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let md = dir.path().join("sample.md");
        std::fs::write(&md, "\u{feff}正文\n@task(9)\n@m{task:2}\n").expect("write md");
        let (title, body) = read_import_file(&md, None).expect("import md");
        assert_eq!(title, "sample");
        assert!(!body.starts_with('\u{feff}'));
        assert!(body.contains("＠task(9)"));
        assert!(body.contains("＠m{task:2}"));

        let html = dir.path().join("sample.html");
        std::fs::write(&html, "<p>nope</p>").expect("write html");
        let err = read_import_file(&html, None).expect_err("reject html");
        assert!(err.starts_with("[InvalidOperation]"), "got {err}");
    }

    #[test]
    fn inspect_backup_rejects_corrupt_files_without_mutating_bytes() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let bad = dir.path().join("corrupt.sqlite3");
        let original = b"not a sqlite database at all".to_vec();
        std::fs::write(&bad, &original).expect("write corrupt");

        let inspection = inspect_backup_blocking(&bad);
        assert!(!inspection.valid);
        assert!(inspection.error.is_some());
        assert_eq!(std::fs::read(&bad).expect("re-read"), original);
    }
}
