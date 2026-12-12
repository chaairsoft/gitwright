import { memo, useCallback, useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Clock,
  Download,
  ExternalLink,
  FolderOpen,
  GitBranch,
  Loader2,
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  Square,
  Workflow,
  XCircle,
} from "lucide-react";
import { Channel } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { useStore } from "@/lib/store";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { api, errorCode, errorText } from "@/lib/ipc";
import type {
  ArtifactProgress,
  PendingDeployment,
  WorkflowArtifact,
  WorkflowJob,
  WorkflowRun,
  WorkflowRunDetails,
  WorkflowStep,
  WorkflowSummary,
} from "@/lib/types";
import { cn, timeAgo } from "@/lib/utils";
import { formatBytes } from "@/lib/updater";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { DispatchWorkflowDialog } from "@/components/DispatchWorkflowDialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tip } from "@/components/ui/tooltip";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

function isActive(status: string) {
  return status !== "completed";
}

function statusKey(status: string, conclusion: string | null): MessageKey {
  const value = status === "completed" ? (conclusion ?? "unknown") : status;
  switch (value) {
    case "queued":
    case "requested":
    case "pending":
      return "actions.status.queued";
    case "waiting":
      return "actions.status.waiting";
    case "in_progress":
      return "actions.status.running";
    case "success":
      return "actions.status.success";
    case "failure":
      return "actions.status.failure";
    case "timed_out":
      return "actions.status.timedOut";
    case "startup_failure":
      return "actions.status.startupFailure";
    case "action_required":
      return "actions.status.actionRequired";
    case "cancelled":
      return "actions.status.cancelled";
    case "skipped":
      return "actions.status.skipped";
    case "neutral":
    case "stale":
      return "actions.status.neutral";
    default:
      return "actions.status.unknown";
  }
}

function statusTone(status: string, conclusion: string | null): string {
  if (isActive(status)) {
    return status === "queued" || status === "waiting" || status === "requested"
      ? "border-warning/25 bg-warning/10 text-warning"
      : "border-primary/25 bg-primary/10 text-primary";
  }
  switch (conclusion) {
    case "success":
      return "border-success/25 bg-success/10 text-success";
    case "failure":
    case "timed_out":
    case "startup_failure":
    case "action_required":
      return "border-destructive/25 bg-destructive/10 text-destructive";
    default:
      return "border-border bg-muted/50 text-muted-foreground";
  }
}

function statusDotClass(status: string, conclusion: string | null): string {
  if (isActive(status)) {
    return status === "queued" || status === "waiting" || status === "requested"
      ? "bg-warning"
      : "bg-primary";
  }
  if (conclusion === "success") return "bg-success";
  if (
    conclusion === "failure" ||
    conclusion === "timed_out" ||
    conclusion === "startup_failure" ||
    conclusion === "action_required"
  ) {
    return "bg-destructive";
  }
  return "bg-muted-foreground/60";
}

function StatusDot({ status, conclusion }: { status: string; conclusion: string | null }) {
  if (isActive(status)) {
    return <Loader2 className="size-3 shrink-0 animate-spin text-primary" />;
  }
  if (conclusion === "success") {
    return <CheckCircle2 className="size-3 shrink-0 text-success" />;
  }
  if (
    conclusion === "failure" ||
    conclusion === "timed_out" ||
    conclusion === "startup_failure" ||
    conclusion === "action_required"
  ) {
    return <XCircle className="size-3 shrink-0 text-destructive" />;
  }
  if (conclusion === "cancelled") {
    return <Square className="size-2.5 shrink-0 fill-current text-muted-foreground" />;
  }
  return <Clock className="size-3 shrink-0 text-muted-foreground" />;
}

function StatusBadge({
  status,
  conclusion,
  t,
}: {
  status: string;
  conclusion: string | null;
  t: (key: MessageKey) => string;
}) {
  return (
    <span
      className={cn(
        "inline-flex shrink-0 items-center gap-1 rounded border px-1.5 py-0.5 text-[9.5px] font-medium",
        statusTone(status, conclusion),
      )}
    >
      {isActive(status) ? <Loader2 className="size-2.5 animate-spin" /> : null}
      {t(statusKey(status, conclusion))}
    </span>
  );
}

let notificationReady = false;

async function notifyDesktop(title: string, body: string) {
  try {
    let granted = notificationReady || (await isPermissionGranted());
    if (!granted) granted = (await requestPermission()) === "granted";
    notificationReady = granted;
    if (granted) sendNotification({ title, body });
  } catch {
    // A missing notification daemon must not break the run list.
  }
}

function shortSha(sha: string) {
  return sha ? sha.slice(0, 7) : "";
}

function safeFileName(name: string) {
  const cleaned = name
    .replace(/[\\/:*?"<>|\u0000-\u001f]/g, "_")
    .replace(/^\.+/, "")
    .trim();
  return cleaned || "artifact";
}

function durationText(start: string | null, end: string | null): string {
  if (!start) return "";
  const from = Date.parse(start);
  const to = end ? Date.parse(end) : Date.now();
  if (Number.isNaN(from) || Number.isNaN(to)) return "";
  const seconds = Math.max(0, Math.round((to - from) / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (minutes < 60) return `${minutes}m ${rest}s`;
  const hours = Math.floor(minutes / 60);
  return `${hours}h ${minutes % 60}m`;
}

function RunRow({
  run,
  busy,
  onOpen,
  onCancel,
  onRerun,
}: {
  run: WorkflowRun;
  busy: boolean;
  onOpen: () => void;
  onCancel: () => void;
  onRerun: () => void;
}) {
  const { t, locale } = useI18n();
  const active = isActive(run.status);
  const failed =
    run.conclusion === "failure" ||
    run.conclusion === "timed_out" ||
    run.conclusion === "startup_failure" ||
    run.conclusion === "action_required";

  return (
    <div
      className={cn(
        "flex items-center gap-2 rounded-md border border-border bg-card/40 px-2 py-1.5 transition-colors hover:border-primary/25",
        active && "border-primary/20",
      )}
    >
      <span
        className={cn(
          "size-1.5 shrink-0 rounded-full",
          statusDotClass(run.status, run.conclusion),
        )}
      />
      <button
        type="button"
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-2 text-start"
      >
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-center gap-1.5">
            <span className="truncate text-[11.5px] font-medium text-foreground">
              {run.displayTitle || run.name}
            </span>
            {run.runAttempt > 1 ? (
              <span className="shrink-0 rounded bg-muted/60 px-1 text-[9px] text-muted-foreground">
                {t("actions.attempt", { number: run.runAttempt })}
              </span>
            ) : null}
          </div>
          <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10px] text-muted-foreground">
            <span className="shrink-0">
              {run.name} #{run.runNumber}
            </span>
            <span className="shrink-0">
              ·{" "}
              {run.actor
                ? t("actions.commitBy", {
                    sha: shortSha(run.headSha),
                    actor: run.actor,
                  })
                : t("actions.commit", { sha: shortSha(run.headSha) })}
            </span>
            {run.headBranch ? (
              <span className="shrink-0 rounded bg-primary/10 px-1 font-mono text-[9px] text-primary">
                {run.headBranch}
              </span>
            ) : null}
            <span className="shrink-0 rounded bg-muted/60 px-1 font-mono text-[9px]">
              {run.event}
            </span>
            <span className="shrink-0">
              · {timeAgo(Date.parse(run.createdAt) / 1000, locale)}
            </span>
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          <StatusBadge status={run.status} conclusion={run.conclusion} t={t} />
          <span className="w-14 text-end text-[9.5px] text-muted-foreground">
            {active
              ? durationText(run.createdAt, null)
              : durationText(run.createdAt, run.updatedAt)}
          </span>
        </div>
      </button>
      <div className="flex shrink-0 items-center gap-0.5">
        {active ? (
          <Tip label={t("actions.cancel")}>
            <button
              type="button"
              className="rounded p-1 text-muted-foreground hover:bg-destructive/15 hover:text-destructive disabled:opacity-50"
              onClick={onCancel}
              disabled={busy}
            >
              <Square className="size-3" />
            </button>
          </Tip>
        ) : (
          <Tip label={failed ? t("actions.rerunFailed") : t("actions.rerun")}>
            <button
              type="button"
              className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-50"
              onClick={onRerun}
              disabled={busy}
            >
              <RotateCcw className="size-3" />
            </button>
          </Tip>
        )}
        <Tip label={t("actions.open")}>
          <button
            type="button"
            className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
            onClick={() => void openUrl(run.htmlUrl).catch(() => undefined)}
          >
            <ExternalLink className="size-3" />
          </button>
        </Tip>
      </div>
    </div>
  );
}

function StepRow({ step, t }: { step: WorkflowStep; t: (key: MessageKey) => string }) {
  return (
    <div className="flex items-center gap-1.5 text-[10px] text-muted-foreground">
      <StatusDot status={step.status} conclusion={step.conclusion} />
      <span className="min-w-0 flex-1 truncate">
        {step.number}. {step.name}
      </span>
      <span className="shrink-0 text-[9px] text-muted-foreground/70">
        {durationText(step.startedAt, step.completedAt)}
      </span>
    </div>
  );
}

function JobCard({
  job,
  t,
  onRerun,
  busy = false,
}: {
  job: WorkflowJob;
  t: (key: MessageKey) => string;
  onRerun?: () => void;
  busy?: boolean;
}) {
  const canRerun = job.status === "completed" && job.conclusion !== "success";
  return (
    <div className="rounded-md border border-border bg-background/40 px-2.5 py-2">
      <div className="flex items-center gap-1.5">
        <StatusDot status={job.status} conclusion={job.conclusion} />
        <span className="min-w-0 flex-1 truncate text-[11px] font-medium text-foreground/90">
          {job.name}
        </span>
        {onRerun && canRerun ? (
          <Tip label={t("actions.rerunJob")}>
            <button
              type="button"
              className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-50"
              onClick={onRerun}
              disabled={busy}
            >
              {busy ? (
                <Loader2 className="size-2.5 animate-spin" />
              ) : (
                <RotateCcw className="size-2.5" />
              )}
            </button>
          </Tip>
        ) : null}
        <StatusBadge status={job.status} conclusion={job.conclusion} t={t} />
        <span className="shrink-0 text-[9.5px] text-muted-foreground">
          {durationText(job.startedAt, job.completedAt)}
        </span>
      </div>
      {job.steps.length > 0 ? (
        <div className="mt-1.5 space-y-0.5 border-t border-border/60 pt-1.5">
          {job.steps.map((step) => (
            <StepRow key={`${job.id}-${step.number}`} step={step} t={t} />
          ))}
        </div>
      ) : null}
    </div>
  );
}

function RunDetailsDialog({
  runId,
  onClose,
  onChanged,
}: {
  runId: number | null;
  onClose: () => void;
  onChanged: () => void;
}) {
  const root = useStore((s) => s.state?.summary.root);
  const toast = useStore((s) => s.toast);
  const { t, locale } = useI18n();
  const [details, setDetails] = useState<WorkflowRunDetails | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [artifacts, setArtifacts] = useState<WorkflowArtifact[]>([]);
  const [artifactsLoading, setArtifactsLoading] = useState(false);
  const [downloading, setDownloading] = useState<{
    key: string;
    received: number;
    total: number | null;
  } | null>(null);
  const [downloaded, setDownloaded] = useState<{ key: string; path: string } | null>(null);
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const [pendingDeployments, setPendingDeployments] = useState<PendingDeployment[]>([]);
  const [deployComment, setDeployComment] = useState("");
  const [deployBusy, setDeployBusy] = useState<string | null>(null);
  const [deployError, setDeployError] = useState<string | null>(null);
  const openedAt = useRef(0);
  const detailsRef = useRef<WorkflowRunDetails | null>(null);
  detailsRef.current = details;

  useEffect(() => {
    if (runId !== null) openedAt.current = Date.now();
    setDownloaded(null);
    setDownloading(null);
    setDownloadError(null);
  }, [runId]);

  const close = () => {
    if (downloading) void api.actionsCancelDownload();
    onClose();
  };

  const handleOpenChange = (next: boolean) => {
    if (next) return;
    // Radix can emit a close event from the click that opened the dialog.
    if (Date.now() - openedAt.current < 300) return;
    close();
  };

  useEffect(() => {
    if (!root || runId === null) {
      setArtifacts([]);
      return;
    }
    let cancelled = false;
    setArtifactsLoading(true);
    api
      .actionsArtifacts(root, runId)
      .then((list) => {
        if (!cancelled) setArtifacts(list);
      })
      .catch(() => {
        if (!cancelled) setArtifacts([]);
      })
      .finally(() => {
        if (!cancelled) setArtifactsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [root, runId, details?.run.status]);

  useEffect(() => {
    if (!root || runId === null) {
      setPendingDeployments([]);
      return;
    }
    let cancelled = false;
    api
      .actionsPendingDeployments(root, runId)
      .then((list) => {
        if (!cancelled) setPendingDeployments(list);
      })
      .catch(() => {
        if (!cancelled) setPendingDeployments([]);
      });
    return () => {
      cancelled = true;
    };
  }, [root, runId, details?.run.status]);

  useEffect(() => {
    if (!root || runId === null) {
      setDetails(null);
      setError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setDetails(null);
    setError(null);
    const load = (silent: boolean) => {
      if (!silent) setLoading(true);
      api
        .actionsRun(root, runId)
        .then((value) => {
          if (!cancelled) {
            setDetails(value);
            setError(null);
          }
        })
        .catch((err) => {
          if (!cancelled) setError(errorText(err));
        })
        .finally(() => {
          if (!cancelled) setLoading(false);
        });
    };
    load(false);
    const timer = window.setInterval(() => {
      if (cancelled || document.visibilityState !== "visible") return;
      if (detailsRef.current?.run.status === "completed") return;
      load(true);
    }, 4000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [root, runId]);

  const startDownload = async (
    key: string,
    defaultName: string,
    start: (destination: string, channel: Channel<ArtifactProgress>) => Promise<void>,
  ) => {
    let destination: string | null;
    try {
      destination = await save({ defaultPath: defaultName });
    } catch (err) {
      toast("error", errorText(err));
      return;
    }
    if (!destination) return;
    setDownloadError(null);
    setDownloaded(null);
    setDownloading({ key, received: 0, total: null });
    const channel = new Channel<ArtifactProgress>();
    channel.onmessage = (event) => {
      if (event.event === "started") {
        setDownloading((current) =>
          current && current.key === key
            ? { ...current, total: event.total }
            : current,
        );
      } else if (event.event === "progress") {
        setDownloading((current) =>
          current && current.key === key
            ? {
                ...current,
                received: event.received,
                total: event.total ?? current.total,
              }
            : current,
        );
      } else {
        setDownloading(null);
        setDownloaded({ key, path: event.path });
        toast("success", t("actions.downloaded"));
      }
    };
    try {
      await start(destination, channel);
    } catch (err) {
      setDownloading(null);
      if (errorCode(err) === "cancelled") {
        toast("info", t("actions.downloadCancelled"));
      } else {
        setDownloadError(errorText(err));
      }
    }
  };

  const downloadArtifact = (artifact: WorkflowArtifact) => {
    if (!root) return;
    void startDownload(
      `artifact:${artifact.id}`,
      `${safeFileName(artifact.name)}.zip`,
      (destination, channel) =>
        api.actionsDownloadArtifact(root, artifact.id, destination, channel),
    );
  };

  const downloadLogs = () => {
    if (!root || runId === null) return;
    void startDownload(
      "logs",
      `run-${runId}-logs.zip`,
      (destination, channel) =>
        api.actionsDownloadLogs(root, runId, destination, channel),
    );
  };

  const downloadPercent =
    downloading?.total && downloading.total > 0
      ? Math.min(100, Math.round((downloading.received / downloading.total) * 100))
      : null;

  const rerunJob = async (jobId: number) => {
    if (!root) return;
    setBusy(`job:${jobId}`);
    try {
      await api.actionsRerunJob(root, jobId);
      toast("success", t("actions.rerunToast"));
      onChanged();
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setBusy(null);
    }
  };

  const reviewDeployment = async (
    deployment: PendingDeployment,
    state: "approved" | "rejected",
  ) => {
    if (!root || runId === null) return;
    const key = `${state}:${deployment.environmentId}`;
    setDeployBusy(key);
    setDeployError(null);
    try {
      await api.actionsReviewDeployments(
        root,
        runId,
        [deployment.environmentId],
        state,
        deployComment,
      );
      toast(
        "success",
        t(
          state === "approved"
            ? "actions.deploymentApproved"
            : "actions.deploymentRejected",
        ),
      );
      setPendingDeployments((current) =>
        current.filter(
          (item) => item.environmentId !== deployment.environmentId,
        ),
      );
      onChanged();
    } catch (err) {
      setDeployError(errorText(err));
    } finally {
      setDeployBusy(null);
    }
  };

  const runAction = async (kind: "cancel" | "rerun" | "rerun-failed") => {
    if (!root || runId === null) return;
    setBusy(kind);
    try {
      if (kind === "cancel") await api.actionsCancel(root, runId);
      else if (kind === "rerun") await api.actionsRerun(root, runId);
      else await api.actionsRerunFailed(root, runId);
      toast("success", t(kind === "cancel" ? "actions.cancelledToast" : "actions.rerunToast"));
      onChanged();
      const updated = await api.actionsRun(root, runId);
      setDetails(updated);
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setBusy(null);
    }
  };

  const run = details?.run;
  const failed =
    run?.conclusion === "failure" ||
    run?.conclusion === "timed_out" ||
    run?.conclusion === "startup_failure" ||
    run?.conclusion === "action_required";

  return (
    <Dialog open={runId !== null} onOpenChange={handleOpenChange}>
      <DialogContent className="max-h-[88vh] max-w-2xl overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Workflow className="size-4 text-primary" />
            {run?.name || t("actions.details")}
          </DialogTitle>
          <DialogDescription>{run?.displayTitle || ""}</DialogDescription>
        </DialogHeader>

        {loading && !details ? (
          <div className="flex items-center justify-center gap-2 py-8 text-[11px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" />
            {t("common.loading")}
          </div>
        ) : error ? (
          <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive">
            {error}
          </p>
        ) : !run ? (
          <p className="py-4 text-[11px] text-muted-foreground">{t("actions.empty")}</p>
        ) : (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center gap-1.5 text-[10px] text-muted-foreground">
              <StatusBadge status={run.status} conclusion={run.conclusion} t={t} />
              <span className="rounded bg-muted/60 px-1 font-mono text-[9px]">
                #{run.runNumber}
                {run.runAttempt > 1 ? ` · ${t("actions.attempt", { number: run.runAttempt })}` : ""}
              </span>
              {run.headBranch ? (
                <span className="inline-flex items-center gap-0.5">
                  <GitBranch className="size-2.5" />
                  <span className="font-mono">{run.headBranch}</span>
                </span>
              ) : null}
              <span className="rounded bg-muted/60 px-1 font-mono text-[9px]">{run.event}</span>
              <span className="font-mono text-[9px]">{shortSha(run.headSha)}</span>
              {run.actor ? <span>· {run.actor}</span> : null}
              <span>· {timeAgo(Date.parse(run.createdAt) / 1000, locale)}</span>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              <Button
                variant="outline"
                size="sm"
                className="h-6 gap-1 px-2 text-[10px]"
                onClick={() => void openUrl(run.htmlUrl)}
              >
                <ExternalLink className="size-3" />
                {t("actions.open")}
              </Button>
              {isActive(run.status) ? (
                <Button
                  variant="outline"
                  size="sm"
                  className="h-6 gap-1 px-2 text-[10px] text-destructive"
                  onClick={() => void runAction("cancel")}
                  disabled={!!busy}
                >
                  {busy === "cancel" ? (
                    <Loader2 className="size-3 animate-spin" />
                  ) : (
                    <Square className="size-2.5" />
                  )}
                  {t("actions.cancel")}
                </Button>
              ) : (
                <>
                  <Button
                    variant="outline"
                    size="sm"
                    className="h-6 gap-1 px-2 text-[10px]"
                    onClick={() => void runAction("rerun")}
                    disabled={!!busy}
                  >
                    {busy === "rerun" ? (
                      <Loader2 className="size-3 animate-spin" />
                    ) : (
                      <RotateCcw className="size-3" />
                    )}
                    {t("actions.rerun")}
                  </Button>
                  {failed ? (
                    <Button
                      variant="outline"
                      size="sm"
                      className="h-6 gap-1 px-2 text-[10px]"
                      onClick={() => void runAction("rerun-failed")}
                      disabled={!!busy}
                    >
                      {busy === "rerun-failed" ? (
                        <Loader2 className="size-3 animate-spin" />
                      ) : (
                        <AlertTriangle className="size-3" />
                      )}
                      {t("actions.rerunFailed")}
                    </Button>
                  ) : null}
                </>
              )}
            </div>

            {pendingDeployments.length > 0 ? (
              <div className="rounded-md border border-warning/25 bg-warning/10 px-2.5 py-2">
                <p className="text-[10px] font-semibold uppercase tracking-wider text-warning">
                  {t("actions.deployments")}
                </p>
                <Input
                  value={deployComment}
                  onChange={(event) => setDeployComment(event.target.value)}
                  placeholder={t("actions.deploymentComment")}
                  className="mt-1 h-7 text-[10.5px]"
                />
                <div className="mt-1.5 space-y-1">
                  {pendingDeployments.map((deployment) => (
                    <div
                      key={deployment.environmentId}
                      className="flex flex-wrap items-center gap-1.5"
                    >
                      <span className="min-w-0 flex-1 truncate text-[10.5px] text-foreground/85">
                        {deployment.environmentName}
                      </span>
                      {deployment.waitTimer ? (
                        <span className="shrink-0 text-[9.5px] text-muted-foreground">
                          {t("actions.deploymentWait", {
                            minutes: deployment.waitTimer,
                          })}
                        </span>
                      ) : null}
                      <Button
                        variant="outline"
                        size="sm"
                        className="h-5 gap-1 px-1.5 text-[9.5px]"
                        disabled={
                          !deployment.currentUserCanApprove || !!deployBusy
                        }
                        onClick={() =>
                          void reviewDeployment(deployment, "approved")
                        }
                      >
                        {deployBusy === `approved:${deployment.environmentId}` ? (
                          <Loader2 className="size-2.5 animate-spin" />
                        ) : null}
                        {t("actions.approve")}
                      </Button>
                      <Button
                        variant="outline"
                        size="sm"
                        className="h-5 gap-1 px-1.5 text-[9.5px] text-destructive"
                        disabled={
                          !deployment.currentUserCanApprove || !!deployBusy
                        }
                        onClick={() =>
                          void reviewDeployment(deployment, "rejected")
                        }
                      >
                        {deployBusy === `rejected:${deployment.environmentId}` ? (
                          <Loader2 className="size-2.5 animate-spin" />
                        ) : null}
                        {t("actions.reject")}
                      </Button>
                    </div>
                  ))}
                </div>
                {deployError ? (
                  <p className="mt-1 text-[10px] text-destructive">
                    {deployError}
                  </p>
                ) : null}
              </div>
            ) : null}

            <div>
              <p className="mb-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                {t("actions.jobs")}
              </p>
              {details && details.jobs.length > 0 ? (
                <div className="space-y-1.5">
                  {details.jobs.map((job) => (
                    <JobCard
                      key={job.id}
                      job={job}
                      t={t}
                      busy={busy === `job:${job.id}`}
                      onRerun={() => void rerunJob(job.id)}
                    />
                  ))}
                </div>
              ) : (
                <p className="text-[10.5px] text-muted-foreground">{t("actions.noJobs")}</p>
              )}
            </div>

            <div>
              <div className="mb-1 flex items-center justify-between gap-2">
                <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                  {t("actions.artifacts")}
                </p>
                <div className="flex items-center gap-1.5">
                  {downloading?.key === "logs" ? (
                    <div className="flex items-center gap-1.5">
                      <div className="h-1 w-16 overflow-hidden rounded-full bg-primary/20">
                        <div
                          className="h-full rounded-full bg-primary"
                          style={{ width: `${downloadPercent ?? 0}%` }}
                        />
                      </div>
                      <span className="w-14 text-end text-[9px] text-muted-foreground">
                        {formatBytes(downloading.received)}
                      </span>
                      <Button
                        variant="ghost"
                        size="sm"
                        className="h-5 px-1 text-[9px]"
                        onClick={() => void api.actionsCancelDownload()}
                      >
                        {t("common.cancel")}
                      </Button>
                    </div>
                  ) : downloaded?.key === "logs" ? (
                    <Button
                      variant="outline"
                      size="sm"
                      className="h-6 gap-1 px-2 text-[10px]"
                      onClick={() => void revealItemInDir(downloaded.path)}
                    >
                      <FolderOpen className="size-3" />
                      {t("actions.show")}
                    </Button>
                  ) : (
                    <Button
                      variant="outline"
                      size="sm"
                      className="h-6 gap-1 px-2 text-[10px]"
                      onClick={downloadLogs}
                      disabled={!!downloading}
                    >
                      <Download className="size-3" />
                      {t("actions.logs")}
                    </Button>
                  )}
                </div>
              </div>
              {downloadError ? (
                <p className="mb-1 rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1 text-[10px] text-destructive">
                  {downloadError}
                </p>
              ) : null}
              {artifactsLoading ? (
                <p className="text-[10.5px] text-muted-foreground">{t("common.loading")}</p>
              ) : artifacts.length === 0 ? (
                <p className="text-[10.5px] text-muted-foreground">
                  {t("actions.noArtifacts")}
                </p>
              ) : (
                <div className="space-y-1">
                  {artifacts.map((artifact) => (
                    <div
                      key={artifact.id}
                      className="flex items-center gap-2 rounded-md border border-border bg-background/40 px-2 py-1.5"
                    >
                      <span className="min-w-0 flex-1 truncate font-mono text-[10.5px]">
                        {artifact.name}
                      </span>
                      <span className="shrink-0 text-[9.5px] text-muted-foreground">
                        {formatBytes(artifact.sizeInBytes)}
                      </span>
                      {artifact.expired ? (
                        <span className="shrink-0 rounded bg-muted/60 px-1 text-[9px] text-muted-foreground">
                          {t("actions.expired")}
                        </span>
                      ) : downloading?.key === `artifact:${artifact.id}` ? (
                        <div className="flex shrink-0 items-center gap-1.5">
                          <div className="h-1 w-12 overflow-hidden rounded-full bg-primary/20">
                            <div
                              className="h-full rounded-full bg-primary"
                              style={{ width: `${downloadPercent ?? 0}%` }}
                            />
                          </div>
                          <span className="w-12 text-end text-[9px] text-muted-foreground">
                            {formatBytes(downloading.received)}
                          </span>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-5 px-1 text-[9px]"
                            onClick={() => void api.actionsCancelDownload()}
                          >
                            {t("common.cancel")}
                          </Button>
                        </div>
                      ) : downloaded?.key === `artifact:${artifact.id}` ? (
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-5 gap-1 px-1 text-[9.5px]"
                          onClick={() => void revealItemInDir(downloaded.path)}
                        >
                          <FolderOpen className="size-3" />
                          {t("actions.show")}
                        </Button>
                      ) : (
                        <Button
                          variant="outline"
                          size="sm"
                          className="h-5 gap-1 px-1.5 text-[9.5px]"
                          onClick={() => downloadArtifact(artifact)}
                          disabled={!!downloading}
                        >
                          <Download className="size-2.5" />
                          {t("actions.download")}
                        </Button>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        <DialogFooter>
          <Button variant="ghost" onClick={close}>
            {t("common.close")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function ActionsPanelBase({
  active,
  onOpenSettings,
}: {
  active: boolean;
  onOpenSettings: () => void;
}) {
  const root = useStore((s) => s.state?.summary.root);
  const branches = useStore((s) => s.state?.branches ?? []);
  const pendingActionRun = useStore((s) => s.pendingActionRun);
  const consumeActionRun = useStore((s) => s.consumeActionRun);
  const toast = useStore((s) => s.toast);
  const setActionsActiveCount = useStore((s) => s.setActionsActiveCount);
  const defaultRef = useStore((s) => s.state?.summary.branch ?? "main");
  const { t, locale } = useI18n();
  const tRef = useRef(t);
  tRef.current = t;
  const statusesRef = useRef(new Map<number, string>());
  const [runs, setRuns] = useState<WorkflowRun[]>([]);
  const [totalCount, setTotalCount] = useState(0);
  const [workflows, setWorkflows] = useState<WorkflowSummary[]>([]);
  const [workflowId, setWorkflowId] = useState("all");
  const [eventFilter, setEventFilter] = useState("all");
  const [statusFilter, setStatusFilter] = useState("all");
  const [branchFilter, setBranchFilter] = useState("all");
  const [actorInput, setActorInput] = useState("");
  const [actorFilter, setActorFilter] = useState("");
  const [query, setQuery] = useState("");
  const [dispatchOpen, setDispatchOpen] = useState(false);
  const [page, setPage] = useState(1);
  const [perPage, setPerPage] = useState(20);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [errorKind, setErrorKind] = useState<string | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [updatedAt, setUpdatedAt] = useState<number | null>(null);

  const branchOptions = Array.from(new Set(branches.map((branch) => branch.name))).sort();
  const resetPage = () => setPage(1);
  const applyActor = () => {
    const next = actorInput.trim();
    if (next !== actorFilter) {
      setActorFilter(next);
      resetPage();
    }
  };
  const filtering =
    workflowId !== "all" ||
    eventFilter !== "all" ||
    statusFilter !== "all" ||
    branchFilter !== "all" ||
    actorFilter !== "";

  const loadRuns = useCallback(
    async (silent = false) => {
      if (!root) return;
      if (!silent) setLoading(true);
      try {
        const data = await api.actionsRuns(root, {
          workflowId: workflowId === "all" ? null : Number(workflowId),
          branch: branchFilter === "all" ? null : branchFilter,
          event: eventFilter === "all" ? null : eventFilter,
          status: statusFilter === "all" ? null : statusFilter,
          actor: actorFilter || null,
          page,
          perPage,
        });
        const previous = statusesRef.current;
        for (const run of data.runs) {
          const old = previous.get(run.id);
          if (old && old !== "completed" && run.status === "completed") {
            const success = run.conclusion === "success";
            const failed =
              run.conclusion === "failure" ||
              run.conclusion === "timed_out" ||
              run.conclusion === "startup_failure" ||
              run.conclusion === "action_required";
            const message = tRef.current(
              success
                ? "actions.completedSuccess"
                : failed
                  ? "actions.completedFailure"
                  : "actions.completedOther",
              { name: run.name, number: run.runNumber },
            );
            toast(success ? "success" : failed ? "error" : "info", message);
            void notifyDesktop(tRef.current("actions.notifyTitle"), message);
          }
        }
        statusesRef.current = new Map(data.runs.map((run) => [run.id, run.status]));
        setActionsActiveCount(data.runs.filter((run) => isActive(run.status)).length);
        setRuns(data.runs);
        setTotalCount(data.totalCount);
        setError(null);
        setErrorKind(null);
        setUpdatedAt(Date.now());
      } catch (err) {
        if (!silent) {
          setError(errorText(err));
          setErrorKind(errorCode(err));
        }
      } finally {
        if (!silent) setLoading(false);
      }
    },
    [
      root,
      workflowId,
      branchFilter,
      eventFilter,
      statusFilter,
      actorFilter,
      page,
      perPage,
      setActionsActiveCount,
      toast,
    ],
  );

  useEffect(() => {
    void loadRuns();
  }, [loadRuns]);

  useEffect(() => {
    if (!root) {
      setWorkflows([]);
      return;
    }
    let cancelled = false;
    api
      .actionsWorkflows(root)
      .then((list) => {
        if (!cancelled) setWorkflows(list);
      })
      .catch(() => {
        if (!cancelled) setWorkflows([]);
      });
    return () => {
      cancelled = true;
    };
  }, [root]);

  const hasActive = runs.some((run) => isActive(run.status));
  useEffect(() => {
    if (!root) return;
    const tick = () => {
      if (document.visibilityState === "visible") void loadRuns(true);
    };
    const interval = active
      ? hasActive
        ? 5000
        : 30_000
      : hasActive
        ? 15_000
        : 60_000;
    const timer = window.setInterval(tick, interval);
    return () => window.clearInterval(timer);
  }, [root, active, hasActive, loadRuns]);

  useEffect(() => {
    if (pendingActionRun === null) return;
    setSelected(pendingActionRun);
    consumeActionRun();
  }, [pendingActionRun, consumeActionRun]);

  const totalPages = Math.max(1, Math.ceil(totalCount / perPage));
  useEffect(() => {
    if (page > totalPages) setPage(totalPages);
  }, [page, totalPages]);

  const start = totalCount === 0 ? 0 : (page - 1) * perPage + 1;
  const end = Math.min(page * perPage, totalCount);
  const visibleRuns = query.trim()
    ? runs.filter((run) => {
        const needle = query.trim().toLowerCase();
        return `${run.displayTitle} ${run.name} ${run.headSha} ${run.actor ?? ""}`
          .toLowerCase()
          .includes(needle);
      })
    : runs;

  const runAction = async (
    kind: "cancel" | "rerun" | "rerun-failed",
    run: WorkflowRun,
  ) => {
    if (!root) return;
    const key = `${kind}:${run.id}`;
    setBusy(key);
    try {
      if (kind === "cancel") await api.actionsCancel(root, run.id);
      else if (kind === "rerun") await api.actionsRerun(root, run.id);
      else await api.actionsRerunFailed(root, run.id);
      toast("success", t(kind === "cancel" ? "actions.cancelledToast" : "actions.rerunToast"));
      await loadRuns(true);
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="flex h-full min-h-0 w-full flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-border px-3 py-2">
        <Workflow className="size-3.5 text-primary" />
        <span className="text-[12px] font-semibold">{t("actions.title")}</span>
        <span className="rounded bg-muted/60 px-1.5 py-0.5 text-[9.5px] text-muted-foreground">
          {t("actions.count", { count: totalCount })}
        </span>
        <div className="ms-auto flex flex-wrap items-center gap-1.5">
          <div className="relative w-[180px]">
            <Search className="pointer-events-none absolute start-2 top-1/2 size-3 -translate-y-1/2 text-muted-foreground/60" />
            <Input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("actions.search")}
              className="h-7 ps-7 text-[10.5px]"
            />
          </div>
          <Select
            value={workflowId}
            onValueChange={(value) => {
              setWorkflowId(value);
              resetPage();
            }}
          >
            <SelectTrigger className="h-7 w-[150px] text-[10.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">{t("actions.filter.workflow")}</SelectItem>
              {workflows.map((workflow) => (
                <SelectItem key={workflow.id} value={String(workflow.id)}>
                  {workflow.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Select
            value={eventFilter}
            onValueChange={(value) => {
              setEventFilter(value);
              resetPage();
            }}
          >
            <SelectTrigger className="h-7 w-[125px] text-[10.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">{t("actions.filter.event")}</SelectItem>
              <SelectItem value="push">push</SelectItem>
              <SelectItem value="pull_request">pull_request</SelectItem>
              <SelectItem value="workflow_dispatch">workflow_dispatch</SelectItem>
              <SelectItem value="schedule">schedule</SelectItem>
            </SelectContent>
          </Select>
          <Select
            value={statusFilter}
            onValueChange={(value) => {
              setStatusFilter(value);
              resetPage();
            }}
          >
            <SelectTrigger className="h-7 w-[130px] text-[10.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">{t("actions.filter.all")}</SelectItem>
              <SelectItem value="queued">{t("actions.status.queued")}</SelectItem>
              <SelectItem value="in_progress">{t("actions.status.running")}</SelectItem>
              <SelectItem value="completed">{t("actions.status.completed")}</SelectItem>
              <SelectItem value="success">{t("actions.status.success")}</SelectItem>
              <SelectItem value="failure">{t("actions.status.failure")}</SelectItem>
              <SelectItem value="cancelled">{t("actions.status.cancelled")}</SelectItem>
              <SelectItem value="skipped">{t("actions.status.skipped")}</SelectItem>
            </SelectContent>
          </Select>
          <Select
            value={branchFilter}
            onValueChange={(value) => {
              setBranchFilter(value);
              resetPage();
            }}
          >
            <SelectTrigger className="h-7 w-[135px] text-[10.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">{t("actions.filter.branch")}</SelectItem>
              {branchOptions.map((name) => (
                <SelectItem key={name} value={name}>
                  {name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Input
            value={actorInput}
            onChange={(event) => setActorInput(event.target.value)}
            onBlur={applyActor}
            onKeyDown={(event) => {
              if (event.key === "Enter") applyActor();
            }}
            placeholder={t("actions.filter.actor")}
            spellCheck={false}
            className="h-7 w-[120px] text-[10.5px]"
          />
          <Button
            variant="outline"
            size="sm"
            className="h-7 gap-1.5 px-2 text-[10px]"
            onClick={() => setDispatchOpen(true)}
            disabled={workflows.length === 0}
          >
            <Play className="size-3" />
            {t("actions.runWorkflow")}
          </Button>
          <Tip label={t("actions.refresh")}>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => void loadRuns()}
              disabled={loading}
            >
              <RefreshCw className={cn("size-3.5", loading && "animate-spin")} />
            </Button>
          </Tip>
        </div>
      </div>

      <div className="flex items-center gap-2 px-3 py-1 text-[9.5px] text-muted-foreground/60">
        {updatedAt ? (
          <span>
            {t("actions.updated", {
              time: new Date(updatedAt).toLocaleTimeString(locale),
            })}
          </span>
        ) : null}
        {hasActive ? (
          <span className="inline-flex items-center gap-1 text-primary">
            <span className="size-1.5 animate-pulse rounded-full bg-primary" />
            {t("actions.live")}
          </span>
        ) : null}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        {error ? (
          <div className="rounded-md border border-destructive/25 bg-destructive/10 px-2.5 py-2">
            <p className="text-[11px] text-destructive">{error}</p>
            {errorKind === "githubNoToken" || errorKind === "githubNoRemote" ? (
              <Button
                variant="outline"
                size="sm"
                className="mt-1.5 h-6 px-2 text-[10px]"
                onClick={onOpenSettings}
              >
                {t("actions.connect")}
              </Button>
            ) : null}
          </div>
        ) : loading && runs.length === 0 ? (
          <div className="flex items-center justify-center gap-2 py-10 text-[11px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" />
            {t("common.loading")}
          </div>
        ) : visibleRuns.length === 0 ? (
          <div className="py-10 text-center">
            <Workflow className="mx-auto mb-2 size-6 text-muted-foreground/40" />
            <p className="text-[11.5px] font-medium text-muted-foreground">
              {filtering || query.trim()
                ? t("actions.emptyFilter")
                : t("actions.empty")}
            </p>
            {!filtering && !query.trim() ? (
              <p className="mt-0.5 text-[10px] text-muted-foreground/60">
                {t("actions.emptyHint")}
              </p>
            ) : null}
          </div>
        ) : (
          <div className="space-y-1">
            {visibleRuns.map((run) => (
              <RunRow
                key={run.id}
                run={run}
                busy={
                  busy === `cancel:${run.id}` ||
                  busy === `rerun:${run.id}` ||
                  busy === `rerun-failed:${run.id}`
                }
                onOpen={() => setSelected(run.id)}
                onCancel={() => void runAction("cancel", run)}
                onRerun={() =>
                  void runAction(
                    run.conclusion === "failure" ||
                      run.conclusion === "timed_out" ||
                      run.conclusion === "startup_failure" ||
                      run.conclusion === "action_required"
                      ? "rerun-failed"
                      : "rerun",
                    run,
                  )
                }
              />
            ))}
          </div>
        )}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border px-3 py-2">
        <span className="text-[10px] text-muted-foreground">
          {t("actions.range", { from: start, to: end, total: totalCount })}
        </span>
        <div className="flex items-center gap-1.5">
          <Select
            value={String(perPage)}
            onValueChange={(value) => {
              setPerPage(Number(value));
              resetPage();
            }}
          >
            <SelectTrigger className="h-7 w-[88px] text-[10px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="20">20</SelectItem>
              <SelectItem value="30">30</SelectItem>
              <SelectItem value="50">50</SelectItem>
            </SelectContent>
          </Select>
          <Button
            variant="outline"
            size="sm"
            className="h-7 gap-1 px-2 text-[10px]"
            disabled={page <= 1 || loading}
            onClick={() => setPage((value) => Math.max(1, value - 1))}
          >
            <ChevronLeft className="size-3" />
            {t("actions.prev")}
          </Button>
          <span className="text-[10px] text-muted-foreground">
            {t("actions.page", { page, pages: totalPages })}
          </span>
          <Button
            variant="outline"
            size="sm"
            className="h-7 gap-1 px-2 text-[10px]"
            disabled={page >= totalPages || loading}
            onClick={() => setPage((value) => Math.min(totalPages, value + 1))}
          >
            {t("actions.next")}
            <ChevronRight className="size-3" />
          </Button>
        </div>
      </div>

      <DispatchWorkflowDialog
        open={dispatchOpen}
        workflows={workflows}
        defaultRef={defaultRef}
        onOpenChange={setDispatchOpen}
        onDispatched={() => {
          void loadRuns(true);
          window.setTimeout(() => void loadRuns(true), 2000);
        }}
      />

      <RunDetailsDialog
        runId={selected}
        onClose={() => setSelected(null)}
        onChanged={() => void loadRuns(true)}
      />
    </div>
  );
}

export const ActionsPanel = memo(ActionsPanelBase);
