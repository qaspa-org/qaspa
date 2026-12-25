// Generates isolated experiments from the official 0BSD Expo SDK 58 blank TypeScript template.
// Run in a disposable directory containing `expo-clean` before installing the profiles.
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = process.argv[2];
if (!root) throw new Error('usage: node profiles.ts <scratch>');
const original = join(root, 'expo-clean');
const versions = {
  'expo-router': '58.1.1', 'expo-constants': '58.0.16', 'expo-linking': '58.0.17',
  '@expo/metro-runtime': '58.0.19', 'react-native-safe-area-context': '5.11.1',
  'react-native-screens': '4.31.0', 'react-dom': '19.3.0', 'react-native-web': '0.21.4',
  tamagui: '3.3.3', '@tamagui/config': '3.3.3',
} as const;
const router = ['expo-router', 'expo-constants', 'expo-linking', '@expo/metro-runtime', 'react-native-safe-area-context', 'react-native-screens'] as const;
const web = [...router, 'react-dom', 'react-native-web'] as const;
const ui = [...web, 'tamagui', '@tamagui/config'] as const;
const profiles = [
  { name: 'ts7', keys: [] as readonly (keyof typeof versions)[], ts: '7.1.2', imports: '' },
  { name: 'router', keys: router, ts: '6.0.3', imports: "import { useRouter } from 'expo-router';\nexport const routeProbe = useRouter;\n" },
  { name: 'web', keys: web, ts: '6.0.3', imports: "import { useRouter } from 'expo-router';\nimport * as ReactDOM from 'react-dom';\nexport const webProbe = { useRouter, ReactDOM };\n" },
  { name: 'web-types', keys: web, ts: '6.0.3', imports: "import { useRouter } from 'expo-router';\nimport * as ReactDOM from 'react-dom';\nexport const webProbe = { useRouter, ReactDOM };\n" },
  { name: 'tamagui-types', keys: ui, ts: '6.0.3', imports: "import { useRouter } from 'expo-router';\nimport * as ReactDOM from 'react-dom';\nimport { Button } from 'tamagui';\nexport const uiProbe = { useRouter, ReactDOM, Button };\n" },
  { name: 'tamagui', keys: ui, ts: '6.0.3', imports: "import { useRouter } from 'expo-router';\nimport * as ReactDOM from 'react-dom';\nimport { Button } from 'tamagui';\nexport const uiProbe = { useRouter, ReactDOM, Button };\n" },
] as const;
for (const profile of profiles) {
  const out = join(root, `expo-${profile.name}`);
  if (existsSync(out)) continue;
  mkdirSync(out);
  cpSync(original, out, { recursive: true, filter: source => !source.split('/').includes('node_modules') && !source.endsWith('pnpm-lock.yaml') });
  const path = join(out, 'package.json');
  const pkg = JSON.parse(readFileSync(path, 'utf8')) as { name: string; dependencies: Record<string, string>; devDependencies: Record<string, string> };
  pkg.name = `expo-qualification-${profile.name}`;
  pkg.devDependencies.typescript = profile.ts;
  if (profile.name.endsWith('-types')) pkg.devDependencies['@types/react-dom'] = '19.3.0';
  for (const key of profile.keys) pkg.dependencies[key] = versions[key];
  writeFileSync(path, `${JSON.stringify(pkg, null, 2)}\n`);
  if (profile.imports) writeFileSync(join(out, 'probe.ts'), profile.imports);
}
