# Qaspa PQ Research Library — source-grounded, non-normative

**Last research batch:** 7 December 2026. **Status:** evolving engineering analysis; nothing in this folder selects a consensus protocol, licenses a new spending class, establishes a quantum security proof, or creates an implementation/CI/merge blocker. The canonical owner-approved scope, bytes, tests and gates remain in [`../QASPA_MVP.md`](../QASPA_MVP.md), [`../DECISION_REGISTER.md`](../DECISION_REGISTER.md), [`../RISK_REGISTER.md`](../RISK_REGISTER.md), the [Core candidate protocol in `mvp/core`](https://github.com/qaspa-org/qaspa/blob/mvp/core/docs/protocol/PQ_PAYMENT_V1.md), and the actual C/W/N/S implementation PRs. Source statements marked `candidate`, `hypothesis`, `toy`, `source-reported` or `NOT RUN` are not verified implementations.

## Start here by task

| You are working on… | Read first | Decision/owner boundary |
|---|---|---|
| General architecture and variants | [Kaspa vs Qaspa first pass](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md), [second pass](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md) | Comparison, not automatic new protocol |
| **New primary-source audit (MuHash theorem, commitment threat, NIST/RFC, Shorless and Wallet code)** | [Third-pass security review](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md) | Formal DLP-based MuHash assumption, fixed-root vs full history, hash-queue real costs, exact 256-bit threat games and optional source-specific hygiene; research only |
| **Low-confidence/high-impact assurance and executable PoCs (RQ-01/02/16/17)** | [Source-level adversarial audit](PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md), [reproducible fixtures](fixtures/README.md) | Distinguishes cryptographic assumptions from actual Wallet false-accept inference; no new C/N/Wallet H2 gate or Rust PASS claim |
| **New RQ-01 measured engineering spikes (hash queue, 2 Merkle variants, SQLite atomicity)** | [Detailed comparative results, threats and next falsifiers](UTXO_COMMITMENT_THREE_WAY_SPIKES_2026-12-07.md), [minimal runnable baseline](fixtures/hash_queue_consensus_regressions_min.py), [toy database transactions](fixtures/utxo_sqlite_atomicity_spike.py) | Source-verified history-dependent roots; 6-coin/2-spend batch-rule divergence; synthetic 8k/50k/200k update costs; not production cryptography or 10-BPS benchmark |
| **RQ-01 compressed trie / DAG integration / reversible journals** | [Source-pinned comparison, owner scores and F1–F10 qualification matrix](UTXO_COMMITMENT_DAG_TRIE_DECISION_2026-12-07.md), [reproducible trie](fixtures/utxo_persistent_trie_spike.py), [journal](fixtures/utxo_queue_journal_spike.py) | Five 10k/200k in-memory workloads; exact rollback of 3,000 synthetic blocks; canonical vs history-dependent roots; no selected protocol or native PASS |
| **Critical RQ-01 MuHash/state proof** | [UTXO security deep dive](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md), [reproducible queue toy](fixtures/hash_queue_model.py) | C/N; reviewed full-L1 PQ-state promise before public Genesis, not before unrelated Core/Mining E2E; script is algorithmic sanity only, not audited Rust/BlockDAG |
| **Wallet W #37, RQ-06/RQ-13/RQ-15** | [Signing/backup/lifetime research](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md) | W1/W2 implementation proceeds; H2 covered key + eventual H4 real restored spend; backup-format and 1,024-key lifetime choice before public user guarantee |
| **Core #33 / Sync #29 / Mining #34 / Services #35** | [PQ mass, KIP versioning and proof-system safety](PQ_CONSENSUS_RESOURCE_UPGRADE_RESEARCH_2026-12-07.md) | One C-owned byte contract, strict PQ monetary eligibility, tested resource/profile; no generic script/zk import |
| **Which risk is critical, and when?** | [RQ-01–RQ-17 impact and handoffs](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md) | Severity is different from "blocks this PR"; only affected consumer or irreversible release claim waits |
| **Do the active branches have the same plans?** | [Branch plan integrity](BRANCH_PLAN_INTEGRITY_2026-12-07.md) | Existing research was same blob across six branches; preserve local execution docs/receipt, don't force-merge master into child |
| Future private invoices A | [B-to-A compatibility](../UPGRADE_COMPATIBILITY.md), original research RQ-03/04/11 | Released B output, verifier, node/relay stay unchanged; old #19 v0 opcode PoC not current B normative bytes |

## Research questions and priority, without blocking unrelated work

- **Critical / public full-L1 PQ claim:** RQ-01 authenticated UTXO state/snapshot commitment, RQ-09 full-chain threat inventory; honest narrower claims remain an owner decision. Alternatives: source-based MuHash risk acceptance, Kaspa hash queue, canonical Merkle, partitioned Merkle, longer-term Utreexo/lattice.
- **Critical / public monetary format and consumers:** RQ-02 32-byte fixed-target/multi-target output commitment and ML-DSA suite; RQ-03 old #19 format contradiction; RQ-08 weak legacy/v1/ZK money class allowed paths; RQ-14 native ML-DSA vs research OTS/SLH/LMS/XMSS/proof validity.
- **Critical / real wallet funding:** RQ-06 covered keys, atomic writer and same-signed-bytes retry; separate H2 and H4 facts. Independent W1/W2 work must continue.
- **High / before Wallet P1-05/H4 status acceptance:** **RQ-16** source-level false `Accepted` for TxA when TxB spent the same input; **RQ-17** final serialized transaction vs confirmed intent/caller contract. [Reproducible Wallet predicate counterexample](fixtures/wallet_acceptance_counterexample.py) is not native Rust E2E. Independent W1/H2 remain unaffected.
- **High / before declared wallet public lifetime:** RQ-13 random backed batches vs reviewed hardened derivation; **RQ-15 newly observed `MAX_INVENTORY_KEYS=1024`**, immutable spent-key retention and recoverability. Current cap is not an H2 stopper.
- **High / measured launch economics and honest history:** RQ-07 mass/fee/p99/10BPS/reward consolidation, RQ-10 node/pruned source vs wallet/explorer history completeness.
- **Stage A later:** RQ-04 static vs one-time receive and RQ-11 receiver graph/RPC privacy. The [7 Dec Shorless primary-site comparison](PQ_CRITICAL_ASSURANCE_SOURCE_AUDIT_2026-12-07.md#4-new-kaspa-wallet-reference-announced-7-december-shorless-vs-qaspa) illustrates OTS state rollback, seedless non-recovery and public RPC metadata exposure, **not** a consensus change request.
- **Future optional:** RQ-05 sponsor signing and RQ-12 ZK app lanes.

Every item must document **source revision, actual affected money/safety property, options, decision deadline, evidence required, specific C/W/N/S owner and unaffected work**. Marginal LOC in earlier reports are not additive. No speculative header/opcode/seed format changes are authorized from an open RQ.

## Update discipline and source integrity

Use plain upstream links and pinned revisions for read-only evidence; do **not** post issues/PRs to Kaspa upstream, per [`../../../AGENTS.md`](../../../AGENTS.md). Do not treat old social/news claims such as “January PQ-ready” as mainnet activation evidence. **Separate** facts read from code, author-reported benchmarks, our independent toy models, unreviewed crypto claims, negative tests and actual recorded E2E.

Before updating a live stacked branch: re-read its HEAD and owner-specific source, add only missing research blobs, preserve its `DECISION_REGISTER`, local `docs/product/execution`, canonical Core vectors and active code. A documentation-only push may schedule CI: avoid repeated no-op updates. Do not bypass protection or count queued checks as PASS.

**Research follow-through:** prefer independent bounded reproductions, fixed-root threat proofs, current Rust source mapping, benchmark dataset/seed and human crypto/security review over simply lengthening prose. Record what **would change the decision**; never imply that writing a longer report alone makes a blockchain post-quantum secure.
