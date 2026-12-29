import { computed, signal } from "nsh";

import {
  activeTab,
  openCreate,
  openOrFocus,
  openTab,
  reopenLastTab,
  routeTitle,
  searchOpen,
  setSearchOpen,
  togglePinTab,
  workspaceInstance,
  workspaceRevision,
  type CreateMode,
  type Route,
} from "../store";
import { SearchDialog, type CommandItem } from "../ui";
import { openTaskDetail } from "./task-row";

type PaletteTarget =
  | { kind: "route"; route: Route }
  | { kind: "task"; id: number }
  | { kind: "create"; mode: CreateMode }
  | { kind: "newTab" }
  | { kind: "newProject" }
  | { kind: "togglePin" }
  | { kind: "reopenTab" };

interface PaletteEntry {
  item: CommandItem;
  target: PaletteTarget;
}

const WORKSPACE_ROUTES: readonly Route[] = [
  { kind: "start" },
  { kind: "today" },
  { kind: "upcoming" },
  { kind: "tasks" },
  { kind: "calendar" },
  { kind: "quickNotes" },
  { kind: "favorites" },
  { kind: "tags" },
  { kind: "knowledgeBases" },
  { kind: "trash" },
  { kind: "settings" },
];

/** Global workspace search & command palette (Escape clears query before closing). */
export function CommandPalette() {
  const query = signal("");

  const entries = computed<PaletteEntry[]>(() => {
    workspaceRevision();
    const raw = query().trim();
    const commandsOnly = raw.startsWith(">");
    const needle = raw.replace(/^>+/, "").trim().toLowerCase();
    const matches = (label: string) =>
      needle.length === 0 || label.toLowerCase().includes(needle);

    const list: PaletteEntry[] = [];
    const push = (label: string, group: string, target: PaletteTarget) => {
      list.push({
        item: { id: String(list.length), label, group },
        target,
      });
    };

    if (!commandsOnly) {
      for (const route of WORKSPACE_ROUTES) {
        const title = routeTitle(route);
        if (matches(title)) {
          push(title, "工作区", { kind: "route", route });
        }
      }

      if (needle.length > 0) {
        const ws = workspaceInstance();
        if (ws) {
          const hits = ws.searchAll(needle, 12);
          for (const doc of hits.documents) {
            push(doc.title, "文档", { kind: "route", route: { kind: "document", id: doc.id } });
          }
          for (const book of hits.knowledgeBases.slice(0, 8)) {
            push(book.title, "知识库", { kind: "route", route: { kind: "book", id: book.id } });
          }
          for (const proj of hits.projects.slice(0, 8)) {
            push(proj.title, "项目", { kind: "route", route: { kind: "project", id: proj.id } });
          }
          for (const task of hits.tasks.slice(0, 8)) {
            push(task.title, "任务", { kind: "task", id: task.id });
          }
          for (const note of hits.quickNotes.slice(0, 8)) {
            push(note.title, "小记", { kind: "route", route: { kind: "quickNote", id: note.id } });
          }
        }
      }
    }

    const pinned = activeTab().pinned;
    const commands: [PaletteTarget, string][] = [
      [{ kind: "newTab" }, "新建标签页"],
      [{ kind: "newProject" }, "新建项目"],
      [{ kind: "create", mode: "task" }, "新建任务"],
      [{ kind: "create", mode: "book" }, "新建知识库"],
      [{ kind: "create", mode: "document" }, "新建文档"],
      [{ kind: "create", mode: "templates" }, "打开模板中心"],
      [{ kind: "route", route: { kind: "quickNotes" } }, "新建小记"],
      [{ kind: "togglePin" }, pinned ? "取消固定标签页" : "固定标签页"],
      [{ kind: "reopenTab" }, "恢复关闭的标签页"],
    ];

    for (const [target, title] of commands) {
      if (matches(title)) {
        push(title, "命令", target);
      }
    }

    return list;
  });

  const handleSelect = (id: string) => {
    const index = Number(id);
    const chosen = entries()[index];
    if (!chosen) return;
    query.set("");
    setSearchOpen(false);
    const target = chosen.target;
    switch (target.kind) {
      case "route":
        openOrFocus(target.route);
        break;
      case "task":
        openTaskDetail(target.id);
        break;
      case "create":
        openCreate(target.mode);
        break;
      case "newTab":
        openTab({ kind: "start" });
        break;
      case "newProject":
        openOrFocus({ kind: "projectEditor", id: null });
        break;
      case "togglePin":
        togglePinTab(activeTab().id);
        break;
      case "reopenTab":
        reopenLastTab();
        break;
    }
  };

  const handleEscapeOrClose = () => {
    if (query().length > 0) {
      query.set("");
      return;
    }
    setSearchOpen(false);
  };

  return (
    <If when={searchOpen()}>
      <SearchDialog
        open={true}
        items={entries().map((e) => e.item)}
        query={query()}
        onQueryChange={query.set}
        onSelect={handleSelect}
        onClose={handleEscapeOrClose}
      />
    </If>
  );
}
