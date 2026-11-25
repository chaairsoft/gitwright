import { create } from "zustand";
import { ARABIC_FONTS, LATIN_FONTS, MONO_FONTS, findFont } from "./fonts";
import { hslTriplet, primaryForeground } from "./color";
import { ACCENTS, NEUTRALS, type AccentId, type NeutralId } from "./palettes";

export type Theme = "light" | "dark" | "system";
export type ResolvedTheme = "light" | "dark";
export type Lang = "en" | "ar";
export type Numerals = "latin" | "arabic";
export type DiffLayout = "unified" | "split";

const PREFIX = "gitwright.";
const LEGACY_PREFIX = "myworkflow.";
const THEME_KEY = `${PREFIX}theme`;
const LANG_KEY = `${PREFIX}lang`;
const APPEARANCE_KEY = `${PREFIX}appearance.v1`;
const LAYOUT_KEY = `${PREFIX}difflayout.v1`;
const LAYOUTS_KEY = `${PREFIX}layouts.v1`;
const LEGACY_PANELS_KEY = `${LEGACY_PREFIX}panels.v1`;

const KEY_MIGRATIONS: [string, string][] = [
  [`${LEGACY_PREFIX}theme`, THEME_KEY],
  [`${LEGACY_PREFIX}lang`, LANG_KEY],
  [`${LEGACY_PREFIX}appearance.v1`, APPEARANCE_KEY],
  [`${LEGACY_PREFIX}difflayout.v1`, LAYOUT_KEY],
  [`${LEGACY_PREFIX}layouts.v1`, LAYOUTS_KEY],
  [`${LEGACY_PREFIX}panels.v1`, LEGACY_PANELS_KEY],
];

/** Copies preferences from the pre-rename keys once. */
function migrateLegacyPrefs() {
  try {
    for (const [oldKey, newKey] of KEY_MIGRATIONS) {
      const value = localStorage.getItem(oldKey);
      if (value !== null && localStorage.getItem(newKey) === null) {
        localStorage.setItem(newKey, value);
      }
    }
  } catch {
    /* private mode */
  }
}

/** Kept in sync with --background in index.css. */
const BACKGROUND: Record<ResolvedTheme, string> = {
  light: "#ffffff",
  dark: "#09090b",
};

export interface Appearance {
  accent: AccentId;
  customAccent: string;
  neutral: NeutralId;
  fontLatin: string;
  fontArabic: string;
  fontMono: string;
  numerals: Numerals;
  reduceMotion: boolean;
}

export const DEFAULT_APPEARANCE: Appearance = {
  accent: "violet",
  customAccent: "#7c5cf2",
  neutral: "zinc",
  fontLatin: "inter",
  fontArabic: "noto",
  fontMono: "jetbrains",
  numerals: "latin",
  reduceMotion: false,
};

/** Layout is stored per repository; this is the starting point. */
export interface LayoutSnapshot {
  sidebarCollapsed: boolean;
  sidebarWidth: number;
  diffPanelVisible: boolean;
  diffPanelWidth: number;
  wrapCode: boolean;
  composerHeight: number;
  commitFilesOpen: boolean;
  branchSectionOpen: boolean;
  stashSectionOpen: boolean;
}

export const DEFAULT_LAYOUT: LayoutSnapshot = {
  sidebarCollapsed: false,
  sidebarWidth: 240,
  diffPanelVisible: true,
  diffPanelWidth: 46,
  wrapCode: false,
  composerHeight: 96,
  commitFilesOpen: true,
  branchSectionOpen: true,
  stashSectionOpen: true,
};

function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, Math.round(value)));
}

function systemPrefersDark() {
  return (
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );
}

export function resolveTheme(theme: Theme): ResolvedTheme {
  if (theme === "system") return systemPrefersDark() ? "dark" : "light";
  return theme;
}

/**
 * Applies the palette in one synchronous step: class, color-scheme and the root
 * background. Painting the root colour here prevents the webview from showing
 * its own default background for a frame (the white flash on a theme swap).
 */
function paint(resolved: ResolvedTheme) {
  const root = document.documentElement;
  root.classList.toggle("dark", resolved === "dark");
  root.style.colorScheme = resolved;
  root.style.backgroundColor = BACKGROUND[resolved];
}

export function applyLang(lang: Lang) {
  const root = document.documentElement;
  root.lang = lang;
  root.dir = lang === "ar" ? "rtl" : "ltr";
}

function applyAccent(appearance: Appearance) {
  const root = document.documentElement;
  if (appearance.accent === "custom") {
    root.removeAttribute("data-accent");
    const triplet = hslTriplet(appearance.customAccent);
    if (triplet) {
      root.style.setProperty("--primary", triplet);
      root.style.setProperty("--ring", triplet);
      root.style.setProperty("--primary-foreground", primaryForeground(appearance.customAccent));
    }
    return;
  }
  root.style.removeProperty("--primary");
  root.style.removeProperty("--ring");
  root.style.removeProperty("--primary-foreground");
  root.setAttribute("data-accent", appearance.accent);
}

function applyNeutral(appearance: Appearance) {
  document.documentElement.setAttribute("data-neutral", appearance.neutral);
}

function applyFonts(appearance: Appearance, lang: Lang) {
  const root = document.documentElement;
  const latin = findFont(LATIN_FONTS, appearance.fontLatin).family;
  const arabic = findFont(ARABIC_FONTS, appearance.fontArabic).family;
  const mono = findFont(MONO_FONTS, appearance.fontMono).family;
  root.style.setProperty("--font-ui-primary", lang === "ar" ? arabic : latin);
  root.style.setProperty("--font-ui-mono", mono);
}

function applyMotion(appearance: Appearance) {
  const root = document.documentElement;
  if (appearance.reduceMotion) root.setAttribute("data-reduce-motion", "");
  else root.removeAttribute("data-reduce-motion");
}

function applyAll(appearance: Appearance, lang: Lang) {
  applyAccent(appearance);
  applyNeutral(appearance);
  applyFonts(appearance, lang);
  applyMotion(appearance);
}

function sanitizeAppearance(raw: unknown): Appearance {
  const value = (raw ?? {}) as Partial<Appearance>;
  const accentIds: string[] = [...ACCENTS.map((a) => a.id), "custom"];
  const neutralIds: string[] = NEUTRALS.map((n) => n.id);
  return {
    accent: accentIds.includes(value.accent as string)
      ? (value.accent as AccentId)
      : DEFAULT_APPEARANCE.accent,
    customAccent:
      typeof value.customAccent === "string" && value.customAccent.trim()
        ? value.customAccent
        : DEFAULT_APPEARANCE.customAccent,
    neutral: neutralIds.includes(value.neutral as string)
      ? (value.neutral as NeutralId)
      : DEFAULT_APPEARANCE.neutral,
    fontLatin: value.fontLatin ?? DEFAULT_APPEARANCE.fontLatin,
    fontArabic: value.fontArabic ?? DEFAULT_APPEARANCE.fontArabic,
    fontMono: value.fontMono ?? DEFAULT_APPEARANCE.fontMono,
    numerals: value.numerals === "arabic" ? "arabic" : "latin",
    reduceMotion: value.reduceMotion === true,
  };
}

function sanitizeLayout(raw: unknown): LayoutSnapshot {
  const value = (raw ?? {}) as Partial<LayoutSnapshot>;
  return {
    sidebarCollapsed: value.sidebarCollapsed === true,
    sidebarWidth: clamp(value.sidebarWidth ?? DEFAULT_LAYOUT.sidebarWidth, 200, 360),
    diffPanelVisible: value.diffPanelVisible !== false,
    diffPanelWidth: clamp(value.diffPanelWidth ?? DEFAULT_LAYOUT.diffPanelWidth, 28, 65),
    wrapCode: value.wrapCode === true,
    composerHeight: clamp(value.composerHeight ?? DEFAULT_LAYOUT.composerHeight, 72, 320),
    commitFilesOpen: value.commitFilesOpen !== false,
    branchSectionOpen: value.branchSectionOpen !== false,
    stashSectionOpen: value.stashSectionOpen !== false,
  };
}

// Per-repository layout map, loaded once at startup.
let layouts: Record<string, LayoutSnapshot> = {};
let repoKey = "__default";

function currentLayout(state: PrefsState): LayoutSnapshot {
  return {
    sidebarCollapsed: state.sidebarCollapsed,
    sidebarWidth: state.sidebarWidth,
    diffPanelVisible: state.diffPanelVisible,
    diffPanelWidth: state.diffPanelWidth,
    wrapCode: state.wrapCode,
    composerHeight: state.composerHeight,
    commitFilesOpen: state.commitFilesOpen,
    branchSectionOpen: state.branchSectionOpen,
    stashSectionOpen: state.stashSectionOpen,
  };
}

function saveLayouts(state: PrefsState) {
  layouts[repoKey] = currentLayout(state);
  try {
    localStorage.setItem(LAYOUTS_KEY, JSON.stringify(layouts));
  } catch {
    /* private mode */
  }
}

interface PrefsState {
  theme: Theme;
  resolved: ResolvedTheme;
  lang: Lang;
  appearance: Appearance;
  diffLayout: DiffLayout;

  sidebarCollapsed: boolean;
  sidebarWidth: number;
  diffPanelVisible: boolean;
  diffPanelWidth: number;
  wrapCode: boolean;
  composerHeight: number;
  commitFilesOpen: boolean;
  branchSectionOpen: boolean;
  stashSectionOpen: boolean;
  /** Session-only: full-screen diffs should not surprise you on restart. */
  diffFullscreen: boolean;

  setTheme: (theme: Theme) => void;
  setLang: (lang: Lang) => void;
  updateAppearance: (patch: Partial<Appearance>) => void;
  setDiffLayout: (layout: DiffLayout) => void;
  updateLayout: (patch: Partial<LayoutSnapshot>, persist?: boolean) => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  setDiffPanelVisible: (visible: boolean) => void;
  setDiffPanelWidth: (width: number, persist?: boolean) => void;
  setDiffFullscreen: (fullscreen: boolean) => void;
  applyLayoutForRepo: (root: string | null) => void;
}

export const usePrefs = create<PrefsState>((set, get) => ({
  theme: "dark",
  resolved: "dark",
  lang: "en",
  appearance: DEFAULT_APPEARANCE,
  diffLayout: "unified",
  ...DEFAULT_LAYOUT,
  diffFullscreen: false,

  setTheme: (theme) => {
    const resolved = resolveTheme(theme);
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      /* private mode */
    }
    paint(resolved);
    set({ theme, resolved });
  },

  setLang: (lang) => {
    try {
      localStorage.setItem(LANG_KEY, lang);
    } catch {
      /* private mode */
    }
    applyLang(lang);
    applyFonts(get().appearance, lang);
    set({ lang });
  },

  updateAppearance: (patch) => {
    const next = { ...get().appearance, ...patch };
    try {
      localStorage.setItem(APPEARANCE_KEY, JSON.stringify(next));
    } catch {
      /* private mode */
    }
    applyAll(next, get().lang);
    set({ appearance: next });
  },

  setDiffLayout: (diffLayout) => {
    try {
      localStorage.setItem(LAYOUT_KEY, diffLayout);
    } catch {
      /* private mode */
    }
    set({ diffLayout });
  },

  updateLayout: (patch, persist = true) => {
    set(patch);
    if (persist) saveLayouts(get());
  },

  setSidebarCollapsed: (sidebarCollapsed) => {
    set({ sidebarCollapsed });
    saveLayouts(get());
  },

  setDiffPanelVisible: (diffPanelVisible) => {
    set({ diffPanelVisible });
    saveLayouts(get());
  },

  setDiffPanelWidth: (diffPanelWidth, persist = true) => {
    set({ diffPanelWidth: clamp(diffPanelWidth, 28, 65) });
    if (persist) saveLayouts(get());
  },

  setDiffFullscreen: (diffFullscreen) => set({ diffFullscreen }),

  applyLayoutForRepo: (root) => {
    repoKey = root && root.length > 0 ? root : "__default";
    const layout = layouts[repoKey] ?? DEFAULT_LAYOUT;
    set({ ...sanitizeLayout(layout), diffFullscreen: false });
  },
}));

/** Applies stored preferences before the first render. */
export function initPrefs() {
  migrateLegacyPrefs();

  let theme: Theme = "dark";
  let lang: Lang = "en";
  let appearance = DEFAULT_APPEARANCE;
  let diffLayout: DiffLayout = "unified";
  let layout: LayoutSnapshot = DEFAULT_LAYOUT;

  try {
    const storedTheme = localStorage.getItem(THEME_KEY);
    if (storedTheme === "light" || storedTheme === "dark" || storedTheme === "system") {
      theme = storedTheme;
    }
    const storedLang = localStorage.getItem(LANG_KEY);
    if (storedLang === "en" || storedLang === "ar") lang = storedLang;

    const storedAppearance = localStorage.getItem(APPEARANCE_KEY);
    if (storedAppearance) appearance = sanitizeAppearance(JSON.parse(storedAppearance));

    const storedLayout = localStorage.getItem(LAYOUT_KEY);
    if (storedLayout === "split" || storedLayout === "unified") diffLayout = storedLayout;

    const storedLayouts = localStorage.getItem(LAYOUTS_KEY);
    if (storedLayouts) {
      layouts = JSON.parse(storedLayouts) as Record<string, LayoutSnapshot>;
    } else {
      // Migrate the previous single-layout key.
      const legacy = localStorage.getItem(LEGACY_PANELS_KEY);
      if (legacy) {
        const parsed = JSON.parse(legacy) as {
          sidebarCollapsed?: boolean;
          diffPanelVisible?: boolean;
          diffPanelWidth?: number;
        };
        layouts["__default"] = sanitizeLayout({
          sidebarCollapsed: parsed.sidebarCollapsed === true,
          diffPanelVisible: parsed.diffPanelVisible !== false,
          diffPanelWidth: parsed.diffPanelWidth,
        });
      }
    }
    layout = sanitizeLayout(layouts["__default"] ?? DEFAULT_LAYOUT);
  } catch {
    /* first run */
  }

  const resolved = resolveTheme(theme);
  paint(resolved);
  applyLang(lang);
  applyAll(appearance, lang);
  usePrefs.setState({
    theme,
    lang,
    resolved,
    appearance,
    diffLayout,
    ...layout,
  });

  if (typeof window !== "undefined") {
    window
      .matchMedia("(prefers-color-scheme: dark)")
      .addEventListener("change", () => {
        if (usePrefs.getState().theme !== "system") return;
        const next = resolveTheme("system");
        paint(next);
        usePrefs.setState({ resolved: next });
      });
  }
}

/**
 * Clears theme/language/palette/font/layout preferences and restores defaults.
 * The onboarding flag and the Rust-side settings are intentionally kept.
 */
export function resetUiPreferences() {
  try {
    const doomed: string[] = [];
    for (let index = 0; index < localStorage.length; index += 1) {
      const key = localStorage.key(index);
      if (
        key &&
        (key.startsWith(PREFIX) || key.startsWith(LEGACY_PREFIX)) &&
        !key.includes("onboarding")
      ) {
        doomed.push(key);
      }
    }
    for (const key of doomed) localStorage.removeItem(key);
  } catch {
    /* private mode */
  }

  layouts = {};
  repoKey = "__default";

  const resolved = resolveTheme("dark");
  paint(resolved);
  applyLang("en");
  applyAll(DEFAULT_APPEARANCE, "en");
  usePrefs.setState({
    theme: "dark",
    resolved,
    lang: "en",
    appearance: DEFAULT_APPEARANCE,
    diffLayout: "unified",
    ...DEFAULT_LAYOUT,
    diffFullscreen: false,
  });
}
