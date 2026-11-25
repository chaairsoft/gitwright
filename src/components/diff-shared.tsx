import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

export type RowKind = "meta" | "hunk" | "add" | "del" | "ctx";

export interface Row {
  kind: RowKind;
  text: string;
  oldNo: number | null;
  newNo: number | null;
}

export interface HunkBlock {
  /** Raw unified-diff hunk, kept intact so it can be applied to the index. */
  raw: string;
  rows: Row[];
}

export interface ParsedPatch {
  headerRaw: string;
  headerRows: Row[];
  hunks: HunkBlock[];
  /** Longest rendered line, used to size the split view when wrapping is off. */
  maxLineLength: number;
}

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/;

/** A single minified/base64 line must not produce a wall of text. */
const MAX_LINE_CHARS = 1200;

function clipLine(text: string) {
  return text.length > MAX_LINE_CHARS ? `${text.slice(0, MAX_LINE_CHARS)} …` : text;
}

export function parsePatch(patch: string): ParsedPatch {
  const lines = patch.split("\n");
  const header: string[] = [];
  const headerRows: Row[] = [];
  const hunks: HunkBlock[] = [];
  let oldNo = 0;
  let newNo = 0;
  let current: HunkBlock | null = null;
  let maxLineLength = 0;
  const track = (text: string) => {
    if (text.length > maxLineLength) maxLineLength = text.length;
  };

  for (const line of lines) {
    if (line.startsWith("@@")) {
      const match = HUNK.exec(line);
      if (match) {
        oldNo = Number(match[1]);
        newNo = Number(match[2]);
      }
      current = {
        raw: line,
        rows: [{ kind: "hunk", text: line, oldNo: null, newNo: null }],
      };
      hunks.push(current);
      continue;
    }

    if (!current) {
      header.push(line);
      if (line.startsWith("diff --git")) {
        // The panel header already shows the path; this line only adds noise.
      } else if (
        line.startsWith("index ") ||
        line.startsWith("--- ") ||
        line.startsWith("+++ ")
      ) {
        // structural lines: kept in headerRaw, hidden from the view
      } else if (line.trim()) {
        headerRows.push({ kind: "meta", text: clipLine(line), oldNo: null, newNo: null });
      }
      continue;
    }

    current.raw += "\n" + line;
    if (line.startsWith("\\")) {
      const text = clipLine(line);
      track(text);
      current.rows.push({ kind: "meta", text, oldNo: null, newNo: null });
    } else if (line.startsWith("+")) {
      const text = clipLine(line.slice(1));
      track(text);
      current.rows.push({ kind: "add", text, oldNo: null, newNo: newNo++ });
    } else if (line.startsWith("-")) {
      const text = clipLine(line.slice(1));
      track(text);
      current.rows.push({ kind: "del", text, oldNo: oldNo++, newNo: null });
    } else if (line.startsWith(" ")) {
      const text = clipLine(line.slice(1));
      track(text);
      current.rows.push({ kind: "ctx", text, oldNo: oldNo++, newNo: newNo++ });
    } else if (line.trim()) {
      const text = clipLine(line);
      track(text);
      current.rows.push({ kind: "meta", text, oldNo: null, newNo: null });
    }
  }

  return { headerRaw: header.join("\n"), headerRows, hunks, maxLineLength };
}

export function DiffRow({ row, wrap = false }: { row: Row; wrap?: boolean }) {
  return (
    <div
      className={cn(
        "leading-[1.6]",
        wrap
          ? "grid w-full grid-cols-[2.75rem_2.75rem_minmax(0,1fr)]"
          : "grid min-w-full w-max grid-cols-[2.75rem_2.75rem_auto]",
        row.kind === "add" && "diff-add",
        row.kind === "del" && "diff-del",
        row.kind === "hunk" && "diff-hunk",
        row.kind === "meta" && "text-muted-foreground/60",
      )}
    >
      <span className="select-none border-e border-border/40 px-2 text-end text-[10.5px] text-muted-foreground/40">
        {row.oldNo ?? ""}
      </span>
      <span className="select-none border-e border-border/40 px-2 text-end text-[10.5px] text-muted-foreground/40">
        {row.newNo ?? ""}
      </span>
      <span
        dir="ltr"
        className={cn(
          "px-3 text-start",
          wrap ? "whitespace-pre-wrap break-all" : "whitespace-pre",
          row.kind === "add" && "text-add/90",
          row.kind === "del" && "text-del/90",
          (row.kind === "ctx" || row.kind === "meta") && "text-foreground/75",
        )}
      >
        {row.text || " "}
      </span>
    </div>
  );
}

export type DiffLayout = "unified" | "split";

type SplitPair =
  | { type: "row"; left: Row | null; right: Row | null }
  | { type: "meta"; row: Row };

/** Pairs deletions with additions line by line, like GitHub's split view. */
export function pairHunkRows(rows: Row[]): SplitPair[] {
  const out: SplitPair[] = [];
  let i = 0;
  while (i < rows.length) {
    const row = rows[i];
    if (row.kind === "ctx") {
      out.push({ type: "row", left: row, right: row });
      i++;
      continue;
    }
    if (row.kind === "del" || row.kind === "add") {
      const dels: Row[] = [];
      const adds: Row[] = [];
      while (i < rows.length && rows[i].kind === "del") dels.push(rows[i++]);
      while (i < rows.length && rows[i].kind === "add") adds.push(rows[i++]);
      const count = Math.max(dels.length, adds.length);
      for (let k = 0; k < count; k++) {
        out.push({ type: "row", left: dels[k] ?? null, right: adds[k] ?? null });
      }
      continue;
    }
    out.push({ type: "meta", row });
    i++;
  }
  return out;
}

function SplitCell({
  row,
  side,
  wrap,
}: {
  row: Row | null;
  side: "left" | "right";
  wrap: boolean;
}) {
  const empty = !row;
  return (
    <div
      className={cn(
        "grid grid-cols-[3rem_1fr] leading-[1.6]",
        side === "left" && "border-e border-border/40",
        empty && "bg-muted/10",
        row?.kind === "del" && "diff-del",
        row?.kind === "add" && "diff-add",
      )}
    >
      <span className="select-none px-2 text-end text-[10.5px] text-muted-foreground/40">
        {row ? (side === "left" ? row.oldNo : row.newNo) ?? "" : ""}
      </span>
      <span
        dir="ltr"
        title={row?.text}
        className={cn(
          "px-2 text-start text-[11.5px]",
          wrap ? "whitespace-pre-wrap break-all" : "overflow-hidden whitespace-pre",
          row?.kind === "del" && "text-del/90",
          row?.kind === "add" && "text-add/90",
          (!row || row.kind === "ctx") && "text-foreground/80",
        )}
      >
        {row ? row.text || " " : " "}
      </span>
    </div>
  );
}

/** Renders one hunk in the selected layout, with an optional header action. */
export function HunkRows({
  hunk,
  layout,
  wrap = false,
  splitMinWidthCh,
  action,
}: {
  hunk: HunkBlock;
  layout: DiffLayout;
  wrap?: boolean;
  /** Width of one split side in ch, shared by all hunks so they line up. */
  splitMinWidthCh?: number;
  action?: ReactNode;
}) {
  const header = (
    <div className="diff-hunk sticky top-0 z-[1] flex w-max min-w-full items-center gap-2 border-y border-border/50">
      <span className="min-w-0 flex-1 truncate px-3 py-0.5 font-mono text-[12.5px]">
        {hunk.rows[0]?.text}
      </span>
      {action ? <span className="shrink-0 pe-2">{action}</span> : null}
    </div>
  );

  if (layout === "unified") {
    return (
      <div className="group/hunk">
        {header}
        {hunk.rows.slice(1).map((row, i) => (
          <DiffRow key={i} row={row} wrap={wrap} />
        ))}
      </div>
    );
  }

  return (
    <div
      className="group/hunk"
      style={
        wrap || !splitMinWidthCh
          ? undefined
          : { minWidth: `${splitMinWidthCh}ch` }
      }
    >
      {header}
      {pairHunkRows(hunk.rows.slice(1)).map((pair, i) =>
        pair.type === "meta" ? (
          <div key={i} className="px-3 py-0.5 font-mono text-[10.5px] text-muted-foreground/60">
            {pair.row.text}
          </div>
        ) : (
          <div key={i} className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
            <SplitCell row={pair.left} side="left" wrap={wrap} />
            <SplitCell row={pair.right} side="right" wrap={wrap} />
          </div>
        ),
      )}
    </div>
  );
}
