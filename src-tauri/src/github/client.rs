//! Small HTTP helpers for the GitHub client.
use std::time::Duration;

use serde::de::DeserializeOwned;

use super::error::GitHubError;

const TIMEOUT: Duration = Duration::from_secs(20);

pub fn client() -> Result<reqwest::Client, GitHubError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| GitHubError::Network(error.to_string()))
}

pub fn user_agent() -> String {
    format!("Gitwright/{}", env!("CARGO_PKG_VERSION"))
}

/// Maps a provider response to the shared error variants. The body is only
/// kept as a short detail and never contains the token.
pub async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, GitHubError> {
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
        401 => GitHubError::Unauthorized,
        403 if exhausted => GitHubError::RateLimited { retry_after },
        403 => GitHubError::Forbidden(detail),
        404 => GitHubError::NotFound(detail),
        409 => GitHubError::Conflict(detail),
        429 => GitHubError::RateLimited { retry_after },
        422 => GitHubError::Message(detail),
        _ => GitHubError::Message(format!("the host answered {status}: {detail}")),
    })
}

/// A request with the GitHub authentication and API version headers.
pub(crate) fn request(
    client: &reqwest::Client,
    method: reqwest::Method,
    url: String,
    token: &str,
) -> reqwest::RequestBuilder {
    client
        .request(method, url)
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", user_agent())
}

/// A GET that maps status codes and parses JSON.
pub(crate) async fn get_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: String,
    token: &str,
) -> Result<T, GitHubError> {
    let response = request(client, reqwest::Method::GET, url, token)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = ensure_success(response).await?;
    response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the response: {error}")))
}

/// Runs a GraphQL mutation/query and surfaces GitHub's `errors` array.
pub(crate) async fn graphql(
    url: &str,
    token: &str,
    query: &str,
    variables: serde_json::Value,
) -> Result<serde_json::Value, GitHubError> {
    let client = client()?;
    let body = serde_json::json!({ "query": query, "variables": variables });
    let response = request(&client, reqwest::Method::POST, url.to_string(), token)
        .json(&body)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = ensure_success(response).await?;
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the response: {error}")))?;
    if let Some(errors) = value.get("errors").and_then(|errors| errors.as_array()) {
        if let Some(message) = errors
            .first()
            .and_then(|error| error.get("message"))
            .and_then(|message| message.as_str())
        {
            return Err(GitHubError::Message(message.to_string()));
        }
    }
    Ok(value)
}
