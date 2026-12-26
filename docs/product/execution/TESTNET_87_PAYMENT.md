# ML-DSA-87 per-input payment engineering companion

**Detailed steps** · [Execution order](testnet-87/README.md) · [C1–C3 signing, message trace and VM](testnet-87/C1-C3-signing.md) · [C4–C6 admission, fee example and tests](testnet-87/C4-C6-admission.md) · [Profile binding](testnet-87/I-identity.md)

[Public Testnet integration plan](TESTNET_87_QUHASH.md) · [QuHash transfer guide](TESTNET_QUHASH_PORT.md)

**Planning baseline:** `4f119ef7656389c36c768b7f0d12c69f07b0d431`.
**State:** source-derived implementation plan only. No production code, protocol
allocation, benchmark, implementation qualification or launch authorization is
established here.

The current owner request plans the first public Testnet with ML-DSA-87 per input
and QuHash from a fresh genesis. This supersedes the older first-Testnet choice
of 44/MuHash for this requested candidate; it does not reinterpret any existing
pilot. Preserve the bytes and behavior of `pq-devnet-1` and `pq-testnet-2`, their
44/MuHash databases, backups, pending transactions and retained evidence.

This companion covers the payment primitive, message, witness, strict consensus,
resource policy and payment qualification. The parent plan owns new network
identity/genesis, QuHash and launch integration. The wallet/services companion
owns durable wallet keys, recovery, user-facing signing and service consumers.
All use the existing D02-D06/D18, P0-03-P0-10/P0-13-P0-15, P1-01-P1-03 and
P2-04 obligations. The engineering slices below are subdivisions for estimating
and review, not new normative work packages or acceptance gates.

## 1. What the selected source already provides

| Source and actual symbol | Reuse | Required adaptation |
|---|---|---|
| `crypto/mldsa/src/params.rs`: `MlDsaLevel::Level5`, `public_key_len`, `signature_len` | Existing 87 public-key/signature length metadata; generic key/sign/verify APIs already dispatch across 44/65/87 | Do not confuse `Level5 = 5` with a payment-suite identifier. No global default change |
| `crypto/mldsa/src/payment.rs`: `PaymentKey`, `verify_payment`, `payment_commitment`, `OsRandom`, `require_signing_platform` | Seed-backed non-Clone key owner, zeroization feature, fallible OS randomness, hedged signing, explicit nonempty context, deterministic verifier | All payment operations currently hardcode `MlDsa44`, `Level2`, suite 1 and 1,312-byte keys. Add an explicit 87 payment path selected by trusted profile |
| `crypto/mldsa/src/lib.rs`: payment reexports | Existing public API boundary | Retain 44 entry-point semantics; expose the new closed suite-aware boundary without ambiguous default behavior |
| Workspace `Cargo.toml`: `ml-dsa = "=0.1.3"` with `alloc`, `rand_core`, `zeroize` | Pinned existing backend already contains `MlDsa87` | Verify its exact supported API and target behavior when implementing; changing the payment parameter does not itself require another backend or dependency upgrade |
| `consensus/core/src/config/params.rs`: `Params::pq_chain_id`, `PqProfile`, fixed profile constructors | Closed compiled profile mapping | Today chain identity identifies strict PQ, but no separate payment-suite property is propagated. Bind the new profile to 87 while existing profiles remain 44 |
| `consensus/core/src/hashing/pq_payment.rs`: `pq_payment_signing_message`, `PqSigningError` | Direct full-message encoding of all supported immutable transaction fields and populated prevouts, per-input selector, chain binding, no sighash cache | Replace hardcoded `[1,1,1]` interpretation with the selected fixed contract; preserve historical 44 encodings exactly |
| `crypto/txscript/src/standard.rs`: `pq_signature_script`, `parse_pq_signature_script`, `pay_to_pq_commitment`, `extract_pq_commitment` | Compact output constructor and exact canonical two-push approach | Witness parser/builder lengths and offsets are hardcoded for 44. Select the parser from the profile contract, never infer suite from a supplied key length |
| `crypto/txscript/src/lib.rs`: `TxScriptEngine::with_pq_chain_id`, `execute`, `execute_pq_spend` | Strict dispatch before inherited forward-version success; direct payment verifier and one sigop/input | Carry the selected payment contract alongside chain identity and invoke its commitment/message/verifier consistently |
| `consensus/src/processes/transaction_validator/`: isolation and populated validation | Existing strict output/input eligibility, amount/maturity/sequence checks, committed storage mass and sequential/parallel verification | Propagate the selected contract through both script paths; preserve eligibility before `SkipScriptChecks` |
| `consensus/src/consensus/services.rs`, `kaspad/src/daemon.rs`, `mining/src/manager.rs`, `mining/src/mempool/config.rs` | Existing composition and policy wiring | Validator/VM currently receive only `Option<chain_id>` and mining receives `pq_only: bool`. Extend this wiring with the closed payment contract; do not create independent suite selection knobs |
| `consensus/core/src/mass/mod.rs`: `MassCalculator`, `transaction_estimated_serialized_size`, `utxo_plurality` | Deterministic meter and separate compute/transient/storage dimensions already handle arbitrary witness length | Preserve formulas unless measured qualification establishes a concrete change; 87 is a new measured workload, not a reason to globally relax them |
| `mining/src/mempool/check_transaction_standard.rs` | Strict class policy, independent 100,000 dimension limits, PQ dust estimate | Choose witness cap and spend estimate from the profile. Current `PQ_SIGNATURE_SCRIPT_SIZE` is globally 3,739 |
| `testing/fixtures/pq_payment_v1.*`, `crypto/mldsa/tests/pq_payment_corpus.rs`, `testing/fixtures/pq_payment.rs` | Existing reference/schema/consumer pattern and frozen 44 signatures | Add a separate 87 corpus/section with explicit provenance and profile; retain the 44 corpus unchanged |
| `crypto/txscript/examples/pq_payment_calibration.rs`, `testing/integration/src/pq_payment_tests.rs`, `.github/workflows/pq-core.yml` | Existing uncached VM calibration, actual relay/payment/reopen harness and check organization | Extend for the new profile and its actual supported shape; do not relabel old 44/MuHash runs as 87/QuHash evidence |

The generic `generate_keypair`/`sign`/`verify` APIs and legacy
`check_mldsa_signature` path are not the ordinary-payment contract. In particular,
the legacy script verifier hashes through the inherited classical sighash and
uses its own context semantics. Reusing its 87 primitive dispatch as a payment
fallback would silently change the signed-message contract. Reuse the backend,
not that payment behavior.

## 2. Freeze the smallest closed contract before dependent code

Keep one authoritative payment contract consumed by the compiled profile,
crypto adapter, signing-message encoder, VM and policy. Use a small explicit
44/87 dispatch with exhaustive handling; a registry, activation framework,
plugin interface and arbitrary algorithm parameters are unnecessary. Locate
profile-independent metadata where core/crypto can consume it without making
consensus core import the concrete signing implementation. The composition
boundary selects the backend implementation.

The canonical amendment belongs in `docs/protocol/PQ_PAYMENT_V1.md` and its
corpus, not this companion. Resolve these exact fields under the existing
decision register before freezing vectors:

1. New-profile payment-suite encoding and any output/address/signing/admission
   version interpretation. No number, HRP, network suffix, Chain ID or opcode is
   allocated here. Existing suite 1 must continue to mean ML-DSA-44; it cannot
   acquire a new meaning merely because a new node uses 87.
2. Explicit profile-to-suite binding, including expected key/signature lengths,
   material interpretation and maximum witness size. Unknown profile/suite
   combinations fail closed. A peer response, a key length and a wallet default
   cannot establish this trusted binding.
3. Commitment construction, domain and encoded suite input. Reuse the current
   compact 32-byte representation only as the selected contract permits; do not
   silently retain `payment_commitment`'s current byte 1 for a different suite.
   The same seed under 44 and 87 is not the same public authorization.
4. Full-message external pure ML-DSA signing, fixed nonempty context, hedged
   randomness and ALL mode. Preserve the established framing/domain where the
   approved amendment permits it. No prehash conversion or deterministic
   fallback is introduced to reduce CPU or stabilize test signatures.
5. Public signing targets. `require_signing_platform` currently permits only
   native Linux x86_64. Verification availability is a separate question;
   enabling 87 does not qualify macOS, mobile or browser signing.
6. Supported ordinary shapes and measured resource coefficients. The existing
   six-input shape cannot be advertised as standard 87 relay under unchanged
   transient limits. Distinguish the consensus shape ceiling from the smaller
   ordinary relay envelope, or explicitly select and qualify their alignment.

One narrow suite-aware API in the existing payment module is sufficient. Keep
`PaymentKey::from_seed`, 44 commitment and 44 verification compatibility wrappers
where callers require them; do not make them implicitly choose 87. A new owned
key variant must retain no plaintext Serde export, no implicit Clone, zeroizing
secret ownership and an explicit seed borrow for authenticated wallet export.
Generate/reconstruct/sign/verify must all agree on the selected suite. Preserve
RNG failures as errors; signing must not fall back to 44 or to another context.

The implementation review checks correct use of the pinned standardized
primitive, canonical inputs, target/RNG behavior and end-to-end agreement.
Parameter labels alone do not establish entropy, deployment or whole-L1
assurance. This plan makes no new cryptanalytic or hardness assessment.

## 3. Message and transaction identity invariants

The current encoder binds domain, nonzero 32-byte Chain ID, suite/signing/mode
bytes, input index, version, every outpoint/sequence/sigop, every authoritative
prevout amount and script, every output amount and script, lock time, native
subnetwork, gas, and payload length plus bytes. Preserve that completeness for
87, with missing populated entries rejected before potentially panicking
accessors. The caller must supply actual consensus prevouts, not merely
self-consistent untrusted records.

For the existing fixed-width framing and 32-byte compact outputs, the message
length is `116 + 91*n + 46*m + p` bytes, where `p` is payload length. Changing a
one-byte suite value changes the bytes but not that length. Different framing
requires new independent expected lengths; this is a conditional reuse estimate,
not a preallocation of a signing version.

Keep witness bytes, storage-mass commitment and cached transaction ID out of
the authorization preimage as the present contract specifies. Recompute after
any supported transaction/prevout mutation. `consensus/core/src/hashing/tx.rs`
excludes ordinary signature scripts, sigop counts and mass commitment from
`tx::id`, but full hash includes witness/sigops and a nonzero mass commitment.
`Transaction::finalize` refreshes the cached ID; it is not a signature check.
Two fresh hedged signatures may therefore preserve txID and change full hash.
Pin these relationships for 87; matching txID is not evidence that one witness
has been verified. Wallet retry storage must retain exact originally submitted
bytes, as covered by the wallet companion.

## 4. Exact source-derived sizes and resource consequences

The following arithmetic assumes the same two minimal `OpPushData2` pushes, one
ALL byte, fixed 32-byte compact outputs, empty native payload and existing mass
coefficients. It is a candidate estimate to turn into vectors after the exact
contract is selected. It is not actual transport size or measured verification
cost.

| Item | Existing 44 | 87 with this framing |
|---|---:|---:|
| Encoded public key | 1,312 | 2,592 |
| Primitive signature | 2,420 | 4,627 |
| First pushed element: signature + ALL | 2,421 | 4,628 |
| First push header | `PUSHDATA2 75 09` | `PUSHDATA2 14 12` |
| Second push header | `PUSHDATA2 20 05` | `PUSHDATA2 20 0a` |
| Witness = signature + key + ALL + two 3-byte headers | 3,739 | 7,226 |
| Additional witness bytes per spent input | - | 3,487 |

For that 87 witness, zero-based signature slice is `[3..4630]`, ALL byte is
at `4630`, second header is `[4631..4634]`, and key is `[4634..7226]`.
Production should derive/check offsets from the single contract definition,
with independent golden test bytes to detect a shared wrong calculation.
Reject truncation, trailing bytes, alternative push opcodes, swapped elements,
wrong ALL mode and mixed 44/87 elements before expensive verification.

`transaction_estimated_serialized_size` charges 94 fixed units, 52 plus witness
per input, and 18 plus script bytes per output. It deliberately omits some
actual hash/transport fields and includes a payload-hash allowance, so it must
not be presented as a gRPC/P2P/Borsh byte count.

```text
S44(n,m,p) = 94 + 3791*n + 50*m + p
S87(n,m,p) = 94 + 7278*n + 50*m + p
compute   = S + 68*m + 800*n
transient = 4*S
```

Here `68*m` comes from `(2 + 32)` output bytes times mass coefficient 2.
`800*n` follows the current coefficient and one sigop/input; it does not assert
that 800 is a calibrated 87 verification cost. The current profile inherits
`mass_per_tx_byte=1`, `mass_per_script_pub_key_byte=2`, `mass_per_sig_op=800`
and `max_block_mass=2,000,000` from `DEVNET_PARAMS`. The public candidate must
freeze measured values, including any change to that inherited sigop cost.

| 87 shape, empty payload | S | Compute | Transient | 100,000 transient policy |
|---|---:|---:|---:|---|
| 1 input / 1 output | 7,422 | 8,290 | 29,688 | Fits this dimension |
| 1 input / 2 outputs | 7,472 | 8,408 | 29,888 | Fits this dimension |
| 2 inputs / 2 outputs | 14,750 | 16,486 | 59,000 | Fits this dimension |
| 3 inputs / 2 outputs | 22,028 | 24,564 | 88,112 | Fits this dimension |
| 4 inputs / 2 outputs | 29,306 | 32,642 | 117,224 | Rejected |
| 6 inputs / 2 outputs | 43,862 | 48,798 | 175,448 | Rejected |

Consequences to expose before integration:

- With the unchanged 100,000 standard transient cap, ordinary 87 payment relay
  supports at most three inputs for these output shapes. Four inputs exceed it
  even with one output. A consensus shape ceiling of six is not a promise that
  six-input transactions relay. Preserve the old 44 six-input qualification.
- For two outputs, the transient-only payload headroom is 17,528 bytes with
  one input, 10,250 with two and 2,972 with three; test exactly the boundary and
  one byte above it. Other dimensions and configured policy still apply.
- Compact outputs still have `utxo_plurality = ceil((63+32)/100) = 1`.
  Storage mass depends on actual amounts and integer rounding and must still
  be calculated and committed from populated inputs. Signature length alone
  does not alter this plurality or remove a storage-mass failure.
- Current compact dust uses `50 + (36+8+witness+8)` estimated spend units.
  At minimum relay fee 1,000, its threshold becomes `3*7328 = 21,984` sompi
  versus 11,523 for 44. This is current dust arithmetic with a larger witness;
  do not copy 11,523 into 87 preflight or conflate dust with a fixed fee.
- Current minimum relay fee uses compute mass, integer floor scaling by
  relay fee/1,000, a zero-result floor, and `MAX_SOMPI` saturation. Selection
  feerate uses all relevant mass dimensions. With fee 1,000 and the current
  coefficients, a one-input/two-output minimum is 8,408 sompi, subject to
  currentness and all other admission conditions. Do not silently revise the
  existing compute-based relay rule while doing suite integration.
- `floor(2,000,000/29,888)=66` is only a transient-dimension bound for identical
  one-input/two-output payments before other block work. It is not measured
  capacity or TPS. QuHash memory/CPU and block processing require combined
  measurement in the parent plan.

The generic VM element cap is 2,500 bytes. An 87 signature push (4,628 including
mode) and public key (2,592) both exceed it. The existing strict `execute` path
dispatches directly to `execute_pq_spend` before generic stack execution, so the
right integration is the bounded strict parser. Do not enlarge generic stack
limits, enable legacy direct-ML-DSA scripts or add an opcode to make 87 pass.
The existing 10,000-byte signature-script consensus bound accommodates a single
7,226-byte witness, but verify all earlier admission/RPC/deserializer guards.

## 5. Implementation slices and join criteria

| Slice | Concrete work and boundary | Completion evidence |
|---|---|---|
| C1: closed contract propagation | Add minimal profile-derived payment metadata in core, propagate through `consensus/src/consensus/services.rs`, validator, both script iterators, VM and mining composition. Keep old `Option<chain_id>` callers explicitly 44 where required for compatibility; unknown new contexts must not default to 44 | Both old profiles resolve unchanged contract values; new trusted profile resolves only 87; contradictory and unsupported pairings reject |
| C2: ordinary 87 crypto adapter | Extend `crypto/mldsa/src/payment.rs` and exports for owned 87 seed reconstruction, randomized signing, deterministic context-aware verification and suite-bound commitment. Reuse the pinned backend, RNG adapter and secret lifecycle | Reconstructed public authorization matches vectors; correct full message verifies; RNG partial-write failure aborts; required secret owners retain wipe-on-drop traits |
| C3: canonical message/witness and strict consensus | Adapt message encoder, script builder/parser, VM and isolation/populated boundaries using C1's single contract. Preserve native payload, strict payment/change/reward class behavior, one sigop/input and unsupported-version rejection | Real 87 VM and consensus positives; wrong suite/context/chain/prevout/mode and unsupported monetary classes reject; sequential/parallel agree; skip paths retain eligibility/maturity/mass checks |
| C4: profile-aware resource admission | Select PQ witness cap and dust spend estimate from C1 in `mining/src/mempool/check_transaction_standard.rs`; verify prevalidation/orphan/unorphan/RBF order and signed mass. Preserve legacy limits. Calibrated coefficient changes, if any, are isolated to the new contract | Exact size/compute/transient/storage/dust/fee boundaries agree with independent reference and node; three-input fit/four-input rejection under the stated coefficients; wrong-suite and oversized witnesses fail in applicable early paths |
| C5: corpus and calibration | Add 87 public disposable vectors/reference validation and backend interoperability cases; extend existing corpus consumer and uncached VM calibration. Keep original 44 corpus and producer provenance immutable | Independent expected commitment/message/witness/txID/full-hash/resource bytes; each frozen signature verified, never reproduced byte-for-byte by hedged signing; valid, invalid and malformed costs recorded separately |
| C6: actual payment node qualification | Extend the existing integration harness for new-profile reward funding, one/two/three-input payments, change, payload, peer relay, accepted-block lookup and persisted reopen. Parent owns QuHash full-depth/IBD/archive scenarios; wallet lane owns durable wallet/recovery | New-profile node accepts the exact 87 transaction through normal admission and peer relay, creates spendable change, rejects 44 spends, survives reopen and spends again; retained 44 profiles still pass |

C1 has shared files with identity/profile work. Allocate one writer for `Params`,
daemon wiring and manifests; payment owns suite semantics and call-chain needs,
while the parent owns final profile constants/genesis and external bindings.
C2 can begin after exact suite/context/material semantics are defined. C3 uses
C1/C2. C4's arithmetic/reference and negative tests can be prepared in parallel,
but final values depend on C3 and calibration. C5 consumers precede C6. Do not
wait for final public deployment to finish functional payment code; do not
freeze public limits before the actual measurements and review are available.

## 6. Minimum useful vectors and validation

Keep one 87 corpus selected explicitly by profile, beside the preserved 44
fixtures. The filename/schema revision is an implementation artifact choice,
not another on-chain version assignment. Each case identifies source SHA,
backend/reference version, exact profile/contract, chain, context, suite,
public disposable seed, public key, commitment, script, full message per input,
witness, txID, full hash and resource expectations. Include these behaviors:

- 1/1, 1/2, 2/2 and 3/2 supported payment shapes; 4/1 and 4/2 policy refusal;
  existing 44 6/1 and 6/2 remain valid under their existing profiles. Verify
  consensus shape behavior separately from standardness behavior.
- Fresh distinct signatures for the same message both verify; seed restore
  preserves key/commitment. Wrong key, wrong chain and wrong context reject.
  Use an established independent 87 implementation and suitable published
  primitive vectors to check key generation and valid/invalid verification;
  do not count production-generated signatures as independent evidence.
- Change each bound transaction/prevout field in turn; change the other
  input's authorization/amount; move the signature to another input; verify
  payload length/content mutations reject. Missing entries fail without panic.
- 44 witnesses on the new profile, 87 witnesses on both old profiles,
  unsupported suite markers and mixed key/signature lengths reject. Test
  canonical push headers and all boundary indices without allocating from an
  attacker-provided oversized length.
- Classical direct-key, generic script-hash, stealth, legacy direct-ML-DSA,
  unknown script versions and malformed compact outputs cannot bypass the
  strict path. Apply creation checks to reward outputs as well as payment/change.
- `Full`, `SkipMassCheck` and authorized `SkipScriptChecks` entry paths retain
  their documented invariants; changed UTXO eligibility, maturity, sequence and
  mass cannot inherit an unrelated signature verdict. No new PQ signature
  cache is required for this increment.
- Exact witness cap/cap+1, dust threshold/threshold-1, minimum fee/fee-1,
  transient payload boundary/+1, compute boundary and amount-dependent storage
  mass. Test known and initially unknown prevouts, orphan admission/unorphaning,
  and transaction batch submission. An oversized witness must not evade policy
  merely because its prevout is initially absent.
- Full-hash witness commitment, finalization and txID behavior; preserve original
  signed-byte identity across normal transport and restart. Record actual P2P
  and RPC transport bytes separately from the deterministic meter.

Extend the existing qualification entry points, using native Linux x86_64 for
signing-dependent checks. These commands already name real baseline packages
and targets; after implementation they must explicitly exercise the new profile
and retain old-profile assertions. They are proposed validation, not results
executed by this planning task:

```sh
python3 -B testing/fixtures/pq_payment_v1.py
cargo test --locked -p kaspa-mldsa --lib
cargo test --locked -p kaspa-mldsa --test pq_payment_corpus
cargo test --locked -p kaspa-consensus-core --lib pq_
cargo test --locked -p kaspa-txscript --lib pq_payment_tests::
cargo test --locked -p kaspa-consensus --lib pq_
cargo test --locked -p kaspa-mining --lib pq_
cargo test --locked --release -p kaspa-txscript --test integration_mldsa -- --ignored --test-threads=1
cargo run --locked --release -p kaspa-txscript --example pq_payment_calibration -- 20
cargo test --locked -p kaspa-testing-integration --lib pq_payment_tests::
```

Add the 87 reference command to the existing reference step once its actual
artifact name is chosen. The calibration example currently reads only the old
corpus/devnet: extending and explicitly selecting the new profile is required
before its command supplies 87 evidence. Preserve its source/corpus hash,
toolchain, CPU/OS/build mode, actual attempted inputs and no-cache declaration;
add p50/p95/p99, RSS and valid/invalid/malformed workload information needed by
D18 rather than inferring 87 CPU cost from signature size.

The public maturity test and sustained workload are explicitly ignored in
the baseline and require separate invocation on retained release binaries.
`cargo test` success with zero matching tests or ignored new-profile tests is
not qualification. Reuse the workflow's nonzero-executed-test and exact-result
checks. The parent selects the final new-profile public tests; historical
`pq_testnet_payment_maturity_peer_reopen_and_spend` and
`pq_muhash_sustained_payment_resource_qualification` remain attributed to the
old MuHash profile unless explicitly extended with separately named evidence.

## 7. Incremental handwritten LOC estimate

Each cell is **additions / deletions**, low, base and high. Count changed code
and tests once, with deletions positive in the changed-LOC total. Documentation,
generated bindings, fixture JSON blobs, copied reference/vector data, lockfiles,
logs, binary artifacts and formatting churn are excluded. Handwritten reference
encoders, fixture producers, benchmark and integration harness logic count as
test/tooling. Production totals exclude wallet/services, QuHash, genesis/network
identity constants and release operations, which the other lanes own.

| Slice | Production low | Production base | Production high | Test/tooling low | Test/tooling base | Test/tooling high |
|---|---:|---:|---:|---:|---:|---:|
| C1 contract propagation | 120 / 40 | 220 / 70 | 360 / 110 | 100 / 10 | 180 / 20 | 280 / 40 |
| C2 payment crypto | 160 / 35 | 260 / 60 | 400 / 90 | 180 / 15 | 280 / 30 | 420 / 50 |
| C3 message/witness/consensus | 180 / 50 | 300 / 95 | 460 / 150 | 220 / 20 | 360 / 40 | 550 / 70 |
| C4 resource policy | 80 / 20 | 140 / 40 | 230 / 70 | 140 / 10 | 240 / 25 | 380 / 45 |
| C5 corpus/calibration | 0 / 0 | 0 / 0 | 0 / 0 | 200 / 25 | 340 / 50 | 500 / 80 |
| C6 payment node integration | 0 / 0 | 0 / 0 | 0 / 0 | 260 / 30 | 420 / 60 | 640 / 100 |
| **Total additions / deletions** | **540 / 145** | **920 / 265** | **1,450 / 420** | **1,100 / 110** | **1,820 / 225** | **2,770 / 385** |
| **Changed LOC per category** | **685** | **1,185** | **1,870** | **1,210** | **2,045** | **3,155** |

**Combined payment lane:** low **1,895**, base **3,230**, high **5,025** changed
handwritten LOC. Base confidence is moderate: primitive reuse is clear, but the
closed contract's exact placement and shared profile wiring determine churn.
Low assumes one small 44/87 dispatch and reuse of the existing node harness.
High allows additional compatibility callers, independent reference controls and
policy-order regressions discovered at integration. It does not include a new
algorithm, transaction-group format, generic crypto framework or new storage
engine. Re-estimate after C1/C3 land rather than adding a second allowance for
the same shared files in the parent total.

## 8. Assumptions that must stay visible

- Final identifiers and framing are not allocated by this plan. Conditional
  size calculations must be regenerated if the canonical output or witness
  representation changes.
- Six-input 44 success and existing pilot uptime do not qualify 87 payment
  capacity. A measured three-input 87 relay envelope can materially affect
  reward-spend and wallet selection behavior; wallet/mining owners must join on
  that exact supported workload before release.
- Existing `pq_only` and chain-only helpers cannot distinguish 44 and 87 by
  themselves. Shared defaults must not silently change old profiles or admit
  an unsupported custom profile.
- Preserving a 32-byte compact destination does not make its address self-select
  a suite. Expected profile and suite interpretation must be consistent across
  node, signer and consumers; remote-discovered identity is not a trust anchor.
- Existing fixture producer request limits, six-key roster, message-size bound
  and reference constants are 44-era test constraints. Extend only the needed
  87 cases, including payload boundaries; do not mistake them for runtime limits.
- Existing signing support is narrower than verification/build support. Target
  expansion requires its own implementation/RNG/interoperability evidence.
- 87 authorization does not qualify QuHash state/snapshot behavior or network
  economics. The final integrated source must demonstrate their composition;
  this companion neither claims full-PQ readiness nor authorizes publication.
