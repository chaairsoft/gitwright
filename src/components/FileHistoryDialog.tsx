import { useEffect, useState } from "react";
import { History, Loader2 } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import type { CommitInfo } from "@/lib/types";
import { timeAgo } from "@/lib/utils";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

export function FileHistoryDialog({
  open,
  onOpenChange,
  path,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  path: string | null;
}) {
  const state = useStore((s) => s.state);
  const toast = useStore((s) => s.toast);
  const { t, locale } = useI18n();
  const [commits, setCommits] = useState<CommitInfo[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!open || !path || !state) return;
    let cancelled = false;
    setLoading(true);
    api
      .fileHistory(state.summary.root, path)
      .then((list) => {
        if (!cancelled) setCommits(list);
      })
      .catch((err) => toast("error", errorText(err)))
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, path, state, toast]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <History className="size-4 text-primary" />
            {t("fh.title")}
          </DialogTitle>
          <DialogDescription className="truncate font-mono">{path}</DialogDescription>
        </DialogHeader>

        <div className="max-h-80 overflow-y-auto rounded-md border border-border bg-background/40 p-1">
          {loading ? (
            <div className="flex h-24 items-center justify-center">
              <Loader2 className="size-4 animate-spin text-muted-foreground" />
            </div>
          ) : commits.length === 0 ? (
            <p className="px-3 py-6 text-center text-[11px] text-muted-foreground">
              {t("fh.untouched")}
            </p>
          ) : (
            commits.map((commit) => (
              <div
                key={commit.id}
                className="flex items-start gap-2 rounded px-2 py-1.5 hover:bg-accent/40"
              >
                <span className="mt-0.5 shrink-0 rounded border border-border px-1 font-mono text-[9.5px] text-muted-foreground">
                  {commit.shortId}
                </span>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[11.5px] text-foreground/90">
                    {commit.summary || "(no message)"}
                  </p>
                  <p className="text-[10px] text-muted-foreground">
                    {commit.author} · {timeAgo(commit.time, locale)}
                  </p>
                </div>
              </div>
            ))
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
