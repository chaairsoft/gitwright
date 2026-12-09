//! GitHub pull requests: list, details, create and merge.
use serde::{Deserialize, Serialize};

/// GitHub returns at most 100 items per page. These caps keep a huge pull
/// request from filling memory or spending the whole hourly quota.
const MAX_LIST_PAGES: usize = 10;
const MAX_FILE_PAGES: usize = 30;

use super::client;
use super::error::GitHubError;
use super::models::{
    CheckInfo, GitHubHost, GitHubRepo, MergeStrategy, NewPullRequest, PullRequest,
    PullRequestCommit, PullRequestDetails, PullRequestFile, PullRequestLink, ReviewInfo,
};

#[derive(Deserialize)]
struct RawUser {
    #[serde(default)]
    login: String,
}

#[derive(Deserialize)]
struct RawRef {
    #[serde(rename = "ref", default)]
    name: String,
    #[serde(default)]
    sha: String,
}

#[derive(Deserialize)]
struct RawPr {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    updated_at: String,
    user: Option<RawUser>,
    head: Option<RawRef>,
    base: Option<RawRef>,
    #[serde(default)]
    merged_at: Option<String>,
    #[serde(default)]
    mergeable_state: Option<String>,
}

#[derive(Deserialize)]
struct RawPullRequestDetails {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    additions: u64,
    #[serde(default)]
    deletions: u64,
    #[serde(default)]
    changed_files: u64,
    #[serde(default)]
    merged_at: Option<String>,
    #[serde(default)]
    mergeable: Option<bool>,
    #[serde(default)]
    mergeable_state: Option<String>,
    user: Option<RawUser>,
    head: Option<RawRef>,
    base: Option<RawRef>,
}

#[derive(Deserialize)]
struct RawReview {
    #[serde(default)]
    state: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    submitted_at: Option<String>,
    user: Option<RawUser>,
}

#[derive(Deserialize)]
struct RawCommit {
    #[serde(default)]
    sha: String,
    commit: Option<RawCommitMessage>,
    author: Option<RawUser>,
}

#[derive(Deserialize)]
struct RawCommitMessage {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct RawFile {
    #[serde(default)]
    filename: String,
    #[serde(default)]
    additions: u64,
    #[serde(default)]
    deletions: u64,
}

#[derive(Deserialize)]
struct RawCheckRuns {
    #[serde(default)]
    check_runs: Vec<RawCheckRun>,
}

#[derive(Deserialize)]
struct RawCheckRun {
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
}

#[derive(Deserialize)]
struct RawStatuses {
    #[serde(default)]
    statuses: Vec<RawStatus>,
}

#[derive(Deserialize)]
struct RawStatus {
    #[serde(default)]
    context: String,
    #[serde(default)]
    state: String,
}

#[derive(Deserialize)]
struct RawCreatedPr {
    #[serde(default)]
    html_url: String,
    number: u64,
}

#[derive(Serialize)]
struct NewPr<'a> {
    title: &'a str,
    body: &'a str,
    head: &'a str,
    base: &'a str,
    draft: bool,
}

#[derive(Serialize)]
struct MergeBody {
    merge_method: &'static str,
}

fn repo_base(host: &GitHubHost, repo: &GitHubRepo) -> String {
    format!("{}/repos/{}", host.api_base, repo.path())
}

fn upper(value: &str) -> String {
    value.to_ascii_uppercase()
}

fn normalize_mergeable(value: &str) -> String {
    let upper = upper(value);
    if upper == "DIRTY" || upper.contains("CONFLICT") {
        "CONFLICTING".to_string()
    } else {
        upper
    }
}

fn mergeable_state(raw: &RawPullRequestDetails) -> Option<String> {
    if let Some(state) = raw
        .mergeable_state
        .as_deref()
        .filter(|state| !state.is_empty())
    {
        return Some(normalize_mergeable(state));
    }
    raw.mergeable.map(|ok| {
        if ok {
            "MERGEABLE".to_string()
        } else {
            "CONFLICTING".to_string()
        }
    })
}

/// Pull requests for the repository. GitHub's `closed` state includes merged
/// ones, so merged and closed are filtered locally.
pub async fn pull_requests(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    filter: &str,
) -> Result<Vec<PullRequest>, GitHubError> {
    let base = repo_base(host, repo);
    let state = match filter {
        "open" => "open",
        "merged" | "closed" => "closed",
        _ => "all",
    };
    let client = client::client()?;
    let raw: Vec<RawPr> = client::get_json_all(
        &client,
        format!("{base}/pulls?state={state}&per_page=100"),
        token,
        &host.api_base,
        MAX_LIST_PAGES,
    )
    .await?;

    Ok(raw
        .into_iter()
        .filter(|pr| match filter {
            "merged" => pr.merged_at.is_some(),
            "closed" => pr.merged_at.is_none() && pr.state == "closed",
            _ => true,
        })
        .map(|pr| PullRequest {
            number: pr.number,
            title: pr.title,
            state: if pr.merged_at.is_some() {
                "MERGED".into()
            } else {
                upper(&pr.state)
            },
            draft: pr.draft,
            head: pr.head.map(|r| r.name).unwrap_or_default(),
            base: pr.base.map(|r| r.name).unwrap_or_default(),
            url: pr.html_url,
            author: pr.user.map(|u| u.login).unwrap_or_default(),
            updated_at: pr.updated_at,
            review: None,
            mergeable: pr
                .mergeable_state
                .as_deref()
                .filter(|state| !state.is_empty())
                .map(normalize_mergeable),
        })
        .collect())
}

pub async fn pull_request_details(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
) -> Result<PullRequestDetails, GitHubError> {
    let base = repo_base(host, repo);
    let client = client::client()?;
    let url = format!("{base}/pulls/{number}");
    let raw: RawPullRequestDetails = client::get_json(&client, url.clone(), token).await?;
    let sha = raw
        .head
        .as_ref()
        .map(|head| head.sha.clone())
        .unwrap_or_default();

    let reviews: Vec<ReviewInfo> = match client::get_json_all::<RawReview>(
        &client,
        format!("{url}/reviews?per_page=100"),
        token,
        &host.api_base,
        MAX_LIST_PAGES,
    )
    .await
    {
        Ok(items) => items
            .into_iter()
            .map(|review| ReviewInfo {
                author: review.user.map(|u| u.login).unwrap_or_default(),
                state: upper(&review.state),
                body: review.body.unwrap_or_default(),
                submitted_at: review.submitted_at.unwrap_or_default(),
            })
            .collect(),
        Err(_) => Vec::new(),
    };

    let commits: Vec<PullRequestCommit> = match client::get_json_all::<RawCommit>(
        &client,
        format!("{url}/commits?per_page=100"),
        token,
        &host.api_base,
        MAX_LIST_PAGES,
    )
    .await
    {
        Ok(items) => items
            .into_iter()
            .map(|commit| {
                let message = commit.commit.map(|c| c.message).unwrap_or_default();
                PullRequestCommit {
                    short_oid: commit.sha.chars().take(7).collect(),
                    oid: commit.sha,
                    headline: message.lines().next().unwrap_or("").to_string(),
                    author: commit.author.map(|u| u.login).unwrap_or_default(),
                }
            })
            .collect(),
        Err(_) => Vec::new(),
    };

    let files: Vec<PullRequestFile> = match client::get_json_all::<RawFile>(
        &client,
        format!("{url}/files?per_page=100"),
        token,
        &host.api_base,
        MAX_FILE_PAGES,
    )
    .await
    {
        Ok(items) => items
            .into_iter()
            .map(|file| PullRequestFile {
                path: file.filename,
                additions: file.additions,
                deletions: file.deletions,
            })
            .collect(),
        Err(_) => Vec::new(),
    };

    let mut checks: Vec<CheckInfo> = Vec::new();
    if !sha.is_empty() {
        if let Ok(runs) = client::get_json::<RawCheckRuns>(
            &client,
            format!("{base}/commits/{sha}/check-runs?per_page=100"),
            token,
        )
        .await
        {
            checks.extend(runs.check_runs.into_iter().filter_map(|run| {
                if run.name.is_empty() {
                    return None;
                }
                let state = run
                    .conclusion
                    .filter(|value| !value.is_empty())
                    .unwrap_or(run.status);
                Some(CheckInfo {
                    name: run.name,
                    state: upper(&state),
                })
            }));
        }
        if let Ok(statuses) =
            client::get_json::<RawStatuses>(&client, format!("{base}/commits/{sha}/status"), token)
                .await
        {
            checks.extend(
                statuses
                    .statuses
                    .into_iter()
                    .filter(|status| !status.context.is_empty())
                    .map(|status| CheckInfo {
                        name: status.context,
                        state: upper(&status.state),
                    }),
            );
        }
    }

    let review = reviews
        .iter()
        .rev()
        .find(|review| review.state != "COMMENTED")
        .map(|review| review.state.clone());
    let mergeable = mergeable_state(&raw);

    Ok(PullRequestDetails {
        number: raw.number,
        title: raw.title,
        body: raw.body.unwrap_or_default(),
        state: if raw.merged_at.is_some() {
            "MERGED".into()
        } else {
            upper(&raw.state)
        },
        draft: raw.draft,
        head: raw.head.map(|r| r.name).unwrap_or_default(),
        base: raw.base.map(|r| r.name).unwrap_or_default(),
        url: raw.html_url,
        author: raw.user.map(|u| u.login).unwrap_or_default(),
        created_at: raw.created_at,
        updated_at: raw.updated_at,
        additions: raw.additions,
        deletions: raw.deletions,
        changed_files: raw.changed_files,
        review,
        mergeable,
        checks,
        reviews,
        commits,
        files,
    })
}

pub async fn create_pull_request(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    spec: NewPullRequest,
) -> Result<PullRequestLink, GitHubError> {
    let base = repo_base(host, repo);
    let body = NewPr {
        title: spec.title.trim(),
        body: spec.body.trim(),
        head: spec.head.trim(),
        base: spec.base.trim(),
        draft: spec.draft,
    };
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::POST,
        format!("{base}/pulls"),
        token,
    )
    .json(&body)
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let created: RawCreatedPr = response.json().await.map_err(|error| {
        GitHubError::Message(format!("could not read the pull request: {error}"))
    })?;

    Ok(PullRequestLink {
        url: created.html_url,
        number: Some(created.number),
    })
}

pub async fn merge_pull_request(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), GitHubError> {
    let base = repo_base(host, repo);
    let merge_method = match strategy {
        MergeStrategy::Squash => "squash",
        MergeStrategy::Merge => "merge",
        MergeStrategy::Rebase => "rebase",
    };
    let client = client::client()?;
    let url = format!("{base}/pulls/{number}");
    let head = if delete_branch {
        client::get_json::<RawPullRequestDetails>(&client, url.clone(), token)
            .await
            .ok()
            .and_then(|pr| pr.head.map(|head| head.name))
    } else {
        None
    };

    let response = client::request(&client, reqwest::Method::PUT, format!("{url}/merge"), token)
        .json(&MergeBody { merge_method })
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;

    if let Some(head) = head.filter(|head| !head.is_empty()) {
        let encoded = urlencoding::encode(&format!("heads/{head}")).into_owned();
        let response = client::request(
            &client,
            reqwest::Method::DELETE,
            format!("{base}/git/refs/{encoded}"),
            token,
        )
        .send()
        .await;
        let _ = response;
    }
    Ok(())
}

#[derive(Deserialize)]
struct RawNodeId {
    #[serde(default)]
    node_id: String,
}

async fn node_id(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
) -> Result<String, GitHubError> {
    let client = client::client()?;
    let found: RawNodeId = client::get_json(
        &client,
        format!("{}/pulls/{number}", repo_base(host, repo)),
        token,
    )
    .await?;
    if found.node_id.is_empty() {
        return Err(GitHubError::Message(
            "GitHub did not return the pull request node id".into(),
        ));
    }
    Ok(found.node_id)
}

/// Submit an approving, requesting-changes or comment review.
pub async fn review(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
    verdict: &str,
    body: &str,
) -> Result<(), GitHubError> {
    let event = match verdict {
        "approve" => "APPROVE",
        "requestChanges" => "REQUEST_CHANGES",
        _ => "COMMENT",
    };
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::POST,
        format!("{}/pulls/{number}/reviews", repo_base(host, repo)),
        token,
    )
    .json(&serde_json::json!({ "body": body, "event": event }))
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;
    Ok(())
}

/// Edit the title and/or body. `None` leaves a field untouched.
pub async fn edit(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
    title: Option<String>,
    body: Option<String>,
) -> Result<(), GitHubError> {
    let mut payload = serde_json::Map::new();
    if let Some(title) = title.filter(|title| !title.trim().is_empty()) {
        payload.insert("title".into(), serde_json::Value::String(title));
    }
    if let Some(body) = body {
        payload.insert("body".into(), serde_json::Value::String(body));
    }
    if payload.is_empty() {
        return Ok(());
    }

    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::PATCH,
        format!("{}/pulls/{number}", repo_base(host, repo)),
        token,
    )
    .json(&serde_json::Value::Object(payload))
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;
    Ok(())
}

/// Close or reopen a pull request.
pub async fn set_state(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
    action: &str,
) -> Result<(), GitHubError> {
    let state = match action {
        "close" => "closed",
        "reopen" => "open",
        _ => return Err(GitHubError::Message("invalid pull request action".into())),
    };
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::PATCH,
        format!("{}/pulls/{number}", repo_base(host, repo)),
        token,
    )
    .json(&serde_json::json!({ "state": state }))
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;
    Ok(())
}

/// Mark a pull request ready for review, or convert it back to draft.
pub async fn set_draft(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
    draft: bool,
) -> Result<(), GitHubError> {
    let graphql = host
        .graphql_base
        .as_deref()
        .ok_or(GitHubError::Unsupported)?;
    let id = node_id(host, token, repo, number).await?;
    let query = if draft {
        "mutation($id: ID!) { convertPullRequestToDraft(input: {pullRequestId: $id}) { pullRequest { isDraft } } }"
    } else {
        "mutation($id: ID!) { markPullRequestReadyForReview(input: {pullRequestId: $id}) { pullRequest { isDraft } } }"
    };
    client::graphql(graphql, token, query, serde_json::json!({ "id": id })).await?;
    Ok(())
}

/// Enable or disable auto-merge. GitHub has no delete-branch option here.
pub async fn set_auto_merge(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    number: u64,
    strategy: MergeStrategy,
    enabled: bool,
) -> Result<(), GitHubError> {
    let graphql = host
        .graphql_base
        .as_deref()
        .ok_or(GitHubError::Unsupported)?;
    let id = node_id(host, token, repo, number).await?;
    let (query, variables) = if enabled {
        let method = match strategy {
            MergeStrategy::Squash => "SQUASH",
            MergeStrategy::Merge => "MERGE",
            MergeStrategy::Rebase => "REBASE",
        };
        (
            "mutation($id: ID!, $method: PullRequestMergeMethod!) { enablePullRequestAutoMerge(input: {pullRequestId: $id, mergeMethod: $method}) { pullRequest { autoMergeRequest { enabledAt } } } }",
            serde_json::json!({ "id": id, "method": method }),
        )
    } else {
        (
            "mutation($id: ID!) { disablePullRequestAutoMerge(input: {pullRequestId: $id}) { pullRequest { autoMergeRequest { enabledAt } } } }",
            serde_json::json!({ "id": id }),
        )
    };
    client::graphql(graphql, token, query, variables).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    fn serve(status: u16, body: &'static str) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, receiver) = channel();

        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut request = Vec::new();
            let mut buffer = [0u8; 2048];
            let header_end = loop {
                let read = stream.read(&mut buffer).unwrap_or(0);
                if read == 0 {
                    return;
                }
                request.extend_from_slice(&buffer[..read]);
                if let Some(index) = request.windows(4).position(|window| window == b"\r\n\r\n") {
                    break index + 4;
                }
            };
            let headers = String::from_utf8_lossy(&request[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    if key.eq_ignore_ascii_case("content-length") {
                        value.trim().parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            while request.len() < header_end + length {
                let read = stream.read(&mut buffer).unwrap_or(0);
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
            }
            let _ = sender.send(String::from_utf8_lossy(&request).to_string());

            let reason = if status == 201 { "Created" } else { "OK" };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        });

        (format!("http://127.0.0.1:{port}"), receiver)
    }

    fn host(base: String) -> GitHubHost {
        GitHubHost {
            host: "github.com".into(),
            web_base: "https://github.com".into(),
            api_base: base,
            graphql_base: None,
        }
    }

    fn repo() -> GitHubRepo {
        GitHubRepo {
            owner: "me".into(),
            name: "repo".into(),
        }
    }

    fn new_pr() -> NewPullRequest {
        NewPullRequest {
            title: "feat: x".into(),
            body: "body".into(),
            base: "main".into(),
            head: "feat/x".into(),
            draft: true,
        }
    }

    #[tokio::test]
    async fn lists_pull_requests() {
        let body = r#"[{"number":7,"title":"feat: x","state":"open","draft":true,"html_url":"https://example.test/me/repo/pull/7","updated_at":"2026-01-01T00:00:00Z","user":{"login":"octocat"},"head":{"ref":"feat/x","sha":"abc"},"base":{"ref":"main"},"merged_at":null,"mergeable_state":"clean"}]"#;
        let (base, request) = serve(200, body);

        let pulls = pull_requests(&host(base), "ghp_test", &repo(), "open")
            .await
            .unwrap();

        assert_eq!(pulls.len(), 1);
        assert_eq!(pulls[0].number, 7);
        assert_eq!(pulls[0].state, "OPEN");
        assert!(pulls[0].draft);
        assert_eq!(pulls[0].mergeable.as_deref(), Some("CLEAN"));
        let request = request.recv().unwrap();
        assert!(request.starts_with("GET /repos/me/repo/pulls?state=open"));
    }

    #[tokio::test]
    async fn creates_a_pull_request() {
        let body = r#"{"html_url":"https://example.test/me/repo/pull/7","number":7}"#;
        let (base, request) = serve(201, body);

        let created = create_pull_request(&host(base), "ghp_test", &repo(), new_pr())
            .await
            .unwrap();

        assert_eq!(created.number, Some(7));
        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /repos/me/repo/pulls"));
        assert!(request.contains("\"head\":\"feat/x\""));
        assert!(request.contains("\"draft\":true"));
    }

    #[tokio::test]
    async fn submits_a_review() {
        let (base, request) = serve(200, "{}");

        review(
            &host(base),
            "ghp_test",
            &repo(),
            7,
            "requestChanges",
            "please fix",
        )
        .await
        .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /repos/me/repo/pulls/7/reviews"));
        assert!(request.contains("\"event\":\"REQUEST_CHANGES\""));
        assert!(request.contains("please fix"));
    }

    #[tokio::test]
    async fn edits_a_pull_request() {
        let (base, request) = serve(200, "{}");

        edit(
            &host(base),
            "ghp_test",
            &repo(),
            7,
            Some("new title".into()),
            Some("new body".into()),
        )
        .await
        .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("PATCH /repos/me/repo/pulls/7"));
        assert!(request.contains("\"title\":\"new title\""));
        assert!(request.contains("\"body\":\"new body\""));
    }

    #[tokio::test]
    async fn closes_a_pull_request() {
        let (base, request) = serve(200, "{}");

        set_state(&host(base), "ghp_test", &repo(), 7, "close")
            .await
            .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("PATCH /repos/me/repo/pulls/7"));
        assert!(request.contains("\"state\":\"closed\""));
    }

    #[tokio::test]
    async fn merges_a_pull_request() {
        let (base, request) = serve(200, "{}");

        merge_pull_request(
            &host(base),
            "ghp_test",
            &repo(),
            7,
            MergeStrategy::Squash,
            false,
        )
        .await
        .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("PUT /repos/me/repo/pulls/7/merge"));
        assert!(request.contains("\"merge_method\":\"squash\""));
    }
}
