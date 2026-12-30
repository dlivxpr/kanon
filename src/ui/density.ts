import { signal } from "nsh";

/** Visual density tiers matching `ext/kanon-native/src/ui/theme.rs`. */
export type DensityMode = "comfortable" | "compact";

const fallbackDensity = signal<DensityMode>("comfortable");
let externalDensityReader: (() => DensityMode | null) | null = null;

/**
 * Registers a reactive reader (owned by `src/store/shell.ts`) so `density()`
 * derives directly from SQLite `PREF_DENSITY` whenever a workspace is open,
 * eliminating dual-write drift.
 */
export function registerDensityReader(reader: (() => DensityMode | null) | null): void {
  externalDensityReader = reader;
}

/** Reactive active density mode. */
export const density = (): DensityMode => externalDensityReader?.() ?? fallbackDensity();

/** Whether compact density is active. */
export const isCompact = (): boolean => density() === "compact";

/** Updates the standalone fallback density mode (used when no workspace is open). */
export function setDensityMode(next: DensityMode): void {
  fallbackDensity.set(next);
}

/** Parses a persisted preference value into a `DensityMode`. */
export function parseDensityMode(value: string | null | undefined): DensityMode {
  return value === "compact" ? "compact" : "comfortable";
}

/** Control minimum height in points (`32pt` comfortable, `28pt` compact). */
export const controlMinHeight = (): number => (density() === "compact" ? 28 : 32);

/** Task/list row minimum height in points (`50pt` comfortable, `42pt` compact). */
export const rowMinHeight = (): number => (density() === "compact" ? 42 : 50);

/** Sidebar nav and catalog row minimum height in points (`32pt` comfortable, `28pt` compact). */
export const sideRowMinHeight = (): number => (density() === "compact" ? 28 : 32);

/** Semantic Tailwind min-height class for buttons and inputs. */
export const controlMinHClass = (): string => (density() === "compact" ? "min-h-7" : "min-h-8");

/** Semantic Tailwind min-height class for sidebar navigation rows. */
export const sideRowMinHClass = (): string => (density() === "compact" ? "min-h-7" : "min-h-8");
