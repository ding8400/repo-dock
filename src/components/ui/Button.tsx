import type { ButtonHTMLAttributes, ReactNode } from 'react';
import clsx from 'clsx';

export type ButtonVariant = 'primary' | 'secondary' | 'tonal' | 'ghost' | 'danger';
export type ButtonSize = 'sm' | 'md';

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  leftIcon?: ReactNode;
  rightIcon?: ReactNode;
}

const VARIANT_CLASS: Record<ButtonVariant, string> = {
  primary: 'rd-btn-primary',
  secondary: 'rd-btn-secondary',
  tonal: 'rd-btn-tonal',
  ghost: 'rd-btn-ghost',
  danger: 'rd-btn-danger',
};

const SIZE_CLASS: Record<ButtonSize, string> = {
  sm: 'rd-btn-sm',
  md: 'rd-btn-md',
};

export function Button({
  variant = 'secondary',
  size = 'md',
  leftIcon,
  rightIcon,
  className,
  type = 'button',
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      type={type}
      className={clsx('rd-btn', VARIANT_CLASS[variant], SIZE_CLASS[size], className)}
      {...rest}
    >
      {leftIcon}
      {children}
      {rightIcon}
    </button>
  );
}

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  size?: ButtonSize;
  active?: boolean;
  tone?: 'default' | 'danger';
}

export function IconButton({
  size = 'md',
  active = false,
  tone = 'default',
  className,
  type = 'button',
  style,
  children,
  ...rest
}: IconButtonProps) {
  return (
    <button
      type={type}
      data-active={active ? 'true' : 'false'}
      className={clsx(
        'rd-btn rd-btn-ghost shrink-0 rounded-[8px] p-0',
        size === 'sm' ? 'h-7 w-7' : 'h-8 w-8',
        className
      )}
      style={
        tone === 'danger'
          ? { color: 'var(--danger)', ...style }
          : style
      }
      {...rest}
    >
      {children}
    </button>
  );
}
