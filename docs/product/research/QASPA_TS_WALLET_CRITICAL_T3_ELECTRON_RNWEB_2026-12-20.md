# Critical view: T3 Code, Electron and RN-web evidence

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Critical review: "shared logic, per-platform UI" and "Electron = web" (2026-12-19)

Labels: **[Fact]** (source/command given), **[Opinion]** mine, **[Not verified]**.
Previous reports: t3.md, cross-platform.md (same directory). Here, only what checks or complements them.

## 0. Short conclusion (honestly)

1. The thesis "Uniswap/Ledger/Bitwarden/MetaMask/T3 do it this way, so this is the right way" is **only partially confirmed**. Each has its own historical reason, and none has an experiment of the form "we tried a single UI and it lost". I did not find a single public postmortem "we abandoned RN-web because of X" from T3, Ledger, Bitwarden or MetaMask.
2. **T3 Code is a weak precedent for us**: young (created 2026-02-08), extremely fast, AI-assisted, does not handle money, and the mobile UI is deliberately built around UIKit/iOS 26 glass. Their duplicates are mostly a consequence of the order of appearance (web first, mobile attached 20 days later) and a bet on a "native look", not proof that a shared UI is impossible.
3. **The best real counterexample is Bluesky social-app**: one repository, one UI on iOS/Android/web via RN-web + Expo, platform-split files only ~5% of lines. Strong evidence that a shared mobile+web UI works in production. Caveat: it is a social network, not a wallet, and they have no desktop (web in the browser).
4. **Electron for a wallet works, but is not free**: security rests on configuration discipline (Ledger and Bitwarden have it, Exodus/Symbol/MyCrypto had RCEs). Tauri 2 looks technically more attractive for a Rust core (the core is native in the application process, mandatory signing of updates), but **I found no real major wallets on Tauri**, and system WebViews on Linux/old macOS are a real risk.
5. Recommendation (opinion): **do not choose "per-platform UI" by default**. Start with one shared mobile+web UI (Expo + RN-web, strictly following the Bluesky patterns), the Rust core separate, desktop = a shell around web. Make the Electron vs Tauri decision after two short spikes (section 6). Platform "seams" (secure storage, biometrics, signing, dialogs) go through interfaces, as at T3 (this they really do well).

---

## 1. Why T3 Code duplicates UI

### 1.1 Facts about the repository
- Created **2026-02-08**, 105 212 stars, 5 451 open issues as of 2026-12-19 (`gh api repos/pingdotgg/t3code`). That is, ~10 months of life.
- ~21 350 commits in 10 months (`gh api .../commits?per_page=1`, last page = 21350) - ~70 commits a day. Top contributors: juliusmarminge 7 210, t3dotgg 1 505, only21mil 1 267, saphid 1 205, ... (100+ contributors on the first page of the API).
- AI-assisted development is visible: AGENTS.md is written for agents, PR texts with `<!-- CURSOR_SUMMARY -->` (PR #123), `[codex]` titles (PR #2945). [Fact]
- Money and user secrets: no wallet/signing; storage of connection tokens (secure store) - yes, but no financial operations.

### 1.2 Chronology (gh search prs, 2026)
- 02-08 repository. The first UI is web+desktop (Electron loads web).
- **02-28 PR #123 "Add Expo mobile client and wire up dev:mobile workflow"** (juliusmarminge): a new `apps/mobile` on Expo + Uniwind, "connects directly to the T3 backend over WebSocket". That is, the mobile client appeared **20 days** after the start as a thin client to the server, not as a shared UI. [Fact]
- After that mobile grows into a separate product: now 546 tsx / 126k lines against web's 786 tsx / 269k lines (my `find|wc` over the clone).
- `apps/mobile-nitro` is **not a "second client by design" but a trial port**: the first line of the README is "T3 Code on Nitro UI (trial)... A trial port of the mobile client to Nitro UI 0.6.1, Margelo's Hermes renderer with UIKit/AndroidX hosts. React Native is not involved. The app reuses @t3tools/client-runtime unchanged." [Fact, apps/mobile-nitro/README.md]. That is, it is an experiment in replacing RN altogether; it shows that the shared logic layer (client-runtime) really did allow an alternative UI runtime to be put in without rewriting client logic - a strong argument for a headless core, but not for duplicated UI.

### 1.3 Documented reasons (what is in the repo)
- docs/internals/11_mobile-layout.md: a five-layer model, on iOS 26 columns are `UISplitViewController`, on Android/iPad 18-25 JS draws the same; "Platform splits live in layers 1, 2 and 4, as .ios and .android files". docs/12_mobile-navigation.md: forks of `react-native-screens`, UIKit constraints. [Fact]
- In AGENTS.md: "Web (React/Vite UI), desktop wraps it; mobile is React Native". About the choice "do not share UI" - **not a word**. A search of docs/AGENTS/README for "native feel/truly native/react-native-web" returned nothing. [Fact: grep]
- Theo (t3.gg) publicly: I found only a general statement about Expo ("ecosystem of tools on top of react native enabling us to not worry about the native part"), and a retelling (AI summary, secondary) "Expo vs no mobile app". **I did not find a primary statement of why the web and mobile UI are separate.** [Fact: search; not checked against video]. Issues about "react-native-web" in t3code are only markdown bugs on mobile, not an architecture discussion.

### 1.4 Verdict: deliberate architecture or accumulated debt?
[Opinion] A mix, tilted towards "consequence of history + choice of a native look":
- Deliberate: logic is shared intentionally (client-runtime, contracts, DI of platform services, lint/dependency-graph tests). The mobile UI is intentionally "as native as possible" (UIKit glass, native stack, native sheet/menu). Such a UI **cannot** be assembled from a DOM-like layer - their bet is incompatible with RN-web by definition.
- Historical/accidental: web appeared first as Tailwind/shadcn-like (base-ui); mobile was attached as a separate client; 45 components with the same names (RelativeTime, ProjectFavicon x3, request cards, etc.) look like copying, not necessity. Two token sets (index.css vs global.css) are a direct consequence of the absence of a shared token package, a cheap improvement they did not make (at 70 commits/day the cost of duplication is small for them: agents copy fast). This is the key hidden factor: **with AI-accelerated development, the price of duplication for T3 is lower than for a small team without such a flow.** [Opinion, indirectly confirmed by AGENTS.md and the PR style]

### 1.5 How much of T3's mobile UI could have been shared (estimate)
Method (rough, `grep` over apps/mobile/src, 546 non-test tsx):
- 234 files (43%) import native/platform packages (`@expo/ui`, react-native-screens, reanimated, gesture-handler, keyboard-controller, flash-list, @react-navigation, enriched-markdown, nitro, expo-audio/camera, blur/haptics/symbols).
- 74 `.ios.tsx`/`.android.tsx` files; 462 occurrences of `Platform.OS`.
- 218 files (40%) without third-party native dependencies (pure View/Text/Pressable + logic).
- Estimate [Opinion]: with a **strict-DOM/RN-web** approach without changing the mobile app's design, **~25-40% of the mobile code** is really shareable with web (those 218 "simple" files minus what is tied to mobile patterns: sheet/stack, gestures). With **the design changed to fit a shared UI** (giving up UIKit glass) - up to 60-70%. But T3's web (269k lines, shadcn/Tailwind, desktop-dense UI, panels, diffs) and mobile (columns, sheets, inspector) are **different products in information density**: that is why their natural overlap is low. For a wallet (simple forms, lists, signing) the overlap is higher. [Opinion]
- Conclusion: T3 does not show that "it cannot be done", it shows that "they do not need it, they have other priorities".

---

## 2. Electron "as web": what it really is

### 2.1 What is shared and what is not
Shared [Fact/opinion]: renderer = Chromium with the same React code. T3: `window.loadURL(applicationUrl)` - desktop is a shell (apps/desktop: main.ts, preload.ts, ipc/, updates/ electron-updater, ssh/, speech/).
NOT shared (what has to be written): main process, preload, IPC contracts, windows/menu/tray, deep links (macOS `open-url` vs Windows/Linux argv + `second-instance`), auto-update/signing/notarization, secret storage (`safeStorage`), a custom `app://` scheme instead of `file://` (otherwise relative paths/history API break; see cross-platform.md 2.1). Volume [Opinion]: a thin shell of ~1.5-3k lines + signing CI, but not zero.

### 2.2 Electron security model (from official documentation, 2026-12-19)
Quotes from [electronjs.org/docs/latest/tutorial/security](https://www.electronjs.org/docs/latest/tutorial/security):
- "Under no circumstances should you load and execute remote code with Node.js integration enabled."
- "You should enable the sandbox in all renderers." (disabling contextIsolation also disables the sandbox)
- "You should be validating the `sender` of **all** IPC messages by default."
- CSP "recommend that they be enabled by any website you load inside Electron."
Fuses ([tutorial/fuses](https://www.electronjs.org/docs/latest/tutorial/fuses)): `EnableEmbeddedAsarIntegrityValidation` (default **Disabled**, macOS/Windows only), `OnlyLoadAppFromAsar` (default Disabled), `RunAsNode` (default **Enabled**), `EnableNodeCliInspectArguments` (Enabled), `EnableNodeOptionsEnvironmentVariable` (Enabled). Consequence: **secure settings are not enabled by default** - they must be enabled explicitly and checked in CI. [Opinion]: for a wallet this is a mandatory checklist.
Real configs [Fact, gh code search]:
- Ledger Live Desktop `apps/ledger-live-desktop/src/main/window-lifecycle.ts`: `nodeIntegration: false, contextIsolation: true, sandbox: true`; comment "Change these three together: nodeIntegration alone also toggles the default sandbox, which strips Node from the preload" (LIVE-32057). For `<webview>` (Live Apps) it forcibly resets `nodeIntegration*` and enables `contextIsolation` (`webviewHandlers.helpers.ts`).
- Bitwarden desktop `apps/desktop/src/main/window.main.ts`: `nodeIntegration: false`, `contextIsolation: true`, preload.
- Ledger `libs/coin-modules/coin-zcash/src/network/ipc/main-host.ts`: a Rust `.node` addon is moved out into an **Electron UtilityProcess**: "Isolates the .node addon from renderer and main, so a Rust panic can't take either down" and "Unblocks turning nodeIntegration off". **Very relevant:** the "Rust napi in a utility process" pattern is a working path for a Rust core in Electron.
Incidents involving Electron wallets [Fact, search, verify against NVD]:
- Exodus CVE-2018-1000006: RCE via the protocol handler on Windows, CVSS 8.8 ([advisories.gitlab.com](https://advisories.gitlab.com/npm/electron/CVE-2018-1000006/)).
- Symbol desktop wallet: RCE because Node.js was enabled in the window + remote sites were loaded in "News" ([CertiK](https://www.certik.com/resources/blog/vulnerability-electron-based-application-malicious-code-execution)).
- MyCrypto: nodeIntegration=true found by an audit (same source).
- Mist: Cure53 report, critical RCEs, partly due to an outdated Chromium ([cure53.de](https://cure53.de/pentest-report_mist.pdf)).
- Dispute over the "runAsNode" CVE: Electron considers them overstated, "requires an attacker to already have access" ([electronjs.org/blog/statement-run-as-node-cves](https://electronjs.org/blog/statement-run-as-node-cves)), but recommends disabling the fuses.
The pattern in all incidents [Opinion]: **not a hole in Chromium, but configuration + loading remote/untrusted content + XSS that turns into RCE through Node.** For a wallet the protection is: no remote code in the signing window, static loading of the bundle from a signed asar, strict CSP, sandbox, sender validation, fuses.

### 2.3 Updates, size, memory
- Electron autoupdate (electron-updater/Squirrel): the signature depends on the OS signature (Authenticode/Developer ID); update signature verification on Linux is weak/absent by default (AppImage). [Not verified in this report, from general knowledge]
- Tauri updater: "needs a signature to verify that the update is from a trusted source. This cannot be disabled." Loss of the private key = existing installations cannot be updated ([v2.tauri.app/plugin/updater](https://v2.tauri.app/plugin/updater/)). [Fact] This is a plus by design (the signature is mandatory and independent of the OS) and an operational risk (the key).
- Size/memory: Electron brings its own Chromium (tens to hundreds of MB per installation, tens of MB of RAM per renderer process); Tauri uses the system WebView, the distributable is several times smaller. [Known, but the numbers were not measured in this run - **a spike is needed**, do not publish figures without a measurement.]
- Chromium is patched together with Electron updates (45.x as of 2026-12-19, cross-platform.md): a process of regular updates is needed (Chromium CVEs). With Tauri, WebView updates are the OS's job: WebView2 updates itself, WKWebView ships with the OS ("unsupported macOS versions do not receive WebKit updates"), WebKitGTK depends on the distribution ([webview-versions](https://v2.tauri.app/reference/webview-versions/)). This is not "worse" but it **moves control to the user/OS** - for a wallet we have to decide which WebView matrix we support and whether we block launch on an old WebKitGTK.

### 2.4 OS integration
Table [Opinion/general knowledge; verify details with a spike]:
- Keychain/secrets: Electron `safeStorage` (Keychain/DPAPI/libsecret) + Rust crates (Bitwarden: `desktop_native` biometric/secure_memory via napi - [Fact, cross-platform.md]); Tauri - Rust crates `keyring`/stronghold-like, natively.
- Biometrics: Electron `systemPreferences.promptTouchID` is macOS only; Windows Hello/Linux - via native addons (Bitwarden has them in Rust). Tauri - native Rust plugins (likewise to be written yourself).
- Deep links/tray/notifications: both can; Tauri has official plugins, Electron has them built in.
- Bottom line [Opinion]: in neither is biometrics cross-platform "out of the box"; the difference is where the code lives (Node addon vs Rust plugin).

### 2.5 Share of common code
- T3: desktop is a shell, desktop's own UI is ~0. [Fact]
- Ledger/Bitwarden: desktop Electron loads the same renderer code (Ledger has a React DOM UI separate from mobile; Bitwarden has Angular shared with web). [Fact, cross-platform.md]
- For our scheme (Expo web + Electron): desktop UI code = 100% of the web bundle; the shell is separate. What is shared with mobile = what RN-web and RN share (see section 3).

### 2.6 Desktop alternatives
- **Tauri 2** (113 852 stars, stable 2.x, cross-platform.md). Pros: the core is in Rust - the same language as the signing core; trust boundaries are documented ("Any code executed in the WebView has only access to exposed system resources via the well-defined IPC layer", [v2.tauri.app/security](https://v2.tauri.app/security/)); capabilities/scopes; **Isolation pattern** - an iframe layer that encrypts IPC with a runtime key and allows calls to be validated ([isolation](https://v2.tauri.app/concept/inter-process-communication/isolation/)), "designed mainly with development threats in mind" (that is, against supply-chain frontend dependencies, not against a compromised device). Cons: **three different engines** (WebView2/WKWebView/WebKitGTK); known wry/Tauri bugs (e.g. issue 9934: a macOS crash on reload during an async command) - [Fact, search]; no public audits on the security page ("doesn't mention any security audits" - by my reading of the page; **not checked** against the separate Ecosystem Security page).
- Real wallets on Tauri: **I found only small/unknown ones**: Zera Wallet v3 (Tauri 2 + React, Rust keystore "seed never touches JavaScript", author's blog), Vanta Desktop (Tauri 2.x, sidecar nodes) - neither is large [blogs daxblogv2.pages.dev]. `gh search repos "tauri wallet"`: at most 4 stars (ZCrypt etc.). **I found no major production wallets on Tauri**; from memory (not verified): Tauri is used by non-wallet applications. Kaspa wallets: `aspectron/kaspa-ng` (104 stars) - Rust egui, not Tauri/Electron; `[Not verified]` Kaspium/KasWare. So **there is no empirical base of "Tauri in a wallet with real capital"** - this is the main risk of choosing Tauri, not the technology.
- **PWA / installable web**: zero shell, but no access to the OS secret store/biometrics on desktop at Electron's level; WebAuthn/passkeys work in the browser. For a wallet, desktop as a PWA is possible as "level 0", not as a product for newcomers. [Opinion]
- **Electrobun** 2.0.8 (Bun + system WebView; cross-platform.md) and **Wails** (Go + WebView): younger/smaller ecosystem; for a wallet with a Rust core they give no advantages over Tauri. [Opinion, not checked more deeply]
- Capacitor desktop: community, not to be considered. [cross-platform.md]

### 2.7 Tauri vs Electron+napi for a Rust core (opinion)
- Tauri: the core is linked into the application process without an FFI bridge, Rust<->TS types via specta (tauri-specta etc. - [not verified]), smaller surface (no Node). 
- Electron+napi/UtilityProcess: Ledger and Bitwarden do exactly this in production - **maturity and hiring are higher**. The core in the same `.node` can be reused for Node tests/CLI.
- If the core is compiled to WASM for web anyway, desktop can use THE SAME WASM in the renderer, and "native Rust on desktop" is not mandatory. But constant-time/memory isolation in WASM is weaker (cross-platform.md 2.8).

---

## 3. RN-web: when it pays off and when it does not

### 3.1 Real data
- **Bluesky social-app** (shallow clone 2026-12-19, expo 58, RN 0.88.1, react-native-web ^0.21.4; repo created 2022-06-07, 18 456 stars):
  - `src/` 2 037 ts/tsx files (excluding tests), 1 372 tsx, ~300k lines.
  - Platform-split files: `.web.*` 106 files / 12 848 lines; `.native/.ios/.android` 29 files / 2 801 lines. In total ~**5.2% of lines** are in platform files (+ inline branching: `isWeb|isNative|Platform.OS` occurs 93 times in .ts/.tsx in src). [Fact, my command `find|xargs cat|wc`]
  - Structure: `App.tsx`/`App.web.tsx`, `src/alf` - a shared design framework (atoms, tokens, themes, `web()/native()/platform()` helpers for styles), `src/components` - platform-agnostic primitives (Button, Dialog, Menu...). AGENTS.md: Dialog = "Bottom sheet on native, modal on web", Menu = "Dropdown on web, bottom sheet dialog on native"; platform files by the rule "Component.web.tsx / .native.tsx" or `index.web.tsx/index.native.tsx` in a folder.
  - Native modules: `modules/` (Swift/Kotlin, ~11: bottom-sheet, gif-view, image-compressor, scroll-forwarder and others). Web is just an RN-web bundle served by a small Go service (`bskyweb`). There is no desktop application. [Fact]
  - Web specifics: the composer text input on web is TipTap (`TextInput.web.tsx`), on native the mattermost paste-input. [DeepWiki, secondary] That is, **rich input is the first thing that has to be split.**
- **Expensify New Expensify** (`Expensify/App`, 5 146 stars): RN 0.88.1 + react-native-web 0.21.4, rspack, a `Mobile-Expensify` submodule; a single iOS/Android/web codebase; desktop according to mirrored documentation is an Electron shell (`npm run desktop`) [**not checked against the primary source**: there is currently no desktop directory in the repo root, I did not examine the desktop architecture]. 
- **Uniswap** (cross-platform.md): web = Vite + react-router + react-native-web **0.19.13** (behind 0.22), mobile = RN/Expo + React Navigation; `packages/ui` shared; navigation not shared. Uniswap has kept RNW for years; **I did not find** evidence of abandonment.
- **Twitter** (2017-2018, RN-web was created there) and Uber - "use RNW" according to secondary articles; details not verified.
- Known pains [Fact from secondary sources + opinion]: Curai: "doesn't support every React Native primitive", StyleSheets affect web performance more strongly ([Curai](https://medium.com/curai-tech/53202945b0b3)); a11y requires explicit props, otherwise accessibility suffers ([level up](https://levelup.gitconnected.com/what-i-learned-rebuilding-my-portfolio-with-react-native-web-d26514246b01)). **I did not find** more (Twitter/Expensify/Discord postmortems on RNW) - the search returned little. I am not claiming there are no problems: they are in the issue trackers, but I did not collect them systematically.

### 3.2 Where RN-web pays off
- Simple forms, lists, cards, toggles, modals - a wallet falls entirely here. Estimate [Opinion]: 85-95% of wallet screens (balance, send, receive, history, settings, onboarding, backup) are "simple" content.
- One design token layer and one set of states (loading/empty/error) - fewer consistency bugs (critical in a wallet: the same confirm-screen semantics for signing on all platforms).
- Tests: one set of component tests + Playwright/Maestro.

### 3.3 Where it fails
- Rich text/editors/tables/diffs (T3-type UI), data grid, drag-n-drop, hover/context menu, keyboard-first desktop UX.
- A strictly native look (iOS 26 glass, UIKit sheets) - contradicts a DOM-like layer.
- Accessibility in non-trivial widgets; IME/input; scroll virtualization on web (FlatList on web is heavier than a native list). [Opinion, not measured]
- Metro-web bundle size against Vite (cross-platform.md). Secondary for a wallet (SEO not needed).
- Dependency on one or two RNW maintainers (necolas) and version lag: Uniswap web is on 0.19.x, Bluesky on 0.21.4, the current one is 0.22.0 (2026-12-14). [Fact]
- react-strict-dom is still 0.0.x - not a foundation (cross-platform.md).

### 3.4 What to do (opinion)
Take the Bluesky approach: a shared agnostic component layer (`Button/Dialog/Menu/TextField` with one contract, different implementations inside), `web()/native()` style helpers and platform files **only at the leaves**, a shared token layer, the rule "no Platform.OS in a feature". This is exactly the "platform spread in the primitives layer", as at T3 (layer 4), but without duplicating screens.

---

## 4. Why Uniswap/Ledger/Bitwarden/MetaMask chose their schemes (critically)
(basis - cross-platform.md; here only a reconsideration of the reasons)
- **MetaMask**: extension (React DOM, 2016+) and mobile (RN, later, a separate team/repo) arose independently; the shared code is controllers (`MetaMask/core`) - extraction of logic happened **later** because of duplication pain, not from the start. The reason for separate UI is history, not an optimum. [Opinion; I did not re-check MM's history]
- **Ledger Live**: desktop (Electron, 2018) came before mobile (RN); `libs/ui` contains separate react/native/web subfolders - an attempt at a shared UI kit. [Fact: `gh api libs/ui` showed the list of shared packages; I did not check the structure details deeply]
- **Bitwarden**: Angular (web/desktop/browser), mobile is a separate native one (MAUI/Xamarin → a separate repo). The reason is the Angular legacy and a separate mobile team. [Not verified]
- **Uniswap**: the closest to a "shared UI" (RNW web + RN mobile + `packages/ui`); navigation is separate. This is a **partial** share, not "per platform".
General pattern [Opinion]: separate UI = a result of the order in which platforms appeared and of different teams; shared logic = a result of duplication pain; nobody has proven that separate UI is better in quality.

---

## 5. Options and recommendation

Scores: Confidence/Reliability/Complexity out of 10; volume is the order of magnitude for the first working version of the UI layer (without the core), lines.

**Option 1 (I recommend it): single mobile+web UI (Expo + RN-web, Bluesky patterns) + Rust core + desktop = shell.** 🎯 7   🛡️ 7   🧠 6   ~12-20k lines of UI + 2-3k shell
- One set of screens, tokens, a11y rules, i18n. Platform leaves (secure storage, biometrics, QR scan, dialogs).
- Desktop: **Electron** first (maturity, the Ledger/Bitwarden UtilityProcess+napi pattern) or **Tauri** depending on the spike results.
- Risk: RNW limitations, our own desktop layer.

**Option 2: shared logic, separate UI (T3/Ledger style): Expo mobile + Vite web + Electron.** 🎯 8   🛡️ 8   🧠 7   ~25-40k lines of UI
- Maximum "native" quality on each platform, but 2 UI codebases x 2 sets of bugs; for a wallet - two implementations of the confirm screens (risk of divergence in security).
- Justified if the web version is a dense desktop interface and mobile is native.

**Option 3: web-only PWA + Capacitor/Tauri mobile.** 🎯 5   🛡️ 5   🧠 4   ~8-12k lines
- Minimum code; worse native integration (biometrics/secure enclave/push), weaker UX on mobile. For an MVP demo, not for a wallet with real keys.

My recommendation [Opinion]: **Option 1, but fix the "seams" as at T3** (interfaces of platform services, a `client-runtime`-like package, lint boundaries, a dependency-graph test), and leave the door open to Option 2: since the UI layer is separated from the core, replacing the UI with a separate one on one platform is possible without rewriting the core (T3 `mobile-nitro` proved this in practice: the whole UI runtime was replaced with `client-runtime` unchanged).

### Risks (in descending order)
1. Rust core on mobile: `uniffi-bindgen-react-native` 0.31.0-8 (pre-1.0, one maintainer, 582 stars) - in the signing chain. Insurance: a narrow byte API of the core, the option to replace it with a Nitro wrapper. [cross-platform.md]
2. Signing/keys in WASM on web: no constant-time/isolation; solution - a Worker + minimal surface, the key is not kept in the JS heap longer than the operation. [Opinion]
3. Electron: configuration (fuses, sandbox, IPC sender, CSP, no remote code); regular Chromium updates. The history of Exodus/Symbol/MyCrypto/Mist.
4. Tauri: no major wallet precedents; 3 WebView engines; no public audit found; loss of the updater key = cannot update.
5. RNW: version lag, a11y/inputs, `.web` needed for rich widgets; bus factor.
6. Expo/RN churn (Expo 58, RN 0.89.1): frequent major updates, patches (MetaMask has RN patches).
7. Bundle: Metro-web is heavy; acceptable for a wallet, measure it.
8. Organizational: without the discipline of "no Platform.OS in features", a single UI turns into a "diamond" of extensions (cross-platform.md 2.7).
9. My report: some claims (Electron/Tauri size/memory, RN-web performance, Expensify desktop, Uniswap/Tamagui) are **not verified by measurement** - marked above.

## 6. Spikes that will close the unknowns (1-3 days each)
1. **Bluesky-like slice (2 days)**: Expo + RN-web, the "Send" screen + QR + amount input + confirmation dialog; check a11y (axe), IME, text input on web, Metro-web vs Vite bundle size, scrolling a long history (FlatList web).
2. **Rust core x3 (3 days)**: one crate (a stub ML-DSA signature) -> wasm-bindgen (web Worker), UniFFI/uniffi-bindgen-react-native (iOS+Android), napi-rs in an Electron UtilityProcess; measure signing time, sizes, build DX; check that the binding can be replaced without changing the core.
3. **Electron vs Tauri shell (2 days)**: one and the same web bundle; Keychain + biometrics (macOS/Windows), deep link, auto-update with signature, fuses/CSP/IPC validation; **Tauri on Ubuntu LTS (WebKitGTK), old macOS and Windows 10** - rendering/WASM/WebAuthn; measure install size/RAM/start time.
4. **Dependency-graph + platform-seam (1 day)**: interfaces of platform services (like T3 `client-runtime/platform`), a lint rule against `Platform.OS` in features.
5. **Threat-model review** (critic, high): Electron vs Tauri for the scenario "XSS in the UI -> attempt to sign" and "supply-chain npm" (Tauri Isolation pattern vs Electron preload).

## 7. Sources
- t3code: https://github.com/pingdotgg/t3code (created 2026-02-08; PR #123; apps/mobile-nitro/README.md; docs/internals/11-13)
- Bluesky: https://github.com/bluesky-social/social-app (AGENTS.md, src/alf, bskyweb)
- Expensify: https://github.com/Expensify/App
- Electron security: https://www.electronjs.org/docs/latest/tutorial/security ; fuses: https://www.electronjs.org/docs/latest/tutorial/fuses
- Tauri: https://v2.tauri.app/security/ ; https://v2.tauri.app/reference/webview-versions/ ; https://v2.tauri.app/plugin/updater/ ; https://v2.tauri.app/concept/inter-process-communication/isolation/
- Ledger Live: https://github.com/LedgerHQ/ledger-live (window-lifecycle.ts, coin-zcash main-host.ts); Bitwarden: https://github.com/bitwarden/clients (window.main.ts)
- Incidents: CertiK https://www.certik.com/resources/blog/vulnerability-electron-based-application-malicious-code-execution ; Exodus CVE https://advisories.gitlab.com/npm/electron/CVE-2018-1000006/ ; Mist https://cure53.de/pentest-report_mist.pdf
- RNW: https://medium.com/curai-tech/53202945b0b3
