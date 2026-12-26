# Independent critique of the frontend stack proposal (20 Dec 2026)

Status: critic report (read-only Opus review), findings not yet acted on. Not an owner decision.

---

# Critique: frontend-stack-proposal.md (2026-12-20)

Object: `.../scratchpad/research/frontend-stack-proposal.md` (P below). Sources checked: spike-shell.md, spike-ffi.md, spike-wasm-pq.md, mobile-signing-bridge.md, wallet-native.md, critical-t3-electron-rnweb.md, styling-deep.md, cross-platform.md, plugin-order-registry-isolation.md, the spike code `spike-shell/`, the logs `spike-shell/ios-build5.log`/`ios-build6.log`, and also the Qaspa repository (`crypto/mldsa/src/payment.rs`, `docs/product/...`).
Labels: VERIFIED = I read it myself; ASSUMPTION = my conclusion. Severity P0-P3, confidence 1-10.

## Ranked findings

### 1. P0 (9/10). Live UI updates on web/Electron go into the same JS realm that has the bridge to the vault/signing; the invariant "critical screens are not replaced" cannot be ensured in one realm
- VERIFIED P:6 "plugins and live updates only for UI; ... critical screens (send confirmation, backup, mnemonic) are not replaced"; P:18 "Live updates: LMU browser adapter on web and Electron, mobile switched off by a flag".
- VERIFIED critical-t3-electron-rnweb.md:73: "no remote code in the signing window, static loading of the bundle from a signed asar".
- VERIFIED plugin-order-registry-isolation.md:153: "for plugins in one JS realm ... an error boundary is protection against errors, not against a malicious actor. A plugin in the same realm can rewrite prototypes ...".
- VERIFIED spike-shell.md:71: "any code executing in our app:// origin can get access to the vault".
- Essence: a substituted "non-critical" module can patch React/the router/the confirmation screen or call `window.vault.get`/signing directly. The "mobile off" flag does not save web and Electron, which is where the bridges are. Live update also defeats the purpose of the `OnlyLoadAppFromAsar`/ASAR integrity fuses (code not from the signed asar).
- Fix: on Electron, live updates for the window with a bridge are forbidden (only the signed asar + a signed application update); live content, if needed, only in a separate window/iframe without the preload bridge. On web: without a separate origin for signing the invariant is unachievable; record this honestly as a tier limitation. A recorded owner decision is needed, not a flag.

### 2. P0 (9/10). "Keys only in the Rust core" is not met on the storage path: the secret at rest passes through JS on all three platforms
- VERIFIED `spike-shell/apps/desktop/src/main.ts:95-98`: `ipcMain.handle('vault:get', ...) ... safeStorage.decryptString(...)` returns plaintext to the renderer.
- VERIFIED wallet-native.md:68: the port `get(id, ...): Promise<Uint8Array>` hands the secret to JS; P:11 repeats this shape ("expo-secure-store", "WebCrypto non-extractable + IndexedDB").
- VERIFIED spike-ffi.md:31: "`fromSeed` puts the seed into JS memory (the ArrayBuffer is not zeroed): for production, get the seed from the keystore natively/in Rust".
- VERIFIED docs/product/DECISION_REGISTER.md:7: the Wallet #37 inventory is "currently bounded 1,024-key inventory" (random keys, RQ-13) - i.e. on every launch/signature up to 1024 seeds may pass through JS.
- Contradiction: P:6 "signing and keys only in the Rust core" vs P:11 "secrets only in main" vs the actual get/set API.
- Fix: invert the port. Rust owns the inventory encryption (AEAD blob), JS sees only the key id and an opaque handle; the wrapping key is stored in Keychain/Keystore and is read by the native part of the module directly into Rust (Swift/Kotlin -> Rust without JS), on Electron in main/UtilityProcess (safeStorage -> napi in the same process). On web: a non-extractable WebCrypto wrapping key, unwrap inside a worker, do not return the secret to the UI realm. This is a durable user data format: decide before the first code (see item 8).

### 3. P0 (9/10). Signing in the browser (wasm) is set as the main path, although the repository explicitly rejects it, and the RNG/ml-dsa gate covers all non-linux-x86_64 targets
- VERIFIED `crypto/mldsa/src/payment.rs:88-90` `require_signing_platform` (linux x86_64 only), called in `generate()` and `sign()` (hedged: an RNG is needed on every signature, not only at keygen).
- VERIFIED `docs/product/research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md:263`: "ARM, Android/iOS, macOS/Windows or browser signing; unsupported targets are rejected".
- VERIFIED spike-wasm-pq.md:51-52: "wasm memory is not protected from JS (any code on the page reads `memory.buffer`)", "wasm gives no constant-time guarantees"; mobile-signing-bridge.md:81 ml-dsa 0.1.2 advisory CVE-2026-22705 (timing); :99 "The weakest threat model"; :103 matrix order "wasm last".
- P:5 presents web as "wasm in a worker" without lowering the claim; wallet-native.md:184 recommends for web "watch-only + signing by an external device". A worker is not a boundary against XSS: the same origin can send a "sign" message.
- Fix: first web release = watch-only/verify + receiving/addresses; signing on web only after an explicit owner decision on D05 (option B "OS RNG without a Category 2 claim") with a visible tier and limits. Qualification matrix per mobile-signing-bridge.md:103: Linux x86_64 -> desktop (Electron main) -> iOS/Android -> wasm.

### 4. P1 (8/10). Blind signing: the TS core assembles the transaction, Rust signs opaque bytes; confirmation outside the attackable realm is not designed
- VERIFIED spike-ffi.md:16 API `sign(msg)`; P:4 "The package is headless in pure TS (controllers and state...)"; wallet-native.md:169 "`wallet.sign(txDraftId)` with confirmation in a main window, not `getSeed()`".
- ASSUMPTION: if the UI/an npm dependency is compromised, the attacker forms any bytes, and the confirmation screen is drawn by the same JS. For Electron this directly removes the benefit of isolating main.
- Fix: a transaction-level Rust API: `prepare(draft) -> {sighash, summary}`, `sign(prepared_id)`; the summary (address, amount, fee, network/chain-id) is computed by Rust; on Electron, confirmation by a native dialog/a separate main window without live code; on mobile via biometrics bound to the key (wallet-native.md:94).

### 5. P1 (9/10). "~85% shared code" is arithmetically wrong; "12-20k lines" is an opinion without measurement
- VERIFIED spike-shell.md:23-32: core 54 + ports 18 + ui 115 + app 112 = 299 lines without Electron; shared 215. 215/299 = 72%, not 85%. "of ~480" does not add up either (439 with Electron). The spike itself: "on such a small slice the percentages are weakly indicative".
- VERIFIED P:22 puts "~85% ... shared" under "What the spikes confirmed".
- VERIFIED critical-t3-electron-rnweb.md:151-153: the estimate "~12-20k lines of UI + 2-3k shell" is marked "[Opinion]", "without the core". P:28 compares 12-20k with 25-40k, dropping the shell, port adapters, the FFI layer, CI signing/notarization.
- Fix: remove 85% from "confirmed"; rely on Bluesky's ~5.2% of lines in platform files (critical-t3:112) as an external reference with the caveat "a social network without desktop". Give the estimate by component: UI 12-20k (opinion), Electron 1.5-3k, ports/adapters, Rust FFI + build, CI.

### 6. P1 (8/10). Part of what is "confirmed"/factual in P is not confirmed by the sources
- TS 7: P:17 "Spike: `tsc --noEmit` on 7.1.2 passed" vs VERIFIED spike-shell.md:12 "TS 7 was NOT applied in the Expo app ..., I did not check whether it breaks"; `spike-shell/apps/app/package.json:33` `"typescript": "~6.0.3"`. 7.1.2 was only in packages/desktop. The statement about "typescript-eslint < 6.1.0" is not found in any report.
- iOS: P:25 "Expo 58 requires 26.4+, macOS 26.2 is needed; a 2-line patch was found" - the reports contain no source about 26.4/macOS 26.2. VERIFIED `spike-shell-r2-jsi-slot.patch` changes ~3 lines; after it `ios-build5.log`/`ios-build6.log` still fail ("failed to emit precompiled module ... exited with error code 65"). I.e. the patch is not proven even up to the compilation stage.
- wasm 136 KB: VERIFIED spike-wasm-pq.md:34 "The functionality of opt.wasm was not run separately".
- axe: VERIFIED spike-shell.md:43 only `/send`, desktop viewport, Chromium.
- I did not find the ORG rule "TS >= 7.0.2" in the Qaspa repository (ASSUMPTION: a rule from the organization standard, check the link).
- Fix: move these items to "NOT confirmed", give links to the logs. On TS: Metro/Babel do not use tsc, the TS version affects only typecheck/the editor - a separate typecheck target on TS 7 for all packages (including app via `moduleSuffixes`) and a deliberate acceptance of the `expo doctor` warning; verify with a real run.

### 7. P1 (8/10). The ubrn 0.31.0-8 prerelease in the signing chain contradicts the owner's rule "no alpha/beta/RC/pre-release" and a repository document; bus factor =1 for three key libraries
- VERIFIED spike-ffi.md:13 "All ubrn releases are of the form 0.31.0-N (prerelease per semver; contradicts the "no pre-release" rule, there is no alternative)" - P:5 mentions "prerelease" without acknowledging the conflict.
- VERIFIED `docs/product/research/QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md:112`: "should not yet be used in production".
- VERIFIED mobile-signing-bridge.md:41,58: Expo Modules API + classic UniFFI - "mature", "the lowest dependency risk", ~500-900 LOC.
- Bus factor: VERIFIED styling-deep.md:75 (Unistyles, jpudysz ~85% of commits), :86 (RNW, zoontek 173 of ~190), mobile-signing-bridge.md:30 (ubrn). P notes the risk only for Unistyles.
- Fix: production path for mobile = Expo Modules + UniFFI Swift/Kotlin (stable uniffi), ubrn only as a spike/DX. For RNW: pin SDK versions, a fork plan. Do not take Unistyles until a real need appears (own `useStyles` already in P:14 - good).

### 8. P1 (8/10). The most irreversible decision (one RN UI on all platforms + Expo) is being made with zero native evidence
- VERIFIED P:25: the iOS build fails, "Android in the Expo app was not run"; spike-shell.md:67 "Risk number one: the native side ... is not confirmed ... before the decision "one codebase for native" is made"; spike-ffi.md:34 "I did NOT build a full RN/Expo app"; ubrn with RN 0.88/Expo 58 has not been checked (spike-ffi.md:32,50).
- What is hardest to roll back (ASSUMPTION, ranked): (1) the key storage format and boundary (durable user data, migration of funds) - item 2; (2) a shared UI on RN primitives + Expo Router (rollback = rewrite all screens); (3) the FFI bridge (reversible behind an opaque API).
- Spike first (1-2 days): an Expo dev build on a real iPhone and a mid-range Android with a Rust module (Expo Modules+UniFFI and ubrn jsi2 in parallel), send/confirm screens on RN, the wrapping key from Keychain/Keystore directly into Rust, sign x100 median/p95, KAT, `typeof WebAssembly`, RNG failure. Criteria from mobile-signing-bridge.md:69 (a-g).

### 9. P2 (7/10). The Electron release chain is not designed, although for a wallet it is the main attack surface
- VERIFIED critical-t3:62 fuses are insecure by default (`RunAsNode` Enabled, ASAR integrity Disabled); :76 update signature verification on Linux (AppImage) is weak; wallet-native.md:36 Windows DPAPI "NOT protected from other applications of the same user"; spike-shell.md:40,73 Linux safeStorage and auto-update are not checked.
- P:25 merely lists "packaging and signing of Electron, fuses" as open.
- Fix: a mandatory checklist in CI (fuses, ASAR integrity, signing/notarization, update signature verification with an independent key, not just the OS signature), tier policy: Linux basic_text -> refusal, Windows -> password+KDF on top of DPAPI, regular Electron updates. For the first release, desktop can be narrowed to macOS+Windows.

### 10. P2 (7/10). Styling layer: Base UI on web gets a third, undefined way of styling; CSP is weakened
- VERIFIED `spike-shell/packages/ui/src/Select.web.tsx:7-8,18-25`: Base UI is styled with inline `React.CSSProperties` - `:hover`, `:focus-visible`, `[data-highlighted]` cannot be styled; there is also a hardcoded `id="select-label"` (duplicate id with two Selects on a screen).
- VERIFIED styling-deep.md:58 and :97: headless web widgets are naturally styled via className (StyleX/CSS), while P:14 rejects StyleX; P:7 is silent on what to style with.
- VERIFIED `spike-shell/apps/desktop/src/main.ts:16-17` `style-src 'self' 'unsafe-inline'`.
- Fix: for `.web.tsx` widgets - CSS from the same TS tokens (generated CSS variables + a static CSS file, `useId` for ids), this is compatible with `style-src 'self'`; check whether RNW runtime injection remains after `externalize-style.mjs` (the result is not recorded in the reports).

### 11. P2 (6/10). Three different binding generators for one signer = three qualification surfaces
- VERIFIED P:5: web wasm-bindgen, Electron "napi", mobile ubrn/UniFFI; mobile-signing-bridge.md:85,91 requires vectors and negative tests "on every release target"; spike-ffi.md:25-26 kaspa-hashes `build.rs` without android and a wasm stack in the mobile graph.
- Fix: one FFI crate (UniFFI proc-macro) as the single owner of the contract; generate the bindings, run KAT/Wycheproof on every artifact in CI; move the commitment hash into a light crate without wasm-bindgen; fix `build.rs` for `android`.

## Verdict on the 11 points of P
1 Platforms - go with changes (native not proven, the spike from item 8 first). 2 Shared UI - go with changes (remove 85%, decide after the native spike). 3 Ports - go with changes (the vault must not hand the secret to JS, item 2). 4 Core - go with changes (transaction API and summary in Rust, item 4). 5 Signing - no-go in its current form (browser signing against the repo, prerelease ubrn, D05 gate; go after an owner decision and a bridge change). 6 Styles - go with changes (define the styling of web widgets). 7 Base UI web widgets - go with changes. 8 Expo Router - go. 9 TypeScript - go with changes (the spike's statement is not confirmed; a separate TS7 typecheck). 10 Plugins/live updates - no-go for a web/Electron window with a vault/signing bridge; go for mobile-off and for windows without a bridge. 11 "Not taking" - go.

Result: go with changes, but only after two owner decisions (D05/signing platform matrix, a ban on live code in the signing window) and a native spike on real devices; until then the UI architecture and key storage format must not be fixed.
