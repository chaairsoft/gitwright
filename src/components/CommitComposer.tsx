import { GitCommitHorizontal, Loader2, ShieldAlert, Sparkles } from "lucide-react";
import { useStore } from "@/lib/store";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

export function CommitComposer() {
  const state = useStore((s) => s.state);
  const message = useStore((s) => s.message);
  const setMessage = useStore((s) => s.setMessage);
  const amend = useStore((s) => s.amend);
  const setAmend = useStore((s) => s.setAmend);
  const busy = useStore((s) => s.busy);
  const generate = useStore((s) => s.generateMessage);
  const commit = useStore((s) => s.commit);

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
          You are on <span className="font-mono font-semibold">{state.summary.branch}</span> — the
          agent will ask before committing here.
        </div>
      ) : null}

      <div className="relative">
        <Textarea
          value={message}
          onChange={(e) => setMessage(e.target.value)}
          onKeyDown={(e) => {
            if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
              e.preventDefault();
              if (canCommit) commit();
            }
          }}
          rows={3}
          placeholder={"feat(scope): imperative subject\n\nwhy the change matters…"}
          className="min-h-[72px] pr-3"
          spellCheck={false}
        />
      </div>

      <div className="mt-2 flex items-center gap-2">
        <label className="flex cursor-pointer items-center gap-1.5 text-[11px] text-muted-foreground">
          <Switch checked={amend} onCheckedChange={setAmend} disabled={!!busy} />
          Amend
        </label>

        <span className="shrink-0 whitespace-nowrap text-[10.5px] text-muted-foreground/60">
          {subject.length > 72 ? (
            <span className="text-warning">{subject.length}/72 subject</span>
          ) : (
            `${stagedCount} staged`
          )}
        </span>

        <div className="ml-auto flex items-center gap-1.5">
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            onClick={() => generate(stagedCount > 0)}
            disabled={!!busy || state.files.length === 0}
            title="Generate a commit message from the diff"
          >
            {busy?.includes("model") ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Sparkles className="size-3.5" />
            )}
            Generate
          </Button>
          <Button size="sm" className="gap-1.5" onClick={() => commit()} disabled={!canCommit}>
            <GitCommitHorizontal className="size-3.5" />
            Commit
            <span className="ml-0.5 hidden text-[10px] opacity-60 sm:inline">⌘↵</span>
          </Button>
        </div>
      </div>
    </div>
  );
}
