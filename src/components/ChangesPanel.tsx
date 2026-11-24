import { useState } from "react";
import { CheckCheck, Minus, Plus, Trash2 } from "lucide-react";
import { useStore } from "@/lib/store";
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
  const stagePaths = useStore((s) => s.stagePaths);
  const unstagePaths = useStore((s) => s.unstagePaths);
  const busy = useStore((s) => s.busy);

  const isSelected = selected?.path === file.path && selected?.staged === staged;
  const letter = statusLetter(file);
  const { dir, name } = splitPath(file.path);

  return (
    <div
      className={cn(
        "group flex h-7 cursor-pointer items-center gap-2 rounded-md px-2 text-[11.5px]",
        isSelected ? "bg-accent text-foreground" : "text-muted-foreground hover:bg-accent/50",
      )}
      onClick={() => selectFile(file.path, staged)}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") selectFile(file.path, staged);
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
      {!staged && onDiscard ? (
        <Tip label="Discard changes">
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
      <Tip label={staged ? "Unstage" : "Stage"}>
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

  if (files.length === 0) return null;

  return (
    <div className="mb-2">
      <div className="flex h-6 items-center px-2">
        <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
          {title}
        </span>
        <span className="ml-1.5 text-[10px] text-muted-foreground/50">{files.length}</span>
        <div className="ml-auto flex items-center gap-1">
          {!staged ? (
            <Button
              variant="ghost"
              size="xs"
              className="h-5 px-1.5 text-[10px] text-muted-foreground hover:text-destructive"
              disabled={!!busy}
              onClick={() => onDiscard(files)}
            >
              Discard all
            </Button>
          ) : null}
          <Button
            variant="ghost"
            size="xs"
            className="h-5 px-1.5 text-[10px] text-muted-foreground"
            disabled={!!busy || files.length === 0}
            onClick={() =>
              staged
                ? unstagePaths(files.map((f) => f.path))
                : stagePaths(files.map((f) => f.path))
            }
          >
            {staged ? "Unstage all" : "Stage all"}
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

export function ChangesPanel() {
  const files = useStore((s) => s.state?.files ?? []);
  const discardPaths = useStore((s) => s.discardPaths);
  const busy = useStore((s) => s.busy);
  const [discardTarget, setDiscardTarget] = useState<FileStatus[] | null>(null);
  const staged = files.filter((f) => f.staged);
  const unstaged = files.filter((f) => f.unstaged || f.untracked || f.conflicted);

  const confirmDiscard = async () => {
    if (!discardTarget) return;
    await discardPaths(discardTarget.map((f) => f.path));
    setDiscardTarget(null);
  };

  return (
    <div className="p-2">
      {files.length === 0 ? (
        <div className="flex flex-col items-center gap-2 py-10 text-center">
          <div className="grid size-9 place-items-center rounded-full bg-success/10 ring-1 ring-success/25">
            <CheckCheck className="size-4 text-success" />
          </div>
          <p className="text-xs font-medium">Working tree clean</p>
          <p className="text-[11px] text-muted-foreground">Nothing to commit right now.</p>
        </div>
      ) : (
        <>
          <Group title="Staged" files={staged} staged onDiscard={() => {}} />
          <Group
            title="Changes"
            files={unstaged}
            staged={false}
            onDiscard={(target) =>
              setDiscardTarget(Array.isArray(target) ? target : [target])
            }
          />
        </>
      )}

      <Dialog open={!!discardTarget} onOpenChange={(v) => !v && setDiscardTarget(null)}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 text-destructive">
              <Trash2 className="size-4" />
              Discard changes
            </DialogTitle>
            <DialogDescription>
              This permanently deletes uncommitted work in{" "}
              <span className="font-medium text-foreground">
                {discardTarget?.length ?? 0} file(s)
              </span>
              . Tracked files are restored from the index; untracked files are removed from disk.
              This cannot be undone from the app.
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
                  … and {discardTarget.length - 20} more
                </li>
              ) : null}
            </ul>
          ) : null}

          <DialogFooter>
            <Button variant="ghost" onClick={() => setDiscardTarget(null)}>
              Cancel
            </Button>
            <Button variant="destructive" onClick={confirmDiscard} disabled={!!busy}>
              Discard
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
