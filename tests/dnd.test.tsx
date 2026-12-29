import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace";

type TestApp = Awaited<ReturnType<ReturnType<typeof createIsolatedWorkspace>["openApp"]>>;

const FIXED_TIME = floatingLocalTimeMs("2026-11-20 09:00");

function tabLabels(app: TestApp): string[] {
  const out: string[] = [];
  for (let i = 0; i < 10; i += 1) {
    const sel = `id:tab-strip >> label:/^标签页 / >> nth=${i}`;
    if (!app.shows(sel)) break;
    const node = app.accessibility(sel);
    if (node?.label) out.push(node.label);
  }
  return out;
}

test("tab-bar native DnD shows preview capsule and bars, cancels on Escape, and preserves active identity", async () => {
  const ctx = createIsolatedWorkspace("dnd-tabs");
  const app = await ctx.openApp("..", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("text:今天");

  // Open two more tabs: [今天, 待办, 日历], active = 日历.
  await app.press("label:新建标签页");
  await app.press("id:nav-待办");
  await app.waitFor("id:tab-chip-2 >> label:标签页 待办");
  await app.press("label:新建标签页");
  await app.press("id:nav-日历");
  await app.waitFor("id:tab-chip-3 >> label:标签页 日历");
  expect(tabLabels(app)).toEqual(["标签页 今天", "标签页 待办", "标签页 日历"]);

  // Drag tab 1 onto right half of tab 2 and hold: dimmed source, preview capsule, right 2pt bar.
  const c1 = app.layout("id:tab-chip-1")!;
  const c2 = app.layout("id:tab-chip-2")!;
  const toC2Right = {
    x: c2.x + c2.width * 0.75 - (c1.x + c1.width * 0.5),
    y: 0,
  };
  await app.dragAndHold("id:tab-chip-1 >> label:标签页 今天", toC2Right);

  const dimmed = app.viewStyle("id:tab-chip-1")!;
  expect(Math.abs(dimmed.opacity - 0.4)).toBeLessThan(0.05);
  await app.waitFor("id:drag-preview-capsule >> text:今天");
  await app.waitFor("id:tab-chip-2 >> id:tab-drop-after");

  // Escape cancels cleanly without changing tab order.
  await app.keyboard.press("escape");
  await app.waitFor("id:drag-preview-capsule", { state: "gone", timeout: 1000 });
  await app.waitFor("id:tab-drop-after", { state: "gone", timeout: 1000 });
  const restored = app.viewStyle("id:tab-chip-1")!;
  expect(Math.abs(restored.opacity - 1.0)).toBeLessThan(0.05);
  await app.drop();
  expect(tabLabels(app)).toEqual(["标签页 今天", "标签页 待办", "标签页 日历"]);

  // Drop tab 1 onto right half of tab 2 -> [待办, 今天, 日历], active stays 日历.
  await app.drag("id:tab-chip-1 >> label:标签页 今天", toC2Right);
  expect(tabLabels(app)).toEqual(["标签页 待办", "标签页 今天", "标签页 日历"]);
  expect(app.accessibility("id:tab-chip-3 >> label:标签页 日历")?.selected).toBe(true);

  // Drop tab 3 onto left half of tab 2 -> [日历, 待办, 今天], active stays 日历.
  const c2Now = app.layout("id:tab-chip-2")!;
  const c3Now = app.layout("id:tab-chip-3")!;
  const toC2Left = {
    x: c2Now.x + c2Now.width * 0.25 - (c3Now.x + c3Now.width * 0.5),
    y: 0,
  };
  await app.drag("id:tab-chip-3 >> label:标签页 日历", toC2Left);
  expect(tabLabels(app)).toEqual(["标签页 日历", "标签页 待办", "标签页 今天"]);
  expect(app.accessibility("id:tab-chip-3 >> label:标签页 日历")?.selected).toBe(true);

  // Drop outside the tab strip leaves order unchanged.
  await app.drag("id:tab-chip-3 >> label:标签页 日历", { x: 0, y: 200 });
  expect(tabLabels(app)).toEqual(["标签页 日历", "标签页 待办", "标签页 今天"]);
});

test("catalog 3-zone native DnD reorders before/after, nests inside, rejects cycles, cancels on Escape, and persists", async () => {
  const ctx = createIsolatedWorkspace("dnd-catalog");
  const seed = await ctx.openApp("./kb-seed.probe.tsx");
  await seed.press("id:seed-dnd-tree");
  await seed.waitFor("text:dnd-tree-done");

  const app = await ctx.openApp("..", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.press("label:打开知识库 技术手册");
  await app.waitFor("id:catalog-tree >> text:概述");
  await app.waitFor("id:catalog-tree >> text:附录");

  // 1. Top 25% hover on 附录: dimmed source, preview capsule, top bar, then Escape cancel.
  const rowA = app.layout("id:catalog-tree >> id:catalog-row >> nth=0")!;
  const rowB = app.layout("id:catalog-tree >> id:catalog-row >> nth=3")!;
  const toBTop = {
    x: 0,
    y: rowB.y + rowB.height * 0.12 - (rowA.y + rowA.height * 0.5),
  };
  await app.dragAndHold("id:catalog-tree >> text:概述", toBTop);
  const styleA = app.viewStyle("id:catalog-tree >> id:catalog-row >> nth=0")!;
  expect(Math.abs(styleA.opacity - 0.4)).toBeLessThan(0.05);
  await app.waitFor("id:drag-preview-capsule >> text:概述");
  await app.waitFor("id:catalog-drop-before");

  await app.keyboard.press("escape");
  await app.waitFor("id:drag-preview-capsule", { state: "gone", timeout: 1000 });
  await app.waitFor("id:catalog-drop-before", { state: "gone", timeout: 1000 });
  const restoredA = app.viewStyle("id:catalog-tree >> id:catalog-row >> nth=0")!;
  expect(Math.abs(restoredA.opacity - 1.0)).toBeLessThan(0.05);
  await app.drop();

  // 2. Cycle rejection: dragging 模块 onto its descendant 子文档 shows no indicator and rejects drop.
  const rowGroup = app.layout("id:catalog-tree >> id:catalog-row >> nth=1")!;
  const rowChild = app.layout("id:catalog-tree >> id:catalog-row >> nth=2")!;
  const toChild = {
    x: 0,
    y: rowChild.y + rowChild.height * 0.5 - (rowGroup.y + rowGroup.height * 0.5),
  };
  await app.dragAndHold("id:catalog-tree >> text:模块", toChild);
  expect(app.shows("id:catalog-drop-before")).toBe(false);
  expect(app.shows("id:catalog-drop-after")).toBe(false);
  const childStyle = app.viewStyle("id:catalog-tree >> id:catalog-row >> nth=2")!;
  expect(childStyle.backgroundColor ?? null).toBeNull();
  await app.drop();

  // 3. Bottom 25% insert after 附录 -> [模块, 子文档, 附录, 概述].
  const toBBottom = {
    x: 0,
    y: rowB.y + rowB.height * 0.88 - (rowA.y + rowA.height * 0.5),
  };
  await app.dragAndHold("id:catalog-tree >> text:概述", toBBottom);
  await app.waitFor("id:catalog-drop-after");
  await app.drop();

  // 4. Top 25% insert before 模块 -> [概述, 模块, 子文档, 附录].
  const rowAAfter = app.layout("id:catalog-tree >> id:catalog-row >> nth=3")!;
  const rowGroupNow = app.layout("id:catalog-tree >> id:catalog-row >> nth=0")!;
  const toGroupTop = {
    x: 0,
    y: rowGroupNow.y + rowGroupNow.height * 0.12 - (rowAAfter.y + rowAAfter.height * 0.5),
  };
  await app.drag("id:catalog-tree >> text:概述", toGroupTop);

  // 5. Middle 50% nest inside 模块: row highlights with semantic accent-soft, commits child move.
  const rowBNow = app.layout("id:catalog-tree >> id:catalog-row >> nth=3")!;
  const rowGroupNow2 = app.layout("id:catalog-tree >> id:catalog-row >> nth=1")!;
  const toGroupCenter = {
    x: 0,
    y: rowGroupNow2.y + rowGroupNow2.height * 0.5 - (rowBNow.y + rowBNow.height * 0.5),
  };
  await app.dragAndHold("id:catalog-tree >> text:附录", toGroupCenter);
  const groupStyle = app.viewStyle("id:catalog-tree >> id:catalog-row >> nth=1")!;
  expect(groupStyle.backgroundColor).toBeDefined();
  await app.drop();

  // Reopen SQLite workspace and verify persisted parentId and sibling order.
  const snap = await ctx.openApp("./kb-seed.probe.tsx");
  await snap.press("id:dump-snapshot");
  await snap.waitUntil(() => (snap.texts("id:seed-status")[0] ?? "").startsWith("SNAP:"));
  const parsed = JSON.parse((snap.texts("id:seed-status")[0] ?? "").slice(5)) as {
    books: {
      outline: { id: number; title: string; parentId: number | null }[];
    }[];
  };
  const outline = parsed.books[0].outline;
  const groupNode = outline.find((n) => n.title === "模块")!;
  expect(outline.map((n) => [n.title, n.parentId])).toEqual([
    ["概述", null],
    ["模块", null],
    ["子文档", groupNode.id],
    ["附录", groupNode.id],
  ]);
});

test("catalog virtualized tree edge auto-scrolls during drag and cancels cleanly on Escape", async () => {
  const ctx = createIsolatedWorkspace("dnd-autoscroll");
  const seed = await ctx.openApp("./kb-seed.probe.tsx");
  await seed.press("id:seed-autoscroll-tree");
  await seed.waitFor("text:autoscroll-tree-done");

  const app = await ctx.openApp("..", {
    width: 1280,
    height: 800,
    platform: "macos",
    clockTime: FIXED_TIME,
    reducedMotion: true,
  });
  await app.waitFor("id:nav-知识库");
  await app.press("id:nav-知识库");
  await app.press("label:打开知识库 长目录");
  await app.waitFor("id:catalog-tree >> text:条目-000");
  expect(app.shows("id:catalog-tree >> text:条目-059")).toBe(false);

  const row0 = app.layout("id:catalog-tree >> id:catalog-row >> nth=0")!;
  const tree = app.layout("id:catalog-tree")!;
  const nearBottom = {
    x: 0,
    y: tree.y + tree.height - 6 - (row0.y + row0.height * 0.5),
  };
  await app.dragAndHold("id:catalog-tree >> text:条目-000", nearBottom);
  await app.waitFor("id:catalog-tree >> text:条目-059", { timeout: 5000 });
  await app.keyboard.press("escape");
  await app.drop();

  // Verify persisted tree order remained intact.
  const snap = await ctx.openApp("./kb-seed.probe.tsx");
  await snap.press("id:dump-snapshot");
  await snap.waitUntil(() => (snap.texts("id:seed-status")[0] ?? "").startsWith("SNAP:"));
  const parsed = JSON.parse((snap.texts("id:seed-status")[0] ?? "").slice(5)) as {
    books: { outline: { title: string }[] }[];
  };
  expect(parsed.books[0].outline.length).toBe(60);
  expect(parsed.books[0].outline[0].title).toBe("条目-000");
  expect(parsed.books[0].outline[59].title).toBe("条目-059");
});
