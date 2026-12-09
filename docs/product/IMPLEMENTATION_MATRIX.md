# Qaspa MVP — Implementation and Evidence Matrix

**Source inventory baseline:** 5 December 2026. The feature rows below are a historical source/implementation inventory, not a live CI dashboard. For exact current PR heads and checks, use [STATUS.md](STATUS.md); for release gates, use [LAUNCH_READINESS_CHECKLIST.md](LAUNCH_READINESS_CHECKLIST.md).  
**Parent:** [QASPA_MVP.md](QASPA_MVP.md)

This matrix distinguishes default-branch implementation, draft proposals and unverified runtime behavior. The accepted sequence is Stage B (transparent PQ Genesis v1), then Stage A (optional invoice receiver unlinkability). Release scope does not change implementation status: deferred A work is not complete, and the shared compact PQ foundation remains required for B. Recheck live PR heads/checks before using this snapshot as a current CI report.

**Evidence baseline:** default branch `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`, PR #19 `3696ea1683149d370ec1a84a90e84235a77f0592`, PR #18 `5d69f4dda4e50a9b5aa02dc6814118d1461a4a5a`, PR #20 `30b16d0f6f046d64e62fb3314b1798cad66faa85`. These refs are distinct. The expanded [execution map](README.md), [decision register](DECISION_REGISTER.md) and [qualification plan](QUALIFICATION_PLAN.md) assign remaining work; they do not supply runtime results. P1 in the scope column is product priority, not implementation Phase 1.

**Contract-detail refresh:** PR #18 subsequently moved to `637ac1dc971b67a5d8cc6205c9a091fc3aa175f2`; the inspected delta changes inventory workflow/docs/scripts/tests and no runtime protocol files. The runtime master and inspected PR #19/#20 heads above remain unchanged. The new [protocol](details/PROTOCOL_BOUNDARIES.md), [wallet](details/WALLET_RECOVERY.md) and [accounting](details/CHAIN_ACCOUNTING.md) source maps deepen the obligations below without changing their implementation status.

| Requirement | Release scope | Current source evidence | Status | What remains to qualify |
|---|---|---|---|---|
| Rust BlockDAG/PoW foundation | B; preserve/requalify in A | Rusty Kaspa core, GHOSTDAG, P2P, storage and RPC in repository root | Implemented | Independent Qaspa network/genesis configuration |
| ML-DSA primitives | B; preserve/requalify in A | `crypto/mldsa` key/sign/verify support | Implemented | Freeze production suite, approved RNG profile, context and key lifecycle |
| Direct ML-DSA script/address path | Existing legacy path; classify/disable or explicitly qualify for B | `crypto/addresses`, `crypto/txscript`, direct ML-DSA P2PK tests | Partial | Prevent bypass of the final chain/context-bound PQ contract; a second legacy payment format is not required for B |
| ML-DSA master/delegation | Existing legacy path; classify/disable or explicitly qualify for B | Wallet master accounts, delegation and airgap workflows | Partial | Does not equal ordinary PQ UTXO signing; exclude classical delegation from PQ spending claims and prevent bypass of the final contract |
| Stage A one-time PQ invoice | A | PR #19 Draft; proposal and legacy VM PoC | Draft proposal | Reuse qualified B output/signing/relay; add invoice issue/discovery/reuse lifecycle, encrypted journal, independent privacy review and B-to-A upgrade evidence |
| PQ key-hash output | B; preserve/requalify in A | PR #19 proposal; test-only 37-byte script PoC currently classified NonStandard | Draft proposal | Shared B payment/reward class, canonical serialization, address round-trip and production validation; do not defer with invoice UX |
| Shared destination codec and language interoperability | B; exact format reused by A | Existing [codec](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/bech32.rs) and [prefix/version handling](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/lib.rs); final Bech32m/digest layout is unresolved | Partial | Joint commitment/security/length/network decision and cross-language vectors in [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md); changing an HRP alone is insufficient |
| Supported monetary scripts and versions | Shared B consensus policy; unchanged by first A | Existing [VM](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/txscript/src/lib.rs) and [transaction isolation validation](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs) require the final B eligibility policy | Missing | Consensus-supported template/version table, legacy-path disposition and prevention of unsupported authorization bypass across creation, spend and rewards; [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md), D04 |
| PQ mempool policy | B; preserve/requalify in A | Current standard whole signature-script cap 2,500 bytes; proposed compact PQ witness ~3,739 bytes | Missing | Class-aware policy and exact positive/negative boundary tests; no global weakening |
| PQ fee/mass/dust | B; preserve/requalify in A | Existing generic wallet estimates assume classical signature/input sizes; PR #19 includes mass regression only | Partial | Actual PQ script-class-aware wallet and node calculations, sigop CPU benchmark |
| PQ wallet send/receive | B; preserve/requalify in A | Existing wallet and ML-DSA master features; normal signer path is not the final chain-bound PQ payment signer | Missing | Create, send, change, receive, rescan, send-all, durable encrypted keys, backup/restore and error handling |
| Durable shared key storage and schema evolution | B foundation reused by A | Existing [wallet storage](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/mod.rs) and [local backend](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/mod.rs); final durability/migration evidence absent | Partial | Minimal stable key/chain/suite records, atomic interrupted-write recovery, encryption and supported downgrade contract; [Phase 1](phases/PHASE_1_PQ_WALLET.md), D08 |
| Shared random-key backup inventory and stale restore | B receive/change/reward foundation; A reuses it for invoice issuance | Existing wallet backup foundations and PR #19 random-key proposal; common covered-batch issuance and stale-snapshot guarantees are planned | Missing | Phase 1 owns backup-covered batches, exhaustion/failure handling and scan/retention without uncertain-key recycling; Phase 4 adds invoice/late-payment cases using the same mechanism. See [Phase 1](phases/PHASE_1_PQ_WALLET.md), [Phase 4](phases/PHASE_4_PRIVATE_RECEIVE.md), D09 |
| Independent chain identity | B; preserve/requalify in A | Existing Kaspa NetworkId/genesis/seed inheritance documented in current audit | Missing | Explicit immutable Qaspa identity, genesis hash, replay domain and cross-service validation |
| PQ coinbase/reward spend | B; existing rewards remain spendable in A | [Coinbase construction](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/coinbase.rs) includes eligible merge-set blue and aggregated red reward paths | Missing | Shared compact PQ contract at every relevant reward path, supply/fees, maturity, reorg and actual spends; [Phase 2](phases/PHASE_2_MINING_NETWORK.md), D07 |
| kHeavyHash/Stratum | B; preserve/requalify in A | Existing bridge and supported miner-family code | Partial | Qaspa network/payout adapter and named physical ASIC accepted-block proof |
| Explorer/API/indexer/socket | B; preserve/requalify in A | Sources restored in PR #17; API/service work proposed in PR #20 | Partial | Exact-HEAD CI and live node/indexer/DB/API/socket/browser agreement through restart/reorg |
| History coverage and recovery data availability | B; retain declared coverage in A | [Indexer startup](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/main.py) falls back to a current virtual parent without a saved cursor; wallet/node recovery sources need qualification | Partial | Explicit genesis/checkpoint coverage, archive/pruning support, rescan/backfill, incomplete-history reporting and restart/reorg; [Phases 2](phases/PHASE_2_MINING_NETWORK.md) and [3](phases/PHASE_3_SERVICES_RELEASE.md), D10–D12 |
| Exact values and accepted-state contract | Shared B service contract reused by A | Existing [multi-language service stack](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/README.md); no complete B value/state qualification supplied; Phase 3 documents known defects (inputs marked spent before acceptance, cursor committed separately, script type in the `scriptPublicKey` DTO field) | Partial | Atomic-amount integer round trips, canonical addresses, authoritative acceptance/reversal and cursor/event recovery across SQL/API/socket/browser; [Phase 3](phases/PHASE_3_SERVICES_RELEASE.md), D11–D12 |
| Pool | P1; not required for B | Source restored under `services/pool`; generic Kaspa network IDs/address prefixes and classical signer noted in PR #20 audit | Partial | Immutable chain check, PQ payouts, idempotent accounting and live mining/payment E2E; invoice batches depend on A |
| Faucet | Only if used; not required for B | Source restored under `services/faucet`; placeholder derivation/classical signer noted in service README/audit | Unverified | Do not use as PQ funding path until key derivation and signer are real and reviewed |
| Flutter wallet | P1; not required for B | Existing UI source; native/web bridges historically contain unimplemented methods | Partial | Real Rust bridge, PQ wallet flows and one-platform acceptance |
| Release/fair launch | B; preserve/requalify in A | Local testnet scripts and service deployment source | Missing | Reproducible artifacts, fresh genesis, supply audit, ASIC rehearsal, runbook and monitoring |
| First A over released B binaries | Shared contract in B; full upgrade proof before A | [Compatibility contract](UPGRADE_COMPATIBILITY.md) is planned; released-B fixture and a qualified A implementation are not supplied | Missing | Preserve existing funds/keys and declared history coverage; unchanged B nodes accept/relay/mine A transactions; compatible backup/migration with no mandatory sweep/reindex. Changed consensus/relay features are separate future scope |

## Additional critical behavior within the existing packages

These rows refine wallet/service requirements; they are not implemented features or extra packages. See [risks](RISK_REGISTER.md) and [team handoffs](TEAM_EXECUTION.md).

| Behavior | Current evidence boundary | Status | Required closure |
|---|---|---|---|
| Transaction identity/witness and contextual validation | Pinned source inspection in [Phase 0](phases/PHASE_0_PROTOCOL_FREEZE.md); final B qualification absent | Unverified | UC-13, authoritative prevouts/context and cached/fresh agreement; B03/B04/B11 |
| Pending-send persistence and ambiguous retry | Wallet transaction/storage integration points in [Phase 1](phases/PHASE_1_PQ_WALLET.md); only an in-memory one-shot flag exists, with no durable pre-broadcast record | Missing | Original signed bytes before broadcast, cancellation ordering, no automatic duplicate payment; B07/B08 |
| Coverage identity and restore limits | Shared covered inventory remains planned | Missing | Exact verified key set, one allocator, acknowledgement loss, keys-versus-journal coverage; B08/A02–A04 |
| Index checkpoint, derived views and endpoint continuity | Pinned processor/commit/readiness observations in [Phase 3](phases/PHASE_3_SERVICES_RELEASE.md) | Partial | Backfill/live/cursor consistency, quiet-tail/reference recovery, trusted endpoint and common checkpoint; B12–B14 |
| Durable invoice retry and receipt accounting | First A implementation remains planned | Missing | Same current-scope request returns same bytes; changed terms conflict; uncertain keys retained; receipts/reorg/spends reconciled; A02/A04–A06 |
| Public-chain recovery and release provenance | Release/upgrade runbooks remain planned | Missing | Qualify candidate then publish same artifacts; A uses released B; recovery preserves keys/identity/history; B15/A10 |

### Source gaps made concrete by the contract-detail review

These observations are tied to the pinned source in the linked detail documents. They identify work within existing packages, not additional products or executed failure tests.

| Boundary | Inspected gap or missing proof | Required closure within existing scope |
|---|---|---|
| Resource quantities and real transaction construction | Core mass uses a deterministic size estimate and compute/transient/storage dimensions; wallet/generator helpers still require final-class and script-plurality agreement | P0-10/P1-03/P2-04 freeze the actual meter and consumer rules, measure transport separately, and qualify generated signed shapes under all applicable limits; B05/B06 |
| Accepted spending versus raw ingestion | The current block processor marks observed inputs spent; it clears transaction/input queues before a later UTXO-deletion loop consumes them | P3-02 owns accepted monetary effects derived from durable canonical facts and a coherent effect/cursor unit; B13/B14 and CF-09/10 |
| Contextual reward maturity and public balances | Reward ownership depends on accepted DAG branches; the UTXO entry's processing score is distinct from the raw containing-header score | P2-03/P2-07 produce the independent source/contribution/outpoint ledger; P3 compares matching virtual/history/maturity categories; B09/B11/B13 and CF-12 |
| Service representation and query continuity | Address normalization, script-label/byte representation, SQL aggregates and pagination each need the frozen B contract | P3-01–P3-04 resolve exact fields/ranges, stable page/view semantics and capability-specific readiness; B03/B05/B12–B14 and CF-14 |
| Export and pending-send authority | Current export passes no separate history to the wallet snapshot; `PendingTransaction` has an in-memory one-shot flag and one RPC-error cancellation branch | P1-04–P1-06 keep the minimal authoritative outgoing record in the encrypted snapshot before possible submission, classify ambiguous outcomes and state exact export coverage; B07/B08 and CF-03/04/05 |
| Recovery knowledge and growing retained state | Existing key storage alone does not prove current-journal recovery, newest-copy authority, bounded scans or safe compaction | P1-04–P1-06/P4-02/P4-05 define record authority/lifetime and actual coverage; B07/B08/B12 and CF-01–CF-08/CF-15/CF-17/CF-18 |

The smallest corrections reuse the existing writer, relational transactions, exact parsers, query paths and qualification harness. A full event platform, universal migration engine, trustless RPC proof system or second wallet database is not implied.

## PR responsibility boundaries

| PR | Role | What it does not prove |
|---|---|---|
| [#18](https://github.com/qaspa-org/qaspa/pull/18) | Separate agent's upstream migration ledger and synchronization | Product MVP or PQ payment readiness |
| [#19](https://github.com/qaspa-org/qaspa/pull/19) | Shared compact PQ foundation candidate and later A invoice design/PoC; reconcile inherited Genesis scope | Production consensus, mempool relay, wallet signer/recovery, B-to-A compatibility or full payment E2E |
| [#20](https://github.com/qaspa-org/qaspa/pull/20) | Separate agent's API security, service/readiness and integration harness work | PQ money lifecycle, independent Genesis or PQ mining reward spend |
| [#21](https://github.com/qaspa-org/qaspa/pull/21) | Merged README/vision presentation | A detailed execution plan or release qualification |

## Evidence update protocol

When a workstream changes, update its row with:

- release applicability (B, A or optional P1), without treating deferred work as PASS;
- exact default-branch commit or PR head SHA;
- exact source paths and behavior;
- test/workflow run URL and exact tested SHA;
- PASS/FAIL/queued/skipped distinction;
- known exclusions and next acceptance gate.

Do not change a row to Implemented solely because a PR description says a feature exists. Do not mark E2E PASS from unit, build, VM-only or service-only evidence.
