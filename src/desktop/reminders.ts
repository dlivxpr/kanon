import { cleanup, effect, Notifications } from "nsh";

import { PREF_DAILY_DIGEST, PREF_DIGEST_TIME, PREF_DUE_REMINDER } from "../store/shell";
import { workspaceClock, workspaceInstance } from "../store/workspace";

export const DEFAULT_DIGEST_TIME = "09:00";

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

function parseHhMm(value: string | null): string | null {
  if (!value) return null;
  const match = /^(\d{2}):(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return `${match[1]}:${match[2]}`;
}

function addDaysIso(dateStr: string, days: number): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr);
  if (!match) return dateStr;
  const date = new Date(Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3]) + days));
  const y = String(date.getUTCFullYear()).padStart(4, "0");
  const m = String(date.getUTCMonth() + 1).padStart(2, "0");
  const d = String(date.getUTCDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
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
export async function checkAndSendReminders(lastSentKey?: { value: string | null }): Promise<boolean> {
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
  const activeTasks = [...groups.overdue, ...groups.today, ...groups.upcoming, ...groups.inbox, ...groups.unscheduled];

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
      id: `kanon-digest-${snap.today}`,
      title: "晨间概览",
      body: `今天有 ${taskCount} 项任务、${milestoneCount} 个项目里程碑。`,
    });
    delivered = true;
  }

  if (targetDue) {
    for (const item of activeTasks) {
      const task = item.task;
      if (task.dueDate === targetDue.date && task.dueTime === targetDue.time) {
        await Notifications.show({
          id: `kanon-due-${task.id}-${targetDue.date}`,
          title: "任务到期提醒",
          body: `${task.title} · 截止 ${targetDue.date} ${targetDue.time}`,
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
