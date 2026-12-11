import { memo, useEffect, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  CloudDownload,
  Download,
  ExternalLink,
  FolderOpen,
  GitBranch,
  Globe,
  Lock,
  CloudUpload,
  Loader2,
  Moon,
  PanelLeft,
  RefreshCw,
  Square,
  Sun,
  Upload,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { useUpdater } from "@/lib/updater";
import { api } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { usePrefs } from "@/lib/prefs";
import { repoWebUrl } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Tip } from "@/components/ui/tooltip";
import { PublishDialog } from "@/components/PublishDialog";
import type { GitAuthInfo, GitHubRemote, RepositoryVisibility } from "@/lib/types";

function HeaderBase() {
  const state = useStore((s) => s.state);
  const busy = useStore((s) => s.busy);
  const refresh = useStore((s) => s.refresh);
  const protectMain = useStore((s) => s.settings?.protectMain ?? true);
  const push = useStore((s) => s.push);
  const pull = useStore((s) => s.pull);
  const fetchRemote = useStore((s) => s.fetchRemote);
  const cancelGit = useStore((s) => s.cancelGit);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();
  const [publishOpen, setPublishOpen] = useState(false);
  const [visibility, setVisibility] = useState<RepositoryVisibility | null>(null);
  const [githubRemotes, setGithubRemotes] = useState<GitHubRemote[]>([]);
  const [gitAuth, setGitAuth] = useState<GitAuthInfo | null>(null);
  const updatePhase = useUpdater((s) => s.phase);
  const updateVersion = useUpdater((s) => s.version);
  const updateProgress = useUpdater((s) => s.progress);
  const openUpdate = useUpdater((s) => s.openDialog);
  const cancelable =
    busy === t("busy.fetching") ||
    busy === t("busy.pulling") ||
    busy === t("busy.pushing");
  const resolved = usePrefs((s) => s.resolved);
  const sidebarCollapsed = usePrefs((s) => s.sidebarCollapsed);
  const setSidebarCollapsed = usePrefs((s) => s.setSidebarCollapsed);
  const setTheme = usePrefs((s) => s.setTheme);
  const repoRoot = state?.summary.root ?? null;
  const repoRemote = state?.summary.remoteUrl ?? null;

  // One API read per repository (or remote) change; no polling.
  useEffect(() => {
    if (!repoRoot) {
      setVisibility(null);
      return;
    }
    let cancelled = false;
    api
      .githubRepositoryVisibility(repoRoot)
      .then((info) => {
        if (!cancelled) setVisibility(info);
      })
      .catch(() => {
        if (!cancelled) setVisibility(null);
      });
    return () => {
      cancelled = true;
    };
  }, [repoRoot, repoRemote]);

  // The header needs to know whether an HTTPS GitHub remote has a usable
  // account or helper before it offers fetch/pull/push. Reload after the
  // Settings dialog changes a token or when the window regains focus.
  useEffect(() => {
    if (!repoRoot) {
      setGithubRemotes([]);
      setGitAuth(null);
      return;
    }
    let cancelled = false;
    const load = () => {
      api
        .githubRemotes(repoRoot)
        .then((list) => {
          if (!cancelled) setGithubRemotes(list);
        })
        .catch(() => {
          if (!cancelled) setGithubRemotes([]);
        });
      api
        .gitAuthInfo()
        .then((info) => {
          if (!cancelled) setGitAuth(info);
        })
        .catch(() => {
          if (!cancelled) setGitAuth(null);
        });
    };
    load();
    const onAuth = () => load();
    window.addEventListener("gitwright:github-auth", onAuth);
    window.addEventListener("focus", onAuth);
    return () => {
      cancelled = true;
      window.removeEventListener("gitwright:github-auth", onAuth);
      window.removeEventListener("focus", onAuth);
    };
  }, [repoRoot, repoRemote]);

  if (!state) {
    return (
      <header className="flex h-11 items-center border-b border-border px-4">
        <span className="text-xs text-muted-foreground">{t("header.noRepo")}</span>
      </header>
    );
  }

  const { summary } = state;
  const dirty = state.files.length;
  const webUrl = repoWebUrl(summary.remoteUrl);
  const helper = gitAuth?.githubHelper?.toLowerCase() ?? "";
  const helperNeedsSetup =
    gitAuth !== null && (!gitAuth.httpsReady || helper.includes("helper-selector"));
  const isHttpsRemote = (remote: GitHubRemote) => /^https?:\/\//i.test(remote.url);
  const defaultGithubRemote = githubRemotes.find(
    (remote) => remote.remote === summary.defaultRemote,
  );
  const fetchBlocked =
    helperNeedsSetup &&
    githubRemotes.some((remote) => isHttpsRemote(remote) && !remote.hasToken);
  const pushPullBlocked =
    helperNeedsSetup &&
    defaultGithubRemote !== undefined &&
    isHttpsRemote(defaultGithubRemote) &&
    !defaultGithubRemote.hasToken;
  const githubAuthHint = t("header.githubAuthRequired");

  const openRemote = async () => {
    if (!webUrl) return;
    try {
      await openUrl(webUrl);
    } catch (err) {
      toast("error", `Could not open the browser: ${String(err)}`);
    }
  };

  return (
    <header className="flex h-11 shrink-0 items-center gap-2 border-b border-border px-4">
      <Tip label={t("layout.toggleSidebar")}>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-pressed={!sidebarCollapsed}
          onClick={() => setSidebarCollapsed(!sidebarCollapsed)}
        >
          <PanelLeft className="size-3.5" />
        </Button>
      </Tip>
      <span className="truncate text-[13px] font-semibold tracking-tight">
        {summary.name}
      </span>
      {visibility ? (
        <Tip label={t("header.visibilityHint")}>
          <Badge
            variant={
              visibility.visibility === "public"
                ? "success"
                : visibility.visibility === "internal"
                  ? "warning"
                  : "default"
            }
            className="gap-1"
          >
            {visibility.visibility === "public" ? (
              <Globe className="size-2.5" />
            ) : (
              <Lock className="size-2.5" />
            )}
            {visibility.visibility === "public"
              ? t("header.public")
              : visibility.visibility === "internal"
                ? t("header.internal")
                : t("header.private")}
          </Badge>
        </Tip>
      ) : null}
      <Tip label={t("header.openFolder")}>
        <Button
          variant="ghost"
          size="icon-sm"
          className="text-muted-foreground"
          onClick={() =>
            void api.openRepoPath(summary.root, ".").catch((err) =>
              toast("error", String(err)),
            )
          }
        >
          <FolderOpen className="size-3.5" />
        </Button>
      </Tip>
      <span className="text-muted-foreground/30">/</span>
      <Badge variant="primary" className="gap-1 font-mono">
        <GitBranch className="size-2.5" />
        {summary.branch}
      </Badge>
      {summary.protectedBranch && protectMain ? (
        <Badge variant="warning">{t("header.protected")}</Badge>
      ) : null}
      {summary.detached ? <Badge variant="destructive">{t("header.detached")}</Badge> : null}

      {summary.upstream ? (
        <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
          {summary.ahead > 0 ? (
            <span className="flex items-center gap-0.5 text-primary">
              <ArrowUp className="size-3" />
              {summary.ahead}
            </span>
          ) : null}
          {summary.behind > 0 ? (
            <span className="flex items-center gap-0.5 text-warning">
              <ArrowDown className="size-3" />
              {summary.behind}
            </span>
          ) : null}
          {summary.ahead === 0 && summary.behind === 0 ? (
            <span className="text-muted-foreground/60">{t("header.inSync")}</span>
          ) : null}
        </span>
      ) : (
        <span className="text-[11px] text-muted-foreground/60">{t("header.noUpstream")}</span>
      )}

      {dirty > 0 ? (
        <span className="text-[11px] text-muted-foreground/70">
          · {t("header.changed", { count: dirty })}
        </span>
      ) : null}

      <div className="ms-auto flex items-center gap-1">
        {busy ? (
          <span className="me-1 flex items-center gap-1.5 text-[11px] text-muted-foreground">
            <Loader2 className="size-3 animate-spin" />
            {busy}
            {cancelable ? (
              <button
                type="button"
                onClick={() => void cancelGit()}
                title={t("header.cancel")}
                aria-label={t("header.cancel")}
                className="rounded p-0.5 hover:text-foreground"
              >
                <Square className="size-3 fill-current" />
              </button>
            ) : null}
          </span>
        ) : null}
        {webUrl ? (
          <Tip label={t("header.openGithub")}>
            <Button variant="ghost" size="icon-sm" onClick={openRemote} disabled={!!busy}>
              <ExternalLink className="size-3.5" />
            </Button>
          </Tip>
        ) : null}
        {updatePhase === "available" ? (
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={openUpdate}
          >
            <Download className="size-3.5" />
            {t("update.pill", { version: updateVersion ?? "" })}
          </Button>
        ) : updatePhase === "downloading" ? (
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={openUpdate}
          >
            <Loader2 className="size-3.5 animate-spin" />
            {t("update.pillProgress", { percent: updateProgress })}
          </Button>
        ) : updatePhase === "ready" ? (
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={openUpdate}
          >
            <Download className="size-3.5" />
            {t("update.pillReady")}
          </Button>
        ) : null}
        <Tip label={t("header.themeToggle")}>
          <Button
            variant="ghost"
            size="icon-sm"
            onClick={() => setTheme(resolved === "dark" ? "light" : "dark")}
            aria-label={t("header.themeToggle")}
          >
            {resolved === "dark" ? (
              <Sun className="size-3.5" />
            ) : (
              <Moon className="size-3.5" />
            )}
          </Button>
        </Tip>
        <Tip label={t("header.refresh")}>
          <Button variant="ghost" size="icon-sm" onClick={refresh} disabled={!!busy}>
            <RefreshCw className="size-3.5" />
          </Button>
        </Tip>
        <Tip label={fetchBlocked ? githubAuthHint : t("header.fetch")}>
          <span tabIndex={fetchBlocked ? 0 : undefined} className="inline-flex">
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={fetchRemote}
              disabled={!!busy || summary.remotes.length === 0 || fetchBlocked}
            >
              <CloudDownload className="size-3.5" />
            </Button>
          </span>
        </Tip>
        <Tip label={pushPullBlocked ? githubAuthHint : t("header.pull")}>
          <span tabIndex={pushPullBlocked ? 0 : undefined} className="inline-flex">
            <Button
              variant="ghost"
              size="sm"
              className="gap-1.5 text-muted-foreground"
              onClick={pull}
              disabled={!!busy || !summary.upstream || pushPullBlocked}
            >
              <ArrowDown className="size-3.5" />
              {t("header.pull")}
            </Button>
          </span>
        </Tip>
        {summary.remotes.length === 0 ? (
          <Button
            size="sm"
            className="gap-1.5"
            onClick={() => setPublishOpen(true)}
            disabled={!!busy}
          >
            <CloudUpload className="size-3.5" />
            {t("header.publish")}
          </Button>
        ) : (
          <Tip label={pushPullBlocked ? githubAuthHint : t("header.push")}>
            <span tabIndex={pushPullBlocked ? 0 : undefined} className="inline-flex">
              <Button
                size="sm"
                className="gap-1.5"
                onClick={push}
                disabled={!!busy || summary.remotes.length === 0 || pushPullBlocked}
              >
                <Upload className="size-3.5" />
                {t("header.push")}
              </Button>
            </span>
          </Tip>
        )}
      </div>

      <PublishDialog open={publishOpen} onOpenChange={setPublishOpen} />
    </header>
  );
}

export const Header = memo(HeaderBase);
