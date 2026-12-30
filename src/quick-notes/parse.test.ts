import { expect, test } from "nsh/test";

import { parseNoteContent, parseNoteLine, parseTagNames } from "./parse";

test("quick notes parse: checklist markers, headings, and inline bold/code runs", () => {
  expect(parseNoteLine("- [ ] 待完成")).toEqual({ kind: "check", done: false, label: "待完成" });
  expect(parseNoteLine("* [x] 已完成")).toEqual({ kind: "check", done: true, label: "已完成" });
  expect(parseNoteLine("## 标题 **重点** `code`")).toEqual({
    kind: "heading",
    segments: [
      { text: "标题 ", bold: false, code: false },
      { text: "重点", bold: true, code: false },
      { text: " ", bold: false, code: false },
      { text: "code", bold: false, code: true },
    ],
  });
  expect(parseNoteContent("第一行\r\n- [X] 第二行")).toHaveLength(2);
});

test("quick notes parse: tag splitting deduplicates across ASCII/CJK delimiters", () => {
  expect(parseTagNames("#工作, 灵感，工作、#复盘 灵感")).toEqual(["工作", "灵感", "复盘"]);
  expect(parseTagNames("  ")).toEqual([]);
});
