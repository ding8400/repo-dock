import {
  Archive,
  ArrowDown,
  ArrowUp,
  BookmarkPlus,
  Download,
  Eye,
  FolderInput,
  Hash,
  RefreshCw,
  Tag,
  Trash2,
  Unlink,
  UploadCloud,
  X,
} from 'lucide-react';
import type { BatchOperationKind, Collection, Tag as TagModel } from '../../types/models';

interface FloatingBatchBarProps {
  selectedLocalIds: string[];
  selectedRemoteIds: string[];
  collections: Collection[];
  tags: TagModel[];
  hasAccount: boolean;
  onClearSelection: () => void;
  onRunBatch: (operation: BatchOperationKind, targetIds: string[], needsPreflight: boolean) => void;
  onRequestMove: () => void;
  onRequestBatchClone: () => void;
  onRequestBatchPublish: () => void;
}

export function FloatingBatchBar({
  selectedLocalIds,
  selectedRemoteIds,
  collections,
  tags,
  hasAccount,
  onClearSelection,
  onRunBatch,
  onRequestMove,
  onRequestBatchClone,
  onRequestBatchPublish,
}: FloatingBatchBarProps) {
  const localCount = selectedLocalIds.length;
  const remoteCount = selectedRemoteIds.length;
  if (localCount < 1 && remoteCount < 1) return null;

  const staticCols = collections.filter((c) => c.kind === 'static');

  return (
    <div
      role="region"
      aria-label="批量操作栏"
      className="fixed bottom-12 left-1/2 z-30 flex max-w-[95vw] -translate-x-1/2 flex-wrap items-center gap-1.5 rounded-[14px] px-4 py-2.5"
      style={{
        backgroundColor: 'var(--surface)',
        boxShadow: 'var(--shadow-popover)',
      }}
    >
      <div className="flex items-center gap-2 pr-3">
        <span
          className="rounded-[6px] px-2 py-0.5 text-[12px] font-semibold"
          style={{ backgroundColor: 'var(--primary)', color: 'var(--on-primary)' }}
        >
          {localCount > 0 ? localCount : remoteCount}
        </span>
        <span className="text-[14px] font-medium whitespace-nowrap">
          {localCount > 0 && remoteCount > 0
            ? `项（${localCount} 本地 / ${remoteCount} 远程）`
            : localCount > 0
              ? '个本地仓库已选'
              : '个远程仓库已选'}
        </span>
      </div>

      {/* Local batch actions */}
      {localCount > 0 && (
        <>
          <button
            type="button"
            onClick={() => onRunBatch({ kind: 'refresh_status' }, selectedLocalIds, false)}
            className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            刷新状态
          </button>

          <button
            type="button"
            onClick={() => onRunBatch({ kind: 'git_fetch' }, selectedLocalIds, true)}
            className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <Download className="h-3.5 w-3.5" />
            批量 Fetch
          </button>

          <button
            type="button"
            onClick={() =>
              onRunBatch({ kind: 'git_pull', strategy: 'merge' }, selectedLocalIds, true)
            }
            className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <ArrowDown className="h-3.5 w-3.5" />
            批量 Pull
          </button>

          <button
            type="button"
            onClick={() =>
              onRunBatch({ kind: 'git_push', set_upstream: false }, selectedLocalIds, true)
            }
            className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <ArrowUp className="h-3.5 w-3.5" />
            批量 Push
          </button>

          <button
            type="button"
            onClick={onRequestMove}
            className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <FolderInput className="h-3.5 w-3.5" />
            移动目录
          </button>

          {hasAccount && (
            <button
              type="button"
              onClick={onRequestBatchPublish}
              className="inline-flex items-center gap-1 rounded px-2 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
            >
              <UploadCloud className="h-3.5 w-3.5" />
              批量发布
            </button>
          )}

          {staticCols.length > 0 && (
            <div className="relative flex items-center">
              <BookmarkPlus className="pointer-events-none ml-1 h-3.5 w-3.5" style={{ color: 'var(--ink-muted)' }} />
              <select
                aria-label="加入列表"
                defaultValue=""
                onChange={(e) => {
                  if (e.target.value) {
                    onRunBatch({ kind: 'assign_collection', collection_id: e.target.value }, selectedLocalIds, false);
                    e.target.value = '';
                  }
                }}
                className="rounded bg-transparent px-1 py-1 text-[12px] cursor-pointer hover:bg-[var(--bg-hover)]"
              >
                <option value="">加入列表...</option>
                {staticCols.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </div>
          )}

          {tags.length > 0 && (
            <div className="relative flex items-center">
              <Tag className="pointer-events-none ml-1 h-3.5 w-3.5" style={{ color: 'var(--ink-muted)' }} />
              <select
                aria-label="添加标签"
                defaultValue=""
                onChange={(e) => {
                  if (e.target.value) {
                    onRunBatch({ kind: 'assign_tags', tag_ids: [e.target.value] }, selectedLocalIds, false);
                    e.target.value = '';
                  }
                }}
                className="rounded bg-transparent px-1 py-1 text-[12px] cursor-pointer hover:bg-[var(--bg-hover)]"
              >
                <option value="">打标签...</option>
                {tags.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </select>
            </div>
          )}

          <div className="mx-1" aria-hidden="true" />

          <button
            type="button"
            onClick={() => onRunBatch({ kind: 'unregister_local_repos' }, selectedLocalIds, true)}
            className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
            style={{ color: 'var(--ink-secondary)' }}
            title="仅移除应用内记录，保留磁盘文件"
          >
            <Unlink className="h-3.5 w-3.5" />
            注销记录
          </button>

          <button
            type="button"
            onClick={() =>
              onRunBatch({ kind: 'delete_local_files', move_to_trash: true }, selectedLocalIds, true)
            }
            className="inline-flex items-center gap-1 rounded-full px-3 py-1 text-[12px] font-medium whitespace-nowrap"
            style={{
              backgroundColor: 'var(--status-danger-bg)',
              color: 'var(--status-danger)',
            }}
          >
            <Trash2 className="h-3.5 w-3.5" />
            移入废纸篓
          </button>
        </>
      )}

      {/* Remote batch actions */}
      {remoteCount > 0 && localCount === 0 && (
        <>
          <button
            type="button"
            onClick={onRequestBatchClone}
            className="inline-flex items-center gap-1 rounded px-2 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <Download className="h-3.5 w-3.5" />
            批量克隆
          </button>
          <button
            type="button"
            onClick={() =>
              onRunBatch({ kind: 'set_remote_archived', archived: true }, selectedRemoteIds, true)
            }
            className="inline-flex items-center gap-1 rounded px-2 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <Archive className="h-3.5 w-3.5" />
            批量归档
          </button>
          <button
            type="button"
            onClick={() =>
              onRunBatch(
                { kind: 'set_remote_visibility', visibility: 'private' },
                selectedRemoteIds,
                true
              )
            }
            className="inline-flex items-center gap-1 rounded px-2 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <Eye className="h-3.5 w-3.5" />
            批量改私有
          </button>
          <button
            type="button"
            onClick={() => {
              const raw = window.prompt('输入要追加的 Topics（逗号分隔）');
              if (!raw) return;
              const topics = raw
                .split(/[\s,]+/)
                .map((s) => s.trim())
                .filter(Boolean);
              if (topics.length > 0) {
                onRunBatch(
                  { kind: 'update_remote_topics', mode: 'add', topics },
                  selectedRemoteIds,
                  true
                );
              }
            }}
            className="inline-flex items-center gap-1 rounded px-2 py-1 text-[12px] hover:bg-[var(--bg-hover)] whitespace-nowrap"
          >
            <Hash className="h-3.5 w-3.5" />
            批量加 Topics
          </button>
          <button
            type="button"
            onClick={() => onRunBatch({ kind: 'delete_remote_repos' }, selectedRemoteIds, true)}
            className="inline-flex items-center gap-1 rounded-full px-3 py-1 text-[12px] font-medium whitespace-nowrap"
            style={{
              backgroundColor: 'var(--status-danger-bg)',
              color: 'var(--status-danger)',
            }}
          >
            <Trash2 className="h-3.5 w-3.5" />
            批量删除远程
          </button>
        </>
      )}

      <button
        type="button"
        aria-label="清除多选"
        onClick={onClearSelection}
        className="ml-1 rounded-full p-1 hover:bg-[var(--bg-hover)]"
        style={{ color: 'var(--ink-muted)' }}
      >
        <X className="h-3.5 w-3.5" />
      </button>
    </div>
  );
}
