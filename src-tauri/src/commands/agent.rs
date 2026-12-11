//! Agent plan/execute and text generation commands.
use tauri::ipc::Channel;
use tauri::AppHandle;

use crate::agent as core_agent;
use crate::agent::{ChatTurn, Plan, PlanResult, PlannedStep, PullRequestDraft};
use crate::audit as audit_log;
use crate::errors::ApiError;
use crate::settings;

use super::e;
use super::repository::{begin_llm, end_llm, LlmControl};

// ---------------------------------------------------------------------------
// Agent and text generation
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn load_agent_history(
    app: AppHandle,
    repo: String,
) -> Result<Vec<serde_json::Value>, ApiError> {
    if !settings::agent_history_enabled(&app) {
        return Ok(Vec::new());
    }
    crate::agent_history::load(&app, &repo).map_err(e)
}

#[tauri::command]
pub fn save_agent_history(
    app: AppHandle,
    repo: String,
    messages: Vec<serde_json::Value>,
) -> Result<(), ApiError> {
    if !settings::agent_history_enabled(&app) {
        return Ok(());
    }
    crate::agent_history::save(&app, &repo, messages).map_err(e)
}

#[tauri::command]
pub fn clear_agent_history(app: AppHandle, repo: String) -> Result<(), ApiError> {
    crate::agent_history::clear(&app, &repo).map_err(e)
}

#[tauri::command]
pub fn clear_all_agent_history(app: AppHandle) -> Result<u32, ApiError> {
    crate::agent_history::clear_all(&app).map_err(e)
}

#[tauri::command]
pub async fn generate_commit_message(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    use_staged: bool,
    on_delta: Channel<String>,
) -> Result<String, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = core_agent::commit_message(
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
pub async fn generate_pull_request_description(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    base: String,
    head: String,
    on_delta: Channel<String>,
) -> Result<PullRequestDraft, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = core_agent::pr_description(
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
pub async fn generate_release_notes(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    from_tag: Option<String>,
    on_delta: Channel<String>,
) -> Result<String, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let cancel = begin_llm(&control);
    let result = core_agent::release_notes(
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
pub async fn plan(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    intent: String,
    history: Option<Vec<ChatTurn>>,
    on_delta: Channel<String>,
) -> Result<Plan, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let github = if settings::agent_github_context_enabled(&app) {
        Some(crate::github::agent_context::build(&app, &repo).await)
    } else {
        None
    };
    let cancel = begin_llm(&control);
    let result = core_agent::plan(
        &repo,
        &intent,
        history.unwrap_or_default().as_slice(),
        github.as_deref(),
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
pub async fn explain(
    app: AppHandle,
    control: tauri::State<'_, LlmControl>,
    repo: String,
    question: String,
    history: Option<Vec<ChatTurn>>,
    on_delta: Channel<String>,
) -> Result<String, ApiError> {
    let cfg = settings::llm_config(&app)?;
    let github = if settings::agent_github_context_enabled(&app) {
        Some(crate::github::agent_context::build(&app, &repo).await)
    } else {
        None
    };
    let cancel = begin_llm(&control);
    let result = core_agent::explain(
        &repo,
        &question,
        history.unwrap_or_default().as_slice(),
        github.as_deref(),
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
pub async fn execute_plan(
    app: AppHandle,
    repo: String,
    steps: Vec<PlannedStep>,
    allow_protected: bool,
    allow_publish: bool,
) -> Result<PlanResult, ApiError> {
    let result =
        core_agent::execute(&repo, &steps, allow_protected, allow_publish, Some(&app)).await;
    let detail = serde_json::json!({
        "repo": &repo,
        "steps": steps.len(),
        "allowProtected": allow_protected,
        "allowPublish": allow_publish,
        "log": result.log
    });
    audit_log::record(
        &app,
        "execute_plan",
        &detail.to_string(),
        result.error.is_none(),
        result.error.as_deref(),
    );
    Ok(result)
}
