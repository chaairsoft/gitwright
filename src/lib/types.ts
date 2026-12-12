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
  defaultBranch: string;
  protectedBranch: boolean;
  hasCommits: boolean;
  /** A merge is in progress (MERGE_HEAD exists). */
  merging: boolean;
  mergeMessage: string | null;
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

export interface DirEntry {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
}

export type UpdateCheckResult =
  | { status: "current" }
  | { status: "unpublished" }
  | {
      status: "available";
      version: string;
      notes: string;
      date: string | null;
      size: number | null;
      cached: boolean;
    };

export interface UpdateReady {
  version: string;
}

export type UpdateProgress =
  | { event: "started"; contentLength?: number }
  | { event: "progress"; chunkLength: number }
  | { event: "finished" };

export interface NewRepository {
  name: string;
  owner: string;
  description: string;
  private: boolean;
}

export interface PublishResult {
  url: string;
  state: RepoState;
}

export interface DirListing {
  entries: DirEntry[];
  total: number;
  truncated: boolean;
}

export interface FileText {
  path: string;
  text: string;
  size: number;
  binary: boolean;
  truncated: boolean;
}

export interface RemoteRef {
  remote: string;
  branch: string;
  lastCommit: string;
  subject: string;
  /** A local branch with the same name already exists. */
  hasLocal: boolean;
}

export interface CommitInfo {
  id: string;
  shortId: string;
  summary: string;
  author: string;
  time: number;
  /** Not reachable from the upstream branch yet. */
  ahead: boolean;
}

export interface RepoState {
  summary: RepoSummary;
  files: FileStatus[];
  branches: BranchInfo[];
  remoteBranches: RemoteRef[];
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

export interface MergeOutcome {
  state: RepoState;
  /** The merged branch was removed afterwards. */
  deleted: boolean;
  /** Non-zero when the merge stopped on conflicts and is left in progress. */
  conflicts: number;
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
  saveAgentHistory: boolean;
  agentGithubContext: boolean;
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
  | "stageAll"
  | "commit"
  | "push"
  | "fetch"
  | "pull"
  | "createTag"
  | "pushTag"
  | "createRelease"
  | "publishRelease"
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
  tag?: string;
  notes?: string;
  prerelease?: boolean;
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

export interface NewPullRequest {
  title: string;
  body: string;
  base: string;
  head: string;
  draft: boolean;
}

export interface PullRequestLink {
  url: string;
  number: number | null;
}

export interface ReleaseLink {
  url: string;
}

export interface NewRelease {
  tag: string;
  title: string;
  notes: string;
  draft: boolean;
  prerelease: boolean;
  target: string | null;
}

export interface ReleaseAsset {
  id: number;
  name: string;
  size: number;
  downloadUrl: string;
  contentType: string | null;
  downloadCount: number;
}

export type AssetProgress =
  | { event: "started"; total: number | null }
  | { event: "progress"; received: number; total: number | null }
  | { event: "finished"; path: string };

export interface ReleaseSample {
  line: number;
  before: string;
  after: string;
}

export interface ReleaseChange {
  path: string;
  kind: string;
  current: string;
  count: number;
  samples: ReleaseSample[];
  selected: boolean;
  note: string | null;
}

export interface ReleaseWarning {
  code: string;
  detail: string | null;
}

export interface VersionSuggestions {
  patch: string;
  minor: string;
  major: string;
}

export interface ReleasePreview {
  currentVersion: string | null;
  detectedVersion: string | null;
  version: string;
  suggestedVersion: string | null;
  suggestions: VersionSuggestions | null;
  changes: ReleaseChange[];
  warnings: ReleaseWarning[];
}

export interface WorkflowStep {
  number: number;
  name: string;
  status: string;
  conclusion: string | null;
  startedAt: string | null;
  completedAt: string | null;
}

export interface WorkflowJob {
  id: number;
  name: string;
  status: string;
  conclusion: string | null;
  startedAt: string | null;
  completedAt: string | null;
  htmlUrl: string;
  steps: WorkflowStep[];
}

export interface WorkflowRun {
  id: number;
  workflowId: number;
  name: string;
  displayTitle: string;
  event: string;
  status: string;
  conclusion: string | null;
  headBranch: string | null;
  headSha: string;
  runNumber: number;
  runAttempt: number;
  htmlUrl: string;
  createdAt: string;
  updatedAt: string;
  actor: string | null;
  path: string;
}

export interface WorkflowArtifact {
  id: number;
  name: string;
  sizeInBytes: number;
  expired: boolean;
  createdAt: string;
  archiveDownloadUrl: string;
}

export type ArtifactProgress =
  | { event: "started"; total: number | null }
  | { event: "progress"; received: number; total: number | null }
  | { event: "finished"; path: string };

export interface PendingDeployment {
  environmentId: number;
  environmentName: string;
  currentUserCanApprove: boolean;
  waitTimer: number | null;
}

export interface WorkflowRunDetails {
  run: WorkflowRun;
  jobs: WorkflowJob[];
}

export interface WorkflowRunsPage {
  totalCount: number;
  runs: WorkflowRun[];
}

export interface WorkflowSummary {
  id: number;
  name: string;
  path: string;
  state: string;
}

export interface ReleaseSummary {
  tagName: string;
  name: string;
  draft: boolean;
  prerelease: boolean;
  htmlUrl: string;
  publishedAt: string | null;
}

export interface ReleaseDetails {
  id: number;
  tagName: string;
  name: string;
  body: string;
  htmlUrl: string;
  draft: boolean;
  prerelease: boolean;
  publishedAt: string | null;
  author: string | null;
  assets: ReleaseAsset[];
}

export interface StashEntry {
  index: number;
  refName: string;
  oid: string;
  message: string;
}

export interface PullRequestDraft {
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

export interface ReflogEntry {
  index: number;
  selector: string;
  oid: string;
  shortOid: string;
  action: string;
  subject: string;
}

export interface TagInfo {
  name: string;
  shortOid: string;
  /** Full SHA of the tagged commit. */
  commitOid: string;
  subject: string;
  /** true when the tag exists on the default remote; null when unknown */
  onRemote: boolean | null;
}

export interface RemoteInfo {
  name: string;
  url: string;
}

export interface GitHubAccount {
  host: string;
  login: string;
  name: string | null;
  url: string | null;
  avatarUrl: string | null;
}

export interface DeviceCode {
  deviceCode: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
}

export type DevicePoll =
  | { status: "pending"; interval: number }
  | { status: "slowDown"; interval: number }
  | { status: "ready"; account: GitHubAccount }
  | { status: "expired" }
  | { status: "denied" };

export interface GitHubRemote {
  remote: string;
  /** Credentials are stripped in Rust before this reaches the interface. */
  url: string;
  host: string;
  owner: string;
  repo: string;
  hasToken: boolean;
  /** "keychain" | "file" | "none" */
  tokenStorage: string;
}

export interface FileStat {
  path: string;
  additions: number;
  deletions: number;
}

export interface CompareResult {
  base: string;
  head: string;
  ahead: number;
  behind: number;
  commits: CommitInfo[];
  files: FileStat[];
  additions: number;
  deletions: number;
}

export interface ChatTurn {
  role: "user" | "assistant";
  content: string;
}

export interface CheckInfo {
  name: string;
  state: string;
}

export interface ReviewInfo {
  author: string;
  state: string;
  body: string;
  submittedAt: string;
}

export interface PullRequestCommit {
  oid: string;
  shortOid: string;
  headline: string;
  author: string;
}

export interface PullRequestFile {
  path: string;
  additions: number;
  deletions: number;
}

export interface PullRequestDetails {
  number: number;
  title: string;
  body: string;
  state: string;
  draft: boolean;
  head: string;
  base: string;
  url: string;
  author: string;
  createdAt: string;
  updatedAt: string;
  additions: number;
  deletions: number;
  changedFiles: number;
  review: string | null;
  mergeable: string | null;
  checks: CheckInfo[];
  reviews: ReviewInfo[];
  commits: PullRequestCommit[];
  files: PullRequestFile[];
}

export type ReviewVerdict = "approve" | "requestChanges" | "comment";

export interface BlameLine {
  oid: string;
  shortOid: string;
  author: string;
  authorTime: number;
  summary: string;
  lineNo: number;
  content: string;
}

export interface BlameResult {
  path: string;
  revision: string | null;
  lines: BlameLine[];
  truncated: boolean;
  binary: boolean;
}

export interface DiagnosticsInfo {
  app: string;
  git: string;
  os: string;
  arch: string;
  gitFound: boolean;
  /** apt | dnf | pacman | zypper | winget | brew | "" */
  packageManager: string;
}

export interface GitIdentity {
  globalName: string;
  globalEmail: string;
  localName: string;
  localEmail: string;
  effectiveName: string;
  effectiveEmail: string;
  hasRepo: boolean;
}

export interface GitHelperInfo {
  origin: string;
  target: string | null;
  command: string;
  /** gh | store | cache | manager | osxkeychain | libsecret | custom | reset | other */
  kind: string;
  active: boolean;
}

export interface GitSshAgent {
  socket: boolean;
  identities: number;
  reachable: boolean;
}

export interface GitAuthInfo {
  gitVersion: string | null;
  helpers: GitHelperInfo[];
  githubHelper: string | null;
  githubHelperKind: string | null;
  httpsReady: boolean;
  credentialFile: boolean;
  ssh: GitSshAgent;
  /** https | ssh | none */
  recommended: string;
}

/** One entry from a provider's GET /models response. */
export interface LlmModel {
  id: string;
  name: string;
}

/** What GitHub reports about the open repository's visibility. */
export interface RepositoryVisibility {
  private: boolean;
  /** "public" | "private" | "internal" */
  visibility: string;
  url: string;
}

/** The account behind the stored token, with scopes and quota from GitHub. */
export interface RateLimitPool {
  limit: number;
  used: number;
  remaining: number;
  /** Unix seconds. */
  reset: number;
}

export interface GitHubRates {
  core: RateLimitPool;
  graphql: RateLimitPool | null;
}

export interface GitHubSession {
  host: string;
  login: string;
  name: string | null;
  url: string | null;
  avatarUrl: string | null;
  scopes: string[];
  /** "keychain" | "file" | "none" */
  storage: string;
  rates: GitHubRates;
}

export interface GitAuthTest {
  ok: boolean;
  target: string;
  branchCount: number;
  detail: string;
}

export interface CommitFile {
  path: string;
  additions: number;
  deletions: number;
}

export interface CommitDetails {
  oid: string;
  shortOid: string;
  author: string;
  authorEmail: string;
  authorTime: number;
  committer: string;
  committerTime: number;
  subject: string;
  body: string;
  parents: string[];
  files: CommitFile[];
  additions: number;
  deletions: number;
  isMerge: boolean;
}

export interface RemoteBranch {
  name: string;
  oid: string;
}
