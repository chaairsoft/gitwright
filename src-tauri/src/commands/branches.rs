//! Branches, merges, remotes and network operations.
use tauri::AppHandle;

use crate::errors::ApiError;
use crate::git;
use crate::git::*;
use crate::github;

use super::{audit, e};

// ---------------------------------------------------------------------------
// Branches, remotes and history
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn create_branch(
    app: AppHandle,
    repo: String,
    name: String,
    checkout: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "checkout": checkout });
    let res = git::create_branch(&repo, &name, checkout).await.map_err(e);
    audit(&app, "create_branch", detail, res)
}

#[tauri::command]
pub async fn switch_branch(
    app: AppHandle,
    repo: String,
    name: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::switch_branch(&repo, &name).await.map_err(e);
    audit(&app, "switch_branch", detail, res)
}

#[tauri::command]
pub async fn checkout_remote_branch(
    app: AppHandle,
    repo: String,
    remote: String,
    branch: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "remote": &remote, "branch": &branch });
    let res = git::checkout_remote_branch(&repo, &remote, &branch)
        .await
        .map_err(e);
    audit(&app, "checkout_remote_branch", detail, res)
}

#[tauri::command]
pub async fn merge_branch(
    app: AppHandle,
    repo: String,
    name: String,
    no_ff: bool,
    message: Option<String>,
    delete_branch: bool,
) -> Result<git::MergeOutcome, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "name": &name, "noFf": no_ff, "deleteBranch": delete_branch
    });
    let res = git::merge_branch(&repo, &name, no_ff, message.as_deref(), delete_branch)
        .await
        .map_err(e);
    audit(&app, "merge_branch", detail, res)
}

#[tauri::command]
pub async fn abort_merge(app: AppHandle, repo: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = git::abort_merge(&repo).await.map_err(e);
    audit(&app, "abort_merge", detail, res)
}

#[tauri::command]
pub async fn resolve_conflict(
    app: AppHandle,
    repo: String,
    path: String,
    side: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path, "side": &side });
    let res = git::resolve_side(&repo, &path, &side).await.map_err(e);
    audit(&app, "resolve_conflict", detail, res)
}

#[tauri::command]
pub async fn rename_branch(
    app: AppHandle,
    repo: String,
    from: String,
    to: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "from": &from, "to": &to });
    let res = git::rename_branch(&repo, &from, &to).await.map_err(e);
    audit(&app, "rename_branch", detail, res)
}

#[tauri::command]
pub async fn delete_remote_branch(
    app: AppHandle,
    repo: String,
    remote: String,
    branch: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "remote": &remote, "branch": &branch });
    let res = git::delete_remote_branch(&repo, &remote, &branch)
        .await
        .map_err(e);
    audit(&app, "delete_remote_branch", detail, res)
}

#[tauri::command]
pub async fn push_tag(
    app: AppHandle,
    repo: String,
    remote: String,
    tag: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "remote": &remote, "tag": &tag });
    let res = github::credentials::push_tag(&app, &repo, &remote, &tag)
        .await
        .map_err(e);
    audit(&app, "push_tag", detail, res)
}

#[tauri::command]
pub async fn delete_branch(
    app: AppHandle,
    repo: String,
    name: String,
    force: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "force": force });
    let res = git::delete_branch(&repo, &name, force).await.map_err(e);
    audit(&app, "delete_branch", detail, res)
}

#[tauri::command]
pub async fn push(
    app: AppHandle,
    repo: String,
    remote: String,
    branch: String,
    set_upstream: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "remote": &remote, "branch": &branch, "setUpstream": set_upstream
    });
    let res = github::credentials::push(&app, &repo, &remote, &branch, set_upstream)
        .await
        .map_err(e);
    audit(&app, "push", detail, res)
}

#[tauri::command]
pub async fn pull(app: AppHandle, repo: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = github::credentials::pull(&app, &repo).await.map_err(e);
    audit(&app, "pull", detail, res)
}

#[tauri::command]
pub async fn fetch(app: AppHandle, repo: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = github::credentials::fetch(&app, &repo).await.map_err(e);
    audit(&app, "fetch", detail, res)
}
