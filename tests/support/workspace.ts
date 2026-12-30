import { KanonWorkspace } from "kanon-native";
import { type App, type OpenOptions, open } from "nsh/test";
import path from "path";
import process from "process";

export interface KanonTestOptions extends OpenOptions {
  /** Override the SQLite workspace path reported by `KanonRuntime.defaultWorkspacePath()`. */
  workspacePath?: string | null;
  /** Deterministic floating local wall time (`Date` or Unix epoch ms) driving `HostClock`. */
  clockTime?: Date | number;
}

export interface TempWorkspaceContext {
  /** Unique isolated SQLite file path for this test run. */
  dbPath: string;
  /** Directory holding `dbPath` and any auxiliary backup/import/export fixtures. */
  dir: string;
  /** Opens a TSX entry bound to this isolated workspace and optional manual clock. */
  openApp(entry: string, options?: Omit<KanonTestOptions, "workspacePath">): Promise<App>;
  /** Reopens the same SQLite workspace path to verify persistence across restarts. */
  reopen(entry: string, options?: Omit<KanonTestOptions, "workspacePath">): Promise<App>;
  /** Seeds or mutates this workspace directly via `KanonWorkspace` (headless tests only). */
  seed<T>(fn: (ws: KanonWorkspace) => T, fixedNow?: string | null): T;
  /** Reads persisted SQLite state directly via `KanonWorkspace` (headless tests only). */
  inspect<T>(fn: (ws: KanonWorkspace) => T, fixedNow?: string | null): T;
}

let workspaceCounter = 0;

/**
 * Resolves the OS temporary directory across macOS and Windows using NSH's
 * standard `process.env` metadata keys (NSH's `os` module omits `tmpdir()`).
 */
export function tempRootDir(): string {
  const env = process.env;
  return env.TMPDIR || env.TEMP || env.TMP || "/tmp";
}

/**
 * Generates a unique temporary directory path under the OS temp root without
 * touching the user's real workspace.
 */
export function makeTempWorkspaceDir(prefix = "kanon-test"): string {
  workspaceCounter += 1;
  const stamp = `${Date.now()}-${Math.floor(Math.random() * 1_000_000)}-${workspaceCounter}`;
  return path.join(tempRootDir(), `${prefix}-${stamp}`);
}

/**
 * Opens a Kanon TSX entry with isolated workspace path resolution: when
 * `workspacePath` is omitted, defaults `KanonRuntime.defaultWorkspacePath` to
 * `null` (in-memory) so ambient `KANON_WORKSPACE_PATH` never pollutes headless tests.
 */
export async function openKanon(entry: string, options: KanonTestOptions = {}): Promise<App> {
  const { workspacePath, clockTime, modules, clock, ...rest } = options;
  const effectivePath = workspacePath === undefined ? null : workspacePath;
  const nativeOverrides: NonNullable<OpenOptions["modules"]>[string] = {
    ...(modules?.["kanon-native"] ?? {}),
    "KanonRuntime.defaultWorkspacePath": effectivePath,
  };
  const mergedModules = { ...(modules ?? {}), "kanon-native": nativeOverrides };
  const mergedClock = clockTime !== undefined ? { time: clockTime } : clock;

  return open(entry, {
    width: 1280,
    height: 800,
    ...rest,
    modules: mergedModules,
    ...(mergedClock ? { clock: mergedClock } : {}),
  });
}

/**
 * Opens `dbPath` directly via `KanonWorkspace` inside a headless test, executes
 * `fn(ws)`, and disposes the handle synchronously in `finally`.
 */
export function seedWorkspace<T>(
  dbPath: string,
  fixedNow: string | null,
  fn: (ws: KanonWorkspace) => T,
): T {
  const ws = KanonWorkspace.open(dbPath, fixedNow);
  try {
    return fn(ws);
  } finally {
    ws.dispose();
  }
}

/** Alias for `seedWorkspace` expressing read-only post-UI SQLite verification intent. */
export const inspectWorkspace = seedWorkspace;

/**
 * Creates a scoped isolated workspace descriptor that can open and reopen the
 * same SQLite database path across simulated restarts, with automatic cleanup.
 */
export function createIsolatedWorkspace(prefix = "kanon-bridge"): TempWorkspaceContext {
  const dir = makeTempWorkspaceDir(prefix);
  const dbPath = path.join(dir, "workspace.sqlite3");
  const openApp = (entry: string, options: Omit<KanonTestOptions, "workspacePath"> = {}) =>
    openKanon(entry, { ...options, workspacePath: dbPath });
  return {
    dir,
    dbPath,
    openApp,
    reopen: openApp,
    seed: <T>(fn: (ws: KanonWorkspace) => T, fixedNow: string | null = null) =>
      seedWorkspace(dbPath, fixedNow, fn),
    inspect: <T>(fn: (ws: KanonWorkspace) => T, fixedNow: string | null = null) =>
      inspectWorkspace(dbPath, fixedNow, fn),
  };
}

/**
 * Computes a deterministic UTC-aligned epoch timestamp corresponding to a
 * floating local wall time `YYYY-MM-DD HH:MM`, matching `HostClock` decoding
 * (which interprets `unix_ms` independently of the host machine's time zone).
 */
export function floatingLocalTimeMs(isoLocal: string): number {
  const match = /^(\d{4})-(\d{2})-(\d{2}) (\d{2}):(\d{2})$/.exec(isoLocal);
  if (!match) {
    throw new Error(`Invalid floating local time "${isoLocal}", expected "YYYY-MM-DD HH:MM"`);
  }
  const [, y, mo, d, h, mi] = match;
  return Date.UTC(Number(y), Number(mo) - 1, Number(d), Number(h), Number(mi), 0, 0);
}
