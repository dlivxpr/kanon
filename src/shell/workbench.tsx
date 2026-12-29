import { accentColor, colorScheme, computed, effect, View, windowSize } from "nsh";
import { FileDialog, type WindowRef } from "nsh/desktop";

import { installDesktopLifecycle, registerDesktopMenus, startReminderWatcher } from "../desktop";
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
  openCreate,
  openOrFocus,
  openTab,
  panelDrawerOpen,
  panelOpen,
  PREF_ACCENT,
  PREF_APPEARANCE,
  PREF_DENSITY,
  PREF_TEXT_SIZE,
  PREF_UI_FONT,
  preference,
  reopenLastTab,
  requireWorkspace,
  selectTab,
  setSearchOpen,
  setSettingsPage,
  SIDEBAR_DRAWER_BREAKPOINT,
  PANEL_DRAWER_BREAKPOINT,
  syncAppearanceToRuntime,
  tabs,
  togglePanel,
  toggleSidebar,
  topModalOpen,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import { DrawerBackdrop, DrawerShell, Panel, parseDensityMode, showAlertDialog } from "../ui";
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
  TOGGLE_PANEL,
  TOGGLE_SIDEBAR,
  registerWorkbenchShortcuts,
} from "./keymap";
import { RouteOutlet } from "./routes";
import { CommandPalette } from "./search";
import { Sidebar } from "./sidebar";
import { Topbar } from "./topbar";

function usePreferenceSync(): void {
  effect(() => {
    workspaceRevision();
    // Subscribe to OS accent and color scheme so live system changes re-derive WCAG AA tokens.
    accentColor();
    colorScheme();
    if (!workspaceInstance()) return;
    const rawScheme = preference(PREF_APPEARANCE);
    const scheme = rawScheme === "light" || rawScheme === "dark" ? rawScheme : "system";
    const accent = preference(PREF_ACCENT) ?? "coral";
    const uiFont = preference(PREF_UI_FONT) ?? "system";
    const densityKey = parseDensityMode(preference(PREF_DENSITY));
    const textSize = preference(PREF_TEXT_SIZE) ?? "standard";
    syncAppearanceToRuntime({
      scheme,
      accentKey: accent,
      uiFontKey: uiFont,
      densityKey,
      textSizeKey: textSize,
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

  registerDesktopMenus({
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
      if (exportBusy) return;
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
  });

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
  const panelVisible = computed(() =>
    isNarrowPanel() ? panelDrawerOpen() : panelOpen(),
  );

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

        <If when={isNarrowPanel() && panelVisible()}>
          <DrawerShell
            escapeEnabled={!topModalOpen() && !sidebarDrawerVisible()}
            onEscape={closePanelDrawer}
            class="z-10 pr-77"
          >
            <DrawerBackdrop
              label="关闭上下文面板"
              scrim={false}
              onPress={closePanelDrawer}
            />
          </DrawerShell>
        </If>

        <If when={panelVisible()}>
          <View
            testID="context-pane"
            style={{ width: panelWidth() }}
            class={`shrink-0 ${
              isNarrowPanel() ? "absolute top-0 right-2 bottom-2 z-20 shadow-lg" : ""
            }`}
          >
            <ContextPanel />
          </View>
        </If>

        <If when={sidebarDrawerVisible()}>
          <DrawerShell
            escapeEnabled={!topModalOpen()}
            onEscape={closeSidebarDrawer}
            class="z-30"
          >
            <View class="bg-shell-bg shadow-lg">
              <Sidebar forceExpanded={true} />
            </View>
            <DrawerBackdrop
              label="关闭主导航"
              scrim={false}
              onPress={closeSidebarDrawer}
            />
          </DrawerShell>
        </If>
      </View>

      <CommandPalette />
      <CreateDialogHost />
    </View>
  );
}
