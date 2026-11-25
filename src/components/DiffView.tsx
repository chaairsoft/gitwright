import { useMemo, useState, memo } from "react";
import { FileDiff, Fingerprint, History, Loader2, Minus, Plus, Undo2 } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Tip } from "@/components/ui/tooltip";
import { FileHistoryDialog } from "@/components/FileHistoryDialog";
import { DiffRow as RowView, HunkRows, parsePatch } from "@/components/diff-shared";
import { DiffToolbar } from "@/components/DiffToolbar";
import { usePrefs } from "@/lib/prefs";
import { BlameDialog } from "@/components/BlameDialog";

function DiffViewBase() {
  const diff = useStore((s) => s.diff);
  const loading = useStore((s) => s.diffLoading);
  const selected = useStore((s) => s.selected);
  const files = useStore((s) => s.state?.files);
  const applyPatch = useStore((s) => s.applyPatch);
  const stagePaths = useStore((s) => s.stagePaths);
  const unstagePaths = useStore((s) => s.unstagePaths);
  const busy = useStore((s) => s.busy);
  const { t } = useI18n();
  const layout = usePrefs((s) => s.diffLayout);
  const wrapCode = usePrefs((s) => s.wrapCode);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [blameOpen, setBlameOpen] = useState(false);

  const parsed = useMemo(() => (diff ? parsePatch(diff.patch) : null), [diff]);

  // Large diffs are capped for rendering: tens of thousands of rows make a
  // theme switch (and every repaint) slow on software-rendered webviews.
  const MAX_RENDER_ROWS = 2000;
  const { visibleHunks, hiddenHunks } = useMemo(() => {
    if (!parsed) return { visibleHunks: [], hiddenHunks: 0 };
    const visible = [];
    let rows = 0;
    for (const hunk of parsed.hunks) {
      if (rows >= MAX_RENDER_ROWS) break;
      rows += hunk.rows.length;
      visible.push(hunk);
    }
    return { visibleHunks: visible, hiddenHunks: parsed.hunks.length - visible.length };
  }, [parsed]);

  const splitWidthCh = useMemo(
    () =>
      parsed ? Math.min(1200, Math.max(60, parsed.maxLineLength)) * 2 + 16 : 0,
    [parsed],
  );  const file = files?.find((f) => f.path === selected?.path);
  const canHunk = !!file && !file.untracked && !file.conflicted;
  const reverse = !!selected?.staged;

  const stageWholeFile = () => {
    if (!selected) return;
    if (selected.staged) unstagePaths([selected.path]);
    else stagePaths([selected.path]);
  };

  return (
    <aside className="flex h-full min-h-0 min-w-0 flex-col bg-panel/40">
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-border px-4">
        <FileDiff className="size-3.5 text-muted-foreground" />
        <span dir="ltr" className="truncate text-start font-mono text-[11.5px] text-foreground/90">
          {selected ? selected.path : t("diff.none")}
        </span>
        {selected?.staged ? (
          <span className="shrink-0 rounded border border-border px-1 text-[10px] text-muted-foreground">
            {t("diff.staged")}
          </span>
        ) : null}
        <span className="ms-auto" />
        <DiffToolbar />
        {diff && !diff.binary ? (
          <span className="flex shrink-0 items-center gap-2 font-mono text-[11px]">
            <span className="text-add">+{diff.additions}</span>
            <span className="text-del">-{diff.deletions}</span>
          </span>
        ) : null}
        {selected ? (
          <Tip label={t("diff.blame")}>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => setBlameOpen(true)}
            >
              <Fingerprint className="size-3.5" />
            </Button>
          </Tip>
        ) : null}
        {selected ? (
          <Tip label={t("diff.fileHistory")}>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={() => setHistoryOpen(true)}
            >
              <History className="size-3.5" />
            </Button>
          </Tip>
        ) : null}
        {selected ? (
          <Tip label={selected.staged ? t("diff.unstageFile") : t("diff.stageFile")}>
            <Button
              variant="ghost"
              size="icon-sm"
              onClick={stageWholeFile}
              disabled={!!busy}
            >
              {selected.staged ? (
                <Minus className="size-3.5" />
              ) : (
                <Plus className="size-3.5" />
              )}
            </Button>
          </Tip>
        ) : null}
      </div>

      <div className="min-h-0 flex-1 overflow-auto">
        {loading ? (
          <div className="flex h-full items-center justify-center">
            <Loader2 className="size-4 animate-spin text-muted-foreground" />
          </div>
        ) : !selected ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 px-8 text-center">
            <FileDiff className="size-6 text-muted-foreground/40" />
            <p className="text-xs text-muted-foreground">
              {t("diff.pick")}
            </p>
          </div>
        ) : diff?.binary ? (
          <div className="p-6 text-xs text-muted-foreground">{t("diff.binary")}</div>
        ) : !diff || diff.patch.trim().length === 0 ? (
          <div className="p-6 text-xs text-muted-foreground">{t("diff.empty")}</div>
        ) : parsed ? (
          <div className="py-2 font-mono text-[12.5px]">
            {parsed.headerRows.map((row, i) => (
              <RowView key={`h${i}`} row={row} wrap={wrapCode} />
            ))}

            {visibleHunks.map((hunk, i) => (
              <HunkRows
                key={`k${i}`}
                hunk={hunk}
                layout={layout}
                wrap={wrapCode}
                splitMinWidthCh={splitWidthCh}
                action={
                  canHunk ? (
                    <Tip label={reverse ? t("diff.unstageHunk") : t("diff.stageHunk")}>
                      <button
                        className="shrink-0 rounded border border-border bg-card/90 p-1 text-muted-foreground opacity-60 transition-opacity hover:text-foreground group-hover/hunk:opacity-100"
                        disabled={!!busy}
                        onClick={() =>
                          applyPatch(`${parsed.headerRaw}\n${hunk.raw}\n`, reverse)
                        }
                      >
                        {reverse ? <Undo2 className="size-3" /> : <Plus className="size-3" />}
                      </button>
                    </Tip>
                  ) : null
                }
              />
            ))}

            {hiddenHunks > 0 ? (
              <div className="px-4 py-3 text-[11px] italic text-warning">
                {t("diff.tooManyLines", { count: MAX_RENDER_ROWS })}
              </div>
            ) : null}

            {diff.truncated ? (
              <div className="px-4 py-3 text-[11px] italic text-warning">
                {t("diff.truncated")}
              </div>
            ) : null}

            <div className="px-4 py-3 text-[10.5px] text-muted-foreground/60">
              {canHunk
                ? reverse
                  ? t("diff.hintUnstage")
                  : t("diff.hintStage")
                : t("diff.hintUntracked")}
            </div>
          </div>
        ) : null}
      </div>

      <FileHistoryDialog
        open={historyOpen}
        onOpenChange={setHistoryOpen}
        path={selected?.path ?? null}
      />
      <BlameDialog
        open={blameOpen}
        onOpenChange={setBlameOpen}
        initialPath={selected?.path ?? null}
      />
    </aside>
  );
}

export const DiffView = memo(DiffViewBase);
