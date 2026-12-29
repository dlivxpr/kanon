import { KanonRuntime } from "kanon-native";
import { mount, Scroll, signal, Text, View } from "nsh";

import {
  activePanelScene,
  activeRoute,
  activeTab,
  activeTabIndex,
  allFavorites,
  applyAppearanceTokens,
  canBack,
  canForward,
  carryoverCount,
  closePanelDrawer,
  closeTab,
  closeTopModal,
  cycleTab,
  disposeWorkspaceStore,
  goBack,
  goForward,
  hydrateShellFromWorkspace,
  inboxCount,
  initWorkspaceStore,
  isSidebarDrawerOpen,
  isSidebarEffectivelyCollapsed,
  liveProjects,
  navigateActive,
  openCreate,
  openOrFocus,
  openTab,
  panelDrawerOpen,
  panelOpen,
  removeProjectRoutes,
  reopenLastTab,
  reorderTabRelative,
  requireWorkspace,
  resetShellState,
  routeTitle,
  searchOpen,
  selectTab,
  setAccentKey,
  setAppearanceMode,
  setDensityKey,
  setSearchOpen,
  setSettingsPage,
  setTabProjectDocument,
  setTabProjectSection,
  setTextSizeKey,
  settingsPage,
  sidebarCollapsed,
  tabs,
  togglePanel,
  togglePinTab,
  toggleSidebar,
  topModalOpen,
  workspaceClock,
  workspaceEditorRevision,
  workspaceId,
  workspaceInitCount,
  workspaceReady,
  workspaceRevision,
  workspaceStatus,
} from "../src/store";
import {
  Button,
  Chip,
  ChromeButton,
  confirmAction,
  ContextMenu,
  density,
  Dialog,
  DragPreviewCapsule,
  DrawerBackdrop,
  DrawerShell,
  EmptyState,
  Field,
  ICON_NAMES,
  Icon,
  InlineCheckbox,
  ListRow,
  Menu,
  MenuDangerItem,
  MenuItem,
  MenuSeparator,
  NavTab,
  NavTabs,
  OverdueBadge,
  Panel,
  PanelIconButton,
  Popover,
  SearchDialog,
  SectionHeading,
  SectionTab,
  SectionTabs,
  SegmentedControl,
  Select,
  Sheet,
  Submenu,
  Switch,
  TaskCircle,
  Textarea,
  TimeField,
  type CommandItem,
} from "../src/ui";

const pressCount = signal(0);
const lastAction = signal("none");
const fieldValue = signal("");
const fieldError = signal<string | null>(null);
const textareaValue = signal("");
const switchOn = signal(false);
const checkboxOn = signal(false);
const taskDone = signal(false);
const timeValue = signal<string | null>("09:30");
const selectValue = signal<string | null>("coral");
const segmentTrack = signal<"list" | "board">("list");
const segmentPill = signal<"all" | "high" | "done">("all");
const sectionChoice = signal<"overview" | "tasks" | "board">("overview");
const navChoice = signal<"general" | "appearance">("general");
const popoverOpen = signal(false);
const dialogOpen = signal(false);
const sheetOpen = signal(false);
const drawerOpen = signal(false);
const paletteQuery = signal("");
const alertResult = signal("pending");
const storeReport = signal("{}");
const viewportWidth = signal(1280);

const PALETTE_ITEMS: CommandItem[] = [
  { id: "cmd:new-task", label: "新建任务", group: "命令" },
  { id: "cmd:settings", label: "打开设置", group: "命令" },
];

const SELECT_ITEMS = [
  { value: "coral", title: "珊瑚红" },
  { value: "cobalt", title: "钴蓝" },
  { value: "green", title: "语雀绿" },
];

function record(label: string) {
  lastAction.set(label);
}

async function runWorkspaceTest() {
  const path = KanonRuntime.defaultWorkspacePath();
  await initWorkspaceStore({ path: path ?? null, fixedNow: "2026-11-20 09:00" });
  const firstId = workspaceId();
  // Calling init a second time must reuse the exact same instance & accessors.
  await initWorkspaceStore({ path: path ?? null, fixedNow: "2026-11-20 09:00" });
  const secondId = workspaceId();
  const ws = requireWorkspace();
  const revBefore = workspaceRevision();
  ws.createTask({ title: "商店测试任务" });
  ws.createTask({ title: "昨日结转", scheduledDate: "2026-11-19" });
  const project = ws.createProject("商店项目", "#3b82f6", "🚀");
  ws.setProjectFavorite(project.id, true);
  const book = ws.createKnowledgeBase("测试知识库");
  const doc = ws.createDocument(book.id, null, "测试文档");
  ws.acquireEditorLock(1, doc.id);
  ws.updateEditorDraft(1, doc.id, "测试文档", "新草稿");
  ws.advanceClock("2026-11-20 10:45");
  hydrateShellFromWorkspace();

  storeReport.set(
    JSON.stringify({
      ready: workspaceReady(),
      sameInstance: firstId === secondId,
      initCount: workspaceInitCount(),
      revBefore,
      hasPath: path !== null,
    }),
  );
}

function runTabStripTest() {
  resetShellState();
  openTab({ kind: "tasks" });
  openTab({ kind: "calendar" });
  const firstId = tabs()[0].id;
  const secondId = tabs()[1].id;
  const thirdId = tabs()[2].id;
  const initialActiveId = activeTab().id; // third

  // Pin refuses close.
  togglePinTab(firstId);
  const closedPinned = closeTab(firstId);
  togglePinTab(firstId);

  // Reorder preserves active identity (thirdId stays active).
  const moved = reorderTabRelative(firstId, secondId, true);
  const orderAfterReorder = tabs().map((t) => t.id);
  const activeAfterReorder = activeTab().id;

  // Back / forward per tab.
  navigateActive({ kind: "project", id: 7 });
  setTabProjectSection("documents");
  setTabProjectDocument(42);
  const backOk = goBack();
  const forwardOk = goForward();

  // Remove project routes replaces open project tab with tasks & strips history.
  removeProjectRoutes(7);
  const afterProjectRemoval = activeRoute().kind;

  // Close & reopen with 32-tab cap + liveness filter.
  for (let i = 1; i <= 35; i++) {
    openTab({ kind: "document", id: i });
    closeTab(activeTab().id);
  }
  const closedCount = tabs().length;
  const reopenedLive = reopenLastTab((r) => !(r.kind === "document" && r.id === 35));
  const reopenedRoute = activeRoute();

  // Focus-or-reuse with pinned tab.
  resetShellState();
  const rootId = activeTab().id;
  togglePinTab(rootId);
  openOrFocus({ kind: "settings" });
  const openedAfterPin = tabs().length;

  storeReport.set(
    JSON.stringify({
      initialActiveId,
      closedPinned,
      moved,
      orderAfterReorder,
      activeAfterReorder,
      backOk,
      forwardOk,
      afterProjectRemoval,
      closedCount,
      reopenedLive,
      reopenedRoute,
      openedAfterPin,
      canBackAfterReopen: canBack(),
      canForwardAfterReopen: canForward(),
      tabIndex: activeTabIndex(),
      scene: activePanelScene(),
    }),
  );
}

function runShellStateTest() {
  resetShellState();
  viewportWidth.set(660);
  toggleSidebar(660);
  const narrowSidebarDrawer = isSidebarDrawerOpen(660);
  const narrowSidebarCollapsed = isSidebarEffectivelyCollapsed(660);
  togglePanel(660);
  const narrowPanelDrawer = panelDrawerOpen();
  closePanelDrawer();
  openCreate("task");
  const modalOpen = topModalOpen();
  closeTopModal();
  setSettingsPage("appearance");
  const currentSettings = settingsPage();
  setAppearanceMode("dark", false);
  setAccentKey("cobalt", false);
  setDensityKey("compact", false);
  setTextSizeKey("large", false);
  cycleTab();
  selectTab(0);

  storeReport.set(
    JSON.stringify({
      narrowSidebarDrawer,
      narrowSidebarCollapsed,
      narrowPanelDrawer,
      panelDrawerAfterClose: panelDrawerOpen(),
      modalOpen,
      modalAfterClose: topModalOpen(),
      currentSettings,
      sidebarCollapsed: sidebarCollapsed(),
      panelOpen: panelOpen(),
      density: density(),
    }),
  );
}

function Harness() {
  const paletteFiltered = () =>
    PALETTE_ITEMS.filter((item) =>
      item.label.includes(paletteQuery().replace(/^>/, "").trim()),
    );

  return (
    <View testID="harness-root" class="flex-1 bg-background">
      <View testID="harness-topbar" class="flex-row items-center gap-2 border-b border-shell-border bg-shell-bg px-3 py-2">
        <ChromeButton icon="sidebar" label="切换侧栏" onPress={() => record("chrome-sidebar")} />
        <PanelIconButton icon="plus" label="添加项" onPress={() => record("panel-plus")} />
        <Button
          testID="btn-primary"
          variant="primary"
          label="主按钮"
          icon="plus"
          onPress={() => {
            pressCount.update((n) => n + 1);
            record("primary");
          }}
        />
        <Button testID="btn-positive" variant="positive" label="保存" onPress={() => record("positive")} />
        <Button testID="btn-soft" variant="soft" label="次要" onPress={() => record("soft")} />
        <Button testID="btn-ghost" variant="ghost" label="幽灵" onPress={() => record("ghost")} />
        <Button testID="btn-danger" variant="danger" label="危险" onPress={() => record("danger")} />
        <Button
          testID="btn-disabled"
          variant="soft"
          label="禁用"
          disabled={true}
          onPress={() => record("should-not-fire")}
        />
      </View>

      <Scroll class="flex-1">
        <View class="gap-4 p-4">
          <View class="flex-row flex-wrap items-center gap-2">
            <Text testID="press-count">{String(pressCount())}</Text>
            <Text testID="last-action">{lastAction()}</Text>
            <Text testID="alert-result">{alertResult()}</Text>
            <Text testID="select-value">{selectValue() ?? "none"}</Text>
            <Text testID="segment-track-val">{segmentTrack()}</Text>
            <Text testID="segment-pill-val">{segmentPill()}</Text>
            <Text testID="section-tab-val">{sectionChoice()}</Text>
            <Text testID="nav-tab-val">{navChoice()}</Text>
            <Text testID="switch-val">{String(switchOn())}</Text>
            <Text testID="checkbox-val">{String(checkboxOn())}</Text>
            <Text testID="task-done-val">{String(taskDone())}</Text>
            <Text testID="density-val">{density()}</Text>
            <Text testID="icon-count">{String(ICON_NAMES.length)}</Text>
            <Text testID="active-route-title">{routeTitle(activeRoute())}</Text>
            <Text testID="live-rev">{String(workspaceRevision())}</Text>
            <Text testID="live-editor-rev">{String(workspaceEditorRevision())}</Text>
            <Text testID="live-clock">{workspaceClock()?.now ?? "none"}</Text>
            <Text testID="live-inbox">{String(inboxCount())}</Text>
            <Text testID="live-carryover">{String(carryoverCount())}</Text>
            <Text testID="live-projects">{String(liveProjects().length)}</Text>
            <Text testID="live-favorites">{String(allFavorites().length)}</Text>
            <Text testID="live-tasks">{String(workspaceStatus()?.tasks ?? 0)}</Text>
            <Text testID="store-report">{storeReport()}</Text>
          </View>

          <Panel testID="controls-panel" class="gap-3 p-4">
            <SectionHeading label="表单与控件" />
            <Field
              label="任务名称"
              value={fieldValue()}
              error={fieldError()}
              help="请输入简短标题"
              onChange={(v) => {
                fieldValue.set(v);
                if (v.trim()) fieldError.set(null);
              }}
              onSubmit={() => {
                if (!fieldValue().trim()) fieldError.set("请输入名称。");
                else record(`submit:${fieldValue()}`);
              }}
            />
            <Textarea
              accessibilityLabel="备注"
              placeholder="输入备注"
              value={textareaValue()}
              onChange={({ value }) => textareaValue.set(value)}
            />
            <View class="flex-row items-center gap-4">
              <Switch label="启用提醒" checked={switchOn()} onChange={switchOn.set} />
              <InlineCheckbox label="清单项" checked={checkboxOn()} onChange={checkboxOn.set} />
              <TaskCircle
                testID="task-circle"
                checked={taskDone()}
                label="完成 示例任务"
                onToggle={() => taskDone.update((v) => !v)}
              />
              <TimeField label="提醒时间" value={timeValue()} onChange={timeValue.set} />
              <Select
                testID="accent-select"
                label="强调色"
                items={SELECT_ITEMS}
                value={selectValue()}
                onChange={selectValue.set}
              />
            </View>

            <View class="flex-row flex-wrap items-center gap-3">
              <SegmentedControl
                label="视图切换"
                kind="track"
                options={[
                  { value: "list", label: "列表" },
                  { value: "board", label: "看板" },
                ]}
                value={segmentTrack()}
                onChange={segmentTrack.set}
              />
              <SegmentedControl
                label="筛选标签"
                kind="pills"
                options={[
                  { value: "all", label: "全部" },
                  { value: "high", label: "高优先级" },
                  { value: "done", label: "已完成" },
                ]}
                value={segmentPill()}
                onChange={segmentPill.set}
              />
            </View>

            <SectionTabs label="项目视图">
              <SectionTab label="概览与里程碑" selected={sectionChoice() === "overview"} onPress={() => sectionChoice.set("overview")} />
              <SectionTab label="任务列表" selected={sectionChoice() === "tasks"} onPress={() => sectionChoice.set("tasks")} />
              <SectionTab label="看板" selected={sectionChoice() === "board"} onPress={() => sectionChoice.set("board")} />
            </SectionTabs>

            <NavTabs label="设置分类">
              <NavTab icon="settings" label="通用" selected={navChoice() === "general"} onPress={() => navChoice.set("general")} />
              <NavTab icon="sun" label="外观" selected={navChoice() === "appearance"} onPress={() => navChoice.set("appearance")} />
            </NavTabs>

            <View class="flex-row flex-wrap items-center gap-2">
              <Menu
                trigger={<Button variant="soft" label="操作菜单" />}
              >
                <MenuItem label="重命名" icon="note" onSelect={() => record("menu-rename")} />
                <Submenu label="移动" icon="folder">
                  <MenuItem label="移到今天" onSelect={() => record("submenu-today")} />
                </Submenu>
                <MenuSeparator />
                <MenuDangerItem label="移入回收站" icon="trash" onSelect={() => record("menu-trash")} />
              </Menu>

              <ContextMenu
                trigger={
                  <View testID="ctx-target" class="rounded-(--radius-row) bg-control-bg px-3 py-1.5">
                    <Text class="text-sm text-fg-primary">右键目标</Text>
                  </View>
                }
              >
                <MenuItem label="复制链接" onSelect={() => record("ctx-copy")} />
              </ContextMenu>

              <Popover
                open={popoverOpen()}
                onOpenChange={(e) => popoverOpen.set(e.open)}
                trigger={<Button variant="soft" label="打开浮层" onPress={() => popoverOpen.set(true)} />}
              >
                <View class="w-48 gap-2 p-2">
                  <Text class="text-sm text-popover-foreground">浮层内容</Text>
                </View>
              </Popover>

              <Button variant="soft" label="打开对话框" onPress={() => dialogOpen.set(true)} />
              <Button variant="soft" label="打开侧面板" onPress={() => sheetOpen.set(true)} />
              <Button variant="soft" label="打开搜索" onPress={() => setSearchOpen(true)} />
              <Button variant="soft" label="打开抽屉" onPress={() => drawerOpen.set(true)} />
              <Button
                variant="danger"
                label="触发确认框"
                onPress={async () => {
                  const ok = await confirmAction({
                    title: "删除测试项？",
                    description: "此操作无法撤销。",
                    confirmLabel: "删除",
                  });
                  alertResult.set(ok ? "confirmed" : "cancelled");
                }}
              />
            </View>

            <View class="flex-row flex-wrap items-center gap-2">
              <Chip label="设计" tone="info" />
              <OverdueBadge />
              <DragPreviewCapsule icon="tasks" label="拖拽示例" />
              <Button
                testID="btn-run-workspace"
                size="sm"
                label="测试工作区存储"
                onPress={() => void runWorkspaceTest()}
              />
              <Button testID="btn-dispose-workspace" size="sm" label="释放工作区" onPress={disposeWorkspaceStore} />
              <Button testID="btn-run-tabstrip" size="sm" label="测试标签栏" onPress={runTabStripTest} />
              <Button testID="btn-run-shell" size="sm" label="测试壳状态" onPress={runShellStateTest} />
              <Button
                testID="btn-theme-dark"
                size="sm"
                label="切换深色"
                onPress={() => applyAppearanceTokens({ scheme: "dark" })}
              />
              <Button
                testID="btn-theme-light"
                size="sm"
                label="切换浅色"
                onPress={() => applyAppearanceTokens({ scheme: "light" })}
              />
              <Button
                testID="btn-accent-cobalt"
                size="sm"
                label="切换钴蓝"
                onPress={() => applyAppearanceTokens({ accentKey: "cobalt" })}
              />
              <Button
                testID="btn-density-compact"
                size="sm"
                label="切换紧凑"
                onPress={() => applyAppearanceTokens({ densityKey: "compact" })}
              />
            </View>

            <ListRow testID="sample-row">
              <Icon name="tasks" size={16} color="accent-ink" />
              <Text class="text-sm text-fg-primary">示例任务行</Text>
            </ListRow>
            <EmptyState title="暂无内容" hint="点击新建开始" />

            <View testID="icon-gallery" class="flex-row flex-wrap gap-1">
              <Each of={ICON_NAMES} key={(n) => n}>
                {(name) => <Icon name={name()} size={16} testID={`icon-${name()}`} />}
              </Each>
            </View>
          </Panel>
        </View>
      </Scroll>

      <Dialog
        open={dialogOpen()}
        title="新建示例"
        description="这是一个对话框测试。"
        onOpenChange={dialogOpen.set}
        footer={
          <>
            <Button variant="soft" label="取消" onPress={() => dialogOpen.set(false)} />
            <Button variant="primary" label="确定" onPress={() => { record("dialog-ok"); dialogOpen.set(false); }} />
          </>
        }
      >
        <Text class="text-sm text-fg-body">对话框正文</Text>
      </Dialog>

      <Sheet open={sheetOpen()} title="辅助面板" side="right" onOpenChange={sheetOpen.set}>
        <View class="gap-2 p-4">
          <Text class="text-sm text-fg-primary">侧面板内容</Text>
        </View>
      </Sheet>

      <SearchDialog
        open={searchOpen()}
        items={paletteFiltered()}
        query={paletteQuery()}
        onQueryChange={paletteQuery.set}
        onSelect={(id) => {
          record(`palette:${id}`);
          setSearchOpen(false);
        }}
        onClose={() => {
          paletteQuery.set("");
          setSearchOpen(false);
        }}
      />

      <If when={drawerOpen()}>
        <DrawerShell escapeEnabled={true} onEscape={() => drawerOpen.set(false)} testID="sample-drawer">
          <View class="w-60 border-r border-border-subtle bg-panel-bg p-4">
            <Text class="text-sm text-fg-primary">抽屉内容</Text>
          </View>
          <DrawerBackdrop label="关闭抽屉" scrim={true} onPress={() => drawerOpen.set(false)} />
        </DrawerShell>
      </If>
    </View>
  );
}

mount(() => <Harness />);
