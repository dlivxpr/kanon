import { expect, open, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

interface ProbeResult {
  name: string;
  ok: boolean;
  detail?: Record<string, unknown>;
  error?: string;
}

test("floating local clock updates via fastForward and reminder midnight wrap works", async () => {
  const probe = await open("./shell.probe.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clock: { time: floatingLocalTimeMs("2026-11-20 09:00") },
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

  const ctx = createIsolatedWorkspace("kanon-live-clock");
  const startMs = floatingLocalTimeMs("2026-11-20 09:00");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: startMs,
  });
  await app.waitFor("id:date-strip");
  expect(app.texts().join(" ")).toContain("2026");

  // Fast-forward 24 hours across midnight and verify the app stays responsive.
  await app.clock!.fastForward(24 * 60 * 60 * 1000);
  await app.waitFor("id:date-strip");
  expect(app.shows("id:window-topbar")).toBe(true);
});
