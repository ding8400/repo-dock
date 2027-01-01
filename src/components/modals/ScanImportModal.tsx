import { useState } from 'react';
import { FolderSearch, LocateFixed } from 'lucide-react';
import type { DiscoveredRepository } from '../../types/models';
import { getTransport, pickDirectoryDialog } from '../../lib/bridge/transport';
import { Badge, Button, DialogShell, TextInput } from '../ui';

interface ScanImportModalProps {
  onClose: () => void;
  onImportPaths: (paths: string[], groupName: string | null) => void;
  onAutoRelocated: (count: number) => void;
}

export function ScanImportModal({
  onClose,
  onImportPaths,
  onAutoRelocated,
}: ScanImportModalProps) {
  const [rootDir, setRootDir] = useState('');
  const [groupName, setGroupName] = useState('');
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [discovered, setDiscovered] = useState<DiscoveredRepository[]>([]);
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());

  const handleBrowse = async () => {
    const picked = await pickDirectoryDialog('选择要扫描的代码目录');
    if (picked) setRootDir(picked);
  };

  const handleScan = async () => {
    if (!rootDir.trim()) return;
    setScanning(true);
    setError(null);
    try {
      const transport = getTransport();
      const items = await transport.scanDirectoryPreview([rootDir.trim()], 5);
      setDiscovered(items);
      setSelectedPaths(
        new Set(items.filter((i) => !i.already_registered).map((i) => i.path))
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleAutoRelocate = async () => {
    if (!rootDir.trim()) return;
    setScanning(true);
    setError(null);
    try {
      const outcome = await getTransport().autoRelocateRepos([rootDir.trim()], 5);
      onAutoRelocated(outcome.relocated.length);
      await handleScan();
    } catch (e) {
      setError(String(e));
    } finally {
      setScanning(false);
    }
  };

  const togglePath = (p: string) => {
    const next = new Set(selectedPaths);
    if (next.has(p)) next.delete(p);
    else next.add(p);
    setSelectedPaths(next);
  };

  const matchedMissingCount = discovered.filter((d) => d.matched_missing_repo_id).length;

  return (
    <DialogShell
      title="扫描并批量导入本地 Git 仓库"
      icon={<FolderSearch className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      maxWidthClass="max-w-2xl"
      closeAriaLabel="关闭扫描导入对话框"
      onClose={onClose}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="primary"
            disabled={selectedPaths.size === 0}
            onClick={() => {
              onImportPaths(Array.from(selectedPaths), groupName.trim() || null);
              onClose();
            }}
          >
            批量导入 {selectedPaths.size} 个仓库
          </Button>
        </>
      }
    >
      <div className="space-y-4 py-1">
        <div className="flex gap-2">
          <TextInput
            type="text"
            mono
            value={rootDir}
            onChange={(e) => setRootDir(e.target.value)}
            placeholder="输入目录路径，例如 /Users/name/Code"
            className="flex-1"
          />
          <Button variant="secondary" onClick={handleBrowse}>
            浏览...
          </Button>
          <Button
            variant="primary"
            disabled={scanning || !rootDir.trim()}
            onClick={handleScan}
          >
            {scanning ? '扫描中...' : '开始扫描'}
          </Button>
        </div>

        <div className="flex items-center gap-2.5">
          <label className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
            导入后归入分组（可选）：
          </label>
          <TextInput
            type="text"
            value={groupName}
            onChange={(e) => setGroupName(e.target.value)}
            placeholder="例如 work / oss / lab"
            className="w-48 py-1.5"
          />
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

        {matchedMissingCount > 0 && (
          <div
            className="flex items-center justify-between gap-3 rounded-[12px] px-4 py-3 text-[12px]"
            style={{
              backgroundColor: 'var(--accent-soft)',
              color: 'var(--primary)',
            }}
          >
            <span>
              发现 {matchedMissingCount} 个仓库与已失效记录的指纹匹配，可自动找回重定位并保留原有标签与列表关系。
            </span>
            <Button
              variant="primary"
              size="sm"
              leftIcon={<LocateFixed className="h-3.5 w-3.5" />}
              onClick={handleAutoRelocate}
            >
              自动重定位
            </Button>
          </div>
        )}

        {discovered.length > 0 && (
          <div className="space-y-2">
            <div className="flex items-center justify-between px-1 text-[12px]" style={{ color: 'var(--text-subtle)' }}>
              <span>共发现 {discovered.length} 个 Git 仓库</span>
              <button
                type="button"
                onClick={() =>
                  setSelectedPaths(
                    new Set(
                      discovered.filter((d) => !d.already_registered).map((d) => d.path)
                    )
                  )
                }
                className="font-medium hover:underline"
                style={{ color: 'var(--primary)' }}
              >
                仅选未纳管项
              </button>
            </div>
            <ul className="max-h-72 overflow-y-auto space-y-1.5">
              {discovered.map((item) => (
                <li
                  key={item.path}
                  className="rd-list-card px-4 py-2.5 text-[12px]"
                  data-selected={selectedPaths.has(item.path) ? 'true' : 'false'}
                >
                  <label className="flex min-w-0 cursor-pointer items-start gap-2.5">
                    <input
                      type="checkbox"
                      checked={selectedPaths.has(item.path)}
                      onChange={() => togglePath(item.path)}
                      className="mt-0.5 h-4 w-4 accent-[var(--primary)]"
                    />
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2 font-medium text-[14px]">
                        <span>{item.name}</span>
                        {item.already_registered && <Badge>已纳管</Badge>}
                        {item.matched_missing_repo_name && (
                          <Badge tone="accent">
                            匹配缺失: {item.matched_missing_repo_name}
                          </Badge>
                        )}
                      </div>
                      <div
                        className="font-mono-num mt-0.5 truncate text-[12px]"
                        style={{ color: 'var(--text-subtle)' }}
                      >
                        {item.path}
                      </div>
                    </div>
                  </label>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </DialogShell>
  );
}
