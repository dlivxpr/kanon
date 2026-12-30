import {
  addDays,
  addMonths,
  daysFromCivil,
  daysInMonth,
  formatIsoDate,
  formatShortDateLabel,
  type LocalDate,
  parseIsoDate,
  weekday,
  weekdayLabel,
} from "../shared/date";
import type { SegmentedOption } from "../ui";

export {
  addDays,
  addMonths,
  daysFromCivil,
  daysInMonth,
  formatIsoDate,
  formatShortDateLabel,
  type LocalDate,
  parseIsoDate,
  weekday,
  weekdayLabel,
};

/** Supported calendar display ranges (`PREF_CALENDAR_RANGE`). */
export type CalendarRange = "three" | "week" | "month";

/** Range switcher options matching Kanon's `3 天 / 周 / 月` contract. */
export const CALENDAR_RANGE_OPTIONS: SegmentedOption<CalendarRange>[] = [
  { value: "three", label: "3 天", accessibilityLabel: "范围 3 天" },
  { value: "week", label: "周", accessibilityLabel: "范围 周" },
  { value: "month", label: "月", accessibilityLabel: "范围 月" },
];

/** Decodes a persisted `calendar_range` preference string. */
export function parseCalendarRange(value: string | null): CalendarRange {
  if (value === "three") return "three";
  if (value === "week") return "week";
  return "month";
}

/** Computed visible date span and column count for the calendar grid. */
export interface CalendarWindow {
  start: LocalDate;
  days: number;
  columns: number;
}

/** Distance in days from `firstWeekday` (`0` = Mon, `6` = Sun) back to row start. */
export function weekdayOffset(date: LocalDate, firstWeekday: number): number {
  return (((weekday(date) - firstWeekday) % 7) + 7) % 7;
}

/** Whole-week month window starting on `firstWeekday`. */
export function monthWindow(anchor: LocalDate, firstWeekday: number): CalendarWindow {
  const first: LocalDate = { year: anchor.year, month: anchor.month, day: 1 };
  const offset = weekdayOffset(first, firstWeekday);
  const days = daysInMonth(anchor.year, anchor.month);
  const count = Math.floor((offset + days + 6) / 7) * 7;
  return { start: addDays(first, -offset), days: count, columns: 7 };
}

/** Computes the visible day window for the active range, anchor, and week start. */
export function rangeWindow(
  range: CalendarRange,
  anchor: LocalDate,
  firstWeekday: number,
): CalendarWindow {
  if (range === "month") {
    return monthWindow(anchor, firstWeekday);
  }
  if (range === "week") {
    return {
      start: addDays(anchor, -weekdayOffset(anchor, firstWeekday)),
      days: 7,
      columns: 7,
    };
  }
  return { start: anchor, days: 3, columns: 3 };
}

/** Advances the anchor date by one range step (`direction` = `-1` or `+1`). */
export function stepAnchor(range: CalendarRange, anchor: LocalDate, direction: number): LocalDate {
  if (range === "month") {
    return addMonths({ year: anchor.year, month: anchor.month, day: 1 }, direction);
  }
  if (range === "week") {
    return addDays(anchor, 7 * direction);
  }
  return addDays(anchor, 3 * direction);
}
