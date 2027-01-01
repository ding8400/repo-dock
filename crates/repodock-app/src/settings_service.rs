use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{
    AppSettings, GitAuthorProfile, GlobalGitIdentity, SaveGitAuthorProfileInput,
    WorkspaceDiagnostics,
};
use repodock_core::traits::{BatchEventSink, GitEngine};
use repodock_db::Database;
use tokio::process::Command;

#[derive(Clone)]
pub struct SettingsService {
    db: Database,
    git: Arc<dyn GitEngine>,
    events: Arc<dyn BatchEventSink>,
}

async fn probe_cli_version(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let first_line = text.lines().next().map(str::trim).unwrap_or("");
    if first_line.is_empty() {
        None
    } else {
        Some(first_line.to_string())
    }
}

impl SettingsService {
    pub fn new(db: Database, git: Arc<dyn GitEngine>, events: Arc<dyn BatchEventSink>) -> Self {
        Self { db, git, events }
    }

    pub fn get_settings(&self) -> AppResult<AppSettings> {
        self.db.get_app_settings()
    }

    pub fn update_settings(&self, mut next: AppSettings) -> AppResult<AppSettings> {
        next.scan_max_depth = next.scan_max_depth.clamp(1, 10);
        next.batch_max_concurrency = next.batch_max_concurrency.clamp(1, 24);
        next.background_sweep_interval_secs = next.background_sweep_interval_secs.clamp(30, 3600);
        let branch = next.default_branch_name.trim().to_string();
        next.default_branch_name = if branch.is_empty() {
            "main".to_string()
        } else {
            branch
        };
        let host = next.default_github_host.trim().to_ascii_lowercase();
        next.default_github_host = if host.is_empty() {
            "github.com".to_string()
        } else {
            host
        };
        let update_repo = next.update_repo.trim().to_string();
        next.update_repo = if crate::update_service::validate_repo_slug(&update_repo).is_some() {
            update_repo
        } else {
            crate::update_service::DEFAULT_UPDATE_REPO.to_string()
        };
        next.scan_roots = next
            .scan_roots
            .into_iter()
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .collect();
        let saved = self.db.save_app_settings(&next)?;
        Ok(saved)
    }

    pub fn reset_settings(&self) -> AppResult<AppSettings> {
        self.db.reset_app_settings()
    }

    pub async fn get_global_git_identity(&self) -> AppResult<GlobalGitIdentity> {
        Ok(self.git.get_global_identity().await?)
    }

    pub async fn set_global_git_identity(
        &self,
        user_name: &str,
        user_email: &str,
    ) -> AppResult<GlobalGitIdentity> {
        self.git.set_global_identity(user_name, user_email).await?;
        Ok(self.git.get_global_identity().await?)
    }

    pub fn list_git_profiles(&self) -> AppResult<Vec<GitAuthorProfile>> {
        self.db.list_git_profiles()
    }

    pub fn save_git_profile(
        &self,
        input: &SaveGitAuthorProfileInput,
    ) -> AppResult<GitAuthorProfile> {
        if input.label.trim().is_empty() {
            return Err(AppError::Validation("身份画像名称不能为空".into()));
        }
        if input.author_name.trim().is_empty() {
            return Err(AppError::Validation("提交者姓名 (user.name) 不能为空".into()));
        }
        if input.author_email.trim().is_empty() {
            return Err(AppError::Validation("提交者邮箱 (user.email) 不能为空".into()));
        }
        self.db.save_git_profile(input)
    }

    pub fn delete_git_profile(&self, id: &str) -> AppResult<()> {
        self.db.delete_git_profile(id)
    }

    pub async fn apply_git_profile_to_repos(
        &self,
        profile_id: &str,
        local_repo_ids: &[String],
    ) -> AppResult<usize> {
        let profile = self
            .db
            .get_git_profile(profile_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到 Git 身份画像: {profile_id}")))?;
        let mut applied = 0usize;
        for rid in local_repo_ids {
            let Some(repo) = self.db.get_local_repo(rid)? else {
                continue;
            };
            let path = Path::new(&repo.canonical_path);
            if !path.is_dir() || !path.join(".git").exists() {
                continue;
            }
            self.git
                .set_local_config(path, "user.name", &profile.author_name)
                .await?;
            self.git
                .set_local_config(path, "user.email", &profile.author_email)
                .await?;
            if let Some(ref key) = profile.signing_key {
                if !key.trim().is_empty() {
                    self.git
                        .set_local_config(path, "user.signingkey", key.trim())
                        .await?;
                }
            }
            applied += 1;
        }
        if applied > 0 {
            self.events.emit_repos_updated();
        }
        Ok(applied)
    }

    pub async fn get_diagnostics(&self) -> AppResult<WorkspaceDiagnostics> {
        let git_version = self.git.git_version().await.ok();
        let git_lfs_version = probe_cli_version("git", &["lfs", "version"]).await;
        let gh_cli_version = probe_cli_version("gh", &["--version"]).await;
        let (local_cnt, remote_cnt, acc_cnt, col_cnt, job_cnt) = self.db.get_storage_counts()?;

        Ok(WorkspaceDiagnostics {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            git_version,
            git_lfs_version,
            gh_cli_version,
            db_local_repo_count: local_cnt,
            db_remote_repo_count: remote_cnt,
            db_account_count: acc_cnt,
            db_collection_count: col_cnt,
            db_batch_job_count: job_cnt,
        })
    }

    pub fn clear_finished_batch_jobs(&self) -> AppResult<usize> {
        self.db.clear_finished_batch_jobs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repodock_core::models::{LocalHealthState, LocalRepository};
    use repodock_core::traits::NoopBatchEventSink;
    use repodock_git::HybridGitEngine;
    use tempfile::TempDir;

    #[tokio::test]
    async fn clamps_settings_and_applies_git_profile_across_repos() {
        let db = Database::open_in_memory().unwrap();
        let git: Arc<dyn GitEngine> = Arc::new(HybridGitEngine::new());
        let svc = SettingsService::new(db.clone(), git.clone(), Arc::new(NoopBatchEventSink));

        let mut settings = svc.get_settings().unwrap();
        settings.scan_max_depth = 99;
        settings.batch_max_concurrency = 100;
        settings.background_sweep_interval_secs = 5;
        settings.default_branch_name = "  ".into();
        settings.default_github_host = "  GitHub.COM ".into();
        let saved = svc.update_settings(settings).unwrap();
        assert_eq!(saved.scan_max_depth, 10);
        assert_eq!(saved.batch_max_concurrency, 24);
        assert_eq!(saved.background_sweep_interval_secs, 30);
        assert_eq!(saved.default_branch_name, "main");
        assert_eq!(saved.default_github_host, "github.com");

        let tmp = TempDir::new().unwrap();
        let r1 = tmp.path().join("r1");
        let r2 = tmp.path().join("r2");
        git.init_repo(&r1, "main").await.unwrap();
        git.init_repo(&r2, "main").await.unwrap();

        let now = chrono::Utc::now().to_rfc3339();
        let l1 = db
            .upsert_local_repo(&LocalRepository {
                id: "l1".into(),
                canonical_path: r1.to_string_lossy().to_string(),
                display_name: "r1".into(),
                repo_fingerprint: None,
                health_state: LocalHealthState::Healthy,
                is_favorite: false,
                group_name: None,
                notes: None,
                last_opened_at: None,
                created_at: now.clone(),
                updated_at: now.clone(),
            })
            .unwrap();
        let l2 = db
            .upsert_local_repo(&LocalRepository {
                id: "l2".into(),
                canonical_path: r2.to_string_lossy().to_string(),
                display_name: "r2".into(),
                repo_fingerprint: None,
                health_state: LocalHealthState::Healthy,
                is_favorite: false,
                group_name: None,
                notes: None,
                last_opened_at: None,
                created_at: now.clone(),
                updated_at: now,
            })
            .unwrap();

        let profile = svc
            .save_git_profile(&SaveGitAuthorProfileInput {
                id: None,
                label: "Work Profile".into(),
                author_name: "Bob Engineer".into(),
                author_email: "bob@company.dev".into(),
                signing_key: Some("SIGNKEY99".into()),
                bound_host: Some("github.com".into()),
                is_default: true,
            })
            .unwrap();

        let count = svc
            .apply_git_profile_to_repos(&profile.id, &[l1.id, l2.id])
            .await
            .unwrap();
        assert_eq!(count, 2);

        for p in [&r1, &r2] {
            let cfg = git.list_local_config(p).await.unwrap();
            assert!(cfg.iter().any(|e| e.key == "user.name" && e.value == "Bob Engineer"));
            assert!(cfg.iter().any(|e| e.key == "user.email" && e.value == "bob@company.dev"));
            assert!(cfg.iter().any(|e| e.key == "user.signingkey" && e.value == "SIGNKEY99"));
        }

        let diag = svc.get_diagnostics().await.unwrap();
        assert!(diag.git_version.is_some());
        assert_eq!(diag.db_local_repo_count, 2);
    }
}
