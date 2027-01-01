import { useEffect, useState } from 'react';
import {
  Archive,
  Download,
  GitFork,
  ShieldAlert,
  Trash2,
  Users,
  X,
} from 'lucide-react';
import type {
  Collaborator,
  LocalRepository,
  RemoteRepository,
  RemoteVisibility,
} from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';

interface RemoteRepoInspectorDrawerProps {
  remote: RemoteRepository;
  onClose: () => void;
  onUpdated: (message?: string) => void;
  onRequestClone: (remote: RemoteRepository) => void;
}

export function RemoteRepoInspectorDrawer({
  remote,
  onClose,
  onUpdated,
  onRequestClone,
}: RemoteRepoInspectorDrawerProps) {
  const [name, setName] = useState(remote.name);
  const [description, setDescription] = useState(remote.description ?? '');
  const [defaultBranch, setDefaultBranch] = useState(remote.default_branch);
  const [visibility, setVisibility] = useState<RemoteVisibility>(remote.visibility);
  const [topicsText, setTopicsText] = useState(remote.topics.join(', '));
  const [clones, setClones] = useState<LocalRepository[]>([]);
  const [collaborators, setCollaborators] = useState<Collaborator[]>([]);
  const [newCollabUser, setNewCollabUser] = useState('');
  const [newCollabPerm, setNewCollabPerm] = useState('push');
  const [transferOwner, setTransferOwner] = useState('');
  const [deleteConfirm, setDeleteConfirm] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const canAdmin = remote.viewer_permission.toUpperCase() === 'ADMIN';
  const canWrite = ['ADMIN', 'MAINTAIN', 'WRITE'].includes(
    remote.viewer_permission.toUpperCase()
  );

  useEffect(() => {
    setName(remote.name);
    setDescription(remote.description ?? '');
    setDefaultBranch(remote.default_branch);
    setVisibility(remote.visibility);
    setTopicsText(remote.topics.join(', '));
    setDeleteConfirm('');
    getTransport()
      .listRemoteLocalClones(remote.id)
      .then(setClones)
      .catch(() => setClones([]));
    if (canAdmin) {
      getTransport()
        .listRemoteCollaborators(remote.id)
        .then(setCollaborators)
        .catch(() => setCollaborators([]));
    }
  }, [remote, canAdmin]);

  const handleSaveProps = async () => {
    setBusy(true);
    setError(null);
    try {
      await getTransport().updateRemoteRepo(remote.id, {
        name: name.trim() !== remote.name ? name.trim() : null,
        description: description.trim(),
        default_branch:
          defaultBranch.trim() !== remote.default_branch ? defaultBranch.trim() : null,
        visibility: visibility !== remote.visibility ? visibility : null,
      });
      onUpdated('远程仓库属性已更新');
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSaveTopics = async () => {
    setBusy(true);
    setError(null);
    try {
      const list = topicsText
        .split(/[\s,]+/)
        .map((s) => s.trim())
        .filter(Boolean);
      await getTransport().replaceRemoteTopics(remote.id, list);
      onUpdated('Topics 已更新');
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleToggleArchive = async () => {
    setBusy(true);
    setError(null);
    try {
      await getTransport().updateRemoteRepo(remote.id, {
        is_archived: !remote.is_archived,
      });
      onUpdated(remote.is_archived ? '已取消归档' : '已归档仓库');
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleFork = async () => {
    setBusy(true);
    setError(null);
    try {
      const forked = await getTransport().forkRemoteRepo(remote.id, null);
      onUpdated(`已 Fork 至 ${forked.full_name}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleTransfer = async () => {
    if (!transferOwner.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await getTransport().transferRemoteRepo(
        remote.id,
        transferOwner.trim(),
        remote.full_name
      );
      setTransferOwner('');
      onUpdated(`已发起转移至 ${transferOwner.trim()}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleAddCollab = async () => {
    if (!newCollabUser.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await getTransport().upsertRemoteCollaborator(
        remote.id,
        newCollabUser.trim(),
        newCollabPerm
      );
      setNewCollabUser('');
      const refreshed = await getTransport().listRemoteCollaborators(remote.id);
      setCollaborators(refreshed);
      onUpdated('协作者已更新');
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteRemote = async () => {
    if (deleteConfirm.trim() !== remote.full_name) return;
    setBusy(true);
    setError(null);
    try {
      await getTransport().removeRepository({
        action: 'delete_remote_repository',
        remote_repo_id: remote.id,
        confirmed_full_name: deleteConfirm.trim(),
      });
      onUpdated(`已删除远程仓库 ${remote.full_name}`);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      role="complementary"
      aria-label="远程仓库管理面板"
      className="rd-drawer-panel fixed bottom-0 right-0 top-[var(--titlebar-h,48px)] z-40 flex w-[440px] max-w-[95vw] flex-col overflow-hidden"
    >
      <div className="flex h-14 shrink-0 items-center justify-between px-6">
        <div className="min-w-0">
          <div className="truncate text-[15px] font-semibold">{remote.full_name}</div>
          <div className="flex items-center gap-2 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
            <span>{remote.visibility}</span>
            <span>权限: {remote.viewer_permission}</span>
            <span>★ {remote.stargazers_count}</span>
          </div>
        </div>
        <button type="button" aria-label="关闭远程仓库面板" onClick={onClose} className="rd-btn rd-btn-ghost h-8 w-8 rounded-[8px] p-0">
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-4 space-y-4 text-[12px]">
        {error && (
          <div
            className="rounded border px-3 py-2"
            style={{
              backgroundColor: 'var(--status-danger-bg)',
              borderColor: 'var(--status-danger)',
              color: 'var(--status-danger)',
            }}
          >
            {error}
          </div>
        )}

        {/* Quick actions */}
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => onRequestClone(remote)}
            className="m3-btn-primary px-3.5 py-1.5"
          >
            <Download className="h-3.5 w-3.5" />
            克隆到本地
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleFork}
            className="m3-btn-outlined px-3 py-1.5"
          >
            <GitFork className="h-3.5 w-3.5" />
            Fork
          </button>
          <button
            type="button"
            disabled={busy || !canAdmin}
            onClick={handleToggleArchive}
            className="m3-btn-outlined px-3 py-1.5 disabled:opacity-40"
          >
            <Archive className="h-3.5 w-3.5" />
            {remote.is_archived ? '取消归档' : '归档'}
          </button>
        </div>

        {/* Linked local clones */}
        <section
          className="rounded-2xl border p-3.5 space-y-1.5"
          style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
        >
          <div className="font-medium">本地克隆副本（{clones.length}）</div>
          {clones.length === 0 ? (
            <div style={{ color: 'var(--ink-muted)' }}>尚未克隆到本地。</div>
          ) : (
            clones.map((c) => (
              <div key={c.id} className="font-mono-num text-[12px] truncate" style={{ color: 'var(--ink-secondary)' }}>
                {c.canonical_path}
              </div>
            ))
          )}
        </section>

        {/* Topics (requires WRITE+) */}
        <section className="space-y-2 border-t pt-3" style={{ borderColor: 'var(--border-subtle)' }}>
          <label className="block font-medium">Topics（逗号分隔）</label>
          <div className="flex gap-2">
            <input
              type="text"
              aria-label="Topics"
              disabled={!canWrite}
              value={topicsText}
              onChange={(e) => setTopicsText(e.target.value)}
              className="m3-input font-mono-num flex-1 px-3 py-1.5 disabled:opacity-50"
            />
            <button
              type="button"
              disabled={busy || !canWrite}
              onClick={handleSaveTopics}
              className="m3-btn-primary px-3.5 py-1.5"
            >
              更新 Topics
            </button>
          </div>
        </section>

        {/* Properties (requires ADMIN) */}
        <section className="space-y-2.5 border-t pt-3" style={{ borderColor: 'var(--border-subtle)' }}>
          <div className="font-medium">
            仓库属性 {!canAdmin && <span style={{ color: 'var(--ink-muted)' }}>（需 ADMIN 权限）</span>}
          </div>
          <div className="grid grid-cols-2 gap-2">
            <input
              type="text"
              disabled={!canAdmin}
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="仓库名"
              className="font-mono-num rounded border px-2.5 py-1.5 disabled:opacity-50"
              style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
            />
            <input
              type="text"
              disabled={!canAdmin}
              value={defaultBranch}
              onChange={(e) => setDefaultBranch(e.target.value)}
              placeholder="默认分支"
              className="font-mono-num rounded border px-2.5 py-1.5 disabled:opacity-50"
              style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
            />
          </div>
          <input
            type="text"
            disabled={!canAdmin}
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="仓库描述"
            className="w-full rounded border px-2.5 py-1.5 disabled:opacity-50"
            style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
          />
          <div className="flex items-center justify-between gap-2">
            <select
              disabled={!canAdmin}
              value={visibility}
              onChange={(e) => setVisibility(e.target.value as RemoteVisibility)}
              className="rounded border px-2.5 py-1.5 disabled:opacity-50"
              style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
            >
              <option value="private">Private</option>
              <option value="public">Public</option>
              <option value="internal">Internal</option>
            </select>
            <button
              type="button"
              disabled={busy || !canAdmin}
              onClick={handleSaveProps}
              className="m3-btn-primary px-4 py-1.5"
            >
              保存属性
            </button>
          </div>
        </section>

        {/* Collaborators */}
        {canAdmin && (
          <section className="space-y-2 border-t pt-3" style={{ borderColor: 'var(--border-subtle)' }}>
            <div className="flex items-center gap-1.5 font-medium">
              <Users className="h-3.5 w-3.5" />
              协作者与权限（{collaborators.length}）
            </div>
            <div className="flex gap-1.5">
              <input
                type="text"
                value={newCollabUser}
                onChange={(e) => setNewCollabUser(e.target.value)}
                placeholder="GitHub 用户名"
                className="flex-1 rounded border px-2 py-1"
                style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
              />
              <select
                value={newCollabPerm}
                onChange={(e) => setNewCollabPerm(e.target.value)}
                className="rounded border px-2 py-1"
                style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
              >
                <option value="pull">pull</option>
                <option value="push">push</option>
                <option value="maintain">maintain</option>
                <option value="admin">admin</option>
              </select>
              <button
                type="button"
                disabled={busy || !newCollabUser.trim()}
                onClick={handleAddCollab}
                className="rounded border px-2.5 py-1 hover:bg-[var(--bg-hover)]"
                style={{ borderColor: 'var(--border-subtle)' }}
              >
                添加
              </button>
            </div>
            <div className="space-y-1 max-h-36 overflow-y-auto">
              {collaborators.map((c) => (
                <div key={c.login} className="flex items-center justify-between text-[12px] px-2 py-1 rounded" style={{ backgroundColor: 'var(--bg-canvas)' }}>
                  <span className="font-mono-num">{c.login}</span>
                  <span style={{ color: 'var(--ink-muted)' }}>{c.permission}</span>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* Transfer & Delete */}
        {canAdmin && (
          <section
            className="space-y-3 rounded-2xl border p-4"
            style={{
              backgroundColor: 'var(--status-danger-bg)',
              borderColor: 'var(--status-danger)',
            }}
          >
            <div className="flex items-center gap-1.5 font-medium" style={{ color: 'var(--status-danger)' }}>
              <ShieldAlert className="h-3.5 w-3.5" />
              危险操作区
            </div>
            <div className="flex gap-2">
              <input
                type="text"
                value={transferOwner}
                onChange={(e) => setTransferOwner(e.target.value)}
                placeholder="目标组织/用户名"
                className="flex-1 rounded border px-2 py-1"
                style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
              />
              <button
                type="button"
                disabled={busy || !transferOwner.trim()}
                onClick={handleTransfer}
                className="rounded border px-2.5 py-1 font-medium disabled:opacity-40"
                style={{ borderColor: 'var(--status-danger)', color: 'var(--status-danger)' }}
              >
                转移仓库
              </button>
            </div>
            <div className="space-y-1.5 pt-2 border-t" style={{ borderColor: 'var(--status-danger)' }}>
              <div style={{ color: 'var(--status-danger)' }}>
                删除 GitHub 远程仓库（不影响本地克隆文件），输入 <span className="font-mono-num font-bold">{remote.full_name}</span>：
              </div>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={deleteConfirm}
                  onChange={(e) => setDeleteConfirm(e.target.value)}
                  placeholder={remote.full_name}
                  className="font-mono-num flex-1 rounded border px-2 py-1"
                  style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--status-danger)' }}
                />
                <button
                  type="button"
                  disabled={busy || deleteConfirm.trim() !== remote.full_name}
                  onClick={handleDeleteRemote}
                  className="inline-flex items-center gap-1 rounded px-2.5 py-1 font-medium text-white disabled:opacity-40"
                  style={{ backgroundColor: 'var(--status-danger)' }}
                >
                  <Trash2 className="h-3 w-3" />
                  删除远程
                </button>
              </div>
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
