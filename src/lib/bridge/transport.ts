import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  Account,
  AccountHealthStatus,
  AccountSyncReport,
  AppSettings,
  AutoRelocateOutcome,
  BatchActionSpec,
  BatchJob,
  BatchJobDetail,
  BatchPreflightReport,
  BatchProgressEvent,
  BranchAction,
  BranchCompareResult,
  CloneRemoteRepoInput,
  Collaborator,
  Collection,
  CollectionKind,
  CommitDetail,
  CommitInput,
  CommitSummary,
  ConflictResolutionStrategy,
  ConflictedFileDetail,
  CreatePullRequestInput,
  CreateRemoteRepoInput,
  DeviceFlowInitResponse,
  DeviceFlowPollStatus,
  DiscoveredRepository,
  GhCliDetectedAccount,
  GitAuthorProfile,
  GitHubOrg,
  GlobalGitIdentity,
  HistoryOpOutcome,
  HistoryRewriteAction,
  LfsStatusInfo,
  LinePatchRequest,
  LocalRepository,
  ParsedDiff,
  PublishLocalRepoInput,
  PullRequestSummary,
  PullStrategy,
  RemoteMutation,
  RemoteRepository,
  RepoLockInfo,
  RepoRemovalAction,
  RepoStudioSnapshot,
  RepositoryQuery,
  SaveGitAuthorProfileInput,
  SidebarCounts,
  StashAction,
  StashEntry,
  SubmoduleInfo,
  Tag,
  UndoCommitOutcome,
  UnifiedRepositoryEntry,
  UpdateRemoteRepoInput,
  WorkspaceDiagnostics,
  UpdateCheckResult,
} from '../../types/models';

export interface RepoDockTransport {
  queryRepositories(query: RepositoryQuery): Promise<UnifiedRepositoryEntry[]>;
  getSidebarCounts(): Promise<SidebarCounts>;
  listCollections(): Promise<Collection[]>;
  saveCollection(args: {
    id?: string | null;
    name: string;
    kind: CollectionKind;
    icon?: string | null;
    sort_order?: number | null;
    smart_rule_json?: string | null;
  }): Promise<Collection>;
  deleteCollection(id: string): Promise<void>;
  assignCollectionItems(collectionId: string, targetType: string, targetIds: string[]): Promise<void>;
  removeCollectionItems(collectionId: string, targetType: string, targetIds: string[]): Promise<void>;
  listTags(): Promise<Tag[]>;
  createTag(name: string, color?: string | null): Promise<Tag>;
  deleteTag(id: string): Promise<void>;
  setRepoTags(targetType: string, targetId: string, tagIds: string[], replace: boolean): Promise<void>;
  createLocalRepo(parentDir: string, name: string, defaultBranch: string, groupName?: string | null): Promise<LocalRepository>;
  importLocalRepos(paths: string[], groupName?: string | null): Promise<LocalRepository[]>;
  scanDirectoryPreview(roots: string[], maxDepth?: number): Promise<DiscoveredRepository[]>;
  refreshLocalRepo(localRepoId: string): Promise<LocalRepository>;
  renameLocalRepo(localRepoId: string, newFolderName: string): Promise<LocalRepository>;
  moveLocalRepo(localRepoId: string, targetParentDir: string): Promise<LocalRepository>;
  relocateLocalRepo(localRepoId: string, newPath: string): Promise<LocalRepository>;
  autoRelocateRepos(searchRoots: string[], maxDepth?: number): Promise<AutoRelocateOutcome>;
  removeRepository(action: RepoRemovalAction): Promise<void>;
  toggleFavorite(localRepoId: string, isFavorite: boolean): Promise<void>;
  setRepoGroup(localRepoId: string, groupName: string | null): Promise<void>;
  preflightBatchAction(spec: BatchActionSpec): Promise<BatchPreflightReport>;
  enqueueBatchAction(spec: BatchActionSpec): Promise<string>;
  listBatchJobs(limit?: number): Promise<BatchJob[]>;
  getBatchJobDetail(jobId: string): Promise<BatchJobDetail | null>;
  cancelBatchJob(jobId: string): Promise<void>;
  retryFailedBatchJob(jobId: string): Promise<string>;
  getStudioSnapshot(localRepoId: string): Promise<RepoStudioSnapshot>;
  getStudioDiff(localRepoId: string, filePath: string, staged: boolean): Promise<ParsedDiff>;
  manageRepoRemote(localRepoId: string, mutation: RemoteMutation): Promise<RepoStudioSnapshot>;
  setRepoGitConfig(localRepoId: string, key: string, value: string): Promise<void>;
  fetchSingleRepo(localRepoId: string, remoteName?: string | null): Promise<string>;
  listAccounts(): Promise<Account[]>;
  loginGitHubPat(host: string, token: string): Promise<Account>;
  detectGhCliAccounts(): Promise<GhCliDetectedAccount[]>;
  importGhCliAccount(host: string): Promise<Account>;
  startGitHubDeviceFlow(host: string, clientId: string): Promise<DeviceFlowInitResponse>;
  pollGitHubDeviceFlow(host: string, clientId: string, deviceCode: string): Promise<DeviceFlowPollStatus>;
  logoutAccount(accountId: string): Promise<void>;
  syncGitHubAccount(accountId: string): Promise<AccountSyncReport>;
  syncAllGitHubAccounts(): Promise<AccountSyncReport[]>;
  listGitHubOrgs(accountId: string): Promise<GitHubOrg[]>;
  createRemoteRepo(input: CreateRemoteRepoInput): Promise<RemoteRepository>;
  updateRemoteRepo(remoteRepoId: string, patch: UpdateRemoteRepoInput): Promise<RemoteRepository>;
  replaceRemoteTopics(remoteRepoId: string, topics: string[]): Promise<RemoteRepository>;
  forkRemoteRepo(remoteRepoId: string, targetOrg?: string | null): Promise<RemoteRepository>;
  transferRemoteRepo(remoteRepoId: string, newOwner: string, confirmedFullName: string): Promise<RemoteRepository>;
  listRemoteCollaborators(remoteRepoId: string): Promise<Collaborator[]>;
  upsertRemoteCollaborator(remoteRepoId: string, username: string, permission: string): Promise<void>;
  removeRemoteCollaborator(remoteRepoId: string, username: string): Promise<void>;
  listRemoteLocalClones(remoteRepoId: string): Promise<LocalRepository[]>;
  cloneRemoteRepo(input: CloneRemoteRepoInput): Promise<LocalRepository>;
  publishLocalRepo(input: PublishLocalRepoInput): Promise<UnifiedRepositoryEntry>;
  syncRenamedRemoteUrl(localRepoId: string): Promise<LocalRepository>;
  setActiveStudioWatch(localRepoId: string | null): Promise<void>;
  sweepBackgroundRepos(): Promise<number>;
  studioStageFiles(localRepoId: string, paths: string[]): Promise<RepoStudioSnapshot>;
  studioStageAll(localRepoId: string): Promise<RepoStudioSnapshot>;
  studioUnstageFiles(localRepoId: string, paths: string[]): Promise<RepoStudioSnapshot>;
  studioUnstageAll(localRepoId: string): Promise<RepoStudioSnapshot>;
  studioDiscardFiles(localRepoId: string, trackedPaths: string[], untrackedPaths: string[]): Promise<RepoStudioSnapshot>;
  studioApplyLinePatch(localRepoId: string, req: LinePatchRequest): Promise<RepoStudioSnapshot>;
  studioCommit(localRepoId: string, input: CommitInput): Promise<RepoStudioSnapshot>;
  studioUndoLastCommit(localRepoId: string): Promise<UndoCommitOutcome>;
  studioRevertCommit(localRepoId: string, commitOid: string): Promise<CommitSummary>;
  studioGetCommitDetail(localRepoId: string, commitOid: string): Promise<CommitDetail>;
  studioGetCommitFileDiff(localRepoId: string, commitOid: string, filePath: string): Promise<ParsedDiff>;
  studioManageBranch(localRepoId: string, action: BranchAction): Promise<RepoStudioSnapshot>;
  studioCompareBranches(localRepoId: string, baseRef: string, headRef: string): Promise<BranchCompareResult>;
  studioPull(localRepoId: string, remoteName: string | null, strategy: PullStrategy): Promise<string>;
  studioPush(localRepoId: string, remoteName: string | null, setUpstream: boolean, forceWithLease: boolean): Promise<string>;
  studioHistoryRewrite(localRepoId: string, action: HistoryRewriteAction): Promise<HistoryOpOutcome>;
  studioInspectConflict(localRepoId: string, filePath: string): Promise<ConflictedFileDetail>;
  studioResolveConflict(localRepoId: string, filePath: string, strategy: ConflictResolutionStrategy): Promise<RepoStudioSnapshot>;
  studioListStashes(localRepoId: string): Promise<StashEntry[]>;
  studioGetStashDiff(localRepoId: string, stashRef: string): Promise<ParsedDiff>;
  studioManageStash(localRepoId: string, action: StashAction): Promise<string>;
  studioListSubmodules(localRepoId: string): Promise<SubmoduleInfo[]>;
  studioUpdateSubmodules(localRepoId: string): Promise<string>;
  studioInspectLfs(localRepoId: string): Promise<LfsStatusInfo>;
  studioLfsPull(localRepoId: string): Promise<string>;
  studioDiagnoseLocks(localRepoId: string): Promise<RepoLockInfo[]>;
  studioClearStaleLocks(localRepoId: string): Promise<string[]>;
  studioListPullRequests(localRepoId: string, stateFilter: string): Promise<PullRequestSummary[]>;
  studioCreatePullRequest(localRepoId: string, input: CreatePullRequestInput): Promise<PullRequestSummary>;
  studioCheckoutPullRequest(localRepoId: string, prNumber: number, localBranch?: string | null): Promise<string>;
  getAppSettings(): Promise<AppSettings>;
  updateAppSettings(settings: AppSettings): Promise<AppSettings>;
  resetAppSettings(): Promise<AppSettings>;
  getGlobalGitIdentity(): Promise<GlobalGitIdentity>;
  setGlobalGitIdentity(userName: string, userEmail: string): Promise<GlobalGitIdentity>;
  listGitProfiles(): Promise<GitAuthorProfile[]>;
  saveGitProfile(input: SaveGitAuthorProfileInput): Promise<GitAuthorProfile>;
  deleteGitProfile(id: string): Promise<void>;
  applyGitProfileToRepos(profileId: string, localRepoIds: string[]): Promise<number>;
  verifyAccountHealth(accountId: string): Promise<AccountHealthStatus>;
  getWorkspaceDiagnostics(): Promise<WorkspaceDiagnostics>;
  clearFinishedBatchJobs(): Promise<number>;
  checkAppUpdate(repoOverride?: string | null): Promise<UpdateCheckResult>;
  openExternalUrl(url: string): Promise<void>;
  onBatchProgress(cb: (event: BatchProgressEvent) => void): Promise<() => void>;
  onReposUpdated(cb: () => void): Promise<() => void>;
  onStudioRepoChanged(cb: (localRepoId: string) => void): Promise<() => void>;
}

const tauriTransport: RepoDockTransport = {
  queryRepositories: (query) => invoke('query_repositories', { query }),
  getSidebarCounts: () => invoke('get_sidebar_counts'),
  listCollections: () => invoke('list_collections'),
  saveCollection: (args) => invoke('save_collection', args),
  deleteCollection: (id) => invoke('delete_collection', { id }),
  assignCollectionItems: (collectionId, targetType, targetIds) =>
    invoke('assign_collection_items', { collectionId, targetType, targetIds }),
  removeCollectionItems: (collectionId, targetType, targetIds) =>
    invoke('remove_collection_items', { collectionId, targetType, targetIds }),
  listTags: () => invoke('list_tags'),
  createTag: (name, color) => invoke('create_tag', { name, color }),
  deleteTag: (id) => invoke('delete_tag', { id }),
  setRepoTags: (targetType, targetId, tagIds, replace) =>
    invoke('set_repo_tags', { targetType, targetId, tagIds, replace }),
  createLocalRepo: (parentDir, name, defaultBranch, groupName) =>
    invoke('create_local_repo', { parentDir, name, defaultBranch, groupName }),
  importLocalRepos: (paths, groupName) =>
    invoke('import_local_repos', { paths, groupName }),
  scanDirectoryPreview: (roots, maxDepth) =>
    invoke('scan_directory_preview', { roots, maxDepth }),
  refreshLocalRepo: (localRepoId) => invoke('refresh_local_repo', { localRepoId }),
  renameLocalRepo: (localRepoId, newFolderName) =>
    invoke('rename_local_repo', { localRepoId, newFolderName }),
  moveLocalRepo: (localRepoId, targetParentDir) =>
    invoke('move_local_repo', { localRepoId, targetParentDir }),
  relocateLocalRepo: (localRepoId, newPath) =>
    invoke('relocate_local_repo', { localRepoId, newPath }),
  autoRelocateRepos: (searchRoots, maxDepth) =>
    invoke('auto_relocate_repos', { searchRoots, maxDepth }),
  removeRepository: (action) => invoke('remove_repository', { action }),
  toggleFavorite: (localRepoId, isFavorite) =>
    invoke('toggle_favorite', { localRepoId, isFavorite }),
  setRepoGroup: (localRepoId, groupName) =>
    invoke('set_repo_group', { localRepoId, groupName }),
  preflightBatchAction: (spec) => invoke('preflight_batch_action', { spec }),
  enqueueBatchAction: (spec) => invoke('enqueue_batch_action', { spec }),
  listBatchJobs: (limit) => invoke('list_batch_jobs', { limit }),
  getBatchJobDetail: (jobId) => invoke('get_batch_job_detail', { jobId }),
  cancelBatchJob: (jobId) => invoke('cancel_batch_job', { jobId }),
  retryFailedBatchJob: (jobId) => invoke('retry_failed_batch_job', { jobId }),
  getStudioSnapshot: (localRepoId) => invoke('get_studio_snapshot', { localRepoId }),
  getStudioDiff: (localRepoId, filePath, staged) =>
    invoke('get_studio_diff', { localRepoId, filePath, staged }),
  manageRepoRemote: (localRepoId, mutation) =>
    invoke('manage_repo_remote', { localRepoId, mutation }),
  setRepoGitConfig: (localRepoId, key, value) =>
    invoke('set_repo_git_config', { localRepoId, key, value }),
  fetchSingleRepo: (localRepoId, remoteName) =>
    invoke('fetch_single_repo', { localRepoId, remoteName }),
  listAccounts: () => invoke('list_accounts'),
  loginGitHubPat: (host, token) => invoke('login_github_pat', { host, token }),
  detectGhCliAccounts: () => invoke('detect_gh_cli_accounts'),
  importGhCliAccount: (host) => invoke('import_gh_cli_account', { host }),
  startGitHubDeviceFlow: (host, clientId) =>
    invoke('start_github_device_flow', { host, clientId }),
  pollGitHubDeviceFlow: (host, clientId, deviceCode) =>
    invoke('poll_github_device_flow', { host, clientId, deviceCode }),
  logoutAccount: (accountId) => invoke('logout_account', { accountId }),
  syncGitHubAccount: (accountId) => invoke('sync_github_account', { accountId }),
  syncAllGitHubAccounts: () => invoke('sync_all_github_accounts'),
  listGitHubOrgs: (accountId) => invoke('list_github_orgs', { accountId }),
  createRemoteRepo: (input) => invoke('create_remote_repo', { input }),
  updateRemoteRepo: (remoteRepoId, patch) =>
    invoke('update_remote_repo', { remoteRepoId, patch }),
  replaceRemoteTopics: (remoteRepoId, topics) =>
    invoke('replace_remote_topics', { remoteRepoId, topics }),
  forkRemoteRepo: (remoteRepoId, targetOrg) =>
    invoke('fork_remote_repo', { remoteRepoId, targetOrg }),
  transferRemoteRepo: (remoteRepoId, newOwner, confirmedFullName) =>
    invoke('transfer_remote_repo', { remoteRepoId, newOwner, confirmedFullName }),
  listRemoteCollaborators: (remoteRepoId) =>
    invoke('list_remote_collaborators', { remoteRepoId }),
  upsertRemoteCollaborator: (remoteRepoId, username, permission) =>
    invoke('upsert_remote_collaborator', { remoteRepoId, username, permission }),
  removeRemoteCollaborator: (remoteRepoId, username) =>
    invoke('remove_remote_collaborator', { remoteRepoId, username }),
  listRemoteLocalClones: (remoteRepoId) =>
    invoke('list_remote_local_clones', { remoteRepoId }),
  cloneRemoteRepo: (input) => invoke('clone_remote_repo', { input }),
  publishLocalRepo: (input) => invoke('publish_local_repo', { input }),
  syncRenamedRemoteUrl: (localRepoId) =>
    invoke('sync_renamed_remote_url', { localRepoId }),
  setActiveStudioWatch: (localRepoId) =>
    invoke('set_active_studio_watch', { localRepoId }),
  sweepBackgroundRepos: () => invoke('sweep_background_repos'),
  studioStageFiles: (localRepoId, paths) =>
    invoke('studio_stage_files', { localRepoId, paths }),
  studioStageAll: (localRepoId) =>
    invoke('studio_stage_all', { localRepoId }),
  studioUnstageFiles: (localRepoId, paths) =>
    invoke('studio_unstage_files', { localRepoId, paths }),
  studioUnstageAll: (localRepoId) =>
    invoke('studio_unstage_all', { localRepoId }),
  studioDiscardFiles: (localRepoId, trackedPaths, untrackedPaths) =>
    invoke('studio_discard_files', { localRepoId, trackedPaths, untrackedPaths }),
  studioApplyLinePatch: (localRepoId, req) =>
    invoke('studio_apply_line_patch', { localRepoId, req }),
  studioCommit: (localRepoId, input) =>
    invoke('studio_commit', { localRepoId, input }),
  studioUndoLastCommit: (localRepoId) =>
    invoke('studio_undo_last_commit', { localRepoId }),
  studioRevertCommit: (localRepoId, commitOid) =>
    invoke('studio_revert_commit', { localRepoId, commitOid }),
  studioGetCommitDetail: (localRepoId, commitOid) =>
    invoke('studio_get_commit_detail', { localRepoId, commitOid }),
  studioGetCommitFileDiff: (localRepoId, commitOid, filePath) =>
    invoke('studio_get_commit_file_diff', { localRepoId, commitOid, filePath }),
  studioManageBranch: (localRepoId, action) =>
    invoke('studio_manage_branch', { localRepoId, action }),
  studioCompareBranches: (localRepoId, baseRef, headRef) =>
    invoke('studio_compare_branches', { localRepoId, baseRef, headRef }),
  studioPull: (localRepoId, remoteName, strategy) =>
    invoke('studio_pull', { localRepoId, remoteName, strategy }),
  studioPush: (localRepoId, remoteName, setUpstream, forceWithLease) =>
    invoke('studio_push', { localRepoId, remoteName, setUpstream, forceWithLease }),
  studioHistoryRewrite: (localRepoId, action) =>
    invoke('studio_history_rewrite', { localRepoId, action }),
  studioInspectConflict: (localRepoId, filePath) =>
    invoke('studio_inspect_conflict', { localRepoId, filePath }),
  studioResolveConflict: (localRepoId, filePath, strategy) =>
    invoke('studio_resolve_conflict', { localRepoId, filePath, strategy }),
  studioListStashes: (localRepoId) =>
    invoke('studio_list_stashes', { localRepoId }),
  studioGetStashDiff: (localRepoId, stashRef) =>
    invoke('studio_get_stash_diff', { localRepoId, stashRef }),
  studioManageStash: (localRepoId, action) =>
    invoke('studio_manage_stash', { localRepoId, action }),
  studioListSubmodules: (localRepoId) =>
    invoke('studio_list_submodules', { localRepoId }),
  studioUpdateSubmodules: (localRepoId) =>
    invoke('studio_update_submodules', { localRepoId }),
  studioInspectLfs: (localRepoId) =>
    invoke('studio_inspect_lfs', { localRepoId }),
  studioLfsPull: (localRepoId) =>
    invoke('studio_lfs_pull', { localRepoId }),
  studioDiagnoseLocks: (localRepoId) =>
    invoke('studio_diagnose_locks', { localRepoId }),
  studioClearStaleLocks: (localRepoId) =>
    invoke('studio_clear_stale_locks', { localRepoId }),
  studioListPullRequests: (localRepoId, stateFilter) =>
    invoke('studio_list_pull_requests', { localRepoId, stateFilter }),
  studioCreatePullRequest: (localRepoId, input) =>
    invoke('studio_create_pull_request', { localRepoId, input }),
  studioCheckoutPullRequest: (localRepoId, prNumber, localBranch) =>
    invoke('studio_checkout_pull_request', { localRepoId, prNumber, localBranch }),
  getAppSettings: () => invoke('get_app_settings'),
  updateAppSettings: (settings) => invoke('update_app_settings', { settings }),
  resetAppSettings: () => invoke('reset_app_settings'),
  getGlobalGitIdentity: () => invoke('get_global_git_identity'),
  setGlobalGitIdentity: (userName, userEmail) =>
    invoke('set_global_git_identity', { userName, userEmail }),
  listGitProfiles: () => invoke('list_git_profiles'),
  saveGitProfile: (input) => invoke('save_git_profile', { input }),
  deleteGitProfile: (id) => invoke('delete_git_profile', { id }),
  applyGitProfileToRepos: (profileId, localRepoIds) =>
    invoke('apply_git_profile_to_repos', { profileId, localRepoIds }),
  verifyAccountHealth: (accountId) => invoke('verify_account_health', { accountId }),
  getWorkspaceDiagnostics: () => invoke('get_workspace_diagnostics'),
  clearFinishedBatchJobs: () => invoke('clear_finished_batch_jobs'),
  checkAppUpdate: (repoOverride) =>
    invoke('check_app_update', { repoOverride: repoOverride ?? null }),
  openExternalUrl: async (url) => {
    if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
      await invoke('open_external_url', { url });
    } else if (typeof window !== 'undefined') {
      window.open(url, '_blank', 'noopener,noreferrer');
    }
  },
  onBatchProgress: async (cb) => {
    const unlisten: UnlistenFn = await listen<BatchProgressEvent>('batch://progress', (e) => {
      cb(e.payload);
    });
    return unlisten;
  },
  onReposUpdated: async (cb) => {
    const unlisten: UnlistenFn = await listen('repo://updated', () => cb());
    return unlisten;
  },
  onStudioRepoChanged: async (cb) => {
    const unlisten: UnlistenFn = await listen<string>('repo://studio-changed', (e) => {
      cb(e.payload);
    });
    return unlisten;
  },
};

let activeTransport: RepoDockTransport = tauriTransport;

export function setMockTransport(mock: RepoDockTransport | null): void {
  activeTransport = mock ?? tauriTransport;
}

export function getTransport(): RepoDockTransport {
  return activeTransport;
}

export async function pickDirectoryDialog(title: string): Promise<string | null> {
  try {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const selected = await open({ directory: true, multiple: false, title });
    return typeof selected === 'string' ? selected : null;
  } catch {
    return null;
  }
}
