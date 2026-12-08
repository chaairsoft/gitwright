//! Integration with code-hosting services.
//!
//! The phase-0 layer only classifies remotes; adapters added later implement
//! the provider APIs behind the same model.
pub mod error;
pub mod host;
pub mod model;

use crate::git;

pub use error::ForgeError;
pub use model::{ForgeKind, HostProfile, RemoteHost, RepoId, Transport};

/// Lists the open repository's remotes with the host they point at. Display
/// URLs are stripped of credentials before they leave Rust.
pub async fn remote_hosts(root: &str) -> Result<Vec<RemoteHost>, ForgeError> {
    let remotes = git::remotes(root)
        .await
        .map_err(|error| ForgeError::Git(error.to_string()))?;

    Ok(remotes
        .into_iter()
        .map(|remote| {
            let url = host::sanitize_url(&remote.url);
            match host::detect(&remote.url) {
                Some(found) => RemoteHost {
                    remote: remote.name,
                    url,
                    host: Some(found.repo.host),
                    path: Some(found.repo.path),
                    kind: found.repo.kind,
                    transport: found.transport,
                    web_base: Some(found.profile.web_base),
                    api_base: found.profile.api_base,
                },
                None => RemoteHost {
                    remote: remote.name,
                    url,
                    host: None,
                    path: None,
                    kind: ForgeKind::Unknown,
                    transport: Transport::Other,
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

        let hosts = remote_hosts(root).await.unwrap();
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].remote, "origin");
        assert_eq!(hosts[0].kind, ForgeKind::GitHub);
        assert_eq!(hosts[0].path.as_deref(), Some("owner/repo"));
        assert_eq!(hosts[0].url, "https://github.com/owner/repo.git");
        assert!(!hosts[0].url.contains("secret"));
    }
}
