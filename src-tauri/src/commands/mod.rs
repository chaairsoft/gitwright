//! Tauri command modules grouped by domain.
pub mod agent;
pub mod branches;
pub mod changes;
pub mod files;
pub mod github;
pub mod history;
pub mod release;
pub mod repository;
pub mod settings;
pub mod stash;

use tauri::AppHandle;

use crate::errors::ApiError;

/// Maps any backend error into the stable UI error shape.
pub(crate) fn e(err: impl ToString) -> ApiError {
    ApiError::from_text(err.to_string())
}

/// Records every write operation, successful or not, in the append-only log.
pub(crate) fn audit<T>(
    app: &AppHandle,
    action: &str,
    detail: serde_json::Value,
    res: Result<T, ApiError>,
) -> Result<T, ApiError> {
    let ok = res.is_ok();
    let error = res.as_ref().err().map(|error| error.detail.clone());
    crate::audit::record(app, action, &detail.to_string(), ok, error.as_deref());
    res
}

pub use agent::*;
pub use branches::*;
pub use changes::*;
pub use files::*;
pub use github::*;
pub use history::*;
pub use release::*;
pub use repository::*;
pub use settings::*;
pub use stash::*;
