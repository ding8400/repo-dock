import { useCallback, useEffect, useState } from 'react';
import {
  Building2,
  CheckCircle2,
  KeyRound,
  LogOut,
  Plus,
  RefreshCw,
  ShieldCheck,
  Trash2,
  UserCheck,
  XCircle,
} from 'lucide-react';
import type {
  Account,
  AccountHealthStatus,
  AppSettings,
  GitAuthorProfile,
  GitHubOrg,
  GlobalGitIdentity,
  UnifiedRepositoryEntry,
} from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import {
  Badge,
  Button,
  FieldLabel,
  IconButton,
  SurfaceCard,
  TextInput,
  UserAvatarBadge,
} from '../ui';

interface UserManagementViewProps {
  accounts: Account[];
  settings: AppSettings;
  globalIdentity: GlobalGitIdentity;
  entries: UnifiedRepositoryEntry[];
  onOpenConnectAccount: () => void;
  onUpdateSettings: (next: AppSettings) => Promise<void>;
  onRefreshGlobalIdentity: () => Promise<void>;
  onRefreshAll: () => Promise<void>;
  onNotify: (msg: string) => void;
}

export function UserManagementView({
  accounts,
  settings,
  globalIdentity,
  entries,
  onOpenConnectAccount,
  onUpdateSettings,
  onRefreshGlobalIdentity,
  onRefreshAll,
  onNotify,
}: UserManagementViewProps) {
  const [healthMap, setHealthMap] = useState<Record<string, AccountHealthStatus>>({});
  const [orgsMap, setOrgsMap] = useState<Record<string, GitHubOrg[]>>({});
  const [busyId, setBusyId] = useState<string | null>(null);

  const [globalName, setGlobalName] = useState(globalIdentity.user_name ?? '');
  const [globalEmail, setGlobalEmail] = useState(globalIdentity.user_email ?? '');

  const [profiles, setProfiles] = useState<GitAuthorProfile[]>([]);
  const [profileLabel, setProfileLabel] = useState('');
  const [profileAuthorName, setProfileAuthorName] = useState('');
  const [profileAuthorEmail, setProfileAuthorEmail] = useState('');
  const [profileSigningKey, setProfileSigningKey] = useState('');
  const [profileHost, setProfileHost] = useState('github.com');
  const [profileIsDefault, setProfileIsDefault] = useState(false);

  const localRepos = entries.filter((e) => e.local !== null);

  useEffect(() => {
    setGlobalName(globalIdentity.user_name ?? '');
    setGlobalEmail(globalIdentity.user_email ?? '');
  }, [globalIdentity]);

  const loadProfiles = useCallback(async () => {
    try {
      const list = await getTransport().listGitProfiles();
      setProfiles(list);
    } catch (e) {
      onNotify(`加载身份画像失败：${String(e)}`);
    }
  }, [onNotify]);

  useEffect(() => {
    loadProfiles();
  }, [loadProfiles]);

  const handleVerifyAccount = async (accountId: string) => {
    setBusyId(accountId);
    try {
      const status = await getTransport().verifyAccountHealth(accountId);
      setHealthMap((prev) => ({ ...prev, [accountId]: status }));
      onNotify(status.valid ? `${status.login} 令牌验证通过` : `${status.login} 验证失败：${status.message}`);
    } catch (e) {
      onNotify(`验证失败：${String(e)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleLoadOrgs = async (accountId: string) => {
    setBusyId(accountId);
    try {
      const orgs = await getTransport().listGitHubOrgs(accountId);
      setOrgsMap((prev) => ({ ...prev, [accountId]: orgs }));
    } catch (e) {
      onNotify(`获取组织列表失败：${String(e)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleSyncAccount = async (accountId: string) => {
    setBusyId(accountId);
    try {
      const report = await getTransport().syncGitHubAccount(accountId);
      onNotify(`同步完成：共 ${report.total_fetched} 个远程仓库`);
      await onRefreshAll();
    } catch (e) {
      onNotify(`同步失败：${String(e)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleLogout = async (accountId: string) => {
    setBusyId(accountId);
    try {
      await getTransport().logoutAccount(accountId);
      if (settings.default_account_id === accountId) {
        await onUpdateSettings({ ...settings, default_account_id: null });
      }
      onNotify('已退出账号并移除系统钥匙串凭证');
      await onRefreshAll();
    } catch (e) {
      onNotify(`退出失败：${String(e)}`);
    } finally {
      setBusyId(null);
    }
  };

  const handleSaveGlobalIdentity = async () => {
    if (!globalName.trim() || !globalEmail.trim()) {
      onNotify('请填写全局 user.name 与 user.email');
      return;
    }
    try {
      await getTransport().setGlobalGitIdentity(globalName.trim(), globalEmail.trim());
      await onRefreshGlobalIdentity();
      onNotify('已更新全局 Git 提交身份');
    } catch (e) {
      onNotify(`保存全局身份失败：${String(e)}`);
    }
  };

  const handleSaveProfile = async () => {
    if (!profileLabel.trim() || !profileAuthorName.trim() || !profileAuthorEmail.trim()) {
      onNotify('请填写画像名称、提交者姓名和邮箱');
      return;
    }
    try {
      await getTransport().saveGitProfile({
        label: profileLabel.trim(),
        author_name: profileAuthorName.trim(),
        author_email: profileAuthorEmail.trim(),
        signing_key: profileSigningKey.trim() || null,
        bound_host: profileHost.trim() || null,
        is_default: profileIsDefault,
      });
      setProfileLabel('');
      setProfileAuthorName('');
      setProfileAuthorEmail('');
      setProfileSigningKey('');
      setProfileIsDefault(false);
      await loadProfiles();
      onNotify('已保存 Git 提交身份画像');
    } catch (e) {
      onNotify(`保存画像失败：${String(e)}`);
    }
  };

  const handleApplyProfileToAll = async (profile: GitAuthorProfile) => {
    if (localRepos.length === 0) {
      onNotify('当前没有已纳管的本地仓库');
      return;
    }
    try {
      const ids = localRepos.map((e) => e.local!.id);
      const count = await getTransport().applyGitProfileToRepos(profile.id, ids);
      onNotify(`已将画像「${profile.label}」应用到 ${count} 个本地仓库`);
    } catch (e) {
      onNotify(`批量应用画像失败：${String(e)}`);
    }
  };

  const describeScopes = (scopes: string[]) => {
    const labels: string[] = [];
    if (scopes.some((s) => s === 'repo' || s === 'public_repo')) labels.push('仓库读写');
    if (scopes.some((s) => s.includes('org'))) labels.push('组织访问');
    if (scopes.includes('delete_repo')) labels.push('远程删仓');
    return labels;
  };

  return (
    <div
      className="flex-1 overflow-y-auto px-8 py-7"
      style={{ backgroundColor: 'var(--surface)' }}
    >
      <div className="mx-auto max-w-5xl space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="rd-title">
              用户与身份管理
            </h1>
            <p className="rd-meta mt-1">
              统一管理多主机 GitHub 账号凭证、令牌健康度、全局 Git 身份以及可批量应用的作者画像。
            </p>
          </div>
          <div className="flex items-center gap-2.5">
            {accounts.length > 0 && (
              <Button
                variant="secondary"
                leftIcon={<RefreshCw className="h-4 w-4" />}
                onClick={async () => {
                  await getTransport().syncAllGitHubAccounts();
                  onNotify('已触发全部账号同步');
                  await onRefreshAll();
                }}
              >
                同步全部账号
              </Button>
            )}
            <Button
              variant="primary"
              leftIcon={<Plus className="h-4 w-4" />}
              onClick={onOpenConnectAccount}
            >
              连接 GitHub 账号
            </Button>
          </div>
        </div>

        {/* Connected GitHub Accounts */}
        <SurfaceCard
          title={`已连接的托管账号（${accounts.length}）`}
          description="访问令牌仅保存在系统钥匙串（OS Keychain）中，应用数据库仅保存引用与权限摘要。"
        >
          {accounts.length === 0 ? (
            <div
              className="rounded-[12px] px-5 py-8 text-center rd-body"
              style={{ backgroundColor: 'var(--surface)', color: 'var(--text-subtle)' }}
            >
              尚未连接任何 GitHub 或 GitHub Enterprise 账号，点击右上角「连接 GitHub 账号」开始登录。
            </div>
          ) : (
            <div className="space-y-3">
              {accounts.map((acc) => {
                const isDefault = settings.default_account_id === acc.id;
                const health = healthMap[acc.id];
                const orgs = orgsMap[acc.id];
                const caps = describeScopes(acc.scopes);
                const busy = busyId === acc.id;
                return (
                  <div
                    key={acc.id}
                    className="space-y-3 rounded-[12px] p-4"
                    style={{ backgroundColor: 'var(--surface)' }}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-4">
                      <div className="flex min-w-0 items-center gap-3.5">
                        <UserAvatarBadge name={acc.login} avatarUrl={acc.avatar_url} size={40} />
                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-[14px] font-semibold">{acc.login}</span>
                            {acc.display_name && (
                              <span className="rd-meta">{acc.display_name}</span>
                            )}
                            <Badge mono>{acc.host}</Badge>
                            {isDefault && <Badge tone="accent" className="font-medium">默认账号</Badge>}
                          </div>
                          <div className="font-mono-num mt-1 flex flex-wrap items-center gap-2 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
                            <span className="inline-flex items-center gap-1">
                              <KeyRound className="h-3.5 w-3.5" />
                              {acc.keyring_ref}
                            </span>
                            {caps.map((c) => (
                              <Badge key={c} tone="accent">{c}</Badge>
                            ))}
                          </div>
                        </div>
                      </div>

                      <div className="flex flex-wrap items-center gap-2">
                        {!isDefault && (
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() =>
                              onUpdateSettings({ ...settings, default_account_id: acc.id })
                            }
                          >
                            设为默认账号
                          </Button>
                        )}
                        <Button
                          variant="secondary"
                          size="sm"
                          disabled={busy}
                          leftIcon={<ShieldCheck className="h-3.5 w-3.5" />}
                          onClick={() => handleVerifyAccount(acc.id)}
                        >
                          验证令牌
                        </Button>
                        <Button
                          variant="secondary"
                          size="sm"
                          disabled={busy}
                          leftIcon={<Building2 className="h-3.5 w-3.5" />}
                          onClick={() => handleLoadOrgs(acc.id)}
                        >
                          组织列表
                        </Button>
                        <Button
                          variant="secondary"
                          size="sm"
                          disabled={busy}
                          leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
                          onClick={() => handleSyncAccount(acc.id)}
                        >
                          同步
                        </Button>
                        <IconButton
                          tone="danger"
                          disabled={busy}
                          aria-label={`退出账号 ${acc.login}`}
                          onClick={() => handleLogout(acc.id)}
                        >
                          <LogOut className="h-4 w-4" />
                        </IconButton>
                      </div>
                    </div>

                    {health && (
                      <Badge
                        tone={health.valid ? 'success' : 'danger'}
                        className="font-medium py-1 px-3"
                        icon={health.valid ? <CheckCircle2 className="h-3.5 w-3.5" /> : <XCircle className="h-3.5 w-3.5" />}
                      >
                        {health.message}
                      </Badge>
                    )}

                    {orgs && (
                      <div className="flex flex-wrap items-center gap-2 text-[12px]">
                        <span style={{ color: 'var(--text-subtle)' }}>所属组织：</span>
                        {orgs.length === 0 ? (
                          <span style={{ color: 'var(--text-subtle)' }}>无可见组织</span>
                        ) : (
                          orgs.map((o) => <Badge key={o.login} mono>{o.login}</Badge>)
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </SurfaceCard>

        {/* Global Git Identity */}
        <SurfaceCard
          title="全局 Git 提交身份 (~/.gitconfig)"
          description="作为新建仓库和未配置仓库级 user.name / user.email 时的默认提交作者。"
        >
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-[1fr_1fr_auto] sm:items-end">
            <div>
              <FieldLabel>提交者姓名 (user.name)</FieldLabel>
              <TextInput
                type="text"
                mono
                elevated
                aria-label="全局 user.name"
                value={globalName}
                onChange={(e) => setGlobalName(e.target.value)}
                placeholder="例如 Zhang San"
                className="w-full"
              />
            </div>
            <div>
              <FieldLabel>提交者邮箱 (user.email)</FieldLabel>
              <TextInput
                type="email"
                mono
                elevated
                aria-label="全局 user.email"
                value={globalEmail}
                onChange={(e) => setGlobalEmail(e.target.value)}
                placeholder="例如 dev@example.com"
                className="w-full"
              />
            </div>
            <Button variant="primary" onClick={handleSaveGlobalIdentity}>
              保存全局身份
            </Button>
          </div>
        </SurfaceCard>

        {/* Multi-profile Git Authors */}
        <SurfaceCard
          title={`多场景 Git 作者画像（${profiles.length}）`}
          description="为个人开源、公司研发或不同域名创建提交身份画像，并一键批量写入本地仓库配置。"
        >
          <div className="space-y-5">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
              <TextInput
                type="text"
                elevated
                aria-label="画像名称"
                value={profileLabel}
                onChange={(e) => setProfileLabel(e.target.value)}
                placeholder="画像名称（如：公司研发）"
              />
              <TextInput
                type="text"
                mono
                elevated
                aria-label="画像 user.name"
                value={profileAuthorName}
                onChange={(e) => setProfileAuthorName(e.target.value)}
                placeholder="user.name"
              />
              <TextInput
                type="email"
                mono
                elevated
                aria-label="画像 user.email"
                value={profileAuthorEmail}
                onChange={(e) => setProfileAuthorEmail(e.target.value)}
                placeholder="user.email"
              />
              <TextInput
                type="text"
                mono
                elevated
                aria-label="签名密钥"
                value={profileSigningKey}
                onChange={(e) => setProfileSigningKey(e.target.value)}
                placeholder="GPG/SSH Signing Key（可选）"
              />
              <TextInput
                type="text"
                mono
                elevated
                aria-label="关联域名"
                value={profileHost}
                onChange={(e) => setProfileHost(e.target.value)}
                placeholder="关联主机（如 github.com）"
              />
              <div className="flex items-center justify-between gap-2">
                <label className="inline-flex items-center gap-2 text-[14px]">
                  <input
                    type="checkbox"
                    checked={profileIsDefault}
                    onChange={(e) => setProfileIsDefault(e.target.checked)}
                    className="h-4 w-4 accent-[var(--primary)]"
                  />
                  设为默认
                </label>
                <Button variant="primary" onClick={handleSaveProfile}>
                  保存画像
                </Button>
              </div>
            </div>

            {profiles.length > 0 && (
              <div className="space-y-3 pt-2">
                {profiles.map((p) => (
                  <div
                    key={p.id}
                    className="flex flex-wrap items-center justify-between gap-4 rounded-[12px] p-4"
                    style={{ backgroundColor: 'var(--surface)' }}
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <UserCheck className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />
                        <span className="text-[14px] font-semibold">{p.label}</span>
                        {p.is_default && <Badge tone="accent" className="font-medium">默认</Badge>}
                      </div>
                      <div className="font-mono-num mt-1 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
                        {p.author_name} &lt;{p.author_email}&gt;
                        {p.bound_host ? ` · ${p.bound_host}` : ''}
                        {p.signing_key ? ` · key:${p.signing_key}` : ''}
                      </div>
                    </div>

                    <div className="flex shrink-0 items-center gap-2">
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => handleApplyProfileToAll(p)}
                      >
                        应用到全部本地仓库 ({localRepos.length})
                      </Button>
                      <IconButton
                        tone="danger"
                        aria-label={`删除画像 ${p.label}`}
                        onClick={async () => {
                          await getTransport().deleteGitProfile(p.id);
                          await loadProfiles();
                          onNotify(`已删除画像「${p.label}」`);
                        }}
                      >
                        <Trash2 className="h-4 w-4" />
                      </IconButton>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </SurfaceCard>
      </div>
    </div>
  );
}
