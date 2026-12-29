import type { FavoriteEntryDto, FavoriteKindDto } from "kanon-native";
import { computed, List, signal, Text, View } from "nsh";

import {
  allFavorites,
  allTagUsages,
  openOrFocus,
  openTab,
  requireWorkspace,
  workspaceInstance,
  workspaceRevision,
  type Route,
} from "../store";
import {
  BareButton,
  Chip,
  EmptyState,
  Icon,
  SegmentedControl,
  type IconName,
  type SegmentedOption,
} from "../ui";
import { CollectionRow } from "./shared";

type FavoriteFilter = "all" | FavoriteKindDto;

const FAVORITE_FILTER_OPTIONS: SegmentedOption<FavoriteFilter>[] = [
  { value: "all", label: "全部", accessibilityLabel: "筛选收藏：全部" },
  { value: "book", label: "知识库", accessibilityLabel: "筛选收藏：知识库" },
  { value: "document", label: "文档", accessibilityLabel: "筛选收藏：文档" },
  { value: "project", label: "项目", accessibilityLabel: "筛选收藏：项目" },
];

function favoriteIcon(kind: FavoriteKindDto): IconName {
  switch (kind) {
    case "book":
      return "book";
    case "document":
      return "document";
    case "project":
      return "project";
  }
}

function favoriteKindLabel(kind: FavoriteKindDto): string {
  switch (kind) {
    case "book":
      return "知识库";
    case "document":
      return "文档";
    case "project":
      return "项目";
  }
}

function favoriteRoute(entry: FavoriteEntryDto): Route {
  switch (entry.kind) {
    case "book":
      return { kind: "book", id: entry.id };
    case "document":
      return { kind: "document", id: entry.id };
    case "project":
      return { kind: "project", id: entry.id };
  }
}

function favoriteOpenLabel(entry: FavoriteEntryDto): string {
  return entry.bookName ? `收藏 ${entry.title}（${entry.bookName}）` : `收藏 ${entry.title}`;
}

function unfavoriteEntry(entry: FavoriteEntryDto): void {
  const ws = requireWorkspace();
  switch (entry.kind) {
    case "book":
      ws.setKnowledgeBaseFavorite(entry.id, false);
      break;
    case "document":
      ws.setDocumentFavorite(entry.id, false);
      break;
    case "project":
      ws.setProjectFavorite(entry.id, false);
      break;
  }
}

/** Cross-module Favorites view with virtualized `<List>`, type/Tag filtering, and live unfavorite. */
export function FavoritesView() {
  const typeFilter = signal<FavoriteFilter>("all");
  const selectedTagId = signal<number | null>(null);

  const documentTags = computed(() =>
    allTagUsages().filter((usage) => usage.documents > 0),
  );

  // If the selected tag disappears (renamed/merged/removed), clear filter purely via derived state.
  const activeTagId = computed<number | null>(() => {
    const id = selectedTagId();
    if (id === null) return null;
    return documentTags().some((u) => u.tag.id === id) ? id : null;
  });

  const taggedDocIds = computed<Set<number> | null>(() => {
    const tagId = activeTagId();
    if (tagId === null) return null;
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return new Set<number>();
    return new Set<number>(ws.documentsForTag(tagId).map((doc) => doc.id));
  });

  const filtered = computed<FavoriteEntryDto[]>(() => {
    const filter = typeFilter();
    const docIds = taggedDocIds();
    return allFavorites().filter((entry) => {
      if (filter !== "all" && entry.kind !== filter) return false;
      if (docIds !== null) {
        if (entry.kind !== "document" || !docIds.has(entry.id)) return false;
      }
      return true;
    });
  });

  const hasActiveFilter = () => typeFilter() !== "all" || activeTagId() !== null;

  return (
    <View class="min-h-0 flex-1 flex-col">
      <List
        testID="favorites-list"
        each={filtered()}
        keyExtractor={(entry) => `${entry.kind}:${entry.id}`}
        estimatedItemSize={40}
        contentClass="p-5"
        class="min-h-0 flex-1"
        header={
          <View class="mx-auto w-full max-w-[860px] flex-col gap-4 pb-4">
            <Text
              role="header"
              testID="favorites-heading"
              class="text-[28px] font-bold text-fg-primary"
            >
              收藏
            </Text>
            <SegmentedControl
              label="收藏筛选"
              kind="pills"
              options={FAVORITE_FILTER_OPTIONS}
              value={typeFilter()}
              onChange={typeFilter.set}
            />
            <If when={documentTags().length > 0}>
              <View class="flex-row flex-wrap items-center gap-2">
                <Text class="text-xs text-fg-muted">标签筛选</Text>
                <Each of={documentTags()} key={(usage) => usage.tag.id}>
                  {(usage) => {
                    const isSelected = () => activeTagId() === usage().tag.id;
                    return (
                      <BareButton
                        selected={isSelected()}
                        accessibilityLabel={`筛选标签 ${usage().tag.name}`}
                        onPress={() => {
                          const id = usage().tag.id;
                          selectedTagId.set(activeTagId() === id ? null : id);
                        }}
                        class="rounded-md focus-visible:outline-2 focus-visible:outline-accent-ink"
                      >
                        <Chip
                          label={`#${usage().tag.name}`}
                          tone={isSelected() ? "accent" : "info"}
                        />
                      </BareButton>
                    );
                  }}
                </Each>
              </View>
            </If>
          </View>
        }
        empty={
          <View class="mx-auto w-full max-w-[860px] pt-10">
            <EmptyState
              title={hasActiveFilter() ? "此类型暂无收藏" : "暂无收藏"}
              hint={
                hasActiveFilter()
                  ? "选择「全部」或清除标签筛选以查看其他收藏。"
                  : "在知识库、文档或项目中点亮星标后会显示在这里。"
              }
            />
          </View>
        }
      >
        {(entry) => (
          <CollectionRow
            icon={favoriteIcon(entry().kind)}
            title={entry().title}
            kindLabel={favoriteKindLabel(entry().kind)}
            openLabel={favoriteOpenLabel(entry())}
            onPress={() => openOrFocus(favoriteRoute(entry()))}
            onMiddleClick={() => openTab(favoriteRoute(entry()))}
            trailing={
              <BareButton
                accessibilityLabel={`取消收藏 ${entry().title}`}
                onPress={() => unfavoriteEntry(entry())}
                class="size-6.5 shrink-0 items-center justify-center rounded-(--radius-row) hover:bg-control-bg active:opacity-75 focus-visible:outline-2 focus-visible:outline-accent-ink"
              >
                <Icon name="starFilled" size={14} color="warning" />
              </BareButton>
            }
          />
        )}
      </List>
    </View>
  );
}
