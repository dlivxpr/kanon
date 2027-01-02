import {
  DocumentCanvas,
  type DocumentCanvasRef,
  type DocumentCanvasStateDto,
  type DocumentHeadingDto,
  KanonRuntime,
  type TagDto,
} from "kanon-native";
import { cleanup, computed, effect, linkedSignal, signal, Text, View } from "nsh";
import { FileDialog, isAvailable } from "nsh/desktop";

import { DOCUMENT_FIND, DOCUMENT_REPLACE, onViewAction, TOGGLE_READ_EDIT } from "../shell/keymap";
import { openTaskDetail } from "../shell/task-row";
import {
  activateTabById,
  activeTab,
  openOrFocus,
  openTab,
  outlineRequest,
  PREF_DOCUMENT_WIDTH,
  PREF_OUTLINE,
  PREF_WORD_COUNT,
  panelOpen,
  preference,
  preferenceEnabled,
  requestOutlineJump,
  requireWorkspace,
  setPreference,
  setTabDocumentHeadings,
  setTabEditingDocument,
  tabEditingDocument,
  workspaceId,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  AlertDialog,
  BareButton,
  Button,
  Chip,
  ChromeButton,
  confirmAction,
  DialogCard,
  EmptyState,
  Icon,
  Input,
  Menu,
  MenuDangerItem,
  MenuItem,
  MenuSeparator,
  PanelIconButton,
  Popover,
} from "../ui";
import { type DocumentExportFormat, exportDocumentFile } from "./export";
import { HistoryDrawer } from "./history-drawer";
import { extractMarkdownOutline, OutlinePopover } from "./outline-popover";

export { exportDocumentFile, sanitizeDocumentFileName } from "./export";
export { HistoryDrawer } from "./history-drawer";
export { extractMarkdownOutline, OutlinePopover } from "./outline-popover";

type DocumentDialogKind = "template" | "export" | null;

function defaultCanvasState(
  title: string,
  wordCount: number,
  version: number,
): DocumentCanvasStateDto {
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

function DocumentTagsPopover(props: {
  documentId: number;
  tags: TagDto[];
  onNotice: (message: string | null) => void;
}) {
  const open = linkedSignal<boolean>(() => {
    void props.documentId;
    return false;
  });
  const draft = linkedSignal<string>(() => {
    void props.documentId;
    return "";
  });

  const availableTags = computed<TagDto[]>(() => {
    workspaceRevision();
    const ws = workspaceInstance();
    if (!ws) return [];
    const attached = new Set(props.tags.map((t) => t.id));
    return ws
      .tagUsages()
      .map((u) => u.tag)
      .filter((t) => !attached.has(t.id));
  });

  const addTag = () => {
    const trimmed = draft().trim().replace(/^#+/, "").trim();
    if (!trimmed) return;
    try {
      const nextNames = [...props.tags.map((t) => t.name), trimmed];
      requireWorkspace().setDocumentTags(props.documentId, nextNames);
      draft.set("");
      props.onNotice(null);
    } catch (err) {
      props.onNotice(`添加标签失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
    }
  };

  return (
    <Popover
      testID="document-tags-popover"
      open={open()}
      onOpenChange={(e) => open.set(e.open)}
      placement="bottom"
      align="end"
      offset={6}
      popupClass="w-[260px] flex-col gap-2.5 p-3"
      trigger={
        <PanelIconButton
          testID="document-tags-trigger"
          icon="tag"
          label="文档标签"
          selected={open()}
          hasPopup={true}
          expanded={open()}
        />
      }
    >
      <View class="flex-row items-center gap-1.5">
        <Input
          testID="document-tag-input"
          accessibilityLabel="添加文档标签"
          placeholder="输入标签名，回车添加"
          autoCorrect={false}
          spellCheck={false}
          value={draft()}
          class="min-w-0 flex-1"
          onChange={(e) => draft.set(e.value)}
          onSubmit={addTag}
        />
        <Button
          testID="document-tag-add"
          variant="soft"
          size="sm"
          label="添加"
          disabled={draft().trim().length === 0}
          class="shrink-0"
          onPress={addTag}
        />
      </View>

      <If when={props.tags.length > 0} else={<Text class="text-xs text-fg-muted">暂无标签</Text>}>
        <View class="flex-row flex-wrap gap-1.5">
          <Each of={props.tags} key={(tag) => tag.id}>
            {(tag) => (
              <View class="flex-row items-center gap-1 rounded-(--radius-row) bg-info-soft px-2 py-0.5">
                <BareButton
                  accessibilityLabel={`打开标签 ${tag().name}`}
                  onPress={() => {
                    const id = tag().id;
                    open.set(false);
                    openOrFocus({ kind: "tag", id });
                  }}
                  class="focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Text class="text-xs text-info">#{tag().name}</Text>
                </BareButton>
                <BareButton
                  accessibilityLabel={`移除标签 ${tag().name}`}
                  onPress={() => requireWorkspace().detachDocumentTag(props.documentId, tag().id)}
                  class="rounded-full p-0.5 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Icon name="close" size={11} color="info" />
                </BareButton>
              </View>
            )}
          </Each>
        </View>
      </If>

      <If when={availableTags().length > 0}>
        <View class="flex-col gap-1 border-t border-border-subtle pt-2">
          <Text class="text-xs text-fg-muted">已有标签</Text>
          <View class="flex-row flex-wrap gap-1">
            <Each of={availableTags()} key={(tag) => tag.id}>
              {(tag) => (
                <BareButton
                  accessibilityLabel={`绑定标签 ${tag().name}`}
                  onPress={() => requireWorkspace().attachDocumentTag(props.documentId, tag().id)}
                  class="rounded-(--radius-row) border border-border-subtle px-2 py-0.5 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Text class="text-xs text-fg-body">+{tag().name}</Text>
                </BareButton>
              )}
            </Each>
          </View>
        </View>
      </If>
    </Popover>
  );
}

function DocumentMoreMenu(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  paperWidthLabel: string;
  onToggleWidth: () => void;
  onTemplate: () => void;
  onSaveAsTemplate: () => void;
  onExportMd: () => void;
  onExportHtml: () => void;
  onTrash?: () => void;
}) {
  return (
    <Menu
      open={props.open}
      placement="bottom"
      align="end"
      onOpenChange={(e) => props.onOpenChange(e.open)}
      popupClass="w-[180px]"
      trigger={
        <PanelIconButton
          icon="more"
          label="更多"
          selected={props.open}
          hasPopup={true}
          expanded={props.open}
        />
      }
    >
      <MenuItem label={props.paperWidthLabel} onSelect={props.onToggleWidth} />
      <MenuSeparator />
      <MenuItem label="从模板新建…" onSelect={props.onTemplate} />
      <MenuItem label="另存为模板" onSelect={props.onSaveAsTemplate} />
      <MenuItem label="导出 Markdown" onSelect={props.onExportMd} />
      <MenuItem label="导出 HTML" onSelect={props.onExportHtml} />
      <If when={props.onTrash !== undefined}>
        <MenuSeparator />
        <MenuDangerItem label="移入回收站" onSelect={() => props.onTrash?.()} />
      </If>
    </Menu>
  );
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
  const canvasState = linkedSignal<DocumentCanvasStateDto | null>(() => {
    void props.documentId;
    return null;
  });
  const liveHeadings = linkedSignal<DocumentHeadingDto[] | null>(() => {
    void props.documentId;
    return null;
  });
  const canvasRef = signal<DocumentCanvasRef | null>(null);
  let lastHandledOutlineNonce = 0;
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

  const docTags = computed<TagDto[]>(() => {
    const docId = props.documentId;
    if (typeof docId !== "number") return [];
    workspaceRevision();
    return workspaceInstance()?.documentTags(docId) ?? [];
  });

  const customTemplates = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.customTemplates() ?? [];
  });

  const adjacentDocs = computed<{
    prev: { id: number; title: string } | null;
    next: { id: number; title: string } | null;
  }>(() => {
    const doc = committed();
    if (!doc) return { prev: null, next: null };
    workspaceRevision();
    const outline = workspaceInstance()?.catalogOutline(doc.bookId) ?? [];
    const docs = outline
      .filter((entry) => entry.node.documentId !== null)
      .map((entry) => ({ id: entry.node.documentId!, title: entry.node.title }));
    const idx = docs.findIndex((item) => item.id === doc.id);
    if (idx < 0) return { prev: null, next: null };
    return {
      prev: idx > 0 ? docs[idx - 1] : null,
      next: idx + 1 < docs.length ? docs[idx + 1] : null,
    };
  });

  const saveAsTemplate = () => {
    const ws = workspaceInstance();
    if (!ws) return;
    try {
      ws.saveDocumentAsTemplate(props.documentId, null);
      showNotice("已保存为自定义模板");
    } catch (err) {
      showNotice(`保存模板失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
    }
  };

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
  const moreMenuOpen = linkedSignal<boolean>(() => {
    void props.documentId;
    void isEditing();
    return false;
  });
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

  effect(() => {
    const req = outlineRequest();
    const ref = canvasRef();
    if (!req || !ref || req.tabId !== props.tabId) return;
    if (req.nonce === lastHandledOutlineNonce) return;
    lastHandledOutlineNonce = req.nonce;
    ref.jumpToHeading(req.ordinal);
  });

  const paperWidth = computed<"standard" | "wide">(() =>
    preference(PREF_DOCUMENT_WIDTH) === "wide" ? "wide" : "standard",
  );
  const togglePaperWidth = () => {
    setPreference(PREF_DOCUMENT_WIDTH, paperWidth() === "wide" ? "standard" : "wide");
  };
  const paperWidthLabel = computed(() =>
    paperWidth() === "wide" ? "切换标准纸面" : "切换宽屏画布",
  );
  const showWordCount = computed<boolean>(() => preferenceEnabled(PREF_WORD_COUNT, true));
  const showOutline = computed<boolean>(
    () => (props.showOutlineRail ?? true) && !panelOpen() && preferenceEnabled(PREF_OUTLINE, true),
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
      openOrFocus({ kind: "document", id: created.id });
      const targetTabId = activeTab().id;
      const outcome = ws.acquireEditorLock(targetTabId, created.id);
      if (outcome.outcome === "granted") {
        setTabEditingDocument(targetTabId, created.id);
      }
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

  const requestTrashDocument = () => {
    const doc = committed();
    if (!doc) return;
    void (async () => {
      const confirmed = await confirmAction({
        title: `将「${doc.title}」移入回收站？`,
        description: "其下的目录分组和文档也会移入回收站，可以一并恢复。",
        confirmLabel: "确认移入回收站",
        closeOnEscape: true,
      });
      if (confirmed) {
        confirmTrashDocument();
      }
    })();
  };

  const triggerFind = (replace: boolean) => {
    canvasRef()?.openFind(replace);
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
      else={<EmptyState title="文档不存在" hint="它可能已被删除；关闭此标签页即可" />}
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
              <PanelIconButton icon="search" label="查找" onPress={() => triggerFind(false)} />
              <PanelIconButton
                icon="history"
                label="本地历史版本"
                onPress={() => historyOpen.update((v) => !v)}
              />
              <DocumentTagsPopover
                documentId={props.documentId}
                tags={docTags()}
                onNotice={showNotice}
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
              <DocumentMoreMenu
                open={moreMenuOpen()}
                onOpenChange={moreMenuOpen.set}
                paperWidthLabel={paperWidthLabel()}
                onToggleWidth={togglePaperWidth}
                onTemplate={() => activeDialog.set("template")}
                onSaveAsTemplate={saveAsTemplate}
                onExportMd={() => runExport("md")}
                onExportHtml={() => runExport("html")}
                onTrash={requestTrashDocument}
              />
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
              <Text style={{ numberOfLines: 1 }} class="min-w-0 flex-1 text-sm text-fg-muted">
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
            <PanelIconButton icon="search" label="查找与替换" onPress={() => triggerFind(true)} />
            <DocumentTagsPopover
              documentId={props.documentId}
              tags={docTags()}
              onNotice={showNotice}
            />
            <PanelIconButton
              icon="history"
              label="本地历史版本"
              onPress={() => historyOpen.update((v) => !v)}
            />
            <DocumentMoreMenu
              open={moreMenuOpen()}
              onOpenChange={moreMenuOpen.set}
              paperWidthLabel={paperWidthLabel()}
              onToggleWidth={togglePaperWidth}
              onTemplate={() => activeDialog.set("template")}
              onSaveAsTemplate={saveAsTemplate}
              onExportMd={() => runExport("md")}
              onExportHtml={() => runExport("html")}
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

        <If when={!isEditing() && docTags().length > 0}>
          <View
            testID="document-tags-bar"
            class="flex-row flex-wrap items-center gap-1.5 border-b border-border-subtle px-4 py-1.5"
          >
            <Icon name="tag" size={12} color="fg-muted" />
            <Each of={docTags()} key={(tag) => tag.id}>
              {(tag) => (
                <BareButton
                  accessibilityLabel={`查看标签 ${tag().name}`}
                  onPress={() => openOrFocus({ kind: "tag", id: tag().id })}
                  class="rounded-(--radius-row) focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Chip label={`#${tag().name}`} tone="info" />
                </BareButton>
              )}
            </Each>
          </View>
        </If>

        <View class="min-h-0 flex-1 flex-row gap-3">
          {workspaceId() !== null ? (
            <DocumentCanvas
              ref={(ref) => canvasRef.set(ref)}
              class="min-w-0 flex-1"
              workspaceId={workspaceId()!}
              tabId={props.tabId}
              documentId={props.documentId}
              paperWidth={paperWidth()}
              showWordCount={showWordCount()}
              editOnOpen={props.editOnOpen ?? false}
              autoFocusBody={true}
              onOpenTask={(e) => openTaskDetail(e.taskId)}
              onOpenDocument={(e) => openOrFocus({ kind: "document", id: e.documentId })}
              onOpenHistory={() => historyOpen.update((v) => !v)}
              onOpenExport={() => activeDialog.set("export")}
              onRequestInsertAsset={(e) => {
                void (async () => {
                  if (!isAvailable) {
                    showNotice("当前环境不支持打开本地文件");
                    return;
                  }
                  const picked = await FileDialog.openFile({
                    title: e.imageOnly ? "选择图片" : "选择附件",
                    filters: e.imageOnly
                      ? [{ name: "图片", extensions: ["png", "jpg", "jpeg", "gif", "webp", "svg"] }]
                      : undefined,
                  });
                  if (!picked) return;
                  canvasRef()?.insertAssetFile(picked);
                })();
              }}
              onExportAsset={(e) => {
                void (async () => {
                  if (!isAvailable) {
                    showNotice("当前环境不支持保存文件");
                    return;
                  }
                  const dest = await FileDialog.saveFile({
                    title: "另存为附件",
                    fileName: e.fileName,
                  });
                  if (!dest) return;
                  try {
                    await requireWorkspace().exportDocumentAsset(e.assetId, dest);
                    showNotice(`已保存附件：${e.fileName}`);
                  } catch (err) {
                    showNotice(`保存附件失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
                  }
                })();
              }}
              onSaveStateChange={(e) => handleSaveStateChange(e.state)}
              onComposingChange={(e) => {
                canvasState.update((prev) => (prev ? { ...prev, composing: e.composing } : prev));
              }}
              onHeadingsChange={(e) => handleHeadingsChange(e.headings)}
              onFocusEditingTab={(e) => activateTabById(e.tabId)}
            />
          ) : null}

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

        <If
          when={
            !isEditing() &&
            activeTab().current.kind === "document" &&
            (adjacentDocs().prev !== null || adjacentDocs().next !== null)
          }
        >
          <View
            testID="document-prev-next"
            class="flex-row items-center justify-between gap-3 border-t border-border-subtle px-4 py-2"
          >
            <If when={adjacentDocs().prev} else={<View />}>
              {(prev) => (
                <BareButton
                  testID="document-nav-prev"
                  accessibilityLabel={`打开上一篇：${prev().title}`}
                  onPress={() => openOrFocus({ kind: "document", id: prev().id })}
                  class="min-w-0 flex-row items-center gap-1.5 rounded-(--radius-row) px-2 py-1 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Icon name="left" size={13} color="fg-muted" />
                  <Text style={{ numberOfLines: 1 }} class="text-xs text-fg-body">
                    上一篇：{prev().title}
                  </Text>
                </BareButton>
              )}
            </If>
            <If when={adjacentDocs().next} else={<View />}>
              {(next) => (
                <BareButton
                  testID="document-nav-next"
                  accessibilityLabel={`打开下一篇：${next().title}`}
                  onPress={() => openOrFocus({ kind: "document", id: next().id })}
                  class="min-w-0 flex-row items-center gap-1.5 rounded-(--radius-row) px-2 py-1 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Text style={{ numberOfLines: 1 }} class="text-xs text-fg-body">
                    下一篇：{next().title}
                  </Text>
                  <Icon name="right" size={13} color="fg-muted" />
                </BareButton>
              )}
            </If>
          </View>
        </If>

        <DialogCard
          open={activeDialog() === "template"}
          title="从模板新建"
          description="在当前文档所在目录创建新文档。"
          onOpenChange={(open) => {
            if (!open) activeDialog.set(null);
          }}
          footer={<Button variant="ghost" label="取消" onPress={() => activeDialog.set(null)} />}
        >
          <View class="gap-2">
            <Each of={KanonRuntime.documentTemplates()} key={(tpl) => tpl.title}>
              {(tpl) => (
                <Button
                  variant="soft"
                  label={tpl().title}
                  class="justify-start"
                  onPress={() => {
                    const title = tpl().title;
                    const body = tpl().markdown;
                    activeDialog.set(null);
                    createFromTemplate(title, body);
                  }}
                />
              )}
            </Each>
            <If when={customTemplates().length > 0}>
              <View class="gap-1.5 border-t border-border-subtle pt-2">
                <Text class="text-xs font-medium text-fg-muted">自定义模板</Text>
                <Each of={customTemplates()} key={(tpl) => tpl.id}>
                  {(tpl) => (
                    <View class="flex-row items-center gap-1.5">
                      <Button
                        variant="soft"
                        label={tpl().title}
                        class="min-w-0 flex-1 justify-start"
                        onPress={() => {
                          const title = tpl().title;
                          const body = tpl().markdown;
                          activeDialog.set(null);
                          createFromTemplate(title, body);
                        }}
                      />
                      <PanelIconButton
                        icon="trash"
                        label={`删除模板 ${tpl().title}`}
                        onPress={() => requireWorkspace().deleteCustomTemplate(tpl().id)}
                      />
                    </View>
                  )}
                </Each>
              </View>
            </If>
          </View>
        </DialogCard>

        <DialogCard
          open={activeDialog() === "export"}
          title="导出文档"
          description="选择导出格式并保存为本地文件。"
          onOpenChange={(open) => {
            if (!open) activeDialog.set(null);
          }}
          footer={<Button variant="ghost" label="取消" onPress={() => activeDialog.set(null)} />}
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
