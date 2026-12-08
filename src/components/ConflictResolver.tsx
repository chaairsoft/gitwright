import { useEffect, useState } from "react";
import { AlertTriangle, ExternalLink, Loader2, Save } from "lucide-react";
import { openPath } from "@tauri-apps/plugin-opener";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import {
  allChosen,
  parseConflicts,
  renderResolved,
  type ConflictChoice,
  type ParsedConflict,
} from "@/lib/conflicts";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";

function Side({
  title,
  label,
  body,
  selected,
  onSelect,
  keepLabel,
}: {
  title: string;
  label: string;
  body: string;
  selected: boolean;
  onSelect: () => void;
  keepLabel: string;
}) {
  return (
    <div
      className={cn(
        "min-w-0 rounded-md border px-2 py-1.5 transition-colors",
        selected ? "border-primary/50 bg-primary/5" : "border-border bg-card/40",
      )}
    >
      <div className="mb-1 flex items-center justify-between gap-2">
        <span className="truncate text-[10px] font-semibold uppercase tracking-wide text-muted-foreground">
          {title}
          {label ? ` · ${label}` : ""}
        </span>
        <Button
          size="xs"
          variant={selected ? "default" : "outline"}
          onClick={onSelect}
        >
          {keepLabel}
        </Button>
      </div>
      <pre className="max-h-44 overflow-auto whitespace-pre-wrap break-words font-mono text-[11px] leading-relaxed text-foreground/90">
        {body}
      </pre>
    </div>
  );
}

export function ConflictResolver() {
  const selected = useStore((s) => s.selected);
  const root = useStore((s) => s.state?.summary.root ?? null);
  const resolveConflict = useStore((s) => s.resolveConflict);
  const writeFile = useStore((s) => s.writeFile);
  const stagePaths = useStore((s) => s.stagePaths);
  const busy = useStore((s) => s.busy);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();

  const [parsed, setParsed] = useState<ParsedConflict | null>(null);
  const [choices, setChoices] = useState<Record<number, ConflictChoice>>({});
  const [binary, setBinary] = useState(false);
  const [truncated, setTruncated] = useState(false);
  const [loading, setLoading] = useState(false);

  const path = selected?.path ?? null;

  useEffect(() => {
    if (!root || !path) return;
    let cancelled = false;
    setLoading(true);
    setParsed(null);
    setChoices({});
    api
      .readFile(root, path)
      .then((file) => {
        if (cancelled) return;
        setBinary(file.binary);
        setTruncated(file.truncated);
        setParsed(parseConflicts(file.text));
      })
      .catch((err) => toast("error", errorText(err)))
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [root, path, toast]);

  if (!selected) return null;

  const choose = (id: number, choice: ConflictChoice) =>
    setChoices((current) => ({ ...current, [id]: choice }));

  const chooseAll = (choice: ConflictChoice) => {
    if (!parsed) return;
    const next: Record<number, ConflictChoice> = {};
    for (const hunk of parsed.hunks) next[hunk.id] = choice;
    setChoices(next);
  };

  const save = async () => {
    if (!path || !parsed || !parsed.hasMarkers) return;
    if (!allChosen(parsed, choices)) return;
    if (binary || truncated) return;
    const ok = await writeFile(path, renderResolved(parsed, choices));
    if (ok) await stagePaths([path]);
  };

  const takeWhole = (side: "ours" | "theirs") => {
    if (path) void resolveConflict(path, side);
  };

  const openExternal = () => {
    if (!root || !path) return;
    void openPath(`${root}/${path}`).catch((err) => toast("error", String(err)));
  };

  const ready = !!parsed && allChosen(parsed, choices);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="shrink-0 border-b border-border px-3 py-2">
        <div className="flex items-center gap-2">
          <AlertTriangle className="size-3.5 shrink-0 text-warning" />
          <span className="min-w-0 truncate font-mono text-[11.5px]" dir="ltr">
            {selected.path}
          </span>
          <span className="shrink-0 text-[10px] text-muted-foreground">
            {parsed ? t("conflict.count", { count: parsed.hunks.length }) : null}
          </span>
          <Button
            variant="ghost"
            size="icon-sm"
            className="ms-auto size-6 text-muted-foreground"
            onClick={openExternal}
            title={t("conflict.open")}
          >
            <ExternalLink className="size-3" />
          </Button>
        </div>
        <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
          <Button size="xs" variant="outline" disabled={!!busy} onClick={() => takeWhole("ours")}>
            {t("conflict.takeOurs")}
          </Button>
          <Button
            size="xs"
            variant="outline"
            disabled={!!busy}
            onClick={() => takeWhole("theirs")}
          >
            {t("conflict.takeTheirs")}
          </Button>
        </div>
      </div>

      <div className="min-h-0 flex-1 space-y-2 overflow-y-auto p-3">
        {loading ? (
          <p className="flex items-center gap-2 text-[11.5px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" />
            {t("common.loading")}
          </p>
        ) : null}

        {!loading && binary ? (
          <p className="rounded-md border border-border bg-card/40 px-2.5 py-2 text-[11px] leading-relaxed text-muted-foreground">
            {t("conflict.binary")}
          </p>
        ) : null}

        {!loading && !parsed ? (
          <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2.5 py-2 text-[11px] leading-relaxed text-destructive">
            {t("conflict.unreadable")}
          </p>
        ) : null}

        {!loading && !binary && parsed && !parsed.hasMarkers ? (
          <p className="rounded-md border border-border bg-card/40 px-2.5 py-2 text-[11px] leading-relaxed text-muted-foreground">
            {t("conflict.noMarkers")}
          </p>
        ) : null}

        {truncated ? (
          <p className="rounded-md border border-warning/25 bg-warning/10 px-2.5 py-2 text-[11px] leading-relaxed text-warning">
            {t("conflict.tooLarge")}
          </p>
        ) : null}

        {parsed?.hunks.map((hunk) => (
          <div key={hunk.id} className="rounded-lg border border-border">
            <div className="flex items-center gap-1.5 border-b border-border px-2 py-1">
              <span className="text-[10px] uppercase tracking-wide text-muted-foreground">
                {t("conflict.hunk", {
                  index: hunk.id + 1,
                  total: parsed.hunks.length,
                })}
              </span>
              <Button
                size="xs"
                variant={choices[hunk.id] === "both" ? "default" : "outline"}
                className="ms-auto"
                onClick={() => choose(hunk.id, "both")}
              >
                {t("conflict.keepBoth")}
              </Button>
            </div>
            <div className="space-y-1.5 p-2">
              <Side
                title={t("conflict.ours")}
                label={hunk.oursLabel}
                body={hunk.ours}
                selected={choices[hunk.id] === "ours"}
                onSelect={() => choose(hunk.id, "ours")}
                keepLabel={t("conflict.keep")}
              />
              <Side
                title={t("conflict.theirs")}
                label={hunk.theirsLabel}
                body={hunk.theirs}
                selected={choices[hunk.id] === "theirs"}
                onSelect={() => choose(hunk.id, "theirs")}
                keepLabel={t("conflict.keep")}
              />
              {hunk.base !== null ? (
                <details className="rounded-md border border-border/60 px-2 py-1">
                  <summary className="cursor-pointer text-[10px] text-muted-foreground">
                    {t("conflict.base")}
                  </summary>
                  <pre className="mt-1 max-h-32 overflow-auto whitespace-pre-wrap break-words font-mono text-[10.5px] text-muted-foreground">
                    {hunk.base}
                  </pre>
                </details>
              ) : null}
            </div>
          </div>
        ))}
      </div>

      <div className="flex shrink-0 items-center gap-1.5 border-t border-border px-3 py-2">
        <Button size="xs" variant="outline" disabled={!parsed?.hunks.length} onClick={() => chooseAll("ours")}>
          {t("conflict.allOurs")}
        </Button>
        <Button
          size="xs"
          variant="outline"
          disabled={!parsed?.hunks.length}
          onClick={() => chooseAll("theirs")}
        >
          {t("conflict.allTheirs")}
        </Button>
        <span className="ms-auto text-[10px] text-muted-foreground">
          {parsed?.hasMarkers && !ready ? t("conflict.chooseAll") : null}
        </span>
        <Button
          size="sm"
          className="gap-1.5"
          disabled={!ready || !parsed?.hasMarkers || !!busy || binary || truncated}
          onClick={() => void save()}
        >
          {busy === t("busy.savingFile", { name: selected.path }) ? (
            <Loader2 className="size-3.5 animate-spin" />
          ) : (
            <Save className="size-3.5" />
          )}
          {t("conflict.save")}
        </Button>
      </div>
    </div>
  );
}
