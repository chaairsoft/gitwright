import { memo, useCallback, useEffect, useState, type ReactNode } from "react";
import {
  ChevronRight,
  ExternalLink,
  Eye,
  EyeOff,
  File,
  FilePlus2,
  Folder,
  FolderPlus,
  Loader2,
  Pencil,
  RefreshCw,
  Save,
  Trash2,
} from "lucide-react";
import { openPath } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import type { DirEntry, DirListing, FileText } from "@/lib/types";
import { cn } from "@/lib/utils";
import { CodeEditor } from "@/components/CodeEditor";
import { Button } from "@/components/ui/button";
import { Input, Label } from "@/components/ui/input";
import { Tip } from "@/components/ui/tooltip";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

type Prompt =
  | { kind: "file" | "folder"; parent: string; value: string }
  | { kind: "rename"; path: string; value: string };

function joinPath(parent: string, name: string) {
  const trimmed = name.trim().replace(/^\/+/, "");
  return parent ? `${parent}/${trimmed}` : trimmed;
}

function FilesPanelBase() {
  const root = useStore((s) => s.state?.summary.root ?? null);
  const writeFile = useStore((s) => s.writeFile);
  const createDir = useStore((s) => s.createDir);
  const renamePath = useStore((s) => s.renamePath);
  const deletePath = useStore((s) => s.deletePath);
  const busy = useStore((s) => s.busy);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();

  const [children, setChildren] = useState<Record<string, DirListing>>({});
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [selectedDir, setSelectedDir] = useState("");
  const [showIgnored, setShowIgnored] = useState(false);
  const [treeLoading, setTreeLoading] = useState(false);

  const [file, setFile] = useState<FileText | null>(null);
  const [draft, setDraft] = useState("");
  const [dirty, setDirty] = useState(false);
  const [fileLoading, setFileLoading] = useState(false);

  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<string | null>(null);
  const [pendingPath, setPendingPath] = useState<string | null>(null);

  const loadDir = useCallback(
    async (path: string, includeIgnored: boolean) => {
      if (!root) return;
      const listing = await api.listDir(root, path || null, includeIgnored);
      setChildren((current) => ({ ...current, [path]: listing }));
    },
    [root],
  );

  // A different repository is a different tree and a different file.
  useEffect(() => {
    setChildren({});
    setExpanded(new Set());
    setSelectedDir("");
    setFile(null);
    setDraft("");
    setDirty(false);
    setPrompt(null);
    setDeleteTarget(null);
    setPendingPath(null);
    if (root) {
      setTreeLoading(true);
      void loadDir("", showIgnored)
        .catch((err) => toast("error", errorText(err)))
        .finally(() => setTreeLoading(false));
    }
  }, [root, loadDir, toast]);

  const refreshTree = useCallback(async () => {
    const paths = ["", ...expanded];
    await Promise.all(
      // A folder can disappear between two refreshes; that is not an error.
      paths.map((path) => loadDir(path, showIgnored).catch(() => undefined)),
    );
  }, [expanded, loadDir, showIgnored]);

  /** Collapses the tree after paths moved: stale entries would fail to load. */
  const resetTree = useCallback(async () => {
    setExpanded(new Set());
    setSelectedDir("");
    setChildren({});
    await loadDir("", showIgnored).catch((err) => toast("error", errorText(err)));
  }, [loadDir, showIgnored, toast]);

  const loadFile = useCallback(
    async (path: string) => {
      if (!root) return;
      setFileLoading(true);
      try {
        const data = await api.readFile(root, path);
        setFile(data);
        setDraft(data.text);
        setDirty(false);
      } catch (err) {
        toast("error", errorText(err));
      } finally {
        setFileLoading(false);
      }
    },
    [root, toast],
  );

  const openFile = (path: string) => {
    if (dirty && file && file.path !== path) {
      setPendingPath(path);
      return;
    }
    // New files land next to the one being read, not at the last clicked folder.
    const cut = path.lastIndexOf("/");
    setSelectedDir(cut === -1 ? "" : path.slice(0, cut));
    void loadFile(path);
  };

  const toggleDir = async (entry: DirEntry) => {
    setSelectedDir(entry.path);
    const next = new Set(expanded);
    if (next.has(entry.path)) {
      next.delete(entry.path);
    } else {
      next.add(entry.path);
      if (!children[entry.path]) {
        try {
          await loadDir(entry.path, showIgnored);
        } catch (err) {
          toast("error", errorText(err));
        }
      }
    }
    setExpanded(next);
  };

  const toggleIgnored = async () => {
    const next = !showIgnored;
    setShowIgnored(next);
    setChildren({});
    setSelectedDir("");
    await Promise.all(
      ["", ...expanded].map((path) =>
        loadDir(path, next).catch(() => undefined),
      ),
    );
  };

  const openExternal = (path: string) => {
    if (!root) return;
    void openPath(`${root}/${path}`).catch((err) =>
      toast("error", String(err)),
    );
  };

  const save = async () => {
    if (!file || !dirty || file.binary || file.truncated) return;
    const ok = await writeFile(file.path, draft);
    if (ok) {
      setFile({ ...file, text: draft, size: draft.length });
      setDirty(false);
    }
  };

  const closeFile = () => {
    setFile(null);
    setDraft("");
    setDirty(false);
  };

  const submitPrompt = async () => {
    if (!prompt) return;
    if (prompt.kind === "rename") {
      const next = prompt.value.trim();
      if (!next || next === prompt.path) return;
      const ok = await renamePath(prompt.path, next);
      if (!ok) return;
      // Follow the rename, including a folder that contains the open file.
      if (
        file &&
        (file.path === prompt.path || file.path.startsWith(`${prompt.path}/`))
      ) {
        setFile({ ...file, path: next + file.path.slice(prompt.path.length) });
      }
      setPrompt(null);
      await resetTree();
      return;
    }

    const name = prompt.value.trim();
    if (!name) return;
    const target = joinPath(prompt.parent, name);
    if (prompt.kind === "file") {
      const ok = await writeFile(target, "");
      if (!ok) return;
      setPrompt(null);
      await refreshTree();
      await loadFile(target);
    } else {
      const ok = await createDir(target);
      if (!ok) return;
      setPrompt(null);
      setExpanded((current) => new Set(current).add(prompt.parent));
      await refreshTree();
      setSelectedDir(target);
    }
  };

  const confirmDelete = async () => {
    if (!deleteTarget) return;
    const target = deleteTarget;
    const ok = await deletePath(target);
    setDeleteTarget(null);
    if (!ok) return;
    if (
      file &&
      (file.path === target || file.path.startsWith(`${target}/`))
    ) {
      closeFile();
    }
    setChildren((current) => {
      const next = { ...current };
      for (const key of Object.keys(next)) {
        if (key === target || key.startsWith(`${target}/`)) delete next[key];
      }
      return next;
    });
    await resetTree();
  };

  const walk = (path: string, depth: number): ReactNode[] => {
    const listing = children[path];
    const nodes = (listing?.entries ?? []).flatMap((entry) => {
        const isOpen = entry.isDir && expanded.has(entry.path);
        const row = (
          <div
            key={entry.path}
            className={cn(
              "group flex items-center gap-1 rounded-md px-1.5 py-[3px] text-[11.5px]",
              "hover:bg-accent/70",
              selectedDir === entry.path && entry.isDir
                ? "bg-primary/10 text-foreground"
                : "text-muted-foreground hover:text-foreground",
            )}
            style={{ paddingInlineStart: 6 + depth * 12 }}
          >
            <button
              type="button"
              className="flex min-w-0 flex-1 items-center gap-1.5 text-start"
              onClick={() => (entry.isDir ? void toggleDir(entry) : openFile(entry.path))}
              title={entry.path}
            >
              {entry.isDir ? (
                <>
                  <ChevronRight
                    className={cn(
                      "size-3 shrink-0 transition-transform",
                      isOpen && "rotate-90",
                      !isOpen && "rtl:rotate-180",
                    )}
                  />
                  <Folder className="size-3 shrink-0 opacity-70" />
                </>
              ) : (
                <>
                  <span className="size-3 shrink-0" />
                  <File className="size-3 shrink-0 opacity-70" />
                </>
              )}
              <span
                className={cn(
                  "truncate",
                  file?.path === entry.path && "text-foreground",
                )}
              >
                {entry.name}
              </span>
            </button>

            <div className="hidden items-center gap-0.5 group-hover:flex">
              <Tip label={t("files.renameTitle")}>
                <button
                  type="button"
                  className="rounded p-0.5 hover:bg-accent hover:text-foreground"
                  onClick={() =>
                    setPrompt({ kind: "rename", path: entry.path, value: entry.path })
                  }
                  disabled={!!busy}
                >
                  <Pencil className="size-3" />
                </button>
              </Tip>
              <Tip label={t("files.deleteTitle")}>
                <button
                  type="button"
                  className="rounded p-0.5 hover:bg-destructive/15 hover:text-destructive"
                  onClick={() => setDeleteTarget(entry.path)}
                  disabled={!!busy}
                >
                  <Trash2 className="size-3" />
                </button>
              </Tip>
            </div>
          </div>
        );
        return isOpen ? [row, ...walk(entry.path, depth + 1)] : [row];
      });

    if (listing?.truncated) {
      nodes.push(
        <p
          key={`${path}:truncated`}
          className="px-2 py-1 text-[10px] text-warning"
          style={{ paddingInlineStart: 6 + depth * 12 }}
        >
          {t("files.truncatedList", {
            shown: listing.entries.length,
            total: listing.total,
          })}
        </p>,
      );
    }
    return nodes;
  };

  const rows = walk("", 0);

  const readOnly = !!file && (file.binary || file.truncated);
  const folderLabel = selectedDir || t("files.root");

  return (
    <div className="flex min-h-0 flex-1">
      <aside className="flex w-64 shrink-0 flex-col border-e border-border">
        <div className="flex h-9 shrink-0 items-center gap-1 border-b border-border px-2">
          <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
            {t("files.title")}
          </span>
          <span className="min-w-0 flex-1 truncate text-[10px] text-muted-foreground/50">
            {folderLabel}
          </span>
          <Tip label={t("files.newFile")}>
            <Button
              variant="ghost"
              size="icon-sm"
              className="size-5 text-muted-foreground"
              onClick={() =>
                setPrompt({ kind: "file", parent: selectedDir, value: "" })
              }
              disabled={!!busy}
            >
              <FilePlus2 className="size-3" />
            </Button>
          </Tip>
          <Tip label={t("files.newFolder")}>
            <Button
              variant="ghost"
              size="icon-sm"
              className="size-5 text-muted-foreground"
              onClick={() =>
                setPrompt({ kind: "folder", parent: selectedDir, value: "" })
              }
              disabled={!!busy}
            >
              <FolderPlus className="size-3" />
            </Button>
          </Tip>
          <Tip
            label={t(showIgnored ? "files.hideIgnored" : "files.showIgnored")}
          >
            <Button
              variant="ghost"
              size="icon-sm"
              className={cn(
                "size-5",
                showIgnored ? "text-primary" : "text-muted-foreground",
              )}
              aria-pressed={showIgnored}
              onClick={() => void toggleIgnored()}
              disabled={!!busy || treeLoading}
            >
              {showIgnored ? (
                <Eye className="size-3" />
              ) : (
                <EyeOff className="size-3" />
              )}
            </Button>
          </Tip>
          <Tip label={t("common.refresh")}>
            <Button
              variant="ghost"
              size="icon-sm"
              className="size-5 text-muted-foreground"
              onClick={() => void refreshTree()}
              disabled={!!busy}
            >
              <RefreshCw className="size-3" />
            </Button>
          </Tip>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto p-1">
          {treeLoading ? (
            <p className="px-2 py-3 text-[11px] text-muted-foreground">
              {t("common.loading")}
            </p>
          ) : rows.length === 0 ? (
            <p className="px-2 py-3 text-[11px] text-muted-foreground">
              {t("files.empty")}
            </p>
          ) : (
            rows
          )}
        </div>
      </aside>

      <section className="flex min-w-0 flex-1 flex-col">
        {file ? (
          <>
            <div className="flex h-9 shrink-0 items-center gap-2 border-b border-border px-3">
              <span dir="ltr" className="min-w-0 truncate font-mono text-[11.5px]">
                {file.path}
              </span>
              {dirty ? (
                <span className="shrink-0 rounded bg-warning/15 px-1 text-[9px] uppercase tracking-wide text-warning">
                  {t("files.unsaved")}
                </span>
              ) : null}
              {readOnly ? (
                <span className="shrink-0 rounded border border-border px-1 text-[9px] uppercase tracking-wide text-muted-foreground">
                  {t("files.readOnly")}
                </span>
              ) : null}
              <span className="ms-auto shrink-0 text-[10px] text-muted-foreground/60">
                {file.size.toLocaleString()} B
              </span>
              <Tip label={t("files.openExternal")}>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  className="size-6 text-muted-foreground"
                  onClick={() => openExternal(file.path)}
                >
                  <ExternalLink className="size-3" />
                </Button>
              </Tip>
              <Button
                size="sm"
                className="h-6 gap-1.5"
                onClick={() => void save()}
                disabled={!dirty || readOnly || !!busy}
              >
                {busy === t("busy.savingFile", { name: file.path }) ? (
                  <Loader2 className="size-3 animate-spin" />
                ) : (
                  <Save className="size-3" />
                )}
                {t("files.save")}
              </Button>
            </div>

            {file.binary ? (
              <div className="flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
                <p className="text-[11.5px] text-muted-foreground">
                  {t("files.binary")}
                </p>
                <Button
                  variant="outline"
                  size="sm"
                  className="gap-1.5"
                  onClick={() => openExternal(file.path)}
                >
                  <ExternalLink className="size-3" />
                  {t("files.openExternal")}
                </Button>
              </div>
            ) : (
              <>
                {file.truncated ? (
                  <p className="border-b border-border px-3 py-1.5 text-[10.5px] text-warning">
                    {t("files.truncated")}
                  </p>
                ) : null}
                <CodeEditor
                  key={file.path}
                  path={file.path}
                  value={draft}
                  readOnly={file.truncated}
                  onChange={(text) => {
                    setDraft(text);
                    setDirty(text !== file.text);
                  }}
                  onSave={() => void save()}
                />
              </>
            )}
          </>
        ) : (
          <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center">
            {fileLoading ? (
              <Loader2 className="size-4 animate-spin text-muted-foreground" />
            ) : null}
            <p className="text-[12px] text-muted-foreground">{t("files.select")}</p>
            <p className="text-[10.5px] text-muted-foreground/60">
              {t("files.selectedFolder", { path: folderLabel })}
            </p>
          </div>
        )}
      </section>

      <Dialog open={!!prompt} onOpenChange={(open) => !open && setPrompt(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>
              {prompt?.kind === "rename"
                ? t("files.renameTitle")
                : prompt?.kind === "folder"
                  ? t("files.newFolderTitle")
                  : t("files.newFileTitle")}
            </DialogTitle>
            <DialogDescription className="break-words">
              {prompt?.kind === "rename"
                ? prompt.path
                : t("files.inFolder", { path: prompt?.parent || t("files.root") })}
            </DialogDescription>
          </DialogHeader>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void submitPrompt();
            }}
            className="space-y-3"
          >
            <div className="space-y-1.5">
              <Label htmlFor="files-path">
                {prompt?.kind === "rename" ? t("files.path") : t("files.name")}
              </Label>
              <Input
                id="files-path"
                autoFocus
                value={prompt?.value ?? ""}
                onChange={(e) =>
                  setPrompt((current) =>
                    current ? { ...current, value: e.target.value } : current,
                  )
                }
                className="font-mono"
                spellCheck={false}
              />
            </div>
            <DialogFooter>
              <Button type="button" variant="ghost" onClick={() => setPrompt(null)}>
                {t("common.cancel")}
              </Button>
              <Button
                type="submit"
                disabled={!prompt?.value.trim() || !!busy}
              >
                {prompt?.kind === "rename" ? t("files.renameTitle") : t("files.create")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>

      <Dialog open={!!pendingPath} onOpenChange={(open) => !open && setPendingPath(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>{t("files.discardTitle")}</DialogTitle>
            <DialogDescription className="break-words">
              {t("files.discardBody", { path: file?.path ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setPendingPath(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                const target = pendingPath;
                setPendingPath(null);
                if (target) void loadFile(target);
              }}
            >
              {t("files.discard")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={!!deleteTarget} onOpenChange={(open) => !open && setDeleteTarget(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              {t("files.deleteTitle")}
            </DialogTitle>
            <DialogDescription className="break-words">
              {t("files.deleteBody", { path: deleteTarget ?? "" })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setDeleteTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button variant="destructive" disabled={!!busy} onClick={() => void confirmDelete()}>
              {t("common.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

export const FilesPanel = memo(FilesPanelBase);
