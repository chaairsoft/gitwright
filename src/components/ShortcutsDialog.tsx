import { useI18n } from "@/lib/i18n";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

export function ShortcutsDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useI18n();
  const mod =
    typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.userAgent)
      ? "⌘"
      : "Ctrl";

  const rows: [string, string][] = [
    [`${mod} ,`, t("shortcuts.settings")],
    [`${mod} B`, t("shortcuts.sidebar")],
    [`${mod} \\`, t("shortcuts.panel")],
    [`${mod} /`, t("shortcuts.help")],
    [`${mod} 1–5`, t("shortcuts.tabs")],
    [`${mod} ↵`, t("shortcuts.submit")],
    ["Esc", t("shortcuts.escape")],
  ];

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle>{t("shortcuts.title")}</DialogTitle>
          <DialogDescription>{t("shortcuts.note")}</DialogDescription>
        </DialogHeader>
        <div className="divide-y divide-border/60 rounded-md border border-border bg-background/40">
          {rows.map(([keys, label]) => (
            <div key={keys} className="flex items-center gap-3 px-3 py-2">
              <span className="w-20 shrink-0 font-mono text-[11px] text-foreground/85">
                {keys}
              </span>
              <span className="text-[11.5px] text-muted-foreground">{label}</span>
            </div>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}
