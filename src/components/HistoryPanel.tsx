import { useState, memo } from "react";
import { ArrowUp, History, Loader2, Search, X } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { usePrefs } from "@/lib/prefs";
import { api, errorText } from "@/lib/ipc";
import type { CommitInfo } from "@/lib/types";
import { cn, timeAgo } from "@/lib/utils";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";

const NO_COMMITS: CommitInfo[] = [];

function HistoryPanelBase() {
  const loaded = useStore((s) => s.state?.commits ?? NO_COMMITS);
  const state = useStore((s) => s.state);
  const toast = useStore((s) => s.toast);
  const selectedCommit = useStore((s) => s.selectedCommit);
  const selectCommit = useStore((s) => s.selectCommit);
  const setDiffPanelVisible = usePrefs((s) => s.setDiffPanelVisible);
  const { t, locale } = useI18n();
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<CommitInfo[] | null>(null);
  const [searching, setSearching] = useState(false);

  const search = async () => {
    const q = query.trim();
    if (!state) return;
    if (!q) {
      setResults(null);
      return;
    }
    setSearching(true);
    try {
      setResults(await api.searchCommits(state.summary.root, q));
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setSearching(false);
    }
  };

  const commits = results ?? loaded;

  return (
    <div className="p-2">
      <div className="mb-2 flex items-center gap-1.5">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute start-2 top-1/2 size-3 -translate-y-1/2 text-muted-foreground/60" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") search();
            }}
            placeholder={t("history.searchPlaceholder")}
            className="h-7 ps-6 pe-6 text-[11px]"
          />
          {query ? (
            <button
              className="absolute end-1.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-muted-foreground hover:text-foreground"
              onClick={() => {
                setQuery("");
                setResults(null);
              }}
            >
              <X className="size-3" />
            </button>
          ) : null}
        </div>
        <Button
          variant="secondary"
          size="sm"
          className="h-7 gap-1"
          onClick={search}
          disabled={searching}
        >
          {searching ? <Loader2 className="size-3 animate-spin" /> : <Search className="size-3" />}
          {t("common.search")}
        </Button>
      </div>

      {results ? (
        <p className="mb-1.5 px-1 text-[10px] text-muted-foreground">
          {t("history.matches", { count: results.length })} ·{" "}
          <button className="text-primary hover:underline" onClick={() => setResults(null)}>
            {t("history.back")}
          </button>
        </p>
      ) : null}

      {commits.length === 0 ? (
        <div className="flex flex-col items-center gap-2 py-10 text-center">
          <History className="size-5 text-muted-foreground/40" />
          <p className="text-xs text-muted-foreground">
            {results ? t("history.noMatch") : t("history.empty")}
          </p>
        </div>
      ) : null}

      {commits.map((commit) => (
        <button
          key={commit.id}
          onClick={() => {
            setDiffPanelVisible(true);
            selectCommit(commit.id);
          }}
          className={cn(
            "flex w-full items-start gap-2 rounded-md px-2 py-1.5 text-start transition-colors",
            selectedCommit === commit.id
              ? "bg-accent text-foreground"
              : "hover:bg-accent/40",
          )}
        >
          <div className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-full bg-muted text-[9px] font-semibold uppercase text-muted-foreground">
            {commit.author.slice(0, 1)}
          </div>
          <div className="min-w-0 flex-1">
            <p className="truncate text-[12px] text-foreground/90">{commit.summary || "(no message)"}</p>
            <p className="mt-0.5 flex items-center gap-1 text-[10.5px] text-muted-foreground">
              <span className="min-w-0 truncate">{commit.author}</span>
              <span className="shrink-0 text-muted-foreground/40">·</span>
              <span className="shrink-0 whitespace-nowrap">
                {timeAgo(commit.time, locale)}
              </span>
            </p>
          </div>
          {commit.ahead ? (
            <span
              className="flex shrink-0 items-center gap-0.5 rounded bg-primary/10 px-1 text-[9px] uppercase tracking-wide text-primary"
              title={t("history.unpushed")}
            >
              <ArrowUp className="size-2.5" />
              {t("history.unpushedShort")}
            </span>
          ) : null}
          <span className="shrink-0 rounded border border-border px-1 font-mono text-[10px] text-muted-foreground">
            {commit.shortId}
          </span>
        </button>
      ))}
    </div>
  );
}

export const HistoryPanel = memo(HistoryPanelBase);
