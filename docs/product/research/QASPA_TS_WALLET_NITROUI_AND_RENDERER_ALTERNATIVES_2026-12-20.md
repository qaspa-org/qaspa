# NitroUI and alternative renderers

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# NitroUI: что это и стоит ли брать вместо React Native (2026-12-19)

## Вывод
Оставаться на React Native + Expo (+ react-native-web, Electron для десктопа). NitroUI сейчас альфа-проект возрастом 3 месяца, только iOS и Android, без web и desktop, без production-кейсов в первичных источниках. Он заметно интересен как направление, но не как база кошелька на годы. Точка пересмотра - 2027 H2.

## ФАКТЫ (проверены первичными источниками на 2026-12-19)

### Что такое NitroUI
- Репозиторий https://github.com/margelo/nitro-ui. Описание: "Build native iOS and Android apps with React and TypeScript." Лицензия MIT, создан 2026-09-16, 1883 звезды, 76 форков, 569 открытых issues/PR. Сайт https://nitro-ui.com ("Copyright 2026 Margelo & Callstack").
- Мобильный, не десктопный. Цели в schema.org сайта: `runtimePlatform: ["iOS","Android"]`. Установка: iOS нужен Apple Silicon Mac + Xcode 27, iOS 16+; Android API 26+ (docs/content/docs/installation.mdx).
- Это НЕ React Native. README Unistyles дословно: "Margelo's React framework that is not React Native". React используется как язык описания UI (хуки, состояние), но рендерер свой: реальные UIKit и Android views, синхронно на main thread; JS (Hermes) исполняется на main thread рядом с нативными view. Layout: Lynx Starlight по умолчанию или Yoga. Нет Fabric/shadow tree (Unistyles: "NitroUI has no shadow tree"). Нет CNG: папки ios/android лежат в git. JS-рантайм Hermes, ядро прекомпилируется в Static Hermes.
- Языки: TypeScript, Swift, Kotlin, C++ (сайт). Нативные модули: Nitro v1 (Swift/Kotlin через типизированные биндинги).
- Версии: nitro-ui-renderer / create-nitro-ui / nitro-ui-cli 0.6.1 на npm (первая публикация 2026-12-01, обновление 2026-12-11). Релизы GitHub v0.2.1 (2026-12-01) -> v0.6.1 (2026-12-11): 6 релизов за 10 дней. Unistyles-порт: "NitroUI itself is in alpha and changes often. It works with NitroUI 0.4.x."
- Мейнтейнеры (contributors): mrousavy (345 коммитов), hannojg (277), DaveyEke, lauridskern, patrickkabwe, riteshshukla04, kirillzyusko и др. Организация: Margelo (авторы Nitro Modules, VisionCamera, MMKV, quick-crypto; в org также Callstack как партнёр на сайте).
- Production-пользователи: в README/сайте/доке не нашёл ни одного. Док про миграцию говорит лишь "teams often get a first working build in a few hours" и "teams we've heard from tell us their apps feel better" - без имён. Считать production-кейсы неподтверждёнными.

### Связь с Nitro Modules
- Nitro Modules (https://github.com/margelo/nitro, 2034 звезды, MIT, `react-native-nitro-modules` 0.37.2 на npm, обновлён 2026-12-19) - слой нативных модулей/JSI-биндингов, работает под React Native. NitroUI использует Nitro (v1) как способ вызова Swift/Kotlin, но заменяет весь рендер-стек RN. Т.е. Nitro Modules работает и в RN, и в NitroUI; NitroUI - отдельный фреймворк сверху Nitro, не часть RN.
- Margelo-библиотеки уже заявляют двойную поддержку: react-native-graph ("for React Native and NitroUI"), nitro-sqlite ("for NitroUI & React Native"), react-native-quick-crypto v2 (@next) для NitroUI (docs/runtime.mdx; в NitroUI нет встроенного `crypto`).

### Заменяет ли RN
- Позиционирование: альтернатива RN, не надстройка. Есть руководство и agent-skill "migrate-from-react-native": JSX портируется на `nitro-ui-renderer` (`layout` вместо `style`), навигацию переписывать на NitroUI navigation, Skia-рисование на `nitro-ui-tgfx`, нативные библиотеки RN нужно заменять на NitroUI-пакеты или оборачивать в Nitro-модули. То есть экосистема RN-библиотек (Expo-модули, navigation и т.д.) напрямую не переиспользуется.
- Roadmap (по открытым issues, не по официальному документу; официального roadmap не нашёл): web - issue/PR #1111 "feat(web): support web" открыт от 2026-12-04 (контрибьютор artus9033, не смержен; DOM + WASM-layout); OTA #1159/#1101; WebView #1292; анимации layout #1047; Svelte #906, SolidJS #917 - запросы. Desktop: сторонний форк https://github.com/imranbarbhuiya/nitro-ui-desktop (19 звёзд, создан 2026-12-04, "Run NitroUI apps on macOS with native AppKit views"), не Margelo. Windows/Linux desktop не найдено.
- Известные открытые баги: например #920 (iOS анимации transform), #1476 (Android window).

### Unistyles и NitroUI
- jpudysz/react-native-unistyles (2986 звёзд, push 2026-12-18, latest 3.9.1 от 2026-12-08). PR #1406 "feat: add support for Nitro UI" и #1407 смержены 2026-12-07. Порт - отдельный пакет `unistyles` (только TS, без C++ ядра) в `packages/nitro-ui`, статус alpha; RN-версия `react-native-unistyles` остаётся в том же репо и продолжает релизиться (README разделяет "Unistyles for NitroUI (alpha)" и основной пакет). Автор, jpudysz, по вашей справке работает в Margelo.
- Что это значит: первичные источники НЕ показывают отказа от RN-версии. Риск реален, но косвенный: фокус мейнтейнера (сотрудника Margelo) может сместиться на NitroUI. Это мой вывод, не факт.

### Альтернативы (данные GitHub API 2026-12-19)
| Проект | Звёзды | Лицензия | Релиз | Платформы |
|---|---|---|---|---|
| React Native | 127k | MIT | 0.89.1 | iOS/Android (+web через RNW, desktop через сторонние) |
| Expo | 54k | MIT | SDK 58 (expo 58.1.4) | iOS/Android/web |
| Lynx (ByteDance, lynx-family/lynx) | 15.3k | Apache-2.0 | 4.3.0 (2026-12-14) | iOS/Android/web, desktop ограниченно |
| Valdi (Snap) | 16.4k | MIT | 1.0.0 (2026-11-30) | iOS/Android/macOS, TSX -> нативные views |
| Flutter | 182k | BSD-3 | стабилен | iOS/Android/web/desktop, свой Skia/Impeller рендер |
| Compose Multiplatform (JetBrains) | 19.5k | Apache-2.0 | стабилен для iOS/Android/desktop, web бета | Kotlin |
| react-native-skia | 8.8k | MIT | 2.x | библиотека рисования внутри RN, не фреймворк |
| Zed (GPUI) | 97k | NOASSERTION | - | Rust, GPUI не позиционируется как стабильный публичный UI-фреймворк |
(Lynx/Valdi описание: Lynx "Empower the Web community and invite more to build across platforms"; Valdi "cross-platform UI framework that delivers native performance". Глубину зрелости Lynx/Valdi/Compose web я не проверял, только метаданные.)

## МОЁ МНЕНИЕ (не факты)

### Сравнение для кошелька (web + iOS/Android + Electron, годы, plugin/slot UI, Rust-ядро подписи, security-first)
- RN + Expo: самая зрелая экосистема, Rust-ядро через uniffi/Nitro/JSI, web через react-native-web или отдельный Next/Vite с общим TS, Electron с общим React-кодом (слой UI web). Риск: сложность New Architecture, зависимость от Expo/Meta, но поддержка и найм лучшие. Для plugin/slot UI подходит (JS-композиция, динамические слоты). Рекомендуется.
- NitroUI: плюс - нативные списки/ввод, архитектурно чище. Минусы для нас: альфа 0.x с релизом раз в 1-2 дня, ломающие изменения, нет web/desktop (а у нас обязательны web и Electron), требуется Xcode 27 и узкая сборочная среда (Apple Silicon, Bun), RN-экосистема (WalletConnect, аппаратные кошельки, биометрия, camera/QR - часть через Margelo-библиотеки) не переносится, нет подтверждённого production. Для кошелька это неприемлемый риск цепочки поставок и аудита. Возможна точка наблюдения: если выйдет 1.0, web/desktop и 2-3 публичных production-приложения.
- Lynx/Valdi: интересны (корпоративная поддержка ByteDance/Snap), но у обоих экосистема компонентов и инструментов для крипто-кошельков мала; Valdi только что вышел 1.0, Lynx web-first. Не берём как базу, следим.
- Flutter / Compose Multiplatform: зрелые, один код на все платформы включая desktop; но свой рендерер (кастомная доступность и безопасность ввода требуют внимания), другой язык (Dart/Kotlin), потеря общего TS с web и plugin/slot UI на JS. Рационально только при отказе от React.
- react-native-skia: не альтернатива, а инструмент для графики (графики, анимации) внутри RN.
- GPUI-подобное: Rust UI без зрелого мобильного пути, нет.

### Практические шаги
1. Держать UI-слой кошелька отдельно от рендера: бизнес-логика, state, plugin-контракты на чистом TS + Rust-ядро за узким интерфейсом (uniffi/Nitro-подобный). Это снижает стоимость будущей смены рендерера на NitroUI/другой.
2. Нативные модули писать как Nitro-модули (работают в RN, и потенциально в NitroUI) - дешёвый опцион.
3. Для стилей не привязываться жёстко к Unistyles C++ ядру; рассмотреть, что есть замена (StyleSheet из RN / отдельный токен-слой). Следить за релизами react-native-unistyles 3.x.
4. Пересмотр: через 6-9 месяцев проверить - NitroUI >= 1.0, смерженный web (#1111), хотя бы два публичных production-приложения, независимый аудит безопасности.

## Источники
- https://github.com/margelo/nitro-ui , https://nitro-ui.com
- docs: .../margelo/nitro-ui/docs/content/docs/{installation,index,migrate-from-react-native,runtime}.mdx
- https://github.com/margelo/nitro-ui/issues/1111 , /pull/1007
- https://github.com/jpudysz/react-native-unistyles (README, PR #1406, #1407, packages/nitro-ui/README.md)
- https://github.com/margelo/nitro , npm: nitro-ui-renderer, react-native-nitro-modules, react-native-unistyles
- https://github.com/imranbarbhuiya/nitro-ui-desktop
- https://github.com/lynx-family/lynx , https://github.com/Snapchat/Valdi
- Не проверено: независимые продакшн-отчёты, внутренний roadmap Margelo, реальная работа NitroUI на устройстве, зрелость web у Lynx/Compose.
