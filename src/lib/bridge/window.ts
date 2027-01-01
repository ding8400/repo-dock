import type { WindowHeaderStyle } from '../../types/models';

export type DesktopPlatform = 'macos' | 'windows' | 'linux';

export function hasTauriWindow(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function detectDesktopPlatform(): DesktopPlatform {
  if (typeof navigator === 'undefined') return 'macos';
  const nav = navigator as Navigator & {
    userAgentData?: { platform?: string };
  };
  const raw = `${nav.userAgentData?.platform ?? ''} ${navigator.platform ?? ''} ${navigator.userAgent ?? ''}`.toLowerCase();
  if (raw.includes('mac')) return 'macos';
  if (raw.includes('win')) return 'windows';
  return 'linux';
}

export function resolveHeaderPlatform(style: WindowHeaderStyle): 'macos' | 'windows' {
  if (style === 'macos') return 'macos';
  if (style === 'windows') return 'windows';
  return detectDesktopPlatform() === 'macos' ? 'macos' : 'windows';
}

export function isNativeMacOverlay(style: WindowHeaderStyle): boolean {
  return (
    hasTauriWindow() &&
    detectDesktopPlatform() === 'macos' &&
    resolveHeaderPlatform(style) === 'macos'
  );
}

export async function syncNativeWindowChrome(style: WindowHeaderStyle): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const win = getCurrentWindow();
    if (detectDesktopPlatform() === 'macos') {
      await win.setDecorations(resolveHeaderPlatform(style) === 'macos');
    } else {
      await win.setDecorations(false);
    }
  } catch {
    // No-op if permission unavailable or outside desktop shell
  }
}

export function getShortcutPrefix(style: WindowHeaderStyle): '⌘' | 'Ctrl+' {
  return resolveHeaderPlatform(style) === 'macos' ? '⌘' : 'Ctrl+';
}

export async function minimizeWindow(): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().minimize();
  } catch {
    // No-op outside desktop shell
  }
}

export async function toggleMaximizeWindow(): Promise<boolean> {
  if (!hasTauriWindow()) return false;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return await win.isMaximized();
  } catch {
    return false;
  }
}

export async function isWindowMaximized(): Promise<boolean> {
  if (!hasTauriWindow()) return false;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    return await getCurrentWindow().isMaximized();
  } catch {
    return false;
  }
}

export async function closeWindow(): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().close();
  } catch {
    // No-op outside desktop shell
  }
}

export async function setWindowAlwaysOnTop(pinned: boolean): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().setAlwaysOnTop(pinned);
  } catch {
    // No-op outside desktop shell
  }
}

export async function startWindowDrag(): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().startDragging();
  } catch {
    // No-op outside desktop shell
  }
}

export async function subscribeWindowState(
  cb: (state: { maximized?: boolean; focused?: boolean; fullscreen?: boolean }) => void
): Promise<() => void> {
  if (!hasTauriWindow()) return () => {};
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const win = getCurrentWindow();
    const [initialMax, initialFull] = await Promise.all([
      win.isMaximized().catch(() => false),
      win.isFullscreen().catch(() => false),
    ]);
    cb({ maximized: initialMax, focused: true, fullscreen: initialFull });

    const unResized = await win.onResized(async () => {
      const [maximized, fullscreen] = await Promise.all([
        win.isMaximized().catch(() => false),
        win.isFullscreen().catch(() => false),
      ]);
      cb({ maximized, fullscreen });
    });
    const unFocus = await win.onFocusChanged(({ payload }) => {
      cb({ focused: payload });
    });

    return () => {
      unResized();
      unFocus();
    };
  } catch {
    return () => {};
  }
}
