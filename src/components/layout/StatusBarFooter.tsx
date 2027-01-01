import { Activity, GitCommitHorizontal, Sparkles, Users } from 'lucide-react';
import type { GlobalGitIdentity } from '../../types/models';

interface StatusBarFooterProps {
  globalIdentity: GlobalGitIdentity;
  accountCount: number;
  repoCount: number;
  autoWatchEnabled: boolean;
  shortcutPrefix?: '⌘' | 'Ctrl+';
  appVersion?: string;
  availableUpdateVersion?: string | null;
  onOpenUpdate?: () => void;
  onOpenUsers: () => void;
  onOpenSettings: () => void;
}

export function StatusBarFooter({
  globalIdentity,
  accountCount,
  repoCount,
  autoWatchEnabled,
  shortcutPrefix = '⌘',
  appVersion = '0.1.0',
  availableUpdateVersion = null,
  onOpenUpdate,
  onOpenUsers,
  onOpenSettings,
}: StatusBarFooterProps) {
  const authorText = globalIdentity.user_name
    ? `${globalIdentity.user_name}${globalIdentity.user_email ? ` <${globalIdentity.user_email}>` : ''}`
    : '未设置全局 Git 身份';

  return (
    <footer
      className="flex h-[32px] shrink-0 items-center justify-between gap-5 px-5 text-[12px] select-none"
      style={{
        backgroundColor: 'transparent',
        color: 'var(--text-subtle)',
      }}
    >
      <div className="flex min-w-0 items-center gap-4">
        <button
          type="button"
          onClick={onOpenUsers}
          className="inline-flex min-w-0 items-center gap-1.5 truncate transition-colors hover:text-[var(--text-primary)]"
        >
          <GitCommitHorizontal className="h-3.5 w-3.5 shrink-0" />
          <span className="font-mono-num truncate">{authorText}</span>
        </button>

        <button
          type="button"
          onClick={onOpenUsers}
          className="hidden items-center gap-1.5 transition-colors hover:text-[var(--text-primary)] sm:inline-flex"
        >
          <Users className="h-3.5 w-3.5 shrink-0" />
          <span>{accountCount} 账号</span>
        </button>

        <span className="hidden items-center gap-1 md:inline-flex">
          {repoCount} 仓库
        </span>
      </div>

      <div className="flex shrink-0 items-center gap-4">
        {availableUpdateVersion && onOpenUpdate ? (
          <button
            type="button"
            onClick={onOpenUpdate}
            className="inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 font-medium transition-opacity hover:opacity-85"
            style={{
              backgroundColor: 'var(--accent-soft)',
              color: 'var(--primary)',
            }}
          >
            <Sparkles className="h-3 w-3" />
            <span>发现新版本 v{availableUpdateVersion}</span>
          </button>
        ) : onOpenUpdate ? (
          <button
            type="button"
            onClick={onOpenUpdate}
            className="font-mono-num hidden transition-colors hover:text-[var(--text-primary)] sm:inline"
            title="点击检查软件更新"
          >
            v{appVersion}
          </button>
        ) : null}

        <button
          type="button"
          onClick={onOpenSettings}
          className="inline-flex items-center gap-1.5 transition-colors hover:text-[var(--text-primary)]"
        >
          <Activity
            className="h-3.5 w-3.5"
            style={{ color: autoWatchEnabled ? 'var(--success)' : 'var(--text-subtle)' }}
          />
          <span>{autoWatchEnabled ? '后台巡检中' : '巡检已暂停'}</span>
        </button>
        <span className="hidden lg:inline">
          {shortcutPrefix}K 命令 · {shortcutPrefix}, 设置 · {shortcutPrefix}B 侧栏
        </span>
      </div>
    </footer>
  );
}
