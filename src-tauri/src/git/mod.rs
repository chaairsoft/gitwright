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
    envs: &[(String, String)],
) -> GResult<RawOut> {
    let mut cmd = Command::new("git");
    crate::process::hide_console_tokio(&mut cmd);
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

async fn run_ok_env(dir: &str, args: &[&str], envs: &[(String, String)]) -> GResult<String> {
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

/// Lists the files Git considers part of the project: tracked files plus
/// untracked files that are not ignored. This is the source of truth for
/// `.gitignore`, nested ignore files, `.git/info/exclude` and global excludes,
/// so callers do not need a hardcoded list of build directories.
pub async fn project_files(root: &str) -> GResult<Vec<String>> {
    let out = run_raw_timeout(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        Duration::from_secs(60),
    )
    .await?;
    if out.code != 0 {
        let detail = out.stderr.trim();
        return Err(GitError::Failed(if detail.is_empty() {
            "git ls-files failed".to_string()
        } else {
            detail.to_string()
        }));
    }
    Ok(out
        .stdout
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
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

fn compact_names(items: &[String], limit: usize) -> String {
    if items.is_empty() {
        return "none".to_string();
    }
    let mut text = items
        .iter()
        .take(limit)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > limit {
        text.push_str(", …");
    }
    text
}

/// Builds a compact, secret-redacted context string for the model.
pub async fn model_context(root: &str, staged_only: bool) -> GResult<String> {
    let summary = read_summary(root).await?;
    let files = read_files(root).await?;
    let commits = read_commits(root).await?;

    let remotes = if summary.remotes.is_empty() {
        "none".to_string()
    } else {
        summary.remotes.join(", ")
    };

    let commit_count = if summary.has_commits {
        run_ok(root, &["rev-list", "--count", "HEAD"])
            .await
            .unwrap_or_default()
            .trim()
            .to_string()
    } else {
        "0".to_string()
    };
    let local_names: Vec<String> = run_ok(root, &["branch", "--format=%(refname:short)"])
        .await
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let remote_names: Vec<String> = run_ok(root, &["branch", "-r", "--format=%(refname:short)"])
        .await
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.contains("HEAD"))
        .map(str::to_string)
        .collect();
    let tag_names: Vec<String> = run_ok(root, &["tag", "--list", "--sort=-creatordate"])
        .await
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let stash_count = run_ok(root, &["stash", "list"])
        .await
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    let staged = files.iter().filter(|file| file.staged).count();
    let untracked = files.iter().filter(|file| file.untracked).count();
    let custom_hooks = run_ok(root, &["config", "--get", "core.hooksPath"])
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let pre_push_path = run_ok(root, &["rev-parse", "--git-path", "hooks/pre-push"])
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let pre_push_hook = !pre_push_path.is_empty() && {
        let path = Path::new(&pre_push_path);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            Path::new(root).join(path)
        };
        path.is_file()
    };

    let mut ctx = String::new();
    ctx.push_str(&format!(
        "Repository: {}\nBranch: {}\nDefault branch: {}\nDefault remote: {}\nRemotes: {}\nUpstream: {}\nAhead: {}\nBehind: {}\nDetached HEAD: {}\nMerge in progress: {}\nComparison: last fetched upstream\nPre-push hook: {}\ncore.hooksPath: {}\n\nRepository statistics:\nCommits: {}\nLocal branches ({}): {}\nRemote branches: {}\nTags ({}): {}\nStashes: {}\nWorking tree: {} changed, {} staged, {} untracked\n\nChanged files:\n",
        summary.name,
        summary.branch,
        summary.default_branch,
        summary.default_remote,
        remotes,
        summary.upstream.as_deref().unwrap_or("none"),
        summary.ahead,
        summary.behind,
        if summary.detached { "yes" } else { "no" },
        if summary.merging { "yes" } else { "no" },
        if pre_push_hook { "configured" } else { "none" },
        if custom_hooks.is_empty() { "default" } else { "custom" },
        commit_count,
        local_names.len(),
        compact_names(&local_names, 20),
        remote_names.len(),
        tag_names.len(),
        compact_names(&tag_names, 20),
        stash_count,
        files.len(),
        staged,
        untracked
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

    // Show the model what this branch adds on top of the default branch, so
    // "what changed here?" and release questions use real commits, not guesses.
    if !summary.detached
        && !summary.default_branch.is_empty()
        && summary.branch != summary.default_branch
    {
        let base = &summary.default_branch;
        let base_ref = if run_ok(root, &["rev-parse", "--verify", "--quiet", base])
            .await
            .is_ok()
        {
            base.clone()
        } else {
            format!("origin/{base}")
        };
        if let Ok(log) = run_ok(
            root,
            &[
                "log",
                "--oneline",
                "--no-decorate",
                "--max-count=20",
                &format!("{base_ref}..HEAD"),
            ],
        )
        .await
        {
            if !log.trim().is_empty() {
                ctx.push_str(&format!(
                    "\nCommits on this branch after {base_ref} (up to 20):\n{log}"
                ));
            }
        }
        if let Ok(stat) = run_ok(root, &["diff", "--stat", &format!("{base_ref}...HEAD")]).await {
            if !stat.trim().is_empty() {
                ctx.push_str(&format!(
                    "\nChanges on this branch compared to {base_ref}:\n{stat}"
                ));
            }
        }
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
pub mod write;
pub use write::{
    abort_merge, checkout_remote_branch, commit, create_branch, delete_branch,
    delete_remote_branch, merge_branch, pull, pull_with_envs, push, push_tag, push_tag_with_token,
    push_with_token, rename_branch, resolve_side, stage, stage_all, switch_branch, unstage,
};

// ---------------------------------------------------------------------------
// Fetch, discard, stash and partial staging
// ---------------------------------------------------------------------------

pub async fn fetch(root: &str) -> GResult<RepoState> {
    fetch_with_envs(root, &[]).await
}

/// Fetches every remote with per-host credential headers in the environment.
pub async fn fetch_with_envs(root: &str, envs: &[(String, String)]) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    run_ok_env(root, &["fetch", "--all", "--prune"], envs).await?;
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
// Files
// ---------------------------------------------------------------------------
pub mod files;
pub use files::{
    create_dir, delete_path, list_dir, read_file, rename_path, write_file, DirEntry, DirListing,
    FileText,
};

// ---------------------------------------------------------------------------
// Stash
// ---------------------------------------------------------------------------
pub mod stash;
pub use stash::{
    stash_apply, stash_drop, stash_list, stash_pop, stash_push, stash_ref, StashEntry,
};

async fn run_ok_stdin(dir: &str, args: &[&str], input: &str) -> GResult<String> {
    use tokio::io::AsyncWriteExt;

    let mut cmd = Command::new("git");
    crate::process::hide_console_tokio(&mut cmd);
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
// History, tags and remotes
// ---------------------------------------------------------------------------
pub mod history;
pub use history::{
    branch_from, compare, create_tag, delete_tag, file_history, read_repo_rules, reflog,
    remote_add, remote_remove, remote_set_url, remotes, search_commits, tags, undo_last_commit,
    CompareResult, FileStat, ReflogEntry, RemoteInfo, TagInfo,
};
pub(crate) use history::{validate_oid, validate_remote_url, validate_rev_arg};

// ---------------------------------------------------------------------------
// Blame
// ---------------------------------------------------------------------------
pub mod blame;
pub use blame::{blame, parse_blame, BlameLine, BlameResult};

// ---------------------------------------------------------------------------
// Commit details
// ---------------------------------------------------------------------------
pub mod details;
pub use details::{commit_details, commit_file_diff, CommitDetails, CommitFile};

// ---------------------------------------------------------------------------
// Cloning
// ---------------------------------------------------------------------------
pub mod clone;
pub use clone::{clone_repo, clone_repo_stream, clone_repo_stream_with_envs, ProgressSink};

// ---------------------------------------------------------------------------
// Remote branches
// ---------------------------------------------------------------------------
pub mod remote_branches;
pub use remote_branches::{remote_branches, remote_tags, RemoteBranch};

#[cfg(test)]
mod tests;
