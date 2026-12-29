/** Starter Document templates matching `ext/kanon-native/src/document/templates.rs`. */
export interface DocumentTemplate {
  title: string;
  sections: readonly string[];
}

export const DOCUMENT_TEMPLATES: readonly DocumentTemplate[] = [
  { title: "走查记录", sections: ["走查范围", "观察记录", "下一步"] },
  { title: "会议纪要", sections: ["议题", "决议", "下一步行动"] },
  { title: "项目周记", sections: ["本周进展", "待解决的问题", "下周计划"] },
];

export function templateMarkdown(template: DocumentTemplate): string {
  return template.sections.map((heading) => `## ${heading}\n`).join("\n");
}
