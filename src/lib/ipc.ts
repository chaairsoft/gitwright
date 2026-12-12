import { Channel, invoke } from "@tauri-apps/api/core";
import { translate, type MessageKey } from "./i18n";
import { usePrefs } from "./prefs";
import type {
  AuditEntry,
  BlameResult,
  ChatTurn,
  CommitDetails,
  CommitInfo,
  DeviceCode,
  DevicePoll,
  DiagnosticsInfo,
  GitHubAccount,
  GitAuthInfo,
  GitAuthTest,
  GitIdentity,
  CommitResult,
  CompareResult,
  DiffPayload,
  DirListing,
  FileText,
  MergeStrategy,
  MergeOutcome,
  Plan,
  PlanResult,
  PlannedStep,
  PullRequestDetails,
  PullRequestDraft,
  ReflogEntry,
  AssetProgress,
  ReleaseDetails,
  ReleaseLink,
  ReleasePreview,
  ReleaseSummary,
  ArtifactProgress,
  WorkflowArtifact,
  WorkflowRun,
  WorkflowRunDetails,
  WorkflowRunsPage,
  WorkflowSummary,
  PendingDeployment,
  RemoteBranch,
  GitHubRemote,
  GitHubRates,
  RepositoryVisibility,
  GitHubSession,
  LlmModel,
  ReviewVerdict,
  RemoteInfo,
  PublishResult,
  NewRepository,
  TagInfo,
  PullRequestLink,
  NewPullRequest,
  PullRequest,
  PullsFilter,
  NewRelease,
  RepoState,
  Settings,
  StashEntry,
  UpdateCheckResult,
  UpdateProgress,
  UpdateReady,
} from "./types";

const call = <T>(cmd: string, args?: Record<string, unknown>) =>
  invoke<T>(cmd, args);

export const api = {
  openRepo: (path: string) => call<RepoState>("open_repo", { path }),
  initRepo: (path: string) => call<RepoState>("init_repo", { path }),
  cloneRepo: (
    url: string,
    destination: string,
    depth: number | null,
    branch: string | null,
    onProgress: Channel<string>,
  ) => call<RepoState>("clone_repo", { url, destination, depth, branch, onProgress }),
  cancelClone: () => call<void>("cancel_clone"),
  remoteBranches: (url: string) =>
    call<RemoteBranch[]>("remote_branches", { url }),
  githubOwners: (host: string) => call<string[]>("github_owners", { host }),
  publishRepository: (repo: string, host: string, spec: NewRepository) =>
    call<PublishResult>("publish_repository", { repo, host, spec }),
  updaterReady: () => call<boolean>("updater_ready"),
  checkUpdate: () => call<UpdateCheckResult>("check_update"),
  downloadUpdate: (onEvent: Channel<UpdateProgress>) =>
    call<UpdateReady>("download_update", { onEvent }),
  installDownloaded: () => call<void>("install_downloaded"),
  cancelUpdate: () => call<void>("cancel_update"),
  refresh: (repo: string) => call<RepoState>("refresh", { repo }),
  unwatchRepo: () => call<void>("unwatch_repo"),
  listRecent: () => call<Settings>("get_settings"),
  fileDiff: (repo: string, file: string, staged: boolean) =>
    call<DiffPayload>("file_diff", { repo, file, staged }),
  listDir: (repo: string, path: string | null, showIgnored: boolean) =>
    call<DirListing>("list_dir", { repo, path, showIgnored }),
  readFile: (repo: string, path: string) =>
    call<FileText>("read_file", { repo, path }),
  openRepoPath: (repo: string, path: string) =>
    call<void>("open_repo_path", { repo, path }),
  writeFile: (repo: string, path: string, text: string) =>
    call<RepoState>("write_file", { repo, path, text }),
  createDir: (repo: string, path: string) =>
    call<RepoState>("create_dir", { repo, path }),
  renamePath: (repo: string, from: string, to: string) =>
    call<RepoState>("rename_path", { repo, from, to }),
  deletePath: (repo: string, path: string) =>
    call<RepoState>("delete_path", { repo, path }),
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
  checkoutRemoteBranch: (repo: string, remote: string, branch: string) =>
    call<RepoState>("checkout_remote_branch", { repo, remote, branch }),
  mergeBranch: (
    repo: string,
    name: string,
    noFf: boolean,
    message: string | null,
    deleteBranch: boolean,
  ) => call<MergeOutcome>("merge_branch", { repo, name, noFf, message, deleteBranch }),
  abortMerge: (repo: string) => call<RepoState>("abort_merge", { repo }),
  resolveConflict: (repo: string, path: string, side: "ours" | "theirs") =>
    call<RepoState>("resolve_conflict", { repo, path, side }),
  renameBranch: (repo: string, from: string, to: string) =>
    call<RepoState>("rename_branch", { repo, from, to }),
  deleteRemoteBranch: (repo: string, remote: string, branch: string) =>
    call<RepoState>("delete_remote_branch", { repo, remote, branch }),
  pushTag: (repo: string, remote: string, tag: string) =>
    call<RepoState>("push_tag", { repo, remote, tag }),
  deleteBranch: (repo: string, name: string, force: boolean) =>
    call<RepoState>("delete_branch", { repo, name, force }),
  push: (repo: string, remote: string, branch: string, setUpstream: boolean) =>
    call<RepoState>("push", { repo, remote, branch, setUpstream }),
  pull: (repo: string) => call<RepoState>("pull", { repo }),
  generateCommitMessage: (repo: string, useStaged: boolean, onDelta: Channel<string>) =>
    call<string>("generate_commit_message", { repo, useStaged, onDelta }),
  plan: (
    repo: string,
    intent: string,
    history: ChatTurn[] = [],
    onDelta?: Channel<string>,
  ) => call<Plan>("plan", { repo, intent, history, onDelta }),
  explain: (
    repo: string,
    question: string,
    history: ChatTurn[] = [],
    onDelta?: Channel<string>,
  ) => call<string>("explain", { repo, question, history, onDelta }),
  executePlan: (
    repo: string,
    steps: PlannedStep[],
    allowProtected: boolean,
    allowPublish: boolean,
  ) =>
    call<PlanResult>("execute_plan", {
      repo,
      steps,
      allowProtected,
      allowPublish,
    }),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) =>
    call<Settings>("save_settings", { settings }),
  removeRecentRepo: (path: string) =>
    call<Settings>("remove_recent_repo", { path }),
  clearRecentRepos: () => call<Settings>("clear_recent_repos"),
  testLlm: (baseUrl: string, model: string, apiKey: string) =>
    call<string>("test_llm", { baseUrl, model, apiKey }),
  listLlmModels: (baseUrl: string, apiKey: string, modelsUrl?: string) =>
    call<LlmModel[]>("list_llm_models", { baseUrl, apiKey, modelsUrl: modelsUrl ?? null }),
  listPullRequests: (repo: string, state: PullsFilter) =>
    call<PullRequest[]>("list_pull_requests", { repo, state }),
  createPullRequest: (repo: string, spec: NewPullRequest) =>
    call<PullRequestLink>("create_pull_request", { repo, spec }),
  mergePullRequest: (
    repo: string,
    number: number,
    strategy: MergeStrategy,
    deleteBranch: boolean,
  ) => call<void>("merge_pull_request", { repo, number, strategy, deleteBranch }),
  createRelease: (repo: string, spec: NewRelease) =>
    call<ReleaseLink>("create_release", { repo, spec }),
  releaseByTag: (repo: string, tag: string) =>
    call<ReleaseDetails | null>("release_by_tag", { repo, tag }),
  listReleases: (repo: string) =>
    call<ReleaseSummary[]>("list_releases", { repo }),
  actionsRuns: (
    repo: string,
    options: {
      workflowId?: number | null;
      branch?: string | null;
      event?: string | null;
      status?: string | null;
      actor?: string | null;
      headSha?: string | null;
      page?: number;
      perPage?: number;
    } = {},
  ) =>
    call<WorkflowRunsPage>("actions_runs", {
      repo,
      workflowId: options.workflowId ?? null,
      branch: options.branch ?? null,
      event: options.event ?? null,
      status: options.status ?? null,
      actor: options.actor ?? null,
      headSha: options.headSha ?? null,
      page: options.page ?? null,
      perPage: options.perPage ?? null,
    }),
  actionsWorkflows: (repo: string) =>
    call<WorkflowSummary[]>("actions_workflows", { repo }),
  actionsArtifacts: (repo: string, runId: number) =>
    call<WorkflowArtifact[]>("actions_artifacts", { repo, runId }),
  actionsDownloadArtifact: (
    repo: string,
    artifactId: number,
    destination: string,
    onEvent: Channel<ArtifactProgress>,
  ) =>
    call<void>("actions_download_artifact", {
      repo,
      artifactId,
      destination,
      onEvent,
    }),
  actionsDownloadLogs: (
    repo: string,
    runId: number,
    destination: string,
    onEvent: Channel<ArtifactProgress>,
  ) =>
    call<void>("actions_download_logs", {
      repo,
      runId,
      destination,
      onEvent,
    }),
  actionsCancelDownload: () => call<void>("actions_cancel_download"),
  actionsDispatch: (
    repo: string,
    workflowId: number,
    gitRef: string,
    inputs: Record<string, string> | null,
  ) =>
    call<void>("actions_dispatch", {
      repo,
      workflowId,
      gitRef,
      inputs,
    }),
  actionsRerunJob: (repo: string, jobId: number) =>
    call<void>("actions_rerun_job", { repo, jobId }),
  actionsPendingDeployments: (repo: string, runId: number) =>
    call<PendingDeployment[]>("actions_pending_deployments", { repo, runId }),
  actionsReviewDeployments: (
    repo: string,
    runId: number,
    environmentIds: number[],
    state: "approved" | "rejected",
    comment: string,
  ) =>
    call<void>("actions_review_deployments", {
      repo,
      runId,
      environmentIds,
      state,
      comment,
    }),
  actionsRun: (repo: string, runId: number) =>
    call<WorkflowRunDetails>("actions_run", { repo, runId }),
  actionsCancel: (repo: string, runId: number) =>
    call<void>("actions_cancel", { repo, runId }),
  actionsRerun: (repo: string, runId: number) =>
    call<void>("actions_rerun", { repo, runId }),
  actionsRerunFailed: (repo: string, runId: number) =>
    call<void>("actions_rerun_failed", { repo, runId }),
  publishRelease: (repo: string, tag: string, confirm: boolean) =>
    call<ReleaseLink>("publish_release", { repo, tag, confirm }),
  releasePreview: (
    repo: string,
    current: string | null,
    version: string | null,
    date: string,
    includeOther: boolean,
  ) =>
    call<ReleasePreview>("release_preview", {
      repo,
      current,
      version,
      date,
      includeOther,
    }),
  releaseApply: (
    repo: string,
    current: string | null,
    version: string,
    date: string,
    paths: string[],
  ) =>
    call<string[]>("release_apply", {
      repo,
      current,
      version,
      date,
      paths,
    }),
  downloadReleaseAsset: (
    repo: string,
    assetId: number,
    destination: string,
    onEvent: Channel<AssetProgress>,
  ) =>
    call<void>("download_release_asset", {
      repo,
      assetId,
      destination,
      onEvent,
    }),
  cancelReleaseDownload: () => call<void>("cancel_release_download"),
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
  generatePullRequestDescription: (
    repo: string,
    base: string,
    head: string,
    onDelta: Channel<string>,
  ) => call<PullRequestDraft>("generate_pull_request_description", { repo, base, head, onDelta }),
  generateReleaseNotes: (
    repo: string,
    fromTag: string | null,
    onDelta: Channel<string>,
  ) => call<string>("generate_release_notes", { repo, fromTag, onDelta }),
  cancelLlm: () => call<void>("cancel_llm"),
  cancelGit: () => call<void>("cancel_git"),
  auditTail: (limit = 100) => call<AuditEntry[]>("audit_tail", { limit }),
  diagnostics: () => call<DiagnosticsInfo>("diagnostics"),
  githubRemotes: (repo: string) =>
    call<GitHubRemote[]>("github_remotes", { repo }),
  loadAgentHistory: (repo: string) =>
    call<unknown[]>("load_agent_history", { repo }),
  saveAgentHistory: (repo: string, messages: unknown[]) =>
    call<void>("save_agent_history", { repo, messages }),
  clearAgentHistory: (repo: string) =>
    call<void>("clear_agent_history", { repo }),
  clearAllAgentHistory: () => call<number>("clear_all_agent_history"),
  githubLoginAvailable: () => call<boolean>("github_login_available"),
  startGitHubLogin: () => call<DeviceCode>("start_github_login"),
  pollGitHubLogin: (deviceCode: string) =>
    call<DevicePoll>("poll_github_login", { deviceCode }),
  saveGitHubToken: (host: string, token: string) =>
    call<void>("save_github_token", { host, token }),
  clearGitHubToken: (host: string) =>
    call<void>("clear_github_token", { host }),
  verifyGitHubToken: (host: string, token: string) =>
    call<GitHubAccount>("verify_github_token", { host, token }),
  githubAccount: (host: string) =>
    call<GitHubAccount>("github_account", { host }),
  githubSession: (host: string) =>
    call<GitHubSession | null>("github_session", { host }),
  githubRates: (host: string) => call<GitHubRates>("github_rates", { host }),
  githubRepositoryVisibility: (repo: string) =>
    call<RepositoryVisibility | null>("github_repository_visibility", { repo }),
  gitIdentity: (repo: string | null) =>
    call<GitIdentity>("git_identity", { repo }),
  setGitIdentity: (
    repo: string | null,
    scope: "global" | "local",
    name: string,
    email: string,
  ) => call<GitIdentity>("set_git_identity", { repo, scope, name, email }),
  pullRequestDetails: (repo: string, number: number) =>
    call<PullRequestDetails>("pull_request_details", { repo, number }),
  reviewPullRequest: (
    repo: string,
    number: number,
    verdict: ReviewVerdict,
    body: string,
  ) => call<void>("review_pull_request", { repo, number, verdict, body }),
  setPullRequestDraft: (repo: string, number: number, draft: boolean) =>
    call<void>("set_pull_request_draft", { repo, number, draft }),
  setPullRequestState: (repo: string, number: number, action: "close" | "reopen") =>
    call<void>("set_pull_request_state", { repo, number, action }),
  editPullRequest: (
    repo: string,
    number: number,
    title: string | null,
    body: string | null,
  ) => call<void>("edit_pull_request", { repo, number, title, body }),
  setPullRequestAutoMerge: (
    repo: string,
    number: number,
    strategy: MergeStrategy,
    enabled: boolean,
    deleteBranch: boolean,
  ) =>
    call<void>("set_pull_request_auto_merge", {
      repo,
      number,
      strategy,
      enabled,
      deleteBranch,
    }),
  reflog: (repo: string, limit = 60) =>
    call<ReflogEntry[]>("reflog", { repo, limit }),
  undoLastCommit: (repo: string, confirm: boolean) =>
    call<RepoState>("undo_last_commit", { repo, confirm }),
  branchFrom: (repo: string, name: string, oid: string) =>
    call<RepoState>("branch_from", { repo, name, oid }),
  listTags: (repo: string) => call<TagInfo[]>("list_tags", { repo }),
  createTag: (repo: string, name: string, message: string | null, target: string | null) =>
    call<RepoState>("create_tag", { repo, name, message, target }),
  deleteTag: (repo: string, name: string, confirm: boolean) =>
    call<RepoState>("delete_tag", { repo, name, confirm }),
  listRemotes: (repo: string) => call<RemoteInfo[]>("list_remotes", { repo }),
  remoteAdd: (repo: string, name: string, url: string) =>
    call<RepoState>("remote_add", { repo, name, url }),
  remoteSetUrl: (repo: string, name: string, url: string) =>
    call<RepoState>("remote_set_url", { repo, name, url }),
  remoteRemove: (repo: string, name: string) =>
    call<RepoState>("remote_remove", { repo, name }),
  compareBranches: (repo: string, base: string, head: string) =>
    call<CompareResult>("compare_branches", { repo, base, head }),
  fileHistory: (repo: string, path: string, limit = 50) =>
    call<CommitInfo[]>("file_history", { repo, path, limit }),
  searchCommits: (repo: string, query: string, limit = 50) =>
    call<CommitInfo[]>("search_commits", { repo, query, limit }),
  blame: (repo: string, path: string, rev: string | null) =>
    call<BlameResult>("blame", { repo, path, rev }),
  commitDetails: (repo: string, oid: string) =>
    call<CommitDetails>("commit_details", { repo, oid }),
  commitFileDiff: (repo: string, oid: string, path: string) =>
    call<DiffPayload>("commit_file_diff", { repo, oid, path }),
  gitAuthInfo: () => call<GitAuthInfo>("git_auth_info"),
  gitAuthTest: (url: string) => call<GitAuthTest>("git_auth_test", { url }),
};


/**
 * Turns a rejected command into text the user can act on.
 *
 * Rust commands reject with `{ code, detail }`; `code` maps to an
 * `error.<code>` translation, and `detail` is kept as the fallback. Errors from
 * JS plugins (for example the updater) arrive as plain Error objects.
 */
export function errorText(error: unknown): string {
  const lang = usePrefs.getState().lang;

  if (error && typeof error === "object") {
    const data = error as { code?: unknown; detail?: unknown; message?: unknown };

    if (typeof data.code === "string") {
      if (data.code !== "unknown" && data.code !== "message") {
        const key = `error.${data.code}` as MessageKey;
        const text = translate(lang, key);
        if (text !== key) return text;
      }
      if (typeof data.detail === "string" && data.detail.trim()) return data.detail;
      return translate(lang, "error.unknown");
    }

    if (typeof data.message === "string") return data.message;
  }

  if (typeof error === "string") return error;
  return String(error);
}

/** Builds a Tauri channel that forwards streamed text to the UI. */
export function textChannel(onText: (delta: string) => void) {
  const channel = new Channel<string>();
  channel.onmessage = onText;
  return channel;
}

/** A channel that discards deltas, for calls where streaming is not displayed. */
export function silentChannel() {
  const channel = new Channel<string>();
  channel.onmessage = () => undefined;
  return channel;
}

/** The stable error code from Rust, or null for plain JS errors. */
export function errorCode(error: unknown): string | null {
  if (error && typeof error === "object" && "code" in error) {
    const code = (error as { code: unknown }).code;
    return typeof code === "string" ? code : null;
  }
  return null;
}
