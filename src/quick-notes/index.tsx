import type { QuickNoteRowDto } from "kanon-native";
import {
  cleanup,
  computed,
  keymap,
  List,
  Scroll,
  signal,
  Text,
  View,
  windowSize,
  type InputRef,
} from "nsh";

import { keystrokesForAction, PUBLISH_QUICK_NOTE } from "../shell/keymap";
import { openTaskDetail } from "../shell/task-row";
import {
  liveKnowledgeBases,
  openOrFocus,
  panelOpen,
  PREF_QUICK_NOTES_LAYOUT,
  preference,
  requireWorkspace,
  setPreference,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  Button,
  Chip,
  DialogCard,
  EmptyState,
  Icon,
  Input,
  Menu,
  MenuDangerItem,
  MenuItem,
  MenuSeparator,
  PanelIconButton,
  SegmentedControl,
  TaskCircle,
  Textarea,
} from "../ui";
import {
  formatShortNoteDate,
  NOTES_LAYOUT_OPTIONS,
  parseNoteContent,
  parseNotesLayout,
  parseTagNames,
  type NoteLine,
  type NoteSegment,
} from "./parse";

type NoteStreamRow =
  | { kind: "single"; key: string; id: number }
  | { kind: "pair"; key: string; leftId: number; rightId: number | null };

function isCompactQuickNotesLayout(): boolean {
  const width = windowSize().width;
  return width < 860 || (width >= 960 && width <= 1050 && panelOpen());
}

function StreamHeader(props: {
  archived: boolean;
  focused: boolean;
  onToggleArchived: () => void;
}) {
  const layout = computed(() =>
    parseNotesLayout(preference(PREF_QUICK_NOTES_LAYOUT)),
  );

  return (
    <View class="flex-row flex-wrap items-center justify-between gap-2">
      <Text
        role="header"
        testID="quick-notes-heading"
        class="text-2xl font-bold text-fg-primary"
      >
        小记
      </Text>
      <If
        when={!props.focused}
        else={
          <Button
            variant="ghost"
            label="返回全部小记"
            onPress={() => openOrFocus({ kind: "quickNotes" })}
          />
        }
      >
        <View class="flex-row flex-wrap items-center gap-2">
          <Button
            variant="ghost"
            label="已归档"
            selected={props.archived}
            class={props.archived ? "bg-accent-soft" : ""}
            onPress={props.onToggleArchived}
          />
          <SegmentedControl
            label="小记视图"
            kind="track"
            options={NOTES_LAYOUT_OPTIONS}
            value={layout()}
            onChange={(next) => setPreference(PREF_QUICK_NOTES_LAYOUT, next)}
          />
        </View>
      </If>
    </View>
  );
}

function QuickNoteComposer() {
  const draft = signal("");
  const tags = signal("");
  const composerFocused = signal(false);
  let bodyRef: InputRef | undefined;
  let tagsRef: InputRef | undefined;

  const publish = () => {
    const names = parseTagNames(tags());
    const body = draft();
    bodyRef?.commitComposition?.();
    tagsRef?.commitComposition?.();
    if (!body.trim()) return;
    requireWorkspace().publishQuickNote(body, names);
    draft.set("");
    tags.set("");
  };

  // `mod+enter` is an editing key, so we bind with `when: "always"` and gate
  // publishing strictly on focus residing inside this composer container.
  const stops = keystrokesForAction(PUBLISH_QUICK_NOTE).map((stroke) =>
    keymap.bind(
      stroke,
      () => {
        if (composerFocused()) {
          publish();
        }
      },
      { when: "always" },
    ),
  );
  cleanup(() => {
    for (const stop of stops) stop();
  });

  const compact = () => isCompactQuickNotesLayout();

  return (
    <View
      onFocusIn={() => composerFocused.set(true)}
      onFocusOut={() => composerFocused.set(false)}
      class={`${
        compact() ? "relative w-full self-stretch" : "sticky top-0 w-80 self-start"
      } shrink-0 gap-3 rounded-(--radius-card) border border-border-subtle bg-card p-4`}
    >
      <View class="flex-row items-center gap-2">
        <Icon name="note" size={15} color="fg-muted" />
        <Text class="text-sm font-semibold text-fg-primary">写小记</Text>
      </View>
      <Textarea
        ref={(node) => (bodyRef = node)}
        accessibilityLabel="小记正文"
        placeholder="记下一闪而过的想法…"
        value={draft()}
        onChange={(e) => draft.set(e.value)}
        class="min-h-30"
      />
      <Input
        ref={(node) => (tagsRef = node)}
        accessibilityLabel="小记标签"
        placeholder="# 添加标签，逗号分隔"
        autoCorrect={false}
        value={tags()}
        onChange={(e) => tags.set(e.value)}
      />
      <View class="flex-row items-center justify-between">
        <Text class="text-[11px] text-fg-muted">Ctrl / ⌘ ↵</Text>
        <Button
          testID="publish-note"
          variant="primary"
          label="发布"
          disabled={draft().trim().length === 0}
          onPress={publish}
        />
      </View>
    </View>
  );
}

function SegmentRow(props: { segments: NoteSegment[]; heading: boolean }) {
  return (
    <View class="min-w-0 flex-row flex-wrap">
      <Each of={props.segments} key={(_, index) => index}>
        {(segment) => (
          <Text
            class={`${props.heading ? "text-sm" : "text-[13px]"} ${
              props.heading || segment().bold
                ? "font-semibold text-fg-primary"
                : "text-fg-body"
            } ${segment().code ? "rounded bg-control-bg px-1" : ""}`}
          >
            {segment().text}
          </Text>
        )}
      </Each>
    </View>
  );
}

function NoteLineView(props: {
  noteId: number;
  index: number;
  line: NoteLine;
  archived: boolean;
}) {
  return (
    <If
      when={props.line.kind === "check"}
      else={
        <SegmentRow
          segments={
            props.line.kind !== "check" ? props.line.segments : []
          }
          heading={props.line.kind === "heading"}
        />
      }
    >
      {() => {
        if (props.line.kind !== "check") return null;
        const done = () => (props.line.kind === "check" ? props.line.done : false);
        const label = () => (props.line.kind === "check" ? props.line.label : "");
        return (
          <View class="flex-row items-center gap-2">
            <If
              when={!props.archived}
              else={
                <View
                  class={`size-4 shrink-0 items-center justify-center rounded-sm border ${
                    done()
                      ? "border-border-default bg-control-bg"
                      : "border-border-default bg-transparent"
                  }`}
                >
                  <If when={done()}>
                    <Icon name="check" size={10} color="fg-muted" />
                  </If>
                </View>
              }
            >
              <TaskCircle
                checked={done()}
                label={label()}
                onToggle={() =>
                  requireWorkspace().toggleQuickNoteCheck(props.noteId, props.index)
                }
              />
            </If>
            <Text
              class={`min-w-0 flex-1 text-[13px] ${
                props.archived && done()
                  ? "text-fg-muted line-through"
                  : "text-fg-body"
              }`}
            >
              {label()}
            </Text>
          </View>
        );
      }}
    </If>
  );
}

function NoteMenu(props: {
  noteId: number | null;
  pinned: boolean;
  onConvert: (noteId: number) => void;
}) {
  const menuLabel = () => `小记操作 ${props.noteId ?? 0}`;
  return (
    <Menu
      popupClass="w-45"
      trigger={<PanelIconButton icon="more" label={menuLabel()} />}
    >
      <MenuItem
        label={props.pinned ? "取消置顶" : "置顶"}
        onSelect={() => {
          if (props.noteId !== null) {
            requireWorkspace().setQuickNotePinned(props.noteId, !props.pinned);
          }
        }}
      />
      <MenuItem
        label="转为知识库文档"
        onSelect={() => {
          if (props.noteId !== null) {
            props.onConvert(props.noteId);
          }
        }}
      />
      <MenuItem
        label="提取为任务"
        onSelect={() => {
          if (props.noteId === null) return;
          const taskId = requireWorkspace().extractQuickNoteTask(props.noteId);
          openTaskDetail(taskId);
        }}
      />
      <MenuSeparator />
      <MenuDangerItem
        label="移入回收站"
        onSelect={() => {
          if (props.noteId !== null) {
            requireWorkspace().trashQuickNote(props.noteId);
          }
        }}
      />
    </Menu>
  );
}

function NoteCard(props: {
  noteId: number | null;
  highlighted?: boolean;
  onConvert: (noteId: number) => void;
}) {
  const live = computed<QuickNoteRowDto | null>(() => {
    const id = props.noteId;
    if (id === null) return null;
    workspaceRevision();
    return workspaceInstance()?.liveQuickNote(id) ?? null;
  });

  const pinned = () => live()?.pinned ?? false;
  const archived = () => live()?.archived ?? false;
  const shortDate = () => {
    const note = live();
    return note ? formatShortNoteDate(note.createdAt) : "";
  };
  const lines = computed<NoteLine[]>(() => {
    const note = live();
    return note ? parseNoteContent(note.content) : [];
  });
  const tags = computed(() => live()?.tags ?? []);

  return (
    <View
      testID={props.highlighted ? "focused-quick-note" : undefined}
      class={`gap-2 rounded-(--radius-card) border bg-card p-4 ${
        props.highlighted ? "border-accent" : "border-border-subtle"
      }`}
    >
      <View class="flex-row items-center gap-2">
        <If when={pinned()}>
          <View class="flex-row items-center gap-1">
            <Icon name="pin" size={12} color="accent-ink" />
            <Text class="text-[11px] text-accent-ink">已置顶</Text>
          </View>
        </If>
        <Text class="text-[11px] text-fg-muted tabular-nums">{shortDate()}</Text>
        <View class="flex-1" />
        <If when={!archived() && live() !== null}>
          <NoteMenu
            noteId={props.noteId}
            pinned={pinned()}
            onConvert={props.onConvert}
          />
        </If>
      </View>

      <If when={live()}>
        {(note) => (
          <View class="min-w-0 gap-1">
            <Each of={lines()} key={(_, index) => `${note().id}-${index}`}>
              {(line, index) => (
                <NoteLineView
                  noteId={note().id}
                  index={index()}
                  line={line()}
                  archived={note().archived}
                />
              )}
            </Each>
          </View>
        )}
      </If>

      <If when={tags().length > 0}>
        <View class="flex-row flex-wrap gap-1">
          <Each of={tags()} key={(tag) => tag.id}>
            {(tag) => <Chip label={`#${tag().name}`} tone="info" />}
          </Each>
        </View>
      </If>
    </View>
  );
}

function FocusedNote(props: {
  noteId: number;
  onConvert: (noteId: number) => void;
}) {
  const exists = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.liveQuickNote(props.noteId) !== null;
  });

  return (
    <View class="min-w-0 flex-1">
      <If
        when={exists()}
        else={
          <EmptyState
            title="小记不可用"
            hint="这条小记可能已移入回收站或删除。"
          />
        }
      >
        <NoteCard
          noteId={props.noteId}
          highlighted={true}
          onConvert={props.onConvert}
        />
      </If>
    </View>
  );
}

function NoteStream(props: {
  archived: boolean;
  onConvert: (noteId: number) => void;
}) {
  const query = signal("");

  const notes = computed<QuickNoteRowDto[]>(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return [];
    const needle = query().trim().toLowerCase();
    const source = props.archived ? ws.archivedQuickNotes() : ws.quickNotes();
    if (!needle) return source;
    return source.filter(
      (note) =>
        note.content.toLowerCase().includes(needle) ||
        note.tags.some((tag) => tag.name.toLowerCase().includes(needle)),
    );
  });

  const rows = computed<NoteStreamRow[]>(() => {
    const entries = notes();
    const layout = parseNotesLayout(preference(PREF_QUICK_NOTES_LAYOUT));
    if (layout === "grid") {
      const paired: NoteStreamRow[] = [];
      for (let i = 0; i < entries.length; i += 2) {
        const left = entries[i];
        const right = i + 1 < entries.length ? entries[i + 1] : null;
        paired.push({
          kind: "pair",
          key: `pair-${left.id}-${right ? right.id : "none"}`,
          leftId: left.id,
          rightId: right ? right.id : null,
        });
      }
      return paired;
    }
    return entries.map((note) => ({
      kind: "single",
      key: `single-${note.id}`,
      id: note.id,
    }));
  });

  return (
    <View class="min-w-0 flex-1 gap-3">
      <Input
        accessibilityLabel="搜索小记或标签"
        placeholder="搜索小记或标签…"
        autoCorrect={false}
        value={query()}
        onChange={(e) => query.set(e.value)}
      />
      <List
        testID="quick-notes-list"
        viewport="parent"
        each={rows()}
        keyExtractor={(row) => row.key}
        estimatedItemSize={120}
        contentStyle={{ rowGap: 12 }}
        empty={
          <If
            when={query().trim().length === 0}
            else={
              <EmptyState
                title="没有匹配的小记"
                hint="换个关键词，或清空搜索框。"
              />
            }
          >
            <If
              when={props.archived}
              else={
                <EmptyState
                  title="还没有小记"
                  hint="在左侧写下第一条小记；右栏的收件箱面板也可以速记。"
                />
              }
            >
              <EmptyState
                title="暂无归档小记"
                hint="转为知识库文档的小记会保留在这里。"
              />
            </If>
          </If>
        }
      >
        {(row) => {
          const kind = computed(() => row().kind);
          const singleId = () => {
            const current = row();
            return current.kind === "single" ? current.id : null;
          };
          const leftId = () => {
            const current = row();
            return current.kind === "pair" ? current.leftId : null;
          };
          const rightId = () => {
            const current = row();
            return current.kind === "pair" ? current.rightId : null;
          };
          return (
            <If
              when={kind() === "pair"}
              else={
                <NoteCard
                  noteId={singleId()}
                  onConvert={props.onConvert}
                />
              }
            >
              <View class="w-full min-w-0 flex-row items-start gap-3">
                <View class="min-w-0 flex-1">
                  <NoteCard
                    noteId={leftId()}
                    onConvert={props.onConvert}
                  />
                </View>
                <View class="min-w-0 flex-1">
                  <If when={rightId() !== null}>
                    <NoteCard
                      noteId={rightId()}
                      onConvert={props.onConvert}
                    />
                  </If>
                </View>
              </View>
            </If>
          );
        }}
      </List>
    </View>
  );
}

function ConvertNoteDialog(props: {
  noteId: number | null;
  onClose: () => void;
}) {
  const books = liveKnowledgeBases;

  return (
    <DialogCard
      open={props.noteId !== null}
      title="转为知识库文档"
      description="选择目标知识库"
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      footer={
        <Button variant="ghost" label="取消" onPress={props.onClose} />
      }
    >
      <If
        when={books().length > 0}
        else={
          <EmptyState
            title="还没有知识库"
            hint="先在「知识库」标签页创建一本。"
          />
        }
      >
        <View class="gap-1">
          <Each of={books()} key={(book) => book.id}>
            {(book) => (
              <BareButton
                accessibilityLabel={book().name}
                onPress={() => {
                  const noteId = props.noteId;
                  if (noteId === null) return;
                  props.onClose();
                  const docId = requireWorkspace().convertQuickNoteToDocument(
                    noteId,
                    book().id,
                  );
                  openOrFocus({ kind: "document", id: docId });
                }}
                class="w-full min-w-0 flex-row items-center justify-start gap-2 rounded-(--radius-row) bg-transparent px-3 py-2 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
              >
                <Icon name="book" size={15} color="fg-muted" />
                <Text class="text-[13px] text-fg-primary">{book().name}</Text>
              </BareButton>
            )}
          </Each>
        </View>
      </If>
    </DialogCard>
  );
}

export interface QuickNotesViewProps {
  /** When set, focuses and highlights a single Quick Note (`quickNote` route). */
  focusedId?: number | null;
}

/** Quick Notes capture stream view (`小记`). */
export function QuickNotesView(props: QuickNotesViewProps) {
  const convertingId = signal<number | null>(null);
  const showArchived = signal(false);
  const compact = () => isCompactQuickNotesLayout();
  const focusedId = () => props.focusedId ?? null;

  return (
    <View class="min-h-0 flex-1">
      <Scroll class="flex-1">
        <View class="w-full max-w-[1000px] self-center gap-5 p-5">
          <StreamHeader
            archived={showArchived()}
            focused={focusedId() !== null}
            onToggleArchived={() => showArchived.update((value) => !value)}
          />
          <View
            class={`min-w-0 gap-5 ${
              compact() ? "flex-col items-stretch" : "flex-row items-start"
            }`}
          >
            <QuickNoteComposer />
            <If
              when={focusedId() !== null}
              else={
                <NoteStream
                  archived={showArchived()}
                  onConvert={(id) => convertingId.set(id)}
                />
              }
            >
              {() => (
                <FocusedNote
                  noteId={focusedId()!}
                  onConvert={(id) => convertingId.set(id)}
                />
              )}
            </If>
          </View>
        </View>
      </Scroll>
      <ConvertNoteDialog
        noteId={convertingId()}
        onClose={() => convertingId.set(null)}
      />
    </View>
  );
}
