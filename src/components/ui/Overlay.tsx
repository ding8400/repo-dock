import { Component, useEffect, type ErrorInfo, type ReactNode } from 'react';
import { AlertTriangle, X } from 'lucide-react';
import clsx from 'clsx';
import { Button } from './Button';

export function DialogShell({
  ariaLabel,
  title,
  icon,
  maxWidthClass = 'max-w-lg',
  closeAriaLabel = '关闭对话框',
  onClose,
  footer,
  children,
}: {
  ariaLabel?: string;
  title: ReactNode;
  icon?: ReactNode;
  maxWidthClass?: string;
  closeAriaLabel?: string;
  onClose: () => void;
  footer?: ReactNode;
  children: ReactNode;
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={ariaLabel}
      onClick={onClose}
      className="rd-dialog-scrim fixed inset-0 z-50 flex items-center justify-center p-4"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className={clsx(
          'rd-dialog-panel flex max-h-[86vh] w-full flex-col overflow-hidden',
          maxWidthClass
        )}
      >
        <div className="flex shrink-0 items-center justify-between gap-3 px-6 pt-5 pb-3">
          <div className="flex min-w-0 items-center gap-2.5">
            {icon}
            <h2 className="rd-title truncate">{title}</h2>
          </div>
          <button
            type="button"
            aria-label={closeAriaLabel}
            onClick={onClose}
            className="rd-btn rd-btn-ghost h-8 w-8 shrink-0 rounded-[8px] p-0"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-6 py-2">{children}</div>

        {footer && (
          <div className="flex shrink-0 items-center justify-end gap-2.5 px-6 pt-4 pb-5">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}

export function DrawerShell({
  ariaLabel,
  header,
  widthClass = 'w-[440px]',
  closeAriaLabel = '关闭面板',
  onClose,
  children,
}: {
  ariaLabel: string;
  header: ReactNode;
  widthClass?: string;
  closeAriaLabel?: string;
  onClose: () => void;
  children: ReactNode;
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  return (
    <div
      role="complementary"
      aria-label={ariaLabel}
      className={clsx(
        'rd-drawer-panel fixed bottom-0 right-0 top-[var(--titlebar-h,48px)] z-40 flex max-w-[95vw] flex-col overflow-hidden',
        widthClass
      )}
    >
      <div className="flex h-14 shrink-0 items-center justify-between gap-2 px-6">
        <div className="min-w-0 flex-1">{header}</div>
        <button
          type="button"
          aria-label={closeAriaLabel}
          onClick={onClose}
          className="rd-btn rd-btn-ghost h-8 w-8 shrink-0 rounded-[8px] p-0"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
      {children}
    </div>
  );
}

interface ErrorBoundaryProps {
  children: ReactNode;
  resetKey?: string;
  onRecover?: () => void;
}

interface ErrorBoundaryState {
  error: Error | null;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error('[RepoDock ErrorBoundary]', error, info);
  }

  componentDidUpdate(prevProps: ErrorBoundaryProps) {
    if (prevProps.resetKey !== this.props.resetKey && this.state.error) {
      this.setState({ error: null });
    }
  }

  handleRecover = () => {
    this.setState({ error: null });
    this.props.onRecover?.();
  };

  render() {
    if (this.state.error) {
      return (
        <div className="flex h-full w-full flex-col items-center justify-center p-8 text-center">
          <div
            className="mb-4 flex h-12 w-12 items-center justify-center rounded-[14px]"
            style={{
              backgroundColor: 'var(--danger-soft)',
              color: 'var(--danger)',
            }}
          >
            <AlertTriangle className="h-6 w-6" />
          </div>
          <h2 className="rd-heading">当前视图发生异常</h2>
          <p className="rd-meta mt-2 max-w-md break-all">
            {this.state.error.message || '未知界面错误'}
          </p>
          <div className="mt-5 flex items-center gap-3">
            <Button variant="primary" onClick={this.handleRecover}>
              返回工作台
            </Button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}
