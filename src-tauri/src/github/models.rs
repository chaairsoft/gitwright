//! GitHub-specific types. No multi-provider abstraction lives here.
use serde::{Deserialize, Serialize};

use crate::git::RepoState;

/// GitHub.com or a GitHub Enterprise host.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubHost {
    pub host: String,
    pub web_base: String,
    pub api_base: String,
    pub graphql_base: Option<String>,
}

impl GitHubHost {
    pub fn for_host(host: &str) -> Self {
        if host.eq_ignore_ascii_case("github.com") {
            Self {
                host: "github.com".into(),
                web_base: "https://github.com".into(),
                api_base: "https://api.github.com".into(),
                graphql_base: Some("https://api.github.com/graphql".into()),
            }
        } else {
            Self {
                host: host.to_string(),
                web_base: format!("https://{host}"),
                api_base: format!("https://{host}/api/v3"),
                graphql_base: Some(format!("https://{host}/api/graphql")),
            }
        }
    }
}

/// Owner and repository name. GitHub always uses exactly two path segments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubRepo {
    pub owner: String,
    pub name: String,
}

impl GitHubRepo {
    pub fn path(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

/// One remote of the open repository.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubRemote {
    pub remote: String,
    /// Userinfo is stripped before this leaves Rust.
    pub url: String,
    pub host: String,
    pub owner: String,
    pub repo: String,
    pub has_token: bool,
    /// "keychain" | "file" | "none"
    pub token_storage: String,
}

/// The account a token belongs to.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitHubAccount {
    pub host: String,
    pub login: String,
    pub name: Option<String>,
    pub url: Option<String>,
    pub avatar_url: Option<String>,
}

/// What the publish dialog sends.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewRepository {
    pub name: String,
    /// Empty means the authenticated account.
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub private: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishResult {
    pub url: String,
    pub state: RepoState,
}

/// A pull request summary.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub head: String,
    pub base: String,
    pub url: String,
    pub author: String,
    pub updated_at: String,
    pub review: Option<String>,
    pub mergeable: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CheckInfo {
    pub name: String,
    pub state: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReviewInfo {
    pub author: String,
    pub state: String,
    pub body: String,
    pub submitted_at: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestCommit {
    pub oid: String,
    pub short_oid: String,
    pub headline: String,
    pub author: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestFile {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestDetails {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: String,
    pub draft: bool,
    pub head: String,
    pub base: String,
    pub url: String,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub review: Option<String>,
    pub mergeable: Option<String>,
    pub checks: Vec<CheckInfo>,
    pub reviews: Vec<ReviewInfo>,
    pub commits: Vec<PullRequestCommit>,
    pub files: Vec<PullRequestFile>,
}

/// What the create dialog sends.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewPullRequest {
    pub title: String,
    pub body: String,
    pub base: String,
    pub head: String,
    #[serde(default)]
    pub draft: bool,
}

/// A created pull request.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestLink {
    pub url: String,
    pub number: Option<u64>,
}

/// A release created from the UI.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewRelease {
    pub tag: String,
    pub title: String,
    pub notes: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseLink {
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MergeStrategy {
    Squash,
    Merge,
    Rebase,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_github_api_base() {
        let github = GitHubHost::for_host("github.com");
        assert_eq!(github.api_base, "https://api.github.com");
        assert_eq!(
            github.graphql_base.as_deref(),
            Some("https://api.github.com/graphql")
        );

        let enterprise = GitHubHost::for_host("github.example.com");
        assert_eq!(enterprise.api_base, "https://github.example.com/api/v3");
    }

    #[test]
    fn joins_owner_and_repository() {
        let repo = GitHubRepo {
            owner: "team".into(),
            name: "repo".into(),
        };
        assert_eq!(repo.path(), "team/repo");
    }
}
