import { useEffect, useRef, useState } from "react";
import { FileText, Loader2 } from "lucide-react";
import { api, errorText } from "@/lib/ipc";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { ReleasePreview, ReleaseWarning } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/input";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

const KIND_KEYS: Record<string, MessageKey> = {
  npm: "release.prepare.kind.npm",
  json: "release.prepare.kind.json",
  tauri: "release.prepare.kind.tauri",
  cargo: "release.prepare.kind.cargo",
  cargoLock: "release.prepare.kind.cargoLock",
  python: "release.prepare.kind.python",
  composer: "release.prepare.kind.composer",
  pubspec: "release.prepare.kind.pubspec",
  dotnet: "release.prepare.kind.dotnet",
  gradle: "release.prepare.kind.gradle",
  ruby: "release.prepare.kind.ruby",
  elixir: "release.prepare.kind.elixir",
  helm: "release.prepare.kind.helm",
  cabal: "release.prepare.kind.cabal",
  plain: "release.prepare.kind.plain",
  changelog: "release.prepare.kind.changelog",
  other: "release.prepare.kind.other",
};

function today() {
  const now = new Date();
  const local = new Date(now.getTime() - now.getTimezoneOffset() * 60_000);
  return local.toISOString().slice(0, 10);
}

export function PrepareReleaseDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const root = useStore((s) => s.state?.summary.root);
  const refresh = useStore((s) => s.refresh);
  const setTab = useStore((s) => s.setTab);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();

  const [current, setCurrent] = useState("");
  const [target, setTarget] = useState("");
  const [date, setDate] = useState(today);
  const [includeOther, setIncludeOther] = useState(false);
  const [preview, setPreview] = useState<ReleasePreview | null>(null);
  const [detected, setDetected] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [loading, setLoading] = useState(false);
  const [applying, setApplying] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const requestRef = useRef(0);
  const startedRef = useRef(false);

  const runPreview = async (
    nextCurrent: string,
    nextTarget: string,
    nextDate: string,
    nextOther: boolean,
    initial = false,
  ) => {
    if (!root) return;
    const request = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      const result = await api.releasePreview(
        root,
        nextCurrent.trim() || null,
        nextTarget.trim() || null,
        nextDate,
        nextOther,
      );
      if (request !== requestRef.current) return;
      setPreview(result);
      setDetected(result.detectedVersion ?? null);
      if (initial) {
        setCurrent(result.currentVersion ?? "");
      }
      if ((initial || !nextTarget.trim()) && result.version) {
        setTarget(result.version);
      }
      setSelected(
        new Set(result.changes.filter((change) => change.selected).map((change) => change.path)),
      );
    } catch (err) {
      if (request !== requestRef.current) return;
      setError(errorText(err));
    } finally {
      if (request === requestRef.current) setLoading(false);
    }
  };

  useEffect(() => {
    if (!open || !root) return;
    startedRef.current = false;
    requestRef.current += 1;
    const nextDate = today();
    setCurrent("");
    setTarget("");
    setDate(nextDate);
    setIncludeOther(false);
    setPreview(null);
    setDetected(null);
    setSelected(new Set());
    setError(null);
    setLoading(false);
    setApplying(false);
    void runPreview("", "", nextDate, false, true).finally(() => {
      startedRef.current = true;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, root]);

  useEffect(() => {
    if (!open || !root || !startedRef.current) return;
    const timer = window.setTimeout(() => {
      void runPreview(current, target, date, includeOther);
    }, 350);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, root, current, target, date, includeOther]);

  const toggle = (path: string) => {
    setSelected((existing) => {
      const next = new Set(existing);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const applyRelease = async () => {
    if (!root || !preview?.version || selected.size === 0) return;
    setApplying(true);
    setError(null);
    try {
      const changed = await api.releaseApply(
        root,
        current.trim() || null,
        preview.version,
        date,
        [...selected],
      );
      toast("success", t("release.prepare.applied", { count: changed.length }));
      onOpenChange(false);
      setTab("changes");
      await refresh();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setApplying(false);
    }
  };

  const warningText = (warning: ReleaseWarning) => {
    switch (warning.code) {
      case "versionsDiffer":
        return t("release.prepare.warn.versionsDiffer", { detail: warning.detail ?? "" });
      case "noVersion":
        return t("release.prepare.warn.noVersion");
      case "scanLimited":
        return t("release.prepare.warn.scanLimited", { count: warning.detail ?? "" });
      case "noUnreleased":
        return t("release.prepare.warn.noUnreleased", { path: warning.detail ?? "" });
      case "noChanges":
        return t("release.prepare.warn.noChanges");
      default:
        return warning.detail ?? warning.code;
    }
  };

  const kindLabel = (kind: string) => {
    const key = KIND_KEYS[kind];
    return key ? t(key) : kind;
  };

  const changes = preview?.changes ?? [];
  const otherCount = changes.filter((change) => change.kind === "other").length;
  const normalizedTarget = target.trim().replace(/^[vV]/, "");
  const targetMatches = Boolean(preview?.version) && preview!.version === normalizedTarget;
  const canApply =
    targetMatches && selected.size > 0 && date.trim() !== "" && !error && !loading && !applying;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[88vh] max-w-xl overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <FileText className="size-4 text-primary" />
            {t("release.prepare.title")}
          </DialogTitle>
          <DialogDescription>{t("release.prepare.desc")}</DialogDescription>
        </DialogHeader>

        <div className="space-y-3">
          <div className="grid grid-cols-2 gap-2">
            <Field
              label={t("release.prepare.current")}
              hint={
                detected
                  ? t("release.prepare.currentDetected")
                  : t("release.prepare.currentMissing")
              }
            >
              <Input
                value={current}
                onChange={(event) => setCurrent(event.target.value)}
                placeholder="1.2.3"
                spellCheck={false}
                readOnly={detected !== null}
                aria-readonly={detected !== null}
                className={`font-mono text-[12px] ${detected ? "bg-muted/40" : ""}`}
              />
            </Field>
            <Field label={t("release.prepare.version")}>
              <Input
                value={target}
                onChange={(event) => setTarget(event.target.value)}
                placeholder="1.2.4"
                spellCheck={false}
                className="font-mono text-[12px]"
              />
            </Field>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {preview?.suggestions
              ? (["patch", "minor", "major"] as const).map((kind) => (
                  <Button
                    key={kind}
                    variant="outline"
                    size="sm"
                    className="h-6 px-2 text-[10px]"
                    onClick={() => setTarget(preview.suggestions![kind])}
                  >
                    {t(`release.prepare.${kind}` as MessageKey)} {preview.suggestions![kind]}
                  </Button>
                ))
              : null}
            <div className="ms-auto flex items-center gap-1.5">
              <span className="text-[10px] text-muted-foreground">
                {t("release.prepare.date")}
              </span>
              <Input
                type="date"
                value={date}
                onChange={(event) => setDate(event.target.value)}
                className="h-7 w-[135px] text-[11px]"
              />
            </div>
          </div>

          <div className="rounded-md border border-border bg-card/40 px-2.5 py-2">
            <label className="flex items-start gap-2">
              <input
                type="checkbox"
                className="mt-0.5 size-3.5 shrink-0 accent-primary"
                checked={includeOther}
                disabled={!preview?.currentVersion}
                onChange={(event) => setIncludeOther(event.target.checked)}
              />
              <span className="flex-1 text-[11px] leading-snug">
                {t("release.prepare.findOther", {
                  version: preview?.currentVersion ?? current,
                })}
              </span>
            </label>
            <p className="ms-5 mt-1 text-[10px] leading-snug text-muted-foreground/70">
              {t("release.prepare.findOtherHint")}
            </p>
            {includeOther ? (
              <p className="ms-5 mt-0.5 text-[9.5px] text-muted-foreground">
                {loading
                  ? t("release.prepare.otherSearching")
                  : otherCount > 0
                    ? t("release.prepare.otherFound", { count: otherCount })
                    : t("release.prepare.otherNone")}
              </p>
            ) : null}
          </div>

          {error ? (
            <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive">
              {error}
            </p>
          ) : null}

          {loading && !preview ? (
            <div className="flex items-center justify-center gap-2 py-6 text-[11px] text-muted-foreground">
              <Loader2 className="size-3.5 animate-spin" />
              {t("release.prepare.loading")}
            </div>
          ) : (
            <>
              <div className="flex items-center justify-between">
                <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                  {t("release.prepare.files")}
                </p>
                <span className="text-[10px] text-muted-foreground">
                  {t("release.prepare.selected", { count: selected.size })}
                </span>
              </div>

              {changes.length === 0 ? (
                <p className="py-3 text-[11.5px] leading-relaxed text-muted-foreground">
                  {t("release.prepare.noFiles")}
                </p>
              ) : (
                <div className="max-h-64 space-y-1 overflow-y-auto pe-1">
                  {changes.map((change) => (
                    <div
                      key={change.path}
                      className="rounded-md border border-border bg-background/40 px-2 py-1.5"
                    >
                      <label className="flex items-center gap-2">
                        <input
                          type="checkbox"
                          className="size-3.5 shrink-0 accent-primary"
                          checked={selected.has(change.path)}
                          onChange={() => toggle(change.path)}
                        />
                        <span className="min-w-0 flex-1 truncate font-mono text-[10.5px] text-foreground/85">
                          {change.path}
                        </span>
                        <span className="shrink-0 rounded bg-muted/60 px-1.5 py-0.5 text-[9px] text-muted-foreground">
                          {kindLabel(change.kind)}
                        </span>
                        <span className="shrink-0 font-mono text-[9.5px] text-muted-foreground">
                          {change.current} → {preview?.version || "…"}
                        </span>
                      </label>
                      {change.note ? (
                        <p className="ms-5 mt-0.5 text-[9.5px] text-muted-foreground/70">
                          {change.note === "generated"
                            ? t("release.prepare.note.generated")
                            : change.note === "differentVersion"
                              ? t("release.prepare.note.differentVersion")
                              : change.note === "otherMatches"
                                ? t("release.prepare.note.otherMatches")
                                : change.note}
                        </p>
                      ) : null}
                      {change.samples.length > 0 ? (
                        <div className="ms-5 mt-1 space-y-0.5">
                          {change.samples.map((sample) => (
                            <div
                              key={`${change.path}-${sample.line}`}
                              className="truncate rounded bg-muted/30 px-1.5 py-0.5 font-mono text-[9.5px] leading-relaxed"
                            >
                              <span className="me-1.5 text-muted-foreground/50">
                                {sample.line}
                              </span>
                              <span className="text-muted-foreground line-through">
                                {sample.before}
                              </span>
                              <span className="mx-1 text-muted-foreground/50">→</span>
                              <span className="text-success">{sample.after}</span>
                            </div>
                          ))}
                        </div>
                      ) : null}
                    </div>
                  ))}
                </div>
              )}
            </>
          )}

          {preview?.warnings.length ? (
            <div className="space-y-1">
              {preview.warnings.map((warning, index) => (
                <p
                  key={`${warning.code}-${index}`}
                  className="rounded-md border border-warning/25 bg-warning/10 px-2 py-1 text-[10.5px] leading-snug text-warning"
                >
                  {warningText(warning)}
                </p>
              ))}
            </div>
          ) : null}

          <p className="text-[10.5px] leading-relaxed text-muted-foreground/70">
            {t("release.prepare.onlyFiles")}
          </p>
        </div>

        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)} disabled={applying}>
            {t("common.cancel")}
          </Button>
          <Button onClick={applyRelease} disabled={!canApply} className="gap-1.5">
            {applying ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <FileText className="size-3.5" />
            )}
            {t("release.prepare.apply")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
