import type { CatalogEntryDto } from "kanon-native";
import { computed, List, Scroll, signal, Text, View } from "nsh";

import {
  activeTab,
  openOrFocus,
  openTab,
  requireWorkspace,
  setTabEditingDocument,
  setTabProjectDocument,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import { BareButton, Button, EmptyState, Icon, PanelIconButton, SectionHeading } from "../ui";
import { BookEditForm } from "./shelf";
import { type CatalogNav, scopeToSubtree, visibleEntries } from "./tree";

function HomeCatalogRow(props: { entry: () => CatalogEntryDto; nav: CatalogNav }) {
  const title = () => props.entry().node.title;
  const depth = () => props.entry().depth;
  const isDocument = () => props.entry().node.documentId !== null;
  const expanded = () => props.entry().node.expanded;
  const updated = () => {
    const entry = props.entry();
    if (entry.node.documentId !== null) {
      return entry.node.updatedAt.split(" ")[0] ?? "";
    }
    return "分组";
  };

  const openOrToggle = () => {
    const node = props.entry().node;
    if (node.documentId !== null) {
      if (props.nav.kind === "book") {
        openOrFocus({ kind: "document", id: node.documentId });
      } else {
        setTabProjectDocument(node.documentId);
      }
    } else {
      requireWorkspace().setCatalogNodeExpanded(node.id, !node.expanded);
    }
  };

  return (
    <View
      role="treeitem"
      accessibilityLevel={depth() + 1}
      accessibilityState={isDocument() ? undefined : { expanded: expanded() }}
      style={{ paddingLeft: depth() * 15 }}
      class="flex-row items-center gap-2 py-1"
      onAuxClick={(e) => {
        const docId = props.entry().node.documentId;
        if (e.button === "middle" && docId !== null && props.nav.kind === "book") {
          openTab({ kind: "document", id: docId });
        }
      }}
    >
      <BareButton
        accessibilityLabel={title()}
        onPress={openOrToggle}
        class="min-w-0 flex-1 flex-row items-center justify-start gap-2 focus-visible:outline-2 focus-visible:outline-accent-ink"
      >
        <Icon name={isDocument() ? "document" : "folder"} size={14} color="fg-muted" />
        <Text style={{ numberOfLines: 1 }} class="min-w-0 text-sm text-fg-primary">
          {title()}
        </Text>
        <View class="mx-2 h-px min-w-4 flex-1 border-b border-dashed border-fg-muted opacity-35" />
        <Text class="shrink-0 text-xs text-fg-muted tabular-nums">{updated()}</Text>
      </BareButton>
      <If when={!isDocument()}>
        <PanelIconButton
          icon={expanded() ? "down" : "right"}
          label="切换展开"
          onPress={() => {
            const node = props.entry().node;
            requireWorkspace().setCatalogNodeExpanded(node.id, !node.expanded);
          }}
        />
      </If>
    </View>
  );
}

/**
 * Centered book-style home page with subtree-scoped stats, favorite toggle,
 * inline description editor, and dot-leader virtualized catalog.
 * Exported directly so Projects (#69) can reuse it with `scope` and `nav`.
 */
export function BookHome(props: { bookId: number; scope?: number | null; nav: CatalogNav }) {
  const editing = signal(false);

  const book = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.knowledgeBase(props.bookId) ?? null;
  });

  const outline = computed<CatalogEntryDto[]>(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return [];
    const entries = ws.catalogOutline(props.bookId);
    const scope = props.scope ?? null;
    return scope !== null ? scopeToSubtree(entries, scope) : entries;
  });

  const visible = computed<CatalogEntryDto[]>(() => visibleEntries(outline(), ""));

  const stats = computed(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return { documents: 0, words: 0 };
    let documents = 0;
    let words = 0;
    for (const entry of outline()) {
      const docId = entry.node.documentId;
      if (docId !== null) {
        const doc = ws.document(docId);
        if (doc) {
          documents += 1;
          words += doc.wordCount;
        }
      }
    }
    return { documents, words };
  });

  const title = computed(() => {
    const scope = props.scope ?? null;
    if (scope !== null) {
      workspaceRevision();
      return workspaceInstance()?.catalogNode(scope)?.title ?? "";
    }
    return book()?.name ?? "知识库";
  });

  const favorited = () => book()?.favorited ?? false;
  const bookIcon = () => book()?.icon?.trim() ?? "";
  const description = () => {
    const desc = book()?.description ?? "";
    return desc.length > 0 ? desc : "这本知识库还没有简介。";
  };

  const scopeHint = computed(() => {
    if (props.nav.kind !== "project") return "";
    workspaceRevision();
    const ws = workspaceInstance();
    if (props.nav.linkedNode !== null) {
      const nodeName = ws?.catalogNode(props.nav.linkedNode)?.title ?? "";
      return `新建文档将落在关联目录「${nodeName}」下`;
    }
    const bookName = book()?.name ?? "知识库";
    return `新建文档将落在知识库「${bookName}」的目录顶部`;
  });

  const createDocument = () => {
    const ws = requireWorkspace();
    const doc = ws.createDocument(props.bookId, props.scope ?? null, "未命名文档");
    const tabId = activeTab().id;
    setTabEditingDocument(tabId, doc.id);
    if (props.nav.kind === "book") {
      openOrFocus({ kind: "document", id: doc.id });
    } else {
      setTabProjectDocument(doc.id);
    }
  };

  return (
    <View class="min-h-0 flex-1 flex-col">
      <Scroll class="min-h-0 flex-1 bg-panel-subtle">
        <View class="mx-auto w-full max-w-[1000px] flex-col gap-4 p-5">
          <View class="w-full flex-col gap-4 rounded-(--radius-card) border border-border-subtle bg-card p-6">
            <View class="flex-row items-center gap-4">
              <If
                when={bookIcon().length > 0}
                else={
                  <Icon name="book" size={32} color="fg-muted" testID="book-home-fallback-icon" />
                }
              >
                <Text class="text-4xl">{bookIcon()}</Text>
              </If>
              <View class="min-w-0 flex-1 gap-1">
                <Text role="header" class="text-2xl font-bold text-fg-primary">
                  {title()}
                </Text>
                <Text class="text-sm text-fg-muted tabular-nums">
                  {stats().documents} 篇文档 · {stats().words} 字
                </Text>
              </View>
              <BareButton
                accessibilityLabel="收藏本书"
                onPress={() =>
                  requireWorkspace().setKnowledgeBaseFavorite(props.bookId, !favorited())
                }
                class="min-h-8 flex-row items-center gap-1.5 rounded-full border border-border-subtle px-3 py-1 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
              >
                <Icon
                  name={favorited() ? "starFilled" : "star"}
                  size={14}
                  color={favorited() ? "warning" : "fg-muted"}
                />
                <Text class={`text-sm ${favorited() ? "text-warning" : "text-fg-muted"}`}>
                  {favorited() ? "已收藏" : "收藏"}
                </Text>
              </BareButton>
            </View>

            <If
              when={!editing()}
              else={<BookEditForm bookId={props.bookId} onDone={() => editing.set(false)} />}
            >
              <View class="flex-col items-start gap-2">
                <Text
                  class={`text-sm ${
                    (book()?.description ?? "").length > 0 ? "text-fg-body" : "text-fg-muted"
                  }`}
                >
                  {description()}
                </Text>
                <BareButton
                  accessibilityLabel="编辑信息"
                  onPress={() => editing.set(true)}
                  class="min-h-6 flex-row items-center justify-start rounded-(--radius-row) bg-transparent px-0 py-0.5 hover:opacity-80 focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Text class="text-sm text-fg-muted">编辑信息</Text>
                </BareButton>
              </View>
            </If>

            <View testID="home-catalog" class="flex-col gap-1">
              <View class="flex-row items-center justify-between border-b border-border-subtle pb-2">
                <SectionHeading label="目录" />
                <Button
                  testID={props.nav.kind === "project" ? "project-doc-create" : undefined}
                  variant="positive"
                  icon="plus"
                  label="新建文档"
                  onPress={createDocument}
                />
              </View>

              <If when={scopeHint().length > 0}>
                <Text class="px-1 text-xs text-fg-muted">{scopeHint()}</Text>
              </If>

              <List
                testID="home-catalog-list"
                viewport="parent"
                each={visible()}
                keyExtractor={(entry) => String(entry.node.id)}
                estimatedItemSize={34}
                role="tree"
                accessibilityLabel="书目目录"
                contentClass="gap-1 pt-1"
                empty={
                  <EmptyState
                    title="这本书还没有目录"
                    hint="点击上方「新建文档」开始"
                    class="py-8"
                  />
                }
              >
                {(entry) => <HomeCatalogRow entry={entry} nav={props.nav} />}
              </List>
            </View>
          </View>
        </View>
      </Scroll>
    </View>
  );
}
