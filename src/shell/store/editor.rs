//! Workbench-owned Document drafts. A mounted editor supplies confirmed input;
//! only the originating session and edit may commit it.

use std::time::Duration;

use nsh_core::prelude::*;
use nsh_core::time::{Instant, now};

use super::{EditOutcome, Store};
use crate::domain::{Document, Promotion, WorkspaceError};

mod revision;
use revision::NamedRevisions;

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
    last_snapshot: Option<(Instant, i64)>,
    timer: Option<Spawned<()>>,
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

    fn acknowledge(&mut self, document: Document) {
        self.version = document.version;
        self.title = document.title;
        self.body = document.body;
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
                last_snapshot: None,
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
            draft.last_edit = Some(now());
            if draft.state == SaveState::Saved {
                draft.state = SaveState::Dirty;
            }
            true
        }) == Some(true)
        {
            self.schedule_autosave(key);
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
            std::mem::replace(flag, composing) != composing
        });
        if changed == Some(true) {
            if !composing {
                self.schedule_autosave(key);
            }
            self.editors.changed();
        }
    }

    fn schedule_autosave(&self, key: EditorKey) {
        if self.editors.named.pending(key) {
            return;
        }
        let store = *self;
        self.editors.with(key, |draft| {
            if let Some(timer) = draft.timer.take() {
                timer.cancel();
            }
            if draft.composing() || draft.state != SaveState::Dirty {
                return;
            }
            let token = draft.token();
            draft.timer = Some(self.editors.owner.run(|| {
                set_timeout(Duration::from_millis(600), move || {
                    store.editors.with(key, |draft| {
                        if draft.token() == token {
                            draft.timer.take();
                        }
                    });
                    store.commit_draft(token, false);
                })
            }));
        });
    }

    /// Synchronously flush the latest confirmed input. Conflicts require an
    /// explicit decision and cannot be bypassed by retrying navigation.
    pub(crate) fn flush_editor(&self, key: EditorKey) -> bool {
        self.edit_token(key).is_none_or(|token| {
            if self.commit_named_editor_revision(token, false) == Some(false) {
                self.focus_named_history(key);
                return false;
            }
            self.commit_draft(token, false)
        })
    }

    pub(crate) fn resolve_conflict(&self, token: EditToken, resolution: ConflictResolution) {
        if matches!(resolution, ConflictResolution::Overwrite) {
            if self.commit_named_editor_revision(token, true).is_none() {
                self.commit_draft(token, true);
            }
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
                    Ok(document) => draft.acknowledge(document),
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
        self.checkpoint(key);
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
            self.checkpoint(key);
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
        let removed = self.editors.drafts.with(|drafts| {
            let Some(index) = drafts.iter().position(|draft| draft.key == key) else {
                return false;
            };
            if let Some(timer) = drafts.remove(index).timer {
                timer.cancel();
            }
            true
        });
        if removed {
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
        }
        answer(true);
    }

    pub(crate) fn has_editors(&self) -> bool {
        self.editors.ownership_revision.get();
        self.editors.drafts.with(|drafts| !drafts.is_empty())
    }

    pub(crate) fn check_editor_history(&self) {
        let now = now();
        let due = self.editors.drafts.with(|drafts| {
            drafts
                .iter()
                .filter(|draft| {
                    draft.last_edit.is_some_and(|edited| {
                        now.saturating_duration_since(edited) >= Duration::from_secs(10)
                            || draft.last_snapshot.is_some_and(|(previous, _)| {
                                now.saturating_duration_since(previous) >= Duration::from_secs(60)
                            })
                    }) && draft.state == SaveState::Saved
                        && !draft.composing()
                        && draft
                            .last_snapshot
                            .is_none_or(|(_, version)| version != draft.version)
                })
                .map(|draft| draft.key)
                .collect::<Vec<_>>()
        });
        for key in due {
            self.checkpoint(key);
        }
    }

    fn checkpoint(&self, key: EditorKey) {
        let created = self.editors.with(key, |draft| {
            if draft
                .last_snapshot
                .is_some_and(|(_, version)| version == draft.version)
            {
                return false;
            }
            match self
                .workspace
                .with(|ws| ws.save_automatic_revision(key.document_id, draft.version))
            {
                Ok(true) => {
                    draft.last_snapshot = Some((now(), draft.version));
                    true
                }
                Ok(false) => false,
                Err(error) => {
                    log::warn!("snapshot document {} failed: {error}", key.document_id);
                    false
                }
            }
        });
        if created == Some(true) {
            self.bump();
        }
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
                        draft.version = promotion.document.version;
                        draft.body.clone_from(&promotion.document.body);
                        draft.state = SaveState::Saved;
                        draft.generation += 1;
                        draft.last_edit = Some(now());
                        Some(promotion)
                    }
                    Err(error) => {
                        self.record_save_error(draft, error);
                        None
                    }
                }
            })
            .flatten();
        batch(|| {
            self.editors.changed();
            if result.is_some() {
                self.bump();
            }
        });
        result
    }
}
