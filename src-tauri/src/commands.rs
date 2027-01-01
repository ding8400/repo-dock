use std::path::PathBuf;

use repodock_app::AppServices;
use repodock_core::batch::{BatchActionSpec, BatchJob, BatchJobDetail, BatchPreflightReport};
use repodock_core::filters::RepositoryQuery;
use repodock_core::models::{
    Account, AccountHealthStatus, AccountSyncReport, AppSettings, AutoRelocateOutcome,
    BranchAction, BranchCompareResult, CloneRemoteRepoInput, Collaborator, Collection,
    CollectionKind, CommitDetail, CommitInput, CommitSummary, ConflictResolutionStrategy,
    ConflictedFileDetail, CreatePullRequestInput, CreateRemoteRepoInput, DeviceFlowInitResponse,
    DeviceFlowPollStatus, DiscoveredRepository, GhCliDetectedAccount, GitAuthorProfile, GitHubOrg,
    GlobalGitIdentity, HistoryOpOutcome, HistoryRewriteAction, LfsStatusInfo, LinePatchRequest,
    LocalRepository, ParsedDiff, PublishLocalRepoInput, PullRequestSummary, PullStrategy,
    RemoteMutation, RemoteRepository, RepoLockInfo, RepoRemovalAction, RepoStudioSnapshot,
    SaveGitAuthorProfileInput, SidebarCounts, StashAction, StashEntry, SubmoduleInfo, Tag,
    UndoCommitOutcome, UnifiedRepositoryEntry, UpdateCheckResult, UpdateRemoteRepoInput,
    WorkspaceDiagnostics,
};
use tauri::State;

fn map_err(err: repodock_core::error::AppError) -> String {
    err.to_string()
}

#[tauri::command]
pub fn query_repositories(
    state: State<'_, AppServices>,
    query: RepositoryQuery,
) -> Result<Vec<UnifiedRepositoryEntry>, String> {
    state.repos.query(&query).map_err(map_err)
}

#[tauri::command]
pub fn get_sidebar_counts(state: State<'_, AppServices>) -> Result<SidebarCounts, String> {
    state.repos.sidebar_counts().map_err(map_err)
}

#[tauri::command]
pub fn list_collections(state: State<'_, AppServices>) -> Result<Vec<Collection>, String> {
    state.collections.list_collections().map_err(map_err)
}

#[tauri::command]
pub fn save_collection(
    state: State<'_, AppServices>,
    id: Option<String>,
    name: String,
    kind: CollectionKind,
    icon: Option<String>,
    sort_order: Option<i64>,
    smart_rule_json: Option<String>,
) -> Result<Collection, String> {
    state
        .collections
        .save_collection(
            id.as_deref(),
            &name,
            kind,
            icon.as_deref(),
            sort_order,
            smart_rule_json.as_deref(),
        )
        .map_err(map_err)
}

#[tauri::command]
pub fn delete_collection(state: State<'_, AppServices>, id: String) -> Result<(), String> {
    state.collections.delete_collection(&id).map_err(map_err)
}

#[tauri::command]
pub fn assign_collection_items(
    state: State<'_, AppServices>,
    collection_id: String,
    target_type: String,
    target_ids: Vec<String>,
) -> Result<(), String> {
    state
        .collections
        .assign_items(&collection_id, &target_type, &target_ids)
        .map_err(map_err)
}

#[tauri::command]
pub fn remove_collection_items(
    state: State<'_, AppServices>,
    collection_id: String,
    target_type: String,
    target_ids: Vec<String>,
) -> Result<(), String> {
    state
        .collections
        .remove_items(&collection_id, &target_type, &target_ids)
        .map_err(map_err)
}

#[tauri::command]
pub fn list_tags(state: State<'_, AppServices>) -> Result<Vec<Tag>, String> {
    state.collections.list_tags().map_err(map_err)
}

#[tauri::command]
pub fn create_tag(
    state: State<'_, AppServices>,
    name: String,
    color: Option<String>,
) -> Result<Tag, String> {
    state
        .collections
        .create_tag(&name, color.as_deref())
        .map_err(map_err)
}

#[tauri::command]
pub fn delete_tag(state: State<'_, AppServices>, id: String) -> Result<(), String> {
    state.collections.delete_tag(&id).map_err(map_err)
}

#[tauri::command]
pub fn set_repo_tags(
    state: State<'_, AppServices>,
    target_type: String,
    target_id: String,
    tag_ids: Vec<String>,
    replace: bool,
) -> Result<(), String> {
    state
        .collections
        .set_entity_tags(&target_type, &target_id, &tag_ids, replace)
        .map_err(map_err)
}

#[tauri::command]
pub async fn create_local_repo(
    state: State<'_, AppServices>,
    parent_dir: String,
    name: String,
    default_branch: String,
    group_name: Option<String>,
) -> Result<LocalRepository, String> {
    state
        .repos
        .create_local_repo(
            &PathBuf::from(parent_dir),
            &name,
            &default_branch,
            group_name.as_deref(),
        )
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn import_local_repos(
    state: State<'_, AppServices>,
    paths: Vec<String>,
    group_name: Option<String>,
) -> Result<Vec<LocalRepository>, String> {
    let mut imported = Vec::new();
    for p in paths {
        let repo = state
            .repos
            .import_local_repo(&PathBuf::from(p), group_name.as_deref())
            .await
            .map_err(map_err)?;
        imported.push(repo);
    }
    Ok(imported)
}

#[tauri::command]
pub async fn scan_directory_preview(
    state: State<'_, AppServices>,
    roots: Vec<String>,
    max_depth: Option<usize>,
) -> Result<Vec<DiscoveredRepository>, String> {
    let paths: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
    state
        .repos
        .preview_scan_directory(&paths, max_depth.unwrap_or(5))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn refresh_local_repo(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<LocalRepository, String> {
    state
        .repos
        .refresh_repo_status(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn rename_local_repo(
    state: State<'_, AppServices>,
    local_repo_id: String,
    new_folder_name: String,
) -> Result<LocalRepository, String> {
    state
        .repos
        .rename_local_repo(&local_repo_id, &new_folder_name)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn move_local_repo(
    state: State<'_, AppServices>,
    local_repo_id: String,
    target_parent_dir: String,
) -> Result<LocalRepository, String> {
    state
        .repos
        .move_local_repo(&local_repo_id, &PathBuf::from(target_parent_dir))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn relocate_local_repo(
    state: State<'_, AppServices>,
    local_repo_id: String,
    new_path: String,
) -> Result<LocalRepository, String> {
    state
        .repos
        .relocate_missing_repo(&local_repo_id, &PathBuf::from(new_path))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn auto_relocate_repos(
    state: State<'_, AppServices>,
    search_roots: Vec<String>,
    max_depth: Option<usize>,
) -> Result<AutoRelocateOutcome, String> {
    let paths: Vec<PathBuf> = search_roots.into_iter().map(PathBuf::from).collect();
    state
        .repos
        .auto_relocate_missing_repos(&paths, max_depth.unwrap_or(5))
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn remove_repository(
    state: State<'_, AppServices>,
    action: RepoRemovalAction,
) -> Result<(), String> {
    state.repos.execute_removal(action).await.map_err(map_err)
}

#[tauri::command]
pub fn toggle_favorite(
    state: State<'_, AppServices>,
    local_repo_id: String,
    is_favorite: bool,
) -> Result<(), String> {
    state
        .repos
        .toggle_favorite(&local_repo_id, is_favorite)
        .map_err(map_err)
}

#[tauri::command]
pub fn set_repo_group(
    state: State<'_, AppServices>,
    local_repo_id: String,
    group_name: Option<String>,
) -> Result<(), String> {
    state
        .repos
        .set_group(&local_repo_id, group_name.as_deref())
        .map_err(map_err)
}

#[tauri::command]
pub async fn preflight_batch_action(
    state: State<'_, AppServices>,
    spec: BatchActionSpec,
) -> Result<BatchPreflightReport, String> {
    state.batch.preflight(&spec).await.map_err(map_err)
}

#[tauri::command]
pub async fn enqueue_batch_action(
    state: State<'_, AppServices>,
    spec: BatchActionSpec,
) -> Result<String, String> {
    state.batch.enqueue(spec).await.map_err(map_err)
}

#[tauri::command]
pub fn list_batch_jobs(
    state: State<'_, AppServices>,
    limit: Option<i64>,
) -> Result<Vec<BatchJob>, String> {
    state
        .batch
        .list_jobs(limit.unwrap_or(40))
        .map_err(map_err)
}

#[tauri::command]
pub fn get_batch_job_detail(
    state: State<'_, AppServices>,
    job_id: String,
) -> Result<Option<BatchJobDetail>, String> {
    state.batch.get_job_detail(&job_id).map_err(map_err)
}

#[tauri::command]
pub fn cancel_batch_job(state: State<'_, AppServices>, job_id: String) -> Result<(), String> {
    state.batch.cancel(&job_id).map_err(map_err)
}

#[tauri::command]
pub async fn retry_failed_batch_job(
    state: State<'_, AppServices>,
    job_id: String,
) -> Result<String, String> {
    state.batch.retry_failed(&job_id).await.map_err(map_err)
}

#[tauri::command]
pub async fn get_studio_snapshot(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .get_studio_snapshot(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn get_studio_diff(
    state: State<'_, AppServices>,
    local_repo_id: String,
    file_path: String,
    staged: bool,
) -> Result<ParsedDiff, String> {
    state
        .repos
        .get_studio_diff(&local_repo_id, &file_path, staged)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn manage_repo_remote(
    state: State<'_, AppServices>,
    local_repo_id: String,
    mutation: RemoteMutation,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .manage_local_remote(&local_repo_id, mutation)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn set_repo_git_config(
    state: State<'_, AppServices>,
    local_repo_id: String,
    key: String,
    value: String,
) -> Result<(), String> {
    state
        .repos
        .set_local_git_config(&local_repo_id, &key, &value)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn fetch_single_repo(
    state: State<'_, AppServices>,
    local_repo_id: String,
    remote_name: Option<String>,
) -> Result<String, String> {
    state
        .repos
        .fetch_single_repo(&local_repo_id, remote_name.as_deref())
        .await
        .map_err(map_err)
}

// --- Phase 2: Multi-Account Authentication & GitHub Remote Management ---

#[tauri::command]
pub fn list_accounts(state: State<'_, AppServices>) -> Result<Vec<Account>, String> {
    state.accounts.list_accounts().map_err(map_err)
}

#[tauri::command]
pub async fn login_github_pat(
    state: State<'_, AppServices>,
    host: String,
    token: String,
) -> Result<Account, String> {
    state.accounts.login_with_pat(&host, &token).await.map_err(map_err)
}

#[tauri::command]
pub async fn detect_gh_cli_accounts(
    state: State<'_, AppServices>,
) -> Result<Vec<GhCliDetectedAccount>, String> {
    Ok(state.accounts.detect_gh_accounts().await)
}

#[tauri::command]
pub async fn import_gh_cli_account(
    state: State<'_, AppServices>,
    host: String,
) -> Result<Account, String> {
    state.accounts.import_from_gh_cli(&host).await.map_err(map_err)
}

#[tauri::command]
pub async fn start_github_device_flow(
    state: State<'_, AppServices>,
    host: String,
    client_id: String,
) -> Result<DeviceFlowInitResponse, String> {
    state
        .accounts
        .start_device_flow(&host, &client_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn poll_github_device_flow(
    state: State<'_, AppServices>,
    host: String,
    client_id: String,
    device_code: String,
) -> Result<DeviceFlowPollStatus, String> {
    state
        .accounts
        .poll_device_flow(&host, &client_id, &device_code)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub fn logout_account(state: State<'_, AppServices>, account_id: String) -> Result<(), String> {
    state.accounts.logout_account(&account_id).map_err(map_err)
}

#[tauri::command]
pub async fn sync_github_account(
    state: State<'_, AppServices>,
    account_id: String,
) -> Result<AccountSyncReport, String> {
    state.remotes.sync_account_repos(&account_id).await.map_err(map_err)
}

#[tauri::command]
pub async fn sync_all_github_accounts(
    state: State<'_, AppServices>,
) -> Result<Vec<AccountSyncReport>, String> {
    state.remotes.sync_all_accounts().await.map_err(map_err)
}

#[tauri::command]
pub async fn list_github_orgs(
    state: State<'_, AppServices>,
    account_id: String,
) -> Result<Vec<GitHubOrg>, String> {
    state.remotes.list_orgs(&account_id).await.map_err(map_err)
}

#[tauri::command]
pub async fn create_remote_repo(
    state: State<'_, AppServices>,
    input: CreateRemoteRepoInput,
) -> Result<RemoteRepository, String> {
    state.remotes.create_remote_repo(&input).await.map_err(map_err)
}

#[tauri::command]
pub async fn update_remote_repo(
    state: State<'_, AppServices>,
    remote_repo_id: String,
    patch: UpdateRemoteRepoInput,
) -> Result<RemoteRepository, String> {
    state
        .remotes
        .update_remote_repo(&remote_repo_id, &patch)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn replace_remote_topics(
    state: State<'_, AppServices>,
    remote_repo_id: String,
    topics: Vec<String>,
) -> Result<RemoteRepository, String> {
    state
        .remotes
        .replace_topics(&remote_repo_id, &topics)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn fork_remote_repo(
    state: State<'_, AppServices>,
    remote_repo_id: String,
    target_org: Option<String>,
) -> Result<RemoteRepository, String> {
    state
        .remotes
        .fork_remote_repo(&remote_repo_id, target_org.as_deref())
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn transfer_remote_repo(
    state: State<'_, AppServices>,
    remote_repo_id: String,
    new_owner: String,
    confirmed_full_name: String,
) -> Result<RemoteRepository, String> {
    state
        .remotes
        .transfer_remote_repo(&remote_repo_id, &new_owner, &confirmed_full_name)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn list_remote_collaborators(
    state: State<'_, AppServices>,
    remote_repo_id: String,
) -> Result<Vec<Collaborator>, String> {
    state
        .remotes
        .list_collaborators(&remote_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn upsert_remote_collaborator(
    state: State<'_, AppServices>,
    remote_repo_id: String,
    username: String,
    permission: String,
) -> Result<(), String> {
    state
        .remotes
        .upsert_collaborator(&remote_repo_id, &username, &permission)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn remove_remote_collaborator(
    state: State<'_, AppServices>,
    remote_repo_id: String,
    username: String,
) -> Result<(), String> {
    state
        .remotes
        .remove_collaborator(&remote_repo_id, &username)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub fn list_remote_local_clones(
    state: State<'_, AppServices>,
    remote_repo_id: String,
) -> Result<Vec<LocalRepository>, String> {
    state.remotes.list_local_clones(&remote_repo_id).map_err(map_err)
}

#[tauri::command]
pub async fn clone_remote_repo(
    state: State<'_, AppServices>,
    input: CloneRemoteRepoInput,
) -> Result<LocalRepository, String> {
    state
        .repos
        .clone_remote_repo(&input, tokio_util::sync::CancellationToken::new())
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn publish_local_repo(
    state: State<'_, AppServices>,
    input: PublishLocalRepoInput,
) -> Result<UnifiedRepositoryEntry, String> {
    state
        .repos
        .publish_local_repo(&input, tokio_util::sync::CancellationToken::new())
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn sync_renamed_remote_url(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<LocalRepository, String> {
    state
        .repos
        .sync_local_remote_url_with_linked_remote(&local_repo_id)
        .await
        .map_err(map_err)
}

// --- Phase 3/4: Tiered Watcher & Full Single-Repo Version Control Studio ---

#[tauri::command]
pub async fn set_active_studio_watch(
    state: State<'_, AppServices>,
    local_repo_id: Option<String>,
) -> Result<(), String> {
    state
        .watch
        .set_active_studio_repo(local_repo_id)
        .map_err(map_err)
}

#[tauri::command]
pub async fn sweep_background_repos(state: State<'_, AppServices>) -> Result<usize, String> {
    state.watch.sweep_background_repos().await.map_err(map_err)
}

#[tauri::command]
pub async fn studio_stage_files(
    state: State<'_, AppServices>,
    local_repo_id: String,
    paths: Vec<String>,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_stage_files(&local_repo_id, &paths)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_stage_all(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_stage_all(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_unstage_files(
    state: State<'_, AppServices>,
    local_repo_id: String,
    paths: Vec<String>,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_unstage_files(&local_repo_id, &paths)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_unstage_all(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_unstage_all(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_discard_files(
    state: State<'_, AppServices>,
    local_repo_id: String,
    tracked_paths: Vec<String>,
    untracked_paths: Vec<String>,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_discard_files(&local_repo_id, &tracked_paths, &untracked_paths)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_apply_line_patch(
    state: State<'_, AppServices>,
    local_repo_id: String,
    req: LinePatchRequest,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_apply_line_patch(&local_repo_id, &req)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_commit(
    state: State<'_, AppServices>,
    local_repo_id: String,
    input: CommitInput,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_commit(&local_repo_id, &input)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_undo_last_commit(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<UndoCommitOutcome, String> {
    state
        .repos
        .studio_undo_last_commit(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_revert_commit(
    state: State<'_, AppServices>,
    local_repo_id: String,
    commit_oid: String,
) -> Result<CommitSummary, String> {
    state
        .repos
        .studio_revert_commit(&local_repo_id, &commit_oid)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_get_commit_detail(
    state: State<'_, AppServices>,
    local_repo_id: String,
    commit_oid: String,
) -> Result<CommitDetail, String> {
    state
        .repos
        .studio_get_commit_detail(&local_repo_id, &commit_oid)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_get_commit_file_diff(
    state: State<'_, AppServices>,
    local_repo_id: String,
    commit_oid: String,
    file_path: String,
) -> Result<ParsedDiff, String> {
    state
        .repos
        .studio_get_commit_file_diff(&local_repo_id, &commit_oid, &file_path)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_manage_branch(
    state: State<'_, AppServices>,
    local_repo_id: String,
    action: BranchAction,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_manage_branch(&local_repo_id, &action)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_compare_branches(
    state: State<'_, AppServices>,
    local_repo_id: String,
    base_ref: String,
    head_ref: String,
) -> Result<BranchCompareResult, String> {
    state
        .repos
        .studio_compare_branches(&local_repo_id, &base_ref, &head_ref)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_pull(
    state: State<'_, AppServices>,
    local_repo_id: String,
    remote_name: Option<String>,
    strategy: PullStrategy,
) -> Result<String, String> {
    state
        .repos
        .studio_pull(&local_repo_id, remote_name.as_deref(), &strategy)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_push(
    state: State<'_, AppServices>,
    local_repo_id: String,
    remote_name: Option<String>,
    set_upstream: bool,
    force_with_lease: bool,
) -> Result<String, String> {
    state
        .repos
        .studio_push(
            &local_repo_id,
            remote_name.as_deref(),
            set_upstream,
            force_with_lease,
        )
        .await
        .map_err(map_err)
}

// --- Phase 5: Merge/Rebase/Cherry-pick, Conflict Resolver, Stash, PRs, LFS/Submodules & Locks ---

#[tauri::command]
pub async fn studio_history_rewrite(
    state: State<'_, AppServices>,
    local_repo_id: String,
    action: HistoryRewriteAction,
) -> Result<HistoryOpOutcome, String> {
    state
        .repos
        .studio_history_rewrite(&local_repo_id, &action)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_inspect_conflict(
    state: State<'_, AppServices>,
    local_repo_id: String,
    file_path: String,
) -> Result<ConflictedFileDetail, String> {
    state
        .repos
        .studio_inspect_conflict(&local_repo_id, &file_path)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_resolve_conflict(
    state: State<'_, AppServices>,
    local_repo_id: String,
    file_path: String,
    strategy: ConflictResolutionStrategy,
) -> Result<RepoStudioSnapshot, String> {
    state
        .repos
        .studio_resolve_conflict(&local_repo_id, &file_path, &strategy)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_list_stashes(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<Vec<StashEntry>, String> {
    state
        .repos
        .studio_list_stashes(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_get_stash_diff(
    state: State<'_, AppServices>,
    local_repo_id: String,
    stash_ref: String,
) -> Result<ParsedDiff, String> {
    state
        .repos
        .studio_get_stash_diff(&local_repo_id, &stash_ref)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_manage_stash(
    state: State<'_, AppServices>,
    local_repo_id: String,
    action: StashAction,
) -> Result<String, String> {
    state
        .repos
        .studio_manage_stash(&local_repo_id, &action)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_list_submodules(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<Vec<SubmoduleInfo>, String> {
    state
        .repos
        .studio_list_submodules(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_update_submodules(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<String, String> {
    state
        .repos
        .studio_update_submodules(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_inspect_lfs(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<LfsStatusInfo, String> {
    state
        .repos
        .studio_inspect_lfs(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_lfs_pull(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<String, String> {
    state
        .repos
        .studio_lfs_pull(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_diagnose_locks(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<Vec<RepoLockInfo>, String> {
    state
        .repos
        .studio_diagnose_locks(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_clear_stale_locks(
    state: State<'_, AppServices>,
    local_repo_id: String,
) -> Result<Vec<String>, String> {
    state
        .repos
        .studio_clear_stale_locks(&local_repo_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_list_pull_requests(
    state: State<'_, AppServices>,
    local_repo_id: String,
    state_filter: String,
) -> Result<Vec<PullRequestSummary>, String> {
    state
        .repos
        .studio_list_pull_requests(&local_repo_id, &state_filter)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_create_pull_request(
    state: State<'_, AppServices>,
    local_repo_id: String,
    input: CreatePullRequestInput,
) -> Result<PullRequestSummary, String> {
    state
        .repos
        .studio_create_pull_request(&local_repo_id, &input)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn studio_checkout_pull_request(
    state: State<'_, AppServices>,
    local_repo_id: String,
    pr_number: u64,
    local_branch: Option<String>,
) -> Result<String, String> {
    state
        .repos
        .studio_checkout_pull_request(&local_repo_id, pr_number, local_branch.as_deref())
        .await
        .map_err(map_err)
}

// --- Settings, Global Git Identity, Author Profiles, Account Health & Diagnostics ---

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppServices>) -> Result<AppSettings, String> {
    state.settings.get_settings().map_err(map_err)
}

#[tauri::command]
pub fn update_app_settings(
    state: State<'_, AppServices>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.settings.update_settings(settings).map_err(map_err)
}

#[tauri::command]
pub fn reset_app_settings(state: State<'_, AppServices>) -> Result<AppSettings, String> {
    state.settings.reset_settings().map_err(map_err)
}

#[tauri::command]
pub async fn get_global_git_identity(
    state: State<'_, AppServices>,
) -> Result<GlobalGitIdentity, String> {
    state.settings.get_global_git_identity().await.map_err(map_err)
}

#[tauri::command]
pub async fn set_global_git_identity(
    state: State<'_, AppServices>,
    user_name: String,
    user_email: String,
) -> Result<GlobalGitIdentity, String> {
    state
        .settings
        .set_global_git_identity(&user_name, &user_email)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub fn list_git_profiles(state: State<'_, AppServices>) -> Result<Vec<GitAuthorProfile>, String> {
    state.settings.list_git_profiles().map_err(map_err)
}

#[tauri::command]
pub fn save_git_profile(
    state: State<'_, AppServices>,
    input: SaveGitAuthorProfileInput,
) -> Result<GitAuthorProfile, String> {
    state.settings.save_git_profile(&input).map_err(map_err)
}

#[tauri::command]
pub fn delete_git_profile(state: State<'_, AppServices>, id: String) -> Result<(), String> {
    state.settings.delete_git_profile(&id).map_err(map_err)
}

#[tauri::command]
pub async fn apply_git_profile_to_repos(
    state: State<'_, AppServices>,
    profile_id: String,
    local_repo_ids: Vec<String>,
) -> Result<usize, String> {
    state
        .settings
        .apply_git_profile_to_repos(&profile_id, &local_repo_ids)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn verify_account_health(
    state: State<'_, AppServices>,
    account_id: String,
) -> Result<AccountHealthStatus, String> {
    state
        .accounts
        .verify_account_health(&account_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn get_workspace_diagnostics(
    state: State<'_, AppServices>,
) -> Result<WorkspaceDiagnostics, String> {
    state.settings.get_diagnostics().await.map_err(map_err)
}

#[tauri::command]
pub fn clear_finished_batch_jobs(state: State<'_, AppServices>) -> Result<usize, String> {
    state.settings.clear_finished_batch_jobs().map_err(map_err)
}

#[tauri::command]
pub async fn check_app_update(
    state: State<'_, AppServices>,
    repo_override: Option<String>,
) -> Result<UpdateCheckResult, String> {
    state
        .updates
        .check_for_updates(repo_override.as_deref())
        .await
        .map_err(map_err)
}

#[tauri::command]
pub async fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        || trimmed.chars().any(|c| c.is_control())
    {
        return Err("仅允许打开安全的 http/https 外部链接".to_string());
    }
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = tokio::process::Command::new("open");
        c.arg(trimmed);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = tokio::process::Command::new("cmd");
        c.args(["/C", "start", "", trimmed]);
        c
    };
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let mut cmd = {
        let mut c = tokio::process::Command::new("xdg-open");
        c.arg(trimmed);
        c
    };
    cmd.spawn()
        .map_err(|e| format!("无法打开外部浏览器: {e}"))?;
    Ok(())
}
