//! Settings + credential storage.
//!
//! The API key is kept in a separate file with 0600 permissions (same approach
//! gh uses on Linux) and is never returned to the webview or written to logs.
//! The production path is the OS keychain — see README "Security".
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

use crate::llm::LlmCfg;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RecentRepo {
    pub path: String,
    pub name: String,
    pub last_opened: u64,
}

impl Default for RecentRepo {
    fn default() -> Self {
        Self {
            path: String::new(),
            name: String::new(),
            last_opened: 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Stored {
    pub base_url: String,
    pub model: String,
    pub protect_main: bool,
    pub recent_repos: Vec<RecentRepo>,
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            model: String::new(),
            protect_main: true,
            recent_repos: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub base_url: String,
    pub model: String,
    /// Always empty on the way out; accepted on the way in (blank = keep).
    #[serde(default)]
    pub api_key: String,
    pub protect_main: bool,
    pub recent_repos: Vec<RecentRepo>,
    pub has_api_key: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct KeyFile {
    api_key: String,
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("could not resolve config dir: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create config dir: {e}"))?;
    Ok(dir)
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(config_dir(app)?.join("settings.json"))
}

fn key_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(config_dir(app)?.join("credentials.json"))
}

pub fn load_stored(app: &AppHandle) -> Stored {
    let Ok(path) = settings_path(app) else {
        return Stored::default();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_stored(app: &AppHandle, stored: &Stored) -> Result<(), String> {
    let path = settings_path(app)?;
    let json = serde_json::to_string_pretty(stored).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("could not write settings: {e}"))
}

fn load_key(app: &AppHandle) -> String {
    let Ok(path) = key_path(app) else {
        return String::new();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<KeyFile>(&s).ok())
        .map(|k| k.api_key)
        .unwrap_or_default()
}

fn save_key(app: &AppHandle, api_key: &str) -> Result<(), String> {
    let path = key_path(app)?;
    let json = serde_json::to_string(&KeyFile {
        api_key: api_key.to_string(),
    })
    .map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("could not write credentials: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn get(app: &AppHandle) -> SettingsDto {
    let stored = load_stored(app);
    SettingsDto {
        base_url: stored.base_url,
        model: stored.model,
        api_key: String::new(),
        protect_main: stored.protect_main,
        recent_repos: stored.recent_repos,
        has_api_key: !load_key(app).trim().is_empty(),
    }
}

pub fn save(app: &AppHandle, dto: SettingsDto) -> Result<SettingsDto, String> {
    if !dto.api_key.trim().is_empty() {
        save_key(app, dto.api_key.trim())?;
    }
    let stored = Stored {
        base_url: dto.base_url.trim().to_string(),
        model: dto.model.trim().to_string(),
        protect_main: dto.protect_main,
        recent_repos: dto.recent_repos,
    };
    save_stored(app, &stored)?;
    Ok(get(app))
}

pub fn touch_recent(app: &AppHandle, root: &str) -> Result<(), String> {
    let mut stored = load_stored(app);
    let name = std::path::Path::new(root)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| root.to_string());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    stored.recent_repos.retain(|r| r.path != root);
    stored.recent_repos.insert(
        0,
        RecentRepo {
            path: root.to_string(),
            name,
            last_opened: now,
        },
    );
    stored.recent_repos.truncate(8);
    save_stored(app, &stored)
}

pub fn llm_config(app: &AppHandle) -> Result<LlmCfg, String> {
    let stored = load_stored(app);
    let api_key = load_key(app);
    if api_key.trim().is_empty() {
        return Err("No API key yet. Open Settings (⌘,) and paste your key.".into());
    }
    Ok(LlmCfg {
        base_url: stored.base_url,
        model: stored.model,
        api_key,
    })
}
