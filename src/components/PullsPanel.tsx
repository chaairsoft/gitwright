import { useEffect, useState, memo } from "react";
import {
  AlertTriangle,
  CloudUpload,
  ExternalLink,
  GitMerge,
  GitPullRequest,
  KeyRound,
  Loader2,
  RefreshCw,
  Rocket,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { useI18n, type MessageKey } from "@/lib/i18n";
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
import { CreatePullRequestDialog } from "@/components/CreatePullRequestDialog";
import { PullRequestDetailsDialog } from "@/components/PullRequestDetailsDialog";
import { PublishDialog } from "@/components/PublishDialog";
import { ReleaseDialog } from "@/components/ReleaseDialog";

const FILTERS: { key: PullsFilter; label: MessageKey }[] = [
  { key: "open", label: "pulls.filter.open" },
  { key: "merged", label: "pulls.filter.merged" },
  { key: "closed", label: "pulls.filter.closed" },
  { key: "all", label: "pulls.filter.all" },
];

const STRATEGIES: { key: MergeStrategy; label: MessageKey; hint: MessageKey }[] = [
  { key: "squash", label: "pulls.strategy.squash", hint: "pulls.strategy.squashHint" },
  { key: "merge", label: "pulls.strategy.merge", hint: "pulls.strategy.mergeHint" },
  { key: "rebase", label: "pulls.strategy.rebase", hint: "pulls.strategy.rebaseHint" },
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

function PullRequestRow({
  pr,
  onMerge,
  onOpen,
}: {
  pr: PullRequest;
  onMerge: (pr: PullRequest) => void;
  onOpen: (pr: PullRequest) => void;
}) {
  const toast = useStore((s) => s.toast);
  const { t, locale } = useI18n();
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
    : timeAgo(Math.floor(Date.parse(pr.updatedAt) / 1000), locale);

  return (
    <div className="group rounded-lg border border-border bg-card/40 px-3 py-2.5 transition-colors hover:border-border/80 hover:bg-card/60">
      <div className="flex items-start gap-2">
        <span className="mt-0.5 font-mono text-[11px] text-muted-foreground">#{pr.number}</span>
        <button
          className="min-w-0 flex-1 truncate text-start text-[12.5px] font-medium leading-snug text-foreground/95 hover:text-primary"
          onClick={() => onOpen(pr)}
          title="Open details"
        >
          {pr.title}
        </button>
        {pr.draft ? <Badge>{t("pulls.draft")}</Badge> : null}
        <Badge variant={stateVariant(pr.state)}>
          {pr.state.toLowerCase() === "merged"
            ? t("pulls.state.merged")
            : pr.state.toLowerCase() === "closed"
              ? t("pulls.state.closed")
              : t("pulls.state.open")}
        </Badge>
        {pr.review ? (
          <Badge variant={pr.review === "APPROVED" ? "success" : "warning"}>
            {pr.review === "APPROVED"
              ? t("pulls.review.approved")
              : pr.review === "CHANGES_REQUESTED"
                ? t("pulls.review.changes")
                : pr.review === "REVIEW_REQUIRED"
                  ? t("pulls.review.required")
                  : t("pulls.review.commented")}
          </Badge>
        ) : null}
      </div>

      <div className="mt-1 flex items-center gap-1.5 ps-6 text-[10.5px] text-muted-foreground">
        <span className="rounded bg-muted/60 px-1 font-mono text-[10px] text-foreground/70">
          {pr.head}
        </span>
        <span className="inline-block text-muted-foreground/40 rtl:-scale-x-100">→</span>
        <span className="rounded bg-muted/60 px-1 font-mono text-[10px] text-foreground/70">
          {pr.base}
        </span>
        {pr.author ? <span>· {pr.author}</span> : null}
        {updated ? <span>· {t("pulls.updated", { time: updated })}</span> : null}
        {pr.mergeable === "CONFLICTING" ? (
          <span className="text-warning">· {t("pulls.conflicts")}</span>
        ) : null}

        <span className="ms-auto flex items-center gap-1">
          <Tip label={t("pulls.openGithub")}>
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
              {t("pulls.merge")}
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
  const mergePullRequest = useStore((s) => s.mergePullRequest);
  const resolvePullRequestConflicts = useStore(
    (s) => s.resolvePullRequestConflicts,
  );
  const busy = useStore((s) => s.busy);
  const state = useStore((s) => s.state);
  const pullsError = useStore((s) => s.pullsError);
  const toast = useStore((s) => s.toast);
  const [strategy, setStrategy] = useState<MergeStrategy>("squash");
  const [deleteBranch, setDeleteBranch] = useState(true);
  const [auto, setAuto] = useState(false);
  const [marking, setMarking] = useState(false);
  const { t } = useI18n();

  const headBranch = pr?.head.includes(":")
    ? (pr.head.split(":").pop() ?? pr.head)
    : (pr?.head ?? "");

  const markReady = async () => {
    if (!pr || !state) return;
    setMarking(true);
    try {
      await api.setPullRequestDraft(state.summary.root, pr.number, false);
      toast("success", t("pulls.markedReady", { number: pr.number }));
      onChanged();
      onClose();
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setMarking(false);
    }
  };

  const resolveLocally = async () => {
    if (!pr) return;
    const result = await resolvePullRequestConflicts(headBranch, pr.base);
    if (!result) return;
    onClose();
    if (result.conflicts === 0) {
      toast("info", t("pulls.mergedLocallyPush", { branch: headBranch }));
    }
  };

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
            {t("pulls.mergeTitle", { number: pr?.number ?? 0 })}
          </DialogTitle>
          <DialogDescription className="line-clamp-2">{pr?.title}</DialogDescription>
        </DialogHeader>

        <div className="space-y-2">
          {STRATEGIES.map((s) => (
            <button
              key={s.key}
              onClick={() => setStrategy(s.key)}
              className={cn(
                "flex w-full items-center gap-2 rounded-md border px-2.5 py-2 text-start transition-colors",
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
                <span className="block text-[12px] font-medium">{t(s.label)}</span>
                <span className="block text-[10.5px] text-muted-foreground">{t(s.hint)}</span>
              </span>
            </button>
          ))}

          <label className="mt-1 flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
            <span className="text-[12px]">{t("pulls.deleteBranch")}</span>
            <Switch checked={deleteBranch} onCheckedChange={setDeleteBranch} />
          </label>

          <label className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
            <span className="min-w-0 pe-2">
              <span className="block text-[12px]">{t("pulls.autoMerge")}</span>
              <span className="block text-[10.5px] text-muted-foreground">
                {t("pulls.autoMergeHint")}
              </span>
            </span>
            <Switch
              checked={auto}
              onCheckedChange={setAuto}
            />
          </label>

          {pr?.draft ? (
            <div className="space-y-1.5 rounded-md border border-border bg-muted/40 px-2 py-1.5">
              <p className="text-[10.5px] leading-relaxed text-muted-foreground">
                {t("pulls.draftWarn")}
              </p>
              <Button
                size="xs"
                variant="outline"
                disabled={marking || !!busy}
                onClick={() => void markReady()}
              >
                {marking ? t("common.loading") : t("prd.markReady")}
              </Button>
            </div>
          ) : null}

          {pr?.mergeable === "CONFLICTING" ? (
            <div className="space-y-1.5 rounded-md border border-warning/25 bg-warning/10 px-2 py-1.5">
              <p className="text-[10.5px] leading-relaxed text-warning">
                {t("pulls.conflictWarn")}
              </p>
              <Button
                size="xs"
                variant="outline"
                disabled={!!busy}
                onClick={() => void resolveLocally()}
              >
                {t("pulls.resolveLocally")}
              </Button>
              <p className="text-[10px] leading-relaxed text-muted-foreground">
                {t("pulls.resolveLocallyHint", {
                  base: pr.base,
                  head: headBranch,
                })}
              </p>
            </div>
          ) : null}
        </div>

        <DialogFooter>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button
            disabled={!!busy || pr?.draft || pr?.mergeable === "CONFLICTING"}
            onClick={async () => {
              if (!pr) return;
              if (auto) {
                if (!state) return;
                try {
                  await api.setPullRequestAutoMerge(
                    state.summary.root,
                    pr.number,
                    strategy,
                    true,
                    deleteBranch,
                  );
                  toast("success", t("toast.autoMerge", { number: pr.number }));
                  onChanged();
                  onClose();
                } catch (err) {
                  toast("error", errorText(err));
                }
                return;
              }
              const ok = await mergePullRequest(pr.number, strategy, deleteBranch);
              if (ok) onClose();
            }}
            className="gap-1.5"
          >
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : <GitMerge className="size-3.5" />}
            {auto ? t("pulls.enableAuto") : t("pulls.merge")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function PullsPanelBase({ onOpenSettings }: { onOpenSettings: () => void }) {
  const state = useStore((s) => s.state);
  const pullsError = useStore((s) => s.pullsError);
  const pullsErrorKind = useStore((s) => s.pullsErrorKind);
  const pulls = useStore((s) => s.pulls);
  const loading = useStore((s) => s.pullsLoading);
  const filter = useStore((s) => s.pullsFilter);
  const loadPullRequests = useStore((s) => s.loadPullRequests);
  const busy = useStore((s) => s.busy);

  const { t } = useI18n();
  const [createOpen, setCreateOpen] = useState(false);
  const [releaseOpen, setReleaseOpen] = useState(false);
  const [publishOpen, setPublishOpen] = useState(false);
  const [mergeTarget, setMergeTarget] = useState<PullRequest | null>(null);
  const [detailsTarget, setDetailsTarget] = useState<PullRequest | null>(null);

  const root = state?.summary.root;
  const blocked = pullsErrorKind === "noRemote" || pullsErrorKind === "noToken";
  const errorTitle =
    pullsErrorKind === "noRemote"
      ? t("pulls.noRemote")
      : pullsErrorKind === "noToken"
        ? t("pulls.githubRequired")
        : t("pulls.githubFailed");
  const errorHint =
    pullsErrorKind === "noRemote"
      ? t("pulls.noRemoteHint")
      : pullsErrorKind === "noToken"
        ? t("pulls.tokenHint")
        : null;

  useEffect(() => {
    if (root) void loadPullRequests("open");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root]);

  if (!state) return null;


  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex items-center gap-2 border-b border-border px-3 py-2">
        <div className="flex items-center rounded-md bg-muted/60 p-0.5">
          {FILTERS.map((f) => (
            <button
              key={f.key}
              onClick={() => loadPullRequests(f.key)}
              className={cn(
                "rounded px-2 py-1 text-[11px] font-medium transition-colors",
                filter === f.key
                  ? "bg-card text-foreground shadow-xs"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {t(f.label)}
            </button>
          ))}
        </div>

        {loading ? <Loader2 className="size-3 animate-spin text-muted-foreground" /> : null}

        <div className="ms-auto flex items-center gap-1.5">
          <Tip label={t("pulls.refresh")}>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => loadPullRequests(filter)}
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
            disabled={!!busy || blocked}
          >
            <Rocket className="size-3.5" />
            {t("pulls.release")}
          </Button>
          <Button
            size="sm"
            className="gap-1.5"
            onClick={() => setCreateOpen(true)}
            disabled={!!busy || blocked}
          >
            <GitPullRequest className="size-3.5" />
            {t("pulls.new")}
          </Button>
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        {pullsError ? (
          pullsErrorKind === "noRemote" || pullsErrorKind === "noToken" ? (
            <div className="mx-auto mt-10 max-w-sm text-center">
              <div
                className={cn(
                  "mx-auto grid size-10 place-items-center rounded-full ring-1",
                  pullsErrorKind === "noRemote"
                    ? "bg-primary/10 text-primary ring-primary/20"
                    : "bg-warning/10 text-warning ring-warning/25",
                )}
              >
                {pullsErrorKind === "noRemote" ? (
                  <CloudUpload className="size-4" />
                ) : (
                  <KeyRound className="size-4" />
                )}
              </div>
              <h3 className="mt-3 text-[13px] font-semibold">{errorTitle}</h3>
              <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">
                {pullsError}
              </p>
              {errorHint ? (
                <p className="mt-1 text-[10.5px] leading-relaxed text-muted-foreground/70">
                  {errorHint}
                </p>
              ) : null}
              <Button
                size="sm"
                className="mt-4 gap-1.5"
                onClick={() =>
                  pullsErrorKind === "noRemote"
                    ? setPublishOpen(true)
                    : onOpenSettings()
                }
              >
                {pullsErrorKind === "noRemote" ? (
                  <>
                    <CloudUpload className="size-3.5" />
                    {t("pulls.publishAction")}
                  </>
                ) : (
                  <>
                    <KeyRound className="size-3.5" />
                    {t("pulls.openSettings")}
                  </>
                )}
              </Button>
            </div>
          ) : (
            <div className="mx-auto mt-6 max-w-md rounded-lg border border-destructive/20 bg-destructive/[0.06] p-4">
              <p className="flex items-center gap-2 text-[12px] font-medium text-destructive">
                <AlertTriangle className="size-3.5" />
                {errorTitle}
              </p>
              <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">
                {pullsError}
              </p>
            </div>
          )
        ) : loading && pulls.length === 0 ? (
          <div className="flex h-full items-center justify-center">
            <Loader2 className="size-4 animate-spin text-muted-foreground" />
          </div>
        ) : pulls.length === 0 ? (
          <div className="flex flex-col items-center gap-2 py-12 text-center">
            <GitPullRequest className="size-5 text-muted-foreground/40" />
            <p className="text-xs text-muted-foreground">
              {filter === "all"
                ? t("pulls.emptyAll")
                : t("pulls.empty", { filter: t(`pulls.filter.${filter}` as MessageKey) })}
            </p>
            <Button variant="outline" size="sm" onClick={() => setCreateOpen(true)} className="mt-1 gap-1.5">
              <GitPullRequest className="size-3.5" />
              {t("pulls.first")}
            </Button>
          </div>
        ) : (
          <div className="space-y-1.5">
            {pulls.map((pr) => (
              <PullRequestRow
                key={pr.number}
                pr={pr}
                onMerge={setMergeTarget}
                onOpen={setDetailsTarget}
              />
            ))}
          </div>
        )}
      </div>

      <CreatePullRequestDialog open={createOpen} onOpenChange={setCreateOpen} />
      <PublishDialog
        open={publishOpen}
        onOpenChange={(open) => {
          setPublishOpen(open);
          if (!open) void loadPullRequests(filter);
        }}
      />
      <ReleaseDialog open={releaseOpen} onOpenChange={setReleaseOpen} />
      <MergeDialog
        pr={mergeTarget}
        onClose={() => setMergeTarget(null)}
        onChanged={() => loadPullRequests(filter)}
      />
      <PullRequestDetailsDialog
        number={detailsTarget?.number ?? null}
        onClose={() => setDetailsTarget(null)}
        onChanged={() => loadPullRequests(filter)}
      />
    </div>
  );
}

export const PullsPanel = memo(PullsPanelBase);
