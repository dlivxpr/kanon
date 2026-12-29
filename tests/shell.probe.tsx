import { KanonWorkspace } from "kanon-native";
import { mount, signal, Text, View } from "nsh";

import {
  buildApplicationMenu,
  buildDockMenu,
  checkAndSendReminders,
  dueAtReminder,
  evaluateQuitFlush,
  handleMainWindowClosePress,
} from "../src/desktop";
import {
  bindingsForPlatform,
  GLOBAL_ACTIONS,
  SHORTCUT_ROWS,
  shortcutLabelsForAction,
} from "../src/shell/keymap";
import {
  disposeWorkspaceStore,
  initWorkspaceStore,
  requireWorkspace,
} from "../src/store";

interface ProbeResult {
  name: string;
  ok: boolean;
  detail?: Record<string, unknown>;
  error?: string;
}

const resultsSignal = signal<ProbeResult[]>([]);

function record(name: string, detail: Record<string, unknown>): void {
  resultsSignal.update((prev) => [...prev.filter((r) => r.name !== name), { name, ok: true, detail }]);
}

function recordError(name: string, err: unknown): void {
  resultsSignal.update((prev) => [
    ...prev.filter((r) => r.name !== name),
    { name, ok: false, error: String(err) },
  ]);
}

function assert(cond: unknown, message: string): asserts cond {
  if (!cond) throw new Error(message);
}

async function runDesktopMenusAndKeymap(): Promise<void> {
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
  const topLabels = appMenu.map((item) =>
    item && "label" in item ? item.label : "",
  );
  assert(
    JSON.stringify(topLabels) ===
      JSON.stringify(["Kanon", "文件", "编辑", "显示", "窗口", "帮助"]),
    `unexpected top menus: ${JSON.stringify(topLabels)}`,
  );

  const dockMenu = buildDockMenu(actions);
  const dockLabels = dockMenu
    .filter((item): item is Exclude<typeof item, { type: "separator" }> => Boolean(item && "label" in item))
    .map((item) => item.label);
  assert(
    JSON.stringify(dockLabels) ===
      JSON.stringify(["显示 Kanon", "新建任务", "新建小记", "新建文档"]),
    `unexpected dock menus: ${JSON.stringify(dockLabels)}`,
  );

  // Every action in SHORTCUT_ROWS must resolve to valid platform keystrokes.
  for (const row of SHORTCUT_ROWS) {
    for (const action of row.actions) {
      const macLabels = shortcutLabelsForAction(action, true);
      const winLabels = shortcutLabelsForAction(action, false);
      assert(macLabels.length > 0, `no macOS keystrokes for ${action}`);
      assert(winLabels.length > 0, `no Windows keystrokes for ${action}`);
    }
  }

  // View-scoped shortcuts must stay out of GLOBAL_ACTIONS.
  for (const viewOnly of [
    "workspace::ToggleReadEdit",
    "workspace::DocumentFind",
    "workspace::DocumentReplace",
    "workspace::PublishQuickNote",
  ]) {
    assert(
      !(GLOBAL_ACTIONS as readonly string[]).includes(viewOnly),
      `${viewOnly} should stay view-scoped`,
    );
  }

  const macBindings = bindingsForPlatform(true);
  assert(macBindings.length > 0, "expected macOS bindings");

  record("menus_and_keymap", {
    topMenus: topLabels.length,
    dockItems: dockLabels.length,
    shortcutRows: SHORTCUT_ROWS.length,
  });
}

async function runQuitGuardAndCloseToTray(): Promise<void> {
  await initWorkspaceStore({ forceReopen: true });
  const ws = requireWorkspace();
  const book = ws.createKnowledgeBase("测试知识库");
  const doc = ws.createDocument(book.id, null, "草稿文档");

  // 1. User close hides window instead of quitting.
  let hidden = 0;
  let focused = 0;
  const fakeWindow = {
    hide: () => {
      hidden += 1;
    },
    focus: () => {
      focused += 1;
    },
  } as unknown as Parameters<typeof handleMainWindowClosePress>[1];

  handleMainWindowClosePress("closeButton", fakeWindow);
  assert(hidden === 1, "expected closeButton to hide main window");

  // 2. Clean editor allows quit flush.
  const cleanFlush = evaluateQuitFlush();
  assert(cleanFlush.ok === true, "expected clean workspace to allow quit");

  // 3. Active IME composition blocks quit flush and refocuses window.
  ws.acquireEditorLock(1, doc.id);
  ws.updateEditorDraft(1, doc.id, "草稿文档", "未确认内容");
  ws.setEditorComposing(1, doc.id, false, true);

  const blockedFlush = evaluateQuitFlush();
  assert(blockedFlush.ok === false, "expected IME composition to block quit");
  handleMainWindowClosePress("system", fakeWindow);
  assert(focused >= 1, "expected blocked system quit to refocus window");

  // 4. Confirming IME lets flushAllEditors persist draft to SQLite.
  ws.setEditorComposing(1, doc.id, false, false);
  const flushed = evaluateQuitFlush();
  assert(flushed.ok === true, `expected flush to succeed, got ${flushed.reason}`);
  assert(
    ws.document(doc.id)?.body === "未确认内容",
    "expected flushed draft to persist in SQLite",
  );

  // 5. Conflicting draft blocks quit flush.
  ws.saveDocument(doc.id, "外部修改", "外部正文");
  ws.updateEditorDraft(1, doc.id, "本地冲突", "本地正文");
  const conflictFlush = evaluateQuitFlush();
  assert(conflictFlush.ok === false, "expected version conflict to block quit");

  ws.releaseEditorLock(1, doc.id);
  disposeWorkspaceStore();
  record("quit_guard", { hidden, focused, blockedReason: blockedFlush.reason });
}

async function runRemindersProbe(): Promise<void> {
  // Pure midnight + year rollover math check.
  const wrapped = dueAtReminder("2026-12-31", 23, 45, 30);
  assert(
    wrapped.date === "2027-01-01" && wrapped.time === "00:15",
    `expected 2027-01-01 00:15, got ${wrapped.date} ${wrapped.time}`,
  );

  await initWorkspaceStore({ forceReopen: true });
  const ws = requireWorkspace();
  ws.setPreference("daily_digest", "true");
  ws.setPreference("digest_time", "09:00");
  ws.setPreference("due_reminder", "15m");
  ws.createTask({
    title: "晨会",
    dueDate: "2026-11-20",
    dueTime: "09:15",
  });
  ws.createTask({
    title: "今天待办",
    scheduledDate: "2026-11-20",
  });

  // Check runs cleanly against the host permission state (headless returns unavailable/default/granted).
  const delivered = await checkAndSendReminders();
  disposeWorkspaceStore();

  // Also ensure opening a non-existent bad schema path uses typed error without crashing.
  let openErr: string | null = null;
  try {
    const tmp = KanonWorkspace.openInMemory("not-a-date");
    tmp.dispose();
  } catch (err) {
    openErr = String(err);
  }
  assert(openErr !== null, "expected invalid fixedNow to throw");

  record("reminders", { wrapped, delivered, openErr });
}

export function ShellProbe() {
  return (
    <View class="flex-1 gap-2 p-4">
      <View
        testID="btn-menus-keymap"
        onPress={() => {
          void runDesktopMenusAndKeymap().catch((err) => recordError("menus_and_keymap", err));
        }}
      >
        <Text>menus</Text>
      </View>
      <View
        testID="btn-quit-guard"
        onPress={() => {
          void runQuitGuardAndCloseToTray().catch((err) => recordError("quit_guard", err));
        }}
      >
        <Text>quit</Text>
      </View>
      <View
        testID="btn-reminders"
        onPress={() => {
          void runRemindersProbe().catch((err) => recordError("reminders", err));
        }}
      >
        <Text>reminders</Text>
      </View>
      <Text testID="probe-results">{JSON.stringify(resultsSignal())}</Text>
    </View>
  );
}

mount(ShellProbe);
