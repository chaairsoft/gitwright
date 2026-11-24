import { create } from "zustand";

export type Theme = "light" | "dark" | "system";
export type Lang = "en" | "ar";

const THEME_KEY = "myworkflow.theme";
const LANG_KEY = "myworkflow.lang";

function systemPrefersDark() {
  return (
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );
}

export function applyTheme(theme: Theme) {
  const dark = theme === "dark" || (theme === "system" && systemPrefersDark());
  const root = document.documentElement;
  root.classList.toggle("dark", dark);
  root.style.colorScheme = dark ? "dark" : "light";
}

export function applyLang(lang: Lang) {
  const root = document.documentElement;
  root.lang = lang;
  root.dir = lang === "ar" ? "rtl" : "ltr";
}

interface PrefsState {
  theme: Theme;
  lang: Lang;
  setTheme: (theme: Theme) => void;
  setLang: (lang: Lang) => void;
}

export const usePrefs = create<PrefsState>((set) => ({
  theme: "dark",
  lang: "en",
  setTheme: (theme) => {
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      /* private mode */
    }
    applyTheme(theme);
    set({ theme });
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

  applyTheme(theme);
  applyLang(lang);
  usePrefs.setState({ theme, lang });

  if (typeof window !== "undefined") {
    window
      .matchMedia("(prefers-color-scheme: dark)")
      .addEventListener("change", () => {
        if (usePrefs.getState().theme === "system") applyTheme("system");
      });
  }
}
