//! Stateless runtime helpers exported to TSX as `KanonRuntime`.

use std::path::PathBuf;

use nsh_core::color::Hsla;
use nsh_core::element::AdaptiveColor;
use nsh_core::platform::{Appearance, Locale};
use nsh_core::prelude::*;

use crate::document::templates::TEMPLATES;
use crate::sound::completion_tone_wav;
use crate::ui::theme::{
    ACCENT_PRESETS, TEXT_SIZE_PRESETS, apply_text_size, apply_theme_preferences,
    derive_system_accent as theme_derive_system_accent,
};

use super::dto::{
    AccentPresetDto, AdaptiveHexDto, AppearanceOptionsDto, ColorSchemeMode, DerivedAccentDto,
    DocumentTemplateDto, TextSizePresetDto,
};

/// Stateless platform and appearance runtime module for Kanon.
#[module]
pub struct KanonRuntime;

#[module]
impl KanonRuntime {
    /// Resolves the default on-disk SQLite workspace path.
    ///
    /// Honors `KANON_WORKSPACE_PATH` when set, otherwise falls back to the
    /// host runner's app data directory (`<data_dir>/workspace.sqlite3`).
    /// Returns `null` when the host has no data directory (such as on the web),
    /// letting callers open an in-memory DB. Note that NSH 0.12 supplies a
    /// non-null `data_dir()` in headless test runs as well, so tests that want
    /// isolation must set `KANON_WORKSPACE_PATH` or pass an explicit path /
    /// override (such as `null` for an in-memory DB).
    pub fn default_workspace_path() -> Option<String> {
        if let Some(explicit) = std::env::var_os("KANON_WORKSPACE_PATH")
            && !explicit.is_empty()
        {
            return Some(PathBuf::from(explicit).to_string_lossy().into_owned());
        }
        nsh_core::data_dir().map(|dir| dir.join("workspace.sqlite3").to_string_lossy().into_owned())
    }

    /// Pins the active engine locale to `zh-CN` so platform text engines
    /// shape Simplified Chinese Han glyph variants regardless of host OS language.
    pub fn pin_locale(cx: &mut ModuleCx) {
        cx.set_locale(Locale::parse("zh-CN"));
    }

    /// Overrides the active color scheme (`system`, `light`, or `dark`).
    pub fn set_color_scheme(scheme: ColorSchemeMode, cx: &mut ModuleCx) {
        let appearance = match scheme {
            ColorSchemeMode::System => Appearance::System,
            ColorSchemeMode::Light => Appearance::Light,
            ColorSchemeMode::Dark => Appearance::Dark,
        };
        cx.set_color_scheme(appearance);
    }

    /// Applies accent, UI font, density, and text-size preferences atomically
    /// through the engine token store so both TSX Tailwind tokens and Rust views
    /// refresh simultaneously.
    pub fn apply_appearance(options: AppearanceOptionsDto, _cx: &mut ModuleCx) {
        let os_accent = nsh_core::element::accent_color();
        apply_theme_preferences(
            options.accent_key.as_deref(),
            os_accent,
            options.ui_font_key.as_deref(),
            options.density_key.as_deref(),
        );
        if options.text_size_key.is_some() {
            apply_text_size(options.text_size_key.as_deref());
        }
    }

    /// Applies a text-size preset (`standard`, `small`, `large`, or `system`)
    /// through the engine font-scale API.
    pub fn apply_text_size(key: Option<String>, _cx: &mut ModuleCx) {
        apply_text_size(key.as_deref());
    }

    /// Returns the starter Document templates shared by the template center
    /// and empty Document canvas.
    pub fn document_templates() -> Vec<DocumentTemplateDto> {
        TEMPLATES
            .iter()
            .map(|tpl| DocumentTemplateDto {
                title: tpl.title.to_owned(),
                sections: tpl.sections.iter().map(|s| (*s).to_owned()).collect(),
                markdown: tpl.markdown(),
            })
            .collect()
    }

    /// Returns the five curated main accent presets.
    pub fn accent_presets() -> Vec<AccentPresetDto> {
        ACCENT_PRESETS
            .iter()
            .map(|p| AccentPresetDto {
                key: p.key.to_owned(),
                label: p.label.to_owned(),
                marker: p.marker.to_owned(),
                ink_light: p.ink_light.to_owned(),
                ink_dark: p.ink_dark.to_owned(),
                soft_light: p.soft_light.to_owned(),
                soft_dark: p.soft_dark.to_owned(),
                on_marker: p.on_marker.to_owned(),
            })
            .collect()
    }

    /// Returns the four text-size presets (`standard`, `small`, `large`, `system`).
    pub fn text_size_presets() -> Vec<TextSizePresetDto> {
        TEXT_SIZE_PRESETS
            .iter()
            .map(|p| TextSizePresetDto {
                key: p.key.to_owned(),
                label: p.label.to_owned(),
                scale: p.scale.map(f64::from),
            })
            .collect()
    }

    /// Derives WCAG AA (`>= 4.5:1`) `accent`, `accent-ink`, and `accent-soft`
    /// hex tokens from a supplied OS accent color pair.
    pub fn derive_system_accent(
        os_light: String,
        os_dark: String,
        panel_light: Option<String>,
        panel_dark: Option<String>,
    ) -> Result<DerivedAccentDto, String> {
        let light = parse_hex(&os_light)?;
        let dark = parse_hex(&os_dark)?;
        let bg_light = parse_hex(panel_light.as_deref().unwrap_or("#fdfdfb"))?;
        let bg_dark = parse_hex(panel_dark.as_deref().unwrap_or("#1c1e1a"))?;
        let derived = theme_derive_system_accent(
            AdaptiveColor::new(light, dark),
            AdaptiveColor::new(bg_light, bg_dark),
        );
        Ok(DerivedAccentDto {
            accent: adaptive_to_hex(derived.accent),
            ink: adaptive_to_hex(derived.ink),
            soft: adaptive_to_hex(derived.soft),
        })
    }

    /// Reads the host operating system's current accent color as hex, or `null`
    /// when unavailable.
    pub fn system_accent_color(_cx: &mut ModuleCx) -> Option<AdaptiveHexDto> {
        nsh_core::element::accent_color().map(adaptive_to_hex)
    }

    /// Synthesizes the completion tone as a 16-bit mono PCM WAV byte array.
    pub fn completion_sound_wav() -> Vec<u8> {
        completion_tone_wav()
    }

    /// Synthesizes and plays the soft task-completion tone asynchronously.
    ///
    /// Failures (missing audio device or capability) are logged and ignored.
    pub fn play_completion_sound(_cx: &mut ModuleCx) {
        let bytes = completion_tone_wav();
        spawn(async move {
            match load_sound(SoundSource::Bytes(bytes.into())).await {
                Ok(sound) => sound.play(1.0, 1.0),
                Err(error) => log::debug!("completion sound unavailable: {error}"),
            }
        });
    }
}

fn parse_hex(value: &str) -> Result<Hsla, String> {
    Hsla::parse_hex(value).map_err(|err| format!("[InvalidColor] invalid hex {value:?}: {err}"))
}

fn hsla_to_hex(color: Hsla) -> String {
    let packed = nsh_core::Color::from(color).0;
    format!(
        "#{:02x}{:02x}{:02x}",
        (packed >> 24) & 0xff,
        (packed >> 16) & 0xff,
        (packed >> 8) & 0xff
    )
}

fn adaptive_to_hex(color: AdaptiveColor) -> AdaptiveHexDto {
    AdaptiveHexDto {
        light: hsla_to_hex(color.light),
        dark: hsla_to_hex(color.dark),
    }
}
