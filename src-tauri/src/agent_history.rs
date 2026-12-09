//! Per-repository Agent conversation history.
//!
//! Files live in the app config directory, keyed by the canonical repository
//! path, never inside the repository. They are private (`0600` on Unix) and
//! capped by message count and byte size.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const MAX_MESSAGES: usize = 50;
const MAX_BYTES: usize = 512 * 1024;
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct StoredHistory {
    version: u32,
    messages: Vec<Value>,
}

fn history_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("could not resolve config dir: {error}"))?
        .join("agent");
    fs::create_dir_all(&dir).map_err(|error| format!("could not create {dir:?}: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    Ok(dir)
}

/// Stable FNV-1a hash of the canonical repository path.
fn history_key(repo: &str) -> String {
    let canonical = fs::canonicalize(repo)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|_| repo.to_string());
    let mut hash = 0xcbf29ce484222325u64;
    for byte in canonical.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn history_path(dir: &Path, repo: &str) -> PathBuf {
    dir.join(format!("{}.json", history_key(repo)))
}

fn capped(mut messages: Vec<Value>) -> Vec<Value> {
    if messages.len() > MAX_MESSAGES {
        messages.drain(0..messages.len() - MAX_MESSAGES);
    }
    messages
}

fn write_private(path: &Path, contents: &[u8]) -> Result<(), String> {
    let temporary = path.with_extension("json.tmp");
    {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&temporary)
            .map_err(|error| format!("could not write {temporary:?}: {error}"))?;
        file.write_all(contents)
            .map_err(|error| format!("could not write {temporary:?}: {error}"))?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600));
    }
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&temporary, path).map_err(|error| format!("could not replace {path:?}: {error}"))
}

fn save_in(dir: &Path, repo: &str, messages: Vec<Value>) -> Result<(), String> {
    let messages = capped(messages);
    let mut stored = StoredHistory {
        version: VERSION,
        messages,
    };
    let mut encoded =
        serde_json::to_vec_pretty(&stored).map_err(|error| format!("could not encode: {error}"))?;
    while encoded.len() > MAX_BYTES && stored.messages.len() > 1 {
        stored.messages.remove(0);
        encoded = serde_json::to_vec_pretty(&stored)
            .map_err(|error| format!("could not encode: {error}"))?;
    }
    write_private(&history_path(dir, repo), &encoded)
}

fn load_in(dir: &Path, repo: &str) -> Result<Vec<Value>, String> {
    let path = history_path(dir, repo);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("could not read {path:?}: {error}")),
    };
    let stored: StoredHistory = match serde_json::from_str(&text) {
        Ok(stored) => stored,
        Err(_) => return Ok(Vec::new()),
    };
    if stored.version != VERSION {
        return Ok(Vec::new());
    }
    Ok(capped(stored.messages))
}

fn clear_all_in(dir: &Path) -> Result<u32, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(format!("could not read {dir:?}: {error}")),
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => removed += 1,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("could not remove {path:?}: {error}")),
        }
    }
    Ok(removed)
}

fn clear_in(dir: &Path, repo: &str) -> Result<(), String> {
    let path = history_path(dir, repo);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("could not remove {path:?}: {error}")),
    }
}

pub fn load(app: &AppHandle, repo: &str) -> Result<Vec<Value>, String> {
    load_in(&history_dir(app)?, repo)
}

pub fn save(app: &AppHandle, repo: &str, messages: Vec<Value>) -> Result<(), String> {
    save_in(&history_dir(app)?, repo, messages)
}

pub fn clear(app: &AppHandle, repo: &str) -> Result<(), String> {
    clear_in(&history_dir(app)?, repo)
}

/// Removes every stored conversation. Only `.json` files in the history
/// directory are touched.
pub fn clear_all(app: &AppHandle) -> Result<u32, String> {
    clear_all_in(&history_dir(app)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keys_are_stable_and_path_specific() {
        assert_eq!(history_key("/tmp/repo"), history_key("/tmp/repo"));
        assert_ne!(history_key("/tmp/repo"), history_key("/tmp/other"));
    }

    #[test]
    fn round_trips_and_clears() {
        let dir = tempfile::tempdir().unwrap();
        let messages = vec![
            json!({ "role": "user", "text": "hello" }),
            json!({ "role": "assistant", "text": "hi" }),
        ];
        save_in(dir.path(), "/tmp/repo", messages.clone()).unwrap();
        assert_eq!(load_in(dir.path(), "/tmp/repo").unwrap(), messages);

        clear_in(dir.path(), "/tmp/repo").unwrap();
        assert!(load_in(dir.path(), "/tmp/repo").unwrap().is_empty());
    }

    #[test]
    fn clears_every_stored_conversation() {
        let dir = tempfile::tempdir().unwrap();
        save_in(
            dir.path(),
            "/tmp/one",
            vec![json!({ "role": "user", "text": "a" })],
        )
        .unwrap();
        save_in(
            dir.path(),
            "/tmp/two",
            vec![json!({ "role": "user", "text": "b" })],
        )
        .unwrap();
        assert_eq!(clear_all_in(dir.path()).unwrap(), 2);
        assert!(load_in(dir.path(), "/tmp/one").unwrap().is_empty());
        assert!(load_in(dir.path(), "/tmp/two").unwrap().is_empty());
    }

    #[test]
    fn keeps_only_the_newest_messages() {
        let dir = tempfile::tempdir().unwrap();
        let messages: Vec<Value> = (0..MAX_MESSAGES + 5)
            .map(|index| json!({ "role": "user", "text": index.to_string() }))
            .collect();
        save_in(dir.path(), "/tmp/repo", messages).unwrap();
        let loaded = load_in(dir.path(), "/tmp/repo").unwrap();
        assert_eq!(loaded.len(), MAX_MESSAGES);
        assert_eq!(loaded[0]["text"], "5");
    }
}
