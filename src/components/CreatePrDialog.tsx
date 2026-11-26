import { useEffect, useState } from "react";
import { GitPullRequest, Loader2, Sparkles, Upload } from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n } from "@/lib/i18n";
import { api, errorText, silentChannel } from "@/lib/ipc";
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

export function CreatePrDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const state = useStore((s) => s.state);
  const busy = useStore((s) => s.busy);
  const createPr = useStore((s) => s.createPr);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();
  const [generating, setGenerating] = useState(false);

  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [base, setBase] = useState("main");
  const [head, setHead] = useState("");
  const [draft, setDraft] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !state) return;
    const names = state.branches.map((b) => b.name);
    const fallbackBase = names.includes("main")
      ? "main"
      : names.includes("master")
        ? "master"
        : (state.summary.upstream?.split("/").slice(1).join("/") ?? "main");
    setHead(state.summary.branch);
    setBase(fallbackBase);
    setTitle(state.commits[0]?.summary ?? "");
    setBody("");
    setDraft(false);
    setError(null);
  }, [open, state]);

  const canSubmit = title.trim().length > 0 && head && base && head !== base && !busy;

  const submit = async () => {
    if (!canSubmit) return;
    setError(null);
    const ok = await createPr({
      title: title.trim(),
      body: body.trim(),
      base,
      head,
      draft,
    });
    if (ok) onOpenChange(false);
    else setError(t("pr.failed"));
  };

  const needsPush = state ? !state.summary.upstream : false;

  const generate = async () => {
    if (!state || !base || !head) return;
    setGenerating(true);
    setError(null);
    try {
      const draft = await api.generatePrDescription(
        state.summary.root,
        base,
        head,
        silentChannel(),
      );
      setTitle(draft.title);
      setBody(draft.body);
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setGenerating(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-xl max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <GitPullRequest className="size-4 text-primary" />
            {t("pr.new")}
          </DialogTitle>
          <DialogDescription>
            {t("pr.desc")}
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-3">
          <div className="grid grid-cols-2 gap-2">
            <Field label={t("pr.base")}>
              <Input
                value={base}
                onChange={(e) => setBase(e.target.value)}
                list="pr-branches"
                className="font-mono text-[12px]"
                spellCheck={false}
              />
            </Field>
            <Field label={t("pr.head")}>
              <Input
                value={head}
                onChange={(e) => setHead(e.target.value)}
                list="pr-branches"
                className="font-mono text-[12px]"
                spellCheck={false}
              />
            </Field>
          </div>
          <datalist id="pr-branches">
            {state?.branches.map((b) => <option key={b.name} value={b.name} />)}
          </datalist>

          {head === base ? (
            <p className="text-[11px] text-destructive">
              {t("pr.sameBranch")}
            </p>
          ) : null}

          <Field label={t("pr.title")}>
            <Input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="feat(scope): short summary"
            />
          </Field>

          <Field label={t("pr.description")} hint={t("pr.descriptionHint")}>
            <Textarea
              dir="auto"
              value={body}
              onChange={(e) => setBody(e.target.value)}
              rows={6}
              placeholder={t("pr.bodyPlaceholder")}
              className="font-sans text-[12px]"
            />
          </Field>

          <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
            <div>
              <p className="text-[12px] font-medium">{t("pr.draft")}</p>
              <p className="text-[10.5px] text-muted-foreground">{t("pr.draftHint")}</p>
            </div>
            <Switch checked={draft} onCheckedChange={setDraft} />
          </div>

          {needsPush ? (
            <p className="flex items-start gap-1.5 rounded-md border border-warning/25 bg-warning/10 px-2 py-1.5 text-[10.5px] leading-relaxed text-warning">
              <Upload className="mt-0.5 size-3 shrink-0" />
              {t("pr.pushHint")}
            </p>
          ) : null}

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
            disabled={generating || !head || !base || head === base || !state}
          >
            {generating ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Sparkles className="size-3.5" />
            )}
            {t("pr.generate")}
          </Button>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button onClick={submit} disabled={!canSubmit} className="gap-1.5">
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : <GitPullRequest className="size-3.5" />}
            {t("pr.create")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
