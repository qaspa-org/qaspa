# Qaspa compact PQ payment v1

**State:** implementation candidate for disposable `pq-devnet-1`, native Linux
x86_64. This is the byte-level authority for bounded core PR #33. Defined,
implemented and qualified are separate. Public launch, wallet recovery,
independent cryptographic approval and P0-15 release freeze remain separate.

## P0-01/P0-02 intake and dispatch

C/integration owns the contract; separate crypto, consensus and resource agents
review implementation. They are not an independent assurance provider. Root
`AGENTS.md` applies: publish only in this repository, never upstream.

| Input | Exact commit / tree | Use |
|---|---|---|
| Requested foundation | ddde778a08f3bafda30444ae8eb3cefa36050f65 / 031c8ab020f7c8ab27cc8bf88aeb6adda169efb7 | Continue existing draft #33 |
| Sync parent #29 | f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b / b1b231c2889c500b0a9ec8f77776ea7d20731769 | Preserve selected APIs and synchronization ownership |
| Accepted product snapshot | a306bbc0cf11716c99c99d6bceb938d136a7d2e0 / 68caea97dc4a3bf1a4e9d2bbf2cdefca49be6581 | Product instructions already carried |
| #18 ledger | 84297986a9921ccee03f4c43b63e17163b10506a | Retain existing inventory |
| #20 intake | 30b16d0f6f046d64e62fb3314b1798cad66faa85 | Adapt crypto buffer/feature hygiene once; no wholesale service import |

#29 supplies transaction IDs, separate compute/storage/transient mass and current
RPC/dependency APIs. The old 0xc4 proposal conflicts with the recorded Toccata
allocation despite this intermediate source still calling it unknown. A native
script version resolves that conflict without allocating a version-0 opcode.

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
| Suite | ML-DSA-44; suite byte 1; ml-dsa =0.1.2, alloc/rand_core/zeroize |
| Material | ml-dsa-seed; version 1; suite 1; 32 bytes; owned zeroizing non-Clone/non-Serde key |
| Signature | Pure ML-DSA full message; context ASCII Qaspa/PQPayment/v1; fresh fallible randomness |
| Commitment | BLAKE2b configured 32 bytes, key ASCII QaspaPaymentKeyV1, input 01 followed by canonical public key[1312] |
| Output | ScriptPublicKey version 1, commitment[32]; appended ScriptClass 6 |
| Address | Bech32m HRP qaspa-dev1; data 03 followed by commitment[32]; length 70 |
| Witness | Minimal push of signature[2420]+ALL01, then minimal push of public key[1312]; length 3739 |
| Ordinary shape | Version 0/native/gas0/empty payload; 1–6 inputs and 1–2 outputs; sigops1/input |
| Chain ID | SHA-256 of ASCII Qaspa/pq-devnet-1/2026-12-06 |

Chain ID is `3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d`.
It precedes genesis and is committed in the no-output genesis payload.
Public network constants are not assigned by this development profile.

Trusted development genesis:
`1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8`.
Its single coinbase transaction/merkle root is
`c2d6bda9f3051c4cfa51f0b83f59aa1782e6f7413a0b010ccbd399fbbf7cfa7e`.
Construction uses timestamp 1796515200000, bits `0x207fffff`, nonce zero,
empty UTXO commitment and the defined no-output payload containing the chain ID.
These expected values are independently derived by
`testing/fixtures/pq_genesis_reference.py`; Rust golden assertions compare the
actual constructor. Executed evidence belongs in the qualification receipt.
Matching values from an untrusted RPC endpoint do not establish a trusted view.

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
| Payload length, payload | u32, zero bytes | Length 0; empty payload |

Every input's outpoint, sequence, amount and authorization is included, even
when another input is signed. Missing entries, zero chain identity, invalid
selected input, unsupported shape or unsupported class return an error. Amount
conservation, fee/dust, current acceptance, maturity and finality remain explicit
resource/consensus checks. The helper does not acquire or authenticate a UTXO
view. For N inputs and M outputs the message is `116 + 91*N + 46*M` bytes.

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

Seed storage size does not establish entropy. FIPS 204 section 3.6.1 describes
the ML-DSA-44 category reduction when an approved key-generation RBG has at
least 128 but less than 192 bits of strength. Functional Linux OS randomness is not that
certification. Context, hedging and zeroizing ownership do not replace entropy,
side-channel, dependency or errata review. NIST's seed-format clarification
permits reconstruction from the KeyGen seed; it does not make independent
payment-key inventory recoverable from a master mnemonic.

## Exact size and provisional resource evidence

The inherited deterministic size meter is `94 + 3791*N + 50*M` bytes for this
shape. This is a mass-accounting size, not a gRPC, Borsh or network packet size:
it includes a 32-byte payload-hash allowance and counts different fields than
the full-hash preimage. Current development coefficients are one mass unit per
metered byte, two per output-script byte including its two-byte version, 800
per signature operation, and four transient mass units per metered byte. Their
use does not qualify actual ML-DSA verification cost.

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

`pq_payment_calibration` consumes the common corpus and times actual uncached
VM verification, recording CPU, OS/architecture, toolchain, release mode,
iteration count, shape and all mass components. A measurement applies to that
build and host; it does not qualify node throughput, network behavior,
sustained load, public limits or independent cryptographic assurance.

## Common corpus and handoff

Revision `pq-payment-v1-r1` is
[`testing/fixtures/pq_payment_v1.json`](../../testing/fixtures/pq_payment_v1.json).
SHA-256 of exact UTF-8 file bytes, including final LF:
`cb1d258df7d0ef05d2182e21b7bc8494078bfaecc9120e0bdfda1256df71edef`.
The adjacent schema/README define fields, disposable seed provenance and checks.
All 16 frozen witnesses use the production hedged signer; no placeholder or
funded secret is included. Python derives commitment/address/message/hash
encodings independently; Rust consumers check cryptography and monetary APIs.
Regenerating randomized signatures requires a reviewed corpus/digest update.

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

Existing estimate: P0 500–1,000 handwritten lines; P1-01–03 1,300–2,550 changed
implementation/test lines. Necessary identity adapters stay in Phase 2's envelope.
Complexity 8–9/10, estimate confidence 6/10; these are not security/test scores.

Sources: [ML-DSA 0.1.2](https://docs.rs/ml-dsa/0.1.2/ml_dsa/),
[FIPS 204](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf),
[NIST key-seed FAQ](https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/faqs),
[BIP 350](https://bips.dev/350/), [BIP 173](https://bips.dev/173/),
[codec length caveat](https://docs.rs/bech32/0.11.1/bech32/),
[BLAKE2 parameters](https://www.rfc-editor.org/rfc/rfc7693.html).
