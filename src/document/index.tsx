import {
  DocumentCanvas,
  type DocumentCanvasStateDto,
  type DocumentHeadingDto,
} from "kanon-native";
import { cleanup, computed, linkedSignal, signal, Text, View } from "nsh";

import {
  DOCUMENT_FIND,
  DOCUMENT_REPLACE,
  onViewAction,
  TOGGLE_READ_EDIT,
} from "../shell/keymap";
import { DOCUMENT_TEMPLATES, templateMarkdown } from "../shell/templates";
import { openTaskDetail } from "../shell/task-row";
import {
  activateTabById,
  activeTab,
  openOrFocus,
  openTab,
  outlineRequest,
  panelOpen,
  PREF_DOCUMENT_WIDTH,
  PREF_OUTLINE,
  PREF_WORD_COUNT,
  preference,
  preferenceEnabled,
  requestOutlineJump,
  requireWorkspace,
  setTabDocumentHeadings,
  setTabEditingDocument,
  tabEditingDocument,
  workspaceId,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  AlertDialog,
  Button,
  ChromeButton,
  DialogCard,
  EmptyState,
  Icon,
  Menu,
  MenuDangerItem,
  MenuItem,
  MenuSeparator,
  PanelIconButton,
} from "../ui";
import { exportDocumentFile, type DocumentExportFormat } from "./export";
import { HistoryDrawer } from "./history-drawer";
import { extractMarkdownOutline, OutlinePopover } from "./outline-popover";

export { exportDocumentFile, sanitizeDocumentFileName } from "./export";
export { HistoryDrawer } from "./history-drawer";
export { extractMarkdownOutline, OutlinePopover } from "./outline-popover";

type DocumentDialogKind = "template" | "trash" | "export" | null;

function defaultCanvasState(title: string, wordCount: number, version: number): DocumentCanvasStateDto {
  return {
    mode: "read",
    saveState: "saved",
    composing: false,
    dirty: false,
    title,
    wordCount,
    version,
    conflictVersion: null,
    lockedByTabId: null,
    exists: true,
  };
}

function saveStatusText(state: DocumentCanvasStateDto): string {
  if (state.composing) return "请先确认输入法文字";
  switch (state.saveState) {
    case "dirty":
      return "保存中…";
    case "failed":
      return "保存失败 · 草稿已保留";
    case "conflict":
      return "版本冲突 · 草稿已保留";
    default:
      return "已自动保存";
  }
}

/**
 * Reusable Document page composing the standalone Rust `DocumentCanvas`
 * inside Kanon's TSX header chrome, lock banner, version history drawer,
 * export/template/trash dialogs, and reading outline popover.
 *
 * Exported directly so Knowledge Base (#68) and Projects (#69) can embed it
 * inside their Catalog Node sidebar layouts without duplication.
 */
export function DocumentPage(props: {
  tabId: number;
  documentId: number;
  editOnOpen?: boolean;
  showOutlineRail?: boolean;
  class?: string;
}) {
  const historyOpen = linkedSignal<boolean>(() => {
    void props.documentId;
    return false;
  });
  const activeDialog = linkedSignal<DocumentDialogKind>(() => {
    void props.documentId;
    return null;
  });
  const notice = linkedSignal<string | null>(() => {
    void props.documentId;
    return null;
  });
  const findTrigger = signal<string | null>(null);
  const canvasState = linkedSignal<DocumentCanvasStateDto | null>(() => {
    void props.documentId;
    return null;
  });
  const liveHeadings = linkedSignal<DocumentHeadingDto[] | null>(() => {
    void props.documentId;
    return null;
  });
  let findNonce = 0;
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;

  const showNotice = (message: string | null) => {
    if (noticeTimer !== undefined) {
      clearTimeout(noticeTimer);
      noticeTimer = undefined;
    }
    notice.set(message);
    if (message !== null) {
      noticeTimer = setTimeout(() => {
        notice.set(null);
        noticeTimer = undefined;
      }, 6000);
    }
  };

  cleanup(() => {
    if (noticeTimer !== undefined) clearTimeout(noticeTimer);
    setTabDocumentHeadings(props.tabId, null);
  });

  const committed = computed(() => {
    const docId = props.documentId;
    if (typeof docId !== "number") return null;
    workspaceRevision();
    return workspaceInstance()?.document(docId) ?? null;
  });

  const bookName = computed(() => {
    const doc = committed();
    if (!doc) return "知识库";
    workspaceRevision();
    return workspaceInstance()?.knowledgeBase(doc.bookId)?.name ?? "知识库";
  });

  const isFavorite = computed(() => {
    const docId = props.documentId;
    if (typeof docId !== "number") return false;
    workspaceRevision();
    return workspaceInstance()?.documentIsFavorite(docId) ?? false;
  });

  const state = computed<DocumentCanvasStateDto>(() => {
    const fromCanvas = canvasState();
    if (fromCanvas) return fromCanvas;
    const doc = committed();
    if (!doc) {
      return {
        ...defaultCanvasState("", 0, 0),
        exists: false,
      };
    }
    return defaultCanvasState(doc.title, doc.wordCount, doc.version);
  });

  const isEditing = computed(() => state().mode === "edit");
  const isComposing = computed(() => state().composing);
  const lockedElsewhereBy = computed<number | null>(() => {
    const owner = state().lockedByTabId;
    return owner !== null && owner !== props.tabId ? owner : null;
  });

  const headings = computed<DocumentHeadingDto[]>(() => {
    const fromCanvas = liveHeadings();
    if (fromCanvas !== null) return fromCanvas;
    const doc = committed();
    return doc ? extractMarkdownOutline(doc.body, 3) : [];
  });

  const encodedOutline = computed<string | null>(() => {
    const req = outlineRequest();
    if (!req || req.tabId !== props.tabId) return null;
    return `${req.tabId}:${req.ordinal}:${req.nonce}`;
  });

  const paperWidth = computed<"standard" | "wide">(() =>
    preference(PREF_DOCUMENT_WIDTH) === "wide" ? "wide" : "standard",
  );
  const showWordCount = computed<boolean>(() => preferenceEnabled(PREF_WORD_COUNT, true));
  const showOutline = computed<boolean>(() =>
    (props.showOutlineRail ?? true) &&
    !isEditing() &&
    !panelOpen() &&
    preferenceEnabled(PREF_OUTLINE, true),
  );

  const requestEdit = () => {
    const ws = workspaceInstance();
    if (!ws) return;
    const outcome = ws.acquireEditorLock(props.tabId, props.documentId);
    if (outcome.outcome === "granted") {
      setTabEditingDocument(props.tabId, props.documentId);
    } else if (outcome.outcome === "focusOther") {
      activateTabById(outcome.tabId);
    }
  };

  const finishEditing = () => {
    if (isComposing()) return;
    const ws = workspaceInstance();
    if (!ws) return;
    const finished = ws.finishEditor(props.tabId, props.documentId);
    if (finished) {
      setTabEditingDocument(props.tabId, null);
    }
  };

  const retrySave = () => {
    const ws = workspaceInstance();
    if (!ws) return;
    try {
      ws.flushEditor(props.tabId, props.documentId);
    } catch (err) {
      showNotice(`重试保存失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
    }
  };

  const resolveConflict = () => {
    const current = state();
    if (current.composing || current.saveState !== "conflict") return;
    void (async () => {
      const result = await AlertDialog.show({
        title: "文档已被其他来源修改",
        description: "可以用草稿覆盖已保存的内容，或放弃草稿并打开已保存的版本。",
        closeOnEscape: true,
        actions: [
          { id: "cancel", label: "取消", role: "cancel" },
          { id: "discard", label: "放弃草稿", role: "destructive" },
          { id: "overwrite", label: "用草稿覆盖", role: "destructive" },
        ],
      });
      const ws = workspaceInstance();
      if (!ws) return;
      if (result.action === "overwrite") {
        ws.resolveEditorConflict(props.tabId, props.documentId, "overwrite");
      } else if (result.action === "discard") {
        ws.resolveEditorConflict(props.tabId, props.documentId, "discard");
        setTabEditingDocument(props.tabId, null);
      }
    })();
  };

  const runExport = (format: DocumentExportFormat) => {
    const doc = committed();
    if (!doc) return;
    void exportDocumentFile(props.documentId, doc.title, format, showNotice);
  };

  const createFromTemplate = (title: string, body: string) => {
    const ws = workspaceInstance();
    if (!ws) return;
    const node = ws.catalogNodeOfDocument(props.documentId);
    if (!node) {
      showNotice("无法创建文档。请检查当前目录是否可用。");
      return;
    }
    try {
      const created = ws.createDocumentWithBody(node.bookId, node.parentId, title, body);
      setTabEditingDocument(props.tabId, created.id);
      openOrFocus({ kind: "document", id: created.id });
    } catch {
      showNotice("无法创建文档。请检查当前目录是否可用。");
    }
  };

  const confirmTrashDocument = () => {
    const ws = workspaceInstance();
    const doc = committed();
    if (!ws || !doc) return;
    const outline = ws.catalogOutline(doc.bookId);
    const offset = outline.findIndex((entry) => entry.node.documentId === props.documentId);
    if (offset < 0) return;
    const target = outline[offset];
    const locks = ws.editorLocks();
    const lockedIds = new Set(locks.map((lock) => lock.documentId));
    let hasLocked = target.node.documentId !== null && lockedIds.has(target.node.documentId);
    for (let i = offset + 1; i < outline.length; i += 1) {
      if (outline[i].depth <= target.depth) break;
      const childDocId = outline[i].node.documentId;
      if (childDocId !== null && lockedIds.has(childDocId)) {
        hasLocked = true;
        break;
      }
    }
    if (hasLocked) {
      showNotice("请先完成此文档或其子文档的编辑。");
      return;
    }
    ws.trashCatalogNode(target.node.id);
    openOrFocus({ kind: "book", id: doc.bookId });
  };

  const triggerFind = (replace: boolean) => {
    findNonce += 1;
    findTrigger.set(`${replace ? "replace" : "find"}:${findNonce}`);
  };

  onViewAction((action) => {
    if (activeTab().id !== props.tabId) return;
    switch (action) {
      case DOCUMENT_FIND:
        triggerFind(false);
        break;
      case DOCUMENT_REPLACE:
        triggerFind(true);
        break;
      case TOGGLE_READ_EDIT:
        if (isEditing()) {
          finishEditing();
        } else {
          requestEdit();
        }
        break;
      default:
        break;
    }
  });

  const handleSaveStateChange = (next: DocumentCanvasStateDto) => {
    canvasState.set(next);
    if (next.mode === "edit" && next.lockedByTabId === props.tabId) {
      setTabEditingDocument(props.tabId, props.documentId);
    } else if (next.mode === "read" && tabEditingDocument(props.tabId) === props.documentId) {
      setTabEditingDocument(props.tabId, null);
    }
  };

  const handleHeadingsChange = (next: DocumentHeadingDto[]) => {
    liveHeadings.set(next);
    setTabDocumentHeadings(props.tabId, next);
  };

  return (
    <If
      when={committed() !== null || state().exists}
      else={
        <EmptyState
          title="文档不存在"
          hint="它可能已被删除；关闭此标签页即可"
        />
      }
    >
      <View class={`min-h-0 flex-1 flex-col ${props.class ?? ""}`}>
        <If when={!isEditing() && lockedElsewhereBy() !== null}>
          <View class="flex-row items-center gap-3 bg-info-soft px-4 py-2">
            <Text role="status" class="text-xs text-info">
              此文档正在其他标签页编辑 · 清单项已锁定
            </Text>
            <Button
              variant="ghost"
              size="sm"
              label="跳到编辑标签"
              class="shrink-0"
              onPress={() => {
                const owner = lockedElsewhereBy();
                if (owner !== null) activateTabById(owner);
              }}
            />
          </View>
        </If>

        <If when={notice()}>
          {(msg) => (
            <View class="flex-row items-center gap-3 bg-warning-soft px-4 py-2">
              <Text role="status" class="text-xs text-danger">
                {msg()}
              </Text>
            </View>
          )}
        </If>

        <If
          when={isEditing()}
          else={
            <View class="flex-row items-center gap-3 border-b border-border-subtle px-4 py-2">
              <View class="flex-row items-center gap-1">
                <Icon name="book" size={13} color="fg-muted" />
                <Text class="text-xs text-fg-muted">{bookName()} /</Text>
              </View>
              <Text
                style={{ numberOfLines: 1 }}
                class="min-w-0 flex-1 text-sm font-semibold text-fg-primary"
              >
                {committed()?.title ?? state().title}
              </Text>
              <PanelIconButton
                icon="newTab"
                label="在新标签页打开"
                onPress={() => openTab({ kind: "document", id: props.documentId })}
              />
              <PanelIconButton
                icon="search"
                label="查找"
                onPress={() => triggerFind(false)}
              />
              <PanelIconButton
                icon="history"
                label="本地历史版本"
                onPress={() => historyOpen.update((v) => !v)}
              />
              <ChromeButton
                icon={isFavorite() ? "starFilled" : "star"}
                label={isFavorite() ? "取消收藏文档" : "收藏文档"}
                compact={true}
                selected={isFavorite()}
                tone={isFavorite() ? "warning" : "default"}
                onPress={() =>
                  requireWorkspace().setDocumentFavorite(props.documentId, !isFavorite())
                }
              />
              <Menu
                popupClass="w-[180px]"
                trigger={
                  <PanelIconButton
                    icon="more"
                    label="更多"
                    onPress={() => {}}
                  />
                }
              >
                <MenuItem
                  label="从模板新建…"
                  onSelect={() => activeDialog.set("template")}
                />
                <MenuItem
                  label="导出 Markdown"
                  onSelect={() => runExport("md")}
                />
                <MenuItem
                  label="导出 HTML"
                  onSelect={() => runExport("html")}
                />
                <MenuSeparator />
                <MenuDangerItem
                  label="移入回收站"
                  onSelect={() => activeDialog.set("trash")}
                />
              </Menu>
              <Button
                variant="primary"
                size="sm"
                label="编辑"
                class="shrink-0"
                onPress={requestEdit}
              />
            </View>
          }
        >
          <View class="flex-row items-center gap-3 border-b border-border-subtle px-4 py-2">
            <View class="min-w-0 flex-1 flex-row items-center gap-2">
              <Icon name="book" size={16} color="fg-muted" />
              <Text style={{ numberOfLines: 1 }} class="min-w-0 flex-1 text-[13px] text-fg-muted">
                {bookName()}
              </Text>
            </View>
            <View class="flex-row items-center gap-2">
              <Text
                role="status"
                class={`text-xs ${
                  !isComposing() &&
                  (state().saveState === "failed" || state().saveState === "conflict")
                    ? "text-danger"
                    : "text-fg-muted"
                }`}
              >
                {saveStatusText(state())}
              </Text>
              <If when={!isComposing() && state().saveState === "failed"}>
                <Button variant="soft" size="sm" label="重试" onPress={retrySave} />
              </If>
              <If when={!isComposing() && state().saveState === "conflict"}>
                <Button variant="soft" size="sm" label="处理冲突…" onPress={resolveConflict} />
              </If>
            </View>
            <PanelIconButton
              icon="history"
              label="本地历史版本"
              onPress={() => historyOpen.update((v) => !v)}
            />
            <Button
              variant="positive"
              size="sm"
              label="完成"
              disabled={isComposing()}
              class="shrink-0"
              onPress={finishEditing}
            />
          </View>
        </If>

        <View class="min-h-0 flex-1 flex-row gap-3">
          <If when={workspaceId() !== null}>
            <DocumentCanvas
              class="min-w-0 flex-1"
              workspaceId={workspaceId()!}
              tabId={props.tabId}
              documentId={props.documentId}
              paperWidth={paperWidth()}
              showWordCount={showWordCount()}
              outlineJump={encodedOutline()}
              findTrigger={findTrigger()}
              editOnOpen={props.editOnOpen ?? false}
              autoFocusBody={true}
              onOpenTask={(e) => openTaskDetail(e.taskId)}
              onOpenDocument={(e) => openOrFocus({ kind: "document", id: e.documentId })}
              onOpenHistory={() => historyOpen.update((v) => !v)}
              onOpenExport={() => activeDialog.set("export")}
              onSaveStateChange={(e) => handleSaveStateChange(e.state)}
              onComposingChange={(e) => {
                canvasState.update((prev) =>
                  prev ? { ...prev, composing: e.composing } : prev,
                );
              }}
              onHeadingsChange={(e) => handleHeadingsChange(e.headings)}
              onFocusEditingTab={(e) => activateTabById(e.tabId)}
            />
          </If>

          <If when={showOutline()}>
            <OutlinePopover
              headings={headings()}
              onJump={(ordinal) => requestOutlineJump(props.tabId, ordinal)}
            />
          </If>

          <If when={historyOpen()}>
            <HistoryDrawer
              tabId={props.tabId}
              documentId={props.documentId}
              canRestore={!isEditing()}
              shownVersion={isEditing() ? null : (committed()?.version ?? null)}
              onClose={() => historyOpen.set(false)}
            />
          </If>
        </View>

        <DialogCard
          open={activeDialog() === "template"}
          title="从模板新建"
          description="在当前文档所在目录创建新文档。"
          onOpenChange={(open) => {
            if (!open) activeDialog.set(null);
          }}
          footer={
            <Button variant="ghost" label="取消" onPress={() => activeDialog.set(null)} />
          }
        >
          <View class="gap-2">
            <Each of={DOCUMENT_TEMPLATES} key={(tpl) => tpl.title}>
              {(tpl) => (
                <Button
                  variant="soft"
                  label={tpl().title}
                  class="justify-start"
                  onPress={() => {
                    const title = tpl().title;
                    const body = templateMarkdown(tpl());
                    activeDialog.set(null);
                    createFromTemplate(title, body);
                  }}
                />
              )}
            </Each>
          </View>
        </DialogCard>

        <DialogCard
          open={activeDialog() === "export"}
          title="导出文档"
          description="选择导出格式并保存为本地文件。"
          onOpenChange={(open) => {
            if (!open) activeDialog.set(null);
          }}
          footer={
            <Button variant="ghost" label="取消" onPress={() => activeDialog.set(null)} />
          }
        >
          <View class="gap-2">
            <Button
              variant="soft"
              label="导出 Markdown (.md)"
              class="justify-start"
              onPress={() => {
                activeDialog.set(null);
                runExport("md");
              }}
            />
            <Button
              variant="soft"
              label="导出 HTML (.html)"
              class="justify-start"
              onPress={() => {
                activeDialog.set(null);
                runExport("html");
              }}
            />
          </View>
        </DialogCard>

        <DialogCard
          open={activeDialog() === "trash"}
          role="alertdialog"
          title={`将「${committed()?.title ?? ""}」移入回收站？`}
          description="其下的目录分组和文档也会移入回收站，可以一并恢复。"
          onOpenChange={(open) => {
            if (!open) activeDialog.set(null);
          }}
          footer={
            <>
              <Button variant="ghost" label="取消" onPress={() => activeDialog.set(null)} />
              <Button
                variant="danger"
                label="确认移入回收站"
                onPress={() => {
                  activeDialog.set(null);
                  confirmTrashDocument();
                }}
              />
            </>
          }
        >
          <View />
        </DialogCard>
      </View>
    </If>
  );
}

/** Route adapter wired into `ROUTE_RENDERERS.document`. */
export function DocumentRouteView(props: { tabId: number; documentId: number }) {
  return (
    <DocumentPage
      tabId={props.tabId}
      documentId={props.documentId}
      editOnOpen={tabEditingDocument(props.tabId) === props.documentId}
    />
  );
}
