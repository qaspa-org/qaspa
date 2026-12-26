# Spike round 2: iOS and Android runs, strict CSP, app:// verdict, TypeScript 7

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; not independently re-verified. See Not verified notes inside.

---

# Spike shell, round 2 (2026-12-20)

Directory: scratchpad/spike-shell (symlink to /Volumes/Transcend/qaspa-spike-r2/spike-shell). The heavy items (Android SDK, Gradle, DerivedData dd2, module cache) sit on Transcend (writes there run at ~4.5 MB/s, everything is very slow). The main disk was 100% full (ENOSPC) before space was freed; afterwards ~6 GB was free.

## (1) iOS
Cause (verified):
- Expo SDK 58 documents a minimum of Xcode 26.4+: https://docs.expo.dev/versions/v58.0.0/ ("| 58.0.0 | 7+ | 37 | 36 | 16.4+ | 26.4+ |"). Xcode 26.3 is installed.
- Xcode 26.4+ requires macOS 26.2 (https://xcodereleases.com/data.json); the machine runs macOS 15.6.1, so Xcode 26.3 is the ceiling. Xcode cannot be upgraded without upgrading macOS.
- The error `JavaScriptObject.swift:946 sending 'slot' risks causing data races` is known: https://github.com/equinor/design-system/issues/5849 and PRs with patch-package (byeolmyeong/app#150, Paxdolmes/Paxen#59). There is no official fix: expo-modules-jsi 58.0.24 (the latest 58.x) and 59.0.3 contain the same code. Expo itself writes in a comment to `UncheckedSendable.swift` that Swift 6.2 still complains about `nonisolated(unsafe) let` in such closures.
Fix (2 lines): `let slot = ...; let slotBox = UncheckedSendable(slot)` and `Slot(slotBox.value)` in the closure. Patch: `docs/product/research/fixtures/ts_wallet_spike_shell_jsi_slot.patch` (paths relative to the package root; in pnpm: `pnpm patch expo-modules-jsi`).
Did not help/not needed: SWIFT_VERSION=5 (round 1), changing patch versions (58.0.24 is already the latest).
Build:
- `expo run:ios` failed twice for reasons unrelated to the patch: (a) `tar extraction failed` in replace-rncore-version.js (the disk was full), (b) `failed to emit precompiled module ... ModuleCache.noindex ... _DarwinFoundation1 not found` (a corrupted shared module cache/race on it after ENOSPC; I deleted only ModuleCache.noindex, which is a regenerable cache). The retry also failed on the module cache, so I build directly with `xcodebuild ... -derivedDataPath Transcend/dd2 CLANG_MODULE_CACHE_PATH=Transcend/mc`.
- Result: a direct `xcodebuild` (Release, simulator, Xcode 26.3, with the jsi patch) built: `** BUILD SUCCEEDED **`. `simctl install` + `launch` (bundle org.spike.shell), the /send screen rendered: Recipient/Amount fields, Asset (native Select.native), Send button, bottom tab bar. Screenshot: spike-shell/shots/ios-send.png.
- What actually fixed it: ONLY the JavaScriptObject.swift patch (UncheckedSendable). The build on Xcode 26.3 nevertheless remains outside SDK 58's documented support (26.4+); Public/CI needs Xcode 26.4+ on macOS 26.2+ or the patch via pnpm patch.
- A finding in my UI (not in Expo): the "Send" header is overlapped by the status bar (no safe-area in Shell). A real application needs SafeAreaProvider/insets.
- Time: a cold Release build of all pods ~65 min (Transcend disk at 4.5 MB/s and parallel load), noticeably less on a normal SSD. Release also builds x86_64.
- Trap (CI/local): with a full disk the tar extraction of the React Native prebuilt and the module cache get corrupted ("module file _DarwinFoundation1-*.pcm not found"); remedy: clear ModuleCache.noindex and/or build with `CLANG_MODULE_CACHE_PATH`.

## (2) Android
- Disk: ~6 GB free on the main one (it went to 100% full), so SDK, GRADLE_USER_HOME, ANDROID_USER_HOME, AVD, TMPDIR are on Transcend (75 GB free).
- Your cmdline-tools in ~/Library/Android/sdk (symlink to Transcend) are old: sdkmanager crashes on JDK 21 (`NoClassDefFoundError ... JAXB Pcdata`). I downloaded the current commandlinetools-mac-15641748 from dl.google.com (152 MB) and put it in a separate SDK: platform-tools, emulator, platforms;android-36, build-tools;36.0.0, system-images;android-36;google_apis;arm64-v8a. Gradle fetched NDK 27.1 and CMake 3.22.1 itself. JDK: Homebrew openjdk 21.
- AVD pixel_8 (spike36), emulator `-no-window -gpu swiftshader_indirect`: booted (sys.boot_completed=1).
- `expo run:android --variant release` (there is no --configuration flag): the first build took ~1h15 (4 ABIs + CMake for reanimated/worklets/gesture-handler); it built and installed.
- THE FIRST LAUNCH CRASHED: `IllegalArgumentException: Invalid accessibility role value: navigation` (BaseViewManager.setAccessibilityRole). A real cross-platform bug in my code: `accessibilityRole="navigation"`/`"main"` are valid for web but not for Android native. Fix: use the `role="navigation"`/`role="main"` prop (cross-platform in RN 0.88). This is a lesson for shared UI code: ARIA roles must be checked on Android; TS does not catch this (the types allow it).
- Second launch (after the role fix + `reactNativeArchitectures=arm64-v8a` in android/gradle.properties: the 4-ABI build took ~1h15, a single ABI ~15 min): the application starts without FATAL, /send rendered identically to iOS (Select.native, Send, bottom tab bar). Screenshot: spike-shell/shots/android-send.png. The same safe-area defect (header under the status bar).
- A Release build was tested, not dev (no Metro). The emulator on swiftshader under high host load showed "System UI isn't responding" (an artifact of the environment, not of the application).

## (3) CSP: style-src without 'unsafe-inline'
The three violations under `style-src 'self'` were identified by hash (csp-dump.mjs, sha256 of the content of every <style> in the DOM):
1. `<style id="expo-reset">` in index.html (Expo static export): hash sha256-+R/ZCHnQ... (content: reset of html/body/#root heights).
2. `<style>` with `.base-ui-disable-scrollbar{...}`, which Base UI Select inserts with text at runtime: sha256-oqqoJXYj...
3. An EMPTY `<style id="react-native-stylesheet">` from RNW: sha256-47DEQpj8... this is the hash of the empty string. Chromium checks CSP already when an empty inline `<style>` is inserted and blocks it; the blocked element has no `.sheet` (rnwRules=null), so all of RNW's `insertRule` calls go nowhere and the styles are not applied. The assumption "CSSOM insertRule bypasses CSP" is NOT true for RNW until the element itself is allowed.
Results (Electron 45.8.2, app://, 0 violations = clean; metrics: number of RNW rules, button colour):
- A `style-src 'self'`: 3 violations, rnwRules=null, styles not applied (grey button, Times font). Does NOT work.
- B `'self' + hash(empty)`: 2 violations (reset, base-ui), rnwRules=332, but rootH=0 (reset not applied, layout collapsed).
- C `'self' + 3 hashes`: 0 violations, 332 rules, everything applied. Works, but the hashes are tied to Expo/Base UI versions (fragile).
- D (I recommend) `'self' + sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=` (empty string) + (a) `<CSPProvider disableStyleElements>` from `@base-ui/react/csp-provider` around the application/Select and (b) post-processing of the export: `<style id=expo-reset>` is moved out to `/_inline-expo-reset.css` and included with `<link>` (script apps/desktop/externalize-style.mjs, 8 lines): 0 violations, 332 RNW rules, button colour rgb(77,163,255), rootH 719, console clean. Screenshot shots/csp-D-final.png.
- E the same without the empty-string hash: 1 violation, does not work. The empty-string hash is needed precisely because of RNW.
Notes: (i) the hash of an empty `<style>` does not open text injection (non-empty inline is still blocked), but it allows any empty style element that a script then fills; scripts are `script-src 'self'` anyway, so this is acceptable. (ii) inline `style="..."` attributes (25 on the page) caused no violations: React sets them through CSSOM (element.style), not setAttribute. (iii) Not verified: the nonce variant (pre-create `<style id="react-native-stylesheet" nonce=...>` in the HTML, RNW will pick it up by id; needs a per-response nonce in the protocol handler), `adoptedStyleSheets` (RNW does not use it), StyleX/static CSS extraction (a change of styling system, not tried); the Select popup on a native platform is not relevant.
- Conclusion: a strict CSP without 'unsafe-inline' is achievable at the cost of 2 things: the empty-string hash + externalizing the reset style (+ CSPProvider for Base UI). The application code needs almost no changes.

## (4) app:// - norm or hack: NORM
Verdict: a supported and recommended practice; the SPA fallback to index.html is handler code (this is how it is done in production too).
- Electron docs, Security checklist item 18: "Avoid usage of the `file://` protocol and prefer usage of custom protocols" ("Pages running on `file://` have unilateral access to every file on your machine"), and CSP via HTTP header is not available for file:// (only meta): https://www.electronjs.org/docs/latest/tutorial/security
- API: `protocol.handle`, `protocol.registerSchemesAsPrivileged` (before app ready, once), options standard/secure/supportFetchAPI/corsEnabled/bypassCSP/allowServiceWorkers/stream/codeCache; web storage is disabled for non-standard schemes: https://www.electronjs.org/docs/latest/api/protocol , https://github.com/electron/electron/blob/main/docs/api/structures/custom-scheme.md . `registerFileProtocol` is deprecated since Electron 25.
- Verified in the sources (raw GitHub, main):
  - Bitwarden desktop: scheme `bw-desktop-file`, host `bundle`, `registerSchemesAsPrivileged({standard:true, secure:true, supportFetchAPI:true})`, `session.protocol.handle` + `net.fetch(pathToFileURL(safePath))` with a path check (resolveProtocolPath) and 400 for a bad path: https://github.com/bitwarden/clients/blob/main/apps/desktop/src/main/window.main.ts
  - Element Desktop: `vector://vector/webapp/`, the scheme is registered as standard: https://github.com/element-hq/element-desktop/blob/develop/src/electron-main.ts
  - VS Code: scheme `vscode-file` (registerFileProtocol on the default session, allowlist of roots, blocking of direct file://): https://github.com/microsoft/vscode/blob/main/src/vs/platform/protocol/electron-main/protocolMainService.ts . The code has a TODO about nested file fetch for protocol.handle.
  - Counterexample: the electron-vite template (alex8088/electron-vite-boilerplate) does `mainWindow.loadFile(join(__dirname,'../renderer/index.html'))` in production, i.e. file://. The tooling default remains file://, which is exactly what the checklist warns against. Electron Forge vite template: I did not find the loading method (unverified).
  - Slack, Notion, Discord, Obsidian, Ledger Live, 1Password, Signal: NOT verified (closed source or I did not look); no claim can be made.
- Pitfalls (confirmed in the spike or in the docs): standard+secure are needed, otherwise origin is "null" and relative URLs and localStorage/cookies break (in the spike: checking the IPC sender by `URL.origin` gave "null"; compare protocol+host); supportFetchAPI for fetch; CORS to external APIs with Origin `app://host` (the server must allow it); CSP in the header of the handler's response (done this way); path traversal, and fallback only for paths without an extension (verified: 404); `registerSchemesAsPrivileged` in one call before ready; the handler is bound to a session (for a custom partition register on it); service workers only with allowServiceWorkers (not needed); the deep link scheme (qaspa://) must be separate from the renderer scheme. Auto-update is unrelated to the scheme (not checked in detail).

## (5) TypeScript 7.1.2 with Expo SDK 58: partially compatible
- `tsc` 7.1.2 (stable, dist-tag latest) against apps/app: 0 errors; a deliberate type error is caught; `extends expo/tsconfig.base` (moduleResolution bundler, module preserve, customConditions, `${configDir}`) works; moduleSuffixes [".web",".native",""] works; expo-router typedRoutes (.expo/types/router.d.ts) works: `<Link href="/does-not-exist">` gives TS2322, `/send` passes. Cold run time 21 s on a slow disk (the measurement is not valid).
- Metro/Babel do not use TS (types are stripped), so the build does not depend on the TypeScript version.
- Main blocker: `require('typescript')` in 7.1.2 returns only `['version','versionMajorMinor']`, there is no `createProgram` or the old compiler API (the new API is on `typescript/sync`, `typescript/async`). Anything that uses the JS API will not work: typescript-eslint 8.76.0 (peer `typescript >=4.8.4 <6.1.0`), ts-morph, some generators. TS7 is usable for tsc as a CLI, type checking in CI and the IDE (native LSP).
- Not verified: physically replacing the dependency in apps/app (`expo install --check`/`expo-doctor` will complain about a mismatch with the ~6.0.3 pin), `@types/react-native` (the package is not needed, RN 0.88 ships types), jest-expo/ts-jest.
- Recommendation (my opinion): for the Expo application use TS 7 only as `tsc --noEmit` (typecheck in CI), keeping TS 6.0.x in devDependencies for the tools with a JS API; this formally violates "TS >= 7.0.2", an explicit exception is needed for the Expo/ESLint package.

## Open questions
1. Xcode 26.4+/macOS 26.2: confirm that the build passes without the patch on the documented combination (needs another Mac/CI runner). How: a macos-26 runner with Xcode 26.6 (according to third-party reports it builds), `xcodebuild` without the patch.
2. Fix in expo-modules-jsi upstream: find the issue/commit in the Expo repository (read only), check it at every SDK update; until then keep `pnpm patch`.
3. Dev mode (Metro, Debug) and the Hermes debugger on iOS/Android were not run, only Release. How: `expo start --dev-client`/Debug build.
4. Android: only arm64-v8a, release, API 36 emulator were verified; a real device, x86_64, minSdk 24, the Select popup and the vault (expo-secure-store) on a device were not verified.
5. CSP: the nonce variant and StyleX were not verified; the Base UI hash is not needed with CSPProvider, but the behaviour should be rechecked when Base UI/Expo are updated (a CI test for 0 violations).
6. TS 7: a real dependency replacement, `expo-doctor`, typescript-eslint/another linter (oxlint/Biome) instead of it, jest-expo. How: a branch with typescript@7.1.2 + a run.
7. Slack/Notion/Discord/Obsidian/Ledger/1Password/Signal: the renderer loading method was not verified; whether the decision needs this is unclear (Electron docs + Bitwarden/Element/VS Code are enough).
8. Safe-area and ARIA roles: the shared UI must be run on real platforms (TS does not catch role on Android).
9. Build performance on Transcend (4.5 MB/s) distorted the time measurements; repeat on an SSD for real figures.
