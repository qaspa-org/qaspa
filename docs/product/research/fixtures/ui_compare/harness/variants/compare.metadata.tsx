import type { Metadata } from 'expo-router/server';
import React from 'react';
import { useLocalSearchParams } from 'expo-router';
import { Screen } from '../src/ui_compare/Screen';
export function generateMetadata(): Metadata { return { title: 'Сравнение интерфейсов' }; }
export default function Compare() {
  const { value, long } = useLocalSearchParams<{value?: string; long?: string}>();
  const initialChoice = value === 'item-2' ? 'item-2' : 'item-1';
  return <Screen initialChoice={initialChoice} long={long === '1'} />;
}
