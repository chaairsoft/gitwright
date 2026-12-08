import { useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  CircleDashed,
  ExternalLink,
  GitPullRequest,
  Loader2,
  MessageSquare,
  Pencil,
  ThumbsUp,
  XCircle,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import type { CheckInfo, PullRequestDetails, ReviewVerdict } from "@/lib/types";
import { cn } from "@/lib/utils";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/input";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

function checkTone(state: string) {
  const s = state.toUpperCase();
  if (s === "SUCCESS" || s === "PASSED" || s === "COMPLETED") return "success" as const;
  if (s === "FAILURE" || s === "ERROR" || s === "TIMED_OUT" || s === "CANCELLED")
    return "destructive" as const;
  if (s === "PENDING" || s === "IN_PROGRESS" || s === "QUEUED" || s === "EXPECTED")
    return "warning" as const;
  return "default" as const;
}

function CheckIcon({ state }: { state: string }) {
  const tone = checkTone(state);
  if (tone === "success") return <CheckCircle2 className="size-3 text-success" />;
  if (tone === "destructive") return <XCircle className="size-3 text-destructive" />;
  return <CircleDashed className="size-3 text-warning" />;
}

function reviewTone(state: string) {
  switch (state) {
    case "APPROVED":
      return "success" as const;
    case "CHANGES_REQUESTED":
      return "destructive" as const;
    default:
      return "default" as const;
  }
}

export function PullRequestDetailsDialog({
  number,
  onClose,
  onChanged,
}: {
  number: number | null;
  onClose: () => void;
  onChanged: () => void;
}) {
  const state = useStore((s) => s.state);
  const gh = useStore((s) => s.gh);
  const toast = useStore((s) => s.toast);
  const ghReady = Boolean(gh?.authenticated);
  const { t } = useI18n();

  const [details, setDetails] = useState<PullRequestDetails | null>(null);
  const [loading, setLoading] = useState(false);
  const [action, setAction] = useState<string | null>(null);
  const [body, setBody] = useState("");
  const [editing, setEditing] = useState(false);
  const [editTitle, setEditTitle] = useState("");
  const [editBody, setEditBody] = useState("");

  const repo = state?.summary.root;

  const load = async () => {
    if (!repo || !number) return;
    setLoading(true);
    try {
      const d = await api.pullRequestDetails(repo, number);
      setDetails(d);
      setEditTitle(d.title);
      setEditBody(d.body);
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!number) {
      setDetails(null);
      setBody("");
      setEditing(false);
      return;
    }
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [number, repo]);

  const run = async (label: string, fn: () => Promise<void>) => {
    setAction(label);
    try {
      await fn();
      await load();
      onChanged();
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setAction(null);
    }
  };

  const submitReview = (verdict: ReviewVerdict) => {
    if (!repo || !number) return;
    if (verdict !== "approve" && !body.trim()) {
      toast("info", t("prd.needComment"));
      return;
    }
    void run("Submitting review…", async () => {
      await api.reviewPullRequest(repo, number, verdict, body.trim());
      setBody("");
      toast("success", t("prd.reviewSubmitted"));
    });
  };

  const saveEdit = () => {
    if (!repo || !number) return;
    void run("Saving…", async () => {
      await api.editPullRequest(repo, number, editTitle.trim() || null, editBody);
      setEditing(false);
      toast("success", t("prd.updated"));
    });
  };

  const open = details?.state.toLowerCase() === "open";

  return (
    <Dialog open={number !== null} onOpenChange={(v) => !v && onClose()}>
      <DialogContent className="max-w-2xl max-h-[85vh] overflow-y-auto">
        {loading && !details ? (
          <div className="flex h-40 items-center justify-center">
            <Loader2 className="size-5 animate-spin text-muted-foreground" />
          </div>
        ) : !details ? (
          <div className="flex h-40 items-center justify-center text-xs text-muted-foreground">
            {t("prd.loadFailed")}
          </div>
        ) : (
          <>
            <DialogHeader>
              <DialogTitle className="flex items-start gap-2 pe-6">
                <GitPullRequest className="mt-0.5 size-4 shrink-0 text-primary" />
                <span className="min-w-0">
                  <span className="me-1.5 font-mono text-[11px] text-muted-foreground">
                    #{details.number}
                  </span>
                  {details.title}
                </span>
                <Badge variant={open ? "success" : "primary"} className="ms-auto shrink-0">
                  {details.state.toLowerCase() === "merged"
                    ? t("pulls.state.merged")
                    : details.state.toLowerCase() === "closed"
                      ? t("pulls.state.closed")
                      : t("pulls.state.open")}
                </Badge>
                {details.draft ? <Badge className="shrink-0">{t("pulls.draft")}</Badge> : null}
              </DialogTitle>
              <DialogDescription className="flex flex-wrap items-center gap-1.5 pt-1">
                <span className="rounded bg-muted/60 px-1 font-mono text-[10px]">
                  {details.head}
                </span>
                <span>→</span>
                <span className="rounded bg-muted/60 px-1 font-mono text-[10px]">
                  {details.base}
                </span>
                <span>· {details.author}</span>
                <span>
                  ·{" "}
                  <span className="text-add">+{details.additions}</span>{" "}
                  <span className="text-del">-{details.deletions}</span> in{" "}
                  {details.changedFiles} file(s)
                </span>
                <button
                  className="ms-auto flex items-center gap-1 text-primary hover:underline"
                  onClick={() => openUrl(details.url).catch(() => undefined)}
                >
                  <ExternalLink className="size-3" />
                  GitHub
                </button>
              </DialogDescription>
            </DialogHeader>

            {editing ? (
              <div className="space-y-2 rounded-md border border-border bg-background/40 p-2">
                <input
                  value={editTitle}
                  onChange={(e) => setEditTitle(e.target.value)}
                  className="w-full rounded border border-input bg-background/60 px-2 py-1 text-[12px] focus:outline-hidden"
                />
                <Textarea
                  dir="auto"
                  value={editBody}
                  onChange={(e) => setEditBody(e.target.value)}
                  rows={6}
                  className="font-sans text-[11.5px]"
                />
                <div className="flex justify-end gap-1.5">
                  <Button variant="ghost" size="sm" onClick={() => setEditing(false)}>
                    {t("common.cancel")}
                  </Button>
                  <Button size="sm" onClick={saveEdit} disabled={!!action || !ghReady}>
                    {t("common.save")}
                  </Button>
                </div>
              </div>
            ) : (
              <div dir="auto" className="max-h-48 overflow-y-auto whitespace-pre-wrap rounded-md border border-border bg-background/40 p-2.5 text-[11.5px] leading-relaxed text-foreground/85">
                {details.body.trim() || (
                  <span className="text-muted-foreground">No description.</span>
                )}
              </div>
            )}

            {details.checks.length > 0 ? (
              <section>
                <h3 className="mb-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                  {t("prd.checks")}
                </h3>
                <div className="grid grid-cols-2 gap-1">
                  {details.checks.map((c: CheckInfo, i) => (
                    <div
                      key={`${c.name}-${i}`}
                      className="flex items-center gap-1.5 rounded border border-border bg-card/40 px-2 py-1"
                    >
                      <CheckIcon state={c.state} />
                      <span className="min-w-0 flex-1 truncate text-[10.5px] text-foreground/85">
                        {c.name}
                      </span>
                      <Badge variant={checkTone(c.state)}>{c.state.toLowerCase()}</Badge>
                    </div>
                  ))}
                </div>
              </section>
            ) : null}

            <div className="grid grid-cols-2 gap-3">
              <section>
                <h3 className="mb-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                  {t("prd.reviews")}
                </h3>
                {details.reviews.length === 0 ? (
                  <p className="text-[10.5px] text-muted-foreground">{t("prd.noReviews")}</p>
                ) : (
                  <div className="space-y-1">
                    {details.reviews.slice(-6).map((r, i) => (
                      <div
                        key={`${r.author}-${i}`}
                        className="flex items-center gap-1.5 text-[10.5px]"
                      >
                        <span className="truncate text-foreground/85">{r.author || "ghost"}</span>
                        <Badge variant={reviewTone(r.state)}>
                          {r.state.toLowerCase().replace("_", " ")}
                        </Badge>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              <section>
                <h3 className="mb-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                  {t("prd.files")}
                </h3>
                <div className="max-h-24 overflow-y-auto space-y-0.5">
                  {details.files.slice(0, 30).map((f) => (
                    <div key={f.path} className="flex items-center gap-1.5 font-mono text-[10px]">
                      <span className="min-w-0 flex-1 truncate text-muted-foreground">
                        {f.path}
                      </span>
                      <span className="text-add">+{f.additions}</span>
                      <span className="text-del">-{f.deletions}</span>
                    </div>
                  ))}
                </div>
              </section>
            </div>

            {open ? (
              <section className="rounded-md border border-border bg-card/40 p-2">
                <h3 className="mb-1.5 flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                  <MessageSquare className="size-3" />
                  {t("prd.yourReview")}
                </h3>
                <Textarea
                  dir="auto"
                  value={body}
                  onChange={(e) => setBody(e.target.value)}
                  rows={2}
                  placeholder={t("prd.reviewPlaceholder")}
                  className="text-[11.5px]"
                />
                <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                  <Button
                    size="xs"
                    variant="outline"
                    className="gap-1"
                    disabled={!!action || !ghReady}
                    onClick={() => submitReview("approve")}
                  >
                    <ThumbsUp className="size-3" />
                    {t("prd.approve")}
                  </Button>
                  <Button
                    size="xs"
                    variant="outline"
                    className="gap-1 text-destructive"
                    disabled={!!action || !body.trim() || !ghReady}
                    onClick={() => submitReview("requestChanges")}
                  >
                    <AlertTriangle className="size-3" />
                    {t("prd.requestChanges")}
                  </Button>
                  <Button
                    size="xs"
                    variant="ghost"
                    className="gap-1"
                    disabled={!!action || !body.trim() || !ghReady}
                    onClick={() => submitReview("comment")}
                  >
                    <MessageSquare className="size-3" />
                    {t("prd.comment")}
                  </Button>
                  {action ? (
                    <span className="ms-auto flex items-center gap-1 text-[10px] text-muted-foreground">
                      <Loader2 className="size-3 animate-spin" />
                      {action}
                    </span>
                  ) : null}
                </div>
              </section>
            ) : null}

            {!ghReady ? (
              <p className="text-[9.5px] leading-relaxed text-muted-foreground/70">
                {t("prd.actionsNeedGh")}
              </p>
            ) : null}

            <DialogFooter className="flex-wrap">
              <Button
                variant="ghost"
                size="sm"
                className="me-auto gap-1"
                disabled={!ghReady}
                onClick={() => setEditing((v) => !v)}
              >
                <Pencil className="size-3" />
                {editing ? t("prd.closeEditor") : t("prd.edit")}
              </Button>
              {open ? (
                <>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={!!action || !ghReady}
                    onClick={() =>
                      repo &&
                      number &&
                      run(details.draft ? "Marking ready…" : "Converting to draft…", async () => {
                        await api.setPullRequestDraft(repo, number, !details.draft);
                      })
                    }
                  >
                    {details.draft ? t("prd.markReady") : t("prd.toDraft")}
                  </Button>
                  <Button
                    variant="destructive"
                    size="sm"
                    disabled={!!action || !ghReady}
                    onClick={() =>
                      repo &&
                      number &&
                      run("Closing…", async () => {
                        await api.setPullRequestState(repo, number, "close");
                        toast("success", t("prd.closed"));
                      })
                    }
                  >
                    {t("prd.close")}
                  </Button>
                </>
              ) : (
                <Button
                  size="sm"
                  disabled={!!action || !ghReady}
                  onClick={() =>
                    repo &&
                    number &&
                    run("Reopening…", async () => {
                      await api.setPullRequestState(repo, number, "reopen");
                      toast("success", t("prd.reopened"));
                    })
                  }
                >
                  {t("prd.reopen")}
                </Button>
              )}
            </DialogFooter>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}
