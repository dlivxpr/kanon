import { expect, test } from "nsh/test";

import { disposeWorkspaceStore, initWorkspaceStore, requireWorkspace } from "../store";
import { evaluateQuitFlush, handleMainWindowClosePress } from "./lifecycle";
import { buildApplicationMenu, buildDockMenu, type DesktopMenuState } from "./menus";

function submenuOf(items: ReturnType<typeof buildApplicationMenu>, title: string) {
  const top = items.find((item): item is Extract<(typeof items)[number], { submenu?: unknown }> =>
    Boolean(item && "label" in item && item.label === title),
  );
  return (top?.submenu ?? []) as ReturnType<typeof buildApplicationMenu>;
}

function menuItemByLabel(items: ReturnType<typeof buildApplicationMenu>, label: string) {
  return items.find((item): item is Extract<(typeof items)[number], { label?: string }> =>
    Boolean(item && "label" in item && item.label === label),
  );
}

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

test("desktop menus: dynamic state toggles view-, tab-, and panel-scoped items", () => {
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

  const nonDocPinned: DesktopMenuState = {
    isDocumentRoute: false,
    canCloseTab: false,
    canReopenTab: false,
    sidebarVisible: false,
    panelVisible: false,
    canCycleTab: false,
  };
  const m1 = buildApplicationMenu(actions, nonDocPinned);
  expect(menuItemByLabel(submenuOf(m1, "文件"), "关闭标签页")?.disabled).toBe(true);
  expect(menuItemByLabel(submenuOf(m1, "文件"), "恢复刚关闭的标签页")?.disabled).toBe(true);
  expect(menuItemByLabel(submenuOf(m1, "编辑"), "查找…")?.disabled).toBe(true);
  expect(menuItemByLabel(submenuOf(m1, "编辑"), "查找并替换…")?.disabled).toBe(true);
  expect(menuItemByLabel(submenuOf(m1, "显示"), "切换阅读与编辑态")?.disabled).toBe(true);
  expect(menuItemByLabel(submenuOf(m1, "显示"), "折叠或展开主导航")?.checked).toBe(false);
  expect(menuItemByLabel(submenuOf(m1, "显示"), "展开或收起上下文面板")?.checked).toBe(false);
  expect(menuItemByLabel(submenuOf(m1, "窗口"), "切换到下一个标签页")?.disabled).toBe(true);

  const docOpen: DesktopMenuState = {
    isDocumentRoute: true,
    canCloseTab: true,
    canReopenTab: true,
    sidebarVisible: true,
    panelVisible: true,
    canCycleTab: true,
  };
  const m2 = buildApplicationMenu(actions, docOpen);
  expect(menuItemByLabel(submenuOf(m2, "文件"), "关闭标签页")?.disabled).toBe(false);
  expect(menuItemByLabel(submenuOf(m2, "文件"), "恢复刚关闭的标签页")?.disabled).toBe(false);
  expect(menuItemByLabel(submenuOf(m2, "编辑"), "查找…")?.disabled).toBe(false);
  expect(menuItemByLabel(submenuOf(m2, "编辑"), "查找并替换…")?.disabled).toBe(false);
  expect(menuItemByLabel(submenuOf(m2, "显示"), "切换阅读与编辑态")?.disabled).toBe(false);
  expect(menuItemByLabel(submenuOf(m2, "显示"), "折叠或展开主导航")?.checked).toBe(true);
  expect(menuItemByLabel(submenuOf(m2, "显示"), "展开或收起上下文面板")?.checked).toBe(true);
  expect(menuItemByLabel(submenuOf(m2, "窗口"), "切换到下一个标签页")?.disabled).toBe(false);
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
