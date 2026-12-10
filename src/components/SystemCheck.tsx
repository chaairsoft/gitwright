import { useCallback, useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Copy,
  Download,
  Loader2,
  RefreshCw,
  ShieldAlert,
  Terminal,
} from "lucide-react";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import { installCommands } from "@/lib/system";
import type { DiagnosticsInfo } from "@/lib/types";
import { Button } from "@/components/ui/button";

function CommandHint({ command }: { command: string }) {
  const { t } = useI18n();
  const toast = useStore((s) => s.toast);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(command);
      toast("success", t("system.copied"));
    } catch {
      toast("error", command);
    }
  };

  return (
    <div className="mt-1.5">
      <div className="flex items-center gap-1.5 rounded-md border border-border bg-background/60 px-2 py-1.5">
        <Terminal className="size-3 shrink-0 text-muted-foreground/60" />
        <code
          dir="ltr"
          className="min-w-0 flex-1 break-all font-mono text-[10.5px] text-foreground/85"
        >
          {command}
        </code>
        <Button
          variant="ghost"
          size="sm"
          className="h-5 shrink-0 gap-1 px-1.5 text-[10px]"
          onClick={() => void copy()}
        >
          <Copy className="size-3" />
          {t("system.copy")}
        </Button>
      </div>
      <p className="mt-1 text-[10px] text-muted-foreground/70">{t("system.command")}</p>
    </div>
  );
}

/**
 * Blocks the app when git itself is missing: nothing else can work without it.
 * It is a plain overlay instead of a dialog so the user cannot dismiss it into
 * a broken state.
 */
export function GitMissingGate() {
  const { t } = useI18n();
  const [diagnostics, setDiagnostics] = useState<DiagnosticsInfo | null>(null);
  const [checking, setChecking] = useState(false);

  const check = useCallback(() => {
    setChecking(true);
    api
      .diagnostics()
      .then(setDiagnostics)
      .catch((err) => useStore.getState().toast("error", errorText(err)))
      .finally(() => setChecking(false));
  }, []);

  useEffect(() => {
    check();
  }, [check]);

  if (!diagnostics || diagnostics.gitFound) return null;

  const commands = installCommands(diagnostics);

  return (
    <div className="fixed inset-0 z-[85] flex items-center justify-center bg-background p-6">
      <div className="w-full max-w-lg rounded-xl border border-destructive/30 bg-card p-5 shadow-xl shadow-black/20">
        <div className="flex items-start gap-3">
          <div className="grid size-10 shrink-0 place-items-center rounded-lg bg-destructive/10 ring-1 ring-destructive/25">
            <ShieldAlert className="size-5 text-destructive" />
          </div>
          <div className="min-w-0">
            <h2 className="text-[15px] font-semibold">{t("system.gitRequiredTitle")}</h2>
            <p className="mt-0.5 text-[11.5px] leading-relaxed text-muted-foreground">
              {t("system.gitRequiredBody")}
            </p>
          </div>
        </div>

        {commands.git ? (
          <div className="mt-4">
            <CommandHint command={commands.git} />
          </div>
        ) : null}

        <div className="mt-3 flex flex-wrap items-center gap-2">
          <Button size="sm" onClick={check} disabled={checking} className="gap-1.5">
            {checking ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <RefreshCw className="size-3.5" />
            )}
            {t("system.recheck")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={() => void openUrl(commands.gitDocs)}
          >
            <Download className="size-3.5" />
            {t("system.docs")}
          </Button>
        </div>

        <p className="mt-3 text-[10px] leading-relaxed text-muted-foreground/70">
          {t("system.updateCommands")}
        </p>
      </div>
    </div>
  );
}
