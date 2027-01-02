//! Standalone `DocumentCanvas` native component bound directly to a live
//! `KanonWorkspace` by numeric `workspaceId`.
//!
//! All SQLite reads/writes, single-editor locks, drafts, IME composition flags,
//! and revision checkpoints flow through `crate::bridge::registry`.

use std::sync::Arc;
use std::time::Duration;

use nsh_base::rich_editor::{
    commands::{BoxCommand, chain, command, tiptap, toggle_mark},
    extensions::{
        history::{close_history, redo, undo},
        suggestion::{exit_suggestion, replace_suggestion, suggestion_state},
    },
    formats::DocFormat,
    model::{Fragment, Node},
    state::EditorState,
    tables::commands::insert_table,
    view::{EditorSession, NodeView, NodeViewCx, NodeViews},
};
use nsh_core::{
    element::{KeyOptions, LinkedSignal, linked_signal},
    keymap::{OverFocused, When},
    prelude::*,
    time::unix_ms,
};
use serde_json::{Value, json};

use crate::bridge::dto::{
    DocumentCanvasMode, DocumentCanvasStateDto, DocumentHeadingDto, DocumentPaperWidth,
    EditorLockOutcomeDto, EditorSaveStateDto,
};
use crate::bridge::registry::{with_workspace, with_workspace_mut};
use crate::domain::{Document, LocalDate, Project, TaskAggregate, TaskStatus, should_snapshot};
use crate::ui::{
    chrome::{Icon, hint, icon},
    controls::{
        ButtonKind, app_button, bare_input, chip, empty_state, inline_checkbox, task_circle,
    },
    editor as editor_ui, theme as tokens,
};

use super::find::{DocumentFind, find_bar};
use super::templates::TEMPLATES;
use super::{
    CARD_NODE, MARKDOWN, MENTION_KEY, SLASH_KEY, build_reading_session, build_session,
    doc_markdown, reveal_heading,
};

const SAVE_IDLE_MS: u64 = 600;
const SAVE_LIMIT_MS: u64 = 5_000;
const CHECKPOINT_IDLE_MS: u64 = 10_000;
const CHECKPOINT_LIMIT_MS: u64 = 60_000;
const WRITE_RETRY_MS: u64 = 5_000;
const PREF_DOCUMENT_WIDTH: &str = "document_width";
const PREF_WORD_COUNT: &str = "show_word_count";

fn now_ms() -> u64 {
    unix_ms() as u64
}

/// Imperative ref methods exposed on [`DocumentCanvas`] in TSX.
pub struct DocumentCanvasApi {
    outline_req: Signal<Option<(u32, u64)>>,
    find_req: Signal<Option<(bool, u64)>>,
    asset_file_req: Signal<Option<(String, u64)>>,
    nonce: Signal<u64>,
}

#[methods]
impl DocumentCanvasApi {
    /// Scrolls the editor or reader to the `ordinal`-th heading (0-indexed).
    pub fn jump_to_heading(&self, ordinal: u32) {
        let next = self.nonce.get_untracked().wrapping_add(1);
        self.nonce.set(next);
        self.outline_req.set(Some((ordinal, next)));
    }

    /// Opens the inline find bar (or find-and-replace bar when `replace` is `true`).
    pub fn open_find(&self, replace: bool) {
        let next = self.nonce.get_untracked().wrapping_add(1);
        self.nonce.set(next);
        self.find_req.set(Some((replace, next)));
    }

    /// Imports a local file into `document_assets` and inserts it as an image
    /// or attachment card at the current editor caret.
    pub fn insert_asset_file(&self, path: String) {
        let next = self.nonce.get_untracked().wrapping_add(1);
        self.nonce.set(next);
        self.asset_file_req.set(Some((path, next)));
    }
}

/// Props for the standalone [`DocumentCanvas`] component.
#[derive(Clone, PartialEq, Props)]
pub struct DocumentCanvasProps {
    /// Numeric registry ID of the active `KanonWorkspace` instance.
    pub workspace_id: Prop<u32>,
    /// Workbench tab ID owning this canvas (tracks single-editor lock ownership).
    pub tab_id: Prop<u32>,
    /// Identifier of the Document to display or edit.
    pub document_id: Prop<i64>,
    /// Optional controlled display mode (`read` or `edit`); defaults to lock-driven mode.
    #[prop(default)]
    pub mode: Prop<Option<DocumentCanvasMode>>,
    /// Optional paper width override (`standard` or `wide`); falls back to workspace preference.
    #[prop(default)]
    pub paper_width: Prop<Option<DocumentPaperWidth>>,
    /// Optional override for the reading and editing word-count footer; falls back to workspace preference.
    #[prop(default)]
    pub show_word_count: Prop<Option<bool>>,
    /// Requests the single-editor lock immediately upon opening the Document.
    #[prop(default)]
    pub edit_on_open: Prop<bool>,
    /// Automatically focuses the body editor when mounting in edit mode (default `true`).
    #[prop(default = true)]
    pub auto_focus_body: Prop<bool>,
}

/// Events emitted by [`DocumentCanvas`] to its hosting TSX Document shell.
#[derive(Debug, Clone, PartialEq, Event)]
pub enum DocumentCanvasEvent {
    /// User clicked a Linked Task Card title to open Task Detail.
    OpenTask {
        /// Referenced Task identifier.
        task_id: i64,
    },
    /// User clicked a live Document `@` mention chip.
    OpenDocument {
        /// Referenced Document identifier.
        document_id: i64,
    },
    /// Canvas requested opening the version history drawer.
    OpenHistory,
    /// Canvas requested opening the Document export dialog.
    OpenExport,
    /// Live save state, mode, lock ownership, or draft metadata changed.
    #[args(state)]
    SaveStateChange(DocumentCanvasStateDto),
    /// Active IME composition state changed on the title or body input.
    ComposingChange {
        /// `true` while either title or body has unconfirmed IME marked text.
        composing: bool,
    },
    /// Headings extracted from the live editor session changed.
    #[args(headings)]
    HeadingsChange(Vec<DocumentHeadingDto>),
    /// Another tab already holds the single-editor lock for this Document.
    FocusEditingTab {
        /// Identifier of the tab currently owning the editor lock.
        tab_id: u32,
    },
    /// Canvas requested the TSX shell to open a native file picker for inserting an image or attachment.
    RequestInsertAsset {
        /// `true` to filter for image files, `false` to allow any attachment file.
        image_only: bool,
    },
    /// User pressed `另存为` on an embedded local Attachment Card.
    ExportAsset {
        /// Stored `document_assets` row identifier.
        asset_id: i64,
        /// Suggested filename for the save dialog.
        file_name: String,
    },
}

/// Standalone rich-text Document reading and editing canvas bound directly to
/// `KanonWorkspace` by `workspaceId`, with zero dependency on the legacy Rust store.
#[component(methods = DocumentCanvasApi)]
pub fn DocumentCanvas(
    props: DocumentCanvasProps,
    cx: Scope<DocumentCanvasEvent>,
) -> impl IntoElement {
    let outline_req: Signal<Option<(u32, u64)>> = signal(None);
    let find_req: Signal<Option<(bool, u64)>> = signal(None);
    let asset_file_req: Signal<Option<(String, u64)>> = signal(None);
    let method_nonce = signal(0_u64);
    cx.methods(DocumentCanvasApi {
        outline_req,
        find_req,
        asset_file_req,
        nonce: method_nonce,
    });

    let workspace_id = props.workspace_id.get_untracked();
    let Some(backend) = CanvasBackend::connect(workspace_id) else {
        return empty_state("工作区不可用", "请重新打开工作区后再试").into_element();
    };

    let tab_id = props.tab_id;
    let document_id = props.document_id;
    let initial_tab_id = tab_id.get_untracked();
    let initial_doc_id = document_id.get_untracked();

    // Honor `editOnOpen` / controlled `mode = "edit"` synchronously on mount so
    // newly created Documents open directly in edit mode on the first frame.
    let initial_wants_edit = props.edit_on_open.get_untracked()
        || props.mode.get_untracked() == Some(DocumentCanvasMode::Edit);
    let mut initial_focus_other = None;
    if initial_wants_edit
        && let EditorLockOutcomeDto::FocusOther { tab_id: other } =
            backend.acquire_lock(initial_tab_id, initial_doc_id, false)
    {
        initial_focus_other = Some(other);
    }

    let open_task_sig: Signal<Option<(i64, u64)>> = signal(None);
    let open_doc_sig: Signal<Option<(i64, u64)>> = signal(None);
    let request_asset_sig: Signal<Option<(bool, u64)>> = signal(None);
    let export_asset_sig: Signal<Option<(i64, String, u64)>> = signal(None);
    let emit_nonce = signal(0_u64);
    let scope = stored(cx);

    effect(move || {
        if let Some((image_only, _)) = request_asset_sig.get() {
            scope.with(|cx| cx.emit(DocumentCanvasEvent::RequestInsertAsset { image_only }));
        }
    });
    effect(move || {
        if let Some((asset_id, file_name, _)) = export_asset_sig.get() {
            scope.with(|cx| {
                cx.emit(DocumentCanvasEvent::ExportAsset {
                    asset_id,
                    file_name,
                })
            });
        }
    });

    let on_open_task = move |task_id: i64| {
        let next = emit_nonce.get_untracked().wrapping_add(1);
        emit_nonce.set(next);
        open_task_sig.set(Some((task_id, next)));
    };
    let on_open_doc = move |doc_id: i64| {
        let next = emit_nonce.get_untracked().wrapping_add(1);
        emit_nonce.set(next);
        open_doc_sig.set(Some((doc_id, next)));
    };
    let on_focus_tab = move |other_tab_id: u32| {
        scope.with(|cx| {
            cx.emit(DocumentCanvasEvent::FocusEditingTab {
                tab_id: other_tab_id,
            })
        });
    };

    effect(move || {
        if let Some((task_id, _)) = open_task_sig.get() {
            scope.with(|cx| cx.emit(DocumentCanvasEvent::OpenTask { task_id }));
        }
    });
    effect(move || {
        if let Some((doc_id, _)) = open_doc_sig.get() {
            scope.with(|cx| {
                cx.emit(DocumentCanvasEvent::OpenDocument {
                    document_id: doc_id,
                })
            });
        }
    });
    on_key_with(
        "mod+shift+h",
        KeyOptions {
            when: When::Always,
            over_focused: OverFocused::Always,
            ..Default::default()
        },
        move |_| scope.with(|cx| cx.emit(DocumentCanvasEvent::OpenHistory)),
    );
    on_key_with(
        "mod+shift+e",
        KeyOptions {
            when: When::Always,
            over_focused: OverFocused::Always,
            ..Default::default()
        },
        move |_| scope.with(|cx| cx.emit(DocumentCanvasEvent::OpenExport)),
    );

    if let Some(other) = initial_focus_other {
        let owner = Owner::current();
        owner.run(|| set_timeout(Duration::ZERO, move || on_focus_tab(other)));
    }

    let find = DocumentFind::new();
    let save_timer: Stored<Option<Spawned<()>>> = stored(None);
    let last_state: Stored<Option<DocumentCanvasStateDto>> = stored(None);
    let last_composing: Stored<Option<bool>> = stored(None);
    let last_headings: Stored<Option<Vec<DocumentHeadingDto>>> = stored(None);
    let last_edit_open_key: Stored<(u32, i64, bool)> = stored((
        initial_tab_id,
        initial_doc_id,
        props.edit_on_open.get_untracked(),
    ));
    let last_controlled_mode: Stored<Option<DocumentCanvasMode>> =
        stored(props.mode.get_untracked());

    let push_headings = move |headings: Vec<DocumentHeadingDto>| {
        let changed = last_headings.with(|prev| prev.as_ref() != Some(&headings));
        if changed {
            last_headings.replace(Some(headings.clone()));
            scope.with(|cx| cx.emit(DocumentCanvasEvent::HeadingsChange(headings)));
        }
    };

    let push_state_snapshot = move || {
        let tid = tab_id.get_untracked();
        let did = document_id.get_untracked();
        if let Some(snapshot) = backend.canvas_state(tid, did) {
            let composing = snapshot.composing;
            let comp_changed = last_composing.with(|prev| *prev != Some(composing));
            if comp_changed {
                last_composing.replace(Some(composing));
                scope.with(|cx| cx.emit(DocumentCanvasEvent::ComposingChange { composing }));
            }
            let state_changed = last_state.with(|prev| prev.as_ref() != Some(&snapshot));
            if state_changed {
                last_state.replace(Some(snapshot.clone()));
                scope.with(|cx| cx.emit(DocumentCanvasEvent::SaveStateChange(snapshot)));
            }
        }
    };

    // Broadcast state and composing snapshots whenever workspace or editor state changes.
    effect(move || {
        let _ = tab_id.get();
        let _ = document_id.get();
        let _ = backend.revision.get();
        let _ = backend.editor_revision.get();
        untracked(push_state_snapshot);
    });

    // React to subsequent `editOnOpen` flips or route entity changes.
    effect(move || {
        let tid = tab_id.get();
        let did = document_id.get();
        let wants = props.edit_on_open.get();
        let prev = last_edit_open_key.replace((tid, did, wants));
        if prev != (tid, did, wants) && wants {
            let owner = Owner::current();
            owner.run(|| {
                set_timeout(Duration::ZERO, move || {
                    if let EditorLockOutcomeDto::FocusOther { tab_id: other } =
                        backend.acquire_lock(tid, did, true)
                    {
                        on_focus_tab(other);
                    }
                });
            });
        }
    });

    // React to controlled `mode` transitions from the hosting TSX shell.
    effect(move || {
        let next = props.mode.get();
        let prev = last_controlled_mode.replace(next);
        if prev == next {
            return;
        }
        let Some(target) = next else {
            return;
        };
        let tid = tab_id.get_untracked();
        let did = document_id.get_untracked();
        let owner = Owner::current();
        owner.run(|| {
            set_timeout(Duration::ZERO, move || match target {
                DocumentCanvasMode::Edit => {
                    if let EditorLockOutcomeDto::FocusOther { tab_id: other } =
                        backend.acquire_lock(tid, did, true)
                    {
                        on_focus_tab(other);
                    }
                }
                DocumentCanvasMode::Read => {
                    let _ = backend.finish_lock(tid, did);
                }
            });
        });
    });

    let active_mode = computed(move || {
        let tid = tab_id.get();
        let did = document_id.get();
        backend.editor_revision.get();
        backend.owns_lock(tid, did)
    });

    let wide_paper = move || match props.paper_width.get() {
        Some(DocumentPaperWidth::Wide) => true,
        Some(DocumentPaperWidth::Standard) => false,
        None => backend.is_wide_paper(),
    };

    let show_word_count = move || match props.show_word_count.get() {
        Some(value) => value,
        None => backend.show_word_count(),
    };

    let auto_focus_body = props.auto_focus_body;

    view()
        .test_id("document-canvas")
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .child(dynamic(move || {
            let tid = tab_id.get();
            let did = document_id.get();
            let is_editing = active_mode.get();
            untracked(move || {
                if is_editing {
                    editing_canvas(
                        backend,
                        tid,
                        did,
                        find,
                        save_timer,
                        wide_paper,
                        show_word_count,
                        outline_req,
                        find_req,
                        asset_file_req,
                        request_asset_sig,
                        export_asset_sig,
                        auto_focus_body.get_untracked(),
                        open_task_sig,
                        open_doc_sig,
                        emit_nonce,
                        push_headings,
                    )
                    .into_element()
                } else {
                    reading_canvas(
                        backend,
                        tid,
                        did,
                        find,
                        wide_paper,
                        show_word_count,
                        outline_req,
                        find_req,
                        export_asset_sig,
                        open_task_sig,
                        open_doc_sig,
                        emit_nonce,
                        on_focus_tab,
                        push_headings,
                    )
                    .into_element()
                }
            })
        }))
        .into_element()
}

// ---------------------------------------------------------------------
// Direct registry backend (zero dependency on `shell::Store`)
// ---------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(super) struct CanvasBackend {
    workspace_id: u32,
    pub(super) revision: Signal<u64>,
    preferences_revision: Signal<u64>,
    editor_revision: Signal<u64>,
}

impl CanvasBackend {
    fn connect(workspace_id: u32) -> Option<Self> {
        let signals = with_workspace_mut(workspace_id, |entry| entry.ensure_reactive()).ok()?;
        Some(Self {
            workspace_id,
            revision: signals.revision,
            preferences_revision: signals.preferences_revision,
            editor_revision: signals.editor_revision,
        })
    }

    fn sync_signals(self, rev: Option<u64>, ed_rev: Option<u64>) {
        if let Some(next) = rev {
            self.revision.try_set(next);
        }
        if let Some(next) = ed_rev {
            self.editor_revision.try_set(next);
        }
    }

    fn document(self, document_id: i64) -> Option<Document> {
        with_workspace(self.workspace_id, |entry| {
            entry.workspace.document(document_id).ok().flatten()
        })
        .ok()
        .flatten()
    }

    fn book_name(self, book_id: i64) -> String {
        with_workspace(self.workspace_id, |entry| {
            entry
                .workspace
                .knowledge_base(book_id)
                .ok()
                .flatten()
                .map(|book| book.name)
        })
        .ok()
        .flatten()
        .unwrap_or_else(|| "知识库".to_owned())
    }

    fn is_wide_paper(self) -> bool {
        self.preferences_revision.get();
        with_workspace(self.workspace_id, |entry| {
            entry
                .workspace
                .preference(PREF_DOCUMENT_WIDTH)
                .ok()
                .flatten()
                .as_deref()
                == Some("wide")
        })
        .unwrap_or(false)
    }

    fn show_word_count(self) -> bool {
        self.preferences_revision.get();
        with_workspace(self.workspace_id, |entry| {
            entry
                .workspace
                .preference(PREF_WORD_COUNT)
                .ok()
                .flatten()
                .as_deref()
                != Some("false")
        })
        .unwrap_or(true)
    }

    fn owns_lock(self, tab_id: u32, document_id: i64) -> bool {
        with_workspace(self.workspace_id, |entry| {
            entry
                .drafts
                .iter()
                .any(|d| d.tab_id == tab_id && d.document_id == document_id)
        })
        .unwrap_or(false)
    }

    fn locked_by_tab(self, document_id: i64) -> Option<u32> {
        with_workspace(self.workspace_id, |entry| {
            entry
                .drafts
                .iter()
                .find(|d| d.document_id == document_id)
                .map(|d| d.tab_id)
        })
        .ok()
        .flatten()
    }

    fn acquire_lock(
        self,
        tab_id: u32,
        document_id: i64,
        notify_sync: bool,
    ) -> EditorLockOutcomeDto {
        let mut ed_rev = None;
        let outcome = with_workspace_mut(self.workspace_id, |entry| {
            let outcome = entry.acquire_lock(tab_id, document_id);
            if matches!(outcome, EditorLockOutcomeDto::Granted { .. }) {
                ed_rev = Some(entry.editor_revision);
            }
            outcome
        })
        .unwrap_or_else(|err| EditorLockOutcomeDto::Unavailable { reason: err });
        if notify_sync {
            self.sync_signals(None, ed_rev);
        }
        outcome
    }

    fn finish_lock(self, tab_id: u32, document_id: i64) -> bool {
        let now = now_ms();
        let res = with_workspace_mut(self.workspace_id, |entry| {
            let ok = entry.finish_editor_lock(tab_id, document_id, now);
            (ok, entry.revision, entry.editor_revision)
        });
        match res {
            Ok((Ok(true), rev, ed_rev)) => {
                self.sync_signals(Some(rev), Some(ed_rev));
                true
            }
            Ok((_, rev, ed_rev)) => {
                self.sync_signals(Some(rev), Some(ed_rev));
                false
            }
            Err(_) => false,
        }
    }

    fn draft_snapshot(
        self,
        tab_id: u32,
        document_id: i64,
    ) -> Option<(i64, String, String, EditorSaveStateDto, bool)> {
        with_workspace(self.workspace_id, |entry| {
            entry
                .drafts
                .iter()
                .find(|d| d.tab_id == tab_id && d.document_id == document_id)
                .map(|d| {
                    (
                        d.book_id,
                        d.title.clone(),
                        d.body.clone(),
                        d.save_state,
                        d.composing(),
                    )
                })
        })
        .ok()
        .flatten()
    }

    fn canvas_state(self, tab_id: u32, document_id: i64) -> Option<DocumentCanvasStateDto> {
        with_workspace(self.workspace_id, |entry| {
            let doc = entry.workspace.document(document_id).ok().flatten();
            let lock = entry.drafts.iter().find(|d| d.document_id == document_id);
            let exists = doc.is_some() || lock.is_some();
            let (mode, save_state, composing, dirty, title, version, conflict_version) = match lock
            {
                Some(draft) if draft.tab_id == tab_id => (
                    DocumentCanvasMode::Edit,
                    draft.save_state,
                    draft.composing(),
                    draft.dirty(),
                    draft.title.clone(),
                    draft.base_version,
                    draft.conflict_version,
                ),
                _ => (
                    DocumentCanvasMode::Read,
                    EditorSaveStateDto::Saved,
                    false,
                    false,
                    doc.as_ref().map(|d| d.title.clone()).unwrap_or_default(),
                    doc.as_ref().map(|d| d.version).unwrap_or(0),
                    None,
                ),
            };
            DocumentCanvasStateDto {
                mode,
                save_state,
                composing,
                dirty,
                title,
                word_count: doc.as_ref().map(|d| d.word_count).unwrap_or(0),
                version,
                conflict_version,
                locked_by_tab_id: lock.map(|d| d.tab_id),
                exists,
            }
        })
        .ok()
    }

    fn record_edit(
        self,
        tab_id: u32,
        document_id: i64,
        title: Option<String>,
        body: Option<String>,
    ) -> bool {
        let now = now_ms();
        let next = with_workspace_mut(self.workspace_id, |entry| {
            entry.record_draft_edit(tab_id, document_id, title, body, now)
        })
        .ok()
        .flatten();
        if let Some(ed_rev) = next {
            self.sync_signals(None, Some(ed_rev));
            true
        } else {
            false
        }
    }

    fn set_composing(
        self,
        tab_id: u32,
        document_id: i64,
        title_field: bool,
        composing: bool,
    ) -> bool {
        let next = with_workspace_mut(self.workspace_id, |entry| {
            let draft = entry
                .drafts
                .iter_mut()
                .find(|d| d.tab_id == tab_id && d.document_id == document_id)?;
            let changed = if title_field {
                let prev = draft.composing_title;
                draft.composing_title = composing;
                prev != composing
            } else {
                let prev = draft.composing_body;
                draft.composing_body = composing;
                prev != composing
            };
            changed.then(|| entry.bump_editor_revision())
        })
        .ok()
        .flatten();
        if let Some(ed_rev) = next {
            self.sync_signals(None, Some(ed_rev));
        }
        next.is_some()
    }

    fn flush_one(self, tab_id: u32, document_id: i64) -> bool {
        let res = with_workspace_mut(self.workspace_id, |entry| {
            let ok = entry.flush_one(tab_id, document_id);
            (ok, entry.revision, entry.editor_revision)
        });
        match res {
            Ok((Ok(saved), rev, ed_rev)) => {
                self.sync_signals(Some(rev), Some(ed_rev));
                saved
            }
            Ok((_, rev, ed_rev)) => {
                self.sync_signals(Some(rev), Some(ed_rev));
                false
            }
            Err(_) => false,
        }
    }

    fn next_timer_due_ms(self, tab_id: u32, document_id: i64, now_ms: u64) -> Option<u64> {
        with_workspace(self.workspace_id, |entry| {
            let draft = entry
                .drafts
                .iter()
                .find(|d| d.tab_id == tab_id && d.document_id == document_id)?;
            if draft.composing() {
                return None;
            }
            let mut due: Option<u64> = None;
            if matches!(
                draft.save_state,
                EditorSaveStateDto::Dirty | EditorSaveStateDto::Failed
            ) && let (Some(last), Some(dirty_since)) = (draft.last_edit_ms, draft.dirty_since_ms)
            {
                let base = last
                    .saturating_add(SAVE_IDLE_MS)
                    .min(dirty_since.saturating_add(SAVE_LIMIT_MS));
                let save_due = draft.save_retry_at_ms.map_or(base, |r| base.max(r));
                due = Some(save_due);
            }
            if draft.pending_checkpoint.is_some()
                && let Some(last) = draft.last_edit_ms
            {
                let history_since = draft.history_since_ms.unwrap_or(last);
                let base = last
                    .saturating_add(CHECKPOINT_IDLE_MS)
                    .min(history_since.saturating_add(CHECKPOINT_LIMIT_MS));
                let cp_due = draft.history_retry_at_ms.map_or(base, |r| base.max(r));
                due = Some(due.map_or(cp_due, |d| d.min(cp_due)));
            }
            due.map(|target| target.saturating_sub(now_ms))
        })
        .ok()
        .flatten()
    }

    fn run_scheduled_save(self, tab_id: u32, document_id: i64) {
        let now_ms = now_ms();
        let res = with_workspace_mut(self.workspace_id, |entry| {
            let Some(index) = entry
                .drafts
                .iter()
                .position(|d| d.tab_id == tab_id && d.document_id == document_id)
            else {
                return (entry.revision, entry.editor_revision);
            };
            let draft = &entry.drafts[index];
            if draft.composing() {
                return (entry.revision, entry.editor_revision);
            }
            if matches!(
                draft.save_state,
                EditorSaveStateDto::Dirty | EditorSaveStateDto::Failed
            ) && let (Some(last), Some(dirty_since)) = (draft.last_edit_ms, draft.dirty_since_ms)
            {
                let base = last
                    .saturating_add(SAVE_IDLE_MS)
                    .min(dirty_since.saturating_add(SAVE_LIMIT_MS));
                let save_due = draft.save_retry_at_ms.map_or(base, |r| base.max(r));
                if now_ms >= save_due {
                    let _ = entry.flush_one(tab_id, document_id);
                }
            }
            if entry
                .drafts
                .get(index)
                .is_some_and(|d| d.pending_checkpoint.is_some())
            {
                let force = entry.drafts[index].last_edit_ms.is_some_and(|last| {
                    should_snapshot(
                        last,
                        entry.drafts[index].last_checkpoint_ms,
                        now_ms,
                        CHECKPOINT_IDLE_MS,
                        CHECKPOINT_LIMIT_MS,
                    )
                });
                if force {
                    let _ = entry.save_checkpoint_if_due(tab_id, document_id, now_ms, false);
                }
            }
            (entry.revision, entry.editor_revision)
        });
        if let Ok((rev, ed_rev)) = res {
            self.sync_signals(Some(rev), Some(ed_rev));
        }
    }

    fn schedule_timer(self, tab_id: u32, document_id: i64, slot: Stored<Option<Spawned<()>>>) {
        let Some(wait_ms) = self.next_timer_due_ms(tab_id, document_id, now_ms()) else {
            slot.replace(None);
            return;
        };
        let delay = Duration::from_millis(wait_ms.max(1));
        let task = spawn(async move {
            timer(delay).await;
            self.run_scheduled_save(tab_id, document_id);
            let still_due = self.next_timer_due_ms(tab_id, document_id, now_ms());
            if let Some(next_ms) = still_due {
                let next_wait = Duration::from_millis(next_ms.max(WRITE_RETRY_MS.min(100)));
                timer(next_wait).await;
                self.run_scheduled_save(tab_id, document_id);
            }
        });
        slot.replace(Some(task));
    }

    fn toggle_reading_checklist(self, document_id: i64, body: &str) {
        let res = with_workspace_mut(self.workspace_id, |entry| {
            if entry.drafts.iter().any(|d| d.document_id == document_id) {
                return None;
            }
            let doc = entry.workspace.document(document_id).ok().flatten()?;
            if entry
                .workspace
                .update_document_body_and_references(
                    document_id,
                    &doc.title,
                    body,
                    Some(doc.version),
                )
                .is_ok()
            {
                Some(entry.bump_revision())
            } else {
                None
            }
        });
        if let Ok(Some(rev)) = res {
            self.sync_signals(Some(rev), None);
        }
    }

    fn promote_checklist_item(
        self,
        tab_id: u32,
        document_id: i64,
        editor_body: &str,
        title: &str,
        project_id: Option<i64>,
    ) -> Option<crate::domain::Promotion> {
        let now = now_ms();
        let res = with_workspace_mut(self.workspace_id, |entry| {
            let promoted = entry
                .promote_checklist_for_tab(tab_id, document_id, editor_body, title, project_id, now)
                .ok();
            (promoted, entry.revision, entry.editor_revision)
        });
        match res {
            Ok((promoted, rev, ed_rev)) => {
                self.sync_signals(Some(rev), Some(ed_rev));
                promoted
            }
            Err(_) => None,
        }
    }

    fn task(self, task_id: i64) -> Option<TaskAggregate> {
        with_workspace(self.workspace_id, |entry| {
            entry.workspace.task(task_id).ok().flatten()
        })
        .ok()
        .flatten()
    }

    fn toggle_circle(self, task_id: i64) {
        let rev = with_workspace_mut(self.workspace_id, |entry| {
            if entry.workspace.toggle_task_circle(task_id).is_ok() {
                Some(entry.bump_revision())
            } else {
                None
            }
        })
        .ok()
        .flatten();
        if let Some(next) = rev {
            self.sync_signals(Some(next), None);
        }
    }

    fn projects(self) -> Vec<Project> {
        with_workspace(self.workspace_id, |entry| {
            entry.workspace.projects().unwrap_or_default()
        })
        .unwrap_or_default()
    }

    fn live_tasks(self) -> Vec<TaskAggregate> {
        with_workspace(self.workspace_id, |entry| {
            let Ok(groups) = entry.workspace.task_groups() else {
                return Vec::new();
            };
            groups
                .lists()
                .into_iter()
                .flatten()
                .filter(|agg| agg.task.trashed_at.is_none())
                .cloned()
                .collect()
        })
        .unwrap_or_default()
    }

    fn document_titles_matching(self, query: &str, limit: usize) -> Vec<(i64, String)> {
        with_workspace(self.workspace_id, |entry| {
            entry
                .workspace
                .document_titles_matching(query, limit)
                .unwrap_or_default()
        })
        .unwrap_or_default()
    }

    fn is_mention_live(self, kind: &str, target_id: i64) -> bool {
        with_workspace(self.workspace_id, |entry| match kind {
            "document" => entry
                .workspace
                .document(target_id)
                .ok()
                .flatten()
                .is_some_and(|_| {
                    entry
                        .workspace
                        .catalog_node_of_document(target_id)
                        .ok()
                        .flatten()
                        .is_some_and(|node| {
                            !entry
                                .workspace
                                .catalog_node_is_trashed(node.id)
                                .unwrap_or(true)
                        })
                }),
            "project" => entry
                .workspace
                .projects()
                .unwrap_or_default()
                .iter()
                .any(|p| p.id == target_id),
            "task" => entry
                .workspace
                .task(target_id)
                .ok()
                .flatten()
                .is_some_and(|agg| agg.task.trashed_at.is_none()),
            _ => true,
        })
        .unwrap_or(false)
    }

    pub(super) fn save_asset(
        self,
        document_id: i64,
        file_name: &str,
        mime_type: &str,
        data: &[u8],
    ) -> Option<crate::domain::DocumentAssetMeta> {
        let mut rev = None;
        let saved = with_workspace_mut(self.workspace_id, |entry| {
            let meta = entry
                .workspace
                .save_document_asset(document_id, file_name, mime_type, data)
                .ok()?;
            entry.bump_revision();
            rev = Some(entry.revision);
            Some(meta)
        })
        .ok()
        .flatten();
        self.sync_signals(rev, None);
        saved
    }

    pub(super) fn asset_meta(self, asset_id: i64) -> Option<crate::domain::DocumentAssetMeta> {
        with_workspace(self.workspace_id, |entry| {
            entry
                .workspace
                .document_asset(asset_id)
                .ok()
                .flatten()
                .map(|a| crate::domain::DocumentAssetMeta {
                    id: a.id,
                    document_id: a.document_id,
                    file_name: a.file_name,
                    mime_type: a.mime_type,
                    byte_size: a.byte_size,
                    created_at: a.created_at,
                })
        })
        .ok()
        .flatten()
    }

    pub(super) fn asset_data_uri(self, asset_id: i64) -> Option<String> {
        with_workspace(self.workspace_id, |entry| {
            let asset = entry.workspace.document_asset(asset_id).ok().flatten()?;
            if !asset.mime_type.starts_with("image/") {
                return None;
            }
            Some(format!(
                "data:{};base64,{}",
                asset.mime_type,
                crate::bridge::workspace::encode_base64(&asset.data)
            ))
        })
        .ok()
        .flatten()
    }
}

// ---------------------------------------------------------------------
// Pure helpers (unit-tested below)
// ---------------------------------------------------------------------

fn extract_headings(doc: &Node) -> Vec<DocumentHeadingDto> {
    let mut items = Vec::new();
    let mut ordinal = 0_u64;
    for child in doc.content().iter() {
        if child.ty().name() == "heading" {
            let level = child
                .attrs()
                .get("level")
                .and_then(Value::as_u64)
                .unwrap_or(1);
            let text = child.text_content();
            if !text.trim().is_empty() {
                items.push(DocumentHeadingDto {
                    ordinal,
                    level,
                    text,
                });
            }
            ordinal += 1;
        }
    }
    items
}

// ---------------------------------------------------------------------
// Reading mode
// ---------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn reading_canvas(
    backend: CanvasBackend,
    tab_id: u32,
    document_id: i64,
    find: DocumentFind,
    wide_paper: impl Fn() -> bool + Copy + 'static,
    show_word_count: impl Fn() -> bool + Copy + 'static,
    outline_req: Signal<Option<(u32, u64)>>,
    find_req: Signal<Option<(bool, u64)>>,
    export_asset_sig: Signal<Option<(i64, String, u64)>>,
    open_task_sig: Signal<Option<(i64, u64)>>,
    open_doc_sig: Signal<Option<(i64, u64)>>,
    emit_nonce: Signal<u64>,
    on_focus_tab: impl Fn(u32) + Copy + 'static,
    push_headings: impl Fn(Vec<DocumentHeadingDto>) + Copy + 'static,
) -> impl IntoElement {
    if backend.document(document_id).is_none() {
        return empty_state("文档不存在", "它可能已被删除；关闭此标签页即可").into_element();
    }

    let request_edit = move || match backend.acquire_lock(tab_id, document_id, true) {
        EditorLockOutcomeDto::Granted { .. } | EditorLockOutcomeDto::Unavailable { .. } => {}
        EditorLockOutcomeDto::FocusOther { tab_id: other } => on_focus_tab(other),
    };

    on_key_with(
        "e",
        KeyOptions {
            when: When::NotEditing,
            ..Default::default()
        },
        move |_| request_edit(),
    );
    super::keymap::on_key_with_action(
        super::keymap::TOGGLE_READ_EDIT,
        KeyOptions {
            when: When::Always,
            over_focused: OverFocused::Always,
            ..Default::default()
        },
        move |_| request_edit(),
    );

    let committed = computed(move || {
        backend.revision.get();
        backend.document(document_id)
    });
    let committed_body = computed(move || {
        committed.with(|doc| doc.as_ref().map(|d| d.body.clone()).unwrap_or_default())
    });
    let shown_body = linked_signal(move || committed_body.get());
    let built_body = stored(shown_body.get_untracked());
    let generation = stored(0_u64);
    let epoch = computed(move || {
        let body = shown_body.get();
        if built_body.with(|built| *built != body) {
            generation.with(|value| *value += 1);
        }
        generation.with(|value| *value)
    });
    // Stored (not Signal) so rebuilding inside `dynamic` never writes a signal during render.
    let current_session: Stored<Option<EditorSession>> = stored(None);
    let last_outline_nonce = stored(0_u64);
    let last_find_nonce = stored(0_u64);

    super::keymap::on_key_with_action(
        super::keymap::DOCUMENT_FIND,
        KeyOptions {
            when: When::Always,
            over_focused: OverFocused::Always,
            ..Default::default()
        },
        move |_| {
            current_session.with(|session| find.open_find(session.as_ref()));
        },
    );

    effect(move || {
        let Some((ordinal, nonce)) = outline_req.get() else {
            return;
        };
        if last_outline_nonce.replace(nonce) == nonce {
            return;
        }
        current_session.with(|session| {
            if let Some(session) = session {
                reveal_heading(session, ordinal as usize);
            }
        });
    });

    effect(move || {
        let Some((replace, nonce)) = find_req.get() else {
            return;
        };
        if last_find_nonce.replace(nonce) == nonce {
            return;
        }
        current_session.with(|session| {
            if replace {
                find.open_replace(session.as_ref());
            } else {
                find.open_find(session.as_ref());
            }
        });
    });

    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_row()
        .justify_center()
        .px_4()
        .child(
            view()
                .test_id("document-paper")
                .relative()
                .w_full()
                .max_w(px(860.0))
                .style_when(wide_paper, |s| s.max_w(px(1120.0)))
                .flex_1()
                .min_h(px(0.0))
                .pt_8()
                .pb_4()
                .px_10()
                .style_when(|| window().width.0 < 960.0, |s| s.px_4().pt_4())
                .flex_col()
                .gap_1()
                .child(
                    text(move || {
                        committed
                            .with(|doc| doc.as_ref().map(|d| d.title.clone()).unwrap_or_default())
                    })
                    .text_size(px(editor_ui::PAPER_TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .text_color(tokens::fg_primary),
                )
                .child(
                    text(move || {
                        committed.with(|doc| {
                            let Some(doc) = doc.as_ref() else {
                                return String::new();
                            };
                            let book = backend.book_name(doc.book_id);
                            let updated = doc.updated_at.split(' ').next().unwrap_or("");
                            format!("{book} · {updated} 更新")
                        })
                    })
                    .text_size(px(11.0))
                    .tabular_nums()
                    .text_color(tokens::fg_muted)
                    .mb_3(),
                )
                .child(dynamic(move || {
                    let epoch_value = epoch.get();
                    let body = shown_body.get_untracked();
                    built_body.replace(body.clone());
                    let session = build_reading_session(
                        &body,
                        NodeViews::new()
                            .with(
                                "taskItem",
                                Arc::new(CanvasReadingTaskItem {
                                    backend,
                                    document_id,
                                    shown_body,
                                    built_body,
                                }),
                            )
                            .with(
                                CARD_NODE,
                                Arc::new(CanvasTaskCardView {
                                    backend,
                                    open_task: open_task_sig,
                                    nonce: emit_nonce,
                                }),
                            )
                            .with(
                                super::kanon::MENTION_NODE,
                                Arc::new(CanvasMentionView {
                                    backend,
                                    open_doc: open_doc_sig,
                                    nonce: emit_nonce,
                                }),
                            )
                            .with(
                                super::CALLOUT_NODE,
                                Arc::new(super::blocks::CanvasCalloutView { editable: false }),
                            )
                            .with(
                                "codeBlock",
                                Arc::new(super::blocks::CanvasCodeBlockView { editable: false }),
                            )
                            .with(
                                "image",
                                Arc::new(super::blocks::CanvasImageView { backend }),
                            )
                            .with(
                                super::ASSET_NODE,
                                Arc::new(super::blocks::CanvasAssetCardView {
                                    backend,
                                    export_asset: export_asset_sig,
                                    nonce: emit_nonce,
                                }),
                            )
                            .with(
                                super::MATH_NODE,
                                Arc::new(super::blocks::CanvasMathBlockView { editable: false }),
                            ),
                    );
                    let headings = extract_headings(session.state().doc());
                    current_session.replace(Some(session.clone()));
                    find.attach_session(&session);
                    let owner = Owner::current();
                    owner.run(|| {
                        set_timeout(Duration::ZERO, move || push_headings(headings));
                    });
                    editor_ui::paper_body()
                        .key(format!("canvas-reading-{document_id}-{epoch_value}"))
                        .editor(session)
                        .editable(false)
                        .flex_1()
                        .min_h(px(0.0))
                        .accessibility_label("文档正文")
                        .placeholder("正文为空")
                        .show_only_when_editable(false)
                        .into_element()
                }))
                .child(when(show_word_count, move || {
                    text(move || {
                        committed.with(|doc| {
                            doc.as_ref()
                                .map(|d| format!("{} 字", d.word_count))
                                .unwrap_or_default()
                        })
                    })
                    .text_size(px(11.0))
                    .tabular_nums()
                    .text_color(tokens::fg_muted)
                    .pt_2()
                }))
                .child(find_bar(find, false, move || {
                    current_session.with(|session| session.clone())
                })),
        )
        .into_element()
}

// ---------------------------------------------------------------------
// Editing mode
// ---------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn editing_canvas(
    backend: CanvasBackend,
    tab_id: u32,
    document_id: i64,
    find: DocumentFind,
    save_timer: Stored<Option<Spawned<()>>>,
    wide_paper: impl Fn() -> bool + Copy + 'static,
    show_word_count: impl Fn() -> bool + Copy + 'static,
    outline_req: Signal<Option<(u32, u64)>>,
    find_req: Signal<Option<(bool, u64)>>,
    asset_file_req: Signal<Option<(String, u64)>>,
    request_asset_sig: Signal<Option<(bool, u64)>>,
    export_asset_sig: Signal<Option<(i64, String, u64)>>,
    auto_focus_body: bool,
    open_task_sig: Signal<Option<(i64, u64)>>,
    open_doc_sig: Signal<Option<(i64, u64)>>,
    emit_nonce: Signal<u64>,
    push_headings: impl Fn(Vec<DocumentHeadingDto>) + Copy + 'static,
) -> impl IntoElement {
    let Some((_, _, initial_body, _, _)) = backend.draft_snapshot(tab_id, document_id) else {
        return empty_state("文档编辑锁已释放", "请重新进入编辑模式").into_element();
    };
    let session = build_session(
        &initial_body,
        NodeViews::new()
            .with(
                CARD_NODE,
                Arc::new(CanvasTaskCardView {
                    backend,
                    open_task: open_task_sig,
                    nonce: emit_nonce,
                }),
            )
            .with(
                super::kanon::MENTION_NODE,
                Arc::new(CanvasMentionView {
                    backend,
                    open_doc: open_doc_sig,
                    nonce: emit_nonce,
                }),
            )
            .with(
                super::CALLOUT_NODE,
                Arc::new(super::blocks::CanvasCalloutView { editable: true }),
            )
            .with(
                "codeBlock",
                Arc::new(super::blocks::CanvasCodeBlockView { editable: true }),
            )
            .with(
                "image",
                Arc::new(super::blocks::CanvasImageView { backend }),
            )
            .with(
                super::ASSET_NODE,
                Arc::new(super::blocks::CanvasAssetCardView {
                    backend,
                    export_asset: export_asset_sig,
                    nonce: emit_nonce,
                }),
            )
            .with(
                super::MATH_NODE,
                Arc::new(super::blocks::CanvasMathBlockView { editable: true }),
            ),
    );
    let outline_session = session.clone();
    find.attach_session(&session);

    let last_outline_nonce = stored(0_u64);
    let last_find_nonce = stored(0_u64);
    let last_asset_nonce = stored(0_u64);
    {
        let asset_session = session.clone();
        effect(move || {
            let Some((path, nonce)) = asset_file_req.get() else {
                return;
            };
            if last_asset_nonce.replace(nonce) == nonce {
                return;
            }
            let asset_session = asset_session.clone();
            untracked(|| {
                if let Ok((file_name, mime, bytes)) =
                    crate::bridge::workspace::read_asset_file(&path)
                    && let Some(saved) = backend.save_asset(document_id, &file_name, mime, &bytes)
                {
                    super::blocks::insert_asset_node(
                        &asset_session,
                        saved.id,
                        &saved.file_name,
                        &saved.mime_type,
                    );
                }
            });
        });
    }
    {
        let find_session = session.clone();
        super::keymap::on_key_with_action(
            super::keymap::DOCUMENT_FIND,
            KeyOptions {
                when: When::Always,
                over_focused: OverFocused::Always,
                ..Default::default()
            },
            move |_| find.open_find(Some(&find_session)),
        );
    }
    {
        let replace_session = session.clone();
        super::keymap::on_key_with_action(
            super::keymap::DOCUMENT_REPLACE,
            KeyOptions {
                when: When::Always,
                over_focused: OverFocused::Always,
                ..Default::default()
            },
            move |_| find.open_replace(Some(&replace_session)),
        );
    }

    effect(move || {
        let Some((ordinal, nonce)) = outline_req.get() else {
            return;
        };
        if last_outline_nonce.replace(nonce) == nonce {
            return;
        }
        reveal_heading(&outline_session, ordinal as usize);
    });

    {
        let trigger_session = session.clone();
        effect(move || {
            let Some((replace, nonce)) = find_req.get() else {
                return;
            };
            if last_find_nonce.replace(nonce) == nonce {
                return;
            }
            if replace {
                find.open_replace(Some(&trigger_session));
            } else {
                find.open_find(Some(&trigger_session));
            }
        });
    }

    let composing = computed(move || {
        backend.editor_revision.get();
        backend
            .draft_snapshot(tab_id, document_id)
            .is_some_and(|(_, _, _, _, c)| c)
    });
    let blank = computed(move || {
        backend.editor_revision.get();
        backend
            .draft_snapshot(tab_id, document_id)
            .is_some_and(|(_, _, body, _, _)| body.trim().is_empty())
    });

    let title_input = element_ref();
    let body_focused = signal(false);
    let promote_open = signal(false);
    let card_picker_open = signal(false);
    let card_from_slash = signal(false);
    let card_filter = signal(String::new());
    let active_popup: Signal<Option<&'static str>> = signal(None);
    let link_open = signal(false);
    effect(move || {
        if link_open.get() {
            active_popup.set(Some("link"));
        } else if active_popup.get_untracked() == Some("link") {
            active_popup.set(None);
        }
    });
    effect(move || {
        if active_popup.get() != Some("link") && link_open.get_untracked() {
            link_open.set(false);
        }
    });
    let painter_marks: Signal<Option<Vec<nsh_base::rich_editor::model::Mark>>> = signal(None);
    let open_card_picker = move |from_slash: bool| {
        card_from_slash.set(from_slash);
        card_filter.set(String::new());
        promote_open.set(false);
        link_open.set(false);
        card_picker_open.set(true);
    };
    let open_asset_picker = move |image_only: bool| {
        let next = emit_nonce.get_untracked().wrapping_add(1);
        emit_nonce.set(next);
        request_asset_sig.set(Some((image_only, next)));
    };
    on_key_with(
        "mod+shift+k",
        KeyOptions {
            when: When::Always,
            over_focused: OverFocused::Always,
            ..Default::default()
        },
        move |_| {
            if !composing.get_untracked() {
                link_open.update(|v| *v = !*v);
            }
        },
    );
    // Format painter Escape binding mounts only while active and no bar/picker owns Escape.

    let finish_if_available = move || {
        if !composing.get_untracked()
            && !promote_open.get_untracked()
            && !card_picker_open.get_untracked()
        {
            let _ = backend.finish_lock(tab_id, document_id);
        }
    };
    super::keymap::on_key_with_action(
        super::keymap::TOGGLE_READ_EDIT,
        KeyOptions {
            when: When::Always,
            over_focused: OverFocused::Always,
            ..Default::default()
        },
        move |_| finish_if_available(),
    );

    let on_title = move |title: &str| {
        if backend.record_edit(tab_id, document_id, Some(title.to_owned()), None) {
            backend.schedule_timer(tab_id, document_id, save_timer);
        }
    };

    let emitted_body = stored(session.state().doc().clone());
    let change_session = stored(session.clone());
    let capture_body = move || {
        let extracted = change_session.with(|session| {
            let state = session.state();
            emitted_body.with(|previous| {
                if previous.ptr_eq(state.doc()) {
                    return None;
                }
                *previous = state.doc().clone();
                let headings = extract_headings(state.doc());
                Some((doc_markdown(session), headings))
            })
        });
        if let Some((body, headings)) = extracted {
            push_headings(headings);
            if backend.record_edit(tab_id, document_id, None, Some(body)) {
                backend.schedule_timer(tab_id, document_id, save_timer);
            }
        }
    };

    // Emit initial headings for the editing session.
    {
        let initial_headings = extract_headings(session.state().doc());
        let owner = Owner::current();
        owner.run(|| set_timeout(Duration::ZERO, move || push_headings(initial_headings)));
    }

    let editor_events = signal(0_u64);
    let listener = session.subscribe(Arc::new(move |_| {
        editor_events.update(|events| *events += 1)
    }));
    let subscribed = session.clone();
    cleanup(move || subscribed.unsubscribe(listener));

    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .child(when(
            move || {
                painter_marks.with(Option::is_some)
                    && !find.open.get()
                    && !card_picker_open.get()
                    && !link_open.get()
            },
            move || {
                on_key_with(
                    "escape",
                    KeyOptions {
                        when: When::Always,
                        over_focused: OverFocused::Always,
                        ..Default::default()
                    },
                    move |_| painter_marks.set(None),
                );
                view().hidden()
            },
        ))
        .child(toolbar(
            session.clone(),
            editor_events,
            composing,
            promote_open,
            card_picker_open,
            active_popup,
            link_open,
            painter_marks,
            move || open_card_picker(false),
            open_asset_picker,
        ))
        .child(super::blocks::table_contextual_bar(
            session.clone(),
            editor_events,
            composing,
        ))
        .child(promote_panel(
            backend,
            session.clone(),
            tab_id,
            document_id,
            editor_events,
            composing,
            promote_open,
            save_timer,
        ))
        .child(task_card_picker(
            backend,
            session.clone(),
            card_picker_open,
            card_from_slash,
            card_filter,
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .justify_center()
                .px_4()
                .child(
                    view()
                        .test_id("document-paper")
                        .relative()
                        .w_full()
                        .max_w(px(860.0))
                        .style_when(wide_paper, |s| s.max_w(px(1120.0)))
                        .flex_1()
                        .min_h(px(0.0))
                        .pt_8()
                        .pb_4()
                        .px_10()
                        .style_when(|| window().width.0 < 960.0, |s| s.px_4().pt_4())
                        .gap_4()
                        .child(
                            editor_ui::paper_title(
                                move || {
                                    backend.editor_revision.get();
                                    backend
                                        .draft_snapshot(tab_id, document_id)
                                        .map(|(_, title, _, _, _)| title)
                                        .unwrap_or_default()
                                },
                                on_title,
                            )
                            .element_ref(&title_input)
                            .on_composition_change(
                                move |event: &nsh_core::element::Composition| {
                                    backend.set_composing(
                                        tab_id,
                                        document_id,
                                        true,
                                        event.composing,
                                    );
                                    if !event.composing {
                                        backend.schedule_timer(tab_id, document_id, save_timer);
                                    }
                                },
                            ),
                        )
                        .child(
                            editor_ui::paper_body()
                                .key(format!("canvas-editing-{document_id}"))
                                .editor(session.clone())
                                .auto_focus(auto_focus_body && !find.open.get_untracked())
                                .flex_1()
                                .min_h(px(0.0))
                                .style_when(blank, |s| s.flex_none().min_h(px(72.0)))
                                .accessibility_label("文档正文")
                                .placeholder("开始写作，或输入 / 插入内容")
                                .on_focus(move || body_focused.set(true))
                                .on_blur(move || body_focused.set(false))
                                .bubble_menu_placement(Placement::Bottom)
                                .bubble_menu(caret_bubble_menu(
                                    backend,
                                    session.clone(),
                                    editor_events,
                                    body_focused,
                                    composing,
                                    link_open,
                                    move || open_card_picker(true),
                                    open_asset_picker,
                                ))
                                .on_paste_files({
                                    let paste_session = session.clone();
                                    move |paste: &nsh_base::rich_editor::view::RichEditorPastedFiles| {
                                        for file in &paste.files {
                                            if file.data.is_empty()
                                                || file.data.len()
                                                    > crate::domain::MAX_DOCUMENT_ASSET_BYTES
                                            {
                                                continue;
                                            }
                                            let mime = if file.mime.trim().is_empty() {
                                                crate::bridge::workspace::mime_from_extension(
                                                    std::path::Path::new(&file.name),
                                                )
                                            } else {
                                                file.mime.as_str()
                                            };
                                            if let Some(saved) = backend.save_asset(
                                                document_id,
                                                &file.name,
                                                mime,
                                                &file.data,
                                            ) {
                                                super::blocks::insert_asset_node(
                                                    &paste_session,
                                                    saved.id,
                                                    &saved.file_name,
                                                    &saved.mime_type,
                                                );
                                            }
                                        }
                                    }
                                })
                                .on_selection_change({
                                    let paint_session = session.clone();
                                    move |sel: &nsh_base::rich_editor::view::RichEditorSelection| {
                                        if !sel.empty
                                            && let Some(marks) = painter_marks.get_untracked()
                                        {
                                            painter_marks.set(None);
                                            super::blocks::apply_painter_marks(
                                                &paint_session,
                                                &marks,
                                            );
                                        }
                                    }
                                })
                                .on_change(move |_: &_| capture_body())
                                .on_composition_change(move |active: &bool| {
                                    backend.set_composing(tab_id, document_id, false, *active);
                                    if !*active {
                                        capture_body();
                                        backend.schedule_timer(tab_id, document_id, save_timer);
                                    }
                                }),
                        )
                        .child(blank_templates(session.clone(), blank))
                        .child(when(show_word_count, move || {
                            text(move || {
                                backend.editor_revision.get();
                                let count = backend
                                    .draft_snapshot(tab_id, document_id)
                                    .map(|(_, _, body, _, _)| crate::domain::count_words(&body))
                                    .unwrap_or_else(|| {
                                        backend.document(document_id).map_or(0, |d| d.word_count)
                                    });
                                format!("{count} 字")
                            })
                            .test_id("editing-word-count")
                            .text_size(px(11.0))
                            .tabular_nums()
                            .text_color(tokens::fg_muted)
                            .pt_2()
                        }))
                        .child(find_bar(find, true, {
                            let session = session.clone();
                            move || Some(session.clone())
                        })),
                ),
        )
        .into_element()
}

// ---------------------------------------------------------------------
// Node views (zero dependency on `shell::Store`)
// ---------------------------------------------------------------------

struct CanvasTaskCardView {
    backend: CanvasBackend,
    open_task: Signal<Option<(i64, u64)>>,
    nonce: Signal<u64>,
}

impl NodeView for CanvasTaskCardView {
    fn create(&self, _cx: &NodeViewCx, node: &Node) -> AnyElement {
        let backend = self.backend;
        let open_task = self.open_task;
        let nonce = self.nonce;
        let task_id = node
            .attrs()
            .get("taskId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let any_task = move || {
            backend.revision.get();
            backend.task(task_id)
        };
        let live = computed(move || any_task().filter(|agg| agg.task.trashed_at.is_none()));
        let is_live = computed(move || live.with(Option::is_some));
        let placeholder_title = move || any_task().map(|agg| agg.task.title).unwrap_or_default();
        let label = move || {
            live.with(|opt| {
                opt.as_ref()
                    .map(|agg| agg.task.title.clone())
                    .unwrap_or_default()
            })
        };
        let done = move || {
            live.with(|opt| {
                opt.as_ref()
                    .is_some_and(|agg| agg.task.status == TaskStatus::Done)
            })
        };

        view()
            .flex_row()
            .items_center()
            .gap_2()
            .my_1()
            .px_3()
            .py_2()
            .rounded(tokens::radius_card)
            .border_1()
            .border_color(move || {
                if is_live.get() {
                    tokens::border_subtle()
                } else {
                    tokens::border_default()
                }
            })
            .bg(move || {
                if is_live.get() {
                    tokens::panel_subtle()
                } else {
                    tokens::control_bg().opacity(0.4)
                }
            })
            .child(when(
                move || is_live.get(),
                move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(task_circle(
                            done,
                            move || Some(SharedString::from(format!("完成 {}", label()))),
                            move || backend.toggle_circle(task_id),
                        ))
                        .child(
                            crate::ui::controls::bare_button()
                                .on_press(move || {
                                    let next = nonce.get_untracked().wrapping_add(1);
                                    nonce.set(next);
                                    open_task.set(Some((task_id, next)));
                                })
                                .accessibility_label(move || {
                                    Some(SharedString::from(format!("打开任务 {}", label())))
                                })
                                .items_center()
                                .child(text(label).text_size(px(14.0)).text_color(move || {
                                    if done() {
                                        tokens::fg_muted()
                                    } else {
                                        tokens::fg_primary()
                                    }
                                })),
                        )
                        .child(
                            text("关联任务")
                                .text_size(px(11.0))
                                .text_color(tokens::fg_muted),
                        )
                        .child(when(
                            move || {
                                live.with(|opt| {
                                    opt.as_ref()
                                        .is_some_and(|agg| agg.task.status == TaskStatus::Doing)
                                })
                            },
                            || chip("进行中"),
                        ))
                },
            ))
            .child(when(
                move || !is_live.get(),
                move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text("任务已移除")
                                .text_size(px(12.0))
                                .text_color(tokens::fg_muted),
                        )
                        .child(
                            text(placeholder_title)
                                .text_size(px(13.0))
                                .text_color(tokens::fg_muted)
                                .number_of_lines(1),
                        )
                },
            ))
            .into_element()
    }
}

struct CanvasMentionView {
    backend: CanvasBackend,
    open_doc: Signal<Option<(i64, u64)>>,
    nonce: Signal<u64>,
}

impl NodeView for CanvasMentionView {
    fn create(&self, _cx: &NodeViewCx, node: &Node) -> AnyElement {
        let backend = self.backend;
        let open_doc = self.open_doc;
        let nonce = self.nonce;
        let (kind, id_part) = node
            .attrs()
            .get("id")
            .and_then(|value| value.as_str())
            .and_then(|id| id.split_once(':'))
            .map(|(k, p)| (k.to_owned(), p.to_owned()))
            .unwrap_or_default();
        let target_id = id_part.parse::<i64>().unwrap_or(0);
        let label = SharedString::from(
            node.attrs()
                .get("label")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_owned(),
        );

        let is_live = computed(move || {
            backend.revision.get();
            backend.is_mention_live(&kind, target_id)
        });
        let text_label = label.clone();
        let chip_label = move || {
            if is_live.get() {
                text_label.to_string()
            } else {
                format!("{text_label}（已失效）")
            }
        };
        let a11y_label = move || {
            if is_live.get() {
                Some(label.clone())
            } else {
                Some(SharedString::from(format!("{label}（已失效）")))
            }
        };
        let is_doc = node
            .attrs()
            .get("id")
            .and_then(|v| v.as_str())
            .is_some_and(|s| s.starts_with("document:"));

        let chip_label_text = text(chip_label).text_size(px(13.0)).text_color(move || {
            if is_live.get() {
                tokens::info()
            } else {
                tokens::fg_muted()
            }
        });

        if is_doc {
            crate::ui::controls::bare_button()
                .items_center()
                .gap_1()
                .px_1p5()
                .rounded(tokens::radius_row)
                .border_1()
                .style_when(move || !is_live.get(), |s| s.border_dashed())
                .border_color(move || {
                    if is_live.get() {
                        tokens::info()
                    } else {
                        tokens::fg_muted()
                    }
                })
                .bg(move || {
                    if is_live.get() {
                        tokens::info_soft()
                    } else {
                        tokens::transparent()
                    }
                })
                .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                .accessibility_label(a11y_label)
                .disabled(move || !is_live.get())
                .on_press(move || {
                    if is_live.get_untracked() {
                        let next = nonce.get_untracked().wrapping_add(1);
                        nonce.set(next);
                        open_doc.set(Some((target_id, next)));
                    }
                })
                .child(chip_label_text)
                .into_element()
        } else {
            view()
                .items_center()
                .gap_1()
                .px_1p5()
                .rounded(tokens::radius_row)
                .border_1()
                .style_when(move || !is_live.get(), |s| s.border_dashed())
                .border_color(move || {
                    if is_live.get() {
                        tokens::info()
                    } else {
                        tokens::fg_muted()
                    }
                })
                .bg(move || {
                    if is_live.get() {
                        tokens::info_soft()
                    } else {
                        tokens::transparent()
                    }
                })
                .child(chip_label_text)
                .into_element()
        }
    }
}

struct CanvasReadingTaskItem {
    backend: CanvasBackend,
    document_id: i64,
    shown_body: LinkedSignal<String>,
    built_body: Stored<String>,
}

impl NodeView for CanvasReadingTaskItem {
    fn create(&self, cx: &NodeViewCx, _node: &Node) -> AnyElement {
        let backend = self.backend;
        let document_id = self.document_id;
        let shown_body = self.shown_body;
        let built_body = self.built_body;
        let session = cx.session.clone();
        let pos = cx.get_pos();
        let node = cx.node();
        let checked = move || {
            node.with(|node| node.attrs().get("checked").and_then(Value::as_bool) == Some(true))
        };
        let locked = move || {
            backend.editor_revision.get();
            backend.locked_by_tab(document_id).is_some()
        };
        view()
            .flex_row()
            .items_start()
            .gap_2()
            .child(
                inline_checkbox(checked, locked, "清单项", move |next| {
                    if backend.locked_by_tab(document_id).is_some() {
                        return;
                    }
                    let Some(pos) = pos() else { return };
                    let mut change = session.state().tr();
                    if change
                        .set_node_attribute(pos, "checked", Value::Bool(next))
                        .is_err()
                    {
                        return;
                    }
                    if session.dispatch(change).is_err() {
                        return;
                    }
                    let body = doc_markdown(&session);
                    built_body.replace(body.clone());
                    shown_body.set(body.clone());
                    backend.toggle_reading_checklist(document_id, &body);
                })
                .mt_1(),
            )
            .child(cx.take_content().expect("a task item's content"))
            .into_element()
    }

    fn editable_content_slot(&self) -> bool {
        true
    }
}

// ---------------------------------------------------------------------
// Formatting toolbar, templates, checklist promotion, pickers & mentions
// ---------------------------------------------------------------------

fn blank_templates(session: EditorSession, blank: Memo<bool>) -> impl IntoElement {
    when(blank, move || {
        view()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(tokens::border_subtle)
            .child(
                text("从模板开始")
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens::fg_primary),
            )
            .child(
                text("选择一个模板，直接插入常用章节。")
                    .text_size(px(12.0))
                    .text_color(tokens::fg_muted),
            )
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .children(TEMPLATES.map(|template| {
                        let session = session.clone();
                        editor_ui::template_card(template.title, template.sections, move || {
                            if !doc_markdown(&session).trim().is_empty() {
                                return;
                            }
                            let state = session.state();
                            let Ok(content) = MARKDOWN.parse(state.schema(), &template.markdown())
                            else {
                                return;
                            };
                            let mut tr = state.tr();
                            if tr
                                .replace_with(
                                    0,
                                    state.doc().content().size(),
                                    content.content().clone(),
                                )
                                .is_ok()
                                && session.dispatch(tr).is_ok()
                            {
                                session.focus();
                            }
                        })
                    })),
            )
    })
}

#[derive(Clone)]
struct FormatAction {
    label: &'static str,
    icon: Icon,
    command: BoxCommand,
    active: Option<&'static str>,
}

impl FormatAction {
    fn new(label: &'static str, icon: Icon, command: BoxCommand) -> Self {
        Self {
            label,
            icon,
            command,
            active: None,
        }
    }

    fn toggle(mut self, name: &'static str) -> Self {
        self.active = Some(name);
        self
    }

    fn button(
        &self,
        session: &EditorSession,
        changed: Memo<u64>,
        composing: Memo<bool>,
    ) -> AnyElement {
        let check = session.clone();
        let active = self.active;
        let can = self.command.clone();
        let enable = session.clone();
        let apply = session.clone();
        let cmd = self.command.clone();
        editor_ui::format_button(
            self.label,
            self.icon,
            move || {
                changed.get();
                active.is_some_and(|name| check.is_active(Some(name), None))
            },
            move || {
                changed.get();
                composing.get() || !enable.can(&can)
            },
            move || {
                apply.run(&cmd);
                apply.focus();
            },
        )
        .into_element()
    }

    fn item(
        &self,
        session: &EditorSession,
        changed: Memo<u64>,
        composing: Memo<bool>,
    ) -> AnyElement {
        let enable = session.clone();
        let can = self.command.clone();
        let apply = session.clone();
        let cmd = self.command.clone();
        let owner = Owner::current();
        editor_ui::format_item(
            self.label,
            self.icon,
            move || {
                changed.get();
                composing.get() || !enable.can(&can)
            },
            move || {
                apply.run(&cmd);
                let apply = apply.clone();
                owner.run(|| set_timeout(Duration::ZERO, move || apply.focus()));
            },
        )
    }
}

const HEADINGS: [(u64, &str); 6] = [
    (1, "一级标题"),
    (2, "二级标题"),
    (3, "三级标题"),
    (4, "四级标题"),
    (5, "五级标题"),
    (6, "六级标题"),
];

fn heading_level(level: u64) -> nsh_base::rich_editor::model::Attrs {
    [("level".to_owned(), json!(level))].into_iter().collect()
}

#[allow(clippy::too_many_arguments)]
fn toolbar(
    session: EditorSession,
    editor_events: Signal<u64>,
    composing: Memo<bool>,
    promote_open: Signal<bool>,
    card_picker_open: Signal<bool>,
    active_popup: Signal<Option<&'static str>>,
    link_open: Signal<bool>,
    painter_marks: Signal<Option<Vec<nsh_base::rich_editor::model::Mark>>>,
    open_card_picker: impl Fn() + Copy + 'static,
    open_asset_picker: impl Fn(bool) + Copy + 'static,
) -> impl IntoElement {
    let state = session.state();
    let schema = state.schema();
    let node = |name: &str| schema.node_type(name).expect("registered editor node");
    let attrs = nsh_base::rich_editor::model::Attrs::new;
    let changed = computed(move || editor_events.get());
    let paragraph = FormatAction::new(
        "正文",
        Icon::Note,
        tiptap::set_node(node("paragraph"), attrs()),
    );
    let headings = HEADINGS.map(|(level, label)| {
        FormatAction::new(
            label,
            Icon::Heading,
            tiptap::set_node(node("heading"), heading_level(level)),
        )
    });
    let [
        bold,
        italic,
        underline,
        strike,
        code,
        superscript,
        subscript,
    ] = [
        ("加粗", Icon::Bold, "bold"),
        ("斜体", Icon::Italic, "italic"),
        ("下划线", Icon::Underline, "underline"),
        ("删除线", Icon::Strike, "strike"),
        ("行内代码", Icon::Code, "code"),
        ("上标", Icon::Superscript, "superscript"),
        ("下标", Icon::Subscript, "subscript"),
    ]
    .map(|(label, icon, name)| {
        FormatAction::new(
            label,
            icon,
            toggle_mark(
                schema.mark_type(name).expect("registered editor mark"),
                None,
                true,
            ),
        )
        .toggle(name)
    });
    let [bullets, ordered, checklist] = [
        ("无序列表", Icon::Bullets, "bulletList", "listItem"),
        ("有序列表", Icon::Ordered, "orderedList", "listItem"),
        ("清单", Icon::Tasks, "taskList", "taskItem"),
    ]
    .map(|(label, icon, list, item)| {
        FormatAction::new(
            label,
            icon,
            tiptap::toggle_list(node(list), node(item), false, attrs()),
        )
        .toggle(list)
    });
    let quote = FormatAction::new(
        "引用",
        Icon::Quote,
        tiptap::toggle_wrap(node("blockquote"), attrs()),
    )
    .toggle("blockquote");
    let callout = FormatAction::new(
        "高亮块",
        Icon::Callout,
        super::blocks::insert_callout_command(),
    );
    let code_block = FormatAction::new(
        "代码块",
        Icon::CodeBlock,
        tiptap::toggle_node(
            node("codeBlock"),
            node("paragraph"),
            [("language".to_owned(), Value::Null)].into_iter().collect(),
        ),
    )
    .toggle("codeBlock");
    let table = FormatAction::new("表格", Icon::Table, insert_table(3, 2, true));
    let sink_list = nsh_base::rich_editor::commands::sink_list_item(node("listItem"));
    let sink_task = nsh_base::rich_editor::commands::sink_list_item(node("taskItem"));
    let indent = FormatAction::new(
        "增加缩进",
        Icon::Indent,
        command(move |state, dispatch| {
            if sink_list(state, None) {
                sink_list(state, dispatch)
            } else {
                sink_task(state, dispatch)
            }
        }),
    );
    let lift_list = nsh_base::rich_editor::commands::lift_list_item(node("listItem"));
    let lift_task = nsh_base::rich_editor::commands::lift_list_item(node("taskItem"));
    let outdent = FormatAction::new(
        "减少缩进",
        Icon::Outdent,
        command(move |state, dispatch| {
            if lift_list(state, None) {
                lift_list(state, dispatch)
            } else {
                lift_task(state, dispatch)
            }
        }),
    );
    let clear = FormatAction::new(
        "清除格式",
        Icon::ClearFormat,
        chain(vec![tiptap::unset_all_marks(), tiptap::clear_nodes()]),
    );
    drop(state);

    let heading_session = session.clone();
    let current_heading = move || {
        changed.get();
        HEADINGS
            .into_iter()
            .find(|&(level, _)| {
                heading_session.is_active(Some("heading"), Some(heading_level(level)))
            })
            .map_or("正文", |(_, label)| label)
    };
    let promote_session = session.clone();
    let in_checklist = move || {
        changed.get();
        !composing.get() && selection_task_item(&promote_session).is_some()
    };
    let compact = signal(true);
    let menu_item = |action: &FormatAction| action.item(&session, changed, composing);
    let direct = |action: &FormatAction| action.button(&session, changed, composing);
    let painter_session = session.clone();
    let painter_button = editor_ui::format_button(
        "格式刷",
        Icon::Paintbrush,
        move || painter_marks.with(Option::is_some),
        move || composing.get(),
        move || {
            if painter_marks.with(Option::is_some) {
                painter_marks.set(None);
                return;
            }
            let state = painter_session.state();
            let sel = state.selection();
            let mut captured = None;
            if !sel.empty() {
                state
                    .doc()
                    .nodes_between(sel.from(), sel.to(), &mut |node: &Node, _, _, _| {
                        if captured.is_none() && node.is_text() {
                            captured = Some(node.marks().to_vec());
                        }
                        captured.is_none()
                    });
            }
            let marks = captured.unwrap_or_else(|| sel.resolved_from().marks());
            painter_marks.set(Some(marks));
        },
    );
    let marks = [underline, strike, code, superscript, subscript];
    let blocks = [
        bullets, ordered, checklist, indent, outdent, quote, callout, code_block, table, clear,
    ];
    let extra_session = session.clone();

    view()
        .test_id("document-format-toolbar")
        .on_layout(move |frame: &Bounds<Points>| compact.set(frame.size.width.0 < 920.0))
        .bind_motion(&crate::ui::motion::toolbar_enter())
        .h(px(44.0))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_0p5()
        .px_4()
        .bg(tokens::panel_bg)
        .border_b_1()
        .border_color(tokens::border_subtle)
        .child(super::insert::toolbar_panel(
            session.clone(),
            active_popup,
            composing,
            open_card_picker,
            open_asset_picker,
        ))
        .child(editor_ui::divider())
        .child(direct(&FormatAction::new(
            "撤销",
            Icon::Undo,
            command(undo),
        )))
        .child(direct(&FormatAction::new(
            "重做",
            Icon::Redo,
            command(redo),
        )))
        .child(painter_button)
        .child(editor_ui::divider())
        .child(editor_ui::format_menu_controlled(
            "heading",
            active_popup,
            editor_ui::tool_face(false)
                .w(px(84.0))
                .px_2()
                .justify_between()
                .label("段落样式")
                .child(text(current_heading).text_size(px(13.0)).number_of_lines(1))
                .child(icon(|| Icon::Down, px(13.0))),
            std::iter::once(menu_item(&paragraph)).chain(headings.iter().map(menu_item)),
        ))
        .child(editor_ui::divider())
        .child(direct(&bold))
        .child(direct(&italic))
        .child(super::blocks::color_popover(
            session.clone(),
            active_popup,
            composing,
        ))
        .child(super::blocks::align_menu(
            session.clone(),
            active_popup,
            composing,
        ))
        .child(super::blocks::link_popover(
            session.clone(),
            link_open,
            composing,
        ))
        .child(super::blocks::block_actions_menu(
            session.clone(),
            active_popup,
            composing,
        ))
        .child(dynamic(move || {
            if compact.get() {
                editor_ui::format_menu_controlled(
                    "more_format",
                    active_popup,
                    editor_ui::tool_face(false)
                        .label("更多格式")
                        .child(icon(|| Icon::More, px(16.0)))
                        .child(hint("更多格式")),
                    marks
                        .iter()
                        .chain(&blocks)
                        .map(|action| action.item(&extra_session, changed, composing)),
                )
                .into_element()
            } else {
                view()
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .gap_0p5()
                    .children(
                        marks
                            .iter()
                            .map(|action| action.button(&extra_session, changed, composing)),
                    )
                    .child(editor_ui::divider())
                    .children(
                        blocks
                            .iter()
                            .map(|action| action.button(&extra_session, changed, composing)),
                    )
                    .into_element()
            }
        }))
        .child(when(in_checklist, move || {
            app_button(ButtonKind::Soft, "转为任务", move || {
                promote_open.update(|open| *open = !*open);
                card_picker_open.set(false);
            })
            .flex_none()
        }))
}

fn selection_task_item(session: &EditorSession) -> Option<()> {
    let state = session.state();
    let resolved = state.doc().resolve(state.selection().from()).ok()?;
    (1..=resolved.depth)
        .any(|depth| resolved.node(depth).ty().name() == "taskItem")
        .then_some(())
}

#[allow(clippy::too_many_arguments)]
fn promote_panel(
    backend: CanvasBackend,
    session: EditorSession,
    tab_id: u32,
    document_id: i64,
    editor_events: Signal<u64>,
    composing: Memo<bool>,
    promote_open: Signal<bool>,
    save_timer: Stored<Option<Spawned<()>>>,
) -> impl IntoElement {
    let available_session = session.clone();
    let available = move || {
        editor_events.get();
        !composing.get() && selection_task_item(&available_session).is_some()
    };
    when(
        move || promote_open.get() && available(),
        move || {
            let inbox_session = session.clone();
            let projects_session = session.clone();
            view()
                .mx_4()
                .my_1()
                .flex_row()
                .items_center()
                .gap_1()
                .flex_wrap()
                .rounded(tokens::radius_card)
                .bg(tokens::panel_subtle)
                .border_1()
                .border_color(tokens::border_subtle)
                .p_2()
                .child(
                    text("新任务存入")
                        .text_size(px(12.0))
                        .text_color(tokens::fg_muted),
                )
                .child(app_button(ButtonKind::Positive, "收件箱", move || {
                    promote_open.set(false);
                    promote_selected_item(
                        backend,
                        &inbox_session,
                        tab_id,
                        document_id,
                        None,
                        save_timer,
                    );
                }))
                .child(dynamic(move || {
                    backend.revision.get();
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .flex_wrap()
                        .children(backend.projects().into_iter().map(|project| {
                            let pick_session = projects_session.clone();
                            let label = format!("项目 · {}", project.name);
                            app_button(ButtonKind::Soft, label, move || {
                                promote_open.set(false);
                                promote_selected_item(
                                    backend,
                                    &pick_session,
                                    tab_id,
                                    document_id,
                                    Some(project.id),
                                    save_timer,
                                );
                            })
                            .into_element()
                        }))
                }))
        },
    )
}

fn promote_selected_item(
    backend: CanvasBackend,
    session: &EditorSession,
    tab_id: u32,
    document_id: i64,
    project_id: Option<i64>,
    save_timer: Stored<Option<Spawned<()>>>,
) {
    let state = session.state();
    let Ok(resolved) = state.doc().resolve(state.selection().from()) else {
        return;
    };
    let mut item_depth = None;
    for depth in (1..=resolved.depth).rev() {
        if resolved.node(depth).ty().name() == "taskItem" {
            item_depth = Some(depth);
            break;
        }
    }
    let Some(depth) = item_depth else { return };
    let title = resolved.node(depth).text_content().trim().to_owned();
    if title.is_empty() {
        return;
    }
    let (start, end) = (resolved.start(depth), resolved.end(depth));
    let insert_at = if depth >= 1
        && resolved.node(depth - 1).ty().name() == "taskList"
        && resolved.node(depth - 1).child_count() == 1
    {
        resolved.start(depth - 1)
    } else {
        start
    };
    let schema = state.schema().clone();
    if !backend.flush_one(tab_id, document_id) {
        return;
    }
    let Ok(card) = schema.node_from_json(&json!({"type": CARD_NODE, "attrs": {"taskId": 0}}))
    else {
        return;
    };
    let mut tr = state.tr();
    close_history(&mut tr);
    let swapped = if insert_at == start {
        tr.replace_with(start, end, Fragment::from(card))
    } else {
        tr.replace_with(insert_at, resolved.end(depth - 1), Fragment::from(card))
    };
    if swapped.is_err() || session.dispatch(tr).is_err() {
        return;
    }
    let editor_body = doc_markdown(session);
    match backend.promote_checklist_item(tab_id, document_id, &editor_body, &title, project_id) {
        Some(promotion) => {
            let state = session.state();
            let mut fix = state.tr();
            fix.set_add_to_history(false);
            if let Some(pos) = card_node_position(&state, insert_at) {
                let _ = fix.set_node_attribute(pos, "taskId", json!(promotion.task_id));
            }
            let _ = session.dispatch(fix);
            backend.schedule_timer(tab_id, document_id, save_timer);
            session.focus();
        }
        None => {
            let _ = session.run(&command(undo));
        }
    }
}

fn card_node_position(state: &EditorState, at: usize) -> Option<usize> {
    let doc = state.doc();
    let mut pos = 0_usize;
    for child in doc.content().iter() {
        let size = child.node_size();
        if child.ty().name() == CARD_NODE && at < pos + size {
            return Some(pos);
        }
        pos += size;
    }
    None
}

fn task_card_picker(
    backend: CanvasBackend,
    session: EditorSession,
    open: Signal<bool>,
    from_slash: Signal<bool>,
    filter: Signal<String>,
) -> impl IntoElement {
    let matches = move || {
        backend.revision.get();
        let needle = filter.get().trim().to_lowercase();
        let mut found = backend
            .live_tasks()
            .into_iter()
            .filter(|agg| needle.is_empty() || agg.task.title.to_lowercase().contains(&needle))
            .take(8)
            .collect::<Vec<_>>();
        found.sort_by_key(|agg| agg.task.title.clone());
        found
    };
    when(
        move || open.get(),
        move || {
            let return_focus = session.clone();
            on_key_with(
                "escape",
                KeyOptions {
                    when: When::Always,
                    ..Default::default()
                },
                move |_| {
                    if from_slash.get_untracked() {
                        return_focus.run(&exit_suggestion(SLASH_KEY));
                    }
                    open.set(false);
                    return_focus.focus();
                },
            );
            view()
                .mx_4()
                .my_1()
                .flex_col()
                .gap_1()
                .rounded(tokens::radius_card)
                .bg(tokens::panel_subtle)
                .border_1()
                .border_color(tokens::border_subtle)
                .p_2()
                .child(
                    bare_input()
                        .auto_focus(true)
                        .auto_correct(false)
                        .spell_check(false)
                        .value(move || filter.get())
                        .on_change(move |text: &str| filter.set(text.to_owned()))
                        .placeholder("搜索任务，点选插入关联任务卡片")
                        .placeholder_color(move || color(tokens::muted_fg()))
                        .min_h(px(30.0))
                        .py_0p5()
                        .px_2()
                        .text_size(px(13.0))
                        .caret_color(|| color(tokens::accent_ink()))
                        .rounded(tokens::radius_row)
                        .bg(tokens::control_bg)
                        .label("搜索任务"),
                )
                .child({
                    let cards = session.clone();
                    each(
                        matches,
                        |agg: &TaskAggregate| agg.task.id,
                        move |agg, _index| {
                            let pick_session = cards.clone();
                            let id = agg.with(|a| a.task.id);
                            let label = move || {
                                format!("插入卡片 · {}", agg.with(|a| a.task.title.clone()))
                            };
                            crate::ui::controls::app_button_reactive(
                                ButtonKind::Soft,
                                label,
                                move || {
                                    open.set(false);
                                    if from_slash.get_untracked() {
                                        insert_card_at_suggestion(&pick_session, SLASH_KEY, id);
                                    } else {
                                        insert_card_block(&pick_session, id);
                                    }
                                },
                            )
                            .into_element()
                        },
                    )
                })
        },
    )
}

fn insert_card_block(session: &EditorSession, task_id: i64) {
    let state = session.state();
    let schema = state.schema().clone();
    let Ok(card) = schema.node_from_json(&json!({"type": CARD_NODE, "attrs": {"taskId": task_id}}))
    else {
        return;
    };
    let doc = state.doc();
    let at = state.selection().from();
    let mut insert_at = doc.content().size();
    let mut pos = 0_usize;
    for child in doc.content().iter() {
        let next = pos + child.node_size();
        if at < next {
            insert_at = next;
            break;
        }
        pos = next;
    }
    let mut tr = state.tr();
    if tr.insert(insert_at, Fragment::from(card)).is_ok() {
        let _ = session.dispatch(tr);
        session.focus();
    }
}

fn insert_card_at_suggestion(session: &EditorSession, key: &str, task_id: i64) {
    let state = session.state();
    let Some(suggestion) = suggestion_state(&state, key).filter(|s| s.active) else {
        return;
    };
    let schema = state.schema().clone();
    let Ok(card) = schema.node_from_json(&json!({"type": CARD_NODE, "attrs": {"taskId": task_id}}))
    else {
        return;
    };
    let range = suggestion.range;
    let mut tr = state.tr();
    if tr
        .replace_with(range.from, range.to, Fragment::from(card.clone()))
        .is_err()
    {
        let _ = tr.replace_with(range.from, range.to, Fragment::empty());
        let mut insert_at = state.doc().content().size();
        let mut pos = 0_usize;
        for child in state.doc().content().iter() {
            let next = pos + child.node_size();
            if range.from < next {
                insert_at = next;
                break;
            }
            pos = next;
        }
        if insert_at >= range.to {
            insert_at -= range.to - range.from;
        }
        let _ = tr.insert(insert_at, Fragment::from(card));
    }
    if session.dispatch(tr).is_ok() {
        session.focus();
    }
}

#[derive(Debug, Clone, PartialEq)]
enum MentionItem {
    Date(String),
    Document(i64, String),
    Project(i64, String),
    Task(i64, String),
}

impl MentionItem {
    fn parts(&self) -> (&'static str, &'static str, String, String) {
        match self {
            Self::Date(text) => ("date", "日期", text.clone(), text.clone()),
            Self::Document(id, title) => ("document", "文档", id.to_string(), title.clone()),
            Self::Project(id, name) => ("project", "项目", id.to_string(), name.clone()),
            Self::Task(id, title) => ("task", "任务", id.to_string(), title.clone()),
        }
    }

    fn label(&self) -> String {
        let (_, prefix, _, text) = self.parts();
        format!("{prefix} · {text}")
    }

    fn id(&self) -> String {
        let (kind, _, id_part, _) = self.parts();
        format!("{kind}:{id_part}")
    }

    fn label_attr(&self) -> String {
        self.parts().3
    }
}

fn mention_items(backend: CanvasBackend, query: &str) -> Vec<MentionItem> {
    let needle = query.trim().to_lowercase();
    let mut items = Vec::new();
    if let Some(date) = LocalDate::parse(needle.as_str()) {
        items.push(MentionItem::Date(date.to_string()));
    }
    backend.revision.get();
    for (id, title) in backend.document_titles_matching(query, 4) {
        items.push(MentionItem::Document(id, title));
    }
    for project in backend.projects() {
        if items.len() >= 9 {
            break;
        }
        if needle.is_empty() || project.name.to_lowercase().contains(&needle) {
            items.push(MentionItem::Project(project.id, project.name));
        }
    }
    for agg in backend.live_tasks() {
        if items.len() >= 13 {
            break;
        }
        if needle.is_empty() || agg.task.title.to_lowercase().contains(&needle) {
            items.push(MentionItem::Task(agg.task.id, agg.task.title));
        }
    }
    items
}

#[allow(clippy::too_many_arguments)]
fn caret_bubble_menu(
    backend: CanvasBackend,
    session: EditorSession,
    editor_events: Signal<u64>,
    focused: Signal<bool>,
    composing: Memo<bool>,
    link_open: Signal<bool>,
    open_task_picker: impl Fn() + Copy + 'static,
    open_asset_picker: impl Fn(bool) + Copy + 'static,
) -> impl IntoElement {
    let mention_session = session.clone();
    let mention_suggestion = computed(move || {
        editor_events.get();
        nsh_base::rich_editor::extensions::suggestion::suggestion_state(
            &mention_session.state(),
            MENTION_KEY,
        )
        .filter(|s| s.active)
    });
    let mention_items_memo = computed(move || {
        if composing.get() {
            return Vec::new();
        }
        mention_suggestion.with(|s| {
            s.as_ref().map_or_else(Vec::new, |s| {
                mention_items(backend, s.query.as_deref().unwrap_or(""))
            })
        })
    });
    let mention_query = computed(move || {
        mention_suggestion.with(|s| {
            s.as_ref()
                .map(|x| x.query.as_deref().unwrap_or("").to_owned())
        })
    });
    let mention_selected = linked_signal(move || mention_query.with(|_| 0_usize));
    let show_mention = computed(move || {
        focused.get() && !composing.get() && !mention_items_memo.with(Vec::is_empty)
    });
    let last_key = stored(0_u64);
    let choose_mention = {
        let pick = session.clone();
        stored(move |chosen: MentionItem| {
            if let MentionItem::Task(task_id, _) = chosen {
                insert_card_at_suggestion(&pick, MENTION_KEY, task_id);
                return;
            }
            let state = pick.state();
            let Ok(node) = state.schema().node_from_json(&json!({
                "type": super::kanon::MENTION_NODE,
                "attrs": {
                    "id": chosen.id(),
                    "label": chosen.label_attr(),
                },
            })) else {
                return;
            };
            pick.run(&replace_suggestion(MENTION_KEY, Fragment::from(node)));
            pick.focus();
        })
    };
    let set_open = session.clone();
    effect(move || {
        let showing = show_mention.get();
        let Some(event) = mention_suggestion.get() else {
            return;
        };
        untracked(|| {
            if event.open != showing {
                set_open.run(
                    &nsh_base::rich_editor::extensions::suggestion::set_suggestion_open(
                        MENTION_KEY,
                        showing,
                    ),
                );
            }
            if event.key_count == last_key.replace(event.key_count) || !showing {
                return;
            }
            let len = mention_items_memo.with(Vec::len);
            if len == 0 {
                return;
            }
            match event.last_key.as_deref() {
                Some("ArrowUp") => {
                    let cur = mention_selected.get_untracked().min(len - 1);
                    mention_selected.set((cur + len - 1) % len);
                }
                Some("ArrowDown") => {
                    let cur = mention_selected.get_untracked().min(len - 1);
                    mention_selected.set((cur + 1) % len);
                }
                Some("Enter") => {
                    let idx = mention_selected.get_untracked().min(len - 1);
                    if let Some(chosen) = mention_items_memo.with(|rows| rows.get(idx).cloned()) {
                        choose_mention.with(|run| run(chosen));
                    }
                }
                _ => {}
            }
        });
    });

    let slash_active_session = session.clone();
    let sel_session = session.clone();
    let show_selection_bar = computed(move || {
        editor_events.get();
        if !focused.get() || composing.get() || show_mention.get() {
            return false;
        }
        let state = sel_session.state();
        let sel = state.selection();
        if sel.empty()
            || sel.json_id() == "node"
            || sel.resolved_from().parent().ty().name() == "codeBlock"
        {
            return false;
        }
        let slash_on =
            suggestion_state(&slash_active_session.state(), SLASH_KEY).is_some_and(|s| s.active);
        !slash_on
    });
    let bubble_session = session.clone();

    view()
        .child(when(show_selection_bar, move || {
            let toggle = |label: &'static str, glyph: Icon, mark_name: &'static str| {
                let s = bubble_session.clone();
                let check = bubble_session.clone();
                editor_ui::format_button(
                    label,
                    glyph,
                    move || {
                        editor_events.get();
                        check.is_active(Some(mark_name), None)
                    },
                    move || composing.get(),
                    move || {
                        if let Some(ty) = s.state().schema().mark_type(mark_name) {
                            s.run(&toggle_mark(ty, None, true));
                            s.focus();
                        }
                    },
                )
            };
            let clear_s = bubble_session.clone();
            crate::ui::controls::popup_surface(view())
                .test_id("document-selection-bubble")
                .flex_row()
                .items_center()
                .gap_0p5()
                .px_1p5()
                .py_1()
                .child(toggle("加粗", Icon::Bold, "bold"))
                .child(toggle("斜体", Icon::Italic, "italic"))
                .child(toggle("下划线", Icon::Underline, "underline"))
                .child(toggle("删除线", Icon::Strike, "strike"))
                .child(toggle("行内代码", Icon::Code, "code"))
                .child(toggle("高亮", Icon::Palette, "highlight"))
                .child(editor_ui::format_button(
                    "插入链接",
                    Icon::Links,
                    move || link_open.get(),
                    move || composing.get(),
                    move || link_open.set(true),
                ))
                .child(editor_ui::format_button(
                    "清除格式",
                    Icon::ClearFormat,
                    || false,
                    move || composing.get(),
                    move || {
                        clear_s.run(&chain(vec![tiptap::unset_all_marks()]));
                        clear_s.focus();
                    },
                ))
        }))
        .child(when(show_mention, move || {
            editor_ui::slash_popup(dynamic(move || {
                let rows = mention_items_memo.with(|rows| {
                    rows.iter()
                        .cloned()
                        .enumerate()
                        .map(|(index, item)| {
                            let label = item.label();
                            let glyph = match item {
                                MentionItem::Date(_) => Icon::Note,
                                MentionItem::Document(_, _) => Icon::Document,
                                MentionItem::Project(_, _) => Icon::Heading,
                                MentionItem::Task(_, _) => Icon::Tasks,
                            };
                            editor_ui::insert_row(
                                label,
                                glyph,
                                false,
                                move || mention_selected.get() == index,
                                move || choose_mention.with(|run| run(item.clone())),
                            )
                        })
                        .collect::<Vec<_>>()
                });
                editor_ui::insert_grid(rows)
            }))
        }))
        .child(super::insert::caret_menu_with_tasks(
            move || {
                backend.revision.get();
                backend
                    .live_tasks()
                    .into_iter()
                    .map(|agg| (agg.task.id, agg.task.title))
                    .collect()
            },
            session,
            editor_events,
            focused,
            composing,
            open_task_picker,
            open_asset_picker,
            |session, id| insert_card_at_suggestion(session, SLASH_KEY, id),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_headings_preserves_document_ordinals_and_skips_empty_headings() {
        let session = build_session("# 第一节\n\n正文\n\n##\n\n### 子节\n", NodeViews::new());
        let headings = extract_headings(session.state().doc());
        assert_eq!(headings.len(), 2);
        assert_eq!(headings[0].ordinal, 0);
        assert_eq!(headings[0].level, 1);
        assert_eq!(headings[0].text, "第一节");
        assert_eq!(headings[1].ordinal, 2);
        assert_eq!(headings[1].level, 3);
        assert_eq!(headings[1].text, "子节");
    }
}
