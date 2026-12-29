import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace";

const FIXED_TIME = floatingLocalTimeMs("2026-11-20 09:00");

interface Snapshot {
  projects: {
    id: number;
    name: string;
    description: string;
    color: string;
    emoji: string;
    favorited: boolean;
    linkedBookId: number | null;
    linkedGroupNodeId: number | null;
    docCount: number;
    milestones: { id: number; title: string; targetDate: string | null }[];
    tasks: {
      id: number;
      title: string;
      status: string;
      projectId: number | null;
      milestoneId: number | null;
    }[];
  }[];
  trashedProjects: {
    id: number;
    name: string;
    tasks: { id: number; title: string; projectId: number | null }[];
  }[];
  books: {
    id: number;
    name: string;
    outline: {
      id: number;
      title: string;
      parentId: number | null;
      documentId: number | null;
    }[];
  }[];
  allTasks: {
    id: number;
    title: string;
    status: string;
    projectId: number | null;
    milestoneId: number | null;
  }[];
}

async function readSnapshot(ctx: ReturnType<typeof createIsolatedWorkspace>): Promise<Snapshot> {
  const probe = await ctx.openApp("./projects-seed.probe.tsx");
  await probe.press("id:dump-snapshot");
  await probe.waitUntil(() => (probe.texts("id:seed-status")[0] ?? "").startsWith("SNAP:"));
  return JSON.parse((probe.texts("id:seed-status")[0] ?? "").slice(5)) as Snapshot;
}

test("project editor creates, validates, edits, stars, trashes (keeping tasks), restores, and permanently deletes (detaching tasks, keeping KB)", async () => {
  const ctx = createIsolatedWorkspace("proj-lifecycle");
  const app = await ctx.openApp("..", {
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

  // Star project and edit its metadata.
  await app.press("label:收藏项目");
  await app.press("label:项目菜单");
  await app.press("text:编辑与关联");
  await app.waitFor("text:编辑项目");
  await app.clear("label:项目名称");
  await app.type("label:项目名称", "Q4 发布冲刺");
  await app.press("id:project-save");
  await app.waitFor("id:project-view >> text:Q4 发布冲刺");

  // Verify persistence across reopen.
  const snap1 = await readSnapshot(ctx);
  expect(snap1.projects.length).toBe(1);
  expect(snap1.projects[0].name).toBe("Q4 发布冲刺");
  expect(snap1.projects[0].description).toBe("汇总核心目标与里程碑");
  expect(snap1.projects[0].emoji).toBe("🚀");
  expect(snap1.projects[0].favorited).toBe(true);
  expect(snap1.books.length).toBe(1);
  expect(snap1.books[0].name).toBe("Q4 产品发布");

  // Add a Task into the project so we can verify ADR-0001 retention/detachment.
  const projId = snap1.projects[0].id;
  const seed = await ctx.openApp("./projects-seed.probe.tsx");
  void seed;

  // Reopen app via seed lifecycle helper for task retention/trash/restore/purge flow.
  const ctx2 = createIsolatedWorkspace("proj-adr0001");
  const s2 = await ctx2.openApp("./projects-seed.probe.tsx");
  await s2.press("id:seed-lifecycle");
  await s2.waitFor("text:lifecycle-done");
  const before = await readSnapshot(ctx2);
  const p2 = before.projects[0];
  expect(p2.tasks.length).toBe(1);

  const app2 = await ctx2.openApp("..", {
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

  const trashedSnap = await readSnapshot(ctx2);
  expect(trashedSnap.projects.length).toBe(0);
  expect(trashedSnap.trashedProjects.length).toBe(1);
  expect(trashedSnap.trashedProjects[0].tasks.length).toBe(1);
  expect(trashedSnap.trashedProjects[0].tasks[0].projectId).toBe(p2.id);

  // Restore project from Trash, confirm back in sidebar.
  await app2.press("id:nav-回收站");
  await app2.waitFor(`id:project-restore-${p2.id}`);
  await app2.press(`id:project-restore-${p2.id}`);
  await app2.waitFor("id:sidebar-project >> text:季度发布");

  // Trash again, then permanently delete -> Tasks detached, KB preserved.
  await app2.press("id:sidebar-project >> text:季度发布");
  await app2.waitFor("id:project-view >> text:季度发布");
  await app2.press("label:项目菜单");
  await app2.press("text:移入回收站");
  await app2.press("id:nav-回收站");
  await app2.waitFor(`id:project-delete-${p2.id}`);
  await app2.press(`id:project-delete-${p2.id}`);
  await app2.waitFor("text:彻底删除项目？");
  await app2.press("text:确认删除");
  await app2.waitFor(`id:project-delete-${p2.id}`, { state: "gone", timeout: 2000 });

  const purgedSnap = await readSnapshot(ctx2);
  expect(purgedSnap.projects.length).toBe(0);
  expect(purgedSnap.trashedProjects.length).toBe(0);
  expect(purgedSnap.allTasks.length).toBe(1);
  expect(purgedSnap.allTasks[0].title).toBe("准备发布说明");
  expect(purgedSnap.allTasks[0].projectId).toBeNull();
  expect(purgedSnap.allTasks[0].milestoneId).toBeNull();
  expect(purgedSnap.books.length).toBe(1);
  expect(purgedSnap.books[0].name).toBe("产品库");

  void projId;
});

test("project overview displays live metrics and supports milestone CRUD with target date validation", async () => {
  const ctx = createIsolatedWorkspace("proj-overview");
  const seed = await ctx.openApp("./projects-seed.probe.tsx");
  await seed.press("id:seed-milestones");
  await seed.waitFor("text:milestones-done");

  const app = await ctx.openApp("..", {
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

  // Inline edit milestone with invalid date shows correction error.
  await app.press("label:编辑里程碑 阶段一");
  await app.clear("label:目标日期");
  await app.type("label:目标日期", "2026-02-30");
  await app.press("id:milestone-save");
  await app.waitFor("text:日期无效，请输入实际存在的日期（YYYY-MM-DD）。");

  // Fix date and rename milestone.
  await app.clear("label:目标日期");
  await app.type("label:目标日期", "2026-12-15");
  await app.clear("label:里程碑名称");
  await app.type("label:里程碑名称", "核心交付");
  await app.press("id:milestone-save");
  await app.waitFor("id:project-milestones-list >> text:核心交付");
  await app.waitFor("id:project-milestones-list >> text:2026-12-15");

  // Add new milestone with validation.
  await app.type("label:里程碑名称，回车添加", "灰度发布");
  await app.type("label:新里程碑目标日期", "2026-12-28");
  await app.press("id:milestone-add");
  await app.waitFor("id:project-milestones-list >> text:灰度发布");
  await app.waitFor("id:project-milestones-list >> text:2026-12-28");

  // Delete milestone: assigned tasks remain intact in the project.
  await app.press("id:project-milestones-list >> label:删除里程碑 >> nth=0");
  await app.waitFor("id:project-milestones-list >> text:核心交付", { state: "gone", timeout: 2000 });

  const snap = await readSnapshot(ctx);
  expect(snap.projects[0].milestones.map((m) => [m.title, m.targetDate])).toEqual([
    ["灰度发布", "2026-12-28"],
  ]);
  expect(snap.projects[0].tasks.length).toBe(3);
  const designTask = snap.projects[0].tasks.find((t) => t.title === "设计方案")!;
  expect(designTask.status).toBe("done");
  expect(designTask.milestoneId).toBeNull();
});

test("project task list supports quick-add, status filtering, and status/milestone grouping", async () => {
  const ctx = createIsolatedWorkspace("proj-tasks");
  const seed = await ctx.openApp("./projects-seed.probe.tsx");
  await seed.press("id:seed-milestones");
  await seed.waitFor("text:milestones-done");

  const app = await ctx.openApp("..", {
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

  // Verify persisted project task count after reopening workspace.
  const snap = await readSnapshot(ctx);
  expect(snap.projects[0].tasks.some((t) => t.title === "补充文档")).toBe(true);
  expect(snap.projects[0].tasks.length).toBe(4);
});

test("kanban board supports native DnD, Escape cancel, menu move, card metadata, cancel column visibility, and cross-view sync", async () => {
  const ctx = createIsolatedWorkspace("proj-kanban");
  const seed = await ctx.openApp("./projects-seed.probe.tsx");
  await seed.press("id:seed-kanban");
  await seed.waitFor("text:kanban-done");

  const app = await ctx.openApp("..", {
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

  // 4. Accessible menu fallback moves 走查 -> 已完成.
  await app.press("label:移动 走查");
  await app.press("text:移到已完成");
  await app.waitFor("id:kanban-done >> text:走查");

  // 5. Cross-view sync: Tasks view immediately shows 画稿 in 进行中 and 走查 in 已完成.
  await app.press("id:nav-待办");
  await app.press("label:状态筛选 进行中");
  await app.waitFor("text:画稿");
  await app.press("label:状态筛选 已完成");
  await app.waitFor("text:走查");

  // 6. Verify SQLite persistence on reopen.
  const snap = await readSnapshot(ctx);
  const statuses = Object.fromEntries(
    snap.projects[0].tasks.map((t) => [t.title, t.status]),
  );
  expect(statuses).toEqual({ 画稿: "doing", 走查: "done" });

  // 7. Clicking linked document chip navigates straight to DocumentCanvas view.
  await app.press("id:sidebar-project >> text:看板项目");
  await app.press("label:看板");
  await app.waitFor("id:kanban-doing >> label:关联文档 验收清单");
  await app.press("id:kanban-doing >> label:关联文档 验收清单");
  await app.waitFor("text:验收清单");

  // 8. Cancel column appears only while holding cancelled tasks.
  const ctxCancel = createIsolatedWorkspace("proj-kanban-cancel");
  const sCancel = await ctxCancel.openApp("./projects-seed.probe.tsx");
  await sCancel.press("id:seed-kanban-cancel");
  await sCancel.waitFor("text:kanban-cancel-done");

  const appCancel = await ctxCancel.openApp("..", {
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
  const seed = await ctx.openApp("./projects-seed.probe.tsx");
  await seed.press("id:seed-kanban-virtual");
  await seed.waitFor("text:kanban-virtual-done");

  const app = await ctx.openApp("..", {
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

  const snap = await readSnapshot(ctx);
  const t0 = snap.projects[0].tasks.find((t) => t.title === "看板任务-000")!;
  const t49 = snap.projects[0].tasks.find((t) => t.title === "看板任务-049")!;
  expect(t0.status).toBe("todo");
  expect(t49.status).toBe("doing");
});

test("project linked documents reuses KB catalog and DocumentPage, scopes creation under group, warns on trash, restores, and unbinds cleanly on permanent delete", async () => {
  const ctx = createIsolatedWorkspace("proj-docs");
  const seed = await ctx.openApp("./projects-seed.probe.tsx");
  await seed.press("id:seed-linked-docs");
  await seed.waitFor("text:linked-docs-done");

  const initialSnap = await readSnapshot(ctx);
  const alphaGroup = initialSnap.books[0].outline.find((n) => n.title === "项目Alpha")!;

  const app = await ctx.openApp("..", {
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

  const afterCreate = await readSnapshot(ctx);
  const createdDocNode = afterCreate.books[0].outline.find(
    (n) => n.title === "未命名文档",
  )!;
  expect(createdDocNode.parentId).toBe(alphaGroup.id);

  // Trash bound Catalog Node group -> warning notice appears with restore & rebind actions.
  const trashProbe = await ctx.openApp("./projects-seed.probe.tsx");
  await trashProbe.press("id:trash-linked-group");
  await trashProbe.waitFor("text:trash-group-done");

  const app2 = await ctx.openApp("..", {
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
  await trashProbe.press("id:trash-linked-book");
  await trashProbe.waitFor("text:trash-book-done");
  const app3 = await ctx.openApp("..", {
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
  await trashProbe.press("id:trash-linked-group");
  await trashProbe.waitFor("text:trash-group-done");
  await trashProbe.press("id:purge-linked-group");
  await trashProbe.waitFor("text:purge-group-done");

  const app4 = await ctx.openApp("..", {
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

  const finalSnap = await readSnapshot(ctx);
  expect(finalSnap.projects[0].linkedBookId).toBeNull();
  expect(finalSnap.projects[0].linkedGroupNodeId).toBeNull();

  // One-click bind new same-named Knowledge Base works cleanly.
  await app4.press("id:project-bind-new-book");
  await app4.waitFor("id:catalog-inline");
  const boundAgain = await readSnapshot(ctx);
  expect(boundAgain.projects[0].linkedBookId).not.toBeNull();
});

test("project editor binds existing KB or catalog group, and linked documents collapses to overlay drawer on narrow viewports", async () => {
  const ctx = createIsolatedWorkspace("proj-bind-narrow");
  const seed = await ctx.openApp("./projects-seed.probe.tsx");
  await seed.press("id:seed-linked-docs");
  await seed.waitFor("text:linked-docs-done");

  const snap = await readSnapshot(ctx);
  const book = snap.books[0];
  const otherGroup = book.outline.find((n) => n.title === "其他分组")!;

  const app = await ctx.openApp("..", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });

  // Create a new project bound specifically to 其他分组 via pickers.
  await app.waitFor("id:project-new");
  await app.press("id:project-new");
  await app.type("label:项目名称", "Beta");
  await app.press("label:关联目录分组");
  expect(app.accessibility("id:project-save")?.disabled).toBe(true);
  await app.press("id:project-book-picker");
  await app.press(`id:project-bind-book-${book.id}`);
  expect(app.accessibility("id:project-save")?.disabled).toBe(true);
  await app.press("id:project-node-picker");
  await app.press(`id:project-bind-node-${otherGroup.id}`);
  expect(app.accessibility("id:project-save")?.disabled).not.toBe(true);
  await app.press("id:project-save");

  await app.waitFor("id:project-view >> text:Beta");
  await app.press("label:关联文档");
  await app.waitFor("id:catalog-inline >> text:外部文档");
  expect(app.shows("id:catalog-inline >> text:架构设计")).toBe(false);

  // Verify narrow viewport shows catalog overlay drawer and closes on Escape.
  const narrowApp = await ctx.openApp("..", {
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
