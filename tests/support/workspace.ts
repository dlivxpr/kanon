import { open, type App, type OpenOptions } from "nsh/test";

export interface KanonTestOptions extends OpenOptions {
  /** Override the SQLite workspace path reported by `KanonRuntime.defaultWorkspacePath()`. */
  workspacePath?: string;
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
}

let workspaceCounter = 0;

/**
 * Generates a unique temporary directory path under the OS temp root without
 * touching the user's real `~/.kanon/workspace.sqlite3`.
 */
export function makeTempWorkspaceDir(prefix = "kanon-test"): string {
  workspaceCounter += 1;
  const stamp = `${Date.now()}-${Math.floor(Math.random() * 1_000_000)}-${workspaceCounter}`;
  return `/tmp/${prefix}-${stamp}`;
}

/**
 * Opens a Kanon TSX entry with an isolated `KanonRuntime.defaultWorkspacePath`
 * stand-in and optional deterministic manual clock driving `HostClock`.
 */
export async function openKanon(entry: string, options: KanonTestOptions = {}): Promise<App> {
  const { workspacePath, clockTime, modules, clock, ...rest } = options;
  const nativeOverrides = {
    ...(modules?.["kanon-native"] ?? {}),
    ...(workspacePath !== undefined ? { "KanonRuntime.defaultWorkspacePath": workspacePath } : {}),
  };
  const mergedModules =
    Object.keys(nativeOverrides).length > 0
      ? { ...(modules ?? {}), "kanon-native": nativeOverrides }
      : modules;
  const mergedClock = clockTime !== undefined ? { time: clockTime } : clock;

  return open(entry, {
    width: 1280,
    height: 800,
    ...rest,
    ...(mergedModules ? { modules: mergedModules } : {}),
    ...(mergedClock ? { clock: mergedClock } : {}),
  });
}

/**
 * Creates a scoped isolated workspace descriptor that can open and reopen the
 * same SQLite database path across simulated restarts.
 */
export function createIsolatedWorkspace(prefix = "kanon-bridge"): TempWorkspaceContext {
  const dir = makeTempWorkspaceDir(prefix);
  const dbPath = `${dir}/workspace.sqlite3`;
  const openApp = (entry: string, options: Omit<KanonTestOptions, "workspacePath"> = {}) =>
    openKanon(entry, { ...options, workspacePath: dbPath });
  return {
    dir,
    dbPath,
    openApp,
    reopen: openApp,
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
