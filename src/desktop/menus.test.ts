import { expect, test } from "nsh/test";

import { disposeWorkspaceStore, initWorkspaceStore, requireWorkspace } from "../store";
import { evaluateQuitFlush, handleMainWindowClosePress } from "./lifecycle";
import { buildApplicationMenu, buildDockMenu } from "./menus";

test("desktop menus: 6-menu app bar and 4-item Dock menu match contract", () => {
  const noop = () => {};
  const actions = {
    getWindow: () => null,
    openSettings: noop,
    openShortcuts: noop,
    newTab: noop,
    reopenTab: noop,
    closeActiveTab: noop,
    openCreate: noop,
    openQuickNotes: noop,
    exportBackup: noop,
    openSearch: noop,
    toggleSidebar: noop,
    togglePanel: noop,
    cycleTab: noop,
  };

  const appMenu = buildApplicationMenu(actions);
  const topLabels = appMenu.map((item) => (item && "label" in item ? item.label : ""));
  expect(topLabels).toEqual(["Kanon", "文件", "编辑", "显示", "窗口", "帮助"]);

  const dockMenu = buildDockMenu(actions);
  const dockLabels = dockMenu
    .filter((item): item is Exclude<typeof item, { type: "separator" }> =>
      Boolean(item && "label" in item),
    )
    .map((item) => item.label);
  expect(dockLabels).toEqual(["显示 Kanon", "新建任务", "新建小记", "新建文档"]);
});

test("desktop lifecycle: close-to-tray hides window and quit guard blocks on active IME composition", async () => {
  await initWorkspaceStore({ path: null, forceReopen: true });
  try {
    const ws = requireWorkspace();
    const book = ws.createKnowledgeBase("生命周期测试");
    const doc = ws.createDocument(book.id, null, "草稿文档");
    const lock = ws.acquireEditorLock(1, doc.id);
    expect(lock.outcome).toBe("granted");

    // Non-system close hides the window to tray instead of quitting.
    let hidden = 0;
    let focused = 0;
    const fakeWindow = {
      hide: () => {
        hidden += 1;
      },
      focus: () => {
        focused += 1;
      },
    } as Parameters<typeof handleMainWindowClosePress>[1];
    handleMainWindowClosePress("closeButton", fakeWindow, () => ({ ok: true }));
    expect(hidden).toBe(1);

    // Clean editor allows quit flush.
    expect(evaluateQuitFlush().ok).toBe(true);

    // Active IME composition blocks quit flush and refocuses the window on system shutdown.
    ws.setEditorComposing(1, doc.id, false, true);
    const blocked = evaluateQuitFlush();
    expect(blocked.ok).toBe(false);
    let notice = "";
    handleMainWindowClosePress("system", fakeWindow, evaluateQuitFlush, (reason) => {
      notice = reason;
    });
    expect(focused).toBe(1);
    expect(notice.length).toBeGreaterThan(0);

    // Clearing composition unblocks quit flush.
    ws.setEditorComposing(1, doc.id, false, false);
    expect(evaluateQuitFlush().ok).toBe(true);
  } finally {
    disposeWorkspaceStore();
  }
});
