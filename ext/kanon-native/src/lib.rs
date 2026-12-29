//! Kanon: a local-first knowledge base, tasks and projects desktop app.
//!
//! `ext/kanon-native/src/lib.rs` keeps only the module lines, the
//! `#[native_module("kanon-native")]` export and the temporary legacy root
//! component during the hybrid TSX + Rust migration; the domain lives in
//! `domain/`, the styled control layer in `ui/`, and the workbench shell in
//! `shell/`.

pub mod bridge;
mod desktop;
mod document;
pub mod domain;
mod kb;
mod projects;
mod shell;
mod tasks;
mod today;
mod ui;
mod upcoming;

use std::path::Path;
use std::sync::Arc;

use nsh_core::prelude::*;

use domain::{Clock, FixedClock, LocalDateTime, Workspace, WorkspaceError};

/// How the temporary legacy root learns where its workspace lives and what time it is.
///
/// Headless roots without a host data directory use an isolated workspace.
/// Desktop runners keep their workspace on disk; tests may supply a path
/// and a fixed local datetime explicitly.
#[derive(Clone, PartialEq, Props)]
pub struct AppProps {
    /// The workspace SQLite file, or `None` for in-memory.
    pub workspace_path: Prop<Option<String>>,
    /// A fixed local datetime `YYYY-MM-DD HH:MM` (deterministic tests),
    /// or `None` for the host's manual clock or the system clock.
    pub fixed_now: Prop<Option<String>>,
}

/// The NSH native module that exports Kanon's Rust components, modules, and classes to TSX.
#[native_module("kanon-native")]
fn native(registry: &mut Registry) {
    registry
        .register::<LegacyApp>()
        .register::<bridge::LegacyRouteView>()
        .register::<document::canvas::DocumentCanvas>()
        .module::<bridge::KanonRuntime>()
        .class::<bridge::KanonWorkspace>();
}

/// The temporary legacy workbench root mounted by `App.tsx` during the hybrid migration.
///
/// Owns its own desktop main window until the shell window moves to TSX.
#[component]
pub fn LegacyApp(props: AppProps) -> impl IntoElement {
    // Pin the active locale so the platform text engines shape Simplified
    // Chinese Han glyph variants (NSH 0.9.0, #4135) even on a host OS set
    // to English or Japanese. Kanon's UI strings are Chinese regardless of
    // the system language.
    nsh_core::i18n::set_locale(nsh_core::platform::Locale::parse("zh-CN"));
    desktop::main_window(move || workbench(&props))
}

fn workbench(props: &AppProps) -> View {
    let clock: Arc<dyn Clock> = match props.fixed_now.get_untracked() {
        Some(text) => match LocalDateTime::parse(&text) {
            Some(fixed) => FixedClock::at(fixed),
            None => {
                return error_panel(&format!(
                    "Kanon: invalid fixed_now {text:?}, want \"YYYY-MM-DD HH:MM\""
                ));
            }
        },
        None => desktop::workspace_clock(),
    };
    let path = props
        .workspace_path
        .get_untracked()
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("KANON_WORKSPACE_PATH").map(std::path::PathBuf::from))
        .or_else(|| nsh_core::element::data_dir().map(|dir| dir.join("workspace.sqlite3")));
    let workspace = match path {
        Some(path) => Workspace::open(Path::new(&path), clock),
        None => Workspace::open_in_memory_with_clock(clock),
    };
    match workspace {
        Ok(workspace) => {
            let store = shell::Store::new(workspace);
            provide_context(store);
            shell::workbench(store)
        }
        Err(WorkspaceError::ForeignDatabase) => {
            error_panel("此数据库属于其他应用。请选择 Kanon 工作区文件。")
        }
        Err(WorkspaceError::UnknownWorkspace) => {
            error_panel("无法识别此文件的工作区格式。请选择 Kanon 工作区文件。")
        }
        Err(WorkspaceError::NewerWorkspace(version)) => error_panel(&format!(
            "此工作区需要更新版本的 Kanon（文件格式 {version}）。请更新 Kanon 后重试。"
        )),
        Err(err) => error_panel(&format!("Kanon: cannot open the workspace: {err}")),
    }
}

fn error_panel(message: &str) -> View {
    let message = message.to_owned();
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .bg(ui::theme::background)
        .child(text(message).text_color(ui::theme::destructive))
}
