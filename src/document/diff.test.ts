import { expect, test } from "nsh/test";

import { computeLineDiff, parseInlineRuns, parsePreviewBlocks } from "./diff";

test("computeLineDiff handles empty, unchanged, CRLF, and edited lines", () => {
  expect(computeLineDiff("", "")).toEqual([]);
  expect(computeLineDiff("", "第一行\n第二行")).toEqual([
    { kind: "added", text: "第一行", oldLine: null, newLine: 1 },
    { kind: "added", text: "第二行", oldLine: null, newLine: 2 },
  ]);
  expect(computeLineDiff("旧行", "")).toEqual([
    { kind: "removed", text: "旧行", oldLine: 1, newLine: null },
  ]);
  expect(computeLineDiff("甲\r\n乙", "甲\n乙")).toEqual([
    { kind: "same", text: "甲", oldLine: 1, newLine: 1 },
    { kind: "same", text: "乙", oldLine: 2, newLine: 2 },
  ]);
  expect(computeLineDiff("甲\n乙\n丙", "甲\n乙改\n丁\n丙")).toEqual([
    { kind: "same", text: "甲", oldLine: 1, newLine: 1 },
    { kind: "removed", text: "乙", oldLine: 2, newLine: null },
    { kind: "added", text: "乙改", oldLine: null, newLine: 2 },
    { kind: "added", text: "丁", oldLine: null, newLine: 3 },
    { kind: "same", text: "丙", oldLine: 3, newLine: 4 },
  ]);
});

test("computeLineDiff handles large inputs without overflowing memory", () => {
  const before = Array.from({ length: 400 }, (_, i) => `old-${i}`).join("\n");
  const after = Array.from({ length: 400 }, (_, i) => `new-${i}`).join("\n");
  const diff = computeLineDiff(before, after);
  expect(diff.length).toBe(800);
  expect(diff[0]).toEqual({ kind: "removed", text: "old-0", oldLine: 1, newLine: null });
  expect(diff[799]).toEqual({ kind: "added", text: "new-399", oldLine: null, newLine: 400 });
});

test("parsePreviewBlocks parses markdown block structures for read-only preview", () => {
  const md = [
    "# 一级标题",
    "## 二级标题",
    "",
    "普通段落",
    "- [ ] 待办",
    "- [x] 已办",
    "- 无序项",
    "1. 有序项",
    "> 引用内容",
    "---",
    "```ts",
    "const x = 1;",
    "```",
  ].join("\n");

  expect(parsePreviewBlocks(md)).toEqual([
    { kind: "heading", level: 1, text: "一级标题" },
    { kind: "heading", level: 2, text: "二级标题" },
    { kind: "paragraph", text: "普通段落" },
    { kind: "check", checked: false, text: "待办" },
    { kind: "check", checked: true, text: "已办" },
    { kind: "bullet", text: "无序项" },
    { kind: "ordered", marker: "1.", text: "有序项" },
    { kind: "quote", text: "引用内容" },
    { kind: "divider" },
    { kind: "code", language: "ts", code: "const x = 1;" },
  ]);
  expect(parsePreviewBlocks("   \n\n")).toEqual([]);
});

test("parseInlineRuns parses inline markdown and strips Kanon archive markers", () => {
  expect(
    parseInlineRuns(
      "@align{center} 这是 **粗体**、*斜体*、~~删除~~、`代码` 与 [链接](https://a.com)",
    ),
  ).toEqual([
    { kind: "text", text: "这是 " },
    { kind: "bold", text: "粗体" },
    { kind: "text", text: "、" },
    { kind: "italic", text: "斜体" },
    { kind: "text", text: "、" },
    { kind: "strike", text: "删除" },
    { kind: "text", text: "、" },
    { kind: "code", text: "代码" },
    { kind: "text", text: " 与 " },
    { kind: "text", text: "链接" },
  ]);
  expect(parseInlineRuns("@s{hl=#fef08a}(高亮) 和 @m{task:1}(任务)")).toEqual([
    { kind: "text", text: "高亮 和 @任务" },
  ]);
  expect(parseInlineRuns("未闭合 **文本")).toEqual([{ kind: "text", text: "未闭合 **文本" }]);
  expect(parseInlineRuns("")).toEqual([]);
});
