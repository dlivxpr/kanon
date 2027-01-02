import type { KnowledgeBaseDto } from "kanon-native";
import { computed, type InputRef, Scroll, signal, Text, View } from "nsh";

import {
  fallbackTabsForTrashedBook,
  openOrFocus,
  openTab,
  PREF_KB_SHELF_LAYOUT,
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
  EmptyState,
  Icon,
  Input,
  Menu,
  MenuDangerItem,
  MenuItem,
  PanelIconButton,
  SectionHeading,
  Select,
  SubmitField,
} from "../ui";

const KB_ICON_PRESETS = [
  "📕",
  "📘",
  "📗",
  "📙",
  "📓",
  "🗂️",
  "💡",
  "🛠️",
  "🌱",
  "📌",
  "🎯",
  "🧪",
] as const;

type ShelfSort = "default" | "name" | "docs";

const SHELF_SORT_ITEMS = [
  { value: "default", title: "默认排序" },
  { value: "name", title: "按名称" },
  { value: "docs", title: "按文档数" },
];

/** Inline edit form for one Knowledge Base's name, description, icon, and shelf group (reused by Shelf & Book Home). */
export function BookEditForm(props: { bookId: number; onDone: () => void }) {
  const initial = () => workspaceInstance()?.knowledgeBase(props.bookId) ?? null;
  const name = signal(initial()?.name ?? "");
  const description = signal(initial()?.description ?? "");
  const icon = signal(initial()?.icon ?? "");
  const groupName = signal(initial()?.groupName ?? "");
  let nameRef: InputRef | undefined;
  let descRef: InputRef | undefined;
  let groupRef: InputRef | undefined;

  const save = () => {
    nameRef?.commitComposition?.();
    descRef?.commitComposition?.();
    groupRef?.commitComposition?.();
    const ws = requireWorkspace();
    ws.updateKnowledgeBase(props.bookId, {
      name: name(),
      description: description(),
      icon: icon(),
      groupName: groupName().trim(),
    });
    props.onDone();
  };

  return (
    <View class="flex-col gap-2 rounded-(--radius-card) border border-accent bg-card px-3 py-3">
      <View class="flex-row flex-wrap items-center gap-1">
        <Each of={KB_ICON_PRESETS} key={(emoji) => emoji}>
          {(emoji) => (
            <BareButton
              accessibilityLabel={`选择图标 ${emoji()}`}
              selected={icon() === emoji()}
              onPress={() => icon.set(emoji())}
              class={`size-7 items-center justify-center rounded-(--radius-row) hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink ${
                icon() === emoji() ? "bg-accent-soft ring-1 ring-accent" : "bg-transparent"
              }`}
            >
              <Text class="text-base">{emoji()}</Text>
            </BareButton>
          )}
        </Each>
        <BareButton
          accessibilityLabel="选择默认图标"
          selected={icon().trim().length === 0}
          onPress={() => icon.set("")}
          class={`h-7 items-center justify-center rounded-(--radius-row) px-2 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink ${
            icon().trim().length === 0 ? "bg-accent-soft ring-1 ring-accent" : "bg-control-bg"
          }`}
        >
          <Text class="text-xs text-fg-body">默认</Text>
        </BareButton>
      </View>
      <SubmitField
        ref={(node) => (nameRef = node)}
        accessibilityLabel="名称"
        placeholder="名称"
        value={name()}
        onChange={(e) => name.set(e.value)}
        onSubmit={save}
      />
      <SubmitField
        ref={(node) => (descRef = node)}
        accessibilityLabel="简介"
        placeholder="简介"
        value={description()}
        onChange={(e) => description.set(e.value)}
        onSubmit={save}
      />
      <SubmitField
        ref={(node) => (groupRef = node)}
        accessibilityLabel="知识库分组"
        placeholder="分组（可选，如「工作」「学习」）"
        autoCorrect={false}
        spellCheck={false}
        value={groupName()}
        onChange={(e) => groupName.set(e.value)}
        onSubmit={save}
      />
      <View class="flex-row gap-2">
        <Button testID="kb-edit-save" variant="positive" label="保存" onPress={save} />
        <Button variant="ghost" label="取消" onPress={props.onDone} />
      </View>
    </View>
  );
}

function BookStatsLine(props: { bookId: number }) {
  const stats = computed(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    return ws ? ws.bookStats(props.bookId) : { documents: 0, words: 0 };
  });

  return (
    <Text style={{ numberOfLines: 1 }} class="text-xs text-fg-muted tabular-nums">
      {stats().documents} 篇文档 · {stats().words} 字
    </Text>
  );
}

function BookCard(props: {
  book: KnowledgeBaseDto;
  isGrid: boolean;
  isEditing: boolean;
  onStartEdit: () => void;
  onEndEdit: () => void;
}) {
  const menuOpen = signal(false);
  const liveBook = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.knowledgeBase(props.book.id) ?? props.book;
  });

  const title = () => liveBook().name;
  const bookIcon = () => liveBook().icon?.trim() ?? "";
  const description = () => {
    const desc = liveBook().description;
    return desc.length > 0 ? desc : "这本知识库还没有简介";
  };
  const favorited = () => liveBook().favorited;

  const trashBook = () => {
    const ws = requireWorkspace();
    ws.trashKnowledgeBase(props.book.id);
    fallbackTabsForTrashedBook(props.book.id);
  };

  return (
    <If
      when={props.isEditing}
      else={
        <View
          class={`flex-row items-center gap-2.5 rounded-(--radius-card) border px-3 hover:bg-control-hover ${
            props.isGrid
              ? "w-[296px] shrink-0 border-border-subtle bg-card py-2.5"
              : "w-full border-transparent bg-transparent py-1.5"
          }`}
        >
          <If
            when={bookIcon().length > 0}
            else={<Icon name="book" size={20} color="fg-muted" testID="kb-card-fallback-icon" />}
          >
            <Text class="text-xl">{bookIcon()}</Text>
          </If>
          <View class="min-w-0 flex-1 gap-1">
            <View
              onAuxClick={(e) => {
                if (e.button === "middle") openTab({ kind: "book", id: props.book.id });
              }}
            >
              <BareButton
                accessibilityLabel={`打开知识库 ${title()}`}
                onPress={() => openOrFocus({ kind: "book", id: props.book.id })}
                class="flex-row items-center justify-start focus-visible:outline-2 focus-visible:outline-accent-ink"
              >
                <Text style={{ numberOfLines: 1 }} class="text-sm font-semibold text-fg-primary">
                  {title()}
                </Text>
              </BareButton>
            </View>
            <Text style={{ numberOfLines: 1 }} class="text-xs text-fg-muted">
              {description()}
            </Text>
            <View class="flex-row items-center gap-1.5">
              <BookStatsLine bookId={props.book.id} />
              <If when={liveBook().groupName.trim().length > 0}>
                <Chip label={liveBook().groupName.trim()} tone="neutral" />
              </If>
            </View>
          </View>
          <BareButton
            accessibilityLabel={`收藏 ${title()}`}
            onPress={() => requireWorkspace().setKnowledgeBaseFavorite(props.book.id, !favorited())}
            class="size-6.5 shrink-0 items-center justify-center rounded-(--radius-row) hover:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
          >
            <Icon
              name={favorited() ? "starFilled" : "star"}
              size={14}
              color={favorited() ? "warning" : "fg-muted"}
            />
          </BareButton>
          <Menu
            open={menuOpen()}
            onOpenChange={(e) => menuOpen.set(e.open)}
            popupClass="w-[180px]"
            trigger={
              <PanelIconButton
                icon="more"
                label={`更多 ${title()}`}
                selected={menuOpen()}
                hasPopup={true}
                expanded={menuOpen()}
              />
            }
          >
            <MenuItem
              label="编辑信息"
              onSelect={() => {
                menuOpen.set(false);
                props.onStartEdit();
              }}
            />
            <MenuDangerItem
              label="移入回收站"
              onSelect={() => {
                menuOpen.set(false);
                trashBook();
              }}
            />
          </Menu>
        </View>
      }
    >
      <View class={props.isGrid ? "w-[296px] shrink-0" : "w-full"}>
        <BookEditForm bookId={props.book.id} onDone={props.onEndEdit} />
      </View>
    </If>
  );
}

/**
 * Knowledge Base shelf (`knowledgeBases` route): persisted grid/list toggle,
 * favorite section, inline creation, per-book edit/trash, and navigation to
 * Book home catalog and Trash view.
 */
export function KbShelfView() {
  const creating = signal(false);
  const draft = signal("");
  const search = signal("");
  const sortMode = signal<ShelfSort>("default");
  const editing = signal<
    | { section: "favorites"; bookId: number }
    | { section: "group"; label: string; bookId: number }
    | null
  >(null);
  let createRef: InputRef | undefined;

  const isGrid = computed(() => preference(PREF_KB_SHELF_LAYOUT) !== "list");
  const books = computed<KnowledgeBaseDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.knowledgeBases() ?? [];
  });
  const favorites = computed<KnowledgeBaseDto[]>(() => books().filter((kb) => kb.favorited));

  const filteredBooks = computed<KnowledgeBaseDto[]>(() => {
    const q = search().trim().toLowerCase();
    const list =
      q.length === 0
        ? [...books()]
        : books().filter(
            (kb) =>
              kb.name.toLowerCase().includes(q) ||
              kb.description.toLowerCase().includes(q) ||
              kb.groupName.toLowerCase().includes(q),
          );
    const mode = sortMode();
    if (mode === "name") {
      list.sort((a, b) => a.name.localeCompare(b.name, "zh-CN"));
    } else if (mode === "docs") {
      const ws = workspaceInstance();
      if (ws) {
        const counts = new Map<number, number>();
        for (const kb of list) counts.set(kb.id, ws.bookStats(kb.id).documents);
        list.sort((a, b) => (counts.get(b.id) ?? 0) - (counts.get(a.id) ?? 0));
      }
    }
    return list;
  });

  const hasCustomGroups = computed(() =>
    filteredBooks().some((kb) => kb.groupName.trim().length > 0),
  );

  const groupedSections = computed<{ label: string; items: KnowledgeBaseDto[] }[]>(() => {
    const list = filteredBooks();
    if (!hasCustomGroups()) {
      return [{ label: "全部知识库", items: list }];
    }
    const buckets = new Map<string, KnowledgeBaseDto[]>();
    for (const kb of list) {
      const label = kb.groupName.trim() || "我的知识库";
      const existing = buckets.get(label);
      if (existing) existing.push(kb);
      else buckets.set(label, [kb]);
    }
    return [...buckets.entries()].map(([label, items]) => ({ label, items }));
  });

  const toggleLayout = () => {
    setPreference(PREF_KB_SHELF_LAYOUT, isGrid() ? "list" : "grid");
  };

  const commitCreate = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;
    const created = requireWorkspace().createKnowledgeBase(trimmed);
    draft.set("");
    creating.set(false);
    openOrFocus({ kind: "book", id: created.id });
  };

  return (
    <View class="min-h-0 flex-1 flex-col">
      <Scroll class="min-h-0 flex-1">
        <View class="mx-auto w-full max-w-[1000px] flex-col gap-4 p-5">
          <View class="flex-row flex-wrap items-center justify-between gap-2">
            <Text role="header" class="text-2xl font-bold text-fg-primary">
              知识库
            </Text>
            <View class="flex-row flex-wrap items-center gap-2">
              <Input
                testID="kb-shelf-search"
                placeholder="搜索知识库"
                accessibilityLabel="搜索知识库"
                autoCorrect={false}
                spellCheck={false}
                value={search()}
                class="w-44"
                onChange={(e) => search.set(e.value)}
              />
              <Select
                testID="kb-shelf-sort"
                label="排序知识库"
                items={SHELF_SORT_ITEMS}
                value={sortMode()}
                align="end"
                cover={false}
                class="min-w-28"
                onChange={(next) => {
                  if (next) sortMode.set(next as ShelfSort);
                }}
              />
              <Button
                testID="kb-shelf-trash"
                variant="ghost"
                icon="trash"
                label="回收站"
                onPress={() => openOrFocus({ kind: "trash" })}
              />
              <PanelIconButton
                icon={isGrid() ? "listView" : "gridView"}
                label={isGrid() ? "切换为列表视图" : "切换为卡片网格"}
                onPress={toggleLayout}
              />
              <Button
                variant="primary"
                icon="plus"
                label="新建知识库"
                onPress={() => creating.set(true)}
              />
            </View>
          </View>

          <If when={creating()}>
            <View class="flex-row items-center gap-2">
              <SubmitField
                ref={(node) => (createRef = node)}
                accessibilityLabel="知识库名称，回车创建"
                placeholder="知识库名称，回车创建"
                autoFocus={true}
                value={draft()}
                class="flex-1"
                onChange={(e) => draft.set(e.value)}
                onSubmit={commitCreate}
              />
              <Button
                testID="kb-create"
                variant="positive"
                label="创建"
                onPress={() => {
                  createRef?.commitComposition?.();
                  commitCreate(draft());
                }}
              />
              <Button
                variant="ghost"
                label="取消"
                onPress={() => {
                  creating.set(false);
                  draft.set("");
                }}
              />
            </View>
          </If>

          <If when={favorites().length > 0 && search().trim().length === 0}>
            <View class="flex-col gap-2">
              <SectionHeading label="常用知识库" />
              <View class={isGrid() ? "flex-row flex-wrap gap-3" : "flex-col gap-2"}>
                <Each of={favorites()} key={(kb) => kb.id}>
                  {(kb) => (
                    <BookCard
                      book={kb()}
                      isGrid={isGrid()}
                      isEditing={
                        editing()?.section === "favorites" && editing()?.bookId === kb().id
                      }
                      onStartEdit={() => editing.set({ section: "favorites", bookId: kb().id })}
                      onEndEdit={() => editing.set(null)}
                    />
                  )}
                </Each>
              </View>
            </View>
          </If>

          <If when={books().length === 0 && !creating()}>
            <View class="flex-col gap-2">
              <SectionHeading label="全部知识库" />
              <EmptyState
                title="书架是空的"
                hint="点击右上角「新建知识库」创建第一本知识库"
                class="py-10"
              />
            </View>
          </If>

          <If when={books().length > 0 && filteredBooks().length === 0}>
            <EmptyState title="没有匹配的知识库" hint="尝试其他关键词或清空搜索" class="py-10" />
          </If>

          <If when={filteredBooks().length > 0}>
            <Each of={groupedSections()} key={(section) => section.label}>
              {(section) => (
                <View class="flex-col gap-2">
                  <SectionHeading label={section().label} />
                  <View class={isGrid() ? "flex-row flex-wrap gap-3" : "flex-col gap-2"}>
                    <Each of={section().items} key={(kb) => kb.id}>
                      {(kb) => (
                        <BookCard
                          book={kb()}
                          isGrid={isGrid()}
                          isEditing={
                            editing()?.section === "group" &&
                            (editing() as { section: "group"; label: string; bookId: number })
                              .label === section().label &&
                            editing()?.bookId === kb().id
                          }
                          onStartEdit={() =>
                            editing.set({
                              section: "group",
                              label: section().label,
                              bookId: kb().id,
                            })
                          }
                          onEndEdit={() => editing.set(null)}
                        />
                      )}
                    </Each>
                  </View>
                </View>
              )}
            </Each>
          </If>
        </View>
      </Scroll>
    </View>
  );
}
