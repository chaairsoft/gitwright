mod agent;
mod git;
mod llm;
mod remote;
mod settings;

use tauri::AppHandle;

use agent::{Plan, PlanResult, PlannedStep};
use git::{CommitResult, DiffPayload, RepoState};
use remote::{GhStatus, MergeStrategy, PrRef, PrSpec, PullRequest, ReleaseSpec};

fn e(err: impl ToString) -> String {
    err.to_string()
}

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

#[tauri::command]
async fn stage(repo: String, paths: Vec<String>) -> Result<RepoState, String> {
    git::stage(&repo, &paths).await.map_err(e)
}

#[tauri::command]
async fn unstage(repo: String, paths: Vec<String>) -> Result<RepoState, String> {
    git::unstage(&repo, &paths).await.map_err(e)
}

#[tauri::command]
async fn commit(
    repo: String,
    message: String,
    amend: bool,
    override_protected: bool,
) -> Result<CommitResult, String> {
    git::commit(&repo, &message, amend, override_protected)
        .await
        .map_err(e)
}

#[tauri::command]
async fn create_branch(repo: String, name: String, checkout: bool) -> Result<RepoState, String> {
    git::create_branch(&repo, &name, checkout).await.map_err(e)
}

#[tauri::command]
async fn switch_branch(repo: String, name: String) -> Result<RepoState, String> {
    git::switch_branch(&repo, &name).await.map_err(e)
}

#[tauri::command]
async fn delete_branch(repo: String, name: String) -> Result<RepoState, String> {
    git::delete_branch(&repo, &name).await.map_err(e)
}

#[tauri::command]
async fn push(
    repo: String,
    remote: String,
    branch: String,
    set_upstream: bool,
) -> Result<RepoState, String> {
    git::push(&repo, &remote, &branch, set_upstream)
        .await
        .map_err(e)
}

#[tauri::command]
async fn pull(repo: String) -> Result<RepoState, String> {
    git::pull(&repo).await.map_err(e)
}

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
async fn plan(app: AppHandle, repo: String, intent: String) -> Result<Plan, String> {
    let cfg = settings::llm_config(&app)?;
    agent::plan(&repo, &intent, &cfg).await
}

#[tauri::command]
async fn execute_plan(
    repo: String,
    steps: Vec<PlannedStep>,
    allow_protected: bool,
) -> Result<PlanResult, String> {
    Ok(agent::execute(&repo, &steps, allow_protected).await)
}

#[tauri::command]
fn get_settings(app: AppHandle) -> settings::SettingsDto {
    settings::get(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: settings::SettingsDto) -> Result<settings::SettingsDto, String> {
    settings::save(&app, settings)
}

#[tauri::command]
async fn test_llm(base_url: String, model: String, api_key: String) -> Result<String, String> {
    let cfg = llm::LlmCfg {
        base_url,
        model,
        api_key,
    };
    let reply = llm::complete(&cfg, "You are a connectivity check.", "Reply with the single word: ready").await?;
    Ok(reply.chars().take(120).collect())
}

#[tauri::command]
async fn gh_status(repo: String) -> GhStatus {
    remote::status(&repo).await
}

#[tauri::command]
async fn list_prs(repo: String, state: String) -> Result<Vec<PullRequest>, String> {
    remote::list_prs(&repo, &state).await
}

#[tauri::command]
async fn create_pr(repo: String, spec: PrSpec) -> Result<PrRef, String> {
    remote::create_pr(&repo, spec).await
}

#[tauri::command]
async fn merge_pr(
    repo: String,
    number: u64,
    strategy: MergeStrategy,
    delete_branch: bool,
) -> Result<(), String> {
    remote::merge_pr(&repo, number, strategy, delete_branch).await
}

#[tauri::command]
async fn create_release(repo: String, spec: ReleaseSpec) -> Result<PrRef, String> {
    remote::create_release(&repo, spec).await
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
            commit,
            create_branch,
            switch_branch,
            delete_branch,
            push,
            pull,
            generate_commit_message,
            plan,
            execute_plan,
            get_settings,
            save_settings,
            test_llm,
            gh_status,
            list_prs,
            create_pr,
            merge_pr,
            create_release
        ])
        .run(tauri::generate_context!())
        .expect("error while running myworkflow");
}
