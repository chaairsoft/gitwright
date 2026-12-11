//! Reflog, tags, remotes, compare, file history and search.
use super::*;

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

pub(crate) fn validate_oid(oid: &str) -> GResult<()> {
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
    /// Full SHA of the commit the tag points at (peeled for annotated tags).
    pub commit_oid: String,
    pub subject: String,
    /// Some(true) when the tag exists on the default remote, Some(false) when
    /// it does not, None when the remote could not be checked.
    pub on_remote: Option<bool>,
}

pub async fn tags(root: &str) -> GResult<Vec<TagInfo>> {
    let out = run_ok(
        root,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:short)\t%(objectname:short)\t%(subject)\t%(if)%(*objectname)%(then)%(*objectname)%(else)%(objectname)%(end)",
            "refs/tags",
        ],
    )
    .await?;
    Ok(out
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|line| {
            let mut f = line.splitn(4, '\t');
            let name = f.next()?.to_string();
            let short_oid = f.next().unwrap_or("").to_string();
            let subject = f.next().unwrap_or("").to_string();
            let commit_oid = f.next().unwrap_or("").trim().to_string();
            Some(TagInfo {
                name,
                short_oid,
                commit_oid,
                subject,
                on_remote: None,
            })
        })
        .collect())
}

pub(crate) fn validate_rev_arg(rev: &str) -> GResult<()> {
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
