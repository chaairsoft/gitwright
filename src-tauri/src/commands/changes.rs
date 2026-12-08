//! Staging, diffing and committing.
use tauri::AppHandle;

use crate::errors::ApiError;
use crate::git;
use crate::git::*;

use super::{audit, e};

// ---------------------------------------------------------------------------
// Staging and committing
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn stage(
    app: AppHandle,
    repo: String,
    paths: Vec<String>,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "paths": &paths });
    let res = git::stage(&repo, &paths).await.map_err(e);
    audit(&app, "stage", detail, res)
}

#[tauri::command]
pub async fn unstage(
    app: AppHandle,
    repo: String,
    paths: Vec<String>,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "paths": &paths });
    let res = git::unstage(&repo, &paths).await.map_err(e);
    audit(&app, "unstage", detail, res)
}

#[tauri::command]
pub async fn apply_patch(
    app: AppHandle,
    repo: String,
    path: String,
    patch: String,
    reverse: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "path": &path,
        "bytes": patch.len(),
        "reverse": reverse
    });
    let res = git::apply_patch(&repo, &path, &patch, reverse)
        .await
        .map_err(e);
    audit(&app, "apply_patch", detail, res)
}

#[tauri::command]
pub async fn discard(
    app: AppHandle,
    repo: String,
    paths: Vec<String>,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "paths": &paths });
    let res = git::discard(&repo, &paths).await.map_err(e);
    audit(&app, "discard", detail, res)
}

#[tauri::command]
pub async fn commit(
    app: AppHandle,
    repo: String,
    message: String,
    amend: bool,
    override_protected: bool,
) -> Result<CommitResult, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "message": &message,
        "amend": amend,
        "overrideProtected": override_protected
    });
    let res = git::commit(&repo, &message, amend, override_protected)
        .await
        .map_err(e);
    audit(&app, "commit", detail, res)
}

#[tauri::command]
pub async fn file_diff(repo: String, file: String, staged: bool) -> Result<DiffPayload, ApiError> {
    git::file_diff(&repo, &file, staged).await.map_err(e)
}
