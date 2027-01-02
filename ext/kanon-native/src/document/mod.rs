//! The Document rich-text editor kernel backing [`canvas::DocumentCanvas`]:
//! extension manager, Markdown/archive codec, find/replace, block insert menu,
//! templates, and heading reveal helpers.

mod blocks;
pub mod canvas;
mod find;
mod insert;
pub(crate) mod kanon;
mod keymap;
pub(crate) mod templates;

use std::sync::{Arc, LazyLock};

use nsh_base::rich_editor::{
    extensions::{
        extension::{Extension, ExtensionManager},
        kit::{details_kit, starter_kit_extensions, table_kit},
        search::{SearchOptions, search},
        suggestion::{SuggestionOptions, mention_node, suggestion},
    },
    formats::{DocFormat, MarkdownFormat, PlainTextFormat},
    model::{Attrs, Node},
    state::{
        Decoration, DecorationSet, EditorState, EditorStateConfig, Plugin, PluginKey, PluginSpec,
    },
    view::{EditorSession, NodeViews},
};

pub(crate) const SLASH_KEY: &str = "slash";
/// The `@` inline-mention suggestion's plugin key.
pub(crate) const MENTION_KEY: &str = "mention";
/// Semantic token highlight classes for in-Document find/replace matches.
pub(crate) const SEARCH_MATCH_CLASS: &str = "bg-(--warning-soft) rounded-sm";
pub(crate) const SEARCH_ACTIVE_MATCH_CLASS: &str =
    "bg-(--accent-soft) text-(--accent-ink) rounded-sm";
pub(crate) use kanon::{ASSET_NODE, CALLOUT_NODE, CARD_NODE, MATH_NODE};

/// Resolved local asset metadata (and optional `data:` URI for images) used
/// when exporting a Document to standalone HTML.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedExportAsset {
    pub(crate) file_name: String,
    pub(crate) byte_size: u64,
    pub(crate) data_uri: Option<String>,
}

/// Formats a byte count into a concise human-readable label.
pub(crate) fn format_byte_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

static MARKDOWN: LazyLock<MarkdownFormat> = LazyLock::new(MarkdownFormat::default);

/// Kanon's editor kernel: the starter kit (headings, lists, local
/// Checklist Items, marks, history, Markdown shortcuts) plus tables, the
/// `/` block-insertion suggestion, the Linked Task Card node and the `@`
/// inline-mention suggestion.
///
/// When `reading` is `true`, `"render"` is stripped from `taskItem`'s spec
/// metadata so `RichEditor` does not emit its disabled built-in checkbox
/// alongside `CanvasReadingTaskItem`'s interactive reading checkbox.
fn build_extensions(reading: bool) -> ExtensionManager {
    let extensions = vec![
        Extension::new("starterKit").add_extensions(move |_| {
            starter_kit_extensions()
                .into_iter()
                .map(|(name, ext)| {
                    if name == "blockquote" {
                        // Markdown represents an empty quote as a block with no children.
                        let mut spec = ext.node_spec().expect("blockquote node spec");
                        spec.content = Some("block*".into());
                        ext.with_node_spec(move |_| spec.clone())
                    } else if name == "image" {
                        // Keep inline images and linked image badges inside paragraphs.
                        ext.configure(serde_json::json!({ "inline": true }))
                    } else if reading && name == "taskItem" {
                        // Reading mode renders interactive checkboxes via CanvasReadingTaskItem.
                        // Removing `extra.render` prevents RichEditor 0.12 from rendering a
                        // second disabled checkbox beside the custom NodeView.
                        let mut spec = ext.node_spec().expect("taskItem node spec");
                        spec.extra.remove("render");
                        ext.with_node_spec(move |_| spec.clone())
                    } else {
                        ext
                    }
                })
                .collect()
        }),
        table_kit(),
        details_kit(),
        Extension::node(kanon::CARD_NODE, |_| kanon::card_spec()),
        Extension::node(kanon::ASSET_NODE, |_| kanon::asset_card_spec()),
        Extension::node(kanon::CALLOUT_NODE, |_| kanon::callout_spec()),
        Extension::node(kanon::MATH_NODE, |_| kanon::math_block_spec()),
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
                mention.capture_keys = ["ArrowUp", "ArrowDown", "Enter"].map(str::to_owned).into();
                vec![suggestion(mention)]
            }),
        Extension::new("kanonSearch").add_plugins(|_| {
            let mut options = SearchOptions::default();
            options.match_class = Some(SEARCH_MATCH_CLASS.into());
            options.active_match_class = Some(SEARCH_ACTIVE_MATCH_CLASS.into());
            vec![search(options)]
        }),
        Extension::new("kanonRichMarks").add_plugins(|_| vec![rich_marks_plugin()]),
    ];
    ExtensionManager::with_core(extensions).expect("the kanon editor extensions build")
}

struct RichMarksPlugin;

fn rich_marks_decorations(state: &EditorState) -> DecorationSet {
    let mut decorations = Vec::new();
    state
        .doc()
        .descendants(&mut |node: &Node, pos: usize, _, _| {
            if !node.is_text() {
                return true;
            }
            let mut fg: Option<&str> = None;
            let mut bg: Option<&str> = None;
            let mut hl: Option<&str> = None;
            for mark in node.marks() {
                match mark.ty().name() {
                    "textStyle" => {
                        if let Some(c) = mark
                            .attrs()
                            .get("color")
                            .and_then(serde_json::Value::as_str)
                            .and_then(kanon::safe_hex_color)
                        {
                            fg = Some(c);
                        }
                        if let Some(b) = mark
                            .attrs()
                            .get("backgroundColor")
                            .and_then(serde_json::Value::as_str)
                            .and_then(kanon::safe_hex_color)
                        {
                            bg = Some(b);
                        }
                    }
                    "highlight" => {
                        if let Some(c) = mark
                            .attrs()
                            .get("color")
                            .and_then(serde_json::Value::as_str)
                            .and_then(kanon::safe_hex_color)
                        {
                            hl = Some(c);
                        }
                    }
                    _ => {}
                }
            }
            let mut decls = Vec::new();
            if let Some(c) = fg {
                decls.push(format!("color: {c}"));
            }
            if let Some(b) = hl.or(bg) {
                decls.push(format!("background-color: {b}"));
            }
            if !decls.is_empty() {
                let mut attrs = Attrs::new();
                attrs.insert("style".to_owned(), serde_json::json!(decls.join("; ")));
                decorations.push(Decoration::inline(pos, pos + node.node_size(), attrs));
            }
            true
        });
    DecorationSet::create(state.doc(), decorations)
}

impl PluginSpec for RichMarksPlugin {
    fn key(&self) -> PluginKey {
        PluginKey::new("kanonRichMarks")
    }

    fn decorations(&self, state: &EditorState) -> Option<DecorationSet> {
        Some(rich_marks_decorations(state))
    }
}

fn rich_marks_plugin() -> Plugin {
    Arc::new(RichMarksPlugin)
}

/// An editing session over the committed markdown body. `node_views` lets
/// the caller take over the rendering of chosen node types (both modes
/// render Linked Task Cards).
pub(crate) fn build_session(body: &str, node_views: NodeViews) -> EditorSession {
    build_session_with_mode(body, node_views, false)
}

/// A reading-mode session over the committed markdown body that omits
/// `taskItem`'s built-in `extra.render = "task"` flag so only
/// `CanvasReadingTaskItem`'s interactive checkbox renders.
pub(crate) fn build_reading_session(body: &str, node_views: NodeViews) -> EditorSession {
    build_session_with_mode(body, node_views, true)
}

fn build_session_with_mode(body: &str, node_views: NodeViews, reading: bool) -> EditorSession {
    let manager = build_extensions(reading);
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

/// Escapes untrusted text for safe inclusion in HTML content and double-quoted attributes.
pub(crate) fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(super) fn safe_url(raw: &str, allow_mailto: bool) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with("//") {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || (allow_mailto && lower.starts_with("mailto:"))
        || trimmed.starts_with('#')
        || trimmed.starts_with('/')
    {
        Some(trimmed)
    } else {
        None
    }
}

/// Renders a Document's Markdown archive body to safe HTML, resolving both
/// Linked Task Cards and local `document_assets` images/attachment cards.
pub(crate) fn render_markdown_body_html_with_assets(
    body: &str,
    resolve_task: &dyn Fn(i64) -> Option<(String, bool)>,
    resolve_asset: &dyn Fn(i64) -> Option<ResolvedExportAsset>,
) -> String {
    let manager = build_extensions(false);
    let schema = manager.schema().clone();
    let doc = MARKDOWN.parse(&schema, body).unwrap_or_else(|err| {
        log::warn!("Cannot parse document Markdown for HTML export; falling back to text: {err}");
        PlainTextFormat::default()
            .parse(&schema, body)
            .expect("the editor schema supports paragraphs of plain text")
    });
    let doc = kanon::materialize_markers(&schema, &doc);
    let mut out = String::new();
    render_children(&doc, resolve_task, resolve_asset, &mut out);
    out
}

fn render_children(
    node: &Node,
    resolve_task: &dyn Fn(i64) -> Option<(String, bool)>,
    resolve_asset: &dyn Fn(i64) -> Option<ResolvedExportAsset>,
    out: &mut String,
) {
    for child in node.content().iter() {
        render_export_node(child, resolve_task, resolve_asset, out);
    }
}

fn align_style_attr(node: &Node) -> &'static str {
    match node.attrs().get("textAlign").and_then(|v| v.as_str()) {
        Some("left") => " style=\"text-align:left\"",
        Some("center") => " style=\"text-align:center\"",
        Some("right") => " style=\"text-align:right\"",
        Some("justify") => " style=\"text-align:justify\"",
        _ => "",
    }
}

fn render_export_node(
    node: &Node,
    resolve_task: &dyn Fn(i64) -> Option<(String, bool)>,
    resolve_asset: &dyn Fn(i64) -> Option<ResolvedExportAsset>,
    out: &mut String,
) {
    if let Some(text) = node.text() {
        let mut rendered = escape_html(text);
        for mark in node.marks().iter().rev() {
            let (open, close): (std::borrow::Cow<'static, str>, &'static str) =
                match mark.ty().name() {
                    "bold" => ("<strong>".into(), "</strong>"),
                    "italic" => ("<em>".into(), "</em>"),
                    "underline" => ("<u>".into(), "</u>"),
                    "strike" => ("<del>".into(), "</del>"),
                    "code" => ("<code>".into(), "</code>"),
                    "highlight" => match mark
                        .attrs()
                        .get("color")
                        .and_then(|v| v.as_str())
                        .and_then(kanon::safe_hex_color)
                    {
                        Some(color) => (
                            format!("<mark style=\"background-color:{color}\">").into(),
                            "</mark>",
                        ),
                        None => ("<mark>".into(), "</mark>"),
                    },
                    "textStyle" => {
                        let mut decls = Vec::new();
                        if let Some(c) = mark
                            .attrs()
                            .get("color")
                            .and_then(|v| v.as_str())
                            .and_then(kanon::safe_hex_color)
                        {
                            decls.push(format!("color:{c}"));
                        }
                        if let Some(bg) = mark
                            .attrs()
                            .get("backgroundColor")
                            .and_then(|v| v.as_str())
                            .and_then(kanon::safe_hex_color)
                        {
                            decls.push(format!("background-color:{bg}"));
                        }
                        if decls.is_empty() {
                            ("".into(), "")
                        } else {
                            (
                                format!("<span style=\"{}\">", decls.join(";")).into(),
                                "</span>",
                            )
                        }
                    }
                    "subscript" => ("<sub>".into(), "</sub>"),
                    "superscript" => ("<sup>".into(), "</sup>"),
                    "link" => {
                        let href = mark
                            .attrs()
                            .get("href")
                            .and_then(|v| v.as_str())
                            .and_then(|url| safe_url(url, true));
                        let title = mark
                            .attrs()
                            .get("title")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty());
                        match href {
                            Some(url) => {
                                let mut tag = format!(
                                    "<a href=\"{}\" rel=\"noopener noreferrer\"",
                                    escape_html(url)
                                );
                                if let Some(t) = title {
                                    tag.push_str(&format!(" title=\"{}\"", escape_html(t)));
                                }
                                tag.push('>');
                                (tag.into(), "</a>")
                            }
                            None => ("".into(), ""),
                        }
                    }
                    _ => ("".into(), ""),
                };
            if !open.is_empty() {
                rendered = format!("{open}{rendered}{close}");
            }
        }
        out.push_str(&rendered);
        return;
    }

    match node.ty().name() {
        "paragraph" => {
            out.push_str(&format!("<p{}>", align_style_attr(node)));
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</p>\n");
        }
        "heading" => {
            let level = node
                .attrs()
                .get("level")
                .and_then(|v| v.as_u64())
                .unwrap_or(1)
                .clamp(1, 6);
            out.push_str(&format!("<h{level}{}>", align_style_attr(node)));
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str(&format!("</h{level}>\n"));
        }
        "blockquote" => {
            out.push_str("<blockquote>\n");
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</blockquote>\n");
        }
        kanon::CALLOUT_NODE => {
            let tone = node
                .attrs()
                .get("tone")
                .and_then(|v| v.as_str())
                .filter(|t| kanon::CALLOUT_TONES.contains(t))
                .unwrap_or("info");
            let icon = node
                .attrs()
                .get("icon")
                .and_then(|v| v.as_str())
                .unwrap_or("💡");
            out.push_str(&format!(
                "<div class=\"kanon-callout kanon-callout-{tone}\"><span class=\"callout-icon\">{}</span><div class=\"callout-body\">\n",
                escape_html(icon)
            ));
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</div></div>\n");
        }
        "codeBlock" => {
            let lang = node
                .attrs()
                .get("language")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty());
            match lang {
                Some(l) => out.push_str(&format!(
                    "<pre><code class=\"language-{}\">",
                    escape_html(l)
                )),
                None => out.push_str("<pre><code>"),
            }
            out.push_str(&escape_html(&node.text_content()));
            out.push_str("</code></pre>\n");
        }
        "horizontalRule" => out.push_str("<hr>\n"),
        "hardBreak" => out.push_str("<br>\n"),
        "bulletList" => {
            out.push_str("<ul>\n");
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</ul>\n");
        }
        "orderedList" => {
            let start = node
                .attrs()
                .get("start")
                .and_then(|v| v.as_u64())
                .unwrap_or(1);
            if start > 1 {
                out.push_str(&format!("<ol start=\"{start}\">\n"));
            } else {
                out.push_str("<ol>\n");
            }
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</ol>\n");
        }
        "listItem" => {
            out.push_str("<li>");
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</li>\n");
        }
        "taskList" => {
            out.push_str("<ul class=\"task-list\">\n");
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</ul>\n");
        }
        "taskItem" => {
            let checked = node
                .attrs()
                .get("checked")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let checked_attr = if checked { " checked" } else { "" };
            let cls = if checked {
                "task-item is-done"
            } else {
                "task-item"
            };
            out.push_str(&format!(
                "<li class=\"{cls}\"><input type=\"checkbox\" disabled{checked_attr}> "
            ));
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</li>\n");
        }
        "table" => {
            out.push_str("<table>\n");
            let mut in_tbody = false;
            for (idx, row) in node.content().iter().enumerate() {
                let has_header = row
                    .content()
                    .iter()
                    .any(|cell| cell.ty().name() == "tableHeader");
                if idx == 0 && has_header {
                    out.push_str("<thead>\n");
                    render_export_node(row, resolve_task, resolve_asset, out);
                    out.push_str("</thead>\n");
                } else {
                    if !in_tbody {
                        out.push_str("<tbody>\n");
                        in_tbody = true;
                    }
                    render_export_node(row, resolve_task, resolve_asset, out);
                }
            }
            if in_tbody {
                out.push_str("</tbody>\n");
            }
            out.push_str("</table>\n");
        }
        "tableRow" => {
            out.push_str("<tr>");
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</tr>\n");
        }
        "tableHeader" | "tableCell" => {
            let tag = if node.ty().name() == "tableHeader" {
                "th"
            } else {
                "td"
            };
            let colspan = node
                .attrs()
                .get("colspan")
                .and_then(|v| v.as_u64())
                .unwrap_or(1);
            let rowspan = node
                .attrs()
                .get("rowspan")
                .and_then(|v| v.as_u64())
                .unwrap_or(1);
            out.push_str(&format!("<{tag}"));
            if colspan > 1 {
                out.push_str(&format!(" colspan=\"{colspan}\""));
            }
            if rowspan > 1 {
                out.push_str(&format!(" rowspan=\"{rowspan}\""));
            }
            out.push('>');
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str(&format!("</{tag}>"));
        }
        "details" => {
            let open = node
                .attrs()
                .get("open")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            out.push_str(if open {
                "<details open>\n"
            } else {
                "<details>\n"
            });
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</details>\n");
        }
        "detailsSummary" => {
            out.push_str("<summary>");
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</summary>\n");
        }
        "detailsContent" => {
            out.push_str("<div class=\"details-content\">\n");
            render_children(node, resolve_task, resolve_asset, out);
            out.push_str("</div>\n");
        }
        "image" => {
            let raw_src = node.attrs().get("src").and_then(|v| v.as_str());
            let resolved_src = raw_src.and_then(|url| {
                if let Some(asset_id) = crate::domain::parse_asset_url(url) {
                    resolve_asset(asset_id).and_then(|a| a.data_uri)
                } else {
                    safe_url(url, false).map(str::to_owned)
                }
            });
            if let Some(src) = resolved_src {
                let alt = node
                    .attrs()
                    .get("alt")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let title = node
                    .attrs()
                    .get("title")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty());
                out.push_str(&format!(
                    "<img src=\"{}\" alt=\"{}\"",
                    escape_html(&src),
                    escape_html(alt)
                ));
                if let Some(t) = title {
                    out.push_str(&format!(" title=\"{}\"", escape_html(t)));
                }
                out.push('>');
            }
        }
        kanon::ASSET_NODE => {
            let asset_id = node
                .attrs()
                .get("assetId")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            match resolve_asset(asset_id) {
                Some(asset) => out.push_str(&format!(
                    "<div class=\"kanon-asset\">📎 <span>{}</span> <span class=\"asset-size\">{}</span></div>\n",
                    escape_html(&asset.file_name),
                    escape_html(&format_byte_size(asset.byte_size))
                )),
                None => out.push_str("<div class=\"kanon-asset is-missing\">附件已移除</div>\n"),
            }
        }
        kanon::MATH_NODE => {
            let tex = node
                .attrs()
                .get("tex")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            out.push_str(&format!(
                "<div class=\"kanon-math\"><code>$${}$$</code></div>\n",
                escape_html(tex)
            ));
        }
        kanon::CARD_NODE => {
            let task_id = node
                .attrs()
                .get("taskId")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            match resolve_task(task_id) {
                Some((title, done)) => {
                    let cls = if done {
                        "kanon-task-card is-done"
                    } else {
                        "kanon-task-card"
                    };
                    let checked = if done { " checked" } else { "" };
                    out.push_str(&format!(
                        "<div class=\"{cls}\"><input type=\"checkbox\" disabled{checked}> <span>{}</span></div>\n",
                        escape_html(&title)
                    ));
                }
                None => {
                    out.push_str(
                        "<div class=\"kanon-task-card is-missing\">关联任务已移除</div>\n",
                    );
                }
            }
        }
        kanon::MENTION_NODE => {
            let label = node
                .attrs()
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            out.push_str(&format!(
                "<span class=\"kanon-mention\">@{}</span>",
                escape_html(label)
            ));
        }
        _ => render_children(node, resolve_task, resolve_asset, out),
    }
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
        assert!(
            has_node(doc, "orderedList"),
            "ordered lists parse into nodes"
        );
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
                DecorationKind::Inline { attrs, .. } => attrs
                    .get("class")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned),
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
            (
                session.state().selection().from(),
                session.state().selection().to()
            ),
            (highlights[1].from, highlights[1].to)
        );
        assert!(session.run(&find_prev()));
        assert_eq!(
            (
                session.state().selection().from(),
                session.state().selection().to()
            ),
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

    #[test]
    fn inline_and_linked_images_stay_inside_paragraphs_and_round_trip() {
        let body = "前置 ![示例图标](https://example.com/icon.png) 中间 [![徽章](https://example.com/badge.svg)](https://example.com/docs) 后置";
        let session = build_session(body, NodeViews::new());
        let state = session.state();
        let doc = state.doc();
        assert_eq!(
            doc.child_count(),
            1,
            "inline and linked images must not split the paragraph"
        );
        let para = doc.child(0);
        assert_eq!(para.ty().name(), "paragraph");
        let images: Vec<_> = para
            .content()
            .iter()
            .filter(|n| n.ty().name() == "image")
            .collect();
        assert_eq!(images.len(), 2, "both images parse as inline image nodes");
        assert!(
            images[0].marks().is_empty(),
            "plain inline image has no link mark"
        );
        assert_eq!(
            images[1]
                .marks()
                .iter()
                .find(|m| m.ty().name() == "link")
                .and_then(|m| m.attrs().get("href"))
                .and_then(|v| v.as_str()),
            Some("https://example.com/docs"),
            "linked inline image preserves its enclosing link mark"
        );
        let markdown = doc_markdown(&session);
        assert_eq!(markdown, body);
        let reopened = build_session(&markdown, NodeViews::new());
        assert_eq!(doc_markdown(&reopened), body);
    }

    #[test]
    fn details_blocks_parse_and_round_trip_losslessly() {
        let body = "<details>\n<summary>折叠标题</summary>\n\n内部正文\n\n</details>\n\n<details open>\n<summary>展开标题</summary>\n\n- 项一\n- 项二\n\n</details>";
        let session = build_session(body, NodeViews::new());
        let state = session.state();
        let doc = state.doc();
        assert_eq!(doc.child_count(), 2, "two details blocks parse as nodes");
        for (idx, expected_open, expected_summary) in
            [(0, false, "折叠标题"), (1, true, "展开标题")]
        {
            let block = doc.child(idx);
            assert_eq!(block.ty().name(), "details");
            assert_eq!(
                block.attrs().get("open").and_then(|v| v.as_bool()),
                Some(expected_open)
            );
            assert_eq!(block.child(0).ty().name(), "detailsSummary");
            assert_eq!(block.child(0).text_content(), expected_summary);
            assert_eq!(block.child(1).ty().name(), "detailsContent");
        }
        assert!(
            MARKDOWN.losses(doc).is_empty(),
            "details blocks serialize without loss"
        );
        let markdown = doc_markdown(&session);
        assert_eq!(markdown, body);
        let reopened = build_session(&markdown, NodeViews::new());
        assert_eq!(doc_markdown(&reopened), body);
    }

    #[test]
    fn cjk_text_adjacent_to_punctuation_with_inline_marks_round_trips() {
        for (body, mark_name, expected_marked) in [
            ("**注意：**请看", "bold", "注意："),
            ("这是*「重点」*吗", "italic", "「重点」"),
            ("~~删除：~~了", "strike", "删除："),
        ] {
            let session = build_session(body, NodeViews::new());
            let state = session.state();
            let marked = |doc: &Node| -> Vec<String> {
                doc.child(0)
                    .content()
                    .iter()
                    .filter(|n| n.marks().iter().any(|m| m.ty().name() == mark_name))
                    .filter_map(|n| n.text().map(str::to_owned))
                    .collect()
            };
            assert_eq!(marked(state.doc()), vec![expected_marked], "{body}");
            let markdown = doc_markdown(&session);
            let reopened = build_session(&markdown, NodeViews::new());
            let reopened_state = reopened.state();
            assert_eq!(
                state.doc().to_json(),
                reopened_state.doc().to_json(),
                "{body} round-trips to an identical document (serialized as {markdown:?})"
            );
            assert_eq!(
                marked(reopened_state.doc()),
                vec![expected_marked],
                "{body}"
            );
            assert_eq!(
                doc_markdown(&reopened),
                markdown,
                "{body} serialization is idempotent"
            );
        }
    }

    #[test]
    fn single_tilde_stays_literal_while_double_tilde_is_strikethrough() {
        let body = "范围 ~约数~ 与 1~3天，而 ~~删除内容~~ 是删除线";
        let session = build_session(body, NodeViews::new());
        let state = session.state();
        let split_strike = |doc: &Node| -> (Vec<String>, String) {
            let para = doc.child(0);
            let struck = para
                .content()
                .iter()
                .filter(|n| n.marks().iter().any(|m| m.ty().name() == "strike"))
                .filter_map(|n| n.text().map(str::to_owned))
                .collect();
            let plain = para
                .content()
                .iter()
                .filter(|n| n.marks().iter().all(|m| m.ty().name() != "strike"))
                .filter_map(|n| n.text())
                .collect();
            (struck, plain)
        };
        let (struck, plain) = split_strike(state.doc());
        assert_eq!(struck, vec!["删除内容"]);
        assert!(
            plain.contains("~约数~") && plain.contains("1~3天"),
            "single tildes remain literal text: {plain:?}"
        );
        let markdown = doc_markdown(&session);
        let reopened = build_session(&markdown, NodeViews::new());
        let reopened_state = reopened.state();
        assert_eq!(
            state.doc().to_json(),
            reopened_state.doc().to_json(),
            "tilde semantics round-trip to an identical document (serialized as {markdown:?})"
        );
        assert_eq!(split_strike(reopened_state.doc()), (struck, plain));
        assert_eq!(
            doc_markdown(&reopened),
            markdown,
            "tilde serialization is idempotent"
        );
    }

    #[test]
    fn rich_marks_plugin_emits_inline_color_and_highlight_decorations() {
        let body = "测试 @s{hl=#fef08a}(高亮) 和 @s{c=#2563eb}(蓝字)";
        let session = build_reading_session(body, NodeViews::new());
        let state = session.state();
        let deco = rich_marks_decorations(&state);
        let found = deco.find(None, None);
        let styles: Vec<String> = found
            .iter()
            .filter_map(|d| match &d.kind {
                nsh_base::rich_editor::state::DecorationKind::Inline { attrs, .. } => attrs
                    .get("style")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                _ => None,
            })
            .collect();
        assert!(
            styles
                .iter()
                .any(|s| s.contains("background-color: #fef08a")),
            "expected highlight decoration, got {styles:?}"
        );
        assert!(
            styles.iter().any(|s| s.contains("color: #2563eb")),
            "expected text color decoration, got {styles:?}"
        );
    }

    #[test]
    fn reading_session_omits_builtin_task_render_while_editing_keeps_it() {
        let body = "- [x] 已完成\n- [ ] 待完成";
        let reading = build_reading_session(body, NodeViews::new());
        let reading_state = reading.state();
        let reading_task_item = reading_state
            .schema()
            .node_type("taskItem")
            .expect("taskItem node type in reading schema");
        assert_eq!(
            reading_task_item.spec().extra.get("render"),
            None,
            "reading schema must omit extra.render so RichEditor skips its disabled built-in checkbox"
        );
        assert_eq!(
            doc_markdown(&reading),
            body,
            "reading session preserves checklist Markdown serialization"
        );

        let editing = build_session(body, NodeViews::new());
        let editing_state = editing.state();
        let editing_task_item = editing_state
            .schema()
            .node_type("taskItem")
            .expect("taskItem node type in editing schema");
        assert_eq!(
            editing_task_item
                .spec()
                .extra
                .get("render")
                .and_then(|v| v.as_str()),
            Some("task"),
            "editing schema keeps extra.render = \"task\" for RichEditor's editable checkbox"
        );
    }
}
