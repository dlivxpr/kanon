import { computed, signal, Text, View, windowSize } from "nsh";

import { DocumentPage } from "../document";
import {
  BookHome,
  CatalogReopen,
  CatalogSidebar,
  type CatalogFocus,
} from "../kb";
import {
  activeTab,
  isSidebarDrawerOpen,
  openOrFocus,
  PANEL_DRAWER_BREAKPOINT,
  panelDrawerOpen,
  requireWorkspace,
  setTabCatalogHidden,
  SIDEBAR_DRAWER_BREAKPOINT,
  tabEditingDocument,
  topModalOpen,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import { Button, DrawerBackdrop, DrawerShell, Icon } from "../ui";
import {
  resolveProjectLinkStatus,
  visibleProjectDocument,
  type ProjectLinkStatus,
} from "./helpers";

function UnboundDocuments(props: { projectId: number }) {
  const name = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.project(props.projectId)?.name ?? "";
  });

  return (
    <View class="flex-1 items-center justify-center p-5">
      <View class="max-w-[420px] flex-col items-center gap-3">
        <Text role="header" class="text-lg font-semibold text-fg-primary">
          还没有关联知识库
        </Text>
        <Text class="text-xs text-fg-muted">
          项目本身不存放文档：把项目关联到一本知识库或其中一个目录分组，这里就会出现项目的文档树。
        </Text>
        <View class="flex-row gap-2">
          <Button
            testID="project-bind"
            variant="primary"
            label="绑定已有知识库"
            onPress={() => openOrFocus({ kind: "projectEditor", id: props.projectId })}
          />
          <Button
            testID="project-bind-new-book"
            variant="soft"
            label="一键创建同名知识库"
            onPress={() => requireWorkspace().bindNewBook(props.projectId)}
          />
        </View>
        <Text class="text-[11px] text-fg-muted">
          {`将创建与项目同名的知识库「${name()}」`}
        </Text>
      </View>
    </View>
  );
}

function TrashedLinkNotice(props: {
  projectId: number;
  status: () => Extract<ProjectLinkStatus, { kind: "trashed" }>;
}) {
  const bookInTrash = () => props.status().bookInTrash;
  const heading = () =>
    bookInTrash()
      ? `关联知识库「${props.status().name}」在回收站中`
      : `关联目录「${props.status().name}」在回收站中`;

  const restore = () => {
    const ws = requireWorkspace();
    const target = props.status().target;
    if (bookInTrash()) {
      ws.restoreKnowledgeBase(target.bookId);
    } else if (target.groupNodeId !== null) {
      ws.restoreCatalogNode(target.groupNodeId);
    }
  };

  return (
    <View class="flex-1 items-center justify-center p-5">
      <View class="max-w-[460px] flex-col items-center gap-3 rounded-(--radius-card) border border-warning bg-card px-5 py-4">
        <Icon name="warning" size={28} color="warning" />
        <Text role="header" class="text-base font-semibold text-fg-primary">
          {heading()}
        </Text>
        <Text class="text-xs text-fg-muted">
          项目仍保持绑定。恢复关联位置后可继续新建文档，也可以改绑到其他知识库或目录分组。
        </Text>
        <View class="flex-row gap-2">
          <Button
            testID="project-restore-node"
            variant="positive"
            label={bookInTrash() ? "恢复知识库" : "恢复目录"}
            onPress={restore}
          />
          <Button
            testID="project-rebind"
            variant="soft"
            label="改绑"
            onPress={() => openOrFocus({ kind: "projectEditor", id: props.projectId })}
          />
        </View>
      </View>
    </View>
  );
}

function BoundDocuments(props: {
  tabId: number;
  projectId: number;
  bookId: () => number;
  groupNodeId: () => number | null;
}) {
  const drawer = signal(false);
  const narrow = () => windowSize().width < PANEL_DRAWER_BREAKPOINT;
  const hidden = () => activeTab().catalogHidden;

  const outerOverlayOpen = () => {
    const width = windowSize().width;
    return (
      topModalOpen() ||
      isSidebarDrawerOpen(width) ||
      (width < PANEL_DRAWER_BREAKPOINT && panelDrawerOpen()) ||
      (width < SIDEBAR_DRAWER_BREAKPOINT && isSidebarDrawerOpen(width))
    );
  };

  const openDoc = computed<number | null>(() => {
    workspaceRevision();
    const tab = activeTab();
    if (tab.id !== props.tabId) return null;
    return visibleProjectDocument(workspaceInstance(), tab.projectDoc);
  });

  const focus = computed<CatalogFocus>(() => {
    const docId = openDoc();
    return docId !== null ? { kind: "document", documentId: docId } : { kind: "home" };
  });

  const catalogKey = computed(
    () => `${props.bookId()}:${props.groupNodeId() ?? "root"}:${openDoc() ?? "home"}`,
  );

  const closeCatalog = () => {
    if (narrow()) {
      drawer.set(false);
    } else {
      setTabCatalogHidden(true);
    }
  };

  const reopenCatalog = () => {
    if (narrow()) {
      drawer.set(true);
    } else {
      setTabCatalogHidden(false);
    }
  };

  return (
    <View class="min-h-0 min-w-0 flex-1 flex-row">
      <If when={!narrow() && !hidden()}>
        <Each of={[catalogKey()]} key={(k) => k}>
          {() => (
            <CatalogSidebar
              testID="catalog-inline"
              bookId={props.bookId()}
              focus={focus()}
              nav={{ kind: "project", linkedNode: props.groupNodeId() }}
              class="w-[252px] shrink-0"
              onClose={closeCatalog}
            />
          )}
        </Each>
      </If>

      <View class="relative min-h-0 min-w-0 flex-1 flex-col">
        <If when={narrow() || hidden()}>
          <CatalogReopen onOpen={reopenCatalog} />
        </If>

        <If
          when={openDoc()}
          else={
            <BookHome
              bookId={props.bookId()}
              scope={props.groupNodeId()}
              nav={{ kind: "project", linkedNode: props.groupNodeId() }}
            />
          }
        >
          {(docId) => (
            <DocumentPage
              tabId={props.tabId}
              documentId={docId()}
              editOnOpen={tabEditingDocument(props.tabId) === docId()}
            />
          )}
        </If>

        <If when={narrow() && drawer()}>
          <DrawerShell
            escapeEnabled={!outerOverlayOpen()}
            onEscape={() => drawer.set(false)}
          >
            <DrawerBackdrop label="关闭目录" scrim={true} onPress={closeCatalog} />
            <Each of={[catalogKey()]} key={(k) => k}>
              {() => (
                <CatalogSidebar
                  testID="catalog-overlay"
                  bookId={props.bookId()}
                  focus={focus()}
                  nav={{ kind: "project", linkedNode: props.groupNodeId() }}
                  overlay={true}
                  class="w-[252px] shrink-0 shadow-lg"
                  onClose={closeCatalog}
                />
              )}
            </Each>
          </DrawerShell>
        </If>
      </View>
    </View>
  );
}

/**
 * Linked Documents sub-view reusing `CatalogSidebar`, `BookHome`, and
 * `DocumentPage` directly under ADR-0001: single Knowledge Base ownership,
 * Trash recovery prompts, and clean unbind after permanent deletion.
 */
export function ProjectDocuments(props: { tabId: number; projectId: number }) {
  const linkStatus = computed<ProjectLinkStatus>(() => {
    workspaceRevision();
    return resolveProjectLinkStatus(workspaceInstance(), props.projectId);
  });

  return (
    <View class="min-h-0 min-w-0 flex-1 flex-col">
      <If when={linkStatus().kind === "unbound"}>
        <UnboundDocuments projectId={props.projectId} />
      </If>

      <If when={linkStatus().kind === "trashed"}>
        <TrashedLinkNotice
          projectId={props.projectId}
          status={() =>
            linkStatus() as Extract<ProjectLinkStatus, { kind: "trashed" }>
          }
        />
      </If>

      <If when={linkStatus().kind === "bound"}>
        <BoundDocuments
          tabId={props.tabId}
          projectId={props.projectId}
          bookId={() =>
            linkStatus().kind === "bound"
              ? (linkStatus() as Extract<ProjectLinkStatus, { kind: "bound" }>).target
                  .bookId
              : 0
          }
          groupNodeId={() =>
            linkStatus().kind === "bound"
              ? (linkStatus() as Extract<ProjectLinkStatus, { kind: "bound" }>).target
                  .groupNodeId
              : null
          }
        />
      </If>
    </View>
  );
}
