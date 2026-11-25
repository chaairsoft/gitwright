import { Columns2, Rows3 } from "lucide-react";
import { usePrefs, type DiffLayout } from "@/lib/prefs";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { cn } from "@/lib/utils";
import { Tip } from "@/components/ui/tooltip";

const OPTIONS: { id: DiffLayout; icon: typeof Rows3; key: MessageKey }[] = [
  { id: "unified", icon: Rows3, key: "diff.layout.unified" },
  { id: "split", icon: Columns2, key: "diff.layout.split" },
];

export function DiffLayoutToggle() {
  const layout = usePrefs((s) => s.diffLayout);
  const setLayout = usePrefs((s) => s.setDiffLayout);
  const { t } = useI18n();

  return (
    <div className="flex shrink-0 items-center gap-0.5 rounded border border-border bg-muted/40 p-0.5">
      {OPTIONS.map((option) => {
        const Icon = option.icon;
        const active = layout === option.id;
        return (
          <Tip key={option.id} label={t(option.key)}>
            <button
              onClick={() => setLayout(option.id)}
              aria-label={t(option.key)}
              aria-pressed={active}
              className={cn(
                "rounded p-1 transition-colors",
                active
                  ? "bg-card text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Icon className="size-3.5" />
            </button>
          </Tip>
        );
      })}
    </div>
  );
}
