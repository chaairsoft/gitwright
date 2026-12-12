//! GitHub commands: account, remotes, publishing, pull requests, releases.
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::errors::ApiError;
use crate::github;
use crate::github::models::*;
use crate::github::token::GitHubTokenStatus;

use super::{audit, e};

/// Whether this build was compiled with an OAuth client id.
#[tauri::command]
pub fn github_login_available() -> bool {
    github::device_flow::available()
}

/// Starts the GitHub device flow: returns the code and verification URL.
#[tauri::command]
pub async fn start_github_login() -> Result<github::device_flow::DeviceCode, ApiError> {
    github::device_flow::start().await.map_err(ApiError::from)
}

/// Polls the device flow once. Pending/slowDown are normal states.
#[tauri::command]
pub async fn poll_github_login(
    app: AppHandle,
    device_code: String,
) -> Result<github::device_flow::DevicePoll, ApiError> {
    github::device_flow::poll(&app, &device_code)
        .await
        .map_err(ApiError::from)
}

/// The GitHub context and token required by API commands.
async fn github_context(app: &AppHandle, repo: &str) -> Result<github::GitHubContext, ApiError> {
    let context = github::context(app, repo)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::new("githubNoRemote", "no GitHub remote is configured"))?;
    if context.token.is_none() {
        return Err(ApiError::new(
            "githubNoToken",
            "no token is stored for this host",
        ));
    }
    Ok(context)
}

// ---------------------------------------------------------------------------
// GitHub
// ---------------------------------------------------------------------------

/// Accounts available for publishing: the user first, then organizations.
#[tauri::command]
pub async fn github_owners(app: AppHandle, host: String) -> Result<Vec<String>, ApiError> {
    let host = GitHubHost::for_host(&host);
    let token = github::token::read(&app, &host.host)
        .ok_or_else(|| ApiError::new("githubNoToken", "no token is stored for this host"))?;
    github::account::owners(&host, &token)
        .await
        .map_err(ApiError::from)
}

/// Creates the repository on GitHub, adds origin and pushes the branch.
#[tauri::command]
pub async fn publish_repository(
    app: AppHandle,
    repo: String,
    host: String,
    spec: NewRepository,
) -> Result<PublishResult, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "owner": &spec.owner,
        "name": &spec.name,
        "private": spec.private,
    });
    let host = GitHubHost::for_host(&host);
    let res = github::publish(&app, &repo, &host, spec)
        .await
        .map_err(ApiError::from);
    audit(&app, "publish_repository", detail, res)
}

#[tauri::command]
pub async fn list_pull_requests(
    app: AppHandle,
    repo: String,
    state: String,
) -> Result<Vec<PullRequest>, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::pull_requests::pull_requests(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        &state,
    )
    .await
    .map_err(ApiError::from)
}

#[tauri::command]
pub async fn create_pull_request(
    app: AppHandle,
    repo: String,
    spec: NewPullRequest,
) -> Result<PullRequestLink, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "title": &spec.title, "base": &spec.base, "head": &spec.head
    });
    let ctx = github_context(&app, &repo).await?;
    let res = github::pull_requests::create_pull_request(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        spec,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "create_pull_request", detail, res)
}

#[tauri::command]
pub async fn merge_pull_request(
    app: AppHandle,
    repo: String,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "strategy": format!("{strategy:?}"), "deleteBranch": delete_branch
    });
    let ctx = github_context(&app, &repo).await?;
    let res = github::pull_requests::merge_pull_request(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        number,
        strategy,
        delete_branch,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "merge_pull_request", detail, res)
}

#[tauri::command]
pub async fn create_release(
    app: AppHandle,
    repo: String,
    spec: NewRelease,
) -> Result<ReleaseLink, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "tag": &spec.tag });
    let ctx = github_context(&app, &repo).await?;
    let res = github::releases::create(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        spec,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "create_release", detail, res)
}

#[derive(Default)]
pub struct AssetDownloadState {
    cancel: AtomicBool,
}

#[tauri::command]
pub async fn download_release_asset(
    app: AppHandle,
    state: State<'_, AssetDownloadState>,
    repo: String,
    asset_id: u64,
    destination: String,
    on_event: Channel<github::releases::AssetProgress>,
) -> Result<(), ApiError> {
    let ctx = github_context(&app, &repo).await?;
    state.cancel.store(false, Ordering::SeqCst);
    let token = ctx.token.as_deref().unwrap_or_default();
    github::releases::download_asset(
        &ctx.host,
        token,
        &ctx.repo,
        asset_id,
        &destination,
        &state.cancel,
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub fn cancel_release_download(state: State<'_, AssetDownloadState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn list_releases(
    app: AppHandle,
    repo: String,
) -> Result<Vec<github::releases::ReleaseSummary>, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::releases::list(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub async fn release_by_tag(
    app: AppHandle,
    repo: String,
    tag: String,
) -> Result<Option<github::releases::ReleaseDetails>, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::releases::by_tag(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        &tag,
    )
    .await
    .map_err(e)
}

fn require_publish_confirmation(confirm: bool) -> Result<(), ApiError> {
    if confirm {
        Ok(())
    } else {
        Err(ApiError::new(
            "releasePublishConfirm",
            "publishing a release needs confirmation",
        ))
    }
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn actions_runs(
    app: AppHandle,
    repo: String,
    workflow_id: Option<u64>,
    branch: Option<String>,
    event: Option<String>,
    status: Option<String>,
    actor: Option<String>,
    head_sha: Option<String>,
    page: Option<u32>,
    per_page: Option<u32>,
) -> Result<github::actions::WorkflowRunsPage, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::actions::runs(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        workflow_id,
        branch.as_deref(),
        event.as_deref(),
        status.as_deref(),
        actor.as_deref(),
        head_sha.as_deref(),
        page,
        per_page,
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub async fn actions_workflows(
    app: AppHandle,
    repo: String,
) -> Result<Vec<github::actions::WorkflowSummary>, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::actions::workflows(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
    )
    .await
    .map_err(e)
}

#[derive(Default)]
pub struct ArtifactDownloadState {
    cancel: AtomicBool,
}

#[tauri::command]
pub async fn actions_artifacts(
    app: AppHandle,
    repo: String,
    run_id: u64,
) -> Result<Vec<github::actions::WorkflowArtifact>, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::actions::artifacts(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub async fn actions_download_artifact(
    app: AppHandle,
    state: State<'_, ArtifactDownloadState>,
    repo: String,
    artifact_id: u64,
    destination: String,
    on_event: Channel<github::actions::ArtifactProgress>,
) -> Result<(), ApiError> {
    let ctx = github_context(&app, &repo).await?;
    state.cancel.store(false, Ordering::SeqCst);
    github::actions::download_artifact(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        artifact_id,
        &destination,
        &state.cancel,
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub async fn actions_download_logs(
    app: AppHandle,
    state: State<'_, ArtifactDownloadState>,
    repo: String,
    run_id: u64,
    destination: String,
    on_event: Channel<github::actions::ArtifactProgress>,
) -> Result<(), ApiError> {
    let ctx = github_context(&app, &repo).await?;
    state.cancel.store(false, Ordering::SeqCst);
    github::actions::download_logs(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
        &destination,
        &state.cancel,
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub fn actions_cancel_download(state: State<'_, ArtifactDownloadState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn actions_rerun_job(app: AppHandle, repo: String, job_id: u64) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "jobId": job_id });
    let ctx = github_context(&app, &repo).await?;
    let res = github::actions::rerun_job(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        job_id,
    )
    .await
    .map_err(e);
    audit(&app, "actions_rerun_job", detail, res)
}

#[tauri::command]
pub async fn actions_pending_deployments(
    app: AppHandle,
    repo: String,
    run_id: u64,
) -> Result<Vec<github::actions::PendingDeployment>, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::actions::pending_deployments(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub async fn actions_review_deployments(
    app: AppHandle,
    repo: String,
    run_id: u64,
    environment_ids: Vec<u64>,
    state: String,
    comment: String,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "runId": run_id,
        "environmentIds": &environment_ids,
        "state": &state,
    });
    let ctx = github_context(&app, &repo).await?;
    let res = github::actions::review_deployments(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
        &environment_ids,
        &state,
        &comment,
    )
    .await
    .map_err(e);
    audit(&app, "actions_review_deployments", detail, res)
}

#[tauri::command]
pub async fn actions_dispatch(
    app: AppHandle,
    repo: String,
    workflow_id: u64,
    git_ref: String,
    inputs: Option<serde_json::Value>,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "workflowId": workflow_id,
        "ref": &git_ref,
    });
    let ctx = github_context(&app, &repo).await?;
    let res = github::actions::dispatch(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        workflow_id,
        &git_ref,
        inputs,
    )
    .await
    .map_err(e);
    audit(&app, "actions_dispatch", detail, res)
}

#[tauri::command]
pub async fn actions_run(
    app: AppHandle,
    repo: String,
    run_id: u64,
) -> Result<github::actions::WorkflowRunDetails, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::actions::run(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
    )
    .await
    .map_err(e)
}

#[tauri::command]
pub async fn actions_cancel(app: AppHandle, repo: String, run_id: u64) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "runId": run_id });
    let ctx = github_context(&app, &repo).await?;
    let res = github::actions::cancel(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
    )
    .await
    .map_err(e);
    audit(&app, "actions_cancel", detail, res)
}

#[tauri::command]
pub async fn actions_rerun(app: AppHandle, repo: String, run_id: u64) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "runId": run_id });
    let ctx = github_context(&app, &repo).await?;
    let res = github::actions::rerun(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
    )
    .await
    .map_err(e);
    audit(&app, "actions_rerun", detail, res)
}

#[tauri::command]
pub async fn actions_rerun_failed(
    app: AppHandle,
    repo: String,
    run_id: u64,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "runId": run_id });
    let ctx = github_context(&app, &repo).await?;
    let res = github::actions::rerun_failed(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        run_id,
    )
    .await
    .map_err(e);
    audit(&app, "actions_rerun_failed", detail, res)
}

/// Publishes a draft release from the release details window. The UI must
/// pass `confirm: true` after showing the irreversible-action warning.
#[tauri::command]
pub async fn publish_release(
    app: AppHandle,
    repo: String,
    tag: String,
    confirm: bool,
) -> Result<ReleaseLink, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "tag": &tag,
        "confirm": confirm,
    });
    let res = async {
        require_publish_confirmation(confirm)?;
        let ctx = github_context(&app, &repo).await?;
        let token = ctx.token.as_deref().unwrap_or_default();
        let details = github::releases::by_tag(&ctx.host, token, &ctx.repo, &tag)
            .await
            .map_err(ApiError::from)?;
        let Some(details) = details else {
            return Err(ApiError::new(
                "releaseNotFound",
                "no release exists for this tag",
            ));
        };
        if !details.draft {
            return Ok(ReleaseLink {
                url: details.html_url,
            });
        }
        github::releases::publish(&ctx.host, token, &ctx.repo, details.id)
            .await
            .map_err(ApiError::from)
    }
    .await;
    audit(&app, "publish_release", detail, res)
}

#[tauri::command]
pub async fn pull_request_details(
    app: AppHandle,
    repo: String,
    number: u64,
) -> Result<PullRequestDetails, ApiError> {
    let ctx = github_context(&app, &repo).await?;
    github::pull_requests::pull_request_details(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        number,
    )
    .await
    .map_err(ApiError::from)
}

#[tauri::command]
pub async fn review_pull_request(
    app: AppHandle,
    repo: String,
    number: u64,
    verdict: String,
    body: String,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "verdict": &verdict, "bodyBytes": body.len()
    });
    let ctx = github_context(&app, &repo).await?;
    let res = github::pull_requests::review(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        number,
        &verdict,
        &body,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "review_pull_request", detail, res)
}

#[tauri::command]
pub async fn set_pull_request_draft(
    app: AppHandle,
    repo: String,
    number: u64,
    draft: bool,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "number": number, "draft": draft });
    let ctx = github_context(&app, &repo).await?;
    let res = github::pull_requests::set_draft(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        number,
        draft,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "set_pull_request_draft", detail, res)
}

#[tauri::command]
pub async fn set_pull_request_state(
    app: AppHandle,
    repo: String,
    number: u64,
    action: String,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "number": number, "action": &action });
    let ctx = github_context(&app, &repo).await?;
    let res = github::pull_requests::set_state(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        number,
        &action,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "set_pull_request_state", detail, res)
}

#[tauri::command]
pub async fn edit_pull_request(
    app: AppHandle,
    repo: String,
    number: u64,
    title: Option<String>,
    body: Option<String>,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "number": number });
    let ctx = github_context(&app, &repo).await?;
    let res = github::pull_requests::edit(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        number,
        title,
        body,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "edit_pull_request", detail, res)
}

#[tauri::command]
pub async fn set_pull_request_auto_merge(
    app: AppHandle,
    repo: String,
    number: u64,
    strategy: MergeStrategy,
    enabled: bool,
    delete_branch: bool,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "strategy": format!("{strategy:?}"),
        "enabled": enabled, "deleteBranch": delete_branch
    });
    let ctx = github_context(&app, &repo).await?;
    let res = github::pull_requests::set_auto_merge(
        &ctx.host,
        ctx.token.as_deref().unwrap_or_default(),
        &ctx.repo,
        number,
        strategy,
        enabled,
    )
    .await
    .map_err(ApiError::from);
    audit(&app, "set_pull_request_auto_merge", detail, res)
}

/// GitHub visibility of the open repository, or None for local/non-GitHub remotes.
#[tauri::command]
pub async fn github_repository_visibility(
    app: AppHandle,
    repo: String,
) -> Result<Option<github::repositories::RepositoryVisibility>, ApiError> {
    let Some(context) = github::context(&app, &repo).await.map_err(ApiError::from)? else {
        return Ok(None);
    };
    let Some(token) = context.token.as_deref() else {
        return Ok(None);
    };
    github::repositories::visibility(&context.host, token, &context.repo)
        .await
        .map(Some)
        .map_err(ApiError::from)
}

/// GitHub remotes of the open repository, with token status.
#[tauri::command]
pub async fn github_remotes(app: AppHandle, repo: String) -> Result<Vec<GitHubRemote>, ApiError> {
    github::remotes(&app, &repo).await.map_err(ApiError::from)
}

/// Stores a GitHub token for one host. The token is never returned.
#[tauri::command]
pub fn save_github_token(
    app: AppHandle,
    host: String,
    token: String,
) -> Result<GitHubTokenStatus, ApiError> {
    github::token::set(&app, &host, &token).map_err(e)
}

/// Removes the GitHub token for one host.
#[tauri::command]
pub fn clear_github_token(app: AppHandle, host: String) -> Result<GitHubTokenStatus, ApiError> {
    github::token::clear(&app, &host).map_err(e)
}

/// Validates a token against GitHub without storing it.
#[tauri::command]
pub async fn verify_github_token(host: String, token: String) -> Result<GitHubAccount, ApiError> {
    let host = GitHubHost::for_host(&host);
    github::account::viewer(&host, &token)
        .await
        .map_err(ApiError::from)
}

/// Reads the stored session (account, scopes, quota) for a host.
#[tauri::command]
pub async fn github_session(
    app: AppHandle,
    host: String,
) -> Result<Option<github::account::GitHubSession>, ApiError> {
    github::account::session(&app, &host)
        .await
        .map_err(ApiError::from)
}

/// Reads the rate-limit pools for the stored token. This endpoint is free.
#[tauri::command]
pub async fn github_rates(
    app: AppHandle,
    host: String,
) -> Result<github::account::GitHubRates, ApiError> {
    let host = GitHubHost::for_host(&host);
    let token = github::token::read(&app, &host.host)
        .ok_or_else(|| ApiError::new("githubNoToken", "no token is stored for this host"))?;
    github::account::rates_with(&host, &token)
        .await
        .map_err(ApiError::from)
}

/// Reads the account behind the token already stored for a host.
#[tauri::command]
pub async fn github_account(app: AppHandle, host: String) -> Result<GitHubAccount, ApiError> {
    let host = GitHubHost::for_host(&host);
    let token = github::token::read(&app, &host.host)
        .ok_or_else(|| ApiError::new("githubNoToken", "no token is stored for this host"))?;
    github::account::viewer(&host, &token)
        .await
        .map_err(ApiError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishing_a_release_needs_confirmation() {
        assert!(require_publish_confirmation(false).is_err());
        assert!(require_publish_confirmation(true).is_ok());
    }
}
