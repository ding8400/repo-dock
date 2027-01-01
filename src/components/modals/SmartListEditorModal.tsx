import { useState } from 'react';
import { Sparkles } from 'lucide-react';
import type { CollectionKind, FilterLogic, FilterPredicate } from '../../types/models';
import {
  Button,
  DialogShell,
  FieldLabel,
  SegmentedControl,
  SelectInput,
  TextInput,
} from '../ui';

interface SmartListEditorModalProps {
  initialKind: CollectionKind;
  onClose: () => void;
  onSave: (name: string, kind: CollectionKind, smartRuleJson: string | null) => void;
}

export function SmartListEditorModal({
  initialKind,
  onClose,
  onSave,
}: SmartListEditorModalProps) {
  const [name, setName] = useState('');
  const [kind, setKind] = useState<CollectionKind>(initialKind);
  const [logic, setLogic] = useState<FilterLogic>('and');
  const [onlyDirty, setOnlyDirty] = useState(true);
  const [onlyUnpushed, setOnlyUnpushed] = useState(false);
  const [onlyUnpublished, setOnlyUnpublished] = useState(false);
  const [inactiveDays, setInactiveDays] = useState('');
  const [groupFilter, setGroupFilter] = useState('');

  const handleSubmit = () => {
    if (!name.trim()) return;
    if (kind === 'static') {
      onSave(name.trim(), 'static', null);
      onClose();
      return;
    }
    const predicates: FilterPredicate[] = [];
    if (onlyDirty) predicates.push({ field: 'is_dirty', value: true });
    if (onlyUnpushed) predicates.push({ field: 'has_unpushed', value: true });
    if (onlyUnpublished) predicates.push({ field: 'is_unpublished', value: true });
    const days = Number(inactiveDays);
    if (inactiveDays.trim() && Number.isFinite(days) && days > 0) {
      predicates.push({ field: 'inactive_days_greater_than', value: Math.floor(days) });
    }
    if (groupFilter.trim()) {
      predicates.push({ field: 'group_equals', value: groupFilter.trim() });
    }
    const json = JSON.stringify({ logic, predicates });
    onSave(name.trim(), 'smart', json);
    onClose();
  };

  return (
    <DialogShell
      title={kind === 'smart' ? '新建智能列表' : '新建自定义列表'}
      icon={<Sparkles className="h-4 w-4 shrink-0" style={{ color: 'var(--primary)' }} />}
      maxWidthClass="max-w-md"
      closeAriaLabel="关闭列表编辑器"
      onClose={onClose}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" disabled={!name.trim()} onClick={handleSubmit}>
            保存列表
          </Button>
        </>
      }
    >
      <div className="space-y-4 py-1 text-[14px]">
        <SegmentedControl<CollectionKind>
          ariaLabel="列表类型"
          value={kind}
          onChange={setKind}
          options={[
            { value: 'static', label: '静态列表' },
            { value: 'smart', label: '智能规则列表' },
          ]}
        />

        <div>
          <FieldLabel>列表名称</FieldLabel>
          <TextInput
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={kind === 'smart' ? '例如 待清理脏仓库' : '例如 本周重点项目'}
            className="w-full"
          />
        </div>

        {kind === 'smart' && (
          <div
            className="space-y-3 rounded-[12px] p-4"
            style={{ backgroundColor: 'var(--surface-row)' }}
          >
            <div className="flex items-center justify-between text-[12px]">
              <span style={{ color: 'var(--text-muted)' }}>匹配逻辑</span>
              <SelectInput
                elevated
                value={logic}
                onChange={(e) => setLogic(e.target.value as FilterLogic)}
                className="py-1 text-[12px]"
              >
                <option value="and">满足全部条件 (AND)</option>
                <option value="or">满足任一条件 (OR)</option>
              </SelectInput>
            </div>
            <label className="flex items-center gap-2.5">
              <input
                type="checkbox"
                checked={onlyDirty}
                onChange={(e) => setOnlyDirty(e.target.checked)}
                className="h-4 w-4 accent-[var(--primary)]"
              />
              <span>存在未提交变更</span>
            </label>
            <label className="flex items-center gap-2.5">
              <input
                type="checkbox"
                checked={onlyUnpushed}
                onChange={(e) => setOnlyUnpushed(e.target.checked)}
                className="h-4 w-4 accent-[var(--primary)]"
              />
              <span>存在未推送提交</span>
            </label>
            <label className="flex items-center gap-2.5">
              <input
                type="checkbox"
                checked={onlyUnpublished}
                onChange={(e) => setOnlyUnpublished(e.target.checked)}
                className="h-4 w-4 accent-[var(--primary)]"
              />
              <span>仅存在于本地（未发布）</span>
            </label>
            <div className="grid grid-cols-2 gap-2.5 pt-1">
              <TextInput
                elevated
                type="number"
                min={1}
                value={inactiveDays}
                onChange={(e) => setInactiveDays(e.target.value)}
                placeholder="未活跃天数 >"
              />
              <TextInput
                elevated
                type="text"
                value={groupFilter}
                onChange={(e) => setGroupFilter(e.target.value)}
                placeholder="所属分组等于..."
              />
            </div>
          </div>
        )}
      </div>
    </DialogShell>
  );
}
