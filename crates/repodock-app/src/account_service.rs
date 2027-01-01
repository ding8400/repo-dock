use std::sync::Arc;

use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{
    Account, AccountHealthStatus, DeviceFlowInitResponse, DeviceFlowPollStatus,
    GhCliDetectedAccount, GitAuthContext, HostingProvider,
};
use repodock_core::traits::{BatchEventSink, SecretVault};
use repodock_core::url_norm::normalize_git_url;
use repodock_db::Database;
use repodock_github::auth::{
    detect_gh_cli_accounts, extract_gh_cli_token, normalize_github_host, poll_device_flow_once,
    start_device_flow, verify_token, RawDevicePollOutcome,
};
use repodock_github::HttpTransport;
use uuid::Uuid;

#[derive(Clone)]
pub struct AccountService {
    db: Database,
    vault: Arc<dyn SecretVault>,
    transport: Arc<dyn HttpTransport>,
    events: Arc<dyn BatchEventSink>,
}

impl AccountService {
    pub fn new(
        db: Database,
        vault: Arc<dyn SecretVault>,
        transport: Arc<dyn HttpTransport>,
        events: Arc<dyn BatchEventSink>,
    ) -> Self {
        Self {
            db,
            vault,
            transport,
            events,
        }
    }

    pub fn list_accounts(&self) -> AppResult<Vec<Account>> {
        self.db.list_accounts()
    }

    pub fn get_account(&self, account_id: &str) -> AppResult<Account> {
        self.db
            .get_account(account_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到账号: {account_id}")))
    }

    pub fn get_token(&self, account_id: &str) -> AppResult<(Account, String)> {
        let account = self.get_account(account_id)?;
        let token = self
            .vault
            .get_secret(&account.keyring_ref)?
            .ok_or_else(|| {
                AppError::PermissionDenied(format!(
                    "账号 {} ({}) 的凭证不存在或已被移除，请重新登录",
                    account.login, account.host
                ))
            })?;
        Ok((account, token))
    }

    pub async fn login_with_pat(&self, host: &str, token: &str) -> AppResult<Account> {
        let norm_host = normalize_github_host(host);
        let (viewer, scopes) = verify_token(&self.transport, &norm_host, token).await?;
        let user_id = viewer.id.to_string();
        let keyring_ref = format!("repodock:{norm_host}:{user_id}");
        self.vault.set_secret(&keyring_ref, token.trim())?;

        let now = chrono::Utc::now().to_rfc3339();
        let provider = if norm_host == "github.com" {
            HostingProvider::GitHub
        } else {
            HostingProvider::GitHubEnterprise
        };
        let account = self.db.upsert_account(&Account {
            id: Uuid::new_v4().to_string(),
            provider,
            host: norm_host,
            user_id,
            login: viewer.login,
            display_name: viewer.name,
            avatar_url: viewer.avatar_url,
            keyring_ref,
            scopes,
            created_at: now.clone(),
            updated_at: now,
        })?;
        self.events.emit_repos_updated();
        Ok(account)
    }

    pub async fn detect_gh_accounts(&self) -> Vec<GhCliDetectedAccount> {
        detect_gh_cli_accounts().await
    }

    pub async fn import_from_gh_cli(&self, host: &str) -> AppResult<Account> {
        let token = extract_gh_cli_token(host).await?;
        self.login_with_pat(host, &token).await
    }

    pub async fn start_device_flow(
        &self,
        host: &str,
        client_id: &str,
    ) -> AppResult<DeviceFlowInitResponse> {
        start_device_flow(&self.transport, host, client_id).await
    }

    pub async fn poll_device_flow(
        &self,
        host: &str,
        client_id: &str,
        device_code: &str,
    ) -> AppResult<DeviceFlowPollStatus> {
        match poll_device_flow_once(&self.transport, host, client_id, device_code).await? {
            RawDevicePollOutcome::Complete { access_token } => {
                let account = self.login_with_pat(host, &access_token).await?;
                Ok(DeviceFlowPollStatus::Complete { account })
            }
            RawDevicePollOutcome::Pending { interval } => {
                Ok(DeviceFlowPollStatus::Pending { interval })
            }
            RawDevicePollOutcome::SlowDown { interval } => {
                Ok(DeviceFlowPollStatus::SlowDown { interval })
            }
            RawDevicePollOutcome::Expired => Ok(DeviceFlowPollStatus::Expired),
            RawDevicePollOutcome::AccessDenied => Ok(DeviceFlowPollStatus::AccessDenied),
            RawDevicePollOutcome::Error(message) => Ok(DeviceFlowPollStatus::Error { message }),
        }
    }

    pub fn logout_account(&self, account_id: &str) -> AppResult<()> {
        if let Some(account) = self.db.get_account(account_id)? {
            let _ = self.vault.delete_secret(&account.keyring_ref);
            self.db.delete_account(account_id)?;
            self.events.emit_repos_updated();
        }
        Ok(())
    }

    /// Resolves host-scoped HTTPS Git credentials from Keychain without touching `.git/config`.
    pub fn resolve_git_auth_for_url(
        &self,
        url: &str,
        preferred_account_id: Option<&str>,
    ) -> Option<GitAuthContext> {
        let lower = url.trim().to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return None;
        }
        let parsed = normalize_git_url(url)?;
        let account = if let Some(aid) = preferred_account_id {
            self.db.get_account(aid).ok().flatten()
        } else {
            self.db
                .find_account_for_host_and_owner(&parsed.host, Some(&parsed.owner))
                .ok()
                .flatten()
        }?;
        let token = self.vault.get_secret(&account.keyring_ref).ok().flatten()?;
        Some(GitAuthContext {
            host: account.host,
            username: "x-access-token".to_string(),
            secret: token,
        })
    }

    pub async fn verify_account_health(&self, account_id: &str) -> AppResult<AccountHealthStatus> {
        let account = self.get_account(account_id)?;
        let checked_at = chrono::Utc::now().to_rfc3339();
        let token_opt = self.vault.get_secret(&account.keyring_ref)?;
        let Some(token) = token_opt else {
            return Ok(AccountHealthStatus {
                account_id: account.id,
                login: account.login,
                host: account.host,
                valid: false,
                scopes: account.scopes,
                message: "系统钥匙串中未找到凭证，请重新登录".to_string(),
                checked_at,
            });
        };

        match verify_token(&self.transport, &account.host, &token).await {
            Ok((viewer, scopes)) => {
                let mut next = account.clone();
                next.login = viewer.login;
                next.display_name = viewer.name;
                next.avatar_url = viewer.avatar_url;
                next.scopes = scopes.clone();
                next.updated_at = checked_at.clone();
                let _ = self.db.upsert_account(&next);
                self.events.emit_repos_updated();
                Ok(AccountHealthStatus {
                    account_id: next.id,
                    login: next.login,
                    host: next.host,
                    valid: true,
                    scopes,
                    message: "令牌有效，连接正常".to_string(),
                    checked_at,
                })
            }
            Err(err) => Ok(AccountHealthStatus {
                account_id: account.id,
                login: account.login,
                host: account.host,
                valid: false,
                scopes: account.scopes,
                message: err.to_string(),
                checked_at,
            }),
        }
    }
}
