import { memo } from "react";
import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CloudDownload,
  FolderOpen,
  FolderPlus,
  GitBranch,
  Lock,
  Sparkles,
} from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { isLocalAiBaseUrl } from "@/lib/providers";
import { Button } from "@/components/ui/button";
import { CloneDialog } from "@/components/CloneDialog";

function EmptyStateBase() {
  const openRepo = useStore((s) => s.openRepo);
  const initRepo = useStore((s) => s.initRepo);
  const settings = useStore((s) => s.settings);
  const { t } = useI18n();
  const [cloneOpen, setCloneOpen] = useState(false);

  const choose = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("empty.open"),
    });
    if (typeof selected === "string") await openRepo(selected);
  };

  const initialize = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("common.initRepo"),
    });
    if (typeof selected === "string") await initRepo(selected);
  };

  return (
    <div className="flex h-full flex-col items-center justify-center gap-5 px-8">
      <div className="grid size-14 place-items-center rounded-2xl bg-primary/10 ring-1 ring-primary/25">
        <GitBranch className="size-7 text-primary" />
      </div>

      <div className="max-w-sm text-center">
        <h1 className="text-lg font-semibold tracking-tight">Gitwright</h1>
        <p className="mt-1.5 text-[12.5px] leading-relaxed text-muted-foreground">
          {t("empty.tagline")}
        </p>
      </div>

      <div className="flex items-center gap-2">
        <Button onClick={choose} className="gap-2" size="lg">
          <FolderOpen className="size-4" />
          {t("empty.open")}
        </Button>
        <Button
          onClick={() => setCloneOpen(true)}
          variant="outline"
          className="gap-2"
          size="lg"
        >
          <CloudDownload className="size-4" />
          {t("clone.button")}
        </Button>
        <Button
          onClick={initialize}
          variant="ghost"
          className="gap-2"
          size="lg"
          title={t("empty.initHint")}
        >
          <FolderPlus className="size-4" />
          {t("common.initRepo")}
        </Button>
      </div>
      <CloneDialog open={cloneOpen} onOpenChange={setCloneOpen} />

      <div className="mt-2 flex flex-wrap items-center justify-center gap-x-4 gap-y-1.5 text-[10.5px] text-muted-foreground/70">
        <span className="flex items-center gap-1">
          <Lock className="size-3" /> {t("empty.local")}
        </span>
        <span className="flex items-center gap-1">
          <Sparkles className="size-3" /> {t("empty.engine")}
        </span>
        {settings?.hasApiKey || isLocalAiBaseUrl(settings?.baseUrl ?? "") ? (
          <span className="text-success/80">{t("empty.connected")}</span>
        ) : (
          <span className="text-warning/80">{t("empty.noKey")}</span>
        )}
      </div>
    </div>
  );
}

export const EmptyState = memo(EmptyStateBase);
