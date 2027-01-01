import { accentColor, colorScheme, computed, effect, View, windowSize } from "nsh";
import { FileDialog, isAvailable, type WindowRef } from "nsh/desktop";

import {
  installDesktopLifecycle,
  type NotificationPressHandlers,
  registerDesktopMenus,
  registerNotificationPressHandler,
  startReminderWatcher,
} from "../desktop";
import {
  activeRoute,
  activeTab,
  closePanelDrawer,
  closeSidebarDrawer,
  closeTab,
  cycleTab,
  goBack,
  goForward,
  isSidebarDrawerOpen,
  isSidebarEffectivelyCollapsed,
  openCreate,
  openOrFocus,
  openTab,
  PANEL_DRAWER_BREAKPOINT,
  PREF_ACCENT,
  PREF_APPEARANCE,
  PREF_DENSITY,
  PREF_TEXT_SIZE,
  PREF_UI_FONT,
  panelDrawerOpen,
  panelOpen,
  parseAppearanceMode,
  preference,
  reopenLastTab,
  requireWorkspace,
  SIDEBAR_DRAWER_BREAKPOINT,
  selectTab,
  setSearchOpen,
  setSettingsPage,
  syncAppearanceToRuntime,
  syncColorScheme,
  tabStrip,
  tabs,
  togglePanel,
  toggleSidebar,
  topModalOpen,
  workspaceInstance,
  workspacePreferencesRevision,
} from "../store";
import { Panel, parseDensityMode, Sheet, showAlertDialog } from "../ui";
import { ContextPanel } from "./context";
import { CreateDialogHost } from "./create";
import {
  ACTIVATE_TAB,
  CLOSE_TAB,
  CYCLE_TAB,
  NEW_TAB,
  OPEN_SEARCH,
  OPEN_SETTINGS,
  REOPEN_TAB,
  registerWorkbenchShortcuts,
  TOGGLE_PANEL,
  TOGGLE_SIDEBAR,
} from "./keymap";
import { RouteOutlet } from "./routes";
import { CommandPalette } from "./search";
import { Sidebar } from "./sidebar";
import { openTaskDetail, toggleTaskCircleWithSound } from "./task-row";
import { Topbar } from "./topbar";

function usePreferenceSync(): void {
  effect(() => {
    workspacePreferencesRevision();
    // Subscribe to OS accent and color scheme so live system changes re-derive WCAG AA tokens.
    accentColor();
    colorScheme();
    if (!workspaceInstance()) return;
    const accent = preference(PREF_ACCENT) ?? "coral";
    const uiFont = preference(PREF_UI_FONT) ?? "system";
    const densityKey = parseDensityMode(preference(PREF_DENSITY));
    const textSize = preference(PREF_TEXT_SIZE) ?? "standard";
    syncAppearanceToRuntime({
      accentKey: accent,
      uiFontKey: uiFont,
      densityKey,
      textSizeKey: textSize,
    });
  });

  // Sync external SQLite PREF_APPEARANCE changes (e.g., backup restore or external mutation)
  // off the reactive effect turn so NSH does not warn about writing colorScheme inside an effect.
  effect(() => {
    workspacePreferencesRevision();
    if (!workspaceInstance()) return;
    const scheme = parseAppearanceMode(preference(PREF_APPEARANCE));
    queueMicrotask(() => {
      if (!workspaceInstance()) return;
      if (parseAppearanceMode(preference(PREF_APPEARANCE)) === scheme) {
        syncColorScheme(scheme);
      }
    });
  });

  // Record document visits when the active tab displays a Document.
  effect(() => {
    const route = activeRoute();
    const ws = workspaceInstance();
    if (ws && route.kind === "document") {
      ws.recordDocumentVisit(route.id);
    }
  });
}

/** Builds notification press callbacks wired to the workbench window and stores. */
export function createNotificationPressHandlers(
  getWindow: () => WindowRef | null,
): NotificationPressHandlers {
  return {
    openToday: () => {
      getWindow()?.focus();
      openOrFocus({ kind: "today" });
    },
    openTask: (taskId) => {
      getWindow()?.focus();
      const existing = workspaceInstance()?.task(taskId);
      if (!existing || existing.task.trashedAt !== null) return;
      openTaskDetail(taskId);
    },
    completeTask: (taskId) => {
      const existing = workspaceInstance()?.task(taskId);
      if (!existing || existing.task.trashedAt !== null || existing.task.status === "done") {
        return;
      }
      toggleTaskCircleWithSound(taskId);
    },
  };
}

function useDesktopIntegrations(getWindow: () => WindowRef | null): void {
  const closeActive = () => {
    closeTab(activeTab().id);
  };

  registerWorkbenchShortcuts((action, binding) => {
    const width = windowSize().width;
    switch (action) {
      case OPEN_SEARCH:
        setSearchOpen(true);
        break;
      case OPEN_SETTINGS:
        openOrFocus({ kind: "settings" });
        break;
      case NEW_TAB:
        openTab({ kind: "start" });
        break;
      case REOPEN_TAB:
        reopenLastTab();
        break;
      case CLOSE_TAB:
        closeActive();
        break;
      case CYCLE_TAB:
        cycleTab();
        break;
      case ACTIVATE_TAB:
        if (binding.index && binding.index >= 1) {
          selectTab(binding.index - 1);
        }
        break;
      case TOGGLE_SIDEBAR:
        toggleSidebar(width);
        break;
      case TOGGLE_PANEL:
        togglePanel(width);
        break;
    }
  });

  let exportBusy = false;

  installDesktopLifecycle({
    getWindow,
    onQuitBlocked: (reason) => {
      void showAlertDialog({
        title: "暂时无法退出",
        description: reason,
        actions: [{ id: "ok", label: "知道了", role: "default" }],
      });
    },
  });

  registerDesktopMenus(
    {
      getWindow,
      openSettings: () => openOrFocus({ kind: "settings" }),
      openShortcuts: () => {
        setSettingsPage("shortcuts");
        openOrFocus({ kind: "settings" });
      },
      newTab: () => openTab({ kind: "start" }),
      reopenTab: () => reopenLastTab(),
      closeActiveTab: closeActive,
      openCreate: (mode) => openCreate(mode),
      openQuickNotes: () => openOrFocus({ kind: "quickNotes" }),
      exportBackup: () => {
        if (!isAvailable || exportBusy) return;
        exportBusy = true;
        void (async () => {
          try {
            const ws = workspaceInstance();
            if (!ws) return;
            const today = ws.clockSnapshot().today;
            const dest = await FileDialog.saveFile({
              title: "导出工作区备份",
              fileName: `kanon-${today}.sqlite3`,
              filters: [{ name: "SQLite 备份", extensions: ["sqlite3", "db"] }],
            });
            if (!dest) return;
            await requireWorkspace().exportBackup(dest);
            void showAlertDialog({
              title: "备份已导出",
              description: `已保存到 ${dest}`,
              actions: [{ id: "ok", label: "知道了", role: "default" }],
            });
          } catch (err) {
            const raw = String(err);
            const message =
              raw.includes("AlreadyExists") || raw.includes("File exists") || raw.includes("EEXIST")
                ? "文件已存在。请选择一个新文件名。"
                : "无法保存备份。请检查目标文件夹是否可写，然后重试。";
            void showAlertDialog({
              title: "导出备份失败",
              description: message,
              actions: [{ id: "ok", label: "知道了", role: "default" }],
            });
          } finally {
            exportBusy = false;
          }
        })();
      },
      openSearch: () => setSearchOpen(true),
      toggleSidebar: () => toggleSidebar(windowSize().width),
      togglePanel: () => togglePanel(windowSize().width),
      cycleTab: () => cycleTab(),
    },
    () => {
      const width = windowSize().width;
      return {
        isDocumentRoute: activeRoute().kind === "document",
        canCloseTab: !activeTab().pinned,
        canReopenTab: tabStrip().closed.length > 0,
        sidebarVisible:
          width < SIDEBAR_DRAWER_BREAKPOINT
            ? isSidebarDrawerOpen(width)
            : !isSidebarEffectivelyCollapsed(width),
        panelVisible: width < PANEL_DRAWER_BREAKPOINT ? panelDrawerOpen() : panelOpen(),
        canCycleTab: tabs().length > 1,
      };
    },
  );

  registerNotificationPressHandler(createNotificationPressHandlers(getWindow));

  startReminderWatcher();

  // Keep `tabs()` referenced so unused helper warning never triggers on refactor.
  void tabs;
}

/** Root responsive three-column TSX workbench shell. */
export function WorkbenchShell(props: { getWindow: () => WindowRef | null }) {
  usePreferenceSync();
  useDesktopIntegrations(props.getWindow);

  const isNarrowSidebar = () => windowSize().width < SIDEBAR_DRAWER_BREAKPOINT;
  const isNarrowPanel = () => windowSize().width < PANEL_DRAWER_BREAKPOINT;
  const sidebarDrawerVisible = () => isSidebarDrawerOpen(windowSize().width);
  const panelVisible = computed(() => (isNarrowPanel() ? panelDrawerOpen() : panelOpen()));

  const panelWidth = () => {
    const width = windowSize().width;
    if (width < PANEL_DRAWER_BREAKPOINT) return 300;
    if (width <= 1200) return 266;
    return Math.min(326, Math.max(292, width * 0.227));
  };

  return (
    <View
      testID="workbench-root"
      onAuxClick={(e) => {
        if (e.button === "back") goBack();
        else if (e.button === "forward") goForward();
      }}
      class="min-h-0 flex-1 flex-col bg-shell-bg text-shell-fg"
    >
      <Topbar />
      <View class="relative min-h-0 flex-1 flex-row gap-2 px-2 pb-2">
        <If when={!isNarrowSidebar()}>
          <Sidebar />
        </If>

        <Panel>
          <RouteOutlet tabId={activeTab().id} route={activeRoute()} />
        </Panel>

        <If when={!isNarrowPanel() && panelVisible()}>
          <View testID="context-pane" style={{ width: panelWidth() }} class="shrink-0">
            <ContextPanel />
          </View>
        </If>
      </View>

      <Sheet
        side="right"
        open={isNarrowPanel() && panelDrawerOpen()}
        title="上下文面板"
        autoFocus={false}
        scrim={false}
        closeOnEscape={!topModalOpen() && !sidebarDrawerVisible()}
        popupClass="w-[300px] border-0 bg-transparent p-2 shadow-none"
        onOpenChange={(open) => {
          if (!open) closePanelDrawer();
        }}
      >
        <View testID="context-pane" class="min-h-0 flex-1 shadow-lg">
          <ContextPanel />
        </View>
      </Sheet>

      <Sheet
        side="left"
        open={sidebarDrawerVisible()}
        title="主导航"
        autoFocus={false}
        scrim={false}
        closeOnEscape={!topModalOpen()}
        popupClass="w-[240px] bg-shell-bg"
        onOpenChange={(open) => {
          if (!open) closeSidebarDrawer();
        }}
      >
        <View class="min-h-0 flex-1 bg-shell-bg p-2">
          <Sidebar forceExpanded={true} />
        </View>
      </Sheet>

      <CommandPalette />
      <CreateDialogHost />
    </View>
  );
}
