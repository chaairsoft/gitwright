//! GitHub Actions: workflow runs, jobs, steps and run controls.

use serde::{Deserialize, Serialize};

use super::client;
use super::error::GitHubError;
use super::models::{GitHubHost, GitHubRepo};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRun {
    pub id: u64,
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
    workflow_runs: Vec<ApiRun>,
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

/// Lists workflow runs for the repository. `branch`, `status` and `head_sha`
/// are optional filters supported by the GitHub API.
pub async fn runs(
    host: &GitHubHost,
    token: &str,
    repo: &GitHubRepo,
    branch: Option<&str>,
    status: Option<&str>,
    head_sha: Option<&str>,
    per_page: Option<u32>,
) -> Result<Vec<WorkflowRun>, GitHubError> {
    let mut url = format!(
        "{}/repos/{}/actions/runs?per_page={}",
        host.api_base,
        repo.path(),
        per_page.unwrap_or(30).clamp(1, 100)
    );
    if let Some(branch) = branch.map(str::trim).filter(|value| !value.is_empty()) {
        url.push_str("&branch=");
        url.push_str(&urlencoding::encode(branch));
    }
    if let Some(status) = status.map(str::trim).filter(|value| !value.is_empty()) {
        url.push_str("&status=");
        url.push_str(&urlencoding::encode(status));
    }
    if let Some(sha) = head_sha.map(str::trim).filter(|value| !value.is_empty()) {
        url.push_str("&head_sha=");
        url.push_str(&urlencoding::encode(sha));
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
    Ok(raw.workflow_runs.into_iter().map(run_from_api).collect())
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
