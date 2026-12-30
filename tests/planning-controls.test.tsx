import { expect, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

const QUICK_ADD = "text:添加任务，回车保存到所选日期";

test("Today date strip, quick-add to selected date, completion toggle, and restart persistence", async () => {
  const ctx = createIsolatedWorkspace("kanon-today-strip");
  const clockMs = floatingLocalTimeMs("2026-11-20 09:30");

  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });

  await app.waitFor("id:date-strip");
  expect(app.texts().join(" ")).toContain("2026年11月20日 周五");
  expect(app.texts().join(" ")).toContain("早上好");

  // Pick tomorrow via the interactive date strip.
  await app.press("label:选择 2026-11-21");
  await app.waitFor("text:11月21日");
  expect(app.texts().join(" ")).toContain("当日安排");

  // Quick-add saves to the selected date (2026-11-21), not today.
  await app.type(QUICK_ADD, "明天评审");
  await app.press("id:quick-add");
  await app.waitFor("text:明天评审");
  await app.waitFor("text:任务详情", { timeout: 2000 });
  await app.press("label:关闭任务详情");

  // Jump back to today and verify tomorrow's task is absent on today.
  await app.press("id:goto-today");
  await app.waitFor("text:2026年11月20日 周五");
  expect(app.shows("text:明天评审")).toBe(false);

  // Add a task on today via Enter and complete it.
  await app.type(QUICK_ADD, "今日站会");
  await app.keyboard.press("enter");
  await app.waitFor("text:今日站会");
  await app.press("label:完成 今日站会 >> nth=0");
  await app.waitFor("text:已完成");
  await app.press("label:关闭任务详情");

  // Reopen the isolated SQLite workspace to confirm full restart persistence.
  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });
  await reopened.waitFor("id:date-strip");
  await reopened.waitFor("text:今日站会");
  expect(reopened.texts().join(" ")).toContain("还有 0 项任务待处理。");

  await reopened.press("label:选择 2026-11-21");
  await reopened.waitFor("text:明天评审");
});

test("Today Carryover preview and one-click Carryover preserve Due Date and Due Time across restart", async () => {
  const ctx = createIsolatedWorkspace("kanon-today-carryover");
  ctx.seed((ws) => {
    ws.createTask({
      title: "结转检查",
      priority: "high",
      scheduledDate: "2026-11-19",
      scheduledTime: "08:30",
      dueDate: "2026-11-22",
      dueTime: "17:00",
    });
    ws.createTask({
      title: "已完成昨日任务",
      status: "done",
      scheduledDate: "2026-11-19",
      scheduledTime: "11:00",
    });
  }, "2026-11-19 08:30");

  const clockMs = floatingLocalTimeMs("2026-11-20 09:00");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });

  await app.waitFor("id:carryover-strip");
  expect(app.texts("id:carryover-strip").join(" ")).toContain("昨日结转 · 1 项");
  expect(app.shows("id:carryover-preview")).toBe(false);

  // Expand Carryover preview and verify only active task is listed.
  await app.press("label:展开结转任务");
  await app.waitFor("id:carryover-preview");
  expect(app.texts("id:carryover-preview").join(" ")).toContain("结转检查");
  expect(app.shows("text:已完成昨日任务")).toBe(false);

  // Execute one-click Carryover.
  await app.press("id:carryover");
  await app.waitFor("id:carryover-strip", { state: "gone" });
  await app.waitFor("id:today-task-list >> text:结转检查");

  // Scheduled time 08:30 must be cleared while Due Date/Time stay intact.
  const todayText = app.texts("id:today-task-list").join(" ");
  expect(todayText).not.toContain("08:30");
  expect(todayText).toContain("截止 2026-11-22 17:00");

  // Reopen the SQLite workspace to confirm Carryover persisted.
  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: floatingLocalTimeMs("2026-11-20 10:00"),
  });
  await reopened.waitFor("id:today-task-list >> text:结转检查");
  expect(reopened.shows("id:carryover-strip")).toBe(false);
  const persisted = reopened.texts("id:today-task-list").join(" ");
  expect(persisted).not.toContain("08:30");
  expect(persisted).toContain("截止 2026-11-22 17:00");
});

test("Upcoming multi-day stream switches list/board and updates live on workspace clock midnight", async () => {
  const ctx = createIsolatedWorkspace("kanon-upcoming-clock");
  ctx.seed((ws) => {
    ws.createTask({
      title: "明日规划",
      priority: "high",
      scheduledDate: "2026-11-21",
      scheduledTime: "10:00",
      dueDate: "2026-11-21",
      dueTime: "18:00",
    });
    ws.createTask({
      title: "周日复盘",
      priority: "medium",
      scheduledDate: "2026-11-22",
    });
    ws.createTask({
      title: "下周发布",
      priority: "low",
      scheduledDate: "2026-11-25",
    });
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: floatingLocalTimeMs("2026-11-20 09:00"),
  });

  await app.press("id:nav-即将到来");
  await app.waitFor("id:upcoming-list");
  const listText = app.texts("id:upcoming-list").join(" ");
  expect(listText).toContain("2026年11月21日 周六");
  expect(listText).toContain("明日规划");
  expect(listText).toContain("2026年11月22日 周日");
  expect(listText).toContain("周日复盘");
  expect(listText).toContain("2026年11月25日 周三");
  expect(listText).toContain("下周发布");

  // Switch to Board mode and confirm day lanes render.
  await app.press("label:视图 看板");
  await app.waitFor("id:upcoming-board");
  const boardText = app.texts("id:upcoming-board").join(" ");
  expect(boardText).toContain("明日规划");
  expect(boardText).toContain("周日复盘");
  expect(boardText).toContain("下周发布");

  // Switch back to List mode and advance the workspace clock across midnight.
  await app.press("label:视图 列表");
  await app.waitFor("id:upcoming-list");
  await app.clock!.fastForward(24 * 60 * 60 * 1000);

  // Now today is 2026-11-21, so 明日规划 drops out of Upcoming while later days remain.
  await app.waitUntil(() => !app.texts("id:upcoming-list").join(" ").includes("明日规划"), {
    timeout: 3000,
  });
  const afterMidnight = app.texts("id:upcoming-list").join(" ");
  expect(afterMidnight).toContain("周日复盘");
  expect(afterMidnight).toContain("下周发布");

  // Confirm reopened workspace at the new date matches.
  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: floatingLocalTimeMs("2026-11-21 09:00"),
  });
  await reopened.press("id:nav-即将到来");
  await reopened.waitFor("id:upcoming-list");
  const reopenedText = reopened.texts("id:upcoming-list").join(" ");
  expect(reopenedText).not.toContain("明日规划");
  expect(reopenedText).toContain("周日复盘");
  expect(reopenedText).toContain("下周发布");
});
