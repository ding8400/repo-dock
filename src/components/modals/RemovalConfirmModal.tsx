import { useState } from 'react';
import { CloudOff, HardDrive, Trash2, Unlink } from 'lucide-react';
import { getDirtyTotal, type RepoRemovalAction, type UnifiedRepositoryEntry } from '../../types/models';
import { Button, DialogShell, FieldLabel, TextInput } from '../ui';

interface RemovalConfirmModalProps {
  entry: UnifiedRepositoryEntry;
  onClose: () => void;
  onExecute: (action: RepoRemovalAction) => void;
}

export function RemovalConfirmModal({
  entry,
  onClose,
  onExecute,
}: RemovalConfirmModalProps) {
  const hasLocal = Boolean(entry.local);
  const hasRemote = Boolean(entry.remote);
  const canDeleteRemote =
    hasRemote && entry.remote!.viewer_permission.toUpperCase() === 'ADMIN';

  const [level, setLevel] = useState<'unregister' | 'trash' | 'permanent' | 'remote'>(
    hasLocal ? 'unregister' : 'remote'
  );
  const [confirmName, setConfirmName] = useState('');

  const dirty = getDirtyTotal(entry.status);
  const unpushed = entry.status?.ahead_count ?? 0;

  const expectedConfirm =
    level === 'remote'
      ? entry.remote?.full_name ?? ''
      : entry.local?.display_name ?? '';
  const needsConfirmName = level !== 'unregister';
  const canSubmit =
    (!needsConfirmName || confirmName.trim() === expectedConfirm) &&
    (level !== 'remote' || canDeleteRemote);

  const handleSubmit = () => {
    if (level === 'unregister' && entry.local) {
      onExecute({ action: 'unregister_local_record', local_repo_id: entry.local.id });
    } else if ((level === 'trash' || level === 'permanent') && entry.local) {
      onExecute({
        action: 'delete_local_files',
        local_repo_id: entry.local.id,
        move_to_trash: level === 'trash',
        confirmed_name: confirmName.trim(),
      });
    } else if (level === 'remote' && entry.remote) {
      onExecute({
        action: 'delete_remote_repository',
        remote_repo_id: entry.remote.id,
        confirmed_full_name: confirmName.trim(),
      });
    }
    onClose();
  };

  return (
    <DialogShell
      ariaLabel="移除或删除仓库"
      title={`移除或删除：${entry.display_name}`}
      closeAriaLabel="关闭移除确认框"
      onClose={onClose}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button
            variant={level === 'unregister' ? 'primary' : 'danger'}
            disabled={!canSubmit}
            onClick={handleSubmit}
            style={
              level !== 'unregister' && canSubmit
                ? { backgroundColor: 'var(--danger)', color: '#fff' }
                : undefined
            }
          >
            {level === 'unregister'
              ? '注销本地记录'
              : level === 'trash'
                ? '确认移入废纸篓'
                : level === 'remote'
                  ? '确认删除远程仓库'
                  : '确认永久删除'}
          </Button>
        </>
      }
    >
      <div className="space-y-4 py-1 text-[14px]">
        <div
          className="font-mono-num rounded-[10px] px-3.5 py-2 text-[12px]"
          style={{ backgroundColor: 'var(--surface-row)', color: 'var(--text-subtle)' }}
        >
          {entry.primary_path_or_url}
        </div>

        <div className="space-y-2.5">
          {hasLocal && (
            <>
              <label
                className="flex cursor-pointer items-start gap-3 rounded-[12px] p-4 transition-colors"
                style={{
                  backgroundColor: level === 'unregister' ? 'var(--accent-soft)' : 'var(--surface-row)',
                }}
              >
                <input
                  type="radio"
                  checked={level === 'unregister'}
                  onChange={() => {
                    setLevel('unregister');
                    setConfirmName('');
                  }}
                  className="mt-1 accent-[var(--primary)]"
                />
                <div>
                  <div className="flex items-center gap-2 font-medium">
                    <Unlink className="h-4 w-4" style={{ color: 'var(--primary)' }} />
                    注销本地记录（推荐，安全）
                  </div>
                  <div className="rd-meta mt-0.5">
                    仅从 RepoDock 移除纳管记录，磁盘上的目录与 Git 历史完整保留。
                  </div>
                </div>
              </label>

              <label
                className="flex cursor-pointer items-start gap-3 rounded-[12px] p-4 transition-colors"
                style={{
                  backgroundColor: level === 'trash' ? 'var(--warning-soft)' : 'var(--surface-row)',
                }}
              >
                <input
                  type="radio"
                  checked={level === 'trash'}
                  onChange={() => {
                    setLevel('trash');
                    setConfirmName('');
                  }}
                  className="mt-1 accent-[var(--warning)]"
                />
                <div>
                  <div className="flex items-center gap-2 font-medium">
                    <HardDrive className="h-4 w-4" style={{ color: 'var(--warning)' }} />
                    移入系统废纸篓
                  </div>
                  <div className="rd-meta mt-0.5">
                    移除记录并将本地目录移至废纸篓，可从系统废纸篓恢复。
                  </div>
                </div>
              </label>

              <label
                className="flex cursor-pointer items-start gap-3 rounded-[12px] p-4 transition-colors"
                style={{
                  backgroundColor: level === 'permanent' ? 'var(--danger-soft)' : 'var(--surface-row)',
                }}
              >
                <input
                  type="radio"
                  checked={level === 'permanent'}
                  onChange={() => {
                    setLevel('permanent');
                    setConfirmName('');
                  }}
                  className="mt-1 accent-[var(--danger)]"
                />
                <div>
                  <div className="flex items-center gap-2 font-medium" style={{ color: 'var(--danger)' }}>
                    <Trash2 className="h-4 w-4" />
                    永久删除本地文件（不可恢复）
                  </div>
                  <div className="rd-meta mt-0.5">
                    直接清除磁盘目录，不影响 GitHub 远程仓库。
                  </div>
                </div>
              </label>
            </>
          )}

          {hasRemote && (
            <label
              className="flex cursor-pointer items-start gap-3 rounded-[12px] p-4 transition-colors"
              style={{
                backgroundColor: level === 'remote' ? 'var(--danger-soft)' : 'var(--surface-row)',
                opacity: canDeleteRemote ? 1 : 0.6,
              }}
            >
              <input
                type="radio"
                disabled={!canDeleteRemote}
                checked={level === 'remote'}
                onChange={() => {
                  setLevel('remote');
                  setConfirmName('');
                }}
                className="mt-1 accent-[var(--danger)]"
              />
              <div>
                <div className="flex items-center gap-2 font-medium" style={{ color: 'var(--danger)' }}>
                  <CloudOff className="h-4 w-4" />
                  删除 GitHub 远程仓库（极高风险）
                </div>
                <div className="rd-meta mt-0.5">
                  {canDeleteRemote
                    ? `永久删除远端 ${entry.remote!.full_name}（不会删除任何本地克隆文件）。`
                    : `当前权限为 ${entry.remote!.viewer_permission}，需要 ADMIN 权限才可删除远程仓库。`}
                </div>
              </div>
            </label>
          )}
        </div>

        {(level === 'trash' || level === 'permanent') && (dirty > 0 || unpushed > 0) && (
          <div
            className="rounded-[10px] px-3.5 py-2.5 text-[12px]"
            style={{
              backgroundColor: 'var(--danger-soft)',
              color: 'var(--danger)',
            }}
          >
            风险提示：该仓库当前有 {dirty} 个未提交变更、{unpushed} 个未推送提交。
          </div>
        )}

        {needsConfirmName && (
          <div>
            <FieldLabel>
              请输入 <span className="font-mono-num font-semibold">{expectedConfirm}</span> 以确认：
            </FieldLabel>
            <TextInput
              type="text"
              mono
              value={confirmName}
              onChange={(e) => setConfirmName(e.target.value)}
              placeholder={expectedConfirm}
              className="w-full"
            />
          </div>
        )}
      </div>
    </DialogShell>
  );
}
