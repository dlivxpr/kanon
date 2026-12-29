const WEEKDAY_LABELS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"] as const;

const ISO_DATE_RE = /^(\d{4})-(\d{2})-(\d{2})$/;

export interface CalendarDateParts {
  year: number;
  month: number;
  day: number;
}

/** Parses a floating local calendar date (`YYYY-MM-DD`) without host timezone drift. */
export function parseIsoDate(iso: string): CalendarDateParts | null {
  const match = ISO_DATE_RE.exec(iso);
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const probe = new Date(Date.UTC(year, month - 1, day));
  if (
    probe.getUTCFullYear() !== year ||
    probe.getUTCMonth() !== month - 1 ||
    probe.getUTCDate() !== day
  ) {
    return null;
  }
  return { year, month, day };
}

/** Formats calendar date parts as `YYYY-MM-DD`. */
export function formatIsoDate(parts: CalendarDateParts): string {
  const y = String(parts.year).padStart(4, "0");
  const m = String(parts.month).padStart(2, "0");
  const d = String(parts.day).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

/** Adds `deltaDays` to an ISO floating local date using pure UTC civil math. */
export function addDaysIso(iso: string, deltaDays: number): string {
  const parsed = parseIsoDate(iso);
  if (!parsed) return iso;
  const next = new Date(Date.UTC(parsed.year, parsed.month - 1, parsed.day + deltaDays));
  return formatIsoDate({
    year: next.getUTCFullYear(),
    month: next.getUTCMonth() + 1,
    day: next.getUTCDate(),
  });
}

/** Returns the short Chinese weekday label (`周一`..`周日`) for `YYYY-MM-DD`. */
export function weekdayLabelIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  if (!parsed) return "";
  const utcDay = new Date(Date.UTC(parsed.year, parsed.month - 1, parsed.day)).getUTCDay();
  return WEEKDAY_LABELS[utcDay];
}

/** Returns the full Chinese date label (`2026年11月20日 周五`) for `YYYY-MM-DD`. */
export function longDateLabelIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  if (!parsed) return iso;
  const weekday = weekdayLabelIso(iso);
  return `${parsed.year}年${parsed.month}月${parsed.day}日 ${weekday}`;
}

/** Returns the month-day label (`11月20日`) for `YYYY-MM-DD`. */
export function monthDayLabelIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  if (!parsed) return iso;
  return `${parsed.month}月${parsed.day}日`;
}

/** Returns the numeric day-of-month string (`1`..`31`) for `YYYY-MM-DD`. */
export function dayNumberIso(iso: string): string {
  const parsed = parseIsoDate(iso);
  return parsed ? String(parsed.day) : iso;
}
