# Spike: Expo, RN-web and Electron shell

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Spike: one Expo app (web + native) + Electron wrapper, 2026-12-20

Code: /private/tmp/claude-501/-Users-belief-dev-projects-qaspa/faedb808-20c0-4cb0-8990-8a32ec1f434a/scratchpad/spike-shell
Screenshots: .../spike-shell/shots/ (electron-send, electron-settings-reload, web-send-desktop, web-send-phone, web-select-open)
Check scripts: apps/desktop/e2e.mjs (Electron), apps/desktop/web-check.mjs (axe, tab, sizes), apps/desktop/dev-check.mjs (dev server).
The Qaspa repository and GitHub were not touched.

## Versions (actually installed, all stable)
- Node 26.11.0, pnpm 12.30.1 (the system pnpm via corepack was broken: no pnpm.cjs; installed locally via npm)
- expo 58.1.4, expo-router 58.1.1, react 19.3.0, react-native 0.88.2, react-native-web 0.21.4
  - Important: `expo install --fix` rolled RN/RNW/React back below latest (latest on npm: RN 0.89.1, RNW 0.22.0). Expo SDK 58 pins its own versions. Follow the SDK pins, not latest.
- typescript: app ~6.0.3 (Expo SDK 58 pin), desktop/packages 7.1.2. TS 7 is NOT applied in the Expo app (the SDK pins 6.0.3), I did not check whether it breaks.
- electron 45.8.2, @base-ui/react 1.10.0, playwright 1.66.1, @axe-core/playwright 4.14.1, expo-secure-store 58.0.4
- Xcode 26.3, CocoaPods 1.16.2, iOS runtime 26.3

## What was done (minimal real slice)
- packages/core: pure TS controller of the send form (reducer + validate + subscribe), 54 lines, 0 framework imports.
- packages/ports: SecretVault, QrScanner (with capabilities()), DeepLinkSource, 18 lines.
- packages/ui: Text/Stack/Button/Input (StyleSheet + tokens.ts), useIsDesktop (breakpoint 900), Select split into Select.web.tsx (Base UI Select) / Select.native.tsx (Modal + Pressable), 115 lines.
- apps/app: Expo Router, routes /send, /settings, Shell (side navigation on desktop, bottom tab bar on phone), adapters vault.web.ts (Electron bridge or "unavailable") and vault.native.ts (expo-secure-store).
- apps/desktop: Electron main + preload (contextIsolation, sandbox, nodeIntegration=false), app://qaspa/ protocol with fallback to index.html, qaspa:// deep link, vault on safeStorage.

## LOC (non-empty TS/TSX lines)
| package | LOC |
|---|---|
| core | 54 |
| ports | 18 |
| ui | 115 (of which platform Select.web 30 + Select.native 35 + d.ts 2) |
| app (app/ + src/) | 66 + 46 = 112 (platform vault.web 9 + vault.native 8) |
| desktop (main+preload) | 140 |

Share of common code: core+ports+ui (without Select platform)+app screens ≈ 54+18+48+112-17 ≈ 215 of ~480 -> common, platform-independent code (screens, UI primitives, logic) is about 72% of the app code without Electron (corrected: 215 of 299 lines = 54+18+115+112; this previously said ~85% and «of ~480», which is wrong); all the code that runs on both web and native is one. Platform-specific: Select (65 lines, 2 files), vault (17 lines, 2 files), Electron shell (140 lines, desktop only). The estimate is rough; on such a small slice the percentages are weakly indicative.

## What worked (verified)
1. `expo export -p web` (output single): successful, ~6.5 s (cold). pnpm isolated node-linker + workspace packages work without hoisting workarounds; Metro picked up the monorepo by itself.
2. JS size of the web export: raw 1 494 273 B, gzip 393 598 B (~384 KB). Of this, entry 1.14 MB raw / 301 KB gz, common 342 KB raw / 88 KB gz. This includes Expo Router, React Navigation, Reanimated, Base UI. I did no tree-shaking tuning and no lazy-split.
3. Web dev (`expo start --web`): first load ~10 s, 0 console errors/warnings during interaction (Select, input, submit).
4. Electron via Playwright `_electron`: the window loads as `app://qaspa/send`; clicking Settings, then `page.reload()` on `app://qaspa/settings` stays on the route and renders (history routing works, fallback to index.html). 0 console errors/warnings before my negative probes.
5. Expo Router under app://: works. Absolute paths `/_expo/static/...` resolve because the host `app://qaspa/` is standard (standard+secure). No separate baseUrl was needed.
6. Vault: safeStorage on macOS: backend "keychain", encrypted blob in vault.json (the value is not in plaintext), roundtrip set/get = ok. `getSelectedStorageBackend()` is called only on Linux (the API is unavailable on macOS/Windows), for basic_text/unknown on Linux the vault is marked unavailable. The Linux branch is NOT verified (no Linux host).
7. Deep link: the second-instance logic (`second-instance` argv, `open-url` on macOS) was verified by emulation via `app.emit('second-instance', ...)`: `qaspa://send?to=...` -> route `/send?to=...`, the Recipient field is filled. Invalid links (`qaspa://evil/..`, `to=<script>`) are dropped/sanitised (main gives the renderer only the path, never the URL). NOT verified: real protocol registration in the OS (clicking qaspa:// in a browser/`open qaspa://`), cold start with an argument, Windows/Linux.
8. Isolation: in the page `require` is undefined, `process` exists only as a Metro polyfill (`process.env`), the bridge = exactly `vault{capabilities,set,get,delete}` and `onDeepLink`. IPC accepts only from frames with app://qaspa; keys are validated by regexp, value size is limited. External navigation (`location.href='https://example.com'`) is blocked (will-navigate), window.open is forbidden, permission requests are forbidden. Path traversal (`/..%2f..%2fdesktop/package.json`) -> 404; a missing asset with an extension -> 404 (fallback only for paths without an extension).
9. Accessibility (web, Chromium, axe on /send, desktop viewport): 0 violations. Tab order: Send (link), Settings (link), Recipient, Amount, Asset (combobox), Send button, then out to body (noscript text) and around again. Select (Base UI): opening, ArrowDown+Enter selection from the keyboard, role=option work.
10. Native JS: `expo export -p ios` builds a Hermes bundle (2.5 MB .hbc) without errors, that is, `.native.tsx` resolves and the whole TS part is valid. This is NOT a run on a simulator.

## What broke / pitfalls
- **iOS: the native build did not pass** (Xcode 26.3, I created the iPhone 17 / iOS 26.3 simulator myself). `expo run:ios` (2 attempts) fails while compiling Pod `expo-modules-jsi` 58.0.24: `JavaScriptObject.swift:946:36: error: sending 'slot' risks causing data races` (Swift 6 strict concurrency). The attempted workaround via SWIFT_VERSION=5 for the target in the Podfile did not help (the error is in a separate xcframework build step). I did not dig further. Conclusion: **native runtime (iOS) is NOT confirmed**; the cause is compatibility of Expo SDK 58 modules with this Xcode, not my code (but it is also not proven that my code has no errors). Android: `adb` not found, no emulator (only an sdk without emulator), I did not try. The simulator was deleted after the attempts.
- Version drift: in packages/ui I initially installed react 19.3.1/RN 0.89.1/RNW 0.22.0 (latest), the app uses the SDK pins (19.3.0/0.88.2/0.21.4) -> node_modules/.pnpm held two copies of React/RN. Fixed by aligning devDependencies. Lesson: in UI packages react/react-native only as peerDependencies, versions are set by the app (SDK).
- pnpm 12 blocks postinstall: the Electron binary is not downloaded, a manual `node node_modules/electron/install.js` is needed (or explicit permission for scripts).
- The system pnpm/corepack and `tsc7` on this machine are broken (`/Users/belief/.local/share/tsc7/...` not found). I used local ones.
- TS: `moduleResolution: node10` is removed in TS 7 (error TS5108). Platform files (`Select.web.tsx` + `Select.native.tsx`) are not visible to tsc without `Select.d.ts` in the package or `moduleSuffixes` in the consumer. I did both.
- `URL.origin` for the custom scheme app:// in Node = "null": checking the IPC sender by origin at first rejected all calls ("untrusted sender"). protocol+host must be compared. A typical trap.
- RN-web: `keyboardType="decimal-pad"` gives `inputmode=decimal`, but `autocapitalize` stays "sentences" on Amount, and `autocomplete=on` on Recipient (autoComplete="off"/autoCapitalize must be set explicitly for sensitive fields). I got no RN-web deprecation warnings in the console.
- CSP: RN-web injects `<style>` at runtime, so `style-src 'unsafe-inline'` is needed (scripts can be kept at `script-src 'self'`). This is a deliberate relaxation.
- Expo SDK 58 pins TS 6.0.3, i.e. fast TS 7 cannot yet be enabled on app.

## Time spent (approximate, an estimate and not a measurement)
- Monorepo + dependencies + app/ui/core/ports code: ~15 min (1 run of tsc errors due to a zsh glob in `pnpm add @spike/*@workspace:*`)
- Electron main/preload + debugging IPC origin: ~10 min
- Playwright (Electron, web, axe), installing chromium (~103 MB): ~12 min
- iOS: pods + 2 builds + diagnostics: ~25 min, negative result
- Measured: web export 6.5 s, dev first load 10 s, Electron download ~53 s, pod install+build up to the error ~6-7 min.

## Conclusions
- The scheme "one Expo app (RNW) + Electron loads the static export over app://" is viable: Router, reload, deep link, vault via contextBridge work, a11y is clean, console is clean.
- The split into platform files is noticeable only where different libraries are really needed (Select, vault); common code predominates.
- Risk number one: the native side (Xcode 26.3 + Expo SDK 58 build did not build), not confirmed. I recommend repeating on an Xcode compatible with SDK 58, or waiting for a patch version of expo-modules-jsi, before deciding on "one code base for native".

## Security (caveats)
- This is a spike, not an audit. Electron is not packaged or signed; fuses were not configured; `setAsDefaultProtocolClient` in dev mode does not guarantee real OS registration.
- safeStorage on macOS: the key is in Keychain, not hardware-backed (`hardwareBacked:false`); on Linux with basic_text the vault is disabled; any code running in our app:// origin can get access to the vault (XSS in web code = access to vault.get). CSP with style 'unsafe-inline' and RN-web dependencies increase the surface. A wallet needs: user confirmation/biometrics for operations, not keeping the seed accessible as plaintext through get, signing and fuses.
- Deep link: data from qaspa:// comes from any site/application; main passes only an allow-list of paths and validates `to` by regexp, but user confirmation of sending is mandatory (in the spike this is just form prefill).
- Not verified: webview/iframe, auto-update, ASAR integrity, signing/notarisation, Windows/Linux behaviour of the protocol and safeStorage.
