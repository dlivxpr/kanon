import type { ShowNotificationOptions } from "nsh";
import { expect, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

test("live reminders dispatch digest and due notifications on real App, and clock rolls over midnight", async () => {
  const shown: ShowNotificationOptions[] = [];
  const listenedEvents: string[] = [];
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
        "Notifications.show": async (note: ShowNotificationOptions) => {
          shown.push(note);
          return true;
        },
        "Notifications.on": (event: string) => {
          listenedEvents.push(event);
          return null;
        },
      },
    },
  });
  await app.waitFor("id:date-strip");
  expect(listenedEvents).toContain("press");
  expect(app.texts().join(" ")).toContain("2026年11月20日");
  await app.waitUntil(() => shown.some((n) => n.title === "晨间概览"), { timeout: 3000 });
  await app.waitUntil(() => shown.some((n) => n.title === "任务到期提醒"), { timeout: 3000 });

  const digest = shown.find((n) => n.title === "晨间概览")!;
  expect(digest.id).toBe("kanon-digest-2026-11-20");
  expect(digest.icon).toBeTruthy();
  expect(digest.actions ?? []).toEqual([]);

  const due = shown.find((n) => n.title === "任务到期提醒")!;
  expect(due.id).toMatch(/^kanon-due-\d+-2026-11-20$/);
  expect(due.icon).toBeTruthy();
  expect(due.actions).toEqual([
    { id: "complete", label: "标记完成" },
    { id: "view", label: "查看任务" },
  ]);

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
