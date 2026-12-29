use std::collections::HashMap;

use super::{EditToken, EditorKey, SaveState, Store};
use crate::domain::WorkspaceError;
use nsh_core::prelude::*;

#[derive(Clone, Copy)]
pub(super) struct NamedRevisions {
    forms: Stored<HashMap<i64, Form>>,
    revision: Signal<u64>,
    focus: Signal<Option<(EditorKey, u64)>>,
}

#[derive(Default)]
struct Form {
    name: String,
    snapshot: Option<Snapshot>,
    notice: Option<&'static str>,
}

enum Snapshot {
    Reading {
        version: i64,
    },
    Editing {
        key: EditorKey,
        version: i64,
        title: String,
        body: String,
        dirty: bool,
    },
}

#[derive(Default, PartialEq)]
pub(crate) struct NamedRevisionForm {
    pub(crate) name: String,
    pub(crate) pending: bool,
    pub(crate) cancellable: bool,
    pub(crate) notice: Option<&'static str>,
}

enum Submission {
    Reader,
    Editor(EditorKey),
}

impl NamedRevisions {
    pub(super) fn new() -> Self {
        Self {
            forms: stored(HashMap::new()),
            revision: signal(0),
            focus: signal(None),
        }
    }

    fn changed(self) {
        self.revision.update(|revision| *revision += 1);
    }

    pub(super) fn pending(self, key: EditorKey) -> bool {
        self.forms.with(|forms| {
            matches!(forms.get(&key.document_id).and_then(|form| form.snapshot.as_ref()),
                Some(Snapshot::Editing { key: owner, .. }) if *owner == key)
        })
    }
}

impl Store {
    pub(crate) fn named_revision_form(&self, tab_id: u64, id: i64) -> NamedRevisionForm {
        let named = self.editors.named;
        named.revision.get();
        named.forms.with(|forms| {
            forms.get(&id).map_or_else(Default::default, |form| {
                let pending = form.snapshot.is_some();
                let cancellable = pending
                    && !matches!(
                        form.snapshot,
                        Some(Snapshot::Editing { key, .. }) if key.tab_id != tab_id
                    );
                NamedRevisionForm {
                    name: form.name.clone(),
                    pending,
                    cancellable,
                    notice: form.notice,
                }
            })
        })
    }

    pub(crate) fn set_named_revision_name(&self, id: i64, name: &str) {
        let named = self.editors.named;
        named.forms.with(|forms| {
            let form = forms.entry(id).or_default();
            if form.snapshot.is_none() {
                name.clone_into(&mut form.name);
                form.notice = None;
            }
        });
        named.changed();
    }

    pub(crate) fn named_history_requested(&self, key: EditorKey) -> bool {
        self.editors
            .named
            .focus
            .get()
            .is_some_and(|(owner, _)| owner == key)
    }

    pub(crate) fn has_pending_named_revision(&self, key: EditorKey) -> bool {
        self.editors.named.pending(key)
    }

    pub(super) fn focus_named_history(&self, key: EditorKey) {
        let focus = self.editors.named.focus;
        focus.set(Some((
            key,
            focus.get_untracked().map_or(0, |(_, nonce)| nonce + 1),
        )));
        self.activate_tab_by_id(key.tab_id);
    }

    /// Drops the captured content on explicit cancellation or editor discard.
    /// A typed name remains available to use for a subsequent request.
    pub(crate) fn cancel_named_revision(&self, tab_id: u64, id: i64) {
        let named = self.editors.named;
        let editor = named.forms.with(|forms| {
            let form = forms.get_mut(&id)?;
            let editor = match form.snapshot.as_ref()? {
                Snapshot::Editing { key, .. } if key.tab_id != tab_id => return None,
                Snapshot::Editing { key, .. } => Some(*key),
                Snapshot::Reading { .. } => None,
            };
            form.snapshot = None;
            form.notice = None;
            editor
        });
        named.changed();
        if let Some(editor) = editor {
            self.schedule_editor_writes(editor);
        }
    }

    /// Confirmation freezes the name and visible content. A request made in
    /// a reader with another tab's pending draft moves to its owner first.
    pub(crate) fn save_named_version(&self, tab_id: u64, id: i64, shown_version: Option<i64>) {
        let named = self.editors.named;
        let editor = self.editors.document(id);
        if let Some(key) = editor
            && key.tab_id == tab_id
            && !named.pending(key)
            && !self.composing(key)
        {
            let store = *self;
            if !self.editor_input_ready(move || {
                if store.editors.document(id) == Some(key) {
                    store.save_named_version(tab_id, id, shown_version);
                }
            }) {
                return;
            }
        }
        let submission = named.forms.with(|forms| {
            let form = forms.get_mut(&id)?;
            if form.name.trim().is_empty() {
                return None;
            }
            if let Some(snapshot) = &form.snapshot {
                return Some(match snapshot {
                    Snapshot::Editing { key, .. } => Submission::Editor(*key),
                    Snapshot::Reading { .. } => Submission::Reader,
                });
            }
            if let Some(key) = editor {
                let use_editor = self.editors.with(key, |draft| {
                    let dirty = draft.state != SaveState::Saved;
                    if key.tab_id != tab_id {
                        return dirty || draft.composing();
                    }
                    if draft.composing() {
                        form.notice = Some("请先完成文档中的输入，再保存版本。");
                        return false;
                    }
                    form.snapshot = Some(Snapshot::Editing {
                        key,
                        version: draft.version,
                        title: draft.title.clone(),
                        body: draft.body.clone(),
                        dirty,
                    });
                    true
                });
                if use_editor == Some(true) {
                    return Some(Submission::Editor(key));
                }
            }
            if let Some(version) = shown_version {
                form.snapshot = Some(Snapshot::Reading { version });
                return Some(Submission::Reader);
            }
            None
        });
        match submission {
            Some(Submission::Editor(key)) if key.tab_id != tab_id => self.focus_named_history(key),
            Some(Submission::Editor(key)) => {
                if let Some(token) = self.edit_token(key) {
                    self.commit_named_editor_revision(token, false);
                }
            }
            Some(Submission::Reader) => self.commit_named_reader_revision(id),
            None => named.changed(),
        }
    }

    fn commit_named_reader_revision(&self, id: i64) {
        let named = self.editors.named;
        let (saved_version, refresh) = named.forms.with(|forms| {
            let form = forms.get_mut(&id).expect("confirmed revision form");
            let Some(Snapshot::Reading { version }) = form.snapshot else {
                unreachable!("confirmed reader snapshot");
            };
            match self
                .workspace
                .with(|ws| ws.save_named_revision(id, form.name.trim(), version, None))
            {
                Ok(_) => {
                    forms.remove(&id);
                    (Some(version), true)
                }
                Err(WorkspaceError::StaleDocument) => {
                    form.notice = Some("文档已更新。取消本次命名后，可为当前内容保存版本。");
                    (None, true)
                }
                Err(error) => {
                    log::warn!("named revision for document {id} failed: {error}");
                    form.notice = Some("版本未保存。名称已保留，请重试。");
                    (None, false)
                }
            }
        });
        batch(|| {
            named.changed();
            if let Some(version) = saved_version
                && let Some(key) = self.editors.document(id)
                && self.editors.with(key, |draft| {
                    if draft.version != version || draft.pending_checkpoint.is_none() {
                        return false;
                    }
                    draft.acknowledge_named_checkpoint();
                    true
                }) == Some(true)
            {
                self.schedule_editor_writes(key);
            }
            // Refresh history after success, and the reading view after a conflict.
            if refresh {
                self.bump();
            }
        });
    }

    pub(super) fn commit_named_editor_revision(
        &self,
        token: EditToken,
        overwrite: bool,
    ) -> Option<bool> {
        let key = token.key;
        let id = key.document_id;
        let named = self.editors.named;
        let saved = named.forms.with(|forms| {
            let form = forms.get_mut(&id)?;
            let Some(Snapshot::Editing {
                key: owner,
                version,
                title,
                body,
                dirty,
            }) = form.snapshot.as_mut()
            else {
                return None;
            };
            if *owner != key {
                return None;
            }
            let saved = self
                .editors
                .with(key, |draft| {
                    if draft.token() != token || draft.composing() {
                        return false;
                    }
                    let base = match (draft.state, overwrite) {
                        (SaveState::Conflict(current), true) => current,
                        (SaveState::Conflict(_), false) => {
                            form.notice = Some("版本未保存。请先处理文档冲突。");
                            return false;
                        }
                        (_, true) => return false,
                        (_, false) => *version,
                    };
                    let edit = (*dirty || overwrite).then_some((title.as_str(), body.as_str()));
                    match self
                        .workspace
                        .with(|ws| ws.save_named_revision(id, form.name.trim(), base, edit))
                    {
                        Ok(document) => {
                            if let Some(document) = document {
                                draft.version = document.version;
                                if draft.title == *title && draft.body == *body {
                                    draft.state = SaveState::Saved;
                                    draft.dirty_since = None;
                                } else {
                                    // The retry committed the confirmed request. Retain any later edits.
                                    draft.state = SaveState::Dirty;
                                }
                                draft.save_retry_at = None;
                            }
                            draft.acknowledge_named_checkpoint();
                            true
                        }
                        Err(WorkspaceError::StaleDocument) => {
                            self.record_save_error(draft, WorkspaceError::StaleDocument);
                            form.notice = Some("版本未保存。请先处理文档冲突。");
                            false
                        }
                        Err(error) => {
                            log::warn!("named revision for document {id} failed: {error}");
                            form.notice = Some("版本未保存。草稿和名称已保留，请重试。");
                            false
                        }
                    }
                })
                .unwrap_or(false);
            if saved {
                forms.remove(&id);
            }
            Some(saved)
        })?;
        batch(|| {
            named.changed();
            self.editors.changed();
            self.schedule_editor_writes(key);
            if saved {
                self.bump();
            }
        });
        Some(saved)
    }
}
