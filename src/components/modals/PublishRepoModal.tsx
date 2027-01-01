import { useEffect, useState } from 'react';
import { UploadCloud } from 'lucide-react';
import type { Account, GitHubOrg, RemoteVisibility } from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { Button, DialogShell, FieldLabel, SelectInput, TextInput } from '../ui';

interface PublishRepoModalProps {
  accounts: Account[];
  localRepoId: string;
  defaultName: string;
  onClose: () => void;
  onPublished: (message: string) => void;
}

export function PublishRepoModal({
  accounts,
  localRepoId,
  defaultName,
  onClose,
  onPublished,
}: PublishRepoModalProps) {
  const [accountId, setAccountId] = useState(accounts[0]?.id ?? '');
  const [orgs, setOrgs] = useState<GitHubOrg[]>([]);
  const [ownerOrg, setOwnerOrg] = useState('');
  const [repoName, setRepoName] = useState(defaultName);
  const [description, setDescription] = useState('');
  const [visibility, setVisibility] = useState<RemoteVisibility>('private');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!accountId) return;
    getTransport()
      .listGitHubOrgs(accountId)
      .then(setOrgs)
      .catch(() => setOrgs([]));
  }, [accountId]);

  const handlePublish = async () => {
    if (!accountId || !repoName.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const entry = await getTransport().publishLocalRepo({
        local_repo_id: localRepoId,
        account_id: accountId,
        owner_org: ownerOrg || null,
        repo_name: repoName.trim(),
        description: description.trim() || null,
        visibility,
        remote_name: 'origin',
      });
      onPublished(`已发布至 ${entry.remote?.full_name ?? repoName}`);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <DialogShell
      title="发布本地仓库到 GitHub"
      icon={<UploadCloud className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      maxWidthClass="max-w-md"
      closeAriaLabel="关闭发布对话框"
      onClose={onClose}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="primary"
            disabled={busy || !accountId || !repoName.trim()}
            onClick={handlePublish}
          >
            {busy ? '发布并推送中...' : '发布到 GitHub'}
          </Button>
        </>
      }
    >
      <div className="space-y-4 py-1 text-[14px]">
        <div className="grid grid-cols-2 gap-3">
          <div>
            <FieldLabel>账号</FieldLabel>
            <SelectInput
              value={accountId}
              onChange={(e) => setAccountId(e.target.value)}
              className="w-full"
            >
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.login} ({a.host})
                </option>
              ))}
            </SelectInput>
          </div>
          <div>
            <FieldLabel>归属</FieldLabel>
            <SelectInput
              value={ownerOrg}
              onChange={(e) => setOwnerOrg(e.target.value)}
              className="w-full"
            >
              <option value="">个人账号</option>
              {orgs.map((o) => (
                <option key={o.login} value={o.login}>
                  {o.login}
                </option>
              ))}
            </SelectInput>
          </div>
        </div>

        <div>
          <FieldLabel>远程仓库名</FieldLabel>
          <TextInput
            type="text"
            mono
            value={repoName}
            onChange={(e) => setRepoName(e.target.value)}
            className="w-full"
          />
        </div>

        <div>
          <FieldLabel>描述（可选）</FieldLabel>
          <TextInput
            type="text"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            className="w-full"
          />
        </div>

        <div>
          <FieldLabel>可见性</FieldLabel>
          <SelectInput
            value={visibility}
            onChange={(e) => setVisibility(e.target.value as RemoteVisibility)}
            className="w-full"
          >
            <option value="private">Private（私有）</option>
            <option value="public">Public（公开）</option>
            <option value="internal">Internal（组织内部）</option>
          </SelectInput>
        </div>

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
      </div>
    </DialogShell>
  );
}
