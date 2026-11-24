import { invoke } from "@tauri-apps/api/core";
import type {
  CommitResult,
  DiffPayload,
  Plan,
  PlanResult,
  PlannedStep,
  RepoState,
  Settings,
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
};

export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}
