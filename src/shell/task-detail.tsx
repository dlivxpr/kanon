import type { MilestoneDto, PriorityDto, TaskAggregateDto, TaskStatusDto } from "kanon-native";
import { computed, linkedSignal, Scroll, signal, Text, View } from "nsh";

import {
  liveProjects,
  openOrFocus,
  requireWorkspace,
  selectTask,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  Button,
  DATE_CORRECTION,
  FieldError,
  Icon,
  InlineCheckbox,
  Input,
  PanelIconButton,
  SectionHeading,
  SegmentedControl,
  TaskCircle,
  Textarea,
  type SegmentedOption,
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

function isValidIsoDate(text: string): boolean {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
  if (!match) return false;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return false;
  const date = new Date(Date.UTC(year, month - 1, day));
  return (
    date.getUTCFullYear() === year &&
    date.getUTCMonth() === month - 1 &&
    date.getUTCDate() === day
  );
}

function isValidHhMm(text: string): boolean {
  const match = /^(\d{2}):(\d{2})$/.exec(text);
  if (!match) return false;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  return hour <= 23 && minute <= 59;
}

function OptionChip(props: { label: string; selected: boolean; onPress: () => void }) {
  return (
    <BareButton
      accessibilityLabel={`选择 ${props.label}`}
      selected={props.selected}
      onPress={props.onPress}
      class={`min-h-6.5 items-center justify-center rounded-full border px-2 py-0.5 hover:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink ${
        props.selected
          ? "border-accent bg-accent-soft"
          : "border-border-default bg-transparent"
      }`}
    >
      <Text class={`text-xs ${props.selected ? "text-accent" : "text-fg-body"}`}>
        {props.label}
      </Text>
    </BareButton>
  );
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
  const dateDraft = linkedSignal(() => props.committedDate ?? "");
  const dateError = linkedSignal<string | null>(() =>
    props.committedDate && !isValidIsoDate(props.committedDate) ? DATE_CORRECTION : null,
  );
  const timeDraft = linkedSignal(() => props.committedTime ?? "");

  return (
    <View class="gap-1">
      <SectionHeading label={props.label} />
      <View class="flex-row items-center gap-2">
        <Input
          autoCorrect={false}
          value={dateDraft()}
          placeholder={props.datePlaceholder}
          accessibilityLabel={`${props.label}日`}
          submitBehavior="submit"
          class="flex-1 tabular-nums"
          onChange={(e) => {
            const text = e.value;
            dateDraft.set(text);
            if (text.length >= 10 && !isValidIsoDate(text)) {
              dateError.set(DATE_CORRECTION);
              return;
            }
            dateError.set(null);
            if (isValidIsoDate(text) && text !== props.committedDate) {
              props.onPatchDate(text);
            }
          }}
          onSubmit={(e) => {
            const text = e.text.trim();
            if (!text) {
              dateDraft.set("");
              dateError.set(null);
              if (props.committedDate !== null) {
                props.onPatchDate(null);
              }
            } else if (!isValidIsoDate(text)) {
              dateError.set(DATE_CORRECTION);
            }
          }}
        />
        <Input
          autoCorrect={false}
          value={timeDraft()}
          placeholder="时分 (HH:MM)"
          accessibilityLabel={`${props.label}时间`}
          class="w-20 min-h-7.5 px-2 text-[13px] tabular-nums"
          onChange={(e) => {
            const text = e.value;
            timeDraft.set(text);
            if (isValidHhMm(text)) {
              props.onPatchTime(text);
            } else if (!text.trim()) {
              props.onPatchTime(null);
            }
          }}
        />
        <If
          when={
            props.committedDate !== null ||
            dateDraft().trim().length > 0 ||
            timeDraft().trim().length > 0
          }
        >
          <PanelIconButton
            icon="close"
            label={props.clearLabel}
            onPress={() => {
              dateDraft.set("");
              dateError.set(null);
              timeDraft.set("");
              props.onClear();
            }}
          />
        </If>
      </View>
      <FieldError message={dateError()} />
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
          <PanelIconButton
            icon="close"
            label="关闭任务详情"
            onPress={() => selectTask(null)}
          />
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
                  onPress={() =>
                    patchTask({ projectId: { op: "set", value: project().id } })
                  }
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
            else={<Text class="text-[11px] text-fg-muted">先关联项目，再选择里程碑</Text>}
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
                    onPress={() =>
                      patchTask({ milestoneId: { op: "set", value: milestone().id } })
                    }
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
                    label={subtask().done ? `标记未完成 ${subtask().title}` : `完成 ${subtask().title}`}
                    onChange={(done) =>
                      requireWorkspace().setSubtaskDone(subtask().id, done)
                    }
                  />
                  <Text
                    class={`min-w-0 flex-1 text-[13px] ${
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
                  <Text class="text-[11px] text-info">#{tag().name}</Text>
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
            else={<Text class="text-[11px] text-fg-muted">还没有文档关联此任务。</Text>}
          >
            <View class="gap-0.5">
              <Each of={linkedDocs()} key={(doc) => doc.id}>
                {(doc) => (
                  <BareButton
                    accessibilityLabel={`打开文档 ${doc().title}`}
                    onPress={() => openOrFocus({ kind: "document", id: doc().id })}
                    class="w-full flex-row items-center rounded-(--radius-row) px-2 py-1 hover:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
                  >
                    <Text
                      style={{ numberOfLines: 1 }}
                      class="text-[13px] text-fg-body"
                    >
                      {doc().title}
                    </Text>
                  </BareButton>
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
