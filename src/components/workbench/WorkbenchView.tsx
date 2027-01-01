import { useEffect, useMemo, useRef, useState } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import {
  ArrowDownUp,
  CheckSquare,
  Cloud,
  Download,
  ExternalLink,
  FolderPlus,
  FolderSearch,
  LayoutGrid,
  List as ListIcon,
  LocateFixed,
  MoreHorizontal,
  PanelRight,
  RefreshCw,
  Trash2,
  Unlink,
  UploadCloud,
} from 'lucide-react';
import type {
  BatchOperationKind,
  Collection,
  RemoteRepository,
  RepoSortField,
  SortDirection,
  Tag,
  UnifiedRepositoryEntry,
  WorkbenchLayoutMode,
} from '../../types/models';
import { useListSelection } from '../../hooks/useListSelection';
import {
  Badge,
  Button,
  Checkbox,
  EmptyState,
  IconButton,
  SearchInput,
} from '../ui';
import { BranchChip, FavoriteStar, RepoBadges } from './RepoBadges';
import { FloatingBatchBar } from './FloatingBatchBar';
import { RepoPreviewPane } from './RepoPreviewPane';

interface WorkbenchViewProps {
  title: string;
  entries: UnifiedRepositoryEntry[];
  loading: boolean;
  collections: Collection[];
  tags: Tag[];
  search: string;
  onSearchChange: (val: string) => void;
  sortBy: RepoSortField;
  sortDir: SortDirection;
  onSortChange: (field: RepoSortField, dir: SortDirection) => void;
  selectedKeys: Set<string>;
  onSelectedKeysChange: (next: Set<string>) => void;
  onOpenStudio: (localRepoId: string) => void;
  onToggleFavorite: (localRepoId: string, next: boolean) => void;
  onRefreshAll: () => void;
  onOpenScanModal: () => void;
  onOpenCreateModal: () => void;
  onOpenCreateRemoteModal: () => void;
  hasAccount: boolean;
  onRequestRelocate: (localRepoId: string, currentPath: string) => void;
  onRequestRemoval: (entry: UnifiedRepositoryEntry) => void;
  onRunBatch: (operation: BatchOperationKind, targetIds: string[], needsPreflight: boolean) => void;
  onRequestBatchMove: (targetIds: string[]) => void;
  onRequestCloneRemote: (remoteIds: string[], label: string) => void;
  onRequestPublishLocal: (entry: UnifiedRepositoryEntry) => void;
  onRequestBatchPublish: (localIds: string[]) => void;
  onInspectRemote: (remote: RemoteRepository) => void;
  onSyncRenamedUrl: (localRepoId: string) => void;
  activeCollectionId: string | null;
  defaultLayoutMode?: WorkbenchLayoutMode;
  showPreviewPane?: boolean;
  onTogglePreviewPane?: () => void;
}

export function WorkbenchView({
  title,
  entries,
  loading,
  collections,
  tags,
  search,
  onSearchChange,
  sortBy,
  sortDir,
  onSortChange,
  selectedKeys,
  onSelectedKeysChange,
  onOpenStudio,
  onToggleFavorite,
  onRefreshAll,
  onOpenScanModal,
  onOpenCreateModal,
  onOpenCreateRemoteModal,
  hasAccount,
  onRequestRelocate,
  onRequestRemoval,
  onRunBatch,
  onRequestBatchMove,
  onRequestCloneRemote,
  onRequestPublishLocal,
  onRequestBatchPublish,
  onInspectRemote,
  onSyncRenamedUrl,
  activeCollectionId,
  defaultLayoutMode = 'table',
  showPreviewPane = false,
  onTogglePreviewPane,
}: WorkbenchViewProps) {
  const [layoutMode, setLayoutMode] = useState<'table' | 'cards'>(defaultLayoutMode);
  const [menuOpenKey, setMenuOpenKey] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setLayoutMode(defaultLayoutMode);
  }, [defaultLayoutMode]);

  // Close row context menu when clicking outside
  useEffect(() => {
    if (!menuOpenKey) return;
    const onDocClick = () => setMenuOpenKey(null);
    window.addEventListener('click', onDocClick);
    return () => window.removeEventListener('click', onDocClick);
  }, [menuOpenKey]);

  const entryKeys = useMemo(() => entries.map((e) => e.entry_key), [entries]);

  const selection = useListSelection({
    keys: entryKeys,
    selectedKeys,
    onSelectedKeysChange,
    onActivateKey: (key) => {
      const target = entries.find((e) => e.entry_key === key);
      if (target?.local && target.local.health_state !== 'path_missing') {
        onOpenStudio(target.local.id);
      }
    },
  });

  const previewEntry = useMemo(() => {
    if (selectedKeys.size !== 1) return null;
    const onlyKey = Array.from(selectedKeys)[0];
    return entries.find((e) => e.entry_key === onlyKey) ?? null;
  }, [entries, selectedKeys]);

  const rowVirtualizer = useVirtualizer({
    count: entries.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => (layoutMode === 'table' ? 74 : 124),
    overscan: 8,
    initialRect: { width: 1200, height: 800 },
  });

  const selectedLocalIds = useMemo(() => {
    const ids: string[] = [];
    for (const entry of entries) {
      if (selectedKeys.has(entry.entry_key) && entry.local) {
        ids.push(entry.local.id);
      }
    }
    return ids;
  }, [entries, selectedKeys]);

  const selectedRemoteIds = useMemo(() => {
    const ids: string[] = [];
    for (const entry of entries) {
      if (selectedKeys.has(entry.entry_key) && entry.remote) {
        ids.push(entry.remote.id);
      }
    }
    return ids;
  }, [entries, selectedKeys]);

  const formatTime = (iso: string | null | undefined) => {
    if (!iso) return '—';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '—';
    const diffMs = Date.now() - d.getTime();
    const diffMin = Math.floor(diffMs / 60000);
    if (diffMin < 1) return '刚刚';
    if (diffMin < 60) return `${diffMin} 分钟前`;
    const diffHr = Math.floor(diffMin / 60);
    if (diffHr < 24) return `${diffHr} 小时前`;
    const diffDay = Math.floor(diffHr / 24);
    if (diffDay < 30) return `${diffDay} 天前`;
    return d.toLocaleDateString('zh-CN');
  };

  return (
    <div className="flex h-full min-w-0 flex-1 flex-col">
      {/* Top toolbar */}
      <header
        className="flex shrink-0 items-center justify-between gap-4 px-7 pt-6 pb-3"
        style={{ backgroundColor: 'var(--surface)' }}
      >
        <div className="flex min-w-0 items-center gap-3">
          <h1 className="rd-title truncate">{title}</h1>
          <Badge>{entries.length}</Badge>
          {selection.selectedCount > 0 && (
            <Badge tone="accent">已选 {selection.selectedCount}</Badge>
          )}
        </div>

        <div className="flex items-center gap-2.5">
          <Button
            variant="secondary"
            onClick={onOpenScanModal}
            leftIcon={<FolderSearch className="h-4 w-4" style={{ color: 'var(--primary)' }} />}
          >
            扫描导入
          </Button>
          {hasAccount && (
            <Button
              variant="secondary"
              onClick={onOpenCreateRemoteModal}
              leftIcon={<Cloud className="h-4 w-4" style={{ color: 'var(--primary)' }} />}
            >
              新建远程
            </Button>
          )}
          <Button
            variant="primary"
            onClick={onOpenCreateModal}
            leftIcon={<FolderPlus className="h-4 w-4" />}
          >
            新建仓库
          </Button>
          <IconButton onClick={onRefreshAll} title="批量刷新本地仓库状态" aria-label="刷新状态">
            <RefreshCw className="h-4 w-4" />
          </IconButton>
        </div>
      </header>

      {/* Filter & search bar */}
      <div
        className="flex shrink-0 flex-wrap items-center justify-between gap-3 px-7 pb-4"
        style={{ backgroundColor: 'var(--surface)' }}
      >
        <SearchInput
          value={search}
          onChange={onSearchChange}
          placeholder="搜索仓库名、路径、分组、描述或标签..."
          className="max-w-md flex-1 min-w-[220px]"
        />

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            aria-pressed={selection.multiSelectMode}
            onClick={selection.toggleMultiSelectMode}
            title="开启后点击任意行即可累加多选，也可配合 Ctrl/Cmd 或 Shift 选择"
            className="rd-btn rd-btn-sm"
            style={{
              backgroundColor: selection.multiSelectMode
                ? 'var(--accent-soft)'
                : 'var(--surface-row)',
              color: selection.multiSelectMode
                ? 'var(--primary)'
                : 'var(--text-muted)',
            }}
          >
            <CheckSquare className="h-3.5 w-3.5" />
            <span>{selection.multiSelectMode ? '退出多选' : '多选'}</span>
          </button>

          <div
            className="flex items-center gap-1.5 rounded-[10px] px-3 py-1.5 text-[12px]"
            style={{ backgroundColor: 'var(--surface-row)' }}
          >
            <ArrowDownUp className="h-3.5 w-3.5" style={{ color: 'var(--text-subtle)' }} />
            <select
              aria-label="排序字段"
              value={sortBy}
              onChange={(e) => onSortChange(e.target.value as RepoSortField, sortDir)}
              className="bg-transparent text-[12px] outline-none cursor-pointer"
              style={{ color: 'var(--text-primary)' }}
            >
              <option value="last_activity">最近活跃</option>
              <option value="name">仓库名称</option>
              <option value="dirty_count">变更数量</option>
              <option value="ahead_count">未推送提交</option>
              <option value="behind_count">待拉取提交</option>
              <option value="path">路径顺序</option>
            </select>
            <button
              type="button"
              onClick={() => onSortChange(sortBy, sortDir === 'asc' ? 'desc' : 'asc')}
              className="ml-1 rounded-[6px] px-1.5 py-0.5 text-[12px] hover:bg-[var(--surface-row-hover)]"
              style={{ color: 'var(--text-subtle)' }}
            >
              {sortDir === 'asc' ? '升序' : '降序'}
            </button>
          </div>

          <div
            className="flex overflow-hidden rounded-[10px] p-0.5"
            style={{ backgroundColor: 'var(--surface-row)' }}
          >
            <button
              type="button"
              aria-label="表格视图"
              onClick={() => setLayoutMode('table')}
              className="m3-transition rounded-[8px] p-1.5 px-2.5"
              style={{
                backgroundColor: layoutMode === 'table' ? 'var(--surface)' : 'transparent',
                color: layoutMode === 'table' ? 'var(--primary)' : 'var(--text-subtle)',
                boxShadow: layoutMode === 'table' ? 'var(--shadow-pill)' : 'none',
              }}
            >
              <ListIcon className="h-4 w-4" />
            </button>
            <button
              type="button"
              aria-label="列表卡片视图"
              onClick={() => setLayoutMode('cards')}
              className="m3-transition rounded-[8px] p-1.5 px-2.5"
              style={{
                backgroundColor: layoutMode === 'cards' ? 'var(--surface)' : 'transparent',
                color: layoutMode === 'cards' ? 'var(--primary)' : 'var(--text-subtle)',
                boxShadow: layoutMode === 'cards' ? 'var(--shadow-pill)' : 'none',
              }}
            >
              <LayoutGrid className="h-4 w-4" />
            </button>
          </div>

          {onTogglePreviewPane && (
            <button
              type="button"
              aria-label="详情窗格"
              title="切换右侧详情预览窗格"
              onClick={onTogglePreviewPane}
              className="rd-btn rd-btn-sm"
              style={{
                backgroundColor: showPreviewPane ? 'var(--accent-soft)' : 'var(--surface-row)',
                color: showPreviewPane ? 'var(--primary)' : 'var(--text-muted)',
              }}
            >
              <PanelRight className="h-4 w-4" />
              <span className="hidden sm:inline">详情</span>
            </button>
          )}
        </div>
      </div>

      {/* Content + Optional Preview Pane */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
          {/* Table header (table mode) */}
          {layoutMode === 'table' && entries.length > 0 && (
            <div
              className="grid shrink-0 grid-cols-[40px_minmax(220px,1.5fr)_150px_minmax(180px,1fr)_100px_116px] items-center gap-4 px-8 py-2 text-[12px] font-medium select-none"
              style={{
                backgroundColor: 'var(--surface)',
                color: 'var(--text-subtle)',
              }}
            >
              <div className="flex items-center justify-center">
                <Checkbox
                  ariaLabel="全选当前列表"
                  checked={selection.allSelected}
                  indeterminate={selection.someSelected}
                  onToggle={selection.toggleAll}
                />
              </div>
              <div>仓库与路径</div>
              <div>当前分支</div>
              <div>状态与关联</div>
              <div>最近活跃</div>
              <div className="text-right">操作</div>
            </div>
          )}

          {/* Select-all strip (cards mode) */}
          {layoutMode === 'cards' && entries.length > 0 && (
            <div
              className="flex shrink-0 items-center justify-between px-7 py-1.5 text-[12px] select-none"
              style={{
                backgroundColor: 'var(--surface)',
                color: 'var(--text-subtle)',
              }}
            >
              <div className="flex items-center gap-1.5">
                <Checkbox
                  ariaLabel="全选当前列表"
                  checked={selection.allSelected}
                  indeterminate={selection.someSelected}
                  onToggle={selection.toggleAll}
                />
                <span>
                  {selection.selectedCount > 0
                    ? `已选择 ${selection.selectedCount} / ${entries.length} 项`
                    : `共 ${entries.length} 项（单击单选，双击打开，支持 Shift/Ctrl 多选）`}
                </span>
              </div>
              {selection.selectedCount > 0 && (
                <Button variant="ghost" size="sm" onClick={selection.clearSelection}>
                  取消选择
                </Button>
              )}
            </div>
          )}

          {/* Virtualized scroll area */}
          <div
            ref={scrollRef}
            className="flex-1 overflow-y-auto px-0 pb-24"
            style={{ backgroundColor: 'var(--surface)' }}
          >
            {loading && entries.length === 0 ? (
              <div className="flex h-60 items-center justify-center rd-body" style={{ color: 'var(--text-subtle)' }}>
                正在加载仓库列表...
              </div>
            ) : entries.length === 0 ? (
              <EmptyState
                icon={<FolderSearch className="h-6 w-6" />}
                title="当前视图还没有匹配的仓库"
                description="扫描本地代码目录自动发现已有 Git 仓库，或者在这里新建并纳管本地仓库。"
                actions={
                  <>
                    <Button variant="secondary" onClick={onOpenScanModal}>
                      扫描本地目录
                    </Button>
                    <Button variant="primary" onClick={onOpenCreateModal}>
                      新建本地仓库
                    </Button>
                  </>
                }
              />
            ) : (
              <div
                style={{
                  height: `${rowVirtualizer.getTotalSize()}px`,
                  width: '100%',
                  position: 'relative',
                }}
              >
                {rowVirtualizer.getVirtualItems().map((virtualRow) => {
                  const entry = entries[virtualRow.index];
                  if (!entry) return null;
                  const isSelected = selectedKeys.has(entry.entry_key);
                  const isMissing = entry.local?.health_state === 'path_missing';
                  const lastTime =
                    entry.status?.last_commit_at ??
                    entry.remote?.pushed_at ??
                    entry.local?.updated_at;

                  if (layoutMode === 'table') {
                    return (
                      <div
                        key={entry.entry_key}
                        data-index={virtualRow.index}
                        ref={rowVirtualizer.measureElement}
                        style={{
                          position: 'absolute',
                          top: 0,
                          left: 0,
                          width: '100%',
                          transform: `translateY(${virtualRow.start}px)`,
                        }}
                        className="px-4 py-0.5"
                      >
                        <div
                          data-selected={isSelected ? 'true' : 'false'}
                          aria-selected={isSelected}
                          onClick={(e) => {
                            setMenuOpenKey(null);
                            selection.handleRowClick(virtualRow.index, entry.entry_key, e);
                          }}
                          onDoubleClick={(e) => {
                            e.stopPropagation();
                            if (entry.local && !isMissing) {
                              onOpenStudio(entry.local.id);
                            }
                          }}
                          className="rd-list-row grid grid-cols-[40px_minmax(220px,1.5fr)_150px_minmax(180px,1fr)_100px_116px] items-center gap-4 px-4 py-3.5 cursor-default select-none"
                        >
                          <div
                            className="flex items-center justify-center"
                            onClick={(e) => e.stopPropagation()}
                            onDoubleClick={(e) => e.stopPropagation()}
                          >
                            <Checkbox
                              ariaLabel={`选择 ${entry.display_name}`}
                              checked={isSelected}
                              onToggle={(shiftKey) =>
                                selection.handleCheckboxToggle(
                                  virtualRow.index,
                                  entry.entry_key,
                                  shiftKey
                                )
                              }
                            />
                          </div>

                          <div className="min-w-0">
                            <div className="flex items-center gap-2">
                              {entry.local && (
                                <span
                                  onClick={(e) => e.stopPropagation()}
                                  onDoubleClick={(e) => e.stopPropagation()}
                                >
                                  <FavoriteStar
                                    active={entry.local.is_favorite}
                                    onClick={() =>
                                      onToggleFavorite(
                                        entry.local!.id,
                                        !entry.local!.is_favorite
                                      )
                                    }
                                  />
                                </span>
                              )}
                              <span className="truncate text-[14px] font-medium">
                                {entry.display_name}
                              </span>
                              {entry.local?.group_name && (
                                <Badge>{entry.local.group_name}</Badge>
                              )}
                              {entry.tags.slice(0, 2).map((t) => (
                                <span
                                  key={t.id}
                                  className="rd-badge"
                                  style={{
                                    backgroundColor: `${t.color}18`,
                                    color: t.color,
                                  }}
                                >
                                  {t.name}
                                </span>
                              ))}
                            </div>
                            <div
                              className="font-mono-num mt-1 truncate pl-7 text-[12px]"
                              style={{ color: 'var(--text-subtle)' }}
                              title={entry.primary_path_or_url}
                            >
                              {entry.primary_path_or_url}
                            </div>
                          </div>

                          <div className="min-w-0">
                            <BranchChip entry={entry} />
                          </div>

                          <div className="min-w-0">
                            <RepoBadges entry={entry} />
                          </div>

                          <div
                            className="font-mono-num text-[12px]"
                            style={{ color: 'var(--text-subtle)' }}
                          >
                            {formatTime(lastTime)}
                          </div>

                          <div
                            className="relative flex items-center justify-end gap-1.5"
                            onClick={(e) => e.stopPropagation()}
                            onDoubleClick={(e) => e.stopPropagation()}
                          >
                            {entry.local && isMissing ? (
                              <Button
                                variant="danger"
                                size="sm"
                                leftIcon={<LocateFixed className="h-3.5 w-3.5" />}
                                onClick={() =>
                                  onRequestRelocate(
                                    entry.local!.id,
                                    entry.local!.canonical_path
                                  )
                                }
                              >
                                重新定位
                              </Button>
                            ) : entry.local ? (
                              <Button
                                variant="secondary"
                                size="sm"
                                leftIcon={<ExternalLink className="h-3.5 w-3.5" />}
                                onClick={() => onOpenStudio(entry.local!.id)}
                                style={{ backgroundColor: 'var(--surface)' }}
                              >
                                打开
                              </Button>
                            ) : entry.remote ? (
                              <Button
                                variant="primary"
                                size="sm"
                                leftIcon={<Download className="h-3.5 w-3.5" />}
                                onClick={() =>
                                  onRequestCloneRemote(
                                    [entry.remote!.id],
                                    entry.remote!.name
                                  )
                                }
                              >
                                克隆
                              </Button>
                            ) : null}

                            <IconButton
                              aria-label={`更多操作 ${entry.display_name}`}
                              onClick={(e) => {
                                e.stopPropagation();
                                setMenuOpenKey(
                                  menuOpenKey === entry.entry_key
                                    ? null
                                    : entry.entry_key
                                );
                              }}
                            >
                              <MoreHorizontal className="h-4 w-4" />
                            </IconButton>

                            {menuOpenKey === entry.entry_key && (
                              <div
                                onClick={(e) => e.stopPropagation()}
                                className="absolute right-0 top-9 z-20 w-52 overflow-hidden rounded-[12px] py-1.5"
                                style={{
                                  backgroundColor: 'var(--surface)',
                                  boxShadow: 'var(--shadow-popover)',
                                }}
                              >
                                {entry.remote && (
                                  <button
                                    type="button"
                                    onClick={() => {
                                      setMenuOpenKey(null);
                                      onInspectRemote(entry.remote!);
                                    }}
                                    className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-[14px] hover:bg-[var(--surface-row)]"
                                  >
                                    <Cloud className="h-4 w-4" />
                                    管理远程仓库...
                                  </button>
                                )}
                                {entry.local && entry.kind === 'local_only' && hasAccount && (
                                  <button
                                    type="button"
                                    onClick={() => {
                                      setMenuOpenKey(null);
                                      onRequestPublishLocal(entry);
                                    }}
                                    className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-[14px] hover:bg-[var(--surface-row)]"
                                  >
                                    <UploadCloud className="h-4 w-4" />
                                    发布到 GitHub...
                                  </button>
                                )}
                                {entry.local &&
                                  (entry.remote?.sync_state === 'renamed' ||
                                    entry.remote?.sync_state === 'transferred') && (
                                    <button
                                      type="button"
                                      onClick={() => {
                                        setMenuOpenKey(null);
                                        onSyncRenamedUrl(entry.local!.id);
                                      }}
                                      className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-[14px] hover:bg-[var(--surface-row)]"
                                      style={{ color: 'var(--warning)' }}
                                    >
                                      <RefreshCw className="h-4 w-4" />
                                      同步迁移后 Remote URL
                                    </button>
                                  )}
                                {entry.local && activeCollectionId && (
                                  <button
                                    type="button"
                                    onClick={() => {
                                      setMenuOpenKey(null);
                                      onRunBatch(
                                        {
                                          kind: 'remove_from_collection',
                                          collection_id: activeCollectionId,
                                        },
                                        [entry.local!.id],
                                        false
                                      );
                                    }}
                                    className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-[14px] hover:bg-[var(--surface-row)]"
                                  >
                                    <Unlink className="h-4 w-4" />
                                    从当前列表移出
                                  </button>
                                )}
                                <button
                                  type="button"
                                  onClick={() => {
                                    setMenuOpenKey(null);
                                    onRequestRemoval(entry);
                                  }}
                                  className="flex w-full items-center gap-2.5 px-3.5 py-2 text-left text-[14px] hover:bg-[var(--surface-row)]"
                                  style={{ color: 'var(--danger)' }}
                                >
                                  <Trash2 className="h-4 w-4" />
                                  注销或删除...
                                </button>
                              </div>
                            )}
                          </div>
                        </div>
                      </div>
                    );
                  }

                  // Card list layout
                  return (
                    <div
                      key={entry.entry_key}
                      data-index={virtualRow.index}
                      ref={rowVirtualizer.measureElement}
                      style={{
                        position: 'absolute',
                        top: 0,
                        left: 0,
                        width: '100%',
                        transform: `translateY(${virtualRow.start}px)`,
                      }}
                      className="px-6 py-2"
                    >
                      <div
                        data-selected={isSelected ? 'true' : 'false'}
                        aria-selected={isSelected}
                        onClick={(e) => selection.handleRowClick(virtualRow.index, entry.entry_key, e)}
                        onDoubleClick={(e) => {
                          e.stopPropagation();
                          if (entry.local && !isMissing) onOpenStudio(entry.local.id);
                        }}
                        className="rd-list-card flex items-start justify-between gap-4 px-5 py-4 cursor-default select-none"
                      >
                        <div className="flex min-w-0 items-start gap-2.5">
                          <div
                            onClick={(e) => e.stopPropagation()}
                            onDoubleClick={(e) => e.stopPropagation()}
                          >
                            <Checkbox
                              ariaLabel={`选择 ${entry.display_name}`}
                              checked={isSelected}
                              onToggle={(shiftKey) =>
                                selection.handleCheckboxToggle(
                                  virtualRow.index,
                                  entry.entry_key,
                                  shiftKey
                                )
                              }
                            />
                          </div>
                          <div className="min-w-0 space-y-2 pt-0.5">
                            <div className="flex items-center gap-2.5">
                              <span className="text-[14px] font-medium">
                                {entry.display_name}
                              </span>
                              <BranchChip entry={entry} />
                              <span
                                className="font-mono-num text-[12px]"
                                style={{ color: 'var(--text-subtle)' }}
                              >
                                {formatTime(lastTime)}
                              </span>
                            </div>
                            <div
                              className="font-mono-num truncate text-[12px]"
                              style={{ color: 'var(--text-subtle)' }}
                            >
                              {entry.primary_path_or_url}
                            </div>
                            <RepoBadges entry={entry} />
                          </div>
                        </div>

                        <div
                          className="flex shrink-0 items-center gap-2"
                          onClick={(e) => e.stopPropagation()}
                          onDoubleClick={(e) => e.stopPropagation()}
                        >
                          {entry.local && !isMissing && (
                            <Button
                              variant="secondary"
                              size="sm"
                              onClick={() => onOpenStudio(entry.local!.id)}
                              style={{ backgroundColor: 'var(--surface)' }}
                            >
                              进入仓库
                            </Button>
                          )}
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>

        {showPreviewPane && onTogglePreviewPane && (
          <RepoPreviewPane
            entry={previewEntry}
            hasAccount={hasAccount}
            onClose={onTogglePreviewPane}
            onOpenStudio={onOpenStudio}
            onRequestClone={onRequestCloneRemote}
            onRequestPublish={onRequestPublishLocal}
            onInspectRemote={onInspectRemote}
          />
        )}
      </div>

      {/* Floating multi-repo batch action bar */}
      <FloatingBatchBar
        selectedLocalIds={selectedLocalIds}
        selectedRemoteIds={selectedRemoteIds}
        collections={collections}
        tags={tags}
        hasAccount={hasAccount}
        onClearSelection={selection.clearSelection}
        onRunBatch={onRunBatch}
        onRequestMove={() => onRequestBatchMove(selectedLocalIds)}
        onRequestBatchClone={() =>
          onRequestCloneRemote(selectedRemoteIds, `${selectedRemoteIds.length} 个远程仓库`)
        }
        onRequestBatchPublish={() => onRequestBatchPublish(selectedLocalIds)}
      />
    </div>
  );
}
