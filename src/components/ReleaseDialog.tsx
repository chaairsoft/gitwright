import { useEffect, useState } from "react";
import { Loader2, Rocket, Sparkles } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText, textChannel } from "@/lib/ipc";
import { Button } from "@/components/ui/button";
import { Field, Input, Textarea } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

export function ReleaseDialog({
  open,
  onOpenChange,
  initialTag,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  initialTag?: string;
}) {
  const state = useStore((s) => s.state);
  const busy = useStore((s) => s.busy);
  const createRelease = useStore((s) => s.createRelease);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();
  const [generating, setGenerating] = useState(false);

  const [tag, setTag] = useState("");
  const [title, setTitle] = useState("");
  const [notes, setNotes] = useState("");
  const [draft, setDraft] = useState(false);
  const [prerelease, setPrerelease] = useState(false);
  const [target, setTarget] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const initial = initialTag?.trim() ?? "";
    setTag(initial);
    setTitle(initial);
    setNotes("");
    setDraft(false);
    setPrerelease(false);
    setTarget(state?.summary.branch ?? "main");
    setError(null);
  }, [open, state?.summary.branch, initialTag]);

  const canSubmit = tag.trim().length > 0 && !busy;

  const generate = async () => {
    if (!state) return;
    setGenerating(true);
    setError(null);
    try {
      let buffer = "";
      const channel = textChannel((delta) => {
        buffer += delta;
        setNotes(buffer);
      });
      const notes = await api.generateReleaseNotes(
        state.summary.root,
        tag.trim() || null,
        channel,
      );
      setNotes(notes);
      if (!title.trim() && tag.trim()) setTitle(tag.trim());
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setGenerating(false);
    }
  };

  const submit = async () => {
    if (!canSubmit) return;
    setError(null);
    const ok = await createRelease({
      tag: tag.trim(),
      title: title.trim() || tag.trim(),
      notes,
      draft,
      prerelease,
      target: target.trim() || null,
    });
    if (ok) onOpenChange(false);
    else setError(t("release.failed"));
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-lg max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Rocket className="size-4 text-primary" />
            {t("release.title")}
          </DialogTitle>
          <DialogDescription>
            {t("release.desc")}
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-3">
          <div className="grid grid-cols-2 gap-2">
            <Field label={t("release.tag")} hint={t("release.tagHint")}>
              <Input
                value={tag}
                onChange={(e) => setTag(e.target.value)}
                placeholder="v0.1.0"
                spellCheck={false}
                className="font-mono text-[12px]"
              />
            </Field>
            <Field label={t("release.target")} hint={t("release.targetHint")}>
              <Input
                value={target}
                onChange={(e) => setTarget(e.target.value)}
                placeholder="main"
                spellCheck={false}
                className="font-mono text-[12px]"
              />
            </Field>
          </div>

          <Field label={t("release.titleLabel")} hint={t("release.titleHint")}>
            <Input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={tag || "v0.1.0"}
            />
          </Field>

          <Field label={t("release.notes")}>
            <Textarea
              dir="auto"
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              rows={7}
              placeholder={t("release.notesPlaceholder")}
              className="font-sans text-[12px]"
            />
          </Field>

          <div className="grid grid-cols-2 gap-2">
            <label className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
              <span className="text-[12px]">{t("release.draft")}</span>
              <Switch checked={draft} onCheckedChange={setDraft} />
            </label>
            <label className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
              <span className="text-[12px]">{t("release.prerelease")}</span>
              <Switch checked={prerelease} onCheckedChange={setPrerelease} />
            </label>
          </div>

          {error ? (
            <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive">
              {error}
            </p>
          ) : null}
        </div>

        <DialogFooter>
          <Button
            variant="outline"
            className="me-auto gap-1.5"
            onClick={generate}
            disabled={generating || !state}
          >
            {generating ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Sparkles className="size-3.5" />
            )}
            {t("release.generate")}
          </Button>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button onClick={submit} disabled={!canSubmit} className="gap-1.5">
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : <Rocket className="size-3.5" />}
            {t("release.create")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
