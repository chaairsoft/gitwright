//! One error shape for every Tauri command.
//!
//! Git, the model provider and the settings layer all fail with free-form
//! English text. The backend classifies that text once into a stable `code`,
//! and the UI translates the code. The raw `detail` always travels with it, so
//! nothing is lost when an error is not recognised.

use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    /// Stable identifier the UI maps to a translated sentence, e.g. `gitAuth`.
    pub code: &'static str,
    /// Original message from git or the provider, kept for troubleshooting.
    pub detail: String,
}

impl ApiError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    /// Classifies a raw message. Unknown text keeps the `unknown` code so the
    /// UI shows the detail instead of inventing an explanation.
    pub fn from_text(detail: impl Into<String>) -> Self {
        let detail = detail.into();
        let code = classify(&detail);
        Self::new(code, detail)
    }
}

impl From<String> for ApiError {
    fn from(value: String) -> Self {
        Self::from_text(value)
    }
}

impl From<&str> for ApiError {
    fn from(value: &str) -> Self {
        Self::from_text(value)
    }
}

impl From<crate::git::GitError> for ApiError {
    fn from(value: crate::git::GitError) -> Self {
        Self::from_text(value.to_string())
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for ApiError {}

/// Order matters: specific messages are checked before transport fallbacks.
fn classify(text: &str) -> &'static str {
    let t = text.to_ascii_lowercase();
    let has = |needle: &str| t.contains(needle);

    // User pressed stop
    if has("cancelled") || has("canceled") {
        return "cancelled";
    }

    // Configuration
    if has("no api key") {
        return "noApiKey";
    }
    if has("no api base url configured") {
        return "noBaseUrl";
    }
    if has("no model configured") {
        return "noModel";
    }
    if has("model returned an empty answer") {
        return "emptyModel";
    }

    // Git hosting and authentication
    if has("permission denied (publickey)") {
        return "sshKey";
    }
    if has("authentication failed")
        || has("could not read username")
        || has("could not read password")
        || has("terminal prompts disabled")
        || has("support for password authentication")
        || has("invalid username or password")
    {
        return "gitAuth";
    }
    if has("repository not found") {
        return "repoNotFound";
    }
    // GitHub refuses the push itself; there is no local override to confirm.
    if has("gh006") || has("protected branch update failed") {
        return "remoteProtected";
    }
    if has("still a draft") || has("draft pull request") {
        return "prDraft";
    }
    if has("not fully merged") {
        return "branchNotMerged";
    }
    if has("rate limit") || has("abuse detection") {
        return "rateLimit";
    }
    if has("workflow' scope")
        || (has("workflow") && has("refusing to allow an oauth app"))
        || (has("workflow") && has("scope"))
    {
        return "workflowScope";
    }
    if has("fetch first") || has("non-fast-forward") || has("updates were rejected") {
        return "pushRejected";
    }

    // Repository state
    if has("not a git repository") {
        return "notRepo";
    }
    if has("no such file or directory") || has("does not exist") || has("path not found") {
        return "pathMissing";
    }
    if has("merge conflict") || has("unmerged") || has("conflict (content)") {
        return "conflict";
    }
    if has("nothing is staged") || has("nothing to commit") || has("no changes added") {
        return "nothingToCommit";
    }
    if has("no upstream") {
        return "noUpstream";
    }
    if has("branch is protected") || has("protected branch") || has("overrid") {
        return "protected";
    }

    // Model provider
    if has("unauthorized") || has("invalid api key") || has("incorrect api key") {
        return "modelAuth";
    }
    if has("401") || has("403") {
        return "modelAuth";
    }
    if has("model_not_found") || (has("model") && has("not found")) {
        return "modelNotFound";
    }

    // Transport, checked last so specific messages win
    if has("error sending request")
        || has("connection refused")
        || has("connection reset")
        || has("dns error")
        || has("failed to connect")
        || has("network is unreachable")
        || has("error trying to connect")
    {
        return "network";
    }
    if has("timed out") || has("timeout") {
        return "timeout";
    }

    "unknown"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_failures() {
        assert_eq!(
            classify("fatal: Authentication failed for 'https://github.com/x/y'"),
            "gitAuth"
        );
        assert_eq!(
            classify("remote: Repository not found.\nfatal: repository 'x' not found"),
            "repoNotFound"
        );
        assert_eq!(
            classify("git@github.com: Permission denied (publickey)."),
            "sshKey"
        );
        assert_eq!(
            classify("remote: error: GH006: Protected branch update failed for refs/heads/main."),
            "remoteProtected"
        );
        assert_eq!(
            classify(
                "refusing to allow an OAuth App to create or update workflow `.github/workflows/release.yml` without `workflow` scope"
            ),
            "workflowScope"
        );
        assert_eq!(
            classify("fatal: unable to access 'https://x': Could not resolve host: dns error"),
            "network"
        );
        assert_eq!(classify("git command timed out after 180s"), "timeout");
        assert_eq!(
            classify("No API key yet. Open Settings (⌘,) and paste your key."),
            "noApiKey"
        );
        assert_eq!(
            classify("nothing is staged — stage the files you want to commit"),
            "nothingToCommit"
        );
    }

    #[test]
    fn keeps_unknown_detail() {
        let error = ApiError::from_text("something very specific broke");
        assert_eq!(error.code, "unknown");
        assert_eq!(error.detail, "something very specific broke");
    }
}
