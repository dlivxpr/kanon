import type {
  PriorityDto,
  ProjectFilterDto,
  TaskGroupsDto,
  TaskSortDto,
  TaskStatusDto,
} from "kanon-native";
import { computed, List, signal, Text, View } from "nsh";

import { TaskRow } from "../shell/task-row";
import { liveProjects, openCreate, taskGroups } from "../store";
import {
  Button,
  EmptyState,
  SectionHeading,
  SegmentedControl,
  type SegmentedOption,
} from "../ui";

type StatusFilterValue = "all" | TaskStatusDto;
type PriorityFilterValue = "all" | PriorityDto;

const STATUS_OPTIONS: SegmentedOption<StatusFilterValue>[] = [
  { value: "all", label: "全部", accessibilityLabel: "状态筛选 全部" },
  { value: "todo", label: "待办", accessibilityLabel: "状态筛选 待办" },
  { value: "doing", label: "进行中", accessibilityLabel: "状态筛选 进行中" },
  { value: "done", label: "已完成", accessibilityLabel: "状态筛选 已完成" },
  { value: "cancelled", label: "已取消", accessibilityLabel: "状态筛选 已取消" },
];

const PRIORITY_OPTIONS: SegmentedOption<PriorityFilterValue>[] = [
  { value: "all", label: "全部", accessibilityLabel: "优先级筛选 全部" },
  { value: "none", label: "无", accessibilityLabel: "优先级筛选 无" },
  { value: "low", label: "低", accessibilityLabel: "优先级筛选 低" },
  { value: "medium", label: "中", accessibilityLabel: "优先级筛选 中" },
  { value: "high", label: "高", accessibilityLabel: "优先级筛选 高" },
];

const SORT_OPTIONS: SegmentedOption<TaskSortDto>[] = [
  { value: "manual", label: "手动", accessibilityLabel: "排序方式 手动" },
  { value: "createdAt", label: "创建时间", accessibilityLabel: "排序方式 创建时间" },
  { value: "dueDate", label: "截止日", accessibilityLabel: "排序方式 截止日" },
  { value: "priority", label: "优先级", accessibilityLabel: "排序方式 优先级" },
];

type TasksRow =
  | { kind: "header"; key: string; title: string; count: number }
  | { kind: "task"; key: string; taskId: number };

function countActive(groups: TaskGroupsDto): number {
  return (
    groups.overdue.length +
    groups.today.length +
    groups.upcoming.length +
    groups.inbox.length +
    groups.unscheduled.length
  );
}

function countAll(groups: TaskGroupsDto): number {
  return countActive(groups) + groups.done.length + groups.cancelled.length;
}

function flattenGroups(groups: TaskGroupsDto): TasksRow[] {
  const sections: readonly [string, { task: { id: number } }[]][] = [
    ["逾期", groups.overdue],
    ["今天", groups.today],
    ["即将到来", groups.upcoming],
    ["收件箱", groups.inbox],
    ["未排期", groups.unscheduled],
    ["已完成", groups.done],
    ["已取消", groups.cancelled],
  ];
  const rows: TasksRow[] = [];
  for (const [title, items] of sections) {
    if (items.length === 0) continue;
    rows.push({ kind: "header", key: `hdr-${title}`, title, count: items.length });
    for (const agg of items) {
      rows.push({ kind: "task", key: `task-${agg.task.id}`, taskId: agg.task.id });
    }
  }
  return rows;
}

function decodeProjectFilter(value: string): ProjectFilterDto {
  if (value === "unassigned") return { kind: "unassigned" };
  if (value.startsWith("proj:")) {
    const id = Number(value.slice(5));
    if (Number.isFinite(id)) return { kind: "project", projectId: id };
  }
  return { kind: "all" };
}

function FilterRow<T extends string>(props: {
  title: string;
  label: string;
  options: SegmentedOption<T>[];
  value: T;
  onChange: (next: T) => void;
}) {
  return (
    <View class="flex-row items-center gap-2">
      <View class="w-14 shrink-0">
        <SectionHeading label={props.title} />
      </View>
      <SegmentedControl
        label={props.label}
        kind="pills"
        options={props.options}
        value={props.value}
        onChange={props.onChange}
        class="flex-1"
      />
    </View>
  );
}

function TasksHeaderRow(props: { row: () => TasksRow }) {
  const title = () => {
    const r = props.row();
    return r.kind === "header" ? r.title : "";
  };
  const count = () => {
    const r = props.row();
    return r.kind === "header" ? String(r.count) : "";
  };

  return (
    <View class="flex-row items-center justify-between pt-3">
      <Text role="header" class="text-lg font-semibold text-fg-primary">
        {title()}
      </Text>
      <Text class="text-xs text-fg-muted tabular-nums">{count()}</Text>
    </View>
  );
}

function TasksItemRow(props: { row: () => TasksRow }) {
  const taskId = () => {
    const r = props.row();
    return r.kind === "task" ? r.taskId : null;
  };
  return <TaskRow taskId={taskId()} />;
}

function TasksHeader(props: {
  activeCount: number;
  statusFilter: StatusFilterValue;
  priorityFilter: PriorityFilterValue;
  projectScope: string;
  projectOptions: SegmentedOption<string>[];
  sortOrder: TaskSortDto;
  onStatusChange: (next: StatusFilterValue) => void;
  onPriorityChange: (next: PriorityFilterValue) => void;
  onProjectChange: (next: string) => void;
  onSortChange: (next: TaskSortDto) => void;
}) {
  const summaryText = () =>
    props.activeCount === 0
      ? "没有未完成的任务"
      : `${props.activeCount} 项未完成任务`;

  return (
    <View class="mx-auto w-full max-w-[860px] gap-4 pb-4">
      <View class="flex-row items-center gap-2">
        <Text class="text-[28px] font-bold text-fg-primary">待办</Text>
        <Text class="text-[13px] text-fg-muted tabular-nums">{summaryText()}</Text>
        <View class="flex-1" />
        <Button
          variant="primary"
          label="新建任务"
          onPress={() => openCreate("task")}
        />
      </View>
      <View class="gap-2 rounded-(--radius-card) bg-panel-subtle p-3">
        <FilterRow
          title="状态"
          label="状态筛选"
          options={STATUS_OPTIONS}
          value={props.statusFilter}
          onChange={props.onStatusChange}
        />
        <FilterRow
          title="优先级"
          label="优先级筛选"
          options={PRIORITY_OPTIONS}
          value={props.priorityFilter}
          onChange={props.onPriorityChange}
        />
        <FilterRow
          title="项目"
          label="项目筛选"
          options={props.projectOptions}
          value={props.projectScope}
          onChange={props.onProjectChange}
        />
        <FilterRow
          title="排序"
          label="排序方式"
          options={SORT_OPTIONS}
          value={props.sortOrder}
          onChange={props.onSortChange}
        />
      </View>
    </View>
  );
}

/**
 * Pure TSX grouped global Tasks & Inbox view using virtualized `<List>` with
 * ZERO row-local signals and a `computed` kind discriminator per recycled cell.
 */
export function TasksView() {
  const statusFilter = signal<StatusFilterValue>("all");
  const priorityFilter = signal<PriorityFilterValue>("all");
  const projectScope = signal<string>("all");
  const sortOrder = signal<TaskSortDto>("manual");

  const projectOptions = computed<SegmentedOption<string>[]>(() => [
    { value: "all", label: "全部", accessibilityLabel: "项目筛选 全部" },
    { value: "unassigned", label: "无项目", accessibilityLabel: "项目筛选 无项目" },
    ...liveProjects().map((proj) => ({
      value: `proj:${proj.id}`,
      label: proj.name,
      accessibilityLabel: `项目筛选 ${proj.name}`,
    })),
  ]);

  // Page summary counts all unfinished tasks, independent of active filters.
  const allGroups = computed(() => taskGroups(null));
  const totalCount = computed(() => {
    const g = allGroups();
    return g ? countAll(g) : 0;
  });
  const activeCount = computed(() => {
    const g = allGroups();
    return g ? countActive(g) : 0;
  });

  const filteredGroups = computed(() =>
    taskGroups({
      status: statusFilter() === "all" ? null : (statusFilter() as TaskStatusDto),
      priority: priorityFilter() === "all" ? null : (priorityFilter() as PriorityDto),
      project: decodeProjectFilter(projectScope()),
      sort: sortOrder(),
    }),
  );

  const rows = computed<TasksRow[]>(() => {
    const g = filteredGroups();
    return g ? flattenGroups(g) : [];
  });

  return (
    <View class="min-h-0 flex-1 flex-col">
      <List
        testID="tasks-list"
        each={rows()}
        keyExtractor={(row) => row.key}
        estimatedItemSize={48}
        contentClass="p-5 gap-1"
        class="min-h-0 flex-1"
        header={
          <TasksHeader
            activeCount={activeCount()}
            statusFilter={statusFilter()}
            priorityFilter={priorityFilter()}
            projectScope={projectScope()}
            projectOptions={projectOptions()}
            sortOrder={sortOrder()}
            onStatusChange={statusFilter.set}
            onPriorityChange={priorityFilter.set}
            onProjectChange={projectScope.set}
            onSortChange={sortOrder.set}
          />
        }
        empty={
          <View class="mx-auto w-full max-w-[860px]">
            <If
              when={totalCount() === 0}
              else={
                <EmptyState
                  title="没有符合筛选的任务"
                  hint="调整上方的状态、优先级或项目筛选条件。"
                />
              }
            >
              <EmptyState
                title="暂无任务"
                hint="在「今天」视图添加任务，或用右侧任务速览的速记框收进收件箱。"
              />
            </If>
          </View>
        }
      >
        {(row) => {
          const kind = computed(() => row().kind);
          return (
            <View class="mx-auto w-full max-w-[860px]">
              <If when={kind() === "header"} else={<TasksItemRow row={row} />}>
                <TasksHeaderRow row={row} />
              </If>
            </View>
          );
        }}
      </List>
    </View>
  );
}
