//! GitHub integration. This is the only hosting provider implemented.
pub mod account;
pub mod actions;
pub mod agent_context;
pub mod client;
pub mod credentials;
pub mod device_flow;
pub mod error;
pub mod models;
pub mod pull_requests;
pub mod releases;
pub mod remote;
pub mod repositories;
pub mod token;

use tauri::AppHandle;

use crate::git;

pub use error::GitHubError;
pub use models::{
    GitHubAccount, GitHubHost, GitHubRemote, GitHubRepo, MergeStrategy, NewPullRequest,
    NewRepository, PublishResult, PullRequest, PullRequestDetails, PullRequestLink,
};
pub use repositories::publish;

/// The GitHub context of the open repository.
pub struct GitHubContext {
    pub host: GitHubHost,
    pub repo: GitHubRepo,
    pub token: Option<String>,
}

/// Resolves the default remote to a GitHub repository. Non-GitHub remotes and
/// missing remotes return `None`.
pub async fn context(app: &AppHandle, root: &str) -> Result<Option<GitHubContext>, GitHubError> {
    let state = git::state(root)
        .await
        .map_err(|error| GitHubError::Git(error.to_string()))?;
    let remotes = git::remotes(root)
        .await
        .map_err(|error| GitHubError::Git(error.to_string()))?;
    let name = &state.summary.default_remote;
    let url = remotes
        .iter()
        .find(|remote| &remote.name == name)
        .map(|remote| remote.url.clone())
        .or(state.summary.remote_url.clone());
    let Some(url) = url else {
        return Ok(None);
    };
    let Some(parsed) = remote::parse(&url) else {
        return Ok(None);
    };

    let host = GitHubHost::for_host(&parsed.host);
    let token = token::read(app, &host.host);
    Ok(Some(GitHubContext {
        host,
        repo: GitHubRepo {
            owner: parsed.owner,
            name: parsed.repo,
        },
        token,
    }))
}

/// GitHub remotes of the repository, with token status for the settings view.
pub async fn remotes(app: &AppHandle, root: &str) -> Result<Vec<GitHubRemote>, GitHubError> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| GitHubError::Git(error.to_string()))?;
    let mut result = Vec::new();
    for entry in remotes {
        let Some(parsed) = remote::parse(&entry.url) else {
            continue;
        };
        let status = token::status(app, &parsed.host);
        result.push(GitHubRemote {
            remote: entry.name,
            url: remote::sanitize_url(&entry.url),
            host: parsed.host,
            owner: parsed.owner,
            repo: parsed.repo,
            has_token: status.has_token,
            token_storage: status.storage,
        });
    }

    // A new repository has no remote yet, but publishing still needs a token.
    // Expose the default host so Settings can manage it.
    if !result.iter().any(|remote| remote.host == "github.com") {
        let status = token::status(app, "github.com");
        result.push(GitHubRemote {
            remote: "github.com".into(),
            url: "https://github.com".into(),
            host: "github.com".into(),
            owner: String::new(),
            repo: String::new(),
            has_token: status.has_token,
            token_storage: status.storage,
        });
    }
    Ok(result)
}
