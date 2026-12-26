# Spike: wallet-core on iOS/Android via UniFFI

Status: research evidence from a spike agent, not an owner decision. Date: 20 Dec 2026. Source revision: master 2e192a382. iOS simulator and Android emulator only, no physical devices.

---

# Spike: wallet-core through Expo Modules + classic UniFFI (2026-12-20), PARTIAL

Status: steps 1-2 done, step 3 (launch in simulator/emulator, screenshots) NOT completed: the Mac's main disk became 100% full (363 MiB -> 0), tooling stopped running commands. Everything below that is not marked "verified" is not verified.

Worktree: /Volumes/Transcend/qaspa-spike-r2/spike-uniffi/repo (detached origin/master 2e192a382; Cargo.toml/Cargo.lock/crypto/hashes/build.rs changed ONLY there). Crate: repo/spike/qwallet-ffi (lib.rs ~190 lines). Expo module: /Volumes/Transcend/qaspa-spike-r2/spike-shell/apps/app/modules/qwallet (app/index.tsx replaced, original in spike-uniffi/index.tsx.orig). Logs: spike-uniffi/logs.

## 1. Facade (verified: compiles)
UniFFI 0.33.0 (stable, proc-macros, bindgen swift+kotlin), tokio runtime via `async_runtime="tokio"`. `QWallet` (uniffi::Object, opaque handle): open_or_create(name,password) (the password goes into Rust once, is kept as a Secret inside), connect(url), balance, new_address(op), key_count, list_operations, generate_keys, send -> direct calls of Wallet::pq_*; 0 payment logic in the facade. Typed WalletError (UnsupportedPlatform, WrongPassword, NotConnected, ConnectFailed, InvalidInput, InsufficientFunds, Storage, Other) -> Exception/CodedException with code ERR_* in Swift/Kotlin.
Findings on the contract:
- The gate is not reached in pq_send without keys: keys are created by pq_generate_keys -> PaymentKey::generate, which is already closed by the gate. On iOS/Android/macOS not a single key can be created, so new_address/send are unreachable; a clean error will be at generate_keys. Further, the gate in pq_send is visible only when keys with UTXOs exist (pq_balance first requires a node).
- wallet-core flattens MlDsaError into Error::Custom(String): the gate error type is determined only by the message text ("PQ payment signing requires the native Linux x86_64..."). A typed variant is needed in wallet-core.
- Storage: `set_default_storage_folder` = process-global `static mut`, once before any call => one profile directory per process (OnceLock in the facade).
- The `close` method conflicts with Kotlin AutoCloseable.close() (Conflicting overloads); renamed to `shutdown`.

## 2. Cross-compilation of wallet-core (default-features=false, + wRPC client + LocalStore), rustc 1.97.1, release thin-LTO/strip=true repository profile, cold cache on a slow Transcend (4.5 MB/s, figures inflated)
| target | result | time | size |
|---|---|---|---|
| aarch64-apple-ios-sim | OK | 46 min (cold); incremental facade rebuild 7 min | .a 270 MB (static, before linking), .dylib 16.2 MB stripped |
| aarch64-apple-ios | OK | 18 min | .a 270 MB, .dylib 16.2 MB |
| aarch64-linux-android (NDK 27.1, api24) | OK | 31 min | .so 17.8 MB stripped |
| x86_64-linux-android | FAIL without a fix; OK with one line | 3.5 min until failure; 26 min after the fix | .so 19.3 MB |
x86_64-android blocker (the only one): crypto/hashes/build.rs `"linux" =>` -> `"linux" | "android" =>` (1 line, applied only in the worktree).
There are NO blockers from C dependencies: secp256k1-sys, ring, blake/keccak build with Apple clang and NDK clang; tokio rt-multi-thread, getrandom (apple-other / linux_android), std::fs paths, the wRPC WebSocket client (TLS) compile without changes. No runtime check of TLS/WebSocket was done. Note: default-features (wasm32-sdk) on mobile targets were NOT checked; default=false is enough. The graph pulls wasm-bindgen/js-sys/web-sys/indexed_db_futures (dead weight, ~part of the 16-18 MB). bindgen works from the stripped .dylib (UniFFI metadata is preserved with strip=true).
Once rustc 1.97.1 crashed with an ICE on aarch64-android during a rebuild (query optimized_mir `console::utils::style`) after the build.rs change; a repeat was started, the result is unknown.
ICE and cold times: on a normal SSD they are expected to be several times smaller.

## 3. Expo module: LAUNCH VERIFIED (iOS sim arm64, Android emulator arm64 API 36, release builds)
Screenshots: /Volumes/Transcend/qaspa-spike-r2/spike-uniffi/shots (ios-1..4, and-1..4). The app runs the scenario itself at start; the Rust code is one and the same on both platforms.
Results (identical on iOS and Android):
- Profile creation in the sandbox: initStorage + open OK (iOS 237 ms, Android 652 ms), wasCreated=true, directory in the app sandbox (iOS Application Support/qwallet, Android files/qwallet).
- generate_keys: typed error code=ERR_UNSUPPORTED_PLATFORM ("PQ payment signing requires the native Linux x86_64 ..."), keyCount stays 0. newAddress before that: ERR_OTHER "No covered Receive payment key". send with an invalid address: ERR_INVALID_INPUT (does not reach the gate).
- connect to ws://127.0.0.1:9: ERR_CONNECT_FAILED ("Connection refused", 3-8 ms), without a crash; isConnected=false; balance without a node: ERR_OTHER (RPC "WebSocket is not connected"; no typing, needs ConnectionLost/NotConnected).
- Persistence: after kill (simctl terminate / am force-stop) and a relaunch wasCreated=false on both platforms (profile and password picked up). There are no keys, so preservation of keys/operations is not verified.
- Background/foreground: iOS process is the same (pid 40244 before and after going to springboard); Android pid is the same after HOME and return (4072). OS stop/kill in the background and async tasks in the background were not checked.
- From earlier data: UniFFI async calls (connect/balance) work through tokio on both platforms.
What had to be fixed in the glue (not in Rust): iOS: a single modulemap in hdr/ (xcframework without Headers, remove HEADER_SEARCH_PATHS, user_target_xcconfig SWIFT_INCLUDE_PATHS for the app target, clean the old XCFrameworkIntermediates with Headers); the CocoaPods script does not copy a library xcframework (the .a is needed in XCFrameworkIntermediates manually, or vendored_libraries). Android: R8 in release requires -dontwarn java.awt.** for JNA + keep com.sun.jna.**, uniffi.**. Stale bindings (Swift/Kotlin) were the cause of false errors after the close->shutdown rename; UniFFI metadata exists only in the dylib, not in the stripped Android .so (generate from the iOS dylib). Approach: the script must regenerate bindings from the current build.
Sizes: Android release APK 47.4 MB (arm64 only, including RN/Hermes, .so 17.8 MB); iOS .dylib 16.2 MB.
Not verified: x86_64 Android at launch, physical devices, the chain with a real node (devnet), watch/callback, zeroing of secrets, memory/battery consumption, iOS release on a device (simulator only), signing.

## 4. Architectural conclusions (reasoning + code, not measurements)
- Async: UniFFI-async + the tokio feature creates one global tokio runtime per process inside the dylib; Swift/Kotlin await the future without blocking a thread. Wallet::start() spins up internal tasks (utxo processor, rpc client) on the same runtime. wallet-core uses workflow-core/async-channel, so callbacks/watch (pq_watch takes FnMut) must be wrapped in UniFFI into a callback interface or polling; not done in the spike.
- Secrets: password -> Secret inside Rust (opaque QWallet), only DTOs with strings/numbers go out; the keys' seed is not exported. Residual: the password passes through a JS string at open (input directly into a native screen, or passing from secure-store by native code, is needed); zeroing of the Secret on drop was not checked.
- Size: +16-18 MB per ABI into the app (stripped), the .a 270 MB is only intermediate.
- Gate: blocker No.1 remains; as an error it surfaces cleanly (typed), but is recognized by text.

## What is needed next
1. Free up the main disk (it was 99-100% and is now 0: I did not delete others' files and could not check myself who filled it; possibly Xcode/Gradle/cargo caches on the internal disk).
2. Allow xcodebuild ARCHS=arm64, gradle assembleRelease, launch, take screenshots, restart/kill, persist.
3. A typed gate error in wallet-core; a decision on watch callbacks; the prepare/sign split.
