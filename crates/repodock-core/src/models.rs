use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostingProvider {
    GitHub,
    GitHubEnterprise,
    GitLab,
    Gitea,
    Bitbucket,
    GenericGit,
}

impl HostingProvider {
    pub fn as_str(&self) -> &'static str {
        match self {
            HostingProvider::GitHub => "github",
            HostingProvider::GitHubEnterprise => "github_enterprise",
            HostingProvider::GitLab => "gitlab",
            HostingProvider::Gitea => "gitea",
            HostingProvider::Bitbucket => "bitbucket",
            HostingProvider::GenericGit => "generic_git",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "github" => HostingProvider::GitHub,
            "github_enterprise" => HostingProvider::GitHubEnterprise,
            "gitlab" => HostingProvider::GitLab,
            "gitea" => HostingProvider::Gitea,
            "bitbucket" => HostingProvider::Bitbucket,
            _ => HostingProvider::GenericGit,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteVisibility {
    Public,
    Private,
    Internal,
}

impl RemoteVisibility {
    pub fn as_str(&self) -> &'static str {
        match self {
            RemoteVisibility::Public => "public",
            RemoteVisibility::Private => "private",
            RemoteVisibility::Internal => "internal",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "public" => RemoteVisibility::Public,
            "internal" => RemoteVisibility::Internal,
            _ => RemoteVisibility::Private,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteSyncState {
    Active,
    Renamed,
    Transferred,
    DeletedOnRemote,
    Unauthorized,
}

impl RemoteSyncState {
    pub fn as_str(&self) -> &'static str {
        match self {
            RemoteSyncState::Active => "active",
            RemoteSyncState::Renamed => "renamed",
            RemoteSyncState::Transferred => "transferred",
            RemoteSyncState::DeletedOnRemote => "deleted_on_remote",
            RemoteSyncState::Unauthorized => "unauthorized",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "renamed" => RemoteSyncState::Renamed,
            "transferred" => RemoteSyncState::Transferred,
            "deleted_on_remote" => RemoteSyncState::DeletedOnRemote,
            "unauthorized" => RemoteSyncState::Unauthorized,
            _ => RemoteSyncState::Active,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalHealthState {
    Healthy,
    PathMissing,
    Corrupt,
}

impl LocalHealthState {
    pub fn as_str(&self) -> &'static str {
        match self {
            LocalHealthState::Healthy => "healthy",
            LocalHealthState::PathMissing => "path_missing",
            LocalHealthState::Corrupt => "corrupt",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "path_missing" => LocalHealthState::PathMissing,
            "corrupt" => LocalHealthState::Corrupt,
            _ => LocalHealthState::Healthy,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoOperationState {
    Normal,
    Merging,
    Rebasing,
    CherryPicking,
    Reverting,
    Bisecting,
}

impl RepoOperationState {
    pub fn as_str(&self) -> &'static str {
        match self {
            RepoOperationState::Normal => "normal",
            RepoOperationState::Merging => "merging",
            RepoOperationState::Rebasing => "rebasing",
            RepoOperationState::CherryPicking => "cherry_picking",
            RepoOperationState::Reverting => "reverting",
            RepoOperationState::Bisecting => "bisecting",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "merging" => RepoOperationState::Merging,
            "rebasing" => RepoOperationState::Rebasing,
            "cherry_picking" => RepoOperationState::CherryPicking,
            "reverting" => RepoOperationState::Reverting,
            "bisecting" => RepoOperationState::Bisecting,
            _ => RepoOperationState::Normal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub provider: HostingProvider,
    pub host: String,
    pub user_id: String,
    pub login: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub keyring_ref: String,
    pub scopes: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteRepository {
    pub id: String,
    pub account_id: Option<String>,
    pub provider: HostingProvider,
    pub host: String,
    pub provider_repo_id: String,
    pub owner_login: String,
    pub name: String,
    pub full_name: String,
    pub description: Option<String>,
    pub clone_url_https: String,
    pub clone_url_ssh: String,
    pub visibility: RemoteVisibility,
    pub default_branch: String,
    pub is_archived: bool,
    pub is_fork: bool,
    pub viewer_permission: String,
    pub topics: Vec<String>,
    pub primary_language: Option<String>,
    pub stargazers_count: i64,
    pub forks_count: i64,
    pub open_issues_count: i64,
    pub sync_state: RemoteSyncState,
    pub pushed_at: Option<String>,
    pub synced_at: String,
}

impl RemoteRepository {
    pub fn can_admin(&self) -> bool {
        self.viewer_permission.eq_ignore_ascii_case("ADMIN")
    }

    pub fn can_write(&self) -> bool {
        matches!(
            self.viewer_permission.to_ascii_uppercase().as_str(),
            "ADMIN" | "MAINTAIN" | "WRITE"
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalRepository {
    pub id: String,
    pub canonical_path: String,
    pub display_name: String,
    pub repo_fingerprint: Option<String>,
    pub health_state: LocalHealthState,
    pub is_favorite: bool,
    pub group_name: Option<String>,
    pub notes: Option<String>,
    pub last_opened_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalRemoteBinding {
    pub id: String,
    pub local_repo_id: String,
    pub remote_name: String,
    pub fetch_url: String,
    pub push_url: String,
    pub normalized_key: Option<String>,
    pub remote_repo_id: Option<String>,
    pub provider_hint: HostingProvider,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalStatusSummary {
    pub local_repo_id: Option<String>,
    pub head_branch: Option<String>,
    pub head_oid: Option<String>,
    pub is_detached: bool,
    pub upstream_ref: Option<String>,
    pub ahead_count: i64,
    pub behind_count: i64,
    pub staged_count: i64,
    pub unstaged_count: i64,
    pub untracked_count: i64,
    pub conflicted_count: i64,
    pub stash_count: i64,
    pub operation_state: RepoOperationState,
    pub has_lfs: bool,
    pub has_submodules: bool,
    pub last_commit_summary: Option<String>,
    pub last_commit_at: Option<String>,
    pub checked_at: String,
}

impl Default for LocalStatusSummary {
    fn default() -> Self {
        Self {
            local_repo_id: None,
            head_branch: None,
            head_oid: None,
            is_detached: false,
            upstream_ref: None,
            ahead_count: 0,
            behind_count: 0,
            staged_count: 0,
            unstaged_count: 0,
            untracked_count: 0,
            conflicted_count: 0,
            stash_count: 0,
            operation_state: RepoOperationState::Normal,
            has_lfs: false,
            has_submodules: false,
            last_commit_summary: None,
            last_commit_at: None,
            checked_at: chrono::Utc::now().to_rfc3339(),
        }
    }
}

impl LocalStatusSummary {
    pub fn total_dirty_count(&self) -> i64 {
        self.staged_count + self.unstaged_count + self.untracked_count + self.conflicted_count
    }

    pub fn is_dirty(&self) -> bool {
        self.total_dirty_count() > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoEntityKind {
    LocalOnly,
    RemoteOnly,
    Linked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub color: String,
    pub repo_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollectionKind {
    Static,
    Smart,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub kind: CollectionKind,
    pub icon: String,
    pub sort_order: i64,
    pub smart_rule_json: Option<String>,
    pub external_sync_target: Option<String>,
    pub item_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedRepositoryEntry {
    /// Unique row key ("local:<id>" or "remote:<id>")
    pub entry_key: String,
    pub kind: RepoEntityKind,
    pub local: Option<LocalRepository>,
    pub remote: Option<RemoteRepository>,
    pub remotes: Vec<LocalRemoteBinding>,
    /// Number of local clones linked to the same remote repository (for 1:N indicator)
    pub sibling_clone_count: i64,
    pub status: Option<LocalStatusSummary>,
    pub tags: Vec<Tag>,
    pub collection_ids: Vec<String>,
    pub display_name: String,
    pub primary_path_or_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredRepository {
    pub path: String,
    pub name: String,
    pub is_worktree: bool,
    pub already_registered: bool,
    pub remote_url: Option<String>,
    pub matched_missing_repo_id: Option<String>,
    pub matched_missing_repo_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoRelocateOutcome {
    pub scanned_count: usize,
    pub relocated: Vec<RelocatedRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelocatedRecord {
    pub local_repo_id: String,
    pub display_name: String,
    pub old_path: String,
    pub new_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Untracked,
    Conflicted,
    TypeChange,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkingFileChange {
    pub path: String,
    pub orig_path: Option<String>,
    pub staged: bool,
    pub unstaged: bool,
    pub kind: FileChangeKind,
    pub index_status: char,
    pub worktree_status: char,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLineKind {
    Context,
    Added,
    Deleted,
    Meta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub content: String,
    #[serde(default)]
    pub no_newline_at_eof: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffHunk {
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedDiff {
    pub file_path: String,
    pub staged: bool,
    pub is_binary: bool,
    #[serde(default)]
    pub is_new_file: bool,
    #[serde(default)]
    pub is_deleted_file: bool,
    pub truncated: bool,
    pub total_lines: usize,
    pub additions: usize,
    pub deletions: usize,
    pub hunks: Vec<DiffHunk>,
    pub raw_notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitSummary {
    pub oid: String,
    pub short_oid: String,
    pub summary: String,
    pub author_name: String,
    pub author_email: String,
    pub committed_at: String,
    pub parent_oids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchInfo {
    pub name: String,
    pub is_head: bool,
    pub is_remote: bool,
    pub target_oid: String,
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitConfigEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoStudioSnapshot {
    pub local_repo: LocalRepository,
    pub linked_remote: Option<RemoteRepository>,
    pub status: LocalStatusSummary,
    pub changes: Vec<WorkingFileChange>,
    pub branches: Vec<BranchInfo>,
    pub remotes: Vec<LocalRemoteBinding>,
    pub commits: Vec<CommitSummary>,
    pub config_entries: Vec<GitConfigEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RepoRemovalAction {
    RemoveFromCollection {
        collection_id: String,
        target_type: String,
        target_id: String,
    },
    UnregisterLocalRecord {
        local_repo_id: String,
    },
    DeleteLocalFiles {
        local_repo_id: String,
        move_to_trash: bool,
        confirmed_name: String,
    },
    DeleteRemoteRepository {
        remote_repo_id: String,
        confirmed_full_name: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RemoteMutation {
    Add { name: String, url: String },
    SetUrl { name: String, url: String, push_only: bool },
    Rename { old_name: String, new_name: String },
    Remove { name: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidebarCounts {
    pub all: i64,
    pub local_all: i64,
    pub remote_uncloned: i64,
    pub local_unpublished: i64,
    pub dirty_worktree: i64,
    pub needs_sync: i64,
    pub missing_path: i64,
    pub archived: i64,
    pub favorites: i64,
}

#[derive(Debug, Clone)]
pub struct GitAuthContext {
    pub host: String,
    pub username: String,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubOrg {
    pub login: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRemoteRepoInput {
    pub account_id: String,
    pub owner_org: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub visibility: RemoteVisibility,
    pub auto_init: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateRemoteRepoInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub visibility: Option<RemoteVisibility>,
    pub default_branch: Option<String>,
    pub is_archived: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collaborator {
    pub login: String,
    pub avatar_url: Option<String>,
    pub permission: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceFlowInitResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DeviceFlowPollStatus {
    Pending { interval: Option<u64> },
    SlowDown { interval: u64 },
    Complete { account: Account },
    Expired,
    AccessDenied,
    Error { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhCliDetectedAccount {
    pub host: String,
    pub login: String,
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSyncReport {
    pub account_id: String,
    pub host: String,
    pub total_fetched: usize,
    pub added_or_updated: usize,
    pub renamed_count: usize,
    pub transferred_count: usize,
    pub marked_deleted_count: usize,
    pub used_fallback_rest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloneRemoteRepoInput {
    pub remote_repo_id: String,
    pub parent_dir: String,
    pub folder_name: Option<String>,
    pub use_ssh: bool,
    pub group_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishLocalRepoInput {
    pub local_repo_id: String,
    pub account_id: String,
    pub owner_org: Option<String>,
    pub repo_name: String,
    pub description: Option<String>,
    pub visibility: RemoteVisibility,
    pub remote_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchDirection {
    Stage,
    Unstage,
    Discard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HunkLineSelection {
    pub hunk_index: usize,
    pub line_indices: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinePatchRequest {
    pub file_path: String,
    pub staged_source: bool,
    pub is_untracked: bool,
    pub direction: PatchDirection,
    pub selections: Vec<HunkLineSelection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitInput {
    pub summary: String,
    pub description: Option<String>,
    pub amend: bool,
    #[serde(default)]
    pub co_authors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoCommitOutcome {
    pub undone_oid: String,
    pub summary: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitFileChange {
    pub path: String,
    pub orig_path: Option<String>,
    pub kind: FileChangeKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitDetail {
    pub commit: CommitSummary,
    pub body: Option<String>,
    pub files: Vec<CommitFileChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchCompareResult {
    pub base_ref: String,
    pub head_ref: String,
    pub merge_base_oid: Option<String>,
    pub ahead_count: usize,
    pub behind_count: usize,
    pub commits: Vec<CommitSummary>,
    pub files: Vec<CommitFileChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum BranchAction {
    Create {
        name: String,
        start_point: Option<String>,
        checkout: bool,
    },
    Switch {
        name: String,
    },
    Rename {
        old_name: String,
        new_name: String,
    },
    Delete {
        name: String,
        force: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullStrategy {
    Merge,
    Rebase,
    FastForwardOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum HistoryRewriteAction {
    Merge { target_ref: String, no_ff: bool },
    MergeContinue,
    MergeAbort,
    Rebase { upstream_ref: String },
    RebaseContinue,
    RebaseSkip,
    RebaseAbort,
    CherryPick { commit_oid: String },
    CherryPickContinue,
    CherryPickAbort,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryOpOutcome {
    pub completed: bool,
    pub has_conflicts: bool,
    pub operation_state: RepoOperationState,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictHunk {
    pub index: usize,
    pub ours_label: String,
    pub theirs_label: String,
    pub start_line: usize,
    pub end_line: usize,
    pub ours_lines: Vec<String>,
    pub base_lines: Option<Vec<String>>,
    pub theirs_lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictedFileDetail {
    pub file_path: String,
    pub is_binary: bool,
    pub is_deleted_side: bool,
    pub raw_notice: Option<String>,
    pub hunks: Vec<ConflictHunk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictChoice {
    Ours,
    Theirs,
    BothOursFirst,
    BothTheirsFirst,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictHunkDecision {
    pub hunk_index: usize,
    pub choice: ConflictChoice,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "strategy", rename_all = "snake_case")]
pub enum ConflictResolutionStrategy {
    AcceptOurs,
    AcceptTheirs,
    ResolveHunks { decisions: Vec<ConflictHunkDecision> },
    MarkResolved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StashEntry {
    pub index: usize,
    pub stash_ref: String,
    pub message: String,
    pub oid: String,
    pub branch: Option<String>,
    pub committed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum StashAction {
    Push {
        message: Option<String>,
        include_untracked: bool,
    },
    Apply {
        stash_ref: String,
    },
    Pop {
        stash_ref: String,
    },
    Drop {
        stash_ref: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmoduleInfo {
    pub name: String,
    pub path: String,
    pub url: Option<String>,
    pub head_oid: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LfsStatusInfo {
    pub installed: bool,
    pub version: Option<String>,
    pub configured: bool,
    pub tracked_patterns: Vec<String>,
    pub pointer_file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoLockInfo {
    pub file_name: String,
    pub full_path: String,
    pub age_secs: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullRequestSummary {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub author_login: String,
    pub head_ref: String,
    pub head_sha: String,
    pub base_ref: String,
    pub html_url: String,
    pub updated_at: String,
    pub check_state: Option<String>,
    pub comments: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePullRequestInput {
    pub title: String,
    pub body: Option<String>,
    pub head: String,
    pub base: String,
    pub draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Comfortable,
    Compact,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkbenchLayoutMode {
    Table,
    Cards,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloneProtocol {
    Https,
    Ssh,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffViewMode {
    Unified,
    Split,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowHeaderStyle {
    Auto,
    Macos,
    Windows,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme_mode: ThemeMode,
    pub ui_density: UiDensity,
    pub window_header_style: WindowHeaderStyle,
    pub sidebar_collapsed: bool,
    pub default_workbench_layout: WorkbenchLayoutMode,
    pub show_preview_pane: bool,
    pub default_workspace_dir: Option<String>,
    pub scan_roots: Vec<String>,
    pub scan_max_depth: usize,
    pub preferred_clone_protocol: CloneProtocol,
    pub auto_watch_background_repos: bool,
    pub background_sweep_interval_secs: u64,
    pub default_branch_name: String,
    pub default_pull_strategy: PullStrategy,
    pub default_diff_mode: DiffViewMode,
    pub confirm_before_discard: bool,
    pub move_deleted_repos_to_trash: bool,
    pub batch_max_concurrency: usize,
    pub default_github_host: String,
    pub default_account_id: Option<String>,
    pub auto_check_updates: bool,
    pub update_repo: String,
    pub ignored_update_version: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Light,
            ui_density: UiDensity::Comfortable,
            window_header_style: WindowHeaderStyle::Auto,
            sidebar_collapsed: false,
            default_workbench_layout: WorkbenchLayoutMode::Table,
            show_preview_pane: false,
            default_workspace_dir: None,
            scan_roots: Vec::new(),
            scan_max_depth: 5,
            preferred_clone_protocol: CloneProtocol::Https,
            auto_watch_background_repos: true,
            background_sweep_interval_secs: 120,
            default_branch_name: "main".to_string(),
            default_pull_strategy: PullStrategy::Merge,
            default_diff_mode: DiffViewMode::Unified,
            confirm_before_discard: true,
            move_deleted_repos_to_trash: true,
            batch_max_concurrency: 6,
            default_github_host: "github.com".to_string(),
            default_account_id: None,
            auto_check_updates: true,
            update_repo: "ding8400/repo-dock".to_string(),
            ignored_update_version: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GlobalGitIdentity {
    pub user_name: Option<String>,
    pub user_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitAuthorProfile {
    pub id: String,
    pub label: String,
    pub author_name: String,
    pub author_email: String,
    pub signing_key: Option<String>,
    pub bound_host: Option<String>,
    pub is_default: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGitAuthorProfileInput {
    pub id: Option<String>,
    pub label: String,
    pub author_name: String,
    pub author_email: String,
    pub signing_key: Option<String>,
    pub bound_host: Option<String>,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountHealthStatus {
    pub account_id: String,
    pub login: String,
    pub host: String,
    pub valid: bool,
    pub scopes: Vec<String>,
    pub message: String,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDiagnostics {
    pub app_version: String,
    pub git_version: Option<String>,
    pub git_lfs_version: Option<String>,
    pub gh_cli_version: Option<String>,
    pub db_local_repo_count: i64,
    pub db_remote_repo_count: i64,
    pub db_account_count: i64,
    pub db_collection_count: i64,
    pub db_batch_job_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStatus {
    UpToDate,
    UpdateAvailable,
    NoReleaseYet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAssetInfo {
    pub name: String,
    pub download_url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub status: UpdateStatus,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub release_name: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
    pub matched_asset: Option<UpdateAssetInfo>,
    pub checked_at: String,
    pub message: String,
}
