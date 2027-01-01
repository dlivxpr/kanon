import { expect, test } from "nsh/test";

import { createIsolatedWorkspace } from "./support/workspace";

test("favorites view virtualizes list, filters by type and tag, and unfavorites live", async () => {
  const ctx = createIsolatedWorkspace("collections-favorites");
  ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("产品手册");
    ws.setKnowledgeBaseFavorite(book.id, true);
    const taggedNote = ws.publishQuickNote("架构设计文档\n正文内容", ["架构"]);
    const taggedDocId = ws.convertQuickNoteToDocument(taggedNote.id, book.id);
    ws.setDocumentFavorite(taggedDocId, true);
    const project = ws.createProject("季度冲刺", "#3b82f6", "🚀", book.id, null);
    ws.setProjectFavorite(project.id, true);
    for (let i = 1; i <= 45; i += 1) {
      const extra = ws.createDocument(book.id, null, `收藏文档 ${String(i).padStart(2, "0")}`);
      ws.setDocumentFavorite(extra.id, true);
    }
  });

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    reducedMotion: true,
  });

  await app.waitFor("id:nav-收藏");
  await app.press("id:nav-收藏");
  await app.waitFor("id:favorites-heading");
  await app.waitFor("id:favorites-list");

  await app.press("label:筛选收藏：知识库");
  await app.waitFor("label:收藏 产品手册");
  expect(app.shows("label:收藏 季度冲刺")).toBe(false);

  await app.press("label:筛选收藏：项目");
  await app.waitFor("label:收藏 季度冲刺");
  expect(app.shows("label:收藏 产品手册")).toBe(false);

  await app.press("label:取消收藏 季度冲刺");
  await app.waitFor("text:此类型暂无收藏");

  await app.press("label:筛选收藏：全部");
  await app.press("label:筛选标签 架构");
  await app.waitFor("label:收藏 架构设计文档（产品手册）");
  expect(app.shows("label:收藏 产品手册")).toBe(false);
  expect(app.shows("label:收藏 收藏文档 01（产品手册）")).toBe(false);

  await app.press("label:筛选标签 架构");
  await app.waitFor("label:收藏 产品手册");

  let sawTail = app.shows("label:收藏 收藏文档 45（产品手册）");
  for (let step = 0; step < 30 && !sawTail; step += 1) {
    await app.wheel("id:favorites-list", { y: 240 });
    sawTail = app.shows("label:收藏 收藏文档 45（产品手册）");
  }
  expect(sawTail).toBe(true);

  const reopened = await ctx.reopen("../App.tsx", {
    width: 1280,
    height: 800,
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-收藏");
  await reopened.press("id:nav-收藏");
  await reopened.waitFor("id:favorites-heading");
  await reopened.press("label:筛选收藏：项目");
  await reopened.waitFor("text:此类型暂无收藏");
});

test("tags view virtualizes related items, supports Escape-dismissible rename, and merges across modules", async () => {
  const ctx = createIsolatedWorkspace("collections-tags");
  ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("研发规范");
    const docNote = ws.publishQuickNote("代码评审指南\n评审要点", ["规范"]);
    ws.convertQuickNoteToDocument(docNote.id, book.id);
    const task = ws.createTask({ title: "梳理标签体系" });
    const tagA = ws.ensureTag("规范");
    ws.attachTag(task.task.id, tagA.id);
    ws.publishQuickNote("记得同步标签文档", ["规范", "协作"]);
    for (let i = 1; i <= 40; i += 1) {
      const extra = ws.createTask({ title: `标签任务 ${String(i).padStart(2, "0")}` });
      ws.attachTag(extra.task.id, tagA.id);
    }
  });

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
  });

  await app.waitFor("id:nav-标签");
  await app.press("id:nav-标签");
  await app.waitFor("id:tags-heading");
  await app.waitFor("label:查看标签 规范");
  await app.waitFor("label:查看标签 协作");

  await app.press("label:查看标签 规范");
  await app.waitFor("text:#规范");
  await app.waitFor("label:重命名标签");
  await app.waitFor("id:tag-related-list");
  await app.waitFor("label:打开 梳理标签体系");

  let sawTail = app.shows("label:打开 记得同步标签文档");
  for (let step = 0; step < 30 && !sawTail; step += 1) {
    await app.wheel("id:tag-related-list", { y: 240 });
    sawTail = app.shows("label:打开 记得同步标签文档");
  }
  expect(sawTail).toBe(true);

  await app.press("label:重命名标签");
  await app.waitFor("label:新名称");
  await app.type("label:新名称", "草稿名称");
  await app.keyboard.press("escape");
  await app.waitFor("label:新名称", { state: "gone" });
  await app.waitFor("label:查看标签 规范");

  await app.press("label:重命名标签");
  await app.waitFor("label:新名称");
  await app.clear("label:新名称");
  await app.type("label:新名称", "协作");
  await app.press("label:保存标签");
  await app.waitFor("label:新名称", { state: "gone" });
  await app.waitFor("id:tags-heading");
  expect(app.texts("id:tags-heading")[0]).toBe("#协作");
  expect(app.shows("label:查看标签 规范")).toBe(false);

  const tags = ctx.inspect((ws) => ws.tagUsages());
  expect(tags.map((u) => u.tag.name)).toEqual(["协作"]);
  expect(tags[0].tasks).toBe(41);
  expect(tags[0].documents).toBe(1);
  expect(tags[0].notes).toBe(2);
});

test("trash view enforces book-trashed restore guard, restores items, and permanently deletes with domain cleanup", async () => {
  const ctx = createIsolatedWorkspace("collections-trash");
  ctx.seed((ws) => {
    const liveBook = ws.createKnowledgeBase("活跃知识库");
    const trashedGroup = ws.createCatalogNode(liveBook.id, null, "废弃分组");
    ws.trashCatalogNode(trashedGroup.id);

    const trashedBook = ws.createKnowledgeBase("归档手册");
    ws.createCatalogNode(trashedBook.id, null, "手册子节点");
    ws.trashKnowledgeBase(trashedBook.id);

    const project = ws.createProject("已删除项目", "#3b82f6", "📦", liveBook.id, null);
    ws.createTask({ title: "项目关联任务", projectId: project.id });
    ws.trashProject(project.id);

    const trashedTask = ws.createTask({ title: "待清理任务" });
    ws.moveTaskToTrash(trashedTask.task.id);

    const note = ws.publishQuickNote("临时废弃小记", []);
    ws.trashQuickNote(note.id);
  });

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
  });

  await app.waitFor("id:nav-回收站");
  await app.press("id:nav-回收站");
  await app.waitFor("id:trash-list");
  await app.waitFor("text:归档手册");
  await app.waitFor("text:已删除项目");
  await app.waitFor("text:待清理任务");
  await app.waitFor("text:临时废弃小记");
  await app.waitFor("text:废弃分组");
  await app.waitFor("text:请先恢复知识库");

  await app.press("id:kb-restore-2");
  await app.waitFor("id:trash-list >> text:归档手册", { state: "gone" });

  // Cancel native AlertDialog keeps item in Trash.
  const seenDialogs: string[] = [];
  app.onDialog((d) => {
    if (d.title) seenDialogs.push(d.title);
    return null;
  });
  await app.press("id:project-delete-1");
  await app.waitUntil(() => seenDialogs.length === 1, { timeout: 2000 });
  expect(seenDialogs[0]).toBe("彻底删除项目？");
  await app.waitFor("id:trash-list >> text:已删除项目");

  // Confirm native AlertDialog permanently deletes project, task, and note.
  app.onDialog((d) => {
    if (d.title) seenDialogs.push(d.title);
    return "确认删除";
  });
  await app.press("id:project-delete-1");
  await app.waitFor("id:trash-list >> text:已删除项目", { state: "gone" });

  await app.press("id:task-delete-2");
  await app.waitFor("id:trash-list >> text:待清理任务", { state: "gone" });

  await app.press("id:note-delete-1");
  await app.waitFor("id:trash-list >> text:临时废弃小记", { state: "gone" });
  expect(seenDialogs).toEqual([
    "彻底删除项目？",
    "彻底删除项目？",
    "彻底删除任务？",
    "彻底删除小记？",
  ]);

  const data = ctx.inspect((ws) => {
    const groups = ws.taskGroups(null);
    return {
      liveBooks: ws.knowledgeBases().map((b) => b.name),
      trashedProjects: ws.trashedProjects().map((p) => p.name),
      trashedTasks: ws.trashedTasks().map((t) => t.task.title),
      trashedNotes: ws.trashedQuickNotes().map((n) => n.content),
      liveTasks: [...groups.inbox, ...groups.unscheduled].map((t) => ({
        title: t.task.title,
        projectId: t.task.projectId,
      })),
    };
  });
  expect(data.liveBooks).toContain("归档手册");
  expect(data.trashedProjects).toEqual([]);
  expect(data.trashedTasks).toEqual([]);
  expect(data.trashedNotes).toEqual([]);
  expect(data.liveTasks).toEqual([{ title: "项目关联任务", projectId: null }]);

  // Reopen workspace and confirm Trash purges persisted in SQLite.
  const reopened = await ctx.reopen("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-回收站");
  await reopened.press("id:nav-回收站");
  await reopened.waitFor("id:trash-list");
  expect(reopened.shows("id:trash-list >> text:已删除项目")).toBe(false);
  expect(reopened.shows("id:trash-list >> text:待清理任务")).toBe(false);
  expect(reopened.shows("id:trash-list >> text:临时废弃小记")).toBe(false);
});
