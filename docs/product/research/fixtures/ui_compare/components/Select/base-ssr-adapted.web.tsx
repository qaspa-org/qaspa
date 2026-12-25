import React, { useId } from 'react';
import { Select as BaseSelect } from '@base-ui/react/select';
import type { SelectProps } from './types';

export function Select({ label, value, options, onChange, disabled, error }: SelectProps) {
  const errorId = useId();
  const items = options.map(({ value, label }) => ({ value, label }));
  return <BaseSelect.Root items={items} value={value} disabled={disabled}
    onValueChange={(next) => { if (next != null) onChange(next); }}>
    <div className="ui-field">
      <BaseSelect.Label className="ui-label">{label}</BaseSelect.Label>
      <BaseSelect.Trigger className="ui-trigger" aria-label={label} aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : undefined}>
        <BaseSelect.Value /><span aria-hidden="true">⌄</span>
      </BaseSelect.Trigger>
      {error ? <span id={errorId} className="ui-error">{error}</span> : null}
    </div>
    <BaseSelect.Portal><BaseSelect.Positioner sideOffset={4} className="ui-positioner">
      <BaseSelect.Popup className="ui-popup">
        {options.map((item) => <BaseSelect.Item className="ui-option" key={item.value}
          value={item.value} disabled={item.disabled}><BaseSelect.ItemText>{item.label}</BaseSelect.ItemText></BaseSelect.Item>)}
      </BaseSelect.Popup>
    </BaseSelect.Positioner></BaseSelect.Portal>
  </BaseSelect.Root>;
}
