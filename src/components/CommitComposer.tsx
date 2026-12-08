import { memo } from "react";
import { useRef, useState } from "react";
import {
  Check,
  GitCommitHorizontal,
  Loader2,
  MoreHorizontal,
  ShieldAlert,
  Sparkles,
} from "lucide-react";
import { useStore } from "@/lib/store";
import { usePrefs } from "@/lib/prefs";
import { useI18n } from "@/lib/i18n";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/input";
import { Tip } from "@/components/ui/tooltip";
import {
  Dropdown,
  DropdownContent,
  DropdownItem,
  DropdownLabel,
  DropdownTrigger,
} from "@/components/ui/dropdown";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

function CommitComposerBase() {
  const state = useStore((s) => s.state);
  const message = useStore((s) => s.message);
  const setMessage = useStore((s) => s.setMessage);
  const amend = useStore((s) => s.amend);
  const setAmend = useStore((s) => s.setAmend);
  const busy = useStore((s) => s.busy);
  const generate = useStore((s) => s.generateMessage);
  const commit = useStore((s) => s.commit);
  const stagePaths = useStore((s) => s.stagePaths);
  const protectMain = useStore((s) => s.settings?.protectMain ?? true);
  const [stageAllPrompt, setStageAllPrompt] = useState(false);
  const { t } = useI18n();
  const composerHeight = usePrefs((s) => s.composerHeight);
  const updateLayout = usePrefs((s) => s.updateLayout);
  const drag = useRef<{ y: number; height: number } | null>(null);
  const clamp = (value: number) => Math.min(320, Math.max(72, Math.round(value)));

  const stopDrag = () => {
    if (!drag.current) return;
    drag.current = null;
    document.body.style.cursor = "";
    document.body.style.userSelect = "";
    updateLayout({ composerHeight: usePrefs.getState().composerHeight });
  };

  if (!state) return null;

  const stagedCount = state.files.filter((f) => f.staged).length;
  const conflictedCount = state.files.filter((f) => f.conflicted).length;
  const changedCount = state.files.filter(
    (f) => !f.staged && !f.conflicted,
  ).length;
  const merging = state.summary.merging;
  // With nothing staged, Commit offers to stage the changes instead of doing
  // nothing: a disabled button with no explanation is a dead end.
  const needsStaging =
    stagedCount === 0 && !amend && changedCount > 0 && conflictedCount === 0;
  // A merge with every conflict resolved can be committed even when taking
  // "ours" left the index identical to HEAD.
  const canCommit =
    message.trim().length > 0 &&
    conflictedCount === 0 &&
    (stagedCount > 0 || amend || needsStaging || merging) &&
    !busy;
  const lines = message.split("\n");
  const subject = lines[0] ?? "";

  const submit = () => {
    if (!canCommit) return;
    if (needsStaging) {
      setStageAllPrompt(true);
      return;
    }
    commit();
  };

  const stageAllAndCommit = async () => {
    setStageAllPrompt(false);
    const paths = state.files
      .filter((file) => !file.staged && !file.conflicted)
      .map((file) => file.path);
    await stagePaths(paths);
    const staged = useStore.getState().state?.files.some((file) => file.staged);
    if (staged) await commit();
  };

  return (
    <div className="shrink-0 border-t border-border bg-panel/60 p-3">
      <div
        role="separator"
        aria-orientation="horizontal"
        aria-label={t("layout.resize")}
        aria-valuenow={composerHeight}
        tabIndex={0}
        onPointerDown={(e) => {
          e.preventDefault();
          e.currentTarget.setPointerCapture(e.pointerId);
          drag.current = { y: e.clientY, height: composerHeight };
          document.body.style.cursor = "row-resize";
          document.body.style.userSelect = "none";
        }}
        onPointerMove={(e) => {
          const start = drag.current;
          if (!start) return;
          updateLayout(
            { composerHeight: clamp(start.height - (e.clientY - start.y)) },
            false,
          );
        }}
        onPointerUp={stopDrag}
        onPointerCancel={stopDrag}
        onDoubleClick={() => updateLayout({ composerHeight: 96 })}
        onKeyDown={(e) => {
          if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
          e.preventDefault();
          const step = e.key === "ArrowUp" ? 8 : -8;
          updateLayout({ composerHeight: clamp(composerHeight + step) });
        }}
        className="group -mx-3 -mt-3 mb-2 flex h-2.5 cursor-row-resize touch-none items-center justify-center"
        title={t("layout.resize")}
      >
        <span className="h-px w-12 rounded bg-border transition-colors group-hover:bg-primary/60" />
      </div>
      {state.summary.protectedBranch && protectMain ? (
        <div className="mb-2 flex items-center gap-1.5 rounded-md border border-warning/25 bg-warning/10 px-2 py-1 text-[10.5px] text-warning">
          <ShieldAlert className="size-3" />
          {t("composer.protected", { branch: state.summary.branch })}
        </div>
      ) : null}

      <div className="relative">
        <Textarea
          dir="auto"
          value={message}
          onChange={(e) => setMessage(e.target.value)}
          onKeyDown={(e) => {
            if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
              e.preventDefault();
              submit();
            }
          }}
          rows={3}
          placeholder={t("composer.placeholder")}
          style={{ height: composerHeight }}
          className="min-h-[72px] pe-3"
          spellCheck={false}
        />
      </div>

      <div className="mt-2 flex items-center gap-2">
        <Dropdown>
          <DropdownTrigger asChild>
            <Button
              variant="ghost"
              size="icon-sm"
              className="size-6 text-muted-foreground"
              aria-label={t("composer.more")}
              title={t("composer.more")}
            >
              <MoreHorizontal className="size-3.5" />
            </Button>
          </DropdownTrigger>
          <DropdownContent align="start" className="w-72">
            <DropdownLabel>{t("composer.advanced")}</DropdownLabel>
            <DropdownItem
              onSelect={() => setAmend(!amend)}
              disabled={!!busy}
            >
              {amend ? (
                <Check className="size-3.5 text-primary" />
              ) : (
                <GitCommitHorizontal className="size-3.5" />
              )}
              <span className="min-w-0">
                <span className="block">{t("composer.amend")}</span>
                <span className="block whitespace-normal text-[10px] leading-snug text-muted-foreground">
                  {t("composer.amendHint")}
                </span>
              </span>
            </DropdownItem>
          </DropdownContent>
        </Dropdown>

        {amend ? (
          <Tip label={t("composer.amendHint")}>
            <span className="shrink-0 rounded bg-warning/15 px-1 py-0.5 text-[9px] uppercase tracking-wide text-warning">
              {t("composer.amendBadge")}
            </span>
          </Tip>
        ) : null}

        <span className="shrink-0 whitespace-nowrap text-[10.5px] text-muted-foreground/60">
          {subject.length > 72 ? (
            <span className="text-warning">{t("composer.subject", { count: subject.length })}</span>
          ) : conflictedCount > 0 ? (
            <span className="text-destructive">
              {t("composer.conflicts", { count: conflictedCount })}
            </span>
          ) : changedCount > 0 ? (
            t("composer.counts", { staged: stagedCount, changed: changedCount })
          ) : (
            t("composer.staged", { count: stagedCount })
          )}
        </span>

        <div className="ms-auto flex items-center gap-1.5">
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={() => generate(stagedCount > 0)}
            disabled={!!busy || state.files.length === 0}
            title={t("composer.generateTip")}
          >
            {busy?.includes("model") ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Sparkles className="size-3.5" />
            )}
            {t("composer.generate")}
          </Button>
          <Button
            size="sm"
            className="gap-1.5"
            onClick={submit}
            disabled={!canCommit}
            title={
              conflictedCount > 0
                ? t("composer.conflicts", { count: conflictedCount })
                : !message.trim()
                  ? t("toast.needMessage")
                  : changedCount === 0 && stagedCount === 0 && !amend && !merging
                    ? t("composer.noChanges")
                    : undefined
            }
          >
            <GitCommitHorizontal className="size-3.5" />
            {amend
              ? t("composer.amendCommit")
              : needsStaging
                ? t("composer.stageAll")
                : t("composer.commit")}
            <span className="ms-0.5 hidden text-[10px] opacity-60 sm:inline">⌘↵</span>
          </Button>
        </div>
      </div>

      <Dialog open={stageAllPrompt} onOpenChange={setStageAllPrompt}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>{t("composer.stageAllTitle")}</DialogTitle>
            <DialogDescription className="break-words">
              {t("composer.stageAllBody", { count: changedCount })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setStageAllPrompt(false)}>
              {t("common.cancel")}
            </Button>
            <Button disabled={!!busy} onClick={() => void stageAllAndCommit()}>
              <GitCommitHorizontal className="size-3.5" />
              {t("composer.stageAllConfirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

export const CommitComposer = memo(CommitComposerBase);
