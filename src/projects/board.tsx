import type { TaskAggregateDto, TaskStatusDto } from "kanon-native";
import { computed, List, Scroll, signal, Text, untracked, View } from "nsh";

import { isTaskOverdueAt, openTaskDetail } from "../shell/task-row";
import {
  openOrFocus,
  requireWorkspace,
  workspaceClock,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import { BareButton, Button, DragPreviewCapsule, Menu, MenuItem, PanelIconButton } from "../ui";
import {
  type BoardCardDragPayload,
  canDropBoardCard,
  isBoardCardDrag,
  laneKey,
  PROJECT_STATUSES,
  statusLabel,
} from "./helpers";

function CardMoveMenu(props: {
  taskId: () => number;
  title: () => string;
  current: TaskStatusDto;
  open: () => boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const targets = PROJECT_STATUSES.filter((status) => status !== props.current);
  return (
    <Menu
      open={props.open()}
      onOpenChange={(e) => props.onOpenChange(e.open)}
      popupClass="w-[160px]"
      trigger={
        <PanelIconButton
          icon="more"
          label={`移动 ${props.title()}`}
          selected={props.open()}
          hasPopup={true}
          expanded={props.open()}
        />
      }
    >
      <Each of={targets} key={(s) => s}>
        {(status) => (
          <MenuItem
            label={`移到${statusLabel(status())}`}
            onSelect={() => {
              props.onOpenChange(false);
              requireWorkspace().updateTask(untracked(props.taskId), {
                status: status(),
              });
            }}
          />
        )}
      </Each>
    </Menu>
  );
}

function BoardCard(props: {
  card: () => TaskAggregateDto;
  current: TaskStatusDto;
  draggingTaskId: () => number | null;
  openMenuTaskId: () => number | null;
  onMenuOpenChange: (taskId: number, open: boolean) => void;
}) {
  const taskId = () => props.card().task.id;
  const title = () => props.card().task.title;
  const dueDate = () => props.card().task.dueDate;
  const priority = () => props.card().task.priority;
  const overdue = computed(() => {
    const snap = workspaceClock();
    if (!snap) return false;
    const hhmm = `${String(snap.hour).padStart(2, "0")}:${String(snap.minute).padStart(2, "0")}`;
    return isTaskOverdueAt(props.card().task, snap.today, hhmm);
  });
  const subtaskCounts = () => {
    const subs = props.card().subtasks;
    const done = subs.filter((s) => s.done).length;
    return { done, total: subs.length };
  };
  const firstDoc = computed(() => {
    const id = taskId();
    workspaceRevision();
    return workspaceInstance()?.taskCardDocuments(id, 1)[0] ?? null;
  });
  const isDragging = () => props.draggingTaskId() === taskId();

  const dragPayload = (): BoardCardDragPayload => ({
    kind: "kanon-board-card",
    taskId: taskId(),
    fromStatus: props.current,
  });

  return (
    <View
      testID="kanban-card"
      dragValue={dragPayload()}
      dragPreview={<DragPreviewCapsule icon="tasks" label={title()} />}
      style={{ opacity: isDragging() ? 0.4 : 1 }}
      class="flex-col gap-1 rounded-(--radius-row) border border-border-subtle bg-card p-2"
    >
      <View class="flex-row items-start gap-1">
        <BareButton
          accessibilityLabel={`打开任务 ${title()}`}
          onPress={() => openTaskDetail(untracked(taskId))}
          class="min-w-0 flex-1 items-start justify-start focus-visible:outline-2 focus-visible:outline-accent-ink"
        >
          <Text style={{ numberOfLines: 2 }} class="text-sm text-fg-primary">
            {title()}
          </Text>
        </BareButton>
        <CardMoveMenu
          taskId={taskId}
          title={title}
          current={props.current}
          open={() => props.openMenuTaskId() === taskId()}
          onOpenChange={(open) => props.onMenuOpenChange(untracked(taskId), open)}
        />
      </View>

      <View class="flex-row flex-wrap items-center gap-2">
        <If when={dueDate()}>
          {(due) => (
            <Text class={`text-xs tabular-nums ${overdue() ? "text-danger" : "text-fg-muted"}`}>
              {due()}
            </Text>
          )}
        </If>
        <If when={priority() === "high"}>
          <Text class="text-xs text-warning">高优先级</Text>
        </If>
        <If when={subtaskCounts().total > 0}>
          <Text class="text-xs text-fg-muted tabular-nums">
            {`${subtaskCounts().done}/${subtaskCounts().total}`}
          </Text>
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
      </View>
    </View>
  );
}

function LaneColumn(props: {
  status: TaskStatusDto;
  items: () => TaskAggregateDto[];
  draggingTaskId: () => number | null;
  openMenuTaskId: () => number | null;
  onMenuOpenChange: (taskId: number, open: boolean) => void;
  overStatus: () => TaskStatusDto | null;
  onDragEnterCard: (taskId: number) => void;
  onDragOverLane: (taskId: number, status: TaskStatusDto) => void;
  onDragLeaveLane: (status: TaskStatusDto) => void;
  onDropOnLane: (payload: BoardCardDragPayload, status: TaskStatusDto) => void;
}) {
  const key = () => laneKey(props.status);
  const isOver = () => props.overStatus() === props.status;

  return (
    <View class="min-h-[240px] min-w-[180px] flex-1 flex-col gap-2">
      <View class="flex-row items-center justify-between px-1">
        <Text class="text-sm font-semibold text-fg-primary">{statusLabel(props.status)}</Text>
        <Text class="text-xs text-fg-muted tabular-nums">{String(props.items().length)}</Text>
      </View>

      <View
        testID={`kanban-${key()}`}
        canDrop={(value) => canDropBoardCard(value, props.status)}
        onDragEnter={(e) => {
          if (isBoardCardDrag(e.value)) {
            props.onDragEnterCard(e.value.taskId);
            if (e.value.fromStatus !== props.status) {
              props.onDragOverLane(e.value.taskId, props.status);
            }
          }
        }}
        onDragOver={(e) => {
          if (isBoardCardDrag(e.value) && e.value.fromStatus !== props.status) {
            props.onDragOverLane(e.value.taskId, props.status);
          }
        }}
        onDragLeave={() => props.onDragLeaveLane(props.status)}
        onDrop={(e) => {
          if (isBoardCardDrag(e.value)) {
            props.onDropOnLane(e.value, props.status);
          }
        }}
        class={`relative min-h-[240px] flex-1 flex-col rounded-(--radius-card) p-2 ${
          isOver() ? "bg-accent-soft" : "bg-panel-subtle"
        }`}
      >
        <If when={isOver()}>
          <View
            testID="kanban-hover-active"
            style={{ pointerEvents: "none" }}
            class="absolute inset-0"
          />
        </If>

        <List
          testID={`kanban-list-${key()}`}
          each={props.items()}
          keyExtractor={(item) => String(item.task.id)}
          estimatedItemSize={76}
          contentClass="gap-2"
          class="min-h-0 flex-1"
          empty={<Text class="p-2 text-xs text-fg-muted">暂无任务</Text>}
        >
          {(card) => (
            <BoardCard
              card={card}
              current={props.status}
              draggingTaskId={props.draggingTaskId}
              openMenuTaskId={props.openMenuTaskId}
              onMenuOpenChange={props.onMenuOpenChange}
            />
          )}
        </List>
      </View>
    </View>
  );
}

/**
 * Kanban board sub-view with native TSX cross-column drag-and-drop,
 * accessible `移动` menu fallback, optional `已取消` column (shown only while
 * non-empty), and virtualized card lists with zero row-local signals.
 */
export function ProjectBoard(props: { projectId: number }) {
  const draggingTaskId = signal<number | null>(null);
  const openMenuTaskId = signal<number | null>(null);
  const overStatus = signal<TaskStatusDto | null>(null);
  let dragSeq = 0;

  const tasks = computed<TaskAggregateDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.projectTasks(props.projectId) ?? [];
  });

  const todoItems = computed(() => tasks().filter((a) => a.task.status === "todo"));
  const doingItems = computed(() => tasks().filter((a) => a.task.status === "doing"));
  const doneItems = computed(() => tasks().filter((a) => a.task.status === "done"));
  const cancelledItems = computed(() => tasks().filter((a) => a.task.status === "cancelled"));

  const enterDrag = (taskId: number) => {
    dragSeq += 1;
    draggingTaskId.set(taskId);
  };

  const scheduleLeaveClear = () => {
    const seq = dragSeq;
    queueMicrotask(() => {
      if (dragSeq === seq) {
        draggingTaskId.set(null);
      }
    });
  };

  const clearDrag = () => {
    dragSeq += 1;
    draggingTaskId.set(null);
    overStatus.set(null);
  };

  const laneHandlers = {
    draggingTaskId,
    openMenuTaskId,
    onMenuOpenChange: (taskId: number, open: boolean) => {
      if (open) openMenuTaskId.set(taskId);
      else if (openMenuTaskId() === taskId) openMenuTaskId.set(null);
    },
    overStatus,
    onDragEnterCard: enterDrag,
    onDragOverLane: (taskId: number, status: TaskStatusDto) => {
      enterDrag(taskId);
      overStatus.set(status);
    },
    onDragLeaveLane: (status: TaskStatusDto) => {
      if (overStatus() === status) {
        overStatus.set(null);
      }
      scheduleLeaveClear();
    },
    onDropOnLane: (payload: BoardCardDragPayload, status: TaskStatusDto) => {
      if (payload.fromStatus !== status) {
        requireWorkspace().updateTask(payload.taskId, { status });
      }
      clearDrag();
    },
  };

  return (
    <Scroll testID="kanban-board-scroll" horizontal={true} class="min-h-0 min-w-0 flex-1">
      <View
        canDrop={isBoardCardDrag}
        onDragEnter={(e) => {
          if (isBoardCardDrag(e.value)) {
            enterDrag(e.value.taskId);
          }
          overStatus.set(null);
        }}
        onDragLeave={scheduleLeaveClear}
        onDrop={clearDrag}
        class="min-h-full min-w-full flex-row items-stretch gap-3 p-5"
      >
        <LaneColumn status="todo" items={todoItems} {...laneHandlers} />
        <LaneColumn status="doing" items={doingItems} {...laneHandlers} />
        <LaneColumn status="done" items={doneItems} {...laneHandlers} />
        <If when={cancelledItems().length > 0}>
          <LaneColumn status="cancelled" items={cancelledItems} {...laneHandlers} />
        </If>
      </View>
    </Scroll>
  );
}
