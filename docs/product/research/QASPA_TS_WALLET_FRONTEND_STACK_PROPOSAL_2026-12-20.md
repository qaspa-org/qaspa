# Frontend stack proposal for the TS wallet, with critic findings and open doubts (20 Dec 2026)

Status: assistant proposal, NOT an owner decision. Written to be handed to other reviewers. Section "Open questions and doubts" is deliberately unfiltered: it lists what the author is unsure about, including after the independent critique. Supporting reports are in this directory (see README index).

---

# Proposal: Qaspa wallet frontend stack for web, mobile and desktop (draft for a critic, 2026-12-20)

Status: the assistant's proposal, not confirmed by the owner. All report links: directory /private/tmp/claude-501/-Users-belief-dev-projects-qaspa/faedb808-20c0-4cb0-8990-8a32ec1f434a/scratchpad/research/ (t3.md, cross-platform.md, critical-t3-electron-rnweb.md, wallet-native.md, styling-deep.md, nitroui.md, spike-shell.md, spike-wasm-pq.md, spike-ffi.md, mobile-signing-bridge.md, plugin-order-registry-isolation.md, slots-frameworks-ordering-critique.md).

## Owner decisions (fixed)
TypeScript; web + React Native mobile + Electron desktop; maximum shared code without duplication; Tauri excluded; we do not take NitroUI (research conclusion); the Flutter wallet is frozen; signing and keys only in the Rust core; plugins and live updates only for UI; mobile live updates disabled by a flag; critical screens (send confirmation, backup, mnemonic) are not replaced.

## Proposal
1. **Platforms.** iOS and Android: Expo (SDK 58: RN 0.88, Expo Router 58). Web: static export of the same Expo application through react-native-web 0.21. Desktop: Electron, the window loads the web export via a custom protocol `app://` (spike: Expo Router works without changes, reload on a deep route works).
2. **Shared UI.** One set of screens and primitives on RN components (View/Text/Pressable) for all platforms; only the rich widgets (Select/Combobox/Dialog/rich input) differ by platform, in `.web.tsx` and `.native.tsx` files. Reference: Bluesky (~5% of lines in platform files out of ~300k, one code on iOS, Android, web).
3. **Platform capabilities through ports**, injected at runtime rather than through `.electron.tsx` files: SecretVault, UserPresence, QrScanner, QrEncoder, ClipboardGuard, ScreenGuard, AppLifecycle, DeepLinks; each has `capabilities()` with an honest protection level. Implementations: mobile expo-secure-store (or react-native-keychain), expo-local-authentication (strong), expo-camera; web WebCrypto non-extractable + IndexedDB (+WebAuthn PRF optionally), barcode-detector; Electron safeStorage in the main process via preload/contextBridge (contextIsolation, sandbox, sender check, CSP), secrets only in main.
4. **Core.** A headless package in pure TS (controllers and state, without React), ports as interfaces, thin React bindings. Contracts and client-runtime are shared (as in T3 Code and Ledger).
5. **Signing (Rust).** Web: wasm in a worker (spike: ML-DSA-44 sign ~1 ms median, wasm 136 KB after wasm-opt). Electron: napi in main/UtilityProcess (the key is not in the renderer). Mobile: a native module in Rust (Hermes WebAssembly is not production-ready) through uniffi-bindgen-react-native with an opaque handle (spike on emulators: build for ios, ios-sim, android arm64 passed, KAT on the Android emulator passed, ubrn 0.31.0-8 prerelease); fallback path Expo Modules API + classic UniFFI. BLOCKER: in the Rust crate `PaymentKey::generate/sign` are gated by `require_signing_platform` (linux x86_64 only) because of an unqualified RNG and the unaudited ml-dsa 0.1.2 (D05); other platforms need an owner decision and qualification.
6. **Styles.** Tokens in TS as the single source of truth, generation of formats when needed. Styles on RN StyleSheet through an own thin theme/breakpoint layer (`useStyles`/theme) on top of react-native-web; accelerator candidate Unistyles 3 behind this layer (risk: one maintainer, frequent breaking minor releases, a port to NitroUI in the repo), react-strict-dom/StyleX not yet (0.0.55, few commits, native not ready). Important: StyleX on web with a shared RN UI would duplicate the primitive layer, so we do not take it while the UI is shared.
7. **Web widgets.** Headless Base UI (React) behind an own wrapper in `.web.tsx` (as in the spike and in T3 on web), the option to switch to Zag/Ark is preserved by the wrapper. Web only, not needed on native.
8. **Navigation and routing.** Expo Router (file-based) for all platforms, on Electron through `app://` with a fallback to index.html for paths without an extension.
9. **TypeScript.** Expo SDK 58 pins TS 6.0.3, the organization rule requires TS >= 7.0.2. Spike: `tsc --noEmit` on 7.1.2 passed; risk: typescript-eslint peer dependency < 6.1.0, `expo doctor` complains. A decision is needed.
10. **Plugins/slots.** See the SPI handoff: typed points, `grouped` order with `placement`, ContributionGuard, invariants outside points. Live updates: the LMU browser adapter on web and Electron, mobile disabled by a flag.
11. **Not taken:** Tauri, NitroUI (alpha, no web/desktop), React Native Windows/macOS (no Linux, Expo desktop not supported), Lynx/Valdi (small ecosystem), react-strict-dom now, NativeWind v5 (RC), Panda/StyleX as a basis (web-only), Expo DOM components for critical screens.

## What the spikes confirmed
Expo Router under `app://` in Electron; the web export builds in 6.5 s, JS ~394 KB gzip; axe on /send without violations; Base UI Select works from the keyboard; vault through contextBridge and safeStorage on macOS; ~72% of the application code (without Electron; corrected, earlier ~85%, see amendment 3 below) is shared on a small slice.

## What is NOT confirmed / open
The iOS build fails on Xcode 26.3 (Expo 58 requires 26.4+, macOS 26.2 needed; a 2-line patch was found, the result on the simulator is not confirmed); Android in the Expo application was not launched; CSP without `unsafe-inline` for react-native-web (there were 3 style-src-elem violations); the Linux branch of safeStorage (getSelectedStorageBackend); real protocol registration and cold start deep link; signing speed on a real phone; Hermes WebAssembly in Expo; the amount of shared code on a real product; a11y on native; Expo desktop specifics (Linux/Windows); Electron packaging and signing, fuses; the platform RNG gate.

## Alternatives considered
(a) shared logic and separate UI per platform (like T3 Code, Ledger): more reliable for a native look, but ~25-40k lines of UI instead of ~12-20k; (b) web-only PWA plus wrappers: for a demo.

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
