import type { KanonWorkspace } from "kanon-native";
import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace";

const FIXED_TIME = floatingLocalTimeMs("2026-11-20 09:00");

function readSnapshot(ctx: ReturnType<typeof createIsolatedWorkspace>) {
  return ctx.inspect((ws) => {
    const projects = ws.projects().map((p) => ({
      id: p.id,
      name: p.name,
      description: p.description,
      color: p.color,
      emoji: p.emoji,
      favorited: ws.projectIsFavorite(p.id),
      linkedBookId: p.linkedBookId,
      linkedGroupNodeId: p.linkedGroupNodeId,
      docCount: ws.projectDocumentCount(p.id),
      milestones: ws.milestones(p.id).map((m) => ({
        id: m.id,
        title: m.title,
        targetDate: m.targetDate,
      })),
      tasks: ws.projectTasks(p.id).map((a) => ({
        id: a.task.id,
        title: a.task.title,
        status: a.task.status,
        projectId: a.task.projectId,
        milestoneId: a.task.milestoneId,
      })),
    }));
    const trashedProjects = ws.trashedProjects().map((p) => ({
      id: p.id,
      name: p.name,
      tasks: ws.projectTasks(p.id).map((a) => ({
        id: a.task.id,
        title: a.task.title,
        projectId: a.task.projectId,
      })),
    }));
    const books = ws.knowledgeBases().map((b) => ({
      id: b.id,
      name: b.name,
      outline: ws.catalogOutline(b.id).map((e) => ({
        id: e.node.id,
        title: e.node.title,
        parentId: e.node.parentId,
        documentId: e.node.documentId,
      })),
    }));
    const groups = ws.taskGroups(null);
    const allTasks = [
      ...groups.overdue,
      ...groups.today,
      ...groups.upcoming,
      ...groups.inbox,
      ...groups.unscheduled,
      ...groups.done,
      ...groups.cancelled,
    ].map((a) => ({
      id: a.task.id,
      title: a.task.title,
      status: a.task.status,
      projectId: a.task.projectId,
      milestoneId: a.task.milestoneId,
    }));
    return { projects, trashedProjects, books, allTasks };
  }, "2026-11-20 09:00");
}

function seedMilestonesAndTasks(ws: KanonWorkspace): void {
  const proj = ws.createProject("研发计划", "#80ad8d", "🎯", null, null);
  const m1 = ws.createMilestone(proj.id, "阶段一", "2026-11-30");
  const t1 = ws.createTask({ title: "设计方案", projectId: proj.id, status: "todo" });
  const t2 = ws.createTask({ title: "接口联调", projectId: proj.id, status: "doing" });
  ws.updateTask(t1.task.id, { milestoneId: { op: "set", value: m1.id } });
  ws.updateTask(t2.task.id, { milestoneId: { op: "set", value: m1.id } });
  ws.createTask({ title: "上线复盘", projectId: proj.id, status: "done" });
}

function seedLinkedDocs(ws: KanonWorkspace): void {
  const book = ws.createKnowledgeBase("技术文档库");
  const group = ws.createCatalogNode(book.id, null, "项目Alpha");
  const otherGroup = ws.createCatalogNode(book.id, null, "其他分组");
  ws.createDocument(book.id, group.id, "架构设计");
  ws.createDocument(book.id, otherGroup.id, "外部文档");
  ws.createProject("Alpha", "#547093", "🛠", book.id, group.id);
}

test("project editor creates, validates, edits, stars, trashes (keeping tasks), restores, and permanently deletes (detaching tasks, keeping KB)", async () => {
  const ctx = createIsolatedWorkspace("proj-lifecycle");
  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:project-new");

  // 1. Open creator: save disabled until name & binding are valid.
  await app.press("id:project-new");
  await app.waitFor("text:新建项目");
  expect(app.accessibility("id:project-save")?.disabled).toBe(true);

  await app.type("label:项目名称", "Q4 产品发布");
  await app.type("label:项目简介", "汇总核心目标与里程碑");
  await app.press("label:🚀");
  await app.press("label:新建同名知识库");
  expect(app.accessibility("id:project-save")?.disabled).not.toBe(true);
  await app.press("id:project-save");

  await app.waitFor("id:project-view >> text:Q4 产品发布");
  await app.waitFor("text:汇总核心目标与里程碑");

  // Star project and edit its metadata (verifying 项目菜单 open state & no double-toggle).
  await app.press("label:收藏项目");
  expect(app.accessibility("label:项目菜单")?.selected).toBe(false);
  await app.press("label:项目菜单");
  await app.waitFor("text:编辑与关联");
  expect(app.accessibility("label:项目菜单")?.selected).toBe(true);
  await app.press("label:项目菜单");
  await app.waitFor("text:编辑与关联", { state: "gone" });
  expect(app.accessibility("label:项目菜单")?.selected).toBe(false);
  await app.press("label:项目菜单");
  await app.waitFor("text:编辑与关联");
  await app.press("text:编辑与关联");
  await app.waitFor("text:编辑项目");
  await app.clear("label:项目名称");
  await app.type("label:项目名称", "Q4 发布冲刺");
  await app.press("id:project-save");
  await app.waitFor("id:project-view >> text:Q4 发布冲刺");

  // Verify persistence directly via SQLite.
  const snap1 = readSnapshot(ctx);
  expect(snap1.projects.length).toBe(1);
  expect(snap1.projects[0].name).toBe("Q4 发布冲刺");
  expect(snap1.projects[0].description).toBe("汇总核心目标与里程碑");
  expect(snap1.projects[0].emoji).toBe("🚀");
  expect(snap1.projects[0].favorited).toBe(true);
  expect(snap1.books.length).toBe(1);
  expect(snap1.books[0].name).toBe("Q4 产品发布");

  // Seed lifecycle workspace for task retention/trash/restore/purge flow.
  const ctx2 = createIsolatedWorkspace("proj-adr0001");
  ctx2.seed((ws) => {
    const book = ws.createKnowledgeBase("产品库");
    const doc = ws.createDocument(book.id, null, "需求说明");
    ws.saveDocument(doc.id, "需求说明", "保留文档");
    const proj = ws.createProject("季度发布", "#547093", "🚀", book.id, null);
    ws.createTask({ title: "准备发布说明", projectId: proj.id, status: "todo" });
    ws.createMilestone(proj.id, "内测节点", "2026-12-01");
  }, "2026-11-20 09:00");
  const before = readSnapshot(ctx2);
  const p2 = before.projects[0];
  expect(p2.tasks.length).toBe(1);

  const app2 = await ctx2.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  app2.onDialog(() => "彻底删除");
  await app2.waitFor("id:sidebar-project >> text:季度发布");
  await app2.press("id:sidebar-project >> text:季度发布");
  await app2.waitFor("id:project-view >> text:季度发布");

  // Trash project: Task assignment retained in DB; project leaves live sidebar.
  await app2.press("label:项目菜单");
  await app2.press("text:移入回收站");
  await app2.waitFor("id:sidebar-project >> text:季度发布", { state: "gone", timeout: 2000 });
  await app2.waitFor("text:准备发布说明");

  const trashedSnap = readSnapshot(ctx2);
  expect(trashedSnap.projects.length).toBe(0);
  expect(trashedSnap.trashedProjects.length).toBe(1);
  expect(trashedSnap.trashedProjects[0].tasks.length).toBe(1);
  expect(trashedSnap.trashedProjects[0].tasks[0].projectId).toBe(p2.id);

  // Restore project from Trash, confirm back in sidebar.
  await app2.press("id:nav-回收站");
  await app2.waitFor(`id:project-restore-${p2.id}`);
  await app2.press(`id:project-restore-${p2.id}`);
  await app2.waitFor("id:sidebar-project >> text:季度发布");

  // Trash again, then permanently delete via native AlertDialog -> Tasks detached, KB preserved.
  const dialogs: string[] = [];
  app2.onDialog((d) => {
    if (d.title) dialogs.push(d.title);
    return "确认删除";
  });
  await app2.press("id:sidebar-project >> text:季度发布");
  await app2.waitFor("id:project-view >> text:季度发布");
  await app2.press("label:项目菜单");
  await app2.press("text:移入回收站");
  await app2.press("id:nav-回收站");
  await app2.waitFor(`id:project-delete-${p2.id}`);
  await app2.press(`id:project-delete-${p2.id}`);
  await app2.waitFor(`id:project-delete-${p2.id}`, { state: "gone", timeout: 2000 });
  expect(dialogs).toEqual(["彻底删除项目？"]);

  const purgedSnap = readSnapshot(ctx2);
  expect(purgedSnap.projects.length).toBe(0);
  expect(purgedSnap.trashedProjects.length).toBe(0);
  expect(purgedSnap.allTasks.length).toBe(1);
  expect(purgedSnap.allTasks[0].title).toBe("准备发布说明");
  expect(purgedSnap.allTasks[0].projectId).toBeNull();
  expect(purgedSnap.allTasks[0].milestoneId).toBeNull();
  expect(purgedSnap.books.length).toBe(1);
  expect(purgedSnap.books[0].name).toBe("产品库");
});

test("project overview displays live metrics and supports milestone CRUD with target date validation", async () => {
  const ctx = createIsolatedWorkspace("proj-overview");
  ctx.seed(seedMilestonesAndTasks, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:sidebar-project >> text:研发计划");
  await app.press("id:sidebar-project >> text:研发计划");
  await app.waitFor("id:project-view >> text:研发计划");
  await app.waitFor("text:33%");
  await app.waitFor("id:project-milestones-list >> text:阶段一");
  await app.waitFor("id:project-milestones-list >> text:2026-11-30");
  await app.waitFor("id:project-milestones-list >> text:0/2 项完成");

  // Expand milestone tasks and complete one task -> progress updates live!
  await app.press("label:切换里程碑任务清单");
  await app.waitFor("id:project-milestones-list >> text:设计方案");
  await app.press("label:完成 设计方案");
  await app.waitFor("id:project-milestones-list >> text:1/2 项完成");
  await app.waitFor("text:66%");

  // Inline edit milestone using localized Chinese DatePicker and rename milestone.
  await app.press("label:编辑里程碑 阶段一");
  await app.press("label:清除目标日期");
  await app.press("label:目标日期");
  await app.waitFor("text:11月");
  await app.waitFor("text:2026年");
  await app.press("label:下一月");
  await app.waitFor("label:2026-12-15");
  await app.press("label:2026-12-15");
  await app.clear("label:里程碑名称");
  await app.type("label:里程碑名称", "核心交付");
  await app.press("id:milestone-save");
  await app.waitFor("id:project-milestones-list >> text:核心交付");
  await app.waitFor("id:project-milestones-list >> text:2026-12-15");

  // Add new milestone using localized Chinese DatePicker.
  await app.type("label:里程碑名称，回车添加", "灰度发布");
  await app.press("label:新里程碑目标日期");
  await app.waitFor("label:下一月");
  await app.press("label:下一月");
  await app.waitFor("label:2026-12-28");
  await app.press("label:2026-12-28");
  await app.press("id:milestone-add");
  await app.waitFor("id:project-milestones-list >> text:灰度发布");
  await app.waitFor("id:project-milestones-list >> text:2026-12-28");

  // Delete milestone: assigned tasks remain intact in the project.
  await app.press("id:project-milestones-list >> label:删除里程碑 >> nth=0");
  await app.waitFor("id:project-milestones-list >> text:核心交付", {
    state: "gone",
    timeout: 2000,
  });

  const snap = readSnapshot(ctx);
  expect(snap.projects[0].milestones.map((m) => [m.title, m.targetDate])).toEqual([
    ["灰度发布", "2026-12-28"],
  ]);
  expect(snap.projects[0].tasks.length).toBe(3);
  const designTask = snap.projects[0].tasks.find((t) => t.title === "设计方案")!;
  expect(designTask.status).toBe("done");
  expect(designTask.milestoneId).toBeNull();

  // Reopen workspace and confirm Milestone target date persisted in SQLite.
  const reopened = await ctx.reopen("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await reopened.waitFor("id:sidebar-project >> text:研发计划");
  await reopened.press("id:sidebar-project >> text:研发计划");
  await reopened.waitFor("id:project-milestones-list >> text:灰度发布");
  await reopened.waitFor("id:project-milestones-list >> text:2026-12-28");
});

test("project task list supports quick-add, status filtering, and status/milestone grouping", async () => {
  const ctx = createIsolatedWorkspace("proj-tasks");
  ctx.seed(seedMilestonesAndTasks, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:sidebar-project >> text:研发计划");
  await app.press("id:sidebar-project >> text:研发计划");
  await app.press("label:任务列表");
  await app.waitFor("id:project-task-list >> text:设计方案");

  // Quick-add task directly into the project.
  await app.type("label:添加项目任务，回车创建", "补充文档");
  await app.press("id:project-quick-add");
  await app.waitFor("id:project-task-list >> text:补充文档");

  // Filter by status.
  await app.press("label:筛选项目任务 进行中");
  await app.waitFor("id:project-task-list >> text:接口联调");
  await app.waitFor("id:project-task-list >> text:设计方案", { state: "gone", timeout: 1500 });

  // Switch back to all and group by milestone.
  await app.press("label:筛选项目任务 全部");
  await app.press("label:按里程碑分组");
  await app.waitFor("id:project-task-list >> text:阶段一");
  await app.waitFor("id:project-task-list >> text:未分配里程碑");
  await app.waitFor("id:project-task-list >> text:补充文档");

  // Verify persisted project task count directly via SQLite.
  const snap = readSnapshot(ctx);
  expect(snap.projects[0].tasks.some((t) => t.title === "补充文档")).toBe(true);
  expect(snap.projects[0].tasks.length).toBe(4);
});

test("kanban board supports native DnD, Escape cancel, menu move, card metadata, cancel column visibility, and cross-view sync", async () => {
  const ctx = createIsolatedWorkspace("proj-kanban");
  ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("看板库");
    const doc = ws.createDocument(book.id, null, "验收清单");
    const proj = ws.createProject("看板项目", "#547093", "📌", book.id, null);
    const t1 = ws.createTask({
      title: "画稿",
      projectId: proj.id,
      status: "todo",
      priority: "high",
      dueDate: "2026-11-19",
    });
    const sub1 = ws.addSubtask(t1.task.id, "线框");
    ws.addSubtask(t1.task.id, "配色");
    ws.setSubtaskDone(sub1.id, true);
    ws.saveDocument(doc.id, "验收清单", `@task(${t1.task.id})`);
    ws.updateDocumentBodyAndReferences(doc.id, "验收清单", `@task(${t1.task.id})`, null);
    ws.createTask({ title: "走查", projectId: proj.id, status: "todo" });
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:sidebar-project >> text:看板项目");
  await app.press("id:sidebar-project >> text:看板项目");
  await app.press("label:看板");
  await app.waitFor("id:kanban-todo >> text:画稿");
  await app.waitFor("id:kanban-todo >> text:2026-11-19");
  await app.waitFor("id:kanban-todo >> text:高优先级");
  await app.waitFor("id:kanban-todo >> text:1/2");
  await app.waitFor("id:kanban-todo >> label:关联文档 验收清单");
  await app.waitFor("id:kanban-todo >> text:走查");

  // 1. Native drag and hold: dimmed card, preview capsule, hover highlight, then Escape cancel.
  const card0 = app.layout("id:kanban-todo >> id:kanban-card >> nth=0")!;
  const doingLane = app.layout("id:kanban-doing")!;
  const toDoing = {
    x: doingLane.x + doingLane.width * 0.5 - (card0.x + card0.width * 0.5),
    y: doingLane.y + doingLane.height * 0.4 - (card0.y + card0.height * 0.5),
  };
  await app.dragAndHold("id:kanban-todo >> text:画稿", toDoing);
  const dimmed = app.viewStyle("id:kanban-todo >> id:kanban-card >> nth=0")!;
  expect(Math.abs(dimmed.opacity - 0.4)).toBeLessThan(0.05);
  await app.waitFor("id:drag-preview-capsule >> text:画稿");
  await app.waitFor("id:kanban-doing >> id:kanban-hover-active");

  await app.keyboard.press("escape");
  await app.waitFor("id:kanban-doing >> id:kanban-hover-active", { state: "gone", timeout: 1000 });
  await app.drop();
  await app.waitFor("id:kanban-todo >> text:画稿");

  // 2. Native drop moves 画稿 -> 进行中.
  await app.drag("id:kanban-todo >> text:画稿", toDoing);
  await app.waitFor("id:kanban-doing >> text:画稿");
  await app.waitFor("id:kanban-todo >> text:画稿", { state: "gone", timeout: 2000 });

  // 3. Short drag inside same lane is a no-op.
  await app.drag("id:kanban-doing >> text:画稿", { x: 8, y: 6 });
  await app.waitFor("id:kanban-doing >> text:画稿");

  // 4. Accessible menu fallback moves 走查 -> 已完成 (verifying open state & no double-toggle).
  expect(app.accessibility("label:移动 走查")?.selected).toBe(false);
  await app.press("label:移动 走查");
  await app.waitFor("text:移到已完成");
  expect(app.accessibility("label:移动 走查")?.selected).toBe(true);
  await app.press("label:移动 走查");
  await app.waitFor("text:移到已完成", { state: "gone" });
  expect(app.accessibility("label:移动 走查")?.selected).toBe(false);
  await app.press("label:移动 走查");
  await app.waitFor("text:移到已完成");
  await app.press("text:移到已完成");
  await app.waitFor("id:kanban-done >> text:走查");

  // 5. Cross-view sync: Tasks view immediately shows 画稿 in 进行中 and 走查 in 已完成.
  await app.press("id:nav-待办");
  await app.press("label:状态筛选 进行中");
  await app.waitFor("text:画稿");
  await app.press("label:状态筛选 已完成");
  await app.waitFor("text:走查");

  // 6. Verify SQLite persistence directly.
  const snap = readSnapshot(ctx);
  const statuses = Object.fromEntries(snap.projects[0].tasks.map((t) => [t.title, t.status]));
  expect(statuses).toEqual({ 画稿: "doing", 走查: "done" });

  // 7. Clicking linked document chip navigates straight to DocumentCanvas view.
  await app.press("id:sidebar-project >> text:看板项目");
  await app.press("label:看板");
  await app.waitFor("id:kanban-doing >> label:关联文档 验收清单");
  await app.press("id:kanban-doing >> label:关联文档 验收清单");
  await app.waitFor("text:验收清单");

  // 8. Cancel column appears only while holding cancelled tasks.
  const ctxCancel = createIsolatedWorkspace("proj-kanban-cancel");
  ctxCancel.seed((ws) => {
    const proj = ws.createProject("取消列项目", "#547093", "📌", null, null);
    ws.createTask({ title: "任务甲", projectId: proj.id, status: "todo" });
    ws.createTask({ title: "任务乙", projectId: proj.id, status: "cancelled" });
  }, "2026-11-20 09:00");

  const appCancel = await ctxCancel.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await appCancel.waitFor("id:sidebar-project >> text:取消列项目");
  await appCancel.press("id:sidebar-project >> text:取消列项目");
  await appCancel.press("label:看板");
  await appCancel.waitFor("id:kanban-cancel >> text:任务乙");
  await appCancel.press("label:移动 任务乙");
  await appCancel.press("text:移到待办");
  await appCancel.waitFor("id:kanban-todo >> text:任务乙");
  await appCancel.waitFor("id:kanban-cancel", { state: "gone", timeout: 2000 });
});

test("kanban virtualized column recycles cleanly under drag and persists scrolled card", async () => {
  const ctx = createIsolatedWorkspace("proj-kanban-virt");
  ctx.seed((ws) => {
    const proj = ws.createProject("大量看板", "#547093", "📌", null, null);
    for (let i = 0; i < 50; i += 1) {
      ws.createTask({
        title: `看板任务-${String(i).padStart(3, "0")}`,
        projectId: proj.id,
        status: "todo",
      });
    }
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:sidebar-project >> text:大量看板");
  await app.press("id:sidebar-project >> text:大量看板");
  await app.press("label:看板");
  await app.waitFor("id:kanban-todo >> text:看板任务-000");
  expect(app.shows("id:kanban-todo >> text:看板任务-049")).toBe(false);

  await app.wheel("id:kanban-list-todo", { y: 5000 });
  await app.waitFor("id:kanban-todo >> text:看板任务-049");

  const card49 = app.layout("id:kanban-todo >> text:看板任务-049")!;
  const doing = app.layout("id:kanban-doing")!;
  await app.drag("id:kanban-todo >> text:看板任务-049", {
    x: doing.x + doing.width * 0.5 - (card49.x + card49.width * 0.5),
    y: doing.y + doing.height * 0.4 - (card49.y + card49.height * 0.5),
  });
  await app.waitFor("id:kanban-doing >> text:看板任务-049");

  const snap = readSnapshot(ctx);
  const t0 = snap.projects[0].tasks.find((t) => t.title === "看板任务-000")!;
  const t49 = snap.projects[0].tasks.find((t) => t.title === "看板任务-049")!;
  expect(t0.status).toBe("todo");
  expect(t49.status).toBe("doing");
});

test("project linked documents reuses KB catalog and DocumentPage, scopes creation under group, warns on trash, restores, and unbinds cleanly on permanent delete", async () => {
  const ctx = createIsolatedWorkspace("proj-docs");
  ctx.seed(seedLinkedDocs, "2026-11-20 09:00");

  const initialSnap = readSnapshot(ctx);
  const alphaGroup = initialSnap.books[0].outline.find((n) => n.title === "项目Alpha")!;

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:sidebar-project >> text:Alpha");
  await app.press("id:sidebar-project >> text:Alpha");
  await app.press("label:关联文档");

  // Scoped catalog shows only Alpha's subtree (never 外部文档).
  await app.waitFor("id:catalog-inline >> text:架构设计");
  expect(app.shows("id:catalog-inline >> text:外部文档")).toBe(false);
  await app.waitFor("text:新建文档将落在关联目录「项目Alpha」下");

  // Create document under bound group -> opens DocumentPage in edit mode and persists under group.
  await app.press("id:project-doc-create");
  await app.waitFor("text:完成");

  // Switch back to catalog home and verify existing document opens cleanly.
  await app.press("id:catalog-inline >> label:首页");
  await app.waitFor("id:home-catalog-list >> text:架构设计");
  await app.press("id:home-catalog-list >> text:架构设计");
  await app.waitFor("text:编辑");

  const afterCreate = readSnapshot(ctx);
  const createdDocNode = afterCreate.books[0].outline.find((n) => n.title === "未命名文档")!;
  expect(createdDocNode.parentId).toBe(alphaGroup.id);

  // Trash bound Catalog Node group -> warning notice appears with restore & rebind actions.
  ctx.seed((ws) => {
    const proj = ws.projects()[0];
    if (proj && proj.linkedGroupNodeId !== null) {
      ws.trashCatalogNode(proj.linkedGroupNodeId);
    }
  }, "2026-11-20 09:00");

  const app2 = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app2.waitFor("id:sidebar-project >> text:Alpha");
  await app2.press("id:sidebar-project >> text:Alpha");
  await app2.press("label:关联文档");
  await app2.waitFor("text:关联目录「项目Alpha」在回收站中");
  await app2.waitFor("id:project-restore-node");
  await app2.waitFor("id:project-rebind");

  // Restore directly from warning card -> linked catalog returns!
  await app2.press("id:project-restore-node");
  await app2.waitFor("id:catalog-inline >> text:架构设计");

  // Trash bound Knowledge Base -> warning notice shows 恢复知识库 and restores cleanly.
  ctx.seed((ws) => {
    const proj = ws.projects()[0];
    if (proj && proj.linkedBookId !== null) {
      ws.trashKnowledgeBase(proj.linkedBookId);
    }
  }, "2026-11-20 09:00");
  const app3 = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app3.waitFor("id:sidebar-project >> text:Alpha");
  await app3.press("id:sidebar-project >> text:Alpha");
  await app3.press("label:关联文档");
  await app3.waitFor("text:关联知识库「技术文档库」在回收站中");
  await app3.press("id:project-restore-node");
  await app3.waitFor("id:catalog-inline >> text:架构设计");

  // Permanently delete bound group -> project cleanly unbinds and shows unbound state.
  ctx.seed((ws) => {
    const proj = ws.projects()[0];
    if (proj && proj.linkedGroupNodeId !== null) {
      ws.trashCatalogNode(proj.linkedGroupNodeId);
      ws.deleteCatalogNodePermanent(proj.linkedGroupNodeId);
    }
  }, "2026-11-20 09:00");

  const app4 = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app4.waitFor("id:sidebar-project >> text:Alpha");
  await app4.press("id:sidebar-project >> text:Alpha");
  await app4.press("label:关联文档");
  await app4.waitFor("text:还没有关联知识库");
  await app4.waitFor("id:project-bind");
  await app4.waitFor("id:project-bind-new-book");

  const finalSnap = readSnapshot(ctx);
  expect(finalSnap.projects[0].linkedBookId).toBeNull();
  expect(finalSnap.projects[0].linkedGroupNodeId).toBeNull();

  // One-click bind new same-named Knowledge Base works cleanly.
  await app4.press("id:project-bind-new-book");
  await app4.waitFor("id:catalog-inline");
  const boundAgain = readSnapshot(ctx);
  expect(boundAgain.projects[0].linkedBookId).not.toBeNull();
});

test("project editor binds existing KB or catalog group, and linked documents collapses to overlay drawer on narrow viewports", async () => {
  const ctx = createIsolatedWorkspace("proj-bind-narrow");
  ctx.seed(seedLinkedDocs, "2026-11-20 09:00");

  const snap = readSnapshot(ctx);
  const book = snap.books[0];
  const otherGroup = book.outline.find((n) => n.title === "其他分组")!;

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });

  // Create a new project bound specifically to 其他分组 via SegmentedControl & Select pickers.
  await app.waitFor("id:project-new");
  await app.press("id:project-new");
  await app.type("label:项目名称", "Beta");
  await app.waitFor("role:tablist[关联文档来源]");
  await app.press("role:tab[关联目录分组]");
  expect(app.accessibility("id:project-save")?.disabled).toBe(true);
  await app.press("label:选择知识库");
  await app.waitFor(`role:option[${book.name}]`);
  await app.press(`role:option[${book.name}]`);
  expect(app.accessibility("id:project-save")?.disabled).toBe(true);
  await app.press("label:选择目录分组");
  await app.waitFor(`role:option[${otherGroup.title}]`);
  await app.press(`role:option[${otherGroup.title}]`);
  expect(app.accessibility("id:project-save")?.disabled).not.toBe(true);
  await app.press("id:project-save");

  await app.waitFor("id:project-view >> text:Beta");
  await app.press("label:关联文档");
  await app.waitFor("id:catalog-inline >> text:外部文档");
  expect(app.shows("id:catalog-inline >> text:架构设计")).toBe(false);

  // Verify persisted binding directly in SQLite.
  const boundSnap = readSnapshot(ctx);
  const beta = boundSnap.projects.find((p) => p.name === "Beta")!;
  expect(beta.linkedBookId).toBe(book.id);
  expect(beta.linkedGroupNodeId).toBe(otherGroup.id);

  // Verify narrow viewport shows catalog overlay drawer and closes on Escape.
  const narrowApp = await ctx.openApp("../App.tsx", {
    width: 820,
    height: 760,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await narrowApp.waitFor("label:Beta");
  await narrowApp.press("label:Beta");
  await narrowApp.press("label:关联文档");
  await narrowApp.waitFor("label:展开目录");
  await narrowApp.press("label:展开目录");
  await narrowApp.waitFor("id:catalog-overlay >> text:外部文档");
  await narrowApp.keyboard.press("escape");
  await narrowApp.waitFor("id:catalog-overlay", { state: "gone", timeout: 1500 });
});

test("project header falls back to unified SVG project icon when emoji is empty and preserves user-selected emoji as data", async () => {
  const ctx = createIsolatedWorkspace("proj-fallback-icon");
  ctx.seed((ws) => {
    ws.createProject("无图标项目", "#547093", "", null, null);
    ws.createProject("火箭项目", "#80ad8d", "🚀", null, null);
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });

  // Empty emoji falls back to unified SVG icon in sidebar and header (never hardcoded 📌).
  await app.waitFor("id:sidebar-project >> text:无图标项目");
  expect(app.shows("id:sidebar-project-fallback-icon")).toBe(true);
  expect(app.shows("id:sidebar-project >> text:🚀")).toBe(true);
  await app.press("id:sidebar-project >> text:无图标项目");
  await app.waitFor("id:project-view >> text:无图标项目");
  expect(app.shows("id:project-fallback-icon")).toBe(true);
  expect(app.shows("id:project-view >> text:📌")).toBe(false);

  // User-selected emoji renders as domain data and SVG fallback hides.
  await app.press("id:sidebar-project >> text:火箭项目");
  await app.waitFor("id:project-view >> text:火箭项目");
  expect(app.shows("id:project-fallback-icon")).toBe(false);
  expect(app.shows("id:project-view >> text:🚀")).toBe(true);
});
