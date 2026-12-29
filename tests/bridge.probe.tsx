import { KanonRuntime, KanonWorkspace, type Accessor, type ClockSnapshotDto } from "kanon-native";
import { mount, signal, Text, View } from "nsh";

interface ProbeResult {
  name: string;
  ok: boolean;
  detail?: unknown;
  error?: string;
}

const results = signal<ProbeResult[]>([]);
const revText = signal("uninit");
const clockText = signal("uninit");
const editorRevText = signal("uninit");
const defaultPathText = signal("");

function record(name: string, detail?: unknown) {
  results.update((prev) => [...prev, { name, ok: true, detail }]);
}

function recordError(name: string, err: unknown) {
  results.update((prev) => [...prev, { name, ok: false, error: String(err) }]);
}

function assert(cond: unknown, msg: string): asserts cond {
  if (!cond) throw new Error(msg);
}

function parseHexLuminance(hex: string): number {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (!m) throw new Error(`bad hex: ${hex}`);
  const lin = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * lin(parseInt(m[1], 16)) + 0.7152 * lin(parseInt(m[2], 16)) + 0.0722 * lin(parseInt(m[3], 16));
}

function contrastRatio(a: string, b: string): number {
  const la = parseHexLuminance(a);
  const lb = parseHexLuminance(b);
  const [hi, lo] = la >= lb ? [la, lb] : [lb, la];
  return (hi + 0.05) / (lo + 0.05);
}

let activeRev: Accessor<number> | null = null;
let activeClock: Accessor<ClockSnapshotDto> | null = null;
let activeEditorRev: Accessor<number> | null = null;
let liveWs: KanonWorkspace | null = null;
const liveRevAccessor = signal<{ read: Accessor<number> } | null>(null);
const liveClockAccessor = signal<{ read: Accessor<ClockSnapshotDto> } | null>(null);
const liveEditorRevAccessor = signal<{ read: Accessor<number> } | null>(null);

async function runCoreSmoke() {
  try {
    const resolved = KanonRuntime.defaultWorkspacePath();
    defaultPathText.set(resolved ?? "");
    assert(resolved && resolved.length > 0, "defaultWorkspacePath should be overridden");

    const ws1 = KanonWorkspace.open(resolved, null);
    const ws2 = KanonWorkspace.openInMemory("2026-11-20 09:30");
    assert(ws1.id > 0 && ws2.id > 0 && ws1.id !== ws2.id, "workspace IDs must be unique");
    const norm = (p: string) => p.replace(/\\/g, "/");
    assert(
      ws1.dbPath !== null && norm(ws1.dbPath).endsWith(norm(resolved).replace(/^\/tmp\//, "/")),
      `dbPath should match opened path: got ${ws1.dbPath}, expected ${resolved}`,
    );
    assert(ws2.dbPath === null, "in-memory dbPath should be null");

    liveWs = ws1;
    activeRev = await ws1.revision();
    activeClock = await ws1.clockNow();
    activeEditorRev = await ws1.editorRevision();

    liveRevAccessor.set({ read: activeRev });
    liveClockAccessor.set({ read: activeClock });
    liveEditorRevAccessor.set({ read: activeEditorRev });

    revText.set(String(activeRev()));
    clockText.set(activeClock().now);
    editorRevText.set(String(activeEditorRev()));

    // Check HostClock came through from open({ clock: { time } }).
    assert(activeClock().isManual === true, "HostClock should report isManual=true");
    assert(activeClock().now === "2026-11-20 10:15", `unexpected HostClock now: ${activeClock().now}`);

    // Dispose ws2 and ensure reuse throws TypeError.
    ws2.dispose();
    let threw = false;
    try {
      ws2.workspaceStatus();
    } catch (e) {
      threw = String(e).includes("disposed");
    }
    assert(threw, "using disposed workspace must throw");

    record("lifecycle", { id1: ws1.id, clock: activeClock().now, defaultPath: resolved });
  } catch (e) {
    recordError("lifecycle", e);
  }
}

function runDomainCrud() {
  try {
    const ws = liveWs;
    assert(ws !== null, "liveWs not initialized");

    // Preferences
    ws.setPreference("accent", "cobalt");
    assert(ws.preference("accent") === "cobalt", "preference roundtrip failed");

    // Knowledge Base & Catalog Nodes
    const book = ws.createKnowledgeBase("产品手册");
    ws.updateKnowledgeBase(book.id, { description: "核心说明", icon: "book", color: "#3b82f6" });
    ws.setKnowledgeBaseFavorite(book.id, true);
    const group = ws.createCatalogNode(book.id, null, "第一章");
    const doc = ws.createDocumentWithBody(book.id, group.id, "架构说明", "# 架构\n\n- [ ] 待转任务\n\n@task(0)\n");
    const outline = ws.catalogOutline(book.id);
    assert(outline.length === 2, "expected 2 catalog nodes");
    const docNode = ws.catalogNodeOfDocument(doc.id);
    assert(docNode !== null, "document catalog node missing");
    ws.renameCatalogNode(docNode.id, "系统架构");
    assert(ws.document(doc.id)?.title === "系统架构", "renameCatalogNode should sync document title");

    // Cycle rejection
    let cycleErr = "";
    try {
      ws.moveCatalogNode(group.id, docNode.id, 0);
    } catch (e) {
      cycleErr = String(e);
    }
    assert(cycleErr.includes("[InvalidMove]"), `expected InvalidMove, got ${cycleErr}`);

    // Checklist promotion (ADR-0002)
    const promoted = ws.promoteChecklistItem(doc.id, doc.version + 1, "正文\n\n@task(0)", "跟进重构", null);
    assert(promoted.taskId > 0, "promoted taskId should be positive");
    assert(promoted.document.body.includes(`@task(${promoted.taskId})`), "body should replace placeholder");
    const backlinks = ws.documentsReferencing("task", promoted.taskId);
    assert(backlinks.length === 1 && backlinks[0].sourceDocumentId === doc.id, "backlink missing");

    // Reading checklist toggle (never creates Tasks)
    const taskCountBefore = ws.workspaceStatus().tasks;
    const toggledDoc = ws.toggleReadingChecklist(doc.id, "- [x] 勾选项");
    assert(toggledDoc.body.includes("[x]"), "reading checklist should update body");
    assert(ws.workspaceStatus().tasks === taskCountBefore, "reading checklist must not create tasks");

    // Optimistic locking conflict check
    let staleErr = "";
    try {
      ws.updateDocumentBody(doc.id, "冲突标题", "旧版本写入", doc.version);
    } catch (e) {
      staleErr = String(e);
    }
    assert(staleErr.includes("[StaleDocument]"), `expected StaleDocument, got ${staleErr}`);

    // Revisions & restore
    const rev1 = ws.saveDocumentRevision(doc.id, "初版");
    ws.saveDocument(doc.id, "系统架构", "新内容");
    const restored = ws.restoreDocumentRevision(rev1.id);
    assert(restored.body === "- [x] 勾选项", "restoreDocumentRevision should restore body");
    assert(ws.documentRevisions(doc.id).length >= 2, "revisions should include automatic backup");

    // Document visit & favorites
    ws.setDocumentFavorite(doc.id, true);
    assert(ws.documentIsFavorite(doc.id) === true, "doc should be favorite");
    ws.recordDocumentVisit(doc.id);
    assert(ws.recentDocuments(book.id, "viewed", 10).length === 1, "recent viewed doc missing");

    // Project & Milestone
    const project = ws.createProjectWithBinding("Kanon 迁移", "#3b82f6", "🚀", { kind: "book", bookId: book.id });
    ws.setProjectFavorite(project.id, true);
    assert(ws.projectIsFavorite(project.id) === true, "project should be favorite");
    assert(ws.projectDocumentCount(project.id) === 1, "project should see 1 doc");
    const milestone = ws.createMilestone(project.id, "M2 完成", "2026-12-01");
    ws.updateMilestone(milestone.id, "M2 桥接完成", "2026-12-02");
    assert(ws.milestones(project.id)[0].title === "M2 桥接完成", "milestone update failed");

    // Tasks, Subtasks, Carryover, TaskGroups
    const overdueTask = ws.createTask({
      title: "昨日结转任务",
      scheduledDate: "2026-11-19",
      scheduledTime: "08:30",
      dueDate: "2026-11-25",
      priority: "high",
    });
    assert(ws.carryoverCount() === 1, "expected 1 carryover task");
    const moved = ws.carryover();
    assert(moved === 1, "expected carryover to move 1 task");
    const afterCarryover = ws.task(overdueTask.task.id)?.task;
    assert(afterCarryover?.scheduledDate === "2026-11-20", "carryover should move scheduledDate to today");
    assert(afterCarryover?.scheduledTime === null, "carryover should clear scheduledTime");
    assert(afterCarryover?.dueDate === "2026-11-25", "carryover must preserve dueDate");

    const inboxTask = ws.createTask({ title: "收件箱测试" });
    const sub = ws.addSubtask(inboxTask.task.id, "子项一");
    ws.setSubtaskDone(sub.id, true);
    assert(ws.task(inboxTask.task.id)?.subtasks[0].done === true, "subtask done failed");
    ws.removeSubtask(sub.id);
    assert(ws.task(inboxTask.task.id)?.subtasks.length === 0, "subtask remove failed");

    ws.updateTask(inboxTask.task.id, {
      projectId: { op: "set", value: project.id },
      milestoneId: { op: "set", value: milestone.id },
    });
    const groups = ws.taskGroups({ project: { kind: "project", projectId: project.id } });
    assert(groups.unscheduled.length === 1, "expected 1 unscheduled project task");
    const toggled = ws.toggleTaskCircle(inboxTask.task.id);
    assert(toggled.status === "done", "toggle should mark done");
    assert(ws.toggleTaskCircle(inboxTask.task.id).status === "todo", "second toggle should mark todo");

    // Quick Notes
    const note = ws.publishQuickNote("- [ ] 小记清单\n重要想法", ["效率", "桥接"]);
    ws.setQuickNotePinned(note.id, true);
    ws.toggleQuickNoteCheck(note.id, 0);
    assert(ws.quickNote(note.id)?.content.includes("[x]"), "quick note check toggle failed");
    const extractedTaskId = ws.extractQuickNoteTask(note.id);
    assert(extractedTaskId > 0, "extractQuickNoteTask failed");
    const convertedDocId = ws.convertQuickNoteToDocument(note.id, book.id);
    assert(convertedDocId > 0, "convertQuickNoteToDocument failed");
    assert(ws.liveQuickNote(note.id)?.archived === true, "converted quick note should be archived");

    // Tags rename/merge
    const tagA = ws.ensureTag("临时A");
    ws.attachTag(overdueTask.task.id, tagA.id);
    const mergedId = ws.renameTag(tagA.id, "效率");
    assert(ws.tasksForTag(mergedId).some((t) => t.task.id === overdueTask.task.id), "tag merge should preserve task link");
    assert(ws.tagUsages().some((u) => u.tag.id === mergedId && u.total >= 2), "tagUsages missing merged count");

    // Favorites
    const favs = ws.favorites();
    assert(favs.length >= 3, `expected >= 3 favorites (book, doc, project), got ${favs.length}`);

    // Trash & restore
    ws.moveTaskToTrash(extractedTaskId);
    assert(ws.trashedTasks().some((t) => t.task.id === extractedTaskId), "trashed task missing");
    ws.restoreTask(extractedTaskId);
    assert(ws.trashedTasks().length === 0, "restored task should leave trash");

    // Global Search
    const hits = ws.searchAll("结转", 10);
    assert(hits.tasks.length === 1, "searchAll should find task");
    const bookHits = ws.searchAll("产品手册", 10);
    assert(bookHits.knowledgeBases.length === 1, "searchAll should find knowledge base");
    const projectHits = ws.searchAll("迁移", 10);
    assert(projectHits.projects.length === 1, "searchAll should find project");

    record("domain_crud", {
      status: ws.workspaceStatus(),
      favorites: favs.length,
      docId: doc.id,
      bookId: book.id,
      taskId: overdueTask.task.id,
    });
  } catch (e) {
    recordError("domain_crud", e);
  }
}

async function runAsyncOps() {
  try {
    const ws = liveWs;
    assert(ws !== null, "liveWs not initialized");
    const dbPath = ws.dbPath!;
    const slashIdx = dbPath.lastIndexOf("/");
    const backslashIdx = dbPath.lastIndexOf("\\");
    const sep = Math.max(slashIdx, backslashIdx);
    const joiner = backslashIdx > slashIdx ? "\\" : "/";
    const dir = sep >= 0 ? dbPath.slice(0, sep) : dbPath;
    const backupPath = `${dir}${joiner}backup.sqlite3`;
    const restorePath = `${dir}${joiner}restored.sqlite3`;
    const mdOut = `${dir}${joiner}exported.md`;
    const htmlOut = `${dir}${joiner}exported.html`;

    await ws.exportBackup(backupPath);
    const inspection = await KanonWorkspace.inspectBackup(backupPath);
    assert(inspection.valid === true, `backup should be valid: ${inspection.error}`);
    assert((inspection.status?.tasks ?? 0) >= 1, "backup status should contain tasks");

    await KanonWorkspace.restoreBackupCopy(backupPath, restorePath);
    const restoredWs = KanonWorkspace.open(restorePath, "2026-11-20 10:15");
    assert(restoredWs.workspaceStatus().knowledgeBases >= 1, "restored workspace should preserve books");
    restoredWs.dispose();

    // Reject overwriting existing destination
    let existsErr = "";
    try {
      await KanonWorkspace.restoreBackupCopy(backupPath, restorePath);
    } catch (e) {
      existsErr = String(e);
    }
    assert(existsErr.includes("[Io]"), `expected [Io] error for existing dest, got ${existsErr}`);

    // Export Markdown & HTML, then import the exported Markdown back into the Knowledge Base.
    const book = ws.knowledgeBases()[0];
    const doc = ws.createDocumentWithBody(book.id, null, "导出测试", "## 小节\n\n<script>alert(1)</script>\n\n@task(42)\n@m{task:7}");
    await ws.exportDocumentMarkdown(doc.id, mdOut);
    await ws.exportDocumentHtml(doc.id, htmlOut);

    const imported = await ws.importTextDocument(book.id, null, mdOut, "导入标题");
    assert(imported.title === "导入标题", "importTextDocument should honor titleOverride");
    assert(imported.body.includes("＃") === false && imported.body.includes("## 小节"), "imported body should keep markdown");
    assert(imported.body.includes("＠task(42)"), "importTextDocument should neutralize @task(");
    assert(imported.body.includes("＠m{task:7}"), "importTextDocument should neutralize @m{");

    // Unsupported extension must reject cleanly.
    let extErr = "";
    try {
      await ws.importTextDocument(book.id, null, htmlOut, null);
    } catch (e) {
      extErr = String(e);
    }
    assert(extErr.includes("[InvalidOperation]"), `expected [InvalidOperation] for .html import, got ${extErr}`);

    // Inspecting a missing backup returns valid=false without throwing.
    const missingInspection = await KanonWorkspace.inspectBackup(`${dir}${joiner}does-not-exist.sqlite3`);
    assert(missingInspection.valid === false, "missing backup should be invalid");

    record("async_ops", { importedId: imported.id, mdOut, htmlOut, backupValid: inspection.valid });
  } catch (e) {
    recordError("async_ops", e);
  }
}

function runEditorCoord() {
  try {
    const ws = liveWs;
    assert(ws !== null, "liveWs not initialized");
    const book = ws.knowledgeBases()[0];
    const doc = ws.createDocumentWithBody(book.id, null, "协作文档", "初始正文");
    const beforeEdRev = activeEditorRev ? activeEditorRev() : -1;

    const granted = ws.acquireEditorLock(1, doc.id);
    assert(granted.outcome === "granted", "first tab should acquire lock");

    const other = ws.acquireEditorLock(2, doc.id);
    assert(other.outcome === "focusOther" && other.tabId === 1, "second tab should focusOther(1)");

    const secondDoc = ws.createDocument(book.id, null, "另一篇");
    const busy = ws.acquireEditorLock(1, secondDoc.id);
    assert(busy.outcome === "unavailable", "same tab cannot hold two locks");

    ws.updateEditorDraft(1, doc.id, "协作文档", "草稿正文");
    ws.setEditorComposing(1, doc.id, false, true);
    const composingCheck = ws.canLeaveTab(1);
    assert(composingCheck.canLeave === false && composingCheck.composing === true, "IME must block leaving");
    assert(ws.flushEditor(1, doc.id) === false, "IME must defer flush");

    ws.setEditorComposing(1, doc.id, false, false);
    // Simulate external write creating a version conflict
    ws.updateDocumentBody(doc.id, "协作文档", "外部写入", null);
    assert(ws.flushEditor(1, doc.id) === false, "conflict must block flush");
    const conflictCheck = ws.canLeaveTab(1);
    assert(conflictCheck.canLeave === false && conflictCheck.hasConflict === true, "conflict must block leaving");

    const overwritten = ws.resolveEditorConflict(1, doc.id, "overwrite");
    assert(overwritten?.body === "草稿正文", "overwrite should commit draft");

    ws.updateEditorDraft(1, doc.id, "协作文档", "准备命名版本");
    const namedDoc = ws.saveNamedEditorRevision(1, doc.id, "v1.0", null);
    assert(namedDoc.body === "准备命名版本", "named revision should commit dirty draft");
    assert(ws.documentRevisions(doc.id).some((r) => r.name === "v1.0"), "named revision missing");

    ws.updateEditorDraft(1, doc.id, "协作文档", "全部刷盘");
    const flushAll = ws.flushAllEditors();
    assert(flushAll.allSaved === true, "flushAllEditors should succeed");
    assert(ws.document(doc.id)?.body === "全部刷盘", "flushAllEditors should persist body");

    ws.releaseEditorLock(1, doc.id);
    assert(ws.editorLockFor(doc.id) === null, "lock should be released");

    record("editor_coord", { beforeEdRev, afterEdRev: activeEditorRev ? activeEditorRev() : -1 });
  } catch (e) {
    recordError("editor_coord", e);
  }
}

function runRuntimeHelpers() {
  try {
    KanonRuntime.pinLocale();
    KanonRuntime.setColorScheme("dark");
    KanonRuntime.setColorScheme("light");
    KanonRuntime.applyAppearance({
      accentKey: "cobalt",
      uiFontKey: "rounded",
      densityKey: "compact",
      textSizeKey: "large",
    });

    const accents = KanonRuntime.accentPresets();
    assert(accents.length === 5, `expected 5 accent presets, got ${accents.length}`);
    for (const p of accents) {
      assert(contrastRatio(p.inkLight, p.softLight) >= 4.5, `${p.key} light contrast < 4.5`);
      assert(contrastRatio(p.inkDark, p.softDark) >= 4.5, `${p.key} dark contrast < 4.5`);
    }

    const derived = KanonRuntime.deriveSystemAccent("#ffd60a", "#ffea00");
    assert(contrastRatio(derived.ink.light, derived.soft.light) >= 4.5, "derived light contrast < 4.5");
    assert(contrastRatio(derived.ink.dark, derived.soft.dark) >= 4.5, "derived dark contrast < 4.5");

    const sizes = KanonRuntime.textSizePresets();
    assert(sizes.length === 4, `expected 4 text size presets, got ${sizes.length}`);

    const wav = KanonRuntime.completionSoundWav();
    assert(wav.length > 44, "wav too short");
    assert(wav[0] === 0x52 && wav[1] === 0x49 && wav[2] === 0x46 && wav[3] === 0x46, "RIFF header missing");
    assert(wav[8] === 0x57 && wav[9] === 0x41 && wav[10] === 0x56 && wav[11] === 0x45, "WAVE header missing");

    KanonRuntime.playCompletionSound();
    record("runtime", { accents: accents.length, wavBytes: wav.length, derived });
  } catch (e) {
    recordError("runtime", e);
  }
}

function runRestartCheck() {
  try {
    const path = KanonRuntime.defaultWorkspacePath();
    assert(path, "missing defaultWorkspacePath");
    const ws = KanonWorkspace.open(path, null);
    const books = ws.knowledgeBases();
    const tasks = ws.taskGroups();
    const accent = ws.preference("accent");
    ws.dispose();
    assert(accent === "cobalt", `expected persisted accent cobalt, got ${accent}`);
    assert(books.length >= 1, "expected persisted knowledge base");
    assert(tasks.today.length + tasks.unscheduled.length + tasks.inbox.length >= 1, "expected persisted tasks");
    record("restart", { accent, books: books.length });
  } catch (e) {
    recordError("restart", e);
  }
}

mount(() => (
  <View class="flex-1 p-4 gap-2 bg-background">
    <Text testID="default-path">{() => defaultPathText()}</Text>
    <Text testID="rev-value">{() => revText()}</Text>
    <Text testID="clock-value">{() => clockText()}</Text>
    <Text testID="editor-rev-value">{() => editorRevText()}</Text>
    <Text testID="live-rev">{() => {
      const box = liveRevAccessor();
      return box ? String(box.read()) : "uninit";
    }}</Text>
    <Text testID="live-clock">{() => {
      const box = liveClockAccessor();
      return box ? box.read().now : "uninit";
    }}</Text>
    <Text testID="live-editor-rev">{() => {
      const box = liveEditorRevAccessor();
      return box ? String(box.read()) : "uninit";
    }}</Text>
    <Text testID="probe-results">{() => JSON.stringify(results())}</Text>
    <View testID="btn-lifecycle" onPress={() => void runCoreSmoke()}>
      <Text>lifecycle</Text>
    </View>
    <View testID="btn-crud" onPress={runDomainCrud}>
      <Text>crud</Text>
    </View>
    <View testID="btn-async" onPress={() => void runAsyncOps()}>
      <Text>async</Text>
    </View>
    <View testID="btn-editor" onPress={runEditorCoord}>
      <Text>editor</Text>
    </View>
    <View testID="btn-runtime" onPress={runRuntimeHelpers}>
      <Text>runtime</Text>
    </View>
    <View testID="btn-restart" onPress={runRestartCheck}>
      <Text>restart</Text>
    </View>
    <View
      testID="btn-sync-signals"
      onPress={() => {
        if (activeRev) revText.set(String(activeRev()));
        if (activeClock) clockText.set(activeClock().now);
        if (activeEditorRev) editorRevText.set(String(activeEditorRev()));
      }}
    >
      <Text>sync</Text>
    </View>
    <View
      testID="btn-advance-clock"
      onPress={() => {
        if (liveWs) {
          // Only works on fixed clocks; refreshClock reads HostClock.
          liveWs.refreshClock();
        }
      }}
    >
      <Text>refreshClock</Text>
    </View>
    <View
      testID="btn-dispose"
      onPress={() => {
        if (liveWs) {
          liveWs.dispose();
          liveWs = null;
        }
      }}
    >
      <Text>dispose</Text>
    </View>
  </View>
));
