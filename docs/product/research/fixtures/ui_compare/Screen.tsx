import React, { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';
import { Dialog } from './components/Dialog';
import { Select } from './components/Select';
import { setTheme } from './theme';
import { ThemeContext } from './ThemeContext';

const options = Array.from({ length: 20 }, (_, index) => ({ value: `item-${index + 1}`, label: `Вариант ${index + 1}` }));

function createPublicStore(initial: string) {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    getSnapshot: () => value,
    subscribe: (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    set: (next: string) => { value = next; listeners.forEach((listener) => listener()); },
  };
}

// Public synthetic initial value only; never pass a wallet or private draft here.
export function Screen({ initialChoice = 'item-1', long = false }: { initialChoice?: string; long?: boolean }) {
  const store = useMemo(() => createPublicStore(initialChoice), [initialChoice]);
  const first = useSyncExternalStore(store.subscribe, store.getSnapshot, () => initialChoice);
  const [second, setSecond] = useState('item-2');
  const [nested, setNested] = useState('item-3');
  const [open, setOpen] = useState(false);
  const [theme, setThemeState] = useState<'light' | 'dark'>('dark');
  const [events, setEvents] = useState(0);
  useEffect(() => { setTheme(theme); }, [theme]);
  const changeFirst = (value: string) => { store.set(value); setEvents((count) => count + 1); };
  const textColor = theme === 'dark' ? '#e8eef6' : '#17202d';
  return <ThemeContext.Provider value={theme}><ScrollView role="main" contentContainerStyle={[styles.page, { backgroundColor: theme === 'dark' ? '#0b0f14' : '#f4f7fa' }, long && styles.long]}>
    <Text role="heading" aria-level={1} style={[styles.heading, { color: textColor }]}>Сравнение интерфейсов</Text>
    <Pressable role="button" accessibilityLabel={`Переключить тему: ${theme}`} onPress={() => setThemeState(theme === 'dark' ? 'light' : 'dark')} style={styles.button}>
      <Text style={styles.text}>Переключить тему: {theme}</Text>
    </Pressable>
    <Select label="Основной выбор с длинной русской подписью" value={first} options={options} onChange={changeFirst} />
    <Select label="Второй выбор" value={second} options={options} onChange={setSecond} />
    <Select label="Недоступный выбор" value="item-1" options={options} onChange={() => {}} disabled />
    <View style={styles.field}><Text nativeID="amount-label" style={{ color: textColor }}>Сумма</Text>
      <TextInput accessibilityLabel="Сумма" aria-describedby="amount-error" aria-invalid value="ошибка" editable={false} style={[styles.input, { color: textColor }]} />
      <Text nativeID="amount-error" role="alert" style={styles.error}>Некорректная сумма</Text>
    </View>
    <Text testID="change-count" style={{ color: textColor }}>Изменений: {events}</Text>
    <Dialog open={open} onOpenChange={setOpen} triggerLabel="Открыть диалог" title="Обычный диалог">
      <Select label="Выбор внутри диалога" value={nested} options={options} onChange={setNested} />
    </Dialog>
    <Text style={{ color: textColor }}>Конец тестового экрана</Text>
  </ScrollView></ThemeContext.Provider>;
}

const styles = StyleSheet.create({
  page: { padding: 24, gap: 20, backgroundColor: '#0b0f14', flexGrow: 1 },
  long: { minHeight: 1500 }, heading: { color: '#e8eef6', fontSize: 24 },
  text: { color: '#e8eef6' }, field: { gap: 6 },
  input: { borderWidth: 1, borderColor: '#ff6b6b', color: '#e8eef6', padding: 12 },
  error: { color: '#ff6b6b' }, button: { padding: 12, alignSelf: 'flex-start', backgroundColor: '#273a54' },
});
