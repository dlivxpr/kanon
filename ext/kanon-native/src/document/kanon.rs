//! The Kanon archive codec for editor-only constructs: Linked Task Cards,
//! Attachment Cards, Callout blocks, inline `@` mentions, non-CommonMark
//! inline marks (`underline`, `highlight`, `subscript`, `superscript`,
//! `textStyle`), and block `textAlign` survive the committed Markdown body
//! as text markers (domain-owned formats, see [`crate::domain`]). Parsing
//! swaps markers back into rich editor nodes/marks; serializing swaps them
//! back before the Markdown writer runs, leaving plain Markdown bodies
//! byte-for-byte unchanged.

use nsh_base::rich_editor::model::{Attrs, Fragment, Mark, Node, NodeSpec, Schema};
use serde_json::{Value, json};

use crate::domain::{
    asset_card_marker, mention_marker, parse_asset_card_marker, parse_mention_marker,
    parse_task_card_marker, task_card_marker,
};

/// The Linked Task Card block node (`group: "block"`, an atom carrying
/// the referenced Task's id).
pub(crate) const CARD_NODE: &str = "taskCard";

/// The local Attachment Card block node (`group: "block"`, an atom carrying
/// the referenced `document_assets` row id).
pub(crate) const ASSET_NODE: &str = "assetCard";

/// The Callout block node (`group: "block"`, editable `block+` content with
/// `tone` and `icon` attrs).
pub(crate) const CALLOUT_NODE: &str = "callout";

/// The LaTeX display math block node (`group: "block"`, atom carrying `tex`).
/// Serializes as a fenced `math` code block for 100% lossless Markdown round-trip.
pub(crate) const MATH_NODE: &str = "mathBlock";

/// The inline `@` mention node (the stock tiptap mention).
pub(crate) const MENTION_NODE: &str = "mention";

/// Allowed Callout tones for styling, persistence, and HTML export.
pub(crate) const CALLOUT_TONES: [&str; 5] = ["info", "tip", "warning", "danger", "note"];

/// The block node spec of a Linked Task Card.
pub(crate) fn card_spec() -> NodeSpec {
    let mut spec = NodeSpec::default();
    spec.group = Some("block".into());
    spec.atom = true;
    spec.attrs = vec![("taskId".into(), Default::default())];
    spec
}

/// The block node spec of a local Attachment Card.
pub(crate) fn asset_card_spec() -> NodeSpec {
    let mut spec = NodeSpec::default();
    spec.group = Some("block".into());
    spec.atom = true;
    spec.attrs = vec![("assetId".into(), Default::default())];
    spec
}

/// The block node spec of a Callout container.
pub(crate) fn callout_spec() -> NodeSpec {
    let mut spec = NodeSpec::default();
    spec.group = Some("block".into());
    spec.content = Some("block+".into());
    let mut tone_attr = nsh_base::rich_editor::model::AttrSpec::default();
    tone_attr.default = Some(json!("info"));
    let mut icon_attr = nsh_base::rich_editor::model::AttrSpec::default();
    icon_attr.default = Some(json!("💡"));
    spec.attrs = vec![("tone".into(), tone_attr), ("icon".into(), icon_attr)];
    spec
}

/// The block node spec of a LaTeX display math formula block.
pub(crate) fn math_block_spec() -> NodeSpec {
    let mut spec = NodeSpec::default();
    spec.group = Some("block".into());
    spec.atom = true;
    let mut tex_attr = nsh_base::rich_editor::model::AttrSpec::default();
    tex_attr.default = Some(json!(""));
    spec.attrs = vec![("tex".into(), tex_attr)];
    spec
}

/// Validates a hex CSS color string (`#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`).
pub(crate) fn safe_hex_color(raw: &str) -> Option<&str> {
    let s = raw.trim();
    let hex = s.strip_prefix('#')?;
    if matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(s)
    } else {
        None
    }
}

fn is_valid_tone(tone: &str) -> bool {
    CALLOUT_TONES.contains(&tone)
}

fn is_valid_align(align: &str) -> bool {
    matches!(align, "left" | "center" | "right" | "justify")
}

fn parse_callout_header(text: &str) -> Option<(&str, &str)> {
    let inner = text.trim().strip_prefix("[!callout:")?.strip_suffix(']')?;
    let (tone, icon) = inner.split_once(':')?;
    if is_valid_tone(tone) && !icon.trim().is_empty() {
        Some((tone, icon.trim()))
    } else {
        None
    }
}

fn parse_callout_header_line(
    schema: &Schema,
    first: &Node,
) -> Option<(&'static str, String, Option<Node>)> {
    let raw = first.text_content();
    if let Some((tone, icon)) = parse_callout_header(&raw) {
        let static_tone = CALLOUT_TONES.into_iter().find(|t| *t == tone)?;
        return Some((static_tone, icon.to_owned(), None));
    }
    let first_child = first.content().first_child()?;
    if let Some(text) = first_child.text() {
        if let Some((header_line, rest_text)) = text.split_once('\n')
            && let Some((tone, icon)) = parse_callout_header(header_line)
        {
            let static_tone = CALLOUT_TONES.into_iter().find(|t| *t == tone)?;
            let mut inlines = Vec::new();
            if !rest_text.is_empty() {
                inlines.push(schema.text(rest_text, first_child.marks().to_vec()));
            }
            for i in 1..first.child_count() {
                inlines.push(first.child(i).clone());
            }
            let body_p = first
                .ty()
                .create(None, Fragment::from(inlines), first.marks().to_vec())
                .ok()?;
            return Some((static_tone, icon.to_owned(), Some(body_p)));
        }
        if first.child_count() >= 2
            && first.child(1).ty().name() == "hardBreak"
            && let Some((tone, icon)) = parse_callout_header(text)
        {
            let static_tone = CALLOUT_TONES.into_iter().find(|t| *t == tone)?;
            let mut inlines = Vec::new();
            for i in 2..first.child_count() {
                inlines.push(first.child(i).clone());
            }
            let body_p = first
                .ty()
                .create(None, Fragment::from(inlines), first.marks().to_vec())
                .ok()?;
            return Some((static_tone, icon.to_owned(), Some(body_p)));
        }
    }
    None
}

fn parse_align_prefix(text: &str) -> Option<(&'static str, usize)> {
    let rest = text.strip_prefix("@align{")?;
    let close = rest.find('}')?;
    let raw = &rest[..close];
    let align = match raw {
        "left" => "left",
        "center" => "center",
        "right" => "right",
        "justify" => "justify",
        _ => return None,
    };
    let after = &rest[close + 1..];
    let extra = if after.starts_with(' ') { 1 } else { 0 };
    Some((align, "@align{".len() + close + 1 + extra))
}

fn is_extra_mark(name: &str) -> bool {
    matches!(
        name,
        "underline" | "highlight" | "subscript" | "superscript" | "textStyle"
    )
}

fn encode_extra_marks(marks: &[Mark]) -> Option<String> {
    let mut parts = Vec::new();
    for mark in marks {
        match mark.ty().name() {
            "underline" => parts.push("u".to_owned()),
            "subscript" => parts.push("sub".to_owned()),
            "superscript" => parts.push("sup".to_owned()),
            "highlight" => {
                if let Some(c) = mark
                    .attrs()
                    .get("color")
                    .and_then(Value::as_str)
                    .and_then(safe_hex_color)
                {
                    parts.push(format!("hl={c}"));
                } else {
                    parts.push("hl".to_owned());
                }
            }
            "textStyle" => {
                if let Some(c) = mark
                    .attrs()
                    .get("color")
                    .and_then(Value::as_str)
                    .and_then(safe_hex_color)
                {
                    parts.push(format!("c={c}"));
                }
                if let Some(bg) = mark
                    .attrs()
                    .get("backgroundColor")
                    .and_then(Value::as_str)
                    .and_then(safe_hex_color)
                {
                    parts.push(format!("bg={bg}"));
                }
            }
            _ => {}
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(";"))
    }
}

fn decode_extra_marks(schema: &Schema, spec: &str) -> Vec<Mark> {
    let mut marks = Vec::new();
    let mut text_style_attrs = Attrs::new();
    for part in spec.split(';') {
        if part == "u" {
            if let Some(m) = schema
                .mark_type("underline")
                .and_then(|ty| ty.create(None).ok())
            {
                marks.push(m);
            }
        } else if part == "sub" {
            if let Some(m) = schema
                .mark_type("subscript")
                .and_then(|ty| ty.create(None).ok())
            {
                marks.push(m);
            }
        } else if part == "sup" {
            if let Some(m) = schema
                .mark_type("superscript")
                .and_then(|ty| ty.create(None).ok())
            {
                marks.push(m);
            }
        } else if part == "hl" {
            if let Some(m) = schema
                .mark_type("highlight")
                .and_then(|ty| ty.create(None).ok())
            {
                marks.push(m);
            }
        } else if let Some(val) = part.strip_prefix("hl=") {
            if let Some(color) = safe_hex_color(val)
                && let Some(ty) = schema.mark_type("highlight")
                && let Ok(m) = ty.create(Some(
                    [("color".to_owned(), json!(color))].into_iter().collect(),
                ))
            {
                marks.push(m);
            }
        } else if let Some(val) = part.strip_prefix("c=") {
            if let Some(color) = safe_hex_color(val) {
                text_style_attrs.insert("color".to_owned(), json!(color));
            }
        } else if let Some(val) = part.strip_prefix("bg=")
            && let Some(bg) = safe_hex_color(val)
        {
            text_style_attrs.insert("backgroundColor".to_owned(), json!(bg));
        }
    }
    if !text_style_attrs.is_empty()
        && let Some(m) = schema
            .mark_type("textStyle")
            .and_then(|ty| ty.create(Some(text_style_attrs)).ok())
    {
        marks.push(m);
    }
    marks
}

fn escape_marker_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\\' || ch == ')' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn parse_styled_run(text: &str) -> Option<(&str, String, usize)> {
    let rest = text.strip_prefix("@s{")?;
    let close_brace = rest.find('}')?;
    let spec = &rest[..close_brace];
    if spec.is_empty() {
        return None;
    }
    let after = &rest[close_brace + 1..];
    let body = after.strip_prefix('(')?;
    let mut unescaped = String::new();
    let mut chars = body.char_indices();
    let mut end_byte = None;
    while let Some((idx, ch)) = chars.next() {
        if ch == '\\' {
            if let Some((_, next_ch)) = chars.next() {
                unescaped.push(next_ch);
            } else {
                return None;
            }
        } else if ch == ')' {
            end_byte = Some(idx);
            break;
        } else {
            unescaped.push(ch);
        }
    }
    let end = end_byte?;
    let byte_len = "@s{".len() + close_brace + 1 + 1 + end + 1;
    Some((spec, unescaped, byte_len))
}

fn strip_leading_align(schema: &Schema, node: &Node) -> Node {
    let Some(first) = node.content().first_child() else {
        return node.clone();
    };
    let Some(raw) = first.text() else {
        return node.clone();
    };
    let Some((align, consumed)) = parse_align_prefix(raw) else {
        return node.clone();
    };
    let mut children = Vec::with_capacity(node.child_count());
    let remainder = &raw[consumed..];
    if !remainder.is_empty() {
        children.push(schema.text(remainder, first.marks().to_vec()));
    }
    for i in 1..node.child_count() {
        children.push(node.child(i).clone());
    }
    let mut attrs = node.attrs().clone();
    attrs.insert("textAlign".to_owned(), json!(align));
    node.ty()
        .create(Some(attrs), Fragment::from(children), node.marks().to_vec())
        .unwrap_or_else(|_| node.clone())
}

/// Swaps archive markers in the parsed `doc` for editor nodes and marks.
pub(crate) fn materialize_markers(schema: &Schema, doc: &Node) -> Node {
    let children = doc
        .content()
        .iter()
        .map(|child| materialize_node(schema, child, true))
        .collect::<Vec<_>>();
    doc.copy(Fragment::from(children))
}

fn materialize_node(schema: &Schema, node: &Node, top_level: bool) -> Node {
    if node.ty().name() == "codeBlock" {
        if node
            .attrs()
            .get("language")
            .and_then(Value::as_str)
            .is_some_and(|l| l.eq_ignore_ascii_case("math"))
            && let Some(ty) = schema.node_type(MATH_NODE)
        {
            let attrs: Attrs = [("tex".to_owned(), json!(node.text_content()))]
                .into_iter()
                .collect();
            if let Ok(math) = ty.create(Some(attrs), Fragment::empty(), vec![]) {
                return math;
            }
        }
        return node.clone();
    }
    if node.ty().name() == "paragraph" {
        let raw = node.text_content();
        if top_level
            && let Some(task_id) = parse_task_card_marker(&raw)
            && let Some(ty) = schema.node_type(CARD_NODE)
        {
            let attrs: Attrs = [("taskId".to_owned(), json!(task_id))]
                .into_iter()
                .collect();
            if let Ok(card) = ty.create(Some(attrs), Fragment::empty(), vec![]) {
                return card;
            }
        }
        if let Some(asset_id) = parse_asset_card_marker(&raw)
            && let Some(ty) = schema.node_type(ASSET_NODE)
        {
            let attrs: Attrs = [("assetId".to_owned(), json!(asset_id))]
                .into_iter()
                .collect();
            if let Ok(card) = ty.create(Some(attrs), Fragment::empty(), vec![]) {
                return card;
            }
        }
    }
    if node.ty().name() == "blockquote" {
        if let Some(first) = node.content().first_child()
            && first.ty().name() == "paragraph"
            && let Some((tone, icon, first_body)) = parse_callout_header_line(schema, first)
            && let Some(ty) = schema.node_type(CALLOUT_NODE)
        {
            let mut body_children: Vec<Node> = Vec::new();
            if let Some(lead) = first_body {
                body_children.push(materialize_node(schema, &lead, false));
            }
            body_children.extend(
                node.content()
                    .iter()
                    .skip(1)
                    .map(|c| materialize_node(schema, c, false)),
            );
            if body_children.is_empty()
                && let Some(p_ty) = schema.node_type("paragraph")
                && let Ok(empty_p) = p_ty.create(None, Fragment::empty(), vec![])
            {
                body_children.push(empty_p);
            }
            let attrs: Attrs = [
                ("tone".to_owned(), json!(tone)),
                ("icon".to_owned(), json!(icon)),
            ]
            .into_iter()
            .collect();
            if let Ok(callout) = ty.create(Some(attrs), Fragment::from(body_children), vec![]) {
                return callout;
            }
        }
        if node.child_count() == 0 {
            let paragraph = schema
                .node_type("paragraph")
                .expect("the paragraph type")
                .create(None, Fragment::empty(), vec![])
                .expect("an empty paragraph builds");
            return node.copy(Fragment::from(paragraph));
        }
    }
    let aligned_node = if matches!(node.ty().name(), "paragraph" | "heading") {
        strip_leading_align(schema, node)
    } else {
        node.clone()
    };
    let children = aligned_node
        .content()
        .iter()
        .flat_map(|child| {
            if child.text().is_some() {
                split_inline_markers(schema, child)
            } else {
                vec![materialize_node(schema, child, false)]
            }
        })
        .collect::<Vec<_>>();
    aligned_node.copy(Fragment::from(children))
}

/// Splits one text node into text, mention, and styled text nodes at valid
/// `@m{...}(...)` and `@s{...}(...)` markers; malformed text stays plain.
fn split_inline_markers(schema: &Schema, text: &Node) -> Vec<Node> {
    let Some(content) = text.text() else {
        return vec![text.clone()];
    };
    let base_marks = text.marks().to_vec();
    let mut out = Vec::new();
    let mut rest = content;
    while !rest.is_empty() {
        let next_m = rest.find("@m{");
        let next_s = rest.find("@s{");
        let (start, is_styled) = match (next_m, next_s) {
            (Some(m), Some(s)) if s < m => (s, true),
            (Some(m), Some(_)) => (m, false),
            (Some(m), None) => (m, false),
            (None, Some(s)) => (s, true),
            (None, None) => break,
        };
        if start > 0 {
            out.push(schema.text(&rest[..start], base_marks.clone()));
        }
        if is_styled {
            match parse_styled_run(&rest[start..]) {
                Some((spec, inner, byte_len)) => {
                    let extra = decode_extra_marks(schema, spec);
                    if extra.is_empty() {
                        out.push(schema.text(&rest[start..start + byte_len], base_marks.clone()));
                    } else {
                        let mut merged = base_marks.clone();
                        for m in extra {
                            merged = m.add_to_set(&merged);
                        }
                        out.push(schema.text(&inner, merged));
                    }
                    rest = &rest[start + byte_len..];
                }
                None => {
                    out.push(schema.text(&rest[start..start + 1], base_marks.clone()));
                    rest = &rest[start + 1..];
                }
            }
        } else {
            match parse_mention_marker(&rest[start..]) {
                Some((parsed, byte_len)) => {
                    let id = format!("{}:{}", parsed.kind, parsed.id_part);
                    let attrs: Attrs = [
                        ("id".to_owned(), json!(id)),
                        ("label".to_owned(), json!(parsed.label)),
                    ]
                    .into_iter()
                    .collect();
                    match schema
                        .node_type(MENTION_NODE)
                        .and_then(|ty| ty.create(Some(attrs), Fragment::empty(), vec![]).ok())
                    {
                        Some(mention) => out.push(mention),
                        None => out
                            .push(schema.text(&rest[start..start + byte_len], base_marks.clone())),
                    }
                    rest = &rest[start + byte_len..];
                }
                None => {
                    out.push(schema.text(&rest[start..start + 1], base_marks.clone()));
                    rest = &rest[start + 1..];
                }
            }
        }
    }
    if !rest.is_empty() {
        out.push(schema.text(rest, base_marks));
    }
    out
}

/// Swaps editor-only nodes and marks in `doc` back to their archive markers,
/// the inverse of [`materialize_markers`].
pub(crate) fn dematerialize_markers(schema: &Schema, doc: &Node) -> Node {
    let children = doc
        .content()
        .iter()
        .map(|child| dematerialize_node(schema, child))
        .collect::<Vec<_>>();
    doc.copy(Fragment::from(children))
}

fn dematerialize_node(schema: &Schema, node: &Node) -> Node {
    if node.ty().name() == "codeBlock" {
        return node.clone();
    }
    if node.ty().name() == MATH_NODE {
        let tex = node
            .attrs()
            .get("tex")
            .and_then(Value::as_str)
            .unwrap_or("");
        let code_ty = schema.node_type("codeBlock").expect("the codeBlock type");
        let attrs: Attrs = [("language".to_owned(), json!("math"))]
            .into_iter()
            .collect();
        let content = if tex.is_empty() {
            Fragment::empty()
        } else {
            Fragment::from(schema.text(tex, vec![]))
        };
        return code_ty
            .create(Some(attrs), content, vec![])
            .expect("a math codeBlock builds");
    }
    if node.text().is_some() {
        return dematerialize_text(schema, node);
    }
    if node.ty().name() == CARD_NODE {
        let task_id = node
            .attrs()
            .get("taskId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let marker = task_card_marker(task_id);
        let paragraph = schema.node_type("paragraph").expect("the paragraph type");
        return paragraph
            .create(None, Fragment::from(schema.text(&marker, vec![])), vec![])
            .expect("a marker paragraph builds");
    }
    if node.ty().name() == ASSET_NODE {
        let asset_id = node
            .attrs()
            .get("assetId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let marker = asset_card_marker(asset_id);
        let paragraph = schema.node_type("paragraph").expect("the paragraph type");
        return paragraph
            .create(None, Fragment::from(schema.text(&marker, vec![])), vec![])
            .expect("an asset marker paragraph builds");
    }
    if node.ty().name() == CALLOUT_NODE {
        let tone = node
            .attrs()
            .get("tone")
            .and_then(Value::as_str)
            .filter(|t| is_valid_tone(t))
            .unwrap_or("info");
        let icon = node
            .attrs()
            .get("icon")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("💡");
        let header_text = format!("[!callout:{tone}:{icon}]");
        let paragraph = schema.node_type("paragraph").expect("the paragraph type");
        let header_node = paragraph
            .create(
                None,
                Fragment::from(schema.text(&header_text, vec![])),
                vec![],
            )
            .expect("callout header builds");
        let mut children = vec![header_node];
        for child in node.content().iter() {
            children.push(dematerialize_node(schema, child));
        }
        let bq = schema.node_type("blockquote").expect("the blockquote type");
        return bq
            .create(None, Fragment::from(children), vec![])
            .expect("callout blockquote builds");
    }
    let mut children: Vec<Node> = node
        .content()
        .iter()
        .map(|child| {
            if child.ty().name() == MENTION_NODE {
                let attrs = child.attrs();
                let id = attrs.get("id").and_then(Value::as_str).unwrap_or("");
                let label = attrs.get("label").and_then(Value::as_str).unwrap_or("");
                let (kind, id_part) = id.split_once(':').unwrap_or(("", id));
                let marker = mention_marker(kind, id_part, label);
                schema.text(&marker, child.marks().to_vec())
            } else {
                dematerialize_node(schema, child)
            }
        })
        .collect();
    if matches!(node.ty().name(), "paragraph" | "heading")
        && let Some(align) = node
            .attrs()
            .get("textAlign")
            .and_then(Value::as_str)
            .filter(|a| is_valid_align(a))
    {
        let prefix = if children.is_empty() {
            format!("@align{{{align}}}")
        } else {
            format!("@align{{{align}}} ")
        };
        children.insert(0, schema.text(&prefix, vec![]));
    }
    node.copy(Fragment::from(children))
}

fn dematerialize_text(schema: &Schema, node: &Node) -> Node {
    let Some(content) = node.text() else {
        return node.clone();
    };
    let (extra, standard): (Vec<Mark>, Vec<Mark>) = node
        .marks()
        .iter()
        .cloned()
        .partition(|m| is_extra_mark(m.ty().name()));
    if extra.is_empty() {
        return node.clone();
    }
    let Some(spec) = encode_extra_marks(&extra) else {
        return node.clone();
    };
    let encoded = format!("@s{{{spec}}}({})", escape_marker_text(content));
    schema.text(&encoded, standard)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use nsh_base::rich_editor::view::NodeViews;
    use nsh_core::prelude::*;

    use super::*;
    use crate::document::{build_session, doc_markdown};

    fn node_names(node: &Node) -> Vec<String> {
        let mut out = vec![node.ty().name().to_owned()];
        for child in node.content().iter() {
            out.extend(node_names(child));
        }
        out
    }

    #[test]
    fn card_and_mention_markers_round_trip_through_sessions() {
        let body = "前言\n\n@task(3)\n\n- [ ] 普通项\n\n前文@m{document:7}(手册)后文@m{date:2026-11-20}(2026-11-20)";
        let session = build_session(body, NodeViews::new().with(CARD_NODE, Arc::new(ProbeCard)));
        let doc = session.state().doc().clone();
        let all = node_names(&doc);
        assert!(
            all.contains(&"taskCard".to_owned()),
            "the card marker becomes a card node: {all:?}"
        );
        let mentions = all.iter().filter(|name| *name == "mention").count();
        assert_eq!(
            mentions, 2,
            "both mention markers become mention nodes: {all:?}"
        );
        assert!(
            all.contains(&"taskItem".to_owned()),
            "the plain checklist item stays one"
        );

        let serialized = doc_markdown(&session);
        assert_eq!(
            serialized, body,
            "the kanon serialization restores the archive body byte for byte"
        );
    }

    #[test]
    fn callout_asset_card_rich_marks_and_alignment_round_trip_losslessly() {
        let body = [
            "# @align{center} 居中标题",
            "",
            "> [!callout:warning:⚠️]",
            ">",
            "> 重要提示内容",
            "",
            "@asset(12)",
            "",
            "普通 **@s{u;c=#b92e2d}(红字下划线)** 和 @s{hl=#fff6d9}(高亮) 以及 @s{sup}(2) @s{sub}(n)",
            "",
            "```md",
            "@m{task:1}(literal) @s{u}(literal)",
            "```",
        ]
        .join("\n");

        let session = build_session(&body, NodeViews::new());
        let names = node_names(session.state().doc());
        assert!(names.contains(&CALLOUT_NODE.to_owned()), "got {names:?}");
        assert!(names.contains(&ASSET_NODE.to_owned()), "got {names:?}");

        let round_tripped = doc_markdown(&session);
        let session2 = build_session(&round_tripped, NodeViews::new());
        let state2 = session2.state();
        let doc2 = state2.doc();
        assert_eq!(doc2.child(0).ty().name(), "heading");
        assert_eq!(
            doc2.child(0)
                .attrs()
                .get("textAlign")
                .and_then(Value::as_str),
            Some("center")
        );
        let code = doc2.child(4);
        assert_eq!(code.ty().name(), "codeBlock");
        assert_eq!(code.text_content(), "@m{task:1}(literal) @s{u}(literal)");
        let callout = doc2.child(1);
        assert_eq!(callout.ty().name(), CALLOUT_NODE);
        assert_eq!(
            callout.attrs().get("tone").and_then(Value::as_str),
            Some("warning")
        );
        assert_eq!(
            callout.attrs().get("icon").and_then(Value::as_str),
            Some("⚠️")
        );
        assert_eq!(callout.text_content(), "重要提示内容");
        assert_eq!(doc2.child(2).ty().name(), ASSET_NODE);
        assert_eq!(
            doc2.child(2).attrs().get("assetId").and_then(Value::as_i64),
            Some(12)
        );

        let p = doc2.child(3);
        let has_red_underline = p.content().iter().any(|c| {
            c.text() == Some("红字下划线")
                && c.marks().iter().any(|m| m.ty().name() == "underline")
                && c.marks().iter().any(|m| m.ty().name() == "bold")
                && c.marks().iter().any(|m| {
                    m.ty().name() == "textStyle"
                        && m.attrs().get("color").and_then(Value::as_str) == Some("#b92e2d")
                })
        });
        assert!(
            has_red_underline,
            "marks lost in paragraph: {:?}",
            p.to_json()
        );
        let has_hl = p.content().iter().any(|c| {
            c.text() == Some("高亮")
                && c.marks().iter().any(|m| {
                    m.ty().name() == "highlight"
                        && m.attrs().get("color").and_then(Value::as_str) == Some("#fff6d9")
                })
        });
        assert!(has_hl, "highlight lost in paragraph: {:?}", p.to_json());
    }

    #[test]
    fn callout_accepts_single_newline_blockquote_header() {
        let body = "> [!callout:tip:💡]\n> 正文内容";
        let session = build_session(body, NodeViews::new());
        let state = session.state();
        let doc = state.doc();
        assert_eq!(doc.child(0).ty().name(), CALLOUT_NODE);
        assert_eq!(
            doc.child(0).attrs().get("tone").and_then(Value::as_str),
            Some("tip")
        );
        assert_eq!(
            doc.child(0).attrs().get("icon").and_then(Value::as_str),
            Some("💡")
        );
        assert_eq!(doc.child(0).text_content(), "正文内容");
    }

    #[test]
    fn math_block_round_trips_as_fenced_math_code_block() {
        let body = "前言\n\n```math\nE = mc^2\n```";
        let session = build_session(body, NodeViews::new());
        let names = node_names(session.state().doc());
        assert!(names.contains(&MATH_NODE.to_owned()), "got {names:?}");
        assert_eq!(doc_markdown(&session), body);
    }

    #[test]
    fn plain_bodies_round_trip_unchanged() {
        let body = "# 标题\n\n- [ ] 清单项\n- [x] 已完成\n\n```\n# not a heading\n```\n\n> 引用";
        let session = build_session(body, NodeViews::new());
        assert_eq!(doc_markdown(&session), body);
    }

    struct ProbeCard;

    impl nsh_base::rich_editor::view::NodeView for ProbeCard {
        fn create(&self, _cx: &nsh_base::rich_editor::view::NodeViewCx, node: &Node) -> AnyElement {
            let task_id = node
                .attrs()
                .get("taskId")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            view().child(text(format!("card {task_id}"))).into_element()
        }
    }
}
