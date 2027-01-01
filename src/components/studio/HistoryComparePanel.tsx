import { useEffect, useState } from 'react';
import { GitCompare, GitMerge, RotateCcw } from 'lucide-react';
import type {
  BranchCompareResult,
  BranchInfo,
  CommitDetail,
  CommitSummary,
  ParsedDiff,
} from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { DiffViewerPanel } from './DiffViewerPanel';

interface HistoryComparePanelProps {
  localRepoId: string;
  commits: CommitSummary[];
  branches: BranchInfo[];
  onRevertCommit: (oid: string) => void;
  onCherryPick?: (oid: string) => void;
}

export function HistoryComparePanel({
  localRepoId,
  commits,
  branches,
  onRevertCommit,
  onCherryPick,
}: HistoryComparePanelProps) {
  const [subMode, setSubMode] = useState<'history' | 'compare'>('history');
  const [selectedOid, setSelectedOid] = useState<string | null>(commits[0]?.oid ?? null);
  const [detail, setDetail] = useState<CommitDetail | null>(null);
  const [selectedFile, setSelectedFile] = useState<string | null>(null);
  const [histDiff, setHistDiff] = useState<ParsedDiff | null>(null);

  const localBranches = branches.filter((b) => !b.is_remote);
  const [baseRef, setBaseRef] = useState(localBranches[0]?.name ?? 'main');
  const [headRef, setHeadRef] = useState(localBranches[1]?.name ?? localBranches[0]?.name ?? 'main');
  const [compareResult, setCompareResult] = useState<BranchCompareResult | null>(null);

  useEffect(() => {
    if (subMode !== 'history' || !selectedOid) return;
    let cancelled = false;
    getTransport()
      .studioGetCommitDetail(localRepoId, selectedOid)
      .then((d) => {
        if (cancelled) return;
        setDetail(d);
        setSelectedFile(d.files[0]?.path ?? null);
      })
      .catch(() => {
        if (!cancelled) setDetail(null);
      });
    return () => {
      cancelled = true;
    };
  }, [localRepoId, selectedOid, subMode]);

  useEffect(() => {
    if (!selectedOid || !selectedFile) {
      setHistDiff(null);
      return;
    }
    let cancelled = false;
    getTransport()
      .studioGetCommitFileDiff(localRepoId, selectedOid, selectedFile)
      .then((d) => {
        if (!cancelled) setHistDiff(d);
      })
      .catch(() => {
        if (!cancelled) setHistDiff(null);
      });
    return () => {
      cancelled = true;
    };
  }, [localRepoId, selectedOid, selectedFile]);

  const handleRunCompare = async () => {
    if (!baseRef || !headRef) return;
    try {
      const res = await getTransport().studioCompareBranches(localRepoId, baseRef, headRef);
      setCompareResult(res);
    } catch {
      setCompareResult(null);
    }
  };

  return (
    <div className="flex flex-1 flex-col overflow-hidden">
      <div
        className="flex shrink-0 items-center justify-between border-b px-4 py-1.5 text-[12px]"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() => setSubMode('history')}
            className="m3-transition rounded-full px-3 py-1 font-medium"
            style={{
              backgroundColor: subMode === 'history' ? 'var(--bg-selected)' : 'transparent',
              color: subMode === 'history' ? 'var(--ink-on-selected)' : 'var(--ink-secondary)',
            }}
          >
            提交记录 ({commits.length})
          </button>
          <button
            type="button"
            onClick={() => setSubMode('compare')}
            className="m3-transition inline-flex items-center gap-1 rounded-full px-3 py-1 font-medium"
            style={{
              backgroundColor: subMode === 'compare' ? 'var(--bg-selected)' : 'transparent',
              color: subMode === 'compare' ? 'var(--ink-on-selected)' : 'var(--ink-secondary)',
            }}
          >
            <GitCompare className="h-3.5 w-3.5" />
            分支比较
          </button>
        </div>
      </div>

      {subMode === 'history' ? (
        <div className="flex flex-1 overflow-hidden">
          <div
            className="w-80 shrink-0 overflow-y-auto border-r divide-y"
            style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
          >
            {commits.length === 0 ? (
              <div className="p-6 text-center text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                暂无提交记录
              </div>
            ) : (
              commits.map((c) => {
                const active = c.oid === selectedOid;
                return (
                  <button
                    key={c.oid}
                    type="button"
                    onClick={() => setSelectedOid(c.oid)}
                    className="w-full px-3 py-2 text-left hover:bg-[var(--bg-hover)]"
                    style={{ backgroundColor: active ? 'var(--bg-selected)' : undefined }}
                  >
                    <div className="truncate text-[14px] font-medium">{c.summary}</div>
                    <div className="mt-0.5 flex items-center justify-between text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                      <span className="truncate">{c.author_name}</span>
                      <span className="font-mono-num">{c.short_oid}</span>
                    </div>
                  </button>
                );
              })
            )}
          </div>

          <div className="flex flex-1 flex-col overflow-hidden">
            {detail && (
              <div
                className="flex shrink-0 items-center justify-between border-b px-4 py-2 text-[12px]"
                style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
              >
                <div className="min-w-0">
                  <div className="font-semibold truncate">{detail.commit.summary}</div>
                  {detail.body && (
                    <div className="mt-0.5 text-[12px] truncate" style={{ color: 'var(--ink-muted)' }}>
                      {detail.body}
                    </div>
                  )}
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  {onCherryPick && (
                    <button
                      type="button"
                      onClick={() => onCherryPick(detail.commit.oid)}
                      className="m3-btn-outlined px-3 py-1 text-[12px]"
                    >
                      <GitMerge className="h-3 w-3" />
                      Cherry-pick
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => onRevertCommit(detail.commit.oid)}
                    className="m3-btn-outlined px-3 py-1 text-[12px]"
                  >
                    <RotateCcw className="h-3 w-3" />
                    Revert 此提交
                  </button>
                </div>
              </div>
            )}

            <div className="flex flex-1 overflow-hidden">
              {detail && (
                <div
                  className="w-56 shrink-0 overflow-y-auto border-r"
                  style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
                >
                  {detail.files.map((f) => (
                    <button
                      key={f.path}
                      type="button"
                      onClick={() => setSelectedFile(f.path)}
                      className="font-mono-num w-full truncate px-3 py-1.5 text-left text-[12px] hover:bg-[var(--bg-hover)]"
                      style={{
                        backgroundColor: selectedFile === f.path ? 'var(--bg-selected)' : undefined,
                      }}
                    >
                      {f.path}
                    </button>
                  ))}
                </div>
              )}
              <DiffViewerPanel
                diff={histDiff}
                loading={false}
                stagedSource={false}
                isUntracked={false}
                onApplyPatch={() => {}}
              />
            </div>
          </div>
        </div>
      ) : (
        <div className="flex-1 overflow-y-auto p-4 space-y-4" style={{ backgroundColor: 'var(--bg-canvas)' }}>
          <div className="flex flex-wrap items-center gap-2 rounded-2xl border p-3.5" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
            <span className="text-[12px]">基准分支:</span>
            <select
              value={baseRef}
              onChange={(e) => setBaseRef(e.target.value)}
              className="m3-input font-mono-num px-2.5 py-1 text-[12px]"
            >
              {branches.map((b) => (
                <option key={`b-${b.name}`} value={b.name}>{b.name}</option>
              ))}
            </select>
            <span className="text-[12px]">对比分支:</span>
            <select
              value={headRef}
              onChange={(e) => setHeadRef(e.target.value)}
              className="m3-input font-mono-num px-2.5 py-1 text-[12px]"
            >
              {branches.map((b) => (
                <option key={`h-${b.name}`} value={b.name}>{b.name}</option>
              ))}
            </select>
            <button
              type="button"
              onClick={handleRunCompare}
              className="m3-btn-primary px-4 py-1 text-[12px]"
            >
              比较分支
            </button>
          </div>

          {compareResult && (
            <div className="space-y-3">
              <div className="flex items-center gap-3 text-[12px] font-mono-num">
                <span className="rounded px-2 py-0.5" style={{ backgroundColor: 'var(--status-sync-bg)', color: 'var(--status-sync)' }}>
                  ↑{compareResult.ahead_count} ahead
                </span>
                <span className="rounded px-2 py-0.5" style={{ backgroundColor: 'var(--status-dirty-bg)', color: 'var(--status-dirty)' }}>
                  ↓{compareResult.behind_count} behind
                </span>
                <span style={{ color: 'var(--ink-muted)' }}>
                  变更文件 {compareResult.files.length} 个
                </span>
              </div>
              <div className="rounded border divide-y" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}>
                {compareResult.commits.map((c) => (
                  <div key={c.oid} className="flex items-center justify-between px-3 py-2 text-[12px]">
                    <span className="truncate font-medium">{c.summary}</span>
                    <span className="font-mono-num text-[12px]" style={{ color: 'var(--ink-muted)' }}>{c.short_oid}</span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
