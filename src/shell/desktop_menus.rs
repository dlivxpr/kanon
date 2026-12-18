//! macOS application menu bar and Dock menu wired to the shared `ActionKeymap`
//! and workbench `Store` commands.

use nsh_core::actions::ActionKeymap;
use nsh_core::desktop::MenuRole;
use nsh_core::element::desktop::{
    MenuItem, WindowRef, current_window, set_application_menu, set_dock_menu,
};
use nsh_core::platform::Os;
use nsh_core::prelude::*;

use super::appearance::{SettingsPage, export_workspace_backup};
use super::create::Create;
use super::tabs::Route;
use super::{Store, keymap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuCommand {
    ShowWindow,
    OpenSettings,
    OpenShortcuts,
    NewTab,
    ReopenTab,
    CloseTab,
    NewTask,
    NewDocument,
    NewKnowledgeBase,
    NewQuickNote,
    ExportBackup,
    DocumentFind,
    DocumentReplace,
    OpenSearch,
    ToggleSidebar,
    TogglePanel,
    ToggleReadEdit,
    CycleTab,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MenuSpec {
    Action {
        label: &'static str,
        shortcut_action: Option<&'static str>,
        command: MenuCommand,
        focus_window: bool,
    },
    Role(MenuRole),
    Separator,
    Submenu {
        label: &'static str,
        items: Vec<MenuSpec>,
    },
}

impl MenuSpec {
    fn action(
        label: &'static str,
        shortcut_action: Option<&'static str>,
        command: MenuCommand,
    ) -> Self {
        Self::Action {
            label,
            shortcut_action,
            command,
            focus_window: false,
        }
    }

    fn dock_action(label: &'static str, command: MenuCommand) -> Self {
        Self::Action {
            label,
            shortcut_action: None,
            command,
            focus_window: true,
        }
    }
}

/// Complete 6-menu macOS application menu specification.
pub(crate) fn application_menu_spec() -> Vec<MenuSpec> {
    vec![
        MenuSpec::Submenu {
            label: "Kanon",
            items: vec![
                MenuSpec::Role(MenuRole::About),
                MenuSpec::Separator,
                MenuSpec::action("设置…", Some(keymap::OPEN_SETTINGS), MenuCommand::OpenSettings),
                MenuSpec::Separator,
                MenuSpec::Role(MenuRole::Hide),
                MenuSpec::Role(MenuRole::HideOthers),
                MenuSpec::Role(MenuRole::ShowAll),
                MenuSpec::Separator,
                MenuSpec::Role(MenuRole::Quit),
            ],
        },
        MenuSpec::Submenu {
            label: "文件",
            items: vec![
                MenuSpec::action("新建标签页", Some(keymap::NEW_TAB), MenuCommand::NewTab),
                MenuSpec::Submenu {
                    label: "快速新建",
                    items: vec![
                        MenuSpec::action("新建任务", None, MenuCommand::NewTask),
                        MenuSpec::action("新建文档", None, MenuCommand::NewDocument),
                        MenuSpec::action("新建知识库", None, MenuCommand::NewKnowledgeBase),
                        MenuSpec::action("新建小记", None, MenuCommand::NewQuickNote),
                    ],
                },
                MenuSpec::Separator,
                MenuSpec::action(
                    "恢复刚关闭的标签页",
                    Some(keymap::REOPEN_TAB),
                    MenuCommand::ReopenTab,
                ),
                MenuSpec::action("关闭标签页", Some(keymap::CLOSE_TAB), MenuCommand::CloseTab),
                MenuSpec::Separator,
                MenuSpec::action("导出工作区备份…", None, MenuCommand::ExportBackup),
            ],
        },
        MenuSpec::Submenu {
            label: "编辑",
            items: vec![
                MenuSpec::Role(MenuRole::Undo),
                MenuSpec::Role(MenuRole::Redo),
                MenuSpec::Separator,
                MenuSpec::Role(MenuRole::Cut),
                MenuSpec::Role(MenuRole::Copy),
                MenuSpec::Role(MenuRole::Paste),
                MenuSpec::Role(MenuRole::SelectAll),
                MenuSpec::Separator,
                MenuSpec::action("查找…", Some(keymap::DOCUMENT_FIND), MenuCommand::DocumentFind),
                MenuSpec::action(
                    "查找并替换…",
                    Some(keymap::DOCUMENT_REPLACE),
                    MenuCommand::DocumentReplace,
                ),
            ],
        },
        MenuSpec::Submenu {
            label: "视图",
            items: vec![
                MenuSpec::action("全局搜索", Some(keymap::OPEN_SEARCH), MenuCommand::OpenSearch),
                MenuSpec::Separator,
                MenuSpec::action(
                    "折叠或展开主导航",
                    Some(keymap::TOGGLE_SIDEBAR),
                    MenuCommand::ToggleSidebar,
                ),
                MenuSpec::action(
                    "展开或收起上下文面板",
                    Some(keymap::TOGGLE_PANEL),
                    MenuCommand::TogglePanel,
                ),
                MenuSpec::action(
                    "切换阅读与编辑态",
                    Some(keymap::TOGGLE_READ_EDIT),
                    MenuCommand::ToggleReadEdit,
                ),
            ],
        },
        MenuSpec::Submenu {
            label: "窗口",
            items: vec![
                MenuSpec::Role(MenuRole::Minimize),
                MenuSpec::Role(MenuRole::Zoom),
                MenuSpec::Role(MenuRole::ToggleFullScreen),
                MenuSpec::Separator,
                MenuSpec::action(
                    "切换到下一个标签页",
                    Some(keymap::CYCLE_TAB),
                    MenuCommand::CycleTab,
                ),
                MenuSpec::Separator,
                MenuSpec::Role(MenuRole::Close),
            ],
        },
        MenuSpec::Submenu {
            label: "帮助",
            items: vec![MenuSpec::action(
                "键盘快捷键",
                None,
                MenuCommand::OpenShortcuts,
            )],
        },
    ]
}

/// macOS Dock menu specification.
pub(crate) fn dock_menu_spec() -> Vec<MenuSpec> {
    vec![
        MenuSpec::dock_action("显示 Kanon", MenuCommand::ShowWindow),
        MenuSpec::Separator,
        MenuSpec::dock_action("新建任务", MenuCommand::NewTask),
        MenuSpec::dock_action("新建小记", MenuCommand::NewQuickNote),
        MenuSpec::dock_action("新建文档", MenuCommand::NewDocument),
    ]
}

fn execute_command(
    command: MenuCommand,
    store: Store,
    search_open: Signal<bool>,
    create_open: Signal<Option<Create>>,
    window: &WindowRef,
    focus_window: bool,
) {
    if focus_window {
        window.focus();
    }
    match command {
        MenuCommand::ShowWindow => window.focus(),
        MenuCommand::OpenSettings => store.open_or_focus(Route::Settings),
        MenuCommand::OpenShortcuts => store.open_settings_page(SettingsPage::Shortcuts),
        MenuCommand::NewTab => store.open_new_tab(),
        MenuCommand::ReopenTab => store.reopen_tab(),
        MenuCommand::CloseTab => super::close_active_tab(store),
        MenuCommand::NewTask => create_open.set(Some(Create::Task)),
        MenuCommand::NewDocument => create_open.set(Some(Create::Document(None))),
        MenuCommand::NewKnowledgeBase => create_open.set(Some(Create::Book)),
        MenuCommand::NewQuickNote => store.open_or_focus(Route::QuickNotes),
        MenuCommand::ExportBackup => {
            spawn(async move {
                let _ = export_workspace_backup(store).await;
            });
        }
        MenuCommand::DocumentFind => keymap::dispatch_action(keymap::DOCUMENT_FIND),
        MenuCommand::DocumentReplace => keymap::dispatch_action(keymap::DOCUMENT_REPLACE),
        MenuCommand::OpenSearch => search_open.set(true),
        MenuCommand::ToggleSidebar => store.toggle_sidebar(),
        MenuCommand::TogglePanel => store.toggle_panel(),
        MenuCommand::ToggleReadEdit => keymap::dispatch_action(keymap::TOGGLE_READ_EDIT),
        MenuCommand::CycleTab => store.cycle_tab(),
    }
}

fn build_menu_items(
    specs: &[MenuSpec],
    keymap: &ActionKeymap,
    on_command: &dyn Fn(MenuCommand, bool) -> Box<dyn Fn()>,
) -> Vec<MenuItem> {
    specs
        .iter()
        .map(|spec| match spec {
            MenuSpec::Action {
                label,
                shortcut_action,
                command,
                focus_window,
            } => {
                let handler = on_command(*command, *focus_window);
                let mut item = MenuItem::new(*label).on_select(handler);
                if let Some(action) = shortcut_action
                    && let Some(keystroke) = keymap.keystrokes_for(action, &[]).into_iter().next()
                {
                    item = item.shortcut(&keystroke.to_string());
                }
                item
            }
            MenuSpec::Role(role) => MenuItem::role(*role),
            MenuSpec::Separator => MenuItem::separator(),
            MenuSpec::Submenu { label, items } => {
                MenuItem::submenu(*label, build_menu_items(items, keymap, on_command))
            }
        })
        .collect()
}

pub(super) fn register(
    store: Store,
    search_open: Signal<bool>,
    create_open: Signal<Option<Create>>,
) {
    if os() != Os::MacOs {
        return;
    }
    let map = keymap::current();
    let window = current_window();
    let dispatch = move |command: MenuCommand, focus_window: bool| -> Box<dyn Fn()> {
        let window = window.clone();
        Box::new(move || {
            execute_command(
                command,
                store,
                search_open,
                create_open,
                &window,
                focus_window,
            );
        })
    };
    set_dock_menu(build_menu_items(&dock_menu_spec(), &map, &dispatch));
    set_application_menu(build_menu_items(&application_menu_spec(), &map, &dispatch));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_actions(specs: &[MenuSpec], out: &mut Vec<(&'static str, Option<&'static str>, MenuCommand)>) {
        for spec in specs {
            match spec {
                MenuSpec::Action {
                    label,
                    shortcut_action,
                    command,
                    ..
                } => out.push((*label, *shortcut_action, *command)),
                MenuSpec::Submenu { items, .. } => collect_actions(items, out),
                MenuSpec::Role(_) | MenuSpec::Separator => {}
            }
        }
    }

    fn collect_roles(specs: &[MenuSpec], out: &mut Vec<MenuRole>) {
        for spec in specs {
            match spec {
                MenuSpec::Role(role) => out.push(*role),
                MenuSpec::Submenu { items, .. } => collect_roles(items, out),
                MenuSpec::Action { .. } | MenuSpec::Separator => {}
            }
        }
    }

    #[test]
    fn application_menu_has_six_top_level_menus_and_standard_roles() {
        let spec = application_menu_spec();
        let top_labels: Vec<&str> = spec
            .iter()
            .filter_map(|item| match item {
                MenuSpec::Submenu { label, .. } => Some(*label),
                _ => None,
            })
            .collect();
        assert_eq!(top_labels, ["Kanon", "文件", "编辑", "视图", "窗口", "帮助"]);

        let mut roles = Vec::new();
        collect_roles(&spec, &mut roles);
        for required in [
            MenuRole::About,
            MenuRole::Hide,
            MenuRole::HideOthers,
            MenuRole::ShowAll,
            MenuRole::Quit,
            MenuRole::Undo,
            MenuRole::Redo,
            MenuRole::Cut,
            MenuRole::Copy,
            MenuRole::Paste,
            MenuRole::SelectAll,
            MenuRole::Minimize,
            MenuRole::Zoom,
            MenuRole::ToggleFullScreen,
            MenuRole::Close,
        ] {
            assert!(roles.contains(&required), "missing MenuRole::{required:?}");
        }
    }

    #[test]
    fn application_menu_shortcuts_match_shared_keymap_and_build_cleanly() {
        let spec = application_menu_spec();
        let map = keymap::workbench_keymap(Os::MacOs, true);

        let mut actions = Vec::new();
        collect_actions(&spec, &mut actions);
        for (label, shortcut_action, _) in &actions {
            if let Some(action) = shortcut_action {
                assert!(
                    !map.keystrokes_for(action, &[]).is_empty(),
                    "menu item {label} references action {action} with no macOS keystroke"
                );
            }
        }

        for expected_command in [
            MenuCommand::OpenSettings,
            MenuCommand::NewTab,
            MenuCommand::NewTask,
            MenuCommand::NewDocument,
            MenuCommand::NewKnowledgeBase,
            MenuCommand::NewQuickNote,
            MenuCommand::ReopenTab,
            MenuCommand::CloseTab,
            MenuCommand::ExportBackup,
            MenuCommand::DocumentFind,
            MenuCommand::DocumentReplace,
            MenuCommand::OpenSearch,
            MenuCommand::ToggleSidebar,
            MenuCommand::TogglePanel,
            MenuCommand::ToggleReadEdit,
            MenuCommand::CycleTab,
            MenuCommand::OpenShortcuts,
        ] {
            assert!(
                actions.iter().any(|(_, _, cmd)| *cmd == expected_command),
                "missing application menu command {expected_command:?}"
            );
        }

        // Constructing MenuItems validates every shortcut string via Shortcut::parse.
        let built = build_menu_items(&spec, &map, &|_, _| Box::new(|| {}));
        assert_eq!(built.len(), 6);
    }

    #[test]
    fn dock_menu_exposes_quick_entries_and_builds_cleanly() {
        let spec = dock_menu_spec();
        let mut actions = Vec::new();
        collect_actions(&spec, &mut actions);
        let commands: Vec<MenuCommand> = actions.iter().map(|(_, _, cmd)| *cmd).collect();
        assert_eq!(
            commands,
            [
                MenuCommand::ShowWindow,
                MenuCommand::NewTask,
                MenuCommand::NewQuickNote,
                MenuCommand::NewDocument,
            ]
        );

        let map = keymap::workbench_keymap(Os::MacOs, true);
        let built = build_menu_items(&spec, &map, &|_, _| Box::new(|| {}));
        assert_eq!(built.len(), 5);
    }
}
