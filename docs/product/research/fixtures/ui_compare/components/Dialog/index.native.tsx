import React from 'react';
import { Modal, Pressable, StyleSheet, Text, View } from 'react-native';
import type { DialogProps } from './types';
import { ThemeContext } from '../../ThemeContext';

export function Dialog({ open, onOpenChange, triggerLabel, title, children }: DialogProps) {
  const theme = React.useContext(ThemeContext);
  const text = { color: theme === 'dark' ? '#e8eef6' : '#17202d' };
  const surface = { backgroundColor: theme === 'dark' ? '#121923' : '#fff' };
  return <>
    <Pressable accessibilityRole="button" onPress={() => onOpenChange(true)} style={styles.button}>
      <Text style={styles.text}>{triggerLabel}</Text>
    </Pressable>
    <Modal transparent visible={open} onRequestClose={() => onOpenChange(false)}>
      <View style={styles.backdrop}><View accessibilityViewIsModal style={[styles.dialog, surface]}>
        <Text accessibilityRole="header" style={text}>{title}</Text>
        <Text style={text}>Демонстрация интерфейса без платежей.</Text>
        {children}
        <Pressable accessibilityRole="button" onPress={() => onOpenChange(false)} style={styles.button}>
          <Text style={styles.text}>Закрыть</Text>
        </Pressable>
      </View></View>
    </Modal>
  </>;
}
const styles = StyleSheet.create({
  text: { color: '#e8eef6' }, button: { padding: 12, backgroundColor: '#273a54', borderRadius: 6 },
  backdrop: { flex: 1, backgroundColor: '#0008', justifyContent: 'center', padding: 16 },
  dialog: { backgroundColor: '#121923', padding: 16, gap: 12, borderRadius: 10 },
});
