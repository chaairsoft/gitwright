import { useEffect, useMemo, useState } from "react";
import { Fingerprint, Loader2, RefreshCw } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import type { BlameLine, BlameResult } from "@/lib/types";
import { timeAgo } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

const COLORS = ["#7c5cf2", "#2f9e78", "#c08435", "#5b8def", "#b4559a", "#4aa3a3"];

function colorFor(oid: string) {
  let hash = 0;
  for (let i = 0; i < oid.length; i++) hash = (hash * 31 + oid.charCodeAt(i)) >>> 0;
  return COLORS[hash % COLORS.length];
}

function isUncommitted(line: BlameLine) {
  return /^0+$/.test(line.oid);
}

export function BlameDialog({
  open,
  onOpenChange,
  initialPath,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  initialPath: string | null;
}) {
  const state = useStore((s) => s.state);
  const toast = useStore((s) => s.toast);
  const { t, locale } = useI18n();

  const [path, setPath] = useState("");
  const [rev, setRev] = useState("");
  const [data, setData] = useState<BlameResult | null>(null);
  const [loading, setLoading] = useState(false);

  const load = async (targetPath: string, targetRev: string) => {
    if (!state || !targetPath.trim()) return;
    setLoading(true);
    try {
      setData(
        await api.blame(
          state.summary.root,
          targetPath.trim(),
          targetRev.trim() || null,
        ),
      );
    } catch (err) {
      setData(null);
      toast("error", errorText(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    const next = initialPath ?? "";
    setPath(next);
    setRev("");
    setData(null);
    if (next) void load(next, "");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, initialPath, state]);

  const blocks = useMemo(() => {
    if (!data) return [];
    return data.lines.map((line, i) => ({
      line,
      start: i === 0 || data.lines[i - 1].oid !== line.oid,
    }));
  }, [data]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-5xl max-h-[88vh] overflow-hidden flex flex-col">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Fingerprint className="size-4 text-primary" />
            {t("blame.title")}
          </DialogTitle>
          <DialogDescription className="space-y-1.5">
            <span className="block">
              {t("blame.desc")}
            </span>
            <span className="flex items-center gap-1.5 pt-0.5">
              <Input
                value={path}
                onChange={(e) => setPath(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void load(path, rev);
                }}
                placeholder={t("blame.pathPlaceholder")}
                spellCheck={false}
                className="h-7 flex-1 font-mono text-[11px]"
              />
              <Input
                value={rev}
                onChange={(e) => setRev(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void load(path, rev);
                }}
                placeholder={t("blame.revPlaceholder")}
                spellCheck={false}
                className="h-7 w-32 font-mono text-[11px]"
              />
              <Button
                size="sm"
                variant="secondary"
                className="h-7 gap-1"
                onClick={() => void load(path, rev)}
                disabled={loading || !path.trim()}
              >
                {loading ? (
                  <Loader2 className="size-3 animate-spin" />
                ) : (
                  <RefreshCw className="size-3" />
                )}
                {t("blame.run")}
              </Button>
            </span>
          </DialogDescription>
        </DialogHeader>

        <div className="min-h-0 flex-1 overflow-auto rounded-md border border-border bg-background/40">
          {loading && !data ? (
            <div className="flex h-40 items-center justify-center">
              <Loader2 className="size-5 animate-spin text-muted-foreground" />
            </div>
          ) : !data ? (
            <div className="flex h-40 items-center justify-center px-6 text-center text-[11px] text-muted-foreground">
              {t("blame.pick")}
            </div>
          ) : data.binary ? (
            <div className="p-6 text-[11px] text-muted-foreground">
              {t("blame.binary")}
            </div>
          ) : data.lines.length === 0 ? (
            <div className="p-6 text-[11px] text-muted-foreground">
              {t("blame.empty")}
            </div>
          ) : (
            <div className="w-max min-w-full font-mono text-[11.5px]">
              {blocks.map(({ line, start }) => {
                const uncommitted = isUncommitted(line);
                const tint = uncommitted ? "#8a8a95" : colorFor(line.oid);
                return (
                  <div
                    key={line.lineNo}
                    className="grid grid-cols-[4.6rem_6.5rem_2.6rem_2.6rem_1fr] border-s-2 hover:bg-accent/40"
                    style={{ borderLeftColor: tint }}
                    title={`${line.author} · ${new Date(line.authorTime * 1000).toLocaleString()} · ${line.summary}`}
                  >
                    <span
                      className="truncate px-1.5 py-[1px] text-[9.5px]"
                      style={{
                        color: tint,
                        borderTop: start ? "1px solid hsl(var(--border))" : undefined,
                      }}
                    >
                      {uncommitted ? t("blame.uncommitted") : line.shortOid}
                    </span>
                    <span
                      className="truncate px-1.5 py-[1px] text-[10px] text-foreground/75"
                      style={{ borderTop: start ? "1px solid hsl(var(--border))" : undefined }}
                    >
                      {line.author || "unknown"}
                    </span>
                    <span
                      className="px-1 py-[1px] text-end text-[9.5px] text-muted-foreground/60"
                      style={{ borderTop: start ? "1px solid hsl(var(--border))" : undefined }}
                    >
                      {line.authorTime ? timeAgo(line.authorTime, locale) : ""}
                    </span>
                    <span
                      className="select-none border-e border-border/40 px-1.5 py-[1px] text-end text-[9.5px] text-muted-foreground/40"
                      style={{ borderTop: start ? "1px solid hsl(var(--border))" : undefined }}
                    >
                      {line.lineNo}
                    </span>
                    <span
                      dir="ltr"
                      className="whitespace-pre px-2 py-[1px] text-start text-foreground/85"
                      style={{ borderTop: start ? "1px solid hsl(var(--border))" : undefined }}
                    >
                      {line.content || " "}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="flex items-center gap-2 pt-1 text-[10px] text-muted-foreground/60">
          <Fingerprint className="size-3" />
          <span>
            {data ? t("blame.lines", { count: data.lines.length }) : "—"}
            {data?.truncated ? ` · ${t("blame.truncated")}` : ""}
            {data?.revision ? ` · ${data.revision}` : ` · ${t("blame.workingTree")}`}
          </span>
          <span className="ms-auto">{t("blame.hint")}</span>
        </div>
      </DialogContent>
    </Dialog>
  );
}
