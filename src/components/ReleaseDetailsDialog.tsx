import { lazy, Suspense, useEffect, useState } from "react";
import { FileText, Loader2 } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import { formatBytes } from "@/lib/updater";
import type { ReleaseDetails } from "@/lib/types";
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

const statusClass =
  "rounded bg-muted/60 px-1.5 py-0.5 text-[9.5px] font-medium text-muted-foreground";

export function ReleaseDetailsDialog({
  open,
  onOpenChange,
  tag,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  tag: string;
}) {
  const root = useStore((s) => s.state?.summary.root);
  const { t, locale } = useI18n();
  const [release, setRelease] = useState<ReleaseDetails | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !root || !tag) return;
    let cancelled = false;
    setLoading(true);
    setError(null);
    setRelease(null);
    api
      .releaseByTag(root, tag)
      .then((value) => {
        if (!cancelled) setRelease(value);
      })
      .catch((err) => {
        if (!cancelled) setError(errorText(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, root, tag]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[85vh] max-w-lg overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <FileText className="size-4 text-primary" />
            {t("repo.releaseDetails")}
          </DialogTitle>
          <DialogDescription className="font-mono">{tag}</DialogDescription>
        </DialogHeader>

        {loading ? (
          <div className="flex items-center justify-center gap-2 py-8 text-[11px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" />
            {t("repo.releaseLoading")}
          </div>
        ) : error ? (
          <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive">
            {error}
          </p>
        ) : !release ? (
          <p className="py-4 text-[11.5px] leading-relaxed text-muted-foreground">
            {t("repo.releaseNone", { tag })}
          </p>
        ) : (
          <div className="space-y-3">
            <div>
              <h3 className="text-[13px] font-semibold">{release.name || release.tagName}</h3>
              <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[10px] text-muted-foreground">
                {release.draft ? <span className={statusClass}>{t("repo.releaseDraft")}</span> : null}
                {release.prerelease ? (
                  <span className={statusClass}>{t("repo.releasePrerelease")}</span>
                ) : null}
                {release.publishedAt ? (
                  <span>
                    {t("repo.releasePublished", {
                      date: new Date(release.publishedAt).toLocaleDateString(locale),
                    })}
                  </span>
                ) : null}
                {release.author ? (
                  <span>{t("repo.releaseBy", { author: release.author })}</span>
                ) : null}
              </div>
            </div>

            <div className="max-h-64 overflow-y-auto rounded-md border border-border bg-background/50 px-3 py-2">
              {release.body ? (
                <Suspense
                  fallback={<div className="whitespace-pre-wrap text-[11px]">{release.body}</div>}
                >
                  <MarkdownMessage text={release.body} className="text-[11px]" />
                </Suspense>
              ) : (
                <p className="text-[11px] text-muted-foreground">{t("repo.releaseNoNotes")}</p>
              )}
            </div>

            <div>
              <p className="mb-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
                {t("repo.releaseAssets")}
              </p>
              {release.assets.length === 0 ? (
                <p className="text-[11px] text-muted-foreground">{t("repo.releaseNoAssets")}</p>
              ) : (
                <div className="space-y-1">
                  {release.assets.map((asset) => (
                    <div
                      key={asset.name}
                      className="flex items-center gap-2 rounded-md border border-border bg-card/40 px-2 py-1.5"
                    >
                      <span className="min-w-0 flex-1 truncate font-mono text-[10.5px] text-foreground/85">
                        {asset.name}
                      </span>
                      <span className="shrink-0 text-[10px] text-muted-foreground">
                        {formatBytes(asset.size)}
                      </span>
                      <Button
                        variant="ghost"
                        size="sm"
                        className="h-6 shrink-0 px-1.5 text-[10px]"
                        onClick={() => void openUrl(asset.downloadUrl)}
                      >
                        {t("repo.releaseDownload")}
                      </Button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("common.close")}
          </Button>
          {release ? (
            <Button onClick={() => void openUrl(release.htmlUrl)}>
              {t("repo.releaseOpen")}
            </Button>
          ) : null}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
