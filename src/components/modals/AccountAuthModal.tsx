import { useEffect, useState } from 'react';
import {
  CheckCircle2,
  KeyRound,
  LogOut,
  RefreshCw,
  Terminal,
  UserCircle2,
} from 'lucide-react';
import type {
  Account,
  AccountSyncReport,
  DeviceFlowInitResponse,
  GhCliDetectedAccount,
} from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { Badge, Button, DialogShell, FieldLabel, IconButton, TextInput } from '../ui';

interface AccountAuthModalProps {
  accounts: Account[];
  onClose: () => void;
  onChanged: (message?: string) => void;
}

export function AccountAuthModal({
  accounts,
  onClose,
  onChanged,
}: AccountAuthModalProps) {
  const [tab, setTab] = useState<'pat' | 'gh' | 'device'>('pat');
  const [host, setHost] = useState('github.com');
  const [token, setToken] = useState('');
  const [clientId, setClientId] = useState('');
  const [deviceInit, setDeviceInit] = useState<DeviceFlowInitResponse | null>(null);
  const [ghAccounts, setGhAccounts] = useState<GhCliDetectedAccount[]>([]);
  const [busy, setBusy] = useState(false);
  const [syncReport, setSyncReport] = useState<AccountSyncReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (tab === 'gh') {
      getTransport()
        .detectGhCliAccounts()
        .then(setGhAccounts)
        .catch(() => setGhAccounts([]));
    }
  }, [tab]);

  const handlePatLogin = async () => {
    if (!token.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const acc = await getTransport().loginGitHubPat(host.trim() || 'github.com', token.trim());
      setToken('');
      onChanged(`已登录 ${acc.login} (${acc.host})`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleImportGh = async (targetHost: string) => {
    setBusy(true);
    setError(null);
    try {
      const acc = await getTransport().importGhCliAccount(targetHost);
      onChanged(`已从 GitHub CLI 导入 ${acc.login} (${acc.host})`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleStartDeviceFlow = async () => {
    if (!clientId.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const init = await getTransport().startGitHubDeviceFlow(
        host.trim() || 'github.com',
        clientId.trim()
      );
      setDeviceInit(init);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handlePollDeviceFlow = async () => {
    if (!deviceInit) return;
    setBusy(true);
    setError(null);
    try {
      const res = await getTransport().pollGitHubDeviceFlow(
        host.trim() || 'github.com',
        clientId.trim(),
        deviceInit.device_code
      );
      if (res.status === 'complete') {
        setDeviceInit(null);
        onChanged(`已完成授权登录：${res.account.login}`);
      } else if (res.status === 'pending') {
        setError('等待浏览器确认授权，请完成授权后再点击检查状态。');
      } else if (res.status === 'slow_down') {
        setError(`请稍候 ${res.interval} 秒后再试。`);
      } else if (res.status === 'expired') {
        setDeviceInit(null);
        setError('授权码已过期，请重新发起。');
      } else if (res.status === 'access_denied') {
        setDeviceInit(null);
        setError('用户拒绝了授权请求。');
      } else {
        setError(res.message);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSync = async (accountId: string) => {
    setBusy(true);
    setError(null);
    try {
      const report = await getTransport().syncGitHubAccount(accountId);
      setSyncReport(report);
      onChanged(
        `同步完成：共 ${report.total_fetched} 个仓库（重命名 ${report.renamed_count}，转移 ${report.transferred_count}，远端已删 ${report.marked_deleted_count}）`
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleLogout = async (accountId: string) => {
    setBusy(true);
    try {
      await getTransport().logoutAccount(accountId);
      onChanged('已退出账号并清除系统钥匙串凭证');
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <DialogShell
      ariaLabel="GitHub 账号与凭证管理"
      title="GitHub 账号与凭证管理"
      icon={<UserCircle2 className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      maxWidthClass="max-w-2xl"
      closeAriaLabel="关闭账号管理"
      onClose={onClose}
      footer={
        <Button variant="secondary" onClick={onClose}>
          关闭
        </Button>
      }
    >
      <div className="space-y-5 py-1">
        {/* Existing accounts */}
        <section className="space-y-2.5">
          <div className="text-[12px] font-medium" style={{ color: 'var(--text-muted)' }}>
            已连接账号（令牌仅存系统钥匙串，不落 SQLite）
          </div>
          {accounts.length === 0 ? (
            <div
              className="rounded-[12px] px-4 py-4 text-[12px]"
              style={{
                backgroundColor: 'var(--surface-row)',
                color: 'var(--text-subtle)',
              }}
            >
              尚未连接任何 GitHub 账号。
            </div>
          ) : (
            <div className="space-y-2">
              {accounts.map((acc) => (
                <div
                  key={acc.id}
                  className="flex items-center justify-between gap-3 rounded-[12px] px-4 py-3 text-[12px]"
                  style={{ backgroundColor: 'var(--surface-row)' }}
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2 text-[14px] font-medium">
                      <span>{acc.login}</span>
                      <Badge mono>{acc.host}</Badge>
                    </div>
                    {acc.scopes.length > 0 && (
                      <div className="font-mono-num mt-0.5 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
                        scopes: {acc.scopes.join(', ')}
                      </div>
                    )}
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={busy}
                      leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
                      onClick={() => handleSync(acc.id)}
                      style={{ backgroundColor: 'var(--surface)' }}
                    >
                      同步仓库
                    </Button>
                    <IconButton
                      tone="danger"
                      disabled={busy}
                      onClick={() => handleLogout(acc.id)}
                      title="退出登录并清除钥匙串凭证"
                      aria-label={`退出登录 ${acc.login}`}
                    >
                      <LogOut className="h-4 w-4" />
                    </IconButton>
                  </div>
                </div>
              ))}
            </div>
          )}

          {syncReport && (
            <div
              className="flex items-center gap-2 rounded-[10px] px-3.5 py-2.5 text-[12px]"
              style={{
                backgroundColor: 'var(--success-soft)',
                color: 'var(--success)',
              }}
            >
              <CheckCircle2 className="h-4 w-4 shrink-0" />
              <span>
                同步 {syncReport.host}：获取 {syncReport.total_fetched} 仓
                {syncReport.used_fallback_rest ? '（REST 兼容模式）' : '（GraphQL）'}
                {syncReport.renamed_count > 0 ? `，重命名 ${syncReport.renamed_count}` : ''}
                {syncReport.transferred_count > 0 ? `，转移 ${syncReport.transferred_count}` : ''}
                {syncReport.marked_deleted_count > 0 ? `，远端已删 ${syncReport.marked_deleted_count}` : ''}
              </span>
            </div>
          )}
        </section>

        {/* Add account tabs */}
        <section
          className="space-y-4 rounded-[14px] p-4"
          style={{ backgroundColor: 'var(--surface-row)' }}
        >
          <div className="flex gap-2">
            {[
              { id: 'pat', label: 'PAT 访问令牌', icon: KeyRound },
              { id: 'gh', label: '导入 GitHub CLI (gh)', icon: Terminal },
              { id: 'device', label: 'OAuth Device Flow', icon: UserCircle2 },
            ].map((t) => {
              const Icon = t.icon;
              const active = tab === t.id;
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => {
                    setTab(t.id as typeof tab);
                    setError(null);
                  }}
                  className="rd-btn rd-btn-sm flex-1 py-2"
                  style={{
                    backgroundColor: active ? 'var(--accent-soft)' : 'var(--surface)',
                    color: active ? 'var(--primary)' : 'var(--text-muted)',
                  }}
                >
                  <Icon className="h-3.5 w-3.5" />
                  {t.label}
                </button>
              );
            })}
          </div>

          {tab === 'pat' && (
            <div className="space-y-3">
              <div className="grid grid-cols-3 gap-3">
                <div>
                  <FieldLabel>主机域名</FieldLabel>
                  <TextInput
                    type="text"
                    mono
                    elevated
                    value={host}
                    onChange={(e) => setHost(e.target.value)}
                    placeholder="github.com"
                    className="w-full"
                  />
                </div>
                <div className="col-span-2">
                  <FieldLabel>Personal Access Token (Classic 或 Fine-grained)</FieldLabel>
                  <TextInput
                    type="password"
                    mono
                    elevated
                    aria-label="Personal Access Token"
                    value={token}
                    onChange={(e) => setToken(e.target.value)}
                    placeholder="ghp_... 或 github_pat_..."
                    className="w-full"
                  />
                </div>
              </div>
              <div className="flex justify-end">
                <Button
                  variant="primary"
                  disabled={busy || !token.trim()}
                  onClick={handlePatLogin}
                >
                  {busy ? '验证中...' : '验证并连接账号'}
                </Button>
              </div>
            </div>
          )}

          {tab === 'gh' && (
            <div className="space-y-2.5 text-[12px]">
              {ghAccounts.length === 0 ? (
                <div style={{ color: 'var(--text-subtle)' }}>
                  未检测到本机 `gh auth status` 已登录账号。请先在终端执行 `gh auth login`，或手动输入域名导入：
                </div>
              ) : (
                <div className="space-y-2">
                  {ghAccounts.map((ga) => (
                    <div
                      key={`${ga.host}-${ga.login}`}
                      className="flex items-center justify-between rounded-[12px] px-4 py-2.5"
                      style={{ backgroundColor: 'var(--surface)' }}
                    >
                      <div>
                        <div className="text-[14px] font-medium">
                          {ga.login}{' '}
                          <span className="font-mono-num text-[12px]" style={{ color: 'var(--text-subtle)' }}>
                            ({ga.host})
                          </span>
                        </div>
                        {ga.scopes.length > 0 && (
                          <div className="font-mono-num text-[12px]" style={{ color: 'var(--text-subtle)' }}>
                            {ga.scopes.join(', ')}
                          </div>
                        )}
                      </div>
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={busy}
                        onClick={() => handleImportGh(ga.host)}
                      >
                        一键导入
                      </Button>
                    </div>
                  ))}
                </div>
              )}
              <div className="flex gap-2 pt-1">
                <TextInput
                  type="text"
                  mono
                  elevated
                  value={host}
                  onChange={(e) => setHost(e.target.value)}
                  placeholder="github.com"
                  className="flex-1"
                />
                <Button
                  variant="secondary"
                  disabled={busy}
                  onClick={() => handleImportGh(host.trim() || 'github.com')}
                  style={{ backgroundColor: 'var(--surface)' }}
                >
                  从 gh 导入指定主机
                </Button>
              </div>
            </div>
          )}

          {tab === 'device' && (
            <div className="space-y-3 text-[12px]">
              <div className="grid grid-cols-3 gap-2.5">
                <TextInput
                  type="text"
                  mono
                  elevated
                  value={host}
                  onChange={(e) => setHost(e.target.value)}
                  placeholder="github.com"
                />
                <TextInput
                  type="text"
                  mono
                  elevated
                  value={clientId}
                  onChange={(e) => setClientId(e.target.value)}
                  placeholder="OAuth App Client ID"
                  className="col-span-2"
                />
              </div>
              {!deviceInit ? (
                <div className="flex justify-end">
                  <Button
                    variant="primary"
                    disabled={busy || !clientId.trim()}
                    onClick={handleStartDeviceFlow}
                  >
                    获取授权码
                  </Button>
                </div>
              ) : (
                <div
                  className="space-y-2.5 rounded-[12px] p-4"
                  style={{ backgroundColor: 'var(--surface)' }}
                >
                  <div>
                    打开 <span className="font-mono-num font-medium">{deviceInit.verification_uri}</span> 并输入验证码：
                  </div>
                  <div className="font-mono-num text-[20px] font-bold tracking-widest" style={{ color: 'var(--primary)' }}>
                    {deviceInit.user_code}
                  </div>
                  <Button
                    variant="primary"
                    size="sm"
                    disabled={busy}
                    onClick={handlePollDeviceFlow}
                  >
                    我已完成授权，验证登录
                  </Button>
                </div>
              )}
            </div>
          )}

          {error && (
            <div
              className="rounded-[10px] px-3.5 py-2.5 text-[12px]"
              style={{
                backgroundColor: 'var(--danger-soft)',
                color: 'var(--danger)',
              }}
            >
              {error}
            </div>
          )}
        </section>
      </div>
    </DialogShell>
  );
}
