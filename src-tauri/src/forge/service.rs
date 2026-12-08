//! The first authenticated call the adapters share: read the signed-in account.
//!
//! It validates a token without storing it and proves the host, the API base
//! and the authentication header before any write endpoint is added.
use std::time::Duration;

use serde::Deserialize;

use super::error::ForgeError;
use super::model::{ForgeAccount, ForgeKind, HostProfile};

const TIMEOUT: Duration = Duration::from_secs(20);

fn client() -> Result<reqwest::Client, ForgeError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| ForgeError::Network(error.to_string()))
}

fn user_agent() -> String {
    format!("Gitwright/{}", env!("CARGO_PKG_VERSION"))
}

/// Reads `/user` from GitHub or GitLab. The token is only used for this call.
pub async fn viewer(profile: &HostProfile, token: &str) -> Result<ForgeAccount, ForgeError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(ForgeError::Unauthorized);
    }
    let base = profile.api_base.as_deref().ok_or(ForgeError::Unsupported)?;

    match profile.kind {
        ForgeKind::GitHub => github(profile, base, token).await,
        ForgeKind::GitLab => gitlab(profile, base, token).await,
        _ => Err(ForgeError::Unsupported),
    }
}

#[derive(Deserialize)]
struct GitHubUser {
    login: String,
    name: Option<String>,
    html_url: Option<String>,
    avatar_url: Option<String>,
}

async fn github(
    profile: &HostProfile,
    base: &str,
    token: &str,
) -> Result<ForgeAccount, ForgeError> {
    let response = client()?
        .get(format!("{base}/user"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", user_agent())
        .bearer_auth(token)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;

    let response = ensure_success(response).await?;
    let user: GitHubUser = response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the account: {error}")))?;

    Ok(ForgeAccount {
        host: profile.host.clone(),
        kind: profile.kind,
        login: user.login,
        name: user.name,
        url: user.html_url,
        avatar_url: user.avatar_url,
    })
}

#[derive(Deserialize)]
struct GitLabUser {
    username: String,
    name: Option<String>,
    web_url: Option<String>,
    avatar_url: Option<String>,
}

async fn gitlab(
    profile: &HostProfile,
    base: &str,
    token: &str,
) -> Result<ForgeAccount, ForgeError> {
    let response = client()?
        .get(format!("{base}/user"))
        .header("Accept", "application/json")
        .header("User-Agent", user_agent())
        .header("PRIVATE-TOKEN", token)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;

    let response = ensure_success(response).await?;
    let user: GitLabUser = response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the account: {error}")))?;

    Ok(ForgeAccount {
        host: profile.host.clone(),
        kind: profile.kind,
        login: user.username,
        name: user.name,
        url: user.web_url,
        avatar_url: user.avatar_url,
    })
}

/// Maps a provider response to the shared error variants. The body is only
/// kept as a short detail and never contains the token.
async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, ForgeError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }

    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let exhausted = response
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim() == "0")
        .unwrap_or(false);

    let detail = response
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect::<String>();

    Err(match status.as_u16() {
        401 => ForgeError::Unauthorized,
        403 if exhausted => ForgeError::RateLimited { retry_after },
        403 => ForgeError::Forbidden(detail),
        404 => ForgeError::NotFound(detail),
        409 => ForgeError::Conflict(detail),
        429 => ForgeError::RateLimited { retry_after },
        _ => ForgeError::Message(format!("the host answered {status}: {detail}")),
    })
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

        let account = viewer(&profile(base, ForgeKind::GitHub), "ghp_test")
            .await
            .unwrap();

        assert_eq!(account.login, "octocat");
        assert_eq!(account.name.as_deref(), Some("The Octocat"));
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

        let account = viewer(&profile(base, ForgeKind::GitLab), "glpat-test")
            .await
            .unwrap();

        assert_eq!(account.login, "root");
        let request = request.recv().unwrap();
        assert!(request.contains("GET /user"));
        assert!(request.to_lowercase().contains("private-token: glpat-test"));
    }

    #[tokio::test]
    async fn maps_a_rejected_token() {
        let (base, _request) = serve_once(401, r#"{"message":"Bad credentials"}"#);
        let result = viewer(&profile(base, ForgeKind::GitHub), "wrong").await;
        assert!(matches!(result, Err(ForgeError::Unauthorized)));
    }

    #[tokio::test]
    async fn refuses_an_unsupported_provider() {
        let result = viewer(&profile("http://127.0.0.1:1".into(), ForgeKind::Gitea), "x").await;
        assert!(matches!(result, Err(ForgeError::Unsupported)));
    }
}
