import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

/** Converts a git remote (https, ssh, scp-like) into a browsable web URL. */
export function repoWebUrl(url: string | null | undefined): string | null {
  if (!url) return null;
  const u = url.trim();
  if (u.startsWith("http://") || u.startsWith("https://")) {
    return u.replace(/\.git$/, "");
  }
  const scp = u.match(/^[\w.-]+@([^:]+):(.+)$/);
  if (scp) return `https://${scp[1]}/${scp[2].replace(/\.git$/, "")}`;
  const ssh = u.match(/^ssh:\/\/(?:[^@]+@)?([^/]+)\/(.+)$/);
  if (ssh) return `https://${ssh[1]}/${ssh[2].replace(/\.git$/, "")}`;
  return null;
}

export function shortPath(path: string, max = 42) {
  if (path.length <= max) return path;
  const parts = path.split("/");
  if (parts.length === 1) return "…" + path.slice(-(max - 1));
  return "…/" + parts.slice(-2).join("/");
}

export function timeAgo(unix: number, lang: string = "en") {
  const diff = Math.floor(Date.now() / 1000) - unix;
  const abs = Math.abs(diff);
  const rtf = new Intl.RelativeTimeFormat(lang, { numeric: "auto" });
  const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ["year", 31536000],
    ["month", 2592000],
    ["day", 86400],
    ["hour", 3600],
    ["minute", 60],
    ["second", 1],
  ];
  for (const [unit, seconds] of units) {
    if (abs >= seconds || unit === "second") {
      return rtf.format(-Math.round(diff / seconds), unit);
    }
  }
  return rtf.format(0, "second");
}

/** Very small conventional-commit prefix highlighter (no markdown, no injection). */
export function splitConventional(message: string) {
  const match = message.match(/^([a-z]+)(\([^)]*\))?(!)?:\s/);
  if (!match) return { type: null as string | null, rest: message };
  return {
    type: match[1],
    scope: match[2] ?? "",
    rest: message.slice(match[0].length),
  };
}
