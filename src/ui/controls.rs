//! Kanon's reusable styled control layer above `nsh-base`
//! (docs/ui-design.md §5.3). Every control draws from the semantic
//! tokens in `ui/theme.rs`, ships keyboard focus rings, and animates its
//! hover/press states with the motion tokens (honoring reduced motion).

use nsh_base::button;
pub use nsh_base::{
    AlertDialogOptions, ButtonElement, PopoverElement, TabElement, TabsElement, TimeFieldElement,
    TimeOfDay,
};
#[allow(unused_imports)] // Re-exported for shell and feature module migrations (#53/#54).
pub(crate) use nsh_base::{MenuElement, PopoverEvent};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use super::chrome::{Icon, icon};
use super::motion::press_scale;
use super::theme as tokens;

/// The visual variants of the app's button (docs/ui-design.md §5.3).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The coral accent: the one primary action of a surface.
    Primary,
    /// Yuque green: positive actions (save, update).
    Positive,
    /// A quiet control on a panel background.
    Soft,
    /// No chrome until hovered; toolbars and tab chrome.
    Ghost,
    /// Destructive actions.
    Danger,
}

/// The app's button. One wrapper, every screen composes from it.
pub fn app_button(
    kind: ButtonKind,
    label: impl Into<SharedString> + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    button_base(kind, on_press)
        .accessibility_label(Some(label.clone().into()))
        .child(
            text(label.clone().into())
                .text_size(px(13.0))
                .text_color(move || fg_of(kind)),
        )
}

/// The same button with a label that follows a signal (counts, states).
pub fn app_button_with(
    kind: ButtonKind,
    label: impl Fn() -> SharedString + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    button_base(kind, on_press)
        .accessibility_label(move || Some(label()))
        .child(
            text(label)
                .text_size(px(13.0))
                .text_color(move || fg_of(kind)),
        )
}

/// The app's button paired with a leading SVG icon.
pub fn app_button_icon(
    kind: ButtonKind,
    glyph: impl IntoReactive<Icon>,
    label: impl Into<SharedString> + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    button_base(kind, on_press)
        .flex_row()
        .gap_1p5()
        .accessibility_label(Some(label.clone().into()))
        .text_color(move || fg_of(kind))
        .child(icon(glyph, px(14.0)))
        .child(
            text(label.clone().into())
                .text_size(px(13.0))
                .text_color(move || fg_of(kind)),
        )
}

/// The same icon-and-label button with a reactive label.
pub fn app_button_with_icon(
    kind: ButtonKind,
    glyph: impl IntoReactive<Icon>,
    label: impl Fn() -> SharedString + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    button_base(kind, on_press)
        .flex_row()
        .gap_1p5()
        .accessibility_label(move || Some(label()))
        .text_color(move || fg_of(kind))
        .child(icon(glyph, px(14.0)))
        .child(
            text(label)
                .text_size(px(13.0))
                .text_color(move || fg_of(kind)),
        )
}

fn fg_of(kind: ButtonKind) -> nsh_core::element::AdaptiveColor {
    match kind {
        ButtonKind::Positive => tokens::positive_foreground(),
        ButtonKind::Primary | ButtonKind::Danger => tokens::primary_fg(),
        ButtonKind::Soft | ButtonKind::Ghost => tokens::fg_primary(),
    }
}

fn bg_of(kind: ButtonKind) -> nsh_core::element::AdaptiveColor {
    match kind {
        ButtonKind::Primary => tokens::accent(),
        ButtonKind::Positive => tokens::positive(),
        ButtonKind::Soft => tokens::control_bg(),
        ButtonKind::Ghost => tokens::transparent(),
        ButtonKind::Danger => tokens::danger(),
    }
}

/// The hovered background of the app's button, by variant.
fn hover_bg_of(kind: ButtonKind) -> nsh_core::element::AdaptiveColor {
    match kind {
        ButtonKind::Primary => tokens::accent(),
        ButtonKind::Positive => tokens::positive(),
        ButtonKind::Soft => tokens::control_hover(),
        ButtonKind::Ghost => tokens::control_hover(),
        ButtonKind::Danger => tokens::danger(),
    }
}

/// The shared chrome of the app's button (no label yet).
fn button_base(kind: ButtonKind, on_press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .min_h(tokens::control_h())
        .py_1()
        .px_4()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || bg_of(kind))
        .border_1()
        .border_color(tokens::transparent)
        .hover(move |s| s.bg(move || hover_bg_of(kind)))
        // Press feedback per docs/ui-design.md §6.2: scale to 0.97 on
        // the fast token (reduced motion: instant, wash only).
        .active(|s| s.opacity(0.85).scale(press_scale(0.97)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .disabled_style(|s| s.opacity(0.5))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
}

/// Unstyled semantic button wrapper for custom rows, cards, cells, and disclosures.
#[allow(dead_code)] // Consumed by workbench shell and feature surfaces (#53/#54).
pub(crate) fn bare_button() -> ButtonElement {
    button()
}

/// Shared popup surface chrome for menus, context menus, selects, and popovers.
pub(crate) fn popup_surface<S: Styled>(s: S) -> S {
    s.p_1()
        .rounded(tokens::radius_card)
        .border_1()
        .border_color(tokens::border_default)
        .bg(tokens::popover_bg)
        .shadow_md()
        .transition_all()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
        .ease_out()
}

/// Shared popover wrapper with consistent popup surface and fade motion.
pub(crate) fn app_popover() -> PopoverElement {
    nsh_base::popover()
        .popup_style(popup_surface)
        .popup_starting_style(|s| s.opacity(popup_fade_opacity()))
        .popup_ending_style(|s| s.opacity(popup_fade_opacity()))
}

/// Reactive starting/ending opacity for popup fade transitions under `reduce_motion()`.
pub(crate) fn popup_fade_opacity() -> impl Fn() -> f32 + Copy + 'static {
    move || if reduce_motion() { 1.0_f32 } else { 0.0_f32 }
}

/// The app's shared popup menu wrapper with consistent surface, shadow, and fade motion.
pub(crate) fn app_menu() -> nsh_base::MenuElement {
    nsh_base::menu()
        .offset(px(4.0))
        .popup_style(popup_surface)
        .popup_starting_style(|s| s.opacity(popup_fade_opacity()))
        .popup_ending_style(|s| s.opacity(popup_fade_opacity()))
}

/// The app's shared right-click context menu wrapper.
pub(crate) fn app_context_menu() -> nsh_base::ContextMenuElement {
    nsh_base::context_menu()
        .offset(px(4.0))
        .popup_style(popup_surface)
        .popup_starting_style(|s| s.opacity(popup_fade_opacity()))
        .popup_ending_style(|s| s.opacity(popup_fade_opacity()))
}

/// Base styled row for popup and context menu items.
pub(crate) fn app_menu_item_row() -> nsh_base::MenuItemElement {
    nsh_base::menu_item()
        .px_3()
        .py_2()
        .rounded(tokens::radius_row)
        .hover(|s| s.bg(tokens::control_hover))
        .focus(|s| s.bg(tokens::control_hover))
        .active(|s| s.bg(tokens::control_bg))
}

/// Standard text menu item on the shared popup surface.
pub(crate) fn app_menu_item(
    label: impl IntoReactive<SharedString>,
    on_select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    app_menu_item_row().on_select(on_select).child(
        text(label)
            .text_size(px(13.0))
            .text_color(tokens::fg_primary),
    )
}

/// Destructive text menu item on the shared popup surface.
pub(crate) fn app_menu_danger_item(
    label: impl IntoReactive<SharedString>,
    on_select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    app_menu_item_row().on_select(on_select).child(
        text(label)
            .text_size(px(13.0))
            .text_color(tokens::danger),
    )
}

/// Shared menu separator hairline.
pub(crate) fn app_menu_separator() -> nsh_base::MenuSeparatorElement {
    nsh_base::menu_separator()
        .h(px(1.0))
        .my_1()
        .bg(tokens::border_subtle)
}

fn dialog_shell(
    title: impl Into<SharedString>,
    description: Option<&'static str>,
    role: AccessibilityRole,
    max_w: Points,
    on_cancel: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    let title = title.into();
    let enter = super::motion::dialog_enter();
    let mut modal = nsh_base::dialog()
        .role(role)
        .label(title.clone())
        .animation(move || {
            if reduce_motion() {
                ModalAnimation::None
            } else {
                ModalAnimation::Fade
            }
        })
        .on_cancel(on_cancel)
        .flex_1()
        .p_4()
        .items_center()
        .justify_center()
        .bg(tokens::overlay);
    if let Some(desc) = description {
        modal = modal.accessibility_description(desc);
    }
    let mut card = view()
        .bind_motion(&enter)
        .w_full()
        .max_w(max_w)
        .gap_3()
        .p_5()
        .rounded(tokens::radius_panel)
        .border_1()
        .border_color(tokens::border_default)
        .bg(tokens::panel_raised)
        .shadow_lg()
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .text_size(px(20.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens::fg_primary),
        );
    if let Some(desc) = description {
        card = card.child(
            text(desc)
                .text_size(px(14.0))
                .text_color(tokens::fg_muted),
        );
    }
    modal.child(card.child(content))
}

/// A themed modal dialog with custom width and content; NSH owns focus and dismissal.
pub(crate) fn app_dialog(
    title: impl Into<SharedString>,
    role: AccessibilityRole,
    max_w: Points,
    on_cancel: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    dialog_shell(title, None, role, max_w, on_cancel, content)
}

/// A themed modal card with description; NSH owns focus and dismissal.
pub(crate) fn dialog_card(
    title: impl Into<SharedString>,
    description: &'static str,
    role: AccessibilityRole,
    on_cancel: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    dialog_shell(title, Some(description), role, px(420.0), on_cancel, content)
}

/// Visual treatment for [`segmented_control`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SegmentedKind {
    /// Compact track with a sliding raised indicator.
    Track,
    /// Wrapping pill toggles for filters and property pickers.
    Pills,
}

/// One option in a [`segmented_control`].
pub(crate) struct SegmentedOption<T> {
    pub value: T,
    pub label: SharedString,
    pub accessibility_label: SharedString,
    pub icon: Option<Icon>,
}

impl<T> SegmentedOption<T> {
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        Self {
            value,
            accessibility_label: label.clone(),
            label,
            icon: None,
        }
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = label.into();
        self
    }

    pub fn icon(mut self, glyph: Icon) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// Shared segmented switcher built on `nsh_base::tabs` (`Tablist` / `Tab`, roving arrow keys).
pub(crate) fn segmented_control<T: Copy + PartialEq + 'static>(
    group_label: &'static str,
    kind: SegmentedKind,
    equal_width: bool,
    options: Vec<SegmentedOption<T>>,
    current: impl Fn() -> T + Copy + 'static,
    on_select: impl Fn(T) + Copy + 'static,
) -> nsh_base::TabsElement {
    let list = nsh_base::tabs()
        .orientation(Axis::Horizontal)
        .accessibility_label(group_label)
        .flex_row()
        .items_center();

    let list = match kind {
        SegmentedKind::Track => list
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(tokens::radius_row)
            .bg(tokens::control_bg)
            .indicator_style(|s| {
                s.top(px(3.0))
                    .bottom(px(3.0))
                    .rounded(tokens::radius_control)
                    .bg(tokens::panel_raised)
                    .shadow_sm()
            }),
        SegmentedKind::Pills => list.gap_1().flex_wrap(),
    };

    list.children(options.into_iter().map(move |option| {
        let value = option.value;
        let selected = move || current() == value;
        let mut item = nsh_base::tab()
            .selected(selected)
            .on_press(move || on_select(value))
            .accessibility_label(Some(option.accessibility_label))
            .flex_row()
            .items_center()
            .justify_center()
            .gap_1()
            .active(|s| s.opacity(0.85).scale(press_scale(0.97)))
            .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
            .transition_colors()
            .transition_transform()
            .duration(tokens::ms(tokens::MOTION_FAST_MS));

        if equal_width {
            item = item.flex_1();
        }

        item = match kind {
            SegmentedKind::Track => item
                .min_h(px(28.0))
                .py_0p5()
                .px_3()
                .rounded(tokens::radius_control)
                .hover(|s| {
                    s.bg(move || {
                        if selected() {
                            tokens::transparent()
                        } else {
                            tokens::control_hover().opacity(0.45)
                        }
                    })
                })
                .text_color(move || {
                    if selected() {
                        tokens::fg_primary()
                    } else {
                        tokens::fg_muted()
                    }
                }),
            SegmentedKind::Pills => item
                .min_h(px(26.0))
                .py_0p5()
                .px_2p5()
                .rounded_full()
                .border_1()
                .border_color(move || {
                    if selected() {
                        tokens::accent()
                    } else {
                        tokens::border_default()
                    }
                })
                .bg(move || {
                    if selected() {
                        tokens::accent_soft()
                    } else {
                        tokens::transparent()
                    }
                })
                .hover(|s| {
                    s.bg(move || {
                        if selected() {
                            tokens::accent_soft()
                        } else {
                            tokens::control_bg()
                        }
                    })
                })
                .text_color(move || {
                    if selected() {
                        tokens::accent()
                    } else {
                        tokens::fg_body()
                    }
                }),
        };

        if let Some(glyph) = option.icon {
            item = item.child(icon(glyph, px(14.0)));
        }

        item.child(text(option.label).text_size(px(12.0)))
    }))
}

/// Opens the platform alert dialog builder so feature modules stay decoupled from `nsh_base`.
#[allow(dead_code)] // Consumed by document conflict resolution (#54).
pub(crate) fn app_alert_dialog() -> AlertDialogOptions {
    nsh_base::alert_dialog()
}

/// Styled segment time field (24-hour `HH:MM` by default).
#[allow(dead_code)] // Consumed by appearance settings (#53).
pub(crate) fn app_time_field(
    label: &'static str,
    value: impl Fn() -> Option<TimeOfDay> + 'static,
    on_change: impl Fn(&TimeOfDay) + 'static,
) -> TimeFieldElement {
    nsh_base::time_field()
        .accessibility_label(label)
        .value(value)
        .on_change(on_change)
        .disabled_style(|s| s.opacity(0.55))
        .h_8()
        .px_2()
        .items_center()
        .rounded(tokens::radius_row)
        .bg(tokens::control_bg)
        .segment_class("min-w-5 rounded-sm px-1 focus:bg-accent-soft focus:text-accent-ink")
}

/// Vertical (or wrapping-compact) navigation tab list built on `nsh_base::tabs`.
#[allow(dead_code)] // Consumed by settings navigation (#53).
pub(crate) fn nav_tabs(
    group_label: &'static str,
    compact: impl Fn() -> bool + Copy + 'static,
) -> TabsElement {
    nsh_base::tabs()
        .accessibility_label(group_label)
        .flex_col()
        .gap_1()
        .w(px(176.0))
        .flex_shrink(0.0)
        .style_when(compact, |s| s.w_full().flex_row().flex_wrap())
}

/// One navigation tab inside [`nav_tabs`] with leading icon and label.
#[allow(dead_code)] // Consumed by settings navigation (#53).
pub(crate) fn nav_tab(
    glyph: impl IntoReactive<Icon>,
    label: &'static str,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> TabElement {
    nsh_base::tab()
        .min_h(px(32.0))
        .py_1()
        .px_2()
        .rounded(tokens::radius_row)
        .flex_row()
        .items_center()
        .gap_2()
        .accessibility_label(label)
        .on_press(on_press)
        .selected(selected)
        .selected_style(|s| s.bg(tokens::control_bg).text_color(tokens::accent_ink))
        .text_color(tokens::fg_body)
        .hover(|s| s.bg(tokens::control_hover))
        .active(|s| s.opacity(0.75).scale(press_scale(0.97)))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .child(icon(glyph, px(15.0)))
        .child(text(label).text_sm())
}

/// Horizontal underline-indicator section tab list built on `nsh_base::tabs`.
#[allow(dead_code)] // Consumed by project section tabs (#54).
pub(crate) fn section_tabs(group_label: &'static str) -> TabsElement {
    nsh_base::tabs()
        .orientation(Axis::Horizontal)
        .accessibility_label(group_label)
        .flex_row()
        .items_center()
        .gap_1()
        .px_5()
        .py_2()
        .border_b_1()
        .border_color(tokens::border_subtle)
        .indicator_style(|s| s.bottom(px(0.0)).h(px(2.0)).bg(tokens::accent))
}

/// One tab inside [`section_tabs`].
#[allow(dead_code)] // Consumed by project section tabs (#54).
pub(crate) fn section_tab(
    label: impl Into<SharedString> + Clone + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> TabElement {
    let a11y = label.clone().into();
    let caption = label.into();
    nsh_base::tab()
        .selected(selected)
        .on_press(on_press)
        .accessibility_label(a11y)
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .min_h(px(32.0))
        .py_1()
        .px_3()
        .items_center()
        .justify_center()
        .rounded(tokens::radius_row)
        .text_color(move || {
            if selected() {
                tokens::fg_primary()
            } else {
                tokens::fg_muted()
            }
        })
        .hover(|s| s.bg(tokens::control_hover))
        .active(|s| s.opacity(0.8).scale(press_scale(0.97)))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
        .child(dynamic(move || {
            let caption = caption.clone();
            if selected() {
                text(caption)
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .into_element()
            } else {
                text(caption).text_size(px(13.0)).into_element()
            }
        }))
}

/// Square inline checkbox for Document Checklist Items and subtasks.
#[allow(dead_code)] // Consumed by reading-mode checklist items and task subtasks (#53/#54).
pub(crate) fn inline_checkbox(
    checked: impl Fn() -> bool + Copy + 'static,
    disabled: impl Fn() -> bool + 'static,
    label: impl Into<SharedString>,
    on_change: impl Fn(bool) + 'static,
) -> nsh_base::CheckboxElement {
    nsh_base::checkbox()
        .accessibility_label(Some(label.into()))
        .checked(checked)
        .disabled(disabled)
        .on_change(move |next: &bool| on_change(*next))
        .size(px(16.0))
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .border_2()
        .border_color(move || {
            if checked() {
                tokens::positive()
            } else {
                tokens::border_default()
            }
        })
        .bg(move || {
            if checked() {
                tokens::positive()
            } else {
                tokens::transparent()
            }
        })
        .indicator_style(|s| s.size(px(12.0)).items_center().justify_center())
        .indicator(when(checked, || {
            icon(Icon::Check, px(10.0)).text_color(tokens::positive_foreground)
        }))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
}

/// Full-area overlay shell for narrow-window drawers that dismisses on Escape.
/// Compose with [`drawer_backdrop`] and the drawer panel child.
#[allow(dead_code)] // Consumed by narrow-window drawers (#53/#54).
pub(crate) fn drawer_shell(on_escape: impl Fn() + 'static) -> View {
    on_key_with(
        "escape",
        nsh_core::element::KeyOptions {
            when: nsh_core::keymap::When::Always,
            ..Default::default()
        },
        move |_| on_escape(),
    );
    view().absolute().inset_0().flex_row()
}

/// Dismissible backdrop covering the area outside a narrow-window drawer.
#[allow(dead_code)] // Consumed by narrow-window drawers (#53/#54).
pub(crate) fn drawer_backdrop(
    label: &'static str,
    scrim: bool,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let backdrop = button()
        .flex_1()
        .accessibility_label(label)
        .on_press(on_press);
    if scrim {
        backdrop.bg(tokens::drawer_scrim)
    } else {
        backdrop
    }
}

/// A quiet icon button that lives on a panel (not the dark shell).
pub fn panel_icon_button(
    glyph: impl IntoReactive<Icon>,
    label: &'static str,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    button()
        .on_press(on_press)
        .accessibility_label(Some(label.into()))
        .size(px(26.0))
        .items_center()
        .justify_center()
        .rounded(tokens::radius_control)
        .bg(tokens::transparent)
        .text_color(tokens::fg_muted)
        .hover(|s| {
            s.bg(tokens::control_hover)
                .text_color(tokens::fg_primary)
        })
        .active(|s| s.opacity(0.7).scale(press_scale(0.95)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
        .child(icon(glyph, px(14.0)))
}

/// Unstyled semantic text input wrapper so callers stay decoupled from `nsh_base`.
/// Exposes `.auto_correct(bool)` and all `nsh_base::Input` builders directly.
pub(crate) fn bare_input() -> nsh_base::Input {
    nsh_base::input()
}

/// Compact pill text field (30 pt minimum) for inline search, tags, and time inputs.
/// Call `.auto_correct(false)` for non-prose fields.
#[allow(dead_code)] // Consumed by inline search, tag, and time inputs (#53/#54).
pub(crate) fn compact_input_field(
    placeholder: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> nsh_base::Input {
    nsh_base::input()
        .value(value)
        .on_change(on_change)
        .placeholder(placeholder)
        .placeholder_color(|| color(tokens::muted_fg()))
        .caret_color(|| color(tokens::accent_ink()))
        .min_h(px(30.0))
        .py_0p5()
        .px_2()
        .text_size(px(13.0))
        .rounded(tokens::radius_row)
        .bg(tokens::control_bg)
        .border_1()
        .border_color(tokens::transparent)
        .focus(|s| s.border_color(tokens::accent))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .min_w(px(0.0))
}

/// Multi-line text input field for notes and task memos.
#[allow(dead_code)] // Consumed by task memo and quick-note composers (#53).
pub(crate) fn textarea_field(
    placeholder: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> nsh_base::Input {
    nsh_base::input()
        .value(value)
        .on_change(on_change)
        .placeholder(placeholder)
        .placeholder_color(|| color(tokens::muted_fg()))
        .caret_color(|| color(tokens::accent_ink()))
        .multiline(true)
        .text_size(px(13.0))
        .min_h(px(64.0))
        .p_2()
        .rounded(tokens::radius_row)
        .bg(tokens::control_bg)
        .border_1()
        .border_color(tokens::transparent)
        .focus(|s| s.border_color(tokens::accent))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .min_w(px(0.0))
}

/// The app's text field: 32 px pill on a control background.
/// Call `.auto_correct(false)` for non-prose fields (search, tags, filters, dates/times).
pub fn input_field(
    placeholder: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> nsh_base::Input {
    nsh_base::input()
        .value(value)
        .on_change(on_change)
        .placeholder(placeholder)
        .placeholder_color(|| color(tokens::muted_fg()))
        .caret_color(|| color(tokens::accent_ink()))
        .min_h(tokens::control_h())
        .py_1()
        .px_3()
        .text_size(px(13.0))
        .rounded(tokens::radius_control)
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

pub(crate) const DATE_CORRECTION: &str = "日期无效，请输入实际存在的日期（YYYY-MM-DD）。";

/// Keeps correction and save feedback next to its input without remounting it.
pub(crate) fn field_error(
    message: impl Fn() -> Option<&'static str> + Copy + 'static,
) -> impl IntoElement {
    when(
        move || message().is_some(),
        move || {
            text(move || message().unwrap_or_default())
                .text_size(px(12.0))
                .text_color(tokens::danger)
        },
    )
}

/// The same field plus an Enter-to-commit handler (quick capture boxes
/// and the Knowledge Base creation rows, where Enter commits). `field_ref`
/// carries the input (`nsh_base::input().element_ref`): Enter finalizes
/// an active IME composition here before `on_submit` runs, so `on_submit`
/// is the pure submit action and must not call `commit_composition()`
/// again. Callers whose commit button lives beside the field share the
/// same ref, calling `field_ref.commit_composition()` once in the button
/// handler before invoking that same `on_submit` action.
pub fn submit_field(
    placeholder: impl Into<String> + Clone + 'static,
    field_ref: &ElementRef,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
    on_submit: impl Fn(&str) + 'static,
) -> nsh_base::Input {
    let label: String = placeholder.into();
    let placeholder_text = label.clone();
    let field_ref = *field_ref;
    nsh_base::input()
        .element_ref(&field_ref)
        .value(value)
        .on_change(on_change)
        .on_submit(move |text: &str| {
            field_ref.commit_composition();
            on_submit(text);
        })
        .placeholder(move || placeholder_text.clone())
        .label(move || label.clone())
        .placeholder_color(|| color(tokens::muted_fg()))
        .caret_color(|| color(tokens::accent_ink()))
        .min_h(tokens::control_h())
        .py_1()
        .px_3()
        .text_size(px(13.0))
        .rounded(tokens::radius_control)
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

/// A rounded workbench panel (main canvas, right context panel).
pub fn panel() -> View {
    view()
        .flex_1()
        .rounded(tokens::radius_panel)
        .border_1()
        .border_color(tokens::border_subtle)
        .overflow_hidden()
        .bg(tokens::panel_bg)
        .min_w(px(0.0))
        .min_h(px(0.0))
}

/// A small label chip (a Task's Tag, `设计`).
pub fn chip(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .px_2()
        .py(px(1.0))
        .rounded(px(6.0))
        .bg(tokens::info_soft)
        .child(
            text(label)
                .text_size(px(11.0))
                .text_color(tokens::info),
        )
}

/// A red overdue badge (`逾期`).
pub fn overdue_badge() -> impl IntoElement {
    view()
        .px_1p5()
        .py(px(1.0))
        .rounded(px(6.0))
        .bg(tokens::accent_soft)
        .child(
            text("逾期")
                .text_size(px(11.0))
                .text_color(tokens::accent),
        )
}

/// The task circle: a quick checkbox that toggles `done ↔ todo`.
///
/// `checked` is the binding; `label` names the control for keyboard and
/// screen-reader users (and the headless tests).
pub fn task_circle<M>(
    checked: impl Fn() -> bool + Copy + 'static,
    label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_toggle: impl Fn() + 'static,
) -> nsh_base::CheckboxElement {
    nsh_base::checkbox()
        .checked(checked)
        .on_change(move |_: &bool| on_toggle())
        .accessibility_label(label)
        .size(px(20.0))
        .items_center()
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(move || {
            if checked() {
                tokens::positive()
            } else {
                tokens::border_default()
            }
        })
        .bg(move || {
            if checked() {
                tokens::positive()
            } else {
                tokens::transparent()
            }
        })
        .indicator_style(|s| s.size(px(16.0)).items_center().justify_center())
        .indicator(when(checked, || {
            icon(Icon::Check, px(12.0)).text_color(tokens::positive_foreground)
        }))
        .active(|s| s.opacity(0.8).scale(press_scale(0.9)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
}

/// An unstyled-by-design row in a grouped task list.
pub fn list_row() -> View {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .min_h(tokens::row_min_h())
        .rounded(tokens::radius_row)
        .hover(|s| s.bg(tokens::control_bg))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
}

/// A section heading inside a panel (`今天`, `收件箱`).
pub fn section_heading(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    text(label)
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens::fg_muted)
}

/// The centered empty state of an unused surface or unreleased view.
pub fn empty_state(
    title: impl IntoReactive<SharedString>,
    hint: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            text(title)
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens::fg_muted),
        )
        .child(
            text(hint)
                .text_size(px(13.0))
                .text_color(tokens::fg_muted),
        )
}

/// Floating compact capsule shown under the pointer while dragging a work
/// tab, Catalog Node, or kanban Task card.
pub fn drag_preview_capsule(
    glyph: impl IntoReactive<Icon>,
    label: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    view()
        .test_id("drag-preview-capsule")
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_3()
        .py_1()
        .min_h(px(28.0))
        .max_w(px(220.0))
        .rounded_full()
        .bg(tokens::panel_raised)
        .border_1()
        .border_color(tokens::border_default)
        .shadow_md()
        .child(icon(glyph, px(13.0)).text_color(tokens::accent_ink))
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens::fg_primary)
                .number_of_lines(1),
        )
}
