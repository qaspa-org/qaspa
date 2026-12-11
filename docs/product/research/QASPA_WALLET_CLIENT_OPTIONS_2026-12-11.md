# Qaspa wallet client options: Flutter completion versus TypeScript

**Updated:** 11 December 2026. **Source snapshot:** master `7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7`.

**Freshness check:** master advanced to `4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f` during the review; its one-commit delta only adds/updates research documents. Wallet/Core/Flutter source remains unchanged from the cited snapshot.

**Purpose:** source-based readiness assessment and like-for-like estimate requested by the owner. The owner is considering a new TypeScript client to reuse their broader web/native/desktop infrastructure. This is a separate Wallet research note, not a decision to replace Flutter, create an implementation branch or expand the [operator scope](QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md).

Existing authority remains [Phase 1](../phases/PHASE_1_PQ_WALLET.md), [WALLET.md](../execution/WALLET.md), [WALLET_GOAL.md](../execution/WALLET_GOAL.md), [WALLET_RECOVERY.md](../details/WALLET_RECOVERY.md) and [MVP scope](../QASPA_MVP.md). Their current Core/Wallet ownership and protocol/backup contracts are retained. #58 is merged; its historical continuation assignment is not a new graphical-wallet assignment.

## 1. Decision-facing conclusion

The existing Flutter user wallet is approximately **20/100 toward a complete first Stage B web client** (reasonable band 15–25), with a reusable visual foundation around **60/100**. The existing Rust backend is much further along in its qualified **native Linux x86_64, controlled-profile** scope, around **90/100** toward supporting a client there. These are different denominators.

A TypeScript rewrite should mean a **new client/presentation layer over the existing Rust wallet**, not a new signer, transaction engine or backup system. With the owner's requested exclusion of quick scaffolding/generated/layout code, the estimated substantial remaining work overlaps strongly between Flutter adaptation and a new TS client. There is no source-backed claim that either route needs half the meaningful code or delivers twice as fast.

For the owner's long-term TS/web/native direction, the TS client is a reasonable preferred option to qualify. Flutter retains useful ready presentation and known patterns; its actual Stage B semantics and bindings remain incomplete. The decision should follow team maintenance goals and a small real binding/operation fit, not raw source-line count.

## 2. What the readiness percentages mean

100 means a working, verified user outcome on the declared platform: create/open/unlock, backup-covered key ownership, receive, send with accurate confirmation/error/uncertainty, recover the original operation and restore funds from the accepted backup. Public chain/profile design is an external input, not a UI feature.

Scores are engineering estimates rounded to 5, not percentages measured by tests, files or code volume. Existing native backend evidence is not averaged into a Flutter web score.

| Direction | Readiness / 100 | Source-based reason |
|---|---:|---|
| Rust wallet backend on qualified native Linux x86_64 / controlled profile | 90 | Covered inventory, payments, operation recovery, backup/restore and native CLI money-path receipts exist |
| Reusable Flutter visual components, screens and navigation | 60 | Real pages, stores, widgets and repositories; not empty templates alone |
| Dart domain/data alignment with current Stage B | 25 | Existing contracts still include old profile/address/mnemonic semantics and native-bound history storage |
| Real Flutter to Rust/WASM integration | 5 | Factory and native/web methods remain TODO or throw `UnimplementedError` |
| Covered-key onboarding, backup and restore in GUI | 5 | Current wizard is mnemonic-oriented; accepted PQ coverage/artifact workflow is not connected |
| GUI send/confirmation/unknown/resume/cancel behavior | 10 | Send form and one-shot call exist; durable operation lifecycle is not fully projected |
| Browser persistence, profile ownership and reload/close behavior | 5 | Native guarantees are not yet implemented/qualified for browser storage and tabs |
| GUI E2E and failure/recovery qualification | 5 | Structural/legacy-codec/mock tests exist; no verified graphical PQ money/recovery receipt |
| Installed user-wallet release | 5 | No demonstrated complete platform build/release matrix |

The first-web planning score uses weights: visual reuse 20%, domain/contracts 15%, bindings 15%, backup 15%, send/recovery 15%, browser platform 10%, qualification/release 10%. The weighted value is 19.75, rounded to **20**. These weights make the judgment reproducible but do not make it a measured completion metric. For the full web/desktop/Android/iOS product, a broader **10–15/100** readiness band reflects the still-unqualified client platforms; it is not a four-platform release claim.

## 3. Inventory and actual reusable source

Flutter subtree: `62dd60dbdace3aa2927ee389c9662a3a375ff981`. All 209 handwritten Dart source/test files were inspected in the source audit; repository tree counts were independently checked.

| Inventory | Count |
|---|---:|
| Tracked files under `wallet/flutter/` | 354 |
| Dart files | 251 |
| Generated Dart excluded | 42 |
| Handwritten source/support Dart files | 197 |
| Handwritten Dart test files | 12 |
| Source/support physical lines | 19,206 |
| Test physical lines | 533 |

Generated classification: 17 `*.g.dart`, 9 `*.freezed.dart`, 16 `*injectable.config.dart`. Physical-line counts exclude a fictitious final line after a trailing newline. This is an inventory, not 19,206 completed business-logic lines.

The source/support total includes 3,348 lines of design/widgets, 4,497 of largely mnemonic-oriented onboarding, 594 in `MockWalletBridge`, 863 in native/web bridge stubs, interfaces/DI/DTOs and 1,191 lines in the existing stealth feature, excluded from Stage B and not evidence of qualified Stage A. Relevant home/history/receive/send/settings code has real presentation/state value; reuse it as appropriate.

Primary inventory: [workspace](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/pubspec.yaml), [Flutter tree](https://github.com/qaspa-org/qaspa/tree/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter), [application directories](https://github.com/qaspa-org/qaspa/tree/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/apps). Mobile has a launcher; desktop/web/extension currently each only declare `pubspec.yaml`.

### Findings that change the estimate

| Finding | Primary source | Required implication |
|---|---|---|
| Flutter factory/native/web integration incomplete | [factory](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_rust_bridge/lib/src/wallet_bridge.dart), [native](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_rust_bridge/lib/src/native/wallet_bridge_native.dart), [web](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_rust_bridge/lib/src/web/wallet_bridge_web.dart) | Real bindings and session/resource/error behavior are work, not completed by the interface names |
| Send/receive use placeholder account selection | [SendPage](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/features/send/send_presentation/lib/src/pages/send_page.dart) | Connect the real wallet/profile/account and reject stale async results after session changes |
| Dart address versions omit compact PQ version 3 | [Dart codec](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_domain/lib/src/value_objects/address.dart), [Core versions](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/crypto/addresses/src/lib.rs) | Consume the canonical Core codec/profile contract; rebranding alone is insufficient |
| Onboarding creates a mnemonic-based wallet | [repository](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_data/lib/src/repositories/wallet_repository_impl.dart) | Adapt to the accepted independent covered-PQ-key and backup flow; no new derivation |
| Send store treats one Future as txid or generic error | [SendStore](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/features/send/send_presentation/lib/src/stores/send_store.dart) | Display Core operation identity and pending/unknown/reconcile/resume semantics without another send engine |
| Dart history database imports native IO/Drift | [database](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_data/lib/src/database/history_database.dart), [unconditional export](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/packages/core/wallet_data/lib/wallet_data.dart) | Separate supported platform storage; any UI history cache remains a non-authoritative projection |
| Core key generation/signing rejects non-Linux-x86_64 targets | [payment key implementation](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/crypto/mldsa/src/payment.rs) | WASM/mobile/macOS support and tests are common work for either client choice; removing the guard alone is insufficient |
| WASM profile lock is a no-op; PQ backup exports are non-WASM | [profile lock](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/storage/local/interface.rs), [payment/backup methods](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/wallet/payments.rs) | Implement and qualify equivalent browser ownership/persistence/backup semantics |
| Existing WASM SDK is not a finished public Qaspa PQ client API | [handlers](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/core/src/wasm/api/mod.rs), [NPM metadata](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wasm/npm/package.json), [TS example](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wasm/examples/nodejs/typescript/src/wallet.ts) | Reuse exports/types/tooling, then expose the current Stage B operations. Do not recommend an inherited package name as the completed Qaspa SDK |

The 12 Dart test files declare 37 cases: 25 module-shape, 10 legacy address/validation, one mock-bridge and one stale template widget case. These are **declared, not newly executed** tests. The widget case still constructs `MyApp`, while the current launcher defines `KaspaWalletApp`: [test](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/apps/mobile/test/widget_test.dart), [launcher](https://github.com/qaspa-org/qaspa/blob/7afa8c5c8f7bec8201404f5bb869c6c1e68d3bb7/wallet/flutter/apps/mobile/lib/main.dart). This is a source finding, not a claimed executed build failure.

The existing [native Wallet job](https://github.com/qaspa-org/qaspa/actions/runs/48552213551/job/149171932383) at `b2619ed4` qualified 252 library + 6 integration tests, real CLI rehearsal, sibling H4 and supplement. That evidence does not qualify Flutter, WASM or later master commits.

## 4. Shared architecture for the TS option

For the intended web + React Native + desktop direction, prefer one TS application layer and one set of **React Native compatible screens**, rendered on the web through React Native Web. Desktop wraps the same web presentation in one selected shell. A conventional React DOM-only UI can still be a valid web-first choice, but it does not automatically become native mobile UI.

```mermaid
flowchart TD
    Core["Existing Rust wallet core"] --> API["One wallet operation API"]
    API --> Wasm["WASM adapter"]
    API --> Native["Native adapter"]
    Wasm --> Client["Shared TS client and presentation state"]
    Native --> Client
    Client --> Web["Web screens via RN Web"]
    Client --> Mobile["Android and iOS screens"]
    Web --> Desktop["One desktop shell"]
```

This is a proposed source/API relationship, not an existing binary topology. The actual native/Desktop transport and supported target matrix must be selected and qualified; only one desktop shell is counted. Tauri and Electron are alternatives, not two deliverables or a settled choice in this study.

| Responsibility | One authoritative implementation | Client/platform adaptation |
|---|---|---|
| Keys, signing, amounts, addresses/profile, fee/transaction construction | Existing Core/Wallet | Typed inputs/results; exact-value transport and presentation |
| Payment operation identity, reservations, unknown submission and recovery | Existing Wallet durable state | Input drafts, session/view state and rendering the existing operation outcome |
| Covered inventory and backup verification/restore | Existing Wallet contract | File/credential/storage/consent adapters appropriate to the platform |
| State observations and history | Existing wallet/node contract | Freshness, pagination and optional non-authoritative cache |
| UI | Shared wallet features and RN-compatible primitives where chosen | Web/native navigation, keyboard, accessibility, lifecycle and packaging differences |
| Tests | Common conformance vectors and scenarios | Browser tests plus real installed native/binding/storage/device cases |

Do not export raw private key material as a routine presentation DTO. Keep secret ownership and explicit backup/export rules in the existing Wallet boundary. The same codebase does not supply safe multi-device live synchronization or a shared writable wallet file.

### Binding and UI reuse limits

- [React Native Web compatibility](https://necolas.github.io/react-native-web/docs/react-native-compatibility/) and [multi-platform setup](https://necolas.github.io/react-native-web/docs/multi-platform/) describe RN-compatible UI rendered through DOM and explicit platform differences. Existing DOM-only infrastructure is not assumed to be fully portable to React Native.
- [React Native platform-specific code](https://reactnative.dev/docs/platform-specific-code) supports separating the small divergent parts; this is not a guarantee of 100% identical UI/runtime code.
- [Native Modules](https://reactnative.dev/docs/turbo-native-modules-introduction) requires a typed specification, generated interfaces and actual native implementation/registration. Codegen does not turn the current WASM package into a functioning Rust mobile binding.
- [wasm-bindgen numbers](https://wasm-bindgen.github.io/wasm-bindgen/reference/types/numbers.html) maps wide Rust integers to BigInt. The cross-platform contract must preserve exact monetary values through every native/JS boundary; ordinary JS number is not a universal amount representation.
- [uniffi-bindgen-react-native](https://jhugman.github.io/uniffi-bindgen-react-native/) is a relevant reuse candidate, but its inspected documentation explicitly says it is still early and should not yet be used in production. Do not budget a proven universal production binding at zero effort. Compare it with the narrow supported native-module approach during fit.
- Existing TS/React/build/test infrastructure may be reused where it actually fits. Building a general application/plugin/runtime/auth/sync framework is excluded from the wallet estimate. The owner's learning/reuse objective is valid, but that broader infrastructure has its own cost and readiness.

## 5. Counting convention and matched scope

**Count:** new or meaningfully changed handwritten behavior, platform boundary logic and necessary failure/interaction tests. Count each affected implementation once, not added-plus-deleted Git churn.

**Exclude:** generated bindings/DTOs, mechanical forwarding glue, project templates/launchers, router/DI declarations, repetitive form/table/layout markup, styles/design tokens, ordinary formatting helpers, snapshots and fixture boilerplate, routine build config, vendored assets/dependencies, lockfiles and mass renaming. Existing working Rust core and its tests are reused, not re-estimated from zero.

The matching first-web outcome is: create/open/unlock, covered keys and backup verification/restore, receive/payout, balance/history freshness, send review/confirmation, accurate uncertain outcome and original-operation recovery, and real-node browser E2E on one declared browser/profile. Cancellation means the existing allowed pre-submission operation only; no RBF/on-chain abandon.

Excluded product additions: Stage A/stealth/invoices, hardware wallets, swaps/staking, multi-device/cloud synchronization, new key derivation/backup design, independent public network/profile implementation, app-store approval and independent cryptographic audit. Those are not hidden in an interface estimate. Existing code that belongs to those additions is not credited as completed Stage B wallet work.

## 6. First web client: one common base, two client choices

### Common Rust/WASM/browser work — counted once

| Work | Substantive implementation LOC | Meaningful test LOC |
|---|---:|---:|
| Current Stage B API/WASM exports, errors/events and operation identity | 400–700 | 300–500 |
| Core WASM/RNG/target support preserving the accepted signer/contract | 200–400 | 300–600 |
| Browser profile persistence, one-writer/locking and existing backup semantics | 600–1,150 | 650–1,200 |
| Shared module/node failure fixtures and narrow recovery integration | 150–300 | 400–700 |
| **Common subtotal** | **1,350–2,550** | **1,650–3,000** |

### Remaining substantive client behavior

| Behavior | Flutter adaptation | New TS/RN Web client |
|---|---:|---:|
| Session/account/profile and async/error/value projection | Existing repositories/stores need current contracts | New thin application/presentation state over the same core |
| Onboarding/covered receive/backup/restore | Adapt existing mnemonic-oriented screens and flow | Build the accepted flow using shared primitives |
| Send review, consent, unknown/resume/history/freshness | Replace one-shot assumptions with actual Core operation results | Implement the same result projection, without a second payment engine |
| Platform-facing view behavior and meaningful browser tests | Retain compatible widgets; fix native-bound assumptions | Qualify RN Web behavior and the actual WASM adapter |
| **Implementation subtotal** | **1,950–3,350** | **1,950–3,300** |
| **Test subtotal** | **1,800–3,050** | **1,800–3,100** |

Flutter's implementation subtotal comprises session/account 180–300, API projection 250–450, covered onboarding/backup 350–600, operation UI 420–700, observations 200–350, settings/consent 200–350, web compatibility behavior 200–350 and integrated interaction fixes 150–250.

The TS implementation subtotal comprises async/result projection 450–800, session/consent effects 200–400, covered onboarding/backup 650–1,000 and send/recovery/history behavior 650–1,100. Basic screen markup and standard framework plumbing are excluded in both cases.

### Total from today's source to the matched first web outcome

| Choice | Implementation | Tests | Combined |
|---|---:|---:|---:|
| Complete Flutter web, including the common base | **3,300–5,900** | **3,450–6,050** | **6,750–11,950** |
| New TS web client, including the same common base | **3,300–5,850** | **3,450–6,100** | **6,750–11,950** |

The equal combined endpoints are a consequence of broad overlapping estimates and the owner's counting convention, not a productivity benchmark or an assertion of identical engineering time. Flutter retains more existing generic UI, which this convention largely excludes. TS has a natural shared-language fit for the intended clients, but still requires platform/runtime work.

## 7. Full comparison: web, one desktop OS, Android and iOS

For a concrete comparable headline, use **web + macOS ARM64 desktop + Android ARM64 + iOS ARM64**. This is an estimate assumption, not a platform-selection decision or support claim. Windows/Linux desktop distributions are not silently included.

The source-based native baseline first reuses qualified Linux x86_64 semantics; the macOS substitution below explicitly accounts for the additional target/persistence work. Count shared Darwin/iOS fixes once.

| Increment after first web | Implementation | Tests |
|---|---:|---:|
| Common native Stage B API/resource/events | 250–450 | 250–450 |
| Common Android/iOS Core target/RNG support | 200–400 | 300–600 |
| Common native credential/persistence/export adapters | 350–700 | 500–850 |
| Common suspend/resume/session boundaries | 150–250 | 200–350 |
| Additional macOS desktop qualification/adaptation allowance, net of shared Darwin work | 200–400 | 350–650 |
| **Common native/macOS increment** | **1,150–2,200** | **1,600–2,900** |
| Flutter native client adaptation across the selected desktop/mobile targets | **800–1,450** | **1,000–1,800** |
| TS desktop client adaptation | **250–500** | **300–600** |
| TS Android+iOS client adaptation together | **650–1,200** | **800–1,500** |

These are platform adaptations of the same features, not another full UI per OS. The common native ledger includes substantive resource/transport/credential/persistence behavior; mechanical generated wrappers are excluded. The TS client amounts do not hide a second Rust integration or duplicate payment engine.

| Choice: all four selected targets from current state | Implementation | Tests | Combined |
|---|---:|---:|---:|
| Complete Flutter | **5,250–9,550** | **6,050–10,750** | **11,300–20,300** |
| New TS shared client | **5,350–9,750** | **6,150–11,100** | **11,500–20,850** |

These totals already contain the first-web work; **do not add the first-web total again**. The common foundation across this matrix is 2,500–4,750 implementation plus 3,250–5,900 test lines, counted once per chosen route. No operator/Cockpit lines are included.

If the first desktop target is Linux x86_64 instead, omit only the macOS substitution allowance: Flutter total 10,750–19,250 and TS total 10,950–19,800 including tests. A Windows target needs its own target/storage/release assessment; replacing an OS is not a claim of free additional support.

## 8. Confidence, fit and separate next work

Inventory/source findings have high confidence. Readiness and first-web LOC have approximately **5/10 estimate confidence**; additional native/mobile/macOS work is approximately **4/10** before real target builds. These are forecasts, not completed code counts.

Do not convert LOC into a fixed delivery date. Excluding fast boilerplate reduces counted lines more than it reduces integration/debugging time. A TS team's established infrastructure and familiarity may help delivery, while an unqualified Rust/mobile binding can dominate the schedule; neither effect was measured here.

Before settling a client rewrite, the existing Wallet/Core owners should qualify one narrow round trip through the selected binding: current profile/address and exact amount, real operation/error/event, backup/restore boundary and recovery after interruption. Demonstrate the browser target, then one real native target. Use the existing conformance vectors and native Wallet behavior as the reference; do not replace the crypto/storage contract to make a framework demo pass.

Frontend tests alone do not qualify native code, secret handling or platform durability. Browser/multi-tab and native suspend/restart/export cases must exercise the selected adapters and real existing backend. Final receipts remain exact-source/profile/platform scoped.

This document records the comparison and input boundaries only. Implementation belongs to the existing separate Wallet planning/ownership, after the framework/platform choice is made. No Flutter code was removed, no TS application created, no public profile changed and no new runtime qualification was executed by this research.
