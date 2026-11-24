import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, GitBranch, Lock, Sparkles } from "lucide-react";
import { useStore } from "@/lib/store";
import { Button } from "@/components/ui/button";

export function EmptyState() {
  const openRepo = useStore((s) => s.openRepo);
  const settings = useStore((s) => s.settings);

  const choose = async () => {
    const selected = await open({ directory: true, multiple: false, title: "Open a git repository" });
    if (typeof selected === "string") await openRepo(selected);
  };

  return (
    <div className="flex h-full flex-col items-center justify-center gap-5 px-8">
      <div className="grid size-14 place-items-center rounded-2xl bg-primary/10 ring-1 ring-primary/25">
        <GitBranch className="size-7 text-primary" />
      </div>

      <div className="max-w-sm text-center">
        <h1 className="text-lg font-semibold tracking-tight">myworkflow</h1>
        <p className="mt-1.5 text-[12.5px] leading-relaxed text-muted-foreground">
          Describe the git workflow you want. Review the plan. Then let it run — commit, branch,
          push, and release without memorising flags.
        </p>
      </div>

      <Button onClick={choose} className="gap-2" size="lg">
        <FolderOpen className="size-4" />
        Open a repository
      </Button>

      <div className="mt-2 flex flex-wrap items-center justify-center gap-x-4 gap-y-1.5 text-[10.5px] text-muted-foreground/70">
        <span className="flex items-center gap-1">
          <Lock className="size-3" /> Local-first
        </span>
        <span className="flex items-center gap-1">
          <Sparkles className="size-3" /> Model writes plans, not shell commands
        </span>
        {settings?.hasApiKey ? (
          <span className="text-success/80">model connected</span>
        ) : (
          <span className="text-warning/80">add an API key in Settings</span>
        )}
      </div>
    </div>
  );
}
