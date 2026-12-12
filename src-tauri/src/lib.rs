mod agent;
mod agent_history;
mod audit;
mod auth;
pub mod commands;
mod config;
mod errors;
pub mod git;
pub mod github;
mod llm;
mod process;
mod release;
mod settings;
mod updater;
mod watch;

use commands::*;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(CloneControl::default())
        .manage(LlmControl::default())
        .manage(watch::RepoWatcher::default())
        .manage(updater::UpdaterState::default())
        .manage(ArtifactDownloadState::default())
        .manage(AssetDownloadState::default())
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
            open_repo_path,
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
            generate_pull_request_description,
            cancel_llm,
            cancel_git,
            generate_release_notes,
            plan,
            explain,
            execute_plan,
            load_agent_history,
            save_agent_history,
            clear_agent_history,
            clear_all_agent_history,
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
            github_owners,
            publish_repository,
            list_pull_requests,
            create_pull_request,
            merge_pull_request,
            create_release,
            actions_runs,
            actions_workflows,
            actions_run,
            actions_artifacts,
            actions_download_artifact,
            actions_download_logs,
            actions_cancel_download,
            actions_dispatch,
            actions_rerun_job,
            actions_pending_deployments,
            actions_review_deployments,
            actions_cancel,
            actions_rerun,
            actions_rerun_failed,
            publish_release,
            list_releases,
            release_by_tag,
            release_preview,
            release_apply,
            download_release_asset,
            cancel_release_download,
            pull_request_details,
            review_pull_request,
            set_pull_request_draft,
            set_pull_request_state,
            edit_pull_request,
            set_pull_request_auto_merge,
            show_main_window,
            diagnostics,
            github_remotes,
            github_repository_visibility,
            github_login_available,
            start_github_login,
            poll_github_login,
            save_github_token,
            clear_github_token,
            verify_github_token,
            github_account,
            github_session,
            github_rates,
            git_identity,
            set_git_identity,
            git_auth_info,
            git_auth_test,
            get_settings,
            save_settings,
            remove_recent_repo,
            clear_recent_repos,
            test_llm,
            list_llm_models,
            audit_tail
        ])
        .run(tauri::generate_context!())
        .expect("error while running Gitwright");
}
