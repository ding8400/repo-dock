import { useCallback, useEffect, useState } from 'react';
import { ArchiveRestore, PackagePlus, Play, Trash2 } from 'lucide-react';
import type { ParsedDiff, StashEntry } from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { DiffViewerPanel } from './DiffViewerPanel';

interface StashPanelProps {
  localRepoId: string;
  onChanged: () => Promise<void>;
  onNotify: (msg: string) => void;
}

export function StashPanel({ localRepoId, onChanged, onNotify }: StashPanelProps) {
  const [stashes, setStashes] = useState<StashEntry[]>([]);
  const [selectedRef, setSelectedRef] = useState<string | null>(null);
  const [diff, setDiff] = useState<ParsedDiff | null>(null);
  const [message, setMessage] = useState('');
  const [includeUntracked, setIncludeUntracked] = useState(true);
  const [busy, setBusy] = useState(false);

  const loadStashes = useCallback(async () => {
    try {
      const list = await getTransport().studioListStashes(localRepoId);
      setStashes(list);
      setSelectedRef((prev) =>
        prev && list.some((s) => s.stash_ref === prev)
          ? prev
          : list[0]?.stash_ref ?? null
      );
    } catch (e) {
      onNotify(`读取 Stash 失败：${String(e)}`);
    }
  }, [localRepoId, onNotify]);

  useEffect(() => {
    loadStashes();
  }, [loadStashes]);

  useEffect(() => {
    if (!selectedRef) {
      setDiff(null);
      return;
    }
    let cancelled = false;
    getTransport()
      .studioGetStashDiff(localRepoId, selectedRef)
      .then((d) => {
        if (!cancelled) setDiff(d);
      })
      .catch(() => {
        if (!cancelled) setDiff(null);
      });
    return () => {
      cancelled = true;
    };
  }, [localRepoId, selectedRef]);

  const handlePush = async () => {
    setBusy(true);
    try {
      const msg = await getTransport().studioManageStash(localRepoId, {
        action: 'push',
        message: message.trim() || null,
        include_untracked: includeUntracked,
      });
      setMessage('');
      onNotify(msg || '已创建 Stash');
      await loadStashes();
      await onChanged();
    } catch (e) {
      onNotify(`Stash 保存失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleAction = async (
    action: 'apply' | 'pop' | 'drop',
    stashRef: string
  ) => {
    if (action === 'drop' && !window.confirm(`确定删除 ${stashRef} 吗？`)) {
      return;
    }
    setBusy(true);
    try {
      const msg = await getTransport().studioManageStash(localRepoId, {
        action,
        stash_ref: stashRef,
      });
      onNotify(msg);
      await loadStashes();
      await onChanged();
    } catch (e) {
      onNotify(`Stash 操作失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex flex-1 overflow-hidden">
      <div
        className="flex w-80 shrink-0 flex-col border-r"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
      >
        {/* Create Stash */}
        <div className="border-b p-3 space-y-2" style={{ borderColor: 'var(--border-subtle)' }}>
          <input
            type="text"
            value={message}
            onChange={(e) => setMessage(e.target.value)}
            placeholder="Stash 说明（可选）"
            className="m3-input w-full px-3 py-1.5 text-[12px]"
          />
          <div className="flex items-center justify-between gap-2">
            <label className="inline-flex items-center gap-1.5 text-[12px]" style={{ color: 'var(--ink-secondary)' }}>
              <input
                type="checkbox"
                checked={includeUntracked}
                onChange={(e) => setIncludeUntracked(e.target.checked)}
              />
              包含未跟踪文件
            </label>
            <button
              type="button"
              disabled={busy}
              onClick={handlePush}
              className="m3-btn-primary px-3 py-1 text-[12px]"
            >
              <PackagePlus className="h-3.5 w-3.5" />
              保存 Stash
            </button>
          </div>
        </div>

        {/* List */}
        <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
          {stashes.length === 0 ? (
            <div className="p-6 text-center text-[12px]" style={{ color: 'var(--ink-muted)' }}>
              当前没有 Stash 记录
            </div>
          ) : (
            stashes.map((s) => {
              const active = s.stash_ref === selectedRef;
              return (
                <div
                  key={s.stash_ref}
                  className="p-2.5 space-y-1.5 hover:bg-[var(--bg-hover)]"
                  style={{ backgroundColor: active ? 'var(--bg-selected)' : undefined }}
                >
                  <button
                    type="button"
                    onClick={() => setSelectedRef(s.stash_ref)}
                    className="w-full text-left"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono-num text-[12px] font-semibold" style={{ color: 'var(--accent-ink)' }}>
                        {s.stash_ref}
                      </span>
                      {s.branch && (
                        <span className="font-mono-num truncate text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                          {s.branch}
                        </span>
                      )}
                    </div>
                    <div className="truncate text-[12px] font-medium">{s.message}</div>
                  </button>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => handleAction('apply', s.stash_ref)}
                      className="m3-btn-outlined px-2 py-0.5 text-[12px]"
                    >
                      <Play className="h-2.5 w-2.5" />
                      Apply
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => handleAction('pop', s.stash_ref)}
                      className="m3-btn-outlined px-2 py-0.5 text-[12px]"
                    >
                      <ArchiveRestore className="h-2.5 w-2.5" />
                      Pop
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => handleAction('drop', s.stash_ref)}
                      className="ml-auto inline-flex items-center rounded-full p-1 hover:bg-[var(--bg-canvas)]"
                      style={{ color: 'var(--status-danger)' }}
                      title={`删除 ${s.stash_ref}`}
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>

      <DiffViewerPanel
        diff={diff}
        loading={false}
        stagedSource={false}
        isUntracked={false}
        onApplyPatch={() => {}}
      />
    </div>
  );
}
