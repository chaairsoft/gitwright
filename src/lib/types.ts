export interface RepoSummary {
  root: string;
  name: string;
  branch: string;
  detached: boolean;
  head: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  remotes: string[];
  remoteUrl: string | null;
  defaultRemote: string;
  protectedBranch: boolean;
  hasCommits: boolean;
}

export interface FileStatus {
  path: string;
  origPath: string | null;
  index: string;
  worktree: string;
  staged: boolean;
  unstaged: boolean;
  untracked: boolean;
  conflicted: boolean;
}

export interface BranchInfo {
  name: string;
  isHead: boolean;
  upstream: string | null;
  lastCommit: string;
  subject: string;
}

export interface CommitInfo {
  id: string;
  shortId: string;
  summary: string;
  author: string;
  time: number;
}

export interface RepoState {
  summary: RepoSummary;
  files: FileStatus[];
  branches: BranchInfo[];
  commits: CommitInfo[];
}

export interface DiffPayload {
  path: string;
  patch: string;
  binary: boolean;
  additions: number;
  deletions: number;
  truncated: boolean;
}

export interface CommitResult {
  oid: string;
  state: RepoState;
}

export interface Settings {
  baseUrl: string;
  model: string;
  apiKey: string;
  protectMain: boolean;
  recentRepos: RecentRepo[];
  hasApiKey: boolean;
  keyStorage: string;
}

export interface RecentRepo {
  path: string;
  name: string;
  lastOpened: number;
}

export type StepKind =
  | "createBranch"
  | "switchBranch"
  | "commit"
  | "push"
  | "openPullRequest"
  | "noop";

export interface PlannedStep {
  kind: StepKind;
  name?: string;
  from?: string | null;
  message?: string;
  branch?: string | null;
  reason?: string;
  title?: string;
  body?: string;
  base?: string | null;
  draft?: boolean;
}

export interface Plan {
  rationale: string;
  steps: PlannedStep[];
}

export interface PlanResult {
  log: string[];
  state: RepoState;
  error: string | null;
}

export interface PromptSuggestion {
  intent: string;
  label: string;
}

export interface GhStatus {
  installed: boolean;
  authenticated: boolean;
  version: string | null;
  account: string | null;
  message: string;
}

export interface PullRequest {
  number: number;
  title: string;
  state: string;
  draft: boolean;
  head: string;
  base: string;
  url: string;
  author: string;
  updatedAt: string;
  review: string | null;
  mergeable: string | null;
}

export type PullsFilter = "open" | "closed" | "merged" | "all";

export type MergeStrategy = "squash" | "merge" | "rebase";

export interface PrSpec {
  title: string;
  body: string;
  base: string;
  head: string;
  draft: boolean;
}

export interface PrRef {
  url: string;
  number: number | null;
}

export interface ReleaseSpec {
  tag: string;
  title: string;
  notes: string;
  draft: boolean;
  prerelease: boolean;
  target: string | null;
}

export interface StashEntry {
  index: number;
  refName: string;
  oid: string;
  message: string;
}

export interface PrDraft {
  title: string;
  body: string;
}

export interface AuditEntry {
  ts: number;
  action: string;
  ok: boolean;
  detail: string;
  error: string | null;
}
