import { create } from "zustand";

export type Theme = "light" | "dark" | "system";
export type ResolvedTheme = "light" | "dark";
export type Lang = "en" | "ar";

const THEME_KEY = "myworkflow.theme";
const LANG_KEY = "myworkflow.lang";

/** Kept in sync with --background in index.css. */
const BACKGROUND: Record<ResolvedTheme, string> = {
  light: "#ffffff",
  dark: "#09090b",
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

interface PrefsState {
  theme: Theme;
  resolved: ResolvedTheme;
  lang: Lang;
  setTheme: (theme: Theme) => void;
  setLang: (lang: Lang) => void;
}

export const usePrefs = create<PrefsState>((set) => ({
  theme: "dark",
  resolved: "dark",
  lang: "en",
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
    set({ lang });
  },
}));

/** Applies stored preferences before the first render. */
export function initPrefs() {
  let theme: Theme = "dark";
  let lang: Lang = "en";
  try {
    const storedTheme = localStorage.getItem(THEME_KEY);
    if (storedTheme === "light" || storedTheme === "dark" || storedTheme === "system") {
      theme = storedTheme;
    }
    const storedLang = localStorage.getItem(LANG_KEY);
    if (storedLang === "en" || storedLang === "ar") lang = storedLang;
  } catch {
    /* first run */
  }

  const resolved = resolveTheme(theme);
  paint(resolved);
  applyLang(lang);
  usePrefs.setState({ theme, lang, resolved });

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
