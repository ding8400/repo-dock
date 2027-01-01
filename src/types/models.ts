export type HostingProvider =
  | 'github'
  | 'github_enterprise'
  | 'gitlab'
  | 'gitea'
  | 'bitbucket'
  | 'generic_git';

export type RemoteVisibility = 'public' | 'private' | 'internal';

export type RemoteSyncState =
  | 'active'
  | 'renamed'
  | 'transferred'
  | 'deleted_on_remote'
  | 'unauthorized';

export type LocalHealthState = 'healthy' | 'path_missing' | 'corrupt';

export type RepoOperationState =
  | 'normal'
  | 'merging'
  | 'rebasing'
  | 'cherry_picking'
  | 'reverting'
  | 'bisecting';

export type RepoEntityKind = 'local_only' | 'remote_only' | 'linked';

export interface RemoteRepository {
  id: string;
  account_id: string | null;
  provider: HostingProvider;
  host: string;
  provider_repo_id: string;
  owner_login: string;
  name: string;
  full_name: string;
  description: string | null;
  clone_url_https: string;
  clone_url_ssh: string;
  visibility: RemoteVisibility;
  default_branch: string;
  is_archived: boolean;
  is_fork: boolean;
  viewer_permission: string;
  topics: string[];
  primary_language: string | null;
  stargazers_count: number;
  forks_count: number;
  open_issues_count: number;
  sync_state: RemoteSyncState;
  pushed_at: string | null;
  synced_at: string;
}

export interface LocalRepository {
  id: string;
  canonical_path: string;
  display_name: string;
  repo_fingerprint: string | null;
  health_state: LocalHealthState;
  is_favorite: boolean;
  group_name: string | null;
  notes: string | null;
  last_opened_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface LocalRemoteBinding {
  id: string;
  local_repo_id: string;
  remote_name: string;
  fetch_url: string;
  push_url: string;
  normalized_key: string | null;
  remote_repo_id: string | null;
  provider_hint: HostingProvider;
}

export interface LocalStatusSummary {
  local_repo_id: string | null;
  head_branch: string | null;
  head_oid: string | null;
  is_detached: boolean;
  upstream_ref: string | null;
  ahead_count: number;
  behind_count: number;
  staged_count: number;
  unstaged_count: number;
  untracked_count: number;
  conflicted_count: number;
  stash_count: number;
  operation_state: RepoOperationState;
  has_lfs: boolean;
  has_submodules: boolean;
  last_commit_summary: string | null;
  last_commit_at: string | null;
  checked_at: string;
}

export interface Tag {
  id: string;
  name: string;
  color: string;
  repo_count: number;
}

export type CollectionKind = 'static' | 'smart';

export interface Collection {
  id: string;
  name: string;
  kind: CollectionKind;
  icon: string;
  sort_order: number;
  smart_rule_json: string | null;
  external_sync_target: string | null;
  item_count: number;
  created_at: string;
  updated_at: string;
}

export interface UnifiedRepositoryEntry {
  entry_key: string;
  kind: RepoEntityKind;
  local: LocalRepository | null;
  remote: RemoteRepository | null;
  remotes: LocalRemoteBinding[];
  sibling_clone_count: number;
  status: LocalStatusSummary | null;
  tags: Tag[];
  collection_ids: string[];
  display_name: string;
  primary_path_or_url: string;
}

export type BuiltInSmartView =
  | 'all'
  | 'local_all'
  | 'remote_uncloned'
  | 'local_unpublished'
  | 'dirty_worktree'
  | 'needs_sync'
  | 'missing_path'
  | 'archived'
  | 'favorites';

export type RepoSortField =
  | 'name'
  | 'last_activity'
  | 'last_opened'
  | 'dirty_count'
  | 'ahead_count'
  | 'behind_count'
  | 'path';

export type SortDirection = 'asc' | 'desc';

export type FilterLogic = 'and' | 'or';

export type FilterPredicate =
  | { field: 'scope'; value: 'any' | 'local_only' | 'remote_only' | 'linked' | 'has_local' | 'has_remote' }
  | { field: 'is_dirty'; value: boolean }
  | { field: 'has_unpushed'; value: boolean }
  | { field: 'needs_pull'; value: boolean }
  | { field: 'is_unpublished'; value: boolean }
  | { field: 'health_state'; value: LocalHealthState }
  | { field: 'visibility'; value: RemoteVisibility }
  | { field: 'is_archived'; value: boolean }
  | { field: 'is_favorite'; value: boolean }
  | { field: 'language_in'; value: string[] }
  | { field: 'tag_in'; value: string[] }
  | { field: 'group_equals'; value: string }
  | { field: 'branch_equals'; value: string }
  | { field: 'inactive_days_greater_than'; value: number }
  | { field: 'search_query'; value: string };

export interface SmartFilterRule {
  logic: FilterLogic;
  predicates: FilterPredicate[];
}

export interface RepositoryQuery {
  view?: BuiltInSmartView | null;
  collection_id?: string | null;
  tag_id?: string | null;
  group_name?: string | null;
  search?: string | null;
  extra_rule?: SmartFilterRule | null;
  sort_by?: RepoSortField;
  sort_dir?: SortDirection;
  limit?: number;
  offset?: number;
}

export interface SidebarCounts {
  all: number;
  local_all: number;
  remote_uncloned: number;
  local_unpublished: number;
  dirty_worktree: number;
  needs_sync: number;
  missing_path: number;
  archived: number;
  favorites: number;
}

export interface DiscoveredRepository {
  path: string;
  name: string;
  is_worktree: boolean;
  already_registered: boolean;
  remote_url: string | null;
  matched_missing_repo_id: string | null;
  matched_missing_repo_name: string | null;
}

export interface RelocatedRecord {
  local_repo_id: string;
  display_name: string;
  old_path: string;
  new_path: string;
}

export interface AutoRelocateOutcome {
  scanned_count: number;
  relocated: RelocatedRecord[];
}

export type FileChangeKind =
  | 'added'
  | 'modified'
  | 'deleted'
  | 'renamed'
  | 'copied'
  | 'untracked'
  | 'conflicted'
  | 'type_change';

export interface WorkingFileChange {
  path: string;
  orig_path: string | null;
  staged: boolean;
  unstaged: boolean;
  kind: FileChangeKind;
  index_status: string;
  worktree_status: string;
}

export interface DiffLine {
  kind: 'context' | 'added' | 'deleted' | 'meta';
  old_line: number | null;
  new_line: number | null;
  content: string;
  no_newline_at_eof?: boolean;
}

export interface DiffHunk {
  header: string;
  old_start: number;
  old_lines: number;
  new_start: number;
  new_lines: number;
  lines: DiffLine[];
}

export interface ParsedDiff {
  file_path: string;
  staged: boolean;
  is_binary: boolean;
  is_new_file?: boolean;
  is_deleted_file?: boolean;
  truncated: boolean;
  total_lines: number;
  additions: number;
  deletions: number;
  hunks: DiffHunk[];
  raw_notice: string | null;
}

export interface CommitSummary {
  oid: string;
  short_oid: string;
  summary: string;
  author_name: string;
  author_email: string;
  committed_at: string;
  parent_oids: string[];
}

export interface BranchInfo {
  name: string;
  is_head: boolean;
  is_remote: boolean;
  target_oid: string;
  upstream: string | null;
}

export interface GitConfigEntry {
  key: string;
  value: string;
}

export interface RepoStudioSnapshot {
  local_repo: LocalRepository;
  linked_remote: RemoteRepository | null;
  status: LocalStatusSummary;
  changes: WorkingFileChange[];
  branches: BranchInfo[];
  remotes: LocalRemoteBinding[];
  commits: CommitSummary[];
  config_entries: GitConfigEntry[];
}

export type RepoRemovalAction =
  | { action: 'remove_from_collection'; collection_id: string; target_type: string; target_id: string }
  | { action: 'unregister_local_record'; local_repo_id: string }
  | { action: 'delete_local_files'; local_repo_id: string; move_to_trash: boolean; confirmed_name: string }
  | { action: 'delete_remote_repository'; remote_repo_id: string; confirmed_full_name: string };

export type RemoteMutation =
  | { op: 'add'; name: string; url: string }
  | { op: 'set_url'; name: string; url: string; push_only: boolean }
  | { op: 'rename'; old_name: string; new_name: string }
  | { op: 'remove'; name: string };

export type TopicBatchMode = 'add' | 'remove' | 'replace';

export type BatchOperationKind =
  | { kind: 'scan_and_import'; paths: string[]; group_name?: string | null }
  | { kind: 'create_local_repos'; parent_dir: string; names: string[]; default_branch: string; group_name?: string | null }
  | { kind: 'refresh_status' }
  | { kind: 'git_fetch'; remote_name?: string | null }
  | { kind: 'move_local_repos'; target_parent_dir: string }
  | { kind: 'assign_collection'; collection_id: string }
  | { kind: 'remove_from_collection'; collection_id: string }
  | { kind: 'assign_tags'; tag_ids: string[] }
  | { kind: 'unregister_local_repos' }
  | { kind: 'delete_local_files'; move_to_trash: boolean }
  | {
      kind: 'create_remote_repos';
      account_id: string;
      owner_org?: string | null;
      names: string[];
      description?: string | null;
      visibility: RemoteVisibility;
      auto_init: boolean;
    }
  | {
      kind: 'clone_remote_repos';
      parent_dir: string;
      use_ssh: boolean;
      group_name?: string | null;
    }
  | { kind: 'set_remote_archived'; archived: boolean }
  | { kind: 'set_remote_visibility'; visibility: RemoteVisibility }
  | { kind: 'update_remote_topics'; mode: TopicBatchMode; topics: string[] }
  | { kind: 'update_remote_description'; description: string }
  | { kind: 'delete_remote_repos' }
  | { kind: 'assign_remote_collection'; collection_id: string }
  | { kind: 'remove_remote_from_collection'; collection_id: string }
  | { kind: 'assign_remote_tags'; tag_ids: string[] }
  | {
      kind: 'publish_local_repos';
      account_id: string;
      owner_org?: string | null;
      visibility: RemoteVisibility;
    }
  | { kind: 'sync_renamed_remote_urls' }
  | { kind: 'git_pull'; remote_name?: string | null; strategy: PullStrategy }
  | { kind: 'git_push'; remote_name?: string | null; set_upstream: boolean }
  | { kind: 'update_local_remote_url_prefix'; old_prefix: string; new_prefix: string }
  | { kind: 'set_local_git_config'; key: string; value: string };

export type PatchDirection = 'stage' | 'unstage' | 'discard';

export interface HunkLineSelection {
  hunk_index: number;
  line_indices: number[];
}

export interface LinePatchRequest {
  file_path: string;
  staged_source: boolean;
  is_untracked: boolean;
  direction: PatchDirection;
  selections: HunkLineSelection[];
}

export interface CommitInput {
  summary: string;
  description?: string | null;
  amend: boolean;
  co_authors: string[];
}

export interface UndoCommitOutcome {
  undone_oid: string;
  summary: string;
  description: string | null;
}

export interface CommitFileChange {
  path: string;
  orig_path: string | null;
  kind: FileChangeKind;
}

export interface CommitDetail {
  commit: CommitSummary;
  body: string | null;
  files: CommitFileChange[];
}

export interface BranchCompareResult {
  base_ref: string;
  head_ref: string;
  merge_base_oid: string | null;
  ahead_count: number;
  behind_count: number;
  commits: CommitSummary[];
  files: CommitFileChange[];
}

export type BranchAction =
  | { action: 'create'; name: string; start_point?: string | null; checkout: boolean }
  | { action: 'switch'; name: string }
  | { action: 'rename'; old_name: string; new_name: string }
  | { action: 'delete'; name: string; force: boolean };

export type PullStrategy = 'merge' | 'rebase' | 'fast_forward_only';

export type HistoryRewriteAction =
  | { action: 'merge'; target_ref: string; no_ff: boolean }
  | { action: 'merge_continue' }
  | { action: 'merge_abort' }
  | { action: 'rebase'; upstream_ref: string }
  | { action: 'rebase_continue' }
  | { action: 'rebase_skip' }
  | { action: 'rebase_abort' }
  | { action: 'cherry_pick'; commit_oid: string }
  | { action: 'cherry_pick_continue' }
  | { action: 'cherry_pick_abort' };

export interface HistoryOpOutcome {
  completed: boolean;
  has_conflicts: boolean;
  operation_state: RepoOperationState;
  message: string;
}

export interface ConflictHunk {
  index: number;
  ours_label: string;
  theirs_label: string;
  start_line: number;
  end_line: number;
  ours_lines: string[];
  base_lines: string[] | null;
  theirs_lines: string[];
}

export interface ConflictedFileDetail {
  file_path: string;
  is_binary: boolean;
  is_deleted_side: boolean;
  raw_notice: string | null;
  hunks: ConflictHunk[];
}

export type ConflictChoice = 'ours' | 'theirs' | 'both_ours_first' | 'both_theirs_first';

export interface ConflictHunkDecision {
  hunk_index: number;
  choice: ConflictChoice;
}

export type ConflictResolutionStrategy =
  | { strategy: 'accept_ours' }
  | { strategy: 'accept_theirs' }
  | { strategy: 'resolve_hunks'; decisions: ConflictHunkDecision[] }
  | { strategy: 'mark_resolved' };

export interface StashEntry {
  index: number;
  stash_ref: string;
  message: string;
  oid: string;
  branch: string | null;
  committed_at: string | null;
}

export type StashAction =
  | { action: 'push'; message?: string | null; include_untracked: boolean }
  | { action: 'apply'; stash_ref: string }
  | { action: 'pop'; stash_ref: string }
  | { action: 'drop'; stash_ref: string };

export interface SubmoduleInfo {
  name: string;
  path: string;
  url: string | null;
  head_oid: string | null;
  status: string;
}

export interface LfsStatusInfo {
  installed: boolean;
  version: string | null;
  configured: boolean;
  tracked_patterns: string[];
  pointer_file_count: number;
}

export interface RepoLockInfo {
  file_name: string;
  full_path: string;
  age_secs: number;
  size_bytes: number;
}

export interface PullRequestSummary {
  number: number;
  title: string;
  state: string;
  draft: boolean;
  author_login: string;
  head_ref: string;
  head_sha: string;
  base_ref: string;
  html_url: string;
  updated_at: string;
  check_state: string | null;
  comments: number | null;
}

export interface CreatePullRequestInput {
  title: string;
  body?: string | null;
  head: string;
  base: string;
  draft: boolean;
}

export type ThemeMode = 'light' | 'dark' | 'system';
export type UiDensity = 'comfortable' | 'compact';
export type WorkbenchLayoutMode = 'table' | 'cards';
export type CloneProtocol = 'https' | 'ssh';
export type DiffViewMode = 'unified' | 'split';
export type WindowHeaderStyle = 'auto' | 'macos' | 'windows';
export type WorkspaceId = 'workbench' | 'studio' | 'users' | 'settings';

export interface AppSettings {
  theme_mode: ThemeMode;
  ui_density: UiDensity;
  window_header_style: WindowHeaderStyle;
  sidebar_collapsed: boolean;
  default_workbench_layout: WorkbenchLayoutMode;
  show_preview_pane: boolean;
  default_workspace_dir: string | null;
  scan_roots: string[];
  scan_max_depth: number;
  preferred_clone_protocol: CloneProtocol;
  auto_watch_background_repos: boolean;
  background_sweep_interval_secs: number;
  default_branch_name: string;
  default_pull_strategy: PullStrategy;
  default_diff_mode: DiffViewMode;
  confirm_before_discard: boolean;
  move_deleted_repos_to_trash: boolean;
  batch_max_concurrency: number;
  default_github_host: string;
  default_account_id: string | null;
  auto_check_updates: boolean;
  update_repo: string;
  ignored_update_version: string | null;
}

export const DEFAULT_APP_SETTINGS: AppSettings = {
  theme_mode: 'light',
  ui_density: 'comfortable',
  window_header_style: 'auto',
  sidebar_collapsed: false,
  default_workbench_layout: 'table',
  show_preview_pane: false,
  default_workspace_dir: null,
  scan_roots: [],
  scan_max_depth: 5,
  preferred_clone_protocol: 'https',
  auto_watch_background_repos: true,
  background_sweep_interval_secs: 120,
  default_branch_name: 'main',
  default_pull_strategy: 'merge',
  default_diff_mode: 'unified',
  confirm_before_discard: true,
  move_deleted_repos_to_trash: true,
  batch_max_concurrency: 6,
  default_github_host: 'github.com',
  default_account_id: null,
  auto_check_updates: true,
  update_repo: 'ding8400/repo-dock',
  ignored_update_version: null,
};

export interface GlobalGitIdentity {
  user_name: string | null;
  user_email: string | null;
}

export interface GitAuthorProfile {
  id: string;
  label: string;
  author_name: string;
  author_email: string;
  signing_key: string | null;
  bound_host: string | null;
  is_default: boolean;
  created_at: string;
  updated_at: string;
}

export interface SaveGitAuthorProfileInput {
  id?: string | null;
  label: string;
  author_name: string;
  author_email: string;
  signing_key?: string | null;
  bound_host?: string | null;
  is_default: boolean;
}

export interface AccountHealthStatus {
  account_id: string;
  login: string;
  host: string;
  valid: boolean;
  scopes: string[];
  message: string;
  checked_at: string;
}

export interface WorkspaceDiagnostics {
  app_version: string;
  git_version: string | null;
  git_lfs_version: string | null;
  gh_cli_version: string | null;
  db_local_repo_count: number;
  db_remote_repo_count: number;
  db_account_count: number;
  db_collection_count: number;
  db_batch_job_count: number;
}

export type UpdateStatus = 'up_to_date' | 'update_available' | 'no_release_yet';

export interface UpdateAssetInfo {
  name: string;
  download_url: string;
  size_bytes: number;
}

export interface UpdateCheckResult {
  status: UpdateStatus;
  current_version: string;
  latest_version: string | null;
  release_name: string | null;
  release_notes: string | null;
  release_url: string | null;
  published_at: string | null;
  matched_asset: UpdateAssetInfo | null;
  checked_at: string;
  message: string;
}

export interface Account {
  id: string;
  provider: HostingProvider;
  host: string;
  user_id: string;
  login: string;
  display_name: string | null;
  avatar_url: string | null;
  keyring_ref: string;
  scopes: string[];
  created_at: string;
  updated_at: string;
}

export interface GitHubOrg {
  login: string;
  description: string | null;
  avatar_url: string | null;
}

export interface CreateRemoteRepoInput {
  account_id: string;
  owner_org?: string | null;
  name: string;
  description?: string | null;
  visibility: RemoteVisibility;
  auto_init: boolean;
}

export interface UpdateRemoteRepoInput {
  name?: string | null;
  description?: string | null;
  visibility?: RemoteVisibility | null;
  default_branch?: string | null;
  is_archived?: boolean | null;
}

export interface Collaborator {
  login: string;
  avatar_url: string | null;
  permission: string;
}

export interface DeviceFlowInitResponse {
  device_code: string;
  user_code: string;
  verification_uri: string;
  expires_in: number;
  interval: number;
}

export type DeviceFlowPollStatus =
  | { status: 'pending'; interval: number | null }
  | { status: 'slow_down'; interval: number }
  | { status: 'complete'; account: Account }
  | { status: 'expired' }
  | { status: 'access_denied' }
  | { status: 'error'; message: string };

export interface GhCliDetectedAccount {
  host: string;
  login: string;
  scopes: string[];
}

export interface AccountSyncReport {
  account_id: string;
  host: string;
  total_fetched: number;
  added_or_updated: number;
  renamed_count: number;
  transferred_count: number;
  marked_deleted_count: number;
  used_fallback_rest: boolean;
}

export interface CloneRemoteRepoInput {
  remote_repo_id: string;
  parent_dir: string;
  folder_name?: string | null;
  use_ssh: boolean;
  group_name?: string | null;
}

export interface PublishLocalRepoInput {
  local_repo_id: string;
  account_id: string;
  owner_org?: string | null;
  repo_name: string;
  description?: string | null;
  visibility: RemoteVisibility;
  remote_name?: string | null;
}

export interface BatchActionSpec {
  operation: BatchOperationKind;
  target_ids: string[];
  max_concurrency?: number;
}

export type PreflightRiskLevel = 'safe' | 'warning' | 'blocked';

export interface BatchPreflightItem {
  target_id: string;
  target_label: string;
  path: string | null;
  risk_level: PreflightRiskLevel;
  reasons: string[];
  dirty_files: number;
  unpushed_commits: number;
}

export interface BatchPreflightReport {
  operation_label: string;
  is_high_risk: boolean;
  requires_confirmation_phrase: string | null;
  total_count: number;
  safe_count: number;
  warning_count: number;
  blocked_count: number;
  items: BatchPreflightItem[];
}

export type BatchJobStatus =
  | 'queued'
  | 'running'
  | 'completed'
  | 'partial_success'
  | 'failed'
  | 'cancelled'
  | 'interrupted';

export type BatchItemStatus =
  | 'pending'
  | 'running'
  | 'succeeded'
  | 'failed'
  | 'skipped'
  | 'cancelled';

export interface BatchJobItem {
  id: string;
  job_id: string;
  target_id: string;
  target_label: string;
  status: BatchItemStatus;
  error_message: string | null;
  detail: string | null;
  started_at: string | null;
  finished_at: string | null;
}

export interface BatchJob {
  id: string;
  label: string;
  operation_json: string;
  status: BatchJobStatus;
  total_items: number;
  succeeded_items: number;
  failed_items: number;
  skipped_items: number;
  cancelled_items: number;
  created_at: string;
  finished_at: string | null;
}

export interface BatchJobDetail {
  job: BatchJob;
  items: BatchJobItem[];
}

export interface BatchProgressEvent {
  job: BatchJob;
  latest_item: BatchJobItem | null;
}

export function getDirtyTotal(status: LocalStatusSummary | null): number {
  if (!status) return 0;
  return (
    status.staged_count +
    status.unstaged_count +
    status.untracked_count +
    status.conflicted_count
  );
}
