import type { MilestoneDto, TaskAggregateDto, TaskStatusDto } from "kanon-native";
import { computed, List, signal, Text, View, type InputRef } from "nsh";

import { TaskRow } from "../shell/task-row";
import { requireWorkspace, workspaceInstance, workspaceRevision } from "../store";
import {
  Button,
  EmptyState,
  SectionHeading,
  SegmentedControl,
  SubmitField,
  type SegmentedOption,
} from "../ui";
import {
  buildProjectTaskRows,
  PROJECT_STATUSES,
  statusLabel,
  type ProjectTaskRow,
} from "./helpers";

type FilterValue = "all" | TaskStatusDto;
type GroupValue = "status" | "milestone";

const FILTER_OPTIONS: SegmentedOption<FilterValue>[] = [
  { value: "all", label: "全部", accessibilityLabel: "筛选项目任务 全部" },
  ...PROJECT_STATUSES.map((status) => ({
    value: status,
    label: statusLabel(status),
    accessibilityLabel: `筛选项目任务 ${statusLabel(status)}`,
  })),
];

const GROUP_OPTIONS: SegmentedOption<GroupValue>[] = [
  { value: "status", label: "按状态分组", accessibilityLabel: "按状态分组" },
  { value: "milestone", label: "按里程碑分组", accessibilityLabel: "按里程碑分组" },
];

function TaskListHeaderRow(props: { row: () => ProjectTaskRow }) {
  const title = () => {
    const r = props.row();
    return r.kind === "header" ? r.title : "";
  };
  const count = () => {
    const r = props.row();
    return r.kind === "header" ? String(r.count) : "0";
  };

  return (
    <View class="flex-row items-center justify-between pt-2">
      <SectionHeading label={title()} />
      <Text class="text-[11px] text-fg-muted tabular-nums">{count()}</Text>
    </View>
  );
}

/**
 * Virtualized Project Task list supporting quick-add directly into the Project,
 * status filter pills, and status vs. Milestone grouping with zero row-local signals.
 */
export function ProjectTaskList(props: { projectId: number }) {
  const draft = signal("");
  const filter = signal<FilterValue>("all");
  const grouping = signal<GroupValue>("status");
  let fieldRef: InputRef | undefined;

  const tasks = computed<TaskAggregateDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.projectTasks(props.projectId) ?? [];
  });

  const milestones = computed<MilestoneDto[]>(() => {
    if (grouping() !== "milestone") return [];
    workspaceRevision();
    return workspaceInstance()?.milestones(props.projectId) ?? [];
  });

  const rows = computed<ProjectTaskRow[]>(() => {
    const statusFilter = filter() === "all" ? null : filter();
    return buildProjectTaskRows(
      tasks(),
      milestones(),
      statusFilter as TaskStatusDto | null,
      grouping() === "milestone",
    );
  });

  const submit = (raw: string) => {
    const trimmed = raw.trim();
    if (trimmed.length === 0) return;
    requireWorkspace().createTask({
      title: trimmed,
      projectId: props.projectId,
    });
    draft.set("");
  };

  const headerContent = (
    <View class="mx-auto w-full max-w-[860px] flex-col gap-2 pb-2">
      <View class="flex-row items-center gap-2">
        <SubmitField
          ref={(node) => (fieldRef = node)}
          placeholder="添加项目任务，回车创建"
          accessibilityLabel="添加项目任务，回车创建"
          value={draft()}
          class="flex-1"
          onChange={(e) => draft.set(e.value)}
          onSubmit={submit}
        />
        <Button
          testID="project-quick-add"
          variant="positive"
          label="添加任务"
          onPress={() => {
            fieldRef?.commitComposition?.();
            submit(draft());
          }}
        />
      </View>

      <SegmentedControl
        label="筛选项目任务"
        kind="pills"
        options={FILTER_OPTIONS}
        value={filter()}
        onChange={(next) => filter.set(next)}
      />

      <SegmentedControl
        label="项目任务分组"
        kind="pills"
        options={GROUP_OPTIONS}
        value={grouping()}
        onChange={(next) => grouping.set(next)}
      />
    </View>
  );

  return (
    <View class="min-h-0 flex-1 flex-col">
      <List
        testID="project-task-list"
        each={rows()}
        keyExtractor={(row) => row.key}
        estimatedItemSize={48}
        contentClass="p-5 gap-1"
        class="min-h-0 flex-1"
        header={headerContent}
        empty={
          <View class="mx-auto w-full max-w-[860px]">
            <If
              when={tasks().length === 0}
              else={
                <EmptyState
                  title="没有符合筛选的项目任务"
                  hint="选择其他任务状态查看。"
                  class="py-8"
                />
              }
            >
              <EmptyState
                title="这个项目还没有任务"
                hint="在上方输入一条任务开始推进项目。"
                class="py-8"
              />
            </If>
          </View>
        }
      >
        {(row) => {
          const kind = computed(() => row().kind);
          return (
            <View class="mx-auto w-full max-w-[860px]">
              <If
                when={kind() === "header"}
                else={
                  <TaskRow
                    taskId={(() => {
                      const r = row();
                      return r.kind === "task" ? r.taskId : null;
                    })()}
                  />
                }
              >
                <TaskListHeaderRow row={row} />
              </If>
            </View>
          );
        }}
      </List>
    </View>
  );
}
