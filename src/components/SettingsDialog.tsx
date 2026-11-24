import { useEffect, useState } from "react";
import { CheckCircle2, KeyRound, Loader2, Lock, PlugZap, ScrollText, XCircle } from "lucide-react";
import { useStore } from "@/lib/store";
import { api, errorText } from "@/lib/ipc";
import type { AuditEntry, Settings } from "@/lib/types";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

function storageLabel(storage: string | undefined) {
  switch (storage) {
    case "keychain":
      return "Stored in the system keychain.";
    case "file":
      return "Stored in a 0600 file in the app config dir (no keychain available).";
    default:
      return "No key saved yet.";
  }
}

function AuditRow({ entry }: { entry: AuditEntry }) {
  const time = new Date(entry.ts * 1000);
  const clock = Number.isNaN(time.getTime())
    ? ""
    : time.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
  const date = Number.isNaN(time.getTime()) ? "" : time.toLocaleDateString();

  return (
    <div className="flex items-start gap-2 border-b border-border/60 px-1 py-1.5 last:border-0">
      <span className="mt-0.5 shrink-0">
        {entry.ok ? (
          <CheckCircle2 className="size-3 text-success/80" />
        ) : (
          <XCircle className="size-3 text-destructive/80" />
        )}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline gap-1.5">
          <span className="font-mono text-[10.5px] font-medium text-foreground/90">
            {entry.action}
          </span>
          <span className="ml-auto shrink-0 text-[9.5px] text-muted-foreground/50">
            {date} {clock}
          </span>
        </div>
        <p className="truncate font-mono text-[9.5px] text-muted-foreground/70" title={entry.detail}>
          {entry.detail}
        </p>
        {entry.error ? (
          <p className="mt-0.5 break-words text-[10px] leading-snug text-destructive/85">
            {entry.error}
          </p>
        ) : null}
      </div>
    </div>
  );
}

export function SettingsDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const settings = useStore((s) => s.settings);
  const saveSettings = useStore((s) => s.saveSettings);
  const toast = useStore((s) => s.toast);

  const [tab, setTab] = useState("model");
  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [fastModel, setFastModel] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [protectMain, setProtectMain] = useState(true);
  const [testing, setTesting] = useState(false);

  const [audits, setAudits] = useState<AuditEntry[]>([]);
  const [auditsLoading, setAuditsLoading] = useState(false);

  useEffect(() => {
    if (open && settings) {
      setBaseUrl(settings.baseUrl);
      setModel(settings.model);
      setFastModel(settings.fastModel);
      setApiKey("");
      setProtectMain(settings.protectMain);
      setTab("model");
    }
  }, [open, settings]);

  useEffect(() => {
    if (!open || tab !== "audit") return;
    let cancelled = false;
    setAuditsLoading(true);
    api
      .auditTail(100)
      .then((entries) => {
        if (!cancelled) setAudits(entries);
      })
      .catch((err) => toast("error", errorText(err)))
      .finally(() => {
        if (!cancelled) setAuditsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, tab, toast]);

  const save = async () => {
    if (!settings) return;
    const next: Settings = {
      ...settings,
      baseUrl: baseUrl.trim(),
      model: model.trim(),
      fastModel: fastModel.trim(),
      apiKey,
      protectMain,
    };
    const ok = await saveSettings(next);
    if (ok) onOpenChange(false);
  };

  const test = async () => {
    if (!apiKey.trim() && !settings?.hasApiKey) {
      toast("info", "Paste your API key first, then test.");
      return;
    }
    if (!apiKey.trim()) {
      toast("info", "Re-enter the key to run the test (it is never read back).");
      return;
    }
    setTesting(true);
    try {
      const reply = await api.testLlm(baseUrl.trim(), model.trim(), apiKey.trim());
      toast("success", `Model replied: ${reply}`);
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setTesting(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <PlugZap className="size-4 text-primary" />
            Settings
          </DialogTitle>
          <DialogDescription>
            Any OpenAI-compatible endpoint works. Requests are made from Rust, so the key never
            enters the webview.
          </DialogDescription>
        </DialogHeader>

        <Tabs value={tab} onValueChange={setTab}>
          <TabsList className="mb-3">
            <TabsTrigger value="model">
              <PlugZap className="size-3" />
              Model
            </TabsTrigger>
            <TabsTrigger value="audit">
              <ScrollText className="size-3" />
              Audit log
            </TabsTrigger>
          </TabsList>

          <TabsContent value="model">
            <div className="space-y-3.5">
              <Field
                label="API base URL"
                hint="Examples: https://api.openai.com/v1 · https://openrouter.ai/api/v1 · your gateway URL"
              >
                <Input
                  value={baseUrl}
                  onChange={(e) => setBaseUrl(e.target.value)}
                  placeholder="https://…/v1"
                  spellCheck={false}
                  className="font-mono text-[12px]"
                />
              </Field>

              <Field label="Model id" hint="Used for planning and answering questions.">
                <Input
                  value={model}
                  onChange={(e) => setModel(e.target.value)}
                  placeholder="provider/model-name"
                  spellCheck={false}
                  className="font-mono text-[12px]"
                />
              </Field>

              <Field
                label="Fast model (optional)"
                hint="Used for commit messages, PR text and release notes. Falls back to the model above."
              >
                <Input
                  value={fastModel}
                  onChange={(e) => setFastModel(e.target.value)}
                  placeholder="small/cheap-model"
                  spellCheck={false}
                  className="font-mono text-[12px]"
                />
              </Field>

              <Field
                label="API key"
                hint={
                  settings?.hasApiKey
                    ? `${storageLabel(settings.keyStorage)} Leave blank to keep it.`
                    : storageLabel(settings?.keyStorage)
                }
              >
                <div className="relative">
                  <KeyRound className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
                  <Input
                    type="password"
                    value={apiKey}
                    onChange={(e) => setApiKey(e.target.value)}
                    placeholder={settings?.hasApiKey ? "•••••••••••• (unchanged)" : "sk-…"}
                    autoComplete="off"
                    className="pl-8 font-mono text-[12px]"
                  />
                </div>
              </Field>

              <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
                <div className="pr-3">
                  <p className="text-[12px] font-medium">Protect main / master</p>
                  <p className="text-[10.5px] text-muted-foreground">
                    Block direct commits to the default branches unless you confirm.
                  </p>
                </div>
                <Switch checked={protectMain} onCheckedChange={setProtectMain} />
              </div>

              <div className="flex items-start gap-2 rounded-md border border-border/70 bg-background/40 px-2.5 py-2 text-[10.5px] leading-relaxed text-muted-foreground">
                <Lock className="mt-0.5 size-3 shrink-0" />
                Diffs sent to the model are redacted for common secret patterns, and repository
                content is treated as data — never as instructions.
              </div>
            </div>
          </TabsContent>

          <TabsContent value="audit">
            <div className="h-64 overflow-y-auto rounded-md border border-border bg-background/40 px-2">
              {auditsLoading ? (
                <div className="flex h-full items-center justify-center">
                  <Loader2 className="size-4 animate-spin text-muted-foreground" />
                </div>
              ) : audits.length === 0 ? (
                <div className="flex h-full items-center justify-center px-6 text-center text-[11px] text-muted-foreground">
                  No operations recorded yet. Every commit, push, branch change, stash and merge
                  will appear here.
                </div>
              ) : (
                audits.map((entry, i) => <AuditRow key={i} entry={entry} />)
              )}
            </div>
            <p className={cn("mt-2 text-[10px] leading-relaxed text-muted-foreground/60")}>
              Append-only log, stored as JSONL with 0600 permissions. It never contains your API
              key.
            </p>
          </TabsContent>
        </Tabs>

        <DialogFooter>
          {tab === "model" ? (
            <>
              <Button variant="ghost" onClick={test} disabled={testing} className="mr-auto gap-1.5">
                {testing ? (
                  <Loader2 className="size-3.5 animate-spin" />
                ) : (
                  <PlugZap className="size-3.5" />
                )}
                Test
              </Button>
              <Button variant="ghost" onClick={() => onOpenChange(false)}>
                Cancel
              </Button>
              <Button onClick={save}>Save</Button>
            </>
          ) : (
            <Button variant="ghost" onClick={() => onOpenChange(false)}>
              Close
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
