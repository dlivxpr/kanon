//! Rich Document block NodeViews (`callout`, `codeBlock` header, local
//! `image`, `assetCard`) and editing toolbar controls (color/highlight
//! popover, alignment menu, hyperlink popover, contextual table toolbar, and
//! asset insertion helpers).

use std::time::Duration;

use nsh_base::rich_editor::{
    commands::{BoxCommand, command, tiptap},
    model::{Attrs, Fragment, Node},
    state::{Decoration, Selection},
    tables::commands::{
        HeaderKind, add_column_after, add_column_before, add_row_after, add_row_before,
        delete_column, delete_row, delete_table, merge_or_split, selected_rect, toggle_header,
    },
    view::{EditorSession, NodeView, NodeViewCx},
};
use nsh_core::{element::set_clipboard_text, prelude::*};
use serde_json::{Value, json};

use crate::domain::parse_asset_url;
use crate::ui::{
    chrome::{Icon, hint, icon},
    controls::{ButtonKind, app_button, app_popover, bare_button, bare_input, popup_surface},
    editor as editor_ui, theme as tokens,
};

use super::canvas::CanvasBackend;
use super::{ASSET_NODE, format_byte_size};

const CALLOUT_PRESETS: [(&str, &str, &str); 5] = [
    ("info", "💡", "提示"),
    ("tip", "✅", "推荐"),
    ("warning", "⚠️", "注意"),
    ("danger", "🚨", "警告"),
    ("note", "📝", "备忘"),
];

pub(super) const CODE_LANGUAGES: [(&str, &str); 15] = [
    ("", "纯文本"),
    ("rust", "Rust"),
    ("typescript", "TypeScript"),
    ("javascript", "JavaScript"),
    ("python", "Python"),
    ("sql", "SQL"),
    ("bash", "Shell / Bash"),
    ("json", "JSON"),
    ("html", "HTML"),
    ("css", "CSS"),
    ("markdown", "Markdown"),
    ("mermaid", "Mermaid"),
    ("go", "Go"),
    ("java", "Java"),
    ("yaml", "YAML"),
];

/// Curated user-facing rich-text foreground color swatches (data values).
const TEXT_COLOR_SWATCHES: [(&str, &str); 7] = [
    ("#232620", "深炭灰"),
    ("#b92e2d", "绛红"),
    ("#9f701d", "琥珀"),
    ("#007c4c", "松绿"),
    ("#365f91", "群青"),
    ("#6f42c1", "靛紫"),
    ("#656c61", "灰褐"),
];

/// Curated user-facing rich-text highlight background swatches (data values).
const HIGHLIGHT_SWATCHES: [(&str, &str); 6] = [
    ("#fff6d9", "浅黄"),
    ("#fdece9", "浅红"),
    ("#e6f4e9", "浅绿"),
    ("#edf2fb", "浅蓝"),
    ("#f2ecfb", "浅紫"),
    ("#eef0e9", "浅灰"),
];

fn callout_colors(tone: &str) -> (AdaptiveColor, AdaptiveColor) {
    match tone {
        "tip" => (tokens::positive_soft(), tokens::positive()),
        "warning" => (tokens::warning_soft(), tokens::warning()),
        "danger" => (tokens::danger_soft(), tokens::danger()),
        "note" => (tokens::panel_subtle(), tokens::border_default()),
        _ => (tokens::info_soft(), tokens::info()),
    }
}

fn swatch_color(hex: &str, fallback: impl Fn() -> AdaptiveColor) -> Hsla {
    nsh_core::color::Hsla::parse_hex(hex).unwrap_or_else(|_| color(fallback()))
}

/// Editable Callout container NodeView with semantic tone surface and icon cycler.
pub(super) struct CanvasCalloutView {
    pub(super) editable: bool,
}

impl NodeView for CanvasCalloutView {
    fn create(&self, cx: &NodeViewCx, _node: &Node) -> AnyElement {
        let editable = self.editable;
        let session = cx.session.clone();
        let pos = cx.get_pos();
        let node = cx.node();

        let tone = move || {
            node.with(|n| {
                n.attrs()
                    .get("tone")
                    .and_then(Value::as_str)
                    .unwrap_or("info")
                    .to_owned()
            })
        };
        let emoji = move || {
            node.with(|n| {
                n.attrs()
                    .get("icon")
                    .and_then(Value::as_str)
                    .unwrap_or("💡")
                    .to_owned()
            })
        };

        let icon_badge = if editable {
            let cycle_session = session.clone();
            let cycle_pos = pos.clone();
            bare_button()
                .test_id("callout-tone-toggle")
                .size(px(26.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(tokens::radius_row)
                .hover(|s| s.bg(tokens::control_hover))
                .accessibility_label("切换高亮块样式")
                .on_press(move || {
                    let Some(at) = cycle_pos() else { return };
                    let cur = node.with(|n| {
                        n.attrs()
                            .get("tone")
                            .and_then(Value::as_str)
                            .unwrap_or("info")
                            .to_owned()
                    });
                    let idx = CALLOUT_PRESETS
                        .iter()
                        .position(|(t, _, _)| *t == cur)
                        .unwrap_or(0);
                    let (next_tone, next_icon, _) =
                        CALLOUT_PRESETS[(idx + 1) % CALLOUT_PRESETS.len()];
                    let mut tr = cycle_session.state().tr();
                    let _ = tr.set_node_attribute(at, "tone", json!(next_tone));
                    let _ = tr.set_node_attribute(at, "icon", json!(next_icon));
                    let _ = cycle_session.dispatch(tr);
                })
                .child(text(emoji).text_size(px(16.0)))
                .child(hint("点击切换样式"))
                .into_element()
        } else {
            view()
                .size(px(24.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(text(emoji).text_size(px(15.0)))
                .into_element()
        };

        view()
            .test_id("document-callout")
            .my_2()
            .px_3()
            .py_2p5()
            .flex_row()
            .items_start()
            .gap_2p5()
            .rounded(tokens::radius_card)
            .border_1()
            .bg(move || callout_colors(&tone()).0)
            .border_color(move || callout_colors(&tone()).1.opacity(0.45))
            .child(icon_badge)
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(cx.take_content().expect("callout content")),
            )
            .into_element()
    }

    fn update(&self, _node: &Node, _decorations: &[Decoration]) -> bool {
        true
    }

    fn editable_content_slot(&self) -> bool {
        true
    }
}

/// Code block NodeView adding a compact header bar (language selector + copy button)
/// while preserving `nsh-base`'s `codeBlockHighlight` syntax highlighting inside the slot.
pub(super) struct CanvasCodeBlockView {
    pub(super) editable: bool,
}

impl NodeView for CanvasCodeBlockView {
    fn create(&self, cx: &NodeViewCx, _node: &Node) -> AnyElement {
        let editable = self.editable;
        let session = cx.session.clone();
        let pos = cx.get_pos();
        let node = cx.node();
        let copied = signal(false);

        let lang_code = move || {
            node.with(|n| {
                n.attrs()
                    .get("language")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            })
        };
        let lang_label = move || {
            let cur = lang_code();
            CODE_LANGUAGES
                .iter()
                .find(|(code, _)| *code == cur)
                .map(|(_, label)| (*label).to_owned())
                .unwrap_or_else(|| {
                    if cur.is_empty() {
                        "纯文本".to_owned()
                    } else {
                        cur
                    }
                })
        };

        let left_control = if editable {
            let menu_items = CODE_LANGUAGES.into_iter().map(|(code, label)| {
                let s = session.clone();
                let p = pos.clone();
                crate::ui::controls::app_menu_item_row()
                    .accessibility_label(format!("代码语言 {label}"))
                    .min_h(px(28.0))
                    .px_2()
                    .flex_row()
                    .items_center()
                    .on_select(move || {
                        let Some(at) = p() else { return };
                        let mut tr = s.state().tr();
                        let val = if code.is_empty() {
                            Value::Null
                        } else {
                            json!(code)
                        };
                        if tr.set_node_attribute(at, "language", val).is_ok() {
                            let _ = s.dispatch(tr);
                            s.focus();
                        }
                    })
                    .child(
                        text(label)
                            .text_size(px(12.0))
                            .text_color(tokens::fg_primary),
                    )
                    .into_element()
            });
            editor_ui::format_menu(
                view()
                    .test_id("code-block-language")
                    .h(px(22.0))
                    .px_1p5()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .rounded(tokens::radius_row)
                    .hover(|s| s.bg(tokens::control_hover))
                    .label("选择代码语言")
                    .child(
                        text(lang_label)
                            .text_size(px(11.0))
                            .text_color(tokens::fg_muted),
                    )
                    .child(icon(|| Icon::Down, px(11.0))),
                menu_items,
            )
            .into_element()
        } else {
            text(lang_label)
                .text_size(px(11.0))
                .text_color(tokens::fg_muted)
                .into_element()
        };

        let copy_btn = bare_button()
            .test_id("code-block-copy")
            .h(px(22.0))
            .px_1p5()
            .flex_row()
            .items_center()
            .gap_1()
            .rounded(tokens::radius_row)
            .hover(|s| s.bg(tokens::control_hover))
            .accessibility_label("复制代码")
            .on_press(move || {
                let raw = node.with(|n| n.text_content());
                let owner = Owner::current();
                owner.run(|| {
                    spawn(async move {
                        let _ = set_clipboard_text(raw).await;
                    });
                    copied.set(true);
                    set_timeout(Duration::from_millis(1500), move || copied.set(false));
                });
            })
            .child(icon(
                move || {
                    if copied.get() {
                        Icon::Check
                    } else {
                        Icon::Copy
                    }
                },
                px(12.0),
            ))
            .child(
                text(move || if copied.get() { "已复制" } else { "复制" })
                    .text_size(px(11.0))
                    .text_color(move || {
                        if copied.get() {
                            tokens::positive()
                        } else {
                            tokens::fg_muted()
                        }
                    }),
            );

        view()
            .test_id("document-code-block")
            .my_2()
            .rounded(tokens::radius_card)
            .border_1()
            .border_color(tokens::border_subtle)
            .bg(tokens::panel_subtle)
            .overflow_hidden()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_2p5()
                    .py_1()
                    .border_b_1()
                    .border_color(tokens::border_subtle)
                    .child(left_control)
                    .child(copy_btn),
            )
            .child(
                view()
                    .px_3()
                    .py_2()
                    .child(cx.take_content().expect("code block content")),
            )
            .into_element()
    }

    fn update(&self, _node: &Node, _decorations: &[Decoration]) -> bool {
        true
    }

    fn editable_content_slot(&self) -> bool {
        true
    }
}

/// Image NodeView resolving `kanon-asset://<id>` URLs from SQLite `document_assets`
/// as `data:` URIs while passing external URLs directly.
pub(super) struct CanvasImageView {
    pub(super) backend: CanvasBackend,
}

impl NodeView for CanvasImageView {
    fn create(&self, cx: &NodeViewCx, _node: &Node) -> AnyElement {
        let backend = self.backend;
        let node = cx.node();
        let src = computed(move || {
            node.with(|n| {
                n.attrs()
                    .get("src")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            })
        });
        let alt = move || {
            node.with(|n| {
                n.attrs()
                    .get("alt")
                    .and_then(Value::as_str)
                    .unwrap_or("图片")
                    .to_owned()
            })
        };
        let resolved = computed(move || {
            backend.revision.get();
            let raw = src.get();
            if let Some(asset_id) = parse_asset_url(&raw) {
                backend.asset_data_uri(asset_id)
            } else {
                super::safe_url(&raw, false).map(str::to_owned)
            }
        });

        view()
            .my_1()
            .max_w_full()
            .child(dynamic(move || match resolved.get() {
                Some(uri) => image(uri)
                    .max_w_full()
                    .rounded(tokens::radius_row)
                    .label(alt())
                    .into_element(),
                None => view()
                    .px_3()
                    .py_2()
                    .rounded(tokens::radius_row)
                    .border_1()
                    .border_dashed()
                    .border_color(tokens::border_default)
                    .bg(tokens::control_bg)
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(icon(|| Icon::Image, px(14.0)))
                    .child(
                        text(format!("图片不可用 · {}", alt()))
                            .text_size(px(12.0))
                            .text_color(tokens::fg_muted),
                    )
                    .into_element(),
            }))
            .into_element()
    }

    fn update(&self, _node: &Node, _decorations: &[Decoration]) -> bool {
        true
    }
}

/// Local Attachment Card NodeView showing filename, byte size, and a save-as action.
pub(super) struct CanvasAssetCardView {
    pub(super) backend: CanvasBackend,
    pub(super) export_asset: Signal<Option<(i64, String, u64)>>,
    pub(super) nonce: Signal<u64>,
}

impl NodeView for CanvasAssetCardView {
    fn create(&self, _cx: &NodeViewCx, node: &Node) -> AnyElement {
        let backend = self.backend;
        let export_asset = self.export_asset;
        let nonce = self.nonce;
        let asset_id = node
            .attrs()
            .get("assetId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let meta = computed(move || {
            backend.revision.get();
            backend.asset_meta(asset_id)
        });

        view()
            .test_id("document-asset-card")
            .my_1p5()
            .px_3()
            .py_2()
            .flex_row()
            .items_center()
            .gap_2p5()
            .rounded(tokens::radius_card)
            .border_1()
            .border_color(tokens::border_subtle)
            .bg(tokens::panel_subtle)
            .child(icon(|| Icon::Attachment, px(15.0)))
            .child(dynamic(move || match meta.get() {
                Some(info) => {
                    let name = info.file_name.clone();
                    let size_label = format_byte_size(info.byte_size);
                    let save_name = info.file_name;
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(name)
                                .flex_1()
                                .min_w(px(0.0))
                                .number_of_lines(1)
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(tokens::fg_primary),
                        )
                        .child(
                            text(size_label)
                                .text_size(px(11.0))
                                .tabular_nums()
                                .text_color(tokens::fg_muted),
                        )
                        .child(
                            app_button(ButtonKind::Soft, "另存为", move || {
                                let next = nonce.get_untracked().wrapping_add(1);
                                nonce.set(next);
                                export_asset.set(Some((asset_id, save_name.clone(), next)));
                            })
                            .accessibility_label("另存为附件"),
                        )
                        .into_element()
                }
                None => text("附件已移除")
                    .text_size(px(12.0))
                    .text_color(tokens::fg_muted)
                    .into_element(),
            }))
            .into_element()
    }
}

/// Inserts a stored asset into the active editing session as an `image` node
/// (for `image/*` MIME types) or as an `assetCard` block node.
pub(super) fn insert_asset_node(
    session: &EditorSession,
    asset_id: i64,
    file_name: &str,
    mime_type: &str,
) {
    let state = session.state();
    let payload = if mime_type.starts_with("image/") {
        json!({
            "type": "image",
            "attrs": {
                "src": format!("kanon-asset://{asset_id}"),
                "alt": file_name,
            }
        })
    } else {
        json!({
            "type": ASSET_NODE,
            "attrs": { "assetId": asset_id }
        })
    };
    let Ok(node) = state.schema().node_from_json(&payload) else {
        return;
    };
    session.run(&tiptap::insert_content(
        Fragment::from(node),
        Default::default(),
    ));
    session.focus();
}

/// Inserts a Callout block without splitting an enclosing `details` /
/// `detailsSummary` container (inserts cleanly right after `details`).
pub(super) fn insert_callout_command() -> BoxCommand {
    command(|state, dispatch| {
        let Ok(callout) = state.schema().node_from_json(&json!({
            "type": super::CALLOUT_NODE,
            "attrs": { "tone": "info", "icon": "💡" },
            "content": [{ "type": "paragraph" }]
        })) else {
            return false;
        };
        let resolved = state.selection().resolved_from();
        let details_depth = (1..=resolved.depth)
            .rev()
            .find(|&d| resolved.node(d).ty().name() == "details");
        if let Some(depth) = details_depth {
            let after = resolved.after(depth);
            let Some(dispatch) = dispatch else {
                return true;
            };
            let mut tr = state.tr();
            if tr.insert(after, Fragment::from(callout)).is_ok() {
                let target = (after + 2).min(tr.doc().content().size());
                if let Ok(pos) = tr.doc().resolve(target) {
                    tr.set_selection(Selection::near(&pos, 1));
                }
                dispatch(tr);
                return true;
            }
            return false;
        }
        let fallback = tiptap::insert_content(Fragment::from(callout), Default::default());
        fallback(state, dispatch)
    })
}

/// Compact popover letting the user pick foreground text color or background highlight.
pub(super) fn color_popover(
    session: EditorSession,
    active_popup: Signal<Option<&'static str>>,
    composing: Memo<bool>,
) -> impl IntoElement {
    let fg_session = session.clone();
    let clear_fg_session = session.clone();
    let hl_session = session.clone();
    let clear_hl_session = session;

    app_popover()
        .open(move || active_popup.get() == Some("color"))
        .on_open_change(move |e: &crate::ui::controls::PopoverEvent| {
            let crate::ui::controls::PopoverEvent::OpenChange(next, _) = e else {
                return;
            };
            if *next {
                active_popup.set(Some("color"));
            } else if active_popup.get_untracked() == Some("color") {
                active_popup.set(None);
            }
        })
        .flex_none()
        .align(Align::Start)
        .offset(px(4.0))
        .popup_style(|s| popup_surface(s).w(px(236.0)).p_2p5())
        .trigger(
            editor_ui::tool_face(false)
                .label("文字颜色与高亮")
                .disabled(composing)
                .child(icon(|| Icon::Palette, px(15.0)))
                .child(hint("文字颜色与高亮")),
        )
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(
                    text("文字颜色")
                        .text_size(px(11.0))
                        .text_color(tokens::fg_muted),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .children(TEXT_COLOR_SWATCHES.into_iter().map(|(hex, name)| {
                            let s = fg_session.clone();
                            bare_button()
                                .size(px(22.0))
                                .rounded_full()
                                .border_1()
                                .border_color(tokens::border_default)
                                .bg(move || swatch_color(hex, tokens::fg_primary))
                                .accessibility_label(format!("文字颜色 {name}"))
                                .on_press(move || {
                                    if let Some(ty) = s.state().schema().mark_type("textStyle") {
                                        let attrs: Attrs = [("color".to_owned(), json!(hex))]
                                            .into_iter()
                                            .collect();
                                        s.run(&tiptap::set_mark(ty, attrs));
                                        s.focus();
                                    }
                                    active_popup.set(None);
                                })
                                .child(hint(name))
                        }))
                        .child(
                            app_button(ButtonKind::Soft, "默认", move || {
                                if let Some(ty) =
                                    clear_fg_session.state().schema().mark_type("textStyle")
                                {
                                    clear_fg_session.run(&tiptap::unset_mark(ty, false));
                                    clear_fg_session.focus();
                                }
                                active_popup.set(None);
                            })
                            .accessibility_label("恢复默认文字颜色"),
                        ),
                )
                .child(
                    text("背景高亮")
                        .text_size(px(11.0))
                        .text_color(tokens::fg_muted),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .children(HIGHLIGHT_SWATCHES.into_iter().map(|(hex, name)| {
                            let s = hl_session.clone();
                            bare_button()
                                .size(px(22.0))
                                .rounded_full()
                                .border_1()
                                .border_color(tokens::border_default)
                                .bg(move || swatch_color(hex, tokens::warning_soft))
                                .accessibility_label(format!("高亮背景 {name}"))
                                .on_press(move || {
                                    if let Some(ty) = s.state().schema().mark_type("highlight") {
                                        let attrs: Attrs = [("color".to_owned(), json!(hex))]
                                            .into_iter()
                                            .collect();
                                        s.run(&tiptap::set_mark(ty, attrs));
                                        s.focus();
                                    }
                                    active_popup.set(None);
                                })
                                .child(hint(name))
                        }))
                        .child(
                            app_button(ButtonKind::Soft, "清除", move || {
                                if let Some(ty) =
                                    clear_hl_session.state().schema().mark_type("highlight")
                                {
                                    clear_hl_session.run(&tiptap::unset_mark(ty, false));
                                    clear_hl_session.focus();
                                }
                                active_popup.set(None);
                            })
                            .accessibility_label("清除背景高亮"),
                        ),
                ),
        )
}

/// Text alignment dropdown menu for paragraphs and headings.
pub(super) fn align_menu(
    session: EditorSession,
    active_popup: Signal<Option<&'static str>>,
    composing: Memo<bool>,
) -> impl IntoElement {
    let items = [
        ("left", "左对齐", Icon::AlignLeft),
        ("center", "居中", Icon::AlignCenter),
        ("right", "右对齐", Icon::AlignRight),
        ("justify", "两端对齐", Icon::AlignJustify),
    ]
    .into_iter()
    .map(move |(align, label, glyph)| {
        let s = session.clone();
        crate::ui::controls::app_menu_item_row()
            .accessibility_label(label)
            .disabled(composing)
            .min_h(px(30.0))
            .px_2()
            .gap_2()
            .flex_row()
            .items_center()
            .on_select(move || {
                let state = s.state();
                let sel = state.selection();
                let mut tr = state.tr();
                let mut changed = false;
                state
                    .doc()
                    .nodes_between(sel.from(), sel.to(), &mut |node: &Node, pos, _, _| {
                        if matches!(node.ty().name(), "paragraph" | "heading")
                            && tr
                                .set_node_attribute(pos, "textAlign", json!(align))
                                .is_ok()
                        {
                            changed = true;
                        }
                        true
                    });
                if changed {
                    let _ = s.dispatch(tr);
                }
                s.focus();
            })
            .child(icon(move || glyph, px(14.0)))
            .child(text(label).text_size(px(13.0)))
            .into_element()
    });
    editor_ui::format_menu_controlled(
        "align",
        active_popup,
        editor_ui::tool_face(false)
            .label("对齐方式")
            .disabled(composing)
            .child(icon(|| Icon::AlignLeft, px(15.0)))
            .child(hint("对齐方式")),
        items,
    )
}

/// Hyperlink insert/edit popover (bound to `mod+shift+k`, preserving `mod+k` for global search).
pub(super) fn link_popover(
    session: EditorSession,
    open: Signal<bool>,
    composing: Memo<bool>,
) -> impl IntoElement {
    let href = signal(String::new());
    let label = signal(String::new());
    let err = signal(Option::<SharedString>::None);
    let url_ref = element_ref();

    let open_session = session.clone();
    let apply_session = session.clone();
    let remove_session = session;

    let apply = stored(move || {
        let raw_url = href.get_untracked().trim().to_owned();
        if super::safe_url(&raw_url, true).is_none() {
            err.set(Some(
                "请输入以 https://、http://、mailto:、# 或 / 开头的有效链接".into(),
            ));
            return;
        }
        err.set(None);
        let state = apply_session.state();
        let Some(link_ty) = state.schema().mark_type("link") else {
            return;
        };
        let attrs: Attrs = [("href".to_owned(), json!(raw_url))].into_iter().collect();
        let custom_label = label.get_untracked().trim().to_owned();
        let sel = state.selection();
        if sel.empty() {
            let Ok(mark) = link_ty.create(Some(attrs)) else {
                return;
            };
            let display = if custom_label.is_empty() {
                raw_url.as_str()
            } else {
                custom_label.as_str()
            };
            let node = state.schema().text(display, vec![mark]);
            apply_session.run(&tiptap::insert_content(
                Fragment::from(node),
                Default::default(),
            ));
        } else {
            let current_text = state
                .doc()
                .text_between(sel.from(), sel.to(), Some(" "), None);
            if !custom_label.is_empty() && custom_label != current_text {
                let Ok(mark) = link_ty.create(Some(attrs)) else {
                    return;
                };
                let node = state.schema().text(&custom_label, vec![mark]);
                let mut tr = state.tr();
                if tr
                    .replace_with(sel.from(), sel.to(), Fragment::from(node))
                    .is_ok()
                {
                    let _ = apply_session.dispatch(tr);
                }
            } else {
                apply_session.run(&tiptap::set_mark(link_ty, attrs));
            }
        }
        open.set(false);
        apply_session.focus();
    });

    app_popover()
        .open(move || open.get())
        .on_open_change(move |e: &crate::ui::controls::PopoverEvent| {
            let crate::ui::controls::PopoverEvent::OpenChange(next, _) = e else {
                return;
            };
            if *next {
                err.set(None);
                let state = open_session.state();
                let current_href = state
                    .selection()
                    .resolved_from()
                    .marks()
                    .into_iter()
                    .find(|m| m.ty().name() == "link")
                    .and_then(|m| {
                        m.attrs()
                            .get("href")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .unwrap_or_default();
                href.set(current_href);
                let selected_text = if state.selection().empty() {
                    String::new()
                } else {
                    state.doc().text_between(
                        state.selection().from(),
                        state.selection().to(),
                        Some(" "),
                        None,
                    )
                };
                label.set(selected_text);
            }
            open.set(*next);
        })
        .on_open(move || url_ref.focus())
        .flex_none()
        .align(Align::Start)
        .offset(px(4.0))
        .popup_style(|s| popup_surface(s).w(px(280.0)).p_2p5())
        .trigger(
            editor_ui::tool_face(false)
                .test_id("toolbar-link-button")
                .label("插入或编辑链接")
                .disabled(composing)
                .child(icon(|| Icon::Links, px(15.0)))
                .child(hint("插入或编辑链接")),
        )
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(
                    text("链接地址")
                        .text_size(px(11.0))
                        .text_color(tokens::fg_muted),
                )
                .child(
                    bare_input()
                        .element_ref(&url_ref)
                        .test_id("link-url-input")
                        .auto_correct(false)
                        .spell_check(false)
                        .value(move || href.get())
                        .on_change(move |v: &str| href.set(v.to_owned()))
                        .on_submit(move |_: &str| apply.with(|run| run()))
                        .placeholder("https://example.com")
                        .placeholder_color(move || color(tokens::muted_fg()))
                        .min_h(tokens::control_h())
                        .px_2()
                        .text_size(px(13.0))
                        .rounded(tokens::radius_row)
                        .bg(tokens::control_bg)
                        .label("链接地址"),
                )
                .child(
                    text("显示文本（可选）")
                        .text_size(px(11.0))
                        .text_color(tokens::fg_muted),
                )
                .child(
                    bare_input()
                        .test_id("link-label-input")
                        .value(move || label.get())
                        .on_change(move |v: &str| label.set(v.to_owned()))
                        .on_submit(move |_: &str| apply.with(|run| run()))
                        .placeholder("留空则使用选中文字或 URL")
                        .placeholder_color(move || color(tokens::muted_fg()))
                        .min_h(tokens::control_h())
                        .px_2()
                        .text_size(px(13.0))
                        .rounded(tokens::radius_row)
                        .bg(tokens::control_bg)
                        .label("显示文本"),
                )
                .child(when(
                    move || err.with(Option::is_some),
                    move || {
                        text(move || err.get().unwrap_or_default())
                            .text_size(px(11.0))
                            .text_color(tokens::danger)
                    },
                ))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap_1p5()
                        .child(app_button(ButtonKind::Soft, "取消链接", move || {
                            if let Some(link_ty) = remove_session.state().schema().mark_type("link")
                            {
                                remove_session.run(&tiptap::unset_mark(link_ty, true));
                                remove_session.focus();
                            }
                            open.set(false);
                        }))
                        .child(app_button(
                            ButtonKind::Positive,
                            "应用链接",
                            move || apply.with(|run| run()),
                        )),
                ),
        )
}

/// Contextual bar rendered beneath the formatting toolbar whenever the caret
/// or selection sits inside a table.
pub(super) fn table_contextual_bar(
    session: EditorSession,
    editor_events: Signal<u64>,
    composing: Memo<bool>,
) -> impl IntoElement {
    let check_session = session.clone();
    let in_table = move || {
        editor_events.get();
        !composing.get() && selected_rect(&check_session.state()).is_some()
    };
    when(in_table, move || {
        let btn = |label: &'static str, cmd: nsh_base::rich_editor::commands::BoxCommand| {
            let s = session.clone();
            app_button(ButtonKind::Soft, label, move || {
                s.run(&cmd);
                s.focus();
            })
        };
        view()
            .test_id("document-table-toolbar")
            .flex_none()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_4()
            .py_1p5()
            .bg(tokens::panel_subtle)
            .border_b_1()
            .border_color(tokens::border_subtle)
            .child(
                text("表格")
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(tokens::fg_muted)
                    .mr_1(),
            )
            .child(btn("上方插行", add_row_before()))
            .child(btn("下方插行", add_row_after()))
            .child(btn("删行", delete_row()))
            .child(editor_ui::divider())
            .child(btn("左插列", add_column_before()))
            .child(btn("右插列", add_column_after()))
            .child(btn("删列", delete_column()))
            .child(editor_ui::divider())
            .child(btn("合并/拆分", merge_or_split()))
            .child(btn("切换表头", toggle_header(HeaderKind::Row)))
            .child(btn("删除表格", delete_table()))
    })
}

/// Applies the captured format-painter marks onto the current non-empty selection.
pub(super) fn apply_painter_marks(
    session: &EditorSession,
    marks: &[nsh_base::rich_editor::model::Mark],
) -> bool {
    let state = session.state();
    let sel = state.selection();
    if sel.empty() {
        return false;
    }
    let (from, to) = (sel.from(), sel.to());
    let mut tr = state.tr();
    let _ = tr.remove_mark(from, to, None.into());
    for mark in marks {
        let _ = tr.add_mark(from, to, mark.clone());
    }
    session.dispatch(tr).is_ok()
}

/// LaTeX display math block NodeView rendered via `nsh-base`'s built-in RaTeX engine.
pub(super) struct CanvasMathBlockView {
    pub(super) editable: bool,
}

impl NodeView for CanvasMathBlockView {
    fn create(&self, cx: &NodeViewCx, _node: &Node) -> AnyElement {
        let editable = self.editable;
        let session = cx.session.clone();
        let pos = cx.get_pos();
        let node = cx.node();
        let editing_tex = signal(false);
        let draft = signal(String::new());

        let tex = computed(move || {
            node.with(|n| {
                n.attrs()
                    .get("tex")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            })
        });

        let save_session = session.clone();
        let save_pos = pos.clone();
        let save_tex = stored(move || {
            let Some(at) = save_pos() else {
                editing_tex.set(false);
                return;
            };
            let next = draft.get_untracked();
            let mut tr = save_session.state().tr();
            if tr.set_node_attribute(at, "tex", json!(next)).is_ok() {
                let _ = save_session.dispatch(tr);
            }
            editing_tex.set(false);
            save_session.focus();
        });

        view()
            .test_id("document-math-block")
            .my_2()
            .p_3()
            .flex_col()
            .gap_2()
            .rounded(tokens::radius_card)
            .border_1()
            .border_color(tokens::border_subtle)
            .bg(tokens::panel_subtle)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text("LaTeX 公式")
                            .text_size(px(11.0))
                            .text_color(tokens::fg_muted),
                    )
                    .child(when(
                        move || editable && !editing_tex.get(),
                        move || {
                            app_button(ButtonKind::Soft, "编辑公式", move || {
                                draft.set(tex.get_untracked());
                                editing_tex.set(true);
                            })
                            .accessibility_label("编辑公式源码")
                        },
                    )),
            )
            .child(dynamic(move || {
                if editing_tex.get() {
                    view()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            bare_input()
                                .test_id("math-tex-input")
                                .auto_focus(true)
                                .auto_correct(false)
                                .spell_check(false)
                                .value(move || draft.get())
                                .on_change(move |v: &str| draft.set(v.to_owned()))
                                .on_submit(move |_: &str| save_tex.with(|f| f()))
                                .placeholder("输入 LaTeX，例如 E = mc^2")
                                .placeholder_color(move || color(tokens::muted_fg()))
                                .min_h(tokens::control_h())
                                .px_2()
                                .text_size(px(13.0))
                                .rounded(tokens::radius_row)
                                .bg(tokens::control_bg)
                                .label("公式源码"),
                        )
                        .child(
                            view()
                                .flex_row()
                                .justify_end()
                                .gap_1p5()
                                .child(
                                    app_button(ButtonKind::Soft, "取消", move || {
                                        editing_tex.set(false)
                                    })
                                    .accessibility_label("取消编辑公式"),
                                )
                                .child(
                                    app_button(ButtonKind::Positive, "保存公式", move || {
                                        save_tex.with(|f| f())
                                    })
                                    .accessibility_label("保存公式源码"),
                                ),
                        )
                        .into_element()
                } else {
                    let source = tex.get();
                    if source.trim().is_empty() {
                        text("（空公式）")
                            .text_size(px(12.0))
                            .text_color(tokens::fg_muted)
                            .into_element()
                    } else if source.contains("$$") {
                        text(source)
                            .text_size(px(13.0))
                            .text_color(tokens::fg_primary)
                            .into_element()
                    } else {
                        nsh_base::text_view()
                            .markdown(format!("$$\n{source}\n$$"))
                            .into_element()
                    }
                }
            }))
            .into_element()
    }

    fn update(&self, _node: &Node, _decorations: &[Decoration]) -> bool {
        true
    }
}

fn active_top_level_block(
    state: &nsh_base::rich_editor::state::EditorState,
) -> Option<(usize, usize, Node, usize)> {
    let from = state.selection().from();
    let doc = state.doc();
    let count = doc.child_count();
    if count == 0 {
        return None;
    }
    let mut pos = 0_usize;
    for idx in 0..count {
        let child = doc.child(idx);
        let size = child.node_size();
        if from >= pos && from < pos + size {
            return Some((idx, pos, child.clone(), pos + size));
        }
        pos += size;
    }
    let last_idx = count - 1;
    let last = doc.child(last_idx);
    let last_size = last.node_size();
    Some((last_idx, pos.saturating_sub(last_size), last.clone(), pos))
}

/// Active-block quick-action menu (convert block type, move up/down, duplicate, delete).
pub(super) fn block_actions_menu(
    session: EditorSession,
    active_popup: Signal<Option<&'static str>>,
    composing: Memo<bool>,
) -> impl IntoElement {
    let make_convert = |label: &'static str, kind: &'static str, level: Option<u64>| {
        let s = session.clone();
        crate::ui::controls::app_menu_item_row()
            .accessibility_label(format!("转换为{label}"))
            .disabled(composing)
            .min_h(px(28.0))
            .px_2()
            .flex_row()
            .items_center()
            .on_select(move || {
                let state = s.state();
                let schema = state.schema();
                let Some((_, start, block, end)) = active_top_level_block(&state) else {
                    return;
                };
                if !matches!(
                    block.ty().name(),
                    "paragraph" | "heading" | "codeBlock" | "blockquote" | "callout"
                ) {
                    return;
                }
                let inline_content = if matches!(block.ty().name(), "paragraph" | "heading")
                    && matches!(kind, "heading" | "paragraph")
                {
                    block.content().clone()
                } else {
                    let raw = block.text_content();
                    if raw.is_empty() {
                        Fragment::empty()
                    } else {
                        Fragment::from(schema.text(&raw, vec![]))
                    }
                };
                let replacement = match kind {
                    "heading" => schema.node_type("heading").and_then(|ty| {
                        let attrs: Attrs = [("level".to_owned(), json!(level.unwrap_or(1)))]
                            .into_iter()
                            .collect();
                        ty.create(Some(attrs), inline_content, vec![]).ok()
                    }),
                    "blockquote" => schema.node_type("blockquote").and_then(|bq| {
                        let p = schema
                            .node_type("paragraph")?
                            .create(None, inline_content, vec![])
                            .ok()?;
                        bq.create(None, Fragment::from(p), vec![]).ok()
                    }),
                    "callout" => schema.node_type(super::CALLOUT_NODE).and_then(|co| {
                        let p = schema
                            .node_type("paragraph")?
                            .create(None, inline_content, vec![])
                            .ok()?;
                        let attrs: Attrs = [
                            ("tone".to_owned(), json!("info")),
                            ("icon".to_owned(), json!("💡")),
                        ]
                        .into_iter()
                        .collect();
                        co.create(Some(attrs), Fragment::from(p), vec![]).ok()
                    }),
                    "codeBlock" => schema.node_type("codeBlock").and_then(|cb| {
                        let raw = block.text_content();
                        let code_content = if raw.is_empty() {
                            Fragment::empty()
                        } else {
                            Fragment::from(schema.text(&raw, vec![]))
                        };
                        cb.create(None, code_content, vec![]).ok()
                    }),
                    _ => schema
                        .node_type("paragraph")
                        .and_then(|p| p.create(None, inline_content, vec![]).ok()),
                };
                if let Some(next_node) = replacement {
                    let mut tr = state.tr();
                    if tr
                        .replace_with(start, end, Fragment::from(next_node))
                        .is_ok()
                    {
                        let _ = s.dispatch(tr);
                        s.focus();
                    }
                }
            })
            .child(
                text(label)
                    .text_size(px(12.0))
                    .text_color(tokens::fg_primary),
            )
            .into_element()
    };

    let move_up_s = session.clone();
    let move_down_s = session.clone();
    let dup_s = session.clone();
    let del_s = session.clone();

    let action_item = |label: &'static str, s: EditorSession, op: &'static str| {
        crate::ui::controls::app_menu_item_row()
            .accessibility_label(label)
            .disabled(composing)
            .min_h(px(28.0))
            .px_2()
            .flex_row()
            .items_center()
            .on_select(move || {
                let state = s.state();
                let doc = state.doc();
                let Some((idx, start, block, end)) = active_top_level_block(&state) else {
                    return;
                };
                let mut tr = state.tr();
                let ok = match op {
                    "up" if idx > 0 => {
                        let prev = doc.child(idx - 1);
                        let prev_start = start - prev.node_size();
                        let moved = tr
                            .replace_with(
                                prev_start,
                                end,
                                Fragment::from(vec![block, prev.clone()]),
                            )
                            .is_ok();
                        if moved
                            && let Ok(resolved) =
                                tr.doc().resolve(prev_start.min(tr.doc().content().size()))
                        {
                            let sel = nsh_base::rich_editor::state::Selection::near(&resolved, 1);
                            tr.set_selection(sel);
                        }
                        moved
                    }
                    "down" if idx + 1 < doc.child_count() => {
                        let next = doc.child(idx + 1);
                        let next_size = next.node_size();
                        let next_end = end + next_size;
                        let moved = tr
                            .replace_with(
                                start,
                                next_end,
                                Fragment::from(vec![next.clone(), block]),
                            )
                            .is_ok();
                        let target_pos = (start + next_size).min(tr.doc().content().size());
                        if moved && let Ok(resolved) = tr.doc().resolve(target_pos) {
                            let sel = nsh_base::rich_editor::state::Selection::near(&resolved, 1);
                            tr.set_selection(sel);
                        }
                        moved
                    }
                    "dup" => tr.insert(end, Fragment::from(block)).is_ok(),
                    "del" if doc.child_count() > 1 => tr.delete(start, end).is_ok(),
                    _ => false,
                };
                if ok {
                    let _ = s.dispatch(tr);
                    s.focus();
                }
            })
            .child(
                text(label)
                    .text_size(px(12.0))
                    .text_color(tokens::fg_primary),
            )
            .into_element()
    };

    editor_ui::format_menu_controlled(
        "block_actions",
        active_popup,
        editor_ui::tool_face(false)
            .test_id("toolbar-block-actions")
            .px_1p5()
            .label("块操作")
            .disabled(composing)
            .child(
                text("块")
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(icon(|| Icon::Down, px(11.0)))
            .child(hint("块转换与操作")),
        vec![
            make_convert("正文", "paragraph", None),
            make_convert("一级标题", "heading", Some(1)),
            make_convert("二级标题", "heading", Some(2)),
            make_convert("三级标题", "heading", Some(3)),
            make_convert("引用", "blockquote", None),
            make_convert("高亮块", "callout", None),
            make_convert("代码块", "codeBlock", None),
            action_item("上移当前块", move_up_s, "up"),
            action_item("下移当前块", move_down_s, "down"),
            action_item("复制当前块", dup_s, "dup"),
            action_item("删除当前块", del_s, "del"),
        ],
    )
}

#[cfg(test)]
mod tests {
    use nsh_base::rich_editor::state::TextSelection;
    use nsh_base::rich_editor::view::NodeViews;

    use super::*;
    use crate::document::build_session;

    #[test]
    fn insert_callout_inside_details_summary_preserves_details_and_inserts_after() {
        let body = "<details open>\n<summary>折叠标题说明</summary>\n\n内部正文\n\n</details>";
        let session = build_session(body, NodeViews::new());
        let state = session.state();
        let summary_start = 4; // inside detailsSummary text
        let mut tr = state.tr();
        tr.set_selection(TextSelection::create(
            tr.doc(),
            summary_start,
            Some(summary_start + 2),
        ));
        session.dispatch(tr).expect("select inside summary");

        assert!(session.run(&insert_callout_command()));
        let after = session.state();
        let doc = after.doc();
        assert!(doc.child_count() >= 2, "expected details + callout");
        assert_eq!(doc.child(0).ty().name(), "details");
        assert_eq!(doc.child(0).child(0).text_content(), "折叠标题说明");
        assert_eq!(doc.child(1).ty().name(), super::super::CALLOUT_NODE);
    }
}
