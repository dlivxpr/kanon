//! Editing mode (docs/ui-design.md §4.4, `editing = true`): the sticky
//! format toolbar, Markdown shortcuts, the `/` block-insertion menu, and
//! continuous auto-save. The workbench keeps the draft across mounts.

use std::sync::Arc;
use std::time::Duration;

use nsh_base::rich_editor::{
    commands::{BoxCommand, chain, command, tiptap, toggle_mark},
    extensions::{
        history::{close_history, redo, undo},
        suggestion::{replace_suggestion, suggestion_state},
    },
    formats::DocFormat,
    model::Fragment,
    state::EditorState,
    tables::commands::insert_table,
    view::{EditorSession, NodeViews},
};
use nsh_core::{
    element::KeyOptions,
    keymap::{OverFocused, When},
    prelude::*,
};
use serde_json::{Value, json};

use crate::domain::LocalDate;
use crate::shell::Store;
use crate::shell::store::editor::{ConflictResolution, EditorKey, SaveState};
use crate::ui::controls::{
    ButtonKind, app_alert_dialog, app_button, app_button_with, bare_input,
};
use crate::ui::theme as tokens;
use crate::ui::{
    chrome::{Icon, hint, icon},
    editor as editor_ui,
};

use super::find::{DocumentFind, find_bar};
use super::task_card::TaskCardView;
use super::templates::TEMPLATES;
use super::{CARD_NODE, MARKDOWN, MENTION_KEY, SLASH_KEY, build_session, doc_markdown};

/// Mounts one editor onto its workbench-owned draft without acquiring or
/// releasing edit ownership as a side effect of mounting or unmounting.
pub(super) fn editing_view(store: Store, key: EditorKey, find: DocumentFind) -> impl IntoElement {
    let tab_id = key.tab_id;
    let document_id = key.document_id;
    let (book_id, session) = store
        .with_draft(key, |draft| {
            (
                draft.book_id,
                build_session(
                    &draft.body,
                    NodeViews::new()
                        .with(CARD_NODE, Arc::new(TaskCardView { store }))
                        .with(
                            super::kanon::MENTION_NODE,
                            Arc::new(super::mention::KanonMentionView { store }),
                        ),
                ),
            )
        })
        .expect("the workbench supplied a live editor key");
    let outline_session = session.clone();
    find.attach_session(&session);
    {
        let find_session = session.clone();
        crate::shell::keymap::on_key_with_action(
            crate::shell::keymap::DOCUMENT_FIND,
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
        crate::shell::keymap::on_key_with_action(
            crate::shell::keymap::DOCUMENT_REPLACE,
            KeyOptions {
                when: When::Always,
                over_focused: OverFocused::Always,
                ..Default::default()
            },
            move |_| find.open_replace(Some(&replace_session)),
        );
    }
    effect(move || {
        if let Some(request) = store.outline_request.get()
            && request.tab_id == tab_id
        {
            super::reveal_heading(&outline_session, request.ordinal);
        }
    });
    let save_state = computed(move || store.save_state(key));
    let composing = computed(move || store.composing(key));
    let title_input = element_ref();
    let title_focused = signal(false);
    let body_focused = signal(false);
    let history_open = signal(false);
    effect(move || {
        if store.named_history_requested(key) {
            history_open.set(true);
        }
    });
    // The promote chooser (转为任务) and the task card picker.
    let promote_open = signal(false);
    let card_picker_open = signal(false);
    let card_from_slash = signal(false);
    let card_filter = signal(String::new());
    let open_card_picker = move |from_slash| {
        card_from_slash.set(from_slash);
        card_filter.set(String::new());
        promote_open.set(false);
        card_picker_open.set(true);
    };
    let on_title = move |title: &str| store.update_draft_title(key, title);
    let finish = move || {
        if store.editor_input_ready(move || {
            store.finish_editor(key);
        }) {
            store.finish_editor(key);
        }
    };
    let finish_if_available = move || {
        if !composing.get_untracked()
            && !history_open.get_untracked()
            && !promote_open.get_untracked()
            && !card_picker_open.get_untracked()
        {
            finish();
        }
    };
    crate::shell::keymap::on_key_with_action(
        crate::shell::keymap::TOGGLE_READ_EDIT,
        KeyOptions {
            when: When::Always,
            over_focused: OverFocused::Always,
            ..Default::default()
        },
        move |_| finish_if_available(),
    );
    let retry = move || {
        store.flush_editor(key);
    };
    let resolve_conflict = move || {
        let Some(token) = store.edit_token(key) else {
            return;
        };
        let description = if store.has_pending_named_revision(key) {
            "覆盖时将保存命名时的文档内容。此后输入的内容仍会留在草稿中。"
        } else {
            "可以用草稿覆盖已保存的内容，或放弃草稿并打开已保存的版本。"
        };
        spawn(async move {
            let answer = app_alert_dialog()
                .title("文档已被其他来源修改")
                .description(description)
                .cancel("cancel", "取消")
                .destructive("discard", "放弃草稿")
                .destructive("overwrite", "用草稿覆盖")
                .close_on_escape(true)
                .show()
                .await;
            if let Ok(answer) = answer {
                match answer.action.as_deref() {
                    Some("overwrite") => {
                        store.resolve_conflict(token, ConflictResolution::Overwrite)
                    }
                    Some("discard") => store.resolve_conflict(token, ConflictResolution::Discard),
                    _ => {}
                }
            }
        });
    };

    let emitted_body = stored(session.state().doc().clone());
    let change_session = stored(session.clone());
    let capture_body = move || {
        let body = change_session.with(|session| {
            let state = session.state();
            emitted_body.with(|previous| {
                if previous.ptr_eq(state.doc()) {
                    return None;
                }
                *previous = state.doc().clone();
                Some(doc_markdown(session))
            })
        });
        if let Some(body) = body {
            store.update_draft_body(key, body);
        }
    };
    store.mount_editor_input(key, capture_body, move || {
        if title_focused.get_untracked() {
            title_input.blur();
            true
        } else if body_focused.get_untracked() {
            change_session.with(|session| session.blur());
            true
        } else {
            false
        }
    });
    // UI projections also follow transactions that only change plugins.
    let editor_events = signal(0_u64);
    let listener = session.subscribe(Arc::new(move |_| {
        editor_events.update(|events| *events += 1)
    }));
    let subscribed = session.clone();
    cleanup(move || subscribed.unsubscribe(listener));
    let blank = computed(move || {
        store
            .with_draft(key, |draft| draft.body.trim().is_empty())
            .unwrap_or_default()
    });
    let book_name = computed(move || {
        store
            .knowledge_base(book_id)
            .map_or_else(|| "知识库".to_owned(), |book| book.name)
    });

    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .child(editing_header(
            book_name,
            save_state,
            history_open,
            finish,
            retry,
            resolve_conflict,
            composing,
        ))
        .child(toolbar(
            session.clone(),
            editor_events,
            composing,
            promote_open,
            card_picker_open,
            move || open_card_picker(false),
        ))
        .child(promote_panel(
            store,
            session.clone(),
            key,
            editor_events,
            composing,
            promote_open,
        ))
        .child(task_card_picker(
            store,
            session.clone(),
            card_picker_open,
            card_from_slash,
            card_filter,
        ))
        .child(mention_panel(
            store,
            session.clone(),
            editor_events,
            composing,
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .gap_3()
                .px_4()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .justify_center()
                        .child(
                            view()
                                .test_id("document-paper")
                                .relative()
                                .w_full()
                                .max_w(px(860.0))
                                .style_when(
                                    move || super::wide_paper(store),
                                    |s| s.max_w(px(1120.0)),
                                )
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
                                            store
                                                .with_draft(key, |draft| draft.title.clone())
                                                .unwrap_or_default()
                                        },
                                        on_title,
                                    )
                                    .element_ref(&title_input)
                                    .on_focus(move || title_focused.set(true))
                                    .on_blur(move || {
                                        title_focused.set(false);
                                        store.editor_input_blurred(key);
                                    })
                                    .on_composition_change(
                                        move |event: &nsh_core::element::Composition| {
                                            store.set_composing(key, true, event.composing);
                                        },
                                    ),
                                )
                                .child(
                                    editor_ui::paper_body()
                                        .key(format!("editing-{document_id}"))
                                        .editor(session.clone())
                                        .auto_focus(!find.open.get_untracked())
                                        .flex_1()
                                        .min_h(px(0.0))
                                        .style_when(blank, |s| s.flex_none().min_h(px(72.0)))
                                        .accessibility_label("文档正文")
                                        .placeholder("开始写作，或输入 / 插入内容")
                                        .on_focus(move || body_focused.set(true))
                                        .on_blur(move || {
                                            body_focused.set(false);
                                            store.editor_input_blurred(key);
                                        })
                                        .bubble_menu_placement(Placement::Bottom)
                                        .bubble_menu(super::insert::caret_menu(
                                            store,
                                            session.clone(),
                                            editor_events,
                                            body_focused,
                                            composing,
                                            move || open_card_picker(true),
                                            |session, id| {
                                                insert_card_at_suggestion(session, SLASH_KEY, id)
                                            },
                                        ))
                                        .on_change(move |_: &_| capture_body())
                                        .on_composition_change(move |active: &bool| {
                                            store.set_composing(key, false, *active)
                                        }),
                                )
                                .child(blank_templates(session.clone(), blank))
                                .child(find_bar(find, true, {
                                    let session = session.clone();
                                    move || Some(session.clone())
                                })),
                        ),
                )
                .child(super::history::history_panel(
                    store,
                    tab_id,
                    document_id,
                    false,
                    history_open,
                    || None,
                )),
        )
        .into_element()
}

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
                            let mut transaction = state.tr();
                            if transaction
                                .replace_with(
                                    0,
                                    state.doc().content().size(),
                                    content.content().clone(),
                                )
                                .is_ok()
                                && session.dispatch(transaction).is_ok()
                            {
                                session.focus();
                            }
                        })
                    })),
            )
    })
}

fn editing_header(
    book_name: Memo<String>,
    save_state: Memo<SaveState>,
    history_open: Signal<bool>,
    finish: impl Fn() + Copy + 'static,
    retry: impl Fn() + Copy + 'static,
    resolve_conflict: impl Fn() + Copy + 'static,
    composing: Memo<bool>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(tokens::border_subtle)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2()
                .text_color(tokens::fg_muted)
                .child(icon(|| Icon::Book, px(16.0)))
                .child(
                    text(move || book_name.get())
                        .text_size(px(13.0))
                        .number_of_lines(1)
                        .flex_1(),
                ),
        )
        .child(save_indicator(
            save_state,
            retry,
            resolve_conflict,
            composing,
        ))
        .child(super::history::history_button(history_open))
        .child(
            app_button_with(ButtonKind::Positive, move || "完成".into(), finish)
                .disabled(composing)
                .flex_none(),
        )
}

fn save_indicator(
    save_state: Memo<SaveState>,
    retry: impl Fn() + Copy + 'static,
    resolve_conflict: impl Fn() + Copy + 'static,
    composing: Memo<bool>,
) -> impl IntoElement {
    let label = move || {
        if composing.get() {
            return "请先确认输入法文字";
        }
        match save_state.get() {
            SaveState::Dirty => "保存中…",
            SaveState::Saved => "已自动保存",
            SaveState::Failed => "保存失败 · 草稿已保留",
            SaveState::Conflict(_) => "版本冲突 · 草稿已保留",
        }
    };
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            text(label)
                .role(AccessibilityRole::Status)
                .text_size(px(12.0))
                .text_color(move || {
                    if matches!(save_state.get(), SaveState::Failed | SaveState::Conflict(_)) {
                        tokens::danger()
                    } else {
                        tokens::fg_muted()
                    }
                }),
        )
        .child(when(
            move || !composing.get() && save_state.get() == SaveState::Failed,
            move || app_button(ButtonKind::Soft, "重试", retry).flex_none(),
        ))
        .child(when(
            move || !composing.get() && matches!(save_state.get(), SaveState::Conflict(_)),
            move || app_button(ButtonKind::Soft, "处理冲突…", resolve_conflict).flex_none(),
        ))
}

/// One action description drives both the toolbar and its overflow menu.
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
        let command = self.command.clone();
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
                apply.run(&command);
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
        let command = self.command.clone();
        let owner = Owner::current();
        editor_ui::format_item(
            self.label,
            self.icon,
            move || {
                changed.get();
                composing.get() || !enable.can(&can)
            },
            move || {
                apply.run(&command);
                let apply = apply.clone();
                // NSH returns focus to the menu trigger on close. The editor
                // takes it back on the next turn, after the menu has closed.
                owner.run(|| set_timeout(Duration::ZERO, move || apply.focus()));
            },
        )
    }
}

const HEADINGS: [(u64, &str); 4] = [
    (1, "一级标题"),
    (2, "二级标题"),
    (3, "三级标题"),
    (4, "四级标题"),
];

fn heading_level(level: u64) -> nsh_base::rich_editor::model::Attrs {
    [("level".to_owned(), json!(level))].into_iter().collect()
}

fn toolbar(
    session: EditorSession,
    editor_events: Signal<u64>,
    composing: Memo<bool>,
    promote_open: Signal<bool>,
    card_picker_open: Signal<bool>,
    open_card_picker: impl Fn() + Copy + 'static,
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
    let [bold, italic, underline, strike, code] = [
        ("加粗", Icon::Bold, "bold"),
        ("斜体", Icon::Italic, "italic"),
        ("下划线", Icon::Underline, "underline"),
        ("删除线", Icon::Strike, "strike"),
        ("行内代码", Icon::Code, "code"),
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
    let marks = [underline, strike, code];
    let blocks = [bullets, ordered, checklist, quote, code_block, table, clear];
    let extra_session = session.clone();

    view()
        .test_id("document-format-toolbar")
        // Reserve room for the contextual checklist action as well as the fixed icons.
        .on_layout(move |frame: &Bounds<Points>| compact.set(frame.size.width.0 < 704.0))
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
            composing,
            open_card_picker,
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
        .child(editor_ui::divider())
        .child(editor_ui::format_menu(
            editor_ui::tool_face(false)
                .w(px(84.0))
                .px_2()
                .justify_between()
                .label("段落样式")
                .child(
                    text(current_heading)
                        .text_size(px(13.0))
                        .number_of_lines(1),
                )
                .child(icon(|| Icon::Down, px(13.0))),
            std::iter::once(menu_item(&paragraph)).chain(headings.iter().map(menu_item)),
        ))
        .child(editor_ui::divider())
        .child(direct(&bold))
        .child(direct(&italic))
        .child(dynamic(move || {
            if compact.get() {
                editor_ui::format_menu(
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

// ---------------------------------------------------------------------
// Checklist Item → Task promotion (ADR-0002). The toolbar's 转为任务
// opens the chooser; picking Inbox or a Project swaps the selected
// Checklist Item for a Linked Task Card in the editor, closes the undo
// boundary, and commits Task creation + card body + reference index in
// one SQLite transaction (see `Store::promote_checklist_item`). One
// editor Undo afterwards reverts only the Document and the index: the
// Task and its later edits survive.
// ---------------------------------------------------------------------

/// The innermost `taskItem` (Checklist Item) holding the selection, if
/// any — the promotion target.
fn selection_task_item(session: &EditorSession) -> Option<()> {
    let state = session.state();
    let resolved = state.doc().resolve(state.selection().from()).ok()?;
    (1..=resolved.depth)
        .any(|depth| resolved.node(depth).ty().name() == "taskItem")
        .then_some(())
}

/// The chooser below the toolbar: 收件箱 or one Project per button.
#[allow(clippy::too_many_arguments)]
fn promote_panel(
    store: Store,
    session: EditorSession,
    key: EditorKey,
    editor_events: Signal<u64>,
    composing: Memo<bool>,
    promote_open: Signal<bool>,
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
                    promote_selected_item(store, &inbox_session, key, None);
                }))
                // A `when` branch builds once per flip, so the project
                // list below is a dynamic region: it follows workspace
                // changes while the chooser stays open.
                .child(dynamic(move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .flex_wrap()
                        .children(store.projects().into_iter().map(|project| {
                            let pick_session = projects_session.clone();
                            let label = format!("项目 · {}", project.name);
                            app_button(ButtonKind::Soft, label, move || {
                                promote_open.set(false);
                                promote_selected_item(store, &pick_session, key, Some(project.id));
                            })
                            .into_element()
                        }))
                }))
        },
    )
}

/// Swaps the selected Checklist Item for a placeholder Linked Task Card,
/// serializes, and asks the store to promote: one SQLite transaction
/// creates the Task, commits the card body (placeholder substituted with
/// the real id) and indexes the reference. On success the in-session
/// card attr is fixed without adding an undo step; on failure the swap
/// is undone so the draft stays a Checklist Item.
fn promote_selected_item(
    store: Store,
    session: &EditorSession,
    key: EditorKey,
    project_id: Option<i64>,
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
        // A single-item list becomes the card whole.
        resolved.start(depth - 1)
    } else {
        // Inside a longer list the transform fits the card by splitting.
        start
    };
    let schema = state.schema().clone();
    if !store.flush_editor(key) {
        return;
    }
    let Ok(card) = schema.node_from_json(&json!({"type": CARD_NODE, "attrs": {"taskId": 0}}))
    else {
        return;
    };
    let mut tr = state.tr();
    // The undo boundary: one editor Undo reverts exactly this swap —
    // nothing before it (the typing) and nothing after it (the attr fix).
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
    match store.promote_editor_checklist_item(key, &editor_body, &title, project_id) {
        Some(promotion) => {
            // Bind the card to the real Task without an undo step.
            let state = session.state();
            let mut fix = state.tr();
            fix.set_add_to_history(false);
            if let Some(pos) = card_node_position(&state, insert_at) {
                let _ = fix.set_node_attribute(pos, "taskId", json!(promotion.task_id));
            }
            let _ = session.dispatch(fix);
            session.focus();
        }
        None => {
            // The swap stays uncommitted: revert it so the auto-save
            // keeps the Checklist Item draft.
            let _ = session.run(&command(undo));
        }
    }
}

/// Where the Linked Task Card inserted at `at` sits in `state`'s
/// document. A document may already hold other cards — with an existing
/// card earlier in the body, the first card overall is the WRONG node;
/// the freshly promoted placeholder is the first card reaching the
/// insertion point.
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

/// The toolbar's Linked Task Card picker: filter field plus every live
/// Task, each embedding a card block at the caret.
fn task_card_picker(
    store: Store,
    session: EditorSession,
    open: Signal<bool>,
    from_slash: Signal<bool>,
    filter: Signal<String>,
) -> impl IntoElement {
    let matches = move || {
        store.bump.get();
        let needle = filter.get().trim().to_lowercase();
        let mut found = store
            .live_tasks()
            .into_iter()
            .filter(|aggregate| {
                needle.is_empty() || aggregate.task.title.to_lowercase().contains(&needle)
            })
            .take(8)
            .collect::<Vec<_>>();
        found.sort_by_key(|aggregate| aggregate.task.title.clone());
        found
    };
    when(
        move || open.get(),
        move || {
            let return_focus = session.clone();
            on_key_with(
                "escape",
                nsh_core::element::KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    ..Default::default()
                },
                move |_| {
                    if from_slash.get_untracked() {
                        return_focus.run(
                            &nsh_base::rich_editor::extensions::suggestion::exit_suggestion(
                                SLASH_KEY,
                            ),
                        );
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
                        |aggregate: &crate::domain::TaskAggregate| aggregate.task.id,
                        move |aggregate, _index| {
                            let pick_session = cards.clone();
                            let id = aggregate.with(|a| a.task.id);
                            let title = aggregate.with(|a| a.task.title.clone());
                            app_button(
                                ButtonKind::Soft,
                                format!("插入卡片 · {title}"),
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

/// Inserts a Linked Task Card block right after the top-level block the
/// caret sits in.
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

/// Replaces the active `/` (or `@`) suggestion with a Linked Task Card
/// of an existing Task; falls back to deleting the trigger text and
/// inserting the card after the enclosing top-level block.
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
        // Delete the trigger text, then put the card after the
        // enclosing top-level block (positions computed on the original
        // document, shifted by the deletion when after it).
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

// ---------------------------------------------------------------------
// The `@` inline-mention menu (docs/ui-design.md §4.4): opens on the `@`
// trigger, lists dates (a typed `YYYY-MM-DD`), Documents, Projects and
// Tasks matching the query, and replaces the trigger with a mention
// chip that flows inside the paragraph. The next auto-save indexes it
// into `document_references` (the right panel's backlinks).
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum MentionItem {
    Date(String),
    Document(i64, String),
    Project(i64, String),
    Task(i64, String),
}

impl MentionItem {
    /// The one decomposition every accessor derives from:
    /// (kind, label prefix, id part, display label).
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

    /// The mention node's `id` attr (`kind:id_part`).
    fn id(&self) -> String {
        let (kind, _, id_part, _) = self.parts();
        format!("{kind}:{id_part}")
    }

    fn label_attr(&self) -> String {
        self.parts().3
    }
}

fn mention_items(store: Store, query: &str) -> Vec<MentionItem> {
    let needle = query.trim().to_lowercase();
    let mut items = Vec::new();
    if let Some(date) = LocalDate::parse(needle.as_str()) {
        items.push(MentionItem::Date(date.to_string()));
    }
    store.bump.get();
    for (id, title) in store.document_titles_matching(query, 4) {
        items.push(MentionItem::Document(id, title));
    }
    for project in store.projects() {
        if items.len() >= 9 {
            break;
        }
        if needle.is_empty() || project.name.to_lowercase().contains(&needle) {
            items.push(MentionItem::Project(project.id, project.name));
        }
    }
    for aggregate in store.live_tasks() {
        if items.len() >= 13 {
            break;
        }
        if needle.is_empty() || aggregate.task.title.to_lowercase().contains(&needle) {
            items.push(MentionItem::Task(aggregate.task.id, aggregate.task.title));
        }
    }
    items
}

fn mention_panel(
    store: Store,
    session: EditorSession,
    editor_events: Signal<u64>,
    composing: Memo<bool>,
) -> impl IntoElement {
    let query_session = session.clone();
    let query = computed(move || {
        editor_events.get();
        suggestion_state(&query_session.state(), MENTION_KEY)
            .filter(|suggestion| suggestion.active)
            .map(|suggestion| suggestion.query.clone().unwrap_or_default())
    });
    let items = computed(move || {
        if composing.get() {
            return Vec::new();
        }
        query.with(|query| {
            query
                .as_deref()
                .map_or_else(Vec::new, |query| mention_items(store, query))
        })
    });
    when(
        move || !items.with(Vec::is_empty),
        move || {
            view()
                .mx_4()
                .my_1()
                .flex_row()
                .gap_1()
                .flex_wrap()
                .rounded(tokens::radius_card)
                .bg(tokens::panel_subtle)
                .border_1()
                .border_color(tokens::border_subtle)
                .p_2()
                .child({
                    let pick = session.clone();
                    each(
                        items,
                        // The key is the target's identity, not its label:
                        // two Tasks can share a title, and a duplicated
                        // label would collide in the row list.
                        |item: &MentionItem| item.id(),
                        move |item, _index| {
                            let pick = pick.clone();
                            app_button(ButtonKind::Soft, item.with(|item| item.label()), move || {
                                // Picking a Task embeds an interactive
                                // Linked Task Card (ADR-0002), like the
                                // `/` path — a plain inline mention would
                                // lose the live card and its Trash
                                // degradation.
                                if let MentionItem::Task(task_id, _) = item.with(|item| item.clone()) {
                                    insert_card_at_suggestion(&pick, MENTION_KEY, task_id);
                                    return;
                                }
                                let state = pick.state();
                                let Ok(node) = state.schema().node_from_json(&json!({
                                    "type": super::kanon::MENTION_NODE,
                                    "attrs": {"id": item.with(|item| item.id()), "label": item.with(|item| item.label_attr())},
                                })) else {
                                    return;
                                };
                                pick.run(&replace_suggestion(MENTION_KEY, Fragment::from(node)));
                                pick.focus();
                            })
                            .into_element()
                        },
                    )
                })
        },
    )
}
