import { useCallback, useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  Loader2,
  RefreshCw,
  ShieldAlert,
  Terminal,
  XCircle,
} from "lucide-react";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import { installCommands } from "@/lib/system";
import type { DiagnosticsInfo, GitIdentity } from "@/lib/types";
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

function ToolRow({
  ok,
  label,
  value,
  note,
  command,
  docs,
}: {
  ok: boolean;
  label: string;
  value: string;
  note?: string;
  command?: string;
  docs?: string;
}) {
  const { t } = useI18n();
  return (
    <div className="rounded-md border border-border/70 bg-background/40 px-2.5 py-2">
      <div className="flex items-center gap-1.5">
        {ok ? (
          <CheckCircle2 className="size-3.5 shrink-0 text-success" />
        ) : (
          <XCircle className="size-3.5 shrink-0 text-destructive" />
        )}
        <span className="text-[11.5px] font-medium">{label}</span>
        <span
          dir="ltr"
          className="ms-auto min-w-0 truncate font-mono text-[10px] text-muted-foreground"
          title={value}
        >
          {value}
        </span>
      </div>
      {note ? (
        <p className="mt-1 text-[10px] leading-relaxed text-muted-foreground/80">{note}</p>
      ) : null}
      {command ? <CommandHint command={command} /> : null}
      {docs ? (
        <Button
          variant="ghost"
          size="sm"
          className="mt-1 h-6 gap-1 px-1.5 text-[10px]"
          onClick={() => void openUrl(docs)}
        >
          <ExternalLink className="size-3" />
          {t("system.docs")}
        </Button>
      ) : null}
    </div>
  );
}

/** Git, gh and the identity, with install commands for what is missing. */
export function SystemPanel({
  diagnostics,
  identity,
  identityLoading,
  identityError,
  checking,
  onRecheck,
  onConfigureIdentity,
}: {
  diagnostics: DiagnosticsInfo | null;
  identity: GitIdentity | null;
  identityLoading: boolean;
  identityError: string | null;
  checking: boolean;
  onRecheck: () => void;
  onConfigureIdentity: () => void;
}) {
  const { t } = useI18n();
  const commands = installCommands(diagnostics);
  const identityOk = Boolean(identity?.effectiveName && identity?.effectiveEmail);
  return (
    <div className="space-y-2">
      <ToolRow
        ok={Boolean(diagnostics?.gitFound)}
        label={t("system.git")}
        value={diagnostics?.gitFound ? diagnostics.git : t("system.missing")}
        command={diagnostics && !diagnostics.gitFound ? commands.git : undefined}
        docs={diagnostics && !diagnostics.gitFound ? commands.gitDocs : undefined}
      />
      <ToolRow
        ok={Boolean(diagnostics?.ghFound)}
        label={t("system.gh")}
        value={diagnostics?.ghFound ? diagnostics.gh : t("system.missing")}
        note={t("system.ghOptional")}
        command={diagnostics && !diagnostics.ghFound ? commands.gh : undefined}
        docs={diagnostics && !diagnostics.ghFound ? commands.ghDocs : undefined}
      />
      <div className="rounded-md border border-border/70 bg-background/40 px-2.5 py-2">
        <div className="flex items-center gap-1.5">
          {identityLoading && identity === null ? (
            <Loader2 className="size-3.5 shrink-0 animate-spin text-muted-foreground" />
          ) : identityOk ? (
            <CheckCircle2 className="size-3.5 shrink-0 text-success" />
          ) : (
            <AlertTriangle className="size-3.5 shrink-0 text-warning" />
          )}
          <span className="text-[11.5px] font-medium">{t("identity.title")}</span>
          {identityLoading && identity === null ? null : identityOk && identity ? (
            <span
              dir="ltr"
              className="ms-auto min-w-0 truncate font-mono text-[10px] text-muted-foreground"
            >
              {identity.effectiveName} &lt;{identity.effectiveEmail}&gt;
            </span>
          ) : (
            <Button
              variant="outline"
              size="sm"
              className="ms-auto h-6 shrink-0 gap-1 px-2 text-[10.5px]"
              onClick={onConfigureIdentity}
            >
              {t("identity.open")}
            </Button>
          )}
        </div>
        <p className="mt-1 text-[10px] leading-relaxed text-muted-foreground/80">
          {identityLoading && identity === null
            ? t("common.loading")
            : identityError && identity === null
              ? identityError
              : identityOk
                ? t("system.identityOk")
                : t("system.identityMissing")}
        </p>
      </div>

      <div className="flex items-center gap-1.5">
        <Button
          variant="ghost"
          size="sm"
          className="h-7 gap-1.5 px-2 text-[10.5px]"
          onClick={onRecheck}
          disabled={checking}
        >
          <RefreshCw className={checking ? "size-3 animate-spin" : "size-3"} />
          {t("system.recheck")}
        </Button>
      </div>
      <p className="text-[10px] leading-relaxed text-muted-foreground/60">
        {t("system.updateCommands")}
      </p>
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
