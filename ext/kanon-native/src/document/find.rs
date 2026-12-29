//! In-Document find and replace bar powered by NSH's ProseMirror search
//! extension (`nsh_base::rich_editor::extensions::search`).
//!
//! State lives on [`DocumentFind`] above the reading/editing mode switch
//! so queries, options, and active match position survive mode toggles.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use nsh_base::rich_editor::{
    extensions::search::{
        SearchQuery, find_next as cmd_find_next, find_prev as cmd_find_prev,
        get_match_highlights, replace_all as cmd_replace_all,
        replace_next as cmd_replace_next, set_search_state_command,
    },
    state::{EditorState, TextSelection},
    view::EditorSession,
};
use nsh_core::{element::KeyOptions, keymap::When, prelude::*};

use crate::ui::{
    chrome::Icon,
    controls::panel_icon_button,
    editor as editor_ui,
    theme as tokens,
};

#[derive(Clone, Copy)]
pub(super) struct DocumentFind {
    pub open: Signal<bool>,
    pub replace_open: Signal<bool>,
    pub query: Signal<String>,
    pub replace: Signal<String>,
    pub case_sensitive: Signal<bool>,
    pub whole_word: Signal<bool>,
    pub active_ordinal: Signal<Option<usize>>,
    pub revision: Signal<u64>,
    pub focus_find_nonce: Signal<u64>,
    pub focus_replace_nonce: Signal<u64>,
}

impl DocumentFind {
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            replace_open: signal(false),
            query: signal(String::new()),
            replace: signal(String::new()),
            case_sensitive: signal(false),
            whole_word: signal(false),
            active_ordinal: signal(None),
            revision: signal(0),
            focus_find_nonce: signal(0),
            focus_replace_nonce: signal(0),
        }
    }

    pub(super) fn search_query(self) -> SearchQuery {
        if !self.open.get_untracked() {
            return SearchQuery::default();
        }
        SearchQuery::new(self.query.get_untracked())
            .case_sensitive(self.case_sensitive.get_untracked())
            .whole_word(self.whole_word.get_untracked())
            .literal(true)
            .replace(self.replace.get_untracked())
    }

    pub(super) fn open_find(self, session: Option<&EditorSession>) {
        let was_open = self.open.get_untracked();
        self.open.set(true);
        self.focus_find_nonce.update(|n| *n += 1);
        if !was_open && let Some(session) = session {
            self.apply_to_session(session, true);
        }
    }

    pub(super) fn open_replace(self, session: Option<&EditorSession>) {
        let was_open = self.open.get_untracked();
        self.open.set(true);
        self.replace_open.set(true);
        if self.query.with_untracked(String::is_empty) {
            self.focus_find_nonce.update(|n| *n += 1);
        } else {
            self.focus_replace_nonce.update(|n| *n += 1);
        }
        if !was_open && let Some(session) = session {
            self.apply_to_session(session, true);
        }
    }

    pub(super) fn close(self, session: Option<&EditorSession>) {
        self.open.set(false);
        self.active_ordinal.set(None);
        if let Some(session) = session {
            session.run(&set_search_state_command(SearchQuery::default(), None));
            session.focus();
        }
    }

    pub(super) fn attach_session(self, session: &EditorSession) {
        if self.open.get_untracked() {
            let session = session.clone();
            let owner = Owner::current();
            owner.run(|| {
                set_timeout(Duration::ZERO, move || {
                    self.restore_on_session(&session);
                });
            });
        }
        let watched = session.clone();
        let listener = session.subscribe(Arc::new(move |_| {
            let state = watched.state();
            self.sync_ordinal_from_state(&state);
            self.revision.update(|r| *r += 1);
        }));
        let subscribed = session.clone();
        cleanup(move || subscribed.unsubscribe(listener));
    }

    fn sync_ordinal_from_state(self, state: &EditorState) {
        let matches = get_match_highlights(state);
        let sel = state.selection();
        let ordinal = matches
            .iter()
            .position(|m| m.from == sel.from() && m.to == sel.to());
        self.active_ordinal.set(ordinal);
    }

    fn select_and_scroll_match(session: &EditorSession, state: &EditorState, from: usize, to: usize) {
        let mut tr = state.tr();
        tr.set_selection(TextSelection::create(tr.doc(), from, Some(to)));
        tr.scroll_into_view();
        let _ = session.dispatch(tr);
    }

    fn apply_to_session(self, session: &EditorSession, select_from_cursor: bool) {
        let query = self.search_query();
        session.run(&set_search_state_command(query.clone(), None));
        if select_from_cursor && query.valid() {
            let state = session.state();
            let matches = get_match_highlights(&state);
            if let Some(found) = matches
                .iter()
                .find(|m| m.from >= state.selection().from())
                .or_else(|| matches.first())
            {
                Self::select_and_scroll_match(session, &state, found.from, found.to);
            }
        }
        self.sync_ordinal_from_state(&session.state());
        self.revision.update(|r| *r += 1);
    }

    fn restore_on_session(self, session: &EditorSession) {
        let saved_ordinal = self.active_ordinal.get_untracked();
        let query = self.search_query();
        session.run(&set_search_state_command(query.clone(), None));
        if query.valid() {
            let state = session.state();
            let matches = get_match_highlights(&state);
            let target = saved_ordinal
                .and_then(|idx| matches.get(idx))
                .or_else(|| matches.first());
            if let Some(found) = target {
                Self::select_and_scroll_match(session, &state, found.from, found.to);
            }
            self.sync_ordinal_from_state(&session.state());
        }
        self.revision.update(|r| *r += 1);
    }

    fn match_summary(self, session: Option<&EditorSession>) -> (usize, usize) {
        self.revision.get();
        let query_empty = self.query.with(String::is_empty);
        if query_empty {
            return (0, 0);
        }
        let Some(session) = session else {
            return (0, 0);
        };
        let state = session.state();
        let matches = get_match_highlights(&state);
        let total = matches.len();
        let sel = state.selection();
        let active = matches
            .iter()
            .position(|m| m.from == sel.from() && m.to == sel.to())
            .map_or(0, |idx| idx + 1);
        (active, total)
    }
}

/// Compact floating find/replace bar anchored in the upper-right of the
/// Document paper without disturbing paper layout.
pub(super) fn find_bar(
    find: DocumentFind,
    editable: bool,
    session_provider: impl Fn() -> Option<EditorSession> + 'static,
) -> impl IntoElement {
    let session_provider = Rc::new(session_provider);
    when(
        move || find.open.get(),
        move || {
            let find_ref = element_ref();
            let replace_ref = element_ref();
            let owner = Owner::current();

            effect(move || {
                find.focus_find_nonce.get();
                owner.run(|| set_timeout(Duration::ZERO, move || find_ref.focus()));
            });
            effect(move || {
                let nonce = find.focus_replace_nonce.get();
                if nonce > 0 && editable && find.replace_open.get_untracked() {
                    owner.run(|| set_timeout(Duration::ZERO, move || replace_ref.focus()));
                }
            });

            let get_session = {
                let provider = session_provider.clone();
                move || provider()
            };
            let close = {
                let get_session = get_session.clone();
                move || {
                    let session = get_session();
                    find.close(session.as_ref());
                }
            };
            {
                let close = close.clone();
                on_key_with(
                    "escape",
                    KeyOptions {
                        when: When::Always,
                        ..Default::default()
                    },
                    move |_| close(),
                );
            }

            let find_next = {
                let get_session = get_session.clone();
                move || {
                    if let Some(session) = get_session() {
                        session.run(&cmd_find_next());
                    }
                }
            };
            let find_prev = {
                let get_session = get_session.clone();
                move || {
                    if let Some(session) = get_session() {
                        session.run(&cmd_find_prev());
                    }
                }
            };
            let replace_one = {
                let get_session = get_session.clone();
                move || {
                    if editable && let Some(session) = get_session() {
                        session.run(&cmd_replace_next());
                    }
                }
            };
            let replace_all = {
                let get_session = get_session.clone();
                move || {
                    if editable && let Some(session) = get_session() {
                        session.run(&cmd_replace_all());
                    }
                }
            };
            let total = {
                let get_session = get_session.clone();
                move || find.match_summary(get_session().as_ref()).1
            };

            view()
                .absolute()
                .top_2()
                .right_4()
                .z_index(2)
                .child(
                    editor_ui::find_surface()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(when(
                                    move || editable,
                                    move || {
                                        panel_icon_button(
                                            move || {
                                                if find.replace_open.get() {
                                                    Icon::Down
                                                } else {
                                                    Icon::Right
                                                }
                                            },
                                            "展开或收起替换",
                                            move || find.replace_open.update(|v| *v = !*v),
                                        )
                                        .accessibility_label(move || {
                                            Some(
                                                if find.replace_open.get() {
                                                    "收起替换"
                                                } else {
                                                    "展开替换"
                                                }
                                                .into(),
                                            )
                                        })
                                        .test_id("document-find-toggle-replace")
                                    },
                                ))
                                .child({
                                    let get_session = get_session.clone();
                                    let find_next = find_next.clone();
                                    editor_ui::find_input(
                                        "查找…",
                                        "查找文档内容",
                                        &find_ref,
                                        move || find.query.get(),
                                        move |text| {
                                            find.query.set(text.to_owned());
                                            if let Some(session) = get_session() {
                                                find.apply_to_session(&session, true);
                                            }
                                        },
                                        move |_| find_next(),
                                    )
                                    .auto_focus(true)
                                    .test_id("document-find-input")
                                })
                                .child({
                                    let get_session = get_session.clone();
                                    text(move || {
                                        if find.query.with(String::is_empty) {
                                            return String::new();
                                        }
                                        let (active, total) =
                                            find.match_summary(get_session().as_ref());
                                        format!("{active} / {total}")
                                    })
                                    .test_id("document-find-count")
                                    .role(AccessibilityRole::Status)
                                    .text_size(px(11.5))
                                    .tabular_nums()
                                    .text_color(tokens::fg_muted)
                                    .flex_none()
                                    .px_1()
                                })
                                .child({
                                    let get_session = get_session.clone();
                                    editor_ui::find_toggle_button(
                                        "Aa",
                                        "区分大小写",
                                        move || find.case_sensitive.get(),
                                        move || {
                                            find.case_sensitive.update(|v| *v = !*v);
                                            if let Some(session) = get_session() {
                                                find.apply_to_session(&session, true);
                                            }
                                        },
                                    )
                                    .test_id("document-find-case")
                                })
                                .child({
                                    let get_session = get_session.clone();
                                    editor_ui::find_toggle_button(
                                        "W",
                                        "全字匹配",
                                        move || find.whole_word.get(),
                                        move || {
                                            find.whole_word.update(|v| *v = !*v);
                                            if let Some(session) = get_session() {
                                                find.apply_to_session(&session, true);
                                            }
                                        },
                                    )
                                    .test_id("document-find-whole")
                                })
                                .child({
                                    let total = total.clone();
                                    panel_icon_button(Icon::Up, "上一个匹配", find_prev)
                                        .test_id("document-find-prev")
                                        .disabled(move || total() == 0)
                                })
                                .child({
                                    let total = total.clone();
                                    panel_icon_button(Icon::Down, "下一个匹配", find_next)
                                        .test_id("document-find-next")
                                        .disabled(move || total() == 0)
                                })
                                .child(
                                    panel_icon_button(Icon::Close, "关闭查找", close)
                                        .test_id("document-find-close"),
                                ),
                        )
                        .child(when(
                            move || editable && find.replace_open.get(),
                            {
                                let get_session = get_session.clone();
                                let replace_one = replace_one.clone();
                                let replace_all = replace_all.clone();
                                let total = total.clone();
                                move || {
                                    let get_session = get_session.clone();
                                    let replace_one_input = replace_one.clone();
                                    let replace_one_btn = replace_one.clone();
                                    let replace_all = replace_all.clone();
                                    let total_one = total.clone();
                                    let total_all = total.clone();
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(view().w(px(26.0)).flex_none())
                                        .child(
                                            editor_ui::find_input(
                                                "替换为…",
                                                "替换为",
                                                &replace_ref,
                                                move || find.replace.get(),
                                                move |text| {
                                                    find.replace.set(text.to_owned());
                                                    if let Some(session) = get_session() {
                                                        find.apply_to_session(&session, false);
                                                    }
                                                },
                                                move |_| replace_one_input(),
                                            )
                                            .test_id("document-replace-input"),
                                        )
                                        .child(
                                            editor_ui::find_action_button(
                                                "替换",
                                                move || total_one() == 0,
                                                replace_one_btn,
                                            )
                                            .test_id("document-replace-one"),
                                        )
                                        .child(
                                            editor_ui::find_action_button(
                                                "全部替换",
                                                move || total_all() == 0,
                                                replace_all,
                                            )
                                            .test_id("document-replace-all"),
                                        )
                                }
                            },
                        )),
                )
        },
    )
}
