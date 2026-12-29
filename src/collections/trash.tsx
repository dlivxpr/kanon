import { computed, List, signal, Text, View } from "nsh";

import { requireWorkspace, workspaceInstance, workspaceRevision } from "../store";
import {
  Button,
  DialogCard,
  EmptyState,
  FieldError,
  Icon,
  SectionHeading,
  type IconName,
} from "../ui";

type TrashSectionKind = "book" | "project" | "task" | "note" | "node";

type TrashRow =
  | {
      rowKind: "section";
      key: string;
      section: TrashSectionKind;
      title: string;
      note: string | null;
    }
  | {
      rowKind: "item";
      key: string;
      kind: TrashSectionKind;
      id: number;
      emoji: string | null;
      icon: IconName | null;
      title: string;
      bookTrashed: boolean;
    };

interface PurgeTarget {
  kind: TrashSectionKind;
  id: number;
}

const PREFIX_BY_KIND: Record<TrashSectionKind, string> = {
  book: "kb",
  project: "project",
  task: "task",
  note: "note",
  node: "node",
};

function purgeWarning(kind: TrashSectionKind): { title: string; description: string } {
  switch (kind) {
    case "book":
      return {
        title: "彻底删除知识库？",
        description: "知识库及其中的目录和文档将无法恢复。",
      };
    case "project":
      return {
        title: "彻底删除项目？",
        description: "项目无法恢复。任务将解除归属，知识库和文档不受影响。",
      };
    case "task":
      return {
        title: "彻底删除任务？",
        description: "任务无法恢复；文档中的关联任务卡片将失效。",
      };
    case "note":
      return {
        title: "彻底删除小记？",
        description: "删除后无法恢复。",
      };
    case "node":
      return {
        title: "彻底删除目录？",
        description: "该目录及其仍在回收站中的下级目录和文档将无法恢复。",
      };
  }
}

function restoreTrashItem(kind: TrashSectionKind, id: number): void {
  const ws = requireWorkspace();
  switch (kind) {
    case "book":
      ws.restoreKnowledgeBase(id);
      break;
    case "project":
      ws.restoreProject(id);
      break;
    case "task":
      ws.restoreTask(id);
      break;
    case "note":
      ws.restoreQuickNote(id);
      break;
    case "node":
      ws.restoreCatalogNode(id);
      break;
  }
}

function confirmPurgeItem(target: PurgeTarget): boolean {
  const ws = requireWorkspace();
  try {
    switch (target.kind) {
      case "book":
        ws.deleteKnowledgeBasePermanent(target.id);
        break;
      case "project":
        ws.deleteProjectPermanent(target.id);
        break;
      case "task":
        ws.deleteTaskPermanent(target.id);
        break;
      case "note":
        ws.deleteQuickNotePermanent(target.id);
        break;
      case "node":
        ws.deleteCatalogNodePermanent(target.id);
        break;
    }
    return true;
  } catch {
    return false;
  }
}

function TrashItemRow(props: {
  item: () => Extract<TrashRow, { rowKind: "item" }>;
  onRequestPurge: (target: PurgeTarget) => void;
}) {
  const prefix = () => PREFIX_BY_KIND[props.item().kind];
  return (
    <View class="mx-auto w-full max-w-[860px]">
      <View class="flex-row items-center gap-3 rounded-(--radius-row) border border-border-subtle px-3 py-2">
        <If when={props.item().emoji !== null}>
          <Text class="text-lg">{props.item().emoji ?? ""}</Text>
        </If>
        <If when={props.item().icon !== null}>
          <Icon name={props.item().icon ?? "document"} size={16} color="fg-muted" />
        </If>
        <Text
          style={{ numberOfLines: 1 }}
          class="min-w-0 flex-1 text-sm text-fg-primary"
        >
          {props.item().title}
        </Text>
        <View class="shrink-0 flex-row items-center gap-3">
          <If
            when={props.item().bookTrashed}
            else={
              <Button
                testID={`${prefix()}-restore-${props.item().id}`}
                variant="soft"
                label="恢复"
                onPress={() => restoreTrashItem(props.item().kind, props.item().id)}
              />
            }
          >
            <Text class="text-sm text-fg-muted">请先恢复知识库</Text>
          </If>
          <Button
            testID={`${prefix()}-delete-${props.item().id}`}
            variant="danger"
            label="彻底删除"
            onPress={() =>
              props.onRequestPurge({
                kind: props.item().kind,
                id: props.item().id,
              })
            }
          />
        </View>
      </View>
    </View>
  );
}

/**
 * Trash view displaying trashed Knowledge Bases, Projects, Tasks, Quick Notes,
 * and Catalog Nodes with restore guards and permanent-delete confirmation
 * following domain cleanup rules (ADR-0001).
 */
export function TrashView() {
  const purge = signal<PurgeTarget | null>(null);
  const purgeFailed = signal(false);

  const closePurge = () => {
    purgeFailed.set(false);
    purge.set(null);
  };

  const rows = computed<TrashRow[]>(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return [];

    const books = ws.trashedKnowledgeBases();
    const projects = ws.trashedProjects();
    const tasks = ws.trashedTasks();
    const notes = ws.trashedQuickNotes();
    const nodes = ws.trashedCatalogNodesAll();
    const trashedBookIds = new Set(books.map((b) => b.id));

    const out: TrashRow[] = [];
    if (books.length > 0) {
      out.push({
        rowKind: "section",
        key: "sec:book",
        section: "book",
        title: "知识库",
        note: null,
      });
      for (const kb of books) {
        out.push({
          rowKind: "item",
          key: `item:book:${kb.id}`,
          kind: "book",
          id: kb.id,
          emoji: kb.icon,
          icon: null,
          title: kb.name,
          bookTrashed: false,
        });
      }
    }
    if (projects.length > 0) {
      out.push({
        rowKind: "section",
        key: "sec:project",
        section: "project",
        title: "项目",
        note: "彻底删除项目会解除任务归属，但不会删除任务、知识库或文档。",
      });
      for (const project of projects) {
        out.push({
          rowKind: "item",
          key: `item:project:${project.id}`,
          kind: "project",
          id: project.id,
          emoji: project.emoji,
          icon: null,
          title: project.name,
          bookTrashed: false,
        });
      }
    }
    if (tasks.length > 0) {
      out.push({
        rowKind: "section",
        key: "sec:task",
        section: "task",
        title: "任务",
        note: null,
      });
      for (const agg of tasks) {
        out.push({
          rowKind: "item",
          key: `item:task:${agg.task.id}`,
          kind: "task",
          id: agg.task.id,
          emoji: null,
          icon: "tasks",
          title: agg.task.title,
          bookTrashed: false,
        });
      }
    }
    if (notes.length > 0) {
      out.push({
        rowKind: "section",
        key: "sec:note",
        section: "note",
        title: "小记",
        note: null,
      });
      for (const note of notes) {
        out.push({
          rowKind: "item",
          key: `item:note:${note.id}`,
          kind: "note",
          id: note.id,
          emoji: null,
          icon: null,
          title: note.content.split(/\r?\n/)[0] ?? "",
          bookTrashed: false,
        });
      }
    }
    if (nodes.length > 0) {
      out.push({
        rowKind: "section",
        key: "sec:node",
        section: "node",
        title: "目录",
        note: "彻底删除目录只会移除仍在回收站中的子树与文档；绑定到被删除目录的项目将解除绑定。",
      });
      for (const node of nodes) {
        out.push({
          rowKind: "item",
          key: `item:node:${node.id}`,
          kind: "node",
          id: node.id,
          emoji: null,
          icon: node.documentId !== null ? "document" : "folder",
          title: node.title,
          bookTrashed: trashedBookIds.has(node.bookId),
        });
      }
    }
    return out;
  });

  return (
    <View class="min-h-0 flex-1 flex-col">
      <List
        testID="trash-list"
        each={rows()}
        keyExtractor={(row) => row.key}
        estimatedItemSize={52}
        contentClass="p-5 gap-2"
        class="min-h-0 flex-1"
        header={
          <View class="mx-auto w-full max-w-[860px] pb-2">
            <Text role="header" class="text-[28px] font-bold text-fg-primary">
              回收站
            </Text>
          </View>
        }
        empty={
          <View class="mx-auto w-full max-w-[860px] pt-10">
            <EmptyState
              title="回收站是空的"
              hint="移入回收站的知识库、项目、目录、任务和小记会在这里出现"
            />
          </View>
        }
      >
        {(row) => {
          const rowKind = computed(() => row().rowKind);
          return rowKind() === "section" ? (
            <View class="mx-auto w-full max-w-[860px] flex-col gap-2 pt-2">
              <SectionHeading
                label={
                  row().rowKind === "section"
                    ? (row() as Extract<TrashRow, { rowKind: "section" }>).title
                    : ""
                }
              />
              <If
                when={
                  row().rowKind === "section" &&
                  (row() as Extract<TrashRow, { rowKind: "section" }>).note !== null
                }
              >
                <Text class="text-[11px] text-fg-muted">
                  {row().rowKind === "section"
                    ? ((row() as Extract<TrashRow, { rowKind: "section" }>).note ?? "")
                    : ""}
                </Text>
              </If>
            </View>
          ) : (
            <TrashItemRow
              item={row as () => Extract<TrashRow, { rowKind: "item" }>}
              onRequestPurge={(target) => {
                purgeFailed.set(false);
                purge.set(target);
              }}
            />
          );
        }}
      </List>

      <If when={purge()}>
        {(target) => {
          const copy = () => purgeWarning(target().kind);
          return (
            <DialogCard
              open={true}
              role="alertdialog"
              title={copy().title}
              description={copy().description}
              onOpenChange={(open) => {
                if (!open) closePurge();
              }}
              onCancel={closePurge}
              footer={
                <>
                  <Button variant="ghost" label="取消" onPress={closePurge} />
                  <Button
                    variant="danger"
                    label="确认删除"
                    onPress={() => {
                      if (confirmPurgeItem(target())) {
                        closePurge();
                      } else {
                        purgeFailed.set(true);
                      }
                    }}
                  />
                </>
              }
            >
              <FieldError
                message={purgeFailed() ? "删除未完成。内容仍在回收站中。" : null}
              />
            </DialogCard>
          );
        }}
      </If>
    </View>
  );
}
