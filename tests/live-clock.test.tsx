import { expect, open, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

interface ProbeResult {
  name: string;
  ok: boolean;
  detail?: Record<string, unknown>;
  error?: string;
}

test("floating local clock updates via fastForward and reminder midnight wrap works", async () => {
  const shown: { id?: string; title?: string; body?: string }[] = [];
  const probe = await open("./shell.probe.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clock: { time: floatingLocalTimeMs("2026-11-20 09:00") },
    modules: {
      nsh: {
        "Notifications.permission": async () => "granted",
        "Notifications.show": async (note: { id?: string; title?: string; body?: string }) => {
          shown.push(note);
        },
      },
    },
  });
  await probe.press("id:btn-reminders");
  await probe.waitUntil(() => {
    const raw = probe.texts("id:probe-results")[0] ?? "[]";
    const list = JSON.parse(raw) as ProbeResult[];
    return list.some((r) => r.name === "reminders");
  }, { timeout: 5000 });
  const results = JSON.parse(probe.texts("id:probe-results")[0] ?? "[]") as ProbeResult[];
  const reminders = results.find((r) => r.name === "reminders")!;
  expect(reminders.ok).toBe(true);
  expect(reminders.detail?.delivered).toBe(true);
  expect(shown.some((n) => n.title === "晨间概览")).toBe(true);
  expect(shown.some((n) => n.title === "任务到期提醒")).toBe(true);

  const ctx = createIsolatedWorkspace("kanon-live-clock");
  const startMs = floatingLocalTimeMs("2026-11-20 09:00");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: startMs,
  });
  await app.waitFor("id:date-strip");
  expect(app.texts().join(" ")).toContain("2026年11月20日");

  // Fast-forward 24 hours across midnight and verify Today's date heading rolled forward.
  await app.clock!.fastForward(24 * 60 * 60 * 1000);
  await app.waitFor("id:date-strip");
  await app.waitUntil(
    () => app.texts("id:date-strip").join(" ").includes("21") && app.shows("label:选择 2026-11-21"),
    { timeout: 3000 },
  );
  await app.press("id:goto-today");
  await app.waitUntil(() => app.texts().join(" ").includes("2026年11月21日"), { timeout: 3000 });
  expect(app.texts().join(" ")).toContain("2026年11月21日");
  expect(app.shows("id:window-topbar")).toBe(true);
});
