# Spike: ML-DSA signing in WASM

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Spike: Qaspa PQ signing in WASM (2026-12-19)

Working copy: `spike-wasm/repo` (git worktree origin/master fc86494d8, main tree untouched). Wrapper: `spike-wasm/wrapper`. Everything is in `.../scratchpad/spike-wasm/`.

## 1. Crates
- `crypto/mldsa` (`kaspa-mldsa`) - ML-DSA-44 (FIPS 204) via RustCrypto `ml-dsa =0.1.2` (features alloc, rand_core, zeroize). Wallet path: `PaymentKey::{generate, from_seed(32B), public_key, seed, sign}`, `verify_payment`, `payment_commitment` (keyed BLAKE2b-256 of suite||pk, domain QaspaPaymentKeyV1, via `kaspa-hashes`). Signing context `Qaspa/PQPayment/v1`, hedged (randomized) signing.
- `crypto/addresses` - address: `Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, commitment)` -> a string like `qaspa-dev11q...` (bech32, prefix qaspa-dev1).
- mldsa dependencies: kaspa-hashes (pulls wasm-bindgen, workflow-wasm, kaspa-utils), hkdf, sha3, getrandom 0.2 (js), rand. rayon/std::thread do not get in the way.
- The workspace already has `wasm/` (kaspa-wasm SDK), not investigated.

## 2. Build for wasm32-unknown-unknown
Successful, 56 s (rustc 1.97.1, the rustup target installed, network available). No dependency blockers.
Important findings:
1. **Platform gate**: `PaymentKey::generate/sign` return `UnsupportedPaymentPlatform` everywhere except linux x86_64 (`require_signing_platform`, payment.rs). For the spike I removed the gate ONLY in the copy (`Ok(())`). Without this, signing does not work at all on wasm/macOS/mobile; this is a deliberate limitation (entropy qualification). A TS wallet needs an owner decision: how to qualify the wasm/Node/mobile RNG and lift the gate. `from_seed`/`verify_payment` are not behind the gate.
2. The workspace pins `wasm-bindgen =0.2.100` (not the latest 0.2.106); the CLI had to be installed with `cargo install wasm-bindgen-cli --version 0.2.100 --root spike-wasm/tools`. The global wasm-bindgen 0.2.106 and wasm-pack 0.13.1 are incompatible by schema version.
3. Randomness: getrandom 0.2 with feature `js` (already enabled in the workspace) -> crypto.getRandomValues / node crypto. Works in Node and Chromium (generate_seed/sign checked). `getrandom03` with `wasm_js` is also in the workspace.

Commands:
```
cd spike-wasm/wrapper; export CARGO_TARGET_DIR=$PWD/../target
cargo build --release --target wasm32-unknown-unknown      # opt3, lto, cgu=1, panic=abort
../tools/bin/wasm-bindgen --target nodejs --out-dir ../pkg-node ../target/wasm32-unknown-unknown/release/qpq_wasm.wasm
../tools/bin/wasm-bindgen --target web    --out-dir ../pkg-web  (same)
cargo run --release --example bench      # native
node ../bench-node.js ; (cd ../pw && node run.mjs)          # Node 26.11.0 and Chromium 156 headless
```

## 3. .wasm size
| variant | raw | gzip -9 | brotli |
|---|---|---|---|
| cargo output (with debug/names) | 748 478 | 182 867 | 116 696 |
| after wasm-bindgen (pkg) | 198 211 | 57 419 | 46 293 |
| + binaryen wasm-opt -O3 (npm binaryen) | 135 951 | 49 121 | - |
The functionality of opt.wasm was not run separately. SIMD was not enabled.

## 4. Sizes
pk 1312 B, signature 2420 B, seed 32 B, commitment 32 B; address `qaspa-dev11q...` (~67 characters). Verify on a corrupted signature -> false.

## 5. Benchmark (N=300, 200 B message, warm-up 20; Apple M1 Max, arm64, macOS 24.6)
| operation | native Rust median / p95 | Node 26 wasm median / p95 | Chromium 156 wasm median / p95 |
|---|---|---|---|
| keygen_from_seed | 0.119 / 0.146 ms | 0.386 / 0.419 | 0.400 / 0.500 |
| sign (hedged) | 0.307 / 1.103 | 0.994 / 3.556 | 1.000 / 3.400 |
| verify | 0.093 / 0.095 | 0.280 / 0.298 | 0.300 / 0.400 |
| address (commitment+bech32) | 0.002 | 0.003 | - |
| generate_seed (RNG+keygen) | - | 0.389 / 0.423 | 0.400 / 0.500 |
Wasm is ~3.1-3.3x slower than native. Signing has a tail (p95 ~3.5x median) because of ML-DSA rejection sampling (max 6 ms). Chromium: the timer is coarsened to 0.1 ms, the figures are approximate. This is negligible for wallet UX: signing a tx with 100 inputs takes ~0.1-0.4 s in wasm on M1 Max.

## 6. Zeroize / memory (observations, not an audit)
- `PaymentKey` holds `ml_dsa::SigningKey` with feature zeroize (wipes the seed and expanded key on drop) and `Zeroizing` for intermediate seeds; there is no public Clone/Serde. `seed()` hands out a borrow.
- Wasm linear memory: after `Key.from_seed(seed)` 1 copy of the 32B seed was found in memory, after `sign` - 1, after `key.free()` - 0 (scan by `memscan.js`). The scan did not distinguish the key's copy from the copy of the wasm-bindgen argument; the expanded key and intermediate signing buffers (stack/heap) were not scanned. Wasm memory is not protected from JS (any code on the page can read `memory.buffer`), there is no mlock/page protection, and we do not control swap or memory snapshots. Copies on the JS side (Uint8Array seed) are outside Rust's control.
- Constant-time: wasm gives no constant-time guarantees (JIT/Liftoff/TurboFan can change timings); the CT properties of ml-dsa 0.1.2 on wasm were not checked. Not measured.

## 7. Mobile performance
NOT MEASURED (no devices, Hermes/JSC not run). Hermes does not support WebAssembly at all (mobile RN will require a napi/uniffi native module or a JSC/V8 wrapper); iOS JSC supports wasm, but without JIT in a number of modes (interpreter) - substantially slower. I do not estimate numbers; for orientation, only the fact: wasm on desktop is ~3x of native, and weak phone cores and the lack of JIT will add a further multiplier that has to be measured on a device.

## 8. Conclusions for the architecture
- Rust core -> wasm is realistic: builds without changes to dependencies, ~136-198 KB, tens of thousands of signature operations per minute.
- The blocker is not technology but policy: the `UnsupportedPaymentPlatform` gate and the lack of RNG qualification for wasm/Node/mobile; an owner decision is needed (I did not invent one).
- Moving it into a separate wasm crate without kaspa-hashes/workflow-wasm is possible (they are currently in the graph because of QaspaPaymentKeyHash), which would shrink the graph.
- The wasm-bindgen version is pinned by the workspace (0.2.100): record this in CI/docs.
