//! Strongly typed DTOs crossing the `kanon-native` JS/Rust boundary.
//!
//! Every exported struct, enum, variant, and field carries a Rust doc
//! comment so `.nsh/types/kanon-native.d.ts` stays self-documenting and
//! passes `registry().undocumented().is_empty()`.

use nsh_core::prelude::*;

use crate::domain::{
    BookStats, CatalogEntry, CatalogNode, Document, DocumentBacklink, DocumentReference,
    DocumentRevision, FavoriteEntry, FavoriteKind, KnowledgeBase, LocalDate, LocalDateTime,
    LocalTime, Milestone, NewTask, Priority, Project, ProjectBinding, ProjectDocsTarget,
    ProjectFilter, ProjectPatch, ProjectRef, Promotion, QuickNote, QuickNoteRow, RecentDocument,
    RecentScope, Subtask, Tag, TagUsage, Task, TaskAggregate, TaskFilter, TaskGroups, TaskPatch,
    TaskSort, TaskStatus, WorkspaceStatus,
};

// ---------------------------------------------------------------------
// Patch helpers (unambiguous untouched / clear / set semantics in TS)
// ---------------------------------------------------------------------

/// Patch operation for a nullable numeric foreign key or identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, JsObject)]
#[prop(tag = "op")]
pub enum NullableIdPatch {
    /// Clears the stored identifier to `null`.
    Clear,
    /// Replaces the stored identifier with `value`.
    Set {
        /// The new identifier value.
        value: i64,
    },
}

impl NullableIdPatch {
    /// Converts the DTO patch to the domain `Option<Option<i64>>` representation.
    pub(crate) fn into_domain(self) -> Option<i64> {
        match self {
            Self::Clear => None,
            Self::Set { value } => Some(value),
        }
    }
}

/// Patch operation for a nullable string field (such as a floating local date or time).
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
#[prop(tag = "op")]
pub enum NullableStringPatch {
    /// Clears the stored value to `null`.
    Clear,
    /// Replaces the stored value with `value`.
    Set {
        /// The new string value.
        value: String,
    },
}

// ---------------------------------------------------------------------
// Clock & status
// ---------------------------------------------------------------------

/// Snapshot of the workspace's floating local clock.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct ClockSnapshotDto {
    /// Current floating local datetime in `YYYY-MM-DD HH:MM` format.
    pub now: String,
    /// Current floating local date in `YYYY-MM-DD` format.
    pub today: String,
    /// Hour of day (`0..=23`).
    pub hour: u32,
    /// Minute of hour (`0..=59`).
    pub minute: u32,
    /// Weekday index (`0` = Monday through `6` = Sunday).
    pub weekday: u32,
    /// Short Chinese weekday label (e.g. `周一`).
    pub weekday_label: String,
    /// Full Chinese date label (e.g. `2026年11月20日 周五`).
    pub long_label: String,
    /// Whether this workspace uses a fixed or manual host clock.
    pub is_manual: bool,
}

impl ClockSnapshotDto {
    /// Builds a clock snapshot DTO from a floating local datetime.
    pub(crate) fn from_local(dt: LocalDateTime, is_manual: bool) -> Self {
        Self {
            now: dt.to_string(),
            today: dt.date.to_string(),
            hour: u32::from(dt.time.hour),
            minute: u32::from(dt.time.minute),
            weekday: u32::from(dt.date.weekday()),
            weekday_label: dt.date.weekday_label().to_owned(),
            long_label: dt.date.long_label(),
            is_manual,
        }
    }
}

/// Counts of live (non-trashed) top-level workspace objects.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct WorkspaceStatusDto {
    /// Live Knowledge Base count.
    pub knowledge_bases: u64,
    /// Live Document count.
    pub documents: u64,
    /// Live Project count.
    pub projects: u64,
    /// Live Task count.
    pub tasks: u64,
    /// Live Quick Note count.
    pub quick_notes: u64,
}

impl From<WorkspaceStatus> for WorkspaceStatusDto {
    fn from(s: WorkspaceStatus) -> Self {
        Self {
            knowledge_bases: s.knowledge_bases as u64,
            documents: s.documents as u64,
            projects: s.projects as u64,
            tasks: s.tasks as u64,
            quick_notes: s.quick_notes as u64,
        }
    }
}

// ---------------------------------------------------------------------
// Tasks, subtasks, tags & projects
// ---------------------------------------------------------------------

/// Task workflow status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum TaskStatusDto {
    /// Not started.
    Todo,
    /// In progress.
    Doing,
    /// Completed.
    Done,
    /// Cancelled.
    Cancelled,
}

impl From<TaskStatus> for TaskStatusDto {
    fn from(s: TaskStatus) -> Self {
        match s {
            TaskStatus::Todo => Self::Todo,
            TaskStatus::Doing => Self::Doing,
            TaskStatus::Done => Self::Done,
            TaskStatus::Cancelled => Self::Cancelled,
        }
    }
}

impl From<TaskStatusDto> for TaskStatus {
    fn from(s: TaskStatusDto) -> Self {
        match s {
            TaskStatusDto::Todo => Self::Todo,
            TaskStatusDto::Doing => Self::Doing,
            TaskStatusDto::Done => Self::Done,
            TaskStatusDto::Cancelled => Self::Cancelled,
        }
    }
}

/// Task priority level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum PriorityDto {
    /// No priority set.
    None,
    /// Low priority.
    Low,
    /// Medium priority.
    Medium,
    /// High priority.
    High,
}

impl From<Priority> for PriorityDto {
    fn from(p: Priority) -> Self {
        match p {
            Priority::None => Self::None,
            Priority::Low => Self::Low,
            Priority::Medium => Self::Medium,
            Priority::High => Self::High,
        }
    }
}

impl From<PriorityDto> for Priority {
    fn from(p: PriorityDto) -> Self {
        match p {
            PriorityDto::None => Self::None,
            PriorityDto::Low => Self::Low,
            PriorityDto::Medium => Self::Medium,
            PriorityDto::High => Self::High,
        }
    }
}

/// A subtask item belonging to a Task.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct SubtaskDto {
    /// Unique subtask identifier.
    pub id: i64,
    /// Owning Task identifier.
    pub task_id: i64,
    /// Display title of the subtask.
    pub title: String,
    /// Whether the subtask is checked off.
    pub done: bool,
}

impl From<Subtask> for SubtaskDto {
    fn from(s: Subtask) -> Self {
        Self {
            id: s.id,
            task_id: s.task_id,
            title: s.title,
            done: s.done,
        }
    }
}

/// A cross-module tag attachable to Tasks, Documents, and Quick Notes.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct TagDto {
    /// Unique tag identifier.
    pub id: i64,
    /// Display name of the tag.
    pub name: String,
    /// Color token or hex string assigned to the tag.
    pub color: String,
}

impl From<Tag> for TagDto {
    fn from(t: Tag) -> Self {
        Self {
            id: t.id,
            name: t.name,
            color: t.color,
        }
    }
}

/// Lightweight Project reference embedded in Task rows.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct ProjectRefDto {
    /// Unique Project identifier.
    pub id: i64,
    /// Project display name.
    pub name: String,
    /// Project accent hex color.
    pub color: String,
}

impl From<ProjectRef> for ProjectRefDto {
    fn from(p: ProjectRef) -> Self {
        Self {
            id: p.id,
            name: p.name,
            color: p.color,
        }
    }
}

/// A Task entity with floating local Scheduled and Due date/times.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct TaskDto {
    /// Unique Task identifier.
    pub id: i64,
    /// Task title.
    pub title: String,
    /// Current workflow status.
    pub status: TaskStatusDto,
    /// Priority level.
    pub priority: PriorityDto,
    /// Optional free-form notes/memo body.
    pub memo: String,
    /// Owning Project identifier, or `null` if unassigned.
    #[prop(nullable)]
    pub project_id: Option<i64>,
    /// Assigned Milestone identifier, or `null` if unassigned.
    #[prop(nullable)]
    pub milestone_id: Option<i64>,
    /// Scheduled floating local date (`YYYY-MM-DD`), or `null`.
    #[prop(nullable)]
    pub scheduled_date: Option<String>,
    /// Scheduled floating local time (`HH:MM`), or `null`.
    #[prop(nullable)]
    pub scheduled_time: Option<String>,
    /// Due floating local date (`YYYY-MM-DD`), or `null`.
    #[prop(nullable)]
    pub due_date: Option<String>,
    /// Due floating local time (`HH:MM`), or `null`.
    #[prop(nullable)]
    pub due_time: Option<String>,
    /// Creation timestamp (`YYYY-MM-DD HH:MM`).
    pub created_at: String,
    /// Last modification timestamp (`YYYY-MM-DD HH:MM`).
    pub updated_at: String,
    /// Completion timestamp (`YYYY-MM-DD HH:MM`), or `null`.
    #[prop(nullable)]
    pub completed_at: Option<String>,
    /// Trash timestamp (`YYYY-MM-DD HH:MM`), or `null` when live.
    #[prop(nullable)]
    pub trashed_at: Option<String>,
}

impl From<Task> for TaskDto {
    fn from(t: Task) -> Self {
        Self {
            id: t.id,
            title: t.title,
            status: t.status.into(),
            priority: t.priority.into(),
            memo: t.memo,
            project_id: t.project_id,
            milestone_id: t.milestone_id,
            scheduled_date: t.scheduled_date.map(|d| d.to_string()),
            scheduled_time: t.scheduled_time.map(|tm| tm.to_string()),
            due_date: t.due_date.map(|d| d.to_string()),
            due_time: t.due_time.map(|tm| tm.to_string()),
            created_at: t.created_at,
            updated_at: t.updated_at,
            completed_at: t.completed_at,
            trashed_at: t.trashed_at,
        }
    }
}

/// A Task together with its attached tags, subtasks, and owning Project summary.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct TaskAggregateDto {
    /// Core Task fields.
    pub task: TaskDto,
    /// Tags attached to the Task.
    pub tags: Vec<TagDto>,
    /// Subtasks belonging to the Task.
    pub subtasks: Vec<SubtaskDto>,
    /// Owning Project summary, or `null` when unassigned.
    #[prop(nullable)]
    pub project: Option<ProjectRefDto>,
}

impl From<TaskAggregate> for TaskAggregateDto {
    fn from(agg: TaskAggregate) -> Self {
        Self {
            task: agg.task.into(),
            tags: agg.tags.into_iter().map(Into::into).collect(),
            subtasks: agg.subtasks.into_iter().map(Into::into).collect(),
            project: agg.project.map(Into::into),
        }
    }
}

/// Input payload for creating a new Task.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct NewTaskDto {
    /// Task title.
    pub title: String,
    /// Optional initial status (defaults to `todo`).
    pub status: Option<TaskStatusDto>,
    /// Optional initial priority (defaults to `none`).
    pub priority: Option<PriorityDto>,
    /// Optional Project identifier.
    pub project_id: Option<i64>,
    /// Optional Scheduled floating local date (`YYYY-MM-DD`).
    pub scheduled_date: Option<String>,
    /// Optional Scheduled floating local time (`HH:MM`).
    pub scheduled_time: Option<String>,
    /// Optional Due floating local date (`YYYY-MM-DD`).
    pub due_date: Option<String>,
    /// Optional Due floating local time (`HH:MM`).
    pub due_time: Option<String>,
}

impl NewTaskDto {
    /// Parses and converts the DTO into a domain `NewTask`.
    pub(crate) fn try_into_domain(self) -> Result<NewTask, String> {
        Ok(NewTask {
            title: self.title,
            status: self.status.map(Into::into),
            priority: self.priority.map(Into::into),
            project_id: self.project_id,
            scheduled_date: parse_opt_date(self.scheduled_date)?,
            scheduled_time: parse_opt_time(self.scheduled_time)?,
            due_date: parse_opt_date(self.due_date)?,
            due_time: parse_opt_time(self.due_time)?,
        })
    }
}

/// Partial update payload for an existing Task.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct TaskPatchDto {
    /// Replaces the Task title when provided.
    pub title: Option<String>,
    /// Replaces the Task status when provided.
    pub status: Option<TaskStatusDto>,
    /// Replaces the Task priority when provided.
    pub priority: Option<PriorityDto>,
    /// Replaces the Task memo when provided.
    pub memo: Option<String>,
    /// Sets or clears the owning Project identifier.
    pub project_id: Option<NullableIdPatch>,
    /// Sets or clears the assigned Milestone identifier.
    pub milestone_id: Option<NullableIdPatch>,
    /// Sets or clears the Scheduled floating local date (`YYYY-MM-DD`).
    pub scheduled_date: Option<NullableStringPatch>,
    /// Sets or clears the Scheduled floating local time (`HH:MM`).
    pub scheduled_time: Option<NullableStringPatch>,
    /// Sets or clears the Due floating local date (`YYYY-MM-DD`).
    pub due_date: Option<NullableStringPatch>,
    /// Sets or clears the Due floating local time (`HH:MM`).
    pub due_time: Option<NullableStringPatch>,
}

impl TaskPatchDto {
    /// Parses and converts the DTO into a domain `TaskPatch`.
    pub(crate) fn try_into_domain(self) -> Result<TaskPatch, String> {
        Ok(TaskPatch {
            title: self.title,
            status: self.status.map(Into::into),
            priority: self.priority.map(Into::into),
            memo: self.memo,
            project_id: self.project_id.map(NullableIdPatch::into_domain),
            milestone_id: self.milestone_id.map(NullableIdPatch::into_domain),
            scheduled_date: parse_date_patch(self.scheduled_date)?,
            scheduled_time: parse_time_patch(self.scheduled_time)?,
            due_date: parse_date_patch(self.due_date)?,
            due_time: parse_time_patch(self.due_time)?,
        })
    }
}

/// Mutually exclusive grouped Task view returned by `taskGroups`.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct TaskGroupsDto {
    /// Active overdue Tasks.
    pub overdue: Vec<TaskAggregateDto>,
    /// Active Tasks scheduled for today.
    pub today: Vec<TaskAggregateDto>,
    /// Active Tasks scheduled after today.
    pub upcoming: Vec<TaskAggregateDto>,
    /// Active Tasks with no Project, no Scheduled Date, and no Due Date.
    pub inbox: Vec<TaskAggregateDto>,
    /// Active Tasks with a Project but no Scheduled Date.
    pub unscheduled: Vec<TaskAggregateDto>,
    /// Completed Tasks.
    pub done: Vec<TaskAggregateDto>,
    /// Cancelled Tasks.
    pub cancelled: Vec<TaskAggregateDto>,
}

impl From<TaskGroups> for TaskGroupsDto {
    fn from(g: TaskGroups) -> Self {
        Self {
            overdue: g.overdue.into_iter().map(Into::into).collect(),
            today: g.today.into_iter().map(Into::into).collect(),
            upcoming: g.upcoming.into_iter().map(Into::into).collect(),
            inbox: g.inbox.into_iter().map(Into::into).collect(),
            unscheduled: g.unscheduled.into_iter().map(Into::into).collect(),
            done: g.done.into_iter().map(Into::into).collect(),
            cancelled: g.cancelled.into_iter().map(Into::into).collect(),
        }
    }
}

/// Project filter mode for grouped Task queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, JsObject)]
#[prop(tag = "kind")]
pub enum ProjectFilterDto {
    /// Include Tasks across all Projects and unassigned Tasks.
    All,
    /// Include only Tasks with no assigned Project.
    Unassigned,
    /// Include only Tasks belonging to `projectId`.
    Project {
        /// Project identifier to match.
        project_id: i64,
    },
}

impl From<ProjectFilterDto> for ProjectFilter {
    fn from(f: ProjectFilterDto) -> Self {
        match f {
            ProjectFilterDto::All => Self::All,
            ProjectFilterDto::Unassigned => Self::Unassigned,
            ProjectFilterDto::Project { project_id } => Self::Project(project_id),
        }
    }
}

/// Sort mode for grouped Task queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum TaskSortDto {
    /// Manual ordering.
    Manual,
    /// Ordered by creation timestamp.
    CreatedAt,
    /// Ordered by Due Date.
    DueDate,
    /// Ordered by priority (highest first).
    Priority,
}

impl From<TaskSortDto> for TaskSort {
    fn from(s: TaskSortDto) -> Self {
        match s {
            TaskSortDto::Manual => Self::Manual,
            TaskSortDto::CreatedAt => Self::CreatedAt,
            TaskSortDto::DueDate => Self::DueDate,
            TaskSortDto::Priority => Self::Priority,
        }
    }
}

/// Optional filter and sort specification for `taskGroups`.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct TaskQueryDto {
    /// Optional status filter.
    pub status: Option<TaskStatusDto>,
    /// Optional priority filter.
    pub priority: Option<PriorityDto>,
    /// Optional Project filter.
    pub project: Option<ProjectFilterDto>,
    /// Optional sort order (defaults to `manual`).
    pub sort: Option<TaskSortDto>,
}

impl TaskQueryDto {
    /// Converts to the domain `(TaskFilter, TaskSort)` pair.
    pub(crate) fn into_domain(self) -> (TaskFilter, TaskSort) {
        (
            TaskFilter {
                status: self.status.map(Into::into),
                priority: self.priority.map(Into::into),
                project: self.project.map(Into::into).unwrap_or(ProjectFilter::All),
            },
            self.sort.map(Into::into).unwrap_or(TaskSort::Manual),
        )
    }
}

// ---------------------------------------------------------------------
// Knowledge Bases & Catalog Nodes
// ---------------------------------------------------------------------

/// A Knowledge Base (book-style Document container).
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct KnowledgeBaseDto {
    /// Unique Knowledge Base identifier.
    pub id: i64,
    /// Knowledge Base title.
    pub name: String,
    /// Optional description text.
    pub description: String,
    /// Icon identifier or emoji.
    pub icon: String,
    /// Accent color hex string.
    pub color: String,
    /// Optional custom shelf grouping label.
    pub group_name: String,
    /// Whether the Knowledge Base is starred in Favorites.
    pub favorited: bool,
}

impl From<KnowledgeBase> for KnowledgeBaseDto {
    fn from(b: KnowledgeBase) -> Self {
        Self {
            id: b.id,
            name: b.name,
            description: b.description,
            icon: b.icon,
            color: b.color,
            group_name: b.group_name,
            favorited: b.favorited,
        }
    }
}

/// Partial update payload for a Knowledge Base.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct KnowledgeBasePatchDto {
    /// Replaces the Knowledge Base name when provided.
    pub name: Option<String>,
    /// Replaces the description when provided.
    pub description: Option<String>,
    /// Replaces the icon when provided.
    pub icon: Option<String>,
    /// Replaces the color when provided.
    pub color: Option<String>,
    /// Replaces the custom shelf grouping label when provided.
    pub group_name: Option<String>,
}

/// Live statistics for one Knowledge Base.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct BookStatsDto {
    /// Number of live Documents in the Knowledge Base.
    pub documents: u64,
    /// Total word count across live Documents.
    pub words: u64,
}

impl From<BookStats> for BookStatsDto {
    fn from(s: BookStats) -> Self {
        Self {
            documents: s.documents as u64,
            words: s.words as u64,
        }
    }
}

/// A node inside a Knowledge Base's Catalog tree.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct CatalogNodeDto {
    /// Unique Catalog Node identifier.
    pub id: i64,
    /// Owning Knowledge Base identifier.
    pub book_id: i64,
    /// Parent Catalog Node identifier, or `null` for root nodes.
    #[prop(nullable)]
    pub parent_id: Option<i64>,
    /// Attached Document identifier, or `null` for a pure grouping node.
    #[prop(nullable)]
    pub document_id: Option<i64>,
    /// Node title (synced automatically with attached Document titles).
    pub title: String,
    /// Whether child nodes are expanded in the catalog tree.
    pub expanded: bool,
    /// Whether the node is pinned to the top of its sibling level.
    pub pinned: bool,
    /// Last modification timestamp (`YYYY-MM-DD HH:MM`).
    pub updated_at: String,
}

impl From<CatalogNode> for CatalogNodeDto {
    fn from(n: CatalogNode) -> Self {
        Self {
            id: n.id,
            book_id: n.book_id,
            parent_id: n.parent_id,
            document_id: n.document_id,
            title: n.title,
            expanded: n.expanded,
            pinned: n.pinned,
            updated_at: n.updated_at,
        }
    }
}

/// One pre-order flattened row of a Knowledge Base catalog outline.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct CatalogEntryDto {
    /// Catalog Node data.
    pub node: CatalogNodeDto,
    /// Nesting depth (`0` for root entries).
    pub depth: u64,
}

impl From<CatalogEntry> for CatalogEntryDto {
    fn from(e: CatalogEntry) -> Self {
        Self {
            node: e.node.into(),
            depth: e.depth as u64,
        }
    }
}

// ---------------------------------------------------------------------
// Documents, References, Revisions & Promotions
// ---------------------------------------------------------------------

/// A Document owned strictly by one Knowledge Base.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentDto {
    /// Unique Document identifier.
    pub id: i64,
    /// Owning Knowledge Base identifier.
    pub book_id: i64,
    /// Document title.
    pub title: String,
    /// Document Markdown archive body.
    pub body: String,
    /// Last body commit timestamp (`YYYY-MM-DD HH:MM`).
    pub updated_at: String,
    /// Persisted word count computed with CJK-aware counting rules.
    pub word_count: u64,
    /// Monotonic optimistic-locking version counter.
    pub version: i64,
}

impl From<Document> for DocumentDto {
    fn from(d: Document) -> Self {
        Self {
            id: d.id,
            book_id: d.book_id,
            title: d.title,
            body: d.body,
            updated_at: d.updated_at,
            word_count: d.word_count,
            version: d.version,
        }
    }
}

/// User-saved custom Document template stored in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct CustomTemplateDto {
    /// Unique custom template identifier.
    pub id: i64,
    /// Display title of the template.
    pub title: String,
    /// Saved Markdown body inserted when creating a Document from this template.
    pub markdown: String,
    /// Creation timestamp (`YYYY-MM-DD HH:MM`).
    pub created_at: String,
    /// Last update timestamp (`YYYY-MM-DD HH:MM`).
    pub updated_at: String,
}

impl From<crate::domain::DocumentTemplate> for CustomTemplateDto {
    fn from(t: crate::domain::DocumentTemplate) -> Self {
        Self {
            id: t.id,
            title: t.title,
            markdown: t.markdown,
            created_at: t.created_at,
            updated_at: t.updated_at,
        }
    }
}

/// Metadata for a local image or attachment BLOB stored inside SQLite.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentAssetMetaDto {
    /// Unique asset identifier.
    pub id: i64,
    /// Owning Document identifier.
    pub document_id: i64,
    /// Original file name without directory components.
    pub file_name: String,
    /// MIME media type (for example `image/png` or `application/pdf`).
    pub mime_type: String,
    /// Byte length of the stored BLOB payload.
    pub byte_size: u64,
    /// Timestamp when the asset was stored (`YYYY-MM-DD HH:MM`).
    pub created_at: String,
}

impl From<crate::domain::DocumentAssetMeta> for DocumentAssetMetaDto {
    fn from(a: crate::domain::DocumentAssetMeta) -> Self {
        Self {
            id: a.id,
            document_id: a.document_id,
            file_name: a.file_name,
            mime_type: a.mime_type,
            byte_size: a.byte_size,
            created_at: a.created_at,
        }
    }
}

/// A saved snapshot revision of a Document.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentRevisionDto {
    /// Unique revision identifier.
    pub id: i64,
    /// Owning Document identifier.
    pub document_id: i64,
    /// Document title at snapshot time.
    pub title: String,
    /// Document body at snapshot time.
    pub body: String,
    /// Optional user-assigned version name (`null` for automatic snapshots).
    #[prop(nullable)]
    pub name: Option<String>,
    /// Timestamp when the revision was saved (`YYYY-MM-DD HH:MM`).
    pub created_at: String,
}

impl From<DocumentRevision> for DocumentRevisionDto {
    fn from(r: DocumentRevision) -> Self {
        Self {
            id: r.id,
            document_id: r.document_id,
            title: r.title,
            body: r.body,
            name: r.name,
            created_at: r.created_at,
        }
    }
}

/// An indexed reference row linking a Document to a Task, Document, Project, or date.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentReferenceDto {
    /// Unique reference identifier.
    pub id: i64,
    /// Source Document identifier.
    pub document_id: i64,
    /// Reference type (e.g. `taskCard`, `mention`).
    pub ref_type: String,
    /// Target entity kind (`task`, `document`, `project`, `date`).
    pub target_kind: String,
    /// Target identifier, or `null` for non-ID targets such as dates.
    #[prop(nullable)]
    pub target_id: Option<i64>,
    /// Display label captured when the reference was indexed.
    pub target_label: String,
    /// UTF-16 code unit offset in the Document body.
    pub position: i64,
}

impl From<DocumentReference> for DocumentReferenceDto {
    fn from(r: DocumentReference) -> Self {
        Self {
            id: r.id,
            document_id: r.document_id,
            ref_type: r.ref_type,
            target_kind: r.target_kind,
            target_id: r.target_id,
            target_label: r.target_label,
            position: r.position,
        }
    }
}

/// Atomic outcome of promoting a Document Checklist Item into a Linked Task Card.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct PromotionDto {
    /// Identifier of the newly created Task.
    pub task_id: i64,
    /// Updated Document containing the materialized `@task(id)` marker.
    pub document: DocumentDto,
    /// Indexed reference row for the Linked Task Card.
    pub reference: DocumentReferenceDto,
}

impl From<Promotion> for PromotionDto {
    fn from(p: Promotion) -> Self {
        Self {
            task_id: p.task_id,
            document: p.document.into(),
            reference: p.reference.into(),
        }
    }
}

/// A backlink referencing a target entity from a source Document.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentBacklinkDto {
    /// Reference index row details.
    pub reference: DocumentReferenceDto,
    /// Source Document identifier.
    pub source_document_id: i64,
    /// Source Document title.
    pub source_title: String,
    /// Whether the source Document is currently in Trash.
    pub source_trashed: bool,
}

impl From<DocumentBacklink> for DocumentBacklinkDto {
    fn from(b: DocumentBacklink) -> Self {
        Self {
            reference: b.reference.into(),
            source_document_id: b.source_document_id,
            source_title: b.source_title,
            source_trashed: b.source_trashed,
        }
    }
}

// ---------------------------------------------------------------------
// Projects & Milestones
// ---------------------------------------------------------------------

/// A Project with optional Knowledge Base or Catalog Node binding.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct ProjectDto {
    /// Unique Project identifier.
    pub id: i64,
    /// Project name.
    pub name: String,
    /// Project description.
    pub description: String,
    /// Accent hex color.
    pub color: String,
    /// Project emoji marker.
    pub emoji: String,
    /// Linked Knowledge Base identifier, or `null` when unbound.
    #[prop(nullable)]
    pub linked_book_id: Option<i64>,
    /// Optional linked grouping Catalog Node identifier, or `null`.
    #[prop(nullable)]
    pub linked_group_node_id: Option<i64>,
}

impl From<Project> for ProjectDto {
    fn from(p: Project) -> Self {
        Self {
            id: p.id,
            name: p.name,
            description: p.description,
            color: p.color,
            emoji: p.emoji,
            linked_book_id: p.linked_book_id,
            linked_group_node_id: p.linked_group_node_id,
        }
    }
}

/// Partial update payload for a Project.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct ProjectPatchDto {
    /// Replaces the Project name when provided.
    pub name: Option<String>,
    /// Replaces the description when provided.
    pub description: Option<String>,
    /// Replaces the color hex when provided.
    pub color: Option<String>,
    /// Replaces the emoji when provided.
    pub emoji: Option<String>,
    /// Sets or clears the linked Knowledge Base identifier.
    pub linked_book_id: Option<NullableIdPatch>,
    /// Sets or clears the linked grouping Catalog Node identifier.
    pub linked_group_node_id: Option<NullableIdPatch>,
}

impl ProjectPatchDto {
    /// Converts to the domain `ProjectPatch`.
    pub(crate) fn into_domain(self) -> ProjectPatch {
        ProjectPatch {
            name: self.name,
            description: self.description,
            color: self.color,
            emoji: self.emoji,
            linked_book_id: self.linked_book_id.map(NullableIdPatch::into_domain),
            linked_group_node_id: self.linked_group_node_id.map(NullableIdPatch::into_domain),
        }
    }
}

/// Binding mode when creating a new Project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, JsObject)]
#[prop(tag = "kind")]
pub enum ProjectBindingDto {
    /// Do not link any Knowledge Base.
    None,
    /// Link the entire existing Knowledge Base identified by `bookId`.
    Book {
        /// Knowledge Base identifier.
        book_id: i64,
    },
    /// Link the grouping Catalog Node identified by `nodeId`.
    Node {
        /// Grouping Catalog Node identifier.
        node_id: i64,
    },
    /// Atomically create and link a new same-named Knowledge Base.
    NewBook,
}

impl From<ProjectBindingDto> for ProjectBinding {
    fn from(b: ProjectBindingDto) -> Self {
        match b {
            ProjectBindingDto::None => Self::None,
            ProjectBindingDto::Book { book_id } => Self::Book(book_id),
            ProjectBindingDto::Node { node_id } => Self::Node(node_id),
            ProjectBindingDto::NewBook => Self::NewBook,
        }
    }
}

/// Resolved Document target for a bound Project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, JsObject)]
pub struct ProjectDocsTargetDto {
    /// Owning Knowledge Base identifier.
    pub book_id: i64,
    /// Optional scoped grouping Catalog Node identifier.
    #[prop(nullable)]
    pub group_node_id: Option<i64>,
}

impl From<ProjectDocsTarget> for ProjectDocsTargetDto {
    fn from(t: ProjectDocsTarget) -> Self {
        Self {
            book_id: t.book_id,
            group_node_id: t.group_node_id,
        }
    }
}

/// A Milestone inside a Project.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct MilestoneDto {
    /// Unique Milestone identifier.
    pub id: i64,
    /// Owning Project identifier.
    pub project_id: i64,
    /// Milestone title.
    pub title: String,
    /// Optional floating local target date (`YYYY-MM-DD`).
    #[prop(nullable)]
    pub target_date: Option<String>,
}

impl From<Milestone> for MilestoneDto {
    fn from(m: Milestone) -> Self {
        Self {
            id: m.id,
            project_id: m.project_id,
            title: m.title,
            target_date: m.target_date.map(|d| d.to_string()),
        }
    }
}

// ---------------------------------------------------------------------
// Quick Notes, Collections & Search
// ---------------------------------------------------------------------

/// Minimal Quick Note summary used by tag lookups and basic creation.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct QuickNoteDto {
    /// Unique Quick Note identifier.
    pub id: i64,
    /// Quick Note raw text content.
    pub content: String,
    /// Whether the note is pinned to the top.
    pub pinned: bool,
    /// Whether the note has been archived (e.g. converted to a Document).
    pub archived: bool,
}

impl From<QuickNote> for QuickNoteDto {
    fn from(n: QuickNote) -> Self {
        Self {
            id: n.id,
            content: n.content,
            pinned: n.pinned,
            archived: n.archived,
        }
    }
}

/// Full Quick Note row including timestamps and attached Tags.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct QuickNoteRowDto {
    /// Unique Quick Note identifier.
    pub id: i64,
    /// Quick Note raw text content.
    pub content: String,
    /// Whether the note is pinned.
    pub pinned: bool,
    /// Whether the note is archived.
    pub archived: bool,
    /// Creation timestamp (`YYYY-MM-DD HH:MM`).
    pub created_at: String,
    /// Last modification timestamp (`YYYY-MM-DD HH:MM`).
    pub updated_at: String,
    /// Tags attached to the Quick Note.
    pub tags: Vec<TagDto>,
}

impl From<QuickNoteRow> for QuickNoteRowDto {
    fn from(n: QuickNoteRow) -> Self {
        Self {
            id: n.id,
            content: n.content,
            pinned: n.pinned,
            archived: n.archived,
            created_at: n.created_at.to_string(),
            updated_at: n.updated_at.to_string(),
            tags: n.tags.into_iter().map(Into::into).collect(),
        }
    }
}

/// Kind of entity appearing in Favorites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum FavoriteKindDto {
    /// A Knowledge Base.
    Book,
    /// A Document.
    Document,
    /// A Project.
    Project,
}

impl From<FavoriteKind> for FavoriteKindDto {
    fn from(k: FavoriteKind) -> Self {
        match k {
            FavoriteKind::Book => Self::Book,
            FavoriteKind::Document => Self::Document,
            FavoriteKind::Project => Self::Project,
        }
    }
}

/// One row in the cross-module Favorites list.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct FavoriteEntryDto {
    /// Entity kind.
    pub kind: FavoriteKindDto,
    /// Entity identifier.
    pub id: i64,
    /// Display title.
    pub title: String,
    /// Owning Knowledge Base name for Documents (`null` otherwise).
    #[prop(nullable)]
    pub book_name: Option<String>,
    /// Last update timestamp (`YYYY-MM-DD HH:MM`).
    pub updated_at: String,
}

impl From<FavoriteEntry> for FavoriteEntryDto {
    fn from(e: FavoriteEntry) -> Self {
        Self {
            kind: e.kind.into(),
            id: e.id,
            title: e.title,
            book_name: e.book_name,
            updated_at: e.updated_at,
        }
    }
}

/// Tag usage counts across live Tasks, Documents, and Quick Notes.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct TagUsageDto {
    /// Tag record.
    pub tag: TagDto,
    /// Live Tasks carrying this Tag.
    pub tasks: u64,
    /// Live Documents carrying this Tag.
    pub documents: u64,
    /// Live Quick Notes carrying this Tag.
    pub notes: u64,
    /// Total live associations across all three modules.
    pub total: u64,
}

impl From<TagUsage> for TagUsageDto {
    fn from(u: TagUsage) -> Self {
        let total = u.total() as u64;
        Self {
            tag: u.tag.into(),
            tasks: u.tasks as u64,
            documents: u.documents as u64,
            notes: u.notes as u64,
            total,
        }
    }
}

/// Scope for recent Document queries on the Start page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum RecentScopeDto {
    /// Ordered by most recently edited.
    Edited,
    /// Ordered by most recently viewed.
    Viewed,
    /// Restricted to favorited Documents.
    Favorites,
}

impl From<RecentScopeDto> for RecentScope {
    fn from(s: RecentScopeDto) -> Self {
        match s {
            RecentScopeDto::Edited => Self::Edited,
            RecentScopeDto::Viewed => Self::Viewed,
            RecentScopeDto::Favorites => Self::Favorites,
        }
    }
}

/// One row of the Start page recent Documents list.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct RecentDocumentDto {
    /// Document identifier.
    pub id: i64,
    /// Document title.
    pub title: String,
    /// Owning Knowledge Base identifier.
    pub book_id: i64,
    /// Owning Knowledge Base name.
    pub book_name: String,
    /// Last modification timestamp (`YYYY-MM-DD HH:MM`).
    pub updated_at: String,
    /// Whether the Document is favorited.
    pub favorited: bool,
}

impl From<RecentDocument> for RecentDocumentDto {
    fn from(d: RecentDocument) -> Self {
        Self {
            id: d.id,
            title: d.title,
            book_id: d.book_id,
            book_name: d.book_name,
            updated_at: d.updated_at,
            favorited: d.favorited,
        }
    }
}

/// One lightweight `(id, title)` search hit.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct SearchHitDto {
    /// Matching entity identifier.
    pub id: i64,
    /// Title or preview text for the hit.
    pub title: String,
}

impl From<(i64, String)> for SearchHitDto {
    fn from((id, title): (i64, String)) -> Self {
        Self { id, title }
    }
}

/// Aggregated search hits across Documents, Tasks, Quick Notes, Knowledge Bases, and Projects.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct GlobalSearchResultDto {
    /// Matching Documents.
    pub documents: Vec<SearchHitDto>,
    /// Matching Tasks.
    pub tasks: Vec<SearchHitDto>,
    /// Matching Quick Notes.
    pub quick_notes: Vec<SearchHitDto>,
    /// Matching Knowledge Bases.
    pub knowledge_bases: Vec<SearchHitDto>,
    /// Matching Projects.
    pub projects: Vec<SearchHitDto>,
}

// ---------------------------------------------------------------------
// Backup inspection
// ---------------------------------------------------------------------

/// Result of inspecting a candidate SQLite backup file without modifying it.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct BackupInspectionDto {
    /// Whether the file is a valid, compatible Kanon workspace backup.
    pub valid: bool,
    /// Schema format version when recognized, or `null`.
    #[prop(nullable)]
    pub schema_version: Option<i64>,
    /// Live object counts when the backup is valid, or `null`.
    #[prop(nullable)]
    pub status: Option<WorkspaceStatusDto>,
    /// Error code/message when `valid` is `false`, or `null`.
    #[prop(nullable)]
    pub error: Option<String>,
}

// ---------------------------------------------------------------------
// Single-editor lock & auto-save coordination
// ---------------------------------------------------------------------

/// Save status of an active Document editor draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum EditorSaveStateDto {
    /// Draft matches the last committed SQLite row.
    Saved,
    /// Draft has uncommitted edits.
    Dirty,
    /// Last commit attempt failed with a non-conflict error.
    Failed,
    /// Optimistic-locking version conflict requires an explicit user choice.
    Conflict,
}

/// Snapshot of one active Document editor lock and draft state.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct EditorLockInfoDto {
    /// Work tab identifier owning the editor lock.
    pub tab_id: u32,
    /// Locked Document identifier.
    pub document_id: i64,
    /// Monotonic session identifier for this lock acquisition.
    pub session_id: u64,
    /// Current draft title.
    pub title: String,
    /// Current draft body.
    pub body: String,
    /// Stored Document version this draft is based on.
    pub base_version: i64,
    /// Conflicting current stored version when `saveState` is `conflict`, else `null`.
    #[prop(nullable)]
    pub conflict_version: Option<i64>,
    /// Current draft save state.
    pub save_state: EditorSaveStateDto,
    /// Whether the title field has an active IME composition.
    pub composing_title: bool,
    /// Whether the body editor has an active IME composition.
    pub composing_body: bool,
}

/// Result of attempting to acquire the single-editor lock for a Document.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
#[prop(tag = "outcome")]
pub enum EditorLockOutcomeDto {
    /// Lock was granted to the requesting tab.
    Granted {
        /// Active lock metadata.
        lock: EditorLockInfoDto,
    },
    /// Another tab already owns the editor lock for this Document.
    FocusOther {
        /// Tab identifier currently holding the lock.
        tab_id: u32,
    },
    /// Lock could not be granted (missing Document or tab already editing another Document).
    Unavailable {
        /// Human-readable reason explaining why the lock was refused.
        reason: String,
    },
}

/// Conflict resolution action chosen by the user for a stale Document draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum ConflictResolutionDto {
    /// Overwrite the newer stored Document with the current draft.
    Overwrite,
    /// Discard the draft and release the editor lock.
    Discard,
}

/// Guard check result before leaving, closing, or navigating a work tab.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LeaveTabCheckDto {
    /// Whether the tab may safely leave right now.
    pub can_leave: bool,
    /// Active Document identifier holding the lock, or `null`.
    #[prop(nullable)]
    pub document_id: Option<i64>,
    /// Whether the draft has uncommitted changes.
    pub dirty: bool,
    /// Whether an active IME composition blocks leaving.
    pub composing: bool,
    /// Whether an unresolved version conflict blocks leaving.
    pub has_conflict: bool,
    /// Human-readable reason when `canLeave` is `false`, or `null`.
    #[prop(nullable)]
    pub reason: Option<String>,
}

/// Outcome of flushing every active Document editor lock.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct FlushAllResultDto {
    /// Whether every active editor flushed cleanly.
    pub all_saved: bool,
    /// Identifiers of Documents that failed to flush or remain blocked.
    pub blocked_document_ids: Vec<i64>,
    /// First blocking reason encountered, or `null` when all saved.
    #[prop(nullable)]
    pub reason: Option<String>,
}

// ---------------------------------------------------------------------
// DocumentCanvas component DTOs
// ---------------------------------------------------------------------

/// Display mode of the standalone [`DocumentCanvas`] component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum DocumentCanvasMode {
    /// Distraction-free reading mode with interactive local Checklist Items.
    Read,
    /// Locked editing mode with formatting toolbar, auto-save, and checkpoints.
    Edit,
}

/// Paper width preset for [`DocumentCanvas`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum DocumentPaperWidth {
    /// Standard centered paper column (860 pt).
    Standard,
    /// Wide centered paper column (1120 pt).
    Wide,
}

/// One heading extracted from a Document's live editor session outline.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentHeadingDto {
    /// Zero-based ordinal among all top-level headings in document order.
    pub ordinal: u64,
    /// Heading depth (`1` through `6`).
    pub level: u64,
    /// Visible heading text.
    pub text: String,
}

/// Live state snapshot emitted by [`DocumentCanvas`] to its hosting TSX shell.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentCanvasStateDto {
    /// Active display mode (`read` or `edit`).
    pub mode: DocumentCanvasMode,
    /// Save state of the active editor draft (or `saved` in reading mode).
    pub save_state: EditorSaveStateDto,
    /// Whether either title or body has an active IME composition.
    pub composing: bool,
    /// Whether the Document has uncommitted edits.
    pub dirty: bool,
    /// Document title (draft title while editing, committed title while reading).
    pub title: String,
    /// Persisted Document word count.
    pub word_count: u64,
    /// Current committed optimistic-locking version number.
    pub version: i64,
    /// Conflicting stored version when `saveState` is `conflict`, else `null`.
    #[prop(nullable)]
    pub conflict_version: Option<i64>,
    /// Tab ID currently holding the single-editor lock for this Document, or `null`.
    #[prop(nullable)]
    pub locked_by_tab_id: Option<u32>,
    /// Whether the Document exists in SQLite (`false` if deleted or missing).
    pub exists: bool,
}

// ---------------------------------------------------------------------
// Runtime appearance & theme DTOs
// ---------------------------------------------------------------------

/// Metadata for one starter Document template shared by Rust and TSX.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DocumentTemplateDto {
    /// Localized template title.
    pub title: String,
    /// Ordered top-level section headings inserted into a blank Document.
    pub sections: Vec<String>,
    /// Pre-rendered Markdown body produced from `sections`.
    pub markdown: String,
}

/// Metadata for one curated main accent preset.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct AccentPresetDto {
    /// Preference key persisted in SQLite (`coral`, `green`, `cobalt`, `amber`, `violet`).
    pub key: String,
    /// Localized settings label.
    pub label: String,
    /// Primary marker hex color (both light and dark).
    pub marker: String,
    /// Readable `accent-ink` hex in light mode.
    pub ink_light: String,
    /// Readable `accent-ink` hex in dark mode.
    pub ink_dark: String,
    /// Soft wash hex in light mode.
    pub soft_light: String,
    /// Soft wash hex in dark mode.
    pub soft_dark: String,
    /// Checkmark color readable over `marker`.
    pub on_marker: String,
}

/// Metadata for one text-size preset.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TextSizePresetDto {
    /// Preference key persisted in SQLite (`standard`, `small`, `large`, `system`).
    pub key: String,
    /// Localized settings label.
    pub label: String,
    /// Engine font scale factor, or `null` when following the system scale.
    #[prop(nullable)]
    pub scale: Option<f64>,
}

/// Adaptive light/dark hex color pair.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct AdaptiveHexDto {
    /// Light mode hex color (`#rrggbb`).
    pub light: String,
    /// Dark mode hex color (`#rrggbb`).
    pub dark: String,
}

/// Derived WCAG AA accent tokens for an OS-reported accent color.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct DerivedAccentDto {
    /// Derived `accent` token pair.
    pub accent: AdaptiveHexDto,
    /// Derived `accent-ink` token pair meeting WCAG AA >= 4.5:1 against `soft`.
    pub ink: AdaptiveHexDto,
    /// Derived `accent-soft` token pair.
    pub soft: AdaptiveHexDto,
}

/// Options passed to `KanonRuntime.applyAppearance`.
#[derive(Debug, Clone, Default, PartialEq, Eq, JsObject)]
pub struct AppearanceOptionsDto {
    /// Accent preset key (`coral`, `green`, `cobalt`, `amber`, `violet`, or `system`).
    pub accent_key: Option<String>,
    /// UI font key (`system`, `rounded`, `serif`).
    pub ui_font_key: Option<String>,
    /// Density key (`comfortable`, `compact`).
    pub density_key: Option<String>,
    /// Text-size preset key (`standard`, `small`, `large`, `system`).
    pub text_size_key: Option<String>,
}

// ---------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------

pub(crate) fn parse_date(value: &str) -> Result<LocalDate, String> {
    LocalDate::parse(value)
        .ok_or_else(|| format!("[InvalidDateTime] invalid date {value:?}, want YYYY-MM-DD"))
}

pub(crate) fn parse_time(value: &str) -> Result<LocalTime, String> {
    LocalTime::parse(value)
        .ok_or_else(|| format!("[InvalidDateTime] invalid time {value:?}, want HH:MM"))
}

pub(crate) fn parse_datetime(value: &str) -> Result<LocalDateTime, String> {
    LocalDateTime::parse(value).ok_or_else(|| {
        format!("[InvalidDateTime] invalid datetime {value:?}, want YYYY-MM-DD HH:MM")
    })
}

fn parse_opt_date(value: Option<String>) -> Result<Option<LocalDate>, String> {
    value.as_deref().map(parse_date).transpose()
}

fn parse_opt_time(value: Option<String>) -> Result<Option<LocalTime>, String> {
    value.as_deref().map(parse_time).transpose()
}

fn parse_date_patch(
    patch: Option<NullableStringPatch>,
) -> Result<Option<Option<LocalDate>>, String> {
    match patch {
        None => Ok(None),
        Some(NullableStringPatch::Clear) => Ok(Some(None)),
        Some(NullableStringPatch::Set { value }) => Ok(Some(Some(parse_date(&value)?))),
    }
}

fn parse_time_patch(
    patch: Option<NullableStringPatch>,
) -> Result<Option<Option<LocalTime>>, String> {
    match patch {
        None => Ok(None),
        Some(NullableStringPatch::Clear) => Ok(Some(None)),
        Some(NullableStringPatch::Set { value }) => Ok(Some(Some(parse_time(&value)?))),
    }
}
