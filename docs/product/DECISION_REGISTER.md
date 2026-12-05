# Qaspa — Protocol Freeze and Critical Decision Register

**Status:** Detailed implementation planning; no protocol bytes, runtime result or launch readiness established by this register.

**Parent:** [Execution map](README.md). Accepted alternatives remain in [OPEN_DECISIONS.md](OPEN_DECISIONS.md). The enforceable B-to-A design boundary is in [UPGRADE_COMPATIBILITY.md](UPGRADE_COMPATIBILITY.md).

[Team execution](TEAM_EXECUTION.md) assigns shared-file ownership and H0–H7 handoffs. [Risk controls](RISK_REGISTER.md) map these decisions to failure behavior and qualification. The 19 D-items remain exact closure obligations, not additional product scope. D17–D19 were added after the 5 December 2026 planning review; they add decisions, not packages.

Use the [protocol](details/PROTOCOL_BOUNDARIES.md), [wallet](details/WALLET_RECOVERY.md) and [accounting](details/CHAIN_ACCOUNTING.md) details for source inputs, logical records and atomic boundaries. Their proposals map into existing code; exact adopted fields/bytes still close here and in the one normative specification/corpus. [Composed failures](details/COMPOSED_FAILURES.md) make information limits and combined interruptions observable.

## 1. Decisions already accepted

On 5 December 2026 the owner accepted transparent PQ payments first (Stage B), receiver unlinkability later (Stage A), the other recommended engineering directions with their existing evidence conditions, and the requirement to build the common compact payment/reward format into B.

The first A release is planned to reuse the released B transaction, verification and relay contract. A feature requiring changed consensus is separate future scope. Product acceptance does not establish that this compatibility is already implemented.

Do not send the same alternatives back to the owner as unresolved. Engineers resolve ordinary implementation choices through source inspection, measurements and review. Escalate a concrete tradeoff only when evidence would change an accepted product/security property, such as a different security target, address format, monetary policy or public-launch commitment.

## 1a. Decision-to-package map

Phase files and task briefs cite packages, not D-items. Use this map to find which D-items a package must close. Owner lanes follow [Team execution](TEAM_EXECUTION.md); "needed by" is the latest point before dependent work is blocked.

| D-item | Closing packages | Owner lane | Needed by |
|---|---|---|---|
| D01 | P0-01, P0-14, P0-15 | Integration | E0 candidate; recheck on baseline change |
| D02 | P0-03, P0-09, P2-01, P2-02 | C, N review | E0 candidate |
| D03 | P0-06, P0-09 | C | E0 candidate |
| D04 | P0-04, P0-07, P1-01 | C | E0 candidate |
| D05 | P0-05, P0-08, P1-02 | C, W for signer | E0 candidate; external review before final G0 |
| D06 | P0-10, P1-03, P2-04, P0-15 | C formulas, N measurements | Formulas at E0; values at final G0 |
| D07 | P0-03, P2-02, P2-03, P2-07 | N with product owner | Parameters before G1 genesis |
| D08 | P0-11, P1-04, P1-05 | W | Before P1-04 implementation |
| D09 | P0-11, P1-04, P1-06, P4-02, P4-05 | W | Before any receive/change/reward key is exposed |
| D10 | P1-06, P2-08, P3-02, P4-04 | W, N, S | Before G4/G7 |
| D11 | P0-12, P3-01, P3-03 | S | Before P3-01 freeze |
| D12 | P3-02, P3-04 | S | Before G8 |
| D13 | P0-02, P3-06, P3-07, P3-08 | S (release) with product owner | Before G9 |
| D14 | P4-01, P4-03 | W | Before P4 implementation |
| D15 | P4-02, P4-04, P4-05, P4-06 | W with privacy reviewer | Before G6 |
| D16 | P2-09, P4-07 | Integration | After B release; closes G6 |
| D17 | P1-05, P3-01, P3-08 | N with product owner | Before final G0 |
| D18 | P0-10, P1-03, P1-05, P2-04 | C formulas, N measurements, product owner target | Target before E0; values at final G0 |
| D19 | P0-07, P0-14 | C | Identifiers at E0; procedure at final G0 |

## 2. What closes a decision

A resolved item needs a recorded choice, rationale, exact fields/bytes or behavior, rejected alternatives, affected code and tests, the selected implementation baseline, and review evidence appropriate to the risk. A document saying that a choice is required does not close it.

The closure lists below describe the full path to qualification. Exact definitions and an explicitly identified candidate measurement envelope unblock the corresponding implementation; runtime, measurement and required review evidence close Qualified before the applicable release. They are not prerequisites to writing the code needed to obtain that evidence. Final release-critical values must be resolved and frozen before public B enablement.

Use these states:

| State | Meaning |
|---|---|
| Accepted direction | Product/engineering preference is settled; exact definition or qualification may remain |
| Defined | Exact contract and test expectations are recorded |
| Implemented | Code exists at the cited commit; this is not release qualification |
| Qualified | Applicable tests/review pass for the identified binaries and configuration |
| Deferred to A | No dependency from B except the explicitly identified shared foundation |
| Separate future scope | Excluded from both the B release and first A update |

The exact shared contract should be consolidated into one **planned new** file, `docs/protocol/PQ_PAYMENT_V1.md`, with a small reference corpus at **planned new** `testing/fixtures/pq_payment_v1.json` and an adjacent schema/README. These artifacts do not yet exist because this PR changes the plan only. Avoid several contradictory specifications or a generic protocol-registration framework.

## 3. Shared decisions that must close before B

### D01 — Selected source baseline and integration order

**Direction:** Consume an explicitly selected Qaspa/upstream baseline and preserve declared Qaspa invariants.

1. Record exact repository and commit/tree IDs for the implementation branch and each imported PR component.
2. Review the portions of PR #18 that change opcodes, signatures, serialization, resource accounting, database/P2P/RPC contracts and mining before freezing those fields.
3. Reconcile overlapping PR #19 and PR #20 crypto/storage/service work once. A file appearing in two branches is not two independent fixes or two qualifications.
4. Record whether each relevant upstream change is included, adapted or deferred. Re-run only the compatibility checks affected by that selection.
5. Freeze protocol identifiers against this selected opcode/version map; do not allocate from a stale table.

**Closure:** A reproducible baseline manifest plus an explicit dependency map. Completing every unrelated upstream migration is not a prerequisite for B product work.

Each handoff identifies the contract/corpus revision and exact producer artifact, not only a branch name. Apply Phase 0's change-impact table when that input changes; keep unaffected work moving. A candidate release is qualified before publication; record release references when that same artifact set becomes the actual B baseline consumed by A.

**Responsible:** Integration owner with protocol/wallet/service owners. **Timing:** P0, repeated when a relevant source baseline changes.

### D02 — Chain identity, genesis and address network binding

**Direction:** Explicit immutable Chain ID plus an independent reproducible genesis, with fresh allocation rules and no premine.

Define the Chain ID construction and how genesis commits to it without circular hashing. Define distinct chain identity for each supported network instance, which identifiers appear in signed messages, how RPC/P2P expose or validate them, and which local configuration identifies the expected genesis.

Concrete qualification networks can be instantiated from the settled construction before final production genesis values exist. Pin those actual test values and overrides; never present them as production qualification. Compare remote identity with trusted expected configuration on startup and endpoint change; discovering an identity from RPC does not authorize trusting it.

Record the actual source/transport trust model. A matching Chain ID/genesis response is not proof that a malicious endpoint reports correct state. An own validated node or explicitly approved remote source is a declared assumption; do not add an unplanned light-client proof system or imply one exists. Offline signing must identify which prevout/amount/network facts are trusted or independently verified.

Define the exact address HRP/namespace-to-network mapping together with D03. A displayed Qaspa name or inherited Kaspa alias is insufficient. Wallets and offline signers must know the expected chain contract; online signers also verify the node's identity and application readiness. Reject ambiguous or unsupported custom-network mappings instead of silently selecting a generic devnet.

**Closure:** Identity/manifest vectors for each supported network, successful same-network handshake and signing, and specified rejection of mismatched identities across every participating component.

**Responsible:** Protocol owner; clients consume the same contract. **Timing:** Before address/signing interoperability is frozen.

### D03 — Commitment security, address encoding and length

**Direction:** Reviewed compact PQ commitment, Bech32m address and separately versioned future invoice envelope.

These choices must be resolved together:

- hash construction, canonical public-key input and domain separation;
- commitment digest length and the intended security claim for the complete authorization construction;
- address version, suite interpretation, network binding, checksum and padding;
- supported text case, accepted lengths, canonical output and rejection of ambiguous encodings;
- identical parsing in Rust/native/WASM and every service that constructs or accepts an address.

The current codec's filename does not prove it implements standard Bech32m. Standard Bech32/Bech32m has a 90-character limit; a raw 64-byte payload alone requires 103 base32 symbols, before other fields. A 32-byte Chain ID concatenated with a 32-byte digest has the same length issue. Do not truncate a commitment, silently extend the standard, or claim a prefix alone gives cryptographic network binding.

**Recommended resolution process:** Evaluate the accepted compact 32-byte candidate against the reviewed security target. If qualified, preserve standard Bech32m and use a precisely defined network mapping with independent Chain ID checks/signing. If a different digest size is required, present that concrete security/encoding tradeoff before B, not after funds exist. Bitcoin witness-program rules are not Qaspa script-version rules merely because both use the generic checksum format.

**Closure:** Exact address/output bytes and lengths, source-supported security rationale, cross-language encode/decode vectors and a successful real pay/spend round trip.

**Sources:** [BIP 173](https://bips.dev/173/), [BIP 350](https://bips.dev/350/), and the source audit in [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md).

### D04 — Supported monetary outputs and script semantics

**Direction:** One reviewed compact, enforceably PQ output contract for B ordinary payments, change and mining rewards, reused by A.

Specify permitted output/script versions and templates, the actual verifier, and which rules apply when creating an output versus spending an existing output. Audit consensus validation, not just mempool classification. Define all inherited direct-ML-DSA, classical, generic script-hash and stealth paths as allowed under the final contract, isolated to another explicitly named profile, or prohibited in B.

Unknown semantics must not create spendable value without the required authorization. Retaining upstream files or legacy tests does not require enabling their monetary paths in Qaspa B.

Distinguish the exact no-output/no-premine genesis metadata record from spendable reward outputs. Optional nonspendable data-output features are not required merely to describe that existing distinction. Locate context-free checks separately from populated-prevout, maturity/amount/acceptance and cryptographic checks. Existing skip/cache paths require explicit valid prerequisites and revalidation boundaries; no new cache framework is required.

Invoice identifiers, expiry, customer identity and issuance status remain outside the on-chain output. No invoice-only output type is needed for A.

**Closure:** Supported-type table, complete consensus boundary review and defensive positive/negative vectors proving the selected authorization policy. No new opcode byte is assigned by this plan.

### D05 — Signing, suite, randomness and dependency lifecycle

**Direction:** The accepted ML-DSA-44 candidate, chain-bound versioned signing preimage, fixed non-empty context, hedged signing and an explicitly qualified randomness profile.

Freeze exact serialization/domain/context and sighash behavior, including every mode exposed by a supported signer. Keep secret-key generation/signing policy separate from deterministic consensus verification. Confirm the chosen library API on every supported target; a version bump or a seed-buffer length is not assurance evidence.

Freeze transaction ID, full hash, witness and finalization/recalculation behavior with the preimage. Hedged signature bytes may differ; deterministic verifier decisions remain mandatory. A transaction identifier alone does not prove equivalent signature-validation inputs. The exact implemented relationship is part of UC-13 and the common corpus.

Resolve the dependency migration, current upstream advisories/errata, test vectors, key-copy/zeroization behavior and platform RNG qualification. Record the security claim actually supported. A fallback requiring reduced assurance is a concrete claim change; it cannot silently retain the higher claim.

Offline/PSKT/native/WASM paths either use the same finalized contract and pass vectors, or are explicitly unsupported in the first release. Do not leave a generic classical signer as fallback.

**Closure:** Pinned dependency/toolchain, contract vectors, deterministic verification agreement, signing/RNG failure behavior and required cryptographic review findings disposition.

### D06 — Serialization, mass, fees and admission policy

**Direction:** Actual compact-PQ transaction shape drives consensus and wallet accounting; policy is class-aware.

Freeze witness element lengths, full witness length, canonical pushes, transaction framing, signature cost, compute/transient/storage mass, transaction/block limits, fee rounding, dust and supported input counts against the selected upstream baseline.

Keep actual transport serialization and the protocol's deterministic size meter as distinct quantities. The inspected core computes compute/transient/storage components; wallet and generator helpers need agreement with the selected core formula, including actual script storage plurality and the final signed shape. A scalar fee-selection convenience must not replace independent consensus dimensions. The [protocol detail](details/PROTOCOL_BOUNDARIES.md) maps these consumers and measurement obligations.

The current 3,739-byte witness and 4,000/2,500 policy are candidates, not timeless constants. If the format changes during P0, regenerate estimates and boundaries from the final bytes. A requirement to reject legacy B monetary paths is separate from preserving bounded legacy policy for profiles/tests that still support them.

Wallet preflight, node admission and miner selection must agree. Explain an over-limit send and provide a bounded, explicitly priced plan; do not split payments or consolidate privacy-sensitive inputs invisibly.

**Closure:** Measured serialized fixtures, exact fee/mass calculator agreement, bounded-resource verification measurements and successful normal-policy relay/mining of the supported shapes.

### D07 — Monetary parameters and all reward paths

**Responsible:** Product owner decides the values; N lane implements and simulates them. **Timing:** Before G1 genesis construction (P2-02). Until then G1, G5 supply recomputation and G9 supply audit cannot close.

**Current code is inherited, not chosen.** On pinned master, `MAINNET_PARAMS` in `consensus/core/src/config/params.rs` still carries Kaspa's DNS seeders, 10 BPS and Kaspa's subsidy schedule; its `deflationary_phase_daa_score` comment subtracts the three days Kaspa's own network was down after its launch. Every value must be replaced by a recorded decision, not carried over.

**Direction:** Fresh independent genesis, published emission/DAA parameters and open participation, using the existing PoW direction.

Specify supply units, maximum arithmetic ranges, emission/subsidy schedule, DAA and maturity parameters, fee aggregation and every BlockDAG reward construction path. Validate merge-set reward distribution and aggregate paths, not only the block producer's requested payout script.

The [reward/accounting detail](details/CHAIN_ACCOUNTING.md) separates source contribution, constructed reward outpoint, authoritative acceptance and actual UTXO entry metadata. Maturity uses that entry's score and the validator's point of view under the selected predicate; the raw containing-header score is not an interchangeable input. Freeze an independent expected ledger including excluded/fees-only branches and zero-output cases, then compare the same monetary category at a declared view.

Do not copy a block-rate, launch difficulty or slow-start policy without recording the selected parameters and their consequences. A slow-start or permissioned-mining change is outside the accepted default unless a concrete later decision changes it.

**Closure:** Deterministic genesis and supply calculations, boundary simulations, compact PQ rewards on all paths, maturity enforcement and actual reward spends.

### D08 — Wallet persistence and minimal schema evolution

**Direction:** Extend the existing encrypted storage/account abstractions with the smallest data model needed for the shared PQ path.

Freeze stable account/key/chain/suite/output identifiers. Keep ownership independent of whether a key is later used for an invoice. Treat optional purpose/label metadata as metadata, not a second account type or a different spending authority.

Specify atomic durable writes, fsync/replace behavior per supported platform, single-writer/concurrency rules, interruption recovery, encryption/authentication and schema version handling. Local durable storage and a recoverable independent backup are different properties.

The same writer boundary includes background receive/change/reward allocation, signing/submission and later invoice reservations. Before first broadcast, persist original signed bytes, contract-defined identity, payment intent, inputs/change and pending state. Serialize cancellation with first submission. An ambiguous timeout never authorizes a replacement payment or automatic reservation recycling; reconcile the original transaction through its actual state.

Specify authority and lifetime per logical record: fund-control material, coverage/allocation state, original pending operation and rebuildable history/cache are not interchangeable. A late signing/background result rechecks the current operation/profile state before submission. A valid older snapshot cannot silently establish that newer exposed keys never existed; preserve recovery candidates and report incomplete state. Do not attempt a distributed transaction across unrelated files/services when one authoritative wallet record plus rebuildable projections suffices.

Use an explicit small migration for a real schema change. Avoid a migration framework, plugin registry or separate wallet database solely for A. A change that requires no schema migration should not manufacture one.

**Closure:** Fault/interruption evidence, reopen and clean-machine restore, stable key ownership, and a documented safe path for unsupported older software.

### D09 — Backup coverage, key inventory and restore semantics

**Direction:** A bounded inventory of independently generated, durably stored and backup-covered keys is shared B foundation for receive, change and reward destinations. A reuses this primitive for invoice reservations; it does not introduce a second recovery system or an unreviewed HD derivation scheme.

Define a recovery package sufficient to recover the keys and their network/suite interpretation. Distinguish recovery of funds from recovery of later invoice/customer metadata. Do not claim a static old seed/backup can derive independent future random keys.

Verify backup contents through the existing export/import path and record the destination/acknowledgement policy separately. Another file on the same device does not establish resilience to losing that device. The recovery claim assumes the verified copy remains available outside the lost wallet's fault domain; report whether that is an acknowledged user-managed export or a configured automatic destination. Do not add a cloud-backup service merely to implement the initial covered inventory.

Use a small backed-up batch for B and A instead of manual backup after each payment. A key may be exposed only after satisfying local durability and the declared backup-coverage policy. This includes a fresh change key allocated during an ordinary B send and a miner's reward destination. Define exhaustion, failed backup, interrupted allocation and retry behavior. On exhaustion, stop new-key exposure and transactions requiring uncovered change; existing keys/funds remain owned and recoverable. Do not silently reuse a destination or weaken coverage to continue.

Bind coverage to the exact immutable key set, chain/suite interpretation and verified recovered contents. Reconcile a lost export acknowledgement against that identity. A transport/file-write success alone does not prove the right keys are recoverable. Intentionally configured repeated mining rewards may use one already covered payout address; the plan does not require a fresh key or backup for every block. Fresh destination allocation still uses the shared boundary.

Define artifact-specific credentials and retention. Changing the live password does not re-encrypt prior exports or revoke keys already contained in them. Bound snapshot/backup/scan and pending-operation work from measured costs; eligible journal compaction must preserve keys, unresolved original sends and the ability to reject expired retry scopes safely. No silent key deletion, future-key derivation claim or automatic coin sweep is introduced to control growth.

A restored snapshot can have keys but stale issuance metadata. Retain and scan those keys, including keys for invoices that have not yet been paid. Do not infer from zero chain activity that a key is safe to reuse for a new invoice. Retiring a restored batch from new issuance is a small, understandable alternative to distributed multi-device reservation.

**Closure:** Verify a B backup, use newly exposed receive/change/reward keys from its covered inventory, lose local wallet state, restore and spend all expected funds. Add crash/stale-journal scenarios with no automatic reissue from uncertain inventory and recoverability of late payments. State explicit limits for simultaneous cloned wallets. A can consume already-covered unexposed B inventory; a newer backup is needed only for keys/metadata not already covered.

### D10 — Recovery data availability and rescan contract

Define what information is needed to rediscover B and A funds, how scans resume, and what happens if a serving node/indexer is pruned, incomplete or unavailable. Balance discovery and full transaction history are separate capabilities.

A checkpoint must bind chain identity and have a documented completeness boundary. A service starting from a recent tip cannot silently claim history from genesis. A restored wallet must not mark a partial scan complete or permanently miss a late invoice payment.

Bind scan/subscription handoff to a stated observation point and reconcile the boundary without missing late outputs. On endpoint change, recheck trusted chain identity and resume/history capability. Funds keys, invoice metadata and outgoing transaction journals have separate coverage: a key-only stale backup can recover owned funds but cannot reconstruct a lost pending intent or prove an unobserved transaction never propagated. Never automatically recreate such sends.

Current unspent discovery also cannot reconstruct already spent invoice receipts or missing business terms. State current-funds, historical-payment and metadata completeness separately. Batch retained independent destinations within declared RPC/memory limits; absence of payment or expiry never makes a possibly disclosed key safe to drop.

**Closure:** Clean rescan against the supported data source, interrupted/restarted scans, reorg reconciliation and an actionable incomplete-history result.

### D11 — RPC, SDK and service contracts

Freeze the minimum identity/capability fields needed by B clients, the representation of addresses/output classes, amounts and acceptance state, and consistent errors for unsupported chains/contracts.

Use exact integer atomic amounts or a canonical representation that survives languages with limited integer precision. Do not add network/protocol discovery frameworks: a small explicit identity/contract check is sufficient. A transport connection or a generic network enum is not complete application readiness.

All exposed paths must agree: node RPC, native/WASM client, indexer, API, socket and browser. Optional/offline clients must have an explicit support boundary; an unimplemented bridge method is not a qualified surface.

Specify complete supported ranges and overflow/rejection behavior through SQL and external representations. Compare accounting at a common checkpoint and expose lag/unavailable state. Present historical accepted receipts separately from current UTXOs/spendable balance; spending a received output does not erase its receipt history.

The range proof distinguishes individual values, current unspent stock and cumulative received/turnover. Page ordering, totals and the advertised view must be coherent; request-count limits alone do not bound a reused payout address's response. Map actual script version/bytes separately from display labels and expose source/readiness capabilities through existing responses. No automatic whole-schema widening or new snapshot service is implied.

**Closure:** Shared fixtures, live application-level identity checks, exact amount round trips and consistent accepted/reverted transaction state.

### D12 — Indexing, storage changes and events

Specify complete initial ingestion, restart cursor, idempotence, acceptance/reorg updates and late/replayed notification handling. Record whether an index is complete from genesis or a declared checkpoint. Validate both the database and what the browser actually presents.

Define the backfill/live cutover, durable effects/checkpoint boundary and progress of required derived views. Test a quiet final batch, missing referenced outputs, interruption/replay and consistent backup/restore. Publish readiness only for the range/views actually complete. Existing database transactions, entity keys and bounded catch-up are sufficient; no new event platform is required.

Map canonical monetary identity, block appearances and raw-byte provenance to distinct logical roles; one transaction can have multiple appearances without multiple credits. Define the smallest accepted-effect/progress unit and which prerequisites must already be durable. Source selection, history range, finality/acceptance observations and derived-view freshness are separate facts, not one universal synced flag.

Changing wallet invoice metadata does not itself require changing the public chain schema, storing customer/invoice identifiers in the explorer or rebuilding the entire index. Add fields or migrations only for a demonstrated service need. Rollout must protect old data and make unsupported downgrade explicit.

**Closure:** Populated database upgrade/restart, replayed event and reorg evidence, balance/history agreement, and A ingestion with unchanged B on-chain format.

### D13 — Release profiles, hardware and public-launch decision

Keep implementation qualification separate from operational authorization:

| Profile | Allowed evidence/claim | Remaining boundary |
|---|---|---|
| Local controlled development | Fast iteration and deterministic test funding on declared test-only parameters | No public-network or hardware-production claim |
| Demonstration testnet | Reproducible public or controlled demonstration with explicit test funds and reset policy | No mainnet custody/security claim; external deployment still requires a concrete authorized target |
| Public Genesis/mainnet candidate | Every applicable B release gate, reviewed final parameters, hardware reward path and published operating procedure | Launch time, budget, infrastructure and explicit go/no-go must be concrete |

Planning and local development can continue before the launch venue/budget/date is chosen. A missing ASIC result is recorded as missing hardware qualification, not hidden by a software-miner PASS. Test-only parameters never silently become mainnet parameters.

Distinguish disposable local networks and explicitly resettable demonstrations from public monetary history. Once public B funds exist, recovery preserves genesis/identity/old-output rules and history. A software rollback is not a genesis reset; disabling first A must retain all issued keys, pending sends and late-payment monitoring.

**Closure:** Profile-specific manifest, actual qualification evidence and, for external launch, a reviewable deployment/release decision.

## 4. Decisions before A, with no additional B dependency

### D14 — Invoice envelope, payment semantics and minimal UX

Define a bounded canonical envelope carrying the same B destination and explicit chain/contract identity, with optional requested amount and advisory expiry. Select required fields and parsing rules in the A specification; do not add encrypted on-chain discovery or an invoice signature scheme without a demonstrated requirement and separate analysis.

Define partial, excess, late, duplicate and repeated payments; whether an amount is a request or a strict wallet instruction; and how the sender confirms the exact amount/destination. An old sender may pay a validated ordinary B destination through an explicit compatible flow, but dropping invoice constraints silently is not interoperability.

Use a trusted delivery channel or user verification for the recipient association. The output commitment alone does not authenticate who sent an invoice.

No automatic refund follows an excess/duplicate/late payment. A refund is a separate user-confirmed payment to a separately verified destination; input addresses do not authenticate a refund recipient. Do not add a refund engine or new authenticated identity scheme to satisfy this boundary.

**Closure:** P4 envelope vectors and sender/recipient E2E, bounded parsing and no new consensus/relay semantics.

### D15 — Invoice lifecycle and privacy behavior

Specify durable issuance and retry identity, payment detection, reorg transitions and retention of keys after payment/expiry. Avoid treating an invoice as cryptographically unusable after a wallet label changes.

Commit canonical invoice bytes, immutable terms and retry mapping before outward publication. Same retry identity/terms return the same persisted invoice; changed terms conflict. Cancellation, lost acknowledgement or uncertain publication never make a potentially disclosed destination fresh again. After stale restoration, use a small explicit local retry scope and report missing journal guarantees; no distributed idempotency service is required.

Define fresh-change behavior and coin selection that preserves useful key labels without building an anonymity engine. Explain links created by co-spending, old-to-new transfers, public invoices, service queries, timing and amount correlation. No retroactive anonymity or confidential-amount claim.

**Closure:** P4 state transitions and limited privacy claim reviewed; recovery never deletes a key merely because an invoice is marked paid, expired or archived.

### D16 — Compatibility release proof

Use the actually released B binaries/configuration as the comparison baseline. Demonstrate that A-created transactions use the same output/witness semantics, are admitted under the same policy, relay, mine, validate and remain correctly indexed by those B components.

The default first-A user journey is opening/updating the same wallet, preserving the same account/funds, and enabling optional invoices after new-key backup coverage is ready. It must not require a token swap, sweep, bridge, new genesis, replacement account or unconditional full rescan/reindex.

Only an actual schema change triggers a safe local migration. Original backups/data remain recoverable; unsupported software downgrade is rejected clearly rather than corrupting data. No automatic node/miner rollout is added to a wallet-only feature.

**Closure:** The matrix in [Qualification plan](QUALIFICATION_PLAN.md), measured upgrade behavior and the same-chain release rehearsal. Failure of compatibility sends the feature back to design; it does not silently broaden first A to a consensus upgrade.

### D17 — PoW security and confirmation policy

**Problem:** Qaspa reuses kHeavyHash. A small share of the existing Kaspa ASIC fleet can exceed the whole early Qaspa hashrate and reorganize its history or double-spend. Post-quantum spending authorization does not protect against that. OPEN_DECISIONS §17 treats this only as a fair-launch question, and no package sets a confirmation depth.

**Owner decision needed:** accept the risk with a published confirmation policy (the default under §17 option A), or approve work on a mitigation such as a different PoW, merge-mining or checkpointing. Each mitigation changes consensus and needs its own scope.

**Responsible:** Product owner with N lane. **Timing:** Before final G0.

**Closure:** a published confirmation depth (or time) for wallets, explorer and exchanges, derived from a stated attacker-hashrate assumption; the explorer and wallet show confirmation state against it (P3-01, P1-05); the G9 publication of PoW concentration risk includes the assumption and its consequence. R19.

### D18 — PQ throughput, bandwidth and reward consolidation budget

**Problem:** one ML-DSA-44 input costs about 3.7 KB, roughly 55 times a Schnorr input. Measured on pinned master, before the selected baseline is applied:

- standard transaction transient mass is `size × 4` against a 100,000 limit, so a standard transaction is at most about 25 KB, which fits about 6 PQ inputs with change;
- `max_block_mass` is already raised to 2,000,000, so a block carries about 500 KB of transactions, roughly 125–130 one-input payments;
- at the inherited 10 BPS, full blocks are about 5 MB/s, about 430 GB/day before pruning.

Miners receive many small reward outputs in a BlockDAG, and each costs about 3.7 KB to spend. With about 6 inputs per transaction and no supported multi-step flow (P1-05), a miner cannot consolidate many rewards in one send.

**Owner decision needed:** target sustained throughput and the node hardware/bandwidth profile it implies; whether the 10 BPS block rate stays (D07).

**Responsible:** C lane formulas, N lane measurements, product owner for the target. **Timing:** Target before the E0 candidate; values at final G0.

**Closure:** recomputed on the selected baseline (PR #18 may change mass rules); a published capacity figure; a supported consolidation path for reward outputs (an explicitly included multi-step flow under the P1-05 rules, or a larger reward granularity decided in D07); the orphan/unconfirmed-chain admission order checked so a 3.7 KB witness is not rejected by a generic size bound before its class is known (OPEN_DECISIONS §14). R05, R20.

### D19 — PQ suite versioning and future migration path

**Problem:** G0 and OPEN_DECISIONS §19 item 7 require an upgrade/activation rule, but Phase 0 §8.3 excludes an activation framework and unknown script versions are rejected at consensus. A later move to ML-DSA-65 or a response to a break of ML-DSA-44 or the commitment hash would then be an unplanned hard fork. Reused payout addresses expose public keys and cannot migrate ahead of a break.

**Decision:** do not build an activation framework in B. Do reserve the next suite/version identifiers in P0-07, write the migration procedure (new output version activated by a future consensus upgrade, user funds moved by ordinary spends) in the protocol specification, and state the reused-address exposure in the claim boundaries.

**Responsible:** C lane. **Timing:** E0 candidate (identifier reservation); final G0 (written procedure).

**Closure:** reserved identifiers in the corpus; a short migration section in `PQ_PAYMENT_V1.md`; claim text reviewed.

## 5. Items explicitly outside this freeze

- Confidential amounts, sender anonymity, hidden transaction graph or network anonymity.
- ML-KEM discovery and reusable public payment codes for first A.
- A different PoW algorithm or miner-access restrictions.
- Generic protocol negotiation/plugin frameworks, a second wallet authority or a new event bus.
- Mandatory pool, faucet, Flutter or all-platform rollout for the first CLI B release.
- A release date, throughput promise or security certification inferred from LOC or a document score.

## 6. Review and update discipline

Before implementing a work package, check its relevant D-items and the selected source baseline. Update the canonical contract and corpus together when a pre-release field changes. Record consumers affected and rerun their relevant checks.

After B is released, its accepted validation/serialization contract and monetary history are immutable compatibility inputs for first A. Keep accepted bytes separate from optional wallet metadata and presentation. Any proposed future consensus change requires a separately described activation/migration design; do not mutate the meaning of existing B outputs.

Use the phase documents for code steps and the qualification plan for evidence. This register should remain a list of exact closure obligations, not a substitute for implementation or an accumulating collection of vague research notes.
