/**
 * Parses the conflict markers git writes into a worktree file.
 *
 * Only the shape git itself produces is handled: no nesting, markers at the
 * start of a line, optional `|||||||` base section from diff3.
 */
export type ConflictChoice = "ours" | "theirs" | "both";

export interface ConflictHunk {
  id: number;
  /** 1-based line of the `<<<<<<<` marker, to show where the conflict is. */
  line: number;
  oursLabel: string;
  theirsLabel: string;
  ours: string;
  theirs: string;
  /** Present when the file was written with `merge.conflictStyle=diff3`. */
  base: string | null;
}

export type ConflictSegment =
  | { kind: "text"; text: string }
  | { kind: "conflict"; hunk: ConflictHunk };

export interface ParsedConflict {
  segments: ConflictSegment[];
  hunks: ConflictHunk[];
  hasMarkers: boolean;
}

const START = /^<<<<<<<(\s|$)/;
const BASE = /^\|\|\|\|\|\|\|(\s|$)/;
const MID = /^=======(\s|$)/;
const END = /^>>>>>>>(\s|$)/;

export function parseConflicts(text: string): ParsedConflict {
  const lines = text.split("\n");
  const segments: ConflictSegment[] = [];
  const hunks: ConflictHunk[] = [];
  let buffer: string[] = [];
  let index = 0;

  const flush = () => {
    if (buffer.length > 0) {
      segments.push({ kind: "text", text: buffer.join("\n") });
      buffer = [];
    }
  };

  while (index < lines.length) {
    const line = lines[index];
    if (!START.test(line)) {
      buffer.push(line);
      index += 1;
      continue;
    }

    flush();
    const markerLine = index + 1;
    const oursLabel = line.slice(7).trim();
    index += 1;

    const ours: string[] = [];
    while (
      index < lines.length &&
      !BASE.test(lines[index]) &&
      !MID.test(lines[index])
    ) {
      ours.push(lines[index]);
      index += 1;
    }

    let base: string[] | null = null;
    if (index < lines.length && BASE.test(lines[index])) {
      base = [];
      index += 1;
      while (index < lines.length && !MID.test(lines[index])) {
        base.push(lines[index]);
        index += 1;
      }
    }

    if (index < lines.length && MID.test(lines[index])) index += 1;

    const theirs: string[] = [];
    while (index < lines.length && !END.test(lines[index])) {
      theirs.push(lines[index]);
      index += 1;
    }
    const theirsLabel = index < lines.length ? lines[index].slice(7).trim() : "";
    if (index < lines.length) index += 1;

    const hunk: ConflictHunk = {
      id: hunks.length,
      line: markerLine,
      oursLabel,
      theirsLabel,
      ours: ours.join("\n"),
      theirs: theirs.join("\n"),
      base: base ? base.join("\n") : null,
    };
    hunks.push(hunk);
    segments.push({ kind: "conflict", hunk });
  }

  flush();
  return { segments, hunks, hasMarkers: hunks.length > 0 };
}

/** Rebuilds the file from the parsed segments and the chosen sides. */
export function renderResolved(
  parsed: ParsedConflict,
  choices: Record<number, ConflictChoice>,
): string {
  return parsed.segments
    .map((segment) => {
      if (segment.kind === "text") return segment.text;
      const choice = choices[segment.hunk.id];
      if (choice === "ours") return segment.hunk.ours;
      if (choice === "theirs") return segment.hunk.theirs;
      if (choice === "both") {
        return [segment.hunk.ours, segment.hunk.theirs]
          .filter((part) => part.length > 0)
          .join("\n");
      }
      return "";
    })
    .join("\n");
}

/** Rebuilds the file from editable per-conflict results. */
export function renderWithResolutions(
  parsed: ParsedConflict,
  results: Record<number, string>,
): string {
  return parsed.segments
    .map((segment) =>
      segment.kind === "text"
        ? segment.text
        : (results[segment.hunk.id] ?? ""),
    )
    .join("\n");
}

export function allChosen(
  parsed: ParsedConflict,
  choices: Record<number, ConflictChoice>,
): boolean {
  return parsed.hunks.every((hunk) => choices[hunk.id] !== undefined);
}
