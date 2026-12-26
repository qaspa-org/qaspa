# Mobile signing bridge options and the platform gate

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Calling the Rust PQ signer from Expo/RN, web, Electron + the meaning of the platform gate (2026-12-20)

Legend: [F] fact with source/path; [U] not verified in this session; [O] my opinion.

## 0. Main conclusion
[O] Recommendation: one UniFFI layer over one Rust crate with an opaque-handle API (the key stays in Rust), and uniffi-bindgen-react-native (ubrn) as the main bridge for RN. It also covers Node and Electron (@ubjs/node, @ubjs/electron), and wasm2 has a web mode. Fallback: Expo Modules API (Swift/Kotlin) + classic UniFFI Swift/Kotlin. Keep web on wasm-bindgen. The main risk is not the bridge but policy: the `require_signing_platform` gate currently blocks all platforms except linux x86_64, and iOS/Android/wasm cannot be enabled without owner decisions (section B).

## A. Bridges

### A0. Hermes and WebAssembly (check of the earlier conclusion "Hermes does not support wasm")
[F] The earlier conclusion is partly outdated. Blog of Hermes engineer T. Mikov (February 2026): Hermes compiles and executes Wasm by translating it into Hermes bytecode. Support: Wasm 1.0, memory/tables/imports, exception handling, bulk memory, full JS API, AOT `hermesc --wasm`. Not supported: SIMD, threads, native i64. "We are focusing on correctness first, not performance." "Wasm support is not yet ready for production use." https://tmikov.blogspot.com/2026/02/webassembly-comes-to-hermes_01829874520.html
[F] A Callstack newsletter links this to RN 0.83/0.84 and Expo SDK 55; the version and how to enable it are not stated: https://www.callstack.com/newsletters/react-native-evals-expo-sdk-55-and-webassembly-in-hermes. The RN 0.84 note (Hermes V1 by default) does not mention Wasm in the fragments found: https://reactnative.dev/blog/2026/02/11/react-native-0.84
[F] The old issue facebook/hermes#429 is still open; it required a custom build. Midnight-js issue #1857: "does Wasm work in release Hermes" is not confirmed.
[U] Whether `WebAssembly.*` is available in release Hermes inside an RN/Expo app: not confirmed; check on a device, 1 hour in a spike. Even if yes: an interpreter, "early preview", the secret key in the JS heap of wasm memory. Do not use it for money now.
[F] Polygen (Callstack incubator): wasm->C (wasm2c)->JSI glue, AOT without JIT, Wasm 2.0, new arch only, RN 0.75+, "pre-release / use at own risk", no releases, 250 stars, Expo not mentioned. https://github.com/callstackincubator/polygen
[F] Others (react-native-wasm, wasm3-binding, react-native-webassembly): not checked, [U] treat as abandoned/niche until checked.
JSC: on RN-iOS Hermes is the default; the JSC variant was moved to a community package [U]. WebView with its own wasm: see A5.

### A1. uniffi-bindgen-react-native (jhugman, Mozilla/Filament)
- [F] Generates TS + JSI C++ + TurboModule from a UniFFI crate; targets: Android, iOS, Web (wasm-bindgen and the new wasm2 without a shim crate), Node (N-API via libffi). https://jhugman.github.io/uniffi-bindgen-react-native/
- [F] Documentation: "This project is still in early development, and should not yet be used in production." The same text is noted in our docs/product/research/QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md (the line about ubrn).
- [F] Version: 0.31.0-8 (2026-11-24) — all releases of the 0.31 branch have the -N suffix (pre-release tag), breaking changes in almost every one (Date->Date_, wasm2 regeneration, upgrade N-API+@ubjs/node together). Recent: @ubjs/electron (utility process + port for a sandboxed page), @ubjs/worker, `jsi2` flavour (@ubjs/react-native, 0.31.0-6, 2026-09-25). https://api.github.com/repos/jhugman/uniffi-bindgen-react-native/releases
- [F] Repository: 582 stars, 393 commits, lead James Hugman supported by Filament; Mozilla is named as a funder/investor of Filament, not as a user. Mozilla does use uniffi-rs itself in production (bookmarks/history sync, Suggest, telemetry), but not the RN bridge. https://hacks.mozilla.org/2024/12/introducing-uniffi-for-react-native-rust-powered-turbo-modules/
- [F] Real consumers: Breez SDK Spark (@breeztech/breez-sdk-spark-react-native, "bindings generated using UniFFI Bindgen React Native", needs a dev build, not Expo Go), bdk-rn (Bitcoin Dev Kit), react-native-matrix-sdk (Unomed), Fedimint client, Whip, ChessTiles. https://www.npmjs.com/package/@breeztech/breez-sdk-spark-react-native , https://bitcoindevkit.github.io/bdk-rn/
- [F] Expo config plugin: not mentioned in the README/docs. Practice (Breez): Expo prebuild + dev build, the RN part builds as an ordinary autolinked package with podspec/CMake. [U] whether manual wiring is needed for EAS.
- Keys: [O] opaque handle = UniFFI `Object` (Arc, `PaymentKey` does not leave Rust); what goes into JS is the handle, the message goes down (ArrayBuffer/Uint8Array), the signature goes up. The seed gets out only through an explicit encrypted-export method, as `seed()` in payment.rs (borrow for the AEAD boundary). This is a key property of UniFFI and it fits.
- Size: [O] .so/.a ML-DSA-44 + glue on the order of 0.5-1.5 MB per ABI after strip (wasm 136 KB for comparison), [U] measure.
- Triples: aarch64-linux-android, armv7-linux-androideabi (optional), x86_64-linux-android (emulator), aarch64-apple-ios, aarch64-apple-ios-sim, x86_64-apple-ios (opt.).
- CI: a macOS runner for the xcframework (expensive), cargo-ndk/NDK for Android; cargo cache. [O] 1-2 days of setup, then +10-20 min per PR/release.
- Bus factor: [O] high risk (one main author + one company, pre-release tags, frequent breaking changes). Mitigation: pin the exact version, generated code in the repo/artifact, the UniFFI layer stays valid for fallback A3 (Swift/Kotlin are generated from the same UDL/proc-macro).

### A2. Nitro Modules + Rust (C ABI/cbindgen/cxx)
- [F] Nitro: Margelo, static JSI bindings, nitrogen codegen; 0.37.0 of 2026-08-20; MMKV v4 rewritten on Nitro. https://github.com/mrousavy/nitro , https://nitro.margelo.com
- [F] No official Rust integration found; there is a community react-native-nitro-crypto (Rust crypto for a Node-API analogue) in the awesome list. There is the crate expo-modules-rs 0.1.1 (JSI via cxx) — early.
- [O] What works: Rust -> staticlib + cbindgen header -> Nitro HybridObject in C++ (Nitro supports C++ directly). The opaque handle is easy. But we write all the glue ourselves (C ABI, ArrayBuffer copying, errors, async): ~600-1200 LOC plus building the xcframework/.so. No Node/Electron branch: that needs a separate napi-rs.
- Bus factor: medium (Margelo team, active), but the Rust layer is ours.

### A3. Expo Modules API (Swift/Kotlin) + classic UniFFI (fallback)
- [F] Expo Modules API is the official path supported by Expo (docs.expo.dev/modules); UniFFI Swift/Kotlin is mature (used by Mozilla, Bitwarden: bitwarden-uniffi — mobile bindings for Swift and Kotlin, web via wasm-bindgen; https://contributing.bitwarden.com/architecture/sdk/language-bindings ; AOSP).
- [F] No ready "Expo module + UniFFI" example found; we would have to build it ourselves (UniFFI starter: https://github.com/ianthetechie/uniffi-starter).
- [O] Pros: no JSI glue, compatible with config plugins/prebuild/EAS, lowest dependency risk. Cons: two sets of wrappers (Swift+Kotlin) + a TS layer over the Expo Module, size ~500-900 LOC, everything is serialized as base64/number[] across the bridge (small 2.4 KB signatures, not critical). Handle = an ID in a native table. Build: the same triples.

### A4. napi-rs analogues for RN
[F] There is no napi-rs analogue for RN; the closest: ubrn (UniFFI), Nitro (C++), expo-modules-rs (cxx). For Electron: napi-rs in main/utility or ubrn @ubjs/electron (pre-release).
[O] For Electron the mature napi-rs (v3, wasm too) is safer, or the same UniFFI crate through a thin napi-rs layer; use ubrn-electron after a 1.0-like stabilization.

### A5. Wasm in a hidden WebView/separate JS engine
[O] Cons: the key in the WebView JS heap (accessible to JS, GC without zeroize), a fresh attack surface (injections, CSP, message passing), no constant-time guarantees, dependence on the WebView version, and "browser signing" is not supported at all by the Qaspa gate. Acceptable only as a temporary dev mode without money.

### A6. Precedents
[F] Breez SDK Spark RN (ubrn, above). bdk-rn (BDK, UniFFI; RN wrapper over bdk-ffi). Bitwarden: UniFFI Swift/Kotlin, not RN. Mozilla application-services: UniFFI Swift/Kotlin. [U] libsignal (Swift/JNI/Neon, Signal has no RN bridge), react-native-quick-crypto (C++/Nitro, OpenSSL, not Rust), Zcash/ECC (Swift/Kotlin SDK via FFI), Blockstream Green (Rust gdk, C++/JNI): not checked in this session.

### Summary
| Option | Maturity | Complexity | Key in Rust | Electron | Bus factor |
|---|---|---|---|---|---|
| ubrn | pre-release, but in production at Breez | medium, build is automated | yes (Object) | yes (pre-release) | high risk |
| Nitro+Rust | Nitro mature, the Rust part is ours | high | yes | no | medium |
| Expo Modules+UniFFI | mature | medium, more wrappers | yes | no (napi-rs separately) | low |
| Hermes wasm/Polygen | early/pre-release | low | no (JS heap) | n/a | high |
| WebView | - | low | no | n/a | n/a |

### Recommendation and spike
Recommended (O): ubrn, with a strict version pin and a ready rollback to A3. Fallback: A3. 
Spike (2-4 days, ~400-700 LOC including CI):
1. New crate `qaspa-pq-signer-ffi` (~150 LOC): UniFFI proc-macro, `Object PaymentKeyHandle { generate(), from_seed(Vec<u8>), public_key(), commitment(), sign(msg) }`, `verify_payment`. On top of `crypto/mldsa/src/payment.rs`; in the spike the gate goes through the feature `qualification-spike` (do not touch the production gate).
2. `ubrn build android/ios` for aarch64 + emulators (~50 LOC config), an empty Expo app (SDK 55+, new arch, dev build) (~100 LOC).
3. Screen: generate -> sign 3 times -> verify -> compare the commitment with a fixture seed from tests/pq_payment_corpus.rs (~100 LOC).
4. In parallel: the same crate via @ubjs/node in Node and via wasm2/wasm-bindgen in web (~100 LOC); check `typeof WebAssembly` in Hermes on a device (10 LOC).
5. Criteria: (a) known NIST/ACVP KATs and fixture signatures verify on the device and in Node; (b) 100 signatures, all pass `verify_payment`, all different (hedged); (c) signing time <20 ms on a mid-range Android; (d) APK size increase is measured; (e) the seed/key is not visible in JS (check of the API surface); (f) the EAS build is reproducible from clean CI; (g) Rust RNG failure -> error, not a deterministic fallback.
Do not merge into the main gate before the decisions of section B.

## B. The `require_signing_platform` / `UnsupportedPaymentPlatform` gate

### What is in the code [F]
- /Users/belief/dev/projects/qaspa/crypto/mldsa/src/payment.rs:88-90: `fn require_signing_platform() { if cfg!(all(target_os="linux", target_arch="x86_64")) {Ok(())} else {Err(UnsupportedPaymentPlatform)} }`; called in `PaymentKey::generate()` (line 33) and `PaymentKey::sign()` (line 68). `from_seed`, `verify_payment`, `payment_commitment` are not gated (verify is deterministic, no RNG, works everywhere).
- error.rs:31-33: "The ordinary payment signer is qualified only on the declared native target"; test on an unsupported platform payment.rs:248-254 (`#[cfg(not(linux x86_64))]`: generate and sign must return an error).
- The gate is compiled by cfg: wasm32/iOS/Android end up in Err even if the crate builds. Enabling them needs not an edit of `cfg!` but an explicit list of qualified targets with recorded evidence. Note: OsRandom (lines 122-144) goes through getrandom (workspace Cargo.toml:199-200 enables the features "js" and "wasm_js" for wasm).

### WHY the gate exists [F]
1. RNG qualification: FIPS 204 §3.6.1 requires a fresh 256-bit seed from an approved RBG, for ML-DSA-44 with strength of at least 192 bits for category 2; with an approved RBG of strength from 128 to <192 bits category 2 -> 1; with strength <128 bits or an unqualified RBG (including just the OS RNG) category 1 is not claimed either; "OS randomness is not a claim of approved-RBG certification" (payment.rs:30-31; PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md; OPEN_DECISIONS.md:228 options A/B/C for D05/RNG; PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md §5.1).
2. The dependency `ml-dsa =0.1.2` (RustCrypto) has never been independently audited; there were advisories: a timing side channel due to variable-time division on secret data (GHSA-hcp2-x6j4-29j7 / CVE-2026-22705), malleability, use_hint; platform-dependent behaviour (division/compiler) requires a check on every CPU/target (PQ_DEEP_REVIEW §5.1: "do not prove whole-operation constant time on every CPU ... or a qualified Windows/macOS/ARM signer").
3. The principle "a test on one platform does not certify another": PQ_WALLET_RECOVERY... §9 "A macOS storage test does not certify Linux-only crypto as functioning on macOS"; "Test on every declared signing platform".
4. Controlled profile: native Linux x86_64 devnet (docs/product/execution/README.md:33, CORE_FOUNDATION.md, MINING_NETWORK.md:6, SERVICES_RELEASE.md:11/218 "Do not silently add another platform").
5. Explicitly "unsupported targets are rejected": QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md:263 ("ARM, Android/iOS, macOS/Windows or browser signing" are not supported); QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md:113 (Flutter native/web bindings are incomplete, signing only on Linux x86_64).
6. DECISION_REGISTER.md ~lines 162-166 (D05): "Offline/PSKT/native/WASM paths either use the same finalized contract and pass vectors, or are explicitly unsupported in the first release. Do not leave a generic classical signer as fallback." and "platform RNG qualification". PROTOCOL_BOUNDARIES.md:277 recipe PB-05: library test on every release target, RNG errors, "unsupported platforms report support boundary".

### What is needed to enable wasm / Node / Electron / iOS / Android
Common (one owner decision for all): 
- A decision on D05/RNG (OPEN_DECISIONS "Randomness", options A/B/C): either an approved RBG profile (≥192 bits) to claim category 2, or B "OS RNG with no Category 2 claim" with a reduced public claim. Fallback to deterministic signing is forbidden (option C: not silent).
- An explicit record of the declared platform matrix (in DECISION_REGISTER/UPGRADE_COMPATIBILITY.md:165 "supported-platform qualification") and replacement of `cfg!` with a matrix with tests.
- For each platform (PQ_WALLET_RECOVERY §9): generate -> seed export/import -> equality of public key and commitment -> hedged sign of the full message -> deterministic verify -> real acceptance by a node; negative cases: RNG failure without leaking key/signature, malformed seed, wrong context/chain.
- Vector corpus: ACVP/KAT + Wycheproof + cross-language vectors (fixtures in docs/product/research/fixtures/mldsa_native_receipt_2026-12-09.md; tests/pq_payment_corpus.rs), run on every target. The signature is non-deterministic (hedged), compare by verification, not by bytes.
- Independent cryptographic review of ml-dsa 0.1.2 (key gen, rejection loop, zeroization, side-channel) or migration to a reviewed version (OPEN_DECISIONS §16).
- Side channels/zeroization: check copies of the secret (wasm linear memory, JS heap, Swift/Kotlin buffers) separately.

By platform:
- Node (napi/ubrn): the same x86_64 Linux OS is already qualified; Node on macOS/Windows/arm64 is a new target. RNG source: getrandom (getrandom/getentropy), check failure. Decision: which Node targets are in the matrix.
- Electron (main/utility via napi): Linux x86_64 is covered; macOS arm64/x64 and Windows need separate evidence. Preload/renderer must not see the key (only the handle). 
- wasm (browser/Node-wasm): RNG = `crypto.getRandomValues` via getrandom `wasm_js` (already in Cargo.toml:200); a decision is needed that the WebCrypto RNG counts as an acceptable source; constant-time behaviour of wasm is not guaranteed (JIT/runtime), the key lives in wasm memory without reliable zeroize, no mlock; support for browser storage/tab locks is separate (QASPA_OPERATOR_WEB_FIRST_PLAN:264). The weakest threat model; recommendation [O]: wasm for verify, and for signing only if the owner explicitly accepts a lowered claim.
- iOS: RNG = `getentropy`/SecRandomCopyBytes, aarch64 (division/timing on Apple Silicon differs from x86_64, advisory CVE-2026-22705 concerns hardware division), Secure Enclave does not support ML-DSA, seed storage in Keychain; quarantine: app lifecycle, backup coverage (WALLET_RECOVERY.md).
- Android: `getrandom` syscall, aarch64/armv7 (armv7 is better excluded), SoC/OEM diversity, Keystore does not store ML-DSA, StrongBox will not help; a device farm is needed.

Owner decisions [O, wording]: (1) approve the RNG profile and the category claim; (2) approve the first-release matrix (I recommend Linux x86_64 + Node/Electron on desktop targets, then iOS/Android, wasm last); (3) choose a single signing "signer owner" (docs: "C and W maintain one signer owner") — one Rust crate, not implementations in Dart/JS/Kotlin; (4) accept/reject pre-release ubrn for money; (5) a budget for independent review.

## C. What could not be confirmed
Whether Wasm is enabled in release Hermes of RN 0.83/0.84 and Expo SDK 55+; whether ubrn has an Expo config plugin; details of libsignal/Zcash/Blockstream Green/react-native-quick-crypto; age/activity of react-native-wasm, the wasm3 bindings and react-native-webassembly; binary sizes.

## Sources
- Hermes Wasm: https://tmikov.blogspot.com/2026/02/webassembly-comes-to-hermes_01829874520.html ; https://github.com/meta/hermes/issues/429 ; https://www.callstack.com/newsletters/react-native-evals-expo-sdk-55-and-webassembly-in-hermes
- ubrn: https://github.com/jhugman/uniffi-bindgen-react-native ; https://jhugman.github.io/uniffi-bindgen-react-native/ ; https://jhugman.github.io/uniffi-bindgen-react-native/packages.html ; https://hacks.mozilla.org/2024/12/introducing-uniffi-for-react-native-rust-powered-turbo-modules/
- Nitro: https://github.com/mrousavy/nitro ; Polygen: https://github.com/callstackincubator/polygen ; expo-modules-rs: https://docs.rs/expo-modules-rs
- Bitwarden: https://contributing.bitwarden.com/architecture/sdk/language-bindings
