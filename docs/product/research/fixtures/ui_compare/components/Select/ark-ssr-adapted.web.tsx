import React, { useId } from 'react';
import { Select as ArkSelect, createListCollection } from '@ark-ui/react/select';
import { Portal } from '@ark-ui/react/portal';
import type { SelectProps } from './types';

export function Select({ label, value, options, onChange, disabled, error }: SelectProps) {
  const errorId = useId();
  const collection = createListCollection({ items: options.map((item) => ({ ...item })) });
  return <ArkSelect.Root lazyMount unmountOnExit collection={collection} value={[value]} disabled={disabled}
    onValueChange={(details: { value: string[] }) => { const next = details.value[0]; if (next != null) onChange(next); }}>
    <div className="ui-field">
      <ArkSelect.Label className="ui-label">{label}</ArkSelect.Label>
      <ArkSelect.Control><ArkSelect.Trigger className="ui-trigger" aria-label={label} aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : undefined}>
        <ArkSelect.ValueText /><span aria-hidden="true">⌄</span>
      </ArkSelect.Trigger></ArkSelect.Control>
      {error ? <span id={errorId} className="ui-error">{error}</span> : null}
    </div>
    <Portal><ArkSelect.Positioner className="ui-positioner"><ArkSelect.Content className="ui-popup">
      {collection.items.map((item) => <ArkSelect.Item className="ui-option" key={item.value} item={item}>
        <ArkSelect.ItemText>{item.label}</ArkSelect.ItemText>
      </ArkSelect.Item>)}
    </ArkSelect.Content></ArkSelect.Positioner></Portal>
    <ArkSelect.HiddenSelect />
  </ArkSelect.Root>;
}
