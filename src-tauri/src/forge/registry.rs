//! Saved provider classifications for hosts that cannot be inferred.
//!
//! Detection remains the default; an override is only the kind the user chose
//! for one hostname, so the API bases stay derived from that kind.
use tauri::AppHandle;

use super::host;
use super::model::{ForgeKind, HostOverride};
use crate::settings;

pub fn overrides(app: &AppHandle) -> Vec<HostOverride> {
    settings::load_stored(app).host_overrides
}

/// The kind a host should use: the saved override, then detection.
pub fn kind_for(app: &AppHandle, host: &str) -> Option<ForgeKind> {
    let host = host::normalize_host(host)?;
    if let Some(entry) = settings::load_stored(app)
        .host_overrides
        .into_iter()
        .find(|entry| entry.host == host)
    {
        return Some(entry.kind);
    }
    let kind = host::kind_for_host(&host);
    (kind != ForgeKind::Unknown).then_some(kind)
}

pub fn set(app: &AppHandle, host: &str, kind: ForgeKind) -> Result<(), String> {
    if kind == ForgeKind::Unknown {
        return Err("choose a provider for the host".into());
    }
    let host = host::normalize_host(host).ok_or_else(|| "invalid host name".to_string())?;

    let mut stored = settings::load_stored(app);
    stored.host_overrides.retain(|entry| entry.host != host);
    stored.host_overrides.push(HostOverride { host, kind });
    stored.host_overrides.sort_by(|a, b| a.host.cmp(&b.host));
    settings::save_stored(app, &stored)
}

pub fn clear(app: &AppHandle, host: &str) -> Result<(), String> {
    let host = host::normalize_host(host).ok_or_else(|| "invalid host name".to_string())?;

    let mut stored = settings::load_stored(app);
    let before = stored.host_overrides.len();
    stored.host_overrides.retain(|entry| entry.host != host);
    if stored.host_overrides.len() == before {
        return Ok(());
    }
    settings::save_stored(app, &stored)
}
