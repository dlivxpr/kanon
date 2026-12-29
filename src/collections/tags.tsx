import type { TagUsageDto } from "kanon-native";
import { computed, List, signal, Text, View, type InputRef } from "nsh";

import {
  activeRoute,
  allTagUsages,
  openOrFocus,
  requireWorkspace,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  Button,
  Chip,
  DialogCard,
  EmptyState,
  Field,
  FieldError,
  SectionHeading,
  type IconName,
} from "../ui";
import { openTaskDetail } from "../shell/task-row";
import { CollectionRow } from "./shared";

type RelatedKind = "task" | "document" | "note";

interface RelatedEntry {
  kind: RelatedKind;
  id: number;
  title: string;
}

function relatedIcon(kind: RelatedKind): IconName {
  switch (kind) {
    case "task":
      return "tasks";
    case "document":
      return "document";
    case "note":
      return "note";
  }
}

function relatedKindLabel(kind: RelatedKind): string {
  switch (kind) {
    case "task":
      return "任务";
    case "document":
      return "文档";
    case "note":
      return "小记";
  }
}

function noteTitle(content: string): string {
  const first = (content.split(/\r?\n/)[0] ?? "").trim();
  const chars = Array.from(first);
  if (chars.length > 48) {
    return `${chars.slice(0, 48).join("")}…`;
  }
  return first;
}

function RenameTagDialog(props: {
  open: boolean;
  tagId: number;
  currentName: string;
  onClose: () => void;
}) {
  const draft = signal(props.currentName);
  const failed = signal(false);
  let fieldRef: InputRef | undefined;

  const save = (raw: string) => {
    fieldRef?.commitComposition?.();
    const proposed = raw.trim();
    if (!proposed) return;
    try {
      const survivor = requireWorkspace().renameTag(props.tagId, proposed);
      props.onClose();
      if (survivor !== props.tagId) {
        openOrFocus({ kind: "tag", id: survivor });
      }
    } catch {
      failed.set(true);
    }
  };

  return (
    <DialogCard
      open={props.open}
      title="重命名标签"
      description="若新名称已存在，会合并标签并保留所有关联内容。"
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      onCancel={props.onClose}
      footer={
        <>
          <Button variant="ghost" label="取消" onPress={props.onClose} />
          <Button
            variant="primary"
            label="保存标签"
            disabled={!draft().trim()}
            onPress={() => save(draft())}
          />
        </>
      }
    >
      <View class="gap-3">
        <Field
          ref={(node) => {
            fieldRef = node;
          }}
          label="新名称"
          value={draft()}
          placeholder="新名称"
          autoCorrect={false}
          returnKeyType="done"
          onChange={(value) => {
            draft.set(value);
            failed.set(false);
          }}
          onSubmit={save}
        />
        <FieldError message={failed() ? "标签未能保存，请重试。" : null} />
      </View>
    </DialogCard>
  );
}

function TagChip(props: {
  usage: TagUsageDto;
  selectedId: number | null;
}) {
  const isSelected = () => props.selectedId === props.usage.tag.id;
  return (
    <BareButton
      selected={isSelected()}
      accessibilityLabel={`查看标签 ${props.usage.tag.name}`}
      onPress={() => {
        const id = props.usage.tag.id;
        openOrFocus(props.selectedId === id ? { kind: "tags" } : { kind: "tag", id });
      }}
      class="rounded-md focus-visible:outline-2 focus-visible:outline-accent-ink"
    >
      <Chip
        label={`#${props.usage.tag.name}`}
        tone={isSelected() ? "accent" : "info"}
      />
    </BareButton>
  );
}

/** Global tag cloud and virtualized cross-module detail list for the active Tag route. */
export function TagsView(props: { selectedTagId?: number | null }) {
  const renaming = signal(false);

  const selectedTagId = computed<number | null>(() => {
    if (props.selectedTagId !== undefined) return props.selectedTagId;
    const route = activeRoute();
    return route.kind === "tag" ? route.id : null;
  });

  const selectedName = computed<string | null>(() => {
    const id = selectedTagId();
    if (id === null) return null;
    workspaceRevision();
    return workspaceInstance()?.tagName(id) ?? null;
  });

  const usages = computed(() => allTagUsages());

  const relatedItems = computed<RelatedEntry[]>(() => {
    const id = selectedTagId();
    if (id === null || selectedName() === null) return [];
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return [];
    const tasks: RelatedEntry[] = ws.tasksForTag(id).map((agg) => ({
      kind: "task",
      id: agg.task.id,
      title: agg.task.title,
    }));
    const docs: RelatedEntry[] = ws.documentsForTag(id).map((doc) => ({
      kind: "document",
      id: doc.id,
      title: doc.title,
    }));
    const notes: RelatedEntry[] = ws.quickNotesForTag(id).map((note) => ({
      kind: "note",
      id: note.id,
      title: noteTitle(note.content),
    }));
    return [...tasks, ...docs, ...notes];
  });

  const openRelated = (entry: RelatedEntry) => {
    switch (entry.kind) {
      case "task":
        openTaskDetail(entry.id);
        break;
      case "document":
        openOrFocus({ kind: "document", id: entry.id });
        break;
      case "note":
        openOrFocus({ kind: "quickNote", id: entry.id });
        break;
    }
  };

  return (
    <View class="min-h-0 flex-1 flex-col">
      <List
        testID="tag-related-list"
        each={relatedItems()}
        keyExtractor={(entry) => `${entry.kind}:${entry.id}`}
        estimatedItemSize={40}
        contentClass="p-5"
        class="min-h-0 flex-1"
        header={
          <View class="mx-auto w-full max-w-[860px] flex-col gap-4 pb-2">
            <View class="flex-row items-center gap-2">
              <Text
                role="header"
                testID="tags-heading"
                class="text-[28px] font-bold text-fg-primary"
              >
                {selectedName() ? `#${selectedName()}` : "标签"}
              </Text>
              <If when={selectedName() !== null}>
                <Button
                  variant="soft"
                  label="重命名标签"
                  onPress={() => renaming.set(true)}
                />
              </If>
            </View>
            <If when={usages().length === 0}>
              <EmptyState
                title="暂无标签"
                hint="在任务、文档或小记上添加标签后会显示在这里。"
              />
            </If>
            <View class="flex-row flex-wrap items-center gap-2">
              <Each of={usages()} key={(usage) => usage.tag.id}>
                {(usage) => (
                  <TagChip usage={usage()} selectedId={selectedTagId()} />
                )}
              </Each>
            </View>
            <If when={selectedName() !== null}>
              <SectionHeading label="相关内容" />
            </If>
          </View>
        }
        empty={
          <If when={selectedName() !== null}>
            <View class="mx-auto w-full max-w-[860px] pt-10">
              <EmptyState
                title="暂无内容"
                hint="该标签下没有未移入回收站的内容。"
              />
            </View>
          </If>
        }
      >
        {(entry) => (
          <CollectionRow
            icon={relatedIcon(entry().kind)}
            title={entry().title}
            kindLabel={relatedKindLabel(entry().kind)}
            openLabel={`打开 ${entry().title}`}
            onPress={() => openRelated(entry())}
          />
        )}
      </List>

      <If when={renaming() && selectedTagId() !== null && selectedName() !== null}>
        <RenameTagDialog
          open={true}
          tagId={selectedTagId()!}
          currentName={selectedName()!}
          onClose={() => renaming.set(false)}
        />
      </If>
    </View>
  );
}
