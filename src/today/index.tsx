import type { TaskAggregateDto } from "kanon-native";
import {
  computed,
  Image,
  List,
  Scroll,
  signal,
  Text,
  token,
  View,
  type InputRef,
} from "nsh";

import { openTaskDetail, TaskRow } from "../shell/task-row";
import {
  activeTab,
  carryoverCount,
  PREF_CARRYOVER,
  preferenceEnabled,
  requireWorkspace,
  setTabSelectedDate,
  tasksForDate,
  workspaceClock,
  workspaceInstance,
  workspaceRevision,
  workspaceToday,
} from "../store";
import {
  BareButton,
  Button,
  DURATION_INSTANT_CLASS,
  EmptyState,
  Icon,
  PanelIconButton,
  SubmitField,
} from "../ui";
import {
  addDaysIso,
  dayNumberIso,
  longDateLabelIso,
  monthDayLabelIso,
  weekdayLabelIso,
} from "./date";

const DATE_STRIP_OFFSETS = Array.from({ length: 16 }, (_, idx) => idx - 2);

const DAYBREAK_SVG =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 270 142" fill="none" stroke="currentColor" stroke-width="1.2" preserveAspectRatio="xMaxYMax meet">' +
  '<circle cx="185" cy="55" r="20"/><circle cx="185" cy="55" r="25" stroke-dasharray="1 5"/>' +
  '<path id="ray" d="M185 20v-9"/>' +
  '<use href="#ray" transform="rotate(22.5 185 55)"/><use href="#ray" transform="rotate(45 185 55)"/>' +
  '<use href="#ray" transform="rotate(67.5 185 55)"/><use href="#ray" transform="rotate(90 185 55)"/>' +
  '<use href="#ray" transform="rotate(112.5 185 55)"/><use href="#ray" transform="rotate(135 185 55)"/>' +
  '<use href="#ray" transform="rotate(157.5 185 55)"/><use href="#ray" transform="rotate(180 185 55)"/>' +
  '<use href="#ray" transform="rotate(202.5 185 55)"/><use href="#ray" transform="rotate(225 185 55)"/>' +
  '<use href="#ray" transform="rotate(247.5 185 55)"/><use href="#ray" transform="rotate(270 185 55)"/>' +
  '<use href="#ray" transform="rotate(292.5 185 55)"/><use href="#ray" transform="rotate(315 185 55)"/>' +
  '<use href="#ray" transform="rotate(337.5 185 55)"/>' +
  '<path d="M-8 134Q54 92 105 109T199 89T280 85M20 141Q64 116 115 125T218 104T279 99M118 141Q160 118 202 120T278 108M205 141l73-22"/>' +
  '<path opacity=".28" d="M15 138l9-9m5 10 16-16m0 17 19-19m-3 20 22-22m-5 21 23-23m-6 24 28-28m-12 29 32-32m-13 31 40-40m-22 40 53-53m-34 52 52-52m-34 53 52-52m-33 51 53-53m-35 54 53-53m-34 52 47-47m-27 46 27-27m-11 27 11-11"/>' +
  "</svg>";

const DAYBREAK_URI = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(DAYBREAK_SVG)}`;

function greetingForHour(hour: number): string {
  if (hour <= 5) return "夜深了";
  if (hour <= 10) return "早上好";
  if (hour <= 13) return "中午好";
  if (hour <= 17) return "下午好";
  return "晚上好";
}

function DateNavButton(props: {
  icon: "left" | "right";
  label: string;
  onPress: () => void;
}) {
  return (
    <BareButton
      accessibilityLabel={props.label}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.7 }}
      class={`size-7.5 items-center justify-center rounded-(--radius) bg-transparent hover:bg-control-bg transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink`}
    >
      <Icon name={props.icon} size={16} color="fg-body" />
    </BareButton>
  );
}

function DateHeader(props: { day: string; today: string }) {
  const headline = () =>
    props.day === props.today ? "今天" : monthDayLabelIso(props.day);

  return (
    <View class="flex-row items-center justify-between">
      <View class="gap-1">
        <Text class="text-xs text-fg-muted tabular-nums">
          {longDateLabelIso(props.day)}
        </Text>
        <Text class="text-[28px] font-bold text-fg-primary tabular-nums">
          {headline()}
        </Text>
      </View>
      <View class="flex-row items-center gap-2">
        <DateNavButton
          icon="left"
          label="前一天"
          onPress={() => setTabSelectedDate(addDaysIso(props.day, -1))}
        />
        <Button
          testID="goto-today"
          variant="soft"
          label="今天"
          onPress={() => setTabSelectedDate(props.today)}
        />
        <DateNavButton
          icon="right"
          label="后一天"
          onPress={() => setTabSelectedDate(addDaysIso(props.day, 1))}
        />
      </View>
    </View>
  );
}

function DateCell(props: { day: string; today: string; offset: number }) {
  const cellDate = () => addDaysIso(props.day, props.offset);
  const isSelected = () => cellDate() === props.day;
  const isToday = () => cellDate() === props.today;
  const label = () => (isToday() ? "今天" : weekdayLabelIso(cellDate()));

  return (
    <BareButton
      accessibilityLabel={`选择 ${cellDate()}`}
      onPress={() => setTabSelectedDate(cellDate())}
      class={`min-w-10 flex-1 flex-col items-center gap-0.5 rounded-(--radius-card) py-2 transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink ${
        isSelected() ? "bg-accent hover:bg-accent" : "bg-transparent hover:bg-control-bg"
      }`}
    >
      <Text
        class={`text-[18px] font-semibold tabular-nums ${
          isSelected() ? "text-primary-foreground" : "text-fg-primary"
        }`}
      >
        {dayNumberIso(cellDate())}
      </Text>
      <Text
        class={`text-[10px] ${
          isSelected() ? "text-primary-foreground" : "text-fg-muted"
        }`}
      >
        {label()}
      </Text>
    </BareButton>
  );
}

function DateStrip(props: { day: string; today: string }) {
  return (
    <Scroll
      testID="date-strip"
      horizontal={true}
      scrollbar={false}
      fadingEdgeLength={12}
      class="w-full"
    >
      <View class="w-full flex-row gap-1">
        <Each of={DATE_STRIP_OFFSETS} key={(offset) => offset}>
          {(offset) => (
            <DateCell day={props.day} today={props.today} offset={offset()} />
          )}
        </Each>
      </View>
    </Scroll>
  );
}

function StatItem(props: { label: string; value: number }) {
  return (
    <View class="flex-row items-baseline gap-1">
      <Text class="text-base font-bold text-fg-primary tabular-nums">
        {String(props.value)}
      </Text>
      <Text class="text-xs text-fg-muted">{props.label}</Text>
    </View>
  );
}

function GreetingCard(props: { day: string; tasks: TaskAggregateDto[] }) {
  const stats = computed(() => {
    const list = props.tasks;
    let active = 0;
    let high = 0;
    let doing = 0;
    for (const item of list) {
      const isActive = item.task.status === "todo" || item.task.status === "doing";
      if (isActive) {
        active += 1;
        if (item.task.priority === "high") high += 1;
      }
      if (item.task.status === "doing") doing += 1;
    }
    return { total: list.length, active, high, doing };
  });

  const greeting = () => {
    const snap = workspaceClock();
    if (!snap || props.day !== snap.today) return "当日安排";
    return greetingForHour(snap.hour);
  };

  const summary = () => {
    const s = stats();
    if (s.total === 0) return "这一天暂时没有排期。";
    return `还有 ${s.active} 项任务待处理。`;
  };

  return (
    <View class="relative min-h-[135px] flex-row items-center justify-between overflow-hidden rounded-(--radius-card) bg-daybreak-bg p-5">
      <Image
        src={DAYBREAK_URI}
        class="pointer-events-none absolute right-0 bottom-0 h-full"
        style={{
          width: "40%",
          tintColor: token("daybreak-art"),
        }}
      />
      <View class="gap-1">
        <Text class="text-2xl font-bold text-daybreak-fg">{greeting()}</Text>
        <Text class="text-xs text-daybreak-fg tabular-nums">{summary()}</Text>
        <View class="flex-row gap-3 pt-1">
          <StatItem label="项任务" value={stats().total} />
          <StatItem label="项高优先级" value={stats().high} />
          <StatItem label="项进行中" value={stats().doing} />
        </View>
      </View>
    </View>
  );
}

function CarryoverStrip(props: { day: string; today: string }) {
  const expanded = signal(false);
  const count = computed(() => carryoverCount());
  const visible = computed(
    () =>
      props.day === props.today &&
      count() > 0 &&
      preferenceEnabled(PREF_CARRYOVER, true),
  );
  const previewIds = computed<number[]>(() => {
    if (!visible() || !expanded()) return [];
    workspaceRevision();
    workspaceClock();
    return workspaceInstance()?.carryoverTaskIds(null) ?? [];
  });

  const runCarryover = () => {
    requireWorkspace().carryover();
    expanded.set(false);
  };

  return (
    <If when={visible()}>
      <View class="gap-2">
        <View
          testID="carryover-strip"
          class="flex-row items-center justify-between rounded-(--radius-card) bg-accent-soft px-3.5 py-2"
        >
          <Text class="text-[13px] font-semibold text-accent-ink tabular-nums">
            {`昨日结转 · ${count()} 项`}
          </Text>
          <View class="flex-row items-center gap-1">
            <Button
              testID="carryover"
              variant="soft"
              label="移至今天"
              onPress={runCarryover}
            />
            <PanelIconButton
              icon={expanded() ? "up" : "down"}
              label={expanded() ? "收起结转任务" : "展开结转任务"}
              expanded={expanded()}
              onPress={() => expanded.update((prev) => !prev)}
            />
          </View>
        </View>
        <If when={expanded()}>
          <View testID="carryover-preview" class="gap-1">
            <Each of={previewIds()} key={(id) => id}>
              {(id) => <TaskRow taskId={id()} />}
            </Each>
          </View>
        </If>
      </View>
    </If>
  );
}

function QuickAdd(props: { day: string }) {
  const draft = signal("");
  let fieldRef: InputRef | undefined;

  const submit = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;
    const created = requireWorkspace().createTask({
      title: trimmed,
      scheduledDate: props.day,
    });
    draft.set("");
    openTaskDetail(created.task.id);
  };

  return (
    <View class="flex-row items-center gap-2">
      <SubmitField
        ref={(node) => (fieldRef = node)}
        class="flex-1"
        placeholder="添加任务，回车保存到所选日期"
        value={draft()}
        onChange={(e) => draft.set(e.value)}
        onSubmit={submit}
      />
      <Button
        testID="quick-add"
        variant="positive"
        label="添加任务"
        onPress={() => {
          fieldRef?.commitComposition?.();
          submit(draft());
        }}
      />
    </View>
  );
}

function TodayHeader(props: {
  day: string;
  today: string;
  tasks: TaskAggregateDto[];
}) {
  return (
    <View class="mx-auto w-full max-w-[860px] gap-4 pb-4">
      <DateHeader day={props.day} today={props.today} />
      <DateStrip day={props.day} today={props.today} />
      <GreetingCard day={props.day} tasks={props.tasks} />
      <CarryoverStrip day={props.day} today={props.today} />
      <Text role="header" class="text-lg font-semibold text-fg-primary">
        当日任务
      </Text>
      <QuickAdd day={props.day} />
    </View>
  );
}

/** Pure TSX Today planning view: date strip, greeting stats, Carryover, quick-add, and virtualized task list. */
export function TodayView() {
  const today = computed(() => workspaceToday() ?? activeTab().selectedDate);
  const day = computed(() => activeTab().selectedDate);
  const tasks = computed(() => tasksForDate(day()));

  return (
    <View class="min-h-0 flex-1 flex-col">
      <List
        testID="today-task-list"
        each={tasks()}
        keyExtractor={(agg) => String(agg.task.id)}
        estimatedItemSize={48}
        contentClass="p-5 gap-1"
        class="min-h-0 flex-1"
        header={<TodayHeader day={day()} today={today()} tasks={tasks()} />}
        empty={
          <View class="mx-auto w-full max-w-[860px]">
            <EmptyState
              title="这一天是空的"
              hint="在上方输入一条任务，或在右侧收件箱速记；也可以从顶部新建标签页。"
            />
          </View>
        }
      >
        {(agg) => (
          <View class="mx-auto w-full max-w-[860px]">
            <TaskRow taskId={agg().task.id} />
          </View>
        )}
      </List>
    </View>
  );
}
