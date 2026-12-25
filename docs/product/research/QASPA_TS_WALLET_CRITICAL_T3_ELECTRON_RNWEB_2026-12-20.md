# Critical view: T3 Code, Electron and RN-web evidence

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Критический разбор: "логика общая, UI по платформам" и "Electron = web" (2026-12-19)

Метки: **[Факт]** (источник/команда указаны), **[Мнение]** моё, **[Не проверено]**.
Предыдущие отчёты: t3.md, cross-platform.md (тот же каталог). Здесь только то, что их проверяет или дополняет.

## 0. Короткий вывод (честно)

1. Тезис "так делают Uniswap/Ledger/Bitwarden/MetaMask/T3, значит так правильно" **подтверждается только частично**. Для каждого есть собственная историческая причина, и ни у одного нет эксперимента "мы пробовали единый UI и он проиграл". Я не нашёл ни одного публичного постмортема "отказались от RN-web из-за X" ни у T3, ни у Ledger, ни у Bitwarden, ни у MetaMask.
2. **T3 Code - слабый прецедент для нас**: молодой (создан 2026-02-08), экстремально быстрый, AI-assisted, не работает с деньгами, мобильный UI сознательно строится вокруг UIKit/iOS 26 glass. Их дубли - в основном следствие порядка появления (web первым, mobile пристроили через 20 дней) и ставки на "нативный вид", а не доказательство, что общий UI невозможен.
3. **Лучший реальный контрпример - Bluesky social-app**: один репозиторий, один UI на iOS/Android/web через RN-web + Expo, платформенно-раздельных файлов всего ~5% строк. Сильное доказательство, что общий UI mobile+web работает в продакшне. Оговорка: это соцсеть, а не кошелёк, и desktop у них нет (веб в браузере).
4. **Electron для кошелька - рабочий, но не бесплатный**: безопасность держится на дисциплине конфигурации (у Ledger и Bitwarden она есть, у Exodus/Symbol/MyCrypto были RCE). Tauri 2 для Rust-ядра выглядит технически привлекательнее (ядро нативно в процессе приложения, мандатная подпись апдейтов), но **реальных крупных кошельков на Tauri я не нашёл**, а системные WebView на Linux/старом macOS - реальный риск.
5. Рекомендация (мнение): **не выбирать "UI по платформам" по умолчанию**. Стартовать с одного общего UI mobile+web (Expo + RN-web, строго по паттернам Bluesky), ядро Rust отдельно, desktop = оболочка вокруг web. Решение Electron vs Tauri принять после двух коротких спайков (раздел 6). Платформенные "швы" (secure storage, biometrics, signing, диалоги) - через интерфейсы, как у T3 (это у них действительно хорошо).

---

## 1. Почему T3 Code дублирует UI

### 1.1 Факты о репозитории
- Создан **2026-02-08**, 105 212 звезды, 5 451 открытых issues на 2026-12-19 (`gh api repos/pingdotgg/t3code`). Т.е. ~10 месяцев жизни.
- Коммитов ~21 350 за 10 месяцев (`gh api .../commits?per_page=1`, last page = 21350) - ~70 коммитов в день. Топ-контрибьюторы: juliusmarminge 7 210, t3dotgg 1 505, only21mil 1 267, saphid 1 205, ... (100+ контрибьюторов в первой странице API).
- AI-assisted разработка видна: AGENTS.md пишется для агентов, PR-тексты с `<!-- CURSOR_SUMMARY -->` (PR #123), заголовки `[codex]` (PR #2945). [Факт]
- Деньги и секреты пользователя: нет кошелька/подписи; хранение токенов подключений (secure store) - да, но финансовых операций нет.

### 1.2 Хронология (gh search prs, 2026)
- 02-08 репозиторий. Первый UI - web+desktop (Electron грузит web).
- **02-28 PR #123 "Add Expo mobile client and wire up dev:mobile workflow"** (juliusmarminge): новое `apps/mobile` на Expo + Uniwind, "connects directly to the T3 backend over WebSocket". Т.е. мобильный клиент появился **через 20 дней** после старта как тонкий клиент к серверу, не как общий UI. [Факт]
- Далее mobile растёт в отдельный продукт: сейчас 546 tsx / 126k строк против web 786 tsx / 269k строк (мои `find|wc` по клону).
- `apps/mobile-nitro` - **не "второй клиент по замыслу", а пробный порт**: README первой строкой "T3 Code on Nitro UI (trial)... A trial port of the mobile client to Nitro UI 0.6.1, Margelo's Hermes renderer with UIKit/AndroidX hosts. React Native is not involved. The app reuses @t3tools/client-runtime unchanged." [Факт, apps/mobile-nitro/README.md]. Т.е. эксперимент по замене RN вообще; он показывает, что общий слой логики (client-runtime) реально позволил поставить альтернативный UI-рантайм без переписывания клиентской логики - сильный аргумент за headless-ядро, но не за дубли UI.

### 1.3 Документированные причины (то, что есть в репо)
- docs/internals/11_mobile-layout.md: пятислойная модель, на iOS 26 колонки - `UISplitViewController`, на Android/iPad 18-25 то же рисует JS; "Platform splits live in layers 1, 2 and 4, as .ios and .android files". docs/12_mobile-navigation.md: форки `react-native-screens`, UIKit-ограничения. [Факт]
- В AGENTS.md: "Web (React/Vite UI), desktop wraps it; mobile is React Native". Про выбор "не шарить UI" - **ни слова**. Поиск по docs/AGENTS/README на "native feel/truly native/react-native-web" ничего не дал. [Факт: grep]
- Theo (t3.gg) публично: нашёл только общий тезис про Expo ("ecosystem of tools on top of react native enabling us to not worry about the native part"), и пересказ (AI-summary, вторичный) "Expo vs no mobile app". **Первичного заявления, почему web и mobile UI раздельны, не нашёл.** [Факт: поиск; не проверено по видео]. Issues по "react-native-web" в t3code - только баги markdown на mobile, не обсуждение архитектуры.

### 1.4 Вердикт: сознательная архитектура или накопленный долг?
[Мнение] Смесь, с перевесом "следствие истории + выбор нативного вида":
- Сознательное: логика шарится намеренно (client-runtime, контракты, DI платформенных сервисов, lint/dependency-graph тесты). Mobile UI намеренно "максимально нативный" (UIKit glass, native stack, native sheet/menu). Такой UI **нельзя** собрать из DOM-подобного слоя - их ставка несовместима с RN-web по определению.
- Историческое/случайное: web появился первым как Tailwind/shadcn-подобный (base-ui); mobile пристроили как отдельный клиент; 45 одноимённых компонентов (RelativeTime, ProjectFavicon x3, карточки запросов и т.п.) выглядят как копирование, а не как необходимость. Два набора токенов (index.css vs global.css) - прямое следствие отсутствия общего пакета токенов, дешёвое улучшение, которое они не сделали (при 70 коммитах/день стоимость дублирования для них мала: агенты копируют быстро). Это ключевой скрытый фактор: **при AI-ускоренной разработке цена дублирования для T3 ниже, чем для маленькой команды без такого потока.** [Мнение, косвенно подтверждается AGENTS.md и стилем PR]

### 1.5 Сколько mobile UI T3 можно было бы шарить (оценка)
Метод (грубый, `grep` по apps/mobile/src, 546 не-тестовых tsx):
- 234 файла (43%) импортируют нативные/платформенные пакеты (`@expo/ui`, react-native-screens, reanimated, gesture-handler, keyboard-controller, flash-list, @react-navigation, enriched-markdown, nitro, expo-audio/camera, blur/haptics/symbols).
- 74 файла `.ios.tsx`/`.android.tsx`; 462 вхождения `Platform.OS`.
- 218 файлов (40%) без сторонних нативных зависимостей (чистые View/Text/Pressable + логика).
- Оценка [Мнение]: при **strict-DOM/RN-web** подходе без смены дизайна мобильного приложения реально делимо с web **~25-40% mobile-кода** (те самые 218 "простых" файлов минус то, что завязано на мобильные паттерны: sheet/stack, жесты). При **смене дизайна под общий UI** (отказ от UIKit glass) - до 60-70%. Но web у T3 (269k строк, shadcn/Tailwind, десктоп-плотный UI, панели, диффы) и mobile (колонки, шиты, inspector) - **разные продукты по информационной плотности**: именно поэтому у них низкий естественный overlap. Для кошелька (простые формы, списки, подписи) overlap выше. [Мнение]
- Вывод: T3 не показывает, что "нельзя", а показывает, что "им не нужно, у них другие приоритеты".

---

## 2. Electron "как web": что на самом деле

### 2.1 Что общего, что нет
Общее [Факт/мнение]: renderer = Chromium с тем же React-кодом. T3: `window.loadURL(applicationUrl)` - десктоп это оболочка (apps/desktop: main.ts, preload.ts, ipc/, updates/ electron-updater, ssh/, speech/).
НЕ общее (то, что приходится писать): main process, preload, IPC-контракты, окна/меню/трей, deep links (macOS `open-url` vs Windows/Linux argv + `second-instance`), автообновление/подпись/нотаризация, хранение секретов (`safeStorage`), custom-схема `app://` вместо `file://` (иначе относительные пути/history API ломаются; см. cross-platform.md 2.1). Объём [Мнение]: тонкая оболочка ~1.5-3k строк + CI подписи, но не ноль.

### 2.2 Модель безопасности Electron (из официальной документации, 2026-12-19)
Цитаты [electronjs.org/docs/latest/tutorial/security](https://www.electronjs.org/docs/latest/tutorial/security):
- "Under no circumstances should you load and execute remote code with Node.js integration enabled."
- "You should enable the sandbox in all renderers." (отключение contextIsolation отключает и sandbox)
- "You should be validating the `sender` of **all** IPC messages by default."
- CSP "recommend that they be enabled by any website you load inside Electron."
Fuses ([tutorial/fuses](https://www.electronjs.org/docs/latest/tutorial/fuses)): `EnableEmbeddedAsarIntegrityValidation` (default **Disabled**, только macOS/Windows), `OnlyLoadAppFromAsar` (default Disabled), `RunAsNode` (default **Enabled**), `EnableNodeCliInspectArguments` (Enabled), `EnableNodeOptionsEnvironmentVariable` (Enabled). Следствие: **безопасные настройки не включены по умолчанию** - их надо включать явно и проверять в CI. [Мнение]: для кошелька это обязательный чек-лист.
Реальные конфиги [Факт, gh code search]:
- Ledger Live Desktop `apps/ledger-live-desktop/src/main/window-lifecycle.ts`: `nodeIntegration: false, contextIsolation: true, sandbox: true`; комментарий "Change these three together: nodeIntegration alone also toggles the default sandbox, which strips Node from the preload" (LIVE-32057). Для `<webview>` (Live Apps) принудительно сбрасывает `nodeIntegration*` и включает `contextIsolation` (`webviewHandlers.helpers.ts`).
- Bitwarden desktop `apps/desktop/src/main/window.main.ts`: `nodeIntegration: false`, `contextIsolation: true`, preload.
- Ledger `libs/coin-modules/coin-zcash/src/network/ipc/main-host.ts`: Rust `.node` addon вынесен в **Electron UtilityProcess**: "Isolates the .node addon from renderer and main, so a Rust panic can't take either down" и "Unblocks turning nodeIntegration off". **Очень релевантно:** паттерн "Rust napi в utility process" - рабочий путь для Rust-ядра в Electron.
Инциденты по Electron-кошелькам [Факт, поиск, проверять по NVD]:
- Exodus CVE-2018-1000006: RCE через protocol handler на Windows, CVSS 8.8 ([advisories.gitlab.com](https://advisories.gitlab.com/npm/electron/CVE-2018-1000006/)).
- Symbol desktop wallet: RCE из-за включённого Node.js в окне + загрузка удалённых сайтов в "News" ([CertiK](https://www.certik.com/resources/blog/vulnerability-electron-based-application-malicious-code-execution)).
- MyCrypto: nodeIntegration=true найден аудитом (там же).
- Mist: Cure53 отчёт, критичные RCE, часть из-за устаревшего Chromium ([cure53.de](https://cure53.de/pentest-report_mist.pdf)).
- Спор по "runAsNode" CVE: Electron считает их завышенными, "requires an attacker to already have access" ([electronjs.org/blog/statement-run-as-node-cves](https://electronjs.org/blog/statement-run-as-node-cves)), но рекомендует отключать fuses.
Паттерн всех инцидентов [Мнение]: **не дыра Chromium, а конфигурация + загрузка удалённого/недоверенного контента + XSS, который через Node превращается в RCE.** Для кошелька защита: никакого удалённого кода в окне подписи, статическая загрузка бандла из подписанного asar, строгий CSP, sandbox, валидация sender, fuses.

### 2.3 Обновления, размер, память
- Electron autoupdate (electron-updater/Squirrel) подпись зависит от ОС-подписи (Authenticode/Developer ID); проверка подписи апдейта на Linux слабая/отсутствует по умолчанию (AppImage). [Не проверено в этом отчёте, из общих знаний]
- Tauri updater: "needs a signature to verify that the update is from a trusted source. This cannot be disabled." Потеря приватного ключа = нельзя обновлять существующие установки ([v2.tauri.app/plugin/updater](https://v2.tauri.app/plugin/updater/)). [Факт] Это плюс по дизайну (подпись мандатна и независима от ОС), и риск операционный (ключ).
- Размер/память: Electron тянет свой Chromium (десятки-сотни МБ на установку, десятки МБ RAM на процесс-renderer); Tauri использует системный WebView, дистрибутив в разы меньше. [Известно, но числа в этом прогоне не измерены - **нужен спайк**, не публиковать цифры без замера.]
- Chromium патчится вместе с обновлением Electron (45.x на 2026-12-19, cross-platform.md): нужен процесс регулярных апдейтов (Chromium CVE). У Tauri обновления WebView - дело ОС: WebView2 самообновляется, WKWebView идёт с ОС ("unsupported macOS versions do not receive WebKit updates"), WebKitGTK зависит от дистрибутива ([webview-versions](https://v2.tauri.app/reference/webview-versions/)). Это не "хуже", а **переносит контроль на пользователя/ОС** - для кошелька надо решить, какую матрицу WebView поддерживаем и блокируем ли запуск на старом WebKitGTK.

### 2.4 OS-интеграция
Таблица [Мнение/общие знания; детали проверять спайком]:
- Keychain/секреты: Electron `safeStorage` (Keychain/DPAPI/libsecret) + Rust crates (Bitwarden: `desktop_native` biometric/secure_memory через napi - [Факт, cross-platform.md]); Tauri - Rust crates `keyring`/stronghold-подобные, нативно.
- Biometrics: Electron `systemPreferences.promptTouchID` только macOS; Windows Hello/Linux - через нативные аддоны (у Bitwarden в Rust). Tauri - нативные Rust-плагины (аналогично писать самим).
- Deep links/tray/notifications: оба умеют; у Tauri есть официальные плагины, у Electron - встроено.
- Итог [Мнение]: ни там, ни там биометрия не "из коробки" кросс-платформенно; разница в том, где живёт код (Node-аддон vs Rust-плагин).

### 2.5 Доля общего кода
- T3: desktop - оболочка, UI у desktop ~0. [Факт]
- Ledger/Bitwarden: desktop Electron грузит тот же renderer-код (у Ledger отдельный от mobile React DOM UI; у Bitwarden - Angular общий с web). [Факт cross-platform.md]
- Для нашей схемы (Expo web + Electron): UI-код desktop = 100% web-бандла; оболочка отдельно. Общее с mobile = то, что общее у RN-web и RN (см. раздел 3).

### 2.6 Альтернативы desktop
- **Tauri 2** (113 852 звезды, stable 2.x, cross-platform.md). Плюсы: ядро на Rust - тот же язык, что и подписывающее ядро; границы доверия документированы ("Any code executed in the WebView has only access to exposed system resources via the well-defined IPC layer", [v2.tauri.app/security](https://v2.tauri.app/security/)); capabilities/scopes; **Isolation pattern** - iframe-прослойка, шифрует IPC runtime-ключом и позволяет валидировать вызовы ([isolation](https://v2.tauri.app/concept/inter-process-communication/isolation/)), "designed mainly with development threats in mind" (т.е. от supply-chain зависимостей фронта, а не от скомпрометированного устройства). Минусы: **три разных движка** (WebView2/WKWebView/WebKitGTK); известные баги wry/Tauri (напр. issue 9934: краш macOS при reload во время async-команды) - [Факт, поиск]; нет публичных аудитов на странице security ("doesn't mention any security audits" - по моему чтению страницы; **не проверено** по отдельной странице Ecosystem Security).
- Реальные кошельки на Tauri: **нашёл только мелкие/неизвестные**: Zera Wallet v3 (Tauri 2 + React, Rust keystore "seed never touches JavaScript", блог автора), Vanta Desktop (Tauri 2.x, sidecar-ноды) - оба не крупные [блоги daxblogv2.pages.dev]. `gh search repos "tauri wallet"`: максимум 4 звезды (ZCrypt и т.п.). **Крупных production-кошельков на Tauri не нашёл**; из памяти (не проверено): Tauri используют не-кошельковые приложения. Kaspa-кошельки: `aspectron/kaspa-ng` (104 звезды) - Rust egui, не Tauri/Electron; `[Не проверено]` Kaspium/KasWare. Значит, **эмпирической базы "Tauri в кошельке с реальным капиталом" нет** - это главный риск выбора Tauri, а не техника.
- **PWA / installable web**: нулевая оболочка, но нет доступа к ОС-хранилищу секретов/биометрии на desktop на уровне Electron; WebAuthn/passkeys работают в браузере. Для кошелька desktop как PWA возможен как "уровень 0", не как продукт для новичков. [Мнение]
- **Electrobun** 2.0.8 (Bun + системный WebView; cross-platform.md) и **Wails** (Go + WebView): моложе/меньше экосистема; для кошелька с Rust-ядром не дают преимуществ против Tauri. [Мнение, не проверено глубже]
- Capacitor desktop: community, не рассматривать. [cross-platform.md]

### 2.7 Tauri vs Electron+napi для Rust-ядра (мнение)
- Tauri: ядро линкуется в процесс приложения без FFI-моста, типы Rust<->TS через специ (tauri-specta и т.п. - [не проверено]), меньше поверхность (нет Node). 
- Electron+napi/UtilityProcess: Ledger и Bitwarden делают именно это в проде - **зрелость и найм выше**. Ядро в том же `.node` можно переиспользовать для Node-тестов/CLI.
- Если ядро и так собирается в WASM для web, то desktop может использовать ТОТ ЖЕ WASM в renderer, и "нативный Rust на desktop" не обязателен. Но constant-time/изоляция памяти в WASM слабее (cross-platform.md 2.8).

---

## 3. RN-web: когда окупается и когда нет

### 3.1 Реальные данные
- **Bluesky social-app** (shallow clone 2026-12-19, expo 58, RN 0.88.1, react-native-web ^0.21.4; репо создан 2022-06-07, 18 456 звезды):
  - `src/` 2 037 ts/tsx файлов (без тестов), 1 372 tsx, ~300k строк.
  - Платформенно-раздельные файлы: `.web.*` 106 файлов / 12 848 строк; `.native/.ios/.android` 29 файлов / 2 801 строк. Итого ~**5.2% строк** лежат в платформенных файлах (+ inline-ветвления: `isWeb|isNative|Platform.OS` встречается 93 раза в .ts/.tsx в src). [Факт, моя команда `find|xargs cat|wc`]
  - Структура: `App.tsx`/`App.web.tsx`, `src/alf` - общий дизайн-фреймворк (атомы, токены, темы, `web()/native()/platform()` helpers для стилей), `src/components` - платформо-агностичные примитивы (Button, Dialog, Menu...). AGENTS.md: Dialog = "Bottom sheet on native, modal on web", Menu = "Dropdown on web, bottom sheet dialog on native"; платформенные файлы по правилу "Component.web.tsx / .native.tsx" либо `index.web.tsx/index.native.tsx` в папке.
  - Нативные модули: `modules/` (Swift/Kotlin, ~11: bottom-sheet, gif-view, image-compressor, scroll-forwarder и др.). Веб - просто RN-web bundle, отдаваемый маленьким Go-сервисом (`bskyweb`). Desktop-приложения нет. [Факт]
  - Web-специфика: composer text input на web - TipTap (`TextInput.web.tsx`), на native - mattermost paste-input. [DeepWiki, вторично] Т.е. **богатый ввод - первое, что приходится расщеплять.**
- **Expensify New Expensify** (`Expensify/App`, 5 146 звезды): RN 0.88.1 + react-native-web 0.21.4, rspack, `Mobile-Expensify` подмодуль; единая кодовая база iOS/Android/web; desktop по mirror-документации - Electron-оболочка (`npm run desktop`) [**не проверено первоисточником**: в корне репо сейчас нет каталога desktop, архитектуру desktop проверять не стал]. 
- **Uniswap** (cross-platform.md): web = Vite + react-router + react-native-web **0.19.13** (отстаёт от 0.22), mobile = RN/Expo + React Navigation; `packages/ui` общий; навигация не общая. Uniswap держит RNW годами; **не нашёл** свидетельств отказа.
- **Twitter** (2017-2018, RN-web создан там) и Uber - "используют RNW" по вторичным статьям; детали не проверены.
- Известные боли [Факт из вторичных источников + мнение]: Curai: "doesn't support every React Native primitive", StyleSheets влияют на web-производительность сильнее ([Curai](https://medium.com/curai-tech/53202945b0b3)); a11y требует явных props, иначе доступность страдает ([level up](https://levelup.gitconnected.com/what-i-learned-rebuilding-my-portfolio-with-react-native-web-d26514246b01)). Бoльшего (постмортемов Twitter/Expensify/Discord по RNW) **не нашёл** - поиск вернул мало. Не утверждаю, что проблем нет: они в issue-трекерах, но систематического сбора я не делал.

### 3.2 Где RN-web окупается
- Простые формы, списки, карточки, переключатели, модалки - кошелёк целиком попадает сюда. Оценка [Мнение]: 85-95% экранов кошелька (баланс, отправка, получение, история, настройки, онбординг, backup) - "простой" контент.
- Один дизайн-токен-слой и один набор состояний (loading/empty/error) - меньше багов консистентности (в кошельке критично: одна и та же confirm-экранная семантика подписи на всех платформах).
- Тесты: один набор компонентных тестов + Playwright/Maestro.

### 3.3 Где проваливается
- Богатый текст/редакторы/таблицы/диффы (T3-тип UI), data-grid, drag-n-drop, hover/context menu, keyboard-first desktop UX.
- Строго нативный вид (iOS 26 glass, UIKit-sheets) - противоречит DOM-подобному слою.
- Доступность в нетривиальных виджетах; IME/ввод; скролл-виртуализация на web (FlatList на web тяжелее нативного списка). [Мнение, не измерял]
- Размер бандла Metro-web против Vite (cross-platform.md). Для кошелька вторично (SEO не нужен).
- Зависимость от одного-двух мейнтейнеров RNW (necolas) и версионного отставания: Uniswap web на 0.19.x, Bluesky на 0.21.4, актуальный 0.22.0 (2026-12-14). [Факт]
- react-strict-dom всё ещё 0.0.x - не фундамент (cross-platform.md).

### 3.4 Что делать (мнение)
Брать подход Bluesky: общий агностичный слой компонентов (`Button/Dialog/Menu/TextField` с одним контрактом, разные реализации внутри), `web()/native()` стилевые helpers и платформенные файлы **только на листьях**, общий токен-слой, правило "в фиче никаких Platform.OS". Это именно "платформенный разброс в слое примитивов", как у T3 (layer 4), но без дублирования экранов.

---

## 4. Почему Uniswap/Ledger/Bitwarden/MetaMask выбрали свои схемы (критично)
(основа - cross-platform.md; здесь только пересмотр причин)
- **MetaMask**: extension (React DOM, 2016+) и mobile (RN, позже, отдельная команда/репо) возникли независимо; общий код - controllers (`MetaMask/core`) - вынос логики произошёл **потом** из-за боли дублирования, не изначально. Причина раздельного UI - история, а не оптимум. [Мнение; историю MM не перепроверял]
- **Ledger Live**: desktop (Electron, 2018) раньше mobile (RN); `libs/ui` содержит отдельные react/native/web подпапки - попытка общего UI-кита. [Факт: `gh api libs/ui` показал список общих пакетов; детали структуры не проверял глубоко]
- **Bitwarden**: Angular (web/desktop/browser), mobile - отдельный нативный (MAUI/Xamarin → отдельный репо). Причина - наследие Angular и отдельная mobile-команда. [Не проверено]
- **Uniswap**: самый близкий к "общему UI" (RNW web + RN mobile + `packages/ui`); навигация раздельна. Это **частичный** share, а не "по платформам".
Общая закономерность [Мнение]: раздельный UI = результат порядка появления платформ и разных команд; общая логика = результат боли дублирования; никто не доказал, что раздельный UI лучше по качеству.

---

## 5. Варианты и рекомендация

Оценки: Увер./Надёжн./Сложн. по 10; объём - порядок на первую рабочую версию UI-слоя (без ядра), строки.

**Вариант 1 (рекомендую): единый UI mobile+web (Expo + RN-web, паттерны Bluesky) + Rust-ядро + desktop = оболочка.** 🎯 7   🛡️ 7   🧠 6   ~12-20k строк UI + 2-3k оболочка
- Один набор экранов, токенов, a11y-правил, i18n. Платформенные листья (secure storage, biometrics, QR scan, диалоги).
- Desktop: сначала **Electron** (зрелость, Ledger/Bitwarden-паттерн UtilityProcess+napi) или **Tauri** по результатам спайков.
- Риск: RNW-ограничения, свой desktop-слой.

**Вариант 2: логика общая, UI раздельный (T3/Ledger-стиль): Expo mobile + Vite web + Electron.** 🎯 8   🛡️ 8   🧠 7   ~25-40k строк UI
- Максимальное "нативное" качество на каждой платформе, но 2 UI-кода x 2 набора багов; для кошелька - две реализации confirm-экранов (риск расхождения в безопасности).
- Оправдан, если web-версия - плотный desktop-интерфейс, а mobile - нативный.

**Вариант 3: web-only PWA + Capacitor/Tauri mobile.** 🎯 5   🛡️ 5   🧠 4   ~8-12k строк
- Минимум кода; хуже нативная интеграция (biometrics/secure enclave/push), слабее UX на mobile. Для MVP-демо, не для кошелька с реальными ключами.

Моя рекомендация [Мнение]: **Вариант 1, но закрепить "швы" как у T3** (интерфейсы платформенных сервисов, `client-runtime`-подобный пакет, lint-границы, dependency-graph тест), и оставить дверь в Вариант 2: так как UI-слой отделён от ядра, замена UI на раздельный на одной платформе возможна без переписывания ядра (T3 `mobile-nitro` это доказал на практике: замена всего UI-рантайма при неизменном `client-runtime`).

### Риски (по убыванию)
1. Rust-ядро в mobile: `uniffi-bindgen-react-native` 0.31.0-8 (pre-1.0, один мейнтейнер, 582 звезды) - в цепочке подписи. Страховка: узкий байтовый API ядра, возможность заменить на Nitro-обёртку. [cross-platform.md]
2. Подпись/ключи в WASM на web: нет constant-time/изоляции; решение - Worker + минимальная поверхность, ключ не хранится в JS-куче дольше операции. [Мнение]
3. Electron: конфигурация (fuses, sandbox, IPC sender, CSP, никакого удалённого кода); регулярные апдейты Chromium. История Exodus/Symbol/MyCrypto/Mist.
4. Tauri: нет крупных кошельков-прецедентов; 3 движка WebView; нет найденного публичного аудита; потеря ключа апдейтера = нельзя обновлять.
5. RNW: отставание версий, a11y/вводы, нужен `.web` для богатых виджетов; bus factor.
6. Экспо/RN churn (Expo 58, RN 0.89.1): частые мажорные обновления, патчи (у MetaMask - патчи RN).
7. Bundle: Metro-web тяжёлый; для кошелька допустимо, измерить.
8. Организационный: без дисциплины "никаких Platform.OS в фичах" единый UI превращается в "ромб" расширений (cross-platform.md 2.7).
9. Мой отчёт: часть утверждений (Electron/Tauri размер/память, RN-web производительность, Expensify desktop, Uniswap/Tamagui) **не проверены измерением** - помечено выше.

## 6. Спайки, которые закроют неизвестное (по 1-3 дня каждый)
1. **Bluesky-like slice (2 дня)**: Expo + RN-web, экран "Send" + QR + ввод суммы + dialog подтверждения; проверить a11y (axe), IME, текстовый ввод на web, размер бандла Metro-web vs Vite, скролл длинной истории (FlatList web).
2. **Rust core x3 (3 дня)**: один крейт (заглушка ML-DSA подпись) -> wasm-bindgen (web Worker), UniFFI/uniffi-bindgen-react-native (iOS+Android), napi-rs в Electron UtilityProcess; замерить время подписи, размеры, DX сборки; проверить замену биндинга без правки ядра.
3. **Electron vs Tauri shell (2 дня)**: один и тот же web-бандл; Keychain + biometrics (macOS/Windows), deep link, автообновление с подписью, fuses/CSP/IPC-валидация; **Tauri на Ubuntu LTS (WebKitGTK), старом macOS и Windows 10** - рендер/WASM/WebAuthn; замерить install size/RAM/start time.
4. **Dependency-graph + platform-seam (1 день)**: интерфейсы платформенных сервисов (как T3 `client-runtime/platform`), lint-правило против `Platform.OS` в features.
5. **Threat-model review** (критик, high): Electron vs Tauri для сценария "XSS в UI -> попытка подписать" и "supply-chain npm" (Tauri Isolation pattern vs Electron preload).

## 7. Источники
- t3code: https://github.com/pingdotgg/t3code (создан 2026-02-08; PR #123; apps/mobile-nitro/README.md; docs/internals/11-13)
- Bluesky: https://github.com/bluesky-social/social-app (AGENTS.md, src/alf, bskyweb)
- Expensify: https://github.com/Expensify/App
- Electron security: https://www.electronjs.org/docs/latest/tutorial/security ; fuses: https://www.electronjs.org/docs/latest/tutorial/fuses
- Tauri: https://v2.tauri.app/security/ ; https://v2.tauri.app/reference/webview-versions/ ; https://v2.tauri.app/plugin/updater/ ; https://v2.tauri.app/concept/inter-process-communication/isolation/
- Ledger Live: https://github.com/LedgerHQ/ledger-live (window-lifecycle.ts, coin-zcash main-host.ts); Bitwarden: https://github.com/bitwarden/clients (window.main.ts)
- Инциденты: CertiK https://www.certik.com/resources/blog/vulnerability-electron-based-application-malicious-code-execution ; Exodus CVE https://advisories.gitlab.com/npm/electron/CVE-2018-1000006/ ; Mist https://cure53.de/pentest-report_mist.pdf
- RNW: https://medium.com/curai-tech/53202945b0b3
