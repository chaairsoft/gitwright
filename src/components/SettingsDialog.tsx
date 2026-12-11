import { memo, useEffect, useRef, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  AlertTriangle,
  CheckCircle2,
  Info,
  Copy,
  Code2,
  ExternalLink,
  KeyRound,
  Loader2,
  Lock,
  Monitor,
  Download,
  Moon,
  Palette,
  PlugZap,
  RefreshCw,
  RotateCcw,
  Scale,
  ScrollText,
  ShieldCheck,
  Sparkles,
  Sun,
  UserRound,
  Wifi,
  XCircle,
} from "lucide-react";
import { useStore } from "@/lib/store";
import {
  AI_PROVIDER_PRESETS,
  findProviderPreset,
  isLocalAiBaseUrl,
} from "@/lib/providers";
import { api, errorText } from "@/lib/ipc";
import type {
  AuditEntry,
  DiagnosticsInfo,
  GitAuthInfo,
  GitAuthTest,
  GitHubRemote,
  GitHubSession,
  LlmModel,
  Settings,
} from "@/lib/types";
import { useI18n, type MessageKey } from "@/lib/i18n";
import { useUpdater } from "@/lib/updater";
import { useGitIdentity } from "@/lib/useGitIdentity";
import { GitHubLoginPanel } from "@/components/GitHubLoginPanel";
import { resetUiPreferences, usePrefs, type Theme } from "@/lib/prefs";
import { ACCENTS, NEUTRALS } from "@/lib/palettes";
import { ARABIC_FONTS, LATIN_FONTS, MONO_FONTS, type FontOption } from "@/lib/fonts";
import { contrastRatio, normalizeHex } from "@/lib/color";
import { cn, timeAgo } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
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

function notifyGithubAuthChanged() {
  window.dispatchEvent(new Event("gitwright:github-auth"));
}

function Section({
  title,
  hint,
  children,
  className,
}: {
  title: string;
  hint?: string;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <section className={cn("space-y-2", className)}>
      <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/70">
        {title}
      </p>
      {children}
      {hint ? <p className="text-[10px] leading-relaxed text-muted-foreground/70">{hint}</p> : null}
    </section>
  );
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
    <div className="flex items-center gap-2">
      <span className="w-24 shrink-0 text-[11px] text-muted-foreground">{label}</span>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger className="h-7 flex-1 text-[11.5px]">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {options.map((option) => (
            <SelectItem key={option.id} value={option.id}>
              {option.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

function NavItem({
  value,
  icon,
  label,
}: {
  value: string;
  icon: React.ReactNode;
  label: string;
}) {
  return (
    <TabsTrigger
      value={value}
      className="flex h-8 w-full items-center justify-start gap-2 rounded-md px-2 text-[12px] text-muted-foreground data-[state=active]:bg-accent data-[state=active]:text-foreground data-[state=active]:shadow-none"
    >
      {icon}
      {label}
    </TabsTrigger>
  );
}

/** Remaining time until a Unix reset timestamp, e.g. "43m" or "2h 5m". */
function resetLabel(reset: number, now: number): string {
  const diff = reset * 1000 - now;
  if (diff <= 0) return "0m";
  const minutes = Math.ceil(diff / 60000);
  if (minutes < 60) return `${minutes}m`;
  return `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
}

function SettingsDialogBase({
  open,
  onOpenChange,
  initialTab,
  onRunSetup,
  onConfigureIdentity,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  initialTab?: string;
  onRunSetup?: () => void;
  onConfigureIdentity?: () => void;
}) {
  const settings = useStore((s) => s.settings);
  const saveSettings = useStore((s) => s.saveSettings);
  const toast = useStore((s) => s.toast);
  const repoRemote = useStore((s) => s.state?.summary.remoteUrl ?? "");
  const repoRoot = useStore((s) => s.state?.summary.root ?? null);
  const {
    identity,
    loading: identityLoading,
    error: identityError,
    reload: reloadIdentity,
  } = useGitIdentity(repoRoot);
  const { t, locale } = useI18n();
  const theme = usePrefs((s) => s.theme);
  const lang = usePrefs((s) => s.lang);
  const resolved = usePrefs((s) => s.resolved);
  const appearance = usePrefs((s) => s.appearance);
  const setTheme = usePrefs((s) => s.setTheme);
  const setLang = usePrefs((s) => s.setLang);
  const updateAppearance = usePrefs((s) => s.updateAppearance);

  const [tab, setTab] = useState("appearance");
  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [provider, setProvider] = useState("custom");
  const [models, setModels] = useState<LlmModel[]>([]);
  const [modelsLoading, setModelsLoading] = useState(false);
  const [customModel, setCustomModel] = useState(false);
  const [apiKey, setApiKey] = useState("");
  const [protectMain, setProtectMain] = useState(true);
  const [saveAgentHistory, setSaveAgentHistory] = useState(true);
  const [agentGithubContext, setAgentGithubContext] = useState(true);
  const [confirmClearHistory, setConfirmClearHistory] = useState(false);
  const [clearingHistory, setClearingHistory] = useState(false);
  const [testing, setTesting] = useState(false);

  const [confirmReset, setConfirmReset] = useState(false);
  const [audits, setAudits] = useState<AuditEntry[]>([]);
  const [auditsLoading, setAuditsLoading] = useState(false);
  const [diagnostics, setDiagnostics] = useState<DiagnosticsInfo | null>(null);
  const [diagnosticsChecking, setDiagnosticsChecking] = useState(false);
  const [auth, setAuth] = useState<GitAuthInfo | null>(null);
  const [session, setSession] = useState<GitHubSession | null>(null);
  const sessionHostRef = useRef<string | null>(null);
  const [now, setNow] = useState(Date.now());
  const [authLoading, setAuthLoading] = useState(false);
  const [testUrl, setTestUrl] = useState("");
  const [authTesting, setAuthTesting] = useState(false);
  const [testResult, setTestResult] = useState<GitAuthTest | null>(null);
  const [hosts, setHosts] = useState<GitHubRemote[]>([]);
  const [hostsLoading, setHostsLoading] = useState(false);
  const [tokenHost, setTokenHost] = useState<string | null>(null);
  const [loginHost, setLoginHost] = useState<string | null>(null);
  const [loginAvailable, setLoginAvailable] = useState(false);
  const [tokenValue, setTokenValue] = useState("");
  const [tokenSaving, setTokenSaving] = useState(false);
  const updatePhase = useUpdater((state) => state.phase);
  const updateVersion = useUpdater((state) => state.version);
  const updateMode = useUpdater((state) => state.mode);
  const setUpdateMode = useUpdater((state) => state.setMode);
  const lastUpdateCheck = useUpdater((state) => state.lastCheck);
  const checkUpdates = useUpdater((state) => state.check);
  const openUpdate = useUpdater((state) => state.openDialog);

  useEffect(() => {
    if (open && settings) {
      setBaseUrl(settings.baseUrl);
      setModel(settings.model);
      setProvider(findProviderPreset(settings.baseUrl)?.id ?? "custom");
      setModels([]);
      setCustomModel(false);
      setApiKey("");
      setProtectMain(settings.protectMain);
      setSaveAgentHistory(settings.saveAgentHistory);
      setAgentGithubContext(settings.agentGithubContext);
      setConfirmClearHistory(false);
      setTab(initialTab ?? "appearance");
      setTestResult(null);
      setAuth(null);
    }
  }, [open, settings, initialTab]);

  const loadDiagnostics = () => {
    setDiagnosticsChecking(true);
    api
      .diagnostics()
      .then(setDiagnostics)
      .catch(() => undefined)
      .finally(() => setDiagnosticsChecking(false));
  };

  useEffect(() => {
    if (!open) return;
    loadDiagnostics();
    reloadIdentity();
    // Diagnostics are re-read every time the dialog opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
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

  const loadAuth = () => {
    setAuthLoading(true);
    api
      .gitAuthInfo()
      .then(setAuth)
      .catch((err) => toast("error", errorText(err)))
      .finally(() => setAuthLoading(false));
  };

  /** Refreshes only the quota; `/rate_limit` does not spend the account's quota. */
  const refreshRates = (host: string) => {
    api
      .githubRates(host)
      .then((rates) => {
        setSession((current) =>
          current && current.host === host ? { ...current, rates } : current,
        );
        setNow(Date.now());
      })
      .catch(() => undefined);
  };

  const loadSession = (list: GitHubRemote[], force = false) => {
    const host = list.find((entry) => entry.hasToken)?.host ?? "github.com";
    // `/user` costs one request. Reopening the panel only refreshes the free
    // quota, unless the token just changed.
    if (!force && sessionHostRef.current === host) {
      refreshRates(host);
      return;
    }
    sessionHostRef.current = host;
    api
      .githubSession(host)
      .then(setSession)
      .catch(() => {
        sessionHostRef.current = null;
        setSession(null);
      });
  };

  const loadHosts = (force = false) => {
    if (!repoRoot) {
      setHosts([]);
      loadSession([], force);
      return;
    }
    setHostsLoading(true);
    api
      .githubRemotes(repoRoot)
      .then((list) => {
        setHosts(list);
        loadSession(list, force);
      })
      .catch((err) => toast("error", errorText(err)))
      .finally(() => setHostsLoading(false));
  };

  const saveHostToken = async (host: GitHubRemote) => {
    if (!tokenValue.trim()) return;
    setTokenSaving(true);
    try {
      const token = tokenValue.trim();
      // Validate before storing, so a wrong token is never persisted.
      const account = await api.verifyGitHubToken(host.host, token);
      await api.saveGitHubToken(host.host, token);
      setTokenHost(null);
      setTokenValue("");
      loadHosts(true);
      notifyGithubAuthChanged();
      toast("success", t("settings.hosts.connectedAs", { login: account.login }));
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setTokenSaving(false);
    }
  };

  const clearHostToken = async (host: GitHubRemote) => {
    try {
      await api.clearGitHubToken(host.host);
      loadHosts(true);
      notifyGithubAuthChanged();
      toast("success", t("settings.hosts.tokenCleared"));
    } catch (err) {
      toast("error", errorText(err));
    }
  };

  const verifyHostToken = async (host: GitHubRemote) => {
    try {
      const account = await api.githubAccount(host.host);
      toast("success", t("settings.hosts.connectedAs", { login: account.login }));
    } catch (err) {
      toast("error", errorText(err));
    }
  };

  useEffect(() => {
    if (open && tab === "auth") {
      loadAuth();
      loadHosts();
      api
        .githubLoginAvailable()
        .then(setLoginAvailable)
        .catch(() => setLoginAvailable(false));
    } else if (!open || tab !== "auth") {
      setLoginHost(null);
      setTokenHost(null);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, tab, repoRoot]);

  const sessionHost = session?.host;
  useEffect(() => {
    if (!open || tab !== "auth") return;
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, [open, tab]);

  useEffect(() => {
    if (!open || tab !== "auth" || !sessionHost) return;
    const timer = window.setInterval(() => {
      // `/rate_limit` is free, so the countdown can refresh without spending
      // quota on `/user` every minute.
      api
        .githubRates(sessionHost)
        .then((rates) => {
          setSession((current) => (current ? { ...current, rates } : current));
          setNow(Date.now());
        })
        .catch(() => undefined);
    }, 60_000);
    return () => window.clearInterval(timer);
  }, [open, tab, sessionHost]);

  useEffect(() => {
    if (tab !== "auth" || testUrl || !repoRemote) return;
    setTestUrl(repoRemote);
  }, [tab, repoRemote, testUrl]);

  const runAuthTest = async () => {
    const url = testUrl.trim();
    if (!url) {
      toast("info", t("settings.auth.testNeedUrl"));
      return;
    }
    setAuthTesting(true);
    setTestResult(null);
    try {
      setTestResult(await api.gitAuthTest(url));
    } catch (err) {
      setTestResult({ ok: false, target: url, branchCount: 0, detail: errorText(err) });
    } finally {
      setAuthTesting(false);
    }
  };

  const providerPreset =
    AI_PROVIDER_PRESETS.find((entry) => entry.id === provider) ?? null;
  const modelInList = models.some((entry) => entry.id === model);
  const localEndpoint = Boolean(providerPreset?.local) || isLocalAiBaseUrl(baseUrl);

  const chooseProvider = (id: string) => {
    setProvider(id);
    setModels([]);
    setCustomModel(false);
    const preset = AI_PROVIDER_PRESETS.find((entry) => entry.id === id);
    if (preset?.baseUrl) setBaseUrl(preset.baseUrl);
  };

  const updateBaseUrl = (value: string) => {
    setBaseUrl(value);
    setModels([]);
    setCustomModel(false);
    setProvider(findProviderPreset(value)?.id ?? "custom");
  };

  const loadModels = async () => {
    if (!baseUrl.trim()) {
      toast("info", t("settings.baseUrlRequired"));
      return;
    }
    setModelsLoading(true);
    try {
      const list = await api.listLlmModels(
        baseUrl.trim(),
        apiKey.trim(),
        providerPreset?.modelsUrl,
      );
      setModels(list);
      setCustomModel(false);
      if (!model.trim() && list.length > 0) setModel(list[0].id);
      toast("success", t("settings.modelsFound", { count: list.length }));
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setModelsLoading(false);
    }
  };

  const save = async () => {
    if (!settings) return;
    const next: Settings = {
      ...settings,
      baseUrl: baseUrl.trim(),
      model: model.trim(),
      apiKey,
      protectMain,
      saveAgentHistory,
      agentGithubContext,
    };
    const ok = await saveSettings(next);
    if (ok) onOpenChange(false);
  };

  const clearAllAgentHistory = async () => {
    setClearingHistory(true);
    try {
      const count = await api.clearAllAgentHistory();
      useStore.getState().clearAgent();
      setConfirmClearHistory(false);
      toast(
        count > 0 ? "success" : "info",
        count > 0
          ? t("settings.agentHistoryCleared", { count })
          : t("settings.agentHistoryEmpty"),
      );
    } catch (err) {
      toast("error", errorText(err));
    } finally {
      setClearingHistory(false);
    }
  };

  const test = async () => {
    if (!localEndpoint && !apiKey.trim() && !settings?.hasApiKey) {
      toast("info", t("settings.testNoKey"));
      return;
    }
    if (!localEndpoint && !apiKey.trim()) {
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

  /** Friendly name for the effective git credential helper. */
  const helperLabel = (kind: string | null, raw: string | null) => {
    if (!raw) return t("settings.auth.missing");
    const suffix = session ? ` (${t("settings.auth.fallback")})` : "";
    switch (kind) {
      case "gh":
        return `${t("settings.auth.helperGh")}${suffix}`;
      case "osxkeychain":
        return `${t("settings.auth.helperKeychain")}${suffix}`;
      case "manager":
        return `${t("settings.auth.helperManager")}${suffix}`;
      case "libsecret":
        return `${t("settings.auth.helperLibsecret")}${suffix}`;
      case "store":
        return `${t("settings.auth.helperStore")}${suffix}`;
      case "cache":
        return `${t("settings.auth.helperCache")}${suffix}`;
      case "custom":
        return `${t("settings.auth.helperCustom")}${suffix}`;
      case "reset":
        return t("settings.auth.helperDisabled");
      default:
        return `${raw}${suffix}`;
    }
  };

  type AuthRow = [label: string, value: string, title?: string, warn?: boolean];
  type AuthGroup = { title: string; columns: 1 | 2; rows: AuthRow[] };

  const authGroups: AuthGroup[] = auth
    ? [
        ...(session
          ? ([
              {
                title: t("settings.auth.groupSession"),
                columns: 2,
                rows: [
                  [t("settings.auth.account"), `@${session.login}`],
                  [
                    t("settings.auth.scopes"),
                    session.scopes.length ? session.scopes.join(", ") : "—",
                  ],
                ] as AuthRow[],
              },
              {
                title: t("settings.auth.groupQuota"),
                columns: 1,
                rows: [
                  [
                    t("settings.auth.quota"),
                    `\u200e${session.rates.core.remaining} / ${session.rates.core.limit} · ${t(
                      "settings.auth.quotaResetIn",
                      { time: resetLabel(session.rates.core.reset, now) },
                    )}`,
                    t("settings.auth.quotaUsed", { used: session.rates.core.used }),
                    session.rates.core.limit > 0 && session.rates.core.remaining < 100,
                  ],
                  ...(session.rates.graphql
                    ? ([
                        [
                          t("settings.auth.graphqlQuota"),
                          `\u200e${session.rates.graphql.remaining} / ${session.rates.graphql.limit} · ${t(
                            "settings.auth.quotaResetIn",
                            { time: resetLabel(session.rates.graphql.reset, now) },
                          )}`,
                          t("settings.auth.quotaUsed", {
                            used: session.rates.graphql.used,
                          }),
                          session.rates.graphql.limit > 0 &&
                            session.rates.graphql.remaining < 100,
                        ],
                      ] as AuthRow[])
                    : []),
                ] as AuthRow[],
              },
            ] as AuthGroup[])
          : []),
        {
          title: t("settings.auth.groupMachine"),
          columns: 2,
          rows: [
            [t("settings.auth.git"), auth.gitVersion ?? "—"],
            [
              t("settings.auth.ssh"),
              auth.ssh.reachable
                ? t("settings.auth.identities", { count: auth.ssh.identities })
                : t("settings.auth.missing"),
            ],
            [
              t("settings.auth.https"),
              helperLabel(auth.githubHelperKind, auth.githubHelper),
              auth.githubHelper ?? undefined,
            ],
            [
              t("settings.auth.credFile"),
              auth.credentialFile ? t("settings.auth.ready") : t("common.none"),
            ],
          ] as AuthRow[],
        },
      ]
    : [];

  const connected = Boolean(session);
  // The GitHub host must be reachable before any repository is open, so the
  // user can sign in first and clone afterwards.
  const fallbackHost: GitHubRemote = {
    remote: "github.com",
    url: "https://github.com",
    host: "github.com",
    owner: "",
    repo: "",
    hasToken: session?.host === "github.com",
    tokenStorage: session?.host === "github.com" ? session.storage : "none",
  };
  const displayHosts = hosts.some((host) => host.host === "github.com")
    ? hosts
    : [fallbackHost, ...hosts];
  const fallbackReady = auth ? auth.recommended !== "none" : false;

  const authWarnings: string[] = auth ? [] : [];
  if (auth) {
    if (!session && !auth.ssh.reachable && !auth.httpsReady)
      authWarnings.push(t("settings.auth.noSocket"));
    if (!session && auth.ssh.reachable && auth.ssh.identities === 0 && auth.recommended !== "https")
      authWarnings.push(t("settings.auth.noIdentities"));
    if (session && session.rates.core.limit > 0 && session.rates.core.remaining < 100)
      authWarnings.push(t("settings.auth.quotaLow"));
  }

  const copyDiagnostics = async () => {
    if (!diagnostics) return;
    const identityLine = identity
      ? `${identity.effectiveName || "—"} <${identity.effectiveEmail || "—"}> (global: ${identity.globalName || "—"} <${identity.globalEmail || "—"}>)`
      : "—";
    const text = [
      `Gitwright ${diagnostics.app}`,
      `git: ${diagnostics.git}`,
      `identity: ${identityLine}`,
      `package manager: ${diagnostics.packageManager || "unknown"}`,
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

  const meta: Record<string, { title: string; desc: string }> = {
    appearance: {
      title: t("settings.tab.appearance"),
      desc: t("settings.appearanceDesc"),
    },
    model: { title: t("settings.tab.model"), desc: t("settings.desc") },
    auth: { title: t("settings.tab.auth"), desc: t("settings.authDesc") },
    about: { title: t("settings.tab.about"), desc: t("settings.aboutDesc") },
    audit: { title: t("settings.tab.audit"), desc: t("settings.auditNote") },
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="w-[min(94vw,980px)] max-w-none p-0">
        <Tabs
          value={tab}
          onValueChange={setTab}
          orientation="vertical"
          dir={lang === "ar" ? "rtl" : "ltr"}
          className="flex h-[min(86vh,760px)]"
        >
          <TabsList className="flex h-auto w-56 shrink-0 flex-col items-stretch justify-start gap-0.5 rounded-none border-e border-border bg-panel/60 p-3">
            <div className="flex items-center gap-2 px-1 pb-3">
              <div className="grid size-6 place-items-center rounded-md bg-primary/15 ring-1 ring-primary/30">
                <PlugZap className="size-3.5 text-primary" />
              </div>
              <span className="text-[12.5px] font-semibold tracking-tight">Gitwright</span>
            </div>

            <NavItem
              value="appearance"
              icon={<Palette className="size-3.5" />}
              label={t("settings.tab.appearance")}
            />
            <NavItem
              value="model"
              icon={<PlugZap className="size-3.5" />}
              label={t("settings.tab.model")}
            />
            <NavItem
              value="auth"
              icon={<ShieldCheck className="size-3.5" />}
              label={t("settings.tab.auth")}
            />
            <NavItem
              value="about"
              icon={<Info className="size-3.5" />}
              label={t("settings.tab.about")}
            />
            <NavItem
              value="audit"
              icon={<ScrollText className="size-3.5" />}
              label={t("settings.tab.audit")}
            />

            <div className="mt-auto px-1 pt-3">
              <p className="font-mono text-[10px] text-muted-foreground/50">
                v{diagnostics?.app ?? "0.1.0"}
              </p>
            </div>
          </TabsList>

          <div className="flex min-w-0 flex-1 flex-col">
            <header className="border-b border-border px-6 pb-3 pt-4 pe-12">
              <DialogTitle className="text-[13.5px] font-semibold">
                {meta[tab]?.title ?? t("settings.title")}
              </DialogTitle>
              <DialogDescription className="mt-0.5 text-[11px] leading-relaxed">
                {meta[tab]?.desc ?? ""}
              </DialogDescription>
            </header>

            <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5 [scrollbar-gutter:stable]">
              {tab === "appearance" ? (
                <div className="grid grid-cols-2 gap-x-6 gap-y-5">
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
                          <label
                            className="relative size-7 shrink-0 cursor-pointer overflow-hidden rounded-md border border-border ring-offset-2 ring-offset-card transition-shadow hover:ring-1 hover:ring-foreground/30"
                            style={{
                              background: normalizeHex(appearance.customAccent) ?? "#7c5cf2",
                            }}
                            title={t("settings.pickColor")}
                          >
                            <input
                              type="color"
                              value={normalizeHex(appearance.customAccent) ?? "#7c5cf2"}
                              onChange={(e) => updateAppearance({ customAccent: e.target.value })}
                              className="absolute inset-0 size-full cursor-pointer opacity-0"
                              aria-label={t("settings.pickColor")}
                            />
                          </label>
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

                  <Section title={t("settings.fonts")} className="col-span-2">
                    <div className="grid grid-cols-2 gap-3">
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

                  {onRunSetup ? (
                    <Button
                      variant="outline"
                      className="col-span-2 w-full justify-start gap-2"
                      onClick={onRunSetup}
                    >
                      <Sparkles className="size-3.5" />
                      {t("settings.runSetup")}
                    </Button>
                  ) : null}

                  <div className="col-span-2">
                    {confirmReset ? (
                      <div className="rounded-md border border-destructive/30 bg-destructive/10 px-3 py-2">
                        <p className="text-[11px] leading-relaxed text-destructive">
                          {t("settings.resetUiBody")}
                        </p>
                        <div className="mt-2 flex justify-end gap-1.5">
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => setConfirmReset(false)}
                          >
                            {t("common.cancel")}
                          </Button>
                          <Button
                            size="sm"
                            variant="destructive"
                            onClick={() => {
                              toast("success", t("settings.resetDone"));
                              resetUiPreferences();
                              setConfirmReset(false);
                            }}
                          >
                            {t("settings.resetUiConfirm")}
                          </Button>
                        </div>
                      </div>
                    ) : (
                      <Button
                        variant="outline"
                        className="w-full justify-start gap-2"
                        onClick={() => setConfirmReset(true)}
                      >
                        <RotateCcw className="size-3.5" />
                        {t("settings.resetUi")}
                      </Button>
                    )}
                  </div>


                  <p className="col-span-2 text-[10.5px] leading-relaxed text-muted-foreground/70">
                    {t("settings.appearanceNote")}
                  </p>
                </div>
              ) : null}

              {tab === "model" ? (
                <div className="grid gap-4">
                  <Field
                    label={t("settings.provider")}
                    hint={
                      providerPreset?.local
                        ? t("settings.providerLocal")
                        : providerPreset?.opencode
                          ? t("settings.providerOpenCode")
                          : providerPreset?.compatibility
                            ? t("settings.providerCompatibility")
                            : t("settings.providerHint")
                    }
                  >
                    <Select value={provider} onValueChange={chooseProvider}>
                      <SelectTrigger>
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        {AI_PROVIDER_PRESETS.map((entry) => (
                          <SelectItem key={entry.id} value={entry.id}>
                            {entry.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </Field>

                  <Field label={t("settings.baseUrl")} hint={t("settings.baseUrlHint")}>
                    <Input
                      value={baseUrl}
                      onChange={(e) => updateBaseUrl(e.target.value)}
                      placeholder="https://…/v1"
                      spellCheck={false}
                      className="font-mono text-[12px]"
                    />
                  </Field>

                  <Field
                    label={t("settings.apiKey")}
                    hint={
                      localEndpoint
                        ? t("settings.apiKeyLocal")
                        : `${keyStorageLabel()} ${settings?.hasApiKey ? t("settings.key.keep") : ""}`.trim()
                    }
                  >
                    <div className="relative">
                      <KeyRound className="pointer-events-none absolute start-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground/60" />
                      <Input
                        type="password"
                        value={apiKey}
                        onChange={(e) => setApiKey(e.target.value)}
                        placeholder={
                          settings?.hasApiKey
                            ? "•••••••••••• (unchanged)"
                            : localEndpoint
                              ? t("settings.apiKeyOptional")
                              : "sk-…"
                        }
                        autoComplete="off"
                        className="ps-8 font-mono text-[12px]"
                      />
                    </div>
                  </Field>

                  <Field label={t("settings.model")} hint={t("settings.modelHint")}>
                    {models.length > 0 ? (
                      <>
                        <div className="flex gap-1.5">
                          <Select
                            value={customModel || !modelInList ? "__custom__" : model}
                            onValueChange={(value) => {
                              if (value === "__custom__") {
                                setCustomModel(true);
                              } else {
                                setCustomModel(false);
                                setModel(value);
                              }
                            }}
                          >
                            <SelectTrigger className="flex-1 text-[12px]" title={model}>
                              <SelectValue placeholder={t("settings.chooseModel")} />
                            </SelectTrigger>
                            <SelectContent className="max-h-72">
                              {models.map((entry) => (
                                <SelectItem
                                  key={entry.id}
                                  value={entry.id}
                                  title={entry.id}
                                >
                                  <span className="flex min-w-0 flex-col">
                                    <span className="truncate">{entry.name}</span>
                                    {entry.name !== entry.id ? (
                                      <span className="truncate font-mono text-[10px] text-muted-foreground">
                                        {entry.id}
                                      </span>
                                    ) : null}
                                  </span>
                                </SelectItem>
                              ))}
                              <SelectItem value="__custom__">
                                {t("settings.customModel")}
                              </SelectItem>
                            </SelectContent>
                          </Select>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            className="h-8 shrink-0 gap-1.5"
                            onClick={() => void loadModels()}
                            disabled={modelsLoading || !baseUrl.trim()}
                            title={t("settings.loadModelsHint")}
                          >
                            {modelsLoading ? (
                              <Loader2 className="size-3.5 animate-spin" />
                            ) : (
                              <RefreshCw className="size-3.5" />
                            )}
                            {t("settings.loadModels")}
                          </Button>
                        </div>
                        {customModel || !modelInList ? (
                          <Input
                            value={model}
                            onChange={(e) => setModel(e.target.value)}
                            placeholder={
                              providerPreset?.modelPlaceholder ?? "provider/model-name"
                            }
                            spellCheck={false}
                            className="mt-1.5 font-mono text-[12px]"
                          />
                        ) : null}
                      </>
                    ) : (
                      <div className="flex gap-1.5">
                        <Input
                          value={model}
                          onChange={(e) => setModel(e.target.value)}
                          placeholder={
                            providerPreset?.modelPlaceholder ?? "provider/model-name"
                          }
                          spellCheck={false}
                          className="flex-1 font-mono text-[12px]"
                        />
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          className="h-8 shrink-0 gap-1.5"
                          onClick={() => void loadModels()}
                          disabled={modelsLoading || !baseUrl.trim()}
                          title={t("settings.loadModelsHint")}
                        >
                          {modelsLoading ? (
                            <Loader2 className="size-3.5 animate-spin" />
                          ) : (
                            <RefreshCw className="size-3.5" />
                          )}
                          {t("settings.loadModels")}
                        </Button>
                      </div>
                    )}
                  </Field>

                  <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-3 py-2">
                    <div className="pe-3">
                      <p className="text-[12px] font-medium">{t("settings.protect")}</p>
                      <p className="text-[10.5px] text-muted-foreground">
                        {t("settings.protectHint")}
                      </p>
                    </div>
                    <Switch checked={protectMain} onCheckedChange={setProtectMain} />
                  </div>

                  <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-3 py-2">
                    <div className="pe-3">
                      <p className="text-[12px] font-medium">
                        {t("settings.agentHistory")}
                      </p>
                      <p className="text-[10.5px] text-muted-foreground">
                        {t("settings.agentHistoryHint")}
                      </p>
                    </div>
                    <Switch
                      checked={saveAgentHistory}
                      onCheckedChange={setSaveAgentHistory}
                    />
                  </div>

                  <div className="flex items-center justify-between rounded-md border border-border bg-card/40 px-3 py-2">
                    <div className="pe-3">
                      <p className="text-[12px] font-medium">
                        {t("settings.agentGithubContext")}
                      </p>
                      <p className="text-[10.5px] leading-relaxed text-muted-foreground">
                        {t("settings.agentGithubContextHint")}
                      </p>
                    </div>
                    <Switch
                      checked={agentGithubContext}
                      onCheckedChange={setAgentGithubContext}
                    />
                  </div>

                  <div className="rounded-md border border-destructive/25 bg-destructive/[0.04] px-3 py-2">
                    <div className="flex items-center justify-between gap-3">
                      <div className="pe-3">
                        <p className="text-[12px] font-medium">
                          {t("settings.agentHistoryClear")}
                        </p>
                        <p className="text-[10.5px] leading-relaxed text-muted-foreground">
                          {t("settings.agentHistoryClearHint")}
                        </p>
                      </div>
                      {confirmClearHistory ? (
                        <div className="flex shrink-0 items-center gap-1">
                          <Button
                            variant="destructive"
                            size="sm"
                            className="h-7 px-2 text-[10px]"
                            disabled={clearingHistory}
                            onClick={() => void clearAllAgentHistory()}
                          >
                            {clearingHistory ? (
                              <Loader2 className="size-3 animate-spin" />
                            ) : (
                              t("settings.agentHistoryClearConfirm")
                            )}
                          </Button>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-7 px-2 text-[10px]"
                            disabled={clearingHistory}
                            onClick={() => setConfirmClearHistory(false)}
                          >
                            {t("common.cancel")}
                          </Button>
                        </div>
                      ) : (
                        <Button
                          variant="outline"
                          size="sm"
                          className="h-7 shrink-0 px-2 text-[10px]"
                          onClick={() => setConfirmClearHistory(true)}
                        >
                          {t("settings.agentHistoryClear")}
                        </Button>
                      )}
                    </div>
                  </div>

                  <div className="flex items-start gap-2 rounded-md border border-border/70 bg-background/40 px-3 py-2 text-[10.5px] leading-relaxed text-muted-foreground">
                    <Lock className="mt-0.5 size-3 shrink-0" />
                    {t("settings.privacy")}
                  </div>
                </div>
              ) : null}

              {tab === "auth" ? (
                <div className="space-y-4">
                  <div className="rounded-md border border-border bg-card/40 px-3 py-2">
                    <div className="flex items-center gap-2">
                      <UserRound className="size-3.5 shrink-0 text-muted-foreground" />
                      <span className="text-[11.5px] font-medium">{t("identity.title")}</span>
                      <span
                        dir="ltr"
                        className="ms-auto min-w-0 truncate font-mono text-[10px] text-muted-foreground"
                      >
                        {identity === null
                          ? "…"
                          : identity.effectiveName
                            ? `${identity.effectiveName} <${identity.effectiveEmail}>`
                            : t("identity.none")}
                      </span>
                      <Button
                        variant="outline"
                        size="sm"
                        className="h-6 shrink-0 px-2 text-[10.5px]"
                        onClick={onConfigureIdentity}
                      >
                        {t("identity.open")}
                      </Button>
                    </div>
                    <p className="mt-1 text-[10px] leading-relaxed text-muted-foreground/80">
                      {t("identity.desc")}
                    </p>
                  </div>

                  <Section title={t("settings.hosts.title")} hint={t("settings.hosts.hint")}>
                    {!repoRoot ? (
                      <p className="mb-1.5 text-[10.5px] text-muted-foreground">
                        {t("settings.hosts.noRepo")}
                      </p>
                    ) : hostsLoading ? (
                      <div className="mb-1.5 flex h-8 items-center justify-center">
                        <Loader2 className="size-3.5 animate-spin text-muted-foreground" />
                      </div>
                    ) : null}
                    <div className="space-y-1.5">
                      {displayHosts.map((host) => (
                          <div
                            key={`${host.remote}:${host.url}`}
                            className="rounded-md border border-border/70 bg-background/40 px-2.5 py-1.5"
                          >
                            <div className="flex items-center gap-1.5">
                              <span className="font-mono text-[10.5px] text-foreground/85">
                                {host.remote}
                              </span>
                              <span className="rounded bg-primary/10 px-1.5 py-0.5 text-[9.5px] text-primary">
                                GitHub
                              </span>
                              <span
                                className={cn(
                                  "rounded px-1.5 py-0.5 text-[9.5px] font-medium",
                                  host.hasToken
                                    ? "bg-success/10 text-success"
                                    : "bg-muted text-muted-foreground",
                                )}
                              >
                                {host.hasToken
                                  ? t("settings.hosts.statusConnected")
                                  : t("settings.hosts.statusNotConnected")}
                              </span>
                              <span
                                dir="ltr"
                                className="ms-auto min-w-0 truncate font-mono text-[10px] text-muted-foreground"
                              >
                                {host.host}
                              </span>
                            </div>
                            {host.owner && host.repo ? (
                              <p
                                dir="ltr"
                                title={`${host.owner}/${host.repo}`}
                                className="mt-0.5 truncate font-mono text-[9.5px] text-muted-foreground/70"
                              >
                                {host.owner}/{host.repo}
                              </p>
                            ) : null}
                            <p
                              dir="ltr"
                              title={host.url}
                              className="mt-0.5 truncate font-mono text-[9.5px] text-muted-foreground/50"
                            >
                              {host.url}
                            </p>

                            {loginHost === host.host ? (
                              <GitHubLoginPanel
                                onDone={(account) => {
                                  setLoginHost(null);
                                  loadHosts(true);
                                  notifyGithubAuthChanged();
                                  toast(
                                    "success",
                                    t("settings.hosts.connectedAs", {
                                      login: account.login,
                                    }),
                                  );
                                }}
                                onCancel={() => setLoginHost(null)}
                              />
                            ) : tokenHost === host.host ? (
                              <div className="mt-1.5 space-y-1">
                                <div className="flex gap-1.5">
                                  <Input
                                    type="password"
                                    dir="ltr"
                                    autoComplete="off"
                                    spellCheck={false}
                                    value={tokenValue}
                                    onChange={(event) => setTokenValue(event.target.value)}
                                    placeholder="ghp_…"
                                    className="h-7 flex-1 font-mono text-[10.5px]"
                                  />
                                  <Button
                                    size="sm"
                                    className="h-7 px-2 text-[10px]"
                                    disabled={!tokenValue.trim() || tokenSaving}
                                    onClick={() => void saveHostToken(host)}
                                  >
                                    {tokenSaving ? (
                                      <Loader2 className="size-3 animate-spin" />
                                    ) : (
                                      t("common.save")
                                    )}
                                  </Button>
                                  <Button
                                    variant="ghost"
                                    size="sm"
                                    className="h-7 px-2 text-[10px]"
                                    onClick={() => {
                                      setTokenHost(null);
                                      setTokenValue("");
                                    }}
                                  >
                                    {t("common.cancel")}
                                  </Button>
                                </div>
                                <div className="flex flex-wrap items-center gap-1.5">
                                  <p className="text-[9.5px] leading-relaxed text-muted-foreground/70">
                                    {t("settings.hosts.tokenNote")}
                                  </p>
                                  <Button
                                    variant="ghost"
                                    size="sm"
                                    className="ms-auto h-5 gap-1 px-1 text-[9.5px]"
                                    onClick={() =>
                                      void openUrl(
                                        "https://github.com/settings/tokens/new?scopes=repo&description=Gitwright",
                                      )
                                    }
                                  >
                                    <ExternalLink className="size-2.5" />
                                    {t("settings.hosts.createToken")}
                                  </Button>
                                </div>
                              </div>
                            ) : (
                              <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                                {host.hasToken ? (
                                  <>
                                    <CheckCircle2 className="size-3 shrink-0 text-success" />
                                    <span className="text-[9.5px] text-success">
                                      {t("settings.hosts.connected", {
                                        storage: host.tokenStorage,
                                      })}
                                    </span>
                                    <Button
                                      variant="ghost"
                                      size="sm"
                                      className="ms-auto h-5 px-1 text-[9.5px]"
                                      onClick={() => void verifyHostToken(host)}
                                    >
                                      {t("settings.hosts.verify")}
                                    </Button>
                                    <Button
                                      variant="ghost"
                                      size="sm"
                                      className="h-5 px-1 text-[9.5px]"
                                      onClick={() => void clearHostToken(host)}
                                    >
                                      {t("settings.hosts.signOut")}
                                    </Button>
                                  </>
                                ) : (
                                  <>
                                    {loginAvailable ? (
                                      <Button
                                        size="sm"
                                        className="h-5 px-1.5 text-[9.5px]"
                                        onClick={() => setLoginHost(host.host)}
                                      >
                                        {t("settings.github.signIn")}
                                      </Button>
                                    ) : null}
                                    <Button
                                      variant="outline"
                                      size="sm"
                                      className="h-5 px-1.5 text-[9.5px]"
                                      onClick={() => {
                                        setTokenHost(host.host);
                                        setTokenValue("");
                                      }}
                                    >
                                      {t("settings.hosts.addToken")}
                                    </Button>
                                  </>
                                )}
                              </div>
                            )}
                          </div>
                      ))}
                    </div>
                  </Section>

                  {authLoading && !auth ? (
                    <div className="flex h-40 items-center justify-center">
                      <Loader2 className="size-4 animate-spin text-muted-foreground" />
                    </div>
                  ) : !auth ? (
                    <p className="text-[11px] text-muted-foreground">{t("common.loading")}</p>
                  ) : (
                    <>
                      <div
                        className={cn(
                          "flex items-start gap-2 rounded-md border px-3 py-2",
                          connected
                            ? "border-success/40 bg-success/10"
                            : fallbackReady
                              ? "border-border/70 bg-background/40"
                              : "border-warning/40 bg-warning/10",
                        )}
                      >
                        {connected ? (
                          <CheckCircle2 className="mt-0.5 size-3.5 shrink-0 text-success" />
                        ) : fallbackReady ? (
                          <Info className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
                        ) : (
                          <XCircle className="mt-0.5 size-3.5 shrink-0 text-warning" />
                        )}
                        <p
                          className={cn(
                            "text-[11.5px] leading-relaxed",
                            connected || !fallbackReady
                              ? "text-foreground/90"
                              : "text-muted-foreground",
                          )}
                        >
                          {connected
                            ? t("settings.auth.okToken", { login: session?.login ?? "" })
                            : fallbackReady
                              ? t("settings.auth.notConnectedInfo")
                              : t("settings.auth.noAuth")}
                        </p>
                      </div>

                      {authWarnings.length > 0 ? (
                        <ul className="space-y-1 rounded-md border border-border/70 bg-background/40 px-3 py-2">
                          {authWarnings.map((warning) => (
                            <li
                              key={warning}
                              className="flex items-start gap-1.5 text-[10.5px] leading-relaxed text-warning"
                            >
                              <AlertTriangle className="mt-0.5 size-3 shrink-0" />
                              <span>{warning}</span>
                            </li>
                          ))}
                        </ul>
                      ) : null}

                      <div className="rounded-md border border-border bg-background/40">
                        {authGroups.map((group, index) => (
                          <div
                            key={group.title}
                            className={cn("px-3 py-2", index > 0 && "border-t border-border/60")}
                          >
                            <p className="mb-1 text-[9px] font-medium tracking-[0.08em] text-muted-foreground/60 uppercase">
                              {group.title}
                            </p>
                            <div
                              className={cn(
                                "grid gap-x-6 gap-y-1",
                                group.columns === 2 ? "grid-cols-2" : "grid-cols-1",
                              )}
                            >
                              {group.rows.map(([label, value, title, warn]) => (
                                <div
                                  key={label}
                                  className="flex items-baseline gap-2 text-[10.5px]"
                                >
                                  <span className="w-28 shrink-0 text-muted-foreground">
                                    {label}
                                  </span>
                                  <span
                                    dir="auto"
                                    title={title ?? value}
                                    className={cn(
                                      "truncate text-start font-mono",
                                      warn ? "text-warning" : "text-foreground/80",
                                    )}
                                  >
                                    {value}
                                  </span>
                                </div>
                              ))}
                            </div>
                          </div>
                        ))}
                      </div>

                      <div className="flex justify-end">
                        <Button
                          variant="ghost"
                          size="sm"
                          className="gap-1.5"
                          onClick={() => {
                            loadAuth();
                            loadHosts(true);
                            notifyGithubAuthChanged();
                          }}
                          disabled={authLoading}
                        >
                          <RefreshCw
                            className={cn("size-3.5", authLoading && "animate-spin")}
                          />
                          {t("common.refresh")}
                        </Button>
                      </div>


                      <Section title={t("settings.auth.test")} hint={t("settings.auth.testHint")}>
                        <div className="flex gap-1.5">
                          <Input
                            value={testUrl}
                            onChange={(e) => setTestUrl(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") void runAuthTest();
                            }}
                            dir="ltr"
                            spellCheck={false}
                            placeholder="https://github.com/owner/repo.git"
                            className="h-8 flex-1 font-mono text-[11px]"
                          />
                          <Button
                            size="sm"
                            onClick={runAuthTest}
                            disabled={authTesting}
                            className="gap-1.5"
                          >
                            {authTesting ? (
                              <Loader2 className="size-3.5 animate-spin" />
                            ) : (
                              <Wifi className="size-3.5" />
                            )}
                            {authTesting ? t("settings.auth.testing") : t("settings.auth.test")}
                          </Button>
                        </div>
                        {testResult ? (
                          <div
                            className={cn(
                              "mt-1 rounded-md border px-2.5 py-1.5",
                              testResult.ok
                                ? "border-success/30 bg-success/10"
                                : "border-destructive/30 bg-destructive/10",
                            )}
                          >
                            <p
                              className={cn(
                                "flex items-center gap-1.5 text-[10.5px] font-medium",
                                testResult.ok ? "text-success" : "text-destructive",
                              )}
                            >
                              {testResult.ok ? (
                                <CheckCircle2 className="size-3" />
                              ) : (
                                <XCircle className="size-3" />
                              )}
                              {testResult.ok
                                ? t("settings.auth.testOk", { count: testResult.branchCount })
                                : t("settings.auth.testFailed")}
                            </p>
                            {testResult.detail ? (
                              <p
                                dir="ltr"
                                className="mt-0.5 max-h-24 overflow-y-auto whitespace-pre-wrap break-words font-mono text-[9.5px] leading-relaxed text-muted-foreground"
                              >
                                {testResult.detail}
                              </p>
                            ) : null}
                          </div>
                        ) : null}
                      </Section>

                      <p className="text-[10px] leading-relaxed text-muted-foreground/60">
                        {t("settings.auth.note")}
                      </p>
                    </>
                  )}
                </div>
              ) : null}

              {tab === "about" ? (
                <div className="space-y-5">
                  <div className="flex items-start gap-3">
                    <div className="grid size-11 shrink-0 place-items-center rounded-lg bg-primary/15 ring-1 ring-primary/25">
                      <PlugZap className="size-5 text-primary" />
                    </div>
                    <div className="min-w-0">
                      <p className="text-[14px] font-semibold">
                        Gitwright{" "}
                        <span className="font-mono text-[11px] font-normal text-muted-foreground">
                          v{diagnostics?.app ?? "0.1.0"}
                        </span>
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        {t("settings.about.tagline")}
                      </p>
                      <p className="mt-1 text-[10.5px] text-muted-foreground/80">
                        {t("settings.about.author")}: Mouhssine Ech-Chaair (ChaairSoft)
                      </p>
                    </div>
                  </div>

                  <div className="flex flex-wrap gap-1.5">
                    <Button
                      variant="outline"
                      size="sm"
                      className="gap-1.5"
                      onClick={() =>
                        void openUrl("https://github.com/chaairsoft/gitwright")
                      }
                    >
                      <Code2 className="size-3.5" />
                      {t("settings.about.repository")}
                    </Button>
                    <Button
                      variant="outline"
                      size="sm"
                      className="gap-1.5"
                      onClick={() =>
                        void openUrl("https://github.com/chaairsoft/gitwright/blob/main/LICENSE")
                      }
                    >
                      <Scale className="size-3.5" />
                      {t("settings.about.license")}
                    </Button>
                  </div>

                  <Section
                    title={t("settings.diagnostics")}
                    hint={
                      diagnostics
                        ? `Gitwright ${diagnostics.app} · ${diagnostics.os}/${diagnostics.arch}`
                        : undefined
                    }
                  >
                    <p className="text-[10.5px] leading-relaxed text-muted-foreground/80">
                      {t("settings.diagnosticsHint")}
                    </p>
                    <div className="flex flex-wrap gap-1.5">
                      <Button
                        variant="outline"
                        size="sm"
                        className="gap-1.5"
                        onClick={() => setTab("auth")}
                      >
                        <ShieldCheck className="size-3.5" />
                        {t("settings.tab.auth")}
                      </Button>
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
                    </div>
                  </Section>

                  <Section title={t("settings.update.title")} hint={t("settings.update.note")}>
                    <div className="space-y-2.5">
                      {(updatePhase === "available" || updatePhase === "ready") && updateVersion ? (
                        <div className="rounded-md border border-primary/30 bg-primary/10 px-3 py-2">
                          <p className="text-[11px] font-medium text-foreground">
                            {t("settings.update.available", { version: updateVersion })}
                          </p>
                          <Button size="sm" className="mt-2 gap-1.5" onClick={openUpdate}>
                            <Download className="size-3.5" />
                            {t("settings.update.install")}
                          </Button>
                        </div>
                      ) : (
                        <Button
                          variant="outline"
                          size="sm"
                          className="gap-1.5"
                          onClick={() => void checkUpdates(true)}
                          disabled={updatePhase === "checking"}
                        >
                          <RefreshCw
                            className={cn(
                              "size-3.5",
                              updatePhase === "checking" && "animate-spin",
                            )}
                          />
                          {updatePhase === "checking"
                            ? t("settings.update.checking")
                            : t("settings.update.check")}
                        </Button>
                      )}

                      <label className="flex items-center justify-between rounded-md border border-border bg-card/40 px-2.5 py-2">
                        <span className="min-w-0 pe-3">
                          <span className="block text-[11.5px]">
                            {t("settings.update.auto")}
                          </span>
                          <span className="block text-[10px] text-muted-foreground">
                            {t("settings.update.autoHint")}
                          </span>
                        </span>
                        <Switch
                          checked={updateMode === "auto"}
                          onCheckedChange={(value) =>
                            setUpdateMode(value ? "auto" : "off")
                          }
                        />
                      </label>

                      <p className="text-[10px] text-muted-foreground">
                        {lastUpdateCheck
                          ? t("settings.update.lastCheck", {
                              when: timeAgo(
                                Math.floor(lastUpdateCheck / 1000),
                                locale,
                              ),
                            })
                          : t("settings.update.neverChecked")}
                      </p>
                      {import.meta.env.DEV ? (
                        <p className="text-[10px] text-warning">
                          {t("settings.update.dev")}
                        </p>
                      ) : null}
                    </div>
                  </Section>

                  <p className="text-[10px] leading-relaxed text-muted-foreground/60">
                    {t("settings.about.stack")}
                  </p>
                </div>
              ) : null}

              {tab === "audit" ? (
                <div className="space-y-2">
                  <div className="h-[360px] overflow-y-auto rounded-md border border-border bg-background/40 px-2">
                    {auditsLoading ? (
                      <div className="flex h-full items-center justify-center">
                        <Loader2 className="size-4 animate-spin text-muted-foreground" />
                      </div>
                    ) : audits.length === 0 ? (
                      <div className="flex h-full items-center justify-center px-8 text-center text-[11px] text-muted-foreground">
                        {t("settings.auditEmpty")}
                      </div>
                    ) : (
                      audits.map((entry, i) => <AuditRow key={i} entry={entry} />)
                    )}
                  </div>
                  <p className="text-[10px] leading-relaxed text-muted-foreground/60">
                    {t("settings.auditNote")}
                  </p>
                </div>
              ) : null}
            </div>

            <DialogFooter className="mt-0 border-t border-border px-6 py-3">
              {tab === "model" ? (
                <>
                  <Button
                    variant="ghost"
                    onClick={test}
                    disabled={testing}
                    className="me-auto gap-1.5"
                  >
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
          </div>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}

export const SettingsDialog = memo(SettingsDialogBase);
