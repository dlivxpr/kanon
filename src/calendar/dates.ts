import type { SegmentedOption } from "../ui";

/** Floating local calendar date matching `ext/kanon-native/src/domain/date.rs`. */
export interface LocalDate {
  year: number;
  month: number;
  day: number;
}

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

const WEEKDAY_LABELS = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"] as const;

/** Parses a strict Gregorian `YYYY-MM-DD` string into a `LocalDate`. */
export function parseIsoDate(text: string): LocalDate | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return null;
  const maxDay = daysInMonth(year, month);
  if (day > maxDay) return null;
  return { year, month, day };
}

/** Formats a `LocalDate` as `YYYY-MM-DD`. */
export function formatIsoDate(date: LocalDate): string {
  const y = String(date.year).padStart(4, "0");
  const m = String(date.month).padStart(2, "0");
  const d = String(date.day).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

/** Formats a `LocalDate` as `M月D日`. */
export function formatShortDateLabel(date: LocalDate): string {
  return `${date.month}月${date.day}日`;
}

/** Howard Hinnant's civil-to-days conversion (epoch `1970-01-01 = 0`). */
export function daysFromCivil(date: LocalDate): number {
  const y = date.year - (date.month <= 2 ? 1 : 0);
  const era = Math.floor(y / 400);
  const yoe = y - era * 400;
  const mp = date.month + (date.month > 2 ? -3 : 9);
  const doy = Math.floor((153 * mp + 2) / 5) + date.day - 1;
  const doe = yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy;
  return era * 146097 + doe - 719468;
}

/** Inverse of `daysFromCivil`. */
export function civilFromDays(z: number): LocalDate {
  const shifted = z + 719468;
  const era = Math.floor(shifted / 146097);
  const doe = shifted - era * 146097;
  const yoe = Math.floor(
    (doe - Math.floor(doe / 1460) + Math.floor(doe / 36524) - Math.floor(doe / 146096)) / 365,
  );
  const y = yoe + era * 400;
  const doy = doe - (365 * yoe + Math.floor(yoe / 4) - Math.floor(yoe / 100));
  const mp = Math.floor((5 * doy + 2) / 153);
  const day = doy - Math.floor((153 * mp + 2) / 5) + 1;
  const month = mp + (mp < 10 ? 3 : -9);
  const year = y + (month <= 2 ? 1 : 0);
  return { year, month, day };
}

/** Returns the date shifted by `delta` calendar days. */
export function addDays(date: LocalDate, delta: number): LocalDate {
  return civilFromDays(daysFromCivil(date) + delta);
}

/** Number of days in the specified Gregorian month (1-indexed). */
export function daysInMonth(year: number, month: number): number {
  const nextYear = month === 12 ? year + 1 : year;
  const nextMonth = month === 12 ? 1 : month + 1;
  return (
    daysFromCivil({ year: nextYear, month: nextMonth, day: 1 }) -
    daysFromCivil({ year, month, day: 1 })
  );
}

/** Shifts `date` by `delta` months, clamping day to the target month's length. */
export function addMonths(date: LocalDate, delta: number): LocalDate {
  const total = date.year * 12 + (date.month - 1) + delta;
  const year = Math.floor(total / 12);
  const month = ((total % 12) + 12) % 12 + 1;
  const day = Math.min(date.day, daysInMonth(year, month));
  return { year, month, day };
}

/** ISO weekday index (`0` = Monday .. `6` = Sunday). */
export function weekday(date: LocalDate): number {
  const days = daysFromCivil(date);
  return (((days + 3) % 7) + 7) % 7;
}

/** Chinese weekday header label (`周一`..`周日`). */
export function weekdayLabel(date: LocalDate): string {
  return WEEKDAY_LABELS[weekday(date)];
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
export function stepAnchor(
  range: CalendarRange,
  anchor: LocalDate,
  direction: number,
): LocalDate {
  if (range === "month") {
    return addMonths({ year: anchor.year, month: anchor.month, day: 1 }, direction);
  }
  if (range === "week") {
    return addDays(anchor, 7 * direction);
  }
  return addDays(anchor, 3 * direction);
}
