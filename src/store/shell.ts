import { type DocumentHeadingDto, KanonRuntime } from "kanon-native";
import { batch, computed, setColorScheme, signal } from "nsh";

import {
  type DensityMode,
  density,
  parseDensityMode,
  registerDensityReader,
  setDensityMode,
} from "../ui/density";
import { animatePanelChange, animateTabChange } from "../ui/motion";
import {
  activeTabOf,
  closeTab as closeTabPure,
  createTabStrip,
  cycleTab as cycleTabPure,
  navigateActive as navigateActivePure,
  openOrFocus as openOrFocusPure,
  openTab as openTabPure,
  type ProjectSection,
  panelScene,
  purgeRouteFromStrip,
  type Route,
  removeProjectRoutes as removeProjectRoutesPure,
  reopenLastClosed,
  reorderTabs as reorderTabsPure,
  reorderTabsRelative as reorderTabsRelativePure,
  setActiveCatalogHidden,
  setActiveProjectDocument,
  setActiveProjectSection,
  setActiveSelectedDate,
  setActiveTab,
  stepBack,
  stepForward,
  type Tab,
  type TabStripState,
  tabCanBack,
  tabCanForward,
  togglePinTab as togglePinTabPure,
  wouldReorderRelative as wouldReorderRelativePure,
} from "./tabs";
import {
  preference,
  setPreference,
  workspaceInitCount,
  workspaceInstance,
  workspaceToday,
} from "./workspace";

// Workspace preference keys persisted in SQLite via `KanonWorkspace`.
export const PREF_SIDEBAR_COLLAPSED = "sidebar_collapsed";
export const PANEL_PREFS: readonly [string, string, string] = [
  "context_panel_open",
  "context_document_panel_open",
  "context_other_panel_open",
];
export const PREF_APPEARANCE = "appearance";
export const PREF_START_PAGE = "start_page";
export const PREF_CALENDAR_RANGE = "calendar_range";
export const PREF_WEEK_START = "calendar_week_start";
export const PREF_TIME_FORMAT = "time_format";
export const PREF_OPEN_IN_NEW_TAB = "open_in_new_tab";
export const PREF_COMPLETION_SOUND = "completion_sound";
export const PREF_ACCENT = "accent";
export const PREF_UI_FONT = "ui_font";
export const PREF_TEXT_SIZE = "text_size";
export const PREF_DENSITY = "density";
export const PREF_CARRYOVER = "show_carryover";
export const PREF_WORD_COUNT = "show_word_count";
export const PREF_OUTLINE = "show_outline";
export const PREF_DOCUMENT_WIDTH = "document_width";
export const PREF_QUICK_NOTES_LAYOUT = "quick_notes_layout";
export const PREF_KB_SHELF_LAYOUT = "kb_shelf_layout";
export const PREF_DAILY_DIGEST = "daily_digest";
export const PREF_DIGEST_TIME = "digest_time";
export const PREF_DUE_REMINDER = "due_reminder";

/** Requested color scheme override matching NSH `setColorScheme`. */
export type ColorSchemeMode = "system" | "light" | "dark";

export type SettingsPage =
  "general" | "appearance" | "editor" | "notifications" | "data" | "shortcuts" | "about";

export type ContextChoice = "auto" | "inbox" | "calendar" | "outline" | "links";

export type CreateMode = "menu" | "task" | "book" | "document" | "templates";

export interface ScenePanelState {
  open: boolean;
  choice: ContextChoice;
  taskId: number | null;
}

export interface OutlineRequest {
  tabId: number;
  ordinal: number;
  nonce: number;
}

export const SIDEBAR_DRAWER_BREAKPOINT = 680;
export const PANEL_DRAWER_BREAKPOINT = 960;
export const AUTO_COLLAPSE_BREAKPOINT = 1440;

const DEFAULT_DATE = "2026-01-01";

function initialToday(): string {
  return workspaceToday() ?? DEFAULT_DATE;
}

function defaultPanels(): [ScenePanelState, ScenePanelState, ScenePanelState] {
  return [
    { open: true, choice: "auto", taskId: null },
    { open: false, choice: "auto", taskId: null },
    { open: false, choice: "auto", taskId: null },
  ];
}

// Module-level shell state (survives TSX hot updates).
const stripSignal = signal<TabStripState>(createTabStrip({ kind: "today" }, DEFAULT_DATE));
const sidebarCollapsedSignal = signal(false);
const sidebarTempExpandSignal = signal(false);
const panelsSignal = signal<[ScenePanelState, ScenePanelState, ScenePanelState]>(defaultPanels());
const panelDrawerSignal = signal(false);
const settingsPageSignal = signal<SettingsPage>("general");
const searchOpenSignal = signal(false);
const createModeSignal = signal<CreateMode | null>(null);
const editingDocIdsByTabSignal = signal<Record<number, number>>({});
const headingsByTabSignal = signal<Record<number, DocumentHeadingDto[]>>({});
const outlineRequestSignal = signal<OutlineRequest | null>(null);
const appearanceModeSignal = signal<ColorSchemeMode>("system");
const accentKeySignal = signal<string>("coral");
const uiFontKeySignal = signal<string>("system");
const textSizeKeySignal = signal<string>("standard");
let outlineNonce = 0;
let hydratedInitCount = -1;
let lastAppliedColorScheme: ColorSchemeMode | null = null;

// Keep `src/ui/density.ts` derived from SQLite `PREF_DENSITY` whenever a workspace is open.
registerDensityReader(() =>
  workspaceInstance() ? parseDensityMode(preference(PREF_DENSITY)) : null,
);

// ---- TabStrip accessors & mutations ----

export const tabStrip = (): TabStripState => stripSignal();
export const tabs = computed<Tab[]>(() => stripSignal().tabs);
export const activeTabIndex = computed<number>(() => stripSignal().active);
export const activeTab = computed<Tab>(() => activeTabOf(stripSignal()));
export const activeRoute = computed<Route>(() => activeTab().current);
export const canBack = computed<boolean>(() => tabCanBack(activeTab()));
export const canForward = computed<boolean>(() => tabCanForward(activeTab()));
export const activePanelScene = computed<0 | 1 | 2>(() => panelScene(activeRoute()));

function canLeaveActiveTab(): boolean {
  const ws = workspaceInstance();
  if (!ws) return true;
  return ws.canLeaveTab(activeTab().id).canLeave;
}

export function openTab(route: Route): void {
  if (!canLeaveActiveTab()) return;
  animateTabChange();
  stripSignal.update((state) => openTabPure(state, route, initialToday()));
}

export function openOrFocus(route: Route): void {
  if (!canLeaveActiveTab()) return;
  animateTabChange();
  stripSignal.update((state) => openOrFocusPure(state, route, initialToday()));
  sidebarTempExpandSignal.set(false);
}

export function navigateActive(route: Route): void {
  if (!canLeaveActiveTab()) return;
  animateTabChange();
  stripSignal.update((state) => navigateActivePure(state, route));
}

export function closeTab(id: number): boolean {
  if (id === activeTab().id && !canLeaveActiveTab()) return false;
  let didClose = false;
  animateTabChange();
  stripSignal.update((state) => {
    const res = closeTabPure(state, id);
    didClose = res.closed;
    return res.state;
  });
  return didClose;
}

export function goBack(): boolean {
  if (!canLeaveActiveTab()) return false;
  let didMove = false;
  animateTabChange();
  stripSignal.update((state) => {
    const res = stepBack(state);
    didMove = res.moved;
    return res.state;
  });
  return didMove;
}

export function goForward(): boolean {
  if (!canLeaveActiveTab()) return false;
  let didMove = false;
  animateTabChange();
  stripSignal.update((state) => {
    const res = stepForward(state);
    didMove = res.moved;
    return res.state;
  });
  return didMove;
}

export function cycleTab(): void {
  if (!canLeaveActiveTab()) return;
  animateTabChange();
  stripSignal.update(cycleTabPure);
}

export function selectTab(index: number): void {
  if (index !== stripSignal().active && !canLeaveActiveTab()) return;
  animateTabChange();
  stripSignal.update((state) => setActiveTab(state, index));
}

/** Focuses an existing work tab by its unique `tabId`. */
export function activateTabById(tabId: number): boolean {
  const list = stripSignal().tabs;
  const index = list.findIndex((tab) => tab.id === tabId);
  if (index < 0) return false;
  if (index !== stripSignal().active && !canLeaveActiveTab()) return false;
  animateTabChange();
  stripSignal.update((state) => setActiveTab(state, index));
  return true;
}

export function togglePinTab(id: number): void {
  stripSignal.update((state) => togglePinTabPure(state, id));
}

export function reorderTab(id: number, target: number): boolean {
  let moved = false;
  stripSignal.update((state) => {
    const res = reorderTabsPure(state, id, target);
    moved = res.moved;
    return res.state;
  });
  return moved;
}

export function wouldReorderTabRelative(id: number, target: number, after: boolean): boolean {
  return wouldReorderRelativePure(stripSignal(), id, target, after);
}

export function reorderTabRelative(id: number, target: number, after: boolean): boolean {
  let moved = false;
  stripSignal.update((state) => {
    const res = reorderTabsRelativePure(state, id, target, after);
    moved = res.moved;
    return res.state;
  });
  return moved;
}

export function reopenLastTab(isLive: (route: Route) => boolean = () => true): boolean {
  let reopened = false;
  animateTabChange();
  stripSignal.update((state) => {
    const res = reopenLastClosed(state, isLive);
    reopened = res.reopened;
    return res.state;
  });
  return reopened;
}

export function removeProjectRoutes(projectId: number): void {
  stripSignal.update((state) => removeProjectRoutesPure(state, projectId));
}

export function purgeRoute(route: Route): void {
  stripSignal.update((state) => purgeRouteFromStrip(state, route));
}

/**
 * Replaces tabs showing a trashed Knowledge Base (or any Document inside it)
 * with the shelf route and purges stale entries from tab history.
 */
export function fallbackTabsForTrashedBook(bookId: number): void {
  const ws = workspaceInstance();
  stripSignal.update((state) => {
    const staleDocIds: number[] = [];
    const tabs = state.tabs.map((tab) => {
      let stale = false;
      if (tab.current.kind === "book" && tab.current.id === bookId) {
        stale = true;
      } else if (tab.current.kind === "document") {
        const doc = ws?.document(tab.current.id);
        if (doc && doc.bookId === bookId) {
          stale = true;
          staleDocIds.push(tab.current.id);
        }
      }
      if (!stale) return tab;
      return {
        ...tab,
        current: { kind: "knowledgeBases" as const },
        past: [...tab.past, tab.current],
        future: [],
        projectSection: "overview" as const,
        projectDoc: null,
      };
    });
    let next: TabStripState = { ...state, tabs };
    next = purgeRouteFromStrip(next, { kind: "book", id: bookId });
    for (const docId of staleDocIds) {
      next = purgeRouteFromStrip(next, { kind: "document", id: docId });
    }
    return next;
  });
}

/**
 * Replaces tabs showing a Document whose Catalog Node was just trashed with
 * its owning Knowledge Base home route and purges the trashed Document route.
 */
export function fallbackTabsForTrashedNodes(bookId: number, trashedDocIds: number[]): void {
  if (trashedDocIds.length === 0) return;
  const trashedSet = new Set(trashedDocIds);
  stripSignal.update((state) => {
    const tabs = state.tabs.map((tab) => {
      if (tab.current.kind === "document" && trashedSet.has(tab.current.id)) {
        return {
          ...tab,
          current: { kind: "book" as const, id: bookId },
          past: [...tab.past, tab.current],
          future: [],
          projectSection: "overview" as const,
          projectDoc: null,
        };
      }
      return tab;
    });
    let next: TabStripState = { ...state, tabs };
    for (const docId of trashedDocIds) {
      next = purgeRouteFromStrip(next, { kind: "document", id: docId });
    }
    return next;
  });
}

export function setTabSelectedDate(date: string): void {
  stripSignal.update((state) => setActiveSelectedDate(state, date));
}

export function setTabCatalogHidden(hidden: boolean): void {
  stripSignal.update((state) => setActiveCatalogHidden(state, hidden));
}

export function setTabProjectSection(section: ProjectSection): void {
  stripSignal.update((state) => setActiveProjectSection(state, section));
}

export function setTabProjectDocument(documentId: number | null): void {
  stripSignal.update((state) => setActiveProjectDocument(state, documentId));
}

// ---- Sidebar state ----

export const sidebarCollapsed = (): boolean => sidebarCollapsedSignal();
export const sidebarTempExpand = (): boolean => sidebarTempExpandSignal();

export function shouldAutoCollapseSidebar(viewportWidth: number): boolean {
  if (viewportWidth < PANEL_DRAWER_BREAKPOINT) return true;
  if (viewportWidth >= AUTO_COLLAPSE_BREAKPOINT) return false;
  const tab = activeTab();
  return (
    tab.current.kind === "book" ||
    tab.current.kind === "document" ||
    (tab.current.kind === "project" && tab.projectSection === "documents")
  );
}

export function isSidebarDrawerOpen(viewportWidth: number): boolean {
  return viewportWidth < SIDEBAR_DRAWER_BREAKPOINT && sidebarTempExpandSignal();
}

export function isSidebarEffectivelyCollapsed(viewportWidth: number): boolean {
  if (viewportWidth < SIDEBAR_DRAWER_BREAKPOINT) return true;
  if (sidebarTempExpandSignal()) return false;
  return sidebarCollapsedSignal() || shouldAutoCollapseSidebar(viewportWidth);
}

export function setSidebarCollapsed(collapsed: boolean, persist = true): void {
  animatePanelChange();
  batch(() => {
    sidebarCollapsedSignal.set(collapsed);
    sidebarTempExpandSignal.set(false);
  });
  if (persist && workspaceInstance()) {
    setPreference(PREF_SIDEBAR_COLLAPSED, collapsed ? "true" : "false");
  }
}

export function toggleSidebar(viewportWidth: number): void {
  animatePanelChange();
  if (viewportWidth < SIDEBAR_DRAWER_BREAKPOINT) {
    sidebarTempExpandSignal.update((open) => !open);
    return;
  }
  if (shouldAutoCollapseSidebar(viewportWidth)) {
    sidebarTempExpandSignal.update((expanded) => !expanded);
    return;
  }
  setSidebarCollapsed(!sidebarCollapsedSignal());
}

export function closeSidebarDrawer(): void {
  sidebarTempExpandSignal.set(false);
}

// ---- Context panel state (3 independent scenes) ----

export const activePanel = computed<ScenePanelState>(() => panelsSignal()[activePanelScene()]);
export const panelOpen = computed<boolean>(() => activePanel().open);
export const panelChoice = computed<ContextChoice>(() => activePanel().choice);
export const selectedTaskId = computed<number | null>(() => activePanel().taskId);
export const panelDrawerOpen = (): boolean => panelDrawerSignal();

export function setPanelOpen(open: boolean, persist = true): void {
  const scene = activePanelScene();
  animatePanelChange();
  panelsSignal.update((prev) => {
    const next: [ScenePanelState, ScenePanelState, ScenePanelState] = [prev[0], prev[1], prev[2]];
    next[scene] = { ...next[scene], open };
    return next;
  });
  if (persist && workspaceInstance()) {
    setPreference(PANEL_PREFS[scene], open ? "true" : "false");
  }
}

export function setPanelChoice(choice: ContextChoice): void {
  const scene = activePanelScene();
  panelsSignal.update((prev) => {
    const next: [ScenePanelState, ScenePanelState, ScenePanelState] = [prev[0], prev[1], prev[2]];
    next[scene] = { ...next[scene], choice };
    return next;
  });
}

export function selectTask(taskId: number | null): void {
  const scene = activePanelScene();
  panelsSignal.update((prev) => {
    const next: [ScenePanelState, ScenePanelState, ScenePanelState] = [prev[0], prev[1], prev[2]];
    next[scene] = { ...next[scene], taskId };
    return next;
  });
}

export function togglePanel(viewportWidth: number): void {
  animatePanelChange();
  if (viewportWidth < PANEL_DRAWER_BREAKPOINT) {
    panelDrawerSignal.update((open) => !open);
    return;
  }
  setPanelOpen(!activePanel().open);
}

export function closePanelDrawer(): void {
  panelDrawerSignal.set(false);
}

// ---- Settings subpage, modals, outline jump ----

export const settingsPage = (): SettingsPage => settingsPageSignal();
export function setSettingsPage(page: SettingsPage): void {
  settingsPageSignal.set(page);
}

export const searchOpen = (): boolean => searchOpenSignal();
export function setSearchOpen(open: boolean): void {
  searchOpenSignal.set(open);
}

export const createMode = (): CreateMode | null => createModeSignal();
export function openCreate(mode: CreateMode = "menu"): void {
  createModeSignal.set(mode);
}
export function closeCreate(): void {
  createModeSignal.set(null);
}

/** Tracks which Document ID a tab is currently editing so switching to TSX tabs restores edit mode. */
export function setTabEditingDocument(tabId: number, documentId: number | null): void {
  editingDocIdsByTabSignal.update((prev) => {
    if (documentId === null) {
      if (!(tabId in prev)) return prev;
      const next = { ...prev };
      delete next[tabId];
      return next;
    }
    if (prev[tabId] === documentId) return prev;
    return { ...prev, [tabId]: documentId };
  });
}

export function tabEditingDocument(tabId: number): number | null {
  return editingDocIdsByTabSignal()[tabId] ?? null;
}

/** Stores live headings emitted by `DocumentCanvas` so the right-panel Outline stays synced. */
export function setTabDocumentHeadings(tabId: number, headings: DocumentHeadingDto[] | null): void {
  headingsByTabSignal.update((prev) => {
    if (headings === null) {
      if (!(tabId in prev)) return prev;
      const next = { ...prev };
      delete next[tabId];
      return next;
    }
    return { ...prev, [tabId]: headings };
  });
}

/** Reads live headings emitted by `DocumentCanvas` for `tabId`, or `null` if unavailable. */
export function tabDocumentHeadings(tabId: number): DocumentHeadingDto[] | null {
  return headingsByTabSignal()[tabId] ?? null;
}

export const topModalOpen = computed<boolean>(
  () => searchOpenSignal() || createModeSignal() !== null,
);

export function closeTopModal(): boolean {
  if (searchOpenSignal()) {
    searchOpenSignal.set(false);
    return true;
  }
  if (createModeSignal() !== null) {
    createModeSignal.set(null);
    return true;
  }
  return false;
}

export const outlineRequest = (): OutlineRequest | null => outlineRequestSignal();
export function requestOutlineJump(tabId: number, ordinal: number): void {
  outlineNonce += 1;
  outlineRequestSignal.set({ tabId, ordinal, nonce: outlineNonce });
}

// ---- Appearance synchronization via KanonRuntime ----

export function parseAppearanceMode(value: string | null): ColorSchemeMode {
  if (value === "light" || value === "dark") return value;
  return "system";
}

/** Derived active color-scheme preference (workspace SQLite is the single owner when open). */
export const appearanceMode = computed<ColorSchemeMode>(() => {
  if (workspaceInstance()) {
    return parseAppearanceMode(preference(PREF_APPEARANCE));
  }
  return appearanceModeSignal();
});

/** Derived active accent preset key (workspace SQLite is the single owner when open). */
export const accentKey = computed<string>(() => {
  if (workspaceInstance()) {
    return preference(PREF_ACCENT) ?? "coral";
  }
  return accentKeySignal();
});

/** Derived active UI font key (workspace SQLite is the single owner when open). */
export const uiFontKey = computed<string>(() => {
  if (workspaceInstance()) {
    return preference(PREF_UI_FONT) ?? "system";
  }
  return uiFontKeySignal();
});

/** Derived active text-size key (workspace SQLite is the single owner when open). */
export const textSizeKey = computed<string>(() => {
  if (workspaceInstance()) {
    return preference(PREF_TEXT_SIZE) ?? "standard";
  }
  return textSizeKeySignal();
});

function parseStartRoute(value: string | null): Route {
  switch (value) {
    case "start":
      return { kind: "start" };
    case "tasks":
      return { kind: "tasks" };
    case "calendar":
      return { kind: "calendar" };
    case "notes":
      return { kind: "quickNotes" };
    default:
      return { kind: "today" };
  }
}

/** Syncs NSH's color scheme only when it differs from the last applied mode. */
export function syncColorScheme(scheme: ColorSchemeMode): void {
  if (lastAppliedColorScheme === scheme) return;
  lastAppliedColorScheme = scheme;
  setColorScheme(scheme);
}

/** Syncs dynamic theme tokens via `KanonRuntime` without writing TSX signals (effect-safe). */
export function syncAppearanceToRuntime(options: {
  accentKey: string;
  uiFontKey: string;
  densityKey: DensityMode;
  textSizeKey: string;
}): void {
  KanonRuntime.applyAppearance({
    accentKey: options.accentKey,
    uiFontKey: options.uiFontKey,
    densityKey: options.densityKey,
    textSizeKey: options.textSizeKey,
  });
}

/** Applies color scheme via NSH and dynamic appearance tokens via `KanonRuntime`. */
export function applyAppearanceTokens(options: {
  scheme?: ColorSchemeMode;
  accentKey?: string;
  uiFontKey?: string;
  densityKey?: DensityMode;
  textSizeKey?: string;
}): void {
  const scheme = options.scheme ?? appearanceMode();
  const accent = options.accentKey ?? accentKey();
  const uiFont = options.uiFontKey ?? uiFontKey();
  const densityKey = options.densityKey ?? density();
  const textSize = options.textSizeKey ?? textSizeKey();

  if (!workspaceInstance()) {
    batch(() => {
      appearanceModeSignal.set(scheme);
      accentKeySignal.set(accent);
      uiFontKeySignal.set(uiFont);
      textSizeKeySignal.set(textSize);
      setDensityMode(densityKey);
    });
  } else {
    setDensityMode(densityKey);
  }

  lastAppliedColorScheme = scheme;
  setColorScheme(scheme);
  syncAppearanceToRuntime({
    accentKey: accent,
    uiFontKey: uiFont,
    densityKey,
    textSizeKey: textSize,
  });
}

export function setAppearanceMode(mode: ColorSchemeMode, persist = true): void {
  if (persist && workspaceInstance()) {
    setPreference(PREF_APPEARANCE, mode);
    lastAppliedColorScheme = mode;
    setColorScheme(mode);
    return;
  }
  applyAppearanceTokens({ scheme: mode });
}

export function setAccentKey(key: string, persist = true): void {
  if (persist && workspaceInstance()) {
    setPreference(PREF_ACCENT, key);
    return;
  }
  applyAppearanceTokens({ accentKey: key });
}

export function setUiFontKey(key: string, persist = true): void {
  if (persist && workspaceInstance()) {
    setPreference(PREF_UI_FONT, key);
    return;
  }
  applyAppearanceTokens({ uiFontKey: key });
}

export function setDensityKey(mode: DensityMode, persist = true): void {
  if (persist && workspaceInstance()) {
    setPreference(PREF_DENSITY, mode);
    return;
  }
  applyAppearanceTokens({ densityKey: mode });
}

export function setTextSizeKey(key: string, persist = true): void {
  if (persist && workspaceInstance()) {
    setPreference(PREF_TEXT_SIZE, key);
    return;
  }
  applyAppearanceTokens({ textSizeKey: key });
}

/** Hydrates shell state and appearance tokens once per opened workspace binding. */
export function hydrateShellFromWorkspace(force = false): void {
  if (!workspaceInstance()) return;
  const initCount = workspaceInitCount();
  if (!force && hydratedInitCount === initCount) {
    return;
  }
  hydratedInitCount = initCount;
  const startup = parseStartRoute(preference(PREF_START_PAGE));
  const sidebar = preference(PREF_SIDEBAR_COLLAPSED) === "true";
  const panels: [ScenePanelState, ScenePanelState, ScenePanelState] = [
    {
      open: (preference(PANEL_PREFS[0]) ?? "true") === "true",
      choice: "auto",
      taskId: null,
    },
    {
      open: preference(PANEL_PREFS[1]) === "true",
      choice: "auto",
      taskId: null,
    },
    {
      open: preference(PANEL_PREFS[2]) === "true",
      choice: "auto",
      taskId: null,
    },
  ];
  const scheme = parseAppearanceMode(preference(PREF_APPEARANCE));
  const accent = preference(PREF_ACCENT) ?? "coral";
  const uiFont = preference(PREF_UI_FONT) ?? "system";
  const densityKey = parseDensityMode(preference(PREF_DENSITY));
  const textSize = preference(PREF_TEXT_SIZE) ?? "standard";

  batch(() => {
    stripSignal.set(createTabStrip(startup, initialToday()));
    sidebarCollapsedSignal.set(sidebar);
    sidebarTempExpandSignal.set(false);
    panelsSignal.set(panels);
    panelDrawerSignal.set(false);
  });

  applyAppearanceTokens({
    scheme,
    accentKey: accent,
    uiFontKey: uiFont,
    densityKey,
    textSizeKey: textSize,
  });
}

/** Resets in-memory shell signals to defaults (for isolated unit/UI tests). */
export function resetShellState(): void {
  hydratedInitCount = -1;
  lastAppliedColorScheme = null;
  batch(() => {
    stripSignal.set(createTabStrip({ kind: "today" }, initialToday()));
    sidebarCollapsedSignal.set(false);
    sidebarTempExpandSignal.set(false);
    panelsSignal.set(defaultPanels());
    panelDrawerSignal.set(false);
    settingsPageSignal.set("general");
    searchOpenSignal.set(false);
    createModeSignal.set(null);
    editingDocIdsByTabSignal.set({});
    headingsByTabSignal.set({});
    outlineRequestSignal.set(null);
    appearanceModeSignal.set("system");
    accentKeySignal.set("coral");
    uiFontKeySignal.set("system");
    textSizeKeySignal.set("standard");
    setDensityMode("comfortable");
  });
}
