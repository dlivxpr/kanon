import type {
  CatalogEntryDto,
  KanonWorkspace,
  MilestoneDto,
  ProjectDocsTargetDto,
  TaskAggregateDto,
  TaskStatusDto,
} from "kanon-native";

import { parseIsoDate } from "../today/date";
import { DATE_CORRECTION } from "../ui";

/** Preset Project data colors matching `ext/kanon-native/src/projects/mod.rs`. */
export const PROJECT_COLORS: readonly { value: string; name: string }[] = [
  { value: "#547093", name: "岩蓝" },
  { value: "#80ad8d", name: "苔绿" },
  { value: "#c9a168", name: "砂金" },
  { value: "#d9977f", name: "陶粉" },
  { value: "#9a8fb8", name: "雾紫" },
  { value: "#c17070", name: "砖红" },
];

/** Preset Project emoji markers. */
export const PROJECT_EMOJIS: readonly string[] = ["📌", "🚀", "🎯", "🛠", "🌱", "📦"];

/** Ordered workflow statuses displayed in Project Task list and Kanban board. */
export const PROJECT_STATUSES: readonly TaskStatusDto[] = [
  "todo",
  "doing",
  "done",
  "cancelled",
];

/** Localized label for a Task workflow status. */
export function statusLabel(status: TaskStatusDto): string {
  switch (status) {
    case "todo":
      return "待办";
    case "doing":
      return "进行中";
    case "done":
      return "已完成";
    case "cancelled":
      return "已取消";
  }
}

/** Stable `testID` segment matching legacy UI tests (`kanban-cancel`). */
export function laneKey(status: TaskStatusDto): string {
  return status === "cancelled" ? "cancel" : status;
}

/** Live completion progress stats for a list of Tasks. */
export function computeProgress(tasks: readonly TaskAggregateDto[]): {
  done: number;
  doing: number;
  total: number;
  percent: number;
} {
  let done = 0;
  let doing = 0;
  for (const agg of tasks) {
    if (agg.task.status === "done") done += 1;
    else if (agg.task.status === "doing") doing += 1;
  }
  const total = tasks.length;
  const percent = total > 0 ? Math.floor((done * 100) / total) : 0;
  return { done, doing, total, percent };
}

/** Validates an optional floating local `YYYY-MM-DD` target date input. */
export function normalizeTargetDate(
  raw: string,
): { ok: true; value: string | null } | { ok: false; error: string } {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return { ok: true, value: null };
  }
  if (!parseIsoDate(trimmed)) {
    return { ok: false, error: DATE_CORRECTION };
  }
  return { ok: true, value: trimmed };
}

/** Row model for the virtualized Project Task list. */
export type ProjectTaskRow =
  | { kind: "header"; key: string; title: string; count: number }
  | { kind: "task"; key: string; taskId: number };

/** Builds flattened grouped rows for the Project Task list (status or milestone grouping). */
export function buildProjectTaskRows(
  tasks: readonly TaskAggregateDto[],
  milestones: readonly MilestoneDto[],
  statusFilter: TaskStatusDto | null,
  byMilestone: boolean,
): ProjectTaskRow[] {
  const rows: ProjectTaskRow[] = [];
  const pushGroup = (key: string, title: string, ids: number[]) => {
    if (ids.length === 0) return;
    rows.push({ kind: "header", key, title, count: ids.length });
    for (const id of ids) {
      rows.push({ kind: "task", key: `task-${id}`, taskId: id });
    }
  };

  if (!byMilestone) {
    for (const status of PROJECT_STATUSES) {
      if (statusFilter !== null && status !== statusFilter) continue;
      const matching = tasks
        .filter((item) => item.task.status === status)
        .map((item) => item.task.id);
      pushGroup(`status-${status}`, statusLabel(status), matching);
    }
    return rows;
  }

  for (const milestone of milestones) {
    const matching = tasks
      .filter(
        (item) =>
          (statusFilter === null || item.task.status === statusFilter) &&
          item.task.milestoneId === milestone.id,
      )
      .map((item) => item.task.id);
    pushGroup(`milestone-${milestone.id}`, milestone.title, matching);
  }
  const unassigned = tasks
    .filter(
      (item) =>
        (statusFilter === null || item.task.status === statusFilter) &&
        item.task.milestoneId === null,
    )
    .map((item) => item.task.id);
  pushGroup("milestone-unassigned", "未分配里程碑", unassigned);
  return rows;
}

/** JSON-serializable native drag payload carried by Kanban board cards. */
export interface BoardCardDragPayload {
  kind: "kanon-board-card";
  taskId: number;
  fromStatus: TaskStatusDto;
}

export function isBoardCardDrag(value: unknown): value is BoardCardDragPayload {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Record<string, unknown>;
  return (
    candidate.kind === "kanon-board-card" &&
    typeof candidate.taskId === "number" &&
    typeof candidate.fromStatus === "string"
  );
}

export function canDropBoardCard(value: unknown, targetStatus: TaskStatusDto): boolean {
  return isBoardCardDrag(value) && value.fromStatus !== targetStatus;
}

/** Resolved ADR-0001 link status for a Project's Linked Documents sub-view. */
export type ProjectLinkStatus =
  | { kind: "unbound" }
  | {
      kind: "trashed";
      target: ProjectDocsTargetDto;
      bookInTrash: boolean;
      name: string;
    }
  | {
      kind: "bound";
      target: ProjectDocsTargetDto;
    };

/** Determines whether a Project is unbound, pointing at a trashed target, or actively bound. */
export function resolveProjectLinkStatus(
  ws: KanonWorkspace | null,
  projectId: number,
): ProjectLinkStatus {
  if (!ws) return { kind: "unbound" };
  const target = ws.projectDocumentTarget(projectId);
  if (!target) return { kind: "unbound" };

  const bookInTrash = ws.trashedKnowledgeBases().some((book) => book.id === target.bookId);
  const nodeInTrash =
    target.groupNodeId !== null && ws.catalogNodeIsTrashed(target.groupNodeId);

  if (bookInTrash) {
    const bookName = ws.knowledgeBase(target.bookId)?.name ?? "";
    return {
      kind: "trashed",
      target,
      bookInTrash: true,
      name: bookName,
    };
  }
  if (nodeInTrash && target.groupNodeId !== null) {
    const nodeTitle = ws.catalogNode(target.groupNodeId)?.title ?? "";
    return {
      kind: "trashed",
      target,
      bookInTrash: false,
      name: nodeTitle,
    };
  }
  return { kind: "bound", target };
}

/** Resolves the open Document ID inside a Project's Linked Documents sub-view when live. */
export function visibleProjectDocument(
  ws: KanonWorkspace | null,
  documentId: number | null,
): number | null {
  if (!ws || documentId === null) return null;
  if (!ws.document(documentId)) return null;
  const node = ws.catalogNodeOfDocument(documentId);
  if (!node) return null;
  if (ws.catalogNodeIsTrashed(node.id)) return null;
  return documentId;
}

/** Filters a Knowledge Base outline to pure grouping Catalog Nodes eligible for Project binding. */
export function groupingCatalogEntries(
  outline: readonly CatalogEntryDto[],
): CatalogEntryDto[] {
  return outline.filter((entry) => entry.node.documentId === null);
}
