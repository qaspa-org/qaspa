# Qaspa — Accepted Direction and Remaining Protocol Choices

**Status:** Planning direction accepted by the owner on 5 December 2026; protocol qualification remains open. Current PR state is tracked in [STATUS.md](STATUS.md); release checklists are in [LAUNCH_READINESS_CHECKLIST.md](LAUNCH_READINESS_CHECKLIST.md).

**Parent:** [QASPA_MVP.md](QASPA_MVP.md)

**Execution:** [Phase map](README.md), [critical decision register](DECISION_REGISTER.md), [B-to-A compatibility contract](UPGRADE_COMPATIBILITY.md).

Scores are engineering judgments, not cryptographic proofs. Reliability is the expected robustness if implemented correctly (10 = strongest); confidence is confidence in the recommendation/evidence (10 = strongest); complexity is implementation/maintenance difficulty (10 = hardest). LOC is a rough incremental handwritten production + test/configuration estimate. Overlapping estimates must not be summed.

The tables preserve the original marginal comparisons between alternatives. Use the phase work packages for the current delivery estimates and count shared output/signing/storage/recovery work once. A table's LOC figure is neither the total cost of a release nor an additional amount to add to every phase estimate.

On 5 December 2026, the owner accepted the recommended choices and plan structure, with one sequencing change: **Stage B — transparent PQ payments first; Stage A — optional one-time receiver unlinkability in a later update.** The privacy goal is retained, but it is no longer a Genesis v1 launch requirement.

The recommendations below record the accepted engineering direction, including their existing conditions. Acceptance does not select an unresolved digest, opcode byte, activation parameter or qualified RNG implementation, and does not establish cryptographic safety or release readiness. Complete the remaining protocol work in section 19 without reopening already accepted product choices unless new evidence requires a change. Option letters are local to each table; only section 9 defines the release stages B and A.

## Public Testnet amendment of 26 December 2026

**The first public Testnet targets ML-DSA-87 per input and QuHash from a fresh independent genesis.** This supersedes the first operational Testnet choice of ML-DSA-44 and MuHash below, including its earlier rehearsal order. Follow the [integration plan](execution/TESTNET_87_QUHASH.md). The previous calendar window needs reassessment against this work.

**Implementation scope confirmed on 26 December.** The owner selected [one complete implementation through end-to-end qualification](execution/testnet-87/GOAL.ru.md). Start ready work in parallel. Continue through integration, actual reward spending, wallet recovery, Services, full-depth recovery, sustained load and install verification. The first estimates are review groupings with no additional owner checkpoint between them. Resolve ordinary implementation choices autonomously. This instruction does not authorize a private prefix of the public chain, public deployment, new spending or changes to launch requirements.

- Preserve the closed pilot and `pq-testnet-2` as separate historical profiles. Do not migrate their databases, balances, backups or identities. Qualify the new pair together before opening one public network.
- Keep strict PQ payments, change and rewards, covered keys, solo-first mining, signed native payload, independent archives and the existing release process. No signature groups or live algorithm switch.
- A failed qualification holds launch. No automatic fallback. Mainnet keeps 87 as its default. The monetary commitment, assurance statement, final parameters, date and deployment remain separate decisions.

## Launch decisions of 20 December 2026

**Historical scope.** The [26 December amendment](#public-testnet-amendment-of-26-december-2026) replaces the Testnet signing and state choices in this section. Other decisions remain in force.

This owner update takes precedence over the 13 December alternatives below and the [18 December choice in draft #122](https://github.com/qaspa-org/qaspa/blob/5c29ce96e91d9eab9472a5e1b776c2279368db52/docs/product/OPEN_DECISIONS.md#L31-L47) wherever they differ. The target window for the first Testnet in late December 2026 or early January 2027 is a planning goal. Deployment still requires the [release evidence](LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet) and an explicit go/no-go decision.

| Stage | Agreed direction | Still to establish |
|---|---|---|
| First operational Testnet | Keep MuHash, ML-DSA-44, one signature per input, covered random keys and solo-first mining. Keep the pilot intact. Do not wait for QuHash or signature groups. | Qualify the independent MuHash profile, including the bounded state and snapshot claim. Reuse the [tested parts of #90](STATUS.md#testnet-evidence-from-pr-90) selectively. |
| Mainnet rehearsal | Exercise ML-DSA-87 with one signature per input. Try QuHash on a fresh test genesis once a node implementation is available. | Groups are deferred after MVP and are not a launch prerequisite. Qualify the per-input signing format and assess state recovery separately from payments. A rehearsal can use a disposable environment. |
| Monetary Mainnet | **ML-DSA-87 per input** is the selected default. QuHash is the preferred state candidate subject to qualification. Start with an independent genesis and no Testnet balances. | Final state commitment and assurance claim remain open. There is no automatic MuHash fallback. Changing the root on a chain whose history must survive requires its own transition plan. |

**T32 stays experimental.** Preserve the [node and both benchmark projects](https://github.com/qaspa-org/qaspa/tree/8d7650ecf602eab6934bacfbc80c46a32fe9dba2/experiments) on `research/t32-pr90-2985c982c`. Keep that implementation out of master and both release builds, including disabled options. Do not reintroduce the archived T32 implementation into the integrated MuHash candidate. Keep the original research and test results.

**Signature groups — decision closed for MVP.** The [20 December owner decision in #122](https://github.com/qaspa-org/qaspa/blob/599f9300a203504e8d596cfb6d10815f7289bc50/docs/product/research/AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred) supersedes the group-timing question recorded in #137 and the earlier 18 December genesis proposal. Groups are deferred until after MVP and are required for neither the operational Testnet nor the first monetary Mainnet. Keep one signature per input: ML-DSA-44 for Testnet and ML-DSA-87 as the Mainnet default, subject to existing qualification. No group implementation, activation or future delivery commitment is approved. Historical proposals and estimates remain research; any later adoption requires a separate owner decision. The separate vault proposal stays outside launch scope.

**Future algorithms.** Keep one active payment suite at launch, versioned signing rules and explicit rejection of unknown or reserved authorizations at output creation. Apply [D19](DECISION_REGISTER.md#d19--pq-suite-versioning-and-future-migration-path) to any addition. After network activation, wallets may change the default for new addresses. Existing funds retain their original spend conditions. Preserve old keys, backup recovery and historical verification. Owners can move funds by an ordinary spend while the old authorization remains trustworthy. No mandatory sweep, automatic conversion or generic activation framework.

**Mainnet supply.** The owner-selected working Mainnet baseline and remaining review are recorded in [D07](DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths). Testnet emission remains unchanged.

### Decisions still requiring the owner

**26 December execution clarification.** No additional product choice is required for private implementation. Engineers own exact technical definitions and isolated qualification values under [the decision register](DECISION_REGISTER.md#2-what-closes-a-decision). Use the [owner options](execution/testnet-87/OWNER.ru.md) for operational decisions. A private chain cannot certify an unstarted public history. The [proposed split of evidence](execution/testnet-87/Q6-qualification.md#evidence-for-a-fresh-public-genesis) does not change the checklist without explicit approval.

- **Before public testing** — confirm operators, Qaspa bootstrap endpoints, independent archive locations, deployment target and budget. Approve the final manifest and date for the permitted first software-only Public Testnet. Pending physical-miner evidence does not block that limited milestone and grants no ASIC-support claim or Mainnet exemption.
- **Before monetary genesis** — settle the commitment and its assurance claim, review and freeze the working monetary baseline under D07, rate, startup/slow-start policy and starting difficulty, maturity, fee and reward policy, hardware and throughput targets, confirmation guidance and launch mining participation including pools. Use the [existing decision register](DECISION_REGISTER.md) and [remaining work ledger](REMAINING_WORK_LEDGER.md). Recovery from 24 words is already required before Mainnet.

## Owner directions of 18 December 2026 retained

Two directions from 18 December remain: a Security+ vault is the first planned upgrade after launch, and genesis carries only a minimal, closed, versioned suite list with no general policy language and no script engine. The vault stays outside launch scope. The [launch decisions of 20 December 2026](#launch-decisions-of-20-december-2026) take precedence over everything else proposed on 18 December, including signature groups and the v2 signing format in genesis.

## Owner follow-up: 14 December 2026 — millennium design horizon

The owner sets the long-term objective of a monetary network designed to endure for millennia. Prioritize cryptographic assurance, preservation of ownership including dormant funds, independent historical verification and accessible decentralized validation over peak TPS or minimum signature bytes. Minimize foreseeable compulsory migration, while retaining explicit, owner-respecting evolution and recovery before a security break. This is a design priority, not a guarantee that any primitive is secure for thousands of years. See [the D19/R21 comparative research](research/MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md). The current Testnet selection, isolated T32 qualification, deferred Stage A, and open Mainnet scheme decisions remain unchanged; no new production algorithm, activation, or release gate is approved by this note. The [launch decisions of 20 December 2026](#launch-decisions-of-20-december-2026) take precedence over this note.

## Owner follow-up: 13 December 2026

The owner reaffirmed the Testnet directions below and delegated the MuHash/T32 sequencing choice after reviewing PR #90's separate-profile proposal. The source/research review and its counterarguments are in [Testnet choices and the pre-Mainnet review](research/TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md). This update supersedes older decision-status wording for these choices; historical measurements retain their own scope and dates.

| Topic | Current direction | Reconsideration boundary |
|---|---|---|
| Nearest standalone operational Testnet state | **MuHash**, with PQ payment authorization and an explicit unresolved PQ state/snapshot-assurance claim. Preserve the existing pilot too. T32 does not block this first operational launch. | Continue PR #90's bounded T32 candidate on an isolated chain. Reconsider the public manifest explicitly if it qualifies before the rest of the release; no silent root change or automatic fallback. Public identity/profile/recovery/release qualification still applies. |
| Mainnet state commitment | Conditional preference for a canonical hash-based tree if its exact construction and full-node CPU/RAM/SSD/recovery profile qualify. | Deep review before monetary genesis; queue remains a serious alternative if tree cost is unacceptable. No Mainnet algorithm or whole-L1 PQ proof is settled. |
| Signatures | **ML-DSA-44 for Testnet.** | Seriously reassess 44 versus 65 before Mainnet using fresh cryptanalysis, standards/errata, implementation and complete payment/reward-spend measurements. Retaining 44 is a valid possible outcome; 65 is not preselected. |
| Wallet keys and lifetime | Current random-key batches and measured finite growth for Testnet. **Root/mnemonic recovery before Mainnet approved 13 December.** | [Bounded root plan](execution/PQ_ROOT_WALLET_PLAN.md); preserve old random wallets/backups/originals, complete bounded discovery; archive only if measured need. |
| Mining | **Solo-first for Testnet**; finish the existing narrow reward/miner/recovery path. | Mainnet pool need/design remains open. Compare `services/pool` with reusable Kaspa pool components; neither is a qualified PQ pool today. No new sharechain or pool implementation is selected here. |

Use 10/20/100-year horizons for custody, recovery and safe-transition scenarios, not promises of algorithm lifetime. D19 retains explicit activation/compatibility and owner-controlled migration before an authorization break, with no automatic expiry of dormant funds or generic upgrade framework. This note authorizes neither public deployment nor changing existing chain semantics. Independent useful fixes and T32 qualification in PR #90 continue; making T32 optional for the first operational launch is not cancellation of that work.

**Later 13 December owner clarification:** implement native 24-word PQ root recovery before monetary Mainnet. Not a prerequisite for Testnet or #90. [Bounded wallet plan](execution/PQ_ROOT_WALLET_PLAN.md) supersedes the earlier optional Mainnet root timing; keep current random profiles and their backups/originals, use reviewed complete recovery and explicit continuation, no consensus change. Exact KDF/namespace/format and UX must qualify. Historical RQ-13 and first-A recommendations retain their original scope.

## Research overlays — 7–8 December 2026 (not accepted new decisions)

**8 December RQ-18 (source collection only):** [Mining launch distribution, pool concentration and PoW attack economics](research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md). No recommendation, new D-item, pool design or consensus change is selected.

[Original source-pinned Kaspa ↔ Qaspa comparison, estimates and RQ-01–RQ-12](research/KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md). [Second-pass practical security study](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) adds source-specific NIST SLH/LMS/XMSS limits, the November RISC Zero advisory and December BN254 warning, authenticated snapshot vs full replay, a 32- vs 48-byte commitment trade-off, full transaction costs and RQ-13/RQ-14. All estimates are research, not qualified measurements or approved changes.

**New verified primary-source qualification (7 Dec; NOT approval):** [Bellare–Micciancio's original MuHash theorem, the fixed-header state-opening game, NIST FIPS 204 RBG conditions, RFC 9980's *different* salted second-preimage argument, and Shorless's one-use-key recovery trade-offs](research/PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md). These refine the *existing* RQ-01/RQ-02/RQ-06/RQ-11/RQ-13/RQ-14/RQ-15 only; no new RQ, consensus bytes, wallet KDF or release/PR check is selected.

**New RQ-01 spike evidence without protocol approval:** [three-way hash queue vs Merkle experimental comparison](research/UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md) shows the queue's history-dependent empty-set root; a **6-coin/2-spend example** where a one-cleanup-per-block optimization changes consensus root despite identical UTXOs; and same-fixture Python hash/byte cost comparisons including cached Merkle. SQLite atomicity shows the generic split-write hazard, **not** Qaspa RocksDB failure. Use this evidence in C/N D19/P0-15 before root selection; do not adopt any tested algorithm or block current PRs because of these experimental results.

**Highest-priority open question RQ-01:** inherited `kaspa_muhash::MuHash` remains the Qaspa UTXO-set commitment, including the current Core candidate. Kaspa's 6 December hash-queue design is a **proposal**, not an established replacement. Compare its history-dependent root, rollback/reorg/pruning and bounded streaming opening against canonical sparse Merkle and partitioned hash-only commitments; obtain an independent threat model and measurements before claiming the *whole L1* is PQ-secure. Record the eventual owner-approved decision under D19/P0-15; do **not** silently add an accumulator, alter protocol bytes, or block unrelated work.

**RQ-01 new decision input (no selection):** [DAG-aware compressed trie vs hash queue, reversible journals and scored options](research/UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md) adds source-shaped record/DAA identity, exact branch replay and five controlled workloads. At 200k records, the compressed tree hashes about 2.29x the queue's input bytes, not the earlier whole-bucket result. The model confirms exact queue undo with a journal over 3,000 synthetic transitions; native comparison, RocksDB/IBD, and independent cryptographic review remain open. The owner matrix separates M0/M1 (narrow release policy), Q, T, J, P, U with reliability/confidence/complexity and incremental production/test LOC. No current PR gate or public algorithm selected.

**RQ-01 follow-up evidence (no selection):** [Native cross-check and fresh snapshot qualification](research/UTXO_COMMITMENT_NATIVE_SNAPSHOT_2026-12-07.md). At 200k UTXOs / batch32, 12-run matrix gives median 22.083 ms queue vs 75.786 ms trie for this row (3 reps per row); both independently match all roots and hash counters. A separate synthetic queue opening requires 9,997,280 additional raw bytes over 19,000,000 record bytes at 200k. Canonical trie needs only the live set to reproduce the root. F1–F10 production criteria, owner decision and independent crypto review remain open. Q/T confidence increased +0.5 without selecting either or changing existing merge gates.

**RQ-01 streaming IBD evidence (no selection):** [Sorted Patricia opening at 1M UTXOs](research/UTXO_COMMITMENT_STREAMING_IBD_2026-12-07.md) independently checks ordered stream against bulk oracle; 133 roots, 13 negative cases and 165,535 index ordering checks PASS. 21 pending hashes at one million synthetic records, max possible 288 for the experimental key. Existing truncated LE byte-order scan may be reused if actual comparator/epoch/cursor contracts qualify. This is not full-node memory or real IBD PASS. No root scheme or new gate selected.

**RQ-01 retention/checkpoint evidence (no selection):** [Version retention and checkpoint/replay](research/UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md) confirms exact modeled shared-node retirement and root reconstruction; 2,456 transitions, 34 audits, 248 queries. Current 10-BPS pruning depth has nominal minimum 1.08M block-depth units, not a 100-block window. Checkpoint64 reduced model tree bytes by 65.9% but replays up to 63 exact per-block diffs; storage policy, not new consensus. Compare native retained state/GC/replay against queue journals and MuHash before selection. No new gates.

**Matched queue follow-up:** [inverse-journal payload and exact replay](research/UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md#6-matched-hash-queue-inverse-journal-and-branch-replay), 5,936 forward + 5,936 inverse transitions, all PASS. Mean 22.3 kB/block in 100k/32-pair model; not actual DB bytes. Q/T checkpoint and service policies differ; no storage winner selected.

**Compact queue follow-up:** [matched checkpoint bounds and compact rollback](research/UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md#7-compact-queue-inverse-journal-and-matched-checkpoint-opening-policy) reduces synthetic inverse payload 52.3%; 522 exact forward and inverse transitions each, 186 checkpoint queries. At max 63 replay blocks Q whole snapshots and T shared nodes have similar logical bytes. Metadata-only restored root is insufficient to authenticate actual contents. Native F3/F4/F5/F8/F9 and owner selection remain open.

**Bounded queue verification follow-up:** [conditional boundary verification](research/UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md#8-bounded-rollback-boundary-verification-conditional-on-trusted-child-and-diff) tests both surviving suffix and full drain, 1,802 checks and 1,615 corrupt prefixes rejected. 204,347 boundary hash calls vs 6,564,641 child event scans on matched 10k workload. Requires trusted actual child opening and accepted full diff, not root metadata alone; F3/F4/F6 not closed.

**Native trace preparation:** [Pinned accepted-diff/virtual-state trace harness](research/UTXO_COMMITMENT_NATIVE_DAG_TRACE_2026-12-07.md) uses actual Core processor stores in an isolated branch, with independent Python accepted-effect reconstruction. Synthetic self-test and seven negative cases PASS; native run 47910000152 queued at observation. Native F2/F3 not closed; no selection or new mandatory gate.

**Actual native CI evidence:** [Completed MuHash/RocksDB and IBD epoch study](research/UTXO_COMMITMENT_NATIVE_RESULTS_IBD_EPOCH_2026-12-07.md) records exact run 47903480502 success, 18 source-vector tests, 13 optimized Rust measurements including 1M, 12 C++ same-runner cases, 16 native DB process-exit checks. At 200k/32 actual Rust MuHash outperforms the experimental queue/trie; do not infer from generic OpenSSL reference. F4/F7 partial native evidence, real DAG/P2P/crypto and owner selection remain open. No new gate.



**RQ-01 control/atomicity follow-up (no selection):** [MuHash independent reference and process recovery](research/UTXO_COMMITMENT_MUHASH_RECOVERY_2026-12-07.md) verifies all inherited test vectors and compares three compiled algorithms on the same workloads; at 200k/batch32, medians queue 18.741 ms, reference MuHash 64.239 ms, Patricia 72.241 ms. Reference arithmetic is not native Rust and results vary by block size. SQLite WAL child exit/reopen 10/10, 160 continuation pairs. Actual RocksDB/GHOSTDAG/IBD, scale and independent crypto review remain open; 1M attempt timed out. No production option selected and previous scores unchanged.

**Remaining research, not preapproved features:** RQ-02 ML-DSA category/commitment vs OTS/SLH-DSA; RQ-03 #19's older v0 37-byte script versus #33's v1 32-byte commitment and B→A staging; RQ-04 stable public receive identity versus one-time private invoices; RQ-05 fee sponsor/payment-intent signature replay; RQ-06 journal/backup and OTS rollback distinction; RQ-07 common-hardware PQ mass/verification measurements; RQ-08 KIP-17/20/21/24/25 source integration without weakening strict-PQ B; RQ-09 full-PQ trust/claim inventory; RQ-10 authenticated pruning/snapshot; RQ-11 receiver-linkage limits; RQ-12 deferred ZK lanes. All preserve the 49 current work packages unless owner later approves a specific amendment.

**RQ-13 — wallet key recovery architecture (new research, NOT a changed owner decision):** compare the existing independently random **backup-covered key batches** against a rigorously domain-separated deterministic ML-DSA child-seed scheme. FIPS 204 supports reproducible internal KeyGen from a seed, but NIST does **not** standardize our wallet KDF, index/gap scanning or multi-device rollback semantics. Score backup completeness, compromised-root blast radius, pre-exposure guarantees, cost and migration; retain W0 until owner/crypto review and H2 evidence. Owners C+W, D08–D10. [Detailed trade-offs](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md#6-a-real-qaspa-architecture-trade-off-independently-random-wallet-keys-vs-deterministic-derived-keys).

**RQ-14 — verification alternatives and unsafe proof inheritance (new research, NOT a new verifier):** compare native ML-DSA with Kaspa KOC1 OTS, LMS, NIST FIPS 205 SLH, draft SP 800-230 limited-use SLH, custom XMSS and proof-wrapped PQ. Kaspa's native RISC Zero STARK tag `0x21` remains **unsound/deprecated** despite SDK patch, while generic BN254 Groth16 is not PQ and carries a separate classical security warning. Check #29 strict B eligibility without enabling arbitrary script/zk spending. Owner C+integration, D04/D05/D19. [Sources and comparison](research/KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md#4-more-kaspa-signature-candidates-actual-full-spend-cost).

**RQ-15 — Wallet key-inventory lifetime/capacity (high, availability; research only):** live Wallet #37 currently retains allocated/spent keys and has `MAX_INVENTORY_KEYS = 1024` and `MAX_BATCH_KEYS = 64`; new key issuance stops at the cap. Before promising indefinite public wallet usage or freezing a restore/capacity policy, compare (a) explicit bounded wallet/profile limits, (b) measured larger bounded snapshots, (c) lossless active/archived views with all old private keys retained, (d) carefully reviewed future derived keys and migration, and (e) explicit user-controlled profile rollover. **Never delete an old potentially funded key as capacity cleanup.** Existing W1/W2 H2, Core, Mining and Services work proceeds; this is *not* a new required check. [Primary source, research alternatives and test cases](research/PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md#5-newly-observed-high-impact-capacity-issue-in-wallet-37). Existing owners W+C, D08–D10, R22.

**RQ-16 — exact outgoing-payment acceptance evidence (High, source-level counterexample):** Wallet #37 currently treats an ordinary non-restored payment as `Accepted` based on spent inputs alone. A conflicting TxB can spend those inputs while TxA was never accepted. Require a **real selected-chain accepted-txID or equivalent authoritative evidence**, conservative Unknown for incomplete RPC, and reorg/removal correctness **before W P1-05/H4**, not before current W1/W2 H2. [Executed conceptual PoC, exact source predicate and negative-test plan](research/PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md#2-the-new-concrete-finding-wallet-can-infer-the-wrong-payment-was-accepted). Owner W with C/N authoritative acceptance; D08–D12/R23. No new code path or gate selected by this research.

**RQ-17 — actual signed transaction vs confirmed intent (High impact, conditional source review):** current `attach_signed` checks selected metadata and fee envelope but does **not itself** verify every `Transaction` recipient/output/input/fee against the confirmed operation. Check whether actual C signer/client preflight already does this, and add mutation negatives **only if needed** at the existing W P1-05/H4 boundary. [Specific caller checks](research/PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md#3-companion-concern-signed-operation-must-match-exact-user-approved-bytes). Not a reproduced exploit, approval of another signer, or new W1/H2 prerequisite.

**Decision timing and affected owners:** [RQ-01–RQ-17 impact matrix](research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) records severity, exact Core/Wallet/Mining/Explorer consequence, latest responsible decision moment, alternatives and continue-now paths. Research does **not** create extra mandatory merge gates, freeze active PRs, or authorize a new crypto/root scheme.

## 1. Spending policy: strict PQ-only or mixed cryptography

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Strict PQ-only | Every spendable Genesis v1 monetary output must satisfy the approved PQ spend contract | 9.5 | 9 | 8 | 500–1,200 |
| B — Mixed | Classical and PQ output classes coexist with explicit wallet warnings | 7 | 8 | 7 | 400–1,000 |
| C — Time-bounded migration | Classical outputs are allowed initially and disabled at a scheduled sunset | 7.5 | 7 | 9 | 700–1,800 |

**Recommendation: A.** It best supports a clear post-quantum ownership claim. Fresh Genesis avoids importing classical UTXOs that cannot satisfy that claim. Main trade-off: strict enforcement must cover every consensus spend path, coinbase, scripts, legacy opcodes and upgrade rules—not just wallet defaults.

## 2. Network identity and replay domain

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Explicit 32-byte Chain ID + genesis hash | Chain ID is committed before genesis and used by P2P/RPC/wallet/invoice/signing; genesis hash is a second fingerprint | 10 | 9 | 5 | 150–350 |
| B — Genesis hash only | Final genesis hash is the immutable network identity and replay domain | 9 | 8 | 4 | 100–250 |
| C — Network enum/name only | `mainnet/testnet/devnet`, HRP or a display label identifies the network | 6 | 8 | 3 | 50–120 |

**Recommendation: A.** Avoid circular derivation by defining whether Chain ID is a pre-genesis constant committed into genesis, rather than deriving a hash from a genesis that itself contains that hash. Friendly names and HRPs are display/encoding aids, not replay protection.

## 3. ML-DSA parameter set

The original comparison below describes the initial Testnet choice. The [20 December update](#launch-decisions-of-20-december-2026) governs Mainnet.

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — ML-DSA-44 only | One v1 suite with the smaller signature/key profile | 9 | 8.5 | 5 | 100–250 |
| B — ML-DSA-65 only | One v1 suite with a higher security category and larger resource footprint | 9.5 | 8 | 6 | 150–350 |
| C — 44 and 65 suites | Versioned support for both from Genesis | 9 | 7 | 8 | 350–800 |

**Recommendation: A, conditional on a reviewed security profile and approved randomness.** ML-DSA-44's Category 2 claim requires an approved RBG with at least 192-bit strength; below that threshold NIST IR 8547 reduces the category claim. Do not infer approved-RBG qualification from calling the OS random API. Benchmark the complete signing and verification path on minimum hardware. If the product's security target requires 65, decide before genesis rather than promising a silent migration.

## 4. Stage A invoice key lifecycle and recovery

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Random keys + encrypted journal | Fresh random per-invoice keypairs; persist encrypted key record and backup state before invoice export | 9.5 | 9 | 6 | 300–650 |
| B — Deterministic derivation | Domain-separated derivation from wallet seed and monotonic invoice index | 8.5 | 7.5 | 7 | 250–600 |
| C — Hybrid | Seed-derived root plus unique nonce and rollback-safe encrypted journal | 9 | 7 | 8 | 400–850 |

**Recommendation: A for the first Stage A invoice release.** It avoids inventing a new HD derivation scheme. Atomic ordering is mandatory: persist and fsync encrypted private key + metadata before exposing/exporting invoice. Backup, rollback, crash, duplicate and wrong-password cases must be tested. Deterministic derivation may be revisited after a formal cross-device/rollback design. Invoice-specific behavior is deferred; durable key storage and working backup/restore for ordinary PQ funds remain required in Stage B.

Use the shared ordinary PQ key inventory from Phase 1: a small batch of independently random keys is durably stored and covered by a verified encrypted backup before use. A adds invoice reservation/journal semantics, so users do not perform a manual backup for each payment. Exhaustion or failed backup stops new issuance until coverage is restored; it does not disable access to existing funds. Distinguish funds-key coverage from later invoice-label/history coverage. On restoring a stale issuance journal, retain and watch every batch key, including unpaid destinations, and retire that batch from new issuance rather than inferring that no payment means no prior disclosure. [Phase 4](phases/PHASE_4_PRIVATE_RECEIVE.md) defines the simple single-writer and recovery behavior; an old seed/backup cannot recover independent keys created later.

## 5. Stage A invoice expiry

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Advisory expiry | Expiry is invoice metadata enforced by wallet UX; late payments are surfaced clearly | 9 | 9 | 3 | 80–180 |
| B — No expiry | Invoice remains usable until the wallet marks it consumed or user revokes it | 8 | 9 | 1 | 30–80 |
| C — Consensus expiry | Consensus rejects payment after a defined time/height | 7 | 6 | 9 | 400–1,000 |

**Recommendation: A for Stage A.** Keep wall-clock UX policy out of consensus. Define the behavior for a late payment and do not claim that expiry cryptographically prevents payment. This invoice metadata feature does not block Stage B.

## 6. Pool payouts and initial mining mode

**Current direction (13 Dec 2026):** the owner reaffirmed option C for Testnet: qualify solo PQ rewards first, then consider pool accounting after reward E2E. Public Mainnet solo-versus-pool remains open. [Fresh pool reuse findings](research/TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md#6-solo-first-now-compare-pool-reuse-before-mainnet--d17rq-18) distinguish existing infrastructure from legacy signing/reward assumptions and the current bounded payment contract. RQ-18/D17 still own the comparison; no pool architecture is selected.


| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Pre-generated invoice batches | Pool reserves unique invoices and maintains idempotent payout batches/ledger | 9 | 8 | 7 | 500–1,200 |
| B — Online invoice per payout | Pool creates/resolves invoice for every payout at processing time | 8.5 | 7.5 | 8 | 700–1,500 |
| C — Solo-first; pool after reward E2E | Qualify coinbase and PQ reward spend before enabling pooled accounting | 9.5 | 9 | 3 | 100–250 for solo qualification; pool is later scope |

**Recommendation: C for Stage B launch, then option A when the pool and Stage A invoice lifecycle are qualified.** Solo-first does not remove Stratum/ASIC compatibility. It isolates the core consensus reward path from pool accounting. A pool must not pay via the inherited classical signer or generic Kaspa network adapter.

## 7. Address and invoice transport

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Bech32m address + separate invoice format | Address remains a compact destination; invoice is a separately versioned canonical binary/text object | 9.5 | 9 | 5 | 150–350 |
| B — Canonical `qaspa:` URI | URI wraps address and explicitly parsed network/payment metadata | 8.5 | 8 | 5 | 200–450 |
| C — Everything in Bech32 | All payment metadata encoded into a single Bech32 payload | 7 | 7 | 7 | 250–600 |

**Recommendation: A, delivered in stages.** Stage B needs the reviewed compact address and exact network-binding rules; Stage A adds the separately versioned invoice format. Add a strictly parsed `qaspa:` URI wrapper only if interoperability/UX requires it. The later invoice must bind exact chain ID, suite and version; address prefix alone may not distinguish all network instances.

Resolve this together with decision 13 before B. Standard Bech32m retains the 90-character bound; a raw 64-byte commitment already requires 103 base32 symbols before the prefix, version and checksum. A full 32-byte Chain ID plus a 32-byte digest has the same problem. The [current codec](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/bech32.rs) uses an eight-symbol checksum, so its filename is not evidence that the accepted standard codec is already implemented. Define the exact network mapping plus independent Chain ID/signing checks and test the complete address layout. Do not truncate a commitment or silently extend the standard. [BIP 173](https://bips.dev/173/) and [BIP 350](https://bips.dev/350/) describe the generic encoding; their Bitcoin witness-version rules do not automatically become Qaspa consensus rules.

## 8. Genesis lineage and initial allocation

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Fresh Genesis, no premine | New independent chain and no preallocated spendable balances | 10 | 9 | 6 | 250–600 |
| B — State snapshot | Import an existing state with a published snapshot manifest | 7 | 8 | 9 | 700–1,800 |
| C — Snapshot + claim migration | Import state and require claims/conversion into new PQ outputs | 8 | 6 | 10 | 1,000–2,500 |

**Recommendation: A.** It is easiest to audit and aligns with fair launch. Snapshot/claim creates difficult ownership, legacy key, allocation and PQ migration questions.

## 9. Privacy release sequence: Stage B, then Stage A

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Receiver unlinkability | One-time PQ receive invoice; transparent amount, sender inputs and graph | 9* | 8 | 9 | 2,900–6,450 |
| B — Transparent PQ only | Ordinary PQ payments; defer invoice unlinkability | 9.5 | 9 | 5 | 0–400 additional privacy-specific LOC |
| C — Confidential and anonymous | Hide amounts and sender/graph using additional proof systems | 7* | 6 | 10 | 8,000–20,000+ |

**Accepted sequence: B for Genesis v1; A in a later update.** Stage B delivers complete transparent PQ payments, rewards and wallet recovery. Stage A adds one-time invoices and their reviewed receiver-unlinkability claim. C remains outside the planned releases. The asterisk means reliability is conditional on independent protocol review; the proposal or PoC establishes no production security rating.

Preserve one chain, genesis and asset across the upgrade. First A must use the same reviewed compact output, signing, validation and relay contract as released B; it is a wallet/service update with no node activation requirement. Prove this with unchanged released B binaries and normal policy. A design requiring different consensus or admission semantics is separate future scope, not a fallback inside first A. Existing B funds remain spendable and old backups retain access to the keys they contain. New independent keys require current backup coverage. Users do not need a replacement account, mandatory sweep or full reindex to enable invoices. A does not erase B's public history or hide old-to-new transaction edges. The [compatibility contract](UPGRADE_COMPATIBILITY.md) defines the release constraint and evidence.

The **0–400 LOC** estimate is marginal privacy-specific work for choosing B, not the total cost of a functioning PQ network. The **2,900–6,450 LOC** estimate for A includes shared output/signing/recovery work that B still needs. Do not subtract that entire range from the combined project estimate or count it again as wholly additional A work; re-estimate by deliverable after the shared foundation is designed.

## 10. Coinbase and mining payout format

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Compact transparent PQ output | Coinbase pays a compact commitment/template whose only valid spend path is the approved PQ verifier | 9.5 | 8 | 8 | 450–900 |
| B — Direct ML-DSA public-key output | Put the full ML-DSA public key in coinbase output | 8 | 8 | 5 | 250–550 plus serialization/consensus changes |
| C — Classical coinbase then migration | Classical reward outputs are later converted to PQ | 5 | 7 | 9 | 600–1,400 |

**Recommendation: A, subject to a concrete script/consensus proof.** The compact enforceably-PQ output is part of Stage B's payment/reward foundation, even though invoice privacy is deferred. A generic script hash is not enough if arbitrary classical scripts remain spendable under a strict-PQ claim. B may exceed existing coinbase script size/serialization constraints. C conflicts with the strongest PQ ownership claim.

Qualify every reward-producing branch, including applicable merge-set and aggregated reward/fee paths, with the same shared output contract. Validating only the current miner's payout address is insufficient. Accepted-state accounting, maturity, restart/reorg and restored-wallet reward spending are explicit obligations in [Phase 2](phases/PHASE_2_MINING_NETWORK.md).

## 11. Signing mode, context and RNG

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Hedged signing + fixed non-empty context + chain-bound preimage | Fresh approved randomness, explicit context, fail-closed RNG and chain binding | 10 | 9 | 7 | 200–500 |
| B — Deterministic signing + context/chain binding | Deterministic mode with documented side-channel/fault model | 8 | 7 | 5 | 150–350 |
| C — Existing empty-context generic signer | Reuse current wrapper/sighash | 4 | 9 | 2 | 0–100 |

**Recommendation: A, subject to API and RNG compatibility research.** Never silently fall back to deterministic or empty-context signing when randomization/context setup fails. The PR #19 VM PoC currently uses the existing deterministic empty-context path; it does not qualify A.

## 12. Genesis v1 opcode and script-version strategy

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — New versioned Qaspa opcode/template | Add a distinct Qaspa context/chain-bound ML-DSA verifier and versioned output class; leave legacy opcode semantics unchanged | 9.5 | 8.5 | 8 | 350–800 |
| B — Redefine legacy ML-DSA opcode on Qaspa genesis | Change the existing opcode's semantics only for the new chain/genesis | 8 | 7 | 6 | 200–500 |
| C — Script-version-gated semantics | Introduce a new script version whose validation contract defines the PQ signing domain | 9 | 7.5 | 9 | 450–1,000 |

**Recommendation: A.** A new opcode/template gives the clearest compatibility boundary and avoids silently changing the meaning of an existing opcode. The candidate opcode byte identified in PR #19 is not reserved. Reconcile PR #18/#19 and review the complete opcode map against the selected upstream baseline before allocating an encoding; a free byte in an older table is insufficient evidence. Keep old direct-P2PK ML-DSA and legacy stealth paths explicitly classified; they must not bypass the selected strict-PQ Genesis policy. Freeze the Stage B contract and define compatible version allocation and activation rules for later changes.

Specify the supported monetary output/script versions at consensus creation and spending boundaries. An unknown version or inherited generic script path must not bypass the selected authorization contract. Classify legacy paths explicitly as supported under that contract, isolated to a named non-release profile or prohibited in B; mempool classification alone is not this proof. First A allocates no new spending version/opcode and changes no B validation rule. More general future activation belongs to a separately scoped protocol change, not a generic framework required for invoices.

## 13. Public-key commitment digest size and construction

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — 32-byte digest | Preferred compact candidate with reviewed authorization model, exact BLAKE2b parameters/input and domain treatment | Pending D03 | Pending D03 | 4 | 100–250 |
| B — 64-byte digest | Larger BLAKE2b digest increases some bare-hash margins; signature, seed/derivation and accepted-key assumptions still limit complete authorization. Requires a compatible different destination encoding | Pending D03 | Pending D03 | 5 | 120–300 |
| C — Reviewed alternative commitment | Select another construction only if the candidate review establishes a concrete need | Pending D03 | Pending D03 | 9 | 250–700 |

**Recommendation: review A first; retain the independent review process before freezing any candidate.** No finding here justifies a blanket upgrade to 64 bytes. Reliability/confidence remain unqualified; the complexity/LOC entries are planning estimates, not cryptographic evidence. Do not assign a NIST security category to BLAKE2b-256/512 or equate digest length directly with ML-DSA's category. The trade-off affects script size, address format, mass, wallet and indexer compatibility; freeze it before genesis.

The digest and address choices are coupled: the 64-byte option does not fit an ordinary standard-length Bech32m address as a raw payload. Evaluate the compact candidate against the reviewed security target and the complete encoding; if the target needs a different length/format, document that concrete tradeoff before B. This plan does not choose a digest unilaterally, compress away security assumptions or introduce another cryptographic algorithm. [Decision D03](DECISION_REGISTER.md#d03--commitment-security-address-encoding-and-length) records the closure work and common vectors.

## 14. Stage B mempool standardness for the proposed compact PQ witness

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Class-aware 4,000-byte cap | Allow the reviewed PQ key-hash class up to 4,000 bytes; retain 2,500 bytes for legacy classes and 2,500 per-element cap | 9 | 8.5 | 6 | 150–350 |
| B — Redesign witness below 2,500 bytes | Change the output/spend construction to fit current whole-script policy without global limit changes | 9.5 | 6 | 10 | 500–1,500 |
| C — Global 4,000/10,000-byte cap | Raise the limit for all transaction classes | 5 | 9 | 3 | 50–150 |

**Recommendation: A, only if the final canonical witness remains approximately 3,739 bytes and the contextual class check can safely identify the referenced UTXO.** This applies to Stage B's compact PQ payment/reward spend path; the witness must not be deferred merely because the original proposal called it an invoice witness. C is not recommended: it broadens the legacy attack surface without need. If class-aware enforcement cannot be made correct, stop and revisit option B rather than weakening policy globally.

Retaining a historical legacy bound does not enable that monetary class in public B: unsupported classes are rejected at every size under the frozen eligibility policy. Verify retained legacy caps only in explicitly supporting development/compatibility profiles or focused policy tests; a rejection for unsupported authorization alone does not prove the size bound. Test the approved PQ boundaries on the actual B profile.

## 15. Randomness and ML-DSA-44 security-category claim

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Approved RBG profile | Specify and qualify an approved RBG with at least 192-bit strength for an ML-DSA-44 Category 2 claim; fail closed on RNG failure | 10 | 8 | 8 | 200–500 plus platform qualification |
| B — OS RNG without category claim | Use the platform CSPRNG, document its actual assurance, and make no Category 2 deployment claim until qualified | 8.5 | 8 | 5 | 100–300 |
| C — Deterministic signing fallback | Use deterministic signing when fresh randomness is unavailable | 6 | 7 | 4 | 100–250 |

**Recommendation: A for a Category 2 claim; B is an acceptable engineering fallback only if the public security claim is reduced.** C must not be a silent fallback. PR #19 records that FIPS 204/NIST IR 8547 require an approved RBG of at least 192-bit strength for the ML-DSA-44 Category 2 claim; an ordinary OS RNG call alone does not establish that qualification.

The strength condition here concerns key generation for the intended claim. Qualify hedged-signature randomness and its failure behavior separately; a 32-byte buffer alone establishes neither source entropy nor approved-generator assurance. [Protocol assurance](details/PROTOCOL_BOUNDARIES.md#6-crypto-dependency-and-platform-assurance) owns these distinct evidence requirements.

## 16. ML-DSA dependency line and secret-key lifecycle

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Migrate to stable reviewed release | Dedicated API migration, vectors, zeroization checks, fuzzing and independent review | 9.5 | 8 | 8 | 250–700 |
| B — Pin current prerelease temporarily | Keep exact locked version, isolate wrappers, record known secret-copy limitations and block mainnet until resolved | 7 | 8 | 5 | 100–300 |
| C — Replace implementation | Evaluate another maintained implementation with compatible FIPS vectors and review evidence | 8.5 | 5.5 | 10 | 700–2,000 |

**Recommendation: A.** Do not perform a blind version bump. The PR #19 source audit identifies prerelease API and raw-seed/zeroization questions; verify the exact dependency source, stable API behavior, test vectors and secret lifetime. A dependency version alone is not an audit.

The 6 December intake identified stable `ml-dsa 0.1.2` as the first API candidate to qualify, not an automatic production pin. Freeze the [new-key representation and supported import transition](details/WALLET_RECOVERY.md#33-key-material-format-and-dependency-transition) before wallet storage implementation: the current expanded secret cannot be assumed convertible back to its original generation seed. Reuse the same payment authority through any supported transition.

## 17. Early PoW security and miner concentration

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — Open fair launch with transparent risk | Publish genesis, miner software, emission and start time; no hidden allocation or privileged mining | 8 | 8 | 4 | 100–250 |
| B — Slow-start emission / difficulty schedule | Use a consensus-reviewed ramp while preserving open participation | 8 | 7 | 8 | 250–700 |
| C — Permissioned/whitelisted initial miners | Restrict initial block production to a known set of operators | 6 | 7 | 8 | 300–900 plus governance |

**Security consequence (added by the planning review):** compatible external kHeavyHash miners can reorganize early history if their effective hashrate dominates the young network. The accepted option A therefore needs a published confirmation policy with explicit hashrate assumptions and limits; no finite depth is a guarantee against sustained dominant hashrate. This records the risk of the accepted PoW direction and does not add a consensus mitigation to B. See [D17](DECISION_REGISTER.md#d17--pow-security-and-confirmation-policy) and R19.

**Recommendation: A as the default product principle, with B considered only if a quantitative simulation shows a clear benefit and the owner approves a consensus change.** A public fair launch does not guarantee decentralized hashrate or prevent a large external miner from participating. Do not claim that a slow start can reliably exclude large miners; it changes issuance/difficulty incentives, not identity. C changes the trust model and should not be smuggled into a PoW launch.

**RQ-18 clarification (research only):** pool-operator share, physical hashpower ownership, template-selection authority, share accounting and payout custody are separate dimensions. A pool can aggregate independently owned miners; a single farm can split across pools. Stratum V2-style job selection can change template authority without capping hashpower ownership. A P2Pool-like sharechain changes accounting/coordination but introduces its own consensus and attack surface. The v7 dossier adds a source-derived comparison of what solo, centralized pools, SV2 JDP, DATUM, P2Poolv2 and Braidpool actually decentralize; the v6 pass adds current Zcash/on-chain slow-start references and a vendor-listed ASIC-efficiency comparison; its v5 first-order Poisson raw-block-count model for the inherited 10-BPS code baseline is not a Qaspa spendable-reward variance forecast. Before the D17/G9 Mainnet solo-versus-pool decision, replace it with a Qaspa-native blue/red/mergeset/maturity/reorg simulation. No launch lever in the comparison guarantees equal physical hashrate distribution. These are decision inputs, not selected mitigations. See [RQ-18 source dossier](research/MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md).

## 18. Stage A receiver discovery: ML-KEM vs invoice-only key hash

There is a material specification mismatch to reconcile before Stage A invoice implementation: the saved `qaspa-pq-stealth-genesis-spec.md` describes ML-KEM-768 discovery ciphertext and an encrypted note, while the current Draft PR #19 describes a 37-byte key-hash output and explicitly says the interactive invoice path does not use ML-KEM/ECDH/view tags. Both aim at one-time receiver unlinkability, but they are not the same protocol or transaction format. Any output or signing contract reused by Stage B must be reconciled and frozen for B; the deferred invoice/discovery workflow itself is not a B launch gate.

| Option | Design | Reliability | Confidence | Complexity | LOC |
|---|---|---:|---:|---:|---:|
| A — ML-KEM discovery | One-time ML-KEM encapsulation and encrypted discovery note, with strict context/network binding and reviewed AEAD | 9* | 7 | 10 | 900–2,200 additional protocol/wallet/tests |
| B — Invoice key-hash only | Payer receives a one-time PQ key-hash destination in a private invoice; recipient scans matching commitments; the public key is revealed when spending, with no on-chain KEM payload | 9* | 8 | 7 | 350–900 |
| C — Reusable static scan key | Reusable recipient scan key plus per-payment tags/metadata | 6* | 6 | 9 | 700–1,800 |

**Recommendation: option B for Stage A's first receiver-unlinkability release.** This table's option B means invoice key-hash discovery; it is distinct from the transparent Stage B release in section 9. It avoids introducing ML-KEM and AEAD into the first invoice payment path and is closer to the current PR #19 proposal. It must not be described as implementing the ML-KEM discovery design from the saved spec. Moving to option A would require a separate formal design and independent review of KEM key lifecycle, ciphertext validation, AEAD, metadata privacy, scan performance and backup. Option C is not recommended without a formal key-anonymity and unlinkability argument.

First A must reuse B's released output and relay behavior. Any discovery design requiring a new on-chain field or changed node validation/policy is a separate future protocol proposal, not an alternative implementation route within this A release.

The `*` reliability rating is conditional on the threat model and independent cryptographic review; it is not a security proof.

## 19. Remaining protocol freeze and release qualification

The owner has accepted the engineering direction; the remaining work is to specify, review and qualify it. Record the exact choices and evidence in the versioned protocol specification. An unresolved value must not be silently treated as finalized, and a material departure from the accepted direction must be brought back to the owner.

### Before Stage B genesis

1. Define strict-PQ enforcement across every monetary output/spend path, including coinbase and legacy paths.
2. Freeze the explicit Chain ID construction/commitment, fresh genesis, allocation and public consensus parameters.
3. Qualify ML-DSA-87 per input for the first public Testnet and separately for the intended Mainnet profile. Cover signing mode and context, chain-bound preimage, dependency lifecycle and RNG profile against the intended security claim. Preserve ML-DSA-44 qualification for the historical profiles only.
4. Review and freeze the compact PQ output/commitment, address encoding, serialization, suite/version identifiers and opcode allocation against the selected upstream baseline.
5. Qualify class-aware mempool bounds, mass/fees and real relay for that final compact output/witness; provisional sizes are not fixed parameters.
6. Prove ordinary PQ wallet key persistence, backup/restore and reward maturity/spending.
7. Specify upgrade/version allocation and activation rules that preserve B outputs and existing funds. Do not accept unknown validation semantics merely to reserve future extensibility. See [D19](DECISION_REGISTER.md#d19--pq-suite-versioning-and-future-migration-path).
8. Qualify QuHash from the fresh public Testnet genesis with the [record, ordered state, storage, recovery and peer tests](execution/testnet-87/README.md). Mainnet state selection remains separate.

**Owner decisions still open before genesis** (engineering cannot close these alone):

- [D07](DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths) covers the network-specific supply, emission schedule, block rate, maturity and launch difficulty. Separate approved Testnet assumptions from final launch inputs and Mainnet monetary choices.
- [D17](DECISION_REGISTER.md#d17--pow-security-and-confirmation-policy): record the accepted kHeavyHash direction's launch-risk assumptions, confirmation guidance and limits; any change of PoW/trust model needs separate approval.
- [D18](DECISION_REGISTER.md#d18--pq-throughput-bandwidth-and-reward-consolidation-budget) covers the sustained workload, reward consolidation and node budget for the selected signing format. Use the [current owner decision list](#decisions-still-requiring-the-owner) for open items and the [26 December amendment](#public-testnet-amendment-of-26-december-2026) for the selected Testnet pair.

### Before Stage A enablement

1. Reconcile the invoice-key-hash specification with the older ML-KEM proposal and freeze the separate invoice format and exact receiver-privacy claim.
2. Qualify random invoice-key persistence, private delivery assumptions, advisory expiry, reuse handling, recovery and the ordinary B wallet update, with a minimal schema migration only where the stored data actually changes.
3. Demonstrate first A with unchanged released B consensus and relay policy, including actual old node/service binaries; incompatible protocol ideas are deferred to separate future scope.
4. Verify that B UTXOs remain spendable, B backups still recover B funds, and updated backups recover the newly generated A keys and payments.
5. Complete independent receiver-privacy review and the Stage A acceptance gates, including the explicit limits on historical and transaction-graph privacy.

Complete and label the [owner-assigned internal cryptographic review](DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review) and supply reproducible release evidence. The owner decision alone closes neither obligation. Deferred invoice features do not block Stage B, while shared PQ security, consensus, wallet recovery and mining requirements do. Use [DECISION_REGISTER.md](DECISION_REGISTER.md) for exact remaining fields/closure evidence and the [phase map](README.md) for implementation order and estimates.
