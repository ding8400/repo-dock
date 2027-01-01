use std::sync::Arc;

use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{
    AccountSyncReport, Collaborator, CreatePullRequestInput, CreateRemoteRepoInput, GitHubOrg,
    LocalRepository, PullRequestSummary, RemoteRepository, UpdateRemoteRepoInput,
};
use repodock_core::traits::BatchEventSink;
use repodock_db::Database;
use repodock_github::GitHubClient;

use crate::account_service::AccountService;

#[derive(Clone)]
pub struct RemoteRepoService {
    db: Database,
    accounts: AccountService,
    github: Arc<GitHubClient>,
    events: Arc<dyn BatchEventSink>,
}

impl RemoteRepoService {
    pub fn new(
        db: Database,
        accounts: AccountService,
        github: Arc<GitHubClient>,
        events: Arc<dyn BatchEventSink>,
    ) -> Self {
        Self {
            db,
            accounts,
            github,
            events,
        }
    }

    pub fn resolve_account_for_remote(&self, remote: &RemoteRepository) -> AppResult<String> {
        if let Some(ref aid) = remote.account_id {
            if self.db.get_account(aid)?.is_some() {
                return Ok(aid.clone());
            }
        }
        let fallback = self
            .db
            .find_account_for_host_and_owner(&remote.host, Some(&remote.owner_login))?
            .ok_or_else(|| {
                AppError::PermissionDenied(format!("未找到可用于访问 {} 的已登录账号", remote.host))
            })?;
        Ok(fallback.id)
    }

    pub async fn sync_account_repos(&self, account_id: &str) -> AppResult<AccountSyncReport> {
        let (account, token) = self.accounts.get_token(account_id)?;
        let (incoming, used_fallback_rest) = self
            .github
            .sync_accessible_repos(&account.id, &account.host, &token)
            .await?;
        let report = self.db.reconcile_account_remote_repos(
            &account.id,
            &account.host,
            &incoming,
            true,
            used_fallback_rest,
        )?;
        self.events.emit_repos_updated();
        Ok(report)
    }

    pub async fn sync_all_accounts(&self) -> AppResult<Vec<AccountSyncReport>> {
        let accounts = self.db.list_accounts()?;
        let mut reports = Vec::new();
        for acc in accounts {
            if let Ok(r) = self.sync_account_repos(&acc.id).await {
                reports.push(r);
            }
        }
        Ok(reports)
    }

    pub async fn list_orgs(&self, account_id: &str) -> AppResult<Vec<GitHubOrg>> {
        let (account, token) = self.accounts.get_token(account_id)?;
        self.github.list_orgs(&account.host, &token).await
    }

    pub async fn create_remote_repo(
        &self,
        input: &CreateRemoteRepoInput,
    ) -> AppResult<RemoteRepository> {
        let (account, token) = self.accounts.get_token(&input.account_id)?;
        let created = self
            .github
            .create_repo(&account.id, &account.host, &token, input)
            .await?;
        let saved = self.db.upsert_remote_repo(&created)?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn update_remote_repo(
        &self,
        remote_repo_id: &str,
        patch: &UpdateRemoteRepoInput,
    ) -> AppResult<RemoteRepository> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        if !remote.can_admin() {
            return Err(AppError::PermissionDenied(format!(
                "修改仓库属性需要 ADMIN 权限，当前对 {} 的权限为 {}",
                remote.full_name, remote.viewer_permission
            )));
        }
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        let updated = self
            .github
            .update_repo(&account.id, &account.host, &token, &remote.full_name, patch)
            .await?;
        let mut merged = updated;
        merged.id = remote.id.clone();
        let saved = self.db.upsert_remote_repo(&merged)?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn replace_topics(
        &self,
        remote_repo_id: &str,
        topics: &[String],
    ) -> AppResult<RemoteRepository> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        if !remote.can_write() {
            return Err(AppError::PermissionDenied(format!(
                "修改 Topics 至少需要 WRITE 权限，当前对 {} 的权限为 {}",
                remote.full_name, remote.viewer_permission
            )));
        }
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        let new_topics = self
            .github
            .replace_topics(&account.host, &token, &remote.full_name, topics)
            .await?;
        let mut next = remote;
        next.topics = new_topics;
        let saved = self.db.upsert_remote_repo(&next)?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn fork_remote_repo(
        &self,
        remote_repo_id: &str,
        target_org: Option<&str>,
    ) -> AppResult<RemoteRepository> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        let forked = self
            .github
            .fork_repo(&account.id, &account.host, &token, &remote.full_name, target_org)
            .await?;
        let saved = self.db.upsert_remote_repo(&forked)?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn transfer_remote_repo(
        &self,
        remote_repo_id: &str,
        new_owner: &str,
        confirmed_full_name: &str,
    ) -> AppResult<RemoteRepository> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        if !remote.can_admin() {
            return Err(AppError::PermissionDenied("转移仓库需要 ADMIN 权限".into()));
        }
        if confirmed_full_name.trim() != remote.full_name {
            return Err(AppError::SafetyBlocked(format!(
                "确认名称不匹配，请输入 \"{}\"",
                remote.full_name
            )));
        }
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        let mut transferred = self
            .github
            .transfer_repo(&account.id, &account.host, &token, &remote.full_name, new_owner)
            .await?;
        transferred.id = remote.id.clone();
        transferred.sync_state = repodock_core::models::RemoteSyncState::Transferred;
        let saved = self.db.upsert_remote_repo(&transferred)?;
        self.events.emit_repos_updated();
        Ok(saved)
    }

    pub async fn delete_remote_repo(
        &self,
        remote_repo_id: &str,
        confirmed_full_name: &str,
    ) -> AppResult<()> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        if !remote.can_admin() {
            return Err(AppError::PermissionDenied(format!(
                "删除远程仓库需要 ADMIN 权限，当前对 {} 的权限为 {}",
                remote.full_name, remote.viewer_permission
            )));
        }
        if confirmed_full_name.trim() != remote.full_name {
            return Err(AppError::SafetyBlocked(format!(
                "确认名称不匹配，请输入 \"{}\" 以确认删除远程仓库",
                remote.full_name
            )));
        }
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        self.github
            .delete_repo(&account.host, &token, &remote.full_name)
            .await?;
        self.db.delete_remote_repo_record(&remote.id)?;
        self.events.emit_repos_updated();
        Ok(())
    }

    pub async fn list_collaborators(&self, remote_repo_id: &str) -> AppResult<Vec<Collaborator>> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        self.github
            .list_collaborators(&account.host, &token, &remote.full_name)
            .await
    }

    pub async fn upsert_collaborator(
        &self,
        remote_repo_id: &str,
        username: &str,
        permission: &str,
    ) -> AppResult<()> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        if !remote.can_admin() {
            return Err(AppError::PermissionDenied("管理协作者需要 ADMIN 权限".into()));
        }
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        self.github
            .upsert_collaborator(&account.host, &token, &remote.full_name, username, permission)
            .await
    }

    pub async fn remove_collaborator(&self, remote_repo_id: &str, username: &str) -> AppResult<()> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        if !remote.can_admin() {
            return Err(AppError::PermissionDenied("移除协作者需要 ADMIN 权限".into()));
        }
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        self.github
            .remove_collaborator(&account.host, &token, &remote.full_name, username)
            .await
    }

    pub fn list_local_clones(&self, remote_repo_id: &str) -> AppResult<Vec<LocalRepository>> {
        self.db.list_local_clones_for_remote(remote_repo_id)
    }

    pub async fn list_pull_requests(
        &self,
        remote_repo_id: &str,
        state: &str,
    ) -> AppResult<Vec<PullRequestSummary>> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        self.github
            .list_pull_requests(&account.host, &token, &remote.full_name, state)
            .await
    }

    pub async fn create_pull_request(
        &self,
        remote_repo_id: &str,
        input: &CreatePullRequestInput,
    ) -> AppResult<PullRequestSummary> {
        let remote = self
            .db
            .get_remote_repo(remote_repo_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到远程仓库: {remote_repo_id}")))?;
        let account_id = self.resolve_account_for_remote(&remote)?;
        let (account, token) = self.accounts.get_token(&account_id)?;
        self.github
            .create_pull_request(&account.host, &token, &remote.full_name, input)
            .await
    }
}
