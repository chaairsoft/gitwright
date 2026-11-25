import { memo, useEffect, useState } from "react";
import {
  CheckCircle2,
  Copy,
  KeyRound,
  Loader2,
  Lock,
  Monitor,
  Moon,
  PlugZap,
  ScrollText,
  Sparkles,
  Sun,
  XCircle,
} from "lucide-react";
import { useStore } from "@/lib/store";
import { api, errorText } from "@/lib/ipc";
import type { AuditEntry, DiagnosticsInfo, Settings } from "@/lib/types";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { usePrefs, type Theme } from "@/lib/prefs";
import { ACCENTS, NEUTRALS } from "@/lib/palettes";
import { ARABIC_FONTS, LATIN_FONTS, MONO_FONTS, type FontOption } from "@/lib/fonts";
import { contrastRatio, normalizeHex } from "@/lib/color";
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

function AuditRow({ entry }: { entry: AuditEntry }) {
  const { locale } = useI18n();
  const time = new Date(entry.ts * 1000);
  const clock = Number.isNaN(time.getTime())
    ? ""
    : time.toLocaleTimeString(locale, {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      });
  const date = Number.isNaN(time.getTime()) ? "" : time.toLocaleDateString(locale);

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
          <span className="ms-auto shrink-0 text-[9.5px] text-muted-foreground/50">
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

function ThemeOption({
  value,
  current,
  onSelect,
  icon,
  label,
}: {
  value: Theme;
  current: Theme;
  onSelect: (theme: Theme) => void;
  icon: React.ReactNode;
  label: string;
}) {
  const active = value === current;
  return (
    <button
      onClick={() => onSelect(value)}
      className={cn(
        "flex flex-1 flex-col items-center gap-1 rounded-md border px-2 py-2 text-[11px] transition-colors",
        active
          ? "border-primary/40 bg-primary/10 text-foreground"
          : "border-border bg-card/40 text-muted-foreground hover:bg-accent/50",
      )}
    >
      {icon}
      {label}
    </button>
  );
}

function Section({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children: React.ReactNode;
}) {
  return (
    <section className="space-y-2">
      <p className="text-xs font-medium text-muted-foreground">{title}</p>
      {children}
      {hint ? <p className="text-[10px] leading-relaxed text-muted-foreground/70">{hint}</p> : null}
    </section>
  );
}

function Divider() {
  return <div className="h-px bg-border" />;
}

function FontRow({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: FontOption[];
  onChange: (id: string) => void;
}) {
  return (
    <label className="flex items-center gap-2">
      <span className="w-24 shrink-0 text-[11px] text-muted-foreground">{label}</span>
      <select
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className="h-7 flex-1 rounded-md border border-input bg-background/60 px-2 text-[11.5px] text-foreground focus:border-ring focus:outline-none"
      >
        {options.map((option) => (
          <option key={option.id} value={option.id}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}

function SettingsDialogBase({
  open,
  onOpenChange,
  onRunSetup,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRunSetup?: () => void;
}) {
  const settings = useStore((s) => s.settings);
  const saveSettings = useStore((s) => s.saveSettings);
  const toast = useStore((s) => s.toast);
  const { t } = useI18n();
  const theme = usePrefs((s) => s.theme);
  const lang = usePrefs((s) => s.lang);
  const resolved = usePrefs((s) => s.resolved);
  const appearance = usePrefs((s) => s.appearance);
  const setTheme = usePrefs((s) => s.setTheme);
  const setLang = usePrefs((s) => s.setLang);
  const updateAppearance = usePrefs((s) => s.updateAppearance);

  const [tab, setTab] = useState("model");
  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [fastModel, setFastModel] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [protectMain, setProtectMain] = useState(true);
  const [testing, setTesting] = useState(false);

  const [audits, setAudits] = useState<AuditEntry[]>([]);
  const [auditsLoading, setAuditsLoading] = useState(false);
  const [diagnostics, setDiagnostics] = useState<DiagnosticsInfo | null>(null);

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
    if (!open) return;
    let cancelled = false;
    api
      .diagnostics()
      .then((info) => {
        if (!cancelled) setDiagnostics(info);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [open]);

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
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, tab]);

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
      toast("info", t("settings.testNoKey"));
      return;
    }
    if (!apiKey.trim()) {
      toast("info", t("settings.testReenter"));
      return;
    }
    setTesting(true);
    try {
      const reply = await api.testLlm(baseUrl.trim(), model.trim(), apiKey.trim());
      toast("success", t("settings.testOk", { reply }));
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setTesting(false);
    }
  };

  const keyStorageLabel = () => {
    switch (settings?.keyStorage) {
      case "keychain":
        return t("settings.key.keychain");
      case "file":
        return t("settings.key.file");
      default:
        return t("settings.key.none");
    }
  };

  const customValid = normalizeHex(appearance.customAccent) !== null;
  const contrast = customValid
    ? contrastRatio(appearance.customAccent, resolved === "dark" ? "#09090b" : "#ffffff")
    : 0;

  const copyDiagnostics = async () => {
    if (!diagnostics) return;
    const text = [
      `myworkflow ${diagnostics.app}`,
      `git: ${diagnostics.git}`,
      `gh: ${diagnostics.gh}`,
      `system: ${diagnostics.os} (${diagnostics.arch})`,
      `model: ${settings?.model || "—"}`,
    ].join("\n");
    try {
      await navigator.clipboard.writeText(text);
      toast("success", t("settings.copied"));
    } catch {
      toast("error", text);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <PlugZap className="size-4 text-primary" />
            {t("settings.title")}
          </DialogTitle>
          <DialogDescription>{t("settings.desc")}</DialogDescription>
        </DialogHeader>

        <Tabs value={tab} onValueChange={setTab}>
          <TabsList className="mb-3">
            <TabsTrigger value="appearance">
              <Sun className="size-3" />
              {t("settings.tab.appearance")}
            </TabsTrigger>
            <TabsTrigger value="model">
              <PlugZap className="size-3" />
              {t("settings.tab.model")}
            </TabsTrigger>
            <TabsTrigger value="audit">
              <ScrollText className="size-3" />
              {t("settings.tab.audit")}
            </TabsTrigger>
          </TabsList>

          <TabsContent value="appearance">
            <div className="space-y-4">
              <Section title={t("settings.theme")}>
                <div className="flex gap-1.5">
                  <ThemeOption
                    value="light"
                    current={theme}
                    onSelect={setTheme}
                    icon={<Sun className="size-4" />}
                    label={t("settings.theme.light")}
                  />
                  <ThemeOption
                    value="dark"
                    current={theme}
                    onSelect={setTheme}
                    icon={<Moon className="size-4" />}
                    label={t("settings.theme.dark")}
                  />
                  <ThemeOption
                    value="system"
                    current={theme}
                    onSelect={setTheme}
                    icon={<Monitor className="size-4" />}
                    label={t("settings.theme.system")}
                  />
                </div>
              </Section>

              <Divider />

              <Section title={t("settings.accent")}>
                <div className="flex flex-wrap items-center gap-2">
                  {ACCENTS.map((accent) => (
                    <button
                      key={accent.id}
                      onClick={() => updateAppearance({ accent: accent.id })}
                      title={t(`settings.accent.${accent.id}` as MessageKey)}
                      aria-label={t(`settings.accent.${accent.id}` as MessageKey)}
                      className={cn(
                        "size-6 rounded-full ring-offset-2 ring-offset-card transition-shadow",
                        appearance.accent === accent.id
                          ? "ring-2 ring-foreground/60"
                          : "ring-1 ring-border hover:ring-foreground/30",
                      )}
                      style={{ background: accent.swatch }}
                    />
                  ))}
                  <button
                    onClick={() => updateAppearance({ accent: "custom" })}
                    title={t("settings.accent.custom")}
                    aria-label={t("settings.accent.custom")}
                    className={cn(
                      "size-6 rounded-full ring-offset-2 ring-offset-card transition-shadow",
                      appearance.accent === "custom"
                        ? "ring-2 ring-foreground/60"
                        : "ring-1 ring-border hover:ring-foreground/30",
                    )}
                    style={{
                      background:
                        "conic-gradient(from 180deg, #f43f5e, #f59e0b, #10b981, #3b82f6, #8b5cf6, #f43f5e)",
                    }}
                  />
                </div>

                {appearance.accent === "custom" ? (
                  <div className="space-y-1 pt-1">
                    <div className="flex items-center gap-2">
                      <Input
                        value={appearance.customAccent}
                        onChange={(e) => updateAppearance({ customAccent: e.target.value })}
                        placeholder="#7c5cf2"
                        spellCheck={false}
                        className="h-7 w-28 font-mono text-[11px]"
                        aria-label={t("settings.customHex")}
                      />
                      <span
                        className={cn(
                          "text-[10.5px]",
                          contrast >= 4.5 ? "text-success" : "text-warning",
                        )}
                      >
                        {customValid
                          ? t("settings.contrast", { ratio: contrast.toFixed(2) })
                          : t("settings.invalidHex")}
                      </span>
                    </div>
                    {customValid && contrast < 4.5 ? (
                      <p className="text-[10px] text-warning">{t("settings.contrastLow")}</p>
                    ) : null}
                  </div>
                ) : null}
              </Section>

              <Divider />

              <Section title={t("settings.neutral")}>
                <div className="flex items-center gap-2">
                  {NEUTRALS.map((neutral) => (
                    <button
                      key={neutral.id}
                      onClick={() => updateAppearance({ neutral: neutral.id })}
                      title={neutral.id}
                      aria-label={neutral.id}
                      className={cn(
                        "size-5 rounded-full ring-offset-2 ring-offset-card transition-shadow",
                        appearance.neutral === neutral.id
                          ? "ring-2 ring-foreground/60"
                          : "ring-1 ring-border hover:ring-foreground/30",
                      )}
                      style={{ background: neutral.swatch }}
                    />
                  ))}
                </div>
              </Section>

              <Divider />

              <Section title={t("settings.fonts")}>
                <div className="space-y-1.5">
                  <FontRow
                    label={t("settings.fontLatin")}
                    value={appearance.fontLatin}
                    options={LATIN_FONTS}
                    onChange={(id) => updateAppearance({ fontLatin: id })}
                  />
                  <FontRow
                    label={t("settings.fontArabic")}
                    value={appearance.fontArabic}
                    options={ARABIC_FONTS}
                    onChange={(id) => updateAppearance({ fontArabic: id })}
                  />
                  <FontRow
                    label={t("settings.fontMono")}
                    value={appearance.fontMono}
                    options={MONO_FONTS}
                    onChange={(id) => updateAppearance({ fontMono: id })}
                  />
                </div>
              </Section>

              <Divider />

              <Section title={t("settings.numerals")}>
                <div className="flex gap-1.5">
                  {(
                    [
                      ["latin", t("settings.numerals.latin")],
                      ["arabic", t("settings.numerals.arabic")],
                    ] as const
                  ).map(([value, label]) => (
                    <button
                      key={value}
                      onClick={() => updateAppearance({ numerals: value })}
                      className={cn(
                        "flex-1 rounded-md border px-2 py-1.5 text-[11px] transition-colors",
                        appearance.numerals === value
                          ? "border-primary/40 bg-primary/10 text-foreground"
                          : "border-border bg-card/40 text-muted-foreground hover:bg-accent/50",
                      )}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </Section>

              <Section title={t("settings.language")}>
                <div className="flex gap-1.5">
                  {(
                    [
                      ["en", "English"],
                      ["ar", "العربية"],
                    ] as const
                  ).map(([code, label]) => (
                    <button
                      key={code}
                      onClick={() => setLang(code)}
                      className={cn(
                        "flex flex-1 items-center justify-center gap-1.5 rounded-md border px-2 py-2 text-[12px] transition-colors",
                        lang === code
                          ? "border-primary/40 bg-primary/10 text-foreground"
                          : "border-border bg-card/40 text-muted-foreground hover:bg-accent/50",
                      )}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </Section>

              <Divider />

              <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
                <div className="pe-3">
                  <p className="text-[12px] font-medium">{t("settings.reduceMotion")}</p>
                  <p className="text-[10.5px] text-muted-foreground">
                    {t("settings.reduceMotionHint")}
                  </p>
                </div>
                <Switch
                  checked={appearance.reduceMotion}
                  onCheckedChange={(checked) => updateAppearance({ reduceMotion: checked })}
                />
              </div>

              {onRunSetup ? (
                <Button
                  variant="outline"
                  className="w-full justify-start gap-2"
                  onClick={onRunSetup}
                >
                  <Sparkles className="size-3.5" />
                  {t("settings.runSetup")}
                </Button>
              ) : null}

              <Divider />

              <Section title={t("settings.diagnostics")}>
                <div className="space-y-1 rounded-md border border-border bg-background/40 px-2.5 py-2">
                  {[
                    ["myworkflow", diagnostics?.app ?? "—"],
                    ["git", diagnostics?.git ?? "—"],
                    ["gh", diagnostics?.gh ?? "—"],
                    [
                      "system",
                      diagnostics ? `${diagnostics.os} · ${diagnostics.arch}` : "—",
                    ],
                  ].map(([label, value]) => (
                    <div key={label} className="flex items-baseline gap-2 text-[10.5px]">
                      <span className="w-20 shrink-0 text-muted-foreground">{label}</span>
                      <span dir="ltr" className="truncate text-start font-mono text-foreground/80">
                        {value}
                      </span>
                    </div>
                  ))}
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  className="gap-1.5"
                  onClick={copyDiagnostics}
                  disabled={!diagnostics}
                >
                  <Copy className="size-3.5" />
                  {t("settings.copy")}
                </Button>
              </Section>

              <p className="text-[10.5px] leading-relaxed text-muted-foreground/70">
                {t("settings.appearanceNote")}
              </p>
            </div>
          </TabsContent>

          <TabsContent value="model">
            <div className="space-y-3.5">
              <Field label={t("settings.baseUrl")} hint={t("settings.baseUrlHint")}>
                <Input
                  value={baseUrl}
                  onChange={(e) => setBaseUrl(e.target.value)}
                  placeholder="https://…/v1"
                  spellCheck={false}
                  className="font-mono text-[12px]"
                />
              </Field>

              <Field label={t("settings.model")} hint={t("settings.modelHint")}>
                <Input
                  value={model}
                  onChange={(e) => setModel(e.target.value)}
                  placeholder="provider/model-name"
                  spellCheck={false}
                  className="font-mono text-[12px]"
                />
              </Field>

              <Field label={t("settings.fastModel")} hint={t("settings.fastModelHint")}>
                <Input
                  value={fastModel}
                  onChange={(e) => setFastModel(e.target.value)}
                  placeholder="small/cheap-model"
                  spellCheck={false}
                  className="font-mono text-[12px]"
                />
              </Field>

              <Field
                label={t("settings.apiKey")}
                hint={`${keyStorageLabel()} ${settings?.hasApiKey ? t("settings.key.keep") : ""}`.trim()}
              >
                <div className="relative">
                  <KeyRound className="pointer-events-none absolute start-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
                  <Input
                    type="password"
                    value={apiKey}
                    onChange={(e) => setApiKey(e.target.value)}
                    placeholder={settings?.hasApiKey ? "•••••••••••• (unchanged)" : "sk-…"}
                    autoComplete="off"
                    className="ps-8 font-mono text-[12px]"
                  />
                </div>
              </Field>

              <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
                <div className="pe-3">
                  <p className="text-[12px] font-medium">{t("settings.protect")}</p>
                  <p className="text-[10.5px] text-muted-foreground">
                    {t("settings.protectHint")}
                  </p>
                </div>
                <Switch checked={protectMain} onCheckedChange={setProtectMain} />
              </div>

              <div className="flex items-start gap-2 rounded-md border border-border/70 bg-background/40 px-2.5 py-2 text-[10.5px] leading-relaxed text-muted-foreground">
                <Lock className="mt-0.5 size-3 shrink-0" />
                {t("settings.privacy")}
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
                  {t("settings.auditEmpty")}
                </div>
              ) : (
                audits.map((entry, i) => <AuditRow key={i} entry={entry} />)
              )}
            </div>
            <p className="mt-2 text-[10px] leading-relaxed text-muted-foreground/60">
              {t("settings.auditNote")}
            </p>
          </TabsContent>
        </Tabs>

        <DialogFooter>
          {tab === "model" ? (
            <>
              <Button variant="ghost" onClick={test} disabled={testing} className="me-auto gap-1.5">
                {testing ? (
                  <Loader2 className="size-3.5 animate-spin" />
                ) : (
                  <PlugZap className="size-3.5" />
                )}
                {t("settings.test")}
              </Button>
              <Button variant="ghost" onClick={() => onOpenChange(false)}>
                {t("common.cancel")}
              </Button>
              <Button onClick={save}>{t("common.save")}</Button>
            </>
          ) : (
            <Button variant="ghost" onClick={() => onOpenChange(false)}>
              {t("common.close")}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

export const SettingsDialog = memo(SettingsDialogBase);
