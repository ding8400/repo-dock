use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::batch::BatchProgressEvent;
use crate::error::{AppError, AppResult, GitError};
use crate::models::{
    BranchAction, BranchCompareResult, BranchInfo, CommitDetail, CommitInput, CommitSummary,
    ConflictResolutionStrategy, ConflictedFileDetail, GitAuthContext, GitConfigEntry,
    GlobalGitIdentity, HistoryOpOutcome, HistoryRewriteAction, LfsStatusInfo, LinePatchRequest,
    LocalRemoteBinding, LocalStatusSummary, ParsedDiff, PullStrategy, RemoteRepository,
    RepoLockInfo, StashAction, StashEntry, SubmoduleInfo, UndoCommitOutcome, WorkingFileChange,
};

#[derive(Debug, Clone)]
pub struct RemoteDescriptor {
    pub name: String,
    pub fetch_url: String,
    pub push_url: String,
}

#[async_trait]
pub trait GitEngine: Send + Sync {
    async fn inspect_summary(&self, repo_path: &Path) -> Result<LocalStatusSummary, GitError>;
    async fn compute_fingerprint(&self, repo_path: &Path, create_marker_if_unborn: bool) -> Result<Option<String>, GitError>;
    async fn get_working_changes(&self, repo_path: &Path) -> Result<Vec<WorkingFileChange>, GitError>;
    async fn get_file_diff(
        &self,
        repo_path: &Path,
        file_path: &str,
        staged: bool,
    ) -> Result<ParsedDiff, GitError>;
    async fn list_commits(&self, repo_path: &Path, limit: usize) -> Result<Vec<CommitSummary>, GitError>;
    async fn list_branches(&self, repo_path: &Path) -> Result<Vec<BranchInfo>, GitError>;
    async fn list_remotes(&self, repo_path: &Path) -> Result<Vec<RemoteDescriptor>, GitError>;
    async fn list_local_config(&self, repo_path: &Path) -> Result<Vec<GitConfigEntry>, GitError>;

    async fn init_repo(&self, path: &Path, default_branch: &str) -> Result<(), GitError>;
    async fn add_remote(&self, repo_path: &Path, name: &str, url: &str) -> Result<(), GitError>;
    async fn set_remote_url(
        &self,
        repo_path: &Path,
        name: &str,
        url: &str,
        push_only: bool,
    ) -> Result<(), GitError>;
    async fn rename_remote(
        &self,
        repo_path: &Path,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), GitError>;
    async fn remove_remote(&self, repo_path: &Path, name: &str) -> Result<(), GitError>;
    async fn set_local_config(&self, repo_path: &Path, key: &str, value: &str) -> Result<(), GitError>;
    async fn fetch_remote(
        &self,
        repo_path: &Path,
        remote_name: Option<&str>,
        cancel: CancellationToken,
    ) -> Result<String, GitError> {
        self.fetch_remote_with_auth(repo_path, remote_name, None, cancel)
            .await
    }
    async fn fetch_remote_with_auth(
        &self,
        repo_path: &Path,
        remote_name: Option<&str>,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError>;
    async fn clone_repo(
        &self,
        url: &str,
        target_dir: &Path,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<(), GitError>;
    async fn push_remote(
        &self,
        repo_path: &Path,
        remote_name: &str,
        branch: &str,
        set_upstream: bool,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError>;
    async fn push_remote_ex(
        &self,
        repo_path: &Path,
        remote_name: &str,
        branch: &str,
        set_upstream: bool,
        force_with_lease: bool,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError>;
    async fn pull_remote(
        &self,
        repo_path: &Path,
        remote_name: Option<&str>,
        strategy: &PullStrategy,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError>;

    async fn stage_files(&self, repo_path: &Path, paths: &[String]) -> Result<(), GitError>;
    async fn stage_all(&self, repo_path: &Path) -> Result<(), GitError>;
    async fn unstage_files(&self, repo_path: &Path, paths: &[String]) -> Result<(), GitError>;
    async fn unstage_all(&self, repo_path: &Path) -> Result<(), GitError>;
    async fn discard_files(
        &self,
        repo_path: &Path,
        tracked_paths: &[String],
        untracked_paths: &[String],
    ) -> Result<(), GitError>;
    async fn apply_partial_patch(
        &self,
        repo_path: &Path,
        req: &LinePatchRequest,
    ) -> Result<(), GitError>;
    async fn commit(&self, repo_path: &Path, input: &CommitInput) -> Result<CommitSummary, GitError>;
    async fn undo_last_commit(&self, repo_path: &Path) -> Result<UndoCommitOutcome, GitError>;
    async fn revert_commit(
        &self,
        repo_path: &Path,
        commit_oid: &str,
    ) -> Result<CommitSummary, GitError>;
    async fn get_commit_detail(
        &self,
        repo_path: &Path,
        commit_oid: &str,
    ) -> Result<CommitDetail, GitError>;
    async fn get_commit_file_diff(
        &self,
        repo_path: &Path,
        commit_oid: &str,
        file_path: &str,
    ) -> Result<ParsedDiff, GitError>;
    async fn manage_branch(&self, repo_path: &Path, action: &BranchAction) -> Result<(), GitError>;
    async fn compare_branches(
        &self,
        repo_path: &Path,
        base_ref: &str,
        head_ref: &str,
    ) -> Result<BranchCompareResult, GitError>;

    async fn history_rewrite(
        &self,
        repo_path: &Path,
        action: &HistoryRewriteAction,
    ) -> Result<HistoryOpOutcome, GitError>;
    async fn inspect_conflicted_file(
        &self,
        repo_path: &Path,
        file_path: &str,
    ) -> Result<ConflictedFileDetail, GitError>;
    async fn resolve_conflict(
        &self,
        repo_path: &Path,
        file_path: &str,
        strategy: &ConflictResolutionStrategy,
    ) -> Result<(), GitError>;

    async fn list_stashes(&self, repo_path: &Path) -> Result<Vec<StashEntry>, GitError>;
    async fn get_stash_diff(
        &self,
        repo_path: &Path,
        stash_ref: &str,
    ) -> Result<ParsedDiff, GitError>;
    async fn manage_stash(
        &self,
        repo_path: &Path,
        action: &StashAction,
    ) -> Result<String, GitError>;

    async fn list_submodules(&self, repo_path: &Path) -> Result<Vec<SubmoduleInfo>, GitError>;
    async fn update_submodules(
        &self,
        repo_path: &Path,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError>;
    async fn inspect_lfs(&self, repo_path: &Path) -> Result<LfsStatusInfo, GitError>;
    async fn lfs_pull(
        &self,
        repo_path: &Path,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError>;
    async fn fetch_pr_branch(
        &self,
        repo_path: &Path,
        remote_name: &str,
        pr_number: u64,
        local_branch: &str,
        auth: Option<&GitAuthContext>,
        cancel: CancellationToken,
    ) -> Result<String, GitError>;

    async fn diagnose_locks(&self, repo_path: &Path) -> Result<Vec<RepoLockInfo>, GitError>;
    async fn clear_stale_locks(&self, repo_path: &Path) -> Result<Vec<String>, GitError>;

    async fn get_global_identity(&self) -> Result<GlobalGitIdentity, GitError>;
    async fn set_global_identity(&self, user_name: &str, user_email: &str) -> Result<(), GitError>;
    async fn git_version(&self) -> Result<String, GitError>;
}

/// Abstract secret storage backed by OS Keychain in production and memory in tests.
pub trait SecretVault: Send + Sync {
    fn set_secret(&self, key: &str, secret: &str) -> AppResult<()>;
    fn get_secret(&self, key: &str) -> AppResult<Option<String>>;
    fn delete_secret(&self, key: &str) -> AppResult<()>;
}

#[derive(Clone, Default)]
pub struct InMemorySecretVault {
    entries: Arc<Mutex<HashMap<String, String>>>,
}

impl InMemorySecretVault {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretVault for InMemorySecretVault {
    fn set_secret(&self, key: &str, secret: &str) -> AppResult<()> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| AppError::PermissionDenied("Secret vault lock poisoned".into()))?;
        guard.insert(key.to_string(), secret.to_string());
        Ok(())
    }

    fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| AppError::PermissionDenied("Secret vault lock poisoned".into()))?;
        Ok(guard.get(key).cloned())
    }

    fn delete_secret(&self, key: &str) -> AppResult<()> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| AppError::PermissionDenied("Secret vault lock poisoned".into()))?;
        guard.remove(key);
        Ok(())
    }
}

/// Reserved adapter contract for Phase 2 GitHub GraphQL/REST integration.
#[async_trait]
pub trait RemoteHostingAdapter: Send + Sync {
    async fn sync_accessible_repos(
        &self,
        account_id: &str,
    ) -> Result<Vec<RemoteRepository>, crate::error::AppError>;
    async fn delete_remote_repo(
        &self,
        account_id: &str,
        full_name: &str,
    ) -> Result<(), crate::error::AppError>;
}

pub trait BatchEventSink: Send + Sync {
    fn emit_batch_progress(&self, event: BatchProgressEvent);
    fn emit_repos_updated(&self);
    fn emit_studio_repo_changed(&self, _local_repo_id: &str) {}
}

#[derive(Default)]
pub struct NoopBatchEventSink;

impl BatchEventSink for NoopBatchEventSink {
    fn emit_batch_progress(&self, _event: BatchProgressEvent) {}
    fn emit_repos_updated(&self) {}
}

pub fn build_remote_binding_model(
    id: String,
    local_repo_id: String,
    desc: &RemoteDescriptor,
    remote_repo_id: Option<String>,
) -> LocalRemoteBinding {
    let parsed = crate::url_norm::normalize_git_url(&desc.fetch_url);
    LocalRemoteBinding {
        id,
        local_repo_id,
        remote_name: desc.name.clone(),
        fetch_url: desc.fetch_url.clone(),
        push_url: desc.push_url.clone(),
        normalized_key: parsed.as_ref().map(|p| p.canonical_key.clone()),
        remote_repo_id,
        provider_hint: parsed
            .map(|p| p.provider_hint)
            .unwrap_or(crate::models::HostingProvider::GenericGit),
    }
}
