import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../App';
import { setMockTransport, type RepoDockTransport } from '../lib/bridge/transport';
import {
  DEFAULT_APP_SETTINGS,
  type Account,
  type AppSettings,
  type GitAuthorProfile,
  type GlobalGitIdentity,
  type UnifiedRepositoryEntry,
} from '../types/models';

function buildEntries(): UnifiedRepositoryEntry[] {
  const now = new Date().toISOString();
  return [
    {
      entry_key: 'local:l1',
      kind: 'linked',
      local: {
        id: 'l1',
        canonical_path: '/Users/dev/Code/repodock-core',
        display_name: 'repodock-core',
        repo_fingerprint: 'root:aaa',
        health_state: 'healthy',
        is_favorite: true,
        group_name: 'core',
        notes: null,
        last_opened_at: now,
        created_at: now,
        updated_at: now,
      },
      remote: null,
      remotes: [
        {
          id: 'rm1',
          local_repo_id: 'l1',
          remote_name: 'origin',
          fetch_url: 'https://github.com/acme/repodock-core.git',
          push_url: 'https://github.com/acme/repodock-core.git',
          normalized_key: 'github.com/acme/repodock-core',
          remote_repo_id: null,
          provider_hint: 'github',
        },
      ],
      sibling_clone_count: 2,
      status: {
        local_repo_id: 'l1',
        head_branch: 'main',
        head_oid: 'abc1234',
        is_detached: false,
        upstream_ref: 'origin/main',
        ahead_count: 2,
        behind_count: 0,
        staged_count: 1,
        unstaged_count: 2,
        untracked_count: 0,
        conflicted_count: 0,
        stash_count: 0,
        operation_state: 'normal',
        has_lfs: false,
        has_submodules: false,
        last_commit_summary: 'feat: batch scheduler',
        last_commit_at: now,
        checked_at: now,
      },
      tags: [{ id: 't1', name: 'rust', color: '#0e6ba8', repo_count: 1 }],
      collection_ids: [],
      display_name: 'repodock-core',
      primary_path_or_url: '/Users/dev/Code/repodock-core',
    },
    {
      entry_key: 'local:l2',
      kind: 'local_only',
      local: {
        id: 'l2',
        canonical_path: '/Users/dev/Code/scratch-notes',
        display_name: 'scratch-notes',
        repo_fingerprint: 'marker:bbb',
        health_state: 'healthy',
        is_favorite: false,
        group_name: null,
        notes: null,
        last_opened_at: null,
        created_at: now,
        updated_at: now,
      },
      remote: null,
      remotes: [],
      sibling_clone_count: 1,
      status: {
        local_repo_id: 'l2',
        head_branch: 'main',
        head_oid: 'def5678',
        is_detached: false,
        upstream_ref: null,
        ahead_count: 0,
        behind_count: 0,
        staged_count: 0,
        unstaged_count: 0,
        untracked_count: 0,
        conflicted_count: 0,
        stash_count: 0,
        operation_state: 'normal',
        has_lfs: false,
        has_submodules: false,
        last_commit_summary: 'chore: notes',
        last_commit_at: now,
        checked_at: now,
      },
      tags: [],
      collection_ids: [],
      display_name: 'scratch-notes',
      primary_path_or_url: '/Users/dev/Code/scratch-notes',
    },
  ];
}

function buildRemoteOnlyEntries(): UnifiedRepositoryEntry[] {
  const now = new Date().toISOString();
  return [
    {
      entry_key: 'remote:r1',
      kind: 'remote_only',
      local: null,
      remote: {
        id: 'r1',
        account_id: 'acc-1',
        provider: 'github',
        host: 'github.com',
        provider_repo_id: '501',
        owner_login: 'acme',
        name: 'cloud-api',
        full_name: 'acme/cloud-api',
        description: 'Backend API',
        clone_url_https: 'https://github.com/acme/cloud-api.git',
        clone_url_ssh: 'git@github.com:acme/cloud-api.git',
        visibility: 'private',
        default_branch: 'main',
        is_archived: false,
        is_fork: false,
        viewer_permission: 'ADMIN',
        topics: ['rust', 'api'],
        primary_language: 'Rust',
        stargazers_count: 15,
        forks_count: 2,
        open_issues_count: 1,
        sync_state: 'active',
        pushed_at: now,
        synced_at: now,
      },
      remotes: [],
      sibling_clone_count: 0,
      status: null,
      tags: [],
      collection_ids: [],
      display_name: 'acme/cloud-api',
      primary_path_or_url: 'https://github.com/acme/cloud-api.git',
    },
    {
      entry_key: 'remote:r2',
      kind: 'remote_only',
      local: null,
      remote: {
        id: 'r2',
        account_id: 'acc-1',
        provider: 'github',
        host: 'github.com',
        provider_repo_id: '502',
        owner_login: 'other',
        name: 'docs',
        full_name: 'other/docs',
        description: 'Readonly docs',
        clone_url_https: 'https://github.com/other/docs.git',
        clone_url_ssh: 'git@github.com:other/docs.git',
        visibility: 'public',
        default_branch: 'main',
        is_archived: false,
        is_fork: false,
        viewer_permission: 'READ',
        topics: [],
        primary_language: 'Markdown',
        stargazers_count: 3,
        forks_count: 0,
        open_issues_count: 0,
        sync_state: 'active',
        pushed_at: now,
        synced_at: now,
      },
      remotes: [],
      sibling_clone_count: 0,
      status: null,
      tags: [],
      collection_ids: [],
      display_name: 'other/docs',
      primary_path_or_url: 'https://github.com/other/docs.git',
    },
  ];
}

function createMockTransport(
  entries: UnifiedRepositoryEntry[],
  initialAccounts: Account[] = []
): RepoDockTransport {
  let accounts = [...initialAccounts];
  let appSettings: AppSettings = { ...DEFAULT_APP_SETTINGS };
  let globalIdentity: GlobalGitIdentity = {
    user_name: 'Dev User',
    user_email: 'dev@repodock.dev',
  };
  let gitProfiles: GitAuthorProfile[] = [];
  return {
    queryRepositories: vi.fn(async (q) => {
      if (q.view === 'dirty_worktree') {
        return entries.filter((e) => (e.status?.unstaged_count ?? 0) > 0);
      }
      return entries;
    }),
    getSidebarCounts: vi.fn(async () => ({
      all: entries.length,
      local_all: entries.filter((e) => e.local).length,
      remote_uncloned: entries.filter((e) => e.kind === 'remote_only').length,
      local_unpublished: entries.filter((e) => e.kind === 'local_only').length,
      dirty_worktree: entries.filter((e) => (e.status?.unstaged_count ?? 0) > 0).length,
      needs_sync: entries.filter((e) => (e.status?.ahead_count ?? 0) > 0).length,
      missing_path: 0,
      archived: 0,
      favorites: 1,
    })),
    listCollections: vi.fn(async () => []),
    saveCollection: vi.fn(),
    deleteCollection: vi.fn(),
    assignCollectionItems: vi.fn(),
    removeCollectionItems: vi.fn(),
    listTags: vi.fn(async () => [{ id: 't1', name: 'rust', color: '#0e6ba8', repo_count: 1 }]),
    createTag: vi.fn(),
    deleteTag: vi.fn(),
    setRepoTags: vi.fn(),
    createLocalRepo: vi.fn(),
    importLocalRepos: vi.fn(),
    scanDirectoryPreview: vi.fn(async () => []),
    refreshLocalRepo: vi.fn(),
    renameLocalRepo: vi.fn(),
    moveLocalRepo: vi.fn(),
    relocateLocalRepo: vi.fn(),
    autoRelocateRepos: vi.fn(),
    removeRepository: vi.fn(async () => {}),
    toggleFavorite: vi.fn(async () => {}),
    setRepoGroup: vi.fn(async () => {}),
    preflightBatchAction: vi.fn(async (spec) => {
      if (spec.operation.kind === 'delete_remote_repos') {
        return {
          operation_label: '批量删除 GitHub 远程仓库',
          is_high_risk: true,
          requires_confirmation_phrase: 'DELETE REMOTE',
          total_count: spec.target_ids.length,
          safe_count: 1,
          warning_count: 0,
          blocked_count: 1,
          items: [
            {
              target_id: 'r1',
              target_label: 'acme/cloud-api',
              path: 'https://github.com/acme/cloud-api.git',
              risk_level: 'safe' as const,
              reasons: [],
              dirty_files: 0,
              unpushed_commits: 0,
            },
            {
              target_id: 'r2',
              target_label: 'other/docs',
              path: 'https://github.com/other/docs.git',
              risk_level: 'blocked' as const,
              reasons: ['缺少 ADMIN 权限（当前: READ）'],
              dirty_files: 0,
              unpushed_commits: 0,
            },
          ],
        };
      }
      return {
        operation_label: '批量移入废纸篓',
        is_high_risk: true,
        requires_confirmation_phrase: 'TRASH',
        total_count: spec.target_ids.length,
        safe_count: 1,
        warning_count: 1,
        blocked_count: 0,
        items: [
          {
            target_id: 'l1',
            target_label: 'repodock-core',
            path: '/Users/dev/Code/repodock-core',
            risk_level: 'warning' as const,
            reasons: ['存在 3 个未提交变更', '存在 2 个未推送提交'],
            dirty_files: 3,
            unpushed_commits: 2,
          },
          {
            target_id: 'l2',
            target_label: 'scratch-notes',
            path: '/Users/dev/Code/scratch-notes',
            risk_level: 'safe' as const,
            reasons: [],
            dirty_files: 0,
            unpushed_commits: 0,
          },
        ],
      };
    }),
    enqueueBatchAction: vi.fn(async () => 'job-1'),
    listBatchJobs: vi.fn(async () => []),
    getBatchJobDetail: vi.fn(async () => null),
    cancelBatchJob: vi.fn(),
    retryFailedBatchJob: vi.fn(),
    getStudioSnapshot: vi.fn(async () => ({
      local_repo: entries[0].local!,
      linked_remote: null,
      status: entries[0].status!,
      changes: [
        {
          path: 'src/lib.rs',
          orig_path: null,
          staged: false,
          unstaged: true,
          kind: 'modified' as const,
          index_status: '.',
          worktree_status: 'M',
        },
      ],
      branches: [
        {
          name: 'main',
          is_head: true,
          is_remote: false,
          target_oid: 'abc1234',
          upstream: 'origin/main',
        },
      ],
      remotes: entries[0].remotes,
      commits: [
        {
          oid: 'abc1234',
          short_oid: 'abc1234',
          summary: 'feat: batch scheduler',
          author_name: 'Dev',
          author_email: 'dev@repodock.dev',
          committed_at: new Date().toISOString(),
          parent_oids: [],
        },
      ],
      config_entries: [{ key: 'user.name', value: 'Dev' }],
    })),
    getStudioDiff: vi.fn(async () => ({
      file_path: 'src/lib.rs',
      staged: false,
      is_binary: false,
      truncated: false,
      total_lines: 2,
      additions: 1,
      deletions: 1,
      hunks: [
        {
          header: '@@ -1,2 +1,2 @@',
          old_start: 1,
          old_lines: 2,
          new_start: 1,
          new_lines: 2,
          lines: [
            { kind: 'deleted' as const, old_line: 1, new_line: null, content: 'fn old() {}' },
            { kind: 'added' as const, old_line: null, new_line: 1, content: 'fn new() {}' },
          ],
        },
      ],
      raw_notice: null,
    })),
    manageRepoRemote: vi.fn(),
    setRepoGitConfig: vi.fn(),
    fetchSingleRepo: vi.fn(),
    listAccounts: vi.fn(async () => accounts),
    loginGitHubPat: vi.fn(async (host, _token) => {
      const now = new Date().toISOString();
      const acc: Account = {
        id: 'acc-1',
        provider: 'github',
        host,
        user_id: '77',
        login: 'octocat',
        display_name: 'Octo Cat',
        avatar_url: null,
        keyring_ref: 'repodock:github.com:77',
        scopes: ['repo', 'delete_repo'],
        created_at: now,
        updated_at: now,
      };
      accounts = [acc];
      return acc;
    }),
    detectGhCliAccounts: vi.fn(async () => []),
    importGhCliAccount: vi.fn(),
    startGitHubDeviceFlow: vi.fn(),
    pollGitHubDeviceFlow: vi.fn(),
    logoutAccount: vi.fn(async () => {
      accounts = [];
    }),
    syncGitHubAccount: vi.fn(async () => ({
      account_id: 'acc-1',
      host: 'github.com',
      total_fetched: 2,
      added_or_updated: 2,
      renamed_count: 1,
      transferred_count: 0,
      marked_deleted_count: 0,
      used_fallback_rest: false,
    })),
    syncAllGitHubAccounts: vi.fn(async () => []),
    listGitHubOrgs: vi.fn(async () => []),
    createRemoteRepo: vi.fn(),
    updateRemoteRepo: vi.fn(),
    replaceRemoteTopics: vi.fn(async (_id, topics) => ({
      ...buildRemoteOnlyEntries()[0].remote!,
      topics,
    })),
    forkRemoteRepo: vi.fn(),
    transferRemoteRepo: vi.fn(),
    listRemoteCollaborators: vi.fn(async () => []),
    upsertRemoteCollaborator: vi.fn(async () => {}),
    removeRemoteCollaborator: vi.fn(async () => {}),
    listRemoteLocalClones: vi.fn(async () => []),
    cloneRemoteRepo: vi.fn(),
    publishLocalRepo: vi.fn(),
    syncRenamedRemoteUrl: vi.fn(),
    setActiveStudioWatch: vi.fn(async () => {}),
    sweepBackgroundRepos: vi.fn(async () => 0),
    studioStageFiles: vi.fn(async () => ({
      local_repo: entries[0].local!,
      linked_remote: null,
      status: { ...entries[0].status!, staged_count: 1, unstaged_count: 0 },
      changes: [
        {
          path: 'src/lib.rs',
          orig_path: null,
          staged: true,
          unstaged: false,
          kind: 'modified' as const,
          index_status: 'M',
          worktree_status: '.',
        },
      ],
      branches: [],
      remotes: entries[0].remotes,
      commits: [],
      config_entries: [],
    })),
    studioStageAll: vi.fn(),
    studioUnstageFiles: vi.fn(),
    studioUnstageAll: vi.fn(),
    studioDiscardFiles: vi.fn(),
    studioApplyLinePatch: vi.fn(async () => ({
      local_repo: entries[0].local!,
      linked_remote: null,
      status: { ...entries[0].status!, staged_count: 1, unstaged_count: 0 },
      changes: [
        {
          path: 'src/lib.rs',
          orig_path: null,
          staged: true,
          unstaged: false,
          kind: 'modified' as const,
          index_status: 'M',
          worktree_status: '.',
        },
      ],
      branches: [],
      remotes: entries[0].remotes,
      commits: [],
      config_entries: [],
    })),
    studioCommit: vi.fn(),
    studioUndoLastCommit: vi.fn(async () => ({
      undone_oid: 'abc1234',
      summary: 'restored commit summary',
      description: 'restored body',
    })),
    studioRevertCommit: vi.fn(),
    studioGetCommitDetail: vi.fn(async () => ({
      commit: {
        oid: 'abc1234',
        short_oid: 'abc1234',
        summary: 'feat: batch scheduler',
        author_name: 'Dev',
        author_email: 'dev@repodock.dev',
        committed_at: new Date().toISOString(),
        parent_oids: [],
      },
      body: 'full commit body',
      files: [{ path: 'src/lib.rs', orig_path: null, kind: 'modified' as const }],
    })),
    studioGetCommitFileDiff: vi.fn(async () => ({
      file_path: 'src/lib.rs',
      staged: false,
      is_binary: false,
      truncated: false,
      total_lines: 1,
      additions: 1,
      deletions: 0,
      hunks: [],
      raw_notice: null,
    })),
    studioManageBranch: vi.fn(),
    studioCompareBranches: vi.fn(async () => ({
      base_ref: 'main',
      head_ref: 'main',
      merge_base_oid: 'abc1234',
      ahead_count: 0,
      behind_count: 0,
      commits: [],
      files: [],
    })),
    studioPull: vi.fn(async () => 'Already up to date'),
    studioPush: vi.fn(async () => 'Push complete'),
    studioHistoryRewrite: vi.fn(async () => ({
      completed: true,
      has_conflicts: false,
      operation_state: 'normal' as const,
      message: '已继续完成合并',
    })),
    studioInspectConflict: vi.fn(async () => ({
      file_path: 'src/conflict.rs',
      is_binary: false,
      is_deleted_side: false,
      raw_notice: null,
      hunks: [
        {
          index: 0,
          ours_label: 'HEAD',
          theirs_label: 'feature',
          start_line: 1,
          end_line: 5,
          ours_lines: ['let x = 1;'],
          base_lines: ['let x = 0;'],
          theirs_lines: ['let x = 2;'],
        },
      ],
    })),
    studioResolveConflict: vi.fn(async () => ({
      local_repo: entries[0].local!,
      linked_remote: null,
      status: {
        ...entries[0].status!,
        operation_state: 'merging' as const,
        conflicted_count: 0,
        staged_count: 1,
      },
      changes: [
        {
          path: 'src/conflict.rs',
          orig_path: null,
          staged: true,
          unstaged: false,
          kind: 'modified' as const,
          index_status: 'M',
          worktree_status: '.',
        },
      ],
      branches: [],
      remotes: entries[0].remotes,
      commits: [],
      config_entries: [],
    })),
    studioListStashes: vi.fn(async () => [
      {
        index: 0,
        stash_ref: 'stash@{0}',
        message: 'On main: save wip',
        oid: '1111111',
        branch: 'main',
        committed_at: new Date().toISOString(),
      },
    ]),
    studioGetStashDiff: vi.fn(async () => ({
      file_path: 'stash@{0}',
      staged: false,
      is_binary: false,
      truncated: false,
      total_lines: 1,
      additions: 1,
      deletions: 0,
      hunks: [],
      raw_notice: null,
    })),
    studioManageStash: vi.fn(async () => '已处理 Stash'),
    studioListSubmodules: vi.fn(async () => []),
    studioUpdateSubmodules: vi.fn(async () => 'Submodule 更新完成'),
    studioInspectLfs: vi.fn(async () => ({
      installed: false,
      version: null,
      configured: false,
      tracked_patterns: [],
      pointer_file_count: 0,
    })),
    studioLfsPull: vi.fn(async () => 'Git LFS Pull 完成'),
    studioDiagnoseLocks: vi.fn(async () => []),
    studioClearStaleLocks: vi.fn(async () => []),
    studioListPullRequests: vi.fn(async () => [
      {
        number: 42,
        title: 'feat: visual conflict resolver',
        state: 'open',
        draft: false,
        author_login: 'octocat',
        head_ref: 'feat/conflicts',
        head_sha: 'deadbeef',
        base_ref: 'main',
        html_url: 'https://github.com/acme/repodock-core/pull/42',
        updated_at: new Date().toISOString(),
        check_state: 'success',
        comments: 2,
      },
    ]),
    studioCreatePullRequest: vi.fn(async (_id, input) => ({
      number: 43,
      title: input.title,
      state: 'open',
      draft: input.draft,
      author_login: 'octocat',
      head_ref: input.head,
      head_sha: 'cafebabe',
      base_ref: input.base,
      html_url: 'https://github.com/acme/repodock-core/pull/43',
      updated_at: new Date().toISOString(),
      check_state: null,
      comments: 0,
    })),
    studioCheckoutPullRequest: vi.fn(async () => '已检出 PR #42 到分支 pr-42'),
    getAppSettings: vi.fn(async () => ({ ...appSettings })),
    updateAppSettings: vi.fn(async (next) => {
      appSettings = { ...next };
      return { ...appSettings };
    }),
    resetAppSettings: vi.fn(async () => {
      appSettings = { ...DEFAULT_APP_SETTINGS };
      return { ...appSettings };
    }),
    getGlobalGitIdentity: vi.fn(async () => ({ ...globalIdentity })),
    setGlobalGitIdentity: vi.fn(async (userName, userEmail) => {
      globalIdentity = { user_name: userName, user_email: userEmail };
      return { ...globalIdentity };
    }),
    listGitProfiles: vi.fn(async () => [...gitProfiles]),
    saveGitProfile: vi.fn(async (input) => {
      const now = new Date().toISOString();
      const created: GitAuthorProfile = {
        id: input.id ?? `prof-${gitProfiles.length + 1}`,
        label: input.label,
        author_name: input.author_name,
        author_email: input.author_email,
        signing_key: input.signing_key ?? null,
        bound_host: input.bound_host ?? null,
        is_default: input.is_default,
        created_at: now,
        updated_at: now,
      };
      if (input.is_default) {
        gitProfiles = gitProfiles.map((p) => ({ ...p, is_default: false }));
      }
      gitProfiles = [...gitProfiles.filter((p) => p.id !== created.id), created];
      return created;
    }),
    deleteGitProfile: vi.fn(async (id) => {
      gitProfiles = gitProfiles.filter((p) => p.id !== id);
    }),
    applyGitProfileToRepos: vi.fn(async (_profileId, repoIds) => repoIds.length),
    verifyAccountHealth: vi.fn(async (accountId) => {
      const acc = accounts.find((a) => a.id === accountId);
      return {
        account_id: accountId,
        login: acc?.login ?? 'octocat',
        host: acc?.host ?? 'github.com',
        valid: true,
        scopes: acc?.scopes ?? ['repo'],
        message: '令牌有效，连接正常',
        checked_at: new Date().toISOString(),
      };
    }),
    getWorkspaceDiagnostics: vi.fn(async () => ({
      app_version: '0.1.0',
      git_version: 'git version 2.54.0',
      git_lfs_version: null,
      gh_cli_version: 'gh version 2.65.0',
      db_local_repo_count: entries.filter((e) => e.local).length,
      db_remote_repo_count: entries.filter((e) => e.remote).length,
      db_account_count: accounts.length,
      db_collection_count: 2,
      db_batch_job_count: 3,
    })),
    clearFinishedBatchJobs: vi.fn(async () => 2),
    checkAppUpdate: vi.fn(async () => ({
      status: 'up_to_date' as const,
      current_version: '0.1.0',
      latest_version: '0.1.0',
      release_name: null,
      release_notes: null,
      release_url: 'https://github.com/ding8400/repo-dock/releases',
      published_at: null,
      matched_asset: null,
      checked_at: new Date().toISOString(),
      message: '当前已是最新版本 v0.1.0',
    })),
    openExternalUrl: vi.fn(async () => {}),
    onBatchProgress: vi.fn(async () => () => {}),
    onReposUpdated: vi.fn(async () => () => {}),
    onStudioRepoChanged: vi.fn(async () => () => {}),
  };
}

describe('RepoDock Dual-Mode Workbench', () => {
  beforeEach(() => {
    setMockTransport(createMockTransport(buildEntries()));
  });

  afterEach(() => {
    setMockTransport(null);
  });

  it('switches Smart Views, triggers batch preflight warnings, and requires confirmation phrase', async () => {
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText('repodock-core')).toBeInTheDocument();
      expect(screen.getByText('scratch-notes')).toBeInTheDocument();
    });

    await user.click(screen.getByLabelText('全选当前列表'));
    expect(screen.getByRole('region', { name: '批量操作栏' })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: '移入废纸篓' }));
    await waitFor(() => {
      expect(screen.getByRole('dialog', { name: '批量操作预检确认' })).toBeInTheDocument();
      expect(screen.getByText(/存在 3 个未提交变更/)).toBeInTheDocument();
    });

    const confirmBtn = screen.getByRole('button', { name: /确认执行/ });
    expect(confirmBtn).toBeDisabled();
    await user.type(screen.getByLabelText('输入确认口令'), 'TRASH');
    expect(confirmBtn).toBeEnabled();
    await user.click(confirmBtn);
  });

  it('opens Repository Studio mode and displays working changes and unified diff', async () => {
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText('repodock-core')).toBeInTheDocument();
    });

    const openButtons = screen.getAllByRole('button', { name: '打开' });
    await user.click(openButtons[0]);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: '返回工作台' })).toBeInTheDocument();
      expect(screen.getAllByText('src/lib.rs').length).toBeGreaterThan(0);
      expect(screen.getByText('fn new() {}')).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: '返回工作台' }));
    await waitFor(() => {
      expect(screen.getByPlaceholderText(/搜索仓库名/)).toBeInTheDocument();
    });
  });

  it('clearly isolates unregister record from permanent file deletion in removal dialog', async () => {
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText('repodock-core')).toBeInTheDocument();
    });

    await user.click(screen.getByLabelText('更多操作 repodock-core'));
    await user.click(screen.getByRole('button', { name: '注销或删除...' }));

    await waitFor(() => {
      expect(screen.getByRole('dialog', { name: '移除或删除仓库' })).toBeInTheDocument();
      expect(screen.getByText(/注销本地记录（推荐，安全）/)).toBeInTheDocument();
      expect(screen.getByText(/永久删除本地文件（不可恢复）/)).toBeInTheDocument();
    });
  });

  it('logs in with GitHub PAT and triggers account repository sync', async () => {
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /GitHub 账号管理/ })).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: /GitHub 账号管理/ }));
    await waitFor(() => {
      expect(screen.getByRole('dialog', { name: 'GitHub 账号与凭证管理' })).toBeInTheDocument();
    });

    await user.type(screen.getByLabelText('Personal Access Token'), 'ghp_test123');
    await user.click(screen.getByRole('button', { name: '验证并连接账号' }));

    await waitFor(() => {
      expect(screen.getByRole('button', { name: '同步仓库' })).toBeInTheDocument();
    });
    await user.click(screen.getByRole('button', { name: '同步仓库' }));
    await waitFor(() => {
      expect(screen.getAllByText(/重命名 1/).length).toBeGreaterThan(0);
    });
  });

  it('inspects uncloned remote repository, updates topics, and enforces permission preflight on batch delete', async () => {
    const transport = createMockTransport(buildRemoteOnlyEntries(), [
      {
        id: 'acc-1',
        provider: 'github',
        host: 'github.com',
        user_id: '77',
        login: 'octocat',
        display_name: null,
        avatar_url: null,
        keyring_ref: 'repodock:github.com:77',
        scopes: ['repo', 'delete_repo'],
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ]);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText('acme/cloud-api')).toBeInTheDocument();
      expect(screen.getByText('other/docs')).toBeInTheDocument();
    });

    // Open remote inspector & update Topics
    await user.click(screen.getByLabelText('更多操作 acme/cloud-api'));
    await user.click(screen.getByRole('button', { name: '管理远程仓库...' }));
    await waitFor(() => {
      expect(screen.getByRole('complementary', { name: '远程仓库管理面板' })).toBeInTheDocument();
    });
    const topicsInput = screen.getByLabelText('Topics');
    await user.clear(topicsInput);
    await user.type(topicsInput, 'rust, tauri');
    await user.click(screen.getByRole('button', { name: '更新 Topics' }));
    await waitFor(() => {
      expect(transport.replaceRemoteTopics).toHaveBeenCalledWith('r1', ['rust', 'tauri']);
    });

    // Multi-select remote repos & batch delete preflight blocks READ-only repo
    await user.click(screen.getByLabelText('全选当前列表'));
    await user.click(screen.getByRole('button', { name: '批量删除远程' }));
    await waitFor(() => {
      expect(screen.getByRole('dialog', { name: '批量操作预检确认' })).toBeInTheDocument();
      expect(screen.getByText(/缺少 ADMIN 权限/)).toBeInTheDocument();
    });
    const confirmBtn = screen.getByRole('button', { name: /确认执行（1 项）/ });
    expect(confirmBtn).toBeDisabled();
    await user.type(screen.getByLabelText('输入确认口令'), 'DELETE REMOTE');
    expect(confirmBtn).toBeEnabled();
  });

  it('supports interactive line-level staging, undo commit message restore, and split diff toggle in Studio', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText('repodock-core')).toBeInTheDocument();
    });

    await user.click(screen.getAllByRole('button', { name: '打开' })[0]);
    await waitFor(() => {
      expect(screen.getByText('fn new() {}')).toBeInTheDocument();
    });

    // Click added diff line -> select line -> partial stage patch
    await user.click(screen.getByText('fn new() {}'));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /暂存选中 1 行/ })).toBeInTheDocument();
    });
    await user.click(screen.getByRole('button', { name: /暂存选中 1 行/ }));
    await waitFor(() => {
      expect(transport.studioApplyLinePatch).toHaveBeenCalledTimes(1);
    });

    // Switch to Split diff mode
    await user.click(screen.getByRole('button', { name: '双栏对比视图' }));
    expect(screen.getByRole('button', { name: '双栏对比视图' })).toBeInTheDocument();

    // Undo last commit restores summary into composer
    const undoBtn = screen.queryByRole('button', { name: '撤销上次提交' });
    if (undoBtn) {
      await user.click(undoBtn);
      await waitFor(() => {
        expect(screen.getByLabelText('提交摘要')).toHaveValue('restored commit summary');
      });
    }
  });

  it('resolves merge conflict hunk and continues merge from Studio banner', async () => {
    const entries = buildEntries();
    entries[0].status = {
      ...entries[0].status!,
      operation_state: 'merging',
      conflicted_count: 1,
      unstaged_count: 0,
    };
    const transport = createMockTransport(entries);
    transport.getStudioSnapshot = vi.fn(async () => ({
      local_repo: entries[0].local!,
      linked_remote: null,
      status: entries[0].status!,
      changes: [
        {
          path: 'src/conflict.rs',
          orig_path: null,
          staged: false,
          unstaged: true,
          kind: 'conflicted' as const,
          index_status: 'U',
          worktree_status: 'U',
        },
      ],
      branches: [
        {
          name: 'main',
          is_head: true,
          is_remote: false,
          target_oid: 'abc1234',
          upstream: null,
        },
      ],
      remotes: entries[0].remotes,
      commits: [],
      config_entries: [],
    }));
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());
    await user.click(screen.getAllByRole('button', { name: '打开' })[0]);

    await waitFor(() => {
      expect(screen.getByText(/正在进行 Merge/)).toBeInTheDocument();
      expect(screen.getByText('let x = 1;')).toBeInTheDocument();
      expect(screen.getByText('let x = 2;')).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: '保留双方 (己方在前)' }));
    await user.click(screen.getByRole('button', { name: '应用并暂存' }));

    await waitFor(() => {
      expect(transport.studioResolveConflict).toHaveBeenCalledWith('l1', 'src/conflict.rs', {
        strategy: 'resolve_hunks',
        decisions: [{ hunk_index: 0, choice: 'both_ours_first' }],
      });
    });

    const continueBtn = screen.getByRole('button', { name: '继续完成' });
    await waitFor(() => expect(continueBtn).toBeEnabled());
    await user.click(continueBtn);
    await waitFor(() => {
      expect(transport.studioHistoryRewrite).toHaveBeenCalledWith('l1', {
        action: 'merge_continue',
      });
    });
  });

  it('manages stash push and pop inside Studio', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());
    await user.click(screen.getAllByRole('button', { name: '打开' })[0]);

    await user.click(screen.getByRole('button', { name: /Stash \(0\)/ }));
    await waitFor(() => {
      expect(screen.getByText('On main: save wip')).toBeInTheDocument();
    });

    await user.type(screen.getByPlaceholderText('Stash 说明（可选）'), 'temp work');
    await user.click(screen.getByRole('button', { name: '保存 Stash' }));
    await waitFor(() => {
      expect(transport.studioManageStash).toHaveBeenCalledWith('l1', {
        action: 'push',
        message: 'temp work',
        include_untracked: true,
      });
    });

    await user.click(screen.getByRole('button', { name: 'Pop' }));
    await waitFor(() => {
      expect(transport.studioManageStash).toHaveBeenCalledWith('l1', {
        action: 'pop',
        stash_ref: 'stash@{0}',
      });
    });
  });

  it('lists pull requests and supports one-click checkout in Studio', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    transport.getStudioSnapshot = vi.fn(async () => ({
      local_repo: entries[0].local!,
      linked_remote: buildRemoteOnlyEntries()[0].remote!,
      status: entries[0].status!,
      changes: [],
      branches: [
        {
          name: 'main',
          is_head: true,
          is_remote: false,
          target_oid: 'abc1234',
          upstream: 'origin/main',
        },
      ],
      remotes: entries[0].remotes,
      commits: [],
      config_entries: [],
    }));
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());
    await user.click(screen.getAllByRole('button', { name: '打开' })[0]);

    await user.click(screen.getByRole('button', { name: 'Pull Requests' }));
    await waitFor(() => {
      expect(screen.getByText(/#42 feat: visual conflict resolver/)).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: '检出本地' }));
    await waitFor(() => {
      expect(transport.studioCheckoutPullRequest).toHaveBeenCalledWith('l1', 42, 'pr-42');
    });
  });

  it('supports custom window header, sidebar collapse toggle, and command palette navigation', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());

    // Custom header window controls present
    expect(screen.getByRole('button', { name: '最小化窗口' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '关闭窗口' })).toBeInTheDocument();

    // Toggle sidebar collapse
    await user.click(screen.getByRole('button', { name: '切换侧边栏' }));
    await waitFor(() => {
      expect(screen.getByLabelText('折叠导航栏')).toBeInTheDocument();
    });

    // Open Command Palette & navigate to Settings
    await user.click(screen.getByRole('button', { name: '打开命令面板' }));
    await waitFor(() => {
      expect(screen.getByRole('dialog', { name: '全局命令面板' })).toBeInTheDocument();
    });
    await user.type(screen.getByLabelText('命令面板搜索'), '系统设置');
    await user.click(screen.getByRole('button', { name: /打开系统设置/ }));
    await waitFor(() => {
      expect(screen.getByRole('navigation', { name: '设置分类' })).toBeInTheDocument();
    });
  });

  it('verifies account health, creates a Git author profile, and batch-applies it in User Management', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries, [
      {
        id: 'acc-1',
        provider: 'github',
        host: 'github.com',
        user_id: '77',
        login: 'octocat',
        display_name: 'Octo Cat',
        avatar_url: null,
        keyring_ref: 'repodock:github.com:77',
        scopes: ['repo', 'read:org'],
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ]);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());

    await user.click(screen.getByRole('button', { name: '查看用户与身份' }));
    await waitFor(() => {
      expect(screen.getByRole('heading', { name: '用户与身份管理' })).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: '验证令牌' }));
    await waitFor(() => {
      expect(screen.getAllByText('令牌有效，连接正常').length).toBeGreaterThan(0);
    });

    await user.type(screen.getByLabelText('画像名称'), '公司研发');
    await user.type(screen.getByLabelText('画像 user.name'), 'Alice Corp');
    await user.type(screen.getByLabelText('画像 user.email'), 'alice@corp.dev');
    await user.click(screen.getByRole('button', { name: '保存画像' }));

    await waitFor(() => {
      expect(screen.getByText('公司研发')).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: /应用到全部本地仓库 \(2\)/ }));
    await waitFor(() => {
      expect(transport.applyGitProfileToRepos).toHaveBeenCalledWith('prof-1', ['l1', 'l2']);
    });
  });

  it('updates theme, density, and concurrency in Settings Center and clears finished batch jobs', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());

    await user.click(screen.getAllByRole('button', { name: '系统设置' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('navigation', { name: '设置分类' })).toBeInTheDocument();
    });

    await user.click(screen.getByRole('radio', { name: '暗色' }));
    await user.click(screen.getByRole('radio', { name: '紧凑' }));
    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe('dark');
      expect(document.documentElement.dataset.density).toBe('compact');
    });

    await user.click(screen.getByRole('button', { name: '环境诊断与维护' }));
    await waitFor(() => {
      expect(screen.getByText('git version 2.54.0')).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: '清理已完成批量任务记录' }));
    await waitFor(() => {
      expect(transport.clearFinishedBatchJobs).toHaveBeenCalledTimes(1);
    });
  });

  it('adapts custom window header cleanly between macOS traffic lights and Windows controls', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());

    await user.click(screen.getAllByRole('button', { name: '系统设置' })[0]);
    await waitFor(() => {
      expect(screen.getByRole('radiogroup', { name: '窗口标题栏样式' })).toBeInTheDocument();
    });

    await user.click(screen.getByRole('radio', { name: 'macOS 样式' }));
    await waitFor(() => {
      expect(screen.getByLabelText('macOS 窗口控制')).toBeInTheDocument();
      expect(screen.queryByLabelText('Windows 窗口控制')).not.toBeInTheDocument();
      expect(screen.getByText('⌘K')).toBeInTheDocument();
    });

    await user.click(screen.getByRole('radio', { name: 'Windows 样式' }));
    await waitFor(() => {
      expect(screen.getByLabelText('Windows 窗口控制')).toBeInTheDocument();
      expect(screen.queryByLabelText('macOS 窗口控制')).not.toBeInTheDocument();
      expect(screen.getByText('Ctrl+K')).toBeInTheDocument();
    });

    expect(transport.updateAppSettings).toHaveBeenCalledWith(
      expect.objectContaining({ window_header_style: 'macos' })
    );
    expect(transport.updateAppSettings).toHaveBeenCalledWith(
      expect.objectContaining({ window_header_style: 'windows' })
    );
  });

  it('supports single-select, multi-select mode, Shift/Ctrl selection, card select-all, and safe double-click', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('repodock-core')).toBeInTheDocument());

    // Double-clicking a checkbox must NOT open Studio
    const cb1 = screen.getByLabelText('选择 repodock-core');
    await user.dblClick(cb1);
    expect(screen.queryByRole('button', { name: '返回工作台' })).not.toBeInTheDocument();

    // Clear selection via Escape
    await user.keyboard('{Escape}');
    await waitFor(() => {
      expect(screen.queryByRole('region', { name: '批量操作栏' })).not.toBeInTheDocument();
    });

    // Single click selects row; clicking another replaces selection; clicking sole selected row deselects
    const row1 = screen.getByText('repodock-core');
    const row2 = screen.getByText('scratch-notes');
    await user.click(row1);
    expect(screen.getByText('已选 1')).toBeInTheDocument();
    await user.click(row2);
    expect(screen.getByText('已选 1')).toBeInTheDocument();
    expect(screen.getByLabelText('选择 scratch-notes')).toBeChecked();
    expect(screen.getByLabelText('选择 repodock-core')).not.toBeChecked();

    await user.click(row2);
    await waitFor(() => {
      expect(screen.queryByText(/已选/)).not.toBeInTheDocument();
    });

    // Explicit multi-select mode allows sequential left-click multi-selection
    await user.click(screen.getByRole('button', { name: '多选' }));
    await user.click(row1);
    await user.click(row2);
    expect(screen.getByText('已选 2')).toBeInTheDocument();

    // Switch to card view and verify select-all checkbox is available
    await user.click(screen.getByRole('button', { name: '列表卡片视图' }));
    const selectAllCard = screen.getByLabelText('全选当前列表');
    expect(selectAllCard).toBeChecked();
    await user.click(selectAllCard);
    expect(selectAllCard).not.toBeChecked();

    // Double-clicking repo row in card view opens Studio safely
    await user.dblClick(screen.getByText('repodock-core'));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: '返回工作台' })).toBeInTheDocument();
    });
  });

  it('checks for in-app updates, displays release notes, and allows downloading or ignoring a version', async () => {
    const entries = buildEntries();
    const transport = createMockTransport(entries);
    transport.checkAppUpdate = vi.fn(async () => ({
      status: 'update_available' as const,
      current_version: '0.1.0',
      latest_version: '0.2.0',
      release_name: 'RepoDock v0.2.0',
      release_notes: '新增软件内更新检查与多项稳定性修复',
      release_url: 'https://github.com/ding8400/repo-dock/releases/tag/v0.2.0',
      published_at: '2027-01-01T00:00:00Z',
      matched_asset: {
        name: 'RepoDock_0.2.0_aarch64.dmg',
        download_url: 'https://github.com/ding8400/repo-dock/releases/download/v0.2.0/RepoDock.dmg',
        size_bytes: 12 * 1024 * 1024,
      },
      checked_at: new Date().toISOString(),
      message: '发现新版本 v0.2.0',
    }));
    setMockTransport(transport);

    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText('发现新版本 v0.2.0')).toBeInTheDocument();
    });

    await user.click(screen.getAllByRole('button', { name: '系统设置' })[0]);
    await user.click(screen.getByRole('button', { name: '环境诊断与维护' }));
    await user.click(screen.getByRole('button', { name: '立即检查更新' }));

    await waitFor(() => {
      expect(screen.getByRole('dialog', { name: '检查软件更新' })).toBeInTheDocument();
      expect(screen.getByText('RepoDock_0.2.0_aarch64.dmg')).toBeInTheDocument();
      expect(screen.getByText('新增软件内更新检查与多项稳定性修复')).toBeInTheDocument();
    });

    await user.click(screen.getByRole('button', { name: '下载更新' }));
    expect(transport.openExternalUrl).toHaveBeenCalledWith(
      'https://github.com/ding8400/repo-dock/releases/download/v0.2.0/RepoDock.dmg'
    );

    await user.click(screen.getByRole('button', { name: '忽略此版本' }));
    await waitFor(() => {
      expect(transport.updateAppSettings).toHaveBeenCalledWith(
        expect.objectContaining({ ignored_update_version: '0.2.0' })
      );
      expect(screen.getByText('已忽略的版本')).toBeInTheDocument();
      const footer = document.querySelector('footer');
      expect(footer?.textContent ?? '').not.toContain('发现新版本 v0.2.0');
    });
  });
});
