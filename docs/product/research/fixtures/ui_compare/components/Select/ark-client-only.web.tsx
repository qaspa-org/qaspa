import React, { useId, useSyncExternalStore } from 'react';
import { Select as ArkSelect, createListCollection } from '@ark-ui/react/select';
import { Portal } from '@ark-ui/react/portal';
import type { SelectProps } from './types';

const subscribe = () => () => {};
const clientSnapshot = () => true;
const serverSnapshot = () => false;

// SSR renders only a disabled public-value placeholder. After hydration the
// real Ark control mounts client-side; this deliberately trades no-JS
// interactivity for avoiding hydration of the complex portal/positioner.
export function Select(props: SelectProps) {
  const mounted = useSyncExternalStore(subscribe, clientSnapshot, serverSnapshot);
  const fallbackErrorId = useId();
  if (!mounted) {
    const selected = props.options.find(item => item.value === props.value)?.label ?? '';
    return <div className="ui-field">
      <span className="ui-label">{props.label}</span>
      <button type="button" role="combobox" className="ui-trigger" aria-label={props.label}
        aria-expanded="false" aria-invalid={props.error ? true : undefined}
        aria-describedby={props.error ? fallbackErrorId : undefined} disabled>
        <span>{selected}</span><span aria-hidden="true">⌄</span>
      </button>
      {props.error ? <span id={fallbackErrorId} className="ui-error">{props.error}</span> : null}
    </div>;
  }
  return <ClientSelect {...props} />;
}

function ClientSelect({ label, value, options, onChange, disabled, error }: SelectProps) {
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
