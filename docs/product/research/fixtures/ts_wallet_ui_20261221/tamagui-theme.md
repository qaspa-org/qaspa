# Эксперимент: сгенерированные токены и тема Tamagui

Изолированный эксперимент 21 декабря 2026 года. Один Expo Router server export, фиктивный экран, без Tailwind, `unstyled`, установки пакетов, нативных сборок и внешних запросов браузера. Проверены Tamagui и `@tamagui/config` 3.3.3, Expo 58.1.4, Expo Router 58.1.1, React/React DOM 19.3.0, TypeScript 7.1.2 и headless Chromium 161.0.8219.4. Уже установленные зависимости были подключены ссылками из двух pnpm stores. Локальный Metro resolver направлял `react` и подмодули в один экземпляр. Это не полная спецификация зависимостей.

## Метод

Четыре сгенерированных TS-файла `design-token-demo/dist/{ocean,forest}-{light,dark}.ts` скопировали в fixture и импортировали как данные. Их значения `semantic-accent`: ocean `#0066cc`, forest `#009933`; `semantic-background` и `semantic-text` — белый/чёрный для light и чёрный/белый для dark. Акцент каждой марки одинаков в обоих режимах. Данные связали с настоящими темами `createTamagui`, расширив стандартные light/dark темы. Ниже сохранён исходный экран из `apps/example/app/index.tsx`.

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

В этом опыте использовали оформленный `Button` из Tamagui. Свойство `backgroundColor` ссылается на переменную текущей темы. Остальные значения оформления берутся из базовой конфигурации. При каждом клике состояние последовательно переключает oceanLight, oceanDark, forestLight, forestDark и обратно.

В локальном fixture `run-env.sh` задавал `CI=1`, `EXPO_NO_TELEMETRY=1`, `EXPO_OFFLINE=1`, `EXPO_NO_DOTENV=1`, а также выделенные каталоги `TMPDIR`, `EXPO_HOME`, `XDG_CACHE_HOME`. Сборку и проверку выполнили в исходном стенде.

```sh
. ./run-env.sh
(cd apps/example
./node_modules/.bin/tsc --noEmit
WEB_OUTPUT=server ./node_modules/.bin/expo export -p web --max-workers 2 --output-dir "$MODE_ROOT/out/server")
# Из корня fixture, после экспорта:
./apps/example/node_modules/.bin/tsc --noEmit -p apps/example
node --experimental-strip-types check.mts
```

Локальный loopback HTTP adapter обслуживал результат server export. Playwright сравнивал `getComputedStyle(button).backgroundColor` без JS для начальной темы и после запуска JS, затем нажимал кнопку и проверял название темы и фон после каждого из четырёх переходов. Проверялись ошибки и предупреждения консоли и `pageerror`. CSP не включалась. Проверка контрастности текста и идентичности DOM при гидратации не проводилась.

## Результат

TypeScript и сборка прошли. При отключённом JS начальная кнопка oceanLight имела фон `rgb(0, 102, 204)`. После JS — тот же. Последовательность наблюдённых фонов: oceanLight `rgb(0, 102, 204)`, oceanDark `rgb(0, 102, 204)`, forestLight `rgb(0, 153, 51)`, forestDark `rgb(0, 153, 51)`. Все четыре клика переключили ожидаемые названия тем и вернули исходную тему. Ошибок и предупреждений страницы не зарегистрировано. Одинаковый фон light/dark соответствует входным акцентам и сам по себе не проверяет визуальное изменение остальных цветов. Отдельные SSR-открытия остальных трёх тем без JS не выполнялись. Совпадение до и после JS доказано только для начальной oceanLight. Вычисленный цвет текста и его контраст с акцентом не измерялись.

Metro сообщил предупреждение среды о том, что `NO_COLOR` игнорируется при заданном `FORCE_COLOR`. Это предупреждение сборки, а не ошибка страницы. Размер собственного каталога эксперимента после сборки составлял около 30 MB без разыменования ссылок на зависимости.

## Связь с генератором и исходные результаты

Входные файлы получены из [опыта Style Dictionary](tokens.md). При архивировании сопоставлены байты всех четырёх копий с результатом генерации. Относительные имена ниже относятся к изолированному стенду. Значения SHA-256 позволяют проверить сохранившиеся экземпляры файлов.

```text
325da84e2f7ebceb79569724616b2fb6d2cddcb917965ca8a391876850591914  apps/example/app/index.tsx
e28a049dfbaa4162e4654e871067a47a2dfe4c98817822ff2b25b63e9f06d18e  check.mts
d6cca49350d95f1b80121f231d307bc817ae257c21d16166253499c747e9afaf  check.log
1a0cbc2b5e7b68612b12a26927e26506367ae505af65b8097e1fe3956f61e9c6  apps/example/tokens/ocean-light.ts
ef8aae46cfcd33f95ea46c10ccebf4fed882d4d99fcc72fa4e960e93d88acee9  apps/example/tokens/ocean-dark.ts
b4b414d722c270561100950f5aeb3cb75e4f8a48c39b4cbab640cabeae9f7a6a  apps/example/tokens/forest-light.ts
629ee2327970ab97c9de29618a68953ccfde62b6556b4c8aafd785927d64e795  apps/example/tokens/forest-dark.ts
```
