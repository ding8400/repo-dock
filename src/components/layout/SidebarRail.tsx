import {
  AlertTriangle,
  Archive,
  Bookmark,
  Clock,
  Cloud,
  FolderGit2,
  FolderKanban,
  GitBranch,
  HardDrive,
  Layers,
  ListTodo,
  Plus,
  RefreshCw,
  Settings,
  Sparkles,
  Star,
  Tag as TagIcon,
  Trash2,
  UserCircle2,
  Users,
} from 'lucide-react';
import clsx from 'clsx';
import type {
  Account,
  BuiltInSmartView,
  Collection,
  SidebarCounts,
  Tag,
  WorkspaceId,
} from '../../types/models';

export interface ActiveSelectionFilter {
  type: 'view' | 'collection' | 'tag';
  id: string;
}

interface SidebarRailProps {
  counts: SidebarCounts;
  collections: Collection[];
  tags: Tag[];
  activeFilter: ActiveSelectionFilter;
  onSelectFilter: (filter: ActiveSelectionFilter) => void;
  onNewCollection: (kind: 'static' | 'smart') => void;
  onDeleteCollection: (id: string) => void;
  onCreateTag: () => void;
  onOpenTasks: () => void;
  runningJobCount: number;
  workspace: WorkspaceId;
  onSelectWorkspace: (ws: WorkspaceId) => void;
  collapsed: boolean;
  accounts: Account[];
  onOpenAccounts: () => void;
}

const BUILTIN_VIEWS: {
  id: BuiltInSmartView;
  label: string;
  countKey: keyof SidebarCounts;
  icon: typeof Layers;
  tone?: 'warn' | 'danger';
}[] = [
  { id: 'all', label: '全部统一仓库', countKey: 'all', icon: Layers },
  { id: 'local_all', label: '本地仓库', countKey: 'local_all', icon: HardDrive },
  { id: 'remote_uncloned', label: '远程未克隆', countKey: 'remote_uncloned', icon: Cloud },
  { id: 'local_unpublished', label: '本地未发布', countKey: 'local_unpublished', icon: FolderGit2 },
  { id: 'dirty_worktree', label: '有未提交变更', countKey: 'dirty_worktree', icon: GitBranch, tone: 'warn' },
  { id: 'needs_sync', label: '需推送或拉取', countKey: 'needs_sync', icon: RefreshCw },
  { id: 'missing_path', label: '路径失效', countKey: 'missing_path', icon: AlertTriangle, tone: 'danger' },
  { id: 'favorites', label: '已置顶收藏', countKey: 'favorites', icon: Star },
  { id: 'archived', label: '已归档仓库', countKey: 'archived', icon: Archive },
];

export function SidebarRail({
  counts,
  collections,
  tags,
  activeFilter,
  onSelectFilter,
  onNewCollection,
  onDeleteCollection,
  onCreateTag,
  onOpenTasks,
  runningJobCount,
  workspace,
  onSelectWorkspace,
  collapsed,
  accounts,
  onOpenAccounts,
}: SidebarRailProps) {
  const staticLists = collections.filter((c) => c.kind === 'static');
  const smartLists = collections.filter((c) => c.kind === 'smart');

  const workspaceLinks: { id: WorkspaceId; label: string; icon: typeof FolderKanban }[] = [
    { id: 'workbench', label: '仓库工作台', icon: FolderKanban },
    { id: 'users', label: '用户与身份', icon: Users },
    { id: 'settings', label: '系统设置', icon: Settings },
  ];

  if (collapsed) {
    return (
      <aside
        aria-label="折叠导航栏"
        className="m3-transition flex h-full w-[64px] shrink-0 flex-col items-center justify-between py-3 select-none"
        style={{ backgroundColor: 'transparent' }}
      >
        <div className="flex w-full flex-col items-center gap-2 overflow-y-auto px-2">
          {workspaceLinks.map((ws) => {
            const Icon = ws.icon;
            const active = workspace === ws.id;
            return (
              <button
                key={ws.id}
                type="button"
                title={ws.label}
                aria-label={ws.label}
                onClick={() => onSelectWorkspace(ws.id)}
                className="m3-transition flex h-10 w-10 items-center justify-center rounded-[10px] hover:bg-[var(--surface-row)]"
                style={{
                  backgroundColor: active ? 'var(--accent-soft)' : undefined,
                  color: active ? 'var(--primary)' : 'var(--text-muted)',
                }}
              >
                <Icon className="h-[18px] w-[18px]" />
              </button>
            );
          })}

          <div className="my-3" aria-hidden="true" />

          {BUILTIN_VIEWS.slice(0, 7).map((view) => {
            const Icon = view.icon;
            const isActive =
              workspace === 'workbench' &&
              activeFilter.type === 'view' &&
              activeFilter.id === view.id;
            const count = counts[view.countKey];
            return (
              <button
                key={view.id}
                type="button"
                title={`${view.label} (${count})`}
                aria-label={view.label}
                onClick={() => onSelectFilter({ type: 'view', id: view.id })}
                className="m3-transition relative flex h-10 w-10 items-center justify-center rounded-[10px] hover:bg-[var(--surface-row)]"
                style={{
                  backgroundColor: isActive ? 'var(--accent-soft)' : undefined,
                  color: isActive ? 'var(--primary)' : 'var(--text-muted)',
                }}
              >
                <Icon className="h-4 w-4" />
                {view.tone && count > 0 && (
                  <span
                    className="absolute right-2 top-2 h-1.5 w-1.5 rounded-full"
                    style={{
                      backgroundColor:
                        view.tone === 'danger' ? 'var(--danger)' : 'var(--warning)',
                    }}
                  />
                )}
              </button>
            );
          })}
        </div>

        <div className="flex flex-col items-center gap-2 px-2 pt-3">
          <button
            type="button"
            title="GitHub 账号管理"
            aria-label="GitHub 账号管理"
            onClick={onOpenAccounts}
            className="m3-transition flex h-10 w-10 items-center justify-center rounded-[10px] hover:bg-[var(--surface-row)]"
            style={{ color: 'var(--primary)' }}
          >
            <UserCircle2 className="h-[18px] w-[18px]" />
          </button>
          <button
            type="button"
            title="批量任务中心"
            aria-label="批量任务中心"
            onClick={onOpenTasks}
            className={`m3-transition relative flex h-10 w-10 items-center justify-center rounded-[10px] ${
              runningJobCount > 0 ? 'm3-energy-bar' : 'hover:bg-[var(--surface-row)]'
            }`}
            style={runningJobCount > 0 ? undefined : { color: 'var(--primary)' }}
          >
            <ListTodo className="h-[18px] w-[18px]" />
          </button>
        </div>
      </aside>
    );
  }

  return (
    <aside
      aria-label="主导航栏"
      className="m3-transition flex h-full w-[244px] shrink-0 flex-col select-none"
      style={{ backgroundColor: 'transparent' }}
    >
      <nav className="flex-1 overflow-y-auto px-3.5 py-2 space-y-6">
        {/* Built-in Smart Views */}
        <div>
          <div
            className="mb-2 px-3 text-[12px] font-medium"
            style={{ color: 'var(--text-subtle)' }}
          >
            智能视图
          </div>
          <ul className="space-y-0.5">
            {BUILTIN_VIEWS.map((view) => {
              const Icon = view.icon;
              const isActive =
                workspace === 'workbench' &&
                activeFilter.type === 'view' &&
                activeFilter.id === view.id;
              const count = counts[view.countKey];
              return (
                <li key={view.id}>
                  <button
                    type="button"
                    onClick={() => onSelectFilter({ type: 'view', id: view.id })}
                    className={clsx(
                      'm3-transition flex w-full items-center justify-between rounded-[10px] px-3 py-2 text-[14px]',
                      isActive ? 'font-medium' : 'hover:bg-[var(--surface-row)]'
                    )}
                    style={{
                      backgroundColor: isActive ? 'var(--accent-soft)' : undefined,
                      color: isActive ? 'var(--primary)' : 'var(--text-primary)',
                    }}
                  >
                    <span className="flex items-center gap-2.5 truncate">
                      <Icon
                        className="h-4 w-4 shrink-0"
                        style={{
                          color:
                            view.tone === 'danger' && count > 0
                              ? 'var(--danger)'
                              : view.tone === 'warn' && count > 0
                                ? 'var(--warning)'
                                : isActive
                                  ? 'var(--primary)'
                                  : 'var(--text-subtle)',
                        }}
                      />
                      <span className="truncate">{view.label}</span>
                    </span>
                    <span
                      className="ml-2 text-[12px]"
                      style={{
                        color:
                          view.tone === 'danger' && count > 0
                            ? 'var(--danger)'
                            : view.tone === 'warn' && count > 0
                              ? 'var(--warning)'
                              : isActive
                                ? 'var(--primary)'
                                : 'var(--text-subtle)',
                      }}
                    >
                      {count}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </div>

        {/* Custom Smart Lists */}
        <div>
          <div className="mb-2 flex items-center justify-between px-3">
            <span
              className="text-[12px] font-medium"
              style={{ color: 'var(--text-subtle)' }}
            >
              智能列表
            </span>
            <button
              type="button"
              aria-label="新建智能列表"
              onClick={() => onNewCollection('smart')}
              className="m3-btn-ghost h-6 w-6"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>
          {smartLists.length === 0 ? (
            <div className="px-3 py-1 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
              点击 + 定义规则聚合
            </div>
          ) : (
            <ul className="space-y-0.5">
              {smartLists.map((col) => {
                const isActive =
                  workspace === 'workbench' &&
                  activeFilter.type === 'collection' &&
                  activeFilter.id === col.id;
                return (
                  <li key={col.id} className="group flex items-center">
                    <button
                      type="button"
                      onClick={() => onSelectFilter({ type: 'collection', id: col.id })}
                      className="m3-transition flex flex-1 items-center gap-2.5 rounded-[10px] px-3 py-2 text-[14px] truncate hover:bg-[var(--surface-row)]"
                      style={{
                        backgroundColor: isActive ? 'var(--accent-soft)' : undefined,
                        color: isActive ? 'var(--primary)' : 'var(--text-primary)',
                      }}
                    >
                      {col.icon === 'clock' ? (
                        <Clock className="h-4 w-4 shrink-0" />
                      ) : (
                        <Sparkles className="h-4 w-4 shrink-0" />
                      )}
                      <span className="truncate">{col.name}</span>
                    </button>
                    <button
                      type="button"
                      aria-label={`删除列表 ${col.name}`}
                      onClick={() => onDeleteCollection(col.id)}
                      className="hidden rounded-[6px] p-1 group-hover:block hover:bg-[var(--surface-row-hover)]"
                      style={{ color: 'var(--text-subtle)' }}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        {/* Custom Static Lists */}
        <div>
          <div className="mb-2 flex items-center justify-between px-3">
            <span
              className="text-[12px] font-medium"
              style={{ color: 'var(--text-subtle)' }}
            >
              自定义列表
            </span>
            <button
              type="button"
              aria-label="新建自定义列表"
              onClick={() => onNewCollection('static')}
              className="m3-btn-ghost h-6 w-6"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>
          {staticLists.length === 0 ? (
            <div className="px-3 py-1 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
              支持多仓库跨列表归类
            </div>
          ) : (
            <ul className="space-y-0.5">
              {staticLists.map((col) => {
                const isActive =
                  workspace === 'workbench' &&
                  activeFilter.type === 'collection' &&
                  activeFilter.id === col.id;
                return (
                  <li key={col.id} className="group flex items-center">
                    <button
                      type="button"
                      onClick={() => onSelectFilter({ type: 'collection', id: col.id })}
                      className="m3-transition flex flex-1 items-center justify-between rounded-[10px] px-3 py-2 text-[14px] truncate hover:bg-[var(--surface-row)]"
                      style={{
                        backgroundColor: isActive ? 'var(--accent-soft)' : undefined,
                        color: isActive ? 'var(--primary)' : 'var(--text-primary)',
                      }}
                    >
                      <span className="flex items-center gap-2.5 truncate">
                        <Bookmark className="h-4 w-4 shrink-0" />
                        <span className="truncate">{col.name}</span>
                      </span>
                      <span
                        className="ml-1 text-[12px]"
                        style={{ color: isActive ? 'var(--primary)' : 'var(--text-subtle)' }}
                      >
                        {col.item_count}
                      </span>
                    </button>
                    <button
                      type="button"
                      aria-label={`删除列表 ${col.name}`}
                      onClick={() => onDeleteCollection(col.id)}
                      className="hidden rounded-[6px] p-1 group-hover:block hover:bg-[var(--surface-row-hover)]"
                      style={{ color: 'var(--text-subtle)' }}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        {/* Tags */}
        <div>
          <div className="mb-2 flex items-center justify-between px-3">
            <span
              className="text-[12px] font-medium"
              style={{ color: 'var(--text-subtle)' }}
            >
              标签
            </span>
            <button
              type="button"
              aria-label="新建标签"
              onClick={onCreateTag}
              className="m3-btn-ghost h-6 w-6"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>
          {tags.length === 0 ? (
            <div className="px-3 py-1 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
              暂无标签
            </div>
          ) : (
            <div className="flex flex-wrap gap-2 px-3 pt-0.5">
              {tags.map((tag) => {
                const isActive =
                  workspace === 'workbench' &&
                  activeFilter.type === 'tag' &&
                  activeFilter.id === tag.id;
                return (
                  <button
                    key={tag.id}
                    type="button"
                    onClick={() => onSelectFilter({ type: 'tag', id: tag.id })}
                    className="m3-transition inline-flex items-center gap-1.5 rounded-[8px] px-2.5 py-1 text-[12px]"
                    style={{
                      backgroundColor: isActive ? 'var(--accent-soft)' : 'var(--surface-row)',
                      color: isActive ? 'var(--primary)' : 'var(--text-primary)',
                    }}
                  >
                    <TagIcon className="h-3 w-3" style={{ color: tag.color }} />
                    <span>{tag.name}</span>
                    <span style={{ color: 'var(--text-subtle)' }}>{tag.repo_count}</span>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </nav>

      {/* Bottom quick account & task center actions */}
      <div className="px-3.5 pb-2 pt-3 space-y-2">
        <button
          type="button"
          onClick={onOpenAccounts}
          className="studio-row flex w-full items-center justify-between rounded-[10px] px-3 py-2.5 text-[14px] font-medium"
        >
          <span className="flex items-center gap-2.5 truncate">
            <UserCircle2 className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />
            <span className="truncate">
              {accounts.length > 0
                ? `${accounts[0].login}${accounts.length > 1 ? ` +${accounts.length - 1}` : ''}`
                : 'GitHub 账号管理'}
            </span>
          </span>
          <span className="text-[12px]" style={{ color: 'var(--text-subtle)' }}>
            {accounts.length > 0 ? '已连接' : '登录'}
          </span>
        </button>

        <button
          type="button"
          onClick={onOpenTasks}
          className="studio-row flex w-full items-center justify-between rounded-[10px] px-3 py-2.5 text-[14px] font-medium"
        >
          <span className="flex items-center gap-2.5">
            <ListTodo className="h-4 w-4" style={{ color: 'var(--primary)' }} />
            <span>批量任务中心</span>
          </span>
          {runningJobCount > 0 && (
            <span className="m3-energy-bar rounded-full px-2 py-0.5 text-[12px] font-semibold">
              {runningJobCount}
            </span>
          )}
        </button>
      </div>
    </aside>
  );
}
