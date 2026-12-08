//! Integration with code-hosting services.
//!
//! GitHub and GitLab are the supported providers. Each has its own module;
//! `service` dispatches by kind and the rest of the app uses the neutral model.
pub mod error;
pub mod github;
pub mod gitlab;
pub mod host;
pub mod http;
pub mod model;
pub mod publish;
pub mod push;
pub mod registry;
pub mod service;
pub mod tokens;

use crate::git;
use tauri::AppHandle;

pub use error::ForgeError;
pub use model::{
    ForgeAccount, ForgeKind, HostOverride, HostProfile, PublishSpec, RemoteHost, RepoId, Transport,
};
pub use service::account;

/// The provider context of the open repository: which host, which repository
/// path and, when present, a token for it.
pub struct RepoContext {
    pub profile: HostProfile,
    pub repo: RepoId,
    pub token: Option<String>,
}

/// Resolves the default remote of a repository to a provider context. Returns
/// `None` when the repo has no remote or the host is not classified.
pub async fn context(app: &AppHandle, root: &str) -> Result<Option<RepoContext>, ForgeError> {
    let state = git::state(root)
        .await
        .map_err(|error| ForgeError::Git(error.to_string()))?;
    let remotes = git::remotes(root)
        .await
        .map_err(|error| ForgeError::Git(error.to_string()))?;
    let name = &state.summary.default_remote;
    let url = remotes
        .iter()
        .find(|remote| &remote.name == name)
        .map(|remote| remote.url.clone())
        .or(state.summary.remote_url.clone());
    let Some(url) = url else {
        return Ok(None);
    };
    let Some(detected) = host::detect(&url) else {
        return Ok(None);
    };

    let kind = registry::kind_for(app, &detected.repo.host).unwrap_or(detected.repo.kind);
    if kind == ForgeKind::Unknown {
        return Ok(None);
    }
    let token = tokens::read(app, &detected.repo.host);
    let profile = HostProfile::for_host(&detected.repo.host, kind);
    let repo = RepoId {
        host: detected.repo.host,
        kind,
        path: detected.repo.path,
    };
    Ok(Some(RepoContext {
        profile,
        repo,
        token,
    }))
}

/// Lists the open repository's remotes with the host they point at. Display
/// URLs are stripped of credentials before they leave Rust.
pub async fn remote_hosts(
    root: &str,
    overrides: &[HostOverride],
) -> Result<Vec<RemoteHost>, ForgeError> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| ForgeError::Git(error.to_string()))?;

    Ok(remotes
        .into_iter()
        .map(|remote| {
            let url = host::sanitize_url(&remote.url);
            match host::detect(&remote.url) {
                Some(found) => {
                    let detected_host = found.repo.host;
                    let saved = overrides.iter().find(|entry| entry.host == detected_host);
                    let kind = saved.map(|entry| entry.kind).unwrap_or(found.repo.kind);
                    let profile = HostProfile::for_host(&detected_host, kind);
                    RemoteHost {
                        remote: remote.name,
                        url,
                        host: Some(detected_host),
                        path: Some(found.repo.path),
                        kind,
                        transport: found.transport,
                        overridden: saved.is_some(),
                        has_token: false,
                        token_storage: "none".into(),
                        web_base: Some(profile.web_base),
                        api_base: profile.api_base,
                    }
                }
                None => RemoteHost {
                    remote: remote.name,
                    url,
                    host: None,
                    path: None,
                    kind: ForgeKind::Unknown,
                    transport: Transport::Other,
                    overridden: false,
                    has_token: false,
                    token_storage: "none".into(),
                    web_base: None,
                    api_base: None,
                },
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[tokio::test]
    async fn lists_remotes_and_hides_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        git(dir.path(), &["init", "-b", "main"]);
        git(
            dir.path(),
            &[
                "remote",
                "add",
                "origin",
                "https://user:secret@github.com/owner/repo.git",
            ],
        );

        let hosts = remote_hosts(root, &[]).await.unwrap();
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].remote, "origin");
        assert_eq!(hosts[0].kind, ForgeKind::GitHub);
        assert_eq!(hosts[0].path.as_deref(), Some("owner/repo"));
        assert_eq!(hosts[0].url, "https://github.com/owner/repo.git");
        assert!(!hosts[0].url.contains("secret"));
    }

    #[tokio::test]
    async fn applies_a_saved_host_override() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        git(dir.path(), &["init", "-b", "main"]);
        git(
            dir.path(),
            &[
                "remote",
                "add",
                "origin",
                "https://git.company.com/team/repo.git",
            ],
        );

        let overrides = [HostOverride {
            host: "git.company.com".into(),
            kind: ForgeKind::GitLab,
        }];
        let hosts = remote_hosts(root, &overrides).await.unwrap();
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].kind, ForgeKind::GitLab);
        assert!(hosts[0].overridden);
        assert_eq!(
            hosts[0].api_base.as_deref(),
            Some("https://git.company.com/api/v4")
        );
    }
}
