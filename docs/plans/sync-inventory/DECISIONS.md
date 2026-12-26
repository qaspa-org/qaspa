# Decisions for implementing and launching Qaspa

This is a crosswalk from the synchronization packages DEC-01…10 to the accepted product plan, not
a second set of product decisions. [OPEN_DECISIONS](../../product/OPEN_DECISIONS.md)
and [Decision register §1](../../product/DECISION_REGISTER.md#1-decisions-already-accepted)
record the owner's acceptance of the direction on 5 December 2026. Do not ask them
again about unchanged choices. Acceptance of the direction does not mean frozen
protocol bytes, independent cryptographic approval, runtime PASS or permission to launch.

Source refs and audit boundaries are in [VALIDATION](./VALIDATION.md) and the canonical TSV;
sync actions are in [IMPLEMENTATION](./IMPLEMENTATION.md) and
[implementation-map.tsv](./implementation-map.tsv). Product scope and closure are
in the [product execution map](../../product/README.md), [D01–D19](../../product/DECISION_REGISTER.md)
and [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md). The D numbers of the product register
and the DEC numbers of this file are different namespaces.

## 1. Accepted direction and remaining decisions

**Accepted:** transparent PQ Stage B first; invoice-only Stage A later on the same
chain. B includes a fresh independent genesis/no premine, an explicit 32-byte Chain ID,
strict-PQ monetary eligibility, a common compact payment/change/reward contract,
conditional ML-DSA-44, chain-bound signing with a fixed nonempty context and hedged signer,
the compact Bech32m direction, working wallet/recovery, solo Stratum/ASIC and services.
The first A uses unchanged released B consensus and normal relay rules.

**Full B requires G0–G5 and G7–G9**, including a real ASIC reward/maturity/spend
and node → indexer → DB → API/socket → browser. The first CLI/software money slice is
an intermediate integration checkpoint, not a reduced full B. G6 belongs to A;
it is outside B scope, not "skipped with PASS". Pool/faucet/Flutter and additional signer
platforms do not become mandatory for the first CLI B merely because source exists.
See [MVP acceptance](../../product/MVP_ACCEPTANCE.md) and
[B-to-A compatibility](../../product/UPGRADE_COMPATIBILITY.md).

**Owner clarification for the first B:** wallet RBF/fee-bump replacement and on-chain
abandon are excluded. Safe retry of the same saved operation and its signed
bytes is mandatory; do not remove the existing node RBF admission. A clarification of client
boundaries has been prepared in [PR #28, 70eda007](https://github.com/qaspa-org/qaspa/pull/28)
([exact document](https://github.com/qaspa-org/qaspa/blob/70eda007e093b63418a0c9293527e5e73ea203ed/docs/product/details/WALLET_RECOVERY.md#52-scoped-handles-without-eternal-retry-logs)),
Draft at the time of linking: this is a document handoff, not a merged implementation or PASS.

| What remains to be closed | Who and how |
|---|---|
| Exact identity construction, digest/output/address/witness bytes, opcode allocation, signing API/context/modes, dependency/RNG profile, storage/client contracts | Engineers and specialist reviewers under P0; one planned normative artifact docs/protocol/PQ_PAYMENT_V1.md and a planned corpus testing/fixtures/pq_payment_v1.json with schema/README. These files still have to be created; this crosswalk does not replace them. |
| Measurable resource/fee limits and supported target qualification | Implementation owners: define the candidate method/envelope, implement and measure; close final values before the G0 release PASS. |
| D07 supply/emission/BPS/maturity/launch difficulty; D17 hashrate assumptions, confirmation guidance and acceptable launch risk; D18 workload/hardware/bandwidth target | Product owner with specific prepared options and evidence. Inherited Kaspa constants are not a launch choice. |
| Material deviation from the accepted direction | Owner after a researched tradeoff: for example another suite/security claim, incompatible address UX, a changed PoW/trust model or A with a consensus upgrade. |
| Merge, activation, release and external deployment | Separate repository/product gates. Product direction does not automatically grant permission for these actions. |

**Start of implementation, contract freeze and acceptance are different things.** Independent maintenance,
source mapping, fixture/benchmark harness and prototypes continue. A byte-dependent
production slice receives a settled contract revision; measurements that require its code
are closed after implementation. Do not require a future E2E PASS before that E2E is written.
Do not retroactively change canonical historical PORT/ADAPT/REJECT/DEFER/KEEP_QASPA:
a new product contract has an explicit scope of application and a separate implementation.

## 2. Crosswalk DEC → product D

| Sync ID | Product closure | Consumer packages |
|---|---|---|
| DEC-01 | D01/D02/D07 | WP-03.IDENTITY; identity adapters WP-10/12 |
| DEC-02 | D03/D05/D06/D18/D19 | WP-02, WP-06.PQ_SPEND, WP-08, WP-10.B |
| DEC-03 | D03–D06/D08–D10/D18/D19 | WP-06.PQ_SPEND, WP-07/08, WP-10.B, WP-11.C, WP-13 |
| DEC-04 | D01; affected D04/D06/D19 | WP-06.TXV1_VM, WP-08, WP-09, WP-04, WP-10.E/F/G |
| DEC-05 | D04/D08–D10/D14–D16 | WP-10.B/C, shared B foundation and later product P4 |
| DEC-06 | D04/D07/D11–D13/D18 | WP-11; selected additional consumers WP-12 |
| DEC-07 | D13/D17 | WP-03/05/11/13/14 |
| DEC-08 | D02/D10–D12 | WP-10 RPC and WP-12 services |
| DEC-09 | D13/D16/D18 | WP-13 and product qualification |
| DEC-10 | D01/D13/D16/D19 | WP-00/14 and release ownership |

This is a dependency map, not an additional product backlog. Sync packages and product
P0–P4 count shared work once. P0-01 consumes the migration/opcode map relevant
to the contract; completion of all unrelated upstream SHAs is not required for B.

## 3. Decision cards

### DEC-01 — Network identity

**Direction accepted:** immutable 32-byte Chain ID + genesis fingerprint,
fresh independent reproducible genesis without premine.
[D02](../../product/DECISION_REGISTER.md#d02--chain-identity-genesis-and-address-network-binding),
[P0-03](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-03--freeze-chain-id-construction-and-genesisnetwork-binding).

- **Actions:** WP-03 describes the non-circular construction, distinct qualification/production instances, trusted expected configuration and enum/Serde/Borsh/protobuf/address/port/DNS/P2P/RPC/wallet/DB consumers. Enum versus overlay is an internal implementation of the accepted identity, not an alternative to Chain ID.
- **Input:** selected source base and P0-02 claim/profile; mapping and disposable vectors can be done now. Before byte-dependent signing a defined identity contract is needed; real public genesis values may follow later from the same construction and D07 parameters.
- **Acceptance:** the same identity in all consumers; wrong-chain/genesis and ambiguous mapping are rejected; endpoint-advertised identity does not become trusted automatically. A matching RPC identity does not prove the truth of its UTXO/history. Do not copy TN10/TN12 seeders/genesis/activation defaults.

### DEC-02 — ML-DSA suite and budget

**Conditional ML-DSA-44 is accepted**, with a reviewed security profile, a suitable signing API,
dependency lifecycle and qualified randomness. 65 is an alternative to be studied if
a mismatch with the goal is found, not a preferred default and not a mandatory second suite.
[OPEN §3](../../product/OPEN_DECISIONS.md#3-ml-dsa-parameter-set),
[D05](../../product/DECISION_REGISTER.md#d05--signing-suite-randomness-and-dependency-lifecycle).

- **Actions:** pin the exact lock/API/features/toolchain; implement context-aware fallible hedged signing and deterministic verification; check key import/pair consistency, secret copies/zeroization and error paths. An RNG/context failure does not switch signing to a deterministic, empty-context or classical fallback.
- **Input:** accepted direction and D18 target envelope; API research, the public test corpus and benchmark harness are available now. Close the exact suite/message/context/target contract before the encoding freeze; measurements and independent review before release qualification.
- **Acceptance:** compatible vectors and real sign/verify/restore on every declared target; real witness bytes, per-input and full-transaction resource costs, latency/memory/propagation. 44→65 or lowering the security claim is a specific material decision, not a choice made after a convenient benchmark.

**Boundary of the 65 alternative:** the baseline check_mldsa_signature in crypto/txscript/src/lib.rs
hard-codes Level2, signature 2,420 and public key 1,312 bytes. For Level3 in
crypto/mldsa/src/params.rs the sizes are 3,309/1,952; signature+sighash = 3,310 exceeds
the 2,500-byte VM/ScriptBuilder element limit, and the reveal of the full signature+key contains
at least 5,261 raw bytes before framing. The whole-scriptSig relay cap is separately equal to 2,500.
This is the justification for additional node/wallet work if 65 is chosen, not a requirement
to include it in B. The historical 3,739-byte witness and 4,000-byte policy for 44 are also
candidates that must be recalculated against the final contract.

### DEC-03 — Compact reward and ordinary PQ spend

**One compact enforceably-PQ contract is accepted** for B payment/change/reward
and the first A. A generic ScriptHash without a restriction on the actual authorization
semantics does not prove this.
[P0-04](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-04--define-strict-pq-eligibility-for-every-monetary-path),
[shared contract](../../product/UPGRADE_COMPATIBILITY.md#4-the-shared-b-output-and-spend-contract).

- **Actions:** WP-06.PQ_SPEND together with P0 defines a collision-free distinct Qaspa verifier/template, canonical commitment/address/witness, chain-bound preimage/context and supported modes. Check the full opcode/version map, including 0xa7 and 0xc0/0xc4; this plan does not assign numbers. The compact standard Bech32m direction does not mean that the inherited codec is already compatible; digest/length/network mapping are closed together.
- **Consensus:** for a fresh public B, allow only the frozen monetary semantics at creation, populated-input spend, reward payload/construction and full block boundaries. Unknown spendable versions and legacy direct-ML-DSA/classical/generic paths do not bypass the strict-PQ policy. Historical 4e8f3135 and serialized/source compatibility are preserved in explicitly supported legacy/development profiles; this is not a requirement to include their money paths in B.
- **Consumer actions:** class-aware admission and separate element/scriptSig/transaction/block bounds; actual core compute/transient/storage mass and wallet estimates; coinbase limits and all DAG reward branches. WP-10.B provides covered independent-key inventory, durable allocation/pending signed bytes and recovery per [P0-11](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-11--define-the-minimal-keybackup-contract-needed-in-b).
- **Input/acceptance:** a P0 settled semantic/byte contract before the dependent production slice; candidate fixtures and harness may be written earlier. A real reward → maturity → CLI payment/spend → peers → clean restore → spend passes normal policy; independently checked bytes/amounts/mass and defensive rejection cases match across node/wallet/services. The shared B format/relay/recovery cannot be deferred to A.

### DEC-04 — Toccata and the related upgrade

**A separate sync/baseline choice; B→A does not approve Toccata adoption or activation.**
[D01](../../product/DECISION_REGISTER.md#d01--selected-source-baseline-and-integration-order)
requires a selected coherent base, not a mandatory replay of all upstream changes.

- **Actions:** independent correctness/maintenance fixes now; for a selected upgrade, agree on tx/header/script versions, hashing/sighash, mass/gas/lanes, schema/SMT/SeqCommit, P2P/IBD and client codecs. WP-06/08/09/04/10 are joint consumers of one contract; optional ZK has a separate justified scope.
- **Input:** relevant audited patches, the selected base, an explicitly assigned upgrade milestone and contract. Generic maintenance does not wait for DEC-04. Related slices may be developed in parallel; co-requisites for activation do not form a ban on starting code.
- **Acceptance:** pre/at/post-boundary and retained-profile vectors, recovery/rebuild, mixed peers, state/root/readback and consistency of admission/block rules. Do not copy someone else's DAA threshold; a monolithic merge does not become a finished PORT.
- **Boundary:** full sync DEFER slices stay in the backlog. After public B, incompatible protocol changes are a separate reviewed upgrade; the first A must work on unchanged released B and cannot require this activation.

### DEC-05 — Stealth and PQ promises

**B is transparent; the first A is private one-time key-hash invoices later.**
The old ML-KEM discovery and the current classical stealth are not the accepted
implementation of the first A.
[OPEN §18](../../product/OPEN_DECISIONS.md#18-stage-a-receiver-discovery-ml-kem-vs-invoice-only-key-hash),
[D14–D16](../../product/DECISION_REGISTER.md#4-decisions-before-a-with-no-additional-b-dependency).

- **Actions:** keep the source/history, master/delegation formats and recoverability of supported legacy profiles; do not activate their incompatible money paths in B. Implement the shared B key inventory/backup contract now. Product P4 adds durable invoice reservation, private delivery, advisory expiry, reuse/late-payment/reorg and metadata recovery to the same ordinary keys.
- **Input:** A-consuming contract - exact released B artifacts, shared format and covered-key primitive. Invoice UX/spec research can be done earlier; real released-B compatibility qualification is carried out after the B release.
- **Acceptance:** A payments/spends are accepted by unchanged B node/miner/service binaries under normal policy; B UTXOs and the backups containing their keys are preserved. There is no mandatory sweep, new asset/genesis/account, consensus/relay change or routine full reindex. The receiver privacy review reflects transparent amounts/graph/co-spending and the absence of retroactive anonymity.

### DEC-06 — Mining and additional consumers

**Solo-first accepted; full B includes the Stratum/ASIC reward lifecycle.**
Pool later, after qualification of its accounting and the selected payout contract.
[OPEN §6](../../product/OPEN_DECISIONS.md#6-pool-payouts-and-initial-mining-mode),
[G5](../../product/MVP_ACCEPTANCE.md#g5--pq-coinbase-and-mining-reward-lifecycle).

- **Actions:** WP-11 hardening and common compact payout; check all reward-producing DAG branches, authoritative acceptance/maturity and fee accounting. WP-10.B/13 provide a real CLI reward spend. Record the ASIC/firmware/bridge/profile; add pool/faucet/Flutter only with their own real signer/accounting/recovery gates.
- **Input:** identity/output/signing and candidate resource contracts; early software funding/harness are available before hardware qualification. D07 economics and D18 workload must be closed at their stage.
- **Acceptance:** a named real ASIC finds an accepted block, the reward matures, is discovered and is spent under the approved PQ contract. A software miner or one accepted synthetic block does not close G5; the absence of an ASIC does not stop independent implementation. A pool does not inherit a classical signer or a generic Kaspa adapter as PQ payout.

### DEC-07 — PoW and launch risk

**The kHeavyHash/open participation and fair-launch direction is accepted.**
[D17](../../product/DECISION_REGISTER.md#d17--pow-security-and-confirmation-policy)
leaves specific risk assumptions and operating policy to the owner/N lane.

- **Actions:** preserve PoW/ASIC compatibility during sync; gather quantitative hashrate/concentration assumptions and uncertainty, confirmation guidance and limits for accepting payments. Explain that PQ authorization does not protect against reorganizations.
- **Input:** model/scenario preparation now; public-launch policy before the final freeze/release. A different PoW, merge-mining, checkpointing or permissioned mining is a separate material decision.
- **Acceptance:** the published policy is consistent with real wallet/explorer pending/accepted/reversed states; it does not promise a finite number of confirmations as protection under a sustained dominant hashrate. D17 is not a prerequisite for ordinary DB/wallet/CI fixes.

### DEC-08 — Explorer and restored services

**Node → indexer → DB → API/socket → browser is part of full B (G8).**
Additional analytics does not become a consensus prerequisite.
[D11/D12](../../product/DECISION_REGISTER.md#d11--rpc-sdk-and-service-contracts),
[G8](../../product/MVP_ACCEPTANCE.md#g8--explorer-and-service-consistency).

- **Actions:** WP-12 preserves provenance/licensing and makes actual identity/codec/amount/accepted-state adapters; integer atomic amounts, bounded queries, backfill/live cutover, durable cursor/effects, restart/replay/reorg and coverage/readiness. Private invoice labels are not added to the mandatory public chain schema.
- **Input:** source intake PR20 remains separate and PAUSED until explicitly resumed; verified slices from it may be considered under the existing intake rules without a blanket branch merge. Parsers/fixtures and infrastructure proceed in parallel; live qualification consumes real WP-13 monetary/network evidence.
- **Acceptance:** node/DB/API/socket/browser agree on one declared checkpoint; unavailable/lag/incomplete history are shown honestly; restart/replay does not create duplicate credits. A mock HTTP, a no-op seed/readiness echo or a screenshot does not close G8. Services not included in this gate/profile remain in the further backlog.

### DEC-09 — Network qualification

**Execute product qualification on the declared local/demo/public profiles.**
[D13](../../product/DECISION_REGISTER.md#d13--release-profiles-hardware-and-public-launch-decision),
[Qualification plan](../../product/QUALIFICATION_PLAN.md).

- **Actions:** WP-13 uses concrete test identities, normal policy and real processes for payments/rewards/recovery, multi-node propagation, fresh/resumed IBD, restart/reorg and the selected resource workload. For the included SMT, compare state/root/readback; a single DAA/pruning-point mark is not enough.
- **Input:** independent harness now; each executable slice gets its own producer artifacts/contract/fixtures. Do not require the whole network E2E to be complete for early funding or for writing consumers.
- **Acceptance:** exact SHA/tree/config/target, commands/scenarios, actual counts/observations and PASS/FAIL/NOT-RUN. A missing daemon/peer/fixture/DB/ASIC causes a failure or an explicit unclosed gate. Root CI with ignored/skipped tests is not declared a money E2E. A disposable/resettable test profile is not carried over into a public-history claim; duration in itself is not a gate.

### DEC-10 — Review, merge and release

**The accepted direction does not replace independent review or owner/repository gates.**
[Phase 0 closure](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-15--close-the-release-freeze-with-measured-evidence)
and the [public-funds boundary](../../product/UPGRADE_COMPATIBILITY.md#91-the-public-funds-boundary).

- **Actions:** WP-14 collects the exact source/base/test-merge tree, required checks, meaningful runtime evidence, independent review disposition, normative/corpus revision, final parameters/genesis, reproducible artifacts/checksums and recovery/runbook. One primary integration PR of the campaign, logical commits and the existing separate intake lanes; do not create a PR for every file/package.
- **Input:** code/source review may proceed before final measurements; a technical gate is closed by a specific artifact. Take into account authorization already given; do not invent approval, do not remove branch protection and do not substitute an agent source review marker for GitHub APPROVED.
- **Acceptance:** all applicable B G0–G5/G7–G9 are met; A separately closes G6 and affected shared gates on preserved released B. The owner receives a reviewable merge/release/deployment result. Permission to merge documentation does not automatically permit launch or activation.
- **After public B:** genesis/Chain ID/history/valid UTXOs are preserved; a software rollback is not a network reset. A necessary incompatible protocol repair has separate activation/funds effects. Preserve real B binaries/config/state evidence for A; a B rebuilt with A patches does not prove unchanged-binary compatibility.

## 4. How to record closure

In the existing tracked decision record/normative artifact, record the applicable
D/DEC/P/WP IDs, accepted direction, the exact selected behaviour, source/tree,
contract/corpus revision, profile/targets, rejected alternatives, rationale,
review disposition, measured and still provisional values, consumer/owner and gate.
The states Accepted direction → Defined → Implemented → Qualified differ;
qualification does not carry over to changed inputs without an impact review.

When the baseline or contract changes, apply the
[Phase 0 change-impact rules](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#8-contract-change-and-requalification-rules):
reopen the affected definitions/evidence, continue independent packages.
Routine implementation choices are decided by engineers; the owner receives only
a researched material tradeoff or the named D07/D17/D18 launch inputs.
