import type { MilestoneDto, PriorityDto, TaskAggregateDto, TaskStatusDto } from "kanon-native";
import { computed, Scroll, signal, Text, View } from "nsh";

import {
  liveProjects,
  openOrFocus,
  PREF_WEEK_START,
  preference,
  requireWorkspace,
  selectTask,
  workspaceClock,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  ActionRow,
  BareButton,
  Button,
  DatePicker,
  Icon,
  InlineCheckbox,
  Input,
  OptionChip,
  PanelIconButton,
  SectionHeading,
  SegmentedControl,
  type SegmentedOption,
  TaskCircle,
  Textarea,
  TimeField,
} from "../ui";
import { toggleTaskCircleWithSound } from "./task-row";

const STATUS_OPTIONS: SegmentedOption<TaskStatusDto>[] = [
  { value: "todo", label: "待办" },
  { value: "doing", label: "进行中" },
  { value: "done", label: "已完成" },
  { value: "cancelled", label: "已取消" },
];

const PRIORITY_OPTIONS: SegmentedOption<PriorityDto>[] = [
  { value: "none", label: "无" },
  { value: "low", label: "低" },
  { value: "medium", label: "中" },
  { value: "high", label: "高" },
];

function statusLabel(status: TaskStatusDto): string {
  switch (status) {
    case "doing":
      return "进行中";
    case "done":
      return "已完成";
    case "cancelled":
      return "已取消";
    default:
      return "待办";
  }
}

function DateTimeEditor(props: {
  taskId: number;
  label: string;
  datePlaceholder: string;
  clearLabel: string;
  committedDate: string | null;
  committedTime: string | null;
  onPatchDate: (date: string | null) => void;
  onPatchTime: (time: string | null) => void;
  onClear: () => void;
}) {
  const firstDayOfWeek = () => (preference(PREF_WEEK_START) === "sunday" ? 0 : 1);

  return (
    <View class="gap-1">
      <SectionHeading label={props.label} />
      <View class="flex-row items-center gap-2">
        <DatePicker
          label={`${props.label}日`}
          value={props.committedDate}
          placeholder={props.datePlaceholder}
          defaultMonth={workspaceClock()?.today ?? null}
          firstDayOfWeek={firstDayOfWeek()}
          cleanable={true}
          clearLabel={props.clearLabel}
          class="min-w-0 flex-1"
          onChange={(next) => {
            if (next === null) {
              props.onClear();
            } else if (next !== props.committedDate) {
              props.onPatchDate(next);
            }
          }}
        />
        <TimeField
          label={`${props.label}时间`}
          value={props.committedTime}
          disabled={props.committedDate === null}
          class="shrink-0"
          onChange={(next) => {
            props.onPatchTime(next || null);
          }}
        />
      </View>
    </View>
  );
}

/** Full Task Detail editor rendered in the right context panel. */
export function TaskDetail(props: { taskId: number }) {
  const aggregate = computed<TaskAggregateDto | null>(() => {
    workspaceRevision();
    return workspaceInstance()?.task(props.taskId) ?? null;
  });

  const milestones = computed<MilestoneDto[]>(() => {
    const projectId = aggregate()?.task.projectId;
    if (!projectId) return [];
    workspaceRevision();
    return workspaceInstance()?.milestones(projectId) ?? [];
  });

  const linkedDocs = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.taskCardDocuments(props.taskId, null) ?? [];
  });

  const newSubtask = signal("");
  const newTag = signal("");

  const addSubtask = () => {
    const trimmed = newSubtask().trim();
    if (!trimmed) return;
    requireWorkspace().addSubtask(props.taskId, trimmed);
    newSubtask.set("");
  };

  const addTag = () => {
    const trimmed = newTag().trim();
    if (!trimmed) return;
    const ws = requireWorkspace();
    const tag = ws.ensureTag(trimmed);
    ws.attachTag(props.taskId, tag.id);
    newTag.set("");
  };

  const patchTask = (patch: Parameters<ReturnType<typeof requireWorkspace>["updateTask"]>[1]) => {
    requireWorkspace().updateTask(props.taskId, patch);
  };

  return (
    <Scroll class="flex-1">
      <View class="gap-4 p-3">
        {/* Header: completion circle, status label, close */}
        <View class="flex-row items-center gap-2">
          <TaskCircle
            checked={aggregate()?.task.status === "done"}
            label={`完成 ${aggregate()?.task.title ?? ""}`}
            onToggle={() => toggleTaskCircleWithSound(props.taskId)}
          />
          <Text class="text-xs text-fg-muted">
            {aggregate() ? statusLabel(aggregate()!.task.status) : ""}
          </Text>
          <View class="flex-1" />
          <PanelIconButton icon="close" label="关闭任务详情" onPress={() => selectTask(null)} />
        </View>

        {/* Title */}
        <Input
          accessibilityLabel="任务标题"
          placeholder="任务标题"
          value={aggregate()?.task.title ?? ""}
          class="text-base font-semibold"
          onChange={(e) => patchTask({ title: e.value })}
        />

        {/* Status */}
        <View class="gap-1">
          <SectionHeading label="状态" />
          <SegmentedControl
            label="状态"
            kind="pills"
            options={STATUS_OPTIONS}
            value={aggregate()?.task.status ?? "todo"}
            onChange={(status) => patchTask({ status })}
          />
        </View>

        {/* Priority */}
        <View class="gap-1">
          <SectionHeading label="优先级" />
          <SegmentedControl
            label="优先级"
            kind="pills"
            options={PRIORITY_OPTIONS}
            value={aggregate()?.task.priority ?? "none"}
            onChange={(priority) => patchTask({ priority })}
          />
        </View>

        {/* Independent Scheduled & Due editors */}
        <View class="gap-3">
          <DateTimeEditor
            taskId={props.taskId}
            label="排期"
            datePlaceholder="排期日 (YYYY-MM-DD)"
            clearLabel="清除排期"
            committedDate={aggregate()?.task.scheduledDate ?? null}
            committedTime={aggregate()?.task.scheduledTime ?? null}
            onPatchDate={(date) =>
              patchTask({
                scheduledDate: date === null ? { op: "clear" } : { op: "set", value: date },
              })
            }
            onPatchTime={(time) =>
              patchTask({
                scheduledTime: time === null ? { op: "clear" } : { op: "set", value: time },
              })
            }
            onClear={() =>
              patchTask({
                scheduledDate: { op: "clear" },
                scheduledTime: { op: "clear" },
              })
            }
          />
          <DateTimeEditor
            taskId={props.taskId}
            label="截止"
            datePlaceholder="截止日 (YYYY-MM-DD)"
            clearLabel="清除截止"
            committedDate={aggregate()?.task.dueDate ?? null}
            committedTime={aggregate()?.task.dueTime ?? null}
            onPatchDate={(date) =>
              patchTask({
                dueDate: date === null ? { op: "clear" } : { op: "set", value: date },
              })
            }
            onPatchTime={(time) =>
              patchTask({
                dueTime: time === null ? { op: "clear" } : { op: "set", value: time },
              })
            }
            onClear={() =>
              patchTask({
                dueDate: { op: "clear" },
                dueTime: { op: "clear" },
              })
            }
          />
        </View>

        {/* Project selector */}
        <View class="gap-1">
          <SectionHeading label="项目" />
          <View class="flex-row flex-wrap gap-1">
            <OptionChip
              label="无项目"
              selected={(aggregate()?.task.projectId ?? null) === null}
              onPress={() => patchTask({ projectId: { op: "clear" } })}
            />
            <Each of={liveProjects()} key={(p) => p.id}>
              {(project) => (
                <OptionChip
                  label={project().name}
                  selected={aggregate()?.task.projectId === project().id}
                  onPress={() => patchTask({ projectId: { op: "set", value: project().id } })}
                />
              )}
            </Each>
          </View>
        </View>

        {/* Milestone selector */}
        <View class="gap-1">
          <SectionHeading label="里程碑" />
          <If
            when={(aggregate()?.task.projectId ?? null) !== null}
            else={<Text class="text-xs text-fg-muted">先关联项目，再选择里程碑</Text>}
          >
            <View class="flex-row flex-wrap gap-1">
              <OptionChip
                label="无里程碑"
                selected={(aggregate()?.task.milestoneId ?? null) === null}
                onPress={() => patchTask({ milestoneId: { op: "clear" } })}
              />
              <Each of={milestones()} key={(m) => m.id}>
                {(milestone) => (
                  <OptionChip
                    label={milestone().title}
                    selected={aggregate()?.task.milestoneId === milestone().id}
                    onPress={() => patchTask({ milestoneId: { op: "set", value: milestone().id } })}
                  />
                )}
              </Each>
            </View>
          </If>
        </View>

        {/* Subtasks */}
        <View class="gap-1">
          <SectionHeading label="子任务" />
          <View class="gap-1">
            <Each of={aggregate()?.subtasks ?? []} key={(sub) => sub.id}>
              {(subtask) => (
                <View class="flex-row items-center gap-2">
                  <InlineCheckbox
                    checked={subtask().done}
                    label={
                      subtask().done ? `标记未完成 ${subtask().title}` : `完成 ${subtask().title}`
                    }
                    onChange={(done) => requireWorkspace().setSubtaskDone(subtask().id, done)}
                  />
                  <Text
                    class={`min-w-0 flex-1 text-sm ${
                      subtask().done ? "text-fg-muted line-through" : "text-fg-body"
                    }`}
                  >
                    {subtask().title}
                  </Text>
                  <PanelIconButton
                    icon="close"
                    label="删除子任务"
                    onPress={() => requireWorkspace().removeSubtask(subtask().id)}
                  />
                </View>
              )}
            </Each>
          </View>
          <View class="flex-row items-center gap-2 pt-1">
            <Input
              accessibilityLabel="新子任务"
              placeholder="添加子任务，回车保存"
              value={newSubtask()}
              class="flex-1"
              onChange={(e) => newSubtask.set(e.value)}
              onSubmit={addSubtask}
            />
            <Button variant="soft" size="sm" label="添加" onPress={addSubtask} />
          </View>
        </View>

        {/* Tags */}
        <View class="gap-1">
          <SectionHeading label="标签" />
          <View class="flex-row flex-wrap gap-1">
            <Each of={aggregate()?.tags ?? []} key={(tag) => tag.id}>
              {(tag) => (
                <View class="flex-row items-center gap-1 rounded-md bg-info-soft px-1.5 py-0.5">
                  <Text class="text-xs text-info">#{tag().name}</Text>
                  <BareButton
                    accessibilityLabel={`移除标签 ${tag().name}`}
                    onPress={() => requireWorkspace().detachTag(props.taskId, tag().id)}
                    class="size-4 items-center justify-center rounded-full hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                  >
                    <Icon name="close" size={10} color="fg-muted" />
                  </BareButton>
                </View>
              )}
            </Each>
          </View>
          <View class="flex-row items-center gap-2 pt-1">
            <Input
              autoCorrect={false}
              spellCheck={false}
              accessibilityLabel="新标签"
              placeholder="添加标签，回车保存"
              value={newTag()}
              class="flex-1"
              onChange={(e) => newTag.set(e.value)}
              onSubmit={addTag}
            />
            <Button variant="soft" size="sm" label="添加" onPress={addTag} />
          </View>
        </View>

        {/* Memo */}
        <Textarea
          accessibilityLabel="备注"
          placeholder="备注"
          value={aggregate()?.task.memo ?? ""}
          class="min-h-16"
          onChange={(e) => patchTask({ memo: e.value })}
        />

        {/* Linked Documents */}
        <View class="gap-1">
          <SectionHeading label="关联文档" />
          <If
            when={linkedDocs().length > 0}
            else={<Text class="text-xs text-fg-muted">还没有文档关联此任务。</Text>}
          >
            <View class="gap-0.5">
              <Each of={linkedDocs()} key={(doc) => doc.id}>
                {(doc) => (
                  <ActionRow
                    label={doc().title}
                    accessibilityLabel={`打开文档 ${doc().title}`}
                    onPress={() => openOrFocus({ kind: "document", id: doc().id })}
                  />
                )}
              </Each>
            </View>
          </If>
        </View>

        {/* Trash */}
        <View class="pt-2">
          <Button
            variant="danger"
            label="移入回收站"
            onPress={() => {
              requireWorkspace().moveTaskToTrash(props.taskId);
              selectTask(null);
            }}
          />
        </View>
      </View>
    </Scroll>
  );
}
