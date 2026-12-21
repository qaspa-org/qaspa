# Testnet choices and the pre-Mainnet review

**Date:** 13 December 2026. **Status:** decision-support research; accepted directions are recorded in [OPEN_DECISIONS.md](../OPEN_DECISIONS.md). This note uses existing D03–D05/D08–D10/D17–D19 and RQ-01/02/13/15/18. It adds no work package, CI gate, release authorization or automatic future upgrade.

The owner requested a practical Testnet, a serious review before monetary Mainnet, and evolution that preserves existing owners. The owner reaffirmed ML-DSA-44, the backup-covered wallet and solo-first Testnet, and delegated the Testnet state-commitment choice after the MuHash/T32 network scopes were identified. Mainnet signature, state-commitment and pool choices remain separate decisions.

## 1. Evidence baseline

| Input checked | Revision | Meaning |
|---|---|---|
| Default branch | [`615b8f4b`](https://github.com/qaspa-org/qaspa/tree/615b8f4b2c99a018d71ed58b8f44a187b6f525a5) | Existing payment contract, MuHash pilot, wallet and historical pool sources |
| Open Draft PR #90 | [`d56f70f8`](https://github.com/qaspa-org/qaspa/tree/d56f70f8fb771359b3d94e811dfce31636641765) | T32 plan; publication-order fix, wallet capacity reporting and measurements. Published runtime still uses MuHash. |
| Open Draft PR #91 | [`388b7f8e`](https://github.com/qaspa-org/qaspa/tree/388b7f8eb022ada046cc474c918f79b2bd039fd9) | Separate node/miner operator onboarding work |
| Open Draft PR #93 | [`4cc1cb04`](https://github.com/qaspa-org/qaspa/tree/4cc1cb040d997fdf73649da43916f89161e3bf04) | Separately assigned payload admission and native chain-history archives; not wallet-journal compaction |

An open branch is not merged implementation or public qualification. Local unpublished T32 work must not be attributed to `d56f70f8`. Earlier reports retain their own exact-source observations. A green job qualifies its executed workload, not every consumer or a public launch.

## 2. State commitment — RQ-01/D19

**Decision under the owner's delegated engineering choice: use MuHash for the nearest standalone operational Testnet. Keep T32 as the single preferred hash-based replacement candidate for separate implementation and qualification before any Mainnet claim that relies on it. T32 is not a prerequisite for that first operational launch.** Preserve the existing MuHash pilot and its history as well. This changes delivery sequencing, not the meaning of an existing chain or the authorization to continue the bounded T32 work in PR #90.

The public claim for this MuHash Testnet is **PQ payment authorization with explicitly unresolved post-quantum state/snapshot assurance**. Do not describe it as a fully PQ-proven L1 or as a final Mainnet rehearsal. This is a test-funds network with a published lifecycle policy; retaining MuHash does not itself authorize launch, a reset or new economics. The actual selected profile still needs the existing identity/genesis, bootstrap, normal validation, recovery, miner/wallet and release qualification.

### Why this is the current choice

1. **The maturity difference is real.** At published PR #90 head `d56f70f8`, [virtual state](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/consensus/src/model/stores/virtual_state.rs) and [state import/rebuild](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/consensus/src/pipeline/virtual_processor/processor.rs) still use MuHash. Substantial T32 code and harnesses exist in the inspected local working tree, but no published exact-source native/real-node T32 PASS was available for this decision. Do not discard that work or equate it with an enabled, qualified option.
2. **A lost proof assumption is not a demonstrated snapshot forgery.** The original MuHash argument depends on discrete logarithms. That argument is not post-quantum, but the existing PESS/balance results do not establish another valid Qaspa map opening one fixed accepted header. The [pinned opening dossier](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md) separates those questions. Absence of a demonstrated forgery is also not positive PQ assurance. Existing accepted-header comparison and persisted-store rebuild remain necessary and must stay enabled.
3. **T32's benefit is specific.** T32 is intended to remove the discrete-logarithm dependency; the binding argument for its exact hash-based construction still requires review. Both MuHash and a canonical tree can reconstruct the root from the complete live set; canonical reconstruction is an advantage of the tree over the queue, not a missing MuHash feature. T32 still needs exact codec/domain/structure/count and composition review. A 32-byte root does not establish uniform 128-bit quantum security for the whole chain.
4. **The extra implementation risk is immediate.** Tree nodes, per-DAG root ownership, retention/GC, import/rebuild, atomic publication and crash recovery need real qualification. That work is worthwhile for a possible Mainnet state commitment, but is not necessary merely to expose the current payments/mining/operator path to real users of a test network.

The existing full-depth MuHash receipt in the [remaining-work ledger](../REMAINING_WORK_LEDGER.md) includes 1,512,200 real-PoW blocks, archive/pruned comparison, fresh-peer IBD, persisted reopen and recovered reward spend at its identified historical source. That evidence cannot be transferred to T32 or automatically treated as qualification of a new public profile.

### What the measured cost does and does not show

The [native storage pilot](UTXO_COMMITMENT_STORAGE_TRANSPORT_RESULTS_2026-12-07.md) used one million synthetic records, **64 blocks of 32 remove/add pairs**, RocksDB with WAL enabled and per-write sync disabled:

| Observation | MuHash | Queue | Earlier Patricia prototype |
|---|---:|---:|---:|
| Total update time for all 64 blocks, ms | 20.482 | 35.301 | 107.432 |
| Mean per block, calculated ms | 0.320 | 0.552 | 1.679 |
| Compacted/closed directory, decimal MB | 141.94 | 205.33 | 463.16 |
| Verified reopen, seconds | 3.604 | 2.830 | 9.775 |

**107.432 ms is not the cost of one block.** Rejecting the tree as necessarily too slow for 10 BPS on that reading would be incorrect. Equally, these values do not qualify the new T32 implementation: the old prototype had 48-byte internal hashes and a 32-byte outer root, a different layout, one sample at this size and only 64 blocks. Its reported p99 is effectively the maximum of this short sample. It omits the production DAG/retention horizon, new GC, both materialized views, actual PQ signing/relay and whole-node load. Logical write bytes are not device write amplification.

The largest unresolved operational concern is retained-root/node growth and reclamation under real DAG activity, including restart and recovery. The [retention study](UTXO_COMMITMENT_RETENTION_CHECKPOINTS_2026-12-07.md) contains useful models, not a production T32 disk forecast. Existing 10-BPS pruning depth is much longer than the pilot's 64 blocks; do not extrapolate that small directory measurement into a long-running node requirement. Change physical layout/checkpoint policy only if measurements justify it; do not build several storage strategies in advance.

The [PR #90 plan](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/docs/product/PRELAUNCH_IMPLEMENTATION_PLAN.md) carries a **4,500–8,000 changed-line estimate including verification** for the complete state-replacement scope. This is a planning envelope, not measured remaining work or a deadline; local unpublished implementation already exists. Keeping MuHash adds no accumulator replacement, but the separate public profile and normal qualification still have work of their own.

### Preserve early T32 qualification without blocking unrelated work

The strongest argument against this choice is that a long-lived MuHash Testnet will not test the state subsystem considered for Mainnet. Address that directly: continue the existing bounded T32 candidate on an isolated test chain, using the existing native/real-node harness. A second permanent public network is not required for this stage. Do not postpone its validation until money is at risk or count MuHash uptime as T32 evidence.

Complete the existing candidate obligations: exact reviewed codec/root construction; actual DAG/reorg/persistence/retention/GC behavior; real-PoW fresh-receiver import tied to accepted headers and rebuilt stored state; restart followed by a new spend, including wallet recovery; and measured CPU/RAM/SSD/backlog/latency on the selected workload. These qualify **T32**, not an unrelated wallet or onboarding change. Shared correctness fixes such as publication after DB commit remain necessary whichever root is used.

If T32 acquires that evidence before the rest of the public release is ready, reconsider the release manifest explicitly; the primary reason for the present MuHash choice would then disappear. A specific cryptographic finding affecting the declared Testnet threat model, or a decision that the next network's purpose is a Mainnet-state dress rehearsal, would also justify reconsideration. There is **no automatic runtime fallback or silent root change**. A new commitment interpretation requires a distinct profile/genesis or a separately designed activation/migration; unchanged field width does not preserve consensus semantics.

For Mainnet, retain the owner's **conditional preference for a canonical tree** if its exact construction and full-node resource/recovery profile qualify. The queue remains a serious cost-driven alternative if the tree proves unsuitable. It is not a quick substitute for the first Testnet: its history-dependent roots add snapshot-opening, ordering, rollback and retention contracts, as explained in the [queue identity study](UTXO_COMMITMENT_QUEUE_IDENTITY_AND_STORAGE_2026-12-07.md). Do not start a second implementation now. Mainnet selection and its security claim remain open for the deeper review.

## 3. ML-DSA-44 now; serious review before Mainnet — D03–D05/D18

Keep **ML-DSA-44 for Testnet**. There is no automatic 44-to-65 upgrade or Mainnet parameter freeze. Before monetary genesis, review current concrete cryptanalysis, NIST guidance/errata, the exact implementation/dependencies and supported signer platforms. The outcome may retain 44 or select 65. If neither supports the intended claim, record that unresolved result rather than choosing larger parameters by default.

ML-DSA-65 raises the security category within the same family. It does not diversify that family assumption, repair RNG/implementation defects, or strengthen the separate state root and destination commitment. NIST categories are not a single post-quantum bit rating for the whole network; the Qaspa composition has no assigned NIST category. The [payment contract](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/protocol/PQ_PAYMENT_V1.md) retains the entropy/composition qualification boundary.

### Recent primary sources and their limits

| Source | Relevant finding | What it does not establish |
|---|---|---|
| [NIST, 3 Dec 2026](https://www.nist.gov/pqc/nist-statement-implications-recent-research-cryptographic-security) | Reaffirmed confidence in PQ standards and urged faster transition away from quantum-vulnerable cryptography after assessing recent research. | No withdrawal of 44, universal recommendation of 65, algorithm expiry date or predicted Q-day. |
| [FIPS 204 and 31 Jul 2026 errata notice](https://csrc.nist.gov/pubs/fips/204/final) | Recheck applicable corrections against the actual implementation. | Referencing a standard does not certify Qaspa. |
| [Anthropic/OpenAI, 5 Dec](https://www.anthropic.com/news/joint-statement-cryptography); [separate public lattice-work README](https://github.com/anthropics/formal-math/blob/6bb031d7ecd6f25331359cd20e5d4333f389da9b/lattices/README.md) | The statement says its findings do not affect NIST PQ standards and are distinct from the lattice papers. The lattice authors describe their public algorithms as asymptotic and impractical at ML-KEM/ML-DSA parameter sizes. | These publications do not establish a practical ML-DSA break. Algorithms/formal proofs were not reproduced for this review. |
| [Google resource-model explanation](https://research.google/blog/safeguarding-cryptocurrency-by-disclosing-quantum-vulnerabilities-responsibly/); [8 Dec ECC preprint](https://arxiv.org/abs/2612.13694v1) | Models of future fault-tolerant machines strengthen the case for preparing migration instead of relying on a short classical-key exposure window. | Modeled ECC attacks are not experimentally executed wallet compromises and do not directly decide 44 versus 65. |
| [NIST CSWP 39upd1, updated 29 Jun 2026](https://csrc.nist.gov/pubs/cswp/39/upd1/considerations-for-achieving-crypto-agility/final) | Safe replacement includes preserving operations and managing compatibility. | This does not require a generic activation/negotiation framework in this MVP. |

This is a dated review of identified public sources, not a claim to know all research or unpublished results. The broader comparison remains in the [legacy-chain migration dossier](LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md).

Measure 44 and 65 on identical hardware, transaction shapes and workloads: signing, valid/rejected verification, memory, full transaction/witness bytes, bandwidth, retained storage, mass/fees, and spending accumulated mature rewards. Include the affected suite/codec/signing/wallet recovery contracts. A primitive signature-size ratio is neither a full-node cost ratio nor an implementation estimate.

Separate mathematical, implementation and composition review. Preserve the owner-assigned internal/AI-assisted review arrangement in [PR #90's decision register](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/docs/product/DECISION_REGISTER.md); no external-auditor procurement prerequisite or external certification is created here.

## 4. Long-lived ownership and future changes — D19

Use **10-, 20- and 100-year horizons for scenario planning**, not warranties. Consider retained keys/backups, replacement hardware/software, offline owners, historical verification, and the capacity/lead time for transition. No verified source supports “44 lasts ten years; 65 lasts a century.”

Keep released output meanings and chain history stable, reject unsupported monetary semantics, and require explicit reviewed activation/compatibility for a future on-chain suite. Reserved identifiers alone do not implement migration. A proposal must address coexistence of outputs, wallet/backup access, migration throughput, communication to offline owners and downgrade behavior.

Plan owner-controlled migration while the old authorization remains trustworthy and the owner retains the keys. After its security breaks, an ordinary spend cannot itself distinguish the owner from someone satisfying the same broken authorization. This limitation warrants early preparation; it does not authorize expiry of inactive funds, compulsory sweeps, privileged recovery or reinterpretation of old outputs. Inactivity is not abandonment. Preserve the [ownership-first vision](../../../README.md#ownership-first-why-start-with-a-pq-genesis); promise neither automatic rescue after a break nor perpetual unchanged cryptography.

| Trigger | Review action |
|---|---|
| New cryptanalysis | Check concrete parameters, assumptions, costs and independent reproducibility; distinguish implementation, parameter and family-wide effects. |
| NIST errata or dependency/RNG/platform finding | Map it to shipped versions and actual signer/verifier paths; larger parameters do not substitute for a fix. |
| Quantum experiment/resource estimate | Distinguish physical/logical qubits, error correction and execution resources; separate demonstrated capability, model and roadmap. |
| Qaspa cost evidence or a narrowing migration window | Reassess security margin, supported workload and transition lead time. |

Review before Mainnet and on material cryptographic/implementation changes. Regular maintenance review, recommended at least annually, is an organizational practice, not a new CI gate or an automation created by this note.

## 5. Keep the wallet model; qualify finite growth — D08–D10/RQ-13/RQ-15

### A future root can be a wallet update

Keep independently generated keys in backup-covered batches. A new exposed batch needs backup coverage; ordinary payments do not require a new key backup each time. [PaymentKey::from_seed](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/crypto/mldsa/src/payment.rs) accepts a 32-byte seed. Consensus sees the public key, commitment and signature, not the origin of that seed.

Thus **versioned hardened root-to-child-seed derivation can be added without a consensus change**, if the suite, public-key encoding, commitment, output/witness and signing contract remain unchanged. This is an architectural compatibility conclusion, not an implemented/reviewed KDF. It does not require lattice public derivation or xpub support now.

Future wallet work must still:

- Preserve previous random keys and backups. A new root cannot regenerate unrelated old keys; random and derived destinations can coexist without mandatory coin movement.
- Version derivation/recovery metadata, domains and index rules; review entropy and cross-client vectors. Do not promise that future root metadata fits today's payload version.
- Specify discovery, index allocation, stale restore and clone behavior. A root does not identify the last issued address; a finite gap scan cannot prove that later addresses are unfunded.
- Preserve original signed operations and recovery intent. The hedged signer cannot generally reconstruct the original signature bytes from root and message. Root backup also does not recreate missing labels or journal entries.
- Qualify older-backup compatibility and safe unsupported-reader rejection. Parseability does not establish a safe downgrade to a smaller resource envelope.

“Wallet-only” therefore does not mean “no wallet migration/recovery work.” It is sufficient reason not to make HD a Testnet prerequisite. Changing the signature suite is a separate on-chain decision.

### Measurements already completed in PR #90

The production admission limits still remain **1,024 keys and 1,024 retained operations**. At the operation cap, new payments stop, including new spending of late receipts; existing-original retries, reconciliation and export remain available. PR #90 already implements capacity reporting and actual encrypted-file measurements: [inventory](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/wallet/core/src/storage/payment_keys.rs), [storage tests](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/wallet/core/src/storage/local/interface.rs), [CLI](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/cli/src/modules/pq.rs).

Actual [Wallet run 49036367051](https://github.com/qaspa-org/qaspa/actions/runs/49036367051), [job 150832065692](https://github.com/qaspa-org/qaspa/actions/runs/49036367051/job/150832065692), completed successfully at **2026-12-12 23:25:49 UTC**, exact source `d56f70f8`. Its log reports:

| Keys / synthetic cancelled operations | Full encrypted bytes | Durable update, ms | Reopen, ms | Export, ms | Import + open, ms |
|---|---:|---:|---:|---:|---:|
| 5 / 1,024 | 24,143,405 | 249 | 173 | 239 | 552 |
| 1,024 / 1,024 | 24,218,827 | 214 | 318 | 202 | 850 |
| 1,024 / 2,048 | 48,362,699 | 392 | 445 | 353 | 1,207 |

These are single observations on hosted Ubuntu 24.04.5, not p95/p99 or a declared public hardware/latency budget. Synthetic `Cancelled` records do not establish 2,048 accepted historical payments or increased production limits. Update time is a durable inventory write, not signing plus node acceptance. Reported VmHWM is cumulative process-wide memory, not per-case peak; the two-file byte figure is calculated, not measured peak disk. No independent artifact-byte digest verification is claimed here.

The log also reports native 258/0/0 and PQ integration 6/0/0 tests. H4 sibling evidence does not become a new same-source combined Mining/Wallet/Services qualification. These observations supersede the PR body's stale blanket statement that native checks are pending.

**Conclusion:** operation originals dominate these fixtures' growth. A root alone does not remove that cost. Continue finite snapshots before considering archives; these measurements select neither a new cap nor indefinite wallet lifetime.

Continue [PR #90 section 5](https://github.com/qaspa-org/qaspa/blob/d56f70f8fb771359b3d94e811dfce31636641765/docs/product/PRELAUNCH_IMPLEMENTATION_PLAN.md): select key/operation limits independently for a stated target; qualify a real new payment beyond the old cap, late receipts, reopen, loss-of-working-copy restore and another spend. Include both address-count and UTXO-count scan costs. A limit-only change need not alter the schema. Retain all keys and original operations.

Archive/compaction is conditional on measured write/memory/disk/scan/recovery need, with a separately bounded retry/reorg/restore design if needed. It is not selected now. This concerns the wallet journal and does not weaken native chain-history archival work in PR #93.

## 6. Solo-first now; compare pool reuse before Mainnet — D17/RQ-18

### Existing code is reusable infrastructure, not a qualified PQ pool

`services/pool` already has Stratum, shares, accounting, payouts, storage and operator-facing components. Its [README](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/services/pool/README.md) calls it a development snapshot. Compare reusable components instead of assuming either a blank slate or a launch-ready service.

The [wallet adapter](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/services/pool/src/wallet/infrastructure/kaspa-wallet.adapter.ts) uses generic `kaspa-wasm` `PrivateKey`/signing and historical version-16 stealth outputs. The [confirmation service](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/services/pool/src/features/blocks/domain/services/block-confirmation.service.ts) and [network adapter](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/services/pool/src/network/qaspa-adapter.ts) contain selected-chain shortcuts that cannot establish exact realized DAG rewards. Any selected pool needs authoritative profile/reward accounting, PQ signing, exact payout acceptance and preserved originals through restart/reorg.

A conventional custodial pool can potentially be added later **without a consensus change**: receive supported PQ rewards, track share obligations off-chain, and pay ordinary PQ transactions. However, today's [payment contract](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/docs/protocol/PQ_PAYMENT_V1.md) permits **1–6 inputs and 1–2 outputs**. These are consensus/signing constraints, not UI preferences. The [historical pool default of 50 payout outputs](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/services/pool/src/config/schema.ts) does not fit. Multiple bounded payouts may fit; their fees, throughput, consolidation and recovery still need measurement. Large fan-out or new payout semantics cannot be promised as a simple service-only update.

Direct sharechain-style coinbase distribution also cannot be assumed to fit: the node [constructs](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/src/processes/coinbase.rs) and [checks](https://github.com/qaspa-org/qaspa/blob/615b8f4b2c99a018d71ed58b8f44a187b6f525a5/consensus/src/pipeline/virtual_processor/utxo_validation.rs) expected blue/red reward outputs. This constrains direct transplantation of another chain's design; it does not prove that every possible decentralized pool would require a fork.

### Reuse comparison

| Route | Useful starting point | Remaining work | Present disposition |
|---|---|---|---|
| Existing solo operator/bridge path | Existing PQ reward and wallet/recovery path | Finish exact-profile mining/ASIC, reward-spend and recovery qualification | Selected for Testnet |
| Adapt `services/pool` | Share strategies, ledger/schema, retries, metrics and UI | Replace legacy monetary adapter; qualify Qaspa rewards, bounded payouts and recovery | Compare before a future pool decision |
| Selectively reuse KatPool | Kaspa-oriented accounting, payout planning and idempotency code | Qaspa identity, PQ treasury/signing, limits, maturity and reorg/recovery | Preferred external candidate for the comparison, not a selected Qaspa pool |
| Miner-built template/job-declaration extension | Can reduce operator control over transaction selection | Qaspa-specific mining protocol and miner compatibility; accounting/custody remain separate | Future requirement-driven extension |
| Decentralized sharechain | Different accounting/custody distribution | Its own consensus, incentives, payout and recovery design | Separate research; not a Testnet prerequisite |

The inspected [KatPool revision](https://github.com/Nacho-the-Kat/katpool/tree/7ef2b6257efd1dcb3f3f92281e12e180125f6b29) declares MIT OR Apache-2.0 and describes a live Kaspa service. Its [roadmap](https://github.com/Nacho-the-Kat/katpool/blob/7ef2b6257efd1dcb3f3f92281e12e180125f6b29/docs/roadmap.md) still has resilience/recovery hardening work; this is not an independent operational audit. Its [maturity tracker](https://github.com/Nacho-the-Kat/katpool/blob/7ef2b6257efd1dcb3f3f92281e12e180125f6b29/accountant/src/maturity.rs) separates realized coinbase UTXOs from block telemetry, a useful accounting boundary. Its [signer](https://github.com/Nacho-the-Kat/katpool/blob/7ef2b6257efd1dcb3f3f92281e12e180125f6b29/payout-kas/src/signer.rs) still uses Schnorr/secp256k1. Neither comments about reorgs nor a permissive license qualify Qaspa money movement. Post-credit/post-maturity rollback and exact PQ original-byte recovery remain review obligations for any selected adaptation.

Prefer a component comparison against our Rust bridge/PQ wallet over copying an entire node fork, token rebate product or deployment stack. Do not inherit KatPool's Schnorr signer or assume its configured maturity equals Qaspa's selected profile.

[Stratum V2 job declaration](https://stratumprotocol.org/specification/06-job-declaration-protocol/) separates miner template selection from pool accounting, but its [template protocol](https://stratumprotocol.org/specification/07-template-distribution-protocol/) contains Bitcoin-specific header/coinbase rules. [Monero P2Pool](https://github.com/SChernykh/p2pool) is likewise a chain-specific sharechain/direct-payout system. These are useful architectural references, not drop-in Qaspa components. No such implementation is selected now.

**Working recommendation for the later comparison:** examine a small number of independently operated, readily switchable conventional pools using reusable code before committing to a new sharechain. Compare against measured small-miner solo variance before deciding the Mainnet launch model. This is research direction, not pool deployment or an approved operator.

Measure hardware ownership, template authority, share-accounting authority and custody of unpaid rewards separately. Several endpoints can share one owner; a large pool can aggregate many independent miners. More pool names or open-source code do not prevent dominant hashrate. Transparent accounting, independent operators and practical switching/failover reduce specific dependencies without capping a large farm's hardware share.

Mainnet may launch solo-first or with qualified pools. Use existing RQ-18/D17 work to compare actual DAG/maturity/reorg reward variance, attribution/unknown control, switching and payout cost. High block rate alone does not establish acceptable solo economics. Testnet sequencing does not decide Mainnet.

## 7. Scope and ownership

| Existing lane | Next evidence/decision | Not selected by this note |
|---|---|---|
| C + N, RQ-01/D19/D18 | Qualify the MuHash public profile; continue the bounded T32 candidate independently; reconsider Mainnet construction and resources | Queue implementation, T48, a new proof service or silent root change |
| C + W + N, D03–D05/D18/D19 | Mainnet 44-versus-65 review and safe evolution of authorization | Automatic 65 upgrade or a generic multi-suite framework |
| W + C, D08–D10 | Continue PR #90 finite-capacity and recovery qualification | Mandatory HD, key deletion or journal compaction |
| N + S, D17/RQ-18 | Finish solo qualification; compare native/third-party pool reuse before Mainnet disposition | New sharechain, PoW replacement, miner identity caps or pool deployment |

Existing phase plans and the bounded implementation work remain delivery authorities, with the state-launch sequencing update in section 2. Older marginal LOC figures are not a fresh estimate for a complete tree, HD wallet or production pool. Re-estimate only selected residual work after the source and scope are fixed; do not sum overlapping estimates or convert them into a launch date.
