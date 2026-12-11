import { useEffect, useState } from "react";
import { AlertTriangle, Loader2, Rocket } from "lucide-react";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

export function PublishReleaseDialog({
  open,
  tag,
  onOpenChange,
  onPublished,
}: {
  open: boolean;
  tag: string;
  onOpenChange: (open: boolean) => void;
  onPublished?: () => void;
}) {
  const root = useStore((s) => s.state?.summary.root);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();
  const [publishing, setPublishing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setPublishing(false);
    setError(null);
  }, [open, tag]);

  const publish = async () => {
    if (!root || !tag || publishing) return;
    setPublishing(true);
    setError(null);
    try {
      await api.publishRelease(root, tag, true);
      toast("success", t("repo.releasePublishDone", { tag }));
      onPublished?.();
      onOpenChange(false);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setPublishing(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-sm">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Rocket className="size-4 text-primary" />
            {t("repo.releasePublishTitle")}
          </DialogTitle>
          <DialogDescription className="font-mono">{tag}</DialogDescription>
        </DialogHeader>

        <div className="flex items-start gap-2 rounded-md border border-destructive/25 bg-destructive/10 px-2.5 py-2">
          <AlertTriangle className="mt-0.5 size-3.5 shrink-0 text-destructive" />
          <p className="text-[11px] leading-relaxed text-destructive">
            {t("repo.releasePublishWarn")}
          </p>
        </div>

        {error ? (
          <p className="mt-2 rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive">
            {error}
          </p>
        ) : null}

        <DialogFooter>
          <Button
            variant="ghost"
            onClick={() => onOpenChange(false)}
            disabled={publishing}
          >
            {t("common.cancel")}
          </Button>
          <Button className="gap-1.5" onClick={publish} disabled={publishing}>
            {publishing ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Rocket className="size-3.5" />
            )}
            {t("repo.releasePublishConfirm")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
