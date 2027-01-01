import { expect, test } from "nsh/test";

import { dueAtReminder, parseNotificationPress } from "./reminders";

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

test("parseNotificationPress routes digest, due-task body, view, and complete presses", () => {
  expect(parseNotificationPress({ id: "kanon-digest-2026-11-20", action: null })).toEqual({
    kind: "digest",
  });
  expect(parseNotificationPress({ id: "kanon-due-42-2026-11-20", action: null })).toEqual({
    kind: "dueTask",
    taskId: 42,
    action: "view",
  });
  expect(parseNotificationPress({ id: "kanon-due-42-2026-11-20", action: "view" })).toEqual({
    kind: "dueTask",
    taskId: 42,
    action: "view",
  });
  expect(parseNotificationPress({ id: "kanon-due-42-2026-11-20", action: "complete" })).toEqual({
    kind: "dueTask",
    taskId: 42,
    action: "complete",
  });
  expect(parseNotificationPress({ id: "kanon-due-42-2026-11-20", action: "snooze" })).toBeNull();
  expect(parseNotificationPress({ id: "kanon-digest-2026-11-20", action: "snooze" })).toBeNull();
  expect(parseNotificationPress({ id: "kanon-due-abc-2026-11-20", action: null })).toBeNull();
  expect(parseNotificationPress({ id: "other-app-1", action: null })).toBeNull();
});
