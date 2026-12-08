//! GitLab REST adapter. The account call comes first; merge requests follow.
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::error::ForgeError;
use super::http;
use super::model::{
    CheckInfo, ForgeAccount, ForgeKind, HostProfile, MergeStrategy, PrCommit, PrDetails, PrFile,
    PrRef, PrSpec, PullRequest, ReviewInfo,
};

fn api_base(profile: &HostProfile) -> Result<&str, ForgeError> {
    if profile.kind != ForgeKind::GitLab {
        return Err(ForgeError::Unsupported);
    }
    profile.api_base.as_deref().ok_or(ForgeError::Unsupported)
}

fn request(
    client: &reqwest::Client,
    method: reqwest::Method,
    url: String,
    token: &str,
) -> reqwest::RequestBuilder {
    client
        .request(method, url)
        .header("PRIVATE-TOKEN", token)
        .header("Accept", "application/json")
        .header("User-Agent", http::user_agent())
}

#[derive(Deserialize)]
struct GitLabUser {
    username: String,
    name: Option<String>,
    web_url: Option<String>,
    avatar_url: Option<String>,
}

/// Reads `/user`, validating the token and returning the account.
pub async fn viewer(profile: &HostProfile, token: &str) -> Result<ForgeAccount, ForgeError> {
    let base = api_base(profile)?;
    let client = http::client()?;
    let response = request(&client, reqwest::Method::GET, format!("{base}/user"), token)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    let user: GitLabUser = response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the account: {error}")))?;

    Ok(ForgeAccount {
        host: profile.host.clone(),
        kind: profile.kind,
        login: user.username,
        name: user.name,
        url: user.web_url,
        avatar_url: user.avatar_url,
    })
}

#[derive(Deserialize)]
struct RawUser {
    #[serde(default)]
    username: String,
}

#[derive(Deserialize)]
struct RawMr {
    iid: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    draft: Option<bool>,
    #[serde(default)]
    web_url: String,
    #[serde(default)]
    updated_at: String,
    author: Option<RawUser>,
    #[serde(default)]
    source_branch: String,
    #[serde(default)]
    target_branch: String,
    #[serde(default)]
    has_conflicts: bool,
    #[serde(default)]
    detailed_merge_status: Option<String>,
    #[serde(default)]
    merged_at: Option<String>,
}

#[derive(Deserialize)]
struct RawMrDetails {
    iid: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    draft: Option<bool>,
    #[serde(default)]
    web_url: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    author: Option<RawUser>,
    #[serde(default)]
    source_branch: String,
    #[serde(default)]
    target_branch: String,
    #[serde(default)]
    has_conflicts: bool,
    #[serde(default)]
    detailed_merge_status: Option<String>,
    #[serde(default)]
    merged_at: Option<String>,
}

#[derive(Deserialize)]
struct RawChange {
    #[serde(default)]
    new_path: String,
    #[serde(default)]
    diff: String,
}

#[derive(Deserialize)]
struct RawChanges {
    #[serde(default)]
    changes: Vec<RawChange>,
}

#[derive(Deserialize)]
struct RawCommit {
    #[serde(default)]
    id: String,
    #[serde(default)]
    short_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    author_name: String,
}

#[derive(Deserialize)]
struct RawApprovals {
    #[serde(default)]
    approved_by: Vec<RawApproval>,
}

#[derive(Deserialize)]
struct RawApproval {
    user: Option<RawUser>,
}

#[derive(Deserialize)]
struct RawPipeline {
    #[serde(default)]
    status: String,
}

#[derive(Deserialize)]
struct RawCreatedMr {
    #[serde(default)]
    web_url: String,
    iid: u64,
}

#[derive(Serialize)]
struct NewMr<'a> {
    source_branch: &'a str,
    target_branch: &'a str,
    title: &'a str,
    description: &'a str,
}

#[derive(Serialize)]
struct MergeBody {
    squash: bool,
    should_remove_source_branch: bool,
}

fn project(profile: &HostProfile, repo: &str) -> Result<(String, String), ForgeError> {
    let base = api_base(profile)?;
    Ok((base.to_string(), urlencoding::encode(repo).into_owned()))
}

fn is_draft(title: &str, draft: bool) -> bool {
    if draft {
        return true;
    }
    let lower = title.to_ascii_lowercase();
    lower.starts_with("draft:") || lower.starts_with("wip:")
}

fn state_of(state: &str, merged: bool) -> String {
    if merged {
        return "MERGED".into();
    }
    match state {
        "opened" => "OPEN".into(),
        "closed" => "CLOSED".into(),
        "merged" => "MERGED".into(),
        other => other.to_ascii_uppercase(),
    }
}

fn mergeable(has_conflicts: bool, status: Option<&str>) -> Option<String> {
    let status = status.unwrap_or("");
    if has_conflicts || status.to_ascii_lowercase().contains("conflict") {
        return Some("CONFLICTING".into());
    }
    (!status.is_empty()).then(|| status.to_ascii_uppercase())
}

fn diff_stats(diff: &str) -> (u64, u64) {
    let mut additions = 0;
    let mut deletions = 0;
    for line in diff.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            additions += 1;
        } else if line.starts_with('-') {
            deletions += 1;
        }
    }
    (additions, deletions)
}

pub async fn pull_requests(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    filter: &str,
) -> Result<Vec<PullRequest>, ForgeError> {
    let (base, project) = project(profile, repo)?;
    let state = match filter {
        "open" => "opened",
        "closed" => "closed",
        "merged" => "merged",
        _ => "all",
    };
    let client = http::client()?;
    let url = format!("{base}/projects/{project}/merge_requests?state={state}&per_page=100");
    let response = request(&client, reqwest::Method::GET, url, token)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    let raw: Vec<RawMr> = response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read merge requests: {error}")))?;

    Ok(raw
        .into_iter()
        .map(|mr| PullRequest {
            number: mr.iid,
            title: mr.title.clone(),
            state: state_of(&mr.state, mr.merged_at.is_some()),
            draft: is_draft(&mr.title, mr.draft.unwrap_or(false)),
            head: mr.source_branch,
            base: mr.target_branch,
            url: mr.web_url,
            author: mr.author.map(|u| u.username).unwrap_or_default(),
            updated_at: mr.updated_at,
            review: None,
            mergeable: mergeable(mr.has_conflicts, mr.detailed_merge_status.as_deref()),
        })
        .collect())
}

pub async fn pull_request_details(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    number: u64,
) -> Result<PrDetails, ForgeError> {
    let (base, project) = project(profile, repo)?;
    let client = http::client()?;
    let url = format!("{base}/projects/{project}/merge_requests/{number}");
    let response = request(&client, reqwest::Method::GET, url.clone(), token)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    let raw: RawMrDetails = response.json().await.map_err(|error| {
        ForgeError::Message(format!("could not read the merge request: {error}"))
    })?;

    let changes: Vec<RawChange> =
        match get_json::<RawChanges>(&client, format!("{url}/changes"), token).await {
            Ok(changes) => changes.changes,
            Err(_) => Vec::new(),
        };

    let mut files = Vec::new();
    let mut additions = 0;
    let mut deletions = 0;
    for change in changes {
        let (add, del) = diff_stats(&change.diff);
        additions += add;
        deletions += del;
        files.push(PrFile {
            path: change.new_path,
            additions: add,
            deletions: del,
        });
    }
    let changed_files = files.len() as u64;

    let commits: Vec<PrCommit> =
        match get_json::<Vec<RawCommit>>(&client, format!("{url}/commits"), token).await {
            Ok(items) => items
                .into_iter()
                .map(|commit| PrCommit {
                    oid: commit.id,
                    short_oid: commit.short_id,
                    headline: commit.title,
                    author: commit.author_name,
                })
                .collect(),
            Err(_) => Vec::new(),
        };

    let approvals: Vec<ReviewInfo> =
        match get_json::<RawApprovals>(&client, format!("{url}/approvals"), token).await {
            Ok(approvals) => approvals
                .approved_by
                .into_iter()
                .map(|approval| ReviewInfo {
                    author: approval.user.map(|u| u.username).unwrap_or_default(),
                    state: "APPROVED".into(),
                    body: String::new(),
                    submitted_at: String::new(),
                })
                .collect(),
            Err(_) => Vec::new(),
        };

    let mut checks = Vec::new();
    if let Ok(pipelines) =
        get_json::<Vec<RawPipeline>>(&client, format!("{url}/pipelines"), token).await
    {
        if let Some(latest) = pipelines.first() {
            if !latest.status.is_empty() {
                checks.push(CheckInfo {
                    name: "pipeline".into(),
                    state: latest.status.to_ascii_uppercase(),
                });
            }
        }
    }

    let review = (!approvals.is_empty()).then(|| "APPROVED".to_string());
    let draft = is_draft(&raw.title, raw.draft.unwrap_or(false));

    Ok(PrDetails {
        number: raw.iid,
        title: raw.title,
        body: raw.description.unwrap_or_default(),
        state: state_of(&raw.state, raw.merged_at.is_some()),
        draft,
        head: raw.source_branch,
        base: raw.target_branch,
        url: raw.web_url,
        author: raw.author.map(|u| u.username).unwrap_or_default(),
        created_at: raw.created_at,
        updated_at: raw.updated_at,
        additions,
        deletions,
        changed_files,
        review,
        mergeable: mergeable(raw.has_conflicts, raw.detailed_merge_status.as_deref()),
        checks,
        reviews: approvals,
        commits,
        files,
    })
}

pub async fn create_pull_request(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    spec: PrSpec,
) -> Result<PrRef, ForgeError> {
    let (base, project) = project(profile, repo)?;
    let title = if spec.draft && !is_draft(&spec.title, false) {
        format!("Draft: {}", spec.title.trim())
    } else {
        spec.title.trim().to_string()
    };
    let body = NewMr {
        source_branch: spec.head.trim(),
        target_branch: spec.base.trim(),
        title: &title,
        description: spec.body.trim(),
    };
    let client = http::client()?;
    let response = request(
        &client,
        reqwest::Method::POST,
        format!("{base}/projects/{project}/merge_requests"),
        token,
    )
    .json(&body)
    .send()
    .await
    .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    let created: RawCreatedMr = response.json().await.map_err(|error| {
        ForgeError::Message(format!("could not read the merge request: {error}"))
    })?;

    Ok(PrRef {
        url: created.web_url,
        number: Some(created.iid),
    })
}

pub async fn merge_pull_request(
    profile: &HostProfile,
    token: &str,
    repo: &str,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), ForgeError> {
    let (base, project) = project(profile, repo)?;
    let squash = match strategy {
        MergeStrategy::Merge => false,
        MergeStrategy::Squash => true,
        MergeStrategy::Rebase => {
            return Err(ForgeError::Message(
                "GitLab does not support the rebase merge strategy; choose merge or squash.".into(),
            ))
        }
    };
    let client = http::client()?;
    let response = request(
        &client,
        reqwest::Method::PUT,
        format!("{base}/projects/{project}/merge_requests/{number}/merge"),
        token,
    )
    .json(&MergeBody {
        squash,
        should_remove_source_branch: delete_branch,
    })
    .send()
    .await
    .map_err(|error| ForgeError::Network(error.to_string()))?;
    http::ensure_success(response).await?;
    Ok(())
}

async fn get_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: String,
    token: &str,
) -> Result<T, ForgeError> {
    let response = request(client, reqwest::Method::GET, url, token)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the response: {error}")))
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

    fn profile(base: String) -> HostProfile {
        HostProfile {
            host: "gitlab.example".into(),
            kind: ForgeKind::GitLab,
            web_base: "https://gitlab.example".into(),
            api_base: Some(base),
            graphql_base: None,
        }
    }

    #[tokio::test]
    async fn lists_merge_requests_with_an_encoded_project_path() {
        let body = r#"[{"iid":3,"title":"Draft: feat","state":"opened","draft":true,"web_url":"https://gitlab.example/g/s/repo/-/merge_requests/3","updated_at":"2026-01-01T00:00:00Z","author":{"username":"root"},"source_branch":"feat/x","target_branch":"main","has_conflicts":false,"detailed_merge_status":"mergeable","merged_at":null}]"#;
        let (base, request) = serve(200, body);

        let mrs = pull_requests(&profile(base), "glpat-test", "group/sub/repo", "open")
            .await
            .unwrap();

        assert_eq!(mrs.len(), 1);
        assert_eq!(mrs[0].number, 3);
        assert_eq!(mrs[0].state, "OPEN");
        assert!(mrs[0].draft);
        assert_eq!(mrs[0].head, "feat/x");
        let request = request.recv().unwrap();
        assert!(request.starts_with("GET /projects/group%2Fsub%2Frepo/merge_requests?state=opened"));
        assert!(request.to_lowercase().contains("private-token: glpat-test"));
    }

    #[tokio::test]
    async fn creates_a_draft_merge_request() {
        let body = r#"{"web_url":"https://gitlab.example/g/s/repo/-/merge_requests/3","iid":3}"#;
        let (base, request) = serve(201, body);

        let created = create_pull_request(
            &profile(base),
            "glpat-test",
            "group/sub/repo",
            PrSpec {
                title: "feat: x".into(),
                body: "body".into(),
                base: "main".into(),
                head: "feat/x".into(),
                draft: true,
            },
        )
        .await
        .unwrap();

        assert_eq!(created.number, Some(3));
        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /projects/group%2Fsub%2Frepo/merge_requests"));
        assert!(request.contains("\"title\":\"Draft: feat: x\""));
        assert!(request.contains("\"source_branch\":\"feat/x\""));
    }

    #[tokio::test]
    async fn merges_with_squash_and_branch_removal() {
        let (base, request) = serve(200, "{}");

        merge_pull_request(
            &profile(base),
            "glpat-test",
            "group/sub/repo",
            3,
            MergeStrategy::Squash,
            true,
        )
        .await
        .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("PUT /projects/group%2Fsub%2Frepo/merge_requests/3/merge"));
        assert!(request.contains("\"squash\":true"));
        assert!(request.contains("\"should_remove_source_branch\":true"));
    }
}
