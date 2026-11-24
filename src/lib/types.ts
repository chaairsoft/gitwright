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
  | "noop";

export interface PlannedStep {
  kind: StepKind;
  name?: string;
  from?: string | null;
  message?: string;
  branch?: string | null;
  reason?: string;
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
