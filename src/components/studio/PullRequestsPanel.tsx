import { useCallback, useEffect, useState } from 'react';
import {
  CheckCircle2,
  Clock,
  ExternalLink,
  GitPullRequest,
  GitPullRequestDraft,
  Plus,
  RefreshCw,
  XCircle,
} from 'lucide-react';
import type { BranchInfo, PullRequestSummary } from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';

interface PullRequestsPanelProps {
  localRepoId: string;
  hasLinkedRemote: boolean;
  currentBranch: string | null;
  defaultBranch: string;
  branches: BranchInfo[];
  onCheckedOut: () => Promise<void>;
  onNotify: (msg: string) => void;
}

export function PullRequestsPanel({
  localRepoId,
  hasLinkedRemote,
  currentBranch,
  defaultBranch,
  branches,
  onCheckedOut,
  onNotify,
}: PullRequestsPanelProps) {
  const [stateFilter, setStateFilter] = useState<'open' | 'closed' | 'all'>('open');
  const [prs, setPrs] = useState<PullRequestSummary[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showCreate, setShowCreate] = useState(false);
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [head, setHead] = useState(currentBranch ?? '');
  const [base, setBase] = useState(defaultBranch || 'main');
  const [draft, setDraft] = useState(false);
  const [busy, setBusy] = useState(false);

  const loadPrs = useCallback(async () => {
    if (!hasLinkedRemote) return;
    setLoading(true);
    setError(null);
    try {
      const list = await getTransport().studioListPullRequests(localRepoId, stateFilter);
      setPrs(list);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [hasLinkedRemote, localRepoId, stateFilter]);

  useEffect(() => {
    loadPrs();
  }, [loadPrs]);

  useEffect(() => {
    if (currentBranch) setHead(currentBranch);
  }, [currentBranch]);

  const handleCheckout = async (pr: PullRequestSummary) => {
    setBusy(true);
    try {
      const msg = await getTransport().studioCheckoutPullRequest(
        localRepoId,
        pr.number,
        `pr-${pr.number}`
      );
      onNotify(msg);
      await onCheckedOut();
    } catch (e) {
      onNotify(`检出 PR 失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleCreate = async () => {
    if (!title.trim() || !head.trim() || !base.trim()) return;
    setBusy(true);
    try {
      const created = await getTransport().studioCreatePullRequest(localRepoId, {
        title: title.trim(),
        body: body.trim() || null,
        head: head.trim(),
        base: base.trim(),
        draft,
      });
      onNotify(`已创建 PR #${created.number}`);
      setShowCreate(false);
      setTitle('');
      setBody('');
      await loadPrs();
    } catch (e) {
      onNotify(`创建 PR 失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  if (!hasLinkedRemote) {
    return (
      <div className="flex flex-1 items-center justify-center p-6 text-[13px]" style={{ color: 'var(--ink-muted)' }}>
        当前仓库尚未关联 GitHub 远程仓库，请先发布或同步账号后再管理 Pull Requests。
      </div>
    );
  }

  const localBranches = branches.filter((b) => !b.is_remote);

  return (
    <div className="flex-1 overflow-y-auto p-4 space-y-4" style={{ backgroundColor: 'var(--bg-canvas)' }}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1 rounded-full border p-0.5 text-[12px]" style={{ borderColor: 'var(--border-subtle)', backgroundColor: 'var(--bg-surface)' }}>
          {(['open', 'closed', 'all'] as const).map((st) => (
            <button
              key={st}
              type="button"
              onClick={() => setStateFilter(st)}
              className="m3-transition rounded-full px-3 py-1 font-medium"
              style={{
                backgroundColor: stateFilter === st ? 'var(--bg-selected)' : 'transparent',
                color: stateFilter === st ? 'var(--ink-on-selected)' : 'var(--ink-secondary)',
              }}
            >
              {st === 'open' ? 'Open' : st === 'closed' ? 'Closed' : '全部'}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setShowCreate((v) => !v)}
            className="m3-btn-primary px-3.5 py-1.5 text-[12px]"
          >
            <Plus className="h-3.5 w-3.5" />
            新建 PR
          </button>
          <button
            type="button"
            onClick={loadPrs}
            className="m3-btn-outlined h-8 w-8"
            title="刷新 PR 列表"
          >
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {showCreate && (
        <section
          className="rounded-2xl border p-5 space-y-3"
          style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
        >
          <div className="text-[13px] font-semibold">创建 Pull Request</div>
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="PR 标题"
            className="m3-input w-full px-3 py-1.5 text-[14px]"
          />
          <textarea
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder="变更说明（可选）"
            rows={3}
            className="m3-input w-full px-3 py-1.5 text-[12px]"
          />
          <div className="flex flex-wrap items-center gap-2 text-[12px]">
            <select
              value={head}
              onChange={(e) => setHead(e.target.value)}
              className="m3-input font-mono-num px-2.5 py-1"
            >
              {localBranches.map((b) => (
                <option key={`head-${b.name}`} value={b.name}>
                  {b.name}
                </option>
              ))}
            </select>
            <span>→</span>
            <input
              type="text"
              value={base}
              onChange={(e) => setBase(e.target.value)}
              placeholder="目标分支"
              className="m3-input font-mono-num w-36 px-2.5 py-1"
            />
            <label className="ml-2 inline-flex items-center gap-1.5 text-[12px]">
              <input
                type="checkbox"
                checked={draft}
                onChange={(e) => setDraft(e.target.checked)}
              />
              Draft PR
            </label>
            <button
              type="button"
              disabled={busy || !title.trim()}
              onClick={handleCreate}
              className="m3-btn-primary ml-auto px-4 py-1.5"
            >
              提交 PR
            </button>
          </div>
        </section>
      )}

      {loading ? (
        <div className="py-10 text-center text-[14px]" style={{ color: 'var(--ink-muted)' }}>
          正在拉取 Pull Requests...
        </div>
      ) : error ? (
        <div className="rounded border p-3 text-[12px]" style={{ borderColor: 'var(--status-danger)', color: 'var(--status-danger)' }}>
          {error}
        </div>
      ) : prs.length === 0 ? (
        <div className="py-10 text-center text-[14px]" style={{ color: 'var(--ink-muted)' }}>
          当前筛选下没有 Pull Request
        </div>
      ) : (
        <div
          className="divide-y overflow-hidden rounded-2xl border"
          style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
        >
          {prs.map((pr) => (
            <div key={pr.number} className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-[12px]">
              <div className="min-w-0 flex-1 space-y-0.5">
                <div className="flex items-center gap-2">
                  {pr.draft ? (
                    <GitPullRequestDraft className="h-4 w-4 shrink-0" style={{ color: 'var(--ink-muted)' }} />
                  ) : (
                    <GitPullRequest className="h-4 w-4 shrink-0" style={{ color: pr.state === 'open' ? 'var(--status-sync)' : 'var(--ink-muted)' }} />
                  )}
                  <span className="font-semibold truncate">
                    #{pr.number} {pr.title}
                  </span>
                  {pr.check_state === 'success' && (
                    <span title="CI 通过" className="inline-flex">
                      <CheckCircle2 className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--status-sync)' }} />
                    </span>
                  )}
                  {pr.check_state === 'failure' && (
                    <span title="CI 失败" className="inline-flex">
                      <XCircle className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--status-danger)' }} />
                    </span>
                  )}
                  {pr.check_state === 'pending' && (
                    <span title="CI 运行中" className="inline-flex">
                      <Clock className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--status-dirty)' }} />
                    </span>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2 font-mono-num text-[12px]" style={{ color: 'var(--ink-muted)' }}>
                  <span>@{pr.author_login}</span>
                  <span>
                    {pr.head_ref} → {pr.base_ref}
                  </span>
                  {pr.comments !== null && <span>{pr.comments} 评论</span>}
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-2">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => handleCheckout(pr)}
                  className="m3-btn-outlined px-3 py-1 text-[12px]"
                >
                  检出本地
                </button>
                <a
                  href={pr.html_url}
                  target="_blank"
                  rel="noreferrer"
                  className="m3-btn-ghost h-8 w-8"
                  title="在 GitHub 打开"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                </a>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
