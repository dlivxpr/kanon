import type { MilestoneDto, TaskAggregateDto } from "kanon-native";
import { computed, List, Scroll, signal, Text, View } from "nsh";

import { TaskRow } from "../shell/task-row";
import { requireWorkspace, workspaceInstance, workspaceRevision } from "../store";
import {
  BareButton,
  Button,
  EmptyState,
  FieldError,
  Icon,
  Input,
  SectionHeading,
} from "../ui";
import { normalizeTargetDate } from "./helpers";

interface MilestoneEditDraft {
  title: string;
  date: string;
  error: string | null;
}

function MetricStat(props: { label: string; value: () => number; last?: boolean }) {
  return (
    <View
      class={`flex-col gap-1 pr-5 ${
        props.last ? "" : "border-r border-border-subtle"
      }`}
    >
      <Text class="text-[23px] font-bold text-fg-primary tabular-nums">
        {String(props.value())}
      </Text>
      <Text class="text-[11px] text-fg-muted">{props.label}</Text>
    </View>
  );
}

function ProjectMetrics(props: { projectId: number }) {
  const tasks = computed<TaskAggregateDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.projectTasks(props.projectId) ?? [];
  });
  const docCount = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.projectDocumentCount(props.projectId) ?? 0;
  });

  return (
    <View class="flex-row items-center">
      <MetricStat label="总任务" value={() => tasks().length} />
      <MetricStat
        label="进行中"
        value={() => tasks().filter((a) => a.task.status === "doing").length}
      />
      <MetricStat
        label="已完成"
        value={() => tasks().filter((a) => a.task.status === "done").length}
      />
      <MetricStat label="关联文档" value={docCount} last={true} />
    </View>
  );
}

function MilestoneEditForm(props: {
  milestoneId: () => number;
  draft: () => MilestoneEditDraft | null;
  onUpdateDraft: (id: number, patch: Partial<MilestoneEditDraft>) => void;
  onCancel: (id: number) => void;
  onSaved: (id: number) => void;
}) {
  const submit = () => {
    const id = props.milestoneId();
    const current = props.draft();
    if (!current) return;
    const parsedDate = normalizeTargetDate(current.date);
    if (!parsedDate.ok) {
      props.onUpdateDraft(id, { error: parsedDate.error });
      return;
    }
    const trimmedTitle = current.title.trim();
    if (trimmedTitle.length === 0) {
      props.onUpdateDraft(id, { error: "请输入里程碑名称。" });
      return;
    }
    try {
      requireWorkspace().updateMilestone(id, trimmedTitle, parsedDate.value);
      props.onSaved(id);
    } catch {
      props.onUpdateDraft(id, { error: "无法保存里程碑，请重试。" });
    }
  };

  return (
    <View class="flex-col gap-1">
      <View class="flex-row flex-wrap items-center gap-2">
        <Input
          placeholder="里程碑名称"
          accessibilityLabel="里程碑名称"
          value={props.draft()?.title ?? ""}
          submitBehavior="submit"
          class="min-w-40 flex-1"
          onChange={(e) =>
            props.onUpdateDraft(props.milestoneId(), { title: e.value, error: null })
          }
          onSubmit={submit}
        />
        <Input
          placeholder="目标日期（可选，YYYY-MM-DD）"
          accessibilityLabel="目标日期"
          autoCorrect={false}
          autoFocus={true}
          value={props.draft()?.date ?? ""}
          submitBehavior="submit"
          class="min-w-44 flex-1"
          onChange={(e) =>
            props.onUpdateDraft(props.milestoneId(), { date: e.value, error: null })
          }
          onSubmit={submit}
        />
        <Button
          variant="ghost"
          label="取消"
          onPress={() => props.onCancel(props.milestoneId())}
        />
        <Button
          testID="milestone-save"
          variant="positive"
          label="保存里程碑"
          onPress={submit}
        />
      </View>
      <FieldError message={props.draft()?.error ?? null} />
    </View>
  );
}

function MilestoneRow(props: {
  milestone: () => MilestoneDto;
  tasks: () => TaskAggregateDto[];
  expanded: (id: number) => boolean;
  draft: (id: number) => MilestoneEditDraft | null;
  onToggleExpand: (id: number) => void;
  onStartEdit: (m: MilestoneDto) => void;
  onUpdateDraft: (id: number, patch: Partial<MilestoneEditDraft>) => void;
  onCancelEdit: (id: number) => void;
  onDelete: (id: number) => void;
}) {
  const milestoneId = () => props.milestone().id;
  const assigned = computed(() => {
    const id = milestoneId();
    return props.tasks().filter((item) => item.task.milestoneId === id);
  });
  const progress = computed(() => {
    const list = assigned();
    const done = list.filter((item) => item.task.status === "done").length;
    return { done, total: list.length };
  });
  const isOpen = () => props.expanded(milestoneId());
  const currentDraft = () => props.draft(milestoneId());

  return (
    <View class="flex-col gap-1 border-b border-border-subtle py-2">
      <View class="flex-row items-center gap-2">
        <BareButton
          accessibilityLabel="切换里程碑任务清单"
          onPress={() => props.onToggleExpand(milestoneId())}
          class="size-5.5 items-center justify-center rounded-(--radius-row) hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
        >
          <Icon name={isOpen() ? "down" : "right"} size={12} color="fg-muted" />
        </BareButton>

        <BareButton
          accessibilityLabel="里程碑任务"
          onPress={() => props.onToggleExpand(milestoneId())}
          class="min-w-0 flex-1 flex-row items-center justify-start focus-visible:outline-2 focus-visible:outline-accent-ink"
        >
          <Text
            style={{ numberOfLines: 1 }}
            class="text-sm font-semibold text-fg-primary"
          >
            {props.milestone().title}
          </Text>
        </BareButton>

        <Text class="text-[11px] text-fg-muted tabular-nums">
          {props.milestone().targetDate ?? ""}
        </Text>

        <View class="h-1 w-24 flex-row overflow-hidden rounded-full bg-control-bg">
          <If when={progress().done > 0}>
            <View
              style={{ flexGrow: progress().done }}
              class="h-full rounded-full bg-positive"
            />
          </If>
          <View
            style={{ flexGrow: Math.max(0, progress().total - progress().done) }}
          />
        </View>

        <Text class="text-[11px] text-fg-muted tabular-nums">
          {`${progress().done}/${progress().total} 项完成`}
        </Text>

        <Button
          variant="ghost"
          size="sm"
          label="编辑日期"
          accessibilityLabel={`编辑里程碑 ${props.milestone().title}`}
          onPress={() => props.onStartEdit(props.milestone())}
        />

        <BareButton
          accessibilityLabel="删除里程碑"
          onPress={() => props.onDelete(milestoneId())}
          class="size-5.5 items-center justify-center rounded-full hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
        >
          <Icon name="close" size={12} color="fg-muted" />
        </BareButton>
      </View>

      <If when={currentDraft() !== null}>
        <MilestoneEditForm
          milestoneId={milestoneId}
          draft={currentDraft}
          onUpdateDraft={props.onUpdateDraft}
          onCancel={props.onCancelEdit}
          onSaved={props.onCancelEdit}
        />
      </If>

      <If when={isOpen()}>
        <If
          when={assigned().length > 0}
          else={
            <Text class="pl-7 text-[11px] text-fg-muted">
              在任务详情中为任务选择此里程碑。
            </Text>
          }
        >
          <View class="flex-col gap-0.5 pl-5">
            <Each of={assigned()} key={(agg) => agg.task.id}>
              {(agg) => <TaskRow taskId={agg().task.id} />}
            </Each>
          </View>
        </If>
      </If>
    </View>
  );
}

function MilestoneAddForm(props: { projectId: number }) {
  const title = signal("");
  const date = signal("");
  const error = signal<string | null>(null);

  const submit = () => {
    const parsedDate = normalizeTargetDate(date());
    if (!parsedDate.ok) {
      error.set(parsedDate.error);
      return;
    }
    const trimmed = title().trim();
    if (trimmed.length === 0) {
      error.set("请输入里程碑名称。");
      return;
    }
    try {
      requireWorkspace().createMilestone(props.projectId, trimmed, parsedDate.value);
      title.set("");
      date.set("");
      error.set(null);
    } catch {
      error.set("无法保存里程碑，请重试。");
    }
  };

  return (
    <View class="flex-col gap-1">
      <View class="flex-row flex-wrap items-center gap-2">
        <Input
          placeholder="里程碑名称，回车添加"
          accessibilityLabel="里程碑名称，回车添加"
          value={title()}
          submitBehavior="submit"
          class="min-w-44 flex-1"
          onChange={(e) => {
            title.set(e.value);
            error.set(null);
          }}
          onSubmit={submit}
        />
        <Input
          placeholder="目标日期（可选，YYYY-MM-DD）"
          accessibilityLabel="新里程碑目标日期"
          autoCorrect={false}
          value={date()}
          submitBehavior="submit"
          class="min-w-44 flex-1"
          onChange={(e) => {
            date.set(e.value);
            error.set(null);
          }}
          onSubmit={submit}
        />
        <Button
          testID="milestone-add"
          variant="positive"
          label="添加里程碑"
          onPress={submit}
        />
      </View>
      <FieldError message={error()} />
    </View>
  );
}

/**
 * Project Overview sub-view: live metrics, virtualized Milestone list (with
 * externalized expand/edit draft maps safe under cell recycling), and add form.
 */
export function ProjectOverview(props: { projectId: number }) {
  const expanded = signal<Record<number, boolean>>({});
  const drafts = signal<Record<number, MilestoneEditDraft>>({});

  const milestones = computed<MilestoneDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.milestones(props.projectId) ?? [];
  });

  const tasks = computed<TaskAggregateDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.projectTasks(props.projectId) ?? [];
  });

  const toggleExpand = (id: number) => {
    expanded.update((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const startEdit = (m: MilestoneDto) => {
    drafts.update((prev) => {
      if (prev[m.id]) return prev;
      return {
        ...prev,
        [m.id]: {
          title: m.title,
          date: m.targetDate ?? "",
          error: null,
        },
      };
    });
  };

  const updateDraft = (id: number, patch: Partial<MilestoneEditDraft>) => {
    drafts.update((prev) => {
      const current = prev[id];
      if (!current) return prev;
      return { ...prev, [id]: { ...current, ...patch } };
    });
  };

  const clearDraft = (id: number) => {
    drafts.update((prev) => {
      if (!(id in prev)) return prev;
      const next = { ...prev };
      delete next[id];
      return next;
    });
  };

  const deleteMilestone = (id: number) => {
    expanded.update((prev) => {
      if (!(id in prev)) return prev;
      const next = { ...prev };
      delete next[id];
      return next;
    });
    clearDraft(id);
    requireWorkspace().deleteMilestone(id);
  };

  return (
    <Scroll class="min-h-0 flex-1">
      <View class="mx-auto w-full max-w-[860px] flex-col gap-4 p-5">
        <ProjectMetrics projectId={props.projectId} />

        <View class="flex-col gap-2">
          <View class="flex-row items-center justify-between">
            <SectionHeading label="里程碑" />
            <Text class="text-[11px] text-fg-muted tabular-nums">
              {String(milestones().length)}
            </Text>
          </View>

          <List
            testID="project-milestones-list"
            viewport="parent"
            each={milestones()}
            keyExtractor={(m) => String(m.id)}
            estimatedItemSize={52}
            empty={
              <EmptyState
                title="还没有里程碑"
                hint="在下方添加第一个阶段性目标。"
                class="py-6"
              />
            }
          >
            {(m) => (
              <MilestoneRow
                milestone={m}
                tasks={tasks}
                expanded={(id) => Boolean(expanded()[id])}
                draft={(id) => drafts()[id] ?? null}
                onToggleExpand={toggleExpand}
                onStartEdit={startEdit}
                onUpdateDraft={updateDraft}
                onCancelEdit={clearDraft}
                onDelete={deleteMilestone}
              />
            )}
          </List>

          <MilestoneAddForm projectId={props.projectId} />
        </View>
      </View>
    </Scroll>
  );
}
