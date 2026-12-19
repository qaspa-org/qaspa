# T3 Code / create-t3-turbo: как реально шарят код между web, mobile, desktop (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. See the source's own notes on what was not checked.

Клонировано (depth 1) в scratchpad/research/t3/: `t3code` (pingdotgg/t3code, 105k звёзд, GitHub описание: "The best way to control Claude Code, Codex and more from any computer or phone") и `create-t3-turbo` (t3-oss/create-t3-turbo, ~6.1k звёзд, "Clean and simple starter repo using the T3 Stack along with Expo React Native"). t3.chat: открытого репозитория нет (gh search по t3dotgg пуст), сайт отдаёт 429, изучить нельзя.

Пути ниже относительны к t3code/ (если не указано), счётчики получены командами find/grep по клону.

## 1. Что такое T3 Code
Не "чат", а GUI для кодинг-агентов (Codex, Claude Code, Cursor, OpenCode...). Node WebSocket-сервер оборачивает CLI агентов, а три клиента (web, desktop, mobile) подключаются к нему (AGENTS.md: "T3 Code has 3 key app surfaces: web, desktop, and mobile"). Это важно: клиенты тонкие по отношению к серверу, бизнес-логика на сервере.

## 2. Layout монорепо (pnpm workspace + vite-plus `vp`)
pnpm-workspace.yaml: apps/*, apps/mobile-nitro/Modules/*, packages/*, evals, infra/*, scripts.
- apps/web: React + Vite, ~2234 ts/tsx файлов.
- apps/desktop: Electron 44 (electron-builder, electron-updater), 316 файлов.
- apps/mobile: Expo 58 / React Native 0.88, ~1523 файла.
- apps/mobile-nitro: ВТОРОЙ мобильный клиент (Nitro UI, nitro-ui-* пакеты). То есть у них две параллельные мобильные реализации.
- apps/server, apps/marketing (Astro), apps/docs.
- packages/ ~35: contracts (wire-типы, Effect schema), shared (утилиты, subpath exports, без barrel), client-runtime (общее клиентское ядро), provider-*, source-control-*, secret-provider-* и т.д.

## 3. Что реально шарится
Шарится ЛОГИКА, не UI.
- packages/contracts: wire-контракты сервер/web/mobile/desktop (AGENTS.md: "Wire changes go in packages/contracts").
- packages/shared: чистые утилиты. Импорты в UI: composerContextReferences (64), model (53), path (52), assistantCitations (43), keybindings (39)...
- packages/client-runtime (README: "Shared client behavior for web and mobile"): подпути authorization, connection, environment, rpc, relay, state/<domain>, voice-input, platform. Импортируют: web 834 файла, mobile 554 файла. Внутри ~150+ файлов чистой клиентской логики (pullRequest*.ts, threadRow*.ts, issueList*.ts, modelSearch.ts, composerThreadItems.ts, readAloud.ts, workflows.ts...) c тестами.
- Состояние: Effect Atoms (`@effect/atom-react`) в web и mobile поверх общих `state/*` конструкторов.
- Абстракция платформы: `packages/client-runtime/src/platform/{capabilities,persistence,source}.ts` - Effect `Context.Service` интерфейсы; "Platform applications provide platform services". Реализации: apps/mobile/src/persistence/{mobile-storage,mobile-secure-storage (expo-secure-store),mobile-database (expo-sqlite)}.ts; desktop: apps/desktop/src/settings/DesktopSavedEnvironments.ts, safeStorage; web: apps/web/src/environments/primary/*, clientPersistenceStorage.ts. Это чистая DI-инверсия, не `.native.ts`/`.web.ts`.
- i18n: переводы дублируются по приложениям (apps/{web,mobile}/src/i18n/translations), общий пакет gt-i18n.

НЕ шарится: UI-компоненты, стили, роутинг, дизайн-токены (как код).

## 4. Стили
- Web: Tailwind v4 + shadcn-подобные примитивы на @base-ui/react в apps/web/src/components/ui (~60 файлов: button, dialog, menu, sidebar...). docs/internals/10_web-ui.md: "Style with Tailwind classes", линт `shadcn/no-restyle`.
- Mobile: Tailwind v4 + **Uniwind** (uniwind 1.13.2; apps/mobile/global.css: `@import "tailwindcss"; @import "uniwind";`), генерируемые themes (generated-uniwind-themes.css). Не NativeWind. Свой UI-кит в apps/mobile/src/components/ui (~150 файлов, множество `.android.tsx` / `.ios.tsx` / `.types.ts` вариантов: Button, Sheet, Menu, Dialog, SegmentedControl...), опирается на нативные UIKit/Material контролы, `@expo/ui`, кастомные форки react-native-screens.
- Токены: общего пакета токенов нет. Токены продублированы в CSS (apps/web/src/index.css против apps/mobile/global.css), синхронизируются вручную/скриптами (например `icons:export`, generated-uniwind-*).

## 5. Роутинг
- Web: TanStack Router file-based (apps/web/src/routes/_chat.settings.*.tsx и т.д.); в Electron включается hash history (appInit.tsx: `getRouter(isElectron ? createHashHistory() : createBrowserHistory())`).
- Mobile: React Navigation 7 native-stack (apps/mobile/src/Stack.tsx, кастомный createV5StackNavigator), НЕ Expo Router; docs/internals/12_mobile-navigation.md.
- Роутинг не шарится вообще.

## 6. Desktop
Electron, не Tauri. apps/desktop/src: main.ts, preload.ts, ipc/, window/, updates/ (electron-updater), ssh/, speech/. Окно делает `window.loadURL(applicationUrl)` (apps/desktop/src/window/DesktopWindow.ts:1069) - т.е. грузит веб-бандл, который отдаёт встроенный server; десктоп = оболочка вокруг apps/web + нативные интеграции (webauthn, safeStorage, Clerk-electron). Сборка: scripts/build-desktop-artifact.ts, electron-builder (dmg/AppImage/nsis). UI-кода у desktop практически нет.

## 7. Использование react-native-web / Solito / Expo Router / NativeWind / Tamagui
Поиск по всему репо: react-native-web, solito, expo-router, nativewind, tamagui не используются (совпадения только `react-native-webview`). Нет единой UI-кодовой базы на RN-Web. Web и mobile - два независимых UI слоя.

## 8. Дублирование (конкретика)
- Одноимённых .tsx (без тестов, платформенные суффиксы нормализованы) между web и mobile: 45 из 786 (web) / 481 (mobile). Примеры: ProjectFavicon.tsx, RelativeTime.tsx, T3Wordmark.tsx, PierreEntryIcon.tsx, ComposerAttachmentStrip.tsx, ComposerSurface.tsx, PullRequestListRow.tsx, PullRequestReactions.tsx, ReadAloudBar.tsx, HandoffRequestCard.tsx, LinkRequestCard.tsx, SecretRequestCard.tsx, FeedbackRequestCard.tsx, MediaVideoPlayer.tsx, RenderErrorBoundary.tsx, ConnectionStatusDot.tsx, SavedViewsMenu.tsx, UsageLimitsPooled.tsx.
  Пары: apps/web/src/components/RelativeTime.tsx и apps/mobile/src/components/RelativeTime.tsx (логика `relativeTime` отдельно в каждом `lib/time`; разметка своя); ProjectFavicon.tsx в трёх местах (web, mobile, mobile-nitro/src/ui); ProviderIcon.tsx в mobile и mobile-nitro.
- Дублируется именно слой "компонент + хук", а чистые вычисления вынесены в client-runtime (pullRequestList.ts, threadRowLayout.ts, relativeTime-подобное и т.д.). То есть они сознательно выносят всё, что можно, в логику, и принимают UI-дубли.
- Дублируются UI-примитивы: web components/ui (~60) против mobile components/ui (~150) - разные реализации Button/Dialog/Menu/Sheet/Switch/Toast/Select.
- Mobile внутри себя дублирует по платформам: Button.tsx/Button.android.tsx, Sheet/Sheet.android и т.д. (десятки пар).
- Две мобильные апки (mobile и mobile-nitro) делят client-runtime, но UI переписан.
- Конфигурация/дизайн: два набора токенов, два набора переводов.

## 9. create-t3-turbo (стартер, не продукт)
- apps: expo (Expo 54, expo-router 6, nativewind 5.0.0-preview.2 + react-native-css), nextjs, tanstack-start. packages: api (tRPC), auth (better-auth), db (drizzle), ui (shadcn, ТОЛЬКО web), validators (zod). tooling: tailwind (общий theme.css), eslint, prettier, typescript.
- Шарится: типы/валидаторы/tRPC-роутер/auth-конфиг/Tailwind theme.css. `@acme/ui` в Expo НЕ используется (в deps expo его нет; есть только @acme/api, @acme/tailwind-config). UI целиком раздельный: apps/expo/src/app/index.tsx (172 строки) против apps/nextjs/src/app/_components/posts.tsx (210).
- Дублируется: tRPC-клиент и auth-клиент (apps/expo/src/utils/{api,auth,base-url,session-store}.ts против apps/nextjs/src/trpc/*), экраны. Хранение сессии: expo-secure-store вместо cookie.
- Репо актуален (последний коммит 2025-12-11), но nativewind там на preview.

## 10. Вывод (мнение)
1. Реальная стратегия T3 Code: "общий мозг, раздельные лица". Контракты + client-runtime (transport, state, бизнес-правила) + DI платформенных сервисов шарятся, UI на каждой платформе пишется заново нативно. Desktop вообще бесплатный, потому что Electron грузит web.
2. Они НЕ идут путём react-native-web / Solito / Tamagui. При 2 RN-клиентах и сильной ставке на нативный iOS/Android UI (UIKit headers, glass, форки react-native-screens) универсальный UI им мешал бы. Цена: ~45+ дубликатов компонентов, два UI-кита, два набора токенов, 3 разных маршрутизатора по сути (TanStack, React Navigation, nitro navigation).
3. Применимо к нам (Qaspa wallet, если пойдёт web+mobile+desktop): паттерн client-runtime + contracts + platform-service интерфейсы (хранилище, secure storage, notifications) и тонкие per-platform UI - надёжный и дешёвый в поддержке для продукта с тяжёлым серверным/протокольным ядром. Для кошелька особенно: криптография/подпись и протокол в одном пакете, секреты через платформенный сервис (expo-secure-store / Electron safeStorage / WebCrypto+IndexedDB). Если команда мала и UI простой (формы, списки), то более дешёвым будет create-t3-turbo-подобный подход: общий api/validators/tailwind-theme, Expo Router + NativeWind (осторожно: v5 в preview, см. правило проекта про pre-release; Uniwind - альтернатива, использованная T3 Code) и отдельный web. Универсальный UI (RN-Web/Solito/Tamagui) в источниках НЕ подтверждён, как опыт T3 не использовать его как аргумент.
4. Риски/оговорки: репо огромное и быстро меняется (Expo 58, RN 0.88 - свежие версии, часть deps как file:-tgz форки), копировать стек целиком нельзя; "чистое" разделение достигается дисциплиной (lint-правила, knip, dependency-graph.test.ts в mobile).
