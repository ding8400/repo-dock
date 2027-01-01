import { useState } from 'react';
import { FolderPlus } from 'lucide-react';
import { pickDirectoryDialog } from '../../lib/bridge/transport';
import { Button, DialogShell, FieldLabel, TextArea, TextInput } from '../ui';

interface CreateRepoModalProps {
  onClose: () => void;
  defaultParentDir?: string | null;
  defaultBranch?: string;
  onCreateBatch: (
    parentDir: string,
    names: string[],
    defaultBranch: string,
    groupName: string | null
  ) => void;
}

export function CreateRepoModal({
  onClose,
  defaultParentDir,
  defaultBranch: initialDefaultBranch,
  onCreateBatch,
}: CreateRepoModalProps) {
  const [parentDir, setParentDir] = useState(defaultParentDir ?? '');
  const [namesText, setNamesText] = useState('');
  const [defaultBranch, setDefaultBranch] = useState(initialDefaultBranch ?? 'main');
  const [groupName, setGroupName] = useState('');

  const names = namesText
    .split(/[\n,]/)
    .map((s) => s.trim())
    .filter(Boolean);

  const handleBrowse = async () => {
    const dir = await pickDirectoryDialog('选择父目录');
    if (dir) setParentDir(dir);
  };

  return (
    <DialogShell
      title="创建本地 Git 仓库（支持批量）"
      icon={<FolderPlus className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      closeAriaLabel="关闭新建仓库对话框"
      onClose={onClose}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="primary"
            disabled={!parentDir.trim() || names.length === 0}
            onClick={() => {
              onCreateBatch(
                parentDir.trim(),
                names,
                defaultBranch.trim() || 'main',
                groupName.trim() || null
              );
              onClose();
            }}
          >
            创建 {names.length || ''} 个仓库
          </Button>
        </>
      }
    >
      <div className="space-y-4 py-1">
        <div>
          <FieldLabel>父目录路径</FieldLabel>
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

        <div>
          <FieldLabel>仓库名称（每行一个或逗号分隔，可一次创建多个）</FieldLabel>
          <TextArea
            rows={4}
            mono
            value={namesText}
            onChange={(e) => setNamesText(e.target.value)}
            placeholder={'api-gateway\nweb-console\nshared-utils'}
            className="w-full"
          />
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div>
            <FieldLabel>默认分支</FieldLabel>
            <TextInput
              type="text"
              mono
              value={defaultBranch}
              onChange={(e) => setDefaultBranch(e.target.value)}
              className="w-full"
            />
          </div>
          <div>
            <FieldLabel>分组（可选）</FieldLabel>
            <TextInput
              type="text"
              value={groupName}
              onChange={(e) => setGroupName(e.target.value)}
              placeholder="例如 backend"
              className="w-full"
            />
          </div>
        </div>
      </div>
    </DialogShell>
  );
}
