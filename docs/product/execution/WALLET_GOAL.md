# Goal: Stage B Wallet — durable ownership, ordinary payments and recovery

**Accountable owner:** Artem (`artemrootman`), Wallet (W), in #58. **Repository:** `qaspa-org/qaspa`. **Scope:** existing P1-04–P1-08 only. This is the wallet implementation and qualification goal, not a new product scope, public launch or whole-chain MVP release.

**Authoritative instructions:** [WALLET.md](WALLET.md) for source paths, ownership, exact steps and acceptance; [Phase 1](../phases/PHASE_1_PQ_WALLET.md) for P1 package boundaries; [Wallet Recovery](../details/WALLET_RECOVERY.md) for storage/backup/operation semantics; [H2–H4 handoffs](../details/DELIVERY_HANDOFFS.md); [composed failures](../details/COMPOSED_FAILURES.md); [Core ownership](CORE_FOUNDATION.md); product [scope](../QASPA_MVP.md); repository [AGENTS.md](../../../AGENTS.md). These documents refine the existing plan; do not create new package IDs or a second wallet specification.

**Current owner-approved scope / research reference (7 December 2026):** the [branch-local research impact matrix](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) marks **RQ-06 critical for actual durable H2/H4 key ownership**, and **RQ-13 high for choosing the final public wallet-backup design**. The accepted W0 approach remains independent random `ml-dsa-seed` v1 keys in verified backup-covered batches. An HD root→child derivation is **an unapproved alternative for study**, not a new KDF/signer requirement or reason to delay existing W1 atomic storage, W2 typed-key integration or current Wallet PR. The source of exact crypto/witness bytes remains Core's candidate [PQ_PAYMENT_V1.md](../../protocol/PQ_PAYMENT_V1.md), not these R&D notes. Separate local storage durability, key-set backup coverage and original signed-operation journals.

**13 December owner follow-up:** [root wallet plan](PQ_ROOT_WALLET_PLAN.md) is a separate pre-Mainnet increment, not a prerequisite of current Testnet/#90. Preserve historical #58 scope and receipts below; no duplicate wallet engine.

## Goal and exact finish line

Deliver one supported native Stage B wallet path that can safely create and own ordinary compact PQ payment keys, receive a real PQ reward/payment, send an ordinary PQ payment with correct change and fee, survive restart and uncertain submission, export and independently restore the covered keys into a clean profile, discover recovered funds and spend them again through the actual client path.

**DONE means:** P1-04–P1-08 are implemented within their stated boundaries; H2 has real generated PQ keys, verified independent backup/import and durable covered-key allocation; P1-05 preserves the original signed operation and never turns an unknown result into a second payment; P1-06/P1-07 restore and use recovered keys through the selected client; H4 proves **mine → mature → pay → receive/change → restart → restore on a clean profile → spend recovered funds** through ordinary node consensus/mempool/P2P. Focused tests actually execute, the integrated funded scenario records real outpoints/amounts and independent node observations, and independent review has no unresolved critical/high findings. Record exact source SHAs, contract/corpus revision, platform, changed files, test commands and executed counts, backup coverage, sanitized artifact references, transactions/outpoints, failures and exclusions in the Wallet PR.

A storage-only pass, successful decryption, generated address, mocked signer, public test-vector seed, screenshot or green parent CI is **not** H2/H4. H2 is an early independently useful wallet result; it does not claim later funded outputs were covered or restored. H4 is the funded wallet recovery result.

**Current execution:** preserve the writer, covered inventory and payment path already merged in #37. Continue the independent residual recovery matrix in #58 while exact producer checks run; a missing current H3 receipt delays its funded H4 join only. Do not recreate completed W1/W2 implementation or claim the new head qualified from the old H4 result.

## Current inputs and branch rules — post-merge

**Post-merge checkpoint — 9 December 2026.** Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash.

Mining #34 `97a38771` / H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042); Wallet #37 `bf43457d` / H4 and supplement [48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962); Services #35 `d41d5f26` / H5 [48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332). The actual H5 job 148335904577 logged H5_JOIN=PASS in sibling mode against those H3/H4 runs; Chromium 7 passed, zero skipped/failed/flaky. Wallet H4 artifact 16290807481 has GitHub-reported SHA-256 7052ba6d4695d785e35dbf30f7975e1587c772a6321ceb587dbc3adb2e8e08c9. This is recorded producer-source evidence, not a new independent download/hash verification or a combined master receipt.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

**Current qualification:** see [STATUS.md](../STATUS.md#qualification-at-this-snapshot) for the dated exact-head run/job results, including failed tests hidden by a green workflow. Preserve the final producer receipts above as historical source evidence; they do not qualify #55, #58 or a new combined master. The failed final #37/#35 Package Trial lanes remain recorded there.

Work in #58 only. Use the existing Core contract/corpus and the actual master-derived node/Wallet source. Preserve the already merged H2/H4 delivery and scope. The remaining W3/W4/W5 cases must be mapped to existing tests first; only gaps receive new tests or narrow fixes. The H4 held-before-node fault is not evidence of node-accepted/lost-ack recovery. Re-check the actual head, receipts, contract and corpus before final qualification. No reopening #37 or independent Services dependency.

## Ownership and non-overlap — mandatory

- **W owns:** existing native wallet persistence, one profile writer, typed payment-key storage after C's handoff, verified key inventory/backup coverage, durable operation records and input/change reservations, restore/discovery, and one selected native CLI/API path.
- **C owns:** `crypto/mldsa/**`, cryptographic key generation/reconstruction/verification contract, compact destination/output/script rules, `wallet/core/src/tx/generator/signer.rs`, transaction mass/resource rules and initial signing integration in `wallet/core/src/tx/generator/generator.rs`.
- **Generator handoff:** C keeps `wallet/core/src/tx/generator/generator.rs` until it supplies the actual method/error/resource contract and exact source revision and explicitly hands the file to W. W must not edit it concurrently. `signer.rs` and `wallet/core/src/tx/mass.rs` remain C-owned; no ownership of the whole directory is implied.
- **W's initial safe files:** inspect/change only existing `wallet/core/src/storage/local/{wallet,payload,cache,interface}.rs`, minimal existing storage/key-data interfaces and their owning tests. Name any additional path before editing it in the PR. Do not change shared manifests, lockfiles, generated bindings or parent-owned files without a named integration handoff.
- One process owns each active native wallet profile. One writer owns each shared source file per change. Coordinate exact file handoffs before a second agent edits.

The Wallet branch must not implement another signer, fee calculator, address codec, consensus rule, indexer, payment database, backup service, distributed coordinator or client journal.

## Core cryptography integration — non-negotiable

Wallet is a consumer of the single Core cryptographic and payment implementation, not a second implementation of it. This section is an acceptance gate for every Wallet implementation/review; it does not create a new crypto specification or transfer Core-owned files to W.

At the checked Core source snapshot (`mvp/core` / Core #33 `2cf18cb3`), the ordinary B payment API is already present as an implementation candidate:

- Use the Core-exported `kaspa_mldsa::PaymentKey` for newly generated ordinary PQ payment keys. The exposed operations include `PaymentKey::generate()`, `PaymentKey::from_seed()`, `seed()` and `public_key()`; use Core's `payment_commitment()` and `verify_payment()` rather than a Wallet-local implementation.
- Persist the explicit Core-defined independent per-key seed representation: material kind `ml-dsa-seed`, version 1, suite 1, exactly 32 bytes. Store its interpretation (wallet owner/account, chain/profile, suite, output association and canonical public commitment) in the existing authenticated encrypted payload. `PaymentKey` itself is not a storage/Serde/Borsh format; do not serialize the Rust object or expose its seed outside the existing authenticated encryption boundary.
- On every import/reconstruction, call `PaymentKey::from_seed()`, derive the canonical public key and commitment again, and compare them with the stored and expected contract values before the key can be allocated, displayed as a receiving destination or used for signing. Reject malformed, wrong-suite, wrong-profile and conflicting material without overwriting the original artifact.
- For ordinary PQ transaction signing, use Core's `PqPaymentSigner` from `wallet/core/src/tx/generator/signer.rs` after C's explicit source/interface handoff. It is re-exported by the generator module. Supply the real populated prevouts and trusted profile/chain context. Do not call a Wallet-specific signer or bypass this path by calling `PaymentKey::sign()` directly on a transaction.
- At this checked revision, `PqPaymentSigner::new()` accepts only Core's `PQ_DEVNET_CHAIN_ID`; the implementation candidate is therefore for `pq-devnet-1`, not production mainnet. Do not advertise mainnet/production wallet support until Core's production identity/genesis/profile and signer path are explicitly defined, implemented and qualified.
- Use the shared Core address/output builder, parser, verifier, transaction identity, witness and resource/mass/fee rules plus the matching shared corpus. Do not reimplement the commitment, signing preimage/context, witness layout, transaction hashes, address codec, fee calculator, VM checks or consensus policy in Wallet.
- Classical `Signer`/`KeydataSigner`, master/delegation keys and inherited expanded ML-DSA key records are not fallbacks or substitutes for ordinary B payment keys. Never truncate expanded key bytes to manufacture a seed, silently regenerate a replacement key, or migrate an unsupported key while discarding the original. Legacy records remain usable only on their explicitly supported legacy profiles; unsupported B import fails closed.
- The current Core `PaymentKey` generation and signing implementation is restricted to Linux x86_64. This matches the initial Wallet execution profile. On any unsupported platform, PQ generation/signing must fail explicitly; never fall back to classical signing. Add another platform only after Core supports it and its real crypto/runtime tests pass. Do not claim Flutter, browser, mobile, macOS or Windows PQ signing from this Stage B goal.
- ML-DSA-44 protects the ordinary payment authorization signature; it does not automatically make wallet-file encryption, password KDF, backup transport, OS entropy qualification or the whole wallet quantum-resistant. Keep the existing encryption boundary unless a separately reviewed change is required, and do not claim whole-wallet PQ protection until those independent properties are assessed and qualified. No new encryption algorithm or backup crypto framework is in W scope.

**Required real integration proof:** generate a disposable key through Core → persist the explicit seed in the encrypted payload → close/reopen → reconstruct through `PaymentKey::from_seed()` → compare public key and commitment → build/decode the shared destination → sign through `PqPaymentSigner` with populated prevouts → submit to the real selected node → verify normal acceptance/relay and spend. Include negative cases for RNG failure, unsupported platform, wrong seed length/suite/profile/commitment, corrupted/unsupported legacy material and classical-fallback rejection. Record exact Core/contract/corpus SHAs and actual executed test counts. A mocked signer, locally reimplemented codec or source-only review does not qualify this gate.

The current branch contract is an implementation candidate, not a release-frozen/public-mainnet guarantee. Revalidate the live Core head, API and corpus at dispatch and after any parent change; if Core changes a method or material tuple, adapt the Wallet consumer to that source rather than preserving a private copy.

## Execution order — preserve prerequisites

W0–W5 below retain the original acceptance contract. W0–W2 implementation is already in merged #37; use its existing tests as regressions. The active #58 assignment is the remaining W3/W4 matrix, accepted-node/lost-reply case and final W5 qualification. Historical source findings below require current-source verification before any new fix.

### W0. Intake and source map — P1-04 entry

1. Read this goal, [WALLET.md](WALLET.md), Phase 1, Wallet Recovery, H2–H4 and AGENTS.md. Record current master, #58 and Mining producer SHAs and exact PQ contract/corpus revision.
2. Inspect the existing native storage path and selected tests: `LocalStore::commit` → inner `store` → `WalletStorage::try_store`, including batch mode, deferred commits, cache publication, export/import, password change, close/reopen and rename. The original pre-implementation source review identified batch-mode and create/truncate write hazards; the durable-writer delivery is now merged. Preserve its regression evidence and change only a demonstrated residual defect.
3. Map authoritative encrypted snapshot fields versus derived history/cache. Identify every writer that can mutate the snapshot, exact durable acknowledgement, selected Linux filesystem/profile assumptions and existing export/import format. Do not introduce a second authority.
4. Record a short source/ownership/input table in the Wallet PR: path, owner, existing behavior, proposed minimal change, producer dependency and exact test. This is not a new tracker.

### W1. First independent delivery — native durable writer, P1-04

This slice **can start now**, before the new PQ key-material tuple is settled.

1. Work only in disposable profiles and isolated test directories. Preserve the original fixture. Never run corruption/loss tests against a user's wallet or shared data directory.
2. Select the smallest suitable existing native Linux lock/replacement primitives. Use a stable exclusive profile lock unaffected by replacing the wallet-file inode; a second writer must fail clearly. Record actual filesystem assumptions. Do not claim network-share or cross-platform guarantees.
3. Route authoritative mutations through one existing wallet coordination boundary. Capture profile/session and revision for asynchronous work; reject stale completion after close/reopen, cancellation or password rotation.
4. Implement the smallest qualified durable replacement: encrypted temporary write on the same filesystem, required file synchronization, atomic replacement and required directory synchronization before acknowledging success. Publish new in-memory committed state only after durable acknowledgement. Preserve a recoverable known-good state.
5. On uncertain replacement/acknowledgement, stop dependent exposure and reopen/reconcile. Never guess that an older valid snapshot is the current complete state. Do not hold the short state mutex while awaiting user input, backup transport or network I/O.
6. Test known record A → replacement B → restart at each meaningful boundary; second writer; failed sync/replacement; lost acknowledgement; stale cache completion; process interruption. Distinguish what process-kill tests prove from actual filesystem/power-loss guarantees.
7. Deliver a reviewable W1 commit with exact behavior, files, commands and real executed assertions. This can be merged independently after its own review/checks; it does not mark H2 or full P1-04 complete.

Use the existing focused test module as a starting point: `cargo test -p kaspa-wallet-core --lib storage::local::interface::tests:: -- --list` enumerates current tests; run intended tests without `-- --list` and add native durability regressions in their owning module. Recheck command validity against actual source before execution; a listed test or two legacy interface tests do not qualify the new durability behavior.

### W2. Typed PQ keys, covered inventory and H2 — P1-04

**Wait only for:** C's P0-05/P0-11 result: exact suite/dependency/features, material kind, encoding version, length, creation/reconstruction/import API, public-key/commitment verification, errors/secret ownership and supported legacy-material disposition; plus agreed chain/account/output interpretation and public vectors. These are producer inputs, not details W should invent.

1. Use the qualified independent per-key representation. Do not serialize an internal Rust object, infer the format from installed crate version, truncate expanded bytes to invent a seed, or assume later independently generated keys can be derived from a master mnemonic.
2. Extend the existing encrypted typed payload/cache/storage format minimally. Bind owner/account, chain/profile, suite, output association, material kind/version and canonical public commitment. Reject malformed, unknown or conflicting material before exposure; preserve the original recovery artifact.
3. Create a bounded inventory of independently generated receive/change/configured payout keys. Commit the immutable set as **uncovered**; no address is returned, configured for payout or otherwise exposed yet.
4. Export using the existing authenticated path. Independently import/verify in an isolated profile and compare the complete recovered key set and public interpretation. Preserve the prior verified artifact until the replacement is actually verified.
5. Record the exact artifact/key-set coverage receipt and separate independent-copy custody acknowledgement. A second file on the same device alone does not satisfy the selected device-loss failure domain. Do not add a backup provider/cloud.
6. Reserve a covered key for one logical operation under the writer and durably commit before returning/configuring/using its destination. An intact retry reuses that reservation; another operation cannot consume it as fresh. Keep committed or possibly exposed keys after uncertain outcomes.
7. Reopen, lock/unlock, export/import and password-change round trips must preserve the same typed keys, commitments, reservations and coverage interpretation. A stale backup cannot mark a different batch covered.
8. Give N one deliberately configured covered payout destination and a public fixture reference. Reusing it for multiple rewards needs no fresh key/backup per block and makes no Stage A unlinkability claim.

**H2 acceptance:** real disposable PQ keys generated/reconstructed by the selected API; durable storage; verified independent import of the exact set; coverage/custody receipt; concurrent last-key reservation; interruption/lost-acknowledgement cases; covered payout fixture; actual executed tests and source/vector references. Placeholder keys, mocked import or successful decrypt with missing keys do not qualify. H2 is not funded H4.

### W3. Ordinary sending and operation safety — P1-05

**Start design and focused tests early. Integrate real signing/broadcast only after:** W1/P1-04 primitives and C's actual signer, authoritative prevout, resource/mass/fee, supported-shape and error contracts.

1. Use one existing wallet backend for receive, balance, send, send-all and status. Keep minimum authoritative operation/reservation state inside the existing authenticated snapshot; optional history is derived.
2. Reserve eligible owned inputs and covered fresh change under the same writer. Concurrent local sends cannot independently reserve overlapping inputs or the same change key.
3. Bind one scoped operation handle to the confirmed destination, amount, chain and fee envelope. Concurrent confirmation and a lost preparation acknowledgement resume the same saved operation, not a second one.
4. Sign the captured immutable revision through C's real API; recheck session/revision, finalized shape and actual fee before accepting the result. Changed intent/fee requiring confirmation cannot pass through an old acknowledgement.
5. Durably persist original signed bytes, identifiers, input/change associations and operation state **before** the first broadcast. Preserve exact-byte evidence where transaction ID alone does not cover all witness bytes.
6. Serialize pre-submission cancellation and the first-attempt transition. Commit the possibly-submitted marker before RPC; release the writer for network I/O. A crash between marker and call is deliberately treated as unknown.
7. A timeout/lost reply is unknown/pending. Reconcile original identifiers/outpoints; any permitted rebroadcast uses identical original signed bytes. Never automatically re-sign, change inputs/fee, create a replacement or issue a second payment.
8. Distinguish resuming the original request from a separately confirmed new payment. The latter requires an explicit separate action and disclosure that the first may also be accepted. A matching destination/amount alone is not a global deduplication key.
9. Release reservations only after documented pre-submission cancellation or definitive reconciliation. Rejection/absence from one endpoint does not prove an earlier attempt never propagated.
10. Reject unsupported intermediate transaction shapes before any submission. If the selected existing generator includes a multi-step flow, preserve its existing journal and truthful partial completion; do not add a new execution engine.

**Acceptance:** interrupt around every authoritative transition and RPC; duplicate/concurrent confirmation; lost preparation/send reply; cancel/sign/broadcast races; independent simultaneous sends; final-fee change; rejection/conflict/reorg; restart with original bytes intact. Test through the real selected backend/client, not only mocks or disabled buttons.

**First B excludes RBF, fee bump and on-chain abandon.** Keep the accepted prioritization: intended short blocks make their MVP benefit limited, but do not guarantee prompt inclusion. Safe original-operation retry and ambiguity/reorg reconciliation remain mandatory. Do not remove or rewrite inherited node RBF support.

### W4. Restore, discovery and one supported client — P1-06/P1-07

**Start source inspection, isolated import/discovery design and client shell against explicit interfaces now.** Claim funds completeness only after actual key/storage/RPC/source inputs are qualified.

1. Restore into a clean isolated directory using P1-04's verified key-set import. Preserve the original artifact and retire the controlled previous writer; independent active clones remain unsupported.
2. Recover every covered key and chain/account interpretation without changing key bytes/destinations. Retire uncertain allocations (including zero-balance/unpaid destinations) from fresh issuance; keep them owned/watched for reconciliation.
3. Report key coverage, operation/journal coverage and historical coverage separately. A backup of keys does not reconstruct a later send intent or original signed bytes it never contained.
4. Restore surviving outgoing records conservatively. Missing intent/bytes cannot be reconstructed or resent automatically; a stale record is not proof of never-submitted state.
5. Register and scan every retained destination using actual RPC ordering: registration, initial UTXOs, buffered/live notifications, deduplication and final reconciliation. Do not invent an atomic remote snapshot or an HD gap window for independent keys.
6. Validate returned outpoints/destinations and expected chain. Reconcile reconnect/restart/reorg. Incomplete/unavailable source coverage stays incomplete, never a verified zero.
7. Keep current funds distinct from complete historical transaction/lifetime totals. Preserve spent keys for reorgs and late receipts; disclose pruning/source limitations.
8. Expose create/open/unlock, covered receive/payout, balance, send/status/resume and backup/restore through **one selected native CLI/API path** using the same backend. No graphical/mobile client is implied.
9. Check expected chain/genesis before constructing payments. Preserve exact atomic values and canonical addresses. Surface locked key, unsupported shape, key exhaustion, unknown send and incomplete scan explicitly.

**Acceptance:** clean-profile restore; wrong password/tampered/truncated/unsupported artifact rejection without replacing the original; watch-only cannot sign; reorg/receipt during initial scan; repeated notifications/reconnect converge to one current record per outpoint; stale journal never triggers automatic second payment; actual client lost-handle/reopen path is exercised.

### W5. Funded wallet join — H4, P1-08 and remaining P1-04/P1-06

This is the final Wallet-owned integration, not a reason to serialize earlier work behind ASIC or Services.

1. Obtain H3 from N: actual dev-chain reward outpoint, accepted context/amount, maturity predicate and exact node/build/network identity. A share, simulated DB row, classical faucet or assumed wall-clock delay is not H3.
2. Use C's actual compact output builder and W's H2 covered payout key. Verify premature spend rejection, then spend only after the supplied maturity predicate is met.
3. Through the production wallet CLI/API path, receive and send ordinary PQ payments with real signing, inputs, change and fees. Use a second wallet/address and independently inspect accepted results through the node.
4. Start from the verified backup made before later receive/change/reward allocations. Remove/close the working profile and restore into a clean profile. Prove the earlier backup actually covers each later exposed key; if it does not, H4 fails.
5. Discover and spend recovered funds through the ordinary wallet path. Compare the real node's accepted UTXOs/outpoints and exact amounts, not only wallet UI state.
6. Exercise restart, lost submission acknowledgement, same-byte resume, reorg/removed/reaccepted state, restore and repeated spend. Preserve unknown operations and original signed bytes.
7. Give the integration owner the H4 receipt with exact source, contract/corpus, H2 artifact/coverage, H3 reward/maturity, transactions/outpoints/amounts, node observations, actual test counts and exclusions.

**Do not wait for:** Services #35, Explorer, a public website, physical ASIC purchase or public-mainnet launch to implement the independent wallet path. The final H4 uses a controlled network with real node consensus, normal PQ validation/mempool/relay and valid PoW. Hardware qualification remains N's separate gate.

## Tests, review and evidence

- Revalidate every command against checked-out source. Begin with existing storage tests; add targeted native persistence tests, then real key API/import/export tests, operation lifecycle tests, scanner/recovery tests and finally real funded H4. Record exact executed/passed/failed/skipped/ignored counts; a skipped test is not PASS.
- Use disposable profiles, keys and backups. Never commit production secrets, seed material, private backup locations or user data. Public fixtures use disposable test keys and explicit provenance.
- For each bounded slice, write a short Markdown plan in the Wallet PR: touched files, changed LOC estimate, complexity/reliability/confidence (1–10), concrete acceptance and actual commands. Implement the smallest patch, run focused tests, independently review, fix and rerun; repeat for each slice and then run H4.
- Use at least one independent storage/security reviewer and one independent transaction/recovery reviewer. Reviewers must not edit the same files while the owner is implementing them. Fix reproducible critical/high findings and rerun affected checks. Never invent an APPROVED review or report queued/skipped CI as PASS.
- Keep the PR Draft until its owned scope and applicable parent checks/reviews are complete. H2 can be accepted/merged independently on its own evidence without waiting for H3/H4; do not mark all of P1-04 complete on H2 alone.
- Report current branch/PR/base SHA, exact Core contract/API/vector revision, P1 package statuses, H2/H4 receipts, changed files, actual test invocations/results, independent review findings, unresolved C/N inputs and next independent action.

## Scope exclusions and no-go conditions

- No Stage A invoices, invoice registry, stealth/privacy claims, new derivation/key hierarchy, RBF, fee bump or on-chain abandon in B.
- No new wallet database, second state store, generic event/backup/provider/migration framework, distributed coordinator, cloud backup provider, mobile/graphical/hardware wallet or offline-signer product.
- No changes to consensus, node/bridge reward logic, Services/Indexer or parent-owned Core/Mining/Sync files.
- Do not invent cryptographic/key encoding, signing preimage/modes, output/address bytes, resource formulas, maturity rules or source trust. Stop only the dependent slice and request the exact producer result; continue independent work.
- If durability/coverage/source identity is uncertain, stop new key exposure or new payment submission, preserve existing ownership and original operations, report uncertainty and reconcile. Never silently fall back to an uncovered key, older assumed-current backup, different chain or second payment.

## Suggested agent allocation

**Recommended root agent: Claude Code Opus 5 / High effort.** The root owns source/contract boundaries, wallet state transitions, integration and final acceptance.

Use at most two parallel implementation/research helpers initially, with non-overlapping files:
- **Sonnet 5 / High:** independent audit and targeted implementation/test work for native storage durability, profile locking, interruption and backup verification. W remains the only writer for wallet storage files.
- **Sonnet 5 / Medium:** source/test inventory for existing CLI/API, RPC scanning and recovery fixtures; may implement a bounded non-overlapping client/test slice after W assigns exact files.
- **Independent final reviewer: Opus 5 / High:** review key ownership, backup coverage, send/cancel/unknown-result/reorg invariants and actual H4 evidence. Do not have the reviewer edit active owner files.

Use only model aliases/effort levels available in the runner. Strong models do not replace actual tests, source checks or independent review.

## Completion report

Wallet DONE only when P1-04–P1-08 have the stated implementation evidence and H4 has run through the real selected wallet client on the controlled chain. If H3 or another producer is not ready, report the exact dependency and keep only the funded join open; do not mark H4 PASS. Public Stage B qualification/launch remains with the integration/release owner and is outside this Wallet goal.
