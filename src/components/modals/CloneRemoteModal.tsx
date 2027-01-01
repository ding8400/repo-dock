import { useState } from 'react';
import { Download } from 'lucide-react';
import { pickDirectoryDialog } from '../../lib/bridge/transport';
import { Button, DialogShell, FieldLabel, TextInput } from '../ui';

interface CloneRemoteModalProps {
  remoteIds: string[];
  label: string;
  defaultParentDir?: string | null;
  defaultUseSsh?: boolean;
  onClose: () => void;
  onConfirm: (parentDir: string, useSsh: boolean, groupName: string | null) => void;
}

export function CloneRemoteModal({
  remoteIds,
  label,
  defaultParentDir,
  defaultUseSsh = false,
  onClose,
  onConfirm,
}: CloneRemoteModalProps) {
  const [parentDir, setParentDir] = useState(defaultParentDir ?? '');
  const [useSsh, setUseSsh] = useState(defaultUseSsh);
  const [groupName, setGroupName] = useState('');

  const handleBrowse = async () => {
    const dir = await pickDirectoryDialog('选择克隆目标父目录');
    if (dir) setParentDir(dir);
  };

  return (
    <DialogShell
      title={`克隆到指定本地目录：${label}`}
      icon={<Download className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      maxWidthClass="max-w-md"
      closeAriaLabel="关闭克隆对话框"
      onClose={onClose}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="primary"
            disabled={!parentDir.trim()}
            onClick={() => {
              onConfirm(parentDir.trim(), useSsh, groupName.trim() || null);
              onClose();
            }}
          >
            开始克隆（{remoteIds.length} 项）
          </Button>
        </>
      }
    >
      <div className="space-y-4 py-1 text-[14px]">
        <div>
          <FieldLabel>目标父目录</FieldLabel>
          <div className="flex gap-2">
            <TextInput
              type="text"
              mono
              value={parentDir}
              onChange={(e) => setParentDir(e.target.value)}
              placeholder="/Users/name/Code"
              className="flex-1"
            />
            <Button variant="secondary" onClick={handleBrowse}>
              浏览...
            </Button>
          </div>
        </div>

        <label className="flex items-center gap-2 text-[14px]">
          <input
            type="checkbox"
            checked={useSsh}
            onChange={(e) => setUseSsh(e.target.checked)}
            className="h-4 w-4 accent-[var(--primary)]"
          />
          使用 SSH URL 克隆（否则使用 HTTPS + 钥匙串认证）
        </label>

        <div>
          <FieldLabel>分组（可选）</FieldLabel>
          <TextInput
            type="text"
            value={groupName}
            onChange={(e) => setGroupName(e.target.value)}
            className="w-full"
          />
        </div>
      </div>
    </DialogShell>
  );
}
