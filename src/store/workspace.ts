import {
  type Accessor,
  type ClockSnapshotDto,
  type FavoriteEntryDto,
  KanonRuntime,
  KanonWorkspace,
  type KnowledgeBaseDto,
  type ProjectDto,
  type TagUsageDto,
  type TaskAggregateDto,
  type TaskGroupsDto,
  type TaskQueryDto,
  type WorkspaceStatusDto,
} from "kanon-native";
import { computed, signal } from "nsh";

export interface WorkspaceStoreInitOptions {
  /** Override SQLite path; `null` opens an isolated in-memory workspace. */
  path?: string | null;
  /** Optional fixed local datetime (`YYYY-MM-DD HH:MM`) for deterministic tests. */
  fixedNow?: string | null;
  /** Close any previously active instance and open a fresh one (tests only). */
  forceReopen?: boolean;
}

interface WorkspaceBinding {
  workspace: KanonWorkspace;
  pathKey: string | null;
  revision: Accessor<number>;
  preferencesRevision: Accessor<number>;
  clockNow: Accessor<ClockSnapshotDto>;
  editorRevision: Accessor<number>;
}

// Module-level signals survive TSX hot updates without re-opening SQLite or
// leaking duplicate `Accessor` handles.
const bindingSignal = signal<WorkspaceBinding | null>(null);
const readySignal = signal(false);
const errorSignal = signal<string | null>(null);
const initCountSignal = signal(0);
let inflightInit: Promise<WorkspaceBinding> | null = null;
let inflightPathKey: string | null = null;

function resolvePathOption(options: WorkspaceStoreInitOptions): string | null {
  if (options.path !== undefined) {
    return options.path;
  }
  return KanonRuntime.defaultWorkspacePath();
}

const CLOCK_MINUTE_MS = 60_000;
let clockTimerId: ReturnType<typeof setTimeout> | null = null;

function stopClockWatcher(): void {
  if (clockTimerId !== null) {
    clearTimeout(clockTimerId);
    clockTimerId = null;
  }
}

function scheduleClockRefresh(workspace: KanonWorkspace): void {
  stopClockWatcher();
  const nowMs = Date.now();
  const remainder = ((nowMs % CLOCK_MINUTE_MS) + CLOCK_MINUTE_MS) % CLOCK_MINUTE_MS;
  const delayMs = Math.max(1, CLOCK_MINUTE_MS - remainder);
  clockTimerId = setTimeout(() => {
    clockTimerId = null;
    if (bindingSignal()?.workspace !== workspace) return;
    workspace.refreshClock();
    scheduleClockRefresh(workspace);
  }, delayMs);
}

/**
 * Opens or reuses the single active `KanonWorkspace` and acquires its
 * read-only `revision`, `preferencesRevision`, `clockNow`, and
 * `editorRevision` accessors ONCE.
 */
export async function initWorkspaceStore(
  options: WorkspaceStoreInitOptions = {},
): Promise<KanonWorkspace> {
  const pathKey = resolvePathOption(options);
  const existing = bindingSignal();

  if (existing && !options.forceReopen && existing.pathKey === pathKey) {
    return existing.workspace;
  }
  if (inflightInit && !options.forceReopen && inflightPathKey === pathKey) {
    const bound = await inflightInit;
    return bound.workspace;
  }

  if (existing) {
    disposeWorkspaceStore();
  }

  inflightPathKey = pathKey;
  errorSignal.set(null);

  let task: Promise<WorkspaceBinding> | undefined;
  task = (async (): Promise<WorkspaceBinding> => {
    let workspace: KanonWorkspace | undefined;
    try {
      const opened =
        pathKey === null
          ? KanonWorkspace.openInMemory(options.fixedNow ?? null)
          : KanonWorkspace.open(pathKey, options.fixedNow ?? null);
      workspace = await opened;
      const [revision, preferencesRevision, clockNow, editorRevision] = await Promise.all([
        workspace.revision(),
        workspace.preferencesRevision(),
        workspace.clockNow(),
        workspace.editorRevision(),
      ]);
      const bound: WorkspaceBinding = {
        workspace,
        pathKey,
        revision,
        preferencesRevision,
        clockNow,
        editorRevision,
      };
      // Guard against disposal racing initialization.
      if (inflightPathKey !== pathKey) {
        workspace.dispose();
        throw new Error("Workspace initialization superseded by disposal");
      }
      bindingSignal.set(bound);
      readySignal.set(true);
      initCountSignal.update((n) => n + 1);
      scheduleClockRefresh(workspace);
      return bound;
    } catch (err) {
      workspace?.dispose();
      if (inflightInit === task) {
        errorSignal.set(String(err));
        readySignal.set(false);
      }
      throw err;
    } finally {
      if (inflightInit === task) {
        inflightInit = null;
      }
    }
  })();

  inflightInit = task;
  const bound = await task;
  return bound.workspace;
}

/** Releases the active `KanonWorkspace` and clears reactive binding state. */
export function disposeWorkspaceStore(): void {
  stopClockWatcher();
  inflightInit = null;
  inflightPathKey = null;
  const current = bindingSignal();
  bindingSignal.set(null);
  readySignal.set(false);
  if (current) {
    current.workspace.dispose();
  }
}

/** Whether the workspace store has finished initialization. */
export const workspaceReady = (): boolean => readySignal();

/** Initialization error message when opening fails. */
export const workspaceError = (): string | null => errorSignal();

/** Number of times `KanonWorkspace` + accessors were initialized (verifies single acquisition). */
export const workspaceInitCount = (): number => initCountSignal();

/** Active `KanonWorkspace` instance, or `null` before initialization / after dispose. */
export const workspaceInstance = (): KanonWorkspace | null => bindingSignal()?.workspace ?? null;

/** Active workspace registry ID, or `null` when closed. */
export const workspaceId = (): number | null => bindingSignal()?.workspace.id ?? null;

/** Active `KanonWorkspace`, throwing if accessed before initialization. */
export function requireWorkspace(): KanonWorkspace {
  const ws = bindingSignal()?.workspace;
  if (!ws) {
    throw new Error("KanonWorkspace is not initialized");
  }
  return ws;
}

/** Tracked write revision counter (increments on every domain SQLite mutation). */
export const workspaceRevision = computed<number>(() => {
  const binding = bindingSignal();
  return binding ? binding.revision() : 0;
});

/** Tracked preferences revision counter (decoupled from domain entity writes). */
export const workspacePreferencesRevision = computed<number>(() => {
  const binding = bindingSignal();
  return binding ? binding.preferencesRevision() : 0;
});

/** Tracked floating local clock snapshot. */
export const workspaceClock = computed<ClockSnapshotDto | null>(() => {
  const binding = bindingSignal();
  return binding ? binding.clockNow() : null;
});

/** Tracked floating local date (`YYYY-MM-DD`). */
export const workspaceToday = computed<string | null>(() => workspaceClock()?.today ?? null);

/** Tracked editor lock/draft revision counter. */
export const workspaceEditorRevision = computed<number>(() => {
  const binding = bindingSignal();
  return binding ? binding.editorRevision() : 0;
});

/** Derived live (non-trashed) top-level object counts. */
export const workspaceStatus = computed<WorkspaceStatusDto | null>(() => {
  const binding = bindingSignal();
  if (!binding) return null;
  binding.revision();
  return binding.workspace.workspaceStatus();
});

/** Derived active Inbox Task count. */
export const inboxCount = computed<number>(() => {
  const binding = bindingSignal();
  if (!binding) return 0;
  binding.revision();
  return binding.workspace.inboxCount();
});

/** Derived active Carryover Task count. */
export const carryoverCount = computed<number>(() => {
  const binding = bindingSignal();
  if (!binding) return 0;
  binding.revision();
  binding.clockNow();
  return binding.workspace.carryoverCount();
});

/** Derived list of live Projects. */
export const liveProjects = computed<ProjectDto[]>(() => {
  const binding = bindingSignal();
  if (!binding) return [];
  binding.revision();
  return binding.workspace.projects();
});

/** Derived list of live Knowledge Bases (favorites first). */
export const liveKnowledgeBases = computed<KnowledgeBaseDto[]>(() => {
  const binding = bindingSignal();
  if (!binding) return [];
  binding.revision();
  return binding.workspace.knowledgeBases();
});

/** Derived cross-module Favorites list. */
export const allFavorites = computed<FavoriteEntryDto[]>(() => {
  const binding = bindingSignal();
  if (!binding) return [];
  binding.revision();
  return binding.workspace.favorites();
});

/** Derived Tag usage counts across live Tasks, Documents, and Quick Notes. */
export const allTagUsages = computed<TagUsageDto[]>(() => {
  const binding = bindingSignal();
  if (!binding) return [];
  binding.revision();
  return binding.workspace.tagUsages();
});

/** Tracked read of a persisted preference key. */
export function preference(key: string): string | null {
  const binding = bindingSignal();
  if (!binding) return null;
  binding.preferencesRevision();
  return binding.workspace.preference(key);
}

/** Tracked boolean preference helper (`defaultValue = true` when unset). */
export function preferenceEnabled(key: string, defaultValue = true): boolean {
  const value = preference(key);
  if (value === null) return defaultValue;
  return value === "true";
}

/** Persists a workspace preference key/value pair (triggers `preferencesRevision()`). */
export function setPreference(key: string, value: string): void {
  requireWorkspace().setPreference(key, value);
}

/** Derived Tasks scheduled for `date` (`YYYY-MM-DD`). */
export function tasksForDate(date: string): TaskAggregateDto[] {
  const binding = bindingSignal();
  if (!binding) return [];
  binding.revision();
  return binding.workspace.tasksForDate(date);
}

/** Derived mutually exclusive Task groups. */
export function taskGroups(query?: TaskQueryDto | null): TaskGroupsDto | null {
  const binding = bindingSignal();
  if (!binding) return null;
  binding.revision();
  binding.clockNow();
  return binding.workspace.taskGroups(query ?? null);
}

/** Formats `HH:MM` respecting the persisted `time_format` preference (`24h` / `12h`). */
export function formatDisplayTime(hhmm: string): string {
  if (preference("time_format") !== "12h") {
    return hhmm;
  }
  const match = /^(\d{2}):(\d{2})$/.exec(hhmm);
  if (!match) return hhmm;
  const rawHour = Number(match[1]);
  const minute = match[2];
  const meridiem = rawHour < 12 ? "上午" : "下午";
  const hour12 = rawHour === 0 ? 12 : rawHour > 12 ? rawHour - 12 : rawHour;
  return `${meridiem} ${hour12}:${minute}`;
}
