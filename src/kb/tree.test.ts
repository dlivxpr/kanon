import type { CatalogEntryDto } from "kanon-native";
import { expect, test } from "nsh/test";

import {
  ancestorIds,
  canDropCatalogNode,
  catalogDropZone,
  scopeToSubtree,
  subtreeDocumentIds,
  visibleEntries,
} from "./tree";

function entry(
  id: number,
  depth: number,
  title: string,
  expanded = true,
  documentId: number | null = id * 10,
  parentId: number | null = null,
): CatalogEntryDto {
  return {
    depth,
    node: {
      id,
      bookId: 1,
      parentId,
      documentId,
      title,
      expanded,
      pinned: false,
      updatedAt: "2026-11-20 09:00",
    },
  };
}

const SAMPLE: CatalogEntryDto[] = [
  entry(1, 0, "根目录", false, null, null),
  entry(2, 1, "子目录", true, 20, 1),
  entry(3, 2, "孙文档", true, 30, 2),
  entry(4, 0, "顶层文档", true, 40, null),
];

test("kb tree: visibleEntries hides collapsed descendants and flattens search matches", () => {
  expect(visibleEntries(SAMPLE, "").map((e) => e.node.id)).toEqual([1, 4]);
  expect(visibleEntries(SAMPLE, "孙").map((e) => e.node.id)).toEqual([3]);
});

test("kb tree: ancestorIds, scopeToSubtree, and subtreeDocumentIds follow pre-order depth", () => {
  expect(ancestorIds(SAMPLE, 3)).toEqual([2, 1]);
  expect(scopeToSubtree(SAMPLE, 1).map((e) => [e.node.id, e.depth])).toEqual([
    [2, 0],
    [3, 1],
  ]);
  expect(subtreeDocumentIds(SAMPLE, 1)).toEqual([20, 30]);
});

test("kb tree: 3-zone drop intent and cycle/cross-book rejection", () => {
  expect(catalogDropZone(10, 100)).toBe("before");
  expect(catalogDropZone(50, 100)).toBe("child");
  expect(catalogDropZone(90, 100)).toBe("after");

  const dragRoot = { kind: "kanon-catalog-node", bookId: 1, nodeId: 1 };
  expect(canDropCatalogNode(dragRoot, 1, 3, SAMPLE)).toBe(false);
  expect(canDropCatalogNode(dragRoot, 1, 1, SAMPLE)).toBe(false);
  expect(canDropCatalogNode(dragRoot, 2, 4, SAMPLE)).toBe(false);
  expect(canDropCatalogNode(dragRoot, 1, 4, SAMPLE)).toBe(true);
});
