//! Git credentials for GitHub remotes.
//!
//! HTTPS pushes use the stored token for one process; SSH and remotes without
//! a token fall back to plain git.
use tauri::AppHandle;

use crate::git::{self, RepoState};

use super::{remote, token};

fn token_auth(app: &AppHandle, url: &str) -> Option<(String, String)> {
    let parsed = remote::parse(url)?;
    if !parsed.https {
        return None;
    }
    let token = token::read(app, &parsed.host)?;
    Some((parsed.host, token))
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
        .map_err(|error| error.to_string());
    }

    git::push(root, remote_name, branch, set_upstream)
        .await
        .map_err(|error| error.to_string())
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
