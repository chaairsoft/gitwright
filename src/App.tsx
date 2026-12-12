import {
  Suspense,
  lazy,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { usePrefs } from "@/lib/prefs";
import { cn } from "@/lib/utils";
import { SidebarHandle, SplitHandle } from "@/components/SplitHandle";
import { ShortcutsDialog } from "@/components/ShortcutsDialog";
import {
  FolderGit2,
  FolderTree,
  List,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  History,
  Loader2,
  MessageSquare,
  PanelRight,
  ShieldAlert,
  Upload,
  Workflow,
  Wrench,
} from "lucide-react";
import { useStore, type TabKey } from "@/lib/store";
import { isOnboardingDone, resetOnboarding } from "@/lib/onboarding";
import { isLocalAiBaseUrl } from "@/lib/providers";
import { useI18n } from "@/lib/i18n";
import type { CommitInfo, FileStatus } from "@/lib/types";
import { Sidebar } from "@/components/Sidebar";
import { Header } from "@/components/Header";
import { ChangesPanel } from "@/components/ChangesPanel";
import { DiffView } from "@/components/DiffView";
import { CommitDetailsPanel } from "@/components/CommitDetailsPanel";
import { CommitComposer } from "@/components/CommitComposer";
import { HistoryPanel } from "@/components/HistoryPanel";
import { AgentPanel } from "@/components/AgentPanel";
import { ConflictModal } from "@/components/ConflictModal";
import { UpdateDialog } from "@/components/UpdateDialog";
import { useUpdater } from "@/lib/updater";

/** CodeMirror and its grammars load on the first visit to the Files tab. */
const ActionsPanel = lazy(() =>
  import("@/components/ActionsPanel").then((module) => ({
    default: module.ActionsPanel,
  })),
);

const FilesPanel = lazy(() =>
  import("@/components/FilesPanel").then((module) => ({
    default: module.FilesPanel,
  })),
);
import { PullsPanel } from "@/components/PullsPanel";
import { RepoPanel } from "@/components/RepoPanel";
import { Onboarding } from "@/components/Onboarding";
import { SettingsDialog } from "@/components/SettingsDialog";
import { IdentityDialog } from "@/components/IdentityDialog";
import { IdentityBanner } from "@/components/IdentityBanner";
import { GitMissingGate } from "@/components/SystemCheck";
import { EmptyState } from "@/components/EmptyState";
import { Toasts } from "@/components/Toasts";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Tip } from "@/components/ui/tooltip";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";



const NO_FILES: FileStatus[] = [];
const NO_COMMITS: CommitInfo[] = [];

export default function App() {
  const boot = useStore((s) => s.boot);
  const booted = useStore((s) => s.booted);
  const state = useStore((s) => s.state);
  const files = useStore((s) => s.state?.files ?? NO_FILES);
  const protectedPrompt = useStore((s) => s.protectedPrompt);
  const dismissProtected = useStore((s) => s.dismissProtected);
  const initPrompt = useStore((s) => s.initPrompt);
  const initRepo = useStore((s) => s.initRepo);
  const dismissInit = useStore((s) => s.dismissInit);
  const initUpdater = useUpdater((s) => s.init);
  const pushRejected = useStore((s) => s.pushRejected);
  const dismissPushRejected = useStore((s) => s.dismissPushRejected);
  const integrateAndPush = useStore((s) => s.integrateAndPush);
  const commit = useStore((s) => s.commit);
  const busy = useStore((s) => s.busy);

  const { t } = useI18n();

  const tab = useStore((s) => s.tab);
  const setTab = useStore((s) => s.setTab);
  const actionsActiveCount = useStore((s) => s.actionsActiveCount);
  // Once opened, the Files panel stays mounted so drafts survive tab switches.
  const [filesOpened, setFilesOpened] = useState(false);
  // Kept mounted after the first visit so workflow polling and its badge survive
  // tab switches.
  const [actionsOpened, setActionsOpened] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState("appearance");
  const [identityOpen, setIdentityOpen] = useState(false);
  const [identityVersion, setIdentityVersion] = useState(0);
  const [setupOpen, setSetupOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [setupStep, setSetupStep] = useState(0);
  const openSettingsTab = useCallback((tab: string) => {
    setSettingsTab(tab);
    setSettingsOpen(true);
  }, []);
  const openSettings = useCallback(() => {
    openSettingsTab("appearance");
  }, [openSettingsTab]);
  const restartSetup = useCallback(() => {
    resetOnboarding();
    setSettingsOpen(false);
    setSetupStep(0);
    setSetupOpen(true);
  }, []);
  const finishSetup = useCallback(() => setSetupOpen(false), []);

  useEffect(() => {
    boot();
    // The native window starts hidden (tauri.conf). Reveal it once React has
    // committed the first tree; rAF is not reliable while the window is hidden.
    if ("__TAURI_INTERNALS__" in window) {
      invoke("show_main_window").catch(() => undefined);
    }
  }, [boot]);

  useEffect(() => {
    if (!booted || isOnboardingDone()) return;
    const snapshot = useStore.getState();
    const configured =
      !!snapshot.state &&
      (!!snapshot.settings?.hasApiKey ||
        isLocalAiBaseUrl(snapshot.settings?.baseUrl ?? ""));
    setSetupStep(configured ? 3 : 0);
    setSetupOpen(true);
  }, [booted]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === ",") {
        e.preventDefault();
        openSettings();
      }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        const prefs = usePrefs.getState();
        prefs.setSidebarCollapsed(!prefs.sidebarCollapsed);
      }
      if ((e.metaKey || e.ctrlKey) && e.key === "/") {
        e.preventDefault();
        setShortcutsOpen((value) => !value);
      }
      if (e.key === "Escape") {
        const prefs = usePrefs.getState();
        if (prefs.diffFullscreen) prefs.setDiffFullscreen(false);
      }
      if ((e.metaKey || e.ctrlKey) && e.key === "\\") {
        e.preventDefault();
        const prefs = usePrefs.getState();
        prefs.setDiffPanelVisible(!prefs.diffPanelVisible);
      }
      if ((e.metaKey || e.ctrlKey) && ["1", "2", "3", "4", "5"].includes(e.key)) {
        e.preventDefault();
        setTab(
          e.key === "1"
            ? "changes"
            : e.key === "2"
              ? "history"
              : e.key === "3"
                ? "pulls"
                : e.key === "4"
                  ? "repo"
                  : "agent",
        );
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [openSettings]);

  const staged = files.filter((f) => f.staged).length;
  const changed = files.filter((f) => !f.staged).length;
  const openPulls = useStore((s) => s.pulls.filter((p) => p.state.toLowerCase() === "open").length);
  const selectedCommit = useStore((s) => s.selectedCommit);
  const sidebarCollapsed = usePrefs((s) => s.sidebarCollapsed);
  const diffPanelVisible = usePrefs((s) => s.diffPanelVisible);
  const diffPanelWidth = usePrefs((s) => s.diffPanelWidth);
  const setDiffPanelVisible = usePrefs((s) => s.setDiffPanelVisible);
  const setDiffPanelWidth = usePrefs((s) => s.setDiffPanelWidth);
  const sidebarWidth = usePrefs((s) => s.sidebarWidth);
  const updateLayout = usePrefs((s) => s.updateLayout);
  const diffFullscreen = usePrefs((s) => s.diffFullscreen);
  const changesView = usePrefs((s) => s.changesView);
  const direction = usePrefs((s) => s.lang) === "ar" ? "rtl" : "ltr";
  const setDiffFullscreen = usePrefs((s) => s.setDiffFullscreen);
  const applyLayoutForRepo = usePrefs((s) => s.applyLayoutForRepo);
  const splitRef = useRef<HTMLDivElement>(null);
  const panelSupported = tab === "changes" || tab === "history";
  const fullscreen = panelSupported && diffFullscreen;
  const showPanel = panelSupported && (diffPanelVisible || fullscreen);
  const repoRoot = state?.summary.root ?? null;

  useEffect(() => {
    if (tab === "files") setFilesOpened(true);
    if (tab === "actions") setActionsOpened(true);
  }, [tab]);

  useEffect(() => {
    initUpdater();
  }, [initUpdater]);

  // The repository can change outside the app (a terminal commit, another
  // editor). The backend debounces the events; here we just refresh.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void listen<string>("repo-changed", (event) => {
      const store = useStore.getState();
      if (!store.state || event.payload !== store.state.summary.root) return;
      if (store.busy) return;
      void store.refresh();
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Missed events while the window was in the background are caught here.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void getCurrentWindow()
      .onFocusChanged(({ payload: focused }) => {
        if (!focused) return;
        const store = useStore.getState();
        if (store.state && !store.busy) void store.refresh();
      })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Layout is remembered per repository.
  useEffect(() => {
    applyLayoutForRepo(repoRoot);
  }, [repoRoot, applyLayoutForRepo]);

  // History always shows the details panel: reveal it and select the latest
  // commit when nothing is selected yet.
  useEffect(() => {
    if (tab !== "history") return;
    setDiffPanelVisible(true);
    const snapshot = useStore.getState();
    if (!snapshot.selectedCommit && snapshot.state?.commits[0]) {
      void snapshot.selectCommit(snapshot.state.commits[0].id);
    }
  }, [tab, setDiffPanelVisible]);

  // Leaving the tabs that own the panel exits full screen.
  useEffect(() => {
    if (!panelSupported && usePrefs.getState().diffFullscreen) setDiffFullscreen(false);
  }, [panelSupported, setDiffFullscreen]);

  if (!booted) {
    return (
      <div className="flex h-full items-center justify-center bg-background">
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      </div>
    );
  }

  return (
    <div className="flex h-full overflow-hidden bg-background">
      {!sidebarCollapsed && !fullscreen ? (
        <>
          <Sidebar onOpenSettings={openSettings} />
          <SidebarHandle
            width={sidebarWidth}
            onChange={(width) => updateLayout({ sidebarWidth: width }, false)}
            onCommit={() => updateLayout({ sidebarWidth: usePrefs.getState().sidebarWidth })}
          />
        </>
      ) : null}

      <main className="flex w-full min-w-0 flex-1 flex-col">
        <Header />

        {state ? (
          <IdentityBanner
            key={`${repoRoot ?? "none"}:${identityVersion}`}
            root={repoRoot}
            onConfigure={() => setIdentityOpen(true)}
          />
        ) : null}

        {!state ? (
          <EmptyState />
        ) : (
          <div className="flex min-h-0 w-full flex-1" ref={splitRef}>
            {!fullscreen ? (
            <section
              className={
                "flex w-full min-w-0 flex-1 flex-col" +
                (showPanel ? "" : " border-e border-border")
              }
            >
              <div className="flex h-10 shrink-0 items-center gap-2 overflow-x-auto px-2 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
                <Tabs
                  value={tab}
                  onValueChange={(v) => setTab(v as TabKey)}
                  dir={direction}
                >
                  <TabsList className="shrink-0">
                    <TabsTrigger value="changes">
                      <GitCommitHorizontal className="size-3" />
                      {t("app.tab.changes")}
                      {files.length > 0 ? (
                        <span className="rounded bg-primary/20 px-1 text-[9.5px] text-primary">
                          {files.length}
                        </span>
                      ) : null}
                    </TabsTrigger>
                    <TabsTrigger value="files">
                      <FolderTree className="size-3" />
                      {t("app.tab.files")}
                    </TabsTrigger>
                    <TabsTrigger value="history">
                      <History className="size-3" />
                      {t("app.tab.history")}
                    </TabsTrigger>
                    <TabsTrigger value="pulls">
                      <GitPullRequest className="size-3" />
                      {t("app.tab.pulls")}
                      {openPulls > 0 ? (
                        <span className="rounded bg-primary/20 px-1 text-[9.5px] text-primary">
                          {openPulls}
                        </span>
                      ) : null}
                    </TabsTrigger>
                    <TabsTrigger value="actions">
                      <Workflow className="size-3" />
                      {t("app.tab.actions")}
                      {actionsActiveCount > 0 ? (
                        <span className="rounded bg-primary/20 px-1 text-[9.5px] text-primary">
                          {actionsActiveCount}
                        </span>
                      ) : null}
                    </TabsTrigger>
                    <TabsTrigger value="repo">
                      <Wrench className="size-3" />
                      {t("app.tab.repo")}
                    </TabsTrigger>
                    <TabsTrigger value="agent">
                      <MessageSquare className="size-3" />
                      {t("app.tab.agent")}
                    </TabsTrigger>
                  </TabsList>
                </Tabs>

                <div className="ms-auto flex shrink-0 items-center gap-1.5">
                  {tab === "changes" ? (
                    <div className="flex items-center gap-0.5">
                      <Tip label={t("changes.listView")}>
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-pressed={changesView === "list"}
                          className={cn(
                            "size-6",
                            changesView === "list"
                              ? "text-foreground"
                              : "text-muted-foreground",
                          )}
                          onClick={() => updateLayout({ changesView: "list" })}
                        >
                          <List className="size-3.5" />
                        </Button>
                      </Tip>
                      <Tip label={t("changes.treeView")}>
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-pressed={changesView === "tree"}
                          className={cn(
                            "size-6",
                            changesView === "tree"
                              ? "text-foreground"
                              : "text-muted-foreground",
                          )}
                          onClick={() => updateLayout({ changesView: "tree" })}
                        >
                          <FolderTree className="size-3.5" />
                        </Button>
                      </Tip>
                    </div>
                  ) : null}
                  <span className="hidden whitespace-nowrap font-mono text-[10px] text-muted-foreground/50 xl:inline">
                    {t("app.counts", { staged, changed })}
                  </span>
                  {panelSupported ? (
                    <Tip label={t("layout.togglePanel")}>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        aria-pressed={diffPanelVisible}
                        onClick={() => setDiffPanelVisible(!diffPanelVisible)}
                      >
                        <PanelRight className="size-3.5" />
                      </Button>
                    </Tip>
                  ) : null}
                </div>
              </div>

              <div
                className={cn(
                  "min-h-0 w-full flex-1 overflow-y-auto",
                  (tab === "files" || tab === "actions") && "hidden",
                )}
              >
                {tab === "changes" ? <ChangesPanel /> : null}
                {tab === "history" ? <HistoryPanel /> : null}
                {tab === "pulls" ? (
                  <PullsPanel onOpenSettings={() => openSettingsTab("auth")} />
                ) : null}
                {tab === "repo" ? <RepoPanel /> : null}
                {tab === "agent" ? <AgentPanel /> : null}
              </div>

              {actionsOpened ? (
                <div
                  className={cn(
                    "flex min-h-0 w-full flex-1",
                    tab !== "actions" && "hidden",
                  )}
                >
                  <Suspense
                    fallback={
                      <div className="flex flex-1 items-center justify-center">
                        <Loader2 className="size-4 animate-spin text-muted-foreground" />
                      </div>
                    }
                  >
                    <ActionsPanel
                      active={tab === "actions"}
                      onOpenSettings={() => openSettingsTab("auth")}
                    />
                  </Suspense>
                </div>
              ) : null}

              {/* Kept mounted so an open file and its draft survive tab switches. */}
              {filesOpened ? (
                <div
                  className={cn(
                    "flex min-h-0 w-full flex-1",
                    tab !== "files" && "hidden",
                  )}
                >
                  <Suspense
                    fallback={
                      <div className="flex flex-1 items-center justify-center">
                        <Loader2 className="size-4 animate-spin text-muted-foreground" />
                      </div>
                    }
                  >
                    <FilesPanel />
                  </Suspense>
                </div>
              ) : null}

              {tab === "changes" ? <CommitComposer /> : null}
            </section>
            ) : null}

            {showPanel ? (
              <>
                {!fullscreen ? <SplitHandle
                  container={splitRef}
                  width={diffPanelWidth}
                  onChange={(width) => setDiffPanelWidth(width, false)}
                  onCommit={() => setDiffPanelWidth(usePrefs.getState().diffPanelWidth, true)}
                /> : null}
                <div
                  className={
                    "hidden flex-col md:flex " + (fullscreen ? "min-w-0 flex-1" : "min-w-[320px]")
                  }
                  style={{ width: fullscreen ? "100%" : `${diffPanelWidth}%` }}
                >
                  {tab === "history" && selectedCommit ? (
                    <CommitDetailsPanel />
                  ) : (
                    <DiffView />
                  )}
                </div>
              </>
            ) : null}
          </div>
        )}
      </main>

      <ShortcutsDialog open={shortcutsOpen} onOpenChange={setShortcutsOpen} />
      <SettingsDialog
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
        initialTab={settingsTab}
        onRunSetup={restartSetup}
        onConfigureIdentity={() => {
          setSettingsOpen(false);
          setIdentityOpen(true);
        }}
      />
      <IdentityDialog
        open={identityOpen}
        onOpenChange={setIdentityOpen}
        root={repoRoot}
        onSaved={() => setIdentityVersion((value) => value + 1)}
      />
      <GitMissingGate />
      <Toasts />
      <ConflictModal />
      <UpdateDialog />
      <Onboarding open={setupOpen} startStep={setupStep} onFinish={finishSetup} />

      <Dialog open={protectedPrompt} onOpenChange={(v) => !v && dismissProtected()}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <ShieldAlert className="size-4 text-warning" />
              {t("app.protected.title")}
            </DialogTitle>
            <DialogDescription>
              {t("app.protected.body", { branch: state?.summary.branch ?? "" })
                .split(String(state?.summary.branch ?? ""))
                .flatMap((part, i, arr) =>
                  i < arr.length - 1
                    ? [
                        part,
                        <span key={i} className="font-mono text-foreground">
                          {state?.summary.branch}
                        </span>,
                      ]
                    : [part],
                )}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={dismissProtected}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={!!busy}
              onClick={() => commit(true)}
            >
              <GitBranch className="size-3.5" />
              {t("app.protected.confirm", { branch: state?.summary.branch ?? "" })}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={pushRejected}
        onOpenChange={(open) => !open && dismissPushRejected()}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <Upload className="size-4" />
              {t("pushRejected.title")}
            </DialogTitle>
            <DialogDescription className="break-words">
              {t("pushRejected.body", { branch: state?.summary.branch ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={dismissPushRejected}>
              {t("common.cancel")}
            </Button>
            <Button
              disabled={!!busy}
              className="gap-1.5"
              onClick={() => void integrateAndPush()}
            >
              <Upload className="size-3.5" />
              {t("pushRejected.integrate")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={!!initPrompt} onOpenChange={(v) => !v && dismissInit()}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <FolderGit2 className="size-4 text-primary" />
              {t("app.init.title")}
            </DialogTitle>
            <DialogDescription className="break-words">
              {t("app.init.body")}
              <span
                dir="ltr"
                className="mt-2 block truncate rounded-md border border-border bg-background/50 px-2 py-1.5 text-start font-mono text-[10.5px] text-muted-foreground"
              >
                {initPrompt}
              </span>
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={dismissInit}>
              {t("common.cancel")}
            </Button>
            <Button
              className="gap-1.5"
              disabled={!!busy || !initPrompt}
              onClick={() => initPrompt && initRepo(initPrompt)}
            >
              <GitBranch className="size-3.5" />
              {t("app.init.confirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
