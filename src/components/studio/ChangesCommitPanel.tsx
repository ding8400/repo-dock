import { useState } from 'react';
import { Minus, Plus, RotateCcw, Undo2 } from 'lucide-react';
import type { CommitInput, UndoCommitOutcome, WorkingFileChange } from '../../types/models';

interface ChangesCommitPanelProps {
  branchName: string | null;
  changes: WorkingFileChange[];
  selectedKey: string | null;
  onSelectChange: (chg: WorkingFileChange, stagedView: boolean) => void;
  onStageFile: (path: string) => void;
  onUnstageFile: (path: string) => void;
  onDiscardFile: (chg: WorkingFileChange) => void;
  onStageAll: () => void;
  onUnstageAll: () => void;
  onCommit: (input: CommitInput) => Promise<void>;
  onUndoLastCommit: () => Promise<UndoCommitOutcome | null>;
  hasCommits: boolean;
}

export function ChangesCommitPanel({
  branchName,
  changes,
  selectedKey,
  onSelectChange,
  onStageFile,
  onUnstageFile,
  onDiscardFile,
  onStageAll,
  onUnstageAll,
  onCommit,
  onUndoLastCommit,
  hasCommits,
}: ChangesCommitPanelProps) {
  const [summary, setSummary] = useState('');
  const [description, setDescription] = useState('');
  const [coAuthors, setCoAuthors] = useState('');
  const [amend, setAmend] = useState(false);
  const [committing, setCommitting] = useState(false);

  const staged = changes.filter((c) => c.staged);
  const unstaged = changes.filter((c) => c.unstaged);

  const handleCommit = async () => {
    if (!summary.trim()) return;
    setCommitting(true);
    try {
      await onCommit({
        summary: summary.trim(),
        description: description.trim() || null,
        amend,
        co_authors: coAuthors
          .split('\n')
          .map((s) => s.trim())
          .filter(Boolean),
      });
      setSummary('');
      setDescription('');
      setCoAuthors('');
      setAmend(false);
    } finally {
      setCommitting(false);
    }
  };

  const handleUndo = async () => {
    const outcome = await onUndoLastCommit();
    if (outcome) {
      setSummary(outcome.summary);
      setDescription(outcome.description ?? '');
    }
  };

  return (
    <div
      className="flex w-80 shrink-0 flex-col border-r"
      style={{
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-subtle)',
      }}
    >
      <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
        {/* Staged section */}
        <div>
          <div
            className="flex items-center justify-between px-3 py-1.5 text-[12px] font-medium"
            style={{ backgroundColor: 'var(--bg-canvas)', color: 'var(--ink-muted)' }}
          >
            <span>已暂存变更 ({staged.length})</span>
            {staged.length > 0 && (
              <button
                type="button"
                onClick={onUnstageAll}
                className="hover:underline"
                style={{ color: 'var(--accent-ink)' }}
              >
                全部取消
              </button>
            )}
          </div>
          {staged.length === 0 ? (
            <div className="px-3 py-2 text-[12px]" style={{ color: 'var(--ink-muted)' }}>
              暂无已暂存文件
            </div>
          ) : (
            <ul>
              {staged.map((chg) => {
                const key = `s:${chg.path}`;
                const active = selectedKey === key;
                return (
                  <li
                    key={key}
                    className="group flex items-center justify-between gap-1 px-3 py-1.5 text-[12px] hover:bg-[var(--bg-hover)]"
                    style={{ backgroundColor: active ? 'var(--bg-selected)' : undefined }}
                  >
                    <button
                      type="button"
                      onClick={() => onSelectChange(chg, true)}
                      className="font-mono-num flex-1 truncate text-left"
                      title={chg.path}
                    >
                      {chg.path}
                    </button>
                    <button
                      type="button"
                      aria-label={`取消暂存 ${chg.path}`}
                      onClick={() => onUnstageFile(chg.path)}
                      className="rounded p-0.5 hover:bg-[var(--bg-canvas)]"
                      title="取消暂存"
                    >
                      <Minus className="h-3.5 w-3.5" style={{ color: 'var(--ink-secondary)' }} />
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        {/* Unstaged section */}
        <div>
          <div
            className="flex items-center justify-between px-3 py-1.5 text-[12px] font-medium"
            style={{ backgroundColor: 'var(--bg-canvas)', color: 'var(--ink-muted)' }}
          >
            <span>工作区变更 ({unstaged.length})</span>
            {unstaged.length > 0 && (
              <button
                type="button"
                onClick={onStageAll}
                className="hover:underline"
                style={{ color: 'var(--accent-ink)' }}
              >
                全部暂存
              </button>
            )}
          </div>
          {unstaged.length === 0 ? (
            <div className="px-3 py-2 text-[12px]" style={{ color: 'var(--ink-muted)' }}>
              工作区干净
            </div>
          ) : (
            <ul>
              {unstaged.map((chg) => {
                const key = `u:${chg.path}`;
                const active = selectedKey === key;
                return (
                  <li
                    key={key}
                    className="group flex items-center justify-between gap-1 px-3 py-1.5 text-[12px] hover:bg-[var(--bg-hover)]"
                    style={{ backgroundColor: active ? 'var(--bg-selected)' : undefined }}
                  >
                    <button
                      type="button"
                      onClick={() => onSelectChange(chg, false)}
                      className="font-mono-num flex-1 truncate text-left"
                      title={chg.path}
                    >
                      {chg.path}
                    </button>
                    <div className="flex items-center gap-0.5">
                      <button
                        type="button"
                        aria-label={`丢弃 ${chg.path}`}
                        onClick={() => onDiscardFile(chg)}
                        className="rounded p-0.5 opacity-60 hover:opacity-100 hover:bg-[var(--bg-canvas)]"
                        title="丢弃变更"
                      >
                        <RotateCcw className="h-3 w-3" style={{ color: 'var(--status-danger)' }} />
                      </button>
                      <button
                        type="button"
                        aria-label={`暂存 ${chg.path}`}
                        onClick={() => onStageFile(chg.path)}
                        className="rounded-full p-0.5 hover:bg-[var(--bg-canvas)]"
                        title="暂存文件"
                      >
                        <Plus className="h-3.5 w-3.5" style={{ color: 'var(--accent-ink)' }} />
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>

      {/* Commit Composer */}
      <div
        className="shrink-0 border-t p-3 space-y-2"
        style={{ borderColor: 'var(--border-subtle)', backgroundColor: 'var(--bg-canvas)' }}
      >
        <input
          type="text"
          aria-label="提交摘要"
          value={summary}
          onChange={(e) => setSummary(e.target.value)}
          placeholder="提交摘要（必填）"
          className="m3-input w-full px-3 py-1.5 text-[12px]"
        />
        <textarea
          rows={2}
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          placeholder="详细说明（可选）"
          className="m3-input w-full px-3 py-1.5 text-[12px] resize-none"
        />
        <input
          type="text"
          value={coAuthors}
          onChange={(e) => setCoAuthors(e.target.value)}
          placeholder="Co-authored-by: Name <email>"
          className="m3-input w-full px-3 py-1 text-[12px]"
        />
        <div className="flex items-center justify-between text-[12px]">
          <label className="flex items-center gap-1.5">
            <input
              type="checkbox"
              checked={amend}
              onChange={(e) => setAmend(e.target.checked)}
              disabled={!hasCommits}
            />
            <span>Amend 上次提交</span>
          </label>
          {hasCommits && (
            <button
              type="button"
              onClick={handleUndo}
              className="inline-flex items-center gap-1 hover:underline"
              style={{ color: 'var(--ink-secondary)' }}
            >
              <Undo2 className="h-3 w-3" />
              撤销上次提交
            </button>
          )}
        </div>
        <button
          type="button"
          disabled={committing || !summary.trim() || (!amend && staged.length === 0)}
          onClick={handleCommit}
          className="m3-btn-primary w-full py-1.5 text-[12px]"
        >
          {committing
            ? '提交中...'
            : amend
              ? `Amend 到 ${branchName ?? 'HEAD'}`
              : `提交到 ${branchName ?? 'HEAD'} (${staged.length})`}
        </button>
      </div>
    </div>
  );
}
