//! Publishes an existing local repository to a hosting provider.
//!
//! The API call creates the empty repository; git does the first push with a
//! one-process credential header, so the token is never written to disk in a
//! remote URL or `.git/config`.
use serde::Serialize;
use tauri::AppHandle;

use crate::git::{self, RepoState};

use super::error::ForgeError;
use super::github;
use super::model::{ForgeKind, HostProfile, PublishSpec};
use super::tokens;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishResult {
    pub url: String,
    pub state: RepoState,
}

/// The API rules GitHub applies to a repository name.
fn repo_name_error(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 100 {
        return Some("Repository names must be 1-100 characters.".into());
    }
    if name.starts_with('.') || name.starts_with('-') || name.ends_with('.') {
        return Some("A repository name cannot start with '.' or '-' or end with '.'.".into());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Some("Use letters, numbers, '-', '_' and '.' only.".into());
    }
    None
}

fn owner_error(owner: &str) -> Option<String> {
    if owner.is_empty() {
        return None;
    }
    if owner.len() > 39 {
        return Some("Owner names must be 1-39 characters.".into());
    }
    if !owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Some("An owner name uses letters, numbers and '-' only.".into());
    }
    if owner.starts_with('-') || owner.ends_with('-') {
        return Some("An owner name cannot start or end with '-'.".into());
    }
    None
}

pub async fn publish(
    app: &AppHandle,
    root: &str,
    profile: &HostProfile,
    spec: PublishSpec,
) -> Result<PublishResult, ForgeError> {
    if profile.kind != ForgeKind::GitHub {
        return Err(ForgeError::Unsupported);
    }

    let name = spec.name.trim();
    if let Some(error) = repo_name_error(name) {
        return Err(ForgeError::Message(error));
    }
    if spec.description.trim().chars().count() > 350 {
        return Err(ForgeError::Message(
            "Keep the description under 350 characters.".into(),
        ));
    }
    let owner = spec.owner.trim();
    if let Some(error) = owner_error(owner) {
        return Err(ForgeError::Message(error));
    }

    let before = git::state(root)
        .await
        .map_err(|error| ForgeError::Git(error.to_string()))?;
    if before.summary.detached {
        return Err(ForgeError::Message(
            "Check out a branch before publishing.".into(),
        ));
    }
    if !before.summary.has_commits {
        return Err(ForgeError::Message(
            "Commit something before publishing: the host needs at least one commit.".into(),
        ));
    }
    if before
        .summary
        .remotes
        .iter()
        .any(|remote| remote == "origin")
    {
        return Err(ForgeError::Message(
            "This repository already has an `origin` remote. Use Push, or remove it in Repo → Remotes first."
                .into(),
        ));
    }

    let token = tokens::read(app, &profile.host).ok_or(ForgeError::NoToken)?;
    let created = github::create_repo(profile, &token, owner, &spec).await?;

    if let Err(error) = git::remote_add(root, "origin", &created.clone_url).await {
        return Err(ForgeError::Message(format!(
            "The repository was created at {}, but adding the origin remote failed: {error}. Add it manually, then push.",
            created.url
        )));
    }

    let username = match profile.kind {
        ForgeKind::GitHub => "x-access-token",
        ForgeKind::GitLab => "oauth2",
        _ => "token",
    };
    if let Err(error) = git::push_with_token(
        root,
        "origin",
        &before.summary.branch,
        true,
        &profile.host,
        username,
        &token,
    )
    .await
    {
        return Err(ForgeError::Message(format!(
            "The repository was created at {}, but the first push failed: {error}. Fix the token or the connection, then retry Push.",
            created.url
        )));
    }

    let state = git::state(root)
        .await
        .map_err(|error| ForgeError::Git(error.to_string()))?;
    Ok(PublishResult {
        url: created.url,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_valid_name_and_owner() {
        assert!(repo_name_error("demo").is_none());
        assert!(repo_name_error("Demo.repo_2").is_none());
        assert!(owner_error("acme").is_none());
        assert!(owner_error("").is_none());
    }

    #[test]
    fn rejects_bad_names_and_owners() {
        assert!(repo_name_error("").is_some());
        assert!(repo_name_error(".hidden").is_some());
        assert!(repo_name_error("demo repo").is_some());
        assert!(owner_error("-acme").is_some());
        assert!(owner_error("acme org").is_some());
    }
}
