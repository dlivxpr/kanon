//! The Document screen (docs/ui-design.md §4.4, issue #6): distraction-free
//! reading, single-owner editing with continuous auto-save, local history,
//! and the single-editor lock across workbench tabs.
//!
//! The workbench owns the draft and decides which tab renders the editor.

pub mod canvas;
mod editing;
mod export;
mod find;
mod history;
mod insert;
pub(crate) mod kanon;
mod mention;
mod reading;
mod task_card;
pub(crate) mod templates;

use std::sync::{Arc, LazyLock};

use nsh_base::rich_editor::{
    extensions::{
        extension::{Extension, ExtensionManager},
        kit::{starter_kit_extensions, table_kit},
        search::{SearchOptions, search},
        suggestion::{SuggestionOptions, mention_node, suggestion},
    },
    formats::{DocFormat, MarkdownFormat, PlainTextFormat},
    model::Node,
    state::{EditorState, EditorStateConfig},
    view::{EditorSession, NodeViews},
};
use nsh_core::prelude::*;

use crate::shell::Store;

pub(crate) const SLASH_KEY: &str = "slash";
/// The `@` inline-mention suggestion's plugin key.
pub(crate) const MENTION_KEY: &str = "mention";
/// Semantic token highlight classes for in-Document find/replace matches.
pub(crate) const SEARCH_MATCH_CLASS: &str = "bg-(--warning-soft) rounded-sm";
pub(crate) const SEARCH_ACTIVE_MATCH_CLASS: &str = "bg-(--accent-soft) text-(--accent-ink) rounded-sm";
pub(crate) use kanon::CARD_NODE;

static MARKDOWN: LazyLock<MarkdownFormat> = LazyLock::new(MarkdownFormat::default);

fn wide_paper(store: Store) -> bool {
    store
        .preference(crate::shell::store::PREF_DOCUMENT_WIDTH)
        .as_deref()
        == Some("wide")
}

/// One Document tab: reading chrome or editing chrome, by lock ownership.
pub fn document_view(store: Store, tab_id: u64, document_id: i64) -> impl IntoElement {
    let find = find::DocumentFind::new();
    let editor = computed(move || {
        store
            .editor_for(document_id)
            .filter(|key| key.tab_id == tab_id)
    });
    dynamic(move || {
        let key = editor.get();
        untracked(move || {
            if let Some(key) = key {
                editing::editing_view(store, key, find).into_element()
            } else {
                reading::reading_view(store, tab_id, document_id, find).into_element()
            }
        })
    })
}

/// Kanon's editor kernel: the starter kit (headings, lists, local
/// Checklist Items, marks, history, Markdown shortcuts) plus tables, the
/// `/` block-insertion suggestion, the Linked Task Card node and the `@`
/// inline-mention suggestion.
fn build_extensions() -> ExtensionManager {
    let extensions = vec![
        Extension::new("starterKit").add_extensions(|_| {
            starter_kit_extensions()
                .into_iter()
                .map(|(name, ext)| {
                    if name == "blockquote" {
                        // Markdown represents an empty quote as a block with no children.
                        let mut spec = ext.node_spec().expect("blockquote node spec");
                        spec.content = Some("block*".into());
                        ext.with_node_spec(move |_| spec.clone())
                    } else {
                        ext
                    }
                })
                .collect()
        }),
        table_kit(),
        Extension::node(kanon::CARD_NODE, |_| kanon::card_spec()),
        Extension::node(kanon::MENTION_NODE, |_| {
            mention_node(kanon::MENTION_NODE, "@").1
        }),
        Extension::new("kanonSlash")
            .with_priority(1000)
            .add_plugins(|_| {
                let mut slash = SuggestionOptions::default();
                slash.key = SLASH_KEY.into();
                slash.trigger.char = "/".into();
                slash.trigger.allowed_prefixes = None;
                slash.capture_keys = ["ArrowUp", "ArrowDown", "Enter"].map(str::to_owned).into();
                slash.allow = Some(Arc::new(|state, range, _| {
                    state
                        .doc()
                        .resolve(range.from)
                        .is_ok_and(|pos| pos.parent().ty().name() != "codeBlock")
                }));
                vec![suggestion(slash)]
            }),
        Extension::new("kanonMention")
            .with_priority(1000)
            .add_plugins(|_| {
                let mut mention = SuggestionOptions::default();
                mention.key = MENTION_KEY.into();
                mention.trigger.char = "@".into();
                mention.trigger.allowed_prefixes = None;
                vec![suggestion(mention)]
            }),
        Extension::new("kanonSearch").add_plugins(|_| {
            let mut options = SearchOptions::default();
            options.match_class = Some(SEARCH_MATCH_CLASS.into());
            options.active_match_class = Some(SEARCH_ACTIVE_MATCH_CLASS.into());
            vec![search(options)]
        }),
    ];
    ExtensionManager::with_core(extensions).expect("the kanon editor extensions build")
}

/// A session over the committed markdown body. `node_views` lets the
/// caller take over the rendering of chosen node types (the reading tab
/// renders Checklist Item checkboxes itself; both tabs render Linked
/// Task Cards).
pub(crate) fn build_session(body: &str, node_views: NodeViews) -> EditorSession {
    let manager = build_extensions();
    let schema = manager.schema().clone();
    let doc = MARKDOWN.parse(&schema, body).unwrap_or_else(|err| {
        log::warn!("Cannot parse document Markdown; showing source as text: {err}");
        PlainTextFormat::default()
            .parse(&schema, body)
            .expect("the editor schema supports paragraphs of plain text")
    });
    let doc = kanon::materialize_markers(&schema, &doc);
    let state = EditorState::create(
        EditorStateConfig::new(schema)
            .doc(doc)
            .plugins(manager.plugins()),
    )
    .expect("the editor state builds");
    EditorSession::new(state, node_views)
}

/// The markdown a session's document serializes to (the auto-save
/// payload): editor-only nodes become their archive markers first, so
/// the committed body round-trips through [`build_session`].
pub(crate) fn doc_markdown(session: &EditorSession) -> String {
    let state = session.state();
    let doc = kanon::dematerialize_markers(state.schema(), state.doc());
    MARKDOWN.serialize_fragment(doc.content())
}

/// Where the `ordinal`-th heading starts in `doc` (ProseMirror position),
/// counting only top-level blocks: headings never nest inside one another
/// at the top level, so a flat walk is exact.
pub(crate) fn heading_position(doc: &Node, ordinal: usize) -> Option<usize> {
    let mut seen = 0_usize;
    let mut pos = 0_usize;
    for child in doc.content().iter() {
        if child.ty().name() == "heading" {
            if seen == ordinal {
                return Some(pos);
            }
            seen += 1;
        }
        pos += child.node_size();
    }
    None
}

/// Focuses the start of the `ordinal`-th heading and scrolls it into view.
pub(crate) fn reveal_heading(session: &EditorSession, ordinal: usize) {
    use nsh_base::rich_editor::commands::tiptap;
    let state = session.state();
    let Some(pos) = heading_position(state.doc(), ordinal) else {
        return;
    };
    session.run(&tiptap::focus(tiptap::FocusPosition::Pos(pos + 1)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_base::rich_editor::view::NodeViews;

    #[test]
    fn heading_positions_follow_document_order() {
        let session = build_session("# 一\n\n段落\n\n## 二\n\n### 三\n", NodeViews::new());
        let state = session.state();
        let doc = state.doc();
        let sizes = doc
            .content()
            .iter()
            .map(|child| child.node_size())
            .collect::<Vec<_>>();
        assert_eq!(sizes.len(), 4);
        assert_eq!(heading_position(doc, 0), Some(0));
        assert_eq!(heading_position(doc, 1), Some(sizes[0] + sizes[1]));
        assert_eq!(
            heading_position(doc, 2),
            Some(sizes[0] + sizes[1] + sizes[2])
        );
        assert_eq!(heading_position(doc, 3), None);
    }

    #[test]
    fn session_round_trips_markdown_bodies() {
        let body = "# 标题\n\n- [ ] 清单项\n- [x] 已完成\n\n```\n# not a heading\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
        let session = build_session(body, NodeViews::new());
        let markdown = doc_markdown(&session);
        assert!(markdown.contains("# 标题"), "headings serialize");
        assert!(
            markdown.contains("- [ ] 清单项") && markdown.contains("- [x] 已完成"),
            "checklist states serialize"
        );
        assert!(
            markdown.contains("# not a heading"),
            "code fences keep their text"
        );
        fn has_table(node: &Node) -> bool {
            node.ty().name() == "table" || node.content().iter().any(has_table)
        }
        assert!(
            has_table(session.state().doc()),
            "tables parse into table nodes"
        );
    }

    #[test]
    fn session_round_trips_list_bodies() {
        let body = "- 牛奶\n- 面包\n\n1. 其一\n2. 其二\n\n- [ ] 清单项\n";
        let session = build_session(body, NodeViews::new());
        let markdown = doc_markdown(&session);
        assert!(
            markdown.contains("- 牛奶") && markdown.contains("- 面包"),
            "bullet lists serialize as markdown dashes: {markdown}"
        );
        assert!(
            markdown.contains("1. 其一") && markdown.contains("2. 其二"),
            "ordered lists serialize with their numbers: {markdown}"
        );
        assert!(
            markdown.contains("- [ ] 清单项"),
            "checklist items keep their boxes beside the lists: {markdown}"
        );
        fn has_node(node: &Node, name: &str) -> bool {
            node.ty().name() == name || node.content().iter().any(|child| has_node(child, name))
        }
        let state = session.state();
        let doc = state.doc();
        assert!(has_node(doc, "bulletList"), "bullet lists parse into nodes");
        assert!(has_node(doc, "orderedList"), "ordered lists parse into nodes");
        assert!(has_node(doc, "taskList"), "checklists parse into nodes");
        // The body survives a full parse → serialize → parse cycle, so a
        // restarted editor reopens the same document.
        let reopened = build_session(&markdown, NodeViews::new());
        assert_eq!(
            doc_markdown(&reopened),
            markdown,
            "list bodies round-trip exactly"
        );
    }

    #[test]
    fn outline_jump_into_an_empty_heading_keeps_typing_inside_it() {
        let session = build_session("#\n\n正文", NodeViews::new());
        reveal_heading(&session, 0);
        let mut tr = session.state().tr();
        tr.insert_text("补写", None, None);
        session.dispatch(tr).unwrap();
        assert_eq!(doc_markdown(&session), "# 补写\n\n正文");
    }

    #[test]
    fn empty_quote_reopens_with_an_editable_paragraph_and_keeps_following_content() {
        let session = build_session(">\n\n# 后续标题\n", NodeViews::new());
        let state = session.state();
        let quote = state.doc().child(0);
        assert_eq!(quote.ty().name(), "blockquote");
        assert_eq!(quote.child(0).ty().name(), "paragraph");
        let reopened = build_session(&doc_markdown(&session), NodeViews::new());
        assert_eq!(reopened.state().doc().child(1).text_content(), "后续标题");
    }

    #[test]
    fn search_plugin_highlights_with_semantic_tokens_and_replace_all_undoes_in_one_step() {
        use nsh_base::rich_editor::{
            commands::command,
            extensions::{
                history::undo,
                search::{
                    SearchQuery, find_next, find_prev, get_match_highlights, get_search_state,
                    replace_all, set_search_state_command,
                },
            },
            state::DecorationKind,
        };

        let body = "Alpha one\n\n- [x] alpha checklist\n\n@task(9)\n\nalphaPin two alpha";
        let session = build_session(body, NodeViews::new());

        assert!(
            get_search_state(&session.state()).is_some(),
            "search plugin is registered on document sessions"
        );

        // Case-insensitive whole-word search matches 3 occurrences (skipping "alphaPin").
        let query = SearchQuery::new("alpha")
            .case_sensitive(false)
            .whole_word(true)
            .literal(true)
            .replace("beta");
        assert!(session.run(&set_search_state_command(query.clone(), None)));
        let highlights = get_match_highlights(&session.state());
        assert_eq!(highlights.len(), 3, "whole-word matches skip alphaPin");

        // Navigate forward & backward; verify active vs passive semantic token classes.
        assert!(session.run(&find_next()));
        let state = session.state();
        let active_sel = (state.selection().from(), state.selection().to());
        assert_eq!(active_sel, (highlights[0].from, highlights[0].to));

        let decos = get_search_state(&state).expect("search state").deco.clone();
        let classes: Vec<String> = decos
            .find(None, None)
            .into_iter()
            .filter_map(|deco| match &deco.kind {
                DecorationKind::Inline { attrs, .. } => {
                    attrs.get("class").and_then(|v| v.as_str()).map(str::to_owned)
                }
                _ => None,
            })
            .collect();
        assert_eq!(classes.len(), 3);
        assert!(
            classes
                .iter()
                .any(|c| c.contains("bg-(--accent-soft)") && c.contains("text-(--accent-ink)")),
            "active match uses accent-soft + accent-ink semantic tokens: {classes:?}"
        );
        assert_eq!(
            classes
                .iter()
                .filter(|c| c.contains("bg-(--warning-soft)"))
                .count(),
            2,
            "passive matches use warning-soft semantic token: {classes:?}"
        );

        assert!(session.run(&find_next()));
        assert_eq!(
            (session.state().selection().from(), session.state().selection().to()),
            (highlights[1].from, highlights[1].to)
        );
        assert!(session.run(&find_prev()));
        assert_eq!(
            (session.state().selection().from(), session.state().selection().to()),
            (highlights[0].from, highlights[0].to)
        );

        // Case-sensitive narrows `"alpha"` from 3 matches to the 2 lowercase ones (skipping `"Alpha"`).
        assert!(session.run(&set_search_state_command(
            query.clone().case_sensitive(true),
            None
        )));
        assert_eq!(get_match_highlights(&session.state()).len(), 2);

        // Restore case-insensitive, replace_all in one step, verify Checklist Item & Linked Task Card intact.
        assert!(session.run(&set_search_state_command(query, None)));
        assert!(session.run(&replace_all()));
        let after_replace = doc_markdown(&session);
        assert_eq!(
            after_replace,
            "beta one\n\n- [x] beta checklist\n\n@task(9)\n\nalphaPin two beta"
        );

        // A single undo reverts all 3 replaced occurrences.
        assert!(session.run(&command(undo)));
        assert_eq!(doc_markdown(&session), body);
    }
}
