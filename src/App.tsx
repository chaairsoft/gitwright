import { useCallback, useEffect, useState } from "react";
import {
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  History,
  Loader2,
  MessageSquare,
  ShieldAlert,
  Wrench,
} from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import type { CommitInfo, FileStatus } from "@/lib/types";
import { Sidebar } from "@/components/Sidebar";
import { Header } from "@/components/Header";
import { ChangesPanel } from "@/components/ChangesPanel";
import { DiffView } from "@/components/DiffView";
import { CommitComposer } from "@/components/CommitComposer";
import { HistoryPanel } from "@/components/HistoryPanel";
import { AgentPanel } from "@/components/AgentPanel";
import { PullsPanel } from "@/components/PullsPanel";
import { RepoPanel } from "@/components/RepoPanel";
import { SettingsDialog } from "@/components/SettingsDialog";
import { EmptyState } from "@/components/EmptyState";
import { Toasts } from "@/components/Toasts";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

type TabKey = "changes" | "history" | "pulls" | "repo" | "agent";

const NO_FILES: FileStatus[] = [];
const NO_COMMITS: CommitInfo[] = [];

export default function App() {
  const boot = useStore((s) => s.boot);
  const booted = useStore((s) => s.booted);
  const state = useStore((s) => s.state);
  const files = useStore((s) => s.state?.files ?? NO_FILES);
  const protectedPrompt = useStore((s) => s.protectedPrompt);
  const dismissProtected = useStore((s) => s.dismissProtected);
  const commit = useStore((s) => s.commit);
  const busy = useStore((s) => s.busy);

  const { t } = useI18n();

  const [tab, setTab] = useState<TabKey>("changes");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const openSettings = useCallback(() => setSettingsOpen(true), []);

  useEffect(() => {
    boot();
  }, [boot]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === ",") {
        e.preventDefault();
        setSettingsOpen(true);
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
  }, []);

  const staged = files.filter((f) => f.staged).length;
  const changed = files.filter((f) => !f.staged).length;
  const openPulls = useStore((s) => s.pulls.filter((p) => p.state.toLowerCase() === "open").length);

  if (!booted) {
    return (
      <div className="flex h-full items-center justify-center bg-background">
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      </div>
    );
  }

  return (
    <div className="flex h-full overflow-hidden bg-background">
      <Sidebar onOpenSettings={openSettings} />

      <main className="flex min-w-0 flex-1 flex-col">
        <Header />

        {!state ? (
          <EmptyState />
        ) : (
          <div className="flex min-h-0 flex-1">
            <section className="flex min-w-0 flex-1 flex-col border-e border-border">
              <div className="flex h-10 shrink-0 items-center gap-2 overflow-hidden px-3">
                <Tabs value={tab} onValueChange={(v) => setTab(v as TabKey)}>
                  <TabsList>
                    <TabsTrigger value="changes">
                      <GitCommitHorizontal className="size-3" />
                      {t("app.tab.changes")}
                      {files.length > 0 ? (
                        <span className="rounded bg-primary/20 px-1 text-[9.5px] text-primary">
                          {files.length}
                        </span>
                      ) : null}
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

                <span className="ms-auto hidden shrink-0 whitespace-nowrap font-mono text-[10px] text-muted-foreground/50 xl:inline">
                  {t("app.counts", { staged, changed })}
                </span>
              </div>

              <div className="min-h-0 flex-1 overflow-y-auto">
                {tab === "changes" ? <ChangesPanel /> : null}
                {tab === "history" ? <HistoryPanel /> : null}
                {tab === "pulls" ? <PullsPanel /> : null}
                {tab === "repo" ? <RepoPanel /> : null}
                {tab === "agent" ? <AgentPanel /> : null}
              </div>

              {tab === "changes" ? <CommitComposer /> : null}
            </section>

            {tab === "changes" || tab === "history" ? (
              <div className="hidden w-[44%] min-w-[320px] flex-col md:flex">
                <DiffView />
              </div>
            ) : null}
          </div>
        )}
      </main>

      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
      <Toasts />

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
    </div>
  );
}
