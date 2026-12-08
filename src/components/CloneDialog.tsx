import { useEffect, useMemo, useState } from "react";
import { open as openFolder } from "@tauri-apps/plugin-dialog";
import { Channel } from "@tauri-apps/api/core";
import { CloudDownload, FolderOpen, Loader2, RefreshCw, X } from "lucide-react";
import { useStore } from "@/lib/store";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import type { RemoteBranch } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

/** "https://host/owner/repo.git" -> "repo" */
export function folderNameFromUrl(url: string) {
  const cleaned = url.trim().replace(/\/+$/, "").replace(/\.git$/i, "");
  const last =
    cleaned
      .split(/[/\\:]/)
      .filter(Boolean)
      .pop() ?? "";
  return last.replace(/[^A-Za-z0-9._-]+/g, "-").replace(/^[-.]+|[-.]+$/g, "");
}

export function CloneDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const openRepo = useStore((s) => s.openRepo);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();

  const [url, setUrl] = useState("");
  const [parent, setParent] = useState("");
  const [branch, setBranch] = useState("");
  const [name, setName] = useState("");
  const [nameEdited, setNameEdited] = useState(false);
  const [shallow, setShallow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [progress, setProgress] = useState<string | null>(null);
  const [branches, setBranches] = useState<RemoteBranch[]>([]);
  const [fetched, setFetched] = useState(false);
  const [fetching, setFetching] = useState(false);
  const [fetchError, setFetchError] = useState<string | null>(null);
  const [percent, setPercent] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setUrl("");
    setParent("");
    setBranch("");
    setName("");
    setNameEdited(false);
    setShallow(false);
    setError(null);
    setBusy(false);
    setCancelling(false);
    setProgress(null);
    setPercent(null);
    setBranches([]);
    setFetched(false);
    setFetching(false);
    setFetchError(null);
  }, [open]);

  const derived = useMemo(() => folderNameFromUrl(url), [url]);
  const folder = nameEdited ? name : derived;
  const destination = parent && folder ? `${parent.replace(/\/+$/, "")}/${folder}` : "";

  const fetchBranches = async () => {
    if (!url.trim()) {
      setFetchError(t("clone.fetchNeedsUrl"));
      return;
    }
    setFetching(true);
    setFetchError(null);
    try {
      const list = await api.remoteBranches(url.trim());
      setBranches(list);
      setFetched(true);
    } catch (err) {
      setBranches([]);
      setFetched(false);
      setFetchError(errorText(err));
    } finally {
      setFetching(false);
    }
  };

  const chooseParent = async () => {
    const selected = await openFolder({
      directory: true,
      multiple: false,
      title: t("clone.chooseFolder"),
    });
    if (typeof selected === "string") setParent(selected);
  };

  const submit = async () => {
    if (!url.trim() || !folder.trim() || !parent) {
      setError(t("clone.noFolder"));
      return;
    }
    setBusy(true);
    setError(null);
    setProgress(null);
    setPercent(null);
    setCancelling(false);

    const channel = new Channel<string>();
    channel.onmessage = (line) => {
      setProgress(line);
      const match = /(\d{1,3})%/.exec(line);
      if (match) setPercent(Math.min(100, Number(match[1])));
    };

    try {
      await api.cloneRepo(
        url.trim(),
        destination,
        shallow ? 1 : null,
        branch.trim() || null,
        channel,
      );
      toast("success", t("clone.done", { name: folder }));
      onOpenChange(false);
      await openRepo(destination);
    } catch (err) {
      const message = errorText(err);
      if (/cancel/i.test(message)) {
        setError(t("clone.cancelled"));
        setProgress(null);
        setPercent(null);
      } else {
        setError(message);
      }
    } finally {
      setBusy(false);
      setCancelling(false);
    }
  };

  const cancelClone = async () => {
    setCancelling(true);
    try {
      await api.cancelClone();
    } catch {
      /* the running command reports the cancellation */
    }
  };

  const canSubmit = url.trim().length > 0 && folder.trim().length > 0 && !!parent && !busy;

  return (
    <Dialog
      open={open}
      onOpenChange={(value) => {
        if (!busy) onOpenChange(value);
      }}
    >
      <DialogContent
        className="max-w-lg max-h-[85vh] overflow-y-auto"
        onEscapeKeyDown={(event) => {
          if (busy) event.preventDefault();
        }}
        onPointerDownOutside={(event) => {
          if (busy) event.preventDefault();
        }}
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <CloudDownload className="size-4 text-primary" />
            {t("clone.title")}
          </DialogTitle>
          <DialogDescription>{t("clone.desc")}</DialogDescription>
        </DialogHeader>

        <div className="space-y-3">
          <Field label={t("clone.url")}>
            <Input
              value={url}
              onChange={(e) => {
                setUrl(e.target.value);
                setBranches([]);
                setFetched(false);
                setFetchError(null);
              }}
              placeholder={t("clone.urlPlaceholder")}
              spellCheck={false}
              autoFocus
              disabled={busy}
              className="font-mono text-[12px]"
            />
          </Field>

          <Field label={t("clone.branch")} hint={t("clone.branchHint")}>
            <div className="flex items-center gap-1.5">
              <Input
                value={branch}
                onChange={(e) => setBranch(e.target.value)}
                placeholder={t("clone.branchPlaceholder")}
                spellCheck={false}
                disabled={busy}
                className="flex-1 font-mono text-[12px]"
              />
              <Button
                variant="outline"
                size="sm"
                className="shrink-0 gap-1.5"
                onClick={fetchBranches}
                disabled={fetching || busy}
              >
                {fetching ? (
                  <Loader2 className="size-3.5 animate-spin" />
                ) : (
                  <RefreshCw className="size-3.5" />
                )}
                {fetching ? t("clone.fetching") : t("clone.fetch")}
              </Button>
            </div>

            {branches.length > 0 ? (
              <Select
                value={branches.some((b) => b.name === branch) ? branch : "none"}
                onValueChange={(value) => setBranch(value === "none" ? "" : value)}
                disabled={busy}
              >
                <SelectTrigger className="font-mono">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="none">{t("clone.pickBranch")}</SelectItem>
                  {branches.map((b) => (
                    <SelectItem key={b.name} value={b.name}>
                      {b.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            ) : null}

            {fetchError ? (
              <p className="break-words text-[10px] leading-relaxed text-destructive">
                {fetchError}
              </p>
            ) : null}

            {fetched ? (
              <p
                className={
                  branches.length > 0
                    ? "text-[10px] text-muted-foreground"
                    : "text-[10px] text-warning"
                }
              >
                {t("clone.branchesFound", { count: branches.length })}
              </p>
            ) : null}
          </Field>

          <Field label={t("clone.parent")}>
            <div className="flex items-center gap-1.5">
              <Input
                value={parent}
                readOnly
                placeholder="/home/user/projects"
                spellCheck={false}
                className="font-mono text-[12px]"
              />
              <Button
                variant="outline"
                size="sm"
                className="shrink-0 gap-1.5"
                onClick={chooseParent}
                disabled={busy}
              >
                <FolderOpen className="size-3.5" />
                {t("clone.chooseFolder")}
              </Button>
            </div>
          </Field>

          <Field label={t("clone.folderName")}>
            <Input
              value={folder}
              onChange={(e) => {
                setName(e.target.value);
                setNameEdited(true);
              }}
              placeholder={derived || "repo"}
              spellCheck={false}
              disabled={busy}
              className="font-mono text-[12px]"
            />
          </Field>

          {destination ? (
            <p
              dir="ltr"
              className="truncate rounded-md border border-border bg-background/50 px-2 py-1.5 text-start font-mono text-[10.5px] text-muted-foreground"
            >
              {destination}
            </p>
          ) : null}

          <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
            <div className="pe-3">
              <p className="text-[12px] font-medium">{t("clone.shallow")}</p>
              <p className="text-[10.5px] text-muted-foreground">{t("clone.shallowHint")}</p>
            </div>
            <Switch checked={shallow} onCheckedChange={setShallow} disabled={busy} />
          </div>

          {busy ? (
            <div className="rounded-md border border-border bg-background/40 px-2.5 py-2">
              <div className="flex items-center gap-2">
                <Loader2 className="size-3.5 shrink-0 animate-spin text-primary" />
                <span
                  dir="ltr"
                  className="min-w-0 flex-1 truncate text-start font-mono text-[10.5px] text-muted-foreground"
                >
                  {progress ?? t("clone.cloning")}
                </span>
                {percent !== null ? (
                  <span className="shrink-0 font-mono text-[10.5px] text-foreground/80">
                    {percent}%
                  </span>
                ) : null}
              </div>
              {percent !== null ? (
                <div className="mt-2 h-1 overflow-hidden rounded-full bg-muted">
                  <div
                    className="h-full rounded-full bg-primary transition-[width] duration-150"
                    style={{ width: `${percent}%` }}
                  />
                </div>
              ) : null}
            </div>
          ) : (
            <p className="text-[10.5px] text-muted-foreground/70">{t("clone.hint")}</p>
          )}

          {error ? (
            <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[11px] leading-relaxed text-destructive">
              {error}
            </p>
          ) : null}
        </div>

        <DialogFooter>
          {busy ? (
            <Button
              variant="outline"
              onClick={cancelClone}
              disabled={cancelling}
              className="gap-1.5"
            >
              {cancelling ? (
                <Loader2 className="size-3.5 animate-spin" />
              ) : (
                <X className="size-3.5" />
              )}
              {t("clone.cancel")}
            </Button>
          ) : (
            <>
              <Button variant="ghost" onClick={() => onOpenChange(false)}>
                {t("common.cancel")}
              </Button>
              <Button onClick={submit} disabled={!canSubmit} className="gap-1.5">
                <CloudDownload className="size-3.5" />
                {t("clone.button")}
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
