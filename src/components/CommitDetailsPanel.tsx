import { useMemo } from "react";
import {
  Check,
  ChevronDown,
  Copy,
  ExternalLink,
  FileDiff,
  GitCommitHorizontal,
  Loader2,
  Mail,
  X,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { cn, repoWebUrl, timeAgo } from "@/lib/utils";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tip } from "@/components/ui/tooltip";
import { DiffRow, HunkRows, parsePatch } from "@/components/diff-shared";
import { DiffToolbar } from "@/components/DiffToolbar";
import { usePrefs } from "@/lib/prefs";

export function CommitDetailsPanel() {
  const details = useStore((s) => s.commitDetails);
  const loading = useStore((s) => s.commitLoading);
  const commitFile = useStore((s) => s.commitFile);
  const diff = useStore((s) => s.commitDiff);
  const diffLoading = useStore((s) => s.commitDiffLoading);
  const selectFile = useStore((s) => s.selectCommitFile);
  const selectCommit = useStore((s) => s.selectCommit);
  const closeCommit = useStore((s) => s.closeCommit);
  const remoteUrl = useStore((s) => s.state?.summary.remoteUrl);
  const toast = useStore((s) => s.toast);
  const { t, locale } = useI18n();
  const layout = usePrefs((s) => s.diffLayout);
  const wrapCode = usePrefs((s) => s.wrapCode);
  const filesOpen = usePrefs((s) => s.commitFilesOpen);
  const updateLayout = usePrefs((s) => s.updateLayout);

  const parsed = useMemo(() => (diff ? parsePatch(diff.patch) : null), [diff]);
  const splitWidthCh = useMemo(
    () =>
      parsed ? Math.min(1200, Math.max(60, parsed.maxLineLength)) * 2 + 16 : 0,
    [parsed],
  );

  const commitUrl = (() => {
    const base = repoWebUrl(remoteUrl);
    return base && details ? `${base}/commit/${details.oid}` : null;
  })();

  if (loading && !details) {
    return (
      <aside className="flex items-center justify-center bg-panel/40">
        <Loader2 className="size-4 animate-spin text-muted-foreground" />
      </aside>
    );
  }

  if (!details) {
    return (
      <aside className="flex flex-col items-center justify-center gap-2 bg-panel/40 px-8 text-center">
        <GitCommitHorizontal className="size-6 text-muted-foreground/40" />
        <p className="text-xs text-muted-foreground">{t("commit.selectFile")}</p>
      </aside>
    );
  }

  const copySha = async () => {
    try {
      await navigator.clipboard.writeText(details.oid);
      toast("success", t("commit.shaCopied"));
    } catch {
      toast("info", details.oid);
    }
  };

  return (
    <aside className="flex h-full min-h-0 min-w-0 flex-col bg-panel/40">
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-border px-3">
        <GitCommitHorizontal className="size-3.5 shrink-0 text-muted-foreground" />
        <span className="font-mono text-[11.5px] text-foreground/90">{details.shortOid}</span>
        {details.isMerge ? <Badge>{t("commit.merge")}</Badge> : null}
        <div className="ms-auto flex items-center gap-1">
          <DiffToolbar />
          <Tip label={t("commit.copySha")}>
            <Button variant="ghost" size="icon-sm" onClick={copySha}>
              <Copy className="size-3.5" />
            </Button>
          </Tip>
          {commitUrl ? (
            <Tip label={t("commit.openGithub")}>
              <Button
                variant="ghost"
                size="icon-sm"
                onClick={() => openUrl(commitUrl).catch(() => undefined)}
              >
                <ExternalLink className="size-3.5" />
              </Button>
            </Tip>
          ) : null}
          <Tip label={t("commit.close")}>
            <Button variant="ghost" size="icon-sm" onClick={closeCommit}>
              <X className="size-3.5" />
            </Button>
          </Tip>
        </div>
      </div>

      <div className="border-b border-border px-3 py-2.5">
        <p className="text-[13px] font-medium leading-snug text-foreground/95">
          {details.subject}
        </p>
        {details.body ? (
          <pre className="mt-1.5 max-h-32 overflow-y-auto whitespace-pre-wrap break-words font-sans text-[11px] leading-relaxed text-muted-foreground">
            {details.body}
          </pre>
        ) : null}

        <div className="mt-2.5 space-y-1 text-[10.5px]">
          <div className="flex items-baseline gap-2">
            <span className="w-16 shrink-0 text-muted-foreground">{t("commit.author")}</span>
            <span className="min-w-0 flex-1 truncate text-foreground/85">
              {details.author}
              {details.authorEmail ? (
                <span className="ms-1 text-muted-foreground/60">
                  &lt;{details.authorEmail}&gt;
                </span>
              ) : null}
            </span>
            <span className="shrink-0 text-muted-foreground/60">
              {timeAgo(details.authorTime, locale)}
            </span>
          </div>

          <div className="flex items-baseline gap-2">
            <span className="w-16 shrink-0 text-muted-foreground">{t("commit.parents")}</span>
            <span className="min-w-0 flex-1 truncate">
              {details.parents.length === 0 ? (
                <span className="text-muted-foreground/60">{t("commit.root")}</span>
              ) : (
                details.parents.map((parent) => (
                  <button
                    key={parent}
                    onClick={() => selectCommit(parent)}
                    className="me-1 rounded border border-border px-1 font-mono text-[9.5px] text-muted-foreground hover:border-primary/40 hover:text-foreground"
                  >
                    {parent.slice(0, 7)}
                  </button>
                ))
              )}
            </span>
            <span className="shrink-0 font-mono">
              <span className="text-add">+{details.additions}</span>{" "}
              <span className="text-del">-{details.deletions}</span>
            </span>
          </div>

          <div className="flex items-baseline gap-2 text-muted-foreground/60">
            <span className="w-16 shrink-0">{t("commit.committer")}</span>
            <span className="truncate">{details.committer}</span>
            <span className="ms-auto shrink-0">
              {new Date(details.committerTime * 1000).toLocaleString(locale)}
            </span>
          </div>
        </div>
      </div>

      <div className="shrink-0 border-b border-border">
        <button
          onClick={() => updateLayout({ commitFilesOpen: !filesOpen })}
          aria-expanded={filesOpen}
          className="flex w-full items-center gap-1 px-3 py-1.5 text-start hover:bg-accent/40"
        >
          <ChevronDown
            className={cn(
              "size-3 text-muted-foreground transition-transform",
              !filesOpen && "-rotate-90 rtl:rotate-90",
            )}
          />
          <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
            {t("commit.files", { count: details.files.length })}
          </span>
          <span className="ms-auto font-mono text-[10px]">
            <span className="text-add">+{details.additions}</span>{" "}
            <span className="text-del">-{details.deletions}</span>
          </span>
        </button>
        {filesOpen ? (
        <div className="max-h-36 overflow-y-auto px-1.5 pb-1.5">
          {details.files.length === 0 ? (
            <p className="px-2 py-2 text-[10.5px] text-muted-foreground">
              {t("commit.noFiles")}
            </p>
          ) : (
            details.files.map((file) => (
              <button
                key={file.path}
                onClick={() => selectFile(file.path)}
                className={cn(
                  "flex w-full items-center gap-2 rounded px-2 py-1 text-start font-mono text-[10.5px]",
                  commitFile === file.path
                    ? "bg-accent text-foreground"
                    : "text-muted-foreground hover:bg-accent/50",
                )}
              >
                <FileDiff className="size-3 shrink-0 opacity-60" />
                <span className="min-w-0 flex-1 truncate">{file.path}</span>
                <span className="shrink-0 text-add">+{file.additions}</span>
                <span className="shrink-0 text-del">-{file.deletions}</span>
              </button>
            ))
          )}
        </div>
        ) : null}
      </div>

      <div className="min-h-0 flex-1 overflow-auto">
        {diffLoading ? (
          <div className="flex h-full items-center justify-center">
            <Loader2 className="size-4 animate-spin text-muted-foreground" />
          </div>
        ) : !commitFile ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 px-8 text-center">
            <FileDiff className="size-6 text-muted-foreground/40" />
            <p className="text-[11px] text-muted-foreground">{t("commit.selectFile")}</p>
          </div>
        ) : diff?.binary ? (
          <div className="p-4 text-[11px] text-muted-foreground">{t("diff.binary")}</div>
        ) : parsed && parsed.hunks.length > 0 ? (
          <div className="py-2 font-mono text-[12.5px]">
            {parsed.headerRows.map((row, i) => (
              <DiffRow key={`h${i}`} row={row} wrap={wrapCode} />
            ))}
            {parsed.hunks.map((hunk, hi) => (
              <HunkRows
                key={hi}
                hunk={hunk}
                layout={layout}
                wrap={wrapCode}
                splitMinWidthCh={splitWidthCh}
              />
            ))}
            {diff?.truncated ? (
              <div className="px-4 py-3 text-[11px] italic text-warning">
                {t("diff.truncated")}
              </div>
            ) : null}
          </div>
        ) : (
          <div className="p-4 text-[11px] text-muted-foreground">{t("diff.empty")}</div>
        )}
      </div>
    </aside>
  );
}
