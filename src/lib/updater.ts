import { create } from "zustand";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { tr } from "./i18n";
import { useStore } from "./store";

/**
 * In-app updates.
 *
 * The signed manifest lives on GitHub Releases (`latest.json`); the Rust
 * updater verifies the signature before anything is installed. Development
 * builds run without a release channel, so checks are disabled there.
 */
type UpdatePhase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "installing"
  | "error";

type UpdateMode = "auto" | "off";

const KEY = "gitwright.updates.v1";
const DAY = 24 * 60 * 60 * 1000;

interface StoredUpdatePrefs {
  mode: UpdateMode;
  lastCheck: number | null;
}

function loadPrefs(): StoredUpdatePrefs {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return { mode: "auto", lastCheck: null };
    const parsed = JSON.parse(raw) as Partial<StoredUpdatePrefs>;
    return {
      mode: parsed.mode === "off" ? "off" : "auto",
      lastCheck:
        typeof parsed.lastCheck === "number" ? parsed.lastCheck : null,
    };
  } catch {
    return { mode: "auto", lastCheck: null };
  }
}

function savePrefs(mode: UpdateMode, lastCheck: number | null) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ mode, lastCheck }));
  } catch {
    /* private mode */
  }
}

function friendlyError(err: unknown) {
  const raw = String(
    (err as { message?: unknown })?.message ?? err ?? "",
  );
  if (/release json|latest\.json|no release|not found|404/i.test(raw)) {
    return tr("error.updateNoRelease");
  }
  if (/signature/i.test(raw)) return tr("error.updateSignature");
  return raw || tr("error.unknown");
}

export function formatDuration(seconds: number) {
  if (!Number.isFinite(seconds) || seconds < 0) return "";
  if (seconds < 60) return `${Math.max(1, Math.round(seconds))}s`;
  const minutes = Math.floor(seconds / 60);
  const rest = Math.round(seconds % 60);
  return rest > 0 ? `${minutes}m ${rest}s` : `${minutes}m`;
}

function formatBytes(bytes: number) {
  if (bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const power = Math.min(
    units.length - 1,
    Math.floor(Math.log(bytes) / Math.log(1024)),
  );
  const value = bytes / 1024 ** power;
  return `${value >= 10 || power === 0 ? Math.round(value) : value.toFixed(1)} ${units[power]}`;
}

let pending: Update | null = null;
let initialized = false;

interface UpdaterState {
  phase: UpdatePhase;
  version: string | null;
  notes: string | null;
  date: string | null;
  progress: number;
  received: number;
  total: number;
  /** Rolling download speed in bytes per second. */
  speed: number;
  /** Seconds left, when the total size is known. */
  eta: number | null;
  error: string | null;
  dialogOpen: boolean;
  mode: UpdateMode;
  lastCheck: number | null;

  init: () => void;
  check: (manual?: boolean) => Promise<void>;
  download: () => Promise<void>;
  openDialog: () => void;
  closeDialog: () => void;
  setMode: (mode: UpdateMode) => void;
}

export const useUpdater = create<UpdaterState>((set, get) => ({
  phase: "idle",
  version: null,
  notes: null,
  date: null,
  progress: 0,
  received: 0,
  total: 0,
  speed: 0,
  eta: null,
  error: null,
  dialogOpen: false,
  mode: "auto",
  lastCheck: null,

  init: () => {
    if (initialized) return;
    initialized = true;
    if (import.meta.env.DEV) return;

    const prefs = loadPrefs();
    set({ mode: prefs.mode, lastCheck: prefs.lastCheck });
    const due = !prefs.lastCheck || Date.now() - prefs.lastCheck > DAY;
    if (prefs.mode === "auto" && due) {
      window.setTimeout(() => {
        if (get().mode === "auto") void get().check(false);
      }, 6000);
    }
  },

  check: async (manual = true) => {
    const { phase } = get();
    if (phase === "checking" || phase === "downloading" || phase === "installing") {
      return;
    }
    if (import.meta.env.DEV) {
      if (manual) {
        useStore.getState().toast("info", tr("settings.update.dev"));
      }
      return;
    }

    set({ phase: "checking", error: null });
    try {
      pending?.close();
      const found = await check();
      const lastCheck = Date.now();
      savePrefs(get().mode, lastCheck);

      if (!found) {
        pending = null;
        set({
          phase: "idle",
          version: null,
          notes: null,
          lastCheck,
          dialogOpen: false,
        });
        if (manual) {
          useStore.getState().toast("success", tr("settings.update.current"));
        }
        return;
      }

      pending = found;
      set({
        phase: "available",
        version: found.version,
        notes: found.body ?? null,
        date: found.date ?? null,
        lastCheck,
        dialogOpen: true,
      });
    } catch (err) {
      set({ phase: "error", error: friendlyError(err) });
      if (manual) {
        useStore.getState().toast("error", friendlyError(err));
      }
    }
  },

  download: async () => {
    if (!pending || get().phase === "downloading") return;
    set({
      phase: "downloading",
      progress: 0,
      received: 0,
      total: 0,
      speed: 0,
      eta: null,
      error: null,
    });

    let received = 0;
    let total = 0;
    let speed = 0;
    let lastAt = performance.now();
    let lastReceived = 0;
    try {
      await pending.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
          lastAt = performance.now();
          lastReceived = 0;
          set({ total, speed: 0, eta: null });
        } else if (event.event === "Progress") {
          received += event.data.chunkLength;
          const now = performance.now();
          const elapsed = (now - lastAt) / 1000;
          if (elapsed >= 0.4) {
            const instant = (received - lastReceived) / elapsed;
            speed = speed > 0 ? speed * 0.7 + instant * 0.3 : instant;
            lastAt = now;
            lastReceived = received;
          }
          set({
            received,
            speed,
            eta:
              speed > 0 && total > 0
                ? Math.max(0, Math.round((total - received) / speed))
                : null,
            progress:
              total > 0
                ? Math.min(99, Math.round((received / total) * 100))
                : 0,
          });
        } else {
          set({ progress: 100, received: total || received, eta: 0 });
        }
      });
      set({ phase: "installing", progress: 100 });
      await relaunch();
    } catch (err) {
      set({ phase: "available", error: friendlyError(err) });
      useStore.getState().toast("error", friendlyError(err));
    }
  },

  openDialog: () => set({ dialogOpen: true }),
  closeDialog: () => set({ dialogOpen: false }),

  setMode: (mode) => {
    const { lastCheck } = get();
    savePrefs(mode, lastCheck);
    set({ mode });
    if (mode === "auto" && (!lastCheck || Date.now() - lastCheck > DAY)) {
      void get().check(false);
    }
  },
}));

export { formatBytes };
