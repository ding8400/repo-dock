import { useState } from 'react';
import { AlertTriangle, CheckCircle2, ShieldAlert } from 'lucide-react';
import type { BatchPreflightReport } from '../../types/models';
import { Badge, Button, DialogShell, TextInput } from '../ui';

interface BatchPreflightModalProps {
  report: BatchPreflightReport;
  onCancel: () => void;
  onConfirm: (allowedTargetIds: string[]) => void;
}

export function BatchPreflightModal({
  report,
  onCancel,
  onConfirm,
}: BatchPreflightModalProps) {
  const [confirmText, setConfirmText] = useState('');
  const needPhrase = report.requires_confirmation_phrase;
  const runnableIds = report.items
    .filter((i) => i.risk_level !== 'blocked')
    .map((i) => i.target_id);
  const canConfirm =
    runnableIds.length > 0 &&
    (!needPhrase || confirmText.trim().toUpperCase() === needPhrase);

  return (
    <DialogShell
      ariaLabel="批量操作预检确认"
      title={`预检报告：${report.operation_label}（${report.total_count} 项）`}
      icon={
        report.is_high_risk ? (
          <ShieldAlert className="h-4 w-4 shrink-0" style={{ color: 'var(--danger)' }} />
        ) : (
          <AlertTriangle className="h-4 w-4 shrink-0" style={{ color: 'var(--warning)' }} />
        )
      }
      maxWidthClass="max-w-2xl"
      closeAriaLabel="关闭预检弹窗"
      onClose={onCancel}
      footer={
        <>
          <Button variant="secondary" onClick={onCancel}>
            取消
          </Button>
          <Button
            variant={report.is_high_risk ? 'danger' : 'primary'}
            disabled={!canConfirm}
            onClick={() => onConfirm(runnableIds)}
            style={
              report.is_high_risk && canConfirm
                ? { backgroundColor: 'var(--danger)', color: '#fff' }
                : undefined
            }
          >
            确认执行（{runnableIds.length} 项）
          </Button>
        </>
      }
    >
      <div className="space-y-4 py-1">
        <div className="flex items-center gap-2">
          <Badge tone="success" mono>安全 {report.safe_count}</Badge>
          <Badge tone="warning" mono>警告 {report.warning_count}</Badge>
          <Badge tone="danger" mono>阻断 {report.blocked_count}</Badge>
        </div>

        <div className="space-y-2">
          {report.items.map((item) => (
            <div
              key={item.target_id}
              className="flex items-start justify-between gap-3 rounded-[12px] px-4 py-3 text-[12px]"
              style={{ backgroundColor: 'var(--surface-row)' }}
            >
              <div className="min-w-0">
                <div className="flex items-center gap-2 text-[14px] font-medium">
                  {item.risk_level === 'safe' && (
                    <CheckCircle2 className="h-4 w-4 shrink-0" style={{ color: 'var(--success)' }} />
                  )}
                  {item.risk_level === 'warning' && (
                    <AlertTriangle className="h-4 w-4 shrink-0" style={{ color: 'var(--warning)' }} />
                  )}
                  {item.risk_level === 'blocked' && (
                    <ShieldAlert className="h-4 w-4 shrink-0" style={{ color: 'var(--danger)' }} />
                  )}
                  <span>{item.target_label}</span>
                </div>
                {item.path && (
                  <div
                    className="font-mono-num mt-0.5 truncate pl-6 text-[12px]"
                    style={{ color: 'var(--text-subtle)' }}
                  >
                    {item.path}
                  </div>
                )}
                {item.reasons.length > 0 && (
                  <div
                    className="mt-1 pl-6 text-[12px]"
                    style={{
                      color:
                        item.risk_level === 'blocked'
                          ? 'var(--danger)'
                          : 'var(--warning)',
                    }}
                  >
                    {item.reasons.join(' · ')}
                  </div>
                )}
              </div>
              <div
                className="font-mono-num shrink-0 text-right text-[12px]"
                style={{ color: 'var(--text-subtle)' }}
              >
                {item.dirty_files > 0 && <div>{item.dirty_files} 变更</div>}
                {item.unpushed_commits > 0 && <div>↑{item.unpushed_commits} 未推</div>}
              </div>
            </div>
          ))}
        </div>

        {needPhrase && (
          <div
            className="space-y-2.5 rounded-[12px] p-4 text-[12px]"
            style={{ backgroundColor: 'var(--danger-soft)' }}
          >
            <div style={{ color: 'var(--danger)' }} className="font-medium">
              高风险确认：请输入 <span className="font-mono-num font-bold">{needPhrase}</span> 以执行该操作。
            </div>
            <TextInput
              type="text"
              mono
              elevated
              aria-label="输入确认口令"
              value={confirmText}
              onChange={(e) => setConfirmText(e.target.value)}
              placeholder={`输入 ${needPhrase}`}
              className="w-full"
            />
          </div>
        )}
      </div>
    </DialogShell>
  );
}
