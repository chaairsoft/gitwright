import { invoke } from "@tauri-apps/api/core";
import type {
  AuditEntry,
  CommitResult,
  DiffPayload,
  GhStatus,
  MergeStrategy,
  Plan,
  PlanResult,
  PlannedStep,
  PrDraft,
  PrRef,
  PrSpec,
  PullRequest,
  PullsFilter,
  ReleaseSpec,
  RepoState,
  Settings,
  StashEntry,
} from "./types";

const call = <T>(cmd: string, args?: Record<string, unknown>) =>
  invoke<T>(cmd, args);

export const api = {
  openRepo: (path: string) => call<RepoState>("open_repo", { path }),
  refresh: (repo: string) => call<RepoState>("refresh", { repo }),
  listRecent: () => call<Settings>("get_settings"),
  fileDiff: (repo: string, file: string, staged: boolean) =>
    call<DiffPayload>("file_diff", { repo, file, staged }),
  stage: (repo: string, paths: string[]) =>
    call<RepoState>("stage", { repo, paths }),
  unstage: (repo: string, paths: string[]) =>
    call<RepoState>("unstage", { repo, paths }),
  commit: (repo: string, message: string, amend: boolean, overrideProtected: boolean) =>
    call<CommitResult>("commit", { repo, message, amend, overrideProtected }),
  createBranch: (repo: string, name: string, checkout: boolean) =>
    call<RepoState>("create_branch", { repo, name, checkout }),
  switchBranch: (repo: string, name: string) =>
    call<RepoState>("switch_branch", { repo, name }),
  deleteBranch: (repo: string, name: string) =>
    call<RepoState>("delete_branch", { repo, name }),
  push: (repo: string, remote: string, branch: string, setUpstream: boolean) =>
    call<RepoState>("push", { repo, remote, branch, setUpstream }),
  pull: (repo: string) => call<RepoState>("pull", { repo }),
  generateCommitMessage: (repo: string, useStaged: boolean) =>
    call<string>("generate_commit_message", { repo, useStaged }),
  plan: (repo: string, intent: string) => call<Plan>("plan", { repo, intent }),
  executePlan: (repo: string, steps: PlannedStep[], allowProtected: boolean) =>
    call<PlanResult>("execute_plan", { repo, steps, allowProtected }),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) =>
    call<Settings>("save_settings", { settings }),
  testLlm: (baseUrl: string, model: string, apiKey: string) =>
    call<string>("test_llm", { baseUrl, model, apiKey }),
  ghStatus: (repo: string) => call<GhStatus>("gh_status", { repo }),
  listPrs: (repo: string, state: PullsFilter) =>
    call<PullRequest[]>("list_prs", { repo, state }),
  createPr: (repo: string, spec: PrSpec) =>
    call<PrRef>("create_pr", { repo, spec }),
  mergePr: (
    repo: string,
    number: number,
    strategy: MergeStrategy,
    deleteBranch: boolean,
  ) => call<void>("merge_pr", { repo, number, strategy, deleteBranch }),
  createRelease: (repo: string, spec: ReleaseSpec) =>
    call<PrRef>("create_release", { repo, spec }),
  fetch: (repo: string) => call<RepoState>("fetch", { repo }),
  discard: (repo: string, paths: string[]) =>
    call<RepoState>("discard", { repo, paths }),
  applyPatch: (repo: string, path: string, patch: string, reverse: boolean) =>
    call<RepoState>("apply_patch", { repo, path, patch, reverse }),
  stashList: (repo: string) => call<StashEntry[]>("stash_list", { repo }),
  stashPush: (repo: string, message: string | null) =>
    call<RepoState>("stash_push", { repo, message }),
  stashApply: (repo: string, index: number) =>
    call<RepoState>("stash_apply", { repo, index }),
  stashPop: (repo: string, index: number) =>
    call<RepoState>("stash_pop", { repo, index }),
  stashDrop: (repo: string, index: number) =>
    call<RepoState>("stash_drop", { repo, index }),
  generatePrDescription: (repo: string, base: string, head: string) =>
    call<PrDraft>("generate_pr_description", { repo, base, head }),
  generateReleaseNotes: (repo: string, fromTag: string | null) =>
    call<string>("generate_release_notes", { repo, fromTag }),
  auditTail: (limit = 100) => call<AuditEntry[]>("audit_tail", { limit }),
};

export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}
