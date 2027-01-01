import { useState } from 'react';
import { GitBranch, Pencil, Plus, Trash2 } from 'lucide-react';
import type { BranchAction, BranchInfo } from '../../types/models';

interface BranchesPanelProps {
  branches: BranchInfo[];
  onManageBranch: (action: BranchAction) => void;
  onMergeBranch?: (targetRef: string) => void;
  onRebaseBranch?: (upstreamRef: string) => void;
}

export function BranchesPanel({
  branches,
  onManageBranch,
  onMergeBranch,
  onRebaseBranch,
}: BranchesPanelProps) {
  const [newName, setNewName] = useState('');
  const localBranches = branches.filter((b) => !b.is_remote);
  const remoteBranches = branches.filter((b) => b.is_remote);

  const handleCreate = () => {
    const trimmed = newName.trim();
    if (!trimmed) return;
    onManageBranch({ action: 'create', name: trimmed, start_point: null, checkout: true });
    setNewName('');
  };

  return (
    <div className="flex-1 overflow-y-auto p-5 space-y-4" style={{ backgroundColor: 'var(--bg-canvas)' }}>
      <section className="rounded-2xl border p-5 space-y-3" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
        <div className="flex items-center gap-2">
          <input
            type="text"
            aria-label="新分支名"
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            placeholder="输入新分支名，如 feature/auth"
            className="m3-input font-mono-num flex-1 px-3 py-1.5 text-[12px]"
          />
          <button
            type="button"
            disabled={!newName.trim()}
            onClick={handleCreate}
            className="m3-btn-primary px-4 py-1.5 text-[12px]"
          >
            <Plus className="h-3.5 w-3.5" />
            新建并切换
          </button>
        </div>

        <div className="text-[14px] font-semibold">本地分支（{localBranches.length}）</div>
        <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
          {localBranches.map((b) => (
            <div key={b.name} className="flex items-center justify-between gap-2 py-2.5 text-[12px]">
              <div className="flex items-center gap-2 min-w-0">
                <GitBranch className="h-3.5 w-3.5 shrink-0" style={{ color: b.is_head ? 'var(--accent-ink)' : 'var(--ink-muted)' }} />
                <span className="font-mono-num truncate font-medium">{b.name}</span>
                {b.is_head && (
                  <span className="rounded-full px-2 py-0 text-[12px] font-medium" style={{ backgroundColor: 'var(--bg-selected)', color: 'var(--ink-on-selected)' }}>
                    当前
                  </span>
                )}
              </div>
              <div className="flex shrink-0 items-center gap-1.5">
                {!b.is_head && (
                  <>
                    <button
                      type="button"
                      onClick={() => onManageBranch({ action: 'switch', name: b.name })}
                      className="m3-btn-outlined px-2.5 py-0.5 text-[12px]"
                    >
                      切换
                    </button>
                    {onMergeBranch && (
                      <button
                        type="button"
                        onClick={() => onMergeBranch(b.name)}
                        className="m3-btn-outlined px-2.5 py-0.5 text-[12px]"
                      >
                        Merge 到当前
                      </button>
                    )}
                    {onRebaseBranch && (
                      <button
                        type="button"
                        onClick={() => onRebaseBranch(b.name)}
                        className="m3-btn-outlined px-2.5 py-0.5 text-[12px]"
                      >
                        Rebase 到此分支
                      </button>
                    )}
                  </>
                )}
                <button
                  type="button"
                  onClick={() => {
                    const next = window.prompt('输入新分支名', b.name);
                    if (next && next.trim() && next.trim() !== b.name) {
                      onManageBranch({ action: 'rename', old_name: b.name, new_name: next.trim() });
                    }
                  }}
                  className="rounded-full p-1 hover:bg-[var(--bg-hover)]"
                  title="重命名分支"
                >
                  <Pencil className="h-3 w-3" style={{ color: 'var(--ink-muted)' }} />
                </button>
                {!b.is_head && (
                  <button
                    type="button"
                    onClick={() => {
                      const force = window.confirm(`删除分支 ${b.name}？（取消则放弃操作）`);
                      if (force) {
                        onManageBranch({ action: 'delete', name: b.name, force: false });
                      }
                    }}
                    className="rounded-full p-1 hover:bg-[var(--bg-hover)]"
                    title="删除分支"
                  >
                    <Trash2 className="h-3 w-3" style={{ color: 'var(--status-danger)' }} />
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      </section>

      {remoteBranches.length > 0 && (
        <section className="rounded-2xl border p-5 space-y-2.5" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
          <div className="text-[14px] font-semibold">远程分支（{remoteBranches.length}）</div>
          <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
            {remoteBranches.map((b) => (
              <div key={b.name} className="font-mono-num truncate rounded-xl border px-3 py-1.5 text-[12px]" style={{ borderColor: 'var(--border-subtle)', color: 'var(--ink-secondary)' }}>
                {b.name}
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
