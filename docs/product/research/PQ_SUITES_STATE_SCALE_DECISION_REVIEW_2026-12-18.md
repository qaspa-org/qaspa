# PQ authorization suites, state commitment and network scale — decision review (18 Dec 2026)

**Current owner decision, 20 December 2026.** Signature groups are deferred after MVP and are not required for Testnet or the first Mainnet. Keep one signature per input, ML-DSA-44 for Testnet and ML-DSA-87 as the Mainnet default. The [20 December owner decision](AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred) closes the MVP choice and preserves versioning without adding a new protocol or switch. The recommendations and measurements below remain historical research. Reconsideration requires a separate later owner decision and creates no future implementation obligation. ML-DSA-87 also closes the 87 versus 65 question below, and the Security+ vault direction is a [fixed template in the first planned upgrade](../OPEN_DECISIONS.md#owner-directions-of-18-december-2026-retained), not a typed policy.

**2026-12-18 — owner-requested decision-support research, not a protocol activation.** Re-examines the Mainnet direction for signature suites, a "Security+" vault profile, UTXO state commitment, hash widths and transaction shape, with a deliberate focus on a large network (many miners, pools, nodes, exchanges and users). Builds on [PQ signature profiles and capacity (14 Dec)](PQ_SIGNATURE_PROFILES_AND_CAPACITY_2026-12-14.md), [Millennium QuHash assurance (14 Dec)](MILLENNIUM_QUHASH_ASSURANCE_2026-12-14.md), [PQ longevity review (14 Dec)](PQ_LONGEVITY_CRITICAL_REVIEW_2026-12-14.md) and [Testnet choices (13 Dec)](TESTNET_CHOICES_AND_MAINNET_REVIEW_2026-12-13.md). The existing owner decisions in [OPEN_DECISIONS.md](../OPEN_DECISIONS.md) (MuHash and ML-DSA-44 for the nearest Testnet; Mainnet open) remain in force. This document adds no D-item, package, CI gate, consensus byte or change to PR #90. Companion documents: [Security+ vault UX and integration](SECURITY_PLUS_VAULT_UX_AND_INTEGRATION_2026-12-18.md) and [PoW and PQ ecosystem watch](POW_AND_PQ_ECOSYSTEM_WATCH_2026-12-18.md).

**Method.** Facts were collected by read-only research agents (repository code via `git show`, web primary sources) and an independent adversarial critic; conclusions in §1 and the "Analysis" paragraphs are the reviewer's own and are labelled. Scores are reliability (how well the option holds up if chosen) and confidence (how sure the reviewer is of that judgement), both out of 10.

## Evidence baseline

| Input checked | Revision | Meaning |
|---|---|---|
| Master | `aed008ca1eb4460186418092f8ace64ca37c179e` | Current owner decisions and research index |
| PR #90 (prelaunch candidate) | `2985c982ce27937e74a0f509d73a0b0e0cab8a5b` | Current payment/state code audited below; all reported checks green at check time |
| PR #93 (payload) | `07998c545ef749cff9f3a2001fb45d965de01011` | Payment contract version 2 (`pq_payment_version`) |
| PR #103 (research) | `a692efb370426deeb62d940e14ab26580b1f6564` | 14 Dec research and fixtures; this branch is based on it |
| External sources | checked 17–18 Dec 2026 | Listed with labels in the [ecosystem watch](POW_AND_PQ_ECOSYSTEM_WATCH_2026-12-18.md) |

## 1. Decision-facing summary (reviewer's analysis)

> **Superseded in part later on 18 Dec 2026.** After further research and two independent critiques, the follow-up reports replace these rows where they differ:
> - **Default suite.** ML-DSA-87 vs ML-DSA-65 is a close call, to be settled by a hardware-wallet measurement.
> - **Vault.** It becomes a typed policy rather than a separate suite. It needs a per-suite witness cap, because the consensus cap today is 10,000 bytes.
> - **Creation sunset.** It moves to output creation, via a visible type mask.
> - **State root.** A 48-byte state root alone is rejected. W32 is kept, with an honest statement.
> - **Signature groups.** They now require a per-UTXO-change floor and a normative signer rule.
>
> See [state commitment and hash width](STATE_COMMITMENT_AND_HASH_WIDTH_COMPARISON_2026-12-18.md), [signature groups and transaction shape](SIGNATURE_GROUPS_AND_TRANSACTION_SHAPE_2026-12-18.md) and [authorization model and default suite](AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md).

| # | Topic | Recommendation | Reliability | Confidence |
|---|---|---|---:|---:|
| 1 | Default ("Standard") suite | ML-DSA-65 for Mainnet; Testnet stays ML-DSA-44 per existing decision | 8 | 6 |
| 2 | "Security+" vault suite | AND composition **ML-DSA-65 + SLH-DSA-SHA2-192s** (both must verify), same ML-DSA primitive as Standard | 8 | 6 |
| 3 | Suite mechanism | Closed list selected by `ScriptPublicKey` version; recipient chooses at address creation; suite derived from the spent output; at most two suites at genesis | 9 | 8 |
| 4 | Signature sharing | One signature per distinct lock per transaction (inputs with the same commitment share one witness) | 8 | 6 |
| 5 | Transaction shape | Raise output limit and recalibrate input limit/mass per suite, bounded by existing KIP-9 storage mass and a per-suite dust rule; fix per-input transcript hashing first | 8 | 6 |
| 6 | Hash widths | Keep 32-byte single-key address commitments, txids and state root; require ≥48-byte commitments for any future multi-party script version | 7 | 7 |
| 7 | State commitment | Canonical tree (T32) as the Mainnet candidate; MuHash only for the nearest Testnet; QuHash remains the fallback research candidate | 8 | 6 |
| 8 | Sequencing | Do not change #90; one follow-up implementation line on a new devnet profile; then a Mainnet-candidate rehearsal Testnet with exact Mainnet parameters | 9 | 8 |
| 9 | Wallet | Start now on the single Rust core (portability, bridge, profile-agnostic UI); freeze root → suite → index derivation before any Mainnet-format key storage | 8 | 7 |

**What changed after the adversarial critique (same day):**
- The claim "SLH-DSA adds no assumption because the chain already relies on hashes" is **withdrawn**. The chain uses BLAKE2b and cSHAKE/kHeavyHash; SLH-DSA-SHA2 adds SHA-2 in a new role and relies on specific properties (PRF, multi-target tweakable-hash security) with 128-bit internal chaining values in the 128s set. Hash-only remains the most conservative *family*, but it is a different set of assumptions.
- Consequently a hash-only vault would be "safer" than the default only if hashes outlive lattices — a bet. An **AND** vault (both must verify) is at least as strong as the stronger family and also defends against a single-verifier implementation bug, which current evidence shows is the dominant practical risk. The vault recommendation moved from "SLH-DSA alone" to the AND composition, and from 128s (category 1, below the category-3 default) to 192s.
- "32 bytes are enough because theft needs a preimage" was correct only for single-key address commitments. A state root is exposed to a *planted collision*: an attacker shapes a real UTXO record to collide with a fabricated high-value record and serves that snapshot to an IBD node. That is a collision game (~2^128 classical). It is acceptable today, but public claims must state the system-wide collision level honestly, and the **irreversibility asymmetry** matters: state root and txid can later be widened by a node-only hard fork; address commitment width cannot be widened without moving coins (§5).

## 2. Current candidate (#90) — what is fixed today

Source: read-only audit of `2985c982` (`docs/protocol/PQ_PAYMENT_V1.md`, `consensus/core/src/constants.rs`, `consensus/core/src/hashing/pq_payment.rs`, `crypto/mldsa/src/payment.rs`, `crypto/txscript/src/{lib.rs,standard.rs}`, `addresses/src/payment.rs`, `wallet/core/src/storage/payment_keys.rs`, `consensus/core/src/utxo/state_commitment.rs`).

| Element | Current value | Ease of change after a monetary genesis |
|---|---|---|
| Output lock | `ScriptPublicKey` version 1, 32 bytes = keyed BLAKE2b-256(`QaspaPaymentKeyV1`, suite byte 1 ‖ ML-DSA-44 public key) | Consensus; widening requires moving coins |
| Witness | Fixed 3,739 bytes, no suite field; native verification branch before the inherited VM | Consensus |
| Signing message | Domain `Qaspa/PQPayment/Message/v1\0`, chain ID, literal `[1,1,1]` (suite, signing version, ALL), full transaction transcript, size 116 + 91·N + 46·M bytes; pure ML-DSA-44, hedged, context `Qaspa/PQPayment/v1` | Consensus and wallet |
| Library | RustCrypto `ml-dsa` pinned `=0.1.3`; OS RNG via `getrandom`; keygen/sign refused outside Linux x86_64 | Implementation |
| Transaction shape | Non-coinbase: 1–6 inputs, 1–2 outputs, one sigop per input; payload empty (PR #93 adds payload, contract version 2) | Consensus |
| Mass | compute/transient/storage maximum; transient = 4 × bytes; standard transaction ≤ 100,000; block 2,000,000; `mass_per_sig_op = 800` shared by all; KIP-9 storage mass with C = 10^12 present | Consensus/policy |
| Address | Bech32m, per-profile HRP, version 3 + 32-byte commitment, fixed 70/71-character length; duplicated in Go (`services/api/.../pqaddress.go`); Flutter codec outdated | Wallets, services, integrators |
| Wallet key | 32-byte ML-DSA seed record with `material`/`version`/`suite` fields | Wallet |
| State commitment | Per-profile `MuHash` or `CanonicalT32V1` (canonical binary Patricia, keyed BLAKE2b-256 domains, count-bound root) in the existing 32-byte `header.utxo_commitment`; T32 ≈ 2,300 added lines including ≈ 330 test/reference lines | Consensus |
| Coinbase | One reward output per blue merged block plus an optional red-reward output (`consensus/src/processes/coinbase.rs:120-146`); no aggregation by script | Consensus |

**Existing extension points:** spk versions 2–15 and address versions 4–7 are unused; suite byte already in the commitment preimage and signing message; wallet records carry a suite field; closed `PqProfile` pattern. **Missing:** suite dispatch from the spent output, per-suite witness/mass/CPU limits, per-suite mempool caps.

**Strengths worth keeping:** full chain-bound transcript (stronger than a 32-byte sighash), hidden public key until spend, hedged signing, stored seeds (keeps a future proof-of-seed-knowledge recovery path possible), closed profile list, exact library pin.

**Weaknesses found:** two-output limit (payouts and batching), single sigop price for all algorithms, Linux-x86_64-only signing (wallet blocker), address codec copies outside the Rust owner, no differential verification against a second ML-DSA implementation, and an unreachable-but-present inherited ML-DSA opcode (`OpCheckSigMLDSA`, signs the Schnorr sighash without chain ID) that should be removed or explicitly forbidden before Mainnet.

## 3. External evidence that changed since 14 December

Details and labels are in the [ecosystem watch](POW_AND_PQ_ECOSYSTEM_WATCH_2026-12-18.md). Decision-relevant points:

- **Lattices.** [CIRG, 30 Nov](https://cirg.org/statements/1) assesses a quantum quasi-polynomial algorithm against certain module-lattice problems as "galactic" at standard parameters and recommends the highest affordable level, hybrids with different mathematics, agility and more standards. [IBM, 1 Dec](https://research.ibm.com/blog/anthropic-pqc-security): cost grows exponentially with module rank (ML-DSA-44/65/87 use ranks 4/6/8). No NIST reaction found. The underlying paper was not read directly.
- **Implementation risk dominates.** Three 2026 advisories in RustCrypto `ml-dsa`, one in `libcrux-ml-dsa`, and several 2026 side-channel/fault papers; no independent audit of the RustCrypto crates found.
- **Kaspa.** SLH-DSA opcode merged on the `pq` branch (17 Dec), one-time WOTS+C opcode open, ML-DSA skipped, QuHash not implemented, legacy classical coins remain spendable. Late-January 2027 target.
- **Peers.** Sui ML-DSA-65; QRL 2.0 ML-DSA-87; Aptos SLH-DSA-128s opt-in; CKB SPHINCS+ with 12 user-selectable parameter sets and one signature shared by inputs with the same lock; Ethereum hash-based consensus signatures and a hash-only binary state tree (EIP-7864, draft).
- **Standards.** NIST IR 8547 final (hybrids accommodated but "typically expected to be temporary measures"); FIPS 206 not final; no PQ+PQ composite standard (RFC 10073 covers PQ+classical only).

## 4. Signature suites

**Analysis — default.** ML-DSA-44/65/87 share one assumption family, so moving to 65 adds parameter margin, not diversity. The margin argument is supported by the rank dependence above and by both CIRG and IBM recommending the highest affordable level. Cost: per-input witness ≈ 5,268 bytes instead of 3,739 (+41%); a one-input/two-output payment ≈ 5,514 metered bytes; theoretical block-byte bound ≈ 90 payments/block ≈ 900/s at 10 BPS (vs ≈ 1,250/s for 44). Under the unchanged 100,000 standard mass rule, a 65 transaction fits at most **4 inputs** (44 fits 6) — this must be addressed by §6, not by silently relaxing limits.

**Analysis — vault.** Requirements: strictly no weaker than Standard, robust to the failure of either mathematical family, robust to a single-library verification bug, practical for rare high-value spends. The AND composition of the *same* ML-DSA-65 primitive with SLH-DSA-SHA2-192s meets these with exactly two primitives in consensus. Cost per vault input ≈ 21.6 KB witness, ≈ 1 s signing on a desktop core (14 Dec native measurement for 192s), and 53–120 s reported on current hardware wallets. SHA2 rather than SHAKE because the 14 Dec measurements show faster and more stable SHA2 verification; re-measure before freezing. The composition must be specified rather than assumed: independent keys derived under distinct domains, one commitment to the ordered pair (suite, role, lengths fixed), identical full transcript with distinct per-component contexts, both signatures mandatory, no OR path. Reference for the reduction argument: [RFC 9955](https://www.rfc-editor.org/rfc/rfc9955.html), [Bindel et al.](https://eprint.iacr.org/2017/460).

| Option | Reliability | Confidence | Notes |
|---|---:|---:|---|
| **A — Standard ML-DSA-65; Vault ML-DSA-65 AND SLH-DSA-SHA2-192s (recommended)** | 8 | 6 | Two primitives; vault ≥ Standard; ≈ 21.6 KB vault input |
| B — Standard ML-DSA-65; Vault SLH-DSA-SHA2-192s alone | 7 | 6 | Simpler (one vault key), ≈ 16.3 KB; vault safety is a bet that hashes outlive lattices; one verifier bug breaks it |
| C — Standard ML-DSA-44; vault as in A | 7 | 6 | Smallest default and 6 inputs; least lattice margin |
| D — Single ML-DSA suite at genesis, vault later by planned activation | 7 | 7 | Least code now; monoculture at launch; weaker product story |
| E — Hash-only like Kaspa (SLH-DSA default plus one-time keys) | 5 | 6 | Slow hardware signing for everyday use; one-time key reuse equals forgery |
| Rejected — runtime registry, sender-chosen algorithm, OR fallback | 2 | 8 | Downgrade paths and unbounded verifier surface |

**Mechanism (all options).** Each suite has its own spk version and address version; the verifier reads the suite from the spent output before parsing the witness; the signing message suite byte comes from that version, not a literal; unknown versions fail closed; each admitted verifier is permanent consensus code (ownership-first forbids sunsetting spendability), therefore admit at most two suites at genesis and add others only by explicit planned activation (e.g. FN-DSA once FIPS 206 is final).

**Mass must bound CPU, not only bytes.** Price each suite from its measured worst-case verification time per mass unit and check that a full `max_block_mass` block of the worst suite validates within the block-interval budget on the reference hardware, including tail latencies.

**Invalid-signature DoS.** Mempool verifies signatures before a fee is collected. A 192s vault witness costs ≈ 16 KB of bandwidth per ≈ 1 ms of CPU; reject on fixed length and UTXO lookup first, verify the cheaper ML-DSA component before SLH-DSA in the vault suite, and apply per-peer ban scoring. Measure on a real node.

**Library assurance.** Keep one pinned verifier in consensus and add CI differential fuzzing against a second implementation (OpenSSL 3.5, aws-lc or libcrux) on valid, malformed and edge-case signatures for each suite. Do not run two verifiers in consensus (version skew becomes a split risk).

### 4.1 Owner follow-up (18 Dec) — why two suites, and who can add algorithms

**Owner position (not yet recorded as a decision):** leans against ML-DSA-44 as the Mainnet default because of the current instability of lattice cryptanalysis; prefers a stronger default. Asks whether a separate vault adds value or only complexity, and whether integrators can choose heavier or faster algorithms.

**Analysis — the second family is insurance first, a product feature second.** A coin can only be spent under the algorithm of its own lock. If the only suite at genesis is lattice-based and lattice cryptanalysis advances, the network must ship a new suite under time pressure (the position incumbent chains are in now). A hash-based family that is deployed, tested and supported by wallets from genesis is a pre-built exit: as soon as warning signs appear, any holder can move funds with an ordinary transaction, without a hard fork. The vault is therefore useful even to users who never open it. Higher ML-DSA ranks (65 → 87) add margin within the same family but do not provide this exit.

| Option | Reliability | Confidence | Notes |
|---|---:|---:|---|
| Two suites at genesis (Standard + vault), vault presented as a simple "Savings / maximum protection" account | 8 | 7 | Insurance plus product differentiation; moderate wallet and integrator complexity |
| One suite at genesis, second family later by planned activation | 6 | 7 | Least work now; the exit is built under pressure and untested when needed |
| Hybrid suite for every payment | 5 | 7 | Maximum protection for all, but ≈ 4× bytes and fees, about ¼ capacity, 1–2 minute hardware signing for every payment |

**Who can choose algorithms.** In a UTXO chain every node verifies every spend, so a signature algorithm is consensus code. The options are:

| Approach | What integrators get | Cost and risk | Reliability | Confidence |
|---|---|---|---:|---:|
| **Closed suite list with per-suite planned activation (recommended)** | Choose any approved suite by address type; allowlists for their own custody; new algorithms via proposal → measurement → activation | Framework ≈ 1,000–1,800 lines once; each added suite ≈ 300–800 lines plus measurements | 9 | 8 |
| Script opcodes that combine primitives (Kaspa direction: `OpSphincs` with 12 FIPS 205 parameter sets) | Free composition (AND/OR/thresholds) of whatever primitives exist | General script metering and opcode surface ≈ 1,800–4,000 lines (earlier estimate in the [first comparison](KASPA_PQ_ARCHITECTURE_COMPARISON_2026-12-07.md)); OR combinations silently reduce to the weakest member; larger audit surface | 6 | 6 |
| Arbitrary user-supplied algorithms | Anything | Every node would run untrusted verifier code; unbounded DoS and consensus-split risk | 1 | 9 |

"Faster" is mostly about bytes rather than CPU. The realistic compact candidate is FN-DSA (Falcon-512: 897-byte key + 666-byte signature) once FIPS 206 is final and its floating-point signing risk is qualified; it can be added later as a suite by activation. Applications that need very fast authentication for non-money data can sign inside the opaque payload (#93) without changing money authorization.

**Lever to keep:** per-suite *creation* sunset. If a suite weakens, a soft rule can forbid creating new outputs under it while existing outputs remain spendable forever. This pushes migration without freezing anyone's coins, consistent with the ownership-first vision.

**Line estimates for the extensible framework (reviewer estimates, confidence 5):**

| Component | Changed lines incl. tests |
|---|---:|
| Suite descriptor and closed registry (sizes, contexts, address version, derivation domain, mass and CPU cost) | 300–500 |
| Dispatch by spent output's spk version, suite byte from the descriptor | 150–300 |
| Per-suite activation and creation-sunset rules | 200–400 |
| Per-suite mass/CPU/mempool limits and invalid-signature DoS handling | 200–400 |
| SDK/bindings exposure (list suites, encode/decode every address version) | 150–300 |
| **Framework subtotal** | **1,000–1,900** |
| Each additional single-algorithm suite (adapter, vectors, calibration, wallet key type) | 300–800 |
| AND combinator (once) | 400–800 |

## 5. Hash widths and irreversibility

| Commitment | Threat model | Generic cost (ideal hash, 256 bits) | Widen later without moving coins? |
|---|---|---|---|
| Single-key address commitment | Second preimage on a target; multi-target over ≈ 2^40 outputs | ≈ 2^128 quantum queries per target, ≈ 2^108 multi-target, depth-limited | No |
| State root (T32) | Planted collision served to IBD nodes | ≈ 2^128 classical; ≈ 2^85 BHT queries requiring impractical QRAM | Yes (node-only hard fork) |
| txid / block hash | Collision for duplicate/ambiguous identifiers | As above | Yes (node-only hard fork) |
| Future multi-party script commitment | Collision (another party chooses keys) | As above | No |

**Analysis.** Single-key payment outputs are protected by preimage resistance; 32 bytes remain adequate and do not need a future forced migration. Collision-exposed values (state root, txid) are acceptable at ≈ 2^128 classical today and are upgradable without users. Any future spk version that commits to keys chosen by more than one party must use ≥ 48-byte commitments from its first release. Public statements must not imply that a category-3/5 signature makes the whole chain category 3/5; the system-wide collision level is the 256-bit hash level. A 48-byte state root (T48) stays a documented option, not a prerequisite.

## 6. Scale model — many miners, pools, exchanges and users

All numbers are arithmetic from the audited code and existing measurements, not network measurements.

**Reward outputs dominate input counts.** Coinbase creates one reward output per blue merged block. At 10 BPS that is ≈ 10 reward outputs per second network-wide (≈ 864,000 per day). Spending each with its own ML-DSA-65 witness adds ≈ 10 inputs/s and ≈ 4.6 GB/day of signature bytes (≈ 1.7 TB/year of archive growth) on top of user payments — roughly doubling the owner's D18 target of 10 ordinary payments/s in input terms. With the current 4–6 input limit, consolidating them requires ≥ 2.5 transactions/s on its own.

**Signature sharing per lock (recommended, reviewer's proposal).** Allow all inputs of one transaction that spend outputs with the identical lock commitment to be authorized by one witness over the full transaction transcript (precedent: CKB SPHINCS+ lock shares one signature across inputs with the same lock). Effects: pool/miner reward consolidation and exchange deposit sweeps cost one signature per address instead of per UTXO; vault consolidation becomes feasible; verification work drops. Costs: wallet must understand that address reuse is now cheap but reveals the public key after the first spend (acceptable for Standard; a documented trade-off for Vault); mass must charge the shared witness once plus a per-input reference; the transcript must bind the exact set of inputs covered. Estimated 400–900 changed lines including tests (confidence 4).

**Outputs.** Raise the two-output limit (e.g. to 16–64 after measurement) so pools and exchanges can batch payouts; existing KIP-9 storage mass (C = 10^12; an output costs ≈ C/value) already prices tiny outputs, so UTXO-set growth stays bounded. Add a per-suite dust rule derived from the cost of later spending that output, so a payer cannot create outputs that are uneconomic to spend (especially Vault outputs).

**Per-input transcript hashing.** Pure ML-DSA hashes `tr ‖ M` per input, and today `M` contains the whole transaction, so hashing grows with inputs × transaction size. Harmless at 6 × 2; quadratic once limits rise. Before raising limits, measure the worst case and, if needed, sign a once-computed ≥ 48-byte digest of the canonical transcript plus input-specific fields (the BIP-143 approach), with explicit domain separation.

**Network and storage.** Block byte cap ≈ 500 KB (2,000,000 mass ÷ 4), so saturated 10 BPS is ≈ 5 MB/s of block data before relay overhead. No measurement of PQ-sized blocks on red-block rate or propagation exists for GHOSTDAG; the only analytical comparison found is for Bitcoin ([arXiv 2512.13333](https://arxiv.org/abs/2512.13333)) and is an upper bound. Kaspa's own Crescendo minimum is 8 cores, 16 GB RAM, 256 GB SSD and 5 MB/s. These must be measured on the rehearsal Testnet with geographically separated independent operators.

**IBD and snapshot.** New nodes do not re-verify signatures beyond the pruning window; IBD cost is dominated by snapshot size and commitment verification. Measure T32 snapshot and rebuild at 10^7–10^8 UTXOs.

**Hardware wallets.** Ledger ML-DSA is experimental without side-channel protection; SLH-DSA signing takes 53–120 s on current devices. Air-gapped vault signing must move ≈ 22 KB witnesses (multi-frame QR or file).

## 7. State commitment

| Option | Reliability | Confidence | Notes |
|---|---:|---:|---|
| **T32 canonical tree for Mainnet; MuHash only for the nearest Testnet (recommended)** | 8 | 6 | Canonical root (same set → same root), membership proofs possible (light wallets), hash-only assumptions; implemented and full-depth qualified on #90 |
| Decide after Kaspa's January rollout and native T32 scale tests | 7 | 6 | Uses free external evidence; keep the T32 line alive meanwhile |
| QuHash | 5 | 6 | Constant update cost, Lean-checked queue bound; history-dependent root, O(n) extra storage, no membership proofs, no implementation even upstream, no independent review |
| MuHash for Mainnet | 4 | 8 | Fastest measured; relies on a discrete-log assumption that is quantum-vulnerable (no concrete published attack); cannot support a PQ-state claim |

**Measured cost of T32 (risk).** On `2985c982`, the full-depth job (1,512,200 real-PoW blocks, pruning, archive, IBD, reopen, spend) passed for both: MuHash job wall time 1 h 47 m, T32 job 3 h 14 m (job wall times, not isolated IBD time). On the earlier `954dcc51` T32 stopped at 23% of block bodies after 120 minutes with ≈ 40× more filesystem input blocks than MuHash (204,861,768 vs 5,173,368); the later GC fixes resolved the deadline but not the I/O amplification question. Upstream author benchmarks (50M UTXO) show no universal ordering between MuHash, QuHash and a dense tree; they do not measure T32. Required before freeze: native T32 at 10^7–10^8 UTXOs with retained roots, reorg depth, IBD time on reference hardware, and an explicit decision on Patricia node caching.

LtHash-style lattice homomorphic hashes are not candidates: Solana's activated LtHash parameters are reported broken by [ePrint 2026/2083](https://eprint.iacr.org/2026/2083) (summary only).

## 8. Integrators: exchanges, pools, merchants

- **No public derivation.** ML-DSA/SLH-DSA have no xpub equivalent; watch-only servers cannot derive new deposit addresses. Specify an **address-pool export** from the cold signer (batch of commitments + derivation indices + checksums) and a watch-only import format before integrations start.
- **One address library.** All address versions (Standard, Vault) must be accepted by the reference library from day one; integrators reject unknown versions loudly and never convert. Bitcoin's bech32/bech32m history (≈ 2 years for 19 of 23 surveyed services to support sending to bech32; reported fund loss when a bech32m withdrawal was "converted") is the precedent to avoid. Remove the Go and Dart copies in favour of generated bindings or shared vectors.
- **Sending to a vault is free for the sender.** A vault output has the same 32-byte commitment size as a Standard output; only the vault owner's later spend is expensive. Exchanges and pools therefore have no cost reason to refuse vault withdrawals.
- **Pool payouts** need the output-limit change and benefit from signature sharing for reward consolidation.

## 9. Testnet strategy — rehearse the Mainnet configuration

**Analysis.** Yes: rehearse exactly what will ship. Kaspa likewise runs its PQ fork on a separate Testnet 14. Proposed shape (not approved):

1. **Operational Testnet (nearest, existing decision):** MuHash + ML-DSA-44, for services, onboarding, monitoring, runbooks. Resettable.
2. **Mainnet-candidate rehearsal Testnet:** the same binaries and pinned libraries intended for Mainnet; final suites, T32, mass/shape rules, signature sharing, address/HRP scheme, coinbase rules, genesis ceremony procedure, Qaspa-specific seeds run by independent operators (P0-03/G1 obligations). Adversarial load (invalid signatures, maximum-size transactions, deep reorgs), multi-region nodes, pool payouts, exchange/integrator pilots and wallet UX on real devices. Published reset policy. Testnet coins have no value, so add red-team/bug-bounty pressure explicitly.
3. **Mainnet:** same binary; only genesis and Chain ID differ.

## 10. Wallet

Start now; the decisions above affect the Rust core and Mainnet formats, not the UI shell. Conditions: all cryptography, addresses and transactions are owned by `wallet/core` and exposed through FFI/WASM; the core publishes the list of supported suites so the UI hardcodes none. Blockers to fix first: Linux-x86_64-only signing and per-platform RNG qualification; root → suite → index derivation (SLH-DSA key generation needs 3n bytes of seed material — 72 bytes for 192s — so the 24-word root KDF must be specified with domain separation per suite and role before Mainnet-format keys are stored); address-pool export for watch-only. UX details: [Security+ vault UX](SECURITY_PLUS_VAULT_UX_AND_INTEGRATION_2026-12-18.md).

## 11. Candidate work packages (estimates only, not approved)

| Package | Changed lines incl. tests (reviewer estimate) |
|---|---:|
| Suite framework: spk-version dispatch, suite descriptors, per-suite mass/CPU/mempool limits, address versions (Rust + bindings) | 800–1,500 |
| ML-DSA parameter genericity and ML-DSA-65 suite | 200–500 |
| SLH-DSA-SHA2-192s adapter and AND composition | 600–1,200 |
| Signature sharing per lock | 400–900 |
| Output limit, per-suite dust, transcript digest, mass recalibration | 300–800 |
| Wallet: root → suite → index KDF, vault account, address-pool export | 1,000–2,000 |
| Vectors, differential fuzz, DoS, real-node/reorg/IBD tests | 1,000–2,000 |
| **Total** | **≈ 4,300–8,900** (confidence 4) |

## 12. Open owner questions

1. Standard suite for Mainnet: ML-DSA-65 (recommended) / ML-DSA-44 / ML-DSA-87.
2. Vault suite: ML-DSA-65 AND SLH-DSA-SHA2-192s (recommended) / SLH-DSA-192s alone / no vault at genesis.
3. Signature sharing per lock and raised output limit: include in the Mainnet candidate (recommended) / measure first / keep current shape.
4. State commitment: T32 (recommended) / decide after Kaspa's rollout and scale tests / QuHash.
5. Rehearsal Testnet with exact Mainnet parameters before genesis: yes (recommended) / no.

## 13. Not verified in this pass

The Anthropic lattice paper itself; any NIST statement on it; ARM/phone signing benchmarks for ML-DSA-65 and SLH-DSA-192s; propagation/red-rate effect of PQ-sized blocks on GHOSTDAG; T32 at 10^7–10^8 UTXOs; Kaspa's stated reason for skipping ML-DSA (primary article unavailable); exact hardware-wallet support for production PQ signing.
