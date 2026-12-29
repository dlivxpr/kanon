import { computed, Scroll, signal, Text, View, windowSize } from "nsh";
import { titleBar } from "nsh/desktop";

import {
  activeRoute,
  activeTab,
  canBack,
  canForward,
  closeTab,
  goBack,
  goForward,
  inboxCount,
  openCreate,
  openTab,
  panelChoice,
  panelOpen,
  reorderTabRelative,
  routeIcon,
  routeTitle,
  selectedTaskId,
  selectTab,
  selectTask,
  setPanelChoice,
  setPanelOpen,
  setSearchOpen,
  tabs,
  togglePanel,
  togglePinTab,
  toggleSidebar,
  workspaceInstance,
  workspaceRevision,
  wouldReorderTabRelative,
  type ContextChoice,
  type Route,
  type Tab,
} from "../store";
import {
  BareButton,
  ChromeButton,
  DragPreviewCapsule,
  DURATION_INSTANT_CLASS,
  Hint,
  Icon,
  Menu,
  MenuItem,
} from "../ui";

interface TabDragPayload {
  kind: "kanon-tab";
  tabId: number;
}

type TabDropSide = "before" | "after";

interface TabDropTarget {
  tabId: number;
  side: TabDropSide;
}

function isTabDragPayload(value: unknown): value is TabDragPayload {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Record<string, unknown>;
  return candidate.kind === "kanon-tab" && typeof candidate.tabId === "number";
}

function resolveTabDropSide(
  draggedId: number,
  targetId: number,
  x: number,
  width: number,
): TabDropSide | null {
  if (draggedId === targetId) return null;
  const safeWidth = Math.max(width, 1);
  const ratio = x / safeWidth;
  let side: TabDropSide;
  if (Math.abs(ratio - 0.5) < 1e-4) {
    const list = tabs();
    const from = list.findIndex((t) => t.id === draggedId);
    const to = list.findIndex((t) => t.id === targetId);
    side = from >= 0 && to >= 0 && from < to ? "after" : "before";
  } else {
    side = ratio < 0.5 ? "before" : "after";
  }
  return wouldReorderTabRelative(draggedId, targetId, side === "after") ? side : null;
}

/** Resolves live entity titles for parameterized tab routes (matching Rust `Store::route_title`). */
function resolvedRouteTitle(route: Route): string {
  workspaceRevision();
  const ws = workspaceInstance();
  if (ws) {
    switch (route.kind) {
      case "book":
        return ws.knowledgeBase(route.id)?.name ?? routeTitle(route);
      case "document":
        return ws.document(route.id)?.title ?? routeTitle(route);
      case "project":
        return ws.project(route.id)?.name ?? routeTitle(route);
      case "tag":
        return ws.tagName(route.id) ?? routeTitle(route);
      default:
        break;
    }
  }
  return routeTitle(route);
}

function TabChip(props: {
  tab: Tab;
  isActive: boolean;
  draggingTabId: number | null;
  dropSide: TabDropSide | null;
  onDragEnterTab: (draggedId: number) => void;
  onDragOverTab: (draggedId: number, x: number, width: number) => void;
  onDragLeaveTab: () => void;
  onDropTab: (draggedId: number, x: number, width: number) => void;
  onActivate: () => void;
}) {
  const title = () => resolvedRouteTitle(props.tab.current);
  const iconName = () => routeIcon(props.tab.current);
  const payload = (): TabDragPayload => ({ kind: "kanon-tab", tabId: props.tab.id });

  return (
    <View
      testID={`tab-chip-${props.tab.id}`}
      desktop={{ windowDrag: false }}
      dragValue={payload()}
      dragPreview={<DragPreviewCapsule icon={iconName()} label={title()} />}
      canDrop={isTabDragPayload}
      onDragEnter={(e) => {
        if (isTabDragPayload(e.value)) props.onDragEnterTab(e.value.tabId);
      }}
      onDragOver={(e) => {
        if (isTabDragPayload(e.value)) props.onDragOverTab(e.value.tabId, e.x, e.width);
      }}
      onDragLeave={() => props.onDragLeaveTab()}
      onDrop={(e) => {
        if (isTabDragPayload(e.value)) props.onDropTab(e.value.tabId, e.x, e.width);
      }}
      onAuxClick={(e) => {
        if (e.button === "middle") closeTab(props.tab.id);
      }}
      style={{ opacity: props.draggingTabId === props.tab.id ? 0.4 : 1 }}
      class={`relative h-8 shrink-0 flex-row items-center gap-0.5 rounded-(--radius-row) px-1 transition-colors ${DURATION_INSTANT_CLASS} ease-out ${
        props.isActive ? "bg-shell-surface-active" : "bg-transparent"
      }`}
    >
      <ChromeButton
        icon="pin"
        label="固定标签页"
        compact={true}
        selected={props.tab.pinned}
        onPress={() => togglePinTab(props.tab.id)}
      />
      <ChromeButton
        icon={iconName()}
        label={`标签页 ${title()}`}
        compact={false}
        selected={props.isActive}
        class="h-7"
        onPress={props.onActivate}
      />
      <ChromeButton
        icon="close"
        label="关闭标签页"
        compact={true}
        disabled={props.tab.pinned}
        onPress={() => closeTab(props.tab.id)}
      />
      <If when={props.dropSide === "before"}>
        <View
          testID="tab-drop-before"
          style={{ pointerEvents: "none" }}
          class="absolute top-1 bottom-1 left-0 w-0.5 rounded-full bg-accent-ink"
        />
      </If>
      <If when={props.dropSide === "after"}>
        <View
          testID="tab-drop-after"
          style={{ pointerEvents: "none" }}
          class="absolute top-1 right-0 bottom-1 w-0.5 rounded-full bg-accent-ink"
        />
      </If>
    </View>
  );
}

function TabStrip() {
  const draggingId = signal<number | null>(null);
  const dropTarget = signal<TabDropTarget | null>(null);
  let dragSeq = 0;

  const markEnter = (id: number) => {
    dragSeq += 1;
    draggingId.set(id);
  };

  const clearDrag = () => {
    dragSeq += 1;
    draggingId.set(null);
    dropTarget.set(null);
  };

  const scheduleLeaveClear = () => {
    const seq = dragSeq;
    queueMicrotask(() => {
      if (dragSeq === seq) {
        draggingId.set(null);
      }
    });
  };

  const stripWidth = computed(() => 8 + 92 * tabs().length);

  return (
    <View class="h-9.5 min-w-0 shrink flex-row items-center gap-1 border-l border-shell-border pl-1">
      <Scroll
        testID="tab-strip"
        horizontal={true}
        scrollbar={false}
        fadingEdgeLength={{ start: 12, end: 12 }}
        desktop={{ windowDrag: false }}
        style={{ width: stripWidth() }}
        class="h-full min-w-0 shrink"
        canDrop={isTabDragPayload}
        onDragEnter={(e) => {
          if (isTabDragPayload(e.value)) {
            markEnter(e.value.tabId);
            dropTarget.set(null);
          }
        }}
        onDragLeave={() => scheduleLeaveClear()}
        onDrop={() => clearDrag()}
      >
        <View
          role="tablist"
          accessibilityLabel="工作区标签页"
          class="h-full flex-row items-center gap-1 px-1"
        >
          <Each of={tabs()} key={(tab) => tab.id}>
            {(tab) => {
              const isActive = () => activeTab().id === tab().id;
              const dropSide = () => {
                const target = dropTarget();
                return target && target.tabId === tab().id ? target.side : null;
              };
              return (
                <TabChip
                  tab={tab()}
                  isActive={isActive()}
                  draggingTabId={draggingId()}
                  dropSide={dropSide()}
                  onDragEnterTab={markEnter}
                  onDragOverTab={(draggedId, x, width) => {
                    markEnter(draggedId);
                    const side = resolveTabDropSide(draggedId, tab().id, x, width);
                    dropTarget.set(side ? { tabId: tab().id, side } : null);
                  }}
                  onDragLeaveTab={() => {
                    if (dropTarget()?.tabId === tab().id) {
                      dropTarget.set(null);
                    }
                    scheduleLeaveClear();
                  }}
                  onDropTab={(draggedId, x, width) => {
                    const side = resolveTabDropSide(draggedId, tab().id, x, width);
                    if (side) {
                      reorderTabRelative(draggedId, tab().id, side === "after");
                    }
                    clearDrag();
                  }}
                  onActivate={() => {
                    const idx = tabs().findIndex((item) => item.id === tab().id);
                    if (idx >= 0) selectTab(idx);
                  }}
                />
              );
            }}
          </Each>
        </View>
      </Scroll>
      <ChromeButton
        icon="plus"
        label="新建标签页"
        onPress={() => openTab({ kind: "start" })}
      />
    </View>
  );
}

function InboxBadge() {
  const count = () => inboxCount();
  const isDocRoute = () => activeRoute().kind === "document";
  const selected = () =>
    panelOpen() &&
    selectedTaskId() === null &&
    (panelChoice() === "inbox" || (panelChoice() === "auto" && !isDocRoute()));

  return (
    <View class="relative">
      <ChromeButton
        testID="inbox-badge"
        icon="inbox"
        label={`收件箱 ${count()} 项任务`}
        selected={selected()}
        onPress={() => {
          setPanelChoice("inbox");
          selectTask(null);
          if (!panelOpen()) setPanelOpen(true);
        }}
      />
      <If when={count() > 0}>
        <View
          style={{ pointerEvents: "none" }}
          class="absolute top-1 right-1 size-1.5 rounded-full bg-accent-ink"
        />
      </If>
    </View>
  );
}

function PanelModes() {
  const isDocument = () => activeRoute().kind === "document";
  const isNarrow = () => windowSize().width <= 700;

  const choose = (choice: ContextChoice) => {
    setPanelChoice(choice);
    selectTask(null);
    if (!panelOpen()) setPanelOpen(true);
  };

  const isSelected = (choice: ContextChoice) =>
    panelChoice() === choice && panelOpen() && selectedTaskId() === null;

  return (
    <View class="flex-row items-center gap-1">
      <If when={!isNarrow() && isDocument()}>
        <View class="flex-row gap-1">
          <ChromeButton
            icon="outline"
            label="大纲"
            selected={isSelected("outline")}
            class={isSelected("outline") ? "bg-accent-soft" : ""}
            onPress={() => choose("outline")}
          />
          <ChromeButton
            icon="links"
            label="关联与反链"
            selected={isSelected("links")}
            class={isSelected("links") ? "bg-accent-soft" : ""}
            onPress={() => choose("links")}
          />
        </View>
      </If>
      <If when={!isNarrow() && !isDocument()}>
        <ChromeButton
          icon="calendar"
          label="迷你日历"
          selected={isSelected("calendar")}
          class={isSelected("calendar") ? "bg-accent-soft" : ""}
          onPress={() => choose("calendar")}
        />
      </If>
      <If when={isNarrow()}>
        <Menu
          trigger={
            <BareButton
              accessibilityLabel="选择面板模式"
              hasPopup={true}
              class="size-8 items-center justify-center rounded-(--radius-row) hover:bg-shell-surface focus-visible:outline-2 focus-visible:outline-accent-ink"
            >
              <Icon name="outline" size={16} color="shell-muted" />
            </BareButton>
          }
        >
          <If when={isDocument()}>
            <MenuItem label="大纲" onSelect={() => choose("outline")} />
            <MenuItem label="关联与反链" onSelect={() => choose("links")} />
          </If>
          <If when={!isDocument()}>
            <MenuItem label="迷你日历" onSelect={() => choose("calendar")} />
          </If>
        </Menu>
      </If>
    </View>
  );
}

/** Custom themed desktop top chrome with multi-tab DnD reordering and panel toggles. */
export function Topbar() {
  const height = () => Math.max(56, titleBar().height);
  const padLeft = () => titleBar().left + 8;
  const padRight = () => titleBar().right + 8;

  return (
    <View
      testID="window-topbar"
      desktop={{ windowDrag: true }}
      style={{
        height: height(),
        paddingLeft: padLeft(),
        paddingRight: padRight(),
      }}
      class="shrink-0 flex-row items-center gap-1 bg-shell-bg"
    >
      <ChromeButton
        icon="sidebar"
        label="切换侧栏"
        onPress={() => toggleSidebar(windowSize().width)}
      />
      <ChromeButton
        icon="back"
        label="后退"
        disabled={!canBack()}
        onPress={() => goBack()}
      />
      <ChromeButton
        icon="forward"
        label="前进"
        disabled={!canForward()}
        onPress={() => goForward()}
      />
      <View
        accessibilityLabel="本地工作区"
        tooltip={<Hint label="本地工作区" />}
        class="size-7 shrink-0 items-center justify-center"
      >
        <Icon name="local" size={15} color="shell-muted" />
      </View>
      <TabStrip />
      <View desktop={{ windowDrag: true }} class="h-full min-w-7 flex-1" />
      <ChromeButton
        icon="search"
        label="全局搜索"
        onPress={() => setSearchOpen(true)}
      />
      <ChromeButton
        icon="plus"
        label="快速新建"
        onPress={() => openCreate("menu")}
      />
      <InboxBadge />
      <PanelModes />
      <ChromeButton
        icon="panel"
        label="切换上下文面板"
        selected={panelOpen()}
        onPress={() => togglePanel(windowSize().width)}
      />
    </View>
  );
}
