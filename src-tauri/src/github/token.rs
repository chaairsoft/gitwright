//! GitHub tokens, keyed by host.
//!
//! The secret lives in the OS keychain. When no keychain is available it falls
//! back to a `0600` JSON file, the same policy the model API key uses. Tokens
//! are never returned to the interface; only the storage kind and a boolean
//! leave this module.
use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::remote;

const KEYRING_SERVICE: &str = "com.chaairsoft.gitwright";

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubTokenStatus {
    pub has_token: bool,
    /// "keychain" | "file" | "none"
    pub storage: String,
}

impl GitHubTokenStatus {
    fn none() -> Self {
        Self {
            has_token: false,
            storage: "none".into(),
        }
    }

    fn stored(storage: &str) -> Self {
        Self {
            has_token: true,
            storage: storage.into(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct TokenFile {
    tokens: BTreeMap<String, String>,
}

fn entry(host: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, &format!("github-token:{host}")).ok()
}

fn read_keyring(host: &str) -> Option<String> {
    let entry = entry(host)?;
    entry
        .get_password()
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn write_keyring_verified(host: &str, token: &str) -> bool {
    let Some(entry) = entry(host) else {
        return false;
    };
    if entry.set_password(token).is_err() {
        return false;
    }
    read_keyring(host).as_deref() == Some(token)
}

fn delete_keyring(host: &str) {
    if let Some(entry) = entry(host) {
        let _ = entry.delete_credential();
    }
}

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("could not resolve config dir: {error}"))?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("could not create config dir: {error}"))?;
    Ok(dir.join("github-credentials.json"))
}

fn read_file(app: &AppHandle) -> BTreeMap<String, String> {
    let Ok(path) = config_path(app) else {
        return BTreeMap::new();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<TokenFile>(&text).ok())
        .map(|file| file.tokens)
        .unwrap_or_default()
}

fn write_file(app: &AppHandle, tokens: &BTreeMap<String, String>) -> Result<(), String> {
    let path = config_path(app)?;
    let json = serde_json::to_string_pretty(&TokenFile {
        tokens: tokens.clone(),
    })
    .map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| format!("could not write credentials: {error}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Reports where a host's token lives without exposing it.
pub fn status(app: &AppHandle, host: &str) -> GitHubTokenStatus {
    if read_keyring(host).is_some() {
        return GitHubTokenStatus::stored("keychain");
    }
    if read_file(app).contains_key(host) {
        return GitHubTokenStatus::stored("file");
    }
    GitHubTokenStatus::none()
}

/// Reads a token for an adapter. Kept private to Rust.
pub fn read(app: &AppHandle, host: &str) -> Option<String> {
    if let Some(token) = read_keyring(host) {
        return Some(token);
    }
    read_file(app).remove(host)
}

pub fn set(app: &AppHandle, host: &str, token: &str) -> Result<GitHubTokenStatus, String> {
    let host = remote::normalize_host(host).ok_or_else(|| "invalid host name".to_string())?;
    let token = clean_token(token)?;

    if write_keyring_verified(&host, &token) {
        // Do not keep a second copy on disk once the keychain has it.
        let mut tokens = read_file(app);
        if tokens.remove(&host).is_some() {
            let _ = write_file(app, &tokens);
        }
        return Ok(GitHubTokenStatus::stored("keychain"));
    }

    let mut tokens = read_file(app);
    tokens.insert(host, token);
    write_file(app, &tokens)?;
    Ok(GitHubTokenStatus::stored("file"))
}

pub fn clear(app: &AppHandle, host: &str) -> Result<GitHubTokenStatus, String> {
    let host = remote::normalize_host(host).ok_or_else(|| "invalid host name".to_string())?;

    delete_keyring(&host);
    let mut tokens = read_file(app);
    if tokens.remove(&host).is_some() {
        write_file(app, &tokens)?;
    }
    Ok(GitHubTokenStatus::none())
}

fn clean_token(value: &str) -> Result<String, String> {
    let token = value.trim();
    if token.is_empty() {
        return Err("Enter a token.".into());
    }
    if token.len() > 2000 || token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("The token is not valid: it contains spaces or control characters.".into());
    }
    Ok(token.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_single_line_token() {
        assert_eq!(clean_token(" ghp_example ").unwrap(), "ghp_example");
        assert_eq!(clean_token("glpat-123").unwrap(), "glpat-123");
    }

    #[test]
    fn rejects_empty_or_multi_line_tokens() {
        assert!(clean_token("   ").is_err());
        assert!(clean_token("abc def").is_err());
        assert!(clean_token("abc\ndef").is_err());
    }
}
