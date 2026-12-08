import { useState, memo } from "react";
import { CheckCheck, GitMerge, Minus, Plus, Trash2 } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import type { FileStatus } from "@/lib/types";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Tip } from "@/components/ui/tooltip";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

const LETTERS: Record<string, string> = {
  M: "M",
  A: "A",
  D: "D",
  R: "R",
  C: "C",
  U: "U",
  T: "T",
  "?": "U",
};

function statusLetter(file: FileStatus) {
  if (file.conflicted) return "U";
  if (file.untracked) return "?";
  const index = file.index === "." ? " " : file.index;
  const worktree = file.worktree === "." ? " " : file.worktree;
  const code = index !== " " ? index : worktree;
  return LETTERS[code] ?? code;
}

function letterClass(letter: string) {
  switch (letter) {
    case "A":
      return "text-success";
    case "D":
      return "text-destructive";
    case "M":
      return "text-warning";
    case "R":
      return "text-primary";
    case "U":
      return "text-destructive";
    default:
      return "text-muted-foreground";
  }
}

function splitPath(path: string) {
  const idx = path.lastIndexOf("/");
  return idx === -1
    ? { dir: "", name: path }
    : { dir: path.slice(0, idx + 1), name: path.slice(idx + 1) };
}

function FileRow({
  file,
  staged,
  onDiscard,
}: {
  file: FileStatus;
  staged: boolean;
  onDiscard?: () => void;
}) {
  const selected = useStore((s) => s.selected);
  const selectFile = useStore((s) => s.selectFile);
  const openConflict = useStore((s) => s.openConflict);
  const stagePaths = useStore((s) => s.stagePaths);
  const unstagePaths = useStore((s) => s.unstagePaths);
  const busy = useStore((s) => s.busy);
  const { t } = useI18n();

  const isSelected = selected?.path === file.path && selected?.staged === staged;
  const letter = statusLetter(file);
  const conflicted = file.conflicted;
  const activate = () => {
    if (conflicted) openConflict(file.path);
    else selectFile(file.path, staged);
  };
  const { dir, name } = splitPath(file.path);

  return (
    <div
      className={cn(
        "group flex h-7 cursor-pointer items-center gap-2 rounded-md px-2 text-[11.5px]",
        isSelected ? "bg-accent text-foreground" : "text-muted-foreground hover:bg-accent/50",
      )}
      onClick={activate}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") activate();
      }}
    >
      <span className={cn("w-3 shrink-0 text-center font-mono text-[10.5px] font-bold", letterClass(letter))}>
        {letter}
      </span>
      <span className="min-w-0 flex-1 truncate font-mono">
        <span className="text-muted-foreground/55">{dir}</span>
        <span className="text-foreground/90">{name}</span>
      </span>
      {file.origPath && !staged ? (
        <span className="shrink-0 text-[10px] text-muted-foreground/50">
          ← {file.origPath}
        </span>
      ) : null}
      {conflicted ? (
        <span className="shrink-0 rounded bg-destructive/10 px-1 text-[9px] uppercase tracking-wide text-destructive">
          {t("changes.resolve")}
        </span>
      ) : null}
      {!staged && onDiscard && !conflicted ? (
        <Tip label={t("changes.discard")}>
          <button
            className="shrink-0 rounded p-0.5 text-muted-foreground opacity-0 transition-opacity hover:bg-destructive/15 hover:text-destructive group-hover:opacity-100"
            onClick={(e) => {
              e.stopPropagation();
              onDiscard();
            }}
            disabled={!!busy}
          >
            <Trash2 className="size-3" />
          </button>
        </Tip>
      ) : null}
      {!conflicted ? (
      <Tip label={staged ? t("changes.unstage") : t("changes.stage")}>
        <button
          className="shrink-0 rounded p-0.5 text-muted-foreground opacity-0 transition-opacity hover:bg-background hover:text-foreground group-hover:opacity-100"
          onClick={(e) => {
            e.stopPropagation();
            if (staged) unstagePaths([file.path]);
            else stagePaths([file.path]);
          }}
          disabled={!!busy}
        >
          {staged ? <Minus className="size-3" /> : <Plus className="size-3" />}
        </button>
      </Tip>
      ) : null}
    </div>
  );
}

function Group({
  title,
  files,
  staged,
  onDiscard,
}: {
  title: string;
  files: FileStatus[];
  staged: boolean;
  onDiscard: (target: FileStatus | FileStatus[]) => void;
}) {
  const stagePaths = useStore((s) => s.stagePaths);
  const unstagePaths = useStore((s) => s.unstagePaths);
  const busy = useStore((s) => s.busy);
  const { t } = useI18n();
  // Conflicted files are staged by the resolver once they are clean.
  const bulk = files.filter((file) => !file.conflicted);

  if (files.length === 0) return null;

  return (
    <div className="mb-2">
      <div className="flex h-6 items-center px-2">
        <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
          {title}
        </span>
        <span className="ms-1.5 text-[10px] text-muted-foreground/50">{files.length}</span>
        <div className="ms-auto flex items-center gap-1">
          {!staged ? (
            <Button
              variant="ghost"
              size="xs"
              className="h-5 px-1.5 text-[10px] text-muted-foreground hover:text-destructive"
              disabled={!!busy || bulk.length === 0}
              onClick={() => onDiscard(bulk)}
            >
              {t("changes.discardAll")}
            </Button>
          ) : null}
          <Button
            variant="ghost"
            size="xs"
            className="h-5 px-1.5 text-[10px] text-muted-foreground"
            disabled={!!busy || (staged ? files.length === 0 : bulk.length === 0)}
            onClick={() =>
              staged
                ? unstagePaths(files.map((f) => f.path))
                : stagePaths(bulk.map((f) => f.path))
            }
          >
            {staged ? t("changes.unstageAll") : t("changes.stageAll")}
          </Button>
        </div>
      </div>
      <div className="space-y-px">
        {files.map((file) => (
          <FileRow
            key={`${file.path}:${staged}`}
            file={file}
            staged={staged}
            onDiscard={staged ? undefined : () => onDiscard(file)}
          />
        ))}
      </div>
    </div>
  );
}

function ChangesPanelBase() {
  const files = useStore((s) => s.state?.files ?? []);
  const summary = useStore((s) => s.state?.summary ?? null);
  const discardPaths = useStore((s) => s.discardPaths);
  const abortMerge = useStore((s) => s.abortMerge);
  const { t } = useI18n();
  const busy = useStore((s) => s.busy);
  const [discardTarget, setDiscardTarget] = useState<FileStatus[] | null>(null);
  const [abortOpen, setAbortOpen] = useState(false);
  const conflicts = files.filter((f) => f.conflicted).length;
  const staged = files.filter((f) => f.staged);
  const unstaged = files.filter((f) => f.unstaged || f.untracked || f.conflicted);

  const confirmDiscard = async () => {
    if (!discardTarget) return;
    await discardPaths(discardTarget.map((f) => f.path));
    setDiscardTarget(null);
  };

  return (
    <div className="p-2">
      {summary?.merging ? (
        <div className="mb-2 flex items-center gap-2 rounded-md border border-warning/25 bg-warning/10 px-2 py-1.5 text-[10.5px] text-warning">
          <GitMerge className="size-3 shrink-0" />
          <span className="min-w-0 flex-1 leading-relaxed">
            {conflicts > 0
              ? t("merge.banner", { count: conflicts })
              : t("merge.bannerResolved")}
          </span>
          <Button
            variant="outline"
            size="xs"
            className="h-5 shrink-0 px-1.5 text-[10px]"
            disabled={!!busy}
            onClick={() => setAbortOpen(true)}
          >
            {t("merge.abort")}
          </Button>
        </div>
      ) : null}

      {files.length === 0 ? (
        <div className="flex flex-col items-center gap-2 py-10 text-center">
          <div className="grid size-9 place-items-center rounded-full bg-success/10 ring-1 ring-success/25">
            <CheckCheck className="size-4 text-success" />
          </div>
          <p className="text-xs font-medium">{t("changes.clean")}</p>
          <p className="text-[11px] text-muted-foreground">{t("changes.cleanHint")}</p>
        </div>
      ) : (
        <>
          <Group title={t("changes.staged")} files={staged} staged onDiscard={() => {}} />
          <Group
            title={t("changes.changes")}
            files={unstaged}
            staged={false}
            onDiscard={(target) =>
              setDiscardTarget(Array.isArray(target) ? target : [target])
            }
          />
        </>
      )}

      <Dialog open={abortOpen} onOpenChange={setAbortOpen}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <GitMerge className="size-4" />
              {t("merge.abortTitle")}
            </DialogTitle>
            <DialogDescription>{t("merge.abortBody")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setAbortOpen(false)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={!!busy}
              onClick={() => {
                setAbortOpen(false);
                void abortMerge();
              }}
            >
              {t("merge.abort")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={!!discardTarget} onOpenChange={(v) => !v && setDiscardTarget(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              {t("changes.discardTitle")}
            </DialogTitle>
            <DialogDescription>
              {t("changes.discardBody", { count: discardTarget?.length ?? 0 })}
            </DialogDescription>
          </DialogHeader>

          {discardTarget && discardTarget.length > 0 ? (
            <ul className="max-h-40 overflow-y-auto rounded-md border border-border bg-background/50 p-2">
              {discardTarget.slice(0, 20).map((f) => (
                <li key={f.path} className="truncate font-mono text-[10.5px] text-muted-foreground">
                  {f.path}
                </li>
              ))}
              {discardTarget.length > 20 ? (
                <li className="text-[10.5px] text-muted-foreground/60">
                  {t("changes.andMore", { count: discardTarget.length - 20 })}
                </li>
              ) : null}
            </ul>
          ) : null}

          <DialogFooter>
            <Button variant="ghost" onClick={() => setDiscardTarget(null)}>
              {t("common.cancel")}
            </Button>
            <Button variant="destructive" onClick={confirmDiscard} disabled={!!busy}>
              {t("changes.discardConfirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

export const ChangesPanel = memo(ChangesPanelBase);
