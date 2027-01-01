import { useCallback, useEffect, useMemo, useState } from 'react';
import { ErrorBoundary } from './components/ui';
import { AppTitleBar } from './components/layout/AppTitleBar';
import { SidebarRail, type ActiveSelectionFilter } from './components/layout/SidebarRail';
import { CommandPaletteModal } from './components/layout/CommandPaletteModal';
import { StatusBarFooter } from './components/layout/StatusBarFooter';
import { WorkbenchView } from './components/workbench/WorkbenchView';
import { RepoStudioView } from './components/studio/RepoStudioView';
import { UserManagementView } from './components/users/UserManagementView';
import { SettingsView } from './components/settings/SettingsView';
import { RemoteRepoInspectorDrawer } from './components/workbench/RemoteRepoInspectorDrawer';
import { ScanImportModal } from './components/modals/ScanImportModal';
import { CreateRepoModal } from './components/modals/CreateRepoModal';
import { CreateRemoteRepoModal } from './components/modals/CreateRemoteRepoModal';
import { CloneRemoteModal } from './components/modals/CloneRemoteModal';
import { PublishRepoModal } from './components/modals/PublishRepoModal';
import { AccountAuthModal } from './components/modals/AccountAuthModal';
import { SmartListEditorModal } from './components/modals/SmartListEditorModal';
import { BatchPreflightModal } from './components/modals/BatchPreflightModal';
import { RemovalConfirmModal } from './components/modals/RemovalConfirmModal';
import { UpdateCheckModal } from './components/modals/UpdateCheckModal';
import { BatchTaskDrawer } from './components/tasks/BatchTaskDrawer';
import { getTransport, pickDirectoryDialog } from './lib/bridge/transport';
import { getShortcutPrefix, resolveHeaderPlatform, syncNativeWindowChrome } from './lib/bridge/window';
import {
  DEFAULT_APP_SETTINGS,
  type Account,
  type AppSettings,
  type BatchJob,
  type BatchOperationKind,
  type BatchPreflightReport,
  type BuiltInSmartView,
  type Collection,
  type CollectionKind,
  type GlobalGitIdentity,
  type RemoteRepository,
  type RepoRemovalAction,
  type RepoSortField,
  type SidebarCounts,
  type SortDirection,
  type Tag,
  type ThemeMode,
  type UnifiedRepositoryEntry,
  type UpdateCheckResult,
  type WorkspaceId,
} from './types/models';

const EMPTY_COUNTS: SidebarCounts = {
  all: 0,
  local_all: 0,
  remote_uncloned: 0,
  local_unpublished: 0,
  dirty_worktree: 0,
  needs_sync: 0,
  missing_path: 0,
  archived: 0,
  favorites: 0,
};

const VIEW_TITLES: Record<BuiltInSmartView, string> = {
  all: '全部统一仓库',
  local_all: '本地仓库',
  remote_uncloned: '远程未克隆',
  local_unpublished: '本地未发布',
  dirty_worktree: '有未提交变更',
  needs_sync: '需推送或拉取',
  missing_path: '路径失效',
  archived: '已归档仓库',
  favorites: '已置顶收藏',
};

function resolveTheme(mode: ThemeMode): 'light' | 'dark' {
  if (mode === 'dark') return 'dark';
  if (mode === 'light') return 'light';
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  return 'light';
}

export function App() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_APP_SETTINGS);
  const [globalIdentity, setGlobalIdentity] = useState<GlobalGitIdentity>({
    user_name: null,
    user_email: null,
  });
  const [workspace, setWorkspace] = useState<WorkspaceId>('workbench');
  const [studioTabs, setStudioTabs] = useState<{ localRepoId: string; label: string }[]>([]);
  const [activeStudioId, setActiveStudioId] = useState<string | null>(null);

  const [accounts, setAccounts] = useState<Account[]>([]);
  const [counts, setCounts] = useState<SidebarCounts>(EMPTY_COUNTS);
  const [collections, setCollections] = useState<Collection[]>([]);
  const [tags, setTags] = useState<Tag[]>([]);
  const [entries, setEntries] = useState<UnifiedRepositoryEntry[]>([]);
  const [loading, setLoading] = useState(true);

  const [activeFilter, setActiveFilter] = useState<ActiveSelectionFilter>({
    type: 'view',
    id: 'all',
  });
  const [search, setSearch] = useState('');
  const [sortBy, setSortBy] = useState<RepoSortField>('last_activity');
  const [sortDir, setSortDir] = useState<SortDirection>('desc');
  const [selectedKeys, setSelectedKeys] = useState<Set<string>>(new Set());

  // Modals & Drawers
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [accountModalOpen, setAccountModalOpen] = useState(false);
  const [scanModalOpen, setScanModalOpen] = useState(false);
  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [createRemoteModalOpen, setCreateRemoteModalOpen] = useState(false);
  const [cloneTarget, setCloneTarget] = useState<{ remoteIds: string[]; label: string } | null>(null);
  const [publishEntry, setPublishEntry] = useState<UnifiedRepositoryEntry | null>(null);
  const [inspectedRemote, setInspectedRemote] = useState<RemoteRepository | null>(null);
  const [collectionModalKind, setCollectionModalKind] = useState<CollectionKind | null>(null);
  const [removalEntry, setRemovalEntry] = useState<UnifiedRepositoryEntry | null>(null);
  const [taskDrawerOpen, setTaskDrawerOpen] = useState(false);
  const [jobs, setJobs] = useState<BatchJob[]>([]);
  const [selectedJobId, setSelectedJobId] = useState<string | null>(null);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [autoCheckedOnce, setAutoCheckedOnce] = useState(false);
  const [settingsLoaded, setSettingsLoaded] = useState(false);

  // Pending batch preflight
  const [pendingBatch, setPendingBatch] = useState<{
    operation: BatchOperationKind;
    report: BatchPreflightReport;
  } | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 3200);
  }, []);

  // Apply theme, density, and native window chrome tokens on <html>
  useEffect(() => {
    const apply = () => {
      document.documentElement.dataset.theme = resolveTheme(settings.theme_mode);
      document.documentElement.dataset.density = settings.ui_density;
      const headerPlatform = resolveHeaderPlatform(settings.window_header_style);
      document.documentElement.style.setProperty(
        '--titlebar-h',
        headerPlatform === 'macos' ? '48px' : '44px'
      );
    };
    apply();
    syncNativeWindowChrome(settings.window_header_style);
    if (
      settings.theme_mode === 'system' &&
      typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function'
    ) {
      const mql = window.matchMedia('(prefers-color-scheme: dark)');
      mql.addEventListener?.('change', apply);
      return () => mql.removeEventListener?.('change', apply);
    }
  }, [settings.theme_mode, settings.ui_density, settings.window_header_style]);

  const loadSettingsAndIdentity = useCallback(async () => {
    const transport = getTransport();
    try {
      const [nextSettings, nextIdentity] = await Promise.all([
        transport.getAppSettings(),
        transport.getGlobalGitIdentity(),
      ]);
      if (nextSettings) setSettings(nextSettings);
      if (nextIdentity) setGlobalIdentity(nextIdentity);
    } catch {
      // Keep defaults gracefully
    } finally {
      setSettingsLoaded(true);
    }
  }, []);

  const handleCheckUpdate = useCallback(
    async (opts?: { silent?: boolean; openModal?: boolean }) => {
      if (opts?.openModal) setUpdateModalOpen(true);
      setCheckingUpdate(true);
      setUpdateError(null);
      try {
        const res = await getTransport().checkAppUpdate(settings.update_repo);
        setUpdateResult(res);
        if (!opts?.silent && !opts?.openModal) {
          notify(res.message);
        }
      } catch (e) {
        const msg = String(e);
        setUpdateError(msg);
        if (!opts?.silent && !opts?.openModal) {
          notify(`检查更新失败：${msg}`);
        }
      } finally {
        setCheckingUpdate(false);
      }
    },
    [notify, settings.update_repo]
  );

  // Silent startup update check (once after settings load)
  useEffect(() => {
    if (!settingsLoaded || autoCheckedOnce) return;
    setAutoCheckedOnce(true);
    if (settings.auto_check_updates) {
      handleCheckUpdate({ silent: true });
    }
  }, [autoCheckedOnce, handleCheckUpdate, settings.auto_check_updates, settingsLoaded]);

  useEffect(() => {
    loadSettingsAndIdentity();
  }, [loadSettingsAndIdentity]);

  const handleUpdateSettings = useCallback(
    async (next: AppSettings) => {
      setSettings(next);
      try {
        const saved = await getTransport().updateAppSettings(next);
        setSettings(saved);
      } catch (e) {
        notify(`保存设置失败：${String(e)}`);
      }
    },
    [notify]
  );

  const handleResetSettings = useCallback(async () => {
    try {
      const defaults = await getTransport().resetAppSettings();
      setSettings(defaults);
      notify('已恢复默认设置');
    } catch (e) {
      notify(`重置设置失败：${String(e)}`);
    }
  }, [notify]);

  const handleCycleThemeMode = useCallback(() => {
    const order: ThemeMode[] = ['light', 'dark', 'system'];
    const idx = order.indexOf(settings.theme_mode);
    const next = order[(idx + 1) % order.length];
    handleUpdateSettings({ ...settings, theme_mode: next });
  }, [handleUpdateSettings, settings]);

  const refreshData = useCallback(async () => {
    const transport = getTransport();
    setLoading(true);
    try {
      const [nextAccounts, nextCounts, nextCols, nextTags, nextEntries, nextJobs] =
        await Promise.all([
          transport.listAccounts(),
          transport.getSidebarCounts(),
          transport.listCollections(),
          transport.listTags(),
          transport.queryRepositories({
            view: activeFilter.type === 'view' ? (activeFilter.id as BuiltInSmartView) : null,
            collection_id: activeFilter.type === 'collection' ? activeFilter.id : null,
            tag_id: activeFilter.type === 'tag' ? activeFilter.id : null,
            search: search.trim() || null,
            sort_by: sortBy,
            sort_dir: sortDir,
          }),
          transport.listBatchJobs(30),
        ]);
      setAccounts(nextAccounts);
      setCounts(nextCounts);
      setCollections(nextCols);
      setTags(nextTags);
      setEntries(nextEntries);
      setJobs(nextJobs);

      if (inspectedRemote) {
        const refreshed = nextEntries.find(
          (e) => e.remote?.id === inspectedRemote.id
        )?.remote;
        if (refreshed) setInspectedRemote(refreshed);
      }
    } catch (e) {
      notify(`加载数据失败：${String(e)}`);
    } finally {
      setLoading(false);
    }
  }, [activeFilter, search, sortBy, sortDir, notify]);

  useEffect(() => {
    refreshData();
  }, [refreshData]);

  useEffect(() => {
    const transport = getTransport();
    let unsubBatch: (() => void) | undefined;
    let unsubRepos: (() => void) | undefined;

    transport
      .onBatchProgress((event) => {
        setJobs((prev) => {
          const idx = prev.findIndex((j) => j.id === event.job.id);
          if (idx === -1) return [event.job, ...prev];
          const copy = [...prev];
          copy[idx] = event.job;
          return copy;
        });
      })
      .then((fn) => {
        unsubBatch = fn;
      })
      .catch(() => {});

    transport
      .onReposUpdated(() => {
        refreshData();
      })
      .then((fn) => {
        unsubRepos = fn;
      })
      .catch(() => {});

    return () => {
      unsubBatch?.();
      unsubRepos?.();
    };
  }, [refreshData]);

  // Global keyboard shortcuts: ⌘K / ⌘, / ⌘B / ⌘Shift+M
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCommandPaletteOpen((v) => !v);
      } else if (mod && e.key === ',') {
        e.preventDefault();
        setWorkspace('settings');
      } else if (mod && e.key.toLowerCase() === 'b') {
        e.preventDefault();
        handleUpdateSettings({
          ...settings,
          sidebar_collapsed: !settings.sidebar_collapsed,
        });
      } else if (mod && e.shiftKey && e.key.toLowerCase() === 'm') {
        e.preventDefault();
        setWorkspace('workbench');
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [handleUpdateSettings, settings]);

  const viewTitle = useMemo(() => {
    if (activeFilter.type === 'view') {
      return VIEW_TITLES[activeFilter.id as BuiltInSmartView] ?? '仓库工作台';
    }
    if (activeFilter.type === 'collection') {
      return collections.find((c) => c.id === activeFilter.id)?.name ?? '自定义列表';
    }
    return `标签：${tags.find((t) => t.id === activeFilter.id)?.name ?? ''}`;
  }, [activeFilter, collections, tags]);

  const defaultAccount = useMemo(() => {
    if (accounts.length === 0) return null;
    if (settings.default_account_id) {
      return accounts.find((a) => a.id === settings.default_account_id) ?? accounts[0];
    }
    return accounts[0];
  }, [accounts, settings.default_account_id]);

  const runningJobCount = jobs.filter(
    (j) => j.status === 'running' || j.status === 'queued'
  ).length;

  const handleOpenStudio = (localRepoId: string) => {
    const entry = entries.find((e) => e.local?.id === localRepoId);
    const label = entry?.display_name ?? localRepoId.slice(0, 8);
    setStudioTabs((prev) =>
      prev.some((t) => t.localRepoId === localRepoId)
        ? prev
        : [...prev, { localRepoId, label }]
    );
    setActiveStudioId(localRepoId);
    setWorkspace('studio');
  };

  const handleCloseTab = (localRepoId: string) => {
    setStudioTabs((prev) => {
      const next = prev.filter((t) => t.localRepoId !== localRepoId);
      if (activeStudioId === localRepoId) {
        if (next.length > 0) {
          setActiveStudioId(next[next.length - 1].localRepoId);
        } else {
          setActiveStudioId(null);
          setWorkspace('workbench');
        }
      }
      return next;
    });
  };

  const handleRunBatch = async (
    operation: BatchOperationKind,
    targetIds: string[],
    needsPreflight: boolean
  ) => {
    const transport = getTransport();
    try {
      if (needsPreflight) {
        const report = await transport.preflightBatchAction({
          operation,
          target_ids: targetIds,
        });
        setPendingBatch({ operation, report });
      } else {
        const jobId = await transport.enqueueBatchAction({
          operation,
          target_ids: targetIds,
        });
        setSelectedJobId(jobId);
        setTaskDrawerOpen(true);
        setSelectedKeys(new Set());
        await refreshData();
      }
    } catch (e) {
      notify(`操作失败：${String(e)}`);
    }
  };

  const handleConfirmPreflight = async (allowedTargetIds: string[]) => {
    if (!pendingBatch) return;
    const op = pendingBatch.operation;
    setPendingBatch(null);
    try {
      const jobId = await getTransport().enqueueBatchAction({
        operation: op,
        target_ids: allowedTargetIds,
      });
      setSelectedJobId(jobId);
      setTaskDrawerOpen(true);
      setSelectedKeys(new Set());
      await refreshData();
    } catch (e) {
      notify(`提交批量任务失败：${String(e)}`);
    }
  };

  const handleRequestBatchMove = async (targetIds: string[]) => {
    const targetDir = await pickDirectoryDialog('选择移动后的目标父目录');
    if (!targetDir) return;
    await handleRunBatch(
      { kind: 'move_local_repos', target_parent_dir: targetDir },
      targetIds,
      true
    );
  };

  const handleRequestRelocate = async (localRepoId: string) => {
    const newPath = await pickDirectoryDialog('重新定位本地仓库目录');
    if (!newPath) return;
    try {
      await getTransport().relocateLocalRepo(localRepoId, newPath);
      notify('仓库路径已重新定位');
      await refreshData();
    } catch (e) {
      notify(`重定位失败：${String(e)}`);
    }
  };

  const handleExecuteRemoval = async (action: RepoRemovalAction) => {
    try {
      await getTransport().removeRepository(action);
      notify(
        action.action === 'unregister_local_record'
          ? '已注销本地记录（磁盘文件已保留）'
          : action.action === 'remove_from_collection'
            ? '已从列表移出'
            : action.action === 'delete_remote_repository'
              ? '已删除 GitHub 远程仓库（本地文件已保留）'
              : '已移除本地仓库目录'
      );
      await refreshData();
    } catch (e) {
      notify(`操作失败：${String(e)}`);
    }
  };

  const handleCreateTag = async () => {
    const name = window.prompt('输入新标签名称');
    if (!name || !name.trim()) return;
    try {
      await getTransport().createTag(name.trim(), '#0b57d0');
      await refreshData();
    } catch (e) {
      notify(`创建标签失败：${String(e)}`);
    }
  };

  const shortcutPrefix = getShortcutPrefix(settings.window_header_style);

  return (
    <div
      className="flex h-screen w-screen flex-col overflow-hidden"
      style={{ backgroundColor: 'var(--bg-rail)' }}
    >
      {/* Frameless Cross-Platform Custom Desktop Header */}
      <AppTitleBar
        headerStyle={settings.window_header_style}
        workspace={workspace}
        onSelectWorkspace={(ws) => {
          if (ws === 'studio' && !activeStudioId) return;
          setWorkspace(ws);
        }}
        studioTabs={studioTabs}
        activeStudioId={activeStudioId}
        onSelectStudioTab={(id) => {
          setActiveStudioId(id);
          setWorkspace('studio');
        }}
        onCloseStudioTab={handleCloseTab}
        onToggleSidebar={() =>
          handleUpdateSettings({
            ...settings,
            sidebar_collapsed: !settings.sidebar_collapsed,
          })
        }
        onOpenCommandPalette={() => setCommandPaletteOpen(true)}
        runningJobCount={runningJobCount}
        onOpenTasks={() => setTaskDrawerOpen(true)}
        themeMode={settings.theme_mode}
        onCycleThemeMode={handleCycleThemeMode}
        defaultAccount={defaultAccount}
      />

      {/* Middle Shell: Collapsible Navigation Rail + Rounded Workspace Sheet */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        <SidebarRail
          counts={counts}
          collections={collections}
          tags={tags}
          activeFilter={activeFilter}
          onSelectFilter={(f) => {
            setActiveFilter(f);
            setSelectedKeys(new Set());
            setWorkspace('workbench');
          }}
          onNewCollection={(kind) => setCollectionModalKind(kind)}
          onDeleteCollection={async (id) => {
            await getTransport().deleteCollection(id);
            if (activeFilter.type === 'collection' && activeFilter.id === id) {
              setActiveFilter({ type: 'view', id: 'all' });
            }
            await refreshData();
          }}
          onCreateTag={handleCreateTag}
          onOpenTasks={() => setTaskDrawerOpen(true)}
          runningJobCount={runningJobCount}
          workspace={workspace}
          onSelectWorkspace={(ws) => {
            if (ws === 'studio' && !activeStudioId) return;
            setWorkspace(ws);
          }}
          collapsed={settings.sidebar_collapsed}
          accounts={accounts}
          onOpenAccounts={() => setAccountModalOpen(true)}
        />

        <main
          key={workspace}
          className="studio-stage animate-view-enter mb-[4px] mr-[14px] ml-[2px] flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden"
        >
          <ErrorBoundary resetKey={`${workspace}:${activeStudioId ?? ''}`} onRecover={() => setWorkspace('workbench')}>
          {workspace === 'users' ? (
            <UserManagementView
              accounts={accounts}
              settings={settings}
              globalIdentity={globalIdentity}
              entries={entries}
              onOpenConnectAccount={() => setAccountModalOpen(true)}
              onUpdateSettings={handleUpdateSettings}
              onRefreshGlobalIdentity={loadSettingsAndIdentity}
              onRefreshAll={refreshData}
              onNotify={notify}
            />
          ) : workspace === 'settings' ? (
            <SettingsView
              settings={settings}
              onUpdateSettings={handleUpdateSettings}
              onResetSettings={handleResetSettings}
              onNotify={notify}
              updateResult={updateResult}
              checkingUpdate={checkingUpdate}
              onCheckUpdate={() => handleCheckUpdate({ openModal: true })}
              onOpenUpdateModal={() => setUpdateModalOpen(true)}
            />
          ) : workspace === 'studio' && activeStudioId ? (
            <RepoStudioView
              tabs={studioTabs}
              activeRepoId={activeStudioId}
              onSelectTab={(id) => setActiveStudioId(id)}
              onCloseTab={handleCloseTab}
              onReturnWorkbench={() => setWorkspace('workbench')}
              defaultPullStrategy={settings.default_pull_strategy}
              defaultDiffMode={settings.default_diff_mode}
            />
          ) : (
            <WorkbenchView
              title={viewTitle}
              entries={entries}
              loading={loading}
              collections={collections}
              tags={tags}
              search={search}
              onSearchChange={setSearch}
              sortBy={sortBy}
              sortDir={sortDir}
              onSortChange={(f, d) => {
                setSortBy(f);
                setSortDir(d);
              }}
              selectedKeys={selectedKeys}
              onSelectedKeysChange={setSelectedKeys}
              onOpenStudio={handleOpenStudio}
              onToggleFavorite={async (localRepoId, next) => {
                await getTransport().toggleFavorite(localRepoId, next);
                await refreshData();
              }}
              onRefreshAll={() => {
                const allLocalIds = entries
                  .filter((e) => e.local)
                  .map((e) => e.local!.id);
                if (allLocalIds.length > 0) {
                  handleRunBatch({ kind: 'refresh_status' }, allLocalIds, false);
                }
              }}
              onOpenScanModal={() => setScanModalOpen(true)}
              onOpenCreateModal={() => setCreateModalOpen(true)}
              onOpenCreateRemoteModal={() => setCreateRemoteModalOpen(true)}
              hasAccount={accounts.length > 0}
              onRequestRelocate={(id) => handleRequestRelocate(id)}
              onRequestRemoval={(entry) => setRemovalEntry(entry)}
              onRunBatch={handleRunBatch}
              onRequestBatchMove={handleRequestBatchMove}
              onRequestCloneRemote={(remoteIds, label) =>
                setCloneTarget({ remoteIds, label })
              }
              onRequestPublishLocal={(entry) => setPublishEntry(entry)}
              onRequestBatchPublish={(localIds) => {
                if (accounts.length === 0) {
                  setAccountModalOpen(true);
                  return;
                }
                handleRunBatch(
                  {
                    kind: 'publish_local_repos',
                    account_id: defaultAccount?.id ?? accounts[0].id,
                    owner_org: null,
                    visibility: 'private',
                  },
                  localIds,
                  true
                );
              }}
              onInspectRemote={(remote) => setInspectedRemote(remote)}
              onSyncRenamedUrl={async (localRepoId) => {
                try {
                  await getTransport().syncRenamedRemoteUrl(localRepoId);
                  notify('本地 Remote URL 已同步更新');
                  await refreshData();
                } catch (e) {
                  notify(`同步失败：${String(e)}`);
                }
              }}
              activeCollectionId={
                activeFilter.type === 'collection' ? activeFilter.id : null
              }
              defaultLayoutMode={settings.default_workbench_layout}
              showPreviewPane={settings.show_preview_pane}
              onTogglePreviewPane={() =>
                handleUpdateSettings({
                  ...settings,
                  show_preview_pane: !settings.show_preview_pane,
                })
              }
            />
          )}
          </ErrorBoundary>
        </main>
      </div>

      {/* Persistent Engineering Status Bar */}
      <StatusBarFooter
        globalIdentity={globalIdentity}
        accountCount={accounts.length}
        repoCount={counts.all}
        autoWatchEnabled={settings.auto_watch_background_repos}
        shortcutPrefix={shortcutPrefix}
        appVersion={updateResult?.current_version ?? '0.1.0'}
        availableUpdateVersion={
          updateResult?.status === 'update_available' &&
          updateResult.latest_version &&
          updateResult.latest_version !== settings.ignored_update_version
            ? updateResult.latest_version
            : null
        }
        onOpenUpdate={() => {
          setUpdateModalOpen(true);
          if (!updateResult) handleCheckUpdate({ openModal: true });
        }}
        onOpenUsers={() => setWorkspace('users')}
        onOpenSettings={() => setWorkspace('settings')}
      />

      {/* Global Command Palette (⌘K / Ctrl+K) */}
      <CommandPaletteModal
        open={commandPaletteOpen}
        entries={entries}
        shortcutPrefix={shortcutPrefix}
        onClose={() => setCommandPaletteOpen(false)}
        onOpenRepo={handleOpenStudio}
        onNavigateWorkspace={(ws) => setWorkspace(ws)}
        onOpenScanModal={() => setScanModalOpen(true)}
        onOpenCreateModal={() => setCreateModalOpen(true)}
        onSyncAllAccounts={async () => {
          await getTransport().syncAllGitHubAccounts();
          notify('已触发全部账号同步');
          await refreshData();
        }}
        onCycleTheme={handleCycleThemeMode}
        onCheckUpdate={() => handleCheckUpdate({ openModal: true })}
      />

      {/* Modals & Drawers */}
      {accountModalOpen && (
        <AccountAuthModal
          accounts={accounts}
          onClose={() => setAccountModalOpen(false)}
          onChanged={(msg) => {
            if (msg) notify(msg);
            refreshData();
          }}
        />
      )}

      {scanModalOpen && (
        <ScanImportModal
          onClose={() => setScanModalOpen(false)}
          onImportPaths={(paths, groupName) =>
            handleRunBatch(
              { kind: 'scan_and_import', paths, group_name: groupName },
              [],
              false
            )
          }
          onAutoRelocated={(cnt) => {
            notify(`已自动重定位 ${cnt} 个缺失仓库`);
            refreshData();
          }}
        />
      )}

      {createModalOpen && (
        <CreateRepoModal
          defaultParentDir={settings.default_workspace_dir}
          defaultBranch={settings.default_branch_name}
          onClose={() => setCreateModalOpen(false)}
          onCreateBatch={(parentDir, names, defaultBranch, groupName) =>
            handleRunBatch(
              {
                kind: 'create_local_repos',
                parent_dir: parentDir,
                names,
                default_branch: defaultBranch,
                group_name: groupName,
              },
              [],
              true
            )
          }
        />
      )}

      {createRemoteModalOpen && accounts.length > 0 && (
        <CreateRemoteRepoModal
          accounts={accounts}
          onClose={() => setCreateRemoteModalOpen(false)}
          onCreateBatch={(args) =>
            handleRunBatch(
              {
                kind: 'create_remote_repos',
                ...args,
              },
              [],
              true
            )
          }
        />
      )}

      {cloneTarget && (
        <CloneRemoteModal
          remoteIds={cloneTarget.remoteIds}
          label={cloneTarget.label}
          defaultParentDir={settings.default_workspace_dir}
          defaultUseSsh={settings.preferred_clone_protocol === 'ssh'}
          onClose={() => setCloneTarget(null)}
          onConfirm={(parentDir, useSsh, groupName) =>
            handleRunBatch(
              {
                kind: 'clone_remote_repos',
                parent_dir: parentDir,
                use_ssh: useSsh,
                group_name: groupName,
              },
              cloneTarget.remoteIds,
              true
            )
          }
        />
      )}

      {publishEntry && publishEntry.local && accounts.length > 0 && (
        <PublishRepoModal
          accounts={accounts}
          localRepoId={publishEntry.local.id}
          defaultName={publishEntry.local.display_name}
          onClose={() => setPublishEntry(null)}
          onPublished={(msg) => {
            notify(msg);
            refreshData();
          }}
        />
      )}

      {inspectedRemote && (
        <RemoteRepoInspectorDrawer
          remote={inspectedRemote}
          onClose={() => setInspectedRemote(null)}
          onUpdated={(msg) => {
            if (msg) notify(msg);
            refreshData();
          }}
          onRequestClone={(remote) =>
            setCloneTarget({ remoteIds: [remote.id], label: remote.name })
          }
        />
      )}

      {collectionModalKind && (
        <SmartListEditorModal
          initialKind={collectionModalKind}
          onClose={() => setCollectionModalKind(null)}
          onSave={async (name, kind, smartRuleJson) => {
            await getTransport().saveCollection({
              name,
              kind,
              smart_rule_json: smartRuleJson,
            });
            await refreshData();
          }}
        />
      )}

      {pendingBatch && (
        <BatchPreflightModal
          report={pendingBatch.report}
          onCancel={() => setPendingBatch(null)}
          onConfirm={handleConfirmPreflight}
        />
      )}

      {removalEntry && (
        <RemovalConfirmModal
          entry={removalEntry}
          onClose={() => setRemovalEntry(null)}
          onExecute={handleExecuteRemoval}
        />
      )}

      {updateModalOpen && (
        <UpdateCheckModal
          currentVersion={updateResult?.current_version ?? '0.1.0'}
          checking={checkingUpdate}
          result={updateResult}
          error={updateError}
          ignoredVersion={settings.ignored_update_version}
          onCheckAgain={() => handleCheckUpdate({ openModal: true })}
          onIgnoreVersion={(ver) => {
            handleUpdateSettings({ ...settings, ignored_update_version: ver });
            notify(`已忽略版本 v${ver}`);
          }}
          onClose={() => setUpdateModalOpen(false)}
        />
      )}

      <BatchTaskDrawer
        open={taskDrawerOpen}
        jobs={jobs}
        selectedJobId={selectedJobId}
        onSelectJob={(id) => setSelectedJobId(id)}
        onClose={() => setTaskDrawerOpen(false)}
        onRefreshJobs={refreshData}
      />

      {toast && (
        <div
          role="status"
          className="animate-item-enter fixed bottom-8 right-5 z-50 rounded-[10px] border px-4 py-2.5 text-[14px] font-medium"
          style={{
            backgroundColor: 'var(--surface)',
            borderColor: 'var(--border-strong)',
            boxShadow: 'var(--shadow-popover)',
            color: 'var(--text-primary)',
          }}
        >
          {toast}
        </div>
      )}
    </div>
  );
}
