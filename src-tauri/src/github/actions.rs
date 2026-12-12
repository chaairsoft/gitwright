//! GitHub Actions: workflow runs, jobs, steps and run controls.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

use super::client;
use super::error::GitHubError;
use super::models::{GitHubHost, GitHubRepo};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRun {
    pub id: u64,
    pub workflow_id: u64,
    pub name: String,
    pub display_title: String,
    pub event: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub head_branch: Option<String>,
    pub head_sha: String,
    pub run_number: u64,
    pub run_attempt: u64,
    pub html_url: String,
    pub created_at: String,
    pub updated_at: String,
    pub actor: Option<String>,
    pub path: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStep {
    pub number: u64,
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowJob {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub html_url: String,
    pub steps: Vec<WorkflowStep>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunDetails {
    pub run: WorkflowRun,
    pub jobs: Vec<WorkflowJob>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunsPage {
    pub total_count: u64,
    pub runs: Vec<WorkflowRun>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PendingDeployment {
    pub environment_id: u64,
    pub environment_name: String,
    pub current_user_can_approve: bool,
    pub wait_timer: Option<u64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowArtifact {
    pub id: u64,
    pub name: String,
    pub size_in_bytes: u64,
    pub expired: bool,
    pub created_at: String,
    pub archive_download_url: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ArtifactProgress {
    Started { total: Option<u64> },
    Progress { received: u64, total: Option<u64> },
    Finished { path: String },
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSummary {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub state: String,
}

#[derive(Deserialize, Default)]
struct ApiActor {
    #[serde(default)]
    login: String,
}

#[derive(Deserialize, Default)]
struct ApiRun {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    workflow_id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    display_title: String,
    #[serde(default)]
    event: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    head_branch: Option<String>,
    #[serde(default)]
    head_sha: String,
    #[serde(default)]
    run_number: u64,
    #[serde(default)]
    run_attempt: u64,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    actor: Option<ApiActor>,
    #[serde(default)]
    path: String,
}

#[derive(Deserialize, Default)]
struct ApiRuns {
    #[serde(default)]
    total_count: u64,
    #[serde(default)]
    workflow_runs: Vec<ApiRun>,
}

#[derive(Deserialize, Default)]
struct ApiWorkflow {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    state: String,
}

#[derive(Deserialize, Default)]
struct ApiEnvironment {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize, Default)]
struct ApiPendingDeployment {
    #[serde(default)]
    environment: Option<ApiEnvironment>,
    #[serde(default)]
    current_user_can_approve: bool,
    #[serde(default)]
    wait_timer: Option<u64>,
}

#[derive(Deserialize, Default)]
struct ApiArtifact {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    size_in_bytes: u64,
    #[serde(default)]
    expired: bool,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    archive_download_url: String,
}

#[derive(Deserialize, Default)]
struct ApiArtifacts {
    #[serde(default)]
    artifacts: Vec<ApiArtifact>,
}

#[derive(Deserialize, Default)]
struct ApiWorkflows {
    #[serde(default)]
    workflows: Vec<ApiWorkflow>,
}

#[derive(Deserialize, Default)]
struct ApiStep {
    #[serde(default)]
    number: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    started_at: Option<String>,
    #[serde(default)]
    completed_at: Option<String>,
}

#[derive(Deserialize, Default)]
struct ApiJob {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    started_at: Option<String>,
    #[serde(default)]
    completed_at: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    steps: Vec<ApiStep>,
}

#[derive(Deserialize, Default)]
struct ApiJobs {
    #[serde(default)]
    jobs: Vec<ApiJob>,
}

fn run_from_api(raw: ApiRun) -> WorkflowRun {
    let name = if raw.name.is_empty() {
        raw.display_title.clone()
    } else {
        raw.name
    };
    WorkflowRun {
        id: raw.id,
        workflow_id: raw.workflow_id,
        name,
        display_title: raw.display_title,
        event: raw.event,
        status: raw.status,
        conclusion: raw.conclusion,
        head_branch: raw.head_branch,
        head_sha: raw.head_sha,
        run_number: raw.run_number,
        run_attempt: raw.run_attempt,
        html_url: raw.html_url,
        created_at: raw.created_at,
        updated_at: raw.updated_at,
        actor: raw
            .actor
            .map(|actor| actor.login)
            .filter(|login| !login.is_empty()),
        path: raw.path,
    }
}

fn job_from_api(raw: ApiJob) -> WorkflowJob {
    WorkflowJob {
        id: raw.id,
        name: raw.name,
        status: raw.status,
        conclusion: raw.conclusion,
        started_at: raw.started_at,
        completed_at: raw.completed_at,
        html_url: raw.html_url,
        steps: raw
            .steps
            .into_iter()
            .map(|step| WorkflowStep {
                number: step.number,
                name: step.name,
                status: step.status,
                conclusion: step.conclusion,
                started_at: step.started_at,
                completed_at: step.completed_at,
            })
            .collect(),
    }
}

/// Lists workflow runs for the repository. A workflow id switches to the
/// workflow-specific endpoint; the other filters are supported by both.
#[allow(clippy::too_many_arguments)]
pub async fn runs(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    workflow_id: Option<u64>,
    branch: Option<&str>,
    event: Option<&str>,
    status: Option<&str>,
    actor: Option<&str>,
    head_sha: Option<&str>,
    page: Option<u32>,
    per_page: Option<u32>,
) -> Result<WorkflowRunsPage, GitHubError> {
    let endpoint = match workflow_id {
        Some(id) => format!(
            "{}/repos/{}/actions/workflows/{id}/runs",
            host.api_base,
            repo.path()
        ),
        None => format!("{}/repos/{}/actions/runs", host.api_base, repo.path()),
    };
    let mut url = format!(
        "{endpoint}?page={}&per_page={}",
        page.unwrap_or(1).max(1),
        per_page.unwrap_or(30).clamp(1, 100)
    );
    for (key, value) in [
        ("branch", branch),
        ("event", event),
        ("status", status),
        ("actor", actor),
        ("head_sha", head_sha),
    ] {
        if let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) {
            url.push('&');
            url.push_str(key);
            url.push('=');
            url.push_str(&urlencoding::encode(value));
        }
    }

    let client = client::client()?;
    let response = client::request(&client, reqwest::Method::GET, url, token)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let raw: ApiRuns = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read workflow runs: {error}")))?;
    Ok(WorkflowRunsPage {
        total_count: raw.total_count,
        runs: raw.workflow_runs.into_iter().map(run_from_api).collect(),
    })
}

/// Lists repository workflows for the filter menu.
pub async fn workflows(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
) -> Result<Vec<WorkflowSummary>, GitHubError> {
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!(
            "{}/repos/{}/actions/workflows?per_page=100",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let raw: ApiWorkflows = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read workflows: {error}")))?;
    Ok(raw
        .workflows
        .into_iter()
        .map(|workflow| WorkflowSummary {
            id: workflow.id,
            name: workflow.name,
            path: workflow.path,
            state: workflow.state,
        })
        .collect())
}

/// Reads one run and its jobs/steps.
pub async fn run(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
) -> Result<WorkflowRunDetails, GitHubError> {
    let client = client::client()?;
    let run_url = format!(
        "{}/repos/{}/actions/runs/{run_id}",
        host.api_base,
        repo.path()
    );
    let jobs_url = format!(
        "{}/repos/{}/actions/runs/{run_id}/jobs?per_page=100",
        host.api_base,
        repo.path()
    );

    let run_response = client::request(&client, reqwest::Method::GET, run_url, token)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let run_response = client::ensure_success(run_response).await?;
    let raw_run: ApiRun = run_response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the run: {error}")))?;

    let jobs_response = client::request(&client, reqwest::Method::GET, jobs_url, token)
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let jobs_response = client::ensure_success(jobs_response).await?;
    let raw_jobs: ApiJobs = jobs_response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read the jobs: {error}")))?;

    Ok(WorkflowRunDetails {
        run: run_from_api(raw_run),
        jobs: raw_jobs.jobs.into_iter().map(job_from_api).collect(),
    })
}

async fn post_action(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
    action: &str,
) -> Result<(), GitHubError> {
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::POST,
        format!(
            "{}/repos/{}/actions/runs/{run_id}/{action}",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;
    Ok(())
}

pub async fn cancel(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
) -> Result<(), GitHubError> {
    post_action(host, token, repo, run_id, "cancel").await
}

pub async fn rerun(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
) -> Result<(), GitHubError> {
    post_action(host, token, repo, run_id, "rerun").await
}

pub async fn rerun_failed(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
) -> Result<(), GitHubError> {
    post_action(host, token, repo, run_id, "rerun-failed-jobs").await
}

pub async fn rerun_job(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    job_id: u64,
) -> Result<(), GitHubError> {
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::POST,
        format!(
            "{}/repos/{}/actions/jobs/{job_id}/rerun",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;
    Ok(())
}

/// Lists deployments waiting for a reviewer on this run.
pub async fn pending_deployments(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
) -> Result<Vec<PendingDeployment>, GitHubError> {
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!(
            "{}/repos/{}/actions/runs/{run_id}/pending_deployments",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let raw: Vec<ApiPendingDeployment> = response.json().await.map_err(|error| {
        GitHubError::Message(format!("could not read pending deployments: {error}"))
    })?;
    Ok(raw
        .into_iter()
        .filter_map(|deployment| {
            let environment = deployment.environment?;
            Some(PendingDeployment {
                environment_id: environment.id,
                environment_name: environment.name,
                current_user_can_approve: deployment.current_user_can_approve,
                wait_timer: deployment.wait_timer,
            })
        })
        .collect())
}

/// Approves or rejects one or more pending deployments.
pub async fn review_deployments(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
    environment_ids: &[u64],
    state: &str,
    comment: &str,
) -> Result<(), GitHubError> {
    if state != "approved" && state != "rejected" {
        return Err(GitHubError::Message(
            "deployment review must be approved or rejected".into(),
        ));
    }
    if environment_ids.is_empty() {
        return Err(GitHubError::Message(
            "no deployment environments were selected".into(),
        ));
    }
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::POST,
        format!(
            "{}/repos/{}/actions/runs/{run_id}/pending_deployments",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .json(&serde_json::json!({
        "environment_ids": environment_ids,
        "state": state,
        "comment": comment,
    }))
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;
    Ok(())
}

/// Lists the artifacts produced by one run.
pub async fn artifacts(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
) -> Result<Vec<WorkflowArtifact>, GitHubError> {
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::GET,
        format!(
            "{}/repos/{}/actions/runs/{run_id}/artifacts?per_page=100",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    let raw: ApiArtifacts = response
        .json()
        .await
        .map_err(|error| GitHubError::Message(format!("could not read artifacts: {error}")))?;
    Ok(raw
        .artifacts
        .into_iter()
        .map(|artifact| WorkflowArtifact {
            id: artifact.id,
            name: artifact.name,
            size_in_bytes: artifact.size_in_bytes,
            expired: artifact.expired,
            created_at: artifact.created_at,
            archive_download_url: artifact.archive_download_url,
        })
        .collect())
}

/// Streams a zip response to `destination`. Used by artifacts and logs.
async fn stream_zip<F>(
    response: reqwest::Response,
    destination: &str,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), GitHubError>
where
    F: FnMut(ArtifactProgress),
{
    if destination.trim().is_empty() {
        return Err(GitHubError::Message("the destination path is empty".into()));
    }
    let destination = Path::new(destination);
    let temp = destination.with_extension("zip.part");
    let total = response.content_length();
    let mut file = tokio::fs::File::create(&temp)
        .await
        .map_err(|error| GitHubError::Message(format!("could not create the file: {error}")))?;
    let mut response = response;

    on_progress(ArtifactProgress::Started { total });
    let mut received = 0u64;
    loop {
        if cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(GitHubError::Message("download cancelled".into()));
        }
        match tokio::time::timeout(Duration::from_secs(60), response.chunk()).await {
            Ok(Ok(Some(chunk))) => {
                file.write_all(&chunk).await.map_err(|error| {
                    GitHubError::Message(format!("could not write the file: {error}"))
                })?;
                received += chunk.len() as u64;
                on_progress(ArtifactProgress::Progress { received, total });
            }
            Ok(Ok(None)) => break,
            Ok(Err(error)) => {
                drop(file);
                let _ = tokio::fs::remove_file(&temp).await;
                return Err(GitHubError::Network(error.to_string()));
            }
            Err(_) => {
                drop(file);
                let _ = tokio::fs::remove_file(&temp).await;
                return Err(GitHubError::Network("the download timed out".into()));
            }
        }
    }
    file.flush()
        .await
        .map_err(|error| GitHubError::Message(format!("could not flush the file: {error}")))?;
    drop(file);
    let _ = tokio::fs::remove_file(destination).await;
    tokio::fs::rename(&temp, destination)
        .await
        .map_err(|error| GitHubError::Message(format!("could not finish the download: {error}")))?;
    on_progress(ArtifactProgress::Finished {
        path: destination.to_string_lossy().to_string(),
    });
    Ok(())
}

/// Downloads one artifact zip for this repository only. The URL is built here
/// so the stored token can never be sent to an arbitrary host.
pub async fn download_artifact<F>(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    artifact_id: u64,
    destination: &str,
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<(), GitHubError>
where
    F: FnMut(ArtifactProgress),
{
    let client = client::download_client()?;
    let response = client
        .get(format!(
            "{}/repos/{}/actions/artifacts/{artifact_id}/zip",
            host.api_base,
            repo.path()
        ))
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", client::user_agent())
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    stream_zip(response, destination, cancel, on_progress).await
}

/// Downloads the log zip for a run.
pub async fn download_logs<F>(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    run_id: u64,
    destination: &str,
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<(), GitHubError>
where
    F: FnMut(ArtifactProgress),
{
    let client = client::download_client()?;
    let response = client
        .get(format!(
            "{}/repos/{}/actions/runs/{run_id}/logs",
            host.api_base,
            repo.path()
        ))
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", client::user_agent())
        .send()
        .await
        .map_err(|error| GitHubError::Network(error.to_string()))?;
    let response = client::ensure_success(response).await?;
    stream_zip(response, destination, cancel, on_progress).await
}

/// Triggers a workflow_dispatch run.
pub async fn dispatch(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    workflow_id: u64,
    git_ref: &str,
    inputs: Option<serde_json::Value>,
) -> Result<(), GitHubError> {
    let git_ref = git_ref.trim();
    if git_ref.is_empty() {
        return Err(GitHubError::Message("the branch or tag is empty".into()));
    }
    let inputs = match inputs {
        Some(value) if value.is_object() => value,
        Some(serde_json::Value::Null) | None => serde_json::json!({}),
        Some(_) => {
            return Err(GitHubError::Message(
                "workflow inputs must be a JSON object".into(),
            ))
        }
    };
    let client = client::client()?;
    let response = client::request(
        &client,
        reqwest::Method::POST,
        format!(
            "{}/repos/{}/actions/workflows/{workflow_id}/dispatches",
            host.api_base,
            repo.path()
        ),
        token,
    )
    .json(&serde_json::json!({ "ref": git_ref, "inputs": inputs }))
    .send()
    .await
    .map_err(|error| GitHubError::Network(error.to_string()))?;
    client::ensure_success(response).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_a_run_and_uses_the_display_title_when_name_is_empty() {
        let raw = ApiRun {
            id: 42,
            display_title: "Deploy production".into(),
            event: "push".into(),
            status: "in_progress".into(),
            head_sha: "abc1234".into(),
            run_number: 7,
            ..Default::default()
        };
        let run = run_from_api(raw);
        assert_eq!(run.id, 42);
        assert_eq!(run.name, "Deploy production");
        assert_eq!(run.display_title, "Deploy production");
        assert_eq!(run.head_sha, "abc1234");
        assert_eq!(run.run_number, 7);
    }

    #[tokio::test]
    async fn dispatch_requires_a_ref_and_object_inputs() {
        let host = GitHubHost {
            host: "github.com".into(),
            web_base: "https://github.com".into(),
            api_base: "http://127.0.0.1:1".into(),
            graphql_base: None,
        };
        let repo = GitHubRepo {
            owner: "me".into(),
            name: "repo".into(),
        };
        assert!(dispatch(&host, "token", &repo, 1, "", None).await.is_err());
        assert!(dispatch(
            &host,
            "token",
            &repo,
            1,
            "main",
            Some(serde_json::json!("bad")),
        )
        .await
        .is_err());
    }

    #[tokio::test]
    async fn deployment_review_validates_state_and_environments() {
        let host = GitHubHost {
            host: "github.com".into(),
            web_base: "https://github.com".into(),
            api_base: "http://127.0.0.1:1".into(),
            graphql_base: None,
        };
        let repo = GitHubRepo {
            owner: "me".into(),
            name: "repo".into(),
        };
        assert!(
            review_deployments(&host, "token", &repo, 1, &[1], "maybe", "")
                .await
                .is_err()
        );
        assert!(
            review_deployments(&host, "token", &repo, 1, &[], "approved", "")
                .await
                .is_err()
        );
    }

    #[test]
    fn maps_jobs_and_steps() {
        let step = ApiStep {
            number: 1,
            name: "Checkout".into(),
            status: "completed".into(),
            conclusion: Some("success".into()),
            ..Default::default()
        };
        let raw = ApiJob {
            id: 9,
            name: "build".into(),
            status: "completed".into(),
            conclusion: Some("success".into()),
            steps: vec![step],
            ..Default::default()
        };
        let job = job_from_api(raw);
        assert_eq!(job.id, 9);
        assert_eq!(job.name, "build");
        assert_eq!(job.steps.len(), 1);
        assert_eq!(job.steps[0].name, "Checkout");
    }
}
