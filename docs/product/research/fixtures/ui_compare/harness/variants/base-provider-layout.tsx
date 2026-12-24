import React from 'react';
import { Stack } from 'expo-router';
import { PlatformProvider } from '../src/ui_compare/components/PlatformProvider/base.web';
export default function Layout() { return <PlatformProvider><Stack screenOptions={{headerShown:false}} /></PlatformProvider>; }
