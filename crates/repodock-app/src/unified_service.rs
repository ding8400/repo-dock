use std::path::{Path, PathBuf};
use std::sync::Arc;

use repodock_core::error::{AppError, AppResult};
use repodock_core::filters::RepositoryQuery;
use repodock_core::models::{
    AutoRelocateOutcome, BranchAction, BranchCompareResult, CloneRemoteRepoInput, CommitDetail,
    CommitInput, CommitSummary, ConflictResolutionStrategy, ConflictedFileDetail,
    CreatePullRequestInput, CreateRemoteRepoInput, DiscoveredRepository, HistoryOpOutcome,
    HistoryRewriteAction, LfsStatusInfo, LinePatchRequest, LocalHealthState, LocalRepository,
    ParsedDiff, PublishLocalRepoInput, PullRequestSummary, PullStrategy, RelocatedRecord,
    RemoteMutation, RemoteSyncState, RepoLockInfo, RepoRemovalAction, RepoStudioSnapshot,
    SidebarCounts, StashAction, StashEntry, SubmoduleInfo, UndoCommitOutcome,
    UnifiedRepositoryEntry,
};
use repodock_core::traits::{BatchEventSink, GitEngine};
use repodock_db::Database;
use repodock_fs::{delete_repo_dir, discover_git_repositories, move_repo_dir, rename_repo_dir};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::account_service::AccountService;
use crate::remote_service::RemoteRepoService;

#[derive(Clone)]
pub struct UnifiedRepoService {
    db: Database,
    git: Arc<dyn GitEngine>,
    accounts: AccountService,
    remotes: RemoteRepoService,
    events: Arc<dyn BatchEventSink>,
}

impl UnifiedRepoService {
    pub fn new(
        db: Database,
        git: Arc<dyn GitEngine>,
        accounts: AccountService,
        remotes: RemoteRepoService,
        events: Arc<dyn BatchEventSink>,
    ) -> Self {
        Self {
            db,
            git,
            accounts,
            remotes,
            events,
        }
    }

    pub fn query(&self, query: &RepositoryQuery) -> AppResult<Vec<UnifiedRepositoryEntry>> {
        self.db.query_repositories(query)
    }

    pub fn sidebar_counts(&self) -> AppResult<SidebarCounts> {
        self.db.get_sidebar_counts()
    }

    pub async fn create_local_repo(
        &self,
        parent_dir: &Path,
        name: &str,
        default_branch: &str,
        group_name: Option<&str>,
    ) -> AppResult<LocalRepository> {
        let trimmed = name.trim();
        if trimmed.is_empty()
            || trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed == "."
            || trimmed == ".."
        {
            return Err(AppError::Validation(format!("非法仓库名称: {trimmed}")));
        }
        let target_dir = parent_dir.join(trimmed);
        if target_dir.exists() && target_dir.join(".git").exists() {
            return Err(AppError::Conflict(format!(
                "目标目录已是 Git 仓库: {}",
                target_dir.display()
            )));
        }
        self.git.init_repo(&target_dir, default_branch).await?;
        let repo = self.import_local_repo(&target_dir, group_name).await?;
        Ok(repo)
    }

    pub async fn import_local_repo(
        &self,
        path: &Path,
        group_name: Option<&str>,
    ) -> AppResult<LocalRepository> {
        if !path.is_dir() || !path.join(".git").exists() {
            return Err(AppError::Validation(format!(
                "不是有效的本地 Git 仓库: {}",
                path.display()
            )));
        }
        let canon = std::fs::canonicalize(path)?;
        let canon_str = canon.to_string_lossy().to_string();
        let display_name = canon
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| canon_str.clone());
        let fingerprint = self.git.compute_fingerprint(&canon, true).await?;
        let now = chrono::Utc::now().to_rfc3339();

        let existing = self.db.get_local_repo_by_path(&canon_str)?;
        let model = LocalRepository {
            id: existing
                .as_ref()
                .map(|e| e.id.clone())
                .unwrap_or_else(|| Uuid::new_v4().to_string()),
            canonical_path: canon_str,
            display_name,
            repo_fingerprint: fingerprint,
            health_state: LocalHealthState::Healthy,
            is_favorite: existing.as_ref().map(|e| e.is_favorite).unwrap_or(false),
            group_name: group_name
                .map(|s| s.to_string())
                .or_else(|| existing.and_then(|e| e.group_name)),
            notes: None,
            last_opened_at: None,
            created_at: now.clone(),
            updated_at: now,
        };

        let saved = self.db.upsert_local_repo(&model)?;
        self.sync_remotes_and_status(&saved.id, &canon).await?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn preview_scan_directory(
        &self,
        roots: &[PathBuf],
        max_depth: usize,
    ) -> AppResult<Vec<DiscoveredRepository>> {
        let roots_owned = roots.to_vec();
        let found = tokio::task::spawn_blocking(move || {
            discover_git_repositories(&roots_owned, max_depth, CancellationToken::new())
        })
        .await
        .map_err(|e| AppError::Filesystem(e.to_string()))??;

        let missing = self.db.list_missing_local_repos()?;
        let mut results = Vec::with_capacity(found.len());

        for item in found {
            let path_str = item.canonical_path.to_string_lossy().to_string();
            let name = item
                .canonical_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path_str.clone());
            let already_registered = self.db.get_local_repo_by_path(&path_str)?.is_some();
            let remote_url = self
                .git
                .list_remotes(&item.canonical_path)
                .await
                .ok()
                .and_then(|list| {
                    list.iter()
                        .find(|r| r.name == "origin")
                        .or_else(|| list.first())
                        .map(|r| r.fetch_url.clone())
                });

            let mut matched_missing_repo_id = None;
            let mut matched_missing_repo_name = None;
            if !already_registered && !missing.is_empty() {
                if let Ok(Some(fp)) = self.git.compute_fingerprint(&item.canonical_path, false).await {
                    if let Some(m) = missing
                        .iter()
                        .find(|m| m.repo_fingerprint.as_deref() == Some(fp.as_str()))
                    {
                        matched_missing_repo_id = Some(m.id.clone());
                        matched_missing_repo_name = Some(m.display_name.clone());
                    }
                }
            }

            results.push(DiscoveredRepository {
                path: path_str,
                name,
                is_worktree: item.is_worktree,
                already_registered,
                remote_url,
                matched_missing_repo_id,
                matched_missing_repo_name,
            });
        }
        Ok(results)
    }

    pub async fn refresh_repo_status(&self, local_repo_id: &str) -> AppResult<LocalRepository> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        if !path.is_dir() || !path.join(".git").exists() {
            self.db
                .set_local_health(&repo.id, LocalHealthState::PathMissing)?;
            let updated = self
                .db
                .get_local_repo(&repo.id)?
                .ok_or_else(|| AppError::NotFound(repo.id.clone()))?;
            self.events.emit_repos_updated();
            return Ok(updated);
        }

        if repo.health_state != LocalHealthState::Healthy {
            self.db.set_local_health(&repo.id, LocalHealthState::Healthy)?;
        }
        self.sync_remotes_and_status(&repo.id, &path).await?;
        let updated = self
            .db
            .get_local_repo(&repo.id)?
            .ok_or_else(|| AppError::NotFound(repo.id.clone()))?;
        self.events.emit_repos_updated();
        Ok(updated)
    }

    async fn sync_remotes_and_status(&self, local_repo_id: &str, path: &Path) -> AppResult<()> {
        let remotes = self.git.list_remotes(path).await?;
        let tuples: Vec<(String, String, String)> = remotes
            .into_iter()
            .map(|r| (r.name, r.fetch_url, r.push_url))
            .collect();
        self.db.replace_local_remotes(local_repo_id, &tuples)?;

        let mut summary = self.git.inspect_summary(path).await?;
        summary.local_repo_id = Some(local_repo_id.to_string());
        self.db.upsert_status_cache(local_repo_id, &summary)?;
        Ok(())
    }

    pub async fn rename_local_repo(
        &self,
        local_repo_id: &str,
        new_folder_name: &str,
    ) -> AppResult<LocalRepository> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let old_path = PathBuf::from(&repo.canonical_path);
        let new_path = rename_repo_dir(&old_path, new_folder_name)?;
        let new_name = new_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| new_folder_name.to_string());
        let saved = self.db.update_local_path_and_name(
            local_repo_id,
            &new_path.to_string_lossy(),
            &new_name,
            LocalHealthState::Healthy,
        )?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn move_local_repo(
        &self,
        local_repo_id: &str,
        target_parent_dir: &Path,
    ) -> AppResult<LocalRepository> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let old_path = PathBuf::from(&repo.canonical_path);
        let new_path = move_repo_dir(&old_path, target_parent_dir)?;
        let new_name = new_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| repo.display_name.clone());
        let saved = self.db.update_local_path_and_name(
            local_repo_id,
            &new_path.to_string_lossy(),
            &new_name,
            LocalHealthState::Healthy,
        )?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn relocate_missing_repo(
        &self,
        local_repo_id: &str,
        new_path: &Path,
    ) -> AppResult<LocalRepository> {
        if !new_path.is_dir() || !new_path.join(".git").exists() {
            return Err(AppError::Validation("新路径不是有效的 Git 仓库目录".into()));
        }
        let canon = std::fs::canonicalize(new_path)?;
        let new_name = canon
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| canon.to_string_lossy().to_string());
        let saved = self.db.update_local_path_and_name(
            local_repo_id,
            &canon.to_string_lossy(),
            &new_name,
            LocalHealthState::Healthy,
        )?;
        self.sync_remotes_and_status(&saved.id, &canon).await?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    /// Scans directories and automatically relocates `path_missing` repository records
    /// matching by `repo_fingerprint`, preserving tags, notes, favorites, and collections.
    pub async fn auto_relocate_missing_repos(
        &self,
        search_roots: &[PathBuf],
        max_depth: usize,
    ) -> AppResult<AutoRelocateOutcome> {
        let missing = self.db.list_missing_local_repos()?;
        if missing.is_empty() {
            return Ok(AutoRelocateOutcome {
                scanned_count: 0,
                relocated: Vec::new(),
            });
        }
        let roots_owned = search_roots.to_vec();
        let found = tokio::task::spawn_blocking(move || {
            discover_git_repositories(&roots_owned, max_depth, CancellationToken::new())
        })
        .await
        .map_err(|e| AppError::Filesystem(e.to_string()))??;

        let scanned_count = found.len();
        let mut relocated = Vec::new();

        for item in found {
            let fp_opt = self
                .git
                .compute_fingerprint(&item.canonical_path, false)
                .await
                .ok()
                .flatten();
            let Some(fp) = fp_opt else { continue };
            if let Some(m) = missing
                .iter()
                .find(|m| m.repo_fingerprint.as_deref() == Some(fp.as_str()))
            {
                let old_path = m.canonical_path.clone();
                let new_path_str = item.canonical_path.to_string_lossy().to_string();
                let new_name = item
                    .canonical_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| m.display_name.clone());
                self.db.update_local_path_and_name(
                    &m.id,
                    &new_path_str,
                    &new_name,
                    LocalHealthState::Healthy,
                )?;
                let _ = self.sync_remotes_and_status(&m.id, &item.canonical_path).await;
                relocated.push(RelocatedRecord {
                    local_repo_id: m.id.clone(),
                    display_name: new_name,
                    old_path,
                    new_path: new_path_str,
                });
            }
        }

        if !relocated.is_empty() {
            self.events.emit_repos_updated();
        }
        Ok(AutoRelocateOutcome {
            scanned_count,
            relocated,
        })
    }

    /// Executes one of the 4 strictly isolated removal/deletion levels.
    pub async fn execute_removal(&self, action: RepoRemovalAction) -> AppResult<()> {
        match action {
            RepoRemovalAction::RemoveFromCollection {
                collection_id,
                target_type,
                target_id,
            } => {
                self.db
                    .remove_from_collection(&collection_id, &target_type, &[target_id])?;
                self.events.emit_repos_updated();
                Ok(())
            }
            RepoRemovalAction::UnregisterLocalRecord { local_repo_id } => {
                self.db.delete_local_repo_record(&local_repo_id)?;
                self.events.emit_repos_updated();
                Ok(())
            }
            RepoRemovalAction::DeleteLocalFiles {
                local_repo_id,
                move_to_trash,
                confirmed_name,
            } => {
                let repo = self
                    .db
                    .get_local_repo(&local_repo_id)?
                    .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
                if confirmed_name.trim() != repo.display_name {
                    return Err(AppError::SafetyBlocked(format!(
                        "确认名称不匹配，请输入 \"{}\" 以确认删除本地文件",
                        repo.display_name
                    )));
                }
                let path = PathBuf::from(&repo.canonical_path);
                if path.exists() {
                    delete_repo_dir(&path, move_to_trash)?;
                }
                self.db.delete_local_repo_record(&local_repo_id)?;
                self.events.emit_repos_updated();
                Ok(())
            }
            RepoRemovalAction::DeleteRemoteRepository {
                remote_repo_id,
                confirmed_full_name,
            } => {
                self.remotes
                    .delete_remote_repo(&remote_repo_id, &confirmed_full_name)
                    .await
            }
        }
    }

    /// Clones a remote GitHub repository to a local parent directory (supporting 1:N clones).
    pub async fn clone_remote_repo(
        &self,
        input: &CloneRemoteRepoInput,
        cancel: CancellationToken,
    ) -> AppResult<LocalRepository> {
        let remote = self
            .db
            .get_remote_repo(&input.remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {}", input.remote_repo_id)))?;
        let folder = input
            .folder_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&remote.name);
        let target_dir = PathBuf::from(&input.parent_dir).join(folder.trim());
        if target_dir.exists() {
            return Err(AppError::Conflict(format!(
                "目标克隆目录已存在: {}",
                target_dir.display()
            )));
        }
        let url = if input.use_ssh && !remote.clone_url_ssh.is_empty() {
            &remote.clone_url_ssh
        } else {
            &remote.clone_url_https
        };
        let auth = if input.use_ssh {
            None
        } else {
            self.accounts
                .resolve_git_auth_for_url(url, remote.account_id.as_deref())
        };
        self.git
            .clone_repo(url, &target_dir, auth.as_ref(), cancel)
            .await?;
        let saved = self
            .import_local_repo(&target_dir, input.group_name.as_deref())
            .await?;
        Ok(saved)
    }

    /// Publishes a local-only repository to GitHub, adds `origin`, pushes HEAD branch, and links entities.
    pub async fn publish_local_repo(
        &self,
        input: &PublishLocalRepoInput,
        cancel: CancellationToken,
    ) -> AppResult<UnifiedRepositoryEntry> {
        let local = self
            .db
            .get_local_repo(&input.local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {}", input.local_repo_id)))?;
        let path = PathBuf::from(&local.canonical_path);
        let status = self.git.inspect_summary(&path).await?;
        let remote_name = input
            .remote_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("origin");

        let created = self
            .remotes
            .create_remote_repo(&CreateRemoteRepoInput {
                account_id: input.account_id.clone(),
                owner_org: input.owner_org.clone(),
                name: input.repo_name.trim().to_string(),
                description: input.description.clone(),
                visibility: input.visibility.clone(),
                auto_init: false,
            })
            .await?;

        let existing_remotes = self.git.list_remotes(&path).await?;
        if existing_remotes.iter().any(|r| r.name == remote_name) {
            self.git
                .set_remote_url(&path, remote_name, &created.clone_url_https, false)
                .await?;
        } else {
            self.git
                .add_remote(&path, remote_name, &created.clone_url_https)
                .await?;
        }

        if let Some(branch) = status.head_branch.as_deref() {
            if status.head_oid.is_some() {
                let auth = self
                    .accounts
                    .resolve_git_auth_for_url(&created.clone_url_https, Some(&input.account_id));
                self.git
                    .push_remote(&path, remote_name, branch, true, auth.as_ref(), cancel)
                    .await?;
            }
        }

        self.sync_remotes_and_status(&local.id, &path).await?;
        self.events.emit_repos_updated();
        let all = self.db.query_repositories(&Default::default())?;
        all.into_iter()
            .find(|e| e.local.as_ref().map(|l| l.id.as_str()) == Some(local.id.as_str()))
            .ok_or_else(|| AppError::NotFound("发布后未找到统一仓库记录".into()))
    }

    /// Updates a local repository's `.git/config` remote URL after its linked remote was renamed/transferred.
    pub async fn sync_local_remote_url_with_linked_remote(
        &self,
        local_repo_id: &str,
    ) -> AppResult<LocalRepository> {
        let local = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let Some(remote) = self.db.get_linked_remote_for_local(local_repo_id)? else {
            return Err(AppError::Validation("该本地仓库未关联远程仓库".into()));
        };
        let bindings = self.db.list_local_remotes(local_repo_id)?;
        let Some(binding) = bindings
            .iter()
            .find(|b| b.remote_repo_id.as_deref() == Some(remote.id.as_str()))
        else {
            return Err(AppError::Validation("未找到对应的 Remote 绑定".into()));
        };

        let target_url = if binding.fetch_url.starts_with("git@")
            || binding.fetch_url.starts_with("ssh://")
        {
            &remote.clone_url_ssh
        } else {
            &remote.clone_url_https
        };
        let path = PathBuf::from(&local.canonical_path);
        self.git
            .set_remote_url(&path, &binding.remote_name, target_url, false)
            .await?;

        let mut updated_remote = remote;
        updated_remote.sync_state = RemoteSyncState::Active;
        self.db.upsert_remote_repo(&updated_remote)?;
        self.sync_remotes_and_status(&local.id, &path).await?;
        self.events.emit_repos_updated();
        Ok(local)
    }

    pub fn toggle_favorite(&self, local_repo_id: &str, is_favorite: bool) -> AppResult<()> {
        self.db.set_local_favorite(local_repo_id, is_favorite)?;
        self.events.emit_repos_updated();
        Ok(())
    }

    pub fn set_group(&self, local_repo_id: &str, group_name: Option<&str>) -> AppResult<()> {
        self.db.set_local_group(local_repo_id, group_name)?;
        self.events.emit_repos_updated();
        Ok(())
    }

    pub async fn manage_local_remote(
        &self,
        local_repo_id: &str,
        mutation: RemoteMutation,
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        match mutation {
            RemoteMutation::Add { name, url } => self.git.add_remote(&path, &name, &url).await?,
            RemoteMutation::SetUrl {
                name,
                url,
                push_only,
            } => self.git.set_remote_url(&path, &name, &url, push_only).await?,
            RemoteMutation::Rename { old_name, new_name } => {
                self.git.rename_remote(&path, &old_name, &new_name).await?
            }
            RemoteMutation::Remove { name } => self.git.remove_remote(&path, &name).await?,
        }
        self.sync_remotes_and_status(&repo.id, &path).await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn set_local_git_config(
        &self,
        local_repo_id: &str,
        key: &str,
        value: &str,
    ) -> AppResult<()> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        self.git.set_local_config(&path, key, value).await?;
        Ok(())
    }

    pub async fn fetch_single_repo(
        &self,
        local_repo_id: &str,
        remote_name: Option<&str>,
    ) -> AppResult<String> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let bindings = self.db.list_local_remotes(&repo.id)?;
        let chosen = if let Some(rn) = remote_name {
            bindings.iter().find(|b| b.remote_name == rn)
        } else {
            bindings
                .iter()
                .find(|b| b.remote_name == "origin")
                .or_else(|| bindings.first())
        };
        let auth = chosen.and_then(|b| self.accounts.resolve_git_auth_for_url(&b.fetch_url, None));
        let msg = self
            .git
            .fetch_remote_with_auth(&path, remote_name, auth.as_ref(), CancellationToken::new())
            .await?;
        self.sync_remotes_and_status(&repo.id, &path).await?;
        self.events.emit_repos_updated();
        Ok(msg)
    }

    pub async fn get_studio_snapshot(&self, local_repo_id: &str) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        if !path.is_dir() || !path.join(".git").exists() {
            self.db
                .set_local_health(&repo.id, LocalHealthState::PathMissing)?;
            return Err(AppError::NotFound(format!(
                "仓库路径已失效: {}",
                repo.canonical_path
            )));
        }

        let _ = self.db.touch_local_opened(&repo.id);
        self.sync_remotes_and_status(&repo.id, &path).await?;
        let status = self
            .db
            .get_status_cache(&repo.id)?
            .unwrap_or_default();
        let linked_remote = self.db.get_linked_remote_for_local(&repo.id)?;
        let remotes = self.db.list_local_remotes(&repo.id)?;
        let changes = self.git.get_working_changes(&path).await?;
        let branches = self.git.list_branches(&path).await?;
        let commits = self.git.list_commits(&path, 40).await?;
        let config_entries = self.git.list_local_config(&path).await?;

        Ok(RepoStudioSnapshot {
            local_repo: repo,
            linked_remote,
            status,
            changes,
            branches,
            remotes,
            commits,
            config_entries,
        })
    }

    pub async fn get_studio_diff(
        &self,
        local_repo_id: &str,
        file_path: &str,
        staged: bool,
    ) -> AppResult<ParsedDiff> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let diff = self.git.get_file_diff(&path, file_path, staged).await?;
        Ok(diff)
    }

    pub async fn studio_stage_files(
        &self,
        local_repo_id: &str,
        paths: &[String],
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .stage_files(Path::new(&repo.canonical_path), paths)
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_stage_all(&self, local_repo_id: &str) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git.stage_all(Path::new(&repo.canonical_path)).await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_unstage_files(
        &self,
        local_repo_id: &str,
        paths: &[String],
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .unstage_files(Path::new(&repo.canonical_path), paths)
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_unstage_all(&self, local_repo_id: &str) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .unstage_all(Path::new(&repo.canonical_path))
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_discard_files(
        &self,
        local_repo_id: &str,
        tracked_paths: &[String],
        untracked_paths: &[String],
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .discard_files(Path::new(&repo.canonical_path), tracked_paths, untracked_paths)
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_apply_line_patch(
        &self,
        local_repo_id: &str,
        req: &LinePatchRequest,
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .apply_partial_patch(Path::new(&repo.canonical_path), req)
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_commit(
        &self,
        local_repo_id: &str,
        input: &CommitInput,
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .commit(Path::new(&repo.canonical_path), input)
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_undo_last_commit(
        &self,
        local_repo_id: &str,
    ) -> AppResult<UndoCommitOutcome> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let outcome = self.git.undo_last_commit(&path).await?;
        let _ = self.sync_remotes_and_status(&repo.id, &path).await;
        self.events.emit_repos_updated();
        Ok(outcome)
    }

    pub async fn studio_revert_commit(
        &self,
        local_repo_id: &str,
        commit_oid: &str,
    ) -> AppResult<CommitSummary> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let summary = self.git.revert_commit(&path, commit_oid).await?;
        let _ = self.sync_remotes_and_status(&repo.id, &path).await;
        self.events.emit_repos_updated();
        Ok(summary)
    }

    pub async fn studio_get_commit_detail(
        &self,
        local_repo_id: &str,
        commit_oid: &str,
    ) -> AppResult<CommitDetail> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let detail = self
            .git
            .get_commit_detail(Path::new(&repo.canonical_path), commit_oid)
            .await?;
        Ok(detail)
    }

    pub async fn studio_get_commit_file_diff(
        &self,
        local_repo_id: &str,
        commit_oid: &str,
        file_path: &str,
    ) -> AppResult<ParsedDiff> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let diff = self
            .git
            .get_commit_file_diff(Path::new(&repo.canonical_path), commit_oid, file_path)
            .await?;
        Ok(diff)
    }

    pub async fn studio_manage_branch(
        &self,
        local_repo_id: &str,
        action: &BranchAction,
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .manage_branch(Path::new(&repo.canonical_path), action)
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_compare_branches(
        &self,
        local_repo_id: &str,
        base_ref: &str,
        head_ref: &str,
    ) -> AppResult<BranchCompareResult> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let result = self
            .git
            .compare_branches(Path::new(&repo.canonical_path), base_ref, head_ref)
            .await?;
        Ok(result)
    }

    pub async fn studio_pull(
        &self,
        local_repo_id: &str,
        remote_name: Option<&str>,
        strategy: &PullStrategy,
    ) -> AppResult<String> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let bindings = self.db.list_local_remotes(&repo.id)?;
        let chosen = if let Some(rn) = remote_name {
            bindings.iter().find(|b| b.remote_name == rn)
        } else {
            bindings
                .iter()
                .find(|b| b.remote_name == "origin")
                .or_else(|| bindings.first())
        };
        let auth = chosen.and_then(|b| self.accounts.resolve_git_auth_for_url(&b.fetch_url, None));
        let msg = self
            .git
            .pull_remote(&path, remote_name, strategy, auth.as_ref(), CancellationToken::new())
            .await?;
        self.sync_remotes_and_status(&repo.id, &path).await?;
        self.events.emit_repos_updated();
        Ok(msg)
    }

    pub async fn studio_push(
        &self,
        local_repo_id: &str,
        remote_name: Option<&str>,
        set_upstream: bool,
        force_with_lease: bool,
    ) -> AppResult<String> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let status = self.git.inspect_summary(&path).await?;
        let branch = status
            .head_branch
            .ok_or_else(|| AppError::Validation("当前处于分离 HEAD 状态，无法推送".into()))?;
        let bindings = self.db.list_local_remotes(&repo.id)?;
        let chosen = if let Some(rn) = remote_name {
            bindings.iter().find(|b| b.remote_name == rn)
        } else {
            bindings
                .iter()
                .find(|b| b.remote_name == "origin")
                .or_else(|| bindings.first())
        };
        let Some(remote_binding) = chosen else {
            return Err(AppError::Validation("尚未配置远程仓库".into()));
        };
        let auth = self
            .accounts
            .resolve_git_auth_for_url(&remote_binding.push_url, None);
        let msg = self
            .git
            .push_remote_ex(
                &path,
                &remote_binding.remote_name,
                &branch,
                set_upstream,
                force_with_lease,
                auth.as_ref(),
                CancellationToken::new(),
            )
            .await?;
        self.sync_remotes_and_status(&repo.id, &path).await?;
        self.events.emit_repos_updated();
        Ok(msg)
    }

    pub async fn studio_history_rewrite(
        &self,
        local_repo_id: &str,
        action: &HistoryRewriteAction,
    ) -> AppResult<HistoryOpOutcome> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let outcome = self.git.history_rewrite(&path, action).await?;
        let _ = self.sync_remotes_and_status(&repo.id, &path).await;
        self.events.emit_repos_updated();
        Ok(outcome)
    }

    pub async fn studio_inspect_conflict(
        &self,
        local_repo_id: &str,
        file_path: &str,
    ) -> AppResult<ConflictedFileDetail> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let detail = self
            .git
            .inspect_conflicted_file(Path::new(&repo.canonical_path), file_path)
            .await?;
        Ok(detail)
    }

    pub async fn studio_resolve_conflict(
        &self,
        local_repo_id: &str,
        file_path: &str,
        strategy: &ConflictResolutionStrategy,
    ) -> AppResult<RepoStudioSnapshot> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        self.git
            .resolve_conflict(Path::new(&repo.canonical_path), file_path, strategy)
            .await?;
        self.events.emit_repos_updated();
        self.get_studio_snapshot(local_repo_id).await
    }

    pub async fn studio_list_stashes(&self, local_repo_id: &str) -> AppResult<Vec<StashEntry>> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let list = self
            .git
            .list_stashes(Path::new(&repo.canonical_path))
            .await?;
        Ok(list)
    }

    pub async fn studio_get_stash_diff(
        &self,
        local_repo_id: &str,
        stash_ref: &str,
    ) -> AppResult<ParsedDiff> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let diff = self
            .git
            .get_stash_diff(Path::new(&repo.canonical_path), stash_ref)
            .await?;
        Ok(diff)
    }

    pub async fn studio_manage_stash(
        &self,
        local_repo_id: &str,
        action: &StashAction,
    ) -> AppResult<String> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let msg = self.git.manage_stash(&path, action).await?;
        let _ = self.sync_remotes_and_status(&repo.id, &path).await;
        self.events.emit_repos_updated();
        Ok(msg)
    }

    pub async fn studio_list_submodules(
        &self,
        local_repo_id: &str,
    ) -> AppResult<Vec<SubmoduleInfo>> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let list = self
            .git
            .list_submodules(Path::new(&repo.canonical_path))
            .await?;
        Ok(list)
    }

    pub async fn studio_update_submodules(&self, local_repo_id: &str) -> AppResult<String> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let bindings = self.db.list_local_remotes(&repo.id)?;
        let auth = bindings
            .iter()
            .find(|b| b.remote_name == "origin")
            .or_else(|| bindings.first())
            .and_then(|b| self.accounts.resolve_git_auth_for_url(&b.fetch_url, None));
        let msg = self
            .git
            .update_submodules(&path, auth.as_ref(), CancellationToken::new())
            .await?;
        let _ = self.sync_remotes_and_status(&repo.id, &path).await;
        self.events.emit_repos_updated();
        Ok(msg)
    }

    pub async fn studio_inspect_lfs(&self, local_repo_id: &str) -> AppResult<LfsStatusInfo> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let info = self.git.inspect_lfs(Path::new(&repo.canonical_path)).await?;
        Ok(info)
    }

    pub async fn studio_lfs_pull(&self, local_repo_id: &str) -> AppResult<String> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let bindings = self.db.list_local_remotes(&repo.id)?;
        let auth = bindings
            .iter()
            .find(|b| b.remote_name == "origin")
            .or_else(|| bindings.first())
            .and_then(|b| self.accounts.resolve_git_auth_for_url(&b.fetch_url, None));
        let msg = self
            .git
            .lfs_pull(&path, auth.as_ref(), CancellationToken::new())
            .await?;
        Ok(msg)
    }

    pub async fn studio_diagnose_locks(&self, local_repo_id: &str) -> AppResult<Vec<RepoLockInfo>> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let locks = self
            .git
            .diagnose_locks(Path::new(&repo.canonical_path))
            .await?;
        Ok(locks)
    }

    pub async fn studio_clear_stale_locks(&self, local_repo_id: &str) -> AppResult<Vec<String>> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let cleared = self
            .git
            .clear_stale_locks(Path::new(&repo.canonical_path))
            .await?;
        Ok(cleared)
    }

    pub async fn studio_list_pull_requests(
        &self,
        local_repo_id: &str,
        state: &str,
    ) -> AppResult<Vec<PullRequestSummary>> {
        let remote = self
            .db
            .get_linked_remote_for_local(local_repo_id)?
            .ok_or_else(|| AppError::Validation("该本地仓库尚未关联 GitHub 远程仓库".into()))?;
        self.remotes.list_pull_requests(&remote.id, state).await
    }

    pub async fn studio_create_pull_request(
        &self,
        local_repo_id: &str,
        input: &CreatePullRequestInput,
    ) -> AppResult<PullRequestSummary> {
        let remote = self
            .db
            .get_linked_remote_for_local(local_repo_id)?
            .ok_or_else(|| AppError::Validation("该本地仓库尚未关联 GitHub 远程仓库".into()))?;
        self.remotes.create_pull_request(&remote.id, input).await
    }

    pub async fn studio_checkout_pull_request(
        &self,
        local_repo_id: &str,
        pr_number: u64,
        local_branch: Option<&str>,
    ) -> AppResult<String> {
        let repo = self
            .db
            .get_local_repo(local_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到本地仓库: {local_repo_id}")))?;
        let path = PathBuf::from(&repo.canonical_path);
        let bindings = self.db.list_local_remotes(&repo.id)?;
        let remote_binding = bindings
            .iter()
            .find(|b| b.remote_name == "origin")
            .or_else(|| bindings.first())
            .ok_or_else(|| AppError::Validation("尚未配置远程仓库".into()))?;
        let branch_name = local_branch
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("pr-{pr_number}"));
        let auth = self
            .accounts
            .resolve_git_auth_for_url(&remote_binding.fetch_url, None);
        let msg = self
            .git
            .fetch_pr_branch(
                &path,
                &remote_binding.remote_name,
                pr_number,
                &branch_name,
                auth.as_ref(),
                CancellationToken::new(),
            )
            .await?;
        self.sync_remotes_and_status(&repo.id, &path).await?;
        self.events.emit_repos_updated();
        Ok(msg)
    }
}
