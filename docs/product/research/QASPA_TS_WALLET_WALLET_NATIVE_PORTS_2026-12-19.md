# Native capabilities of a TS wallet: web / Expo-RN / Electron / Tauri (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. See the final section on unverified items and gaps.

Labels: [F] verified against the primary source (npm view, gh api, official docs, check date 2026-12-19); [U] not verified / my assumption; [O] opinion.
Stars and dates: gh api / npm view as of 2026-12-19.

## 0. Main conclusions
1. There is no universal "one library". The right shape: thin ports (SecretVault, UserPresence, QrScanner, QrEncoder, ClipboardGuard, ScreenGuard, AppLock, DeepLinks) + one adapter per runtime. The wallet core (keys, signing) knows nothing about the platform. [O, but it matches MetaMask practice: the Encryptor interface in KeyringController, [F]].
2. Honest conclusion: a web wallet CANNOT give hardware-protected seed storage. At most: a wrapping key in WebCrypto (non-extractable) in IndexedDB + password/KDF, or a key from WebAuthn PRF (a hardware secret, but support is uneven). Protection against XSS / malicious extensions / physical access to the profile is weak.
3. Biometrics on mobile by default = a boolean result of a UI prompt. Real protection only if the secret lives in Keychain/Keystore with access control "biometrics required" (expo-secure-store requireAuthentication, react-native-keychain accessControl). Separate "user presence gate" from "key release gated by biometrics".
4. Electron: safeStorage on Linux can silently degrade to basic_text (a hardcoded plaintext password) -> it is mandatory to check getSelectedStorageBackend() and forbid/warn. keytar is archived (2022).
5. Tauri: biometrics and barcode-scanner are mobile only; Stronghold is desktop; there is no official desktop keychain plugin in plugins-workspace (see 1.4).

## 1. Secure secret storage

### 1.1 Libraries
| Package | Stars | Latest release (npm) | Maintainer / license | Platforms | Backend |
|---|---|---|---|---|---|
| expo-secure-store (expo/expo) | 54162 (monorepo) | 58.0.4, 2026-12-16 | Expo (650 Industries), MIT | iOS, Android | iOS Keychain kSecClassGenericPassword; Android: SharedPreferences encrypted with an Android Keystore key [F docs.expo.dev] |
| react-native-keychain (oblador) | 3488 | 11.0.0, 2026-11-06 | Oblador + contributors, MIT | iOS, Android (+macOS in README [U]) | Keychain / Keystore, accessControl with biometrics, StrongBox/Secure Enclave where possible [U details] |
| react-native-mmkv (margelo) | 8534 | 4.3.2 (latest), 4.0.0-beta in dist-tag beta | Margelo (Marc Rousavy), MIT | iOS, Android | fast KV; encryptionKey = AES-CFB-128 [U], the encryption key must be stored separately in Keychain. NOT a secret store by itself. Take only latest, not beta |
| Electron safeStorage (built in) | electron 124407 | electron 45.8.2, 2026-12-18 | OpenJS/Electron, MIT | Win/mac/Linux | mac: Keychain; Win: DPAPI; Linux: kwallet/gnome-libsecret/portal, otherwise basic_text [F electronjs.org] |
| keytar (atom/node-keytar) | 1423 | 7.9.0 (2025-07), repo ARCHIVED, push 2022-12 | GitHub/Atom | desktop | do not use [F archived=true] |
| @napi-rs/keyring (Brooooooklyn/keyring-node) | 109 | 2.1.3, 2026-12-14 | Brooooooklyn, MIT [U] | Win/mac/Linux Node | Rust keyring-rs: Credential Manager / Keychain / Secret Service. A keytar replacement for the Electron main process. Low star count - check the supply chain [O] |
| tauri-plugin-stronghold (@tauri-apps/plugin-stronghold) | plugins-workspace 1867 | 2.4.0, 2026-10-14 (docs: 2026-09-26 [F search]) | Tauri, Apache-2.0/MIT | Win/mac/Linux; mobile "?" [F README] | IOTA Stronghold encrypted file + password; NOT an OS keychain |
| tauri-plugin-keyring-api (community) | n/a | 0.1.1, 2024-12 | community | desktop | abandoned-ish, I do not recommend it [O]. In Tauri it is simpler: your own Rust command with the keyring crate (the same as @napi-rs/keyring) |
| Web: WebCrypto + IndexedDB | - | standard | W3C | all browsers | CryptoKey extractable:false is stored in IDB by structured clone; raw bytes are not accessible to JS, but any JS in the origin can call decrypt/sign |
| Web: WebAuthn PRF | - | @simplewebauthn/browser 14.2.0 (2026-12-08), repo 2421 stars, MIT | Matthew Miller | browsers | the secret is derived by a hardware/platform authenticator |
| @metamask/browser-passworder | 126 | 6.0.0, 2026-08-26 | MetaMask, ISC | web/RN/ext | PBKDF2 + AES-GCM, salt and IV from crypto.getRandomValues [F README]. The iteration count is not stated in the README [U: check src] |

### 1.2 Secret protection level matrix (honest)
| Platform | Mechanism | Hardware binding | Protection against malware of the same user | Protection under physical access (device unlocked) | Notes |
|---|---|---|---|---|---|
| iOS | Keychain (expo-secure-store/RN-keychain), kSecAttrAccessible WhenUnlockedThisDeviceOnly | yes (Secure Enclave protects the class keys) | strong (sandbox) | depends on biometrics/ACL | Data may survive reinstall with the same bundle ID, do not rely on it [F]. Default is WHEN_UNLOCKED; ALWAYS is deprecated [F] |
| Android | Keystore (StrongBox/TEE) | TEE almost everywhere, StrongBox not everywhere [U] | strong without root | requireAuthentication => setUserAuthenticationRequired, keys are invalidated when biometrics change [F] | Auto Backup: SecureStore values cannot be decrypted after restore, exclude from backup [F] |
| Electron macOS | safeStorage -> Keychain | Secure Enclave is not used for the key [U] | protected from other applications "without user override" [F] | any process with a UI session can ask | A consistent signature is needed, otherwise repeated prompts [F] |
| Electron Windows | safeStorage -> DPAPI | no (TPM not guaranteed) | NOT protected from other applications of the same user [F] | weak | therefore add password/KDF on top (double encryption) [O] |
| Electron Linux | libsecret/kwallet, otherwise basic_text | no | with basic_text there is effectively no protection [F] | - | check getSelectedStorageBackend() [F] |
| Tauri desktop | own keyring via Rust / Stronghold | as Electron | Stronghold: depends on the password | - | smaller JS->native surface than Electron [O] |
| Web (browser tab) | WebCrypto non-extractable + IDB | NO | NO against XSS in the origin; also not against extensions with access to the page | NO (the browser profile is readable) | at most: password + KDF (Argon2id in WASM / PBKDF2), optionally PRF |
| Web + WebAuthn PRF | secret from an authenticator | yes (passkey/security key) | better: the secret is not on disk | depends on the authenticator | see 1.3 |
| Browser extension (MetaMask model) | encrypted vault in storage.local + decrypted data in storage.session (RAM) [F docs chrome: session in memory, cleared on reload/restart] | no | medium | password | see section 6 |

### 1.3 WebAuthn PRF - facts and caveats
- PRF is in WebAuthn Level 3. Support depends on three layers: authenticator, OS, browser [F, sources below].
- Chrome: the most mature; Safari: unstable, a March 2026 WebKit bug about hmac-secret for USB/NFC keys and earlier a lack of PRF in the cross-device QR flow; Firefox: meta bug open, not functional [F-search, the sources are trackers, so accuracy is medium]. Windows Hello: hmac-secret added by the Feb 2026 update (24H2 build 26100.7840+, 25H2 26200.7840+), not present before [F-search, single source].
- Risk of loss: the PRF secret is bound to the passkey; loss/deletion of the passkey = loss of the key. An independent recovery (seed phrase) is needed. Passkey sync (iCloud/Google) means the secret is available to the account's cloud provider [O/U].
- Practice: PRF as an optional "second factor / unlock" for key wrapping, not the only path.
- Sources: https://www.corbado.com/blog/passkeys-prf-webauthn ; https://developers.yubico.com/WebAuthn/Concepts/PRF_Extension/Developers_Guide_to_PRF.html ; https://bugs.webkit.org/show_bug.cgi?id=311099 ; https://bugzilla.mozilla.org/show_bug.cgi?id=1863819

### 1.4 What exactly sits behind the port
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
  biometricGatedRelease: boolean;   // the key is not released without OS-level biometrics
  survivesReinstall: boolean;
  exportable: boolean;
}
export interface SecretVault {
  capabilities(): Promise<VaultCapabilities>;
  put(id: string, secret: Uint8Array, opts: { requireUserPresence?: boolean; deviceOnly?: boolean }): Promise<void>;
  get(id: string, opts?: { prompt?: string; signal?: AbortSignal }): Promise<Uint8Array>; // may throw UserCancelled | Locked | Invalidated
  delete(id: string): Promise<void>;
}
```
Rules: (a) the core receives capabilities and may refuse (e.g. a policy "do not create a mainnet wallet when tier=degraded"); (b) the secret as a Uint8Array with zeroize after use (there are no guarantees in JS, [O] state this honestly in the docs); (c) password encryption on top of the OS store on desktop Win/Linux (defence in depth).
Adapters: native-ios-android (expo-secure-store; RN-keychain if ACL/StrongBox fine points are needed), electron-main (safeStorage + @napi-rs/keyring as an option; a file with the encrypted blob in userData), tauri (Rust keyring command), web (WebCrypto+IDB, opt. PRF).
Mobile choice: [O] expo-secure-store is enough if the project is on Expo (maintained by the Expo team, monthly releases). react-native-keychain - if ACCESS_CONTROL flags/biometry-only/no Expo are needed; MetaMask mobile and Rainbow use exactly it (v10.0.0 with a patch / 10.0.0) [F package.json]. MMKV does NOT store secrets (settings, cache).

## 2. Biometrics / user presence
| Platform | API | What it actually guarantees |
|---|---|---|
| iOS/Android | expo-local-authentication 58.0.3 (2026-12-10): hasHardwareAsync, isEnrolledAsync, getEnrolledLevelAsync (NONE/SECRET/BIOMETRIC_WEAK/BIOMETRIC_STRONG), authenticateAsync{biometricsSecurityLevel:'weak'\|'strong', disableDeviceFallback} [F] | the result {success} is a boolean UI gate; the JS can be substituted on a compromised (rooted/hooked) device. There is no cryptographic binding. Android: 'weak' by default includes Class 2 (camera face unlock) [F] -> set 'strong' for a wallet |
| iOS/Android (binding to the key) | expo-secure-store requireAuthentication=true; RN-keychain accessControl | the key is released by the OS only after biometrics; iOS: prompt on read/update, not on creation; changing biometrics invalidates keys (Android) [F] |
| Expo Go | requireAuthentication does not work when biometrics is available (no NSFaceIDUsageDescription) [F] -> use a dev build |
| Electron macOS | systemPreferences.canPromptTouchID()/promptTouchID(reason) - macOS only, Promise<void> [F] | UI gate, not bound to the key. Crypto-bound variant: a Keychain item with an ACL (needs a native module, third-party) [U] |
| Electron Windows | the Electron docs do not mention Windows Hello [F]. Options: a native addon (WinRT UserConsentVerifier / KeyCredentialManager) [U], or a WebAuthn platform authenticator from the renderer (navigator.credentials, Windows Hello as a passkey) | KeyCredentialManager gives TPM-bound keys [U] |
| Electron Linux | no standard (fprintd/polkit) | consider it unavailable |
| Tauri mobile | @tauri-apps/plugin-biometric 2.5.0 (2026-10-14): checkStatus, authenticate(reason,{allowDeviceCredential,...}); platforms iOS/Android, desktop "?" [F]. There is biometric_cipher, not in default permissions [F] | as expo-local-authentication |
| Web | WebAuthn user verification (platform authenticator: Touch ID, Windows Hello, Android) via @simplewebauthn/browser | strongest of all: signing a challenge with the authenticator's key; but unlocking a local key needs PRF (otherwise it is only a server's UI gate, and a self-custody wallet has no server) |
Port:
```ts
export interface UserPresence {
  availability(): Promise<{ method: 'biometric-strong'|'biometric-weak'|'device-credential'|'none'; boundToKey: boolean }>;
  verify(reason: string): Promise<'ok'|'cancelled'|'failed'|'unavailable'>; // UI gate only
}
```
Important: sign transactions through vault.get(..., {requireUserPresence}) where boundToKey=true; verify() separately - only for a UX gate (e.g. to show the balance).
A biometric prompt is a non-strict gate, so limit the trust: [O] do not treat it as a replacement for a PIN/password for large amounts.

## 3. QR scanning and generation
### 3.1 Scanning
| Library | Stars | Release | Platforms | Notes |
|---|---|---|---|---|
| expo-camera (CameraView onBarcodeScanned, launchScanner) | expo 54162 | 58.0.15, 2026-12-12 | iOS, Android, Web | barcode props supported on Android/iOS/Web; launchScanner: Android - Google code scanner, iOS - DataScannerViewController (iOS 16+) [F]. Android engine is ML Kit [F]. The web engine is not named in the docs [U] |
| react-native-vision-camera (margelo) | 9691 | 5.2.5, 2026-11-25 | iOS, Android | more powerful (frame processors), v5 is a new major; Rainbow is on 4.7.3 [F]. Needed only for complex cases (animated QR/UR fragments) [O] |
| BarcodeDetector API | - | Experimental, not Baseline, secure context [F MDN] | Chromium (Android/partly desktop) [U exact matrix] | feature-detect + polyfill |
| barcode-detector (Sec-ant) | 250 | 3.2.6, 2026-12-11 | web | BarcodeDetector polyfill on top of zxing-wasm; MIT [F] |
| zxing-wasm | - | 3.1.9, 2026-12-11 | web | WASM, active |
| @zxing/library | 2953 | 0.23.0, 2026-04-29 | web | JS port, less active |
| jsQR (cozmo) | 4056 | 1.4.0, 2025-11-13 (repo push 2026-05) | web | pure JS, QR only, slower/less robust |
| qr-scanner (nimiq) | 2905 | 1.4.2, 2022-11-23 (push 2024-03) | web | effectively abandoned, do not take [F dates] |
Electron: camera via getUserMedia in the renderer; main must set setPermissionRequestHandler (otherwise Electron automatically grants ALL requests [F security doc]) and on macOS call systemPreferences.askForMediaAccess('camera') (macOS only [F]); getMediaAccessStatus on Win/mac. NSCameraUsageDescription in Info.plist is needed [U].
Tauri: mobile - @tauri-apps/plugin-barcode-scanner 2.5.3 (iOS/Android; desktop "?") [F]; desktop - getUserMedia in the WebView (WKWebView/WebView2/WebKitGTK: behavior differs, the camera on Linux WebKitGTK is unstable [U]).
Recommendation [O]: mobile - expo-camera; web/Electron/Tauri desktop - a single web adapter: barcode-detector (polyfill, zxing-wasm under the hood) on top of getUserMedia. Do not use qr-scanner.
### 3.2 Generation
| Package | Stars | Release | Platform |
|---|---|---|---|
| qrcode (node-qrcode) | 8196 | 1.5.4, 2025-11-13 (push 2024-08) | web/Node (canvas/SVG/string) |
| react-native-qrcode-svg | n/a | 6.3.59, 2026-12-10 | RN (needs react-native-svg) |
Port `QrEncoder.encode(data, {ecc}) -> SvgString | ModuleMatrix`; better to have a pure function "data -> module matrix" and render SVG ourselves on each platform (fewer dependencies, no canvas). [O]
For large payloads (PSBT-like/signatures) - animated QR (UR/BC-UR) [U, out of scope].
Risk: QR/deeplink as an address substitution vector -> always show the full address/amount for confirmation; the scanner returns only a string, parsing and validation are in the core.

## 4. Clipboard, screenshot, app lock
### 4.1 Clipboard
- Web: navigator.clipboard.writeText only in a secure context, may reject with NotAllowedError [F MDN]. There is no auto-clear/expiry API [F: the docs do not mention one; not disproved]. The clipboard can be overwritten via a timer, but: user activation is needed, the page must be focused, and the user's other data may be wiped [O]. Honestly: no guarantee.
- iOS: expo-clipboard 58.0.4; since iOS 16 there is a system prompt "paste from other app" on read; iOS 14+ shows an access banner [U]; UIPasteboard.setItems(options: expirationDate, localOnly) gives expiry and disables Universal Clipboard - but expo-clipboard does not expose it in its public API [U: check]. A small native module or an RN library is needed [U].
- Android: Android 13+ allows marking ClipDescription EXTRA_IS_SENSITIVE (hides the preview); Android 12+ notifies about clipboard reads [U]. expo-clipboard does not expose this [U].
- Electron: clipboard.writeText in main/renderer; auto-clear via setTimeout + content comparison (clear only if the clipboard still equals our value). Clipboard managers/Windows clipboard history (Win+V) will keep a copy [U/O]. Windows has the format ExcludeClipboardContentFromMonitorProcessing (CF) [U] - native code is needed.
- Tauri: @tauri-apps/plugin-clipboard-manager 2.5.0, all 5 platforms [F]; do auto-clear ourselves.
- Opinion: do not copy the seed/private key to the clipboard at all; an address is fine.
```ts
export interface ClipboardGuard {
  copy(text: string, o?: { sensitive?: boolean; clearAfterMs?: number }): Promise<{ autoClearGuaranteed: boolean }>;
}
```
### 4.2 Screenshot / screen capture
| Platform | Mechanism | What is real | Source |
|---|---|---|---|
| Android | expo-screen-capture 58.0.6: preventScreenCaptureAsync -> FLAG_SECURE; hides the preview in recents | blocks screenshots, recording, mirroring (Cast), does not protect against root/a phone camera | [F docs.expo.dev] |
| iOS | the same API: blocks screenshots (iOS 13+) and recording (iOS 11+), but the app-switcher/background snapshot is NOT covered - enableAppSwitcherProtectionAsync (blur) is needed [F]. The screenshot is technically taken by the OS, the protection is a trick with a secure text field [U], regressions on new iOS are possible | [F] |
| Third-party | react-native-capture-protection 2.4.3 (2026-10-24) | equivalent + events [U details] | npm |
| Electron | win.setContentProtection(true): Windows - WDA_EXCLUDEFROMCAPTURE (Win10 2004+, otherwise a black window; takes effect from the next composition; the protection also applies in an RDP session); macOS - NSWindowSharingNone, BUT "newer Mac applications that use ScreenCaptureKit will capture your window despite setContentProtection(true)" [F electronjs.org] | on macOS the protection is unreliable according to the documentation | [F] |
| Tauri desktop | there is no single cross-platform window API [U: tao/wry has set_content_protected - check] | | |
| Web | no API. Screenshot/recording/screen-share cannot be forbidden | - | [O] |
- Background blur / app lock: RN - listen to AppState (inactive/background) and show an opaque overlay; on iOS the blur is needed before the snapshot (inactive), on Android - FLAG_SECURE. Electron - blur/minimize/lock-screen events via powerMonitor ('lock-screen', 'suspend') [U] -> lock the vault. Web - visibilitychange + idle timer. Implement as an `AppLifecycle` port (events: backgrounded/locked/idle) and a lock policy in the core (clearing decrypted keys from memory).
```ts
export interface ScreenGuard { enable(): Promise<{ effective: 'full'|'partial'|'none' }>; disable(): Promise<void>; }
export interface AppLifecycle { onEvent(cb: (e: 'background'|'foreground'|'screen-locked'|'idle') => void): () => void; }
```
## 5. Deep links / URI schemes
| Platform | Mechanism | Notes |
|---|---|---|
| Expo | expo-linking 58.0.17 (2026-12-18): scheme + Universal Links (iOS) / App Links (Android); expo-router on top | a custom scheme (myapp://) can be intercepted by another application; for secure links use https Universal/App Links with assetlinks/apple-app-site-association [U generally accepted] |
| Electron | app.setAsDefaultProtocolClient + the open-url event (mac) / second-instance argv (Win/Linux) [U] | a single instance (requestSingleInstanceLock), URL validation in main, do not pass a raw string to the renderer |
| Tauri | @tauri-apps/plugin-deep-link 2.6.3 (2026-10-28), all 5 platforms [F] | on Windows/Linux in dev the scheme is not registered without a bundle [U] |
| Web | protocol handler (navigator.registerProtocolHandler, restrictions), ordinary URL parameters, Web3 standards | |
Security: any deep link/QR is untrusted input; parse it in the core with a strict parser (BIP21-like/custom), NEVER perform a signature from a link without a confirmation screen with the full address and amount; do not accept a callback URL with secrets.
```ts
export interface DeepLinks { initial(): Promise<string|null>; subscribe(cb:(url:string)=>void): ()=>void; }
```
## 6. "Platform adapters behind ports" architecture in wallets
- MetaMask (MetaMask/core, MetaMask/metamask-extension 13310 stars, mobile 3097 [F gh]): KeyringController accepts an `Encryptor` interface (in core/packages/keyring-controller/src/KeyringController.ts: "An encryptor interface that supports encrypting and decrypting...", generic EncryptionKey = ... | CryptoKey) [F gh code search]. The implementation is @metamask/browser-passworder 6.0.0 (PBKDF2+AES-GCM, encrypted vault; mobile also uses browser-passworder ^6.0.0 in package.json [F]). Extension: an encrypted vault in storage.local, while the key/decrypted state is held in memory (storage.session: cleared on unload/restart [F Chrome docs]) [U: exact vault/session details in the current version]. Mobile: react-native-keychain 10.0.0 (patch), react-native-mmkv ^3.2.0, expo-screen-capture 57.0.3 (patch) [F package.json]. => Conclusion: the core is shared, platform storage/encryptor are injected.
- Rainbow (4401 stars, GPL-3.0 - code cannot be copied without GPL compatibility) [F gh]: react-native-keychain 10.0.0, react-native-mmkv 4.1.2, vision-camera 4.7.3, own fork of react-native-aes-crypto [F package.json]. There is no web version of the seed (the extension is separate) [U].
- Uniswap wallet: the Uniswap/wallet repo is archived (640, 2023-12), the code is now in the Uniswap/interface monorepo (5542 stars, push 2026-11-24) together with the extension (migration to WXT [U, mirror]) [F gh]; mobile seed: AES-GCM with a key from the password via Argon2 (2023 blog, for iOS) [F search, Uniswap blog]. The storage mechanism in the extension could not be confirmed [U].
- Trust Wallet Core (trustwallet/wallet-core, 3607, Apache-2.0, push 2026-12-17) [F]: a cross-platform C++ core (addresses, signing, HD) with Swift/Kotlin/WASM bindings; does NOT store secrets per platform - storage is in the applications. [U details] Suitable as a reference for the "pure core / platform" boundary.
- Extensions/web: none of them has hardware storage, they rely on password + KDF + memory; this is an accepted industry trade-off [O].
- For Qaspa (PQ keys, large signatures): the SecretVault port must store an arbitrary blob (32-64 byte seed + metadata), not just a "secp256k1 private key"; derive PQ keys from the seed in the core, do not store large keys in Keychain (size limits: Expo does not limit, but native platforms may reject large values [F]).

## 7. Electron: process isolation (mandatory minimum)
From the official security checklist [F electronjs.org/docs/latest/tutorial/security]: contextIsolation (default since v12), sandbox for all renderers, nodeIntegration=false, verify the sender of EVERY IPC message, CSP (script-src 'self'), custom setPermissionRequestHandler (otherwise all requests are auto-approved).
Recommended shape [O]: secrets and signing ONLY in main (or a utility process), the renderer gets narrow IPC methods through the preload contextBridge (e.g. `wallet.sign(txDraftId)` with confirmation in a main window, not `getSeed()`). No raw ipcRenderer in window. Load only the local bundle, forbid navigation/window.open (setWindowOpenHandler, will-navigate), fuses (RunAsNode off, EnableNodeCliInspectArguments off, OnlyLoadAppFromAsar) [U fuse details]. Call safeStorage only in main [F].
Tauri [O]: the core in Rust commands, JS gets capabilities/permissions (allowlist), CSP; the plus - no Node in the UI process, the minus - the WebView differs across OSes (WebKitGTK/WebView2/WKWebView), there is no biometrics/scanner on desktop.
CVE/incidents: I did not do a systematic search of NVD/GHSA [U]. Known: keytar is archived without a successor [F]; Electron regularly gets security advisories - keep the version in the supported line (currently 45.x [F npm]); Cointelegraph: BitsLab/ScaleBit reported a Uniswap Wallet vulnerability (physical access -> seed), not independently confirmed [F-search, weak source]. I recommend running `npm audit`/OSV on the chosen packages as a separate task.

## 8. Final matrix: what each platform can guarantee
Legend: Y = yes, P = partial/depends, N = no.
| Property | iOS/Android (Expo) | Electron mac | Electron Win | Electron Linux | Tauri desktop | Web / PWA | Browser extension |
|---|---|---|---|---|---|---|---|
| Key in hardware/OS storage | Y (SE/TEE) | P (Keychain, without SE) | P (DPAPI, without TPM) | P (if there is a secret service) | P (keyring) | N | N |
| Protection from other applications of the same user | Y | P (Keychain prompt) | N | P | P | N | P |
| Biometrics bound to the key | Y | N (UI gate only) [U native ACL possible] | N/P (Hello via addon) | N | N (mobile Y) | P (PRF) | P (PRF in an extension is unstable [U]) |
| Screenshot/recording block | Y Android; P iOS | P (ScreenCaptureKit bypasses it) | Y (Win10 2004+) | N | P [U] | N | N |
| Clipboard auto-clear | P (native code needed) | P | P | P | P | P (best effort) | P |
| Protection from XSS/malicious JS in the UI | P (no browser origin, but a JS bundle) | P (main isolation) | P | P | P (Rust core) | N | P |
| Data survival on reinstall | P (iOS yes, Android no) | Y (if the file in userData remains) | same | same | same | N (site data clearing) | N (extension removal) |
What a web wallet CANNOT guarantee (honestly): hardware storage of the seed; protection from XSS and supply-chain compromise of dependencies (any JS in the origin can call sign through a non-extractable key); protection from malicious browser extensions with rights to the page; a ban on screenshots/recording; reliable clipboard clearing; memory zeroization (GC, strings are immutable); robust biometrics (PRF - uneven support, loss of the passkey = loss of the key without recovery); durability of storage (the browser/user may clear IndexedDB, WebKit ITP may purge data on inactivity [U]); authenticity verification of the loaded code (SRI/signed releases/a mirror are needed, otherwise the server = substitution point). Recommendation [O]: a web version with an explicit "password-wrapped" tier, amount limits/a "watch-only + signing by an external device" mode as the main secure scenario.

## 9. Recommended set (brief, [O])
- Mobile: expo-secure-store (+ requireAuthentication) / expo-local-authentication ('strong') / expo-camera / expo-screen-capture / expo-clipboard / expo-linking. MMKV (latest 4.3.2) only for non-secret data.
- Electron: safeStorage in main (+ forbid on basic_text, + password wrapping), a narrow contextBridge API, getUserMedia + barcode-detector, setContentProtection (with the macOS caveat), deep links through main.
- Tauri: consider it as a possible second desktop option (smaller surface), but there is no ready desktop keychain/biometric/camera; it will need Rust glue.
- Web: WebCrypto+IDB + KDF (Argon2id WASM or PBKDF2 with a high iteration count), PRF optional, barcode-detector.
- Ports: SecretVault, UserPresence, QrScanner, QrEncoder, ClipboardGuard, ScreenGuard, AppLifecycle, DeepLinks, each with `capabilities()` (so that UI/policy honestly show the achieved tier).

## Unverified / gaps
BarcodeDetector matrix per browser; Tauri content-protection API; iOS/Android clipboard expiry in expo-clipboard; PBKDF2 iteration count in browser-passworder; vault storage in the Uniswap extension; Windows Hello addons for Electron; a formal CVE search.
