//! Small HTTP helpers shared by every adapter.
use std::time::Duration;

use super::error::ForgeError;

const TIMEOUT: Duration = Duration::from_secs(20);

pub fn client() -> Result<reqwest::Client, ForgeError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| ForgeError::Network(error.to_string()))
}

pub fn user_agent() -> String {
    format!("Gitwright/{}", env!("CARGO_PKG_VERSION"))
}

/// Maps a provider response to the shared error variants. The body is only
/// kept as a short detail and never contains the token.
pub async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, ForgeError> {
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
        422 => ForgeError::Message(detail),
        _ => ForgeError::Message(format!("the host answered {status}: {detail}")),
    })
}
