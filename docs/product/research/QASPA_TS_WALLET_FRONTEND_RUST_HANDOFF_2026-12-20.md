# Handoff: Qaspa TypeScript wallet (frontend stack, embedding the Rust wallet-core, payment confirmation)

Date: 20 December 2026; targeted update on 21 December against master `d3bfb8c6597569d40de74561051723d3ad2cb947`. The historical studies and spikes below keep their original revisions and are not considered verified on the new master. Document status: handoff for the next agent. It is a digest of facts, the owner's decisions and open questions. The document itself is NOT a decision and creates no D-items, packages, CI gates or consensus fields (AGENTS.md: research is evidence, not normative specifications).

Branch and PR: `docs/ts-wallet-platform-research`, draft PR https://github.com/qaspa-org/qaspa/pull/133 (documents only, no merge). Worktree: `<repo>`. Main checkout: `<repo>` (branch master).

Read in this order: section 0 (rules), 1 (what is decided), 2 (what is only proposed), then the technical sections needed. Section 11 contains all open questions, section 12 everything unverified.

---

## 0. Working rules, mandatory for any agent

Source: the repository `AGENTS.md` and the owner's global instructions.

- The owner speaks Russian, answer them in Russian. Short summaries, without intermediate chronicle.
- Do not tag, mention or link the original Kaspa project and its maintainers in Qaspa issues/PRs/comments. Code provenance in plain text only: commit SHA and file path. Publish nothing in upstream repositories.
- Do not create new D-items, packages, CI gates, consensus fields and implementation branches without an explicit owner decision.
- Do not remove the signing platform gate (`crypto/mldsa/src/payment.rs:88-90`), do not change consensus, D05 and the wallet format "for the sake of a spike".
- Commits: in the name of the current user from the repository's local git config (`iliya <iliyazelenkog@gmail.com>`), without mentions of AI and Claude, without Co-Authored-By, without overriding user.email via `-c`. Commit only explicit paths: `git commit -- <files>`, never `git add -A`.
- New PRs Draft only. Merge only with the owner's explicit approval. Destructive git commands (`checkout --`, `restore`, `reset --hard`, `clean -f`, `stash drop`, `branch -D`) are forbidden.
- Do not leave comments on GitHub and do not take significant actions without permission. On GitHub write in a friendly way, in human language, without long dashes and "smart" quotes.
- Install only the latest stable versions, without alpha/beta/RC/canary, unless the owner asked otherwise.
- Unit tests only for what is most important and risky. ORM instead of raw SQL.
- Assessment of options in answers to the owner: `🎯 N   🛡️ N   🧠 N` and an approximate number of lines. Do not add to comments to other people.
- Before builds check free space; historical data and administrative information are in the [appendix](QASPA_TS_WALLET_HANDOFF_ADMIN_APPENDIX_2026-12-21.md). The current general and project instructions apply.
- Another agent of the owner works in parallel in the same worktree on plugins/SPI. It contains UNCOMMITTED files of others (see section 10.4). Do not touch, do not commit, do not revert.

---

## 1. What the owner decided (the original text of the decisions, not my assumptions)

1. Wallet in TypeScript: Expo + react-native-web + Electron. Tauri is explicitly excluded. The Flutter wallet is frozen and will be removed later. We are not touching the Explorer now.
2. Security boundary: signing and keys only in the Rust core. Plugins and live updates for UI only. Non-replaceable screens: send confirmation, backup, mnemonic.
3. Option D accepted ("ok"): in production wallet builds Live Module Updates (LMU) are off by default on all platforms (as on mobile), on in dev/staging. The architecture remains based on LMU. A separate signing window was judged too complex and not the main path.
4. A universal Plugin SPI (not only for the wallet). Id separator in plugins: `/`. The dev inspector comes later and is agent-oriented. Fewer tests, only key ones. Record doubts "as they are", even after the critic.
5. The history of renaming the backend template and of the checks has been moved to the [administrative appendix](QASPA_TS_WALLET_HANDOFF_ADMIN_APPENDIX_2026-12-21.md).
6. TypeScript: option A accepted. TypeScript 7.1.2 everywhere in the new wallet, Oxlint with type-aware checks (oxlint-tsgolint), Jest with babel-jest. Two TS versions at once are not needed. The organisation's rule "TypeScript >= 7.0.2, including embedded compiler APIs" is adopted for the new wallet. The organisation's whole Engineering Quality Standard does not automatically extend to Qaspa. `expo.install.exclude` for typescript is allowed only with a documented justification and a compatibility check at every Expo update. It is not required to cover all typescript-eslint rules one to one.
7. Rust spikes are allowed, split into three independent parts: Electron Linux x86_64 via napi-rs; iOS/Android via Expo Modules + classic UniFFI; separate design of payment confirmation. No real funds, no removing the gate, isolated.
8. Decisions on confirmation design (passed on from the owner, section 7):
   - We do not show the change address to the user. We show the change amount and the text «Will return to your wallet». The change address, commitment and fingerprint stay inside Rust.
   - For the next desktop spike an asynchronous system dialog called by Electron main was accepted; Rust must form the full summary (network, full recipient address, amount received, fee, total debit, change). The renderer may request the display but must not itself assert consent; we do not make a separate signing window. In the original renderer run the dialog was replaced by a test seam. Later, on Linux/Xvfb, a real dialog with a Rust estimate was launched; its binding to the actually signed transaction is not ensured (§8).
   - The 1R-v4 format was chosen (a separate `Reserved` state, format version 4), straight for the product implementation. We do not implement the intermediate 1R-v3. Old binaries must cleanly refuse to open the new format. The new client reads old wallets and backups. We do NOT tie the migration to ML-DSA-87: the storage format version and the crypto algorithm version are independent.
   - Confirmation is recorded together with `Signed`, without a separate consent record before signing, under five conditions (section 7.4). This interpretation has to be reflected in the Phase 1 documentation (only as proposed text, the files were not edited).
   - Journal compaction: a 75% threshold as a preliminary threshold for warning and starting compaction; a 7-day window as initial, only for cancelled unsigned operations, counted from the moment of cancellation; final values after measurements. Compaction is not considered a solution for long-term capacity.
   - The `WALLET_RECOVERY.md:120` contract is preserved: after a durable reservation the change key is NOT returned to `Fresh` on cancellation.
   - D1 is the architecture with an addon in Electron main and weak isolation; for its first spike a system dialog from Electron main was chosen. D1 is accepted only for Devnet and Testnet without real funds. For money releases the target architecture is D2 (a separate Rust agent inside the application, started automatically, with platform key protection and independent native confirmation). Limiting the payment amount is not considered compensation for D1's weak isolation. The OS keystore protects local access, recovery of funds after loss of the device must remain independent of it. Work out Linux separately, do not promise equal protection on all OSes before practical verification.
   - The wording "strong isolation on mobile" is considered a hypothesis until real native modules are checked.
   - v4 needs to be reconciled with `docs/product/execution/PQ_ROOT_WALLET_PLAN.md:343` (a "v4" for mnemonic/root-recovery is proposed there too) and a verifiable checkpoint before the irreversible migration needs to be designed. A recommendation to "make an export" in the release notes is not enough.
   - The four clarifications on the napi spike (stop(), sandbox, full_hash, lost response) were carried out on the original revision (section 8); the stop fix later went into master.

---

## 2. What is only proposed (NOT an owner decision)

- A single Expo application for iOS/Android/web (static RNW export) plus Electron loading the exported web build over the privileged `app://` scheme with fallback to `index.html`. Approved by the critic (GO), not explicitly recorded by the owner apart from Electron+Expo+RNW.
- Platform capabilities through runtime-injected ports with `capabilities()`: SecretVault, UserPresence, QrScanner, QrEncoder, ClipboardGuard, ScreenGuard, AppLifecycle, DeepLinks.
- UI: own branded design and a library-independent component API, each component in a separate folder. Base UI and Ark UI + Zag are equal web candidates; React Native Reusables and Tamagui are also being studied. The final choice is not made. Estimates, runs and limitations are in the [comparative report](QASPA_TS_WALLET_UNIVERSAL_UI_DECISION_PREPARATION_2026-12-21.md).
- Plugin design: typed `definePoint`/`contribute`, owner-prefix id `<moduleId>/<local>`, order via `ordering: set|grouped|chain`, `placement`, `layout`, ContributionGuard, trust tiers (in detail in `QASPA_TS_WALLET_PLUGIN_SPI_HANDOFF_2026-12-20.md` and `..._PLUGIN_SLOT_ORDER_REGISTRY_ISOLATION_...`). The owner confirmed only the `/` separator.
- A thin TS client over a narrow Rust facade: `prepare_payment` → plan, confirmation, `sign_and_submit`, balance/keys/backup. Payment logic is not duplicated in TS. This is my recommendation and the critic's, there is no formal owner decision on "thin client vs partial logic in TS".
- Mobile bridge: Expo Modules API + classic UniFFI (not the prerelease `uniffi-bindgen-react-native` 0.31.0-8, it violates the owner's rule about pre-releases).
- S1/S4 signing platform matrix (section 8). Decision D05 is not taken.
- Creation of `typescript-frontend-template`: NOT created, waits for stack confirmation (section 10.5).

---

## 3. The whole architecture (proposed)

```
Shared TS UI (Expo Router, RN screens, tokens)
   -> narrow WalletClient contract (TS types, no secrets)
      -> Electron: napi-rs addon in main (D1 for Devnet/Testnet) / separate Rust agent (D2 for money)
      -> iOS/Android: Expo Modules + UniFFI
         -> Rust Wallet (existing wallet-core): PaymentPlan, operation journal,
            storage/recovery, signing core (crypto/mldsa)
```

- Web: no private keys, only public data and draft preparation. The final plan is built by the trusted wallet. Web watch-only is NOT automatic: `pq_balance` requires a Secret, issuing an address reserves a key covered by a backup (`payments.rs:426-443`), a separate public view is needed.
- Secrets (seed, password, mnemonic, keys) never pass through JS, including Electron main. In the spike `open(path, secret)` takes the secret from a file inside Rust, which is unacceptable for the product (an opaque handle is needed).
- Confirmation: in the D1 spike Electron main showed a real system dialog with a Rust estimate; an automatic click and a Devnet payment were checked on Linux/Xvfb, repeated on the verified master `c217e466` ([result](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md#t-addendum-21-december-repeat-of-the-electron-devnet-e2e-on-the-verified-master)). The estimate is not bound to the subsequent transaction: on a state change the shown change may become stale (§8). D2 is a separate Rust agent with independent native confirmation. A universal `confirm(plan_id, true)` from JS is not accepted in production (§7.9).
- Shared code: 72% without the Electron layer (215/299 lines of spike code), 49% with it (reviewer's estimate). The sample is small, it cannot be used as a forecast of product cost.

---

## 4. Frontend stack: facts and limitations

### 4.1 Versions checked in spikes
Expo 58.1.4 (SDK 58), React Native 0.88.2, react-native-web 0.21.4, Electron 45.8.2 (Node 24), Base UI 1.10.0, TypeScript 7.1.2, oxlint 1.98.0 + oxlint-tsgolint 7.1.2000, jest 30.5.2 + babel-jest (Babel 8 does not fit, 7.29.x is needed), typescript-eslint 8.76.0 (not used), uniffi 0.33.0, napi-rs.

### 4.2 What is confirmed by runs
- Web export ~394 KB gzip. Expo Router works under `app://` (spike). axe: 0 violations.
- In the original limited screen a test strict CSP worked: `style-src 'self' 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='` (hash of the empty string) + Base UI `CSPProvider disableStyleElements` + an extracted `expo-reset`: 332 RNW rules, 0 violations. The variant without the hash: 0 applied rules and 1 violation. CAVEAT: `csp-test.mjs:14-17` has no assertions, and the default `main.ts:17` still contains `unsafe-inline`.
- A repeat on 21 December with assertions and a negative control on a test copy of Electron main confirmed the result for one screen; the original configuration and production are not qualified. More: [UI choice preparation](QASPA_TS_WALLET_UNIVERSAL_UI_DECISION_PREPARATION_2026-12-21.md).
- iOS and Android build and launch. For iOS on Xcode 26.3 a 2-line patch is needed (`UncheckedSendable` in `expo-modules-jsi` `JavaScriptObject.swift`; fixture `docs/product/research/fixtures/ts_wallet_spike_shell_jsi_slot.patch`). Expo SDK 58 officially requires Xcode 26.4+ (macOS 26.2), the machine has macOS 15.6.1.
- Defects in the spike: the header overlaps the status bar (fixed with `useSafeAreaInsets` in the `spike-ts7` copy), the «Asset» label on web was serif (no `fontFamily` in `Select.web.tsx:15`, fixed by adding `font.family` to the tokens; the id is also hardcoded). Not checked: keyboard, large fonts, VoiceOver/TalkBack, long localised strings, entering a decimal comma.

### 4.3 TypeScript 7.1.2 (spike `spike-ts7`)
- `tsc --noEmit` passes with 0 errors for the default config and for `moduleSuffixes [".native",""]` (this is how native files are checked too), `apps/desktop` is clean.
- `expo export -p web` and `-p ios` (Hermes `.hbc` 2,5 MB) pass. `expo start` serves `/send`, 0 errors in the console. `app.config.ts` loads (Expo 58 has explicit support for the TS 7.1 API via `typescript/sync`).
- Typed routes are generated, a wrong `href` is caught by TS2322.
- `expo-doctor`: one complaint about TS (`expected ~6.0.3 found 7.1.2`), removed by `expo.install.exclude: ["typescript"]`. Expo officially expects 6.0.x: we work outside the support matrix and are responsible for compatibility ourselves. 2 more expo-doctor failures are not about TS.
- pnpm: one lockfile, without overrides, a single `typescript@7.1.2` version. The Corepack shim of pnpm 12.30.1 was broken, the agent ran the binary directly.
- TS 7 has no old `require('typescript')` JS API in the root export; there are `typescript/sync`, `typescript/async`, `typescript/ast` and others (checked with `npm view typescript@7.1.2 exports`). My earlier statement that "JS tools will not work" was incomplete and has been corrected.
- Not compatible with the TS >= 7 rule: ts-jest (peer `<7`), ts-morph (per metadata pulls its own TS 6.0.2), typedoc (peer up to 6.0.x), typescript-eslint 8.76 (peer `<6.1.0`, does not run on pure TS 7; the experimental tsgo backend requires TS 6 as `typescript`, which violates the rule).
- Babel/Metro strip types with their own parser, the `typescript` package does not go into the JS bundle; a byte-for-byte comparison of TS 6/7 bundles was not done. Expo reads TS in `@expo/require-utils` (app.config.ts), `expo install --check`, expo-doctor, typedRoutes. Re-check at every Expo upgrade (tsc, expo export, expo-doctor).

### 4.4 Oxlint versus typescript-eslint
- strict-type-checked: 71 of 71 by meaning (67 directly, 4 covered by base eslint versions); stylistic-type-checked 21 of 21. On a test file `no-floating-promises`, `no-misused-promises`, `no-unsafe-*`, `exhaustive-deps`, `rules-of-hooks` fired. The output of the rules was NOT compared one to one with typescript-eslint.
- Covered: react (85), jsx-a11y (36), import (33), promise (16).
- Gaps: no eslint-plugin-react-native (raw text outside `<Text>`) and react-native-a11y (jsx-a11y is designed for the DOM); in import there is no `no-restricted-paths`, `no-extraneous-dependencies`, `no-unresolved`, `order`; no custom type-aware rules. Ideas for closing them (not verified): `no-restricted-imports`, mandatory a11y props in UI primitives, an own script on `typescript/sync`, dependency-cruiser or knip, e2e with axe. jsPlugins for RN plugins were not checked.
- Minimal config: `<scratch>/qaspa-spike-r2/spike-ts7/.oxlintrc.recommended.json`; it gave 13 meaningful remarks, they were not fixed. The `prefer-tag-over-role` rule is debatable on RN.

### 4.5 Native builds with TS 7.1.2
iOS Release arm64 simulator BUILD SUCCEEDED, launched, screenshot. Android arm64-v8a release and debug built (1 h 18 min), release launched, `/send` rendered. The debug APK was not launched; in logcat there are `com.android.bluetooth` crashes, not investigated. Screenshots: `<scratch>/qaspa-spike-r2/spike-ts7/shots/` (ios-send, android-send, ts7-web-send).

### 4.6 Other reference points
- T3 Code: shared logic/contracts, but the UI is duplicated (45 same-named components; an AI-assisted project without money) - a weak precedent. Bluesky: a good RN-web precedent (~5% of lines with platform splits).
- NitroUI: mobile, alpha, we do not take it. react-strict-dom 0.0.55, few commits. Unistyles: one maintainer, frequent breaking minors.
- Electron: the recommended `app://` scheme (Electron security checklist), the built-in autoUpdater is not supported on Linux, a signed package, fuses, ASAR integrity and a separate trusted Linux updater are needed (not worked out).
- Stores: Apple (§3.1.5) requires an organisation account for crypto wallets; Google Play requires a financial declaration (non-custodial). Check the publisher and countries before the public release plan.

---

## 5. Key facts about the Rust code

The original analysis was done on master `2e192a382` and PR #90 `d2c068209`; only the changes marked below were checked against master `d3bfb8c6597569d40de74561051723d3ad2cb947`. Line numbers of the historical analysis may have changed.

- Payment path: `wallet/core/src/wallet/payments.rs`. `pq_prepare_from` ~1010 signs inside (`pending.try_sign()` ~1086, then writes `Signed`). `pq_resume` ~1161-1188 goes from `Preparing` to signing without a new confirmation. There are no PQ methods in `WalletApi`/wRPC/wasm. There is no wallet daemon/gRPC in the repository.
- `wallet/core/src/storage/payment_keys.rs`: `OperationState` = `Preparing` («intent confirmed and change key reserved; nothing signed»), `Signed`, `Submitting`, `Submitted`, `Accepted`, `Cancelled`, `Abandoned`. `holds_inputs()` is true only for `Signed|Submitting|Submitted|Accepted` (~1264-1269). `PaymentOperation` fields: id, chain, destination, amount, sweep, from, max_fee, state, inputs, change, fee, transaction, attempts, restored. The format record already contains suite and version; an unknown suite blocks both opening the wallet (`interface.rs:173`) and restore (`payment_keys.rs:60-65,115`). The serialiser refuses cleanly on a «newer version» (`serializer.rs:36-44`). `attach_signed` under the writer refuses a conflicting operation (~1454): there is no double reservation on disk.
- Cancelling `Preparing` returns the change key to `Fresh` (`payment_keys.rs:1653-1660`) — this already violates `WALLET_RECOVERY.md:120`. The code comment that "the address never left the wallet" is wrong: `pq_scan` sends the node the addresses of the whole inventory, including `Fresh` (`payments.rs:449-461`, `payment_keys.rs:441-444`), `pq_watch` subscribes to them.
- `begin_operation` and `begin_sweep` currently create an operation for any unknown id (a gap for compaction, section 7.6).
- The transaction ID does not depend on signature and mass (`hashing/tx.rs:30-37`): a plan can be bound to a txid before signing.
- Generator: on the verified master PQ mode is determined by the type of the change address, and `PqProfile::from_network_id` admits Devnet1 and Testnet2, checking prefix and settings (`wallet/core/src/tx/generator/generator.rs`, `consensus/core/src/config/params.rs`). The signer is optional in the constructor; a separate spike build without a signer was not run. Generator support does not remove the signing platform gate (§6). The minimum fee depends on compute mass (`wallet/core/src/tx/mass.rs:343-357`). Constants for ML-DSA-44: `PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE=3739`, `PQ_PAYMENT_MAX_INPUTS=6` (`consensus/core/src/constants.rs` ~46-47).
- The old `pq_resume` for send-all chooses the available outputs anew and checks the count and sum, not the identity of the input set (`payments.rs:1030-1035`, 1161-1165): a real v3 compatibility risk.
- The wallet file write guarantees are POSIX-oriented: on Windows there is no directory fsync, on macOS there is a caveat about the disk cache (`wallet/core/src/storage/local/wallet.rs:92-95,154-157`). This is the second platform blocker after RNG.
- On master `d3bfb8c65` after the #90 merge: 2048 stored keys and 2048 operation records, batch up to 64, `PaymentCapacity` (`wallet/core/src/storage/payment_keys.rs`). These are limited capacities, not a promise of the wallet's lifetime.
- wallet-core storage: a process-global `static mut` directory, one profile directory per process.
- A gate error in wallet-core turns into `Error::Custom(String)` (`MlDsaError` loses its type): the gate is recognised only by text. A typed variant is needed.
- Master decisions of 20 December (`ed2066b29`): the first Testnet on ML-DSA-44; Mainnet by default ML-DSA-87. A 24-word mnemonic is an approved goal before Mainnet (`docs/product/execution/PQ_ROOT_WALLET_PLAN.md:25-29,48-52`); the current PQ path uses independent random keys, the mnemonic will not restore old independent keys, the payment journal and missing signed transactions (the two recovery modes must be distinguished in advance).
- Flutter wallet: pure Dart, 52 of 54 methods are `UnimplementedError`; there is no contract to preserve.

---

## 6. Signing platform gate (blocker)

`crypto/mldsa/src/payment.rs:88-90` `require_signing_platform`: `PaymentKey::generate` and `sign` are allowed only on linux x86_64. Reasons: the OS random number generator is not qualified as an approved RBG ≥192 bit (decision D05), `ml-dsa 0.1.2` has no independent audit. `from_seed`, `verify_payment`, `payment_commitment` are not under the gate. CVE-2026-22705 (RUSTSEC-2025-0144): patched in `>=0.1.0-rc.3`, `0.1.2` is inside the fixed range (checked); the question of an independent audit remains. `getrandom 0.2.17` has system sources on all other native OSes, but this does not close D05; the FIPS 204 §3.6.1 RNG requirements for the 87 variant differ.

Options (in detail in `QASPA_TS_WALLET_SIGNING_PLATFORM_OPTIONS_2026-12-20.md`): S1 in stages (Linux x86_64 desktop → macOS/Windows → mobile → web last); S2 signing only on a trusted device; S3 one RNG profile now; S4 three qualification classes. The critic recommends the combination S1+S4, Linux x86_64 first. No decision.

Consequence for mobile: on iOS and Android not a single key can be created (`pq_generate_keys` calls the closed `PaymentKey::generate`), so an address and sending are unreachable; the clean typed error `ERR_UNSUPPORTED_PLATFORM` appears on `generate_keys`.

Measurements (M1 Max, not real devices): ML-DSA-44 sign wasm ~1,0 ms, native 0,31 ms. ML-DSA-87: pk 2592 B, signature 4627 B, sign wasm 1,91 ms (Node)/1,8 ms (Chromium), native 0,58 ms, verify 0,65 ms, keygen 0,86 ms; wasm after wasm-opt 97,9 KB (gzip 33,3 KB; bare ml-dsa, not comparable with the 136 KB of the full graph). Hermes WebAssembly: interpreted since February 2026, «not production ready», not confirmed in Expo. Noted: 87 means multi-frame QR codes for signatures, ~7,2 KB per input vs 3,7 KB. The claims "fee ×2" and "at most 3 inputs" are premature (a measurement in a separate wrapper, not in a real payment context). Signing in the browser/wasm as the main path is rejected (`QASPA_OPERATOR_WEB_FIRST_PLAN:263` and the critic).

---

## 7. Payment confirmation design 1R-v4

Full text: `docs/product/research/QASPA_TS_WALLET_CONFIRM_FLOW_DESIGN_2026-12-20.md` (rev. 4, past revisions `.v1/.v2/.v3.bak.md` lie in the scratchpad `.../scratchpad/research/`). All from sources, the code was not run.

### 7.1 History and the error of the first versions
Option 1 (reservation after signing) violated `PHASE_1_PQ_WALLET.md:160` and `WALLET_RECOVERY.md:117-119,152` (durable reservation of inputs and change BEFORE signing, one operation on concurrent confirmations). The agent admitted the error. Options: 1 (memory, reservation after signing) rejected; 1R-v3 (draft as `Preparing` with filled `inputs/change/fee/from/max_fee`, format v3 unchanged) 🎯 7 🛡️ 8 🧠 6 ~1200-1700 lines, but an old binary can sign the draft without confirmation via `pq resume`; 1R-v4 **chosen**; 1R-A (draft as Abandoned) rejected; option 2 (`Planned` state on disk) and 3 (unsigned transaction on disk) rejected earlier.

### 7.2 Format v4
`Reserved` is added as the last variant of `OperationState`; payload version 4; the draft revision and the marks of compacted handles are in a side vector (like `chain`), the `PaymentOperation` structure does not change. The new client reads v0-v3; keys, coverage, scope, journal and chain records carry over unchanged. Rollback after the first v4 write is impossible. Legacy `Preparing` stays as is, but new code never signs it on `resume`. An old binary with its own v3 files behaves the old way.

### 7.3 Flow
1. Fee preview: without writing, without an operation and reservation; change is substituted with a placeholder of the same length (the mass matches).
2. Explicit user action: prepare without writer and signer, a short write of the draft (`Reserved`) under the writer, showing the dialog. The writer is not held during the dialog and RPC.
3. The dialog shows the network, full address, amount received, fee, total debit, change (without the change address). For send-all the exact amount `total − fee` is confirmed.
4. After confirmation, repeated checks: session, profile, TTL, network, the same UTXOs at the node, immutability of the plan. On staleness: no auto-rebuild and signing, a new plan and a new confirmation are needed.
5. Signing, then a short commit to `Signed` with a repeated revision check. A late signing result after cancellation is thrown away. Binding: a digest of the whole immutable plan (input UTXOs, network, genesis, fee, change, hash of the shown summary); txid is only an additional check.
6. Consent lives only in memory, ~120 s, expires, requiring a new confirmation; the `Reserved` draft stays on disk. Inputs are released only by an explicit «Cancel payment»; closing the window does not count as cancellation. The UI must show unfinished drafts.

### 7.4 Confirmation together with Signed (conditions)
Before the dialog the operation and reservations are on disk; consent is one-time, bound to the plan revision and session; after a failure before `Signed` is saved a new confirmation is needed; after `Signed` is saved only the original signed bytes are used; before saving the signing result the session, revision, state and absence of cancellation are re-checked. The proposed text for `PHASE_1_PQ_WALLET.md:161` and the accompanying edit to `WALLET_RECOVERY.md:118` are in the design report (the files were not edited).

### 7.5 Change keys
After reservation a key never returns to `Fresh`. Savings: preview without writing, reservation only after an explicit action, `replan` of the same operation uses the previous key, the remainder via `PaymentCapacity` with early warning. Price: every cancelled draft permanently occupies one change key, new batches require a verified backup. With the current limit of 2048 keys, a consumption of 3 keys a day gives theoretically about 682 days (a simplified calculation, not a measurement and not a promise).

### 7.6 Journal compaction
`retired_through` is removed (when removed and live records interleave, a watermark lies). Lookup rule: the record exists, return it; the record is absent, the scope is current and the number ≤ `next_operation` → «retired»; number > `next_operation` → «unknown»; another scope → «unavailable». Allow operation creation only for a just-issued id (closes the `begin_operation`/`begin_sweep` gap). Only `Cancelled` without a transaction, older than 7 days from cancellation, are removed, when the journal is 75% or more full. For old v3 records the count starts from the moment of migration. Signed and unresolved operations are not removed. Each write rewrites the whole snapshot. Master records a native measurement of 48 362 699 bytes for 1024 keys and 2048 records and a projection for 2048×2048; the full 2048×2048 corner and the 1R-v4 format were not measured separately.

### 7.7 Migration and checkpoint
Before the irreversible migration a verifiable checkpoint is formed: format v3 with conservative marking as on export (free keys written off, unsigned operations `Abandoned`); the file name does not look like a profile (the client will not open it as a live wallet); verification by isolated recovery; only then a single v4 write. If the checkpoint is put in place of the live file, it behaves like a restored copy (no silent rollback). It does not protect against manually substituting a full old copy of the profile.

Reconciliation with the root plan: the rule "the version number is assigned at merge, the next incompatible format gets its own number and reads all previous ones"; the proposed text for A3.2 of the root plan is in the report.

### 7.8 Tests (15 in the report)
A write is split into three stages: `TempSynced` (the main file is not replaced; an ordinary error, memory rollback, the previous state on disk, no auto-signing), `Renamed` (durability of the replacement is not confirmed; an indeterminate write error, all further writes are forbidden, after reopening both outcomes are checked), `DirSynced` (the write completed the needed synchronisation; after reopening `Signed` and the same `full_hash`) — separately for the draft write and for the `Signed` write. Plus: lost response after `Signed`, wallet lock while the dialog is open, signing completing after cancellation, e2e recovery from `Preparing` (the existing `wallet/e2e/run.sh:~144` checks only an already sent signed transaction), exact send-all amount, absence of the change address and secrets in the DTO, v0-v3 migration, clean refusal of the old format, legacy `Preparing` without signing, send-all regression, key retention on cancellation, compaction, preview without writing, absence of `confirm` from JS in the product build.

### 7.9 Trust boundary
- The original prototype: `confirmPayment` from the renderer initiated a dialog in Electron main, but the choice was replaced by a test seam and the summary had no exact fee. In a later isolated version a real system dialog under Xvfb received a Rust estimate of network, address, amount, fee, debit and change; XTest checked Cancel and Send (§8).
- The D1 boundary remains open: the generator estimate does not reserve inputs and the change key and is not bound to the rebuild in `pq_send`. When the state changed under an open dialog, the actual change differed from the estimate; a verifiable contract of consent to a specific plan is needed. The renderer does not set consent with an arbitrary boolean (§8).
- A separate research alternative: native UI called directly from the Rust addon, and an assumption of a test `confirm` under a cargo feature. It is not equal to the chosen Electron main dialog and is not proven by a run; no separate owner decision for it is recorded. For D2 the target trusted UI belongs to the separate Rust agent; the exact API and password entry still require design.
- Platforms (agent's line estimates): iOS+Android (UI in one process) ~600-1000 for both, isolation is a hypothesis; Desktop D1 with native UI from the addon — an alternative estimate of ~700-1100, isolation is weak (Node in main can itself run native code); Desktop D2 (a separate Rust agent inside the bundle, started automatically, accepts a connection only from the parent, its own native UI) ~1800-3000, protection is partial (memory is closed, but main reads the wallet file and can fake a password request). Against a faked password request a device key in the OS keystore with presence confirmation is needed (~400-800 lines macOS/Windows, ~400-700 Linux); the backup stays protected only by the password, so that recovery does not depend on the keystore. Price: loss of the device key means recovery from a backup with loss of the journal that was not backed up.
- Linux: Secret Service and the kernel keyring are weak against another process of the same user; TPM2 with a PIN is medium; FIDO2 is good, but needs hardware. Equal protection on all OSes is not promised.
- Mobile: the main attack path: a JS file-handling module reads the wallet file, and a fake JS screen lures out the password, so a device key is needed on mobile too; the criterion for lifting the hypothesis is written in the report.
- The facade must not take the secret in every method: there is no unlock session in the core, the facade will have to keep the Secret in memory for the duration of the session (or move it into the D2 agent).

Size of core and facade ~2100-3050 lines; D2 1800-3000; device key 400-800/400-700.

---

## 8. Electron + napi-rs spike (Linux x86_64)

Report: `docs/product/research/QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md`.

**Provenance check:** the current worker copy without `.git` was matched against commit `2e192a3823e817d679e22849c162edc5b1bb5af2`: 4086 of 4091 tracked files matched, the five research changes are listed in [§S of the report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md#s-addendum-21-december-check-of-the-current-research-source-tree). This does not prove the exact source state of the earlier binaries and does not qualify the current master.


- Spike crate napi-rs, 253 lines, JSON facade over `pq_*`, its own tokio runtime with explicit start/stop/reopen. The secret is read from a file inside Rust (in the product: handle).
- Network: an isolated `kaspad --pq-devnet` and `miner-agent` on a Linux x86-64 host; devnet funds only.
- Happy path in plain Node and Electron 45.8.2 (Node 24, xvfb): open, balance, address, send, reconcile, `accepted` after mining. Rebuilding the addon for Electron was not needed.
- 10 payments, 7 with `kill -9` (after scanning before signing, after signing, during submit): journal `preparing`/`signed`/`submitting`; for already signed operations `resume` sends the same bytes and the txid matches; historical `resume` from `preparing` can sign the operation; each payment was received exactly once; inputs do not get stuck. In total 23 operations = 23 payments to the recipient.
- `full_hash` and the signed transaction before the crash and after resume match; in the repeated submit frame only 8 bytes of the request id differ, the other 4001 bytes are identical.
- Lost response (the node accepted, the client was killed): resume gets "already in mempool" and returns an error, but the operation reaches `accepted` without a double spend. An API shortcoming: resume on a transaction in the mempool should return `submitted`.
- A second process on the same profile is rejected («Wallet profile is in use by another writer»). Kill -9 inside a wallet write gave the states "no operation", `preparing`, `signed`, `submitting`; recover passed in all. After kill a `.tmp` remains (a copy of the encrypted file), `open` does not clean it.
- Build: cold ~1m25s to the first error + 1-2 min; kaspad+miner-agent 3m14s on a shared target; `.node` 19,9 MB.
- On the original spike revision `Wallet::stop()` hung in 25–50% of calls. The cause (confirmed by tracing): in `Wallet::start_task` (`wallet/core/src/wallet/mod.rs`) two tasks listen to one stop-request receiver; if the request goes to the watcher, the main task does not respond and `signal` waits forever. An experimental fix in a worktree gave 40 of 40 stops without a timeout; later a separate fix `94cbcf482` with an independent stop watcher and waiting for it went into master, plus the regression test `wallet_task_shutdown_joins_watcher_and_releases_wallet`. This confirms the presence of the fix and the test in the sources, not a new run of this test. Patch: `<scratch>/spike-napi-20261220/wallet-core-trace-and-fix.diff`. Reopen after a stop with a timeout: 10 cycles, threads (27) and descriptors (25) do not grow, the lock is released. Tokio: after `shutdown_timeout` unfinished tasks may continue running (a risk on reopen; no leak was found in the test).
- Sandbox: Ubuntu 24.04 forbids the userns sandbox through AppArmor, `chrome-sandbox` from npm has no setuid; it worked after `chown root:root` and `chmod 4755` on a copy. The AppArmor profile and AppImage were not checked. `--no-sandbox` is unacceptable in production.
- Renderer: a `BrowserWindow` with `contextIsolation`, `sandbox`, preload exposes only `requestPayment` and `confirmPayment`; the native dialog is assembled in main from the intent saved there, the token is one-time; the sender is checked by `sender`, `senderFrame.parent`, `senderFrame.url`. A second window, a wrong token, a repeat and a refusal are rejected, no operations are created. The click on the dialog under xvfb was replaced by the test seam `QASPA_TEST_DIALOG` (the real native dialog was not clicked).
- Spike weaknesses (per review): Electron at first ran without windows (a renderer scenario was added later); `change-key is one-time`: the 4 keys of the first batch ran out on the 5th send, a new batch with a backup is needed; the runtime must not be dropped inside an async context.
- What to change in wallet-core (not applied): split `pq_send` into prepare/sign/submit (without this there is no bound `prepare_payment`; an experimental unsigned estimate is shown separately below); typed errors; serde for `PaymentOperation` and `PqBalance`; a session without `&Secret` in every method; trim default features.
- In the original run the real system dialog, kill between rename and directory fsync, and reorg had not yet been checked; limited separate runs were carried out later, as described below. Playwright `_electron` did not check that payment scenario.

---

**Write boundary, 21 December:** in a separate Linux/Devnet copy with a test pause and `strace` the process was killed twice right after rename and before the directory fsync: `preparing` and `signed` recovered, then both test payments were confirmed once each; for `signed` the bytes before/after resume matched. This is SIGKILL, not a check of power loss or a guarantee for other OSes; historical `resume` at `preparing` signed the transaction. [§M of the Electron/napi report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md).

**Devnet reorg, 21 December:** on two isolated nodes a change of the selected chain was proven (15 removed blocks); `accepted` → `submitted`, resubmitting the same bytes got `orphan is disallowed`, after 7 blocks the operation is `accepted` again, the recipient has one output for the test amount. Despite the chain change the recipient's output stayed visible in the UTXOs; the real input reservation could not be observed in this scenario. [§L of the Electron/napi report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md). This is one non-conflicting case on a historical bench, not a qualification of reorg in general.

**Conflict on reorg:** in another isolated run two branches accepted different transactions with one test input. After the chain change only the output of the winning branch remained at the recipient; the historical wallet of the second operation moved `accepted → submitted`, and after `resume` with the same bytes it stayed `submitting` with the error `orphan is disallowed`. This is not an explicit conflict status and not a qualification of all reorgs. [§R of the report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md#r-addendum-21-december-reorg-with-conflicting-devnet-payments).

**Open dialog and data change:** in an isolated Xvfb Devnet a deliberate intermediate send was performed while the real Electron dialog was open. After an automatic Send the actual change differed from the estimate passed to the dialog; both test payments were confirmed. The interleaving was deliberately initiated inside the research main, not through the renderer. [§Q of the report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md#q-addendum-21-december-state-change-while-the-system-dialog-is-open).

**Change after preview, 21 December:** in a separate Devnet, after the first estimate another test send took the selected input. The next payment went through with another input and change: 1 499 984 060 instead of the initial estimate of 2 499 984 060 sompi; the fee did not change in this case. Both intended payments are confirmed. This is a reproduction of the risk of an unbound plan, without an open dialog: [§P of the report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md#p-addendum-21-december-state-change-after-the-rust-preview).

**Rust preview, 21 December:** in a separate spike addon the generator with `signer=None` formed an estimate without a new operation and without changing the file; the system dialog received the network, address, amount, estimate of fee, debit and change. In one stable Devnet run these values matched the `accepted` operation. The preview does not reserve inputs and is not bound to the subsequent rebuild in `pq_send`; this is not a safe confirmed plan and not a solution for money. Details are in [§K of the Electron/napi report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md).

**Devnet E2E, 21 December:** in an isolated copy of the bench the real Electron/Xvfb system dialog was checked on Cancel and Send; after Send the operation became `accepted`, the recipient received exactly 1 500 000 000 test sompi. The test dialog seam was not used. In this first payment run the summary was formed in Electron main and does not contain the exact fee, change and network; a separate later experiment §K shows a Rust estimate, but not a bound plan. The revision of the copied sources is not independently confirmed. Details are in [§J of the Electron/napi report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md).

**Addendum of 21 December:** separately from the network spike, a real system `showMessageBox` with `type: none` on Linux/Xvfb received Cancel from an automatic XTest key press; the test did not connect a wallet and does not check a payment. The `type: question` variant on the same host crashed because of GTK/SVG. Details and limitations are in [§I of the Electron/napi report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md).

---

**fsync error, 21 December:** in separate test copies `strace` returned `EIO` on writing the temporary file and on synchronising the directory for `preparing` and `signed`. On a directory error the next send in the same process was rejected; after reopening, `signed` resumed with the same bytes and was confirmed with one output. This is a limited syscall injection on a historical tree, not a qualification of a real drive or of all mutating APIs. [§O of the report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md#o-addendum-21-december-artificial-fsync-error-on-devnet).

**Addendum: write boundaries.** In an isolated Linux Devnet, SIGKILL after `temp fsync`, `rename` and `dir fsync` of the first and second writes was studied; for `signed` reuse of the bytes and one recipient output were checked. This is not a check of power loss or of the current master. The case after `temp fsync` of the first write left a temporary file and created no operation. Details and limitations are in [§M–N of the report](QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md#n-addendum-21-december-sigkill-after-fsync-of-the-temporary-file-and-directory).

## 9. iOS/Android + UniFFI spike

Report: `docs/product/research/QASPA_TS_WALLET_SPIKE_RUST_UNIFFI_MOBILE_2026-12-20.md`.

- Facade `spike/qwallet-ffi` (UniFFI 0.33.0, tokio) in worktree `<scratch>/qaspa-spike-r2/spike-uniffi/repo`, delegates to `Wallet::pq_*`; the secret is behind the opaque handle `QWallet`; errors are typed (`WalletError`); the `close` method is renamed to `shutdown` (conflict with Kotlin `AutoCloseable`).
- Build of wallet-core (`default-features=false`, wRPC client + LocalStore) without edits: `aarch64-apple-ios-sim` 46 min cold (dylib 16,2 MB stripped), `aarch64-apple-ios` 18 min, `aarch64-linux-android` 31 min (`.so` 17,8 MB). `x86_64-linux-android` fails on `crypto/hashes/build.rs`; cured by one line `"linux" | "android" =>` (applied only in the worktree), then 19,3 MB. Time is inflated by the slow Transcend disk. Once rustc 1.97.1 crashed with an ICE on an Android rebuild (`optimized_mir` for `console::utils::style`); a repeat passed. The graph pulls wasm-bindgen, js-sys, web-sys (extra weight).
- Launch (release, arm64, simulator/emulator, without physical devices): the profile is created in the sandbox (`wasCreated=true`; open 237 ms on iOS, 652 ms on Android); `generate_keys` gives `ERR_UNSUPPORTED_PLATFORM`, 0 keys; RPC to `ws://127.0.0.1:9` gives `ERR_CONNECT_FAILED` without a crash; `balance` without a node gives the untyped `ERR_OTHER` (a "not connected" type is needed); after kill and restart the profile is picked up (`wasCreated=false`; preservation of keys and operations not checked, there are no keys); background/foreground: the PID did not change (iOS 40244, Android 4072), unloading by the system was not checked.
- Plumbing: UniFFI metadata is only in the iOS dylib, the stripped Android `.so` has none, bindings must be generated automatically from the iOS dylib; iOS: one modulemap in `hdr/` (the duplicate `qwallet_ffiFFI` broke the build), the app target needs `SWIFT_INCLUDE_PATHS`, the stale `XCFrameworkIntermediates` must be cleaned, CocoaPods does not copy a library xcframework (a normal pipeline needs `vendored_libraries`); Android: R8 in release requires `-dontwarn java.awt.**` (JNA) and keep rules for `com.sun.jna` and `uniffi`.
- Sizes: Android APK 47,4 MB (arm64), `.so` 17,8 MB; iOS dylib 16,2 MB.
- Other findings: the wallet-core storage folder is process-global; the gate is recognised by text.
- Not checked: physical devices, a real node and devnet, `pq_watch` and callbacks, zeroisation of secrets, iOS signing (simulator only), running x86_64 Android, runtime behaviour of tokio in mobile lifecycles (only reasoning in the report).
- Edits outside the worktree: in `spike-shell` (`apps/app`) `modules/qwallet` was added, `app/index.tsx` was replaced; the original `index.tsx` is saved as `<scratch>/qaspa-spike-r2/spike-uniffi/index.tsx.orig`.

---

## 10. Files, artifacts and external changes

### 10.1 Documents in PR #133 (`docs/product/research/`, prefix `QASPA_TS_WALLET_`, date suffix)
Committed by me: `DIRECTION_2026-12-19`, `T3_CODE_ARCHITECTURE_...19`, `CROSS_PLATFORM_SHARING_...19`, `WALLET_NATIVE_PORTS_...19`, `PLUGIN_SLOT_ORDER_REGISTRY_ISOLATION_...19`, `STYLING_STACK_...19`, `SLOT_DX_INDUSTRY_...19`, `PLUGIN_SPI_HANDOFF_2026-12-20` (detailed plugin handoff, section 12a/12d open questions), `SLOTS_FRAMEWORKS_ORDERING_CRITIQUE_...20`, `NITROUI_AND_RENDERER_ALTERNATIVES_...20`, `CRITICAL_T3_ELECTRON_RNWEB_...20`, `SPIKE_WASM_PQ_SIGNING_...20`, `MOBILE_SIGNING_BRIDGE_...20`, `SPIKE_FFI_SIGNING_...20`, `SPIKE_SHELL_EXPO_ELECTRON_...20`, `FRONTEND_STACK_PROPOSAL_...20`, `FRONTEND_STACK_CRITIQUE_...20`, `FRONTEND_STACK_CRITIQUE_2_...20` (commit `4adcab88a`), `SIGNING_PLATFORM_OPTIONS_...20`, `SPIKE_SHELL_ROUND2_...20`, `SPIKE_WASM_PQ_87_...20`, `WALLET_CORE_EMBEDDING_...20`, `SPIKE_TS7_...20` (`883575baa`), `SPIKE_RUST_NAPI_ELECTRON`, `SPIKE_RUST_UNIFFI_MOBILE` (`ecf0d8da2`), `CONFIRM_FLOW_DESIGN`, `SPIKE_TS7_OXLINT_NATIVE` (`1f8350067`), fixture `fixtures/ts_wallet_spike_shell_jsi_slot.patch`. This handoff: `QASPA_TS_WALLET_FRONTEND_RUST_HANDOFF_2026-12-20.md`.
The `README.md` index does not have rows for all of them (no rows for ROUND2, PQ_87, WALLET_CORE_EMBEDDING, SIGNING_OPTIONS, SPIKE_TS7, both Rust spikes, CONFIRM_FLOW, TS7_OXLINT_NATIVE and this handoff): the README contains others' uncommitted edits, so rows need to be added after the other agent commits theirs.

### 10.2 Scratchpad (on the main disk, lives for the session)
`<session>/scratchpad/research/`: all raw reports (t3, cross-platform, wallet-native, plugin-*, slots-*, styling-deep, nitroui, critical-t3-electron-rnweb, spike-wasm-pq, spike-wasm-pq-87, spike-ffi, mobile-signing-bridge, spike-shell, spike-shell-round2, wallet-core-embedding, spike-ts7, spike-ts7-oxlint-native, spike-rust-napi-electron, spike-rust-uniffi-mobile, confirm-flow-design (+ `.v1/.v2/.v3.bak.md`), frontend-stack-proposal/critique, rename-alternatives). These files may disappear after a reboot: the current copies are in PR #133 (except the `.bak` versions of the confirmation design and rename-alternatives).

### 10.3 Artifacts on Transcend (`<scratch>/`)
- `qaspa-spike-r2/spike-shell` (Expo+Electron spike, screenshots in `shots/`: ios-send, android-send, web-send-phone, web-send-desktop, web-select-open, electron-send, electron-settings-reload, csp-A..E)
- `qaspa-spike-r2/spike-ts7` (TS 7.1.2 spike, `shots/`, `.oxlintrc.recommended.json`)
- `qaspa-spike-r2/spike-uniffi` (`repo` worktree, `shots/ios-1..4.png`, `and-1..4.png`, `index.tsx.orig`, `gen`, `logs`)
- `spike-napi-20261220` (worktree `wt` with `spike/napi-wallet`, `scripts/main.cjs`, `wallet-core-trace-and-fix.diff`)
- `qaspa-spike-r2/android-sdk` (Android SDK and emulator)
- On a Linux x86-64 host: `/tmp/spike-napi-20261220` (~3,6 GB), processes stopped, ports free.

### 10.4 Others' uncommitted files in the worktree (snapshot of 20 December, DO NOT TOUCH)
Modified: `PLUGIN_SPI_HANDOFF_2026-12-20.md`, `README.md`. Untracked: `QASPA_TS_WALLET_PLUGIN_{AI_AUTHORING_PLAN, AUTHOR_GUIDE, COMPOSITION, EF_MIGRATION_PLAN, IMPLEMENTATION, PERMISSIONS, PLATFORM_PLAN, SPI_REVIEW}_2026-12-20.md`, `fixtures/ts_wallet_plugin_spi_probe.mts`, `fixtures/ts_wallet_live_collection.{html,mts}` and others.
Also in the main repository (checkout `<repo>`, branch master): `M docs/product/execution/UPSTREAM_SYNC_HISTORY.md`, `?? docs/plans/LANDING_LIVE_BLOCKDAG_PLAN.md` — unrelated to this work.

### 10.5 Administrative history
The renaming of templates, GitHub checks and former resources are moved to the [appendix](QASPA_TS_WALLET_HANDOFF_ADMIN_APPENDIX_2026-12-21.md). The information is dated, it must be re-checked.

### 10.6 Git state
Branch `docs/ts-wallet-platform-research`, commits on the topic: `0239cf2c4`, `733da7b33`, `5a3630420`, `c78c6d871`, `7616b0535`, `06b62d3d6`, `4adcab88a`, `883575baa`, `1f8350067`, `ecf0d8da2` (and the commit of this handoff). The napi spike worktree records are in `.git/worktrees` of the main repository.

---

## 11. Open questions and decisions needed from the owner

Format: question, my option, weight.

1. **Signing platform matrix and RNG profile (D05).** S1/S2/S3/S4, the critic is for S1+S4 (Linux x86_64 first, mobile integration in parallel, each platform qualified separately). A blocker for macOS, Windows, iOS, Android, web. An owner/security decision, not an agent's.
2. **Merge order of 1R-v4 and the root/mnemonic plan, format version numbers.** My option: approve the rule "number at merge", then the order. Alternative: combine the migrations if both are ready at the same time (the owner allows but does not require it).
3. **A second password wrapping of the device key.** Plus: the file does not depend on the keystore (recovery on loss of the device). Minus: weaker protection against the "file + password" scenario.
4. **What to check first on Linux for D2: TPM2 (with PIN) or FIDO2.** My option: TPM2 with PIN (requires no hardware from the user), FIDO2 as a hardening.
5. **Final compaction thresholds (75%, 7 days) after measurements** and **the approach to long-term profile capacity** (on master the limits are 2048 keys and 2048 operations; at a constant consumption of 3 keys/day the theoretical limit of 2048 is about 682 days without counting other consumption). The sources have a historical measurement for 1024 keys and 2048 operations and a projection for the full limit, but a full native calibration of 2048×2048 is still needed.
6. **Whether to file a Qaspa issue** about the divergence between the code and `WALLET_RECOVERY.md:120` (cancelling `Preparing` returns the key to `Fresh`, on master `payment_keys.rs:1874-1884`) and the comment about "the address never left the wallet". The agent published nothing. Recommendation: file it (an existing defect).
7. **`Wallet::stop()` — fixed in master** by commit `94cbcf482`; a regression test was added. A separate task to port the old experimental patch is no longer needed; a new run on the integrated client has not yet been done.
8. **Whether D2 and the OS keystore are needed before significant amounts on desktop.** The owner already accepted D2 for money releases; what is open is exactly when (what threshold and which release counts as "money").
9. **Formalising the Rust facade** (splitting `pq_prepare_from`, export layer, confirmation state model) as a plan in `docs/product` WITHOUT a new D-item. The owner has not answered yet.
10. **A thin TS client over the Rust facade (my recommendation) versus partial logic in TS.** No formal decision.
11. **Mobile bridge.** Expo Modules + classic UniFFI is recommended; no owner decision is recorded.
12. **Recovery mode.** The two modes (the current one with independent keys and the future mnemonic/root) must be defined in advance; user messages about the mnemonic not restoring old keys, the journal and signed transactions.
13. **Web.** A separate public view for watch-only; a draft in web is acceptable, the final `PaymentPlan` is built by the trusted wallet. Signing in the browser for the first version: NO-GO (critic).
14. **LMU in the production build.** Option D accepted; the critic's refinement: exclude the loader of remote executable code from the privileged build (not just turn off a flag); dev/staging with separate test wallets.
15. **Plugins.** Open items in `PLUGIN_SPI_HANDOFF` sections 12a and 12d; constraint: only the `/` separator is confirmed.
16. **Release and distribution.** Electron: signed packages, fuses, ASAR integrity, Linux updater; App Store §3.1.5 and Google Play declaration: publisher, countries, organisation account.
17–18. Administrative questions about the frontend template, pins and processes are moved to the [appendix](QASPA_TS_WALLET_HANDOFF_ADMIN_APPENDIX_2026-12-21.md).
19. **Cleanup of spikes** (with the owner's consent): the napi worktree in `.git`, `/tmp/spike-napi-20261220`, `chrome-sandbox` root:root 4755 in the spike folder, `modules/qwallet` and the `app/index.tsx` edits in `spike-shell`, build artifacts on Transcend (~95% occupied).

---

## 12. Unverified and known blind spots

- The 1R-v4 design was written from the sources, its code was not run. In a separate historical copy the generator with `signer=None` assembled an unsigned estimate (§8), but this is not a qualification of 1R-v4. Not checked: independence of storage mass from the script content; determinism of the generator for the old binary path; e2e scripts relying on auto-preparation in `resume`; behaviour of the old CLI on a v4 file; size and performance of the 1R-v4 snapshot and a full native calibration of 2048×2048; AppKit and GTK threads inside the addon (alternative dialog from Rust); the set of Android native modules; ACL in Keychain and Windows Hello; TPM permissions in distributions; the critic's reference to `main.ts:95-98` relates to a spike file (it is not in the Qaspa repository), the remark about `vault:get` is true for the spike.
- The Rust payment spikes do not cover signing on macOS and Windows, physical devices, human actions in the system dialog, `pq_watch` on mobile, unloading of the application by the system, zeroisation of secrets, a normal iOS build/signing pipeline (simulator only), x86_64 Android at launch. The real dialog under Xvfb, two reorg scenarios (including one conflict) and Linux SIGKILL between rename and fsync were checked in a limited way (§8); this is not a qualification of these scenarios as a whole. The separate UI/CSP check of Electron on macOS is not a payment spike.
- Runtime behaviour of tokio across mobile OS lifecycles: only reasoning.
- ML-DSA-87 in a real payment context: fees, input limit, masses. `ml-dsa` 0.1.2 without an independent audit.
- A clean Expo build with a physically substituted TS 7 passed in the spike; behaviour on upgrade to SDK 59 was not checked. Native builds (Xcode/Gradle) with TS 7 are confirmed, the debug APK was not launched.
- Oxlint was run on a specially prepared file of violations and on the real code of the small `spike-ts7`: the recommended configuration gave 13 remarks. This is not a check of a real wallet application and not proof of identical semantics of all rules relative to typescript-eslint.
- The critic did not check: building Expo with TS 7 (checked later by a spike), `expo-doctor` (checked), the full wallet-core on phones (only compilation and launch of the facade checked), durability outside Linux, final ML-DSA-87 fees.
- The critic and reviewers worked without re-runs; their line references were checked by agents against `master` `2e192a382`/PR #90 `d2c068209`, but line numbers may drift as master changes. Re-check before use.

---

## 13. Main risks (how the project can break)

1. Platform gate and RNG (D05): without a decision signing is possible only on Linux x86_64; a public watch-only view for the other platforms is not yet implemented automatically.
2. Reliability of wallet file writes outside POSIX (Windows/macOS) is the second blocker, not yet studied.
3. Irreversible v4 format migration: rollback is impossible; a verifiable checkpoint is needed; the "v4" number conflicts with the root plan.
4. A weak trust boundary on desktop with D1: the main process and the addon in one context with Node; not suitable for money (owner's decision: Devnet/Testnet only).
5. Leak/faked password request through JS (especially mobile file-handling modules); so far the "strong isolation" hypothesis.
6. Exhaustion of change keys and the journal (burning keys on cancellation per the recovery contract).
7. The historical `stop()` hang is fixed in master `94cbcf482`; the lifecycle and tasks on stop/reopen through a future client on all platforms are not yet qualified.
8. TS 7.1.2 is outside the Expo matrix: every Expo update requires a check; loss of react-native-lint rules in Oxlint.
9. Electron: sandbox on Linux (AppArmor/chrome-sandbox), Linux auto-update, signing and fuses.
10. Administrative and resource information of the historical session is in the [appendix](QASPA_TS_WALLET_HANDOFF_ADMIN_APPENDIX_2026-12-21.md); re-check the actual space before a heavy build.

---

## 14. Recommended next steps (my proposals, not decisions)

1. Get decisions on items 1, 2, 6, 9, 10 of section 11; without them implementing the confirmation and the v4 format is premature.
2. Take into account the confirmed CI status of the backend template and, separately, the unverified `Push on main` from the [appendix](QASPA_TS_WALLET_HANDOFF_ADMIN_APPENDIX_2026-12-21.md).
3. Continue the "real Rust Wallet" spike: check the binding of confirmation in Electron main to a specific Rust plan and re-verification after a state change (the current summary is an unconfirmed estimate); separately, if necessary, research the alternative AppKit/GTK dialog from the addon and its threads; additional fsync and power-loss errors after the limited Linux SIGKILL run of §8; additional reorg, conflict diagnostics and recovery after the limited runs of §8; `pq_watch` with callbacks on mobile; running on physical devices after the D05 decision.
4. Prepare Qaspa issues (do not publish without permission): the `WALLET_RECOVERY.md:120` divergence; the gate error type (`Error::Custom(String)`); resolving resume for a mempool transaction; cleaning `.tmp` on open; a "not connected" error type for `balance`.
5. Define a minimal Rust facade (prepare/preview/reserve/confirm/sign/submit/resume, `PaymentCapacity`, session id, no secrets in JS) and its DTOs as TS types; only after the owner's decisions.
6. Reconcile the v4 format with the root plan and write a Phase 1/WALLET_RECOVERY edit (proposed texts in the design report) as a PR, by the owner's decision.
7. The next spike for the TS stack: a real package monorepo (pnpm workspaces) with a UI core, `capabilities()` ports, a `WalletClient` stub and an Oxlint config; checking keyboard, large fonts, VoiceOver/TalkBack, localisation.
8. After the spikes are closed: remove the traces (section 10 / question 19) with the owner's consent.
