import { useEffect, useState } from "react";
import { AlertTriangle, Copy, ExternalLink, X } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import { installCommands } from "@/lib/system";
import type { DiagnosticsInfo } from "@/lib/types";
import { Button } from "@/components/ui/button";

const DISMISS_KEY = "gitwright.gh-warning.v1";

/**
 * A non-blocking warning while the GitHub CLI is missing. GitHub features are
 * the only thing that needs it, so it never stops local Git work, and it can be
 * dismissed until the next launch.
 */
export function GhBanner({ onOpenSystemCheck }: { onOpenSystemCheck: () => void }) {
  const { t } = useI18n();
  const toast = useStore((s) => s.toast);
  const [diagnostics, setDiagnostics] = useState<DiagnosticsInfo | null>(null);
  const [dismissed, setDismissed] = useState(() => {
    try {
      return localStorage.getItem(DISMISS_KEY) === "dismissed";
    } catch {
      return false;
    }
  });

  useEffect(() => {
    let cancelled = false;
    const check = () => {
      api
        .diagnostics()
        .then((info) => {
          if (!cancelled) setDiagnostics(info);
        })
        .catch(() => undefined);
    };
    check();
    const onFocus = () => check();
    window.addEventListener("focus", onFocus);
    return () => {
      cancelled = true;
      window.removeEventListener("focus", onFocus);
    };
  }, []);

  if (!diagnostics || diagnostics.ghFound || dismissed) return null;

  const commands = installCommands(diagnostics);

  const copy = async () => {
    if (!commands.gh) {
      onOpenSystemCheck();
      return;
    }
    try {
      await navigator.clipboard.writeText(commands.gh);
      toast("success", t("system.copied"));
    } catch (err) {
      toast("error", errorText(err));
    }
  };

  const hide = () => {
    setDismissed(true);
    try {
      localStorage.setItem(DISMISS_KEY, "dismissed");
    } catch {
      /* private mode */
    }
  };

  return (
    <div className="flex shrink-0 flex-wrap items-center gap-x-2 gap-y-1 border-b border-warning/30 bg-warning/10 px-3 py-1.5">
      <AlertTriangle className="size-3.5 shrink-0 text-warning" />
      <p className="min-w-0 flex-1 text-[11px] leading-snug">
        <span className="font-medium text-foreground">{t("system.ghMissingTitle")}</span>{" "}
        <span className="text-muted-foreground">{t("system.ghMissingBody")}</span>
        {commands.gh ? (
          <code
            dir="ltr"
            className="ms-1.5 rounded border border-border/70 bg-background/50 px-1 py-0.5 font-mono text-[10px] text-foreground/80"
          >
            {commands.gh}
          </code>
        ) : null}
      </p>
      <div className="flex shrink-0 items-center gap-1">
        {commands.gh ? (
          <Button
            variant="outline"
            size="sm"
            className="h-6 gap-1 px-2 text-[10.5px]"
            onClick={() => void copy()}
          >
            <Copy className="size-3" />
            {t("system.installCommand")}
          </Button>
        ) : (
          <Button
            variant="outline"
            size="sm"
            className="h-6 gap-1 px-2 text-[10.5px]"
            onClick={() => void openUrl(commands.ghDocs)}
          >
            <ExternalLink className="size-3" />
            {t("system.docs")}
          </Button>
        )}
        <Button
          variant="ghost"
          size="sm"
          className="h-6 px-2 text-[10.5px]"
          onClick={onOpenSystemCheck}
        >
          {t("system.openCheck")}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="size-6 shrink-0 text-muted-foreground"
          onClick={hide}
          title={t("system.dismiss")}
          aria-label={t("system.dismiss")}
        >
          <X className="size-3.5" />
        </Button>
      </div>
    </div>
  );
}
