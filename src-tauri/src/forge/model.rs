//! Provider-neutral descriptions of a hosting service and a repository.
//!
//! Nothing here performs a request: this is the vocabulary the adapters added
//! in the next phases will share.
use serde::{Deserialize, Serialize};

/// The hosting platform behind a remote.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ForgeKind {
    GitHub,
    GitLab,
    /// A host the app has not recognised yet; the user can classify it later.
    Unknown,
}

/// How the repository is reached.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Transport {
    Https,
    Http,
    Ssh,
    Git,
    Other,
}

/// Where a host listens, derived from its kind.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HostProfile {
    /// Lowercase hostname without a user, port or path.
    pub host: String,
    pub kind: ForgeKind,
    pub web_base: String,
    /// `None` when the host is not classified and the API path is unknown.
    pub api_base: Option<String>,
    pub graphql_base: Option<String>,
}

impl HostProfile {
    /// Builds the bases a host usually uses. Self-hosted instances keep the
    /// same path layout as their upstream product.
    pub fn for_host(host: &str, kind: ForgeKind) -> Self {
        let web_base = format!("https://{host}");

        let (api_base, graphql_base) = match kind {
            ForgeKind::GitHub if host == "github.com" => (
                Some("https://api.github.com".to_string()),
                Some("https://api.github.com/graphql".to_string()),
            ),
            ForgeKind::GitHub => (
                Some(format!("https://{host}/api/v3")),
                Some(format!("https://{host}/api/graphql")),
            ),
            ForgeKind::GitLab => (
                Some(format!("https://{host}/api/v4")),
                Some(format!("https://{host}/api/graphql")),
            ),
            ForgeKind::Unknown => (None, None),
        };

        Self {
            host: host.to_string(),
            kind,
            web_base,
            api_base,
            graphql_base,
        }
    }
}

/// A repository on a host. `path` is opaque on purpose: GitLab nests groups,
/// and splitting on the first `/` would break them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RepoId {
    pub host: String,
    pub kind: ForgeKind,
    pub path: String,
}

/// The result of parsing one remote URL.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedRemote {
    pub repo: RepoId,
    pub profile: HostProfile,
    pub transport: Transport,
}

/// A provider the user chose for a host the app could not classify, or chose
/// to correct. Only the kind is stored; the bases are derived again so they
/// follow the kind.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HostOverride {
    pub host: String,
    pub kind: ForgeKind,
}

/// What the publish dialog sends. The shapes match the existing interface.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishSpec {
    pub name: String,
    /// Empty means the authenticated account.
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub private: bool,
}

/// The account a token belongs to, as the host reports it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeAccount {
    pub host: String,
    pub kind: ForgeKind,
    pub login: String,
    pub name: Option<String>,
    pub url: Option<String>,
    pub avatar_url: Option<String>,
}

/// One remote of the open repository, ready for the interface.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteHost {
    pub remote: String,
    /// The URL with any userinfo removed, so a password or token embedded in a
    /// remote can never reach the interface.
    pub url: String,
    pub host: Option<String>,
    pub path: Option<String>,
    pub kind: ForgeKind,
    pub transport: Transport,
    /// True when the kind comes from a saved override rather than detection.
    pub overridden: bool,
    /// Whether a forge token is stored for this host.
    pub has_token: bool,
    /// "keychain" | "file" | "none"
    pub token_storage: String,
    pub web_base: Option<String>,
    pub api_base: Option<String>,
}

/// A change request summary, shared by GitHub pull requests and GitLab merge
/// requests. Field names match the existing interface.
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
pub struct PrCommit {
    pub oid: String,
    pub short_oid: String,
    pub headline: String,
    pub author: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrFile {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrDetails {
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
    pub commits: Vec<PrCommit>,
    pub files: Vec<PrFile>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrSpec {
    pub title: String,
    pub body: String,
    pub base: String,
    pub head: String,
    #[serde(default)]
    pub draft: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrRef {
    pub url: String,
    pub number: Option<u64>,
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
    fn serializes_names_the_frontend_expects() {
        let value = serde_json::to_value(ForgeKind::GitHub).unwrap();
        assert_eq!(value, serde_json::json!("gitHub"));
        assert_eq!(
            serde_json::to_value(ForgeKind::GitLab).unwrap(),
            serde_json::json!("gitLab")
        );
        assert_eq!(
            serde_json::to_value(Transport::Https).unwrap(),
            serde_json::json!("https")
        );
    }

    #[test]
    fn builds_api_bases_for_known_hosts() {
        let github = HostProfile::for_host("github.com", ForgeKind::GitHub);
        assert_eq!(github.api_base.as_deref(), Some("https://api.github.com"));

        let enterprise = HostProfile::for_host("github.example.com", ForgeKind::GitHub);
        assert_eq!(
            enterprise.api_base.as_deref(),
            Some("https://github.example.com/api/v3")
        );

        let unknown = HostProfile::for_host("git.internal", ForgeKind::Unknown);
        assert_eq!(unknown.api_base, None);
    }
}
