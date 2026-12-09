//! The signed-in account and the accounts available for publishing.
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::client;
use super::error::GitHubError;
use super::models::{GitHubAccount, GitHubHost};
use super::token;

#[derive(Deserialize)]
struct GitHubUser {
    login: String,
    name: Option<String>,
    html_url: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct ApiOrg {
    login: String,
}

/// Reads `/user`, validating the token and returning the account.
pub async fn viewer(host: &GitHubHost, token: &str) -> Result<GitHubAccount, GitHubError> {
    if token.trim().is_empty() {
        return Err(GitHubError::Unauthorized);
    }
    let client = client::client()?;
    let user: GitHubUser =
        client::get_json(&client, format!("{}/user", host.api_base), token.trim()).await?;

    Ok(GitHubAccount {
        host: host.host.clone(),
        login: user.login,
        name: user.name,
        url: user.html_url,
        avatar_url: user.avatar_url,
    })
}

/// One GitHub rate-limit pool (core, GraphQL, search). `reset` is Unix seconds.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitPool {
    #[serde(default)]
    pub limit: u64,
    #[serde(default)]
    pub used: u64,
    #[serde(default)]
    pub remaining: u64,
    #[serde(default)]
    pub reset: u64,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitHubRates {
    pub core: RateLimitPool,
    pub graphql: Option<RateLimitPool>,
}

#[derive(Deserialize, Default)]
struct RawRates {
    #[serde(default)]
    resources: RawResources,
}

#[derive(Deserialize, Default)]
struct RawResources {
    #[serde(default)]
    core: RateLimitPool,
    #[serde(default)]
    graphql: Option<RateLimitPool>,
}

/// The signed-in account together with what the stored token can do. Scopes
/// and quota come from GitHub's response headers, never from `gh`.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GitHubSession {
    pub host: String,
    pub login: String,
    pub name: Option<String>,
    pub url: Option<String>,
    pub avatar_url: Option<String>,
    /// OAuth scopes GitHub reports for this token. Empty for fine-grained
    /// tokens, which do not expose scopes through this header.
    pub scopes: Vec<String>,
    /// "keychain" | "file" | "none"
    pub storage: String,
    pub rates: GitHubRates,
}

/// Reads the stored session for a host. Missing tokens are not an error.
pub async fn session(
    app: &AppHandle,
    host_name: &str,
) -> Result<Option<GitHubSession>, GitHubError> {
    let status = token::status(app, host_name);
    if !status.has_token {
        return Ok(None);
    }
    let Some(token) = token::read(app, host_name) else {
        return Ok(None);
    };
    let host = GitHubHost::for_host(host_name);
    let mut session = session_with(&host, &token, &status.storage).await?;
    // `/rate_limit` is free and reports the GraphQL pool as well; a failure
    // keeps the core numbers from the response headers.
    if let Ok(rates) = rates_with(&host, &token).await {
        session.rates = rates;
    }
    Ok(Some(session))
}

/// Reads every rate-limit pool. This endpoint does not spend quota.
pub async fn rates_with(host: &GitHubHost, token: &str) -> Result<GitHubRates, GitHubError> {
    if token.trim().is_empty() {
        return Err(GitHubError::Unauthorized);
    }
    let client = client::client()?;
    let raw: RawRates = client::get_json(
        &client,
        format!("{}/rate_limit", host.api_base),
        token.trim(),
    )
    .await?;
    Ok(GitHubRates {
        core: raw.resources.core,
        graphql: raw.resources.graphql,
    })
}

/// Validates the token against `/user` and reads its metadata from headers.
pub async fn session_with(
    host: &GitHubHost,
    token: &str,
    storage: &str,
) -> Result<GitHubSession, GitHubError> {
    if token.trim().is_empty() {
        return Err(GitHubError::Unauthorized);
    }
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!("{}/user", host.api_base),
        token.trim(),
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let headers = response.headers().clone();
    let user: GitHubUser = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the response: {error}")))?;

    let scopes = headers
        .get("x-oauth-scopes")
        .and_then(|value| value.to_str().ok())
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|scope| !scope.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let number = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(0)
    };
    let limit = number("x-ratelimit-limit");
    let remaining = number("x-ratelimit-remaining");
    let used = number("x-ratelimit-used");
    let reset = number("x-ratelimit-reset");

    Ok(GitHubSession {
        host: host.host.clone(),
        login: user.login,
        name: user.name,
        url: user.html_url,
        avatar_url: user.avatar_url,
        scopes,
        storage: storage.to_string(),
        rates: GitHubRates {
            core: RateLimitPool {
                limit,
                used: if used == 0 && limit > 0 {
                    limit.saturating_sub(remaining)
                } else {
                    used
                },
                remaining,
                reset,
            },
            graphql: None,
        },
    })
}

/// Accounts the user can publish under: themselves first, then organizations.
/// A missing organization scope is not fatal.
pub async fn owners(host: &GitHubHost, token: &str) -> Result<Vec<String>, GitHubError> {
    let account = viewer(host, token).await?;
    let mut owners = vec![account.login];
    let client = client::client()?;

    if let Ok(orgs) = client::get_json_all::<ApiOrg>(
        &client,
        format!("{}/user/orgs?per_page=100", host.api_base),
        token.trim(),
        &host.api_base,
        5,
    )
    .await
    {
        for org in orgs {
            if !owners.iter().any(|owner| owner == &org.login) {
                owners.push(org.login);
            }
        }
    }
    Ok(owners)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    fn serve_once(status: u16, body: &'static str) -> (String, Receiver<String>) {
        serve_once_with(status, body, "")
    }

    fn serve_once_with(
        status: u16,
        body: &'static str,
        extra_headers: &'static str,
    ) -> (String, Receiver<String>) {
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

            let reason = if status == 200 { "OK" } else { "Error" };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra_headers}Connection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        });

        (format!("http://127.0.0.1:{port}"), receiver)
    }

    fn host(base: String) -> GitHubHost {
        GitHubHost {
            host: "github.com".into(),
            web_base: "https://github.com".into(),
            api_base: base,
            graphql_base: None,
        }
    }

    #[tokio::test]
    async fn reads_the_account_and_sends_the_token() {
        let body = r#"{"login":"octocat","name":"The Octocat","html_url":"https://github.com/octocat","avatar_url":null}"#;
        let (base, request) = serve_once(200, body);

        let account = viewer(&host(base), "ghp_test").await.unwrap();
        assert_eq!(account.login, "octocat");

        let request = request.recv().unwrap();
        assert!(request.contains("GET /user"));
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer ghp_test"));
    }

    #[tokio::test]
    async fn reads_scopes_and_quota_from_headers() {
        let body = r#"{"login":"octocat","name":null,"html_url":null,"avatar_url":null}"#;
        let (base, _request) = serve_once_with(
            200,
            body,
            "X-OAuth-Scopes: repo, read:org\r\nX-RateLimit-Remaining: 4999\r\nX-RateLimit-Limit: 5000\r\n",
        );

        let session = session_with(&host(base), "gho_test", "keychain")
            .await
            .unwrap();
        assert_eq!(session.login, "octocat");
        assert_eq!(session.scopes, vec!["repo", "read:org"]);
        assert_eq!(session.storage, "keychain");
        assert_eq!(session.rates.core.limit, 5000);
        assert_eq!(session.rates.core.remaining, 4999);
        // No x-ratelimit-used header in this response; derive it.
        assert_eq!(session.rates.core.used, 1);
    }

    #[tokio::test]
    async fn reads_every_rate_limit_pool() {
        let body = r#"{"resources":{"core":{"limit":5000,"used":8,"remaining":4992,"reset":1733752800},"graphql":{"limit":5000,"used":10,"remaining":4990,"reset":1733752800}}}"#;
        let (base, request) = serve_once(200, body);

        let rates = rates_with(&host(base), "gho_test").await.unwrap();
        assert_eq!(rates.core.remaining, 4992);
        assert_eq!(rates.core.used, 8);
        assert_eq!(rates.core.reset, 1733752800);
        assert_eq!(rates.graphql.unwrap().remaining, 4990);

        let request = request.recv().unwrap();
        assert!(request.contains("GET /rate_limit"));
    }

    #[tokio::test]
    async fn maps_a_rejected_token() {
        let (base, _request) = serve_once(401, r#"{"message":"Bad credentials"}"#);
        let result = viewer(&host(base), "wrong").await;
        assert!(matches!(result, Err(GitHubError::Unauthorized)));
    }
}
