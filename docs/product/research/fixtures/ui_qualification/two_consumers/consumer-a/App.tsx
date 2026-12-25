import { useState } from 'react';
import { createV6Config } from '@tamagui/config/v6';
import { Button, TamaguiProvider, Text, YStack, createTamagui } from 'tamagui';
import { Field } from '@qaspa-research/ui-prototype';
import { cancelSelection, confirmSelection, highlight, initialSelection, openSelection } from '@qaspa-research/ui-prototype/selection';

const themes = { productA: { surface: '#e5f2ff', text: '#102030', accent: '#0066aa', onAccent: '#ffffff' } };
const config = createTamagui(createV6Config({ themes }));
const choices = [{ id: 'qsp', label: 'Same label' }, { id: 'other', label: 'Same label' }, { id: 'blocked', label: 'Disabled', disabled: true }] as const;
export default function App() {
  const [text, setText] = useState('fictional address');
  const [choice, setChoice] = useState(() => initialSelection('qsp'));
  const [events, setEvents] = useState(0);
  return <TamaguiProvider config={config} defaultTheme="productA"><YStack padding={20} gap={8} backgroundColor="$surface">
    <Text>Consumer A</Text><Field label="Address" value={text} onChange={setText} />
    <Text testID="selected">{choice.value}</Text><Text testID="events">{events}</Text>
    <Button onPress={() => setChoice(openSelection(choice))}>Open</Button>
    <Button onPress={() => setChoice(highlight(choice, 'other', choices))}>Highlight other</Button>
    <Button onPress={() => setChoice(highlight(choice, 'blocked', choices))}>Highlight disabled</Button>
    <Button onPress={() => setChoice(cancelSelection(choice))}>Cancel</Button>
    <Button onPress={() => { const result = confirmSelection(choice, choices); setChoice(result.state); if (result.changed) setEvents(n => n + 1); }}>Confirm</Button>
  </YStack></TamaguiProvider>;
}
