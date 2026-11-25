import { create } from "zustand";
import { ARABIC_FONTS, LATIN_FONTS, MONO_FONTS, findFont } from "./fonts";
import { hslTriplet, primaryForeground } from "./color";
import { ACCENTS, NEUTRALS, type AccentId, type NeutralId } from "./palettes";

export type Theme = "light" | "dark" | "system";
export type ResolvedTheme = "light" | "dark";
export type Lang = "en" | "ar";
export type Numerals = "latin" | "arabic";
export type DiffLayout = "unified" | "split";

const THEME_KEY = "myworkflow.theme";
const LANG_KEY = "myworkflow.lang";
const APPEARANCE_KEY = "myworkflow.appearance.v1";
const LAYOUT_KEY = "myworkflow.difflayout.v1";
const PANELS_KEY = "myworkflow.panels.v1";
const DEFAULT_PANEL_WIDTH = 46;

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

interface PrefsState {
  theme: Theme;
  resolved: ResolvedTheme;
  lang: Lang;
  appearance: Appearance;
  diffLayout: DiffLayout;
  sidebarCollapsed: boolean;
  diffPanelVisible: boolean;
  diffPanelWidth: number;
  setSidebarCollapsed: (collapsed: boolean) => void;
  setDiffPanelVisible: (visible: boolean) => void;
  setDiffPanelWidth: (width: number, persist?: boolean) => void;
  setTheme: (theme: Theme) => void;
  setLang: (lang: Lang) => void;
  updateAppearance: (patch: Partial<Appearance>) => void;
  setDiffLayout: (layout: DiffLayout) => void;
}

function persistPanels(state: Pick<PrefsState, "sidebarCollapsed" | "diffPanelVisible" | "diffPanelWidth">) {
  try {
    localStorage.setItem(
      PANELS_KEY,
      JSON.stringify({
        sidebarCollapsed: state.sidebarCollapsed,
        diffPanelVisible: state.diffPanelVisible,
        diffPanelWidth: state.diffPanelWidth,
      }),
    );
  } catch {
    /* private mode */
  }
}

export const usePrefs = create<PrefsState>((set, get) => ({
  theme: "dark",
  resolved: "dark",
  lang: "en",
  appearance: DEFAULT_APPEARANCE,
  diffLayout: "unified",
  sidebarCollapsed: false,
  diffPanelVisible: true,
  diffPanelWidth: DEFAULT_PANEL_WIDTH,

  setSidebarCollapsed: (sidebarCollapsed) => {
    persistPanels({ ...get(), sidebarCollapsed });
    set({ sidebarCollapsed });
  },

  setDiffPanelVisible: (diffPanelVisible) => {
    persistPanels({ ...get(), diffPanelVisible });
    set({ diffPanelVisible });
  },

  setDiffPanelWidth: (diffPanelWidth, persist = true) => {
    const width = Math.min(65, Math.max(28, Math.round(diffPanelWidth)));
    if (persist) persistPanels({ ...get(), diffPanelWidth: width });
    set({ diffPanelWidth: width });
  },

  setDiffLayout: (diffLayout) => {
    try {
      localStorage.setItem(LAYOUT_KEY, diffLayout);
    } catch {
      /* private mode */
    }
    set({ diffLayout });
  },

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
}));

/** Applies stored preferences before the first render. */
export function initPrefs() {
  let theme: Theme = "dark";
  let lang: Lang = "en";
  let appearance = DEFAULT_APPEARANCE;
  let diffLayout: DiffLayout = "unified";
  let sidebarCollapsed = false;
  let diffPanelVisible = true;
  let diffPanelWidth = DEFAULT_PANEL_WIDTH;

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

    const storedPanels = localStorage.getItem(PANELS_KEY);
    if (storedPanels) {
      const panels = JSON.parse(storedPanels) as {
        sidebarCollapsed?: boolean;
        diffPanelVisible?: boolean;
        diffPanelWidth?: number;
      };
      sidebarCollapsed = panels.sidebarCollapsed === true;
      diffPanelVisible = panels.diffPanelVisible !== false;
      if (typeof panels.diffPanelWidth === "number") {
        diffPanelWidth = Math.min(65, Math.max(28, Math.round(panels.diffPanelWidth)));
      }
    }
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
    sidebarCollapsed,
    diffPanelVisible,
    diffPanelWidth,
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
