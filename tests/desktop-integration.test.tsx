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
