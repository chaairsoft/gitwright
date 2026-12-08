//! Errors shared by every forge adapter.
//!
//! Providers word the same failure differently; adapters map their response to
//! one of these variants so the interface can show one actionable sentence.
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ForgeError {
    #[error("authentication is required")]
    Unauthorized,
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
