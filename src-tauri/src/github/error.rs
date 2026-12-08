//! GitHub errors.
//!
//! Providers word the same failure differently; adapters map their response to
//! one of these variants so the interface can show one actionable sentence.
use thiserror::Error;

use crate::errors::ApiError;

#[derive(Debug, Error)]
pub enum GitHubError {
    #[error("authentication is required")]
    Unauthorized,
    #[error("no token is stored for this host")]
    NoToken,
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("rate limited by the host")]
    RateLimited { retry_after: Option<u64> },
    #[error("this feature is not supported by the host")]
    Unsupported,
    #[error("network: {0}")]
    Network(String),
    #[error("git: {0}")]
    Git(String),
    #[error("{0}")]
    Message(String),
}

impl GitHubError {
    /// A short code for the audit log, without provider-specific text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::NoToken => "noToken",
            Self::Forbidden(_) => "forbidden",
            Self::NotFound(_) => "notFound",
            Self::Conflict(_) => "conflict",
            Self::RateLimited { .. } => "rateLimited",
            Self::Unsupported => "unsupported",
            Self::Network(_) => "network",
            Self::Git(_) => "git",
            Self::Message(_) => "message",
        }
    }
}

impl From<GitHubError> for ApiError {
    fn from(error: GitHubError) -> Self {
        let detail = error.to_string();
        let code = match &error {
            GitHubError::Unauthorized => "githubAuth",
            GitHubError::NoToken => "githubNoToken",
            GitHubError::Forbidden(_) => "githubForbidden",
            GitHubError::NotFound(_) => "githubNotFound",
            GitHubError::Conflict(_) => "conflict",
            GitHubError::RateLimited { .. } => "githubRateLimit",
            GitHubError::Unsupported => "githubUnsupported",
            GitHubError::Network(_) => "network",
            GitHubError::Git(_) | GitHubError::Message(_) => "unknown",
        };
        ApiError::new(code, detail)
    }
}
