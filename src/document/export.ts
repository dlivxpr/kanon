import { FileDialog, isAvailable } from "nsh/desktop";

import { requireWorkspace } from "../store";

export type DocumentExportFormat = "md" | "html";

/** Sanitizes a Document title into a cross-platform safe `.md` or `.html` file name. */
export function sanitizeDocumentFileName(title: string, format: DocumentExportFormat): string {
  const sanitized = title.replace(/[\\/:*?"<>|]/g, "_").replace(/[. ]+$/, "");
  const base = sanitized.length > 0 ? sanitized : "未命名";
  return `${base}.${format}`;
}

/**
 * Prompts the user for a destination path via the native save dialog and
 * exports the committed Document asynchronously through `KanonWorkspace`.
 * Cancel returns silently; failures are reported through `onNotice`.
 */
export async function exportDocumentFile(
  documentId: number,
  title: string,
  format: DocumentExportFormat,
  onNotice: (message: string | null) => void,
): Promise<boolean> {
  onNotice(null);
  if (!isAvailable) {
    onNotice("当前平台不支持文件保存对话框。");
    return false;
  }
  const suggested = sanitizeDocumentFileName(title, format);
  const filters =
    format === "md"
      ? [{ name: "Markdown", extensions: ["md", "markdown"] }]
      : [{ name: "HTML", extensions: ["html", "htm"] }];

  try {
    const dest = await FileDialog.saveFile({
      title: `导出「${title}」`,
      fileName: suggested,
      filters,
    });
    if (!dest) {
      return false;
    }
    const ws = requireWorkspace();
    if (format === "md") {
      await ws.exportDocumentMarkdown(documentId, dest);
    } else {
      await ws.exportDocumentHtml(documentId, dest);
    }
    return true;
  } catch (err) {
    onNotice(`导出失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
    return false;
  }
}

/**
 * Prompts the user to pick a target folder and exports every live Document in
 * a Knowledge Base preserving its Catalog Node directory hierarchy.
 */
export async function exportKnowledgeBaseFolder(
  bookId: number,
  bookName: string,
  format: DocumentExportFormat,
  onNotice: (message: string | null) => void,
): Promise<boolean> {
  onNotice(null);
  if (!isAvailable) {
    onNotice("当前平台不支持文件夹选择对话框。");
    return false;
  }
  try {
    const dir = await FileDialog.openFolder({
      title: `导出知识库「${bookName}」(${format.toUpperCase()})`,
    });
    if (!dir) {
      return false;
    }
    const count = await requireWorkspace().exportKnowledgeBase(bookId, dir, format);
    onNotice(`已导出 ${count} 篇文档到 ${dir}`);
    return true;
  } catch (err) {
    onNotice(`导出失败：${String(err).replace(/^\[[^\]]+\]\s*/, "")}`);
    return false;
  }
}
