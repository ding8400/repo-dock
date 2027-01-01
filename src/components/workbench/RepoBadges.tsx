import {
  AlertTriangle,
  Archive,
  ArrowDown,
  ArrowUp,
  Cloud,
  Copy,
  FolderGit2,
  GitBranch,
  HardDrive,
  Lock,
  Star,
} from 'lucide-react';
import { getDirtyTotal, type UnifiedRepositoryEntry } from '../../types/models';
import { Badge } from '../ui';

export function RepoBadges({ entry }: { entry: UnifiedRepositoryEntry }) {
  const dirty = getDirtyTotal(entry.status);
  const isMissing = entry.local?.health_state === 'path_missing';

  return (
    <div className="flex flex-wrap items-center gap-2">
      {isMissing && (
        <Badge tone="danger" icon={<AlertTriangle className="h-3 w-3" />} className="font-medium">
          路径失效
        </Badge>
      )}

      {entry.remote?.sync_state === 'renamed' && (
        <Badge tone="warning" className="font-medium">
          远端已重命名
        </Badge>
      )}

      {entry.remote?.sync_state === 'transferred' && (
        <Badge tone="warning" className="font-medium">
          远端已转移
        </Badge>
      )}

      {entry.remote?.sync_state === 'deleted_on_remote' && (
        <Badge tone="danger" className="font-medium">
          远端已删除
        </Badge>
      )}

      {entry.remote?.is_archived && (
        <Badge tone="neutral" icon={<Archive className="h-3 w-3" />}>
          已归档
        </Badge>
      )}

      {entry.remote?.visibility === 'private' && (
        <Badge tone="neutral" icon={<Lock className="h-2.5 w-2.5" />}>
          私有
        </Badge>
      )}

      {entry.kind === 'linked' && (
        <Badge tone="accent" icon={<Cloud className="h-3 w-3" />}>
          已关联远程
        </Badge>
      )}

      {entry.kind === 'local_only' && (
        <Badge tone="neutral" icon={<HardDrive className="h-3 w-3" />}>
          仅本地
        </Badge>
      )}

      {entry.kind === 'remote_only' && (
        <Badge tone="neutral" icon={<FolderGit2 className="h-3 w-3" />}>
          未克隆
        </Badge>
      )}

      {entry.sibling_clone_count > 1 && (
        <Badge
          tone="neutral"
          mono
          icon={<Copy className="h-2.5 w-2.5" />}
          title="同一远程仓库在本地有多个克隆副本"
        >
          {entry.sibling_clone_count} 副本
        </Badge>
      )}

      {dirty > 0 ? (
        <Badge tone="warning" mono className="font-medium">
          {dirty} 变更
        </Badge>
      ) : entry.local && !isMissing ? (
        <Badge tone="success">干净</Badge>
      ) : null}

      {entry.status && entry.status.ahead_count > 0 && (
        <span
          className="font-mono-num inline-flex items-center gap-0.5 text-[12px] font-medium"
          style={{ color: 'var(--status-sync)' }}
        >
          <ArrowUp className="h-3 w-3" />
          {entry.status.ahead_count}
        </span>
      )}
      {entry.status && entry.status.behind_count > 0 && (
        <span
          className="font-mono-num inline-flex items-center gap-0.5 text-[12px] font-medium"
          style={{ color: 'var(--status-dirty)' }}
        >
          <ArrowDown className="h-3 w-3" />
          {entry.status.behind_count}
        </span>
      )}
    </div>
  );
}

export function BranchChip({ entry }: { entry: UnifiedRepositoryEntry }) {
  const branch =
    entry.status?.head_branch ??
    entry.remote?.default_branch ??
    (entry.status?.is_detached ? 'HEAD 分离' : '—');
  return (
    <Badge
      tone="neutral"
      mono
      title={branch}
      icon={<GitBranch className="h-3 w-3 shrink-0" />}
      className="max-w-[150px] truncate"
    >
      <span className="truncate">{branch}</span>
    </Badge>
  );
}

export function FavoriteStar({
  active,
  onClick,
}: {
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={active ? '取消收藏' : '置顶收藏'}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      onDoubleClick={(e) => e.stopPropagation()}
      className="rd-btn rd-btn-ghost h-7 w-7 rounded-full p-0"
      style={{ color: active ? '#e3a008' : 'var(--text-subtle)' }}
    >
      <Star className="h-3.5 w-3.5" fill={active ? 'currentColor' : 'none'} />
    </button>
  );
}
