# Qaspa compact PQ payment v1

**Profile scope.** The ML-DSA-44 values below apply to `pq-devnet-1`. For
`pq-testnet-2` and the isolated `pq-testnet-3` qualification instance, apply
the [ML-DSA-87 amendment](PQ_PAYMENT_87.md) to this contract. The signing
format remains v1 on all three profiles.

**State:** compact payment V1 contract, originally implemented for disposable
`pq-devnet-1` in core PR #33. The 20 December prelaunch candidate adds the explicit
known-profile bindings below and updates the pinned ML-DSA backend; native Linux
x86_64 remains the supported signing target. Defined, implemented and qualified
are separate. Public launch, wallet recovery, owner-assigned cryptographic review
and P0-15 release freeze retain their own evidence and authorization boundaries.
The bounded signed native payload selects admission contract version 2; this
signing format stays v1.

## Native payload extension — 13 December 2026

The owner approved ordinary native transaction payloads before public launch.
Admission contract **2** permits opaque payload bytes, including an empty payload,
within the existing transaction and block resource limits. This changes the
accepted transaction set; it does not enable arbitrary scripts, classical
authorization, a token interpreter or execution of payload bytes.

Signing format **v1**, its message domain/context, output/witness encoding, Chain
ID and genesis remain unchanged. The existing preimage already encodes the
payload length and bytes. Old empty-payload transactions and the frozen corpus
retain exactly the same signing bytes and verification result. The u32 length
field is checked before conversion; actual admission limits are much smaller
and come from the existing mass rules, not a new independently chosen byte cap.

`PQ_PAYMENT_CONTRACT_VERSION` identifies admission contract 2 in the existing
P2P network identity and RPC payment-version check. Contract-1 nodes and clients
must reject the new candidate at those boundaries: they would reject its
payload-bearing blocks. Preserving genesis and signing bytes does not make a
mixed-version network compatible. The persistent node marker also records
admission contract 2: the new candidate refuses a contract-1 node database, and
old binaries cannot reopen a contract-2 database. An existing pilot therefore
cannot be upgraded merely by replacing binaries. Any state migration or import
requires separate qualification; this implementation does not redeploy, reset
or migrate that pilot. Qualification uses separate disposable candidate directories.
No public network identity or generic activation framework is allocated here.

Historical Core #33 and pilot receipts qualify their named contract-1 sources;
they are not evidence for payload admission. The new candidate needs its own
normal relay, accepted-block, retrieval and restart results. Payload availability
after pruning depends on retained archival data; a signed commitment does not
promise that every node keeps transaction bodies forever.

## Historical P0-01/P0-02 intake and dispatch

C/integration owns the contract; separate crypto, consensus and resource agents
review implementation. They are not an independent assurance provider. Root
`AGENTS.md` applies: publish only in this repository, never upstream.

| Input | Exact commit / tree | Use |
|---|---|---|
| Requested foundation | ddde778a08f3bafda30444ae8eb3cefa36050f65 / 031c8ab020f7c8ab27cc8bf88aeb6adda169efb7 | Continue existing draft #33 |
| Initial sync parent #29 | f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b / b1b231c2889c500b0a9ec8f77776ea7d20731769 | Original source intake |
| Reconciled sync parent #29 | ff6b949707a34070f3a23abaa3900a5e705718ee / 694918d26c92f3413cb8f82ee177fd46eb908914 | Preserve selected review fixes and synchronization ownership |
| Accepted product snapshot | a306bbc0cf11716c99c99d6bceb938d136a7d2e0 / 68caea97dc4a3bf1a4e9d2bbf2cdefca49be6581 | Product instructions already carried |
| #18 ledger | 84297986a9921ccee03f4c43b63e17163b10506a | Retain existing inventory |
| #20 intake | 30b16d0f6f046d64e62fb3314b1798cad66faa85 | Adapt crypto buffer/feature hygiene once; no wholesale service import |

#29 supplies transaction IDs, separate compute/storage/transient mass and current
RPC/dependency APIs. The old 0xc4 proposal conflicts with the recorded Toccata
allocation despite this intermediate source still calling it unknown. A native
script version resolves that conflict without allocating a version-0 opcode.

Read-only intake reconciliation observed `master` at
`2af05d25779099581e729a35df1f8f6232241655`. The accepted `a306bbc0` snapshot is
one commit ahead, adding only the 28-line `AGENTS.md`; there is no protocol or
runtime delta to merge. Those instructions remain in this tree.

The subsequent #29 intake incorporates its eleven review-fix commits through
`ff6b9497` in a two-parent merge. The reward RPC now derives attribution from
retained acceptance data and actual fees in the captured merger context,
matching the existing blue/red/non-DAA issuance rules. Wallet public-version and
build-metadata APIs, optional RPC byte-array compatibility and the standalone
gRPC TLS provider are preserved. The parent's P2P/pruning guards, bridge fixes
and qualification additions retain their synchronization ownership; this is
not a second synchronization inventory. Review found no change to PQ key,
address, message, witness, genesis or resource bytes, so corpus r1 remains
unchanged. The merged source requires its own RPC/reward, PQ node and shared
check results in the PR receipt; pre-merge results do not qualify that source.

| Rule | Actual validation/call boundary | Receiver/assertion |
|---|---|---|
| Destination | addresses and txscript standard/class | W/N/S: canonical round trip and release-mode bounds |
| Creation | TransactionValidator isolation | C: payment/change/reward compact-only policy |
| Spend | populated validation before skip flags, TxScriptEngine | C/W: complete authoritative entries and real verification |
| Reward | CoinbaseManager payload and blue/red construction | N: same builder and correct prior-blue reward owner |
| Signer | wallet generator signer, consensus message, ML-DSA | W: finalized fully signed result, no broadcast |
| Resources | wallet mass/generator, node mass, mempool isolation/context | W/N: size/mass agreement, class-specific bounds |
| Identity | Params/genesis, P2P comparison, RPC | W/N/S: trusted expected chain/genesis/contract |

W can start [existing-record storage](../product/execution/WALLET.md); S can start
[DB/checkpoint work](../product/execution/SERVICES_RELEASE.md). No person is
assigned by this receipt. Root manifests/lock/CI have one writer. Signer/mass and
the initial generator slice stay C-owned; `pending.rs` operation work stays W.
No full wallet, invoices, service DB, ASIC or public deployment is added.

## Candidate deterministic definitions

| Field | Value |
|---|---|
| Suite | ML-DSA-44; suite byte 1; ml-dsa =0.1.3, alloc/rand_core/zeroize; frozen corpus r1 retains its =0.1.2 producer provenance |
| Material | ml-dsa-seed; version 1; suite 1; 32 bytes; owned zeroizing non-Clone/non-Serde key |
| Signature | Pure ML-DSA full message; context ASCII Qaspa/PQPayment/v1; fresh fallible randomness |
| Commitment | BLAKE2b configured 32 bytes, key ASCII QaspaPaymentKeyV1, input 01 followed by canonical public key[1312] |
| Output | ScriptPublicKey version 1, commitment[32]; appended ScriptClass 6 |
| Address | Bech32m HRP qaspa-dev1; data 03 followed by commitment[32]; length 70 |
| Witness | Minimal push of signature[2420]+ALL01, then minimal push of public key[1312]; length 3739 |
| Admission contract | 2; shared P2P/RPC identification, distinct from unchanged signing format v1 |
| Ordinary shape | Version 0/native/gas0; arbitrary payload within existing mass limits; 1–6 inputs and 1–2 outputs; sigops1/input |
| Chain ID | SHA-256 of ASCII Qaspa/pq-devnet-1/2026-12-06 |

Chain ID is `3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d`.
It precedes genesis and is committed in the no-output genesis payload.
Public network constants are not assigned by this development profile.

Trusted development genesis:
`1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8`.
Its Merkle root, equal to the full hash of its single coinbase transaction, is
`c2d6bda9f3051c4cfa51f0b83f59aa1782e6f7413a0b010ccbd399fbbf7cfa7e`.
Construction uses timestamp 1796515200000, bits `0x207fffff`, nonce zero,
empty UTXO commitment and the defined no-output payload containing the chain ID.
These expected values are independently derived by
`testing/fixtures/pq_genesis_reference.py`; Rust golden assertions compare the
actual constructor. Executed evidence belongs in the qualification receipt.
Matching values from an untrusted RPC endpoint do not establish a trusted view.

### Known-profile bindings in the prelaunch candidate

The payment suite, material, witness and signing-message encoding above are shared;
the Chain ID remains an input to every signature. Existing `PqProfile` and compiled
`Params` own the closed mapping. An address HRP or a peer response cannot select a
different monetary contract. The frozen r1 corpus and pilot genesis keep their
original bytes and producer provenance.

| Profile / explicit node flag | Wallet/API network | Compact HRP | State commitment | Coinbase maturity, DAA |
|---|---|---|---|---:|
| `pq-devnet-1` / `--pq-devnet` | `devnet` | `qaspa-dev1` | Existing MuHash | 10 |
| `pq-testnet-2` / `--pq-testnet` | `testnet-2` | `qaspa-test2` | [QuHash](QUHASH.md) | 1000 |

`pq-testnet-2` uses SHA-256 of the exact UTF-8 string
`Qaspa/pq-testnet-2/2026-12-27` as its Chain ID. It replaces the closed MuHash and
ML-DSA-44 instance of 20 December under the same name. That instance (Chain ID
`d6c30240…23d7`, genesis `b6ef9560…4db4`) is retired: its data, wallets and
coins are refused.

| Field | Fixed value |
|---|---|
| Chain ID | `296ab6ce3eb421780e46c6cdbab5f52eb8ded0596c345a8801ce8b4d4fa8990f` |
| Genesis hash | `9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0` |
| Merkle root | `2d72c65b2717ad601fca00485c0c66a9cc18e6667175585faf36fde6dc16beed` |
| Timestamp, initial bits, nonce | `1798329600000` ms, `0x1f01021c`, `0` |
| Address prefix discriminant | `9` (pilot stays `6`, retired values `7` and `8` are invalid) |

The starting bits are difficulty 32,500: 10 BPS at the 0.65 MH/s measured on the
only miner of the closed network. Measure the starting miners again if this genesis
is replaced.

Both profiles start at 10 BPS, use the empty commitment of their state scheme, refuse
preallocation and have no spendable genesis outputs. The identity binds the
existing P2P network name to both Chain ID and genesis. Keep separate directory
markers, backup checks and consumer bindings. Reject the former experimental
profiles, addresses and data. Legacy `--testnet` with suffix 1 or 2 is invalid.

Compare `testing/fixtures/pq_genesis_reference.py --profile pq-testnet-2`,
`pq_startup_reference.py` and `pq_address_profiles_v1.json` with the node's
`--pq-testnet --print-pq-profile` report. This candidate has no public seed list
or launch authorization. See the [qualification plan](../product/PRELAUNCH_IMPLEMENTATION_PLAN.md).

Only compact monetary paths are allowed here. Reject classical, stealth, legacy
direct ML-DSA, delegation, script-hash, arbitrary and unknown-version paths.
Genesis metadata has no outputs/premine; do not add zero-value exceptions.
Other retained profiles keep their behavior. Never truncate expanded legacy
keys into seeds or confuse master/delegation authority with ordinary keys.

The codec rejects wrong HRP/version/length, mixed case, alternate checksum,
noncanonical padding and text over 90 characters; uniform uppercase normalizes.
Generic Bech32m library length behavior requires explicit wrapper enforcement.
No inherited Qaspa alias denotes this profile or supplies trusted chain identity.

## Exact signing message

Pass the complete message below to pure ML-DSA-44 with the 18-byte ASCII context
`Qaspa/PQPayment/v1`. The external library performs FIPS 204 pure-message/context
framing. Callers must not prehash, prepend that framing themselves, substitute
HashML-DSA or use the inherited classical sighash. Signing uses fresh fallible
hedging randomness, without a deterministic or classical fallback.

All integers are unsigned and little endian. Hashes/commitments are raw bytes,
in the same order as their hexadecimal corpus representation. Counts are
explicit, with no variable-length integers or implicit terminators. The table
is in byte order; input and output groups repeat in transaction order.

| Field | Width | Value or rule |
|---|---:|---|
| Domain | 27 bytes | ASCII `Qaspa/PQPayment/Message/v1` and one NUL byte |
| Chain identity | 32 bytes | Trusted immutable profile identity |
| Suite, signing version, signing mode | Three u8 values | `01 01 01`; only ALL |
| Selected input index | u32 | Zero based, less than input count |
| Transaction version | u16 | 0 |
| Input count | u32 | 1 through 6 |
| Each input: previous transaction ID, output index | 32 bytes, u32 | Referenced outpoint |
| Each input: sequence, signature operation count | u64, u8 | Exact sequence; exactly one operation |
| Each input: prevout amount | u64 | Actual populated entry, in sompi |
| Each input: prevout script version, length, bytes | u16, u32, 32 bytes | Version 1, length 32, actual authorization |
| Output count | u32 | 1 or 2 |
| Each output: value | u64 | Exact transaction amount, in sompi |
| Each output: script version, length, bytes | u16, u32, 32 bytes | Version 1, length 32, recipient/change authorization |
| Lock time | u64 | Exact transaction value |
| Subnetwork | 20 bytes | Native, all zero bytes |
| Gas | u64 | 0 |
| Payload length, payload | u32, exact byte count | Checked length followed by the opaque payload bytes, including length 0 |

Every input's outpoint, sequence, amount and authorization is included, even
when another input is signed. Missing entries, zero chain identity, invalid
selected input, unsupported shape or unsupported class return an error. Amount
conservation, fee/dust, current acceptance, maturity and finality remain explicit
resource/consensus checks. The helper does not acquire or authenticate a UTXO
view. For N inputs, M outputs and P payload bytes the message is
`116 + 91*N + 46*M + P` bytes. Every input signature commits to all P bytes and
their length. Changing, appending, truncating or clearing a nonempty payload
requires a new transaction with new signatures.

### Witness, omissions and finalization

The canonical witness is exactly 3,739 bytes; intervals are half open.

| Byte interval | Contents |
|---|---|
| 0..3 | `4d 75 09`, minimal PUSHDATA2 of 2,421 bytes |
| 3..2423 | ML-DSA-44 signature, 2,420 bytes |
| 2423..2424 | `01`, ALL |
| 2424..2427 | `4d 20 05`, minimal PUSHDATA2 of 1,312 bytes |
| 2427..3739 | Canonical ML-DSA-44 public key |

No trailing bytes, alternate pushes or other modes are accepted. The public
key must match the spent commitment, and its signature must verify the selected
input's full message with the fixed context.

| Omitted data | Reason and remaining check |
|---|---|
| Witnesses | Avoid self-reference; witness bytes enter the full transaction hash and must verify |
| Storage mass commitment | Derived from authoritative inputs/outputs; signer recomputes it and consensus checks it |
| Cached ID and sighash subhashes | Never used as authority for message construction |
| UTXO DAA score and coinbase flag | Current-view metadata; maturity and acceptance are checked separately |
| Address labels, account names and RPC descriptions | No signing authority; actual populated commitments select keys |

Normal non-coinbase txID encoding omits witnesses, signature-operation counts
and mass. Full transaction hashing includes witnesses and signature-operation
counts, plus u64 mass when nonzero. Both preserve the inherited encodings and
domain-separated hashes. Fresh hedged signatures can therefore have the same
txID and different full hashes; a txID does not certify unchanged witnesses or
resource use. Transaction hashing uses u64 lengths, unlike this signing message.

`PqPaymentSigner` takes complete populated entries and owned reconstructed keys,
signs every input, finalizes the ID, recomputes resource/fee results and checks
the result with the actual VM. It never submits. W must persist exact prepared
bytes for retry; another signing call is a new randomized preparation. Changing
covered transaction/prevout fields requires renewed confirmation and signing.
The caller supplies trusted entries; the node establishes current spendability.

## Commitment, address and security rationale

BLAKE2b is configured for a 32-byte result with public domain-separation key
`QaspaPaymentKeyV1` and input `01 || pk[1312]`. This key is not a secret MAC key;
truncating BLAKE2b-512 would be a different construction. Public-key encoding has
fixed-width fields and exactly 1,312 bytes. Address data is all 33 bytes of
`03 || commitment[32]`, converted to padded 5-bit symbols: 53 data symbols and
6 checksum symbols, with 70 characters total. The version is a whole byte,
not a Bitcoin witness-version symbol. An address supplies a destination/profile
hint, not trusted node identity or proof of key possession.

Replacing a fixed honest funded destination requires targeting that commitment
and producing a valid signature under the replacement key. Choosing both
candidate destinations is a different collision problem; multiple funded
targets also change the search opportunity. These cases cannot be collapsed
into one unconditional bit-strength or NIST-category claim. Exposed public keys
still depend on signature/key security; commitments do not promise permanent
public-key secrecy.

The selected development rationale is resistance to replacement of a fixed
honest destination, with distinct collision and multiple-target cases retained
for review. The following applies generic search/collision query models to an
ideal 256-bit function; it is an assumption-based analysis, not a BLAKE2b
benchmark or proof of the whole authorization construction.

| Idealized problem | Generic classical scale | Generic quantum query scale |
|---|---|---|
| One fixed target/preimage | `2^256` | Approximately `2^128` |
| Any of T distinct fixed targets | `2^256 / T` | Approximately `sqrt(2^256 / T)` |
| Collision with both candidate keys chosen by the adversary | Approximately `2^128` | Approximately `2^(256/3)` in the collision query model |

The search rows assume uniformly distributed admissible candidates and suitable
oracle access; the multiple-target row additionally assumes coherent target-set
membership with its setup/lookup costs accounted separately. Query counts omit
reversible implementation costs, depth, memory, parallelism and practical
limits. The collision row has different space/time assumptions and addresses
binding when both keys are chosen before funding, not replacement of an already
fixed honest destination. Primary models are
[Boyer–Brassard–Høyer–Tapp quantum search bounds](https://arxiv.org/abs/quant-ph/9605034)
and [Brassard–Høyer–Tapp collisions](https://arxiv.org/abs/quant-ph/9705002).

The verifier does not prove honest key generation: it accepts any canonical
public-key bytes only when the commitment matches and the signature is valid.
The table therefore cannot replace analysis of arbitrary-key/signature attacks
or reduce them automatically to honest seed search. No NIST category is assigned
to the complete commitment-plus-signature construction. This candidate is
selected for the disposable development review; independent approval, entropy
qualification and production claims remain open.

Seed storage size does not establish entropy. FIPS 204 section 3.6.1 describes
the ML-DSA-44 category reduction when an approved key-generation RBG has at
least 128 but less than 192 bits of strength. Functional Linux OS randomness is not that
certification. Context, hedging and zeroizing ownership do not replace entropy,
side-channel, dependency or errata review. NIST's seed-format clarification
permits reconstruction from the KeyGen seed; it does not make independent
payment-key inventory recoverable from a master mnemonic.

## Exact size and provisional resource evidence

The inherited deterministic size meter is `94 + 3791*N + 50*M + P` bytes for this
shape. This is a mass-accounting size, not a gRPC, Borsh or network packet size:
it includes a 32-byte payload-hash allowance and counts different fields than
the full-hash preimage. Current development coefficients are one mass unit per
metered byte, two per output-script byte including its two-byte version, 800
per signature operation, and four transient mass units per metered byte. Their
use does not qualify actual ML-DSA verification cost.

The table below is the unchanged **empty-payload** baseline (`P = 0`). Each
payload byte adds one metered byte, one compute mass unit and four transient
mass units under the current development coefficients. Payload alone does not
change storage mass; actual input/output values still do.

| Inputs | Outputs | Message bytes/input | Metered bytes | Compute mass | Transient mass |
|---:|---:|---:|---:|---:|---:|
| 1 | 1 | 253 | 3,935 | 4,803 | 15,740 |
| 1 | 2 | 299 | 3,985 | 4,921 | 15,940 |
| 2 | 2 | 390 | 7,776 | 9,512 | 31,104 |
| 6 | 1 | 708 | 22,890 | 27,758 | 91,560 |
| 6 | 2 | 754 | 22,940 | 27,876 | 91,760 |

Storage mass depends on actual values and is independently bounded. At the
current minimum relay rate, minimum fee equals compute mass in sompi, and the
compact output dust boundary is 11,523 sompi. These are current code results,
not final production fee policy. The normal 100,000 mass admission bound remains
in place. Larger shapes fail this contract instead of being silently split.
For example, with sufficient fee and unchanged values, the transient limit
leaves at most 21,065 payload bytes in the 1-input/1-output shape and 2,060 in
the 6-input/2-output shape. These are derived current-profile admission examples,
not independent constants or promised public-network limits. Existing block
budgets, fee policy and contextual checks also remain applicable.

An explicit finite, nonnegative generator `fee_rate` is sompi per overall mass
unit: `max(ceil(rate * max(compute, transient, storage)), minimum_relay_fee)`,
plus the selected priority fee. Without a rate, the existing compute-based
minimum relay policy remains applicable. The generator assesses the actual
outputs before ending input selection, can add another owned input within the
six-input bound, and reassesses storage after paying the fee. A bounded
16-iteration adjustment fails explicitly if it cannot satisfy the rate.
Absorbed dust change contributes to the fee once, including `ReceiverPays`;
pending amount/fee/mass/change metadata and the finalized ID describe the same
transaction. This accounting is not a new network fee-policy setting.
Input selection, the final sweep fee and final assessment include the actual
payload; intermediate relay pricing remains unchanged. The signer
checks the existing full-witness resource shape before cryptographic signing,
using internal fixed-size placeholders that are replaced before any successful
return, then reassesses and verifies the actual signed result.

`pq_payment_calibration` consumes the common corpus and times actual uncached
VM verification, recording CPU, OS/architecture, toolchain, release mode,
iteration count, shape and all mass components. Each shape separately measures
valid witnesses, a signature-byte mutation reaching the verifier, and malformed
witness length rejected before cryptography; expected outcomes are asserted.
Input and cryptographic verification attempts are counted separately.
A measurement applies to that
build and host; it does not qualify node throughput, network behavior,
sustained load, public limits or independent cryptographic assurance.

## Common corpus and handoff

Revision `pq-payment-v1-r1` is
[`testing/fixtures/pq_payment_v1.json`](../../testing/fixtures/pq_payment_v1.json).
SHA-256 of exact UTF-8 file bytes, including final LF:
`cb1d258df7d0ef05d2182e21b7bc8494078bfaecc9120e0bdfda1256df71edef`.
The adjacent schema/README define fields, disposable seed provenance and checks.
The corpus remains the historical empty-payload signing-format-v1 baseline;
its digest and witnesses are not regenerated for admission contract 2. New
payload framing, signature-mutation, resource-boundary and generator tests
extend this baseline without relabelling the old evidence.
All 16 frozen witnesses use the production hedged signer; no placeholder or
funded secret is included. Python derives commitment/address/message/hash
encodings independently; Rust consumers check cryptography and monetary APIs.
Regenerating randomized signatures requires a reviewed corpus/digest update.

### Public observation and integer transport

`GetServerInfoResponse::verify_pq_identity` compares trusted expected chain ID,
genesis and admission contract version 2 for the explicitly selected known profile, and rejects advertised
legacy monetary capabilities. Native response version 5 carries these fields;
older responses decode them as absent and cannot qualify. `isSynced` is separate
readiness information. It neither supplies identity nor proves the currentness
or correctness of an untrusted endpoint's UTXO view.

| Value | Native type / range | Unit and obligation |
|---|---|---|
| UTXO amount / output value | u64; monetary sum at most 2,900,000,000,000,000,000 | Integer sompi, 100,000,000 per coin; apply nonzero/dust/resource checks |
| DAA score | u64, 0 through 18,446,744,073,709,551,615 | Consensus score, not timestamp or confirmation count |
| Outpoint index | u32, 0 through 4,294,967,295 | Zero-based output index paired with the full 32-byte txID |
| Sequence, lock time, gas, mass | u64 | Exact protocol integers; B gas is zero; apply field-specific rules |
| Transaction/script version | u16 | B transaction version 0, compact script version 1 |
| Signature-operation count | u8 | Exactly 1 per B input |

Native Rust models retain integer types. Their Serde JSON writes u64 as JSON
numbers; this work does not turn RPC into a universally JavaScript-safe string
API. Consumers must preserve integer precision or use native binary/protobuf
adapters, and reject out-of-range values. Binary protobuf uses uint64 for
amounts/DAA/sequence and uint32 for outpoint indices, versions and operation
counts; conversion checks narrower native ranges. Protobuf output `amount`
maps to native/Serde output `value`. Corpus u64 decimal strings are its explicit
fixture transport and must not be confused with existing RPC JSON behavior.

Human-readable `ScriptPublicKey` Serde is a hex string: two big-endian version
bytes followed by raw script bytes, so compact output starts with `0001`.
Protobuf carries separate version and hex raw script. Neither representation is
the signing message's little-endian version/length encoding. Hashes and
outpoints use the corresponding native adapter without display-byte reversal.
Optional RPC transaction models serialize `signatureScript` and `payload` as
JSON byte arrays and accept either byte arrays or hex strings on input; omitted
optional fields deserialize to `None`, and absent byte values serialize as `null`.
Consumers must use that model's actual adapter.

Each selected input must resolve to its actual current outpoint, amount,
authorization, coinbase status and DAA metadata in the caller's trusted view.
An address label, cached txID, matching server advertisement or previously valid
signature is insufficient. Node population/revalidation owns acceptance,
maturity, conflicts and spendability. The local signer checks completeness,
owned commitments, final resources and authorization before returning.

### Writer/API boundary for W

API revision is admission contract 2 with unchanged signing format v1: owned `PaymentKey` records enter
`PqPaymentSigner`; `SignerT::try_sign` returns a finalized complete transaction
with recalculated fee/mass metadata. `MassCalculator::estimate_pq_transaction`
accepts matching unsigned prevouts; `assess_pq_transaction` checks the signed
shape. Neither submits nor establishes durable backup coverage.

Payload construction is available through the existing native
`GeneratorSettings::try_new_with_iterator` payload argument, `Generator` and
`PqPaymentSigner`; submission and retrieval use existing transaction RPC fields.
The inventory wallet's `pq_send`/`pq_send_all` and `pq send` CLI currently expose
no payload argument and retain their empty-payload default. This increment adds
no CLI flag or payment-intent storage migration and does not claim that the
inventory wallet can prepare or resume a payload-bearing payment intent.

The initial `generator.rs` handoff source blob is
`522ebbaf5e06f2defb5b91092115d655c37b167b`. After this core slice its next writer
is W under the shared-file plan; signer/mass primitives remain C-owned. Later
generator changes must update this revision. The 13 December payload extension
now carries the existing `final_transaction_payload` through PQ preflight,
fee-based input selection and the finalized signed transaction. `pending.rs` is unchanged by this
slice and stays W-owned. This records the interface and writer boundary, not
consumer approval or completed H2/H3 joins.

## Evidence limits and remaining work

The full message binds all transaction fields and authoritative prevout amounts/
scripts; witnesses, cached IDs and computed mass are omitted. Existing ID/full
hash behavior stays unchanged. Mutations require recalculation/reconfirmation;
no PQ cache or automatic split-transaction flow is introduced.

The compact candidate has no assigned NIST category. Fixed honest destinations,
chosen collisions, multiple funded targets, exposed keys, seed entropy and
signature/implementation failures are distinct cases. A matching commitment and
valid signature are both necessary. OS RNG calls do not establish an approved
192-bit RBG; independent assurance and full errata disposition remain open.

Core needs real key round trips, corpus/reject vectors, multi-input mutation
tests, strict consensus/rewards, resource agreement and normal node relay.
Record executed counts; skipped/ignored/zero-match tests are not PASS. Preserve
native default features. H2 covered storage, H3 covered funding, H4 wallet restore,
H5 services and final release measurements remain separate joins.

The current execution receipt, review corrections and remaining check status are
recorded in [draft PR #33](https://github.com/qaspa-org/qaspa/pull/33). Its
`.github/workflows/pq-core.yml` records the exact focused commands and preserves
their logs with the provisional release calibration. The inherited shared
workflow additionally checks the workspace, regular-feature tests, documentation,
lint and retained build targets. A previous commit's passing job is not evidence
that a later source change was executed.

Existing estimate: P0 500–1,000 handwritten lines; P1-01–03 1,300–2,550 changed
implementation/test lines. Necessary identity adapters stay in Phase 2's envelope.
Complexity 8–9/10, estimate confidence 6/10; these are not security/test scores.

Sources: [selected ML-DSA 0.1.3](https://docs.rs/ml-dsa/0.1.3/ml_dsa/),
[frozen-corpus producer ML-DSA 0.1.2](https://docs.rs/ml-dsa/0.1.2/ml_dsa/),
[FIPS 204](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf),
[NIST key-seed FAQ](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/faqs),
[BIP 350](https://bips.dev/350/), [BIP 173](https://bips.dev/173/),
[codec length caveat](https://docs.rs/bech32/0.11.1/bech32/),
[BLAKE2 parameters](https://www.rfc-editor.org/rfc/rfc7693.html).
