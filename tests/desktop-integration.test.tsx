import type { MenuItem } from "nsh/desktop";
import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs, openKanon } from "./support/workspace.ts";

function findSubmenuItem(menu: MenuItem[], topLabel: string, itemLabel: string) {
  const top = menu.find((entry): entry is Extract<MenuItem, { submenu?: unknown }> =>
    Boolean(entry && "label" in entry && entry.label === topLabel),
  );
  const children = (top?.submenu ?? []) as MenuItem[];
  return children.find((entry): entry is Extract<MenuItem, { label?: string }> =>
    Boolean(entry && "label" in entry && entry.label === itemLabel),
  );
}

test("middle-click closes unpinned tab, opens nav in new tab, and mouse back/forward navigate history", async () => {
  const app = await openKanon("../App.tsx", { width: 1280, height: 800, platform: "macos" });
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
  const app = await openKanon("../App.tsx", {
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

test("notification press routes digest to Today and due-task body/view action to Task Detail", async () => {
  let taskId = 0;
  let trashedTaskId = 0;
  const ctx = createIsolatedWorkspace("kanon-notif-routing");
  ctx.seed((ws) => {
    taskId = ws.createTask({
      title: "通知详情目标任务",
      dueDate: "2026-11-20",
      dueTime: "09:30",
    }).task.id;
    trashedTaskId = ws.createTask({
      title: "已删除通知任务",
      dueDate: "2026-11-20",
      dueTime: "10:00",
    }).task.id;
    ws.moveTaskToTrash(trashedTaskId);
  }, "2026-11-20 09:00");
  expect(taskId).toBe(1);
  expect(trashedTaskId).toBe(2);

  const app = await ctx.openApp("./notification-press.harness.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: floatingLocalTimeMs("2026-11-20 09:00"),
  });
  await app.waitFor("id:date-strip");

  // Navigate away from Today, then press the morning digest notification.
  await app.press("id:nav-待办");
  await app.waitFor("id:date-strip", { state: "gone" });
  await app.press("id:notif-press-digest");
  await app.waitFor("id:date-strip");
  expect(app.texts("id:notif-focus-count")[0]).toBe("focus:1");

  // Press the due-task notification body -> activates window and opens Task Detail.
  await app.press("id:notif-press-body");
  await app.waitFor("id:context-pane >> text:任务详情");
  await app.waitUntil(() => app.value("id:context-pane >> label:任务标题") === "通知详情目标任务", {
    timeout: 2000,
  });
  expect(app.texts("id:notif-focus-count")[0]).toBe("focus:2");

  // Close detail and trigger "view" action -> activates window and reopens Task Detail.
  await app.press("id:context-pane >> label:关闭任务详情");
  await app.waitFor("id:context-pane >> text:任务速览");
  await app.press("id:notif-press-view");
  await app.waitFor("id:context-pane >> text:任务详情");
  expect(app.value("id:context-pane >> label:任务标题")).toBe("通知详情目标任务");
  expect(app.texts("id:notif-focus-count")[0]).toBe("focus:3");

  // Pressing view on a trashed Task activates window without reopening stale detail.
  await app.press("id:context-pane >> label:关闭任务详情");
  await app.waitFor("id:context-pane >> text:任务速览");
  await app.press("id:notif-press-view-trashed");
  expect(app.shows("id:context-pane >> text:任务速览")).toBe(true);
  expect(app.texts("id:notif-focus-count")[0]).toBe("focus:4");
});

test("notification complete action marks Task done with sound, preserves Due Date, and ignores stale Tasks", async () => {
  let taskId = 0;
  let trashedTaskId = 0;
  const ctx = createIsolatedWorkspace("kanon-notif-complete");
  ctx.seed((ws) => {
    ws.setPreference("completion_sound", "true");
    taskId = ws.createTask({
      title: "通知直接完成任务",
      dueDate: "2026-11-20",
      dueTime: "09:30",
    }).task.id;
    trashedTaskId = ws.createTask({
      title: "已回收站完成任务",
      dueDate: "2026-11-20",
      dueTime: "09:45",
    }).task.id;
    ws.moveTaskToTrash(trashedTaskId);
  }, "2026-11-20 09:00");
  expect(taskId).toBe(1);
  expect(trashedTaskId).toBe(2);

  const app = await ctx.openApp("./notification-press.harness.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: floatingLocalTimeMs("2026-11-20 09:00"),
  });
  await app.waitFor("id:date-strip");

  // Complete action marks Task done in SQLite, plays preloaded tone, and preserves Due Date/Time.
  await app.press("id:notif-press-complete");
  await app.waitUntil(
    () => ctx.inspect((ws) => ws.task(taskId)?.task.status === "done", "2026-11-20 09:00"),
    { timeout: 3000 },
  );
  await app.waitUntil(() => app.audio().filter((c) => c.command === "play").length === 1, {
    timeout: 2000,
  });

  const completed = ctx.inspect((ws) => ws.task(taskId)?.task ?? null, "2026-11-20 09:00");
  expect(completed?.status).toBe("done");
  expect(completed?.dueDate).toBe("2026-11-20");
  expect(completed?.dueTime).toBe("09:30");

  // Pressing complete again on an already-completed Task must stay done without replaying sound.
  await app.press("id:notif-press-complete");
  expect(ctx.inspect((ws) => ws.task(taskId)?.task.status, "2026-11-20 09:00")).toBe("done");
  expect(app.audio().filter((c) => c.command === "play").length).toBe(1);

  // Pressing complete on a trashed or missing Task is a safe no-op.
  await app.press("id:notif-press-complete-trashed");
  await app.press("id:notif-press-complete-missing");
  expect(ctx.inspect((ws) => ws.task(trashedTaskId)?.task.status, "2026-11-20 09:00")).toBe("todo");
  expect(app.audio().filter((c) => c.command === "play").length).toBe(1);
});

test("notification complete action stays silent when completion sound preference is disabled", async () => {
  let taskId = 0;
  const ctx = createIsolatedWorkspace("kanon-notif-silent");
  ctx.seed((ws) => {
    ws.setPreference("completion_sound", "false");
    taskId = ws.createTask({
      title: "静音完成通知任务",
      dueDate: "2026-11-20",
      dueTime: "09:30",
    }).task.id;
  }, "2026-11-20 09:00");
  expect(taskId).toBe(1);

  const app = await ctx.openApp("./notification-press.harness.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: floatingLocalTimeMs("2026-11-20 09:00"),
  });
  await app.waitFor("id:date-strip");

  await app.press("id:notif-press-complete");
  await app.waitUntil(
    () => ctx.inspect((ws) => ws.task(taskId)?.task.status === "done", "2026-11-20 09:00"),
    { timeout: 3000 },
  );
  expect(app.audio().filter((c) => c.command === "play").length).toBe(0);
});

test("macOS application menu updates reactively across route, tab, sidebar, and panel changes", async () => {
  const ctx = createIsolatedWorkspace("reactive-macos-menu");
  ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("菜单测试库");
    ws.createDocument(book.id, null, "菜单文档");
  });

  const capturedMenus: MenuItem[][] = [];
  const latest = () => capturedMenus[capturedMenus.length - 1] ?? [];

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    modules: {
      "nsh/desktop": {
        isAvailable: true,
        "Menu.setApplicationMenu": (items: MenuItem[] | null) => {
          if (items) capturedMenus.push(items);
        },
        "Menu.setDockMenu": () => {},
      },
    },
  });
  await app.waitFor("id:window-topbar");
  await app.waitUntil(() => capturedMenus.length >= 1, { timeout: 2000 });

  // Initially on Today, 1 unpinned tab, no closed tabs, sidebar + panel visible.
  expect(findSubmenuItem(latest(), "编辑", "查找…")?.disabled).toBe(true);
  expect(findSubmenuItem(latest(), "编辑", "查找并替换…")?.disabled).toBe(true);
  expect(findSubmenuItem(latest(), "显示", "切换阅读与编辑态")?.disabled).toBe(true);
  expect(findSubmenuItem(latest(), "文件", "关闭标签页")?.disabled).toBe(false);
  expect(findSubmenuItem(latest(), "文件", "恢复刚关闭的标签页")?.disabled).toBe(true);
  expect(findSubmenuItem(latest(), "显示", "折叠或展开主导航")?.checked).toBe(true);
  expect(findSubmenuItem(latest(), "显示", "展开或收起上下文面板")?.checked).toBe(true);
  expect(findSubmenuItem(latest(), "窗口", "切换到下一个标签页")?.disabled).toBe(true);

  // Pin active tab -> Close Tab becomes disabled.
  await app.press("id:tab-chip-1 >> label:固定标签页");
  await app.waitUntil(() => findSubmenuItem(latest(), "文件", "关闭标签页")?.disabled === true, {
    timeout: 2000,
  });

  // Open a new tab and close it -> Reopen Closed Tab becomes enabled.
  await app.press("新建标签页");
  await app.waitUntil(
    () => findSubmenuItem(latest(), "窗口", "切换到下一个标签页")?.disabled === false,
    { timeout: 2000 },
  );
  await app.press("id:tab-chip-2 >> label:关闭标签页");
  await app.waitUntil(
    () => findSubmenuItem(latest(), "文件", "恢复刚关闭的标签页")?.disabled === false,
    { timeout: 2000 },
  );

  // Toggle context panel & sidebar -> checked state tracks live visibility.
  await app.press("label:切换上下文面板");
  await app.waitUntil(
    () => findSubmenuItem(latest(), "显示", "展开或收起上下文面板")?.checked === false,
    { timeout: 2000 },
  );
  await app.press("label:切换侧栏");
  await app.waitUntil(
    () => findSubmenuItem(latest(), "显示", "折叠或展开主导航")?.checked === false,
    { timeout: 2000 },
  );
  await app.press("label:切换侧栏");
  await app.waitUntil(
    () => findSubmenuItem(latest(), "显示", "折叠或展开主导航")?.checked === true,
    { timeout: 2000 },
  );

  // Open a Document -> find, replace, and read/edit toggle become enabled.
  await app.press("id:nav-知识库");
  await app.waitFor("text:菜单测试库 >> nth=0");
  await app.press("text:菜单测试库 >> nth=0");
  await app.waitFor("text:菜单文档 >> nth=0");
  await app.press("text:菜单文档 >> nth=0");
  await app.waitFor("id:document-paper");
  await app.waitUntil(() => findSubmenuItem(latest(), "编辑", "查找…")?.disabled === false, {
    timeout: 2000,
  });
  expect(findSubmenuItem(latest(), "编辑", "查找并替换…")?.disabled).toBe(false);
  expect(findSubmenuItem(latest(), "显示", "切换阅读与编辑态")?.disabled).toBe(false);
});

test("task overview and start page recent documents use Select filters by label", async () => {
  const ctx = createIsolatedWorkspace("select-filters-overview-start");
  ctx.seed((ws) => {
    ws.createTask({ title: "高优任务", priority: "high" });
    ws.createTask({ title: "普通任务", priority: "low" });
    ws.createTask({ title: "已完成任务", priority: "medium", status: "done" });

    const bookA = ws.createKnowledgeBase("产品库");
    const bookB = ws.createKnowledgeBase("技术库");
    ws.createDocument(bookA.id, null, "路线图文档");
    ws.createDocument(bookB.id, null, "架构设计文档");
  });

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
  });

  // Task Overview filter Select.
  await app.waitFor("id:context-pane >> text:高优任务");
  await app.waitFor("id:context-pane >> text:普通任务");
  await app.press("label:筛选收件箱任务");
  await app.waitFor("role:option[高优先级]");
  await app.press("role:option[高优先级]");
  await app.waitFor("id:context-pane >> text:高优任务");
  expect(app.shows("id:context-pane >> text:普通任务")).toBe(false);
  expect(app.shows("id:context-pane >> text:已完成任务")).toBe(false);

  await app.press("label:筛选收件箱任务");
  await app.waitFor("role:option[已完成]");
  await app.press("role:option[已完成]");
  await app.waitFor("id:context-pane >> text:已完成任务");
  expect(app.shows("id:context-pane >> text:高优任务")).toBe(false);

  // Start page recent Documents Knowledge Base filter Select.
  await app.press("新建标签页");
  await app.waitFor("id:start-heading");
  await app.waitFor("text:路线图文档");
  await app.waitFor("text:架构设计文档");

  await app.press("label:按知识库筛选最近文档");
  await app.waitFor("role:option[技术库]");
  await app.press("role:option[技术库]");
  await app.waitFor("text:架构设计文档");
  expect(app.shows("text:路线图文档")).toBe(false);

  await app.press("label:按知识库筛选最近文档");
  await app.waitFor("role:option[全部知识库]");
  await app.press("role:option[全部知识库]");
  await app.waitFor("text:路线图文档");
  await app.waitFor("text:架构设计文档");
});
