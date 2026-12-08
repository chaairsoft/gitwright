//! Stash commands.
use tauri::AppHandle;

use crate::errors::ApiError;
use crate::git;
use crate::git::*;

use super::{audit, e};

// ---------------------------------------------------------------------------
// Stash
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn stash_list(repo: String) -> Result<Vec<StashEntry>, ApiError> {
    git::stash_list(&repo).await.map_err(e)
}

#[tauri::command]
pub async fn stash_push(
    app: AppHandle,
    repo: String,
    message: Option<String>,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "message": &message });
    let res = git::stash_push(&repo, message).await.map_err(e);
    audit(&app, "stash_push", detail, res)
}

#[tauri::command]
pub async fn stash_apply(
    app: AppHandle,
    repo: String,
    index: usize,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_apply(&repo, index).await.map_err(e);
    audit(&app, "stash_apply", detail, res)
}

#[tauri::command]
pub async fn stash_pop(app: AppHandle, repo: String, index: usize) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_pop(&repo, index).await.map_err(e);
    audit(&app, "stash_pop", detail, res)
}

#[tauri::command]
pub async fn stash_drop(app: AppHandle, repo: String, index: usize) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_drop(&repo, index).await.map_err(e);
    audit(&app, "stash_drop", detail, res)
}
