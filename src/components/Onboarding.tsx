import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArrowRight,
  Check,
  CloudDownload,
  FolderGit2,
  GitBranch,
  Loader2,
  ShieldCheck,
  Sparkles,
  Terminal,
} from "lucide-react";
import { useStore } from "@/lib/store";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { api, errorText } from "@/lib/ipc";
import type { Settings } from "@/lib/types";
import { markOnboardingDone } from "@/lib/onboarding";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/input";
import { CloneDialog } from "@/components/CloneDialog";

const TOTAL = 4;

export function Onboarding({
  open: visible,
  startStep,
  onFinish,
}: {
  open: boolean;
  startStep: number;
  onFinish: () => void;
}) {
  const settings = useStore((s) => s.settings);
  const state = useStore((s) => s.state);
  const openRepo = useStore((s) => s.openRepo);
  const saveSettings = useStore((s) => s.saveSettings);
  const toast = useStore((s) => s.toast);
  const busy = useStore((s) => s.busy);
  const { t } = useI18n();

  const [step, setStep] = useState(0);
  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [fastModel, setFastModel] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [testing, setTesting] = useState(false);
  const [tested, setTested] = useState(false);
  const [cloneOpen, setCloneOpen] = useState(false);

  useEffect(() => {
    if (!visible) return;
    // Read settings once: depending on the store object would reset the wizard
    // step every time the repository or settings refresh.
    const snapshot = useStore.getState().settings;
    setStep(Math.min(Math.max(startStep, 0), TOTAL - 1));
    setBaseUrl(snapshot?.baseUrl ?? "");
    setModel(snapshot?.model ?? "");
    setFastModel(snapshot?.fastModel ?? "");
    setApiKey("");
    setTested(false);
  }, [visible, startStep]);

  if (!visible) return null;

  const finish = () => {
    markOnboardingDone();
    onFinish();
  };

  const pickFolder = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("onb.repo.open"),
    });
    if (typeof selected === "string") await openRepo(selected);
  };

  const saveModel = async () => {
    if (!settings) return;
    const next: Settings = {
      ...settings,
      baseUrl: baseUrl.trim(),
      model: model.trim(),
      fastModel: fastModel.trim(),
      apiKey,
    };
    const ok = await saveSettings(next);
    if (ok) setStep(3);
  };

  const testConnection = async () => {
    if (!apiKey.trim()) {
      toast("info", t("settings.testReenter"));
      return;
    }
    setTesting(true);
    setTested(false);
    try {
      const reply = await api.testLlm(baseUrl.trim(), model.trim(), apiKey.trim());
      setTested(true);
      toast("success", t("settings.testOk", { reply }));
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setTesting(false);
    }
  };

  const canSaveModel =
    baseUrl.trim().length > 0 &&
    model.trim().length > 0 &&
    (apiKey.trim().length > 0 || !!settings?.hasApiKey);

  const bullets: { icon: React.ReactNode; text: MessageKey }[] = [
    { icon: <ShieldCheck className="size-3.5 text-primary" />, text: "onb.welcome.p1" },
    { icon: <Terminal className="size-3.5 text-primary" />, text: "onb.welcome.p2" },
    { icon: <Sparkles className="size-3.5 text-primary" />, text: "onb.welcome.p3" },
  ];

  return (
    <div className="fixed inset-0 z-[70] flex items-center justify-center bg-background p-6">
      <div className="animate-fade w-full max-w-xl rounded-2xl border border-border bg-card p-6 shadow-xl shadow-black/20">
        <div className="flex items-center gap-2">
          <div className="grid size-7 place-items-center rounded-lg bg-primary/15 ring-1 ring-primary/30">
            <GitBranch className="size-4 text-primary" />
          </div>
          <span className="text-[13px] font-semibold tracking-tight">myworkflow</span>
          <span className="ms-auto text-[10px] text-muted-foreground">
            {t("onb.step", { current: step + 1, total: TOTAL })}
          </span>
        </div>

        <div className="mt-3 flex gap-1">
          {Array.from({ length: TOTAL }).map((_, i) => (
            <span
              key={i}
              className={
                "h-0.5 flex-1 rounded-full transition-colors " +
                (i <= step ? "bg-primary" : "bg-muted")
              }
            />
          ))}
        </div>

        <div className="mt-5 min-h-[248px]">
          {step === 0 ? (
            <div>
              <h2 className="text-[15px] font-semibold">{t("onb.welcome.title")}</h2>
              <p className="mt-1.5 text-[12px] leading-relaxed text-muted-foreground">
                {t("onb.welcome.body")}
              </p>
              <ul className="mt-4 space-y-2">
                {bullets.map((b) => (
                  <li key={b.text} className="flex items-start gap-2 text-[12px] text-foreground/85">
                    <span className="mt-0.5 shrink-0">{b.icon}</span>
                    {t(b.text)}
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          {step === 1 ? (
            <div>
              <h2 className="text-[15px] font-semibold">{t("onb.repo.title")}</h2>
              <p className="mt-1.5 text-[12px] leading-relaxed text-muted-foreground">
                {t("onb.repo.body")}
              </p>

              {state ? (
                <div className="mt-4 flex items-center gap-2 rounded-lg border border-border bg-background/50 px-3 py-2.5">
                  <FolderGit2 className="size-4 shrink-0 text-primary" />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[12px] font-medium">{state.summary.name}</p>
                    <p dir="ltr" className="truncate text-start font-mono text-[10px] text-muted-foreground">
                      {state.summary.root}
                    </p>
                  </div>
                  <span className="shrink-0 rounded bg-muted/60 px-1.5 py-0.5 font-mono text-[10px] text-foreground/80">
                    {state.summary.branch}
                  </span>
                  <Check className="size-3.5 shrink-0 text-success" />
                </div>
              ) : (
                <div className="mt-4 flex h-24 items-center justify-center rounded-lg border border-dashed border-border text-[11px] text-muted-foreground">
                  {t("onb.repo.none")}
                </div>
              )}

              <Button
                variant={state ? "outline" : "default"}
                className="mt-3 w-full gap-2"
                onClick={pickFolder}
                disabled={!!busy}
              >
                <FolderGit2 className="size-4" />
                {state ? t("onb.repo.another") : t("onb.repo.open")}
              </Button>
              <Button
                variant="ghost"
                className="mt-1.5 w-full gap-2"
                onClick={() => setCloneOpen(true)}
                disabled={!!busy}
              >
                <CloudDownload className="size-4" />
                {t("clone.menu")}
              </Button>
            </div>
          ) : null}

          {step === 2 ? (
            <div>
              <h2 className="text-[15px] font-semibold">{t("onb.model.title")}</h2>
              <p className="mt-1.5 text-[12px] leading-relaxed text-muted-foreground">
                {t("onb.model.body")}
              </p>

              <div className="mt-3 space-y-2.5">
                <Field label={t("settings.baseUrl")}>
                  <Input
                    value={baseUrl}
                    onChange={(e) => setBaseUrl(e.target.value)}
                    placeholder="https://…/v1"
                    spellCheck={false}
                    className="h-8 font-mono text-[12px]"
                  />
                </Field>
                <Field label={t("settings.model")}>
                  <Input
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                    placeholder="provider/model-name"
                    spellCheck={false}
                    className="h-8 font-mono text-[12px]"
                  />
                </Field>
                <Field
                  label={t("settings.fastModel")}
                  hint={settings?.hasApiKey ? t("settings.key.keep") : undefined}
                >
                  <Input
                    value={fastModel}
                    onChange={(e) => setFastModel(e.target.value)}
                    placeholder="small/cheap-model"
                    spellCheck={false}
                    className="h-8 font-mono text-[12px]"
                  />
                </Field>
                <Field label={t("settings.apiKey")}>
                  <Input
                    type="password"
                    value={apiKey}
                    onChange={(e) => setApiKey(e.target.value)}
                    placeholder={settings?.hasApiKey ? "•••••••••••• (unchanged)" : "sk-…"}
                    autoComplete="off"
                    className="h-8 font-mono text-[12px]"
                  />
                </Field>
              </div>

              <div className="mt-3 flex items-center gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  className="gap-1.5"
                  onClick={testConnection}
                  disabled={testing}
                >
                  {testing ? (
                    <Loader2 className="size-3.5 animate-spin" />
                  ) : (
                    <Sparkles className="size-3.5" />
                  )}
                  {t("onb.model.test")}
                </Button>
                {tested ? (
                  <span className="flex items-center gap-1 text-[10.5px] text-success">
                    <Check className="size-3" />
                    {t("onb.model.ready")}
                  </span>
                ) : null}
              </div>
            </div>
          ) : null}

          {step === 3 ? (
            <div>
              <h2 className="text-[15px] font-semibold">{t("onb.ready.title")}</h2>
              <p className="mt-1.5 text-[12px] leading-relaxed text-muted-foreground">
                {t("onb.ready.body")}
              </p>
              <div className="mt-3 space-y-1.5">
                {(["agent.suggest.plan.1", "agent.suggest.explain.1", "agent.suggest.plan.2"] as MessageKey[]).map(
                  (key) => (
                    <div
                      key={key}
                      className="rounded-md border border-border bg-background/50 px-2.5 py-1.5 text-[11px] text-foreground/85"
                    >
                      {t(key)}
                    </div>
                  ),
                )}
              </div>
              <p className="mt-4 text-[10.5px] text-muted-foreground/70">
                {t("onb.ready.hint")}
              </p>
            </div>
          ) : null}
        </div>

        <div className="mt-5 flex items-center gap-2">
          {step > 0 ? (
            <Button variant="ghost" size="sm" onClick={() => setStep(step - 1)}>
              {t("onb.back")}
            </Button>
          ) : null}

          <Button variant="ghost" size="sm" className="ms-auto" onClick={finish}>
            {t("onb.skip")}
          </Button>

          {step === 0 ? (
            <Button size="sm" className="gap-1.5" onClick={() => setStep(1)}>
              {t("onb.start")}
              <ArrowRight className="size-3.5 rtl:rotate-180" />
            </Button>
          ) : step === 1 ? (
            <Button
              size="sm"
              className="gap-1.5"
              disabled={!state}
              onClick={() => setStep(2)}
            >
              {t("onb.next")}
              <ArrowRight className="size-3.5 rtl:rotate-180" />
            </Button>
          ) : step === 2 ? (
            <>
              <Button variant="ghost" size="sm" onClick={() => setStep(3)}>
                {t("onb.model.later")}
              </Button>
              <Button size="sm" disabled={!canSaveModel || !!busy} onClick={saveModel}>
                {t("onb.model.save")}
              </Button>
            </>
          ) : (
            <Button size="sm" onClick={finish}>
              {t("onb.ready.finish")}
            </Button>
          )}
        </div>
      </div>

      <CloneDialog open={cloneOpen} onOpenChange={setCloneOpen} />
    </div>
  );
}
