//! Integration with code-hosting services.
//!
//! The phase-0 layer only classifies remotes; adapters added later implement
//! the provider APIs behind the same model.
pub mod error;
pub mod github;
pub mod host;
pub mod http;
pub mod model;
pub mod publish;
pub mod registry;
pub mod service;
pub mod tokens;

use crate::git;

pub use error::ForgeError;
pub use model::{
    ForgeAccount, ForgeKind, HostOverride, HostProfile, PublishSpec, RemoteHost, RepoId, Transport,
};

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
