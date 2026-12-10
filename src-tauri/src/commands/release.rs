//! Release preparation: preview and apply version/changelog edits.
use tauri::AppHandle;

use crate::errors::ApiError;
use crate::release;

use super::{audit, e};

#[tauri::command]
pub async fn release_preview(
    repo: String,
    current: Option<String>,
    version: Option<String>,
    date: String,
    include_other: bool,
) -> Result<release::ReleasePreview, ApiError> {
    release::preview(
        &repo,
        current.as_deref(),
        version.as_deref(),
        &date,
        include_other,
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub async fn release_apply(
    app: AppHandle,
    repo: String,
    current: Option<String>,
    version: String,
    date: String,
    paths: Vec<String>,
) -> Result<Vec<String>, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "version": &version,
        "paths": &paths,
    });
    let result = release::apply(&repo, current.as_deref(), &version, &date, &paths)
        .await
        .map_err(e);
    audit(&app, "release_prepare", detail, result)
}
