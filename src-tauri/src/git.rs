//! Git engine.
//!
//! Design rules (do not break these):
//!  * Never invoke a shell. `git` is always started with an argv array, so
//!    user- or model-provided strings can never be interpreted as commands.
//!  * Paths are validated to stay inside the repository before being passed on.
//!  * Ref names are validated with `git check-ref-format`.
//!  * Hooks are never skipped (`--no-verify` is not used).
use base64::Engine as _;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

const CMD_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_PATCH_CHARS: usize = 400_000;

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("{0}")]
    Message(String),
    #[error("git failed: {0}")]
    Failed(String),
}

pub type GResult<T> = Result<T, GitError>;

fn msg<T>(s: impl Into<String>) -> GResult<T> {
    Err(GitError::Message(s.into()))
}

/// Git reports a missing name or email deep inside its output. The app can say
/// where to fix it instead of echoing "Committer identity unknown".
fn identity_hint(text: &str) -> Option<String> {
    let missing = text.contains("Committer identity unknown")
        || text.contains("empty ident name")
        || text.contains("unable to auto-detect email address");
    missing.then(|| {
        "Git has no name or email for commits. Open Settings → Git identity, or run `git config --global user.name` and `user.email`."
            .to_string()
    })
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RepoSummary {
    pub root: String,
    pub name: String,
    pub branch: String,
    pub detached: bool,
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub remotes: Vec<String>,
    pub remote_url: Option<String>,
    pub default_remote: String,
    /// Branch the default remote points at (origin/HEAD), or main/master.
    pub default_branch: String,
    pub protected_branch: bool,
    pub has_commits: bool,
    /// A merge is in progress (MERGE_HEAD exists).
    pub merging: bool,
    /// Default message git prepared for the merge, e.g. "Merge branch 'x'".
    pub merge_message: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    pub path: String,
    pub orig_path: Option<String>,
    pub index: String,
    pub worktree: String,
    pub staged: bool,
    pub unstaged: bool,
    pub untracked: bool,
    pub conflicted: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub last_commit: String,
    pub subject: String,
}

/// A branch that exists on a remote, read from `refs/remotes/<remote>/<branch>`.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRef {
    pub remote: String,
    pub branch: String,
    pub last_commit: String,
    pub subject: String,
    /// A local branch with the same name already exists.
    pub has_local: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub id: String,
    pub short_id: String,
    pub summary: String,
    pub author: String,
    pub time: u64,
    /// Not reachable from the upstream branch yet.
    pub ahead: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RepoState {
    pub summary: RepoSummary,
    pub files: Vec<FileStatus>,
    pub branches: Vec<BranchInfo>,
    pub remote_branches: Vec<RemoteRef>,
    pub commits: Vec<CommitInfo>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiffPayload {
    pub path: String,
    pub patch: String,
    pub binary: bool,
    pub additions: usize,
    pub deletions: usize,
    pub truncated: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MergeOutcome {
    pub state: RepoState,
    /// The merged branch was removed afterwards (local only).
    pub deleted: bool,
    /// Non-zero when the merge stopped on conflicts and is left in progress.
    pub conflicts: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    pub oid: String,
    pub state: RepoState,
}

// ---------------------------------------------------------------------------
// Process helpers
// ---------------------------------------------------------------------------

struct RawOut {
    code: i32,
    stdout: String,
    stderr: String,
}

async fn run_raw(dir: &str, args: &[&str]) -> GResult<RawOut> {
    run_raw_timeout(dir, args, CMD_TIMEOUT).await
}

/// Bumped by `cancel_sync`; a running command notices the change and stops.
static SYNC_CANCEL: AtomicU64 = AtomicU64::new(0);

/// Stops the git process that is running right now, if any.
pub fn cancel_sync() {
    SYNC_CANCEL.fetch_add(1, Ordering::SeqCst);
}

async fn run_raw_timeout(dir: &str, args: &[&str], limit: Duration) -> GResult<RawOut> {
    run_timeout(dir, args, limit, None).await
}

/// Feeds `git check-ignore --stdin` without ever building a shell command.
async fn run_raw_input(dir: &str, args: &[&str], input: &[u8]) -> GResult<RawOut> {
    run_timeout(dir, args, CMD_TIMEOUT, Some(input.to_vec())).await
}

async fn run_timeout(
    dir: &str,
    args: &[&str],
    limit: Duration,
    input: Option<Vec<u8>>,
) -> GResult<RawOut> {
    run_timeout_env(dir, args, limit, input, &[]).await
}

async fn run_timeout_env(
    dir: &str,
    args: &[&str],
    limit: Duration,
    input: Option<Vec<u8>>,
    envs: &[(&str, String)],
) -> GResult<RawOut> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    for (key, value) in envs {
        cmd.env(key, value);
    }

    let mut child = match cmd.spawn() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return msg("`git` was not found on PATH. Install Git and restart the app.")
        }
        Err(e) => return Err(GitError::Failed(format!("could not spawn git: {e}"))),
        Ok(child) => child,
    };

    if let Some(data) = input {
        if let Some(mut stdin) = child.stdin.take() {
            // Dropping stdin closes the pipe so git sees EOF.
            tokio::spawn(async move {
                let _ = stdin.write_all(&data).await;
            });
        }
    }

    // Read both pipes concurrently: waiting first would deadlock on large output.
    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| GitError::Failed("could not read git output".into()))?;
    let mut stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| GitError::Failed("could not read git output".into()))?;
    let out_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf).await;
        buf
    });
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buf).await;
        buf
    });

    let generation = SYNC_CANCEL.load(Ordering::SeqCst);
    let started = Instant::now();
    let status = loop {
        if SYNC_CANCEL.load(Ordering::SeqCst) != generation {
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = out_task.await;
            let _ = err_task.await;
            return msg("cancelled");
        }
        if started.elapsed() > limit {
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = out_task.await;
            let _ = err_task.await;
            return msg(format!("git command timed out after {}s", limit.as_secs()));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => tokio::time::sleep(Duration::from_millis(40)).await,
            Err(e) => {
                let _ = out_task.await;
                let _ = err_task.await;
                return Err(GitError::Failed(format!("could not wait for git: {e}")));
            }
        }
    };

    let stdout = out_task.await.unwrap_or_default();
    let stderr = err_task.await.unwrap_or_default();

    Ok(RawOut {
        code: status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&stdout).to_string(),
        stderr: String::from_utf8_lossy(&stderr).to_string(),
    })
}

async fn run_ok(dir: &str, args: &[&str]) -> GResult<String> {
    run_ok_env(dir, args, &[]).await
}

async fn run_ok_env(dir: &str, args: &[&str], envs: &[(&str, String)]) -> GResult<String> {
    let out = run_timeout_env(dir, args, CMD_TIMEOUT, None, envs).await?;
    if out.code != 0 {
        let detail = out.stderr.trim();
        let detail = if detail.is_empty() {
            out.stdout.trim()
        } else {
            detail
        };
        return Err(GitError::Failed(if detail.is_empty() {
            format!("git {} exited with code {}", args.join(" "), out.code)
        } else {
            detail.to_string()
        }));
    }
    Ok(out.stdout)
}

/// Resolves the repository root and rejects paths that are not repositories.
pub async fn resolve_root(path: &str) -> GResult<String> {
    let p = Path::new(path);
    if !p.exists() {
        return msg(format!("path does not exist: {path}"));
    }
    let out = run_raw(path, &["rev-parse", "--show-toplevel"]).await?;
    if out.code != 0 {
        return msg(format!(
            "not a git repository: {}",
            out.stderr.trim().replace('\n', " ")
        ));
    }
    Ok(out.stdout.trim().to_string())
}

/// Initializes a repository in `path`, or opens it when it already is one.
pub async fn init_repo(path: &str) -> GResult<RepoState> {
    let p = Path::new(path);
    if !p.exists() {
        return msg(format!("path does not exist: {path}"));
    }
    if !p.is_dir() {
        return msg("initialize a folder, not a file");
    }
    if p.parent().is_none() {
        return msg("refusing to initialize a filesystem root");
    }

    // Re-initializing the same repository opens it. A folder that merely sits
    // inside another repository is initialized on its own: that is the whole
    // point of asking for a new repository from inside a checkout.
    let existing = run_raw(path, &["rev-parse", "--show-toplevel"]).await?;
    if existing.code == 0 {
        let root = existing.stdout.trim();
        let picked = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let found = std::fs::canonicalize(root).unwrap_or_else(|_| Path::new(root).to_path_buf());
        if picked == found {
            return state(root).await;
        }
    }

    let _guard = lock_repo(path).await;
    run_ok(path, &["init"]).await?;
    // The app treats main/master as the protected default, so pin `main` even
    // when the user's init.defaultBranch is something else.
    run_ok(path, &["symbolic-ref", "HEAD", "refs/heads/main"]).await?;
    state(path).await
}

/// Rejects absolute paths and any `..` traversal before a path reaches git.
fn safe_rel_path(p: &str) -> GResult<String> {
    let path = Path::new(p);
    if path.is_absolute() {
        return msg(format!("absolute paths are not allowed: {p}"));
    }
    for c in path.components() {
        match c {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return msg(format!("unsafe path: {p}"))
            }
            _ => {}
        }
    }
    Ok(p.to_string())
}

pub(crate) async fn validate_branch_name(name: &str) -> GResult<()> {
    if name.trim().is_empty() || name.len() > 200 {
        return msg("invalid branch name");
    }
    let out = run_raw(".", &["check-ref-format", "--branch", name]).await?;
    if out.code != 0 {
        return msg(format!("invalid branch name: {name}"));
    }
    Ok(())
}

pub(crate) async fn validate_tag_name(name: &str) -> GResult<()> {
    let name = name.trim();
    if name.is_empty() || name.len() > 200 {
        return msg("invalid tag name");
    }
    let full = format!("refs/tags/{name}");
    let out = run_raw(".", &["check-ref-format", &full]).await?;
    if out.code != 0 {
        return msg(format!("invalid tag name: {name}"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Read operations
// ---------------------------------------------------------------------------

fn parse_status(out: &str) -> Vec<FileStatus> {
    let mut files = Vec::new();
    let mut it = out.split('\0').filter(|s| !s.is_empty());

    while let Some(entry) = it.next() {
        let (kind, rest) = entry.split_at(1);
        match kind {
            "1" => {
                // 1 XY sub mH mI mW hH hI path
                if let Some(f) = parse_ordinary(rest, 8) {
                    files.push(f);
                }
            }
            "2" => {
                // 2 XY sub mH mI mW hH hI Xscore path  (+ \0 origPath)
                if let Some(f) = parse_ordinary(rest, 9) {
                    let orig = it.next().map(|s| s.to_string());
                    files.push(FileStatus {
                        orig_path: orig,
                        ..f
                    });
                }
            }
            "u" => {
                // u XY sub m1 m2 m3 mW h1 h2 h3 path
                if let Some(f) = parse_ordinary(rest, 10) {
                    files.push(FileStatus {
                        conflicted: true,
                        ..f
                    });
                }
            }
            "?" => {
                let path = rest.strip_prefix(' ').unwrap_or(rest).to_string();
                files.push(FileStatus {
                    path,
                    orig_path: None,
                    index: "?".into(),
                    worktree: "?".into(),
                    staged: false,
                    unstaged: true,
                    untracked: true,
                    conflicted: false,
                });
            }
            _ => {}
        }
    }

    files.sort_by(|a, b| {
        let rank = |f: &FileStatus| {
            if f.conflicted {
                0
            } else if f.staged {
                1
            } else {
                2
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.path.cmp(&b.path))
    });
    files
}

/// Splits a porcelain-v2 record, keeping the (possibly spaced) path intact.
fn parse_ordinary(rest: &str, field_count: usize) -> Option<FileStatus> {
    let body = rest.trim_start();
    let parts: Vec<&str> = body.splitn(field_count, ' ').collect();
    if parts.len() < field_count {
        return None;
    }
    let xy = parts[0];
    let path = parts[field_count - 1].to_string();
    let index = xy.chars().next().unwrap_or('.').to_string();
    let worktree = xy.chars().nth(1).unwrap_or('.').to_string();
    // porcelain v2 uses "." for "unmodified" (v1 used a space).
    let dirty = |c: &str| c != "." && c != " " && c != "?";
    Some(FileStatus {
        path,
        orig_path: None,
        staged: dirty(&index),
        unstaged: dirty(&worktree),
        untracked: false,
        conflicted: false,
        index,
        worktree,
    })
}

async fn read_files(root: &str) -> GResult<Vec<FileStatus>> {
    // `--untracked-files=all` lists each file instead of folding a new folder
    // into one `dir/` entry, which is what staging and discarding act on.
    let out = run_ok(
        root,
        &[
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--untracked-files=all",
        ],
    )
    .await?;
    Ok(parse_status(&out))
}

async fn read_summary(root: &str) -> GResult<RepoSummary> {
    let branch_fut = run_raw(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let head_fut = run_raw(root, &["rev-parse", "--short", "HEAD"]);
    let up_fut = run_raw(
        root,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    );
    let remotes_fut = run_raw(root, &["remote"]);
    let (branch_out, head_out, up_out, remotes_out) =
        tokio::join!(branch_fut, head_fut, up_fut, remotes_fut);

    let branch_out = branch_out?;
    let head_out = head_out?;
    let up_out = up_out?;
    let remotes_out = remotes_out?;

    let detached = branch_out.code != 0;
    let branch = if detached {
        head_out.stdout.trim().to_string()
    } else {
        branch_out.stdout.trim().to_string()
    };
    let has_commits = head_out.code == 0 && !head_out.stdout.trim().is_empty();
    let head = if has_commits {
        Some(head_out.stdout.trim().to_string())
    } else {
        None
    };
    let upstream = if up_out.code == 0 {
        let v = up_out.stdout.trim().to_string();
        (!v.is_empty()).then_some(v)
    } else {
        None
    };

    let remotes: Vec<String> = remotes_out
        .stdout
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let default_remote = if remotes.iter().any(|r| r == "origin") {
        "origin".to_string()
    } else {
        remotes.first().cloned().unwrap_or_else(|| "origin".into())
    };

    let (ahead, behind) = match &upstream {
        Some(_) => {
            let out = run_raw(
                root,
                &["rev-list", "--left-right", "--count", "@{upstream}...HEAD"],
            )
            .await?;
            if out.code == 0 {
                let mut it = out.stdout.split_whitespace();
                let b = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                let a = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                (a, b)
            } else {
                (0, 0)
            }
        }
        None => (0, 0),
    };

    let remote_url = if remotes.is_empty() {
        None
    } else {
        let out = run_raw(root, &["remote", "get-url", &default_remote]).await?;
        (out.code == 0).then(|| out.stdout.trim().to_string())
    };

    let mut default_branch = String::new();
    if !remotes.is_empty() {
        let head_ref = format!("refs/remotes/{default_remote}/HEAD");
        let out = run_raw(root, &["symbolic-ref", "--short", &head_ref]).await?;
        if out.code == 0 {
            let raw = out.stdout.trim();
            if let Some((_remote, branch)) = raw.split_once('/') {
                default_branch = branch.to_string();
            }
        }
    }
    if default_branch.is_empty() {
        for candidate in ["main", "master"] {
            let check = run_raw(
                root,
                &["rev-parse", "--verify", &format!("refs/heads/{candidate}")],
            )
            .await?;
            if check.code == 0 {
                default_branch = candidate.to_string();
                break;
            }
        }
    }

    let name = Path::new(root)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| root.to_string());

    let protected_branch = !detached && (branch == "main" || branch == "master");

    let merging = run_raw(root, &["rev-parse", "-q", "--verify", "MERGE_HEAD"])
        .await?
        .code
        == 0;
    let merge_message = if merging {
        read_merge_message(root).await
    } else {
        None
    };

    Ok(RepoSummary {
        root: root.to_string(),
        name,
        branch,
        detached,
        head,
        upstream,
        ahead,
        behind,
        remotes,
        remote_url,
        default_remote,
        default_branch,
        protected_branch,
        has_commits,
        merging,
        merge_message,
    })
}

/// First line of `.git/MERGE_MSG`, the message git would use for the merge.
async fn read_merge_message(root: &str) -> Option<String> {
    let out = run_raw(root, &["rev-parse", "--git-path", "MERGE_MSG"])
        .await
        .ok()?;
    if out.code != 0 {
        return None;
    }
    let path = out.stdout.trim();
    if path.is_empty() {
        return None;
    }
    let full = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        Path::new(root).join(path)
    };
    let text = std::fs::read_to_string(full).ok()?;
    let first = text.lines().next().unwrap_or("").trim();
    (!first.is_empty()).then(|| first.to_string())
}

async fn read_branches(root: &str) -> GResult<Vec<BranchInfo>> {
    let out = run_ok(
        root,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname:short)\t%(HEAD)\t%(upstream:short)\t%(objectname:short)\t%(subject)",
            "refs/heads",
        ],
    )
    .await?;

    let mut branches = Vec::new();
    for line in out.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(5, '\t');
        let name = parts.next().unwrap_or("").to_string();
        let head_mark = parts.next().unwrap_or("");
        let upstream = parts.next().unwrap_or("");
        let last_commit = parts.next().unwrap_or("").to_string();
        let subject = parts.next().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        branches.push(BranchInfo {
            name,
            is_head: head_mark.trim() == "*",
            upstream: (!upstream.is_empty()).then(|| upstream.to_string()),
            last_commit,
            subject,
        });
    }
    Ok(branches)
}

/// Remote-tracking refs, so the sidebar can offer branches that are not
/// checked out locally yet (a clone only creates the default branch).
async fn read_remote_branches(
    root: &str,
    remotes: &[String],
    locals: &[BranchInfo],
) -> GResult<Vec<RemoteRef>> {
    if remotes.is_empty() {
        return Ok(Vec::new());
    }
    let out = run_ok(
        root,
        &[
            "for-each-ref",
            "--sort=refname",
            "--format=%(refname)\t%(symref)\t%(objectname:short)\t%(subject)",
            "refs/remotes",
        ],
    )
    .await?;

    let mut remote_branches = Vec::new();
    for line in out.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(4, '\t');
        let refname = parts.next().unwrap_or("");
        let symref = parts.next().unwrap_or("");
        let last_commit = parts.next().unwrap_or("").to_string();
        let subject = parts.next().unwrap_or("").to_string();
        // `refs/remotes/origin/HEAD` is a symbolic ref to the default branch.
        if !symref.is_empty() {
            continue;
        }
        let Some(short) = refname.strip_prefix("refs/remotes/") else {
            continue;
        };
        // Remote names may contain slashes, so match the longest configured one.
        let Some(remote) = remotes
            .iter()
            .filter(|remote| short.starts_with(&format!("{remote}/")))
            .max_by_key(|remote| remote.len())
        else {
            // Stale ref for a remote that is no longer configured.
            continue;
        };
        let branch = &short[remote.len() + 1..];
        if branch.is_empty() {
            continue;
        }
        remote_branches.push(RemoteRef {
            remote: remote.clone(),
            branch: branch.to_string(),
            has_local: locals.iter().any(|local| local.name == branch),
            last_commit,
            subject,
        });
    }
    Ok(remote_branches)
}

async fn read_commits(root: &str) -> GResult<Vec<CommitInfo>> {
    let out = run_raw(
        root,
        &[
            "log",
            "-n",
            "60",
            "--pretty=format:%H%x1f%h%x1f%an%x1f%at%x1f%s%x1e",
        ],
    )
    .await?;
    if out.code != 0 {
        // Unborn branch (no commits yet) is not an error for the UI.
        return Ok(Vec::new());
    }
    Ok(out
        .stdout
        .split('\x1e')
        .filter(|s| !s.trim().is_empty())
        .filter_map(|rec| {
            let rec = rec.trim_start_matches('\n');
            let mut f = rec.splitn(5, '\x1f');
            let id = f.next()?.to_string();
            let short_id = f.next()?.to_string();
            let author = f.next()?.to_string();
            let time = f.next().and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
            let summary = f.next().unwrap_or("").to_string();
            Some(CommitInfo {
                id,
                short_id,
                summary,
                author,
                time,
                ahead: false,
            })
        })
        .collect())
}

pub async fn state(root: &str) -> GResult<RepoState> {
    let (summary, files, branches, commits) = tokio::join!(
        read_summary(root),
        read_files(root),
        read_branches(root),
        read_commits(root)
    );
    let summary = summary?;
    let branches = branches?;
    let remote_branches = read_remote_branches(root, &summary.remotes, &branches).await?;
    let mut commits = commits?;
    if summary.upstream.is_some() {
        if let Ok(out) = run_ok(root, &["rev-list", "@{upstream}..HEAD"]).await {
            let ahead: HashSet<&str> = out.lines().filter(|line| !line.is_empty()).collect();
            for commit in &mut commits {
                commit.ahead = ahead.contains(commit.id.as_str());
            }
        }
    }
    Ok(RepoState {
        summary,
        files: files?,
        branches,
        remote_branches,
        commits,
    })
}

pub async fn file_diff(root: &str, file: &str, staged: bool) -> GResult<DiffPayload> {
    let rel = safe_rel_path(file)?;
    let full = Path::new(root).join(&rel);

    let patch = if !staged && !full.exists() {
        return Ok(DiffPayload {
            path: rel,
            patch: String::new(),
            binary: true,
            additions: 0,
            deletions: 0,
            truncated: false,
        });
    } else if staged {
        run_ok(
            root,
            &[
                "diff",
                "--cached",
                "--no-color",
                "--no-ext-diff",
                "--",
                &rel,
            ],
        )
        .await?
    } else {
        let tracked = run_raw(root, &["ls-files", "--error-unmatch", "--", &rel]).await?;
        if tracked.code != 0 {
            synth_untracked(&full, &rel)
        } else {
            run_ok(root, &["diff", "--no-color", "--no-ext-diff", "--", &rel]).await?
        }
    };

    Ok(build_diff(rel, patch))
}

fn build_diff(path: String, patch: String) -> DiffPayload {
    let binary = patch.contains("Binary files") || patch.contains("GIT binary patch");
    let mut additions = 0usize;
    let mut deletions = 0usize;
    for line in patch.lines() {
        if line.starts_with('+') && !line.starts_with("+++") {
            additions += 1;
        } else if line.starts_with('-') && !line.starts_with("---") {
            deletions += 1;
        }
    }

    let truncated = patch.chars().count() > MAX_PATCH_CHARS;
    let patch = if truncated {
        patch.chars().take(MAX_PATCH_CHARS).collect()
    } else {
        patch
    };

    DiffPayload {
        path,
        patch,
        binary,
        additions,
        deletions,
        truncated,
    }
}

fn synth_untracked(full: &Path, rel: &str) -> String {
    let bytes = std::fs::read(full).unwrap_or_default();
    if bytes.len() > 300_000 || bytes.contains(&0) {
        return format!("diff --git a/{rel} b/{rel}\nnew file\nBinary file (not shown)\n");
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let mut out = format!(
        "diff --git a/{rel} b/{rel}\nnew file mode 100644\n--- /dev/null\n+++ b/{rel}\n@@ -0,0 +1,{} @@\n",
        lines.len().max(1)
    );
    for line in &lines {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    if text.ends_with('\n') || lines.is_empty() {
        out.push_str("\\ No newline at end of file\n");
    }
    out
}

/// Builds a compact, secret-redacted context string for the model.
pub async fn model_context(root: &str, staged_only: bool) -> GResult<String> {
    let summary = read_summary(root).await?;
    let files = read_files(root).await?;
    let commits = read_commits(root).await?;

    let mut ctx = String::new();
    ctx.push_str(&format!(
        "Repository: {}\nBranch: {}\n\nChanged files:\n",
        summary.name, summary.branch
    ));
    for f in files.iter().take(80) {
        let state = if f.untracked {
            "untracked"
        } else if f.conflicted {
            "conflicted"
        } else {
            "modified"
        };
        ctx.push_str(&format!(
            "- [{state}] {}{} {}\n",
            f.index, f.worktree, f.path
        ));
    }

    let mut diff = String::new();
    if staged_only {
        diff.push_str(
            &run_ok(
                root,
                &["diff", "--cached", "--no-color", "--no-ext-diff", "--stat"],
            )
            .await
            .unwrap_or_default(),
        );
        diff.push_str(
            &run_ok(root, &["diff", "--cached", "--no-color", "--no-ext-diff"])
                .await
                .unwrap_or_default(),
        );
    } else {
        // Tracked + untracked content, still one call each (never a shell).
        diff.push_str(
            &run_ok(root, &["diff", "HEAD", "--no-color", "--no-ext-diff"])
                .await
                .unwrap_or_default(),
        );
        for f in files.iter().filter(|f| f.untracked).take(10) {
            if let Ok(d) = file_diff(root, &f.path, false).await {
                diff.push_str(&d.patch);
            }
        }
    }

    let budget = 24_000usize;
    if diff.chars().count() > budget {
        diff = diff.chars().take(budget).collect::<String>();
        diff.push_str("\n[... diff truncated ...]\n");
    }
    ctx.push_str("\nDiff:\n");
    ctx.push_str(&diff);

    ctx.push_str("\nRecent commit subjects (style reference):\n");
    for c in commits.iter().take(10) {
        ctx.push_str(&format!("- {}\n", c.summary));
    }

    Ok(redact_secrets(&ctx))
}

/// Removes the highest-risk credential shapes before anything leaves the machine.
pub fn redact_secrets(text: &str) -> String {
    const MARKERS: &[&str] = &[
        "-----BEGIN",
        "AKIA",
        "ASIA",
        "sk-",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
        "AIza",
        "password",
        "passwd",
        "secret",
        "api_key",
        "apikey",
        "access_token",
        "private_key",
    ];
    text.lines()
        .map(|line| {
            let lower = line.to_lowercase();
            if MARKERS.iter().any(|m| lower.contains(&m.to_lowercase())) {
                let indent_len = line.len() - line.trim_start().len();
                format!(
                    "{}[redacted: line may contain a secret]\n",
                    &line[..indent_len]
                )
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Per-repository serialisation
// ---------------------------------------------------------------------------

/// One async mutex per repository, so two writes cannot interleave while
/// different repositories still run in parallel.
static REPO_LOCKS: OnceLock<tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> =
    OnceLock::new();

async fn lock_repo(root: &str) -> tokio::sync::OwnedMutexGuard<()> {
    let key = std::fs::canonicalize(root)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| root.to_string());
    let map = REPO_LOCKS.get_or_init(|| tokio::sync::Mutex::new(HashMap::new()));
    let lock = {
        let mut slots = map.lock().await;
        slots
            .entry(key)
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    };
    lock.lock_owned().await
}

// ---------------------------------------------------------------------------
// Write operations
// ---------------------------------------------------------------------------

pub async fn stage(root: &str, paths: &[String]) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    if paths.is_empty() {
        return msg("no files were selected");
    }
    let mut args = vec!["add".to_string(), "-A".to_string(), "--".to_string()];
    for p in paths {
        args.push(safe_rel_path(p)?);
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_ok(root, &refs).await?;
    state(root).await
}

pub async fn unstage(root: &str, paths: &[String]) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    if paths.is_empty() {
        return msg("no files were selected");
    }
    let mut rel = Vec::new();
    for p in paths {
        rel.push(safe_rel_path(p)?);
    }
    let mut args: Vec<&str> = vec!["restore", "--staged", "--"];
    args.extend(rel.iter().map(|s| s.as_str()));
    let out = run_raw(root, &args).await?;
    if out.code != 0 {
        // Unborn branch fallback.
        let mut args2: Vec<&str> = vec!["rm", "-r", "--cached", "-q", "--"];
        args2.extend(rel.iter().map(|s| s.as_str()));
        let out2 = run_raw(root, &args2).await?;
        if out2.code != 0 {
            return Err(GitError::Failed(out.stderr.trim().to_string()));
        }
    }
    state(root).await
}

pub async fn commit(
    root: &str,
    message: &str,
    amend: bool,
    override_protected: bool,
) -> GResult<CommitResult> {
    let _guard = lock_repo(root).await;
    let message = message.trim();
    if message.is_empty() {
        return msg("commit message is empty");
    }
    let summary = read_summary(root).await?;
    if summary.protected_branch && !override_protected {
        return msg(format!(
            "Refusing to commit directly to the protected branch `{}`. Create a branch first, or confirm the override.",
            summary.branch
        ));
    }
    let files = read_files(root).await?;
    let staged = files.iter().any(|f| f.staged);
    if !staged && !amend {
        return msg("nothing is staged — stage the files you want to commit");
    }

    let mut args: Vec<&str> = vec!["commit", "-m", message];
    if amend {
        args.push("--amend");
    }
    if let Err(error) = run_ok(root, &args).await {
        let text = error.to_string();
        return match identity_hint(&text) {
            Some(hint) => msg(hint),
            None => Err(error),
        };
    }
    let oid = run_ok(root, &["rev-parse", "HEAD"])
        .await?
        .trim()
        .to_string();
    Ok(CommitResult {
        oid,
        state: state(root).await?,
    })
}

pub async fn create_branch(root: &str, name: &str, checkout: bool) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_branch_name(name).await?;
    if checkout {
        run_ok(root, &["switch", "-c", name]).await?;
    } else {
        run_ok(root, &["branch", name]).await?;
    }
    state(root).await
}

pub async fn switch_branch(root: &str, name: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_branch_name(name).await?;
    run_ok(root, &["switch", name]).await?;
    state(root).await
}

/// Checks out a remote branch, creating a local tracking branch when needed.
pub async fn checkout_remote_branch(root: &str, remote: &str, branch: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let summary = read_summary(root).await?;
    if !summary.remotes.iter().any(|r| r == remote) {
        return msg(format!("unknown remote: {remote}"));
    }
    validate_branch_name(branch).await?;

    let tracking = format!("{remote}/{branch}");
    let exists = run_raw(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/remotes/{tracking}"),
        ],
    )
    .await?;
    if exists.code != 0 {
        return msg(format!("unknown remote branch: {tracking}"));
    }

    let has_local = run_raw(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .await?;
    if has_local.code == 0 {
        run_ok(root, &["switch", branch]).await?;
    } else {
        run_ok(root, &["switch", "-c", branch, "--track", &tracking]).await?;
    }
    state(root).await
}

/// Merges `name` into the current branch. This app has no conflict editor, so a
/// conflicting merge is aborted instead of leaving a half-finished merge behind.
pub async fn merge_branch(
    root: &str,
    name: &str,
    no_ff: bool,
    message: Option<&str>,
    delete_branch: bool,
) -> GResult<MergeOutcome> {
    let _guard = lock_repo(root).await;
    validate_branch_name(name).await?;
    let summary = read_summary(root).await?;
    if summary.detached {
        return msg("cannot merge while HEAD is detached");
    }
    if summary.branch == name {
        return msg(format!("cannot merge `{name}` into itself"));
    }

    let mut args: Vec<&str> = vec!["merge", "--no-edit"];
    if no_ff {
        args.push("--no-ff");
    }
    if let Some(message) = message.map(str::trim).filter(|m| !m.is_empty()) {
        args.push("-m");
        args.push(message);
    }
    args.push(name);

    let out = run_raw(root, &args).await?;
    if out.code != 0 {
        let conflicts = run_raw(root, &["diff", "--name-only", "--diff-filter=U"]).await?;
        let files: Vec<&str> = conflicts
            .stdout
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect();
        let in_progress = Path::new(root).join(".git/MERGE_HEAD").exists();
        if in_progress && !files.is_empty() {
            // Keep the merge: the resolver finishes it, or the user aborts.
            return Ok(MergeOutcome {
                state: state(root).await?,
                deleted: false,
                conflicts: files.len(),
            });
        }
        if in_progress {
            // A merge that failed without conflicts cannot be finished here.
            run_ok(root, &["merge", "--abort"]).await?;
        }
        let detail = out.stderr.trim();
        if let Some(hint) = identity_hint(detail) {
            return msg(hint);
        }
        if !files.is_empty() {
            return msg(format!(
                "merge conflicts in {} file(s): {} — merge aborted",
                files.len(),
                files.join(", ")
            ));
        }
        return msg(if detail.is_empty() {
            "merge failed".to_string()
        } else {
            format!("{detail} (merge aborted)")
        });
    }

    // Only after a successful merge: `-d` (never `-D`) still protects anything
    // that was not actually merged. Remote branches are left alone.
    let deleted = if delete_branch {
        run_ok(root, &["branch", "-d", "--", name]).await.is_ok()
    } else {
        false
    };
    Ok(MergeOutcome {
        state: state(root).await?,
        deleted,
        conflicts: 0,
    })
}

/// Finishes nothing: it restores the pre-merge worktree and index.
pub async fn abort_merge(root: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    run_ok(root, &["merge", "--abort"]).await?;
    state(root).await
}

/// Resolves one conflicted file by taking a whole side (ours/theirs) and
/// staging it. When that side deleted the file, the resolution is a deletion.
pub async fn resolve_side(root: &str, path: &str, side: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let rel = safe_rel_path(path)?;
    if rel.trim().is_empty() {
        return msg("invalid path");
    }
    let flag = match side {
        "ours" => "--ours",
        "theirs" => "--theirs",
        _ => return msg("side must be ours or theirs"),
    };

    let out = run_ok(root, &["ls-files", "-u", "-z", "--", &rel]).await?;
    let mut stages = [false; 4];
    let mut conflicted = false;
    for record in out.split('\0').filter(|record| !record.is_empty()) {
        conflicted = true;
        if let Some(stage) = record
            .split_whitespace()
            .nth(2)
            .and_then(|stage| stage.parse::<usize>().ok())
        {
            if stage < stages.len() {
                stages[stage] = true;
            }
        }
    }
    if !conflicted {
        return msg(format!("{rel} is not conflicted"));
    }

    let present = if side == "ours" { stages[2] } else { stages[3] };
    if present {
        run_ok(root, &["checkout", flag, "--", &rel]).await?;
        run_ok(root, &["add", "--", &rel]).await?;
    } else {
        run_ok(root, &["rm", "-f", "--", &rel]).await?;
    }
    state(root).await
}

pub async fn rename_branch(root: &str, from: &str, to: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_branch_name(from).await?;
    validate_branch_name(to).await?;
    if from == to {
        return msg("the new name is the same as the current name");
    }
    run_ok(root, &["branch", "-m", "--", from, to]).await?;
    state(root).await
}

pub async fn delete_remote_branch(root: &str, remote: &str, branch: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let summary = read_summary(root).await?;
    if !summary.remotes.iter().any(|r| r == remote) {
        return msg(format!("unknown remote: {remote}"));
    }
    validate_branch_name(branch).await?;
    run_ok(root, &["push", remote, "--delete", branch]).await?;
    state(root).await
}

pub async fn push_tag_with_token(
    root: &str,
    remote: &str,
    tag: &str,
    host: &str,
    username: &str,
    token: &str,
) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let summary = read_summary(root).await?;
    if !summary.remotes.iter().any(|r| r == remote) {
        return msg(format!("unknown remote: {remote}"));
    }
    validate_tag_name(tag).await?;
    let refspec = format!("refs/tags/{tag}");
    let envs = extraheader_env(host, username, token);
    if let Err(error) = run_ok_env(root, &["push", remote, &refspec], &envs).await {
        let text = redact_auth_error(error, &envs, token);
        return Err(GitError::Failed(text));
    }
    state(root).await
}

pub async fn push_tag(root: &str, remote: &str, tag: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let summary = read_summary(root).await?;
    if !summary.remotes.iter().any(|r| r == remote) {
        return msg(format!("unknown remote: {remote}"));
    }
    validate_tag_name(tag).await?;
    let refspec = format!("refs/tags/{tag}");
    run_ok(root, &["push", remote, &refspec]).await?;
    state(root).await
}

/// Deletes a local branch. `-d` refuses unmerged commits; the caller can ask
/// for `force` explicitly, which maps to `-D`.
pub async fn delete_branch(root: &str, name: &str, force: bool) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_branch_name(name).await?;
    let summary = read_summary(root).await?;
    if summary.branch == name {
        return msg("cannot delete the branch you are currently on");
    }
    run_ok(
        root,
        &["branch", if force { "-D" } else { "-d" }, "--", name],
    )
    .await?;
    state(root).await
}

pub async fn push(
    root: &str,
    remote: &str,
    branch: &str,
    set_upstream: bool,
) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let summary = read_summary(root).await?;
    if !summary.remotes.iter().any(|r| r == remote) {
        return msg(format!("unknown remote: {remote}"));
    }
    validate_branch_name(branch).await?;
    let mut args: Vec<&str> = vec!["push"];
    if set_upstream {
        args.push("-u");
    }
    args.push(remote);
    args.push(branch);
    run_ok(root, &args).await?;
    state(root).await
}

/// Pushes with a one-process HTTPS credential header. The token travels in the
/// child environment only: never in argv, `.git/config` or the remote URL.
pub async fn push_with_token(
    root: &str,
    remote: &str,
    branch: &str,
    set_upstream: bool,
    host: &str,
    username: &str,
    token: &str,
) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let summary = read_summary(root).await?;
    if !summary.remotes.iter().any(|r| r == remote) {
        return msg(format!("unknown remote: {remote}"));
    }
    validate_branch_name(branch).await?;

    let mut args: Vec<&str> = vec!["push"];
    if set_upstream {
        args.push("-u");
    }
    args.push(remote);
    args.push(branch);

    let envs = extraheader_env(host, username, token);

    // Hooks run normally and inherit the environment. If one of them echoes a
    // value, keep the token out of the error shown to the user.
    if let Err(error) = run_ok_env(root, &args, &envs).await {
        let text = redact_auth_error(error, &envs, token);
        return Err(GitError::Failed(text));
    }
    state(root).await
}

fn extraheader_env(host: &str, username: &str, token: &str) -> [(&'static str, String); 3] {
    [
        ("GIT_CONFIG_COUNT", "1".to_string()),
        (
            "GIT_CONFIG_KEY_0",
            format!("http.https://{host}/.extraheader"),
        ),
        ("GIT_CONFIG_VALUE_0", basic_auth_header(username, token)),
    ]
}

fn redact_auth_error(error: GitError, envs: &[(&str, String)], token: &str) -> String {
    let text = error.to_string();
    let mut secrets: Vec<&str> = vec![token];
    secrets.extend(
        envs.iter()
            .filter(|(key, _)| *key == "GIT_CONFIG_VALUE_0")
            .map(|(_, value)| value.as_str()),
    );
    redact_secret(&text, &secrets)
}

fn basic_auth_header(username: &str, token: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{username}:{token}"));
    format!("AUTHORIZATION: basic {encoded}")
}

fn redact_secret(text: &str, secrets: &[&str]) -> String {
    let mut redacted = text.to_string();
    for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
        redacted = redacted.replace(secret, "[redacted]");
    }
    redacted
}

pub async fn pull(root: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    run_ok(root, &["pull", "--ff-only"]).await?;
    state(root).await
}

// ---------------------------------------------------------------------------
// Fetch, discard, stash and partial staging
// ---------------------------------------------------------------------------

pub async fn fetch(root: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    run_ok(root, &["fetch", "--all", "--prune"]).await?;
    state(root).await
}

/// Discards worktree changes. Tracked files are restored from the index;
/// untracked files are deleted from disk, which is why the caller must confirm.
pub async fn discard(root: &str, paths: &[String]) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    if paths.is_empty() {
        return msg("no files selected");
    }
    let root_canon = std::fs::canonicalize(root)
        .map_err(|e| GitError::Message(format!("cannot resolve the repository path: {e}")))?;
    let mut tracked: Vec<String> = Vec::new();

    for p in paths {
        let rel = safe_rel_path(p)?;
        let out = run_raw(root, &["ls-files", "--error-unmatch", "--", &rel]).await?;
        if out.code == 0 {
            tracked.push(rel);
            continue;
        }

        let full = root_canon.join(&rel);
        let parent = full
            .parent()
            .ok_or_else(|| GitError::Message("invalid path".into()))?;
        let parent_canon = std::fs::canonicalize(parent)
            .map_err(|e| GitError::Message(format!("cannot resolve {rel}: {e}")))?;
        if !parent_canon.starts_with(&root_canon) {
            return msg(format!("refusing to delete outside the repository: {rel}"));
        }
        let meta = std::fs::symlink_metadata(&full)
            .map_err(|e| GitError::Message(format!("cannot stat {rel}: {e}")))?;
        if meta.is_dir() {
            return msg(format!("refusing to delete a directory: {rel}"));
        }
        std::fs::remove_file(&full)
            .map_err(|e| GitError::Message(format!("could not delete {rel}: {e}")))?;
    }

    if !tracked.is_empty() {
        let mut args: Vec<&str> = vec!["restore", "--worktree", "--"];
        args.extend(tracked.iter().map(|s| s.as_str()));
        run_ok(root, &args).await?;
    }

    state(root).await
}

// ---------------------------------------------------------------------------
// Files: browse the worktree and edit plain text in place
// ---------------------------------------------------------------------------

/// Files above this size are shown read-only; the editor is not a hex viewer.
const MAX_EDIT_BYTES: u64 = 2_000_000;
/// A folder with more entries is cut off, but the UI is told the real total.
const MAX_DIR_ENTRIES: usize = 2000;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DirListing {
    pub entries: Vec<DirEntry>,
    pub total: usize,
    pub truncated: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileText {
    pub path: String,
    pub text: String,
    pub size: u64,
    pub binary: bool,
    pub truncated: bool,
}

/// Resolves a repository-relative path, refusing `.git` and any escape.
fn fs_path(root: &str, rel: &str) -> GResult<PathBuf> {
    let rel = safe_rel_path(rel)?;
    let mut full = PathBuf::from(root);
    for part in Path::new(&rel).components() {
        let Component::Normal(name) = part else {
            return msg(format!("unsafe path: {rel}"));
        };
        // Case-insensitive: `.GIT` is the same folder on Windows and macOS.
        if name.eq_ignore_ascii_case(".git") {
            return msg("refusing to touch .git");
        }
        full.push(name);
    }
    Ok(full)
}

/// Rejects symlinked ancestors that point outside the repository.
fn ensure_inside(root: &str, full: &Path) -> GResult<()> {
    let root_canon = std::fs::canonicalize(root)
        .map_err(|e| GitError::Message(format!("cannot resolve the repository path: {e}")))?;
    let mut probe = full.to_path_buf();
    while !probe.exists() {
        let Some(parent) = probe.parent() else {
            return msg("path does not exist");
        };
        probe = parent.to_path_buf();
    }
    let real = std::fs::canonicalize(&probe)
        .map_err(|e| GitError::Message(format!("cannot resolve the path: {e}")))?;
    if !real.starts_with(&root_canon) {
        return msg("refusing to touch a path outside the repository");
    }
    Ok(())
}

fn refuse_symlink(full: &Path, rel: &str) -> GResult<()> {
    if let Ok(meta) = std::fs::symlink_metadata(full) {
        if meta.file_type().is_symlink() {
            return msg(format!("refusing to write through a symlink: {rel}"));
        }
    }
    Ok(())
}

/// The first path segment below `rel` for a repository-relative `path`.
fn immediate_child(rel: &str, path: &str) -> Option<String> {
    let rest = if rel.is_empty() {
        path
    } else {
        path.strip_prefix(&format!("{rel}/"))?
    };
    let first = rest.split('/').next()?;
    if first.is_empty() {
        return None;
    }
    Some(if rel.is_empty() {
        first.to_string()
    } else {
        format!("{rel}/{first}")
    })
}

/// Child paths that `.gitignore` (and friends) hide. Tracked files always win:
/// a force-added file is never hidden just because a pattern matches it.
async fn ignored_children(root: &str, rel: &str, entries: &[DirEntry]) -> GResult<HashSet<String>> {
    let mut ignored = HashSet::new();
    if entries.is_empty() {
        return Ok(ignored);
    }

    let mut input = Vec::new();
    for entry in entries {
        input.extend_from_slice(entry.path.as_bytes());
        input.push(0);
    }
    let out = run_raw_input(root, &["check-ignore", "-z", "--stdin"], &input).await?;
    // Exit code 1 simply means "nothing is ignored".
    if out.code != 0 && out.code != 1 {
        return Err(GitError::Failed(format!(
            "git check-ignore failed: {}",
            out.stderr.trim()
        )));
    }
    for path in out.stdout.split('\0').filter(|p| !p.is_empty()) {
        ignored.insert(path.to_string());
    }
    if ignored.is_empty() {
        return Ok(ignored);
    }

    // A tracked path inside an ignored folder must keep that folder visible.
    let spec = if rel.is_empty() { "." } else { rel };
    let tracked = run_raw(root, &["ls-files", "-z", "--cached", "--", spec]).await?;
    for path in tracked.stdout.split('\0').filter(|p| !p.is_empty()) {
        if let Some(child) = immediate_child(rel, path) {
            ignored.remove(&child);
        }
    }
    Ok(ignored)
}

pub async fn list_dir(root: &str, path: Option<&str>, show_ignored: bool) -> GResult<DirListing> {
    let rel = path.unwrap_or("").trim_matches('/').to_string();
    let full = if rel.is_empty() {
        PathBuf::from(root)
    } else {
        fs_path(root, &rel)?
    };
    ensure_inside(root, &full)?;
    let meta = std::fs::metadata(&full)
        .map_err(|e| GitError::Message(format!("cannot read {rel}: {e}")))?;
    if !meta.is_dir() {
        return msg(format!("not a folder: {rel}"));
    }

    let mut entries = Vec::new();
    let dir = std::fs::read_dir(&full)
        .map_err(|e| GitError::Message(format!("cannot read {rel}: {e}")))?;
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case(".git") {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let child = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let size = if file_type.is_dir() {
            0
        } else {
            entry.metadata().map(|m| m.len()).unwrap_or(0)
        };
        entries.push(DirEntry {
            name,
            path: child,
            is_dir: file_type.is_dir(),
            size,
        });
    }

    if !show_ignored {
        let hidden = ignored_children(root, &rel, &entries).await?;
        entries.retain(|entry| !hidden.contains(&entry.path));
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let total = entries.len();
    let truncated = total > MAX_DIR_ENTRIES;
    entries.truncate(MAX_DIR_ENTRIES);
    Ok(DirListing {
        entries,
        total,
        truncated,
    })
}

pub fn read_file(root: &str, path: &str) -> GResult<FileText> {
    use std::io::Read;

    let full = fs_path(root, path)?;
    ensure_inside(root, &full)?;
    let meta = std::fs::metadata(&full)
        .map_err(|e| GitError::Message(format!("cannot read {path}: {e}")))?;
    if !meta.is_file() {
        return msg(format!("not a file: {path}"));
    }

    let mut buf = Vec::new();
    std::fs::File::open(&full)
        .map_err(|e| GitError::Message(format!("cannot open {path}: {e}")))?
        .take(MAX_EDIT_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| GitError::Message(format!("cannot read {path}: {e}")))?;

    let truncated = buf.len() as u64 > MAX_EDIT_BYTES;
    if truncated {
        buf.truncate(MAX_EDIT_BYTES as usize);
    }
    let binary = buf.iter().take(8192).any(|b| *b == 0);
    let text = if binary {
        String::new()
    } else {
        match String::from_utf8(buf) {
            Ok(text) => text,
            // Never round-trip bytes the editor cannot represent faithfully.
            Err(_) => {
                return Ok(FileText {
                    path: path.to_string(),
                    text: String::new(),
                    size: meta.len(),
                    binary: true,
                    truncated,
                })
            }
        }
    };
    Ok(FileText {
        path: path.to_string(),
        text,
        size: meta.len(),
        binary,
        truncated,
    })
}

pub async fn write_file(root: &str, path: &str, text: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    if text.len() as u64 > MAX_EDIT_BYTES {
        return msg("the file is too large to edit here");
    }
    let full = fs_path(root, path)?;
    ensure_inside(root, &full)?;
    refuse_symlink(&full, path)?;
    if full.is_dir() {
        return msg(format!("{path} is a folder"));
    }
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| GitError::Message(format!("cannot create {path}: {e}")))?;
    }
    // Re-check after creating parents: a symlinked directory cannot slip in.
    ensure_inside(root, &full)?;
    std::fs::write(&full, text)
        .map_err(|e| GitError::Message(format!("cannot write {path}: {e}")))?;
    state(root).await
}

pub async fn create_dir(root: &str, path: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let full = fs_path(root, path)?;
    ensure_inside(root, &full)?;
    if full.exists() {
        return msg(format!("{path} already exists"));
    }
    std::fs::create_dir_all(&full)
        .map_err(|e| GitError::Message(format!("cannot create {path}: {e}")))?;
    ensure_inside(root, &full)?;
    state(root).await
}

pub async fn rename_path(root: &str, from: &str, to: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let source = fs_path(root, from)?;
    let target = fs_path(root, to)?;
    ensure_inside(root, &source)?;
    ensure_inside(root, &target)?;
    refuse_symlink(&source, from)?;
    if !source.exists() {
        return msg(format!("{from} does not exist"));
    }
    if target.exists() {
        return msg(format!("{to} already exists"));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| GitError::Message(format!("cannot create {to}: {e}")))?;
    }
    ensure_inside(root, &target)?;
    std::fs::rename(&source, &target)
        .map_err(|e| GitError::Message(format!("cannot move {from} to {to}: {e}")))?;
    state(root).await
}

pub async fn delete_path(root: &str, path: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let rel = safe_rel_path(path)?;
    if rel.trim().is_empty() {
        return msg("refusing to delete the repository root");
    }
    let full = fs_path(root, &rel)?;
    ensure_inside(root, &full)?;
    let meta = std::fs::symlink_metadata(&full)
        .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    if meta.file_type().is_symlink() {
        std::fs::remove_file(&full)
            .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    } else if meta.is_dir() {
        std::fs::remove_dir_all(&full)
            .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    } else {
        std::fs::remove_file(&full)
            .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    }
    state(root).await
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StashEntry {
    pub index: usize,
    pub ref_name: String,
    pub oid: String,
    pub message: String,
}

pub fn stash_ref(index: usize) -> String {
    format!("stash@{{{index}}}")
}

pub async fn stash_list(root: &str) -> GResult<Vec<StashEntry>> {
    let out = run_ok(root, &["stash", "list", "--format=%gd%x1f%H%x1f%gs"]).await?;
    Ok(out
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .filter_map(|(index, line)| {
            let mut f = line.splitn(3, '\x1f');
            let ref_name = f.next()?.to_string();
            let oid = f.next().unwrap_or("").to_string();
            let message = f.next().unwrap_or("").to_string();
            Some(StashEntry {
                index,
                ref_name,
                oid,
                message,
            })
        })
        .collect())
}

pub async fn stash_push(root: &str, message: Option<String>) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let files = read_files(root).await?;
    if files.is_empty() {
        return msg("nothing to stash");
    }
    let text = message.unwrap_or_default().trim().to_string();
    let text = if text.is_empty() {
        "gitwright stash".to_string()
    } else {
        text
    };
    if text.len() > 200 {
        return msg("the stash message is too long");
    }
    run_ok(root, &["stash", "push", "--include-untracked", "-m", &text]).await?;
    state(root).await
}

pub async fn stash_apply(root: &str, index: usize) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let r = stash_ref(index);
    run_ok(root, &["stash", "apply", &r]).await?;
    state(root).await
}

pub async fn stash_pop(root: &str, index: usize) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let r = stash_ref(index);
    run_ok(root, &["stash", "pop", &r]).await?;
    state(root).await
}

pub async fn stash_drop(root: &str, index: usize) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let r = stash_ref(index);
    run_ok(root, &["stash", "drop", &r]).await?;
    state(root).await
}

async fn run_ok_stdin(dir: &str, args: &[&str], input: &str) -> GResult<String> {
    use tokio::io::AsyncWriteExt;

    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return msg("`git` was not found on PATH. Install Git and restart the app.")
        }
        Err(e) => return Err(GitError::Failed(format!("could not spawn git: {e}"))),
    };

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.as_bytes())
            .await
            .map_err(|e| GitError::Failed(format!("could not write to git: {e}")))?;
        drop(stdin);
    }

    let output = match tokio::time::timeout(CMD_TIMEOUT, child.wait_with_output()).await {
        Err(_) => return msg("git apply timed out"),
        Ok(Err(e)) => return Err(GitError::Failed(format!("git apply failed: {e}"))),
        Ok(Ok(o)) => o,
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(GitError::Failed(if stderr.is_empty() {
            "git apply failed".into()
        } else {
            stderr
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Validates that a patch describes exactly one file, then applies it to the
/// index (or reverses it to unstage). Used for hunk-level staging.
pub async fn apply_patch(root: &str, path: &str, patch: &str, reverse: bool) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let rel = safe_rel_path(path)?;
    if patch.len() > 2_000_000 {
        return msg("the patch is too large");
    }
    if !patch.contains("@@") {
        return msg("the patch has no hunks");
    }

    let expected_a = format!("a/{rel}");
    let expected_b = format!("b/{rel}");
    let mut headers = 0usize;
    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            headers += 1;
            if !(rest.starts_with(&expected_a) && rest.ends_with(&expected_b)) {
                return msg("the patch does not match the selected file");
            }
        }
    }
    if headers != 1 {
        return msg("the patch must describe exactly one file");
    }

    let mut args: Vec<&str> = vec!["apply", "--cached", "--whitespace=nowarn"];
    if reverse {
        args.push("--reverse");
    }
    run_ok_stdin(root, &args, patch).await?;
    state(root).await
}

const RANGE_ALLOWED: &str =
    "-._/~^@{}:0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn validate_range(range: &str) -> GResult<()> {
    if range.trim().is_empty() || range.starts_with('-') {
        return msg("invalid revision range");
    }
    if !range.chars().all(|c| RANGE_ALLOWED.contains(c)) {
        return msg("invalid revision range");
    }
    Ok(())
}

/// Recent commit messages, used as model context for PR/release text.
pub async fn commit_context(root: &str, range: Option<&str>, limit: usize) -> GResult<String> {
    let limit = limit.clamp(1, 200).to_string();
    let mut args: Vec<&str> = vec!["log"];
    if let Some(r) = range {
        validate_range(r)?;
        args.push(r);
    }
    args.push("-n");
    args.push(&limit);
    args.push("--pretty=format:%s%n%b%n---");
    let out = run_ok(root, &args).await?;
    Ok(redact_secrets(&out))
}

pub async fn diff_stat_range(root: &str, range: &str) -> GResult<String> {
    validate_range(range)?;
    let out = run_ok(root, &["diff", "--stat", range]).await?;
    Ok(redact_secrets(&out))
}

// ---------------------------------------------------------------------------
// Reflog, tags, remotes, compare, file history and search
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReflogEntry {
    pub index: usize,
    pub selector: String,
    pub oid: String,
    pub short_oid: String,
    pub action: String,
    pub subject: String,
}

pub async fn reflog(root: &str, limit: usize) -> GResult<Vec<ReflogEntry>> {
    let limit = limit.clamp(1, 200).to_string();
    let out = run_ok(
        root,
        &["reflog", "-n", &limit, "--format=%H%x1f%h%x1f%gs%x1f%x1e"],
    )
    .await?;
    Ok(out
        .split('\x1e')
        .filter(|r| !r.trim().is_empty())
        .enumerate()
        .filter_map(|(index, record)| {
            let record = record.trim_start_matches('\n');
            let mut f = record.splitn(4, '\x1f');
            let oid = f.next()?.to_string();
            let short_oid = f.next()?.to_string();
            let summary = f.next().unwrap_or("").to_string();
            let (action, subject) = match summary.split_once(": ") {
                Some((a, s)) => (a.to_string(), s.to_string()),
                None => (summary, String::new()),
            };
            Some(ReflogEntry {
                index,
                selector: format!("HEAD@{{{index}}}"),
                oid,
                short_oid,
                action,
                subject,
            })
        })
        .collect())
}

/// Soft-undoes the last commit: the changes return to the index.
pub async fn undo_last_commit(root: &str, confirm: bool) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    if !confirm {
        return msg("undoing a commit requires explicit confirmation");
    }
    let parent = run_raw(root, &["rev-parse", "--verify", "HEAD~1"]).await?;
    if parent.code != 0 {
        return msg("this is the first commit — there is nothing to undo");
    }
    campaign_guard(root).await?;
    run_ok(root, &["reset", "--soft", "HEAD~1"]).await?;
    state(root).await
}

/// Refuses to rewrite a branch whose HEAD is already published.
async fn campaign_guard(root: &str) -> GResult<()> {
    let summary = read_summary(root).await?;
    if summary.upstream.is_some() && summary.ahead == 0 {
        return msg(
            "the last commit is already pushed; undoing it would rewrite published history",
        );
    }
    Ok(())
}

fn validate_oid(oid: &str) -> GResult<()> {
    if oid.len() < 4 || oid.len() > 40 || !oid.chars().all(|c| c.is_ascii_hexdigit()) {
        return msg("invalid commit id");
    }
    Ok(())
}

pub async fn branch_from(root: &str, name: &str, oid: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_branch_name(name).await?;
    validate_oid(oid)?;
    run_ok(root, &["switch", "-c", name, oid]).await?;
    state(root).await
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    pub name: String,
    pub short_oid: String,
    pub subject: String,
}

pub async fn tags(root: &str) -> GResult<Vec<TagInfo>> {
    let out = run_ok(
        root,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:short)\t%(objectname:short)\t%(subject)",
            "refs/tags",
        ],
    )
    .await?;
    Ok(out
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|line| {
            let mut f = line.splitn(3, '\t');
            let name = f.next()?.to_string();
            let short_oid = f.next().unwrap_or("").to_string();
            let subject = f.next().unwrap_or("").to_string();
            Some(TagInfo {
                name,
                short_oid,
                subject,
            })
        })
        .collect())
}

fn validate_rev_arg(rev: &str) -> GResult<()> {
    if rev.starts_with('-') || rev.len() > 200 {
        return msg("invalid revision");
    }
    if !rev
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-._/~^@{}:".contains(c))
    {
        return msg("invalid revision");
    }
    Ok(())
}

pub async fn create_tag(
    root: &str,
    name: &str,
    message: Option<String>,
    target: Option<String>,
) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_tag_name(name).await?;
    let has_message = message
        .as_deref()
        .map(|m| !m.trim().is_empty())
        .unwrap_or(false);
    let mut args: Vec<String> = vec!["tag".into()];
    if has_message {
        args.push("-a".into());
        args.push(name.to_string());
        args.push(format!("-m={}", message.unwrap_or_default()));
    } else {
        args.push(name.to_string());
    }
    if let Some(target) = target.filter(|t| !t.trim().is_empty()) {
        validate_rev_arg(&target)?;
        args.push(target);
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_ok(root, &refs).await?;
    state(root).await
}

pub async fn delete_tag(root: &str, name: &str, confirm: bool) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    if !confirm {
        return msg("deleting a tag requires explicit confirmation");
    }
    validate_tag_name(name).await?;
    run_ok(root, &["tag", "-d", "--", name]).await?;
    state(root).await
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInfo {
    pub name: String,
    pub url: String,
}

pub async fn remotes(root: &str) -> GResult<Vec<RemoteInfo>> {
    let out = run_ok(root, &["remote", "-v"]).await?;
    let mut names: Vec<String> = Vec::new();
    let mut result = Vec::new();
    for line in out.lines() {
        let mut f = line.split_whitespace();
        let Some(name) = f.next() else { continue };
        if names.iter().any(|n| n == name) {
            continue;
        }
        names.push(name.to_string());
        result.push(RemoteInfo {
            name: name.to_string(),
            url: f.next().unwrap_or("").to_string(),
        });
    }
    Ok(result)
}

fn validate_remote_name(name: &str) -> GResult<()> {
    if name.is_empty()
        || name.len() > 100
        || name.starts_with('-')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return msg("invalid remote name");
    }
    Ok(())
}

/// Git's `ext::` transport executes a command locally. Never accept it.
pub(crate) fn validate_remote_url(url: &str) -> GResult<()> {
    let url = url.trim();
    if url.is_empty() || url.len() > 2000 || url.starts_with('-') {
        return msg("invalid remote URL");
    }
    if url.contains('\n') || url.contains('\r') {
        return msg("invalid remote URL");
    }
    let lower = url.to_ascii_lowercase();
    for scheme in ["ext::", "fd::"] {
        if lower.starts_with(scheme) || lower.contains(&format!(" {}", scheme)) {
            return msg("that transport is not allowed");
        }
    }
    Ok(())
}

pub async fn remote_add(root: &str, name: &str, url: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_remote_name(name)?;
    validate_remote_url(url)?;
    run_ok(root, &["remote", "add", name, url.trim()]).await?;
    state(root).await
}

pub async fn remote_set_url(root: &str, name: &str, url: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_remote_name(name)?;
    validate_remote_url(url)?;
    run_ok(root, &["remote", "set-url", name, url.trim()]).await?;
    state(root).await
}

pub async fn remote_remove(root: &str, name: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    validate_remote_name(name)?;
    run_ok(root, &["remote", "remove", name]).await?;
    state(root).await
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileStat {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CompareResult {
    pub base: String,
    pub head: String,
    pub ahead: u32,
    pub behind: u32,
    pub commits: Vec<CommitInfo>,
    pub files: Vec<FileStat>,
    pub additions: u64,
    pub deletions: u64,
}

pub async fn compare(root: &str, base: &str, head: &str) -> GResult<CompareResult> {
    validate_branch_name(base).await?;
    validate_branch_name(head).await?;
    let range = format!("{base}...{head}");

    let counts = run_ok(root, &["rev-list", "--left-right", "--count", &range]).await?;
    let mut it = counts.split_whitespace();
    let behind: u32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let ahead: u32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);

    let log_range = format!("{base}..{head}");
    let out = run_ok(
        root,
        &[
            "log",
            "-n",
            "100",
            "--pretty=format:%H%x1f%h%x1f%an%x1f%at%x1f%s%x1e",
            &log_range,
        ],
    )
    .await?;
    let commits: Vec<CommitInfo> = out
        .split('\x1e')
        .filter(|r| !r.trim().is_empty())
        .filter_map(|record| {
            let record = record.trim_start_matches('\n');
            let mut f = record.splitn(5, '\x1f');
            Some(CommitInfo {
                id: f.next()?.to_string(),
                short_id: f.next()?.to_string(),
                author: f.next()?.to_string(),
                time: f.next().and_then(|t| t.parse().ok()).unwrap_or(0),
                summary: f.next().unwrap_or("").to_string(),
                ahead: false,
            })
        })
        .collect();

    let numstat = run_raw(root, &["diff", "--numstat", &range]).await?;
    let mut files = Vec::new();
    let mut additions = 0u64;
    let mut deletions = 0u64;
    if numstat.code == 0 {
        for line in numstat.stdout.lines() {
            let mut f = line.splitn(3, '\t');
            let add = f.next().unwrap_or("0");
            let del = f.next().unwrap_or("0");
            let path = f.next().unwrap_or("").to_string();
            let add_n = add.parse::<u64>().unwrap_or(0);
            let del_n = del.parse::<u64>().unwrap_or(0);
            additions += add_n;
            deletions += del_n;
            if !path.is_empty() {
                files.push(FileStat {
                    path,
                    additions: add_n,
                    deletions: del_n,
                });
            }
        }
    }

    Ok(CompareResult {
        base: base.to_string(),
        head: head.to_string(),
        ahead,
        behind,
        commits,
        files,
        additions,
        deletions,
    })
}

pub async fn file_history(root: &str, path: &str, limit: usize) -> GResult<Vec<CommitInfo>> {
    let rel = safe_rel_path(path)?;
    let limit = limit.clamp(1, 100).to_string();
    let out = run_ok(
        root,
        &[
            "log",
            "--follow",
            "-n",
            &limit,
            "--pretty=format:%H%x1f%h%x1f%an%x1f%at%x1f%s%x1e",
            "--",
            &rel,
        ],
    )
    .await?;
    Ok(out
        .split('\x1e')
        .filter(|r| !r.trim().is_empty())
        .filter_map(|record| {
            let record = record.trim_start_matches('\n');
            let mut f = record.splitn(5, '\x1f');
            Some(CommitInfo {
                id: f.next()?.to_string(),
                short_id: f.next()?.to_string(),
                author: f.next()?.to_string(),
                time: f.next().and_then(|t| t.parse().ok()).unwrap_or(0),
                summary: f.next().unwrap_or("").to_string(),
                ahead: false,
            })
        })
        .collect())
}

pub async fn search_commits(root: &str, query: &str, limit: usize) -> GResult<Vec<CommitInfo>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.chars().count() > 200 || query.contains('\0') {
        return msg("invalid search query");
    }
    let limit = limit.clamp(1, 100).to_string();
    let grep = format!("--grep={query}");
    let out = run_ok(
        root,
        &[
            "log",
            "--all",
            "--fixed-strings",
            "--regexp-ignore-case",
            &grep,
            "-n",
            &limit,
            "--pretty=format:%H%x1f%h%x1f%an%x1f%at%x1f%s%x1e",
        ],
    )
    .await?;
    Ok(out
        .split('\x1e')
        .filter(|r| !r.trim().is_empty())
        .filter_map(|record| {
            let record = record.trim_start_matches('\n');
            let mut f = record.splitn(5, '\x1f');
            Some(CommitInfo {
                id: f.next()?.to_string(),
                short_id: f.next()?.to_string(),
                author: f.next()?.to_string(),
                time: f.next().and_then(|t| t.parse().ok()).unwrap_or(0),
                summary: f.next().unwrap_or("").to_string(),
                ahead: false,
            })
        })
        .collect())
}

/// Project-specific rules the model should follow, e.g. commit conventions.
pub fn read_repo_rules(root: &str) -> String {
    let path = Path::new(root).join(".gitwright").join("rules.md");
    match std::fs::read_to_string(path) {
        Ok(text) => text.chars().take(4000).collect(),
        Err(_) => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Blame
// ---------------------------------------------------------------------------

const MAX_BLAME_LINES: usize = 3000;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    pub oid: String,
    pub short_oid: String,
    pub author: String,
    pub author_time: u64,
    pub summary: String,
    pub line_no: u32,
    pub content: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BlameResult {
    pub path: String,
    pub revision: Option<String>,
    pub lines: Vec<BlameLine>,
    pub truncated: bool,
    pub binary: bool,
}

pub fn parse_blame(out: &str, path: String, revision: Option<String>) -> BlameResult {
    let mut lines: Vec<BlameLine> = Vec::new();
    let mut pending: Option<(String, u32)> = None;
    let mut author = String::new();
    let mut author_time: u64 = 0;
    let mut summary = String::new();

    for line in out.lines() {
        if let Some((oid, line_no)) = pending.take() {
            if let Some(content) = line.strip_prefix('\t') {
                lines.push(BlameLine {
                    short_oid: oid.chars().take(7).collect(),
                    oid,
                    author: author.clone(),
                    author_time,
                    summary: summary.clone(),
                    line_no,
                    content: content.to_string(),
                });
                continue;
            }
            if let Some(v) = line.strip_prefix("author ") {
                author = v.to_string();
            } else if let Some(v) = line.strip_prefix("author-time ") {
                author_time = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("summary ") {
                summary = v.to_string();
            }
            pending = Some((oid, line_no));
            continue;
        }

        let mut parts = line.split(' ');
        let oid = parts.next().unwrap_or("");
        if oid.len() == 40 && oid.chars().all(|c| c.is_ascii_hexdigit()) {
            let _orig = parts.next();
            if let Some(final_no) = parts.next().and_then(|v| v.parse::<u32>().ok()) {
                pending = Some((oid.to_string(), final_no));
                author.clear();
                author_time = 0;
                summary.clear();
            }
        }
    }

    let truncated = lines.len() > MAX_BLAME_LINES;
    lines.truncate(MAX_BLAME_LINES);
    BlameResult {
        path,
        revision,
        lines,
        truncated,
        binary: false,
    }
}

pub async fn blame(root: &str, path: &str, rev: Option<String>) -> GResult<BlameResult> {
    let rel = safe_rel_path(path)?;
    let full = Path::new(root).join(&rel);
    if !full.exists() {
        return msg(format!("file not found: {rel}"));
    }

    if let Ok(sample) = std::fs::read(&full) {
        if sample.iter().take(8000).any(|b| *b == 0) {
            return Ok(BlameResult {
                path: rel,
                revision: rev,
                lines: Vec::new(),
                truncated: false,
                binary: true,
            });
        }
    }

    let range = format!("1,{}", MAX_BLAME_LINES + 1);
    let mut args: Vec<String> = vec![
        "blame".into(),
        "-L".into(),
        range,
        "--line-porcelain".into(),
        "--".into(),
    ];
    let mut revision = None;
    if let Some(r) = rev.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        validate_rev_arg(r)?;
        revision = Some(r.to_string());
        let path_arg = args.pop().unwrap_or_else(|| "--".into());
        args.push(r.to_string());
        args.push(path_arg);
    }
    args.push(rel.clone());

    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let out = run_ok(root, &refs).await?;
    Ok(parse_blame(&out, rel, revision))
}

// ---------------------------------------------------------------------------
// Commit details
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitFile {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetails {
    pub oid: String,
    pub short_oid: String,
    pub author: String,
    pub author_email: String,
    pub author_time: u64,
    pub committer: String,
    pub committer_time: u64,
    pub subject: String,
    pub body: String,
    pub parents: Vec<String>,
    pub files: Vec<CommitFile>,
    pub additions: u64,
    pub deletions: u64,
    pub is_merge: bool,
}

/// First parent of `oid`, if any. Used so merge commits diff against it
/// instead of returning an empty listing.
async fn first_parent(root: &str, oid: &str) -> GResult<Option<String>> {
    let out = run_ok(root, &["rev-list", "--parents", "-n", "1", oid]).await?;
    let mut parts = out.split_whitespace();
    let _self = parts.next();
    Ok(parts.next().map(|s| s.to_string()))
}

async fn changed_files(root: &str, oid: &str, parent: Option<&str>) -> GResult<Vec<CommitFile>> {
    let out = match parent {
        Some(parent) => {
            run_raw(
                root,
                &[
                    "-c",
                    "core.quotePath=false",
                    "diff",
                    "--numstat",
                    parent,
                    oid,
                ],
            )
            .await?
        }
        None => {
            run_raw(
                root,
                &[
                    "-c",
                    "core.quotePath=false",
                    "show",
                    "--numstat",
                    "--format=",
                    oid,
                ],
            )
            .await?
        }
    };

    if out.code != 0 {
        return Ok(Vec::new());
    }

    Ok(out
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| {
            let mut f = line.splitn(3, '\t');
            let additions = f.next().unwrap_or("0");
            let deletions = f.next().unwrap_or("0");
            let path = f.next()?.to_string();
            if path.is_empty() {
                return None;
            }
            Some(CommitFile {
                path,
                additions: additions.parse().unwrap_or(0),
                deletions: deletions.parse().unwrap_or(0),
            })
        })
        .collect())
}

pub async fn commit_details(root: &str, oid: &str) -> GResult<CommitDetails> {
    validate_oid(oid)?;

    let out = run_ok(
        root,
        &[
            "show",
            "-s",
            "--format=%H%x1f%h%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ct%x1f%s%x1f%b%x1f%P",
            oid,
        ],
    )
    .await?;

    let mut f = out.splitn(10, '\x1f');
    let full_oid = f.next().unwrap_or("").trim().to_string();
    let short_oid = f.next().unwrap_or("").trim().to_string();
    let author = f.next().unwrap_or("").to_string();
    let author_email = f.next().unwrap_or("").to_string();
    let author_time = f.next().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    let committer = f.next().unwrap_or("").to_string();
    let committer_time = f.next().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    let subject = f.next().unwrap_or("").to_string();
    let body = f.next().unwrap_or("").trim().to_string();
    let parents: Vec<String> = f
        .next()
        .unwrap_or("")
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();

    let parent = parents.first().map(|s| s.as_str());
    let files = changed_files(root, &full_oid, parent).await?;
    let additions = files.iter().map(|f| f.additions).sum();
    let deletions = files.iter().map(|f| f.deletions).sum();

    Ok(CommitDetails {
        oid: full_oid,
        short_oid,
        author,
        author_email,
        author_time,
        committer,
        committer_time,
        subject,
        body,
        is_merge: parents.len() > 1,
        parents,
        files,
        additions,
        deletions,
    })
}

pub async fn commit_file_diff(root: &str, oid: &str, path: &str) -> GResult<DiffPayload> {
    validate_oid(oid)?;
    let rel = safe_rel_path(path)?;
    let parent = first_parent(root, oid).await?;

    let patch = match parent.as_deref() {
        Some(parent) => {
            run_ok(
                root,
                &[
                    "diff",
                    "--no-color",
                    "--no-ext-diff",
                    parent,
                    oid,
                    "--",
                    &rel,
                ],
            )
            .await?
        }
        None => {
            run_ok(
                root,
                &[
                    "show",
                    "--format=",
                    "--no-color",
                    "--no-ext-diff",
                    oid,
                    "--",
                    &rel,
                ],
            )
            .await?
        }
    };

    Ok(build_diff(rel, patch))
}

// ---------------------------------------------------------------------------
// Cloning
// ---------------------------------------------------------------------------

const CLONE_TIMEOUT: Duration = Duration::from_secs(1800);

/// Progress callback for long-running commands (clone).
pub type ProgressSink = Arc<dyn Fn(String) + Send + Sync>;

/// Convenience wrapper used by tests (the command streams progress instead).
#[allow(dead_code)]
pub async fn clone_repo(url: &str, destination: &str, depth: Option<u32>) -> GResult<RepoState> {
    clone_repo_stream(
        url,
        destination,
        depth,
        None,
        Arc::new(|_| {}),
        Arc::new(AtomicBool::new(false)),
    )
    .await
}

fn cleanup_failed_destination(destination: &str, existed: bool) {
    if !existed {
        let _ = std::fs::remove_dir_all(destination);
    }
}

/// Clones with live stderr progress and cooperative cancellation.
pub async fn clone_repo_stream(
    url: &str,
    destination: &str,
    depth: Option<u32>,
    branch: Option<String>,
    on_progress: ProgressSink,
    cancel: Arc<AtomicBool>,
) -> GResult<RepoState> {
    validate_remote_url(url)?;

    let destination = destination.trim();
    if destination.is_empty() || destination.starts_with('-') || destination.contains('\n') {
        return msg("invalid destination path");
    }
    let dest = Path::new(destination);
    if !dest.is_absolute() {
        return msg("choose an absolute destination path");
    }

    let dest_existed = dest.exists();
    if dest_existed {
        if !dest.is_dir() {
            return msg("the destination already exists and is not a folder");
        }
        let empty = std::fs::read_dir(dest)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false);
        if !empty {
            return msg("the destination folder is not empty");
        }
    }

    let parent = dest
        .parent()
        .ok_or_else(|| GitError::Message("invalid destination path".into()))?;
    if !parent.is_dir() {
        return msg("the destination's parent folder does not exist");
    }
    let parent = parent.to_string_lossy().to_string();

    let mut args: Vec<String> = vec!["clone".into(), "--progress".into()];
    if let Some(depth) = depth.filter(|d| *d > 0) {
        args.push("--depth".into());
        args.push(depth.min(1000).to_string());
    }
    if let Some(branch) = branch.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
        validate_branch_name(branch).await?;
        args.push("--branch".into());
        args.push(branch.to_string());
        // Check out that branch but still fetch every branch.
        args.push("--no-single-branch".into());
    }
    // `--` keeps option-like URLs and paths from being parsed as flags.
    args.push("--".into());
    args.push(url.trim().to_string());
    args.push(destination.to_string());

    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(&parent)
        .args(&args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PROGRESS_DELAY", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return msg("`git` was not found on PATH. Install Git and restart the app.")
        }
        Err(e) => return Err(GitError::Failed(format!("could not spawn git: {e}"))),
    };

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| GitError::Failed("could not read git output".into()))?;

    // git writes progress with \r, not \n; split on both and forward as lines.
    let sink = on_progress.clone();
    let reader = tokio::spawn(async move {
        let mut stderr = stderr;
        let mut buf = [0u8; 4096];
        let mut pending = String::new();
        let mut tail: Vec<String> = Vec::new();

        loop {
            let read = match stderr.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            pending.push_str(&String::from_utf8_lossy(&buf[..read]));

            while let Some(index) = pending.find(['\r', '\n']) {
                let line = pending[..index].trim().to_string();
                pending.drain(..=index);
                if line.is_empty() {
                    continue;
                }
                tail.push(line.clone());
                if tail.len() > 20 {
                    tail.remove(0);
                }
                sink(line);
            }
        }

        let rest = pending.trim().to_string();
        if !rest.is_empty() {
            tail.push(rest.clone());
            sink(rest);
        }
        tail
    });

    let started = Instant::now();
    let status = loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill().await;
            let _ = reader.await;
            cleanup_failed_destination(destination, dest_existed);
            return msg("clone cancelled");
        }
        if started.elapsed() > CLONE_TIMEOUT {
            let _ = child.kill().await;
            let _ = reader.await;
            cleanup_failed_destination(destination, dest_existed);
            return msg("clone timed out");
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => tokio::time::sleep(Duration::from_millis(120)).await,
            Err(e) => {
                let _ = reader.await;
                cleanup_failed_destination(destination, dest_existed);
                return Err(GitError::Failed(format!("could not wait for git: {e}")));
            }
        }
    };

    let tail = reader.await.unwrap_or_default();
    if !status.success() {
        cleanup_failed_destination(destination, dest_existed);
        let detail = tail.last().cloned().unwrap_or_default();
        return Err(GitError::Failed(if detail.is_empty() {
            "git clone failed".to_string()
        } else {
            detail
        }));
    }

    let root = resolve_root(destination).await?;
    state(&root).await
}

// ---------------------------------------------------------------------------
// Remote branches (for the clone dialog)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteBranch {
    pub name: String,
    pub oid: String,
}

/// Lists heads on a remote without cloning. Uses the user's git credentials.
pub async fn remote_branches(url: &str) -> GResult<Vec<RemoteBranch>> {
    validate_remote_url(url)?;
    let out = run_raw_timeout(
        ".",
        &["ls-remote", "--heads", "--", url.trim()],
        Duration::from_secs(120),
    )
    .await?;

    if out.code != 0 {
        let detail = out.stderr.trim();
        return Err(GitError::Failed(if detail.is_empty() {
            "git ls-remote failed".to_string()
        } else {
            detail.to_string()
        }));
    }

    let mut branches: Vec<RemoteBranch> = out
        .stdout
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(2, '\t');
            let oid = parts.next()?.trim().to_string();
            let refname = parts.next()?.trim();
            let name = refname.strip_prefix("refs/heads/")?.to_string();
            if oid.is_empty() || name.is_empty() {
                return None;
            }
            Some(RemoteBranch { name, oid })
        })
        .take(3000)
        .collect();
    branches.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(branches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// macOS reports a temporary directory as `/var/...` while git resolves it
    /// through the `/private/var` symlink; compare the real paths.
    fn same_path(left: &str, right: &str) -> bool {
        let resolve = |value: &str| {
            std::fs::canonicalize(value).unwrap_or_else(|_| Path::new(value).to_path_buf())
        };
        resolve(left) == resolve(right)
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        dir
    }

    #[test]
    fn encodes_the_push_credential_header() {
        let header = basic_auth_header("x-access-token", "secret");
        let encoded = header
            .strip_prefix("AUTHORIZATION: basic ")
            .expect("basic header");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("base64");
        assert_eq!(String::from_utf8(decoded).unwrap(), "x-access-token:secret");
    }

    #[tokio::test]
    async fn pushes_with_a_token_header_to_a_local_remote() {
        let dir = repo();
        let root = dir.path().to_str().unwrap();
        fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
        stage(root, &["a.txt".to_string()]).await.unwrap();
        commit(root, "feat: add a", false, true).await.unwrap();

        let bare = tempfile::tempdir().unwrap();
        sh(bare.path(), &["init", "--bare", "-b", "main"]);
        remote_add(root, "origin", bare.path().to_str().unwrap())
            .await
            .unwrap();

        push_with_token(
            root,
            "origin",
            "main",
            true,
            "github.com",
            "x-access-token",
            "secret",
        )
        .await
        .unwrap();

        let out = std::process::Command::new("git")
            .arg("--git-dir")
            .arg(bare.path())
            .args(["rev-parse", "--verify", "main"])
            .output()
            .unwrap();
        assert!(out.status.success());
    }

    #[test]
    fn redacts_the_token_from_push_errors() {
        let text = redact_secret("failed with abc123 and c2VjcmV0", &["abc123", "c2VjcmV0"]);
        assert!(!text.contains("abc123"));
        assert!(!text.contains("c2VjcmV0"));
        assert!(text.contains("[redacted]"));
    }

    #[test]
    fn explains_a_missing_identity() {
        let hint =
            identity_hint("Committer identity unknown\n\n*** Please tell me who you are.").unwrap();
        assert!(hint.contains("Settings"));
        assert!(identity_hint("merge conflict in a.txt").is_none());
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[test]
    fn parses_porcelain_v2_records() {
        let raw = "1 .M N... 100644 100644 100644 abc abc src/a.rs\0\
                   2 R. N... 100644 100644 100644 abc abc R100 new.rs\0old.rs\0\
                   ? untracked dir/file.txt\0";
        let files = parse_status(raw);
        assert_eq!(files.len(), 3);
        let renamed = files.iter().find(|f| f.path == "new.rs").unwrap();
        assert_eq!(renamed.orig_path.as_deref(), Some("old.rs"));
        assert!(
            renamed.staged && !renamed.unstaged,
            "R. must be staged-only"
        );
        let modified = files.iter().find(|f| f.path == "src/a.rs").unwrap();
        assert!(
            !modified.staged && modified.unstaged,
            ".M must be worktree-only"
        );
        let untracked = files
            .iter()
            .find(|f| f.path == "untracked dir/file.txt")
            .unwrap();
        assert!(untracked.untracked);
    }

    #[tokio::test]
    async fn stages_commits_and_branches() {
        let dir = repo();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "hello\n").unwrap();

        let st = state(&root).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "a.txt" && f.untracked));
        assert!(st.summary.protected_branch);

        let st = stage(&root, &["a.txt".to_string()]).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "a.txt" && f.staged));

        let err = commit(&root, "feat: add a", false, false)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("protected branch"), "unexpected: {err}");

        let res = commit(&root, "feat: add a", false, true).await.unwrap();
        assert_eq!(res.state.commits.len(), 1);

        let st = create_branch(&root, "feat/x", true).await.unwrap();
        assert_eq!(st.summary.branch, "feat/x");
        assert!(!st.summary.protected_branch);

        fs::write(dir.path().join("a.txt"), "hello world\n").unwrap();
        let diff = file_diff(&root, "a.txt", false).await.unwrap();
        assert_eq!(diff.additions, 1);
        assert_eq!(diff.deletions, 1);
    }

    #[tokio::test]
    async fn rejects_path_traversal_and_bad_refs() {
        let dir = repo();
        let root = root(&dir);
        assert!(stage(&root, &["../escape".to_string()]).await.is_err());
        assert!(stage(&root, &["/etc/passwd".to_string()]).await.is_err());
        assert!(create_branch(&root, "bad branch name", true).await.is_err());
    }

    #[tokio::test]
    async fn initializes_a_repository_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_str().unwrap().to_string();
        fs::write(dir.path().join("notes.txt"), "hello\n").unwrap();

        let st = init_repo(&path).await.unwrap();
        assert_eq!(st.summary.branch, "main");
        assert!(!st.summary.has_commits);
        assert!(st
            .files
            .iter()
            .any(|f| f.path == "notes.txt" && f.untracked));
        assert!(Path::new(&path).join(".git").is_dir());

        // Calling it again opens the same repository instead of nesting one.
        let again = init_repo(&path).await.unwrap();
        assert!(same_path(&again.summary.root, &path));

        // A folder inside another repository gets its own repository, which is
        // what an explicit "initialize here" means.
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();
        let nested_state = init_repo(nested.to_str().unwrap()).await.unwrap();
        assert!(same_path(
            &nested_state.summary.root,
            nested.to_str().unwrap()
        ));
        assert!(nested.join(".git").is_dir());

        let file = dir.path().join("notes.txt");
        assert!(init_repo(file.to_str().unwrap()).await.is_err());
    }

    #[tokio::test]
    async fn browses_and_edits_files() {
        let dir = repo();
        let root = root(&dir);

        let st = write_file(&root, "src/app.js", "export const a = 1;\n")
            .await
            .unwrap();
        assert!(st
            .files
            .iter()
            .any(|f| f.path == "src/app.js" && f.untracked));

        let text = read_file(&root, "src/app.js").unwrap();
        assert_eq!(text.text, "export const a = 1;\n");
        assert!(!text.binary);
        assert!(!text.truncated);

        let top = list_dir(&root, None, false).await.unwrap();
        assert!(top.entries.iter().any(|e| e.name == "src" && e.is_dir));
        assert!(!top.truncated);
        assert_eq!(top.total, top.entries.len());
        let inner = list_dir(&root, Some("src"), false).await.unwrap();
        assert!(inner
            .entries
            .iter()
            .any(|e| e.name == "app.js" && !e.is_dir));

        // Ignored paths are hidden by default and shown on request.
        fs::write(dir.path().join(".gitignore"), "logs/\nignored.txt\n").unwrap();
        fs::write(dir.path().join("kept.txt"), "x\n").unwrap();
        fs::write(dir.path().join("ignored.txt"), "x\n").unwrap();
        create_dir(&root, "logs").await.unwrap();
        fs::write(dir.path().join("logs").join("a.txt"), "x\n").unwrap();

        let hidden = list_dir(&root, None, false).await.unwrap();
        assert!(hidden.entries.iter().any(|e| e.name == "kept.txt"));
        assert!(!hidden.entries.iter().any(|e| e.name == "ignored.txt"));
        assert!(!hidden.entries.iter().any(|e| e.name == "logs"));

        let all = list_dir(&root, None, true).await.unwrap();
        assert!(all.entries.iter().any(|e| e.name == "ignored.txt"));
        assert!(all.entries.iter().any(|e| e.name == "logs" && e.is_dir));

        create_dir(&root, "docs").await.unwrap();
        rename_path(&root, "src/app.js", "docs/app.js")
            .await
            .unwrap();
        assert!(dir.path().join("docs/app.js").exists());
        delete_path(&root, "docs").await.unwrap();
        assert!(!dir.path().join("docs").exists());

        // Escapes, `.git` and the repository root are refused.
        assert!(write_file(&root, "../escape.txt", "x").await.is_err());
        assert!(write_file(&root, ".git/config", "x").await.is_err());
        assert!(read_file(&root, "../Cargo.toml").is_err());
        assert!(delete_path(&root, "").await.is_err());
        assert!(delete_path(&root, ".").await.is_err());

        // Binary content is reported and never round-tripped as text.
        fs::write(dir.path().join("logo.bin"), [0u8, 1, 2]).unwrap();
        let bin = read_file(&root, "logo.bin").unwrap();
        assert!(bin.binary);
        assert!(bin.text.is_empty());
    }

    #[tokio::test]
    async fn unstages_without_losing_the_file() {
        let dir = repo();
        let root = root(&dir);
        fs::write(dir.path().join("b.txt"), "x\n").unwrap();
        stage(&root, &["b.txt".to_string()]).await.unwrap();
        let st = unstage(&root, &["b.txt".to_string()]).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "b.txt" && f.untracked));
        assert!(dir.path().join("b.txt").exists());
    }

    #[test]
    fn redacts_credential_like_lines() {
        let out = redact_secrets("api_key = super-secret\nnormal line\n");
        assert!(!out.contains("super-secret"));
        assert!(out.contains("normal line"));
    }
}

#[cfg(test)]
mod tests_clone {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn source_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(
            dir.path().join("a.txt"),
            "one
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: first"]);
        dir
    }

    #[tokio::test]
    async fn clones_into_a_new_folder() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("cloned");

        let st = clone_repo(src.path().to_str().unwrap(), dest.to_str().unwrap(), None)
            .await
            .unwrap();

        assert!(dest.join("a.txt").exists());
        assert_eq!(st.summary.name, "cloned");
        assert_eq!(st.commits.len(), 1);
    }

    #[tokio::test]
    async fn streams_clone_progress() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("streamed");
        let lines: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink_lines = lines.clone();
        let sink: ProgressSink = Arc::new(move |line| {
            sink_lines.lock().unwrap().push(line);
        });

        clone_repo_stream(
            src.path().to_str().unwrap(),
            dest.to_str().unwrap(),
            None,
            None,
            sink,
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();

        let captured = lines.lock().unwrap().clone();
        assert!(
            captured
                .iter()
                .any(|l| l.to_lowercase().contains("cloning")),
            "expected a cloning line, got {:?}",
            captured
        );
    }

    #[tokio::test]
    async fn clones_a_specific_branch() {
        let src = source_repo();
        sh(src.path(), &["branch", "dev"]);
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("dev-clone");

        let st = clone_repo_stream(
            src.path().to_str().unwrap(),
            dest.to_str().unwrap(),
            None,
            Some("dev".into()),
            Arc::new(|_| {}),
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();

        assert_eq!(st.summary.branch, "dev");
    }

    #[tokio::test]
    async fn lists_and_checks_out_remote_branches() {
        let src = source_repo();
        let bare = tempfile::tempdir().unwrap();
        sh(bare.path(), &["init", "--bare", "-b", "main"]);
        let bare_url = bare.path().to_str().unwrap().to_string();
        sh(src.path(), &["remote", "add", "origin", &bare_url]);
        sh(src.path(), &["push", "-q", "-u", "origin", "main"]);
        sh(src.path(), &["branch", "dev"]);
        sh(src.path(), &["push", "-q", "origin", "dev"]);

        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("remote-clone");
        let st = clone_repo(&bare_url, dest.to_str().unwrap(), None)
            .await
            .unwrap();
        let root = dest.to_str().unwrap().to_string();

        // A clone only creates the default branch locally.
        assert_eq!(st.branches.len(), 1);
        let dev = st
            .remote_branches
            .iter()
            .find(|b| b.branch == "dev")
            .expect("dev should be listed as a remote branch");
        assert_eq!(dev.remote, "origin");
        assert!(!dev.has_local);
        assert!(
            st.remote_branches.iter().all(|b| b.branch != "HEAD"),
            "origin/HEAD is a symbolic ref and must be skipped"
        );

        let st = checkout_remote_branch(&root, "origin", "dev")
            .await
            .unwrap();
        assert_eq!(st.summary.branch, "dev");
        assert_eq!(st.summary.upstream.as_deref(), Some("origin/dev"));
        assert!(
            st.remote_branches
                .iter()
                .find(|b| b.branch == "dev")
                .unwrap()
                .has_local
        );

        // Calling it again switches to the local branch instead of failing.
        let st = checkout_remote_branch(&root, "origin", "dev")
            .await
            .unwrap();
        assert_eq!(st.summary.branch, "dev");

        assert!(checkout_remote_branch(&root, "origin", "missing")
            .await
            .is_err());
        assert!(checkout_remote_branch(&root, "nope", "main").await.is_err());
    }

    #[tokio::test]
    async fn merges_renames_and_pushes_tags_and_branch_deletes() {
        let src = source_repo();
        let bare = tempfile::tempdir().unwrap();
        sh(bare.path(), &["init", "--bare", "-b", "main"]);
        let bare_url = bare.path().to_str().unwrap().to_string();
        sh(src.path(), &["remote", "add", "origin", &bare_url]);
        sh(src.path(), &["push", "-q", "-u", "origin", "main"]);

        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("work");
        clone_repo(&bare_url, dest.to_str().unwrap(), None)
            .await
            .unwrap();
        let root = dest.to_str().unwrap().to_string();
        // A merge commit needs a committer identity; CI has no global config.
        sh(Path::new(&root), &["config", "user.name", "Test"]);
        sh(
            Path::new(&root),
            &["config", "user.email", "test@example.com"],
        );

        // A feature branch with one commit, merged back with a merge commit.
        sh(Path::new(&root), &["switch", "-q", "-c", "feat/x"]);
        fs::write(Path::new(&root).join("b.txt"), "two\n").unwrap();
        sh(Path::new(&root), &["add", "."]);
        sh(Path::new(&root), &["commit", "-q", "-m", "feat: add b"]);
        sh(Path::new(&root), &["switch", "-q", "main"]);

        let merged = merge_branch(&root, "feat/x", true, None, false)
            .await
            .unwrap();
        assert!(!merged.deleted);
        let st = merged.state;
        assert_eq!(st.summary.branch, "main");
        assert!(Path::new(&root).join("b.txt").exists());
        // Initial commit, the feature commit, and the --no-ff merge commit.
        assert_eq!(st.commits.len(), 3);

        // Renaming keeps the branch and switches the HEAD when it is current.
        let st = rename_branch(&root, "feat/x", "feat/y").await.unwrap();
        assert!(st.branches.iter().any(|b| b.name == "feat/y"));
        assert!(!st.branches.iter().any(|b| b.name == "feat/x"));

        // Tags and remote branches travel through the remote.
        sh(Path::new(&root), &["tag", "v9.9.9"]);
        push_tag(&root, "origin", "v9.9.9").await.unwrap();
        sh(Path::new(&root), &["push", "-q", "origin", "feat/y"]);
        let st = delete_remote_branch(&root, "origin", "feat/y")
            .await
            .unwrap();
        assert!(!st.remote_branches.iter().any(|b| b.branch == "feat/y"));

        assert!(merge_branch(&root, "missing", false, None, false)
            .await
            .is_err());
        assert!(rename_branch(&root, "feat/y", "bad name").await.is_err());
        assert!(delete_remote_branch(&root, "nope", "feat/y").await.is_err());
    }

    #[tokio::test]
    async fn merge_conflicts_stay_open_until_resolved() {
        let src = source_repo();
        let root = src.path().to_str().unwrap().to_string();

        sh(src.path(), &["switch", "-q", "-c", "topic"]);
        fs::write(src.path().join("a.txt"), "theirs\n").unwrap();
        sh(src.path(), &["commit", "-q", "-am", "topic: change a"]);

        sh(src.path(), &["switch", "-q", "main"]);
        fs::write(src.path().join("a.txt"), "ours\n").unwrap();
        sh(src.path(), &["commit", "-q", "-am", "main: change a"]);

        let out = merge_branch(&root, "topic", false, None, true)
            .await
            .unwrap();
        assert_eq!(out.conflicts, 1);
        assert!(!out.deleted);
        assert!(out.state.summary.merging);
        assert!(out.state.summary.merge_message.is_some());
        assert!(src.path().join(".git/MERGE_HEAD").exists());

        // Take our whole file: resolved, but the merge is still open.
        let st = resolve_side(&root, "a.txt", "ours").await.unwrap();
        assert!(st.files.iter().all(|file| !file.conflicted));
        assert!(st.summary.merging);
        assert_eq!(
            fs::read_to_string(src.path().join("a.txt")).unwrap(),
            "ours\n"
        );

        // Abort restores the pre-merge state.
        let st = abort_merge(&root).await.unwrap();
        assert!(!st.summary.merging);
        assert!(!src.path().join(".git/MERGE_HEAD").exists());

        // Resolve the other way and let the normal commit finish the merge.
        let out = merge_branch(&root, "topic", false, None, false)
            .await
            .unwrap();
        assert_eq!(out.conflicts, 1);
        let st = resolve_side(&root, "a.txt", "theirs").await.unwrap();
        assert!(st
            .files
            .iter()
            .any(|file| file.path == "a.txt" && file.staged));
        let done = commit(&root, "Merge branch 'topic'", false, true)
            .await
            .unwrap();
        assert!(!done.state.summary.merging);
        assert_eq!(
            fs::read_to_string(src.path().join("a.txt")).unwrap(),
            "theirs\n"
        );

        assert!(resolve_side(&root, "a.txt", "ours").await.is_err());
        assert!(resolve_side(&root, "a.txt", "mine").await.is_err());
    }

    #[tokio::test]
    async fn merges_then_deletes_the_branch_when_asked() {
        let src = source_repo();
        sh(src.path(), &["switch", "-q", "-c", "topic"]);
        fs::write(src.path().join("b.txt"), "two\n").unwrap();
        sh(src.path(), &["add", "."]);
        sh(src.path(), &["commit", "-q", "-m", "feat: add b"]);
        sh(src.path(), &["switch", "-q", "main"]);

        let root = src.path().to_str().unwrap().to_string();
        let out = merge_branch(&root, "topic", true, None, true)
            .await
            .unwrap();
        assert!(out.deleted);
        assert!(!out.state.branches.iter().any(|b| b.name == "topic"));
        assert!(src.path().join("b.txt").exists());
    }

    #[tokio::test]
    async fn delete_branch_requires_force_when_unmerged() {
        let src = source_repo();
        let root = src.path().to_str().unwrap().to_string();
        sh(src.path(), &["switch", "-q", "-c", "topic"]);
        fs::write(src.path().join("b.txt"), "two\n").unwrap();
        sh(src.path(), &["add", "."]);
        sh(src.path(), &["commit", "-q", "-m", "feat: add b"]);
        sh(src.path(), &["switch", "-q", "main"]);

        let err = delete_branch(&root, "topic", false)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("not fully merged"), "unexpected: {err}");

        let st = delete_branch(&root, "topic", true).await.unwrap();
        assert!(!st.branches.iter().any(|branch| branch.name == "topic"));
    }

    #[tokio::test]
    async fn cancel_stops_the_clone_and_cleans_up() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("cancelled");

        let err = clone_repo_stream(
            src.path().to_str().unwrap(),
            dest.to_str().unwrap(),
            None,
            None,
            Arc::new(|_| {}),
            Arc::new(AtomicBool::new(true)),
        )
        .await
        .unwrap_err()
        .to_string();

        assert!(err.contains("cancelled"), "unexpected: {err}");
        assert!(!dest.exists(), "partial clone directory should be removed");
    }

    #[tokio::test]
    async fn refuses_non_empty_destination() {
        let src = source_repo();
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("taken");
        fs::create_dir(&dest).unwrap();
        fs::write(dest.join("x.txt"), "x").unwrap();

        let err = clone_repo(src.path().to_str().unwrap(), dest.to_str().unwrap(), None)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("not empty"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn refuses_command_transport_urls() {
        let dest_parent = tempfile::tempdir().unwrap();
        let dest = dest_parent.path().join("evil");
        let err = clone_repo("ext::sh -c 'echo pwned'", dest.to_str().unwrap(), None)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("not allowed"), "unexpected: {err}");
    }
}

#[cfg(test)]
mod tests_remote_branches {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[tokio::test]
    async fn lists_remote_heads() {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(
            dir.path().join("a.txt"),
            "one
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: first"]);
        sh(dir.path(), &["branch", "dev"]);
        sh(dir.path(), &["branch", "feat/ui"]);

        let branches = remote_branches(dir.path().to_str().unwrap()).await.unwrap();
        let names: Vec<&str> = branches.iter().map(|b| b.name.as_str()).collect();
        assert!(names.contains(&"main"), "got {names:?}");
        assert!(names.contains(&"dev"), "got {names:?}");
        assert!(names.contains(&"feat/ui"), "got {names:?}");
    }

    #[tokio::test]
    async fn rejects_command_transports() {
        assert!(remote_branches("ext::sh -c 'echo pwned'").await.is_err());
    }
}

#[cfg(test)]
mod tests_phase3 {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(
            dir.path().join("a.txt"),
            "one
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: first"]);
        fs::write(
            dir.path().join("b.txt"),
            "bee
",
        )
        .unwrap();
        fs::write(
            dir.path().join("a.txt"),
            "one
two
",
        )
        .unwrap();
        sh(dir.path(), &["add", "."]);
        sh(
            dir.path(),
            &[
                "commit",
                "-m",
                "feat: second

body line",
            ],
        );
        dir
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn commit_details_lists_files_and_body() {
        let dir = repo();
        let root = root(&dir);
        let head = run_ok(&root, &["rev-parse", "HEAD"])
            .await
            .unwrap()
            .trim()
            .to_string();
        let details = commit_details(&root, &head).await.unwrap();
        assert_eq!(details.subject, "feat: second");
        assert_eq!(details.body, "body line");
        assert_eq!(details.files.len(), 2);
        assert_eq!(details.additions, 2);
        assert_eq!(details.deletions, 0);
        assert_eq!(details.parents.len(), 1);
        assert!(!details.is_merge);
    }

    #[tokio::test]
    async fn commit_file_diff_returns_that_file_only() {
        let dir = repo();
        let root = root(&dir);
        let head = run_ok(&root, &["rev-parse", "HEAD"])
            .await
            .unwrap()
            .trim()
            .to_string();
        let diff = commit_file_diff(&root, &head, "a.txt").await.unwrap();
        assert!(diff.patch.contains("+two"));
        assert!(!diff.patch.contains("bee"), "must not include b.txt");
    }

    #[tokio::test]
    async fn root_commit_has_no_parent_and_works() {
        let dir = repo();
        let root = root(&dir);
        let first = run_ok(&root, &["rev-list", "--max-parents=0", "HEAD"])
            .await
            .unwrap();
        let details = commit_details(&root, first.trim()).await.unwrap();
        assert!(details.parents.is_empty());
        assert_eq!(details.files.len(), 1);
    }
}

#[cfg(test)]
mod tests_phase2 {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str], name: &str) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", name)
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", name)
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"], "First");
        sh(dir.path(), &["config", "user.name", "First"], "First");
        sh(
            dir.path(),
            &["config", "user.email", "test@example.com"],
            "First",
        );
        fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
        sh(dir.path(), &["add", "."], "First");
        sh(dir.path(), &["commit", "-m", "feat: first"], "First");
        fs::write(dir.path().join("a.txt"), "one\ntwo\nthree\n").unwrap();
        sh(dir.path(), &["add", "."], "Second");
        sh(dir.path(), &["commit", "-m", "feat: second"], "Second");
        dir
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn blame_reports_the_author_of_each_line() {
        let dir = repo();
        let root = root(&dir);
        let result = blame(&root, "a.txt", None).await.unwrap();
        assert_eq!(result.lines.len(), 3);
        assert_eq!(result.lines[0].author, "First");
        assert_eq!(result.lines[2].author, "Second");
        assert_eq!(result.lines[2].content, "three");
        assert_eq!(result.lines[2].line_no, 3);
        assert!(result.lines[0].summary.contains("first"));
    }

    #[tokio::test]
    async fn blame_rejects_traversal_and_missing_files() {
        let dir = repo();
        let root = root(&dir);
        assert!(blame(&root, "../outside", None).await.is_err());
        assert!(blame(&root, "nope.txt", None).await.is_err());
    }

    #[test]
    fn parses_line_porcelain() {
        let sample = "aaaa000000000000000000000000000000000000 1 1 1\nauthor Layla\nauthor-time 1700000000\nsummary feat: x\n\thello\nbbbb111111111111111111111111111111111111 2 2 1\nauthor Omar\nauthor-time 1700000100\nsummary fix: y\n\tworld\n";
        let parsed = parse_blame(sample, "a.txt".into(), None);
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].short_oid, "aaaa000");
        assert_eq!(parsed.lines[1].author, "Omar");
        assert_eq!(parsed.lines[1].content, "world");
    }
}

#[cfg(test)]
mod tests_phase1 {
    use super::*;
    use std::fs;

    fn sh(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn repo_with_commit() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        sh(dir.path(), &["init", "-b", "main"]);
        sh(dir.path(), &["config", "user.name", "Test"]);
        sh(dir.path(), &["config", "user.email", "test@example.com"]);
        fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        sh(dir.path(), &["add", "."]);
        sh(dir.path(), &["commit", "-m", "feat: add a"]);
        dir
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn discards_tracked_and_untracked_files() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
        fs::write(dir.path().join("scratch.txt"), "temp\n").unwrap();

        let st = discard(&root, &["a.txt".to_string(), "scratch.txt".to_string()])
            .await
            .unwrap();

        assert!(
            st.files.is_empty(),
            "worktree should be clean: {:?}",
            st.files
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("a.txt")).unwrap(),
            "one\n"
        );
        assert!(!dir.path().join("scratch.txt").exists());
    }

    #[tokio::test]
    async fn refuses_to_discard_outside_the_repository() {
        let dir = repo_with_commit();
        let root = root(&dir);
        let err = discard(&root, &["../outside.txt".to_string()])
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("unsafe path"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn stash_roundtrip() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
        fs::write(dir.path().join("new.txt"), "untracked\n").unwrap();

        let st = stash_push(&root, Some("work in progress".into()))
            .await
            .unwrap();
        assert!(st.files.is_empty());

        let list = stash_list(&root).await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].message.contains("work in progress"));

        let st = stash_pop(&root, 0).await.unwrap();
        assert!(st.files.iter().any(|f| f.path == "a.txt"));
        assert!(st.files.iter().any(|f| f.path == "new.txt" && f.untracked));
        assert!(stash_list(&root).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn hunk_patch_stages_then_unstages() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "two\n").unwrap();

        let unstaged = file_diff(&root, "a.txt", false).await.unwrap();
        assert!(unstaged.patch.contains("@@"));
        let st = apply_patch(&root, "a.txt", &unstaged.patch, false)
            .await
            .unwrap();
        let file = st.files.iter().find(|f| f.path == "a.txt").unwrap();
        assert!(file.staged && !file.unstaged);

        let staged = file_diff(&root, "a.txt", true).await.unwrap();
        let st = apply_patch(&root, "a.txt", &staged.patch, true)
            .await
            .unwrap();
        let file = st.files.iter().find(|f| f.path == "a.txt").unwrap();
        assert!(!file.staged && file.unstaged);
    }

    #[tokio::test]
    async fn rejects_a_patch_for_another_file() {
        let dir = repo_with_commit();
        let root = root(&dir);
        fs::write(dir.path().join("a.txt"), "two\n").unwrap();
        fs::write(dir.path().join("b.txt"), "bee\n").unwrap();
        sh(dir.path(), &["add", "b.txt"]);

        let diff = file_diff(&root, "b.txt", true).await.unwrap();
        let err = apply_patch(&root, "a.txt", &diff.patch, false)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("does not match"), "unexpected: {err}");
    }

    #[test]
    fn stash_refs_are_formatted() {
        assert_eq!(stash_ref(0), "stash@{0}");
        assert_eq!(stash_ref(12), "stash@{12}");
    }
}
