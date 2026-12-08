//! Pushes through git with the stored token when the remote speaks HTTPS.
//!
//! SSH and remotes without a token fall back to plain git, so the user's
//! credential helper or SSH agent keeps working.
use tauri::AppHandle;

use crate::git::{self, RepoState};

use super::model::{ForgeKind, Transport};
use super::{host, registry, tokens};

/// Returns the host, HTTPS username and token when the URL can use one.
fn token_auth(app: &AppHandle, url: &str) -> Option<(String, String, String)> {
    let detected = host::detect(url)?;
    if detected.transport != Transport::Https {
        return None;
    }
    let kind = registry::kind_for(app, &detected.repo.host).unwrap_or(detected.repo.kind);
    let username = match kind {
        ForgeKind::GitHub => "x-access-token",
        ForgeKind::GitLab => "oauth2",
        ForgeKind::Unknown => return None,
    };
    let token = tokens::read(app, &detected.repo.host)?;
    Some((detected.repo.host, username.to_string(), token))
}

pub async fn push(
    app: &AppHandle,
    root: &str,
    remote: &str,
    branch: &str,
    set_upstream: bool,
) -> Result<RepoState, String> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| error.to_string())?;
    let Some(info) = remotes.iter().find(|entry| entry.name == remote) else {
        return Err(format!("unknown remote: {remote}"));
    };

    if let Some((host, username, token)) = token_auth(app, &info.url) {
        return git::push_with_token(root, remote, branch, set_upstream, &host, &username, &token)
            .await
            .map_err(|error| error.to_string());
    }

    git::push(root, remote, branch, set_upstream)
        .await
        .map_err(|error| error.to_string())
}

pub async fn push_tag(
    app: &AppHandle,
    root: &str,
    remote: &str,
    tag: &str,
) -> Result<RepoState, String> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| error.to_string())?;
    let Some(info) = remotes.iter().find(|entry| entry.name == remote) else {
        return Err(format!("unknown remote: {remote}"));
    };

    if let Some((host, username, token)) = token_auth(app, &info.url) {
        return git::push_tag_with_token(root, remote, tag, &host, &username, &token)
            .await
            .map_err(|error| error.to_string());
    }

    git::push_tag(root, remote, tag)
        .await
        .map_err(|error| error.to_string())
}
