import { expect, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

test("live reminders dispatch digest and due notifications on real App, and clock rolls over midnight", async () => {
  const shown: { id?: string; title?: string; body?: string }[] = [];
  const ctx = createIsolatedWorkspace("kanon-live-clock");
  ctx.seed((ws) => {
    ws.setPreference("daily_digest", "true");
    ws.setPreference("digest_time", "09:00");
    ws.setPreference("due_reminder", "30m");
    ws.createTask({
      title: "到期提醒验证任务",
      dueDate: "2026-11-20",
      dueTime: "09:30",
    });
  }, "2026-11-20 09:00");

  const startMs = floatingLocalTimeMs("2026-11-20 09:00");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: startMs,
    modules: {
      nsh: {
        "Notifications.permission": async () => "granted",
        "Notifications.show": async (note: { id?: string; title?: string; body?: string }) => {
          shown.push(note);
        },
      },
    },
  });
  await app.waitFor("id:date-strip");
  expect(app.texts().join(" ")).toContain("2026年11月20日");
  await app.waitUntil(() => shown.some((n) => n.title === "晨间概览"), { timeout: 3000 });
  await app.waitUntil(() => shown.some((n) => n.title === "任务到期提醒"), { timeout: 3000 });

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
