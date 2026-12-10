//! A compact, metadata-only GitHub context for the Agent.
//!
//! The model receives repository state and, when the setting is enabled, the
//! current user's permission, token scopes, branch rulesets, head checks and
//! release protection. It never receives the token itself.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::AppHandle;

use super::{account, client, context, GitHubContext};
use crate::git;

const TTL: Duration = Duration::from_secs(60);
const MAX_RULESETS: usize = 12;
const MAX_FAILING_CHECKS: usize = 5;

struct Cached {
    at: Instant,
    text: String,
}

fn cache() -> &'static Mutex<HashMap<String, Cached>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Cached>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_get(key: &str) -> Option<String> {
    let mut cache = cache().lock().ok()?;
    let entry = cache.get(key)?;
    if entry.at.elapsed() > TTL {
        cache.remove(key);
        return None;
    }
    Some(entry.text.clone())
}

fn cache_put(key: String, text: String) {
    if let Ok(mut cache) = cache().lock() {
        cache.insert(
            key,
            Cached {
                at: Instant::now(),
                text,
            },
        );
    }
}

/// Builds the GitHub block appended to the Agent context. Every failure is
/// soft: the Agent still runs with the local repository state.
pub async fn build(app: &AppHandle, root: &str) -> String {
    let state = match git::state(root).await {
        Ok(state) => state,
        Err(error) => {
            return format!("GitHub context: repository state unavailable ({error}).");
        }
    };
    let branch = state.summary.branch.clone();
    let head = state.summary.head.clone().unwrap_or_default();
    let Some(gh) = context(app, root).await.ok().flatten() else {
        return "GitHub context: no GitHub remote.".into();
    };
    let Some(token) = gh
        .token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
    else {
        return "GitHub context: no token stored; permissions and protection are unknown.".into();
    };

    let key = format!(
        "{}|{}|{}|{}|{}",
        gh.host.host, gh.repo.owner, gh.repo.name, branch, head
    );
    if let Some(text) = cache_get(&key) {
        return text;
    }

    let text = collect(&gh, &token, &branch, &head).await;
    cache_put(key, text.clone());
    text
}

async fn collect(gh: &GitHubContext, token: &str, branch: &str, head: &str) -> String {
    let client = match client::client() {
        Ok(client) => client,
        Err(error) => return format!("GitHub context: unavailable ({error})."),
    };
    let base = &gh.host.api_base;
    let repo = gh.repo.path();
    let mut lines =
        vec!["GitHub context (metadata only; the token is never included):".to_string()];
    let mut notes: Vec<String> = Vec::new();

    let repo_info = client::get_json::<Value>(&client, format!("{base}/repos/{repo}"), token).await;
    let default_branch = repo_info
        .as_ref()
        .ok()
        .and_then(|value| value.get("default_branch"))
        .and_then(Value::as_str)
        .unwrap_or("main")
        .to_string();

    match &repo_info {
        Ok(value) => {
            lines.push(format!(
                "Repository: {}; default branch {default_branch}",
                visibility(value)
            ));
            if let Some(permissions) = value.get("permissions") {
                lines.push(format!("Access: {}", permission_summary(permissions)));
            }
        }
        Err(error) => notes.push(format!("repository metadata: {error}")),
    }

    match account::session_with(&gh.host, token, "keychain").await {
        Ok(session) => {
            let scopes = if session.scopes.is_empty() {
                "unknown (fine-grained token)".to_string()
            } else {
                session.scopes.join(", ")
            };
            lines.push(format!("Token scopes: {scopes}"));
        }
        Err(error) => notes.push(format!("token scopes: {error}")),
    }

    let branch_for_protection = if branch.is_empty() {
        default_branch.clone()
    } else {
        branch.to_string()
    };
    let branch_path = encode_segment(&branch_for_protection);
    match client::get_json::<Value>(
        &client,
        format!("{base}/repos/{repo}/branches/{branch_path}"),
        token,
    )
    .await
    {
        Ok(value) => {
            let protected = value
                .get("protected")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            lines.push(format!(
                "Branch {branch_for_protection}: protected={}",
                if protected { "yes" } else { "no" }
            ));
            if protected {
                match client::get_json::<Value>(
                    &client,
                    format!("{base}/repos/{repo}/branches/{branch_path}/protection"),
                    token,
                )
                .await
                {
                    Ok(value) => {
                        lines.push(format!("Classic protection: {}", summarize_classic(&value)))
                    }
                    Err(error) => notes.push(format!("classic protection: {error}")),
                }
            }
        }
        Err(error) => notes.push(format!("branch protection: {error}")),
    }

    let mut branch_rulesets = Vec::new();
    let mut tag_rulesets = Vec::new();
    match client::get_json::<Value>(&client, format!("{base}/repos/{repo}/rulesets"), token).await {
        Ok(value) => {
            if let Some(items) = value.as_array() {
                for item in items.iter().take(MAX_RULESETS) {
                    let Some(id) = item.get("id").and_then(Value::as_u64) else {
                        continue;
                    };
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("ruleset");
                    let target = item.get("target").and_then(Value::as_str).unwrap_or("");
                    let enforcement = item
                        .get("enforcement")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if enforcement != "active" {
                        continue;
                    }
                    let detail = client::get_json::<Value>(
                        &client,
                        format!("{base}/repos/{repo}/rulesets/{id}"),
                        token,
                    )
                    .await;
                    let Ok(detail) = detail else { continue };
                    let summary = summarize_ruleset(&detail);
                    if target == "branch"
                        && ruleset_matches_branch(&detail, &branch_for_protection, &default_branch)
                    {
                        branch_rulesets.push(format!("{name} ({summary})"));
                    } else if target == "tag" {
                        tag_rulesets.push(format!("{name} ({summary})"));
                    }
                }
            }
        }
        Err(error) => notes.push(format!("rulesets: {error}")),
    }
    if !branch_rulesets.is_empty() {
        lines.push(format!("Branch rulesets: {}", branch_rulesets.join("; ")));
    }
    if !tag_rulesets.is_empty() {
        lines.push(format!("Tag rulesets: {}", tag_rulesets.join("; ")));
    }

    if !head.is_empty() {
        match client::get_json::<Value>(
            &client,
            format!("{base}/repos/{repo}/commits/{head}/check-runs?per_page=100"),
            token,
        )
        .await
        {
            Ok(value) => lines.push(format!("Head checks: {}", summarize_checks(&value))),
            Err(error) => notes.push(format!("head checks: {error}")),
        }
    }

    match client::get_json::<Value>(&client, format!("{base}/repos/{repo}/environments"), token)
        .await
    {
        Ok(value) => {
            if let Some(environments) = value.get("environments").and_then(Value::as_array) {
                if let Some(release) = environments.iter().find(|environment| {
                    environment.get("name").and_then(Value::as_str) == Some("release")
                }) {
                    let mut summary = summarize_environment(release);
                    if release
                        .pointer("/deployment_branch_policy/custom_branch_policies")
                        .and_then(Value::as_bool)
                        == Some(true)
                    {
                        if let Ok(policies) = client::get_json::<Value>(
                            &client,
                            format!(
                                "{base}/repos/{repo}/environments/release/deployment-branch-policies"
                            ),
                            token,
                        )
                        .await
                        {
                            if let Some(items) =
                                policies.get("branch_policies").and_then(Value::as_array)
                            {
                                let names: Vec<String> = items
                                    .iter()
                                    .filter_map(|policy| {
                                        let name = policy.get("name").and_then(Value::as_str)?;
                                        let kind = policy
                                            .get("type")
                                            .and_then(Value::as_str)
                                            .unwrap_or("branch");
                                        Some(format!("{kind}:{name}"))
                                    })
                                    .collect();
                                if !names.is_empty() {
                                    summary.push_str(&format!("; policies {}", names.join(", ")));
                                }
                            }
                        }
                    }
                    lines.push(format!("Release environment: {summary}"));
                }
            }
        }
        Err(error) => notes.push(format!("environments: {error}")),
    }

    if let Ok(value) = client::get_json::<Value>(
        &client,
        format!("{base}/repos/{repo}/immutable-releases"),
        token,
    )
    .await
    {
        let enabled = value
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        lines.push(format!(
            "Immutable releases: {}",
            if enabled { "enabled" } else { "disabled" }
        ));
    }

    if !notes.is_empty() {
        lines.push(format!("Notes: {}", notes.join("; ")));
    }
    lines.join("\n")
}

fn visibility(value: &Value) -> String {
    match value.get("visibility").and_then(Value::as_str) {
        Some(visibility) if !visibility.is_empty() => visibility.to_string(),
        _ if value.get("private").and_then(Value::as_bool) == Some(true) => "private".into(),
        _ => "public".into(),
    }
}

fn permission_summary(permissions: &Value) -> String {
    let mut granted = Vec::new();
    for (key, label) in [
        ("admin", "admin"),
        ("maintain", "maintain"),
        ("push", "push"),
        ("triage", "triage"),
        ("pull", "pull"),
    ] {
        if permissions.get(key).and_then(Value::as_bool) == Some(true) {
            granted.push(label);
        }
    }
    if granted.is_empty() {
        "read-only or unknown".into()
    } else {
        granted.join(", ")
    }
}

fn encode_segment(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '~') {
                character.to_string()
            } else {
                format!("%{:02X}", character as u32)
            }
        })
        .collect()
}

fn ruleset_matches_branch(detail: &Value, branch: &str, default_branch: &str) -> bool {
    let Some(include) = detail
        .pointer("/conditions/ref_name/include")
        .and_then(Value::as_array)
    else {
        return false;
    };
    let target = format!("refs/heads/{branch}");
    include.iter().filter_map(Value::as_str).any(|pattern| {
        pattern == "~ALL"
            || (pattern == "~DEFAULT_BRANCH" && branch == default_branch)
            || glob_match(pattern, &target)
    })
}

fn glob_match(pattern: &str, value: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        value.starts_with(prefix)
    } else if let Some(suffix) = pattern.strip_prefix('*') {
        value.ends_with(suffix)
    } else {
        pattern == value
    }
}

fn summarize_ruleset(detail: &Value) -> String {
    let Some(rules) = detail.get("rules").and_then(Value::as_array) else {
        return "active".into();
    };
    let mut parts = Vec::new();
    for rule in rules {
        let kind = rule.get("type").and_then(Value::as_str).unwrap_or("");
        let label = match kind {
            "deletion" => "deletion blocked".to_string(),
            "non_fast_forward" => "force-push blocked".to_string(),
            "update" => "updates restricted".to_string(),
            "creation" => "creation restricted".to_string(),
            "pull_request" => format!("PR required{}", review_count(rule)),
            "required_status_checks" => "status checks required".to_string(),
            "required_linear_history" => "linear history".to_string(),
            "required_signatures" => "signed commits".to_string(),
            "required_deployments" => "deployment required".to_string(),
            "merge_queue" => "merge queue".to_string(),
            "code_scanning" => "code scanning".to_string(),
            "code_quality" => "code quality".to_string(),
            "workflows" => "workflow required".to_string(),
            other => other.to_string(),
        };
        parts.push(label);
    }
    if parts.is_empty() {
        "active".into()
    } else {
        parts.join(", ")
    }
}

fn review_count(rule: &Value) -> String {
    let count = rule
        .pointer("/parameters/required_approving_review_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if count == 0 {
        String::new()
    } else {
        format!(" ({count} review{})", if count == 1 { "" } else { "s" })
    }
}

fn summarize_classic(value: &Value) -> String {
    let mut parts = Vec::new();
    if value
        .get("required_pull_request_reviews")
        .is_some_and(|reviews| !reviews.is_null())
    {
        let count = value
            .pointer("/required_pull_request_reviews/required_approving_review_count")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        parts.push(if count > 0 {
            format!(
                "PR required ({count} review{})",
                if count == 1 { "" } else { "s" }
            )
        } else {
            "PR required".into()
        });
    }
    if let Some(checks) = value
        .pointer("/required_status_checks/contexts")
        .and_then(Value::as_array)
    {
        let names: Vec<&str> = checks.iter().filter_map(Value::as_str).collect();
        if !names.is_empty() {
            parts.push(format!("checks: {}", names.join(", ")));
        }
    }
    if value
        .pointer("/enforce_admins/enabled")
        .and_then(Value::as_bool)
        == Some(true)
    {
        parts.push("admins enforced".into());
    }
    if value
        .pointer("/required_linear_history/enabled")
        .and_then(Value::as_bool)
        == Some(true)
    {
        parts.push("linear history".into());
    }
    if value
        .pointer("/required_signatures/enabled")
        .and_then(Value::as_bool)
        == Some(true)
    {
        parts.push("signed commits".into());
    }
    if let Some(allow) = value
        .pointer("/allow_force_pushes/enabled")
        .and_then(Value::as_bool)
    {
        parts.push(
            if allow {
                "force pushes allowed"
            } else {
                "force pushes blocked"
            }
            .into(),
        );
    }
    if let Some(allow) = value
        .pointer("/allow_deletions/enabled")
        .and_then(Value::as_bool)
    {
        parts.push(
            if allow {
                "deletions allowed"
            } else {
                "deletions blocked"
            }
            .into(),
        );
    }
    if parts.is_empty() {
        "no rules".into()
    } else {
        parts.join(", ")
    }
}

fn summarize_checks(value: &Value) -> String {
    let total = value
        .get("total_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let mut success = 0;
    let mut failure = 0;
    let mut pending = 0;
    let mut skipped = 0;
    let mut failing = Vec::new();
    if let Some(runs) = value.get("check_runs").and_then(Value::as_array) {
        for run in runs {
            let status = run.get("status").and_then(Value::as_str).unwrap_or("");
            let conclusion = run.get("conclusion").and_then(Value::as_str).unwrap_or("");
            if status != "completed" {
                pending += 1;
                continue;
            }
            match conclusion {
                "success" => success += 1,
                "failure" | "timed_out" | "cancelled" | "action_required" => {
                    failure += 1;
                    if let Some(name) = run.get("name").and_then(Value::as_str) {
                        failing.push(name.to_string());
                    }
                }
                "skipped" | "neutral" => skipped += 1,
                _ => pending += 1,
            }
        }
    }
    let mut text = format!(
        "{total} total; {success} success, {failure} failure, {pending} pending, {skipped} skipped"
    );
    if !failing.is_empty() {
        text.push_str(&format!(
            "; failing: {}",
            failing
                .iter()
                .take(MAX_FAILING_CHECKS)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    text
}

fn summarize_environment(value: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(rules) = value.get("protection_rules").and_then(Value::as_array) {
        for rule in rules {
            match rule.get("type").and_then(Value::as_str).unwrap_or("") {
                "wait_timer" => {
                    let minutes = rule.get("wait_timer").and_then(Value::as_u64).unwrap_or(0);
                    parts.push(format!("wait {minutes}m"));
                }
                "required_reviewers" => parts.push("reviewers required".into()),
                "branch_policy" => {
                    if let Some(policy) = value.get("deployment_branch_policy") {
                        if policy
                            .get("custom_branch_policies")
                            .and_then(Value::as_bool)
                            == Some(true)
                        {
                            parts.push("custom branch/tag policy".into());
                        } else if policy.get("protected_branches").and_then(Value::as_bool)
                            == Some(true)
                        {
                            parts.push("protected branches only".into());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if parts.is_empty() {
        "no protection rules".into()
    } else {
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_branch_rulesets() {
        let detail = serde_json::json!({
            "conditions": { "ref_name": { "include": ["refs/heads/main"], "exclude": [] } }
        });
        assert!(ruleset_matches_branch(&detail, "main", "main"));
        assert!(!ruleset_matches_branch(&detail, "feature", "main"));
    }

    #[test]
    fn summarizes_rules_and_checks() {
        let ruleset = serde_json::json!({
            "rules": [
                { "type": "deletion" },
                { "type": "non_fast_forward" },
                { "type": "pull_request", "parameters": { "required_approving_review_count": 1 } }
            ]
        });
        assert!(summarize_ruleset(&ruleset).contains("PR required (1 review)"));
        assert!(summarize_ruleset(&ruleset).contains("force-push blocked"));

        let checks = serde_json::json!({
            "total_count": 2,
            "check_runs": [
                { "name": "CI", "status": "completed", "conclusion": "success" },
                { "name": "Lint", "status": "completed", "conclusion": "failure" }
            ]
        });
        let summary = summarize_checks(&checks);
        assert!(summary.contains("1 success"));
        assert!(summary.contains("failing: Lint"));
    }

    #[test]
    fn summarizes_environment() {
        let env = serde_json::json!({
            "protection_rules": [
                { "type": "wait_timer", "wait_timer": 5 },
                { "type": "branch_policy" }
            ],
            "deployment_branch_policy": { "custom_branch_policies": true }
        });
        let summary = summarize_environment(&env);
        assert!(summary.contains("wait 5m"));
        assert!(summary.contains("custom branch/tag policy"));
    }
}
