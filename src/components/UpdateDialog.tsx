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

export function UpdateDialog() {
  const phase = useUpdater((s) => s.phase);
  const version = useUpdater((s) => s.version);
  const notes = useUpdater((s) => s.notes);
  const date = useUpdater((s) => s.date);
  const progress = useUpdater((s) => s.progress);
  const received = useUpdater((s) => s.received);
  const total = useUpdater((s) => s.total);
  const speed = useUpdater((s) => s.speed);
  const eta = useUpdater((s) => s.eta);
  const error = useUpdater((s) => s.error);
  const open = useUpdater((s) => s.dialogOpen);
  const close = useUpdater((s) => s.closeDialog);
  const download = useUpdater((s) => s.download);
  const { t } = useI18n();

  const busy = phase === "downloading" || phase === "installing";

  return (
    <Dialog open={open} onOpenChange={(value) => !value && close()}>
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Rocket className="size-4 text-primary" />
            {t("update.title")}
          </DialogTitle>
          <DialogDescription>
            {version
              ? t("update.body", { version })
              : t("settings.update.note")}
          </DialogDescription>
        </DialogHeader>

        {date ? (
          <p className="text-[10px] text-muted-foreground">
            {t("update.date", { date })}
          </p>
        ) : null}

        {notes ? (
          <div className="max-h-48 overflow-y-auto whitespace-pre-wrap break-words rounded-md border border-border bg-background/50 px-2.5 py-2 text-[11px] leading-relaxed text-foreground/85">
            {notes}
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
          <Button variant="ghost" onClick={close} disabled={phase === "installing"}>
            {busy ? t("update.background") : t("update.later")}
          </Button>
          <Button
            className="gap-1.5"
            disabled={phase !== "available"}
            onClick={() => void download()}
          >
            {phase === "downloading" ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Download className="size-3.5" />
            )}
            {t("update.install")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
