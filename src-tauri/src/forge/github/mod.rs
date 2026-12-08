//! GitHub REST adapter. Only the endpoints the publish flow needs so far.
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::error::ForgeError;
use super::http;
use super::model::{
    CheckInfo, ForgeAccount, ForgeKind, HostProfile, MergeStrategy, PrCommit, PrDetails, PrFile,
    PrRef, PrSpec, PublishSpec, PullRequest, ReviewInfo,
};

#[derive(Serialize)]
struct NewRepo<'a> {
    name: &'a str,
    description: &'a str,
    private: bool,
    auto_init: bool,
}

#[derive(Deserialize)]
struct ApiRepo {
    html_url: String,
    clone_url: String,
    full_name: String,
}

#[derive(Deserialize)]
struct ApiOrg {
    login: String,
}

/// A repository created by this app, before the first push.
#[derive(Clone, Debug)]
pub struct CreatedRepo {
    pub url: String,
    pub clone_url: String,
    pub full_name: String,
}

fn api_base(profile: &HostProfile) -> Result<&str, ForgeError> {
    if profile.kind != ForgeKind::GitHub {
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
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", http::user_agent())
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

#[derive(Deserialize)]
struct GitHubUser {
    login: String,
    name: Option<String>,
    html_url: Option<String>,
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
    let user: GitHubUser = response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the account: {error}")))?;

    Ok(ForgeAccount {
        host: profile.host.clone(),
        kind: profile.kind,
        login: user.login,
        name: user.name,
        url: user.html_url,
        avatar_url: user.avatar_url,
    })
}

/// Accounts the user can publish under: themselves first, then organizations.
/// A missing organization scope is not fatal: the account still works.
pub async fn owners(profile: &HostProfile, token: &str) -> Result<Vec<String>, ForgeError> {
    let base = api_base(profile)?;
    let account = viewer(profile, token).await?;
    let mut owners = vec![account.login];

    let client = http::client()?;
    if let Ok(orgs) =
        get_json::<Vec<ApiOrg>>(&client, format!("{base}/user/orgs?per_page=100"), token).await
    {
        for org in orgs {
            if !owners.iter().any(|owner| owner == &org.login) {
                owners.push(org.login);
            }
        }
    }
    Ok(owners)
}

/// Creates an empty repository, under the user or under an organization.
pub async fn create_repo(
    profile: &HostProfile,
    token: &str,
    owner: &str,
    spec: &PublishSpec,
) -> Result<CreatedRepo, ForgeError> {
    let base = api_base(profile)?;
    let owner = owner.trim();
    let url = if owner.is_empty() {
        format!("{base}/user/repos")
    } else {
        format!("{base}/orgs/{owner}/repos")
    };

    let body = NewRepo {
        name: spec.name.trim(),
        description: spec.description.trim(),
        private: spec.private,
        auto_init: false,
    };

    let client = http::client()?;
    let response = request(&client, reqwest::Method::POST, url, token)
        .json(&body)
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    let repo: ApiRepo = response
        .json()
        .await
        .map_err(|error| ForgeError::Message(format!("could not read the repository: {error}")))?;

    Ok(CreatedRepo {
        url: repo.html_url,
        clone_url: repo.clone_url,
        full_name: repo.full_name,
    })
}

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
struct RawPrDetails {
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

fn repo_base(profile: &HostProfile, repo: &str) -> Result<String, ForgeError> {
    Ok(format!("{}/repos/{repo}", api_base(profile)?))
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

fn mergeable_state(raw: &RawPrDetails) -> Option<String> {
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
    profile: &HostProfile,
    token: &str,
    repo: &str,
    filter: &str,
) -> Result<Vec<PullRequest>, ForgeError> {
    let base = repo_base(profile, repo)?;
    let state = match filter {
        "open" => "open",
        "merged" | "closed" => "closed",
        _ => "all",
    };
    let client = http::client()?;
    let raw: Vec<RawPr> = get_json(
        &client,
        format!("{base}/pulls?state={state}&per_page=100"),
        token,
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
    profile: &HostProfile,
    token: &str,
    repo: &str,
    number: u64,
) -> Result<PrDetails, ForgeError> {
    let base = repo_base(profile, repo)?;
    let client = http::client()?;
    let url = format!("{base}/pulls/{number}");
    let raw: RawPrDetails = get_json(&client, url.clone(), token).await?;
    let sha = raw
        .head
        .as_ref()
        .map(|head| head.sha.clone())
        .unwrap_or_default();

    let reviews: Vec<ReviewInfo> =
        match get_json::<Vec<RawReview>>(&client, format!("{url}/reviews?per_page=100"), token)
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

    let commits: Vec<PrCommit> =
        match get_json::<Vec<RawCommit>>(&client, format!("{url}/commits?per_page=100"), token)
            .await
        {
            Ok(items) => items
                .into_iter()
                .map(|commit| {
                    let message = commit.commit.map(|c| c.message).unwrap_or_default();
                    PrCommit {
                        short_oid: commit.sha.chars().take(7).collect(),
                        oid: commit.sha,
                        headline: message.lines().next().unwrap_or("").to_string(),
                        author: commit.author.map(|u| u.login).unwrap_or_default(),
                    }
                })
                .collect(),
            Err(_) => Vec::new(),
        };

    let files: Vec<PrFile> =
        match get_json::<Vec<RawFile>>(&client, format!("{url}/files?per_page=100"), token).await {
            Ok(items) => items
                .into_iter()
                .map(|file| PrFile {
                    path: file.filename,
                    additions: file.additions,
                    deletions: file.deletions,
                })
                .collect(),
            Err(_) => Vec::new(),
        };

    let mut checks: Vec<CheckInfo> = Vec::new();
    if !sha.is_empty() {
        if let Ok(runs) = get_json::<RawCheckRuns>(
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
            get_json::<RawStatuses>(&client, format!("{base}/commits/{sha}/status"), token).await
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

    Ok(PrDetails {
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
    profile: &HostProfile,
    token: &str,
    repo: &str,
    spec: PrSpec,
) -> Result<PrRef, ForgeError> {
    let base = repo_base(profile, repo)?;
    let body = NewPr {
        title: spec.title.trim(),
        body: spec.body.trim(),
        head: spec.head.trim(),
        base: spec.base.trim(),
        draft: spec.draft,
    };
    let client = http::client()?;
    let response = request(
        &client,
        reqwest::Method::POST,
        format!("{base}/pulls"),
        token,
    )
    .json(&body)
    .send()
    .await
    .map_err(|error| ForgeError::Network(error.to_string()))?;
    let response = http::ensure_success(response).await?;
    let created: RawCreatedPr = response.json().await.map_err(|error| {
        ForgeError::Message(format!("could not read the pull request: {error}"))
    })?;

    Ok(PrRef {
        url: created.html_url,
        number: Some(created.number),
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
    let base = repo_base(profile, repo)?;
    let merge_method = match strategy {
        MergeStrategy::Squash => "squash",
        MergeStrategy::Merge => "merge",
        MergeStrategy::Rebase => "rebase",
    };
    let client = http::client()?;
    let url = format!("{base}/pulls/{number}");
    let head = if delete_branch {
        get_json::<RawPrDetails>(&client, url.clone(), token)
            .await
            .ok()
            .and_then(|pr| pr.head.map(|head| head.name))
    } else {
        None
    };

    let response = request(&client, reqwest::Method::PUT, format!("{url}/merge"), token)
        .json(&MergeBody { merge_method })
        .send()
        .await
        .map_err(|error| ForgeError::Network(error.to_string()))?;
    http::ensure_success(response).await?;

    if let Some(head) = head.filter(|head| !head.is_empty()) {
        let encoded = urlencoding::encode(&format!("heads/{head}")).into_owned();
        let response = request(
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

            let reason = if status == 201 { "Created" } else { "Error" };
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
            host: "example.test".into(),
            kind: ForgeKind::GitHub,
            web_base: "https://example.test".into(),
            api_base: Some(base),
            graphql_base: None,
        }
    }

    fn spec() -> PublishSpec {
        PublishSpec {
            name: "demo".into(),
            owner: String::new(),
            description: "a demo".into(),
            private: true,
        }
    }

    #[tokio::test]
    async fn creates_an_empty_repository_for_the_user() {
        let body = r#"{"html_url":"https://example.test/me/demo","clone_url":"https://example.test/me/demo.git","full_name":"me/demo"}"#;
        let (base, request) = serve(201, body);

        let repo = create_repo(&profile(base), "ghp_test", "", &spec())
            .await
            .unwrap();

        assert_eq!(repo.full_name, "me/demo");
        assert_eq!(repo.clone_url, "https://example.test/me/demo.git");

        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /user/repos"));
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer ghp_test"));
        assert!(request.contains("\"auto_init\":false"));
        assert!(request.contains("\"name\":\"demo\""));
        assert!(request.contains("\"private\":true"));
    }

    fn pr_spec() -> PrSpec {
        PrSpec {
            title: "feat: x".into(),
            body: "body".into(),
            base: "main".into(),
            head: "feat/x".into(),
            draft: true,
        }
    }

    #[tokio::test]
    async fn lists_pull_requests() {
        let body = r#"[{"number":7,"title":"feat: x","state":"open","draft":true,"html_url":"https://example.test/me/demo/pull/7","updated_at":"2026-01-01T00:00:00Z","user":{"login":"octocat"},"head":{"ref":"feat/x","sha":"abc"},"base":{"ref":"main"},"merged_at":null,"mergeable_state":"clean"}]"#;
        let (base, request) = serve(200, body);

        let pulls = pull_requests(&profile(base), "ghp_test", "me/demo", "open")
            .await
            .unwrap();

        assert_eq!(pulls.len(), 1);
        assert_eq!(pulls[0].number, 7);
        assert_eq!(pulls[0].state, "OPEN");
        assert!(pulls[0].draft);
        assert_eq!(pulls[0].author, "octocat");
        assert_eq!(pulls[0].mergeable.as_deref(), Some("CLEAN"));
        let request = request.recv().unwrap();
        assert!(request.starts_with("GET /repos/me/demo/pulls?state=open"));
    }

    #[tokio::test]
    async fn creates_a_pull_request() {
        let body = r#"{"html_url":"https://example.test/me/demo/pull/7","number":7}"#;
        let (base, request) = serve(201, body);

        let created = create_pull_request(&profile(base), "ghp_test", "me/demo", pr_spec())
            .await
            .unwrap();

        assert_eq!(created.number, Some(7));
        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /repos/me/demo/pulls"));
        assert!(request.contains("\"head\":\"feat/x\""));
        assert!(request.contains("\"draft\":true"));
    }

    #[tokio::test]
    async fn merges_a_pull_request() {
        let (base, request) = serve(200, "{}");

        merge_pull_request(
            &profile(base),
            "ghp_test",
            "me/demo",
            7,
            MergeStrategy::Squash,
            false,
        )
        .await
        .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("PUT /repos/me/demo/pulls/7/merge"));
        assert!(request.contains("\"merge_method\":\"squash\""));
    }

    #[tokio::test]
    async fn creates_under_an_organization() {
        let body = r#"{"html_url":"https://example.test/acme/demo","clone_url":"https://example.test/acme/demo.git","full_name":"acme/demo"}"#;
        let (base, request) = serve(201, body);

        let mut spec = spec();
        spec.owner = "acme".into();
        create_repo(&profile(base), "ghp_test", "acme", &spec)
            .await
            .unwrap();

        let request = request.recv().unwrap();
        assert!(request.starts_with("POST /orgs/acme/repos"));
    }
}
