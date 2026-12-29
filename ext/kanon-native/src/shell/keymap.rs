//! Kanon's global workbench shortcuts (docs/ui-design.md §7) defined once
//! in an [`ActionKeymap`] (NSH 0.9.0): the shell registers its shortcuts
//! from the same table the Settings 快捷键 page reads, so runtime
//! bindings and the reference labels cannot drift apart.
//!
//! NSH 0.9.0's Phase 1 keeps dispatch on the legacy `on_key`/`on_key_with`
//! surface — element-attached `KeyContext` and a Rust runtime `on_action`
//! are not in 0.9.0 — so the keymap is the data both sides consume and
//! the per-view gating (Quick Note focus-within, the editor's overlays)
//! stays in place for a clean Phase 2 migration.

use std::rc::Rc;

use nsh_core::actions::{Action, ActionKeymap};
use nsh_core::keymap::Keystroke;
use nsh_core::platform::Os;
use nsh_core::prelude::*;

/// Opens the global search and command palette.
pub const OPEN_SEARCH: &str = "workspace::OpenSearch";
/// Opens the workspace Settings view.
pub const OPEN_SETTINGS: &str = "workspace::OpenSettings";
/// Opens a new work tab (the Start workbench).
pub const NEW_TAB: &str = "workspace::NewTab";
/// Reopens the most recently closed work tab.
pub const REOPEN_TAB: &str = "workspace::ReopenTab";
/// Closes the active work tab.
pub const CLOSE_TAB: &str = "workspace::CloseTab";
/// Cycles to the next work tab.
pub const CYCLE_TAB: &str = "workspace::CycleTab";
/// Activates the work tab at the 1-based `index` argument.
pub const ACTIVATE_TAB: &str = "workspace::ActivateTab";
/// Collapses or expands the outer sidebar.
pub const TOGGLE_SIDEBAR: &str = "workspace::ToggleSidebar";
/// Collapses or expands the right context panel.
pub const TOGGLE_PANEL: &str = "workspace::TogglePanel";
/// Toggles the active Document tab between reading and editing.
pub const TOGGLE_READ_EDIT: &str = "workspace::ToggleReadEdit";
/// Opens in-Document find (reading and editing modes).
pub const DOCUMENT_FIND: &str = "workspace::DocumentFind";
/// Opens in-Document find and replace (editing mode).
pub const DOCUMENT_REPLACE: &str = "workspace::DocumentReplace";
/// Publishes the Quick Note composer (kept focus-within gated).
pub const PUBLISH_QUICK_NOTE: &str = "workspace::PublishQuickNote";

/// The shortcuts registered globally for the whole workbench. The
/// document toggle and the Quick Note composer stay view-scoped (their
/// gating lives in `document/` and `shell/quick_notes.rs`), so they are
/// not registered here.
pub const GLOBAL_ACTIONS: &[&str] = &[
    OPEN_SEARCH,
    OPEN_SETTINGS,
    NEW_TAB,
    REOPEN_TAB,
    CLOSE_TAB,
    CYCLE_TAB,
    ACTIVATE_TAB,
    TOGGLE_SIDEBAR,
    TOGGLE_PANEL,
];

/// One row of the Settings 快捷键 reference: what the shortcut does and
/// the action(s) it triggers. A row with no actions is a note without
/// keys (the block-insert/mention row).
pub struct ShortcutRow {
    pub title: &'static str,
    pub actions: &'static [&'static str],
}

/// The Settings shortcut reference in display order.
pub const SHORTCUT_ROWS: &[ShortcutRow] = &[
    ShortcutRow { title: "打开全局搜索与命令面板", actions: &[OPEN_SEARCH] },
    ShortcutRow { title: "打开设置", actions: &[OPEN_SETTINGS] },
    ShortcutRow { title: "新建工作标签页", actions: &[NEW_TAB] },
    ShortcutRow { title: "恢复刚关闭的标签页", actions: &[REOPEN_TAB] },
    ShortcutRow { title: "关闭当前标签页", actions: &[CLOSE_TAB] },
    ShortcutRow { title: "切换到下一个工作标签页", actions: &[CYCLE_TAB] },
    ShortcutRow { title: "切换到对应标签页", actions: &[ACTIVATE_TAB] },
    ShortcutRow { title: "折叠或展开主导航", actions: &[TOGGLE_SIDEBAR] },
    ShortcutRow { title: "展开或收起上下文面板", actions: &[TOGGLE_PANEL] },
    ShortcutRow { title: "在文档页面切换阅读态与编辑态", actions: &[TOGGLE_READ_EDIT] },
    ShortcutRow { title: "在文档内查找", actions: &[DOCUMENT_FIND] },
    ShortcutRow { title: "在文档编辑态查找并替换", actions: &[DOCUMENT_REPLACE] },
    ShortcutRow { title: "用 / 打开块插入菜单，用 @ 提及对象", actions: &[] },
    ShortcutRow { title: "在小记输入框快速发布", actions: &[PUBLISH_QUICK_NOTE] },
];

/// Kanon's workbench bindings, loaded over the platform defaults. One
/// `mod` spelling covers both platforms: Command on Apple keyboards,
/// Control elsewhere.
const WORKBENCH_BINDINGS: &str = r#"[
    {
        "bindings": {
            "mod+k": "workspace::OpenSearch",
            "mod+j": "workspace::OpenSearch",
            "mod+,": "workspace::OpenSettings",
            "mod+t": "workspace::NewTab",
            "mod+shift+t": "workspace::ReopenTab",
            "mod+w": "workspace::CloseTab",
            "mod+tab": "workspace::CycleTab",
            "mod+1": ["workspace::ActivateTab", { "index": 1 }],
            "mod+2": ["workspace::ActivateTab", { "index": 2 }],
            "mod+3": ["workspace::ActivateTab", { "index": 3 }],
            "mod+4": ["workspace::ActivateTab", { "index": 4 }],
            "mod+5": ["workspace::ActivateTab", { "index": 5 }],
            "mod+6": ["workspace::ActivateTab", { "index": 6 }],
            "mod+7": ["workspace::ActivateTab", { "index": 7 }],
            "mod+8": ["workspace::ActivateTab", { "index": 8 }],
            "mod+9": ["workspace::ActivateTab", { "index": 9 }],
            "mod+\\": "workspace::ToggleSidebar",
            "mod+.": "workspace::TogglePanel",
            "mod+e": "workspace::ToggleReadEdit",
            "mod+f": "workspace::DocumentFind",
            "mod+enter": "workspace::PublishQuickNote"
        }
    }
]"#;

const APPLE_BINDINGS: &str = r#"[
    {
        "bindings": {
            "cmd+alt+f": "workspace::DocumentReplace"
        }
    }
]"#;

const NON_APPLE_BINDINGS: &str = r#"[
    {
        "bindings": {
            "ctrl+h": "workspace::DocumentReplace"
        }
    }
]"#;

/// The shared workbench keymap: `os`'s defaults plus Kanon's bindings.
/// Pure in `os`/`apple` so tests build it for any platform; components
/// call [`current`].
pub fn workbench_keymap(os: Os, apple: bool) -> ActionKeymap {
    let mut keymap = ActionKeymap::defaults(os, apple);
    keymap
        .load_json(WORKBENCH_BINDINGS)
        .expect("the built-in workbench keymap is valid");
    keymap
        .load_json(if apple {
            APPLE_BINDINGS
        } else {
            NON_APPLE_BINDINGS
        })
        .expect("the platform workbench keymap is valid");
    keymap
}

/// The shared keymap of the platform this component runs on.
pub(crate) fn current() -> ActionKeymap {
    workbench_keymap(os(), apple_keys())
}

/// The keystrokes that trigger `action` from the workbench root (no focus
/// context): what runtime registration binds and the Settings page shows.
pub(crate) fn keystrokes(action: &str) -> Vec<Keystroke> {
    current().keystrokes_for(action, &[])
}

/// Registers one legacy `on_key` handler per keystroke the shared keymap
/// binds any of `actions` to at the workbench root, dispatching the
/// resolved action. This is the Phase 1 stand-in for NSH's runtime
/// `on_action`: one loop, driven by the keymap, instead of per-shortcut
/// `on_key` calls.
pub(crate) fn register(actions: &[&str], dispatch: impl Fn(&Action) + 'static) {
    let keymap = current();
    let dispatch = Rc::new(dispatch);
    for action in actions {
        for keystroke in keymap.keystrokes_for(action, &[]) {
            let Some(resolved) = keymap.resolve(&keystroke, &[]) else {
                continue;
            };
            let dispatch = dispatch.clone();
            let resolved = resolved.clone();
            on_key(&keystroke.to_string(), move |_| dispatch(&resolved));
        }
    }
}

/// Reactive bus allowing menu items (e.g. macOS Edit -> Find, View -> Toggle Read/Edit)
/// to invoke view-scoped actions registered via [`on_key_with_action`].
#[derive(Clone, Copy)]
struct ActionBus {
    latest: Signal<Option<(u64, &'static str)>>,
}

/// Provides the workbench-scoped action bus once at the workbench root.
pub(crate) fn provide_action_bus() {
    provide_context(ActionBus {
        latest: signal(None),
    });
}

/// Dispatches a view-scoped action (such as [`DOCUMENT_FIND`] or [`TOGGLE_READ_EDIT`])
/// to the currently mounted view listening via [`on_key_with_action`].
pub(crate) fn dispatch_action(action: &'static str) {
    if let Some(bus) = use_context::<ActionBus>() {
        let next_seq = bus.latest.get_untracked().map_or(1, |(seq, _)| seq + 1);
        bus.latest.set(Some((next_seq, action)));
    }
}

/// Registers `handler` for every keystroke the shared keymap binds
/// `action` to, with per-view `options` (focus gating). View-scoped
/// shortcuts (the Document toggle, the Quick Note composer) use this so
/// their keystrokes still come from the shared table.
pub(crate) fn on_key_with_action(
    action: &'static str,
    options: KeyOptions,
    handler: impl Fn(&str) + 'static,
) {
    let handler = Rc::new(handler);
    for keystroke in keystrokes(action) {
        let handler = handler.clone();
        on_key_with(&keystroke.to_string(), options, move |keys| handler(keys));
    }
    if let Some(bus) = use_context::<ActionBus>() {
        let last_seq = stored(bus.latest.get_untracked().map_or(0, |(seq, _)| seq));
        effect(move || {
            let Some((seq, dispatched)) = bus.latest.get() else {
                return;
            };
            let is_new = last_seq.with(|seen| {
                if seq > *seen {
                    *seen = seq;
                    true
                } else {
                    false
                }
            });
            if is_new && dispatched == action {
                handler("");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::keymap::apple_keys;
    use serde_json::Value;

    fn keymap(os: Os) -> ActionKeymap {
        workbench_keymap(os, apple_keys(os, false))
    }

    fn labels(os: Os, action: &str) -> Vec<String> {
        keymap(os)
            .keystrokes_for(action, &[])
            .iter()
            .map(|keystroke| keystroke.label(os, apple_keys(os, false)))
            .collect()
    }

    #[test]
    fn search_binds_mod_k_and_mod_j() {
        // Both keystrokes open search; their display order follows the
        // binding table, so compare without order.
        for os in [Os::MacOs, Os::Ios, Os::Windows, Os::Linux] {
            let mut found = labels(os, OPEN_SEARCH);
            found.sort();
            let apple = apple_keys(os, false);
            let expected = if apple { ["⌘J", "⌘K"] } else { ["Ctrl+J", "Ctrl+K"] };
            assert_eq!(found, expected, "{os:?}");
        }
    }

    #[test]
    fn labels_follow_the_platforms_conventions() {
        assert_eq!(labels(Os::MacOs, OPEN_SETTINGS), ["⌘,"]);
        assert_eq!(labels(Os::Windows, OPEN_SETTINGS), ["Ctrl+,"]);
        assert_eq!(labels(Os::MacOs, TOGGLE_READ_EDIT), ["⌘E"]);
        assert_eq!(labels(Os::Windows, TOGGLE_READ_EDIT), ["Ctrl+E"]);
        assert_eq!(labels(Os::MacOs, DOCUMENT_FIND), ["⌘F"]);
        assert_eq!(labels(Os::Windows, DOCUMENT_FIND), ["Ctrl+F"]);
        assert_eq!(labels(Os::MacOs, DOCUMENT_REPLACE), ["⌥⌘F"]);
        assert_eq!(labels(Os::Windows, DOCUMENT_REPLACE), ["Ctrl+H"]);
        assert_eq!(labels(Os::MacOs, PUBLISH_QUICK_NOTE), ["⌘↩"]);
        assert_eq!(labels(Os::Windows, PUBLISH_QUICK_NOTE), ["Ctrl+Enter"]);
        assert_eq!(labels(Os::MacOs, CYCLE_TAB), ["⌘⇥"]);
        assert_eq!(labels(Os::Windows, CYCLE_TAB), ["Ctrl+Tab"]);
        assert_eq!(labels(Os::Windows, TOGGLE_SIDEBAR), ["Ctrl+\\"]);
    }

    #[test]
    fn every_settings_row_action_resolves_at_the_root() {
        let keymap = keymap(Os::Windows);
        for row in SHORTCUT_ROWS {
            for action in row.actions {
                let strokes = keymap.keystrokes_for(action, &[]);
                assert!(!strokes.is_empty(), "{} has no keystrokes", action);
                for keystroke in strokes {
                    let resolved = keymap
                        .resolve(&keystroke, &[])
                        .unwrap_or_else(|| panic!("{keystroke} resolves"));
                    assert_eq!(resolved.name(), *action);
                }
            }
        }
    }

    #[test]
    fn activate_tab_binds_nine_indexed_keystrokes() {
        let keymap = keymap(Os::Windows);
        let strokes = keymap.keystrokes_for(ACTIVATE_TAB, &[]);
        assert_eq!(strokes.len(), 9);
        for (position, keystroke) in strokes.iter().enumerate() {
            let action = keymap.resolve(keystroke, &[]).expect("bound");
            assert_eq!(action.name(), ACTIVATE_TAB);
            let index = action
                .args()
                .and_then(|args| args.get("index"))
                .and_then(Value::as_u64)
                .expect("a 1-based tab index");
            assert_eq!(index, position as u64 + 1);
        }
    }

    #[test]
    fn platform_defaults_do_not_shadow_workbench_bindings() {
        // Loaded over the defaults, the app table decides at the root:
        // context bindings of the defaults (RichEditor's mod+e, Tabs'
        // mod+tab) must not steal the reverse lookup.
        for action in GLOBAL_ACTIONS.iter().chain(&[
            TOGGLE_READ_EDIT,
            DOCUMENT_FIND,
            DOCUMENT_REPLACE,
            PUBLISH_QUICK_NOTE,
        ]) {
            let strokes = keymap(Os::MacOs).keystrokes_for(action, &[]);
            assert!(!strokes.is_empty(), "{} has no keystrokes", action);
        }
        assert_eq!(labels(Os::MacOs, TOGGLE_SIDEBAR), ["⌘\\"]);
        assert_eq!(labels(Os::Windows, TOGGLE_PANEL), ["Ctrl+."]);
    }

    #[test]
    fn global_registration_set_excludes_view_scoped_shortcuts() {
        // The shell registers GLOBAL_ACTIONS globally; the document toggle,
        // find/replace and the composer stay in their views, gated.
        assert!(!GLOBAL_ACTIONS.contains(&TOGGLE_READ_EDIT));
        assert!(!GLOBAL_ACTIONS.contains(&DOCUMENT_FIND));
        assert!(!GLOBAL_ACTIONS.contains(&DOCUMENT_REPLACE));
        assert!(!GLOBAL_ACTIONS.contains(&PUBLISH_QUICK_NOTE));
    }

    #[test]
    fn settings_rows_have_the_expected_labels_on_apple_and_windows() {
        let indexed = |prefix: &str| (1..=9).map(|n| format!("{prefix}{n}")).collect::<Vec<_>>();
        let expected = |apple: bool| {
            let prefix = if apple { "⌘" } else { "Ctrl+" };
            let shift_reopen = if apple { "⇧⌘T" } else { "Ctrl+Shift+T" };
            let cycle_tab = if apple { "⌘⇥" } else { "Ctrl+Tab" };
            let doc_replace = if apple { "⌥⌘F" } else { "Ctrl+H" };
            let publish_note = if apple { "⌘↩" } else { "Ctrl+Enter" };
            [
                vec![format!("{prefix}J"), format!("{prefix}K")],
                vec![format!("{prefix},")],
                vec![format!("{prefix}T")],
                vec![shift_reopen.into()],
                vec![format!("{prefix}W")],
                vec![cycle_tab.into()],
                indexed(prefix),
                vec![format!("{prefix}\\")],
                vec![format!("{prefix}.")],
                vec![format!("{prefix}E")],
                vec![format!("{prefix}F")],
                vec![doc_replace.into()],
                Vec::new(),
                vec![publish_note.into()],
            ]
        };
        for (apple, os) in [(true, Os::MacOs), (false, Os::Windows)] {
            let keymap = workbench_keymap(os, apple);
            let rows: Vec<Vec<String>> = SHORTCUT_ROWS
                .iter()
                .map(|row| {
                    let mut labels: Vec<String> = row
                        .actions
                        .iter()
                        .flat_map(|action| keymap.keystrokes_for(action, &[]))
                        .map(|keystroke| keystroke.label(os, apple))
                        .collect();
                    labels.sort();
                    labels.dedup();
                    labels
                })
                .collect();
            assert_eq!(rows, expected(apple), "{os:?}");
        }
    }
}
