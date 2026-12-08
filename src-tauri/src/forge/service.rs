//! Provider dispatch: one entry point, one module per provider.
use super::error::ForgeError;
use super::github;
use super::gitlab;
use super::model::{
    ForgeAccount, ForgeKind, HostProfile, MergeStrategy, PrDetails, PrRef, PrSpec, PullRequest,
};

/// Reads the account behind a token from the right provider.
pub async fn account(profile: &HostProfile, token: &str) -> Result<ForgeAccount, ForgeError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(ForgeError::Unauthorized);
    }

    match profile.kind {
        ForgeKind::GitHub => github::viewer(profile, token).await,
        ForgeKind::GitLab => gitlab::viewer(profile, token).await,
        ForgeKind::Unknown => Err(ForgeError::Unsupported),
    }
}

pub async fn pull_requests(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    filter: &str,
) -> Result<Vec<PullRequest>, ForgeError> {
    match profile.kind {
        ForgeKind::GitHub => github::pull_requests(profile, token, repo, filter).await,
        ForgeKind::GitLab => gitlab::pull_requests(profile, token, repo, filter).await,
        ForgeKind::Unknown => Err(ForgeError::Unsupported),
    }
}

pub async fn pull_request_details(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    number: u64,
) -> Result<PrDetails, ForgeError> {
    match profile.kind {
        ForgeKind::GitHub => github::pull_request_details(profile, token, repo, number).await,
        ForgeKind::GitLab => gitlab::pull_request_details(profile, token, repo, number).await,
        ForgeKind::Unknown => Err(ForgeError::Unsupported),
    }
}

pub async fn create_pull_request(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    spec: PrSpec,
) -> Result<PrRef, ForgeError> {
    match profile.kind {
        ForgeKind::GitHub => github::create_pull_request(profile, token, repo, spec).await,
        ForgeKind::GitLab => gitlab::create_pull_request(profile, token, repo, spec).await,
        ForgeKind::Unknown => Err(ForgeError::Unsupported),
    }
}

pub async fn merge_pull_request(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), ForgeError> {
    match profile.kind {
        ForgeKind::GitHub => {
            github::merge_pull_request(profile, token, repo, number, strategy, delete_branch).await
        }
        ForgeKind::GitLab => {
            gitlab::merge_pull_request(profile, token, repo, number, strategy, delete_branch).await
        }
        ForgeKind::Unknown => Err(ForgeError::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    fn serve_once(status: u16, body: &'static str) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, receiver) = channel();

        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut request = Vec::new();
            let mut buffer = [0u8; 2048];
            loop {
                let read = stream.read(&mut buffer).unwrap_or(0);
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let _ = sender.send(String::from_utf8_lossy(&request).to_string());

            let reason = match status {
                200 => "OK",
                401 => "Unauthorized",
                403 => "Forbidden",
                _ => "Error",
            };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        });

        (format!("http://127.0.0.1:{port}"), receiver)
    }

    fn profile(base: String, kind: ForgeKind) -> HostProfile {
        HostProfile {
            host: "example.test".into(),
            kind,
            web_base: "https://example.test".into(),
            api_base: Some(base),
            graphql_base: None,
        }
    }

    #[tokio::test]
    async fn reads_a_github_account() {
        let body = r#"{"login":"octocat","name":"The Octocat","html_url":"https://github.com/octocat","avatar_url":"https://avatars.example/o.png"}"#;
        let (base, request) = serve_once(200, body);

        let found = account(&profile(base, ForgeKind::GitHub), "ghp_test")
            .await
            .unwrap();

        assert_eq!(found.login, "octocat");
        assert_eq!(found.name.as_deref(), Some("The Octocat"));
        let request = request.recv().unwrap();
        assert!(request.contains("GET /user"));
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer ghp_test"));
        assert!(request.contains("x-github-api-version: 2022-11-28"));
    }

    #[tokio::test]
    async fn reads_a_gitlab_account() {
        let body = r#"{"username":"root","name":"Administrator","web_url":"https://gitlab.example/root","avatar_url":null}"#;
        let (base, request) = serve_once(200, body);

        let found = account(&profile(base, ForgeKind::GitLab), "glpat-test")
            .await
            .unwrap();

        assert_eq!(found.login, "root");
        let request = request.recv().unwrap();
        assert!(request.contains("GET /user"));
        assert!(request.to_lowercase().contains("private-token: glpat-test"));
    }

    #[tokio::test]
    async fn maps_a_rejected_token() {
        let (base, _request) = serve_once(401, r#"{"message":"Bad credentials"}"#);
        let result = account(&profile(base, ForgeKind::GitHub), "wrong").await;
        assert!(matches!(result, Err(ForgeError::Unauthorized)));
    }

    #[tokio::test]
    async fn refuses_an_unclassified_provider() {
        let result = account(
            &profile("http://127.0.0.1:1".into(), ForgeKind::Unknown),
            "x",
        )
        .await;
        assert!(matches!(result, Err(ForgeError::Unsupported)));
    }
}
