import { memo } from "react";
import { GitCommitHorizontal, Loader2, ShieldAlert, Sparkles } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

function CommitComposerBase() {
  const state = useStore((s) => s.state);
  const message = useStore((s) => s.message);
  const setMessage = useStore((s) => s.setMessage);
  const amend = useStore((s) => s.amend);
  const setAmend = useStore((s) => s.setAmend);
  const busy = useStore((s) => s.busy);
  const generate = useStore((s) => s.generateMessage);
  const commit = useStore((s) => s.commit);
  const { t } = useI18n();

  if (!state) return null;

  const stagedCount = state.files.filter((f) => f.staged).length;
  const canCommit = message.trim().length > 0 && (stagedCount > 0 || amend) && !busy;
  const lines = message.split("\n");
  const subject = lines[0] ?? "";

  return (
    <div className="shrink-0 border-t border-border bg-panel/60 p-3">
      {state.summary.protectedBranch ? (
        <div className="mb-2 flex items-center gap-1.5 rounded-md border border-warning/25 bg-warning/10 px-2 py-1 text-[10.5px] text-warning">
          <ShieldAlert className="size-3" />
          {t("composer.protected", { branch: state.summary.branch })}
        </div>
      ) : null}

      <div className="relative">
        <Textarea
          dir="auto"
          value={message}
          onChange={(e) => setMessage(e.target.value)}
          onKeyDown={(e) => {
            if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
              e.preventDefault();
              if (canCommit) commit();
            }
          }}
          rows={3}
          placeholder={t("composer.placeholder")}
          className="min-h-[72px] pe-3"
          spellCheck={false}
        />
      </div>

      <div className="mt-2 flex items-center gap-2">
        <label className="flex cursor-pointer items-center gap-1.5 text-[11px] text-muted-foreground">
          <Switch checked={amend} onCheckedChange={setAmend} disabled={!!busy} />
          {t("composer.amend")}
        </label>

        <span className="shrink-0 whitespace-nowrap text-[10.5px] text-muted-foreground/60">
          {subject.length > 72 ? (
            <span className="text-warning">{t("composer.subject", { count: subject.length })}</span>
          ) : (
            t("composer.staged", { count: stagedCount })
          )}
        </span>

        <div className="ms-auto flex items-center gap-1.5">
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={() => generate(stagedCount > 0)}
            disabled={!!busy || state.files.length === 0}
            title={t("composer.generateTip")}
          >
            {busy?.includes("model") ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Sparkles className="size-3.5" />
            )}
            {t("composer.generate")}
          </Button>
          <Button size="sm" className="gap-1.5" onClick={() => commit()} disabled={!canCommit}>
            <GitCommitHorizontal className="size-3.5" />
            {t("composer.commit")}
            <span className="ms-0.5 hidden text-[10px] opacity-60 sm:inline">⌘↵</span>
          </Button>
        </div>
      </div>
    </div>
  );
}

export const CommitComposer = memo(CommitComposerBase);
