import { expect, test } from "nsh/test";

import {
  closeTab,
  createTabStrip,
  navigateActive,
  openOrFocus,
  openTab,
  removeProjectRoutes,
  reopenLastClosed,
  reorderTabs,
  reorderTabsRelative,
  stepBack,
  stepForward,
  togglePinTab,
  wouldReorderRelative,
} from "./tabs";

test("TabStrip: pinning blocks close, reorder keeps active identity, and history steps cleanly", () => {
  let strip = createTabStrip({ kind: "today" }, "2026-11-20");
  const firstId = strip.tabs[0].id;
  strip = openTab(strip, { kind: "tasks" }, "2026-11-20");
  const secondId = strip.tabs[1].id;
  strip = openTab(strip, { kind: "document", id: 34 }, "2026-11-20");
  const thirdId = strip.tabs[2].id;

  // Pinning blocks close.
  strip = togglePinTab(strip, firstId);
  expect(closeTab(strip, firstId).closed).toBe(false);

  // Reordering keeps active tab identity pointing to the same tab.
  const activeBefore = strip.tabs[strip.active].id;
  const reordered = reorderTabs(strip, thirdId, firstId);
  expect(reordered.moved).toBe(true);
  strip = reordered.state;
  expect(strip.tabs[strip.active].id).toBe(activeBefore);

  // Relative reorder predicate and move.
  expect(wouldReorderRelative(strip, firstId, secondId, true)).toBe(true);
  expect(reorderTabsRelative(strip, firstId, secondId, true).moved).toBe(true);

  // History back/forward.
  strip = navigateActive(strip, { kind: "calendar" });
  const back = stepBack(strip);
  expect(back.moved).toBe(true);
  expect(back.state.tabs[back.state.active].current).toEqual({ kind: "document", id: 34 });
  const fwd = stepForward(back.state);
  expect(fwd.moved).toBe(true);
  expect(fwd.state.tabs[fwd.state.active].current).toEqual({ kind: "calendar" });
});

test("TabStrip: openOrFocus respects pins, removeProjectRoutes falls back to tasks, and reopenLastClosed filters dead routes", () => {
  let strip = createTabStrip({ kind: "project", id: 9 }, "2026-11-20");
  strip = togglePinTab(strip, strip.tabs[0].id);

  // Active tab is pinned -> openOrFocus opens a new tab instead of replacing.
  strip = openOrFocus(strip, { kind: "document", id: 34 }, "2026-11-20");
  expect(strip.tabs).toHaveLength(2);

  // Closing the document tab records it; reopening only accepts live routes.
  const docTabId = strip.tabs[1].id;
  const closedDoc = closeTab(strip, docTabId);
  expect(closedDoc.closed).toBe(true);
  const reopened = reopenLastClosed(closedDoc.state, (r) => r.kind === "document" && r.id === 34);
  expect(reopened.reopened).toBe(true);
  expect(reopened.state.tabs[reopened.state.active].current).toEqual({ kind: "document", id: 34 });

  // Removing project routes replaces open project tabs with `tasks`.
  const cleaned = removeProjectRoutes(reopened.state, 9);
  expect(cleaned.tabs[0].current).toEqual({ kind: "tasks" });
});
