//! GitHub operations through the `gh` CLI.
//!
//! Why gh and not a raw REST client: gh already handles OAuth, scopes, SSO and
//! GitHub Enterprise, and it stores tokens in the OS keychain. We still never
//! build a shell string: every call is an argv array, free-text values use the
//! `--flag=value` form so a value starting with `-` can never be read as a flag,
//! and branch/tag names are validated by git itself before use.
use serde::{Deserialize, Serialize};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

use crate::git;

const GH_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GhStatus {
    pub installed: bool,
    pub authenticated: bool,
    pub version: Option<String>,
    pub account: Option<String>,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrSpec {
    pub title: String,
    pub body: String,
    pub base: String,
    pub head: String,
    #[serde(default)]
    pub draft: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrRef {
    pub url: String,
    pub number: Option<u64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub head: String,
    pub base: String,
    pub url: String,
    pub author: String,
    pub updated_at: String,
    pub review: Option<String>,
    pub mergeable: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub enum MergeStrategy {
    Squash,
    Merge,
    Rebase,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseSpec {
    pub tag: String,
    pub title: String,
    pub notes: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub target: Option<String>,
}

/// Runs gh without a shell. `args[0]` is the subcommand.
async fn run_gh(repo: &str, args: &[String]) -> Result<String, String> {
    let mut cmd = Command::new("gh");
    cmd.current_dir(repo)
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = match tokio::time::timeout(GH_TIMEOUT, cmd.output()).await {
        Err(_) => return Err("gh timed out after 180s".into()),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err("The GitHub CLI (`gh`) is not installed or not on PATH.".into())
        }
        Ok(Err(e)) => return Err(format!("could not run gh: {e}")),
        Ok(Ok(o)) => o,
    };

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(if detail.is_empty() {
            format!("gh {} failed", args.join(" "))
        } else {
            detail.to_string()
        });
    }

    Ok(stdout)
}

pub async fn status(repo: &str) -> GhStatus {
    let version = match run_gh(repo, &["--version".into()]).await {
        Ok(out) => out.lines().next().map(|s| s.trim().to_string()),
        Err(e) => {
            return GhStatus {
                installed: false,
                authenticated: false,
                version: None,
                account: None,
                message: e,
            }
        }
    };

    // `gh auth status` exits non-zero when not authenticated. It prints to stderr,
    // so success/failure is the reliable signal; the account name is a best effort.
    let auth = Command::new("gh")
        .current_dir(repo)
        .args(["auth", "status"])
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .await;

    match auth {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stderr).to_string();
            let account = text
                .split("account ")
                .nth(1)
                .and_then(|rest| rest.split_whitespace().next())
                .map(|s| s.trim_matches(|c: char| c == '(' || c == ')').to_string());
            GhStatus {
                installed: true,
                authenticated: true,
                version,
                account,
                message: "gh is ready.".into(),
            }
        }
        Ok(_) => GhStatus {
            installed: true,
            authenticated: false,
            version,
            account: None,
            message: "gh is installed but not authenticated. Run `gh auth login`.".into(),
        },
        Err(e) => GhStatus {
            installed: true,
            authenticated: false,
            version,
            account: None,
            message: format!("could not check gh auth: {e}"),
        },
    }
}

fn flag(name: &str, value: &str) -> String {
    // `--flag=value` keeps a value that starts with '-' from being parsed as a flag.
    format!("--{name}={value}")
}

pub fn pr_create_args(spec: &PrSpec) -> Vec<String> {
    let mut args = vec![
        "pr".into(),
        "create".into(),
        flag("title", &spec.title),
        flag("body", &spec.body),
        flag("base", &spec.base),
        flag("head", &spec.head),
    ];
    if spec.draft {
        args.push("--draft".into());
    }
    args
}

pub fn pr_list_args(state: &str) -> Vec<String> {
    let state = match state {
        "all" | "merged" | "closed" | "open" => state,
        _ => "open",
    };
    vec![
        "pr".into(),
        "list".into(),
        "--state".into(),
        state.into(),
        "--limit".into(),
        "40".into(),
        "--json".into(),
        "number,title,state,isDraft,headRefName,baseRefName,url,author,updatedAt,reviewDecision,mergeable"
            .into(),
    ]
}

pub fn pr_merge_args(number: u64, strategy: MergeStrategy, delete_branch: bool) -> Vec<String> {
    let mut args = vec!["pr".into(), "merge".into(), number.to_string()];
    match strategy {
        MergeStrategy::Squash => args.push("--squash".into()),
        MergeStrategy::Merge => args.push("--merge".into()),
        MergeStrategy::Rebase => args.push("--rebase".into()),
    }
    if delete_branch {
        args.push("--delete-branch".into());
    }
    args
}

pub fn release_create_args(spec: &ReleaseSpec) -> Vec<String> {
    let mut args = vec![
        "release".into(),
        "create".into(),
        spec.tag.clone(),
        flag("title", &spec.title),
        flag("notes", &spec.notes),
    ];
    if spec.draft {
        args.push("--draft".into());
    }
    if spec.prerelease {
        args.push("--prerelease".into());
    }
    if let Some(target) = spec.target.as_ref().filter(|t| !t.trim().is_empty()) {
        args.push(flag("target", target));
    }
    args
}

async fn validate_pr_spec(spec: &PrSpec) -> Result<(), String> {
    if spec.title.trim().is_empty() {
        return Err("the pull request title is empty".into());
    }
    if spec.title.chars().count() > 200 {
        return Err("the pull request title is too long".into());
    }
    if spec.body.chars().count() > 20_000 {
        return Err("the pull request description is too long".into());
    }
    git::validate_branch_name(&spec.base)
        .await
        .map_err(|_| format!("invalid base branch: {}", spec.base))?;
    git::validate_branch_name(&spec.head)
        .await
        .map_err(|_| format!("invalid head branch: {}", spec.head))?;
    if spec.base == spec.head {
        return Err("base and head must be different branches".into());
    }
    Ok(())
}

pub async fn create_pr(repo: &str, spec: PrSpec) -> Result<PrRef, String> {
    validate_pr_spec(&spec).await?;
    let out = run_gh(repo, &pr_create_args(&spec)).await?;
    let url = out
        .lines()
        .rev()
        .find(|l| l.trim().starts_with("http"))
        .map(|l| l.trim().to_string())
        .ok_or("gh did not return a pull request URL")?;
    let number = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .and_then(|n| n.parse::<u64>().ok());
    Ok(PrRef { url, number })
}

#[derive(Deserialize)]
struct RawAuthor {
    #[serde(default)]
    login: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPr {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    is_draft: bool,
    #[serde(default)]
    head_ref_name: String,
    #[serde(default)]
    base_ref_name: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    author: Option<RawAuthor>,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    review_decision: Option<String>,
    #[serde(default)]
    mergeable: Option<String>,
}

pub async fn list_prs(repo: &str, state: &str) -> Result<Vec<PullRequest>, String> {
    let out = run_gh(repo, &pr_list_args(state)).await?;
    let raw: Vec<RawPr> =
        serde_json::from_str(&out).map_err(|e| format!("could not parse gh output: {e}"))?;
    Ok(raw
        .into_iter()
        .map(|p| PullRequest {
            number: p.number,
            title: p.title,
            state: p.state,
            draft: p.is_draft,
            head: p.head_ref_name,
            base: p.base_ref_name,
            url: p.url,
            author: p.author.map(|a| a.login).unwrap_or_default(),
            updated_at: p.updated_at,
            review: p.review_decision.filter(|s| !s.is_empty()),
            mergeable: p.mergeable.filter(|s| !s.is_empty()),
        })
        .collect())
}

pub async fn merge_pr(
    repo: &str,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), String> {
    if number == 0 {
        return Err("invalid pull request number".into());
    }
    run_gh(repo, &pr_merge_args(number, strategy, delete_branch)).await?;
    Ok(())
}

pub async fn create_release(repo: &str, spec: ReleaseSpec) -> Result<PrRef, String> {
    let tag = spec.tag.trim().to_string();
    if tag.is_empty() {
        return Err("the release tag is empty".into());
    }
    // A tag must satisfy git's ref rules; this also blocks option-looking input.
    if git::validate_tag_name(&tag).await.is_err() {
        return Err(format!("invalid tag name: {tag}"));
    }
    if spec.title.chars().count() > 200 || spec.notes.chars().count() > 60_000 {
        return Err("the release title or notes are too long".into());
    }
    let mut spec = spec;
    spec.tag = tag;
    let out = run_gh(repo, &release_create_args(&spec)).await?;
    let url = out
        .lines()
        .rev()
        .find(|l| l.trim().starts_with("http"))
        .map(|l| l.trim().to_string())
        .unwrap_or_default();
    Ok(PrRef { url, number: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> PrSpec {
        PrSpec {
            title: "feat: add login".into(),
            body: "- adds a form".into(),
            base: "main".into(),
            head: "feat/login".into(),
            draft: false,
        }
    }

    #[test]
    fn create_args_use_equals_form_for_free_text() {
        let args = pr_create_args(&spec());
        assert!(args.contains(&"--title=feat: add login".to_string()));
        assert!(args.contains(&"--base=main".to_string()));
        assert!(!args.contains(&"--draft".to_string()));
    }

    #[test]
    fn option_like_titles_cannot_become_flags() {
        let mut s = spec();
        s.title = "--draft".into();
        let args = pr_create_args(&s);
        assert!(args.contains(&"--title=--draft".to_string()));
        // The only --draft is absent because draft=false.
        assert_eq!(args.iter().filter(|a| *a == "--draft").count(), 0);
    }

    #[test]
    fn merge_strategy_maps_to_one_flag() {
        let args = pr_merge_args(7, MergeStrategy::Squash, true);
        assert_eq!(args[0], "pr");
        assert_eq!(args[2], "7");
        assert!(args.contains(&"--squash".to_string()));
        assert!(!args.contains(&"--rebase".to_string()));
        assert!(args.contains(&"--delete-branch".to_string()));
    }

    #[test]
    fn list_state_is_allowlisted() {
        let args = pr_list_args("../../evil");
        let idx = args.iter().position(|a| a == "--state").unwrap();
        assert_eq!(args[idx + 1], "open");
    }

    #[test]
    fn release_args_include_flags() {
        let args = release_create_args(&ReleaseSpec {
            tag: "v1.2.0".into(),
            title: "v1.2.0".into(),
            notes: "notes".into(),
            draft: false,
            prerelease: true,
            target: Some("main".into()),
        });
        assert_eq!(args[2], "v1.2.0");
        assert!(args.contains(&"--prerelease".to_string()));
        assert!(args.contains(&"--target=main".to_string()));
    }

    #[test]
    fn parses_gh_pr_list_json() {
        let json = r#"[{
            "number": 12,
            "title": "feat: login",
            "state": "OPEN",
            "isDraft": false,
            "headRefName": "feat/login",
            "baseRefName": "main",
            "url": "https://github.com/acme/repo/pull/12",
            "author": {"login": "layla"},
            "updatedAt": "2026-01-01T00:00:00Z",
            "reviewDecision": "APPROVED",
            "mergeable": "MERGEABLE"
        }]"#;
        let raw: Vec<RawPr> = serde_json::from_str(json).unwrap();
        assert_eq!(raw.len(), 1);
        assert_eq!(raw[0].head_ref_name, "feat/login");
        assert!(raw[0].is_draft == false);
        assert_eq!(raw[0].author.as_ref().unwrap().login, "layla");
    }
}
