mod agent;
mod audit;
mod auth;
mod git;
mod llm;
mod remote;
mod settings;

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use agent::{ChatTurn, Plan, PlanResult, PlannedStep, PrDraft};
use git::{
    BlameResult, CommitResult, CompareResult, DiffPayload, ReflogEntry, RemoteInfo, RepoState,
    StashEntry, TagInfo,
};
use remote::{GhStatus, MergeStrategy, PrDetails, PrRef, PrSpec, PullRequest, ReleaseSpec};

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

/// Cancellation flag for the clone that is currently running, if any.
#[derive(Default)]
struct CloneControl(std::sync::Mutex<Option<Arc<AtomicBool>>>);

#[tauri::command]
async fn clone_repo(
    app: AppHandle,
    control: tauri::State<'_, CloneControl>,
    url: String,
    destination: String,
    depth: Option<u32>,
    branch: Option<String>,
    on_progress: Channel<String>,
) -> Result<RepoState, String> {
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
async fn remote_branches(url: String) -> Result<Vec<git::RemoteBranch>, String> {
    git::remote_branches(&url).await.map_err(e)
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
    let res = git::apply_patch(&repo, &path, &patch, reverse)
        .await
        .map_err(e);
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
    let cfg = settings::llm_config_fast(&app)?;
    agent::commit_message(&repo, use_staged, &cfg).await
}

#[tauri::command]
async fn generate_pr_description(
    app: AppHandle,
    repo: String,
    base: String,
    head: String,
) -> Result<PrDraft, String> {
    let cfg = settings::llm_config_fast(&app)?;
    agent::pr_description(&repo, &base, &head, &cfg).await
}

#[tauri::command]
async fn generate_release_notes(
    app: AppHandle,
    repo: String,
    from_tag: Option<String>,
) -> Result<String, String> {
    let cfg = settings::llm_config_fast(&app)?;
    agent::release_notes(&repo, from_tag, &cfg).await
}

#[tauri::command]
async fn plan(
    app: AppHandle,
    repo: String,
    intent: String,
    history: Option<Vec<ChatTurn>>,
) -> Result<Plan, String> {
    let cfg = settings::llm_config(&app)?;
    agent::plan(&repo, &intent, history.unwrap_or_default().as_slice(), &cfg).await
}

#[tauri::command]
async fn explain(
    app: AppHandle,
    repo: String,
    question: String,
    history: Option<Vec<ChatTurn>>,
) -> Result<String, String> {
    let cfg = settings::llm_config(&app)?;
    agent::explain(
        &repo,
        &question,
        history.unwrap_or_default().as_slice(),
        &cfg,
    )
    .await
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
async fn create_release(app: AppHandle, repo: String, spec: ReleaseSpec) -> Result<PrRef, String> {
    let detail = serde_json::json!({ "repo": &repo, "tag": &spec.tag });
    let res = remote::create_release(&repo, spec).await;
    audit(&app, "create_release", detail, res)
}

#[tauri::command]
async fn pr_details(repo: String, number: u64) -> Result<PrDetails, String> {
    remote::pr_details(&repo, number).await
}

#[tauri::command]
async fn review_pr(
    app: AppHandle,
    repo: String,
    number: u64,
    verdict: String,
    body: String,
) -> Result<(), String> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "verdict": &verdict, "bodyBytes": body.len()
    });
    let res = remote::review_pr(&repo, number, &verdict, &body).await;
    audit(&app, "review_pr", detail, res)
}

#[tauri::command]
async fn set_pr_draft(
    app: AppHandle,
    repo: String,
    number: u64,
    draft: bool,
) -> Result<(), String> {
    let detail = serde_json::json!({ "repo": &repo, "number": number, "draft": draft });
    let res = remote::set_pr_draft(&repo, number, draft).await;
    audit(&app, "set_pr_draft", detail, res)
}

#[tauri::command]
async fn set_pr_state(
    app: AppHandle,
    repo: String,
    number: u64,
    action: String,
) -> Result<(), String> {
    let detail = serde_json::json!({ "repo": &repo, "number": number, "action": &action });
    let res = remote::set_pr_state(&repo, number, &action).await;
    audit(&app, "set_pr_state", detail, res)
}

#[tauri::command]
async fn edit_pr(
    app: AppHandle,
    repo: String,
    number: u64,
    title: Option<String>,
    body: Option<String>,
) -> Result<(), String> {
    let detail = serde_json::json!({ "repo": &repo, "number": number });
    let res = remote::edit_pr(&repo, number, title, body).await;
    audit(&app, "edit_pr", detail, res)
}

#[tauri::command]
async fn set_auto_merge(
    app: AppHandle,
    repo: String,
    number: u64,
    strategy: MergeStrategy,
    enabled: bool,
) -> Result<(), String> {
    let detail = serde_json::json!({
        "repo": &repo, "number": number, "strategy": format!("{strategy:?}"), "enabled": enabled
    });
    let res = remote::set_auto_merge(&repo, number, strategy, enabled).await;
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
}

fn tool_version(command: &str) -> String {
    std::process::Command::new(command)
        .arg("--version")
        .output()
        .ok()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|line| !line.is_empty())
        .unwrap_or_else(|| "not found".to_string())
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
async fn git_auth_test(url: String) -> Result<auth::AuthTest, String> {
    auth::test(&url).await
}

#[tauri::command]
fn diagnostics() -> DiagnosticsInfo {
    DiagnosticsInfo {
        app: env!("CARGO_PKG_VERSION").to_string(),
        git: tool_version("git"),
        gh: tool_version("gh"),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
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

// ---------------------------------------------------------------------------
// History tools: reflog, tags, remotes, compare, file history, search
// ---------------------------------------------------------------------------

#[tauri::command]
async fn reflog(repo: String, limit: Option<usize>) -> Result<Vec<ReflogEntry>, String> {
    git::reflog(&repo, limit.unwrap_or(60)).await.map_err(e)
}

#[tauri::command]
async fn undo_last_commit(
    app: AppHandle,
    repo: String,
    confirm: bool,
) -> Result<RepoState, String> {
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
) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "oid": &oid });
    let res = git::branch_from(&repo, &name, &oid).await.map_err(e);
    audit(&app, "branch_from", detail, res)
}

#[tauri::command]
async fn list_tags(repo: String) -> Result<Vec<TagInfo>, String> {
    git::tags(&repo).await.map_err(e)
}

#[tauri::command]
async fn create_tag(
    app: AppHandle,
    repo: String,
    name: String,
    message: Option<String>,
    target: Option<String>,
) -> Result<RepoState, String> {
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
) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name, "confirm": confirm });
    let res = git::delete_tag(&repo, &name, confirm).await.map_err(e);
    audit(&app, "delete_tag", detail, res)
}

#[tauri::command]
async fn list_remotes(repo: String) -> Result<Vec<RemoteInfo>, String> {
    git::remotes(&repo).await.map_err(e)
}

#[tauri::command]
async fn remote_add(
    app: AppHandle,
    repo: String,
    name: String,
    url: String,
) -> Result<RepoState, String> {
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
) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_set_url(&repo, &name, &url).await.map_err(e);
    audit(&app, "remote_set_url", detail, res)
}

#[tauri::command]
async fn remote_remove(app: AppHandle, repo: String, name: String) -> Result<RepoState, String> {
    let detail = serde_json::json!({ "repo": &repo, "name": &name });
    let res = git::remote_remove(&repo, &name).await.map_err(e);
    audit(&app, "remote_remove", detail, res)
}

#[tauri::command]
async fn compare_branches(
    repo: String,
    base: String,
    head: String,
) -> Result<CompareResult, String> {
    git::compare(&repo, &base, &head).await.map_err(e)
}

#[tauri::command]
async fn file_history(
    repo: String,
    path: String,
    limit: Option<usize>,
) -> Result<Vec<git::CommitInfo>, String> {
    git::file_history(&repo, &path, limit.unwrap_or(50))
        .await
        .map_err(e)
}

#[tauri::command]
async fn commit_details(repo: String, oid: String) -> Result<git::CommitDetails, String> {
    git::commit_details(&repo, &oid).await.map_err(e)
}

#[tauri::command]
async fn commit_file_diff(repo: String, oid: String, path: String) -> Result<DiffPayload, String> {
    git::commit_file_diff(&repo, &oid, &path).await.map_err(e)
}

#[tauri::command]
async fn blame(repo: String, path: String, rev: Option<String>) -> Result<BlameResult, String> {
    git::blame(&repo, &path, rev).await.map_err(e)
}

#[tauri::command]
async fn search_commits(
    repo: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<git::CommitInfo>, String> {
    git::search_commits(&repo, &query, limit.unwrap_or(50))
        .await
        .map_err(e)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(CloneControl::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            open_repo,
            clone_repo,
            cancel_clone,
            remote_branches,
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
            gh_status,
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
            git_auth_info,
            git_auth_test,
            get_settings,
            save_settings,
            test_llm,
            audit_tail
        ])
        .run(tauri::generate_context!())
        .expect("error while running Gitwright");
}
