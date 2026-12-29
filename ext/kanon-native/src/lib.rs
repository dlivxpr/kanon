//! Kanon native module (`kanon-native`).
//!
//! Exports only the hybrid Rust boundary to TSX:
//! - [`document::canvas::DocumentCanvas`] — rich-text Document reading/editing canvas
//! - [`bridge::KanonRuntime`] — stateless platform, theme token, and audio helpers
//! - [`bridge::KanonWorkspace`] — SQLite workspace class, reactive signals, and editor lock coordination

pub mod bridge;
mod clock;
mod document;
pub mod domain;
mod sound;
mod text_import;
mod ui;

use nsh_core::prelude::*;

/// The NSH native module that exports Kanon's Rust components, modules, and classes to TSX.
#[native_module("kanon-native")]
fn native(registry: &mut Registry) {
    registry
        .register::<document::canvas::DocumentCanvas>()
        .module::<bridge::KanonRuntime>()
        .class::<bridge::KanonWorkspace>();
}
