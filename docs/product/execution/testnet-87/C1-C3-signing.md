# C1-C3: closed payment contract, key owner and strict validation

[Execution index](README.md) · [Payment companion](../TESTNET_87_PAYMENT.md) · [Integration plan](../TESTNET_87_QUHASH.md)

**Planning instructions, not implementation or qualification.** Source inspected at
`622d3c1548cd2621ffe3a916c630d7afc36c1943`; the payment companion's earlier
baseline is `4f119ef7656389c36c768b7f0d12c69f07b0d431`. Recheck the implementation
base before editing. C owns these steps; the identity owner is the single writer
for profile/genesis constants and coordinates changes to Params and daemon wiring.
Keep both existing 44/MuHash profiles and their fixtures byte-for-byte compatible.
These cards refine existing C1-C3; they allocate no protocol identifiers or gates.

## Contract decisions required before freezing code or vectors

Record the selected values in the candidate amendment to
`docs/protocol/PQ_PAYMENT_V1.md`, under existing D02-D06 and P0 obligations.
The following is one concrete engineering proposal, pending that amendment:

- Retain full-message pure ML-DSA, nonempty `Qaspa/PQPayment/v1` context,
  message domain `Qaspa/PQPayment/Message/v1\0`, signing version 1 and ALL=1.
  Retain compact script version 1, 32-byte commitment and address version 3.
  Bind a distinct, approved suite byte to 87 in message and commitment input.
  Suite 1 continues to mean 44. **The 87 byte is not assigned here.**
- Retain `QaspaPaymentKeyV1` keyed BLAKE2b-256 commitment domain and hash
  `suite_byte || encoded_public_key`; confirm this reuse in the amendment.
  Keep seed material `ml-dsa-seed`, 32 bytes, with explicit suite and material
  version. Confirm whether material version 1 is retained for the new suite.
- Bind the new suite to one new trusted profile. The identity owner supplies
  its approved Chain ID, genesis, network identifier and prefix. Old profile
  identities, outputs, message bytes and material records retain their meaning.
- Select candidate admission revision separately from signing, address, block,
  database and wire versions. Decide the consensus shape ceiling separately
  from C4's measured relay envelope; retaining six inputs does not promise
  six-input standard relay for 87. Retain one signature operation per input.
- Keep public generation/signing native Linux x86_64 only. Reconstruction and
  deterministic verification retain their existing separate target behavior.
  No platform expansion, prehash, deterministic fallback or suite conversion.

If any proposed framing/domain changes, revise the affected tasks and trace
before producing candidate fixtures. Do not fill missing decisions using
`MlDsaLevel::Level5 as u8`, witness length, RPC responses or wallet defaults.

## C1: one closed contract and one production propagation path

**Input:** reviewed amendment and compiled-profile contract. **Output:** explicit
suite selection reaches signing, consensus and mining without a backend import
in consensus core. C2 can start after the contract declarations; C3 consumes both.

1. Add public `crypto/addresses/src/payment_contract.rs`, exported by that
   crate's `lib.rs`. Use this existing no-std destination-contract crate for
   the small metadata-only `PaymentSuite { Mldsa44, Mldsa87 }` enum. Use no
   `repr(u8)`, generic registry, default variant, runtime parameters or public
   numeric constructor. Its exhaustive methods own `suite_byte`,
   `public_key_len`, `signature_len`, `witness_len`, `signing_version`,
   `signing_mode`, `signing_context`, `script_version`, `commitment_len` and
   material-version metadata. Domain constants remain authoritative at their
   existing encoder/hash boundary unless the amendment changes them. Derive
   witness length as `signature_len + public_key_len + 7`; preserve independently
   written expected values 3,739 and 7,226 in tests. No backend types belong here.
2. Existing dependencies already give core access to `kaspa-addresses`; add
   `kaspa-addresses = { workspace = true, default-features = false }` to
   `crypto/mldsa/Cargo.toml`. This adds metadata access without address WASM
   defaults. Confirm Cargo feature resolution; do not add core as a dependency
   of mldsa or introduce a new package. Dependency direction is:
   `addresses <- core`, `addresses <- mldsa`, `core + mldsa <- txscript`.
3. Add `consensus/core/src/pq_payment.rs` with `PqPaymentContext` containing
   private `chain_id: [u8; 32]` and `suite: PaymentSuite`, read-only getters,
   and `from_profile(PqProfile)`. In `config/params.rs`, add exhaustive
   `PqProfile::payment_suite()`: Devnet1 and Testnet2 map to Mldsa44; only the
   newly approved profile maps to Mldsa87. Derive context from this mapping,
   never from a public `(chain, suite)` constructor or independent Params field.
4. Add `Params::pq_payment_context() -> Result<Option<PqPaymentContext>, ...>`.
   Non-PQ Params return None. PQ Params resolve a known chain and require the
   matching compiled network/genesis; unknown, zero or contradictory tuples
   return a configuration error. The error must reach startup before DB open.
   Services may derive the same context from already validated Params; they
   must not replace an error with None or 44. Coordinate actual error plumbing
   with the identity owner's `kaspad/src/{daemon,profile}.rs` edits.
5. Replace the authoritative chain-only field in `TransactionValidator` and
   `TxScriptEngine` with `Option<PqPaymentContext>`; add
   `with_pq_payment_context`. In `consensus/services.rs`, pass the selected
   context to the validator. Keep the coinbase manager's existing chain-only
   gate: `processes/coinbase.rs::check_pq_destination` only enforces compact
   payout eligibility. Supply the same context's chain to that gate.
6. In `tx_validation_in_utxo_context.rs`, carry that exact context through
   `check_scripts_*` dispatch, sequential iteration and Rayon iteration, then
   into every VM. The threshold is currently one input; exercise both routes.
   Keep inherited public non-PQ helpers explicitly None. Keep classical cache
   plumbing for classical paths; introduce no PQ signature-verdict cache.
7. Preserve chain-only compatibility helpers as explicitly documented **44**
   adapters, including synthetic-chain tests. A core `legacy_44(chain)` adapter
   constructs only the 44 context and preserves the message encoder's zero-chain
   rejection. `with_pq_chain_id(Some(chain))` delegates through that adapter;
   None remains non-PQ. Production composition must use validated profile
   context. Do not reinterpret an old helper call as 87 because the chain is new.
8. In `mining/src/mempool/config.rs`, replace the writable `pq_only` field
   with `pq_payment_suite: Option<PaymentSuite>` and derive `pq_only()` from
   its presence. Migrate internal field reads and tests. Add
   `MiningManager::new_with_payment_context_and_stealth_policy`, receiving
   `Option<PqPaymentContext>` and retaining only its suite in policy Config.
   Daemon calls it with the validated context. Existing public bool constructors
   remain compatibility adapters: true selects Mldsa44, false selects None.
   Retain strict PQ overrides disabling stealth/nonstandard acceptance. C4
   consumes `pq_payment_suite`; never maintain two independently writable flags.
9. Retain old global 44 constants as explicit compatibility aliases where
   required. Candidate call sites read selected metadata. Audit via `rg` for
   `PAYMENT_SUITE`, `PAYMENT_CONTEXT`, `PQ_SIGNATURE_SCRIPT_SIZE`,
   `PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE`, `pq_chain_id` and `pq_only`; classify
   each hit as legacy wrapper, selected path or unrelated identity use.

**C1 seam checks:** extend core profile tests with both old mappings, new exact
mapping and unknown/zero/contradictory tuple refusal. Check both old profile
inverse mappings remain unchanged. Add a composition test proving the selected
suite reaches both VM paths and mining Config. Run core/txscript/mining focused
tests after callers compile; check `kaspa-addresses --no-default-features`
still builds. An unavailable 87 profile must be a startup error, never None.

## C2: suite-owned seed reconstruction, hedged signing and verification

**Input:** C1 metadata and approved material/context semantics. **Output:** one
owned key chooses the algorithm for its complete lifetime, with explicit 44 wrappers.

1. In `crypto/mldsa/src/payment.rs`, retain public `PaymentKey` and its public
   key field; replace the concrete signing field with a private enum
   `PaymentSigningKey { Mldsa44(SigningKey<MlDsa44>), Mldsa87(SigningKey<MlDsa87>) }`.
   Derive `PaymentKey::suite()` from this variant; store no mutable duplicate.
   Add no Clone, plaintext Serde codec or secret-bearing Debug implementation.
2. Add `generate_for_suite(suite)` and `from_seed_for_suite(suite, seed)`.
   Keep existing `generate()` and `from_seed(seed)` delegating to Mldsa44.
   Accept exactly 32 seed bytes before creating a `Zeroizing<Seed>` copy.
   Match the suite to `SigningKey::<MlDsa44/87>::from_seed`, encode its
   verifying key and construct `PublicKey` with Level2/Level5 respectively.
   An existing 44 seed record is never implicitly restored as an 87 key.
3. Keep `public_key()` and explicit borrowed `seed()` APIs. Match the private
   variant for seed access and signing. `sign(message)` needs no suite argument:
   it uses the owned variant and the metadata's fixed nonempty context. Use
   existing `expanded_key().sign_randomized(full_message, context, rng)` pattern
   and return `Signature::from_bytes` at the matching library level. Confirm
   these operations against the locked `ml-dsa =0.1.3` source when implementing;
   no dependency upgrade is implied by enabling its existing MlDsa87 type.
4. Retain `require_signing_platform` on public generation/signing. Use existing
   fallible `OsRandom` and `TryCryptoRng`; maintain zeroizing temporary seeds.
   Map generation RNG errors to `KeyGenerationFailed`, randomized-signing errors
   to `SigningFailed`, and unsupported public targets to
   `UnsupportedPaymentPlatform`. A partial-write error returns no key/signature;
   never retry using deterministic randomness, another suite or another context.
5. Add `verify_payment_for_suite(suite, message, signature, public_key) -> bool`.
   Check expected key/signature lengths first, then match to the corresponding
   `EncodedVerifyingKey`, signature decoder and
   `verify_with_context(full_message, fixed_context, signature)` path.
   Decode failure returns false. Retain `verify_payment(...)` as 44 only.
   Verification needs no RNG, platform signing permission, network or clock.
6. Add `payment_commitment_for_suite(suite, public_key) -> Result<[u8; 32]>`.
   Check exact selected key length before hashing the approved suite byte and
   key with `QaspaPaymentKeyHash`. Preserve `payment_commitment(...)` as 44.
   Reexport the new functions through `crypto/mldsa/src/lib.rs`. The generic
   `sign`/`verify`/master-delegation APIs retain their separate contracts.

**C2 seam checks:** for each suite, reconstruct the disposable seed twice and
compare public key, commitment and borrowed seed; reject 0/31/33-byte seeds and
legacy expanded-key lengths. Assert both backend secret-owner types implement
`ZeroizeOnDrop`. Extend the existing partially-writing failing RNG test for
generation and signing in both variants, preserving the original key afterward.
On Linux x86_64, two fresh public signatures must differ and both verify; wrong
message, key, context, suite and malformed lengths fail. On unsupported targets,
public generation/signing reject while reconstruction/verification stay usable.
C5 supplies independently produced valid/invalid 87 vectors; a local sign/verify
round trip alone does not establish interoperability. Run the mldsa library and
corpus targets at this seam, with their executed test counts retained.

## C3: canonical message/witness, direct VM and consensus invariants

**Input:** C1 context and C2 real verifier. **Output:** strict validation and
ordinary output creation use one contract, independent of generic script limits.

1. In `consensus/core/src/hashing/pq_payment.rs`, add
   `pq_payment_signing_message_with_context(transaction, input_index, context)`;
   reexport through `hashing/sighash.rs`. Preserve the old function as an explicit
   44-chain adapter. Replace only selected suite/version/mode metadata, keeping
   the complete current field order, widths, endianness and error precedence
   where compatible. Reject zero chain, unsupported version/subnetwork/gas,
   shape, selector, missing authoritative entries, noncompact scripts and
   sigop!=1 before using potentially panicking populated accessors.
2. In `crypto/txscript/src/standard.rs`, add
   `pq_signature_script_for_suite(suite, signature, public_key)` and
   `parse_pq_signature_script_for_suite(suite, witness)`; old names remain 44
   wrappers. Derive the two PUSHDATA2 headers and slice offsets from selected
   lengths. First require the exact total bounded length, then check canonical
   headers and mode, then borrow slices; never allocate using an incoming push
   length. Preserve `pay_to_pq_commitment`/`extract_pq_commitment` under the
   proposed unchanged compact representation. No witness-autodetected suite.
3. In `TxScriptEngine::execute`, retain context dispatch **before** inherited
   stealth and unknown-version success paths. Pass the context to
   `execute_pq_spend`: extract compact commitment; require one sigop; parse the
   selected witness; calculate selected commitment and compare; encode the
   complete populated message; consume one runtime sigop; verify selected suite.
   Keep parser/commitment/message failures mapped to existing script errors and
   verifier false mapped to EvalFalse. Do not route through
   `check_mldsa_signature` or the classical sighash. Keep the generic 2,500-byte
   element cap, opcodes and 10,000-byte script bound unchanged.
4. In isolation validation, replace strictness detection with context presence.
   Preserve ordinary input/output shape/native/gas/sigop rules and compact-only
   output checks for **all outputs, including coinbase**. Reject malformed
   compact lengths, unknown versions, classical keys, legacy direct-ML-DSA,
   script-hash and stealth. Do not impose the ordinary two-output ceiling on
   reward transactions; keep their existing coinbase-specific count rules.
5. In populated validation, keep compact prevout eligibility before flag dispatch
   and retain maturity, amounts, output sums, mass commitment and sequence-lock
   checks. For strict script helpers, preflight availability of every required
   UTXO before sequential/parallel populated iteration, so a missing entry cannot
   panic or silently shorten verification. The caller still owns authoritative
   UTXO currentness; a self-consistent supplied entry is not proof of acceptance.
6. Preserve flag semantics: Full verifies scripts and mass; SkipMassCheck skips
   only its documented mass commitment check; authorized SkipScriptChecks skips
   only scripts and still checks eligibility/maturity/amounts/mass/sequence.
   Do not turn the latter into a public caller-controlled signature bypass.
7. Extend existing core, txscript and validator PQ test modules. A valid real
   87 one-input spend exercises the sequential path; two/three inputs exercise
   parallel verification. Mutate each bound field and each other input's prevout
   independently; move a signature to another input. Verify wrong chain/context,
   44-on-87, 87-on-both-old-profiles and mixed witness elements reject. Verify
   invalid output creation, immature reward, missing UTXO and stale mass under
   the applicable flags; compare sequential/parallel acceptance and error class.

**C3 seam checks:** exact message/witness vectors, real VM positives and strict
validator negatives pass on the same source. Existing 44 fixtures stay unchanged.
Re-signing may preserve txID and change full hash; witness/mass/cached ID stay out
of the message as before. Pin this with `hashing/tx.rs` behavior: finalization
refreshes a cached ID but does not verify signatures. C4 owns admission and fee
qualification; C6 owns peer relay, accepted-block lookup and persisted spend.

## Byte trace for implementation review

This is an **encoding example**, not a funded spend or a frozen 87 corpus case.
Use one input/output, index 0, version 0, outpoint `(01 repeated 32, 0)`,
sequence 7, sigop 1, prevout amount 3,000,000, prevout bytes `61` repeated 32,
output amount 1,000,000 with bytes `82` repeated 32, lock time 5, native
subnetwork, gas 0 and payload `00 ff 80 01`. Both scripts have version 1.
The fake commitments deliberately test encoding independently of key generation.
Ranges are zero-based and half-open; concatenating rows produces 257 bytes.

| Range | Exact bytes / repetition | Meaning |
|---|---|---|
| 0..27 | ASCII `Qaspa/PQPayment/Message/v1` followed by `00` | Domain |
| 27..59 | `51` × 32 | Nonzero illustrative chain |
| 59..62 | `01 01 01` for existing 44; `S87 01 01` conditionally for 87 | Suite, format, ALL |
| 62..66 | `00 00 00 00` | Input selector |
| 66..68 | `00 00` | Transaction version |
| 68..72 | `01 00 00 00` | Input count |
| 72..104 | `01` × 32 | Previous transaction ID raw bytes |
| 104..108 | `00 00 00 00` | Previous output index |
| 108..116 | `07 00 00 00 00 00 00 00` | Sequence |
| 116..117 | `01` | Sigops |
| 117..125 | `c0 c6 2d 00 00 00 00 00` | Prevout amount |
| 125..131 | `01 00 20 00 00 00` | Prevout script version and length |
| 131..163 | `61` × 32 | Prevout commitment |
| 163..167 | `01 00 00 00` | Output count |
| 167..175 | `40 42 0f 00 00 00 00 00` | Output value |
| 175..181 | `01 00 20 00 00 00` | Output script version and length |
| 181..213 | `82` × 32 | Output commitment |
| 213..221 | `05 00 00 00 00 00 00 00` | Lock time |
| 221..241 | `00` × 20 | Native subnetwork |
| 241..249 | `00` × 8 | Gas |
| 249..253 | `04 00 00 00` | Payload length |
| 253..257 | `00 ff 80 01` | Payload |

`S87` is the one unresolved approved suite byte, not a literal wire value.
There is intentionally no fully frozen 87 message before that allocation.
For a real positive, replace fake chain/commitments with approved profile and
`C87(pk)` values, then freeze all bytes with the independent C5 reference.

The exact 87 **framing-only** witness example is
`4d 14 12 || (00 × 4627) || 01 || 4d 20 0a || (00 × 2592)`.
It is 7,226 bytes: header 0..3, signature 3..4630, ALL at 4630, second header
4631..4634 and key 4634..7226. The strict parser accepts this framing; it is
not a valid signature/key authorization. C5 must replace both zero arrays with
one frozen real matching pair, assert verification, then mutate byte 4630,
each header, cap/cap+1, truncation and trailing bytes. The preserved 44 framing
remains `4d 75 09 || sig[2420] || 01 || 4d 20 05 || pk[1312]`.

## Join receipt and stopping point

Hand C4-C6 the context resolver, enum metadata, named suite-aware APIs, exact
public positive/negative fixtures and executed-test receipt. In the receipt list
source/lockfile hashes, selected profile and contract values, target/toolchain,
fixture hashes, commands, nonzero test counts, failures and exclusions. C4 uses
`suite.witness_len()` for admission/dust; C5 freezes independent bytes and
calibrates the actual uncached VM; C6 consumes the same bytes through real nodes.
Wallet consumers must validate material suite/version and reconstructed
authorization before signing or encrypted export; this card does not implement
their durable storage or retry policy.

Proposed focused commands are the existing payment companion's mldsa library
and corpus targets, core `pq_`, txscript `pq_payment_tests::`, consensus `pq_`
and mining `pq_` targets. Extend those tests explicitly for 87 before running;
zero matching tests and ignored signing tests are not evidence. No test was
executed by this planning card. Hold candidate activation on missing contract
decisions, failed RNG behavior, legacy byte changes, divergent script paths or
unsupported signing platforms. Preserve existing pilot operation and evidence.
