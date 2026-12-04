//! Kanon: a local-first knowledge base, tasks and projects desktop app.
//!
//! `src/lib.rs` keeps only the module lines, the `#[native_module]` export
//! and the root component (AGENTS.md); the domain lives in `domain/`, the
//! styled control layer in `ui/`, and the workbench shell in `shell/`.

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

use domain::{Clock, FixedClock, LocalDateTime, SystemClock, Workspace, WorkspaceError};

/// How the root learns where its workspace lives and what time it is.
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

impl AppProps {
    /// The props the desktop binary launches with: a file in the user's
    /// home (overridable with `KANON_WORKSPACE_PATH`), system clock.
    pub fn desktop() -> Self {
        Self {
            workspace_path: std::env::var("KANON_WORKSPACE_PATH")
                .ok()
                .or_else(default_workspace_path)
                .into(),
            fixed_now: None.into(),
        }
    }
}

fn default_workspace_path() -> Option<String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)?;
    Some(
        home.join(".kanon")
            .join("workspace.sqlite3")
            .to_string_lossy()
            .into_owned(),
    )
}

/// The NSH UI set that registers the application's Rust root.
#[native_module("kanon/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The application root declares the window that hosts the workbench.
#[component]
pub fn App(props: AppProps) -> impl IntoElement {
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
        None => {
            let clock = nsh_core::time::current();
            if clock.is_manual() {
                Arc::new(HostClock(clock))
            } else {
                Arc::new(SystemClock)
            }
        }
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

/// A manual host's wall time represents floating local time, independent of the test machine's zone.
struct HostClock(nsh_core::time::Clock);

impl Clock for HostClock {
    fn now(&self) -> LocalDateTime {
        let seconds = self.0.unix_ms().div_euclid(1_000.0) as i64;
        let now = time::OffsetDateTime::from_unix_timestamp(seconds).expect("valid host wall time");
        LocalDateTime::new(
            domain::LocalDate::new(now.year(), now.month() as u8, now.day()),
            domain::LocalTime::new(now.hour(), now.minute()),
        )
    }
}

fn error_panel(message: &str) -> View {
    let message = message.to_owned();
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .bg(move || nsh_base::theme().background)
        .child(text(message).text_color(move || nsh_base::theme().destructive))
}
