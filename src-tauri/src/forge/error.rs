//! Errors shared by every forge adapter.
//!
//! Providers word the same failure differently; adapters map their response to
//! one of these variants so the interface can show one actionable sentence.
use thiserror::Error;

use crate::errors::ApiError;

#[derive(Debug, Error)]
pub enum ForgeError {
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

impl ForgeError {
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

impl From<ForgeError> for ApiError {
    fn from(error: ForgeError) -> Self {
        let detail = error.to_string();
        let code = match &error {
            ForgeError::Unauthorized => "forgeAuth",
            ForgeError::NoToken => "forgeNoToken",
            ForgeError::Forbidden(_) => "forgeForbidden",
            ForgeError::NotFound(_) => "forgeNotFound",
            ForgeError::Conflict(_) => "conflict",
            ForgeError::RateLimited { .. } => "forgeRateLimit",
            ForgeError::Unsupported => "forgeUnsupported",
            ForgeError::Network(_) => "network",
            ForgeError::Git(_) | ForgeError::Message(_) => "unknown",
        };
        ApiError::new(code, detail)
    }
}
