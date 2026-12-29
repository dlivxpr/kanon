import type { TaskAggregateDto } from "kanon-native";
import { computed, List, Scroll, signal, Text, View } from "nsh";

import {
  isTaskOverdueAt,
  openTaskDetail,
  TaskRow,
  toggleTaskCircleWithSound,
} from "../shell/task-row";
import {
  formatDisplayTime,
  workspaceClock,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  EmptyState,
  OverdueBadge,
  SegmentedControl,
  TaskCircle,
  type SegmentedOption,
} from "../ui";

type UpcomingMode = "list" | "board";

const MODE_OPTIONS: SegmentedOption<UpcomingMode>[] = [
  { value: "list", label: "列表", accessibilityLabel: "视图 列表" },
  { value: "board", label: "看板", accessibilityLabel: "视图 看板" },
];

const WEEKDAY_LABELS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"] as const;

function formatLongDate(iso: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!match) return iso;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const utcDay = new Date(Date.UTC(year, month - 1, day)).getUTCDay();
  return `${year}年${month}月${day}日 ${WEEKDAY_LABELS[utcDay]}`;
}

interface DayGroup {
  date: string;
  items: TaskAggregateDto[];
}

type UpcomingRow =
  | { kind: "header"; key: string; date: string; count: number }
  | { kind: "task"; key: string; taskId: number };

function groupByDay(tasks: TaskAggregateDto[]): DayGroup[] {
  const map = new Map<string, TaskAggregateDto[]>();
  for (const agg of tasks) {
    const date = agg.task.scheduledDate;
    if (!date) continue;
    const bucket = map.get(date);
    if (bucket) {
      bucket.push(agg);
    } else {
      map.set(date, [agg]);
    }
  }
  const dates = Array.from(map.keys()).sort();
  return dates.map((date) => ({ date, items: map.get(date)! }));
}

function flattenDays(days: DayGroup[]): UpcomingRow[] {
  const rows: UpcomingRow[] = [];
  for (const group of days) {
    rows.push({
      kind: "header",
      key: `hdr-${group.date}`,
      date: group.date,
      count: group.items.length,
    });
    for (const agg of group.items) {
      rows.push({
        kind: "task",
        key: `task-${agg.task.id}`,
        taskId: agg.task.id,
      });
    }
  }
  return rows;
}

function BoardCard(props: { taskId: number }) {
  const live = computed<TaskAggregateDto | null>(() => {
    workspaceRevision();
    return workspaceInstance()?.task(props.taskId) ?? null;
  });
  const now = computed(() => {
    const snap = workspaceClock();
    if (!snap) return { date: "2026-01-01", hhmm: "00:00" };
    return {
      date: snap.today,
      hhmm: `${String(snap.hour).padStart(2, "0")}:${String(snap.minute).padStart(2, "0")}`,
    };
  });
  const title = () => live()?.task.title ?? "";
  const done = () => live()?.task.status === "done";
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
  const subtaskText = () => {
    const list = live()?.subtasks ?? [];
    if (list.length === 0) return null;
    const completed = list.filter((item) => item.done).length;
    return `子任务 ${completed}/${list.length}`;
  };

  return (
    <View class="gap-2 rounded-(--radius-row) border border-border-subtle bg-card p-2.5">
      <View class="flex-row items-center gap-2">
        <TaskCircle
          checked={done()}
          label={`完成 ${title()}`}
          onToggle={() => toggleTaskCircleWithSound(props.taskId)}
        />
        <BareButton
          accessibilityLabel={`打开任务 ${title()}`}
          onPress={() => openTaskDetail(props.taskId)}
          class="min-w-0 flex-1 items-start rounded-sm focus-visible:outline-2 focus-visible:outline-accent-ink"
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
      </View>
      <View class="flex-row flex-wrap items-center gap-2">
        <If when={dueText()}>
          {(label) => (
            <Text
              class={`text-[11px] tabular-nums ${overdue() ? "text-danger" : "text-fg-muted"}`}
            >
              {label()}
            </Text>
          )}
        </If>
        <If when={subtaskText()}>
          {(label) => (
            <Text class="text-[11px] text-fg-muted tabular-nums">{label()}</Text>
          )}
        </If>
        <If when={live()?.task.priority === "high"}>
          <Text class="text-[11px] text-warning">高优先级</Text>
        </If>
      </View>
    </View>
  );
}

function UpcomingHeaderRow(props: { row: () => UpcomingRow }) {
  const dateLabel = () => {
    const r = props.row();
    return r.kind === "header" ? formatLongDate(r.date) : "";
  };
  const countLabel = () => {
    const r = props.row();
    return r.kind === "header" ? `${r.count} 项` : "";
  };

  return (
    <View class="flex-row items-center justify-between pt-3">
      <Text role="header" class="text-lg font-semibold text-fg-primary">
        {dateLabel()}
      </Text>
      <Text class="text-xs text-fg-muted tabular-nums">{countLabel()}</Text>
    </View>
  );
}

function UpcomingTaskCell(props: { row: () => UpcomingRow }) {
  const taskId = () => {
    const r = props.row();
    return r.kind === "task" ? r.taskId : null;
  };
  return <TaskRow taskId={taskId()} />;
}

function UpcomingListMode(props: { days: DayGroup[] }) {
  const rows = computed<UpcomingRow[]>(() => flattenDays(props.days));

  return (
    <List
      testID="upcoming-list"
      each={rows()}
      keyExtractor={(row) => row.key}
      estimatedItemSize={48}
      contentClass="px-5 pb-5 gap-1"
      class="min-h-0 flex-1"
    >
      {(row) => {
        const kind = computed(() => row().kind);
        return (
          <View class="mx-auto w-full max-w-[860px]">
            <If when={kind() === "header"} else={<UpcomingTaskCell row={row} />}>
              <UpcomingHeaderRow row={row} />
            </If>
          </View>
        );
      }}
    </List>
  );
}

function BoardColumn(props: { group: DayGroup }) {
  return (
    <View class="min-h-[245px] min-w-[152px] flex-1 gap-1 rounded-(--radius-card) bg-panel-subtle p-2.5">
      <View class="flex-row items-center justify-between px-1 pb-1">
        <Text class="text-[13px] font-semibold text-fg-primary">
          {formatLongDate(props.group.date)}
        </Text>
        <Text class="text-xs text-fg-muted tabular-nums">
          {String(props.group.items.length)}
        </Text>
      </View>
      <View class="gap-2">
        <Each of={props.group.items} key={(agg) => agg.task.id}>
          {(agg) => <BoardCard taskId={agg().task.id} />}
        </Each>
      </View>
    </View>
  );
}

function UpcomingBoardMode(props: { days: DayGroup[] }) {
  return (
    <Scroll testID="upcoming-board" horizontal={true} class="flex-1">
      <View class="flex-row items-stretch gap-3 p-5">
        <Each of={props.days} key={(group) => group.date}>
          {(group) => <BoardColumn group={group()} />}
        </Each>
      </View>
    </Scroll>
  );
}

/** Pure TSX Upcoming multi-day scheduled Task stream driven by the workspace clock. */
export function UpcomingView() {
  const mode = signal<UpcomingMode>("list");
  const days = computed<DayGroup[]>(() => {
    workspaceRevision();
    workspaceClock();
    const list = workspaceInstance()?.upcomingTasks() ?? [];
    return groupByDay(list);
  });

  return (
    <View class="min-h-0 flex-1 flex-col">
      <View class="mx-auto w-full max-w-[860px] flex-row items-center justify-between px-5 pt-5 pb-2">
        <Text class="text-[28px] font-bold text-fg-primary">即将到来</Text>
        <SegmentedControl
          label="即将到来视图"
          kind="track"
          options={MODE_OPTIONS}
          value={mode()}
          onChange={mode.set}
        />
      </View>
      <If
        when={days().length > 0}
        else={
          <EmptyState
            title="没有即将到来的任务"
            hint="在任务详情或「今天」视图把任务排期到明天之后。"
          />
        }
      >
        <If
          when={mode() === "list"}
          else={<UpcomingBoardMode days={days()} />}
        >
          <UpcomingListMode days={days()} />
        </If>
      </If>
    </View>
  );
}
