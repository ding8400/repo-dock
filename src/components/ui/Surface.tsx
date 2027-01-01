import type { ReactNode } from 'react';
import clsx from 'clsx';

export function SurfaceCard({
  title,
  description,
  actions,
  children,
  className,
}: {
  title?: string;
  description?: string;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section
      className={clsx('rounded-[14px] p-6', className)}
      style={{ backgroundColor: 'var(--surface-row)' }}
    >
      {(title || description || actions) && (
        <div className="mb-5 flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0">
            {title && <h3 className="rd-heading">{title}</h3>}
            {description && (
              <p className="rd-meta mt-1 max-w-[64ch]">{description}</p>
            )}
          </div>
          {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
        </div>
      )}
      {children}
    </section>
  );
}

export function SettingRow({
  label,
  description,
  control,
}: {
  label: string;
  description?: string;
  control: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-6 py-3.5 first:pt-0 last:pb-0">
      <div className="min-w-0 flex-1">
        <div className="rd-body font-medium">{label}</div>
        {description && (
          <div className="rd-meta mt-1 max-w-[56ch]">{description}</div>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-2">{control}</div>
    </div>
  );
}

export type BadgeTone = 'neutral' | 'accent' | 'success' | 'warning' | 'danger';

const BADGE_CLASS: Record<BadgeTone, string> = {
  neutral: 'rd-badge-neutral',
  accent: 'rd-badge-accent',
  success: 'rd-badge-success',
  warning: 'rd-badge-warning',
  danger: 'rd-badge-danger',
};

export function Badge({
  tone = 'neutral',
  mono = false,
  icon,
  title,
  className,
  children,
}: {
  tone?: BadgeTone;
  mono?: boolean;
  icon?: ReactNode;
  title?: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <span
      title={title}
      className={clsx('rd-badge', BADGE_CLASS[tone], mono && 'font-mono-num', className)}
    >
      {icon}
      {children}
    </span>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  actions,
  className,
}: {
  icon?: ReactNode;
  title: string;
  description?: string;
  actions?: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={clsx(
        'flex h-full min-h-[280px] flex-col items-center justify-center px-6 text-center',
        className
      )}
    >
      {icon && (
        <div
          className="mb-4 flex h-12 w-12 items-center justify-center rounded-[14px]"
          style={{
            backgroundColor: 'var(--surface-row)',
            color: 'var(--text-subtle)',
          }}
        >
          {icon}
        </div>
      )}
      <h2 className="rd-heading">{title}</h2>
      {description && (
        <p className="rd-meta mt-1.5 max-w-sm">{description}</p>
      )}
      {actions && <div className="mt-5 flex items-center gap-3">{actions}</div>}
    </div>
  );
}

export interface NavTabItem<T extends string> {
  id: T;
  label: string;
  icon?: ReactNode;
}

export function NavTabs<T extends string>({
  items,
  activeId,
  onSelect,
  ariaLabel,
  className,
}: {
  items: NavTabItem<T>[];
  activeId: T;
  onSelect: (id: T) => void;
  ariaLabel?: string;
  className?: string;
}) {
  return (
    <nav aria-label={ariaLabel} className={clsx('flex items-center gap-6', className)}>
      {items.map((item) => {
        const active = item.id === activeId;
        return (
          <button
            key={item.id}
            type="button"
            aria-current={active ? 'page' : undefined}
            onClick={() => onSelect(item.id)}
            className="relative inline-flex items-center gap-1.5 py-2 text-[14px] leading-none whitespace-nowrap transition-colors duration-[160ms] ease-[cubic-bezier(0.22,1,0.36,1)]"
            style={{
              color: active ? 'var(--text-primary)' : 'var(--text-subtle)',
              fontWeight: active ? 600 : 500,
            }}
          >
            {item.icon}
            <span>{item.label}</span>
            {active && <span className="nav-active-indicator" aria-hidden="true" />}
          </button>
        );
      })}
    </nav>
  );
}
