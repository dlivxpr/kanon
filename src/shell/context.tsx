import type { TaskAggregateDto } from "kanon-native";
import { computed, List, Scroll, signal, Text, View, type InputRef } from "nsh";

import {
  activeRoute,
  activeTab,
  openOrFocus,
  panelChoice,
  requestOutlineJump,
  requireWorkspace,
  selectedTaskId,
  taskGroups,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  Button,
  Icon,
  Menu,
  MenuItem,
  Panel,
  SectionHeading,
  SegmentedControl,
  SubmitField,
  TaskCircle,
  Textarea,
  type SegmentedOption,
} from "../ui";
import { TaskDetail } from "./task-detail";
import { MiniTaskRow, openTaskDetail, toggleTaskCircleWithSound } from "./task-row";

export type OverviewFilter = "all" | "high" | "done";
export type CaptureMode = "task" | "note";

const FILTER_OPTIONS: readonly { value: OverviewFilter; label: string }[] = [
  { value: "all", label: "全部任务" },
  { value: "high", label: "高优先级" },
  { value: "done", label: "已完成" },
];

const CAPTURE_OPTIONS: SegmentedOption<CaptureMode>[] = [
  { value: "task", label: "速记待办", icon: "tasks" },
  { value: "note", label: "速记小记", icon: "note" },
];

function filterLabel(value: OverviewFilter): string {
  return FILTER_OPTIONS.find((item) => item.value === value)?.label ?? "全部任务";
}

type OverviewRow =
  | { kind: "header"; key: string; title: string; count: number }
  | { kind: "task"; key: string; taskId: number };

function filterByPriority(items: TaskAggregateDto[], filter: OverviewFilter): TaskAggregateDto[] {
  if (filter === "high") {
    return items.filter((item) => item.task.priority === "high");
  }
  return items;
}

function flattenOverview(sections: readonly [string, TaskAggregateDto[]][]): OverviewRow[] {
  const rows: OverviewRow[] = [];
  for (const [title, items] of sections) {
    if (items.length === 0) continue;
    rows.push({ kind: "header", key: `hdr-${title}`, title, count: items.length });
    for (const item of items) {
      rows.push({ kind: "task", key: `task-${item.task.id}`, taskId: item.task.id });
    }
  }
  return rows;
}

function extractOutline(markdown: string, maxLevel: number): { level: number; text: string; ordinal: number }[] {
  const entries: { level: number; text: string; ordinal: number }[] = [];
  let inFence = false;
  let ordinal = 0;
  for (const rawLine of markdown.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (trimmed.startsWith("```") || trimmed.startsWith("~~~")) {
      inFence = !inFence;
      continue;
    }
    if (inFence) continue;
    const match = /^(#{1,6})\s+(.*)$/.exec(trimmed);
    if (!match) continue;
    const level = match[1].length;
    if (level > maxLevel) continue;
    const title = match[2].replace(/\s+#+\s*$/, "").trim();
    if (!title) continue;
    entries.push({ level, text: title, ordinal });
    ordinal += 1;
  }
  return entries;
}

function ModeHeading(props: { title: string }) {
  return (
    <View class="flex-row items-center gap-2 px-4 pt-4.5 pb-3">
      <Text role="header" class="text-[21px] font-bold text-fg-primary">
        {props.title}
      </Text>
    </View>
  );
}

function OverviewHeading(props: {
  filter: OverviewFilter;
  capture: CaptureMode;
  onFilterChange: (next: OverviewFilter) => void;
}) {
  return (
    <View class="flex-row items-center gap-2 px-4 pt-4.5 pb-3">
      <View class="min-w-0 flex-1 flex-row items-baseline gap-1">
        <Text role="header" class="text-[21px] font-bold text-fg-primary">
          任务速览
        </Text>
        <Text class="text-[15px] text-fg-muted">Inbox</Text>
      </View>
      <If when={props.capture === "task"}>
        <Menu
          popupClass="min-w-[150px]"
          trigger={
            <BareButton
              accessibilityLabel="筛选收件箱任务"
              class="min-h-6.5 flex-row shrink-0 items-center gap-1 rounded-full bg-control-bg px-2 py-0.5 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
            >
              <Text class="text-xs text-fg-body">{filterLabel(props.filter)}</Text>
              <Icon name="down" size={12} color="fg-muted" />
            </BareButton>
          }
        >
          <Each of={FILTER_OPTIONS} key={(opt) => opt.value}>
            {(opt) => (
              <MenuItem
                checked={props.filter === opt().value}
                onSelect={() => props.onFilterChange(opt().value)}
              >
                <View class="flex-1 flex-row items-center gap-2">
                  <Text
                    class={`flex-1 text-[13px] ${
                      props.filter === opt().value ? "text-accent" : "text-fg-primary"
                    }`}
                  >
                    {opt().label}
                  </Text>
                  <If when={props.filter === opt().value}>
                    <Icon name="check" size={12} color="accent" />
                  </If>
                </View>
              </MenuItem>
            )}
          </Each>
        </Menu>
      </If>
    </View>
  );
}

function InboxCaptureBox() {
  const draft = signal("");
  let fieldRef: InputRef | undefined;

  const submit = (text: string) => {
    const trimmed = text.trim();
    if (!trimmed) return;
    requireWorkspace().createTask({ title: trimmed });
    draft.set("");
  };

  return (
    <View class="gap-2 rounded-(--radius-card) border border-border-default bg-card px-3 py-2.5">
      <SubmitField
        ref={(node) => (fieldRef = node)}
        placeholder="速记待办，回车保存"
        accessibilityLabel="速记待办，回车保存"
        value={draft()}
        onChange={(e) => draft.set(e.value)}
        onSubmit={submit}
      />
      <View class="flex-row items-center justify-between border-t border-border-subtle pt-2">
        <Text class="text-[11px] text-fg-muted">未排期 · 无项目</Text>
        <Button
          variant="primary"
          size="sm"
          label="添加任务"
          onPress={() => {
            fieldRef?.commitComposition?.();
            submit(draft());
          }}
        />
      </View>
    </View>
  );
}

function QuickNoteCaptureBox() {
  const draft = signal("");
  const submit = () => {
    const trimmed = draft().trim();
    if (!trimmed) return;
    requireWorkspace().publishQuickNote(trimmed, []);
    draft.set("");
  };

  return (
    <View class="gap-2 rounded-(--radius-card) border border-border-default bg-card px-3 py-2.5">
      <Textarea
        testID="quick-capture-note"
        accessibilityLabel="速记小记"
        placeholder="记下灵感或碎片想法"
        value={draft()}
        class="min-h-16"
        onChange={(e) => draft.set(e.value)}
      />
      <View class="flex-row items-center justify-between border-t border-border-subtle pt-2">
        <Text class="text-[11px] text-fg-muted">不计入收件箱</Text>
        <Button variant="primary" size="sm" label="保存小记" onPress={submit} />
      </View>
    </View>
  );
}

function RecentNotesList() {
  const notes = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.recentQuickNotes(3) ?? [];
  });

  return (
    <View class="gap-2">
      <If
        when={notes().length > 0}
        else={<Text class="text-xs text-fg-muted">还没有小记。</Text>}
      >
        <Each of={notes()} key={(note) => note.id}>
          {(note) => (
            <BareButton
              accessibilityLabel={`打开小记 ${note().content.slice(0, 20)}`}
              onPress={() => openOrFocus({ kind: "quickNote", id: note().id })}
              class="w-full rounded-(--radius-row) border border-border-subtle bg-panel-subtle px-3 py-2 hover:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
            >
              <Text style={{ numberOfLines: 2 }} class="text-xs text-fg-body">
                {note().content}
              </Text>
            </BareButton>
          )}
        </Each>
      </If>
    </View>
  );
}

function OverviewBody(props: {
  filter: OverviewFilter;
  capture: CaptureMode;
  onCaptureChange: (mode: CaptureMode) => void;
}) {
  const rows = computed<OverviewRow[]>(() => {
    const groups = taskGroups(null);
    if (!groups) return [];
    if (props.filter === "done") {
      return flattenOverview([["已完成", groups.done]]);
    }
    return flattenOverview([
      ["逾期", filterByPriority(groups.overdue, props.filter)],
      ["今天", filterByPriority(groups.today, props.filter)],
      ["收件箱", filterByPriority(groups.inbox, props.filter)],
    ]);
  });

  return (
    <Scroll class="flex-1">
      <View class="gap-4 p-3">
        <SegmentedControl
          label="速记模式"
          kind="track"
          equalWidth={true}
          options={CAPTURE_OPTIONS}
          value={props.capture}
          onChange={props.onCaptureChange}
        />
        <If
          when={props.capture === "note"}
          else={
            <View class="gap-4">
              <InboxCaptureBox />
              <If
                when={rows().length > 0}
                else={<Text class="text-[13px] text-fg-muted">暂无符合条件的任务。</Text>}
              >
                <List
                  testID="context-overview-list"
                  each={rows()}
                  keyExtractor={(row) => row.key}
                  estimatedItemSize={36}
                  class="gap-0.5"
                >
                  {(row) => {
                    const kind = computed(() => row().kind);
                    return (
                      <If
                        when={kind() === "header"}
                        else={
                          <MiniTaskRow
                            taskId={
                              row().kind === "task"
                                ? (row() as { kind: "task"; taskId: number }).taskId
                                : null
                            }
                          />
                        }
                      >
                        <View class="flex-row items-center justify-between pt-2">
                          <Text class="text-[13px] font-semibold text-fg-body">
                            {row().kind === "header"
                              ? (row() as { kind: "header"; title: string }).title
                              : ""}
                          </Text>
                          <Text class="text-[11px] text-fg-muted tabular-nums">
                            {row().kind === "header"
                              ? String((row() as { kind: "header"; count: number }).count)
                              : ""}
                          </Text>
                        </View>
                      </If>
                    );
                  }}
                </List>
              </If>
            </View>
          }
        >
          <View class="gap-3">
            <QuickNoteCaptureBox />
            <View class="flex-row items-center justify-between">
              <Text class="text-[13px] font-semibold text-fg-body">最近小记</Text>
              <BareButton
                accessibilityLabel="查看全部小记"
                onPress={() => openOrFocus({ kind: "quickNotes" })}
                class="rounded-(--radius-row) px-1 py-0.5 hover:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
              >
                <Text class="text-xs text-fg-muted">查看全部</Text>
              </BareButton>
            </View>
            <RecentNotesList />
          </View>
        </If>
      </View>
    </Scroll>
  );
}

function OutlineBody(props: { tabId: number; documentId: number }) {
  const entries = computed(() => {
    workspaceRevision();
    const doc = workspaceInstance()?.document(props.documentId);
    return doc ? extractOutline(doc.body, 3) : [];
  });

  return (
    <Scroll class="flex-1">
      <View class="gap-1 p-2">
        <If
          when={entries().length > 0}
          else={<Text class="text-[11px] text-fg-muted">添加标题后会显示大纲。</Text>}
        >
          <Each of={entries()} key={(entry) => entry.ordinal}>
            {(entry) => (
              <BareButton
                accessibilityLabel={entry().text}
                onPress={() => requestOutlineJump(props.tabId, entry().ordinal)}
                class="w-full items-start rounded-(--radius-row) px-2 py-1 hover:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
              >
                <Text
                  style={{ paddingLeft: Math.max(0, entry().level - 1) * 12 }}
                  class="text-xs text-fg-body"
                >
                  {entry().text}
                </Text>
              </BareButton>
            )}
          </Each>
        </If>
      </View>
    </Scroll>
  );
}

function LinkedTasksSection(props: { documentId: number }) {
  const cards = computed(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return [];
    return ws
      .documentReferences(props.documentId)
      .filter((ref) => ref.refType === "task_card");
  });

  return (
    <View class="gap-1">
      <SectionHeading label="关联任务" />
      <If
        when={cards().length > 0}
        else={<Text class="text-[11px] text-fg-muted">正文中的关联任务卡片会出现在这里</Text>}
      >
        <View testID="context-linked-tasks-list" class="gap-0.5">
          <Each of={cards()} key={(ref) => ref.id}>
            {(ref) => {
              const live = computed(() => {
                const targetId = ref().targetId;
                if (targetId === null) return null;
                workspaceRevision();
                return workspaceInstance()?.task(targetId) ?? null;
              });
              const title = () => live()?.task.title ?? ref().targetLabel;
              const trashed = () => !live() || live()!.task.trashedAt !== null;
              const done = () => live()?.task.status === "done";
              return (
                <View class="flex-row items-center gap-2 rounded-(--radius-row) px-2 py-1">
                  <If
                    when={!trashed()}
                    else={
                      <Text style={{ numberOfLines: 1 }} class="flex-1 text-xs text-fg-muted">
                        任务已移除 · {title()}
                      </Text>
                    }
                  >
                    <TaskCircle
                      checked={done()}
                      label={`完成关联任务 ${title()}`}
                      onToggle={() => {
                        const targetId = ref().targetId;
                        if (targetId !== null) toggleTaskCircleWithSound(targetId);
                      }}
                    />
                    <BareButton
                      accessibilityLabel={`打开关联任务 ${title()}`}
                      onPress={() => {
                        const targetId = ref().targetId;
                        if (targetId !== null) openTaskDetail(targetId);
                      }}
                      class="flex-1 items-start"
                    >
                      <Text style={{ numberOfLines: 1 }} class="text-[13px] text-fg-body">
                        {title()}
                      </Text>
                    </BareButton>
                  </If>
                </View>
              );
            }}
          </Each>
        </View>
      </If>
    </View>
  );
}

function BacklinksSection(props: { documentId: number }) {
  const links = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.documentsReferencing("document", props.documentId) ?? [];
  });

  return (
    <View class="gap-1">
      <SectionHeading label="反向链接" />
      <If
        when={links().length > 0}
        else={<Text class="text-[11px] text-fg-muted">其它文档用 @ 提及本文档后会出现在这里</Text>}
      >
        <View testID="context-backlinks-list" class="gap-0.5">
          <Each of={links()} key={(link) => link.reference.id}>
            {(link) => (
              <View class="flex-row items-center gap-2 rounded-(--radius-row) px-2 py-1">
                <If
                  when={!link().sourceTrashed}
                  else={
                    <Text style={{ numberOfLines: 1 }} class="text-xs text-fg-muted">
                      {link().sourceTitle}（源文档已删除）
                    </Text>
                  }
                >
                  <BareButton
                    accessibilityLabel={`打开文档 ${link().sourceTitle}`}
                    onPress={() => openOrFocus({ kind: "document", id: link().sourceDocumentId })}
                    class="rounded-(--radius-row) px-1 py-0.5 hover:bg-control-bg"
                  >
                    <Text style={{ numberOfLines: 1 }} class="text-xs text-fg-body">
                      {link().sourceTitle}
                    </Text>
                  </BareButton>
                </If>
              </View>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

function LinksBody(props: { documentId: number }) {
  return (
    <Scroll testID="context-links-scroll" class="flex-1">
      <View class="gap-3 p-2">
        <LinkedTasksSection documentId={props.documentId} />
        <BacklinksSection documentId={props.documentId} />
      </View>
    </Scroll>
  );
}

function OverviewPanel() {
  const filter = signal<OverviewFilter>("all");
  const capture = signal<CaptureMode>("task");
  return (
    <View class="flex-1 flex-col">
      <OverviewHeading
        filter={filter()}
        capture={capture()}
        onFilterChange={filter.set}
      />
      <OverviewBody
        filter={filter()}
        capture={capture()}
        onCaptureChange={capture.set}
      />
    </View>
  );
}

/** Right context panel hosting Task Overview, Task Detail, Outline, and Links & Backlinks. */
export function ContextPanel() {
  const activeDoc = computed<{ tabId: number; documentId: number } | null>(() => {
    const route = activeRoute();
    if (route.kind === "document") {
      return { tabId: activeTab().id, documentId: route.id };
    }
    return null;
  });

  const mode = computed<
    | { kind: "detail"; taskId: number }
    | { kind: "outline"; tabId: number; documentId: number }
    | { kind: "links"; documentId: number }
    | { kind: "docCombined"; tabId: number; documentId: number }
    | { kind: "overview" }
  >(() => {
    const taskId = selectedTaskId();
    if (taskId !== null) return { kind: "detail", taskId };
    const doc = activeDoc();
    const choice = panelChoice();
    if (choice === "outline" && doc) {
      return { kind: "outline", tabId: doc.tabId, documentId: doc.documentId };
    }
    if (choice === "links" && doc) {
      return { kind: "links", documentId: doc.documentId };
    }
    if (choice === "auto" && doc) {
      return { kind: "docCombined", tabId: doc.tabId, documentId: doc.documentId };
    }
    return { kind: "overview" };
  });

  const modeKey = computed<string>(() => {
    const current = mode();
    switch (current.kind) {
      case "detail":
        return `detail:${current.taskId}`;
      case "outline":
        return `outline:${current.tabId}:${current.documentId}`;
      case "links":
        return `links:${current.documentId}`;
      case "docCombined":
        return `docCombined:${current.tabId}:${current.documentId}`;
      default:
        return "overview";
    }
  });

  return (
    <Panel class="flex-col">
      {(() => {
        const key = modeKey();
        if (key.startsWith("detail:")) {
          const taskId = Number(key.slice("detail:".length));
          return (
            <View class="flex-1 flex-col">
              <ModeHeading title="任务详情" />
              <TaskDetail taskId={taskId} />
            </View>
          );
        }
        if (key.startsWith("outline:")) {
          const [, tabIdStr, docIdStr] = key.split(":");
          return (
            <View class="flex-1 flex-col">
              <ModeHeading title="大纲" />
              <OutlineBody tabId={Number(tabIdStr)} documentId={Number(docIdStr)} />
            </View>
          );
        }
        if (key.startsWith("links:")) {
          const docId = Number(key.slice("links:".length));
          return (
            <View class="flex-1 flex-col">
              <ModeHeading title="关联与反链" />
              <LinksBody documentId={docId} />
            </View>
          );
        }
        if (key.startsWith("docCombined:")) {
          const [, tabIdStr, docIdStr] = key.split(":");
          return (
            <View class="flex-1 flex-col">
              <ModeHeading title="文档大纲与关联" />
              <Scroll testID="context-links-scroll" class="flex-1">
                <View class="gap-3 p-2">
                  <OutlineBody tabId={Number(tabIdStr)} documentId={Number(docIdStr)} />
                  <LinkedTasksSection documentId={Number(docIdStr)} />
                  <BacklinksSection documentId={Number(docIdStr)} />
                </View>
              </Scroll>
            </View>
          );
        }
        return <OverviewPanel />;
      })()}
    </Panel>
  );
}
