//! Append-only audit log for every write operation.
//!
//! JSONL in the app config dir: human-readable, easy to export, and impossible
//! for the UI to edit. Rotated at 2 MB. Never contains credentials.
use serde::{Deserialize, Serialize};
use std::io::Write;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub ts: u64,
    pub action: String,
    pub ok: bool,
    pub detail: String,
    pub error: Option<String>,
}

const MAX_BYTES: u64 = 2_000_000;

fn log_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("audit.jsonl"))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

pub fn record(app: &AppHandle, action: &str, detail: &str, ok: bool, error: Option<&str>) {
    let Some(path) = log_path(app) else {
        return;
    };

    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            let rotated = path.with_file_name("audit.1.jsonl");
            let _ = std::fs::rename(&path, rotated);
        }
    }

    let entry = AuditEntry {
        ts: now(),
        action: action.to_string(),
        ok,
        detail: clip(detail, 600),
        error: error.map(|e| clip(e, 600)),
    };

    let Ok(line) = serde_json::to_string(&entry) else {
        return;
    };

    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        let _ = writeln!(file, "{line}");
    }
}

pub fn tail(app: &AppHandle, limit: usize) -> Vec<AuditEntry> {
    let Some(path) = log_path(app) else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let limit = limit.clamp(1, 500);
    let mut entries: Vec<AuditEntry> = text
        .lines()
        .rev()
        .take(limit)
        .filter_map(|line| serde_json::from_str::<AuditEntry>(line).ok())
        .collect();
    entries.reverse();
    entries
}
