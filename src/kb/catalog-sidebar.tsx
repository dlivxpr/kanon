import type { CatalogEntryDto, CatalogNodeDto } from "kanon-native";
import { computed, type InputRef, List, type ListRef, signal, Text, untracked, View } from "nsh";
import { FileDialog, isAvailable } from "nsh/desktop";

import { exportDocumentFile, exportKnowledgeBaseFolder } from "../document/export";
import {
  activeTab,
  fallbackTabsForTrashedBook,
  fallbackTabsForTrashedNodes,
  openCreate,
  openOrFocus,
  openTab,
  requireWorkspace,
  setTabEditingDocument,
  setTabProjectDocument,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  Button,
  ContextMenu,
  DialogCard,
  DragPreviewCapsule,
  EmptyState,
  Icon,
  Input,
  Menu,
  MenuDangerItem,
  MenuItem,
  MenuSeparator,
  PanelIconButton,
  SectionHeading,
  SubmitField,
} from "../ui";
import {
  ancestorIds,
  type CatalogDropTarget,
  type CatalogDropZone,
  type CatalogFocus,
  type CatalogNav,
  type CatalogNodeDragPayload,
  canDropCatalogNode,
  catalogDropZone,
  commitCatalogDrop,
  isCatalogNodeDrag,
  moveCatalogNodeRel,
  moveCatalogNodeToTop,
  resolveNodeTitle,
  scopeToSubtree,
  subtreeDocumentIds,
  visibleEntries,
} from "./tree";

type PendingCreate =
  { kind: "document"; parentId: number | null } | { kind: "group"; parentId: number | null };

function BookSwitcher(props: { bookId: number }) {
  const menuOpen = signal(false);
  const books = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.knowledgeBases() ?? [];
  });
  const current = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.knowledgeBase(props.bookId) ?? null;
  });
  const currentIcon = () => current()?.icon?.trim() ?? "";

  return (
    <Menu
      open={menuOpen()}
      onOpenChange={(e) => menuOpen.set(e.open)}
      popupClass="max-w-[260px]"
      trigger={
        <BareButton
          testID="book-switcher"
          accessibilityLabel="切换知识库"
          selected={menuOpen()}
          hasPopup={true}
          expanded={menuOpen()}
          class="min-h-7.5 min-w-0 flex-1 flex-row items-center justify-start gap-2 rounded-(--radius-row) bg-transparent px-2 py-0.5 hover:bg-control-hover selected:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
        >
          <If
            when={currentIcon().length > 0}
            else={
              <Icon name="book" size={14} color="fg-muted" testID="book-switcher-fallback-icon" />
            }
          >
            <Text class="text-sm">{currentIcon()}</Text>
          </If>
          <Text
            style={{ numberOfLines: 1 }}
            class="min-w-0 flex-1 text-sm font-semibold text-fg-primary"
          >
            {current()?.name ?? "知识库"}
          </Text>
          <Icon name="down" size={12} color="fg-muted" />
        </BareButton>
      }
    >
      <Each of={books()} key={(kb) => kb.id}>
        {(kb) => (
          <MenuItem
            icon={kb().icon.trim().length > 0 ? undefined : "book"}
            label={kb().icon.trim().length > 0 ? `${kb().icon} ${kb().name}` : kb().name}
            onSelect={() => {
              menuOpen.set(false);
              if (kb().id !== props.bookId) {
                openOrFocus({ kind: "book", id: kb().id });
              }
            }}
          />
        )}
      </Each>
      <MenuSeparator />
      <MenuItem
        icon="plus"
        label="新建知识库"
        onSelect={() => {
          menuOpen.set(false);
          openOrFocus({ kind: "knowledgeBases" });
        }}
      />
    </Menu>
  );
}

function HomeRow(props: {
  bookId: number;
  focus: CatalogFocus;
  nav: CatalogNav;
  onDismissOverlay: () => void;
}) {
  const active = () => props.focus.kind === "home";
  return (
    <View
      class="w-full"
      onAuxClick={(e) => {
        if (e.button === "middle" && props.nav.kind === "book") {
          props.onDismissOverlay();
          openTab({ kind: "book", id: props.bookId });
        }
      }}
    >
      <BareButton
        accessibilityLabel="首页"
        onPress={() => {
          props.onDismissOverlay();
          if (props.nav.kind === "book") {
            openOrFocus({ kind: "book", id: props.bookId });
          } else {
            setTabProjectDocument(null);
          }
        }}
        class={`min-h-7.5 w-full flex-row items-center justify-start gap-2 rounded-(--radius-row) px-2 py-0.5 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink ${
          active() ? "bg-accent-soft" : "bg-transparent"
        }`}
      >
        <Icon name="home" size={14} color={active() ? "accent-ink" : "fg-muted"} />
        <Text class={`text-sm ${active() ? "text-accent-ink" : "text-fg-muted"}`}>首页</Text>
      </BareButton>
    </View>
  );
}

function NodeMenuItems(props: {
  bookId: number;
  nodeId: () => number;
  documentId: () => number | null;
  pinned: () => boolean;
  title: () => string;
  renameLocked: () => boolean;
  onStartChildGroup: (parentId: number) => void;
  onStartRename: (nodeId: number, currentTitle: string) => void;
  onDuplicateDoc: (docId: number) => void;
  onRequestMoveDoc: (docId: number, title: string) => void;
  onExportDoc: (docId: number, title: string, format: "md" | "html") => void;
  onTrashNode: (nodeId: number) => void;
}) {
  return (
    <>
      <MenuItem
        label="新建子分组"
        onSelect={() => {
          const id = props.nodeId();
          if (id !== 0) props.onStartChildGroup(id);
        }}
      />
      <MenuSeparator />
      <MenuItem
        label="重命名"
        disabled={props.renameLocked()}
        onSelect={() => {
          const id = props.nodeId();
          if (id !== 0) props.onStartRename(id, props.title());
        }}
      />
      <MenuItem
        label={props.pinned() ? "取消置顶" : "置顶节点"}
        onSelect={() => requireWorkspace().setCatalogNodePinned(props.nodeId(), !props.pinned())}
      />
      <MenuItem
        label="上移"
        onSelect={() => moveCatalogNodeRel(requireWorkspace(), props.nodeId(), -1)}
      />
      <MenuItem
        label="下移"
        onSelect={() => moveCatalogNodeRel(requireWorkspace(), props.nodeId(), 1)}
      />
      <MenuItem
        label="移到目录顶层"
        onSelect={() => moveCatalogNodeToTop(requireWorkspace(), props.nodeId())}
      />
      <If when={props.documentId() !== null}>
        <MenuSeparator />
        <MenuItem
          label="复制文档"
          onSelect={() => {
            const docId = props.documentId();
            if (docId !== null) props.onDuplicateDoc(docId);
          }}
        />
        <MenuItem
          label="移动到其他知识库…"
          onSelect={() => {
            const docId = props.documentId();
            if (docId !== null) props.onRequestMoveDoc(docId, props.title());
          }}
        />
        <MenuItem
          label="导出 Markdown"
          onSelect={() => {
            const docId = props.documentId();
            if (docId !== null) props.onExportDoc(docId, props.title(), "md");
          }}
        />
        <MenuItem
          label="导出 HTML"
          onSelect={() => {
            const docId = props.documentId();
            if (docId !== null) props.onExportDoc(docId, props.title(), "html");
          }}
        />
      </If>
      <MenuSeparator />
      <MenuDangerItem label="移入回收站" onSelect={() => props.onTrashNode(props.nodeId())} />
    </>
  );
}

function CatalogRow(props: {
  bookId: number;
  focus: CatalogFocus;
  nav: CatalogNav;
  filtering: () => boolean;
  entry: () => CatalogEntryDto;
  outline: () => CatalogEntryDto[];
  parentIds: () => Set<number>;
  renamingId: () => number | null;
  renameDraft: (nodeId: number) => string;
  draggingNodeId: () => number | null;
  dropTarget: () => CatalogDropTarget | null;
  openMenuNodeId: () => number | null;
  onMenuOpenChange: (nodeId: number, open: boolean) => void;
  onSetRenameDraft: (nodeId: number, text: string) => void;
  onStartChildDoc: (parentId: number) => void;
  onStartChildGroup: (parentId: number) => void;
  onStartRename: (nodeId: number, currentTitle: string) => void;
  onCommitRename: (nodeId: number, text: string) => void;
  onCancelRename: (nodeId: number) => void;
  onDuplicateDoc: (docId: number) => void;
  onRequestMoveDoc: (docId: number, title: string) => void;
  onExportDoc: (docId: number, title: string, format: "md" | "html") => void;
  onTrashNode: (nodeId: number) => void;
  onDragEnterNode: (draggedId: number) => void;
  onDragOverNode: (draggedId: number, targetId: number, zone: CatalogDropZone) => void;
  onDragLeaveNode: (targetId: number) => void;
  onDropOnNode: (draggedId: number, targetId: number, zone: CatalogDropZone) => void;
  onDismissOverlay: () => void;
}) {
  const nodeId = () => props.entry().node.id;
  const isDocument = () => props.entry().node.documentId !== null;
  const depth = () => props.entry().depth;
  const hasChildren = () => props.parentIds().has(nodeId());
  const expanded = () => props.entry().node.expanded;
  const title = () => props.entry().node.title;
  const isCurrent = () => {
    const docId = props.entry().node.documentId;
    return props.focus.kind === "document" && docId === props.focus.documentId;
  };
  const isRenaming = () => props.renamingId() === nodeId();
  const isRenameLocked = () => {
    const docId = props.entry().node.documentId;
    if (docId === null) return false;
    workspaceRevision();
    return workspaceInstance()?.editorLockFor(docId) !== null;
  };
  const isDragging = () => props.draggingNodeId() === nodeId();
  const isMenuOpen = () => props.openMenuNodeId() === nodeId();
  const dropZone = (): CatalogDropZone | null => {
    const target = props.dropTarget();
    return target && target.nodeId === nodeId() ? target.zone : null;
  };

  const dragPayload = (): CatalogNodeDragPayload | undefined => {
    if (isRenaming()) return undefined;
    return {
      kind: "kanon-catalog-node",
      bookId: props.bookId,
      nodeId: nodeId(),
    };
  };

  const activateRow = () => {
    const node = props.entry().node;
    if (node.documentId !== null) {
      props.onDismissOverlay();
      if (props.nav.kind === "book") {
        openOrFocus({ kind: "document", id: node.documentId });
      } else {
        setTabProjectDocument(node.documentId);
      }
    } else {
      requireWorkspace().setCatalogNodeExpanded(node.id, !node.expanded);
    }
  };

  const rowElement = (
    <View
      testID="catalog-row"
      role="treeitem"
      accessibilityLevel={depth() + 1}
      accessibilityState={{
        selected: isCurrent(),
        expanded: hasChildren() && !props.filtering() ? expanded() : undefined,
      }}
      dragValue={dragPayload()}
      dragPreview={
        <DragPreviewCapsule icon={isDocument() ? "document" : "folder"} label={title()} />
      }
      canDrop={(value) =>
        canDropCatalogNode(value, props.bookId, untracked(nodeId), untracked(props.outline))
      }
      onDragEnter={(e) => {
        if (isCatalogNodeDrag(e.value)) {
          props.onDragEnterNode(e.value.nodeId);
        }
      }}
      onDragOver={(e) => {
        if (isCatalogNodeDrag(e.value)) {
          const targetId = untracked(nodeId);
          if (canDropCatalogNode(e.value, props.bookId, targetId, untracked(props.outline))) {
            props.onDragOverNode(e.value.nodeId, targetId, catalogDropZone(e.y, e.height));
          }
        }
      }}
      onDragLeave={() => {
        props.onDragLeaveNode(untracked(nodeId));
      }}
      onDrop={(e) => {
        if (isCatalogNodeDrag(e.value)) {
          props.onDropOnNode(e.value.nodeId, untracked(nodeId), catalogDropZone(e.y, e.height));
        }
      }}
      style={{
        paddingLeft: depth() * 12,
        opacity: isDragging() ? 0.4 : 1,
      }}
      class={`relative min-h-7.5 flex-row items-center gap-1 rounded-(--radius-row) pr-1 py-0.5 hover:bg-control-hover ${
        dropZone() === "child" || isCurrent() ? "bg-accent-soft" : "bg-transparent"
      }`}
    >
      <If when={dropZone() === "before"}>
        <View
          testID="catalog-drop-before"
          style={{ pointerEvents: "none" }}
          class="absolute top-0 right-0 left-0 h-0.5 rounded-full bg-accent-ink"
        />
      </If>
      <If when={dropZone() === "after"}>
        <View
          testID="catalog-drop-after"
          style={{ pointerEvents: "none" }}
          class="absolute right-0 bottom-0 left-0 h-0.5 rounded-full bg-accent-ink"
        />
      </If>

      <View class="w-6.5 shrink-0 items-center justify-center">
        <If when={hasChildren() && !props.filtering()}>
          <PanelIconButton
            icon={expanded() ? "down" : "right"}
            label={`${expanded() ? "收起" : "展开"} ${title()}`}
            expanded={expanded()}
            onPress={() => {
              const node = props.entry().node;
              requireWorkspace().setCatalogNodeExpanded(node.id, !node.expanded);
            }}
          />
        </If>
      </View>

      <If
        when={isRenaming()}
        else={
          <View
            class="min-w-0 flex-1"
            onAuxClick={(e) => {
              const docId = props.entry().node.documentId;
              if (e.button === "middle" && docId !== null) {
                props.onDismissOverlay();
                openTab({ kind: "document", id: docId });
              }
            }}
          >
            <BareButton
              accessibilityLabel={title()}
              onPress={activateRow}
              class="min-w-0 flex-1 flex-row items-center justify-start gap-2 focus-visible:outline-2 focus-visible:outline-accent-ink"
            >
              <Icon name={isDocument() ? "document" : "folder"} size={14} color="fg-muted" />
              <If when={props.entry().node.pinned}>
                <Icon name="pin" size={12} color="accent-ink" />
              </If>
              <Text style={{ numberOfLines: 1 }} class="min-w-0 flex-1 text-sm text-fg-primary">
                {title()}
              </Text>
            </BareButton>
          </View>
        }
      >
        <View class="min-w-0 flex-1 flex-row items-center gap-1">
          <SubmitField
            accessibilityLabel="重命名，回车确认"
            placeholder="重命名，回车确认"
            autoFocus={true}
            value={props.renameDraft(nodeId())}
            class="flex-1"
            onChange={(e) => props.onSetRenameDraft(untracked(nodeId), e.value)}
            onSubmit={(text) => props.onCommitRename(untracked(nodeId), text)}
          />
          <PanelIconButton
            icon="close"
            label="取消重命名"
            onPress={() => props.onCancelRename(untracked(nodeId))}
          />
        </View>
      </If>

      <If when={!isRenaming()}>
        <View
          class={`flex-row items-center gap-0.5 transition-opacity hover:opacity-100 ${
            isMenuOpen() || isCurrent() ? "opacity-100" : "opacity-45"
          }`}
        >
          <BareButton
            accessibilityLabel="新建子文档"
            onPress={() => props.onStartChildDoc(untracked(nodeId))}
            class="size-5.5 shrink-0 items-center justify-center rounded-full hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
          >
            <Icon name="plus" size={12} color="fg-muted" />
          </BareButton>
          <Menu
            open={isMenuOpen()}
            onOpenChange={(e) => props.onMenuOpenChange(untracked(nodeId), e.open)}
            popupClass="w-[196px]"
            trigger={
              <PanelIconButton
                icon="more"
                label="节点菜单"
                selected={isMenuOpen()}
                hasPopup={true}
                expanded={isMenuOpen()}
              />
            }
          >
            <NodeMenuItems
              bookId={props.bookId}
              nodeId={nodeId}
              documentId={() => props.entry().node.documentId}
              pinned={() => props.entry().node.pinned}
              title={title}
              renameLocked={isRenameLocked}
              onStartChildGroup={props.onStartChildGroup}
              onStartRename={props.onStartRename}
              onDuplicateDoc={props.onDuplicateDoc}
              onRequestMoveDoc={props.onRequestMoveDoc}
              onExportDoc={props.onExportDoc}
              onTrashNode={props.onTrashNode}
            />
          </Menu>
        </View>
      </If>
    </View>
  );

  return (
    <ContextMenu popupClass="w-[196px]" trigger={rowElement}>
      <NodeMenuItems
        bookId={props.bookId}
        nodeId={nodeId}
        documentId={() => props.entry().node.documentId}
        pinned={() => props.entry().node.pinned}
        title={title}
        renameLocked={isRenameLocked}
        onStartChildGroup={props.onStartChildGroup}
        onStartRename={props.onStartRename}
        onDuplicateDoc={props.onDuplicateDoc}
        onRequestMoveDoc={props.onRequestMoveDoc}
        onExportDoc={props.onExportDoc}
        onTrashNode={props.onTrashNode}
      />
    </ContextMenu>
  );
}

/**
 * Reusable multi-level Catalog Node sidebar exported for both Knowledge Base
 * (`BookShell`) and Projects (`Linked Documents`, ticket #69):
 * book switcher, filtering, locate-current, expand/collapse-all, CRUD,
 * inline rename (drafts preserved across virtualization recycling),
 * `最近删除` restore section, and native 3-zone drag-and-drop.
 */
export function CatalogSidebar(props: {
  bookId: number;
  focus: CatalogFocus;
  nav: CatalogNav;
  overlay?: boolean;
  testID?: string;
  class?: string;
  onClose: () => void;
}) {
  const filter = signal("");
  const pending = signal<PendingCreate | null>(null);
  const createDraft = signal("");
  const renamingId = signal<number | null>(null);
  const renameDrafts = signal<Record<number, string>>({});
  const draggingNodeId = signal<number | null>(null);
  const dropTarget = signal<CatalogDropTarget | null>(null);
  const openMenuNodeId = signal<number | null>(null);
  const newMenuOpen = signal(false);
  const bookMenuOpen = signal(false);
  const moveTarget = signal<{ docId: number; title: string } | null>(null);
  const notice = signal<string | null>(null);
  let dragSeq = 0;
  let listRef: ListRef | undefined;
  let createRef: InputRef | undefined;

  const otherBooks = computed(() => {
    workspaceRevision();
    return (workspaceInstance()?.knowledgeBases() ?? []).filter((kb) => kb.id !== props.bookId);
  });

  const runImportIntoBook = () => {
    if (!isAvailable) {
      notice.set("当前平台不支持文件选择对话框。");
      return;
    }
    notice.set(null);
    void (async () => {
      try {
        const filePath = await FileDialog.openFile({
          title: "导入文本文档",
          buttonLabel: "选择文件",
          filters: [{ name: "Markdown 或文本", extensions: ["md", "markdown", "txt"] }],
        });
        if (!filePath) return;
        const doc = await requireWorkspace().importTextDocument(
          props.bookId,
          rootParentId(),
          filePath,
          null,
        );
        dismissOverlay();
        if (props.nav.kind === "book") {
          openOrFocus({ kind: "document", id: doc.id });
        } else {
          setTabProjectDocument(doc.id);
        }
      } catch (err) {
        notice.set(`导入失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
      }
    })();
  };

  const dismissOverlay = () => {
    if (props.overlay) props.onClose();
  };

  const outline = computed<CatalogEntryDto[]>(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return [];
    const entries = ws.catalogOutline(props.bookId);
    if (props.nav.kind === "project" && props.nav.linkedNode !== null) {
      return scopeToSubtree(entries, props.nav.linkedNode);
    }
    return entries;
  });

  const parentIds = computed<Set<number>>(() => {
    const set = new Set<number>();
    for (const entry of outline()) {
      if (entry.node.parentId !== null) set.add(entry.node.parentId);
    }
    return set;
  });

  const visible = computed<CatalogEntryDto[]>(() => visibleEntries(outline(), filter()));

  const trashedNodes = computed<CatalogNodeDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.trashedCatalogNodes(props.bookId) ?? [];
  });

  const allExpanded = computed(() => {
    const entries = outline();
    return entries.length > 0 && entries.every((entry) => entry.node.expanded);
  });

  const headerTitle = computed(() => {
    if (props.nav.kind === "project" && props.nav.linkedNode !== null) {
      workspaceRevision();
      return workspaceInstance()?.catalogNode(props.nav.linkedNode)?.title ?? "";
    }
    return "目录";
  });

  const rootParentId = (): number | null =>
    props.nav.kind === "project" ? props.nav.linkedNode : null;

  const clearDrag = () => {
    dragSeq += 1;
    draggingNodeId.set(null);
    dropTarget.set(null);
  };

  const enterDrag = (draggedId: number) => {
    dragSeq += 1;
    draggingNodeId.set(draggedId);
  };

  const scheduleLeaveClear = () => {
    const seq = dragSeq;
    queueMicrotask(() => {
      if (dragSeq === seq) {
        draggingNodeId.set(null);
      }
    });
  };

  const commitPendingCreate = (raw: string) => {
    const item = pending();
    if (!item) return;
    const trimmed = raw.trim();
    if (!trimmed) return;
    const ws = requireWorkspace();
    const parent = item.parentId ?? rootParentId();
    if (item.kind === "document") {
      const created = ws.createDocument(props.bookId, parent, trimmed);
      createDraft.set("");
      pending.set(null);
      dismissOverlay();
      if (props.nav.kind === "book") {
        openOrFocus({ kind: "document", id: created.id });
      } else {
        setTabProjectDocument(created.id);
      }
      const targetTabId = activeTab().id;
      const outcome = ws.acquireEditorLock(targetTabId, created.id);
      if (outcome.outcome === "granted") {
        setTabEditingDocument(targetTabId, created.id);
      }
      return;
    }
    if (parent !== null) ws.setCatalogNodeExpanded(parent, true);
    ws.createCatalogNode(props.bookId, parent, trimmed);
    createDraft.set("");
    pending.set(null);
  };

  const pendingMeta = computed(() => {
    const item = pending();
    if (!item) return { label: "", placeholder: "" };
    const ws = workspaceInstance();
    const entries = outline();
    const parent = item.parentId ?? rootParentId();
    if (item.kind === "document") {
      if (parent !== null) {
        const name = resolveNodeTitle(ws, entries, parent);
        return { label: "新建文档", placeholder: `在「${name}」下新建文档，回车创建` };
      }
      return { label: "新建文档", placeholder: "在目录顶部新建文档，回车创建" };
    }
    if (parent !== null) {
      const name = resolveNodeTitle(ws, entries, parent);
      return { label: "新建子分组", placeholder: `在「${name}」下新建分组，回车创建` };
    }
    return { label: "新建分组", placeholder: "在目录顶部新建分组，回车创建" };
  });

  const trashNode = (nodeId: number) => {
    if (openMenuNodeId() === nodeId) openMenuNodeId.set(null);
    const ws = requireWorkspace();
    const entries = ws.catalogOutline(props.bookId);
    const affectedDocIds = subtreeDocumentIds(entries, nodeId);
    ws.trashCatalogNode(nodeId);
    fallbackTabsForTrashedNodes(props.bookId, affectedDocIds);
  };

  const locateCurrent = () => {
    if (props.focus.kind !== "document") return;
    const ws = workspaceInstance();
    if (!ws) return;
    filter.set("");
    const node = ws.catalogNodeOfDocument(props.focus.documentId);
    if (!node) return;
    const ancestors = ancestorIds(untracked(outline), node.id);
    for (const ancestorId of ancestors) {
      ws.setCatalogNodeExpanded(ancestorId, true);
    }
    ws.setCatalogNodeExpanded(node.id, true);
    const targetId = node.id;
    requestAnimationFrame(() => {
      const rows = untracked(visible);
      const index = rows.findIndex((entry) => entry.node.id === targetId);
      if (index >= 0) {
        listRef?.scrollToIndex({ index, viewPosition: 0.5, animated: false });
      }
    });
  };

  return (
    <View
      testID={props.testID}
      class={`h-full min-h-0 flex-col border-r border-border-subtle bg-panel-subtle ${
        props.class ?? ""
      }`}
    >
      <View class="flex-row items-center gap-1 px-2 py-2">
        <BookSwitcher bookId={props.bookId} />
        <Menu
          open={bookMenuOpen()}
          onOpenChange={(e) => bookMenuOpen.set(e.open)}
          popupClass="w-[196px]"
          trigger={
            <PanelIconButton
              testID="book-more-menu"
              icon="more"
              label="知识库菜单"
              selected={bookMenuOpen()}
              hasPopup={true}
              expanded={bookMenuOpen()}
            />
          }
        >
          <MenuItem
            label="导入 Markdown / 文本…"
            onSelect={() => {
              bookMenuOpen.set(false);
              runImportIntoBook();
            }}
          />
          <MenuItem
            label="管理知识库信息"
            onSelect={() => {
              bookMenuOpen.set(false);
              dismissOverlay();
              openOrFocus({ kind: "book", id: props.bookId });
            }}
          />
          <MenuSeparator />
          <MenuItem
            label="导出知识库 (Markdown)…"
            onSelect={() => {
              bookMenuOpen.set(false);
              const name = workspaceInstance()?.knowledgeBase(props.bookId)?.name ?? "知识库";
              void exportKnowledgeBaseFolder(props.bookId, name, "md", (msg) => notice.set(msg));
            }}
          />
          <MenuItem
            label="导出知识库 (HTML)…"
            onSelect={() => {
              bookMenuOpen.set(false);
              const name = workspaceInstance()?.knowledgeBase(props.bookId)?.name ?? "知识库";
              void exportKnowledgeBaseFolder(props.bookId, name, "html", (msg) => notice.set(msg));
            }}
          />
          <MenuSeparator />
          <MenuDangerItem
            label="移入回收站"
            onSelect={() => {
              bookMenuOpen.set(false);
              const ws = requireWorkspace();
              const bookDocIds = new Set(
                outline()
                  .map((e) => e.node.documentId)
                  .filter((id): id is number => id !== null),
              );
              if (ws.editorLocks().some((lock) => bookDocIds.has(lock.documentId))) {
                notice.set("请先完成该知识库内文档的编辑后再移入回收站");
                return;
              }
              ws.trashKnowledgeBase(props.bookId);
              fallbackTabsForTrashedBook(props.bookId);
            }}
          />
        </Menu>
        <PanelIconButton icon="close" label="收起目录" onPress={props.onClose} />
      </View>
      <If when={notice()}>
        {(msg) => (
          <View class="px-2 pb-1">
            <Text
              role="status"
              class={`text-xs ${msg().startsWith("已") ? "text-fg-body" : "text-danger"}`}
            >
              {msg()}
            </Text>
          </View>
        )}
      </If>

      <View class="px-2 pb-2">
        <If
          when={pending() !== null}
          else={
            <View class="flex-row items-center gap-1">
              <Input
                testID="catalog-filter"
                placeholder="筛选目录"
                accessibilityLabel="筛选目录"
                autoCorrect={false}
                spellCheck={false}
                value={filter()}
                class="min-w-0 flex-1"
                onChange={(e) => filter.set(e.value)}
              />
              <Menu
                open={newMenuOpen()}
                onOpenChange={(e) => newMenuOpen.set(e.open)}
                popupClass="w-[200px]"
                trigger={
                  <PanelIconButton
                    testID="catalog-new"
                    icon="plus"
                    label="新建"
                    selected={newMenuOpen()}
                    hasPopup={true}
                    expanded={newMenuOpen()}
                  />
                }
              >
                <MenuItem
                  label="在顶部新建文档"
                  onSelect={() => {
                    newMenuOpen.set(false);
                    pending.set({ kind: "document", parentId: null });
                  }}
                />
                <MenuItem
                  label="在顶部新建分组"
                  onSelect={() => {
                    newMenuOpen.set(false);
                    pending.set({ kind: "group", parentId: null });
                  }}
                />
                <MenuSeparator />
                <MenuItem
                  label="从模板新建…"
                  onSelect={() => {
                    newMenuOpen.set(false);
                    openCreate("templates");
                  }}
                />
                <MenuItem
                  label="导入 Markdown / 文本…"
                  onSelect={() => {
                    newMenuOpen.set(false);
                    runImportIntoBook();
                  }}
                />
              </Menu>
            </View>
          }
        >
          <View class="flex-col gap-1">
            <Text class="text-xs text-fg-muted">{pendingMeta().label}</Text>
            <View class="flex-row items-center gap-1">
              <SubmitField
                ref={(node) => (createRef = node)}
                accessibilityLabel={pendingMeta().placeholder}
                placeholder={pendingMeta().placeholder}
                autoFocus={true}
                value={createDraft()}
                class="min-w-0 flex-1"
                onChange={(e) => createDraft.set(e.value)}
                onSubmit={commitPendingCreate}
              />
              <Button
                testID="catalog-create"
                variant="positive"
                size="sm"
                label="创建"
                onPress={() => {
                  createRef?.commitComposition?.();
                  commitPendingCreate(createDraft());
                }}
              />
              <PanelIconButton
                icon="close"
                label="取消创建"
                onPress={() => {
                  pending.set(null);
                  createDraft.set("");
                }}
              />
            </View>
          </View>
        </If>
      </View>

      <View class="flex-col gap-0.5 px-2">
        <HomeRow
          bookId={props.bookId}
          focus={props.focus}
          nav={props.nav}
          onDismissOverlay={dismissOverlay}
        />
        <View class="flex-row items-center gap-1">
          <Text class="min-w-0 flex-1 text-xs text-fg-muted">{headerTitle()}</Text>
          <If when={props.focus.kind === "document"} else={<View class="w-6.5" />}>
            <PanelIconButton icon="locate" label="定位当前文档" onPress={locateCurrent} />
          </If>
          <PanelIconButton
            icon={allExpanded() ? "collapseAll" : "expandAll"}
            label={allExpanded() ? "全部收起" : "全部展开"}
            onPress={() => requireWorkspace().setCatalogExpandedAll(props.bookId, !allExpanded())}
          />
        </View>
      </View>

      <List
        ref={(node) => (listRef = node)}
        testID="catalog-tree"
        each={visible()}
        keyExtractor={(entry) => String(entry.node.id)}
        estimatedItemSize={32}
        role="tree"
        accessibilityLabel="知识库目录"
        contentClass="p-2 gap-0.5"
        fadingEdgeLength={{
          start: 12,
          end: trashedNodes().length > 0 ? 0 : 12,
        }}
        class="min-h-0 flex-1"
        canDrop={(value) => isCatalogNodeDrag(value) && value.bookId === props.bookId}
        onDragEnter={(e) => {
          if (isCatalogNodeDrag(e.value)) {
            enterDrag(e.value.nodeId);
          }
          dropTarget.set(null);
        }}
        onDragLeave={() => scheduleLeaveClear()}
        onDrop={() => clearDrag()}
        empty={
          <If when={outline().length === 0}>
            <EmptyState
              title="这本书还没有目录"
              hint="用上方「新建」在顶部添加第一篇文档"
              class="px-2 py-8"
            />
          </If>
        }
      >
        {(entry) => (
          <CatalogRow
            bookId={props.bookId}
            focus={props.focus}
            nav={props.nav}
            filtering={() => filter().length > 0}
            entry={entry}
            outline={outline}
            parentIds={parentIds}
            renamingId={renamingId}
            renameDraft={(id) => renameDrafts()[id] ?? ""}
            draggingNodeId={draggingNodeId}
            dropTarget={dropTarget}
            openMenuNodeId={openMenuNodeId}
            onMenuOpenChange={(id, open) => {
              if (open) openMenuNodeId.set(id);
              else if (openMenuNodeId() === id) openMenuNodeId.set(null);
            }}
            onSetRenameDraft={(id, text) =>
              renameDrafts.update((prev) => ({ ...prev, [id]: text }))
            }
            onStartChildDoc={(parentId) => pending.set({ kind: "document", parentId })}
            onStartChildGroup={(parentId) => pending.set({ kind: "group", parentId })}
            onStartRename={(id, currentTitle) => {
              if (openMenuNodeId() === id) openMenuNodeId.set(null);
              renameDrafts.update((prev) => ({ ...prev, [id]: currentTitle }));
              renamingId.set(id);
            }}
            onCommitRename={(id, text) => {
              if (id === 0 || text.trim().length === 0) return;
              requireWorkspace().renameCatalogNode(id, text);
              renameDrafts.update((prev) => {
                const next = { ...prev };
                delete next[id];
                return next;
              });
              if (renamingId() === id) renamingId.set(null);
            }}
            onCancelRename={(id) => {
              renameDrafts.update((prev) => {
                const next = { ...prev };
                delete next[id];
                return next;
              });
              if (renamingId() === id) renamingId.set(null);
            }}
            onDuplicateDoc={(docId) => {
              openMenuNodeId.set(null);
              try {
                const copy = requireWorkspace().duplicateDocument(docId);
                dismissOverlay();
                if (props.nav.kind === "book") {
                  openOrFocus({ kind: "document", id: copy.id });
                } else {
                  setTabProjectDocument(copy.id);
                }
              } catch (err) {
                notice.set(`复制失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
              }
            }}
            onRequestMoveDoc={(docId, title) => {
              openMenuNodeId.set(null);
              moveTarget.set({ docId, title });
            }}
            onExportDoc={(docId, title, format) => {
              openMenuNodeId.set(null);
              void exportDocumentFile(docId, title, format, (msg) => notice.set(msg));
            }}
            onTrashNode={trashNode}
            onDragEnterNode={enterDrag}
            onDragOverNode={(draggedId, targetId, zone) => {
              enterDrag(draggedId);
              dropTarget.set({ nodeId: targetId, zone });
            }}
            onDragLeaveNode={(targetId) => {
              if (dropTarget()?.nodeId === targetId) {
                dropTarget.set(null);
              }
              scheduleLeaveClear();
            }}
            onDropOnNode={(draggedId, targetId, zone) => {
              const entries = untracked(outline);
              if (
                canDropCatalogNode(
                  { kind: "kanon-catalog-node", bookId: props.bookId, nodeId: draggedId },
                  props.bookId,
                  targetId,
                  entries,
                )
              ) {
                commitCatalogDrop(requireWorkspace(), entries, draggedId, {
                  nodeId: targetId,
                  zone,
                });
              }
              clearDrag();
            }}
            onDismissOverlay={dismissOverlay}
          />
        )}
      </List>

      <If when={trashedNodes().length > 0}>
        <View class="flex-col gap-1 border-t border-border-subtle p-2">
          <SectionHeading label="最近删除" />
          <Text class="text-xs text-fg-muted">恢复会带回它的整个子树</Text>
          <Each of={trashedNodes()} key={(node) => node.id}>
            {(node) => (
              <View class="flex-row items-center gap-2 px-2 py-1">
                <Icon
                  name={node().documentId !== null ? "document" : "folder"}
                  size={13}
                  color="fg-muted"
                />
                <Text style={{ numberOfLines: 1 }} class="min-w-0 flex-1 text-xs text-fg-muted">
                  {node().title}
                </Text>
                <BareButton
                  accessibilityLabel={`恢复 ${node().title}`}
                  onPress={() => requireWorkspace().restoreCatalogNode(node().id)}
                  class="rounded-(--radius-row) px-2 py-1 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Text class="text-xs text-info">恢复</Text>
                </BareButton>
              </View>
            )}
          </Each>
        </View>
      </If>
      <DialogCard
        open={moveTarget() !== null}
        title="移动到其他知识库"
        description={
          moveTarget() ? `选择「${moveTarget()!.title}」的目标知识库。` : "选择目标知识库。"
        }
        onOpenChange={(open) => {
          if (!open) moveTarget.set(null);
        }}
        footer={<Button variant="ghost" label="取消" onPress={() => moveTarget.set(null)} />}
      >
        <If
          when={otherBooks().length > 0}
          else={<Text class="text-sm text-fg-muted">暂无其他知识库</Text>}
        >
          <View class="gap-1.5">
            <Each of={otherBooks()} key={(kb) => kb.id}>
              {(kb) => (
                <Button
                  variant="soft"
                  label={kb().name}
                  accessibilityLabel={`移动到 ${kb().name}`}
                  class="justify-start"
                  onPress={() => {
                    const target = moveTarget();
                    moveTarget.set(null);
                    if (!target) return;
                    try {
                      notice.set(null);
                      requireWorkspace().moveDocumentToBook(target.docId, kb().id);
                      dismissOverlay();
                      openOrFocus({ kind: "document", id: target.docId });
                    } catch (err) {
                      notice.set(`移动失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
                    }
                  }}
                />
              )}
            </Each>
          </View>
        </If>
      </DialogCard>
    </View>
  );
}
