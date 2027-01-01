import { useEffect, useMemo, useState } from 'react';
import { Columns2, Rows2 } from 'lucide-react';
import type { DiffLine, DiffViewMode, HunkLineSelection, ParsedDiff, PatchDirection } from '../../types/models';

interface DiffViewerPanelProps {
  diff: ParsedDiff | null;
  loading: boolean;
  stagedSource: boolean;
  isUntracked: boolean;
  defaultViewMode?: DiffViewMode;
  onApplyPatch: (direction: PatchDirection, selections: HunkLineSelection[]) => void;
}

type SplitRow = {
  left: { line: DiffLine; index: number } | null;
  right: { line: DiffLine; index: number } | null;
};

function buildSplitRows(lines: DiffLine[]): SplitRow[] {
  const rows: SplitRow[] = [];
  let i = 0;
  while (i < lines.length) {
    const l = lines[i];
    if (l.kind === 'context' || l.kind === 'meta') {
      rows.push({ left: { line: l, index: i }, right: { line: l, index: i } });
      i++;
    } else if (l.kind === 'deleted') {
      const delBlock: { line: DiffLine; index: number }[] = [];
      while (i < lines.length && lines[i].kind === 'deleted') {
        delBlock.push({ line: lines[i], index: i });
        i++;
      }
      const addBlock: { line: DiffLine; index: number }[] = [];
      while (i < lines.length && lines[i].kind === 'added') {
        addBlock.push({ line: lines[i], index: i });
        i++;
      }
      const maxLen = Math.max(delBlock.length, addBlock.length);
      for (let k = 0; k < maxLen; k++) {
        rows.push({ left: delBlock[k] ?? null, right: addBlock[k] ?? null });
      }
    } else {
      rows.push({ left: null, right: { line: l, index: i } });
      i++;
    }
  }
  return rows;
}

export function DiffViewerPanel({
  diff,
  loading,
  stagedSource,
  isUntracked,
  defaultViewMode = 'unified',
  onApplyPatch,
}: DiffViewerPanelProps) {
  const [viewMode, setViewMode] = useState<'unified' | 'split'>(defaultViewMode);
  const [selected, setSelected] = useState<Map<string, boolean>>(new Map());
  const [anchor, setAnchor] = useState<{ hunk: number; line: number } | null>(null);

  useEffect(() => {
    setViewMode(defaultViewMode);
  }, [defaultViewMode]);

  const selectedCount = useMemo(() => {
    let n = 0;
    selected.forEach((v) => {
      if (v) n++;
    });
    return n;
  }, [selected]);

  const toggleLine = (
    hunkIdx: number,
    lineIdx: number,
    shiftKey: boolean,
    hunkLines: DiffLine[]
  ) => {
    const kind = hunkLines[lineIdx]?.kind;
    if (kind !== 'added' && kind !== 'deleted') return;

    const next = new Map(selected);
    if (shiftKey && anchor && anchor.hunk === hunkIdx) {
      const lo = Math.min(anchor.line, lineIdx);
      const hi = Math.max(anchor.line, lineIdx);
      for (let i = lo; i <= hi; i++) {
        const k = hunkLines[i]?.kind;
        if (k === 'added' || k === 'deleted') {
          next.set(`${hunkIdx}:${i}`, true);
        }
      }
    } else {
      const key = `${hunkIdx}:${lineIdx}`;
      if (next.get(key)) next.delete(key);
      else next.set(key, true);
      setAnchor({ hunk: hunkIdx, line: lineIdx });
    }
    setSelected(next);
  };

  const buildSelectionsFromMap = (): HunkLineSelection[] => {
    const grouped = new Map<number, number[]>();
    selected.forEach((val, key) => {
      if (!val) return;
      const [h, l] = key.split(':').map(Number);
      const arr = grouped.get(h) ?? [];
      arr.push(l);
      grouped.set(h, arr);
    });
    return Array.from(grouped.entries()).map(([hunk_index, line_indices]) => ({
      hunk_index,
      line_indices: line_indices.sort((a, b) => a - b),
    }));
  };

  const handleApplySelected = (dir: PatchDirection) => {
    const sels = buildSelectionsFromMap();
    if (sels.length === 0) return;
    onApplyPatch(dir, sels);
    setSelected(new Map());
    setAnchor(null);
  };

  const handleApplyWholeHunk = (hunkIdx: number, lines: DiffLine[], dir: PatchDirection) => {
    const indices = lines
      .map((l, i) => (l.kind === 'added' || l.kind === 'deleted' ? i : -1))
      .filter((i) => i >= 0);
    if (indices.length === 0) return;
    onApplyPatch(dir, [{ hunk_index: hunkIdx, line_indices: indices }]);
    setSelected(new Map());
  };

  if (loading) {
    return (
      <div className="flex flex-1 items-center justify-center text-[12px]" style={{ color: 'var(--ink-muted)' }}>
        正在解析 Diff...
      </div>
    );
  }
  if (!diff) {
    return (
      <div className="flex flex-1 items-center justify-center text-[12px]" style={{ color: 'var(--ink-muted)' }}>
        选择左侧变更文件查看差异与行级暂存。
      </div>
    );
  }

  return (
    <div className="flex flex-1 flex-col overflow-hidden" style={{ backgroundColor: 'var(--bg-canvas)' }}>
      {/* Diff toolbar */}
      <div
        className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b px-4 py-2 text-[12px]"
        style={{
          backgroundColor: 'var(--bg-surface)',
          borderColor: 'var(--border-subtle)',
        }}
      >
        <div className="flex items-center gap-2 min-w-0">
          <span className="font-mono-num truncate font-medium">{diff.file_path}</span>
          <span className="rounded px-1.5 py-0 text-[12px]" style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--ink-muted)' }}>
            {stagedSource ? '已暂存' : isUntracked ? '未跟踪' : '工作区'}
          </span>
          <span className="font-mono-num text-[12px]" style={{ color: 'var(--status-clean)' }}>
            +{diff.additions}
          </span>
          <span className="font-mono-num text-[12px]" style={{ color: 'var(--status-danger)' }}>
            -{diff.deletions}
          </span>
        </div>

        <div className="flex items-center gap-2">
          {selectedCount > 0 && (
            <div className="flex items-center gap-1.5 pr-2 border-r" style={{ borderColor: 'var(--border-subtle)' }}>
              {stagedSource ? (
                <button
                  type="button"
                  onClick={() => handleApplySelected('unstage')}
                  className="m3-btn-primary px-2.5 py-0.5 text-[12px]"
                >
                  取消暂存选中 {selectedCount} 行
                </button>
              ) : (
                <>
                  <button
                    type="button"
                    onClick={() => handleApplySelected('stage')}
                    className="m3-btn-primary px-2.5 py-0.5 text-[12px]"
                  >
                    暂存选中 {selectedCount} 行
                  </button>
                  {!isUntracked && (
                    <button
                      type="button"
                      onClick={() => handleApplySelected('discard')}
                      className="rounded px-2 py-0.5 text-[12px] font-medium"
                      style={{ backgroundColor: 'var(--status-danger-bg)', color: 'var(--status-danger)' }}
                    >
                      丢弃选中
                    </button>
                  )}
                </>
              )}
              <button
                type="button"
                onClick={() => setSelected(new Map())}
                className="text-[12px] hover:underline"
                style={{ color: 'var(--ink-muted)' }}
              >
                清除
              </button>
            </div>
          )}

          <div className="flex overflow-hidden rounded-full border p-0.5" style={{ borderColor: 'var(--border-subtle)', backgroundColor: 'var(--bg-canvas)' }}>
            <button
              type="button"
              aria-label="统一视图"
              onClick={() => setViewMode('unified')}
              className="m3-transition inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[12px] font-medium"
              style={{
                backgroundColor: viewMode === 'unified' ? 'var(--bg-selected)' : 'transparent',
                color: viewMode === 'unified' ? 'var(--ink-on-selected)' : 'var(--ink-muted)',
              }}
            >
              <Rows2 className="h-3 w-3" />
              Unified
            </button>
            <button
              type="button"
              aria-label="双栏对比视图"
              onClick={() => setViewMode('split')}
              className="m3-transition inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[12px] font-medium"
              style={{
                backgroundColor: viewMode === 'split' ? 'var(--bg-selected)' : 'transparent',
                color: viewMode === 'split' ? 'var(--ink-on-selected)' : 'var(--ink-muted)',
              }}
            >
              <Columns2 className="h-3 w-3" />
              Split
            </button>
          </div>
        </div>
      </div>

      {/* Hunks body */}
      <div className="flex-1 overflow-auto">
        {diff.raw_notice && (
          <div className="px-4 py-2 text-[12px]" style={{ color: 'var(--ink-muted)' }}>
            {diff.raw_notice}
          </div>
        )}

        {diff.hunks.map((hunk, hi) => (
          <div key={hi} className="font-mono-num text-[12px] leading-[20px]">
            <div
              className="flex items-center justify-between border-y px-4 py-0.5 text-[12px]"
              style={{
                backgroundColor: 'var(--bg-hover)',
                borderColor: 'var(--border-subtle)',
                color: 'var(--ink-muted)',
              }}
            >
              <span>{hunk.header}</span>
              <div className="flex items-center gap-2">
                {stagedSource ? (
                  <button
                    type="button"
                    onClick={() => handleApplyWholeHunk(hi, hunk.lines, 'unstage')}
                    className="rounded px-1.5 py-0 text-[12px] hover:underline"
                    style={{ color: 'var(--accent-ink)' }}
                  >
                    取消暂存此块
                  </button>
                ) : (
                  <>
                    <button
                      type="button"
                      onClick={() => handleApplyWholeHunk(hi, hunk.lines, 'stage')}
                      className="rounded px-1.5 py-0 text-[12px] hover:underline"
                      style={{ color: 'var(--accent-ink)' }}
                    >
                      暂存此块
                    </button>
                    {!isUntracked && (
                      <button
                        type="button"
                        onClick={() => handleApplyWholeHunk(hi, hunk.lines, 'discard')}
                        className="rounded px-1.5 py-0 text-[12px] hover:underline"
                        style={{ color: 'var(--status-danger)' }}
                      >
                        丢弃此块
                      </button>
                    )}
                  </>
                )}
              </div>
            </div>

            {viewMode === 'unified' ? (
              hunk.lines.map((line, li) => {
                const isChange = line.kind === 'added' || line.kind === 'deleted';
                const isSel = Boolean(selected.get(`${hi}:${li}`));
                return (
                  <div
                    key={li}
                    onClick={(e) => {
                      if (isChange) toggleLine(hi, li, e.shiftKey, hunk.lines);
                    }}
                    className="flex whitespace-pre"
                    style={{
                      cursor: isChange ? 'pointer' : 'default',
                      backgroundColor: isSel
                        ? 'var(--bg-selected)'
                        : line.kind === 'added'
                          ? 'var(--diff-add-bg)'
                          : line.kind === 'deleted'
                            ? 'var(--diff-del-bg)'
                            : undefined,
                      color:
                        line.kind === 'added'
                          ? 'var(--diff-add-ink)'
                          : line.kind === 'deleted'
                            ? 'var(--diff-del-ink)'
                            : 'var(--ink-primary)',
                    }}
                  >
                    <span
                      className="w-6 shrink-0 select-none text-center text-[12px]"
                      style={{ color: isSel ? 'var(--accent-ink)' : 'var(--ink-muted)' }}
                    >
                      {isChange ? (isSel ? '✓' : '·') : ''}
                    </span>
                    <span className="w-10 shrink-0 select-none pr-2 text-right text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                      {line.old_line ?? ''}
                    </span>
                    <span className="w-10 shrink-0 select-none pr-2 text-right text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                      {line.new_line ?? ''}
                    </span>
                    <span className="w-4 shrink-0 select-none text-center">
                      {line.kind === 'added' ? '+' : line.kind === 'deleted' ? '-' : ' '}
                    </span>
                    <span className="pr-4">{line.content}</span>
                  </div>
                );
              })
            ) : (
              buildSplitRows(hunk.lines).map((row, ri) => (
                <div key={ri} className="grid grid-cols-2 border-b" style={{ borderColor: 'transparent' }}>
                  <div
                    onClick={(e) => {
                      if (row.left?.line.kind === 'deleted') {
                        toggleLine(hi, row.left.index, e.shiftKey, hunk.lines);
                      }
                    }}
                    className="flex whitespace-pre overflow-hidden border-r"
                    style={{
                      borderColor: 'var(--border-subtle)',
                      cursor: row.left?.line.kind === 'deleted' ? 'pointer' : 'default',
                      backgroundColor:
                        row.left && selected.get(`${hi}:${row.left.index}`)
                          ? 'var(--bg-selected)'
                          : row.left?.line.kind === 'deleted'
                            ? 'var(--diff-del-bg)'
                            : undefined,
                      color:
                        row.left?.line.kind === 'deleted'
                          ? 'var(--diff-del-ink)'
                          : 'var(--ink-primary)',
                    }}
                  >
                    <span className="w-10 shrink-0 select-none pr-2 text-right text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                      {row.left?.line.old_line ?? ''}
                    </span>
                    <span className="truncate pr-2">{row.left?.line.content ?? ''}</span>
                  </div>
                  <div
                    onClick={(e) => {
                      if (row.right?.line.kind === 'added') {
                        toggleLine(hi, row.right.index, e.shiftKey, hunk.lines);
                      }
                    }}
                    className="flex whitespace-pre overflow-hidden"
                    style={{
                      cursor: row.right?.line.kind === 'added' ? 'pointer' : 'default',
                      backgroundColor:
                        row.right && selected.get(`${hi}:${row.right.index}`)
                          ? 'var(--bg-selected)'
                          : row.right?.line.kind === 'added'
                            ? 'var(--diff-add-bg)'
                            : undefined,
                      color:
                        row.right?.line.kind === 'added'
                          ? 'var(--diff-add-ink)'
                          : 'var(--ink-primary)',
                    }}
                  >
                    <span className="w-10 shrink-0 select-none pr-2 text-right text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                      {row.right?.line.new_line ?? ''}
                    </span>
                    <span className="truncate pr-2">{row.right?.line.content ?? ''}</span>
                  </div>
                </div>
              ))
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
