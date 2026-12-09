import { useEffect, useRef, useState } from "react";
import { Check, Copy, ExternalLink, Loader2 } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { DeviceCode, GitHubAccount } from "@/lib/types";
import { Button } from "@/components/ui/button";

/**
 * GitHub OAuth device flow. The user approves in the browser; the token is
 * stored by Rust and never reaches this component.
 */
export function GitHubLoginPanel({
  onDone,
  onCancel,
}: {
  onDone: (account: GitHubAccount) => void;
  onCancel: () => void;
}) {
  const { t } = useI18n();
  const toast = useStore((s) => s.toast);
  const [code, setCode] = useState<DeviceCode | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [slow, setSlow] = useState(false);
  const [expired, setExpired] = useState(false);
  const [denied, setDenied] = useState(false);
  const [copied, setCopied] = useState(false);
  const intervalRef = useRef(5);
  const doneRef = useRef(onDone);
  doneRef.current = onDone;

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const device = await api.startGitHubLogin();
        if (cancelled) return;
        setCode(device);
        intervalRef.current = Math.max(1, device.interval);
        setWaiting(true);
        try {
          await navigator.clipboard.writeText(device.userCode);
          setCopied(true);
        } catch {
          /* clipboard is optional */
        }
        await openUrl(device.verificationUri);
      } catch (err) {
        if (!cancelled) setError(errorText(err));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!code) return;
    let cancelled = false;
    let timer: number | undefined;

    const tick = async () => {
      try {
        const result = await api.pollGitHubLogin(code.deviceCode);
        if (cancelled) return;
        if (result.status === "ready") {
          doneRef.current(result.account);
          return;
        }
        if (result.status === "expired") {
          setWaiting(false);
          setExpired(true);
          return;
        }
        if (result.status === "denied") {
          setWaiting(false);
          setDenied(true);
          return;
        }
        intervalRef.current = Math.max(1, result.interval);
        setSlow(result.status === "slowDown");
        timer = window.setTimeout(tick, intervalRef.current * 1000);
      } catch (err) {
        if (!cancelled) {
          setWaiting(false);
          setError(errorText(err));
        }
      }
    };

    timer = window.setTimeout(tick, intervalRef.current * 1000);
    return () => {
      cancelled = true;
      if (timer) window.clearTimeout(timer);
    };
  }, [code]);

  const copy = async () => {
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code.userCode);
      setCopied(true);
      toast("success", t("settings.github.copied"));
    } catch {
      toast("error", code.userCode);
    }
  };

  if (error) {
    return (
      <div className="mt-1.5 rounded-md border border-destructive/25 bg-destructive/10 px-2.5 py-2">
        <p className="text-[10.5px] leading-relaxed text-destructive">{error}</p>
        <Button
          variant="ghost"
          size="sm"
          className="mt-1 h-6 px-1.5 text-[10px]"
          onClick={onCancel}
        >
          {t("settings.github.cancel")}
        </Button>
      </div>
    );
  }

  if (!code) {
    return (
      <div className="mt-1.5 flex items-center gap-2 rounded-md border border-border/70 bg-background/40 px-2.5 py-2 text-[10.5px] text-muted-foreground">
        <Loader2 className="size-3.5 animate-spin" />
        {t("settings.github.starting")}
      </div>
    );
  }

  return (
    <div className="mt-1.5 space-y-1.5 rounded-md border border-primary/25 bg-primary/[0.06] px-2.5 py-2">
      <p className="text-[10.5px] text-muted-foreground">
        {expired
          ? t("settings.github.expired")
          : denied
            ? t("settings.github.denied")
            : t("settings.github.code")}
      </p>

      {!expired && !denied ? (
        <>
          <div className="flex items-center gap-1.5">
            <code
              dir="ltr"
              className="rounded border border-border bg-background/70 px-2 py-1 font-mono text-[15px] font-semibold tracking-[0.18em] text-foreground"
            >
              {code.userCode}
            </code>
            <Button
              variant="outline"
              size="sm"
              className="h-7 gap-1 px-2 text-[10px]"
              onClick={() => void copy()}
            >
              {copied ? <Check className="size-3" /> : <Copy className="size-3" />}
              {t("settings.github.copyCode")}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="h-7 gap-1 px-2 text-[10px]"
              onClick={() => void openUrl(code.verificationUri)}
            >
              <ExternalLink className="size-3" />
              {t("settings.github.open")}
            </Button>
          </div>

          <div className="flex items-center gap-1.5 text-[10px] text-muted-foreground">
            {waiting ? <Loader2 className="size-3 animate-spin" /> : null}
            {slow ? t("settings.github.slowDown") : t("settings.github.waiting")}
          </div>
          <p className="text-[9.5px] leading-relaxed text-muted-foreground/70">
            {t("settings.github.scopes")}
          </p>
        </>
      ) : null}

      <Button
        variant="ghost"
        size="sm"
        className="h-6 px-1.5 text-[10px]"
        onClick={onCancel}
      >
        {t("settings.github.cancel")}
      </Button>
    </div>
  );
}
