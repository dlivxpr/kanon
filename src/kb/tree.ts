import type { CatalogEntryDto, KanonWorkspace } from "kanon-native";

/** Which row of the catalog the open tab points at. */
export type CatalogFocus =
  | { kind: "home" }
  | { kind: "document"; documentId: number };

/**
 * How the catalog's host view behaves:
 * - `book`: book shell — 首页 opens Book Home, rows open workbench tabs, root creations land at top of book root.
 * - `project`: Project Linked Documents sub-view — 首页 clears open doc, rows stay scoped in-tab, root creations land under `linkedNode`.
 */
export type CatalogNav =
  | { kind: "book" }
  | { kind: "project"; linkedNode: number | null };

/** Where a dragged catalog row lands on its target (top 25% before, center 50% nest, bottom 25% after). */
export type CatalogDropZone = "before" | "child" | "after";

/** Target node and zone for an active catalog drag. */
export interface CatalogDropTarget {
  nodeId: number;
  zone: CatalogDropZone;
}

/** JSON-serializable native drag payload carried by Catalog Node rows. */
export interface CatalogNodeDragPayload {
  kind: "kanon-catalog-node";
  bookId: number;
  nodeId: number;
}

export function isCatalogNodeDrag(value: unknown): value is CatalogNodeDragPayload {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Record<string, unknown>;
  return (
    candidate.kind === "kanon-catalog-node" &&
    typeof candidate.bookId === "number" &&
    typeof candidate.nodeId === "number"
  );
}

/**
 * Pre-order visibility filter:
 * - When `filter` is non-empty, returns flat case-insensitive title matches.
 * - When empty, stops rendering descendants under any collapsed ancestor.
 */
export function visibleEntries(
  entries: readonly CatalogEntryDto[],
  filter: string,
): CatalogEntryDto[] {
  const trimmed = filter;
  if (trimmed.length > 0) {
    const needle = trimmed.toLowerCase();
    return entries.filter((entry) => entry.node.title.toLowerCase().includes(needle));
  }
  const visible: CatalogEntryDto[] = [];
  const chain: boolean[] = [];
  for (const entry of entries) {
    chain.length = entry.depth;
    if (chain.every((expanded) => expanded)) {
      visible.push(entry);
    }
    chain.push(entry.node.expanded);
  }
  return visible;
}

/** Nearest-first ancestor node IDs of `targetId` along the pre-order outline. */
export function ancestorIds(
  entries: readonly CatalogEntryDto[],
  targetId: number,
): number[] {
  const pos = entries.findIndex((entry) => entry.node.id === targetId);
  if (pos < 0) return [];
  const ancestors: number[] = [];
  let want = entries[pos].depth;
  for (let i = pos - 1; i >= 0; i -= 1) {
    const entry = entries[i];
    if (entry.depth + 1 === want) {
      ancestors.push(entry.node.id);
      want = entry.depth;
    }
  }
  return ancestors;
}

/**
 * Returns the subtree under `rootId` with depths re-based to `rootId`'s
 * direct children (reused by Projects' Linked Documents view).
 */
export function scopeToSubtree(
  entries: readonly CatalogEntryDto[],
  rootId: number,
): CatalogEntryDto[] {
  const pos = entries.findIndex((entry) => entry.node.id === rootId);
  if (pos < 0) return [];
  const base = entries[pos].depth;
  const scoped: CatalogEntryDto[] = [];
  for (let i = pos + 1; i < entries.length; i += 1) {
    const entry = entries[i];
    if (entry.depth <= base) break;
    scoped.push({
      node: entry.node,
      depth: entry.depth - (base + 1),
    });
  }
  return scoped;
}

/** Resolves a node title from the visible outline first, then SQLite. */
export function resolveNodeTitle(
  ws: KanonWorkspace | null,
  entries: readonly CatalogEntryDto[],
  nodeId: number,
): string {
  const hit = entries.find((entry) => entry.node.id === nodeId);
  if (hit) return hit.node.title;
  return ws?.catalogNode(nodeId)?.title ?? "";
}

/** Collects document IDs belonging to `nodeId` and its descendant subtree. */
export function subtreeDocumentIds(
  entries: readonly CatalogEntryDto[],
  nodeId: number,
): number[] {
  const pos = entries.findIndex((entry) => entry.node.id === nodeId);
  if (pos < 0) return [];
  const base = entries[pos].depth;
  const ids: number[] = [];
  const rootDocId = entries[pos].node.documentId;
  if (rootDocId !== null) ids.push(rootDocId);
  for (let i = pos + 1; i < entries.length; i += 1) {
    const entry = entries[i];
    if (entry.depth <= base) break;
    if (entry.node.documentId !== null) {
      ids.push(entry.node.documentId);
    }
  }
  return ids;
}

/**
 * 3-zone vertical drop intent inside a catalog row:
 * - top 25% (`ratio <= 0.25`): insert before target
 * - center 50% (`0.25 < ratio < 0.75`): nest inside target
 * - bottom 25% (`ratio >= 0.75`): insert after target
 */
export function catalogDropZone(y: number, height: number): CatalogDropZone {
  const span = Math.max(height, 1);
  const ratio = y / span;
  if (ratio <= 0.25) return "before";
  if (ratio >= 0.75) return "after";
  return "child";
}

/** Rejects cross-book drops, self-drops, and cycle-creating drops into descendants. */
export function canDropCatalogNode(
  value: unknown,
  bookId: number,
  targetId: number,
  outline: readonly CatalogEntryDto[],
): boolean {
  if (!isCatalogNodeDrag(value)) return false;
  if (value.bookId !== bookId) return false;
  if (value.nodeId === targetId) return false;
  return !ancestorIds(outline, targetId).includes(value.nodeId);
}

/**
 * Commits a 3-zone catalog drop atomically via `KanonWorkspace.moveCatalogNode`.
 * Expands the target node when nesting as a child so the moved node stays visible.
 */
export function commitCatalogDrop(
  ws: KanonWorkspace,
  outline: readonly CatalogEntryDto[],
  draggedId: number,
  target: CatalogDropTarget,
): boolean {
  try {
    if (target.zone === "child") {
      if (ancestorIds(outline, target.nodeId).includes(draggedId)) {
        return false;
      }
      const childCount = outline.filter(
        (entry) =>
          entry.node.parentId === target.nodeId && entry.node.id !== draggedId,
      ).length;
      ws.moveCatalogNode(draggedId, target.nodeId, childCount);
      ws.setCatalogNodeExpanded(target.nodeId, true);
      return true;
    }

    const entry = outline.find((item) => item.node.id === target.nodeId);
    if (!entry) return false;
    const parentId = entry.node.parentId;
    const siblings = outline
      .filter(
        (item) => item.node.parentId === parentId && item.node.id !== draggedId,
      )
      .map((item) => item.node.id);
    const targetIdx = siblings.indexOf(target.nodeId);
    if (targetIdx < 0) return false;
    const insertAt = target.zone === "before" ? targetIdx : targetIdx + 1;
    ws.moveCatalogNode(draggedId, parentId, insertAt);
    return true;
  } catch {
    return false;
  }
}

/** Moves a node one sibling slot up (`delta = -1`) or down (`delta = +1`). */
export function moveCatalogNodeRel(
  ws: KanonWorkspace,
  nodeId: number,
  delta: number,
): void {
  const node = ws.catalogNode(nodeId);
  if (!node) return;
  const outline = ws.catalogOutline(node.bookId);
  const siblings = outline
    .filter((entry) => entry.node.parentId === node.parentId)
    .map((entry) => entry.node.id);
  const pos = siblings.indexOf(nodeId);
  if (pos < 0) return;
  const clamped = Math.max(0, Math.min(siblings.length - 1, pos + delta));
  if (clamped !== pos) {
    ws.moveCatalogNode(nodeId, node.parentId, clamped);
  }
}

/** Outdents a node to the top of the owning Knowledge Base's root level. */
export function moveCatalogNodeToTop(ws: KanonWorkspace, nodeId: number): void {
  ws.moveCatalogNode(nodeId, null, 0);
}
