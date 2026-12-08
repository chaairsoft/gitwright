import { useMemo, useState, memo } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  Archive,
  ArrowUp,
  Check,
  Cloud,
  CloudDownload,
  ChevronRight,
  ChevronDown,
  FolderGit2,
  FolderOpen,
  FolderPlus,
  GitBranch,
  GitMerge,
  Pencil,
  Plus,
  RotateCcw,
  Search,
  Settings,
  Trash2,
  X,
} from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { usePrefs } from "@/lib/prefs";
import { cn } from "@/lib/utils";
import type { StashEntry } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Input, Label } from "@/components/ui/input";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import {
  Dropdown,
  DropdownContent,
  DropdownItem,
  DropdownLabel,
  DropdownSeparator,
  DropdownTrigger,
} from "@/components/ui/dropdown";
import { Tip } from "@/components/ui/tooltip";
import { Switch } from "@/components/ui/switch";
import { CloneDialog } from "@/components/CloneDialog";
import type { RemoteRef } from "@/lib/types";

async function pickFolder() {
  const selected = await open({ directory: true, multiple: false, title: "Open a git repository" });
  return typeof selected === "string" ? selected : null;
}

function SidebarBase({ onOpenSettings }: { onOpenSettings: () => void }) {
  const state = useStore((s) => s.state);
  const settings = useStore((s) => s.settings);
  const openRepo = useStore((s) => s.openRepo);
  const switchBranch = useStore((s) => s.switchBranch);
  const initRepo = useStore((s) => s.initRepo);
  const toast = useStore((s) => s.toast);
  const checkoutRemoteBranch = useStore((s) => s.checkoutRemoteBranch);
  const mergeBranch = useStore((s) => s.mergeBranch);
  const renameBranch = useStore((s) => s.renameBranch);
  const deleteRemoteBranch = useStore((s) => s.deleteRemoteBranch);
  const deleteBranch = useStore((s) => s.deleteBranch);
  const createBranch = useStore((s) => s.createBranch);
  const busy = useStore((s) => s.busy);
  const removeRecent = useStore((s) => s.removeRecent);
  const clearRecents = useStore((s) => s.clearRecents);

  const { t } = useI18n();

  const [query, setQuery] = useState("");
  const [newBranchOpen, setNewBranchOpen] = useState(false);
  const [branchName, setBranchName] = useState("");
  const [dropTarget, setDropTarget] = useState<StashEntry | null>(null);
  const [cloneOpen, setCloneOpen] = useState(false);
  const [forceDelete, setForceDelete] = useState<string | null>(null);
  const [renameFrom, setRenameFrom] = useState<string | null>(null);
  const [renameTo, setRenameTo] = useState("");
  const [mergeTarget, setMergeTarget] = useState<string | null>(null);
  const [mergeNoFf, setMergeNoFf] = useState(true);
  const [mergeMessage, setMergeMessage] = useState("");
  const [mergeDelete, setMergeDelete] = useState(true);
  const [mergeDeleteRemote, setMergeDeleteRemote] = useState(true);
  const [remoteDelete, setRemoteDelete] = useState<RemoteRef | null>(null);

  const stashes = useStore((s) => s.stashes);
  const stashPush = useStore((s) => s.stashPush);
  const stashApply = useStore((s) => s.stashApply);
  const stashPop = useStore((s) => s.stashPop);
  const stashDrop = useStore((s) => s.stashDrop);
  const dirtyCount = useStore((s) => s.state?.files.length ?? 0);
  const sidebarWidth = usePrefs((s) => s.sidebarWidth);
  const branchOpen = usePrefs((s) => s.branchSectionOpen);
  const remoteOpen = usePrefs((s) => s.remoteSectionOpen);
  const stashOpen = usePrefs((s) => s.stashSectionOpen);
  const updateLayout = usePrefs((s) => s.updateLayout);

  const branches = useMemo(() => {
    const list = state?.branches ?? [];
    const q = query.trim().toLowerCase();
    return q ? list.filter((b) => b.name.toLowerCase().includes(q)) : list;
  }, [state?.branches, query]);

  const remoteBranches = useMemo(() => {
    const list = state?.remoteBranches ?? [];
    const q = query.trim().toLowerCase();
    return q
      ? list.filter((b) => `${b.remote}/${b.branch}`.toLowerCase().includes(q))
      : list;
  }, [state?.remoteBranches, query]);

  const mergeRemote = state?.remoteBranches.find(
    (ref) =>
      ref.branch === mergeTarget &&
      ref.remote === state.summary.defaultRemote,
  ) ?? state?.remoteBranches.find((ref) => ref.branch === mergeTarget);

  const removeBranch = async (name: string) => {
    const outcome = await deleteBranch(name);
    if (outcome === "notMerged") setForceDelete(name);
  };

  const chooseFolder = async () => {
    const path = await pickFolder();
    if (path) await openRepo(path);
  };

  const initializeFolder = async () => {
    const path = await pickFolder();
    if (path) await initRepo(path);
  };

  return (
    <aside
      className="flex shrink-0 flex-col border-e border-border bg-panel"
      style={{ width: sidebarWidth }}
    >
      <div className="flex h-11 items-center gap-2 px-3">
        <div className="grid size-6 place-items-center rounded-md bg-primary/15 ring-1 ring-primary/30">
          <GitBranch className="size-3.5 text-primary" />
        </div>
        <span className="text-[13px] font-semibold tracking-tight">Gitwright</span>
        <Tip label={t("sidebar.settings")}>
          <Button
            variant="ghost"
            size="icon-sm"
            className="ms-auto text-muted-foreground"
            onClick={onOpenSettings}
          >
            <Settings className="size-3.5" />
          </Button>
        </Tip>
      </div>

      <div className="px-2 pb-2">
        <Dropdown>
          <DropdownTrigger asChild>
            <button className="flex w-full items-center gap-2 rounded-md border border-border bg-card/60 px-2 py-1.5 text-start transition-colors hover:bg-accent">
              <FolderGit2 className="size-3.5 shrink-0 text-muted-foreground" />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-xs font-medium">
                  {state?.summary.name ?? t("sidebar.repo.none")}
                </span>
                <span dir="ltr" className="block truncate text-[10px] text-muted-foreground">
                  {state?.summary.root ?? t("sidebar.repo.open")}
                </span>
              </span>
              <ChevronDown className="size-3 shrink-0 text-muted-foreground" />
            </button>
          </DropdownTrigger>
          <DropdownContent align="start" className="w-60">
            <DropdownLabel>{t("sidebar.recent")}</DropdownLabel>
            {(settings?.recentRepos ?? []).length === 0 ? (
              <div className="px-2 py-1.5 text-[11px] leading-relaxed text-muted-foreground">
                {t("sidebar.noRecent")}
              </div>
            ) : (
              settings?.recentRepos.map((repo) => (
                <div key={repo.path} className="group/recent relative">
                  <DropdownItem onSelect={() => openRepo(repo.path)} className="pe-7">
                    <FolderGit2 className="size-3.5 text-muted-foreground" />
                    <span className="truncate">{repo.name}</span>
                    {state?.summary.root === repo.path ? (
                      <Check className="ms-auto size-3 text-primary" />
                    ) : null}
                  </DropdownItem>
                  <button
                    type="button"
                    aria-label={t("sidebar.removeRecent")}
                    title={t("sidebar.removeRecent")}
                    onPointerDown={(e) => e.stopPropagation()}
                    onClick={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      void removeRecent(repo.path);
                    }}
                    className="absolute end-1.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-muted-foreground/50 opacity-0 transition-opacity hover:text-destructive focus-visible:opacity-100 group-hover/recent:opacity-100"
                  >
                    <X className="size-3" />
                  </button>
                </div>
              ))
            )}
            {(settings?.recentRepos ?? []).length > 0 ? (
              <DropdownItem
                onSelect={() => void clearRecents()}
                className="text-muted-foreground"
              >
                <Trash2 className="size-3.5" /> {t("sidebar.clearRecent")}
              </DropdownItem>
            ) : null}
            <DropdownSeparator />
            <DropdownItem onSelect={chooseFolder}>
              <Plus className="size-3.5" /> {t("sidebar.openFolder")}
            </DropdownItem>
            <DropdownItem onSelect={initializeFolder}>
              <FolderPlus className="size-3.5" /> {t("common.initRepo")}
            </DropdownItem>
            <DropdownItem onSelect={() => setCloneOpen(true)}>
              <CloudDownload className="size-3.5" /> {t("clone.menu")}
            </DropdownItem>
            {state ? (
              <DropdownItem
                onSelect={() =>
                  void openPath(state.summary.root).catch((err) =>
                    toast("error", String(err)),
                  )
                }
              >
                <FolderOpen className="size-3.5" /> {t("header.openFolder")}
              </DropdownItem>
            ) : null}
          </DropdownContent>
        </Dropdown>
      </div>

      {state ? (
        <>
      <div className="flex items-center gap-1 px-3 pb-1.5 pt-1">
        <button
          onClick={() => updateLayout({ branchSectionOpen: !branchOpen })}
          aria-expanded={branchOpen}
          aria-label={t("sidebar.branches")}
          className="rounded p-0.5 text-muted-foreground hover:text-foreground"
        >
          <ChevronRight
            className={cn(
              "size-3 transition-transform",
              branchOpen && "rotate-90",
              !branchOpen && "rtl:rotate-180",
            )}
          />
        </button>
        <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
          {t("sidebar.branches")}
        </span>
        <span className="text-[10px] text-muted-foreground/50">
          {state?.branches.length ?? 0}
        </span>
        <Tip label={t("sidebar.newBranch")}>
          <Button
            variant="ghost"
            size="icon-sm"
            className="ms-auto size-5 text-muted-foreground"
            onClick={() => setNewBranchOpen(true)}
            disabled={!state}
          >
            <Plus className="size-3" />
          </Button>
        </Tip>
      </div>

      {branchOpen ? (
      <div className="px-2 pb-1">
        <div className="relative">
          <Search className="pointer-events-none absolute start-2 top-1/2 size-3 -translate-y-1/2 text-muted-foreground/60" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("sidebar.filter")}
            className="h-6 ps-6 text-[11px]"
          />
        </div>
      </div>

      ) : null}

      <div
        className={cn(
          "overflow-y-auto px-2 pb-2",
          branchOpen ? "min-h-0 flex-1" : "min-h-0 flex-1",
        )}
        hidden={!branchOpen}
      >
        {branches.map((branch) => (
          <div
            key={branch.name}
            className={cn(
              "group flex items-center gap-1.5 rounded-md px-1.5 py-1 text-[11.5px]",
              branch.isHead
                ? "bg-primary/10 text-foreground"
                : "text-muted-foreground hover:bg-accent/70 hover:text-foreground",
            )}
          >
            <button
              className="flex min-w-0 flex-1 items-center gap-1.5 text-start"
              onClick={() => !branch.isHead && switchBranch(branch.name)}
              title={branch.subject}
              disabled={!!busy}
            >
              <GitBranch
                className={cn("size-3 shrink-0", branch.isHead ? "text-primary" : "opacity-60")}
              />
              <span className="truncate">{branch.name}</span>
              {branch.name === state?.summary.defaultBranch ? (
                <span className="shrink-0 rounded border border-border px-1 text-[8.5px] uppercase tracking-wide text-muted-foreground/60">
                  {t("sidebar.defaultBadge")}
                </span>
              ) : null}
            </button>
            {!branch.isHead ? (
              <div className="hidden items-center gap-0.5 group-hover:flex">
                <Tip
                  label={t("sidebar.merge", {
                    name: branch.name,
                    branch: state?.summary.branch ?? "",
                  })}
                >
                  <button
                    className="rounded p-0.5 text-muted-foreground hover:bg-primary/15 hover:text-primary"
                    onClick={() => {
                      setMergeTarget(branch.name);
                      setMergeNoFf(true);
                      setMergeMessage("");
                      setMergeDelete(true);
                      setMergeDeleteRemote(true);
                    }}
                    disabled={!!busy}
                  >
                    <GitMerge className="size-3" />
                  </button>
                </Tip>
                <Tip label={t("sidebar.renameBranch", { name: branch.name })}>
                  <button
                    className="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
                    onClick={() => {
                      setRenameFrom(branch.name);
                      setRenameTo(branch.name);
                    }}
                    disabled={!!busy}
                  >
                    <Pencil className="size-3" />
                  </button>
                </Tip>
                <Tip label={t("sidebar.deleteBranch", { name: branch.name })}>
                  <button
                    className="rounded p-0.5 text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
                    onClick={() => void removeBranch(branch.name)}
                    disabled={!!busy}
                  >
                    <Trash2 className="size-3" />
                  </button>
                </Tip>
              </div>
            ) : null}
          </div>
        ))}
        {state && branches.length === 0 ? (
          <p className="px-2 py-3 text-[11px] text-muted-foreground">{t("sidebar.noBranches")}</p>
        ) : null}

        {state && state.remoteBranches.length > 0 ? (
          <div className="mt-2 border-t border-border/60 pt-1">
            <div className="flex items-center gap-1 px-1.5 pb-1">
              <button
                onClick={() => updateLayout({ remoteSectionOpen: !remoteOpen })}
                aria-expanded={remoteOpen}
                aria-label={t("sidebar.remoteBranches")}
                className="rounded p-0.5 text-muted-foreground hover:text-foreground"
              >
                <ChevronRight
                  className={cn(
                    "size-3 transition-transform",
                    remoteOpen && "rotate-90",
                    !remoteOpen && "rtl:rotate-180",
                  )}
                />
              </button>
              <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                {t("sidebar.remoteBranches")}
              </span>
              <span className="text-[10px] text-muted-foreground/50">
                {state.remoteBranches.length}
              </span>
            </div>

            {remoteOpen ? (
              <>
                {remoteBranches.map((branch) => (
                  <div
                    key={`${branch.remote}/${branch.branch}`}
                    className="group flex items-center gap-1.5 rounded-md px-1.5 py-1 text-[11.5px] text-muted-foreground hover:bg-accent/70 hover:text-foreground"
                  >
                    <button
                      className="flex min-w-0 flex-1 items-center gap-1.5 text-start disabled:opacity-50"
                      onClick={() => checkoutRemoteBranch(branch.remote, branch.branch)}
                      title={branch.subject}
                      disabled={!!busy}
                    >
                      <Cloud className="size-3 shrink-0 opacity-60" />
                      <span className="truncate">
                        {branch.remote}/{branch.branch}
                      </span>
                      {branch.hasLocal ? (
                        <span className="shrink-0 rounded border border-border px-1 text-[8.5px] uppercase tracking-wide text-muted-foreground/60">
                          {t("sidebar.localBadge")}
                        </span>
                      ) : null}
                    </button>
                    <Tip
                      label={t("sidebar.deleteRemoteBranch", {
                        name: `${branch.remote}/${branch.branch}`,
                      })}
                    >
                      <button
                        className="hidden rounded p-0.5 text-muted-foreground hover:bg-destructive/15 hover:text-destructive group-hover:block"
                        onClick={() => setRemoteDelete(branch)}
                        disabled={!!busy}
                      >
                        <Trash2 className="size-3" />
                      </button>
                    </Tip>
                  </div>
                ))}
                {remoteBranches.length === 0 ? (
                  <p className="px-2 py-2 text-[11px] text-muted-foreground">
                    {t("sidebar.noBranches")}
                  </p>
                ) : null}
              </>
            ) : null}
          </div>
        ) : null}
      </div>


      <div className="border-t border-border px-2 py-1.5">
        <div className="flex items-center gap-1 px-1 pb-1">
          <button
            onClick={() => updateLayout({ stashSectionOpen: !stashOpen })}
            aria-expanded={stashOpen}
            aria-label={t("sidebar.stashes")}
            className="rounded p-0.5 text-muted-foreground hover:text-foreground"
          >
            <ChevronRight
              className={cn(
                "size-3 transition-transform",
                stashOpen && "rotate-90",
                !stashOpen && "rtl:rotate-180",
              )}
            />
          </button>
          <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
            {t("sidebar.stashes")}
          </span>
          <span className="text-[10px] text-muted-foreground/50">{stashes.length}</span>
          <Tip label={t("sidebar.stashAll")}>
            <Button
              variant="ghost"
              size="icon-sm"
              className="ms-auto size-5 text-muted-foreground"
              onClick={stashPush}
              disabled={!state || dirtyCount === 0 || !!busy}
            >
              <Archive className="size-3" />
            </Button>
          </Tip>
        </div>
        <div className="max-h-32 overflow-y-auto" hidden={!stashOpen}>
          {stashes.length === 0 ? (
            <p className="px-1 py-1 text-[10.5px] text-muted-foreground/60">
              {t("sidebar.noStashes")}
            </p>
          ) : (
            stashes.map((stash) => (
              <div
                key={stash.refName}
                className="group flex items-center gap-1 rounded px-1 py-0.5 text-[10.5px] text-muted-foreground hover:bg-accent/60"
                title={stash.message}
              >
                <span className="shrink-0 font-mono text-[9.5px] text-muted-foreground/60">
                  {stash.refName}
                </span>
                <span className="min-w-0 flex-1 truncate">{stash.message}</span>
                <Tip label={t("sidebar.apply")}>
                  <button
                    className="hidden rounded p-0.5 hover:text-foreground group-hover:block"
                    onClick={() => stashApply(stash.index)}
                    disabled={!!busy}
                  >
                    <RotateCcw className="size-3" />
                  </button>
                </Tip>
                <Tip label={t("sidebar.pop")}>
                  <button
                    className="hidden rounded p-0.5 hover:text-foreground group-hover:block"
                    onClick={() => stashPop(stash.index)}
                    disabled={!!busy}
                  >
                    <ArrowUp className="size-3" />
                  </button>
                </Tip>
                <Tip label={t("sidebar.drop")}>
                  <button
                    className="hidden rounded p-0.5 hover:text-destructive group-hover:block"
                    onClick={() => setDropTarget(stash)}
                    disabled={!!busy}
                  >
                    <Trash2 className="size-3" />
                  </button>
                </Tip>
              </div>
            ))
          )}
        </div>
      </div>

      <div className="border-t border-border px-3 py-2">
        <p dir="ltr" className="truncate text-start font-mono text-[10px] text-muted-foreground/60">
          {state?.summary.remoteUrl ?? t("sidebar.localOnly")}
        </p>
      </div>
        </>
      ) : null}

      <CloneDialog open={cloneOpen} onOpenChange={setCloneOpen} />

      <Dialog open={newBranchOpen} onOpenChange={setNewBranchOpen}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>{t("sidebar.branchDialog.title")}</DialogTitle>
            <DialogDescription>
              {t("sidebar.branchDialog.desc", { branch: state?.summary.branch ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              const ok = await createBranch(branchName.trim(), true);
              if (ok) {
                setBranchName("");
                setNewBranchOpen(false);
              }
            }}
            className="space-y-3"
          >
            <div className="space-y-1.5">
              <Label htmlFor="branch-name">{t("sidebar.branchDialog.name")}</Label>
              <Input
                id="branch-name"
                autoFocus
                value={branchName}
                onChange={(e) => setBranchName(e.target.value)}
                placeholder={t("sidebar.branchDialog.placeholder")}
                className="font-mono"
              />
            </div>
            <DialogFooter>
              <Button type="button" variant="ghost" onClick={() => setNewBranchOpen(false)}>
                {t("common.cancel")}
              </Button>
              <Button type="submit" disabled={!branchName.trim() || !!busy}>
                {t("sidebar.branchDialog.create")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>

      <Dialog
        open={forceDelete !== null}
        onOpenChange={(open) => !open && setForceDelete(null)}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              {t("sidebar.forceDelete.title")}
            </DialogTitle>
            <DialogDescription className="break-words">
              {t("sidebar.forceDelete.body", { name: forceDelete ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setForceDelete(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={!!busy}
              onClick={() => {
                const name = forceDelete;
                setForceDelete(null);
                if (name) void deleteBranch(name, true);
              }}
            >
              {t("sidebar.forceDelete.confirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        open={renameFrom !== null}
        onOpenChange={(v) => !v && setRenameFrom(null)}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>{t("sidebar.renameDialog.title")}</DialogTitle>
            <DialogDescription>
              {t("sidebar.renameDialog.desc", { name: renameFrom ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (!renameFrom) return;
              const ok = await renameBranch(renameFrom, renameTo.trim());
              if (ok) setRenameFrom(null);
            }}
            className="space-y-3"
          >
            <div className="space-y-1.5">
              <Label htmlFor="branch-rename">{t("sidebar.renameDialog.name")}</Label>
              <Input
                id="branch-rename"
                autoFocus
                value={renameTo}
                onChange={(e) => setRenameTo(e.target.value)}
                className="font-mono"
              />
            </div>
            <DialogFooter>
              <Button type="button" variant="ghost" onClick={() => setRenameFrom(null)}>
                {t("common.cancel")}
              </Button>
              <Button
                type="submit"
                disabled={!renameTo.trim() || renameTo.trim() === renameFrom || !!busy}
              >
                {t("sidebar.renameDialog.rename")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>

      <Dialog
        open={mergeTarget !== null}
        onOpenChange={(v) => !v && setMergeTarget(null)}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>{t("sidebar.mergeDialog.title")}</DialogTitle>
            <DialogDescription>
              {t("sidebar.mergeDialog.desc", {
                name: mergeTarget ?? "",
                branch: state?.summary.branch ?? "",
              })}
            </DialogDescription>
          </DialogHeader>
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (!mergeTarget) return;
              const target = mergeTarget;
              const result = await mergeBranch(
                target,
                mergeNoFf,
                mergeMessage.trim() || null,
                mergeDelete,
              );
              if (result) {
                setMergeTarget(null);
                setMergeMessage("");
              }
              // Only a finished merge touches the remote; a stopped one is
              // resolved first. A failed push must not undo the merge.
              if (result && result.conflicts === 0 && mergeDeleteRemote && mergeRemote) {
                await deleteRemoteBranch(mergeRemote.remote, target);
              }
            }}
            className="space-y-3"
          >
            <div className="space-y-1.5">
              <Label htmlFor="merge-message">{t("sidebar.mergeDialog.message")}</Label>
              <Input
                id="merge-message"
                value={mergeMessage}
                onChange={(e) => setMergeMessage(e.target.value)}
                placeholder={t("sidebar.mergeDialog.messagePlaceholder")}
              />
            </div>
            <div
              className="space-y-1 rounded-md border border-border bg-card/40 px-2.5 py-2"
              title={t("sidebar.mergeDialog.noFfTip")}
            >
              <div className="flex items-center justify-between gap-3">
                <span className="text-[11.5px] text-foreground/90">
                  {t("sidebar.mergeDialog.noFf")}
                </span>
                <Switch
                  checked={mergeNoFf}
                  onCheckedChange={setMergeNoFf}
                  disabled={!!busy}
                />
              </div>
              <p className="text-[10px] leading-relaxed text-muted-foreground">
                {t(
                  mergeNoFf
                    ? "sidebar.mergeDialog.noFfOn"
                    : "sidebar.mergeDialog.noFfOff",
                )}
              </p>
            </div>
            <div className="space-y-1 rounded-md border border-border bg-card/40 px-2.5 py-2">
              <div className="flex items-center justify-between gap-3">
                <span className="text-[11.5px] text-foreground/90">
                  {t("sidebar.mergeDialog.deleteBranch", { name: mergeTarget ?? "" })}
                </span>
                <Switch
                  checked={mergeDelete}
                  onCheckedChange={setMergeDelete}
                  disabled={!!busy}
                />
              </div>
              <p className="text-[10px] leading-relaxed text-muted-foreground">
                {t("sidebar.mergeDialog.deleteHint")}
              </p>
            </div>
            {mergeRemote ? (
              <div className="space-y-1 rounded-md border border-destructive/25 bg-destructive/[0.04] px-2.5 py-2">
                <div className="flex items-center justify-between gap-3">
                  <span className="text-[11.5px] text-foreground/90">
                    {t("sidebar.mergeDialog.deleteRemote", {
                      name: `${mergeRemote.remote}/${mergeRemote.branch}`,
                    })}
                  </span>
                  <Switch
                    checked={mergeDeleteRemote}
                    onCheckedChange={setMergeDeleteRemote}
                    disabled={!!busy}
                  />
                </div>
                <p className="text-[10px] leading-relaxed text-muted-foreground">
                  {t("sidebar.mergeDialog.deleteRemoteHint")}
                </p>
              </div>
            ) : null}
            <p className="text-[10px] leading-relaxed text-muted-foreground">
              {t("sidebar.mergeDialog.conflictHint")}
            </p>
            <DialogFooter>
              <Button type="button" variant="ghost" onClick={() => setMergeTarget(null)}>
                {t("common.cancel")}
              </Button>
              <Button type="submit" disabled={!!busy} className="gap-1.5">
                <GitMerge className="size-3.5" />
                {t("sidebar.mergeDialog.merge")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>

      <Dialog
        open={remoteDelete !== null}
        onOpenChange={(v) => !v && setRemoteDelete(null)}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              {t("sidebar.deleteRemoteDialog.title")}
            </DialogTitle>
            <DialogDescription className="break-words">
              {t("sidebar.deleteRemoteDialog.desc", {
                name: remoteDelete ? `${remoteDelete.remote}/${remoteDelete.branch}` : "",
              })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setRemoteDelete(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={!!busy}
              onClick={() => {
                if (remoteDelete) {
                  deleteRemoteBranch(remoteDelete.remote, remoteDelete.branch);
                }
                setRemoteDelete(null);
              }}
            >
              {t("common.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={!!dropTarget} onOpenChange={(v) => !v && setDropTarget(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              {t("sidebar.dropTitle")}
            </DialogTitle>
            <DialogDescription className="break-words">
              {dropTarget?.refName} — {dropTarget?.message}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setDropTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={!!busy}
              onClick={() => {
                if (dropTarget) stashDrop(dropTarget.index);
                setDropTarget(null);
              }}
            >
              {t("sidebar.drop")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </aside>
  );
}

export const Sidebar = memo(SidebarBase);
