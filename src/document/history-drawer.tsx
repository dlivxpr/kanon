import type { DocumentRevisionDto } from "kanon-native";
import { computed, List, Scroll, signal, Text, View } from "nsh";

import {
  requireWorkspace,
  workspaceEditorRevision,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import { BareButton, Button, Input, PanelIconButton, Select, type SelectItem } from "../ui";
import { computeLineDiff, type PreviewBlock, parseInlineRuns, parsePreviewBlocks } from "./diff";

const CURRENT_TARGET = "__current__";

type RevisionFilter = "all" | "named";
type PreviewMode = "preview" | "diff";

function headingClass(level: 1 | 2 | 3 | 4 | 5 | 6): string {
  switch (level) {
    case 1:
      return "text-sm font-semibold text-fg-primary pt-1";
    case 2:
      return "text-xs font-semibold text-fg-primary pt-1";
    default:
      return "text-xs font-medium text-fg-primary";
  }
}

function InlineText(props: { text: string; class: string }) {
  const runs = () => parseInlineRuns(props.text);
  return (
    <Text class={props.class}>
      <Each of={runs()} key={(run, i) => `${i}-${run.kind}`}>
        {(run) => {
          const style = () => {
            switch (run().kind) {
              case "bold":
                return "font-semibold";
              case "italic":
                return "italic";
              case "strike":
                return "line-through";
              case "code":
                return "font-mono rounded-sm bg-control-bg px-1";
              default:
                return "";
            }
          };
          return <Text class={style()}>{run().text}</Text>;
        }}
      </Each>
    </Text>
  );
}

function renderPreviewBlock(block: PreviewBlock) {
  switch (block.kind) {
    case "heading":
      return <InlineText text={block.text} class={headingClass(block.level)} />;
    case "check":
      return (
        <View class="flex-row items-start gap-1.5">
          <Text class="text-xs text-fg-muted">{block.checked ? "☑" : "☐"}</Text>
          <InlineText
            text={block.text}
            class={`min-w-0 flex-1 text-xs leading-5 ${
              block.checked ? "line-through text-fg-muted" : "text-fg-body"
            }`}
          />
        </View>
      );
    case "bullet":
      return (
        <View class="flex-row items-start gap-1.5 pl-1">
          <Text class="text-xs text-fg-muted">•</Text>
          <InlineText text={block.text} class="min-w-0 flex-1 text-xs leading-5 text-fg-body" />
        </View>
      );
    case "ordered":
      return (
        <View class="flex-row items-start gap-1.5 pl-1">
          <Text class="text-xs text-fg-muted tabular-nums">{block.marker}</Text>
          <InlineText text={block.text} class="min-w-0 flex-1 text-xs leading-5 text-fg-body" />
        </View>
      );
    case "quote":
      return (
        <View class="border-l-2 border-border-default pl-2">
          <InlineText text={block.text} class="text-xs leading-5 text-fg-muted" />
        </View>
      );
    case "code":
      return (
        <View class="rounded-(--radius) border border-border-subtle bg-panel-raised p-2">
          <If when={block.language.length > 0}>
            <Text class="mb-1 text-[11px] font-medium text-fg-muted">{block.language}</Text>
          </If>
          <Text class="text-xs leading-5 text-fg-body">{block.code}</Text>
        </View>
      );
    case "divider":
      return <View class="my-1 h-px bg-border-subtle" />;
    case "paragraph":
      return <InlineText text={block.text} class="text-xs leading-5 text-fg-body" />;
  }
}

function SegmentedTabs<T extends string>(props: {
  testID?: string;
  value: T;
  options: readonly { value: T; label: string; accessibilityLabel: string; testID: string }[];
  onChange: (next: T) => void;
}) {
  return (
    <View
      testID={props.testID}
      class="flex-row items-center gap-1 rounded-(--radius-row) bg-control-bg p-0.5"
    >
      <Each of={props.options} key={(opt) => opt.value}>
        {(opt) => {
          const active = () => props.value === opt().value;
          return (
            <BareButton
              testID={opt().testID}
              selected={active()}
              accessibilityLabel={opt().accessibilityLabel}
              onPress={() => props.onChange(opt().value)}
              class={`flex-1 items-center justify-center rounded-(--radius) py-1 focus-visible:outline-2 focus-visible:outline-accent-ink ${
                active() ? "bg-panel-raised shadow-sm" : "hover:bg-control-hover"
              }`}
            >
              <Text class={`text-xs ${active() ? "font-medium text-fg-primary" : "text-fg-muted"}`}>
                {opt().label}
              </Text>
            </BareButton>
          );
        }}
      </Each>
    </View>
  );
}

const FILTER_OPTIONS = [
  {
    value: "all",
    label: "全部记录",
    accessibilityLabel: "筛选全部记录",
    testID: "revision-filter-all",
  },
  {
    value: "named",
    label: "命名版本",
    accessibilityLabel: "筛选命名版本",
    testID: "revision-filter-named",
  },
] as const;

const PREVIEW_MODE_OPTIONS = [
  {
    value: "preview",
    label: "预览",
    accessibilityLabel: "切换为预览模式",
    testID: "revision-preview-mode-preview",
  },
  {
    value: "diff",
    label: "对比",
    accessibilityLabel: "切换为对比模式",
    testID: "revision-preview-mode-diff",
  },
] as const;

/**
 * Docked 300pt version history drawer supporting named version checkpoints,
 * filtering, deletion, virtualized revision browsing, rich read-only preview,
 * line-level diff comparison, and restore.
 */
export function HistoryDrawer(props: {
  tabId: number;
  documentId: number;
  canRestore: boolean;
  shownVersion: number | null;
  onClose: () => void;
}) {
  const versionName = signal("");
  const notice = signal<string | null>(null);
  const selectedId = signal<number | null>(null);
  const filter = signal<RevisionFilter>("all");
  const previewMode = signal<PreviewMode>("preview");
  const compareTarget = signal<string>(CURRENT_TARGET);

  const revisions = computed<DocumentRevisionDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.documentRevisions(props.documentId) ?? [];
  });

  const filteredRevisions = computed<DocumentRevisionDto[]>(() => {
    const all = revisions();
    if (filter() === "named") {
      return all.filter((rev) => rev.name !== null && rev.name.trim().length > 0);
    }
    return all;
  });

  const currentDocBody = computed<string>(() => {
    workspaceRevision();
    workspaceEditorRevision();
    const ws = workspaceInstance();
    if (!ws) return "";
    const activeLock = ws.editorLocks().find((lock) => lock.documentId === props.documentId);
    if (activeLock) return activeLock.body;
    return ws.document(props.documentId)?.body ?? "";
  });

  const selectedRevision = computed<DocumentRevisionDto | null>(() => {
    const id = selectedId();
    if (id === null) return null;
    return filteredRevisions().find((rev) => rev.id === id) ?? null;
  });

  const compareItems = computed<SelectItem[]>(() => {
    const selected = selectedId();
    const items: SelectItem[] = [{ value: CURRENT_TARGET, title: "当前文档" }];
    for (const rev of revisions()) {
      if (rev.id === selected) continue;
      items.push({
        value: String(rev.id),
        title: `${rev.name ?? "自动快照"} · ${rev.createdAt}`,
      });
    }
    return items;
  });

  const effectiveCompareTarget = computed<string>(() => {
    const chosen = compareTarget();
    if (compareItems().some((item) => item.value === chosen)) {
      return chosen;
    }
    return CURRENT_TARGET;
  });

  const compareBody = computed<string>(() => {
    const target = effectiveCompareTarget();
    if (target === CURRENT_TARGET) return currentDocBody();
    const targetId = Number(target);
    return revisions().find((rev) => rev.id === targetId)?.body ?? "";
  });

  const previewBlocks = computed<PreviewBlock[]>(() => {
    const rev = selectedRevision();
    if (!rev || rev.body.trim().length === 0) return [];
    return parsePreviewBlocks(rev.body);
  });

  const diffLines = computed(() => {
    const rev = selectedRevision();
    if (!rev) return [];
    return computeLineDiff(rev.body, compareBody());
  });

  const hasDiffChanges = computed(() => diffLines().some((line) => line.kind !== "same"));

  const saveNamed = () => {
    const trimmed = versionName().trim();
    if (!trimmed) return;
    notice.set(null);
    try {
      requireWorkspace().saveNamedEditorRevision(
        props.tabId,
        props.documentId,
        trimmed,
        props.shownVersion,
      );
      versionName.set("");
    } catch (err) {
      notice.set(String(err).replace(/^\[[^\]]+\]\s*/, ""));
    }
  };

  const restore = (revisionId: number) => {
    if (!props.canRestore) return;
    notice.set(null);
    try {
      requireWorkspace().restoreDocumentRevision(revisionId);
    } catch (err) {
      notice.set(String(err).replace(/^\[[^\]]+\]\s*/, ""));
    }
  };

  const remove = (revisionId: number) => {
    notice.set(null);
    try {
      requireWorkspace().deleteDocumentRevision(revisionId);
      if (selectedId() === revisionId) {
        selectedId.set(null);
      }
      if (compareTarget() === String(revisionId)) {
        compareTarget.set(CURRENT_TARGET);
      }
    } catch (err) {
      notice.set(String(err).replace(/^\[[^\]]+\]\s*/, ""));
    }
  };

  return (
    <View
      testID="history-drawer"
      class="min-h-0 w-[300px] shrink-0 flex-col rounded-(--radius-card) border border-border-subtle bg-panel-subtle"
    >
      <View class="flex-row items-center border-b border-border-subtle px-3 py-2">
        <Text class="flex-1 text-sm font-semibold text-fg-primary">本地历史版本</Text>
        <PanelIconButton icon="close" label="关闭历史" onPress={props.onClose} />
      </View>

      <View class="gap-2 border-b border-border-subtle p-3">
        <View class="flex-row items-center gap-2">
          <Input
            accessibilityLabel="版本名称"
            placeholder="版本名，如「评审版」"
            value={versionName()}
            class="min-w-0 flex-1"
            onChange={(e) => versionName.set(e.value)}
            onSubmit={saveNamed}
          />
          <Button
            variant="positive"
            size="sm"
            label="保存版本"
            disabled={versionName().trim().length === 0}
            class="shrink-0"
            onPress={saveNamed}
          />
        </View>
        <SegmentedTabs
          testID="revision-filter"
          value={filter()}
          options={FILTER_OPTIONS}
          onChange={filter.set}
        />
        <If when={notice()}>
          {(msg) => (
            <Text role="status" class="text-xs text-danger">
              {msg()}
            </Text>
          )}
        </If>
      </View>

      <If
        when={filteredRevisions().length > 0}
        else={
          <Text class="px-3 py-4 text-xs text-fg-muted">
            {filter() === "named" ? "暂无命名版本" : "暂无历史版本"}
          </Text>
        }
      >
        <List
          testID="revision-list"
          each={filteredRevisions()}
          keyExtractor={(rev) => String(rev.id)}
          estimatedItemSize={64}
          class="min-h-0 flex-1 p-2"
        >
          {(rev) => {
            const label = () => rev().name ?? "自动快照";
            const isSelected = () => selectedId() === rev().id;
            return (
              <View
                class={`mb-1 flex-col gap-1 rounded-(--radius-row) px-2 py-2 ${
                  isSelected() ? "bg-control-bg" : "hover:bg-control-bg"
                }`}
              >
                <View class="flex-row items-center gap-2">
                  <Text
                    style={{ numberOfLines: 1 }}
                    class="min-w-0 flex-1 text-xs font-medium text-fg-primary"
                  >
                    {label()}
                  </Text>
                  <Text class="text-xs text-fg-muted tabular-nums">{rev().createdAt}</Text>
                </View>
                <View class="flex-row items-center gap-1">
                  <Text style={{ numberOfLines: 1 }} class="min-w-0 flex-1 text-xs text-fg-muted">
                    {rev().title}
                  </Text>
                  <BareButton
                    testID={`revision-preview-${rev().id}`}
                    accessibilityLabel={`预览 ${label()}`}
                    onPress={() => selectedId.set(isSelected() ? null : rev().id)}
                    class="rounded-(--radius-row) px-1.5 py-0.5 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                  >
                    <Text class="text-xs text-fg-body">{isSelected() ? "收起" : "预览"}</Text>
                  </BareButton>
                  <BareButton
                    testID={`revision-delete-${rev().id}`}
                    accessibilityLabel={`删除 ${label()}`}
                    onPress={() => remove(rev().id)}
                    class="rounded-(--radius-row) px-1.5 py-0.5 hover:bg-danger-soft focus-visible:outline-2 focus-visible:outline-accent-ink"
                  >
                    <Text class="text-xs text-danger">删除</Text>
                  </BareButton>
                </View>
                <View class="flex-row items-center justify-end">
                  <If
                    when={props.canRestore}
                    else={<Text class="text-xs text-fg-muted">退出编辑后可恢复</Text>}
                  >
                    <Button
                      variant="ghost"
                      size="sm"
                      label={`恢复 ${label()}`}
                      onPress={() => restore(rev().id)}
                    />
                  </If>
                </View>
              </View>
            );
          }}
        </List>
      </If>

      <If when={selectedRevision()}>
        {(rev) => (
          <View
            testID="revision-preview-panel"
            class="h-72 shrink-0 flex-col gap-1.5 border-t border-border-subtle bg-panel-bg p-3"
          >
            <View class="flex-row items-center justify-between gap-2">
              <Text
                style={{ numberOfLines: 1 }}
                class="min-w-0 flex-1 text-xs font-semibold text-fg-primary"
              >
                {rev().name ?? "自动快照"} · {rev().title}
              </Text>
              <If when={props.canRestore}>
                <Button
                  variant="soft"
                  size="sm"
                  label="恢复此版本"
                  onPress={() => restore(rev().id)}
                />
              </If>
            </View>

            <SegmentedTabs
              value={previewMode()}
              options={PREVIEW_MODE_OPTIONS}
              onChange={previewMode.set}
            />

            <If when={previewMode() === "diff"}>
              <Select
                testID="revision-compare-select"
                label="对比目标"
                items={compareItems()}
                value={effectiveCompareTarget()}
                triggerClass="h-7 px-2 py-0.5"
                onChange={(val) => compareTarget.set(val ?? CURRENT_TARGET)}
              />
            </If>

            <Scroll class="min-h-0 flex-1 rounded-(--radius-row) bg-panel-subtle p-2">
              <If
                when={previewMode() === "preview"}
                else={
                  <If
                    when={hasDiffChanges()}
                    else={<Text class="text-xs text-fg-muted">内容无差异</Text>}
                  >
                    <View testID="revision-diff-view" class="flex-col gap-0.5">
                      <Each of={diffLines()} key={(_, idx) => idx}>
                        {(line) => (
                          <View
                            class={`flex-row items-start gap-1.5 rounded-sm px-1.5 py-0.5 ${
                              line().kind === "added"
                                ? "bg-positive-soft"
                                : line().kind === "removed"
                                  ? "bg-danger-soft"
                                  : ""
                            }`}
                          >
                            <Text
                              class={`w-3 shrink-0 text-xs font-medium ${
                                line().kind === "added"
                                  ? "text-positive"
                                  : line().kind === "removed"
                                    ? "text-danger"
                                    : "text-fg-muted"
                              }`}
                            >
                              {line().kind === "added"
                                ? "+"
                                : line().kind === "removed"
                                  ? "-"
                                  : " "}
                            </Text>
                            <Text
                              class={`min-w-0 flex-1 text-xs leading-5 ${
                                line().kind === "added"
                                  ? "text-positive"
                                  : line().kind === "removed"
                                    ? "text-danger"
                                    : "text-fg-body"
                              }`}
                            >
                              {line().text.length > 0 ? line().text : " "}
                            </Text>
                          </View>
                        )}
                      </Each>
                    </View>
                  </If>
                }
              >
                <If
                  when={previewBlocks().length > 0}
                  else={<Text class="text-xs text-fg-muted">（正文为空）</Text>}
                >
                  <View class="flex-col gap-1">
                    <Each of={previewBlocks()} key={(_, idx) => idx}>
                      {(block) => <View>{() => renderPreviewBlock(block())}</View>}
                    </Each>
                  </View>
                </If>
              </If>
            </Scroll>
          </View>
        )}
      </If>
    </View>
  );
}
