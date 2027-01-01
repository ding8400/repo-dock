import {
  useEffect,
  useRef,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
  type TextareaHTMLAttributes,
} from 'react';
import { Search, X } from 'lucide-react';
import clsx from 'clsx';

export function FieldLabel({
  children,
  htmlFor,
  className,
}: {
  children: ReactNode;
  htmlFor?: string;
  className?: string;
}) {
  return (
    <label
      htmlFor={htmlFor}
      className={clsx('mb-1.5 block text-[12px] font-medium', className)}
      style={{ color: 'var(--text-muted)' }}
    >
      {children}
    </label>
  );
}

export interface TextInputProps extends InputHTMLAttributes<HTMLInputElement> {
  mono?: boolean;
  elevated?: boolean;
}

export function TextInput({
  mono = false,
  elevated = false,
  className,
  ...rest
}: TextInputProps) {
  return (
    <input
      className={clsx(
        'rd-input px-3.5 py-2',
        mono && 'font-mono-num',
        elevated && 'rd-input-elevated',
        className
      )}
      {...rest}
    />
  );
}

export interface TextAreaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  mono?: boolean;
  elevated?: boolean;
}

export function TextArea({
  mono = false,
  elevated = false,
  className,
  ...rest
}: TextAreaProps) {
  return (
    <textarea
      className={clsx(
        'rd-input px-3.5 py-2',
        mono && 'font-mono-num',
        elevated && 'rd-input-elevated',
        className
      )}
      {...rest}
    />
  );
}

export interface SelectInputProps extends SelectHTMLAttributes<HTMLSelectElement> {
  mono?: boolean;
  elevated?: boolean;
}

export function SelectInput({
  mono = false,
  elevated = false,
  className,
  children,
  ...rest
}: SelectInputProps) {
  return (
    <select
      className={clsx(
        'rd-input px-3.5 py-2 cursor-pointer',
        mono && 'font-mono-num',
        elevated && 'rd-input-elevated',
        className
      )}
      {...rest}
    >
      {children}
    </select>
  );
}

export function SearchInput({
  value,
  onChange,
  placeholder,
  ariaLabel,
  className,
}: {
  value: string;
  onChange: (next: string) => void;
  placeholder?: string;
  ariaLabel?: string;
  className?: string;
}) {
  return (
    <div className={clsx('relative flex items-center', className)}>
      <Search
        className="pointer-events-none absolute left-3.5 h-4 w-4"
        style={{ color: 'var(--text-subtle)' }}
      />
      <input
        type="search"
        aria-label={ariaLabel}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        className="rd-input w-full py-2 pl-10 pr-9"
      />
      {value && (
        <button
          type="button"
          aria-label="清除搜索"
          onClick={() => onChange('')}
          className="rd-btn rd-btn-ghost absolute right-1.5 h-6 w-6 rounded-[6px] p-0"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      )}
    </div>
  );
}

export interface CheckboxProps {
  checked: boolean;
  indeterminate?: boolean;
  onToggle: (shiftKey: boolean) => void;
  ariaLabel?: string;
  className?: string;
}

export function Checkbox({
  checked,
  indeterminate = false,
  onToggle,
  ariaLabel,
  className,
}: CheckboxProps) {
  const ref = useRef<HTMLInputElement | null>(null);
  const shiftRef = useRef(false);

  useEffect(() => {
    if (ref.current) {
      ref.current.indeterminate = indeterminate && !checked;
    }
  }, [indeterminate, checked]);

  return (
    <span
      className={clsx(
        'inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[8px] cursor-pointer hover:bg-[var(--surface-row-hover)]/60',
        className
      )}
      onClick={(e) => {
        e.stopPropagation();
        if (e.target === ref.current) return;
        onToggle(e.shiftKey);
      }}
      onDoubleClick={(e) => e.stopPropagation()}
    >
      <input
        ref={ref}
        type="checkbox"
        aria-label={ariaLabel}
        checked={checked}
        onMouseDown={(e) => {
          shiftRef.current = e.shiftKey;
        }}
        onClick={(e) => {
          e.stopPropagation();
          shiftRef.current = e.shiftKey;
        }}
        onDoubleClick={(e) => e.stopPropagation()}
        onChange={() => onToggle(shiftRef.current)}
        className="h-4 w-4 cursor-pointer rounded accent-[var(--primary)]"
      />
    </span>
  );
}
