import { useEffect, useState } from "react";
import {
  AlertTriangle,
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  Loader2,
} from "lucide-react";
import { openPath } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import {
  parseConflicts,
  renderWithResolutions,
  type ParsedConflict,
} from "@/lib/conflicts";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

function Pane({
  title,
  body,
  tone,
}: {
  title: string;
  body: string;
  tone: "incoming" | "current";
}) {
  return (
    <div className="flex min-h-0 flex-col rounded-md border border-border">
      <div
        className={cn(
          "shrink-0 border-b border-border px-2 py-1 text-[10px] font-semibold uppercase tracking-wide",
          tone === "incoming" ? "text-primary" : "text-warning",
        )}
      >
        {title}
      </div>
      <pre className="min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words px-2 py-1.5 font-mono text-[11px] leading-relaxed text-foreground/90">
        {body}
      </pre>
    </div>
  );
}

export function ConflictModal() {
  const path = useStore((s) => s.conflictPath);
  const root = useStore((s) => s.state?.summary.root ?? null);
  const openConflict = useStore((s) => s.openConflict);
  const closeConflict = useStore((s) => s.closeConflict);
  const resolveConflict = useStore((s) => s.resolveConflict);
  const writeFile = useStore((s) => s.writeFile);
  const stagePaths = useStore((s) => s.stagePaths);
  const busy = useStore((s) => s.busy);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();

  const [parsed, setParsed] = useState<ParsedConflict | null>(null);
  const [texts, setTexts] = useState<Record<number, string>>({});
  const [chosen, setChosen] = useState<Record<number, boolean>>({});
  const [active, setActive] = useState(0);
  const [binary, setBinary] = useState(false);
  const [truncated, setTruncated] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!root || !path) return;
    let cancelled = false;
    setLoading(true);
    setParsed(null);
    setTexts({});
    setChosen({});
    setActive(0);
    api
      .readFile(root, path)
      .then((file) => {
        if (cancelled) return;
        const next = parseConflicts(file.text);
        const defaults: Record<number, string> = {};
        const marks: Record<number, boolean> = {};
        for (const hunk of next.hunks) {
          defaults[hunk.id] = hunk.ours;
          marks[hunk.id] = false;
        }
        setBinary(file.binary);
        setTruncated(file.truncated);
        setParsed(next);
        setTexts(defaults);
        setChosen(marks);
      })
      .catch((err) => toast("error", errorText(err)))
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [root, path, toast]);

  const advance = () => {
    const remaining =
      useStore.getState().state?.files.filter((file) => file.conflicted) ?? [];
    if (remaining.length > 0) openConflict(remaining[0].path);
    else closeConflict();
  };

  const take = (id: number, side: "ours" | "theirs" | "both") => {
    const hunk = parsed?.hunks.find((item) => item.id === id);
    if (!hunk) return;
    const body =
      side === "ours"
        ? hunk.ours
        : side === "theirs"
          ? hunk.theirs
          : [hunk.ours, hunk.theirs].filter((part) => part.length > 0).join("\n");
    setTexts((current) => ({ ...current, [id]: body }));
    setChosen((current) => ({ ...current, [id]: true }));
  };

  const edit = (id: number, value: string) => {
    setTexts((current) => ({ ...current, [id]: value }));
    setChosen((current) => ({ ...current, [id]: true }));
  };

  const takeWholeFile = async (side: "ours" | "theirs") => {
    if (!path) return;
    await resolveConflict(path, side);
    advance();
  };

  const accept = async () => {
    if (!path || !parsed || !parsed.hasMarkers) return;
    if (!parsed.hunks.every((hunk) => chosen[hunk.id])) return;
    const ok = await writeFile(path, renderWithResolutions(parsed, texts));
    if (!ok) return;
    await stagePaths([path]);
    advance();
  };

  const openExternal = () => {
    if (!root || !path) return;
    void openPath(`${root}/${path}`).catch((err) => toast("error", String(err)));
  };

  const hunks = parsed?.hunks ?? [];
  const current = hunks[Math.min(active, Math.max(hunks.length - 1, 0))];
  const ready = !!parsed && parsed.hunks.length > 0 && parsed.hunks.every((hunk) => chosen[hunk.id]);
  const wholeFileOnly = binary || truncated || (!!parsed && !parsed.hasMarkers);

  return (
    <Dialog open={!!path} onOpenChange={(open) => !open && closeConflict()}>
      <DialogContent className="flex max-h-[88vh] max-w-6xl flex-col">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <AlertTriangle className="size-4 text-warning" />
            {t("conflictModal.title")}
          </DialogTitle>
          <DialogDescription className="flex flex-wrap items-center gap-2">
            <span dir="ltr" className="min-w-0 truncate font-mono text-[11.5px]">
              {path}
            </span>
            {parsed ? (
              <span className="shrink-0 text-[10.5px] text-muted-foreground">
                {t("conflict.count", { count: hunks.length })}
              </span>
            ) : null}
            <Button
              variant="ghost"
              size="icon-sm"
              className="ms-auto size-6 text-muted-foreground"
              onClick={openExternal}
              title={t("conflict.open")}
            >
              <ExternalLink className="size-3" />
            </Button>
          </DialogDescription>
        </DialogHeader>

        {loading ? (
          <div className="flex h-40 items-center justify-center gap-2 text-[11.5px] text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("common.loading")}
          </div>
        ) : wholeFileOnly ? (
          <p className="rounded-md border border-border bg-card/40 px-3 py-2 text-[11.5px] leading-relaxed text-muted-foreground">
            {binary
              ? t("conflict.binary")
              : truncated
                ? t("conflict.tooLarge")
                : t("conflict.noMarkers")}
          </p>
        ) : current ? (
          <div className="flex min-h-0 flex-1 flex-col gap-2">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] font-medium">
                {t("conflict.hunk", {
                  index: active + 1,
                  total: hunks.length,
                })}
              </span>
              <span className="text-[10.5px] text-muted-foreground">
                {t("conflictModal.line", { line: current.line })}
              </span>
              <div className="ms-auto flex items-center gap-1">
                <Button
                  size="icon-sm"
                  variant="ghost"
                  className="size-6"
                  disabled={active === 0}
                  onClick={() => setActive((value) => Math.max(0, value - 1))}
                  title={t("conflictModal.prev")}
                >
                  <ChevronLeft className="size-3.5 rtl:rotate-180" />
                </Button>
                {hunks.map((hunk, index) => (
                  <button
                    key={hunk.id}
                    type="button"
                    aria-label={t("conflict.hunk", {
                      index: index + 1,
                      total: hunks.length,
                    })}
                    onClick={() => setActive(index)}
                    className={cn(
                      "size-2 rounded-full",
                      index === active
                        ? "bg-primary"
                        : chosen[hunk.id]
                          ? "bg-success/70"
                          : "bg-muted-foreground/30",
                    )}
                  />
                ))}
                <Button
                  size="icon-sm"
                  variant="ghost"
                  className="size-6"
                  disabled={active >= hunks.length - 1}
                  onClick={() =>
                    setActive((value) => Math.min(hunks.length - 1, value + 1))
                  }
                  title={t("conflictModal.next")}
                >
                  <ChevronRight className="size-3.5 rtl:rotate-180" />
                </Button>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              <Button
                size="xs"
                variant={texts[current.id] === current.theirs && chosen[current.id] ? "default" : "outline"}
                onClick={() => take(current.id, "theirs")}
              >
                {t("conflictModal.takeIncoming")}
              </Button>
              <Button
                size="xs"
                variant={texts[current.id] === current.ours && chosen[current.id] ? "default" : "outline"}
                onClick={() => take(current.id, "ours")}
              >
                {t("conflictModal.takeCurrent")}
              </Button>
              <Button size="xs" variant="outline" onClick={() => take(current.id, "both")}>
                {t("conflictModal.takeBoth")}
              </Button>
            </div>

            <div className="grid min-h-0 flex-1 grid-cols-1 gap-2 md:grid-cols-3">
              <Pane title={t("conflictModal.incoming")} body={current.theirs} tone="incoming" />
              <div className="flex min-h-0 flex-col rounded-md border border-border">
                <div className="flex shrink-0 items-center gap-1.5 border-b border-border px-2 py-1">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-muted-foreground">
                    {t("conflictModal.result")}
                  </span>
                  {!chosen[current.id] ? (
                    <span className="rounded bg-warning/15 px-1 text-[9px] uppercase tracking-wide text-warning">
                      {t("conflictModal.notChosen")}
                    </span>
                  ) : null}
                </div>
                <textarea
                  dir="ltr"
                  value={texts[current.id] ?? ""}
                  onChange={(e) => edit(current.id, e.target.value)}
                  spellCheck={false}
                  className="min-h-[8rem] flex-1 resize-none bg-background px-2 py-1.5 font-mono text-[11px] leading-relaxed outline-none"
                />
              </div>
              <Pane title={t("conflictModal.current")} body={current.ours} tone="current" />
            </div>

            {current.base !== null ? (
              <details className="shrink-0 rounded-md border border-border/60 px-2 py-1">
                <summary className="cursor-pointer text-[10px] text-muted-foreground">
                  {t("conflict.base")}
                </summary>
                <pre className="mt-1 max-h-24 overflow-auto whitespace-pre-wrap break-words font-mono text-[10.5px] text-muted-foreground">
                  {current.base}
                </pre>
              </details>
            ) : null}
          </div>
        ) : null}

        <DialogFooter className="shrink-0 items-center gap-1.5 sm:justify-between">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-[10px] uppercase tracking-wide text-muted-foreground/60">
              {t("conflictModal.wholeFile")}
            </span>
            <Button
              size="xs"
              variant="outline"
              disabled={!!busy}
              onClick={() => void takeWholeFile("ours")}
            >
              {t("conflictModal.fileCurrent")}
            </Button>
            <Button
              size="xs"
              variant="outline"
              disabled={!!busy}
              onClick={() => void takeWholeFile("theirs")}
            >
              {t("conflictModal.fileIncoming")}
            </Button>
          </div>
          <div className="flex items-center gap-2">
            {parsed?.hasMarkers && !ready ? (
              <span className="text-[10px] text-muted-foreground">
                {t("conflictModal.chooseAll")}
              </span>
            ) : null}
            <Button
              size="sm"
              disabled={!ready || !!busy || wholeFileOnly}
              onClick={() => void accept()}
            >
              {t("conflictModal.accept")}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
