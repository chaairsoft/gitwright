//! Parses GitHub remote URLs and protects credentials in display URLs.
//!
//! Only github.com is classified in this phase. GitHub Enterprise support will
//! be added with an explicit host setting instead of guessing from the URL.

/// A GitHub repository parsed from a remote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedRemote {
    pub host: String,
    pub owner: String,
    pub repo: String,
    /// True for HTTPS, which is the only transport where the token header is
    /// injected by this app.
    pub https: bool,
}

pub fn parse(url: &str) -> Option<ParsedRemote> {
    let url = url.trim();
    if !is_remote(url) {
        return None;
    }

    let (host, path, https) = match url.split_once("://") {
        Some((scheme, rest)) => {
            let scheme = scheme.to_ascii_lowercase();
            let https = scheme == "https";
            if !matches!(scheme.as_str(), "https" | "http" | "ssh" | "git") {
                return None;
            }
            let (authority, path) = split_url(rest)?;
            (authority, path, https)
        }
        None => {
            let (host, path) = split_scp(url)?;
            (host, path, false)
        }
    };

    let host = normalize_host(host)?;
    if host != "github.com" {
        return None;
    }
    let path = clean_path(path)?;
    let mut parts = path.split('/');
    let owner = parts.next()?.to_string();
    let repo = parts.next()?.to_string();
    if owner.is_empty() || repo.is_empty() || parts.next().is_some() {
        return None;
    }

    Some(ParsedRemote {
        host,
        owner,
        repo,
        https,
    })
}

/// Removes credentials embedded in a URL before it is shown in the interface.
pub fn sanitize_url(url: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let slash = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(slash);
    let host = authority.rsplit('@').next().unwrap_or(authority);
    format!("{scheme}://{host}{path}")
}

/// Lowercase hostname, no port, no brackets.
pub fn normalize_host(value: &str) -> Option<String> {
    let value = value.trim();
    let stripped = if let Some(rest) = value.strip_prefix('[') {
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

fn split_url(rest: &str) -> Option<(&str, &str)> {
    let slash = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(slash);
    if authority.is_empty() {
        return None;
    }
    let host = authority.rsplit('@').next().unwrap_or(authority);
    (!host.is_empty()).then_some((host, path))
}

fn split_scp(url: &str) -> Option<(&str, &str)> {
    let (left, right) = url.split_once(':')?;
    if left.is_empty() || left.contains('/') || right.is_empty() || right.starts_with('/') {
        return None;
    }
    let host = left.rsplit('@').next().unwrap_or(left);
    (!host.is_empty()).then_some((host, right))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ssh_and_https_github_remotes() {
        let ssh = parse("git@github.com:owner/repo.git").unwrap();
        assert_eq!(ssh.host, "github.com");
        assert_eq!(ssh.owner, "owner");
        assert_eq!(ssh.repo, "repo");
        assert!(!ssh.https);

        let https = parse("https://github.com/owner/repo.git").unwrap();
        assert_eq!(https.owner, "owner");
        assert_eq!(https.repo, "repo");
        assert!(https.https);
    }

    #[test]
    fn reads_ssh_urls_with_a_port() {
        let found = parse("ssh://git@github.com:2222/owner/repo.git").unwrap();
        assert_eq!(found.host, "github.com");
        assert_eq!(found.owner, "owner");
        assert_eq!(found.repo, "repo");
        assert!(!found.https);
    }

    #[test]
    fn rejects_other_hosts_and_local_paths() {
        for url in [
            "",
            "/home/user/repo",
            "file:///tmp/repo",
            "git@example.com:group/repo.git",
            "https://github.com/owner/repo/extra",
            "https://github.com/owner",
            "C:/repo",
            "ext::sh -c touch /tmp/x",
        ] {
            assert!(parse(url).is_none(), "should reject {url}");
        }
    }

    #[test]
    fn hides_credentials_from_display_urls() {
        let url = "https://user:secret@github.com/owner/repo.git";
        assert_eq!(parse(url).unwrap().repo, "repo");

        let shown = sanitize_url(url);
        assert_eq!(shown, "https://github.com/owner/repo.git");
        assert!(!shown.contains("secret"));
    }
}
