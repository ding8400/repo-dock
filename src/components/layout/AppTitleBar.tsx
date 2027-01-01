import { useEffect, useState } from 'react';
import {
  ListTodo,
  Monitor,
  Moon,
  PanelLeft,
  Pin,
  Search,
  Sun,
  X,
} from 'lucide-react';
import type {
  Account,
  ThemeMode,
  WindowHeaderStyle,
  WorkspaceId,
} from '../../types/models';
import {
  closeWindow,
  getShortcutPrefix,
  hasTauriWindow,
  isNativeMacOverlay,
  minimizeWindow,
  resolveHeaderPlatform,
  setWindowAlwaysOnTop,
  subscribeWindowState,
  toggleMaximizeWindow,
} from '../../lib/bridge/window';
import { IconButton, NavTabs, UserAvatarBadge } from '../ui';

interface AppTitleBarProps {
  headerStyle: WindowHeaderStyle;
  workspace: WorkspaceId;
  onSelectWorkspace: (ws: WorkspaceId) => void;
  studioTabs: { localRepoId: string; label: string }[];
  activeStudioId: string | null;
  onSelectStudioTab: (localRepoId: string) => void;
  onCloseStudioTab: (localRepoId: string) => void;
  onToggleSidebar: () => void;
  onOpenCommandPalette: () => void;
  runningJobCount: number;
  onOpenTasks: () => void;
  themeMode: ThemeMode;
  onCycleThemeMode: () => void;
  defaultAccount: Account | null;
}

function isInteractiveElement(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return Boolean(
    target.closest('button, input, select, textarea, a, [role="button"], nav')
  );
}

function BrandMark() {
  return (
    <svg
      width="20"
      height="20"
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      className="shrink-0"
    >
      <defs>
        <linearGradient id="repodock-energy" x1="0" y1="0" x2="24" y2="24">
          <stop offset="0%" stopColor="#1A73E8" />
          <stop offset="100%" stopColor="#06B6D4" />
        </linearGradient>
      </defs>
      <rect width="24" height="24" rx="6" fill="url(#repodock-energy)" />
      <path
        d="M7 16.5V7.5L12 10.5L17 7.5V16.5L12 13.5L7 16.5Z"
        fill="white"
        fillOpacity="0.95"
      />
    </svg>
  );
}

export function AppTitleBar({
  headerStyle,
  workspace,
  onSelectWorkspace,
  studioTabs,
  activeStudioId,
  onSelectStudioTab,
  onCloseStudioTab,
  onToggleSidebar,
  onOpenCommandPalette,
  runningJobCount,
  onOpenTasks,
  themeMode,
  onCycleThemeMode,
  defaultAccount,
}: AppTitleBarProps) {
  const [pinned, setPinned] = useState(false);
  const [maximized, setMaximized] = useState(false);
  const [focused, setFocused] = useState(true);
  const [fullscreen, setFullscreen] = useState(false);
  const [trafficHover, setTrafficHover] = useState(false);

  const platform = resolveHeaderPlatform(headerStyle);
  const shortcutPrefix = getShortcutPrefix(headerStyle);
  const isMac = platform === 'macos';
  const useNativeMac = isNativeMacOverlay(headerStyle);

  useEffect(() => {
    let unsub: (() => void) | undefined;
    subscribeWindowState((st) => {
      if (typeof st.maximized === 'boolean') setMaximized(st.maximized);
      if (typeof st.focused === 'boolean') setFocused(st.focused);
      if (typeof st.fullscreen === 'boolean') setFullscreen(st.fullscreen);
    }).then((fn) => {
      unsub = fn;
    });
    return () => {
      unsub?.();
    };
  }, []);

  const handleTogglePin = async () => {
    const next = !pinned;
    setPinned(next);
    await setWindowAlwaysOnTop(next);
  };

  const handleToggleMax = async () => {
    const next = await toggleMaximizeWindow();
    setMaximized(next);
  };

  const handleHeaderDoubleClick = (e: React.MouseEvent<HTMLElement>) => {
    if (hasTauriWindow()) return;
    if (isInteractiveElement(e.target)) return;
    handleToggleMax();
  };

  const ThemeIcon =
    themeMode === 'dark' ? Moon : themeMode === 'system' ? Monitor : Sun;
  const themeLabel =
    themeMode === 'dark'
      ? '暗色主题（点击切换跟随系统）'
      : themeMode === 'system'
        ? '跟随系统（点击切换亮色）'
        : '亮色主题（点击切换暗色）';

  const navTabs: { id: WorkspaceId; label: string }[] = [
    { id: 'workbench', label: '仓库' },
    ...(activeStudioId ? [{ id: 'studio' as WorkspaceId, label: '工作区' }] : []),
    { id: 'users', label: '用户与身份' },
    { id: 'settings', label: '系统设置' },
  ];

  return (
    <header
      data-tauri-drag-region
      data-header-platform={platform}
      onDoubleClick={handleHeaderDoubleClick}
      className={`flex shrink-0 items-center justify-between gap-3 select-none ${
        isMac ? 'h-[48px] px-4' : 'h-[44px] pl-4 pr-0'
      }`}
      style={{ backgroundColor: 'transparent' }}
    >
      {/* Left Zone: Window traffic lights (macOS) + Brand + Sidebar Toggle + Quiet Text Nav */}
      <div className="flex min-w-0 items-center gap-2">
        {isMac &&
          (useNativeMac ? (
            <div
              data-tauri-drag-region
              aria-hidden="true"
              className={`shrink-0 transition-[width] duration-[180ms] ease-[cubic-bezier(0.22,1,0.36,1)] ${
                fullscreen ? 'w-0' : 'w-[72px]'
              }`}
            />
          ) : (
            <div
              aria-label="macOS 窗口控制"
              onMouseEnter={() => setTrafficHover(true)}
              onMouseLeave={() => setTrafficHover(false)}
              className="mr-2 flex shrink-0 items-center gap-2"
            >
              <button
                type="button"
                aria-label="关闭窗口"
                onClick={() => closeWindow()}
                className="flex h-3 w-3 items-center justify-center rounded-full transition-opacity duration-[140ms]"
                style={{
                  backgroundColor: focused ? '#ff5f57' : 'var(--border-strong)',
                  boxShadow: focused ? 'inset 0 0 0 0.5px rgba(0,0,0,0.12)' : 'none',
                }}
              >
                {trafficHover && (
                  <svg width="6" height="6" viewBox="0 0 8 8" fill="none" aria-hidden="true">
                    <path d="M1.5 1.5L6.5 6.5M6.5 1.5L1.5 6.5" stroke="#4d0000" strokeWidth="1.4" strokeLinecap="round" />
                  </svg>
                )}
              </button>
              <button
                type="button"
                aria-label="最小化窗口"
                onClick={() => minimizeWindow()}
                className="flex h-3 w-3 items-center justify-center rounded-full transition-opacity duration-[140ms]"
                style={{
                  backgroundColor: focused ? '#febc2e' : 'var(--border-strong)',
                  boxShadow: focused ? 'inset 0 0 0 0.5px rgba(0,0,0,0.12)' : 'none',
                }}
              >
                {trafficHover && (
                  <svg width="6" height="6" viewBox="0 0 8 8" fill="none" aria-hidden="true">
                    <path d="M1.2 4H6.8" stroke="#664000" strokeWidth="1.4" strokeLinecap="round" />
                  </svg>
                )}
              </button>
              <button
                type="button"
                aria-label={maximized ? '还原窗口' : '最大化窗口'}
                onClick={handleToggleMax}
                className="flex h-3 w-3 items-center justify-center rounded-full transition-opacity duration-[140ms]"
                style={{
                  backgroundColor: focused ? '#28c840' : 'var(--border-strong)',
                  boxShadow: focused ? 'inset 0 0 0 0.5px rgba(0,0,0,0.12)' : 'none',
                }}
              >
                {trafficHover && (
                  <svg width="6" height="6" viewBox="0 0 8 8" fill="none" aria-hidden="true">
                    {maximized ? (
                      <path d="M1.5 4.5H3.5V6.5M6.5 3.5H4.5V1.5" stroke="#004d10" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
                    ) : (
                      <path d="M1.6 3.6V1.6H3.6M6.4 4.4V6.4H4.4" stroke="#004d10" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
                    )}
                  </svg>
                )}
              </button>
            </div>
          ))}

        <IconButton
          aria-label="切换侧边栏"
          title={`切换侧边栏 (${shortcutPrefix}B)`}
          onClick={onToggleSidebar}
        >
          <PanelLeft className="h-4 w-4" />
        </IconButton>

        <button
          type="button"
          onClick={() => onSelectWorkspace('workbench')}
          className="m3-transition flex shrink-0 items-center gap-2 rounded-[8px] px-1.5 py-1 hover:bg-[var(--surface-row)]"
        >
          <BrandMark />
          <span
            className="text-[14px] font-bold leading-none tracking-[-0.02em]"
            style={{ color: 'var(--text-primary)' }}
          >
            RepoDock
          </span>
        </button>

        {/* Quiet Editorial Minimal Text Navigation */}
        <NavTabs
          ariaLabel="主工作区导航"
          items={navTabs}
          activeId={workspace}
          onSelect={onSelectWorkspace}
          className="ml-4 hidden md:flex"
        />

        {studioTabs.length > 0 && workspace === 'studio' && (
          <div className="ml-2 hidden items-center gap-1 overflow-x-auto xl:flex">
            {studioTabs.slice(0, 3).map((tab) => {
              const active = tab.localRepoId === activeStudioId;
              return (
                <div
                  key={tab.localRepoId}
                  className="m3-transition inline-flex max-w-[140px] items-center gap-1 rounded-[8px] px-2.5 py-1 text-[12px]"
                  style={{
                    backgroundColor: active ? 'var(--accent-soft)' : 'transparent',
                    color: active ? 'var(--primary)' : 'var(--text-muted)',
                  }}
                >
                  <button
                    type="button"
                    onClick={() => onSelectStudioTab(tab.localRepoId)}
                    className="truncate font-medium"
                  >
                    {tab.label}
                  </button>
                  <button
                    type="button"
                    aria-label={`关闭窗口标签 ${tab.label}`}
                    onClick={() => onCloseStudioTab(tab.localRepoId)}
                    className="rounded p-0.5 hover:bg-black/10"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Center Drag Handle Spacer */}
      <div className="h-full min-w-[24px] flex-1" data-tauri-drag-region />

      {/* Right Zone: Minimal Command Trigger, Tasks, Pin, Theme, Avatar, Windows Controls */}
      <div className="flex shrink-0 items-center gap-1.5">
        <button
          type="button"
          aria-label="打开命令面板"
          onClick={onOpenCommandPalette}
          className="m3-transition flex h-8 items-center gap-2 rounded-[8px] px-2.5 text-[12px] hover:bg-[var(--surface-row-hover)]"
          style={{
            backgroundColor: 'var(--surface-subtle)',
            color: 'var(--text-muted)',
          }}
        >
          <Search className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--text-subtle)' }} />
          <span className="hidden sm:inline">搜索或命令</span>
          <kbd
            className="font-mono-num rounded-[6px] px-1.5 py-0.5 text-[12px] leading-none"
            style={{
              backgroundColor: 'var(--surface)',
              color: 'var(--text-subtle)',
            }}
          >
            {shortcutPrefix}K
          </kbd>
        </button>

        <button
          type="button"
          aria-label="打开任务中心"
          onClick={onOpenTasks}
          className={`m3-transition inline-flex h-8 items-center gap-1.5 rounded-[8px] px-2.5 text-[12px] font-medium ${
            runningJobCount > 0 ? 'm3-energy-bar' : 'hover:bg-[var(--surface-row)]'
          }`}
          style={
            runningJobCount > 0 ? undefined : { color: 'var(--text-muted)' }
          }
        >
          {runningJobCount > 0 ? (
            <span className="energy-dot h-2 w-2 rounded-full bg-current" />
          ) : (
            <ListTodo className="h-4 w-4" />
          )}
          {runningJobCount > 0 && (
            <span className="font-mono-num">{runningJobCount}</span>
          )}
        </button>

        <IconButton
          aria-label="窗口置顶"
          title={pinned ? '取消窗口置顶' : '窗口置顶'}
          active={pinned}
          onClick={handleTogglePin}
        >
          <Pin className="h-3.5 w-3.5" />
        </IconButton>

        <IconButton
          aria-label="切换主题模式"
          title={themeLabel}
          onClick={onCycleThemeMode}
        >
          <ThemeIcon className="h-4 w-4" />
        </IconButton>

        <button
          type="button"
          aria-label="查看用户与身份"
          title={defaultAccount ? `账号：${defaultAccount.login}` : '用户与身份管理'}
          onClick={() => onSelectWorkspace('users')}
          className="m3-transition inline-flex h-8 w-8 items-center justify-center rounded-[8px] hover:bg-[var(--surface-row)]"
          style={{
            backgroundColor: workspace === 'users' ? 'var(--accent-soft)' : 'transparent',
          }}
        >
          <UserAvatarBadge
            name={defaultAccount?.login ?? 'G'}
            avatarUrl={defaultAccount?.avatar_url}
            size={24}
          />
        </button>

        {!isMac && (
          <div
            aria-label="Windows 窗口控制"
            className="ml-1 flex h-[44px] shrink-0 items-center"
          >
            <button
              type="button"
              aria-label="最小化窗口"
              onClick={() => minimizeWindow()}
              className="inline-flex h-[44px] w-[46px] items-center justify-center transition-colors duration-[140ms] hover:bg-[var(--surface-row)]"
              style={{ color: 'var(--text-muted)' }}
            >
              <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
                <path d="M1 5H9" stroke="currentColor" strokeWidth="1" strokeLinecap="round" />
              </svg>
            </button>
            <button
              type="button"
              aria-label={maximized ? '还原窗口' : '最大化窗口'}
              onClick={handleToggleMax}
              className="inline-flex h-[44px] w-[46px] items-center justify-center transition-colors duration-[140ms] hover:bg-[var(--surface-row)]"
              style={{ color: 'var(--text-muted)' }}
            >
              {maximized ? (
                <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
                  <rect x="1.5" y="3" width="5.5" height="5.5" stroke="currentColor" strokeWidth="1" />
                  <path d="M3.5 3V1.5H8.5V6.5H7" stroke="currentColor" strokeWidth="1" />
                </svg>
              ) : (
                <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
                  <rect x="1.5" y="1.5" width="7" height="7" stroke="currentColor" strokeWidth="1" />
                </svg>
              )}
            </button>
            <button
              type="button"
              aria-label="关闭窗口"
              onClick={() => closeWindow()}
              className="inline-flex h-[44px] w-[46px] items-center justify-center transition-colors duration-[140ms] hover:bg-[#E81123] hover:text-white"
              style={{ color: 'var(--text-muted)' }}
            >
              <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
                <path d="M1.5 1.5L8.5 8.5M8.5 1.5L1.5 8.5" stroke="currentColor" strokeWidth="1" strokeLinecap="round" />
              </svg>
            </button>
          </div>
        )}
      </div>
    </header>
  );
}
