import type { IconName } from "../ui/icons";

/** Every destination a workbench tab can show (mirrors `ext/kanon-native/src/shell/tabs.rs`). */
export type Route =
  | { kind: "start" }
  | { kind: "today" }
  | { kind: "upcoming" }
  | { kind: "tasks" }
  | { kind: "calendar" }
  | { kind: "quickNotes" }
  | { kind: "quickNote"; id: number }
  | { kind: "favorites" }
  | { kind: "tags" }
  | { kind: "tag"; id: number }
  | { kind: "knowledgeBases" }
  | { kind: "book"; id: number }
  | { kind: "document"; id: number }
  | { kind: "project"; id: number }
  | { kind: "projectEditor"; id: number | null }
  | { kind: "trash" }
  | { kind: "settings" };

/** Project sub-view remembered per work tab. */
export type ProjectSection = "overview" | "tasks" | "board" | "documents";

export const MAX_CLOSED_TABS = 32;

export function projectSectionLabel(section: ProjectSection): string {
  switch (section) {
    case "overview":
      return "概览与里程碑";
    case "tasks":
      return "任务列表";
    case "board":
      return "看板";
    case "documents":
      return "关联文档";
  }
}

export function routeEquals(a: Route, b: Route): boolean {
  if (a.kind !== b.kind) return false;
  switch (a.kind) {
    case "quickNote":
    case "tag":
    case "book":
    case "document":
    case "project":
      return a.id === (b as { id: number }).id;
    case "projectEditor":
      return a.id === (b as { id: number | null }).id;
    default:
      return true;
  }
}

export function routeProjectId(route: Route): number | null {
  if (route.kind === "project") return route.id;
  if (route.kind === "projectEditor" && route.id !== null) return route.id;
  return null;
}

export function routeTitle(route: Route): string {
  switch (route.kind) {
    case "start":
      return "开始";
    case "today":
      return "今天";
    case "upcoming":
      return "即将到来";
    case "tasks":
      return "待办";
    case "calendar":
      return "日历";
    case "quickNotes":
    case "quickNote":
      return "小记";
    case "favorites":
      return "收藏";
    case "tags":
    case "tag":
      return "标签";
    case "knowledgeBases":
    case "book":
      return "知识库";
    case "document":
      return "文档";
    case "project":
    case "projectEditor":
      return "项目";
    case "trash":
      return "回收站";
    case "settings":
      return "设置";
  }
}

export function routeIcon(route: Route): IconName {
  switch (route.kind) {
    case "start":
      return "start";
    case "today":
      return "sun";
    case "upcoming":
      return "clock";
    case "tasks":
      return "tasks";
    case "calendar":
      return "calendar";
    case "quickNotes":
    case "quickNote":
      return "note";
    case "favorites":
      return "star";
    case "tags":
    case "tag":
      return "tag";
    case "knowledgeBases":
      return "books";
    case "book":
      return "book";
    case "document":
      return "document";
    case "project":
    case "projectEditor":
      return "project";
    case "trash":
      return "trash";
    case "settings":
      return "settings";
  }
}

/** Context-panel scene index matching Rust `panel_scene`. */
export function panelScene(route: Route): 0 | 1 | 2 {
  switch (route.kind) {
    case "knowledgeBases":
    case "book":
    case "document":
      return 1;
    case "quickNotes":
    case "quickNote":
    case "trash":
    case "settings":
    case "projectEditor":
      return 2;
    default:
      return 0;
  }
}

/** One workbench tab with independent history, pin state, and per-tab view state. */
export interface Tab {
  id: number;
  current: Route;
  past: Route[];
  future: Route[];
  pinned: boolean;
  selectedDate: string;
  catalogHidden: boolean;
  projectSection: ProjectSection;
  projectDoc: number | null;
}

/** Immutable state container for the multi-tab strip. */
export interface TabStripState {
  tabs: Tab[];
  active: number;
  nextId: number;
  closed: Tab[];
}

export function makeTab(id: number, route: Route, today: string): Tab {
  return {
    id,
    current: route,
    past: [],
    future: [],
    pinned: false,
    selectedDate: today,
    catalogHidden: false,
    projectSection: "overview",
    projectDoc: null,
  };
}

export function createTabStrip(initial: Route, today: string): TabStripState {
  return {
    tabs: [makeTab(1, initial, today)],
    active: 0,
    nextId: 2,
    closed: [],
  };
}

export function activeTabOf(state: TabStripState): Tab {
  return state.tabs[state.active];
}

export function tabCanBack(tab: Tab): boolean {
  return tab.past.length > 0;
}

export function tabCanForward(tab: Tab): boolean {
  return tab.future.length > 0;
}

function replaceTabAt(tabs: Tab[], index: number, next: Tab): Tab[] {
  const copy = tabs.slice();
  copy[index] = next;
  return copy;
}

export function openTab(state: TabStripState, route: Route, today: string): TabStripState {
  const tab = makeTab(state.nextId, route, today);
  const tabs = [...state.tabs, tab];
  return {
    ...state,
    tabs,
    active: tabs.length - 1,
    nextId: state.nextId + 1,
  };
}

export function navigateActive(state: TabStripState, route: Route): TabStripState {
  const current = state.tabs[state.active];
  if (routeEquals(current.current, route)) {
    return state;
  }
  const next: Tab = {
    ...current,
    past: [...current.past, current.current],
    current: route,
    future: [],
    projectSection: "overview",
    projectDoc: null,
  };
  return {
    ...state,
    tabs: replaceTabAt(state.tabs, state.active, next),
  };
}

/** Focus existing tab showing `route`, else reuse unpinned active tab, else open new tab. */
export function openOrFocus(state: TabStripState, route: Route, today: string): TabStripState {
  const existing = state.tabs.findIndex((tab) => routeEquals(tab.current, route));
  if (existing >= 0) {
    return existing === state.active ? state : { ...state, active: existing };
  }
  if (state.tabs[state.active].pinned) {
    return openTab(state, route, today);
  }
  return navigateActive(state, route);
}

/** Closes unpinned tab `id`; remembers last 32 closed tabs; never leaves strip empty. */
export function closeTab(
  state: TabStripState,
  id: number,
): { state: TabStripState; closed: boolean } {
  const index = state.tabs.findIndex((tab) => tab.id === id);
  if (index < 0 || state.tabs[index].pinned) {
    return { state, closed: false };
  }
  const removed = state.tabs[index];
  const nextClosed = [...state.closed, removed];
  if (nextClosed.length > MAX_CLOSED_TABS) {
    nextClosed.shift();
  }
  const remaining = state.tabs.filter((_, i) => i !== index);
  if (remaining.length === 0) {
    return {
      state: {
        tabs: [makeTab(state.nextId, { kind: "start" }, removed.selectedDate)],
        active: 0,
        nextId: state.nextId + 1,
        closed: nextClosed,
      },
      closed: true,
    };
  }
  let nextActive = state.active;
  if (nextActive >= remaining.length) {
    nextActive = remaining.length - 1;
  } else if (index < nextActive) {
    nextActive -= 1;
  }
  return {
    state: {
      ...state,
      tabs: remaining,
      active: nextActive,
      closed: nextClosed,
    },
    closed: true,
  };
}

export function stepBack(state: TabStripState): { state: TabStripState; moved: boolean } {
  const current = state.tabs[state.active];
  if (current.past.length === 0) {
    return { state, moved: false };
  }
  const nextRoute = current.past[current.past.length - 1];
  const next: Tab = {
    ...current,
    past: current.past.slice(0, -1),
    current: nextRoute,
    future: [...current.future, current.current],
  };
  return {
    state: { ...state, tabs: replaceTabAt(state.tabs, state.active, next) },
    moved: true,
  };
}

export function stepForward(state: TabStripState): { state: TabStripState; moved: boolean } {
  const current = state.tabs[state.active];
  if (current.future.length === 0) {
    return { state, moved: false };
  }
  const nextRoute = current.future[current.future.length - 1];
  const next: Tab = {
    ...current,
    past: [...current.past, current.current],
    current: nextRoute,
    future: current.future.slice(0, -1),
  };
  return {
    state: { ...state, tabs: replaceTabAt(state.tabs, state.active, next) },
    moved: true,
  };
}

export function cycleTab(state: TabStripState): TabStripState {
  if (state.tabs.length <= 1) return state;
  return { ...state, active: (state.active + 1) % state.tabs.length };
}

export function setActiveTab(state: TabStripState, index: number): TabStripState {
  if (index < 0 || index >= state.tabs.length || index === state.active) {
    return state;
  }
  return { ...state, active: index };
}

export function togglePinTab(state: TabStripState, id: number): TabStripState {
  const index = state.tabs.findIndex((tab) => tab.id === id);
  if (index < 0) return state;
  const tab = state.tabs[index];
  return {
    ...state,
    tabs: replaceTabAt(state.tabs, index, { ...tab, pinned: !tab.pinned }),
  };
}

export function setActiveSelectedDate(state: TabStripState, date: string): TabStripState {
  const tab = state.tabs[state.active];
  if (tab.selectedDate === date) return state;
  return {
    ...state,
    tabs: replaceTabAt(state.tabs, state.active, { ...tab, selectedDate: date }),
  };
}

export function setActiveCatalogHidden(state: TabStripState, hidden: boolean): TabStripState {
  const tab = state.tabs[state.active];
  if (tab.catalogHidden === hidden) return state;
  return {
    ...state,
    tabs: replaceTabAt(state.tabs, state.active, { ...tab, catalogHidden: hidden }),
  };
}

export function setActiveProjectSection(
  state: TabStripState,
  section: ProjectSection,
): TabStripState {
  const tab = state.tabs[state.active];
  if (tab.projectSection === section) return state;
  return {
    ...state,
    tabs: replaceTabAt(state.tabs, state.active, { ...tab, projectSection: section }),
  };
}

export function setActiveProjectDocument(
  state: TabStripState,
  documentId: number | null,
): TabStripState {
  const tab = state.tabs[state.active];
  if (tab.projectSection === "documents" && tab.projectDoc === documentId) return state;
  return {
    ...state,
    tabs: replaceTabAt(state.tabs, state.active, {
      ...tab,
      projectSection: "documents",
      projectDoc: documentId,
    }),
  };
}

export function purgeRouteFromStrip(state: TabStripState, route: Route): TabStripState {
  const keep = (entry: Route) => !routeEquals(entry, route);
  return {
    ...state,
    tabs: state.tabs.map((tab) => ({
      ...tab,
      past: tab.past.filter(keep),
      future: tab.future.filter(keep),
    })),
    closed: state.closed.map((tab) => ({
      ...tab,
      past: tab.past.filter(keep),
      future: tab.future.filter(keep),
    })),
  };
}

/** Replaces open Project pages in place with `tasks` and strips matching history/closed entries. */
export function removeProjectRoutes(state: TabStripState, projectId: number): TabStripState {
  const keep = (route: Route) => routeProjectId(route) !== projectId;
  return {
    ...state,
    tabs: state.tabs.map((tab) => {
      const past = tab.past.filter(keep);
      const future = tab.future.filter(keep);
      if (!keep(tab.current)) {
        return {
          ...tab,
          current: { kind: "tasks" },
          past,
          future,
          projectSection: "overview",
          projectDoc: null,
        };
      }
      return { ...tab, past, future };
    }),
    closed: state.closed
      .filter((tab) => keep(tab.current))
      .map((tab) => ({
        ...tab,
        past: tab.past.filter(keep),
        future: tab.future.filter(keep),
      })),
  };
}

/** Reopens the most recent closed tab whose current route is still live. */
export function reopenLastClosed(
  state: TabStripState,
  isLive: (route: Route) => boolean,
): { state: TabStripState; reopened: boolean } {
  const closed = state.closed.slice();
  while (closed.length > 0) {
    const candidate = closed.pop()!;
    if (isLive(candidate.current)) {
      const sanitized: Tab = {
        ...candidate,
        past: candidate.past.filter(isLive),
        future: candidate.future.filter(isLive),
      };
      const tabs = [...state.tabs, sanitized];
      return {
        state: {
          ...state,
          tabs,
          active: tabs.length - 1,
          closed,
        },
        reopened: true,
      };
    }
  }
  return { state: { ...state, closed }, reopened: false };
}

function relativeInsertIndices(
  state: TabStripState,
  id: number,
  target: number,
  after: boolean,
): [number, number] | null {
  if (id === target) return null;
  const from = state.tabs.findIndex((tab) => tab.id === id);
  const targetIdx = state.tabs.findIndex((tab) => tab.id === target);
  if (from < 0 || targetIdx < 0) return null;
  const targetWithoutFrom = targetIdx > from ? targetIdx - 1 : targetIdx;
  const insertAt = after ? targetWithoutFrom + 1 : targetWithoutFrom;
  return insertAt === from ? null : [from, insertAt];
}

export function wouldReorderRelative(
  state: TabStripState,
  id: number,
  target: number,
  after: boolean,
): boolean {
  return relativeInsertIndices(state, id, target, after) !== null;
}

/** Moves tab `id` to `target`'s prior slot while preserving active tab identity. */
export function reorderTabs(
  state: TabStripState,
  id: number,
  target: number,
): { state: TabStripState; moved: boolean } {
  if (id === target) return { state, moved: false };
  const from = state.tabs.findIndex((tab) => tab.id === id);
  const to = state.tabs.findIndex((tab) => tab.id === target);
  if (from < 0 || to < 0) return { state, moved: false };
  const activeId = state.tabs[state.active].id;
  const tabs = state.tabs.slice();
  const [movedTab] = tabs.splice(from, 1);
  tabs.splice(to, 0, movedTab);
  const nextActive = Math.max(
    0,
    tabs.findIndex((tab) => tab.id === activeId),
  );
  return {
    state: { ...state, tabs, active: nextActive },
    moved: true,
  };
}

/** Moves tab `id` before/after `target` while preserving active tab identity. */
export function reorderTabsRelative(
  state: TabStripState,
  id: number,
  target: number,
  after: boolean,
): { state: TabStripState; moved: boolean } {
  const indices = relativeInsertIndices(state, id, target, after);
  if (!indices) return { state, moved: false };
  const [from, insertAt] = indices;
  const activeId = state.tabs[state.active].id;
  const tabs = state.tabs.slice();
  const [movedTab] = tabs.splice(from, 1);
  tabs.splice(insertAt, 0, movedTab);
  const nextActive = Math.max(
    0,
    tabs.findIndex((tab) => tab.id === activeId),
  );
  return {
    state: { ...state, tabs, active: nextActive },
    moved: true,
  };
}
