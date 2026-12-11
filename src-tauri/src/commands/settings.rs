//! Application settings, diagnostics and audit helpers.
use tauri::{AppHandle, Manager};

use serde::Serialize;
use std::sync::atomic::AtomicBool;

use crate::audit as audit_log;
use crate::errors::ApiError;
use crate::{auth, config, llm, settings};

use super::e;

// ---------------------------------------------------------------------------
// Settings and audit
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsInfo {
    app: String,
    git: String,
    os: String,
    arch: String,
    git_found: bool,
    /// The native package manager, used to suggest install commands.
    /// "apt" | "dnf" | "pacman" | "zypper" | "winget" | "brew" | ""
    package_manager: String,
}

pub fn tool_version(command: &str) -> Option<String> {
    let mut cmd = std::process::Command::new(command);
    cmd.arg("--version");
    crate::process::hide_console_std(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    (!line.is_empty()).then_some(line)
}

/// Maps the distro to the package manager its users expect.
pub fn package_manager() -> String {
    if cfg!(target_os = "windows") {
        return if tool_version("winget").is_some() {
            "winget".into()
        } else {
            String::new()
        };
    }
    if cfg!(target_os = "macos") {
        return if tool_version("brew").is_some() {
            "brew".into()
        } else {
            String::new()
        };
    }

    let release = std::fs::read_to_string("/etc/os-release")
        .unwrap_or_default()
        .to_lowercase();
    let field = |name: &str| {
        release
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .map(|value| value.trim_matches('"').to_string())
            .unwrap_or_default()
    };
    let ids = format!("{} {}", field("id="), field("id_like="));
    for (needle, manager) in [
        ("debian", "apt"),
        ("ubuntu", "apt"),
        ("fedora", "dnf"),
        ("rhel", "dnf"),
        ("centos", "dnf"),
        ("arch", "pacman"),
        ("opensuse", "zypper"),
        ("suse", "zypper"),
    ] {
        if ids.contains(needle) {
            return manager.into();
        }
    }

    // Fall back to probing, for distros that do not populate os-release.
    for (binary, manager) in [
        ("apt-get", "apt"),
        ("dnf", "dnf"),
        ("pacman", "pacman"),
        ("zypper", "zypper"),
    ] {
        if tool_version(binary).is_some() {
            return manager.into();
        }
    }
    String::new()
}

/// Versions used by the diagnostics block in Settings.
/// Reports how git would authenticate on this machine. Read-only: no token is
/// read, and helper commands are masked before they reach the UI.
#[tauri::command]
pub async fn git_auth_info() -> auth::GitAuthInfo {
    auth::info().await
}

/// Runs `git ls-remote` against a URL with the user's own credentials.
#[tauri::command]
pub async fn git_auth_test(url: String) -> Result<auth::AuthTest, ApiError> {
    auth::test(&url).await.map_err(e)
}

pub fn collect_diagnostics() -> DiagnosticsInfo {
    let git = tool_version("git");
    DiagnosticsInfo {
        app: env!("CARGO_PKG_VERSION").to_string(),
        git_found: git.is_some(),
        git: git.unwrap_or_else(|| "not found".into()),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        package_manager: package_manager(),
    }
}

#[tauri::command]
pub async fn diagnostics() -> DiagnosticsInfo {
    // Probing several binaries must not block the webview thread.
    collect_diagnostics()
}

/// Shows the main window once the frontend has painted its first frame.
#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> settings::SettingsDto {
    settings::get(&app)
}

/// Removes a single repository from the recent list (no files are deleted).
#[tauri::command]
pub fn remove_recent_repo(app: AppHandle, path: String) -> Result<settings::SettingsDto, ApiError> {
    settings::remove_recent(&app, &path).map_err(e)
}

/// Clears the recent list (no files are deleted).
#[tauri::command]
pub fn clear_recent_repos(app: AppHandle) -> Result<settings::SettingsDto, ApiError> {
    settings::clear_recent(&app).map_err(e)
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    settings: settings::SettingsDto,
) -> Result<settings::SettingsDto, ApiError> {
    // Keychain prompts are blocking: keep them off the main thread.
    let saved = tauri::async_runtime::spawn_blocking(move || settings::save(&app, settings))
        .await
        .map_err(|err| ApiError::from_text(format!("could not save settings: {err}")))?;
    saved.map_err(e)
}

#[tauri::command]
pub async fn test_llm(
    base_url: String,
    model: String,
    api_key: String,
) -> Result<String, ApiError> {
    let cfg = llm::LlmCfg {
        base_url,
        model,
        api_key,
    };
    let no_cancel = AtomicBool::new(false);
    let reply = llm::complete(
        &cfg,
        "You are a connectivity check.",
        "Reply with the single word: ready",
        |_| {},
        &no_cancel,
    )
    .await?;
    Ok(reply.chars().take(120).collect())
}

/// Reads a provider's model list. A blank key falls back to the stored one.
#[tauri::command]
pub async fn list_llm_models(
    app: AppHandle,
    base_url: String,
    api_key: String,
    models_url: Option<String>,
) -> Result<Vec<llm::LlmModel>, ApiError> {
    let key = if api_key.trim().is_empty() {
        settings::load_key(&app)
    } else {
        api_key
    };
    let cfg = llm::LlmCfg {
        base_url,
        model: String::new(),
        api_key: key,
    };
    llm::list_models(&cfg, models_url.as_deref())
        .await
        .map_err(e)
}

#[tauri::command]
pub async fn git_identity(repo: Option<String>) -> Result<config::GitIdentity, ApiError> {
    config::identity(repo.as_deref()).await.map_err(e)
}

/// Saves name and email at the global or repository scope and returns the new
/// effective identity. Both values empty clear the pair.
#[tauri::command]
pub async fn set_git_identity(
    repo: Option<String>,
    scope: String,
    name: String,
    email: String,
) -> Result<config::GitIdentity, ApiError> {
    config::set_identity(repo.as_deref(), &scope, &name, &email)
        .await
        .map_err(e)?;
    config::identity(repo.as_deref()).await.map_err(e)
}

#[tauri::command]
pub fn audit_tail(app: AppHandle, limit: Option<usize>) -> Vec<audit_log::AuditEntry> {
    audit_log::tail(&app, limit.unwrap_or(100))
}
