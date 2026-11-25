import { memo } from "react";
import { useRef } from "react";
import { GitCommitHorizontal, Loader2, ShieldAlert, Sparkles } from "lucide-react";
import { useStore } from "@/lib/store";
import { usePrefs } from "@/lib/prefs";
import { useI18n } from "@/lib/i18n";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

function CommitComposerBase() {
  const state = useStore((s) => s.state);
  const message = useStore((s) => s.message);
  const setMessage = useStore((s) => s.setMessage);
  const amend = useStore((s) => s.amend);
  const setAmend = useStore((s) => s.setAmend);
  const busy = useStore((s) => s.busy);
  const generate = useStore((s) => s.generateMessage);
  const commit = useStore((s) => s.commit);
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
  const canCommit = message.trim().length > 0 && (stagedCount > 0 || amend) && !busy;
  const lines = message.split("\n");
  const subject = lines[0] ?? "";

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
      {state.summary.protectedBranch ? (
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
              if (canCommit) commit();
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
        <label className="flex cursor-pointer items-center gap-1.5 text-[11px] text-muted-foreground">
          <Switch checked={amend} onCheckedChange={setAmend} disabled={!!busy} />
          {t("composer.amend")}
        </label>

        <span className="shrink-0 whitespace-nowrap text-[10.5px] text-muted-foreground/60">
          {subject.length > 72 ? (
            <span className="text-warning">{t("composer.subject", { count: subject.length })}</span>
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
          <Button size="sm" className="gap-1.5" onClick={() => commit()} disabled={!canCommit}>
            <GitCommitHorizontal className="size-3.5" />
            {t("composer.commit")}
            <span className="ms-0.5 hidden text-[10px] opacity-60 sm:inline">⌘↵</span>
          </Button>
        </div>
      </div>
    </div>
  );
}

export const CommitComposer = memo(CommitComposerBase);
