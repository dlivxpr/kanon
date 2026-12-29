import type { RecentScopeDto } from "kanon-native";
import { computed, Scroll, signal, Text, View, windowSize } from "nsh";

import {
  liveKnowledgeBases,
  liveProjects,
  openCreate,
  openOrFocus,
  openTab,
  requireWorkspace,
  taskGroups,
  workspaceInstance,
  workspaceRevision,
  workspaceToday,
} from "../store";
import {
  BareButton,
  Button,
  ChromeButton,
  Icon,
  Menu,
  MenuItem,
  SegmentedControl,
  type IconName,
  type SegmentedOption,
} from "../ui";

const RECENT_OPTIONS: SegmentedOption<RecentScopeDto>[] = [
  { value: "edited", label: "最近编辑" },
  { value: "viewed", label: "最近浏览" },
  { value: "favorites", label: "已收藏" },
];

function Launcher(props: { icon: IconName; label: string; onPress: () => void }) {
  return (
    <BareButton
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class="min-h-22 min-w-28 flex-1 items-start justify-center gap-3 rounded-(--radius-card) border border-border-subtle bg-panel-subtle p-3 hover:bg-control-hover active:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
    >
      <Icon name={props.icon} size={17} color="info" />
      <Text class="text-sm font-semibold text-fg-primary">{props.label}</Text>
    </BareButton>
  );
}

function RecentSection() {
  const scope = signal<RecentScopeDto>("edited");
  const bookFilter = signal<number | null>(null);

  const selectedBookName = computed(() => {
    const id = bookFilter();
    if (id === null) return "全部知识库";
    return liveKnowledgeBases().find((b) => b.id === id)?.name ?? "全部知识库";
  });

  const recentDocs = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.recentDocuments(bookFilter(), scope(), 16) ?? [];
  });

  return (
    <View class="gap-2 pt-2">
      <Text role="header" class="text-lg font-semibold text-fg-primary">
        最近文档
      </Text>
      <View class="flex-row flex-wrap items-center justify-between gap-2">
        <SegmentedControl
          label="最近文档范围"
          kind="track"
          options={RECENT_OPTIONS}
          value={scope()}
          onChange={scope.set}
        />
        <Menu
          trigger={
            <Button
              testID="recent-book-filter"
              variant="soft"
              label={selectedBookName()}
              class="max-w-41"
            />
          }
        >
          <MenuItem label="全部知识库" onSelect={() => bookFilter.set(null)} />
          <Each of={liveKnowledgeBases()} key={(b) => b.id}>
            {(b) => (
              <MenuItem label={b().name} onSelect={() => bookFilter.set(b().id)} />
            )}
          </Each>
        </Menu>
      </View>
      <If
        when={recentDocs().length > 0}
        else={<Text class="p-4 text-sm text-fg-muted">暂无文档</Text>}
      >
        <View>
          <Each of={recentDocs()} key={(row) => row.id}>
            {(row) => (
              <View
                onAuxClick={(e) => {
                  if (e.button === "middle") openTab({ kind: "document", id: row().id });
                }}
                class="min-h-12 flex-row items-center gap-2 border-b border-border-subtle py-1"
              >
                <BareButton
                  accessibilityLabel={row().title}
                  onPress={() => openOrFocus({ kind: "document", id: row().id })}
                  class="h-full min-w-0 flex-1 flex-row items-center justify-start gap-2 rounded-(--radius-row) px-2 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Icon name="document" size={16} color="info" />
                  <Text style={{ numberOfLines: 1 }} class="text-sm text-fg-primary">
                    {row().title}
                  </Text>
                </BareButton>
                <Text
                  style={{ numberOfLines: 1 }}
                  class="w-27 text-xs text-fg-muted"
                >
                  {row().bookName}
                </Text>
                <Text class="text-xs text-fg-muted tabular-nums">
                  {(row().updatedAt.slice(5, 10) || row().updatedAt).replace("-", "/")}
                </Text>
                <ChromeButton
                  icon={row().favorited ? "starFilled" : "star"}
                  label="切换文档收藏"
                  compact={true}
                  selected={row().favorited}
                  onPress={() =>
                    requireWorkspace().setDocumentFavorite(row().id, !row().favorited)
                  }
                />
              </View>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

/** New-tab Start workbench view: launchers, today's digest, and recent Documents. */
export function StartView() {
  const digest = computed(() => {
    const groups = taskGroups(null);
    const todayDate = workspaceToday();
    const projectCount = liveProjects().length;
    if (!groups) {
      return { today: 0, projects: projectCount, overdue: 0 };
    }
    const overdueScheduledToday = todayDate
      ? groups.overdue.filter((item) => item.task.scheduledDate === todayDate).length
      : 0;
    return {
      today: groups.today.length + overdueScheduledToday,
      projects: projectCount,
      overdue: groups.overdue.length,
    };
  });

  return (
    <Scroll class="flex-1">
      <View class={`gap-4 ${windowSize().width < 680 ? "p-4" : "p-8"}`}>
        <Text
          testID="start-heading"
          role="header"
          class="mb-2 text-3xl font-bold text-fg-primary"
        >
          开始
        </Text>
        <View
          testID="start-launchers"
          class="flex-row flex-wrap gap-2.5"
        >
          <Launcher
            icon="document"
            label="新建文档"
            onPress={() => openCreate("document")}
          />
          <Launcher
            icon="books"
            label="新建知识库"
            onPress={() => openCreate("book")}
          />
          <Launcher
            icon="project"
            label="新建项目"
            onPress={() => openOrFocus({ kind: "projectEditor", id: null })}
          />
          <Launcher
            icon="start"
            label="模板中心"
            onPress={() => openCreate("templates")}
          />
        </View>
        <BareButton
          accessibilityLabel="今日速览"
          onPress={() => openOrFocus({ kind: "today" })}
          class="min-h-12.5 flex-row flex-wrap items-center justify-start gap-2 rounded-(--radius-card) bg-accent-soft p-3 hover:bg-control-hover active:opacity-80 focus-visible:outline-2 focus-visible:outline-accent-ink"
        >
          <Icon name="sun" size={22} color="accent-ink" />
          <Text class="text-sm font-semibold text-accent-ink">今日速览</Text>
          <Text class="flex-1 text-sm text-accent-ink tabular-nums">
            {`${digest().today} 项待办 · ${digest().projects} 个项目 · ${digest().overdue} 项逾期`}
          </Text>
          <Icon name="forward" size={16} color="accent-ink" />
        </BareButton>
        <RecentSection />
      </View>
    </Scroll>
  );
}
