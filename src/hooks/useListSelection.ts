import { useCallback, useEffect, useMemo, useState } from 'react';
import type React from 'react';

interface UseListSelectionOptions {
  keys: string[];
  selectedKeys: Set<string>;
  onSelectedKeysChange: (next: Set<string>) => void;
  onActivateKey?: (key: string) => void;
}

function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName.toLowerCase();
  return (
    tag === 'input' ||
    tag === 'textarea' ||
    tag === 'select' ||
    target.isContentEditable
  );
}

export function useListSelection({
  keys,
  selectedKeys,
  onSelectedKeysChange,
  onActivateKey,
}: UseListSelectionOptions) {
  const [anchorKey, setAnchorKey] = useState<string | null>(null);
  const [multiSelectMode, setMultiSelectMode] = useState(false);

  const keySet = useMemo(() => new Set(keys), [keys]);
  const keyIndex = useMemo(() => {
    const m = new Map<string, number>();
    keys.forEach((k, i) => m.set(k, i));
    return m;
  }, [keys]);

  // Prune stale selections when list changes (e.g. search/filter shrinks entries)
  useEffect(() => {
    if (selectedKeys.size === 0) return;
    let changed = false;
    const pruned = new Set<string>();
    selectedKeys.forEach((k) => {
      if (keySet.has(k)) {
        pruned.add(k);
      } else {
        changed = true;
      }
    });
    if (changed) {
      onSelectedKeysChange(pruned);
    }
    if (anchorKey && !keySet.has(anchorKey)) {
      setAnchorKey(null);
    }
  }, [anchorKey, keySet, onSelectedKeysChange, selectedKeys]);

  const selectedCount = useMemo(() => {
    let count = 0;
    for (const k of keys) {
      if (selectedKeys.has(k)) count += 1;
    }
    return count;
  }, [keys, selectedKeys]);

  const allSelected = keys.length > 0 && selectedCount === keys.length;
  const someSelected = selectedCount > 0 && selectedCount < keys.length;

  const clearSelection = useCallback(() => {
    onSelectedKeysChange(new Set());
    setAnchorKey(null);
    setMultiSelectMode(false);
  }, [onSelectedKeysChange]);

  const toggleAll = useCallback(() => {
    if (allSelected) {
      onSelectedKeysChange(new Set());
      setAnchorKey(null);
    } else {
      onSelectedKeysChange(new Set(keys));
      if (keys.length > 0) setAnchorKey(keys[0]);
    }
  }, [allSelected, keys, onSelectedKeysChange]);

  const selectRange = useCallback(
    (fromKey: string | null, toIndex: number, base: Set<string>) => {
      const anchorIdx = fromKey !== null ? keyIndex.get(fromKey) : undefined;
      const start = anchorIdx !== undefined ? Math.min(anchorIdx, toIndex) : toIndex;
      const end = anchorIdx !== undefined ? Math.max(anchorIdx, toIndex) : toIndex;
      const next = new Set(base);
      for (let i = start; i <= end; i++) {
        if (i >= 0 && i < keys.length) {
          next.add(keys[i]);
        }
      }
      return next;
    },
    [keyIndex, keys]
  );

  const handleRowClick = useCallback(
    (idx: number, key: string, e: React.MouseEvent) => {
      if (e.shiftKey && anchorKey !== null && keyIndex.has(anchorKey)) {
        onSelectedKeysChange(selectRange(anchorKey, idx, selectedKeys));
        return;
      }
      if (e.metaKey || e.ctrlKey || multiSelectMode) {
        const next = new Set(selectedKeys);
        if (next.has(key)) next.delete(key);
        else next.add(key);
        onSelectedKeysChange(next);
        setAnchorKey(key);
        return;
      }
      // Single-select mode: clicking the only selected row deselects it (only on single click, not double-click)
      if (e.detail === 1 && selectedKeys.size === 1 && selectedKeys.has(key)) {
        onSelectedKeysChange(new Set());
        setAnchorKey(null);
        return;
      }
      onSelectedKeysChange(new Set([key]));
      setAnchorKey(key);
    },
    [anchorKey, keyIndex, multiSelectMode, onSelectedKeysChange, selectRange, selectedKeys]
  );

  const handleCheckboxToggle = useCallback(
    (idx: number, key: string, shiftKey: boolean) => {
      if (shiftKey && anchorKey !== null && keyIndex.has(anchorKey)) {
        onSelectedKeysChange(selectRange(anchorKey, idx, selectedKeys));
        return;
      }
      const next = new Set(selectedKeys);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      onSelectedKeysChange(next);
      setAnchorKey(key);
    },
    [anchorKey, keyIndex, onSelectedKeysChange, selectRange, selectedKeys]
  );

  const toggleMultiSelectMode = useCallback(() => {
    setMultiSelectMode((prev) => !prev);
  }, []);

  // Keyboard selection shortcuts: Cmd/Ctrl+A, Escape, ArrowUp/ArrowDown (+Shift)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (isTypingTarget(e.target)) return;
      if (document.querySelector('[role="dialog"]')) return;
      if (keys.length === 0) return;

      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === 'a') {
        e.preventDefault();
        onSelectedKeysChange(new Set(keys));
        setAnchorKey(keys[0]);
        return;
      }
      if (e.key === 'Escape' && (selectedKeys.size > 0 || multiSelectMode)) {
        e.preventDefault();
        clearSelection();
        return;
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        const currentIdx =
          anchorKey !== null && keyIndex.has(anchorKey)
            ? keyIndex.get(anchorKey)!
            : e.key === 'ArrowDown'
              ? -1
              : keys.length;
        const nextIdx =
          e.key === 'ArrowDown'
            ? Math.min(keys.length - 1, currentIdx + 1)
            : Math.max(0, currentIdx - 1);
        const nextKey = keys[nextIdx];
        if (e.shiftKey) {
          onSelectedKeysChange(selectRange(anchorKey ?? nextKey, nextIdx, selectedKeys));
        } else {
          onSelectedKeysChange(new Set([nextKey]));
        }
        setAnchorKey(nextKey);
        return;
      }
      if (e.key === 'Enter' && selectedKeys.size === 1 && onActivateKey) {
        const onlyKey = Array.from(selectedKeys)[0];
        if (keySet.has(onlyKey)) {
          onActivateKey(onlyKey);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    anchorKey,
    clearSelection,
    keyIndex,
    keySet,
    keys,
    multiSelectMode,
    onActivateKey,
    onSelectedKeysChange,
    selectRange,
    selectedKeys,
  ]);

  return {
    selectedCount,
    allSelected,
    someSelected,
    multiSelectMode,
    toggleAll,
    toggleMultiSelectMode,
    clearSelection,
    handleRowClick,
    handleCheckboxToggle,
  };
}
