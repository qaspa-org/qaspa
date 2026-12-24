import { useEffect, useState } from 'react';
import { Select, Text, YStack } from 'tamagui';

/** Synthetic SSR select; initial value remains labelled while choices load. */
export function QualificationSelect() {
  const [value, setValue] = useState('qsp');
  const [ready, setReady] = useState(false);
  const [changes, setChanges] = useState(0);
  useEffect(() => { const timer = setTimeout(() => setReady(true), 500); return () => clearTimeout(timer); }, []);
  return <YStack>
    <Select value={value} onValueChange={next => { setValue(next); setChanges(count => count + 1); }} renderValue={item => item === 'qsp' ? 'QSP' : item === 'test' ? 'Test token' : item}>
      <Select.Trigger aria-label="Asset"><Select.Value /></Select.Trigger>
      <Select.Content><Select.Viewport>{ready ? <>
        <Select.Item value="qsp"><Select.ItemText>QSP</Select.ItemText></Select.Item>
        <Select.Item value="test"><Select.ItemText>Test token</Select.ItemText></Select.Item>
      </> : null}</Select.Viewport></Select.Content>
    </Select>
    <Text testID="choices-ready">{ready ? 'ready' : 'loading'}</Text>
    <Text testID="selection-changes">{changes}</Text>
  </YStack>;
}
