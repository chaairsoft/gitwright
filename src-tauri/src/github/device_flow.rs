//! GitHub OAuth Device Flow.
//!
//! Users press one button, approve in the browser and return; no client
//! secret exists in the desktop app and no callback server is needed.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use super::account;
use super::client;
use super::error::GitHubError;
use super::models::{GitHubAccount, GitHubHost};
use super::token;

/// Public client id, injected at build time. It is not committed so forks do
/// not accidentally reuse the official OAuth app.
fn client_id() -> Option<&'static str> {
    option_env!("GITHUB_CLIENT_ID")
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

pub fn available() -> bool {
    client_id().is_some()
}

fn required_client_id() -> Result<&'static str, GitHubError> {
    client_id().ok_or_else(|| {
        GitHubError::Message(
            "GitHub sign-in is not configured in this build. Use a personal access token instead."
                .into(),
        )
    })
}
const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const SCOPES: &str = "repo read:org workflow";

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Deserialize)]
struct RawDeviceCode {
    device_code: String,
    user_code: String,
    verification_uri: String,
    #[serde(default = "default_interval")]
    expires_in: u64,
    #[serde(default = "default_interval")]
    interval: u64,
}

fn default_interval() -> u64 {
    5
}

#[derive(Serialize, Clone, Debug)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DevicePoll {
    Pending { interval: u64 },
    SlowDown { interval: u64 },
    Ready { account: GitHubAccount },
    Expired,
    Denied,
}

pub async fn start() -> Result<DeviceCode, GitHubError> {
    let client_id = required_client_id()?;
    let client = client::client()?;
    let response = client
        .post(DEVICE_CODE_URL)
        .header("Accept", "application/json")
        .header("User-Agent", client::user_agent())
        .form(&[("client_id", client_id), ("scope", SCOPES)])
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;

    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    if !status.is_success() {
        return Err(GitHubError::Message(format!(
            "GitHub login could not start ({status}): {}",
            text.chars().take(300).collect::<String>()
        )));
    }
    let raw: RawDeviceCode = serde_json::from_str(&text).map_err(|error| {
        GitHubError::Message(format!("could not read the device code: {error}"))
    })?;

    Ok(DeviceCode {
        device_code: raw.device_code,
        user_code: raw.user_code,
        verification_uri: raw.verification_uri,
        expires_in: raw.expires_in,
        interval: raw.interval.max(1),
    })
}

/// Polls the token endpoint once. `Pending`/`SlowDown` are normal states, not
/// errors: the interface keeps polling and backs off.
pub async fn poll(app: &AppHandle, device_code: &str) -> Result<DevicePoll, GitHubError> {
    let client_id = required_client_id()?;
    let client = client::client()?;
    let response = client
        .post(ACCESS_TOKEN_URL)
        .header("Accept", "application/json")
        .header("User-Agent", client::user_agent())
        .form(&[
            ("client_id", client_id),
            ("device_code", device_code),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;

    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    if !status.is_success() {
        return Err(GitHubError::Message(format!(
            "GitHub login failed ({status}): {}",
            text.chars().take(300).collect::<String>()
        )));
    }
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        GitHubError::Message(format!("could not read the login response: {error}"))
    })?;

    if let Some(state) = error_state(&value)? {
        return Ok(state);
    }
    let Some(access_token) = value
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
    else {
        return Err(GitHubError::Message(
            "GitHub did not return an access token".into(),
        ));
    };
    token::set(app, "github.com", access_token).map_err(GitHubError::Message)?;
    let host = GitHubHost::for_host("github.com");
    let account = account::viewer(&host, access_token).await?;
    Ok(DevicePoll::Ready { account })
}

/// Returns the non-terminal states; `None` means a token is waiting to be read.
fn error_state(value: &Value) -> Result<Option<DevicePoll>, GitHubError> {
    let Some(error) = value.get("error").and_then(Value::as_str) else {
        return Ok(None);
    };
    let interval = value
        .get("interval")
        .and_then(Value::as_u64)
        .unwrap_or(5)
        .max(1);

    match error {
        "authorization_pending" => Ok(Some(DevicePoll::Pending { interval })),
        "slow_down" => Ok(Some(DevicePoll::SlowDown {
            interval: interval + 5,
        })),
        "expired_token" => Ok(Some(DevicePoll::Expired)),
        "access_denied" => Ok(Some(DevicePoll::Denied)),
        other => Err(GitHubError::Message(format!(
            "GitHub login failed: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_the_device_flow_states() {
        assert!(matches!(
            error_state(&json!({ "error": "authorization_pending" })),
            Ok(Some(DevicePoll::Pending { .. }))
        ));
        assert!(matches!(
            error_state(&json!({ "error": "slow_down" })),
            Ok(Some(DevicePoll::SlowDown { interval: 10 }))
        ));
        assert!(matches!(
            error_state(&json!({ "error": "expired_token" })),
            Ok(Some(DevicePoll::Expired))
        ));
        assert!(matches!(
            error_state(&json!({ "error": "access_denied" })),
            Ok(Some(DevicePoll::Denied))
        ));
        assert!(matches!(
            error_state(&json!({ "access_token": "gho_x" })),
            Ok(None)
        ));
        assert!(error_state(&json!({ "error": "weird" })).is_err());
    }
}
