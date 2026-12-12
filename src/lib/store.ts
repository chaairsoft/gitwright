import { create } from "zustand";
import { api, errorCode, errorText, textChannel } from "./ipc";
import { tr } from "./i18n";
import type {
  ChatTurn,
  CommitDetails,
  DiffPayload,
  MergeStrategy,
  MergeOutcome,
  Plan,
  NewPullRequest,
  NewRepository,
  PullRequest,
  PullsFilter,
  NewRelease,
  RepoState,
  Settings,
  StashEntry,
} from "./types";

export type TabKey =
  | "changes"
  | "files"
  | "history"
  | "pulls"
  | "actions"
  | "repo"
  | "agent";

export interface Toast {
  id: string;
  kind: "info" | "success" | "error";
  text: string;
}

export type AskMode = "plan" | "explain";

/** Compact transcript sent back to the model for multi-turn context. */
function buildTurns(messages: AgentMessage[]): ChatTurn[] {
  return messages
    .slice(-8)
    .map<ChatTurn>((m) => {
      if (m.role === "plan") {
        const summary = `${m.plan.rationale} | steps: ${m.plan.steps
          .map((s) => s.kind)
          .join(", ")}`;
        return {
          role: "assistant",
          content:
            m.status === "failed" && m.error
              ? `${summary} | failed: ${m.error}`
              : summary,
        };
      }
      return { role: m.role === "user" ? "user" : "assistant", content: m.text };
    });
}

export type AgentMessage =
  | { id: string; role: "user"; text: string }
  | { id: string; role: "assistant"; text: string; error?: boolean }
  | {
      id: string;
      role: "plan";
      plan: Plan;
      status: "pending" | "running" | "done" | "failed";
      log: string[];
      error?: string;
    };

interface Store {
  settings: Settings | null;
  state: RepoState | null;
  booted: boolean;
  busy: string | null;
  tab: TabKey;
  setTab: (tab: TabKey) => void;
  /** Open the Actions tab with this run selected. */
  pendingActionRun: number | null;
  openActionRun: (id: number) => void;
  consumeActionRun: () => void;
  actionsActiveCount: number;
  setActionsActiveCount: (count: number) => void;
  /** A push was rejected because the remote has newer commits. */
  pushRejected: boolean;
  dismissPushRejected: () => void;
  integrateAndPush: () => Promise<void>;
  /** Conflicted file open in the merge window, if any. */
  conflictPath: string | null;
  openConflict: (path: string) => void;
  closeConflict: () => void;
  selected: { path: string; staged: boolean } | null;
  diff: DiffPayload | null;
  diffLoading: boolean;
  message: string;
  amend: boolean;
  toasts: Toast[];
  protectedPrompt: boolean;
  agent: AgentMessage[];
  agentBusy: boolean;
  pulls: PullRequest[];
  pullsFilter: PullsFilter;
  pullsLoading: boolean;
  pullsError: string | null;
  pullsErrorKind: "noRemote" | "noToken" | "other" | null;
  stashes: StashEntry[];
  agentMode: AskMode;
  selectedCommit: string | null;
  commitDetails: CommitDetails | null;
  commitLoading: boolean;
  commitFile: string | null;
  commitDiff: DiffPayload | null;
  commitDiffLoading: boolean;

  boot: () => Promise<void>;
  openRepo: (path: string) => Promise<void>;
  /** Folder picked for "Open folder" that is not a repository yet. */
  initPrompt: string | null;
  initRepo: (path: string) => Promise<void>;
  dismissInit: () => void;
  refresh: () => Promise<void>;
  selectFile: (path: string, staged: boolean) => Promise<void>;
  stagePaths: (paths: string[]) => Promise<void>;
  unstagePaths: (paths: string[]) => Promise<void>;
  setMessage: (message: string) => void;
  setAmend: (amend: boolean) => void;
  generateMessage: (useStaged: boolean) => Promise<void>;
  commit: (overrideProtected?: boolean) => Promise<void>;
  dismissProtected: () => void;
  push: () => Promise<void>;
  pull: () => Promise<void>;
  createBranch: (name: string, checkout: boolean) => Promise<boolean>;
  switchBranch: (name: string) => Promise<void>;
  checkoutRemoteBranch: (remote: string, branch: string) => Promise<void>;
  mergeBranch: (
    name: string,
    noFf: boolean,
    message: string | null,
    deleteBranch: boolean,
  ) => Promise<MergeOutcome | null>;
  abortMerge: () => Promise<void>;
  resolveConflict: (path: string, side: "ours" | "theirs") => Promise<void>;
  /** Fetch, sync the PR head, then merge the remote base to expose conflicts. */
  resolvePullRequestConflicts: (
    head: string,
    base: string,
  ) => Promise<MergeOutcome | null>;
  renameBranch: (from: string, to: string) => Promise<boolean>;
  deleteRemoteBranch: (remote: string, branch: string) => Promise<void>;
  pushTag: (tag: string) => Promise<void>;
  publishRepository: (spec: NewRepository) => Promise<boolean>;
  deleteBranch: (name: string, force?: boolean) => Promise<"ok" | "notMerged" | "error">;
  writeFile: (path: string, text: string) => Promise<boolean>;
  createDir: (path: string) => Promise<boolean>;
  renamePath: (from: string, to: string) => Promise<boolean>;
  deletePath: (path: string) => Promise<boolean>;
  saveSettings: (next: Settings) => Promise<boolean>;
  removeRecent: (path: string) => Promise<void>;
  clearRecents: () => Promise<void>;
  toast: (kind: Toast["kind"], text: string) => void;
  removeToast: (id: string) => void;
  askAgent: (intent: string) => Promise<void>;
  cancelAgent: () => Promise<void>;
  cancelGit: () => Promise<void>;
  setAgentMode: (mode: AskMode) => void;
  undoLastCommit: () => Promise<boolean>;
  runPlan: (id: string, allowProtected: boolean, allowPublish: boolean) => Promise<void>;
  setPlanTag: (id: string, name: string) => void;
  clearAgent: () => void;
  refreshDiff: () => Promise<void>;
  fetchRemote: () => Promise<void>;
  discardPaths: (paths: string[]) => Promise<void>;
  applyPatch: (patch: string, reverse: boolean) => Promise<void>;
  loadStashes: () => Promise<void>;
  stashPush: () => Promise<void>;
  stashApply: (index: number) => Promise<void>;
  stashPop: (index: number) => Promise<void>;
  stashDrop: (index: number) => Promise<void>;
  selectCommit: (oid: string) => Promise<void>;
  selectCommitFile: (path: string) => Promise<void>;
  closeCommit: () => void;
  loadPullRequests: (filter?: PullsFilter) => Promise<void>;
  createPullRequest: (spec: NewPullRequest) => Promise<boolean>;
  mergePullRequest: (number: number, strategy: MergeStrategy, deleteBranch: boolean) => Promise<boolean>;
  createRelease: (spec: NewRelease) => Promise<boolean>;
}

const uid = () =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : Math.random().toString(36).slice(2);

let agentSaveTimer: ReturnType<typeof setTimeout> | undefined;
let pendingAgentSave: { root: string; messages: AgentMessage[] } | null = null;

function agentHistoryEnabled() {
  return useStore.getState().settings?.saveAgentHistory !== false;
}

function cancelAgentSave() {
  if (agentSaveTimer) clearTimeout(agentSaveTimer);
  agentSaveTimer = undefined;
  pendingAgentSave = null;
}

async function flushAgentSave() {
  if (!agentHistoryEnabled()) {
    cancelAgentSave();
    return;
  }
  if (!pendingAgentSave) return;
  const pending = pendingAgentSave;
  pendingAgentSave = null;
  if (agentSaveTimer) clearTimeout(agentSaveTimer);
  agentSaveTimer = undefined;
  try {
    await api.saveAgentHistory(pending.root, pending.messages);
  } catch {
    /* history is best effort */
  }
}

function scheduleAgentSave(root: string, messages: AgentMessage[]) {
  if (!root || messages.length === 0) return;
  if (!agentHistoryEnabled()) {
    cancelAgentSave();
    return;
  }
  pendingAgentSave = { root, messages };
  if (agentSaveTimer) clearTimeout(agentSaveTimer);
  agentSaveTimer = setTimeout(() => {
    void flushAgentSave();
  }, 600);
}

/** Rejects malformed stored data and turns an interrupted plan into history. */
function resumeAgentHistory(value: unknown): AgentMessage[] {
  if (!Array.isArray(value)) return [];
  const result: AgentMessage[] = [];
  for (const item of value.slice(-50)) {
    if (!item || typeof item !== "object") continue;
    const message = item as Record<string, unknown>;
    const id = typeof message.id === "string" ? message.id : uid();
    if (message.role === "user" && typeof message.text === "string") {
      result.push({ id, role: "user", text: message.text });
    } else if (message.role === "assistant" && typeof message.text === "string") {
      result.push({
        id,
        role: "assistant",
        text: message.text,
        error: message.error === true,
      });
    } else if (message.role === "plan" && message.plan && typeof message.plan === "object") {
      const plan = message.plan as Plan;
      if (!Array.isArray(plan.steps) || typeof plan.rationale !== "string") continue;
      const interrupted = message.status === "pending" || message.status === "running";
      const log = Array.isArray(message.log)
        ? message.log.filter((line): line is string => typeof line === "string")
        : [];
      result.push({
        id,
        role: "plan",
        plan,
        status: interrupted ? "failed" : message.status === "done" ? "done" : "failed",
        log,
        error: interrupted
          ? tr("agent.resumeInterrupted")
          : typeof message.error === "string"
            ? message.error
            : undefined,
      });
    }
  }
  return result;
}

export const useStore = create<Store>((set, get) => {
  const toast = (kind: Toast["kind"], text: string) =>
    set((s) => ({ toasts: [...s.toasts.slice(-3), { id: uid(), kind, text }] }));

  const applyState = (state: RepoState) => set({ state });

  /** Everything that belongs to the currently open repository. */
  const closedRepo = () => ({
    state: null,
    pendingActionRun: null,
    actionsActiveCount: 0,
    selected: null,
    diff: null,
    diffLoading: false,
    message: "",
    amend: false,
    agent: [],
    agentBusy: false,
    protectedPrompt: false,
    initPrompt: null,
    conflictPath: null,
    stashes: [],
    pulls: [],
    pullsLoading: false,
    pullsError: null,
    pullsErrorKind: null,
    selectedCommit: null,
    commitDetails: null,
    commitLoading: false,
    commitFile: null,
    commitDiff: null,
    commitDiffLoading: false,
  });

  const guard = async (label: string, fn: () => Promise<void>) => {
    set({ busy: label });
    try {
      await fn();
    } catch (err) {
      if (errorCode(err) !== "cancelled") toast("error", errorText(err));
    } finally {
      set({ busy: null });
    }
  };

  return {
    settings: null,
    state: null,
    booted: false,
    busy: null,
    tab: "changes",
    pendingActionRun: null,
    actionsActiveCount: 0,
    pushRejected: false,
    conflictPath: null,
    selected: null,
    diff: null,
    diffLoading: false,
    message: "",
    amend: false,
    toasts: [],
    protectedPrompt: false,
    initPrompt: null,
    agent: [],
    agentBusy: false,
    pulls: [],
    pullsFilter: "open",
    pullsLoading: false,
    pullsError: null,
    pullsErrorKind: null,
    stashes: [],
    agentMode: "plan",
    selectedCommit: null,
    commitDetails: null,
    commitLoading: false,
    commitFile: null,
    commitDiff: null,
    commitDiffLoading: false,

    boot: async () => {
      try {
        const settings = await api.getSettings();
        set({ settings });
        const recent = settings.recentRepos[0];
        if (recent) await get().openRepo(recent.path);
      } catch (err) {
        toast("error", errorText(err));
      } finally {
        set({ booted: true });
      }
    },

    openRepo: async (path) => {
      await flushAgentSave();
      set({
        busy: tr("busy.opening"),
        pulls: [],
        pullsError: null,
        pullsErrorKind: null,
        stashes: [],
        initPrompt: null,
        conflictPath: null,
        pushRejected: false,
      });
      try {
        const state = await api.openRepo(path);
        set({
          state,
          selected: null,
          diff: null,
          message: "",
          amend: false,
          agent: [],
          protectedPrompt: false,
          selectedCommit: null,
          commitDetails: null,
          commitFile: null,
          commitDiff: null,
        });
        const settings = await api.getSettings();
        set({ settings });
        if (state.summary.merging && state.summary.mergeMessage) {
          set({ message: state.summary.mergeMessage });
        }
        const history =
          get().settings?.saveAgentHistory === false
            ? []
            : await api.loadAgentHistory(state.summary.root).catch(() => []);
        set({ agent: resumeAgentHistory(history) });
        await get().loadStashes();
      } catch (err) {
        // Not a repository yet: offer to create one instead of failing.
        if (errorCode(err) === "notRepo") set({ initPrompt: path });
        else toast("error", errorText(err));
      } finally {
        set({ busy: null });
      }
    },

    initRepo: async (path) => {
      await flushAgentSave();
      set({
        busy: tr("busy.initializing"),
        initPrompt: null,
        pulls: [],
            stashes: [],
      });
      try {
        const state = await api.initRepo(path);
        set({
          state,
          selected: null,
          diff: null,
          message: "",
          amend: false,
          agent: [],
          protectedPrompt: false,
          selectedCommit: null,
          commitDetails: null,
          commitFile: null,
          commitDiff: null,
        });
        const settings = await api.getSettings();
        set({ settings });
        const history =
          get().settings?.saveAgentHistory === false
            ? []
            : await api.loadAgentHistory(state.summary.root).catch(() => []);
        set({ agent: resumeAgentHistory(history) });
        await get().loadStashes();
        toast("success", tr("toast.initialized", { path }));
      } catch (err) {
        toast("error", errorText(err));
      } finally {
        set({ busy: null });
      }
    },

    dismissInit: () => set({ initPrompt: null }),

    setTab: (tab) => set({ tab }),
    openActionRun: (id) => set({ tab: "actions", pendingActionRun: id }),
    consumeActionRun: () => set({ pendingActionRun: null }),
    setActionsActiveCount: (count) => set({ actionsActiveCount: count }),
    openConflict: (conflictPath) => set({ conflictPath }),
    closeConflict: () => set({ conflictPath: null }),

    dismissPushRejected: () => set({ pushRejected: false }),

    integrateAndPush: async () => {
      const initial = get().state;
      if (!initial) return;
      set({ pushRejected: false });
      const root = initial.summary.root;
      const remote = initial.summary.defaultRemote;
      const branch = initial.summary.branch;

      let fetched = false;
      await guard(tr("busy.fetching"), async () => {
        applyState(await api.fetch(root));
        fetched = true;
      });
      if (!fetched) return;

      let current = get().state;
      if (!current) return;

      // Only behind: a fast-forward is enough.
      if (current.summary.ahead === 0 && current.summary.behind > 0) {
        let pulled = false;
        await guard(tr("busy.pulling"), async () => {
          applyState(await api.pull(root));
          pulled = true;
        });
        if (!pulled) return;
        await get().push();
        return;
      }

      // Diverged: merge the upstream branch, then push when it is clean.
      const upstream =
        current.summary.upstream ??
        (current.remoteBranches.some(
          (ref) => ref.remote === remote && ref.branch === branch,
        )
          ? `${remote}/${branch}`
          : null);
      if (!upstream) {
        toast("error", tr("error.pushRejected"));
        return;
      }
      const result = await get().mergeBranch(upstream, false, null, false);
      if (result && result.conflicts === 0) await get().push();
    },

    refresh: async () => {
      const state = get().state;
      if (!state) return;
      try {
        applyState(await api.refresh(state.summary.root));
        await get().loadStashes();
      } catch (err) {
        toast("error", errorText(err));
      }
    },

    selectFile: async (path, staged) => {
      const state = get().state;
      if (!state) return;
      // Conflicted files open in the resolver; there is no plain diff to fetch.
      if (state.files.some((file) => file.path === path && file.conflicted)) {
        set({ selected: { path, staged }, diff: null, diffLoading: false });
        return;
      }
      set({ selected: { path, staged }, diffLoading: true, diff: null });
      try {
        const diff = await api.fileDiff(state.summary.root, path, staged);
        const current = get().selected;
        if (current && current.path === path && current.staged === staged) {
          set({ diff });
        }
      } catch (err) {
        toast("error", errorText(err));
      } finally {
        set({ diffLoading: false });
      }
    },

    stagePaths: async (paths) => {
      const state = get().state;
      if (!state || paths.length === 0) return;
      await guard(tr("busy.staging"), async () => {
        applyState(await api.stage(state.summary.root, paths));
        const selected = get().selected;
        if (selected && paths.includes(selected.path)) {
          set({ selected: { path: selected.path, staged: true } });
        }
        if (get().selected) await get().refreshDiff();
      });
    },

    unstagePaths: async (paths) => {
      const state = get().state;
      if (!state || paths.length === 0) return;
      await guard(tr("busy.unstaging"), async () => {
        applyState(await api.unstage(state.summary.root, paths));
        const selected = get().selected;
        if (selected && paths.includes(selected.path)) {
          set({ selected: { path: selected.path, staged: false } });
        }
        if (get().selected) await get().refreshDiff();
      });
    },

    setMessage: (message) => set({ message }),
    setAmend: (amend) => set({ amend }),
    dismissProtected: () => set({ protectedPrompt: false }),

    generateMessage: async (useStaged) => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.model"), async () => {
        let buffer = "";
        const channel = textChannel((delta) => {
          buffer += delta;
          set({ message: buffer });
        });
        try {
          const message = await api.generateCommitMessage(
            state.summary.root,
            useStaged,
            channel,
          );
          set({ message });
        } catch (err) {
          if (errorCode(err) === "cancelled") return;
          throw err;
        }
      });
    },

    commit: async (overrideProtected = false) => {
      const { state, message, amend } = get();
      if (!state) return;
      if (!message.trim()) {
        toast("info", tr("toast.needMessage"));
        return;
      }
      // Turning the setting off removes the guard entirely, not just its UI.
      const guarding = get().settings?.protectMain ?? true;
      const override = overrideProtected || !guarding;
      await guard(tr("busy.committing"), async () => {
        try {
          const result = await api.commit(
            state.summary.root,
            message,
            amend,
            override,
          );
          set({
            state: result.state,
            message: "",
            amend: false,
            selected: null,
            diff: null,
            protectedPrompt: false,
          });
          toast("success", tr("toast.committed", { oid: result.oid.slice(0, 7) }));
        } catch (err) {
          // Match the stable code, not the sentence: the message is translated
          // before it reaches this point, so the English literal never matches.
          if (guarding && !override && errorCode(err) === "protected") {
            set({ protectedPrompt: true });
          } else {
            throw err;
          }
        }
      });
    },

    push: async () => {
      const state = get().state;
      if (!state) return;
      const { remotes, defaultRemote, branch, upstream } = state.summary;
      if (remotes.length === 0) {
        toast("info", tr("toast.noRemote"));
        return;
      }
      await guard(tr("busy.pushing"), async () => {
        try {
          applyState(
            await api.push(state.summary.root, defaultRemote, branch, !upstream),
          );
          toast("success", tr("toast.pushed", { branch, remote: defaultRemote }));
        } catch (err) {
          // A rejected push is a flow, not an error dump: offer to integrate.
          if (errorCode(err) === "pushRejected") set({ pushRejected: true });
          else throw err;
        }
      });
    },

    pull: async () => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.pulling"), async () => {
        applyState(await api.pull(state.summary.root));
        toast("success", tr("toast.upToDate"));
      });
    },

    createBranch: async (name, checkout) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.creatingBranch"), async () => {
        applyState(await api.createBranch(state.summary.root, name, checkout));
        ok = true;
        toast("success", tr("toast.branchCreated", { name }));
      });
      return ok;
    },

    switchBranch: async (name) => {
      const state = get().state;
      if (!state) return;
      set({ selected: null, diff: null });
      await guard(tr("busy.switching", { name }), async () => {
        applyState(await api.switchBranch(state.summary.root, name));
      });
    },

    checkoutRemoteBranch: async (remote, branch) => {
      const state = get().state;
      if (!state) return;
      set({ selected: null, diff: null });
      await guard(tr("busy.switching", { name: branch }), async () => {
        applyState(
          await api.checkoutRemoteBranch(state.summary.root, remote, branch),
        );
      });
    },

    mergeBranch: async (name, noFf, message, deleteBranch) => {
      const state = get().state;
      if (!state) return null;
      let outcome: MergeOutcome | null = null;
      await guard(tr("busy.mergingBranch", { name }), async () => {
        const result = await api.mergeBranch(
          state.summary.root,
          name,
          noFf,
          message,
          deleteBranch,
        );
        applyState(result.state);
        outcome = result;
        if (result.conflicts > 0) {
          // The merge is stopped, not finished: the resolver takes over.
          toast("info", tr("toast.mergeConflicts", { count: result.conflicts }));
          if (!get().message.trim() && result.state.summary.mergeMessage) {
            set({ message: result.state.summary.mergeMessage });
          }
          // Open the merge window on the first conflict.
          set({ tab: "changes" });
          const first = result.state.files.find((file) => file.conflicted);
          set({ conflictPath: first?.path ?? null });
        } else {
          toast(
            "success",
            result.deleted
              ? tr("toast.mergedBranchDeleted", { name })
              : tr("toast.mergedBranch", { name }),
          );
        }
      });
      return outcome;
    },

    abortMerge: async () => {
      const state = get().state;
      if (!state) return;
      const prefilled = state.summary.mergeMessage ?? "";
      await guard(tr("busy.abortingMerge"), async () => {
        const next = await api.abortMerge(state.summary.root);
        applyState(next);
        if (get().message.trim() === prefilled.trim()) set({ message: "" });
        toast("success", tr("toast.mergeAborted"));
      });
    },

    resolvePullRequestConflicts: async (head, base) => {
      const initial = get().state;
      if (!initial) return null;
      const root = initial.summary.root;
      const remote = initial.summary.defaultRemote;

      let fetched = false;
      await guard(tr("busy.fetching"), async () => {
        applyState(await api.fetch(root));
        fetched = true;
      });
      if (!fetched) return null;

      let current = get().state;
      if (!current) return null;
      if (current.summary.branch !== head) {
        await get().switchBranch(head);
        current = get().state;
        if (!current || current.summary.branch !== head) return null;
      }

      // A stale local head would either hide conflicts or lose commits on push.
      if (current.summary.upstream && current.summary.behind > 0) {
        if (current.summary.ahead > 0) {
          toast("error", tr("pulls.headDiverged", { head }));
          return null;
        }
        let pulled = false;
        await guard(tr("busy.pulling"), async () => {
          applyState(await api.pull(root));
          pulled = true;
        });
        if (!pulled) return null;
        current = get().state;
        if (!current) return null;
      }

      // Merge origin/<base>, not a stale local base branch.
      const ref = current.remoteBranches.find(
        (item) => item.remote === remote && item.branch === base,
      );
      const target = ref ? `${remote}/${base}` : base;
      return get().mergeBranch(target, false, null, false);
    },

    resolveConflict: async (path, side) => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.resolvingConflict", { name: path }), async () => {
        applyState(await api.resolveConflict(state.summary.root, path, side));
        toast("success", tr("toast.conflictResolved", { name: path }));
      });
    },

    renameBranch: async (from, to) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.renamingBranch"), async () => {
        applyState(await api.renameBranch(state.summary.root, from, to));
        ok = true;
        toast("success", tr("toast.branchRenamed", { from, to }));
      });
      return ok;
    },

    deleteRemoteBranch: async (remote, branch) => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.deletingRemoteBranch", { name: branch }), async () => {
        applyState(await api.deleteRemoteBranch(state.summary.root, remote, branch));
        toast("success", tr("toast.remoteBranchDeleted", { name: branch }));
      });
    },

    publishRepository: async (spec) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.publishing"), async () => {
        const result = await api.publishRepository(
          state.summary.root,
          "github.com",
          spec,
        );
        applyState(result.state);
        ok = true;
        toast("success", tr("toast.published", { url: result.url }));
      });
      return ok;
    },

    pushTag: async (tag) => {
      const state = get().state;
      if (!state) return;
      const remote = state.summary.defaultRemote;
      await guard(tr("busy.pushingTag", { name: tag }), async () => {
        applyState(await api.pushTag(state.summary.root, remote, tag));
        toast("success", tr("toast.tagPushed", { name: tag }));
      });
    },

    writeFile: async (path, text) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.savingFile", { name: path }), async () => {
        applyState(await api.writeFile(state.summary.root, path, text));
        ok = true;
      });
      return ok;
    },

    createDir: async (path) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.creatingFolder"), async () => {
        applyState(await api.createDir(state.summary.root, path));
        ok = true;
        toast("success", tr("toast.folderCreated", { path }));
      });
      return ok;
    },

    renamePath: async (from, to) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.renamingPath"), async () => {
        applyState(await api.renamePath(state.summary.root, from, to));
        ok = true;
        toast("success", tr("toast.pathRenamed", { from, to }));
      });
      return ok;
    },

    deletePath: async (path) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.deletingPath"), async () => {
        applyState(await api.deletePath(state.summary.root, path));
        ok = true;
        toast("success", tr("toast.pathDeleted", { path }));
      });
      return ok;
    },

    deleteBranch: async (name, force = false) => {
      const state = get().state;
      if (!state) return "error";
      let outcome: "ok" | "notMerged" | "error" = "error";
      await guard(tr("busy.deletingBranch", { name }), async () => {
        try {
          applyState(await api.deleteBranch(state.summary.root, name, force));
          outcome = "ok";
          toast("success", tr("toast.branchDeleted", { name }));
        } catch (err) {
          if (!force && errorCode(err) === "branchNotMerged") {
            outcome = "notMerged";
          } else {
            throw err;
          }
        }
      });
      return outcome;
    },

    removeRecent: async (path) => {
      try {
        await flushAgentSave();
        const settings = await api.removeRecentRepo(path);
        // Removing the open repository, or the last entry, closes the workspace
        // and returns to the start screen instead of showing a repo that is no
        // longer in the list.
        const current = get().state?.summary.root;
        const close = current === path || settings.recentRepos.length === 0;
        set({ settings, ...(close ? closedRepo() : {}) });
        if (close) void api.unwatchRepo();
      } catch (err) {
        toast("error", errorText(err));
      }
    },

    clearRecents: async () => {
      try {
        await flushAgentSave();
        const settings = await api.clearRecentRepos();
        set({ settings, ...closedRepo() });
        void api.unwatchRepo();
      } catch (err) {
        toast("error", errorText(err));
      }
    },

    saveSettings: async (next) => {
      let ok = false;
      await guard(tr("busy.settings"), async () => {
        const settings = await api.saveSettings(next);
        set({ settings });
        ok = true;
        toast("success", tr("toast.settingsSaved"));
      });
      return ok;
    },

    toast,
    removeToast: (id) =>
      set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

    setAgentMode: (mode) => set({ agentMode: mode }),

    undoLastCommit: async () => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.undoing"), async () => {
        applyState(await api.undoLastCommit(state.summary.root, true));
        ok = true;
        toast("success", tr("toast.undone"));
      });
      return ok;
    },

    askAgent: async (intent) => {
      const state = get().state;
      if (!state || !intent.trim()) return;
      const history = buildTurns(get().agent);
      const mode = get().agentMode;
      const userMsg: AgentMessage = { id: uid(), role: "user", text: intent.trim() };
      // A temporary bubble shows the answer as it is written. Plans are JSON,
      // so they keep the spinner and appear as a plan card when validated.
      const streamId = uid();
      let buffer = "";
      let streamed = false;

      const updateStream = (text: string) => {
        streamed = true;
        set((s) => ({
          agent: s.agent.map((m) =>
            m.id === streamId && m.role === "assistant" ? { ...m, text } : m,
          ),
        }));
      };

      set((s) => ({
        agent:
          mode === "explain"
            ? [...s.agent, userMsg, { id: streamId, role: "assistant", text: "" }]
            : [...s.agent, userMsg],
        agentBusy: true,
      }));

      const channel = textChannel((delta) => {
        buffer += delta;
        updateStream(buffer);
      });

      try {
        if (mode === "explain") {
          const answer = await api.explain(
            state.summary.root,
            intent.trim(),
            history,
            channel,
          );
          updateStream(answer);
        } else {
          const plan = await api.plan(
            state.summary.root,
            intent.trim(),
            history,
            channel,
          );
          set((s) => ({
            agent: [
              ...s.agent.filter((m) => m.id !== streamId),
              { id: uid(), role: "plan", plan, status: "pending", log: [] },
            ],
          }));
        }
      } catch (err) {
        if (errorCode(err) === "cancelled") {
          // Keep whatever the model already produced; a plan without a parsed
          // result is dropped so no half-valid plan is shown.
          set((s) => ({
            agent:
              mode === "explain" && streamed
                ? s.agent
                : s.agent.filter((m) => m.id !== streamId),
          }));
        } else {
          set((s) => ({
            agent: s.agent.map((m) =>
              m.id === streamId && m.role === "assistant"
                ? { ...m, text: errorText(err), error: true }
                : m,
            ),
          }));
        }
      } finally {
        set({ agentBusy: false });
        void flushAgentSave();
      }
    },

    cancelAgent: async () => {
      try {
        await api.cancelLlm();
      } catch (err) {
        toast("error", errorText(err));
      }
    },

    cancelGit: async () => {
      try {
        await api.cancelGit();
      } catch (err) {
        toast("error", errorText(err));
      }
    },

    runPlan: async (id, allowProtected, allowPublish) => {
      const store = get();
      const state = store.state;
      const msg = store.agent.find((m) => m.id === id);
      if (!state || !msg || msg.role !== "plan") return;

      set((s) => ({
        agent: s.agent.map((m) =>
          m.id === id && m.role === "plan" ? { ...m, status: "running" } : m,
        ),
      }));

      // With the guard disabled there is nothing to ask for: let the plan write.
      const allow =
        allowProtected || !(store.settings?.protectMain ?? true);
      try {
        const result = await api.executePlan(
          state.summary.root,
          msg.plan.steps,
          allow,
          allowPublish,
        );
        set((s) => ({
          agent: s.agent.map((m) =>
            m.id === id && m.role === "plan"
              ? {
                  ...m,
                  status: result.error ? "failed" : "done",
                  log: result.log,
                  error: result.error ?? undefined,
                }
              : m,
          ),
          state: result.state.summary.root ? result.state : s.state,
          selected: null,
          diff: null,
        }));
        if (result.error) toast("error", result.error);
      } catch (err) {
        set((s) => ({
          agent: s.agent.map((m) =>
            m.id === id && m.role === "plan"
              ? { ...m, status: "failed", error: errorText(err) }
              : m,
          ),
        }));
        toast("error", errorText(err));
      }
      void flushAgentSave();
    },

    setPlanTag: (id, name) => {
      const clean = name.trim();
      if (!clean) return;
      set((s) => ({
        agent: s.agent.map((m) => {
          if (m.id !== id || m.role !== "plan" || m.status !== "pending") return m;
          const previous =
            m.plan.steps.find((step) => step.kind === "createTag")?.name ?? "";
          return {
            ...m,
            plan: {
              ...m.plan,
              steps: m.plan.steps.map((step) => {
                if (step.kind !== "createTag" && step.kind !== "pushTag") return step;
                if (step.kind === "createTag" && step.message && previous) {
                  return {
                    ...step,
                    name: clean,
                    message: step.message.split(previous).join(clean),
                  };
                }
                return { ...step, name: clean };
              }),
            },
          };
        }),
      }));
    },

    clearAgent: () => {
      const root = get().state?.summary.root;
      cancelAgentSave();
      if (root) void api.clearAgentHistory(root).catch(() => undefined);
      set({ agent: [] });
    },

    loadPullRequests: async (filter) => {
      const state = get().state;
      if (!state) return;
      const nextFilter = filter ?? get().pullsFilter;
      set({ pullsLoading: true, pullsFilter: nextFilter });
      try {
        const hosts = await api.githubRemotes(state.summary.root);
        const remote = hosts.find(
          (host) => host.remote === state.summary.defaultRemote,
        );
        if (!remote) {
          set({
            pulls: [],
            pullsError: tr("error.githubNoRemote"),
            pullsErrorKind: "noRemote",
          });
          return;
        }
        if (!remote.hasToken) {
          set({
            pulls: [],
            pullsError: tr("error.githubNoToken"),
            pullsErrorKind: "noToken",
          });
          return;
        }
        const pulls = await api.listPullRequests(state.summary.root, nextFilter);
        set({ pulls, pullsError: null, pullsErrorKind: null });
      } catch (err) {
        set({ pulls: [], pullsError: errorText(err), pullsErrorKind: "other" });
      } finally {
        set({ pullsLoading: false });
      }
    },

    createPullRequest: async (spec) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.pr"), async () => {
        // A PR needs the head branch on the remote; push that branch (which is
        // not always the checked-out one) when it has no upstream yet.
        const head = state.branches.find((branch) => branch.name === spec.head);
        if (head && !head.upstream) {
          await api.push(
            state.summary.root,
            state.summary.defaultRemote,
            spec.head,
            true,
          );
        }
        const pr = await api.createPullRequest(state.summary.root, spec);
        ok = true;
        toast("success", pr.number ? tr("toast.prOpened", { number: pr.number }) : tr("toast.prOpenedNoNumber"));
      });
      if (ok) {
        await get().refresh();
        await get().loadPullRequests("open");
      }
      return ok;
    },

    mergePullRequest: async (number, strategy, deleteBranch) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.merging", { number }), async () => {
        await api.mergePullRequest(state.summary.root, number, strategy, deleteBranch);
        ok = true;
        toast("success", tr("toast.merged", { number }));
      });
      if (ok) {
        await get().refresh();
        await get().loadPullRequests(get().pullsFilter);
      }
      return ok;
    },

    createRelease: async (spec) => {
      const state = get().state;
      if (!state) return false;
      let ok = false;
      await guard(tr("busy.release"), async () => {
        const rel = await api.createRelease(state.summary.root, spec);
        ok = true;
        toast("success", tr("toast.releaseCreated", { tag: spec.tag }));
      });
      return ok;
    },

    fetchRemote: async () => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.fetching"), async () => {
        applyState(await api.fetch(state.summary.root));
        toast("success", tr("toast.fetched"));
      });
    },

    discardPaths: async (paths) => {
      const state = get().state;
      if (!state || paths.length === 0) return;
      const selected = get().selected;
      await guard(tr("busy.discarding"), async () => {
        applyState(await api.discard(state.summary.root, paths));
        if (selected && paths.includes(selected.path)) {
          set({ selected: null, diff: null });
        } else if (selected) {
          await get().refreshDiff();
        }
        toast("success", tr("toast.discarded", { count: paths.length }));
      });
    },

    applyPatch: async (patch, reverse) => {
      const state = get().state;
      const selected = get().selected;
      if (!state || !selected) return;
      await guard(reverse ? tr("busy.unstagingHunk") : tr("busy.stagingHunk"), async () => {
        applyState(
          await api.applyPatch(state.summary.root, selected.path, patch, reverse),
        );
        await get().refreshDiff();
      });
    },

    loadStashes: async () => {
      const state = get().state;
      if (!state) return;
      try {
        set({ stashes: await api.stashList(state.summary.root) });
      } catch {
        set({ stashes: [] });
      }
    },

    stashPush: async () => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.stashing"), async () => {
        applyState(await api.stashPush(state.summary.root, null));
        set({ selected: null, diff: null });
        await get().loadStashes();
        toast("success", tr("toast.stashed"));
      });
    },

    stashApply: async (index) => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.applyingStash"), async () => {
        applyState(await api.stashApply(state.summary.root, index));
        await get().loadStashes();
      });
    },

    stashPop: async (index) => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.poppingStash"), async () => {
        applyState(await api.stashPop(state.summary.root, index));
        await get().loadStashes();
        toast("success", tr("toast.stashPopped"));
      });
    },

    stashDrop: async (index) => {
      const state = get().state;
      if (!state) return;
      await guard(tr("busy.droppingStash"), async () => {
        applyState(await api.stashDrop(state.summary.root, index));
        await get().loadStashes();
      });
    },

    selectCommit: async (oid) => {
      const state = get().state;
      if (!state) return;
      set({
        selectedCommit: oid,
        commitDetails: null,
        commitFile: null,
        commitDiff: null,
        commitLoading: true,
      });
      try {
        const details = await api.commitDetails(state.summary.root, oid);
        if (get().selectedCommit !== oid) return;
        set({ commitDetails: details });
        const first = details.files[0]?.path;
        if (first) await get().selectCommitFile(first);
      } catch (err) {
        toast("error", errorText(err));
      } finally {
        if (get().selectedCommit === oid) set({ commitLoading: false });
      }
    },

    selectCommitFile: async (path) => {
      const { state, selectedCommit } = get();
      if (!state || !selectedCommit) return;
      set({ commitFile: path, commitDiff: null, commitDiffLoading: true });
      try {
        const diff = await api.commitFileDiff(state.summary.root, selectedCommit, path);
        if (get().commitFile === path && get().selectedCommit === selectedCommit) {
          set({ commitDiff: diff });
        }
      } catch (err) {
        toast("error", errorText(err));
      } finally {
        if (get().commitFile === path) set({ commitDiffLoading: false });
      }
    },

    closeCommit: () =>
      set({
        selectedCommit: null,
        commitDetails: null,
        commitFile: null,
        commitDiff: null,
      }),

    // internal helper used by stage/unstage
    refreshDiff: async () => {
      const { state, selected } = get();
      if (!state || !selected) return;
      try {
        const diff = await api.fileDiff(
          state.summary.root,
          selected.path,
          selected.staged,
        );
        set({ diff });
      } catch {
        set({ diff: null });
      }
    },
  };
});

useStore.subscribe((state, previous) => {
  if (state.agent === previous.agent) return;
  const root = state.state?.summary.root;
  if (!root || state.agent.length === 0) return;
  scheduleAgentSave(root, state.agent);
});
