import { signal } from "nsh";

/** Visual density tiers matching `ext/kanon-native/src/ui/theme.rs`. */
export type DensityMode = "comfortable" | "compact";

const currentDensity = signal<DensityMode>("comfortable");

/** Reactive active density mode. */
export const density = (): DensityMode => currentDensity();

/** Whether compact density is active. */
export const isCompact = (): boolean => currentDensity() === "compact";

/** Updates the active density mode (called by shell appearance sync). */
export function setDensityMode(next: DensityMode): void {
  currentDensity.set(next);
}

/** Parses a persisted preference value into a `DensityMode`. */
export function parseDensityMode(value: string | null | undefined): DensityMode {
  return value === "compact" ? "compact" : "comfortable";
}

/** Control minimum height in points (`32pt` comfortable, `28pt` compact). */
export const controlMinHeight = (): number => (currentDensity() === "compact" ? 28 : 32);

/** Task/list row minimum height in points (`50pt` comfortable, `42pt` compact). */
export const rowMinHeight = (): number => (currentDensity() === "compact" ? 42 : 50);

/** Sidebar nav and catalog row minimum height in points (`32pt` comfortable, `28pt` compact). */
export const sideRowMinHeight = (): number => (currentDensity() === "compact" ? 28 : 32);

/** Semantic Tailwind min-height class for buttons and inputs. */
export const controlMinHClass = (): string =>
  currentDensity() === "compact" ? "min-h-7" : "min-h-8";

/** Semantic Tailwind min-height class for sidebar navigation rows. */
export const sideRowMinHClass = (): string =>
  currentDensity() === "compact" ? "min-h-7" : "min-h-8";
