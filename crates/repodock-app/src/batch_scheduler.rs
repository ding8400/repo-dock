use std::path::{Path, PathBuf};
use std::sync::Arc;

use dashmap::DashMap;
use repodock_core::batch::{
    BatchActionSpec, BatchItemStatus, BatchJob, BatchJobDetail, BatchJobItem, BatchJobStatus,
    BatchOperationKind, BatchPreflightItem, BatchPreflightReport, BatchProgressEvent,
    PreflightRiskLevel, TopicBatchMode,
};
use repodock_core::error::{AppError, AppResult};
use repodock_core::models::{
    CloneRemoteRepoInput, CreateRemoteRepoInput, PublishLocalRepoInput, UpdateRemoteRepoInput,
};
use repodock_core::traits::{BatchEventSink, GitEngine};
use repodock_db::Database;
use repodock_fs::delete_repo_dir;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::account_service::AccountService;
use crate::remote_service::RemoteRepoService;
use crate::unified_service::UnifiedRepoService;

#[derive(Clone)]
pub struct BatchTaskScheduler {
    db: Database,
    repos: UnifiedRepoService,
    remotes: RemoteRepoService,
    accounts: AccountService,
    git: Arc<dyn GitEngine>,
    events: Arc<dyn BatchEventSink>,
    cancel_tokens: Arc<DashMap<String, CancellationToken>>,
}

impl BatchTaskScheduler {
    pub fn new(
        db: Database,
        repos: UnifiedRepoService,
        remotes: RemoteRepoService,
        accounts: AccountService,
        git: Arc<dyn GitEngine>,
        events: Arc<dyn BatchEventSink>,
    ) -> Self {
        Self {
            db,
            repos,
            remotes,
            accounts,
            git,
            events,
            cancel_tokens: Arc::new(DashMap::new()),
        }
    }

    pub async fn preflight(&self, spec: &BatchActionSpec) -> AppResult<BatchPreflightReport> {
        let mut items = Vec::new();
        let mut safe_count = 0usize;
        let mut warning_count = 0usize;
        let mut blocked_count = 0usize;

        let mut push_item = |item: BatchPreflightItem| {
            match item.risk_level {
                PreflightRiskLevel::Safe => safe_count += 1,
                PreflightRiskLevel::Warning => warning_count += 1,
                PreflightRiskLevel::Blocked => blocked_count += 1,
            }
            items.push(item);
        };

        match &spec.operation {
            BatchOperationKind::ScanAndImport { paths, .. } => {
                for p in paths {
                    let path_buf = PathBuf::from(p);
                    let valid = path_buf.is_dir() && path_buf.join(".git").exists();
                    let label = path_buf
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| p.clone());
                    push_item(BatchPreflightItem {
                        target_id: p.clone(),
                        target_label: label,
                        path: Some(p.clone()),
                        risk_level: if valid {
                            PreflightRiskLevel::Safe
                        } else {
                            PreflightRiskLevel::Blocked
                        },
                        reasons: if valid {
                            vec![]
                        } else {
                            vec!["目录不存在或不包含 .git".into()]
                        },
                        dirty_files: 0,
                        unpushed_commits: 0,
                    });
                }
            }
            BatchOperationKind::CreateLocalRepos {
                parent_dir, names, ..
            } => {
                let parent = Path::new(parent_dir);
                for name in names {
                    let trimmed = name.trim();
                    let target = parent.join(trimmed);
                    let (risk_level, reasons) = if trimmed.is_empty()
                        || trimmed.contains('/')
                        || trimmed.contains('\\')
                    {
                        (PreflightRiskLevel::Blocked, vec!["非法仓库名称".into()])
                    } else if target.exists() {
                        (PreflightRiskLevel::Blocked, vec!["目标目录已存在".into()])
                    } else {
                        (PreflightRiskLevel::Safe, vec![])
                    };
                    push_item(BatchPreflightItem {
                        target_id: trimmed.to_string(),
                        target_label: trimmed.to_string(),
                        path: Some(target.to_string_lossy().to_string()),
                        risk_level,
                        reasons,
                        dirty_files: 0,
                        unpushed_commits: 0,
                    });
                }
            }
            BatchOperationKind::CreateRemoteRepos { names, .. } => {
                for name in names {
                    let trimmed = name.trim();
                    let valid = !trimmed.is_empty() && !trimmed.contains(' ') && !trimmed.contains('/');
                    push_item(BatchPreflightItem {
                        target_id: trimmed.to_string(),
                        target_label: trimmed.to_string(),
                        path: None,
                        risk_level: if valid {
                            PreflightRiskLevel::Safe
                        } else {
                            PreflightRiskLevel::Blocked
                        },
                        reasons: if valid {
                            vec![]
                        } else {
                            vec!["仓库名称非法（不能含空格或斜杠）".into()]
                        },
                        dirty_files: 0,
                        unpushed_commits: 0,
                    });
                }
            }
            op @ (BatchOperationKind::CloneRemoteRepos { .. }
            | BatchOperationKind::SetRemoteArchived { .. }
            | BatchOperationKind::SetRemoteVisibility { .. }
            | BatchOperationKind::UpdateRemoteTopics { .. }
            | BatchOperationKind::UpdateRemoteDescription { .. }
            | BatchOperationKind::DeleteRemoteRepos
            | BatchOperationKind::AssignRemoteCollection { .. }
            | BatchOperationKind::RemoveRemoteFromCollection { .. }
            | BatchOperationKind::AssignRemoteTags { .. }) => {
                for remote_id in &spec.target_ids {
                    let Some(remote) = self.db.get_remote_repo(remote_id)? else {
                        push_item(BatchPreflightItem {
                            target_id: remote_id.clone(),
                            target_label: remote_id.clone(),
                            path: None,
                            risk_level: PreflightRiskLevel::Blocked,
                            reasons: vec!["远程仓库记录不存在".into()],
                            dirty_files: 0,
                            unpushed_commits: 0,
                        });
                        continue;
                    };
                    let mut risk = PreflightRiskLevel::Safe;
                    let mut reasons = Vec::new();
                    match op {
                        BatchOperationKind::CloneRemoteRepos { parent_dir, .. } => {
                            let dest = Path::new(parent_dir).join(&remote.name);
                            if dest.exists() {
                                risk = PreflightRiskLevel::Blocked;
                                reasons.push(format!("目标目录已存在: {}", dest.display()));
                            }
                        }
                        BatchOperationKind::DeleteRemoteRepos => {
                            if !remote.can_admin() {
                                risk = PreflightRiskLevel::Blocked;
                                reasons.push(format!(
                                    "缺少 ADMIN 权限（当前: {}）",
                                    remote.viewer_permission
                                ));
                            } else {
                                let clones = self.db.list_local_clones_for_remote(&remote.id)?;
                                if !clones.is_empty() {
                                    risk = PreflightRiskLevel::Warning;
                                    reasons.push(format!(
                                        "本地有 {} 个关联克隆副本将失去远程源（本地文件保留）",
                                        clones.len()
                                    ));
                                }
                            }
                        }
                        BatchOperationKind::SetRemoteArchived { .. }
                        | BatchOperationKind::SetRemoteVisibility { .. }
                        | BatchOperationKind::UpdateRemoteDescription { .. } => {
                            if !remote.can_admin() {
                                risk = PreflightRiskLevel::Blocked;
                                reasons.push(format!(
                                    "缺少 ADMIN 权限（当前: {}）",
                                    remote.viewer_permission
                                ));
                            } else if matches!(op, BatchOperationKind::SetRemoteVisibility { .. }) {
                                risk = PreflightRiskLevel::Warning;
                                reasons.push("修改可见性将立即影响外部访问权限".into());
                            }
                        }
                        BatchOperationKind::UpdateRemoteTopics { .. } => {
                            if !remote.can_write() {
                                risk = PreflightRiskLevel::Blocked;
                                reasons.push(format!(
                                    "至少需要 WRITE 权限（当前: {}）",
                                    remote.viewer_permission
                                ));
                            }
                        }
                        _ => {}
                    }
                    push_item(BatchPreflightItem {
                        target_id: remote.id,
                        target_label: remote.full_name,
                        path: Some(remote.clone_url_https),
                        risk_level: risk,
                        reasons,
                        dirty_files: 0,
                        unpushed_commits: 0,
                    });
                }
            }
            op => {
                for repo_id in &spec.target_ids {
                    let Some(repo) = self.db.get_local_repo(repo_id)? else {
                        push_item(BatchPreflightItem {
                            target_id: repo_id.clone(),
                            target_label: repo_id.clone(),
                            path: None,
                            risk_level: PreflightRiskLevel::Blocked,
                            reasons: vec!["本地仓库记录不存在".into()],
                            dirty_files: 0,
                            unpushed_commits: 0,
                        });
                        continue;
                    };

                    let path = PathBuf::from(&repo.canonical_path);
                    let path_exists = path.is_dir() && path.join(".git").exists();
                    let live_status = if path_exists {
                        self.git.inspect_summary(&path).await.ok()
                    } else {
                        self.db.get_status_cache(&repo.id)?
                    };
                    let dirty = live_status
                        .as_ref()
                        .map(|s| s.total_dirty_count())
                        .unwrap_or(0);
                    let unpushed = live_status.as_ref().map(|s| s.ahead_count).unwrap_or(0);
                    let conflicts = live_status
                        .as_ref()
                        .map(|s| s.conflicted_count)
                        .unwrap_or(0);

                    let mut reasons = Vec::new();
                    let mut risk = PreflightRiskLevel::Safe;

                    match op {
                        BatchOperationKind::DeleteLocalFiles { move_to_trash } => {
                            if !path_exists {
                                reasons.push("磁盘目录已不存在，仅会清理应用记录".into());
                                risk = PreflightRiskLevel::Warning;
                            } else {
                                if dirty > 0 {
                                    reasons.push(format!("存在 {dirty} 个未提交变更"));
                                    risk = PreflightRiskLevel::Warning;
                                }
                                if unpushed > 0 {
                                    reasons.push(format!("存在 {unpushed} 个未推送提交"));
                                    risk = PreflightRiskLevel::Warning;
                                }
                                if !*move_to_trash {
                                    reasons.push("将执行永久删除，无法从废纸篓恢复".into());
                                    risk = PreflightRiskLevel::Warning;
                                }
                            }
                        }
                        BatchOperationKind::MoveLocalRepos { target_parent_dir } => {
                            if !path_exists {
                                reasons.push("原路径不存在，无法移动".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else {
                                let dest = Path::new(target_parent_dir).join(&repo.display_name);
                                if dest.exists() {
                                    reasons.push(format!("目标位置已存在同名目录: {}", dest.display()));
                                    risk = PreflightRiskLevel::Blocked;
                                } else if dirty > 0 || conflicts > 0 {
                                    reasons.push(format!("包含 {dirty} 个未提交变更"));
                                    risk = PreflightRiskLevel::Warning;
                                }
                            }
                        }
                        BatchOperationKind::GitFetch { .. } => {
                            if !path_exists {
                                reasons.push("路径已失效，请先重新定位".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if self.db.list_local_remotes(&repo.id)?.is_empty() {
                                reasons.push("未配置远程仓库，将被跳过".into());
                                risk = PreflightRiskLevel::Warning;
                            }
                        }
                        BatchOperationKind::PublishLocalRepos { .. } => {
                            if !path_exists {
                                reasons.push("路径已失效".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if !self.db.list_local_remotes(&repo.id)?.is_empty() {
                                reasons.push("已存在 Remote，跳过以免覆盖".into());
                                risk = PreflightRiskLevel::Warning;
                            }
                        }
                        BatchOperationKind::SyncRenamedRemoteUrls => {
                            if self.db.get_linked_remote_for_local(&repo.id)?.is_none() {
                                reasons.push("未关联远程仓库".into());
                                risk = PreflightRiskLevel::Blocked;
                            }
                        }
                        BatchOperationKind::GitPull { .. } => {
                            if !path_exists {
                                reasons.push("路径已失效".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if conflicts > 0 {
                                reasons.push("存在合并冲突，请先解决冲突".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if self.db.list_local_remotes(&repo.id)?.is_empty() {
                                reasons.push("未配置远程仓库，将被跳过".into());
                                risk = PreflightRiskLevel::Warning;
                            } else if dirty > 0 {
                                reasons.push(format!("存在 {dirty} 个未提交变更，Pull 可能产生冲突"));
                                risk = PreflightRiskLevel::Warning;
                            }
                        }
                        BatchOperationKind::GitPush { .. } => {
                            if !path_exists {
                                reasons.push("路径已失效".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if conflicts > 0 {
                                reasons.push("存在合并冲突".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if self.db.list_local_remotes(&repo.id)?.is_empty() {
                                reasons.push("未配置远程仓库，将被跳过".into());
                                risk = PreflightRiskLevel::Warning;
                            } else if unpushed == 0 {
                                reasons.push("无未推送提交，将被跳过".into());
                                risk = PreflightRiskLevel::Warning;
                            }
                        }
                        BatchOperationKind::UpdateLocalRemoteUrlPrefix { old_prefix, .. } => {
                            if !path_exists {
                                reasons.push("路径已失效".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if old_prefix.trim().is_empty() {
                                reasons.push("旧 URL 前缀不能为空".into());
                                risk = PreflightRiskLevel::Blocked;
                            }
                        }
                        BatchOperationKind::SetLocalGitConfig { key, .. } => {
                            if !path_exists {
                                reasons.push("路径已失效".into());
                                risk = PreflightRiskLevel::Blocked;
                            } else if key.trim().is_empty() {
                                reasons.push("配置键不能为空".into());
                                risk = PreflightRiskLevel::Blocked;
                            }
                        }
                        BatchOperationKind::RefreshStatus => {
                            if !path_exists {
                                reasons.push("路径已失效，巡检后将标记为缺失".into());
                                risk = PreflightRiskLevel::Warning;
                            }
                        }
                        BatchOperationKind::UnregisterLocalRepos => {
                            reasons.push("仅移除应用内记录，磁盘文件完整保留".into());
                        }
                        _ => {}
                    }

                    push_item(BatchPreflightItem {
                        target_id: repo.id,
                        target_label: repo.display_name,
                        path: Some(repo.canonical_path),
                        risk_level: risk,
                        reasons,
                        dirty_files: dirty,
                        unpushed_commits: unpushed,
                    });
                }
            }
        }

        let requires_confirmation_phrase = match &spec.operation {
            BatchOperationKind::DeleteLocalFiles {
                move_to_trash: false,
            } => Some("DELETE".into()),
            BatchOperationKind::DeleteLocalFiles {
                move_to_trash: true,
            } => Some("TRASH".into()),
            BatchOperationKind::DeleteRemoteRepos => Some("DELETE REMOTE".into()),
            BatchOperationKind::SetRemoteVisibility { .. } => Some("VISIBILITY".into()),
            _ => None,
        };

        Ok(BatchPreflightReport {
            operation_label: spec.operation.label().to_string(),
            is_high_risk: spec.operation.is_high_risk(),
            requires_confirmation_phrase,
            total_count: items.len(),
            safe_count,
            warning_count,
            blocked_count,
            items,
        })
    }

    pub async fn enqueue(&self, spec: BatchActionSpec) -> AppResult<String> {
        let now = chrono::Utc::now().to_rfc3339();
        let job_id = Uuid::new_v4().to_string();
        let op_json = serde_json::to_string(&spec.operation)
            .map_err(|e| AppError::Validation(format!("序列化任务失败: {e}")))?;

        let raw_targets: Vec<(String, String)> = match &spec.operation {
            BatchOperationKind::ScanAndImport { paths, .. } => paths
                .iter()
                .map(|p| {
                    let lbl = Path::new(p)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| p.clone());
                    (p.clone(), lbl)
                })
                .collect(),
            BatchOperationKind::CreateLocalRepos { names, .. }
            | BatchOperationKind::CreateRemoteRepos { names, .. } => names
                .iter()
                .map(|n| (n.trim().to_string(), n.trim().to_string()))
                .collect(),
            BatchOperationKind::CloneRemoteRepos { .. }
            | BatchOperationKind::SetRemoteArchived { .. }
            | BatchOperationKind::SetRemoteVisibility { .. }
            | BatchOperationKind::UpdateRemoteTopics { .. }
            | BatchOperationKind::UpdateRemoteDescription { .. }
            | BatchOperationKind::DeleteRemoteRepos
            | BatchOperationKind::AssignRemoteCollection { .. }
            | BatchOperationKind::RemoveRemoteFromCollection { .. }
            | BatchOperationKind::AssignRemoteTags { .. } => {
                let mut v = Vec::new();
                for tid in &spec.target_ids {
                    let lbl = self
                        .db
                        .get_remote_repo(tid)?
                        .map(|r| r.full_name)
                        .unwrap_or_else(|| tid.clone());
                    v.push((tid.clone(), lbl));
                }
                v
            }
            _ => {
                let mut v = Vec::new();
                for tid in &spec.target_ids {
                    let lbl = self
                        .db
                        .get_local_repo(tid)?
                        .map(|r| r.display_name)
                        .unwrap_or_else(|| tid.clone());
                    v.push((tid.clone(), lbl));
                }
                v
            }
        };

        let items: Vec<BatchJobItem> = raw_targets
            .into_iter()
            .map(|(tid, label)| BatchJobItem {
                id: Uuid::new_v4().to_string(),
                job_id: job_id.clone(),
                target_id: tid,
                target_label: label,
                status: BatchItemStatus::Pending,
                error_message: None,
                detail: None,
                started_at: None,
                finished_at: None,
            })
            .collect();

        let job = BatchJob {
            id: job_id.clone(),
            label: spec.operation.label().to_string(),
            operation_json: op_json,
            status: BatchJobStatus::Queued,
            total_items: items.len() as i64,
            succeeded_items: 0,
            failed_items: 0,
            skipped_items: 0,
            cancelled_items: 0,
            created_at: now,
            finished_at: None,
        };

        self.db.create_batch_job(&job, &items)?;
        self.events.emit_batch_progress(BatchProgressEvent {
            job,
            latest_item: None,
        });

        let cancel_token = CancellationToken::new();
        self.cancel_tokens
            .insert(job_id.clone(), cancel_token.clone());

        let default_concurrency = match &spec.operation {
            BatchOperationKind::GitFetch { .. } => 4,
            BatchOperationKind::CloneRemoteRepos { .. } => 3,
            BatchOperationKind::CreateRemoteRepos { .. }
            | BatchOperationKind::SetRemoteArchived { .. }
            | BatchOperationKind::SetRemoteVisibility { .. }
            | BatchOperationKind::UpdateRemoteTopics { .. }
            | BatchOperationKind::UpdateRemoteDescription { .. }
            | BatchOperationKind::DeleteRemoteRepos
            | BatchOperationKind::PublishLocalRepos { .. }
            | BatchOperationKind::MoveLocalRepos { .. }
            | BatchOperationKind::DeleteLocalFiles { .. } => 2,
            _ => self
                .db
                .get_app_settings()
                .map(|s| s.batch_max_concurrency.clamp(1, 24))
                .unwrap_or(6),
        };
        let concurrency = spec.max_concurrency.unwrap_or(default_concurrency).max(1);

        let scheduler = self.clone();
        let operation = spec.operation.clone();
        let job_id_bg = job_id.clone();

        tokio::spawn(async move {
            scheduler
                .run_job(job_id_bg, operation, items, concurrency, cancel_token)
                .await;
        });

        Ok(job_id)
    }

    async fn run_job(
        self,
        job_id: String,
        operation: BatchOperationKind,
        items: Vec<BatchJobItem>,
        concurrency: usize,
        cancel_token: CancellationToken,
    ) {
        let sem = Arc::new(Semaphore::new(concurrency));
        let mut handles = Vec::with_capacity(items.len());

        for item in items {
            let db = self.db.clone();
            let repos = self.repos.clone();
            let remotes = self.remotes.clone();
            let accounts = self.accounts.clone();
            let git = self.git.clone();
            let events = self.events.clone();
            let op = operation.clone();
            let tok = cancel_token.clone();
            let sem_c = sem.clone();
            let jid = job_id.clone();

            handles.push(tokio::spawn(async move {
                if tok.is_cancelled() {
                    let now = chrono::Utc::now().to_rfc3339();
                    if let Ok(updated_item) = db.update_batch_job_item(
                        &item.id,
                        BatchItemStatus::Cancelled,
                        None,
                        Some("任务已取消"),
                        Some(&now),
                        Some(&now),
                    ) {
                        if let Ok(j) = db.recompute_batch_job_counters(&jid, None, None) {
                            events.emit_batch_progress(BatchProgressEvent {
                                job: j,
                                latest_item: Some(updated_item),
                            });
                        }
                    }
                    return;
                }

                let Ok(_permit) = sem_c.acquire().await else {
                    return;
                };

                if tok.is_cancelled() {
                    let now = chrono::Utc::now().to_rfc3339();
                    let _ = db.update_batch_job_item(
                        &item.id,
                        BatchItemStatus::Cancelled,
                        None,
                        Some("任务已取消"),
                        Some(&now),
                        Some(&now),
                    );
                    if let Ok(j) = db.recompute_batch_job_counters(&jid, None, None) {
                        events.emit_batch_progress(BatchProgressEvent {
                            job: j,
                            latest_item: None,
                        });
                    }
                    return;
                }

                let started = chrono::Utc::now().to_rfc3339();
                if let Ok(running_item) = db.update_batch_job_item(
                    &item.id,
                    BatchItemStatus::Running,
                    None,
                    None,
                    Some(&started),
                    None,
                ) {
                    if let Ok(j) =
                        db.recompute_batch_job_counters(&jid, Some(BatchJobStatus::Running), None)
                    {
                        events.emit_batch_progress(BatchProgressEvent {
                            job: j,
                            latest_item: Some(running_item),
                        });
                    }
                }

                let outcome = execute_single_item(
                    &db,
                    &repos,
                    &remotes,
                    &accounts,
                    &git,
                    &op,
                    &item.target_id,
                    tok.clone(),
                )
                .await;
                let finished = chrono::Utc::now().to_rfc3339();

                let (status, err_msg, detail) = match outcome {
                    Ok(ItemOutcome::Succeeded(msg)) => (BatchItemStatus::Succeeded, None, Some(msg)),
                    Ok(ItemOutcome::Skipped(msg)) => (BatchItemStatus::Skipped, None, Some(msg)),
                    Err(AppError::Cancelled) => {
                        (BatchItemStatus::Cancelled, None, Some("任务已取消".into()))
                    }
                    Err(err) => (BatchItemStatus::Failed, Some(err.to_string()), None),
                };

                if let Ok(final_item) = db.update_batch_job_item(
                    &item.id,
                    status,
                    err_msg.as_deref(),
                    detail.as_deref(),
                    None,
                    Some(&finished),
                ) {
                    if let Ok(j) = db.recompute_batch_job_counters(&jid, None, None) {
                        events.emit_batch_progress(BatchProgressEvent {
                            job: j,
                            latest_item: Some(final_item),
                        });
                    }
                }
            }));
        }

        for h in handles {
            let _ = h.await;
        }

        let finished_at = chrono::Utc::now().to_rfc3339();
        if let Ok(final_job) =
            self.db
                .recompute_batch_job_counters(&job_id, None, Some(&finished_at))
        {
            self.events.emit_batch_progress(BatchProgressEvent {
                job: final_job,
                latest_item: None,
            });
        }
        self.cancel_tokens.remove(&job_id);
        self.events.emit_repos_updated();
    }

    pub fn cancel(&self, job_id: &str) -> AppResult<()> {
        if let Some(entry) = self.cancel_tokens.get(job_id) {
            entry.cancel();
        }
        Ok(())
    }

    pub async fn retry_failed(&self, job_id: &str) -> AppResult<String> {
        let detail = self
            .db
            .get_batch_job_detail(job_id)?
            .ok_or_else(|| AppError::NotFound(format!("未找到批量任务: {job_id}")))?;
        let op: BatchOperationKind = serde_json::from_str(&detail.job.operation_json)
            .map_err(|e| AppError::Validation(format!("解析原任务参数失败: {e}")))?;
        let failed_ids: Vec<String> = detail
            .items
            .into_iter()
            .filter(|i| {
                i.status == BatchItemStatus::Failed || i.status == BatchItemStatus::Cancelled
            })
            .map(|i| i.target_id)
            .collect();

        if failed_ids.is_empty() {
            return Err(AppError::Validation("该任务没有需要重试的失败项".into()));
        }

        let new_op = match op {
            BatchOperationKind::ScanAndImport { group_name, .. } => {
                BatchOperationKind::ScanAndImport {
                    paths: failed_ids.clone(),
                    group_name,
                }
            }
            BatchOperationKind::CreateLocalRepos {
                parent_dir,
                default_branch,
                group_name,
                ..
            } => BatchOperationKind::CreateLocalRepos {
                parent_dir,
                names: failed_ids.clone(),
                default_branch,
                group_name,
            },
            BatchOperationKind::CreateRemoteRepos {
                account_id,
                owner_org,
                description,
                visibility,
                auto_init,
                ..
            } => BatchOperationKind::CreateRemoteRepos {
                account_id,
                owner_org,
                names: failed_ids.clone(),
                description,
                visibility,
                auto_init,
            },
            other => other,
        };

        self.enqueue(BatchActionSpec {
            operation: new_op,
            target_ids: failed_ids,
            max_concurrency: None,
        })
        .await
    }

    pub fn list_jobs(&self, limit: i64) -> AppResult<Vec<BatchJob>> {
        self.db.list_batch_jobs(limit)
    }

    pub fn get_job_detail(&self, job_id: &str) -> AppResult<Option<BatchJobDetail>> {
        self.db.get_batch_job_detail(job_id)
    }
}

enum ItemOutcome {
    Succeeded(String),
    Skipped(String),
}

#[allow(clippy::too_many_arguments)]
async fn execute_single_item(
    db: &Database,
    repos: &UnifiedRepoService,
    remotes: &RemoteRepoService,
    accounts: &AccountService,
    git: &Arc<dyn GitEngine>,
    op: &BatchOperationKind,
    target_id: &str,
    cancel: CancellationToken,
) -> AppResult<ItemOutcome> {
    match op {
        BatchOperationKind::ScanAndImport { group_name, .. } => {
            let p = PathBuf::from(target_id);
            repos.import_local_repo(&p, group_name.as_deref()).await?;
            Ok(ItemOutcome::Succeeded("已导入".into()))
        }
        BatchOperationKind::CreateLocalRepos {
            parent_dir,
            default_branch,
            group_name,
            ..
        } => {
            let parent = PathBuf::from(parent_dir);
            repos
                .create_local_repo(&parent, target_id, default_branch, group_name.as_deref())
                .await?;
            Ok(ItemOutcome::Succeeded("已创建并纳管".into()))
        }
        BatchOperationKind::RefreshStatus => {
            repos.refresh_repo_status(target_id).await?;
            Ok(ItemOutcome::Succeeded("状态已刷新".into()))
        }
        BatchOperationKind::GitFetch { remote_name } => {
            let repo = db
                .get_local_repo(target_id)?
                .ok_or_else(|| AppError::NotFound("仓库记录不存在".into()))?;
            let local_remotes = db.list_local_remotes(&repo.id)?;
            if local_remotes.is_empty() {
                return Ok(ItemOutcome::Skipped("未配置远程仓库，已跳过".into()));
            }
            let chosen = if let Some(rn) = remote_name.as_deref() {
                local_remotes.iter().find(|b| b.remote_name == rn)
            } else {
                local_remotes
                    .iter()
                    .find(|b| b.remote_name == "origin")
                    .or_else(|| local_remotes.first())
            };
            let auth = chosen.and_then(|b| accounts.resolve_git_auth_for_url(&b.fetch_url, None));
            let p = PathBuf::from(&repo.canonical_path);
            let msg = git
                .fetch_remote_with_auth(&p, remote_name.as_deref(), auth.as_ref(), cancel)
                .await?;
            let _ = repos.refresh_repo_status(target_id).await;
            Ok(ItemOutcome::Succeeded(msg))
        }
        BatchOperationKind::MoveLocalRepos { target_parent_dir } => {
            repos
                .move_local_repo(target_id, Path::new(target_parent_dir))
                .await?;
            Ok(ItemOutcome::Succeeded("目录已移动并更新路径".into()))
        }
        BatchOperationKind::AssignCollection { collection_id } => {
            db.add_to_collection(collection_id, "local", &[target_id.to_string()])?;
            Ok(ItemOutcome::Succeeded("已加入列表".into()))
        }
        BatchOperationKind::RemoveFromCollection { collection_id } => {
            db.remove_from_collection(collection_id, "local", &[target_id.to_string()])?;
            Ok(ItemOutcome::Succeeded("已移出列表".into()))
        }
        BatchOperationKind::AssignTags { tag_ids } => {
            db.assign_tags_to_target("local", target_id, tag_ids, false)?;
            Ok(ItemOutcome::Succeeded("标签已应用".into()))
        }
        BatchOperationKind::UnregisterLocalRepos => {
            db.delete_local_repo_record(target_id)?;
            Ok(ItemOutcome::Succeeded("已注销记录（磁盘文件保留）".into()))
        }
        BatchOperationKind::DeleteLocalFiles { move_to_trash } => {
            let repo = db
                .get_local_repo(target_id)?
                .ok_or_else(|| AppError::NotFound("仓库记录不存在".into()))?;
            let path = PathBuf::from(&repo.canonical_path);
            if path.exists() {
                delete_repo_dir(&path, *move_to_trash)?;
            }
            db.delete_local_repo_record(target_id)?;
            Ok(ItemOutcome::Succeeded(if *move_to_trash {
                "已移入系统废纸篓"
            } else {
                "已永久删除"
            }
            .into()))
        }
        BatchOperationKind::CreateRemoteRepos {
            account_id,
            owner_org,
            description,
            visibility,
            auto_init,
            ..
        } => {
            let created = remotes
                .create_remote_repo(&CreateRemoteRepoInput {
                    account_id: account_id.clone(),
                    owner_org: owner_org.clone(),
                    name: target_id.to_string(),
                    description: description.clone(),
                    visibility: visibility.clone(),
                    auto_init: *auto_init,
                })
                .await?;
            Ok(ItemOutcome::Succeeded(format!("已创建 {}", created.full_name)))
        }
        BatchOperationKind::CloneRemoteRepos {
            parent_dir,
            use_ssh,
            group_name,
        } => {
            let cloned = repos
                .clone_remote_repo(
                    &CloneRemoteRepoInput {
                        remote_repo_id: target_id.to_string(),
                        parent_dir: parent_dir.clone(),
                        folder_name: None,
                        use_ssh: *use_ssh,
                        group_name: group_name.clone(),
                    },
                    cancel,
                )
                .await?;
            Ok(ItemOutcome::Succeeded(format!("已克隆至 {}", cloned.canonical_path)))
        }
        BatchOperationKind::SetRemoteArchived { archived } => {
            remotes
                .update_remote_repo(
                    target_id,
                    &UpdateRemoteRepoInput {
                        is_archived: Some(*archived),
                        ..Default::default()
                    },
                )
                .await?;
            Ok(ItemOutcome::Succeeded(if *archived {
                "已归档"
            } else {
                "已取消归档"
            }
            .into()))
        }
        BatchOperationKind::SetRemoteVisibility { visibility } => {
            remotes
                .update_remote_repo(
                    target_id,
                    &UpdateRemoteRepoInput {
                        visibility: Some(visibility.clone()),
                        ..Default::default()
                    },
                )
                .await?;
            Ok(ItemOutcome::Succeeded(format!("可见性已更新为 {}", visibility.as_str())))
        }
        BatchOperationKind::UpdateRemoteTopics { mode, topics } => {
            let remote = db
                .get_remote_repo(target_id)?
                .ok_or_else(|| AppError::NotFound("远程仓库不存在".into()))?;
            let mut next = remote.topics.clone();
            let normalized: Vec<String> = topics
                .iter()
                .map(|t| t.trim().to_ascii_lowercase())
                .filter(|t| !t.is_empty())
                .collect();
            match mode {
                TopicBatchMode::Replace => next = normalized,
                TopicBatchMode::Add => {
                    for t in normalized {
                        if !next.iter().any(|e| e.eq_ignore_ascii_case(&t)) {
                            next.push(t);
                        }
                    }
                }
                TopicBatchMode::Remove => {
                    next.retain(|e| !normalized.iter().any(|r| r.eq_ignore_ascii_case(e)));
                }
            }
            remotes.replace_topics(target_id, &next).await?;
            Ok(ItemOutcome::Succeeded("Topics 已更新".into()))
        }
        BatchOperationKind::UpdateRemoteDescription { description } => {
            remotes
                .update_remote_repo(
                    target_id,
                    &UpdateRemoteRepoInput {
                        description: Some(description.clone()),
                        ..Default::default()
                    },
                )
                .await?;
            Ok(ItemOutcome::Succeeded("描述已更新".into()))
        }
        BatchOperationKind::DeleteRemoteRepos => {
            let remote = db
                .get_remote_repo(target_id)?
                .ok_or_else(|| AppError::NotFound("远程仓库不存在".into()))?;
            remotes
                .delete_remote_repo(&remote.id, &remote.full_name)
                .await?;
            Ok(ItemOutcome::Succeeded(format!("已删除远程仓库 {}", remote.full_name)))
        }
        BatchOperationKind::AssignRemoteCollection { collection_id } => {
            db.add_to_collection(collection_id, "remote", &[target_id.to_string()])?;
            Ok(ItemOutcome::Succeeded("已加入列表".into()))
        }
        BatchOperationKind::RemoveRemoteFromCollection { collection_id } => {
            db.remove_from_collection(collection_id, "remote", &[target_id.to_string()])?;
            Ok(ItemOutcome::Succeeded("已移出列表".into()))
        }
        BatchOperationKind::AssignRemoteTags { tag_ids } => {
            db.assign_tags_to_target("remote", target_id, tag_ids, false)?;
            Ok(ItemOutcome::Succeeded("标签已应用".into()))
        }
        BatchOperationKind::PublishLocalRepos {
            account_id,
            owner_org,
            visibility,
        } => {
            let local = db
                .get_local_repo(target_id)?
                .ok_or_else(|| AppError::NotFound("本地仓库不存在".into()))?;
            if !db.list_local_remotes(&local.id)?.is_empty() {
                return Ok(ItemOutcome::Skipped("已关联远程，已跳过发布".into()));
            }
            repos
                .publish_local_repo(
                    &PublishLocalRepoInput {
                        local_repo_id: local.id.clone(),
                        account_id: account_id.clone(),
                        owner_org: owner_org.clone(),
                        repo_name: local.display_name,
                        description: None,
                        visibility: visibility.clone(),
                        remote_name: Some("origin".into()),
                    },
                    cancel,
                )
                .await?;
            Ok(ItemOutcome::Succeeded("已发布至 GitHub".into()))
        }
        BatchOperationKind::SyncRenamedRemoteUrls => {
            repos
                .sync_local_remote_url_with_linked_remote(target_id)
                .await?;
            Ok(ItemOutcome::Succeeded("本地 Remote URL 已同步".into()))
        }
        BatchOperationKind::GitPull {
            remote_name,
            strategy,
        } => {
            let local_remotes = db.list_local_remotes(target_id)?;
            if local_remotes.is_empty() {
                return Ok(ItemOutcome::Skipped("未配置远程仓库，已跳过".into()));
            }
            let msg = repos
                .studio_pull(target_id, remote_name.as_deref(), strategy)
                .await?;
            Ok(ItemOutcome::Succeeded(msg))
        }
        BatchOperationKind::GitPush {
            remote_name,
            set_upstream,
        } => {
            let local_remotes = db.list_local_remotes(target_id)?;
            if local_remotes.is_empty() {
                return Ok(ItemOutcome::Skipped("未配置远程仓库，已跳过".into()));
            }
            let status = db.get_status_cache(target_id)?;
            if !set_upstream && status.as_ref().map(|s| s.ahead_count == 0).unwrap_or(false) {
                return Ok(ItemOutcome::Skipped("无未推送提交，已跳过".into()));
            }
            let msg = repos
                .studio_push(target_id, remote_name.as_deref(), *set_upstream, false)
                .await?;
            Ok(ItemOutcome::Succeeded(msg))
        }
        BatchOperationKind::UpdateLocalRemoteUrlPrefix {
            old_prefix,
            new_prefix,
        } => {
            let repo = db
                .get_local_repo(target_id)?
                .ok_or_else(|| AppError::NotFound("仓库不存在".into()))?;
            let path = PathBuf::from(&repo.canonical_path);
            let local_remotes = db.list_local_remotes(&repo.id)?;
            let mut updated_count = 0usize;
            for r in local_remotes {
                if r.fetch_url.starts_with(old_prefix.as_str()) {
                    let next_url = format!(
                        "{new_prefix}{}",
                        &r.fetch_url[old_prefix.len()..]
                    );
                    git.set_remote_url(&path, &r.remote_name, &next_url, false)
                        .await?;
                    updated_count += 1;
                }
            }
            if updated_count == 0 {
                return Ok(ItemOutcome::Skipped("无匹配前缀的 Remote".into()));
            }
            let _ = repos.refresh_repo_status(target_id).await;
            Ok(ItemOutcome::Succeeded(format!("已更新 {updated_count} 个 Remote")))
        }
        BatchOperationKind::SetLocalGitConfig { key, value } => {
            repos.set_local_git_config(target_id, key, value).await?;
            Ok(ItemOutcome::Succeeded(format!("已设置 {key}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppServices;
    use repodock_core::models::{CollectionKind, LocalHealthState, RemoteVisibility, RepoRemovalAction};
    use repodock_github::MockHttpTransport;
    use serde_json::json;
    use std::process::Command as StdCommand;
    use std::time::Duration;
    use tempfile::TempDir;

    fn make_commit(dir: &Path, msg: &str) {
        std::fs::write(dir.join("README.md"), msg).unwrap();
        let _ = StdCommand::new("git").current_dir(dir).args(["add", "."]).status();
        let status = StdCommand::new("git")
            .current_dir(dir)
            .args(["commit", "-m", msg])
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "t@repodock.dev")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "t@repodock.dev")
            .status()
            .unwrap();
        assert!(status.success());
    }

    async fn wait_job_done(batch: &BatchTaskScheduler, job_id: &str) -> BatchJobDetail {
        for _ in 0..80 {
            let d = batch.get_job_detail(job_id).unwrap().unwrap();
            if d.job.finished_at.is_some() {
                return d;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("batch job {job_id} did not complete in time");
    }

    #[tokio::test]
    async fn scan_import_external_move_and_fingerprint_auto_relocation() {
        let tmp = TempDir::new().unwrap();
        let root_a = tmp.path().join("workspace-a");
        let root_b = tmp.path().join("workspace-b");
        std::fs::create_dir_all(&root_a).unwrap();
        std::fs::create_dir_all(&root_b).unwrap();

        let db = Database::open_in_memory().unwrap();
        let svc = AppServices::new_for_test(db.clone(), Arc::new(MockHttpTransport::new()), None);

        let repo = svc
            .repos
            .create_local_repo(&root_a, "alpha", "main", Some("core"))
            .await
            .unwrap();
        make_commit(&PathBuf::from(&repo.canonical_path), "init alpha");
        let repo = svc
            .repos
            .import_local_repo(&PathBuf::from(&repo.canonical_path), Some("core"))
            .await
            .unwrap();
        assert!(repo.repo_fingerprint.as_deref().unwrap().starts_with("root:"));

        let tag = svc.collections.create_tag("keep-me", Some("#0ea5e9")).unwrap();
        svc.collections
            .set_entity_tags("local", &repo.id, &[tag.id.clone()], true)
            .unwrap();
        let col = svc
            .collections
            .save_collection(None, "Pinned", CollectionKind::Static, None, None, None)
            .unwrap();
        svc.collections
            .assign_items(&col.id, "local", &[repo.id.clone()])
            .unwrap();

        let moved_path = root_b.join("alpha-renamed");
        std::fs::rename(&repo.canonical_path, &moved_path).unwrap();

        let missing = svc.repos.refresh_repo_status(&repo.id).await.unwrap();
        assert_eq!(missing.health_state, LocalHealthState::PathMissing);

        let outcome = svc
            .repos
            .auto_relocate_missing_repos(&[root_b.clone()], 4)
            .await
            .unwrap();
        assert_eq!(outcome.relocated.len(), 1);
        assert_eq!(outcome.relocated[0].local_repo_id, repo.id);

        let entries = svc.repos.query(&Default::default()).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].tags.len(), 1);
        assert_eq!(entries[0].collection_ids.len(), 1);
        assert_eq!(entries[0].display_name, "alpha-renamed");
    }

    #[tokio::test]
    async fn batch_fault_isolation_and_retry_failed_only() {
        let tmp = TempDir::new().unwrap();
        let db = Database::open_in_memory().unwrap();
        let svc = AppServices::new_for_test(db.clone(), Arc::new(MockHttpTransport::new()), None);

        let valid_dir = tmp.path().join("valid-repo");
        svc.repos
            .create_local_repo(tmp.path(), "valid-repo", "main", None)
            .await
            .unwrap();
        let bad_dir = tmp.path().join("not-a-repo");
        std::fs::create_dir_all(&bad_dir).unwrap();

        let job_id = svc
            .batch
            .enqueue(BatchActionSpec {
                operation: BatchOperationKind::ScanAndImport {
                    paths: vec![
                        valid_dir.to_string_lossy().to_string(),
                        bad_dir.to_string_lossy().to_string(),
                    ],
                    group_name: Some("batch".into()),
                },
                target_ids: vec![],
                max_concurrency: Some(2),
            })
            .await
            .unwrap();

        let detail = wait_job_done(&svc.batch, &job_id).await;
        assert_eq!(detail.job.status, BatchJobStatus::PartialSuccess);
        assert_eq!(detail.job.succeeded_items, 1);
        assert_eq!(detail.job.failed_items, 1);

        svc.git.init_repo(&bad_dir, "main").await.unwrap();
        let retry_job_id = svc.batch.retry_failed(&job_id).await.unwrap();
        let retry_detail = wait_job_done(&svc.batch, &retry_job_id).await;
        assert_eq!(retry_detail.job.total_items, 1);
        assert_eq!(retry_detail.job.succeeded_items, 1);
        assert_eq!(retry_detail.job.status, BatchJobStatus::Completed);
    }

    #[tokio::test]
    async fn removal_levels_preserve_disk_files_on_unregister_and_remove_from_list() {
        let tmp = TempDir::new().unwrap();
        let db = Database::open_in_memory().unwrap();
        let svc = AppServices::new_for_test(db, Arc::new(MockHttpTransport::new()), None);

        let repo = svc
            .repos
            .create_local_repo(tmp.path(), "safe-repo", "main", None)
            .await
            .unwrap();
        let col = svc
            .collections
            .save_collection(None, "Temp", CollectionKind::Static, None, None, None)
            .unwrap();
        svc.collections
            .assign_items(&col.id, "local", &[repo.id.clone()])
            .unwrap();

        svc.repos
            .execute_removal(RepoRemovalAction::RemoveFromCollection {
                collection_id: col.id.clone(),
                target_type: "local".into(),
                target_id: repo.id.clone(),
            })
            .await
            .unwrap();
        assert!(svc.db.get_local_repo(&repo.id).unwrap().is_some());

        svc.repos
            .execute_removal(RepoRemovalAction::UnregisterLocalRecord {
                local_repo_id: repo.id.clone(),
            })
            .await
            .unwrap();
        assert!(svc.db.get_local_repo(&repo.id).unwrap().is_none());
        assert!(PathBuf::from(&repo.canonical_path).join(".git").exists());
    }

    #[tokio::test]
    async fn github_login_sync_permission_preflight_and_batch_delete_remote() {
        let mock = Arc::new(MockHttpTransport::new());
        // 1. PAT login GET /user
        mock.push_json_with_headers(
            200,
            vec![("x-oauth-scopes", "repo, delete_repo")],
            json!({ "id": 7, "login": "acme", "name": "Acme Owner" }),
        );
        // 2. GraphQL sync returns 1 ADMIN repo + 1 READ repo
        mock.push_json(
            200,
            json!({
                "data": {
                    "viewer": {
                        "repositories": {
                            "pageInfo": { "hasNextPage": false, "endCursor": null },
                            "nodes": [
                                {
                                    "databaseId": 501,
                                    "name": "admin-repo",
                                    "nameWithOwner": "acme/admin-repo",
                                    "owner": { "login": "acme" },
                                    "url": "https://github.com/acme/admin-repo",
                                    "sshUrl": "git@github.com:acme/admin-repo.git",
                                    "visibility": "PRIVATE",
                                    "defaultBranchRef": { "name": "main" },
                                    "isArchived": false,
                                    "isFork": false,
                                    "viewerPermission": "ADMIN",
                                    "stargazerCount": 0,
                                    "forkCount": 0,
                                    "issues": { "totalCount": 0 },
                                    "repositoryTopics": { "nodes": [] }
                                },
                                {
                                    "databaseId": 502,
                                    "name": "readonly-repo",
                                    "nameWithOwner": "other/readonly-repo",
                                    "owner": { "login": "other" },
                                    "url": "https://github.com/other/readonly-repo",
                                    "sshUrl": "git@github.com:other/readonly-repo.git",
                                    "visibility": "PUBLIC",
                                    "defaultBranchRef": { "name": "main" },
                                    "isArchived": false,
                                    "isFork": false,
                                    "viewerPermission": "READ",
                                    "stargazerCount": 12,
                                    "forkCount": 3,
                                    "issues": { "totalCount": 1 },
                                    "repositoryTopics": { "nodes": [] }
                                }
                            ]
                        }
                    }
                }
            }),
        );

        let db = Database::open_in_memory().unwrap();
        let svc = AppServices::new_for_test(db.clone(), mock.clone(), None);

        let acc = svc
            .accounts
            .login_with_pat("github.com", "ghp_mock_token")
            .await
            .unwrap();
        assert_eq!(acc.login, "acme");

        let sync = svc.remotes.sync_account_repos(&acc.id).await.unwrap();
        assert_eq!(sync.total_fetched, 2);

        let remotes = db.list_all_remote_repos().unwrap();
        let admin_repo = remotes.iter().find(|r| r.name == "admin-repo").unwrap();
        let ro_repo = remotes.iter().find(|r| r.name == "readonly-repo").unwrap();

        // Preflight blocks READ-only repo for DeleteRemoteRepos
        let preflight = svc
            .batch
            .preflight(&BatchActionSpec {
                operation: BatchOperationKind::DeleteRemoteRepos,
                target_ids: vec![admin_repo.id.clone(), ro_repo.id.clone()],
                max_concurrency: None,
            })
            .await
            .unwrap();
        assert_eq!(preflight.safe_count, 1);
        assert_eq!(preflight.blocked_count, 1);
        assert_eq!(preflight.requires_confirmation_phrase.as_deref(), Some("DELETE REMOTE"));

        // Batch Delete executes ONLY the admin repo
        mock.push_json(204, json!(null));
        let job_id = svc
            .batch
            .enqueue(BatchActionSpec {
                operation: BatchOperationKind::DeleteRemoteRepos,
                target_ids: vec![admin_repo.id.clone()],
                max_concurrency: Some(1),
            })
            .await
            .unwrap();
        let detail = wait_job_done(&svc.batch, &job_id).await;
        assert_eq!(detail.job.status, BatchJobStatus::Completed);
        assert!(db.get_remote_repo(&admin_repo.id).unwrap().is_none());

        // Visibility change requires VISIBILITY confirmation phrase
        let vis_pf = svc
            .batch
            .preflight(&BatchActionSpec {
                operation: BatchOperationKind::SetRemoteVisibility {
                    visibility: RemoteVisibility::Public,
                },
                target_ids: vec![ro_repo.id.clone()],
                max_concurrency: None,
            })
            .await
            .unwrap();
        assert_eq!(vis_pf.requires_confirmation_phrase.as_deref(), Some("VISIBILITY"));
        assert_eq!(vis_pf.blocked_count, 1);
    }

    #[tokio::test]
    async fn batch_push_pull_and_config_across_clones() {
        let tmp = TempDir::new().unwrap();
        let bare = tmp.path().join("origin.git");
        let status = StdCommand::new("git")
            .args(["init", "--bare", "-b", "main", bare.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(status.success());

        let db = Database::open_in_memory().unwrap();
        let svc = AppServices::new_for_test(db.clone(), Arc::new(MockHttpTransport::new()), None);

        let repo_a = svc
            .repos
            .create_local_repo(tmp.path(), "clone-a", "main", None)
            .await
            .unwrap();
        let pa = PathBuf::from(&repo_a.canonical_path);
        svc.git
            .add_remote(&pa, "origin", bare.to_str().unwrap())
            .await
            .unwrap();
        make_commit(&pa, "initial");
        svc.repos.refresh_repo_status(&repo_a.id).await.unwrap();

        // Batch set git config
        let cfg_job = svc
            .batch
            .enqueue(BatchActionSpec {
                operation: BatchOperationKind::SetLocalGitConfig {
                    key: "user.name".into(),
                    value: "BatchBot".into(),
                },
                target_ids: vec![repo_a.id.clone()],
                max_concurrency: None,
            })
            .await
            .unwrap();
        assert_eq!(wait_job_done(&svc.batch, &cfg_job).await.job.status, BatchJobStatus::Completed);
        let cfg = svc.git.list_local_config(&pa).await.unwrap();
        assert!(cfg.iter().any(|c| c.key == "user.name" && c.value == "BatchBot"));

        // Batch push initial commit with set_upstream = true
        let push_job = svc
            .batch
            .enqueue(BatchActionSpec {
                operation: BatchOperationKind::GitPush {
                    remote_name: Some("origin".into()),
                    set_upstream: true,
                },
                target_ids: vec![repo_a.id.clone()],
                max_concurrency: None,
            })
            .await
            .unwrap();
        assert_eq!(wait_job_done(&svc.batch, &push_job).await.job.status, BatchJobStatus::Completed);

        // Clone into clone-b, add a commit in clone-b and push, then batch pull in clone-a!
        let pb = tmp.path().join("clone-b");
        svc.git
            .clone_repo(bare.to_str().unwrap(), &pb, None, CancellationToken::new())
            .await
            .unwrap();
        make_commit(&pb, "from clone-b");
        svc.git
            .push_remote(&pb, "origin", "main", false, None, CancellationToken::new())
            .await
            .unwrap();

        let pull_job = svc
            .batch
            .enqueue(BatchActionSpec {
                operation: BatchOperationKind::GitPull {
                    remote_name: Some("origin".into()),
                    strategy: repodock_core::models::PullStrategy::FastForwardOnly,
                },
                target_ids: vec![repo_a.id.clone()],
                max_concurrency: None,
            })
            .await
            .unwrap();
        assert_eq!(wait_job_done(&svc.batch, &pull_job).await.job.status, BatchJobStatus::Completed);
        assert_eq!(std::fs::read_to_string(pa.join("README.md")).unwrap(), "from clone-b");
    }
}
