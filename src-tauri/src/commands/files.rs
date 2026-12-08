//! Worktree browsing and file editing.
use tauri::AppHandle;

use crate::errors::ApiError;
use crate::git;
use crate::git::*;

use super::{audit, e};

// ---------------------------------------------------------------------------
// Files: browsing and the built-in text editor
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_dir(
    repo: String,
    path: Option<String>,
    show_ignored: bool,
) -> Result<git::DirListing, ApiError> {
    git::list_dir(&repo, path.as_deref(), show_ignored)
        .await
        .map_err(e)
}

#[tauri::command]
pub async fn read_file(repo: String, path: String) -> Result<git::FileText, ApiError> {
    git::read_file(&repo, &path).map_err(e)
}

#[tauri::command]
pub async fn write_file(
    app: AppHandle,
    repo: String,
    path: String,
    text: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path, "bytes": text.len() });
    let res = git::write_file(&repo, &path, &text).await.map_err(e);
    audit(&app, "write_file", detail, res)
}

#[tauri::command]
pub async fn create_dir(app: AppHandle, repo: String, path: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path });
    let res = git::create_dir(&repo, &path).await.map_err(e);
    audit(&app, "create_dir", detail, res)
}

#[tauri::command]
pub async fn rename_path(
    app: AppHandle,
    repo: String,
    from: String,
    to: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "from": &from, "to": &to });
    let res = git::rename_path(&repo, &from, &to).await.map_err(e);
    audit(&app, "rename_path", detail, res)
}

#[tauri::command]
pub async fn delete_path(
    app: AppHandle,
    repo: String,
    path: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path });
    let res = git::delete_path(&repo, &path).await.map_err(e);
    audit(&app, "delete_path", detail, res)
}
