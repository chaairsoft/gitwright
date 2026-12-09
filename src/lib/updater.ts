import { create } from "zustand";
import { Channel } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { api } from "./ipc";
import type { UpdateProgress } from "./types";
import { tr } from "./i18n";
import { releaseNotesForApp } from "./release-notes";
import { useStore } from "./store";

/**
 * In-app updates.
 *
 * The check, download and install run in Rust (src-tauri/src/updater.rs):
 * the plugin verifies the signature, the package is cached on disk, and the
 * download keeps going while the dialog is closed. This store only mirrors
 * the state and drives the interface.
 */
type UpdatePhase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "ready"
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

function failureText(err: unknown) {
  const data = err as { reason?: string; detail?: string } | null;
  if (data?.reason === "unreachable") return tr("error.network");
  if (data?.reason === "invalid") return tr("error.updateSignature");
  return data?.detail || tr("error.unknown");
}

export function formatBytes(bytes: number) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const power = Math.min(
    units.length - 1,
    Math.floor(Math.log(bytes) / Math.log(1024)),
  );
  const value = bytes / 1024 ** power;
  return `${value >= 10 || power === 0 ? Math.round(value) : value.toFixed(1)} ${units[power]}`;
}

export function formatDuration(seconds: number) {
  if (!Number.isFinite(seconds) || seconds < 0) return "";
  if (seconds < 60) return `${Math.max(1, Math.round(seconds))}s`;
  const minutes = Math.floor(seconds / 60);
  const rest = Math.round(seconds % 60);
  return rest > 0 ? `${minutes}m ${rest}s` : `${minutes}m`;
}

let initialized = false;

async function notifyReady(version: string) {
  useStore.getState().toast("success", tr("update.readyToast", { version }));
  try {
    let granted = await isPermissionGranted();
    if (!granted) granted = (await requestPermission()) === "granted";
    if (granted) {
      sendNotification({
        title: tr("update.notifyTitle"),
        body: tr("update.notifyBody", { version }),
      });
    }
  } catch {
    // A missing notification daemon must not fail the update.
  }
}

interface UpdaterState {
  phase: UpdatePhase;
  version: string | null;
  notes: string | null;
  date: string | null;
  size: number | null;
  cached: boolean;
  progress: number;
  received: number;
  total: number;
  speed: number;
  eta: number | null;
  error: string | null;
  dialogOpen: boolean;
  mode: UpdateMode;
  lastCheck: number | null;

  init: () => void;
  check: (manual?: boolean) => Promise<void>;
  download: () => Promise<void>;
  install: () => Promise<void>;
  cancel: () => Promise<void>;
  openDialog: () => void;
  closeDialog: () => void;
  setMode: (mode: UpdateMode) => void;
}

export const useUpdater = create<UpdaterState>((set, get) => ({
  phase: "idle",
  version: null,
  notes: null,
  date: null,
  size: null,
  cached: false,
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
      if (manual) useStore.getState().toast("info", tr("settings.update.dev"));
      return;
    }

    set({ phase: "checking", error: null });
    try {
      const result = await api.checkUpdate();
      const lastCheck = Date.now();
      savePrefs(get().mode, lastCheck);

      if (result.status === "current") {
        set({ phase: "idle", version: null, lastCheck, dialogOpen: false });
        if (manual) {
          useStore.getState().toast("success", tr("settings.update.current"));
        }
        return;
      }
      if (result.status === "unpublished") {
        set({ phase: "idle", version: null, lastCheck, dialogOpen: false });
        if (manual) {
          useStore.getState().toast("error", tr("error.updateNoRelease"));
        }
        return;
      }

      set({
        phase: result.cached ? "ready" : "available",
        version: result.version,
        notes: releaseNotesForApp(result.notes || null),
        date: result.date,
        size: result.size,
        cached: result.cached,
        lastCheck,
        dialogOpen: true,
        progress: result.cached ? 100 : 0,
        received: 0,
        total: 0,
        speed: 0,
        eta: null,
        error: null,
      });
    } catch (err) {
      const message = failureText(err);
      set({ phase: "error", error: message });
      if (manual) useStore.getState().toast("error", message);
    }
  },

  download: async () => {
    if (get().phase !== "available") return;
    set({
      phase: "downloading",
      progress: 0,
      received: 0,
      total: 0,
      speed: 0,
      eta: null,
      error: null,
    });

    const channel = new Channel<UpdateProgress>();
    let received = 0;
    let total = 0;
    let speed = 0;
    let lastAt = performance.now();
    let lastReceived = 0;

    channel.onmessage = (event) => {
      if (event.event === "started") {
        total = event.contentLength ?? 0;
        lastAt = performance.now();
        lastReceived = 0;
        set({ total, speed: 0, eta: null });
      } else if (event.event === "progress") {
        received += event.chunkLength;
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
    };

    try {
      const ready = await api.downloadUpdate(channel);
      set({ phase: "ready", cached: true, progress: 100 });
      void notifyReady(ready.version);
    } catch (err) {
      const data = err as { reason?: string; detail?: string } | null;
      if (data?.reason === "cancelled") {
        set({ phase: "available", progress: 0, received: 0, total: 0 });
        return;
      }
      const message = failureText(err);
      set({ phase: "available", error: message });
      useStore.getState().toast("error", message);
    }
  },

  install: async () => {
    if (get().phase !== "ready") return;
    set({ phase: "installing", error: null });
    try {
      await api.installDownloaded();
      await relaunch();
    } catch (err) {
      const message = failureText(err);
      set({ phase: "ready", error: message });
      useStore.getState().toast("error", message);
    }
  },

  cancel: async () => {
    try {
      await api.cancelUpdate();
    } catch {
      // The backend reports cancellation through the download promise.
    }
    set({
      phase: "available",
      progress: 0,
      received: 0,
      total: 0,
      speed: 0,
      eta: null,
    });
    useStore.getState().toast("info", tr("update.cancelled"));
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
