/** Bundled families (OFL) and safe system fallbacks. */
export interface FontOption {
  id: string;
  label: string;
  family: string;
}

export const LATIN_FONTS: FontOption[] = [
  { id: "inter", label: "Inter", family: '"Inter Variable"' },
  { id: "source-sans-3", label: "Source Sans 3", family: '"Source Sans 3 Variable"' },
  { id: "system", label: "System", family: "ui-sans-serif, system-ui" },
];

export const ARABIC_FONTS: FontOption[] = [
  { id: "noto", label: "Noto Sans Arabic", family: '"Noto Sans Arabic Variable"' },
  { id: "cairo", label: "Cairo", family: '"Cairo Variable"' },
  { id: "plex", label: "IBM Plex Sans Arabic", family: '"IBM Plex Sans Arabic"' },
  { id: "system", label: "System", family: "system-ui" },
];

export const MONO_FONTS: FontOption[] = [
  { id: "jetbrains", label: "JetBrains Mono", family: '"JetBrains Mono Variable"' },
  { id: "fira", label: "Fira Code", family: '"Fira Code Variable"' },
  { id: "system", label: "System", family: "ui-monospace, SFMono-Regular" },
];

export function findFont(options: FontOption[], id: string): FontOption {
  return options.find((f) => f.id === id) ?? options[0];
}
