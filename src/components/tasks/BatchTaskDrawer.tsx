import { useEffect, useState } from 'react';
import {
  AlertCircle,
  CheckCircle2,
  Loader2,
  RotateCcw,
  StopCircle,
} from 'lucide-react';
import type { BatchJob, BatchJobDetail } from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { Button, DrawerShell } from '../ui';

interface BatchTaskDrawerProps {
  open: boolean;
  jobs: BatchJob[];
  selectedJobId: string | null;
  onSelectJob: (id: string) => void;
  onClose: () => void;
  onRefreshJobs: () => void;
}

const STATUS_LABEL: Record<string, string> = {
  queued: '排队中',
  running: '执行中',
  completed: '已完成',
  partial_success: '部分成功',
  failed: '失败',
  cancelled: '已取消',
  interrupted: '中断',
};

export function BatchTaskDrawer({
  open,
  jobs,
  selectedJobId,
  onSelectJob,
  onClose,
  onRefreshJobs,
}: BatchTaskDrawerProps) {
  const [detail, setDetail] = useState<BatchJobDetail | null>(null);

  useEffect(() => {
    if (!open) return;
    const id = selectedJobId ?? jobs[0]?.id ?? null;
    if (!id) {
      setDetail(null);
      return;
    }
    let cancelled = false;
    getTransport()
      .getBatchJobDetail(id)
      .then((d) => {
        if (!cancelled) setDetail(d);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [open, selectedJobId, jobs]);

  if (!open) return null;

  const activeJobId = selectedJobId ?? jobs[0]?.id ?? null;

  const handleCancel = async (id: string) => {
    await getTransport().cancelBatchJob(id);
    onRefreshJobs();
  };

  const handleRetry = async (id: string) => {
    const newId = await getTransport().retryFailedBatchJob(id);
    onRefreshJobs();
    onSelectJob(newId);
  };

  return (
    <DrawerShell
      ariaLabel="批量任务中心"
      widthClass="w-[420px]"
      closeAriaLabel="关闭任务中心"
      header={<h2 className="rd-heading">批量任务中心</h2>}
      onClose={onClose}
    >
      <div className="flex flex-1 flex-col overflow-hidden">
        {/* Job list */}
        <div className="max-h-60 overflow-y-auto px-3 pb-3 space-y-1.5">
          {jobs.length === 0 ? (
            <div className="p-6 text-center text-[12px]" style={{ color: 'var(--ink-muted)' }}>
              暂无批量任务记录
            </div>
          ) : (
            jobs.map((job) => {
              const selected = job.id === activeJobId;
              const pct =
                job.total_items > 0
                  ? Math.round(
                      ((job.succeeded_items +
                        job.failed_items +
                        job.skipped_items +
                        job.cancelled_items) /
                        job.total_items) *
                        100
                    )
                  : 100;
              return (
                <button
                  key={job.id}
                  type="button"
                  onClick={() => onSelectJob(job.id)}
                  className="w-full rounded-[10px] px-4 py-3 text-left transition-colors hover:bg-[var(--surface-row-hover)]"
                  style={{
                    backgroundColor: selected ? 'var(--accent-soft)' : 'var(--surface-row)',
                  }}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-[14px] font-medium">
                      {job.label}
                    </span>
                    <span
                      className="font-mono-num text-[12px]"
                      style={{
                        color:
                          job.status === 'failed'
                            ? 'var(--status-danger)'
                            : job.status === 'partial_success'
                              ? 'var(--status-dirty)'
                              : job.status === 'completed'
                                ? 'var(--status-clean)'
                                : 'var(--accent)',
                      }}
                    >
                      {STATUS_LABEL[job.status] ?? job.status}
                    </span>
                  </div>
                  <div
                    className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full"
                    style={{ backgroundColor: 'var(--bg-hover)' }}
                  >
                    <div
                      className={
                        job.status === 'running'
                          ? 'h-full m3-energy-bar transition-[width] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)]'
                          : 'h-full transition-[width] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)]'
                      }
                      style={{
                        width: `${pct}%`,
                        backgroundColor:
                          job.status === 'running'
                            ? undefined
                            : job.failed_items > 0
                              ? 'var(--warning)'
                              : 'var(--primary)',
                      }}
                    />
                  </div>
                  <div
                    className="font-mono-num mt-1 flex items-center justify-between text-[12px]"
                    style={{ color: 'var(--ink-muted)' }}
                  >
                    <span>
                      成功 {job.succeeded_items} / 失败 {job.failed_items} / 跳过 {job.skipped_items}
                    </span>
                    <span>共 {job.total_items}</span>
                  </div>
                </button>
              );
            })
          )}
        </div>

        {/* Selected job detail */}
        {detail && (
          <div className="flex flex-1 flex-col overflow-hidden">
            <div className="flex items-center justify-between px-5 py-2.5">
              <span className="text-[12px] font-medium">子项执行明细</span>
              <div className="flex items-center gap-1.5">
                {(detail.job.status === 'running' || detail.job.status === 'queued') && (
                  <Button
                    variant="secondary"
                    size="sm"
                    leftIcon={<StopCircle className="h-3.5 w-3.5" />}
                    onClick={() => handleCancel(detail.job.id)}
                  >
                    取消
                  </Button>
                )}
                {(detail.job.failed_items > 0 || detail.job.cancelled_items > 0) &&
                  detail.job.status !== 'running' && (
                    <Button
                      variant="primary"
                      size="sm"
                      leftIcon={<RotateCcw className="h-3.5 w-3.5" />}
                      onClick={() => handleRetry(detail.job.id)}
                    >
                      重试失败项
                    </Button>
                  )}
              </div>
            </div>

            <div className="flex-1 overflow-y-auto px-3 pb-4 space-y-1.5">
              {detail.items.map((item) => (
                <div key={item.id} className="rounded-[10px] px-3.5 py-2.5 text-[12px]" style={{ backgroundColor: 'var(--surface-row)' }}>
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex items-center gap-1.5 font-medium truncate">
                      {item.status === 'succeeded' && (
                        <CheckCircle2 className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--status-clean)' }} />
                      )}
                      {item.status === 'failed' && (
                        <AlertCircle className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--status-danger)' }} />
                      )}
                      {item.status === 'running' && (
                        <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin" style={{ color: 'var(--accent)' }} />
                      )}
                      <span className="truncate">{item.target_label}</span>
                    </span>
                    <span
                      className="font-mono-num text-[12px]"
                      style={{ color: 'var(--ink-muted)' }}
                    >
                      {item.status}
                    </span>
                  </div>
                  {item.error_message && (
                    <div
                      className="mt-0.5 pl-5 text-[12px] break-all"
                      style={{ color: 'var(--status-danger)' }}
                    >
                      {item.error_message}
                    </div>
                  )}
                  {!item.error_message && item.detail && (
                    <div
                      className="mt-0.5 pl-5 text-[12px] break-all"
                      style={{ color: 'var(--ink-muted)' }}
                    >
                      {item.detail}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </DrawerShell>
  );
}
