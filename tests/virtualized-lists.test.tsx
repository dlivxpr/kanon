import { expect, test } from "nsh/test";
import {
  createIsolatedWorkspace,
  floatingLocalTimeMs,
} from "./support/workspace.ts";

test("Tasks view groups mutually exclusively, filters cleanly, and triggers Quick Create", async () => {
  const ctx = createIsolatedWorkspace("kanon-tasks-groups");
  const seed = await ctx.openApp("./planning-seed.probe.tsx", {
    platform: "macos",
  });
  await seed.press("id:seed-many");
  await seed.waitFor("text:many-done");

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
  const seed = await ctx.openApp("./planning-seed.probe.tsx", {
    platform: "macos",
  });
  await seed.press("id:seed-many");
  await seed.waitFor("text:many-done");

  const clockMs = floatingLocalTimeMs("2026-11-20 09:00");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: clockMs,
  });

  await app.press("id:nav-待办");
  await app.waitFor("id:tasks-list");
  await app.waitFor("id:tasks-list >> text:逾期修复 000");

  // Record a layout sample of the list viewport.
  const listLayout = app.layout("id:tasks-list");
  expect(listLayout).not.toBeNull();
  expect(listLayout!.height).toBeGreaterThan(200);

  // Scroll deeply down through the virtualized 60+ item Inbox list to force cell recycling.
  for (let step = 0; step < 8; step++) {
    await app.wheel("id:tasks-list", { y: 320 });
  }
  await app.waitUntil(
    () => app.shows("id:tasks-list >> text:收件箱任务 045") || app.shows("id:tasks-list >> text:收件箱任务 055") || app.shows("id:tasks-list >> text:收件箱任务 059"),
    { timeout: 3000 },
  );

  // Pick a deep scrolled-in item that definitely reused a recycled cell.
  const targetTitle = app.shows("id:tasks-list >> text:收件箱任务 055")
    ? "收件箱任务 055"
    : app.shows("id:tasks-list >> text:收件箱任务 050")
      ? "收件箱任务 050"
      : "收件箱任务 045";

  // Header/first overdue item should be off-screen (not leaked into recycled cells).
  expect(app.shows("id:tasks-list >> text:逾期修复 000")).toBe(false);

  // Toggle completion on the recycled cell — must mutate ONLY that task, never an earlier item.
  const beforePos = app.layout(`id:tasks-list >> text:${targetTitle}`)?.y;
  const neighborBeforeY = app.layout("id:tasks-list >> text:收件箱任务 054")?.y;
  expect(beforePos).toBeDefined();
  expect(neighborBeforeY).toBeDefined();

  await app.press(`label:完成 ${targetTitle}`);
  // Completing the recycled task updates summary live (64 -> 63) and moves ONLY that task into 已完成
  // while preserving scroll position down in the scrolled range.
  await app.waitFor("text:63 项未完成任务");
  expect(app.shows("id:tasks-list >> text:逾期修复 000")).toBe(false);
  expect(app.shows("id:tasks-list >> text:已完成")).toBe(true);
  expect(app.shows(`id:tasks-list >> text:${targetTitle}`)).toBe(true);
  // Neighboring task stays untouched in Inbox at the exact same scroll offset.
  expect(app.shows("id:tasks-list >> text:收件箱任务 054")).toBe(true);
  expect(app.shows("id:tasks-list >> text:收件箱任务 056")).toBe(true);
  const afterScrollY = app.layout("id:tasks-list >> text:收件箱任务 054")?.y;
  expect(afterScrollY).toBe(neighborBeforeY);

  // Scroll back to top and confirm earlier item 逾期修复 000 stayed active and untouched.
  for (let step = 0; step < 12; step++) {
    await app.wheel("id:tasks-list", { y: -400 });
  }
  await app.waitFor("id:tasks-list >> text:逾期修复 000");

  // Reopen SQLite workspace and verify only targetTitle moved to Completed.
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
