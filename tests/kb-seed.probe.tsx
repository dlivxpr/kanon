import { KanonRuntime, KanonWorkspace } from "kanon-native";
import { mount, signal, Text, View } from "nsh";

import { BareButton } from "../src/ui";

function KbSeedProbe() {
  const status = signal("idle");

  const withWorkspace = (fn: (ws: KanonWorkspace) => void, doneLabel: string) => {
    const path = KanonRuntime.defaultWorkspacePath();
    if (!path) {
      status.set("error:no-path");
      return;
    }
    const ws = KanonWorkspace.open(path, "2026-11-20 09:00");
    try {
      fn(ws);
      status.set(doneLabel);
    } finally {
      ws.dispose();
    }
  };

  const seedDndTree = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("技术手册");
      ws.createDocument(book.id, null, "附录");
      const group = ws.createCatalogNode(book.id, null, "模块");
      ws.createDocument(book.id, group.id, "子文档");
      ws.createDocument(book.id, null, "概述");
    }, "dnd-tree-done");

  const seedLargeTree = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("大型目录");
      for (let i = 79; i >= 0; i -= 1) {
        if (i === 75) {
          const group = ws.createCatalogNode(book.id, null, "分组-075");
          const doc = ws.createDocument(book.id, group.id, "深层文档-075");
          ws.saveDocument(doc.id, "深层文档-075", "深层正文");
        } else {
          ws.createDocument(book.id, null, `节点-${String(i).padStart(3, "0")}`);
        }
      }
    }, "large-tree-done");

  const seedRenameRecycleTree = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("重命名树");
      for (let i = 69; i >= 2; i -= 1) {
        ws.createDocument(book.id, null, `条目-${String(i).padStart(3, "0")}`);
      }
      const group = ws.createCatalogNode(book.id, null, "折叠组");
      ws.createDocument(book.id, group.id, "目标子节点");
      ws.createDocument(book.id, null, "条目-000");
    }, "rename-tree-done");

  const seedAutoScrollTree = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("长目录");
      for (let i = 59; i >= 0; i -= 1) {
        ws.createDocument(book.id, null, `条目-${String(i).padStart(3, "0")}`);
      }
    }, "autoscroll-tree-done");

  const seedTrashHierarchy = () =>
    withWorkspace((ws) => {
      const book = ws.createKnowledgeBase("回收母库");
      const group = ws.createCatalogNode(book.id, null, "待删分组");
      const childDoc = ws.createDocument(book.id, group.id, "组内文稿");
      ws.saveDocument(childDoc.id, "组内文稿", "仍受知识库归属约束");
      const looseDoc = ws.createDocument(book.id, null, "独立废稿");
      const looseNode = ws.catalogNodeOfDocument(looseDoc.id);
      if (looseNode) ws.trashCatalogNode(looseNode.id);
      ws.trashCatalogNode(group.id);
    }, "trash-hierarchy-done");

  const seedSnapshot = () =>
    withWorkspace((ws) => {
      const books = ws.knowledgeBases();
      const summary = books.map((book) => ({
        id: book.id,
        name: book.name,
        favorited: book.favorited,
        outline: ws.catalogOutline(book.id).map((entry) => ({
          id: entry.node.id,
          title: entry.node.title,
          parentId: entry.node.parentId,
          documentId: entry.node.documentId,
          depth: entry.depth,
          expanded: entry.node.expanded,
        })),
      }));
      status.set(`SNAP:${JSON.stringify(summary)}`);
    }, "ignored");

  const dumpSnapshot = () => {
    const path = KanonRuntime.defaultWorkspacePath();
    if (!path) {
      status.set("error:no-path");
      return;
    }
    const ws = KanonWorkspace.open(path, "2026-11-20 09:00");
    try {
      const books = ws.knowledgeBases();
      const summary = books.map((book) => ({
        id: book.id,
        name: book.name,
        favorited: book.favorited,
        outline: ws.catalogOutline(book.id).map((entry) => ({
          id: entry.node.id,
          title: entry.node.title,
          parentId: entry.node.parentId,
          documentId: entry.node.documentId,
          depth: entry.depth,
          expanded: entry.node.expanded,
        })),
      }));
      const trashedNodes = ws.trashedCatalogNodesAll().map((n) => ({
        id: n.id,
        title: n.title,
        bookId: n.bookId,
      }));
      const trashedBooks = ws.trashedKnowledgeBases().map((b) => ({
        id: b.id,
        name: b.name,
      }));
      status.set(
        `SNAP:${JSON.stringify({ books: summary, trashedNodes, trashedBooks })}`,
      );
    } finally {
      ws.dispose();
    }
  };

  void seedSnapshot;

  return (
    <View class="flex-1 gap-2 p-4">
      <Text testID="seed-status">{status()}</Text>
      <BareButton testID="seed-dnd-tree" onPress={seedDndTree}>
        <Text>seed-dnd-tree</Text>
      </BareButton>
      <BareButton testID="seed-large-tree" onPress={seedLargeTree}>
        <Text>seed-large-tree</Text>
      </BareButton>
      <BareButton testID="seed-rename-tree" onPress={seedRenameRecycleTree}>
        <Text>seed-rename-tree</Text>
      </BareButton>
      <BareButton testID="seed-autoscroll-tree" onPress={seedAutoScrollTree}>
        <Text>seed-autoscroll-tree</Text>
      </BareButton>
      <BareButton testID="seed-trash-hierarchy" onPress={seedTrashHierarchy}>
        <Text>seed-trash-hierarchy</Text>
      </BareButton>
      <BareButton testID="dump-snapshot" onPress={dumpSnapshot}>
        <Text>dump-snapshot</Text>
      </BareButton>
    </View>
  );
}

mount(KbSeedProbe);
