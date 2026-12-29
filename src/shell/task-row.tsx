import { KanonRuntime, type TaskAggregateDto, type TaskDto } from "kanon-native";
import { computed, Text, View } from "nsh";

import {
  formatDisplayTime,
  openOrFocus,
  PREF_COMPLETION_SOUND,
  preferenceEnabled,
  requireWorkspace,
  selectTask,
  setPanelOpen,
  workspaceClock,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  Button,
  Chip,
  isCompact,
  ListRow,
  OverdueBadge,
  TaskCircle,
} from "../ui";

/** Checks whether a floating local Task is overdue at `now` (`YYYY-MM-DD HH:MM`). */
export function isTaskOverdueAt(task: TaskDto, nowDate: string, nowHhMm: string): boolean {
  if (task.status !== "todo" && task.status !== "doing") return false;
  if (!task.dueDate) return false;
  if (task.dueDate < nowDate) return true;
  if (task.dueDate > nowDate) return false;
  if (!task.dueTime) return false;
  return task.dueTime < nowHhMm;
}

/** Toggles a Task completion circle strictly `done <-> todo` and plays tone on completion. */
export function toggleTaskCircleWithSound(taskId: number): void {
  const ws = requireWorkspace();
  const updated = ws.toggleTaskCircle(taskId);
  if (updated.status === "done" && preferenceEnabled(PREF_COMPLETION_SOUND, true)) {
    KanonRuntime.playCompletionSound();
  }
}

/** Opens Task Detail for `taskId` inside the right context panel (opening panel if closed). */
export function openTaskDetail(taskId: number): void {
  selectTask(taskId);
  setPanelOpen(true);
}

/** Shared helper returning a live tracked Task aggregate by ID. */
function useLiveTask(getTaskId: () => number | null) {
  return computed<TaskAggregateDto | null>(() => {
    const id = getTaskId();
    if (id === null) return null;
    workspaceRevision();
    return workspaceInstance()?.task(id) ?? null;
  });
}

function useNowClock() {
  return computed(() => {
    const snap = workspaceClock();
    if (!snap) return { date: "2026-01-01", hhmm: "00:00" };
    return {
      date: snap.today,
      hhmm: `${String(snap.hour).padStart(2, "0")}:${String(snap.minute).padStart(2, "0")}`,
    };
  });
}

export interface TaskRowProps {
  /** Reactive or static Task identifier (safe inside virtualized `List` cells). */
  taskId: number | null;
  /** Optional override when opening Task Detail. */
  onOpen?: (taskId: number) => void;
  /** Optional override when toggling completion circle. */
  onToggle?: (taskId: number) => void;
  testID?: string;
}

/** Shared grouped-list Task row reusing `src/ui/` `TaskCircle`, `Chip`, and `OverdueBadge`. */
export function TaskRow(props: TaskRowProps) {
  const live = useLiveTask(() => props.taskId);
  const now = useNowClock();
  const title = () => live()?.task.title ?? "";
  const done = () => live()?.task.status === "done";
  const doing = () => live()?.task.status === "doing";
  const overdue = () => {
    const task = live()?.task;
    if (!task) return false;
    return isTaskOverdueAt(task, now().date, now().hhmm);
  };
  const dueText = () => {
    const task = live()?.task;
    if (!task?.dueDate) return null;
    const time = task.dueTime ? ` ${formatDisplayTime(task.dueTime)}` : "";
    return `截止 ${task.dueDate}${time}`;
  };
  const scheduledTimeText = () => {
    const time = live()?.task.scheduledTime;
    return time ? formatDisplayTime(time) : null;
  };
  const subtaskText = () => {
    const list = live()?.subtasks ?? [];
    if (list.length === 0) return null;
    const completed = list.filter((item) => item.done).length;
    return `子任务 ${completed}/${list.length}`;
  };
  const firstDoc = computed(() => {
    const id = props.taskId;
    if (id === null) return null;
    workspaceRevision();
    return workspaceInstance()?.taskCardDocuments(id, 1)[0] ?? null;
  });

  const handleToggle = () => {
    const id = props.taskId;
    if (id === null) return;
    if (props.onToggle) {
      props.onToggle(id);
    } else {
      toggleTaskCircleWithSound(id);
    }
  };

  const handleOpen = () => {
    const id = props.taskId;
    if (id === null) return;
    if (props.onOpen) {
      props.onOpen(id);
    } else {
      openTaskDetail(id);
    }
  };

  return (
    <ListRow
      testID={props.testID}
      class={`items-start ${isCompact() ? "pt-2" : "pt-3"}`}
    >
      <View class="pt-0.5">
        <TaskCircle
          checked={done()}
          label={`完成 ${title()}`}
          onToggle={handleToggle}
        />
      </View>
      <View class="min-w-0 flex-1 gap-1">
        <View class="flex-row items-center gap-2">
          <BareButton
            accessibilityLabel={`打开任务 ${title()}`}
            onPress={handleOpen}
            class="items-center rounded-sm focus-visible:outline-2 focus-visible:outline-accent-ink"
          >
            <Text
              style={{ numberOfLines: 1 }}
              class={`text-sm ${done() ? "text-fg-muted line-through" : "text-fg-primary"}`}
            >
              {title()}
            </Text>
          </BareButton>
          <If when={overdue()}>
            <OverdueBadge />
          </If>
          <If when={doing()}>
            <Chip label="进行中" tone="info" />
          </If>
        </View>
        <View class="flex-row flex-wrap items-center gap-2">
          <If when={dueText()}>
            {(label) => (
              <Text
                class={`text-[11px] tabular-nums ${overdue() ? "text-accent" : "text-fg-muted"}`}
              >
                {label()}
              </Text>
            )}
          </If>
          <If when={live()?.project}>
            {(proj) => (
              <View class="flex-row items-center gap-1">
                <View
                  style={{ backgroundColor: proj().color }}
                  class="size-1.75 rounded-full"
                />
                <Text class="text-[11px] text-fg-muted">{proj().name}</Text>
              </View>
            )}
          </If>
          <If when={firstDoc()}>
            {(doc) => (
              <Button
                variant="ghost"
                size="sm"
                label={doc().title}
                accessibilityLabel={`关联文档 ${doc().title}`}
                class="min-h-5.5 px-2 py-0.5"
                onPress={() => openOrFocus({ kind: "document", id: doc().id })}
              />
            )}
          </If>
          <If when={subtaskText()}>
            {(label) => <Text class="text-[11px] text-fg-muted tabular-nums">{label()}</Text>}
          </If>
          <If when={live()?.task.priority === "high"}>
            <Text class="text-[11px] text-warning">高优先级</Text>
          </If>
          <Each of={live()?.tags ?? []} key={(tag) => tag.id}>
            {(tag) => <Chip label={`#${tag().name}`} tone="info" />}
          </Each>
        </View>
      </View>
      <If when={scheduledTimeText()}>
        {(time) => (
          <Text class="text-xs text-fg-muted tabular-nums">{time()}</Text>
        )}
      </If>
    </ListRow>
  );
}

export interface MiniTaskRowProps {
  /** Task identifier (safe to update reactively inside virtualized `List` cells). */
  taskId: number | null;
  testID?: string;
}

/** Compact Task row used inside the right context panel's Task Overview list. */
export function MiniTaskRow(props: MiniTaskRowProps) {
  const live = useLiveTask(() => props.taskId);
  const now = useNowClock();
  const title = () => live()?.task.title ?? "";
  const done = () => live()?.task.status === "done";
  const overdue = () => {
    const task = live()?.task;
    if (!task) return false;
    return isTaskOverdueAt(task, now().date, now().hhmm);
  };

  return (
    <View
      testID={props.testID}
      class="flex-row items-center gap-2 rounded-(--radius-row) px-2 py-1.5 hover:bg-control-bg"
    >
      <TaskCircle
        checked={done()}
        label={`完成 ${title()}`}
        onToggle={() => {
          if (props.taskId !== null) toggleTaskCircleWithSound(props.taskId);
        }}
      />
      <BareButton
        accessibilityLabel={`打开任务 ${title()}`}
        onPress={() => {
          if (props.taskId !== null) openTaskDetail(props.taskId);
        }}
        class="min-w-0 flex-1 flex-row items-center gap-1 rounded-sm focus-visible:outline-2 focus-visible:outline-accent-ink"
      >
        <Text
          style={{ numberOfLines: 1 }}
          class={`text-[13px] ${done() ? "text-fg-muted line-through" : "text-fg-primary"}`}
        >
          {title()}
        </Text>
        <If when={overdue()}>
          <OverdueBadge />
        </If>
      </BareButton>
    </View>
  );
}
