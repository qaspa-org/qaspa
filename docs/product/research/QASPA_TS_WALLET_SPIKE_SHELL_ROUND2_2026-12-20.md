# Spike round 2: iOS and Android runs, strict CSP, app:// verdict, TypeScript 7

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; not independently re-verified. See Not verified notes inside.

---

# Spike shell, раунд 2 (2026-12-20)

Каталог: scratchpad/spike-shell (симлинк на /Volumes/Transcend/qaspa-spike-r2/spike-shell). Тяжёлое (Android SDK, Gradle, DerivedData dd2, module cache) лежит на Transcend (запись там ~4.5 MB/s, всё очень медленно). Основной диск до освобождения был 100% занят (ENOSPC), после ~6 GB свободно.

## (1) iOS
Причина (проверено):
- Expo SDK 58 документирует минимум Xcode 26.4+: https://docs.expo.dev/versions/v58.0.0/ ("| 58.0.0 | 7+ | 37 | 36 | 16.4+ | 26.4+ |"). Установлен Xcode 26.3.
- Xcode 26.4+ требует macOS 26.2 (https://xcodereleases.com/data.json), на машине macOS 15.6.1, т.е. Xcode 26.3 потолок. Обновить Xcode без обновления macOS нельзя.
- Ошибка `JavaScriptObject.swift:946 sending 'slot' risks causing data races` известна: https://github.com/equinor/design-system/issues/5849 и PR-ы с patch-package (byeolmyeong/app#150, Paxdolmes/Paxen#59). Официального фикса нет: expo-modules-jsi 58.0.24 (последний 58.x) и 59.0.3 содержат тот же код. Сам Expo в комментарии к `UncheckedSendable.swift` пишет, что Swift 6.2 по-прежнему ругается на `nonisolated(unsafe) let` в таких замыканиях.
Фикс (2 строки): `let slot = ...; let slotBox = UncheckedSendable(slot)` и `Slot(slotBox.value)` в замыкании. Патч: `docs/product/research/fixtures/ts_wallet_spike_shell_jsi_slot.patch` (пути относительно корня пакета; в pnpm: `pnpm patch expo-modules-jsi`).
Не помогло/не нужно: SWIFT_VERSION=5 (round 1), смена патч-версий (58.0.24 уже последняя).
Сборка:
- `expo run:ios` дважды упал не из-за патча: (a) `tar extraction failed` в replace-rncore-version.js (диск был полон), (b) `failed to emit precompiled module ... ModuleCache.noindex ... _DarwinFoundation1 not found` (повреждённый/гонка общего module cache после ENOSPC; я удалил только ModuleCache.noindex, это регенерируемый кэш). Повтор тоже упал на модульном кэше, поэтому собираю напрямую `xcodebuild ... -derivedDataPath Transcend/dd2 CLANG_MODULE_CACHE_PATH=Transcend/mc`.
- Итог: прямой `xcodebuild` (Release, simulator, Xcode 26.3, с патчем jsi) собрался: `** BUILD SUCCEEDED **`. `simctl install` + `launch` (bundle org.spike.shell), экран /send отрисован: поля Recipient/Amount, Asset (нативный Select.native), кнопка Send, нижний tab bar. Скриншот: spike-shell/shots/ios-send.png.
- Что точно починило: ТОЛЬКО патч JavaScriptObject.swift (UncheckedSendable). Сборка на Xcode 26.3 при этом остаётся вне документированной поддержки SDK 58 (26.4+), для Public/CI нужен Xcode 26.4+ на macOS 26.2+ либо патч через pnpm patch.
- Находка в моём UI (не в Expo): заголовок "Send" перекрывается статус-баром (нет safe-area в Shell). Для реального приложения нужен SafeAreaProvider/insets.
- Время: холодная Release-сборка всех pods ~65 мин (диск Transcend 4.5 MB/s и параллельная нагрузка), заметно меньше на нормальном SSD. Release собирает ещё и x86_64.
- Ловушка (CI/локально): при заполненном диске tar-распаковка React Native prebuilt и module cache портятся ("module file _DarwinFoundation1-*.pcm not found"); лечение: очистить ModuleCache.noindex и/или собирать с `CLANG_MODULE_CACHE_PATH`.

## (2) Android
- Диск: основной ~6 GB свободно (стало 100% занят), поэтому SDK, GRADLE_USER_HOME, ANDROID_USER_HOME, AVD, TMPDIR на Transcend (75 GB свободно).
- Ваши cmdline-tools в ~/Library/Android/sdk (симлинк на Transcend) старые: sdkmanager падает на JDK 21 (`NoClassDefFoundError ... JAXB Pcdata`). Скачал актуальные commandlinetools-mac-15641748 с dl.google.com (152 MB), поставил в отдельный SDK: platform-tools, emulator, platforms;android-36, build-tools;36.0.0, system-images;android-36;google_apis;arm64-v8a. NDK 27.1 и CMake 3.22.1 Gradle доставил сам. JDK: Homebrew openjdk 21.
- AVD pixel_8 (spike36), эмулятор `-no-window -gpu swiftshader_indirect`: загрузился (sys.boot_completed=1).
- `expo run:android --variant release` (флага --configuration нет): первая сборка ~1ч15 (4 ABI + CMake для reanimated/worklets/gesture-handler), собралась и установилась.
- ПЕРВЫЙ ЗАПУСК УПАЛ: `IllegalArgumentException: Invalid accessibility role value: navigation` (BaseViewManager.setAccessibilityRole). Реальная кросс-платформенная ошибка моего кода: `accessibilityRole="navigation"`/`"main"` валидны для web, но не для Android native. Фикс: использовать prop `role="navigation"`/`role="main"` (RN 0.88 кросс-платформенный). Это урок для общего UI-кода: ARIA-роли нужно проверять на Android, TS это не ловит (типы разрешают).
- Второй запуск (после фикса role + `reactNativeArchitectures=arm64-v8a` в android/gradle.properties: сборка 4 ABI занимала ~1ч15, одной ABI ~15 мин): приложение стартует без FATAL, /send отрисован идентично iOS (Select.native, Send, нижний tab bar). Скриншот: spike-shell/shots/android-send.png. Тот же дефект safe-area (заголовок под статус-баром).
- Release-сборка тестировалась, а не dev (нет Metro). Эмулятор на swiftshader при высокой нагрузке хоста давал "System UI isn't responding" (артефакт окружения, не приложения).

## (3) CSP: style-src без 'unsafe-inline'
Три нарушения при `style-src 'self'` расшифрованы по хэшам (csp-dump.mjs, sha256 содержимого всех <style> в DOM):
1. `<style id="expo-reset">` в index.html (статический экспорт Expo): хэш sha256-+R/ZCHnQ... (содержимое: reset html/body/#root высоты).
2. `<style>` с `.base-ui-disable-scrollbar{...}`, который Base UI Select вставляет с текстом в runtime: sha256-oqqoJXYj...
3. ПУСТОЙ `<style id="react-native-stylesheet">` от RNW: sha256-47DEQpj8... это хэш пустой строки. Chromium проверяет CSP уже при вставке пустого inline `<style>`, блокирует его, у заблокированного элемента нет `.sheet` (rnwRules=null), поэтому все `insertRule` RNW идут в пустоту и стили не применяются. Предположение "CSSOM insertRule обходит CSP" для RNW НЕ верно, пока сам элемент не разрешён.
Результаты (Electron 45.8.2, app://, 0 violations = чисто; метрики: число правил RNW, цвет кнопки):
- A `style-src 'self'`: 3 нарушения, rnwRules=null, стили не применены (кнопка серая, шрифт Times). НЕ работает.
- B `'self' + hash(пустой)`: 2 нарушения (reset, base-ui), rnwRules=332, но rootH=0 (reset не применён, вёрстка схлопнута).
- C `'self' + 3 хэша`: 0 нарушений, 332 правила, всё применено. Работает, но хэши привязаны к версиям Expo/Base UI (хрупко).
- D (рекомендую) `'self' + sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=` (пустая строка) + (a) `<CSPProvider disableStyleElements>` из `@base-ui/react/csp-provider` вокруг приложения/Select и (b) пост-обработка экспорта: `<style id=expo-reset>` выносится в `/_inline-expo-reset.css` и подключается `<link>` (скрипт apps/desktop/externalize-style.mjs, 8 строк): 0 нарушений, 332 правила RNW, цвет кнопки rgb(77,163,255), rootH 719, консоль чистая. Скриншот shots/csp-D-final.png.
- E то же без хэша пустой строки: 1 нарушение, не работает. Хэш пустой строки нужен именно из-за RNW.
Замечания: (i) хэш пустого `<style>` не открывает инъекцию текста (непустой inline по-прежнему блокируется), но разрешает любой пустой style-элемент, далее наполняемый скриптом; скрипты и так `script-src 'self'`, так что это приемлемо. (ii) inline-атрибуты `style="..."` (25 шт. на странице) нарушений не дали: React выставляет их через CSSOM (element.style), а не setAttribute. (iii) Не проверено: nonce-вариант (предсоздать `<style id="react-native-stylesheet" nonce=...>` в HTML, RNW подхватит по id; нужен per-response nonce в протокол-хэндлере), `adoptedStyleSheets` (RNW не использует), StyleX/статическая выгрузка CSS (смена стилевой системы, не пробовал), Select popup на нативной платформе не относится.
- Вывод: строгий CSP без 'unsafe-inline' достижим ценой 2 вещей: хэш пустой строки + externalize reset-стиля (+ CSPProvider для Base UI). Код приложения менять почти не нужно.

## (4) app:// - норма или хак: НОРМА
Вердикт: поддерживаемая и рекомендуемая практика; SPA-fallback на index.html это код handler'а (так делают и в проде).
- Electron docs, Security checklist п.18: "Avoid usage of the `file://` protocol and prefer usage of custom protocols" ("Pages running on `file://` have unilateral access to every file on your machine"), и CSP по HTTP-заголовку недоступна для file:// (только meta): https://www.electronjs.org/docs/latest/tutorial/security
- API: `protocol.handle`, `protocol.registerSchemesAsPrivileged` (до app ready, один раз), опции standard/secure/supportFetchAPI/corsEnabled/bypassCSP/allowServiceWorkers/stream/codeCache; web storage отключён для нестандартных схем: https://www.electronjs.org/docs/latest/api/protocol , https://github.com/electron/electron/blob/main/docs/api/structures/custom-scheme.md . `registerFileProtocol` deprecated с Electron 25.
- Проверено по исходникам (raw GitHub, main):
  - Bitwarden desktop: схема `bw-desktop-file`, host `bundle`, `registerSchemesAsPrivileged({standard:true, secure:true, supportFetchAPI:true})`, `session.protocol.handle` + `net.fetch(pathToFileURL(safePath))` с проверкой пути (resolveProtocolPath) и 400 на плохой путь: https://github.com/bitwarden/clients/blob/main/apps/desktop/src/main/window.main.ts
  - Element Desktop: `vector://vector/webapp/`, схема зарегистрирована standard: https://github.com/element-hq/element-desktop/blob/develop/src/electron-main.ts
  - VS Code: схема `vscode-file` (registerFileProtocol на default session, allowlist корней, блок прямого file://): https://github.com/microsoft/vscode/blob/main/src/vs/platform/protocol/electron-main/protocolMainService.ts . В коде TODO про nested file fetch для protocol.handle.
  - Контрпример: электрон-шаблон electron-vite (alex8088/electron-vite-boilerplate) в проде делает `mainWindow.loadFile(join(__dirname,'../renderer/index.html'))`, т.е. file://. Дефолт инструментов остаётся file://, это именно то, от чего предостерегает checklist. Electron Forge vite-шаблон: способ загрузки не нашёл (unverified).
  - Slack, Notion, Discord, Obsidian, Ledger Live, 1Password, Signal: НЕ проверено (закрытый код или не смотрел), утверждать нельзя.
- Подводные камни (подтверждено в spike или в доках): нужны standard+secure, иначе origin "null", ломаются относительные URL и localStorage/cookies (в spike: сверка IPC-отправителя по `URL.origin` давала "null", сравнивать protocol+host); supportFetchAPI для fetch; CORS к внешним API с Origin `app://host` (сервер должен разрешить); CSP в заголовке ответа handler'а (так и сделано); path traversal и fallback только для путей без расширения (проверено: 404); `registerSchemesAsPrivileged` одним вызовом до ready; handler привязан к session (для custom partition регистрировать на ней); service workers только с allowServiceWorkers (не нужны); схема deep link (qaspa://) должна быть отдельной от схемы renderer. Автообновление к схеме не относится (не проверял детально).

## (5) TypeScript 7.1.2 с Expo SDK 58: частично совместим
- `tsc` 7.1.2 (stable, dist-tag latest) против apps/app: 0 ошибок; намеренная ошибка типа ловится; `extends expo/tsconfig.base` (moduleResolution bundler, module preserve, customConditions, `${configDir}`) работает; moduleSuffixes [".web",".native",""] работает; expo-router typedRoutes (.expo/types/router.d.ts) работает: `<Link href="/does-not-exist">` даёт TS2322, `/send` проходит. Время холодного прогона 21 с на медленном диске (замер некорректный).
- Metro/Babel TS не используют (типы вырезаются), поэтому сборка не зависит от версии TypeScript.
- Главный блокер: `require('typescript')` в 7.1.2 отдаёт только `['version','versionMajorMinor']`, нет `createProgram` и старого compiler API (новый API на `typescript/sync`, `typescript/async`). Всё, что использует JS API, не заработает: typescript-eslint 8.76.0 (peer `typescript >=4.8.4 <6.1.0`), ts-morph, часть генераторов. Для tsc как CLI, проверки типов в CI и IDE (native LSP) TS7 пригоден.
- Не проверено: физическая замена зависимости в apps/app (`expo install --check`/`expo-doctor` будут ругаться на несоответствие пину ~6.0.3), `@types/react-native` (пакет не нужен, RN 0.88 поставляет типы), jest-expo/ts-jest.
- Рекомендация (моё мнение): для Expo-приложения использовать TS 7 только как `tsc --noEmit` (typecheck в CI), оставив TS 6.0.x в devDependencies ради инструментов с JS API; это нарушает "TS >= 7.0.2" формально, нужно явное исключение для Expo/ESLint-пакета.

## Открытые вопросы
1. Xcode 26.4+/macOS 26.2: подтвердить, что сборка без патча проходит на документированной связке (нужен другой Mac/CI runner). Как: macos-26 runner с Xcode 26.6 (по сторонним репортам он собирается), `xcodebuild` без патча.
2. Фикс в expo-modules-jsi upstream: найти issue/commit в репозитории Expo (только чтение), сверить при каждом апдейте SDK; до этого держать `pnpm patch`.
3. Dev-режим (Metro, Debug) и Hermes debugger на iOS/Android не запускались, только Release. Как: `expo start --dev-client`/Debug-сборка.
4. Android: проверены только arm64-v8a, release, эмулятор API 36; не проверены реальное устройство, x86_64, minSdk 24, Select popup и vault (expo-secure-store) на устройстве.
5. CSP: nonce-вариант и StyleX не проверены; хэш Base UI не нужен при CSPProvider, но поведение при обновлении Base UI/Expo перепроверять (CI-тест на 0 violations).
6. TS 7: реальная замена зависимости, `expo-doctor`, typescript-eslint/другой линтер (oxlint/Biome) вместо него, jest-expo. Как: ветка с typescript@7.1.2 + прогон.
7. Slack/Notion/Discord/Obsidian/Ledger/1Password/Signal: способ загрузки renderer не проверен; нужно ли это решению, неясно (достаточно Electron docs + Bitwarden/Element/VS Code).
8. Safe-area и ARIA-роли: общий UI нужно прогнать на реальных платформах (TS не ловит role на Android).
9. Производительность сборки на Transcend (4.5 MB/s) исказила замеры времени; повторить на SSD для реальных цифр.
