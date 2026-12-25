# Нативные возможности TS-кошелька: web / Expo-RN / Electron / Tauri (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. See the final section on unverified items and gaps.

Метки: [F] проверено по первоисточнику (npm view, gh api, официальные доки, дата проверки 2026-12-19); [U] не проверено / моё предположение; [O] мнение.
Звёзды и даты: gh api / npm view на 2026-12-19.

## 0. Главные выводы
1. Универсальной "одной библиотеки" нет. Правильная форма: тонкие порты (SecretVault, UserPresence, QrScanner, QrEncoder, ClipboardGuard, ScreenGuard, AppLock, DeepLinks) + по адаптеру на рантайм. Ядро кошелька (ключи, подпись) не знает о платформе. [O, но совпадает с практикой MetaMask: Encryptor-интерфейс в KeyringController, [F]].
2. Honest-вывод: web-кошелёк НЕ может дать аппаратно защищённое хранение seed. Максимум: ключ-обёртка в WebCrypto (non-extractable) в IndexedDB + пароль/KDF, либо ключ из WebAuthn PRF (аппаратный секрет, но поддержка неровная). Защита от XSS / вредоносных расширений / физического доступа к профилю слабая.
3. Биометрия на мобильном по умолчанию = булев результат UI-промпта. Реальная защита только если секрет лежит в Keychain/Keystore с access control "требуется биометрия" (expo-secure-store requireAuthentication, react-native-keychain accessControl). Разделять "user presence gate" и "key release gated by biometrics".
4. Electron: safeStorage на Linux может молча деградировать в basic_text (зашит plaintext-пароль) -> обязательно проверять getSelectedStorageBackend() и запрещать/предупреждать. keytar архивирован (2022).
5. Tauri: биометрия и barcode-scanner только mobile; Stronghold - desktop; для desktop-keychain официального плагина в plugins-workspace нет (см. 1.4).

## 1. Secure secret storage

### 1.1 Библиотеки
| Пакет | Stars | Последний релиз (npm) | Maintainer / лицензия | Платформы | Бэкенд |
|---|---|---|---|---|---|
| expo-secure-store (expo/expo) | 54162 (монорепо) | 58.0.4, 2026-12-16 | Expo (650 Industries), MIT | iOS, Android | iOS Keychain kSecClassGenericPassword; Android: SharedPreferences, зашифрованные ключом Android Keystore [F docs.expo.dev] |
| react-native-keychain (oblador) | 3488 | 11.0.0, 2026-11-06 | Oblador + контрибьюторы, MIT | iOS, Android (+macOS в README [U]) | Keychain / Keystore, accessControl с биометрией, StrongBox/Secure Enclave по возможности [U детали] |
| react-native-mmkv (margelo) | 8534 | 4.3.2 (latest), 4.0.0-beta в dist-tag beta | Margelo (Marc Rousavy), MIT | iOS, Android | быстрое KV; encryptionKey = AES-CFB-128 [U], ключ шифрования нужно хранить отдельно в Keychain. НЕ секретохранилище само по себе. Брать только latest, не beta |
| Electron safeStorage (встроен) | electron 124407 | electron 45.8.2, 2026-12-18 | OpenJS/Electron, MIT | Win/mac/Linux | mac: Keychain; Win: DPAPI; Linux: kwallet/gnome-libsecret/portal, иначе basic_text [F electronjs.org] |
| keytar (atom/node-keytar) | 1423 | 7.9.0 (2025-07), репо ARCHIVED, push 2022-12 | GitHub/Atom | desktop | не использовать [F archived=true] |
| @napi-rs/keyring (Brooooooklyn/keyring-node) | 109 | 2.1.3, 2026-12-14 | Brooooooklyn, MIT [U] | Win/mac/Linux Node | Rust keyring-rs: Credential Manager / Keychain / Secret Service. Замена keytar для main-процесса Electron. Малая звёздность - проверять supply chain [O] |
| tauri-plugin-stronghold (@tauri-apps/plugin-stronghold) | plugins-workspace 1867 | 2.4.0, 2026-10-14 (docs: 2026-09-26 [F search]) | Tauri, Apache-2.0/MIT | Win/mac/Linux; mobile "?" [F README] | IOTA Stronghold зашифрованный файл + пароль; НЕ OS-keychain |
| tauri-plugin-keyring-api (сообщество) | n/a | 0.1.1, 2024-12 | community | desktop | заброшен-ish, не рекомендую [O]. В Tauri проще: свой Rust-command с крейтом keyring (то же, что @napi-rs/keyring) |
| Web: WebCrypto + IndexedDB | - | стандарт | W3C | все браузеры | CryptoKey extractable:false хранится в IDB структурным клоном; сырые байты недоступны JS, но любой JS в origin может вызвать decrypt/sign |
| Web: WebAuthn PRF | - | @simplewebauthn/browser 14.2.0 (2026-12-08), репо 2421 звезда, MIT | Matthew Miller | браузеры | секрет выводится аппаратным/платформенным аутентификатором |
| @metamask/browser-passworder | 126 | 6.0.0, 2026-08-26 | MetaMask, ISC | web/RN/ext | PBKDF2 + AES-GCM, соль и IV из crypto.getRandomValues [F README]. Число итераций в README не указано [U: проверить src] |

### 1.2 Матрица уровня защиты секрета (честная)
| Платформа | Механизм | Аппаратная привязка | Защита от malware того же пользователя | Защита при физическом доступе (устройство разблокировано) | Заметки |
|---|---|---|---|---|---|
| iOS | Keychain (expo-secure-store/RN-keychain), kSecAttrAccessible WhenUnlockedThisDeviceOnly | да (Secure Enclave защищает class keys) | сильная (sandbox) | зависит от биометрии/ACL | Данные могут пережить переустановку с тем же bundle ID, не полагаться [F]. По умолчанию WHEN_UNLOCKED; ALWAYS deprecated [F] |
| Android | Keystore (StrongBox/TEE) | TEE почти везде, StrongBox не везде [U] | сильная без root | requireAuthentication => setUserAuthenticationRequired, ключи инвалидируются при смене биометрии [F] | Auto Backup: SecureStore значения не расшифровать после restore, исключать из бэкапа [F] |
| Electron macOS | safeStorage -> Keychain | Secure Enclave не используется для ключа [U] | защищено от других приложений "без user override" [F] | любой процесс с UI-сессией может спросить | Нужна согласованная подпись, иначе повторные запросы [F] |
| Electron Windows | safeStorage -> DPAPI | нет (TPM не гарантируется) | НЕ защищено от других приложений того же пользователя [F] | слабая | поэтому поверх добавить пароль/KDF (двойное шифрование) [O] |
| Electron Linux | libsecret/kwallet, иначе basic_text | нет | при basic_text фактически нет защиты [F] | - | проверять getSelectedStorageBackend() [F] |
| Tauri desktop | свой keyring через Rust / Stronghold | как Electron | Stronghold: зависит от пароля | - | меньше поверхность JS->native чем Electron [O] |
| Web (browser tab) | WebCrypto non-extractable + IDB | НЕТ | НЕТ от XSS в origin; расширения с доступом к странице тоже | НЕТ (профиль браузера читается) | максимум: пароль + KDF (Argon2id в WASM / PBKDF2), опционально PRF |
| Web + WebAuthn PRF | секрет из аутентификатора | да (passkey/security key) | лучше: секрет не лежит на диске | зависит от аутентификатора | см. 1.3 |
| Browser extension (MetaMask-модель) | зашифрованный vault в storage.local + расшифрованное в storage.session (RAM) [F docs chrome: session in memory, очищается при reload/restart] | нет | средняя | пароль | см. раздел 6 |

### 1.3 WebAuthn PRF - факты и оговорки
- PRF в WebAuthn Level 3. Поддержка зависит от трёх слоёв: аутентификатор, ОС, браузер [F, источники ниже].
- Chrome: самая зрелая; Safari: нестабильно, март 2026 баг WebKit про hmac-secret для USB/NFC ключей и ранее отсутствие PRF в cross-device QR flow; Firefox: мета-баг открыт, не функционально [F-search, источники - трекеры, поэтому точность средняя]. Windows Hello: hmac-secret добавлен обновлением Feb 2026 (24H2 build 26100.7840+, 25H2 26200.7840+), раньше нет [F-search, единичный источник].
- Риск потери: PRF-секрет привязан к passkey; потеря/удаление passkey = потеря ключа. Нужен независимый recovery (seed phrase). Passkey-синхронизация (iCloud/Google) означает, что секрет доступен облачному провайдеру аккаунта [O/U].
- Практика: PRF как опциональный "second factor / unlock" для обёртки ключа, не единственный путь.
- Источники: https://www.corbado.com/blog/passkeys-prf-webauthn ; https://developers.yubico.com/WebAuthn/Concepts/PRF_Extension/Developers_Guide_to_PRF.html ; https://bugs.webkit.org/show_bug.cgi?id=311099 ; https://bugzilla.mozilla.org/show_bug.cgi?id=1863819

### 1.4 Что именно стоит за портом
```ts
// ports/secret-vault.ts
export type SecurityTier =
  | 'hardware-bound'      // iOS Keychain/SE, Android Keystore TEE/StrongBox
  | 'os-keystore'         // macOS Keychain, Win DPAPI, libsecret/kwallet
  | 'password-wrapped'    // WebCrypto/Argon2 + IDB, Stronghold
  | 'prf-bound'           // WebAuthn PRF
  | 'degraded';           // Linux basic_text, headless
export interface VaultCapabilities {
  tier: SecurityTier;
  biometricGatedRelease: boolean;   // ключ не отдаётся без биометрии на уровне ОС
  survivesReinstall: boolean;
  exportable: boolean;
}
export interface SecretVault {
  capabilities(): Promise<VaultCapabilities>;
  put(id: string, secret: Uint8Array, opts: { requireUserPresence?: boolean; deviceOnly?: boolean }): Promise<void>;
  get(id: string, opts?: { prompt?: string; signal?: AbortSignal }): Promise<Uint8Array>; // может бросить UserCancelled | Locked | Invalidated
  delete(id: string): Promise<void>;
}
```
Правила: (a) ядро получает capabilities и может отказаться (напр. политика "не создавать mainnet-кошелёк при tier=degraded"); (b) секрет как Uint8Array с zeroize после использования (в JS гарантий нет, [O] честно написать в доках); (c) шифрование поверх OS-хранилища паролем на desktop Win/Linux (defence in depth).
Адаптеры: native-ios-android (expo-secure-store; RN-keychain если нужны ACL/StrongBox-тонкости), electron-main (safeStorage + @napi-rs/keyring как опция; файл зашифрованного блоба в userData), tauri (Rust keyring command), web (WebCrypto+IDB, опц. PRF).
Выбор mobile: [O] expo-secure-store достаточно, если проект на Expo (поддерживается командой Expo, релизы ежемесячно). react-native-keychain - если нужны ACCESS_CONTROL флаги/biometry-only/без Expo; MetaMask mobile и Rainbow используют именно его (v10.0.0 с патчем / 10.0.0) [F package.json]. MMKV хранит НЕ секреты (настройки, кеш).

## 2. Биометрия / user presence
| Платформа | API | Что на самом деле гарантирует |
|---|---|---|
| iOS/Android | expo-local-authentication 58.0.3 (2026-12-10): hasHardwareAsync, isEnrolledAsync, getEnrolledLevelAsync (NONE/SECRET/BIOMETRIC_WEAK/BIOMETRIC_STRONG), authenticateAsync{biometricsSecurityLevel:'weak'\|'strong', disableDeviceFallback} [F] | результат {success} - булев UI-гейт; JS может быть подменён на скомпрометированном (root/hooked) устройстве. Криптопривязки нет. Android: 'weak' по умолчанию включает Class 2 (камерный face unlock) [F] -> для кошелька ставить 'strong' |
| iOS/Android (привязка к ключу) | expo-secure-store requireAuthentication=true; RN-keychain accessControl | ключ освобождается ОС только после биометрии; iOS: промпт при чтении/обновлении, не при создании; смена биометрии инвалидирует ключи (Android) [F] |
| Expo Go | requireAuthentication не работает при доступной биометрии (нет NSFaceIDUsageDescription) [F] -> использовать dev build |
| Electron macOS | systemPreferences.canPromptTouchID()/promptTouchID(reason) - только macOS, Promise<void> [F] | UI-гейт, не привязан к ключу. Криптопривязанный вариант: Keychain item с ACL (нужен нативный модуль, сторонний) [U] |
| Electron Windows | в доках Electron Windows Hello не упомянут [F]. Варианты: нативный аддон (WinRT UserConsentVerifier / KeyCredentialManager) [U], либо WebAuthn platform authenticator из renderer (navigator.credentials, Windows Hello как passkey) | KeyCredentialManager даёт TPM-привязанные ключи [U] |
| Electron Linux | нет стандарта (fprintd/polkit) | считать недоступным |
| Tauri mobile | @tauri-apps/plugin-biometric 2.5.0 (2026-10-14): checkStatus, authenticate(reason,{allowDeviceCredential,...}); платформы iOS/Android, desktop "?" [F]. Есть biometric_cipher, не в default permissions [F] | как expo-local-authentication |
| Web | WebAuthn user verification (platform authenticator: Touch ID, Windows Hello, Android) через @simplewebauthn/browser | сильнее всего: подпись challenge ключом аутентификатора; но для разблокировки локального ключа нужен PRF (иначе это только UI-гейт сервера, а у self-custody кошелька сервера нет) |
Порт:
```ts
export interface UserPresence {
  availability(): Promise<{ method: 'biometric-strong'|'biometric-weak'|'device-credential'|'none'; boundToKey: boolean }>;
  verify(reason: string): Promise<'ok'|'cancelled'|'failed'|'unavailable'>; // UI gate only
}
```
Важно: подписывать транзакции через vault.get(..., {requireUserPresence}) там, где boundToKey=true; verify() отдельно - только для UX-гейта (напр. показать баланс).
Biometric prompt - нестрогий гейт, поэтому доверие ограничивать: [O] не считать его заменой PIN/паролю для крупных сумм.

## 3. QR сканирование и генерация
### 3.1 Сканирование
| Библиотека | Stars | Релиз | Платформы | Примечания |
|---|---|---|---|---|
| expo-camera (CameraView onBarcodeScanned, launchScanner) | expo 54162 | 58.0.15, 2026-12-12 | iOS, Android, Web | барcode-props поддержаны на Android/iOS/Web; launchScanner: Android - Google code scanner, iOS - DataScannerViewController (iOS 16+) [F]. Android движок ML Kit [F]. Web-движок в доке не назван [U] |
| react-native-vision-camera (margelo) | 9691 | 5.2.5, 2026-11-25 | iOS, Android | мощнее (frame processors), v5 новая мажорная; Rainbow на 4.7.3 [F]. Нужен только для сложных кейсов (анимированные QR/UR-фрагменты) [O] |
| BarcodeDetector API | - | Experimental, не Baseline, secure context [F MDN] | Chromium (Android/частично desktop) [U точная матрица] | feature-detect + polyfill |
| barcode-detector (Sec-ant) | 250 | 3.2.6, 2026-12-11 | web | polyfill BarcodeDetector поверх zxing-wasm; MIT [F] |
| zxing-wasm | - | 3.1.9, 2026-12-11 | web | WASM, активный |
| @zxing/library | 2953 | 0.23.0, 2026-04-29 | web | JS-порт, менее активный |
| jsQR (cozmo) | 4056 | 1.4.0, 2025-11-13 (repo push 2026-05) | web | чистый JS, только QR, медленнее/менее устойчив |
| qr-scanner (nimiq) | 2905 | 1.4.2, 2022-11-23 (push 2024-03) | web | фактически заброшен, не брать [F даты] |
Electron: камера через getUserMedia в renderer; main должен выставить setPermissionRequestHandler (иначе Electron автоматически разрешает ВСЕ запросы [F security doc]) и на macOS вызвать systemPreferences.askForMediaAccess('camera') (только macOS [F]); getMediaAccessStatus на Win/mac. Нужен NSCameraUsageDescription в Info.plist [U].
Tauri: mobile - @tauri-apps/plugin-barcode-scanner 2.5.3 (iOS/Android; desktop "?") [F]; desktop - getUserMedia в WebView (WKWebView/WebView2/WebKitGTK: поведение различается, Linux WebKitGTK камера нестабильна [U]).
Рекомендация [O]: mobile - expo-camera; web/Electron/Tauri-desktop - единый web-адаптер: barcode-detector (polyfill, zxing-wasm под капотом) поверх getUserMedia. Не использовать qr-scanner.
### 3.2 Генерация
| Пакет | Stars | Релиз | Платформа |
|---|---|---|---|
| qrcode (node-qrcode) | 8196 | 1.5.4, 2025-11-13 (push 2024-08) | web/Node (canvas/SVG/string) |
| react-native-qrcode-svg | n/a | 6.3.59, 2026-12-10 | RN (нужен react-native-svg) |
Порт `QrEncoder.encode(data, {ecc}) -> SvgString | ModuleMatrix`; лучше иметь чистую функцию "данные -> матрица модулей" и рендерить SVG самим в каждой платформе (меньше зависимостей, нет canvas). [O]
Для больших payload (PSBT-like/подписи) - анимированные QR (UR/BC-UR) [U, вне объёма].
Риск: QR/deeplink как вектор подмены адреса -> всегда показывать полный адрес/amount для подтверждения; сканер возвращает только строку, парсинг и валидация в ядре.

## 4. Clipboard, screenshot, app lock
### 4.1 Clipboard
- Web: navigator.clipboard.writeText только secure context, может отклонить NotAllowedError [F MDN]. API автоочистки/expiry нет [F: доки не упоминают; не опровергнуто]. Можно через таймер перезаписать буфер, но: нужна user activation, страница должна быть в фокусе, и можно затереть чужие данные пользователя [O]. Честно: гарантии нет.
- iOS: expo-clipboard 58.0.4; с iOS 16 есть системный prompt "paste from other app" при чтении; iOS 14+ показывает баннер доступа [U]; UIPasteboard.setItems(options: expirationDate, localOnly) даёт expiry и отключение Universal Clipboard - но в expo-clipboard это не выставлено в публичном API [U: проверить]. Нужен небольшой нативный модуль или RN-библиотека [U].
- Android: Android 13+ позволяет пометить ClipDescription EXTRA_IS_SENSITIVE (скрывает превью); Android 12+ уведомляет о чтении буфера [U]. expo-clipboard это не выставляет [U].
- Electron: clipboard.writeText в main/renderer; автоочистка через setTimeout + сверка содержимого (очищать только если буфер всё ещё равен нашему значению). Менеджеры буфера/clipboard history Windows (Win+V) сохранят копию [U/O]. На Windows есть формат ExcludeClipboardContentFromMonitorProcessing (CF) [U] - нужен нативный код.
- Tauri: @tauri-apps/plugin-clipboard-manager 2.5.0, все 5 платформ [F]; auto-clear делать самим.
- Мнение: seed/приватный ключ в буфер не копировать вообще; адрес - можно.
```ts
export interface ClipboardGuard {
  copy(text: string, o?: { sensitive?: boolean; clearAfterMs?: number }): Promise<{ autoClearGuaranteed: boolean }>;
}
```
### 4.2 Screenshot / screen capture
| Платформа | Механизм | Что реально | Источник |
|---|---|---|---|
| Android | expo-screen-capture 58.0.6: preventScreenCaptureAsync -> FLAG_SECURE; скрывает превью в recents | блокирует скриншоты, запись, mirror (Cast), не защищает от root/камеры телефона | [F docs.expo.dev] |
| iOS | тот же API: блок скриншотов (iOS 13+) и записи (iOS 11+), но app-switcher/background snapshot НЕ покрыт - нужен enableAppSwitcherProtectionAsync (blur) [F]. Скриншот технически делается ОС, защита - трюк с secure text field [U], возможны регрессии на новых iOS | [F] |
| Third-party | react-native-capture-protection 2.4.3 (2026-10-24) | аналог + события [U детали] | npm |
| Electron | win.setContentProtection(true): Windows - WDA_EXCLUDEFROMCAPTURE (Win10 2004+, иначе чёрное окно; вступает в силу со следующей композиции; в RDP-сессии защита тоже применяется); macOS - NSWindowSharingNone, НО "newer Mac applications that use ScreenCaptureKit will capture your window despite setContentProtection(true)" [F electronjs.org] | на macOS защита ненадёжна по документации | [F] |
| Tauri desktop | у окна нет единого кроссплатформенного API [U: tao/wry имеет set_content_protected - проверить] | | |
| Web | нет API. Нельзя запретить скриншот/запись/screen-share | - | [O] |
- Background blur / app lock: RN - слушать AppState (inactive/background) и показывать непрозрачный оверлей; iOS blur нужен до снимка (inactive), Android - FLAG_SECURE. Electron - события blur/minimize/lock-screen через powerMonitor ('lock-screen', 'suspend') [U] -> блокировать vault. Web - visibilitychange + idle timer. Реализовать как порт `AppLifecycle` (events: backgrounded/locked/idle) и политику lock в ядре (очистка расшифрованных ключей из памяти).
```ts
export interface ScreenGuard { enable(): Promise<{ effective: 'full'|'partial'|'none' }>; disable(): Promise<void>; }
export interface AppLifecycle { onEvent(cb: (e: 'background'|'foreground'|'screen-locked'|'idle') => void): () => void; }
```
## 5. Deep links / URI schemes
| Платформа | Механизм | Заметки |
|---|---|---|
| Expo | expo-linking 58.0.17 (2026-12-18): scheme + Universal Links (iOS) / App Links (Android); expo-router поверх | custom scheme (myapp://) может быть перехвачен другим приложением; для безопасных ссылок использовать https Universal/App Links с assetlinks/apple-app-site-association [U общепринято] |
| Electron | app.setAsDefaultProtocolClient + событие open-url (mac) / second-instance argv (Win/Linux) [U] | один инстанс (requestSingleInstanceLock), валидация URL в main, не передавать в renderer сырую строку |
| Tauri | @tauri-apps/plugin-deep-link 2.6.3 (2026-10-28), все 5 платформ [F] | на Windows/Linux в dev не регистрируется схема без bundle [U] |
| Web | protocol handler (navigator.registerProtocolHandler, ограничения), обычные URL-параметры, Web3-стандарты | |
Безопасность: любой deep link/QR - недоверенный ввод; парсинг в ядре строгим парсером (BIP21-подобный/кастомный), НИКОГДА не выполнять подпись из ссылки без экрана подтверждения с полным адресом и суммой; не принимать callback-URL с секретами.
```ts
export interface DeepLinks { initial(): Promise<string|null>; subscribe(cb:(url:string)=>void): ()=>void; }
```
## 6. Архитектура "platform adapters behind ports" в кошельках
- MetaMask (MetaMask/core, MetaMask/metamask-extension 13310 звезд, mobile 3097 [F gh]): KeyringController принимает интерфейс `Encryptor` (в core/packages/keyring-controller/src/KeyringController.ts: "An encryptor interface that supports encrypting and decrypting...", generic EncryptionKey = ... | CryptoKey) [F gh code search]. Реализация - @metamask/browser-passworder 6.0.0 (PBKDF2+AES-GCM, зашифрованный vault; mobile тоже использует browser-passworder ^6.0.0 в package.json [F]). Extension: зашифрованный vault в storage.local, а ключ/расшифрованное состояние держится в памяти (storage.session: очищается при выгрузке/перезапуске [F Chrome docs]) [U: точные детали vault/session в текущей версии]. Mobile: react-native-keychain 10.0.0 (патч), react-native-mmkv ^3.2.0, expo-screen-capture 57.0.3 (патч) [F package.json]. => Вывод: ядро общее, платформенное хранение/шифратор внедряются.
- Rainbow (4401 звезд, GPL-3.0 - копировать код нельзя без GPL-совместимости) [F gh]: react-native-keychain 10.0.0, react-native-mmkv 4.1.2, vision-camera 4.7.3, свой форк react-native-aes-crypto [F package.json]. Web-версии seed нет (расширение отдельно) [U].
- Uniswap wallet: репо Uniswap/wallet архивирован (640, 2023-12), код теперь в монорепо Uniswap/interface (5542 звезды, push 2026-11-24) вместе с extension (переход на WXT [U, зеркало]) [F gh]; mobile seed: AES-GCM с ключом из пароля через Argon2 (блог 2023, для iOS) [F search, блог Uniswap]. Не удалось подтвердить механизм хранения в extension [U].
- Trust Wallet Core (trustwallet/wallet-core, 3607, Apache-2.0, push 2026-12-17) [F]: кросс-платформенное C++ ядро (адреса, подпись, HD) с биндингами Swift/Kotlin/WASM; НЕ хранит секреты платформенно - хранение в приложениях. [U детали] Годится как референс границы "чистое ядро / платформа".
- Расширения/веб: у всех нет аппаратного хранения, держатся на пароле + KDF + память; это принятый компромисс отрасли [O].
- Для Qaspa (PQ-ключи, большие подписи): порт SecretVault должен хранить произвольный blob (seed 32-64 байта + метаданные), а не только "приватный ключ secp256k1"; PQ-ключи выводить из seed в ядре, не хранить большие ключи в Keychain (лимиты размера: Expo не ограничивает, но нативные платформы могут отклонить большие значения [F]).

## 7. Electron: изоляция процессов (обязательный минимум)
Из официального security checklist [F electronjs.org/docs/latest/tutorial/security]: contextIsolation (по умолчанию с v12), sandbox для всех renderer, nodeIntegration=false, проверять sender КАЖДОГО IPC-сообщения, CSP (script-src 'self'), custom setPermissionRequestHandler (иначе авто-одобрение всех запросов).
Рекомендованная форма [O]: секреты и подпись ТОЛЬКО в main (или utility process), renderer получает узкие IPC-методы через preload contextBridge (напр. `wallet.sign(txDraftId)` с подтверждением в main-окне, а не `getSeed()`). Никаких сырых ipcRenderer в window. Загружать только локальный бандл, запретить навигацию/window.open (setWindowOpenHandler, will-navigate), fuses (RunAsNode off, EnableNodeCliInspectArguments off, OnlyLoadAppFromAsar) [U детали fuses]. safeStorage вызывать только в main [F].
Tauri [O]: ядро в Rust-командах, JS получает capabilities/permissions (allowlist), CSP; плюс - нет Node в UI-процессе, минус - WebView различается по ОС (WebKitGTK/WebView2/WKWebView), биометрии/сканера на desktop нет.
CVE/инциденты: систематического поиска по NVD/GHSA я не делал [U]. Известно: keytar архивирован без преемника [F]; Electron регулярно получает security-advisories - держать версию в supported-линейке (сейчас 45.x [F npm]); Cointelegraph: BitsLab/ScaleBit сообщил об уязвимости Uniswap Wallet (физический доступ -> seed), не подтверждено независимо [F-search, источник слабый]. Рекомендую отдельной задачей прогнать `npm audit`/OSV по выбранным пакетам.

## 8. Итоговая матрица: что какая платформа может гарантировать
Обозначения: Д = да, Ч = частично/зависит, Н = нет.
| Свойство | iOS/Android (Expo) | Electron mac | Electron Win | Electron Linux | Tauri desktop | Web / PWA | Browser extension |
|---|---|---|---|---|---|---|---|
| Ключ в аппаратном/ОС-хранилище | Д (SE/TEE) | Ч (Keychain, без SE) | Ч (DPAPI, без TPM) | Ч (если есть secret service) | Ч (keyring) | Н | Н |
| Защита от других приложений того же пользователя | Д | Ч (Keychain prompt) | Н | Ч | Ч | Н | Ч |
| Биометрия, привязанная к ключу | Д | Н (только UI-гейт) [U нативный ACL возможен] | Н/Ч (Hello через аддон) | Н | Н (mobile Д) | Ч (PRF) | Ч (PRF в расширении нестабилен [U]) |
| Блок скриншотов/записи | Д Android; Ч iOS | Ч (ScreenCaptureKit обходит) | Д (Win10 2004+) | Н | Ч [U] | Н | Н |
| Автоочистка буфера | Ч (нужен нативный код) | Ч | Ч | Ч | Ч | Ч (best effort) | Ч |
| Защита от XSS/вредоносного JS в UI | Ч (нет browser origin, но JS-бандл) | Ч (изоляция main) | Ч | Ч | Ч (Rust-ядро) | Н | Ч |
| Выживание данных при переустановке | Ч (iOS да, Android нет) | Д (если файл в userData остаётся) | то же | то же | то же | Н (очистка сайта) | Н (удаление расширения) |
Что web-кошелёк НЕ может гарантировать (честно): аппаратное хранение seed; защиту от XSS и компрометации supply-chain зависимостей (любой JS в origin может вызвать sign через non-extractable ключ); защиту от вредоносных расширений браузера с правами на страницу; запрет скриншотов/записи; надёжную очистку буфера; zeroization памяти (GC, строки неизменяемы); устойчивую биометрию (PRF - неровная поддержка, потеря passkey = потеря ключа без recovery); долговременность хранения (браузер/пользователь могут очистить IndexedDB, WebKit ITP может чистить данные при неактивности [U]); проверку подлинности загруженного кода (нужен SRI/подписанные релизы/зеркало, иначе сервер = точка подмены). Рекомендация [O]: web-версия с явным tier "password-wrapped", лимиты сумм/режим "watch-only + подпись внешним устройством" как основной безопасный сценарий.

## 9. Рекомендованный набор (кратко, [O])
- Mobile: expo-secure-store (+ requireAuthentication) / expo-local-authentication ('strong') / expo-camera / expo-screen-capture / expo-clipboard / expo-linking. MMKV (latest 4.3.2) только для несекретного.
- Electron: safeStorage в main (+ запрет при basic_text, + пароль-обёртка), contextBridge-узкий API, getUserMedia + barcode-detector, setContentProtection (с оговоркой по macOS), deep links через main.
- Tauri: рассматривать как возможный второй desktop-вариант (меньше поверхность), но нет готового desktop-keychain/biometric/camera; потребует Rust-обвязки.
- Web: WebCrypto+IDB + KDF (Argon2id WASM или PBKDF2 с высоким числом итераций), PRF опционально, barcode-detector.
- Порты: SecretVault, UserPresence, QrScanner, QrEncoder, ClipboardGuard, ScreenGuard, AppLifecycle, DeepLinks, каждый с `capabilities()` (чтобы UI/политика честно показывали достигнутый tier).

## Непроверенное / пробелы
Матрица BarcodeDetector по браузерам; Tauri content-protection API; iOS/Android clipboard expiry в expo-clipboard; число итераций PBKDF2 в browser-passworder; хранение vault в Uniswap extension; Windows Hello-аддоны для Electron; формальный поиск CVE.
