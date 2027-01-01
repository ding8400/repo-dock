import { useEffect, useMemo, useRef, useState } from 'react';
import {
  FolderGit2,
  FolderPlus,
  FolderSearch,
  RefreshCw,
  Search,
  Settings,
  Sparkles,
  SunMoon,
  Users,
  X,
} from 'lucide-react';
import type { UnifiedRepositoryEntry, WorkspaceId } from '../../types/models';

interface CommandPaletteModalProps {
  open: boolean;
  entries: UnifiedRepositoryEntry[];
  shortcutPrefix?: '⌘' | 'Ctrl+';
  onClose: () => void;
  onOpenRepo: (localRepoId: string) => void;
  onNavigateWorkspace: (ws: WorkspaceId) => void;
  onOpenScanModal: () => void;
  onOpenCreateModal: () => void;
  onSyncAllAccounts: () => void;
  onCycleTheme: () => void;
  onCheckUpdate?: () => void;
}

interface PaletteAction {
  id: string;
  label: string;
  hint: string;
  icon: typeof Search;
  run: () => void;
}

export function CommandPaletteModal({
  open,
  entries,
  shortcutPrefix = '⌘',
  onClose,
  onOpenRepo,
  onNavigateWorkspace,
  onOpenScanModal,
  onOpenCreateModal,
  onSyncAllAccounts,
  onCycleTheme,
  onCheckUpdate,
}: CommandPaletteModalProps) {
  const [query, setQuery] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setQuery('');
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  const actions: PaletteAction[] = useMemo(
    () => [
      {
        id: 'act-settings',
        label: '打开系统设置',
        hint: `${shortcutPrefix},`,
        icon: Settings,
        run: () => {
          onNavigateWorkspace('settings');
          onClose();
        },
      },
      {
        id: 'act-users',
        label: '打开用户与身份管理',
        hint: '账号 / Git 身份',
        icon: Users,
        run: () => {
          onNavigateWorkspace('users');
          onClose();
        },
      },
      {
        id: 'act-scan',
        label: '扫描导入本地目录',
        hint: '发现仓库',
        icon: FolderSearch,
        run: () => {
          onOpenScanModal();
          onClose();
        },
      },
      {
        id: 'act-create',
        label: '新建本地 Git 仓库',
        hint: '支持批量',
        icon: FolderPlus,
        run: () => {
          onOpenCreateModal();
          onClose();
        },
      },
      {
        id: 'act-sync',
        label: '同步全部 GitHub 账号',
        hint: '远程刷新',
        icon: RefreshCw,
        run: () => {
          onSyncAllAccounts();
          onClose();
        },
      },
      {
        id: 'act-theme',
        label: '切换外观主题（亮 / 暗 / 系统）',
        hint: 'Theme',
        icon: SunMoon,
        run: () => {
          onCycleTheme();
          onClose();
        },
      },
      ...(onCheckUpdate
        ? [
            {
              id: 'act-update',
              label: '检查软件更新',
              hint: 'Release',
              icon: Sparkles,
              run: () => {
                onCheckUpdate();
                onClose();
              },
            },
          ]
        : []),
    ],
    [onCheckUpdate, onClose, onCycleTheme, onNavigateWorkspace, onOpenCreateModal, onOpenScanModal, onSyncAllAccounts, shortcutPrefix]
  );

  const q = query.trim().toLowerCase();
  const filteredActions = useMemo(
    () =>
      q
        ? actions.filter(
            (a) =>
              a.label.toLowerCase().includes(q) ||
              a.hint.toLowerCase().includes(q)
          )
        : actions,
    [actions, q]
  );

  const filteredRepos = useMemo(() => {
    const locals = entries.filter((e) => e.local);
    if (!q) return locals.slice(0, 6);
    return locals
      .filter(
        (e) =>
          e.display_name.toLowerCase().includes(q) ||
          e.primary_path_or_url.toLowerCase().includes(q)
      )
      .slice(0, 8);
  }, [entries, q]);

  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="全局命令面板"
      onClick={onClose}
      className="m3-dialog-scrim fixed inset-0 z-50 flex items-start justify-center px-4 pt-20"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="m3-dialog-panel flex w-full max-w-xl flex-col overflow-hidden"
      >
        <div className="flex items-center gap-2.5 px-5 py-3.5" style={{ borderBottom: '1px solid var(--border)' }}>
          <Search className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />
          <input
            ref={inputRef}
            type="text"
            aria-label="命令面板搜索"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索本地仓库、设置项或快速命令..."
            className="w-full bg-transparent text-[14px] outline-none"
            style={{ color: 'var(--text-primary)' }}
          />
          <button
            type="button"
            aria-label="关闭命令面板"
            onClick={onClose}
            className="m3-btn-ghost h-7 w-7"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="max-h-[420px] overflow-y-auto p-2.5 space-y-3">
          {filteredActions.length > 0 && (
            <div>
              <div
                className="px-3 py-1 text-[12px] font-medium"
                style={{ color: 'var(--text-subtle)' }}
              >
                快捷操作
              </div>
              <div className="space-y-0.5">
                {filteredActions.map((act) => {
                  const Icon = act.icon;
                  return (
                    <button
                      key={act.id}
                      type="button"
                      onClick={act.run}
                      className="m3-transition flex w-full items-center justify-between rounded-[10px] px-3 py-2 text-left text-[13px] hover:bg-[var(--surface-row)]"
                    >
                      <span className="flex items-center gap-2.5 font-medium">
                        <Icon className="h-4 w-4" style={{ color: 'var(--primary)' }} />
                        <span>{act.label}</span>
                      </span>
                      <span
                        className="font-mono-num text-[12px]"
                        style={{ color: 'var(--text-subtle)' }}
                      >
                        {act.hint}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {filteredRepos.length > 0 && (
            <div>
              <div
                className="px-3 py-1 text-[12px] font-medium"
                style={{ color: 'var(--text-subtle)' }}
              >
                快速打开仓库
              </div>
              <div className="space-y-0.5">
                {filteredRepos.map((repo) => (
                  <button
                    key={repo.entry_key}
                    type="button"
                    onClick={() => {
                      if (repo.local) onOpenRepo(repo.local.id);
                      onClose();
                    }}
                    className="m3-transition flex w-full items-center justify-between gap-3 rounded-[10px] px-3 py-2 text-left text-[13px] hover:bg-[var(--surface-row)]"
                  >
                    <span className="flex min-w-0 items-center gap-2.5">
                      <FolderGit2 className="h-4 w-4 shrink-0" style={{ color: 'var(--text-subtle)' }} />
                      <span className="truncate font-medium">{repo.display_name}</span>
                    </span>
                    <span
                      className="font-mono-num max-w-[220px] truncate text-[12px]"
                      style={{ color: 'var(--text-subtle)' }}
                    >
                      {repo.primary_path_or_url}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {filteredActions.length === 0 && filteredRepos.length === 0 && (
            <div className="py-8 text-center text-[13px]" style={{ color: 'var(--text-subtle)' }}>
              没有匹配的仓库或命令
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
