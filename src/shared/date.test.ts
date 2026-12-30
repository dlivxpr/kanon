import { expect, test } from "nsh/test";

import { monthWindow, rangeWindow, stepAnchor } from "../calendar/dates";
import {
  addDaysIso,
  addMonthsIso,
  daysInMonth,
  isValidHhMm,
  isValidIsoDate,
  longDateLabelIso,
  parseHhMm,
  parseIsoDate,
  weekdayIso,
  weekdayLabelIso,
} from "./date";

test("date: strict Gregorian validation, leap years, and HH:MM parsing", () => {
  expect(isValidIsoDate("2024-02-29")).toBe(true);
  expect(isValidIsoDate("2026-02-29")).toBe(false);
  expect(isValidIsoDate("2026-13-01")).toBe(false);
  expect(parseIsoDate("2026-11-20")).toEqual({ year: 2026, month: 11, day: 20 });
  expect(daysInMonth(2024, 2)).toBe(29);
  expect(daysInMonth(2026, 2)).toBe(28);

  expect(isValidHhMm("00:00")).toBe(true);
  expect(isValidHhMm("23:59")).toBe(true);
  expect(isValidHhMm("24:00")).toBe(false);
  expect(parseHhMm(" 09:30 ")).toBe("09:30");
  expect(parseHhMm("9:30")).toBeNull();
});

test("date: civil arithmetic and localized labels without timezone drift", () => {
  expect(addDaysIso("2026-12-31", 1)).toBe("2027-01-01");
  expect(addDaysIso("2026-03-01", -1)).toBe("2026-02-28");
  expect(addMonthsIso("2026-01-31", 1)).toBe("2026-02-28");
  expect(addMonthsIso("2024-01-31", 1)).toBe("2024-02-29");
  expect(weekdayIso("2026-11-20")).toBe(4);
  expect(weekdayLabelIso("2026-11-20")).toBe("周五");
  expect(longDateLabelIso("2026-11-20")).toBe("2026年11月20日 周五");
});

test("calendar dates: month/week/three-day windows and stepping", () => {
  const anchor = { year: 2026, month: 11, day: 20 };
  const month = monthWindow(anchor, 0);
  expect(month.columns).toBe(7);
  expect(month.days % 7).toBe(0);
  expect(rangeWindow("three", anchor, 0).days).toBe(3);
  expect(rangeWindow("week", anchor, 0).days).toBe(7);
  expect(stepAnchor("month", anchor, 1)).toEqual({ year: 2026, month: 12, day: 1 });
  expect(stepAnchor("three", anchor, -1)).toEqual({ year: 2026, month: 11, day: 17 });
});
