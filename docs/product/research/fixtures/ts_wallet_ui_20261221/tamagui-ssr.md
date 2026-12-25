# Tamagui SSR: историческое свидетельство, 21 декабря 2026

Здесь реконструирован изолированный прототип по журналам и исходникам 21 декабря 2026 года. Проверялся фиктивный экран с Expo Router server output, а не production-развёртывание. Исходные зависимости уже находились в двух отдельных pnpm stores и подключались ссылками. Установка пакетов и нативная сборка не выполнялись. Внешние запросы браузера блокировались. Этот документ сохраняет факты и короткие переносимые выдержки, а не полный воспроизводимый пакет зависимостей.

## Состав и подготовка

Зафиксированные версии: Expo 58.1.4, Expo Router 58.1.1, React и React DOM 19.3.0, React Native 0.88.2, React Native Web 0.21.4, Tamagui и `@tamagui/config` 3.3.3, TypeScript 7.1.2. Проверка выполнялась в headless Chromium 161.0.8219.4. Тест использовал уже подготовленный локальный Expo Router fixture и отдельно установленные Tamagui-пакеты. Транзитивные версии и содержимое pnpm stores здесь не зафиксированы.

Экран обёрнут в `TamaguiProvider` с `createTamagui(defaultConfig)` из `@tamagui/config/v6` и темой `light`. Маршрутизатор использовал Metro и `web.output = 'server'`. Из-за двух деревьев зависимостей Metro локально направлял `react` и его подмодули к одному экземпляру React. Ниже сохранена часть кода разрешения модулей.

```ts
const reactRoot = realpathSync(path.join(__dirname, 'node_modules/react'))
const oldResolve = defaults.resolver.resolveRequest
defaults.resolver.resolveRequest = (context: any, name: string, platform: string) => {
  if (name === 'react' || name.startsWith('react/')) name = reactRoot + name.slice(5)
  return oldResolve ? oldResolve(context, name, platform) : context.resolveRequest(context, name, platform)
}
```

Также Metro наблюдал за обоими физическими pnpm stores. Их конкретные локальные пути не переносимы. Это конфигурация стенда, а не доказательство того, что такая настройка необходима во всех проектах. Первая сборка без дедупликации экспортировалась, но обработка SSR-запроса падала с `Cannot read properties of null (reading 'useEffect')`. После описанного разрешения React проверенный запрос работал. Это наблюдение согласуется с проблемой нескольких экземпляров React в стенде, но не является самостоятельной диагностикой внутреннего дефекта библиотеки.

После подключения зависимостей команды выполнялись из корня стенда.

```sh
# run-env.sh задаёт CI=1, EXPO_NO_TELEMETRY=1, EXPO_OFFLINE=1,
# EXPO_NO_DOTENV=1 и локальные TMPDIR, EXPO_HOME, XDG_CACHE_HOME.
. ./run-env.sh
(cd apps/example
./node_modules/.bin/tsc --noEmit
WEB_OUTPUT=server ./node_modules/.bin/expo export -p web --max-workers 2 --output-dir "$MODE_ROOT/out/server")
# Из корня fixture: локальный HTTP adapter и Playwright
node --experimental-strip-types check.mts
```

Проверка сервера читала сырой HTML, открывала страницу без JS и с JS, затем выполняла клики. Вариант без JS использовал отдельную страницу браузера. Консольные ошибки, предупреждения и `pageerror` собирались на странице с JS. Внешние запросы последней блокировались. Сравнивались выбранный текст, нажатие кнопки, выбор в Select и вычисленные стили кнопки. Идентичность DOM-узла до и после гидратации не измерялась. Интерактивность сама по себе не доказывает отсутствие замены узла.

## Базовый экран и Select

Фиктивная строка `Selected: Blue` была статичной и не отражала состояние Select. Начальный вариант Select использовал управляемое значение `one`, элементы `one → QSP` и `two → Test token`, но не задавал `renderValue`. В сыром HTML и при отключённом JS видимый Select показывал `one`, а не `QSP`. После включения JS выбор `Test token` работал. Кнопка с Tamagui `Button` меняла `Count 0` на `Count 1`. Ошибок и предупреждений страницы в этом сценарии не зафиксировано.

Без JS вычисленный фон кнопки был `rgb(236, 234, 238)`, размер `1280 × 38` CSS-пикселей, `display: flex`, `visibility: visible`. После запуска JS зафиксированы те же значения. Это измерение конкретного окна стенда, а не универсальное требование к стилям.

## Вариант с renderValue

В том же управляемом Select явно сопоставили значения с видимыми метками.

```tsx
const [item, setItem] = useState('one')
<Select
  value={item}
  onValueChange={setItem}
  renderValue={(value) => value === 'one' ? 'QSP' : value === 'two' ? 'Test token' : value}
>
  <Select.Trigger aria-label="Asset"><Select.Value /></Select.Trigger>
  <Select.Content><Select.Viewport>
    <Select.Item value="one"><Select.ItemText>QSP</Select.ItemText></Select.Item>
    <Select.Item value="two"><Select.ItemText>Test token</Select.ItemText></Select.Item>
  </Select.Viewport></Select.Content>
</Select>
```

`tsc --noEmit` и экспорт server прошли. Проверки утверждали, что сырой HTML содержит `QSP`, Select без JS показывает `QSP`, после запуска JS показывает `QSP`, а выбор второго пункта меняет метку на `Test token`. Все утверждения прошли. Клик кнопки также сработал, ошибок и предупреждений страницы не зарегистрировано. Первую попытку этой сборки прервали преждевременно. Состояние процесса `U` само по себе не доказывало блокировку I/O. Последующий единичный повтор завершился успешно.

## Отдельная диагностика CSP

Для той же сборки HTTP-ответу добавили `Content-Security-Policy: default-src 'self'. Script-src 'self'. Style-src 'self'`. Браузер сообщил о блокировке inline script и inline styles. Проверка отсутствия ошибок провалилась. Без JS кнопка стала `inline-block`, фоном `rgb(239, 239, 239)` и размером примерно `62.6875 × 21` CSS-пикселей. Выбор `Test token` всё же сработал в этом сценарии, но это не означает совместимости всей страницы с данной CSP. Причина отдельных inline-вставок по компонентам не изолировалась, исправление CSP не проверялось.

## Контрольные суммы исходных артефактов

SHA-256 сняты до архивирования, по байтам исходного локального стенда. Сами артефакты в этот документ не включены. Они позволяют сопоставить экземпляр свидетельства, но не заменяют lockfile или воспроизводимую сборку.

| Артефакт стенда | SHA-256 |
| --- | --- |
| `index-select-baseline.tsx` | `c27caa703f8fbe0ef60188acc6df7df31840791c3deae62734c0e7d1fa73a365` |
| `apps/example/app/index.tsx` с `renderValue` | `7506feac71c323bb2f81c1f37fc1dc992d3eaf9f9920df88f54c1d7a0b8fde17` |
| `check-select-baseline.log` | `b6bb1c7541896ac771d2f4051720e929087ae0851d1dfea02e4a4c416f8b0d2e` |
| `check-render-value.log` | `25a7f751736686748d5bc5b52671740964efcc8e0ffbfc79434471243062b066` |
| `check-csp.log` | `03a1f8c635d1a01752924a07b3a3be182a43be7de0818fc26cada38249812f05` |
