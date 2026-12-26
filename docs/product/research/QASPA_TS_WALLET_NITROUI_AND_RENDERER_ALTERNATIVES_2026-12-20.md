# NitroUI and alternative renderers

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# NitroUI: what it is and whether to take it instead of React Native (2026-12-19)

## Conclusion
Stay on React Native + Expo (+ react-native-web, Electron for desktop). NitroUI is currently a 3-month-old alpha project, iOS and Android only, without web and desktop, without production cases in primary sources. It is noticeably interesting as a direction, but not as a base for a wallet for years. The review point is 2027 H2.

## FACTS (verified against primary sources as of 2026-12-19)

### What NitroUI is
- Repository https://github.com/margelo/nitro-ui. Description: "Build native iOS and Android apps with React and TypeScript." MIT license, created 2026-09-16, 1883 stars, 76 forks, 569 open issues/PRs. Website https://nitro-ui.com ("Copyright 2026 Margelo & Callstack").
- Mobile, not desktop. Targets in the site's schema.org: `runtimePlatform: ["iOS","Android"]`. Installation: iOS needs an Apple Silicon Mac + Xcode 27, iOS 16+; Android API 26+ (docs/content/docs/installation.mdx).
- It is NOT React Native. The Unistyles README verbatim: "Margelo's React framework that is not React Native". React is used as a UI description language (hooks, state), but the renderer is its own: real UIKit and Android views, synchronously on the main thread; JS (Hermes) executes on the main thread next to the native views. Layout: Lynx Starlight by default or Yoga. There is no Fabric/shadow tree (Unistyles: "NitroUI has no shadow tree"). No CNG: the ios/android folders are in git. JS runtime is Hermes, the core is precompiled into Static Hermes.
- Languages: TypeScript, Swift, Kotlin, C++ (website). Native modules: Nitro v1 (Swift/Kotlin through typed bindings).
- Versions: nitro-ui-renderer / create-nitro-ui / nitro-ui-cli 0.6.1 on npm (first publication 2026-12-01, update 2026-12-11). GitHub releases v0.2.1 (2026-12-01) -> v0.6.1 (2026-12-11): 6 releases in 10 days. Unistyles port: "NitroUI itself is in alpha and changes often. It works with NitroUI 0.4.x."
- Maintainers (contributors): mrousavy (345 commits), hannojg (277), DaveyEke, lauridskern, patrickkabwe, riteshshukla04, kirillzyusko and others. Organization: Margelo (authors of Nitro Modules, VisionCamera, MMKV, quick-crypto; in the org also Callstack as a partner on the site).
- Production users: I found none in the README/site/docs. The migration doc says only "teams often get a first working build in a few hours" and "teams we've heard from tell us their apps feel better" - without names. Consider production cases unconfirmed.

### Relation to Nitro Modules
- Nitro Modules (https://github.com/margelo/nitro, 2034 stars, MIT, `react-native-nitro-modules` 0.37.2 on npm, updated 2026-12-19) is a layer of native modules/JSI bindings, works under React Native. NitroUI uses Nitro (v1) as the way to call Swift/Kotlin, but replaces the whole RN render stack. I.e. Nitro Modules works both in RN and in NitroUI; NitroUI is a separate framework on top of Nitro, not part of RN.
- Margelo libraries already declare dual support: react-native-graph ("for React Native and NitroUI"), nitro-sqlite ("for NitroUI & React Native"), react-native-quick-crypto v2 (@next) for NitroUI (docs/runtime.mdx; NitroUI has no built-in `crypto`).

### Does it replace RN
- Positioning: an alternative to RN, not a layer on top. There is a guide and an agent skill "migrate-from-react-native": JSX is ported to `nitro-ui-renderer` (`layout` instead of `style`), navigation has to be rewritten to NitroUI navigation, Skia drawing to `nitro-ui-tgfx`, native RN libraries have to be replaced with NitroUI packages or wrapped in Nitro modules. That is, the RN library ecosystem (Expo modules, navigation, etc.) is not reused directly.
- Roadmap (from open issues, not from an official document; I did not find an official roadmap): web - issue/PR #1111 "feat(web): support web" open since 2026-12-04 (contributor artus9033, not merged; DOM + WASM layout); OTA #1159/#1101; WebView #1292; layout animations #1047; Svelte #906, SolidJS #917 - requests. Desktop: a third-party fork https://github.com/imranbarbhuiya/nitro-ui-desktop (19 stars, created 2026-12-04, "Run NitroUI apps on macOS with native AppKit views"), not Margelo. No Windows/Linux desktop found.
- Known open bugs: for example #920 (iOS transform animations), #1476 (Android window).

### Unistyles and NitroUI
- jpudysz/react-native-unistyles (2986 stars, push 2026-12-18, latest 3.9.1 from 2026-12-08). PR #1406 "feat: add support for Nitro UI" and #1407 were merged 2026-12-07. The port is a separate `unistyles` package (TS only, without the C++ core) in `packages/nitro-ui`, status alpha; the RN version `react-native-unistyles` stays in the same repo and keeps releasing (the README separates "Unistyles for NitroUI (alpha)" and the main package). The author, jpudysz, according to your information works at Margelo.
- What this means: primary sources do NOT show abandonment of the RN version. The risk is real but indirect: the maintainer's (a Margelo employee's) focus may shift to NitroUI. This is my conclusion, not a fact.

### Alternatives (GitHub API data 2026-12-19)
| Project | Stars | License | Release | Platforms |
|---|---|---|---|---|
| React Native | 127k | MIT | 0.89.1 | iOS/Android (+web via RNW, desktop via third parties) |
| Expo | 54k | MIT | SDK 58 (expo 58.1.4) | iOS/Android/web |
| Lynx (ByteDance, lynx-family/lynx) | 15.3k | Apache-2.0 | 4.3.0 (2026-12-14) | iOS/Android/web, desktop limited |
| Valdi (Snap) | 16.4k | MIT | 1.0.0 (2026-11-30) | iOS/Android/macOS, TSX -> native views |
| Flutter | 182k | BSD-3 | stable | iOS/Android/web/desktop, own Skia/Impeller renderer |
| Compose Multiplatform (JetBrains) | 19.5k | Apache-2.0 | stable for iOS/Android/desktop, web beta | Kotlin |
| react-native-skia | 8.8k | MIT | 2.x | a drawing library inside RN, not a framework |
| Zed (GPUI) | 97k | NOASSERTION | - | Rust, GPUI is not positioned as a stable public UI framework |
(Lynx/Valdi descriptions: Lynx "Empower the Web community and invite more to build across platforms"; Valdi "cross-platform UI framework that delivers native performance". I did not check the depth of maturity of Lynx/Valdi/Compose web, only metadata.)

## MY OPINION (not facts)

### Comparison for a wallet (web + iOS/Android + Electron, years, plugin/slot UI, Rust signing core, security-first)
- RN + Expo: the most mature ecosystem, Rust core via uniffi/Nitro/JSI, web via react-native-web or a separate Next/Vite with shared TS, Electron with shared React code (web UI layer). Risk: complexity of the New Architecture, dependence on Expo/Meta, but support and hiring are the best. Suits plugin/slot UI (JS composition, dynamic slots). Recommended.
- NitroUI: plus - native lists/input, architecturally cleaner. Minuses for us: 0.x alpha with a release every 1-2 days, breaking changes, no web/desktop (while for us web and Electron are mandatory), requires Xcode 27 and a narrow build environment (Apple Silicon, Bun), the RN ecosystem (WalletConnect, hardware wallets, biometrics, camera/QR - partly via Margelo libraries) does not carry over, no confirmed production. For a wallet this is an unacceptable supply chain and audit risk. A watch point is possible: if 1.0, web/desktop and 2-3 public production apps come out.
- Lynx/Valdi: interesting (corporate backing by ByteDance/Snap), but both have a small ecosystem of components and tools for crypto wallets; Valdi has only just released 1.0, Lynx is web-first. We do not take them as a base; we watch.
- Flutter / Compose Multiplatform: mature, one codebase for all platforms including desktop; but own renderer (custom accessibility and input security require attention), a different language (Dart/Kotlin), loss of shared TS with web and of plugin/slot UI in JS. Rational only if React is abandoned.
- react-native-skia: not an alternative but a tool for graphics (charts, animations) inside RN.
- GPUI-like: Rust UI without a mature mobile path, no.

### Practical steps
1. Keep the wallet's UI layer separate from rendering: business logic, state, plugin contracts in pure TS + a Rust core behind a narrow interface (uniffi/Nitro-like). This lowers the cost of a future renderer change to NitroUI/another.
2. Write native modules as Nitro modules (they work in RN, and potentially in NitroUI) - a cheap option.
3. For styles, do not tie tightly to the Unistyles C++ core; consider that there is a replacement (RN StyleSheet / a separate token layer). Watch react-native-unistyles 3.x releases.
4. Review: in 6-9 months check - NitroUI >= 1.0, web merged (#1111), at least two public production apps, an independent security audit.

## Sources
- https://github.com/margelo/nitro-ui , https://nitro-ui.com
- docs: .../margelo/nitro-ui/docs/content/docs/{installation,index,migrate-from-react-native,runtime}.mdx
- https://github.com/margelo/nitro-ui/issues/1111 , /pull/1007
- https://github.com/jpudysz/react-native-unistyles (README, PR #1406, #1407, packages/nitro-ui/README.md)
- https://github.com/margelo/nitro , npm: nitro-ui-renderer, react-native-nitro-modules, react-native-unistyles
- https://github.com/imranbarbhuiya/nitro-ui-desktop
- https://github.com/lynx-family/lynx , https://github.com/Snapchat/Valdi
- Not verified: independent production reports, Margelo's internal roadmap, actual operation of NitroUI on a device, maturity of web in Lynx/Compose.
