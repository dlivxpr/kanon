//! Retained SVG icon family for [`DocumentCanvas`](crate::document::canvas::DocumentCanvas).

use nsh_base::tooltip;
use nsh_core::{
    PointerEvents,
    element::{ImageSrc, Svg},
    prelude::*,
};

use super::theme as tokens;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Close,
    Tasks,
    Note,
    Document,
    Up,
    Down,
    Right,
    Check,
    Links,
    Undo,
    Redo,
    Heading,
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    CodeBlock,
    Bullets,
    Ordered,
    Quote,
    Table,
    Divider,
    ClearFormat,
    More,
    Callout,
    Image,
    Attachment,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    Palette,
    Superscript,
    Subscript,
    Indent,
    Outdent,
    Paintbrush,
    Copy,
}

nsh_core::static_reactive!(Icon: Icon);

impl Icon {
    fn markup(self) -> &'static str {
        macro_rules! svg {
            ($shapes:literal) => { concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#, $shapes, "</svg>") };
        }
        match self {
            Self::Right => svg!(r#"<path d="m9 18 6-6-6-6"/>"#),
            Self::Up => svg!(r#"<path d="m18 15-6-6-6 6"/>"#),
            Self::Down => svg!(r#"<path d="m6 9 6 6 6-6"/>"#),
            Self::Check => svg!(r#"<path d="m5 12 5 5L20 7"/>"#),
            Self::Links => svg!(
                r#"<path d="M10 13a5 5 0 0 0 7.5.5l2.5-2.5a5 5 0 0 0-7-7L11.5 5.5M14 11a5 5 0 0 0-7.5-.5L4 13a5 5 0 0 0 7 7l1.5-1.5"/>"#
            ),
            Self::Plus => svg!(r#"<path d="M12 5v14M5 12h14"/>"#),
            Self::Close => svg!(r#"<path d="m6 6 12 12M18 6 6 18"/>"#),
            Self::Tasks => svg!(
                r#"<rect x="3" y="3" width="18" height="18" rx="3"/><path d="m7 12 3 3 7-7"/>"#
            ),
            Self::Note => svg!(r#"<path d="M4 5h16M4 10h16M4 15h10M4 20h7"/>"#),
            Self::Document => svg!(r#"<path d="M5 3h9l5 5v13H5Zm9 0v6h5M8 13h8m-8 4h6"/>"#),
            Self::Undo => svg!(r#"<path d="M9 6 4 11l5 5M4 11h10a5 5 0 0 1 5 5v2"/>"#),
            Self::Redo => svg!(r#"<path d="m15 6 5 5-5 5m5-5H10a5 5 0 0 0-5 5v2"/>"#),
            Self::Heading => svg!(r#"<path d="M5 5v14M19 5v14M5 12h14"/>"#),
            Self::Bold => {
                svg!(r#"<path d="M6 4h7a4 4 0 0 1 0 8H6V4Zm0 8h8a4 4 0 0 1 0 8H6v-8Z"/>"#)
            }
            Self::Italic => svg!(r#"<path d="M11 4h8M5 20h8m2-16L9 20"/>"#),
            Self::Underline => svg!(r#"<path d="M6 4v8a6 6 0 0 0 12 0V4M4 21h16"/>"#),
            Self::Strike => svg!(
                r#"<path d="M17 6a7 7 0 0 0-5-2c-3 0-5 1.5-5 4m10 8c0 2.5-2 4-5 4a8 8 0 0 1-6-2M3 12h18"/>"#
            ),
            Self::Code => svg!(r#"<path d="m8 7-5 5 5 5m8-10 5 5-5 5m-3-13-2 16"/>"#),
            Self::CodeBlock => svg!(
                r#"<rect x="2.5" y="4" width="19" height="16" rx="2"/><path d="m9 9-3 3 3 3m6-6 3 3-3 3"/>"#
            ),
            Self::Bullets => {
                svg!(r#"<path d="M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01"/>"#)
            }
            Self::Ordered => svg!(
                r#"<path d="M9 6h11M9 12h11M9 18h11M3.5 5l1-1v5m-1 4c0-1.5 3-1.5 3 0 0 1-3 2-3 4h3"/>"#
            ),
            Self::Quote => svg!(
                r#"<path d="M10 6H5a2 2 0 0 0-2 2v5h5c0 2-1 4-3 5m16-12h-5a2 2 0 0 0-2 2v5h5c0 2-1 4-3 5"/>"#
            ),
            Self::Table => svg!(
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 10h18M3 15h18M10 4v16"/>"#
            ),
            Self::Divider => svg!(r#"<path d="M3 12h18"/>"#),
            Self::ClearFormat => svg!(r#"<path d="M4 5h15M12 5 8 16m-4 4h5m6-5 5 5m0-5-5 5"/>"#),
            Self::More => svg!(r#"<path d="M5 12h.01M12 12h.01M19 12h.01"/>"#),
            Self::Callout => svg!(
                r#"<path d="M9 18h6M10 22h4M12 2a7 7 0 0 0-4 12.7c.6.5 1 1.2 1 2h6c0-.8.4-1.5 1-2A7 7 0 0 0 12 2Z"/>"#
            ),
            Self::Image => svg!(
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="m21 15-4.5-4.5L7 20"/>"#
            ),
            Self::Attachment => svg!(
                r#"<path d="m21.4 11.1-8.5 8.5a5 5 0 0 1-7.1-7.1l9.2-9.2a3.3 3.3 0 0 1 4.7 4.7l-9.2 9.2a1.7 1.7 0 0 1-2.4-2.4l8.5-8.5"/>"#
            ),
            Self::AlignLeft => svg!(r#"<path d="M4 6h16M4 12h10M4 18h14"/>"#),
            Self::AlignCenter => svg!(r#"<path d="M4 6h16M7 12h10M5 18h14"/>"#),
            Self::AlignRight => svg!(r#"<path d="M4 6h16M10 12h10M6 18h14"/>"#),
            Self::AlignJustify => svg!(r#"<path d="M4 6h16M4 12h16M4 18h16"/>"#),
            Self::Palette => svg!(
                r#"<path d="M12 3a9 9 0 1 0 0 18 2 2 0 0 0 2-2v-.5a1.5 1.5 0 0 1 1.5-1.5H17a4 4 0 0 0 4-4A9 9 0 0 0 12 3Z"/><circle cx="8" cy="11" r="1"/><circle cx="12" cy="7.5" r="1"/><circle cx="16" cy="10" r="1"/>"#
            ),
            Self::Superscript => svg!(
                r#"<path d="m4 19 8-8m0 8-8-8M20 12h-4c0-1.5.4-2 1.5-2.5S20 8.3 20 7a2 2 0 0 0-4 0"/>"#
            ),
            Self::Subscript => svg!(
                r#"<path d="m4 5 8 8m0-8-8 8M20 20h-4c0-1.5.4-2 1.5-2.5S20 16.3 20 15a2 2 0 0 0-4 0"/>"#
            ),
            Self::Indent => svg!(r#"<path d="M3 8h18M11 12h10M11 16h10M3 20h18M3 12l4 2-4 2Z"/>"#),
            Self::Outdent => {
                svg!(r#"<path d="M3 8h18M11 12h10M11 16h10M3 20h18M7 12l-4 2 4 2Z"/>"#)
            }
            Self::Paintbrush => svg!(
                r#"<path d="M18.4 2.6a2 2 0 0 1 3 3L12 15l-4 1 1-4Z"/><path d="M9 12a4 4 0 0 0-4 4c0 1.5-.8 2.5-2 3 2.5 1 6 0 7-2a4 4 0 0 0-1-5Z"/>"#
            ),
            Self::Copy => svg!(
                r#"<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#
            ),
        }
    }
}

pub fn icon(glyph: impl IntoReactive<Icon>, size: Points) -> Svg {
    svg(glyph
        .into_reactive()
        .map(|g| ImageSrc::svg_markup(g.markup())))
    .size(size)
    .flex_shrink(0.0)
    .pointer_events(PointerEvents::None)
}

pub fn hint(label: impl IntoReactive<SharedString>) -> nsh_base::TooltipElement {
    tooltip()
        .placement(Placement::Bottom)
        .px_2()
        .py_1()
        .rounded(tokens::radius_row)
        .border_1()
        .border_color(tokens::border_default)
        .bg(tokens::popover_bg)
        .child(
            text(label)
                .allow_font_scaling(false)
                .text_size(px(12.0))
                .text_color(tokens::popover_fg),
        )
}
