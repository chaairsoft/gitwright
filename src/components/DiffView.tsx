import { useMemo } from "react";
import { FileDiff, Loader2 } from "lucide-react";
import { useStore } from "@/lib/store";
import { cn } from "@/lib/utils";

type RowKind = "meta" | "hunk" | "add" | "del" | "ctx";

interface Row {
  kind: RowKind;
  text: string;
  oldNo: number | null;
  newNo: number | null;
}

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/;

function parsePatch(patch: string): Row[] {
  const rows: Row[] = [];
  let oldNo = 0;
  let newNo = 0;
  const lines = patch.split("\n");
  for (const line of lines) {
    if (line.startsWith("diff --git")) {
      rows.push({ kind: "meta", text: line.replace(/^diff --git /, ""), oldNo: null, newNo: null });
      continue;
    }
    if (
      line.startsWith("index ") ||
      line.startsWith("--- ") ||
      line.startsWith("+++ ")
    ) {
      continue;
    }
    const hunk = HUNK.exec(line);
    if (hunk) {
      oldNo = Number(hunk[1]);
      newNo = Number(hunk[2]);
      rows.push({ kind: "hunk", text: line, oldNo: null, newNo: null });
      continue;
    }
    if (line.startsWith("\\")) {
      rows.push({ kind: "meta", text: line, oldNo: null, newNo: null });
      continue;
    }
    if (line.startsWith("+")) {
      rows.push({ kind: "add", text: line.slice(1), oldNo: null, newNo: newNo++ });
      continue;
    }
    if (line.startsWith("-")) {
      rows.push({ kind: "del", text: line.slice(1), oldNo: oldNo++, newNo: null });
      continue;
    }
    if (line.startsWith(" ")) {
      rows.push({ kind: "ctx", text: line.slice(1), oldNo: oldNo++, newNo: newNo++ });
      continue;
    }
    if (line.trim().length === 0) continue;
    rows.push({ kind: "meta", text: line, oldNo: null, newNo: null });
  }
  return rows;
}

export function DiffView() {
  const diff = useStore((s) => s.diff);
  const loading = useStore((s) => s.diffLoading);
  const selected = useStore((s) => s.selected);

  const rows = useMemo(() => (diff ? parsePatch(diff.patch) : []), [diff]);

  return (
    <aside className="flex min-w-0 flex-col bg-panel/40">
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-border px-4">
        <FileDiff className="size-3.5 text-muted-foreground" />
        <span className="truncate font-mono text-[11.5px] text-foreground/90">
          {selected ? selected.path : "no file selected"}
        </span>
        {diff && !diff.binary ? (
          <span className="ml-auto flex shrink-0 items-center gap-2 font-mono text-[11px]">
            <span className="text-add">+{diff.additions}</span>
            <span className="text-del">-{diff.deletions}</span>
          </span>
        ) : null}
        {selected?.staged ? (
          <span className="shrink-0 rounded border border-border px-1 text-[10px] text-muted-foreground">
            staged
          </span>
        ) : null}
      </div>

      <div className="min-h-0 flex-1 overflow-auto">
        {loading ? (
          <div className="flex h-full items-center justify-center">
            <Loader2 className="size-4 animate-spin text-muted-foreground" />
          </div>
        ) : !selected ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 px-8 text-center">
            <FileDiff className="size-6 text-muted-foreground/40" />
            <p className="text-xs text-muted-foreground">
              Select a changed file to inspect its diff.
            </p>
          </div>
        ) : diff?.binary ? (
          <div className="p-6 text-xs text-muted-foreground">Binary file — diff not shown.</div>
        ) : !diff || diff.patch.trim().length === 0 ? (
          <div className="p-6 text-xs text-muted-foreground">No textual changes.</div>
        ) : (
          <div className="py-2 font-mono text-[12.5px]">
            {rows.map((row, i) => (
              <div
                key={i}
                className={cn(
                  "grid grid-cols-[3rem_3rem_1fr] leading-[1.6]",
                  row.kind === "add" && "diff-add",
                  row.kind === "del" && "diff-del",
                  row.kind === "hunk" && "diff-hunk",
                  row.kind === "meta" && "text-muted-foreground/60",
                )}
              >
                <span className="select-none border-r border-border/40 px-2 text-right text-[10.5px] text-muted-foreground/40">
                  {row.oldNo ?? ""}
                </span>
                <span className="select-none border-r border-border/40 px-2 text-right text-[10.5px] text-muted-foreground/40">
                  {row.newNo ?? ""}
                </span>
                <span
                  className={cn(
                    "whitespace-pre-wrap break-all px-3",
                    row.kind === "add" && "text-add/90",
                    row.kind === "del" && "text-del/90",
                    (row.kind === "ctx" || row.kind === "meta") && "text-foreground/75",
                  )}
                >
                  {row.text || " "}
                </span>
              </div>
            ))}
            {diff.truncated ? (
              <div className="px-4 py-3 text-[11px] italic text-warning">
                Diff truncated — open the file in your editor for the full view.
              </div>
            ) : null}
          </div>
        )}
      </div>
    </aside>
  );
}
