//! The insertion catalog, shared by the toolbar and the caret suggestions.

use nsh_base::rich_editor::{
    commands::tiptap,
    extensions::suggestion::{replace_suggestion, set_suggestion_open, suggestion_state},
    model::Fragment,
    view::EditorSession,
};
use nsh_core::element::{LinkedSignal, linked_signal};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::ui::{chrome::Icon, editor as ui};

use super::SLASH_KEY;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Heading(u8),
    Bullets,
    Ordered,
    Checklist,
    Quote,
    Callout,
    Code,
    Math,
    Table,
    Details,
    Image,
    Attachment,
    Divider,
    LinkedTask,
}

const GROUPS: [(&str, &[Block]); 3] = [
    (
        "文本结构",
        &[
            Block::Heading(1),
            Block::Heading(2),
            Block::Heading(3),
            Block::Heading(4),
            Block::Heading(5),
            Block::Heading(6),
            Block::Quote,
            Block::Callout,
            Block::Divider,
        ],
    ),
    ("列表", &[Block::Bullets, Block::Ordered, Block::Checklist]),
    (
        "内容卡片",
        &[
            Block::Table,
            Block::Code,
            Block::Math,
            Block::Details,
            Block::Image,
            Block::Attachment,
            Block::LinkedTask,
        ],
    ),
];

impl Block {
    fn presentation(self) -> (&'static str, Icon, &'static str) {
        match self {
            Self::Heading(1) => ("一级标题", Icon::Heading, "h1 heading bt"),
            Self::Heading(2) => ("二级标题", Icon::Heading, "h2 heading bt"),
            Self::Heading(3) => ("三级标题", Icon::Heading, "h3 heading bt"),
            Self::Heading(4) => ("四级标题", Icon::Heading, "h4 heading bt"),
            Self::Heading(5) => ("五级标题", Icon::Heading, "h5 heading bt"),
            Self::Heading(_) => ("六级标题", Icon::Heading, "h6 heading bt"),
            Self::Bullets => ("无序列表", Icon::Bullets, "ul bullet list wxlb"),
            Self::Ordered => ("有序列表", Icon::Ordered, "ol ordered list yxlb"),
            Self::Checklist => ("清单", Icon::Tasks, "todo checklist qd"),
            Self::Quote => ("引用", Icon::Quote, "quote yy"),
            Self::Callout => (
                "高亮块",
                Icon::Callout,
                "callout alert note tip warning glk",
            ),
            Self::Code => ("代码块", Icon::CodeBlock, "code dmk"),
            Self::Math => ("数学公式", Icon::Code, "math latex formula tex gs"),
            Self::Table => ("表格", Icon::Table, "table bg"),
            Self::Details => ("折叠块", Icon::Down, "details toggle fold collapse zdk"),
            Self::Image => ("图片", Icon::Image, "image img photo tp"),
            Self::Attachment => ("附件", Icon::Attachment, "file attachment fj"),
            Self::Divider => ("分割线", Icon::Divider, "hr divider fgx"),
            Self::LinkedTask => ("关联任务卡片", Icon::Links, "task link rw"),
        }
    }

    fn matches(self, query: &str) -> bool {
        let (label, _, aliases) = self.presentation();
        label.contains(query)
            || aliases
                .split_whitespace()
                .any(|alias| alias.starts_with(query))
    }

    fn content(self) -> Value {
        let p = || json!({"type": "paragraph"});
        let list =
            |kind, item| json!({"type": kind, "content": [{"type": item, "content": [p()]}]});
        match self {
            Self::Heading(level) => json!({"type": "heading", "attrs": {"level": level}}),
            Self::Bullets => list("bulletList", "listItem"),
            Self::Ordered => list("orderedList", "listItem"),
            Self::Checklist => list("taskList", "taskItem"),
            Self::Quote => json!({"type": "blockquote", "content": [p()]}),
            Self::Callout => json!({
                "type": super::CALLOUT_NODE,
                "attrs": { "tone": "info", "icon": "💡" },
                "content": [p()]
            }),
            Self::Code => json!({"type": "codeBlock"}),
            Self::Math => json!({"type": super::MATH_NODE, "attrs": { "tex": "E = mc^2" }}),
            Self::Table => {
                let cell = |kind| json!({"type": kind, "content": [p()]});
                let row = |kind| json!({"type": "tableRow", "content": [cell(kind), cell(kind)]});
                json!({"type": "table", "content": [row("tableHeader"), row("tableCell"), row("tableCell")]})
            }
            Self::Details => json!({
                "type": "details",
                "attrs": { "open": true },
                "content": [
                    { "type": "detailsSummary", "content": [{ "type": "text", "text": "折叠标题" }] },
                    { "type": "detailsContent", "content": [p()] }
                ]
            }),
            Self::Image | Self::Attachment => unreachable!("assets open the file picker"),
            Self::Divider => json!({"type": "horizontalRule"}),
            Self::LinkedTask => unreachable!("linked tasks open the task picker"),
        }
    }
}

fn apply_block(session: &EditorSession, block: Block, slash: bool) {
    if !slash && block == Block::Callout {
        session.run(&super::blocks::insert_callout_command());
        session.focus();
        return;
    }
    let state = session.state();
    let Ok(node) = state.schema().node_from_json(&block.content()) else {
        return;
    };
    let content = Fragment::from(node);
    if slash {
        session.run(&replace_suggestion(SLASH_KEY, content));
    } else {
        session.run(&tiptap::insert_content(content, Default::default()));
    }
    session.focus();
}

pub(super) fn toolbar_panel(
    session: EditorSession,
    active_popup: Signal<Option<&'static str>>,
    composing: Memo<bool>,
    open_task_picker: impl Fn() + Copy + 'static,
    open_asset_picker: impl Fn(bool) + Copy + 'static,
) -> impl IntoElement {
    let open = signal(false);
    effect(move || {
        let should_open = active_popup.get() == Some("insert");
        if open.get_untracked() != should_open {
            open.set(should_open);
        }
    });
    let query = signal(String::new());
    let selected = linked_signal(move || {
        open.get();
        query.with(|_| 0_usize)
    });
    let focus = element_ref();
    let matches = computed(move || {
        let query = query.with(|q| q.trim().to_ascii_lowercase());
        GROUPS
            .into_iter()
            .flat_map(|(_, blocks)| blocks)
            .copied()
            .filter(|block| block.matches(&query))
            .collect::<Vec<_>>()
    });
    let apply = stored(move |block| {
        active_popup.set(None);
        open.set(false);
        if block == Block::LinkedTask {
            open_task_picker();
        } else if block == Block::Image {
            open_asset_picker(true);
        } else if block == Block::Attachment {
            open_asset_picker(false);
        } else {
            // Popover returns focus to its trigger on closing. Focus the editor after that commit.
            let session = session.clone();
            spawn(async move { apply_block(&session, block, false) });
        }
    });
    let options = nsh_core::element::KeyOptions {
        when: nsh_core::keymap::When::Always,
        for_focus: true,
        ..Default::default()
    };
    effect(move || {
        if !open.get() {
            return;
        }
        for (key, forward) in [("up", false), ("down", true)] {
            on_key_with(key, options, move |_| {
                step(selected, matches.with(Vec::len), forward)
            });
        }
    });
    ui::insert_popover(focus, open, composing)
        .on_open_change(move |event: &crate::ui::controls::PopoverEvent| {
            let crate::ui::controls::PopoverEvent::OpenChange(next, _) = event else {
                return;
            };
            if *next {
                query.set(String::new());
                active_popup.set(Some("insert"));
            } else if active_popup.get_untracked() == Some("insert") {
                active_popup.set(None);
            }
            open.set(*next);
        })
        .child(ui::insert_search(focus, query, move || {
            if let Some(block) = matches.with(|rows| rows.get(selected.get_untracked()).copied()) {
                apply.with(|run| run(block));
            }
        }))
        .child(dynamic(move || {
            let mut index = 0;
            let groups = matches.with(|visible| {
                GROUPS.map(|(label, blocks)| {
                    let rows = blocks
                        .iter()
                        .copied()
                        .filter(|block| visible.contains(block))
                        .map(|block| {
                            let (label, glyph, _) = block.presentation();
                            let row = index;
                            index += 1;
                            ui::insert_row(
                                label,
                                glyph,
                                true,
                                move || selected.get() == row,
                                move || apply.with(|run| run(block)),
                            )
                        })
                        .collect::<Vec<_>>();
                    (!rows.is_empty()).then(|| ui::insert_group(label, rows))
                })
            });
            if index == 0 {
                ui::insert_empty().into_element()
            } else {
                ui::insert_catalog(groups.into_iter().flatten()).into_element()
            }
        }))
}

#[derive(Clone, PartialEq, Eq)]
enum Choice {
    Block(Block),
    Task(i64, String),
}

fn step(selected: LinkedSignal<usize>, len: usize, forward: bool) {
    if len > 0 {
        let index = selected.get_untracked().min(len - 1);
        selected.set(if forward {
            (index + 1) % len
        } else {
            (index + len - 1) % len
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn caret_menu_with_tasks(
    live_tasks: impl Fn() -> Vec<(i64, String)> + Copy + 'static,
    session: EditorSession,
    revision: Signal<u64>,
    focused: Signal<bool>,
    composing: Memo<bool>,
    open_task_picker: impl Fn() + Copy + 'static,
    open_asset_picker: impl Fn(bool) + Copy + 'static,
    insert_task: impl Fn(&EditorSession, i64) + Copy + 'static,
) -> impl IntoElement {
    let read = session.clone();
    let suggestion = computed(move || {
        revision.get();
        suggestion_state(&read.state(), SLASH_KEY).filter(|s| s.active)
    });
    let query = computed(move || {
        suggestion.with(|s| {
            s.as_ref()
                .map(|s| s.query.as_deref().unwrap_or("").trim().to_ascii_lowercase())
        })
    });
    let matches = computed(move || {
        let mut rows = Vec::new();
        query.with(|query| {
            let Some(query) = query else { return };
            rows.extend(
                GROUPS
                    .into_iter()
                    .flat_map(|(_, blocks)| blocks)
                    .copied()
                    .filter(|block| block.matches(query))
                    .map(Choice::Block),
            );
            if !query.is_empty() {
                rows.extend(
                    live_tasks()
                        .into_iter()
                        .filter(|(_, title)| title.to_lowercase().contains(query))
                        .take(4)
                        .map(|(id, title)| Choice::Task(id, title)),
                );
            }
        });
        rows
    });
    let selected = linked_signal(move || query.with(|_| 0_usize));
    let show = computed(move || focused.get() && !composing.get() && !matches.with(Vec::is_empty));
    let choose = {
        let session = session.clone();
        move |choice| match choice {
            Choice::Block(Block::LinkedTask) => {
                // The picker must replace the trigger text at this caret, not append to it.
                open_task_picker();
            }
            Choice::Block(Block::Image) => {
                session.run(
                    &nsh_base::rich_editor::extensions::suggestion::exit_suggestion(SLASH_KEY),
                );
                open_asset_picker(true);
            }
            Choice::Block(Block::Attachment) => {
                session.run(
                    &nsh_base::rich_editor::extensions::suggestion::exit_suggestion(SLASH_KEY),
                );
                open_asset_picker(false);
            }
            Choice::Block(block) => apply_block(&session, block, true),
            Choice::Task(id, _) => insert_task(&session, id),
        }
    };
    let choose = stored(choose);
    let last_key = stored(0_u64);
    let set_open = session.clone();
    effect(move || {
        let showing = show.get();
        let Some(event) = suggestion.get() else {
            return;
        };
        untracked(|| {
            if event.open != showing {
                set_open.run(&set_suggestion_open(SLASH_KEY, showing));
            }
            if event.key_count == last_key.replace(event.key_count) || !showing {
                return;
            }
            match event.last_key.as_deref() {
                Some("ArrowUp") => step(selected, matches.with(Vec::len), false),
                Some("ArrowDown") => step(selected, matches.with(Vec::len), true),
                Some("Enter") => {
                    if let Some(row) =
                        matches.with(|rows| rows.get(selected.get_untracked()).cloned())
                    {
                        choose.with(|run| run(row));
                    }
                }
                _ => {}
            }
        });
    });
    when(show, move || {
        ui::slash_popup(dynamic(move || {
            let rows = matches.with(|rows| {
                rows.iter()
                    .cloned()
                    .enumerate()
                    .map(|(index, row)| {
                        let (label, glyph) = match &row {
                            Choice::Block(block) => {
                                let (label, glyph, _) = block.presentation();
                                (SharedString::from(label), glyph)
                            }
                            Choice::Task(_, title) => {
                                (SharedString::from(title.clone()), Icon::Links)
                            }
                        };
                        ui::insert_row(
                            label,
                            glyph,
                            false,
                            move || selected.get() == index,
                            move || choose.with(|run| run(row.clone())),
                        )
                    })
                    .collect::<Vec<_>>()
            });
            ui::insert_grid(rows)
        }))
    })
}

#[cfg(test)]
mod tests {
    use nsh_base::rich_editor::view::NodeViews;

    use super::*;
    use crate::document::{build_session, doc_markdown};

    #[test]
    fn details_block_matches_chinese_english_and_pinyin_aliases_and_round_trips() {
        let details = Block::Details;
        for query in ["折叠", "details", "toggle", "zdk"] {
            assert!(
                details.matches(query),
                "details block should match query {query:?}"
            );
        }

        let session = build_session("", NodeViews::new());
        let state = session.state();
        let node = state
            .schema()
            .node_from_json(&details.content())
            .expect("details block JSON builds valid node");
        assert_eq!(node.ty().name(), "details");

        let mut tr = state.tr();
        tr.replace_with(0, state.doc().content().size(), Fragment::from(node))
            .expect("replace doc with details");
        session.dispatch(tr).expect("dispatch details");

        let markdown = doc_markdown(&session);
        assert!(
            markdown.starts_with("<details open>\n<summary>折叠标题</summary>"),
            "unexpected details markdown: {markdown:?}"
        );
    }

    #[test]
    fn common_blocks_match_pinyin_initials() {
        for (block, alias) in [
            (Block::Bullets, "wxlb"),
            (Block::Ordered, "yxlb"),
            (Block::Checklist, "qd"),
            (Block::Quote, "yy"),
            (Block::Code, "dmk"),
            (Block::Table, "bg"),
            (Block::Divider, "fgx"),
            (Block::LinkedTask, "rw"),
        ] {
            assert!(
                block.matches(alias),
                "block {:?} should match pinyin alias {alias:?}",
                block.presentation().0
            );
        }
    }
}
