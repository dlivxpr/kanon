import { type JSX } from "nsh";

import { CalendarView } from "../calendar";
import { FavoritesView, TagsView, TrashView } from "../collections";
import { BookShell, DocumentBookShell, KbShelfView } from "../kb";
import { ProjectEditorView, ProjectView } from "../projects";
import { QuickNotesView } from "../quick-notes";
import { SettingsView } from "../settings";
import { type Route } from "../store";
import { TasksView } from "../tasks";
import { TodayView } from "../today";
import { UpcomingView } from "../upcoming";
import { StartView } from "./start";

export interface RouteRenderContext {
  tabId: number;
  route: Route;
}

export type RouteRenderer = (ctx: RouteRenderContext) => JSX.Element;

/**
 * Route dispatch map for the pure-TSX workbench shell.
 *
 * All 17 workbench routes render directly in TSX (zero legacy Rust route
 * wrappers remain in the live application).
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
  project: (ctx) => (
    <If when={ctx.route.kind === "project" ? ctx.route.id : null}>
      {(id) => <ProjectView tabId={ctx.tabId} projectId={id()} />}
    </If>
  ),
  projectEditor: (ctx) => (
    <ProjectEditorView editingId={ctx.route.kind === "projectEditor" ? ctx.route.id : null} />
  ),
  trash: () => <TrashView />,
  settings: () => <SettingsView />,
};

/** Renders the active workbench route from `ROUTE_RENDERERS`. */
export function RouteOutlet(props: RouteRenderContext): JSX.Element {
  const outletKey = () => {
    // Keep TagsView mounted across `tags` <-> `tag` switches so detail state updates reactively.
    if (props.route.kind === "tag") return "tags";
    return props.route.kind;
  };

  return (
    <Each of={[outletKey()]} key={(k) => k}>
      {(k) => ROUTE_RENDERERS[k()](props)}
    </Each>
  );
}
