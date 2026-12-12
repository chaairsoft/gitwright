import { useEffect, useState, memo } from "react";
import {
  ArrowRight,
  CheckCircle2,
  CloudUpload,
  FileText,
  GitCompare,
  History,
  Loader2,
  Plus,
  Rocket,
  RotateCcw,
  Tag,
  Trash2,
  Undo2,
  Wifi,
  XCircle,
} from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import type {
  CompareResult,
  ReflogEntry,
  ReleaseSummary,
  RemoteInfo,
  TagInfo,
  WorkflowRun,
} from "@/lib/types";
import { cn, timeAgo } from "@/lib/utils";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ReleaseDetailsDialog } from "@/components/ReleaseDetailsDialog";
import { PrepareReleaseDialog } from "@/components/PrepareReleaseDialog";
import { PublishReleaseDialog } from "@/components/PublishReleaseDialog";
import { ReleaseDialog } from "@/components/ReleaseDialog";
import { Tip } from "@/components/ui/tooltip";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

type Section = "tags" | "reflog" | "remotes" | "compare";

const SECTIONS: { key: Section; label: MessageKey }[] = [
  { key: "tags", label: "repo.tags" },
  { key: "reflog", label: "repo.reflog" },
  { key: "remotes", label: "repo.remotes" },
  { key: "compare", label: "repo.compare" },
];

function Empty({ children }: { children: React.ReactNode }) {
  return (
    <p className="px-2 py-6 text-center text-[11px] text-muted-foreground">{children}</p>
  );
}

function RepoPanelBase() {
  const state = useStore((s) => s.state);
  const refresh = useStore((s) => s.refresh);
  const undoLastCommit = useStore((s) => s.undoLastCommit);
  const pushTag = useStore((s) => s.pushTag);
  const openActionRun = useStore((s) => s.openActionRun);
  const toast = useStore((s) => s.toast);
  const { t, locale } = useI18n();

  const [section, setSection] = useState<Section>("tags");
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState<string | null>(null);

  const [tags, setTags] = useState<TagInfo[]>([]);
  const [releases, setReleases] = useState<ReleaseSummary[]>([]);
  const [runs, setRuns] = useState<WorkflowRun[]>([]);
  const [reflog, setReflog] = useState<ReflogEntry[]>([]);
  const [remotes, setRemotes] = useState<RemoteInfo[]>([]);
  const [compare, setCompare] = useState<CompareResult | null>(null);

  const [tagName, setTagName] = useState("");
  const [tagMessage, setTagMessage] = useState("");
  const [tagTarget, setTagTarget] = useState("");
  const [deleteTag, setDeleteTag] = useState<TagInfo | null>(null);
  const [releaseTag, setReleaseTag] = useState<string | null>(null);
  const [publishTag, setPublishTag] = useState<string | null>(null);
  const [releaseOpen, setReleaseOpen] = useState(false);
  const [prepareOpen, setPrepareOpen] = useState(false);

  const [remoteName, setRemoteName] = useState("");
  const [remoteUrl, setRemoteUrl] = useState("");
  const [remoteEdits, setRemoteEdits] = useState<Record<string, string>>({});
  const [removeRemote, setRemoveRemote] = useState<RemoteInfo | null>(null);

  const [undoOpen, setUndoOpen] = useState(false);
  const [branchEntry, setBranchEntry] = useState<ReflogEntry | null>(null);
  const [newBranch, setNewBranch] = useState("");

  const [base, setBase] = useState("main");
  const [head, setHead] = useState("");
  const [comparing, setComparing] = useState(false);

  const root = state?.summary.root;
  const branches = state?.branches ?? [];
  const releaseByTag = new Map(releases.map((release) => [release.tagName, release]));
  const reloadReleases = () => {
    if (!root) return;
    void api
      .listReleases(root)
      .then(setReleases)
      .catch(() => undefined);
  };
  const workflowForTag = (tag: TagInfo): WorkflowRun | undefined => {
    const candidates = runs.filter(
      (run) => run.headSha === tag.commitOid && run.event === "push",
    );
    if (candidates.length === 0) return undefined;
    const byBranch = candidates.find((run) => run.headBranch === tag.name);
    if (byBranch) return byBranch;
    const byRelease = candidates.find(
      (run) =>
        run.path.toLowerCase().includes("release") ||
        run.name.toLowerCase().includes("release"),
    );
    return byRelease ?? candidates[0];
  };
  const activeWorkflow = tags.some((tag) => {
    const release = releaseByTag.get(tag.name);
    if (release && !release.draft) return false;
    const run = workflowForTag(tag);
    return run !== undefined && run.status !== "completed";
  });
  useEffect(() => {
    if (section !== "tags" || !root || !activeWorkflow) return;
    const timer = window.setInterval(() => {
      void api
        .actionsRuns(root, { perPage: 50 })
        .then((page) => setRuns(page.runs))
        .catch(() => undefined);
      void api
        .listReleases(root)
        .then(setReleases)
        .catch(() => undefined);
    }, 10000);
    return () => window.clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [section, root, activeWorkflow]);

  const run = async (label: string, fn: () => Promise<void>) => {
    setBusy(label);
    try {
      await fn();
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setBusy(null);
    }
  };

  useEffect(() => {
    if (!root) return;
    if (section === "tags") {
      void run("Loading tags…", async () => {
        setTags(await api.listTags(root));
        try {
          setReleases(await api.listReleases(root));
        } catch {
          setReleases([]);
        }
        try {
          setRuns((await api.actionsRuns(root, { perPage: 50 })).runs);
        } catch {
          setRuns([]);
        }
      });
    } else if (section === "reflog") {
      void run("Loading reflog…", async () => setReflog(await api.reflog(root)));
    } else if (section === "remotes") {
      void run("Loading remotes…", async () => {
        const list = await api.listRemotes(root);
        setRemotes(list);
        setRemoteEdits(Object.fromEntries(list.map((r) => [r.name, r.url])));
      });
    } else if (section === "compare") {
      const current = state?.summary.branch ?? "main";
      const baseBranch = branches.find((b) => b.name === "main")?.name ?? "main";
      setHead(current);
      setBase(baseBranch);
      void doCompare(baseBranch, current);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [section, root, tick]);

  const doCompare = async (b: string, h: string) => {
    if (!root || !b || !h) return;
    setComparing(true);
    try {
      setCompare(await api.compareBranches(root, b, h));
    } catch (err) {
      toast("error", errorText(err));
      setCompare(null);
    } finally {
      setComparing(false);
    }
  };

  if (!state) return null;

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex items-center gap-2 border-b border-border px-3 py-2">
        <div className="flex items-center rounded-md bg-muted/60 p-0.5">
          {SECTIONS.map((s) => (
            <button
              key={s.key}
              onClick={() => setSection(s.key)}
              className={cn(
                "rounded px-2 py-1 text-[11px] font-medium transition-colors",
                section === s.key
                  ? "bg-card text-foreground shadow-xs"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {t(s.label)}
            </button>
          ))}
        </div>
        {busy ? <Loader2 className="size-3 animate-spin text-muted-foreground" /> : null}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        {section === "tags" ? (
          <div className="space-y-2">
            <div className="flex items-end gap-1.5">
              <div className="flex-1">
                <Input
                  value={tagName}
                  onChange={(e) => setTagName(e.target.value)}
                  placeholder={t("repo.tagName")}
                  className="h-7 font-mono text-[11.5px]"
                  spellCheck={false}
                />
              </div>
              <div className="flex-[1.4]">
                <Input
                  value={tagMessage}
                  onChange={(e) => setTagMessage(e.target.value)}
                  placeholder={t("repo.tagMessage")}
                  className="h-7 text-[11.5px]"
                />
              </div>
              <div className="w-28">
                <Input
                  value={tagTarget}
                  onChange={(e) => setTagTarget(e.target.value)}
                  placeholder={t("repo.tagTarget")}
                  className="h-7 font-mono text-[11.5px]"
                  spellCheck={false}
                />
              </div>
              <Button
                size="sm"
                className="h-7 gap-1"
                disabled={!tagName.trim() || !!busy}
                onClick={() =>
                  run("Creating tag…", async () => {
                    await api.createTag(
                      state.summary.root,
                      tagName.trim(),
                      tagMessage.trim() || null,
                      tagTarget.trim() || null,
                    );
                    setTagName("");
                    setTagMessage("");
                    setTagTarget("");
                    setTags(await api.listTags(state.summary.root));
                    await refresh();
                    toast("success", t("toast.tagCreated"));
                  })
                }
              >
                <Plus className="size-3" />
                {t("common.add")}
              </Button>
            </div>

            <div className="flex flex-wrap justify-end gap-1.5">
              <Button
                variant="outline"
                size="sm"
                className="h-7 gap-1.5"
                onClick={() => setPrepareOpen(true)}
                disabled={!!busy}
              >
                <FileText className="size-3" />
                {t("repo.prepareRelease")}
              </Button>
              <Button
                variant="outline"
                size="sm"
                className="h-7 gap-1.5"
                onClick={() => setReleaseOpen(true)}
                disabled={!!busy}
              >
                <Rocket className="size-3" />
                {t("release.title")}
              </Button>
            </div>

            {tags.length === 0 ? (
              <Empty>{t("repo.noTags")}</Empty>
            ) : (
              <div className="space-y-1">
                {tags.map((tag) => {
                  const release = releaseByTag.get(tag.name);
                  const workflow = workflowForTag(tag);
                  const workflowReady =
                    workflow === undefined || workflow.conclusion === "success";
                  return (
                  <div
                    key={tag.name}
                    className="group flex flex-wrap items-center gap-2 rounded-md border border-border bg-card/40 px-2 py-1.5"
                  >
                    <Tag className="size-3 shrink-0 text-primary/80" />
                    <span className="font-mono text-[11.5px] text-foreground/90">{tag.name}</span>
                    <span className="shrink-0 rounded bg-muted/60 px-1 font-mono text-[9.5px] text-muted-foreground">
                      {tag.shortOid}
                    </span>
                    <span className="min-w-0 flex-1 truncate text-[10.5px] text-muted-foreground">
                      {tag.subject}
                    </span>
                    {release?.draft && workflowReady ? (
                      <Button
                        variant="outline"
                        size="sm"
                        className="h-5 shrink-0 gap-1 px-1.5 text-[9.5px]"
                        onClick={() => setPublishTag(tag.name)}
                        disabled={!!busy}
                      >
                        <Rocket className="size-2.5" />
                        {t("repo.releasePublish")}
                      </Button>
                    ) : null}
                    {workflow && (!release || release.draft) ? (
                      <button
                        type="button"
                        onClick={() => openActionRun(workflow.id)}
                        title={workflow.name}
                        className={cn(
                          "inline-flex shrink-0 items-center gap-1 rounded border px-1 py-0.5 text-[9px] font-medium transition-colors",
                          workflow.status !== "completed"
                            ? "border-primary/25 bg-primary/10 text-primary hover:bg-primary/15"
                            : workflow.conclusion === "success"
                              ? "border-success/25 bg-success/10 text-success hover:bg-success/15"
                              : workflow.conclusion === "cancelled"
                                ? "border-border bg-muted/50 text-muted-foreground hover:bg-muted"
                                : "border-destructive/25 bg-destructive/10 text-destructive hover:bg-destructive/15",
                        )}
                      >
                        {workflow.status !== "completed" ? (
                          <Loader2 className="size-2.5 animate-spin" />
                        ) : workflow.conclusion === "success" ? (
                          <CheckCircle2 className="size-2.5" />
                        ) : (
                          <XCircle className="size-2.5" />
                        )}
                        {workflow.status !== "completed"
                          ? t("repo.workflowRunning")
                          : workflow.conclusion === "success"
                            ? t("repo.workflowDone")
                            : workflow.conclusion === "cancelled"
                              ? t("repo.workflowCancelled")
                              : t("repo.workflowFailed")}
                      </button>
                    ) : null}
                    {release ? (
                      <span
                        className={cn(
                          "shrink-0 rounded px-1 text-[9px] font-medium",
                          release.draft
                            ? "bg-warning/10 text-warning"
                            : "bg-primary/10 text-primary",
                        )}
                      >
                        {release.draft
                          ? t("repo.releaseDraft")
                          : t("repo.releasePublishedBadge")}
                      </span>
                    ) : null}
                    {release?.prerelease ? (
                      <span className="shrink-0 rounded bg-muted/60 px-1 text-[9px] font-medium text-muted-foreground">
                        {t("repo.releasePrerelease")}
                      </span>
                    ) : null}
                    {tag.onRemote === true ? (
                      <span className="shrink-0 rounded bg-success/10 px-1 text-[9px] font-medium text-success">
                        {t("repo.tagOnRemote")}
                      </span>
                    ) : (
                      <Tip
                        label={
                          tag.onRemote === null
                            ? t("repo.pushTagUnknown", { name: tag.name })
                            : t("repo.pushTag", { name: tag.name })
                        }
                      >
                        <button
                          className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
                          onClick={() => void pushTag(tag.name)}
                          disabled={!!busy}
                        >
                          <CloudUpload className="size-3" />
                        </button>
                      </Tip>
                    )}
                    <Tip label={t("repo.releaseDetails")}>
                      <button
                        className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
                        onClick={() => setReleaseTag(tag.name)}
                      >
                        <FileText className="size-3" />
                      </button>
                    </Tip>
                    <Tip label={t("repo.deleteTag")}>
                      <button
                        className="rounded p-1 text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
                        onClick={() => setDeleteTag(tag)}
                      >
                        <Trash2 className="size-3" />
                      </button>
                    </Tip>
                  </div>
                  );
                })}
              </div>
            )}
          </div>
        ) : null}

        {section === "reflog" ? (
          <div className="space-y-2">
            <div className="flex items-center gap-2">
              <p className="text-[10.5px] text-muted-foreground">
                {t("repo.reflogHint")}
              </p>
              <Button
                variant="outline"
                size="xs"
                className="ms-auto gap-1"
                onClick={() => setUndoOpen(true)}
                disabled={!!busy || !state.summary.hasCommits}
              >
                <Undo2 className="size-3" />
                {t("repo.undo")}
              </Button>
            </div>

            {reflog.length === 0 ? (
              <Empty>{t("repo.noReflog")}</Empty>
            ) : (
              <div className="space-y-1">
                {reflog.map((entry) => (
                  <div
                    key={entry.selector}
                    className="group flex items-center gap-2 rounded-md border border-border bg-card/40 px-2 py-1.5"
                  >
                    <span className="w-16 shrink-0 font-mono text-[9.5px] text-muted-foreground/60">
                      {entry.selector}
                    </span>
                    <span className="shrink-0 rounded bg-muted/60 px-1 font-mono text-[9.5px] text-muted-foreground">
                      {entry.shortOid}
                    </span>
                    <span className="min-w-0 flex-1 truncate text-[11px] text-foreground/85">
                      <span className="text-muted-foreground">{entry.action}</span>
                      {entry.subject ? `: ${entry.subject}` : ""}
                    </span>
                    <Tip label={t("repo.branchFrom")}>
                      <button
                        className="shrink-0 rounded p-1 text-muted-foreground opacity-0 hover:bg-accent hover:text-foreground group-hover:opacity-100"
                        onClick={() => {
                          setBranchEntry(entry);
                          setNewBranch("");
                        }}
                      >
                        <GitCompare className="size-3" />
                      </button>
                    </Tip>
                  </div>
                ))}
              </div>
            )}
          </div>
        ) : null}

        {section === "remotes" ? (
          <div className="space-y-2">
            {remotes.length === 0 ? <Empty>No remotes configured.</Empty> : null}
            {remotes.map((remote) => (
              <div
                key={remote.name}
                className="flex items-center gap-1.5 rounded-md border border-border bg-card/40 px-2 py-1.5"
              >
                <Wifi className="size-3 shrink-0 text-muted-foreground" />
                <span className="w-20 shrink-0 truncate font-mono text-[11px] text-foreground/90">
                  {remote.name}
                </span>
                <Input
                  value={remoteEdits[remote.name] ?? remote.url}
                  onChange={(e) =>
                    setRemoteEdits((prev) => ({ ...prev, [remote.name]: e.target.value }))
                  }
                  className="h-6 flex-1 font-mono text-[10.5px]"
                  spellCheck={false}
                />
                <Button
                  size="xs"
                  variant="secondary"
                  className="h-6"
                  disabled={
                    !!busy ||
                    (remoteEdits[remote.name] ?? remote.url).trim() === remote.url ||
                    !(remoteEdits[remote.name] ?? "").trim()
                  }
                  onClick={() =>
                    run("Updating remote…", async () => {
                      await api.remoteSetUrl(
                        state.summary.root,
                        remote.name,
                        (remoteEdits[remote.name] ?? "").trim(),
                      );
                      const list = await api.listRemotes(state.summary.root);
                      setRemotes(list);
                      setRemoteEdits(Object.fromEntries(list.map((r) => [r.name, r.url])));
                      await refresh();
                    })
                  }
                >
                  {t("common.save")}
                </Button>
                <Tip label={t("repo.removeRemote")}>
                  <button
                    className="rounded p-1 text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
                    onClick={() => setRemoveRemote(remote)}
                  >
                    <Trash2 className="size-3" />
                  </button>
                </Tip>
              </div>
            ))}

            <div className="flex items-center gap-1.5 rounded-md border border-dashed border-border px-2 py-1.5">
              <Input
                value={remoteName}
                onChange={(e) => setRemoteName(e.target.value)}
                placeholder="origin"
                className="h-6 w-24 font-mono text-[10.5px]"
                spellCheck={false}
              />
              <Input
                value={remoteUrl}
                onChange={(e) => setRemoteUrl(e.target.value)}
                placeholder={t("repo.placeholder.remote")}
                className="h-6 flex-1 font-mono text-[10.5px]"
                spellCheck={false}
              />
              <Button
                size="xs"
                className="h-6 gap-1"
                disabled={!remoteName.trim() || !remoteUrl.trim() || !!busy}
                onClick={() =>
                  run("Adding remote…", async () => {
                    await api.remoteAdd(
                      state.summary.root,
                      remoteName.trim(),
                      remoteUrl.trim(),
                    );
                    setRemoteName("");
                    setRemoteUrl("");
                    const list = await api.listRemotes(state.summary.root);
                    setRemotes(list);
                    setRemoteEdits(Object.fromEntries(list.map((r) => [r.name, r.url])));
                    await refresh();
                    toast("success", t("toast.remoteAdded"));
                  })
                }
              >
                <Plus className="size-3" />
                {t("common.add")}
              </Button>
            </div>
            <p className="px-1 text-[10px] leading-relaxed text-muted-foreground/60">
              {t("repo.urlNote")}
            </p>
          </div>
        ) : null}

        {section === "compare" ? (
          <div className="space-y-2">
            <div className="flex items-center gap-1.5">
              <Input
                value={base}
                onChange={(e) => setBase(e.target.value)}
                list="compare-branches"
                className="h-7 w-32 font-mono text-[11.5px]"
                spellCheck={false}
              />
              <ArrowRight className="size-3 shrink-0 text-muted-foreground rtl:rotate-180" />
              <Input
                value={head}
                onChange={(e) => setHead(e.target.value)}
                list="compare-branches"
                className="h-7 w-32 font-mono text-[11.5px]"
                spellCheck={false}
              />
              <Button
                size="sm"
                className="h-7 gap-1"
                onClick={() => doCompare(base.trim(), head.trim())}
                disabled={comparing || !base.trim() || !head.trim()}
              >
                {comparing ? (
                  <Loader2 className="size-3 animate-spin" />
                ) : (
                  <GitCompare className="size-3" />
                )}
                {t("repo.compare")}
              </Button>
              <datalist id="compare-branches">
                {branches.map((b) => (
                  <option key={b.name} value={b.name} />
                ))}
              </datalist>
            </div>

            {compare ? (
              <div className="space-y-2">
                <div className="flex items-center gap-2 rounded-md border border-border bg-card/40 px-2 py-1.5 text-[10.5px]">
                  <Badge variant="primary">{t("repo.ahead", { count: compare.ahead })}</Badge>
                  <Badge>{t("repo.behind", { count: compare.behind })}</Badge>
                  <span className="text-muted-foreground">
                    {t("repo.summary", {
                      commits: compare.commits.length,
                      files: compare.files.length,
                    })}
                  </span>
                  <span className="ms-auto font-mono text-[10.5px]">
                    <span className="text-add">+{compare.additions}</span>{" "}
                    <span className="text-del">-{compare.deletions}</span>
                  </span>
                </div>

                {compare.commits.length === 0 ? (
                  <Empty>
                    {t("repo.compareNone", { head: compare.head, base: compare.base })}
                  </Empty>
                ) : (
                  <div className="space-y-0.5">
                    {compare.commits.map((c) => (
                      <div key={c.id} className="flex items-center gap-2 px-1 py-1 text-[11px]">
                        <span className="shrink-0 rounded border border-border px-1 font-mono text-[9.5px] text-muted-foreground">
                          {c.shortId}
                        </span>
                        <span className="min-w-0 flex-1 truncate text-foreground/85">
                          {c.summary}
                        </span>
                        <span className="shrink-0 text-[10px] text-muted-foreground/60">
                          {c.author} · {timeAgo(c.time, locale)}
                        </span>
                      </div>
                    ))}
                  </div>
                )}

                {compare.files.length > 0 ? (
                  <div className="rounded-md border border-border bg-background/40 p-1.5">
                    {compare.files.slice(0, 40).map((f) => (
                      <div key={f.path} className="flex items-center gap-2 px-1 font-mono text-[10px]">
                        <span className="min-w-0 flex-1 truncate text-muted-foreground">
                          {f.path}
                        </span>
                        <span className="text-add">+{f.additions}</span>
                        <span className="text-del">-{f.deletions}</span>
                      </div>
                    ))}
                  </div>
                ) : null}
              </div>
            ) : (
              <Empty>{t("repo.compareEmpty")}</Empty>
            )}
          </div>
        ) : null}
      </div>

      {/* delete tag */}
      <Dialog open={!!deleteTag} onOpenChange={(v) => !v && setDeleteTag(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              {t("repo.deleteTag")}
            </DialogTitle>
            <DialogDescription>
              {t("repo.deleteTagBody", { name: deleteTag?.name ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setDeleteTag(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={!!busy}
              onClick={async () => {
                if (!deleteTag) return;
                const name = deleteTag.name;
                setDeleteTag(null);
                await run("Deleting tag…", async () => {
                  await api.deleteTag(state.summary.root, name, true);
                  setTags(await api.listTags(state.summary.root));
                  await refresh();
                });
              }}
            >
              {t("common.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* remove remote */}
      <Dialog open={!!removeRemote} onOpenChange={(v) => !v && setRemoveRemote(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              {t("repo.removeRemoteTitle")}
            </DialogTitle>
            <DialogDescription>
              {t("repo.removeRemoteBody", { name: removeRemote?.name ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setRemoveRemote(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={!!busy}
              onClick={async () => {
                if (!removeRemote) return;
                const name = removeRemote.name;
                setRemoveRemote(null);
                await run("Removing remote…", async () => {
                  await api.remoteRemove(state.summary.root, name);
                  const list = await api.listRemotes(state.summary.root);
                  setRemotes(list);
                  setRemoteEdits(Object.fromEntries(list.map((r) => [r.name, r.url])));
                  await refresh();
                });
              }}
            >
              {t("repo.remove")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* undo last commit */}
      <Dialog open={undoOpen} onOpenChange={setUndoOpen}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <Undo2 className="size-4 text-warning" />
              {t("repo.undoTitle")}
            </DialogTitle>
            <DialogDescription>
              {t("repo.undoBody")}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setUndoOpen(false)}>
              {t("common.cancel")}
            </Button>
            <Button
              disabled={!!busy}
              onClick={async () => {
                setUndoOpen(false);
                const ok = await undoLastCommit();
                if (ok && root) setReflog(await api.reflog(root));
              }}
            >
              {t("repo.undoConfirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* branch from reflog entry */}
      <Dialog
        open={!!branchEntry}
        onOpenChange={(v) => {
          if (!v) setBranchEntry(null);
        }}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <History className="size-4 text-primary" />
              {t("repo.branchFromTitle", { selector: branchEntry?.selector ?? "" })}
            </DialogTitle>
            <DialogDescription>
              {t("repo.branchFromBody", { oid: branchEntry?.shortOid ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <Input
            autoFocus
            value={newBranch}
            onChange={(e) => setNewBranch(e.target.value)}
            placeholder={t("repo.placeholder.branch")}
            className="font-mono"
          />
          <DialogFooter>
            <Button variant="ghost" onClick={() => setBranchEntry(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              disabled={!newBranch.trim() || !!busy}
              onClick={async () => {
                if (!branchEntry) return;
                const entry = branchEntry;
                setBranchEntry(null);
                await run("Creating branch…", async () => {
                  await api.branchFrom(root!, newBranch.trim(), entry.oid);
                  await refresh();
                  toast("success", t("toast.branchSwitched", { name: newBranch.trim() }));
                });
              }}
            >
              {t("repo.createSwitch")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <PrepareReleaseDialog open={prepareOpen} onOpenChange={setPrepareOpen} />

      <ReleaseDialog
        open={releaseOpen}
        initialTag={tagName.trim()}
        onOpenChange={setReleaseOpen}
      />

      <ReleaseDetailsDialog
        open={releaseTag !== null}
        tag={releaseTag ?? ""}
        onPublished={reloadReleases}
        onOpenChange={(open) => {
          if (!open) setReleaseTag(null);
        }}
      />

      <PublishReleaseDialog
        open={publishTag !== null}
        tag={publishTag ?? ""}
        onPublished={reloadReleases}
        onOpenChange={(open) => {
          if (!open) setPublishTag(null);
        }}
      />

      <div className="flex items-center gap-1.5 border-t border-border px-3 py-1.5">
        <Tip label="Reload this section">
          <Button
            variant="ghost"
            size="icon-sm"
            onClick={() => setSection((s) => s)}
            disabled={!!busy}
          >
            <RotateCcw className="size-3" />
          </Button>
        </Tip>
        <span className="text-[10px] text-muted-foreground/60">
          {t("repo.localNote")}
        </span>
      </div>
    </div>
  );
}

export const RepoPanel = memo(RepoPanelBase);
