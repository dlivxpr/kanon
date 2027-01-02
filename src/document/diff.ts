/** Kind of line in a unified diff between two document revisions. */
export type DiffLineKind = "same" | "added" | "removed";

/** Single line entry produced by {@link computeLineDiff}. */
export interface DiffLine {
  kind: DiffLineKind;
  text: string;
  oldLine: number | null;
  newLine: number | null;
}

/** Inline formatting run parsed for read-only history preview. */
export interface InlineRun {
  kind: "text" | "bold" | "italic" | "strike" | "code";
  text: string;
}

const ALIGN_PREFIX_RE = /^@align\{(?:left|center|right|justify)\}\s?/;
const STYLED_RUN_RE = /@s\{[^}]+\}\(((?:\\.|[^)])*)\)/g;
const MENTION_RUN_RE = /@m\{[^}]+\}\(((?:\\.|[^)])*)\)/g;
const INLINE_TOKEN_RE =
  /(`[^`]+`|\*\*[^*]+\*\*|~~[^~]+~~|\*[^*]+\*|\[([^\]]+)\]\((?:https?:\/\/|mailto:|#|\/)[^)]*\))/g;

function normalizeArchiveText(input: string): string {
  return input
    .replace(ALIGN_PREFIX_RE, "")
    .replace(STYLED_RUN_RE, (_, inner: string) => inner.replace(/\\([\\)])/g, "$1"))
    .replace(MENTION_RUN_RE, (_, label: string) => `@${label.replace(/\\([\\)])/g, "$1")}`);
}

/**
 * Parses lightweight inline Markdown formatting (`**bold**`, `*italic*`,
 * `~~strike~~`, `` `code` ``, `[label](url)`) for history drawer preview,
 * stripping Kanon archive wrappers (`@align`, `@s`, `@m`).
 */
export function parseInlineRuns(input: string): InlineRun[] {
  const cleaned = normalizeArchiveText(input);
  if (cleaned.length === 0) return [];
  const out: InlineRun[] = [];
  let lastIndex = 0;
  INLINE_TOKEN_RE.lastIndex = 0;
  let match: RegExpExecArray | null = INLINE_TOKEN_RE.exec(cleaned);
  while (match !== null) {
    if (match.index > lastIndex) {
      out.push({ kind: "text", text: cleaned.slice(lastIndex, match.index) });
    }
    const token = match[0];
    if (token.startsWith("`") && token.endsWith("`")) {
      out.push({ kind: "code", text: token.slice(1, -1) });
    } else if (token.startsWith("**") && token.endsWith("**")) {
      out.push({ kind: "bold", text: token.slice(2, -2) });
    } else if (token.startsWith("~~") && token.endsWith("~~")) {
      out.push({ kind: "strike", text: token.slice(2, -2) });
    } else if (token.startsWith("*") && token.endsWith("*")) {
      out.push({ kind: "italic", text: token.slice(1, -1) });
    } else if (match[2] !== undefined) {
      out.push({ kind: "text", text: match[2] });
    } else {
      out.push({ kind: "text", text: token });
    }
    lastIndex = match.index + token.length;
    match = INLINE_TOKEN_RE.exec(cleaned);
  }
  if (lastIndex < cleaned.length) {
    out.push({ kind: "text", text: cleaned.slice(lastIndex) });
  }
  return out;
}

/** Structured block parsed from Markdown for read-only history preview. */
export type PreviewBlock =
  | { kind: "heading"; level: 1 | 2 | 3 | 4 | 5 | 6; text: string }
  | { kind: "check"; checked: boolean; text: string }
  | { kind: "bullet"; text: string }
  | { kind: "ordered"; marker: string; text: string }
  | { kind: "quote"; text: string }
  | { kind: "code"; language: string; code: string }
  | { kind: "divider" }
  | { kind: "paragraph"; text: string };

const MAX_LCS_CELLS = 120_000;

function splitLines(input: string): string[] {
  if (input.length === 0) return [];
  return input.replace(/\r\n/g, "\n").replace(/\r/g, "\n").split("\n");
}

/**
 * Computes a line-level diff from `before` to `after` using common prefix/suffix
 * trimming and LCS alignment (falling back to a block replace hunk on huge inputs).
 */
export function computeLineDiff(before: string, after: string): DiffLine[] {
  const a = splitLines(before);
  const b = splitLines(after);

  let start = 0;
  const minLen = Math.min(a.length, b.length);
  while (start < minLen && a[start] === b[start]) {
    start += 1;
  }

  let endA = a.length;
  let endB = b.length;
  while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) {
    endA -= 1;
    endB -= 1;
  }

  const out: DiffLine[] = [];
  for (let i = 0; i < start; i += 1) {
    out.push({ kind: "same", text: a[i], oldLine: i + 1, newLine: i + 1 });
  }

  const midA = endA - start;
  const midB = endB - start;

  if (midA === 0) {
    for (let j = start; j < endB; j += 1) {
      out.push({ kind: "added", text: b[j], oldLine: null, newLine: j + 1 });
    }
  } else if (midB === 0) {
    for (let i = start; i < endA; i += 1) {
      out.push({ kind: "removed", text: a[i], oldLine: i + 1, newLine: null });
    }
  } else if (midA * midB > MAX_LCS_CELLS) {
    for (let i = start; i < endA; i += 1) {
      out.push({ kind: "removed", text: a[i], oldLine: i + 1, newLine: null });
    }
    for (let j = start; j < endB; j += 1) {
      out.push({ kind: "added", text: b[j], oldLine: null, newLine: j + 1 });
    }
  } else {
    const width = midB + 1;
    const dp = new Int32Array((midA + 1) * width);
    for (let i = midA - 1; i >= 0; i -= 1) {
      const row = i * width;
      const nextRow = (i + 1) * width;
      for (let j = midB - 1; j >= 0; j -= 1) {
        if (a[start + i] === b[start + j]) {
          dp[row + j] = dp[nextRow + j + 1] + 1;
        } else {
          const down = dp[nextRow + j];
          const right = dp[row + j + 1];
          dp[row + j] = Math.max(down, right);
        }
      }
    }

    let i = 0;
    let j = 0;
    while (i < midA && j < midB) {
      if (a[start + i] === b[start + j]) {
        out.push({
          kind: "same",
          text: a[start + i],
          oldLine: start + i + 1,
          newLine: start + j + 1,
        });
        i += 1;
        j += 1;
      } else if (dp[(i + 1) * width + j] >= dp[i * width + (j + 1)]) {
        out.push({
          kind: "removed",
          text: a[start + i],
          oldLine: start + i + 1,
          newLine: null,
        });
        i += 1;
      } else {
        out.push({
          kind: "added",
          text: b[start + j],
          oldLine: null,
          newLine: start + j + 1,
        });
        j += 1;
      }
    }
    while (i < midA) {
      out.push({
        kind: "removed",
        text: a[start + i],
        oldLine: start + i + 1,
        newLine: null,
      });
      i += 1;
    }
    while (j < midB) {
      out.push({
        kind: "added",
        text: b[start + j],
        oldLine: null,
        newLine: start + j + 1,
      });
      j += 1;
    }
  }

  for (let k = 0; k < a.length - endA; k += 1) {
    out.push({
      kind: "same",
      text: a[endA + k],
      oldLine: endA + k + 1,
      newLine: endB + k + 1,
    });
  }

  return out;
}

const HEADING_RE = /^(#{1,6})\s+(.*)$/;
const CHECK_RE = /^\s*[-*+]\s+\[([ xX])\]\s+(.*)$/;
const BULLET_RE = /^\s*[-*+]\s+(.*)$/;
const ORDERED_RE = /^\s*(\d+[.)])\s+(.*)$/;
const QUOTE_RE = /^\s*>\s?(.*)$/;
const FENCE_RE = /^\s*(`{3,}|~{3,})\s*(.*)$/;
const DIVIDER_RE = /^\s*(?:---+|\*\*\*+|___+)\s*$/;

/**
 * Parses Markdown text into lightweight structured blocks for the history drawer
 * read-only preview panel without mounting a second rich editor instance.
 */
export function parsePreviewBlocks(markdown: string): PreviewBlock[] {
  const lines = splitLines(markdown);
  const blocks: PreviewBlock[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    if (line.trim().length === 0) {
      i += 1;
      continue;
    }

    const fenceMatch = FENCE_RE.exec(line);
    if (fenceMatch) {
      const markerChar = fenceMatch[1][0];
      const markerLen = fenceMatch[1].length;
      const language = fenceMatch[2].trim();
      const closeRe = new RegExp(`^\\s*${markerChar}{${markerLen},}\\s*$`);
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !closeRe.test(lines[i])) {
        codeLines.push(lines[i]);
        i += 1;
      }
      if (i < lines.length) i += 1;
      blocks.push({ kind: "code", language, code: codeLines.join("\n") });
      continue;
    }

    const headingMatch = HEADING_RE.exec(line);
    if (headingMatch) {
      const level = headingMatch[1].length as 1 | 2 | 3 | 4 | 5 | 6;
      blocks.push({ kind: "heading", level, text: headingMatch[2] });
      i += 1;
      continue;
    }

    if (DIVIDER_RE.test(line)) {
      blocks.push({ kind: "divider" });
      i += 1;
      continue;
    }

    const checkMatch = CHECK_RE.exec(line);
    if (checkMatch) {
      blocks.push({
        kind: "check",
        checked: checkMatch[1].toLowerCase() === "x",
        text: checkMatch[2],
      });
      i += 1;
      continue;
    }

    const bulletMatch = BULLET_RE.exec(line);
    if (bulletMatch) {
      blocks.push({ kind: "bullet", text: bulletMatch[1] });
      i += 1;
      continue;
    }

    const orderedMatch = ORDERED_RE.exec(line);
    if (orderedMatch) {
      blocks.push({ kind: "ordered", marker: orderedMatch[1], text: orderedMatch[2] });
      i += 1;
      continue;
    }

    const quoteMatch = QUOTE_RE.exec(line);
    if (quoteMatch) {
      blocks.push({ kind: "quote", text: quoteMatch[1] });
      i += 1;
      continue;
    }

    blocks.push({ kind: "paragraph", text: line });
    i += 1;
  }

  return blocks;
}
