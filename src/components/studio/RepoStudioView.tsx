import { useCallback, useEffect, useState } from 'react';
import {
  AlertTriangle,
  Archive,
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Download,
  FileDiff,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  Lock,
  Plus,
  RefreshCw,
  Settings,
  Trash2,
  X,
} from 'lucide-react';
import type {
  BranchAction,
  CommitInput,
  ConflictResolutionStrategy,
  DiffViewMode,
  HistoryRewriteAction,
  HunkLineSelection,
  LfsStatusInfo,
  ParsedDiff,
  PatchDirection,
  PullStrategy,
  RepoLockInfo,
  RepoStudioSnapshot,
  SubmoduleInfo,
  UndoCommitOutcome,
  WorkingFileChange,
} from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { Button, IconButton, NavTabs } from '../ui';
import { ChangesCommitPanel } from './ChangesCommitPanel';
import { DiffViewerPanel } from './DiffViewerPanel';
import { HistoryComparePanel } from './HistoryComparePanel';
import { BranchesPanel } from './BranchesPanel';
import { ConflictResolverPanel } from './ConflictResolverPanel';
import { StashPanel } from './StashPanel';
import { PullRequestsPanel } from './PullRequestsPanel';

interface OpenTab {
  localRepoId: string;
  label: string;
}

interface RepoStudioViewProps {
  tabs: OpenTab[];
  activeRepoId: string;
  onSelectTab: (localRepoId: string) => void;
  onCloseTab: (localRepoId: string) => void;
  onReturnWorkbench: () => void;
  defaultPullStrategy?: PullStrategy;
  defaultDiffMode?: DiffViewMode;
}

export function RepoStudioView({
  tabs,
  activeRepoId,
  onSelectTab,
  onCloseTab,
  onReturnWorkbench,
  defaultPullStrategy = 'merge',
  defaultDiffMode = 'unified',
}: RepoStudioViewProps) {
  const [snapshot, setSnapshot] = useState<RepoStudioSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [activeSubTab, setActiveSubTab] = useState<
    'changes' | 'history' | 'branches' | 'stash' | 'prs' | 'remotes' | 'config'
  >('changes');

  const [selectedChange, setSelectedChange] = useState<{
    change: WorkingFileChange;
    stagedView: boolean;
  } | null>(null);
  const [diff, setDiff] = useState<ParsedDiff | null>(null);
  const [diffLoading, setDiffLoading] = useState(false);

  const [pullStrategy, setPullStrategy] = useState<PullStrategy>(defaultPullStrategy);
  const [forceWithLease, setForceWithLease] = useState(false);
  const [locks, setLocks] = useState<RepoLockInfo[]>([]);
  const [submodules, setSubmodules] = useState<SubmoduleInfo[]>([]);
  const [lfsStatus, setLfsStatus] = useState<LfsStatusInfo | null>(null);
  const [newRemoteName, setNewRemoteName] = useState('');
  const [newRemoteUrl, setNewRemoteUrl] = useState('');
  const [cfgKey, setCfgKey] = useState('user.name');
  const [cfgVal, setCfgVal] = useState('');
  const [toast, setToast] = useState<string | null>(null);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 2800);
  };

  const applySnapshot = useCallback((snap: RepoStudioSnapshot) => {
    setSnapshot(snap);
    setSelectedChange((prev) => {
      if (snap.changes.length === 0) return null;
      if (prev) {
        const still = snap.changes.find(
          (c) =>
            c.path === prev.change.path &&
            (prev.stagedView ? c.staged : c.unstaged)
        );
        if (still) return { change: still, stagedView: prev.stagedView };
      }
      const firstUnstaged = snap.changes.find((c) => c.unstaged);
      if (firstUnstaged) return { change: firstUnstaged, stagedView: false };
      return { change: snap.changes[0], stagedView: snap.changes[0].staged };
    });
  }, []);

  const loadSnapshot = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const snap = await getTransport().getStudioSnapshot(activeRepoId);
      applySnapshot(snap);
      getTransport()
        .studioDiagnoseLocks(activeRepoId)
        .then(setLocks)
        .catch(() => setLocks([]));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [activeRepoId, applySnapshot]);

  useEffect(() => {
    if (activeSubTab !== 'config') return;
    getTransport()
      .studioListSubmodules(activeRepoId)
      .then(setSubmodules)
      .catch(() => setSubmodules([]));
    getTransport()
      .studioInspectLfs(activeRepoId)
      .then(setLfsStatus)
      .catch(() => setLfsStatus(null));
  }, [activeRepoId, activeSubTab]);

  useEffect(() => {
    loadSnapshot();
    // Mount L1 active Studio watcher & subscribe to debounced external change events
    const transport = getTransport();
    transport.setActiveStudioWatch(activeRepoId).catch(() => {});
    let unsub: (() => void) | undefined;
    transport
      .onStudioRepoChanged((rid) => {
        if (rid === activeRepoId) {
          loadSnapshot();
        }
      })
      .then((fn) => {
        unsub = fn;
      })
      .catch(() => {});
    return () => {
      unsub?.();
      transport.setActiveStudioWatch(null).catch(() => {});
    };
  }, [activeRepoId, loadSnapshot]);

  useEffect(() => {
    if (!selectedChange) {
      setDiff(null);
      return;
    }
    let cancelled = false;
    setDiffLoading(true);
    getTransport()
      .getStudioDiff(activeRepoId, selectedChange.change.path, selectedChange.stagedView)
      .then((d) => {
        if (!cancelled) setDiff(d);
      })
      .catch(() => {
        if (!cancelled) setDiff(null);
      })
      .finally(() => {
        if (!cancelled) setDiffLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [activeRepoId, selectedChange]);

  const handleFetch = async () => {
    try {
      const msg = await getTransport().fetchSingleRepo(activeRepoId);
      showToast(msg);
      await loadSnapshot();
    } catch (e) {
      showToast(`Fetch 失败：${String(e)}`);
    }
  };

  const handlePull = async () => {
    try {
      const msg = await getTransport().studioPull(activeRepoId, null, pullStrategy);
      showToast(msg);
      await loadSnapshot();
    } catch (e) {
      showToast(`Pull 失败：${String(e)}`);
    }
  };

  const handlePush = async () => {
    try {
      if (forceWithLease) {
        const ok = window.confirm('确认使用 --force-with-lease 强制推送当前分支吗？');
        if (!ok) return;
      }
      const needUpstream = !snapshot?.status.upstream_ref;
      const msg = await getTransport().studioPush(
        activeRepoId,
        null,
        needUpstream,
        forceWithLease
      );
      showToast(msg);
      setForceWithLease(false);
      await loadSnapshot();
    } catch (e) {
      showToast(`Push 失败：${String(e)}`);
    }
  };

  const handleHistoryRewrite = async (action: HistoryRewriteAction) => {
    try {
      const outcome = await getTransport().studioHistoryRewrite(activeRepoId, action);
      await loadSnapshot();
      if (outcome.has_conflicts) {
        setActiveSubTab('changes');
        showToast(outcome.message || '检测到冲突，请解决后继续操作');
      } else {
        showToast(outcome.message);
      }
    } catch (e) {
      showToast(`操作失败：${String(e)}`);
    }
  };

  const handleResolveConflict = async (
    filePath: string,
    strategy: ConflictResolutionStrategy
  ) => {
    try {
      const snap = await getTransport().studioResolveConflict(
        activeRepoId,
        filePath,
        strategy
      );
      applySnapshot(snap);
      showToast(`已解决冲突：${filePath}`);
    } catch (e) {
      showToast(`解决冲突失败：${String(e)}`);
    }
  };

  const handleClearLocks = async () => {
    try {
      const removed = await getTransport().studioClearStaleLocks(activeRepoId);
      setLocks([]);
      showToast(removed.length > 0 ? `已清理锁文件：${removed.join(', ')}` : '无残留锁文件');
    } catch (e) {
      showToast(`清理锁文件失败：${String(e)}`);
    }
  };

  const handleApplyPatch = async (direction: PatchDirection, selections: HunkLineSelection[]) => {
    if (!selectedChange) return;
    try {
      const snap = await getTransport().studioApplyLinePatch(activeRepoId, {
        file_path: selectedChange.change.path,
        staged_source: selectedChange.stagedView,
        is_untracked: selectedChange.change.kind === 'untracked',
        direction,
        selections,
      });
      applySnapshot(snap);
      showToast(
        direction === 'stage'
          ? '已暂存选中行'
          : direction === 'unstage'
            ? '已取消暂存选中行'
            : '已丢弃选中行'
      );
    } catch (e) {
      showToast(`补丁应用失败：${String(e)}`);
    }
  };

  const handleDiscardFile = async (chg: WorkingFileChange) => {
    const ok = window.confirm(`确定丢弃 ${chg.path} 的未提交变更吗？`);
    if (!ok) return;
    try {
      const snap =
        chg.kind === 'untracked'
          ? await getTransport().studioDiscardFiles(activeRepoId, [], [chg.path])
          : await getTransport().studioDiscardFiles(activeRepoId, [chg.path], []);
      applySnapshot(snap);
      showToast(`已丢弃 ${chg.path}`);
    } catch (e) {
      showToast(`丢弃失败：${String(e)}`);
    }
  };

  const handleCommit = async (input: CommitInput) => {
    try {
      const snap = await getTransport().studioCommit(activeRepoId, input);
      applySnapshot(snap);
      showToast(input.amend ? '已 Amend 上次提交' : '提交成功');
    } catch (e) {
      showToast(`提交失败：${String(e)}`);
      throw e;
    }
  };

  const handleUndo = async (): Promise<UndoCommitOutcome | null> => {
    try {
      const outcome = await getTransport().studioUndoLastCommit(activeRepoId);
      await loadSnapshot();
      showToast(`已撤销提交：${outcome.summary}`);
      return outcome;
    } catch (e) {
      showToast(`撤销失败：${String(e)}`);
      return null;
    }
  };

  const handleRevert = async (oid: string) => {
    try {
      const created = await getTransport().studioRevertCommit(activeRepoId, oid);
      await loadSnapshot();
      showToast(`已 Revert：${created.summary}`);
    } catch (e) {
      showToast(`Revert 失败：${String(e)}`);
    }
  };

  const handleManageBranch = async (action: BranchAction) => {
    try {
      const snap = await getTransport().studioManageBranch(activeRepoId, action);
      applySnapshot(snap);
      showToast('分支操作已完成');
    } catch (e) {
      showToast(`分支操作失败：${String(e)}`);
    }
  };

  const handleAddRemote = async () => {
    if (!newRemoteName.trim() || !newRemoteUrl.trim()) return;
    try {
      const snap = await getTransport().manageRepoRemote(activeRepoId, {
        op: 'add',
        name: newRemoteName.trim(),
        url: newRemoteUrl.trim(),
      });
      applySnapshot(snap);
      setNewRemoteName('');
      setNewRemoteUrl('');
      showToast('已添加远程仓库');
    } catch (e) {
      showToast(`添加失败：${String(e)}`);
    }
  };

  const handleRemoveRemote = async (name: string) => {
    try {
      const snap = await getTransport().manageRepoRemote(activeRepoId, {
        op: 'remove',
        name,
      });
      applySnapshot(snap);
      showToast(`已移除 Remote：${name}`);
    } catch (e) {
      showToast(`移除失败：${String(e)}`);
    }
  };

  const handleSaveConfig = async () => {
    if (!cfgKey.trim()) return;
    try {
      await getTransport().setRepoGitConfig(activeRepoId, cfgKey.trim(), cfgVal);
      showToast(`已保存 ${cfgKey.trim()}`);
      setCfgVal('');
      await loadSnapshot();
    } catch (e) {
      showToast(`保存失败：${String(e)}`);
    }
  };

  const localBranches = snapshot?.branches.filter((b) => !b.is_remote) ?? [];
  const hasRemote = Boolean(snapshot && snapshot.remotes.length > 0);

  return (
    <div className="flex h-full min-w-0 flex-1 flex-col">
      {/* Studio Tab & Sync Bar */}
      <header
        className="flex shrink-0 items-center justify-between gap-3 px-6 py-3"
        style={{
          backgroundColor: 'var(--surface)',
        }}
      >
        <div className="flex items-center gap-2 min-w-0 overflow-x-auto">
          <Button
            variant="secondary"
            size="sm"
            leftIcon={<ArrowLeft className="h-3.5 w-3.5" />}
            onClick={onReturnWorkbench}
            className="shrink-0"
          >
            返回工作台
          </Button>

          {tabs.map((tab) => {
            const active = tab.localRepoId === activeRepoId;
            return (
              <div
                key={tab.localRepoId}
                className="m3-transition inline-flex shrink-0 items-center gap-1.5 rounded-[10px] px-3 py-1.5 text-[12px]"
                style={{
                  backgroundColor: active ? 'var(--accent-soft)' : 'var(--surface-row)',
                  color: active ? 'var(--primary)' : 'var(--text-muted)',
                }}
              >
                <button
                  type="button"
                  onClick={() => onSelectTab(tab.localRepoId)}
                  className="max-w-[140px] truncate font-medium"
                >
                  {tab.label}
                </button>
                <button
                  type="button"
                  aria-label={`关闭标签 ${tab.label}`}
                  onClick={() => onCloseTab(tab.localRepoId)}
                  className="rounded p-0.5 hover:bg-black/10"
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            );
          })}
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {localBranches.length > 0 && snapshot?.status.head_branch && (
            <select
              aria-label="切换分支"
              value={snapshot.status.head_branch}
              onChange={(e) =>
                handleManageBranch({ action: 'switch', name: e.target.value })
              }
              className="m3-input font-mono-num rounded-[10px] px-3 py-1.5 text-[12px]"
            >
              {localBranches.map((b) => (
                <option key={b.name} value={b.name}>
                  {b.name}
                </option>
              ))}
            </select>
          )}
          <button
            type="button"
            onClick={handleFetch}
            disabled={!hasRemote}
            className="m3-btn-outlined px-3 py-1.5 text-[12px] disabled:opacity-45"
          >
            <Download className="h-3.5 w-3.5" />
            Fetch
          </button>
          <div className="inline-flex overflow-hidden rounded-[10px]" style={{ backgroundColor: 'var(--surface-row)' }}>
            <button
              type="button"
              onClick={handlePull}
              disabled={!hasRemote}
              className="inline-flex items-center gap-1 px-3 py-1.5 text-[12px] font-medium hover:bg-[var(--surface-row-hover)] disabled:opacity-45"
            >
              <ArrowDown className="h-3.5 w-3.5" />
              Pull{snapshot && snapshot.status.behind_count > 0 ? ` (${snapshot.status.behind_count})` : ''}
            </button>
            <select
              aria-label="Pull 策略"
              value={pullStrategy}
              onChange={(e) => setPullStrategy(e.target.value as PullStrategy)}
              className="bg-transparent px-2 text-[12px] outline-none"
              style={{ color: 'var(--text-subtle)' }}
            >
              <option value="merge">Merge</option>
              <option value="rebase">Rebase</option>
              <option value="fast_forward_only">FF</option>
            </select>
          </div>
          <div className="inline-flex items-center overflow-hidden rounded-[10px]" style={{ backgroundColor: 'var(--surface-row)' }}>
            <button
              type="button"
              onClick={handlePush}
              disabled={!hasRemote}
              className="inline-flex items-center gap-1 px-3.5 py-1.5 text-[12px] font-medium disabled:opacity-45"
              style={{ backgroundColor: forceWithLease ? 'var(--status-danger)' : 'var(--primary)', color: 'var(--on-primary)' }}
            >
              <ArrowUp className="h-3.5 w-3.5" />
              {forceWithLease ? 'Force Push' : 'Push'}
              {snapshot && snapshot.status.ahead_count > 0 ? ` (${snapshot.status.ahead_count})` : ''}
            </button>
            <label
              className="inline-flex cursor-pointer items-center gap-1 px-2.5 py-1.5 text-[12px]"
              style={{ color: 'var(--text-subtle)' }}
              title="启用 --force-with-lease 推送"
            >
              <input
                type="checkbox"
                checked={forceWithLease}
                onChange={(e) => setForceWithLease(e.target.checked)}
              />
              Lease
            </label>
          </div>
          <IconButton
            onClick={loadSnapshot}
            title="刷新仓库状态"
            aria-label="刷新仓库状态"
          >
            <RefreshCw className="h-4 w-4" />
          </IconButton>
        </div>
      </header>

      {/* Sub-navigation bar — quiet borderless text tabs */}
      <div
        className="flex shrink-0 items-center justify-between px-6 pb-2"
        style={{
          backgroundColor: 'var(--surface)',
        }}
      >
        <NavTabs
          ariaLabel="仓库工作区子导航"
          activeId={activeSubTab}
          onSelect={(id) => setActiveSubTab(id)}
          items={[
            { id: 'changes', label: `变更与 Diff (${snapshot?.changes.length ?? 0})`, icon: <FileDiff className="h-4 w-4" /> },
            { id: 'history', label: `历史与对比 (${snapshot?.commits.length ?? 0})`, icon: <GitCommitHorizontal className="h-4 w-4" /> },
            { id: 'branches', label: `分支管理 (${localBranches.length})`, icon: <GitBranch className="h-4 w-4" /> },
            { id: 'stash', label: `Stash (${snapshot?.status.stash_count ?? 0})`, icon: <Archive className="h-4 w-4" /> },
            { id: 'prs', label: 'Pull Requests', icon: <GitPullRequest className="h-4 w-4" /> },
            { id: 'remotes', label: `远程地址 (${snapshot?.remotes.length ?? 0})`, icon: <Download className="h-4 w-4" /> },
            { id: 'config', label: '本地配置', icon: <Settings className="h-4 w-4" /> },
          ]}
        />
        {toast && (
          <div className="text-[12px] font-medium" style={{ color: 'var(--primary)' }}>
            {toast}
          </div>
        )}
      </div>

      {/* Operation-in-progress Banner */}
      {snapshot &&
        (snapshot.status.operation_state === 'merging' ||
          snapshot.status.operation_state === 'rebasing' ||
          snapshot.status.operation_state === 'cherry_picking') && (
          <div
            className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b px-4 py-2 text-[12px]"
            style={{
              backgroundColor: 'var(--status-danger-bg)',
              borderColor: 'var(--status-danger)',
              color: 'var(--status-danger)',
            }}
          >
            <div className="flex items-center gap-2 font-medium">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>
                {snapshot.status.operation_state === 'merging'
                  ? '正在进行 Merge'
                  : snapshot.status.operation_state === 'rebasing'
                    ? '正在进行 Rebase'
                    : '正在进行 Cherry-pick'}
                {snapshot.status.conflicted_count > 0
                  ? ` · 仍有 ${snapshot.status.conflicted_count} 个冲突文件待解决`
                  : ' · 冲突已处理，可继续完成操作'}
              </span>
            </div>
            <div className="flex items-center gap-2">
              {snapshot.status.operation_state === 'rebasing' && (
                <button
                  type="button"
                  onClick={() => handleHistoryRewrite({ action: 'rebase_skip' })}
                  className="rounded border px-2 py-0.5 text-[12px] font-medium"
                  style={{ borderColor: 'var(--status-danger)' }}
                >
                  Skip 提交
                </button>
              )}
              <button
                type="button"
                onClick={() =>
                  handleHistoryRewrite({
                    action:
                      snapshot.status.operation_state === 'merging'
                        ? 'merge_abort'
                        : snapshot.status.operation_state === 'rebasing'
                          ? 'rebase_abort'
                          : 'cherry_pick_abort',
                  })
                }
                className="rounded border px-2 py-0.5 text-[12px] font-medium"
                style={{ borderColor: 'var(--status-danger)' }}
              >
                中止操作
              </button>
              <button
                type="button"
                disabled={snapshot.status.conflicted_count > 0}
                onClick={() =>
                  handleHistoryRewrite({
                    action:
                      snapshot.status.operation_state === 'merging'
                        ? 'merge_continue'
                        : snapshot.status.operation_state === 'rebasing'
                          ? 'rebase_continue'
                          : 'cherry_pick_continue',
                  })
                }
                className="m3-btn-primary px-2.5 py-0.5 text-[12px]"
              >
                继续完成
              </button>
            </div>
          </div>
        )}

      {/* Stale Lock Banner */}
      {locks.length > 0 && (
        <div
          className="flex shrink-0 items-center justify-between gap-2 border-b px-4 py-1.5 text-[12px]"
          style={{
            backgroundColor: 'var(--status-dirty-bg)',
            borderColor: 'var(--border-subtle)',
            color: 'var(--status-dirty)',
          }}
        >
          <div className="flex items-center gap-2">
            <Lock className="h-3.5 w-3.5 shrink-0" />
            <span>
              检测到残留锁文件：{locks.map((l) => l.file_name).join(', ')}
            </span>
          </div>
          <button
            type="button"
            onClick={handleClearLocks}
            className="rounded border px-2 py-0.5 text-[12px] font-medium"
            style={{ borderColor: 'currentColor' }}
          >
            清理锁文件
          </button>
        </div>
      )}

      {/* Body */}
      {loading && !snapshot ? (
        <div className="flex flex-1 items-center justify-center text-[13px]" style={{ color: 'var(--ink-muted)' }}>
          正在读取仓库状态...
        </div>
      ) : error ? (
        <div className="flex flex-1 items-center justify-center p-6 text-[13px]" style={{ color: 'var(--status-danger)' }}>
          {error}
        </div>
      ) : snapshot ? (
        <div className="flex flex-1 overflow-hidden">
          {activeSubTab === 'changes' && (
            <>
              <ChangesCommitPanel
                branchName={snapshot.status.head_branch}
                changes={snapshot.changes}
                selectedKey={
                  selectedChange
                    ? `${selectedChange.stagedView ? 's' : 'u'}:${selectedChange.change.path}`
                    : null
                }
                onSelectChange={(change, stagedView) =>
                  setSelectedChange({ change, stagedView })
                }
                onStageFile={async (p) => {
                  const snap = await getTransport().studioStageFiles(activeRepoId, [p]);
                  applySnapshot(snap);
                }}
                onUnstageFile={async (p) => {
                  const snap = await getTransport().studioUnstageFiles(activeRepoId, [p]);
                  applySnapshot(snap);
                }}
                onDiscardFile={handleDiscardFile}
                onStageAll={async () => {
                  const snap = await getTransport().studioStageAll(activeRepoId);
                  applySnapshot(snap);
                }}
                onUnstageAll={async () => {
                  const snap = await getTransport().studioUnstageAll(activeRepoId);
                  applySnapshot(snap);
                }}
                onCommit={handleCommit}
                onUndoLastCommit={handleUndo}
                hasCommits={snapshot.commits.length > 0}
              />
              {selectedChange?.change.kind === 'conflicted' ? (
                <ConflictResolverPanel
                  localRepoId={activeRepoId}
                  filePath={selectedChange.change.path}
                  onResolve={handleResolveConflict}
                />
              ) : (
                <DiffViewerPanel
                  diff={diff}
                  loading={diffLoading}
                  stagedSource={selectedChange?.stagedView ?? false}
                  isUntracked={selectedChange?.change.kind === 'untracked'}
                  defaultViewMode={defaultDiffMode}
                  onApplyPatch={handleApplyPatch}
                />
              )}
            </>
          )}

          {activeSubTab === 'history' && (
            <HistoryComparePanel
              localRepoId={activeRepoId}
              commits={snapshot.commits}
              branches={snapshot.branches}
              onRevertCommit={handleRevert}
              onCherryPick={(oid) =>
                handleHistoryRewrite({ action: 'cherry_pick', commit_oid: oid })
              }
            />
          )}

          {activeSubTab === 'branches' && (
            <BranchesPanel
              branches={snapshot.branches}
              onManageBranch={handleManageBranch}
              onMergeBranch={(target) =>
                handleHistoryRewrite({ action: 'merge', target_ref: target, no_ff: false })
              }
              onRebaseBranch={(upstream) =>
                handleHistoryRewrite({ action: 'rebase', upstream_ref: upstream })
              }
            />
          )}

          {activeSubTab === 'stash' && (
            <StashPanel
              localRepoId={activeRepoId}
              onChanged={loadSnapshot}
              onNotify={showToast}
            />
          )}

          {activeSubTab === 'prs' && (
            <PullRequestsPanel
              localRepoId={activeRepoId}
              hasLinkedRemote={Boolean(snapshot.linked_remote)}
              currentBranch={snapshot.status.head_branch}
              defaultBranch={snapshot.linked_remote?.default_branch ?? 'main'}
              branches={snapshot.branches}
              onCheckedOut={loadSnapshot}
              onNotify={showToast}
            />
          )}

          {activeSubTab === 'remotes' && (
            <div className="flex-1 overflow-y-auto p-5 space-y-5" style={{ backgroundColor: 'var(--bg-canvas)' }}>
              <section className="rounded-2xl border p-5 space-y-3" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
                <h3 className="text-[14px] font-semibold">远程仓库地址（Remotes）</h3>
                {snapshot.remotes.length === 0 ? (
                  <div className="text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                    尚未配置任何 Remote。
                  </div>
                ) : (
                  <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                    {snapshot.remotes.map((r) => (
                      <div key={r.id} className="flex items-center justify-between gap-3 py-2.5 text-[12px]">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="font-mono-num font-semibold">{r.remote_name}</span>
                            <span className="rounded-full px-2 py-0 text-[12px]" style={{ backgroundColor: 'var(--bg-canvas)', color: 'var(--ink-muted)' }}>
                              {r.provider_hint}
                            </span>
                          </div>
                          <div className="font-mono-num truncate text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                            {r.fetch_url}
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() => handleRemoveRemote(r.remote_name)}
                          className="rounded-full p-1.5 hover:bg-[var(--bg-hover)]"
                          style={{ color: 'var(--status-danger)' }}
                          title={`移除 ${r.remote_name}`}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}

                <div className="flex gap-2 pt-3 border-t" style={{ borderColor: 'var(--border-subtle)' }}>
                  <input
                    type="text"
                    value={newRemoteName}
                    onChange={(e) => setNewRemoteName(e.target.value)}
                    placeholder="名称（如 upstream）"
                    className="m3-input font-mono-num w-36 px-3 py-1.5 text-[12px]"
                  />
                  <input
                    type="text"
                    value={newRemoteUrl}
                    onChange={(e) => setNewRemoteUrl(e.target.value)}
                    placeholder="https://github.com/owner/repo.git 或 git@..."
                    className="m3-input font-mono-num flex-1 px-3 py-1.5 text-[12px]"
                  />
                  <button
                    type="button"
                    onClick={handleAddRemote}
                    className="m3-btn-primary px-4 py-1.5 text-[12px]"
                  >
                    <Plus className="h-3.5 w-3.5" />
                    添加
                  </button>
                </div>
              </section>
            </div>
          )}

          {activeSubTab === 'config' && (
            <div className="flex-1 overflow-y-auto p-5 space-y-4" style={{ backgroundColor: 'var(--bg-canvas)' }}>
              <section className="rounded-2xl border p-5 space-y-3" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
                <h3 className="text-[14px] font-semibold">修改本地 Git Config</h3>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={cfgKey}
                    onChange={(e) => setCfgKey(e.target.value)}
                    placeholder="配置键，如 user.email"
                    className="m3-input font-mono-num w-52 px-3 py-1.5 text-[12px]"
                  />
                  <input
                    type="text"
                    value={cfgVal}
                    onChange={(e) => setCfgVal(e.target.value)}
                    placeholder="配置值"
                    className="m3-input font-mono-num flex-1 px-3 py-1.5 text-[12px]"
                  />
                  <button
                    type="button"
                    onClick={handleSaveConfig}
                    className="m3-btn-primary px-4 py-1.5 text-[12px]"
                  >
                    保存
                  </button>
                </div>

                <div className="divide-y pt-2 border-t" style={{ borderColor: 'var(--border-subtle)' }}>
                  {snapshot.config_entries.map((entry, idx) => (
                    <div key={`${entry.key}-${idx}`} className="flex items-center justify-between gap-4 py-1.5 font-mono-num text-[12px]">
                      <span className="font-medium">{entry.key}</span>
                      <span className="truncate" style={{ color: 'var(--ink-muted)' }}>{entry.value}</span>
                    </div>
                  ))}
                </div>
              </section>

              <section className="rounded-2xl border p-5 space-y-3" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
                <div className="flex items-center justify-between gap-2">
                  <h3 className="text-[14px] font-semibold">Submodules（{submodules.length}）</h3>
                  <button
                    type="button"
                    onClick={async () => {
                      try {
                        const msg = await getTransport().studioUpdateSubmodules(activeRepoId);
                        showToast(msg);
                        setSubmodules(await getTransport().studioListSubmodules(activeRepoId));
                      } catch (e) {
                        showToast(`Submodule 更新失败：${String(e)}`);
                      }
                    }}
                    className="m3-btn-outlined px-3 py-1 text-[12px]"
                  >
                    更新 Submodule
                  </button>
                </div>
                {submodules.length === 0 ? (
                  <div className="text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                    当前仓库未配置 Submodule。
                  </div>
                ) : (
                  <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                    {submodules.map((sm) => (
                      <div key={sm.path} className="flex items-center justify-between gap-3 py-1.5 text-[12px]">
                        <div className="min-w-0">
                          <div className="font-mono-num font-medium truncate">{sm.path}</div>
                          {sm.url && (
                            <div className="font-mono-num text-[12px] truncate" style={{ color: 'var(--ink-muted)' }}>
                              {sm.url}
                            </div>
                          )}
                        </div>
                        <span className="rounded-full px-2 py-0.5 text-[12px]" style={{ backgroundColor: 'var(--bg-canvas)', color: 'var(--ink-secondary)' }}>
                          {sm.status}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              <section className="rounded-2xl border p-5 space-y-3" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
                <div className="flex items-center justify-between gap-2">
                  <h3 className="text-[14px] font-semibold">Git LFS</h3>
                  <button
                    type="button"
                    disabled={!lfsStatus?.installed || !lfsStatus?.configured}
                    onClick={async () => {
                      try {
                        const msg = await getTransport().studioLfsPull(activeRepoId);
                        showToast(msg);
                      } catch (e) {
                        showToast(`LFS Pull 失败：${String(e)}`);
                      }
                    }}
                    className="m3-btn-outlined px-3 py-1 text-[12px] disabled:opacity-45"
                  >
                    LFS Pull
                  </button>
                </div>
                {lfsStatus ? (
                  <div className="space-y-1 text-[12px]" style={{ color: 'var(--ink-secondary)' }}>
                    <div>状态：{lfsStatus.installed ? `已安装 (${lfsStatus.version ?? 'ok'})` : '未安装 git-lfs'}</div>
                    <div>仓库追踪：{lfsStatus.configured ? `${lfsStatus.tracked_patterns.join(', ')}（${lfsStatus.pointer_file_count} 个对象）` : '未启用 LFS'}</div>
                  </div>
                ) : (
                  <div className="text-[12px]" style={{ color: 'var(--ink-muted)' }}>正在检测 Git LFS...</div>
                )}
              </section>
            </div>
          )}
        </div>
      ) : null}
    </div>
  );
}
