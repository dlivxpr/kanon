//! Workbench-owned Document drafts. A mounted editor supplies confirmed input;
//! only the originating session and edit may commit it.

use std::time::Duration;

use nsh_core::prelude::*;
use nsh_core::time::{Instant, now};

use super::{EditOutcome, Store};
use crate::domain::{Document, Promotion, WorkspaceError};

mod revision;
use revision::NamedRevisions;

const SAVE_IDLE: Duration = Duration::from_millis(600);
const SAVE_LIMIT: Duration = Duration::from_secs(5);
const CHECKPOINT_IDLE: Duration = Duration::from_secs(10);
const CHECKPOINT_LIMIT: Duration = Duration::from_secs(60);
const WRITE_RETRY: Duration = Duration::from_secs(5);

struct Checkpoint {
    title: String,
    body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EditorKey {
    pub(crate) tab_id: u64,
    pub(crate) document_id: i64,
    session: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EditToken {
    key: EditorKey,
    generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveState {
    Saved,
    Dirty,
    Failed,
    Conflict(i64),
}

pub(crate) enum ConflictResolution {
    Overwrite,
    Discard,
}

pub(crate) struct Draft {
    pub(super) key: EditorKey,
    pub(crate) book_id: i64,
    pub(crate) title: String,
    pub(crate) body: String,
    /// The stored version on which this draft is based.
    pub(crate) version: i64,
    generation: u64,
    state: SaveState,
    composing_title: bool,
    composing_body: bool,
    last_edit: Option<Instant>,
    dirty_since: Option<Instant>,
    save_retry_at: Option<Instant>,
    history_since: Option<Instant>,
    history_retry_at: Option<Instant>,
    pending_checkpoint: Option<Checkpoint>,
    timer: Option<(Instant, Spawned<()>)>,
}

impl Draft {
    fn token(&self) -> EditToken {
        EditToken {
            key: self.key,
            generation: self.generation,
        }
    }

    fn composing(&self) -> bool {
        self.composing_title || self.composing_body
    }

    fn record_edit(&mut self, at: Instant) {
        self.last_edit = Some(at);
        self.dirty_since.get_or_insert(at);
        self.history_since.get_or_insert(at);
    }

    fn save_due_at(&self) -> Option<Instant> {
        if self.composing() || !matches!(self.state, SaveState::Dirty | SaveState::Failed) {
            return None;
        }
        let due = (self.last_edit? + SAVE_IDLE).min(self.dirty_since? + SAVE_LIMIT);
        Some(self.save_retry_at.map_or(due, |retry| due.max(retry)))
    }

    fn history_due_at(&self) -> Option<Instant> {
        if self.composing() || self.pending_checkpoint.is_none() {
            return None;
        }
        self.history_retry_at.or_else(|| {
            Some((self.last_edit? + CHECKPOINT_IDLE).min(self.history_since? + CHECKPOINT_LIMIT))
        })
    }

    fn acknowledge(&mut self, version: i64, checkpoint: Checkpoint) {
        self.version = version;
        self.pending_checkpoint = Some(checkpoint);
        self.dirty_since = None;
        self.save_retry_at = None;
        self.state = SaveState::Saved;
    }
}

type EditorDeparture = Box<dyn FnOnce()>;

struct MountedEditor {
    key: EditorKey,
    capture_body: Box<dyn Fn()>,
    blur_focused_input: Box<dyn Fn() -> bool>,
}

#[derive(Clone, Copy)]
pub(super) struct Editors {
    drafts: Stored<Vec<Draft>>,
    named: NamedRevisions,
    ownership_revision: Signal<u64>,
    revision: Signal<u64>,
    next_session: Stored<u64>,
    mounted: Stored<Option<MountedEditor>>,
    departure: Stored<Option<(EditorKey, EditorDeparture)>>,
    owner: Owner,
}

impl Editors {
    pub(super) fn new() -> Self {
        Self {
            drafts: stored(Vec::new()),
            named: NamedRevisions::new(),
            ownership_revision: signal(0),
            revision: signal(0),
            next_session: stored(0),
            mounted: stored(None),
            departure: stored(None),
            owner: Owner::current(),
        }
    }

    fn changed(self) {
        self.revision.update(|revision| *revision += 1);
    }

    fn with<R>(self, key: EditorKey, f: impl FnOnce(&mut Draft) -> R) -> Option<R> {
        self.drafts
            .with(|drafts| drafts.iter_mut().find(|draft| draft.key == key).map(f))
    }

    pub(super) fn tab(self, tab_id: u64) -> Option<EditorKey> {
        self.drafts.with(|drafts| {
            drafts
                .iter()
                .find(|draft| draft.key.tab_id == tab_id)
                .map(|draft| draft.key)
        })
    }

    pub(super) fn document(self, id: i64) -> Option<EditorKey> {
        self.drafts.with(|drafts| {
            drafts
                .iter()
                .find(|draft| draft.key.document_id == id)
                .map(|draft| draft.key)
        })
    }
}

impl Store {
    pub fn request_edit(&self, tab_id: u64, document_id: i64) -> EditOutcome {
        if let Some(key) = self.editors.document(document_id) {
            return if key.tab_id == tab_id {
                EditOutcome::Granted
            } else {
                EditOutcome::FocusOther(key.tab_id)
            };
        }
        if self.editors.tab(tab_id).is_some() {
            return EditOutcome::Unavailable;
        }
        let Some(document) = self.document(document_id) else {
            return EditOutcome::Unavailable;
        };
        let session = self.editors.next_session.with(|id| {
            *id += 1;
            *id
        });
        self.editors.drafts.with(|drafts| {
            drafts.push(Draft {
                key: EditorKey {
                    tab_id,
                    document_id,
                    session,
                },
                book_id: document.book_id,
                title: document.title,
                body: document.body,
                version: document.version,
                generation: 0,
                state: SaveState::Saved,
                composing_title: false,
                composing_body: false,
                last_edit: None,
                dirty_since: None,
                save_retry_at: None,
                history_since: None,
                history_retry_at: None,
                pending_checkpoint: None,
                timer: None,
            })
        });
        self.editors
            .ownership_revision
            .update(|revision| *revision += 1);
        EditOutcome::Granted
    }

    /// Tracks editor ownership across both standalone and Project Documents.
    pub(crate) fn editor_for(&self, document_id: i64) -> Option<EditorKey> {
        self.editors.ownership_revision.get();
        self.editors.document(document_id)
    }

    pub fn editing_locked(&self, document_id: i64) -> bool {
        self.editor_for(document_id).is_some()
    }

    /// Read confirmed draft content. Use a memo when rendering a projection.
    pub(crate) fn with_draft<R>(
        &self,
        key: EditorKey,
        read: impl FnOnce(&Draft) -> R,
    ) -> Option<R> {
        self.editors.revision.get();
        self.editors.with(key, |draft| read(draft))
    }

    pub(crate) fn edit_token(&self, key: EditorKey) -> Option<EditToken> {
        self.editors.with(key, |draft| draft.token())
    }

    pub(crate) fn save_state(&self, key: EditorKey) -> SaveState {
        self.with_draft(key, |draft| draft.state)
            .unwrap_or(SaveState::Saved)
    }

    pub(crate) fn composing(&self, key: EditorKey) -> bool {
        self.with_draft(key, Draft::composing).unwrap_or(false)
    }

    pub(crate) fn mount_editor_input(
        &self,
        key: EditorKey,
        capture_body: impl Fn() + 'static,
        blur_focused_input: impl Fn() -> bool + 'static,
    ) {
        self.editors.mounted.replace(Some(MountedEditor {
            key,
            capture_body: Box::new(capture_body),
            blur_focused_input: Box::new(blur_focused_input),
        }));
        let editors = self.editors;
        cleanup(move || {
            editors.mounted.try_with(|mounted| {
                if mounted.as_ref().is_some_and(|input| input.key == key) {
                    *mounted = None;
                }
            });
            editors.departure.try_with(|departure| {
                if departure.as_ref().is_some_and(|(owner, _)| *owner == key) {
                    *departure = None;
                }
            });
        });
    }

    /// Keep a focused editor mounted until its native input has delivered
    /// pending confirmed edits. An ongoing composition stays in place.
    pub(crate) fn editor_input_ready(&self, resume: impl FnOnce() + 'static) -> bool {
        if self.editors.departure.with(|departure| departure.is_some()) {
            return false;
        }
        self.editors.mounted.with(|mounted| {
            let Some(input) = mounted else {
                return true;
            };
            if self.composing(input.key) {
                return false;
            }
            if (input.blur_focused_input)() {
                self.editors
                    .departure
                    .replace(Some((input.key, Box::new(resume))));
                return false;
            }
            (input.capture_body)();
            true
        })
    }

    pub(crate) fn editor_input_blurred(&self, key: EditorKey) {
        let resume = self.editors.departure.with(|departure| {
            if departure.as_ref().is_some_and(|(owner, _)| *owner == key) {
                departure.take().map(|(_, resume)| resume)
            } else {
                None
            }
        });
        if let Some(resume) = resume {
            resume();
        }
    }

    pub(crate) fn update_draft_title(&self, key: EditorKey, title: &str) {
        self.change_draft(key, |draft| {
            if draft.title == title {
                return false;
            }
            title.clone_into(&mut draft.title);
            true
        });
    }

    pub(crate) fn update_draft_body(&self, key: EditorKey, body: String) {
        self.change_draft(key, |draft| {
            if draft.body == body {
                return false;
            }
            draft.body = body;
            true
        });
    }

    fn change_draft(&self, key: EditorKey, change: impl FnOnce(&mut Draft) -> bool) {
        if self.editors.with(key, |draft| {
            if !change(draft) {
                return false;
            }
            draft.generation += 1;
            draft.record_edit(now());
            if draft.state == SaveState::Saved {
                draft.state = SaveState::Dirty;
            }
            true
        }) == Some(true)
        {
            self.schedule_editor_writes(key);
            self.editors.changed();
        }
    }

    pub(crate) fn set_composing(&self, key: EditorKey, title: bool, composing: bool) {
        let changed = self.editors.with(key, |draft| {
            let flag = if title {
                &mut draft.composing_title
            } else {
                &mut draft.composing_body
            };
            let changed = std::mem::replace(flag, composing) != composing;
            if changed && !draft.composing() {
                let at = now();
                if draft.history_due_at().is_some_and(|due| due <= at) {
                    // Some inputs deliver the confirmed text just after composition ends.
                    draft.history_retry_at = Some(draft.save_due_at().unwrap_or(at + SAVE_IDLE));
                }
            }
            changed
        });
        if changed == Some(true) {
            self.schedule_editor_writes(key);
            self.editors.changed();
        }
    }

    fn schedule_editor_writes(&self, key: EditorKey) {
        let pending_revision = self.editors.named.pending(key);
        let store = *self;
        self.editors.with(key, |draft| {
            // A confirmed request must retry against its original base. The last
            // committed body's automatic history can still write independently.
            let save_due = (!pending_revision).then(|| draft.save_due_at()).flatten();
            let due = save_due.into_iter().chain(draft.history_due_at()).min();
            if draft.timer.as_ref().map(|(at, _)| *at) == due {
                return;
            }
            if let Some((_, timer)) = draft.timer.take() {
                timer.cancel();
            }
            draft.timer = due.map(|at| {
                (
                    at,
                    self.editors.owner.run(|| {
                        set_timeout(at.saturating_duration_since(now()), move || {
                            store.write_due_editor_content(key);
                        })
                    }),
                )
            });
        });
    }

    fn write_due_editor_content(&self, key: EditorKey) {
        let pending_revision = self.editors.named.pending(key);
        let due = self.editors.with(key, |draft| {
            draft.timer.take();
            if pending_revision {
                return None;
            }
            draft
                .save_due_at()
                .filter(|at| *at <= now())
                .map(|_| draft.token())
        });
        // If both deadlines have arrived, give history the newly committed text.
        if let Some(token) = due.flatten() {
            self.commit_draft(token, false);
        }
        self.check_editor_history(key);
        self.schedule_editor_writes(key);
    }

    /// Synchronously flush the latest confirmed input. Conflicts require an
    /// explicit decision and cannot be bypassed by retrying navigation.
    pub(crate) fn flush_editor(&self, key: EditorKey) -> bool {
        let saved = self.edit_token(key).is_none_or(|token| {
            if self.commit_named_editor_revision(token, false) == Some(false) {
                self.focus_named_history(key);
                return false;
            }
            self.commit_draft(token, false)
        });
        self.schedule_editor_writes(key);
        saved
    }

    pub(crate) fn resolve_conflict(&self, token: EditToken, resolution: ConflictResolution) {
        if matches!(resolution, ConflictResolution::Overwrite) {
            if self.commit_named_editor_revision(token, true).is_none() {
                self.commit_draft(token, true);
            }
            self.schedule_editor_writes(token.key);
        } else if self.editors.with(token.key, |draft| {
            draft.token() == token
                && !draft.composing()
                && matches!(draft.state, SaveState::Conflict(_))
        }) == Some(true)
        {
            self.remove_editor(token.key);
            self.cancel_named_revision(token.key.tab_id, token.key.document_id);
            self.bump();
        }
    }

    fn commit_draft(&self, token: EditToken, overwrite: bool) -> bool {
        let result = self
            .editors
            .with(token.key, |draft| {
                if draft.token() != token || draft.composing() {
                    return None;
                }
                let base = match draft.state {
                    SaveState::Saved => return Some((true, false)),
                    SaveState::Conflict(version) if overwrite => version,
                    SaveState::Conflict(_) => return None,
                    _ if overwrite => return None,
                    _ => draft.version,
                };
                let result = self.workspace.with(|ws| {
                    ws.update_document_body_and_references(
                        token.key.document_id,
                        &draft.title,
                        &draft.body,
                        Some(base),
                    )
                });
                let saved = result.is_ok();
                match result {
                    Ok(Document {
                        version,
                        title,
                        body,
                        ..
                    }) => {
                        draft.acknowledge(version, Checkpoint { title, body });
                    }
                    Err(error) => self.record_save_error(draft, error),
                }
                Some((saved, true))
            })
            .flatten();
        if let Some((saved, changed)) = result {
            if changed {
                batch(|| {
                    self.editors.changed();
                    if saved {
                        self.bump();
                    }
                });
            }
            saved
        } else {
            false
        }
    }

    fn record_save_error(&self, draft: &mut Draft, error: WorkspaceError) {
        match error {
            WorkspaceError::StaleDocument => {
                let version = self
                    .workspace
                    .with(|ws| ws.document_version(draft.key.document_id));
                draft.state = match version {
                    Ok(Some(version)) => SaveState::Conflict(version),
                    _ => SaveState::Failed,
                };
                // Invalidate any other decision opened for the previous conflict.
                draft.generation += 1;
            }
            error => {
                log::warn!("save document {} failed: {error}", draft.key.document_id);
                if !matches!(draft.state, SaveState::Conflict(_)) {
                    draft.state = SaveState::Failed;
                }
            }
        }
        if draft.state == SaveState::Failed {
            draft.save_retry_at = Some(now() + WRITE_RETRY);
        }
    }

    /// Close an editor only after its current draft saves. On failure focus
    /// the originating tab and keep ownership and input available for retry.
    pub(crate) fn finish_tab_editor(&self, tab_id: u64) -> bool {
        self.editors
            .tab(tab_id)
            .is_none_or(|key| self.finish_editor(key))
    }

    pub(crate) fn finish_editor(&self, key: EditorKey) -> bool {
        if !self.flush_editor(key) {
            self.activate_tab_by_id(key.tab_id);
            return false;
        }
        self.remove_editor(key);
        true
    }

    pub(super) fn finish_matching_editors(&self, mut affected: impl FnMut(&Draft) -> bool) -> bool {
        let keys = self.editors.drafts.with(|drafts| {
            drafts
                .iter()
                .filter(|draft| affected(draft))
                .map(|draft| draft.key)
                .collect::<Vec<_>>()
        });
        for &key in &keys {
            if !self.flush_editor(key) {
                self.activate_tab_by_id(key.tab_id);
                return false;
            }
        }
        for key in keys {
            self.remove_editor(key);
        }
        true
    }

    pub(super) fn finish_catalog_editors(&self, id: i64) -> bool {
        self.finish_matching_editors(|draft| {
            self.workspace.with(|ws| {
                let mut node = ws
                    .catalog_node_of_document(draft.key.document_id)
                    .ok()
                    .flatten();
                while let Some(current) = node {
                    if current.id == id {
                        return true;
                    }
                    node = current
                        .parent_id
                        .and_then(|parent| ws.catalog_node(parent).ok().flatten());
                }
                false
            })
        })
    }

    fn remove_editor(&self, key: EditorKey) {
        self.checkpoint(key);
        let removed = self.editors.drafts.with(|drafts| {
            let index = drafts.iter().position(|draft| draft.key == key)?;
            Some(drafts.remove(index))
        });
        if let Some(draft) = removed {
            if let Some((_, timer)) = draft.timer {
                timer.cancel();
            }
            if let Some(checkpoint) = draft.pending_checkpoint {
                self.retry_closed_checkpoint(key.document_id, checkpoint);
            }
            self.editors
                .ownership_revision
                .update(|revision| *revision += 1);
        }
    }

    pub(crate) fn save_editors_before_quit(&self, answer: crate::desktop::QuitAnswer) {
        if self.editors.departure.with(|departure| departure.is_some())
            || self.editors.mounted.with(|mounted| {
                mounted
                    .as_ref()
                    .is_some_and(|input| self.composing(input.key))
            })
        {
            answer(false);
            return;
        }
        let resume = answer.clone();
        let store = *self;
        if !self.editor_input_ready(move || store.save_editors_before_quit(resume)) {
            return;
        }
        let keys = self
            .editors
            .drafts
            .with(|drafts| drafts.iter().map(|draft| draft.key).collect::<Vec<_>>());
        for key in keys {
            if !self.flush_editor(key) {
                self.activate_tab_by_id(key.tab_id);
                answer(false);
                return;
            }
            self.checkpoint(key);
            self.schedule_editor_writes(key);
        }
        answer(true);
    }

    fn check_editor_history(&self, key: EditorKey) {
        if self.editors.with(key, |draft| {
            draft.history_due_at().is_some_and(|at| at <= now())
        }) == Some(true)
        {
            self.checkpoint(key);
        }
    }

    fn checkpoint(&self, key: EditorKey) {
        let created = self.editors.with(key, |draft| {
            let checkpoint = draft.pending_checkpoint.as_ref()?;
            let created = self.write_checkpoint(key.document_id, checkpoint);
            if created.is_some() {
                draft.pending_checkpoint = None;
                // Edits awaiting a body commit still need their own checkpoint.
                draft.history_since = draft.dirty_since.map(|_| now());
                draft.history_retry_at = None;
            } else {
                draft.history_retry_at = Some(now() + WRITE_RETRY);
            }
            created
        });
        if created == Some(Some(true)) {
            self.bump();
        }
    }

    fn write_checkpoint(&self, id: i64, checkpoint: &Checkpoint) -> Option<bool> {
        match self
            .workspace
            .with(|ws| ws.save_automatic_revision(id, &checkpoint.title, &checkpoint.body))
        {
            Ok(created) => Some(created),
            Err(error) => {
                log::warn!("snapshot document {id} failed: {error}");
                None
            }
        }
    }

    // Closing a tab only requires a durable body. A failed history write still
    // belongs to the workbench, even after its editing session is released.
    fn retry_closed_checkpoint(&self, id: i64, checkpoint: Checkpoint) {
        let store = *self;
        self.editors.owner.run(|| {
            spawn(async move {
                loop {
                    timer(WRITE_RETRY).await;
                    if let Some(created) = store.write_checkpoint(id, &checkpoint) {
                        if created {
                            store.bump();
                        }
                        break;
                    }
                }
            });
        });
    }

    /// Commits the checklist promotion against the base saved by `flush_editor`.
    /// Acknowledges the exact Document that the promotion committed.
    pub(crate) fn promote_editor_checklist_item(
        &self,
        key: EditorKey,
        body: &str,
        task_title: &str,
        project_id: Option<i64>,
    ) -> Option<Promotion> {
        if self.editors.named.pending(key) && !self.flush_editor(key) {
            return None;
        }
        let result = self
            .editors
            .with(key, |draft| {
                if draft.composing() || matches!(draft.state, SaveState::Conflict(_)) {
                    return None;
                }
                let result = self.workspace.with(|ws| {
                    ws.promote_checklist_item(
                        key.document_id,
                        Some(draft.version),
                        body,
                        task_title,
                        project_id,
                    )
                });
                match result {
                    Ok(promotion) => {
                        let document = &promotion.document;
                        draft.body.clone_from(&document.body);
                        draft.generation += 1;
                        draft.record_edit(now());
                        draft.acknowledge(
                            document.version,
                            Checkpoint {
                                title: document.title.clone(),
                                body: document.body.clone(),
                            },
                        );
                        Some(promotion)
                    }
                    Err(error) => {
                        self.record_save_error(draft, error);
                        None
                    }
                }
            })
            .flatten();
        self.schedule_editor_writes(key);
        batch(|| {
            self.editors.changed();
            if result.is_some() {
                self.bump();
            }
        });
        result
    }
}
