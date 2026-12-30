import type { KanonWorkspace } from "kanon-native";
import { expect, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

function seedManyTasks(ws: KanonWorkspace): void {
  const project = ws.createProject("核心迁移", "#3b82f6", "📦", null, null);
  ws.createTask({
    title: "逾期修复 000",
    priority: "high",
    scheduledDate: "2026-11-18",
    dueDate: "2026-11-18",
  });
  const todayTask = ws.createTask({
    title: "今天站会 001",
    priority: "high",
    projectId: project.id,
    scheduledDate: "2026-11-20",
    scheduledTime: "09:30",
  });
  ws.addSubtask(todayTask.task.id, "同步进度");
  ws.addSubtask(todayTask.task.id, "确认阻塞");
  ws.createTask({
    title: "即将到来 002",
    priority: "medium",
    scheduledDate: "2026-11-23",
  });
  ws.createTask({
    title: "项目未排期 003",
    priority: "low",
    projectId: project.id,
  });
  for (let i = 0; i < 60; i++) {
    const padded = String(i).padStart(3, "0");
    ws.createTask({
      title: `收件箱任务 ${padded}`,
      priority: i % 5 === 0 ? "high" : "none",
    });
  }
  ws.createTask({ title: "已完成任务 098", status: "done" });
  ws.createTask({ title: "已取消任务 099", status: "cancelled" });
}

test("Tasks view groups mutually exclusively, filters cleanly, and triggers Quick Create", async () => {
  const ctx = createIsolatedWorkspace("kanon-tasks-groups");
  ctx.seed(seedManyTasks, "2026-11-20 09:00");

  const clockMs = floatingLocalTimeMs("2026-11-20 09:00");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });

  await app.press("id:nav-待办");
  await app.waitFor("id:tasks-list");

  const initial = app.texts("id:tasks-list").join(" ");
  expect(initial).toContain("逾期");
  expect(initial).toContain("逾期修复 000");
  expect(initial).toContain("今天");
  expect(initial).toContain("今天站会 001");
  expect(initial).toContain("即将到来");
  expect(initial).toContain("即将到来 002");
  expect(initial).toContain("收件箱");
  expect(initial).toContain("收件箱任务 000");
  expect(initial).toContain("子任务 0/2");
  // With 60 Inbox items ahead of 未排期, 项目未排期 003 is virtualized off-screen initially.
  expect(initial).not.toContain("项目未排期 003");

  // Status filter: Completed shows only done items.
  await app.press("label:状态筛选 已完成");
  await app.waitFor("id:tasks-list >> text:已完成任务 098");
  expect(app.shows("id:tasks-list >> text:逾期修复 000")).toBe(false);
  expect(app.shows("id:tasks-list >> text:收件箱任务 000")).toBe(false);

  // Project filter: switching back to all status & filtering project shows only project items.
  await app.press("label:状态筛选 全部");
  await app.press("label:项目筛选 核心迁移");
  await app.waitFor("id:tasks-list >> text:今天站会 001");
  await app.waitFor("id:tasks-list >> text:项目未排期 003");
  expect(app.shows("id:tasks-list >> text:收件箱任务 000")).toBe(false);

  // Trigger Quick Create from the Tasks view header button.
  await app.press("label:项目筛选 全部");
  await app.press("label:新建任务");
  await app.waitFor("label:名称");
  await app.type("label:名称", "快速新建验证");
  await app.keyboard.press("enter");
  await app.waitFor("label:名称", { state: "gone" });
  await app.waitFor("text:任务详情");

  // Reopen workspace to confirm creation persisted.
  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });
  await reopened.press("id:nav-待办");
  await reopened.waitFor("id:tasks-list");
  await reopened.press("label:优先级筛选 全部");
  for (let step = 0; step < 10; step++) {
    await reopened.wheel("id:tasks-list", { y: 400 });
  }
  await reopened.waitFor("id:tasks-list >> text:快速新建验证", { timeout: 3000 });
});

test("Tasks virtualized List recycles cells cleanly across off-screen wheel jumps and live mutations", async () => {
  const ctx = createIsolatedWorkspace("kanon-tasks-virtualized");
  ctx.seed(seedManyTasks, "2026-11-20 09:00");

  const clockMs = floatingLocalTimeMs("2026-11-20 09:00");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });

  await app.press("id:nav-待办");
  await app.waitFor("id:tasks-list");
  await app.waitFor("id:tasks-list >> text:逾期修复 000");

  const listLayout = app.layout("id:tasks-list");
  expect(listLayout).not.toBeNull();
  expect(listLayout!.height).toBeGreaterThan(200);

  // Scroll deeply down through the virtualized 60+ item Inbox list to force cell recycling.
  for (let step = 0; step < 8; step++) {
    await app.wheel("id:tasks-list", { y: 320 });
  }
  await app.waitUntil(
    () =>
      app.shows("id:tasks-list >> text:收件箱任务 045") ||
      app.shows("id:tasks-list >> text:收件箱任务 055") ||
      app.shows("id:tasks-list >> text:收件箱任务 059"),
    { timeout: 3000 },
  );

  const targetTitle = app.shows("id:tasks-list >> text:收件箱任务 055")
    ? "收件箱任务 055"
    : app.shows("id:tasks-list >> text:收件箱任务 050")
      ? "收件箱任务 050"
      : "收件箱任务 045";

  expect(app.shows("id:tasks-list >> text:今天站会 001")).toBe(false);
  expect(app.shows("id:tasks-list >> text:收件箱任务 000")).toBe(false);

  const beforePos = app.layout(`id:tasks-list >> text:${targetTitle}`)?.y;
  const neighborBeforeY = app.layout("id:tasks-list >> text:收件箱任务 054")?.y;
  expect(beforePos).toBeDefined();
  expect(neighborBeforeY).toBeDefined();

  await app.press(`label:完成 ${targetTitle}`);
  await app.waitFor("text:63 项未完成任务");
  expect(app.shows("id:tasks-list >> text:逾期修复 000")).toBe(false);
  expect(app.shows("id:tasks-list >> text:已完成")).toBe(true);
  expect(app.shows("id:tasks-list >> text:收件箱任务 054")).toBe(true);
  expect(app.shows("id:tasks-list >> text:收件箱任务 056")).toBe(true);
  const afterScrollY = app.layout("id:tasks-list >> text:收件箱任务 054")?.y;
  expect(afterScrollY).toBe(neighborBeforeY);
  await app.wheel("id:tasks-list", { y: 200 });
  await app.waitFor(`id:tasks-list >> text:${targetTitle}`);

  // Scroll back to top and confirm earlier item 逾期修复 000 stayed active and untouched.
  for (let step = 0; step < 12; step++) {
    await app.wheel("id:tasks-list", { y: -400 });
  }
  await app.waitFor("id:tasks-list >> text:逾期修复 000");

  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });
  await reopened.press("id:nav-待办");
  await reopened.waitFor("id:tasks-list");
  await reopened.press("label:状态筛选 已完成");
  await reopened.waitFor(`id:tasks-list >> text:${targetTitle}`);
  expect(reopened.shows("id:tasks-list >> text:逾期修复 000")).toBe(false);
});
