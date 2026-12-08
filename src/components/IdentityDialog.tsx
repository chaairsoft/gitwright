import { useEffect, useState } from "react";
import { AlertTriangle, FolderGit2, Loader2, UserRound } from "lucide-react";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { GitIdentity } from "@/lib/types";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/input";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

type Scope = "global" | "local";

/**
 * Edits `user.name` and `user.email` through git itself, at the user level or
 * for the open repository. Sending both values empty removes the local pair so
 * the global identity applies again.
 */
export function IdentityDialog({
  open,
  onOpenChange,
  root,
  onSaved,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  root: string | null;
  onSaved?: (identity: GitIdentity) => void;
}) {
  const { t } = useI18n();
  const toast = useStore((s) => s.toast);
  const [identity, setIdentity] = useState<GitIdentity | null>(null);
  const [scope, setScope] = useState<Scope>("global");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setLoading(true);
    api
      .gitIdentity(root)
      .then((value) => {
        if (cancelled) return;
        setIdentity(value);
        const local = Boolean(value.localName || value.localEmail);
        const next: Scope = local && value.hasRepo ? "local" : "global";
        setScope(next);
        setName(next === "local" ? value.localName : value.globalName);
        setEmail(next === "local" ? value.localEmail : value.globalEmail);
      })
      .catch((err) => {
        if (!cancelled) toast("error", errorText(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // `toast` is stable in the store.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, root]);

  const chooseScope = (next: Scope) => {
    if (!identity) return;
    setScope(next);
    setName(next === "local" ? identity.localName : identity.globalName);
    setEmail(next === "local" ? identity.localEmail : identity.globalEmail);
  };

  const canSave = name.trim().length > 0 && email.trim().length > 0 && !saving;

  const save = async () => {
    if (!canSave) return;
    setSaving(true);
    try {
      const next = await api.setGitIdentity(root, scope, name.trim(), email.trim());
      setIdentity(next);
      onSaved?.(next);
      toast("success", t("identity.saved"));
      onOpenChange(false);
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setSaving(false);
    }
  };

  const useGlobal = async () => {
    if (!root) return;
    setSaving(true);
    try {
      const next = await api.setGitIdentity(root, "local", "", "");
      setIdentity(next);
      setScope("global");
      setName(next.globalName);
      setEmail(next.globalEmail);
      onSaved?.(next);
      toast("success", t("identity.cleared"));
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setSaving(false);
    }
  };

  const globalFallback =
    scope === "local" && (identity?.globalName || identity?.globalEmail)
      ? `${identity.globalName} <${identity.globalEmail}>`
      : null;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <UserRound className="size-4 text-primary" />
            {t("identity.title")}
          </DialogTitle>
          <DialogDescription>{t("identity.desc")}</DialogDescription>
        </DialogHeader>

        {loading && !identity ? (
          <div className="flex h-32 items-center justify-center">
            <Loader2 className="size-4 animate-spin text-muted-foreground" />
          </div>
        ) : (
          <div className="space-y-4">
            <div>
              <p className="mb-1.5 text-[10.5px] font-medium text-muted-foreground">
                {t("identity.scope")}
              </p>
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  disabled={!root}
                  onClick={() => chooseScope("local")}
                  className={cn(
                    "flex items-center gap-2 rounded-md border px-2.5 py-2 text-start text-[11px] transition-colors disabled:opacity-40",
                    scope === "local"
                      ? "border-primary/40 bg-primary/10 text-foreground"
                      : "border-border bg-card/40 text-muted-foreground hover:bg-accent/50",
                  )}
                >
                  <FolderGit2 className="size-3.5 shrink-0" />
                  <span className="min-w-0">
                    <span className="block font-medium">{t("identity.local")}</span>
                    <span className="block truncate text-[10px] text-muted-foreground">
                      {t("identity.localHint")}
                    </span>
                  </span>
                </button>
                <button
                  type="button"
                  onClick={() => chooseScope("global")}
                  className={cn(
                    "flex items-center gap-2 rounded-md border px-2.5 py-2 text-start text-[11px] transition-colors",
                    scope === "global"
                      ? "border-primary/40 bg-primary/10 text-foreground"
                      : "border-border bg-card/40 text-muted-foreground hover:bg-accent/50",
                  )}
                >
                  <UserRound className="size-3.5 shrink-0" />
                  <span className="min-w-0">
                    <span className="block font-medium">{t("identity.global")}</span>
                    <span className="block truncate text-[10px] text-muted-foreground">
                      {t("identity.globalHint")}
                    </span>
                  </span>
                </button>
              </div>
            </div>

            <Field label={t("identity.name")}>
              <Input
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder={t("identity.namePlaceholder")}
                autoComplete="name"
              />
            </Field>

            <Field label={t("identity.email")}>
              <Input
                type="email"
                dir="ltr"
                value={email}
                onChange={(event) => setEmail(event.target.value)}
                placeholder={t("identity.emailPlaceholder")}
                autoComplete="email"
                spellCheck={false}
                className="font-mono text-[12px]"
              />
            </Field>

            {globalFallback ? (
              <div className="rounded-md border border-border/70 bg-background/40 px-2.5 py-2 text-[10.5px] text-muted-foreground">
                <p>
                  {t("identity.fallback")}:{" "}
                  <span dir="ltr" className="font-mono text-foreground/80">
                    {globalFallback}
                  </span>
                </p>
                {identity?.localName || identity?.localEmail ? (
                  <Button
                    variant="ghost"
                    size="sm"
                    className="mt-1 h-6 px-1.5 text-[10.5px]"
                    disabled={saving}
                    onClick={() => void useGlobal()}
                  >
                    {t("identity.clearLocal")}
                  </Button>
                ) : null}
              </div>
            ) : null}

            <div className="flex items-start gap-2 rounded-md border border-border/70 bg-background/40 px-2.5 py-2 text-[10.5px] leading-relaxed">
              {identity && (identity.effectiveName || identity.effectiveEmail) ? (
                <>
                  <UserRound className="mt-0.5 size-3 shrink-0 text-success" />
                  <span className="min-w-0 text-muted-foreground">
                    {t("identity.effective")}:{" "}
                    <span dir="ltr" className="font-mono text-foreground/85">
                      {identity.effectiveName} &lt;{identity.effectiveEmail}&gt;
                    </span>
                  </span>
                </>
              ) : (
                <>
                  <AlertTriangle className="mt-0.5 size-3 shrink-0 text-warning" />
                  <span className="text-warning">{t("identity.missingBody")}</span>
                </>
              )}
            </div>
          </div>
        )}

        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button onClick={() => void save()} disabled={!canSave}>
            {saving ? <Loader2 className="size-3.5 animate-spin" /> : null}
            {t("identity.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
