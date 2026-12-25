# Frontend stack proposal for the TS wallet, with critic findings and open doubts (20 Dec 2026)

Status: assistant proposal, NOT an owner decision. Written to be handed to other reviewers. Section "Open questions and doubts" is deliberately unfiltered: it lists what the author is unsure about, including after the independent critique. Supporting reports are in this directory (see README index).

---

# Предложение: фронтенд-стек кошелька Qaspa на web, mobile и desktop (черновик для критика, 2026-12-20)

Статус: предложение ассистента, владелец не подтвердил. Все ссылки на отчёты: каталог /private/tmp/claude-501/-Users-belief-dev-projects-qaspa/faedb808-20c0-4cb0-8990-8a32ec1f434a/scratchpad/research/ (t3.md, cross-platform.md, critical-t3-electron-rnweb.md, wallet-native.md, styling-deep.md, nitroui.md, spike-shell.md, spike-wasm-pq.md, spike-ffi.md, mobile-signing-bridge.md, plugin-order-registry-isolation.md, slots-frameworks-ordering-critique.md).

## Решения владельца (фиксированы)
TypeScript; web + React Native mobile + Electron desktop; максимум общего кода без дублирования; Tauri исключён; NitroUI не берём (вывод исследования); Flutter-кошелёк замораживается; подпись и ключи только в Rust-ядре; плагины и живые обновления только для UI; mobile live updates выключены флагом; критичные экраны (подтверждение отправки, бэкап, мнемоника) не заменяются.

## Предложение
1. **Платформы.** iOS и Android: Expo (SDK 58: RN 0.88, Expo Router 58). Web: статический экспорт того же Expo-приложения через react-native-web 0.21. Desktop: Electron, окно грузит веб-экспорт по кастомному протоколу `app://` (спайк: Expo Router работает без доработок, reload на глубоком маршруте работает).
2. **Общий UI.** Один набор экранов и примитивов на RN-компонентах (View/Text/Pressable) для всех платформ; платформенно-разные только богатые виджеты (Select/Combobox/Dialog/rich input) в файлах `.web.tsx` и `.native.tsx`. Ориентир: Bluesky (~5% строк в platform-файлах из ~300k, один код на iOS, Android, web).
3. **Платформенные возможности через порты**, подставляются в рантайме, а не файлами `.electron.tsx`: SecretVault, UserPresence, QrScanner, QrEncoder, ClipboardGuard, ScreenGuard, AppLifecycle, DeepLinks; у каждого `capabilities()` с честным уровнем защиты. Реализации: mobile expo-secure-store (или react-native-keychain), expo-local-authentication (strong), expo-camera; web WebCrypto non-extractable + IndexedDB (+WebAuthn PRF опционально), barcode-detector; Electron safeStorage в main-процессе через preload/contextBridge (contextIsolation, sandbox, проверка sender, CSP), секреты только в main.
4. **Ядро.** Пакет headless на чистом TS (контроллеры и состояние, без React), порты как интерфейсы, тонкие React-привязки. Контракты и client-runtime общие (как у T3 Code и Ledger).
5. **Подпись (Rust).** Web: wasm в воркере (спайк: ML-DSA-44 sign ~1 мс median, wasm 136 КБ после wasm-opt). Electron: napi в main/UtilityProcess (ключ не в renderer). Mobile: нативный модуль на Rust (Hermes WebAssembly не production-ready) через uniffi-bindgen-react-native с opaque handle (спайк на эмуляторах: сборка для ios, ios-sim, android arm64 прошла, KAT на Android-эмуляторе прошёл, ubrn 0.31.0-8 prerelease); запасной путь Expo Modules API + классический UniFFI. БЛОКЕР: в Rust-крейте `PaymentKey::generate/sign` гейтятся `require_signing_platform` (только linux x86_64) из-за не квалифицированного RNG и неаудированного ml-dsa 0.1.2 (D05); для остальных платформ нужны решение владельца и квалификация.
6. **Стили.** Токены в TS как единственный источник правды, генерация форматов при необходимости. Стили на RN StyleSheet через собственный тонкий слой темы/брейкпоинтов (`useStyles`/тема) поверх react-native-web; кандидат-ускоритель Unistyles 3 за этим слоем (риск: один мейнтейнер, частые ломающие минорные релизы, порт на NitroUI в репо), react-strict-dom/StyleX пока нет (0.0.55, мало коммитов, native не готов). Важно: StyleX на web при общем RN-UI дублировал бы слой примитивов, поэтому не берём пока UI общий.
7. **Web-виджеты.** Headless Base UI (React) за собственной обёрткой в `.web.tsx` (как в спайке и у T3 на web), возможность замены на Zag/Ark сохраняется обёрткой. Только web, на native они не нужны.
8. **Навигация и роутинг.** Expo Router (file-based) для всех платформ, на Electron через `app://` с fallback на index.html для путей без расширения.
9. **TypeScript.** Expo SDK 58 пинит TS 6.0.3, правило организации требует TS >= 7.0.2. Спайк: `tsc --noEmit` на 7.1.2 прошёл; риск: peer-зависимость typescript-eslint < 6.1.0, `expo doctor` ругается. Решение нужно.
10. **Плагины/слоты.** См. handoff по SPI: типизированные точки, порядок `grouped` с `placement`, ContributionGuard, инварианты вне точек. Живые обновления: LMU browser-адаптер на web и Electron, mobile выключено флагом.
11. **Не берём:** Tauri, NitroUI (alpha, нет web/desktop), React Native Windows/macOS (нет Linux, Expo desktop не поддерживается), Lynx/Valdi (мало экосистемы), react-strict-dom сейчас, NativeWind v5 (RC), Panda/StyleX как основа (web-only), Expo DOM components для критичных экранов.

## Что подтверждено спайками
Expo Router под `app://` в Electron; web-экспорт собирается за 6.5 с, JS ~394 КБ gzip; axe на /send без нарушений; Base UI Select работает с клавиатуры; vault через contextBridge и safeStorage на macOS; ~72% кода приложения (без Electron; исправлено, ранее ~85%, см. поправку 3 ниже) общие на маленьком срезе.

## Что НЕ подтверждено / открыто
iOS-сборка падает на Xcode 26.3 (Expo 58 требует 26.4+, нужен macOS 26.2; найден патч в 2 строки, результат на симуляторе не подтверждён); Android в Expo-приложении не запускался; CSP без `unsafe-inline` для react-native-web (были 3 нарушения style-src-elem); Linux-ветка safeStorage (getSelectedStorageBackend); реальная регистрация протокола и cold start deep link; скорость подписи на реальном телефоне; Hermes WebAssembly в Expo; размер общего кода на реальном продукте; a11y на native; Expo desktop-специфика (Linux/Windows); упаковка и подпись Electron, fuses; платформенный гейт RNG.

## Альтернативы, которые рассматривались
(а) общая логика и раздельный UI на платформу (как T3 Code, Ledger): надёжнее для нативного вида, но ~25-40k строк UI вместо ~12-20k; (б) web-only PWA плюс обёртки: для демо.

---

## Corrections after the independent critique (summary; full text in QASPA_TS_WALLET_FRONTEND_STACK_CRITIQUE_2026-12-20.md)

1. Live-updated UI code on web and Electron shares one JS context with the vault and signing bridges. Disabling LMU for critical screens alone does not stop plugin code in the same realm from calling a bridge. Owner position (20 Dec): keep the architecture LMU-based (convenient for development and possibly isolation later), allow switching LMU off for critical screens/builds; a separate signing window is considered too complex for now.
2. "Keys only in Rust" is not satisfied by a vault that returns secrets to JS. Ports must be operation-level with opaque handles; the secret must not cross into renderer/JS.
3. The 85% shared-code figure is wrong: 215/299 = 72% on the spike slice. The 12-20k LOC estimate is an opinion and excludes shell, adapters, FFI and CI.
4. Blind signing risk: the confirmation summary must be computed by Rust (or main process), not by the attackable JS.
5. ubrn 0.31.0-8 is a prerelease in the signing chain, against the owner rule "no alpha/beta/RC"; fallback is Expo Modules API + classic UniFFI.
6. Browser wasm signing is rejected by existing repository documents as the main path; the platform gate (payment.rs:88-90, linux x86_64 only) blocks generate and sign elsewhere.

## Open questions and doubts (as is)

1. Is a separate trusted signing surface needed at all, or is "LMU off in production builds + operation-level ports + Rust-computed confirmation summary" enough? Author doubts the separate window is worth the complexity but cannot prove either way.
2. How should signing work across operating systems (Linux, macOS, Windows, iOS, Android, web)? The gate is a policy about RNG qualification (D05) and an unaudited ml-dsa 0.1.2, not a code limitation. Staged enablement order is proposed but unvalidated; owner and security review must define the RNG profile and evidence per platform.
3. Whether web should sign at all (wasm memory is readable from JS, no constant-time guarantee, a worker does not stop XSS) or be watch-only/limited.
4. TypeScript 7 vs Expo's pinned 6.0.3: one spike run reported `tsc` 7.1.2 passing, but that report was partial and the critic found no evidence in the app; treat as unverified. The TS >= 7.0.2 rule comes from the agent-teams-ai organization quality standard, not from the Qaspa repository; whether it applies to Qaspa is an owner decision.
5. Unistyles 3 (single maintainer, frequent breaking minors, a NitroUI port in the same repo) versus a thin own theme layer on RN StyleSheet; not measured.
6. Base UI styling under strict CSP (inline styles, no hover/focus-visible by default) and removal of style-src 'unsafe-inline' for react-native-web: three violations were seen in one run, no fix verified.
7. iOS: Expo SDK 58 reportedly needs Xcode 26.4+ (macOS 26.2+); the local patch did not give a verified simulator run; Android in the Expo app not launched. The most irreversible decisions (shared RN UI, key storage format) are being made without a native run.
8. Electron release engineering is not designed: fuses, ASAR integrity, update signing, Linux safeStorage basic_text fallback, Windows DPAPI scope.
9. Three binding generators (wasm-bindgen, napi, ubrn) mean three qualification surfaces; a single UniFFI crate with KAT in CI per artifact is suggested but not tried.
10. LOC and timing numbers are estimates, not measurements.
11. Facts marked unverified in the supporting reports (single-maintainer bus factor claims, Hermes WebAssembly in Expo, real-device speed) remain unverified.

## Next validation steps (suggested, in order)
1. Real iPhone and mid-range Android run of the shell and the FFI spike (sign x100, KAT).
2. Operation-level vault/sign port prototype where secrets never reach JS; Electron main-process confirmation dialog with a Rust-computed summary.
3. Platform signing matrix and RNG evidence plan with the security owner (D05).
4. CSP and Base UI styling check; TS 7 with Expo in the real app.
