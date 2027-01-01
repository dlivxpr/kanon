import { cleanup, effect, type NotificationPress, Notifications } from "nsh";

import kanonIcon from "../../assets/kanon.svg";
import { addDaysIso, parseHhMm } from "../shared/date";
import { PREF_DAILY_DIGEST, PREF_DIGEST_TIME, PREF_DUE_REMINDER } from "../store/shell";
import { workspaceClock, workspaceInstance } from "../store/workspace";

export const DEFAULT_DIGEST_TIME = "09:00";
export const DIGEST_NOTIFICATION_PREFIX = "kanon-digest-";
export const DUE_NOTIFICATION_PREFIX = "kanon-due-";
export const DUE_ACTION_COMPLETE = "complete";
export const DUE_ACTION_VIEW = "view";
export const DUE_ACTION_COMPLETE_LABEL = "标记完成";
export const DUE_ACTION_VIEW_LABEL = "查看任务";

const DUE_NOTIFICATION_ID_RE = /^kanon-due-(\d+)-\d{4}-\d{2}-\d{2}$/;

export type ParsedNotificationPress =
  { kind: "digest" } | { kind: "dueTask"; taskId: number; action: "complete" | "view" };

export interface NotificationPressHandlers {
  /** Activates the main window and navigates to the Today view. */
  openToday: () => void;
  /** Activates the main window and opens Task Detail for `taskId`. */
  openTask: (taskId: number) => void;
  /** Marks `taskId` completed through the shared completion flow. */
  completeTask: (taskId: number) => void;
}

/**
 * Parses a desktop notification press payload into a typed Kanon routing
 * action, returning `null` for unknown IDs or unsupported actions.
 */
export function parseNotificationPress(press: NotificationPress): ParsedNotificationPress | null {
  if (press.id.startsWith(DIGEST_NOTIFICATION_PREFIX)) {
    return press.action === null ? { kind: "digest" } : null;
  }
  const dueMatch = DUE_NOTIFICATION_ID_RE.exec(press.id);
  if (!dueMatch) {
    return null;
  }
  const taskId = Number(dueMatch[1]);
  if (!Number.isSafeInteger(taskId) || taskId <= 0) {
    return null;
  }
  if (press.action === DUE_ACTION_COMPLETE) {
    return { kind: "dueTask", taskId, action: "complete" };
  }
  if (press.action === null || press.action === DUE_ACTION_VIEW) {
    return { kind: "dueTask", taskId, action: "view" };
  }
  return null;
}

/**
 * Routes a single `NotificationPress` payload through `handlers`.
 * Returns `true` when the payload matched a known Kanon notification.
 */
export function dispatchNotificationPress(
  press: NotificationPress,
  handlers: NotificationPressHandlers,
): boolean {
  const parsed = parseNotificationPress(press);
  if (!parsed) return false;
  if (parsed.kind === "digest") {
    handlers.openToday();
    return true;
  }
  if (parsed.action === "complete") {
    handlers.completeTask(parsed.taskId);
    return true;
  }
  handlers.openTask(parsed.taskId);
  return true;
}

/**
 * Registers the desktop `Notifications.on("press")` router on the current
 * reactive owner and returns a disposer.
 */
export function registerNotificationPressHandler(handlers: NotificationPressHandlers): () => void {
  const stop = Notifications.on("press", (press) => {
    dispatchNotificationPress(press, handlers);
  });
  const dispose = () => {
    if (typeof stop === "function") {
      stop();
    }
  };
  cleanup(dispose);
  return dispose;
}

function parseLeadMinutes(value: string | null): number | null {
  switch (value) {
    case "0m":
      return 0;
    case "15m":
      return 15;
    case "30m":
      return 30;
    case "60m":
      return 60;
    default:
      return null;
  }
}

/**
 * Computes the target due floating local `{ date, time }` that should trigger
 * a reminder when the clock reads `(date, hour, minute)` with `leadMinutes` notice.
 * Correctly rolls over midnight and year boundaries.
 */
export function dueAtReminder(
  date: string,
  hour: number,
  minute: number,
  leadMinutes: number,
): { date: string; time: string } {
  const totalMinutes = hour * 60 + minute + leadMinutes;
  const dayOffset = Math.floor(totalMinutes / 1440);
  const targetHour = Math.floor((totalMinutes % 1440) / 60);
  const targetMinute = totalMinutes % 60;
  return {
    date: addDaysIso(date, dayOffset),
    time: `${String(targetHour).padStart(2, "0")}:${String(targetMinute).padStart(2, "0")}`,
  };
}

/**
 * Evaluates and dispatches due morning digest and Task due-time notifications
 * against the active workspace's current floating local clock.
 */
export async function checkAndSendReminders(lastSentKey?: {
  value: string | null;
}): Promise<boolean> {
  const ws = workspaceInstance();
  if (!ws) return false;

  const digestEnabled = ws.preference(PREF_DAILY_DIGEST) === "true";
  const digestTime = digestEnabled
    ? (parseHhMm(ws.preference(PREF_DIGEST_TIME)) ?? DEFAULT_DIGEST_TIME)
    : null;
  const lead = parseLeadMinutes(ws.preference(PREF_DUE_REMINDER));

  if (digestTime === null && lead === null) {
    return false;
  }

  const snap = ws.clockSnapshot();
  if (lastSentKey && lastSentKey.value === snap.now) {
    return false;
  }
  if (lastSentKey) {
    lastSentKey.value = snap.now;
  }

  const currentHhMm = `${String(snap.hour).padStart(2, "0")}:${String(snap.minute).padStart(2, "0")}`;
  const sendDigest = digestTime === currentHhMm;
  const targetDue = lead !== null ? dueAtReminder(snap.today, snap.hour, snap.minute, lead) : null;

  if (!sendDigest && !targetDue) {
    return false;
  }

  const permission = await Notifications.permission();
  if (permission !== "granted") {
    return false;
  }

  const groups = ws.taskGroups(null);
  const activeTasks = [
    ...groups.overdue,
    ...groups.today,
    ...groups.upcoming,
    ...groups.inbox,
    ...groups.unscheduled,
  ];

  let delivered = false;
  if (sendDigest) {
    const taskCount = activeTasks.filter(
      (item) => item.task.scheduledDate === snap.today || item.task.dueDate === snap.today,
    ).length;
    const projects = ws.projects();
    const milestoneCount = projects.reduce((sum, project) => {
      return sum + ws.milestones(project.id).filter((m) => m.targetDate === snap.today).length;
    }, 0);
    await Notifications.show({
      id: `${DIGEST_NOTIFICATION_PREFIX}${snap.today}`,
      title: "晨间概览",
      body: `今天有 ${taskCount} 项任务、${milestoneCount} 个项目里程碑。`,
      icon: kanonIcon,
    });
    delivered = true;
  }

  if (targetDue) {
    for (const item of activeTasks) {
      const task = item.task;
      if (task.dueDate === targetDue.date && task.dueTime === targetDue.time) {
        await Notifications.show({
          id: `${DUE_NOTIFICATION_PREFIX}${task.id}-${targetDue.date}`,
          title: "任务到期提醒",
          body: `${task.title} · 截止 ${targetDue.date} ${targetDue.time}`,
          icon: kanonIcon,
          actions: [
            { id: DUE_ACTION_COMPLETE, label: DUE_ACTION_COMPLETE_LABEL },
            { id: DUE_ACTION_VIEW, label: DUE_ACTION_VIEW_LABEL },
          ],
        });
        delivered = true;
      }
    }
  }

  return delivered;
}

/**
 * Starts the clock-driven reminder watcher on the current reactive owner.
 * Polls every 10 seconds and deduplicates per floating local minute.
 */
export function startReminderWatcher(): () => void {
  const lastSentKey = { value: null as string | null };
  const tick = () => {
    void checkAndSendReminders(lastSentKey);
  };
  const timerId = setInterval(tick, 10_000);

  // Check immediately whenever the workspace clock updates (wake or manual advance).
  effect(() => {
    const snap = workspaceClock();
    if (snap) {
      tick();
    }
  });

  const dispose = () => {
    clearInterval(timerId);
  };
  cleanup(dispose);
  return dispose;
}
