import { AlertTriangle } from "lucide-react";
import { useI18n } from "@/lib/i18n";
import { useGitIdentity } from "@/lib/useGitIdentity";
import { Button } from "@/components/ui/button";

/** Shown above the repository views when git has no usable name or email. */
export function IdentityBanner({
  root,
  onConfigure,
}: {
  root: string | null;
  onConfigure: () => void;
}) {
  const { t } = useI18n();
  const { identity } = useGitIdentity(root);

  if (!root || !identity) return null;
  if (identity.effectiveName && identity.effectiveEmail) return null;

  return (
    <div className="flex shrink-0 items-center gap-2 border-b border-warning/30 bg-warning/10 px-3 py-1.5">
      <AlertTriangle className="size-3.5 shrink-0 text-warning" />
      <p className="min-w-0 flex-1 text-[11px] leading-snug">
        <span className="font-medium text-foreground">{t("identity.missingTitle")}</span>{" "}
        <span className="text-muted-foreground">{t("identity.missingBody")}</span>
      </p>
      <Button
        variant="outline"
        size="sm"
        className="h-6 shrink-0 gap-1 px-2 text-[10.5px]"
        onClick={onConfigure}
      >
        {t("identity.open")}
      </Button>
    </div>
  );
}
