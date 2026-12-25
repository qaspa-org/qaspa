import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { createV6Config } from '@tamagui/config/v6';
import { Button, TamaguiProvider, Text, YStack, createTamagui } from 'tamagui';
import { Field } from '@qaspa-research/ui-prototype';
import { cancelSelection, confirmSelection, highlight, initialSelection, openSelection } from '@qaspa-research/ui-prototype/selection';

const themes = {
  productB: { surface: '#e8f9e8', text: '#102810', accent: '#006644', onAccent: '#ffffff' },
  productB2: { surface: '#fff3df', text: '#302010', accent: '#884400', onAccent: '#ffffff' },
};
const config = createTamagui(createV6Config({ themes }));
const choices = [{ id: 'first', label: 'Same label' }, { id: 'second', label: 'Same label' }, { id: 'blocked', label: 'Disabled', disabled: true }] as const;
function Dashboard({ label = 'Search', theme = 'productB' }: { label?: string; theme?: 'productB' | 'productB2' }) {
  const [text, setText] = useState('fictional workspace');
  const [choice, setChoice] = useState(() => initialSelection('first'));
  const [events, setEvents] = useState(0);
  const [currentTheme, setCurrentTheme] = useState(theme);
  return <TamaguiProvider config={config} defaultTheme={currentTheme} isSubtreeRoot><YStack padding={20} gap={8} backgroundColor="$surface">
    <Button onPress={() => setCurrentTheme(currentTheme === 'productB' ? 'productB2' : 'productB')}>Switch theme</Button>
    <Text>Consumer B</Text><Field label={label} value={text} onChange={setText} />
    <Text testID="selected">{choice.value}</Text><Text testID="events">{events}</Text>
    <Button onPress={() => setChoice(openSelection(choice))}>Open</Button>
    <Button onPress={() => setChoice(highlight(choice, 'second', choices))}>Highlight other</Button>
    <Button onPress={() => setChoice(highlight(choice, 'blocked', choices))}>Highlight disabled</Button>
    <Button onPress={() => setChoice(cancelSelection(choice))}>Cancel</Button>
    <Button onPress={() => { const result = confirmSelection(choice, choices); setChoice(result.state); if (result.changed) setEvents(n => n + 1); }}>Confirm</Button>
  </YStack></TamaguiProvider>;
}
const root = document.getElementById('root');
if (!root) throw new Error('missing root');
const first = createRoot(root);
if (new URLSearchParams(location.search).get('dual') === '1') {
  first.render(<Dashboard label="First search" />);
  const secondContainer = document.createElement('div'); secondContainer.id = 'second-root'; document.body.append(secondContainer);
  const second = createRoot(secondContainer); second.render(<Dashboard label="Second search" theme="productB2" />);
  for (const [label, dispose] of [['Unmount first', () => first.unmount()], ['Unmount second', () => second.unmount()]] as const) {
    const button = document.createElement('button'); button.textContent = label; button.addEventListener('click', dispose); document.body.append(button);
  }
} else first.render(<Dashboard />);
