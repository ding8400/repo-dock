import { useEffect, useState } from 'react';
import { CloudUpload } from 'lucide-react';
import type { Account, GitHubOrg, RemoteVisibility } from '../../types/models';
import { getTransport } from '../../lib/bridge/transport';
import { Button, DialogShell, FieldLabel, SelectInput, TextArea, TextInput } from '../ui';

interface CreateRemoteRepoModalProps {
  accounts: Account[];
  onClose: () => void;
  onCreateBatch: (args: {
    account_id: string;
    owner_org: string | null;
    names: string[];
    description: string | null;
    visibility: RemoteVisibility;
    auto_init: boolean;
  }) => void;
}

export function CreateRemoteRepoModal({
  accounts,
  onClose,
  onCreateBatch,
}: CreateRemoteRepoModalProps) {
  const [accountId, setAccountId] = useState(accounts[0]?.id ?? '');
  const [orgs, setOrgs] = useState<GitHubOrg[]>([]);
  const [ownerOrg, setOwnerOrg] = useState('');
  const [namesText, setNamesText] = useState('');
  const [description, setDescription] = useState('');
  const [visibility, setVisibility] = useState<RemoteVisibility>('private');
  const [autoInit, setAutoInit] = useState(true);

  useEffect(() => {
    if (!accountId) return;
    getTransport()
      .listGitHubOrgs(accountId)
      .then(setOrgs)
      .catch(() => setOrgs([]));
  }, [accountId]);

  const names = namesText
    .split(/[\n,]/)
    .map((s) => s.trim())
    .filter(Boolean);

  return (
    <DialogShell
      title="创建 GitHub 远程仓库（支持批量）"
      icon={<CloudUpload className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      closeAriaLabel="关闭新建远程仓库对话框"
      onClose={onClose}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="primary"
            disabled={!accountId || names.length === 0}
            onClick={() => {
              onCreateBatch({
                account_id: accountId,
                owner_org: ownerOrg || null,
                names,
                description: description.trim() || null,
                visibility,
                auto_init: autoInit,
              });
              onClose();
            }}
          >
            创建 {names.length || ''} 个远程仓库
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
            <FieldLabel>所属个人 / 组织</FieldLabel>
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
          <FieldLabel>仓库名称（每行一个或逗号分隔）</FieldLabel>
          <TextArea
            rows={3}
            mono
            value={namesText}
            onChange={(e) => setNamesText(e.target.value)}
            placeholder={'service-auth\nservice-billing'}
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

        <div className="flex items-center justify-between pt-1">
          <SelectInput
            value={visibility}
            onChange={(e) => setVisibility(e.target.value as RemoteVisibility)}
          >
            <option value="private">Private（私有）</option>
            <option value="public">Public（公开）</option>
            <option value="internal">Internal（组织内部）</option>
          </SelectInput>
          <label className="flex items-center gap-2 text-[14px]">
            <input
              type="checkbox"
              checked={autoInit}
              onChange={(e) => setAutoInit(e.target.checked)}
              className="h-4 w-4 accent-[var(--primary)]"
            />
            自动初始化 README
          </label>
        </div>
      </div>
    </DialogShell>
  );
}
