# RQ Deep Review — PQ security, Kaspa trajectory and unresolved Qaspa choices

**Snapshot:** research collected 8–9 December 2026; implementation status rechecked at master `f294ded87468b69edb025a2bca72f7e541f284b6`. Earlier source analyses retain their exact cited revisions. Mining #34, Wallet #37 and Services #35 are now merged, including the import invariant remediation described in D19 §2.2. The audited crypto/PoW primitives and issuance parameters are unchanged across that integration. Non-normative supplement to existing RQ items; no new D-item, package, consensus rule or CI gate.

**12 December 2026 source-check correction:** §2.7 and the corresponding ZK summary/source captions now distinguish the September node release from the November SDK remediation. Current official Inline ZK and Based Apps docs explicitly deprecate the legacy verifier. Earlier source-specific snapshots below remain dated evidence. Current priorities and the owner-assigned review mode are in [Priorities and evolution](../PRIORITIES_AND_EVOLUTION.md) and [Decision Register §1b](../DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review).

**Pinned upstream snapshots**
- `kaspanet/kips` master: `d832dbd89347dcb16d3d83bf6755b081714cbcb2`.
- `kaspanet/rusty-kaspa` master: `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`.
- `michaelsutton/kaspa-ots-chain` master: `d04d0fd9e954c4d781154c7406402d7db5a502c3`.
- `aglov413/kaspa-pqv` main: `960d6ed24b8babe08f67d547ad3d3a2ab4121fe8`.

## 1. Executive findings

1. Kaspa's December PQ activity is broader than the earlier hash-queue + OTS summary: public discussion includes covenant-based OTS vaults, native hash-signature verification, hash-based STARK verifier work, and multiple UTXO commitment alternatives.
2. The inspected official KIP README lists active covenant/ZK/sequencing work (KIP-16/17/20/21), but no finalized PQ signature or UTXO replacement KIP. A prototype, discussion, testnet shadow run or tentative roadmap is not an adopted network protocol.
3. KOC1/KOC2 is a valuable experiment, not evidence Qaspa should replace ML-DSA. Its own README calls it experimental; its cryptography note says full human cryptographic review is pending.
4. KOC has a source-confirmable terminal-key invariant omission in KOC1 and open wallet liveness/design issues. This demonstrates how a good cryptographic primitive can be undermined by an incomplete covenant state transition; it does not demonstrate a mainnet exploit or invalidate hash-based signatures as a family.
5. LtHash, hash queue, dual commitments, SMTs and Utreexo solve different state/proof/update problems. "Hash based" is not a sufficient security or architecture classification.
6. ML-DSA-44 remains a reasonable Qaspa B candidate because it is standardized, stateless and has a reusable-key model. That is a provisional engineering preference, not a claim that lattice signatures are universally superior or that Qaspa's implementation is audited.
7. The most important uncertainty remains the complete security claim boundary. PQ transaction signatures do not make UTXO state commitment, pruning trust, historical validation, PoW, bootstrap, transport or wallet recovery PQ-secure.

## 2. What Kaspa is actually doing — status, not hype

### Official proposal status

At the inspected `kaspanet/kips` master, the README lists KIP-16 (ZK precompile), KIP-17 (covenants), KIP-20 (covenant IDs) and KIP-21 (partitioned sequencing commitment). It does not list a finalized PQ signature scheme or a finalized UTXO commitment replacement.

- KIP-17/20 supply covenant and lineage primitives; they are not PQ signatures.
- Historical KIP-16 text defines Groth16 tag 0x20 (not quantum-safe) and RISC0-Succinct STARK tag 0x21 (originally described as post-quantum). **Current implementation status is more nuanced:** KIP-16 itself remains Active and the generic OpZkPrecompile framework is live. However, merged rusty-kaspa PR #1176 marks the RISC Zero STARK 0x21 verifier types deprecated/unsound for new deployments while preserving the legacy 4.0.4 verifier only for consensus compatibility (see §2.7). This is proof verification, not a PQ transaction signature or UTXO commitment.
- KIP-21's `SeqStateRoot` is explicitly distinct from the UTXO commitment. It must not be mistaken for a MuHash replacement.
- A tentative roadmap and public research prototypes are not consensus approval.

Primary source: https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/README.md

### Observed workstreams

| Workstream | Evidence at snapshot | Maturity and caveat |
|---|---|---|
| Covenant OTS vault KOC1/KOC2 | Public Rust/Argent/Silverscript prototype; hash-chain one-time signature; sequential guard; KOC2 receive/credit flows. | Experimental repo; own README and crypto note require independent audit; open issues exist. |
| Native hash-signature verification | Public author discussion and author-reported speed comparison with script verification. | No finalized PQ KIP or released network-wide PQ verifier evidenced in inspected KIP index. Exact scheme, benchmark and consensus integration require verification. |
| ZK proof verification (KIP-16) | KIP-16 remains Active and specifies the OpZkPrecompile framework with Groth16 0x20 and RISC0 STARK 0x21. | PR #1176 marks the native STARK verifier implementation deprecated/unsound for new deployments while preserving legacy consensus verification; generic BN254 Groth16 0x20 is independent of the RISC Zero advisory but not PQ-safe. The 12 December recheck confirms current official Inline ZK and Based Apps docs explicitly mark 0x21 unsound/deprecated; the earlier discrepancy wording is superseded. Do not use legacy 0x21 in new deployments pending an explicitly reviewed replacement; proof verification does not protect transaction signatures or UTXO commitments. |
| UTXO commitment | Hash queue, LtHash shadow experiment, dual commitment and Merkle alternatives discussed. | No single reviewed replacement established by inspected official KIP index. |
| Migration plan | Tentative short-term sequencing described by Kaspa researchers. | Directional research, not a binding protocol/release commitment. |

Secondary discovery sources (not normative): https://kaspa-lens.com/kaspa/rnd-weekly/quantum-resistant-vault-prototype-needs-no-hard-fork-2026-w49 and https://kaspa.news/articles/hash-it-out-inside-the-hash-queue-designed-to-replace-muhash-in-kaspa-and-the-push-for-january

## 2.5 LtHash cryptanalysis — query cost is not the whole feasibility result

Rui Ding, Xiaorui Gong, Hao Jiang and Lili Tang, **"Two-Bit Lifting for Ternary SIS: Polynomial-Time Collision Attacks on LtHash"**, Cryptology ePrint 2026/2083 (preprint, 18 September 2026): https://eprint.iacr.org/2026/2083.

The paper improves a Regev/Chen–Liu–Zhandry-style attack on the ternary SIS problem underlying power-of-two LtHash groups. For LtHash16 with (N,d)=(1024,16), it estimates about 2^81 hash queries and at most about 2^101 scalar operations over F2. Those are attack-complexity estimates under the paper's model, not a practical chain exploit or a break of every LtHash parameterization.

**Crucial feasibility qualifier:** Sei Labs' analysis of the same paper reports that the exact LtHash16 construction requires at least 550^8 (about 2^72.83) distinct elements across the two colliding sets. It argues this is vastly beyond Sei's current state size. This is an interested-party analysis, not an independent proof of universal safety, but it demonstrates that the support requirement matters as much as the query count. Source: https://www.seilabs.io/research/securing-sei-assessing-the-relevance-of-the-lthash-collision-attack-to-the-sei-blockchain

**Qaspa-specific conditional calculation:** the D19 source audit sums the current Mainnet subsidy schedule to 28,376,242,445.420252 KAS. For a state reachable through valid history, positive output amounts imply \(N\le S_{live}/1\text{ sompi}\). If a separate cumulative issuance/DAA argument establishes this nominal schedule sum as an upper bound on \(S_{live}\), and each UTXO contributes one element, two such states have fewer than \(2^{62.30}\) elements combined. That is about **10.53 bits below** the \(550^8\approx2^{72.83}\) support requirement for the evaluated LtHash16 attack. The arithmetic comparison is conditional: this research has not proved the cumulative supply premise or its transfer from states reachable through valid history to all openings admitted by a snapshot verifier. D07 freeze, nonzero-output checks and absence of extra issuance alone do not replace those arguments. See the [D19/ML-DSA assurance check](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md). This comparison neither establishes LtHash safety nor justifies a new epoch-remapping design.

**Qaspa/Kaspa monetary-source parity:** the 426-entry subsidy table, month length, Mainnet deflationary start, pre-deflationary base subsidy, 10-BPS profile and Crescendo activation were checked against current upstream Rusty Kaspa master `68cf8a51`; these specific values are identical. The same nominal arithmetic is therefore reproducible for both profiles. Both transaction validators reject zero-valued outputs; neither that fact nor source parity supplies the missing cumulative state-supply and snapshot-opening arguments.

**Independent parameterized comparison:** Solana's [SIMD-0215 Accounts Lattice Hash proposal](https://github.com/solana-foundation/solana-improvement-documents/blob/1974773ff2279699b534e41934248c40a1413bfa/proposals/0215-accounts-lattice-hash.md) cites the same ePrint 2026/2083 attack: about \(2^{81}\) hash queries, upper bounds of \(2^{101}\) scalar operations and \(2^{88.45}\) bits of peak memory, and at least \(550^8\) total entries across the two colliding sets. Its proposal then applies Solana's \(u64\) capitalization cap: fewer than \(2^{64}\) nonzero accounts per state and fewer than \(2^{65}\) across two valid states, so this particular evaluated attack cannot fit. Qaspa's nominal-supply substitution would give fewer than \(2^{62.30}\) combined elements, but its cumulative-supply and snapshot-game premises remain unproved here. This is corroboration of the support-count interpretation, not a general proof or independent cryptanalysis; the actual Qaspa instantiation and any other attack family still need their own analysis.

A 64-bit count is numerically wide enough for the illustrative nominal-supply value (\(N<2^{64}\)); the unproved global bound prevents treating this arithmetic as a consensus-wide overflow proof, and width alone does not make the count correct. The count must be derived from the exact canonical unique-outpoint set represented by the element accumulator. The historical Qaspa IBD audit at `90cc0967` identified a unique-outpoint/store-consistency gap. Merged #34 now rejects duplicates and verifies the persisted-store MuHash before trusted publication. See [D19 §2.2](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md). This means the KIP's count-binding idea cannot be treated as a substitute for duplicate detection, canonical set semantics and store/accumulator consistency.

Therefore: do not treat unchanged LtHash16 as a strong second commitment from headline query count alone, and do not reject it without the support-bound calculation. Pin the exact Kaspa implementation/parameters, reproduce both the attack and support bound, calculate Qaspa's own maximum support, compare strengthened parameters and CPU/storage/pruning cost, and define mandatory dual-verification/mismatch semantics. A weak second fingerprint cannot upgrade the first merely by being present.

Kaspa R&D Weekly reports a two-node shadow test of MuHash+LtHash with negligible processing overhead at 10 BPS but about 2.2 GB extra pruned storage. This is secondary-reported author data, not an audited benchmark or security proof. Reproduce with exact code, retention horizon, encoding and pruning policy: https://kaspa-lens.com/kaspa/rnd-weekly/quantum-resistant-vault-prototype-needs-no-hard-fork-2026-w49

### A useful external comparator: Solana's LtHash proposal

Solana's public SIMD-0215 proposal is a concrete example of how to evaluate the same ePrint attack rather than relying on the query exponent alone:
- It proposes LtHash with BLAKE3, 2,048-byte output and arithmetic modulo 2^16 for account-state hashing.
- It explicitly notes that only accounts with nonzero lamport balances contribute, and that valid total capitalization fits in a u64. Therefore a valid state has fewer than 2^64 such accounts; two states together have fewer than 2^65 elements, far below the attack's 550^8 (~2^72.83) support requirement.
- On that bounded state model, the proposal argues the evaluated collision attack is infeasible for Solana's account hash. It also acknowledges a key trade-off: LtHash does not provide inclusion/exclusion proofs.

This is a valuable primary proposal and a more rigorous argument than saying "2^81 queries is too high". But it is **Solana-specific**: its u64 capitalization bound and nonzero-account inclusion rule do not automatically apply to Qaspa UTXOs. Qaspa needs its own owner-approved supply cap, minimum spendable output, zero-value UTXO rule, and exact mapping from each UTXO to LtHash elements. Do not copy Solana's conclusion or parameter choice without proving those invariants for Qaspa.

Primary proposal: https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0215-accounts-lattice-hash.md

### Solana SIMD-0215 is stronger evidence than the secondary summary — and still not a Qaspa design decision

I inspected the current primary proposal itself (SIMD-0215, blob `e1a275311c0297d8b7e024be968a350f219fcf01`) and its merged security-clarification PR #669. The proposal is marked **Activated**, not merely Draft/Proposed.

Exact construction:
- BLAKE3 XOF produces 2,048 bytes per account.
- The 2,048 bytes are interpreted as 1,024 little-endian `u16` lanes; updates use wrapping add/sub modulo 2^16.
- Each account digest commits to lamports, account data, executable flag, owner and pubkey; zero-lamport accounts contribute the zero vector.
- The aggregate is the modular sum of all account digests. It is mixed into every block's bank hash instead of the epoch account hash.
- The SIMD explicitly says the scheme does **not** provide inclusion/exclusion proofs and is consensus-incompatible at activation; nodes must precompute the state and snapshots should carry the aggregate.

The merged clarification for ePrint 2026/2083 records the attack cost (~2^81 hash queries, upper bounds ~2^101 scalar work and ~2^88.45 bits peak memory) and the support bound: two colliding states need at least 550^8 items total. Solana argues its u64 total-capitalization invariant bounds each state to fewer than 2^64 nonzero accounts, hence fewer than 2^65 across two states. This is the exact invariant chain behind its conclusion, not just a generic claim that its account count is "small".

**Qaspa transfer test:** this reasoning only transfers if Qaspa can prove the analogous invariants at consensus level: total spendable supply is fixed and bounded; every included UTXO has positive value; each UTXO maps to exactly one LtHash element; no tombstones, metadata, historical events or auxiliary records are included in the support set; and the attacker cannot make a single UTXO expand into multiple elements. Current Qaspa D07 does not yet fix the total supply, so the Solana proof cannot be copied today.

**Solana's activated follow-on integration (9 Dec 2026):** the primary proposal repository now confirms three separate but coordinated core changes as **Activated**, not merely proposed:
- [SIMD-0215](https://github.com/solana-foundation/solana-improvement-documents/blob/1974773ff2279699b534e41934248c40a1413bfa/proposals/0215-accounts-lattice-hash.md) introduces Accounts Lattice Hash into the bank/account-state commitment.
- [SIMD-0220](https://github.com/solana-foundation/solana-improvement-documents/blob/1974773ff2279699b534e41934248c40a1413bfa/proposals/0220-snapshots-use-accounts-lattice-hash.md) replaces the snapshot's Merkle account-state component with `accounts_lattice_hash.out()` (a 32-byte BLAKE3 digest of the 2,048-byte LtHash state). This makes snapshot validation depend on the same accumulator state rather than an independent Merkle account-state root.
- [SIMD-0223](https://github.com/solana-foundation/solana-improvement-documents/blob/1974773ff2279699b534e41934248c40a1413bfa/proposals/0223-removes-accounts-delta-hash.md) removes the redundant per-block Merkle Accounts Delta Hash from the bank hash after the full-state LtHash is integrated.

The official feature-activation verifier manifest also lists the corresponding feature IDs for all three proposals. This is stronger implementation-maturity evidence than Kaspa KIPs PR #50, which remains open/Proposed. It also makes the trade-off concrete: the activated Solana path uses one homomorphic state accumulator across bank and snapshot commitments, removes a separate Merkle delta commitment, and does not provide inclusion/exclusion proofs. It is an account-state design with Solana's own capitalization and account-lifecycle invariants, not a direct UTXO/GHOSTDAG template. For Qaspa, it strengthens the case for evaluating a complete state/snapshot lifecycle, but does not remove the need for a Qaspa-specific root game, selected-chain/reorg semantics, pruning import consistency or an independent proof review.

Solana's "Activated" status is meaningful precedent for an account-state accumulator, but it is not proof that the same primitive is correct for a GHOSTDAG UTXO set. Solana's bank/account transition model differs from Qaspa's selected-parent DAG, reward blue/red handling, pruning-point history and reorg journal. Qaspa must still solve those semantics and its own fixed-header attack game.

Primary sources:
- SIMD-0215 activated proposal: https://github.com/solana-foundation/solana-improvement-documents/blob/1974773ff2279699b534e41934248c40a1413bfa/proposals/0215-accounts-lattice-hash.md
- Merged clarification PR #669: https://github.com/solana-foundation/solana-improvement-documents/pull/669

## 2.6 Kaspa's tentative PQ plan — do not mistake it for an adopted roadmap

The 6 December R&D Weekly report records a tentative sequence: review/publish the Argent vault as a KCC; research faster opcode versions; implement "QuHash" on testnet-11 (not defined in the report); consider a SPHINCS+/SLH-DSA opcode; and consider Starknet STARK support. It also records debate about native versus covenant verification and whether to expose hash-chain and flexible sighash opcodes.

The report explicitly calls this plan tentative. The official KIP index does not show a finalized PQ transaction-signature or UTXO replacement KIP at the inspected revision. Track each step by primary KIP/PR/commit and distinguish author proposal, KCC draft, merged code, testnet deployment, mainnet activation and independent audit.

**Upstream activity re-check (9 December 2026):** the official `kaspanet/kips` master remains pinned at `d832dbd89347dcb16d3d83bf6755b081714cbcb2`; KIPs PR #50 remains open against master `e4ae2332117b5cb68bd6188e065ef885b6d17939`, so its epoch-bound LtHash/count-binding proposal is still not adopted. The newest relevant-looking `rusty-kaspa` PR #1192 (opened 7 December; draft) adds native SDK helpers for Schnorr signature-hash/input verification. Its stated algorithm remains Schnorr and it does not add a PQ signature or PQ transaction authorization. This is useful client-verification work, not evidence of PQ migration. Primary sources: https://github.com/kaspanet/kips/pull/50 and https://github.com/kaspanet/rusty-kaspa/pull/1192.

## 2.7 Critical upstream security correction: legacy RISC Zero STARK tag 0x21 is deprecated for new deployments

**12 December 2026 release/source correction:** node release `v2.1.0` points to `01b532e8b553523216471682649693af92f0fd16` and was published on 22 September 2026. The SDK update and legacy-verifier deprecation merged later, on 23 November, at `68bd2e91cddbdcdca5e59357344c7e26f2d6d97b`. The official comparison from that merge to the tag reports `behind` (17 commits), so the fix is not contained in `v2.1.0`. Current official [Inline ZK](https://docs.kaspa.org/programmability/inline-zk) and [Based Apps](https://docs.kaspa.org/programmability/based-apps) docs explicitly mark native STARK `0x21` unsound/deprecated and direct relevant new RISC Zero Groth16 applications to `kaspa-txscript-zk-sdk >= 2.2.0` and `RISC Zero >= 3.1.0`. These SDK requirements do not identify a newer node release. This correction supersedes the earlier release-assignment and present-tense documentation-discrepancy wording.

The earlier summary that treated tag `0x21` as an unqualified, currently recommended PQ verifier was too broad. KIP-16 remains marked Active in the official KIP index and its general OpZkPrecompile framework remains live; the specific legacy RISC Zero STARK implementation is a separate matter.

- RISC Zero published critical advisory [GHSA-g6qg-9j8p-7j87](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87) on 11 November 2026. It describes claim-digest substitution in the RISC Zero Groth16 wrapper/recursion path: a prover holding one valid receipt could cause an attacker-chosen `ReceiptClaim` (including image ID, journal and exit code) to be accepted. Patched components include `risc0-zkvm 3.1.0`, `risc0-groth16 3.0.6`, recursion circuit 4.1.0 and a new Groth16 trusted setup/verifying key. Older RISC Zero receipts must be regenerated for the patched system. This advisory affects the RISC Zero Groth16 path, not Kaspa's separate generic BN254 Groth16 tag 0x20.
- Kaspa merged [rusty-kaspa PR #1176](https://github.com/kaspanet/rusty-kaspa/pull/1176) to upgrade its RISC Zero Groth16 SDK to the patched 3.1.0/3.0.6 path and new verifying key. Separately, the same PR preserves native STARK tag 0x21 using a legacy verifier port of RISC Zero 4.0.4 for consensus compatibility, calls that legacy circuit unsound, and deprecates native STARK for new deployments. Do not conflate the two facts: the advisory's detailed claim-substitution vulnerability concerns the RISC Zero Groth16 wrapper/recursion path; the PR independently labels the legacy STARK circuit unsound. The PR reports byte-for-byte verification of the seven legacy verifier source files and 168 txscript/ZK SDK tests passing.
- Merged rusty-kaspa PR #1176 (merged after node release v2.1.0; current official guidance requires SDK >=2.2.0) updates the Groth16 SDK to RISC Zero 3.1.0 / Groth16 3.0.6 with the patched verifying key. It preserves the legacy `0x21` verifier through a byte-for-byte checked port of the old 4.0.4 recursion circuit solely for consensus compatibility; the PR explicitly calls that circuit unsound and deprecates it for new deployments. It also removes succinct builders/examples from the SDK.
- The official KIP index lists KIP-16 as **Active**. Current high-level Toccata Based Apps and Inline ZK docs explicitly mark native STARK `0x21` unsound/deprecated and warn against new deployments. The general opcode framework being Active is compatible with retaining a legacy verifier solely for old consensus data. The earlier claim that current docs still recommend `0x21` is superseded by the 12 December source check; no maintainer contact is needed.
- The generic BN254 Groth16 verifier (`0x20`) is independent of RISC Zero and explicitly unaffected by the RISC Zero advisory; it is nevertheless not post-quantum because of its pairing assumptions. The Ethereum Foundation's separate BN254 classical warning is a different claim and must not be conflated with GHSA.
- Therefore, **do not describe Kaspa as currently offering a usable native PQ ZK verifier for new deployments**. The old KIP-16 text still describes the original STARK path, but current docs and the merged implementation/security response supersede that old descriptive text for deployment status.

**Qaspa impact:** no direct change to the current Stage B ML-DSA payment signature decision. It materially changes any future ZK/rollup/proof-system plan: do not copy tag 0x21 or its legacy circuit into Qaspa; require a fresh verifier/proof system, pinned patched dependencies, independent circuit audit, negative claim-substitution tests, proof regeneration/migration policy and explicit deployment status. Keep RQ-14 separate from transaction-signature PQ and UTXO-state commitment PQ.

Primary sources:
- Advisory: https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87
- Kaspa merged fix/deprecation: https://github.com/kaspanet/rusty-kaspa/pull/1176
- Kaspa SDK upgrade issue: https://github.com/kaspanet/rusty-kaspa/issues/1173
- Current Kaspa source map: https://docs.kaspa.org/programmability/references
- Current script pricing/deprecation warning: https://docs.kaspa.org/programmability/script-pricing
- Current ZK guidance: https://docs.kaspa.org/programmability/inline-zk

## 2.8 Hash-queue UTXO commitment — primary design note and unresolved proof obligations

The design is now available as a primary author gist: https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0. Treat it as a proposal, not a consensus specification or independent audit.

The note specifies:
- append `+x` for creation and `-x` for spend, where x commits to outpoint and complete UTXO encoding;
- each spend inspects at most six queue-front entries, drops stale negative/positive pairs and rotates still-live positives to the tail;
- the header root combines head hash, queue length and tail hash; the note suggests BLAKE2b-256 outer root plus BLAKE2b-384 record/link hashes;
- pruning-point sync opens the ordered event history and live records batchwise, newest-first, checking each batch boundary against the committed root;
- a stated bound of at most 2N+2 queue entries for N live UTXOs, under the note's assumptions;
- initial queue creation in outpoint order; each block starts from selected parent's queue and applies net removals then net additions in outpoint order;
- two materialized queues, virtual/pruning-point UTXO sets and a per-block journal; queue and UTXO updates must commit atomically.

**Strong properties:** the fixed-root opening argument is hash-based; batch verification can reject a bad snapshot earlier than a whole-list download; the cleanup work per spend is bounded in the proposed rule; a deterministic selected-parent/order rule is explicitly described.

**Critical open obligations before calling it consensus-ready:**
1. Prove the 2N+2 bound for all valid sequences and define exact assumptions (one create/one spend per outpoint, no zero/duplicate semantics, netting rules). The gist provides an induction sketch, not independent proof.
2. Prove queue state is a deterministic function of the full consensus history including selected-parent transitions, mergeset ordering, blue/red rewards, multiple spends/creates in one block and reorgs. Same live UTXO set can intentionally have different roots; this is a history commitment, not a set-only accumulator.
3. Define the activation boundary: how new nodes validate old MuHash commitments and how old nodes behave after activation. Preserve historical header validation; prove no attacker can exploit an unverified bridge from old commitment to new queue root.
4. Prove queue journal rollback/forward is atomic across crash, pruning-point advancement and selected-parent reorg. Specify retained consumed-prefix bytes/reference lifetime and database batch boundaries.
5. Verify snapshot opening is complete and canonical: every live digest maps to exactly one unique outpoint/full UTXO; no omitted live entries, duplicate records, alternate encodings, malformed lengths or cross-domain ambiguity.
6. Evaluate adversarial queue growth near the claimed 2N+2 bound, including spend-near-tail patterns, mass spends, low churn and long periods without cleanup. Confirm worst-case disk and replay time, not only average traffic.
7. Benchmark full-history event storage, two materialized queues, rollback journal, snapshot bandwidth and CPU against MuHash and SMT using identical retention policies and realistic UTXO distributions.
8. Independently audit the cryptographic reduction for a fixed accepted header/root and the consensus encoding/domain separation. A hash-only design still relies on collision/second-preimage properties and correct state transition logic.
9. Clarify the suggested BLAKE2b-384 vs BLAKE3 options: BLAKE3's 48-byte output does not imply a 384-bit internal chaining state. Select a hash based on a stated quantum/classical security target and implementation analysis, not digest output length alone.

### Consensus-changing optimizations in the proposal must not be treated as implementation details

The primary design note explicitly distinguishes:
- **Same-root parallelization:** partition work only where the parent queue has at least 6s entries; workers must preserve the baseline per-spend six-entry cleanup and append order. This is intended to reproduce the baseline root.
- **One cleanup pass per block:** append all net spends/creates and scan once. The note explicitly says this can change the root. It is a different consensus algorithm, not a performance-only refactor.
- **Paged hashing:** page hashes are folded into the tail in order; the note explicitly says this format produces a different root from the per-event baseline.

These must be treated as separate consensus variants. If Qaspa ever prototypes either variant, pin a distinct versioned algorithm and activation rule, publish cross-implementation vectors, and test that every node derives the same root for identical DAG history. Never silently substitute an optimization into the baseline rule.

### External reproduction and independent criticism (secondary evidence)

A 6 December 2026 Kaspa News investigation describes a separate small program built from the proposal note. It reports more than 900,000 create/spend operations across random, bursty and steady traffic plus full drains; reconstructed coin lists and both endpoint hashes matched in those tests. The article reports normal queue occupancy at 68–84% of the stated limit and a deliberately adverse spend-near-tail pattern at 99.3% (888 entries for 446 live coins). It also calls out the history-dependent root, two queue copies and rollback log as storage costs. This is useful independent reproduction evidence for the algorithmic invariants, but it is not production Rust/RocksDB, formal verification, adversarial cryptanalysis or a consensus audit. Source: https://kaspa.news/articles/hash-it-out-inside-the-hash-queue-designed-to-replace-muhash-in-kaspa-and-the-push-for-january

The same article records public criticism from Kaspa cryptographer Shai Wyborski: the goal and MuHash-to-new-root transition must be defined, and old blocks' MuHash fingerprints must remain safely verifiable so an attacker cannot forge a chain by exploiting the transition. Treat this as an attributed expert concern reported by a secondary outlet, not as a completed formal review. It reinforces obligations 2–4 above.

**Provisional view:** hash queue is a serious and unusually concrete candidate, and its bounded cleanup/snapshot design merits a reproducible Rust/RocksDB prototype. It is not yet demonstrated to be safer/faster end-to-end than MuHash or a Merkle design. The unresolved history/activation/reorg/journal proof obligations are consensus-critical. Do not select it for Qaspa or the MVP from the gist or a synthetic Python test alone.

Primary design note: https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0

## 2.9 Hash security: choose the attack game and target, not just a digest length

A further review is needed before selecting BLAKE2b/BLAKE3/SHA-2/SHA-3 parameters for a state commitment.

- IETF [RFC 9958 (June 2026)](https://datatracker.ietf.org/doc/html/rfc9958) distinguishes the quantum impact on public-key cryptography from symmetric/hash primitives: Shor threatens discrete-log/factoring assumptions, while hash functions face a lower and different quantum threat, principally search speedups. It explicitly warns that "PQC" normally refers to asymmetric algorithms, not hash functions.
- NIST [IR 8547 (October 2026)](https://csrc.nist.gov/pubs/ir/8547/final) uses security categories based on concrete attack types. Its table classifies collision search on SHA-256 as category 2 and SHA3-384 as category 4; its hash table lists classical collision strengths 128 bits for SHA-256/SHA-512/256, 192 bits for SHA-384, and 256 bits for SHA-512. Do not mix these classical strengths with a claimed quantum query complexity or with a particular commitment's full attack game.
- The BLAKE3 specification says BLAKE3 targets **128-bit security for all its stated goals** (preimage, second-preimage, collision and indifferentiability), despite a 256-bit default output and 256-bit key. Therefore, choosing a 48-byte BLAKE3 XOF output does not automatically establish 192-bit collision security. The output length, internal construction, proof model and target security must be reviewed together. Source: https://github.com/BLAKE3-team/BLAKE3-specs/blob/master/blake3.tex
- Hash-queue note's suggestion of BLAKE2b-384 record/link hashes and BLAKE2b-256 root is a proposal, not a proven parameter choice. Evaluate the exact domain-separated composition and whether the root, record links and header commitment require collision, second-preimage, preimage or binding security under different adversarial capabilities.

**Required common hash analysis for Qaspa**
1. Separate collision resistance, second-preimage resistance, preimage resistance, target collision, chosen-prefix collision, and binding to a previously fixed accepted header. The attacker's goal and whether they can choose both states before or after a header is fixed materially changes the relevant game.
2. Model quantum oracle access, query complexity, circuit depth, serial quantum time, memory, parallelization and classical preprocessing. Do not report only a single (2^{n/3}) or (2^{n/2}) exponent as if it were a practical wall-clock estimate.
3. Include multi-target effects across many headers, snapshots, queue records and years of operation; include domain separation and cross-protocol/cross-chain reuse.
4. Compare BLAKE2b-256/384/512, SHA-384/512, SHA3-384/512 and any BLAKE3 XOF variant against the same formal goal and implementation profile. Treat the BLAKE3 spec's own 128-bit target as an important counterweight to "longer output means more security".
5. Measure performance on Qaspa minimum hardware and verify exact consensus encoding, endianness, personalization/keyed mode and domain tags with independent vectors.
6. Ask an independent cryptographer to review the concrete construction and target security; standards tables alone do not prove a custom accumulator secure.

**Provisional implication:** do not freeze hash-queue digest choices or advertise a quantum security level until the exact commitment security game and hash composition are independently reviewed. This is a research/parameter question, not a request to replace the current MVP hash functions automatically.

### Separate classical cryptanalysis warning: BN254 (do not mislabel it as a quantum break)

On 6 December 2026, the Ethereum Foundation published a direct security warning that BN254 should now be treated as insecure **even against classical, non-quantum attackers**, for systems relying on that curve. It explicitly says Ethereum L1 and ordinary ETH/token wallets are not affected; it calls out applications and proof systems that rely on BN254. Primary source: https://blog.ethereum.org/en/2026/12/06/bn254-security-warning

This changes how Qaspa should discuss Groth16:
- BN254 pairing-based Groth16 is not PQ-safe because its elliptic-curve assumptions are vulnerable to Shor in a sufficiently capable quantum model.
- The December 2026 EF warning is a separate classical security concern, not evidence that a quantum computer broke BN254 and not evidence of a direct vulnerability in Qaspa (which has not adopted a BN254 proof verifier for Stage B).
- Keep the RISC Zero GHSA, Kaspa legacy STARK deprecation, generic BN254 pairing concerns and future quantum threats as four distinct evidence records. Do not collapse them into one cause.
- Any future Qaspa proof verifier using BN254 should be excluded from a new deployment pending independent review of the concrete attack behind the EF warning, its affected constructions/parameters, and migration/verification implications. This is not a reason to add ZK to B.

Secondary reporting about broader BLS12-381 concerns and alleged undisclosed cryptanalytic advances remains unverified public reporting; do not promote it to a primary security fact or alter Qaspa consensus based on rumor alone.

## 2.10 Cross-chain comparison: Bitcoin and Ethereum show different migration trade-offs

Kaspa should not be evaluated in isolation. The current primary/official public directions illustrate three different approaches, none of which Qaspa should copy blindly.

### Bitcoin — reduce long-exposure key risk before PQ signatures exist

- [BIP-360 P2MR](https://bitcoin.org/bip/360/) is a **Draft** output type that removes Taproot's quantum-vulnerable key-path spend while retaining script-tree spending. It is intended to reduce long-exposure public-key risk; it does not provide a PQ signature and does not stop short-exposure attacks during the mempool window.
- [BIP-361](https://bitcoin.org/bips/) is also listed as Draft and proposes a phased legacy signature migration/sunset; the tracker says neither BIP is activated and a separate PQ signature proposal remains necessary.
- The trade-off: a migration-friendly output type can reduce exposure without inventing a new signature, but it does not make the chain fully PQ-safe and may add script/witness and wallet migration complexity.

Qaspa relevance: our address/key design should distinguish public-key exposure, long-lived outputs and short-lived spend authorization. However, Qaspa's Stage B uses explicit PQ authorization, so a Bitcoin-style script-only mitigation is not a substitute. Consider it only as a layered defense if a concrete exposure gap is found.

### Ethereum — multi-layer migration with hash-based signatures and aggregation

- The Ethereum Foundation's [PQ team roadmap](https://pq.ethereum.org/) treats the transition as several independent layers: execution/account signatures, validator consensus signatures, data-availability commitments and ZK proof systems.
- The current direction includes leanXMSS hash-based validator signatures plus leanVM aggregation, account abstraction/Frame Transactions for wallet migration, and hash-based commitments for blobs. The EF's 2 December 2026 goal is to help reach PQ security before end-2027; it is a goal, not a confirmed upgrade date.
- The EF's 23 November 2026 [PQAI post](https://blog.ethereum.org/2026/11/23/pqai-0) explicitly prioritizes hash-based cryptography and formal verification, noting the size/aggregation burden and the need to verify core components against specifications.

Trade-offs for Qaspa:
- Hash-based stateful signatures can reduce reliance on lattice assumptions but create strict one-time state, rollback, backup, multi-device and aggregation burdens. leanXMSS is not a drop-in replacement for ML-DSA-44.
- leanVM aggregation may reduce bandwidth/verification burden but adds a proof system, verifier and circuit security surface. Do not introduce it unless Qaspa actually needs validator signature aggregation; Qaspa is PoW, not a large BLS validator set.
- Ethereum's four-layer framing is useful: Qaspa must state separately what protects spending authorization, consensus/reward validity, UTXO state, network bootstrap and any future proof systems.

### Ethereum roadmap nuance: distinguish the near-term goal from full protocol completion

The current Ethereum material contains two time horizons that should not be collapsed:
- The Ethereum.org quantum-resistance page says the EF aims to help Ethereum reach post-quantum security **before end-2027**, explicitly calling this a goal rather than a confirmed upgrade date. Its milestone table is illustrative and may change.
- The EF's 7 September 2026 protocol-priorities post says the minimum-viable PQ (MV-PQ) contingency milestone is J*, while full post-quantum readiness is L*, with the Strawmap planning a much later cadence (December 2029 in that snapshot). It explicitly says MV-PQ is a temporary safeguard with reduced guarantees, not full PQ completion.
- The EF PQ portal describes execution, consensus and data layers separately: PQ account auth, validator leanXMSS/leanVM aggregation, and PQ blob/data-availability work. Its roadmap reflects rough architecture consensus and remains subject to open governance.

**Interpretation:** end-2027 is the EF's stated goal for helping Ethereum reach a post-quantum security posture; it must not be presented as a guaranteed full end-to-end migration date. The 2029 L* snapshot is a longer-horizon full-readiness planning target, not a fixed fork commitment. For Qaspa, copy the useful layer decomposition and staged migration discipline, not Ethereum's PoS validator-signature aggregation stack.

Sources:
- https://ethereum.org/roadmap/security/quantum-resistance/
- https://pq.ethereum.org/
- https://blog.ethereum.org/2026/09/07/protocol-priorities

### Comparative maturity snapshot (8 Dec 2026)

| Ecosystem | Public direction | Maturity evidenced | What it does NOT prove |
|---|---|---|---|
| Kaspa | KIP-16 Active opcode framework; legacy RISC Zero STARK 0x21 verifier deprecated for new deployments (§2.7); P2MR exposure-hardening proposal PR #37 (§2.13); separate P2SH/P2PKH wallet-convention Draft PR #48 (§2.14); open epoch-bound LtHash PR #50; draft Schnorr SDK verification PR #1192. | Public experimental repos, open proposals and merged SDK/security response; no final PQ transaction-signature/UTXO replacement migration evidenced. | Not a complete PQ network migration or an adopted final architecture. |
| Bitcoin | BIP-360 P2MR and BIP-361 legacy signature migration proposals. | Draft proposals; not activated. | No deployed PQ signatures or complete protection from short-exposure attacks. |
| Ethereum | leanXMSS/leanVM, account abstraction, hash-based blob commitments and multi-client interop. | EF states an end-2027 goal for PQ posture; its September protocol-priorities snapshot places temporary MV-PQ at J* and full L* readiness later (2029 Strawmap planning snapshot). | Neither date is a confirmed fork promise; MV-PQ is explicitly a reduced-guarantee temporary safeguard, not full PQ completion. |
| Qaspa | ML-DSA-44 Stage B candidate; separate research on state commitment and chain identity. | Candidate implementation plus open independent review/qualification; no public Mainnet launch. | Cannot claim full-L1 PQ security from payment signatures alone. |

Primary sources:
- Bitcoin BIP-360: https://bitcoin.org/bip/360/
- Bitcoin BIP index (BIP-360 and BIP-361 statuses): https://bitcoin.org/bips/
- Ethereum PQ roadmap: https://pq.ethereum.org/
- Ethereum PQAI post, 23 Nov 2026: https://blog.ethereum.org/2026/11/23/pqai-0
- Ethereum quantum-resistance roadmap: https://ethereum.org/roadmap/security/quantum-resistance/

## 2.11 Proof-of-work is a separate quantum-risk surface

PQ transaction signatures do not make Qaspa's PoW quantum-resistant. A quantum miner may apply Grover-style search to nonce/header candidates, but this is not the same attack as Shor against ECDSA/EdDSA, and it is not an automatic 2x hashrate multiplier.

Evidence and limitations:
- RFC 9958 says no quantum algorithm is known to break the underlying security properties of unstructured hash functions; generic quantum search is the relevant known speedup class, not a Shor-style polynomial-time break. https://datatracker.ietf.org/doc/html/rfc9958
- NIST IR 8547 (Oct 2026) explicitly evaluates hash collision and preimage security separately and places SHA-256 collision search in Category 2 and SHA3-384 collision search in Category 4 under its security-category model. These categories are not direct PoW hashrate multipliers. https://csrc.nist.gov/pubs/ir/8547/final
- The 2023 paper "Conditions for advantageous quantum Bitcoin mining" models a single quantum miner in a classical Bitcoin network and finds advantage depends on quantum iteration cost, speed, energy/cost and measurement interval; the model's "peaceful miner" optimum is not a universal constant and Bitcoin's 10-minute block interval does not transfer to Qaspa. https://doi.org/10.1016/j.bcra.2023.100141
- ASIC kHeavyHash performance, energy, fabrication/supply, rental market and pool concentration remain classical operational advantages; they must be compared separately from theoretical quantum Grover search.

### Recent non-Grover nonce-search proposals — a claim to audit, not a settled counterexample

Two recent papers deserve explicit tracking alongside the PRX Quantum 2026 Bitcoin/SHA-256 assessment:

- Young-Hoon Park, *Big Step: A fast quantum algorithm for nonce discovery in Proof-of-Work blockchains*, ICT Express 12(1), 2026, pp. 1–5, [DOI 10.1016/j.icte.2025.11.023](https://doi.org/10.1016/j.icte.2025.11.023). Its abstract proposes a non-unitary quantum operator that directly generates a superposition of valid nonces without iterative Grover amplification.
- Yeonsong Suh and Younghoon Park, *Enhancing Bitcoin Mining Using Quantum Search Space Expansion and Non-Unitary Operator*, ICUFN 2026, pp. 1090–1096, [DOI 10.1109/ICUFN69619.2026.11628728](https://doi.org/10.1109/ICUFN69619.2026.11628728). Its abstract expands the search space to include the Bitcoin extra nonce and timestamp, and proposes a non-unitary diffusion procedure to reduce iterative amplification and classical/quantum reinitialization.

These are published journal and conference papers. The public material retrieved in this pass exposes the abstracts and bibliographic metadata, not enough of the full circuit derivation to validate the claimed advantage. Their abstracts do **not** provide a directly comparable, independently reproduced fault-tolerant runtime/energy estimate against ASIC mining.

**Core physical/computational questions before accepting the claimed shortcut:**

1. A non-unitary linear map is not a deterministic gate in a closed quantum circuit. Its physical realization must be specified as a measurement/postselection branch, a quantum channel, or a unitary dilation with ancillas. State the success probability, normalization, measurement outcomes, reset cost and expected number of repetitions.
2. The paper must account for the probability of producing a valid nonce, not only the gate count conditional on the desired postselection outcome. A low-probability branch can erase a per-run gate/depth improvement.
3. Explain precisely which oracle/query lower bound is being avoided, and why the method does not violate the unstructured-search lower bound under the same black-box model. If it exploits structure, state the structure and its validity conditions.
4. Compare complete expected resources: state preparation, non-unitary implementation, oracle, diffusion, measurements, postselection failures, classical feedback, logical qubits, Toffoli/T count, depth, error correction, wall-clock latency and energy.
5. Reproduce the same analysis against the PRX Quantum Bitcoin/SHA-256 model, not a different baseline. The PRX result is not a mathematical impossibility theorem; it is a hardware/resource assessment under stated assumptions. A new circuit claim needs a comparable or stronger accounting.

**Qaspa transfer is not automatic.** The 2026 paper expands Bitcoin's extra nonce and timestamp. Qaspa's fixed-template nonce domain is 64 bits; timestamp is a separate header input, and changing the transaction/parent template changes pre-PoW hash and therefore the kHeavyHash matrix. The matrix is fixed only while the pre-PoW hash is fixed. A search-space expansion that is cheap for Bitcoin's coinbase Merkle path may require a new Qaspa pre-PoW hash and matrix setup for each changed template. The non-unitary operator must be instantiated for Qaspa's exact cSHAKE → fixed matrix transform → cSHAKE oracle and its accepted timestamp/template constraints.

**Disposition:** do not dismiss these papers, but do not treat their abstracts as evidence that Grover's cost or the PRX hardware conclusion has been overcome. Request the full circuit and success-probability derivation, reproduce it independently, then compare with the exact kHeavyHash oracle and Qaspa GHOSTDAG accepted-blue-work economics. Until then, retain kHeavyHash and keep the quantum-PoW question as research/monitoring, not an MVP change.

### Exact kHeavyHash circuit boundary from the Rusty Kaspa implementation

**Qaspa fork parity:** the current Qaspa master source was checked against the pinned upstream master. Qaspa and upstream have byte-identical blobs for `consensus/pow/src/matrix.rs` (`439cecea`), `consensus/pow/src/xoshiro.rs` (`c664a7c6`) and `crypto/hashes/src/pow_hashers.rs` (`9af70962`). The relevant `State::new` / `calculate_pow` implementation in `consensus/pow/src/lib.rs` is also text-identical, although that whole file differs elsewhere due to Qaspa-specific changes. This confirms that the fixed-matrix and u64 nonce-domain conclusions apply to Qaspa's inspected current master, not merely to upstream by analogy. Qaspa source: [matrix](https://github.com/qaspa-org/qaspa/blob/bc8f0e04983adb68fb9f4f6d0d1bff3ff7835f75/consensus/pow/src/matrix.rs), [XoShiRo](https://github.com/qaspa-org/qaspa/blob/bc8f0e04983adb68fb9f4f6d0d1bff3ff7835f75/consensus/pow/src/xoshiro.rs), [PoW hashers](https://github.com/qaspa-org/qaspa/blob/bc8f0e04983adb68fb9f4f6d0d1/crypto/hashes/src/pow_hashers.rs), [PoW state](https://github.com/qaspa-org/qaspa/blob/bc8f0e04983adb68fb9f4f6d0d1/consensus/pow/src/lib.rs).

I checked the normative implementation rather than relying on third-party summaries that often label the matrix step “GF(16)”. At upstream Rusty Kaspa master `68cf8a51`, the implementation is in [PowHash/KHeavyHash](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/crypto/hashes/src/pow_hashers.rs), [matrix generation and heavy transform](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/pow/src/matrix.rs), and [XoShiRo256++](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/pow/src/xoshiro.rs).

The actual work path is:

1. `PowHash::new(pre_pow_hash, timestamp)` initializes the cSHAKE256 `ProofOfWorkHash` state, absorbs the 32-byte pre-PoW hash and timestamp; `finalize_with_nonce(nonce)` absorbs the nonce and runs Keccak-f[1600]. This corresponds to the 80-byte work order (pre-PoW hash, timestamp, 32 zero padding bytes, nonce).
2. `Matrix::generate(pre_pow_hash)` seeds XoShiRo256++ from the 32-byte pre-PoW hash and generates a 64×64 matrix of 4-bit coefficients. It rejects matrices that fail the implementation's rank-64 test.
3. `Matrix::heavy_hash` converts the 32-byte PoW digest into 64 nibbles, computes 64 rows of 64 coefficient×nibble products, accumulates each row, shifts the result right by 10, packs the output nibbles and XORs them with the PoW digest.
4. The result is passed through cSHAKE256 `HeavyHash` (Keccak-f[1600]) to produce the final 256-bit PoW hash.

**Critical quantum-model nuance:** the 64×64 matrix is seeded only by `pre_pow_hash`, not by timestamp or nonce. For a fixed block template / pre-PoW hash, the matrix is therefore fixed and can be generated once classically before a Grover search over nonce candidates. A reversible Grover oracle does **not** need to regenerate XoShiRo state and re-run the matrix rank test on every iteration. It still needs a reversible initial cSHAKE/Keccak computation, the fixed-matrix reversible 64×64 transform, final cSHAKE/Keccak, comparison with the target, and uncomputation of all scratch state. This substantially narrows the circuit-estimation task compared with naively treating the whole miner job setup as part of every oracle call.

**Nonce-domain qualification:** the exact consensus PoW state constructor derives the pre-PoW hash with `hash_override_nonce_time(header, 0, 0)`, reads the target from `header.bits`, and initializes the PoW hasher with the header timestamp. Its `calculate_pow` method accepts a `u64` nonce. Therefore one fixed template and timestamp expose exactly a 64-bit nonce search domain, not an unbounded 256-bit domain. Miners obtain further work by changing the timestamp or the block template; the latter changes the pre-PoW hash and requires a new matrix setup. Any Grover model must distinguish search over one fixed 2^64 nonce domain from sequential/joint search over protocol-valid timestamps and new templates. If expected work exceeds 2^64 trials at a fixed timestamp, that nonce domain may contain no valid result at all; Grover cannot find a solution that does not exist. A generic 2^128 Grover query figure must not be quoted until the actual finite search domain, number of solutions, allowed timestamp window and cost of generating new valid templates are defined. Source: [consensus PoW state](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/pow/src/lib.rs).

**Do not describe the matrix arithmetic as GF(16).** The Rust implementation stores coefficients in `u16` but constrains each to 0–15; it multiplies coefficient×nibble as ordinary small integers, accumulates each row in an integer sum, shifts by 10 and retains the low nibble. The rank test is implemented using floating-point Gaussian elimination with `EPS=1e-9`, not Gaussian elimination in the finite field GF(16). A reversible circuit model must reproduce these exact integer/bit-level semantics, including the rank-selected public matrix distribution; substituting a textbook GF(16) matrix multiply would be a different PoW.

One forward kHeavyHash evaluation contains 2 Keccak-f[1600] permutations and a fixed-coefficient 64×64 small-integer matrix/vector transform. A clean reversible predicate also needs target comparison and inverse/uncomputation work; the two forward permutations are not the complete oracle cost. The transform contains 4,096 small coefficient×nibble terms and 64 row accumulations; each raw row sum is bounded by \(64·15·15=14{,}400\), so a 14-bit unsigned accumulator is sufficient before the prescribed shift. This is a structural decomposition only, **not** a gate/qubit/depth estimate. The exact reversible synthesis, Toffoli/T count, logical depth, error-correction overhead and physical energy remain unmeasured.

**Qaspa-specific unresolved questions**
1. Define the exact PoW search space and oracle for kHeavyHash: which header fields/nonce are variable, whether each Grover iteration requires a reversible kHeavyHash circuit, and the logical gate/qubit/depth cost of that circuit.
2. Model a quantum miner's measurement cadence against Qaspa's target block interval, GHOSTDAG mergeset/blue-red acceptance, DAA response and propagation delay. Include stale-work probability and lost work on every measurement.
3. Compare quantum and classical miners by cost per accepted blue block / expected reward, not raw hashes per second. Include electricity, quantum error correction, coherent runtime, circuit depth, parallel quantum devices, classical ASIC fleet and pool payout variance.
4. Evaluate a mixed fleet and adversarial sudden entry: quantum miner has a small share initially, scales hardware, rents/controls a pool, or targets propagation/withholding instead of raw PoW.
5. Test whether any proposed "quantum-resistant PoW" would actually improve security after ASIC centralization, energy costs and implementation/activation complexity. Do not assume a different hash or larger digest alone solves Grover search.
6. Keep the security claim layered: PQ spend authorization, state commitment, PoW search economics, bootstrap/checkpoints and network resilience require separate threat models.

**Provisional implication:** retain kHeavyHash for the current MVP. The best current primary comparative evidence argues Bitcoin SHA-256 mining is not practically threatened by Grover under modeled architectures; this materially lowers the general concern. Qaspa-specific uncertainty remains because no equivalent kHeavyHash/GHOSTDAG model is cited. Do not add a PoW replacement or quantum-specific consensus change from a generic Grover exponent. This is Mainnet monitoring/research, not a Testnet feature.

## 2.12 New upstream LtHash proposal #50 — critical review, not endorsement

As of 9 December 2026, Kaspa's KIPs repository has an open non-draft PR [#50, "Epoch-Bound LtHash State Commitments and Threat Mitigation"](https://github.com/kaspanet/kips/pull/50), head `f2981bca`. It adds a proposed KIP-XXXX, status **Proposed**, and is not merged or an adopted consensus rule; GitHub shows zero review submissions and no PR discussion comments at this check. The proposal cites the 2026 LtHash attack and proposes pruning-point epoch remapping, a 64-bit count binding and DAG-derived domain entropy. Its current diff is a short architecture proposal plus a work-in-progress shadow-accumulator branch, not a tested or reviewed production implementation. The separate P2MR #37 (`cdafc967`), P2SH/P2PKH #48 (`b031344f`), DAGKnight UMC #1186 (`a211307a`), Falcon verifier #761 (`e0d3796`, Draft), and Schnorr SDK helper #1192 (`bf8d5ba`, Draft) remain unmerged. The #1186 UMC is DAGKnight conflict-zone vote-state, not UTXO commitment. This is a material upstream research direction, not an adopted PQ migration.

The proposal combines:
1. deterministic epoch rotation at pruning-point boundaries;
2. remapping the entire UTXO set under a new element-to-vector mapping each epoch;
3. binding a 64-bit element count into the final digest;
4. deriving domain-separation entropy from collective DAG/mergeset data while excluding fields directly controlled by one miner;
5. asynchronous full-state remapping and incremental updates within an epoch.

**Potentially useful ideas**
- Explicitly binds the element count rather than assuming an additive accumulator alone distinguishes multisets with different cardinality.
- Recognizes offline precomputation against a static public mapping as a separate threat.
- Attempts to use an existing consensus epoch boundary rather than local operator configuration.
- Acknowledges that remapping and database-state transitions must be deterministic and performance-sensitive.

**Critical unresolved assumptions / possible failure modes**
1. **Unpredictability is not implied by "collective mergeset".** All public DAG history is observable. Miners can choose transactions, withhold blocks, influence mergesets and potentially grind candidate histories. Need a formal bias-resistance argument and a concrete entropy source whose min-entropy remains high under adversarial block production. "No single participant controls the whole mergeset" is not a proof that no coalition can bias the value.
2. **Epoch timing does not by itself stop offline work.** If the next epoch's mapping can be predicted from already-public state, the attacker can precompute. If the entropy is only revealed at the boundary, analyze whether a miner can withhold/reorder/choose the boundary block or grind candidate pruning points. Quantify the attacker's preparation window and success probability.
3. **Full-state remapping is consensus-critical.** Asynchronous execution is an implementation strategy, not permission for nodes to temporarily accept different roots. Specify a deterministic activation boundary, required state availability, behavior for lagging nodes, crash recovery and how blocks are validated while remapping is incomplete.
4. **Count binding solves only a narrow cardinality ambiguity.** It prevents a different total element count from trivially sharing the same final digest, assuming the count is correctly derived and committed. It does not prove each element is a valid unique UTXO, prevent a same-count algebraic collision, validate outpoint/value/script encoding, or prove snapshot completeness. Those remain separate consensus invariants.
5. **The repetition-padding example needs an adversarially valid state model.** A UTXO database should be keyed by unique outpoint. Repeating the same key-value row 2^16 times may be rejected by uniqueness/duplicate-key rules before accumulator validation. The proposal correctly says commitment-level protection should not rely only on DB sanity flags, but must demonstrate a valid consensus state in which the padding vector can actually be introduced.
6. **64-bit count safety needs an explicit bound.** State the maximum possible number of elements and show overflow is impossible under consensus supply, output minimums and any non-UTXO records. A 64-bit integer is not a proof of infeasibility absent that bound.
7. **Domain remapping and element-count binding are orthogonal.** Count binding does not strengthen the lattice assumption for equal-cardinality collisions; epoch rotation only reduces precomputation if entropy is unpredictable and cannot be ground.
8. **Prime-modulus lanes are not automatically safer.** Parameter changes require a new SIS/lattice security analysis, uniform mapping proof and performance measurements; "prime" is not a security argument.
9. **Pruning-point boundaries may be awkward epochs.** Prove deterministic treatment under GHOSTDAG/pruning-point changes, bootstrap, pruning, selected-parent reorgs and recovery from older snapshots. Do not assume pruning-point history is a free immutable entropy beacon without proving its adversarial bias properties.
10. **No security proof is provided by a proposed KIP.** Require a formal reduction/attack analysis, independently reproducible code, adversarial DAG simulator and end-to-end benchmarks before adoption.

**Qaspa conclusion:** PR #50 is a useful upstream signal and a research input for RQ-01, but not a reason to choose LtHash, epoch remapping or count binding for Qaspa now. Keep the current decision boundary: D07 supply/min-output rules and D19 fixed-header UTXO threat model must be closed; compare this proposal against MuHash, hash queue and SMT using the same formal security game and GHOSTDAG adversarial model.

Primary source: https://github.com/kaspanet/kips/pull/50
Proposed draft file: https://github.com/kaspanet/kips/blob/f2981bcad763fa664064fc1b8e2fc84e22ea143f/kip-XXXX.md

### 2.12a Separate DagKnight LtHash shadow experiment — source audit, not adoption

A second upstream-adjacent artifact must be kept distinct from KIPs PR #50: the public fork branch [aglov413/rusty-kaspa, dk-lthash-shadow](https://github.com/aglov413/rusty-kaspa/tree/4c817b89758f35dc0e93133e5a37208b629d3be3/crypto/lthash), exact head `4c817b89758f35dc0e93133e5a37208b629d3be3`. PR #50 cites this branch as a work-in-progress reference implementation; the branch is not itself a merged upstream implementation or an adopted KIP.

**The implementation is explicitly unaudited and non-consensus.** Its own README says no cryptographer has reviewed the parameter choice or security analysis. It is wired as an opt-in devnet-only shadow via `--shadow-lthash`, refuses to start outside devnet, is off by default, and is never consulted by validation: MuHash alone is compared with the header commitment. The integration document repeats that the shadow must never take down a node and must not change validation behavior.

**Construction and key distinction from Solana / KIP #50.** The branch uses \(N=1024\) lanes of \(W=16\) bits, a 2,048-byte resumable state, and a 32-byte final Blake2b-256 digest. Its element expansion is a custom Blake2b-512 digest split into two 256-bit keys for two ChaCha20 streams whose 1,024-byte outputs are concatenated. The author claims this removes the former 256-bit seed collision cap and gives a generic ~\(2^{256}\) classical element-expansion collision bound. This is **not** Solana's BLAKE3-XOF expansion: both use the same \((1024,16)\) lane dimensions, but their expansion functions and security assumptions differ. It is also not yet a standards-backed construction. The parameter review explicitly requests independent review of the Blake2b-512/two-ChaCha composition (Q3), and states that the concatenation/independence argument has not been reviewed.

**Quantum interpretation of the 512-bit funnel:** the branch's ~2^256 figure is a *classical* generic collision estimate, not a quantum collision estimate. If the 512-bit Blake2b output behaves as an ideal hash, a generic BHT-style chosen-collision model is approximately 2^(512/3) = 2^170.7 quantum queries, with an enormous classical table requiring coherent lookup; no construction-specific quantum circuit or resource estimate is supplied. For a fixed existing element seed, Grover second-preimage search is instead about 2^256 queries; under the same conditional nominal-supply substitution N ≤ 2^61.30 for candidate UTXO targets, the idealized multi-target scale is about 2^225.35. These are generic oracle-model figures, not proven bounds for the custom expansion or a complete valid-UTXO attack. The final 256-bit digest is a separate game: a generic chosen-state collision is ~2^85.3 BHT queries, but requires controlling two complete valid UTXO states; a fixed-root second preimage is ~2^128 Grover queries. Do not collapse the element-expansion, algebraic LtHash and final-digest games into one security number.

**Measured engineering evidence, with its limits.** The branch reports same-machine Criterion results: add-element 1.726 µs vs MuHash 2.608 µs (1.51× faster), remove 1.764 vs 2.642 µs (1.50×), union 0.180 vs 4.445 µs (24.6×), serialize 0.402 vs 24.88 µs (62×), finalize 2.063 vs 25.33 µs (12.3×). Clone is 4.2× slower because the in-memory lane vector uses 8,192 bytes; serialized state is 2,048 bytes vs MuHash's 384 bytes. The author estimates replacement could be ~4% cheaper on a signature-dominated validation path, while running both in shadow costs ~9%. These are single-machine measurements and not a production hardware, full-mainnet, adversarial load or power-loss qualification.

Storage is the clear trade-off: +1,664 bytes per retained chain block. At the documented pruning depth of 1,080,000, the raw incremental payload is \(1{,}664\times1{,}080{,}000=1{,}797{,}120{,}000\) bytes (~1.80 GB decimal), before RocksDB overhead. The full shadow state itself is 2,048 bytes per retained block (~2.21 GB at that depth). The 2,048-byte serialized state is 5.33× the 384-byte MuHash state.

**Correctness evidence is useful but narrower than cryptographic assurance.** The branch reports a replay over 44,663,940 devnet UTXOs matching the existing MuHash commitment and byte-identical element encoding. It explicitly notes that all observed scripts were 34 bytes, version 0, and 93.4% coinbase; this establishes scale, not adversarial field variety. Its live devnet drift check has matched a from-scratch rebuild at every pruning-point transition observed, but the author says the number of reorgs is unknown. Cross-node agreement is one shared-pruning-point observation (n=1), between two instances of the same implementation. The shadow is persisted with the same block lifecycle as MuHash, but this does not independently prove the algebra secure. On pruning-point import, the branch first authenticates the MuHash accumulated from incoming tuples, then builds the shadow by iterating the materialized pruning UTXO store after the DB copy. Since the shadow is not consulted for validation and is not itself compared to the header commitment, this arrangement does not independently prove that the imported MuHash multiset and the persisted unique-outpoint DB view are identical; the duplicate-outpoint invariant in [Qaspa issue #54](https://github.com/qaspa-org/qaspa/issues/54) remains separate.

**The branch's own unresolved cryptographic questions are material:**

1. Q2: the authors' time-only generalized-birthday estimate for \((1024,16)\) is ~255 bits, while Lewi et al. are read as giving roughly 200 bits. They do not resolve whether this is different accounting, a stronger attack, memory-restricted Wagner, or an error.
2. Q3: no published analysis of the custom Blake2b-512 → two-ChaCha expansion; the standard cSHAKE256 fallback is measured as substantially slower.
3. Q4: no lattice/BKZ analysis of the corresponding SIS instance or the power-of-two lane modulus/carry structure.
4. Q5: no quantum k-tree analysis.
5. Q7: the final commitment remains a 32-byte digest; the review asks whether the relevant game is fixed-root second preimage or attacker-chosen whole-state collision and whether 32 bytes is sufficient.

**Connection to ePrint 2026/2083 and KIP #50.** The cited two-bit-lifting attack on LtHash16 has a support requirement of at least \(550^8\approx2^{72.83}\) elements across the two colliding sets. Substituting the nominal Kaspa/Qaspa schedule for a proved live-supply ceiling would give fewer than \(2^{62.30}\) combined nonzero UTXOs across two states reachable through valid history, assuming one element per UTXO. That is a conditional parameter comparison, not a demonstrated bound on every snapshot opening admitted by the verifier. The cumulative supply premise and the transfer to the verifier's acceptance domain remain D19/D07 proof obligations. This neither settles other lattice attacks, quantum variants or the custom expansion nor selects epoch remapping.

**Count binding and duplicate outpoints remain separate.** The shadow branch's own integration uses the same MuHash UTXO encoding and a per-block persisted state. KIP #50 proposes deriving the count from the persisted database after import, which is preferable to trusting a peer-supplied chunk count. The historical audit identified a tuple-stream/materialized-store mismatch risk; Qaspa now enforces duplicate rejection and persisted-store verification through merged #34, independently of any count-binding proposal. A count must be computed from the exact canonical unique-outpoint set represented by the accumulator; count binding does not replace duplicate rejection, and same-cardinality substitutions remain possible in principle. See the historical [Qaspa issue #54](https://github.com/qaspa-org/qaspa/issues/54) and the current remediation in [D19 §2.2](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md).

**Assessment:** this branch is the most concrete public LtHash engineering experiment found in the reviewed Kaspa ecosystem, and it deserves continued research. It is not a reviewed PQ accumulator, not production consensus, and not a reason to replace MuHash today. The strongest next step is an independent cryptographer review of Q2–Q7, including the 2026 support-bound result, followed by reproducible adversarial import/duplicate tests and production-shaped storage/IBD measurements. Do not merge the experimental shadow or adopt KIP #50's epoch/count architecture based on benchmarks or the label “post-quantum”.

Primary artifacts:
- [LtHash implementation README](https://github.com/aglov413/rusty-kaspa/blob/4c817b89758f35dc0e93133e5a37208b629d3be3/crypto/lthash/README.md)
- [Parameter review request](https://github.com/aglov413/rusty-kaspa/blob/4c817b89758f35dc0e93133e5a37208b629d3be3/crypto/lthash/PARAMETER-REVIEW.md)
- [Shadow integration invariants](https://github.com/aglov413/rusty-kaspa/blob/4c817b89758f35dc0e93133e5a37208b629d3be3/crypto/lthash/INTEGRATION.md)
- [MuHash lifecycle survey](https://github.com/aglov413/rusty-kaspa/blob/4c817b89758f35dc0e93133e5a37208b629d3be3/crypto/lthash/MUHASH-SURVEY.md)

## 2.13 Kaspa P2MR proposal PR #37 — useful exposure reduction, not a PQ signature

Kaspa's KIPs repository has an open non-draft PR [#37, "KIP22 - P2MR ScriptPublicKey for quantum resistance"](https://github.com/kaspanet/kips/pull/37). It proposes a new ScriptPublicKey version committing to a Merkle root of alternative spending scripts, with no key-path spend. The output reveals no public key; spending supplies a Merkle proof, selected leaf script and witness, then executes that leaf using Kaspa Script.

**What it can achieve**
- Reduces long-term exposure of secp256k1 public keys while funds remain in an unspent P2MR output.
- Reveals only the selected branch rather than every possible condition.
- Reuses BLAKE2b/Merkle logic and the existing script engine; no new PQ primitive is inherent in the P2MR container itself.
- Could provide a migration surface for a future hash-based or lattice-based signature leaf if the script engine and wallet support it.

**What it does not achieve**
1. It does not make secp256k1 signatures quantum-safe. When a leaf uses a classical signature, the public key becomes visible at spend time and is exposed to a short-window attack before confirmation; P2MR only reduces long-exposure risk.
2. It does not provide a post-quantum signature algorithm. A PQ leaf requires a concrete, reviewed hash-based or lattice-based signature verifier, transaction binding, wallet support and consensus resource pricing.
3. It is not yet an adopted KIP or shipped consensus feature. P2MR PR #37 is an open proposal and is not listed as Active in the official KIP README; the separate P2SH PR #48 proposes Draft KIP-22.
4. The companion rusty-kaspa PR #761 adding Falcon-512 padded verification is still an old Draft PR (last update 9 Dec 2025), with a WASM dependency/build issue described by its author. It is not evidence of a production-ready PQ verifier.
5. The KIP discussion itself identifies integration questions: KIP-5 message signing needs Merkle-aware support; KIP-10 witness/mass limits; KIP-17 asset/covenant execution compatibility; and Merkle reconstruction CPU/DoS and propagation costs. These need concrete worst-case analysis, not only a 150–250 LOC estimate.

**Objective comparison**
- P2MR is a reasonable *exposure-hardening* mechanism and can coexist with PQ script leaves; it is not a substitute for Stage B's direct ML-DSA transaction authorization.
- Bitcoin BIP-360 has a similar long-exposure motivation, but Qaspa should not call either design "fully quantum-resistant" unless the spending leaf is itself PQ and the short-window risk is addressed.
- For Qaspa MVP, do not add P2MR merely because the proposal says "quantum resistance". It is not required for the current direct ML-DSA spend path. Re-evaluate only if a concrete wallet-compatibility or long-term legacy-fund migration need justifies the consensus change.

Primary sources:
- KIP-22 P2MR proposal PR #37: https://github.com/kaspanet/kips/pull/37
- Falcon-512 padded verifier Draft PR #761: https://github.com/kaspanet/rusty-kaspa/pull/761
- Official KIP index (neither open PR is listed as an Active KIP): https://github.com/kaspanet/kips/blob/master/README.md

### 2026 PRX Quantum assessment supersedes simplistic Grover-mining claims — but only for Bitcoin/SHA-256

The 2026 Perspective *Securing Elliptic Curve Cryptocurrencies against Quantum Vulnerabilities: Resource Estimates and Mitigations* (Babbush et al., PRX Quantum 7, 031001; authors include Google Quantum AI, Ethereum Foundation and Stanford) explicitly concludes that Grover-based attacks on **Bitcoin SHA-256 PoW** are not practically relevant over the next several decades under the architectures and assumptions it analyzes. It gives two reasons: quantum error-correction overhead consumes nearly all of Grover's quadratic speedup, and Grover search does not parallelize well, whereas ASIC acceleration and massive parallelization dominate Bitcoin mining. Even under a deliberately fantastical assumption of one SHA-256 computation per 1 μs error-correction cycle, its illustrative quantum miner reaches only 0.25 TH/s versus a representative S19 Pro at roughly 110 TH/s; under more realistic assumptions the modeled rate falls by over ten orders of magnitude. The authors say Bitcoin mining is not directly threatened by CRQCs in their model. https://doi.org/10.1103/j3xf-bw18

**Important evidence boundary:** the paper's ZK proof validates its *Shor/ECDLP circuit resource estimates*, not the Grover-mining conclusion. The PoW section is an analytical estimate for Bitcoin's SHA-256 and its ASIC ecosystem; it is not a kHeavyHash circuit benchmark, a Kaspa/GHOSTDAG simulation, or an independent audit of Qaspa. Its "next several decades" conclusion must not be copied verbatim to Qaspa without matching the algorithm and network parameters.

The 2023 paper *Conditions for advantageous quantum Bitcoin mining* explores a different, conditional economic model and shows that hypothetical advantage depends on iteration speed/cost, measurement cadence and block interval. Its "peaceful miner" optimum is specific to Bitcoin's 10-minute Poisson model, not a universal quantum hashrate conversion. https://doi.org/10.1016/j.bcra.2023.100141

**How to reconcile them:** the 2023 paper explores the mathematical/economic conditions for advantage; the 2026 PRX paper argues those conditions are not practically reached for Bitcoin SHA-256 mining under its modeled quantum hardware, due to error-correction cost and poor parallel scaling. For Qaspa, the 2026 result is strong reason **not** to invent a quantum-PoW emergency or replace kHeavyHash based on Grover's square-root query bound alone. It is not proof of permanent immunity because kHeavyHash and GHOSTDAG are not directly modeled.

**Qaspa-specific follow-up:** only reopen the PoW design if a reproducible reversible-kHeavyHash resource estimate and GHOSTDAG/DAA economic model demonstrate a material advantage. Compare cost per accepted blue block, not abstract query complexity; include circuit gates/qubits/depth, fault-tolerant runtime/energy, measurement cadence, stale/merge behavior, ASIC parallelism and miner/pool concentration. Keep this as research/monitoring, not a Testnet MVP implementation requirement.

## 2.14 Kaspa's second KIP-22 direction: P2SH/P2PKH convention is not PQ either

A second, distinct upstream proposal must be tracked separately from P2MR: [KIPs PR #48, "KIP 22: Pay-to-Public-Key-Hash via P2SH"](https://github.com/kaspanet/kips/pull/48). At the 8 December re-check it is open and proposes adding an Applications-layer **Draft** KIP-22. Its text defines a wallet convention, not a consensus change:
- P2SH redeem script `<P> OP_CHECKSIG`, with a 32-byte x-only secp256k1 public key;
- BIP32/BIP44-style derivation `m / 22' / 111111' / account' / change / address_index`;
- no new consensus verifier or post-quantum signature;
- the public key is hidden in the unspent output but revealed when the redeem script is spent; the proposal itself warns that ordinary spends remain vulnerable during confirmation and that wallets must avoid address reuse and extended-public-key disclosure.

**Naming collision:** P2MR PR #37 is titled "KIP22 - P2MR ScriptPublicKey for quantum resistance", while P2SH PR #48 proposes the formal KIP-22 number for P2SH. Neither proposal is merged and the official KIP index does not yet establish either as an Active KIP. Refer to them by repository PR number and full title, not simply "KIP-22", until maintainers resolve the numbering and scope. This is an upstream governance/specification ambiguity, not evidence of a consensus conflict in released nodes.

### P2MR vs P2SH vs direct PQ authorization

| Property | P2MR proposal PR #37 | P2SH/P2PKH draft PR #48 | Qaspa Stage B ML-DSA candidate |
|---|---|---|---|
| Public key hidden while unspent | Yes, by committing to script-tree root | Yes, if no key/xpub is disclosed elsewhere | PQ public key commitment/output; signing key is ML-DSA |
| What is revealed on spend | Selected leaf script, witness and any keys used by that leaf | Redeem script containing the x-only secp256k1 key | PQ signature and public-key material needed by verifier |
| PQ signature supplied by container | No | No | Yes, candidate ML-DSA-44 |
| Shor exposure after spend | Depends on leaf; classical leaf remains exposed | Yes, classical secp256k1 key is revealed | Not the same Shor-vulnerable discrete-log assumption |
| Consensus change | Proposed new ScriptPublicKey version | None claimed; wallet convention | Qaspa-specific consensus candidate |
| Maturity | Informal proposal PR, not adopted | Draft application convention PR, not adopted | Implemented candidate; public freeze and independent review remain |

**P2MR's claim needs narrowing.** The proposal's statement that P2MR delivers "immediate quantum resistance" is accurate only for the narrow property that an unspent output does not expose a secp256k1 public key to Shor. It is not a PQ spend authorization: a classical leaf exposes its key at spend, while a PQ leaf needs a separate reviewed verifier and transaction-binding design. Its 32-byte BLAKE2b-256 Merkle root also needs a separate hash-security analysis; Shor does not break that root, but the root is not exempt from generic quantum collision/second-preimage considerations.

The P2MR PR is currently a short informal design note, not a complete consensus specification. Before it could be compared as an implementation candidate, it needs exact vectors and rules for domain tags and byte encoding, leaf version/script serialization, empty and single-leaf trees, odd-node handling, duplicate leaves, proof encoding/depth limits, maximum script/witness size, malformed-proof rejection, and deterministic resource/mass pricing. The discussion already raises concrete integration concerns around KIP-5 message signing, KIP-10 witness/mass, KIP-17 asset/covenant execution, and KIP-14 CPU/DoS/propagation. The PR's 150–250 LOC estimate is an author estimate, not a measured end-to-end scope.

**Falcon companion status is weaker than "nearly ready".** Rusty Kaspa PR #761 remains Draft and its last update is 9 December 2025. Its own diff contains unresolved integration markers (including `// todo falcon` call sites that pass `falcon_enabled = false`, a hard-coded Falcon sig-op factor with a TODO for configuration, and a Git-patched pqcrypto dependency/WASM workaround). These are direct source indicators that the branch is experimental/incomplete, in addition to the author's WASM caveat. It has no recorded review submissions. Do not count it as an available PQ verifier or as proof that P2MR can already carry a deployable Falcon leaf. **There is also a standards-timing issue:** as of this snapshot FN-DSA/Falcon is not yet a published FIPS 206. On 28 September 2026 the NIST FIPS 206 team proposed a revised plan to specify one signing procedure using fixed-point arithmetic and KAT validation, working with the Falcon team. A pre-standard Falcon-512 integration therefore cannot be treated as a stable FIPS 206 implementation; if the eventual standard changes encoding, parameters or signing procedure, the branch may require rework. This does not imply Falcon is cryptographically broken; it means the specific upstream verifier experiment has no final normative standard to claim conformance to.

**Assessment:** P2SH is a legacy-public-key exposure reduction and wallet convention; P2MR is a proposed script-tree commitment and potential future PQ-leaf container; ML-DSA Stage B is direct PQ authorization. They solve different problems. Neither upstream hiding proposal justifies replacing Qaspa's Stage B design or claiming full-L1 PQ.

Primary sources:
- P2MR proposal PR #37 and discussion: https://github.com/kaspanet/kips/pull/37
- P2SH/P2PKH Draft KIP PR #48: https://github.com/kaspanet/kips/pull/48
- Falcon-512 padded verifier Draft PR #761: https://github.com/kaspanet/rusty-kaspa/pull/761
- NIST FIPS 206 team's revised FN-DSA fixed-point/KAT plan (28 September 2026): https://groups.google.com/a/list.nist.gov/g/pqc-forum/c/7z-y5qp-W2Y/m/hzMIayRCBQAJ
- NIST IR 8547 transition report: https://csrc.nist.gov/pubs/ir/8547/final
- Official KIP index: https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/README.md

## 2.15 What Kaspa is actually prioritizing — a source-based trajectory snapshot

The inspected upstream work is **not one approved PQ migration plan**. It is a set of proposals at different layers and maturity levels:

| Upstream item | Layer | Exact status at 8 Dec 2026 | What it signals | What it does not establish |
|---|---|---|---|---|
| KIP-16 / rusty-kaspa #1176 | ZK precompile and proof verification | General KIP-16 framework Active; legacy STARK 0x21 retained for consensus compatibility but deprecated/unsound for new deployments; patched RISC Zero Groth16 SDK required at >=2.2.0 in current docs (12 Dec correction; distinct from node v2.1.0) | Kaspa is maintaining ZK infrastructure and responding to a concrete verifier security issue | A currently recommended PQ transaction signature or a sound new native PQ STARK verifier |
| KIPs PR #50 | UTXO state commitment | Open, Proposed, zero review submissions/comments at re-check | Research into LtHash hardening, epoch remapping and count binding | Accepted consensus design, independent cryptanalysis, or proof that the proposed entropy is unbiased |
| KIPs PR #37 (P2MR) | Output/script-tree format | Open, no formal KIP index entry; short proposal note | Reduce long-term exposure of classical public keys and provide MAST-like script commitments | PQ authorization or a deployable consensus specification |
| KIPs PR #48 (P2SH/P2PKH) | Wallet/address convention | Open Draft KIP-22, no review submissions/comments at re-check | Avoid exposing a secp256k1 public key while an output is unspent, without a consensus change | Protection once the classical redeem script is spent |
| rusty-kaspa PR #1192 | Client SDK verification | Open Draft; no review submissions at re-check | Let clients independently verify classical Schnorr inputs instead of trusting a node's attribution | A PQ scheme; the code explicitly verifies Schnorr P2PK spends |
| rusty-kaspa PR #761 | Script verifier for Falcon-512 padded | Old Draft; last updated 9 Dec 2025; no review submissions; TODO/disabled call sites remain in diff; FN-DSA/FIPS 206 still under development | An attempted PQ script-verification experiment | A maintained, complete, WASM-capable, final-FIPS-conformant or production-ready PQ verifier |
| KIPs PR #49 | Covenant ID hashing | Open specification/test-vector clarification | Better exactness around BLAKE2b keying/domain separation and cross-implementation vectors | A PQ feature; it is a useful reminder that hash-tag semantics must be byte-exact |
| rusty-kaspa PR #1186 | DAGKnight conflict-zone vote-state tree | Open, based on separate `dagknight` branch, not master | Versioned UMC tree storage, work-weighted conflict-zone voting and pruning | Not a UTXO commitment or PQ proposal; do not conflate its UMC acronym with MuHash/LtHash |

**Synthesis:** public upstream activity is strongest in programmability/covenants, wallet exposure reduction, ZK infrastructure maintenance and exploratory UTXO-accumulator research. The reviewed official KIP index and current rusty-kaspa open PR set do not show an adopted ML-DSA/SLH-DSA transaction-signature migration or a released PQ monetary authorization path. KOC1/KOC2 is an author prototype outside the official node release path. Therefore, it would be inaccurate to say "Kaspa is moving to a complete PQ chain" or to infer that Qaspa should follow P2MR, P2SH or LtHash. Equally, the lack of an adopted upstream PQ signature is not proof those proposals are bad; it means maturity and assurance evidence are still insufficient.

**Qaspa's objective response:** borrow the useful research questions, not unverified conclusions. Keep direct Stage B ML-DSA authorization as the candidate; treat P2MR/P2SH as optional legacy-exposure/migration mechanisms only if Qaspa later needs them; keep MuHash as current implementation baseline while explicitly limiting state-security claims; and require a Qaspa-specific D19 proof/review decision before public Testnet claims. Do not expand MVP or change consensus merely to mirror upstream experimentation.

Primary sources and inspected refs:
- Official KIPs master: `d832dbd89347dcb16d3d83bf6755b081714cbcb2`
- Rusty Kaspa master: `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`
- KIPs PR #49: https://github.com/kaspanet/kips/pull/49
- KIPs PR #50: https://github.com/kaspanet/kips/pull/50
- P2MR PR #37: https://github.com/kaspanet/kips/pull/37
- P2SH Draft PR #48: https://github.com/kaspanet/kips/pull/48
- Schnorr SDK PR #1192: https://github.com/kaspanet/rusty-kaspa/pull/1192
- Falcon verifier PR #761: https://github.com/kaspanet/rusty-kaspa/pull/761
- KIP-16/RISC Zero update PR #1176: https://github.com/kaspanet/rusty-kaspa/pull/1176

## 2.16 Kaspa Rusty PR #1186 — do not confuse DAGKnight UMC with UTXO commitment

A newer upstream consensus-engineering proposal deserves tracking because its acronym can be confused with UTXO multiset commitment. Rusty Kaspa PR [#1186, "[DK::UMC] Versioned UMC tree storage, tree voting, and pruning"](https://github.com/kaspanet/rusty-kaspa/pull/1186) is open, non-draft, updated 4 December, and based on the separate `dagknight` branch (`da829d7c80c097b36560ccebadfb4cc00c5f1eb3`, head `a211307ab46bfc41b9c80af3ecd11fed3d8cccbc`), not on the inspected `master` (`68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`).

The PR's own source comments and body define its UMC tree as a versioned binary min-tree over **DAGKnight conflict-zone coloring states**. Its leaves are block hashes and its scores are signed blue-work values. The tree supports the DAGKnight voter, versioned state publication, speculative vote-state reuse and pruning of conflict-zone state.

This is **not**:
- a commitment to the live UTXO set;
- a replacement for Kaspa's MuHash UTXO commitment;
- a LtHash/hash-queue/Sparse-Merkle proposal;
- a post-quantum cryptographic primitive or signature migration.

The proposal may be important to Kaspa's consensus/ordering performance and DAGKnight rollout, but it should not be counted as evidence that Kaspa has selected a PQ UTXO commitment. Its branch/base, acceptance status and release/deployment evidence must be tracked separately from official KIPs and UTXO state commitments.

Primary sources:
- PR #1186 summary and commit map: https://github.com/kaspanet/rusty-kaspa/pull/1186
- Versioned UMC tree module (pinned PR head): https://github.com/kaspanet/rusty-kaspa/blob/a211307ab46bfc41b9c80af3ecd11fed3d8cccbc/consensus/src/processes/dagknight/umc_tree.rs
- Tree voter (pinned PR head): https://github.com/kaspanet/rusty-kaspa/blob/a211307ab46bfc41b9c80af3ecd11fed3d8cccbc/consensus/src/processes/dagknight/umc_tree_voter.rs
- UMC voting score types (pinned PR head): https://github.com/kaspanet/rusty-kaspa/blob/a211307ab46bfc41b9c80af3ecd11fed3d8cccbc/consensus/src/processes/dagknight/umc_voting.rs

## 3. KOC1/KOC2 — what to learn and what not to copy

Inspected repository: https://github.com/michaelsutton/kaspa-ots-chain/tree/d04d0fd9e954c4d781154c7406402d7db5a502c3

The prototype's documented design:
- 64 hash chains with 15 iterations; a signature reveals 64 chain values plus a 32-byte salt (2,080 bytes).
- A fixed-sum digit constraint (sum 480) limits one-time signature forgery.
- A covenant guard commits to sequential keys; each spend should advance the guard.
- KOC1 signs a specific outpoint/payment; KOC2 signs a payment intent tied to covenant ID/guard, allowing reassembly after top-up or sponsor changes.
- KOC2 adds reusable deposit inbox / borrowed receive flows, introducing recipient authenticity, state-race and expiry/recovery questions.

Author-reported Rusty Kaspa VM measurements include 8,711-byte KOC1 full input script / 178,511 VM units and KOC2 example payment/credit sizes of 9,530 / 16,864 bytes. These are fixture-specific author measurements, not independent benchmarks and not directly comparable to Qaspa ML-DSA until both are measured under the same node revision, mass model, payment shape, fees, hardware and block occupancy.

### Open upstream issues — source evidence and caution

- [KOC issue #4 — one-time key consumption invariant](https://github.com/michaelsutton/kaspa-ots-chain/issues/4) was open at the 9 December source check. The report originated from an AI scanner; its severity label is not an independent audit verdict. Source review at `d04d0fd` and the salt-hardening candidate `4ac7716` found the KOC1 consumption invariant unresolved, while KOC2 includes a distinct guard. Salt hardening addresses a separate property and does not establish one-time consumption. This is a reason to withhold assurance for the experimental prototype pending a reviewed correction and regression evidence; it is not a finding about the official node or a demonstrated mainnet exploit.
- [KOC issue #1 — key slot reserved before storage-mass preflight](https://github.com/michaelsutton/kaspa-ots-chain/issues/1), opened 3 Dec. The report describes an irreversible one-time slot reservation followed by assembler rejection for storage mass. Verify current revision and distinguish consensus validity, relay standardness and miner inclusion.
- [KOC issue #2 — credit expiry / stuck vault design](https://github.com/michaelsutton/kaspa-ots-chain/issues/2), opened 3 Dec. A signed credit to an incompatible covenant ID may require recipient cooperation; a one-time signer cannot simply cancel by issuing a different intent. Expiry adds time/DAA and recovery semantics.
- [KOC PR #3 — vault initialization salt](https://github.com/michaelsutton/kaspa-ots-chain/pull/3) remains open at head `4ac77163f07b88aac2a302eeef6183d6dddd81b3`, with no review submissions or PR discussion comments at the 9 Dec check. It proposes per-vault salt to reduce multi-target preimage advantage as the number of live vaults grows. This is a sensible threat-model improvement, but it does not fix the separate KOC1 terminal-guard omission, and it is not yet merged or independently audited. The repository's latest wallet documentation also describes a recovery-secret idea as an open design note, not an implemented recovery path.

The KOC crypto note explicitly scopes its reduction to a one-time-key game with honest key generation, exclusive secret state and faithful verifier, and says full human cryptographic review is pending. It does not establish a deployed multi-wallet, multi-device, backup-rollback, many-key concrete-security result.

**Qaspa lesson:** add these as adversarial test scenarios for wallet state, reserve-before-preflight, clone/rollback, terminal rollover and signed-intent semantics. Do not port KOC or replace ML-DSA in B based on prototype measurements.

Primary sources:
- https://github.com/michaelsutton/kaspa-ots-chain/blob/d04d0fd9e954c4d781154c7406402d7db5a502c3/contracts/chain_vault.ag
- https://github.com/michaelsutton/kaspa-ots-chain/blob/d04d0fd9e954c4d781154c7406402d7db5a502c3/contracts/receive_vault.ag
- https://github.com/michaelsutton/kaspa-ots-chain/blob/d04d0fd9e954c4d781154c7406402d7db5a502c3/docs/cryptography.md
- https://github.com/michaelsutton/kaspa-ots-chain/blob/d04d0fd9e954c4d781154c7406402d7db5a502c3/docs/wallet.md

## 4. RQ-01/RQ-09 — expand UTXO-state comparison

| Candidate | Main property | Unresolved questions |
|---|---|---|
| Retain MuHash | Fast commutative set fingerprint; minimal consensus/storage change. | Exact quantum threat game against fixed header/authenticated history; distinguish discrete-log break from a valid alternate UTXO opening; honest public claim boundary. |
| Hash queue | Hash-only ordered history accumulator; bounded amortized queue operations claimed by proposal. | Deterministic order across selected-parent/reorg/mergeset; atomic queue/journal; history-dependent roots; snapshot authenticity; full opening bandwidth; adversarial queue bound. |
| LtHash family | Vector/additive multiset accumulator with tunable parameters. | Exact construction, modulus/dimensions/seed expansion, attack model and multi-target quantum analysis; whether "PQ" is demonstrated or just motivation. |
| MuHash + second accumulator | Potential transition/defence-in-depth with parallel roots. | Must define whether both are required, disagreement policy, legacy root authentication, independent assumptions and duplicated CPU/storage. |
| Canonical sparse Merkle tree | Root is a function of current set; membership/nonmembership proofs. | Update/read amplification, RocksDB locality, GC, pruning, reorg and full IBD cost at Qaspa scale. |
| Partitioned/bucketed hash tree | Parallel partitions and potentially smaller local updates/proofs. | Canonical partitioning, hot buckets, split/merge determinism, root composition and snapshot recovery. |
| Utreexo-style accumulator | Compact client state and membership witnesses. | Dynamic witness refresh, deletion/reorg, proof distribution, stateless-node assumptions and DAG acceptance compatibility. |
| Trusted checkpoint/snapshot | Fast bootstrap with externally authenticated checkpoint. | Trust model, threshold governance, compromise/revocation; not a trustless accumulator replacement. |

**Critical category distinction:** UTXO commitment, accepted-transaction sequencing commitment, pruning-point proof, header chain/work, node history and wallet inclusion proof are different objects. A change to one does not solve the others.

### Common threat model all candidates must answer

1. Attacker controls peers serving IBD/pruning snapshots and may withhold, reorder or equivocate.
2. State what quantum capability is assumed (e.g. discrete-log break) and what is *not* assumed (arbitrary hash forgery or rewriting PoW history).
3. Specify the target: forge a valid alternate UTXO set for a fixed header, fake membership/nonmembership, corrupt a snapshot, or merely DoS a node.
4. Identify the trust anchor: genesis, locally known pruning point, independently authenticated checkpoint or untrusted peer.
5. Include selected-parent reorg, mergeset order, blue/red rewards, pruning-point movement, restart between state/journal writes and partial/corrupt snapshots.
6. State adversary work/memory/quantum query model, preprocessing, multi-target advantage across many roots and long-term security degradation.
7. Separate classical collision/preimage resistance from quantum security; do not assume "256-bit hash = 256-bit PQ security".

### Falsifiable engineering comparison

Run production-shaped Rust/RocksDB prototypes at 8k/50k/200k/1m/10m UTXOs, with the same serialized entry, churn, reorg and retention policy. Measure CPU p50/p95/p99, bytes read/written, RocksDB write amplification, journal/WAL size, RSS, disk growth, snapshot/proof bytes and recovery time. Test:
- steady, bursty and adversarial create/spend patterns;
- same final set reached through different DAG histories;
- selected-parent switch and multi-block reorg;
- crashes after every durable write boundary;
- clean/pruned IBD, snapshot transfer, bad/missing batch, late receiver and pruning-point rollover;
- independent slow oracle and cross-language fixed vectors.

Current Python/SQLite/RocksDB experiments are useful but do not establish production RocksDB power-loss, DAG-reorg, pruning and adversarial IBD behavior. Compare equivalent retention policies; do not compare full-history journal on one candidate with aggressive pruning on another.

## 5. RQ-02/RQ-14 — signature alternatives and decision boundary

| Family | Strength | Cost / open risks | Qaspa status |
|---|---|---|---|
| ML-DSA-44 (FIPS 204) | Standardized, stateless, reusable keys, mature ecosystem. | Larger keys/signatures; lattice assumptions; RNG, side-channel and implementation assurance; FIPS errata. | Retain as B candidate pending independent review/measurement. |
| SLH-DSA (FIPS 205) | Standardized stateless hash-based alternative. | Much larger signatures and verification cost; profile trade-offs. | Comparator/fallback research only. |
| Stateful HBS (XMSS/LMS) | Standardized hash-based constructions. | One-time state, backup rollback, clones, concurrency and restore are security-critical. | Research only; no adoption without complete wallet-state proof. |
| Custom WOTS/KOC | Tailored hash assumptions and covenant flow. | Custom construction, multi-target concrete security, large witness/scripts, stateful wallet liveness. | Research comparator only. |
| Native hash verifier | May reduce script overhead. | Consensus dependency, upgrade/activation, cross-implementation audit and benchmark reproducibility. | Future option, not B requirement. |

NIST FIPS 204 specifies ML-DSA and describes it as believed secure against large-scale quantum adversaries. NIST posted an errata note on 31 July 2026. Standardization does not prove Qaspa's implementation or the full-L1 claim. Review the errata against the exact Qaspa code and vectors before public freeze.

Sources: https://csrc.nist.gov/pubs/fips/204/final ; https://csrc.nist.gov/pubs/fips/205/final ; https://csrc.nist.gov/pubs/sp/800/208/final

### 5.1 Exact Qaspa ML-DSA implementation and upstream-library assurance

This review checked the current Qaspa implementation, not only the protocol proposal. Qaspa's ordinary B payment path uses `PaymentKey` in `crypto/mldsa/src/payment.rs`, pins the ML-DSA-44 suite, derives each independent payment key from a 32-byte seed, uses the fixed context `Qaspa/PQPayment/v1`, calls randomized/hedged signing with fallible OS randomness, and verifies with the same context. The wallet-facing type has no Clone or Serde codec; its seed export is an explicit borrow for the wallet's authenticated-encryption boundary. The code also has a Linux x86_64 signing-platform guard. This is materially stronger separation than the inherited generic/legacy expanded-key API, but the source itself says OS randomness is not an approved-RBG certification and independent review remains open.

**Dependency status and caveats (primary source inspection):**
- Qaspa's workspace pins RustCrypto `ml-dsa` to exact version `0.1.2`, with `default-features = false` and `alloc`, `rand_core`, `zeroize` enabled; `Cargo.lock` records crate archive SHA-256 `6f6d49c3f3f0e10e18ca975ffda66f8da0ec36521c1d911adcbc521bf0743f5c`. The locked dependency set includes `module-lattice`, `ctutils`, `shake`, `signature` and `zeroize`. The upstream crate README explicitly says its implementation has **never been independently audited**. Passing unit tests, Wycheproof/ACVP vectors or Qaspa E2E does not replace that review.
- Three public RustCrypto ML-DSA advisories are relevant to the exact dependency history, and all list fixes before final `0.1.2`: (1) [GHSA-hcp2-x6j4-29j7 / CVE-2026-22705](https://github.com/RustCrypto/signatures/security/advisories/GHSA-hcp2-x6j4-29j7), a signing timing side-channel from variable-time hardware division on secret-derived data, patched at `0.1.0-rc.3`; (2) [GHSA-5x2r-hc65-25f9 / CVE-2026-24850](https://github.com/RustCrypto/signatures/security/advisories/GHSA-5x2r-hc65-25f9), non-canonical repeated hint indices accepted by verification (signature malleability), patched at `0.1.0-rc.4`; and (3) [GHSA-h37v-hp6w-2pp8](https://github.com/RustCrypto/signatures/security/advisories/GHSA-h37v-hp6w-2pp8), an off-by-two `use_hint` edge case that can reject valid signatures when `r0 = 0`, patched at `0.1.0-rc.5`. The 0.1.2 changelog also records further constant-time fixes, zeroization wiring and fallible error return when rejection sampling exhausts. These are positive maintenance and remediation signals, not a full security audit or proof that no further issues exist.
- NIST's 31 July 2026 FIPS 204 errata updates the expected rejection counts (ML-DSA-44/65/87: 4.36 / 5.14 / 3.91) and the Appendix C signing-loop bound from 814 to 821. The reason is the previously omitted second rejection check in Algorithm 7. This is an implementation-conformance and worst-case-latency item, not a break of ML-DSA.
- The inspected RustCrypto 0.1.2 signing code uses a finite nonce-space iterator, `0..=u16::MAX - (L - 1)`, stepping by L; for ML-DSA-44 this permits up to 16,384 attempts. Its fallible randomized signing API returns an error if that finite search is exhausted. This is a larger bound than 821, not an 814-attempt cap. It should not be described as a known FIPS violation; the exact errata interpretation, finite bound, retry semantics and worst-case signer latency still need an explicit independent conformance review. Do not confuse the 821 probability bound with the average number of signing attempts.
- NIST IR 8547 lists ML-DSA-44 as category 2, with a note that its category is reduced to category 1 if an approved RBG with less than 192 bits of security is used. Qaspa currently uses `getrandom`/OS entropy; it does not claim a FIPS-approved RBG or FIPS 140 validation. Keep the NIST parameter-set category distinct from a validated module or a claim about Qaspa's whole system.

**What is actually demonstrated in Qaspa source:** fresh fallible entropy is used for key generation and randomized signing; the full payment message and explicit context are bound; wrong key/message/context and malformed signature cases are tested; secret material is held in a non-Clone `PaymentKey` with the dependency's zeroize feature. These are useful implementation properties. They do not prove whole-operation constant time on every CPU, secure memory against dumps/swap, hardware wallet safety, entropy quality under every OS/platform, independent cryptanalysis of the lattice implementation, or a qualified Windows/macOS/ARM signer. Current ordinary-payment signing is explicitly limited to Linux x86_64; other platforms must either be separately qualified or excluded from any public wallet support claim.

**Required closure:** pin the exact crate archive/checksum and transitive dependency graph; map all applicable FIPS 204 errata rows to the exact 0.1.2 implementation; independently review key generation, randomized signing, verifier parsing, side channels, secret copies/zeroization and rejection-loop behavior; run official ACVP/KAT plus Wycheproof and Qaspa cross-language vectors; test invalid-signature CPU/memory DoS; and qualify each promised production platform. No evidence found in this pass indicates that Qaspa's 0.1.2 pin is affected by the three cited pre-release RustCrypto advisories, but the absence of an independent audit remains a real assurance gap.

Primary sources:
- Qaspa ordinary payment key: https://github.com/qaspa-org/qaspa/blob/82312887d37ecd53d2118fb7d01d3c80a6429131/crypto/mldsa/src/payment.rs
- Qaspa ML-DSA dependency manifest: https://github.com/qaspa-org/qaspa/blob/82312887d37ecd53d2118fb7d01d3c80a6429131/crypto/mldsa/Cargo.toml
- RustCrypto 0.1.2 changelog: https://github.com/RustCrypto/signatures/blob/0ab1a176075a13cf04d7ca97d18893c46e6063df/ml-dsa/CHANGELOG.md
- RustCrypto 0.1.2 signing-loop source: https://github.com/RustCrypto/signatures/blob/0ab1a176075a13cf04d7ca97d18893c46e6063df/ml-dsa/src/signing.rs
- RustCrypto security warning: https://docs.rs/crate/ml-dsa/0.1.2/source/README.md
- RustCrypto signing timing advisory: https://github.com/RustCrypto/signatures/security/advisories/GHSA-hcp2-x6j4-29j7
- RustCrypto repeated-hint advisory: https://github.com/RustCrypto/signatures/security/advisories/GHSA-5x2r-hc65-25f9
- RustCrypto use_hint correctness advisory: https://github.com/RustCrypto/signatures/security/advisories/GHSA-h37v-hp6w-2pp8
- NIST FIPS 204 errata notice: https://csrc.nist.gov/pubs/fips/204/final
- NIST IR 8547: https://csrc.nist.gov/pubs/ir/8547/final

### Apples-to-apples benchmark requirements

Compare complete transaction bytes (script/redeem script, witness, public key, state and framing), consensus compute/transient/storage mass, invalid-signature DoS, native/script CPU p50/p95/p99, min supported hardware, signatures per block/second, fees, reward consolidation and wallet backup/recovery. Include 1k/10k/100k key inventory, clone/rollback, concurrent signer, lost ack and key exhaustion. A 2.08 KB OTS witness vs a 2.4 KB ML-DSA signature is not a fair comparison when the OTS redeem script is several KB and the state lifecycle differs.

## 6. RQ-05/RQ-15 — wallet lifecycle and authorization

KOC1 signs a specific outpoint and transaction; KOC2 signs a stable covenant ID/guard payment intent, which supports top-ups/sponsor changes but changes the authorization and expiry model. Qaspa full-context ML-DSA avoids a custom covenant vault, but must still bind chain identity, prevouts, amounts, outputs, fee envelope, signer intent and original signed bytes. Fee/sponsor/input replacement and expiry/cancel are comparative future-design questions, not first-B scope; first B excludes RBF/abandon and its retry path must reuse the exact original signed bytes.

Questions to resolve with adversarial scenarios:
1. What exactly is authorized if fee, sponsor, change or input set changes?
2. Can a recipient front-run/replace its own state without invalidating a valid sender intent? Research only; do not add a new B acceptance requirement.
3. Can pending payments remain stuck indefinitely? Who can safely expire/cancel without a second conflicting signature? Research only; B excludes RBF/abandon and retries the original signed bytes.
4. What is the supported wallet model: single writer, multi-device, hardware signer, cloud backup, or older snapshot restore?
5. Which state is covered by key backup, outgoing-operation journal and chain history separately?
6. What if operation ID, password, device or last backup is lost?
7. Is Qaspa's 1,024-key inventory a real lifetime limit? Compare larger bounded batches and archive views without silently changing independent random-key semantics.
8. Does mass/fee/dust/maturity/destination preflight happen before irreversible key reservation?

Do not choose deterministic/HD derivation solely to reduce storage. It changes the key recovery/trust model and must be compared against independently generated covered batches.

## 7. RQ-07/RQ-18 — PQ cost and mining economics

Measure all signature alternatives on the same Qaspa node/profile. Script-level OTS can be much more expensive in VM work and witness bytes than native verification; native verification adds consensus dependency and upgrade requirements.

Do not conflate hashrate ownership, pool attribution, template selection, share validation, payout custody, accepted DAG block, mature spendable reward, nominal rental listings and actual attack-capable rental capacity. Replace raw Poisson block count with a Qaspa-native blue/red/mergeset/maturity/reorg simulation. Model small solo miners, pool payout modes, sudden ASIC arrival, rented hash, DAA, propagation and fee/security budget.

## 8. Confidence and disagreement register

| Topic | Confidence | Why limited | Evidence needed |
|---|---:|---|---|
| ML-DSA-44 remains reasonable B candidate | 7/10 | Standardized; exact Qaspa code/RNG/side-channel/hardware profile and independent review remain. | FIPS errata disposition, qualified review, cross-target tests and production benchmark. |
| Exact RustCrypto ML-DSA 0.1.2 implementation is independently assured for production | 4/10 | Upstream README says it has never been independently audited; Qaspa uses a Linux x86_64-only ordinary signer and OS RNG without an approved-RBG/FIPS validation claim. Prior pre-release advisories are patched, but this is not a whole-operation audit. | Independent code/side-channel review; FIPS 204 errata mapping; finite rejection-loop and worst-case latency review; ACVP/KAT/Wycheproof; platform qualification. |
| KOC-style OTS is a useful comparator | 6/10 | Public prototype; author says human audit pending; open invariant/liveness issues. | Independent cryptographer, compiled-script adversarial tests, rollback/clone tests and issue resolution. |
| Hash queue is a serious UTXO candidate | 5/10 | Detailed design/model evidence; history-dependent root and DAG/pruning complexity; no production audit. | Rust/RocksDB prototype, adversarial DAG/IBD/reorg, independent oracle and crypto review. |
| KIP #50 epoch rotation + count binding closes LtHash risk | 2/10 | Open Proposed PR with no review submissions; entropy unpredictability, adversarial bias resistance, same-cardinality collision resistance and atomic epoch activation are not established. | Formal entropy/bias model; valid-state padding proof; independent reproduction of ePrint attack; deterministic DAG/reorg/IBD implementation and benchmark. |
| P2SH/P2MR reduces long-term public-key exposure while unspent | 8/10 for this narrow property | Hash commitment hides a key only if it has not leaked via address reuse, xpubs, wallet APIs or other spends; spend still reveals classical key. | Wallet leakage audit, real-world address/xpub exposure analysis, migration/rescue policy and short-window threat quantification. |
| P2SH/P2MR provides full PQ spend authorization | 1/10 | Neither proposal supplies a PQ signature; P2MR needs a separately reviewed PQ leaf/verifier, while P2SH is explicitly secp256k1. | Accepted PQ leaf algorithm, consensus/wallet integration, transaction binding, independent review and deployment evidence. |
| LtHash16 as an unchanged dual-commitment backstop | 3/10 | The ePrint attack reports ~2^81 queries/~2^101 scalar operations and requires at least 550^8 total elements across two colliding states. The nominal Qaspa/Kaspa schedule substitution gives <2^62.30 combined UTXOs only after proving the cumulative supply bound and its application to the snapshot-opening domain. This pass establishes neither premise; other parameters/attacks remain open. | Freeze D07 and minimum-output/element rules; independently reproduce the support threshold; compare strengthened parameters and costs; decide whether dual commitment adds meaningful independent security. |
| Dual commitment improves migration safety | 4/10 | Plausible but disagreement and historical root semantics undefined. | Formal conjunctive rule, migration proof, fault injection and independent security argument. |
| ML-DSA alone justifies "full-L1 PQ" | 1/10 | Category error: signatures do not cover state commitment, PoW, bootstrap, transport or history. | Layered claim and independent review of each trust boundary. |
| Grover mining is impractical under the cited Bitcoin SHA-256 hardware assumptions | 7/10 confidence in the PRX assessment, not an absolute proof | The 2026 PRX Perspective provides a reasoned hardware/error-correction and parallelism argument, but the Grover-mining section is not independently ZK-verified and long-term hardware is uncertain. | Revisit only if fault-tolerant cycle times, quantum parallel search or ASIC economics materially change; compare against independent quantum resource analyses. |
| Bitcoin SHA-256 PoW conclusion transfers unchanged to Qaspa kHeavyHash/GHOSTDAG | 3/10 | PRX models Bitcoin SHA-256 and Bitcoin ASICs, not kHeavyHash, GHOSTDAG, Qaspa DAA or blue/red reward economics. | Reversible kHeavyHash oracle estimate plus Qaspa-specific accepted-blue-work economic simulation. |
| Kaspa has selected one final PQ architecture | 2/10 | Multiple signature/state directions remain open. KIP-16 remains Active but legacy STARK 0x21 is deprecated for new deployments (§2.7); P2MR PR #37 and P2SH Draft PR #48 are unmerged (§§2.13–2.15), and LtHash PR #50 remains Proposed (§2.12). No final PQ signature/state migration is evidenced. | Track each proposal's maturity; require accepted KIP, merged code, release notes, independent cryptographic audit and actual deployment/activation evidence. |

Confidence is confidence in the assessment, not a cryptographic security level.

## 9. Parallel research plan — no premature decisions

| Existing lane | Work | Owner | Exit artifact |
|---|---|---|---|
| RQ-01A state accumulator | MuHash/hash queue/LtHash/dual/SMT/partitioned/Utreexo under one threat model and benchmark. | C + N | Threat matrix, pinned PoCs, comparable measurements, unknowns. |
| RQ-01B history/snapshot | IBD/pruning/reorg trust, source equivocation and root continuity. | C + N | Trust-boundary diagram and fault-injection matrix. |
| RQ-02 signature assurance | ML-DSA/SLH-DSA/stateful HBS/OTS, quantum model, multi-target security. | C + independent reviewer | Assumptions, FIPS errata disposition, review questions. |
| RQ-02 cost | Same node/profile bytes, mass, fees, invalid-input CPU, throughput. | C + N | Reproducible apples-to-apples benchmark. |
| RQ-05/15 wallet | OTS terminal rollover, clone/rollback, expiry, preflight, backup and intent semantics. | W + C | Threat-driven state machine and negative tests. |
| RQ-14 proof system | Pairing vs hash STARK, Cairo/RISC Zero, circuit soundness, verifier, setup/trust and resource bounds. | C + independent reviewer | Separate proof-system assurance report. |
| RQ-18 economics | DAG rewards, PQ cost, solo variance, pools, rented hash, 51% and fee budget. | N + owner | Qaspa-native simulation and D07/D17 evidence. |
| Upstream watch | KIP index, rusty-kaspa, KOC commits/issues, PQV and primary author statements. | Integration | Timestamped source delta log with SHA, maturity, evidence and Qaspa impact. |

### Evidence labels

Every finding must be labelled **PRIMARY FACT**, **AUTHOR CLAIM**, **INDEPENDENT REPRODUCTION**, **SECURITY ARGUMENT**, **OPEN HYPOTHESIS** or **OWNER DECISION**. Include strongest argument for and against, failure modes, migration cost, performance, trust assumptions, unknowns and evidence that would reverse the assessment. An AI-generated audit severity, social post, secondary article or green unit test is not a cryptographic conclusion.

## 10. Provisional Qaspa implications — not new decisions

- Keep Stage B ML-DSA-44 candidate while completing independent review and measurements.
- Do not port KOC or switch to OTS for B; use its failure modes to strengthen wallet state/rollback/preflight/intent tests.
- Expand RQ-01's comparison set, but retain MuHash as current baseline until an explicit D19 decision. Before Public Testnet, D19's exact MuHash threat/review disposition and bounded state-security claim are mandatory at G0/P0-15; any replacement accumulator is a separate conditional Mainnet decision. See [Remaining Work & Acceptance Ledger](../REMAINING_WORK_LEDGER.md).
- Treat Kaspa's December activity as a material upstream research delta, not proof of completed PQ migration and not a requirement to follow its tentative direction.
- Do not claim "fully quantum-resistant L1" based on payment signatures alone.
- No new Stage B feature, D-item, implementation package or CI gate is created by this report.

## 10.1 What still deserves deeper study — prioritized by decision impact

The research library is broad enough that another generic survey is unlikely to change the architecture. The remaining work is concentrated in a few low-confidence claims and missing Qaspa-specific evidence:

| Priority | Existing RQ / decision | Why more study is worthwhile | Exact next evidence | What not to do meanwhile |
|---|---|---|---|---|
| **P0 — before a full-L1/public state-security claim** | RQ-01/RQ-09, D19, G0/P0-15 | MuHash's underlying proof assumes discrete-log hardness, but the practical Qaspa question is a different valid UTXO opening under an already accepted header. The outer digest, canonical UTXO encoding and importer acceptance matter. | Formal fixed-header/multi-target attack game; exact outer-hash binding assumptions; independent cryptographer's written review; bounded public claim. If considering replacement, complete F1–F10 for the chosen design. | Do not claim full-L1 PQ; do not replace MuHash solely because of a theoretical DLP concern or a performance benchmark. |
| **P0 — before public B protocol freeze** | RQ-02/RQ-08/RQ-14, G0 | ML-DSA-44 is the strongest current B candidate, but standardization is not an audit of Qaspa's implementation or full signing context. | Map NIST FIPS 204 errata to exact crate/version/code; independent review of RNG/keygen, secret handling/zeroization, side channels, signing preimage, chain binding, parser failures and malformed-signature DoS; cross-language fixed vectors and production-target benchmarks. | Do not add Falcon/SLH-DSA/OTS as a second B verifier merely to have alternatives. |
| **P0 — before wallet lifetime/recovery promises** | RQ-06/RQ-13/RQ-15/RQ-16/RQ-17, G4 | The 1,024-key inventory, backup coverage, clone/rollback, crash and exact-intent semantics are user-funds risks independent of PQ math. | Adversarial tests for old backup restore, cloned signer, concurrent reservation, key exhaustion, crash at each durable boundary, lost broadcast acknowledgement, selected-chain conflicting reorg and recovery from clean profile. | Do not silently switch random covered keys to HD derivation; do not add RBF/abandon to first B. |
| **P1 — only if considering LtHash/dual commitment** | RQ-01, D07/D19 | The specific LtHash16 support requirement is compared with a conditional nominal-schedule substitution (<2^62.30 combined vs 550^8≈2^72.83 required); cumulative supply and snapshot-domain premises remain unproved. | Freeze D07 and prove cumulative live-supply and snapshot-domain bounds; independently check the 550^8 support requirement; verify one element per nonzero canonical UTXO; compare strengthened parameters and real costs. | Do not copy Solana's u64 capitalization proof or Kaspa PR #50's entropy/count arguments without proving Qaspa invariants. |
| **P1 — Mainnet monitoring, not MVP change** | RQ-07/RQ-18, D17/D18 | PRX's Grover assessment is strong for Bitcoin SHA-256 but not a kHeavyHash/GHOSTDAG resource estimate. | Reversible kHeavyHash circuit estimate plus Qaspa DAA/GHOSTDAG blue/red/mergeset accepted-reward simulation and cost per accepted blue block. | Do not invent a Grover multiplier or replace kHeavyHash based on query complexity alone. |
| **P2 — only if legacy-fund migration or script-tree use justifies it** | RQ-02/RQ-05/RQ-14, P2MR/P2SH upstream | P2MR/P2SH can reduce key exposure before spending, but neither is a PQ signature; P2MR also has underspecified tree/proof/resource details. | Decide the actual legacy-fund/migration use case; formalize tree vectors, leaf semantics, KIP-5/KIP-10/KIP-17 compatibility, resource/DoS limits and a concrete PQ leaf before any consensus proposal. | Do not add either mechanism to Stage B simply because upstream labels it quantum resistance. |
| **P2 — future proof systems only** | RQ-14 | KIP-16's general framework remains Active, but legacy STARK 0x21 is deprecated/unsound for new deployments and BN254 Groth16 is not PQ. | Start from a new proof system with pinned dependencies, public setup/trust assumptions, circuit audit, claim-substitution negatives and proof regeneration/migration policy. | Do not port 0x21 or treat generic Groth16 as PQ. |

**Current recommendation after this pass:** keep the Stage B ML-DSA-44 candidate and current MuHash baseline; do not adopt Kaspa's P2MR, P2SH, LtHash or KOC experiments by imitation. The highest-value next work is independent assurance of the exact Qaspa implementation and closing D19's bounded state-security claim—not adding another cryptographic primitive. This is a research prioritization, not a new D-item, package, gate or owner decision.

## 11. Source register

### Primary
- KIP index: https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/README.md
- KIP-17: https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0017.md
- KIP-20: https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0020.md
- KIP-21: https://github.com/kaspanet/kips/blob/d832dbd89347dcb16d3d83bf6755b081714cbcb2/kip-0021.md
- Proposed epoch-bound LtHash KIP PR #50: https://github.com/kaspanet/kips/pull/50
- Proposed KIP-XXXX source at pinned PR head: https://github.com/kaspanet/kips/blob/f2981bcad763fa664064fc1b8e2fc84e22ea143f/kip-XXXX.md
- Kaspa native STARK legacy verifier deprecation / SDK update PR #1176: https://github.com/kaspanet/rusty-kaspa/pull/1176
- Kaspa P2MR proposal PR #37 (informal title uses KIP22): https://github.com/kaspanet/kips/pull/37
- Kaspa Falcon-512 padded verifier Draft PR #761: https://github.com/kaspanet/rusty-kaspa/pull/761
- RISC Zero GHSA-g6qg-9j8p-7j87: https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87
- Ethereum Foundation BN254 warning: https://blog.ethereum.org/en/2026/12/06/bn254-security-warning
- PRX Quantum 2026 resource estimate and explicit Bitcoin SHA-256 PoW assessment (see §2.11; Grover mining not practically relevant under modeled assumptions): https://doi.org/10.1103/j3xf-bw18
- Quantum Bitcoin mining cost model (2023): https://doi.org/10.1016/j.bcra.2023.100141
- Kaspa Rusty v2.1.0 node release (22 September; precedes and does not contain the later SDK/deprecation merge): https://github.com/kaspanet/rusty-kaspa/releases/tag/v2.1.0
- Open Kaspa ZK infrastructure review question #1058 (no public answer recorded): https://github.com/kaspanet/rusty-kaspa/issues/1058
- Solana SIMD-0215: https://github.com/solana-foundation/solana-improvement-documents/blob/1974773ff2279699b534e41934248c40a1413bfa/proposals/0215-accounts-lattice-hash.md
- Solana SIMD-0215 security clarification PR #669: https://github.com/solana-foundation/solana-improvement-documents/pull/669
- Bitcoin BIP-360: https://bitcoin.org/bip/360/
- Bitcoin BIP index / BIP-361 status: https://bitcoin.org/bips/
- Ethereum PQ roadmap: https://pq.ethereum.org/
- Ethereum protocol priorities, 7 Sep 2026: https://blog.ethereum.org/2026/09/07/protocol-priorities
- Ethereum PQAI, 23 Nov 2026: https://blog.ethereum.org/2026/11/23/pqai-0
- rusty-kaspa inspected master: https://github.com/kaspanet/rusty-kaspa/tree/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1
- Rusty Kaspa DAGKnight UMC tree PR #1186 (separate `dagknight` base; not a UTXO commitment): https://github.com/kaspanet/rusty-kaspa/pull/1186
- KOC inspected master: https://github.com/michaelsutton/kaspa-ots-chain/tree/d04d0fd9e954c4d781154c7406402d7db5a502c3
- KOC issues #1/#2/#4: https://github.com/michaelsutton/kaspa-ots-chain/issues/1 ; https://github.com/michaelsutton/kaspa-ots-chain/issues/2 ; https://github.com/michaelsutton/kaspa-ots-chain/issues/4
- Kaspa PQV experiment: https://github.com/aglov413/kaspa-pqv/tree/960d6ed24b8babe08f67d547ad3d3a2ab4121fe8
- Hash-queue UTXO design note (proposal): https://gist.github.com/someone235/cdaec4cd48a3447621f0e70f77769bd0
- NIST FIPS 204/errata: https://csrc.nist.gov/pubs/fips/204/final
- NIST FIPS 205: https://csrc.nist.gov/pubs/fips/205/final
- NIST SP 800-208: https://csrc.nist.gov/pubs/sp/800/208/final
- NIST IR 8547 (Oct 2026): https://csrc.nist.gov/pubs/ir/8547/final
- Quantum Bitcoin mining cost model, Blockchain: Research and Applications (2023): https://doi.org/10.1016/j.bcra.2023.100141
- IETF RFC 9958 (June 2026): https://datatracker.ietf.org/doc/html/rfc9958
- BLAKE3 specification: https://github.com/BLAKE3-team/BLAKE3-specs/blob/master/blake3.tex

### Secondary discovery only
- Kaspa R&D weekly, 6 Dec: https://kaspa-lens.com/kaspa/rnd-weekly/quantum-resistant-vault-prototype-needs-no-hard-fork-2026-w49
- Hash queue reporting, 6 Dec: https://kaspa.news/articles/hash-it-out-inside-the-hash-queue-designed-to-replace-muhash-in-kaspa-and-the-push-for-january
- LtHash explainer: https://kaspa.news/lab/what-is-lthash

Secondary reporting is not a normative protocol source. Social/chat posts must be captured directly with timestamp and author identity before being treated as primary evidence.
