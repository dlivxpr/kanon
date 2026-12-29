//! Semantic theme tokens (docs/ui-design.md §5) and motion tokens (§6).
//!
//! Every color in presentation code comes from here — never a raw
//! literal. Custom tokens live in `theme.json` and are read by name;
//! each accessor wraps the lookup with an unmistakable fallback.
//! `AdaptiveColor` resolves light/dark at render time.

use nsh_base::{theme, tokens_of};
use nsh_core::Color;
use nsh_core::color::Hsla;
use nsh_core::element::{AdaptiveColor, FONT_SANS};
use nsh_core::prelude::*;

macro_rules! token {
    ($fn_name:ident, $name:literal, $fallback:ident) => {
        pub fn $fn_name() -> AdaptiveColor {
            theme().color($name).unwrap_or_else(|| theme().$fallback)
        }
    };
}

token!(shell_bg, "shell-bg", background);
token!(shell_surface, "shell-surface", muted);
token!(shell_surface_active, "shell-surface-active", secondary);
token!(shell_fg, "shell-fg", foreground);
token!(shell_muted, "shell-muted", muted_foreground);
token!(shell_border, "shell-border", border);
token!(brand_bg, "brand-bg", secondary);
token!(brand_fg, "brand-fg", secondary_foreground);
token!(panel_bg, "panel-bg", background);
token!(panel_subtle, "panel-subtle", muted);
token!(panel_raised, "panel-raised", card);
token!(daybreak_bg, "daybreak-bg", card);
token!(daybreak_art, "daybreak-art", muted_foreground);
token!(daybreak_fg, "daybreak-fg", foreground);
token!(control_bg, "control-bg", secondary);
token!(control_hover, "control-hover", accent);
token!(fg_primary, "fg-primary", foreground);
token!(fg_body, "fg-body", foreground);
token!(fg_muted, "fg-muted", muted_foreground);
token!(border_subtle, "border-subtle", border);
token!(border_default, "border-default", border);
token!(accent, "accent", primary);
token!(accent_ink, "accent-ink", ring);
token!(accent_soft, "accent-soft", secondary);
token!(positive, "positive", primary);
token!(
    positive_foreground,
    "positive-foreground",
    primary_foreground
);
token!(warning, "warning", primary);
token!(warning_soft, "warning-soft", secondary);
token!(info, "info", primary);
token!(info_soft, "info-soft", secondary);
token!(danger, "danger", destructive);

// ---------------------------------------------------------------------
// Main accent presets (docs/ui-design.md §5)
// ---------------------------------------------------------------------

/// The persistence key of the default accent preset: `theme.json`'s
/// shipped coral, what every surface draws until a choice is persisted.
pub const DEFAULT_ACCENT_KEY: &str = "coral";

/// The persistence key that subscribes the main accent to the OS accent color.
pub const SYSTEM_ACCENT_KEY: &str = "system";

/// A named main accent preset (docs/ui-design.md §5). The brand accent
/// is user data: each preset carries the three semantic accent tokens
/// for both schemes, plus a check-glyph color that stays readable on
/// the marker disc. Hex strings, parsed when applied.
pub struct AccentPreset {
    /// The workspace-preference value that selects this preset.
    pub key: &'static str,
    /// The settings label.
    pub label: &'static str,
    /// `accent`, both schemes: markers, discs and rings.
    pub marker: &'static str,
    /// `accent-ink` in light: text on the soft wash; the picker's ring.
    pub ink_light: &'static str,
    /// `accent-ink` in dark.
    pub ink_dark: &'static str,
    /// `accent-soft` in light: highlighted chips and selected rows.
    pub soft_light: &'static str,
    /// `accent-soft` in dark.
    pub soft_dark: &'static str,
    /// The picker's check glyph: contrasts with the marker.
    pub on_marker: &'static str,
}

/// The five presets of docs/ui-design.md §5, the default coral first.
/// The coral values equal `theme.json`'s shipped tokens, so selecting
/// it restores the palette the app ships with. Every `ink` meets WCAG AA
/// on its `soft` wash (4.5:1) in both schemes.
pub const ACCENT_PRESETS: [AccentPreset; 5] = [
    AccentPreset {
        key: "coral",
        label: "珊瑚红",
        marker: "#ff4f4f",
        ink_light: "#b92e2d",
        ink_dark: "#ff8c8c",
        soft_light: "#fdece9",
        soft_dark: "#332321",
        on_marker: "#26200f",
    },
    AccentPreset {
        key: "green",
        label: "语雀绿",
        marker: "#00b96b",
        ink_light: "#0a7646",
        ink_dark: "#93dcb8",
        soft_light: "#e4f6ed",
        soft_dark: "#193124",
        on_marker: "#26200f",
    },
    AccentPreset {
        key: "cobalt",
        label: "钴蓝",
        marker: "#3b82f6",
        ink_light: "#325fa5",
        ink_dark: "#a9c8fa",
        soft_light: "#eaf1fb",
        soft_dark: "#202a34",
        on_marker: "#26200f",
    },
    AccentPreset {
        key: "amber",
        label: "琥珀金",
        marker: "#d99026",
        ink_light: "#8a6220",
        ink_dark: "#e8bd7d",
        soft_light: "#f9f2e6",
        soft_dark: "#332c1b",
        on_marker: "#26200f",
    },
    AccentPreset {
        key: "violet",
        label: "紫罗兰",
        marker: "#7c5dfa",
        ink_light: "#5a48a7",
        ink_dark: "#cabcfc",
        soft_light: "#f0edfb",
        soft_dark: "#282635",
        on_marker: "#ffffff",
    },
];

/// The preset the key names, if it names one.
pub fn accent_preset(key: &str) -> Option<&'static AccentPreset> {
    ACCENT_PRESETS.iter().find(|preset| preset.key == key)
}

impl AccentPreset {
    /// `accent`: the marker color of both schemes.
    pub fn marker_color(&self) -> AdaptiveColor {
        let marker = preset_hex(self.marker);
        AdaptiveColor::new(marker, marker)
    }

    /// `accent-ink`: readable on the soft wash of each scheme.
    pub fn ink_color(&self) -> AdaptiveColor {
        AdaptiveColor::new(preset_hex(self.ink_light), preset_hex(self.ink_dark))
    }

    /// `accent-soft`: the highlighted wash of each scheme.
    pub fn soft_color(&self) -> AdaptiveColor {
        AdaptiveColor::new(preset_hex(self.soft_light), preset_hex(self.soft_dark))
    }

    /// The picker's check glyph: readable on the marker disc.
    pub fn on_marker_color(&self) -> AdaptiveColor {
        let on_marker = preset_hex(self.on_marker);
        AdaptiveColor::new(on_marker, on_marker)
    }
}

/// Parses a preset's hard-coded hex; a broken literal is a bug, not a
/// runtime condition, so it fails loudly.
fn preset_hex(value: &str) -> Hsla {
    Hsla::parse_hex(value).unwrap_or_else(|error| panic!("preset hex {value:?} parses: {error}"))
}

/// The app's shipped tokens of `theme.json` (what a `None` choice
/// restores); a broken theme file is a bug, but an absent restore source
/// must not wipe the live palette, so it stays `None`.
fn shipped_tokens() -> Option<nsh_core::element::Tokens> {
    tokens_of(Some(include_str!("../../theme.json"))).ok()
}

/// Clones the live tokens, lets `edit` change them, and installs them.
/// Every applied choice (accent preset, UI font, text size, density)
/// survives the others' apply calls — they share this one path.
/// Bindings that read the tokens re-run with the new values.
fn edit_tokens(edit: impl FnOnce(&mut nsh_core::element::Tokens)) {
    let mut tokens = nsh_core::element::tokens().as_ref().clone();
    edit(&mut tokens);
    nsh_core::element::set_tokens(tokens);
}

/// Derived `accent`, `accent-ink`, and `accent-soft` tokens for a system
/// accent color over a panel background.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemAccentTokens {
    pub accent: AdaptiveColor,
    pub ink: AdaptiveColor,
    pub soft: AdaptiveColor,
}

const LIGHT_SOFT_ALPHA: f32 = 0.14;
const DARK_SOFT_ALPHA: f32 = 0.22;
const WCAG_AA_CONTRAST: f32 = 4.5;

fn quantize_hsla(color: Hsla) -> Hsla {
    Hsla::from(Color::from(color))
}

fn meets_wcag_aa(foreground: Hsla, background: Hsla) -> bool {
    quantize_hsla(foreground).contrast_ratio(quantize_hsla(background)) >= WCAG_AA_CONTRAST
}

/// Derives a readable `accent-ink` in HSLA with per-scheme lightness
/// clamping and an explicit WCAG AA (>= 4.5:1) contrast check against
/// `against` (typically `accent-soft`), verified after 8-bit quantization.
fn derive_accent_ink(base: Hsla, against: Hsla, dark: bool) -> Hsla {
    let init_l = if dark {
        base.l.clamp(0.68, 0.84)
    } else {
        base.l.clamp(0.24, 0.42)
    };
    let candidate = Hsla {
        h: base.h,
        s: base.s,
        l: init_l,
        a: 1.0,
    };
    if meets_wcag_aa(candidate, against) {
        return candidate;
    }

    if dark {
        let mut lo = init_l;
        let mut hi = 1.0_f32;
        let mut best = None;
        for _ in 0..24 {
            let mid = 0.5 * (lo + hi);
            let probe = Hsla { l: mid, ..candidate };
            if meets_wcag_aa(probe, against) {
                best = Some(probe);
                hi = mid;
            } else {
                lo = mid;
            }
        }
        if let Some(found) = best {
            return found;
        }
        let extreme = Hsla { l: 1.0, ..candidate };
        if meets_wcag_aa(extreme, against) {
            extreme
        } else {
            quantize_hsla(against).readable_text()
        }
    } else {
        let mut lo = 0.0_f32;
        let mut hi = init_l;
        let mut best = None;
        for _ in 0..24 {
            let mid = 0.5 * (lo + hi);
            let probe = Hsla { l: mid, ..candidate };
            if meets_wcag_aa(probe, against) {
                best = Some(probe);
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if let Some(found) = best {
            return found;
        }
        let extreme = Hsla { l: 0.0, ..candidate };
        if meets_wcag_aa(extreme, against) {
            extreme
        } else {
            quantize_hsla(against).readable_text()
        }
    }
}

/// Derives `accent`, `accent-ink`, and `accent-soft` from an OS-reported
/// `AdaptiveColor` and the active `panel-bg`.
pub fn derive_system_accent(
    os_accent: AdaptiveColor,
    panel_bg: AdaptiveColor,
) -> SystemAccentTokens {
    let accent_light = if os_accent.light.a < 1.0 {
        panel_bg.light.blend(os_accent.light)
    } else {
        os_accent.light
    };
    let accent_dark = if os_accent.dark.a < 1.0 {
        panel_bg.dark.blend(os_accent.dark)
    } else {
        os_accent.dark
    };
    let accent = AdaptiveColor::new(accent_light, accent_dark);

    let soft_light = panel_bg.light.blend(accent_light.alpha(LIGHT_SOFT_ALPHA));
    let soft_dark = panel_bg.dark.blend(accent_dark.alpha(DARK_SOFT_ALPHA));
    let soft = AdaptiveColor::new(soft_light, soft_dark);

    let ink = AdaptiveColor::new(
        derive_accent_ink(accent_light, soft_light, false),
        derive_accent_ink(accent_dark, soft_dark, true),
    );

    SystemAccentTokens { accent, ink, soft }
}

fn restore_shipped_accent(tokens: &mut nsh_core::element::Tokens) {
    if let Some(shipped) = shipped_tokens() {
        for name in ["accent", "accent-ink", "accent-soft"] {
            if let Some(color) = shipped.color(name) {
                tokens.set_color(name, color);
            }
        }
    }
}

fn apply_system_accent_to(tokens: &mut nsh_core::element::Tokens, os_accent: Option<AdaptiveColor>) {
    if let Some(os_accent) = os_accent {
        let panel_bg = tokens
            .color("panel-bg")
            .or_else(|| shipped_tokens().and_then(|s| s.color("panel-bg")))
            .unwrap_or_else(|| AdaptiveColor::rgb(0xfdfdfb, 0x1c1e1a));
        let derived = derive_system_accent(os_accent, panel_bg);
        tokens.set_color("accent", derived.accent);
        tokens.set_color("accent-ink", derived.ink);
        tokens.set_color("accent-soft", derived.soft);
    } else {
        restore_shipped_accent(tokens);
    }
}

fn apply_accent_to(
    tokens: &mut nsh_core::element::Tokens,
    key: Option<&str>,
    os_accent: Option<AdaptiveColor>,
) {
    if key == Some(SYSTEM_ACCENT_KEY) {
        apply_system_accent_to(tokens, os_accent);
    } else if let Some(preset) = key.and_then(accent_preset) {
        tokens.set_color("accent", preset.marker_color());
        tokens.set_color("accent-ink", preset.ink_color());
        tokens.set_color("accent-soft", preset.soft_color());
    } else {
        restore_shipped_accent(tokens);
    }
}

/// Applies all token-backed appearance preferences in a single `set_tokens`
/// update so startup or multi-preference writes never clobber earlier queued
/// token edits within the same commit.
pub fn apply_theme_preferences(
    accent_key: Option<&str>,
    os_accent: Option<AdaptiveColor>,
    ui_font_key: Option<&str>,
    density_key: Option<&str>,
) {
    edit_tokens(|tokens| {
        apply_accent_to(tokens, accent_key, os_accent);
        apply_ui_font_to(tokens, ui_font_key);
        apply_density_to(tokens, density_key);
    });
}

// ---------------------------------------------------------------------
// Appearance settings: UI font, text size, density
// (applied through NSH engine font scale and theme tokens)
// ---------------------------------------------------------------------

/// The `density` number token: 0 comfortable, 1 compact.
pub const TOKEN_DENSITY: &str = "density";

/// A named text-size preset (`0.92` / `1.0` / `1.08` / follow system).
pub struct TextSizePreset {
    /// The workspace-preference value (`PREF_TEXT_SIZE`).
    pub key: &'static str,
    /// The settings label.
    pub label: &'static str,
    /// The engine `set_font_scale` value; `None` follows the OS/host scale.
    pub scale: Option<f32>,
}

/// The four choices in Settings Appearance, with default (`1.0`) first.
pub const TEXT_SIZE_PRESETS: [TextSizePreset; 4] = [
    TextSizePreset {
        key: "standard",
        label: "默认",
        scale: Some(1.0),
    },
    TextSizePreset {
        key: "small",
        label: "较小",
        scale: Some(0.92),
    },
    TextSizePreset {
        key: "large",
        label: "较大",
        scale: Some(1.08),
    },
    TextSizePreset {
        key: "system",
        label: "跟随系统",
        scale: None,
    },
];

/// The preset the key names; `None` and unknown keys are the default (`1.0`).
pub fn text_size_preset(key: Option<&str>) -> &'static TextSizePreset {
    key.and_then(|key| TEXT_SIZE_PRESETS.iter().find(|preset| preset.key == key))
        .unwrap_or(&TEXT_SIZE_PRESETS[0])
}

/// Applies the text-size preset named `key` via NSH's engine-level
/// `set_font_scale`; `None` or an unknown key keeps `1.0`, `"system"` passes
/// `None` so text scaling follows the host environment.
pub fn apply_text_size(key: Option<&str>) {
    set_font_scale(text_size_preset(key).scale);
}

/// The UI font choice (docs/kanon.html `fontFamily`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UiFont {
    /// The app ships with it: `theme.json`'s `font-sans` stack.
    System,
    /// The platform's rounded sans where it has one.
    Rounded,
    /// A serif reading face.
    Serif,
}

impl UiFont {
    /// The three choices in settings order (docs/kanon.html).
    pub const ALL: [UiFont; 3] = [UiFont::System, UiFont::Rounded, UiFont::Serif];

    /// The workspace-preference value (`PREF_UI_FONT`).
    pub const fn key(self) -> &'static str {
        match self {
            UiFont::System => "system",
            UiFont::Rounded => "rounded",
            UiFont::Serif => "serif",
        }
    }

    /// The settings label.
    pub const fn label(self) -> &'static str {
        match self {
            UiFont::System => "系统默认",
            UiFont::Rounded => "圆润无衬线",
            UiFont::Serif => "衬线阅读",
        }
    }

    /// The choice the key names; `None` and unknown keys are the system
    /// font (the shipped `theme.json` stack).
    pub fn from_key(key: Option<&str>) -> UiFont {
        match key {
            Some("rounded") => UiFont::Rounded,
            Some("serif") => UiFont::Serif,
            _ => UiFont::System,
        }
    }

    /// The `font-family` stack (docs/kanon.html `fontStacks`), resolved
    /// by the platform best-available first.
    pub fn family(self) -> &'static str {
        match self {
            UiFont::System => {
                "\"PingFang SC\", \"Microsoft YaHei\", -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif"
            }
            UiFont::Rounded => {
                "ui-rounded, \"SF Pro Rounded\", \"PingFang SC\", \"Hiragino Sans GB\", \"Microsoft YaHei\", sans-serif"
            }
            UiFont::Serif => {
                "\"Songti SC\", \"Noto Serif SC\", Georgia, \"Times New Roman\", serif"
            }
        }
    }
}

fn apply_ui_font_to(tokens: &mut nsh_core::element::Tokens, key: Option<&str>) {
    let family = match UiFont::from_key(key) {
        UiFont::System => {
            match shipped_tokens().and_then(|shipped| shipped.font(FONT_SANS).cloned()) {
                Some(shipped) => shipped,
                // theme.json unreadable: keep whatever stack is live.
                None => return,
            }
        }
        font => font.family().into(),
    };
    tokens.set_font(FONT_SANS, family);
}

/// The density choice (docs/kanon.html `density`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Comfortable,
    Compact,
}

impl Density {
    /// The two choices in settings order (docs/kanon.html).
    pub const ALL: [Density; 2] = [Density::Comfortable, Density::Compact];

    /// The workspace-preference value (`PREF_DENSITY`).
    pub const fn key(self) -> &'static str {
        match self {
            Density::Comfortable => "comfortable",
            Density::Compact => "compact",
        }
    }

    /// The settings label.
    pub const fn label(self) -> &'static str {
        match self {
            Density::Comfortable => "舒适",
            Density::Compact => "紧凑",
        }
    }

    /// The choice the key names; `None` and unknown keys are comfortable.
    pub fn from_key(key: Option<&str>) -> Density {
        match key {
            Some("compact") => Density::Compact,
            _ => Density::Comfortable,
        }
    }
}

fn apply_density_to(tokens: &mut nsh_core::element::Tokens, key: Option<&str>) {
    let compact = Density::from_key(key) == Density::Compact;
    tokens.set_number(TOKEN_DENSITY, if compact { 1.0 } else { 0.0 });
}

/// The live density (comfortable until a choice is applied). Bindings
/// re-run.
pub fn density() -> Density {
    match theme().number(TOKEN_DENSITY) {
        Some(1.0) => Density::Compact,
        _ => Density::Comfortable,
    }
}

/// Whether the density setting is compact; for `style_when`/`when`.
pub fn is_compact() -> impl Fn() -> bool + Copy + 'static {
    move || density() == Density::Compact
}

/// Buttons and input fields (docs/ui-design.md §5.2): 32 pt standard,
/// 28 pt compact.
pub fn control_h() -> impl Fn() -> Points + Copy + 'static {
    move || {
        px(if density() == Density::Compact {
            28.0
        } else {
            32.0
        })
    }
}

/// Task and list rows (docs/ui-design.md §5.2): 50 pt standard,
/// 42 pt compact.
pub fn row_min_h() -> impl Fn() -> Points + Copy + 'static {
    move || {
        px(if density() == Density::Compact {
            42.0
        } else {
            50.0
        })
    }
}

/// Sidebar nav and catalog rows (docs/ui-design.md §5.2: 32–34 pt
/// standard; docs/kanon.html compact side items 28 pt).
pub fn side_row_h() -> impl Fn() -> Points + Copy + 'static {
    move || {
        px(if density() == Density::Compact {
            28.0
        } else {
            32.0
        })
    }
}

pub fn overlay() -> AdaptiveColor {
    shell_bg().opacity(0.48)
}

/// Base window/surface background (`theme().background`).
#[allow(dead_code)] // Consumed by src/lib.rs error fallback (#53/#54).
pub fn background() -> AdaptiveColor {
    theme().background
}

/// Fully transparent color derived from the active background token.
pub fn transparent() -> AdaptiveColor {
    theme().background.opacity(0.0)
}

/// Translucent backdrop scrim behind narrow-window overlay drawers.
#[allow(dead_code)] // Consumed by narrow-window catalog drawers (#54).
pub fn drawer_scrim() -> AdaptiveColor {
    theme().background.opacity(0.35)
}

/// Elevated card surface (`theme().card`).
#[allow(dead_code)] // Consumed by feature cards and popovers (#53/#54).
pub fn card_bg() -> AdaptiveColor {
    theme().card
}

/// Floating popover, menu, and tooltip surface (`theme().popover`).
pub fn popover_bg() -> AdaptiveColor {
    theme().popover
}

/// Foreground drawn on [`popover_bg`] (`theme().popover_foreground`).
pub fn popover_fg() -> AdaptiveColor {
    theme().popover_foreground
}

/// Muted base foreground (`theme().muted_foreground`), used for placeholders.
pub fn muted_fg() -> AdaptiveColor {
    theme().muted_foreground
}

/// Foreground drawn on primary/danger solid fills (`theme().primary_foreground`).
pub fn primary_fg() -> AdaptiveColor {
    theme().primary_foreground
}

/// Base destructive color (`theme().destructive`).
#[allow(dead_code)] // Consumed by src/lib.rs error fallback (#53/#54).
pub fn destructive() -> AdaptiveColor {
    theme().destructive
}

/// Base control corner radius (`theme().radius`).
pub fn radius_control() -> Points {
    theme().radius
}

/// A radius token in points (e.g. `radius-card` = 12).
pub fn radius(token: &str, fallback: f32) -> Points {
    px(theme().number(token).unwrap_or(fallback))
}

/// The main panel corner (`radius-panel` = 14).
pub fn radius_panel() -> Points {
    radius("radius-panel", 14.0)
}

/// Cards, popups and date cells (`radius-card` = 12).
pub fn radius_card() -> Points {
    radius("radius-card", 12.0)
}

/// Sidebar rows, tabs, list rows (`radius-row` = 8).
pub fn radius_row() -> Points {
    radius("radius-row", 8.0)
}

// ---------------------------------------------------------------------
// Motion tokens (docs/ui-design.md §6.1)
// ---------------------------------------------------------------------

/// Hover washes, icon color swaps.
pub const MOTION_INSTANT_MS: f32 = 120.0;
/// Press scales, checkbox checks, tab open/close.
pub const MOTION_FAST_MS: f32 = 180.0;

/// A transition duration that collapses to instant under
/// `prefers-reduced-motion`.
pub fn ms(duration: f32) -> impl Fn() -> f32 + 'static {
    move || if reduce_motion() { 0.0 } else { duration }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quantized(c: Hsla) -> Hsla {
        Hsla::from(Color::from(c))
    }

    #[test]
    fn text_size_presets_include_system_and_preserve_default() {
        assert_eq!(text_size_preset(None).key, "standard");
        assert_eq!(text_size_preset(None).scale, Some(1.0));
        assert_eq!(text_size_preset(Some("standard")).scale, Some(1.0));
        assert_eq!(text_size_preset(Some("small")).scale, Some(0.92));
        assert_eq!(text_size_preset(Some("large")).scale, Some(1.08));
        assert_eq!(text_size_preset(Some("system")).key, "system");
        assert_eq!(text_size_preset(Some("system")).scale, None);
    }

    #[test]
    fn system_accent_derivation_meets_wcag_aa_across_edge_case_hues() {
        let panel_bg = AdaptiveColor::rgb(0xfdfdfb, 0x1c1e1a);
        let edge_cases = [
            ("bright_yellow", AdaptiveColor::rgb(0xffff00, 0xffff00)),
            ("pale_pastel", AdaptiveColor::rgb(0xfde2e4, 0xe0f2fe)),
            ("dark_navy", AdaptiveColor::rgb(0x0a192f, 0x000080)),
            ("neon_cyan", AdaptiveColor::rgb(0x00ffff, 0x00ffff)),
            ("pure_white", AdaptiveColor::rgb(0xffffff, 0xffffff)),
            ("pure_black", AdaptiveColor::rgb(0x000000, 0x000000)),
            ("mid_gray", AdaptiveColor::rgb(0x808080, 0x808080)),
        ];

        for (name, os_accent) in edge_cases {
            let derived = derive_system_accent(os_accent, panel_bg);
            assert_eq!(derived.accent, os_accent, "{name}: accent preserves OS color");

            let light_contrast =
                quantized(derived.ink.light).contrast_ratio(quantized(derived.soft.light));
            assert!(
                light_contrast >= 4.5,
                "{name}: light ink contrast {light_contrast:.2} < 4.5 (ink={}, soft={})",
                derived.ink.light.to_hex(),
                derived.soft.light.to_hex()
            );

            let dark_contrast =
                quantized(derived.ink.dark).contrast_ratio(quantized(derived.soft.dark));
            assert!(
                dark_contrast >= 4.5,
                "{name}: dark ink contrast {dark_contrast:.2} < 4.5 (ink={}, soft={})",
                derived.ink.dark.to_hex(),
                derived.soft.dark.to_hex()
            );

            assert_eq!(
                derived.soft.light,
                panel_bg.light.blend(os_accent.light.alpha(0.14)),
                "{name}: light soft is ~14% wash over panel_bg"
            );
            assert_eq!(
                derived.soft.dark,
                panel_bg.dark.blend(os_accent.dark.alpha(0.22)),
                "{name}: dark soft is ~22% wash over panel_bg"
            );
        }
    }

    #[test]
    fn shipped_presets_also_meet_wcag_aa() {
        for preset in ACCENT_PRESETS {
            let ink = preset.ink_color();
            let soft = preset.soft_color();
            let light_contrast = quantized(ink.light).contrast_ratio(quantized(soft.light));
            let dark_contrast = quantized(ink.dark).contrast_ratio(quantized(soft.dark));
            assert!(
                light_contrast >= 4.5,
                "{} light contrast {light_contrast:.2} < 4.5",
                preset.key
            );
            assert!(
                dark_contrast >= 4.5,
                "{} dark contrast {dark_contrast:.2} < 4.5",
                preset.key
            );
        }
    }
}
