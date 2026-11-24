import { useEffect, useState } from "react";
import { KeyRound, Loader2, Lock, PlugZap } from "lucide-react";
import { useStore } from "@/lib/store";
import { api, errorText } from "@/lib/ipc";
import type { Settings } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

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

  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [protectMain, setProtectMain] = useState(true);
  const [testing, setTesting] = useState(false);

  useEffect(() => {
    if (open && settings) {
      setBaseUrl(settings.baseUrl);
      setModel(settings.model);
      setApiKey("");
      setProtectMain(settings.protectMain);
    }
  }, [open, settings]);

  const save = async () => {
    if (!settings) return;
    const next: Settings = {
      ...settings,
      baseUrl: baseUrl.trim(),
      model: model.trim(),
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
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <PlugZap className="size-4 text-primary" />
            Model provider
          </DialogTitle>
          <DialogDescription>
            Any OpenAI-compatible endpoint works. Requests are made from Rust, so the key never
            enters the webview.
          </DialogDescription>
        </DialogHeader>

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

          <Field label="Model id" hint="Small, cheap models are enough for commit messages.">
            <Input
              value={model}
              onChange={(e) => setModel(e.target.value)}
              placeholder="provider/model-name"
              spellCheck={false}
              className="font-mono text-[12px]"
            />
          </Field>

          <Field
            label="API key"
            hint={
              settings?.hasApiKey
                ? "A key is already stored. Leave blank to keep it."
                : "Stored in a 0600 file in your app config directory — never in the repo or logs."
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
            Diffs sent to the model are redacted for common secret patterns, and repository content
            is treated as data — never as instructions.
          </div>
        </div>

        <DialogFooter>
          <Button variant="ghost" onClick={test} disabled={testing} className="mr-auto gap-1.5">
            {testing ? <Loader2 className="size-3.5 animate-spin" /> : <PlugZap className="size-3.5" />}
            Test
          </Button>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button onClick={save}>Save</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
