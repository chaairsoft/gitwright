//! Remote branch listing for the clone dialog.
use super::*;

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
