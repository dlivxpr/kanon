import { computed, signal, View, windowSize } from "nsh";

import { DocumentPage } from "../document";
import {
  activeTab,
  isSidebarDrawerOpen,
  PANEL_DRAWER_BREAKPOINT,
  panelDrawerOpen,
  SIDEBAR_DRAWER_BREAKPOINT,
  setTabCatalogHidden,
  tabEditingDocument,
  topModalOpen,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import { Button, Sheet } from "../ui";
import { BookHome } from "./book-home";
import { CatalogSidebar } from "./catalog-sidebar";
import type { CatalogFocus, CatalogNav } from "./tree";

/** Width of the inner Knowledge Base catalog sidebar in points. */
export const CATALOG_W = 252;

/** Compact button shown when the catalog sidebar is collapsed or on narrow viewports. */
export function CatalogReopen(props: { onOpen: () => void }) {
  return (
    <View class="flex-row items-center px-3 py-2">
      <Button
        variant="soft"
        icon="listView"
        label="目录"
        accessibilityLabel="展开目录"
        onPress={props.onOpen}
      />
    </View>
  );
}

/**
 * Responsive two-pane shell pairing `CatalogSidebar` with either `BookHome`
 * or the TSX `DocumentPage` (`<DocumentCanvas />`).
 */
export function BookShell(props: {
  tabId: number;
  bookId: number;
  focus: CatalogFocus;
  nav: CatalogNav;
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
        <CatalogSidebar
          testID="catalog-inline"
          bookId={props.bookId}
          focus={props.focus}
          nav={props.nav}
          class="w-[252px] shrink-0"
          onClose={closeCatalog}
        />
      </If>

      <View class="relative min-h-0 min-w-0 flex-1 flex-col">
        <If when={narrow() || hidden()}>
          <CatalogReopen onOpen={reopenCatalog} />
        </If>

        <If
          when={props.focus.kind === "document" ? props.focus.documentId : null}
          else={
            <BookHome
              bookId={props.bookId}
              scope={props.nav.kind === "project" ? props.nav.linkedNode : null}
              nav={props.nav}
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

        <Sheet
          side="left"
          open={narrow() && drawer()}
          title="目录"
          autoFocus={false}
          scrim={true}
          closeOnEscape={!outerOverlayOpen()}
          popupClass="w-[252px] bg-panel-bg"
          onOpenChange={(open) => {
            if (!open) drawer.set(false);
          }}
        >
          <CatalogSidebar
            testID="catalog-overlay"
            bookId={props.bookId}
            focus={props.focus}
            nav={props.nav}
            overlay={true}
            class="min-h-0 w-[252px] flex-1"
            onClose={closeCatalog}
          />
        </Sheet>
      </View>
    </View>
  );
}

/**
 * Route wrapper for `document` routes: resolves the Document's owning
 * Knowledge Base (ADR-0001) and mounts `DocumentPage` inside `BookShell`.
 */
export function DocumentBookShell(props: { tabId: number; documentId: number }) {
  const bookId = computed<number | null>(() => {
    workspaceRevision();
    return workspaceInstance()?.document(props.documentId)?.bookId ?? null;
  });

  return (
    <If
      when={bookId()}
      else={
        <DocumentPage
          tabId={props.tabId}
          documentId={props.documentId}
          editOnOpen={tabEditingDocument(props.tabId) === props.documentId}
        />
      }
    >
      {(id) => (
        <BookShell
          tabId={props.tabId}
          bookId={id()}
          focus={{ kind: "document", documentId: props.documentId }}
          nav={{ kind: "book" }}
        />
      )}
    </If>
  );
}
