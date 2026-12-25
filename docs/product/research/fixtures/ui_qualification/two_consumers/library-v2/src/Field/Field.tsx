import type { ReactElement } from 'react';
import { Input, Text, YStack } from 'tamagui';

/** Stable test API deliberately does not expose Tamagui prop types. */
export interface FieldProps {
  readonly label: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly error?: string;
}
export function Field({ label, value, onChange, error }: FieldProps): ReactElement {
  return <YStack gap={4}><Text color="#08705a">{label}</Text><Input aria-label={label} accessibilityLabel={label} value={value} onChangeText={onChange} />{(error ?? (value.trim() ? undefined : "Required")) ? <Text accessibilityRole="alert">{error ?? "Required"}</Text> : null}</YStack>;
}
