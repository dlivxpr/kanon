import { expect, test } from "nsh/test";

import {
  bindingsForPlatform,
  GLOBAL_ACTIONS,
  SHORTCUT_ROWS,
  shortcutLabelsForAction,
} from "./keymap";

test("keymap: every SHORTCUT_ROWS action resolves valid macOS and Windows keystrokes", () => {
  expect(SHORTCUT_ROWS.length).toBeGreaterThan(0);
  for (const row of SHORTCUT_ROWS) {
    for (const action of row.actions) {
      expect(shortcutLabelsForAction(action, true).length).toBeGreaterThan(0);
      expect(shortcutLabelsForAction(action, false).length).toBeGreaterThan(0);
    }
  }
  expect(bindingsForPlatform(true).length).toBeGreaterThan(0);
  expect(bindingsForPlatform(false).length).toBeGreaterThan(0);
});

test("keymap: view-scoped actions stay out of GLOBAL_ACTIONS", () => {
  for (const viewOnly of [
    "workspace::ToggleReadEdit",
    "workspace::DocumentFind",
    "workspace::DocumentReplace",
    "workspace::PublishQuickNote",
  ]) {
    expect((GLOBAL_ACTIONS as readonly string[]).includes(viewOnly)).toBe(false);
  }
});
