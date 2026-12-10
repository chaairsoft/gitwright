//! Settings + credential storage.
//!
//! The API key lives in the OS keychain when the platform provides one
//! (macOS Keychain, Windows Credential Manager, Secret Service on Linux).
//! When no secret service is available we fall back to a 0600 file, and the UI
//! reports which store is in use.
//! The key is never returned to the webview and never written to logs.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

use crate::llm::LlmCfg;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecentRepo {
    pub path: String,
    pub name: String,
    pub last_opened: u64,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Stored {
    pub base_url: String,
    pub model: String,
    pub protect_main: bool,
    pub save_agent_history: bool,
    #[serde(default = "default_true")]
    pub agent_github_context: bool,
    pub recent_repos: Vec<RecentRepo>,
    /// "keychain" once a key was written there; empty/"file" means the 0600 file.
    /// Persisted so the boot path never has to touch the OS keychain.
    #[serde(default)]
    pub key_store: String,
}

impl Default for Stored {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            model: String::new(),
            protect_main: true,
            save_agent_history: true,
            agent_github_context: true,
            recent_repos: Vec::new(),
            key_store: String::new(),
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
    #[serde(default = "default_true")]
    pub save_agent_history: bool,
    #[serde(default = "default_true")]
    pub agent_github_context: bool,
    pub recent_repos: Vec<RecentRepo>,
    pub has_api_key: bool,
    /// "keychain" | "file" | "none"
    #[serde(default)]
    pub key_storage: String,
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

const KEYRING_SERVICE: &str = "com.chaairsoft.gitwright";
const KEYRING_USER: &str = "llm-api-key";

fn keyring_entry() -> Option<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()
}

fn read_keyring() -> Option<String> {
    let entry = keyring_entry()?;
    match entry.get_password() {
        Ok(value) if !value.trim().is_empty() => Some(value),
        _ => None,
    }
}

fn write_keyring_verified(key: &str) -> bool {
    let Some(entry) = keyring_entry() else {
        return false;
    };
    if entry.set_password(key).is_err() {
        return false;
    }
    // Only trust the store if it reads back what we wrote.
    read_keyring().as_deref() == Some(key)
}

fn file_key(app: &AppHandle) -> String {
    let Ok(path) = key_path(app) else {
        return String::new();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<KeyFile>(&s).ok())
        .map(|k| k.api_key)
        .unwrap_or_default()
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

pub(crate) fn load_key(app: &AppHandle) -> String {
    let stored = load_stored(app);
    if stored.key_store == "keychain" {
        if let Some(key) = read_keyring() {
            return key;
        }
    }
    file_key(app)
}

/// Where the key currently lives, for honest reporting in the UI.
pub fn key_storage(app: &AppHandle) -> &'static str {
    let stored = load_stored(app);
    if stored.key_store == "keychain" {
        "keychain"
    } else if !file_key(app).trim().is_empty() || stored.key_store == "file" {
        "file"
    } else {
        "none"
    }
}

fn save_key(app: &AppHandle, api_key: &str) -> Result<&'static str, String> {
    if write_keyring_verified(api_key) {
        // Do not keep a second copy on disk once the keychain has it.
        if let Ok(path) = key_path(app) {
            let _ = std::fs::remove_file(path);
        }
        return Ok("keychain");
    }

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
    Ok("file")
}

pub fn get(app: &AppHandle) -> SettingsDto {
    let stored = load_stored(app);
    SettingsDto {
        base_url: stored.base_url,
        model: stored.model,
        api_key: String::new(),
        protect_main: stored.protect_main,
        save_agent_history: stored.save_agent_history,
        agent_github_context: stored.agent_github_context,
        recent_repos: stored.recent_repos,
        has_api_key: !load_key(app).trim().is_empty(),
        key_storage: key_storage(app).to_string(),
    }
}

pub fn save(app: &AppHandle, dto: SettingsDto) -> Result<SettingsDto, String> {
    let mut stored = load_stored(app);
    if !dto.api_key.trim().is_empty() {
        stored.key_store = save_key(app, dto.api_key.trim())?.to_string();
    }
    stored.base_url = dto.base_url.trim().to_string();
    stored.model = dto.model.trim().to_string();
    stored.protect_main = dto.protect_main;
    stored.save_agent_history = dto.save_agent_history;
    stored.agent_github_context = dto.agent_github_context;
    stored.recent_repos = dto.recent_repos;
    save_stored(app, &stored)?;
    Ok(get(app))
}

/// Drops one entry from the recent list. The repository on disk is untouched.
pub fn remove_recent(app: &AppHandle, path: &str) -> Result<SettingsDto, String> {
    let mut stored = load_stored(app);
    stored.recent_repos.retain(|r| r.path != path);
    save_stored(app, &stored)?;
    Ok(get(app))
}

/// Empties the recent list without touching any repository.
pub fn clear_recent(app: &AppHandle) -> Result<SettingsDto, String> {
    let mut stored = load_stored(app);
    stored.recent_repos.clear();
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

pub fn agent_history_enabled(app: &AppHandle) -> bool {
    load_stored(app).save_agent_history
}

pub fn agent_github_context_enabled(app: &AppHandle) -> bool {
    load_stored(app).agent_github_context
}

pub fn llm_config(app: &AppHandle) -> Result<LlmCfg, String> {
    let stored = load_stored(app);
    let api_key = load_key(app);
    if api_key.trim().is_empty() && !crate::llm::is_local(&stored.base_url) {
        return Err("No API key yet. Open Settings (⌘,) and paste your key.".into());
    }
    Ok(LlmCfg {
        base_url: stored.base_url,
        model: stored.model,
        api_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_old_settings_and_ignores_removed_provider_fields() {
        let old = r#"{
            "baseUrl": "https://api.example.com/v1",
            "model": "m",
            "protectMain": true,
            "recentRepos": [],
            "hostOverrides": [{ "host": "git.example.com", "kind": "gitLab" }]
        }"#;
        let stored: Stored = serde_json::from_str(old).unwrap();
        assert_eq!(stored.model, "m");
        assert_eq!(stored.base_url, "https://api.example.com/v1");
        assert!(stored.save_agent_history);
        assert!(stored.agent_github_context);
    }
}
