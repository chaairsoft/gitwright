//! Parses Git remote URLs into a host, a repository path and a transport.
//!
//! The path is never split into owner and name: GitLab supports nested groups
//! and other hosts use different layouts.
use super::model::{DetectedRemote, ForgeKind, HostProfile, RepoId, Transport};

/// Parses a remote URL. `None` means it is not a network remote the app can
/// classify (a local path, a bundle, or an unknown transport).
pub fn detect(url: &str) -> Option<DetectedRemote> {
    let url = url.trim();
    if !is_remote(url) {
        return None;
    }

    let (transport, host, path) = match url.split_once("://") {
        Some((scheme, rest)) => {
            let scheme = scheme.to_ascii_lowercase();
            let transport = match scheme.as_str() {
                "https" => Transport::Https,
                "http" => Transport::Http,
                "ssh" => Transport::Ssh,
                "git" => Transport::Git,
                _ => return None,
            };
            let (authority, path) = split_url(rest)?;
            (transport, authority, path)
        }
        None => {
            let (host, path) = split_scp(url)?;
            (Transport::Ssh, host, path)
        }
    };

    let host = clean_host(host)?;
    let path = clean_path(path)?;
    let kind = kind_for_host(&host);
    let profile = HostProfile::for_host(&host, kind);

    Some(DetectedRemote {
        repo: RepoId { host, kind, path },
        profile,
        transport,
    })
}

/// Removes credentials embedded in a URL before it is shown in the interface.
/// `https://user:token@host/x` becomes `https://host/x`.
pub fn sanitize_url(url: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        // SCP-like URLs only carry a username (`git@host:path`), never a token.
        return url.to_string();
    };
    let slash = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(slash);
    let host = authority.rsplit('@').next().unwrap_or(authority);
    format!("{scheme}://{host}{path}")
}

fn is_remote(url: &str) -> bool {
    if url.is_empty() || url.len() > 2000 || url.starts_with('-') {
        return false;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("ext::") || lower.starts_with("file://") {
        return false;
    }
    if url.starts_with('/') || url.starts_with('~') || url.starts_with('.') {
        return false;
    }
    // A Windows path such as C:/repo or C:\repo is local, not a remote.
    let bytes = url.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\')
    {
        return false;
    }
    !url.chars().any(|c| c.is_control())
}

/// Splits `[user@]host[:port]/path` from a URL that already lost its scheme.
fn split_url(rest: &str) -> Option<(&str, &str)> {
    let slash = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(slash);
    if authority.is_empty() {
        return None;
    }
    let host = authority.rsplit('@').next().unwrap_or(authority);
    (!host.is_empty()).then_some((host, path))
}

/// Splits the SCP-like `[user@]host:path` form.
fn split_scp(url: &str) -> Option<(&str, &str)> {
    let (left, right) = url.split_once(':')?;
    if left.is_empty() || left.contains('/') || right.is_empty() || right.starts_with('/') {
        return None;
    }
    let host = left.rsplit('@').next().unwrap_or(left);
    (!host.is_empty()).then_some((host, right))
}

/// Normalizes a hostname from the interface: lowercase, no port, no brackets.
pub fn normalize_host(value: &str) -> Option<String> {
    clean_host(value)
}

fn clean_host(value: &str) -> Option<String> {
    let value = value.trim();
    let stripped = if let Some(rest) = value.strip_prefix('[') {
        // IPv6 host with an optional port: [::1]:2222
        rest.split_once(']').map(|(host, _)| host).unwrap_or(value)
    } else if let Some((host, port)) = value.rsplit_once(':') {
        if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
            host
        } else {
            value
        }
    } else {
        value
    };

    let host = stripped.trim().to_ascii_lowercase();
    if host.is_empty()
        || host.len() > 253
        || host.starts_with('-')
        || host.ends_with('-')
        || host.contains('/')
        || host.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    Some(host)
}

fn clean_path(value: &str) -> Option<String> {
    let value = value.trim_start_matches('/');
    let value = value.split(['?', '#']).next().unwrap_or("");
    let value = value.trim_end_matches('/');
    let lower = value.to_ascii_lowercase();
    let value = if lower.ends_with(".git") && value.len() > 4 {
        &value[..value.len() - 4]
    } else {
        value
    };
    let value = value.trim_end_matches('/');

    if value.is_empty()
        || value.starts_with('-')
        || value.chars().any(|c| c.is_control())
        || value
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    Some(value.to_string())
}

pub fn kind_for_host(host: &str) -> ForgeKind {
    match host {
        "github.com" => ForgeKind::GitHub,
        "gitlab.com" => ForgeKind::GitLab,
        "bitbucket.org" => ForgeKind::Bitbucket,
        "dev.azure.com" | "ssh.dev.azure.com" => ForgeKind::AzureDevOps,
        // Codeberg runs Forgejo, which speaks the Gitea API.
        "codeberg.org" | "gitea.com" => ForgeKind::Gitea,
        _ if host.ends_with(".visualstudio.com") => ForgeKind::AzureDevOps,
        _ => ForgeKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detected(url: &str) -> DetectedRemote {
        detect(url).unwrap_or_else(|| panic!("expected {url} to be a remote"))
    }

    #[test]
    fn reads_scp_style_github() {
        let found = detected("git@github.com:owner/repo.git");
        assert_eq!(found.repo.host, "github.com");
        assert_eq!(found.repo.kind, ForgeKind::GitHub);
        assert_eq!(found.repo.path, "owner/repo");
        assert_eq!(found.transport, Transport::Ssh);
        assert_eq!(
            found.profile.api_base.as_deref(),
            Some("https://api.github.com")
        );
    }

    #[test]
    fn keeps_nested_gitlab_groups_together() {
        let found = detected("https://gitlab.com/group/sub/repo.git");
        assert_eq!(found.repo.host, "gitlab.com");
        assert_eq!(found.repo.kind, ForgeKind::GitLab);
        assert_eq!(found.repo.path, "group/sub/repo");
        assert_eq!(found.transport, Transport::Https);
        assert_eq!(
            found.profile.api_base.as_deref(),
            Some("https://gitlab.com/api/v4")
        );
    }

    #[test]
    fn leaves_a_self_hosted_provider_unknown() {
        let found = detected("https://git.company.com/team/repo.git");
        assert_eq!(found.repo.host, "git.company.com");
        assert_eq!(found.repo.kind, ForgeKind::Unknown);
        assert_eq!(found.repo.path, "team/repo");
        assert_eq!(found.profile.api_base, None);
        assert_eq!(found.profile.web_base, "https://git.company.com");
    }

    #[test]
    fn reads_ssh_urls_with_a_port() {
        let found = detected("ssh://git@host:2222/team/repo.git");
        assert_eq!(found.repo.host, "host");
        assert_eq!(found.repo.path, "team/repo");
        assert_eq!(found.transport, Transport::Ssh);
    }

    #[test]
    fn recognizes_azure_devops() {
        let found = detected("https://dev.azure.com/org/project/_git/repo");
        assert_eq!(found.repo.kind, ForgeKind::AzureDevOps);
        assert_eq!(found.repo.path, "org/project/_git/repo");

        let ssh = detected("git@ssh.dev.azure.com:v3/org/project/repo");
        assert_eq!(ssh.repo.kind, ForgeKind::AzureDevOps);
        assert_eq!(ssh.repo.path, "v3/org/project/repo");
    }

    #[test]
    fn removes_the_git_suffix_and_trailing_slashes() {
        assert_eq!(detected("https://github.com/o/r/").repo.path, "o/r");
        assert_eq!(
            detected("https://github.com/o/r.git?ref=main").repo.path,
            "o/r"
        );
        assert_eq!(detected("git@github.com:o/r").repo.path, "o/r");
    }

    #[test]
    fn rejects_local_and_unsafe_remotes() {
        for url in [
            "",
            "/home/user/repo",
            "~/repo",
            "./repo",
            "file:///tmp/repo",
            "C:/repo",
            "C:\\repo",
            "-upload-pack",
            "ext::sh -c touch /tmp/x",
        ] {
            assert!(detect(url).is_none(), "should reject {url}");
        }
    }

    #[test]
    fn hides_credentials_from_display_urls() {
        let url = "https://user:secret@github.com/owner/repo.git";
        let found = detected(url);
        assert_eq!(found.repo.path, "owner/repo");

        let shown = sanitize_url(url);
        assert_eq!(shown, "https://github.com/owner/repo.git");
        assert!(!shown.contains("secret"));

        assert_eq!(
            sanitize_url("git@github.com:owner/repo.git"),
            "git@github.com:owner/repo.git"
        );
    }
}
