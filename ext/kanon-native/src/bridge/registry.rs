//! Thread-local instance table and reactive signal mailbox for live
//! `KanonWorkspace` instances.
//!
//! Rust components (such as `DocumentCanvas`) resolve the active workspace by
//! its numeric `workspaceId` instead of reaching for a global singleton. Every
//! entry is inserted on open and removed when `KanonWorkspace` is disposed or
//! dropped. Editor lock and draft coordination lives in [`super::editor_locks`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::poll_fn;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

use nsh_core::element::{Signal, create_root, signal, spawn};

use crate::domain::{Clock, FixedClock, Workspace, WorkspaceError};

use super::dto::ClockSnapshotDto;
use super::editor_locks::EditorDraft;

static NEXT_WORKSPACE_ID: AtomicU32 = AtomicU32::new(1);

thread_local! {
    static WORKSPACES: RefCell<HashMap<u32, WorkspaceEntry>> = RefCell::new(HashMap::new());
}

/// Lock-free-to-engine mailbox delivering updates from synchronous JS class
/// calls (outside the reactive runtime) to the engine thread's signal root.
#[derive(Default)]
struct SignalMailbox {
    revision: Option<u64>,
    preferences_revision: Option<u64>,
    editor_revision: Option<u64>,
    clock: Option<ClockSnapshotDto>,
    closed: bool,
    waker: Option<Waker>,
}

impl SignalMailbox {
    fn wake(&mut self) {
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }
}

/// Four-signal reactive handle bundle owned by one workspace instance.
#[derive(Clone, Copy)]
pub(crate) struct WorkspaceSignals {
    pub(crate) revision: Signal<u64>,
    pub(crate) preferences_revision: Signal<u64>,
    pub(crate) editor_revision: Signal<u64>,
    pub(crate) clock: Signal<ClockSnapshotDto>,
}

/// Per-workspace reactive signals created lazily inside the reactive runtime.
struct ReactiveHandles {
    signals: WorkspaceSignals,
    mailbox: Arc<Mutex<SignalMailbox>>,
}

/// Thread-local entry owned by one live `KanonWorkspace` instance.
pub(crate) struct WorkspaceEntry {
    pub(crate) workspace: Workspace,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) fixed_clock: Option<Arc<FixedClock>>,
    pub(crate) is_manual_clock: bool,
    pub(crate) revision: u64,
    pub(crate) preferences_revision: u64,
    pub(crate) editor_revision: u64,
    pub(crate) next_editor_session: u64,
    pub(crate) drafts: Vec<EditorDraft>,
    reactive: Option<ReactiveHandles>,
}

impl WorkspaceEntry {
    pub(crate) fn new(
        workspace: Workspace,
        clock: Arc<dyn Clock>,
        fixed_clock: Option<Arc<FixedClock>>,
        is_manual_clock: bool,
    ) -> Self {
        Self {
            workspace,
            clock,
            fixed_clock,
            is_manual_clock,
            revision: 0,
            preferences_revision: 0,
            editor_revision: 0,
            next_editor_session: 0,
            drafts: Vec::new(),
            reactive: None,
        }
    }

    pub(crate) fn clock_snapshot(&self) -> ClockSnapshotDto {
        ClockSnapshotDto::from_local(self.clock.now(), self.is_manual_clock)
    }

    pub(crate) fn ensure_reactive(&mut self) -> WorkspaceSignals {
        if let Some(handles) = &self.reactive {
            return handles.signals;
        }
        let rev_val = self.revision;
        let pref_val = self.preferences_revision;
        let ed_val = self.editor_revision;
        let clock_val = self.clock_snapshot();
        let mailbox = Arc::new(Mutex::new(SignalMailbox::default()));
        let task_mailbox = mailbox.clone();
        let (owner, signals) = create_root(|| WorkspaceSignals {
            revision: signal(rev_val),
            preferences_revision: signal(pref_val),
            editor_revision: signal(ed_val),
            clock: signal(clock_val),
        });
        // Drain updates safely on the engine thread inside the reactive runtime.
        owner.run(|| {
            spawn(async move {
                loop {
                    let batch = poll_fn(|cx| {
                        let mut box_guard = task_mailbox.lock().expect("signal mailbox lock");
                        if box_guard.closed {
                            return Poll::Ready(None);
                        }
                        let rev = box_guard.revision.take();
                        let pref = box_guard.preferences_revision.take();
                        let ed_rev = box_guard.editor_revision.take();
                        let clk = box_guard.clock.take();
                        if rev.is_none() && pref.is_none() && ed_rev.is_none() && clk.is_none() {
                            box_guard.waker = Some(cx.waker().clone());
                            Poll::Pending
                        } else {
                            Poll::Ready(Some((rev, pref, ed_rev, clk)))
                        }
                    })
                    .await;
                    let Some((rev, pref, ed_rev, clk)) = batch else {
                        owner.dispose();
                        break;
                    };
                    if let Some(value) = rev
                        && value > signals.revision.get_untracked()
                    {
                        signals.revision.try_set(value);
                    }
                    if let Some(value) = pref
                        && value > signals.preferences_revision.get_untracked()
                    {
                        signals.preferences_revision.try_set(value);
                    }
                    if let Some(value) = ed_rev
                        && value > signals.editor_revision.get_untracked()
                    {
                        signals.editor_revision.try_set(value);
                    }
                    if let Some(value) = clk {
                        signals.clock.try_set(value);
                    }
                }
            });
        });
        self.reactive = Some(ReactiveHandles { signals, mailbox });
        signals
    }

    pub(crate) fn bump_revision(&mut self) -> u64 {
        self.revision = self.revision.saturating_add(1);
        let next = self.revision;
        if let Some(handles) = &self.reactive {
            let mut box_guard = handles.mailbox.lock().expect("signal mailbox lock");
            box_guard.revision = Some(next);
            box_guard.wake();
        }
        next
    }

    pub(crate) fn bump_preferences_revision(&mut self) -> u64 {
        self.preferences_revision = self.preferences_revision.saturating_add(1);
        let next = self.preferences_revision;
        if let Some(handles) = &self.reactive {
            let mut box_guard = handles.mailbox.lock().expect("signal mailbox lock");
            box_guard.preferences_revision = Some(next);
            box_guard.wake();
        }
        next
    }

    pub(crate) fn bump_editor_revision(&mut self) -> u64 {
        self.editor_revision = self.editor_revision.saturating_add(1);
        let next = self.editor_revision;
        if let Some(handles) = &self.reactive {
            let mut box_guard = handles.mailbox.lock().expect("signal mailbox lock");
            box_guard.editor_revision = Some(next);
            box_guard.wake();
        }
        next
    }

    pub(crate) fn sync_clock_signal(&self) -> ClockSnapshotDto {
        let snapshot = self.clock_snapshot();
        if let Some(handles) = &self.reactive {
            let mut box_guard = handles.mailbox.lock().expect("signal mailbox lock");
            box_guard.clock = Some(snapshot.clone());
            box_guard.wake();
        }
        snapshot
    }
}

impl Drop for WorkspaceEntry {
    fn drop(&mut self) {
        if let Some(handles) = self.reactive.take() {
            let mut box_guard = handles.mailbox.lock().expect("signal mailbox lock");
            box_guard.closed = true;
            box_guard.wake();
        }
    }
}

/// Inserts a newly opened workspace into the thread-local registry and returns its ID.
pub(crate) fn register_workspace(
    workspace: Workspace,
    clock: Arc<dyn Clock>,
    fixed_clock: Option<Arc<FixedClock>>,
    is_manual_clock: bool,
) -> u32 {
    let id = NEXT_WORKSPACE_ID.fetch_add(1, Ordering::Relaxed);
    let entry = WorkspaceEntry::new(workspace, clock, fixed_clock, is_manual_clock);
    WORKSPACES.with(|map| {
        map.borrow_mut().insert(id, entry);
    });
    id
}

/// Removes and disposes a workspace entry from the thread-local registry.
pub(crate) fn unregister_workspace(id: u32) {
    WORKSPACES.with(|map| {
        map.borrow_mut().remove(&id);
    });
}

/// Runs `f` with a shared borrow of the live workspace registered under `id`.
pub(crate) fn with_workspace<R>(
    id: u32,
    f: impl FnOnce(&WorkspaceEntry) -> R,
) -> Result<R, String> {
    WORKSPACES.with(|map| {
        let map = map.borrow();
        let entry = map
            .get(&id)
            .ok_or_else(|| format!("[Disposed] workspace {id} is no longer available"))?;
        Ok(f(entry))
    })
}

/// Runs `f` with a mutable borrow of the live workspace registered under `id`.
pub(crate) fn with_workspace_mut<R>(
    id: u32,
    f: impl FnOnce(&mut WorkspaceEntry) -> R,
) -> Result<R, String> {
    WORKSPACES.with(|map| {
        let mut map = map.borrow_mut();
        let entry = map
            .get_mut(&id)
            .ok_or_else(|| format!("[Disposed] workspace {id} is no longer available"))?;
        Ok(f(entry))
    })
}

/// Formats a domain `WorkspaceError` with a stable typed prefix so TSX callers
/// can distinguish foreign, unknown, newer-format, and conflict errors reliably.
pub(crate) fn format_workspace_error(error: WorkspaceError) -> String {
    match error {
        WorkspaceError::ForeignDatabase => {
            "[ForeignDatabase] 此数据库属于其他应用。请选择 Kanon 工作区文件。".to_owned()
        }
        WorkspaceError::UnknownWorkspace => {
            "[UnknownWorkspace] 无法识别此文件的工作区格式。请选择 Kanon 工作区文件。".to_owned()
        }
        WorkspaceError::NewerWorkspace(version) => format!(
            "[NewerWorkspace:{version}] 此工作区需要更新版本的 Kanon（文件格式 {version}）。请更新 Kanon 后重试。"
        ),
        WorkspaceError::StaleDocument => {
            "[StaleDocument] 文档自编辑开始后已发生变化，请处理冲突。".to_owned()
        }
        WorkspaceError::NotFound(what) => format!("[NotFound] {what}"),
        WorkspaceError::InvalidDateTime(value) => format!("[InvalidDateTime] {value}"),
        WorkspaceError::InvalidMove(reason) => format!("[InvalidMove] {reason}"),
        WorkspaceError::InvalidPromotion(reason) => format!("[InvalidPromotion] {reason}"),
        WorkspaceError::InvalidOperation(reason) => format!("[InvalidOperation] {reason}"),
        WorkspaceError::DamagedBackup(details) => format!("[DamagedBackup] {details}"),
        WorkspaceError::BrokenBackupRelationships(details) => {
            format!("[BrokenBackupRelationships] {details}")
        }
        WorkspaceError::Io(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            format!("[Io] AlreadyExists: {err}")
        }
        WorkspaceError::Io(err) => format!("[Io] {err}"),
        WorkspaceError::Sqlite(err) => format!("[Sqlite] {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::format_workspace_error;
    use crate::domain::WorkspaceError;

    #[test]
    fn format_workspace_error_tags_already_exists_independent_of_os_message() {
        let err = std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Cannot create a file when that file already exists.",
        );
        let formatted = format_workspace_error(WorkspaceError::Io(err));
        assert!(formatted.contains("[Io]"));
        assert!(formatted.contains("AlreadyExists"));
    }
}
