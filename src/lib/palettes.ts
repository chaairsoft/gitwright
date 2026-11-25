/** Accent and neutral palettes. The values themselves live in index.css as
 *  [data-accent] / [data-neutral] rules; this file only drives the picker. */
export const ACCENTS = [
  { id: "violet", swatch: "#7c5cf2" },
  { id: "blue", swatch: "#3b6ef6" },
  { id: "teal", swatch: "#0d9488" },
  { id: "emerald", swatch: "#059669" },
  { id: "amber", swatch: "#d97706" },
  { id: "rose", swatch: "#e11d48" },
  { id: "slate", swatch: "#475569" },
] as const;

export type AccentId = (typeof ACCENTS)[number]["id"] | "custom";

export const NEUTRALS = [
  { id: "zinc", swatch: "#71717a" },
  { id: "slate", swatch: "#64748b" },
  { id: "stone", swatch: "#78716c" },
  { id: "neutral", swatch: "#737373" },
] as const;

export type NeutralId = (typeof NEUTRALS)[number]["id"];
