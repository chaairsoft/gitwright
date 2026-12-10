//! Git credentials for GitHub remotes.
//!
//! HTTPS operations use the stored token for one process; SSH and remotes
//! without a token fall back to plain git.
use base64::Engine as _;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::AppHandle;

use crate::git::{self, ProgressSink, RepoState};

use super::{remote, token};

fn auth_header(token: &str) -> String {
    let value = base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{token}"));
    format!("AUTHORIZATION: basic {value}")
}

/// Extraheader config for every HTTPS GitHub remote with a stored token.
fn auth_envs<'a>(
    app: &AppHandle,
    urls: impl IntoIterator<Item = &'a str>,
) -> Vec<(String, String)> {
    let mut hosts: Vec<(String, String)> = Vec::new();
    for url in urls {
        let Some(parsed) = remote::parse(url) else {
            continue;
        };
        if !parsed.https || hosts.iter().any(|(host, _)| host == &parsed.host) {
            continue;
        }
        if let Some(token) = token::read(app, &parsed.host) {
            hosts.push((parsed.host, token));
        }
    }
    if hosts.is_empty() {
        return Vec::new();
    }

    let mut envs = vec![("GIT_CONFIG_COUNT".to_string(), hosts.len().to_string())];
    for (index, (host, token)) in hosts.iter().enumerate() {
        envs.push((
            format!("GIT_CONFIG_KEY_{index}"),
            format!("http.https://{host}/.extraheader"),
        ));
        envs.push((format!("GIT_CONFIG_VALUE_{index}"), auth_header(token)));
    }
    envs
}

fn token_auth(app: &AppHandle, url: &str) -> Option<(String, String)> {
    let parsed = remote::parse(url)?;
    if !parsed.https {
        return None;
    }
    let token = token::read(app, &parsed.host)?;
    Some((parsed.host, token))
}

/// GitHub refuses branches that change Actions files when the OAuth token has
/// no `workflow` scope. Turn the raw rejection into an actionable message.
fn push_error(error: String) -> String {
    let lower = error.to_ascii_lowercase();
    if lower.contains("workflow") && (lower.contains("scope") || lower.contains("refusing")) {
        return "GitHub rejected the push because the token lacks the `workflow` scope required to change GitHub Actions files. Sign out and sign in again, or use a token with the `workflow` scope.".into();
    }
    error
}

pub async fn push(
    app: &AppHandle,
    root: &str,
    remote_name: &str,
    branch: &str,
    set_upstream: bool,
) -> Result<RepoState, String> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| error.to_string())?;
    let Some(info) = remotes.iter().find(|entry| entry.name == remote_name) else {
        return Err(format!("unknown remote: {remote_name}"));
    };

    if let Some((host, token)) = token_auth(app, &info.url) {
        return git::push_with_token(
            root,
            remote_name,
            branch,
            set_upstream,
            &host,
            "x-access-token",
            &token,
        )
        .await
        .map_err(|error| push_error(error.to_string()));
    }

    git::push(root, remote_name, branch, set_upstream)
        .await
        .map_err(|error| push_error(error.to_string()))
}

pub async fn push_tag(
    app: &AppHandle,
    root: &str,
    remote_name: &str,
    tag: &str,
) -> Result<RepoState, String> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| error.to_string())?;
    let Some(info) = remotes.iter().find(|entry| entry.name == remote_name) else {
        return Err(format!("unknown remote: {remote_name}"));
    };

    if let Some((host, token)) = token_auth(app, &info.url) {
        return git::push_tag_with_token(root, remote_name, tag, &host, "x-access-token", &token)
            .await
            .map_err(|error| error.to_string());
    }

    git::push_tag(root, remote_name, tag)
        .await
        .map_err(|error| error.to_string())
}

/// Tag names present on the repository's default remote. Uses the stored
/// token for HTTPS remotes and the normal SSH path otherwise.
pub async fn remote_tags(app: &AppHandle, root: &str) -> Result<Vec<String>, String> {
    let state = git::state(root).await.map_err(|error| error.to_string())?;
    let Some(url) = state.summary.remote_url else {
        return Err("no remote".into());
    };
    let envs = auth_envs(app, [url.as_str()]);
    git::remote_tags(&url, &envs)
        .await
        .map_err(|error| error.to_string())
}

pub async fn fetch(app: &AppHandle, root: &str) -> Result<RepoState, String> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| error.to_string())?;
    let envs = auth_envs(app, remotes.iter().map(|remote| remote.url.as_str()));
    git::fetch_with_envs(root, &envs)
        .await
        .map_err(|error| error.to_string())
}

pub async fn pull(app: &AppHandle, root: &str) -> Result<RepoState, String> {
    let state = git::state(root).await.map_err(|error| error.to_string())?;
    let envs = auth_envs(app, state.summary.remote_url.iter().map(String::as_str));
    git::pull_with_envs(root, &envs)
        .await
        .map_err(|error| error.to_string())
}

pub async fn clone(
    app: &AppHandle,
    url: &str,
    destination: &str,
    depth: Option<u32>,
    branch: Option<String>,
    on_progress: ProgressSink,
    cancel: Arc<AtomicBool>,
) -> Result<RepoState, String> {
    let envs = auth_envs(app, [url]);
    git::clone_repo_stream_with_envs(url, destination, depth, branch, on_progress, cancel, &envs)
        .await
        .map_err(|error| error.to_string())
}
