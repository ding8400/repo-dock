import {
  CheckCircle2,
  Download,
  ExternalLink,
  RefreshCw,
  Sparkles,
} from 'lucide-react';
import type { UpdateCheckResult } from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { Badge, Button, DialogShell } from '../ui';

interface UpdateCheckModalProps {
  currentVersion: string;
  checking: boolean;
  result: UpdateCheckResult | null;
  error: string | null;
  ignoredVersion: string | null;
  onCheckAgain: () => void;
  onIgnoreVersion: (version: string) => void;
  onClose: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes <= 0) return '';
  const mb = bytes / (1024 * 1024);
  if (mb >= 1) return `${mb.toFixed(1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

export function UpdateCheckModal({
  currentVersion,
  checking,
  result,
  error,
  ignoredVersion,
  onCheckAgain,
  onIgnoreVersion,
  onClose,
}: UpdateCheckModalProps) {
  const isAvailable = result?.status === 'update_available' && result.latest_version;
  const downloadUrl = result?.matched_asset?.download_url ?? result?.release_url ?? null;

  const handleOpen = async (url: string) => {
    try {
      await getTransport().openExternalUrl(url);
    } catch {
      // ignore
    }
  };

  return (
    <DialogShell
      ariaLabel="检查软件更新"
      title="软件更新"
      icon={<Sparkles className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      maxWidthClass="max-w-lg"
      closeAriaLabel="关闭更新窗口"
      onClose={onClose}
      footer={
        <>
          <Button
            variant="secondary"
            disabled={checking}
            leftIcon={<RefreshCw className={checking ? 'h-4 w-4 animate-spin' : 'h-4 w-4'} />}
            onClick={onCheckAgain}
          >
            {checking ? '检查中...' : '重新检查'}
          </Button>
          {isAvailable && result?.latest_version && ignoredVersion !== result.latest_version && (
            <Button
              variant="ghost"
              onClick={() => {
                onIgnoreVersion(result.latest_version!);
                onClose();
              }}
            >
              忽略此版本
            </Button>
          )}
          {isAvailable && downloadUrl ? (
            <Button
              variant="primary"
              leftIcon={<Download className="h-4 w-4" />}
              onClick={() => handleOpen(downloadUrl)}
            >
              下载更新
            </Button>
          ) : (
            <Button variant="primary" onClick={onClose}>
              完成
            </Button>
          )}
        </>
      }
    >
      <div className="space-y-4 py-1">
        <div
          className="flex flex-wrap items-center justify-between gap-3 rounded-[12px] p-4"
          style={{ backgroundColor: 'var(--surface-row)' }}
        >
          <div>
            <div className="rd-meta">当前版本</div>
            <div className="font-mono-num mt-0.5 text-[15px] font-semibold">
              v{result?.current_version ?? currentVersion}
            </div>
          </div>

          {result?.latest_version && (
            <div className="text-right">
              <div className="rd-meta">最新版本</div>
              <div className="mt-0.5 flex items-center justify-end gap-2">
                <Badge tone={isAvailable ? 'accent' : 'success'} mono className="font-medium">
                  v{result.latest_version}
                </Badge>
              </div>
            </div>
          )}
        </div>

        {checking && (
          <div className="rd-body flex items-center gap-2 py-4" style={{ color: 'var(--text-subtle)' }}>
            <RefreshCw className="h-4 w-4 animate-spin" style={{ color: 'var(--primary)' }} />
            <span>正在向 GitHub Releases 查询最新版本信息...</span>
          </div>
        )}

        {!checking && error && (
          <div
            className="rounded-[12px] px-4 py-3 text-[12px] leading-[1.5]"
            style={{
              backgroundColor: 'var(--danger-soft)',
              color: 'var(--danger)',
            }}
          >
            检查更新失败：{error}
          </div>
        )}

        {!checking && !error && result && !isAvailable && (
          <div
            className="flex items-start gap-2.5 rounded-[12px] px-4 py-3.5 text-[14px]"
            style={{
              backgroundColor: 'var(--success-soft)',
              color: 'var(--success)',
            }}
          >
            <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
            <div>
              <div className="font-medium">{result.message}</div>
              {result.release_url && (
                <button
                  type="button"
                  onClick={() => handleOpen(result.release_url!)}
                  className="mt-1 inline-flex items-center gap-1 text-[12px] underline"
                >
                  查看 GitHub Releases 页面
                  <ExternalLink className="h-3 w-3" />
                </button>
              )}
            </div>
          </div>
        )}

        {!checking && !error && isAvailable && result && (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="rd-heading">{result.release_name ?? `RepoDock v${result.latest_version}`}</span>
              {result.published_at && (
                <span className="rd-meta font-mono-num">
                  {new Date(result.published_at).toLocaleDateString('zh-CN')}
                </span>
              )}
            </div>

            {result.matched_asset && (
              <div
                className="flex items-center justify-between gap-3 rounded-[12px] px-4 py-3 text-[12px]"
                style={{ backgroundColor: 'var(--accent-soft)' }}
              >
                <div className="min-w-0">
                  <div className="font-medium" style={{ color: 'var(--primary)' }}>
                    已匹配当前平台安装包
                  </div>
                  <div className="font-mono-num mt-0.5 truncate" style={{ color: 'var(--text-primary)' }}>
                    {result.matched_asset.name}
                  </div>
                </div>
                {result.matched_asset.size_bytes > 0 && (
                  <span className="font-mono-num shrink-0" style={{ color: 'var(--text-muted)' }}>
                    {formatBytes(result.matched_asset.size_bytes)}
                  </span>
                )}
              </div>
            )}

            {result.release_notes && (
              <div
                className="max-h-48 overflow-y-auto whitespace-pre-wrap rounded-[12px] p-4 text-[12px] leading-[1.6]"
                style={{
                  backgroundColor: 'var(--surface-row)',
                  color: 'var(--text-muted)',
                }}
              >
                {result.release_notes}
              </div>
            )}

            {result.release_url && (
              <button
                type="button"
                onClick={() => handleOpen(result.release_url!)}
                className="inline-flex items-center gap-1.5 text-[12px] font-medium hover:underline"
                style={{ color: 'var(--primary)' }}
              >
                在浏览器中查看完整更新日志
                <ExternalLink className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        )}
      </div>
    </DialogShell>
  );
}
