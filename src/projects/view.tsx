import { computed, linkedSignal, Text, View } from "nsh";

import {
  activeTab,
  openOrFocus,
  openTab,
  type ProjectSection,
  removeProjectRoutes,
  requireWorkspace,
  setTabProjectSection,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  AlertDialog,
  BareButton,
  Button,
  EmptyState,
  Icon,
  Menu,
  MenuDangerItem,
  MenuItem,
  MenuSeparator,
  PanelIconButton,
  SectionTab,
  SectionTabs,
} from "../ui";
import { ProjectBoard } from "./board";
import { ProjectDocuments } from "./documents";
import { computeProgress } from "./helpers";
import { ProjectOverview } from "./overview";
import { ProjectTaskList } from "./task-list";

const SECTIONS: readonly { section: ProjectSection; label: string }[] = [
  { section: "overview", label: "概览与里程碑" },
  { section: "tasks", label: "任务列表" },
  { section: "board", label: "看板" },
  { section: "documents", label: "关联文档" },
];

function ScopeChip(props: { projectId: number }) {
  const target = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.projectDocumentTarget(props.projectId) ?? null;
  });

  const label = computed(() => {
    const t = target();
    if (!t) return "";
    workspaceRevision();
    const ws = workspaceInstance();
    const book = ws?.knowledgeBase(t.bookId)?.name ?? "知识库";
    if (t.groupNodeId !== null) {
      const node = ws?.catalogNode(t.groupNodeId)?.title ?? "";
      return `${book} / ${node}`;
    }
    return book;
  });

  return (
    <If
      when={target()}
      else={
        <Button
          variant="soft"
          label="未关联知识库"
          onPress={() => openOrFocus({ kind: "projectEditor", id: props.projectId })}
        />
      }
    >
      {(t) => (
        <View
          onAuxClick={(e) => {
            if (e.button === "middle") {
              openTab({ kind: "book", id: t().bookId });
            }
          }}
        >
          <Button
            variant="ghost"
            icon="books"
            label={label()}
            onPress={() => openOrFocus({ kind: "book", id: t().bookId })}
          />
        </View>
      )}
    </If>
  );
}

function ProjectHeader(props: { projectId: number; isTrashed: () => boolean }) {
  const menuOpen = linkedSignal<boolean>(() => {
    void props.projectId;
    return false;
  });
  const project = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.project(props.projectId) ?? null;
  });
  const projectEmoji = () => project()?.emoji?.trim() ?? "";
  const favorite = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.projectIsFavorite(props.projectId) ?? false;
  });
  const progress = computed(() => {
    workspaceRevision();
    const tasks = workspaceInstance()?.projectTasks(props.projectId) ?? [];
    return computeProgress(tasks);
  });

  const trashProject = () => {
    const ws = requireWorkspace();
    ws.trashProject(props.projectId);
    removeProjectRoutes(props.projectId);
  };

  const confirmDeletePermanent = () => {
    void (async () => {
      const result = await AlertDialog.show({
        title: "彻底删除项目？",
        description: "项目无法恢复。任务将解除归属，知识库和文档不受影响。",
        actions: [
          { id: "cancel", label: "取消", role: "cancel" },
          { id: "delete", label: "彻底删除", role: "destructive" },
        ],
      });
      if (result.action === "delete") {
        requireWorkspace().deleteProjectPermanent(props.projectId);
        removeProjectRoutes(props.projectId);
      }
    })();
  };

  return (
    <View class="flex-col gap-2 border-b border-border-subtle px-5 pt-4 pb-3">
      <View class="flex-row items-center gap-3">
        <If
          when={projectEmoji().length > 0}
          else={<Icon name="project" size={28} color="fg-muted" testID="project-fallback-icon" />}
        >
          <Text class="text-3xl">{projectEmoji()}</Text>
        </If>
        <View class="min-w-0 flex-1 gap-1">
          <Text role="header" class="text-xl font-bold text-fg-primary">
            {project()?.name ?? ""}
          </Text>
          <Text style={{ numberOfLines: 2 }} class="text-xs text-fg-muted">
            {(project()?.description ?? "").length > 0
              ? (project()?.description ?? "")
              : "这个项目还没有简介。"}
          </Text>
        </View>
        <If when={!props.isTrashed()}>
          <PanelIconButton
            icon={favorite() ? "starFilled" : "star"}
            label="收藏项目"
            selected={favorite()}
            tone={favorite() ? "warning" : "default"}
            onPress={() => requireWorkspace().setProjectFavorite(props.projectId, !favorite())}
          />
          <Menu
            open={menuOpen()}
            onOpenChange={(e) => menuOpen.set(e.open)}
            popupClass="w-[180px]"
            trigger={
              <PanelIconButton
                icon="more"
                label="项目菜单"
                selected={menuOpen()}
                hasPopup={true}
                expanded={menuOpen()}
              />
            }
          >
            <MenuItem
              label="编辑与关联"
              onSelect={() => {
                menuOpen.set(false);
                openOrFocus({ kind: "projectEditor", id: props.projectId });
              }}
            />
            <MenuSeparator />
            <MenuDangerItem
              label="移入回收站"
              onSelect={() => {
                menuOpen.set(false);
                trashProject();
              }}
            />
          </Menu>
        </If>
      </View>

      <If when={props.isTrashed()}>
        <View
          testID="project-trashed-banner"
          class="flex-row items-center gap-3 rounded-(--radius-row) border border-warning bg-warning-soft px-3 py-2"
        >
          <Icon name="warning" size={16} color="warning" />
          <Text class="min-w-0 flex-1 text-xs text-fg-primary">
            此项目在回收站中。其任务仍保留归属关系；恢复后可继续管理，彻底删除将解除任务归属并保留知识库文档。
          </Text>
          <Button
            testID="project-banner-restore"
            variant="positive"
            size="sm"
            label="恢复项目"
            onPress={() => requireWorkspace().restoreProject(props.projectId)}
          />
          <Button
            testID="project-banner-delete"
            variant="danger"
            size="sm"
            label="彻底删除"
            onPress={confirmDeletePermanent}
          />
        </View>
      </If>

      <View class="flex-row items-center gap-3">
        <View class="h-1.25 min-w-0 flex-1 flex-row overflow-hidden rounded-full bg-control-bg">
          <If when={progress().done > 0}>
            <View style={{ flexGrow: progress().done }} class="h-full rounded-full bg-positive" />
          </If>
          <View style={{ flexGrow: Math.max(0, progress().total - progress().done) }} />
        </View>
        <Text class="text-xs text-fg-muted tabular-nums">{`${progress().percent}%`}</Text>
        <ScopeChip projectId={props.projectId} />
      </View>
    </View>
  );
}

/**
 * Complete TSX Project page with header progress bar, ADR-0001 scope chip,
 * trash recovery/purge controls, and four sub-views (`overview`, `tasks`,
 * `board`, `documents`) synced with `activeTab().projectSection`.
 */
export function ProjectView(props: { tabId: number; projectId: number }) {
  const project = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.project(props.projectId) ?? null;
  });

  const isTrashed = computed(() => {
    workspaceRevision();
    return (
      workspaceInstance()
        ?.trashedProjects()
        .some((item) => item.id === props.projectId) ?? false
    );
  });

  const section = computed<ProjectSection>(() => {
    const tab = activeTab();
    return tab.id === props.tabId ? tab.projectSection : "overview";
  });

  return (
    <View testID="project-view" class="min-h-0 min-w-0 flex-1 flex-col">
      <If
        when={project() !== null}
        else={
          <EmptyState
            title="项目不存在"
            hint="它可能已被彻底删除；任务与知识库内容不受项目删除影响。"
          />
        }
      >
        <View class="min-h-0 flex-1 flex-col">
          <ProjectHeader projectId={props.projectId} isTrashed={isTrashed} />
          <SectionTabs label="项目视图">
            <Each of={SECTIONS} key={(item) => item.section}>
              {(item) => (
                <SectionTab
                  label={item().label}
                  selected={section() === item().section}
                  onPress={() => setTabProjectSection(item().section)}
                />
              )}
            </Each>
          </SectionTabs>
          <View class="min-h-0 flex-1 flex-col">
            <If when={section() === "overview"}>
              <ProjectOverview projectId={props.projectId} />
            </If>
            <If when={section() === "tasks"}>
              <ProjectTaskList projectId={props.projectId} />
            </If>
            <If when={section() === "board"}>
              <ProjectBoard projectId={props.projectId} />
            </If>
            <If when={section() === "documents"}>
              <ProjectDocuments tabId={props.tabId} projectId={props.projectId} />
            </If>
          </View>
        </View>
      </If>
    </View>
  );
}

/** Convenience button wrapper exported for testing or compact headers. */
export { BareButton };
