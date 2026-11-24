import { useEffect, useState } from "react";
import { Loader2, Rocket, Sparkles } from "lucide-react";
import { useStore } from "@/lib/store";
import { api, errorText } from "@/lib/ipc";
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
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const state = useStore((s) => s.state);
  const busy = useStore((s) => s.busy);
  const createRelease = useStore((s) => s.createRelease);
  const toast = useStore((s) => s.toast);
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
    setTag("");
    setTitle("");
    setNotes("");
    setDraft(false);
    setPrerelease(false);
    setTarget(state?.summary.branch ?? "main");
    setError(null);
  }, [open, state?.summary.branch]);

  const canSubmit = tag.trim().length > 0 && !busy;

  const generate = async () => {
    if (!state) return;
    setGenerating(true);
    setError(null);
    try {
      const notes = await api.generateReleaseNotes(
        state.summary.root,
        tag.trim() || null,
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
    else setError("The release was not created. Check the notification for details.");
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-lg max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Rocket className="size-4 text-primary" />
            New release
          </DialogTitle>
          <DialogDescription>
            Creates a GitHub release and the tag through the GitHub CLI.
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-3">
          <div className="grid grid-cols-2 gap-2">
            <Field label="Tag" hint="Must be a valid git tag, e.g. v1.4.0">
              <Input
                value={tag}
                onChange={(e) => setTag(e.target.value)}
                placeholder="v0.1.0"
                spellCheck={false}
                className="font-mono text-[12px]"
              />
            </Field>
            <Field label="Target" hint="Branch or commit the tag points at.">
              <Input
                value={target}
                onChange={(e) => setTarget(e.target.value)}
                placeholder="main"
                spellCheck={false}
                className="font-mono text-[12px]"
              />
            </Field>
          </div>

          <Field label="Release title" hint="Leave empty to use the tag.">
            <Input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={tag || "v0.1.0"}
            />
          </Field>

          <Field label="Release notes">
            <Textarea
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              rows={7}
              placeholder={"## What's new\n\n- …\n\n## Breaking changes\n\n- none"}
              className="font-sans text-[12px]"
            />
          </Field>

          <div className="grid grid-cols-2 gap-2">
            <label className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
              <span className="text-[12px]">Draft</span>
              <Switch checked={draft} onCheckedChange={setDraft} />
            </label>
            <label className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
              <span className="text-[12px]">Pre-release</span>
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
            className="mr-auto gap-1.5"
            onClick={generate}
            disabled={generating || !state}
          >
            {generating ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Sparkles className="size-3.5" />
            )}
            Generate notes
          </Button>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button onClick={submit} disabled={!canSubmit} className="gap-1.5">
            {busy ? <Loader2 className="size-3.5 animate-spin" /> : <Rocket className="size-3.5" />}
            Create release
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
