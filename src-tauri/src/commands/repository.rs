//! Opening, cloning, watching and refreshing repositories.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::AppHandle;

use crate::errors::ApiError;
use crate::git;
use crate::git::*;
use crate::{github, settings, watch};

use super::{audit, e};

// ---------------------------------------------------------------------------
// Repository
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn init_repo(app: AppHandle, path: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "path": &path });
    let res = git::init_repo(&path).await.map_err(e);
    if let Ok(state) = &res {
        let _ = settings::touch_recent(&app, &state.summary.root);
        let _ = watch::start(&app, &state.summary.root);
    }
    audit(&app, "init_repo", detail, res)
}

#[tauri::command]
pub async fn open_repo(app: AppHandle, path: String) -> Result<RepoState, ApiError> {
    let root = git::resolve_root(&path).await.map_err(e)?;
    let state = git::state(&root).await.map_err(e)?;
    let _ = settings::touch_recent(&app, &root);
    let _ = watch::start(&app, &root);
    Ok(state)
}

#[tauri::command]
pub async fn unwatch_repo(app: AppHandle) {
    watch::stop(&app);
}

/// Cancellation flag for the clone that is currently running, if any.
#[derive(Default)]
pub struct CloneControl(std::sync::Mutex<Option<Arc<AtomicBool>>>);

/// Cancellation flag for the model call that is currently running, if any.
#[derive(Default)]
pub struct LlmControl(std::sync::Mutex<Option<Arc<AtomicBool>>>);

pub(crate) fn begin_llm(control: &LlmControl) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = control.0.lock() {
        *slot = Some(flag.clone());
    }
    flag
}

pub(crate) fn end_llm(control: &LlmControl) {
    if let Ok(mut slot) = control.0.lock() {
        *slot = None;
    }
}

/// Stops the git process that is running right now, if any.
#[tauri::command]
pub fn cancel_git() {
    git::cancel_sync();
}

/// Stops the model call that is streaming right now, if any.
#[tauri::command]
pub fn cancel_llm(control: tauri::State<'_, LlmControl>) {
    if let Ok(slot) = control.0.lock() {
        if let Some(flag) = slot.as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

#[tauri::command]
pub async fn clone_repo(
    app: AppHandle,
    control: tauri::State<'_, CloneControl>,
    url: String,
    destination: String,
    depth: Option<u32>,
    branch: Option<String>,
    on_progress: Channel<String>,
) -> Result<RepoState, ApiError> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = control.0.lock() {
        *slot = Some(cancel.clone());
    }

    let detail = serde_json::json!({
        "url": &url,
        "destination": &destination,
        "depth": depth,
        "branch": &branch
    });
    let sink: git::ProgressSink = Arc::new(move |line| {
        let _ = on_progress.send(line);
    });

    let result = github::credentials::clone(&app, &url, &destination, depth, branch, sink, cancel)
        .await
        .map_err(e);

    if let Ok(mut slot) = control.0.lock() {
        *slot = None;
    }

    let result = audit(&app, "clone_repo", detail, result)?;
    let _ = settings::touch_recent(&app, &result.summary.root);
    let _ = watch::start(&app, &result.summary.root);
    Ok(result)
}

#[tauri::command]
pub fn cancel_clone(control: tauri::State<'_, CloneControl>) {
    if let Ok(slot) = control.0.lock() {
        if let Some(flag) = slot.as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

#[tauri::command]
pub async fn remote_branches(url: String) -> Result<Vec<git::RemoteBranch>, ApiError> {
    git::remote_branches(&url).await.map_err(e)
}

#[tauri::command]
pub async fn refresh(repo: String) -> Result<RepoState, ApiError> {
    git::state(&repo).await.map_err(e)
}
