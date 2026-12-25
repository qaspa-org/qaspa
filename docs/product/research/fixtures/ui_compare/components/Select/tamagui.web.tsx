import React, { useId } from 'react';
import { Text, View } from 'react-native';
import { Select as Root } from 'tamagui';
import type { SelectProps } from './types';
import { ThemeContext } from '../../ThemeContext';

export function Select({ label, value, options, onChange, disabled, error }: SelectProps) {
  const id = useId();
  const theme = React.useContext(ThemeContext);
  const labelColor = theme === 'dark' ? '#e8eef6' : '#17202d';
  return <View style={{ gap: 6 }}><Text style={{ color: labelColor }}>{label}</Text>
    <Root value={value} onValueChange={next => { if (typeof next === 'string') onChange(next); }}>
      <Root.Trigger aria-label={label} aria-invalid={!!error} aria-describedby={error ? id : undefined} disabled={disabled}>
        <Root.Value placeholder="Выберите" />
      </Root.Trigger>
      <Root.Content><Root.Viewport>{options.map(option => <Root.Item key={option.value} value={option.value} disabled={option.disabled}>
        <Root.ItemText>{option.label}</Root.ItemText></Root.Item>)}</Root.Viewport></Root.Content>
    </Root>
    {error ? <Text nativeID={id}>{error}</Text> : null}
  </View>;
}
