import { expect, test } from "nsh/test";

import { createIsolatedWorkspace } from "./support/workspace";

test("favorites view virtualizes list, filters by type and tag, and unfavorites live", async () => {
  const ctx = createIsolatedWorkspace("collections-favorites");
  const app = await ctx.openApp("./collections.harness.tsx", {
    width: 1280,
    height: 800,
    reducedMotion: true,
  });
  await app.waitFor("id:seed-favorites");
  await app.press("id:seed-favorites");
  await app.waitFor("text:favorites-seeded");

  await app.press("id:nav-收藏");
  await app.waitFor("id:favorites-heading");
  await app.waitFor("id:favorites-list");

  // Type filtering across Knowledge Base, Document, Project.
  await app.press("label:筛选收藏：知识库");
  await app.waitFor("label:收藏 产品手册");
  expect(app.shows("label:收藏 季度冲刺")).toBe(false);

  await app.press("label:筛选收藏：项目");
  await app.waitFor("label:收藏 季度冲刺");
  expect(app.shows("label:收藏 产品手册")).toBe(false);

  // Live unfavorite removes item immediately.
  await app.press("label:取消收藏 季度冲刺");
  await app.waitFor("text:此类型暂无收藏");

  // Tag filtering narrows Documents by attached Tag.
  await app.press("label:筛选收藏：全部");
  await app.press("label:筛选标签 架构");
  await app.waitFor("label:收藏 架构设计文档（产品手册）");
  expect(app.shows("label:收藏 产品手册")).toBe(false);
  expect(app.shows("label:收藏 收藏文档 01（产品手册）")).toBe(false);

  // Clearing Tag filter shows full virtualized list again.
  await app.press("label:筛选标签 架构");
  await app.waitFor("label:收藏 产品手册");

  // Scroll virtualized favorites list to confirm tail items render via recycling.
  let sawTail = app.shows("label:收藏 收藏文档 45（产品手册）");
  for (let step = 0; step < 30 && !sawTail; step += 1) {
    await app.wheel("id:favorites-list", { y: 240 });
    sawTail = app.shows("label:收藏 收藏文档 45（产品手册）");
  }
  expect(sawTail).toBe(true);

  // Reopen workspace and confirm unfavorite persisted.
  const reopened = await ctx.reopen("./collections.harness.tsx", {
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
  const app = await ctx.openApp("./collections.harness.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
  });
  await app.waitFor("id:seed-tags");
  await app.press("id:seed-tags");
  await app.waitFor("text:tags-seeded");

  await app.press("id:nav-标签");
  await app.waitFor("id:tags-heading");
  await app.waitFor("label:查看标签 规范");
  await app.waitFor("label:查看标签 协作");

  // Select tag "规范" and verify cross-module items appear in virtualized <List>.
  await app.press("label:查看标签 规范");
  await app.waitFor("text:#规范");
  await app.waitFor("label:重命名标签");
  await app.waitFor("id:tag-related-list");
  await app.waitFor("label:打开 梳理标签体系");

  // Scroll virtualized related list to confirm tail items render cleanly.
  let sawTail = app.shows("label:打开 记得同步标签文档");
  for (let step = 0; step < 30 && !sawTail; step += 1) {
    await app.wheel("id:tag-related-list", { y: 240 });
    sawTail = app.shows("label:打开 记得同步标签文档");
  }
  expect(sawTail).toBe(true);

  // Escape dismisses rename dialog while input is focused without mutating tag.
  await app.press("label:重命名标签");
  await app.waitFor("label:新名称");
  await app.type("label:新名称", "草稿名称");
  await app.keyboard.press("escape");
  await app.waitFor("label:新名称", { state: "gone" });
  await app.waitFor("label:查看标签 规范");

  // Renaming "规范" to existing "协作" merges associations across Tasks, Documents, and Quick Notes.
  await app.press("label:重命名标签");
  await app.waitFor("label:新名称");
  await app.clear("label:新名称");
  await app.type("label:新名称", "协作");
  await app.press("label:保存标签");
  await app.waitFor("label:新名称", { state: "gone" });
  await app.waitFor("id:tags-heading");
  expect(app.texts("id:tags-heading")[0]).toBe("#协作");
  expect(app.shows("label:查看标签 规范")).toBe(false);

  // Verify persistence across workspace reopen.
  const reopened = await ctx.reopen("./collections.harness.tsx", {
    width: 1280,
    height: 800,
    reducedMotion: true,
  });
  await reopened.waitFor("id:seed-verify");
  await reopened.press("id:seed-verify");
  await reopened.waitUntil(() => {
    const raw = reopened.texts("id:seed-status")[0] ?? "";
    return raw.startsWith("{");
  });
  const data = JSON.parse(reopened.texts("id:seed-status")[0]!) as {
    tags: { tag: { name: string }; tasks: number; documents: number; notes: number }[];
  };
  expect(data.tags.map((u) => u.tag.name)).toEqual(["协作"]);
  expect(data.tags[0].tasks).toBe(41);
  expect(data.tags[0].documents).toBe(1);
  // Converted Quick Note stays archived with its tag, alongside the standalone note.
  expect(data.tags[0].notes).toBe(2);
});

test("trash view enforces book-trashed restore guard, restores items, and permanently deletes with domain cleanup", async () => {
  const ctx = createIsolatedWorkspace("collections-trash");
  const app = await ctx.openApp("./collections.harness.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
  });
  await app.waitFor("id:seed-trash");
  await app.press("id:seed-trash");
  await app.waitFor("text:trash-seeded");

  await app.press("id:nav-回收站");
  await app.waitFor("id:trash-list");
  await app.waitFor("text:归档手册");
  await app.waitFor("text:已删除项目");
  await app.waitFor("text:待清理任务");
  await app.waitFor("text:临时废弃小记");
  await app.waitFor("text:废弃分组");
  // Child node inside trashed book shows guard instead of restore button.
  await app.waitFor("text:请先恢复知识库");

  // Restore trashed Knowledge Base.
  await app.press("id:kb-restore-2");
  await app.waitFor("id:trash-list >> text:归档手册", { state: "gone" });

  // Cancel permanent delete via Escape leaves item intact.
  await app.press("id:project-delete-1");
  await app.waitFor("role:alertdialog[彻底删除项目？]");
  await app.keyboard.press("escape");
  await app.waitFor("role:alertdialog[彻底删除项目？]", { state: "gone" });
  await app.waitFor("id:trash-list >> text:已删除项目");

  // Confirm permanent delete of Project detaches its Tasks without deleting them.
  await app.press("id:project-delete-1");
  await app.waitFor("role:alertdialog[彻底删除项目？]");
  await app.press("label:确认删除");
  await app.waitFor("role:alertdialog[彻底删除项目？]", { state: "gone" });
  await app.waitFor("id:trash-list >> text:已删除项目", { state: "gone" });

  // Permanent delete Task and Quick Note.
  await app.press("id:task-delete-2");
  await app.waitFor("role:alertdialog[彻底删除任务？]");
  await app.press("label:确认删除");
  await app.waitFor("id:trash-list >> text:待清理任务", { state: "gone" });

  await app.press("id:note-delete-1");
  await app.waitFor("role:alertdialog[彻底删除小记？]");
  await app.press("label:确认删除");
  await app.waitFor("id:trash-list >> text:临时废弃小记", { state: "gone" });

  // Verify domain cleanup rules persisted on reopen.
  const reopened = await ctx.reopen("./collections.harness.tsx", {
    width: 1280,
    height: 800,
    reducedMotion: true,
  });
  await reopened.waitFor("id:seed-verify");
  await reopened.press("id:seed-verify");
  await reopened.waitUntil(() => {
    const raw = reopened.texts("id:seed-status")[0] ?? "";
    return raw.startsWith("{");
  });
  const data = JSON.parse(reopened.texts("id:seed-status")[0]!) as {
    liveBooks: string[];
    trashedProjects: string[];
    trashedTasks: string[];
    trashedNotes: string[];
    liveTasks: { title: string; projectId: number | null }[];
  };
  expect(data.liveBooks).toContain("归档手册");
  expect(data.trashedProjects).toEqual([]);
  expect(data.trashedTasks).toEqual([]);
  expect(data.trashedNotes).toEqual([]);
  // Task belonging to deleted project was detached (projectId === null), NOT deleted.
  expect(data.liveTasks).toEqual([{ title: "项目关联任务", projectId: null }]);
});

test("route outlet switches cleanly between migrated TSX routes without freezing on the first view", async () => {
  const ctx = createIsolatedWorkspace("collections-routing");
  const app = await ctx.openApp("./collections.harness.tsx", {
    width: 1280,
    height: 800,
    reducedMotion: true,
  });
  await app.waitFor("id:nav-收藏");

  await app.press("id:nav-收藏");
  await app.waitFor("id:favorites-heading");

  await app.press("id:nav-标签");
  await app.waitFor("id:tags-heading");
  expect(app.shows("id:favorites-heading")).toBe(false);

  await app.press("id:nav-回收站");
  await app.waitFor("id:trash-list");
  expect(app.shows("id:tags-heading")).toBe(false);

  await app.press("id:nav-设置");
  await app.waitFor("role:header[设置]");
  expect(app.shows("id:trash-list")).toBe(false);

  await app.press("id:nav-开始");
  await app.waitFor("id:start-heading");
  expect(app.shows("role:header[设置]")).toBe(false);
});
