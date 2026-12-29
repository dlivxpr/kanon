//! Document-scoped keyboard shortcut bindings for [`DocumentCanvas`](super::canvas::DocumentCanvas).
//!
//! Global workbench shortcuts live in TSX (`src/shell/keymap.ts`); only the
//! three shortcuts handled directly inside the Rust `RichEditor` canvas are
//! resolved here against NSH's platform `ActionKeymap`.

use std::rc::Rc;

use nsh_core::actions::ActionKeymap;
use nsh_core::keymap::Keystroke;
use nsh_core::platform::Os;
use nsh_core::prelude::*;

/// Toggles the active Document tab between reading and editing.
pub(super) const TOGGLE_READ_EDIT: &str = "workspace::ToggleReadEdit";
/// Opens in-Document find (reading and editing modes).
pub(super) const DOCUMENT_FIND: &str = "workspace::DocumentFind";
/// Opens in-Document find and replace (editing mode).
pub(super) const DOCUMENT_REPLACE: &str = "workspace::DocumentReplace";

const DOCUMENT_BINDINGS: &str = r#"[
    {
        "bindings": {
            "mod+e": "workspace::ToggleReadEdit",
            "mod+f": "workspace::DocumentFind"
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

fn document_keymap(os: Os, apple: bool) -> ActionKeymap {
    let mut keymap = ActionKeymap::defaults(os, apple);
    keymap
        .load_json(DOCUMENT_BINDINGS)
        .expect("the built-in document keymap is valid");
    keymap
        .load_json(if apple {
            APPLE_BINDINGS
        } else {
            NON_APPLE_BINDINGS
        })
        .expect("the platform document keymap is valid");
    keymap
}

fn keystrokes(action: &str) -> Vec<Keystroke> {
    document_keymap(os(), apple_keys()).keystrokes_for(action, &[])
}

/// Registers `handler` for every keystroke bound to `action` in the
/// document keymap with per-view focus gating options.
pub(super) fn on_key_with_action(
    action: &'static str,
    options: KeyOptions,
    handler: impl Fn(&str) + 'static,
) {
    let handler = Rc::new(handler);
    for keystroke in keystrokes(action) {
        let handler = handler.clone();
        on_key_with(&keystroke.to_string(), options, move |keys| handler(keys));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::keymap::apple_keys;

    fn labels(os: Os, action: &str) -> Vec<String> {
        let apple = apple_keys(os, false);
        document_keymap(os, apple)
            .keystrokes_for(action, &[])
            .iter()
            .map(|k| k.label(os, apple))
            .collect()
    }

    #[test]
    fn document_shortcuts_follow_platform_conventions() {
        assert_eq!(labels(Os::MacOs, TOGGLE_READ_EDIT), ["⌘E"]);
        assert_eq!(labels(Os::Windows, TOGGLE_READ_EDIT), ["Ctrl+E"]);
        assert_eq!(labels(Os::MacOs, DOCUMENT_FIND), ["⌘F"]);
        assert_eq!(labels(Os::Windows, DOCUMENT_FIND), ["Ctrl+F"]);
        assert_eq!(labels(Os::MacOs, DOCUMENT_REPLACE), ["⌥⌘F"]);
        assert_eq!(labels(Os::Windows, DOCUMENT_REPLACE), ["Ctrl+H"]);
    }
}
