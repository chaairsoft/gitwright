//! Cloning.
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::time::Instant;

use tokio::io::AsyncReadExt;
use tokio::process::Command;

use super::*;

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
    clone_repo_stream_with_envs(url, destination, depth, branch, on_progress, cancel, &[]).await
}

/// Clone variant that adds credential headers for HTTPS remotes.
pub async fn clone_repo_stream_with_envs(
    url: &str,
    destination: &str,
    depth: Option<u32>,
    branch: Option<String>,
    on_progress: ProgressSink,
    cancel: Arc<AtomicBool>,
    envs: &[(String, String)],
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
    crate::process::hide_console_tokio(&mut cmd);
    cmd.arg("-C")
        .arg(&parent)
        .args(&args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PROGRESS_DELAY", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    for (key, value) in envs {
        cmd.env(key, value);
    }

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
