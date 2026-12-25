# Выбор styling-стека: web + Expo/RN + Electron, token-first (research от 2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. Items labelled as unconfirmed are not verified.

Метки: [F] проверенный факт (источник), [О] мнение/вывод автора, [?] не подтверждено. Данные собраны через gh API / npm registry / официальные docs 2026-12-19. Оговорка: часть страниц docs читалась через WebFetch (малая модель пересказывает), такие места помечены "(пересказ)" - перед решением сверить вручную.

## 0. Резюме

- Ни один кандидат не даёт "один API + зрелый + много лет без риска". Главный вывод: самый безопасный путь для многолетнего проекта - токены как единственный владелец (TS/DTCG -> генерация), а слои рендеринга сменные (гибрид, п.5). [О]
- RSD+StyleX: идеологически самый "правильный" (веб-стандарты), но по состоянию на сегодня выглядит как проект с затухающим темпом: нет npm-релиза с 2026-01-09, создатель вне Meta, native-покрытие CSS неполное. [F+О]
- Unistyles 3 + RNW: самый живой и удобный на native, но bus factor = 1, breaking в минорах, web = runtime (не static), для Vite/Next после 4.0 нет заменителя Babel-плагина. [F+О]

## 1. React Strict DOM (RSD)

### 1.1 Факты о проекте
- npm react-strict-dom 0.0.55, опубликован 2026-01-09; последние релизы: 0.0.54 (2025-10-02), 0.0.55 (2026-01-09); с тех пор в npm нет новых версий (`npm view react-strict-dom time`). GitHub Releases: последний тег 0.0.54. [F]
- Репо переехало facebook -> react/react-strict-dom (https://github.com/react/react-strict-dom), 3580 stars, 104 open issues. [F]
- Peer: react ^19, react-dom ^19, react-native >=0.79.5; зависит от @stylexjs/babel-plugin ^0.18.3 (на main; текущий StyleX 0.19.2). [F] https://github.com/react/react-strict-dom/blob/main/packages/react-strict-dom/package.json
- Коммиты за 90 дней (с 2026-09-19): 4 коммита, 3 автора (SamChou19815 - 2 Flow-типа, ZainnQureshii - fix matrix translation, rubennorte - public RN exports). С 2026-01-01: ~21 коммит; по месяцам с октября 2025: 13/5/15/1/1/0/2/10/4/0/0/1/4 (окт25...ноя26). [F, gh api commits]
- Кто: SamChou19815 (Facebook/Meta, Flow), rubennorte (Meta, RN core), martinbooth (Meta, company=Facebook), yaminyassin (Constellation Tech Hub, внешний), NickGerleman (RN core). Создатель Nicolas Gallagher: последний коммит 2026-01-09 (релиз 0.0.55); в GitHub-профиле bio "Creator of Normalize.css, React Native for Web, and React Strict DOM. Ex-Meta, Ex-Twitter", company "Pierre Computer Company". [F, gh api users/necolas]
- Вывод [О]: ядро-автор ушёл, активные ревью/фичи с лета 2026 почти остановились; остаются maintenance-коммиты. Это самый серьёзный риск для "многолетней" ставки.

### 1.2 Использует ли Meta на native
- necolas, 2025-02-11 (Discussion #270): "React Strict DOM is already used in production at Meta to render web components using React Native on VR for Facebook and Instagram. Hundreds of web components were converted..." [F] (через GraphQL API discussions). Того же ответа: "it is not a total replacement for existing React Native JS APIs". Про Threads/Instagram/Facebook мобильные приложения - подтверждения нет; Threads мобильный - нативный. [?]
- README: "Building with RSD is helping teams at Meta ship features faster, to more platforms, with fewer engineers." [F]
- Свежих (2026) публичных заявлений/докладов React Conf/App.js про рост использования RSD не найдено. [?] Доклад Gallagher на GitNation (React Advanced/Node congress) существует: https://gitnation.com/contents/react-strict-dom-cross-platform-react-based-on-the-web [F]
- Оценка [О]: подтверждённый prod = VR-поверхности (Quest) с web-компонентами; не массовое мобильное приложение. Для сравнения StyleX (без RSD) реально масштабно используется в Meta (Facebook, Instagram, WhatsApp, Messenger, Threads - https://engineering.fb.com/2025/11/11/web/stylex-a-styling-library-for-css-at-scale/) и Figma, Snowflake, Linear (миграция завершена, https://linear.app/now/styling-linear-for-the-future-stylex).

### 1.3 Что не поддерживается на native (docs, пересказ)
Источник: https://react.github.io/react-strict-dom/api/css/ и /api/html/ (+ https://github.com/react/react-strict-dom/blob/main/packages/website/docs/contribute/02-technicals/02-native.md)
- Layout: нет CSS flow/inline/inline-block/inline-flex/grid (issues #1, #2; в доках: "can result in unexpected layout of text relative to web"). block эмулируется flexbox-аппроксимацией. position: fixed/sticky - нет. [F]
- Анимации: css.keyframes/animation* - нет (issue #3 открыт с 2024-02); transitions - полифил через Animated; открыт issue #482 "Publish react-strict-animated". [F]
- Значения: calc(), clamp(), min(), max() - нет (issue #418 открыт); url() нет. [F]
- Transforms: rotate/scale/translate (отдельные свойства), matrix3d, translate3d и др. - нет. [F, пересказ]
- Псевдо/медиа: :hover/:active/:focus, ::placeholder, @media (width, prefers-color-scheme), reduced-motion - полифилом (React context + JS). Известные баги: media query в defineVars на устройстве (#283), dark default игнорируется (#456), kebab-case в defineVars (#505). [F]
- Текст: issues #278 "Better style support for text on native", #474 (выделение текста iOS), #136 (lineClamp на Android убивает select). Стили текста наследуются эмуляцией через Context. [F]
- HTML: нет dialog, form, select, option, svg, progress, input checkbox/radio/date/file/color; нет href/target у `a`; onClick не нативен (маппится на pointer events, пересказ - проверить); много aria-* не поддержано (#422, #524). [F, пересказ]
- Кнопки/Pressable: баги #374, #491 (Button unclickable после смены disabled/цвета). [F]
- Смешивать RSD и RN-стили: "Mixing RSD and RN elements in the same file is not recommended. Don't mix RSD styles with RN styles either" (necolas), для интеропа `compat.native`. [F]
- Типы: пакет написан на Flow, TS d.ts генерируются; web и native d.ts расходятся (`compat` нет в web-типах) - проблема для моно-репо с TS (comment от joaqo в #270, 2026-01-28); монорепо-баг #260. [F]
- Native тянет runtime-overhead: "some overhead is inherent when you're adding features missing in React Native core" (necolas). Количественных публичных бенчмарков нет; в репо есть packages/benchmarks (perf, size), числа в докс не публикуются. [F/?]

### 1.4 Направление RN core
- RN 0.77 добавил display: contents, boxSizing, mixBlendMode, outline (только New Arch) https://reactnative.dev/blog/2025/01/21/version-0.77 ; boxShadow/filter ранее. RSD docs: "RSD has helped drive the addition of new capabilities to React Native so that they match W3C specifications" [F]. RN 0.82 - только New Architecture; 0.85 (2026-04) удаляет Legacy Arch, Shared Animation Backend (Animated flexbox на native driver); 0.86 (2026-06-11) без user-facing breaking; репо RN, React, Metro, Yoga переехали facebook -> react org (React Foundation). Сейчас RN 0.89.1, Expo latest 58.1.4 (SDK 57 = RN 0.86). [F]
- [О] Движение RN к web-спекам реально, но темп "CSS-совместимости" в core не гарантирует, что RSD доживёт: RSD нужен именно как слой полифила; если core закроет разрыв, RSD становится тоньше, и наоборот - если Meta потеряет интерес, полифилы остаются без владельца.

### 1.5 Expo + RSD + RNW
- В Expo-доках/релизах SDK 56/57 RSD не упоминается (changelog sdk-57; поиск по expo/expo даёт только docs talks.ts). Официальной поддержки/шаблона от Expo нет. [F]
- Зато в RSD есть рабочий пример apps/expo-app: expo ^56.0.0, react 19.2.3, RN 0.85.3, rsd 0.0.55; настройка = babel preset `react-strict-dom/babel-preset` поверх `babel-preset-expo` + PostCSS-плагин для web-extraction; metro.config без изменений. Docs: "requires latest Expo SDK with New Architecture". [F] https://github.com/react/react-strict-dom/tree/main/apps/expo-app
- RSD на web не использует react-native-web: рендерит настоящий DOM (div/span) и StyleX-CSS; RNW для него не нужен. Это плюс для headless-виджетов (см. 1.7). [F: README/docs; вывод]
- Issue #359: data-layoutconformance="strict" конфликтует с expo-router Stack. [F]

### 1.6 Токены в RSD
- css.defineVars / css.defineConsts / css.createTheme; файлы обязаны называться `*.css.{js,ts,tsx...}`, "Only CSS variables can be defined in these files", каждый вызов - named export. [F] docs learn/05-theming-components.md
- На web: CSS custom properties; на native: полифил через React Context ("CSS Custom Properties, Media Queries, Inheritance, Relative Units - by using React Context"). Dark mode: @media (prefers-color-scheme) внутри значения. [F]
- Ограничение для token-first [О]: токены должны быть статически вычислимыми литералами; импорт значений из произвольного TS-модуля ограничен. Практично - генерировать .css.ts из DTCG/Style Dictionary (style-dictionary 5.8.1 на npm; готового стабильного stylex-transform в экосистеме я не проверял [?]).
- Поддержка "смены темы по команде пользователя" (не только OS) - через createTheme и передачу theme в style элемента. [F]

### 1.7 Headless web-виджеты (Zag/Ark, Base UI)
- Так как RSD/StyleX на web выдаёт DOM + className, стилизация Base UI/Zag через `stylex.props()` -> className/style штатна [О, архитектурно; в этом спайке не проверялось]. На native эти библиотеки не работают (DOM), значит интерактивные виджеты (select, dialog, menu) нужны отдельно (.native.tsx) в любом варианте. Это структурное ограничение всех кандидатов.

### 1.8 Electron
- Renderer = Chromium + web-сборка; StyleX/RSD web через Vite/webpack/PostCSS - как обычный web. Отдельных проблем не найдено. [О] (@stylexjs/unplugin 0.19.2 - Vite/Rollup/webpack/esbuild).

## 2. StyleX

- 0.19.2 (npm 2026-11-12), релизы: 0.16.0 2025-09-26 ... 0.17.5 2026-01-21, 0.19.1 2026-09-15, 0.19.2 2026-11-12. До сих пор 0.x (1.0 roadmap не найден [?]). Репо meta/stylex (facebook/stylex), 10.6k stars, 303 open issues; сообщество: contributors nmn, mellyeliu, necolas, henryqdineen. За 90 дней: ~40 разных авторов, активные ядровые: mellyeliu (22), henryqdineen (17), vjeux, dwei-figma (Figma). [F]
- Масштаб: стандартная система стилей в Meta (FB, IG, WhatsApp, Messenger, Threads), внешне Figma, Snowflake; Linear мигрировал (2026-08). Meta Astryx design system (beta 2026-06-18) построена на StyleX, web only. [F]
- Build-time: компилятор -> статический атомарный CSS; defineVars -> CSS variables, defineConsts инлайнятся. По размеру: "Atomic classes reduced CSS size by 80%" (Meta eng blog). Других независимых бенчмарков со ссылками не нашёл. [F/?]
- Интеграции: @stylexjs/unplugin (Vite, Rollup, esbuild, webpack), postcss-plugin, Next; Rust-компилятор SWC от сообщества (@stylexswc/*, 0.20.2). [F]
- Нативного рантайма у StyleX самого по себе нет: native идёт только через RSD. [F]

## 3. Unistyles 3 + react-native-web

### 3.1 Проект и люди
- react-native-unistyles 3.9.1 (npm 2026-12-08), 2986 stars, GitHub-issues 0 open (трекер зачищен), push вчера. Peer: react-native >=0.85, react-native-nitro-modules, reanimated, edge-to-edge, @react-native/normalize-colors; docs: Expo SDK 56+, RN 0.85+, React 19, Xcode 16.4+, New Architecture обязательна без opt-out, Expo Go не поддерживается (нужен dev build). [F] https://www.unistyl.es/v3/start/getting-started (пересказ), npm
- Maintainers: jpudysz (Jacek Pudysz) ~2320 contributions, Brentlok 304, дальше десятки. За 90 дней: 322 коммита jpudysz из ~380 (~85%), остальные разовые. Профиль jpudysz: company "Margelo", "SWE at Margelo". Sponsors: 3 (GitHub Sponsors). [F] -> bus factor практически 1.
- Риск-сигнал [О]: Unistyles-репо теперь содержит порт "Unistyles for NitroUI (alpha)" - NitroUI = React-фреймворк Margelo "that is not React Native". Вероятно, фокус автора/работодателя частично смещается; для RN-версии это пока не отражено в релизах (3.9.x выходят каждые 1-2 недели).
- Релизы (12 мес): 3.0.16 (2025-10) ... 3.2.5 (2026-05) ... 3.3.0 (07-10), затем 3.4.0 (10-01), 3.5.0 (10-05), 3.6.0 (10-21), 3.7.0 (10-28), 3.8.0 (11-02), 3.9.0 (11-25), 3.9.1 (12-08): 8 минорных релизов за 10 недель. [F]
- Breaking в минорах [F, release notes]: 3.4.0 - min RN 0.81; 3.7.0 - UnistylesRuntime.themeName всегда app theme; 3.8.0 - min RN 0.85 / Expo 56; 3.9.0 - Babel-плагин deprecated, будет удалён в 4.0, styles.useVariants() больше не мутирует styles (есть codemod). Явно запланирован 4.0.
- Нативная часть: C++ + Nitro Modules (react-native-nitro-modules latest 0.37.2 - пин рекомендуется), правит ShadowTree напрямую (использует ShadowNode::getFamilyShared()); в релизах: фиксы гонок (nativePropsMutex), утечки памяти при reload, фризы экранов, React Compiler memo, Suspense. Это нормальные "детские" болезни глубокой интеграции, но и главный класс риска при апгрейдах RN. [F]
- Производительность: "adds under 0.1 ms to your StyleSheet" (README, собственный claim); 3.6.0 table: plain view re-render 13.0 -> 6.4 (3.5.3 -> 3.6.0, единицы не указаны); web: обновление правил в 3.8.0 в 2-8x быстрее, повтор без изменений в 100x. Независимых бенчмарков не нашёл. [F claim / ?]

### 3.2 Web story
- Unistyles web: "first-class support for React Native Web"; также custom web (getWebProps из react-native-unistyles/web). Генерирует CSS в runtime (правило-за-правилом в stylesheet), классы + pseudo-classes; не static extraction. Темы: настройка CSSVars (default true) превращает строковые значения темы в CSS variables - переключение темы = смена класса на html; числа/функции CSS-vars не получают. [F: setup-guide, release notes 3.8.0]
- Bundlers: Metro - `withUnistylesConfig` (рекомендуется с 3.9.0); Rspack/Rsbuild/Re.Pack - experimental `UnistylesPlugin`; Vite/Next/webpack - только deprecated Babel plugin, "no replacement yet", удаляется в 4.0. [F] -> Для Electron+Vite это явный риск миграции.
- Известные web-проблемы: SSR hydration, Safari < 16.4, withUnistyles добавляет обёртку View и ломает SVG, Reanimated animated styles на web (исправлено 3.6.0). [F]
- RNW сам: 0.22.0 (2026-12-14) - первый релиз под React Foundation, репо react/react-native-web, переписан на TypeScript, ESM-only, React 19 обязателен, браузеры Chrome/Edge 96+, Safari 15.1+. Основной коммитер за 90 дней: zoontek (173 из ~190 коммитов). До этого RNW был "в maintenance mode" (ITNext). [F] https://github.com/react/react-native-web/releases/tag/0.22.0 ; [О] RNW жив, но тоже зависит почти от одного человека.
- Electron: renderer = web, поведение как обычный RNW-web. Нативных модулей не нужно. [О, не проверено запуском]
- Токены/типизация: темы как TS-объекты, `UnistylesThemes` через declaration merging -> полная типизация theme в StyleSheet.create(theme => ...); breakpoints, variants, adaptive themes (названия light/dark). [F, README/setup-guide] TS-токены используются напрямую, без генерации - это главное преимущество для token-first.

## 4. Uniwind (кратко)
- uniwind 1.14.1 (2026-12-14), MIT, мейнтейнеры npm - те же jpudysz и brentlok (репо uni-stack/uniwind); Tailwind >=4, RN >=0.81 (peer), Metro-интеграция; free версия работает в Expo Go; Pro - платная (seat-based), на C++-движке Unistyles, без Expo Go. [F] docs.uniwind.dev/pro-version (пересказ)
- [О] Токены живут в CSS (@theme), а не в TS -> для token-first на TS хуже; плюс общая зависимость от тех же людей (bus factor). Не рекомендую как основу.
- NativeWind 4.2.7 есть, но не исследовался.

## 5. Гибрид: StyleX на web + отдельный native-стайлинг, токены из общего источника
- Схема [предложение]: tokens.json (DTCG) или `tokens.ts` -> генератор (свой скрипт или Style Dictionary 5.8.1) выдаёт: (a) `tokens.stylex.ts` (defineVars/defineConsts) для web/Electron, (b) `theme.ts` (plain TS object) для native, подключаемый в Unistyles или в 30-строчный свой `useTheme` + RN StyleSheet. Общие компоненты - через слой примитивов (Box/Text/Stack/Pressable) с `.web.tsx` / `.native.tsx`.
- Плюсы: каждая сторона использует самое зрелое: StyleX для web (10.6k stars, Meta + Figma + Linear), native - голый RN (без чужого C++), либо Unistyles опционально. Лёгкая замена любой стороны (контракт = токены). Headless web (Base UI/Zag) работает естественно; на native свои примитивы.
- Минусы: два рендер-слоя для примитивов (~15-30 компонентов: Box, Text, Stack, Button, Input, Icon...), нужно дисциплинированно держать паритет; нет "одного стиля на оба платформа" для страниц; генератор - наш код.
- StyleX-ограничение: токены в `.stylex.ts` не могут импортировать произвольные значения -> генерация обязательна (это плюс для "единого владельца").

## 6. Ранжирование (многолетний проект, с поправкой на риск) [О]

| # | Вариант | Почему |
|---|---|---|
| 1 | Гибрид: токены-генерация + StyleX на web/Electron + RN StyleSheet/(Unistyles опц.) на native | Минимальный lock-in, нет ставки на один проект с bus factor 1 / затухающим темпом; цена - два слоя примитивов. |
| 2 | Unistyles 3 + RNW (+ headless web через `getWebProps`/className) | Лучший DX и самая активная разработка; но 1 maintainer (Margelo), breaking-минор каждые 1-2 мес, runtime-CSS на web, Vite без замены Babel-плагина, Expo Go нет. Приемлемо, если принять ритм апгрейдов и пинить версии. |
| 3 | RSD + StyleX | Идея лучшая (веб-стандарты, нет RNW), но на 2026-12: нет релиза 11 мес, ~4 коммита/90 дн, создатель ушёл, native-пробелы (grid, keyframes, calc, inline layout), типы Flow-first, "не смешивать с RN". Сейчас рано; пересмотреть при триггерах ниже. |
| - | Uniwind | Tailwind-модель, не TS-токены; те же люди. |

Что сделало бы выбор ошибкой:
- Гибрид: если команда не потянет два слоя примитивов/паритет; если появится требование "один и тот же код страницы на всех платформах без .web/.native".
- Unistyles: автор уходит/выгорает (Margelo -> NitroUI); RN 0.9x ломает ShadowTree-хуки; 4.0 уберёт Babel-плагин без замены для Vite (Electron-сборка); нужна поддержка Expo Go.
- RSD+StyleX: нет релизов/мейнтейнеров и приходится форкать; нужны grid/keyframes/calc/inline-текст на native; TS-монорепо упирается в Flow-типы и расхождение web/native d.ts; требования к статическим токенам.

Триггеры пересмотра RSD: релиз >=0.1 или 1.0 на npm; >=10 коммитов/90 дн от >=3 людей; публичное подтверждение Meta про мобильные приложения; закрытие #3 (keyframes), #418 (calc), layout.

## 7. План спайка (для субагента, scratch-dir, ~1-2 дня)

Общее: Node LTS, pnpm, scratch `~/scratch/styling-spike`; одна TS-библиотека `tokens` (color light/dark, space, radius, type scale, 1 non-string число), эталонный набор: Screen с Card, Button (hover/pressed/disabled), TextInput, Text с lineClamp, список 1000 элементов, переключение темы (system + manual), breakpoint compact/regular, одна анимация opacity/translate.
1. tokens: `tokens.ts` -> скрипт генерации `tokens.stylex.ts` и `theme.ts`. Критерий: изменение одного токена правит обе платформы без ручных правок.
2. Вариант A (Unistyles): Expo SDK 58 dev build (iOS sim + Android emu) + Vite web + Electron (electron-vite) с RNW 0.22. Критерии: Vite работает с Babel-плагином (в 3.9); Metro-интеграция на native; theme switch на native/web/Electron <100 ms без фризов; typed theme; типы проходят `pnpm exec tsc --noEmit` (TypeScript установлен в проекте спайка).
3. Вариант B (RSD+StyleX): Expo app по образцу apps/expo-app из репо RSD + Vite web (+ Electron). Те же экраны. Критерии: что из набора не рендерится идентично (lineClamp, hover, breakpoint, анимация, inline-текст со ссылкой, gap/position); записать список обходов; TS типы без патчей; defineVars с dark/theme переключением на native.
4. Вариант C (гибрид): web = Vite+StyleX unplugin (+Electron), native = RN StyleSheet + theme.ts, примитивы .web/.native. Критерии: сколько строк на примитив-слой; паритет визуально (скриншоты).
5. Headless: в вебе Base UI (Select, Dialog) и Zag/Ark (Menu) со стилями из токенов (A через className/getWebProps, B/C через stylex.props). Критерий: состояние data-*/aria стилизуется без хаков; на native - заглушки.
6. Измерить (одинаково для A/B/C): холодный старт и TTI на среднем Android (release), время смены темы, FPS списка 1000 строк, размер JS bundle и CSS (web), время сборки/HMR. Фиксировать числа в таблицу.
7. Апгрейд-проба: поднять RN/Expo на одну версию (58 -> следующий canary/59) и посмотреть, что ломается у A и B; записать время починки.
8. Отчёт: матрица критериев (паритет, DX, типы, число обходов, ломкость апгрейда), рекомендация; не коммитить в проект, scratch only.

## Источники
- https://github.com/react/react-strict-dom (commits, issues, discussions/270 через gh API)
- https://react.github.io/react-strict-dom/api/css/ , /api/html/
- https://github.com/react/react-strict-dom/tree/main/apps/expo-app
- https://github.com/facebook/stylex , https://engineering.fb.com/2025/11/11/web/stylex-a-styling-library-for-css-at-scale/ , https://infoq.com/news/2026/09/meta-astryx-design-system
- https://github.com/jpudysz/react-native-unistyles (releases 3.4-3.9), https://www.unistyl.es/v3/start/getting-started
- https://github.com/react/react-native-web/releases/tag/0.22.0
- https://reactnative.dev/blog/2026/06/11/react-native-0.86 , https://reactnative.dev/blog/2025/01/21/version-0.77 , https://expo.dev/changelog/sdk-57
- https://docs.uniwind.dev/pro-version
- npm registry (react-strict-dom, @stylexjs/stylex, react-native-unistyles, react-native-web, uniwind, expo)
