# Spike: Oxlint rule gap and native builds with TypeScript 7.1.2

Status: research evidence from a spike/design agent, not an owner decision. Date: 20 Dec 2026. Source revision: master 2e192a382 unless stated.

---

# Spike: Oxlint вместо typescript-eslint, нативные сборки на TS 7.1.2 (2026-12-20)

Каталог: /Volumes/Transcend/qaspa-spike-r2/spike-ts7 (oxlint 1.98.0, oxlint-tsgolint 7.1.2000, typescript 7.1.2 везде). Репозиторий Qaspa и GitHub не трогались.

## 1. Что теряем при переходе typescript-eslint -> Oxlint

Метод: списки правил взяты из @typescript-eslint/eslint-plugin 8.76.0 (flat-конфиги strict-type-checked и stylistic-type-checked), сверены с `oxlint --rules` (889 правил) и проверены запуском: все 87 правил из обоих пресетов включил в конфиг и прогнал `--type-aware` на файле с нарушениями - oxlint принял все имена, no-floating-promises, no-misused-promises, no-unsafe-assignment, no-unsafe-member-access, no-explicit-any сработали.

| Набор | Покрытие Oxlint |
|---|---|
| typescript-eslint strict-type-checked (71 правило) | 67 напрямую; ещё 4 (no-unused-vars, no-unused-expressions, no-array-constructor, no-useless-constructor) - базовые eslint-версии в Oxlint есть (проверил по списку). Итого 71/71 по смыслу |
| stylistic-type-checked (21) | 20 напрямую + no-empty-function (eslint-версия есть). 21/21 |
| react | 85 правил, в т.ч. rules-of-hooks, exhaustive-deps (проверено: ловит missing deps и условный хук), плюс правила React Compiler (purity, immutability, refs, set-state-in-effect, static-components) |
| jsx-a11y | 36 правил (alt-text, aria-*, role-*, click-events-have-key-events, label-has-associated-control, no-static-element-interactions и др.) - это практически весь eslint-plugin-jsx-a11y |
| import | 33 правила: no-cycle, no-duplicates, named, default, namespace, first, no-default-export, consistent-type-specifier-style и др. Нет: no-unresolved, order, no-extraneous-dependencies, no-restricted-paths |
| promise | 16 правил |

Важная оговорка: "правило есть" не означает идентичную семантику. Type-aware правила работают через tsgolint (Go, на typescript-go), который в 1.98.0/7.1.2000 стабилен на TS 7; но в Oxlint покрыто то, что реализовано в tsgolint, и поведение может отличаться на краевых случаях. Я не сравнивал вывод правил 1:1 с typescript-eslint (его на TS 7.1 запустить нельзя, см. spike-ts7.md).

### Важные пробелы (реальные)
1. **Нет RN/Expo-специфики**: нет аналога eslint-plugin-react-native (no-raw-text - сырой текст вне `<Text>` роняет приложение на native, no-inline-styles, no-color-literals), нет eslint-plugin-react-native-a11y (accessibilityRole/Label для native; jsx-a11y рассчитан на DOM, RN-компоненты `Pressable/View` он не понимает - это ключевой a11y-пробел для мобильного UI), нет eslint-plugin-expo. Митигации: (a) Oxlint jsPlugins (экспериментально, ESLint-совместимый API) для react-native-плагинов - НЕ проверял; (b) свой скрипт-проверка через `typescript/sync` API TS 7 или через oxc-парсер (raw text в JSX вне Text - простой AST-проход); (c) обязательные примитивы `@spike/ui` (Text/Button/Input с required a11y-пропсами в типах - ловит tsc) + запрет импорта `react-native` Text/Pressable напрямую через `eslint/no-restricted-imports`; (d) e2e-проверка a11y (Maestro/Detox, на web - axe в Playwright).
2. **import/no-restricted-paths, no-extraneous-dependencies, no-unresolved, order**: границы пакетов монорепо не проверяются. Митигации: tsc ловит unresolved; `no-restricted-imports` с patterns (есть в Oxlint) для границ; dependency-cruiser или knip/sherif в CI для зависимостей и циклов между пакетами; сортировка импортов - форматтер (oxfmt/Prettier).
3. **Нет обёрток над TS-compiler API в стиле кастомных правил на typescript-eslint** (собственные type-aware правила на `services.program`): в Oxlint кастомные type-aware правила писать нельзя (jsPlugins без доступа к type checker, насколько я знаю - не проверено). Митигация: отдельный скрипт на `typescript/sync` (в TS 7 `require('typescript')` не даёт createProgram; использовать `typescript/sync` или `typescript/async`), запуск в CI; либо тесты.
4. **Type-check-only диагностика** остаётся за `tsc --noEmit` (быстрый, 0 ошибок); Oxlint `--type-check` дублирует его, отдельно не нужен.
5. Пробелы поменьше: нет Prettier-подобного форматирования в линтере (нужен oxfmt/Prettier), нет `eslint-plugin-security`/`sonarjs`, правила `no-restricted-syntax` поддерживаются не полностью (не проверял). Для crypto-кода кошелька полезны `eslint/no-eval`, `no-implied-eval`, `typescript/no-unsafe-*` (есть).
6. Нюансы эксплуатации: нужен `ignorePatterns` для node_modules/ios/android (иначе ходит по symlink-ам workspace), `--tsconfig` явно, тип-проверка идёт по одному tsconfig (apps/app); packages с отдельными tsconfig надо прогонять отдельными запусками либо включить в references.

### Рекомендованный минимальный конфиг
Файл: /Volumes/Transcend/qaspa-spike-r2/spike-ts7/.oxlintrc.recommended.json (plugins typescript, react, jsx-a11y, import, promise, oxc; correctness=error; type-aware: no-floating-promises, no-misused-promises, await-thenable, require-await, only-throw-error, switch-exhaustiveness-check, no-unnecessary-type-assertion/condition, no-unsafe-* (assignment/member-access/call/return/argument), unbound-method, restrict-template-expressions; плюс no-explicit-any, consistent-type-imports, no-non-null-assertion, react/rules-of-hooks, react/exhaustive-deps, jsx-key, import/no-cycle, no-duplicates, eqeqeq, no-console, no-unused-vars).
Запуск: `oxlint -c .oxlintrc.recommended.json --type-aware --tsconfig apps/app/tsconfig.json apps/app/src apps/app/app packages/*/src` -> 13 замечаний за ~1.5с CPU (9.6с wall при загруженной машине), все осмысленные: no-floating-promises и no-misused-promises (settings.tsx), unbound-method x2 (send.tsx), no-unnecessary-type-assertion и eqeqeq (Select.web.tsx), require-await x4 (vault.*), prefer-tag-over-role x2 (Shell.tsx - спорное правило для RN, где `<nav>`/`<main>` нет; на native его нужно выключать или `role` оставлять), consistent-type-imports в Select.d.ts. Эти замечания я НЕ исправлял (спайк про инструмент), кроме перечисленных ниже правок UI.
Вывод: пробел для TS-ядра минимален, для RN/a11y/архитектурных границ - заметный, закрывается комбинацией (tsc, tsgolint, свои проверки, e2e). Прошу не воспринимать как доказательство эквивалентности: сравнения 1:1 не делал.

## 2. Нативные сборки с TypeScript 7.1.2
Правки спайка (только копия): патч expo-modules-jsi (2 строки, spike-shell-r2-jsi-slot.patch) применён к spike-ts7/node_modules (без него iOS не собирается на Xcode 26.3).
- **iOS**: `pod install` + `xcodebuild -configuration Release -sdk iphonesimulator ARCHS=arm64 ONLY_ACTIVE_ARCH=YES` -> `** BUILD SUCCEEDED **` (Xcode 26.3, simulator iPhone 17 / iOS 26.3). Запуск в симуляторе, скриншот: spike-ts7/shots/ios-send.png (на /send корректно, заголовок под Dynamic Island с отступом). Журнал: /Volumes/Transcend/qaspa-spike-r2/ts7-ios.log. Сборка ~2ч на медленном Transcend параллельно с Gradle.
- **Android**: `./gradlew :app:assembleRelease :app:assembleDebug -PreactNativeArchitectures=arm64-v8a` -> BUILD SUCCESSFUL за 1ч18м (755 задач); app-release.apk 29 MB, app-debug.apk 75 MB. Release установлен в эмулятор (AVD spike36, API 36), `qaspa://send` открыт, скриншот spike-ts7/shots/android-send.png, заголовок под статус-баром, tab bar над жестовой полосой. Debug APK только собран, не запускался (нужен Metro). Журнал: ts7-android.log. Падения в logcat crash-буфере относятся к com.android.bluetooth (системный), не к приложению (не разбирал детально).
- **Фикс safe-area/serif (в копии)**: (1) apps/app/src/Shell.tsx: `useSafeAreaInsets` -> paddingTop/Left/Right у корня и paddingBottom у нижнего tab bar (раньше заголовок наезжал на статус-бар/вырез на native; на web insets=0, поведение прежнее); (2) packages/ui/src/tokens.ts: `font.family` (system-ui стек); (3) Select.web.tsx: `fontFamily: t.font.family` у обёртки, trigger и popup. Проверка web (Playwright, expo start): computed fontFamily у label "Asset" и trigger = `system-ui, -apple-system, "Segoe UI", Roboto, sans-serif` (раньше по умолчанию серифный "Times" - у обёртки Base UI не было шрифта); скриншот spike-ts7/shots/ts7-web-send.png. `tsc --noEmit` -> 0 ошибок после правок. Замечание: корень проблемы - у чистого DOM-элемента нет унаследованного RN-шрифта; в продукте лучше задать шрифт на корне web-приложения (CSS на body/#root), а не в каждом web-компоненте.

## 3. TS 6 vs TS 7 и сборки
- Babel (@babel/plugin-transform-typescript, preset-typescript, используемые metro-react-native-babel-preset/babel-preset-expo) только вырезает типы своим парсером и пакет `typescript` не импортирует. Поэтому JS-бандл (Metro/Hermes) для TS 6 и TS 7 не зависит от версии TS. Побайтово два бандла я НЕ сравнивал, это утверждение по архитектуре, а не по измерению. Нативный код (Swift/Kotlin/C++) от TS вообще не зависит.
- Где Expo/Metro всё же читают TypeScript: (a) загрузка `app.config.ts`/config plugins через `@expo/require-utils` - в Expo 58 есть ветка под TS 7.1 (`typescript/sync`, `API.transpileModule`), проверено `expo config` (см. spike-ts7.md); (b) `expo install --check`/expo-doctor сравнивают версию typescript с ожидаемой (~6.0.3) - отсюда `expo.install.exclude: ["typescript"]`; при апгрейде Expo SDK проверять: ожидаемую версию TS в bundledNativeModules/doctor, что require-utils по-прежнему поддерживает TS 7 sync API, typedRoutes (генерация .expo/types/router.d.ts проверена, идентична); (c) Metro сам TS не вызывает (resolver читает tsconfig paths/baseUrl как JSON; полный разбор не делал); (d) expo prebuild - TS не использует (шаблоны + config plugins).
- Не проверено: полный `diff` экспортированных бандлов TS6 vs TS7; jest-expo; сторонние config plugins, вызывающие `require('typescript')` (в TS 7 даёт только version).

## Артефакты и диск
Transcend: 27 GB свободно (95%). Билд-выходы мои: dd-ts7 (1.8G DerivedData), android/app/build, ios/Pods в spike-ts7 - удалять только при нехватке места; ничего не удалял.
