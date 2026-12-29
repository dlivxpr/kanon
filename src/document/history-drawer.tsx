import type { DocumentRevisionDto } from "kanon-native";
import { computed, List, Scroll, signal, Text, View } from "nsh";

import { requireWorkspace, workspaceInstance, workspaceRevision } from "../store";
import { BareButton, Button, Input, PanelIconButton } from "../ui";

/**
 * Docked 300pt version history drawer supporting named version checkpoints,
 * virtualized revision browsing, read-only revision preview, and restore.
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

  const revisions = computed<DocumentRevisionDto[]>(() => {
    workspaceRevision();
    return workspaceInstance()?.documentRevisions(props.documentId) ?? [];
  });

  const selectedRevision = computed<DocumentRevisionDto | null>(() => {
    const id = selectedId();
    if (id === null) return null;
    return revisions().find((rev) => rev.id === id) ?? null;
  });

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

  return (
    <View
      testID="history-drawer"
      class="min-h-0 w-[300px] shrink-0 flex-col rounded-(--radius-card) border border-border-subtle bg-panel-subtle"
    >
      <View class="flex-row items-center border-b border-border-subtle px-3 py-2">
        <Text class="flex-1 text-[13px] font-semibold text-fg-primary">本地历史版本</Text>
        <PanelIconButton icon="close" label="关闭历史" onPress={props.onClose} />
      </View>

      <View class="gap-2 border-b border-border-subtle p-3">
        <View class="flex-row items-center gap-2">
          <Input
            accessibilityLabel="版本名称"
            placeholder="命名当前版本，如「评审版」"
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
        <If when={notice()}>
          {(msg) => (
            <Text role="status" class="text-xs text-danger">
              {msg()}
            </Text>
          )}
        </If>
      </View>

      <If
        when={revisions().length > 0}
        else={
          <Text class="px-3 py-4 text-xs text-fg-muted">暂无历史版本</Text>
        }
      >
        <List
          testID="revision-list"
          each={revisions()}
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
                  <Text class="text-[11px] text-fg-muted tabular-nums">
                    {rev().createdAt}
                  </Text>
                </View>
                <View class="flex-row items-center gap-1.5">
                  <Text
                    style={{ numberOfLines: 1 }}
                    class="min-w-0 flex-1 text-[11px] text-fg-muted"
                  >
                    {rev().title}
                  </Text>
                  <BareButton
                    testID={`revision-preview-${rev().id}`}
                    accessibilityLabel={`预览 ${label()}`}
                    onPress={() =>
                      selectedId.set(isSelected() ? null : rev().id)
                    }
                    class="rounded-(--radius-row) px-1.5 py-0.5 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                  >
                    <Text class="text-[11px] text-fg-body">
                      {isSelected() ? "收起" : "预览"}
                    </Text>
                  </BareButton>
                  <If
                    when={props.canRestore}
                    else={
                      <Text class="text-[11px] text-fg-muted">退出编辑后可恢复</Text>
                    }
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
            class="max-h-56 flex-col gap-1.5 border-t border-border-subtle bg-panel-bg p-3"
          >
            <View class="flex-row items-center justify-between gap-2">
              <Text style={{ numberOfLines: 1 }} class="min-w-0 flex-1 text-xs font-semibold text-fg-primary">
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
            <Scroll class="min-h-0 flex-1 rounded-(--radius-row) bg-panel-subtle p-2">
              <Text class="text-xs leading-5 text-fg-body">
                {rev().body.trim().length > 0 ? rev().body : "（正文为空）"}
              </Text>
            </Scroll>
          </View>
        )}
      </If>
    </View>
  );
}
