import type { SegmentedOption } from "../ui";

/** Persisted layout preference values for the Quick Notes stream (`PREF_QUICK_NOTES_LAYOUT`). */
export type NotesLayout = "stream" | "grid";

/** Segmented layout options matching `ext/kanon-native/src/domain/workspace/quick_notes.rs`. */
export const NOTES_LAYOUT_OPTIONS: SegmentedOption<NotesLayout>[] = [
  { value: "stream", label: "时间流" },
  { value: "grid", label: "网格" },
];

/** Decodes a persisted layout preference string into a `NotesLayout`. */
export function parseNotesLayout(value: string | null): NotesLayout {
  return value === "grid" ? "grid" : "stream";
}

/** One inline run inside a Quick Note line (`**bold**`, `` `code` ``, or both). */
export interface NoteSegment {
  text: string;
  bold: boolean;
  code: boolean;
}

/** One parsed display line of a Quick Note's raw content. */
export type NoteLine =
  | { kind: "check"; done: boolean; label: string }
  | { kind: "heading"; segments: NoteSegment[] }
  | { kind: "text"; segments: NoteSegment[] };

function checkMarker(line: string): { done: boolean; label: string } | null {
  let rest: string;
  if (line.startsWith("- ")) {
    rest = line.slice(2);
  } else if (line.startsWith("* ")) {
    rest = line.slice(2);
  } else {
    return null;
  }
  if (!rest.startsWith("[")) return null;
  const mark = rest.slice(1, 2);
  if (!rest.slice(2).startsWith("] ")) return null;
  const label = rest.slice(4);
  if (mark === " ") return { done: false, label };
  if (mark === "x" || mark === "X") return { done: true, label };
  return null;
}

/** Single left-to-right pass over `**bold**` and `` `code` `` runs. */
function parseInline(text: string): NoteSegment[] {
  const segments: NoteSegment[] = [];
  let current = "";
  let bold = false;
  let code = false;

  const flush = () => {
    if (current.length > 0) {
      segments.push({ text: current, bold, code });
      current = "";
    }
  };

  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    const next = i + 1 < text.length ? text[i + 1] : null;
    if (ch === "`" && (code || next !== "`")) {
      flush();
      code = !code;
    } else if (ch === "*" && !code && next === "*") {
      i += 1;
      flush();
      bold = !bold;
    } else {
      current += ch;
    }
  }
  flush();

  if (segments.length === 0) {
    segments.push({ text: "", bold: false, code: false });
  }
  return segments;
}

/** Classifies a single raw line (stripping trailing CR). */
export function parseNoteLine(rawLine: string): NoteLine {
  const line = rawLine.endsWith("\r") ? rawLine.slice(0, -1) : rawLine;
  const check = checkMarker(line);
  if (check) {
    return { kind: "check", done: check.done, label: check.label };
  }
  let hashes = 0;
  while (hashes < line.length && line[hashes] === "#") {
    hashes += 1;
  }
  if (hashes >= 1 && hashes <= 4 && line[hashes] === " ") {
    return { kind: "heading", segments: parseInline(line.slice(hashes + 1)) };
  }
  return { kind: "text", segments: parseInline(line) };
}

/** Splits Quick Note content into display lines preserving line indices for checklist toggles. */
export function parseNoteContent(content: string): NoteLine[] {
  return content.split("\n").map(parseNoteLine);
}

/**
 * Parses the composer tag field (`#a, b，c` — ASCII/CJK comma, 顿号, or whitespace
 * separated) into deduplicated Tag names while preserving first-seen order.
 */
export function parseTagNames(input: string): string[] {
  const names: string[] = [];
  for (const part of input.split(/[,，、 ]/)) {
    const trimmed = part.trim().replace(/^#+/, "");
    if (trimmed.length > 0 && !names.includes(trimmed)) {
      names.push(trimmed);
    }
  }
  return names;
}

/** Formats `YYYY-MM-DD HH:MM` as compact `M/D` matching the legacy Quick Note card header. */
export function formatShortNoteDate(createdAt: string): string {
  const match = /^\d{4}-(\d{2})-(\d{2})/.exec(createdAt);
  if (!match) return "";
  return `${Number(match[1])}/${Number(match[2])}`;
}
