mod agent;
mod audit;
mod git;
mod llm;
mod remote;
mod settings;

use tauri::AppHandle;

use agent::{Plan, PlanResult, PlannedStep, PrDraft};
use git::{CommitResult, DiffPayload, RepoState, StashEntry};
use remote::{GhStatus, MergeStrategy, PrRef, PrSpec, PullRequest, ReleaseSpec};

fn e(err: impl ToString) -> String {
    err.to_string()
}

/// Records every write operation, successful or not, in the append-only log.
fn audit<T>(
    app: &AppHandle,
    action: &str,
    detail: serde_json::Value,
    result: Result<T, String>,
) -> Result<T, String> {
    audit::record(
        app,
        action,
        &detail.to_string(),
        result.is_ok(),
        result.as_ref().err().map(|s| s.as_str()),
    );
    result
}

// ---------------------------------------------------------------------------
// Repository
// ---------------------------------------------------------------------------

#[tauri::command]
async fn open_repo(app: AppHandle, path: String) -> Result<RepoState, String> {
    let root = git::resolve_root(&path).await.map_err(e)?;
    let state = git::state(&root).await.map_err(e)?;
    let _ = settings::touch_recent(&app, &root);
    Ok(state)
}

#[tauri::command]
async fn refresh(repo: String) -> Result<RepoState, String> {
    git::state(&repo).await.map_err(e)
}

#[tauri::command]
async fn file_diff(repo: String, file: String, staged: bool) -> Result<DiffPayload, String> {
    git::file_diff(&repo, &file, staged).await.map_err(e)
}

// ---------------------------------------------------------------------------
// Staging and committing
// ---------------------------------------------------------------------------

#[tauri::command]
async fn stage(app: AppHandle, repo: String, paths: Vec<String>) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "paths": &paths });
    let res = git::stage(&repo, &paths).await.map_err(e);
    audit(&app, "stage", detail, res)
}

#[tauri::command]
async fn unstage(app: AppHandle, repo: String, paths: Vec<String>) -> Result<RepoState, String> {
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
) -> Result<RepoState, String> {
    let detail = serde_json::json!({
        "repo": &repo,
        "path": &path,
        "bytes": patch.len(),
        "reverse": reverse
    });
    let res = git::apply_patch(&repo, &path, &patch, reverse).await.map_err(e);
    audit(&app, "apply_patch", detail, res)
}

#[tauri::command]
async fn discard(app: AppHandle, repo: String, paths: Vec<String>) -> Result<RepoState, String> {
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
) -> Result<CommitResult, String> {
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
) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "checkout": checkout });
    let res = git::create_branch(&repo, &name, checkout).await.map_err(e);
    audit(&app, "create_branch", detail, res)
}

#[tauri::command]
async fn switch_branch(app: AppHandle, repo: String, name: String) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::switch_branch(&repo, &name).await.map_err(e);
    audit(&app, "switch_branch", detail, res)
}

#[tauri::command]
async fn delete_branch(app: AppHandle, repo: String, name: String) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::delete_branch(&repo, &name).await.map_err(e);
    audit(&app, "delete_branch", detail, res)
}

#[tauri::command]
async fn push(
    app: AppHandle,
    repo: String,
    remote: String,
    branch: String,
    set_upstream: bool,
) -> Result<RepoState, String> {
    let detail = serde_json::json!({
        "repo": &repo, "remote": &remote, "branch": &branch, "setUpstream": set_upstream
    });
    let res = git::push(&repo, &remote, &branch, set_upstream)
        .await
        .map_err(e);
    audit(&app, "push", detail, res)
}

#[tauri::command]
async fn pull(app: AppHandle, repo: String) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = git::pull(&repo).await.map_err(e);
    audit(&app, "pull", detail, res)
}

#[tauri::command]
async fn fetch(app: AppHandle, repo: String) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo });
    let res = git::fetch(&repo).await.map_err(e);
    audit(&app, "fetch", detail, res)
}

// ---------------------------------------------------------------------------
// Stash
// ---------------------------------------------------------------------------

#[tauri::command]
async fn stash_list(repo: String) -> Result<Vec<StashEntry>, String> {
    git::stash_list(&repo).await.map_err(e)
}

#[tauri::command]
async fn stash_push(
    app: AppHandle,
    repo: String,
    message: Option<String>,
) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "message": &message });
    let res = git::stash_push(&repo, message).await.map_err(e);
    audit(&app, "stash_push", detail, res)
}

#[tauri::command]
async fn stash_apply(app: AppHandle, repo: String, index: usize) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_apply(&repo, index).await.map_err(e);
    audit(&app, "stash_apply", detail, res)
}

#[tauri::command]
async fn stash_pop(app: AppHandle, repo: String, index: usize) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "index": index });
    let res = git::stash_pop(&repo, index).await.map_err(e);
    audit(&app, "stash_pop", detail, res)
}

#[tauri::command]
async fn stash_drop(app: AppHandle, repo: String, index: usize) -> Result<RepoState, String> {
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
    repo: String,
    use_staged: bool,
) -> Result<String, String> {
    let cfg = settings::llm_config(&app)?;
    agent::commit_message(&repo, use_staged, &cfg).await
}

#[tauri::command]
async fn generate_pr_description(
    app: AppHandle,
    repo: String,
    base: String,
    head: String,
) -> Result<PrDraft, String> {
    let cfg = settings::llm_config(&app)?;
    agent::pr_description(&repo, &base, &head, &cfg).await
}

#[tauri::command]
async fn generate_release_notes(
    app: AppHandle,
    repo: String,
    from_tag: Option<String>,
) -> Result<String, String> {
    let cfg = settings::llm_config(&app)?;
    agent::release_notes(&repo, from_tag, &cfg).await
}

#[tauri::command]
async fn plan(app: AppHandle, repo: String, intent: String) -> Result<Plan, String> {
    let cfg = settings::llm_config(&app)?;
    agent::plan(&repo, &intent, &cfg).await
}

#[tauri::command]
async fn execute_plan(
    app: AppHandle,
    repo: String,
    steps: Vec<PlannedStep>,
    allow_protected: bool,
) -> Result<PlanResult, String> {
    let result = agent::execute(&repo, &steps, allow_protected).await;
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
async fn list_prs(repo: String, state: String) -> Result<Vec<PullRequest>, String> {
    remote::list_prs(&repo, &state).await
}

#[tauri::command]
async fn create_pr(app: AppHandle, repo: String, spec: PrSpec) -> Result<PrRef, String> {
    let detail = serde_json::json!({
        "repo": &repo, "title": &spec.title, "base": &spec.base, "head": &spec.head
    });
    let res = remote::create_pr(&repo, spec).await;
    audit(&app, "create_pr", detail, res)
}

#[tauri::command]
async fn merge_pr(
    app: AppHandle,
    repo: String,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), String> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "strategy": format!("{strategy:?}"), "deleteBranch": delete_branch
    });
    let res = remote::merge_pr(&repo, number, strategy, delete_branch).await;
    audit(&app, "merge_pr", detail, res)
}

#[tauri::command]
async fn create_release(
    app: AppHandle,
    repo: String,
    spec: ReleaseSpec,
) -> Result<PrRef, String> {
    let detail = serde_json::json!({ "repo": &repo, "tag": &spec.tag });
    let res = remote::create_release(&repo, spec).await;
    audit(&app, "create_release", detail, res)
}

// ---------------------------------------------------------------------------
// Settings and audit
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_settings(app: AppHandle) -> settings::SettingsDto {
    settings::get(&app)
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    settings: settings::SettingsDto,
) -> Result<settings::SettingsDto, String> {
    // Keychain prompts are blocking: keep them off the main thread.
    tauri::async_runtime::spawn_blocking(move || settings::save(&app, settings))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
}

#[tauri::command]
async fn test_llm(base_url: String, model: String, api_key: String) -> Result<String, String> {
    let cfg = llm::LlmCfg {
        base_url,
        model,
        api_key,
    };
    let reply = llm::complete(
        &cfg,
        "You are a connectivity check.",
        "Reply with the single word: ready",
    )
    .await?;
    Ok(reply.chars().take(120).collect())
}

#[tauri::command]
fn audit_tail(app: AppHandle, limit: Option<usize>) -> Vec<audit::AuditEntry> {
    audit::tail(&app, limit.unwrap_or(100))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            open_repo,
            refresh,
            file_diff,
            stage,
            unstage,
            apply_patch,
            discard,
            commit,
            create_branch,
            switch_branch,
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
            generate_release_notes,
            plan,
            execute_plan,
            gh_status,
            list_prs,
            create_pr,
            merge_pr,
            create_release,
            get_settings,
            save_settings,
            test_llm,
            audit_tail
        ])
        .run(tauri::generate_context!())
        .expect("error while running myworkflow");
}
