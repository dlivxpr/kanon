import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace";

type TestApp = Awaited<ReturnType<ReturnType<typeof createIsolatedWorkspace>["openApp"]>>;

const FIXED_TIME = floatingLocalTimeMs("2026-11-20 09:00");

async function createBookFromShelf(app: TestApp, name: string): Promise<void> {
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.waitFor("role:header[全部知识库]");
  await app.press("text:新建知识库");
  await app.type("label:知识库名称，回车创建", name);
  await app.press("id:kb-create");
  await app.waitFor("text:这本知识库还没有简介。");
}

test("KB shelf supports grid/list toggle persistence, favorites, create, inline rename, trash, and navigation", async () => {
  const ctx = createIsolatedWorkspace("kb-shelf");
  const app = await ctx.openApp("..", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });

  // Empty shelf state and direct navigation to Trash.
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.waitFor("text:书架是空的");
  await app.press("id:kb-shelf-trash");
  await app.waitFor("text:回收站是空的");

  // Create a book from shelf and land on Book Home.
  await createBookFromShelf(app, "货架手册");
  await app.waitFor("id:home-catalog");

  // Return to shelf: switch to list view and verify toggle flips.
  await app.press("id:nav-知识库");
  await app.waitFor("label:打开知识库 货架手册");
  await app.press("label:切换为列表视图");
  await app.waitFor("label:切换为卡片网格");

  // Favorite the book: appears in 常用知识库 section.
  await app.press("label:收藏 货架手册");
  await app.waitFor("role:header[常用知识库]");

  // Inline rename and description edit via card menu (verifying open state & no double-toggle).
  expect(app.accessibility("label:更多 货架手册 >> nth=0")?.selected).toBe(false);
  await app.press("label:更多 货架手册 >> nth=0");
  await app.waitFor("role:menuitem[编辑信息]");
  expect(app.accessibility("label:更多 货架手册 >> nth=0")?.selected).toBe(true);
  await app.press("label:更多 货架手册 >> nth=0");
  await app.waitFor("role:menuitem[编辑信息]", { state: "gone" });
  expect(app.accessibility("label:更多 货架手册 >> nth=0")?.selected).toBe(false);
  await app.press("label:更多 货架手册 >> nth=0");
  await app.waitFor("role:menuitem[编辑信息]");
  await app.press("role:menuitem[编辑信息]");
  expect(app.accessibility("label:更多 货架手册 >> nth=0")?.selected).toBe(false);
  await app.waitFor("id:kb-edit-save");
  await app.clear("label:名称");
  await app.type("label:名称", "货架 v2");
  await app.clear("label:简介");
  await app.type("label:简介", "第二版知识库");
  await app.press("id:kb-edit-save");
  await app.waitFor("label:打开知识库 货架 v2");
  await app.waitFor("text:第二版知识库");

  // Reopen workspace and confirm list view, renamed title, description, and favorite persisted.
  const reopened = await ctx.reopen("..", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-知识库");
  await reopened.press("id:nav-知识库");
  await reopened.waitFor("label:切换为卡片网格");
  await reopened.waitFor("role:header[常用知识库]");
  await reopened.waitFor("label:打开知识库 货架 v2");
  await reopened.waitFor("text:第二版知识库");

  // Trash the book from shelf menu and confirm it appears in Trash view, then restore.
  await reopened.press("label:更多 货架 v2 >> nth=0");
  await reopened.waitFor("role:menuitem[移入回收站]");
  await reopened.press("role:menuitem[移入回收站]");
  await reopened.waitFor("text:书架是空的");

  await reopened.press("id:kb-shelf-trash");
  await reopened.waitFor("text:货架 v2");
  await reopened.press("id:kb-restore-1");
  await reopened.waitFor("text:回收站是空的");

  await reopened.press("id:nav-知识库");
  await reopened.waitFor("label:打开知识库 货架 v2");
});

test("catalog sidebar CRUD, book switcher, expand/collapse, DocumentCanvas opening, sidebar hide/show, and 最近删除 restore persist", async () => {
  const ctx = createIsolatedWorkspace("kb-catalog-crud");
  const app = await ctx.openApp("..", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });

  // Create book A and add top-level doc + group + child doc (verifying catalog-new open state).
  await createBookFromShelf(app, "甲库");
  expect(app.accessibility("id:catalog-new")?.selected).toBe(false);
  await app.press("id:catalog-new");
  await app.waitFor("role:menuitem[在顶部新建文档]");
  expect(app.accessibility("id:catalog-new")?.selected).toBe(true);
  await app.press("id:catalog-new");
  await app.waitFor("role:menuitem[在顶部新建文档]", { state: "gone" });
  expect(app.accessibility("id:catalog-new")?.selected).toBe(false);
  await app.press("id:catalog-new");
  await app.waitFor("role:menuitem[在顶部新建文档]");
  await app.press("role:menuitem[在顶部新建文档]");
  await app.type("label:在目录顶部新建文档，回车创建", "甲文");
  await app.press("id:catalog-create");
  await app.waitFor("label:完成");
  await app.press("label:完成");
  await app.waitFor("id:catalog-tree >> text:甲文");

  await app.press("id:catalog-new");
  await app.waitFor("role:menuitem[在顶部新建分组]");
  await app.press("role:menuitem[在顶部新建分组]");
  await app.type("label:在目录顶部新建分组，回车创建", "第一章");
  await app.press("id:catalog-create");
  await app.waitFor("id:catalog-tree >> text:第一章");

  await app.press("label:新建子文档 >> nth=0");
  await app.type("label:在「第一章」下新建文档，回车创建", "子文稿");
  await app.press("id:catalog-create");
  await app.waitFor("label:完成");
  await app.press("label:完成");
  await app.waitFor("id:catalog-tree >> text:子文稿");

  // Book Home dot-leader catalog mirrors the tree and expands/collapses groups.
  await app.press("label:首页");
  await app.waitFor("id:home-catalog >> text:子文稿");
  await app.press("id:home-catalog >> label:切换展开");
  await app.waitFor("id:home-catalog >> text:子文稿", { state: "gone" });
  await app.press("id:home-catalog >> label:切换展开");
  await app.waitFor("id:home-catalog >> text:子文稿");

  // Hide and reopen catalog sidebar per tab.
  await app.press("label:收起目录");
  await app.waitFor("id:catalog-inline", { state: "gone" });
  await app.waitFor("label:展开目录");
  await app.press("label:展开目录");
  await app.waitFor("id:catalog-inline");

  // Create a Document from Book Home: opens directly in TSX DocumentPage + <DocumentCanvas /> edit mode.
  await app.press("id:home-catalog >> label:新建文档");
  await app.waitFor("label:完成");
  await app.waitFor("label:文档正文");
  await app.press("label:完成");
  await app.waitFor("label:编辑");

  // Trash node from catalog menu and restore from sidebar's 最近删除 section.
  expect(app.accessibility("label:节点菜单 >> nth=0")?.selected).toBe(false);
  await app.press("label:节点菜单 >> nth=0");
  await app.waitFor("role:menuitem[移入回收站]");
  expect(app.accessibility("label:节点菜单 >> nth=0")?.selected).toBe(true);
  await app.press("label:节点菜单 >> nth=0");
  await app.waitFor("role:menuitem[移入回收站]", { state: "gone" });
  expect(app.accessibility("label:节点菜单 >> nth=0")?.selected).toBe(false);
  await app.press("label:节点菜单 >> nth=0");
  await app.waitFor("role:menuitem[移入回收站]");
  await app.press("role:menuitem[移入回收站]");
  await app.waitFor("id:catalog-tree >> text:未命名文档", { state: "gone" });
  await app.waitFor("text:最近删除");
  await app.press("label:恢复 未命名文档");
  await app.waitFor("id:catalog-tree >> text:未命名文档");
  await app.waitFor("text:最近删除", { state: "gone" });

  // Switch between books via book switcher (verifying open state).
  await app.press("id:nav-知识库");
  await createBookFromShelf(app, "乙库");
  expect(app.accessibility("id:book-switcher")?.selected).toBe(false);
  await app.press("id:book-switcher");
  await app.waitFor("role:menuitem[📕 甲库]");
  expect(app.accessibility("id:book-switcher")?.selected).toBe(true);
  await app.press("id:book-switcher");
  await app.waitFor("role:menuitem[📕 甲库]", { state: "gone" });
  expect(app.accessibility("id:book-switcher")?.selected).toBe(false);
  await app.press("id:book-switcher");
  await app.waitFor("role:menuitem[📕 甲库]");
  await app.press("role:menuitem[📕 甲库]");
  await app.waitFor("id:catalog-tree >> text:甲文");

  // Collapse all / expand all persists across workspace reopen.
  await app.press("label:全部展开");
  await app.waitFor("label:全部收起");
  await app.press("label:全部收起");
  await app.waitFor("id:catalog-tree >> text:子文稿", { state: "gone" });
  await app.press("label:全部展开");
  await app.waitFor("id:catalog-tree >> text:子文稿");

  const reopened = await ctx.reopen("..", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-知识库");
  await reopened.press("id:nav-知识库");
  await reopened.press("label:打开知识库 甲库");
  await reopened.waitFor("id:catalog-tree >> text:甲文");
  await reopened.waitFor("id:catalog-tree >> text:子文稿");
  await reopened.press("id:catalog-tree >> text:甲文");
  await reopened.waitFor("label:编辑");
  await reopened.waitFor("label:文档正文");
});

test("catalog sidebar virtualizes large tree, filters, locates off-screen doc, and keeps rename draft across scroll/collapse", async () => {
  const ctx = createIsolatedWorkspace("kb-catalog-virtual");
  ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("大型目录");
    for (let i = 79; i >= 0; i -= 1) {
      if (i === 75) {
        const group = ws.createCatalogNode(book.id, null, "分组-075");
        const doc = ws.createDocument(book.id, group.id, "深层文档-075");
        ws.saveDocument(doc.id, "深层文档-075", "深层正文");
      } else {
        ws.createDocument(book.id, null, `节点-${String(i).padStart(3, "0")}`);
      }
    }
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.press("label:打开知识库 大型目录");
  await app.waitFor("id:catalog-tree >> text:节点-000");

  // Off-screen row 75 must not be mounted upfront.
  expect(app.shows("id:catalog-tree >> text:分组-075")).toBe(false);
  expect(app.shows("id:catalog-tree >> text:深层文档-075")).toBe(false);

  // Filter brings off-screen branch into view and opens the deep Document inside <DocumentCanvas />.
  await app.type("id:catalog-filter", "075");
  await app.waitFor("id:catalog-tree >> text:分组-075");
  await app.waitFor("id:catalog-tree >> text:深层文档-075");
  await app.press("id:catalog-tree >> text:深层文档-075");
  await app.waitFor("text:深层正文");

  // Clear filter, scroll down to 分组-075, collapse it, then scroll back to top.
  await app.clear("id:catalog-filter");
  let sawGroup = app.shows("id:catalog-tree >> text:分组-075");
  for (let i = 0; i < 25 && !sawGroup; i += 1) {
    await app.wheel("id:catalog-tree", { y: 200 });
    sawGroup = app.shows("id:catalog-tree >> text:分组-075");
  }
  expect(sawGroup).toBe(true);
  await app.press("label:收起 分组-075");
  await app.waitFor("id:catalog-tree >> text:深层文档-075", { state: "gone" });

  let sawTop = app.shows("id:catalog-tree >> text:节点-000");
  for (let i = 0; i < 25 && !sawTop; i += 1) {
    await app.wheel("id:catalog-tree", { y: -260 });
    sawTop = app.shows("id:catalog-tree >> text:节点-000");
  }
  expect(sawTop).toBe(true);
  expect(app.shows("id:catalog-tree >> text:分组-075")).toBe(false);

  // Locate current expands collapsed ancestor and scrolls virtualized list to reveal it.
  await app.press("label:定位当前文档");
  await app.waitFor("id:catalog-tree >> text:深层文档-075");
  expect(app.shows("id:catalog-tree >> text:节点-000")).toBe(false);

  // Rename draft survives cell recycling and collapse/expand.
  const renameCtx = createIsolatedWorkspace("kb-rename-recycle");
  renameCtx.seed((ws) => {
    const book = ws.createKnowledgeBase("重命名树");
    for (let i = 69; i >= 2; i -= 1) {
      ws.createDocument(book.id, null, `条目-${String(i).padStart(3, "0")}`);
    }
    const group = ws.createCatalogNode(book.id, null, "折叠组");
    ws.createDocument(book.id, group.id, "目标子节点");
    ws.createDocument(book.id, null, "条目-000");
  }, "2026-11-20 09:00");

  const renameApp = await renameCtx.openApp("../App.tsx", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await renameApp.waitFor("id:nav-知识库");
  await renameApp.press("id:nav-知识库");
  await renameApp.press("label:打开知识库 重命名树");
  await renameApp.waitFor("id:catalog-tree >> text:条目-000");

  await renameApp.rightClick("id:catalog-tree >> text:条目-000");
  await renameApp.press("role:menuitem[重命名]");
  await renameApp.clear("label:重命名，回车确认");
  await renameApp.type("label:重命名，回车确认", "草稿-000");

  // Scroll down so cell recycles: rename input must not leak onto unrelated rows.
  let sawEnd = renameApp.shows("id:catalog-tree >> text:条目-069");
  for (let i = 0; i < 25 && !sawEnd; i += 1) {
    await renameApp.wheel("id:catalog-tree", { y: 200 });
    sawEnd = renameApp.shows("id:catalog-tree >> text:条目-069");
  }
  expect(sawEnd).toBe(true);
  const renameLayout = renameApp.layout("label:重命名，回车确认");
  const renameVisible = renameLayout !== null && !renameLayout.hidden && !renameLayout.clipped;
  if (renameVisible) {
    throw new Error(
      `rename input still visible after scrolling to end: ${JSON.stringify({
        layout: renameLayout,
        value: renameApp.value("label:重命名，回车确认"),
        treeTexts: renameApp.texts("id:catalog-tree").slice(0, 6),
      })}`,
    );
  }

  // Scroll back to top: draft remains bound to 条目-000 and commits cleanly.
  const isRenameVisible = () => {
    const layout = renameApp.layout("label:重命名，回车确认");
    return layout !== null && !layout.hidden && !layout.clipped;
  };
  let sawStart = isRenameVisible();
  for (let i = 0; i < 25 && !sawStart; i += 1) {
    await renameApp.wheel("id:catalog-tree", { y: -260 });
    sawStart = isRenameVisible();
  }
  expect(sawStart).toBe(true);
  expect(renameApp.value("label:重命名，回车确认")).toBe("草稿-000");
  await renameApp.keyboard.press("enter");
  await renameApp.waitFor("id:catalog-tree >> text:草稿-000");

  // Rename draft on child node survives parent collapse and re-expand.
  await renameApp.rightClick("id:catalog-tree >> text:目标子节点");
  await renameApp.press("role:menuitem[重命名]");
  await renameApp.clear("label:重命名，回车确认");
  await renameApp.type("label:重命名，回车确认", "子草稿");
  await renameApp.press("label:收起 折叠组");
  await renameApp.waitFor("label:重命名，回车确认", { state: "gone" });
  await renameApp.press("label:展开 折叠组");
  await renameApp.waitFor("label:重命名，回车确认");
  expect(renameApp.value("label:重命名，回车确认")).toBe("子草稿");
  await renameApp.keyboard.press("enter");
  await renameApp.waitFor("id:catalog-tree >> text:子草稿");

  // Verify persistence across reopen.
  const reopened = await renameCtx.reopen("..", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-知识库");
  await reopened.press("id:nav-知识库");
  await reopened.press("label:打开知识库 重命名树");
  await reopened.waitFor("id:catalog-tree >> text:草稿-000");
  await reopened.waitFor("id:catalog-tree >> text:子草稿");
});

test("trash view restores and permanently deletes Catalog Nodes per ADR-0001", async () => {
  const ctx = createIsolatedWorkspace("kb-trash-ops");
  ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("回收母库");
    const group = ws.createCatalogNode(book.id, null, "待删分组");
    const childDoc = ws.createDocument(book.id, group.id, "组内文稿");
    ws.saveDocument(childDoc.id, "组内文稿", "仍受知识库归属约束");
    const looseDoc = ws.createDocument(book.id, null, "独立废稿");
    const looseNode = ws.catalogNodeOfDocument(looseDoc.id);
    if (looseNode) ws.trashCatalogNode(looseNode.id);
    ws.trashCatalogNode(group.id);
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:nav-回收站");
  await app.press("id:nav-回收站");
  await app.waitFor("text:独立废稿");
  await app.waitFor("text:待删分组");

  // Restore group (node id=1) and permanently delete loose doc (node id=3) via native AlertDialog.
  await app.press("id:node-restore-1");
  await app.waitFor("text:待删分组", { state: "gone" });
  const dialogs: string[] = [];
  app.onDialog((d) => {
    if (d.title) dialogs.push(d.title);
    return "确认删除";
  });
  await app.press("id:node-delete-3");
  await app.waitFor("text:独立废稿", { state: "gone" });
  expect(dialogs).toEqual(["彻底删除目录？"]);

  // Verify persisted state directly via SQLite.
  const result = ctx.inspect((ws) => {
    const book = ws.knowledgeBases()[0];
    return {
      outline: ws.catalogOutline(book.id).map((e) => e.node.title),
      trashedNodes: ws.trashedCatalogNodesAll().map((n) => n.title),
    };
  }, "2026-11-20 09:00");
  expect(result.outline).toEqual(["待删分组", "组内文稿"]);
  expect(result.trashedNodes).toEqual([]);
});

test("KB chrome falls back to unified SVG book icon when icon is empty and preserves user-selected emoji as data", async () => {
  const ctx = createIsolatedWorkspace("kb-fallback-icon");
  ctx.seed((ws) => {
    const emptyBook = ws.createKnowledgeBase("无图标库");
    ws.updateKnowledgeBase(emptyBook.id, { icon: "" });
    const emojiBook = ws.createKnowledgeBase("自定义图标库");
    ws.updateKnowledgeBase(emojiBook.id, { icon: "📘" });
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.waitFor("label:打开知识库 无图标库");
  // Empty icon on KB shelf card falls back to unified SVG icon while custom emoji stays text.
  expect(app.shows("id:kb-card-fallback-icon")).toBe(true);
  expect(app.shows("text:📘")).toBe(true);
  await app.press("label:打开知识库 无图标库");
  await app.waitFor("id:home-catalog");

  // Empty icon falls back to unified SVG icon (never hardcoded 📕).
  expect(app.shows("id:book-switcher-fallback-icon")).toBe(true);
  expect(app.shows("id:book-home-fallback-icon")).toBe(true);
  expect(app.texts("id:book-switcher")).not.toContain("📕");

  // Switch to custom-emoji KB: user-selected emoji renders as data and SVG fallback hides.
  await app.press("id:book-switcher");
  await app.waitFor("role:menuitem[📘 自定义图标库]");
  await app.press("role:menuitem[📘 自定义图标库]");
  await app.waitFor("id:book-switcher >> text:📘");
  expect(app.shows("id:book-switcher-fallback-icon")).toBe(false);
  expect(app.shows("id:book-home-fallback-icon")).toBe(false);
  expect(app.shows("text:📘")).toBe(true);
});

test("reading prev/next document footer navigates catalog order and book menu exposes folder export", async () => {
  const ctx = createIsolatedWorkspace("kb-p2-nav-export");
  ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("导出库");
    const d1 = ws.createDocument(book.id, null, "第一篇");
    ws.saveDocument(d1.id, "第一篇", "内容一");
    const d2 = ws.createDocument(book.id, null, "第二篇");
    ws.saveDocument(d2.id, "第二篇", "内容二");
  }, "2026-11-20 09:00");

  const folderCalls: string[] = [];
  const app = await ctx.openApp("..", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
    modules: {
      "nsh/desktop": {
        "FileDialog.openFolder": async (opts: { title?: string }) => {
          folderCalls.push(opts.title ?? "");
          return `${ctx.dir}/kb-export`;
        },
      },
    },
  });
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.press("label:打开知识库 导出库");
  await app.waitFor("id:catalog-tree >> text:第二篇");
  await app.press("id:catalog-tree >> text:第二篇");
  await app.waitFor("id:document-prev-next");
  await app.press("id:document-nav-next");
  await app.waitFor("text:内容一");
  await app.press("id:document-nav-prev");
  await app.waitFor("text:内容二");

  await app.press("id:book-more-menu");
  await app.waitFor("role:menuitem[导出知识库 (Markdown)…]");
  await app.waitFor("role:menuitem[导出知识库 (HTML)…]");
  await app.press("role:menuitem[导出知识库 (Markdown)…]");
  await app.waitUntil(() => folderCalls.length === 1, { timeout: 5000 });
  await app.waitFor(`text:已导出 2 篇文档到 ${ctx.dir}/kb-export`);
});

test("KB shelf search, custom group/icon edit, and catalog pin/duplicate/move-to-book persist", async () => {
  const ctx = createIsolatedWorkspace("kb-parity-2a");
  const ids = ctx.seed((ws) => {
    const work = ws.createKnowledgeBase("工作库");
    const life = ws.createKnowledgeBase("生活库");
    ws.createDocument(work.id, null, "普通文档");
    const doc = ws.createDocument(work.id, null, "周报");
    ws.saveDocument(doc.id, "周报", "# 本周进展\n内容");
    return { workId: work.id, lifeId: life.id, docId: doc.id };
  }, "2026-11-20 09:00");

  const app = await ctx.openApp("..", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.waitFor("label:打开知识库 工作库");
  await app.waitFor("label:打开知识库 生活库");

  // Shelf search filters cards.
  await app.type("id:kb-shelf-search", "生活");
  await app.waitFor("label:打开知识库 工作库", { state: "gone" });
  await app.waitFor("label:打开知识库 生活库");
  await app.clear("id:kb-shelf-search");
  await app.waitFor("label:打开知识库 工作库");

  // Edit icon & group on 工作库 and verify grouped section header.
  await app.press("label:更多 工作库 >> nth=0");
  await app.waitFor("role:menuitem[编辑信息]");
  await app.press("role:menuitem[编辑信息]");
  await app.waitFor("id:kb-edit-save");
  await app.press("label:选择图标 📘");
  await app.type("label:知识库分组", "团队");
  await app.press("id:kb-edit-save");
  await app.waitFor("role:header[团队]");
  await app.waitFor("text:📘");

  // Open 工作库: pin, duplicate, and move 周报 to 生活库.
  await app.press("label:打开知识库 工作库");
  await app.waitFor("id:catalog-tree >> text:周报");
  await app.rightClick("id:catalog-tree >> text:周报");
  await app.waitFor("role:menuitem[置顶节点]");
  await app.press("role:menuitem[置顶节点]");
  await app.waitUntil(
    () =>
      ctx.inspect((ws) => {
        const outline = ws.catalogOutline(ids.workId);
        return outline[0]?.node.title === "周报" && outline[0]?.node.pinned === true;
      }),
    { timeout: 5000 },
  );

  await app.rightClick("id:catalog-tree >> text:周报");
  await app.waitFor("role:menuitem[复制文档]");
  await app.press("role:menuitem[复制文档]");
  await app.waitFor("id:catalog-tree >> text:周报 副本");

  await app.rightClick("id:catalog-tree >> text:周报 副本");
  await app.waitFor("role:menuitem[移动到其他知识库…]");
  await app.press("role:menuitem[移动到其他知识库…]");
  await app.waitFor("text:选择「周报 副本」的目标知识库。");
  await app.press("role:dialog >> label:移动到 生活库");
  await app.waitUntil(
    () =>
      ctx.inspect((ws) => ws.catalogOutline(ids.lifeId).some((e) => e.node.title === "周报 副本")),
    { timeout: 5000 },
  );

  // Reopen workspace and confirm KB group/icon, pin, and moved doc persisted.
  const reopened = await ctx.reopen("..", {
    width: 1440,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-知识库");
  await reopened.press("id:nav-知识库");
  await reopened.waitFor("role:header[团队]");
  expect(
    ctx.inspect((ws) => {
      const work = ws.knowledgeBase(ids.workId);
      const outline = ws.catalogOutline(ids.workId);
      const lifeOutline = ws.catalogOutline(ids.lifeId);
      return {
        groupName: work?.groupName,
        icon: work?.icon,
        firstPinned: outline[0]?.node.title === "周报" && outline[0]?.node.pinned === true,
        movedToLife: lifeOutline.some((e) => e.node.title === "周报 副本"),
      };
    }),
  ).toEqual({
    groupName: "团队",
    icon: "📘",
    firstPinned: true,
    movedToLife: true,
  });
});
