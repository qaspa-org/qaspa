# Spike: Expo, RN-web and Electron shell

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Spike: один Expo-приложение (web + native) + Electron-обёртка, 2026-12-20

Код: /private/tmp/claude-501/-Users-belief-dev-projects-qaspa/faedb808-20c0-4cb0-8990-8a32ec1f434a/scratchpad/spike-shell
Скриншоты: .../spike-shell/shots/ (electron-send, electron-settings-reload, web-send-desktop, web-send-phone, web-select-open)
Скрипты проверок: apps/desktop/e2e.mjs (Electron), apps/desktop/web-check.mjs (axe, tab, размеры), apps/desktop/dev-check.mjs (dev-сервер).
Репозиторий Qaspa и GitHub не затрагивались.

## Версии (фактически установлены, все stable)
- Node 26.11.0, pnpm 12.30.1 (системный pnpm через corepack был сломан: нет pnpm.cjs; поставил локально через npm)
- expo 58.1.4, expo-router 58.1.1, react 19.3.0, react-native 0.88.2, react-native-web 0.21.4
  - Важно: `expo install --fix` откатил RN/RNW/React ниже latest (latest в npm: RN 0.89.1, RNW 0.22.0). Expo SDK 58 пинит свои версии. Следовать пинам SDK, не latest.
- typescript: app ~6.0.3 (пин Expo SDK 58), desktop/packages 7.1.2. TS 7 в Expo-приложении НЕ применён (SDK пинит 6.0.3), не проверял, ломается ли.
- electron 45.8.2, @base-ui/react 1.10.0, playwright 1.66.1, @axe-core/playwright 4.14.1, expo-secure-store 58.0.4
- Xcode 26.3, CocoaPods 1.16.2, iOS runtime 26.3

## Что сделано (минимальный реальный срез)
- packages/core: чистый TS контроллер send-формы (reducer + validate + subscribe), 54 строки, 0 импортов фреймворков.
- packages/ports: SecretVault, QrScanner (с capabilities()), DeepLinkSource, 18 строк.
- packages/ui: Text/Stack/Button/Input (StyleSheet + tokens.ts), useIsDesktop (breakpoint 900), Select с расщеплением Select.web.tsx (Base UI Select) / Select.native.tsx (Modal + Pressable), 115 строк.
- apps/app: Expo Router, маршруты /send, /settings, Shell (на desktop боковая навигация, на phone нижний tab bar), адаптеры vault.web.ts (мост Electron или "unavailable") и vault.native.ts (expo-secure-store).
- apps/desktop: Electron main + preload (contextIsolation, sandbox, nodeIntegration=false), протокол app://qaspa/ с fallback на index.html, deep link qaspa://, vault на safeStorage.

## LOC (непустые строки TS/TSX)
| пакет | LOC |
|---|---|
| core | 54 |
| ports | 18 |
| ui | 115 (из них платформенные Select.web 30 + Select.native 35 + d.ts 2) |
| app (app/ + src/) | 66 + 46 = 112 (платформенные vault.web 9 + vault.native 8) |
| desktop (main+preload) | 140 |

Доля общего кода: core+ports+ui(без Select platform)+app-экраны ≈ 54+18+48+112-17 ≈ 215 из ~480 -> общего, платформенно-независимого кода (экраны, UI-примитивы, логика) около 72% от кода приложения без Electron (исправлено: 215 из 299 строк = 54+18+115+112; ранее здесь стояло ~85% и «из ~480», что неверно); весь код, исполняющийся и на web, и на native, один. Platform-specific: Select (65 строк, 2 файла), vault (17 строк, 2 файла), Electron-оболочка (140 строк, только desktop). Оценка грубая, на таком малом срезе проценты показательны слабо.

## Что работало (проверено)
1. `expo export -p web` (output single): успешно, ~6.5 сек (холодный). pnpm isolated node-linker + workspace-пакеты работают без hoisting-костылей; Metro сам подхватил monorepo.
2. Размер JS web-экспорта: raw 1 494 273 B, gzip 393 598 B (~384 KB). Из них entry 1.14 MB raw / 301 KB gz, common 342 KB raw / 88 KB gz. Это включает Expo Router, React Navigation, Reanimated, Base UI. Ни tree-shaking-тюнинга, ни lazy-split не делал.
3. Web dev (`expo start --web`): первая загрузка ~10 сек, 0 console errors/warnings при взаимодействии (Select, ввод, submit).
4. Electron через Playwright `_electron`: окно загружается как `app://qaspa/send`; клик на Settings, затем `page.reload()` на `app://qaspa/settings` остаётся на маршруте и рендерится (history-routing работает, fallback на index.html). 0 console errors/warnings до моих негативных проб.
5. Expo Router под app://: работает. Абсолютные пути `/_expo/static/...` резолвятся, потому что хост `app://qaspa/` стандартный (standard+secure). Отдельной baseUrl не потребовалось.
6. Vault: safeStorage на macOS: backend "keychain", шифрованный blob в vault.json (значение не в plaintext), roundtrip set/get = ok. `getSelectedStorageBackend()` вызывается только на Linux (в macOS/Windows API недоступен), для basic_text/unknown на Linux vault помечается unavailable. Linux-ветка НЕ проверена (нет Linux-хоста).
7. Deep link: логика второго инстанса (`second-instance` argv, `open-url` на macOS) проверена эмуляцией через `app.emit('second-instance', ...)`: `qaspa://send?to=...` -> маршрут `/send?to=...`, поле Recipient заполнено. Невалидные ссылки (`qaspa://evil/..`, `to=<script>`) отбрасываются/санитизируются (main отдаёт в renderer только path, никогда URL). НЕ проверено: реальная регистрация протокола в ОС (клик по qaspa:// в браузере/`open qaspa://`), cold start с аргументом, Windows/Linux.
8. Изоляция: в странице `require` undefined, `process` есть только как polyfill Metro (`process.env`), мост = ровно `vault{capabilities,set,get,delete}` и `onDeepLink`. IPC принимает только от фреймов с app://qaspa; ключи валидируются regexp, размер значения ограничен. Внешняя навигация (`location.href='https://example.com'`) блокируется (will-navigate), window.open запрещён, permission requests запрещены. Path traversal (`/..%2f..%2fdesktop/package.json`) -> 404; отсутствующий asset с расширением -> 404 (fallback только для путей без расширения).
9. Accessibility (web, Chromium, axe на /send, desktop viewport): 0 violations. Tab order: Send (link), Settings (link), Recipient, Amount, Asset (combobox), Send button, затем уход в body (noscript-текст) и по кругу. Select (Base UI): открытие, ArrowDown+Enter выбор с клавиатуры, role=option работают.
10. Native JS: `expo export -p ios` собирает Hermes bundle (2.5 MB .hbc) без ошибок, то есть `.native.tsx` резолвится и вся TS-часть валидна. Это НЕ запуск на симуляторе.

## Что сломалось / подводные камни
- **iOS: нативная сборка не прошла** (Xcode 26.3, симулятор iPhone 17 / iOS 26.3 создал сам). `expo run:ios` (2 попытки) падает при компиляции Pod `expo-modules-jsi` 58.0.24: `JavaScriptObject.swift:946:36: error: sending 'slot' risks causing data races` (Swift 6 strict concurrency). Попытка обхода через SWIFT_VERSION=5 для таргета в Podfile не помогла (ошибка в отдельном шаге сборки xcframework). Дальше не копал. Вывод: **native runtime (iOS) НЕ подтверждён**; причина в совместимости Expo SDK 58 модулей с этим Xcode, а не в моём коде (но и не доказано, что в нём ошибок нет). Android: `adb` не найден, emulator отсутствует (есть только sdk без emulator), не пробовал. Симулятор после попыток удалён.
- Версионный дрейф: в packages/ui изначально поставил react 19.3.1/RN 0.89.1/RNW 0.22.0 (latest), приложение использует пины SDK (19.3.0/0.88.2/0.21.4) -> в node_modules/.pnpm лежали две копии React/RN. Исправил выравниванием devDependencies. Урок: в UI-пакетах react/react-native только как peerDependencies, версии задаёт app (SDK).
- pnpm 12 блокирует postinstall: Electron-бинарь не скачивается, нужен ручной `node node_modules/electron/install.js` (или явное разрешение скриптов).
- Системный pnpm/corepack и `tsc7` на этой машине сломаны (`/Users/belief/.local/share/tsc7/...` не найден). Использовал локальные.
- TS: `moduleResolution: node10` удалён в TS 7 (ошибка TS5108). Платформенные файлы (`Select.web.tsx` + `Select.native.tsx`) не видны tsc без `Select.d.ts` в пакете или `moduleSuffixes` в потребителе. Я сделал оба.
- `URL.origin` для кастомной схемы app:// в Node = "null": проверка отправителя IPC по origin сначала отклоняла все вызовы ("untrusted sender"). Нужно сравнивать protocol+host. Типовая ловушка.
- RN-web: `keyboardType="decimal-pad"` даёт `inputmode=decimal`, но `autocapitalize` остаётся "sentences" у Amount, а `autocomplete=on` у Recipient (нужно явно autoComplete="off"/autoCapitalize для чувствительных полей). Deprecation-warning'ов RN-web в консоли не получил.
- CSP: RN-web инжектирует `<style>` в runtime, поэтому нужен `style-src 'unsafe-inline'` (скрипты можно держать `script-src 'self'`). Это осознанное ослабление.
- Expo SDK 58 пинит TS 6.0.3, т.е. быстрый TS 7 на app пока не включить.

## Затраченное время (примерно, оценка а не замер)
- Монорепо + зависимости + код app/ui/core/ports: ~15 мин (1 запуск tsc-ошибок из-за zsh-глоба в `pnpm add @spike/*@workspace:*`)
- Electron main/preload + отладка IPC-origin: ~10 мин
- Playwright (Electron, web, axe), установка chromium (~103 MB): ~12 мин
- iOS: pods + 2 сборки + диагностика: ~25 мин, результат отрицательный
- Измеренные: web export 6.5 сек, dev-first-load 10 сек, скачивание Electron ~53 сек, pod install+build до ошибки ~6-7 мин.

## Выводы
- Схема "один Expo-app (RNW) + Electron грузит статический экспорт по app://" жизнеспособна: Router, reload, deep link, vault через contextBridge работают, a11y чистая, консоль чистая.
- Расщепление platform-файлами заметно только там, где реально нужны разные библиотеки (Select, vault); общий код преобладает.
- Риск номер один: native-сторона (Xcode 26.3 + Expo SDK 58 сборка не собралась), не подтверждена. Рекомендую повторить на Xcode, совместимом с SDK 58, или дождаться патч-версии expo-modules-jsi, до принятия решения "одна кодовая база на native".

## Безопасность (оговорки)
- Это spike, не аудит. Electron не упакован и не подписан; fuses не настраивались; `setAsDefaultProtocolClient` в dev режиме не гарантирует реальную ОС-регистрацию.
- safeStorage на macOS: ключ в Keychain, не hardware-backed (`hardwareBacked:false`); на Linux при basic_text vault отключается; доступ к vault может получить любой код, исполняющийся в нашем app:// origin (XSS в web-коде = доступ к vault.get). CSP с style 'unsafe-inline' и RN-web зависимости увеличивают поверхность. Для кошелька нужны: подтверждение пользователя/биометрия на операции, не хранить seed в виде plaintext-доступного через get, подпись и fuses.
- Deep link: данные из qaspa:// приходят от любого сайта/приложения; main пропускает только allow-list путей и валидирует `to` regexp, но подтверждение отправки пользователем обязательно (в spike это просто предзаполнение формы).
- Не проверено: webview/iframe, auto-update, ASAR integrity, подпись/нотаризация, Windows/Linux поведение протокола и safeStorage.
