import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace";

const FIXED_TIME = floatingLocalTimeMs("2026-11-20 09:00");

test("acceptance: project -> document -> today task -> complete -> restart stays in sync", async () => {
  const ctx = createIsolatedWorkspace("kanon-acceptance-journey");
  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:project-new");

  // 1. Create a Project with a same-named Knowledge Base.
  await app.press("id:project-new");
  await app.waitFor("text:新建项目");
  await app.type("label:项目名称", "Q4 验收项目");
  await app.press("label:新建同名知识库");
  await app.press("id:project-save");
  await app.waitFor("id:project-view >> text:Q4 验收项目");

  // 2. Create a linked Document inside the Project.
  await app.press("role:tab[关联文档]");
  await app.waitFor("id:project-doc-create");
  await app.press("id:project-doc-create");
  await app.waitFor("text:未命名文档");

  // 3. Create a Task in the Project and schedule it for today.
  await app.press("role:tab[任务列表]");
  await app.waitFor("label:添加项目任务，回车创建");
  await app.type("label:添加项目任务，回车创建", "核对验收文档");
  await app.press("id:project-quick-add");
  await app.waitFor("id:project-task-list >> text:核对验收文档");

  await app.press("label:打开任务 核对验收文档");
  await app.waitFor("text:排期日 (YYYY-MM-DD)");
  await app.clear("text:排期日 (YYYY-MM-DD)");
  await app.type("text:排期日 (YYYY-MM-DD)", "2026-11-20");
  await app.keyboard.press("enter");

  // 4. Jump to Today, complete the Task, and verify Project Overview reflects completion.
  await app.press("id:nav-今天");
  await app.waitFor("id:today-task-list >> text:核对验收文档");
  await app.press("id:today-task-list >> label:完成 核对验收文档");

  // 5. Reopen the exact same SQLite workspace and verify persistence across all views.
  const reopened = await ctx.reopen("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await reopened.waitFor("id:today-task-list >> text:核对验收文档");
  expect(reopened.accessibility("label:完成 核对验收文档")?.checked).toBe("true");

  await reopened.press("id:sidebar-project >> text:Q4 验收项目");
  await reopened.waitFor("id:project-view >> text:Q4 验收项目");
  await reopened.waitFor("text:已完成");
  expect(reopened.texts("id:project-view").join(" ")).toContain("1");

  await reopened.press("role:tab[任务列表]");
  await reopened.waitFor("id:project-task-list >> text:核对验收文档");
  expect(reopened.accessibility("label:完成 核对验收文档")?.checked).toBe("true");
});

test("acceptance: trashing a project removes it from sidebar while keeping its tasks in Tasks view", async () => {
  const ctx = createIsolatedWorkspace("kanon-acceptance-trash");
  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:project-new");

  await app.press("id:project-new");
  await app.waitFor("text:新建项目");
  await app.type("label:项目名称", "待归档项目");
  await app.press("id:project-save");
  await app.waitFor("id:project-view >> text:待归档项目");

  await app.press("role:tab[任务列表]");
  await app.waitFor("label:添加项目任务，回车创建");
  await app.type("label:添加项目任务，回车创建", "保留下来的项目任务");
  await app.press("id:project-quick-add");
  await app.waitFor("id:project-task-list >> text:保留下来的项目任务");

  // Move project to trash and confirm active route falls back cleanly away from the trashed project.
  await app.press("label:项目菜单");
  await app.press("text:移入回收站");
  await app.waitFor("id:project-view", { state: "gone" });
  expect(app.shows("id:sidebar-project >> text:待归档项目")).toBe(false);

  // Its task remains intact and visible in the global Tasks view even after restart.
  const reopened = await ctx.reopen("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-待办");
  await reopened.press("id:nav-待办");
  await reopened.waitFor("id:tasks-list >> text:保留下来的项目任务");
  expect(reopened.shows("id:sidebar-project >> text:待归档项目")).toBe(false);
});

test("acceptance: compact viewport drawers obey strict Escape stacking priority", async () => {
  const ctx = createIsolatedWorkspace("kanon-acceptance-escape");
  const app = await ctx.openApp("../App.tsx", {
    width: 640,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:window-topbar");

  // Open sidebar drawer, then open global search modal on top.
  await app.press("label:切换侧栏");
  await app.waitFor("id:nav-待办");
  await app.keyboard.press("cmd+k");
  await app.waitFor("role:dialog[全局搜索]");

  // First Escape closes only the top command palette modal, leaving the drawer open.
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[全局搜索]", { state: "gone" });
  expect(app.shows("id:nav-待办")).toBe(true);

  // Second Escape closes the sidebar drawer.
  await app.keyboard.press("escape");
  await app.waitFor("id:nav-待办", { state: "gone" });
});
