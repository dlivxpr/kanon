import type { MilestoneDto, ProjectDto, TaskAggregateDto } from "kanon-native";
import { computed, Scroll, signal, Text, untracked, View, type InputRef } from "nsh";

import { openTaskDetail } from "../shell/task-row";
import {
  formatDisplayTime,
  liveProjects,
  openOrFocus,
  PREF_CALENDAR_RANGE,
  PREF_WEEK_START,
  preference,
  requireWorkspace,
  taskGroups,
  workspaceInstance,
  workspaceRevision,
  workspaceToday,
} from "../store";
import {
  BareButton,
  Button,
  Icon,
  PanelIconButton,
  SegmentedControl,
  SubmitField,
} from "../ui";
import {
  addDays,
  CALENDAR_RANGE_OPTIONS,
  formatIsoDate,
  formatShortDateLabel,
  parseCalendarRange,
  parseIsoDate,
  rangeWindow,
  stepAnchor,
  weekdayLabel,
  type CalendarRange,
  type CalendarWindow,
  type LocalDate,
} from "./dates";

interface CalendarMilestone {
  project: ProjectDto;
  milestone: MilestoneDto;
}

interface CalendarPlan {
  scheduled: Record<string, TaskAggregateDto[]>;
  dueOnly: Record<string, TaskAggregateDto[]>;
  milestones: Record<string, CalendarMilestone[]>;
}

interface DayDescriptor {
  date: string;
  day: number;
  inMonth: boolean;
}

function compareOptionalTime(a: string | null, b: string | null): number {
  if (a === b) return 0;
  if (a === null) return 1;
  if (b === null) return -1;
  return a < b ? -1 : 1;
}

function buildCalendarPlan(): CalendarPlan {
  const scheduled: Record<string, TaskAggregateDto[]> = {};
  const dueOnly: Record<string, TaskAggregateDto[]> = {};
  const milestones: Record<string, CalendarMilestone[]> = {};

  const groups = taskGroups(null);
  if (groups) {
    const liveBuckets = [
      groups.overdue,
      groups.today,
      groups.upcoming,
      groups.inbox,
      groups.unscheduled,
      groups.done,
    ];
    for (const bucket of liveBuckets) {
      for (const aggregate of bucket) {
        const task = aggregate.task;
        if (task.status === "cancelled") continue;
        if (task.scheduledDate !== null) {
          (scheduled[task.scheduledDate] ??= []).push(aggregate);
        } else if (task.dueDate !== null) {
          (dueOnly[task.dueDate] ??= []).push(aggregate);
        }
      }
    }
  }

  for (const rows of Object.values(scheduled)) {
    rows.sort((a, b) => compareOptionalTime(a.task.scheduledTime, b.task.scheduledTime));
  }
  for (const rows of Object.values(dueOnly)) {
    rows.sort((a, b) => compareOptionalTime(a.task.dueTime, b.task.dueTime));
  }

  const ws = workspaceInstance();
  if (ws) {
    for (const project of liveProjects()) {
      for (const milestone of ws.milestones(project.id)) {
        if (milestone.targetDate !== null) {
          (milestones[milestone.targetDate] ??= []).push({ project, milestone });
        }
      }
    }
  }

  return { scheduled, dueOnly, milestones };
}

function RangeSwitch(props: {
  value: CalendarRange;
  onChange: (next: CalendarRange) => void;
}) {
  return (
    <SegmentedControl
      testID="calendar-range"
      label="日历范围"
      kind="pills"
      options={CALENDAR_RANGE_OPTIONS}
      value={props.value}
      onChange={props.onChange}
    />
  );
}

function PeriodBar(props: {
  label: string;
  onPrev: () => void;
  onNext: () => void;
}) {
  return (
    <View class="flex-row items-center justify-between">
      <Text
        testID="calendar-period-label"
        class="text-[15px] font-semibold text-fg-primary tabular-nums"
      >
        {props.label}
      </Text>
      <View class="flex-row items-center gap-1">
        <PanelIconButton icon="left" label="上一期" onPress={props.onPrev} />
        <PanelIconButton icon="right" label="下一期" onPress={props.onNext} />
      </View>
    </View>
  );
}

function WeekdayRow(props: { window: CalendarWindow }) {
  const headers = computed(() => {
    const { start, columns } = props.window;
    const list: { offset: number; label: string }[] = [];
    for (let offset = 0; offset < columns; offset += 1) {
      list.push({ offset, label: weekdayLabel(addDays(start, offset)) });
    }
    return list;
  });

  return (
    <View
      testID="calendar-weekdays"
      style={{
        display: "grid",
        gridTemplateColumns: `repeat(${props.window.columns}, minmax(0, 1fr))`,
        columnGap: 3,
      }}
      class="pb-1"
    >
      <Each of={headers()} key={(item) => item.offset}>
        {(item) => (
          <Text class="text-center text-xs text-fg-muted">{item().label}</Text>
        )}
      </Each>
    </View>
  );
}

function TaskEventChip(props: {
  aggregate: TaskAggregateDto;
  dueFlag: boolean;
}) {
  const task = () => props.aggregate.task;
  const done = () => task().status === "done";
  const timeText = () => {
    const raw = props.dueFlag ? task().dueTime : task().scheduledTime;
    return raw ? formatDisplayTime(raw) : null;
  };

  return (
    <BareButton
      accessibilityLabel={`打开任务 ${task().title}`}
      onPress={() => openTaskDetail(task().id)}
      activeStyle={{ opacity: 0.8 }}
      class={`w-full flex-row items-center gap-1 rounded px-1 py-0.5 ${
        props.dueFlag
          ? "bg-warning-soft"
          : "bg-control-bg hover:bg-control-hover"
      } focus-visible:outline-2 focus-visible:outline-accent-ink`}
    >
      <If when={props.dueFlag}>
        <Text class="text-[10px] text-warning">截止 </Text>
      </If>
      <Text
        style={{ numberOfLines: 1 }}
        class={`min-w-0 flex-1 text-[11px] ${
          done() ? "text-fg-muted line-through" : "text-fg-body"
        }`}
      >
        {task().title}
      </Text>
      <If when={timeText()}>
        {(time) => (
          <Text class="text-[10px] text-fg-muted tabular-nums">{time()}</Text>
        )}
      </If>
    </BareButton>
  );
}

function MilestoneEventChip(props: {
  project: ProjectDto;
  milestone: MilestoneDto;
}) {
  return (
    <BareButton
      accessibilityLabel={`里程碑 ${props.milestone.title} · ${props.project.name}`}
      onPress={() => openOrFocus({ kind: "project", id: props.project.id })}
      activeStyle={{ opacity: 0.8 }}
      class="w-full flex-row items-center gap-1 rounded bg-info-soft px-1 py-0.5 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
    >
      <Icon name="diamond" size={10} color="info" />
      <Text
        style={{ numberOfLines: 1 }}
        class="min-w-0 flex-1 text-[11px] text-fg-body"
      >
        {props.milestone.title}
      </Text>
    </BareButton>
  );
}

function DayQuickAddRow(props: {
  date: string;
  onDone: () => void;
  onCancel: () => void;
}) {
  const draft = signal("");
  let fieldRef: InputRef | undefined;

  const submit = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;
    const created = requireWorkspace().createTask({
      title: trimmed,
      scheduledDate: props.date,
    });
    props.onDone();
    openTaskDetail(created.task.id);
  };

  return (
    <View
      testID={`calendar-add-${props.date}`}
      class="flex-row items-center gap-1 pt-1"
    >
      <SubmitField
        ref={(node) => (fieldRef = node)}
        placeholder="添加任务，回车保存"
        accessibilityLabel="添加任务，回车保存"
        value={draft()}
        class="flex-1"
        onChange={(e) => draft.set(e.value)}
        onSubmit={submit}
      />
      <If when={draft().trim().length > 0}>
        <Button
          testID="calendar-add-submit"
          variant="positive"
          size="sm"
          label="添加"
          onPress={() => {
            fieldRef?.commitComposition?.();
            submit(draft());
          }}
        />
      </If>
      <PanelIconButton icon="close" label="取消添加" onPress={props.onCancel} />
    </View>
  );
}

function DayCell(props: {
  descriptor: DayDescriptor;
  plan: CalendarPlan;
  todayDate: string;
  selectedDate: string | null;
  onToggleSelect: (date: string) => void;
  onClearSelect: () => void;
}) {
  const date = () => props.descriptor.date;
  const isToday = () => date() === props.todayDate;
  const isSelected = () => props.selectedDate === date();
  const scheduled = () => props.plan.scheduled[date()] ?? [];
  const dueOnly = () => props.plan.dueOnly[date()] ?? [];
  const milestones = () => props.plan.milestones[date()] ?? [];

  return (
    <View
      testID={`calendar-day-${date()}`}
      class={`min-h-19 gap-1 rounded-(--radius-row) border border-border-subtle p-1.5 ${
        isSelected() ? "bg-accent-soft" : "bg-card"
      }`}
    >
      <BareButton
        accessibilityLabel={`${date()} 添加任务`}
        onPress={() => props.onToggleSelect(date())}
        activeStyle={{ opacity: 0.8 }}
        class={`size-5.5 items-center justify-center rounded-full ${
          isToday() ? "bg-accent" : "bg-transparent hover:bg-control-bg"
        } focus-visible:outline-2 focus-visible:outline-accent-ink`}
      >
        <Text
          class={`text-xs tabular-nums ${
            isToday()
              ? "text-primary-foreground"
              : props.descriptor.inMonth
                ? "text-fg-primary"
                : "text-fg-muted"
          }`}
        >
          {String(props.descriptor.day)}
        </Text>
      </BareButton>

      <Each of={scheduled()} key={(item) => item.task.id}>
        {(item) => <TaskEventChip aggregate={item()} dueFlag={false} />}
      </Each>

      <Each of={dueOnly()} key={(item) => item.task.id}>
        {(item) => <TaskEventChip aggregate={item()} dueFlag={true} />}
      </Each>

      <Each of={milestones()} key={(item) => item.milestone.id}>
        {(item) => (
          <MilestoneEventChip
            project={item().project}
            milestone={item().milestone}
          />
        )}
      </Each>

      <If when={isSelected()}>
        <DayQuickAddRow
          date={date()}
          onDone={props.onClearSelect}
          onCancel={props.onClearSelect}
        />
      </If>
    </View>
  );
}

/** Calendar planning view (`日历`): 3-day / week / month ranges, navigation, tasks, and milestones. */
export function CalendarView() {
  const initialDate = untracked(() => {
    const todayStr = workspaceToday() ?? "2026-01-01";
    return parseIsoDate(todayStr) ?? { year: 2026, month: 1, day: 1 };
  });
  const initialRange = untracked(() =>
    parseCalendarRange(preference(PREF_CALENDAR_RANGE)),
  );

  const range = signal<CalendarRange>(initialRange);
  const anchor = signal<LocalDate>(initialDate);
  const quickAddDay = signal<string | null>(null);

  const firstWeekday = computed(() =>
    preference(PREF_WEEK_START) === "sunday" ? 6 : 0,
  );
  const windowInfo = computed<CalendarWindow>(() =>
    rangeWindow(range(), anchor(), firstWeekday()),
  );
  const todayDate = () => workspaceToday() ?? "2026-01-01";

  const plan = computed<CalendarPlan>(() => {
    workspaceRevision();
    return buildCalendarPlan();
  });

  const periodLabel = computed(() => {
    const currentRange = range();
    const currentAnchor = anchor();
    if (currentRange === "month") {
      return `${currentAnchor.year}年${currentAnchor.month}月`;
    }
    const { start, days } = windowInfo();
    return `${formatShortDateLabel(start)} — ${formatShortDateLabel(
      addDays(start, days - 1),
    )}`;
  });

  const dayDescriptors = computed<DayDescriptor[]>(() => {
    const currentRange = range();
    const currentAnchor = anchor();
    const { start, days } = windowInfo();
    const items: DayDescriptor[] = [];
    for (let offset = 0; offset < days; offset += 1) {
      const date = addDays(start, offset);
      items.push({
        date: formatIsoDate(date),
        day: date.day,
        inMonth:
          currentRange !== "month" ||
          (date.year === currentAnchor.year && date.month === currentAnchor.month),
      });
    }
    return items;
  });

  const toggleDay = (date: string) => {
    quickAddDay.update((current) => (current === date ? null : date));
  };

  return (
    <View testID="calendar" class="min-h-0 flex-1 flex-col">
      {/* Persistent header: only period label text and active tab bindings update. */}
      <View class="w-full max-w-[860px] self-center flex-row items-center justify-between px-5 pt-5 pb-2">
        <Text
          role="header"
          class="text-[28px] font-bold text-fg-primary"
        >
          日历
        </Text>
        <RangeSwitch value={range()} onChange={range.set} />
      </View>

      <View class="w-full max-w-[860px] self-center px-5 pb-2">
        <PeriodBar
          label={periodLabel()}
          onPrev={() => anchor.set(stepAnchor(range(), anchor(), -1))}
          onNext={() => anchor.set(stepAnchor(range(), anchor(), 1))}
        />
      </View>

      <Scroll testID="calendar-scroll" class="flex-1">
        <View class="w-full max-w-[860px] self-center gap-1 px-5 pb-5">
          <WeekdayRow window={windowInfo()} />
          <View
            testID="calendar-grid"
            style={{
              display: "grid",
              gridTemplateColumns: `repeat(${windowInfo().columns}, minmax(0, 1fr))`,
              gap: 3,
            }}
          >
            <Each of={dayDescriptors()} key={(item) => item.date}>
              {(item) => (
                <DayCell
                  descriptor={item()}
                  plan={plan()}
                  todayDate={todayDate()}
                  selectedDate={quickAddDay()}
                  onToggleSelect={toggleDay}
                  onClearSelect={() => quickAddDay.set(null)}
                />
              )}
            </Each>
          </View>
        </View>
      </Scroll>
    </View>
  );
}
