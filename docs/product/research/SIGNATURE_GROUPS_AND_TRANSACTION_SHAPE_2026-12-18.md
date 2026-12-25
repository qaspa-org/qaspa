# Signature groups and transaction shape (18 Dec 2026)

**Current owner decision, 20 December 2026.** Signature groups are deferred after MVP and are not required for Testnet or the first Mainnet. Keep one signature per input, ML-DSA-44 for Testnet and ML-DSA-87 as the Mainnet default. The [20 December owner decision](AUTHORIZATION_MODEL_AND_DEFAULT_SUITE_2026-12-18.md#owner-decision--20-december-2026--signature-groups-deferred) closes the MVP choice and preserves versioning without adding a new protocol or switch. The recommendations and measurements below remain historical research. Reconsideration requires a separate later owner decision and creates no future implementation obligation.

**2026-12-18 — owner-requested research, not a protocol activation.**

The owner asked for a deeper look at two ideas from the same-day [decision review](PQ_SUITES_STATE_SCALE_DECISION_REVIEW_2026-12-18.md) §6, including the cryptographic side:
- one signature per lock (a "signature group");
- more outputs per transaction.

Code facts refer to PR #90 at commit `2985c982ce27937e74a0f509d73a0b0e0cab8a5b`. Evidence labels: **[P]** primary, **[S]** secondary, **[NF]** not found. Analysis and proposals are the reviewer's. An independent adversarial critique was applied; its corrections are marked *(critique)*.

## 1. Decision-facing summary

| Proposal | Recommendation | Reliability | Confidence |
|---|---|---:|---:|
| Signature groups: one witness per distinct spent `ScriptPublicKey`, ALL mode only, new v2 domain | Adopt before genesis, with the normative signer rule in §5 | 8 | 6 |
| Per-UTXO-change size floor for every input and output, calibrated from tree measurements | Mandatory companion of groups and of a higher output limit | 8 | 7 |
| Once-per-transaction 64-byte digest (SHAKE256), length-prefixed encoding, per-group message carrying the full group script | Adopt together with groups | 8 | 7 |
| Per-suite consensus witness limit instead of the inherited 10,000-byte cap | Required for any hybrid vault | 9 | 8 |
| Raise the output limit (consensus bounded by mass; relay policy in the tens to low hundreds) | Adopt after the floor is measured | 7 | 6 |
| Merge same-script outputs in the coinbase | Optional, small; complements groups | 6 | 6 |
| Cross-input signature aggregation (CISA-style) | Not available for lattice/hash signatures; do not plan on it | 8 | 7 |

**Main findings.**

1. **A hybrid vault witness is consensus-invalid today** *(critique)*.
   - The inherited consensus cap is `max_signature_script_len: 10_000` (`consensus/core/src/config/params.rs:596`), enforced by the transaction validator.
   - In pq-only mode, the relay policy also caps the witness at 3,739 bytes.
   - A lattice plus SLH-DSA-SHA2-192s witness is about 21.5–23.5 KB.
   - The cap is a genesis parameter. It must become a per-suite or per-policy limit, sized from measured verification cost and memory.
2. **Even with the cap raised, the vault needs groups.**
   - A standard transaction is at most 100,000 transient mass, which is 25,000 bytes.
   - Without groups, that fits exactly **one** vault input.

## 2. Today's numbers

**Mass constants on #90:**
- `params.rs:605-608`:
  - `mass_per_tx_byte = 1`
  - `mass_per_script_pub_key_byte = 2`
  - `mass_per_sig_op = 800`
  - `max_block_mass = 2,000,000`
- `constants.rs:22`: transient mass is 4 × bytes, so a block holds about 500 KB.
- `mining/src/mempool/check_transaction_standard.rs:26,53-57`: a standard transaction may not exceed 100,000 compute mass or 100,000 transient mass.

**Serialized sizes** (`mass/mod.rs:13-59`):

| Part | Bytes |
|---|---:|
| Input | 52 + witness |
| Output with a 32-byte commitment | 50 |
| Transaction overhead | ≈ 94 |

Witness sizes come from FIPS 204/205 plus ≈ 7–10 bytes of framing.

| Spend authorization | Witness | Inputs per standard tx (no groups) | 1-in/2-out payment | Payments per block (transient-bound) |
|---|---:|---:|---:|---:|
| ML-DSA-44 (#90 today) | 3,739 B | 6 | ≈ 3,985 B | ≈ 125 |
| ML-DSA-65 | ≈ 5,268 B | 4 | ≈ 5,514 B | ≈ 90 |
| ML-DSA-87 | ≈ 7,226 B | 3 | ≈ 7,472 B | ≈ 66 |
| ML-DSA-65 AND SLH-DSA-SHA2-192s | ≈ 21,550 B | 1, and only after raising the 10,000-byte cap | ≈ 21,796 B | ≈ 22 |
| ML-DSA-87 AND SLH-DSA-SHA2-192s | ≈ 23,508 B | 1, and only after raising the 10,000-byte cap | ≈ 23,754 B | ≈ 21 |

**Reward consolidation.**
- `coinbase.rs:120-146` creates one output per merged blue block. That is about 10 outputs per second network-wide, or ≈ 864,000 per day.
- Without groups, merging them at 3–4 inputs per transaction takes ≈ 216,000–288,000 transactions per day, or 2.5–3.3 per second.
- That is a quarter to a third of the D18 target of 10 payments per second.

**Full-load node resources** *(critique; independent of suite choice)*:
- The block budget is about 500 KB of bytes, at 10 BPS.
- That means about 5 MB/s sustained, roughly 40 Mbit/s.
- An archive with full blocks grows by about 158 TB per year.
- The pruning window and the IBD budget must be sized for full blocks, not for the 10 payments per second target.

## 3. Precedents

- **CKB script groups [P].**
  - A lock script runs once per group of inputs with the same lock.
  - The signature covers the transaction hash plus the group's witnesses.
  - This is in production, including with a SPHINCS+ lock.
- **Bitcoin CISA / half-aggregation [P].**
  - These are drafts that rely on Schnorr algebra.
  - Lattice and hash signatures do not have that algebra, so this is a different mechanism.
- **BIP-143 [P].**
  - It removed quadratic sighash hashing by computing per-transaction hashes once.
  - It also signed the spent amount, so hardware wallets are no longer blind to amounts.
- **Stellar [P].**
  - It rejects extra signatures (`TX_BAD_AUTH_EXTRA`).
  - This is a model for a strict, canonical witness.

## 4. Proposed group rule (reviewer's design for evaluation)

1. **Group key.** The full spent `ScriptPublicKey`, meaning the version plus the bytes. Inputs with different suites or policies never share a group.
2. **Lead input.** The lead is the lowest input index in the group.
   - The lead carries the whole witness.
   - Every other input of the group has an empty `signature_script` and `sig_op_count = 0`.
   - The lead's `sig_op_count` equals the number of verifications its authorization needs.
   - Any other placement is invalid.
3. **Transaction digest.** `D = SHAKE256-512` over a domain-separated encoding computed once per transaction.
   - The encoding must be the same **length-prefixed** encoding as today (`pq_payment.rs:60-94`):
     - chain id;
     - version;
     - input count;
     - per input: outpoint, sequence, `sig_op_count`, spent amount and spent script;
     - output count and outputs;
     - lock time, subnetwork, gas;
     - payload length and bytes.
   - *(critique)* Bare concatenation is not acceptable.
   - Why SHAKE256 rather than BLAKE2b: ML-DSA already depends on SHAKE256 internally, so D adds no new hash assumption. It is also an approved function for FIPS modules (HSMs, cloud KMS) that exchanges may use to build or check the message.
4. **Per-group message.**
   - Format: `M = domain_group_v2 ‖ sighash_type(ALL) ‖ lead_index ‖ len ‖ full group ScriptPublicKey ‖ D`.
   - Signing: pure ML-DSA, or the hybrid pair.
   - *(critique)* The **full** script is included, not a 256-bit hash of it. Otherwise a 2^128 collision would undercut a 48-byte policy commitment.
5. **One mode.** v2 defines only ALL, with a reserved sighash byte. Any future mode must spend per input, without grouping.
6. **Verification.**
   - Validation runs in two passes: first group by the spent scripts (this needs the UTXO context), then verify one signature per group, with groups in parallel.
   - The signature cache key must bind the full M, the signature bytes, the verification public key and the algorithm/suite (for a hybrid, each component). M alone is not enough, because it does not cover the witness.
   - *(critique)* The current PQ path does not use the signature cache at all (`crypto/txscript/src/lib.rs:772-792`), so each PQ signature is verified twice, once in the mempool and once in the block. Fix this together with groups.

## 5. Cryptographic analysis

- **Unforgeability.**
  - Spending any UTXO locked by script S in a transaction T′ requires a valid signature on M(T′).
  - Today's per-input signature already covers the whole transaction, so grouping gives no extra signing oracle.
  - Each UTXO's security therefore reduces to two things: the suite's unforgeability, and the collision and second-preimage resistance of D.
- **Signer semantics change, and a normative rule is required** *(critique)*.
  - Today a signature for input i authorizes only input i.
  - With groups, one signature for script S authorizes **every** input with script S in the transaction.
  - Attack: a coinjoin, payjoin or PSKT coordinator who knows a victim's reused address could add the victim's other UTXOs at that script and route them to its own outputs.
  - D covers every prevout, so the signer can see this. A wallet that counts only "the inputs I selected" would still sign.
  - **Rule for every signer, wallet and hardware device:**
    - Compute your contribution over all inputs whose script you control.
    - Refuse to sign if the transaction contains your inputs that you did not select.
    - Ship test vectors for PSKT and for hardware wallets.
- **Digest width.**
  - Reusing a signature from T on T′ needs D(T) = D(T′). The transaction builder controls both sides, so this is a collision target.
  - With 512 bits, the classical collision cost is 2^256.
  - FIPS 204 §5.4 asks a pre-hash to offer at least λ bits of collision strength with an approved function (λ = 128, 192 or 256 for ML-DSA-44, -65 or -87). Applying it here is by analogy: Qaspa uses pure ML-DSA over a message that contains a digest. [P; the exact wording still needs checking against the FIPS 204 text]
  - Comparison: Kaspa's `OpSphincs` checks a 32-byte sighash taken from the stack [P, rusty-kaspa `pq` branch], which caps the signed message at 2^128.
- **Multi-target.** UTXOs that share a script share a key. One signature over one message gives an attacker no new multi-target advantage.
- **Key exposure.**
  - Grouping makes it cheap to spend all UTXOs at an address. The wallet rule becomes: spend the whole address and send change to a fresh address.
  - This leaves fewer UTXOs behind an exposed key than today.
  - Exception: addresses that keep receiving after the first spend (miners, deposit addresses). Their safety rests on the suite alone, which is its design level.

## 6. Denial of service: per-UTXO-change floor

*(critique; agreed)*

**The problem.**
- With groups, a non-lead input is 52 bytes, so 208 transient mass, and has no signature operations.
- A full block could then remove about 9,600 UTXOs, roughly 96,000 per second.
- For comparison:
  - Kaspa's Schnorr input is about 118 bytes. In a Qaspa-size block that would allow about 4,200 removals. Kaspa itself has a block mass limit of 500,000, a quarter of Qaspa's 2,000,000 (`params.rs:604`), so its real worst case is roughly 450–1,300 changes per block (reviewer's estimate).
  - #90 today (ML-DSA-44) allows about 131.
- Every removal and every insertion is a T32 update: about 5·d hashes and 3·d database reads. By grinding, d can be pushed to about 48–56 (see [state commitment comparison](STATE_COMMITMENT_AND_HASH_WIDTH_COMPARISON_2026-12-18.md) §5).
- Outputs already allow about 10,000 insertions per block once the 2-output limit is lifted. KIP-9 storage mass prices small outputs, but large outputs are almost free.

**The rule.**
- Aggregate form: a transaction's mass-counted size is `max(actual size, F × (inputs + outputs))`, for both compute and transient mass. This gives the same per-block bound as a per-element floor (at most 500 KB / F changes per block), but leaves normal payments unaffected.
- Choose F so that a worst-case block, at the maximum grindable depth, finishes its state update within the measured per-block budget on reference hardware.
- **Calibration on 19 Dec 2026** ([state commitment](STATE_COMMITMENT_AND_HASH_WIDTH_COMPARISON_2026-12-18.md) §9.3, cold 10^8 measurements): provisional **F ≈ 1,000**, at most 500 changes per block. The final value is 1,000–2,000 after the gates in §9.11 there. Set it once at genesis, whichever commitment launches. The earlier starting point F ≈ 118 is superseded.

**What the floor costs consolidation.** Per standard transaction with 2 outputs, with the aggregate form and F ≈ 1,000:
- an ML-DSA-87 group can take about 22 extra inputs;
- a hybrid vault group can also take about 22, because its large witness already covers the floor;
- a normal payment is unaffected.

The earlier figures for a per-element floor of F = 118 were:
- an ML-DSA-87 group can take about 148 extra inputs (337 without the floor);
- a hybrid vault group can take about 10 extra inputs (23 without the floor).

Today the limits are 3 and 1.

## 7. Output limit

#90 limits PQ payments to 2 outputs (`constants.rs:48`). The inherited consensus maximum is 1,000 (`params.rs:594`).

**Who needs more outputs:**
- exchange batch withdrawals;
- payroll;
- pool payouts later;
- payment plus change plus a service fee.

**KIP-9 cost examples** (C = 10^12):
- 1 × 1,000 coins → 50 × 20 costs 24,990, accepted;
- 1 × 10 coins → 20 × 0.5 costs 399,000, rejected.

**Recommendation:**
- the consensus maximum stays bounded by mass and by the floor;
- relay policy allows tens to low hundreds of outputs;
- dust is defined by the cost to spend.

## 8. Coinbase merging (optional)

- Merge coinbase outputs that share a script within one block's mergeset.
- This reduces reward UTXOs only for miners with several blocks in the same mergeset. The effect is roughly share × mergeset size, so it mostly helps large miners.
- Size: 200–400 lines. It does not replace groups.

## 9. Compatibility and open issues

- **PSKT and multi-party.**
  - All inputs of a group must be present before signing, as ALL mode already requires.
  - The signer rule in §5 is mandatory.
- **Hardware wallets.**
  - The device streams every input and output to compute D and show amounts and fees.
  - SLH-DSA signing time and RAM on secure elements are not measured. They may be tens of seconds or more. [NF; measure]
- **Future covenants and other sighash modes.** Defined against the reserved sighash byte. Grouping applies only to ALL.
- **RBF and CPFP.** No interaction identified. This is an assumption (confidence 5).

## 10. Estimated size of work

Reviewer's estimates; confidence 4–5.

| Item | Changed lines incl. tests |
|---|---:|
| Groups, v2 domain, once-per-tx digest, two-pass validation, signature cache (consensus, signer, wallet core) | 900–1,700 |
| Per-change floor, output limit, per-suite dust, per-suite witness cap | 300–800 |
| Coinbase merging (optional) | 200–400 |

## 11. Measurements before freezing

1. Worst-case block, before and after groups: the maximum number of UTXO changes the mass allows, at depth ≈ 56, measured on T32.
2. Calibrate the floor F from (1) on reference hardware.
3. Verification time and memory for each witness size up to the raised cap.
4. ML-DSA-87 and SLH-DSA-SHA2-192s signing time and RAM on 2–3 target hardware wallets.
5. Wallet consolidation flow for 10^3–10^4 reward UTXOs.
6. Full-block bandwidth, pruning window and IBD time.
