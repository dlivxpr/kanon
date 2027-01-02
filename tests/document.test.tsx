import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace";

interface Snapshot {
  docId: number;
  docTitle: string;
  docBody: string;
  docVersion: number;
  taskId: number;
  taskStatus: string;
  taskTrashed: boolean;
  inboxCount: number;
  todayTaskCount: number;
  revisionCount: number;
  revisions: { id: number; name: string | null; title: string; body: string }[];
  activeTabId: number;
  tabCount: number;
}

type TestApp = Awaited<ReturnType<ReturnType<typeof createIsolatedWorkspace>["openApp"]>>;

function readSnapshot(app: TestApp): Snapshot {
  const raw = app.texts("id:probe-snapshot")[0] ?? "{}";
  return JSON.parse(raw) as Snapshot;
}

async function waitSnapshot(
  app: TestApp,
  predicate: (snap: Snapshot) => boolean,
): Promise<Snapshot> {
  await app.waitUntil(() => predicate(readSnapshot(app)), { timeout: 5000 });
  return readSnapshot(app);
}

test("reading outline popover, checklist local toggle (ADR-0002), and persistence across reopen", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-read");
  const clockTime = floatingLocalTimeMs("2026-11-20 09:30");

  const app = await ws.openApp("./document.probe.tsx", { platform: "macos", clockTime });
  await app.waitFor("text:测试文档");
  await app.waitFor("label:文档正文");

  // Outline semantic popover lists headings from live EditorSession and reflects open state.
  expect(app.accessibility("id:document-outline-trigger")?.selected).toBe(false);
  await app.press("id:document-outline-trigger");
  await app.waitFor("id:document-outline-menu >> text:第一章 概览");
  await app.waitFor("id:document-outline-menu >> text:第二节 细节");
  expect(app.accessibility("id:document-outline-trigger")?.selected).toBe(true);
  await app.press("id:document-outline-trigger");
  await app.waitFor("id:document-outline-menu", { state: "gone" });
  expect(app.accessibility("id:document-outline-trigger")?.selected).toBe(false);
  await app.press("id:document-outline-trigger");
  await app.waitFor("id:document-outline-menu >> text:第二节 细节");
  expect(app.accessibility("id:document-outline-trigger")?.selected).toBe(true);
  await app.keyboard.press("escape");
  await app.waitFor("id:document-outline-menu", { state: "gone" });
  expect(app.accessibility("id:document-outline-trigger")?.selected).toBe(false);
  await app.press("id:document-outline-trigger");
  await app.waitFor("id:document-outline-menu >> text:第二节 细节");
  await app.press("id:document-outline-menu >> label:第二节 细节");
  await app.waitFor("id:document-outline-menu", { state: "gone" });
  expect(app.accessibility("id:document-outline-trigger")?.selected).toBe(false);

  // Right-panel Outline also displays synced headings.
  await app.press("id:toggle-outline-panel");
  await app.waitFor("text:第一章 概览");
  await app.waitFor("text:第二节 细节");

  // Toggle local Checklist Item in reading mode: persists inside Document, creates zero Tasks (ADR-0002).
  const before = await waitSnapshot(app, (s) => s.docId > 0);
  expect(before.inboxCount).toBe(0);
  expect(before.todayTaskCount).toBe(1);
  expect(before.docBody).toContain("- [ ] 本地清单项");

  await app.press("label:清单项 >> nth=0");
  const afterToggle = await waitSnapshot(app, (s) => s.docBody.includes("- [x] 本地清单项"));
  expect(afterToggle.inboxCount).toBe(0);
  expect(afterToggle.todayTaskCount).toBe(1);

  // Reopen the same SQLite database and confirm Checklist Item persisted.
  const reopened = await ws.reopen("./document.probe.tsx", { clockTime });
  await reopened.waitFor("label:文档正文");
  const persisted = await waitSnapshot(reopened, (s) => s.docId > 0);
  expect(persisted.docBody).toContain("- [x] 本地清单项");
  expect(persisted.inboxCount).toBe(0);
  expect(persisted.todayTaskCount).toBe(1);
});

test("single-editor lock across tabs, composing tab-leave guard, history preview/restore, and conflict resolution", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-edit");
  const clockTime = floatingLocalTimeMs("2026-11-20 10:00");

  const app = await ws.openApp("./document.probe.tsx", { clockTime });
  await app.waitFor("label:文档正文");
  const initial = await waitSnapshot(app, (s) => s.docId > 0);
  const tab1Id = initial.activeTabId;

  // Enter edit mode on Tab 1.
  await app.press("label:编辑");
  await app.waitFor("text:已自动保存");
  await app.waitFor("label:完成");

  // Switch to Tab 2: reading mode shows lock banner and jump button.
  await app.press("id:switch-tab-2");
  await app.waitFor("text:此文档正在其他标签页编辑 · 清单项已锁定");
  expect(app.enabled("label:清单项 >> nth=0")).toBe(false);

  // Jump back to editing tab via lock banner button.
  await app.press("label:跳到编辑标签");
  const jumped = await waitSnapshot(app, (s) => s.activeTabId === tab1Id);
  expect(jumped.activeTabId).toBe(tab1Id);

  // IME composition disables 完成 and blocks switching tabs.
  await app.press("id:simulate-compose-start");
  await app.waitFor("text:请先确认输入法文字");
  expect(app.enabled("label:完成")).toBe(false);
  await app.press("id:switch-tab-2");
  expect(readSnapshot(app).activeTabId).toBe(tab1Id);
  await app.press("id:simulate-compose-end");
  await app.waitFor("text:已自动保存");
  expect(app.enabled("label:完成")).toBe(true);

  // History drawer saves named version and previews it; restore disabled during edit mode.
  await app.press("label:本地历史版本");
  await app.waitFor("id:history-drawer");
  await app.press("id:simulate-draft-edit");
  await app.type("label:版本名称", "评审版");
  await app.press("label:保存版本");
  const withRev = await waitSnapshot(app, (s) => s.revisionCount > 0);
  expect(withRev.docTitle).toBe("草稿标题");
  expect(withRev.docBody).toBe("草稿正文");
  await app.waitFor("text:退出编辑后可恢复");

  const revId = withRev.revisions[0].id;
  await app.press(`id:revision-preview-${revId}`);
  await app.waitFor("id:revision-preview-panel >> text:草稿正文");

  // Conflict detection & overwrite resolution.
  await app.press("id:simulate-draft-edit");
  await app.press("id:simulate-external-write");
  await app.press("id:simulate-flush");
  await app.waitFor("text:版本冲突 · 草稿已保留");

  app.onDialog(() => "用草稿覆盖");
  await app.press("label:处理冲突…");
  await app.waitFor("text:已自动保存");
  const afterOverwrite = await waitSnapshot(app, (s) => s.docTitle.startsWith("冲突草稿标题"));
  expect(afterOverwrite.docTitle).toContain("冲突草稿标题");

  // Finish editing and restore revision in reading mode.
  await app.press("label:完成");
  await app.waitFor("label:收藏文档");
  await app.press(`label:恢复 评审版`);
  const afterRestore = await waitSnapshot(app, (s) => s.revisionCount >= 2);
  expect(afterRestore.docBody).toBe("草稿正文");
  expect(afterRestore.taskStatus).toBe("todo");
});

test("linked task card stays live in reading tab while another tab edits and survives trash/restore", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-card");
  const clockTime = floatingLocalTimeMs("2026-11-20 11:00");

  const app = await ws.openApp("./document.probe.tsx", { clockTime });
  await app.waitFor("label:文档正文");
  await waitSnapshot(app, (s) => s.taskId > 0);

  // Lock Tab 1 in edit mode, then switch to reading Tab 2.
  await app.press("label:编辑");
  await app.waitFor("label:完成");
  await app.press("id:switch-tab-2");
  await app.waitFor("text:此文档正在其他标签页编辑 · 清单项已锁定");

  // Linked Task Card remains interactive on reading tab even while another tab edits,
  // and updates the concurrently mounted Today view live.
  await app.waitFor("text:验证跨视图同步");
  await app.waitFor("id:mounted-today-sync >> text:验证跨视图同步");
  await app.waitFor("id:mounted-today-sync >> text:还有 1 项任务待处理。");
  await app.press("label:完成 验证跨视图同步 >> nth=0");
  const completed = await waitSnapshot(app, (s) => s.taskStatus === "done");
  expect(completed.taskStatus).toBe("done");
  await app.waitFor("id:mounted-today-sync >> text:还有 0 项任务待处理。");

  // Trash degrades card; restore recovers live card.
  await app.press("id:simulate-trash-task");
  await app.waitFor("text:任务已移除");
  await app.press("id:simulate-restore-task");
  await app.waitFor("text:验证跨视图同步");

  // Persistence check across reopen.
  const reopened = await ws.reopen("./document.probe.tsx", { clockTime });
  await reopened.waitFor("text:验证跨视图同步");
  const persisted = await waitSnapshot(reopened, (s) => s.taskId > 0);
  expect(persisted.taskStatus).toBe("done");
});

test("document markdown and html export invoke native save dialog and stay silent on cancel", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-export");
  const clockTime = floatingLocalTimeMs("2026-11-20 12:00");
  const calls: { title?: string; fileName?: string }[] = [];

  const app = await ws.openApp("./document.probe.tsx", {
    platform: "macos",
    clockTime,
    modules: {
      "nsh/desktop": {
        "FileDialog.saveFile": async (opts: { title?: string; fileName?: string }) => {
          calls.push(opts);
          if (opts.fileName?.endsWith(".html")) {
            return `${ws.dir}/exported.html`;
          }
          // Cancel Markdown dialog to verify silent cancel.
          return null;
        },
      },
    },
  });

  await app.waitFor("label:更多");
  expect(app.accessibility("label:更多")?.selected).toBe(false);
  await app.press("label:更多");
  await app.waitFor("text:导出 Markdown");
  expect(app.accessibility("label:更多")?.selected).toBe(true);
  await app.press("label:更多");
  await app.waitFor("text:导出 Markdown", { state: "gone" });
  expect(app.accessibility("label:更多")?.selected).toBe(false);
  await app.press("label:更多");
  await app.waitFor("text:导出 Markdown");
  expect(app.accessibility("label:更多")?.selected).toBe(true);
  await app.press("text:导出 Markdown");
  await app.waitUntil(() => calls.length === 1, { timeout: 5000 });
  expect(app.accessibility("label:更多")?.selected).toBe(false);
  expect(calls[0].fileName).toBe("测试文档.md");

  await app.press("label:更多");
  await app.press("text:导出 HTML");
  await app.waitUntil(() => calls.length === 2, { timeout: 5000 });
  expect(calls[1].fileName).toBe("测试文档.html");
});

test("document move-to-trash uses native AlertDialog.show and persists across reopen", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-trash-alert");
  const clockTime = floatingLocalTimeMs("2026-11-20 12:30");

  const app = await ws.openApp("./document.probe.tsx", {
    platform: "macos",
    clockTime,
  });
  await app.waitFor("text:测试文档");
  const initial = await waitSnapshot(app, (s) => s.docId > 0);
  const docId = initial.docId;

  // Cancel native AlertDialog -> Document stays live.
  const dialogs: string[] = [];
  app.onDialog((d) => {
    if (d.title) dialogs.push(d.title);
    return "取消";
  });
  await app.press("label:更多");
  await app.press("text:移入回收站");
  await app.waitUntil(() => dialogs.length === 1, { timeout: 3000 });
  expect(dialogs[0]).toBe("将「测试文档」移入回收站？");
  const afterCancel = ws.inspect((db) => {
    const node = db.catalogNodeOfDocument(docId);
    return node ? db.catalogNodeIsTrashed(node.id) : null;
  });
  expect(afterCancel).toBe(false);

  // Confirm native AlertDialog -> Document moves to Trash and persists across reopen.
  app.onDialog((d) => {
    if (d.title) dialogs.push(d.title);
    return "确认移入回收站";
  });
  await app.press("label:更多");
  await app.press("text:移入回收站");
  await app.waitUntil(() => dialogs.length === 2, { timeout: 3000 });
  const afterConfirm = ws.inspect((db) => {
    const node = db.catalogNodeOfDocument(docId);
    return node ? db.catalogNodeIsTrashed(node.id) : null;
  });
  expect(afterConfirm).toBe(true);

  const reopened = await ws.reopen("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime,
    reducedMotion: true,
  });
  await reopened.waitFor("id:nav-回收站");
  await reopened.press("id:nav-回收站");
  await reopened.waitFor("id:trash-list >> text:测试文档");
});

test("document tags popover, page width toggle persistence, and edit header find/word-count controls", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-p0-parity");
  const clockTime = floatingLocalTimeMs("2026-11-20 13:00");

  const app = await ws.openApp("./document.probe.tsx", {
    platform: "macos",
    clockTime,
  });
  await app.waitFor("label:文档正文");
  const initial = await waitSnapshot(app, (s) => s.docId > 0);
  const docId = initial.docId;

  // Toggle page width from reading more menu and verify preference persists.
  await app.press("label:更多");
  await app.waitFor("role:menuitem[切换宽屏画布]");
  await app.press("role:menuitem[切换宽屏画布]");
  await app.press("label:更多");
  await app.waitFor("role:menuitem[切换标准纸面]");
  expect(ws.inspect((db) => db.preference("document_width"))).toBe("wide");

  // Add a document tag (including leading `#` normalization) and confirm reading tag bar + SQLite sync.
  await app.press("id:document-tags-trigger");
  await app.waitFor("id:document-tag-input");
  await app.type("id:document-tag-input", "#设计");
  await app.press("id:document-tag-add");
  await app.waitFor("id:document-tags-bar >> text:#设计");
  expect(ws.inspect((db) => db.documentTags(docId).map((t) => t.name))).toEqual(["设计"]);

  // Remove the tag and confirm tag bar disappears.
  await app.press("label:移除标签 设计");
  await app.waitFor("id:document-tags-bar", { state: "gone" });
  expect(ws.inspect((db) => db.documentTags(docId))).toEqual([]);

  // Re-add tag for persistence check across reopen.
  await app.type("id:document-tag-input", "核心");
  await app.press("id:document-tag-add");
  await app.waitFor("id:document-tags-bar >> text:#核心");
  await app.keyboard.press("escape");

  // Reopen workspace BEFORE draft rename to confirm width + tag persisted.
  const reopened = await ws.reopen("./document.probe.tsx", {
    platform: "macos",
    clockTime,
  });
  await reopened.waitFor("id:document-tags-bar >> text:#核心");
  expect(ws.inspect((db) => db.preference("document_width"))).toBe("wide");
  expect(ws.inspect((db) => db.documentTags(docId).map((t) => t.name))).toEqual(["核心"]);

  // Enter edit mode: verify find/replace button, more menu, and live word count.
  await reopened.press("label:编辑");
  await reopened.waitFor("label:查找与替换");
  await reopened.waitFor("label:更多");
  await reopened.waitFor("id:editing-word-count");
  const beforeCount = reopened.texts("id:editing-word-count")[0] ?? "";
  await reopened.press("id:simulate-draft-edit");
  await reopened.waitUntil(
    () => (reopened.texts("id:editing-word-count")[0] ?? "") !== beforeCount,
    {
      timeout: 5000,
    },
  );
  expect(reopened.texts("id:editing-word-count")[0]).toBe("4 字");
  await reopened.press("label:完成");
  await reopened.waitFor("label:编辑");
});

test("history drawer filters named versions, toggles rich preview/diff, deletes revisions, and keeps outline rail in edit mode", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-history-2a");
  const clockTime = floatingLocalTimeMs("2026-11-20 14:00");

  const app = await ws.openApp("./document.probe.tsx", {
    platform: "macos",
    clockTime,
  });
  await app.waitFor("label:文档正文");
  await app.press("label:编辑");
  await app.waitFor("label:完成");

  // Outline tick-rail remains available while editing.
  await app.waitFor("id:document-outline-trigger");

  // Save a named revision and filter to named versions.
  await app.press("label:本地历史版本");
  await app.waitFor("id:history-drawer");
  await app.waitFor("id:revision-filter");
  await app.press("id:simulate-draft-edit");
  await app.type("label:版本名称", "V1");
  await app.press("label:保存版本");
  const withRev = await waitSnapshot(app, (s) => s.revisionCount === 1);
  const revId = withRev.revisions[0].id;

  await app.press("id:revision-filter-named");
  await app.waitFor(`id:revision-preview-${revId}`);

  // Open rich preview, then toggle diff mode.
  await app.press(`id:revision-preview-${revId}`);
  await app.waitFor("id:revision-preview-panel >> text:草稿正文");
  await app.press("id:revision-preview-mode-diff");
  await app.waitFor("id:revision-compare-select");
  await app.waitFor("text:内容无差异");

  // Delete the revision and confirm it is gone from SQLite.
  await app.press(`id:revision-delete-${revId}`);
  const afterDelete = await waitSnapshot(app, (s) => s.revisionCount === 0);
  expect(afterDelete.revisionCount).toBe(0);
  await app.waitFor("id:revision-preview-panel", { state: "gone" });
});

test("editor toolbar exposes rich controls, link popover, callout, and code block header", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-editor-2b");
  const clockTime = floatingLocalTimeMs("2026-11-20 15:00");

  const app = await ws.openApp("./document.probe.tsx", {
    platform: "macos",
    clockTime,
  });
  await app.waitFor("label:文档正文");
  await app.press("label:编辑");
  await app.waitFor("id:document-format-toolbar");

  // Rich toolbar controls: format painter, color/highlight, alignment, link popover.
  await app.waitFor("label:格式刷");
  await app.waitFor("label:文字颜色与高亮");
  await app.waitFor("label:对齐方式");
  await app.waitFor("id:toolbar-link-button");

  // Link popover opens, validates unsafe URLs, and closes cleanly.
  await app.press("id:toolbar-link-button");
  await app.waitFor("id:link-url-input");
  await app.type("id:link-url-input", "javascript:alert(1)");
  await app.press("label:应用链接");
  await app.waitFor("text:请输入以 https://、http://、mailto:、# 或 / 开头的有效链接");
  await app.keyboard.press("escape");
  await app.waitFor("id:link-url-input", { state: "gone" });

  // Insert menu includes H5/H6, Callout, Image, and Attachment.
  await app.press("label:插入卡片");
  await app.waitFor("label:五级标题");
  await app.waitFor("label:六级标题");
  await app.waitFor("label:高亮块");
  await app.waitFor("label:图片");
  await app.waitFor("label:附件");

  // Insert Callout and verify rendered container + tone cycle control.
  await app.press("label:高亮块");
  await app.waitFor("id:document-callout");
  await app.waitFor("id:callout-tone-toggle");
  await app.press("id:callout-tone-toggle");

  // Insert Code Block via insert menu and verify language selector + copy button.
  await app.press("label:插入卡片");
  await app.waitFor("label:代码块");
  await app.press("label:代码块");
  await app.waitFor("id:document-code-block");
  await app.waitFor("id:code-block-language");
  await app.waitFor("id:code-block-copy");
  await app.press("id:code-block-copy");
  await app.waitFor("text:已复制");

  await app.press("label:完成");
  await app.waitFor("label:编辑");
});

test("custom templates save/list/delete, math block insert, and block actions menu work", async () => {
  const ws = createIsolatedWorkspace("kanon-doc-p2");
  const clockTime = floatingLocalTimeMs("2026-11-20 16:00");

  const app = await ws.openApp("./document.probe.tsx", {
    platform: "macos",
    clockTime,
  });
  await app.waitFor("label:文档正文");

  // Save current document as custom template via more menu.
  await app.press("label:更多");
  await app.waitFor("role:menuitem[另存为模板]");
  await app.press("role:menuitem[另存为模板]");
  await app.waitFor("text:已保存为自定义模板");
  expect(ws.inspect((db) => db.customTemplates().map((t) => t.title))).toEqual(["测试文档"]);

  // Open template dialog and verify custom template appears + deletes cleanly.
  await app.press("label:更多");
  await app.waitFor("role:menuitem[从模板新建…]");
  await app.press("role:menuitem[从模板新建…]");
  await app.waitFor("text:自定义模板");
  await app.press("label:删除模板 测试文档");
  await app.waitUntil(() => ws.inspect((db) => db.customTemplates().length === 0), {
    timeout: 5000,
  });
  await app.keyboard.press("escape");

  // Enter edit mode: verify block actions menu and math block insertion.
  await app.press("label:编辑");
  await app.waitFor("id:toolbar-block-actions");
  await app.press("label:插入卡片");
  await app.waitFor("label:数学公式");
  await app.press("label:数学公式");
  await app.waitFor("id:document-math-block");
  await app.waitFor("label:编辑公式源码");
  await app.press("label:完成");
  await app.waitFor("label:编辑");
});
