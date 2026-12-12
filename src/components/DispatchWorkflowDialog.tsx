import { useEffect, useState } from "react";
import { Loader2, Play, Workflow } from "lucide-react";
import { api, errorText } from "@/lib/ipc";
import { useI18n } from "@/lib/i18n";
import { useStore } from "@/lib/store";
import type { WorkflowSummary } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Input, Textarea } from "@/components/ui/input";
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

export function DispatchWorkflowDialog({
  open,
  workflows,
  defaultRef,
  onOpenChange,
  onDispatched,
}: {
  open: boolean;
  workflows: WorkflowSummary[];
  defaultRef: string;
  onOpenChange: (open: boolean) => void;
  onDispatched?: () => void;
}) {
  const root = useStore((s) => s.state?.summary.root);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();
  const [workflowId, setWorkflowId] = useState("");
  const [gitRef, setGitRef] = useState(defaultRef);
  const [inputs, setInputs] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setWorkflowId(workflows[0] ? String(workflows[0].id) : "");
    setGitRef(defaultRef);
    setInputs("");
    setError(null);
    setBusy(false);
  }, [open, defaultRef, workflows]);

  const submit = async () => {
    if (!root || !workflowId) {
      setError(t("actions.dispatch.noWorkflow"));
      return;
    }
    let parsed: Record<string, string> | null = null;
    if (inputs.trim()) {
      try {
        const value = JSON.parse(inputs) as unknown;
        if (!value || typeof value !== "object" || Array.isArray(value)) {
          throw new Error("not an object");
        }
        const record = value as Record<string, unknown>;
        for (const entry of Object.values(record)) {
          if (typeof entry !== "string") throw new Error("not a string");
        }
        parsed = record as Record<string, string>;
      } catch {
        setError(t("actions.dispatch.inputsError"));
        return;
      }
    }
    setBusy(true);
    setError(null);
    try {
      await api.actionsDispatch(root, Number(workflowId), gitRef.trim(), parsed);
      toast("success", t("actions.dispatch.started"));
      onDispatched?.();
      onOpenChange(false);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Workflow className="size-4 text-primary" />
            {t("actions.dispatch.title")}
          </DialogTitle>
          <DialogDescription>{t("actions.dispatch.desc")}</DialogDescription>
        </DialogHeader>

        <div className="space-y-2.5">
          <label className="block space-y-1">
            <span className="text-[11px] font-medium text-muted-foreground">
              {t("actions.dispatch.workflow")}
            </span>
            <Select value={workflowId} onValueChange={setWorkflowId}>
              <SelectTrigger className="h-8 text-[11.5px]">
                <SelectValue placeholder={t("actions.dispatch.workflow")} />
              </SelectTrigger>
              <SelectContent>
                {workflows.map((workflow) => (
                  <SelectItem key={workflow.id} value={String(workflow.id)}>
                    {workflow.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </label>

          <label className="block space-y-1">
            <span className="text-[11px] font-medium text-muted-foreground">
              {t("actions.dispatch.ref")}
            </span>
            <Input
              value={gitRef}
              onChange={(event) => setGitRef(event.target.value)}
              placeholder="main"
              spellCheck={false}
              className="h-8 font-mono text-[11.5px]"
            />
          </label>

          <label className="block space-y-1">
            <span className="text-[11px] font-medium text-muted-foreground">
              {t("actions.dispatch.inputs")}
            </span>
            <Textarea
              value={inputs}
              onChange={(event) => setInputs(event.target.value)}
              rows={4}
              dir="ltr"
              spellCheck={false}
              placeholder={'{\n  "environment": "staging"\n}'}
              className="font-mono text-[11px]"
            />
          </label>

          {error ? (
            <p className="rounded-md border border-destructive/25 bg-destructive/10 px-2 py-1.5 text-[10.5px] text-destructive">
              {error}
            </p>
          ) : null}
        </div>

        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)} disabled={busy}>
            {t("common.cancel")}
          </Button>
          <Button className="gap-1.5" onClick={submit} disabled={busy || !workflowId}>
            {busy ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Play className="size-3.5" />
            )}
            {t("actions.dispatch.run")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
