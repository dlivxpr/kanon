import { cleanup, keymap, platform, signal } from "nsh";

/** Canonical action identifiers for Kanon workbench and document shortcuts. */
export const OPEN_SEARCH = "workspace::OpenSearch";
export const OPEN_SETTINGS = "workspace::OpenSettings";
export const NEW_TAB = "workspace::NewTab";
export const REOPEN_TAB = "workspace::ReopenTab";
export const CLOSE_TAB = "workspace::CloseTab";
export const CYCLE_TAB = "workspace::CycleTab";
export const ACTIVATE_TAB = "workspace::ActivateTab";
export const TOGGLE_SIDEBAR = "workspace::ToggleSidebar";
export const TOGGLE_PANEL = "workspace::TogglePanel";
export const TOGGLE_READ_EDIT = "workspace::ToggleReadEdit";
export const DOCUMENT_FIND = "workspace::DocumentFind";
export const DOCUMENT_REPLACE = "workspace::DocumentReplace";
export const PUBLISH_QUICK_NOTE = "workspace::PublishQuickNote";

export type ShortcutActionId =
  | typeof OPEN_SEARCH
  | typeof OPEN_SETTINGS
  | typeof NEW_TAB
  | typeof REOPEN_TAB
  | typeof CLOSE_TAB
  | typeof CYCLE_TAB
  | typeof ACTIVATE_TAB
  | typeof TOGGLE_SIDEBAR
  | typeof TOGGLE_PANEL
  | typeof TOGGLE_READ_EDIT
  | typeof DOCUMENT_FIND
  | typeof DOCUMENT_REPLACE
  | typeof PUBLISH_QUICK_NOTE;

/** One binding entry in Kanon's single source of truth shortcut table. */
export interface ShortcutBinding {
  keystroke: string;
  action: ShortcutActionId;
  /** 1-based tab index for `workspace::ActivateTab`. */
  index?: number;
  /** Platform filter when binding differs between macOS/Apple and Windows/other. */
  platform?: "apple" | "other";
}

/** One row displayed in the Settings 快捷键 reference page (ticket #67). */
export interface ShortcutRow {
  title: string;
  actions: readonly ShortcutActionId[];
}

/** Global actions registered at the workbench root. View-scoped actions stay gated. */
export const GLOBAL_ACTIONS: readonly ShortcutActionId[] = [
  OPEN_SEARCH,
  OPEN_SETTINGS,
  NEW_TAB,
  REOPEN_TAB,
  CLOSE_TAB,
  CYCLE_TAB,
  ACTIVATE_TAB,
  TOGGLE_SIDEBAR,
  TOGGLE_PANEL,
];

/** Complete shortcut table powering runtime `keymap.bind`, macOS menus, and Settings. */
export const WORKBENCH_SHORTCUTS: readonly ShortcutBinding[] = [
  { keystroke: "mod+k", action: OPEN_SEARCH },
  { keystroke: "mod+j", action: OPEN_SEARCH },
  { keystroke: "mod+,", action: OPEN_SETTINGS },
  { keystroke: "mod+t", action: NEW_TAB },
  { keystroke: "mod+shift+t", action: REOPEN_TAB },
  { keystroke: "mod+w", action: CLOSE_TAB },
  { keystroke: "mod+tab", action: CYCLE_TAB },
  { keystroke: "mod+1", action: ACTIVATE_TAB, index: 1 },
  { keystroke: "mod+2", action: ACTIVATE_TAB, index: 2 },
  { keystroke: "mod+3", action: ACTIVATE_TAB, index: 3 },
  { keystroke: "mod+4", action: ACTIVATE_TAB, index: 4 },
  { keystroke: "mod+5", action: ACTIVATE_TAB, index: 5 },
  { keystroke: "mod+6", action: ACTIVATE_TAB, index: 6 },
  { keystroke: "mod+7", action: ACTIVATE_TAB, index: 7 },
  { keystroke: "mod+8", action: ACTIVATE_TAB, index: 8 },
  { keystroke: "mod+9", action: ACTIVATE_TAB, index: 9 },
  { keystroke: "mod+\\", action: TOGGLE_SIDEBAR },
  { keystroke: "mod+.", action: TOGGLE_PANEL },
  { keystroke: "mod+e", action: TOGGLE_READ_EDIT },
  { keystroke: "mod+f", action: DOCUMENT_FIND },
  { keystroke: "cmd+alt+f", action: DOCUMENT_REPLACE, platform: "apple" },
  { keystroke: "ctrl+h", action: DOCUMENT_REPLACE, platform: "other" },
  { keystroke: "mod+enter", action: PUBLISH_QUICK_NOTE },
];

/** Reference rows for Settings 快捷键 in display order. */
export const SHORTCUT_ROWS: readonly ShortcutRow[] = [
  { title: "打开全局搜索与命令面板", actions: [OPEN_SEARCH] },
  { title: "打开设置", actions: [OPEN_SETTINGS] },
  { title: "新建工作标签页", actions: [NEW_TAB] },
  { title: "恢复刚关闭的标签页", actions: [REOPEN_TAB] },
  { title: "关闭当前标签页", actions: [CLOSE_TAB] },
  { title: "切换到下一个工作标签页", actions: [CYCLE_TAB] },
  { title: "切换到对应标签页", actions: [ACTIVATE_TAB] },
  { title: "折叠或展开主导航", actions: [TOGGLE_SIDEBAR] },
  { title: "展开或收起上下文面板", actions: [TOGGLE_PANEL] },
  { title: "在文档页面切换阅读态与编辑态", actions: [TOGGLE_READ_EDIT] },
  { title: "在文档内查找", actions: [DOCUMENT_FIND] },
  { title: "在文档编辑态查找并替换", actions: [DOCUMENT_REPLACE] },
  { title: "用 / 打开块插入菜单，用 @ 提及对象", actions: [] },
  { title: "在小记输入框快速发布", actions: [PUBLISH_QUICK_NOTE] },
];

function isApplePlatform(): boolean {
  return platform.os === "macos" || platform.os === "ios";
}

/** Returns all active shortcut bindings for the target platform. */
export function bindingsForPlatform(apple = isApplePlatform()): ShortcutBinding[] {
  const tag = apple ? "apple" : "other";
  return WORKBENCH_SHORTCUTS.filter((entry) => !entry.platform || entry.platform === tag);
}

/** Returns every keystroke bound to `action` on the current/target platform. */
export function keystrokesForAction(
  action: ShortcutActionId,
  apple = isApplePlatform(),
): string[] {
  return bindingsForPlatform(apple)
    .filter((entry) => entry.action === action)
    .map((entry) => entry.keystroke);
}

/** Returns the primary shortcut string for menus (`MenuItem.shortcut`). */
export function primaryShortcut(
  action: ShortcutActionId,
  apple = isApplePlatform(),
): string | undefined {
  return keystrokesForAction(action, apple)[0];
}

/** Formats a keystroke string for display using NSH's platform conventions. */
export function formatShortcutLabel(keystroke: string): string {
  return keymap.label(keystroke);
}

/** Returns display labels for every keystroke bound to `action`. */
export function shortcutLabelsForAction(
  action: ShortcutActionId,
  apple = isApplePlatform(),
): string[] {
  return keystrokesForAction(action, apple).map((stroke) => formatShortcutLabel(stroke));
}

export interface ShortcutDispatch {
  (action: ShortcutActionId, binding: ShortcutBinding): void;
}

/**
 * Registers all global workbench shortcuts from `WORKBENCH_SHORTCUTS`.
 * Returns an unsubscribe function and cleans up automatically with the owner.
 */
export function registerWorkbenchShortcuts(dispatch: ShortcutDispatch): () => void {
  const stops: (() => void)[] = [];
  const allowed = new Set<ShortcutActionId>(GLOBAL_ACTIONS);
  for (const binding of bindingsForPlatform()) {
    if (!allowed.has(binding.action)) continue;
    const stop = keymap.bind(
      binding.keystroke,
      () => dispatch(binding.action, binding),
      { when: "always" },
    );
    stops.push(stop);
  }
  const dispose = () => {
    for (const stop of stops) stop();
    stops.length = 0;
  };
  cleanup(dispose);
  return dispose;
}

// Lightweight event bus letting macOS menus trigger view-scoped actions.
const viewActionSignal = signal<{ seq: number; action: ShortcutActionId } | null>(null);
const viewActionListeners = new Set<(action: ShortcutActionId) => void>();
let viewActionSeq = 0;

/** Subscribes to view-scoped shortcut actions (auto-unsubscribes on owner cleanup). */
export function onViewAction(listener: (action: ShortcutActionId) => void): () => void {
  viewActionListeners.add(listener);
  const dispose = () => {
    viewActionListeners.delete(listener);
  };
  cleanup(dispose);
  return dispose;
}

/** Dispatches a view-scoped shortcut action (e.g. from macOS application menu). */
export function dispatchViewAction(action: ShortcutActionId): void {
  viewActionSeq += 1;
  viewActionSignal.set({ seq: viewActionSeq, action });
  for (const listener of [...viewActionListeners]) {
    listener(action);
  }
}

/** Latest dispatched view-scoped action (tracked). */
export const latestViewAction = () => viewActionSignal();
