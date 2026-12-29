//! The thin NSH store the workbench binds to (spec: a thin reactive
//! projection layer over `Workspace`).
//!
//! Views never hold their own copies of Task state: every mutation flows
//! through these methods into `Workspace`, and the `bump` revision signal
//! re-runs the bound queries against the fresh snapshot.

use std::time::Duration;

use nsh_core::platform::Appearance;
use nsh_core::prelude::*;
use nsh_core::time::unix_ms;

use crate::domain::{
    DocumentRevision, LocalDate, LocalDateTime, NewTask, TaskAggregate, TaskGroups, TaskPatch,
    Workspace, WorkspaceError,
};

use super::ContextChoice;
use super::tabs::{ProjectSection, Route, TabStrip};

mod collections;
pub(crate) mod editor;
mod notes;
pub(crate) mod preferences;

/// The sidebar's persistence keys.
pub const PREF_SIDEBAR_COLLAPSED: &str = "sidebar_collapsed";
const PANEL_PREFS: [&str; 3] = [
    "context_panel_open",
    "context_document_panel_open",
    "context_other_panel_open",
];
const PREF_APPEARANCE: &str = "appearance";
pub(crate) const PREF_START_PAGE: &str = "start_page";
pub(crate) const PREF_CALENDAR_RANGE: &str = "calendar_range";
pub(crate) const PREF_CARRYOVER: &str = "show_carryover";
pub(crate) const PREF_WORD_COUNT: &str = "show_word_count";
pub(crate) const PREF_OUTLINE: &str = "show_outline";
pub(crate) const PREF_DOCUMENT_WIDTH: &str = "document_width";

/// What answering an Edit request means for the requesting tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditOutcome {
    /// The lock is (or was already) this tab's: switch to editing.
    Granted,
    /// Another tab holds the lock: focus the editing tab instead.
    FocusOther(u64),
    /// The Document is no longer available for editing.
    Unavailable,
}

/// A reading tab's request to jump to one of the document's headings,
/// answered by whichever tab shows that document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutlineRequest {
    pub tab_id: u64,
    /// Which heading among the body's headings, in document order.
    pub ordinal: usize,
    /// Bumped per request so repeats of the same heading re-fire.
    pub nonce: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ScenePanel {
    open: bool,
    choice: ContextChoice,
    task: Option<i64>,
}

/// Backing storage for a `Store`: either directly owned (`LegacyApp` and
/// headless Rust UI tests) or shared with a live `KanonWorkspace` entry in
/// `bridge::registry` (TSX hybrid mode via `LegacyRouteView`).
#[derive(Clone, Copy)]
enum WorkspaceHandle {
    Owned(Stored<Workspace>),
    Shared(u32),
}

impl WorkspaceHandle {
    fn with<R>(&self, f: impl FnOnce(&mut Workspace) -> R) -> R {
        match self {
            Self::Owned(stored) => stored.with(f),
            Self::Shared(id) => crate::bridge::registry::with_workspace_mut(*id, |entry| {
                f(&mut entry.workspace)
            })
            .expect("shared KanonWorkspace must remain live while Store is active"),
        }
    }

    fn shared_id(&self) -> Option<u32> {
        match self {
            Self::Owned(_) => None,
            Self::Shared(id) => Some(*id),
        }
    }
}

/// The app-level store: one `Workspace` behind signals.
#[derive(Clone, Copy)]
pub struct Store {
    workspace: WorkspaceHandle,
    now: Signal<LocalDateTime>,
    today: Memo<LocalDate>,
    appearance: Signal<Appearance>,
    preference_revision: Signal<u64>,
    /// Bumped after every workspace mutation so bound queries re-run.
    pub bump: Signal<u64>,
    /// The workbench tab strip (routes, per-tab history, pin state).
    pub strip: Signal<TabStrip>,
    pub sidebar_collapsed: Signal<bool>,
    /// The manual temporary expand while the responsive rules
    /// auto-collapse the outer sidebar (docs/ui-design.md §3.4).
    pub sidebar_temp_expand: Signal<bool>,
    panels: Signal<[ScenePanel; 3]>,
    panel_drawer: Signal<bool>,
    editors: editor::Editors,
    /// The reading tab's latest outline-jump request.
    pub outline_request: Signal<Option<OutlineRequest>>,
    /// The active page within Settings.
    pub(crate) settings_page: Signal<super::appearance::SettingsPage>,
    pub(super) search_open: Signal<bool>,
    pub(crate) create_open: Signal<Option<super::create::Create>>,
}

impl Store {
    pub fn new(workspace: Workspace) -> Self {
        let initial_now = workspace.now();
        let now = signal(initial_now);
        let today = computed(move || now.get().date);
        let startup = match workspace
            .preference(PREF_START_PAGE)
            .ok()
            .flatten()
            .as_deref()
        {
            Some("start") => Route::Start,
            Some("tasks") => Route::Tasks,
            Some("calendar") => Route::Calendar,
            Some("notes") => Route::QuickNotes,
            _ => Route::Today,
        };
        let sidebar_collapsed = workspace
            .preference(PREF_SIDEBAR_COLLAPSED)
            .ok()
            .flatten()
            .is_some_and(|v| v == "true");
        let panels = std::array::from_fn(|i| ScenePanel {
            open: match workspace
                .preference(PANEL_PREFS[i])
                .ok()
                .flatten()
                .as_deref()
            {
                Some("true") => true,
                Some("false") => false,
                _ => i == 0,
            },
            choice: ContextChoice::Auto,
            task: None,
        });
        let appearance = match workspace
            .preference(PREF_APPEARANCE)
            .ok()
            .flatten()
            .as_deref()
        {
            Some("light") => Appearance::Light,
            Some("dark") => Appearance::Dark,
            _ => Appearance::System,
        };
        if appearance != Appearance::System {
            nsh_core::element::set_color_scheme(appearance);
        }
        Self {
            workspace: WorkspaceHandle::Owned(stored(workspace)),
            now,
            today,
            appearance: signal(appearance),
            preference_revision: signal(0),
            bump: signal(0),
            strip: signal(TabStrip::new(startup, initial_now.date)),
            sidebar_collapsed: signal(sidebar_collapsed),
            sidebar_temp_expand: signal(false),
            panels: signal(panels),
            panel_drawer: signal(false),
            editors: editor::Editors::new(),
            outline_request: signal(None),
            settings_page: signal(super::appearance::SettingsPage::General),
            search_open: signal(false),
            create_open: signal(None),
        }
    }

    /// Creates a store backed by an existing `KanonWorkspace` entry in
    /// `bridge::registry`, used by temporary `LegacyRouteView` wrappers in
    /// hybrid mode so TSX and Rust share one SQLite connection and one revision
    /// stream without conflicting locks or duplicated databases.
    pub(crate) fn new_shared(
        workspace_id: u32,
        tab_id: u64,
        route: Route,
        initial_date: Option<LocalDate>,
    ) -> Option<Self> {
        let (initial_now, appearance, sidebar_collapsed, panel_open_flags) =
            crate::bridge::registry::with_workspace(workspace_id, |entry| {
                let ws = &entry.workspace;
                let now = entry.clock.now();
                let appearance = match ws.preference(PREF_APPEARANCE).ok().flatten().as_deref() {
                    Some("light") => Appearance::Light,
                    Some("dark") => Appearance::Dark,
                    _ => Appearance::System,
                };
                let sidebar_collapsed = ws
                    .preference(PREF_SIDEBAR_COLLAPSED)
                    .ok()
                    .flatten()
                    .is_some_and(|v| v == "true");
                let flags = [
                    match ws.preference(PANEL_PREFS[0]).ok().flatten().as_deref() {
                        Some("true") => true,
                        Some("false") => false,
                        _ => true,
                    },
                    ws.preference(PANEL_PREFS[1]).ok().flatten().as_deref() == Some("true"),
                    ws.preference(PANEL_PREFS[2]).ok().flatten().as_deref() == Some("true"),
                ];
                (now, appearance, sidebar_collapsed, flags)
            })
            .ok()?;

        let now = signal(initial_now);
        let today = computed(move || now.get().date);
        let mut strip = TabStrip::new(route, initial_date.unwrap_or(initial_now.date));
        strip.tabs[0].id = tab_id;
        let panels = std::array::from_fn(|i| ScenePanel {
            open: panel_open_flags[i],
            choice: ContextChoice::Auto,
            task: None,
        });
        Some(Self {
            workspace: WorkspaceHandle::Shared(workspace_id),
            now,
            today,
            appearance: signal(appearance),
            preference_revision: signal(0),
            bump: signal(0),
            strip: signal(strip),
            sidebar_collapsed: signal(sidebar_collapsed),
            sidebar_temp_expand: signal(false),
            panels: signal(panels),
            panel_drawer: signal(false),
            editors: editor::Editors::new(),
            outline_request: signal(None),
            settings_page: signal(super::appearance::SettingsPage::General),
            search_open: signal(false),
            create_open: signal(None),
        })
    }

    /// Synchronizes local `bump` and `preference_revision` when the shared
    /// `KanonWorkspace` revision signal advances from TSX mutations.
    pub(crate) fn sync_from_shared_revision(&self) {
        self.bump.update(|value| *value += 1);
        self.preference_revision.update(|value| *value += 1);
    }

    /// Synchronizes local `now` when the shared `KanonWorkspace` clock updates.
    pub(crate) fn sync_clock_from_shared(&self, now: LocalDateTime) {
        self.now.set(now);
    }

    /// Updates the local panel-open flags without persisting or bumping shared revision.
    pub(crate) fn sync_panel_open_from_host(&self, open: bool) {
        let scene = self.panel_scene();
        self.panels.update(|panels| panels[scene].open = open);
    }

    /// Clears any local selected task after forwarding `OpenTask` to the TSX shell.
    pub(crate) fn clear_local_task_selection(&self) {
        self.panels.update(|panels| {
            for panel in panels.iter_mut() {
                panel.task = None;
            }
        });
    }

    fn notify_shared_revision(&self) {
        if let Some(id) = self.workspace.shared_id() {
            let _ = crate::bridge::registry::with_workspace_mut(id, |entry| {
                entry.bump_revision();
            });
        }
    }

    pub(super) fn watch_clock(&self) {
        const MINUTE_MS: f64 = 60_000.0;
        let store = *self;
        let refresh = move || store.now.set(store.workspace.with(|ws| ws.now()));
        effect(move || {
            // Re-read and realign after either a system wake or a lifecycle change.
            wake_count();
            lifecycle();
            let task = spawn(async move {
                refresh();
                loop {
                    let delay_ms = MINUTE_MS - unix_ms().rem_euclid(MINUTE_MS);
                    timer(Duration::from_secs_f64(delay_ms / 1_000.0)).await;
                    refresh();
                }
            });
            cleanup(move || task.cancel());
        });
    }

    // ------------------------------------------------------------------
    // Reads (bindings re-run on the workspace revision or relevant time)
    // ------------------------------------------------------------------

    pub fn now(&self) -> LocalDateTime {
        self.now.get()
    }

    pub(crate) fn today(&self) -> LocalDate {
        self.today.get()
    }

    pub fn tasks_for_date(&self, date: LocalDate) -> Vec<TaskAggregate> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.tasks_for_date(date).unwrap_or_default())
    }

    pub fn task(&self, id: i64) -> Option<TaskAggregate> {
        self.bump.get();
        self.workspace.with(|ws| ws.task(id).unwrap_or_default())
    }

    pub fn task_groups(&self) -> TaskGroups {
        self.bump.get();
        let now = self.now();
        self.workspace
            .with(|ws| ws.task_groups_at(now).unwrap_or_default())
    }

    pub fn inbox_count(&self) -> usize {
        self.bump.get();
        self.workspace
            .with(|ws| ws.inbox_count().unwrap_or_default())
    }

    /// The Data & Backup page's 本地工作区状态 card: live counts of the
    /// Knowledge Bases, Documents, Projects, Tasks and Quick Notes
    /// (docs/ui-design.md §4.7); trashed objects do not count.
    pub fn workspace_status(&self) -> crate::domain::WorkspaceStatus {
        self.bump.get();
        self.workspace
            .with(|ws| ws.workspace_status().unwrap_or_default())
    }

    pub fn db_path(&self) -> Option<String> {
        self.workspace.with(|ws| ws.db_path())
    }

    pub(crate) fn open_settings_page(&self, page: super::appearance::SettingsPage) {
        self.settings_page.set(page);
        self.open_or_focus(Route::Settings);
    }

    pub fn upcoming_tasks(&self) -> Vec<TaskAggregate> {
        self.bump.get();
        let today = self.today();
        self.workspace
            .with(|ws| ws.upcoming_tasks_after(today).unwrap_or_default())
    }

    pub fn projects(&self) -> Vec<crate::domain::Project> {
        self.bump.get();
        self.workspace.with(|ws| ws.projects().unwrap_or_default())
    }

    /// Looks up the active Project behind a display or edit route.
    pub fn project(&self, id: i64) -> Option<crate::domain::Project> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.active_project(id).unwrap_or_default())
    }

    /// A Project's Milestones in display order.
    pub fn milestones(&self, project_id: i64) -> Vec<crate::domain::Milestone> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.milestones(project_id).unwrap_or_default())
    }

    /// Every non-trashed Task assigned to the Project, in status order.
    pub fn project_tasks(&self, project_id: i64) -> Vec<TaskAggregate> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.project_tasks(project_id).unwrap_or_default())
    }

    /// The sidebar badge: active (`todo`/`doing`) tasks of the Project.
    pub fn project_open_count(&self, project_id: i64) -> usize {
        self.project_tasks(project_id)
            .iter()
            .filter(|aggregate| aggregate.task.status.is_active())
            .count()
    }

    /// Where the Project's Documents live (ADR-0001); `None` = unbound.
    pub fn project_document_target(
        &self,
        project_id: i64,
    ) -> Option<crate::domain::ProjectDocsTarget> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.project_document_target(project_id).unwrap_or_default())
    }

    /// Whether the book or grouping node a project uses is in Trash.
    pub fn project_link_in_trash(&self, project_id: i64) -> bool {
        self.project_document_target(project_id)
            .is_some_and(|target| {
                self.book_in_trash(target.book_id)
                    || target
                        .group_node_id
                        .is_some_and(|id| self.catalog_node_is_trashed(id))
            })
    }

    pub fn book_in_trash(&self, id: i64) -> bool {
        self.bump.get();
        self.workspace
            .with(|ws| ws.knowledge_base_is_trashed(id).unwrap_or(false))
    }

    pub fn catalog_node_is_trashed(&self, id: i64) -> bool {
        self.bump.get();
        self.workspace
            .with(|ws| ws.catalog_node_is_trashed(id).unwrap_or(false))
    }

    /// One Catalog Node regardless of its Trash state (labels and
    /// breadcrumbs).
    pub fn catalog_node(&self, id: i64) -> Option<crate::domain::CatalogNode> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.catalog_node(id).unwrap_or_default())
    }

    /// The Trash screen's project rows.
    pub fn trashed_projects(&self) -> Vec<crate::domain::Project> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.trashed_projects().unwrap_or_default())
    }

    /// The Trash screen's catalog node rows (subtree roots, all books).
    pub fn trashed_catalog_nodes_all(&self) -> Vec<crate::domain::CatalogNode> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.trashed_catalog_nodes_all().unwrap_or_default())
    }

    /// The Overview's 关联文档 metric: live documents in the linked scope.
    pub fn project_document_count(&self, project_id: i64) -> usize {
        self.bump.get();
        self.workspace
            .with(|ws| ws.project_document_count(project_id).unwrap_or_default())
    }

    /// One-click binding: creates the same-named Knowledge Base and binds
    /// the Project to it (ADR-0001).
    pub fn bind_project_new_book(&self, project_id: i64) -> bool {
        if !self.finish_project_editors(project_id) {
            return false;
        }
        match self.workspace.with(|ws| ws.bind_new_book(project_id)) {
            Ok(_) => {
                self.clear_project_documents(project_id);
                self.bump();
                true
            }
            Err(err) => {
                log::warn!("bind new book to project {project_id} failed: {err}");
                false
            }
        }
    }

    pub fn carryover_count(&self) -> usize {
        self.bump.get();
        let today = self.today();
        self.workspace
            .with(|ws| ws.carryover_count_before(today).unwrap_or_default())
    }

    pub(crate) fn carryover_task_ids(&self) -> Vec<i64> {
        self.bump.get();
        let today = self.today();
        self.workspace
            .with(|ws| ws.carryover_task_ids_before(today).unwrap_or_default())
    }

    // ------------------------------------------------------------------
    // Knowledge Base and catalog reads
    // ------------------------------------------------------------------

    pub fn knowledge_bases(&self) -> Vec<crate::domain::KnowledgeBase> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.knowledge_bases().unwrap_or_default())
    }

    pub fn knowledge_base(&self, id: i64) -> Option<crate::domain::KnowledgeBase> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.knowledge_base(id).unwrap_or_default())
    }

    pub fn book_stats(&self, id: i64) -> crate::domain::BookStats {
        self.bump.get();
        self.workspace
            .with(|ws| ws.book_stats(id).unwrap_or_default())
    }

    pub fn catalog_outline(&self, book_id: i64) -> Vec<crate::domain::CatalogEntry> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.catalog_outline(book_id).unwrap_or_default())
    }

    /// The catalog sidebar's restore section rows.
    pub fn trashed_catalog_nodes(&self, book_id: i64) -> Vec<crate::domain::CatalogNode> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.trashed_catalog_nodes(book_id).unwrap_or_default())
    }

    pub fn document(&self, id: i64) -> Option<crate::domain::Document> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.document(id).unwrap_or_default())
    }

    pub fn catalog_node_of_document(&self, document_id: i64) -> Option<crate::domain::CatalogNode> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.catalog_node_of_document(document_id).unwrap_or_default())
    }

    /// The Document's indexed references (Linked Task Cards and `@`
    /// mentions), anchor order.
    pub fn document_references(&self, document_id: i64) -> Vec<crate::domain::DocumentReference> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.document_references(document_id).unwrap_or_default())
    }

    /// References from any Document targeting this Document or Task (the
    /// right panel's backlinks section).
    pub fn document_backlinks(&self, document_id: i64) -> Vec<crate::domain::DocumentBacklink> {
        self.bump.get();
        self.workspace.with(|ws| {
            ws.documents_referencing("document", document_id)
                .unwrap_or_default()
        })
    }

    /// Live documents that embed this task, newest first, once per document.
    pub(crate) fn task_documents(&self, task_id: i64, limit: Option<i64>) -> Vec<(i64, String)> {
        self.bump.get();
        self.workspace.with(|workspace| {
            workspace
                .task_card_documents(task_id, limit)
                .unwrap_or_default()
        })
    }

    /// Documents whose title matches `query` (the `@` mention menu).
    pub fn document_titles_matching(&self, query: &str, limit: usize) -> Vec<(i64, String)> {
        self.bump.get();
        self.workspace.with(|ws| {
            ws.document_titles_matching(query, limit)
                .unwrap_or_default()
        })
    }

    /// The Trash screen's task section.
    pub fn trashed_tasks(&self) -> Vec<TaskAggregate> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.trashed_tasks().unwrap_or_default())
    }

    /// Every live (non-trashed) Task, whatever its group — the Linked
    /// Task Card picker's candidate list.
    pub fn live_tasks(&self) -> Vec<TaskAggregate> {
        self.bump.get();
        let groups = self
            .workspace
            .with(|ws| ws.task_groups().unwrap_or_default());
        let mut all = Vec::new();
        for list in groups.lists() {
            all.extend(list.iter().cloned());
        }
        all
    }

    /// The tab/sidebar label for a route: book and document routes take
    /// their live names, everything else its static title.
    pub fn route_title(&self, route: &Route) -> String {
        self.bump.get();
        match route {
            Route::Book(id) => self
                .workspace
                .with(|ws| ws.knowledge_base(*id).ok().flatten())
                .map(|kb| kb.name)
                .unwrap_or_else(|| route.title()),
            Route::Document(id) => self
                .workspace
                .with(|ws| ws.document(*id).ok().flatten())
                .map(|doc| doc.title)
                .unwrap_or_else(|| route.title()),
            Route::Project(id) => self
                .project(*id)
                .map(|project| project.name)
                .unwrap_or_else(|| route.title()),
            Route::Tag(id) => self
                .tag_name(*id)
                .map_or_else(|| route.title(), |name| format!("#{name}")),
            Route::ProjectEditor(Some(id)) => self
                .project(*id)
                .map(|project| format!("编辑 {}", project.name))
                .unwrap_or_else(|| route.title()),
            other => other.title(),
        }
    }

    // ------------------------------------------------------------------
    // Task commands
    // ------------------------------------------------------------------

    /// Creates a Task scheduled for `date` (the quick-add row of Today).
    pub fn create_task_on(&self, date: LocalDate, title: &str) -> Option<i64> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let result = self.workspace.with(|ws| {
            ws.create_task(&NewTask {
                title: title.to_owned(),
                scheduled_date: Some(date),
                ..Default::default()
            })
        });
        match result {
            Ok(aggregate) => {
                self.bump();
                Some(aggregate.task.id)
            }
            Err(err) => {
                log::warn!("create task failed: {err}");
                None
            }
        }
    }

    /// Creates an Inbox task (no Project, no dates).
    pub fn create_inbox_task(&self, title: &str) -> Option<i64> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let result = self.workspace.with(|ws| {
            ws.create_task(&NewTask {
                title: title.to_owned(),
                ..Default::default()
            })
        });
        match result {
            Ok(aggregate) => {
                self.bump();
                Some(aggregate.task.id)
            }
            Err(err) => {
                log::warn!("create inbox task failed: {err}");
                None
            }
        }
    }

    /// The quick circle: strictly `done ↔ todo`.
    pub fn toggle_circle(&self, id: i64) {
        match self.workspace.with(|ws| ws.toggle_task_circle(id)) {
            Ok(task) if task.status == crate::domain::TaskStatus::Done => {
                self.play_completion_sound()
            }
            Ok(_) => (),
            Err(err) => log::warn!("toggle task {id} failed: {err}"),
        }
        self.bump();
    }

    pub fn update_task(&self, id: i64, patch: &TaskPatch) {
        use crate::domain::TaskStatus;
        let result = self.workspace.with(|ws| {
            let completing = patch.status == Some(TaskStatus::Done)
                && ws
                    .task(id)?
                    .is_some_and(|previous| previous.task.status != TaskStatus::Done);
            ws.update_task(id, patch).map(|_| completing)
        });
        match result {
            Ok(true) => self.play_completion_sound(),
            Ok(false) => (),
            Err(err) => log::warn!("update task {id} failed: {err}"),
        }
        self.bump();
    }

    /// Moves a Task to Trash (with its detail panel closed). Documents
    /// referencing it keep their Linked Task Cards; the cards render the
    /// removed-task placeholder until a restore (ADR-0002).
    pub fn trash_task(&self, id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.move_task_to_trash(id)) {
            log::warn!("trash task {id} failed: {err}");
        }
        self.clear_task_from_panels(id);
        self.bump();
    }

    /// Restores a Task from Trash: its Linked Task Cards go live again.
    pub fn restore_task(&self, id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.restore_task(id)) {
            log::warn!("restore task {id} failed: {err}");
        }
        self.bump();
    }

    /// Permanently deletes a Task (from the Trash screen). Reference
    /// rows survive as invalid placeholders.
    pub fn delete_task_permanent(&self, id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.delete_task_permanent(id)) {
            log::warn!("delete task {id} failed: {err}");
        }
        self.clear_task_from_panels(id);
        self.bump();
    }

    /// Carryover (GLOSSARY): past active tasks move onto today, keeping
    /// their Due Date/Time. Returns how many moved.
    pub fn carryover(&self) -> usize {
        let moved = self.workspace.with(|ws| ws.carryover().unwrap_or_default());
        if moved > 0 {
            self.bump();
        }
        moved
    }

    pub fn add_subtask(&self, task_id: i64, title: &str) {
        if title.trim().is_empty() {
            return;
        }
        if let Err(err) = self
            .workspace
            .with(|ws| ws.add_subtask(task_id, title.trim()))
        {
            log::warn!("add subtask failed: {err}");
        }
        self.bump();
    }

    pub fn set_subtask_done(&self, subtask_id: i64, done: bool) {
        if let Err(err) = self
            .workspace
            .with(|ws| ws.set_subtask_done(subtask_id, done))
        {
            log::warn!("set subtask {subtask_id} failed: {err}");
        }
        self.bump();
    }

    pub fn remove_subtask(&self, subtask_id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.remove_subtask(subtask_id)) {
            log::warn!("remove subtask {subtask_id} failed: {err}");
        }
        self.bump();
    }

    /// Attaches a Tag (creating it on first use) to a Task.
    pub fn add_tag(&self, task_id: i64, name: &str) {
        let name = name.trim().trim_start_matches('#');
        if name.is_empty() {
            return;
        }
        let result = self.workspace.with(|ws| {
            let tag = ws.ensure_tag(name)?;
            ws.attach_tag(task_id, tag.id)
        });
        if let Err(err) = result {
            log::warn!("add tag {name} failed: {err}");
        }
        self.bump();
    }

    pub fn remove_tag(&self, task_id: i64, tag_id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.detach_tag(task_id, tag_id)) {
            log::warn!("remove tag failed: {err}");
        }
        self.bump();
    }

    // ------------------------------------------------------------------
    // Knowledge Base and catalog commands
    // ------------------------------------------------------------------

    /// Creates a Knowledge Base and lands on its book home. Returns the id.
    pub fn create_knowledge_base(&self, name: &str) -> Option<i64> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let result = self.workspace.with(|ws| ws.create_knowledge_base(name));
        match result {
            Ok(kb) => {
                self.bump();
                Some(kb.id)
            }
            Err(err) => {
                log::warn!("create knowledge base failed: {err}");
                None
            }
        }
    }

    pub fn update_knowledge_base(&self, id: i64, patch: &crate::domain::KnowledgeBasePatch) {
        if let Err(err) = self
            .workspace
            .with(|ws| ws.update_knowledge_base(id, patch))
        {
            log::warn!("update knowledge base {id} failed: {err}");
        }
        self.bump();
    }

    pub fn set_kb_favorite(&self, id: i64, favorited: bool) {
        if let Err(err) = self
            .workspace
            .with(|ws| ws.set_knowledge_base_favorite(id, favorited))
        {
            log::warn!("favorite knowledge base {id} failed: {err}");
        }
        self.bump();
    }

    /// Trashes a book's whole subtree and closes the tabs that showed it
    /// (they fall back to the shelf).
    pub fn trash_knowledge_base(&self, id: i64) {
        let store = *self;
        if !self.editor_input_ready(move || store.trash_knowledge_base(id)) {
            return;
        }
        if !self.finish_matching_editors(|draft| draft.book_id == id) {
            return;
        }
        if let Err(err) = self.workspace.with(|ws| ws.trash_knowledge_base(id)) {
            log::warn!("trash knowledge base {id} failed: {err}");
            return;
        }
        self.strip.update(|strip| {
            for tab in &mut strip.tabs {
                let stale = match &tab.current {
                    Route::Book(book) => *book == id,
                    Route::Document(doc) => self
                        .workspace
                        .with(|ws| ws.document(*doc).ok().flatten())
                        .is_some_and(|doc| doc.book_id == id),
                    _ => false,
                };
                if stale {
                    let open_doc = match &tab.current {
                        Route::Document(doc) => Some(*doc),
                        _ => None,
                    };
                    tab.navigate(Route::KnowledgeBases);
                    tab.purge_route(&Route::Book(id));
                    if let Some(doc) = open_doc {
                        tab.purge_route(&Route::Document(doc));
                    }
                }
            }
        });
        self.bump();
    }

    pub fn restore_knowledge_base(&self, id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.restore_knowledge_base(id)) {
            log::warn!("restore knowledge base {id} failed: {err}");
        }
        self.bump();
    }

    /// The Trash screen's rows.
    pub fn trashed_knowledge_bases(&self) -> Vec<crate::domain::KnowledgeBase> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.trashed_knowledge_bases().unwrap_or_default())
    }

    /// Permanently deletes a trashed Knowledge Base (not undoable).
    pub fn delete_knowledge_base_permanent(&self, id: i64) {
        if let Err(err) = self
            .workspace
            .with(|ws| ws.delete_knowledge_base_permanent(id))
        {
            log::warn!("delete knowledge base {id} failed: {err}");
        }
        self.bump();
    }

    /// Creates a Document at the top of its level (the catalog's top `+`);
    /// `parent` nests it under that node. Returns the new document id.
    pub fn create_document_in(
        &self,
        book_id: i64,
        parent: Option<i64>,
        title: &str,
    ) -> Option<i64> {
        self.create_document_with_body_in(book_id, parent, title, "")
    }

    pub(crate) fn create_document_with_body_in(
        &self,
        book_id: i64,
        parent: Option<i64>,
        title: &str,
        body: &str,
    ) -> Option<i64> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let result = self
            .workspace
            .with(|ws| ws.create_document_with_body(book_id, parent, title, body));
        match result {
            Ok(doc) => {
                self.bump();
                Some(doc.id)
            }
            Err(err) => {
                log::warn!("create document failed: {err}");
                None
            }
        }
    }

    /// Creates a grouping Catalog Node at the top of its level. Returns
    /// the new node id.
    pub fn create_group_in(&self, book_id: i64, parent: Option<i64>, title: &str) -> Option<i64> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let result = self
            .workspace
            .with(|ws| ws.create_catalog_node(book_id, parent, title));
        match result {
            Ok(node) => {
                self.bump();
                Some(node.id)
            }
            Err(err) => {
                log::warn!("create catalog node failed: {err}");
                None
            }
        }
    }

    /// A live editor owns the title as well as the body. Rename there
    /// instead of overwriting its draft from a different surface.
    pub fn rename_catalog_node(&self, id: i64, title: &str) -> bool {
        let editors = self.editors;
        let result = self.workspace.with(|ws| {
            if let Some(document_id) = ws.catalog_node(id)?.and_then(|node| node.document_id)
                && editors.document(document_id).is_some()
            {
                return Ok(false);
            }
            ws.rename_catalog_node(id, title)
        });
        match result {
            Ok(changed) => {
                if changed {
                    self.bump();
                }
                changed
            }
            Err(error) => {
                log::warn!("rename catalog node {id} failed: {error}");
                false
            }
        }
    }

    /// Drag/move reparenting. Returns false (and changes nothing) when
    /// the move would create a cycle or cross books.
    pub fn move_catalog_node(&self, id: i64, parent: Option<i64>, index: usize) -> bool {
        let result = self
            .workspace
            .with(|ws| ws.move_catalog_node(id, parent, index));
        match result {
            Ok(()) => {
                self.bump();
                true
            }
            Err(err) => {
                log::warn!("move catalog node {id} failed: {err}");
                false
            }
        }
    }

    pub fn set_node_expanded(&self, id: i64, expanded: bool) {
        if let Err(err) = self
            .workspace
            .with(|ws| ws.set_catalog_node_expanded(id, expanded))
        {
            log::warn!("set node {id} expanded failed: {err}");
        }
        self.bump();
    }

    /// The catalog sidebar's expand/collapse-all.
    pub fn set_catalog_expanded_all(&self, book_id: i64, expanded: bool) {
        if let Err(err) = self
            .workspace
            .with(|ws| ws.set_catalog_expanded_all(book_id, expanded))
        {
            log::warn!("set catalog expanded-all failed: {err}");
        }
        self.bump();
    }

    pub fn trash_catalog_node(&self, id: i64) {
        let store = *self;
        if !self.editor_input_ready(move || store.trash_catalog_node(id)) {
            return;
        }
        if !self.finish_catalog_editors(id) {
            return;
        }
        if let Err(err) = self.workspace.with(|ws| ws.trash_catalog_node(id)) {
            log::warn!("trash catalog node {id} failed: {err}");
            return;
        }
        // A document tab whose tree row just disappeared falls back to
        // its book home.
        self.strip.update(|strip| {
            for tab in &mut strip.tabs {
                if let Route::Document(doc_id) = &tab.current {
                    let book = self
                        .workspace
                        .with(|ws| ws.document(*doc_id).ok().flatten())
                        .map(|doc| doc.book_id);
                    let visible = book.and_then(|book_id| {
                        self.workspace
                            .with(|ws| ws.catalog_outline(book_id).ok())
                            .map(|outline| {
                                outline
                                    .iter()
                                    .any(|entry| entry.node.document_id == Some(*doc_id))
                            })
                    });
                    if visible == Some(false)
                        && let Some(book_id) = book
                    {
                        let doc_id = *doc_id;
                        tab.navigate(Route::Book(book_id));
                        // The fallback targets the book home, and the
                        // trashed document's own route must not lurk in
                        // Back.
                        tab.purge_route(&Route::Document(doc_id));
                    }
                }
            }
        });
        self.bump();
    }

    pub fn restore_catalog_node(&self, id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.restore_catalog_node(id)) {
            log::warn!("restore catalog node {id} failed: {err}");
        }
        self.bump();
    }

    /// Permanently deletes a trashed Catalog Node subtree (not undoable).
    /// Projects bound to deleted nodes reset to unbound (ADR-0001);
    /// document tabs showing the removed documents fall back to their book home.
    pub fn delete_catalog_node_permanent(&self, id: i64) -> bool {
        // Document tabs showing a removed document fall back to the
        // subtree's book home; the book id must be read before the delete.
        let book_id = self
            .workspace
            .with(|ws| ws.catalog_node(id).ok().flatten())
            .map(|node| node.book_id);
        let open_docs = self.strip.with_untracked(|strip| {
            strip
                .tabs
                .iter()
                .filter_map(|tab| match &tab.current {
                    Route::Document(doc_id) => Some((tab.id, *doc_id)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        if let Err(err) = self
            .workspace
            .with(|ws| ws.delete_catalog_node_permanent(id))
        {
            log::warn!("delete catalog node {id} failed: {err}");
            return false;
        }
        let fallback = |doc_id: i64| {
            self.workspace
                .with(|ws| ws.document(doc_id).ok().flatten())
                .is_none()
        };
        self.strip.update(|strip| {
            for (tab_id, doc_id) in open_docs {
                if fallback(doc_id)
                    && let Some(book_id) = book_id
                    && let Some(tab) = strip.tabs.iter_mut().find(|tab| tab.id == tab_id)
                {
                    tab.navigate(Route::Book(book_id));
                    // The deleted document's route must not resurface
                    // through Back.
                    tab.purge_route(&Route::Document(doc_id));
                }
            }
        });
        self.bump();
        true
    }

    // ------------------------------------------------------------------
    // Project commands
    // ------------------------------------------------------------------

    /// Opens a Project (focus-or-reuse, like every sidebar entry).
    pub fn open_project(&self, id: i64) {
        self.open_or_focus(Route::Project(id));
    }

    /// Creates a Project with its binding choice; returns the new id.
    pub fn create_project_with_binding(
        &self,
        name: &str,
        color: &str,
        emoji: &str,
        binding: crate::domain::ProjectBinding,
    ) -> Option<i64> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let result = self
            .workspace
            .with(|ws| ws.create_project_with_binding(name, color, emoji, binding));
        match result {
            Ok(project) => {
                self.bump();
                Some(project.id)
            }
            Err(err) => {
                log::warn!("create project failed: {err}");
                None
            }
        }
    }

    pub fn update_project(&self, id: i64, patch: &crate::domain::ProjectPatch) -> bool {
        let binding_changed = self.project(id).is_some_and(|project| {
            patch
                .linked_book_id
                .is_some_and(|next| next != project.linked_book_id)
                || patch
                    .linked_group_node_id
                    .is_some_and(|next| next != project.linked_group_node_id)
        });
        if binding_changed && !self.finish_project_editors(id) {
            return false;
        }
        let result = self.workspace.with(|ws| ws.update_project(id, patch));
        match result {
            Ok(_) => {
                if binding_changed {
                    self.clear_project_documents(id);
                }
                self.bump();
                true
            }
            Err(err) => {
                log::warn!("update project {id} failed: {err}");
                false
            }
        }
    }

    /// Moves a Project into Trash; tabs showing it fall back to 待办.
    /// The Tasks keep their `project_id` (ADR-0001).
    pub fn trash_project(&self, id: i64) {
        let store = *self;
        if !self.editor_input_ready(move || store.trash_project(id)) {
            return;
        }
        if !self.finish_project_editors(id) {
            return;
        }
        if let Err(err) = self.workspace.with(|ws| ws.trash_project(id)) {
            log::warn!("trash project {id} failed: {err}");
            return;
        }
        batch(|| {
            self.strip.update(|strip| strip.remove_project_routes(id));
            self.bump();
        });
    }

    fn finish_project_editors(&self, id: i64) -> bool {
        self.finish_matching_editors(|draft| {
            self.strip.with_untracked(|strip| {
                strip
                    .tabs
                    .iter()
                    .any(|tab| tab.id == draft.key.tab_id && tab.current == Route::Project(id))
            })
        })
    }

    fn clear_project_documents(&self, id: i64) {
        self.strip.update(|strip| {
            for tab in &mut strip.tabs {
                if tab.current == Route::Project(id) {
                    tab.project_doc = None;
                }
            }
        });
    }

    pub fn restore_project(&self, id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.restore_project(id)) {
            log::warn!("restore project {id} failed: {err}");
        }
        self.bump();
    }

    /// Permanently deletes a trashed Project: its Tasks are detached and
    /// its Milestones deleted, while Knowledge Bases and Documents stay
    /// (ADR-0001).
    pub fn delete_project_permanent(&self, id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.delete_project_permanent(id)) {
            log::warn!("delete project {id} failed: {err}");
        }
        self.bump();
    }

    /// The Task List sub-view's quick-add: creates a `todo` Task in the
    /// Project. Returns the new task id.
    pub fn create_project_task(&self, project_id: i64, title: &str) -> Option<i64> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let result = self.workspace.with(|ws| {
            ws.create_task(&NewTask {
                title: title.to_owned(),
                project_id: Some(project_id),
                ..Default::default()
            })
        });
        match result {
            Ok(aggregate) => {
                self.bump();
                Some(aggregate.task.id)
            }
            Err(err) => {
                log::warn!("create project task failed: {err}");
                None
            }
        }
    }

    /// The kanban card's move: sets a Task's status (recording the
    /// completion time on `done`).
    pub fn set_task_status(&self, id: i64, status: crate::domain::TaskStatus) {
        self.update_task(
            id,
            &TaskPatch {
                status: Some(status),
                ..Default::default()
            },
        );
    }

    pub fn create_milestone(
        &self,
        project_id: i64,
        title: &str,
        target_date: Option<LocalDate>,
    ) -> bool {
        let title = title.trim();
        if title.is_empty() {
            return false;
        }
        match self
            .workspace
            .with(|ws| ws.create_milestone(project_id, title, target_date))
        {
            Ok(_) => {
                self.bump();
                true
            }
            Err(err) => {
                log::warn!("create milestone failed: {err}");
                false
            }
        }
    }

    pub(crate) fn update_milestone(
        &self,
        milestone_id: i64,
        title: &str,
        target_date: Option<LocalDate>,
    ) -> bool {
        match self
            .workspace
            .with(|ws| ws.update_milestone(milestone_id, title, target_date))
        {
            Ok(()) => {
                self.bump();
                true
            }
            Err(err) => {
                log::warn!("update milestone {milestone_id} failed: {err}");
                false
            }
        }
    }

    pub fn delete_milestone(&self, milestone_id: i64) {
        if let Err(err) = self.workspace.with(|ws| ws.delete_milestone(milestone_id)) {
            log::warn!("delete milestone {milestone_id} failed: {err}");
        }
        self.bump();
    }

    /// The Linked Documents view remembers which Document is open, per
    /// tab (like the Today view's selected date).
    pub fn set_project_section(&self, section: super::tabs::ProjectSection) {
        let store = *self;
        if section != ProjectSection::Documents
            && (!self.editor_input_ready(move || store.set_project_section(section))
                || !self.finish_tab_editor(self.active_tab_id()))
        {
            return;
        }
        self.strip
            .update(|strip| strip.set_project_section(section));
    }

    pub fn set_project_document(&self, document: Option<i64>) {
        self.select_project_document(document, false);
    }

    pub(crate) fn edit_new_project_document(&self, id: i64) {
        self.select_project_document(Some(id), true);
    }

    fn select_project_document(&self, document: Option<i64>, edit: bool) {
        if document.is_some_and(|id| self.focus_existing_document_editor(id)) {
            return;
        }
        let store = *self;
        if !self.editor_input_ready(move || store.select_project_document(document, edit))
            || !self.finish_tab_editor(self.active_tab_id())
        {
            return;
        }
        self.strip
            .update(|strip| strip.set_project_document(document));
        if edit && let Some(id) = document {
            self.request_edit(self.active_tab_id(), id);
        }
    }

    /// The Project sub-view one tab currently shows.
    pub fn project_section_of(&self, tab_id: u64) -> ProjectSection {
        self.strip
            .with(|strip| {
                strip
                    .tabs
                    .iter()
                    .find(|tab| tab.id == tab_id)
                    .map(|tab| tab.project_section)
            })
            .unwrap_or_default()
    }

    /// The Document open inside the tab's Linked Documents sub-view.
    pub fn project_document_of(&self, tab_id: u64) -> Option<i64> {
        self.strip.with(|strip| {
            strip
                .tabs
                .iter()
                .find(|tab| tab.id == tab_id)
                .and_then(|tab| tab.project_doc)
        })
    }

    pub(crate) fn catalog_hidden(&self, tab_id: u64) -> bool {
        self.strip.with(|strip| {
            strip
                .tabs
                .iter()
                .any(|tab| tab.id == tab_id && tab.catalog_hidden)
        })
    }

    pub(crate) fn set_catalog_hidden(&self, tab_id: u64, hidden: bool) {
        crate::ui::motion::panel_change();
        self.strip.update(|strip| {
            if let Some(tab) = strip.tabs.iter_mut().find(|tab| tab.id == tab_id) {
                tab.catalog_hidden = hidden;
            }
        });
    }

    /// Opens the Project editor (create when `editing` is None).
    pub fn open_project_editor(&self, editing: Option<i64>) {
        self.open_or_focus(Route::ProjectEditor(editing));
    }

    /// Opens a book's home (focus-or-reuse, like every sidebar entry).
    pub fn open_book(&self, id: i64) {
        self.open_or_focus(Route::Book(id));
    }

    /// Opens a document's reading view.
    pub fn open_document(&self, id: i64) {
        self.open_or_focus(Route::Document(id));
    }

    pub(crate) fn edit_new_document(&self, id: i64) {
        self.open_route(Route::Document(id), Some(id));
    }

    // ------------------------------------------------------------------
    // Tab commands
    // ------------------------------------------------------------------

    pub fn open_new_tab(&self) {
        let store = *self;
        if !self.editor_input_ready(move || store.open_new_tab()) {
            return;
        }
        let today = self.now().date;
        crate::ui::motion::tab_change();
        self.strip
            .update(|strip| strip.open_tab(Route::Start, today));
    }

    pub(super) fn project_route_eligible(&self, route: &Route) -> bool {
        route
            .project_id()
            .is_none_or(|id| self.project(id).is_some())
    }

    pub fn open_or_focus(&self, route: Route) {
        self.open_route(route, None);
    }

    fn open_route(&self, route: Route, new_editor: Option<i64>) {
        if !self.project_route_eligible(&route) {
            return;
        }
        let current = self
            .strip
            .with_untracked(|strip| strip.tabs[strip.active].current == route);
        let store = *self;
        if !current
            && !self.editor_input_ready({
                let route = route.clone();
                move || store.open_route(route, new_editor)
            })
        {
            return;
        }
        if let Route::Document(id) = route
            && self.focus_existing_document_editor(id)
        {
            return;
        }
        let replacing = self.strip.with_untracked(|strip| {
            !strip.tabs[strip.active].pinned && !strip.tabs.iter().any(|tab| tab.current == route)
        });
        if replacing && !self.finish_tab_editor(self.active_tab_id()) {
            return;
        }
        let today = self.now().date;
        self.strip.update(|strip| strip.open_or_focus(route, today));
        if let Some(id) = new_editor {
            self.request_edit(self.active_tab_id(), id);
        }
        if window().width.0 < 680.0 {
            self.sidebar_temp_expand.set(false);
        }
    }

    pub fn close_tab(&self, id: u64) {
        if !self
            .strip
            .with_untracked(|strip| strip.tabs.iter().any(|tab| tab.id == id && !tab.pinned))
        {
            return;
        }
        let store = *self;
        if id == self.active_tab_id() && !self.editor_input_ready(move || store.close_tab(id)) {
            return;
        }
        if !self.finish_tab_editor(id) {
            return;
        }
        crate::ui::motion::tab_change();
        self.strip.update(|strip| {
            strip.close_tab(id);
        });
    }

    pub fn cycle_tab(&self) {
        if self.strip.with_untracked(|strip| strip.tabs.len() == 1) {
            return;
        }
        let store = *self;
        if !self.editor_input_ready(move || store.cycle_tab()) {
            return;
        }
        self.strip.update(TabStrip::cycle);
    }

    pub fn reopen_tab(&self) {
        let store = *self;
        if !self.editor_input_ready(move || store.reopen_tab()) {
            return;
        }
        self.strip.update(|strip| {
            strip.reopen_last(|route| match route {
                Route::Book(id) => self.knowledge_base(*id).is_some(),
                Route::Document(id) => self.document(*id).is_some(),
                Route::QuickNote(id) => self.live_quick_note(*id).is_some(),
                _ => self.project_route_eligible(route),
            })
        });
    }

    pub fn toggle_pin(&self, id: u64) {
        self.strip.update(|strip| strip.toggle_pin(id));
    }

    pub fn activate_tab(&self, index: usize) {
        if let Some(id) = self
            .strip
            .with_untracked(|strip| strip.tabs.get(index).map(|tab| tab.id))
        {
            self.activate_tab_by_id(id);
        }
    }

    /// Focuses the tab with `id` (a tab chip press).
    pub fn activate_tab_by_id(&self, id: u64) {
        let store = *self;
        if id == self.active_tab_id() || !self.editor_input_ready(move || store.activate_tab_by_id(id))
        {
            return;
        }
        self.strip.update(|strip| {
            if let Some(index) = strip.tabs.iter().position(|tab| tab.id == id) {
                strip.set_active(index);
            }
        });
    }

    pub fn back(&self) {
        self.step_history(false);
    }

    pub fn forward(&self) {
        self.step_history(true);
    }

    fn step_history(&self, forward: bool) {
        let (len, destination) = self.strip.with_untracked(|strip| {
            let tab = &strip.tabs[strip.active];
            let history = if forward { &tab.future } else { &tab.past };
            let destination = history
                .iter()
                .rposition(|route| self.project_route_eligible(route));
            (history.len(), destination)
        });
        let store = *self;
        if len == 0
            || (destination.is_some()
                && (!self.editor_input_ready(move || store.step_history(forward))
                    || !self.finish_tab_editor(self.active_tab_id())))
        {
            return;
        }
        self.strip.update(|strip| {
            let tab = &mut strip.tabs[strip.active];
            if forward {
                tab.future.truncate(destination.map_or(0, |index| index + 1));
                strip.forward();
            } else {
                tab.past.truncate(destination.map_or(0, |index| index + 1));
                strip.back();
            }
        });
    }

    /// The Today view's selected date for the active tab.
    pub fn set_selected_date(&self, date: LocalDate) {
        self.strip.update(|strip| {
            strip.tabs[strip.active].selected_date = date;
        });
    }

    fn active_tab_id(&self) -> u64 {
        self.strip
            .with_untracked(|strip| strip.tabs[strip.active].id)
    }

    fn focus_existing_document_editor(&self, document_id: i64) -> bool {
        let Some(key) = self.editors.document(document_id) else {
            return false;
        };
        self.activate_tab_by_id(key.tab_id);
        true
    }

    // ------------------------------------------------------------------
    // Documents: navigation, the single-editor lock, writes
    // ------------------------------------------------------------------

    /// Opens a Document in a new tab on purpose: how one Document is read
    /// concurrently from several tabs.
    pub fn open_document_in_new_tab(&self, id: i64) {
        let store = *self;
        if !self.editor_input_ready(move || store.open_document_in_new_tab(id)) {
            return;
        }
        if self.focus_existing_document_editor(id) {
            return;
        }
        let today = self.now().date;
        self.strip
            .update(|strip| strip.open_tab(Route::Document(id), today));
    }

    /// The Document's history, newest first.
    pub fn document_revisions(&self, id: i64) -> Vec<DocumentRevision> {
        self.bump.get();
        self.workspace
            .with(|ws| ws.document_revisions(id).unwrap_or_default())
    }

    /// A reading tab's Checklist toggle when no edit session is active:
    /// a body-only rewrite that never creates Tasks (ADR-0002).
    pub fn toggle_reading_checklist(&self, document_id: i64, new_body: &str) -> bool {
        let document = match self.document(document_id) {
            Some(document) => document,
            None => return false,
        };
        let result = self
            .workspace
            .with(|ws| ws.update_document_body(document_id, &document.title, new_body, None));
        match result {
            Ok(_) => {
                self.bump();
                true
            }
            Err(err) => {
                log::warn!("reading checklist toggle failed: {err}");
                false
            }
        }
    }

    /// Restores a history version: the current state is archived as an
    /// automatic snapshot first, then the revision's title/body come back
    /// and references re-anchor — never touching any Task.
    pub fn restore_revision(&self, revision_id: i64) -> bool {
        let result = self.workspace.with(|ws| {
            let revision = ws
                .document_revision(revision_id)?
                .ok_or_else(|| WorkspaceError::NotFound(format!("revision {revision_id}")))?;
            ws.save_document_revision(revision.document_id, None)?;
            ws.restore_document_revision(revision_id)
        });
        match result {
            Ok(_) => {
                self.bump();
                true
            }
            Err(err) => {
                log::warn!("restore revision {revision_id} failed: {err}");
                false
            }
        }
    }

    /// A reading tab asks the tab showing the document to reveal one of
    /// its headings.
    pub fn request_outline_jump(&self, tab_id: u64, ordinal: usize) {
        let nonce = self
            .outline_request
            .get_untracked()
            .map(|request| request.nonce + 1)
            .unwrap_or(1);
        self.outline_request.set(Some(OutlineRequest {
            tab_id,
            ordinal,
            nonce,
        }));
    }

    // ------------------------------------------------------------------
    // Shell commands
    // ------------------------------------------------------------------

    pub(super) fn export_backup(&self, path: &std::path::Path) -> Result<(), WorkspaceError> {
        self.workspace.with(|ws| ws.export_backup(path))
    }

    pub(crate) fn preference(&self, key: &str) -> Option<String> {
        self.preference_revision.get();
        self.workspace.with(|ws| ws.preference(key).ok().flatten())
    }

    pub(crate) fn preference_enabled(&self, key: &str) -> bool {
        self.preference(key).as_deref() != Some("false")
    }

    pub(crate) fn set_preference(&self, key: &str, value: &str) -> bool {
        match self.workspace.with(|ws| ws.set_preference(key, value)) {
            Ok(()) => {
                self.preference_revision.update(|revision| *revision += 1);
                self.notify_shared_revision();
                true
            }
            Err(err) => {
                log::warn!("persist {key} preference failed: {err}");
                false
            }
        }
    }

    pub fn appearance(&self) -> Appearance {
        self.appearance.get()
    }

    pub fn set_appearance(&self, appearance: Appearance) -> bool {
        let value = match appearance {
            Appearance::System => "system",
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        };
        if let Err(err) = self
            .workspace
            .with(|ws| ws.set_preference(PREF_APPEARANCE, value))
        {
            log::warn!("persist appearance preference failed: {err}");
            return false;
        }
        self.appearance.set(appearance);
        nsh_core::element::set_color_scheme(appearance);
        self.preference_revision.update(|revision| *revision += 1);
        self.notify_shared_revision();
        true
    }

    /// The sidebar's persistence-backed toggle. The responsive RULE
    /// lives in the sidebar UI layer (docs/ui-design.md §3.4); this
    /// method only applies its outcome.
    pub fn toggle_sidebar(&self) {
        crate::ui::motion::panel_change();
        if super::sidebar::sidebar_auto_collapsed(*self) {
            self.sidebar_temp_expand
                .update(|expanded| *expanded = !*expanded);
            return;
        }
        let collapsed = !self.sidebar_collapsed.get_untracked();
        self.sidebar_collapsed.set(collapsed);
        let result = self.workspace.with(|ws| {
            ws.set_preference(
                PREF_SIDEBAR_COLLAPSED,
                if collapsed { "true" } else { "false" },
            )
        });
        if let Err(err) = result {
            log::warn!("persist sidebar preference failed: {err}");
        }
    }

    /// Tasks, library/documents, and other workspaces have independent inspectors.
    fn panel_scene(&self) -> usize {
        self.strip
            .with(|strip| match strip.tabs[strip.active].current {
                Route::KnowledgeBases | Route::Book(_) | Route::Document(_) => 1,
                Route::QuickNotes
                | Route::QuickNote(_)
                | Route::Trash
                | Route::Settings
                | Route::ProjectEditor(_) => 2,
                _ => 0,
            })
    }

    pub(super) fn panel_choice(&self) -> ContextChoice {
        self.panels.with(|panels| panels[self.panel_scene()].choice)
    }

    pub(super) fn choose_panel(&self, choice: ContextChoice) {
        let scene = self.panel_scene();
        self.panels.update(|panels| {
            panels[scene].choice = choice;
            panels[scene].task = None;
        });
        if !self.panel_visible() {
            self.toggle_panel();
        }
    }

    pub(super) fn selected_task(&self) -> Option<i64> {
        self.panels.with(|panels| panels[self.panel_scene()].task)
    }

    pub fn panel_visible(&self) -> bool {
        if window().width.0 < 960.0 {
            self.panel_drawer.get()
        } else {
            self.panels.with(|panels| panels[self.panel_scene()].open)
        }
    }

    pub fn toggle_panel(&self) {
        crate::ui::motion::panel_change();
        if window().width.0 < 960.0 {
            self.panel_drawer.update(|open| *open = !*open);
            return;
        }
        let scene = self.panel_scene();
        let open = !self.panels.with_untracked(|panels| panels[scene].open);
        let result = self
            .workspace
            .with(|ws| ws.set_preference(PANEL_PREFS[scene], if open { "true" } else { "false" }));
        self.panels.update(|panels| panels[scene].open = open);
        if let Err(err) = result {
            log::warn!("persist panel preference failed: {err}");
        }
    }

    pub(super) fn close_panel_drawer(&self) {
        if self.panel_drawer.get_untracked() {
            crate::ui::motion::panel_change();
            self.panel_drawer.set(false);
        }
    }

    pub(crate) fn top_modal_open(&self) -> bool {
        self.search_open.get() || self.create_open.with(Option::is_some)
    }

    pub(crate) fn selected_task_any_scene(&self) -> Option<i64> {
        self.panels
            .with(|panels| panels.iter().find_map(|panel| panel.task))
    }

    pub(crate) fn take_create_request(&self) -> Option<super::create::Create> {
        let current = self.create_open.get_untracked();
        if current.is_some() {
            self.create_open.set(None);
        }
        current
    }

    pub(super) fn sidebar_drawer_open(&self) -> bool {
        window().width.0 < 680.0 && self.sidebar_temp_expand.get()
    }

    pub(super) fn panel_drawer_open(&self) -> bool {
        window().width.0 < 960.0 && self.panel_drawer.get()
    }

    pub(crate) fn outer_overlay_open(&self) -> bool {
        self.top_modal_open() || self.sidebar_drawer_open() || self.panel_drawer_open()
    }

    pub fn open_task(&self, id: i64) {
        let scene = self.panel_scene();
        self.panels.update(|panels| panels[scene].task = Some(id));
        if !self.panel_visible() {
            self.toggle_panel();
        }
    }

    pub fn close_task(&self) {
        let scene = self.panel_scene();
        self.panels.update(|panels| panels[scene].task = None);
    }

    fn clear_task_from_panels(&self, id: i64) {
        self.panels.update(|panels| {
            for panel in panels.iter_mut().filter(|panel| panel.task == Some(id)) {
                panel.task = None;
            }
        });
    }

    fn bump(&self) {
        self.bump.update(|value| *value += 1);
        self.notify_shared_revision();
    }
}

/// The store the root provided.
pub fn use_store() -> Store {
    use_context::<Store>().expect("the root provides the workbench store")
}
