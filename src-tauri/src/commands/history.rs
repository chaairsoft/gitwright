//! History, tags, remotes and inspection tools.
use tauri::AppHandle;

use crate::errors::ApiError;
use crate::git;
use crate::git::*;

use super::{audit, e};

// ---------------------------------------------------------------------------
// History tools: reflog, tags, remotes, compare, file history, search
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn reflog(repo: String, limit: Option<usize>) -> Result<Vec<ReflogEntry>, ApiError> {
    git::reflog(&repo, limit.unwrap_or(60)).await.map_err(e)
}

#[tauri::command]
pub async fn undo_last_commit(
    app: AppHandle,
    repo: String,
    confirm: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "confirm": confirm });
    let res = git::undo_last_commit(&repo, confirm).await.map_err(e);
    audit(&app, "undo_last_commit", detail, res)
}

#[tauri::command]
pub async fn branch_from(
    app: AppHandle,
    repo: String,
    name: String,
    oid: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "oid": &oid });
    let res = git::branch_from(&repo, &name, &oid).await.map_err(e);
    audit(&app, "branch_from", detail, res)
}

#[tauri::command]
pub async fn list_tags(app: AppHandle, repo: String) -> Result<Vec<TagInfo>, ApiError> {
    let mut tags = git::tags(&repo).await.map_err(e)?;
    match crate::github::credentials::remote_tags(&app, &repo).await {
        Ok(names) => {
            let names: std::collections::HashSet<String> = names.into_iter().collect();
            for tag in &mut tags {
                tag.on_remote = Some(names.contains(&tag.name));
            }
        }
        Err(_) => {
            for tag in &mut tags {
                tag.on_remote = None;
            }
        }
    }
    Ok(tags)
}

#[tauri::command]
pub async fn create_tag(
    app: AppHandle,
    repo: String,
    name: String,
    message: Option<String>,
    target: Option<String>,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "target": &target });
    let res = git::create_tag(&repo, &name, message, target)
        .await
        .map_err(e);
    audit(&app, "create_tag", detail, res)
}

#[tauri::command]
pub async fn delete_tag(
    app: AppHandle,
    repo: String,
    name: String,
    confirm: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "confirm": confirm });
    let res = git::delete_tag(&repo, &name, confirm).await.map_err(e);
    audit(&app, "delete_tag", detail, res)
}

#[tauri::command]
pub async fn list_remotes(repo: String) -> Result<Vec<RemoteInfo>, ApiError> {
    git::remotes(&repo).await.map_err(e)
}

#[tauri::command]
pub async fn remote_add(
    app: AppHandle,
    repo: String,
    name: String,
    url: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_add(&repo, &name, &url).await.map_err(e);
    audit(&app, "remote_add", detail, res)
}

#[tauri::command]
pub async fn remote_set_url(
    app: AppHandle,
    repo: String,
    name: String,
    url: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_set_url(&repo, &name, &url).await.map_err(e);
    audit(&app, "remote_set_url", detail, res)
}

#[tauri::command]
pub async fn remote_remove(
    app: AppHandle,
    repo: String,
    name: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_remove(&repo, &name).await.map_err(e);
    audit(&app, "remote_remove", detail, res)
}

#[tauri::command]
pub async fn compare_branches(
    repo: String,
    base: String,
    head: String,
) -> Result<CompareResult, ApiError> {
    git::compare(&repo, &base, &head).await.map_err(e)
}

#[tauri::command]
pub async fn file_history(
    repo: String,
    path: String,
    limit: Option<usize>,
) -> Result<Vec<git::CommitInfo>, ApiError> {
    git::file_history(&repo, &path, limit.unwrap_or(50))
        .await
        .map_err(e)
}

#[tauri::command]
pub async fn commit_details(repo: String, oid: String) -> Result<git::CommitDetails, ApiError> {
    git::commit_details(&repo, &oid).await.map_err(e)
}

#[tauri::command]
pub async fn commit_file_diff(
    repo: String,
    oid: String,
    path: String,
) -> Result<DiffPayload, ApiError> {
    git::commit_file_diff(&repo, &oid, &path).await.map_err(e)
}

#[tauri::command]
pub async fn blame(
    repo: String,
    path: String,
    rev: Option<String>,
) -> Result<BlameResult, ApiError> {
    git::blame(&repo, &path, rev).await.map_err(e)
}

#[tauri::command]
pub async fn search_commits(
    repo: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<git::CommitInfo>, ApiError> {
    git::search_commits(&repo, &query, limit.unwrap_or(50))
        .await
        .map_err(e)
}
