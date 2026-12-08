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

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishSpec {
    pub name: String,
    /// Empty means the authenticated account.
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub private: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishResult {
    pub url: String,
    pub state: git::RepoState,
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

fn repo_name_error(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 100 {
        return Some("Repository names must be 1-100 characters.".into());
    }
    if name.starts_with('.') || name.starts_with('-') || name.ends_with('.') {
        return Some("A repository name cannot start with '.' or '-' or end with '.'.".into());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Some("Use letters, numbers, '-', '_' and '.' only.".into());
    }
    None
}

fn owner_error(owner: &str) -> Option<String> {
    if owner.is_empty() || owner.len() > 39 {
        return Some("Owner names must be 1-39 characters.".into());
    }
    if !owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Some("Owner names use letters, numbers and '-' only.".into());
    }
    if owner.starts_with('-') || owner.ends_with('-') {
        return Some("An owner name cannot start or end with '-'.".into());
    }
    None
}

/// Creates a GitHub repository from an existing local one and pushes the
/// current branch. Refuses before touching the network when the repository is
/// not ready, so a failed attempt cannot leave a half-linked remote behind.
pub async fn publish(repo: &str, spec: PublishSpec) -> Result<PublishResult, String> {
    let name = spec.name.trim().to_string();
    if let Some(error) = repo_name_error(&name) {
        return Err(error);
    }
    let description = spec.description.trim();
    if description.chars().count() > 350 {
        return Err("Keep the description under 350 characters.".into());
    }

    let before = git::state(repo).await.map_err(|e| e.to_string())?;
    if before.summary.detached {
        return Err("Check out a branch before publishing.".into());
    }
    if !before.summary.has_commits {
        return Err("Commit something before publishing: GitHub needs at least one commit.".into());
    }
    if before
        .summary
        .remotes
        .iter()
        .any(|remote| remote == "origin")
    {
        return Err(
            "This repository already has an `origin` remote. Use Push, or remove it in Repo → Remotes first."
                .into(),
        );
    }

    let login = run_gh(
        repo,
        &["api".into(), "user".into(), "--jq".into(), ".login".into()],
    )
    .await?
    .trim()
    .to_string();
    let owner = {
        let requested = spec.owner.trim();
        if requested.is_empty() {
            login.clone()
        } else {
            requested.to_string()
        }
    };
    if let Some(error) = owner_error(&owner) {
        return Err(error);
    }

    let target = if owner == login {
        name.clone()
    } else {
        format!("{owner}/{name}")
    };

    let mut args: Vec<String> = vec![
        "repo".into(),
        "create".into(),
        target.clone(),
        if spec.private {
            "--private".into()
        } else {
            "--public".into()
        },
        "--source=.".into(),
        "--remote=origin".into(),
    ];
    if !description.is_empty() {
        args.push(format!("--description={description}"));
    }
    run_gh(repo, &args).await?;

    // Push through git rather than `gh --push`: it keeps the existing timeout
    // and cancellation path, and a failed push leaves a retryable repository
    // with origin configured instead of a half-finished gh run.
    git::push(repo, "origin", &before.summary.branch, true)
        .await
        .map_err(|e| e.to_string())?;

    let url = run_gh(
        repo,
        &[
            "repo".into(),
            "view".into(),
            target,
            "--json".into(),
            "url".into(),
            "--jq".into(),
            ".url".into(),
        ],
    )
    .await
    .map(|out| out.trim().to_string())
    .unwrap_or_else(|_| format!("https://github.com/{owner}/{name}"));

    let state = git::state(repo).await.map_err(|e| e.to_string())?;
    Ok(PublishResult { url, state })
}

/// Accounts the user can publish under: themselves, then their organizations.
pub async fn owners(repo: &str) -> Result<Vec<String>, String> {
    let login = run_gh(
        repo,
        &["api".into(), "user".into(), "--jq".into(), ".login".into()],
    )
    .await?
    .trim()
    .to_string();

    let mut owners = vec![login];
    if let Ok(out) = run_gh(
        repo,
        &[
            "api".into(),
            "user/orgs".into(),
            "--jq".into(),
            ".[].login".into(),
        ],
    )
    .await
    {
        for line in out.lines() {
            let name = line.trim();
            if !name.is_empty() && !owners.iter().any(|owner| owner == name) {
                owners.push(name.to_string());
            }
        }
    }
    Ok(owners)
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

// ---------------------------------------------------------------------------
// Pull request details, reviews and state changes
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CheckInfo {
    pub name: String,
    pub state: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReviewInfo {
    pub author: String,
    pub state: String,
    pub body: String,
    pub submitted_at: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrCommit {
    pub oid: String,
    pub short_oid: String,
    pub headline: String,
    pub author: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrFile {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrDetails {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: String,
    pub draft: bool,
    pub head: String,
    pub base: String,
    pub url: String,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub review: Option<String>,
    pub mergeable: Option<String>,
    pub checks: Vec<CheckInfo>,
    pub reviews: Vec<ReviewInfo>,
    pub commits: Vec<PrCommit>,
    pub files: Vec<PrFile>,
}

fn s(v: &serde_json::Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn u(v: &serde_json::Value, key: &str) -> u64 {
    v.get(key)
        .and_then(|x| x.as_u64())
        .or_else(|| {
            v.get(key)
                .and_then(|x| x.as_str())
                .and_then(|x| x.parse().ok())
        })
        .unwrap_or(0)
}

pub fn normalize_check(value: &serde_json::Value) -> Option<CheckInfo> {
    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .or_else(|| value.get("context").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();
    if name.is_empty() {
        return None;
    }
    let state = value
        .get("conclusion")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty() && *s != "null")
        .or_else(|| value.get("state").and_then(|v| v.as_str()))
        .or_else(|| value.get("status").and_then(|v| v.as_str()))
        .unwrap_or("PENDING")
        .to_string();
    Some(CheckInfo { name, state })
}

pub fn parse_pr_details(json: &str) -> Result<PrDetails, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("could not parse gh output: {e}"))?;

    let checks = v
        .get("statusCheckRollup")
        .and_then(|c| c.as_array())
        .map(|arr| arr.iter().filter_map(normalize_check).collect())
        .unwrap_or_default();

    let reviews = v
        .get("reviews")
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .map(|r| ReviewInfo {
                    author: r
                        .pointer("/author/login")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    state: s(r, "state"),
                    body: s(r, "body"),
                    submitted_at: s(r, "submittedAt"),
                })
                .collect()
        })
        .unwrap_or_default();

    let commits = v
        .get("commits")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    let oid = s(c, "oid");
                    PrCommit {
                        short_oid: oid.chars().take(7).collect(),
                        oid,
                        headline: s(c, "messageHeadline"),
                        author: c
                            .pointer("/authors/0/login")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let files = v
        .get("files")
        .and_then(|f| f.as_array())
        .map(|arr| {
            arr.iter()
                .map(|f| PrFile {
                    path: s(f, "path"),
                    additions: u(f, "additions"),
                    deletions: u(f, "deletions"),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(PrDetails {
        number: u(&v, "number"),
        title: s(&v, "title"),
        body: s(&v, "body"),
        state: s(&v, "state"),
        draft: v.get("isDraft").and_then(|b| b.as_bool()).unwrap_or(false),
        head: s(&v, "headRefName"),
        base: s(&v, "baseRefName"),
        url: s(&v, "url"),
        author: v
            .pointer("/author/login")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        created_at: s(&v, "createdAt"),
        updated_at: s(&v, "updatedAt"),
        additions: u(&v, "additions"),
        deletions: u(&v, "deletions"),
        changed_files: u(&v, "changedFiles"),
        review: v
            .get("reviewDecision")
            .and_then(|x| x.as_str())
            .filter(|x| !x.is_empty())
            .map(|x| x.to_string()),
        mergeable: v
            .get("mergeable")
            .and_then(|x| x.as_str())
            .filter(|x| !x.is_empty())
            .map(|x| x.to_string()),
        checks,
        reviews,
        commits,
        files,
    })
}

pub async fn pr_details(repo: &str, number: u64) -> Result<PrDetails, String> {
    if number == 0 {
        return Err("invalid pull request number".into());
    }
    let args = vec![
        "pr".to_string(),
        "view".to_string(),
        number.to_string(),
        "--json".to_string(),
        "number,title,body,state,isDraft,headRefName,baseRefName,url,author,createdAt,updatedAt,additions,deletions,changedFiles,reviewDecision,mergeable,statusCheckRollup,reviews,commits,files"
            .to_string(),
    ];
    let out = run_gh(repo, &args).await?;
    parse_pr_details(&out)
}

pub fn pr_review_args(number: u64, verdict: &str, body: &str) -> Result<Vec<String>, String> {
    let flag = match verdict {
        "approve" => "--approve",
        "requestChanges" => "--request-changes",
        "comment" => "--comment",
        _ => return Err("invalid review verdict".into()),
    };
    if body.chars().count() > 10_000 {
        return Err("the review body is too long".into());
    }
    let mut args = vec![
        "pr".to_string(),
        "review".to_string(),
        number.to_string(),
        flag.to_string(),
    ];
    if !body.trim().is_empty() {
        args.push(flag_value("body", body));
    }
    Ok(args)
}

fn flag_value(name: &str, value: &str) -> String {
    format!("--{name}={value}")
}

pub async fn review_pr(repo: &str, number: u64, verdict: &str, body: &str) -> Result<(), String> {
    if number == 0 {
        return Err("invalid pull request number".into());
    }
    run_gh(repo, &pr_review_args(number, verdict, body)?).await?;
    Ok(())
}

pub fn pr_ready_args(number: u64, draft: bool) -> Vec<String> {
    let mut args = vec!["pr".to_string(), "ready".to_string(), number.to_string()];
    if draft {
        args.push("--undo".to_string());
    }
    args
}

pub async fn set_pr_draft(repo: &str, number: u64, draft: bool) -> Result<(), String> {
    if number == 0 {
        return Err("invalid pull request number".into());
    }
    run_gh(repo, &pr_ready_args(number, draft)).await?;
    Ok(())
}

pub async fn set_pr_state(repo: &str, number: u64, action: &str) -> Result<(), String> {
    if number == 0 {
        return Err("invalid pull request number".into());
    }
    if action != "close" && action != "reopen" {
        return Err("invalid pull request action".into());
    }
    run_gh(
        repo,
        &["pr".to_string(), action.to_string(), number.to_string()],
    )
    .await?;
    Ok(())
}

pub async fn edit_pr(
    repo: &str,
    number: u64,
    title: Option<String>,
    body: Option<String>,
) -> Result<(), String> {
    if number == 0 {
        return Err("invalid pull request number".into());
    }
    let mut args = vec!["pr".to_string(), "edit".to_string(), number.to_string()];
    if let Some(title) = title.filter(|t| !t.trim().is_empty()) {
        if title.chars().count() > 200 {
            return Err("the title is too long".into());
        }
        args.push(flag_value("title", &title));
    }
    if let Some(body) = body {
        if body.chars().count() > 20_000 {
            return Err("the description is too long".into());
        }
        args.push(flag_value("body", &body));
    }
    if args.len() == 3 {
        return Err("nothing to update".into());
    }
    run_gh(repo, &args).await?;
    Ok(())
}

pub fn pr_auto_merge_args(
    number: u64,
    strategy: MergeStrategy,
    enabled: bool,
    delete_branch: bool,
) -> Vec<String> {
    let mut args = vec!["pr".to_string(), "merge".to_string(), number.to_string()];
    if enabled {
        args.push("--auto".to_string());
        match strategy {
            MergeStrategy::Squash => args.push("--squash".to_string()),
            MergeStrategy::Merge => args.push("--merge".to_string()),
            MergeStrategy::Rebase => args.push("--rebase".to_string()),
        }
        if delete_branch {
            args.push("--delete-branch".to_string());
        }
    } else {
        args.push("--disable-auto".to_string());
    }
    args
}

pub async fn set_auto_merge(
    repo: &str,
    number: u64,
    strategy: MergeStrategy,
    enabled: bool,
    delete_branch: bool,
) -> Result<(), String> {
    if number == 0 {
        return Err("invalid pull request number".into());
    }
    run_gh(
        repo,
        &pr_auto_merge_args(number, strategy, enabled, delete_branch),
    )
    .await?;
    Ok(())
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
    fn normalizes_both_check_shapes() {
        let check_run = serde_json::json!({"__typename":"CheckRun","name":"build","status":"COMPLETED","conclusion":"SUCCESS"});
        let status =
            serde_json::json!({"__typename":"StatusContext","context":"ci/lint","state":"FAILURE"});
        assert_eq!(normalize_check(&check_run).unwrap().state, "SUCCESS");
        assert_eq!(normalize_check(&status).unwrap().name, "ci/lint");
        assert_eq!(normalize_check(&status).unwrap().state, "FAILURE");
    }

    #[test]
    fn parses_pr_details() {
        let json = r##"{
            "number": 42, "title": "feat: login", "body": "hello", "state": "OPEN",
            "isDraft": false, "headRefName": "feat/login", "baseRefName": "main",
            "url": "https://github.com/a/b/pull/42", "author": {"login": "layla"},
            "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-02T00:00:00Z",
            "additions": 10, "deletions": 2, "changedFiles": 3,
            "reviewDecision": "APPROVED", "mergeable": "MERGEABLE",
            "statusCheckRollup": [{"__typename":"CheckRun","name":"build","conclusion":"SUCCESS"}],
            "reviews": [{"author":{"login":"omar"},"state":"APPROVED","body":"lgtm","submittedAt":"2026-01-02T00:00:00Z"}],
            "commits": [{"oid":"abcdef1234567890","messageHeadline":"feat: login","authors":[{"login":"layla"}]}],
            "files": [{"path":"src/login.ts","additions":8,"deletions":1}]
        }"##;
        let d = parse_pr_details(json).unwrap();
        assert_eq!(d.number, 42);
        assert_eq!(d.checks.len(), 1);
        assert_eq!(d.reviews[0].author, "omar");
        assert_eq!(d.commits[0].short_oid, "abcdef1");
        assert_eq!(d.files[0].path, "src/login.ts");
    }

    #[test]
    fn publish_names_are_validated_before_any_network_call() {
        assert!(repo_name_error("my-repo").is_none());
        assert!(repo_name_error("My.Repo_2").is_none());
        assert!(repo_name_error("").is_some());
        assert!(repo_name_error("bad name").is_some());
        assert!(repo_name_error("-leading").is_some());
        assert!(repo_name_error("trailing.").is_some());

        assert!(owner_error("chaairsoft").is_none());
        assert!(owner_error("my-org").is_none());
        assert!(owner_error("").is_some());
        assert!(owner_error("bad_owner").is_some());
        assert!(owner_error("-org").is_some());
    }

    async fn sh(dir: &std::path::Path, args: &[&str]) {
        let out = tokio::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .await
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn publish_spec() -> PublishSpec {
        PublishSpec {
            name: "demo".into(),
            owner: String::new(),
            description: String::new(),
            private: true,
        }
    }

    #[tokio::test]
    async fn publish_refuses_unready_repositories_before_calling_gh() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        sh(dir.path(), &["init", "-q", "-b", "main"]).await;

        let err = publish(root, publish_spec()).await.unwrap_err();
        assert!(err.contains("Commit something"), "unexpected: {err}");

        sh(dir.path(), &["config", "user.name", "Test"]).await;
        sh(dir.path(), &["config", "user.email", "test@example.com"]).await;
        std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        sh(dir.path(), &["add", "."]).await;
        sh(dir.path(), &["commit", "-q", "-m", "feat: first"]).await;
        sh(
            dir.path(),
            &["remote", "add", "origin", "https://example.invalid/x.git"],
        )
        .await;

        let err = publish(root, publish_spec()).await.unwrap_err();
        assert!(err.contains("origin"), "unexpected: {err}");
    }

    #[test]
    fn review_verdict_is_allowlisted() {
        assert!(pr_review_args(1, "approve", "ok").is_ok());
        let err = pr_review_args(1, "merge", "ok").unwrap_err();
        assert!(err.contains("invalid review verdict"));
    }

    #[test]
    fn auto_merge_args_switch_mode() {
        let on = pr_auto_merge_args(5, MergeStrategy::Squash, true, true);
        assert!(on.contains(&"--auto".to_string()));
        assert!(on.contains(&"--squash".to_string()));
        assert!(on.contains(&"--delete-branch".to_string()));
        let keep = pr_auto_merge_args(5, MergeStrategy::Squash, true, false);
        assert!(!keep.contains(&"--delete-branch".to_string()));
        let off = pr_auto_merge_args(5, MergeStrategy::Squash, false, true);
        assert!(off.contains(&"--disable-auto".to_string()));
        assert!(!off.contains(&"--auto".to_string()));
        assert!(!off.contains(&"--delete-branch".to_string()));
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
        assert!(!raw[0].is_draft);
        assert_eq!(raw[0].author.as_ref().unwrap().login, "layla");
    }
}
