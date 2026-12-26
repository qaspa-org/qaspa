# Spike: Rust FFI signing for Expo and React Native

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Spike: Qaspa ML-DSA through UniFFI / uniffi-bindgen-react-native (2026-12-20)

Directory: `.../scratchpad/spike-ffi/` (qpq-ffi/, gen/, ubrn-probe/). The main Qaspa tree was not touched. The crate depends on a copy `spike-wasm/repo/crypto/mldsa` (fc86494d8; the platform gate in payment.rs is removed ONLY in the copy). Builds live on `/Volumes/Transcend/spike-ffi-target*` (the internal disk was 98-100%).

## Summary
GO for the next step (validation on a real device), with caveats. The crate builds for iOS device/sim and Android arm64, works on an Android arm64 emulator and the iOS simulator, and the repository KAT passes on Android. The generated TS API keeps the opaque handle. NOT verified: a whole RN/Expo app, a real device, Hermes WebAssembly.

## 1. Environment
- rustc 1.97.1 (toolchain symlinked to /Volumes/Transcend). `rustup target add` failed with "Cross-device link" (tmp on the internal disk); worked around by temporarily replacing ~/.rustup/tmp with a symlink to Transcend (restored afterwards). Installed for 1.97.1: aarch64-apple-ios, aarch64-apple-ios-sim, aarch64-linux-android, x86_64-linux-android.
- Xcode 26.3, simctl works.
- The Android SDK in ~/Library/Android/sdk was empty (ndk/27.0.12077973 an empty folder, emulator and system image removed). Put into `/Volumes/Transcend/android-sdk-spike`: NDK 27.0.12077973, emulator, platform-tools, system-image android-34 google_apis arm64-v8a (sdkmanager fails at the end with NoClassDefFoundError JAXB on Java 21, but the packages are unpacked and working). Assembled the AVD by hand in `/Volumes/Transcend/android-avd-spike`.
- node 26.11.0; `pnpm` is broken (corepack: no pnpm.cjs), used npm.
- npm latest: expo 58.1.4, react-native 0.89.1, hermes-compiler 260318099.0.9, create-react-native-library 0.64.0, uniffi-bindgen-react-native (ubrn) 0.31.0-8. All ubrn releases are of the form 0.31.0-N (prerelease per semver; contradicts the "no pre-release" rule, there is no alternative). ubrn 0.31 requires uniffi 0.31 (pinned =0.31.0; cargo latest 0.33.0).

## 2. FFI crate (70 lines: lib.rs 52, examples/bench.rs 14, tests/rt.rs 4)
`PaymentKeyHandle` (`uniffi::Object`): constructors `generate()`, `from_seed(Vec<u8>)`; methods `public_key()`, `commitment()`, `sign(msg)`; free functions `verify`, `commitment_of`. The key stays inside Rust (PaymentKey), `seed()` is not exported, errors carry no details (enum QpqError). Cargo: staticlib+cdylib+lib, release lto, opt3, cgu=1, panic=abort, strip=symbols.
Command: `cargo build --release --lib --target T` (CARGO_TARGET_DIR outside the tree, RUSTUP_TOOLCHAIN=1.97.1). Cold cache:
| target | time | artifact |
|---|---|---|
| host macOS (cargo test --release) | 95 s | round-trip ok |
| aarch64-apple-ios | 54 s | .a 31.3 MB (static archive before app linking), .dylib 438 KB |
| aarch64-apple-ios-sim | 39 s | .a 31.3 MB, .dylib 441 KB |
| aarch64-linux-android (NDK 27, api24 clang) | 145 s | .so 482 296 B (stripped) |
| x86_64-linux-android | FAIL, 25 s | see below |
x86_64-android blocker: `crypto/hashes/build.rs` for target_os=android fails with `unimplemented!("Unsupported OS")` (there are branches only for macos/linux/windows). Needs `"linux" | "android"` (1 line, not applied). It does not hinder the arm64 emulator on Apple Silicon; it does hinder x86_64 emulators/CI.
kaspa-hashes drags wasm-bindgen/workflow-wasm etc. into the mobile graph: extra weight, better to move the commitment hash into a light crate or feature.

## 3. ubrn
- `npm i uniffi-bindgen-react-native@0.31.0-8`; the first run builds the CLI with cargo itself (~3-4 min). Subcommands: checkout, build, generate (jsi, napi, jsi2, wasm, wasm2).
- Generation (from the crate directory): `ubrn generate jsi bindings --library --crate qpq_ffi --no-format --ts-dir ../gen/ts --cpp-dir ../gen/cpp <debug libqpq_ffi.dylib>`. A NOT stripped library is needed (uniffi metadata is in the symbols); a release build with strip=symbols will not do. Result: qpq_ffi.ts 524 lines, qpq_ffi-ffi.ts 113, qpq_ffi.cpp 2334, .hpp 67.
- **The opaque handle holds**: class `PaymentKeyHandle` with `static generate()/fromSeed(ArrayBuffer)`, `publicKey()`, `commitment()`, `sign(ArrayBuffer)`, `uniffiDestroy()` + GC guard; only a pointer handle goes into JS. No method or field with the seed/secret (rg for seed/secret finds only InvalidSeed and the fromSeed parameter). Residual risks: (a) `fromSeed` puts the seed into JS memory (the ArrayBuffer is not zeroed): for production get the seed from the keystore natively/in Rust; (b) zeroize is deterministic only through `uniffiDestroy()`, otherwise the secret lives until GC.
- Expo: the ubrn documentation does not mention Expo. The tutorial was checked on RN 0.75/0.76 and CRNL 0.35/0.42; RN 0.89 / CRNL 0.64 / Expo 58 were not checked. My conclusion (NOT verified): turbo-module with native C++ -> Expo Go is not suitable, a dev client / `expo prebuild` / EAS is needed; ubrn has no separate config plugin, autolinking will pick it up. There is a `jsi2` option (one native module `@ubjs/react-native`, the library has no native code of its own) - potentially simpler for Expo, not tried.
- Bonus from the 0.31.0-8 CHANGELOG: the same crate gives bindings for Node (napi), wasm2 and Electron. An argument for a single implementation.
- Did NOT build a full RN/Expo app: it needs >3 GB, the internal disk was at 100%.

## 4. Run (IMPORTANT: NOT real phones)
The Android arm64 emulator and the iOS simulator on Apple Silicon run natively on the Mac cores, numbers ~ host. This is a functional check, not an estimate of phone speed.
- Android emulator (android-34 google_apis arm64, `adb push` of a native binary, no RN), 100 signatures of 256 B: sign median 0.32-0.38 ms, p95 1.04-1.21 ms; verify median 0.09-0.10 ms (3 runs). Host macOS: sign median 0.31, p95 1.01. iOS simulator: sign median 0.41, p95 2.11.
- KAT: the `kaspa-mldsa` test `pq_payment_corpus` (3 tests: common corpus pq_payment_v1.json, independent Python/OpenSSL fixtures mldsa_payment_independent_v1.json) was cross-built for aarch64-linux-android (8 min 17 s, the whole workspace graph) and passed on the emulator: 3 passed.
- Did NOT make an RN screen with sign/verify or measure through the JS bridge. Numbers for real phones (especially mid-range Android) are unknown, I am not guessing.

## 5. Hermes and WebAssembly
`hermes-compiler` on npm contains only `hermesc` (the compiler), there is no `hermes` VM binary, `typeof WebAssembly` cannot be checked locally. NOT verified. My knowledge, not verified here: Hermes does not support WebAssembly, so the wasm variant (spike-wasm-pq.md) does not work on mobile RN without a WebView/another engine. Check: `typeof WebAssembly` in a dev client on a device.

## 6. RNG
`kaspa-mldsa` takes `getrandom 0.2.17` through `OsRandom` (`getrandom::getrandom(bytes)` -> error on failure); `generate_with_rng` and `sign_with_rng` return Err, there is no signature/key, and there is no deterministic/other fallback in the crate (FailingRandom test on the host). Backends (from the sources): iOS `apple-other.rs`; Android (aarch64/x86_64) `linux_android_with_fallback`: syscall getrandom(2), if unavailable (ENOSYS) /dev/urandom after polling /dev/random; errors are propagated. In practice generate() and signing worked on the Android emulator and iOS sim. RNG failure on mobile was not simulated. The production gate `require_signing_platform` blocks generate/sign everywhere except linux x86_64: mobile needs an owner decision on RNG qualification.

## Blockers / risks
1. Production platform gate (UnsupportedPaymentPlatform): owner decision.
2. ubrn exists only as 0.31.0-N (prerelease), docs are for RN 0.75/0.76; the combination with RN 0.89 / Expo 58 is not verified.
3. Expo Go is ruled out; a dev client/prebuild is needed.
4. kaspa-hashes build.rs has no android (x86_64); the wasm stack is in the mobile graph.
5. Seed in JS memory with fromSeed; zeroize on uniffiDestroy.
6. The Mac's internal disk is almost full: RN/Xcode/Gradle builds are impossible without moving to Transcend. Left on Transcend (can be deleted): android-sdk-spike (~6 GB), android-avd-spike, spike-ffi-target, spike-ffi-target-kat, emu.log, kat-build.log. Deleted by me: spike-wasm/target (995 MB, cache, can be rebuilt).

## Minimum for a check on a real device
1. Free up >=15 GB or work on Transcend. 2. Expo 58 project + dev client, ubrn (jsi or jsi2), xcframework (ios + sim) and jniLibs arm64-v8a. 3. Screen: generate, sign x100 (median/p95), verify, KAT per pq_payment_v1.json + the independent fixture, `typeof WebAssembly`. 4. One mid-range Android and one iPhone. 5. Decide on the RNG gate and seed storage (keystore -> Rust). Estimate: ~300-500 lines (screen, ubrn config, build scripts).
