import { expect, test } from "nsh/test";

import { dueAtReminder } from "./reminders";

test("dueAtReminder rolls over midnight and year boundaries cleanly", () => {
  expect(dueAtReminder("2026-11-20", 9, 0, 0)).toEqual({
    date: "2026-11-20",
    time: "09:00",
  });
  expect(dueAtReminder("2026-11-20", 23, 45, 30)).toEqual({
    date: "2026-11-21",
    time: "00:15",
  });
  expect(dueAtReminder("2026-12-31", 23, 30, 60)).toEqual({
    date: "2027-01-01",
    time: "00:30",
  });
});
