# Spike: ML-DSA-87 in WASM versus ML-DSA-44

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; not independently re-verified. See Not verified notes inside.

---

# Spike: ML-DSA-87 vs ML-DSA-44 in Rust/WASM (2026-12-20)

Continuation of `spike-wasm-pq.md`. Hardware: Apple M1 Max, macOS 24.6, rustc 1.97.1, Node 26.15.1, headless Chromium 161 (chrome-headless-shell). N=300, message 200 B, warmup 20. The machine is not isolated (background load), maxima are noisy.

## How the level is chosen
The payment API (`PaymentKey`, `verify_payment`, `payment_commitment` in crypto/mldsa/src/payment.rs) is hard-wired to `MlDsa44` and `MlDsaLevel::Level2` (same on master). Level 87 is available only in the low-level legacy API (`generate_keypair(MlDsaLevel::Level5)`, `sign`, `verify`), which uses an expanded secret key (4896 B) and an empty context, i.e. NOT the path of ordinary payments.
To compare fairly, I did NOT use the legacy API: in `spike-wasm/wrapper87` I reproduced the logic of payment.rs directly on `ml-dsa =0.1.2`, generalised over the parameters (feature l44/l87): seed(32B) -> `SigningKey<P>::from_seed`, `expanded_key().sign_randomized(msg, "Qaspa/PQPayment/v1", OsRng)` (hedged), `verify_with_context`. Without kaspa-hashes/addresses and without the platform gate. Both levels were measured in one run with the same code. For real 87 in the product, `PaymentKey` has to be made generic over the level (not done now).

## Sizes (bytes)
| | ML-DSA-44 | ML-DSA-87 |
|---|---|---|
| public key | 1312 | 2592 (x1.98) |
| signature | 2420 | 4627 (x1.91) |
| seed | 32 | 32 |
| expanded secret (legacy) | 2560 | 4896 |

Verify of a corrupted signature -> false on both.

## WASM size (wrapper87, without kaspa-hashes; after wasm-bindgen, then wasm-opt -O3 binaryen 132)
| | 44 raw / gzip-9 / brotli | 87 raw / gzip-9 / brotli |
|---|---|---|
| wasm-bindgen | 131 959 / 37 926 / 30 893 | 140 083 / 39 032 / 31 466 |
| + wasm-opt -O3 | 90 790 / 32 364 / 26 394 | 97 926 / 33 292 / 26 755 |
The optimised files were run and pass the same bench in Node and Chromium (verify true, corrupted -> false). Difference 87 vs 44: +7-8 KB raw, ~+1 KB gzip. (In the previous spike, 135 951 B included the kaspa-hashes graph; here it is bare ml-dsa.) SIMD was not enabled.

## Time, ms (median / p95)
| operation | native 44 | native 87 | Node wasm 44 | Node wasm 87 | Chromium 44 | Chromium 87 |
|---|---|---|---|---|---|---|
| keygen_from_seed | 0.117 / 0.150 | 0.280 / 0.318 | 0.383 / 0.449 | 0.863 / 0.947 | 0.40 / 0.50 | 0.90 / 1.00 |
| sign (hedged) | 0.314 / 1.148 | 0.578 / 2.019 | 1.028 / 3.573 | 1.913 / 5.843 | 1.10 / 3.90 | 1.80 / 5.80 |
| verify | 0.089 / 0.101 | 0.217 / 0.252 | 0.279 / 0.347 | 0.651 / 0.744 | 0.30 / 0.40 | 0.70 / 0.80 |
87/44 ratios by median: keygen ~2.4x, sign ~1.8x, verify ~2.4x. Wasm vs native ~3.3x for both. Optimised (wasm-opt) wasm is within noise of the unoptimised one (Node 87 sign 1.955 / verify 0.887, on verify a p99 outlier of 21 ms - machine noise). Chromium: the timer is coarsened to 0.1 ms.

## Long tail of sign (rejection sampling)
| | median | p95 | p99 | max |
|---|---|---|---|---|
| native 44, n=300 | 0.314 | 1.148 | 1.611 | 2.334 |
| native 87, n=300 | 0.578 | 2.019 | 2.983 | 3.559 |
| native 44, n=5000 | 0.380 | 1.474 | 4.385 | 27.2 |
| native 87, n=5000 | 0.621 | 2.360 | 3.732 | 15.9 |
| Node 44, n=3000 | 1.188 | 4.750 | 11.19 | 333 |
| Node 87, n=3000 | 1.984 | 7.869 | 14.58 | 132 |
Conclusion: both 44 and 87 have a tail, p95 ~3.5-4x median for both (the structure of the rejection loop is the same). The 87 tail at p99 is no worse than 44 in relative terms; in absolute terms p99 on wasm is ~15 ms. The huge max values (132-333 ms) do not come from the algorithm: the expected number of ML-DSA iterations is a few units (per FIPS 204 about 4.25 / 3.85 for 44 / 87 - figures from my memory, not re-checked), 100+ ms are OS/GC pauses on a loaded machine; they reproduce on 44 too. It does not matter for UX, but for signing timeouts budget a margin >= 50 ms on wasm, not exactly the median.

## Memory
- Native, max RSS of the whole bench process: 2.80 MB (44) vs 4.64 MB (87) (including loading and measurement vectors).
- Wasm linear memory (same in Node/Chromium): start 1 114 112 B (17 pages, of which ~1 MiB is Rust's default shadow stack), after the bench 1 245 184 (44) vs 1 441 792 (87). Heap growth ~0.13 MB vs ~0.33 MB. Peak stack was not measured separately (the stack in wasm is fixed at 1 MiB by the linker; I did not measure the exact peak).

## Summary table 44 vs 87
| | 44 | 87 | 87/44 |
|---|---|---|---|
| pk / sig / seed | 1312 / 2420 / 32 | 2592 / 4627 / 32 | 1.98x / 1.91x / 1x |
| wasm raw (opt) | 90.8 KB | 97.9 KB | +8% |
| wasm gzip (opt) | 32.4 KB | 33.3 KB | +3% |
| sign median native / Node / Chromium | 0.31 / 1.03 / 1.1 ms | 0.58 / 1.91 / 1.8 ms | ~1.8x |
| verify median native / Node / Chromium | 0.09 / 0.28 / 0.3 ms | 0.22 / 0.65 / 0.7 ms | ~2.4x |
| keygen median native / Node | 0.12 / 0.38 ms | 0.28 / 0.86 ms | ~2.4x |
| sign p99 (Node, n=3000) | 11.2 ms | 14.6 ms | - |
| wasm memory after work | 1.19 MiB | 1.37 MiB | +0.18 MiB |

## Consequences for mobile (from sizes only; speed on devices was not measured)
- Speed: I give no numbers. The desktop 87/44 multipliers (sign ~1.8x, verify ~2.4x) carry over relatively, but absolute values must be measured on the device; JSC without JIT and Hermes (without wasm) remain an open risk from the previous spike.
- Public key 2592 B and signature 4627 B: a transaction with N inputs carries N signatures+keys; ~7.2 KB per input vs ~3.7 KB (key+signature) for 44. This is heavier for history storage, traffic and the tx cache on the device (~2x).
- QR (max v40-L ~2953 B binary), raw bytes only: pk 1312 B (44) and 2592 B (87) and the 44 signature = 2420 B fit in one QR (2420 and 2592 are close to the limit), the 87 signature = 4627 B does not fit (at least 2 frames). Encoding and envelope add size on top of this (not measured); a full transaction for air-gap (for 44, signature+pk = 3732 B already for one input, which is more than one QR) will require an animated multi-frame QR. A 32 B seed and a 32 B address/commitment (bech32 ~67 characters) fit in one QR without problems, so backup via seed/address does not depend on the level.
- UI: the public key must not be shown to the user; show only the address (commitment, fixed length, does not depend on the level). The key/signature are not printed and not typed in by hand.
- Storage: the seed (32 B) is identical for both levels, so backup/recovery does not grow. The size of the pubkey/signature cache in the wallet DB grows ~2x.
- The level must be built into the format (suite/level byte in payment/record), because pk/sig sizes differ and validation goes by length.

## Artifacts
Code: `/private/tmp/claude-501/-Users-belief-dev-projects-qaspa/faedb808-20c0-4cb0-8990-8a32ec1f434a/scratchpad/spike-wasm/wrapper87` (Cargo.toml, src/lib.rs, examples/bench.rs). Binaries/pkg/benches: `/Volumes/Transcend/qaspa-spike-r2` (pkg-l{44,87}-{nodejs,web}[-opt], opt-l*.wasm, bench-node.js, pw/run.mjs, index.html, bench-l44/l87). My target directory (100 MB) was deleted; the rest of the directory's contents (android-sdk, spike-shell and others) are not mine, I did not touch them. The main Qaspa tree was not changed.
