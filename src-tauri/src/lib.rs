mod agent;
mod audit;
mod auth;
mod config;
mod errors;
pub mod forge;
mod git;
mod llm;
mod remote;
mod settings;
mod updater;
mod watch;

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use agent::{ChatTurn, Plan, PlanResult, PlannedStep, PrDraft};
use errors::ApiError;
use git::{
    BlameResult, CommitResult, CompareResult, DiffPayload, ReflogEntry, RemoteInfo, RepoState,
    StashEntry, TagInfo,
};
use remote::{
    GhStatus, MergeStrategy, PrDetails, PrRef, PrSpec, PublishResult, PublishSpec, PullRequest,
    ReleaseSpec,
};

fn e(err: impl ToString) -> ApiError {
    ApiError::from_text(err.to_string())
}

/// Records every write operation, successful or not, in the append-only log.
fn audit<T>(
    app: &AppHandle,
    action: &str,
    detail: serde_json::Value,
    result: Result<T, ApiError>,
) -> Result<T, ApiError> {
    audit::record(
        app,
        action,
        &detail.to_string(),
        result.is_ok(),
        result.as_ref().err().map(|e| e.detail.as_str()),
    );
    result
}

// ---------------------------------------------------------------------------
// Repository
// ---------------------------------------------------------------------------

#[tauri::command]
async fn init_repo(app: AppHandle, path: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "path": &path });
    let res = git::init_repo(&path).await.map_err(e);
    if let Ok(state) = &res {
        let _ = settings::touch_recent(&app, &state.summary.root);
        let _ = watch::start(&app, &state.summary.root);
    }
    audit(&app, "init_repo", detail, res)
}

#[tauri::command]
async fn open_repo(app: AppHandle, path: String) -> Result<RepoState, ApiError> {
    let root = git::resolve_root(&path).await.map_err(e)?;
    let state = git::state(&root).await.map_err(e)?;
    let _ = settings::touch_recent(&app, &root);
    let _ = watch::start(&app, &root);
    Ok(state)
}

#[tauri::command]
async fn unwatch_repo(app: AppHandle) {
    watch::stop(&app);
}

/// Cancellation flag for the clone that is currently running, if any.
#[derive(Default)]
struct CloneControl(std::sync::Mutex<Option<Arc<AtomicBool>>>);

/// Cancellation flag for the model call that is currently running, if any.
#[derive(Default)]
struct LlmControl(std::sync::Mutex<Option<Arc<AtomicBool>>>);

fn begin_llm(control: &LlmControl) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = control.0.lock() {
        *slot = Some(flag.clone());
    }
    flag
}

fn end_llm(control: &LlmControl) {
    if let Ok(mut slot) = control.0.lock() {
        *slot = None;
    }
}

/// Stops the git process that is running right now, if any.
#[tauri::command]
fn cancel_git() {
    git::cancel_sync();
}

/// Stops the model call that is streaming right now, if any.
#[tauri::command]
fn cancel_llm(control: tauri::State<'_, LlmControl>) {
    if let Ok(slot) = control.0.lock() {
        if let Some(flag) = slot.as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

#[tauri::command]
async fn clone_repo(
    app: AppHandle,
    control: tauri::State<'_, CloneControl>,
    url: String,
    destination: String,
    depth: Option<u32>,
    branch: Option<String>,
    on_progress: Channel<String>,
) -> Result<RepoState, ApiError> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = control.0.lock() {
        *slot = Some(cancel.clone());
    }

    let detail = serde_json::json!({
        "url": &url,
        "destination": &destination,
        "depth": depth,
        "branch": &branch
    });
    let sink: git::ProgressSink = Arc::new(move |line| {
        let _ = on_progress.send(line);
    });

    let result = git::clone_repo_stream(&url, &destination, depth, branch, sink, cancel)
        .await
        .map_err(e);

    if let Ok(mut slot) = control.0.lock() {
        *slot = None;
    }

    let result = audit(&app, "clone_repo", detail, result)?;
    let _ = settings::touch_recent(&app, &result.summary.root);
    let _ = watch::start(&app, &result.summary.root);
    Ok(result)
}

#[tauri::command]
fn cancel_clone(control: tauri::State<'_, CloneControl>) {
    if let Ok(slot) = control.0.lock() {
        if let Some(flag) = slot.as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

#[tauri::command]
async fn remote_branches(url: String) -> Result<Vec<git::RemoteBranch>, ApiError> {
    git::remote_branches(&url).await.map_err(e)
}

#[tauri::command]
async fn refresh(repo: String) -> Result<RepoState, ApiError> {
    git::state(&repo).await.map_err(e)
}

#[tauri::command]
async fn file_diff(repo: String, file: String, staged: bool) -> Result<DiffPayload, ApiError> {
    git::file_diff(&repo, &file, staged).await.map_err(e)
}

// ---------------------------------------------------------------------------
// Files: browsing and the built-in text editor
// ---------------------------------------------------------------------------

#[tauri::command]
async fn list_dir(
    repo: String,
    path: Option<String>,
    show_ignored: bool,
) -> Result<git::DirListing, ApiError> {
    git::list_dir(&repo, path.as_deref(), show_ignored)
        .await
        .map_err(e)
}

#[tauri::command]
async fn read_file(repo: String, path: String) -> Result<git::FileText, ApiError> {
    git::read_file(&repo, &path).map_err(e)
}

#[tauri::command]
async fn write_file(
    app: AppHandle,
    repo: String,
    path: String,
    text: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path, "bytes": text.len() });
    let res = git::write_file(&repo, &path, &text).await.map_err(e);
    audit(&app, "write_file", detail, res)
}

#[tauri::command]
async fn create_dir(app: AppHandle, repo: String, path: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path });
    let res = git::create_dir(&repo, &path).await.map_err(e);
    audit(&app, "create_dir", detail, res)
}

#[tauri::command]
async fn rename_path(
    app: AppHandle,
    repo: String,
    from: String,
    to: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "from": &from, "to": &to });
    let res = git::rename_path(&repo, &from, &to).await.map_err(e);
    audit(&app, "rename_path", detail, res)
}

#[tauri::command]
async fn delete_path(app: AppHandle, repo: String, path: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path });
    let res = git::delete_path(&repo, &path).await.map_err(e);
    audit(&app, "delete_path", detail, res)
}

// ---------------------------------------------------------------------------
// Staging and committing
// ---------------------------------------------------------------------------

#[tauri::command]
async fn stage(app: AppHandle, repo: String, paths: Vec<String>) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "paths": &paths });
    let res = git::stage(&repo, &paths).await.map_err(e);
    audit(&app, "stage", detail, res)
}

#[tauri::command]
async fn unstage(app: AppHandle, repo: String, paths: Vec<String>) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "paths": &paths });
    let res = git::unstage(&repo, &paths).await.map_err(e);
    audit(&app, "unstage", detail, res)
}

#[tauri::command]
async fn apply_patch(
    app: AppHandle,
    repo: String,
    path: String,
    patch: String,
    reverse: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "path": &path,
        "bytes": patch.len(),
        "reverse": reverse
    });
    let res = git::apply_patch(&repo, &path, &patch, reverse)
        .await
        .map_err(e);
    audit(&app, "apply_patch", detail, res)
}

#[tauri::command]
async fn discard(app: AppHandle, repo: String, paths: Vec<String>) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "paths": &paths });
    let res = git::discard(&repo, &paths).await.map_err(e);
    audit(&app, "discard", detail, res)
}

#[tauri::command]
async fn commit(
    app: AppHandle,
    repo: String,
    message: String,
    amend: bool,
    override_protected: bool,
) -> Result<CommitResult, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "message": &message,
        "amend": amend,
        "overrideProtected": override_protected
    });
    let res = git::commit(&repo, &message, amend, override_protected)
        .await
        .map_err(e);
    audit(&app, "commit", detail, res)
}

// ---------------------------------------------------------------------------
// Branches, remotes and history
// ---------------------------------------------------------------------------

#[tauri::command]
async fn create_branch(
    app: AppHandle,
    repo: String,
    name: String,
    checkout: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "checkout": checkout });
    let res = git::create_branch(&repo, &name, checkout).await.map_err(e);
    audit(&app, "create_branch", detail, res)
}

#[tauri::command]
async fn switch_branch(app: AppHandle, repo: String, name: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::switch_branch(&repo, &name).await.map_err(e);
    audit(&app, "switch_branch", detail, res)
}

#[tauri::command]
async fn checkout_remote_branch(
    app: AppHandle,
    repo: String,
    remote: String,
    branch: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "remote": &remote, "branch": &branch });
    let res = git::checkout_remote_branch(&repo, &remote, &branch)
        .await
        .map_err(e);
    audit(&app, "checkout_remote_branch", detail, res)
}

#[tauri::command]
async fn merge_branch(
    app: AppHandle,
    repo: String,
    name: String,
    no_ff: bool,
    message: Option<String>,
    delete_branch: bool,
) -> Result<git::MergeOutcome, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "name": &name, "noFf": no_ff, "deleteBranch": delete_branch
    });
    let res = git::merge_branch(&repo, &name, no_ff, message.as_deref(), delete_branch)
        .await
        .map_err(e);
    audit(&app, "merge_branch", detail, res)
}

#[tauri::command]
async fn abort_merge(app: AppHandle, repo: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = git::abort_merge(&repo).await.map_err(e);
    audit(&app, "abort_merge", detail, res)
}

#[tauri::command]
async fn resolve_conflict(
    app: AppHandle,
    repo: String,
    path: String,
    side: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "path": &path, "side": &side });
    let res = git::resolve_side(&repo, &path, &side).await.map_err(e);
    audit(&app, "resolve_conflict", detail, res)
}

#[tauri::command]
async fn rename_branch(
    app: AppHandle,
    repo: String,
    from: String,
    to: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "from": &from, "to": &to });
    let res = git::rename_branch(&repo, &from, &to).await.map_err(e);
    audit(&app, "rename_branch", detail, res)
}

#[tauri::command]
async fn delete_remote_branch(
    app: AppHandle,
    repo: String,
    remote: String,
    branch: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "remote": &remote, "branch": &branch });
    let res = git::delete_remote_branch(&repo, &remote, &branch)
        .await
        .map_err(e);
    audit(&app, "delete_remote_branch", detail, res)
}

#[tauri::command]
async fn push_tag(
    app: AppHandle,
    repo: String,
    remote: String,
    tag: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "remote": &remote, "tag": &tag });
    let res = forge::push::push_tag(&app, &repo, &remote, &tag)
        .await
        .map_err(e);
    audit(&app, "push_tag", detail, res)
}

#[tauri::command]
async fn delete_branch(
    app: AppHandle,
    repo: String,
    name: String,
    force: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "force": force });
    let res = git::delete_branch(&repo, &name, force).await.map_err(e);
    audit(&app, "delete_branch", detail, res)
}

#[tauri::command]
async fn push(
    app: AppHandle,
    repo: String,
    remote: String,
    branch: String,
    set_upstream: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "remote": &remote, "branch": &branch, "setUpstream": set_upstream
    });
    let res = forge::push::push(&app, &repo, &remote, &branch, set_upstream)
        .await
        .map_err(e);
    audit(&app, "push", detail, res)
}

#[tauri::command]
async fn pull(app: AppHandle, repo: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = git::pull(&repo).await.map_err(e);
    audit(&app, "pull", detail, res)
}

#[tauri::command]
async fn fetch(app: AppHandle, repo: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = git::fetch(&repo).await.map_err(e);
    audit(&app, "fetch", detail, res)
}

// ---------------------------------------------------------------------------
// Stash
// ---------------------------------------------------------------------------

#[tauri::command]
async fn stash_list(repo: String) -> Result<Vec<StashEntry>, ApiError> {
    git::stash_list(&repo).await.map_err(e)
}

#[tauri::command]
async fn stash_push(
    app: AppHandle,
    repo: String,
    message: Option<String>,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "message": &message });
    let res = git::stash_push(&repo, message).await.map_err(e);
    audit(&app, "stash_push", detail, res)
}

#[tauri::command]
async fn stash_apply(app: AppHandle, repo: String, index: usize) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_apply(&repo, index).await.map_err(e);
    audit(&app, "stash_apply", detail, res)
}

#[tauri::command]
async fn stash_pop(app: AppHandle, repo: String, index: usize) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_pop(&repo, index).await.map_err(e);
    audit(&app, "stash_pop", detail, res)
}

#[tauri::command]
async fn stash_drop(app: AppHandle, repo: String, index: usize) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_drop(&repo, index).await.map_err(e);
    audit(&app, "stash_drop", detail, res)
}

// ---------------------------------------------------------------------------
// Agent and text generation
// ---------------------------------------------------------------------------

#[tauri::command]
async fn generate_commit_message(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    use_staged: bool,
    on_delta: Channel<String>,
) -> Result<String, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = agent::commit_message(
        &repo,
        use_staged,
        &cfg,
        move |chunk| {
            let _ = on_delta.send(chunk.to_string());
        },
        &cancel,
    )
    .await;
    end_llm(&control);
    result.map_err(e)
}

#[tauri::command]
async fn generate_pr_description(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    base: String,
    head: String,
    on_delta: Channel<String>,
) -> Result<PrDraft, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = agent::pr_description(
        &repo,
        &base,
        &head,
        &cfg,
        move |chunk| {
            let _ = on_delta.send(chunk.to_string());
        },
        &cancel,
    )
    .await;
    end_llm(&control);
    result.map_err(e)
}

#[tauri::command]
async fn generate_release_notes(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    from_tag: Option<String>,
    on_delta: Channel<String>,
) -> Result<String, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = agent::release_notes(
        &repo,
        from_tag,
        &cfg,
        move |chunk| {
            let _ = on_delta.send(chunk.to_string());
        },
        &cancel,
    )
    .await;
    end_llm(&control);
    result.map_err(e)
}

#[tauri::command]
async fn plan(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    intent: String,
    history: Option<Vec<ChatTurn>>,
    on_delta: Channel<String>,
) -> Result<Plan, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = agent::plan(
        &repo,
        &intent,
        history.unwrap_or_default().as_slice(),
        &cfg,
        move |chunk| {
            let _ = on_delta.send(chunk.to_string());
        },
        &cancel,
    )
    .await;
    end_llm(&control);
    result.map_err(e)
}

#[tauri::command]
async fn explain(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    question: String,
    history: Option<Vec<ChatTurn>>,
    on_delta: Channel<String>,
) -> Result<String, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = agent::explain(
        &repo,
        &question,
        history.unwrap_or_default().as_slice(),
        &cfg,
        move |chunk| {
            let _ = on_delta.send(chunk.to_string());
        },
        &cancel,
    )
    .await;
    end_llm(&control);
    result.map_err(e)
}

#[tauri::command]
async fn execute_plan(
    app: AppHandle,
    repo: String,
    steps: Vec<PlannedStep>,
    allow_protected: bool,
) -> Result<PlanResult, ApiError> {
    let result = agent::execute(&repo, &steps, allow_protected, Some(&app)).await;
    let detail = serde_json::json!({
        "repo": &repo,
        "steps": steps.len(),
        "allowProtected": allow_protected,
        "log": result.log
    });
    audit::record(
        &app,
        "execute_plan",
        &detail.to_string(),
        result.error.is_none(),
        result.error.as_deref(),
    );
    Ok(result)
}

// ---------------------------------------------------------------------------
// GitHub
// ---------------------------------------------------------------------------

#[tauri::command]
async fn gh_status(repo: String) -> GhStatus {
    remote::status(&repo).await
}

#[tauri::command]
async fn publish_owners(repo: String) -> Result<Vec<String>, ApiError> {
    remote::owners(&repo).await.map_err(e)
}

#[tauri::command]
async fn publish_repo(
    app: AppHandle,
    repo: String,
    spec: PublishSpec,
) -> Result<PublishResult, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo,
        "owner": &spec.owner,
        "name": &spec.name,
        "private": spec.private,
    });
    let res = remote::publish(&repo, spec).await.map_err(e);
    audit(&app, "publish_repo", detail, res)
}

#[tauri::command]
async fn list_prs(
    app: AppHandle,
    repo: String,
    state: String,
) -> Result<Vec<PullRequest>, ApiError> {
    if let Some(ctx) = forge::context(&app, &repo).await.map_err(ApiError::from)? {
        if let Some(token) = ctx.token.as_deref() {
            return forge::service::pull_requests(&ctx.profile, token, &ctx.repo.path, &state)
                .await
                .map_err(ApiError::from);
        }
        if ctx.profile.kind == forge::ForgeKind::GitLab {
            return Err(ApiError::new(
                "forgeNoToken",
                "no token is stored for this host",
            ));
        }
    }
    remote::list_prs(&repo, &state).await.map_err(e)
}

#[tauri::command]
async fn create_pr(app: AppHandle, repo: String, spec: PrSpec) -> Result<PrRef, ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "title": &spec.title, "base": &spec.base, "head": &spec.head
    });
    let res = match forge::context(&app, &repo).await.map_err(ApiError::from)? {
        Some(ctx) => match ctx.token.as_deref() {
            Some(token) => {
                forge::service::create_pull_request(&ctx.profile, token, &ctx.repo.path, spec)
                    .await
                    .map_err(ApiError::from)
            }
            None if ctx.profile.kind == forge::ForgeKind::GitLab => Err(ApiError::new(
                "forgeNoToken",
                "no token is stored for this host",
            )),
            None => remote::create_pr(&repo, spec).await.map_err(e),
        },
        None => remote::create_pr(&repo, spec).await.map_err(e),
    };
    audit(&app, "create_pr", detail, res)
}

#[tauri::command]
async fn merge_pr(
    app: AppHandle,
    repo: String,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "strategy": format!("{strategy:?}"), "deleteBranch": delete_branch
    });
    let res = match forge::context(&app, &repo).await.map_err(ApiError::from)? {
        Some(ctx) => match ctx.token.as_deref() {
            Some(token) => forge::service::merge_pull_request(
                &ctx.profile,
                token,
                &ctx.repo.path,
                number,
                strategy,
                delete_branch,
            )
            .await
            .map_err(ApiError::from),
            None if ctx.profile.kind == forge::ForgeKind::GitLab => Err(ApiError::new(
                "forgeNoToken",
                "no token is stored for this host",
            )),
            None => remote::merge_pr(&repo, number, strategy, delete_branch)
                .await
                .map_err(e),
        },
        None => remote::merge_pr(&repo, number, strategy, delete_branch)
            .await
            .map_err(e),
    };
    audit(&app, "merge_pr", detail, res)
}

#[tauri::command]
async fn create_release(
    app: AppHandle,
    repo: String,
    spec: ReleaseSpec,
) -> Result<PrRef, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "tag": &spec.tag });
    let res = remote::create_release(&repo, spec).await.map_err(e);
    audit(&app, "create_release", detail, res)
}

#[tauri::command]
async fn pr_details(app: AppHandle, repo: String, number: u64) -> Result<PrDetails, ApiError> {
    if let Some(ctx) = forge::context(&app, &repo).await.map_err(ApiError::from)? {
        if let Some(token) = ctx.token.as_deref() {
            return forge::service::pull_request_details(
                &ctx.profile,
                token,
                &ctx.repo.path,
                number,
            )
            .await
            .map_err(ApiError::from);
        }
        if ctx.profile.kind == forge::ForgeKind::GitLab {
            return Err(ApiError::new(
                "forgeNoToken",
                "no token is stored for this host",
            ));
        }
    }
    remote::pr_details(&repo, number).await.map_err(e)
}

#[tauri::command]
async fn review_pr(
    app: AppHandle,
    repo: String,
    number: u64,
    verdict: String,
    body: String,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "verdict": &verdict, "bodyBytes": body.len()
    });
    let res = remote::review_pr(&repo, number, &verdict, &body)
        .await
        .map_err(e);
    audit(&app, "review_pr", detail, res)
}

#[tauri::command]
async fn set_pr_draft(
    app: AppHandle,
    repo: String,
    number: u64,
    draft: bool,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "number": number, "draft": draft });
    let res = remote::set_pr_draft(&repo, number, draft).await.map_err(e);
    audit(&app, "set_pr_draft", detail, res)
}

#[tauri::command]
async fn set_pr_state(
    app: AppHandle,
    repo: String,
    number: u64,
    action: String,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "number": number, "action": &action });
    let res = remote::set_pr_state(&repo, number, &action)
        .await
        .map_err(e);
    audit(&app, "set_pr_state", detail, res)
}

#[tauri::command]
async fn edit_pr(
    app: AppHandle,
    repo: String,
    number: u64,
    title: Option<String>,
    body: Option<String>,
) -> Result<(), ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "number": number });
    let res = remote::edit_pr(&repo, number, title, body).await.map_err(e);
    audit(&app, "edit_pr", detail, res)
}

#[tauri::command]
async fn set_auto_merge(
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
    let res = remote::set_auto_merge(&repo, number, strategy, enabled, delete_branch)
        .await
        .map_err(e);
    audit(&app, "set_auto_merge", detail, res)
}

// ---------------------------------------------------------------------------
// Settings and audit
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticsInfo {
    app: String,
    git: String,
    gh: String,
    os: String,
    arch: String,
    git_found: bool,
    gh_found: bool,
    /// The native package manager, used to suggest install commands.
    /// "apt" | "dnf" | "pacman" | "zypper" | "winget" | "brew" | ""
    package_manager: String,
}

fn tool_version(command: &str) -> Option<String> {
    let out = std::process::Command::new(command)
        .arg("--version")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    (!line.is_empty()).then_some(line)
}

/// Maps the distro to the package manager its users expect.
fn package_manager() -> String {
    if cfg!(target_os = "windows") {
        return if tool_version("winget").is_some() {
            "winget".into()
        } else {
            String::new()
        };
    }
    if cfg!(target_os = "macos") {
        return if tool_version("brew").is_some() {
            "brew".into()
        } else {
            String::new()
        };
    }

    let release = std::fs::read_to_string("/etc/os-release")
        .unwrap_or_default()
        .to_lowercase();
    let field = |name: &str| {
        release
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .map(|value| value.trim_matches('"').to_string())
            .unwrap_or_default()
    };
    let ids = format!("{} {}", field("id="), field("id_like="));
    for (needle, manager) in [
        ("debian", "apt"),
        ("ubuntu", "apt"),
        ("fedora", "dnf"),
        ("rhel", "dnf"),
        ("centos", "dnf"),
        ("arch", "pacman"),
        ("opensuse", "zypper"),
        ("suse", "zypper"),
    ] {
        if ids.contains(needle) {
            return manager.into();
        }
    }

    // Fall back to probing, for distros that do not populate os-release.
    for (binary, manager) in [
        ("apt-get", "apt"),
        ("dnf", "dnf"),
        ("pacman", "pacman"),
        ("zypper", "zypper"),
    ] {
        if tool_version(binary).is_some() {
            return manager.into();
        }
    }
    String::new()
}

/// Versions used by the diagnostics block in Settings.
/// Reports how git would authenticate on this machine. Read-only: no token is
/// read, and helper commands are masked before they reach the UI.
#[tauri::command]
async fn git_auth_info() -> auth::GitAuthInfo {
    auth::info().await
}

/// Runs `git ls-remote` against a URL with the user's own credentials.
#[tauri::command]
async fn git_auth_test(url: String) -> Result<auth::AuthTest, ApiError> {
    auth::test(&url).await.map_err(e)
}

fn collect_diagnostics() -> DiagnosticsInfo {
    let git = tool_version("git");
    let gh = tool_version("gh");
    DiagnosticsInfo {
        app: env!("CARGO_PKG_VERSION").to_string(),
        git_found: git.is_some(),
        git: git.unwrap_or_else(|| "not found".into()),
        gh_found: gh.is_some(),
        gh: gh.unwrap_or_else(|| "not found".into()),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        package_manager: package_manager(),
    }
}

#[tauri::command]
async fn diagnostics() -> DiagnosticsInfo {
    // Probing several binaries must not block the webview thread.
    collect_diagnostics()
}

/// Shows the main window once the frontend has painted its first frame.
#[tauri::command]
fn show_main_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[tauri::command]
fn get_settings(app: AppHandle) -> settings::SettingsDto {
    settings::get(&app)
}

/// Removes a single repository from the recent list (no files are deleted).
#[tauri::command]
fn remove_recent_repo(app: AppHandle, path: String) -> Result<settings::SettingsDto, ApiError> {
    settings::remove_recent(&app, &path).map_err(e)
}

/// Clears the recent list (no files are deleted).
#[tauri::command]
fn clear_recent_repos(app: AppHandle) -> Result<settings::SettingsDto, ApiError> {
    settings::clear_recent(&app).map_err(e)
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    settings: settings::SettingsDto,
) -> Result<settings::SettingsDto, ApiError> {
    // Keychain prompts are blocking: keep them off the main thread.
    let saved = tauri::async_runtime::spawn_blocking(move || settings::save(&app, settings))
        .await
        .map_err(|err| ApiError::from_text(format!("could not save settings: {err}")))?;
    saved.map_err(e)
}

#[tauri::command]
async fn test_llm(base_url: String, model: String, api_key: String) -> Result<String, ApiError> {
    let cfg = llm::LlmCfg {
        base_url,
        model,
        api_key,
    };
    let no_cancel = AtomicBool::new(false);
    let reply = llm::complete(
        &cfg,
        "You are a connectivity check.",
        "Reply with the single word: ready",
        |_| {},
        &no_cancel,
    )
    .await?;
    Ok(reply.chars().take(120).collect())
}

/// The remotes of the open repository, classified by hosting provider.
#[tauri::command]
async fn forge_hosts(app: AppHandle, repo: String) -> Result<Vec<forge::RemoteHost>, ApiError> {
    let overrides = forge::registry::overrides(&app);
    let mut hosts = forge::remote_hosts(&repo, &overrides).await.map_err(e)?;
    for host in &mut hosts {
        if let Some(name) = host.host.as_deref() {
            let status = forge::tokens::status(&app, name);
            host.has_token = status.has_token;
            host.token_storage = status.storage;
        }
    }
    Ok(hosts)
}

/// Stores a forge token for one host. The token is never returned.
#[tauri::command]
fn set_forge_token(
    app: AppHandle,
    host: String,
    token: String,
) -> Result<forge::tokens::TokenStatus, ApiError> {
    forge::tokens::set(&app, &host, &token).map_err(e)
}

/// Removes the token for one host.
#[tauri::command]
fn clear_forge_token(app: AppHandle, host: String) -> Result<forge::tokens::TokenStatus, ApiError> {
    forge::tokens::clear(&app, &host).map_err(e)
}

/// Validates a token against the provider without storing it.
#[tauri::command]
async fn forge_test_token(
    host: String,
    kind: forge::ForgeKind,
    token: String,
) -> Result<forge::ForgeAccount, ApiError> {
    let host = forge::host::normalize_host(&host)
        .ok_or_else(|| ApiError::new("forgeHost", "invalid host name"))?;
    let profile = forge::HostProfile::for_host(&host, kind);
    forge::account(&profile, &token)
        .await
        .map_err(ApiError::from)
}

/// Accounts available for publishing: the user first, then organizations.
#[tauri::command]
async fn forge_owners(app: AppHandle, host: String) -> Result<Vec<String>, ApiError> {
    let host = forge::host::normalize_host(&host)
        .ok_or_else(|| ApiError::new("forgeHost", "invalid host name"))?;
    let kind = forge::registry::kind_for(&app, &host)
        .ok_or_else(|| ApiError::new("forgeNoProvider", "choose a provider for this host"))?;
    if kind != forge::ForgeKind::GitHub {
        return Err(ApiError::new(
            "forgeUnsupported",
            "publishing is implemented for GitHub in this phase",
        ));
    }
    let token = forge::tokens::read(&app, &host)
        .ok_or_else(|| ApiError::new("forgeNoToken", "no token is stored for this host"))?;
    let profile = forge::HostProfile::for_host(&host, kind);
    forge::github::owners(&profile, &token)
        .await
        .map_err(ApiError::from)
}

/// Creates the repository on the host, adds origin and pushes the branch.
#[tauri::command]
async fn forge_publish(
    app: AppHandle,
    repo: String,
    host: String,
    spec: forge::PublishSpec,
) -> Result<forge::publish::PublishResult, ApiError> {
    let host = forge::host::normalize_host(&host)
        .ok_or_else(|| ApiError::new("forgeHost", "invalid host name"))?;
    let kind = forge::registry::kind_for(&app, &host)
        .ok_or_else(|| ApiError::new("forgeNoProvider", "choose a provider for this host"))?;
    let profile = forge::HostProfile::for_host(&host, kind);
    forge::publish::publish(&app, &repo, &profile, spec)
        .await
        .map_err(ApiError::from)
}

/// Reads the account behind the token already stored for a host.
#[tauri::command]
async fn forge_verify(
    app: AppHandle,
    host: String,
    kind: forge::ForgeKind,
) -> Result<forge::ForgeAccount, ApiError> {
    let host = forge::host::normalize_host(&host)
        .ok_or_else(|| ApiError::new("forgeHost", "invalid host name"))?;
    let token = forge::tokens::read(&app, &host)
        .ok_or_else(|| ApiError::new("forgeAuth", "no token is stored for this host"))?;
    let profile = forge::HostProfile::for_host(&host, kind);
    forge::account(&profile, &token)
        .await
        .map_err(ApiError::from)
}

/// Classifies one host by hand: GitHub Enterprise, self-hosted GitLab or Gitea.
#[tauri::command]
fn set_forge_host(app: AppHandle, host: String, kind: forge::ForgeKind) -> Result<(), ApiError> {
    forge::registry::set(&app, &host, kind).map_err(e)
}

/// Removes an override and returns to automatic detection for that host.
#[tauri::command]
fn clear_forge_host(app: AppHandle, host: String) -> Result<(), ApiError> {
    forge::registry::clear(&app, &host).map_err(e)
}

#[tauri::command]
async fn git_identity(repo: Option<String>) -> Result<config::GitIdentity, ApiError> {
    config::identity(repo.as_deref()).await.map_err(e)
}

/// Saves name and email at the global or repository scope and returns the new
/// effective identity. Both values empty clear the pair.
#[tauri::command]
async fn set_git_identity(
    repo: Option<String>,
    scope: String,
    name: String,
    email: String,
) -> Result<config::GitIdentity, ApiError> {
    config::set_identity(repo.as_deref(), &scope, &name, &email)
        .await
        .map_err(e)?;
    config::identity(repo.as_deref()).await.map_err(e)
}

#[tauri::command]
fn audit_tail(app: AppHandle, limit: Option<usize>) -> Vec<audit::AuditEntry> {
    audit::tail(&app, limit.unwrap_or(100))
}

// ---------------------------------------------------------------------------
// History tools: reflog, tags, remotes, compare, file history, search
// ---------------------------------------------------------------------------

#[tauri::command]
async fn reflog(repo: String, limit: Option<usize>) -> Result<Vec<ReflogEntry>, ApiError> {
    git::reflog(&repo, limit.unwrap_or(60)).await.map_err(e)
}

#[tauri::command]
async fn undo_last_commit(
    app: AppHandle,
    repo: String,
    confirm: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "confirm": confirm });
    let res = git::undo_last_commit(&repo, confirm).await.map_err(e);
    audit(&app, "undo_last_commit", detail, res)
}

#[tauri::command]
async fn branch_from(
    app: AppHandle,
    repo: String,
    name: String,
    oid: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "oid": &oid });
    let res = git::branch_from(&repo, &name, &oid).await.map_err(e);
    audit(&app, "branch_from", detail, res)
}

#[tauri::command]
async fn list_tags(repo: String) -> Result<Vec<TagInfo>, ApiError> {
    git::tags(&repo).await.map_err(e)
}

#[tauri::command]
async fn create_tag(
    app: AppHandle,
    repo: String,
    name: String,
    message: Option<String>,
    target: Option<String>,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "target": &target });
    let res = git::create_tag(&repo, &name, message, target)
        .await
        .map_err(e);
    audit(&app, "create_tag", detail, res)
}

#[tauri::command]
async fn delete_tag(
    app: AppHandle,
    repo: String,
    name: String,
    confirm: bool,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "confirm": confirm });
    let res = git::delete_tag(&repo, &name, confirm).await.map_err(e);
    audit(&app, "delete_tag", detail, res)
}

#[tauri::command]
async fn list_remotes(repo: String) -> Result<Vec<RemoteInfo>, ApiError> {
    git::remotes(&repo).await.map_err(e)
}

#[tauri::command]
async fn remote_add(
    app: AppHandle,
    repo: String,
    name: String,
    url: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_add(&repo, &name, &url).await.map_err(e);
    audit(&app, "remote_add", detail, res)
}

#[tauri::command]
async fn remote_set_url(
    app: AppHandle,
    repo: String,
    name: String,
    url: String,
) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_set_url(&repo, &name, &url).await.map_err(e);
    audit(&app, "remote_set_url", detail, res)
}

#[tauri::command]
async fn remote_remove(app: AppHandle, repo: String, name: String) -> Result<RepoState, ApiError> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_remove(&repo, &name).await.map_err(e);
    audit(&app, "remote_remove", detail, res)
}

#[tauri::command]
async fn compare_branches(
    repo: String,
    base: String,
    head: String,
) -> Result<CompareResult, ApiError> {
    git::compare(&repo, &base, &head).await.map_err(e)
}

#[tauri::command]
async fn file_history(
    repo: String,
    path: String,
    limit: Option<usize>,
) -> Result<Vec<git::CommitInfo>, ApiError> {
    git::file_history(&repo, &path, limit.unwrap_or(50))
        .await
        .map_err(e)
}

#[tauri::command]
async fn commit_details(repo: String, oid: String) -> Result<git::CommitDetails, ApiError> {
    git::commit_details(&repo, &oid).await.map_err(e)
}

#[tauri::command]
async fn commit_file_diff(
    repo: String,
    oid: String,
    path: String,
) -> Result<DiffPayload, ApiError> {
    git::commit_file_diff(&repo, &oid, &path).await.map_err(e)
}

#[tauri::command]
async fn blame(repo: String, path: String, rev: Option<String>) -> Result<BlameResult, ApiError> {
    git::blame(&repo, &path, rev).await.map_err(e)
}

#[tauri::command]
async fn search_commits(
    repo: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<git::CommitInfo>, ApiError> {
    git::search_commits(&repo, &query, limit.unwrap_or(50))
        .await
        .map_err(e)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(CloneControl::default())
        .manage(LlmControl::default())
        .manage(watch::RepoWatcher::default())
        .manage(updater::UpdaterState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            // Safety net: if the webview never reports ready (JS error, crash),
            // still show the window instead of leaving the app invisible.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(4));
                if let Some(window) = handle.get_webview_window("main") {
                    if !window.is_visible().unwrap_or(false) {
                        let _ = window.show();
                    }
                }
            });
            Ok(())
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            init_repo,
            open_repo,
            unwatch_repo,
            clone_repo,
            cancel_clone,
            remote_branches,
            refresh,
            file_diff,
            list_dir,
            read_file,
            write_file,
            create_dir,
            rename_path,
            delete_path,
            stage,
            unstage,
            apply_patch,
            discard,
            commit,
            create_branch,
            switch_branch,
            checkout_remote_branch,
            merge_branch,
            abort_merge,
            resolve_conflict,
            rename_branch,
            delete_remote_branch,
            push_tag,
            delete_branch,
            push,
            pull,
            fetch,
            stash_list,
            stash_push,
            stash_apply,
            stash_pop,
            stash_drop,
            generate_commit_message,
            generate_pr_description,
            cancel_llm,
            cancel_git,
            generate_release_notes,
            plan,
            explain,
            execute_plan,
            reflog,
            undo_last_commit,
            branch_from,
            list_tags,
            create_tag,
            delete_tag,
            list_remotes,
            remote_add,
            remote_set_url,
            remote_remove,
            compare_branches,
            file_history,
            search_commits,
            blame,
            commit_details,
            commit_file_diff,
            updater::updater_ready,
            updater::check_update,
            updater::download_update,
            updater::install_downloaded,
            updater::cancel_update,
            gh_status,
            publish_owners,
            publish_repo,
            list_prs,
            create_pr,
            merge_pr,
            create_release,
            pr_details,
            review_pr,
            set_pr_draft,
            set_pr_state,
            edit_pr,
            set_auto_merge,
            show_main_window,
            diagnostics,
            forge_hosts,
            set_forge_host,
            clear_forge_host,
            set_forge_token,
            clear_forge_token,
            forge_test_token,
            forge_verify,
            forge_owners,
            forge_publish,
            git_identity,
            set_git_identity,
            git_auth_info,
            git_auth_test,
            get_settings,
            save_settings,
            remove_recent_repo,
            clear_recent_repos,
            test_llm,
            audit_tail
        ])
        .run(tauri::generate_context!())
        .expect("error while running Gitwright");
}
