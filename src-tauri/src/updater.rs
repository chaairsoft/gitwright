//! Update checking and installation.
//!
//! The JavaScript updater API cannot cache a verified package, report a
//! cancelable download, or keep the bytes across a dialog close. Both the check
//! and the install therefore run here: the plugin verifies the signature, we
//! keep the package in the app cache, and installation needs no network.
//!
//! `ReleaseNotFound` is the `404` produced while every release is still a
//! draft; it is reported as `unpublished`, not as a failure.
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::async_runtime::{channel, JoinHandle};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

/// Why a check or install failed, mirrored in `src/lib/updater.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureReason {
    /// The server could not be reached: connection, DNS, proxy or timeout.
    Unreachable,
    /// The server answered, but the response or its signature was not usable.
    Invalid,
    /// Anything else: configuration, filesystem or platform support.
    Failed,
    /// The download was cancelled by the user.
    Cancelled,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFailure {
    pub reason: FailureReason,
    pub detail: String,
}

/// Outcome of an update check, mirrored in `src/lib/updater.ts`.
#[derive(Debug, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateCheck {
    /// The published version is not newer than the running one.
    Current,
    /// No manifest is published yet (all releases are drafts).
    Unpublished,
    /// A newer version is available and stored in [`UpdaterState`].
    Available {
        version: String,
        notes: String,
        date: Option<String>,
        /// Package size from the manifest, when the publisher included it.
        size: Option<u64>,
        /// A verified package from an earlier attempt is waiting.
        cached: bool,
    },
}

/// Progress reported while an update downloads.
#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateProgress {
    Started { content_length: Option<u64> },
    Progress { chunk_length: usize },
    Finished,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReady {
    pub version: String,
}

#[derive(Default)]
pub struct UpdaterState {
    pending: Mutex<Option<Update>>,
    /// The running download, so it can be cancelled.
    download: Mutex<Option<JoinHandle<()>>>,
    /// A verified package waiting to be installed.
    ready: Mutex<Option<ReadyUpdate>>,
}

struct ReadyUpdate {
    update: Update,
    path: PathBuf,
}

fn reason_of(error: &UpdaterError) -> FailureReason {
    match error {
        UpdaterError::Reqwest(_) | UpdaterError::Network(_) => FailureReason::Unreachable,
        UpdaterError::Serialization(_)
        | UpdaterError::TargetNotFound(_)
        | UpdaterError::TargetsNotFound(_)
        | UpdaterError::Minisign(_)
        | UpdaterError::Base64(_)
        | UpdaterError::SignatureUtf8(_) => FailureReason::Invalid,
        _ => FailureReason::Failed,
    }
}

fn failure(reason: FailureReason, detail: impl Into<String>) -> UpdateFailure {
    UpdateFailure {
        reason,
        detail: detail.into(),
    }
}

const UNKNOWN_STATE: &str = "the updater state is unavailable";

fn download_path(app: &AppHandle, version: &str) -> Result<PathBuf, UpdateFailure> {
    let directory = app
        .path()
        .app_cache_dir()
        .map_err(|error| failure(FailureReason::Failed, error.to_string()))?
        .join("updates");
    Ok(directory.join(format!("Gitwright-{version}.pkg")))
}

/// Size announced in the manifest for the current target, if present.
fn platform_size(manifest: &serde_json::Value, target: &str) -> Option<u64> {
    manifest
        .get("platforms")?
        .get(target)?
        .get("size")?
        .as_u64()
}

/// Keep only the package for the version that is about to be offered.
fn cleanup_stale_packages(app: &AppHandle, keep_version: &str) {
    let Ok(directory) = app.path().app_cache_dir().map(|dir| dir.join("updates")) else {
        return;
    };
    let keep = format!("Gitwright-{keep_version}.pkg");
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("Gitwright-") && name.ends_with(".pkg") && name != keep {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn clear_pending(state: &UpdaterState) {
    if let Ok(mut pending) = state.pending.lock() {
        pending.take();
    }
    if let Ok(mut ready) = state.ready.lock() {
        if let Some(old) = ready.take() {
            let _ = fs::remove_file(old.path);
        }
    }
}

#[tauri::command]
pub fn updater_ready(app: AppHandle) -> bool {
    app.updater_builder().build().is_ok()
}

/// Check the configured endpoint for a newer version.
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, UpdaterState>,
) -> Result<UpdateCheck, UpdateFailure> {
    let updater = app
        .updater_builder()
        .build()
        .map_err(|error| failure(reason_of(&error), error.to_string()))?;

    let update = match updater.check().await {
        Ok(update) => update,
        Err(UpdaterError::ReleaseNotFound) => {
            clear_pending(&state);
            return Ok(UpdateCheck::Unpublished);
        }
        Err(error) => return Err(failure(reason_of(&error), error.to_string())),
    };

    let Some(update) = update else {
        clear_pending(&state);
        return Ok(UpdateCheck::Current);
    };

    let version = update.version.clone();
    let notes = update.body.clone().unwrap_or_default();
    let date = update.date.map(|date| date.to_string());
    let mut size = platform_size(&update.raw_json, &update.target);
    let cached_path = download_path(&app, &version)
        .ok()
        .filter(|path| path.is_file());
    let cached = cached_path.is_some();
    if size.is_none() {
        size = cached_path
            .as_ref()
            .and_then(|path| fs::metadata(path).ok())
            .map(|metadata| metadata.len());
    }

    let Ok(mut pending) = state.pending.lock() else {
        return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
    };
    let Ok(mut ready) = state.ready.lock() else {
        return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
    };

    // A package for another version was never installed; the manifest moved on.
    if let Some(old) = ready.take() {
        if old.update.version != version {
            let _ = fs::remove_file(&old.path);
        } else {
            *ready = Some(old);
        }
    }

    match cached_path {
        Some(path) if ready.is_none() => {
            pending.take();
            *ready = Some(ReadyUpdate { update, path });
        }
        _ => {
            *pending = Some(update);
        }
    }

    cleanup_stale_packages(&app, &version);
    Ok(UpdateCheck::Available {
        version,
        notes,
        date,
        size,
        cached,
    })
}

/// Download the pending update, verify it and keep it for installation.
///
/// The task outlives the dialog: the interface may be closed while the bytes
/// keep arriving, and the verified package survives a restart.
#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    state: State<'_, UpdaterState>,
    on_event: Channel<UpdateProgress>,
) -> Result<UpdateReady, UpdateFailure> {
    let update = {
        let Ok(mut pending) = state.pending.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        pending.take()
    }
    .ok_or_else(|| {
        failure(
            FailureReason::Failed,
            "no update is waiting to be downloaded",
        )
    })?;

    let version = update.version.clone();
    let path = download_path(&app, &version)?;
    let (sender, mut receiver) = channel(1);

    let progress = on_event.clone();
    let finished = on_event.clone();
    let mut started = false;
    let task_path = path.clone();

    let handle = tauri::async_runtime::spawn(async move {
        let outcome = update
            .download(
                move |chunk_length, content_length| {
                    if !started {
                        started = true;
                        let _ = progress.send(UpdateProgress::Started { content_length });
                    }
                    let _ = progress.send(UpdateProgress::Progress { chunk_length });
                },
                move || {
                    let _ = finished.send(UpdateProgress::Finished);
                },
            )
            .await
            .map_err(|error| failure(reason_of(&error), error.to_string()))
            .and_then(|bytes| {
                if let Some(parent) = task_path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|error| failure(FailureReason::Failed, error.to_string()))?;
                }
                fs::write(&task_path, &bytes)
                    .map_err(|error| failure(FailureReason::Failed, error.to_string()))?;
                Ok((update, task_path))
            });

        // Dropping the sender on cancellation makes the receiver return None.
        let _ = sender.send(outcome).await;
    });

    if let Ok(mut job) = state.download.lock() {
        *job = Some(handle);
    }

    let outcome = receiver.recv().await;

    if let Ok(mut job) = state.download.lock() {
        job.take();
    }

    match outcome {
        Some(Ok((update, path))) => {
            let Ok(mut ready) = state.ready.lock() else {
                return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
            };
            *ready = Some(ReadyUpdate { update, path });
            Ok(UpdateReady { version })
        }
        Some(Err(error)) => Err(error),
        None => Err(failure(
            FailureReason::Cancelled,
            "the download was cancelled",
        )),
    }
}

/// Install a package downloaded by [`download_update`] and remove it.
#[tauri::command]
pub async fn install_downloaded(state: State<'_, UpdaterState>) -> Result<(), UpdateFailure> {
    let ready = {
        let Ok(mut ready) = state.ready.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        ready.take()
    }
    .ok_or_else(|| {
        failure(
            FailureReason::Failed,
            "no downloaded update is waiting to be installed",
        )
    })?;

    tauri::async_runtime::spawn_blocking(move || {
        let bytes = fs::read(&ready.path)
            .map_err(|error| failure(FailureReason::Failed, error.to_string()))?;
        let outcome = ready
            .update
            .install(&bytes)
            .map_err(|error| failure(reason_of(&error), error.to_string()));
        let _ = fs::remove_file(&ready.path);
        outcome
    })
    .await
    .map_err(|error| failure(FailureReason::Failed, error.to_string()))?
}

/// Cancel a running download and drop any package waiting to be installed.
#[tauri::command]
pub fn cancel_update(state: State<'_, UpdaterState>) -> Result<(), UpdateFailure> {
    let job = {
        let Ok(mut job) = state.download.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        job.take()
    };
    if let Some(job) = job {
        job.abort();
    }

    let ready = {
        let Ok(mut ready) = state.ready.lock() else {
            return Err(failure(FailureReason::Failed, UNKNOWN_STATE));
        };
        ready.take()
    };
    if let Some(ready) = ready {
        let _ = fs::remove_file(ready.path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_size_for_the_current_target() {
        let manifest = serde_json::json!({
            "platforms": {
                "linux-x86_64": { "url": "https://example/x", "size": 42 },
                "windows-x86_64": { "url": "https://example/y" }
            }
        });
        assert_eq!(platform_size(&manifest, "linux-x86_64"), Some(42));
        assert_eq!(platform_size(&manifest, "windows-x86_64"), None);
        assert_eq!(platform_size(&manifest, "darwin-aarch64"), None);
    }
}
