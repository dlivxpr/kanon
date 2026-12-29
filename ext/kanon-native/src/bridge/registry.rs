//! Thread-local instance table for live `KanonWorkspace` instances.
//!
//! Rust components (such as the upcoming `DocumentCanvas`) resolve the
//! active workspace by its numeric `workspaceId` instead of reaching for
//! a global singleton. Every entry is inserted on open and removed when
//! `KanonWorkspace` is disposed or dropped.

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::poll_fn;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

use nsh_core::element::{Signal, create_root, signal, spawn};

use crate::domain::{Clock, FixedClock, Workspace, WorkspaceError};

use super::dto::{
    ClockSnapshotDto, ConflictResolutionDto, DocumentDto, EditorLockInfoDto, EditorLockOutcomeDto,
    EditorSaveStateDto, FlushAllResultDto, LeaveTabCheckDto,
};

static NEXT_WORKSPACE_ID: AtomicU32 = AtomicU32::new(1);

thread_local! {
    static WORKSPACES: RefCell<HashMap<u32, WorkspaceEntry>> = RefCell::new(HashMap::new());
}

/// Active Document editor draft state coordinated across TSX tabs and Rust canvases.
#[derive(Debug, Clone)]
pub(crate) struct EditorDraft {
    pub(crate) tab_id: u32,
    pub(crate) document_id: i64,
    pub(crate) session_id: u64,
    pub(crate) book_id: i64,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) base_version: i64,
    pub(crate) conflict_version: Option<i64>,
    pub(crate) save_state: EditorSaveStateDto,
    pub(crate) composing_title: bool,
    pub(crate) composing_body: bool,
    pub(crate) last_edit_ms: Option<u64>,
    pub(crate) dirty_since_ms: Option<u64>,
    pub(crate) save_retry_at_ms: Option<u64>,
    pub(crate) pending_checkpoint: Option<(String, String)>,
    pub(crate) last_checkpoint_ms: Option<u64>,
    pub(crate) history_since_ms: Option<u64>,
    pub(crate) history_retry_at_ms: Option<u64>,
}

impl EditorDraft {
    pub(crate) fn to_dto(&self) -> EditorLockInfoDto {
        EditorLockInfoDto {
            tab_id: self.tab_id,
            document_id: self.document_id,
            session_id: self.session_id,
            title: self.title.clone(),
            body: self.body.clone(),
            base_version: self.base_version,
            conflict_version: self.conflict_version,
            save_state: self.save_state,
            composing_title: self.composing_title,
            composing_body: self.composing_body,
        }
    }

    pub(crate) fn composing(&self) -> bool {
        self.composing_title || self.composing_body
    }

    pub(crate) fn dirty(&self) -> bool {
        !matches!(self.save_state, EditorSaveStateDto::Saved)
    }
}

/// Lock-free-to-engine mailbox delivering updates from synchronous JS class
/// calls (outside the reactive runtime) to the engine thread's signal root.
#[derive(Default)]
struct SignalMailbox {
    revision: Option<u64>,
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

/// Per-workspace reactive signals created lazily inside the reactive runtime.
struct ReactiveHandles {
    revision: Signal<u64>,
    editor_revision: Signal<u64>,
    clock: Signal<ClockSnapshotDto>,
    mailbox: Arc<Mutex<SignalMailbox>>,
}

/// Thread-local entry owned by one live `KanonWorkspace` instance.
pub(crate) struct WorkspaceEntry {
    pub(crate) workspace: Workspace,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) fixed_clock: Option<Arc<FixedClock>>,
    pub(crate) is_manual_clock: bool,
    pub(crate) revision: u64,
    pub(crate) editor_revision: u64,
    pub(crate) next_editor_session: u64,
    pub(crate) drafts: Vec<EditorDraft>,
    reactive: Option<ReactiveHandles>,
}

impl WorkspaceEntry {
    pub(crate) fn clock_snapshot(&self) -> ClockSnapshotDto {
        ClockSnapshotDto::from_local(self.clock.now(), self.is_manual_clock)
    }

    pub(crate) fn ensure_reactive(&mut self) -> (Signal<u64>, Signal<u64>, Signal<ClockSnapshotDto>) {
        if let Some(handles) = &self.reactive {
            return (handles.revision, handles.editor_revision, handles.clock);
        }
        let rev_val = self.revision;
        let ed_val = self.editor_revision;
        let clock_val = self.clock_snapshot();
        let mailbox = Arc::new(Mutex::new(SignalMailbox::default()));
        let task_mailbox = mailbox.clone();
        let (owner, handles) = create_root(|| {
            let revision = signal(rev_val);
            let editor_revision = signal(ed_val);
            let clock = signal(clock_val);
            (revision, editor_revision, clock)
        });
        let (revision, editor_revision, clock) = handles;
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
                        let ed_rev = box_guard.editor_revision.take();
                        let clk = box_guard.clock.take();
                        if rev.is_none() && ed_rev.is_none() && clk.is_none() {
                            box_guard.waker = Some(cx.waker().clone());
                            Poll::Pending
                        } else {
                            Poll::Ready(Some((rev, ed_rev, clk)))
                        }
                    })
                    .await;
                    let Some((rev, ed_rev, clk)) = batch else {
                        owner.dispose();
                        break;
                    };
                    if let Some(value) = rev {
                        revision.try_set(value);
                    }
                    if let Some(value) = ed_rev {
                        editor_revision.try_set(value);
                    }
                    if let Some(value) = clk {
                        clock.try_set(value);
                    }
                }
            });
        });
        self.reactive = Some(ReactiveHandles {
            revision,
            editor_revision,
            clock,
            mailbox,
        });
        (revision, editor_revision, clock)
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

    pub(crate) fn acquire_lock(&mut self, tab_id: u32, document_id: i64) -> EditorLockOutcomeDto {
        if let Some(existing) = self.drafts.iter().find(|d| d.document_id == document_id) {
            return if existing.tab_id == tab_id {
                EditorLockOutcomeDto::Granted {
                    lock: existing.to_dto(),
                }
            } else {
                EditorLockOutcomeDto::FocusOther {
                    tab_id: existing.tab_id,
                }
            };
        }
        if self.drafts.iter().any(|d| d.tab_id == tab_id) {
            return EditorLockOutcomeDto::Unavailable {
                reason: "该标签页正在编辑另一篇文档。请先完成当前编辑。".to_owned(),
            };
        }
        let doc = match self.workspace.document(document_id) {
            Ok(Some(doc)) => doc,
            Ok(None) => {
                return EditorLockOutcomeDto::Unavailable {
                    reason: format!("文档 {document_id} 不存在或已移入回收站。"),
                };
            }
            Err(err) => {
                return EditorLockOutcomeDto::Unavailable {
                    reason: format!("读取文档失败：{err}"),
                };
            }
        };
        self.next_editor_session = self.next_editor_session.saturating_add(1);
        let draft = EditorDraft {
            tab_id,
            document_id,
            session_id: self.next_editor_session,
            book_id: doc.book_id,
            title: doc.title,
            body: doc.body,
            base_version: doc.version,
            conflict_version: None,
            save_state: EditorSaveStateDto::Saved,
            composing_title: false,
            composing_body: false,
            last_edit_ms: None,
            dirty_since_ms: None,
            save_retry_at_ms: None,
            pending_checkpoint: None,
            last_checkpoint_ms: None,
            history_since_ms: None,
            history_retry_at_ms: None,
        };
        let dto = draft.to_dto();
        self.drafts.push(draft);
        self.bump_editor_revision();
        EditorLockOutcomeDto::Granted { lock: dto }
    }

    pub(crate) fn record_draft_edit(
        &mut self,
        tab_id: u32,
        document_id: i64,
        title: Option<String>,
        body: Option<String>,
        now_ms: u64,
    ) -> Option<u64> {
        let draft = self
            .drafts
            .iter_mut()
            .find(|d| d.tab_id == tab_id && d.document_id == document_id)?;
        let mut changed = false;
        if let Some(next_title) = title
            && draft.title != next_title
        {
            draft.title = next_title;
            changed = true;
        }
        if let Some(next_body) = body
            && draft.body != next_body
        {
            draft.body = next_body;
            changed = true;
        }
        if !changed {
            return None;
        }
        draft.last_edit_ms = Some(now_ms);
        draft.dirty_since_ms.get_or_insert(now_ms);
        draft.history_since_ms.get_or_insert(now_ms);
        if draft.save_state == EditorSaveStateDto::Saved
            || draft.save_state == EditorSaveStateDto::Failed
        {
            draft.save_state = EditorSaveStateDto::Dirty;
        }
        Some(self.bump_editor_revision())
    }

    pub(crate) fn finish_editor_lock(
        &mut self,
        tab_id: u32,
        document_id: i64,
        now_ms: u64,
    ) -> Result<bool, String> {
        let flushed = self.flush_one(tab_id, document_id)?;
        if !flushed {
            return Ok(false);
        }
        let _ = self.save_checkpoint_if_due(tab_id, document_id, now_ms, true);
        let _ = self.release_lock(tab_id, document_id);
        Ok(true)
    }

    pub(crate) fn promote_checklist_for_tab(
        &mut self,
        tab_id: u32,
        document_id: i64,
        editor_body: &str,
        title: &str,
        project_id: Option<i64>,
        now_ms: u64,
    ) -> Result<crate::domain::Promotion, String> {
        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return Err(format!(
                "[NotFound] no editor lock for document {document_id} in tab {tab_id}"
            ));
        };
        if self.drafts[index].composing() {
            return Err("[InvalidOperation] finish IME composition before promoting".to_owned());
        }
        let base_version = self.drafts[index].base_version;
        match self.workspace.promote_checklist_item(
            document_id,
            Some(base_version),
            editor_body,
            title,
            project_id,
        ) {
            Ok(promotion) => {
                let draft = &mut self.drafts[index];
                draft.base_version = promotion.document.version;
                draft.title = promotion.document.title.clone();
                draft.body = promotion.document.body.clone();
                draft.conflict_version = None;
                draft.save_state = EditorSaveStateDto::Saved;
                draft.dirty_since_ms = None;
                draft.save_retry_at_ms = None;
                draft.last_edit_ms = Some(now_ms);
                draft.history_since_ms.get_or_insert(now_ms);
                draft.pending_checkpoint =
                    Some((promotion.document.title.clone(), promotion.document.body.clone()));
                self.bump_editor_revision();
                self.bump_revision();
                Ok(promotion)
            }
            Err(WorkspaceError::StaleDocument) => {
                let current_version = self
                    .workspace
                    .document_version(document_id)
                    .ok()
                    .flatten();
                let draft = &mut self.drafts[index];
                draft.save_state = EditorSaveStateDto::Conflict;
                draft.conflict_version = current_version;
                self.bump_editor_revision();
                Err(format_workspace_error(WorkspaceError::StaleDocument))
            }
            Err(err) => Err(format_workspace_error(err)),
        }
    }

    pub(crate) fn save_checkpoint_if_due(
        &mut self,
        tab_id: u32,
        document_id: i64,
        now_ms: u64,
        force: bool,
    ) -> bool {
        const CHECKPOINT_IDLE_MS: u64 = 10_000;
        const CHECKPOINT_LIMIT_MS: u64 = 60_000;
        const WRITE_RETRY_MS: u64 = 5_000;

        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return false;
        };
        let draft = &self.drafts[index];
        if draft.composing() {
            return false;
        }
        if !force {
            if let Some(retry_at) = draft.history_retry_at_ms
                && now_ms < retry_at
            {
                return false;
            }
            let Some(last_edit) = draft.last_edit_ms else {
                return false;
            };
            if !crate::domain::should_snapshot(
                last_edit,
                draft.history_since_ms,
                now_ms,
                CHECKPOINT_IDLE_MS,
                CHECKPOINT_LIMIT_MS,
            ) {
                return false;
            }
        }
        let Some((title, body)) = draft.pending_checkpoint.clone() else {
            return false;
        };
        match self
            .workspace
            .save_automatic_revision(document_id, &title, &body)
        {
            Ok(saved) => {
                let draft = &mut self.drafts[index];
                draft.pending_checkpoint = None;
                draft.history_since_ms = None;
                draft.history_retry_at_ms = None;
                draft.last_checkpoint_ms = Some(now_ms);
                if saved {
                    self.bump_revision();
                }
                saved
            }
            Err(_) => {
                self.drafts[index].history_retry_at_ms = Some(now_ms.saturating_add(WRITE_RETRY_MS));
                false
            }
        }
    }

    pub(crate) fn release_lock(&mut self, tab_id: u32, document_id: i64) -> bool {
        let before = self.drafts.len();
        self.drafts
            .retain(|d| !(d.tab_id == tab_id && d.document_id == document_id));
        let removed = self.drafts.len() != before;
        if removed {
            self.bump_editor_revision();
        }
        removed
    }

    pub(crate) fn flush_one(&mut self, tab_id: u32, document_id: i64) -> Result<bool, String> {
        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return Ok(true);
        };
        let draft = &self.drafts[index];
        if draft.composing() {
            return Ok(false);
        }
        match draft.save_state {
            EditorSaveStateDto::Saved => return Ok(true),
            EditorSaveStateDto::Conflict => {
                return Ok(false);
            }
            EditorSaveStateDto::Dirty | EditorSaveStateDto::Failed => {}
        }
        let title = draft.title.clone();
        let body = draft.body.clone();
        let base_version = draft.base_version;
        match self.workspace.update_document_body_and_references(
            document_id,
            &title,
            &body,
            Some(base_version),
        ) {
            Ok(doc) => {
                let draft = &mut self.drafts[index];
                draft.base_version = doc.version;
                draft.title = doc.title.clone();
                draft.body = doc.body.clone();
                draft.conflict_version = None;
                draft.save_state = EditorSaveStateDto::Saved;
                draft.dirty_since_ms = None;
                draft.save_retry_at_ms = None;
                draft.pending_checkpoint = Some((doc.title, doc.body));
                self.bump_editor_revision();
                self.bump_revision();
                Ok(true)
            }
            Err(WorkspaceError::StaleDocument) => {
                let current_version = self
                    .workspace
                    .document_version(document_id)
                    .ok()
                    .flatten();
                let draft = &mut self.drafts[index];
                draft.save_state = EditorSaveStateDto::Conflict;
                draft.conflict_version = current_version;
                self.bump_editor_revision();
                Ok(false)
            }
            Err(err) => {
                let draft = &mut self.drafts[index];
                draft.save_state = EditorSaveStateDto::Failed;
                draft.save_retry_at_ms = Some((nsh_core::time::unix_ms() as u64).saturating_add(5_000));
                self.bump_editor_revision();
                Err(format_workspace_error(err))
            }
        }
    }

    pub(crate) fn save_named_revision_for_tab(
        &mut self,
        tab_id: u32,
        document_id: i64,
        name: &str,
        shown_version: Option<i64>,
    ) -> Result<DocumentDto, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("[InvalidOperation] revision name cannot be empty".to_owned());
        }
        let lock_idx = self
            .drafts
            .iter()
            .position(|d| d.document_id == document_id);
        if let Some(index) = lock_idx {
            let draft = &self.drafts[index];
            if draft.tab_id != tab_id && (draft.dirty() || draft.composing()) {
                return Err(format!(
                    "[InvalidOperation] document {document_id} has pending edits in tab {}",
                    draft.tab_id
                ));
            }
            if draft.tab_id == tab_id {
                if draft.composing() {
                    return Err(
                        "[InvalidOperation] please finish IME composition before saving a version"
                            .to_owned(),
                    );
                }
                if draft.save_state == EditorSaveStateDto::Conflict {
                    return Err(
                        "[StaleDocument] resolve the document conflict before saving a version"
                            .to_owned(),
                    );
                }
                let edit = draft
                    .dirty()
                    .then(|| (draft.title.clone(), draft.body.clone()));
                let base_version = draft.base_version;
                let edit_refs = edit.as_ref().map(|(t, b)| (t.as_str(), b.as_str()));
                match self
                    .workspace
                    .save_named_revision(document_id, trimmed, base_version, edit_refs)
                {
                    Ok(Some(doc)) => {
                        let draft = &mut self.drafts[index];
                        draft.base_version = doc.version;
                        draft.title = doc.title.clone();
                        draft.body = doc.body.clone();
                        draft.conflict_version = None;
                        draft.save_state = EditorSaveStateDto::Saved;
                        draft.dirty_since_ms = None;
                        draft.save_retry_at_ms = None;
                        draft.pending_checkpoint = None;
                        draft.history_since_ms = None;
                        draft.history_retry_at_ms = None;
                        self.bump_editor_revision();
                        self.bump_revision();
                        return Ok(doc.into());
                    }
                    Ok(None) => {
                        return Err(format!("[NotFound] document {document_id} not found"));
                    }
                    Err(WorkspaceError::StaleDocument) => {
                        let current_version = self
                            .workspace
                            .document_version(document_id)
                            .ok()
                            .flatten();
                        let draft = &mut self.drafts[index];
                        draft.save_state = EditorSaveStateDto::Conflict;
                        draft.conflict_version = current_version;
                        self.bump_editor_revision();
                        return Err(format_workspace_error(WorkspaceError::StaleDocument));
                    }
                    Err(err) => return Err(format_workspace_error(err)),
                }
            }
        }
        let version = match shown_version {
            Some(v) => v,
            None => self
                .workspace
                .document_version(document_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] document {document_id} not found"))?,
        };
        let doc = self
            .workspace
            .save_named_revision(document_id, trimmed, version, None)
            .map_err(format_workspace_error)?
            .ok_or_else(|| format!("[NotFound] document {document_id} not found"))?;
        self.bump_revision();
        Ok(doc.into())
    }

    pub(crate) fn resolve_conflict(
        &mut self,
        tab_id: u32,
        document_id: i64,
        resolution: ConflictResolutionDto,
    ) -> Result<Option<DocumentDto>, String> {
        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return Err(format!(
                "[NotFound] no editor lock for document {document_id} in tab {tab_id}"
            ));
        };
        if self.drafts[index].composing() {
            return Err(
                "[InvalidOperation] please finish IME composition before resolving conflict"
                    .to_owned(),
            );
        }
        match resolution {
            ConflictResolutionDto::Discard => {
                self.drafts.remove(index);
                self.bump_editor_revision();
                self.bump_revision();
                Ok(None)
            }
            ConflictResolutionDto::Overwrite => {
                let current_version = self.drafts[index].conflict_version.or_else(|| {
                    self.workspace
                        .document_version(document_id)
                        .ok()
                        .flatten()
                });
                let title = self.drafts[index].title.clone();
                let body = self.drafts[index].body.clone();
                let doc = self
                    .workspace
                    .update_document_body_and_references(
                        document_id,
                        &title,
                        &body,
                        current_version,
                    )
                    .map_err(format_workspace_error)?;
                let draft = &mut self.drafts[index];
                draft.base_version = doc.version;
                draft.title = doc.title.clone();
                draft.body = doc.body.clone();
                draft.conflict_version = None;
                draft.save_state = EditorSaveStateDto::Saved;
                draft.dirty_since_ms = None;
                draft.save_retry_at_ms = None;
                draft.pending_checkpoint = Some((doc.title.clone(), doc.body.clone()));
                self.bump_editor_revision();
                self.bump_revision();
                Ok(Some(doc.into()))
            }
        }
    }

    pub(crate) fn can_leave_tab(&self, tab_id: u32) -> LeaveTabCheckDto {
        let Some(draft) = self.drafts.iter().find(|d| d.tab_id == tab_id) else {
            return LeaveTabCheckDto {
                can_leave: true,
                document_id: None,
                dirty: false,
                composing: false,
                has_conflict: false,
                reason: None,
            };
        };
        let composing = draft.composing();
        let has_conflict = draft.save_state == EditorSaveStateDto::Conflict;
        let dirty = draft.dirty();
        let (can_leave, reason) = if composing {
            (false, Some("请先确认输入法文字后再离开。".to_owned()))
        } else if has_conflict {
            (false, Some("文档存在版本冲突，请先处理冲突。".to_owned()))
        } else if draft.save_state == EditorSaveStateDto::Failed {
            (false, Some("文档保存失败，请重试后再离开。".to_owned()))
        } else {
            (true, None)
        };
        LeaveTabCheckDto {
            can_leave,
            document_id: Some(draft.document_id),
            dirty,
            composing,
            has_conflict,
            reason,
        }
    }

    pub(crate) fn flush_all(&mut self) -> FlushAllResultDto {
        let keys: Vec<(u32, i64)> = self
            .drafts
            .iter()
            .map(|d| (d.tab_id, d.document_id))
            .collect();
        let mut blocked = Vec::new();
        let mut first_reason = None;
        let now_ms = nsh_core::time::unix_ms() as u64;
        for (tab_id, doc_id) in keys {
            match self.flush_one(tab_id, doc_id) {
                Ok(true) => {
                    let _ = self.save_checkpoint_if_due(tab_id, doc_id, now_ms, true);
                }
                Ok(false) => {
                    blocked.push(doc_id);
                    if first_reason.is_none() {
                        first_reason = self.can_leave_tab(tab_id).reason;
                    }
                }
                Err(err) => {
                    blocked.push(doc_id);
                    if first_reason.is_none() {
                        first_reason = Some(err);
                    }
                }
            }
        }
        FlushAllResultDto {
            all_saved: blocked.is_empty(),
            blocked_document_ids: blocked,
            reason: first_reason,
        }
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
    let entry = WorkspaceEntry {
        workspace,
        clock,
        fixed_clock,
        is_manual_clock,
        revision: 0,
        editor_revision: 0,
        next_editor_session: 0,
        drafts: Vec::new(),
        reactive: None,
    };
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
