import React from 'react';
import { TamaguiProvider } from 'tamagui';
import config from './tamagui.config';
import { Screen } from './ui_compare/Screen';
export default function App() { return <TamaguiProvider config={config} defaultTheme="dark"><Screen /></TamaguiProvider>; }
