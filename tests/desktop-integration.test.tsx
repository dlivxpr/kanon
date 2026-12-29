import { expect, open, test } from "nsh/test";

interface ProbeResult {
  name: string;
  ok: boolean;
  detail?: Record<string, unknown>;
  error?: string;
}

type ProbeApp = Awaited<ReturnType<typeof open>>;

function readResults(app: ProbeApp): ProbeResult[] {
  const raw = app.texts("id:probe-results")[0] ?? "[]";
  return JSON.parse(raw) as ProbeResult[];
}

async function runProbeStep(app: ProbeApp, step: string, buttonId: string): Promise<ProbeResult> {
  await app.press(`id:${buttonId}`);
  await app.waitUntil(() => readResults(app).some((r) => r.name === step), { timeout: 5000 });
  const entry = readResults(app).find((r) => r.name === step)!;
  if (!entry.ok) {
    throw new Error(`${step} failed: ${entry.error ?? "unknown"}`);
  }
  return entry;
}

test("desktop menus, shared shortcut table, close-to-tray, and quit guard", async () => {
  const probe = await open("./shell.probe.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
  });
  await runProbeStep(probe, "menus_and_keymap", "btn-menus-keymap");
  await runProbeStep(probe, "quit_guard", "btn-quit-guard");
});

test("middle-click closes unpinned tab, opens nav in new tab, and mouse back/forward navigate history", async () => {
  const app = await open("../App.tsx", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("id:window-topbar");

  // Middle-click sidebar nav opens a new tab instead of replacing Today.
  await app.press("id:nav-待办", { button: "middle" });
  await app.waitFor("label:标签页 待办");
  expect(app.shows("label:标签页 今天")).toBe(true);

  // Navigate inside active tab, then use mouse back/forward buttons.
  await app.press("id:nav-小记");
  await app.waitFor("label:标签页 小记");
  await app.press("id:workbench-root", { button: "back" });
  await app.waitFor("label:标签页 待办");
  await app.press("id:workbench-root", { button: "forward" });
  await app.waitFor("label:标签页 小记");

  // Middle-click pinned tab does NOT close it; unpinning allows middle-click close.
  await app.press("id:tab-chip-2 >> label:固定标签页");
  await app.press("id:tab-chip-2", { button: "middle" });
  expect(app.shows("label:标签页 小记")).toBe(true);

  await app.press("id:tab-chip-2 >> label:固定标签页");
  await app.press("id:tab-chip-2", { button: "middle" });
  await app.waitFor("id:tab-chip-2", { state: "gone" });
});

test("topbar mini calendar button opens calendar mode, switches months, and selects a day", async () => {
  const app = await open("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
  });
  await app.waitFor("id:window-topbar");
  await app.waitFor("id:context-pane >> text:任务速览");

  // Clicking topbar 迷你日历 switches right context panel to Mini Calendar (not Overview).
  await app.press("label:迷你日历");
  await app.waitFor("id:context-pane >> text:迷你日历");
  expect(app.shows("id:context-pane >> text:任务速览")).toBe(false);
  await app.waitFor("id:context-pane >> id:mini-calendar-month");
  const initialMonth = app.texts("id:context-pane >> id:mini-calendar-month")[0] ?? "";
  expect(initialMonth).toMatch(/^\d{4}年\d{1,2}月$/);
  expect(app.shows("id:context-pane >> text:周一")).toBe(true);
  expect(app.shows("id:context-pane >> text:周日")).toBe(true);

  // Switch to next month and verify heading changes.
  await app.press("id:context-pane >> label:下个月");
  await app.waitUntil(
    () => (app.texts("id:context-pane >> id:mini-calendar-month")[0] ?? "") !== initialMonth,
    { timeout: 2000 },
  );
  const nextMonth = app.texts("id:context-pane >> id:mini-calendar-month")[0] ?? "";

  // Click day 15 of that month and verify it updates the active tab's selected date on Today.
  const match = /^(\d{4})年(\d{1,2})月$/.exec(nextMonth);
  expect(match).not.toBeNull();
  const targetYear = Number(match![1]);
  const targetMonth = Number(match![2]);
  await app.press(`id:context-pane >> label:${targetYear}年${targetMonth}月15日`);
  await app.waitFor(`text:${targetMonth}月15日`);

  // Returning to previous month restores the initial month heading.
  await app.press("id:context-pane >> label:上个月");
  await app.waitUntil(
    () => (app.texts("id:context-pane >> id:mini-calendar-month")[0] ?? "") === initialMonth,
    { timeout: 2000 },
  );
});
