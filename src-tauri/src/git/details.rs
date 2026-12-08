//! Commit details and per-file diffs.
use super::*;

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
