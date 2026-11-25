import { Maximize2, Minimize2, WrapText } from "lucide-react";
import { usePrefs } from "@/lib/prefs";
import { useI18n } from "@/lib/i18n";
import { cn } from "@/lib/utils";
import { Tip } from "@/components/ui/tooltip";
import { DiffLayoutToggle } from "@/components/DiffLayoutToggle";

export function DiffToolbar() {
  const wrapCode = usePrefs((s) => s.wrapCode);
  const updateLayout = usePrefs((s) => s.updateLayout);
  const fullscreen = usePrefs((s) => s.diffFullscreen);
  const setFullscreen = usePrefs((s) => s.setDiffFullscreen);
  const { t } = useI18n();

  return (
    <div className="flex shrink-0 items-center gap-1">
      <div className="flex items-center gap-0.5 rounded border border-border bg-muted/40 p-0.5">
        <Tip label={t("diff.wrap")}>
          <button
            onClick={() => updateLayout({ wrapCode: !wrapCode })}
            aria-label={t("diff.wrap")}
            aria-pressed={wrapCode}
            className={cn(
              "rounded p-1 transition-colors",
              wrapCode
                ? "bg-card text-foreground shadow-sm"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <WrapText className="size-3.5" />
          </button>
        </Tip>
      </div>

      <DiffLayoutToggle />

      <div className="flex items-center gap-0.5 rounded border border-border bg-muted/40 p-0.5">
        <Tip label={fullscreen ? t("layout.exitFullscreen") : t("layout.fullscreen")}>
          <button
            onClick={() => setFullscreen(!fullscreen)}
            aria-label={fullscreen ? t("layout.exitFullscreen") : t("layout.fullscreen")}
            aria-pressed={fullscreen}
            className={cn(
              "rounded p-1 transition-colors",
              fullscreen
                ? "bg-card text-foreground shadow-sm"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            {fullscreen ? (
              <Minimize2 className="size-3.5" />
            ) : (
              <Maximize2 className="size-3.5" />
            )}
          </button>
        </Tip>
      </div>
    </div>
  );
}
