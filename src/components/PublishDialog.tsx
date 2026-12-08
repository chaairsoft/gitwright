import { useEffect, useState } from "react";
import { CloudUpload, Loader2 } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import { Button } from "@/components/ui/button";
import { Input, Label } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

/** GitHub accepts letters, numbers, '-', '_' and '.', and no leading dot/dash. */
function suggestName(repoName: string) {
  return repoName
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/g, "-")
    .replace(/^[.\-]+|[.\-]+$/g, "")
    .slice(0, 100);
}

interface PublishDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function PublishDialog({ open, onOpenChange }: PublishDialogProps) {
  const state = useStore((s) => s.state);
  const publishRepository = useStore((s) => s.publishRepository);
  const busy = useStore((s) => s.busy);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();

  const [owners, setOwners] = useState<string[]>([]);
  const [ownersLoading, setOwnersLoading] = useState(false);
  const [ownersError, setOwnersError] = useState<string | null>(null);
  const [owner, setOwner] = useState("");
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [isPrivate, setIsPrivate] = useState(true);

  const root = state?.summary.root ?? null;

  useEffect(() => {
    if (!open || !root || !state) return;
    setName(suggestName(state.summary.name));
    setOwner("");
    setDescription("");
    setIsPrivate(true);
    setOwners([]);
    setOwnersError(null);
    setOwnersLoading(true);
    let cancelled = false;
    void api
      .githubOwners("github.com")
      .then((list) => {
        if (!cancelled) setOwners(list);
      })
      .catch((err) => {
        if (!cancelled) setOwnersError(errorText(err));
      })
      .finally(() => {
        if (!cancelled) setOwnersLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, root]);

  if (!state) return null;

  const hasOrigin = state.summary.remotes.includes("origin");
  const canSubmit =
    name.trim().length > 0 &&
    state.summary.hasCommits &&
    !hasOrigin &&
    !busy &&
    !ownersLoading;

  const submit = async () => {
    if (!canSubmit) return;
    const ok = await publishRepository({
      name: name.trim(),
      owner,
      description: description.trim(),
      private: isPrivate,
    });
    if (ok) onOpenChange(false);
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <CloudUpload className="size-4" />
            {t("publish.title")}
          </DialogTitle>
          <DialogDescription>
            {t("publish.body", { branch: state.summary.branch })}
          </DialogDescription>
        </DialogHeader>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
          className="space-y-3"
        >
          <div className="space-y-1.5">
            <Label htmlFor="publish-owner">{t("publish.owner")}</Label>
            <Select
              value={owner || "__me"}
              onValueChange={(value) => setOwner(value === "__me" ? "" : value)}
              disabled={!!busy || ownersLoading}
            >
              <SelectTrigger id="publish-owner" className="font-mono">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {owners.length === 0 ? (
                  <SelectItem value="__me">{t("publish.currentAccount")}</SelectItem>
                ) : (
                  owners.map((login, index) => (
                    <SelectItem key={login} value={index === 0 ? "__me" : login}>
                      {login}
                    </SelectItem>
                  ))
                )}
              </SelectContent>
            </Select>
            {ownersLoading ? (
              <p className="flex items-center gap-1.5 text-[10px] text-muted-foreground">
                <Loader2 className="size-3 animate-spin" />
                {t("common.loading")}
              </p>
            ) : ownersError ? (
              <p className="text-[10px] leading-relaxed text-warning">
                {ownersError}
              </p>
            ) : null}
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="publish-name">{t("publish.name")}</Label>
            <Input
              id="publish-name"
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="font-mono"
              spellCheck={false}
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="publish-description">{t("publish.description")}</Label>
            <Input
              id="publish-description"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              maxLength={350}
            />
          </div>

          <div className="flex items-center justify-between gap-3 rounded-md border border-border bg-card/40 px-2.5 py-2">
            <div className="min-w-0">
              <p className="text-[12px] font-medium">{t("publish.private")}</p>
              <p className="text-[10.5px] text-muted-foreground">
                {isPrivate ? t("publish.privateHint") : t("publish.publicHint")}
              </p>
            </div>
            <Switch
              checked={isPrivate}
              onCheckedChange={setIsPrivate}
              disabled={!!busy}
            />
          </div>

          {!state.summary.hasCommits ? (
            <p className="text-[10.5px] text-warning">{t("publish.noCommits")}</p>
          ) : null}
          {hasOrigin ? (
            <p className="text-[10.5px] text-warning">{t("publish.hasOrigin")}</p>
          ) : null}

          <DialogFooter>
            <Button type="button" variant="ghost" onClick={() => onOpenChange(false)}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={!canSubmit} className="gap-1.5">
              {busy === t("busy.publishing") ? (
                <Loader2 className="size-3.5 animate-spin" />
              ) : (
                <CloudUpload className="size-3.5" />
              )}
              {t("publish.submit")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
