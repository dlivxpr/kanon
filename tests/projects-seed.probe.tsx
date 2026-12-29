import { KanonRuntime, KanonWorkspace } from "kanon-native";
import { mount, signal, Text, View } from "nsh";

import { BareButton } from "../src/ui";

function ProjectsSeedProbe() {
  const status = signal("idle");

  const withWorkspace = (fn: (ws: KanonWorkspace) => string | void, doneLabel: string) => {
    const path = KanonRuntime.defaultWorkspacePath();
    if (!path) {
      status.set("error:no-path");
      return;
    }
    const ws = KanonWorkspace.open(path, "2026-11-20 09:00");
    try {
      const custom = fn(ws);
      status.set(custom ?? doneLabel);
    } finally {
      ws.dispose();
    }
  };

  const seedLifecycle = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("产品库");
      const doc = ws.createDocument(book.id, null, "需求说明");
      ws.saveDocument(doc.id, "需求说明", "保留文档");
      const proj = ws.createProject("季度发布", "#547093", "🚀", book.id, null);
      ws.createTask({ title: "准备发布说明", projectId: proj.id, status: "todo" });
      ws.createMilestone(proj.id, "内测节点", "2026-12-01");
    }, "lifecycle-done");

  const seedMilestonesAndTasks = () =>
    withWorkspace((ws) => {
      const proj = ws.createProject("研发计划", "#80ad8d", "🎯", null, null);
      const m1 = ws.createMilestone(proj.id, "阶段一", "2026-11-30");
      const t1 = ws.createTask({ title: "设计方案", projectId: proj.id, status: "todo" });
      const t2 = ws.createTask({ title: "接口联调", projectId: proj.id, status: "doing" });
      ws.updateTask(t1.task.id, { milestoneId: { op: "set", value: m1.id } });
      ws.updateTask(t2.task.id, { milestoneId: { op: "set", value: m1.id } });
      ws.createTask({ title: "上线复盘", projectId: proj.id, status: "done" });
    }, "milestones-done");

  const seedKanban = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("看板库");
      const doc = ws.createDocument(book.id, null, "验收清单");
      const proj = ws.createProject("看板项目", "#547093", "📌", book.id, null);
      const t1 = ws.createTask({
        title: "画稿",
        projectId: proj.id,
        status: "todo",
        priority: "high",
        dueDate: "2026-11-19",
      });
      const sub1 = ws.addSubtask(t1.task.id, "线框");
      ws.addSubtask(t1.task.id, "配色");
      ws.setSubtaskDone(sub1.id, true);
      ws.saveDocument(doc.id, "验收清单", `@task(${t1.task.id})`);
      ws.updateDocumentBodyAndReferences(doc.id, "验收清单", `@task(${t1.task.id})`, null);
      ws.createTask({ title: "走查", projectId: proj.id, status: "todo" });
    }, "kanban-done");

  const seedKanbanCancel = () =>
    withWorkspace((ws) => {
      const proj = ws.createProject("取消列项目", "#547093", "📌", null, null);
      ws.createTask({ title: "任务甲", projectId: proj.id, status: "todo" });
      ws.createTask({ title: "任务乙", projectId: proj.id, status: "cancelled" });
    }, "kanban-cancel-done");

  const seedKanbanVirtual = () =>
    withWorkspace((ws) => {
      const proj = ws.createProject("大量看板", "#547093", "📌", null, null);
      for (let i = 0; i < 50; i += 1) {
        ws.createTask({
          title: `看板任务-${String(i).padStart(3, "0")}`,
          projectId: proj.id,
          status: "todo",
        });
      }
    }, "kanban-virtual-done");

  const seedLinkedDocs = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("技术文档库");
      const group = ws.createCatalogNode(book.id, null, "项目Alpha");
      const otherGroup = ws.createCatalogNode(book.id, null, "其他分组");
      ws.createDocument(book.id, group.id, "架构设计");
      ws.createDocument(book.id, otherGroup.id, "外部文档");
      ws.createProject("Alpha", "#547093", "🛠", book.id, group.id);
    }, "linked-docs-done");

  const trashLinkedGroup = () =>
    withWorkspace((ws) => {
      const proj = ws.projects()[0];
      if (proj && proj.linkedGroupNodeId !== null) {
        ws.trashCatalogNode(proj.linkedGroupNodeId);
      }
    }, "trash-group-done");

  const purgeLinkedGroup = () =>
    withWorkspace((ws) => {
      const proj = ws.projects()[0];
      if (proj && proj.linkedGroupNodeId !== null) {
        ws.deleteCatalogNodePermanent(proj.linkedGroupNodeId);
      }
    }, "purge-group-done");

  const trashLinkedBook = () =>
    withWorkspace((ws) => {
      const proj = ws.projects()[0];
      if (proj && proj.linkedBookId !== null) {
        ws.trashKnowledgeBase(proj.linkedBookId);
      }
    }, "trash-book-done");

  const dumpSnapshot = () =>
    withWorkspace((ws) => {
      const projects = ws.projects().map((p) => ({
        id: p.id,
        name: p.name,
        description: p.description,
        color: p.color,
        emoji: p.emoji,
        favorited: ws.projectIsFavorite(p.id),
        linkedBookId: p.linkedBookId,
        linkedGroupNodeId: p.linkedGroupNodeId,
        docCount: ws.projectDocumentCount(p.id),
        milestones: ws.milestones(p.id).map((m) => ({
          id: m.id,
          title: m.title,
          targetDate: m.targetDate,
        })),
        tasks: ws.projectTasks(p.id).map((a) => ({
          id: a.task.id,
          title: a.task.title,
          status: a.task.status,
          projectId: a.task.projectId,
          milestoneId: a.task.milestoneId,
        })),
      }));
      const trashedProjects = ws.trashedProjects().map((p) => ({
        id: p.id,
        name: p.name,
        tasks: ws.projectTasks(p.id).map((a) => ({
          id: a.task.id,
          title: a.task.title,
          projectId: a.task.projectId,
        })),
      }));
      const books = ws.knowledgeBases().map((b) => ({
        id: b.id,
        name: b.name,
        outline: ws.catalogOutline(b.id).map((e) => ({
          id: e.node.id,
          title: e.node.title,
          parentId: e.node.parentId,
          documentId: e.node.documentId,
        })),
      }));
      const groups = ws.taskGroups(null);
      const allTasks = [
        ...groups.overdue,
        ...groups.today,
        ...groups.upcoming,
        ...groups.inbox,
        ...groups.unscheduled,
        ...groups.done,
        ...groups.cancelled,
      ].map((a) => ({
        id: a.task.id,
        title: a.task.title,
        status: a.task.status,
        projectId: a.task.projectId,
        milestoneId: a.task.milestoneId,
      }));
      return `SNAP:${JSON.stringify({ projects, trashedProjects, books, allTasks })}`;
    }, "ignored");

  return (
    <View class="flex-1 gap-2 p-4">
      <Text testID="seed-status">{status()}</Text>
      <BareButton testID="seed-lifecycle" onPress={seedLifecycle}>
        <Text>seed-lifecycle</Text>
      </BareButton>
      <BareButton testID="seed-milestones" onPress={seedMilestonesAndTasks}>
        <Text>seed-milestones</Text>
      </BareButton>
      <BareButton testID="seed-kanban" onPress={seedKanban}>
        <Text>seed-kanban</Text>
      </BareButton>
      <BareButton testID="seed-kanban-cancel" onPress={seedKanbanCancel}>
        <Text>seed-kanban-cancel</Text>
      </BareButton>
      <BareButton testID="seed-kanban-virtual" onPress={seedKanbanVirtual}>
        <Text>seed-kanban-virtual</Text>
      </BareButton>
      <BareButton testID="seed-linked-docs" onPress={seedLinkedDocs}>
        <Text>seed-linked-docs</Text>
      </BareButton>
      <BareButton testID="trash-linked-group" onPress={trashLinkedGroup}>
        <Text>trash-linked-group</Text>
      </BareButton>
      <BareButton testID="purge-linked-group" onPress={purgeLinkedGroup}>
        <Text>purge-linked-group</Text>
      </BareButton>
      <BareButton testID="trash-linked-book" onPress={trashLinkedBook}>
        <Text>trash-linked-book</Text>
      </BareButton>
      <BareButton testID="dump-snapshot" onPress={dumpSnapshot}>
        <Text>dump-snapshot</Text>
      </BareButton>
    </View>
  );
}

mount(ProjectsSeedProbe);
