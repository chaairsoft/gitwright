//! Stash commands.
use super::*;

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
