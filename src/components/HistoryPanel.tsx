import { History } from "lucide-react";
import { useStore } from "@/lib/store";
import type { CommitInfo } from "@/lib/types";
import { timeAgo } from "@/lib/utils";

const NO_COMMITS: CommitInfo[] = [];

export function HistoryPanel() {
  const commits = useStore((s) => s.state?.commits ?? NO_COMMITS);

  if (commits.length === 0) {
    return (
      <div className="flex flex-col items-center gap-2 py-10 text-center">
        <History className="size-5 text-muted-foreground/40" />
        <p className="text-xs text-muted-foreground">No commits yet.</p>
      </div>
    );
  }

  return (
    <div className="p-2">
      {commits.map((commit) => (
        <div
          key={commit.id}
          className="flex items-start gap-2 rounded-md px-2 py-1.5 hover:bg-accent/40"
        >
          <div className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-full bg-muted text-[9px] font-semibold uppercase text-muted-foreground">
            {commit.author.slice(0, 1)}
          </div>
          <div className="min-w-0 flex-1">
            <p className="truncate text-[12px] text-foreground/90">{commit.summary || "(no message)"}</p>
            <p className="mt-0.5 flex items-center gap-1.5 text-[10.5px] text-muted-foreground">
              <span className="truncate">{commit.author}</span>
              <span className="text-muted-foreground/40">·</span>
              <span>{timeAgo(commit.time)}</span>
            </p>
          </div>
          <span className="shrink-0 rounded border border-border px-1 font-mono text-[10px] text-muted-foreground">
            {commit.shortId}
          </span>
        </div>
      ))}
    </div>
  );
}
