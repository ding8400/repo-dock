import { useEffect, useState } from 'react';
import { AlertTriangle, CheckCircle2 } from 'lucide-react';
import type {
  ConflictChoice,
  ConflictResolutionStrategy,
  ConflictedFileDetail,
} from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';

interface ConflictResolverPanelProps {
  localRepoId: string;
  filePath: string;
  onResolve: (filePath: string, strategy: ConflictResolutionStrategy) => Promise<void>;
}

const CHOICE_OPTIONS: { value: ConflictChoice; label: string }[] = [
  { value: 'ours', label: '接受己方 (Ours)' },
  { value: 'theirs', label: '接受对方 (Theirs)' },
  { value: 'both_ours_first', label: '保留双方 (己方在前)' },
  { value: 'both_theirs_first', label: '保留双方 (对方在前)' },
];

export function ConflictResolverPanel({
  localRepoId,
  filePath,
  onResolve,
}: ConflictResolverPanelProps) {
  const [detail, setDetail] = useState<ConflictedFileDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [choices, setChoices] = useState<Record<number, ConflictChoice>>({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setChoices({});
    getTransport()
      .studioInspectConflict(localRepoId, filePath)
      .then((res) => {
        if (!cancelled) setDetail(res);
      })
      .catch(() => {
        if (!cancelled) setDetail(null);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [localRepoId, filePath]);

  const runStrategy = async (strategy: ConflictResolutionStrategy) => {
    setBusy(true);
    try {
      await onResolve(filePath, strategy);
    } finally {
      setBusy(false);
    }
  };

  if (loading) {
    return (
      <div className="flex flex-1 items-center justify-center text-[14px]" style={{ color: 'var(--ink-muted)' }}>
        正在解析冲突标记...
      </div>
    );
  }

  const hunks = detail?.hunks ?? [];
  const allDecided = hunks.length > 0 && hunks.every((h) => choices[h.index] !== undefined);

  return (
    <div className="flex flex-1 flex-col overflow-hidden" style={{ backgroundColor: 'var(--bg-canvas)' }}>
      {/* Header */}
      <div
        className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b px-4 py-2.5"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center gap-2 min-w-0">
          <AlertTriangle className="h-4 w-4 shrink-0" style={{ color: 'var(--status-danger)' }} />
          <span className="font-mono-num truncate text-[14px] font-semibold">{filePath}</span>
          <span
            className="rounded px-1.5 py-0.5 text-[12px] font-medium"
            style={{ backgroundColor: 'var(--status-danger-bg)', color: 'var(--status-danger)' }}
          >
            冲突 {hunks.length > 0 ? `(${hunks.length} 块)` : ''}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            disabled={busy}
            onClick={() => runStrategy({ strategy: 'accept_ours' })}
            className="m3-btn-outlined px-2.5 py-1 text-[12px] disabled:opacity-45"
          >
            整文件接受己方
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => runStrategy({ strategy: 'accept_theirs' })}
            className="m3-btn-outlined px-2.5 py-1 text-[12px] disabled:opacity-45"
          >
            整文件接受对方
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => runStrategy({ strategy: 'mark_resolved' })}
            className="m3-btn-outlined px-2.5 py-1 text-[12px] disabled:opacity-45"
          >
            标记已解决
          </button>
          {hunks.length > 0 && (
            <button
              type="button"
              disabled={busy || !allDecided}
              onClick={() =>
                runStrategy({
                  strategy: 'resolve_hunks',
                  decisions: hunks.map((h) => ({
                    hunk_index: h.index,
                    choice: choices[h.index],
                  })),
                })
              }
              className="m3-btn-primary px-3 py-1 text-[12px]"
            >
              <CheckCircle2 className="h-3.5 w-3.5" />
              应用并暂存
            </button>
          )}
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {detail?.raw_notice && (
          <div
            className="rounded-md border px-3 py-2 text-[12px]"
            style={{
              backgroundColor: 'var(--bg-surface)',
              borderColor: 'var(--border-subtle)',
              color: 'var(--ink-secondary)',
            }}
          >
            {detail.raw_notice}
          </div>
        )}

        {hunks.map((hunk) => {
          const picked = choices[hunk.index];
          return (
            <section
              key={hunk.index}
              className="overflow-hidden rounded-2xl border"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
            >
              <div
                className="flex flex-wrap items-center justify-between gap-2 border-b px-3 py-2 text-[12px]"
                style={{ borderColor: 'var(--border-subtle)', backgroundColor: 'var(--bg-canvas)' }}
              >
                <span className="font-mono-num font-semibold">
                  冲突块 #{hunk.index + 1} · L{hunk.start_line}–L{hunk.end_line}
                </span>
                <div className="flex flex-wrap gap-1">
                  {CHOICE_OPTIONS.map((opt) => {
                    const active = picked === opt.value;
                    return (
                      <button
                        key={opt.value}
                        type="button"
                        onClick={() =>
                          setChoices((prev) => ({ ...prev, [hunk.index]: opt.value }))
                        }
                        className="m3-transition rounded-full border px-2.5 py-0.5 text-[12px] font-medium"
                        style={{
                          borderColor: active ? 'var(--accent-ink)' : 'var(--border-subtle)',
                          backgroundColor: active ? 'var(--bg-selected)' : 'var(--bg-surface)',
                          color: active ? 'var(--ink-on-selected)' : 'var(--ink-secondary)',
                        }}
                      >
                        {opt.label}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="grid grid-cols-1 divide-y md:grid-cols-2 md:divide-x md:divide-y-0" style={{ borderColor: 'var(--border-subtle)' }}>
                <div className="p-2.5">
                  <div className="mb-1 text-[12px] font-semibold uppercase tracking-wide" style={{ color: 'var(--accent-ink)' }}>
                    己方 · {hunk.ours_label}
                  </div>
                  <pre className="font-mono-num whitespace-pre-wrap rounded p-2 text-[12px]" style={{ backgroundColor: 'var(--bg-canvas)' }}>
                    {hunk.ours_lines.length > 0 ? hunk.ours_lines.join('\n') : '(空)'}
                  </pre>
                </div>
                <div className="p-2.5">
                  <div className="mb-1 text-[12px] font-semibold uppercase tracking-wide" style={{ color: 'var(--status-dirty)' }}>
                    对方 · {hunk.theirs_label}
                  </div>
                  <pre className="font-mono-num whitespace-pre-wrap rounded p-2 text-[12px]" style={{ backgroundColor: 'var(--bg-canvas)' }}>
                    {hunk.theirs_lines.length > 0 ? hunk.theirs_lines.join('\n') : '(空)'}
                  </pre>
                </div>
              </div>

              {hunk.base_lines && hunk.base_lines.length > 0 && (
                <div className="border-t p-2.5" style={{ borderColor: 'var(--border-subtle)' }}>
                  <div className="mb-1 text-[12px] font-semibold uppercase tracking-wide" style={{ color: 'var(--ink-muted)' }}>
                    共同祖先 (Diff3 Base)
                  </div>
                  <pre className="font-mono-num whitespace-pre-wrap rounded p-2 text-[12px]" style={{ backgroundColor: 'var(--bg-canvas)', color: 'var(--ink-muted)' }}>
                    {hunk.base_lines.join('\n')}
                  </pre>
                </div>
              )}
            </section>
          );
        })}
      </div>
    </div>
  );
}
