//! Styled pieces of the document formatting bar and writing paper.
use nsh_base::rich_editor::view::{
    PartStyles, RichEditorClasses, RichEditorElement, RichEditorStyles, rich_editor,
};
use nsh_core::prelude::*;
use nsh_core::{Checked, LineHeight, PropertyValue, StyleKey, element::Style};

use super::{
    chrome::{Icon, hint, icon},
    controls::{app_menu, app_menu_item_row, app_popover, bare_input, popup_surface},
    motion::press_scale,
    theme as tokens,
};

pub(crate) fn tool_face(positive: bool) -> View {
    let face = view()
        .h(px(30.0))
        .min_w(px(30.0))
        .px_1()
        .flex_none()
        .flex_row()
        .gap_1()
        .items_center()
        .justify_center()
        .rounded(tokens::radius_row)
        .text_color(tokens::fg_body)
        .hover(|s| s.bg(tokens::control_hover).text_color(tokens::fg_primary))
        .active(|s| s.bg(tokens::control_bg))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .disabled_style(|s| s.opacity(0.4))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS));
    if positive {
        face.w(px(30.0))
            .rounded_full()
            .bg(tokens::positive)
            .text_color(tokens::positive_foreground)
            .hover(|s| s.opacity(0.88))
            .active(|s| s.opacity(0.75))
    } else {
        face
    }
}

pub(crate) fn format_button(
    label: &'static str,
    glyph: Icon,
    selected: impl Fn() -> bool + 'static,
    disabled: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    nsh_base::button()
        .h(px(30.0))
        .w(px(30.0))
        .flex_none()
        .accessibility_label(label)
        .disabled(disabled)
        .selected(selected)
        .items_center()
        .justify_center()
        .rounded(tokens::radius_row)
        .text_color(tokens::fg_body)
        .selected_style(|s| s.bg(tokens::control_bg).text_color(tokens::fg_primary))
        .hover(|s| s.bg(tokens::control_hover).text_color(tokens::fg_primary))
        .active(|s| s.opacity(0.74))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .disabled_style(|s| s.opacity(0.4))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .on_press(press)
        .child(icon(move || glyph, px(16.0)))
        .child(hint(label))
}

pub(crate) fn format_menu(
    trigger: View,
    items: impl IntoIterator<Item = AnyElement>,
) -> impl IntoElement {
    app_menu()
        .flex_none()
        .popup_style(|s| popup_surface(s).w(px(196.0)))
        .trigger(trigger)
        .children(items)
}

pub(crate) fn format_menu_controlled(
    popup_id: &'static str,
    active_popup: Signal<Option<&'static str>>,
    trigger: View,
    items: impl IntoIterator<Item = AnyElement>,
) -> impl IntoElement {
    app_menu()
        .open(move || active_popup.get() == Some(popup_id))
        .on_open_change(move |e: &nsh_base::MenuEvent| {
            let nsh_base::MenuEvent::OpenChange(next, _) = e else {
                return;
            };
            if *next {
                active_popup.set(Some(popup_id));
            } else if active_popup.get_untracked() == Some(popup_id) {
                active_popup.set(None);
            }
        })
        .flex_none()
        .popup_style(|s| popup_surface(s).w(px(196.0)))
        .trigger(trigger)
        .children(items)
}

pub(crate) fn format_item(
    label: &'static str,
    glyph: Icon,
    disabled: impl Fn() -> bool + 'static,
    select: impl Fn() + 'static,
) -> AnyElement {
    app_menu_item_row()
        .accessibility_label(label)
        .disabled(disabled)
        .on_select(select)
        .min_h(px(32.0))
        .px_2()
        .gap_2()
        .flex_row()
        .items_center()
        .text_color(tokens::fg_body)
        .disabled_style(|s| s.opacity(0.4))
        .child(icon(move || glyph, px(15.0)))
        .child(text(label).text_size(px(13.0)))
        .into_element()
}

pub(crate) fn insert_popover(
    field: ElementRef,
    open: Signal<bool>,
    composing: Memo<bool>,
) -> nsh_base::PopoverElement {
    app_popover()
        .open(move || open.get())
        .flex_none()
        .align(Align::Start)
        .offset(px(5.0))
        .on_open(move || field.focus())
        .popup_style(|s| popup_surface(s).w(px(296.0)).p_2())
        .trigger(
            tool_face(true)
                .label("插入卡片")
                .disabled(composing)
                .child(icon(|| Icon::Plus, px(17.0)))
                .child(hint("插入卡片")),
        )
}

pub(crate) fn insert_search(
    field: ElementRef,
    query: Signal<String>,
    accept: impl Fn() + 'static,
) -> impl IntoElement {
    super::controls::input_field(
        "搜索插入内容",
        move || query.get(),
        move |value| {
            query.set(value.to_owned());
        },
    )
    .auto_correct(false)
    .spell_check(false)
    .element_ref(&field)
    .label("搜索插入内容")
    .flex_none()
    .min_h(tokens::control_h())
    .w_full()
    .mb_2()
    .on_submit(move |_: &str| accept())
}

pub(crate) fn insert_catalog(groups: impl IntoIterator<Item = View>) -> impl IntoElement {
    view().gap_2().children(groups)
}

pub(crate) fn insert_group(label: &str, rows: Vec<AnyElement>) -> View {
    view()
        .gap_1()
        .child(
            text(label.to_owned())
                .px_2()
                .text_size(px(12.0))
                .text_color(tokens::fg_muted),
        )
        .child(insert_grid(rows))
}

pub(crate) fn insert_grid(mut rows: Vec<AnyElement>) -> View {
    let lines = std::iter::from_fn(move || {
        if rows.is_empty() {
            None
        } else {
            let count = rows.len().min(2);
            let line = view().flex_row().gap_1().children(rows.drain(..count));
            Some(line)
        }
    });
    view().gap_0p5().children(lines)
}

pub(crate) fn insert_row(
    label: impl Into<SharedString>,
    glyph: Icon,
    focusable: bool,
    selected: impl Fn() -> bool + Copy + 'static,
    accept: impl Fn() + 'static,
) -> AnyElement {
    let label = label.into();
    view()
        .role(AccessibilityRole::Button)
        .label(label.clone())
        // The slash picker uses arrows from the editor; mouse clicks must
        // not blur it and unmount the row before release.
        .focusable(focusable)
        .w(px(136.0))
        .min_h(px(32.0))
        .py_1()
        .px_2()
        .flex_row()
        .gap_2()
        .items_center()
        .rounded(tokens::radius_row)
        .accessibility_state(move || AccessibilityState {
            selected: selected(),
            ..Default::default()
        })
        .style_when(selected, |s| {
            s.bg(tokens::control_bg).text_color(tokens::fg_primary)
        })
        .hover(|s| s.bg(tokens::control_hover))
        .active(|s| s.opacity(0.74))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .on_press(accept)
        .child(icon(move || glyph, px(15.0)).flex_none())
        .child(text(label).number_of_lines(1).text_size(px(13.0)))
        .into_element()
}

pub(crate) fn insert_empty() -> impl IntoElement {
    text("没有匹配的插入项")
        .p_2()
        .text_size(px(13.0))
        .text_color(tokens::fg_muted)
}

pub(crate) fn slash_popup(rows: impl IntoElement) -> impl IntoElement {
    popup_surface(view())
        .w(px(296.0))
        .p_2()
        .test_id("document-slash-menu")
        .child(rows)
}

pub(crate) fn divider() -> View {
    view()
        .w(px(1.0))
        .h_4()
        .mx_1()
        .flex_none()
        .bg(tokens::border_subtle)
}

pub(crate) const PAPER_TITLE_SIZE: f32 = 32.0;

/// Vertical room the paper keeps around the caret when the editor
/// scrolls the selection into view (NSH's `scroll_margin`, ProseMirror's
/// `scrollMargin`). The editing surface pins the 44 pt format bar
/// directly above the editor's scroll port, so `SCROLL_MARGIN_TOP` keeps
/// a typed line comfortably clear of it; `SCROLL_MARGIN_BOTTOM` keeps the
/// selection off the window's bottom edge. The margin only changes where
/// the scroll lands — the document's own layout is untouched.
const SCROLL_MARGIN_TOP: f32 = 60.0;
const SCROLL_MARGIN_BOTTOM: f32 = 40.0;

/// Reading and writing use the same typography. NSH supplies the document
/// structure but leaves the visible treatment of its nodes and marks to us.
pub(crate) fn paper_body() -> RichEditorElement {
    let mut classes = RichEditorClasses::default();
    classes.marks = Some(
        [
            ("bold", "font-bold"),
            ("italic", "italic"),
            ("underline", "underline"),
            ("strike", "line-through"),
            (
                "code",
                "font-mono bg-(--control-bg) px-1 rounded-sm text-[13.5px]",
            ),
            ("highlight", "bg-(--warning-soft) rounded-sm"),
            ("superscript", "align-super text-[11px]"),
            ("subscript", "align-sub text-[11px]"),
            ("link", "text-accent-ink underline"),
        ]
        .map(|(name, class)| (name.into(), class.into()))
        .into(),
    );
    classes.nodes = Some(
        [
            (
                "heading",
                "font-semibold leading-[1.35] mt-3 mb-1 text-(--fg-primary)",
            ),
            ("paragraph[textAlign=left]", "text-left"),
            ("paragraph[textAlign=center]", "text-center"),
            ("paragraph[textAlign=right]", "text-right"),
            ("paragraph[textAlign=justify]", "text-justify"),
            ("heading[textAlign=left]", "text-left"),
            ("heading[textAlign=center]", "text-center"),
            ("heading[textAlign=right]", "text-right"),
            ("heading[textAlign=justify]", "text-justify"),
            ("blockquote", "my-2 pl-3 border-l-2 border-border"),
            ("codeBlock", "font-mono my-2 p-3 rounded-md bg-muted"),
            ("horizontalRule", "h-px my-4 bg-border"),
            ("bulletList", "pl-6"),
            ("orderedList", "pl-6"),
            (
                "details",
                "my-2 px-3 py-2 rounded-md border border-(--border-subtle) bg-(--panel-subtle)",
            ),
            ("detailsSummary", "font-semibold text-(--fg-primary)"),
            ("detailsContent", "mt-1.5 pl-4"),
        ]
        .map(|(name, class)| (name.into(), class.into()))
        .into(),
    );
    // NSH 0.9 split the old `list_marker` part into `bullet_marker` and
    // `ordered_marker`. Both draw in the semantic muted foreground
    // (theme.json's `muted-foreground`, `theme().muted_foreground`), so
    // list markers read as quiet secondary chrome in light and dark.
    classes.bullet_marker = Some("text-muted-foreground".into());
    classes.ordered_marker = Some("text-muted-foreground".into());
    classes.task_checkbox = Some(
        "size-4 mt-1.5 mr-2 flex-none rounded-sm border border-(--fg-muted) checked:border-(--positive) checked:bg-(--positive) focus-within:outline-2 focus-within:outline-(--accent-ink)".into(),
    );
    classes.task_checkmark = Some("text-(--positive-foreground)".into());
    rich_editor()
        .classes(classes)
        .styles(paper_body_styles)
        .scroll_margin(EdgeInsets {
            top: px(SCROLL_MARGIN_TOP),
            bottom: px(SCROLL_MARGIN_BOTTOM),
            ..Default::default()
        })
        .text_size(px(15.0))
        .line_height(LineHeight::Multiple(1.78))
        .text_color(tokens::fg_body)
}

fn paper_body_styles() -> RichEditorStyles {
    let nodes = [
        ("heading[level=1]", 26.0),
        ("heading[level=2]", 22.0),
        ("heading[level=3]", 18.0),
        ("heading[level=4]", 16.0),
    ];
    let mut styles = RichEditorStyles::default();
    styles.nodes = Some(PartStyles(
        nodes
            .into_iter()
            .map(|(name, size)| {
                // RichEditor's part merger uses declarations, not typed refinements.
                let style = Style::default().with(
                    StyleKey::FontSize,
                    PropertyValue::FontSize(Some(px(size)), None),
                );
                (name.into(), style)
            })
            .collect(),
    ));
    styles
}

pub(crate) fn paper_title(
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> nsh_base::Input {
    bare_input()
        .value(value)
        .on_change(on_change)
        .placeholder("请输入标题")
        .label("文档标题")
        .placeholder_color(|| color(tokens::fg_muted()))
        .caret_color(|| color(tokens::positive()))
        .min_h(px(48.0))
        .py_1()
        .flex_none()
        .min_w(px(0.0))
        .text_size(px(PAPER_TITLE_SIZE))
        .font_weight(FontWeight::BOLD)
        .text_color(tokens::fg_primary)
        .focus_visible(|s| s.outline(px(1.0)).outline_color(tokens::border_default))
}

pub(crate) fn template_card(
    title: &'static str,
    sections: &'static [&'static str],
    apply: impl Fn() + 'static,
) -> impl IntoElement {
    nsh_base::button()
        .accessibility_label(format!("套用模板 {title}"))
        .on_press(apply)
        .flex_1()
        .min_w(px(148.0))
        .min_h(px(76.0))
        .p_3()
        .gap_2()
        .items_start()
        .rounded(tokens::radius_card)
        .border_1()
        .border_color(tokens::border_default)
        .bg(tokens::panel_raised)
        .text_color(tokens::fg_body)
        .hover(|s| s.bg(tokens::control_hover))
        .active(|s| s.bg(tokens::control_bg))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(|| Icon::Document, px(16.0)).text_color(tokens::positive))
                .child(
                    text(title)
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens::fg_primary),
                ),
        )
        .child(
            text(sections.join(" · "))
                .text_size(px(12.0))
                .text_color(tokens::fg_muted),
        )
}

pub(crate) fn find_surface() -> View {
    let enter = super::motion::find_bar_enter();
    view()
        .test_id("document-find-bar")
        .bind_motion(&enter)
        .w(px(340.0))
        .max_w_full()
        .p_2()
        .gap_1p5()
        .flex_col()
        .rounded(tokens::radius_card)
        .border_1()
        .border_color(tokens::border_default)
        .bg(tokens::panel_raised)
        .shadow_md()
}

pub(crate) fn find_input(
    placeholder: &'static str,
    label: &'static str,
    field_ref: &ElementRef,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
    on_submit: impl Fn(&str) + 'static,
) -> nsh_base::Input {
    let field_ref = *field_ref;
    bare_input()
        .element_ref(&field_ref)
        .auto_correct(false)
        .spell_check(false)
        .value(value)
        .on_change(on_change)
        .on_submit(move |text: &str| {
            field_ref.commit_composition();
            on_submit(text);
        })
        .placeholder(placeholder)
        .label(label)
        .placeholder_color(|| color(tokens::muted_fg()))
        .caret_color(|| color(tokens::accent_ink()))
        .min_h(px(28.0))
        .py_0p5()
        .px_2()
        .text_size(px(12.5))
        .text_color(tokens::fg_primary)
        .rounded(tokens::radius_row)
        .bg(tokens::control_bg)
        .border_1()
        .border_color(tokens::transparent)
        .focus(|s| s.border_color(tokens::accent))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .flex_1()
        .min_w(px(0.0))
}

pub(crate) fn find_toggle_button(
    caption: &'static str,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    nsh_base::button()
        .on_press(press)
        .accessibility_label(label)
        .accessibility_state(move || AccessibilityState {
            selected: selected(),
            pressed: Some(if selected() {
                Checked::True
            } else {
                Checked::False
            }),
            ..Default::default()
        })
        .selected(selected)
        .min_w(px(26.0))
        .min_h(px(26.0))
        .px_1()
        .py_0p5()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(tokens::radius_row)
        .text_color(tokens::fg_muted)
        .selected_style(|s| s.bg(tokens::accent_soft).text_color(tokens::accent_ink))
        .hover(|s| s.bg(tokens::control_hover).text_color(tokens::fg_primary))
        .active(|s| s.opacity(0.75).scale(press_scale(0.95)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .child(
            text(caption)
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(hint(label))
}

pub(crate) fn find_action_button(
    label: &'static str,
    disabled: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    nsh_base::button()
        .on_press(press)
        .accessibility_label(label)
        .disabled(disabled)
        .min_h(px(28.0))
        .py_0p5()
        .px_2p5()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(tokens::radius_row)
        .bg(tokens::control_bg)
        .text_color(tokens::fg_primary)
        .hover(|s| s.bg(tokens::control_hover))
        .active(|s| s.opacity(0.85).scale(press_scale(0.96)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .disabled_style(|s| s.opacity(0.4))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
        .child(text(label).text_size(px(12.0)))
}
