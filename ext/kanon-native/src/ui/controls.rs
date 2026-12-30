//! Retained styled controls for [`DocumentCanvas`](crate::document::canvas::DocumentCanvas).

pub(crate) use nsh_base::PopoverEvent;
use nsh_base::button;
pub use nsh_base::{ButtonElement, PopoverElement};
use nsh_core::prelude::*;

use super::chrome::{Icon, icon};
use super::motion::press_scale;
use super::theme as tokens;

/// The visual variants retained for [`DocumentCanvas`](crate::document::canvas::DocumentCanvas).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Positive actions (save, update).
    Positive,
    /// A quiet control on a panel background.
    Soft,
}

/// The app's button.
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

/// The app's button with a reactive label binding (avoids row-body snapshots in `each`).
pub(crate) fn app_button_reactive(
    kind: ButtonKind,
    label: impl Fn() -> String + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    button_base(kind, on_press)
        .accessibility_label(move || Some(SharedString::from(label())))
        .child(
            text(label)
                .text_size(px(13.0))
                .text_color(move || fg_of(kind)),
        )
}

fn fg_of(kind: ButtonKind) -> nsh_core::element::AdaptiveColor {
    match kind {
        ButtonKind::Positive => tokens::positive_foreground(),
        ButtonKind::Soft => tokens::fg_primary(),
    }
}

fn bg_of(kind: ButtonKind) -> nsh_core::element::AdaptiveColor {
    match kind {
        ButtonKind::Positive => tokens::positive(),
        ButtonKind::Soft => tokens::control_bg(),
    }
}

fn hover_bg_of(kind: ButtonKind) -> nsh_core::element::AdaptiveColor {
    match kind {
        ButtonKind::Positive => tokens::positive(),
        ButtonKind::Soft => tokens::control_hover(),
    }
}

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
        .active(|s| s.opacity(0.85).scale(press_scale(0.97)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .disabled_style(|s| s.opacity(0.5))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
}

/// Unstyled semantic button wrapper for custom rows, cards, cells, and disclosures.
pub(crate) fn bare_button() -> ButtonElement {
    button()
}

/// Shared popup surface chrome for menus and popovers.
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

/// Base styled row for popup menu items.
pub(crate) fn app_menu_item_row() -> nsh_base::MenuItemElement {
    nsh_base::menu_item()
        .px_3()
        .py_2()
        .rounded(tokens::radius_row)
        .hover(|s| s.bg(tokens::control_hover))
        .focus(|s| s.bg(tokens::control_hover))
        .active(|s| s.bg(tokens::control_bg))
}

/// Square inline checkbox for Document Checklist Items.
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
        .rounded(tokens::radius_row)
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

/// A quiet icon button that lives on a panel.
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
        .hover(|s| s.bg(tokens::control_hover).text_color(tokens::fg_primary))
        .active(|s| s.opacity(0.7).scale(press_scale(0.95)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
        .child(icon(glyph, px(14.0)))
}

/// Unstyled semantic text input wrapper so callers stay decoupled from `nsh_base`.
pub(crate) fn bare_input() -> nsh_base::Input {
    nsh_base::input()
}

/// The app's text field: 32 px pill on a control background.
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

/// A small label chip.
pub fn chip(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .px_2()
        .py(px(1.0))
        .rounded(tokens::radius_row)
        .bg(tokens::info_soft)
        .child(text(label).text_size(px(11.0)).text_color(tokens::info))
}

/// The task circle: a quick checkbox that toggles `done ↔ todo`.
pub fn task_circle<M>(
    checked: impl Fn() -> bool + Copy + 'static,
    label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_toggle: impl Fn() + 'static,
) -> nsh_base::CheckboxElement {
    let pulse = animated_value(1.0);
    nsh_base::checkbox()
        .checked(checked)
        .on_change(move |next: &bool| {
            if *next && !reduce_motion() {
                pulse.set(0.82);
                let _ = pulse.spring(
                    1.0,
                    nsh_core::element::Spring::new(tokens::MOTION_FAST_MS).damping_ratio(0.6),
                );
            } else {
                pulse.set(1.0);
            }
            on_toggle();
        })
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
            let enter = super::motion::check_enter();
            icon(Icon::Check, px(12.0))
                .text_color(tokens::positive_foreground)
                .bind_motion(&enter)
        }))
        .bind_scale(&pulse)
        .active(|s| s.opacity(0.8).scale(press_scale(0.9)))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
        .transition_colors()
        .transition_transform()
        .duration(tokens::ms(tokens::MOTION_FAST_MS))
}

/// An empty-state block.
pub fn empty_state(
    title: impl IntoReactive<SharedString>,
    hint: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    view()
        .py_8()
        .gap_1()
        .items_center()
        .child(text(title).text_size(px(14.0)).text_color(tokens::fg_muted))
        .child(text(hint).text_size(px(12.0)).text_color(tokens::fg_muted))
}
