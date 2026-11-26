import { usePrefs, type Lang } from "./prefs";
import enMessages from "../locales/en.json";
import arMessages from "../locales/ar.json";

/** BCP-47 tag for Intl. Arabic keeps its month/date names but always uses 1, 2, 3 digits. */
export function localeFor(lang: Lang) {
  return lang === "ar" ? "ar-u-nu-latn" : "en";
}

export type MessageKey = keyof typeof enMessages;

/**
 * Translations live in `src/locales/*.json`. The annotation below turns a
 * missing or extra Arabic key into a compile error, so the two files cannot
 * drift apart silently.
 */
const en: Record<MessageKey, string> = enMessages;
const ar: Record<MessageKey, string> = arMessages;

function interpolate(text: string, params?: Record<string, string | number>) {
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (_, key: string) =>
    params[key] !== undefined ? String(params[key]) : `{${key}}`,
  );
}

export function translate(
  lang: Lang,
  key: MessageKey,
  params?: Record<string, string | number>,
) {
  const dict = lang === "ar" ? ar : en;
  return interpolate(dict[key] ?? en[key] ?? key, params);
}

/** Usable outside React (the zustand store, helpers). */
export function tr(key: MessageKey, params?: Record<string, string | number>) {
  return translate(usePrefs.getState().lang, key, params);
}

export function useI18n() {
  const lang = usePrefs((s) => s.lang);
  return {
    lang,
    locale: localeFor(lang),
    t: (key: MessageKey, params?: Record<string, string | number>) =>
      translate(lang, key, params),
  };
}
