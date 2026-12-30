/** Floating local calendar date matching `ext/kanon-native/src/domain/date.rs`. */
export interface LocalDate {
  year: number;
  month: number;
  day: number;
}

const ISO_DATE_RE = /^(\d{4})-(\d{2})-(\d{2})$/;
const HH_MM_RE = /^(\d{2}):(\d{2})$/;
const WEEKDAY_LABELS = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"] as const;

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

/** Number of days in the specified Gregorian month (1-indexed). */
export function daysInMonth(year: number, month: number): number {
  const nextYear = month === 12 ? year + 1 : year;
  const nextMonth = month === 12 ? 1 : month + 1;
  return (
    daysFromCivil({ year: nextYear, month: nextMonth, day: 1 }) -
    daysFromCivil({ year, month, day: 1 })
  );
}

/** Parses a strict Gregorian `YYYY-MM-DD` string into a `LocalDate`. */
export function parseIsoDate(text: string): LocalDate | null {
  const match = ISO_DATE_RE.exec(text);
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return null;
  if (day > daysInMonth(year, month)) return null;
  return { year, month, day };
}

/** Whether `text` is a valid strict Gregorian `YYYY-MM-DD` date. */
export function isValidIsoDate(text: string): boolean {
  return parseIsoDate(text) !== null;
}

/** Parses a strict 24-hour `HH:MM` string, returning normalized `HH:MM` or `null`. */
export function parseHhMm(value: string | null | undefined): string | null {
  if (!value) return null;
  const match = HH_MM_RE.exec(value.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return `${match[1]}:${match[2]}`;
}

/** Whether `text` is a valid 24-hour `HH:MM` time. */
export function isValidHhMm(text: string): boolean {
  return parseHhMm(text) !== null;
}

/** Formats a `LocalDate` as `YYYY-MM-DD`. */
export function formatIsoDate(date: LocalDate): string {
  const y = String(date.year).padStart(4, "0");
  const m = String(date.month).padStart(2, "0");
  const d = String(date.day).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

/** Returns the date shifted by `delta` calendar days. */
export function addDays(date: LocalDate, delta: number): LocalDate {
  return civilFromDays(daysFromCivil(date) + delta);
}

/** Adds `deltaDays` to an ISO floating local date string (`YYYY-MM-DD`). */
export function addDaysIso(iso: string, deltaDays: number): string {
  const parsed = parseIsoDate(iso);
  return parsed ? formatIsoDate(addDays(parsed, deltaDays)) : iso;
}

/** Shifts `date` by `delta` months, clamping day to the target month's length. */
export function addMonths(date: LocalDate, delta: number): LocalDate {
  const total = date.year * 12 + (date.month - 1) + delta;
  const year = Math.floor(total / 12);
  const month = (((total % 12) + 12) % 12) + 1;
  const day = Math.min(date.day, daysInMonth(year, month));
  return { year, month, day };
}

/** Shifts an ISO date string by `delta` months, clamping day to the target month. */
export function addMonthsIso(iso: string, delta: number): string {
  const parsed = parseIsoDate(iso);
  return parsed ? formatIsoDate(addMonths(parsed, delta)) : iso;
}

/** ISO weekday index (`0` = Monday .. `6` = Sunday). */
export function weekday(date: LocalDate): number {
  const days = daysFromCivil(date);
  return (((days + 3) % 7) + 7) % 7;
}

/** ISO weekday index (`0` = Monday .. `6` = Sunday) for `YYYY-MM-DD`, or `null`. */
export function weekdayIso(iso: string): number | null {
  const parsed = parseIsoDate(iso);
  return parsed ? weekday(parsed) : null;
}

/** Chinese weekday header label (`周一`..`周日`). */
export function weekdayLabel(date: LocalDate): string {
  return WEEKDAY_LABELS[weekday(date)];
}

/** Short Chinese weekday label (`周一`..`周日`) for `YYYY-MM-DD`. */
export function weekdayLabelIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  return parsed ? weekdayLabel(parsed) : "";
}

/** Formats a `LocalDate` as `M月D日`. */
export function formatShortDateLabel(date: LocalDate): string {
  return `${date.month}月${date.day}日`;
}

/** Returns the month-day label (`11月20日`) for `YYYY-MM-DD`. */
export function monthDayLabelIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  return parsed ? formatShortDateLabel(parsed) : iso;
}

/** Returns the full Chinese date label (`2026年11月20日 周五`) for `YYYY-MM-DD`. */
export function longDateLabelIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  if (!parsed) return iso;
  return `${parsed.year}年${parsed.month}月${parsed.day}日 ${weekdayLabel(parsed)}`;
}

/** Returns the numeric day-of-month string (`1`..`31`) for `YYYY-MM-DD`. */
export function dayNumberIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  return parsed ? String(parsed.day) : iso;
}
