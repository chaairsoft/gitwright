import { useEffect, useRef, useState, memo, lazy, Suspense } from "react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowRightLeft,
  CloudDownload,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  ListPlus,
  Loader2,
  Play,
  Rocket,
  Send,
  Square,
  ShieldAlert,
  Sparkles,
  Tag,
  Terminal,
  Upload,
} from "lucide-react";
import { useStore, type AgentMessage } from "@/lib/store";
import { useI18n, type MessageKey } from "@/lib/i18n";
import type { PlannedStep } from "@/lib/types";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import {
  Dropdown,
  DropdownContent,
  DropdownItem,
  DropdownLabel,
  DropdownTrigger,
} from "@/components/ui/dropdown";
import { Input, Textarea } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

const MarkdownMessage = lazy(() =>
  import("@/components/MarkdownMessage").then((module) => ({
    default: module.MarkdownMessage,
  })),
);

function stepIcon(step: PlannedStep) {
  switch (step.kind) {
    case "createBranch":
    case "switchBranch":
      return <GitBranch className="size-3" />;
    case "stageAll":
      return <ListPlus className="size-3" />;
    case "commit":
      return <GitCommitHorizontal className="size-3" />;
    case "push":
      return <Upload className="size-3" />;
    case "fetch":
      return <CloudDownload className="size-3" />;
    case "pull":
      return <ArrowDown className="size-3" />;
    case "createTag":
    case "pushTag":
      return <Tag className="size-3" />;
    case "createRelease":
    case "publishRelease":
      return <Rocket className="size-3" />;
    case "openPullRequest":
      return <GitPullRequest className="size-3" />;
    default:
      return <Terminal className="size-3" />;
  }
}

function stepText(
  step: PlannedStep,
  t: (key: MessageKey, params?: Record<string, string | number>) => string,
) {
  switch (step.kind) {
    case "createBranch":
      return step.from
        ? t("agent.step.createBranchFrom", { name: step.name ?? "", from: step.from })
        : t("agent.step.createBranch", { name: step.name ?? "" });
    case "switchBranch":
      return t("agent.step.switch", { name: step.name ?? "" });
    case "stageAll":
      return t("agent.step.stageAll");
    case "commit":
      return (
        <>
          {t("agent.step.commit")}
          <div className="mt-0.5 whitespace-pre-wrap font-mono text-[10.5px] text-foreground/80">
            {step.message}
          </div>
        </>
      );
    case "push":
      return step.branch
        ? t("agent.step.push", { branch: step.branch })
        : t("agent.step.pushCurrent");
    case "fetch":
      return t("agent.step.fetch");
    case "pull":
      return t("agent.step.pull");
    case "createTag":
      return t("agent.step.tag", { name: step.name ?? "" });
    case "pushTag":
      return t("agent.step.pushTag", { name: step.name ?? "" });
    case "createRelease":
      return (
        <>
          {t("agent.step.createRelease", { tag: step.tag ?? "" })}
          {step.title ? (
            <div className="mt-0.5 text-[11px] text-foreground/80">{step.title}</div>
          ) : null}
          {step.notes ? (
            <div className="mt-1 max-h-24 overflow-y-auto whitespace-pre-wrap rounded bg-muted/30 px-1.5 py-1 font-mono text-[10px] leading-relaxed text-muted-foreground">
              {step.notes}
            </div>
          ) : null}
        </>
      );
    case "publishRelease":
      return t("agent.step.publishRelease", { tag: step.tag ?? "" });
    case "openPullRequest":
      return step.draft
        ? t("agent.step.prDraft", { title: step.title ?? "" })
        : t("agent.step.pr", { title: step.title ?? "" });
    default:
      return (
        <span className="text-muted-foreground">{step.reason || t("agent.noAction")}</span>
      );
  }
}

function PlanCard({ msg }: { msg: Extract<AgentMessage, { role: "plan" }> }) {
  const runPlan = useStore((s) => s.runPlan);
  const setPlanTag = useStore((s) => s.setPlanTag);
  const { t } = useI18n();
  const onProtectedBranch = useStore((s) => s.state?.summary.protectedBranch ?? false);
  const protectMain = useStore((s) => s.settings?.protectMain ?? true);
  const files = useStore((s) => s.state?.files);
  const [allowProtected, setAllowProtected] = useState(false);
  const [allowPublish, setAllowPublish] = useState(false);

  const touchesProtected =
    onProtectedBranch && protectMain && msg.plan.steps.some((s) => s.kind === "commit");
  const needsStaging =
    msg.plan.steps.some((s) => s.kind === "commit") &&
    !msg.plan.steps.some((s) => s.kind === "stageAll") &&
    files !== undefined &&
    files.every((file) => !file.staged);
  const running = msg.status === "running";
  const finished = msg.status === "done" || msg.status === "failed";
  const tagStep = msg.plan.steps.find(
    (step) => step.kind === "createTag" || step.kind === "pushTag",
  );
  const publishStep = msg.plan.steps.find((step) => step.kind === "publishRelease");
  const tagName = tagStep?.name ?? "";
  const [tagDraft, setTagDraft] = useState(tagName);
  useEffect(() => {
    setTagDraft(tagName);
  }, [msg.id, tagName]);
  const cleanTag = tagDraft.trim();
  const tagValid = cleanTag !== "" && !/\s/.test(cleanTag);
  const applyTag = () => {
    if (tagValid && cleanTag !== tagName) setPlanTag(msg.id, cleanTag);
  };
  const run = () => {
    applyTag();
    runPlan(msg.id, allowProtected, allowPublish);
  };

  return (
    <div className="animate-fade-in rounded-lg border border-primary/25 bg-primary/[0.05]">
      <div className="flex items-center gap-1.5 border-b border-primary/15 px-3 py-1.5">
        <ArrowRightLeft className="size-3 text-primary" />
        <span className="text-[10.5px] font-semibold uppercase tracking-wider text-primary">
          {t("agent.planBadge")}
        </span>
        {finished ? (
          <span
            className={cn(
              "ms-auto text-[10px]",
              msg.status === "done" ? "text-success" : "text-destructive",
            )}
          >
            {msg.status === "done" ? t("agent.completed") : t("agent.failed")}
          </span>
        ) : null}
      </div>

      <div className="px-3 py-2">
        {msg.plan.rationale ? (
          <p className="mb-2 text-[11.5px] leading-relaxed text-muted-foreground">
            {msg.plan.rationale}
          </p>
        ) : null}

        {tagStep && !finished ? (
          <div className="mb-2.5 rounded-md border border-border bg-background/50 px-2 py-1.5">
            <div className="flex items-center gap-2">
              <label
                htmlFor={`plan-tag-${msg.id}`}
                className="shrink-0 text-[10.5px] font-medium text-muted-foreground"
              >
                {t("agent.tagName")}
              </label>
              <Input
                id={`plan-tag-${msg.id}`}
                value={tagDraft}
                onChange={(event) => setTagDraft(event.target.value)}
                onBlur={applyTag}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    applyTag();
                    event.currentTarget.blur();
                  }
                }}
                className="h-7 w-40 font-mono text-[11.5px]"
                spellCheck={false}
                disabled={running}
                aria-invalid={!tagValid}
              />
              {!tagValid ? (
                <span className="text-[10px] text-destructive">{t("agent.tagInvalid")}</span>
              ) : null}
            </div>
            <p className="mt-1 text-[10px] leading-snug text-muted-foreground/70">
              {t("agent.tagNameHint")}
            </p>
          </div>
        ) : null}

        <ol className="space-y-1.5">
          {msg.plan.steps.map((step, i) => (
            <li key={i} className="flex items-start gap-2 text-[11.5px]">
              <span className="mt-0.5 text-muted-foreground/50">{stepIcon(step)}</span>
              <div className="min-w-0 flex-1">{stepText(step, t)}</div>
            </li>
          ))}
        </ol>

        {touchesProtected && !finished ? (
          <div className="mt-2.5 flex items-center gap-2 rounded-md border border-warning/25 bg-warning/10 px-2 py-1.5">
            <ShieldAlert className="size-3 shrink-0 text-warning" />
            <span className="flex-1 text-[10.5px] leading-snug text-warning">
              {t("agent.protectedWarn")}
            </span>
            <Switch
              checked={allowProtected}
              onCheckedChange={setAllowProtected}
              aria-label={t("agent.allowProtected")}
            />
          </div>
        ) : null}

        {publishStep && !finished ? (
          <div className="mt-2.5 flex items-center gap-2 rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5">
            <ShieldAlert className="size-3 shrink-0 text-destructive" />
            <span className="flex-1 text-[10.5px] leading-snug text-destructive">
              {t("agent.publishWarn")}
            </span>
            <Switch
              checked={allowPublish}
              onCheckedChange={setAllowPublish}
              aria-label={t("agent.allowPublish")}
            />
          </div>
        ) : null}

        {needsStaging && !finished ? (
          <div className="mt-2.5 flex items-start gap-2 rounded-md border border-warning/25 bg-warning/10 px-2 py-1.5">
            <AlertTriangle className="mt-0.5 size-3 shrink-0 text-warning" />
            <span className="flex-1 text-[10.5px] leading-snug text-warning">
              {t("agent.stageRequired")}
            </span>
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
            onClick={run}
            disabled={
              running ||
              (touchesProtected && !allowProtected) ||
              (publishStep !== undefined && !allowPublish) ||
              needsStaging ||
              (tagStep !== undefined && !tagValid)
            }
          >
            {running ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Play className="size-3.5" />
            )}
            {running ? t("agent.running") : t("agent.run")}
          </Button>
        </div>
      ) : null}
    </div>
  );
}

function AgentPanelBase() {
  const agent = useStore((s) => s.agent);
  const busy = useStore((s) => s.agentBusy);
  const cancelAgent = useStore((s) => s.cancelAgent);
  const ask = useStore((s) => s.askAgent);
  const clear = useStore((s) => s.clearAgent);
  const state = useStore((s) => s.state);
  const mode = useStore((s) => s.agentMode);
  const setMode = useStore((s) => s.setAgentMode);
  const { t } = useI18n();
  const [intent, setIntent] = useState("");

  const branch = state?.summary.branch || "main";
  const baseBranch = state?.summary.defaultBranch || "main";
  const upstream = state?.summary.upstream;
  const remotes = state?.summary.remotes ?? [];
  const changed = state?.files.length ?? 0;
  const staged = state?.files.filter((file) => file.staged).length ?? 0;
  const stats = t("agent.suggest.explain.stats");
  const planSuggestions = [
    changed > 0
      ? t("agent.suggest.plan.commitChanges", { count: changed })
      : t("agent.suggest.plan.branch"),
    t("agent.suggest.plan.message"),
    t("agent.suggest.plan.branch"),
    state?.summary.hasCommits && remotes.length > 0
      ? t("agent.suggest.plan.tagAndPush")
      : null,
    remotes.length > 0
      ? upstream
        ? t("agent.suggest.plan.push", { remote: upstream })
        : t("agent.suggest.plan.pushUpstream")
      : null,
    changed > 0 ? t("agent.suggest.plan.fixBranchAll") : null,
    staged > 0 ? t("agent.suggest.plan.fixBranch") : null,
    remotes.length > 0 ? t("agent.suggest.plan.fetch") : null,
    remotes.length > 0 ? t("agent.suggest.plan.pull") : null,
    remotes.length > 0 ? t("agent.suggest.plan.pr", { base: baseBranch }) : null,
  ].filter((value): value is string => Boolean(value));
  const explainSuggestions = [
    branch !== baseBranch
      ? t("agent.suggest.explain.compare", { branch, base: baseBranch })
      : changed > 0
        ? t("agent.suggest.explain.workingTree", { count: changed })
        : stats,
    t("agent.suggest.explain.nextVersion"),
    t("agent.suggest.explain.sinceLastTag"),
    t("agent.suggest.explain.release", { branch }),
    t("agent.suggest.explain.releaseChecklist"),
    upstream
      ? t("agent.suggest.explain.push", { upstream })
      : t("agent.suggest.explain.noUpstream"),
    stats,
  ];
  const suggestions = Array.from(
    new Set(mode === "plan" ? planSuggestions : explainSuggestions),
  );
  const visibleSuggestions = suggestions.slice(0, 4);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const choose = (value: string) => {
    setIntent(value);
    requestAnimationFrame(() => inputRef.current?.focus());
  };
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
                {mode === "plan" ? t("agent.title.plan") : t("agent.title.explain")}
              </p>
              <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
                {mode === "plan" ? t("agent.desc.plan") : t("agent.desc.explain")}
              </p>
            </div>
            <div className="mt-1 flex w-full max-w-sm flex-col gap-1.5">
              {suggestions.map((s) => (
                <button
                  key={s}
                  className="rounded-md border border-border bg-card/50 px-2.5 py-1.5 text-start text-[11px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-foreground disabled:cursor-not-allowed disabled:opacity-50"
                  onClick={() => choose(s)}
                  disabled={!state}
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
                      ? "ms-6 whitespace-pre-wrap break-words bg-accent text-foreground"
                      : msg.error
                        ? "whitespace-pre-wrap break-words border border-destructive/25 bg-destructive/10 text-destructive"
                        : "border border-border bg-card/60 text-foreground/85",
                  )}
                >
                  {msg.role === "assistant" && !msg.error ? (
                    <Suspense
                      fallback={<span className="whitespace-pre-wrap">{msg.text}</span>}
                    >
                      <MarkdownMessage text={msg.text} />
                    </Suspense>
                  ) : (
                    msg.text
                  )}
                </div>
              ),
            )}
            {busy ? (
              <div className="flex items-center gap-2 px-1 text-[11px] text-muted-foreground">
                <Loader2 className="size-3 animate-spin" />
                {t("agent.planning")}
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
              {t("agent.clear")}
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
              {m === "plan" ? t("agent.mode.plan") : t("agent.mode.explain")}
            </button>
          ))}
          <span className="ms-auto text-[9.5px] text-muted-foreground/60">
            {mode === "plan" ? t("agent.hint.plan") : t("agent.hint.explain")}
          </span>
        </div>
        {agent.length > 0 ? (
          <div className="mb-1.5 flex items-center gap-1 overflow-x-auto pb-0.5">
            {visibleSuggestions.map((s) => (
              <button
                key={s}
                className="shrink-0 whitespace-nowrap rounded-full border border-border bg-card/50 px-2 py-1 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-foreground"
                onClick={() => choose(s)}
              >
                {s}
              </button>
            ))}
            {suggestions.length > visibleSuggestions.length ? (
              <Dropdown>
                <DropdownTrigger asChild>
                  <button className="shrink-0 whitespace-nowrap rounded-full border border-border bg-card/50 px-2 py-1 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-foreground">
                    {t("agent.suggest.more")}
                  </button>
                </DropdownTrigger>
                <DropdownContent side="top" align="start" className="max-h-72 w-80 overflow-y-auto">
                  <DropdownLabel>{t("agent.suggest.title")}</DropdownLabel>
                  {suggestions.map((s) => (
                    <DropdownItem
                      key={s}
                      className="whitespace-normal leading-relaxed"
                      onSelect={() => choose(s)}
                    >
                      {s}
                    </DropdownItem>
                  ))}
                </DropdownContent>
              </Dropdown>
            ) : null}
          </div>
        ) : null}
        <div className="flex items-center gap-1.5">
          <Textarea
            ref={inputRef}
            dir="auto"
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
                ? t("agent.openFirst")
                : mode === "plan"
                  ? t("agent.placeholder.plan")
                  : t("agent.placeholder.explain")
            }
            disabled={!state}
            className="min-h-[52px] flex-1"
          />
          {busy ? (
            <Button
              size="icon"
              variant="outline"
              className="shrink-0"
              onClick={() => void cancelAgent()}
              aria-label={t("agent.stop")}
              title={t("agent.stop")}
            >
              <Square className="size-3.5 fill-current" />
            </Button>
          ) : (
            <Button
              size="icon"
              className="shrink-0"
              onClick={submit}
              disabled={!intent.trim() || !state}
              aria-label={t("agent.send")}
              title={t("agent.send")}
            >
              <Send className="size-3.5" />
            </Button>
          )}
        </div>
        <p className="mt-1.5 px-0.5 text-[9.5px] leading-snug text-muted-foreground/60">
          {t("agent.privacy")}
        </p>
      </div>
    </div>
  );
}

export const AgentPanel = memo(AgentPanelBase);
