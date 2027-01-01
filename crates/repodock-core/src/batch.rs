use serde::{Deserialize, Serialize};

use crate::models::{PullStrategy, RemoteVisibility};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TopicBatchMode {
    Add,
    Remove,
    Replace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BatchOperationKind {
    ScanAndImport {
        paths: Vec<String>,
        group_name: Option<String>,
    },
    CreateLocalRepos {
        parent_dir: String,
        names: Vec<String>,
        default_branch: String,
        group_name: Option<String>,
    },
    RefreshStatus,
    GitFetch {
        remote_name: Option<String>,
    },
    MoveLocalRepos {
        target_parent_dir: String,
    },
    AssignCollection {
        collection_id: String,
    },
    RemoveFromCollection {
        collection_id: String,
    },
    AssignTags {
        tag_ids: Vec<String>,
    },
    UnregisterLocalRepos,
    DeleteLocalFiles {
        move_to_trash: bool,
    },
    CreateRemoteRepos {
        account_id: String,
        owner_org: Option<String>,
        names: Vec<String>,
        description: Option<String>,
        visibility: RemoteVisibility,
        auto_init: bool,
    },
    CloneRemoteRepos {
        parent_dir: String,
        use_ssh: bool,
        group_name: Option<String>,
    },
    SetRemoteArchived {
        archived: bool,
    },
    SetRemoteVisibility {
        visibility: RemoteVisibility,
    },
    UpdateRemoteTopics {
        mode: TopicBatchMode,
        topics: Vec<String>,
    },
    UpdateRemoteDescription {
        description: String,
    },
    DeleteRemoteRepos,
    AssignRemoteCollection {
        collection_id: String,
    },
    RemoveRemoteFromCollection {
        collection_id: String,
    },
    AssignRemoteTags {
        tag_ids: Vec<String>,
    },
    PublishLocalRepos {
        account_id: String,
        owner_org: Option<String>,
        visibility: RemoteVisibility,
    },
    SyncRenamedRemoteUrls,
    GitPull {
        remote_name: Option<String>,
        strategy: PullStrategy,
    },
    GitPush {
        remote_name: Option<String>,
        set_upstream: bool,
    },
    UpdateLocalRemoteUrlPrefix {
        old_prefix: String,
        new_prefix: String,
    },
    SetLocalGitConfig {
        key: String,
        value: String,
    },
}

impl BatchOperationKind {
    pub fn label(&self) -> &'static str {
        match self {
            BatchOperationKind::ScanAndImport { .. } => "批量导入仓库",
            BatchOperationKind::CreateLocalRepos { .. } => "批量创建本地仓库",
            BatchOperationKind::RefreshStatus => "批量巡检状态",
            BatchOperationKind::GitFetch { .. } => "批量 Fetch",
            BatchOperationKind::MoveLocalRepos { .. } => "批量移动目录",
            BatchOperationKind::AssignCollection { .. } => "批量加入列表",
            BatchOperationKind::RemoveFromCollection { .. } => "批量移出列表",
            BatchOperationKind::AssignTags { .. } => "批量添加标签",
            BatchOperationKind::UnregisterLocalRepos => "批量注销本地记录",
            BatchOperationKind::DeleteLocalFiles {
                move_to_trash: true,
            } => "批量移入废纸篓",
            BatchOperationKind::DeleteLocalFiles {
                move_to_trash: false,
            } => "批量永久删除本地文件",
            BatchOperationKind::CreateRemoteRepos { .. } => "批量创建 GitHub 仓库",
            BatchOperationKind::CloneRemoteRepos { .. } => "批量克隆远程仓库",
            BatchOperationKind::SetRemoteArchived { archived: true } => "批量归档远程仓库",
            BatchOperationKind::SetRemoteArchived { archived: false } => "批量取消归档",
            BatchOperationKind::SetRemoteVisibility { .. } => "批量修改仓库可见性",
            BatchOperationKind::UpdateRemoteTopics { .. } => "批量修改 Topics",
            BatchOperationKind::UpdateRemoteDescription { .. } => "批量修改仓库描述",
            BatchOperationKind::DeleteRemoteRepos => "批量删除 GitHub 远程仓库",
            BatchOperationKind::AssignRemoteCollection { .. } => "批量将远程仓库加入列表",
            BatchOperationKind::RemoveRemoteFromCollection { .. } => "批量将远程仓库移出列表",
            BatchOperationKind::AssignRemoteTags { .. } => "批量为远程仓库打标签",
            BatchOperationKind::PublishLocalRepos { .. } => "批量发布本地仓库到 GitHub",
            BatchOperationKind::SyncRenamedRemoteUrls => "批量同步远程迁移地址",
            BatchOperationKind::GitPull { .. } => "批量 Pull",
            BatchOperationKind::GitPush { .. } => "批量 Push",
            BatchOperationKind::UpdateLocalRemoteUrlPrefix { .. } => "批量重写 Remote URL 前缀",
            BatchOperationKind::SetLocalGitConfig { .. } => "批量修改本地 Git 配置",
        }
    }

    pub fn is_high_risk(&self) -> bool {
        matches!(
            self,
            BatchOperationKind::DeleteLocalFiles { .. }
                | BatchOperationKind::MoveLocalRepos { .. }
                | BatchOperationKind::SetRemoteVisibility { .. }
                | BatchOperationKind::DeleteRemoteRepos
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchActionSpec {
    pub operation: BatchOperationKind,
    /// Target local repository IDs (or empty for ScanAndImport / CreateLocalRepos)
    pub target_ids: Vec<String>,
    pub max_concurrency: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreflightRiskLevel {
    Safe,
    Warning,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchPreflightItem {
    pub target_id: String,
    pub target_label: String,
    pub path: Option<String>,
    pub risk_level: PreflightRiskLevel,
    pub reasons: Vec<String>,
    pub dirty_files: i64,
    pub unpushed_commits: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchPreflightReport {
    pub operation_label: String,
    pub is_high_risk: bool,
    pub requires_confirmation_phrase: Option<String>,
    pub total_count: usize,
    pub safe_count: usize,
    pub warning_count: usize,
    pub blocked_count: usize,
    pub items: Vec<BatchPreflightItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchJobStatus {
    Queued,
    Running,
    Completed,
    PartialSuccess,
    Failed,
    Cancelled,
    Interrupted,
}

impl BatchJobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            BatchJobStatus::Queued => "queued",
            BatchJobStatus::Running => "running",
            BatchJobStatus::Completed => "completed",
            BatchJobStatus::PartialSuccess => "partial_success",
            BatchJobStatus::Failed => "failed",
            BatchJobStatus::Cancelled => "cancelled",
            BatchJobStatus::Interrupted => "interrupted",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "running" => BatchJobStatus::Running,
            "completed" => BatchJobStatus::Completed,
            "partial_success" => BatchJobStatus::PartialSuccess,
            "failed" => BatchJobStatus::Failed,
            "cancelled" => BatchJobStatus::Cancelled,
            "interrupted" => BatchJobStatus::Interrupted,
            _ => BatchJobStatus::Queued,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchItemStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
}

impl BatchItemStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            BatchItemStatus::Pending => "pending",
            BatchItemStatus::Running => "running",
            BatchItemStatus::Succeeded => "succeeded",
            BatchItemStatus::Failed => "failed",
            BatchItemStatus::Skipped => "skipped",
            BatchItemStatus::Cancelled => "cancelled",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "running" => BatchItemStatus::Running,
            "succeeded" => BatchItemStatus::Succeeded,
            "failed" => BatchItemStatus::Failed,
            "skipped" => BatchItemStatus::Skipped,
            "cancelled" => BatchItemStatus::Cancelled,
            _ => BatchItemStatus::Pending,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchJobItem {
    pub id: String,
    pub job_id: String,
    pub target_id: String,
    pub target_label: String,
    pub status: BatchItemStatus,
    pub error_message: Option<String>,
    pub detail: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchJob {
    pub id: String,
    pub label: String,
    pub operation_json: String,
    pub status: BatchJobStatus,
    pub total_items: i64,
    pub succeeded_items: i64,
    pub failed_items: i64,
    pub skipped_items: i64,
    pub cancelled_items: i64,
    pub created_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchJobDetail {
    pub job: BatchJob,
    pub items: Vec<BatchJobItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchProgressEvent {
    pub job: BatchJob,
    pub latest_item: Option<BatchJobItem>,
}
