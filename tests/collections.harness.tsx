import { KanonRuntime } from "kanon-native";
import { cleanup, mount, signal, Text, View } from "nsh";

import { WorkbenchShell } from "../src/shell/workbench";
import {
  disposeWorkspaceStore,
  hydrateShellFromWorkspace,
  initWorkspaceStore,
  requireWorkspace,
  workspaceError,
  workspaceReady,
} from "../src/store";

const seedStatus = signal("pending");

function seedFavorites() {
  const ws = requireWorkspace();
  const book = ws.createKnowledgeBase("产品手册");
  ws.setKnowledgeBaseFavorite(book.id, true);

  // Use public QuickNote -> Document conversion to attach tag "架构" to a Document.
  const taggedNote = ws.publishQuickNote("架构设计文档\n正文内容", ["架构"]);
  const taggedDocId = ws.convertQuickNoteToDocument(taggedNote.id, book.id);
  ws.setDocumentFavorite(taggedDocId, true);

  const project = ws.createProject("季度冲刺", "#3b82f6", "🚀", book.id, null);
  ws.setProjectFavorite(project.id, true);

  // Seed 45 extra favorited documents to exercise virtualized <List>.
  for (let i = 1; i <= 45; i += 1) {
    const extra = ws.createDocument(book.id, null, `收藏文档 ${String(i).padStart(2, "0")}`);
    ws.setDocumentFavorite(extra.id, true);
  }
  seedStatus.set("favorites-seeded");
}

function seedTags() {
  const ws = requireWorkspace();
  const book = ws.createKnowledgeBase("研发规范");
  const docNote = ws.publishQuickNote("代码评审指南\n评审要点", ["规范"]);
  ws.convertQuickNoteToDocument(docNote.id, book.id);

  const task = ws.createTask({ title: "梳理标签体系" });
  const tagA = ws.ensureTag("规范");
  ws.attachTag(task.task.id, tagA.id);

  ws.publishQuickNote("记得同步标签文档", ["规范", "协作"]);

  // Seed 40 extra tagged tasks to exercise virtualized <List>.
  for (let i = 1; i <= 40; i += 1) {
    const extra = ws.createTask({ title: `标签任务 ${String(i).padStart(2, "0")}` });
    ws.attachTag(extra.task.id, tagA.id);
  }
  seedStatus.set("tags-seeded");
}

function seedTrash() {
  const ws = requireWorkspace();
  const liveBook = ws.createKnowledgeBase("活跃知识库");
  const trashedGroup = ws.createCatalogNode(liveBook.id, null, "废弃分组");
  ws.trashCatalogNode(trashedGroup.id);

  const trashedBook = ws.createKnowledgeBase("归档手册");
  ws.createCatalogNode(trashedBook.id, null, "手册子节点");
  ws.trashKnowledgeBase(trashedBook.id);

  const project = ws.createProject("已删除项目", "#3b82f6", "📦", liveBook.id, null);
  ws.createTask({ title: "项目关联任务", projectId: project.id });
  ws.trashProject(project.id);

  const trashedTask = ws.createTask({ title: "待清理任务" });
  ws.moveTaskToTrash(trashedTask.task.id);

  const note = ws.publishQuickNote("临时废弃小记", []);
  ws.trashQuickNote(note.id);
  seedStatus.set("trash-seeded");
}

function verifyWorkspace() {
  const ws = requireWorkspace();
  const snapshot = {
    favorites: ws.favorites().length,
    tags: ws.tagUsages(),
    trashedBooks: ws.trashedKnowledgeBases().map((b) => b.name),
    trashedProjects: ws.trashedProjects().map((p) => p.name),
    trashedTasks: ws.trashedTasks().map((t) => t.task.title),
    trashedNotes: ws.trashedQuickNotes().map((n) => n.content),
    trashedNodes: ws.trashedCatalogNodesAll().map((n) => ({
      title: n.title,
      bookId: n.bookId,
    })),
    liveTasks: (() => {
      const groups = ws.taskGroups(null);
      return [...groups.inbox, ...groups.unscheduled].map((t) => ({
        title: t.task.title,
        projectId: t.task.projectId,
      }));
    })(),
    liveBooks: ws.knowledgeBases().map((b) => b.name),
    status: ws.workspaceStatus(),
  };
  seedStatus.set(JSON.stringify(snapshot));
}

async function createImportFixture() {
  const ws = requireWorkspace();
  const dbPath = ws.dbPath;
  if (!dbPath) {
    seedStatus.set("import-fixture-error:no-db");
    return;
  }
  const slashIdx = dbPath.lastIndexOf("/");
  const backslashIdx = dbPath.lastIndexOf("\\");
  const sep = Math.max(slashIdx, backslashIdx);
  const joiner = backslashIdx > slashIdx ? "\\" : "/";
  const dir = sep >= 0 ? dbPath.slice(0, sep) : dbPath;
  const mdPath = `${dir}${joiner}import-sample.md`;
  const book = ws.knowledgeBases()[0] ?? ws.createKnowledgeBase("导入测试库");
  const sourceDoc = ws.createDocumentWithBody(
    book.id,
    null,
    "导入源",
    "## 导入小节\n\n@task(99)\n@m{task:7}",
  );
  await ws.exportDocumentMarkdown(sourceDoc.id, mdPath);
  seedStatus.set(`md-fixture:${mdPath}`);
}

function Harness() {
  KanonRuntime.pinLocale();

  void (async () => {
    try {
      await initWorkspaceStore();
      hydrateShellFromWorkspace();
    } catch {
      // Captured in workspaceError().
    }
  })();

  cleanup(() => {
    disposeWorkspaceStore();
  });

  return (
    <View class="flex-1 bg-shell-bg">
      <If
        when={workspaceError()}
        else={
          <If when={workspaceReady()} else={<View class="flex-1 bg-shell-bg" />}>
            <View class="flex-1">
              <WorkbenchShell getWindow={() => null} />
              <View class="flex-row gap-2 bg-shell-surface px-2 py-0.5">
                <Text testID="seed-status">{seedStatus()}</Text>
                <View testID="seed-favorites" onPress={seedFavorites}>
                  <Text>SF</Text>
                </View>
                <View testID="seed-tags" onPress={seedTags}>
                  <Text>ST</Text>
                </View>
                <View testID="seed-trash" onPress={seedTrash}>
                  <Text>STR</Text>
                </View>
                <View testID="seed-verify" onPress={verifyWorkspace}>
                  <Text>SV</Text>
                </View>
                <View testID="seed-make-md" onPress={() => void createImportFixture()}>
                  <Text>MD</Text>
                </View>
              </View>
            </View>
          </If>
        }
      >
        {(err) => <Text class="text-danger">{err()}</Text>}
      </If>
    </View>
  );
}

mount(Harness);
