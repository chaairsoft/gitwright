//! Branch, merge and push write operations.
use super::*;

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

/// Stages every change in the working tree, including untracked and deleted files.
pub async fn stage_all(root: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let before = state(root).await?;
    if before.files.is_empty() {
        return msg("nothing to stage — the working tree is clean");
    }
    if before.files.iter().any(|file| file.conflicted) {
        return msg("resolve conflicts before staging all files");
    }
    run_ok(root, &["add", "-A", "--", "."]).await?;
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

fn extraheader_env(host: &str, username: &str, token: &str) -> [(String, String); 3] {
    [
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        (
            "GIT_CONFIG_KEY_0".into(),
            format!("http.https://{host}/.extraheader"),
        ),
        (
            "GIT_CONFIG_VALUE_0".into(),
            basic_auth_header(username, token),
        ),
    ]
}

fn redact_auth_error(error: GitError, envs: &[(String, String)], token: &str) -> String {
    let text = error.to_string();
    let mut secrets: Vec<&str> = vec![token];
    secrets.extend(
        envs.iter()
            .filter(|(key, _)| key == "GIT_CONFIG_VALUE_0")
            .map(|(_, value)| value.as_str()),
    );
    redact_secret(&text, &secrets)
}

pub(crate) fn basic_auth_header(username: &str, token: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{username}:{token}"));
    format!("AUTHORIZATION: basic {encoded}")
}

pub(crate) fn redact_secret(text: &str, secrets: &[&str]) -> String {
    let mut redacted = text.to_string();
    for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
        redacted = redacted.replace(secret, "[redacted]");
    }
    redacted
}

pub async fn pull(root: &str) -> GResult<RepoState> {
    pull_with_envs(root, &[]).await
}

pub async fn pull_with_envs(root: &str, envs: &[(String, String)]) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    run_ok_env(root, &["pull", "--ff-only"], envs).await?;
    state(root).await
}
