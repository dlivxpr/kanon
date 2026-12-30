import { expect, test } from "nsh/test";

import { density } from "../ui/density";
import {
  closePanelDrawer,
  closeTopModal,
  isSidebarDrawerOpen,
  isSidebarEffectivelyCollapsed,
  panelDrawerOpen,
  resetShellState,
  setDensityKey,
  setSearchOpen,
  setSettingsPage,
  settingsPage,
  togglePanel,
  toggleSidebar,
  topModalOpen,
} from "./shell";

test("shell state: responsive drawers, modal Escape priority, settings page, and fallback density", () => {
  resetShellState();

  // Narrow viewport (< 680pt) opens sidebar as a drawer and reports collapsed rail.
  toggleSidebar(640);
  expect(isSidebarDrawerOpen(640)).toBe(true);
  expect(isSidebarEffectivelyCollapsed(640)).toBe(true);

  // Narrow viewport (< 960pt) opens context panel as a drawer.
  togglePanel(800);
  expect(panelDrawerOpen()).toBe(true);
  closePanelDrawer();
  expect(panelDrawerOpen()).toBe(false);

  // Top modal open/close coordination.
  setSearchOpen(true);
  expect(topModalOpen()).toBe(true);
  expect(closeTopModal()).toBe(true);
  expect(topModalOpen()).toBe(false);

  // Settings subpage and standalone density fallback (no workspace open).
  setSettingsPage("appearance");
  expect(settingsPage()).toBe("appearance");
  setDensityKey("compact", false);
  expect(density()).toBe("compact");

  resetShellState();
  expect(density()).toBe("comfortable");
});
