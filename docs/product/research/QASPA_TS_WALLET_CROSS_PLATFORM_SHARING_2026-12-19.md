# Кроссплатформенная архитектура Qaspa Wallet: web + iOS/Android + desktop (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. See section 9 (not verified).

Метод: числа получены `gh api` / `npm view` 2026-12-19; документация читалась через WebFetch/WebSearch. Помечено: **[Факт]** (источник указан), **[Мнение]** (моя оценка), **[Не проверено]**.
Ограничение: глубоко проверены не все пункты; отдельно отмечено, что НЕ проверялось (раздел 9).

## 0. Короткий вывод

Ни один фреймворк не даёт "один UI на 5 платформ без дублирования" с production-качеством для кошелька. Реальные команды (Uniswap, Ledger, Bitwarden, MetaMask, Rainbow) делят **логику, типы, дизайн-токены, крипто-ядро**, а **View-слой** делят максимум между mobile и web (и то частично) либо не делят вовсе. Desktop везде = Electron (или Tauri), оболочка вокруг web-клиента.

Рекомендация [Мнение]: **Архитектура A = headless-ядро (TS + Rust core) + два UI-клиента: Expo/RN (iOS/Android) и Web (Vite/React) с Electron-оболочкой для desktop; токены и примитивы общие через кодогенерацию токенов.** Это то, к чему пришли Uniswap/Bitwarden/Ledger, и она не зависит от судьбы RN-desktop.

## 1. Сводные числа (gh/npm, 2026-12-19)

| Проект | Stars | Последний push | Версия / релиз |
|---|---|---|---|
| expo/expo | 54 162 | 2026-12-19 | expo 58.1.4 (npm), expo-router 58.1.1 |
| react-native (npm) | - | - | 0.89.1 (2026-12-16) |
| react-native-web | 22 198 | 2026-12-18 | 0.22.0 (npm, 2026-12-14) |
| microsoft/react-native-windows | 17 399 | 2026-12-19 | 0.85.4 (RN 0.85 "current", 0.84, 0.83 поддерживаются) |
| microsoft/react-native-macos | 4 404 | 2026-12-14 | 0.83.2 (npm); latest tag 0.81.13 |
| Shopify RN Skia | 8 813 | 2026-12-12 | 2.14.0 (@shopify), 3.14.0 (react-native-skia) |
| electron/electron | 124 407 | 2026-12-19 | v45.8.2 |
| tauri-apps/tauri | 113 852 | 2026-12-19 | stable 2.x (@tauri-apps/api 2.13.0); есть v3.0.0-alpha.x |
| ionic-team/capacitor | 17 311 | 2026-12-18 | 9.2.0 |
| blackboardsh/electrobun | 13 153 | 2026-12-19 | v2.0.8 (2026-12-01) |
| lynx-family/lynx | 15 328 | 2026-12-19 | 4.3.0; @lynx-js/react 0.130.1 |
| Snapchat/Valdi | 16 391 | 2026-12-19 | 1.0.0 (2026-11-30) |
| facebook/react-strict-dom | 3 580 | 2026-11-16 | 0.0.55 (последний publish 2026-01-09) |
| meta/stylex | 10 558 | 2026-12-16 | - |
| tamagui/tamagui | 14 342 | 2026-12-13 | 3.3.3 (2026-11-17) |
| nandorojo/solito | 4 096 | 2026-09-10 | 5.0.0 (2025-10-21) |
| TanStack/router | 15 471 | 2026-12-19 | 1.171.0 |
| remix-run/react-router | 56 673 | 2026-12-18 | 7.18.1 (используется Uniswap) |
| mozilla/uniffi-rs | 5 246 | 2026-12-18 | - |
| jhugman/uniffi-bindgen-react-native | 582 | 2026-12-08 | 0.31.0-8 (pre-1.0, всё ещё 0.x) |
| margelo/nitro | 2 034 | 2026-12-19 | react-native-nitro-modules 0.37.2 |
| wasm-bindgen | 9 246 | 2026-12-19 | - |
| pmndrs/zustand / xstate | 59 136 / 30 669 | активны | - |

Наблюдения [Факт]: react-strict-dom всё ещё 0.0.x (>1 года без стабилизации); Solito не обновлялся с 2025-10 (push 2026-09); RN-macOS отстаёт: на апрель 2026 RN 0.85.1 vs RNW 0.82.3 vs RNmacOS 0.81.7 (слайды App.js Conf 2026, [speakerdeck.com/shirakaba/expo-on-desktop](https://speakerdeck.com/shirakaba/expo-on-desktop)); сейчас RNW 0.85.4 догнал, react-native-macos 0.83.2 при RN 0.89 - отставание ~6 minor-версий.

## 2. Подходы по пунктам

### 2.1 Expo universal + react-native-web + Expo Router (+ Electron)
- Общее: 100% экранов/навигации/стилей на iOS/Android/web. Expo Router 58: async routes на web включены, data loaders / SSR вышли из unstable ([expo.dev/blog/expo-router-sdk-58-even-more-native](https://expo.dev/blog/expo-router-sdk-58-even-more-native)). Про desktop в этом посте ничего нет.
- Дублируется: всё, где RN-примитивы плохи в вебе (богатые таблицы, hover, a11y-нюансы, SEO-лендинги), нативные модули (secure storage, biometrics) - нужны web-аналоги.
- Desktop: **официальной поддержки Electron в Expo нет** [Факт: поиск не нашёл; @expo/electron-adapter экспериментальный, не обновлялся под актуальные версии - не проверено до конца]. Ручная схема: `expo export -p web` (static) и загрузка в Electron.
  - `file://` не подходит: Electron сам пишет, что нестандартная схема (как file) "can not recognize relative URLs"; Expo Router использует history API и абсолютные пути `/_expo/...`. Решение: custom scheme `app://` через `protocol.registerSchemesAsPrivileged({standard, secure, supportFetchAPI})` + `protocol.handle` с SPA-fallback на index.html ([electronjs.org/docs/latest/api/protocol](https://www.electronjs.org/docs/latest/api/protocol)). Либо hash-роутинг (в Expo Router нет штатного - [Не проверено]).
  - Deep links: `app.setAsDefaultProtocolClient('qaspa')` + `second-instance`/`open-url` -> `router.push`. Работает, но обработка на 3 ОС отличается (Windows/Linux: argv; macOS: open-url) - кода на ~100-200 строк.
- Зрелость: mobile/web - высокая (Uniswap mobile на Expo 57). Desktop-слой - самосбор.
- Риск: Metro-web bundle тяжелее Vite; react-native-web 0.22 - один мейнтейнер-ядро (necolas), риск bus factor [Мнение].
- Прогноз: выживет на mobile/web на годы; desktop - зависит от вас.

### 2.2 Solito / Expo Router vs TanStack Router / React Router с shared screens
- Solito 5.0.0 (2025-10): общий навигационный слой над Next.js+RN; **Next.js не нужен для кошелька** (SSR не требуется для приложения), активность низкая [Факт: push 2026-09-10]. Для нас - лишняя зависимость [Мнение].
- Паттерн Uniswap [Факт, репо Uniswap/interface]: web = Vite 8 + **react-router 7.18** + react-native-web 0.19.13; mobile = **React Navigation** (7.x), не Expo Router; `apps/mobile` на `expo 57.0.2`/RN 0.86. Т.е. навигация НЕ общая, экраны/фичи общие через packages. Это честный компромисс.
- TanStack Router (15k stars, типобезопасный): подходит для web/Electron-клиента; для RN есть только экспериментальное использование [Не проверено].
- Вывод [Мнение]: общие "screen-компоненты" без навигации внутри, роутинг - тонкие per-platform адаптеры (`useNavigation()` интерфейс в core).

### 2.3 React Native Windows / macOS / Skia desktop / Linux
- RNW (Microsoft): 17.4k stars, 0.85.4 поддерживает RN 0.85/0.84/0.83; используется самой Microsoft (Outlook, Teams, Xbox Store и др. - по слайдам App.js, не проверено первоисточником). Отстаёт от RN-latest на ~4 версии.
- react-native-macos: 0.83.2 при RN 0.89; сообщество маленькое.
- Expo desktop: **не поддерживается** [Факт, слайды App.js 2026]: `expo prebuild`, `expo run` macOS, `eas build/submit/update` для desktop - unsupported; из 69 iOS-модулей Expo только 24 работают на macOS; идёт community-проект expo-desktop (не upstream).
- Linux: **нет** поддержки RN [Факт: ни в слайдах, ни в README Lynx/Valdi]. Есть community-эксперименты (react-native-gtk и т.п.) - [Не проверено], как production-базу не рассматривать.
- Skia desktop: RN Skia рисует canvas, но это не UI-фреймворк для кнопок/форм/a11y.
- Риск для кошелька: a11y, IME, secure input, автообновление/подпись (MSIX, notarization) - всё руками; сообщество и пакеты (RN Directory) малы. Три разных native-проекта (win/mac/linux нет) -> Linux всё равно придётся закрывать web-оболочкой = **дублирование стека**.
- Вывод [Мнение]: не брать как основу desktop; вернуться к вопросу при зрелом expo-desktop upstream.

### 2.4 Tauri 2 / Capacitor / Electron / Electrobun / Lynx / Valdi
- **Electron** 45.8.2, 124k stars: Chromium одинаковый на 3 ОС, предсказуемый, зрелое автообновление; тяжёлый (~100+ МБ). Production: Ledger Live Desktop, Bitwarden Desktop, MetaMask? (extension, не Electron). Подтверждено в репо: Ledger Live desktop - Electron, Bitwarden desktop - Electron + Rust `desktop_native` (napi) [Факт].
- **Tauri 2** 113k stars: stable 2.x; mobile есть, но сама команда: "overpromised mobile as first class citizen... not all of our desktop features and plugins are ported or available on mobile" ([v2.tauri.app/blog/tauri-2-0-0-release-candidate](https://v2.tauri.app/blog/tauri-2-0-0-release-candidate/)). Системный WebView: WebKitGTK на Linux / WKWebView / WebView2 - **разные движки**, особенно проблема Linux (WebKitGTK; WebAssembly/crypto.subtle/perf отличаются) [Мнение, общеизвестно]. Плюс: Rust-бэкенд = ядро подписи нативно без wasm. Tauri v3 в alpha. Для кошелька с WASM в WebView - риск разной производительности/поведения.
- **Capacitor 9.2** (17k): web-приложение в WebView на iOS/Android; plug-ins для biometrics/secure storage есть. Для desktop - Electron-плагин community (не Ionic-поддержка) [Не проверено]. Нативность UI слабая; для финансового приложения UX ниже RN.
- **Electrobun 2.0.8** (13k): Bun + системный WebView, молодой (>=1 год?) [Не проверено]; для кошелька - рано.
- **Lynx 4.3.0** (ByteDance, 15k): "native rendering on Android, iOS and Web, or pixel-perfect ... via custom renderer"; Lynx Explorer запускается на Android/iOS/Harmony/Windows/macOS ([README](https://github.com/lynx-family/lynx)). CSS-подобный, React-API (ReactLynx). Экосистема малая, продакшн в основном ByteDance. Риск: управление одной компанией, пакетов крипто нет.
- **Valdi 1.0.0** (Snap, 16k): TS -> нативные view на iOS/Android/macOS; web в beta; "8 лет в проде Snap"; требует Bazel-подобную сборку/`valdi` CLI; Linux/Windows - нет в бейдже платформ [Факт: README].
- Flutter/Compose Multiplatform/Kotlin - кратко: единый UI на все 5 платформ реально существует (Flutter: iOS/Android/web/win/mac/linux), но не TypeScript - противоречит условию монорепо TS; WASM-ядро Rust через flutter_rust_bridge. [Мнение] только как запасной вариант.

### 2.5 react-strict-dom / StyleX / Expo DOM components
- RSD 0.0.55: Meta, цель - DOM-подобный API (`html.div`, StyleX) для web+RN. [Факт] версия 0.0.x уже >1 года, последний publish 2026-01; нет сообщений о крупных сторонних production-использованиях [Не проверено]. Выбирать как фундамент на много лет - **рискованно**.
- StyleX (10.5k, Meta) - зрелая атомарная стилизация для web; для RN - через RSD. Токены: `defineVars` - хорошо ложится на design tokens.
- **Expo DOM components** (`'use dom'`): web-код в WebView на native, как есть на web. Ограничения [Факт, docs.expo.dev/guides/dom-components]: только сериализуемые props, асинхронный мост, нет SSR, нельзя `children`, нет нативных view внутри, медленнее Hermes. **Для кошелька: допустимо для редких "тяжёлых" экранов (графики, dApp-браузер), но НЕ для основного UI/ввода сида/подписания** - отдельный JS-контекст = расширение поверхности атаки [Мнение].

### 2.6 Tamagui universal
- 3.3.3 (2026-11), 14k stars; компилятор статически извлекает стили для web, токены/темы first-class. Был основой Uniswap [известно из прошлых версий; сейчас в `apps/mobile/package.json` Uniswap используется `uniwind 1.7.0` (Tailwind для RN), а packages/ui не содержит Tamagui - см. раздел 3; [Мнение]: Uniswap мигрировал прочь от Tamagui, причина в репо не проверялась].
- Плюсы: токены+темы+адаптивность. Минусы: концентрация на одном мейнтейнере (Nate Weaver), сложный компилятор/конфиг, breaking между версиями, desktop - только через web.
- Вывод: не брать как *единственную* опору; если брать - только для токен/тема слоя с запасным выходом.

### 2.7 Headless-архитектура + platform extensions
- Идея: пакеты `core` (домен, state machines XState/zustand-vanilla, use-cases, ports/интерфейсы: Storage, Keystore, Biometrics, Network), `ui-tokens` (токены -> CSS vars + RN theme через Style Dictionary), `ui-primitives` (Button/Text/Stack с одним контрактом, 2 реализации), `apps/web`, `apps/mobile`, `apps/desktop`.
- Расширения `.native.tsx/.web.tsx/.electron.tsx`: Metro поддерживает `.ios/.android/.native/.web` из коробки; Vite - через плагин резолва `resolve.extensions` (можно задать `['.web.tsx', '.tsx', ...]`), Electron-renderer = web + `.electron.tsx` как отдельный extensions-список во втором конфиге. Работает, но [Мнение]: "ромб" файловых расширений скрывает платформенный код - для крипто-кошелька лучше **явные порты (DI)** для всего, что связано с ключами, а расширения - только для презентации.
- Плагины/слоты: слоты = типизированные точки расширения (`registerSlot('home.widgets', Component)`), контракт в `core`, рендер per-platform. Динамическая загрузка кода сторонних плагинов на mobile (iOS App Store) ограничена: JS OTA допустим только как часть вашего приложения, чужой исполняемый код - риск правил Apple и безопасности [Мнение; проверить гайдлайны 2.5.2]. Реалистично: плагины = декларативные манифесты + вшитые сборкой модули; сторонний код только в web/extension в sandbox iframe/worker.
- Риск: дисциплина границ (`dependency-cruiser`, как у Rainbow/ Bitwarden - у Rainbow в корне `.dependency-cruiser.cjs`) [Факт].

### 2.8 Rust core: WASM / UniFFI / napi
- Единый Rust-крейт (подпись, PQ-крипто, сериализация транзакций) + 3 биндинга:
  - **Web/Electron-renderer:** wasm-bindgen (9.2k, зрелый). Constant-time/side-channel в WASM: гарантий нет, память JS-доступна; для ключей лучше держать подпись в Electron main (napi) или отдельном Worker [Мнение].
  - **RN:** uniffi-bindgen-react-native 0.31.0-8 (582 stars, **pre-1.0, один основной мейнтейнер**, JSI + TurboModule, умеет генерировать и wasm-bindgen крейт: "you annotate your Rust once, and build for Android, iOS, the Web, and Node.js" - README). Альтернатива: **react-native-nitro-modules 0.37.2** (Margelo, 2k stars, C++/Swift/Kotlin, очень активен) - писать тонкий C ABI-слой над Rust самим; Uniswap использует Nitro для `hashcash-native` [Факт: packages/hashcash-native/nitro.json].
  - **Electron:** napi-rs (Bitwarden: `apps/desktop/desktop_native/napi`, `core`, `biometric`, `secure_memory` [Факт]) либо тот же WASM.
  - **Tauri:** нативно.
- Зрелость: wasm-bindgen и napi-rs - production; UniFFI-rs (Mozilla, 5.2k, используется в Firefox mobile) - зрелый для Swift/Kotlin; **UniFFI->RN путь - самый незрелый** звено. Страховка: стабильный C-подобный API ядра (мало функций, байты in/out), чтобы заменить биндинг не трогая ядро.
- Pre-1.0 пакет с одним мейнтейнером в цепочке подписи кошелька - **главный технологический риск** этого раздела.

## 3. Как делают реальные кошельки (репо, факты из gh api)

| Проект | Репо | Структура | Что общее | Что дублируется / desktop |
|---|---|---|---|---|
| Uniswap | [Uniswap/interface](https://github.com/Uniswap/interface) (бывший universe; 5.5k stars) | `apps/{web,mobile,extension}`, `packages/{ui,uniswap,wallet,utilities,cryptography,...}`; Nx, bun | web: Vite 8 + react-router 7 + react-native-web 0.19.13; mobile: Expo 57 / RN 0.86 + React Navigation 7 + uniwind + Nitro; extension: WXT 0.20 | Навигация и shell у каждого свои; desktop-приложения нет (web + extension + mobile). Общее: UI-пакет, логика кошелька, API, i18n |
| Rainbow | [rainbow-me/rainbow](https://github.com/rainbow-me/rainbow) | Один RN-репо (RN 0.81, Expo 54 в зависимостях), `rock.config.mjs` | mobile only (в этом репо) | web/extension - отдельные репо [не проверено] |
| MetaMask | [metamask-mobile](https://github.com/MetaMask/metamask-mobile) (3k), [metamask-extension](https://github.com/MetaMask/metamask-extension) (13k), [MetaMask/core](https://github.com/MetaMask/core) | **Три репо**; общая логика вынесена в `@metamask/*` пакеты (core) | Контроллеры (headless!), snaps, keyring | UI полностью разный (RN vs React DOM); mobile на Expo ^57 / RN 0.86.3 с патчами. Desktop-приложения нет |
| Ledger Live | [LedgerHQ/ledger-live](https://github.com/LedgerHQ/ledger-live) | `apps/ledger-live-desktop` (Electron), `apps/ledger-live-mobile` (RN+Expo), `libs/ledger-live-common`, `libs/ui` (+ coin-modules, live-signer-*) | Логика (`ledger-live-common`), типы, coin-модули, device-стек (DMK) | UI-слои два: desktop React DOM, mobile RN; общий `libs/ui` с react/native/web подпапками. Desktop = Electron |
| Bitwarden | [bitwarden/clients](https://github.com/bitwarden/clients) (14k) | `apps/{web,desktop,browser,cli}`, `libs/{common,ui,vault,key-management,...}`; Angular + Electron, Rust `desktop_native` (napi) | Angular-компоненты `libs/angular`, `libs/ui`, key-management, state | Mobile - отдельное нативное приложение (другой репо), не TS-монорепо. Desktop = Electron + Rust |
| Phantom, Notion | - | закрытый код; публичной архитектуры не проверял | - | [Не проверено] |

Вывод [Мнение]: нет ни одного крупного кошелька, который запускает **один UI-код на web+mobile+desktop через RN-desktop**. Единственный "общий UI mobile+web" - Uniswap (react-native-web), и даже он держит раздельную навигацию и shell.

## 4. Три лучшие архитектуры для Qaspa

Оценки: 🎯 уверенность, 🛡️ надёжность, 🧠 сложность; объём - порядок на первую рабочую версию.

### A (Рекомендуется): Headless core + Expo mobile + Vite web + Electron desktop, Rust-ядро
🎯 8   🛡️ 8   🧠 6   ~8-14k строк инфраструктуры/общих пакетов (без экранов)
- `packages/core` (TS, framework-free, XState/zustand-vanilla, порты), `packages/crypto-core` (Rust) c тремя биндингами (wasm-bindgen для web; napi-rs в Electron main; uniffi-bindgen-react-native или Nitro-обёртка для RN), `packages/tokens` (Style Dictionary -> CSS vars + RN theme), `packages/ui` (примитивы + 2 реализации, `.web/.native`), `apps/{mobile (Expo), web (Vite+React Router/TanStack), desktop (Electron загружает web-билд через app:// протокол + preload)}`. Экраны: общие "screen"-компоненты на примитивах из `packages/ui`, если примитивы дают паритет; иначе per-platform экраны поверх общих контроллеров.
- Плюсы: путь Uniswap/Ledger/Bitwarden; desktop на трёх ОС одинаков (Chromium); нет зависимости от RN-desktop; ключи в Electron main/Rust.
- Минусы: Electron тяжёлый; примитивы UI придётся поддерживать в двух реализациях; web и mobile экраны не 100% общие.
- Дублирование: примитивы UI (2 реализации), навигация shell, хранилище ключей (Keychain/Keystore vs OS keychain через napi vs WebCrypto/IndexedDB).

### B: Expo universal (RN + react-native-web) для mobile+web, Electron оборачивает web-экспорт
🎯 7   🛡️ 7   🧠 5   ~5-9k строк
- Самый высокий процент общего UI (~80-90% экранов). Uniswap держит похожую схему (RNW), но с отдельной навигацией.
- Плюсы: минимум дублирования экранов. Минусы: web-качество (a11y, hover, длинные таблицы), desktop-слой нестандартный (нет поддержки Expo/Electron), зависимость от RNW/Expo Router на 5+ лет, тяжёлый Metro-web bundle, каждый RN-апгрейд бьёт и web, и desktop.
- Подходит, если приоритет - скорость вывода и один состав команды.

### C: React Native Desktop (RNW + RN-macOS) + Expo + web, Linux через web/Electron
🎯 4   🛡️ 4   🧠 8   ~10-18k строк
- Максимум "нативности", но Linux нет, Expo desktop не поддерживается, отставание версий, мало пакетов. Нужна своя инфраструктура prebuild/CI/sign. Для кошелька, где важнее надёжность и аудит, не рекомендую как базу.

Отвергнуто: Tauri-mobile как основа (команда сама признаёт недоведённость mobile), Lynx/Valdi (ровно один главный владелец, мало крипто-экосистемы; Valdi без Windows/Linux), Electrobun (молод), Capacitor (UX).
Tauri как *desktop*-оболочка вместо Electron - валидная замена в A (🎯 6): Rust напрямую, малый размер, но разные WebView на ОС, особенно Linux.

## 5. Список рисков (по убыванию)

1. UniFFI->RN (0.x, один мейнтейнер) в цепочке подписи; митигируем узким C-API ядра и тестами на векторах между wasm/napi/RN (одни и те же KAT-векторы).
2. WASM/JS-среда не даёт гарантий zeroize/constant-time; для ключей - изолированный процесс/Worker, ключи вне JS-heap где возможно.
3. PQ-подписи (большие ключи/подписи, возможно тяжёлые): производительность в WASM и на слабых телефонах - нужен бенчмарк до выбора (нет данных).
4. Зависимость от RN major-апгрейдов (RN 0.86->0.89 за ~месяцы по npm; патчи у MetaMask/Uniswap огромные - см. patches в их package.json) - постоянная операционная нагрузка.
5. Electron: размер, обновление Chromium (CVE-цикл), подпись/нотаризация/автообновление на 3 ОС; безопасность renderer (contextIsolation, CSP, custom scheme).
6. Tamagui/Solito/RSD - single-vendor/low-activity риски; не делать их несущей стеной.
7. Плагины сторонних разработчиков в wallet: исполнение чужого кода на mobile - политика Apple/Google и безопасность; ограничить декларативными слотами.
8. Дисциплина границ monorepo (иначе `.web`/`.native` расширения превращаются в разветвлённую свалку): dependency-cruiser/Nx boundaries.
9. Deep links на 3 ОС + universal links (iOS/Android) + custom scheme в Electron - отдельная подсистема тестов.

## 6. Что общее/что дублируется (A)

- Общее 100%: домен, state machines, API-клиенты, типы, i18n, токены, крипто-ядро (Rust), тестовые векторы, контракт слотов.
- Общее ~50-80%: UI-экраны на примитивах.
- Дублируется всегда: нативные адаптеры (keystore, biometrics, push, камера/QR), навигационный shell, build/release, a11y-специфика.

## 7. Что проверить дальше (PoC за 1-2 недели)

1. Rust-ядро: `sign()` + KAT -> собрать wasm + napi + RN (UniFFI-RN vs Nitro) и сравнить время/размер на PQ-подписи.
2. Electron + custom scheme `app://` + deep link `qaspa://` на macOS/Windows/Linux с web-билдом.
3. Токены: Style Dictionary -> CSS vars и RN theme; один компонент (Button) обеими реализациями + визуальный тест.
4. Слот-контракт `registerSlot` и динамические манифесты.

## 8. Разделение факт/мнение

Факты: числа в таблице раздела 1; структуры репо раздела 3; цитаты Tauri, Electron protocol, Expo DOM, слайды App.js про Expo desktop; README Lynx/Valdi/UniFFI-RN. Мнения: все рекомендации, оценки 🎯🛡️🧠, суждения о зрелости и рисках.

## 9. Что НЕ проверено

- Phantom, Notion (закрытый код).
- Actual production-использование react-strict-dom, Electrobun, @expo/electron-adapter.
- Linux-варианты RN (community).
- Причина ухода Uniswap с Tamagui (в репо виден uniwind, Tamagui не найден в packages/ui - миграция не подтверждена коммитами).
- Поддержка Expo Router в Electron с `app://` (теоретически работает, не запускали).
- Tauri mobile: готовность secure-storage/biometric плагинов.
- Правила App Store/Play для плагинной модели.

Источники: gh api (repos, releases, contents), npm view; [Tauri 2 RC](https://v2.tauri.app/blog/tauri-2-0-0-release-candidate/); [Expo Router SDK 58](https://expo.dev/blog/expo-router-sdk-58-even-more-native); [Expo DOM components](https://docs.expo.dev/guides/dom-components/); [Electron protocol](https://www.electronjs.org/docs/latest/api/protocol); [Expo on Desktop (App.js 2026)](https://speakerdeck.com/shirakaba/expo-on-desktop); [RNW docs](https://microsoft.github.io/react-native-windows/docs/supported-community-modules); README Lynx, Valdi, uniffi-bindgen-react-native, Nitro.
