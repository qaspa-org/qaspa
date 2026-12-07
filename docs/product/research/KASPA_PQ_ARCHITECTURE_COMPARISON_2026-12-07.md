# Kaspa → Qaspa post-quantum architecture decision study (7 December 2026)

**State:** independent **research / design options**, NOT an accepted new protocol, accepted release gate, measured implementation, cryptographic audit, or permission to rewrite active PRs. **Decision owner:** Qaspa product/consensus owner; **implementers:** existing C (crypto/consensus), N (network/mining), W (wallet) and S (services) lanes. **Scope:** Qaspa transparent Stage B followed by wallet/service-only Stage A on the **same released B consensus**. No additional package, protocol suite, VM, database, service or automatic mainnet activation is authorized here.

**Follow-on research:** [Deeper source review, new Kaspa SLH/LMS/XMSS/ZK evidence, actual spend-vs-signature costs, NIST restrictions, wallet derivation alternatives and RQ-13/RQ-14](KASPA_PQ_DEEP_TRADEOFFS_2026-12-07.md). This original comparison remains the RQ-01–RQ-12 baseline; the second pass is complementary, not an adopted new protocol.

**Why this exists.** The Kaspa PQ research of 2–6 December proposes a hash-queue UTXO commitment and hash-based one-time-signature vaults. These address *different* problems. Qaspa's ML-DSA payment authorization does **not** imply its inherited MuHash UTXO commitment is quantum-resistant. Conversely, a hidden secp256k1 key or an OTS demo is **not** a full post-quantum payment protocol. Compare each assumption independently before choosing code.

**Source snapshots (verify current heads before implementation; a proposal is not deployed source):**

| Code/design | Inspected reference and role |
|---|---|
| Qaspa default branch | `a306bbc0cf11716c99c99d6bceb938d136a7d2e0`; [consensus UTXO MuHash](https://github.com/qaspa-org/qaspa/blob/a306bbc0cf11716c99c99d6bceb938d136a7d2e0/consensus/core/src/muhash.rs); [MVP](../QASPA_MVP.md) |
| Qaspa upstream intake | [#29](https://github.com/qaspa-org/qaspa/pull/29), inspected `774324f2aaebb924cd5dbd21e2ca9ae56394dc4d`; separate upstream sync owner, not equivalent to Kaspa's latest PQ research |
| Qaspa compact payment foundation | [#33](https://github.com/qaspa-org/qaspa/pull/33), inspected `57c66ee68d3c1d621a5f494a6662e866ea068538`; [candidate bytes](https://github.com/qaspa-org/qaspa/blob/57c66ee68d3c1d621a5f494a6662e866ea068538/docs/protocol/PQ_PAYMENT_V1.md), [payment signer](https://github.com/qaspa-org/qaspa/blob/57c66ee68d3c1d621a5f494a6662e866ea068538/crypto/mldsa/src/payment.rs), [wallet signing tests](https://github.com/qaspa-org/qaspa/blob/57c66ee68d3c1d621a5f494a6662e866ea068538/wallet/core/tests/pq_payment.rs) |
| Mining/identity | [#34](https://github.com/qaspa-org/qaspa/pull/34), inspected `65fbbaa435b736b1df3062d0dae50ff563671f41`; real software mining/reorg and profile binding are distinct from covered-key wallet H2–H4 and ASIC |
| Indexer/API/browser | [#35](https://github.com/qaspa-org/qaspa/pull/35), inspected `8637f763899b853029ea18fe6721ba1af44c185c`; distinguish accepted UTXO facts from observed blocks and incomplete history |
| Older invoice PoC | [#19](https://github.com/qaspa-org/qaspa/pull/19), inspected `b213c2e8b054aa73ff872b1a0c6f31ae9bffc11b`; its older Genesis-v1/37-byte-v0-script proposal is **not** the #33 candidate or the accepted B→A sequence |
| Kaspa Rust consensus | `kaspanet/rusty-kaspa` master `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`; [MuHash equivalent](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/core/src/muhash.rs); this is not a merged hash-queue implementation |
| Kaspa OTS/KOC1/KOC2 | [research repository](https://github.com/michaelsutton/kaspa-ots-chain/tree/1ceab424d3b043d75af72eef5429f450ce8931d1), examined revision `1ceab424d3b043d75af72eef5429f450ce8931d1`; [cryptographic argument](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/cryptography.md), [wallet journal](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/wallet.md), [KOC2](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/receive-vault.md), [measured scripts](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/measurements.md) |
| Kaspa proposed UTXO replacement | [Ori Newman hash-queue design, 6 December](https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0) — design note, not integrated code or independently audited |
| Kaspa script and state proposals | [KIP-17](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0017.md), [KIP-20 covenant IDs](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0020.md), [KIP-21 lane sequencing](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0021.md) |
| Kaspa *different* transaction/resource designs | [KIP-24 transaction v1 draft](https://github.com/kaspanet/kips/pull/41), [KIP-25 compute budget draft](https://github.com/kaspanet/kips/pull/42), [KIP-22 hidden classical key draft](https://github.com/kaspanet/kips/pull/48), [P2MR alternative draft](https://github.com/kaspanet/kips/pull/37); proposal PR state is not adoption evidence |
| Cryptographic standards | [NIST FIPS 204 ML-DSA](https://csrc.nist.gov/pubs/fips/204/final), [NIST FIPS 205 SLH-DSA](https://csrc.nist.gov/pubs/fips/205/final), [NIST stateful HBS guidance](https://csrc.nist.gov/pubs/sp/800/208/final), [RFC 10033 stateful signature backup](https://www.rfc-editor.org/rfc/rfc10033), [LtHash cryptanalysis (2026/2083)](https://eprint.iacr.org/2026/2083), [RFC 7693 BLAKE2](https://www.rfc-editor.org/rfc/rfc7693) |

**Method and rating:** compare **security assumptions, protocol invariants, code surface, UX, operational recovery, scaling and extensibility as designs**. Exclude deployment state, users, CI queue and PR merge status from design ratings. `C` complexity is 1–10 (10 hardest); `P` practicality is 1–10 (10 most practical for Qaspa B/A); `confidence` is how certain the *estimate* is, not a scheme's security category. LOC ranges below are **incremental estimated handwritten production + dedicated tests** from the selected baseline, **not** measured diffs, not project totals, and must **not be summed** where alternatives or shared work overlap. Existing #29/#33/#34/#35 contributions are excluded unless explicitly noted. No schedule, budget or benchmark is inferred from LOC.

## 1. Executive architectural verdict and status

- **Retain:** Stage B strict PQ-only payments/rewards, one canonical compact commitment output, FIPS 204 ML-DSA-44 candidate, full context/chain-bound authorization, randomized hedged signing with fail-closed RNG, independent random covered-key wallet inventory, atomic prepare-before-broadcast, actual shared consensus mass model, Stage A invoice-only receiver unlinkability with unchanged B consensus.
- **Research urgently before a public claim of "fully post-quantum L1":** inherited MuHash UTXO commitment, its role in historical/pruning validation, and what exact protection the replacement must provide. Qaspa has a fresh-genesis advantage **but no free security proof**.
- **Study, do not automatically adopt:** Kaspa hash queue, P2SH one-time covenant vault, KOC2 partial authorization/fee sponsorship, generic `OpHashChain`, transaction-v1 compute-budget semantics, native SLH-DSA, stable receive identity, ZK sequencing lanes.
- **Correct the source hierarchy:** #19's original v0 37-byte opcode script and Genesis invoice text conflict with #33's ScriptPublicKey version 1 / 32-byte commitment and owner-approved **B first, A later**. #19 remains useful for threat model/VM PoC; its on-wire proposal is **superseded unless C explicitly reopens the shared B contract**. Future A cannot add a new monetary output type/opcode without leaving the approved wallet/service-only scope.
- **Do not smuggle new scope:** R&D is a bounded **P0/D19/P0-15 and existing G0 risk-review input**, not an extra workstream automatically blocking unrelated W/N/S development. A resolution must be recorded with a chosen threat model, implementation owner and tests, not just this analysis.

| Topic | Qaspa vs Kaspa design observation | Provisional choice | Status |
|---|---|---|---|
| Payment signatures | Qaspa standardized reusable ML-DSA vs Kaspa bespoke stateful OTS | Keep ML-DSA-44 candidate; benchmark and review category target | **Retain B**, RQ-02 |
| UTXO state proof | Both inherited MuHash; Kaspa proposed history-dependent hash queue | Decide among hash-only alternatives before full-PQ L1 claim | **RQ-01 critical** |
| Output encoding | Qaspa 32-byte dedicated script v1 vs Kaspa P2SH vault and hidden classical P2PKH | Keep explicit restrictive B class; reconcile #19 document | **RQ-03** |
| Ordinary payment authorization | Qaspa signs full input+output context vs Kaspa KOC2 signs bounded payment intent | Full-context B is clearer; sponsor is separate upgrade | **RQ-05 defer** |
| Wallet recovery | Qaspa covered independent keys vs Kaspa OTS one-use irreversible journal | Preserve Qaspa; borrow lost-ack/failure scenarios, not OTS invariants | **RQ-06** |
| Receive UX | Qaspa fresh private invoices vs Kaspa public long-lived covenant ID | Keep A; explore authenticated invoice service later | **RQ-04 defer** |
| Resource accounting | Qaspa per-class PQ VM+mass vs Kaspa KIP-25 generic execution units | Measure on one hardware/profile; no global VM rewrite | **RQ-07** |
| Protocol evolution | Qaspa B v0 tx + native script v1 vs Kaspa KIP-24 txv1 | Keep separate versions and unknown-version rejection | **RQ-08** |

## 2. RQ-01 — what actually replaces MuHash? (highest-priority research)

**Finding:** `consensus/core/src/muhash.rs` is an adapter to `kaspa_muhash::MuHash`, both on current master and #33. MuHash's algebraic multiset construction is not a hash-only post-quantum security assumption. It supports **order-independent** set fingerprints; correct UTXO state also involves contextual validation, DAG acceptance, pruning-point sync, block header commitments and source trust. No claim that quantum hardware can currently forge Qaspa history is made here.

**Kaspa hash-queue design as written:** append `+x` on creation, append `−x` on spend, process up to six head events per spend, rotate still-live `+x` to tail; commit `Hroot(head || u64(queue_len) || tail)`. Claims queue size at most `2N+2` where `N` = live UTXOs; operations are bounded per spend. Order of net removals then net additions sorted by outpoint and selected-parent lineage is consensus-critical. The proposal requires two materialized queues, reorg journals stored atomically with UTXO changes, and hash-chain batch opening newest-first. It explicitly states **equal sets after different histories can have different roots**. Proposed alternative paging permits parallel hash work but changes on-wire roots again; do not treat optimizations as format-neutral.

| Candidate | Merits | Serious trade-offs / failure modes | Incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|---|
| **H0: keep MuHash** | No new hot-path costs; same-set order independence; minimal code | Cannot honestly claim the UTXO commitment inherits the chosen PQ security target; need a scoped independent security argument if retained | 0 / 150–400 threat-model & regression only | 2 / **3** / 8 |
| **H1: hash queue (Kaspa proposal)** | Hash-only; amortized bounded event processing; bounded size claim; streaming newest-first opening; no per-leaf tree updates | History-dependent root; additional durable queue/journal; arbitrary reorg/pruning changes replay correctness; full authenticated snapshot sizes O(N); nonstandard collision/preimage composition needs audit; batch/page variants change root | **2,500–5,500 / 1,800–3,500** | 9 / **7** / 4 |
| **H2: canonical sparse Merkle trie/tree over outpoints** | Root a function of **current set**, order independent; direct membership/nonmembership proofs; established verification patterns | Path update O(key bits), storage I/O, node garbage collection, pruning; full rebuild/rescan and DAG reorg expense; not automatically small or fast | **3,500–7,500 / 2,000–4,000** | 8 / **7** / 4 |
| **H3: partitioned/bucketed canonical hash-tree** | Per-bucket parallelism, bounded local changes, parallel sync; root may remain set-canonical if bucket assignment/order canonical | Bucket rebalance/skew, multi-bucket block updates, proofs/root commit, compaction; subtrees still require deterministic ordering; more format choices | **3,000–6,500 / 2,000–3,500** | 8 / **7** / 4 |
| **H4: dual commit (MuHash + independent hash-only state commitment)** | Incremental confidence transition and divergence diagnostics | Stores/verifies two schemes; block-header/consensus changes; cryptographic protection only as strong as the *independent* valid hash-only commitment; does **not** avoid implementing H1/H2/H3 | **H1/H2/H3 + 400–1,000 / 500–1,200** | 9 / **4** / 4 |
| **H5: lattice LtHash or revised algebraic accumulator** | Commutative incremental set semantics and possible fast updates | Parameter-specific PQ security uncertain; emerging cryptanalysis, large parameters and implementation/audit burden; do not silently assume "lattice = secure" | **2,500–6,500 / 1,500–3,500** before a qualified primitive | 10 / **3** / 2 |

**Competing invariants to test (non-negotiable):**
1. Both independent nodes deterministically derive the same commitment from the **same accepted state transition history**, including valid Kaspa selected-parent, mergeset and red/blue treatment. Separately test **same final set from different valid histories**; H1 intentionally need not match, H2/H3 must match.
2. Repeat after blocks with multiple creates/spends, zero deltas, same-block create/spend where legal, conflicting arrivals, selected-parent change, red/blue mergeset acceptance, deep reorg, pruning-point advancement, restart, corrupted journal and aborted atomic DB writes.
3. During snapshot import, pin an **already authenticated/accepted header or trust checkpoint** before verifying a root opening; don't turn a peer-provided digest into trust. Reject duplicate outpoints, inconsistent `+/-` ordering, malformed record lengths and missing bodies, replayed/truncated/oversized batches. Peer failover must retain an authenticated boundary.
4. Verify root, UTXO full-set equality and accounting using an **independent set oracle** for every checkpoint. Merely recomputing the same flawed accumulator twice proves nothing.
5. Measure 10k / 100k / 1m live UTXOs, hot/cold skew, create/spend/reorg ratios, newest-first snapshot, full rebuild, rollback depth, peak memory, DB writes/reads, bytes transferred, proof bytes/CPU and crash recovery. Same dataset, node/runtime/hardware and release build; not a synthetic microbenchmark alone.
6. Security argument must specify what *historical* MuHash header fields remain authoritative after activation (Kaspa migration issue), whether new Qaspa genesis can start with the new commitment directly, expected trusted root anchoring and cryptographic target under Grover/collision algorithms. These are **not** interchangeable questions.

**Source trap:** [KIP-21](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0021.md) commits **application-lane sequencing**, not the global live UTXO set. Its sparse tree may inspire data structures, but replacing MuHash with "KIP-21" is a category error. Similarly, merely changing BLAKE2b to BLAKE3 does not replace an algebraic MuHash commitment.

**H5 security reference:** [Ding et al. (2026/2083)](https://eprint.iacr.org/2026/2083) estimate substantially cheaper collision attacks on *specific LtHash16 parameters* than earlier assessments. This does **not** prove that every lattice accumulator is broken; it rules out adopting LtHash16 without independent parameter analysis.

**Smallest next artifact:** C/N research note plus a disposable differential model for H1/H2/H3 (approx. **350–900 LOC tests/model**, no consensus writes) and measured scenarios. Record threat property, selected candidate, rejection rationale and proposed consensus patch size at D19/P0-15. Do not add the real accumulator code in this documentation-only task.

## 3. RQ-02 — ML-DSA versus OTS, SLH-DSA and multi-suite agility

| Candidate | Signature / public key (bytes, reference sizes) | Security and wallet consequences | New incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|---|
| **S0: ML-DSA-44 B candidate** | **2,420 / 1,312**; #33 32-byte hash output, 3,739-byte witness including key and framing | Standard FIPS 204 category 2; stateless reuse of signing key; review dependency, OS entropy, constant-time/side channels; exact protected-key commitment | **0** beyond existing #33; measurement **150–350 / 250–600** | 5 / **9** / 8 |
| **S1: ML-DSA-65 only** | **3,309 / 1,952**; witness > current B per-item/script limits | FIPS 204 category 3, larger bandwidth/storage/compute; requires new consensus caps, resource mass, vector, wallet and miner tests | **500–1,300 / 700–1,600** plus affected ecosystem estimates | 7 / **6** / 5 |
| **S2: ML-DSA-44 + 65 active together** | Two supported formats and versions | Compatibility and agility, but larger attack surface and fee/resource branches; cannot treat unknown suite as valid | **900–2,300 / 1,000–2,100** | 8 / **5** / 4 |
| **S3: Kaspa KOC1/KOC2 hash-based OTS vault** | **2,080** primitive signature **plus** script/guard; KOC1 measured full input script **8,711** bytes | Hash assumptions, but bespoke security proof; one signature per key/epoch, durable no-rollback history, one live writer, unbounded key-rotation and identity continuity risk | **4,500–9,000 / 3,000–6,000** (native signer, scripts, covenant and wallet/test integration); dependencies may increase | 10 / **4** / 3 |
| **S4: FIPS 205 SLH-DSA-128s** | **7,856 / 32**; other variants have very different sizes | Standard stateless hash-based signature; multiple KB extra on chain, benchmark needed for throughput/admission; requires new suite/output rules | **900–2,500 / 1,000–2,200** plus network/indexer/wallet compatibility | 8 / **5** / 4 |
| **S5: reserve *future* suite/version allocation, without second active verifier** | No additional B witness | Preserves a documented upgrade path without new cryptography or weak fallback. Later hard fork still necessary if consensus semantics change | **100–350 docs/vectors / 150–350 tests** | 3 / **9** / 7 |

Kaspa's authors describe the OTS construction in `docs/cryptography.md` with a conditional security reduction. **It is not a NIST-approved deployment primitive**, and its authors note AI review but no independent human cryptographic audit. Their wallet journal needs uncloneable/nonrolled-back local storage; an old snapshot can expose a reused OTS key. Qaspa ML-DSA can sign again safely **cryptographically**, but **wallet monetary intent and exposure still require** durable records and the original signed bytes before first broadcast. These are separate correctness layers.

**Research questions:** Is FIPS category 2 enough for the product's declared lifetime and attacker model? What does the existing 32-byte public-key commitment guarantee under chosen-target, chosen-key collision and multiple-target quantum search? Is the chosen 32-byte commitment length appropriate for our security statement, given that a longer digest may exceed 90-char Bech32m and change address/output format? Should exceptional cold custody ever need an SLH-DSA suite? Does any native OTS verifier beat ML-DSA in *full node cost per verified block* after counting script, I/O and recovery? Do not substitute primitive signature size for transaction size, nor claim NIST category from a whole script/output construction.

**Current position:** no re-opening of S0 without owner security target and actual measurements. **Do not activate** S1–S4 in Genesis as speculative insurance. D03/D05/D19 own the decision; independent crypto review required for any changed consensus crypto.

## 4. RQ-03 — compact output, script version, P2SH/P2MR and #19 conflict

| Format | Meaning and trade-off | Incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|
| **O0: #33 native ScriptPublicKey v1 + exactly 32-byte commitment** | Explicit restricted B monetary class, small outputs, direct ML-DSA verification, chain-bound message; easy consensus rejection of classical/unknown classes; requires B script-v1 handling across consumers | **Already in #33**; extra reconciliation **0–120 / 150–350** | 5 / **9** / 8 |
| **O1: #19 legacy proposed v0 37-byte hash+new opcode** | Reuses script VM semantics; cheaper conceptual reuse of generic script path, but new opcode allocation and comprehensive *consensus* eligibility proof; **conflicts with #33 candidate** and #19's old Genesis-A sequencing | **350–900 / 500–1,000** to replace O0; larger regression blast radius | 7 / **5** / 7 |
| **O2: generic P2SH of arbitrary script** | Can wrap KOC2/KIP-17 covenant logic and hide key; flexible | Strict PQ-only network must not silently allow arbitrary ECC fallback; script redemption huge; opt-in attack surface | **600–1,400 / 700–1,500** plus covenant implementation | 9 / **3 for B** / 6 |
| **O3: P2MR/MAST** | Hides unused spending branches and key-path exposure, supports elaborate recovery policy | New tree/root/leaf/version consensus and proof, not itself PQ auth; branch policies may contain classical keys | **1,200–2,800 / 1,000–2,200** | 9 / **4 for B** / 4 |

Kaspa's **KIP-22 P2PKH/P2SH** hides *classical* secp256k1 public keys **until spend**; then Shor vulnerability remains. It does not make secp256k1 signatures PQ. **P2MR** conceals unused branches, not their actual signature algorithms. Qaspa O0 already hides the ML-DSA public key in an output, then reveals it at spending. No need to copy P2PKH/P2MR merely to recover the same property.

**Do now:** mark #19's script-v0/v1 and "Genesis invoice" claims as historical candidate; cite #33 `PQ_PAYMENT_V1.md` as provisional source of bytes, not a final audited freeze. When #19 is reconciled, preserve the VM PoC as evidence **only of legacy opcode behavior**, and adjust the A invoice plan to reuse O0 without new script/consensus rules. C owns the actual candidate acceptance; this research document **cannot alter** protocol vectors or code.

## 5. RQ-04 — receiving funds, privacy, static IDs and invoice discovery

| Design | Good for | Trade-offs | Incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|---|
| **R0: Qaspa Stage A private one-time invoice over B output** | Transparent payments, receiver unlinkability against chain-only observers subject to stated conditions, **unchanged B node/relay** | Payer needs private invoice; sender knows recipient; reuse/coins co-spending/RPC timing link funds; endpoint and wallet metadata matter | **Existing P4: 1,860–4,050 total mixed LOC**; do not add again | 5 / **9 for A** / 8 |
| **R1: Kaspa KOC2 constant covenant ID + replaceable OTS guard** | A durable public destination, receiving while owner rotates signing key, sponsored fees | Single shared stateful vault outpoint, concurrent deposits/races, rollover, replay and irreversible OTS reservations; covenant ID commits lineage but does not automatically authenticate customer identity | **4,000–9,000 / 3,000–6,000** with new consensus/script capabilities | 10 / **3 for B/A** / 3 |
| **R2: stable user identity + authenticated off-chain fresh invoice endpoint** | Reusable QR/payment handle while on-chain destinations remain one-time B outputs | Online availability, authenticated directory/contact binding, invoice substitution, logging/metadata privacy, DoS, offline issuance; no new consensus if clients verify invoice properly | **800–2,000 / 800–1,800** service/wallet tests, not mandatory MVP | 6 / **7 later** / 5 |
| **R3: preprinted bounded covered invoices / offline QR batch** | Offline receiving without a live service or shared vault | Inventory exhaustion, private distribution, duplicate invoicing and stale backup handling; wallet scan still needed | **300–800 / 400–1,000** beyond selected A UI | 4 / **8 later** / 5 |
| **R4: ML-KEM discovery note / reusable payment code** | Noninteractive discovery from a static identity | KEM/AEAD ciphertext/authentication, metadata/scan load, backup complexity and likely on-chain data/relay changes; **not first A** | **900–2,200 / 1,000–2,200** *additional* to A, with non-overlap review | 9 / **3 for first A** / 4 |

Kaspa's `receive-vault.md` documents permissionless credit from any donor plus a stable covenant ID, but a receiver's single live UTXO creates contention and the vault spends/rebuilds it; its authors measure ~7,073-byte receive-vault script and ~9,530-byte one-vault payment transaction in a fixture. These are useful designs **for public static custody**, not automatic improvements to receiver unlinkability: stable address/lineage and observable timing can link deposits. A public address that never changes is in tension with the goal of unlinking receiver deposits. A network-side service can mint multiple different outputs without changing consensus; it has its own availability/privacy cost.

**Critical unanswered:** Can clients authenticate invoices without a new global registry? What happens offline, under backup loss, after endpoint compromise, when two payers race, or when recipient restores an old batch? Are multiple inputs common-spent in ways that destroy the stated chain-observer privacy? What is the actual UX goal: public donation endpoint versus interactive private invoice? W owns only the **accepted R0** until new owner approval. Don't silently redesign P4.

## 6. RQ-05 — full transaction authorization vs Kaspa payment intent and third-party fees

Qaspa #33 signs **ordered inputs, outpoints, actual prevout amounts/scripts, sequences, all outputs, network and selected input** using a fixed domain/context, then recomputes witness, mass and fee. The W plan stores original prepared bytes so ambiguous broadcast doesn't generate another randomized transaction. Kaspa KOC2 instead allows a vault owner to sign a bounded **payment intent / maximum debit allowance** and later compose with sponsor inputs or a changed live outpoint; the covenant constrains the actual debit and successor. This is not drop-in compatible with the #33 `ALL` message.

| Approach | Advantages | Risk/constraints | Incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|---|
| **F0: full-context ALL (Qaspa B)** | Simple auditable spend authority; exact amount/outpoint/fee and replay protection; strong negative vectors | Editing fee or inputs forces new signing/confirmation; sponsor cannot freely alter signed transaction | **Already in #33**, W pending journal | 4 / **9 for B** / 8 |
| **F1: bounded mutable-fee / sponsor-only signature flag** | Sponsor can attach independent fee inputs, perhaps preserve owner payment authority | Requires new signature preimage and consensus rules; specify permitted output additions, maximum debit, expiry, duplicate ID, network, native vs nonnative, index/ordering; replay budget and fee griefing | **1,800–4,500 / 2,000–4,500** | 9 / **6 later** / 3 |
| **F2: Kaspa KOC2-style covenant-controlled intent** | Rich authorization and fee sponsor semantics, live-outpoint refresh, stable vault identities | Requires covenant ID lineage, txv1/context, VM limits, state transition and wallet journal; expensive audits and heavy full script | **4,000–9,000 / 3,000–6,000** excluding prerequisite platform port | 10 / **4 later** / 3 |
| **F3: external sponsor prepays ordinary wallet UTXO first** | No new consensus, existing F0 safe and simple | Two transactions, latency, prefunding trust/DoS, fee rebate not atomic | **300–900 / 400–900** optional client code | 4 / **7 when needed** / 6 |

**Negative cases required if F1/F2 ever pursued:** sponsor changes recipient, amount, payout, vault successor, chain ID, fee cap, expiry, output order, covenant ID, or replacement live outpoint; untrusted relayer replays intent on a new UTXO, reorders inputs, withholds sponsor fee or submits two conflicting candidates; reorg recovers stale intent; wallet restores without original authorization journal. One bounded fee-cap promise must be defined in economic units, not "unlimited sponsor fee".

**Decision:** do **not** change F0 in B or silently expand supported sighash modes. Preserve a later R&D issue under D19; require a canonical cross-language transcript, a small independent threat proof and a measured real use case before any consensus feature.

## 7. RQ-06 — wallet durability: transferable lessons, distinct threat models

Kaspa KOC1/KOC2 `chain-wallet` takes an exclusive file lock, reserves a one-use slot with a canonical transcript digest, `sync_all()` before generating proof, refuses a different transcript, and never silently "unreserves" ambiguous signatures. It explicitly warns cloned or rolled-back wallet files can reuse an OTS key; its research wallet holds master secret in a local file rather than providing a full encrypted production recovery system. [RFC 10033 (2026)](https://www.rfc-editor.org/rfc/rfc10033) and [NIST SP 800-208](https://csrc.nist.gov/pubs/sp/800/208/final) describe general stateful-hash-signature rollback/backup hazards; approval of particular LMS/XMSS profiles **does not validate this bespoke KOC1/KOC2 scheme**.

Qaspa **already plans** a different, correct primitive: independent ML-DSA keys generated before receive/change/reward exposure, encrypted durable storage, recovery copy verified to cover the immutable key batch, allocation committed before disclosure, and transaction-original-byte journal retained across submit timeout. Restoring an older batch requires preserving all uncertain issued destinations for monitoring, not recycling them. Existing `WALLET.md`, `WALLET_GOAL.md`, `WALLET_RECOVERY.md`, D08–D10 and P1-04–08 own this, not this research.

| Option | Effect | Incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|
| **W0: execute Qaspa planned covered-key inventory / same-byte retry** | Durable funds ownership without OTS signature-history dependency; partial fail-closed recovery | **Existing W scope; not re-estimated** | 7 / **9** / 7 |
| **W1: borrow OTS-style exact reservation/ack crash matrix** | Stronger negative E2E around storage, power loss, two writers, restarted upload and stale clone | **0–150 / 300–750** extra targeted tests; fold into W existing tests where overlapping | 4 / **9** / 7 |
| **W2: replace ordinary keys with OTS epochs/journal** | Hash-only signing possibility | Adds irreversible state, rollover, snapshots and impossible safe rollback without coordination | **2,000–4,500 / 1,500–3,000** extra on top of S3 | 10 / **2** / 6 |

**Do not confuse** OTS one-signature-per-key with Qaspa optional one-time **receiving addresses**: ML-DSA signer keys can be cryptographically reused, but avoiding address reuse is still useful for privacy. Distinguish exposure safety, backup coverage and duplicate money authorization in tests.

## 8. RQ-07 — fair resource economics and benchmarks

Qaspa #33 candidate: **3,739-byte signed input witness**, deterministic **mass-accounting size** `94 + 3791*N + 50*M` for N inputs and M outputs (1 input/1 output = **3,935 metered bytes**, not network frame bytes). Supports 1–6 inputs, 1–2 outputs under candidate class; compute, transient and storage mass are distinct. The current fee/mass numbers in `PQ_PAYMENT_V1.md` are **development coefficients**, not verified ML-DSA CPU pricing. #34 Mining/bridge shares and reward payouts have separate resource/authorization tests.

Kaspa OTS research: 2,080-byte raw primitive signature (plus 32-byte predecessor), but KOC1 **8,711-byte full input script**, **178,511 VM units**, **35,992 transient mass** in a defined script-engine fixture; a KOC2 vault payment fixture is around **9,530 tx bytes** and **38,120 transient mass**. A raw signature-size comparison or arithmetic TPS using different block profiles is misleading. [Kaspa reference benchmark](https://github.com/michaelsutton/kaspa-ots-chain/blob/1ceab424d3b043d75af72eef5429f450ce8931d1/docs/measurements.md). [KIP-25](https://github.com/kaspanet/kips/pull/42) prices general script execution units; its abstract budgets and Kaspa v1 rules are not Qaspa's accepted B fee schedule.

| Metering/optimization | Advantage | Cost/risk | Incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|---|
| **E0: class-aware measured ML-DSA verification + current 3 mass dimensions** | Smallest and compatible; can reject expensive shapes before admission; no generic VM fork | Must calibrate live CPU under adversarial failing signatures, miners and reorg; avoid weak hardcoded fee | **200–600 / 500–1,200** benchmarks & boundaries (existing P0-10/D18 overlap) | 5 / **9** / 7 |
| **E1: generic metered script units à la KIP-25** | More general for hash chains/ZK and complex scripts | Changes consensus accounting, byte/fuel limits, old/new tx versions; massive QA and possible fee incentives shift | **1,800–4,000 / 2,000–4,000** | 9 / **4 for B** / 4 |
| **E2: specialized native hash-chain opcode** | Can reduce OTS script bytes and VM cycles | Only helpful if OTS selected; version/opcode/metering audit burden; no benefit to native ML-DSA B path | **450–1,200 / 700–1,600** plus OTS | 8 / **2 for B** / 4 |
| **E3: batch verification/cache for ML-DSA** | Potential CPU saving on repeat crypto work | Cached verdict provenance, witness/full-hash context, reorg and memory bounds; wrong cache can bypass auth | **600–1,800 / 900–1,700** only after controlled benefit | 8 / **5 pending benchmark** / 4 |

**Fair measurement suite:** pin the same CPU/microcode, Rust toolchain/release mode, corpus and 10-BPS DAG profile; measure valid and malformed ML-DSA-44, OTS VM and candidate native verifier, 1/2/6-input and miner reward consolidation, same-size wrong witnesses, mempool reject-at-boundary, full tx wire bytes, network relay bytes, p50/p99 verify latency, mass components, peak RSS, storage growth, validation per block at 50/80/100% mass, cold start/snapshot and reorg. A script-only KOC2 measurement must not be labeled full-node E2E. Test values and fee policy remain owner-governed D18, not inferred from this study.

## 9. RQ-08 — transaction/version rules, covenants, ZK sequencing and future upgrades

Kaspa's [KIP-17](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0017.md) introduces introspection, stack/hash opcodes; [KIP-20](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0020.md) adds nonforgeable covenant lineage from an authorized outpoint and UTXO/tx field; [KIP-24](https://github.com/kaspanet/kips/pull/41) specifies transaction v1 with BLAKE3 split payload/rest txid, covenant bindings and per-input compute budgets; [KIP-25](https://github.com/kaspanet/kips/pull/42) prices general execution. [KIP-21](https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0021.md) partitions **application-lane sequencing**, not UTXO commitments. These are **different coupled scope and versioning decisions**; reusing one individual opcode does not supply their security model.

Qaspa #33's accepted **candidate B money path** uses transaction version 0 and ScriptPublicKey version 1; these version numbers refer to *different* layers. Its signing message includes per-input sigop count (while Kaspa's proposed v1 distinguishes resource fields from monetary intent). #29 synchronizes selected upstream source; do not assume all relevant KIP behaviors are adopted in the strict B profile, nor automatically enable generic covenant spends.

| Direction | Benefit | Compatibility/risk | Incremental LOC prod / tests | C / P / conf. |
|---|---|---|---|---|
| **T0: B fixed v0 tx + strict native script v1; reserve future suite/script versions** | Small support matrix, strong review boundary; old B money remains spendable | Future sophisticated applications need explicit fork/activation | **100–350 / 150–450** (allocation/version vectors) | 3 / **9** / 8 |
| **T1: enable full Kaspa v1/covenants for B money** | Vaults, sponsored fees, app/rollup primitives | Broadens permissible spend types beyond strict PQ policy, changes txid/compute/sigops/resource preimages, indexer and miner behavior | **3,000–7,000 / 3,000–6,000** *integration delta*, plus sync overlap | 10 / **3 for B** / 3 |
| **T2: later explicitly versioned opt-in feature** | Keeps B UTXO validity and A wallet-only upgrade; new classes can be audited separately | Requires activation, mixed old/new compatibility and original-artifact tests | **800–2,000 / 1,200–2,500** infrastructure per future feature, not feature implementation | 7 / **8 later** / 5 |

**Rule:** A must reuse released B output, signature, consensus and relay rules **without node change**. Any covenants, new sighash, general fee sponsor or ZK lanes are **not** allowed as "small" first-A changes. Upgrade testing uses old B binaries, funded B UTXOs and backups; new A source compiled in B mode is not equivalent evidence.

## 10. RQ-09 — end-to-end PQ claim and boundary inventory

For a strong future "post-quantum L1" claim, enumerate all *consensus-relevant* cryptographic properties and their adversaries, not just money signature verification:

1. **Spending authorization:** ML-DSA primitive/context, canonical key encoding, output commitment preimage/collision/target model, actual consent fields, installed validator and cached-verdict provenance.
2. **Historical UTXO commitments:** MuHash, header fields, chosen transition strategy, snapshot and pruning proofs; what quantum adversary can make a client accept, versus what a full node validates independently.
3. **Transaction/block hash and PoW:** BLAKE2b/BLAKE3/SHA family domains, Grover/quantum collision effects, kHeavyHash target assumptions, block hashing/selection; a PQ signature does not imply invulnerability of PoW to quantum speedups.
4. **Networking/key exchange/RPC:** transport authentication, DNS/seed identity, P2P peer substitution, endpoint-bound Chain ID/genesis/profile check. Don't represent a matching identity field as authenticated truthful data or a SPV proof.
5. **Wallet/custody:** CSPRNG, key lifecycle and memory wipe, encryption/KDF/backup confidentiality, wallet reset/clone, durable pending transaction and immutable originals, user consent before destructive recovery.
6. **Economic/finality:** external kHeavyHash hashrate concentration; distinguish cryptography from young-network 51% risk; release confirmation guidance remains D17.
7. **Services:** accepted DAG reward/UTXO truth, source checkpoint, pruning incomplete scans and fresh-backfill, reorg consistency, exact sompi; a green indexer/browser result does not imply PQ signature or commitment proof.
8. **Upgrades:** preserved old funds/output rules and signer/counterparty compatibility, no unknown-version bypass, real released B assets and backups after A.

**Research action:** attach a bounded threat/property matrix to existing D19/P0-15 review with per-property "Assumed / Proven by test / Reviewed cryptographically / Not in scope", supported evidence and explicit unresolved assumptions. Do not certify the whole chain by counting passed tests. Cross-reference existing [risk register](../RISK_REGISTER.md) and [qualification plan](../QUALIFICATION_PLAN.md).

## 11. Research queue, priority, owners and falsifiable acceptance

**These RQ IDs are research references, NOT new phase package IDs.** Continue independent code work in existing C/W/N/S assignments while research runs. Where research changes bytes, consensus or release claims, it requires owner review before touching shared code.

| ID | Priority | Responsible decision/consumer | Questions and deliverable | Stop/accept criterion |
|---|---|---|---|---|
| **RQ-01** | **P0 critical** | C+N; D19/P0-15/G0 | Compare hash queue, canonical SMT, partitioned canonical tree and dual scheme with fault/reorg/snapshot model and measured results | No unconditional full PQ L1/UTXO commitment claim until a candidate or explicitly restricted claim is reviewed |
| **RQ-02** | P0 security | C; D03/D05/D19 | Security target of ML-DSA-44/65; 32-byte commitment under single/multi-target quantum attack, later SLH-DSA option | Keep chosen B bytes unchanged absent stronger evidence/explicit owner change |
| **RQ-03** | **P0 documentation/compatibility** | C + #19 owner; P0-04/07, D04 | Reconcile #19 v0/37-byte PoC and Genesis invoice prose with #33 v1/32-byte candidate and B→A timing | One identified normative B output contract; A adds no new consensus |
| **RQ-04** | Post-B / A optional | W/S; D14–D16 | Stable authenticated invoice endpoint vs offline batch vs covenant receive; exact threat/UX model | No persistent identity or new on-chain privacy claim smuggled into A |
| **RQ-05** | Post-B R&D | C+W; D19 | Fee sponsor/invariant preimage and independent replay proof, genuine user demand | No new sighash/covenant mode in B or first A |
| **RQ-06** | Within existing W | W; D08–D10 | Crash/recovery/backed-key batch + exact signed-byte journal; compare OTS edge cases | B07/B08 H4 real save→restore→spend; synthetic edge tests aren't H4 |
| **RQ-07** | P0 performance | C+N; D06/D18 | Same-hardware full ML-DSA vs OTS VM, compute/transient/storage and target throughput | Measured release-specific profile before final G0; no TPS from primitive sizes |
| **RQ-08** | Post-B / sync intake | C + #29 owner; D01/D19 | v0/v1 version fields, KIP17/20/24/25 source status, compatibility and forbidden classical paths | Unknown/versioned paths fail closed for B; no mass/sighash discrepancy |
| **RQ-09** | P0 threat | C+N+W+S; P0-15 | Full-PQ cryptographic and operational claim inventory | Independent critique; claims match actual evidence and scope |
| **RQ-10** | Post-B | N/S; D10/D12 | Authenticated snapshot vs trusted RPC/indexer; batch proof/resume and incomplete-history semantics | No dishonest trustless/history-complete assertions |
| **RQ-11** | Post-B | W; D16 | Receiver privacy under common-input, payer knowledge, scanning metadata and static-directory option | A review states exactly what is and isn't unlinkable |
| **RQ-12** | Future only | C; D19 | KIP16/21 ZK proving and succinct evidence, if app use case arises | No generic zkVM/contract platform inside PQ B |

### Research execution order and deliverables

**Pass 1 — source-grounded threat map (no production edits):** freeze exactly which MuHash functions/block fields/selected-parent/UTXO managers matter; one-page property table; #19 vs #33 divergence resolution; source refs refreshed. **~150–400 documentation lines**, C 5/10, practicality 10/10, confidence 8/10.

**Pass 2 — bounded competing UTXO prototype models (disposable):** common generator of accepted UTXO histories, randomized reorg/snapshots, at least three competing commit schemes and independent canonical-set oracle; capture datasets/seeds. **~350–900 model/test LOC**, C 7/10, practicality 9/10, confidence 5/10. Prototypes do not require mining hardware or public release.

**Pass 3 — measured native integration spike only after selection:** create a separately reviewed and owner-approved implementation scope against current C/N branch, with actual consensus journal/root/DB integration, backwards-compatible snapshot rules and target resource envelope. **Candidate-specific LOC in RQ-01**, C 9/10, practicality dependent on measurements, confidence 4/10.

**Pass 4 — external review & release claim:** independent cryptographic reasoning of commitment and ML-DSA/commitment composition; crash/reorg/pruning full-node E2E; explicit post-quantum claim boundary. This is not replaced by the spike. Release date or an upstream "January" statement is not proof.

### Impact on current work and no-overengineering contract

- **#29**: preserve ownership of selected Rusty Kaspa synchronization. KIP changes are *inputs for audit*, not permission to cherry-pick arbitrary new script/consensus features or duplicate sync.
- **#33 / C**: retain accepted B candidate and corpus while researching accumulator, 32-byte PQ commitment and security categories. **Do not add RQ-01 prototype to #33** unless owner makes an explicit integration decision; do not invalidate its E2E/CI claims by silently changing protocol bytes.
- **#34 / N**: keep actual PoW, payout/maturity, reorg and bridge profile safety within its stated scope; no unsupported "hash-queue integrated" or full PQ security claim. If selected later, add affected root/snapshot/reorg tests in an owner-approved change.
- **Wallet W**: continue H2–H4 independent durable keys, backup, original-intent journal, funded restore/spend. An OTS one-use counter or stable covenant is NOT a prerequisite.
- **#35 / S**: continue accepted-only index, clean backfill, API/socket/browser. A new commitment selection may change proof/snapshot trust, but does not transfer money authority from consensus to the indexer.
- **#19**: preserve source and useful threat analysis while correcting conflicting old candidate claims through its own author/owner review; do not merge conflicting output bytes into #33.
- **Master docs**: one durable reference and small navigation/risk/decision additions only. **No implementation, PR merging, CI bypass, upstream commenting, or external publication** is part of this research update.

## 12. Decision review questions to ask before choosing a design

1. Is our public claim only "post-quantum *transaction authorization*" or "post-quantum *consensus/state validation*"? Which exact forgery acceptance games distinguish them?
2. Does selected UTXO commitment have a proof under **quantum** preimage/collision adversaries, and is its root a function of set or history? Which statement does the node actually need?
3. Can selected-parent reorg / mergeset processing recreate the root from disk journal *without* full rescan? Is a peer's first batch authentic under an already trusted header?
4. What state size/reorg depth/throughput makes hash queue cheaper than SMT/buckets after storage I/O, rollback and network cost, not just hashing time?
5. Are old MuHash roots ever needed to validate a fresh Qaspa chain, or only a Kaspa migration? What exact public-genesis commitment will be frozen?
6. Does the 32-byte commitment plus ML-DSA-44 meet **our** lifetime/security-category and multi-target model? What are the consequences of a future upgrade when funds are locked in immutable old outputs?
7. How much can a sponsor alter without owner reauthorization, including fee, output count/order, change, input source and retry? Is original spending authorization replayable after receiving another deposit?
8. Can a static identity map to fresh authenticated invoices without a service availability/trust assumption that undermines receiver privacy or recovery?
9. Can a restored wallet tell **funds key coverage** apart from **lost outgoing intent** and **used OTS slot**? What data can never be recovered from chain alone?
10. Are measurements **full transaction / full-node E2E** on the same profile, not raw signature bytes or synthetic VM only? What worst-case malformed workload sets the safe fee/mass?
11. Does #29 synchronization or any Kaspa KIP silently create a second signature, txv1, generic script or covenant path on the strict B network?
12. Who can sign off cryptographic threats independently of the agents implementing the candidate? Which unproven assumptions remain in the published product claim?

## 13. Reference index and maintenance

When a primary source updates, refresh the pinned SHA/paragraph above and only the affected research rows. **Do not** copy Kaspa protocol encodings into Qaspa's *candidate* [`PQ_PAYMENT_V1.md` in Core #33](https://github.com/qaspa-org/qaspa/blob/57c66ee68d3c1d621a5f494a6662e866ea068538/docs/protocol/PQ_PAYMENT_V1.md) without a separate approved decision and corpus migration. `docs/product/OPEN_DECISIONS.md` records that this research exists; `DECISION_REGISTER.md` remains owner of D-items and `QUALIFICATION_PLAN.md` remains owner of actual executed gates. Repository [`AGENTS.md`](../../../AGENTS.md) forbids writing upstream or creating automatic upstream cross-repo issue references. The external links here are **read-only original design/source citations**, not outreach or assertions of upstream endorsement. Reproduction of upstream claims does not imply third-party audit.

**Review outcome at writing:** architecture comparison documented; research is **OPEN**; no new implementation selected; no runtime tests run by this document; no PR checks/approval manufactured. This report is a proposal to help the owner make later evidence-based decisions, not a record of approved consensus changes.
