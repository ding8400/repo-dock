import { useCallback, useEffect, useState } from 'react';
import {
  Activity,
  FolderOpen,
  GitBranch,
  Palette,
  Plus,
  RotateCcw,
  Sliders,
  Trash2,
} from 'lucide-react';
import type {
  AppSettings,
  CloneProtocol,
  DiffViewMode,
  PullStrategy,
  ThemeMode,
  UiDensity,
  UpdateCheckResult,
  WindowHeaderStyle,
  WorkbenchLayoutMode,
  WorkspaceDiagnostics,
} from '../../types/models';
import { getTransport, pickDirectoryDialog } from '../../lib/bridge/transport';
import {
  Badge,
  Button,
  IconButton,
  SegmentedControl,
  SettingRow,
  SurfaceCard,
  TextInput,
  ToggleSwitch,
} from '../ui';

interface SettingsViewProps {
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings) => Promise<void>;
  onResetSettings: () => Promise<void>;
  onNotify: (msg: string) => void;
  updateResult?: UpdateCheckResult | null;
  checkingUpdate?: boolean;
  onCheckUpdate?: () => void;
  onOpenUpdateModal?: () => void;
}

type SettingsSection = 'appearance' | 'workspace' | 'git' | 'batch' | 'diagnostics';

const SECTIONS: { id: SettingsSection; label: string; icon: typeof Palette }[] = [
  { id: 'appearance', label: '外观与布局', icon: Palette },
  { id: 'workspace', label: '工作区与扫描', icon: FolderOpen },
  { id: 'git', label: 'Git 与版本控制', icon: GitBranch },
  { id: 'batch', label: '批量调度与网络', icon: Sliders },
  { id: 'diagnostics', label: '环境诊断与维护', icon: Activity },
];

export function SettingsView({
  settings,
  onUpdateSettings,
  onResetSettings,
  onNotify,
  updateResult = null,
  checkingUpdate = false,
  onCheckUpdate,
  onOpenUpdateModal,
}: SettingsViewProps) {
  const [section, setSection] = useState<SettingsSection>('appearance');
  const [newScanRoot, setNewScanRoot] = useState('');
  const [diagnostics, setDiagnostics] = useState<WorkspaceDiagnostics | null>(null);
  const [diagLoading, setDiagLoading] = useState(false);

  const loadDiagnostics = useCallback(async () => {
    setDiagLoading(true);
    try {
      const diag = await getTransport().getWorkspaceDiagnostics();
      setDiagnostics(diag);
    } catch (e) {
      onNotify(`获取诊断信息失败：${String(e)}`);
    } finally {
      setDiagLoading(false);
    }
  }, [onNotify]);

  useEffect(() => {
    if (section === 'diagnostics') {
      loadDiagnostics();
    }
  }, [section, loadDiagnostics]);

  const patch = async <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
    await onUpdateSettings({ ...settings, [key]: value });
  };

  return (
    <div
      className="flex flex-1 overflow-hidden"
      style={{ backgroundColor: 'var(--surface)' }}
    >
      {/* Left category navigation — borderless breathing room */}
      <nav
        aria-label="设置分类"
        className="flex w-56 shrink-0 flex-col gap-1.5 px-5 py-6"
        style={{
          backgroundColor: 'var(--surface)',
        }}
      >
        <div className="px-3 pb-3 rd-title">
          系统设置
        </div>
        {SECTIONS.map((s) => {
          const Icon = s.icon;
          const active = section === s.id;
          return (
            <button
              key={s.id}
              type="button"
              onClick={() => setSection(s.id)}
              className="m3-transition flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[14px] font-medium"
              style={{
                backgroundColor: active ? 'var(--accent-soft)' : 'transparent',
                color: active ? 'var(--primary)' : 'var(--text-muted)',
              }}
            >
              <Icon className="h-4 w-4 shrink-0" />
              <span>{s.label}</span>
            </button>
          );
        })}
      </nav>

      {/* Right settings content */}
      <div className="flex-1 overflow-y-auto px-8 py-6" style={{ backgroundColor: 'var(--surface)' }}>
        <div className="mx-auto max-w-3xl space-y-6">
          {section === 'appearance' && (
            <SurfaceCard
              title="外观与布局"
              description="调整界面主题、窗口标题栏适配、信息密度与默认视图布局，所有更改即时生效。"
            >
              <div className="space-y-1.5">
                <SettingRow
                  label="主题模式"
                  description="切换亮色、暗色或跟随操作系统外观设置。"
                  control={
                    <SegmentedControl<ThemeMode>
                      ariaLabel="主题模式"
                      value={settings.theme_mode}
                      onChange={(v) => patch('theme_mode', v)}
                      options={[
                        { value: 'light', label: '亮色' },
                        { value: 'dark', label: '暗色' },
                        { value: 'system', label: '跟随系统' },
                      ]}
                    />
                  }
                />
                <SettingRow
                  label="窗口标题栏样式"
                  description="macOS 桌面端默认采用原生 Overlay 红绿灯；Windows 采用无边框 Fluent 按钮，也可手动切换。"
                  control={
                    <SegmentedControl<WindowHeaderStyle>
                      ariaLabel="窗口标题栏样式"
                      value={settings.window_header_style}
                      onChange={(v) => patch('window_header_style', v)}
                      options={[
                        { value: 'auto', label: '自动适配' },
                        { value: 'macos', label: 'macOS 样式' },
                        { value: 'windows', label: 'Windows 样式' },
                      ]}
                    />
                  }
                />
                <SettingRow
                  label="界面信息密度"
                  description="紧凑模式可在一个屏幕内展示更多仓库行和差异行。"
                  control={
                    <SegmentedControl<UiDensity>
                      ariaLabel="界面信息密度"
                      value={settings.ui_density}
                      onChange={(v) => patch('ui_density', v)}
                      options={[
                        { value: 'comfortable', label: '舒展' },
                        { value: 'compact', label: '紧凑' },
                      ]}
                    />
                  }
                />
                <SettingRow
                  label="工作台默认布局"
                  description="选择打开多仓库工作台时的默认展示形式。"
                  control={
                    <SegmentedControl<WorkbenchLayoutMode>
                      ariaLabel="工作台默认布局"
                      value={settings.default_workbench_layout}
                      onChange={(v) => patch('default_workbench_layout', v)}
                      options={[
                        { value: 'table', label: '表格视图' },
                        { value: 'cards', label: '卡片视图' },
                      ]}
                    />
                  }
                />
                <SettingRow
                  label="显示右侧详情预览窗格"
                  description="选中单个仓库时在右侧展示路径、分支、Remote 与元数据。"
                  control={
                    <ToggleSwitch
                      ariaLabel="显示右侧详情预览窗格"
                      checked={settings.show_preview_pane}
                      onChange={(v) => patch('show_preview_pane', v)}
                    />
                  }
                />
                <SettingRow
                  label="折叠左侧导航栏"
                  description="折叠为图标栏以最大化仓库列表与代码 Diff 视野。"
                  control={
                    <ToggleSwitch
                      ariaLabel="折叠左侧导航栏"
                      checked={settings.sidebar_collapsed}
                      onChange={(v) => patch('sidebar_collapsed', v)}
                    />
                  }
                />
              </div>
            </SurfaceCard>
          )}

          {section === 'workspace' && (
            <SurfaceCard
              title="工作区与目录扫描"
              description="配置新建、克隆与批量扫描的默认路径和后台状态巡检参数。"
            >
              <div className="space-y-1.5">
                <SettingRow
                  label="默认代码父目录"
                  description="新建或克隆仓库时自动填充该目录。"
                  control={
                    <div className="flex items-center gap-2">
                      <TextInput
                        type="text"
                        mono
                        elevated
                        aria-label="默认代码父目录"
                        value={settings.default_workspace_dir ?? ''}
                        onChange={(e) =>
                          patch('default_workspace_dir', e.target.value.trim() || null)
                        }
                        placeholder="/Users/name/Code"
                        className="w-56"
                      />
                      <Button
                        variant="secondary"
                        onClick={async () => {
                          const dir = await pickDirectoryDialog('选择默认代码父目录');
                          if (dir) await patch('default_workspace_dir', dir);
                        }}
                        style={{ backgroundColor: 'var(--surface)' }}
                      >
                        浏览
                      </Button>
                    </div>
                  }
                />

                <SettingRow
                  label="默认克隆协议"
                  description="克隆 GitHub 远程仓库时的默认 URL 协议。"
                  control={
                    <SegmentedControl<CloneProtocol>
                      ariaLabel="默认克隆协议"
                      value={settings.preferred_clone_protocol}
                      onChange={(v) => patch('preferred_clone_protocol', v)}
                      options={[
                        { value: 'https', label: 'HTTPS' },
                        { value: 'ssh', label: 'SSH' },
                      ]}
                    />
                  }
                />

                <SettingRow
                  label="最大扫描目录深度"
                  description="限制扫描深度可避免遍历过深依赖树（范围 1–10）。"
                  control={
                    <TextInput
                      type="number"
                      mono
                      elevated
                      min={1}
                      max={10}
                      aria-label="最大扫描目录深度"
                      value={settings.scan_max_depth}
                      onChange={(e) =>
                        patch('scan_max_depth', Math.max(1, Math.min(10, Number(e.target.value) || 5)))
                      }
                      className="w-20"
                    />
                  }
                />

                <SettingRow
                  label="后台 L2 自动巡检"
                  description="周期性轻量检查非活跃仓库的 HEAD/index mtime 变更。"
                  control={
                    <ToggleSwitch
                      ariaLabel="后台自动巡检"
                      checked={settings.auto_watch_background_repos}
                      onChange={(v) => patch('auto_watch_background_repos', v)}
                    />
                  }
                />

                <SettingRow
                  label="巡检周期（秒）"
                  description="范围 30–3600 秒。"
                  control={
                    <TextInput
                      type="number"
                      mono
                      elevated
                      min={30}
                      max={3600}
                      aria-label="巡检周期"
                      value={settings.background_sweep_interval_secs}
                      onChange={(e) =>
                        patch(
                          'background_sweep_interval_secs',
                          Math.max(30, Math.min(3600, Number(e.target.value) || 120))
                        )
                      }
                      className="w-24"
                    />
                  }
                />

                <div className="pt-4 space-y-3">
                  <div className="rd-body font-medium">常用扫描根目录</div>
                  <div className="flex gap-2.5">
                    <TextInput
                      type="text"
                      mono
                      elevated
                      value={newScanRoot}
                      onChange={(e) => setNewScanRoot(e.target.value)}
                      placeholder="添加扫描根目录，如 /Users/name/Projects"
                      className="flex-1"
                    />
                    <Button
                      variant="primary"
                      leftIcon={<Plus className="h-4 w-4" />}
                      onClick={async () => {
                        const trimmed = newScanRoot.trim();
                        if (!trimmed) return;
                        if (!settings.scan_roots.includes(trimmed)) {
                          await patch('scan_roots', [...settings.scan_roots, trimmed]);
                        }
                        setNewScanRoot('');
                      }}
                    >
                      添加
                    </Button>
                  </div>
                  {settings.scan_roots.length > 0 && (
                    <div className="space-y-2 pt-1">
                      {settings.scan_roots.map((root) => (
                        <div
                          key={root}
                          className="flex items-center justify-between rounded-[12px] px-4 py-2.5"
                          style={{ backgroundColor: 'var(--surface)' }}
                        >
                          <span className="font-mono-num truncate text-[12px]">{root}</span>
                          <IconButton
                            tone="danger"
                            aria-label={`移除目录 ${root}`}
                            onClick={() =>
                              patch(
                                'scan_roots',
                                settings.scan_roots.filter((r) => r !== root)
                              )
                            }
                          >
                            <Trash2 className="h-4 w-4" />
                          </IconButton>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </SurfaceCard>
          )}

          {section === 'git' && (
            <SurfaceCard
              title="Git 与版本控制"
              description="配置新建仓库默认分支、拉取合并策略、差异视图与防误删保护。"
            >
              <div className="space-y-1.5">
                <SettingRow
                  label="新建仓库默认分支"
                  control={
                    <TextInput
                      type="text"
                      mono
                      elevated
                      aria-label="默认分支名"
                      value={settings.default_branch_name}
                      onChange={(e) => patch('default_branch_name', e.target.value)}
                      className="w-36"
                    />
                  }
                />
                <SettingRow
                  label="默认 Pull 策略"
                  control={
                    <SegmentedControl<PullStrategy>
                      ariaLabel="默认 Pull 策略"
                      value={settings.default_pull_strategy}
                      onChange={(v) => patch('default_pull_strategy', v)}
                      options={[
                        { value: 'merge', label: 'Merge' },
                        { value: 'rebase', label: 'Rebase' },
                        { value: 'fast_forward_only', label: 'FF Only' },
                      ]}
                    />
                  }
                />
                <SettingRow
                  label="默认 Diff 视图"
                  control={
                    <SegmentedControl<DiffViewMode>
                      ariaLabel="默认 Diff 视图"
                      value={settings.default_diff_mode}
                      onChange={(v) => patch('default_diff_mode', v)}
                      options={[
                        { value: 'unified', label: '单栏 Unified' },
                        { value: 'split', label: '双栏 Split' },
                      ]}
                    />
                  }
                />
                <SettingRow
                  label="丢弃变更前二次确认"
                  description="防止在代码工作区中误丢弃尚未提交的文件改动。"
                  control={
                    <ToggleSwitch
                      ariaLabel="丢弃变更前二次确认"
                      checked={settings.confirm_before_discard}
                      onChange={(v) => patch('confirm_before_discard', v)}
                    />
                  }
                />
                <SettingRow
                  label="删除本地仓库默认移入废纸篓"
                  description="优先使用操作系统废纸篓回收，避免不可逆物理删除。"
                  control={
                    <ToggleSwitch
                      ariaLabel="默认移入系统废纸篓"
                      checked={settings.move_deleted_repos_to_trash}
                      onChange={(v) => patch('move_deleted_repos_to_trash', v)}
                    />
                  }
                />
              </div>
            </SurfaceCard>
          )}

          {section === 'batch' && (
            <SurfaceCard
              title="批量调度与网络"
              description="控制批量 Fetch / Pull / 扫描 / 刷新任务的并发度与默认 GitHub 域名。"
            >
              <div className="space-y-1.5">
                <SettingRow
                  label="批量任务最大并发数"
                  description="同时执行的普通批量子任务上限（范围 1–24；删除/移动等高风险操作仍自动限流为 2）。"
                  control={
                    <TextInput
                      type="number"
                      mono
                      elevated
                      min={1}
                      max={24}
                      aria-label="批量任务最大并发数"
                      value={settings.batch_max_concurrency}
                      onChange={(e) =>
                        patch(
                          'batch_max_concurrency',
                          Math.max(1, Math.min(24, Number(e.target.value) || 6))
                        )
                      }
                      className="w-20"
                    />
                  }
                />
                <SettingRow
                  label="默认 GitHub 主机域名"
                  description="用于账号连接与新建企业版远程主机默认值。"
                  control={
                    <TextInput
                      type="text"
                      mono
                      elevated
                      aria-label="默认 GitHub 主机"
                      value={settings.default_github_host}
                      onChange={(e) => patch('default_github_host', e.target.value)}
                      placeholder="github.com"
                      className="w-52"
                    />
                  }
                />
              </div>
            </SurfaceCard>
          )}

          {section === 'diagnostics' && (
            <div className="space-y-6">
              <SurfaceCard
                title="软件更新"
                description="通过 GitHub Releases 检查新版本并自动匹配当前系统安装包。"
                actions={
                  <div className="flex items-center gap-2">
                    {updateResult?.status === 'update_available' && onOpenUpdateModal && (
                      <Button variant="tonal" size="sm" onClick={onOpenUpdateModal}>
                        查看详情 / 下载
                      </Button>
                    )}
                    <Button
                      variant="primary"
                      size="sm"
                      disabled={checkingUpdate}
                      onClick={onCheckUpdate}
                    >
                      {checkingUpdate ? '检查中...' : '立即检查更新'}
                    </Button>
                  </div>
                }
              >
                <div className="space-y-2">
                  <SettingRow
                    label="当前版本"
                    description={updateResult ? updateResult.message : '尚未检查更新'}
                    control={
                      <div className="flex items-center gap-2">
                        <Badge mono>v{diagnostics?.app_version ?? updateResult?.current_version ?? '0.1.0'}</Badge>
                        {updateResult?.status === 'update_available' && updateResult.latest_version && (
                          <Badge tone="accent" mono className="font-medium">
                            新版本 v{updateResult.latest_version}
                          </Badge>
                        )}
                      </div>
                    }
                  />
                  <SettingRow
                    label="启动时自动检查更新"
                    description="静默检查一次最新版本，发现更新时仅在状态栏提示。"
                    control={
                      <ToggleSwitch
                        ariaLabel="启动时自动检查更新"
                        checked={settings.auto_check_updates}
                        onChange={(v) => patch('auto_check_updates', v)}
                      />
                    }
                  />
                  <SettingRow
                    label="更新源仓库 (GitHub)"
                    description="默认指向 ding8400/repo-dock，使用 owner/repo 格式。"
                    control={
                      <TextInput
                        type="text"
                        mono
                        elevated
                        aria-label="更新源仓库"
                        value={settings.update_repo}
                        onChange={(e) => patch('update_repo', e.target.value)}
                        placeholder="ding8400/repo-dock"
                        className="w-56"
                      />
                    }
                  />
                  {settings.ignored_update_version && (
                    <SettingRow
                      label="已忽略的版本"
                      description={`当前已忽略 v${settings.ignored_update_version} 的状态栏提醒。`}
                      control={
                        <Button
                          variant="secondary"
                          size="sm"
                          style={{ backgroundColor: 'var(--surface)' }}
                          onClick={() => patch('ignored_update_version', null)}
                        >
                          取消忽略
                        </Button>
                      }
                    />
                  )}
                </div>
              </SurfaceCard>

              <SurfaceCard
                title="运行时环境诊断"
                description="检查本机 CLI 工具链与本地 SQLite 数据库记录规模。"
                actions={
                  <Button
                    variant="secondary"
                    onClick={loadDiagnostics}
                    style={{ backgroundColor: 'var(--surface)' }}
                  >
                    重新检测
                  </Button>
                }
              >
                {diagLoading && !diagnostics ? (
                  <div className="rd-body" style={{ color: 'var(--text-subtle)' }}>
                    正在检测运行环境...
                  </div>
                ) : diagnostics ? (
                  <div className="space-y-4">
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      {[
                        { label: 'RepoDock 版本', val: `v${diagnostics.app_version}` },
                        { label: 'Git CLI', val: diagnostics.git_version ?? '未检测到' },
                        { label: 'Git LFS', val: diagnostics.git_lfs_version ?? '未安装' },
                        { label: 'GitHub CLI (gh)', val: diagnostics.gh_cli_version ?? '未安装' },
                      ].map((item) => (
                        <div
                          key={item.label}
                          className="rounded-[12px] px-4 py-3.5"
                          style={{ backgroundColor: 'var(--surface)' }}
                        >
                          <div className="rd-meta">{item.label}</div>
                          <div className="font-mono-num mt-1 truncate text-[12px] font-medium">
                            {item.val}
                          </div>
                        </div>
                      ))}
                    </div>

                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-5">
                      {[
                        { label: '本地仓库', count: diagnostics.db_local_repo_count },
                        { label: '远程仓库', count: diagnostics.db_remote_repo_count },
                        { label: '已连接账号', count: diagnostics.db_account_count },
                        { label: '自定义列表', count: diagnostics.db_collection_count },
                        { label: '批量任务记录', count: diagnostics.db_batch_job_count },
                      ].map((stat) => (
                        <div
                          key={stat.label}
                          className="rounded-[12px] px-4 py-3 text-center"
                          style={{ backgroundColor: 'var(--surface)' }}
                        >
                          <div className="font-mono-num text-[18px] font-semibold">
                            {stat.count}
                          </div>
                          <div className="rd-meta mt-0.5">{stat.label}</div>
                        </div>
                      ))}
                    </div>
                  </div>
                ) : null}
              </SurfaceCard>

              <SurfaceCard
                title="数据维护与重置"
                description="清理历史记录或将偏好设置恢复为默认值（不会影响已纳管仓库与账号凭证）。"
              >
                <div className="flex flex-wrap items-center gap-3">
                  <Button
                    variant="secondary"
                    leftIcon={<Trash2 className="h-4 w-4" />}
                    style={{ backgroundColor: 'var(--surface)' }}
                    onClick={async () => {
                      try {
                        const cleared = await getTransport().clearFinishedBatchJobs();
                        onNotify(`已清理 ${cleared} 条已完成/已取消的批量任务记录`);
                        await loadDiagnostics();
                      } catch (e) {
                        onNotify(`清理失败：${String(e)}`);
                      }
                    }}
                  >
                    清理已完成批量任务记录
                  </Button>

                  <Button
                    variant="danger"
                    leftIcon={<RotateCcw className="h-4 w-4" />}
                    onClick={onResetSettings}
                  >
                    恢复默认设置
                  </Button>
                </div>
              </SurfaceCard>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
