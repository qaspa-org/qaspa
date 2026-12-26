# Experiment: generated tokens and a Tamagui theme

An isolated experiment of 21 December 2026. One Expo Router server export, a dummy screen, without Tailwind, `unstyled`, package installation, native builds or external browser requests. Verified: Tamagui and `@tamagui/config` 3.3.3, Expo 58.1.4, Expo Router 58.1.1, React/React DOM 19.3.0, TypeScript 7.1.2 and headless Chromium 161.0.8219.4. Already installed dependencies were wired in via links from two pnpm stores. A local Metro resolver directed `react` and submodules to a single instance. This is not a complete dependency specification.

## Method

Four generated TS files `design-token-demo/dist/{ocean,forest}-{light,dark}.ts` were copied into the fixture and imported as data. Their `semantic-accent` values: ocean `#0066cc`, forest `#009933`; `semantic-background` and `semantic-text` are white/black for light and black/white for dark. The accent of each brand is the same in both modes. The data was bound to real `createTamagui` themes by extending the standard light/dark themes. The original screen from `apps/example/app/index.tsx` is preserved below.

```tsx
import React, { useState } from 'react'
import { Button, Paragraph, Theme, TamaguiProvider, createTamagui } from 'tamagui'
import { defaultConfig } from '@tamagui/config/v6'
import { tokens as oceanLight } from '../tokens/ocean-light'
import { tokens as oceanDark } from '../tokens/ocean-dark'
import { tokens as forestLight } from '../tokens/forest-light'
import { tokens as forestDark } from '../tokens/forest-dark'
const theme = (base: typeof defaultConfig.themes.light, tokens: typeof oceanLight | typeof oceanDark | typeof forestLight | typeof forestDark) => ({...base, accent: tokens['semantic-accent'], background: tokens['semantic-background'], color: tokens['semantic-text']})
const config = createTamagui({...defaultConfig, themes: {...defaultConfig.themes, oceanLight: theme(defaultConfig.themes.light, oceanLight), oceanDark: theme(defaultConfig.themes.dark, oceanDark), forestLight: theme(defaultConfig.themes.light, forestLight), forestDark: theme(defaultConfig.themes.dark, forestDark)}})
const names = ['oceanLight', 'oceanDark', 'forestLight', 'forestDark'] as const
export default function Home() {
  const [index, setIndex] = useState(0)
  return <TamaguiProvider config={config} defaultTheme="light"><Theme name={names[index]}><Paragraph>{names[index]}</Paragraph><Button backgroundColor="$accent" onPress={() => setIndex((index + 1) % names.length)}>Next theme</Button></Theme></TamaguiProvider>
}
```

This experiment used the styled `Button` from Tamagui. The `backgroundColor` property refers to a variable of the current theme. The other styling values are taken from the base configuration. On each click, the state cycles through oceanLight, oceanDark, forestLight, forestDark and back.

In the local fixture, `run-env.sh` set `CI=1`, `EXPO_NO_TELEMETRY=1`, `EXPO_OFFLINE=1`, `EXPO_NO_DOTENV=1`, as well as dedicated `TMPDIR`, `EXPO_HOME`, `XDG_CACHE_HOME` directories. The build and check were performed on the original bench.

```sh
. ./run-env.sh
(cd apps/example
./node_modules/.bin/tsc --noEmit
WEB_OUTPUT=server ./node_modules/.bin/expo export -p web --max-workers 2 --output-dir "$MODE_ROOT/out/server")
# From the fixture root, after export:
./apps/example/node_modules/.bin/tsc --noEmit -p apps/example
node --experimental-strip-types check.mts
```

A local loopback HTTP adapter served the server export result. Playwright compared `getComputedStyle(button).backgroundColor` without JS for the initial theme and after JS started, then pressed the button and checked the theme name and background after each of the four transitions. Console errors and warnings and `pageerror` were checked. CSP was not enabled. No check of text contrast or DOM identity during hydration was performed.

## Result

TypeScript and the build passed. With JS disabled, the initial oceanLight button had background `rgb(0, 102, 204)`. After JS, the same. The sequence of observed backgrounds: oceanLight `rgb(0, 102, 204)`, oceanDark `rgb(0, 102, 204)`, forestLight `rgb(0, 153, 51)`, forestDark `rgb(0, 153, 51)`. All four clicks switched to the expected theme names and returned the original theme. No page errors or warnings were recorded. The identical light/dark background corresponds to the input accents and does not by itself check the visual change of the other colors. Separate SSR openings of the other three themes without JS were not performed. The match before and after JS is proven only for the initial oceanLight. The computed text color and its contrast with the accent were not measured.

Metro reported an environment warning that `NO_COLOR` is ignored when `FORCE_COLOR` is set. This is a build warning, not a page error. The size of the experiment's own directory after the build was about 30 MB without dereferencing the dependency links.

## Relation to the generator and source results

The input files come from the [Style Dictionary experiment](tokens.md). When archiving, the bytes of all four copies were matched with the generation result. The relative names below refer to the isolated bench. The SHA-256 values allow checking the preserved instances of the files.

```text
325da84e2f7ebceb79569724616b2fb6d2cddcb917965ca8a391876850591914  apps/example/app/index.tsx
e28a049dfbaa4162e4654e871067a47a2dfe4c98817822ff2b25b63e9f06d18e  check.mts
d6cca49350d95f1b80121f231d307bc817ae257c21d16166253499c747e9afaf  check.log
1a0cbc2b5e7b68612b12a26927e26506367ae505af65b8097e1fe3956f61e9c6  apps/example/tokens/ocean-light.ts
ef8aae46cfcd33f95ea46c10ccebf4fed882d4d99fcc72fa4e960e93d88acee9  apps/example/tokens/ocean-dark.ts
b4b414d722c270561100950f5aeb3cb75e4f8a48c39b4cbab640cabeae9f7a6a  apps/example/tokens/forest-light.ts
629ee2327970ab97c9de29618a68953ccfde62b6556b4c8aafd785927d64e795  apps/example/tokens/forest-dark.ts
```
