import { lazy, Suspense, useEffect, useState } from "react";
import { Channel } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { Download, FileText, FolderOpen, Loader2, Rocket } from "lucide-react";
import { api, errorCode, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import { formatBytes } from "@/lib/updater";
import type { AssetProgress, ReleaseAsset, ReleaseDetails } from "@/lib/types";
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

function safeFileName(name: string) {
  const cleaned = name
    .replace(/[\\/:*?"<>|\u0000-\u001f]/g, "_")
    .replace(/^\.+/, "")
    .trim();
  return cleaned || "download";
}

export function ReleaseDetailsDialog({
  open,
  onOpenChange,
  tag,
  initialPublish = false,
  onPublished,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  tag: string;
  /** Open with the irreversible-publish warning already expanded. */
  initialPublish?: boolean;
  onPublished?: () => void;
}) {
  const root = useStore((s) => s.state?.summary.root);
  const { t, locale } = useI18n();
  const [release, setRelease] = useState<ReleaseDetails | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [downloading, setDownloading] = useState<{
    assetId: number;
    received: number;
    total: number | null;
  } | null>(null);
  const [downloaded, setDownloaded] = useState<{ assetId: number; path: string } | null>(
    null,
  );
  const [publishing, setPublishing] = useState(false);
  const [confirmPublish, setConfirmPublish] = useState(false);
  const toast = useStore((s) => s.toast);

  useEffect(() => {
    if (!open || !root || !tag) return;
    let cancelled = false;
    setLoading(true);
    setError(null);
    setRelease(null);
    setDownloading(null);
    setDownloaded(null);
    setPublishing(false);
    setConfirmPublish(initialPublish);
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
  }, [open, root, tag, initialPublish]);

  const handleOpenChange = (next: boolean) => {
    if (!next && downloading) void api.cancelReleaseDownload();
    onOpenChange(next);
  };

  const startDownload = async (asset: ReleaseAsset) => {
    if (!root || downloading) return;
    let destination: string | null;
    try {
      destination = await save({ defaultPath: safeFileName(asset.name) });
    } catch (err) {
      toast("error", errorText(err));
      return;
    }
    if (!destination) return;
    setDownloaded(null);
    setDownloading({ assetId: asset.id, received: 0, total: asset.size || null });
    const channel = new Channel<AssetProgress>();
    channel.onmessage = (event) => {
      if (event.event === "started") {
        setDownloading((previous) =>
          previous && previous.assetId === asset.id
            ? { ...previous, received: 0, total: event.total ?? previous.total }
            : previous,
        );
      } else if (event.event === "progress") {
        setDownloading((previous) =>
          previous && previous.assetId === asset.id
            ? {
                ...previous,
                received: event.received,
                total: event.total ?? previous.total,
              }
            : previous,
        );
      } else {
        setDownloading(null);
        setDownloaded({ assetId: asset.id, path: event.path });
        toast("success", t("repo.releaseDownloaded", { name: asset.name }));
      }
    };
    try {
      await api.downloadReleaseAsset(root, asset.id, destination, channel);
    } catch (err) {
      setDownloading(null);
      if (errorCode(err) === "cancelled") {
        toast("info", t("repo.releaseDownloadCancelled"));
      } else {
        toast("error", errorText(err));
      }
    }
  };

  const cancelDownload = async () => {
    await api.cancelReleaseDownload();
  };

  const publishDraft = async () => {
    if (!root || !release || publishing) return;
    setPublishing(true);
    try {
      await api.publishRelease(root, release.tagName, true);
      toast("success", t("repo.releasePublishDone", { tag: release.tagName }));
      setConfirmPublish(false);
      setRelease((previous) => (previous ? { ...previous, draft: false } : previous));
      const updated = await api.releaseByTag(root, release.tagName);
      if (updated) setRelease(updated);
      onPublished?.();
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setPublishing(false);
    }
  };

  const percent =
    downloading?.total && downloading.total > 0
      ? Math.min(100, Math.round((downloading.received / downloading.total) * 100))
      : null;

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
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

            {release.draft ? (
              confirmPublish ? (
                <div className="rounded-md border border-destructive/25 bg-destructive/10 px-2.5 py-2">
                  <p className="text-[10.5px] leading-snug text-destructive">
                    {t("repo.releasePublishWarn")}
                  </p>
                  <div className="mt-2 flex justify-end gap-2">
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => setConfirmPublish(false)}
                      disabled={publishing}
                    >
                      {t("common.cancel")}
                    </Button>
                    <Button
                      size="sm"
                      className="gap-1.5"
                      onClick={publishDraft}
                      disabled={publishing}
                    >
                      {publishing ? (
                        <Loader2 className="size-3.5 animate-spin" />
                      ) : (
                        <Rocket className="size-3.5" />
                      )}
                      {t("repo.releasePublishConfirm")}
                    </Button>
                  </div>
                </div>
              ) : (
                <Button
                  variant="outline"
                  size="sm"
                  className="gap-1.5"
                  onClick={() => setConfirmPublish(true)}
                >
                  <Rocket className="size-3.5" />
                  {t("repo.releasePublish")}
                </Button>
              )
            ) : null}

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
                      {downloading?.assetId === asset.id ? (
                        <div className="flex shrink-0 items-center gap-1.5">
                          <div className="h-1 w-14 overflow-hidden rounded-full bg-primary/20">
                            <div
                              className="h-full rounded-full bg-primary transition-[width]"
                              style={{ width: `${percent ?? 0}%` }}
                            />
                          </div>
                          <span className="w-14 text-end text-[9.5px] text-muted-foreground">
                            {formatBytes(downloading.received)}
                          </span>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-6 shrink-0 px-1.5 text-[10px]"
                            onClick={() => void cancelDownload()}
                          >
                            {t("repo.releaseCancel")}
                          </Button>
                        </div>
                      ) : downloaded?.assetId === asset.id ? (
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-6 shrink-0 gap-1 px-1.5 text-[10px]"
                          onClick={() => void revealItemInDir(downloaded.path)}
                        >
                          <FolderOpen className="size-3" />
                          {t("repo.releaseShow")}
                        </Button>
                      ) : (
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-6 shrink-0 gap-1 px-1.5 text-[10px]"
                          disabled={!!downloading}
                          onClick={() => void startDownload(asset)}
                        >
                          <Download className="size-3" />
                          {t("repo.releaseDownload")}
                        </Button>
                      )}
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
