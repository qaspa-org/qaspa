# Authorization model and default signature suite (18 Dec 2026)

## Owner decision — 20 December 2026 — signature groups deferred

Signature groups are deferred until after MVP. They are not required for the operational Testnet or the first monetary Mainnet. Keep one signature per input, ML-DSA-44 for Testnet and ML-DSA-87 as the Mainnet default, subject to the existing suite and release qualification.

This closes the MVP group choice. It supersedes the 18 December option A below and the group-timing question left open in the [20 December launch decisions, PR #137](https://github.com/qaspa-org/qaspa/pull/137). Keep the existing versioning discipline. This decision introduces no new signing protocol, construction, runtime switch or activation framework. It approves no deployment.

Historical group proposals, estimates and results below remain research. New evidence may justify a separate later owner decision. There is no commitment to implement groups in a future upgrade. The full **1,900–4,000 changed-line estimate** in [the 18 December component table below](#0-revision-later-on-18-dec-2026-minimal-genesis-set-no-policy-language-yet) covers consensus/accounting, wallet, interoperability and tests. It is a planning estimate, not an approved work package or a measured delivery cost.

**Status: research requested by the owner on 2026-12-18. This is not a protocol activation.**

Owner questions behind this document:
- The owner confirmed the direction: a curated suite list, planned additions, and a creation sunset for weakened suites.
- Compare Kaspa's script-opcode approach critically, and say whether a stronger foundation is worth extra effort before launch.
- Choose ML-DSA-65 or ML-DSA-87 as the default, judged by real-world adoption and by launch at scale.

Relationship to other documents:
- This extends §4 and §4.1 of the same-day [decision review](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md) and supersedes it where they differ.
- An independent adversarial critique was applied. Its corrections are marked *(critique)*.

Evidence labels:
- **[P]** primary source.
- **[S]** secondary source.
- **[NF]** not found.

The analysis and proposals are the reviewer's.

## 0. Revision later on 18 Dec 2026: minimal genesis set, no policy language yet

The owner asked whether diverging from Kaspa is justified and whether typed policy v1 over-complicates the launch. After checking the accepted scope and Kaspa's actual trajectory, **the recommendation changes** from "typed policy v1 at genesis" to a minimal fixed set.

**Facts behind the change:**
- [QASPA_MVP.md](../QASPA_MVP.md) lists "General smart-contract/L2 scope" as explicitly deferred (P2).
- The first Stage A release must reuse the exact released B output, script and signing domain, with no consensus change.
- OPEN_DECISIONS §10 already accepted a compact, enforceably-PQ output, and notes that "a generic script hash is not enough if arbitrary classical scripts remain spendable".
- On #90 the PQ profile bypasses the inherited script engine entirely (`crypto/txscript/src/lib.rs:442-445`). The inherited baseline predates Kaspa's Toccata covenant and ZK opcodes.
- Kaspa itself [P], checked 18 Dec 2026:
  - Toccata has been active on mainnet since 30 Jun 2026: covenants, plus ZK verification through `OpZkPrecompile`.
  - Covenants are authorized by Schnorr/ECDSA.
  - The usable ZK system is Groth16, which KIP-16 itself calls "not quantum safe". The STARK path is deprecated for new deployments.
  - PQ opcodes exist only on the `pq` branch and testnet 14, as P2SH scripts. No native PQ address type has been decided.

So Kaspa's direction solves a different problem: it adds programmability, and opt-in PQ, to a classical chain. Following it now would mean several things at once:
- syncing Toccata;
- re-enabling the script engine;
- disabling every classical signature opcode;
- giving up on PQ for ZK.

All of that would happen before the PQ payment network launches.

**Revised recommendation:**

| Option | Reliability | Confidence | Authorization-specific lines |
|---|---:|---:|---:|
| **A. Minimal fixed set at genesis (recommended).** Single-key suite plus one fixed vault template `AND(ML-DSA, SLH-DSA)`, closed versioned list, "unknown = invalid at creation". Optionally a fixed k-of-n multisig template. Programmability decided later as a separate proposal. | 8 | 7 | 500–1,000; +600–1,200 with multisig |
| B. Typed policy v1 at genesis (§5) | 6 | 5 | 3,800–7,000 |
| C. Kaspa-style script engine with PQ opcodes | 4 | 6 | 2,500–5,000, plus a Toccata sync and an interpreter audit |

**Notes on the options:**
- All three need the same signature-groups work (900–1,700 lines), the per-suite witness cap and the suite framework.
- When programmability is actually wanted, evaluate C against B again. By then Kaspa's PQ path may be activated and reviewed.
- Several weaknesses listed in §4 are fixable within a script design rather than inherent to it: the 32-byte message and flat pricing. The OR weakness applies to any language with alternative paths, including §5.

§3 (curated list, creation-time sunset) and §7 (65 vs 87) remain valid. §5 is kept as a candidate design for a later, separately approved proposal.

**Owner direction, 18 Dec 2026 — MVP first.** Do not overcomplicate the launch; add features later. This is guidance only. It is not a D-item, and it does not change the decision register.

The reviewer's split under that guidance:

| When | What | Why there |
|---|---|---|
| Genesis (MVP) | One default single-key suite. Closed versioned suite list with "unknown = invalid at creation". Signing message keeps its suite/version/mode bytes (already in #90: `[1,1,1]`, `pq_payment.rs:63`), so a v2 message can be added cleanly later. | Cheap now; these are what make later additions clean |
| First upgrade after launch (planned activation) | Security+ vault template, signature groups with the per-change floor, more outputs, coinbase merging, per-suite witness cap | Valuable, but none is needed to launch. Each can be added without moving existing coins. |
| Later, separate proposal | Multisig/policies, programmability (script engine vs policy) | Outside the accepted MVP scope (P2) |

**Code volume for bringing the vault and signature groups into genesis** (reviewer estimate, confidence 4–5). Calibrated against #90:
- `crypto/mldsa/src/payment.rs`: 255 lines.
- `consensus/core/src/hashing/pq_payment.rs`: 271 lines.
- `execute_pq_spend`: about 50 lines.
- Wallet `payments.rs`: 2,480 lines. `payment_keys.rs`: 1,903 lines.
- `cli/src/modules/pq.rs`: 392 lines.
- Go `pqaddress.go`: 149 lines.

SLH-DSA comes from the RustCrypto `slh-dsa` 0.2.0 stable crate. No in-house implementation is needed.

| Component | Vault | Groups |
|---|---:|---:|
| Default suite switch 44 → 65/87 (constants, sizes, vectors) | 100–300 (needed in any case) | — |
| Suite framework: per-suite witness cap and signature mass, creation rule | 600–1,200 | — |
| SLH-DSA wrapper: seed keygen, hedged signing, verify, context | 300–600 | — |
| Vault suite: commitment over both keys, witness, AND verification, address version | 300–600 | — |
| Groups, v2 SHAKE256 digest, per-group message, two-pass validation, signature cache, mempool | — | 700–1,300 |
| Per-change floor, output limit, dust | — | 200–500 |
| Wallet core: vault keys and derivation, Main/Vault, transfers, grouped signing, fees | 700–1,400 | 400–900 |
| CLI | 100–250 | 50–150 |
| Services: Go address parsing, indexer/explorer display | 150–400 | 0–100 |
| Tests, vectors, fuzzing, E2E | 600–1,300 | 500–1,100 |
| **Total** | **≈ 2,800–5,800** | **≈ 1,900–4,000** |

Vault and groups together, with overlap removed: about 4,500–9,500 lines. This is about the size of the existing PQ payment foundation.

**Options:**

| Option | Reliability | Confidence | Lines |
|---|---:|---:|---:|
| **A. Groups and the v2 signing format in genesis; vault in the first upgrade (recommended).** The signing format is the integration contract for every wallet, exchange and hardware device, so it should be final at launch. Adding the vault later is additive: a new address type. Default suite ML-DSA-87. | 8 | 6 | ≈ 2,000–4,300 |
| B. Vault and groups in genesis. Default ML-DSA-65; vault = ML-DSA-65 AND SLH-DSA-SHA2-192s, one ML-DSA parameter set. | 7 | 5 | ≈ 4,500–9,500 |
| C. Neither: suite switch only, both in the first upgrade | 7 | 7 | ≈ 100–300 |

**Note on option C.** Integrators would then have to support two signing formats.

**Historical owner decision, 18 Dec 2026: option A, superseded for group timing by the 20 December decision above.** It is recorded in [OPEN_DECISIONS.md](../OPEN_DECISIONS.md#owner-directions-of-18-december-2026-retained).

**Consequence for the default suite.** If the vault is not in genesis, the default suite alone protects every coin at launch. Coins created under it stay under it unless their owners move them. This strengthens the case for ML-DSA-87 at genesis (reliability 7, confidence 6). Launch wallets are software wallets, and Ledger's PQ SDK is experimental until its hardened release planned for 2027, so hardware-wallet support does not block the MVP.

## 1. Decision-facing summary

This table and §7 and §9 keep the alternatives as studied. Current direction: ML-DSA-87 is the Mainnet default, signature groups are deferred after MVP, and the Security+ vault is the first planned upgrade after launch, as a fixed template. See [OPEN_DECISIONS.md](../OPEN_DECISIONS.md#launch-decisions-of-20-december-2026) and the [retained 18 December directions](../OPEN_DECISIONS.md#owner-directions-of-18-december-2026-retained). Consensus details still await a freeze.

| Question | Recommendation | Reliability | Confidence |
|---|---|---:|---:|
| Default suite | **Close call.** Settle it by measuring signing on 2–3 target hardware wallets. ML-DSA-87 if they sign it acceptably, otherwise ML-DSA-65 (§7). | 7 | 5 |
| Security+ vault | Fixed vault template `AND(ML-DSA, SLH-DSA-SHA2-192s)`. Needs a per-suite witness cap and signature groups. | 8 | 6 |
| Authorization model | **Superseded by §0:** a minimal fixed set at genesis. Typed policy v1 (§5) is only a later candidate. | 8 | 7 |
| Creation sunset | Enforced at output creation, through a visible type mask in every policy output script (single-key outputs show their suite in the script version). Never enforced at spend time. | 8 | 6 |
| Application signatures | Applications sign inside the payload with any scheme. Coins move only under Qaspa suites. | 9 | 8 |
| Kaspa-style script opcodes | Not at genesis. A later "script leaf" type remains possible by planned activation. | 7 | 6 |

Typed policy v1 in brief:
- Keys come from the closed suite list.
- Combinators are AND, k-of-n and timelocks.
- Only the path actually used is revealed.
- Unknown types are rejected when an output is created.
- No general script VM.

## 2. Application signatures inside the payload

- PR #90 still rejects non-empty payloads (`pq_payment.rs:51`).
- Once #93 enables payloads, the PQ message will cover the payload length and bytes (`pq_payment.rs:92-93`). So every payload is authenticated by the sender's PQ signature.

What applications can and cannot do:
- They may add their own signatures inside the payload: classical, compact or batched. Nodes do not verify them.
- These signatures cannot move coins.
- Whatever an application builds on them is only as strong as those signatures.
- They do not make a transaction cheaper. The Qaspa witness is still required. What they enable is packing many application messages into one transaction.

## 3. Curated suite list and creation sunset

**Closed list.**
- A suite is a key type, for example ML-DSA-87 or SLH-DSA-SHA2-192s.
- A new suite goes through three steps:
  1. proposal;
  2. measurement of CPU cost, sizes and hardware support;
  3. planned activation at a fixed height.
- Example candidate: FN-DSA (Falcon), once FIPS 206 is final.

**Creation sunset at creation time only** *(critique)*. The earlier idea enforced the sunset at spend time, comparing the UTXO's creation DAA score with sunset(S). It would freeze funds:
- The DAA score in a UTXO entry is the score of the accepting chain block (`utxo_diff.rs:234`). It is not the moment the transaction was signed.
- So a payment sent before the sunset but accepted after it would create an output that can never be spent.
- So would any later deposit to a policy address whose only path uses suite S.
- The sender cannot see the suites hidden inside a policy commitment.

**Fix: a visible type mask.**
- Every policy output script carries a small visible mask of the leaf types used in its paths: suites, timelock kinds, and leaf version.
- Consensus checks the mask in two places:
  - **At creation:** reject an output whose mask contains a sunset or not-yet-active type. The transaction is then invalid, and its inputs stay with the sender. Nothing is frozen.
  - **At spend:** the types in the revealed path must be a subset of the mask. A hidden path using an undeclared type is unspendable. Wallets never build such a path, and it can only hurt its own author.
- Single-key outputs already show their suite in the script version, so the same creation-time rule applies to them.
- Cost: 2–4 bytes per policy output, plus a minor privacy leak: the set of types used becomes visible.

The same mask also settles **unknown future types** *(critique)*:
- Outputs cannot hide a not-yet-active type, so no future activation decides retroactively how existing outputs can be spent.
- Activation applies only to outputs created after it.

## 4. Kaspa's approach, examined critically

State as of 17 Dec 2026, rusty-kaspa `pq` branch `db206130` [P]:
- `OpSphincs` covers 12 FIPS 205 sets at one flat price of 200,000 script units.
- `OpSigHash` returns the 32-byte Schnorr sighash.
- WOTS+C (`OpWotsC`) is still an open PR.
- KIP-17 and KIP-20 (introspection, covenant IDs) are active.
- KIP-24 and KIP-25 (tx v1, compute budget) are drafts.

**Weaknesses:**
1. **Binding is the script author's job.** `OpSphincs` verifies whatever 32-byte hash is on the stack. If a script forgets `OpSigHash`, the signature is not tied to the transaction.
2. **The 32-byte sighash caps signed-message collision strength at 2^128.**
3. **One price for 12 parameter sets.** I found no per-set benchmarks [NF], so there is a mispricing risk.
4. **OR silently weakens.** `OpIf/OpElse` can express OR(Schnorr, SPHINCS), and that spend is exactly as strong as Schnorr.
5. **Size.** The script-based PQ vault prototype has inputs of 8,711 bytes, about 26 vault payments per block. Its own label: "Do not use with real funds".
6. **Audit surface.** General interpreters have a long failure history:
   - CVE-2010-5137, CVE-2010-5141, CVE-2024-52911;
   - quadratic hashing, fixed by BIP-143;
   - underpriced state opcodes (EIP-150);
   - Kaspa's own KIP-24 calls the sig-op count in the sighash a v0 mistake.

**Strengths:** the most flexibility (covenants, true vaults with cancel, tokens), a shared ecosystem, and work already in progress.

## 5. Typed policy v1 (reviewer's proposal)

**Shape.**
- **Address types.** Two kinds:
  - single-key: suite plus a 32-byte key commitment, as in #90;
  - policy: type mask plus a commitment to a policy root.
- **Policy root.** A Merkle tree of alternative spending paths. Spending reveals only the path used, plus its proof (as in BIP-341/BIP-360 P2MR).
- **Path.** One expression built from:
  - `key(suite, pk)`;
  - `all(...)`;
  - `thresh(k, ...)`;
  - `after_relative`, `after_absolute`.
- No arbitrary opcodes.

**What it covers:**
- **Hybrid vault:** `all(ML-DSA, SLH-192s)`.
- **Exchange cold storage:** `thresh(3, 5 keys)`. Context: Fireblocks says PQ threshold MPC rolls out "through 2027". Threshold ML-DSA papers exist, but none are in production [P/S].
- **Inheritance and recovery:** an owner path, plus a path `all(heir, after_relative(1 year))`.
- **2FA-like co-signing**, with a recovery path.

**Consensus rules for safety:**
1. **Canonical witness.**
   - The witness holds exactly the signatures the path needs, in key order.
   - `thresh` carries a bitmap whose popcount equals k. Bits beyond n are zero, and 1 ≤ k ≤ n ≤ 16.
   - Nesting depth and path size are bounded.
   - No extra signatures or data are allowed (Stellar's `TX_BAD_AUTH_EXTRA`).
2. **No duplicate keys** *(critique)*. The same `(suite, pk)` may not appear twice in a path. Every key in a path signs the same message, so `thresh(2, [K, K, X])` would let one key holder satisfy a 2-of-n alone.
3. **Merkle tree specification** *(critique)*. It must be written down, with vectors and fuzzing, before freeze. Required elements:
   - tagged leaf and node hashes with different domains;
   - no duplicated last node (the CVE-2012-2459 class);
   - a leaf version inside the leaf hash;
   - internal nodes as wide as the root;
   - a canonical mapping from direction bits to the path index;
   - a bounded depth.
4. **Fixed signed message.** The per-group message from the [signature groups](SIGNATURE_GROUPS_AND_TRANSACTION_SHAPE_2026-12-18.md) report §4, which carries the full output script and the path index.
5. **Timelocks bind to transaction fields** *(critique)*. They are checked against `lock_time`/`sequence`, never against the current DAA score. That keeps validity context-free, so the mempool stays correct across reorgs.
6. **Predictable cost.** Mass is per-suite verification cost over the revealed path, plus the proof bytes.
7. **Wallet-visible security level.** A path's strength is that of its weakest required element. A policy's strength is that of its weakest path. Wallets show this. Consensus does not judge it.

**Commitment width for policy addresses: 48 bytes (BLAKE2b-384).** Reliability 7, confidence 5.
- A co-signer controls both sides of a collision, and a collision converts directly into theft.
- Address commitments cannot be widened without moving coins.
- The same width applies to internal tree nodes, and the signed message carries the full script, so nothing narrower undercuts it.
- 32 bytes remains defensible: Bitcoin P2WSH accepts 2^128.

**Not covered at genesis:**
- Covenants. A true vault with delay and cancel needs a constraint on the destination of the next output.
- Application logic.

Both are possible later as new leaf types.

## 6. Options and cost

The line counts are reviewer estimates, confidence 4.

| Option | Reliability | Confidence | Lines incl. tests | Notes |
|---|---:|---:|---:|---|
| **A. Typed policy v1 at genesis (recommended)** | 7 | 6 | 3,800–7,000 | Multisig, vault and recovery from day one; finite surface that can be analysed. Rough split: consensus 1,300–2,400; wallet core with descriptors and multi-party signing 1,500–3,000; vectors and fuzzing 1,000–1,600. |
| B. Single-key suites and a hybrid vault at genesis; policy v1 later | 7 | 7 | 1,000–1,900 now | Smaller launch scope. Exchanges integrate single-key first. A later policy needs a planned activation. |
| C. Enable the inherited script engine with PQ opcodes (Kaspa-like) | 5 | 6 | 2,500–5,000 plus a large audit | The weaknesses in §4 |

**Scope warning.** Option A enlarges the Mainnet scope. It needs an owner decision, an updated phase plan, and a normative specification with vectors before any code is written.

## 7. ML-DSA-65 or ML-DSA-87 as the default

**Who chose what:**

| Who | Choice | Stated reason | Date | Label |
|---|---|---|---|---|
| Sui | ML-DSA-65 | "instead of the cheaper ML-DSA-44"; "Level 1 gives you less room if the security estimate moves". No reason given against 87. | 18 Aug 2026, upd. 14 Dec 2026 | [P] |
| QRL 2.0 / Zond | ML-DSA-87 | Level 5; no explicit reasoning found | 2025 | [P]/[S] |
| NSA CNSA 2.0 | ML-DSA-87 only | National-security systems | FAQ v2.1 | [S] |
| CIRG | "choose the highest security level each application can support", plus hybrids across different mathematics | New quantum attack on module lattices: quasi-polynomial in ring degree n **for fixed rank k**. Levels grow by raising k. | 30 Nov 2026 | [P] |
| IBM | "selecting the highest security level their applications can support"; "increasing the rank is the right approach" | Attack cost still grows exponentially (with rank) | 1 Dec 2026 | [P] |
| Ledger | 44 and 65 standard; "ML-DSA-87 is not enabled by default"; without optimization 87 "exceeds the stack budget on LNX devices" | Device SRAM is 28–40 KB | mid-2026 | [P] |
| Apple CryptoKit, AWS KMS | 65 and 87 (AWS also 44) | — | 2025–2026 | [P] |

**Low-stack Cortex-M4 implementation** ([arXiv 2604.15868](https://arxiv.org/abs/2604.15868), Table 5) [P]:

| Set | Total signing RAM | Sign cycles | Verify cycles |
|---|---:|---:|---:|
| ML-DSA-65 | 13,949 B | 21.7 M | 6.8 M |
| ML-DSA-87 | 17,667 B | 27.2 M | 11.7 M |

The paper notes that 87 "exceeds this budget (17,667 B)" for a 16 KB target.

**Qaspa numbers** (signature-groups report §2; blocks of about 500 KB at 10 BPS):

| | ML-DSA-65 | ML-DSA-87 |
|---|---:|---:|
| 1-in/2-out payment | ≈ 5.5 KB | ≈ 7.5 KB (+36% fee, permanently) |
| Maximum payments per second | ≈ 900 | ≈ 660 (−27%) |
| Headroom over the D18 target of 10/s | ≈ 90× | ≈ 66× |
| Archive growth at 10/s | ≈ 1.7 TB/year | ≈ 2.3 TB/year |
| Verify CPU at full load | trivial (Apple M2 Max: 23 µs for 65 [P]) | ≈ 1.7× of 65, still trivial |
| Hardware wallets | standard on Ledger | opt-in on Ledger with an optimized build; may not fit smaller secure elements or Java Card smart cards |
| Air-gapped QR / BLE / NFC | ≈ 5.5 KB to transfer | ≈ 7.5 KB, about 1.4× longer animated QR or transfer |

**Analysis.**
- Raising rank is how every ML-DSA level gains margin against the November attack line. CIRG and IBM therefore point in the same direction: higher is better, without quantifying by how much [NF].
- The real hedge against a lattice break is a different mathematics, meaning SLH-DSA in the vault policy. The rank margin of 87 over 65 is a second line of defence, not the main one.
- 87 costs every user 36% more per payment, forever. That cost lands on everyday payments, which are exactly where hardware support matters most.
- One ML-DSA parameter set across the standard suite and the vault reduces the audit and test surface. It does not add cryptographic diversity.
- If 65 is chosen, ML-DSA-87 can be in the genesis list as a reserved suite with zero activation delay. That avoids a later hard fork if 87 becomes necessary.

**Options:**

| Option | Reliability | Confidence | When to choose |
|---|---:|---:|---|
| A. 87 default; vault `all(87, SLH-192s)` | 7 | 5 | 87 signs acceptably on 2–3 target hardware wallets, and the owner accepts +36% per payment |
| B. 65 default; vault `all(87 or 65, SLH-192s)`; 87 in the genesis list | 7 | 5 | Hardware support or fees for everyday payments matter more than extra lattice margin |

Choosing between A and B is a values decision, settled by one measurement: signing time and RAM on 2–3 real devices.

## 8. What changed versus the morning review

| Morning | Now | Why |
|---|---|---|
| Default ML-DSA-65 | 65 or 87, decided by hardware measurement | New adoption and hardware evidence; the owner's risk preference; a fair comparison of costs |
| Vault as a separate suite | Vault is the policy `all(ML-DSA, SLH-192s)`; needs a per-suite witness cap (10,000 today) and groups | Policy unifies vault, multisig and recovery; the current consensus cap rejects the vault witness |
| AND combinator only (400–800 lines) | Typed policy v1 (3,800–7,000 lines) | The owner prefers to invest more before launch where it yields much more |
| Creation sunset | At creation, via a visible type mask | The spend-time variant would freeze funds |
| 32-byte single-key; ≥ 48-byte future multi-party | Same, now concrete: policy addresses use 48 bytes, internal nodes and the message carry the same width | A collision here is direct theft, and the width is irreversible |

## 9. Open owner questions

1. ML-DSA-87 or ML-DSA-65 as the default, after the hardware measurement?
2. Typed policy v1 at genesis (option A), or single-key plus vault first (option B)?
3. A true vault with delay and cancel (a covenant primitive) for Mainnet, or later?
4. A 48-byte or 32-byte policy-address commitment?
5. Accept the visible type mask (a small privacy cost) as the sunset and upgrade mechanism?
