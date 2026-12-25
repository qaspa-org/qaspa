import React, { useId } from 'react';
import { Text, View } from 'react-native';
import { Select as Root, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/registry/uniwind/components/ui/select';
import type { SelectProps } from './types';
import { ThemeContext } from '../../ThemeContext';

export function Select({ label, value, options, onChange, disabled, error }: SelectProps) {
  const id = useId();
  const theme = React.useContext(ThemeContext);
  const labelColor = theme === 'dark' ? '#e8eef6' : '#17202d';
  const selected = options.find(option => option.value === value);
  return <View style={{ gap: 6 }}>
    <Text style={{ color: labelColor }}>{label}</Text>
    <Root value={selected ? { value: selected.value, label: selected.label } : undefined}
      onValueChange={option => { if (option) onChange(option.value); }}>
      <SelectTrigger role="combobox" aria-label={label} aria-invalid={!!error} aria-describedby={error ? id : undefined} disabled={disabled}>
        <SelectValue placeholder="Выберите" />
      </SelectTrigger>
      <SelectContent>{options.map(option => <SelectItem key={option.value} value={option.value} label={option.label} disabled={option.disabled} />)}</SelectContent>
    </Root>
    {error ? <Text nativeID={id}>{error}</Text> : null}
  </View>;
}
