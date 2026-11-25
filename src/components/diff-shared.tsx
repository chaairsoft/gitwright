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
}

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/;

export function parsePatch(patch: string): ParsedPatch {
  const lines = patch.split("\n");
  const header: string[] = [];
  const headerRows: Row[] = [];
  const hunks: HunkBlock[] = [];
  let oldNo = 0;
  let newNo = 0;
  let current: HunkBlock | null = null;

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
        headerRows.push({
          kind: "meta",
          text: line.replace(/^diff --git /, ""),
          oldNo: null,
          newNo: null,
        });
      } else if (
        line.startsWith("index ") ||
        line.startsWith("--- ") ||
        line.startsWith("+++ ")
      ) {
        // structural lines: kept in headerRaw, hidden from the view
      } else if (line.trim()) {
        headerRows.push({ kind: "meta", text: line, oldNo: null, newNo: null });
      }
      continue;
    }

    current.raw += "\n" + line;
    if (line.startsWith("\\")) {
      current.rows.push({ kind: "meta", text: line, oldNo: null, newNo: null });
    } else if (line.startsWith("+")) {
      current.rows.push({ kind: "add", text: line.slice(1), oldNo: null, newNo: newNo++ });
    } else if (line.startsWith("-")) {
      current.rows.push({ kind: "del", text: line.slice(1), oldNo: oldNo++, newNo: null });
    } else if (line.startsWith(" ")) {
      current.rows.push({ kind: "ctx", text: line.slice(1), oldNo: oldNo++, newNo: newNo++ });
    } else if (line.trim()) {
      current.rows.push({ kind: "meta", text: line, oldNo: null, newNo: null });
    }
  }

  return { headerRaw: header.join("\n"), headerRows, hunks };
}

export function DiffRow({ row }: { row: Row }) {
  return (
    <div
      className={cn(
        "grid grid-cols-[3rem_3rem_1fr] leading-[1.6]",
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
          "whitespace-pre-wrap break-all px-3 text-start",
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
