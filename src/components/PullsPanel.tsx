import { useEffect, useState } from "react";
import {
  AlertTriangle,
  ExternalLink,
  GitMerge,
  GitPullRequest,
  Loader2,
  RefreshCw,
  Rocket,
  Terminal,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { api, errorText } from "@/lib/ipc";
import type { MergeStrategy, PullRequest, PullsFilter } from "@/lib/types";
import { cn, timeAgo } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Switch } from "@/components/ui/switch";
import { Tip } from "@/components/ui/tooltip";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { CreatePrDialog } from "@/components/CreatePrDialog";
import { PrDetailsDialog } from "@/components/PrDetailsDialog";
import { ReleaseDialog } from "@/components/ReleaseDialog";

const FILTERS: { key: PullsFilter; label: string }[] = [
  { key: "open", label: "Open" },
  { key: "merged", label: "Merged" },
  { key: "closed", label: "Closed" },
  { key: "all", label: "All" },
];

const STRATEGIES: { key: MergeStrategy; label: string; hint: string }[] = [
  { key: "squash", label: "Squash", hint: "One commit, linear history" },
  { key: "merge", label: "Merge commit", hint: "Keeps both histories" },
  { key: "rebase", label: "Rebase", hint: "Replays commits, no merge commit" },
];

function stateVariant(state: string) {
  switch (state.toLowerCase()) {
    case "open":
      return "success" as const;
    case "merged":
      return "primary" as const;
    case "closed":
      return "default" as const;
    default:
      return "default" as const;
  }
}

function PrRow({
  pr,
  onMerge,
  onOpen,
}: {
  pr: PullRequest;
  onMerge: (pr: PullRequest) => void;
  onOpen: (pr: PullRequest) => void;
}) {
  const toast = useStore((s) => s.toast);
  const open = pr.state.toLowerCase() === "open";

  const openInBrowser = async () => {
    try {
      await openUrl(pr.url);
    } catch (err) {
      toast("error", `Could not open the browser: ${String(err)}`);
    }
  };

  const updated = Number.isNaN(Date.parse(pr.updatedAt))
    ? ""
    : timeAgo(Math.floor(Date.parse(pr.updatedAt) / 1000));

  return (
    <div className="group rounded-lg border border-border bg-card/40 px-3 py-2.5 transition-colors hover:border-border/80 hover:bg-card/60">
      <div className="flex items-start gap-2">
        <span className="mt-0.5 font-mono text-[11px] text-muted-foreground">#{pr.number}</span>
        <button
          className="min-w-0 flex-1 truncate text-left text-[12.5px] font-medium leading-snug text-foreground/95 hover:text-primary"
          onClick={() => onOpen(pr)}
          title="Open details"
        >
          {pr.title}
        </button>
        {pr.draft ? <Badge>draft</Badge> : null}
        <Badge variant={stateVariant(pr.state)}>{pr.state.toLowerCase()}</Badge>
        {pr.review ? (
          <Badge variant={pr.review === "APPROVED" ? "success" : "warning"}>
            {pr.review.toLowerCase().replace("_", " ")}
          </Badge>
        ) : null}
      </div>

      <div className="mt-1 flex items-center gap-1.5 pl-6 text-[10.5px] text-muted-foreground">
        <span className="rounded bg-muted/60 px-1 font-mono text-[10px] text-foreground/70">
          {pr.head}
        </span>
        <span className="text-muted-foreground/40">→</span>
        <span className="rounded bg-muted/60 px-1 font-mono text-[10px] text-foreground/70">
          {pr.base}
        </span>
        {pr.author ? <span>· {pr.author}</span> : null}
        {updated ? <span>· {updated} ago</span> : null}
        {pr.mergeable === "CONFLICTING" ? (
          <span className="text-warning">· conflicts</span>
        ) : null}

        <span className="ml-auto flex items-center gap-1">
          <Tip label="Open on GitHub">
            <button
              className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
              onClick={openInBrowser}
            >
              <ExternalLink className="size-3" />
            </button>
          </Tip>
          {open ? (
            <Button
              variant="outline"
              size="xs"
              className="gap-1"
              onClick={() => onMerge(pr)}
            >
              <GitMerge className="size-3" />
              Merge
            </Button>
          ) : null}
        </span>
      </div>
    </div>
  );
}

function MergeDialog({
  pr,
  onClose,
  onChanged,
}: {
  pr: PullRequest | null;
  onClose: () => void;
  onChanged: () => void;
}) {
  const mergePr = useStore((s) => s.mergePr);
  const busy = useStore((s) => s.busy);
  const state = useStore((s) => s.state);
  const toast = useStore((s) => s.toast);
  const [strategy, setStrategy] = useState<MergeStrategy>("squash");
  const [deleteBranch, setDeleteBranch] = useState(true);
  const [auto, setAuto] = useState(false);

  useEffect(() => {
    if (pr) {
      setStrategy("squash");
      setDeleteBranch(true);
      setAuto(false);
    }
  }, [pr]);

  return (
    <Dialog open={!!pr} onOpenChange={(v) => !v && onClose()}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <GitMerge className="size-4 text-primary" />
            Merge pull request #{pr?.number}
          </DialogTitle>
          <DialogDescription className="line-clamp-2">{pr?.title}</DialogDescription>
        </DialogHeader>

        <div className="space-y-2">
          {STRATEGIES.map((s) => (
            <button
              key={s.key}
              onClick={() => setStrategy(s.key)}
              className={cn(
                "flex w-full items-center gap-2 rounded-md border px-2.5 py-2 text-left transition-colors",
                strategy === s.key
                  ? "border-primary/40 bg-primary/10"
                  : "border-border bg-card/40 hover:bg-accent/50",
              )}
            >
              <span
                className={cn(
                  "grid size-3.5 place-items-center rounded-full border",
                  strategy === s.key ? "border-primary" : "border-muted-foreground/40",
                )}
              >
                {strategy === s.key ? <span className="size-1.5 rounded-full bg-primary" /> : null}
              </span>
              <span className="min-w-0">
                <span className="block text-[12px] font-medium">{s.label}</span>
                <span className="block text-[10.5px] text-muted-foreground">{s.hint}</span>
              </span>
            </button>
          ))}

          <label className="mt-1 flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
            <span className="text-[12px]">Delete the head branch after merging</span>
            <Switch checked={deleteBranch} onCheckedChange={setDeleteBranch} />
          </label>

          <label className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
            <span className="min-w-0 pr-2">
              <span className="block text-[12px]">Auto-merge when checks pass</span>
              <span className="block text-[10.5px] text-muted-foreground">
                GitHub merges it for you once CI and reviews are green.
              </span>
            </span>
            <Switch checked={auto} onCheckedChange={setAuto} />
          </label>

          {pr?.mergeable === "CONFLICTING" ? (
            <p className="rounded-md border border-warning/25 bg-warning/10 px-2 py-1.5 text-[10.5px] leading-relaxed text-warning">
              GitHub reports conflicts on this pull request. Resolve them on the branch before
              merging.
            </p>
          ) : null}
        </div>

        <DialogFooter>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button
            disabled={!!busy}
            onClick={async () => {
              if (!pr) return;
              if (auto) {
                if (!state) return;
                try {
                  await api.setAutoMerge(state.summary.root, pr.number, strategy, true);
                  toast("success", `Auto-merge enabled for #${pr.number}`);
                  onChanged();
                  onClose();
                } catch (err) {
                  toast("error", errorText(err));
                }
                return;
              }
              const ok = await mergePr(pr.number, strategy, deleteBranch);
              if (ok) onClose();
            }}
            className="gap-1.5"
          >
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : <GitMerge className="size-3.5" />}
            {auto ? "Enable auto-merge" : "Merge"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

export function PullsPanel() {
  const state = useStore((s) => s.state);
  const gh = useStore((s) => s.gh);
  const pulls = useStore((s) => s.pulls);
  const loading = useStore((s) => s.pullsLoading);
  const filter = useStore((s) => s.pullsFilter);
  const loadPulls = useStore((s) => s.loadPulls);
  const busy = useStore((s) => s.busy);

  const [createOpen, setCreateOpen] = useState(false);
  const [releaseOpen, setReleaseOpen] = useState(false);
  const [mergeTarget, setMergeTarget] = useState<PullRequest | null>(null);
  const [detailsTarget, setDetailsTarget] = useState<PullRequest | null>(null);

  const root = state?.summary.root;

  useEffect(() => {
    if (root) void loadPulls("open");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root]);

  if (!state) return null;

  const blocked = gh && (!gh.installed || !gh.authenticated);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex items-center gap-2 border-b border-border px-3 py-2">
        <div className="flex items-center rounded-md bg-muted/60 p-0.5">
          {FILTERS.map((f) => (
            <button
              key={f.key}
              onClick={() => loadPulls(f.key)}
              className={cn(
                "rounded px-2 py-1 text-[11px] font-medium transition-colors",
                filter === f.key
                  ? "bg-card text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {f.label}
            </button>
          ))}
        </div>

        {loading ? <Loader2 className="size-3 animate-spin text-muted-foreground" /> : null}

        <div className="ml-auto flex items-center gap-1.5">
          <Tip label="Refresh pull requests">
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => loadPulls(filter)}
              disabled={!!busy || loading}
            >
              <RefreshCw className="size-3.5" />
            </Button>
          </Tip>
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={() => setReleaseOpen(true)}
            disabled={!!busy || !!blocked}
          >
            <Rocket className="size-3.5" />
            Release
          </Button>
          <Button
            size="sm"
            className="gap-1.5"
            onClick={() => setCreateOpen(true)}
            disabled={!!busy || !!blocked}
          >
            <GitPullRequest className="size-3.5" />
            New PR
          </Button>
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        {blocked ? (
          <div className="mx-auto mt-6 max-w-md rounded-lg border border-warning/25 bg-warning/[0.07] p-4">
            <p className="flex items-center gap-2 text-[12px] font-medium text-warning">
              <AlertTriangle className="size-3.5" />
              {gh?.installed ? "GitHub CLI is not authenticated" : "GitHub CLI is not installed"}
            </p>
            <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">
              {gh?.message}
            </p>
            <div className="mt-2.5 flex items-center gap-1.5 rounded border border-border bg-background/60 px-2 py-1.5 font-mono text-[11px] text-foreground/80">
              <Terminal className="size-3 shrink-0 text-muted-foreground" />
              {gh?.installed ? "gh auth login" : "https://cli.github.com"}
            </div>
            <p className="mt-2 text-[10.5px] leading-relaxed text-muted-foreground/70">
              myworkflow uses your existing gh session, so no token is ever pasted into this app.
            </p>
          </div>
        ) : loading && pulls.length === 0 ? (
          <div className="flex h-full items-center justify-center">
            <Loader2 className="size-4 animate-spin text-muted-foreground" />
          </div>
        ) : pulls.length === 0 ? (
          <div className="flex flex-col items-center gap-2 py-12 text-center">
            <GitPullRequest className="size-5 text-muted-foreground/40" />
            <p className="text-xs text-muted-foreground">
              No {filter === "all" ? "" : filter} pull requests.
            </p>
            <Button variant="outline" size="sm" onClick={() => setCreateOpen(true)} className="mt-1 gap-1.5">
              <GitPullRequest className="size-3.5" />
              Open the first one
            </Button>
          </div>
        ) : (
          <div className="space-y-1.5">
            {pulls.map((pr) => (
              <PrRow
                key={pr.number}
                pr={pr}
                onMerge={setMergeTarget}
                onOpen={setDetailsTarget}
              />
            ))}
          </div>
        )}
      </div>

      {gh?.authenticated ? (
        <div className="border-t border-border px-3 py-2 text-[10px] text-muted-foreground/60">
          {gh.version ?? "gh"} {gh.account ? `· signed in as ${gh.account}` : null}
        </div>
      ) : null}

      <CreatePrDialog open={createOpen} onOpenChange={setCreateOpen} />
      <ReleaseDialog open={releaseOpen} onOpenChange={setReleaseOpen} />
      <MergeDialog
        pr={mergeTarget}
        onClose={() => setMergeTarget(null)}
        onChanged={() => loadPulls(filter)}
      />
      <PrDetailsDialog
        number={detailsTarget?.number ?? null}
        onClose={() => setDetailsTarget(null)}
        onChanged={() => loadPulls(filter)}
      />
    </div>
  );
}
