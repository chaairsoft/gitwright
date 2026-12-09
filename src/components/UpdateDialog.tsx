import { lazy, Suspense } from "react";
import { Download, Loader2, Rocket } from "lucide-react";
import { useUpdater, formatBytes, formatDuration } from "@/lib/updater";
import { useI18n } from "@/lib/i18n";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

const MarkdownMessage = lazy(() =>
  import("@/components/MarkdownMessage").then((module) => ({
    default: module.MarkdownMessage,
  })),
);

export function UpdateDialog() {
  const phase = useUpdater((s) => s.phase);
  const version = useUpdater((s) => s.version);
  const notes = useUpdater((s) => s.notes);
  const date = useUpdater((s) => s.date);
  const size = useUpdater((s) => s.size);
  const cached = useUpdater((s) => s.cached);
  const progress = useUpdater((s) => s.progress);
  const received = useUpdater((s) => s.received);
  const total = useUpdater((s) => s.total);
  const speed = useUpdater((s) => s.speed);
  const eta = useUpdater((s) => s.eta);
  const error = useUpdater((s) => s.error);
  const open = useUpdater((s) => s.dialogOpen);
  const close = useUpdater((s) => s.closeDialog);
  const download = useUpdater((s) => s.download);
  const install = useUpdater((s) => s.install);
  const cancel = useUpdater((s) => s.cancel);
  const check = useUpdater((s) => s.check);
  const { t } = useI18n();

  const busy = phase === "downloading" || phase === "installing";
  const ready = phase === "ready" || (phase === "available" && cached);

  return (
    <Dialog open={open} onOpenChange={(value) => !value && close()}>
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Rocket className="size-4 text-primary" />
            {ready ? t("update.readyTitle") : t("update.title")}
          </DialogTitle>
          <DialogDescription>
            {ready && version
              ? t("update.ready", { version })
              : version
                ? t("update.body", { version })
                : t("settings.update.note")}
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-wrap items-center gap-2 text-[10px] text-muted-foreground">
          {date ? <span>{t("update.date", { date })}</span> : null}
          {size ? <span>· {t("update.size", { size: formatBytes(size) })}</span> : null}
        </div>

        {notes ? (
          <div className="max-h-48 overflow-y-auto rounded-md border border-border bg-background/50 px-2.5 py-2 text-[11px] leading-relaxed text-foreground/85">
            <Suspense
              fallback={<div className="whitespace-pre-wrap break-words">{notes}</div>}
            >
              <MarkdownMessage text={notes} className="text-[11px]" />
            </Suspense>
          </div>
        ) : null}

        {busy ? (
          <div className="space-y-1.5">
            <div className="h-1.5 overflow-hidden rounded-full bg-primary/20">
              <div
                className="h-full rounded-full bg-primary transition-[width] duration-200"
                style={{ width: `${progress}%` }}
              />
            </div>
            <p className="text-[10.5px] text-muted-foreground">
              {phase === "installing"
                ? t("update.installing")
                : t("update.progress", {
                    percent: progress,
                    received: formatBytes(received),
                    total: formatBytes(total),
                  })}
            </p>
            {phase === "downloading" && eta !== null && speed > 0 ? (
              <p className="text-[10px] text-muted-foreground/70">
                {t("update.speed", {
                  speed: `${formatBytes(speed)}/s`,
                  eta: formatDuration(eta),
                })}
              </p>
            ) : null}
          </div>
        ) : null}

        {error ? (
          <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive">
            {error}
          </p>
        ) : null}

        <DialogFooter>
          {phase === "downloading" ? (
            <>
              <Button variant="ghost" onClick={close}>
                {t("update.background")}
              </Button>
              <Button variant="outline" onClick={() => void cancel()}>
                {t("update.cancel")}
              </Button>
            </>
          ) : ready ? (
            <>
              <Button variant="ghost" onClick={close}>
                {t("update.later")}
              </Button>
              <Button className="gap-1.5" onClick={() => void install()}>
                <Rocket className="size-3.5" />
                {t("update.restart")}
              </Button>
            </>
          ) : phase === "installing" ? (
            <Button disabled className="gap-1.5">
              <Loader2 className="size-3.5 animate-spin" />
              {t("update.installing")}
            </Button>
          ) : phase === "error" ? (
            <>
              <Button variant="ghost" onClick={close}>
                {t("common.close")}
              </Button>
              <Button onClick={() => void check(true)}>{t("update.retry")}</Button>
            </>
          ) : (
            <>
              <Button variant="ghost" onClick={close}>
                {t("update.later")}
              </Button>
              <Button
                className="gap-1.5"
                disabled={phase !== "available"}
                onClick={() => void download()}
              >
                <Download className="size-3.5" />
                {t("update.install")}
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
