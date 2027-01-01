pub mod commands;

use std::sync::Arc;

use repodock_app::AppServices;
use repodock_core::batch::BatchProgressEvent;
use repodock_core::traits::BatchEventSink;
use repodock_db::Database;
use tauri::{AppHandle, Emitter, Manager};

struct TauriEventSink {
    app: AppHandle,
}

impl BatchEventSink for TauriEventSink {
    fn emit_batch_progress(&self, event: BatchProgressEvent) {
        let _ = self.app.emit("batch://progress", event);
    }

    fn emit_repos_updated(&self) {
        let _ = self.app.emit("repo://updated", ());
    }

    fn emit_studio_repo_changed(&self, local_repo_id: &str) {
        let _ = self.app.emit("repo://studio-changed", local_repo_id);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| {
                    dirs::data_local_dir()
                        .unwrap_or_else(|| std::env::temp_dir())
                        .join("repodock")
                });
            let db_path = data_dir.join("repodock.sqlite");
            let db = Database::open_file(&db_path)
                .expect("Failed to initialize RepoDock SQLite database");
            let sink = Arc::new(TauriEventSink {
                app: app.handle().clone(),
            });
            let services = AppServices::new(db, Some(sink));
            let _ = services.ensure_seed_defaults();
            app.manage(services);
            #[cfg(not(target_os = "macos"))]
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_decorations(false);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::query_repositories,
            commands::get_sidebar_counts,
            commands::list_collections,
            commands::save_collection,
            commands::delete_collection,
            commands::assign_collection_items,
            commands::remove_collection_items,
            commands::list_tags,
            commands::create_tag,
            commands::delete_tag,
            commands::set_repo_tags,
            commands::create_local_repo,
            commands::import_local_repos,
            commands::scan_directory_preview,
            commands::refresh_local_repo,
            commands::rename_local_repo,
            commands::move_local_repo,
            commands::relocate_local_repo,
            commands::auto_relocate_repos,
            commands::remove_repository,
            commands::toggle_favorite,
            commands::set_repo_group,
            commands::preflight_batch_action,
            commands::enqueue_batch_action,
            commands::list_batch_jobs,
            commands::get_batch_job_detail,
            commands::cancel_batch_job,
            commands::retry_failed_batch_job,
            commands::get_studio_snapshot,
            commands::get_studio_diff,
            commands::manage_repo_remote,
            commands::set_repo_git_config,
            commands::fetch_single_repo,
            commands::list_accounts,
            commands::login_github_pat,
            commands::detect_gh_cli_accounts,
            commands::import_gh_cli_account,
            commands::start_github_device_flow,
            commands::poll_github_device_flow,
            commands::logout_account,
            commands::sync_github_account,
            commands::sync_all_github_accounts,
            commands::list_github_orgs,
            commands::create_remote_repo,
            commands::update_remote_repo,
            commands::replace_remote_topics,
            commands::fork_remote_repo,
            commands::transfer_remote_repo,
            commands::list_remote_collaborators,
            commands::upsert_remote_collaborator,
            commands::remove_remote_collaborator,
            commands::list_remote_local_clones,
            commands::clone_remote_repo,
            commands::publish_local_repo,
            commands::sync_renamed_remote_url,
            commands::set_active_studio_watch,
            commands::sweep_background_repos,
            commands::studio_stage_files,
            commands::studio_stage_all,
            commands::studio_unstage_files,
            commands::studio_unstage_all,
            commands::studio_discard_files,
            commands::studio_apply_line_patch,
            commands::studio_commit,
            commands::studio_undo_last_commit,
            commands::studio_revert_commit,
            commands::studio_get_commit_detail,
            commands::studio_get_commit_file_diff,
            commands::studio_manage_branch,
            commands::studio_compare_branches,
            commands::studio_pull,
            commands::studio_push,
            commands::studio_history_rewrite,
            commands::studio_inspect_conflict,
            commands::studio_resolve_conflict,
            commands::studio_list_stashes,
            commands::studio_get_stash_diff,
            commands::studio_manage_stash,
            commands::studio_list_submodules,
            commands::studio_update_submodules,
            commands::studio_inspect_lfs,
            commands::studio_lfs_pull,
            commands::studio_diagnose_locks,
            commands::studio_clear_stale_locks,
            commands::studio_list_pull_requests,
            commands::studio_create_pull_request,
            commands::studio_checkout_pull_request,
            commands::get_app_settings,
            commands::update_app_settings,
            commands::reset_app_settings,
            commands::get_global_git_identity,
            commands::set_global_git_identity,
            commands::list_git_profiles,
            commands::save_git_profile,
            commands::delete_git_profile,
            commands::apply_git_profile_to_repos,
            commands::verify_account_health,
            commands::get_workspace_diagnostics,
            commands::clear_finished_batch_jobs,
            commands::check_app_update,
            commands::open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RepoDock application");
}
