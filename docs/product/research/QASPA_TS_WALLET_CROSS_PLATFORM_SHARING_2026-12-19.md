# Cross-platform architecture of Qaspa Wallet: web + iOS/Android + desktop (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. See section 9 (not verified).

Method: numbers were obtained with `gh api` / `npm view` 2026-12-19; documentation was read via WebFetch/WebSearch. Marked: **[Fact]** (source given), **[Opinion]** (my assessment), **[Not verified]**.
Limitation: not all items were checked in depth; what was NOT checked is noted separately (section 9).

## 0. Short conclusion

No framework gives "one UI on 5 platforms without duplication" at production quality for a wallet. Real teams (Uniswap, Ledger, Bitwarden, MetaMask, Rainbow) share **logic, types, design tokens, crypto core**, while the **View layer** is shared at most between mobile and web (and only partly) or not shared at all. Desktop everywhere = Electron (or Tauri), a shell around the web client.

Recommendation [Opinion]: **Architecture A = headless core (TS + Rust core) + two UI clients: Expo/RN (iOS/Android) and Web (Vite/React) with an Electron shell for desktop; tokens and primitives are shared through token code generation.** This is what Uniswap/Bitwarden/Ledger arrived at, and it does not depend on the fate of RN desktop.

## 1. Summary numbers (gh/npm, 2026-12-19)

| Project | Stars | Last push | Version / release |
|---|---|---|---|
| expo/expo | 54 162 | 2026-12-19 | expo 58.1.4 (npm), expo-router 58.1.1 |
| react-native (npm) | - | - | 0.89.1 (2026-12-16) |
| react-native-web | 22 198 | 2026-12-18 | 0.22.0 (npm, 2026-12-14) |
| microsoft/react-native-windows | 17 399 | 2026-12-19 | 0.85.4 (RN 0.85 "current", 0.84, 0.83 are supported) |
| microsoft/react-native-macos | 4 404 | 2026-12-14 | 0.83.2 (npm); latest tag 0.81.13 |
| Shopify RN Skia | 8 813 | 2026-12-12 | 2.14.0 (@shopify), 3.14.0 (react-native-skia) |
| electron/electron | 124 407 | 2026-12-19 | v45.8.2 |
| tauri-apps/tauri | 113 852 | 2026-12-19 | stable 2.x (@tauri-apps/api 2.13.0); there is v3.0.0-alpha.x |
| ionic-team/capacitor | 17 311 | 2026-12-18 | 9.2.0 |
| blackboardsh/electrobun | 13 153 | 2026-12-19 | v2.0.8 (2026-12-01) |
| lynx-family/lynx | 15 328 | 2026-12-19 | 4.3.0; @lynx-js/react 0.130.1 |
| Snapchat/Valdi | 16 391 | 2026-12-19 | 1.0.0 (2026-11-30) |
| facebook/react-strict-dom | 3 580 | 2026-11-16 | 0.0.55 (last publish 2026-01-09) |
| meta/stylex | 10 558 | 2026-12-16 | - |
| tamagui/tamagui | 14 342 | 2026-12-13 | 3.3.3 (2026-11-17) |
| nandorojo/solito | 4 096 | 2026-09-10 | 5.0.0 (2025-10-21) |
| TanStack/router | 15 471 | 2026-12-19 | 1.171.0 |
| remix-run/react-router | 56 673 | 2026-12-18 | 7.18.1 (used by Uniswap) |
| mozilla/uniffi-rs | 5 246 | 2026-12-18 | - |
| jhugman/uniffi-bindgen-react-native | 582 | 2026-12-08 | 0.31.0-8 (pre-1.0, still 0.x) |
| margelo/nitro | 2 034 | 2026-12-19 | react-native-nitro-modules 0.37.2 |
| wasm-bindgen | 9 246 | 2026-12-19 | - |
| pmndrs/zustand / xstate | 59 136 / 30 669 | active | - |

Observations [Fact]: react-strict-dom is still 0.0.x (>1 year without stabilization); Solito has not been updated since 2025-10 (push 2026-09); RN-macOS lags: as of April 2026 RN 0.85.1 vs RNW 0.82.3 vs RNmacOS 0.81.7 (App.js Conf 2026 slides, [speakerdeck.com/shirakaba/expo-on-desktop](https://speakerdeck.com/shirakaba/expo-on-desktop)); now RNW 0.85.4 has caught up, react-native-macos 0.83.2 with RN 0.89 - a lag of ~6 minor versions.

## 2. Approaches item by item

### 2.1 Expo universal + react-native-web + Expo Router (+ Electron)
- Shared: 100% of screens/navigation/styles on iOS/Android/web. Expo Router 58: async routes on web are enabled, data loaders / SSR left unstable ([expo.dev/blog/expo-router-sdk-58-even-more-native](https://expo.dev/blog/expo-router-sdk-58-even-more-native)). That post says nothing about desktop.
- Duplicated: everything where RN primitives are poor on the web (rich tables, hover, a11y nuances, SEO landing pages), native modules (secure storage, biometrics) - web analogues are needed.
- Desktop: **there is no official Electron support in Expo** [Fact: search found none; @expo/electron-adapter is experimental, not updated for current versions - not fully verified]. Manual scheme: `expo export -p web` (static) and loading into Electron.
  - `file://` is not suitable: Electron itself writes that a non-standard scheme (like file) "can not recognize relative URLs"; Expo Router uses the history API and absolute paths `/_expo/...`. Solution: custom scheme `app://` via `protocol.registerSchemesAsPrivileged({standard, secure, supportFetchAPI})` + `protocol.handle` with SPA fallback to index.html ([electronjs.org/docs/latest/api/protocol](https://www.electronjs.org/docs/latest/api/protocol)). Or hash routing (Expo Router has no built-in one - [Not verified]).
  - Deep links: `app.setAsDefaultProtocolClient('qaspa')` + `second-instance`/`open-url` -> `router.push`. Works, but handling differs across the 3 OSes (Windows/Linux: argv; macOS: open-url) - ~100-200 lines of code.
- Maturity: mobile/web - high (Uniswap mobile on Expo 57). Desktop layer - self-assembled.
- Risk: the Metro web bundle is heavier than Vite; react-native-web 0.22 - one core maintainer (necolas), bus factor risk [Opinion].
- Forecast: will survive on mobile/web for years; desktop - depends on you.

### 2.2 Solito / Expo Router vs TanStack Router / React Router with shared screens
- Solito 5.0.0 (2025-10): a shared navigation layer over Next.js+RN; **a wallet does not need Next.js** (the app needs no SSR), activity is low [Fact: push 2026-09-10]. For us - an extra dependency [Opinion].
- The Uniswap pattern [Fact, repo Uniswap/interface]: web = Vite 8 + **react-router 7.18** + react-native-web 0.19.13; mobile = **React Navigation** (7.x), not Expo Router; `apps/mobile` on `expo 57.0.2`/RN 0.86. That is, navigation is NOT shared, screens/features are shared through packages. This is an honest compromise.
- TanStack Router (15k stars, type-safe): suitable for the web/Electron client; for RN there is only experimental use [Not verified].
- Conclusion [Opinion]: shared "screen components" without navigation inside, routing - thin per-platform adapters (a `useNavigation()` interface in core).

### 2.3 React Native Windows / macOS / Skia desktop / Linux
- RNW (Microsoft): 17.4k stars, 0.85.4 supports RN 0.85/0.84/0.83; used by Microsoft itself (Outlook, Teams, Xbox Store and others - per the App.js slides, not verified against a primary source). Lags ~4 versions behind RN latest.
- react-native-macos: 0.83.2 with RN 0.89; small community.
- Expo desktop: **not supported** [Fact, App.js 2026 slides]: `expo prebuild`, `expo run` macOS, `eas build/submit/update` for desktop - unsupported; of 69 Expo iOS modules only 24 work on macOS; there is a community project expo-desktop (not upstream).
- Linux: **no** RN support [Fact: neither in the slides nor in the Lynx/Valdi README]. There are community experiments (react-native-gtk etc.) - [Not verified], do not consider them as a production base.
- Skia desktop: RN Skia draws a canvas, but it is not a UI framework for buttons/forms/a11y.
- Risk for a wallet: a11y, IME, secure input, auto-update/signing (MSIX, notarization) - all by hand; community and packages (RN Directory) are small. Three different native projects (win/mac/linux none) -> Linux would still have to be covered by a web shell = **stack duplication**.
- Conclusion [Opinion]: do not take it as the desktop basis; revisit once upstream expo-desktop is mature.

### 2.4 Tauri 2 / Capacitor / Electron / Electrobun / Lynx / Valdi
- **Electron** 45.8.2, 124k stars: the same Chromium on 3 OSes, predictable, mature auto-update; heavy (~100+ MB). Production: Ledger Live Desktop, Bitwarden Desktop, MetaMask? (extension, not Electron). Confirmed in the repos: Ledger Live desktop - Electron, Bitwarden desktop - Electron + Rust `desktop_native` (napi) [Fact].
- **Tauri 2** 113k stars: stable 2.x; mobile exists, but the team itself: "overpromised mobile as first class citizen... not all of our desktop features and plugins are ported or available on mobile" ([v2.tauri.app/blog/tauri-2-0-0-release-candidate](https://v2.tauri.app/blog/tauri-2-0-0-release-candidate/)). System WebView: WebKitGTK on Linux / WKWebView / WebView2 - **different engines**, Linux in particular is a problem (WebKitGTK; WebAssembly/crypto.subtle/perf differ) [Opinion, common knowledge]. Plus: Rust backend = the signing core natively without wasm. Tauri v3 in alpha. For a wallet with WASM in a WebView - risk of differing performance/behaviour.
- **Capacitor 9.2** (17k): a web app in a WebView on iOS/Android; plug-ins for biometrics/secure storage exist. For desktop - a community Electron plugin (not Ionic-supported) [Not verified]. UI nativeness is weak; for a financial app UX is below RN.
- **Electrobun 2.0.8** (13k): Bun + system WebView, young (>=1 year?) [Not verified]; too early for a wallet.
- **Lynx 4.3.0** (ByteDance, 15k): "native rendering on Android, iOS and Web, or pixel-perfect ... via custom renderer"; Lynx Explorer runs on Android/iOS/Harmony/Windows/macOS ([README](https://github.com/lynx-family/lynx)). CSS-like, React API (ReactLynx). Small ecosystem, production mostly at ByteDance. Risk: governed by one company, no crypto packages.
- **Valdi 1.0.0** (Snap, 16k): TS -> native views on iOS/Android/macOS; web in beta; "8 years in production at Snap"; requires a Bazel-like build/`valdi` CLI; Linux/Windows - absent from the platform badge [Fact: README].
- Flutter/Compose Multiplatform/Kotlin - briefly: a single UI on all 5 platforms really exists (Flutter: iOS/Android/web/win/mac/linux), but it is not TypeScript - contradicts the TS monorepo condition; Rust WASM core via flutter_rust_bridge. [Opinion] only as a backup option.

### 2.5 react-strict-dom / StyleX / Expo DOM components
- RSD 0.0.55: Meta, goal - a DOM-like API (`html.div`, StyleX) for web+RN. [Fact] version 0.0.x for >1 year already, last publish 2026-01; no reports of large third-party production uses [Not verified]. Choosing it as a foundation for many years is **risky**.
- StyleX (10.5k, Meta) - mature atomic styling for web; for RN - via RSD. Tokens: `defineVars` - maps well onto design tokens.
- **Expo DOM components** (`'use dom'`): web code in a WebView on native, as is on web. Limitations [Fact, docs.expo.dev/guides/dom-components]: only serializable props, asynchronous bridge, no SSR, no `children`, no native views inside, slower than Hermes. **For a wallet: acceptable for rare "heavy" screens (charts, dApp browser), but NOT for the main UI/seed entry/signing** - a separate JS context = a larger attack surface [Opinion].

### 2.6 Tamagui universal
- 3.3.3 (2026-11), 14k stars; the compiler statically extracts styles for web, tokens/themes are first-class. Was the basis of Uniswap [known from past versions; now Uniswap's `apps/mobile/package.json` uses `uniwind 1.7.0` (Tailwind for RN), and packages/ui contains no Tamagui - see section 3; [Opinion]: Uniswap migrated away from Tamagui, the reason was not checked in the repo].
- Pros: tokens+themes+adaptivity. Cons: concentrated in one maintainer (Nate Weaver), complex compiler/config, breaking changes between versions, desktop - only via web.
- Conclusion: do not take it as the *only* support; if taken - only for the token/theme layer with a fallback exit.

### 2.7 Headless architecture + platform extensions
- Idea: packages `core` (domain, state machines XState/zustand-vanilla, use-cases, ports/interfaces: Storage, Keystore, Biometrics, Network), `ui-tokens` (tokens -> CSS vars + RN theme via Style Dictionary), `ui-primitives` (Button/Text/Stack with one contract, 2 implementations), `apps/web`, `apps/mobile`, `apps/desktop`.
- Extensions `.native.tsx/.web.tsx/.electron.tsx`: Metro supports `.ios/.android/.native/.web` out of the box; Vite - through the resolver `resolve.extensions` (one can set `['.web.tsx', '.tsx', ...]`), Electron renderer = web + `.electron.tsx` as a separate extensions list in a second config. Works, but [Opinion]: a "diamond" of file extensions hides platform code - for a crypto wallet **explicit ports (DI)** are better for everything key-related, and extensions - only for presentation.
- Plugins/slots: slots = typed extension points (`registerSlot('home.widgets', Component)`), contract in `core`, rendering per-platform. Dynamic loading of third-party plugin code on mobile (iOS App Store) is restricted: JS OTA is allowed only as part of your own app, foreign executable code is a risk under Apple rules and for security [Opinion; check guidelines 2.5.2]. Realistic: plugins = declarative manifests + modules baked in at build time; third-party code only in web/extension in a sandbox iframe/worker.
- Risk: discipline of boundaries (`dependency-cruiser`, as in Rainbow/ Bitwarden - Rainbow has `.dependency-cruiser.cjs` at its root) [Fact].

### 2.8 Rust core: WASM / UniFFI / napi
- A single Rust crate (signing, PQ crypto, transaction serialization) + 3 bindings:
  - **Web/Electron renderer:** wasm-bindgen (9.2k, mature). Constant-time/side-channel in WASM: no guarantees, memory is accessible to JS; for keys it is better to keep signing in Electron main (napi) or a separate Worker [Opinion].
  - **RN:** uniffi-bindgen-react-native 0.31.0-8 (582 stars, **pre-1.0, one main maintainer**, JSI + TurboModule, can also generate a wasm-bindgen crate: "you annotate your Rust once, and build for Android, iOS, the Web, and Node.js" - README). Alternative: **react-native-nitro-modules 0.37.2** (Margelo, 2k stars, C++/Swift/Kotlin, very active) - write the thin C ABI layer over Rust yourself; Uniswap uses Nitro for `hashcash-native` [Fact: packages/hashcash-native/nitro.json].
  - **Electron:** napi-rs (Bitwarden: `apps/desktop/desktop_native/napi`, `core`, `biometric`, `secure_memory` [Fact]) or the same WASM.
  - **Tauri:** native.
- Maturity: wasm-bindgen and napi-rs - production; UniFFI-rs (Mozilla, 5.2k, used in Firefox mobile) - mature for Swift/Kotlin; **the UniFFI->RN path is the least mature** link. Insurance: a stable C-like core API (few functions, bytes in/out), so the binding can be replaced without touching the core.
- A pre-1.0 package with one maintainer in the wallet signing chain is **the main technological risk** of this section.

## 3. How real wallets do it (repos, facts from gh api)

| Project | Repo | Structure | What is shared | What is duplicated / desktop |
|---|---|---|---|---|
| Uniswap | [Uniswap/interface](https://github.com/Uniswap/interface) (formerly universe; 5.5k stars) | `apps/{web,mobile,extension}`, `packages/{ui,uniswap,wallet,utilities,cryptography,...}`; Nx, bun | web: Vite 8 + react-router 7 + react-native-web 0.19.13; mobile: Expo 57 / RN 0.86 + React Navigation 7 + uniwind + Nitro; extension: WXT 0.20 | Navigation and shell are each their own; no desktop app (web + extension + mobile). Shared: UI package, wallet logic, API, i18n |
| Rainbow | [rainbow-me/rainbow](https://github.com/rainbow-me/rainbow) | One RN repo (RN 0.81, Expo 54 in dependencies), `rock.config.mjs` | mobile only (in this repo) | web/extension - separate repos [not verified] |
| MetaMask | [metamask-mobile](https://github.com/MetaMask/metamask-mobile) (3k), [metamask-extension](https://github.com/MetaMask/metamask-extension) (13k), [MetaMask/core](https://github.com/MetaMask/core) | **Three repos**; shared logic is moved into `@metamask/*` packages (core) | Controllers (headless!), snaps, keyring | UI is completely different (RN vs React DOM); mobile on Expo ^57 / RN 0.86.3 with patches. No desktop app |
| Ledger Live | [LedgerHQ/ledger-live](https://github.com/LedgerHQ/ledger-live) | `apps/ledger-live-desktop` (Electron), `apps/ledger-live-mobile` (RN+Expo), `libs/ledger-live-common`, `libs/ui` (+ coin-modules, live-signer-*) | Logic (`ledger-live-common`), types, coin modules, device stack (DMK) | Two UI layers: desktop React DOM, mobile RN; shared `libs/ui` with react/native/web subfolders. Desktop = Electron |
| Bitwarden | [bitwarden/clients](https://github.com/bitwarden/clients) (14k) | `apps/{web,desktop,browser,cli}`, `libs/{common,ui,vault,key-management,...}`; Angular + Electron, Rust `desktop_native` (napi) | Angular components `libs/angular`, `libs/ui`, key-management, state | Mobile is a separate native app (another repo), not a TS monorepo. Desktop = Electron + Rust |
| Phantom, Notion | - | closed source; did not check public architecture | - | [Not verified] |

Conclusion [Opinion]: there is not a single large wallet that runs **one UI codebase on web+mobile+desktop through RN desktop**. The only "shared mobile+web UI" is Uniswap (react-native-web), and even it keeps separate navigation and shell.

## 4. Three best architectures for Qaspa

Ratings: 🎯 confidence, 🛡️ reliability, 🧠 complexity; size - order of magnitude for the first working version.

### A (Recommended): Headless core + Expo mobile + Vite web + Electron desktop, Rust core
🎯 8   🛡️ 8   🧠 6   ~8-14k lines of infrastructure/shared packages (without screens)
- `packages/core` (TS, framework-free, XState/zustand-vanilla, ports), `packages/crypto-core` (Rust) with three bindings (wasm-bindgen for web; napi-rs in Electron main; uniffi-bindgen-react-native or a Nitro wrapper for RN), `packages/tokens` (Style Dictionary -> CSS vars + RN theme), `packages/ui` (primitives + 2 implementations, `.web/.native`), `apps/{mobile (Expo), web (Vite+React Router/TanStack), desktop (Electron loads the web build via the app:// protocol + preload)}`. Screens: shared "screen" components on primitives from `packages/ui`, if the primitives give parity; otherwise per-platform screens over shared controllers.
- Pros: the Uniswap/Ledger/Bitwarden path; desktop is the same on three OSes (Chromium); no dependency on RN desktop; keys in Electron main/Rust.
- Cons: Electron is heavy; UI primitives will have to be maintained in two implementations; web and mobile screens are not 100% shared.
- Duplication: UI primitives (2 implementations), navigation shell, key storage (Keychain/Keystore vs OS keychain via napi vs WebCrypto/IndexedDB).

### B: Expo universal (RN + react-native-web) for mobile+web, Electron wraps the web export
🎯 7   🛡️ 7   🧠 5   ~5-9k lines
- The highest share of shared UI (~80-90% of screens). Uniswap keeps a similar scheme (RNW), but with separate navigation.
- Pros: minimal screen duplication. Cons: web quality (a11y, hover, long tables), non-standard desktop layer (no Expo/Electron support), dependence on RNW/Expo Router for 5+ years, heavy Metro web bundle, every RN upgrade hits both web and desktop.
- Suits the case where the priority is speed of delivery and a single team.

### C: React Native Desktop (RNW + RN-macOS) + Expo + web, Linux via web/Electron
🎯 4   🛡️ 4   🧠 8   ~10-18k lines
- Maximum "nativeness", but no Linux, Expo desktop is not supported, version lag, few packages. Needs its own prebuild/CI/sign infrastructure. For a wallet, where reliability and audit matter more, I do not recommend it as a base.

Rejected: Tauri mobile as a basis (the team itself admits mobile is unfinished), Lynx/Valdi (exactly one main owner, little crypto ecosystem; Valdi without Windows/Linux), Electrobun (young), Capacitor (UX).
Tauri as a *desktop* shell instead of Electron is a valid substitute in A (🎯 6): Rust directly, small size, but different WebViews per OS, especially Linux.

## 5. List of risks (descending)

1. UniFFI->RN (0.x, one maintainer) in the signing chain; mitigate with a narrow core C API and vector tests across wasm/napi/RN (the same KAT vectors).
2. The WASM/JS environment gives no zeroize/constant-time guarantees; for keys - an isolated process/Worker, keys outside the JS heap where possible.
3. PQ signatures (large keys/signatures, possibly heavy): performance in WASM and on weak phones - a benchmark is needed before choosing (no data).
4. Dependence on RN major upgrades (RN 0.86->0.89 over ~months per npm; patches at MetaMask/Uniswap are huge - see patches in their package.json) - a constant operational burden.
5. Electron: size, Chromium updates (CVE cycle), signing/notarization/auto-update on 3 OSes; renderer security (contextIsolation, CSP, custom scheme).
6. Tamagui/Solito/RSD - single-vendor/low-activity risks; do not make them a load-bearing wall.
7. Third-party developer plugins in a wallet: executing foreign code on mobile - Apple/Google policy and security; restrict to declarative slots.
8. Monorepo boundary discipline (otherwise the `.web`/`.native` extensions turn into a sprawling dump): dependency-cruiser/Nx boundaries.
9. Deep links on 3 OSes + universal links (iOS/Android) + custom scheme in Electron - a separate test subsystem.

## 6. What is shared/what is duplicated (A)

- Shared 100%: domain, state machines, API clients, types, i18n, tokens, crypto core (Rust), test vectors, slot contract.
- Shared ~50-80%: UI screens on primitives.
- Always duplicated: native adapters (keystore, biometrics, push, camera/QR), navigation shell, build/release, a11y specifics.

## 7. What to check next (PoC over 1-2 weeks)

1. Rust core: `sign()` + KAT -> build wasm + napi + RN (UniFFI-RN vs Nitro) and compare time/size on PQ signatures.
2. Electron + custom scheme `app://` + deep link `qaspa://` on macOS/Windows/Linux with the web build.
3. Tokens: Style Dictionary -> CSS vars and RN theme; one component (Button) in both implementations + a visual test.
4. Slot contract `registerSlot` and dynamic manifests.

## 8. Separation of fact/opinion

Facts: the numbers in the table of section 1; the repo structures of section 3; quotes from Tauri, Electron protocol, Expo DOM, the App.js slides on Expo desktop; the Lynx/Valdi/UniFFI-RN README. Opinions: all recommendations, the 🎯🛡️🧠 ratings, judgments on maturity and risks.

## 9. What was NOT verified

- Phantom, Notion (closed source).
- Actual production use of react-strict-dom, Electrobun, @expo/electron-adapter.
- Linux variants of RN (community).
- The reason Uniswap left Tamagui (uniwind is visible in the repo, Tamagui not found in packages/ui - the migration is not confirmed by commits).
- Expo Router support in Electron with `app://` (works in theory, not run).
- Tauri mobile: readiness of secure-storage/biometric plugins.
- App Store/Play rules for a plugin model.

Sources: gh api (repos, releases, contents), npm view; [Tauri 2 RC](https://v2.tauri.app/blog/tauri-2-0-0-release-candidate/); [Expo Router SDK 58](https://expo.dev/blog/expo-router-sdk-58-even-more-native); [Expo DOM components](https://docs.expo.dev/guides/dom-components/); [Electron protocol](https://www.electronjs.org/docs/latest/api/protocol); [Expo on Desktop (App.js 2026)](https://speakerdeck.com/shirakaba/expo-on-desktop); [RNW docs](https://microsoft.github.io/react-native-windows/docs/supported-community-modules); README Lynx, Valdi, uniffi-bindgen-react-native, Nitro.
