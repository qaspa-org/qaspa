# RQ-07 / RQ-08 / RQ-14 — PQ BlockDAG payments, resource pricing, scripting and upgrade safety

**Research snapshot:** 7 December 2026. **Status:** source-grounded design review; no new implementation/benchmark, public TPS claim, mainnet approval or requirement to enable generic smart contracts. **Owners:** C (P0/P1 signed transaction, VM, mass, allowed monetary classes), N (P2 DAG rewards, mempool/mining, real node performance), S (P3 accepted-only indexing/API/explorer), W (actual stored sender consent/fee). **Current live work:** Sync [#29](https://github.com/qaspa-org/qaspa/pull/29) → Core [#33](https://github.com/qaspa-org/qaspa/pull/33) → child Mining [#34](https://github.com/qaspa-org/qaspa/pull/34), Services [#35](https://github.com/qaspa-org/qaspa/pull/35), Wallet [#37](https://github.com/qaspa-org/qaspa/pull/37). This document changes no branch/source owner.

Related research: [criticality and handoffs](MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md), [state security](UTXO_COMMITMENT_SECURITY_RESEARCH_2026-12-07.md), [wallet/recovery](PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md), [Kaspa original](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md), [more Kaspa alternatives](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md).

## 1. What the native Qaspa B transaction *actually* uses

The **candidate** Core #33 [`PQ_PAYMENT_V1.md`](https://github.com/qaspa-org/qaspa/blob/mvp/core/docs/protocol/PQ_PAYMENT_V1.md) states:

| Item | Candidate | Important boundary |
|---|---|---|
| Ordinary transaction version | **0**, native subnetwork/gas=0, empty payload, 1–6 inputs, 1–2 outputs | Not Kaspa KIP-24 **transaction v1** |
| Output locking script | `ScriptPublicKey.version = 1`, 32-byte canonical ML-DSA public-key commitment | Script version 1 is not transaction version 1; no arbitrary script output |
| Address | Bech32m HRP `qaspa-dev1`, version byte `03` + 32-byte commitment, 70 chars | Development profile only; not final public genesis identity |
| Signature | FIPS 204 ML-DSA-44, **Pure ML-DSA** full canonical message, fixed `Qaspa/PQPayment/v1` context, hedged fresh randomness | No HashML-DSA/prehash/classical fallback, no silent deterministic fallback |
| Witness | Exactly 3,739 bytes (2,420-byte signature + 1,312-byte public key + sighash byte/framing) | Public key revealed when spending; output does not contain it |
| Signer message | `116 + 91*N + 46*M` bytes for input/output counts N/M | Includes actual authorized prevouts, scripts, amounts, all outputs, chain and fixed suite/mode |
| Transaction id / full hash | Canonical normal id omits signature scripts/resource fields as specified; full hash includes actual witness and some resource fields | Same txid does **not** mean same witness, full hash or authorization path |
| Mempool policy | Class-aware witness bounds/finite shape, separate compute, transient and storage mass | A valid crypto signature may still fail normal relay/admission; don't globally widen legacy classes |
| Deployment | `pq-devnet-1` controlled native Linux x86_64 candidate | Doesn't certify all platforms, public hardware mining or actual mainnet numbers |

**Security insight from [IETF RFC 9958 §10.4](https://www.rfc-editor.org/rfc/rfc9958.html):** ML-DSA already hashes internally; externally hash-then-sign can reintroduce simple collision dependence. Preserve **Pure full-message ML-DSA** unless an independently reviewed new protocol version actually needs HashML-DSA. A dev convenience such as `sign(SHA256(tx_bytes))` would change security assumptions, transaction binding and test vectors.

**Required negative fields:** wrong Chain ID, genesis/profile, suite, version, sighash mode, unsupported input/output count, malformed witness, unpopulated/altered prevout, wrong amount/script/coinbase maturity, changed recipient/change/fee, native/unknown subnetwork, wrong origin class, unknown signature opcode or key. The same candidate bytes must be constructed by one C-owned source and consumed by W/N/S; no duplicate local canonical serializers.

## 2. The money-path eligibility trap after selected Kaspa upstream sync

Kaspa's [KIP-17](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0017.md) adds scripting introspection and complex byte/hash operations. [KIP-20](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0020.md) binds a covenant lineage id to UTXO creation/continuation but **requires correctly designed scripts** to constrain the successor. [KIP-24 draft](https://github.com/kaspanet/kips/pull/41) has **transaction v1**: per-input compute budget, optional covenant binding, BLAKE3 payload/rest `txid` hashing, and user-lane subnetwork, each with distinct canonical txid/full hash/signature hash treatment. [KIP-25 draft](https://github.com/kaspanet/kips/pull/42) prices general VM work using script units. [KIP-21](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0021.md) is a **separate application sequencing commitment**, not an authenticated UTXO-set root.

**Availability of these code paths in inherited Rust does NOT mean they are approved monetary classes in Qaspa `pq-devnet-1`.** The strict-PQ implementation must reject unsupported classical secp256k1, Schnorr, ECDSA, generic P2SH, arbitrary covenant, unknown future script version, txv1 or ZK-only spend authority at the **actual creation, coinbase and spend consensus validators**. Rejection in the mempool alone cannot prove chain-level exclusion. This is **a review/test question**, not a claim a bypass has already been found.

**No blanket sync rollback needed:** #29 already has a selected PORT/ADAPT remit. C can keep new source in the repository while prohibiting an unsupported B monetary path at the relevant validator. A generic VM/txv1 framework is unnecessary until a future explicit application contract is approved.

## 3. Why "proof of PQ signature" isn't necessarily PQ spending authorization

There are two distinct invalid-proof categories:

**A. Valid proof, wrong statement:** a ZK guest proves a signature valid on a fixed off-chain message, but no on-chain check binds the journal, signer, **actual prevouts/recipient/amounts** and Chain ID to the live spending transaction. A relayer might mutate outputs while retaining a valid proof of some other statement. [KaspaKii historical PQ ZK benchmark](https://github.com/KaspaKii/kaspa-pq-zk-bench/tree/388de9cc8cdcf4db419dec871913bdc21635f882) is explicitly a proving benchmark; [third-party source inspection](https://github.com/olafweller/kaspa-privacy-initiative/blob/main/research/kaspa-post-quantum-experiments.md) identifies this missing transaction-specific authorizing binding.

**B. Invalid proof, accepted anyway:** verifier circuit or underlying pairing security fails. [RISC Zero GHSA-g6qg-9j8p-7j87 (11 Nov 2026)](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87) documents a critical claim-digest substitution vulnerability fixed in `risc0-zkvm 3.1.0` and `risc0-groth16 3.0.6`, requiring new circuits/keys/receipts. The later [Kaspa PR #1176](https://github.com/kaspanet/rusty-kaspa/pull/1176) updates its RISC Zero Groth16 **SDK**, while **preserving the unsound prior native STARK tag 0x21 consensus verifier for compatibility**, deprecated for new applications. It **does not** make the old native-STARK proof path newly safe. Separately, the [Ethereum Foundation 6 Dec BN254 warning](https://blog.ethereum.org/en/2026/12/06/bn254-security-warning) states that BN254 should be treated as insecure even against classical attackers, affecting applications relying on BN254 proofs; it **does not imply normal Qaspa ML-DSA transfers are affected**.

Kaspa's generic BN254 Groth16 tag `0x20` does **not** share the exact RISC Zero GHSA failure by definition, but it is neither post-quantum nor safe to advertise as a reviewed PQ payment authority. A signed NIST PQ key inside a BN254 proof is not a quantum-secure authorization if the verifier accepts forged claims.

**Recommendation for B:** native ML-DSA verification and minimal strict output class; explicit exclusions and tests for inherited ZK/VM paths. A new ZK verifier would require a separate **activated, reviewed, versioned** protocol and genuine spend-binding proof. Neither an op-code patch nor a new npm/Rust SDK version constitutes a consensus security migration.

## 4. Complete transaction resource comparison, not marketing based on signatures

Qaspa's **candidate metered-size** function for N inputs and M outputs is:

`S(N,M) = 94 + 3,791*N + 50*M` bytes, where the same profile currently applies a transient mass factor of **four** to metered size. This is **not the actual network frame length, block bytes or consensus running time**. Compute and storage mass are separate; the charge is the maximum applicable dimension as specified by the candidate.

| Inputs | Outputs | Metered size | Transient mass (= 4*S) | Qualifying question |
|---:|---:|---:|---:|---|
| 1 | 1 | **3,935** | **15,740** | Single recipient; signature CPU and fee, dust handling |
| 1 | 2 | **3,985** | **15,940** | Ordinary send + change |
| 2 | 2 | **7,776** | **31,104** | Consolidation; exact prevout and multiple signatures |
| 6 | 2 | **22,940** | **91,760** | Near the current 100,000-mass per-tx dimension bound; several reward UTXOs |
| 7 | 2 | **26,731** | **106,924** | Exceeds that candidate dimension, and 7 inputs already violates supported shape |

A **hypothetical** 10 BPS chain with 50 one-input/two-output payments per block processes `50*10*3985 = 1,992,500 metered bytes/s`, before any P2P fanout, DB/index, framing, reorg, actual ML-DSA verification or physical ASIC; **not a 500 TPS/bandwidth result**. Even if mass admits that arithmetic, CPU/propagation/UTXO I/O can be the practical bound. Do **not** label results from an isolated script VM as full BlockDAG E2E.

Kaspa [KOC1 custom OTS](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/measurements.md) shows **2,080 B raw signature** yet **8,711 B full script**, **178,511 VM units** and **35,992 transient mass** in a pinned local fixture; [KOC2](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/receive-vault.md) introduces long-lived vault state and fee sponsorship. [kaspa-pqv](https://github.com/aglov413/kaspa-pqv/blob/960d6ed24b8babe08f67d547ad3d3a2ab4121fe8/README.md) reports LMS ~24,891 tx bytes and stateless SLH-DSA-SHA2-128s ~97,473 bytes with expensive verifier scripts. These different figures must be normalized by *whole spend shape, reference node, block limit, fee schedule and runtime environment* before cross-project ranking.

## 5. The subtle "no RBF in MVP" versus large-PQ coin management trade-off

The B wallet goal explicitly excludes **new client RBF, automatic fee bump and on-chain abandon**. That is not a bug: simpler durable exact-byte retry preserves user consent under ambiguous broadcast and avoids creating a second authorizing transaction inadvertently. But it does create an operating limitation for 3,739-byte witnesses and a maximum of six spend inputs.

**Potential user-facing consequences:**
- If a wallet receives many mining reward UTXOs, it may need **multiple separate ordinary transactions** to spend the total balance; a "send all" to one transaction may be impossible under the current shape.
- A fee spike while a transaction is pending cannot be automatically fixed by mutating the same signed operation under `ALL`. A newly approved future payment must never reuse previously reserved funds without reconciliation.
- High frequency of fresh change destinations consumes backup-covered keys, interacting with the W key inventory cap and retention.
- If the pool/faucet pays numerous small UTXOs, dust/fees and consolidation cost may dominate user value; this is a pool payment design question, not a reason to loosen all B mass limits.

**Smallest safe preparation:** model reward/payment UTXO count, fee quote, dust and input cap at the actual selected development parameter set; return an **explicit actionable unsupported-shape error** before reserving inputs. Don't silently split a confirmed payment into several separate spends; that requires fresh user consent and operation-journal semantics. H3/H4 should test a normal covered payout and supported 1/2/6 inputs; an unsupported 7-input edge test must fail cleanly. Measure fee and throughput before considering an optional future explicit consolidation UX.

Options to examine **later**: (a) bounded explicit multi-tx user-confirmed consolidation under W, (b) pool payout batching/thresholds, (c) fee sponsorship and KOC2 intent, (d) class-specific mass calibration if actual safe hardware supports it. None is an approved B runtime expansion merely by listing it.

## 6. Cost model must price *invalid* cryptography and multi-node reality

A valid ML-DSA signature in isolation may be cheap compared with malformed signatures constructed to maximize parser/decode/verification work before rejection. Every resource rule must specify **where** an invalid transaction is rejected before expensive work, not just what happens to a correct input.

Measure under a pinned real runner and selected profile:
1. **Parser boundaries:** 3,739 exactly, 3,738/3,740, oversized script/witness, wrong suite/output, huge malformed stack, wrong pubkey commitment, 1/2/6/7 inputs and zero/unsupported outputs.
2. **Cryptographic cost:** valid/invalid ML-DSA p50/p95/p99, wrong-key, RNG error on signer, repeated verification cache/no-cache, actual message length, CPU architecture/compiler optimization.
3. **Consistency:** C signer mass/fee vs N consensus VM and relay/standardness vs W user quote/confirm; same signed bytes and outpoints for every comparison.
4. **DAG:** selected-parent change, accepted/removed/reaccepted money, blue/red reward attribution and parent-owned coinbase output, immature/mature spend, virtual UTXO selection.
5. **Network:** actual peer framing, block inclusion and propagation under 10 BPS, mempool backpressure, number of messages/byte fanout, cold storage, DB reads/writes, restart and 1/100/1000 reorg.
6. **Services:** same accepted outpoints/sompi in node→PostgreSQL→Go API→Python Socket.IO→React Explorer, explicit partial-history/lag and wrong-chain failover; rendered decimal values never traverse unsafe JS floating-point.
7. **Wallet:** backup-covered key allocation, original signed byte journal, interrupted submit, clean restore, late payment, key inventory exhausted. A green S disposable-key money E2E alone is not covered W H4.
8. **Cost reporting:** separate actual wire bytes, metered size, transient/storage/compute mass, fee, node CPU time and unique UTXO live-set delta. A “TPS” denominator must state where it came from; no extrapolation from signature size or one test fixture.

**No unbounded stress in general CI:** use a bounded reproducible research/qualification profile, record CPU/RAM/seed/dataset/run count and p99 methodology, then integrate the necessary focused guards into existing C/N tests. Queued or skipped workflows are not test PASS. Don't create a new benchmarking platform merely to generate a release plot.

## 7. Cryptographic and protocol alternatives worth tracking but not importing

| Proposed feature | Useful capability | New security/protocol/compatibility price | Current decision |
|---|---|---|---|
| KIP-17 introspection + hash ops | Hash-based script wallets, covenants | Arbitrary script validation, unbounded inputs, byte and CPU metering, script malleability, version rules | Existing upstream sync only; not B money authority |
| KIP-20 covenant IDs | Stable state lineage under controlled output continuation | Singleton state and proper script continuation; authorizing input constraints; not proof of PQ signature | Future separate feature |
| KIP-24 v1 tx | New hash/fee fields, payload proof, v1 covenant outputs | Different txid/full-hash/sighash/compute budgets; API/index/wallet compatibility and strict B money-class risks | Qaspa B remains txv0 |
| KIP-25 script units | General VM pricing for hashes and ZK ops | More complex consensus metering; cannot inherit parameter constants without own benchmarks | Consider only if generic scripting approved |
| New native OTS opcode | Could compress/accelerate bespoke KOC1 spend | Requires OTS audit, consensus opcode, key-use recovery, a second wallet class | No for B |
| KOC2 sponsor intent | Fee sponsors and stable vault receive | New signed consent rules, replay/nonce, amount/debit cap, conflict/reorg state | Post-B research |
| Long-lived static receive | Easy public address/donation links | Privacy linkage, competing deposits, service availability or extra covenant state | Later UX research, not first A |
| PQ ZK proof verifier | Off-chain computation with succinct verification | Soundness, independent verifier key/activation, quantum assumption and exact spend binding | No B money dependency |
| Generic light-client proofs | Authenticated query from untrusted source | Merkle/UTXO root, proof distribution, reorg/witness freshness, node storage model | Separate RQ-01/10 research |

C must preserve a **single allowed monetary type/claim table** in actual consensus and a canonical corpus shared with W/N/S. A later suite or future v1 tx must be activated under a new reviewed protocol, never interpreted as automatically valid because the Rust enum acquired a variant.

## 8. The B→A upgrade invariants that prevent expensive future refactoring

The first A introduces only *wallet-service invoice issuance/delivery/metadata/scan* over B's already supported compact output class. Existing B binaries should validate incoming A payments without an opcode, transaction version, new digest or arbitrary KEM ciphertext. The wallet must continue recognizing old B ownership and backups; A-only metadata may be separately recoverable/lost as stated. Services see the same class and value even if wallet client labels a destination as an invoice. No forced reindex, token swap, mandatory account migration or miner upgrade.

**Before final B format freeze**, C/N must know:
- immutable Chain ID, genesis commitment and protocol/suite/output versions;
- exact canonical pubkey commitment size/hash and address encoding;
- signed-message field map, Pure ML-DSA context/hedged RNG and supported modes;
- strict allowed monetary classes at creation and spending; no classical/unsound ZK fallthrough;
- deterministic mass/witness limits, class-aware relay rules and resource calibration plan;
- external client IDs/outpoints and full-hash/witness differences;
- which claims state-root and pruned-sync security actually support;
- a version/activation path that **keeps already released B outputs spendable**.

**Before final Wallet backup/public user claim**, W must know the material kind, batch coverage, verified off-device copy, key inventory lifetime/capacity and safe upgrade/migration policy. S's accepted-state indexes must not depend on future root algorithm internals. N's reward ledger must not infer all payouts from the current miner's address. All of this can be specified in existing Phase 0–3 and `docs/product/execution` artifacts, with no new generic registry.

## 9. Highest-value acceptance scenarios to add only in owning packages

| Priority | Test / property | Owner / scope | What is deliberately not required |
|---|---|---|---|
| **Critical** | Strict PQ-only B creation/coinbase/spend negative matrix across legacy/unknown/v1/P2SH/covenant/zk classes | C P0-04/P1-01 with Sync source | Full KIP-17/20/24/25 reimplementation or new script engine |
| **Critical** | Original fully signed bytes persist before first W broadcast; timeout/unknown/reorg/restore never auto-re-signs a second payment | W P1-05/H4 | New RBF/fee sponsor |
| **Critical** | Covered wallet key from W H2 → N accepted/mature reward H3 → W clean backup restore/spend H4 | W+N+C | Manual UTXO injection or disposable-key test labeled covered |
| **Critical** | UTXO commitment root/snapshot/reorg proof under actual selected scheme before full-PQ-state security claim | C+N RQ-01/D19/R21, public G0/G7 | Mandatory new accumulator in current Core #33 |
| **High** | 1,2,6 input valid; 7 input over policy refused with no half-committed wallet operation | C+W+N D06/D18 | Automatic transaction splitting |
| **High** | p99 invalid-witness CPU/mass and sustained 10-BPS multi-node relay with honest fee/throughput report | C+N, measured release | Artificially copied Kaspa KIP25 prices |
| **High** | Accepted/removed/reaccepted and incomplete-history appear distinctly in Indexer/API/Explorer | S #35, P3-01–05 | Wallet private keys or separate PQ proof store in SQL |
| **Later A** | Invoice issue-pay/scan/restored-late-pay and B unchanged-binary compatibility | W/S Stage A, D16 | Consensus/relay/miner changes for first A |

**Source notice:** the Ethereum Foundation's 6 December BN254 warning and RISC Zero's November GHSA are **current safety inputs** for any future proof-enabled B money class. They are not evidence that normal direct ML-DSA Qaspa transfers are vulnerable. Treat the Kaspa developers' “January PQ ready” comment as a research/aspiration signal, not a verified activation or instruction to rush unaudited code.

**Conclusion:** keep the native direct-ML-DSA, class-restricted, complete-message signing path as the B implementation direction. The most valuable technical refinements are cross-component negative validation, provably original signed operation recovery, honest resource calibration and strict proof/security-claim boundaries. These fit existing package ownership and do not require generic protocol refactoring.
