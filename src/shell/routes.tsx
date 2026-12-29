import { LegacyRouteView } from "kanon-native";
import { computed, type JSX } from "nsh";

import {
  activeTab,
  openCreate,
  openOrFocus,
  openTab,
  outlineRequest,
  panelOpen,
  setTabCatalogHidden,
  setTabEditingDocument,
  setTabProjectDocument,
  setTabProjectSection,
  setTabSelectedDate,
  settingsPage,
  tabEditingDocument,
  workspaceId,
  type CreateMode,
  type ProjectSection,
  type Route,
} from "../store";
import { CalendarView } from "../calendar";
import { FavoritesView, TagsView, TrashView } from "../collections";
import { BookShell, DocumentBookShell, KbShelfView } from "../kb";
import { QuickNotesView } from "../quick-notes";
import { SettingsView } from "../settings";
import { TasksView } from "../tasks";
import { TodayView } from "../today";
import { UpcomingView } from "../upcoming";
import { StartView } from "./start";
import { openTaskDetail } from "./task-row";

export interface RouteRenderContext {
  tabId: number;
  route: Route;
}

export type RouteRenderer = (ctx: RouteRenderContext) => JSX.Element;

function routeEntityId(route: Route): number | null {
  switch (route.kind) {
    case "quickNote":
    case "tag":
    case "book":
    case "document":
    case "project":
      return route.id;
    case "projectEditor":
      return route.id;
    default:
      return null;
  }
}

function decodeEmittedRoute(kind: string, entityId: number | null): Route {
  switch (kind) {
    case "start":
      return { kind: "start" };
    case "today":
      return { kind: "today" };
    case "upcoming":
      return { kind: "upcoming" };
    case "tasks":
      return { kind: "tasks" };
    case "calendar":
      return { kind: "calendar" };
    case "quickNotes":
      return { kind: "quickNotes" };
    case "quickNote":
      return entityId !== null ? { kind: "quickNote", id: entityId } : { kind: "quickNotes" };
    case "favorites":
      return { kind: "favorites" };
    case "tags":
      return { kind: "tags" };
    case "tag":
      return entityId !== null ? { kind: "tag", id: entityId } : { kind: "tags" };
    case "knowledgeBases":
      return { kind: "knowledgeBases" };
    case "book":
      return entityId !== null ? { kind: "book", id: entityId } : { kind: "knowledgeBases" };
    case "document":
      return entityId !== null ? { kind: "document", id: entityId } : { kind: "knowledgeBases" };
    case "project":
      return entityId !== null ? { kind: "project", id: entityId } : { kind: "tasks" };
    case "projectEditor":
      return { kind: "projectEditor", id: entityId };
    case "trash":
      return { kind: "trash" };
    case "settings":
      return { kind: "settings" };
    default:
      return { kind: "today" };
  }
}

function decodeCreateMode(mode: string): CreateMode {
  switch (mode) {
    case "task":
    case "book":
    case "document":
    case "templates":
      return mode;
    default:
      return "menu";
  }
}

function decodeProjectSection(section: string): ProjectSection {
  switch (section) {
    case "tasks":
    case "board":
    case "documents":
      return section;
    default:
      return "overview";
  }
}

/** Temporary Rust wrapper for any unmigrated route during hybrid migration (#64–#69). */
export function LegacyRouteHost(props: { tabId: number; route: Route }): JSX.Element {
  const wsId = () => workspaceId();
  const encodedOutline = () => {
    const req = outlineRequest();
    return req ? `${req.tabId}:${req.ordinal}:${req.nonce}` : null;
  };

  return (
    <If when={wsId() !== null}>
      <LegacyRouteView
        class="flex-1"
        workspaceId={wsId()!}
        tabId={props.tabId}
        routeKind={props.route.kind}
        entityId={routeEntityId(props.route)}
        selectedDate={activeTab().selectedDate}
        projectSection={activeTab().projectSection}
        settingsPage={props.route.kind === "settings" ? settingsPage() : null}
        outlineJump={encodedOutline()}
        panelOpen={panelOpen()}
        editOnOpen={
          props.route.kind === "document" &&
          tabEditingDocument(props.tabId) === props.route.id
        }
        onNavigate={(e) => {
          const target = decodeEmittedRoute(e.routeKind, e.entityId ?? null);
          if (e.newTab) {
            openTab(target);
          } else {
            openOrFocus(target);
          }
        }}
        onOpenTask={(e) => openTaskDetail(e.taskId)}
        onOpenCreate={(e) => openCreate(decodeCreateMode(e.mode))}
        onSelectDate={(e) => setTabSelectedDate(e.date)}
        onProjectSection={(e) => {
          const section = decodeProjectSection(e.section);
          if (section === "documents") {
            setTabProjectDocument(e.documentId ?? null);
          } else {
            setTabProjectSection(section);
          }
        }}
        onCatalogHidden={(e) => setTabCatalogHidden(e.hidden)}
        onEditingChanged={(e) => {
          setTabEditingDocument(props.tabId, e.editing ? e.documentId : null);
        }}
      />
    </If>
  );
}

const renderLegacy: RouteRenderer = (ctx) => (
  <LegacyRouteHost tabId={ctx.tabId} route={ctx.route} />
);

/**
 * Route dispatch map for the TSX workbench shell.
 *
 * Parallel migration tickets (#64 Document, #65 Today/Upcoming/Tasks,
 * #66 Quick Notes/Calendar, #67 Collections/Settings, #68 KB, #69 Projects)
 * replace their own route entries here without conflicting with each other.
 */
export const ROUTE_RENDERERS: Record<Route["kind"], RouteRenderer> = {
  start: () => <StartView />,
  today: () => <TodayView />,
  upcoming: () => <UpcomingView />,
  tasks: () => <TasksView />,
  calendar: () => <CalendarView />,
  quickNotes: () => <QuickNotesView />,
  quickNote: (ctx) => (
    <QuickNotesView focusedId={ctx.route.kind === "quickNote" ? ctx.route.id : null} />
  ),
  favorites: () => <FavoritesView />,
  tags: () => <TagsView />,
  tag: () => <TagsView />,
  knowledgeBases: () => <KbShelfView />,
  book: (ctx) => (
    <If when={ctx.route.kind === "book" ? ctx.route.id : null}>
      {(id) => (
        <BookShell
          tabId={ctx.tabId}
          bookId={id()}
          focus={{ kind: "home" }}
          nav={{ kind: "book" }}
        />
      )}
    </If>
  ),
  document: (ctx) => (
    <If when={ctx.route.kind === "document" ? ctx.route.id : null}>
      {(id) => <DocumentBookShell tabId={ctx.tabId} documentId={id()} />}
    </If>
  ),
  project: renderLegacy,
  projectEditor: renderLegacy,
  trash: () => <TrashView />,
  settings: () => <SettingsView />,
};

/** Renders the active workbench route from `ROUTE_RENDERERS`, keeping `LegacyRouteHost` mounted across legacy routes. */
export function RouteOutlet(props: RouteRenderContext): JSX.Element {
  const nonLegacyKind = computed<Route["kind"] | null>(() => {
    const renderer = ROUTE_RENDERERS[props.route.kind];
    if (renderer === renderLegacy) return null;
    // Keep TagsView mounted across `tags` <-> `tag` switches so detail state updates reactively.
    if (props.route.kind === "tag") return "tags";
    return props.route.kind;
  });

  return (
    <If
      when={nonLegacyKind() !== null}
      else={<LegacyRouteHost tabId={props.tabId} route={props.route} />}
    >
      <Each of={nonLegacyKind() ? [nonLegacyKind()!] : []} key={(k) => k}>
        {(k) => ROUTE_RENDERERS[k()](props)}
      </Each>
    </If>
  );
}
