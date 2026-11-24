import { useEffect, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowRightLeft,
  CloudDownload,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  Loader2,
  Play,
  Send,
  ShieldAlert,
  Sparkles,
  Tag,
  Terminal,
  Upload,
} from "lucide-react";
import { useStore, type AgentMessage } from "@/lib/store";
import type { PlannedStep } from "@/lib/types";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

const PLAN_SUGGESTIONS = [
  "Create a branch for the current changes, commit them, and push",
  "What would you commit right now? Propose a message",
  "Start a fix/ branch and commit the staged files",
];

const EXPLAIN_SUGGESTIONS = [
  "What changed on this branch compared to main?",
  "Why might my push be rejected?",
  "Summarise the last five commits for a release note",
];

function stepIcon(step: PlannedStep) {
  switch (step.kind) {
    case "createBranch":
    case "switchBranch":
      return <GitBranch className="size-3" />;
    case "commit":
      return <GitCommitHorizontal className="size-3" />;
    case "push":
      return <Upload className="size-3" />;
    case "fetch":
      return <CloudDownload className="size-3" />;
    case "pull":
      return <ArrowDown className="size-3" />;
    case "createTag":
      return <Tag className="size-3" />;
    case "fetch":
      return <>Fetch all remotes</>;
    case "pull":
      return (
        <>
          Pull <span className="text-muted-foreground">(fast-forward only)</span>
        </>
      );
    case "createTag":
      return (
        <>
          Create tag <code className="text-primary">{step.name}</code>
        </>
      );
    case "openPullRequest":
      return <GitPullRequest className="size-3" />;
    default:
      return <Terminal className="size-3" />;
  }
}

function stepText(step: PlannedStep) {
  switch (step.kind) {
    case "createBranch":
      return (
        <>
          Create and switch to <code className="text-primary">{step.name}</code>
          {step.from ? <span className="text-muted-foreground"> from {step.from}</span> : null}
        </>
      );
    case "switchBranch":
      return (
        <>
          Switch to <code className="text-primary">{step.name}</code>
        </>
      );
    case "commit":
      return (
        <>
          Commit
          <div className="mt-0.5 whitespace-pre-wrap font-mono text-[10.5px] text-foreground/80">
            {step.message}
          </div>
        </>
      );
    case "push":
      return (
        <>
          Push <code className="text-primary">{step.branch ?? "current branch"}</code>
        </>
      );
    case "fetch":
      return <>Fetch all remotes</>;
    case "pull":
      return (
        <>
          Pull <span className="text-muted-foreground">(fast-forward only)</span>
        </>
      );
    case "createTag":
      return (
        <>
          Create tag <code className="text-primary">{step.name}</code>
        </>
      );
    case "openPullRequest":
      return (
        <>
          Open a pull request: <span className="text-foreground">{step.title}</span>
          {step.base ? (
            <span className="text-muted-foreground"> → {step.base}</span>
          ) : null}
          {step.draft ? <span className="text-muted-foreground"> · draft</span> : null}
        </>
      );
    default:
      return <span className="text-muted-foreground">{step.reason || "No action"}</span>;
  }
}

function PlanCard({ msg }: { msg: Extract<AgentMessage, { role: "plan" }> }) {
  const runPlan = useStore((s) => s.runPlan);
  const protectedBranch = useStore((s) => s.state?.summary.protectedBranch ?? false);
  const [allowProtected, setAllowProtected] = useState(false);

  const touchesProtected =
    protectedBranch && msg.plan.steps.some((s) => s.kind === "commit");
  const running = msg.status === "running";
  const finished = msg.status === "done" || msg.status === "failed";

  return (
    <div className="animate-fade-in rounded-lg border border-primary/25 bg-primary/[0.05]">
      <div className="flex items-center gap-1.5 border-b border-primary/15 px-3 py-1.5">
        <ArrowRightLeft className="size-3 text-primary" />
        <span className="text-[10.5px] font-semibold uppercase tracking-wider text-primary">
          Plan
        </span>
        {finished ? (
          <span
            className={cn(
              "ml-auto text-[10px]",
              msg.status === "done" ? "text-success" : "text-destructive",
            )}
          >
            {msg.status === "done" ? "completed" : "failed"}
          </span>
        ) : null}
      </div>

      <div className="px-3 py-2">
        {msg.plan.rationale ? (
          <p className="mb-2 text-[11.5px] leading-relaxed text-muted-foreground">
            {msg.plan.rationale}
          </p>
        ) : null}

        <ol className="space-y-1.5">
          {msg.plan.steps.map((step, i) => (
            <li key={i} className="flex items-start gap-2 text-[11.5px]">
              <span className="mt-0.5 text-muted-foreground/50">{stepIcon(step)}</span>
              <div className="min-w-0 flex-1">{stepText(step)}</div>
            </li>
          ))}
        </ol>

        {touchesProtected && !finished ? (
          <div className="mt-2.5 flex items-center gap-2 rounded-md border border-warning/25 bg-warning/10 px-2 py-1.5">
            <ShieldAlert className="size-3 shrink-0 text-warning" />
            <span className="flex-1 text-[10.5px] leading-snug text-warning">
              This plan commits directly to a protected branch.
            </span>
            <Switch
              checked={allowProtected}
              onCheckedChange={setAllowProtected}
              aria-label="Allow protected branch commit"
            />
          </div>
        ) : null}

        {msg.log.length > 0 ? (
          <div className="mt-2.5 space-y-1 rounded-md border border-border bg-background/50 p-2">
            {msg.log.map((line, i) => (
              <p
                key={i}
                className={cn(
                  "font-mono text-[10.5px] leading-relaxed",
                  line.includes("failed") ? "text-destructive" : "text-muted-foreground",
                )}
              >
                {line}
              </p>
            ))}
          </div>
        ) : null}

        {msg.error && msg.status !== "running" ? (
          <p className="mt-2 rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[10.5px] text-destructive">
            {msg.error}
          </p>
        ) : null}
      </div>

      {!finished ? (
        <div className="flex items-center justify-end gap-2 border-t border-primary/15 px-3 py-2">
          <Button
            size="sm"
            className="gap-1.5"
            onClick={() => runPlan(msg.id, allowProtected)}
            disabled={running || (touchesProtected && !allowProtected)}
          >
            {running ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Play className="size-3.5" />
            )}
            {running ? "Running…" : "Run plan"}
          </Button>
        </div>
      ) : null}
    </div>
  );
}

export function AgentPanel() {
  const agent = useStore((s) => s.agent);
  const busy = useStore((s) => s.agentBusy);
  const ask = useStore((s) => s.askAgent);
  const clear = useStore((s) => s.clearAgent);
  const state = useStore((s) => s.state);
  const mode = useStore((s) => s.agentMode);
  const setMode = useStore((s) => s.setAgentMode);
  const [intent, setIntent] = useState("");

  const suggestions = mode === "plan" ? PLAN_SUGGESTIONS : EXPLAIN_SUGGESTIONS;
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [agent.length, busy]);

  const submit = async () => {
    const value = intent.trim();
    if (!value || busy) return;
    setIntent("");
    await ask(value);
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        {agent.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-3 px-6 text-center">
            <div className="grid size-9 place-items-center rounded-full bg-primary/10 ring-1 ring-primary/25">
              <Sparkles className="size-4 text-primary" />
            </div>
            <div>
              <p className="text-xs font-medium">
                {mode === "plan" ? "Describe the workflow you want" : "Ask about this repository"}
              </p>
              <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
                {mode === "plan"
                  ? "The agent turns your request into a reviewable plan. Nothing runs until you press Run plan."
                  : "Explain mode answers questions using the repository state. It never changes anything."}
              </p>
            </div>
            <div className="mt-1 flex w-full max-w-sm flex-col gap-1.5">
              {suggestions.map((s) => (
                <button
                  key={s}
                  className="rounded-md border border-border bg-card/50 px-2.5 py-1.5 text-left text-[11px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-foreground"
                  onClick={() => setIntent(s)}
                >
                  {s}
                </button>
              ))}
            </div>
          </div>
        ) : (
          <div className="space-y-2.5">
            {agent.map((msg) =>
              msg.role === "plan" ? (
                <PlanCard key={msg.id} msg={msg} />
              ) : (
                <div
                  key={msg.id}
                  className={cn(
                    "animate-fade-in rounded-lg px-3 py-2 text-[12px] leading-relaxed",
                    msg.role === "user"
                      ? "ml-6 bg-accent text-foreground"
                      : msg.error
                        ? "border border-destructive/25 bg-destructive/10 text-destructive"
                        : "border border-border bg-card/60 text-foreground/85",
                  )}
                >
                  {msg.text}
                </div>
              ),
            )}
            {busy ? (
              <div className="flex items-center gap-2 px-1 text-[11px] text-muted-foreground">
                <Loader2 className="size-3 animate-spin" />
                Planning…
              </div>
            ) : null}
            <div ref={endRef} />
          </div>
        )}
      </div>

      <div className="shrink-0 border-t border-border p-2.5">
        {agent.length > 0 ? (
          <div className="mb-1.5 flex justify-end">
            <button
              className="text-[10px] text-muted-foreground/60 hover:text-foreground"
              onClick={clear}
            >
              Clear conversation
            </button>
          </div>
        ) : null}
        <div className="mb-1.5 flex items-center gap-1">
          {(["plan", "explain"] as const).map((m) => (
            <button
              key={m}
              onClick={() => setMode(m)}
              className={cn(
                "rounded px-2 py-0.5 text-[10.5px] font-medium transition-colors",
                mode === m
                  ? "bg-primary/15 text-primary"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {m === "plan" ? "Plan" : "Explain"}
            </button>
          ))}
          <span className="ml-auto text-[9.5px] text-muted-foreground/60">
            {mode === "plan" ? "actions, with your approval" : "read-only answers"}
          </span>
        </div>
        <div className="relative">
          <Textarea
            value={intent}
            onChange={(e) => setIntent(e.target.value)}
            onKeyDown={(e) => {
              if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
                e.preventDefault();
                submit();
              }
            }}
            rows={2}
            placeholder={
              !state
                ? "Open a repository first"
                : mode === "plan"
                  ? "e.g. create feat/login from main, commit the staged files, push"
                  : "e.g. what changed on this branch, and what should I test?"
            }
            disabled={!state}
            className="min-h-[52px] pr-10"
          />
          <Button
            size="icon-sm"
            className="absolute bottom-2 right-2"
            onClick={submit}
            disabled={!intent.trim() || busy || !state}
          >
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : <Send className="size-3.5" />}
          </Button>
        </div>
      </div>
    </div>
  );
}
