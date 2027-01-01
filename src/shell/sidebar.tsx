import type { KnowledgeBaseDto, ProjectDto } from "kanon-native";
import { Scroll, signal, Text, View, windowSize } from "nsh";

import {
  activeRoute,
  isSidebarEffectivelyCollapsed,
  liveKnowledgeBases,
  liveProjects,
  openCreate,
  openOrFocus,
  openTab,
  PREF_OPEN_IN_NEW_TAB,
  preferenceEnabled,
  type Route,
  routeEquals,
  routeIcon,
  routeTitle,
  tabs,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  ChromeButton,
  DURATION_INSTANT_CLASS,
  Hint,
  Icon,
  sideRowMinHeight,
} from "../ui";

export const PRIMARY_NAV: readonly { route: Route; prefKey: string }[] = [
  { route: { kind: "start" }, prefKey: "show_nav_start" },
  { route: { kind: "today" }, prefKey: "show_nav_today" },
  { route: { kind: "upcoming" }, prefKey: "show_nav_upcoming" },
  { route: { kind: "tasks" }, prefKey: "show_nav_tasks" },
  { route: { kind: "calendar" }, prefKey: "show_nav_calendar" },
  { route: { kind: "quickNotes" }, prefKey: "show_nav_notes" },
  { route: { kind: "favorites" }, prefKey: "show_nav_favorites" },
  { route: { kind: "tags" }, prefKey: "show_nav_tags" },
];

const BOTTOM_NAV: readonly Route[] = [{ kind: "trash" }, { kind: "settings" }];

function matchesNavRoute(target: Route, current: Route): boolean {
  if (routeEquals(target, current)) return true;
  if (target.kind === "tags" && current.kind === "tag") return true;
  if (target.kind === "quickNotes" && current.kind === "quickNote") return true;
  return false;
}

function openSidebarRoute(route: Route): void {
  if (preferenceEnabled(PREF_OPEN_IN_NEW_TAB, false)) {
    openTab(route);
  } else {
    openOrFocus(route);
  }
}

function projectOpenCount(projectId: number): number {
  workspaceRevision();
  const ws = workspaceInstance();
  if (!ws) return 0;
  return ws
    .projectTasks(projectId)
    .filter((item) => item.task.status === "todo" || item.task.status === "doing").length;
}

function Brand(props: { collapsed: boolean }) {
  return (
    <View
      class={`flex-row items-center gap-2 px-1 pt-2 pb-4 ${
        props.collapsed ? "justify-center" : ""
      }`}
    >
      <View class="size-8 shrink-0 items-center justify-center rounded-(--radius-row) bg-brand-bg">
        <Icon name="brand" size={21} color="brand-fg" />
      </View>
      <If when={!props.collapsed}>
        <View>
          <Text class="text-xl font-bold text-shell-fg">Kanon</Text>
          <Text class="text-xs text-shell-muted">个人工作区</Text>
        </View>
      </If>
    </View>
  );
}

function SectionToggle(props: { label: string; expanded: boolean; onToggle: () => void }) {
  return (
    <BareButton
      accessibilityLabel={props.label}
      selected={props.expanded}
      onPress={props.onToggle}
      class="min-h-6.5 flex-1 flex-row items-center justify-start gap-1 rounded-(--radius-row) py-0.5 hover:bg-shell-surface focus-visible:outline-2 focus-visible:outline-accent-ink"
    >
      <Icon name={props.expanded ? "down" : "forward"} size={13} color="shell-muted" />
      <Text class="text-xs text-shell-muted">{props.label}</Text>
    </BareButton>
  );
}

function NavRow(props: { route: Route; collapsed: boolean }) {
  const label = () => routeTitle(props.route);
  const iconName = () => routeIcon(props.route);
  const isActive = () => matchesNavRoute(props.route, activeRoute());
  const isOpen = () => tabs().some((tab) => matchesNavRoute(props.route, tab.current));

  return (
    <View
      onAuxClick={(e) => {
        if (e.button === "middle") openTab(props.route);
      }}
    >
      <BareButton
        testID={`nav-${label()}`}
        accessibilityLabel={label()}
        tooltip={props.collapsed ? <Hint label={label()} /> : undefined}
        onPress={() => openOrFocus(props.route)}
        style={{ minHeight: sideRowMinHeight() }}
        class={`flex-row items-center gap-2 rounded-(--radius-row) px-2 py-1 hover:bg-shell-surface-active transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink ${
          props.collapsed ? "justify-center" : "justify-start"
        } ${isActive() ? "bg-shell-surface-active" : "bg-transparent"}`}
      >
        <Icon
          name={iconName()}
          size={16}
          color={isActive() ? "accent-ink" : isOpen() ? "shell-fg" : "shell-muted"}
        />
        <If when={!props.collapsed}>
          <Text
            style={{ numberOfLines: 1 }}
            class={`text-sm ${isOpen() ? "text-shell-fg" : "text-shell-muted"}`}
          >
            {label()}
          </Text>
        </If>
      </BareButton>
    </View>
  );
}

function ProjectRow(props: { project: ProjectDto; collapsed: boolean }) {
  const isActive = () => routeEquals(activeRoute(), { kind: "project", id: props.project.id });
  const openCount = () => projectOpenCount(props.project.id);
  const projectEmoji = () => props.project.emoji?.trim() ?? "";

  return (
    <View
      onAuxClick={(e) => {
        if (e.button === "middle") openTab({ kind: "project", id: props.project.id });
      }}
    >
      <BareButton
        testID="sidebar-project"
        accessibilityLabel={props.project.name}
        onPress={() => openSidebarRoute({ kind: "project", id: props.project.id })}
        class={`min-h-8.5 flex-row items-center justify-start gap-2 rounded-(--radius-row) px-2 py-1 hover:bg-shell-surface-active focus-visible:outline-2 focus-visible:outline-accent-ink ${
          isActive() ? "bg-shell-surface-active" : "bg-transparent"
        }`}
      >
        <If
          when={projectEmoji().length > 0}
          else={
            <View class="w-5 items-center justify-center">
              <Icon
                name="project"
                size={16}
                color="shell-muted"
                testID="sidebar-project-fallback-icon"
              />
            </View>
          }
        >
          <Text class="w-5 text-center text-base">{projectEmoji()}</Text>
        </If>
        <If when={!props.collapsed}>
          <Text style={{ numberOfLines: 1 }} class="min-w-0 flex-1 text-sm text-shell-fg">
            {props.project.name}
          </Text>
        </If>
        <If when={!props.collapsed && openCount() > 0}>
          <Text class="rounded-full bg-shell-surface-active px-1 text-xs text-shell-muted tabular-nums">
            {openCount()}
          </Text>
        </If>
      </BareButton>
    </View>
  );
}

function BookRow(props: { book: KnowledgeBaseDto }) {
  const isActive = () => routeEquals(activeRoute(), { kind: "book", id: props.book.id });

  return (
    <View
      onAuxClick={(e) => {
        if (e.button === "middle") openTab({ kind: "book", id: props.book.id });
      }}
    >
      <BareButton
        accessibilityLabel={props.book.name}
        selected={isActive()}
        onPress={() => openSidebarRoute({ kind: "book", id: props.book.id })}
        class={`min-h-8 flex-row items-center justify-start gap-3 rounded-(--radius-row) px-2 py-1 hover:bg-shell-surface selected:bg-shell-surface-active focus-visible:outline-2 focus-visible:outline-accent-ink ${
          isActive() ? "bg-shell-surface-active" : "bg-transparent"
        }`}
      >
        <Icon name="book" size={16} color="info" />
        <Text style={{ numberOfLines: 1 }} class="text-sm text-shell-fg">
          {props.book.name}
        </Text>
      </BareButton>
    </View>
  );
}

function ProjectsSection(props: { collapsed: boolean }) {
  const expanded = signal(true);
  return (
    <View class="gap-0.5">
      <View class="min-h-6.5 flex-row items-center gap-1 px-2">
        <If when={!props.collapsed}>
          <SectionToggle
            label="项目"
            expanded={expanded()}
            onToggle={() => expanded.update((v) => !v)}
          />
          <ChromeButton
            testID="project-new"
            icon="plus"
            label="新建项目"
            compact={true}
            onPress={() => openOrFocus({ kind: "projectEditor", id: null })}
          />
        </If>
        <If when={props.collapsed}>
          <View class="flex-1 items-center">
            <Icon name="project" size={16} color="shell-muted" />
          </View>
        </If>
      </View>
      <If when={expanded() || props.collapsed}>
        <View class="gap-0.5">
          <Each of={liveProjects()} key={(project) => project.id}>
            {(project) => <ProjectRow project={project()} collapsed={props.collapsed} />}
          </Each>
        </View>
      </If>
    </View>
  );
}

function BooksSection(props: { collapsed: boolean }) {
  const expanded = signal(true);
  return (
    <View class="gap-1">
      <If when={!props.collapsed}>
        <View class="flex-row items-center gap-1 px-2">
          <SectionToggle
            label="知识库"
            expanded={expanded()}
            onToggle={() => expanded.update((v) => !v)}
          />
          <View
            onAuxClick={(e) => {
              if (e.button === "middle") openTab({ kind: "knowledgeBases" });
            }}
          >
            <ChromeButton
              testID="nav-知识库"
              icon="books"
              label="全部知识库"
              compact={true}
              onPress={() => openOrFocus({ kind: "knowledgeBases" })}
            />
          </View>
          <ChromeButton
            testID="nav-new-book"
            icon="plus"
            label="新建知识库"
            compact={true}
            onPress={() => openCreate("book")}
          />
        </View>
      </If>
      <If when={props.collapsed}>
        <View
          class="self-center"
          onAuxClick={(e) => {
            if (e.button === "middle") openTab({ kind: "knowledgeBases" });
          }}
        >
          <ChromeButton
            testID="nav-知识库"
            icon="books"
            label="全部知识库"
            onPress={() => openOrFocus({ kind: "knowledgeBases" })}
          />
        </View>
      </If>
      <If when={expanded() && !props.collapsed}>
        <View class="gap-1">
          <Each of={liveKnowledgeBases()} key={(book) => book.id}>
            {(book) => <BookRow book={book()} />}
          </Each>
        </View>
      </If>
    </View>
  );
}

/** Primary collapsible workbench sidebar (224px / 188px / 56px icon rail). */
export function Sidebar(props: { forceExpanded?: boolean }) {
  const collapsed = () =>
    props.forceExpanded ? false : isSidebarEffectivelyCollapsed(windowSize().width);
  const width = () => {
    if (collapsed()) return 56;
    if (!props.forceExpanded && windowSize().width <= 1200) return 188;
    return 224;
  };

  return (
    <View style={{ width: width() }} class="h-full min-h-0 shrink-0 flex-col gap-1 px-2">
      <Brand collapsed={collapsed()} />
      <Scroll fadingEdgeLength={{ start: 12, end: 0 }} class="min-h-0 flex-1">
        <View class="gap-2">
          <View class="gap-0.5">
            <Each of={PRIMARY_NAV} key={(entry) => entry.prefKey}>
              {(entry) => (
                <If when={preferenceEnabled(entry().prefKey, true)}>
                  <NavRow route={entry().route} collapsed={collapsed()} />
                </If>
              )}
            </Each>
          </View>
          <ProjectsSection collapsed={collapsed()} />
          <BooksSection collapsed={collapsed()} />
        </View>
      </Scroll>
      <View class="gap-0.5 border-t border-shell-border pt-1">
        <Each of={BOTTOM_NAV} key={(route) => route.kind}>
          {(route) => <NavRow route={route()} collapsed={collapsed()} />}
        </Each>
      </View>
    </View>
  );
}
