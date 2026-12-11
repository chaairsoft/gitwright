//! Worktree browsing and file editing.
use std::path::{Path, PathBuf};

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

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

/// Opens a path inside the open repository with the system default app.
///
/// The frontend cannot use the opener plugin directly for arbitrary paths: its
/// capability scope only covers `$HOME` and `$TEMP`, which rejects projects on
/// another drive. This command resolves the path and proves it stays inside the
/// repository before asking the OS to open it.
#[tauri::command]
pub async fn open_repo_path(app: AppHandle, repo: String, path: String) -> Result<(), ApiError> {
    let root = std::fs::canonicalize(&repo).map_err(|error| {
        ApiError::new(
            "pathOpenFailed",
            format!("could not resolve the repository: {error}"),
        )
    })?;
    let target = if Path::new(&path).is_absolute() {
        PathBuf::from(&path)
    } else {
        root.join(&path)
    };
    let target = std::fs::canonicalize(&target).map_err(|error| {
        ApiError::new(
            "pathOpenFailed",
            format!("could not resolve the path: {error}"),
        )
    })?;
    if !target.starts_with(&root) {
        return Err(ApiError::new(
            "pathOutsideRepo",
            "that path is outside the open repository",
        ));
    }
    app.opener()
        .open_path(target.to_string_lossy().to_string(), None::<&str>)
        .map_err(|error| ApiError::new("pathOpenFailed", error.to_string()))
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
