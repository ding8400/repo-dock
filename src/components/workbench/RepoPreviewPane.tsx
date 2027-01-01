import {
  Cloud,
  Download,
  ExternalLink,
  GitBranch,
  HardDrive,
  Star,
  UploadCloud,
  X,
} from 'lucide-react';
import type { RemoteRepository, UnifiedRepositoryEntry } from '../../types/models';
import { getDirtyTotal } from '../../types/models';
import { Badge, Button, IconButton } from '../ui';
import { RepoBadges } from './RepoBadges';

interface RepoPreviewPaneProps {
  entry: UnifiedRepositoryEntry | null;
  hasAccount: boolean;
  onClose: () => void;
  onOpenStudio: (localRepoId: string) => void;
  onRequestClone: (remoteIds: string[], label: string) => void;
  onRequestPublish: (entry: UnifiedRepositoryEntry) => void;
  onInspectRemote: (remote: RemoteRepository) => void;
}

export function RepoPreviewPane({
  entry,
  hasAccount,
  onClose,
  onOpenStudio,
  onRequestClone,
  onRequestPublish,
  onInspectRemote,
}: RepoPreviewPaneProps) {
  return (
    <aside
      aria-label="仓库详情预览窗格"
      className="m-3 ml-0 flex h-[calc(100%-24px)] w-[336px] shrink-0 flex-col rounded-[14px] overflow-hidden"
      style={{
        backgroundColor: 'var(--surface-row)',
      }}
    >
      <div className="flex h-12 shrink-0 items-center justify-between px-5 pt-1">
        <span className="rd-heading">仓库详情</span>
        <IconButton aria-label="关闭详情预览" onClick={onClose}>
          <X className="h-4 w-4" />
        </IconButton>
      </div>

      {!entry ? (
        <div
          className="flex flex-1 items-center justify-center p-6 text-center text-[12px] leading-[1.5]"
          style={{ color: 'var(--text-subtle)' }}
        >
          选中任意仓库查看路径、状态统计、远程绑定与快捷操作。
        </div>
      ) : (
        <div className="flex-1 overflow-y-auto p-5 pt-2 space-y-5">
          <div className="space-y-2">
            <h3 className="text-[15px] font-semibold break-words">{entry.display_name}</h3>
            <div
              className="font-mono-num break-all text-[12px] leading-[1.5]"
              style={{ color: 'var(--text-subtle)' }}
            >
              {entry.primary_path_or_url}
            </div>
            <div className="pt-1">
              <RepoBadges entry={entry} />
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            {entry.local && entry.local.health_state === 'healthy' && (
              <Button
                variant="primary"
                leftIcon={<ExternalLink className="h-4 w-4" />}
                onClick={() => onOpenStudio(entry.local!.id)}
              >
                进入工作区
              </Button>
            )}
            {entry.remote && !entry.local && (
              <Button
                variant="primary"
                leftIcon={<Download className="h-4 w-4" />}
                onClick={() => onRequestClone([entry.remote!.id], entry.remote!.name)}
              >
                克隆到本地
              </Button>
            )}
            {entry.local && entry.kind === 'local_only' && hasAccount && (
              <Button
                variant="secondary"
                leftIcon={<UploadCloud className="h-4 w-4" />}
                onClick={() => onRequestPublish(entry)}
                style={{ backgroundColor: 'var(--surface)' }}
              >
                发布到 GitHub
              </Button>
            )}
            {entry.remote && (
              <Button
                variant="secondary"
                leftIcon={<Cloud className="h-4 w-4" />}
                onClick={() => onInspectRemote(entry.remote!)}
                style={{ backgroundColor: 'var(--surface)' }}
              >
                远程设置
              </Button>
            )}
          </div>

          {entry.status && (
            <div
              className="grid grid-cols-2 gap-4 rounded-[12px] p-4"
              style={{
                backgroundColor: 'var(--surface)',
              }}
            >
              <div>
                <div className="text-[12px]" style={{ color: 'var(--text-subtle)' }}>当前分支</div>
                <div className="font-mono-num mt-1 flex items-center gap-1.5 truncate text-[12px] font-medium">
                  <GitBranch className="h-3.5 w-3.5 shrink-0" />
                  <span className="truncate">{entry.status.head_branch ?? '分离 HEAD'}</span>
                </div>
              </div>
              <div>
                <div className="text-[12px]" style={{ color: 'var(--text-subtle)' }}>未提交变更</div>
                <div className="font-mono-num mt-1 text-[14px] font-medium">
                  {getDirtyTotal(entry.status)} 项
                </div>
              </div>
              <div>
                <div className="text-[12px]" style={{ color: 'var(--text-subtle)' }}>待推送 / 待拉取</div>
                <div className="font-mono-num mt-1 text-[14px] font-medium">
                  ↑{entry.status.ahead_count} / ↓{entry.status.behind_count}
                </div>
              </div>
              <div>
                <div className="text-[12px]" style={{ color: 'var(--text-subtle)' }}>Stash 数量</div>
                <div className="font-mono-num mt-1 text-[14px] font-medium">
                  {entry.status.stash_count}
                </div>
              </div>
            </div>
          )}

          {entry.remotes.length > 0 && (
            <div
              className="space-y-2.5 rounded-[12px] p-4"
              style={{
                backgroundColor: 'var(--surface)',
              }}
            >
              <div className="flex items-center gap-2 text-[14px] font-semibold">
                <HardDrive className="h-4 w-4" style={{ color: 'var(--primary)' }} />
                已绑定 Remotes ({entry.remotes.length})
              </div>
              <div className="space-y-2.5">
                {entry.remotes.map((r) => (
                  <div key={r.id} className="text-[12px]">
                    <div className="font-mono-num font-semibold">{r.remote_name}</div>
                    <div
                      className="font-mono-num mt-0.5 break-all text-[12px]"
                      style={{ color: 'var(--text-subtle)' }}
                    >
                      {r.fetch_url}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {entry.remote && (
            <div
              className="space-y-2.5 rounded-[12px] p-4"
              style={{
                backgroundColor: 'var(--surface)',
              }}
            >
              <div className="flex items-center justify-between text-[14px]">
                <span className="font-semibold">GitHub 元数据</span>
                <span className="font-mono-num inline-flex items-center gap-1 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
                  <Star className="h-3.5 w-3.5" />
                  {entry.remote.stargazers_count}
                </span>
              </div>
              {entry.remote.description && (
                <p className="text-[12px] leading-[1.5]" style={{ color: 'var(--text-muted)' }}>
                  {entry.remote.description}
                </p>
              )}
              <div className="flex flex-wrap gap-2 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
                <span>可见性：{entry.remote.visibility}</span>
                <span>权限：{entry.remote.viewer_permission}</span>
                {entry.remote.primary_language && <span>{entry.remote.primary_language}</span>}
              </div>
              {entry.remote.topics.length > 0 && (
                <div className="flex flex-wrap gap-1.5 pt-1">
                  {entry.remote.topics.map((t) => (
                    <Badge key={t} tone="accent">#{t}</Badge>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </aside>
  );
}
