import { effect, platform } from "nsh";
import { isAvailable, Menu, type MenuItem, type WindowRef } from "nsh/desktop";

import {
  CLOSE_TAB,
  CYCLE_TAB,
  DOCUMENT_FIND,
  DOCUMENT_REPLACE,
  dispatchViewAction,
  NEW_TAB,
  OPEN_SEARCH,
  OPEN_SETTINGS,
  primaryShortcut,
  REOPEN_TAB,
  TOGGLE_PANEL,
  TOGGLE_READ_EDIT,
  TOGGLE_SIDEBAR,
} from "../shell/keymap";
import type { CreateMode } from "../store/shell";

export interface DesktopMenuActions {
  getWindow: () => WindowRef | null;
  openSettings: () => void;
  openShortcuts: () => void;
  newTab: () => void;
  reopenTab: () => void;
  closeActiveTab: () => void;
  openCreate: (mode: CreateMode) => void;
  openQuickNotes: () => void;
  exportBackup: () => void;
  openSearch: () => void;
  toggleSidebar: () => void;
  togglePanel: () => void;
  cycleTab: () => void;
}

/** Reactive workbench flags mirrored onto the macOS application menu bar. */
export interface DesktopMenuState {
  isDocumentRoute: boolean;
  canCloseTab: boolean;
  canReopenTab: boolean;
  sidebarVisible: boolean;
  panelVisible: boolean;
  canCycleTab: boolean;
}

/** Builds the 6-menu macOS application bar spec wired to `src/shell/keymap.ts`. */
export function buildApplicationMenu(
  actions: DesktopMenuActions,
  state?: DesktopMenuState,
): MenuItem[] {
  const sc = (action: Parameters<typeof primaryShortcut>[0]) => primaryShortcut(action, true);
  return [
    {
      label: "Kanon",
      submenu: [
        { role: "about" },
        { type: "separator" },
        { label: "设置…", shortcut: sc(OPEN_SETTINGS), onSelect: actions.openSettings },
        { type: "separator" },
        { role: "hide" },
        { role: "hideOthers" },
        { role: "showAll" },
        { type: "separator" },
        { role: "quit" },
      ],
    },
    {
      label: "文件",
      submenu: [
        { label: "新建标签页", shortcut: sc(NEW_TAB), onSelect: actions.newTab },
        {
          label: "快速新建",
          submenu: [
            { label: "新建任务", onSelect: () => actions.openCreate("task") },
            { label: "新建文档", onSelect: () => actions.openCreate("document") },
            { label: "新建知识库", onSelect: () => actions.openCreate("book") },
            { label: "新建小记", onSelect: actions.openQuickNotes },
          ],
        },
        { type: "separator" },
        {
          label: "恢复刚关闭的标签页",
          shortcut: sc(REOPEN_TAB),
          disabled: state ? !state.canReopenTab : false,
          onSelect: actions.reopenTab,
        },
        {
          label: "关闭标签页",
          shortcut: sc(CLOSE_TAB),
          disabled: state ? !state.canCloseTab : false,
          onSelect: actions.closeActiveTab,
        },
        { type: "separator" },
        { label: "导出工作区备份…", onSelect: actions.exportBackup },
      ],
    },
    {
      label: "编辑",
      submenu: [
        { role: "undo" },
        { role: "redo" },
        { type: "separator" },
        { role: "cut" },
        { role: "copy" },
        { role: "paste" },
        { role: "selectAll" },
        { type: "separator" },
        {
          label: "查找…",
          shortcut: sc(DOCUMENT_FIND),
          disabled: state ? !state.isDocumentRoute : false,
          onSelect: () => dispatchViewAction(DOCUMENT_FIND),
        },
        {
          label: "查找并替换…",
          shortcut: sc(DOCUMENT_REPLACE),
          disabled: state ? !state.isDocumentRoute : false,
          onSelect: () => dispatchViewAction(DOCUMENT_REPLACE),
        },
      ],
    },
    {
      label: "显示",
      submenu: [
        { label: "全局搜索", shortcut: sc(OPEN_SEARCH), onSelect: actions.openSearch },
        { type: "separator" },
        {
          label: "折叠或展开主导航",
          shortcut: sc(TOGGLE_SIDEBAR),
          checked: state?.sidebarVisible,
          onSelect: actions.toggleSidebar,
        },
        {
          label: "展开或收起上下文面板",
          shortcut: sc(TOGGLE_PANEL),
          checked: state?.panelVisible,
          onSelect: actions.togglePanel,
        },
        {
          label: "切换阅读与编辑态",
          shortcut: sc(TOGGLE_READ_EDIT),
          disabled: state ? !state.isDocumentRoute : false,
          onSelect: () => dispatchViewAction(TOGGLE_READ_EDIT),
        },
      ],
    },
    {
      label: "窗口",
      submenu: [
        { role: "minimize" },
        { role: "zoom" },
        { role: "toggleFullScreen" },
        { type: "separator" },
        {
          label: "切换到下一个标签页",
          shortcut: sc(CYCLE_TAB),
          disabled: state ? !state.canCycleTab : false,
          onSelect: actions.cycleTab,
        },
        { type: "separator" },
        { role: "close" },
      ],
    },
    {
      label: "帮助",
      submenu: [{ label: "键盘快捷键", onSelect: actions.openShortcuts }],
    },
  ];
}

/** Builds the macOS Dock menu spec (focuses main window before executing). */
export function buildDockMenu(actions: DesktopMenuActions): MenuItem[] {
  const focusThen = (fn: () => void) => () => {
    actions.getWindow()?.focus();
    fn();
  };
  return [
    { label: "显示 Kanon", onSelect: () => actions.getWindow()?.focus() },
    { type: "separator" },
    { label: "新建任务", onSelect: focusThen(() => actions.openCreate("task")) },
    { label: "新建小记", onSelect: focusThen(actions.openQuickNotes) },
    { label: "新建文档", onSelect: focusThen(() => actions.openCreate("document")) },
  ];
}

/** Registers the macOS native application menu (reactively when `readState` is provided) and Dock menu (no-op off macOS). */
export function registerDesktopMenus(
  actions: DesktopMenuActions,
  readState?: () => DesktopMenuState,
): void {
  if (!isAvailable || platform.os !== "macos") {
    return;
  }
  Menu.setDockMenu(buildDockMenu(actions));
  effect(() => {
    Menu.setApplicationMenu(buildApplicationMenu(actions, readState?.()));
  });
}
