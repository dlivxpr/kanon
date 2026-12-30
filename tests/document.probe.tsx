import { computed, mount, signal, Text, View } from "nsh";

import { DocumentPage } from "../src/document";
import { ContextPanel } from "../src/shell/context";
import {
  DOCUMENT_FIND,
  DOCUMENT_REPLACE,
  dispatchViewAction,
  TOGGLE_READ_EDIT,
} from "../src/shell/keymap";
import {
  activeTab,
  disposeWorkspaceStore,
  initWorkspaceStore,
  openTab,
  panelOpen,
  resetShellState,
  selectTab,
  setPanelChoice,
  setPanelOpen,
  setTabSelectedDate,
  tabs,
  workspaceInstance,
  workspaceReady,
  workspaceRevision,
  workspaceToday,
} from "../src/store";
import { TodayView } from "../src/today";

export interface DocumentProbeState {
  bookId: number;
  docId: number;
  otherDocId: number;
  taskId: number;
  tab1Id: number;
  tab2Id: number;
}

const seedSignal = signal<DocumentProbeState | null>(null);
const probeError = signal<string | null>(null);
let draftCounter = 0;

async function bootstrapProbe(): Promise<void> {
  resetShellState();
  disposeWorkspaceStore();
  const ws = await initWorkspaceStore({ forceReopen: true });
  const existingBooks = ws.knowledgeBases();
  let bookId: number;
  let docId: number;
  let otherDocId: number;
  let taskId: number;

  if (existingBooks.length > 0) {
    bookId = existingBooks[0].id;
    const outline = ws.catalogOutline(bookId);
    docId =
      outline.find((e) => e.node.documentId !== null && e.node.title === "测试文档")?.node
        .documentId ?? 0;
    otherDocId =
      outline.find((e) => e.node.documentId !== null && e.node.title === "关联目标文档")?.node
        .documentId ?? 0;
    taskId = ws.tasksForDate(ws.clockSnapshot().today)[0]?.task.id ?? 0;
  } else {
    const book = ws.createKnowledgeBase("技术手册");
    bookId = book.id;
    const otherDoc = ws.createDocumentWithBody(bookId, null, "关联目标文档", "# 目标\n\n目标正文");
    otherDocId = otherDoc.id;
    const task = ws.createTask({
      title: "验证跨视图同步",
      scheduledDate: ws.clockSnapshot().today,
    });
    taskId = task.task.id;
    const body = [
      "# 第一章 概览",
      "",
      "- [ ] 本地清单项",
      "",
      "## 第二节 细节",
      "",
      `@task(${taskId})`,
      "",
      `参见 @m{document:${otherDocId}}(关联目标文档)`,
    ].join("\n");
    const doc = ws.createDocumentWithBody(bookId, null, "测试文档", body);
    docId = doc.id;
  }

  // Open Tab 1 and Tab 2 pointing at the same Document to verify single-editor locking.
  selectTab(0);
  setTabSelectedDate(ws.clockSnapshot().today);
  const tab1Id = activeTab().id;
  setPanelOpen(false, false);
  openTab({ kind: "document", id: docId });
  const tab2Id = activeTab().id;
  selectTab(0);

  seedSignal.set({ bookId, docId, otherDocId, taskId, tab1Id, tab2Id });
}

function DocumentProbeApp() {
  void bootstrapProbe().catch((err) => probeError.set(String(err)));

  const probeSnapshot = computed<string>(() => {
    const seed = seedSignal();
    const ws = workspaceInstance();
    if (!seed || !ws) return "{}";
    workspaceRevision();
    const doc = ws.document(seed.docId);
    const task = ws.task(seed.taskId);
    const revisions = ws.documentRevisions(seed.docId);
    const todayTasks = ws.tasksForDate(workspaceToday() ?? "");
    return JSON.stringify({
      docId: seed.docId,
      docTitle: doc?.title ?? "",
      docBody: doc?.body ?? "",
      docVersion: doc?.version ?? 0,
      taskId: seed.taskId,
      taskStatus: task?.task.status ?? "missing",
      taskTrashed: task?.task.trashedAt !== null,
      inboxCount: ws.inboxCount(),
      todayTaskCount: todayTasks.length,
      revisionCount: revisions.length,
      revisions: revisions.map((r) => ({ id: r.id, name: r.name, title: r.title, body: r.body })),
      activeTabId: activeTab().id,
      tabCount: tabs().length,
    });
  });

  const activeDocId = computed(() => seedSignal()?.docId ?? 0);

  return (
    <View class="min-h-0 flex-1 flex-col bg-panel-bg text-fg-primary">
      <Text testID="probe-snapshot" class="text-[1px] opacity-0">
        {probeSnapshot()}
      </Text>
      <If when={probeError()}>{(err) => <Text testID="probe-error">{err()}</Text>}</If>

      <View class="flex-row items-center gap-1 border-b border-border-subtle px-2 py-1">
        <Text
          testID="switch-tab-1"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            if (seed) selectTab(tabs().findIndex((t) => t.id === seed.tab1Id));
          }}
          class="px-2 py-1 text-xs"
        >
          标签1
        </Text>
        <Text
          testID="switch-tab-2"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            if (seed) selectTab(tabs().findIndex((t) => t.id === seed.tab2Id));
          }}
          class="px-2 py-1 text-xs"
        >
          标签2
        </Text>
        <Text
          testID="toggle-outline-panel"
          role="button"
          onPress={() => {
            setPanelChoice("outline");
            setPanelOpen(!panelOpen(), false);
          }}
          class="px-2 py-1 text-xs"
        >
          切换大纲面板
        </Text>
        <Text
          testID="simulate-external-write"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            const ws = workspaceInstance();
            if (!seed || !ws) return;
            ws.saveDocument(seed.docId, "外部修改标题", "外部写入正文");
          }}
          class="px-2 py-1 text-xs"
        >
          外部写入
        </Text>
        <Text
          testID="simulate-draft-edit"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            const ws = workspaceInstance();
            if (!seed || !ws) return;
            draftCounter += 1;
            ws.updateEditorDraft(
              activeTab().id,
              seed.docId,
              draftCounter === 1 ? "草稿标题" : `冲突草稿标题 ${draftCounter}`,
              draftCounter === 1 ? "草稿正文" : `冲突草稿正文 ${draftCounter}`,
            );
          }}
          class="px-2 py-1 text-xs"
        >
          修改草稿
        </Text>
        <Text
          testID="simulate-flush"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            const ws = workspaceInstance();
            if (!seed || !ws) return;
            ws.flushEditor(activeTab().id, seed.docId);
          }}
          class="px-2 py-1 text-xs"
        >
          触发保存
        </Text>
        <Text
          testID="simulate-compose-start"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            const ws = workspaceInstance();
            if (!seed || !ws) return;
            ws.setEditorComposing(activeTab().id, seed.docId, false, true);
          }}
          class="px-2 py-1 text-xs"
        >
          开始组字
        </Text>
        <Text
          testID="simulate-compose-end"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            const ws = workspaceInstance();
            if (!seed || !ws) return;
            ws.setEditorComposing(activeTab().id, seed.docId, false, false);
          }}
          class="px-2 py-1 text-xs"
        >
          结束组字
        </Text>
        <Text
          testID="simulate-trash-task"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            const ws = workspaceInstance();
            if (!seed || !ws) return;
            ws.moveTaskToTrash(seed.taskId);
          }}
          class="px-2 py-1 text-xs"
        >
          删除任务
        </Text>
        <Text
          testID="simulate-restore-task"
          role="button"
          onPress={() => {
            const seed = seedSignal();
            const ws = workspaceInstance();
            if (!seed || !ws) return;
            ws.restoreTask(seed.taskId);
          }}
          class="px-2 py-1 text-xs"
        >
          恢复任务
        </Text>
        <Text
          testID="dispatch-find"
          role="button"
          onPress={() => dispatchViewAction(DOCUMENT_FIND)}
          class="px-2 py-1 text-xs"
        >
          菜单查找
        </Text>
        <Text
          testID="dispatch-replace"
          role="button"
          onPress={() => dispatchViewAction(DOCUMENT_REPLACE)}
          class="px-2 py-1 text-xs"
        >
          菜单替换
        </Text>
        <Text
          testID="dispatch-toggle-edit"
          role="button"
          onPress={() => dispatchViewAction(TOGGLE_READ_EDIT)}
          class="px-2 py-1 text-xs"
        >
          菜单切换编辑
        </Text>
      </View>

      <If when={workspaceReady() && seedSignal() !== null}>
        <View class="min-h-0 flex-1 flex-row">
          <DocumentPage tabId={activeTab().id} documentId={activeDocId()} class="min-w-0 flex-1" />
          <View
            testID="mounted-today-sync"
            class="w-[340px] shrink-0 border-l border-border-subtle"
          >
            <TodayView />
          </View>
          <If when={panelOpen()}>
            <View class="w-[292px] shrink-0 border-l border-border-subtle">
              <ContextPanel />
            </View>
          </If>
        </View>
      </If>
    </View>
  );
}

mount(DocumentProbeApp);
