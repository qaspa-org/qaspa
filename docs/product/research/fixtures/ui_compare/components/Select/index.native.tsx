import React, { useState } from 'react';
import { Modal, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import type { SelectProps } from './types';
import { ThemeContext } from '../../ThemeContext';

export function Select({ label, value, options, onChange, disabled, error }: SelectProps) {
  const [open, setOpen] = useState(false);
  const theme = React.useContext(ThemeContext);
  const text = { color: theme === 'dark' ? '#e8eef6' : '#17202d' };
  const surface = { backgroundColor: theme === 'dark' ? '#121923' : '#fff' };
  return <View style={styles.field}>
    <Text style={text}>{label}</Text>
    <Pressable disabled={disabled} accessibilityRole="combobox" accessibilityLabel={label}
      accessibilityState={{ disabled: !!disabled, expanded: open }} onPress={() => setOpen(true)} style={[styles.trigger, surface]}>
      <Text style={text}>{options.find((item) => item.value === value)?.label}</Text>
    </Pressable>
    {error ? <Text accessibilityRole="alert" style={styles.error}>{error}</Text> : null}
    <Modal transparent visible={open} onRequestClose={() => setOpen(false)}>
      <View style={styles.backdrop}><View style={[styles.sheet, surface]}>
        <Text style={text}>{label}</Text><ScrollView>
          {options.map((item) => <Pressable key={item.value} disabled={item.disabled}
            accessibilityRole="radio" accessibilityState={{ checked: item.value === value, disabled: !!item.disabled }}
            onPress={() => { onChange(item.value); setOpen(false); }} style={styles.item}>
            <Text style={text}>{item.label}</Text></Pressable>)}
        </ScrollView><Pressable onPress={() => setOpen(false)}><Text style={text}>Отмена</Text></Pressable>
      </View></View>
    </Modal>
  </View>;
}
const styles = StyleSheet.create({
  field: { gap: 6 }, text: { color: '#e8eef6' }, error: { color: '#ff6b6b' },
  trigger: { borderWidth: 1, borderColor: '#788599', padding: 12, borderRadius: 6, backgroundColor: '#121923' },
  backdrop: { flex: 1, backgroundColor: '#0008', justifyContent: 'flex-end' },
  sheet: { backgroundColor: '#121923', padding: 16, maxHeight: '70%' }, item: { padding: 14 },
});
