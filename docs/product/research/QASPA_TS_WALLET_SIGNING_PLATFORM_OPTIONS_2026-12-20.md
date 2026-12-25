# Signing on different platforms: options for the owner and for reviewing agents (20 Dec 2026)

Status: options only, NOT a decision. The owner said (20 Dec): "unsure how best to do signing across operating systems; write the options, another agent will think about these questions too". Related decision item: D05 (RNG profile, claimed security category). Do not change consensus, the platform gate or any D-item from this document.

## 1. What blocks signing today (verified in code and docs by research subagents)
- `crypto/mldsa/src/payment.rs` lines 88-90: `require_signing_platform` allows `PaymentKey::generate` and `sign` only on linux x86_64 (`cfg!`). `from_seed`, `verify_payment` and `payment_commitment` are not gated.
- Reasons recorded: OS RNG is not qualified as an approved random bit generator (RBG). The ML-DSA-44 category 2 claim needs an approved RBG of at least 192-bit strength; with an approved RBG of 128 to below 192 bits the claim drops to category 1; an unqualified RNG, or one below 128 bits, does not establish category 1 either (decision D05, OPEN_DECISIONS.md around line 228); `ml-dsa 0.1.2` has no independent audit and earlier versions had a timing advisory (CVE-2026-22705); tests on one platform do not certify another; the controlled `pq-devnet-1` profile is linux x86_64 only.
- Where documented: PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md section 9, DECISION_REGISTER.md (D05), PROTOCOL_BOUNDARIES.md around line 277 (recipe PB-05), QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md around line 263 (browser wasm signing rejected as the main path).
- Spike facts: the crate compiles to wasm32 without dependency changes (~56 s); sign ~1 ms median in Node and Chromium on an M1 Max (native ~0.3 ms), wasm 136 KB after wasm-opt; the UniFFI crate builds for iOS, iOS simulator and Android arm64; KAT corpus passed on an Android emulator; no real-device timing exists. `x86_64-linux-android` does not build (one-line build.rs fix in crypto/hashes).

## 2. What must be true on ANY platform before signing is enabled (from the research)
1. Owner decision on the RNG profile and the claimed security category (D05).
2. An explicit platform matrix replacing `cfg!`.
3. Per platform chain: generate, seed export/import, commitment equality, hedged sign, verify, acceptance by a node, plus negative tests where the RNG fails (must return an error, not a deterministic fallback).
4. ACVP/KAT, Wycheproof and cross-language vectors run on the actual artifact (wasm, napi addon, mobile library).
5. Independent review of `ml-dsa` and of zeroization / secret copies.
Platform-specific concerns: wasm linear memory is readable from JS and has no reliable zeroize or constant-time guarantee; ARM (iOS, Android) needs a separate timing check (hardware division); mobile devices are unmeasured.

## 3. Options
### Option S1 - staged enablement by platform (research recommendation, unvalidated)
Order: (1) Linux x86_64 desktop via an Electron main-process/UtilityProcess addon (napi), already allowed by the gate; (2) macOS and Windows desktop with the same Rust crate built natively and the OS CSPRNG; (3) iOS and Android through a native module (UniFFI via ubrn prerelease, fallback Expo Modules API + classic UniFFI); (4) web: watch-only or limited, wasm signing only if the owner accepts the memory/XSS risk.
Pros: matches risk order, reuses one Rust crate. Cons: a long period with no mobile or web signing; each stage needs its own evidence. Rough effort: platform matrix and per-target tests 200-400 lines Rust/CI plus bindings.

### Option S2 - sign only on a trusted device or local service
The TS wallet (web/mobile/any OS) builds an unsigned transaction and a Linux x86_64 trusted signer (desktop app, local service or remote device) signs it; other platforms stay watch-only plus coordinator. Pros: works under today's gate. Cons: poor UX for a consumer wallet, extra transport and pairing security design; not a long-term answer for mobile. (Author's idea, not researched.)

### Option S3 - define and claim one RNG profile for all platforms now
Owner decides D05 so that the OS CSPRNG (getrandom: Apple, Android, Windows BCrypt, Linux) is accepted under a documented profile with hedged signing, then enables all native targets together with KAT and negative RNG tests. Pros: fastest path to cross-platform signing. Cons: needs a security/crypto owner decision and possibly a lowered or differently worded security claim; the audit of `ml-dsa` still outstanding. (Author's idea, not researched; the claim wording is the owner's decision.)

### Option S4 - one Rust signing service per platform class behind the same port, qualification per class
Treat desktop-native, mobile-native and wasm as three qualification classes, each with its own evidence pack and its own flag in the matrix; enable classes independently. Pros: clear ownership of evidence; wasm can stay disabled forever. Cons: three surfaces (wasm-bindgen, napi, ubrn/UniFFI); the critic suggests one UniFFI crate with KAT in CI per artifact to reduce this.

## 4. Questions for the reviewing agent and owner
1. Which RNG profile and category claim is acceptable (D05)? Who qualifies the OS CSPRNG per platform?
2. Is a staged order (S1) acceptable, or is mobile signing needed in the first release?
3. Should web ever sign, or stay watch-only with signing delegated to desktop/mobile (S2 for web only)?
4. Can the signing API be transaction-level so that the Rust core (or the Electron main process) computes the confirmation summary and the secret never reaches JS?
5. Which components need an independent audit before any non-Linux platform is enabled (ml-dsa, the FFI layer, the napi addon)?
6. Real-device evidence: which devices and what timing target (research target: sign <= 20 ms on a mid-range Android)?

## 5. Related owner decisions recorded 20 Dec
- Variant D accepted: in production builds of the wallet Live Module Updates are OFF by default on all platforms (as on mobile) and ON in development and staging. The architecture stays LMU-based and ready; enabling LMU in production needs a separate decision and plugin isolation. The separate trusted signing window was judged too complex and is not proposed as the main path.
- Operation-level ports with opaque handles and a Rust-computed (or main-process) confirmation summary remain recommended independently of LMU.
