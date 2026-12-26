# Compact PQ payment v1 amendment for private Testnet3

This amendment to [PQ payment v1](PQ_PAYMENT_V1.md) applies **only to the
isolated qualification profile `pq-testnet-3`**. It defines the payment
portion of admission revision 3 under D02–D06. The historical profiles keep
their original authorization, state, wallet records and signing bytes. No
existing balance, key inventory, database or history transfers to this
instance. Public activation and Mainnet remain outside this definition.

**Inactive qualification profile.** This change provides the identity and
payment rules for offline tests. The node cannot select this profile or open
its state. The selector, storage and RPC requirements below describe the
planned integration. That integration is still undergoing private testing.

The implementation baseline is `4f119ef7656389c36c768b7f0d12c69f07b0d431`.
The engineering plan was pinned separately at
`29ae9ec0ac699b9d370592b9a4b22cba94d1490d`. These revisions identify inputs.
Test results and qualification scope must identify the actual integrated build.

## Profile and genesis

The trusted local profile fixes one tuple. Compare the complete network,
Chain ID and genesis before opening writable storage. Reject missing, zero,
unknown or contradictory PQ identities. Compare the expected identity and
admission revision with RPC observations on each connection. An address, a
witness, an arbitrary header or a server response cannot select a suite.

| Profile | Node selector | Network ID | HRP / prefix byte | Admission | Suite | State |
|---|---|---|---|---:|---|---|
| `pq-devnet-1` | `--pq-devnet` | `devnet` | `qaspa-dev1` / 6 | 2 | 1, ML-DSA-44 | MuHash |
| `pq-testnet-2` | `--pq-testnet` | `testnet-2` | `qaspa-test2` / 9 | 2 | 1, ML-DSA-44 | MuHash |
| `pq-testnet-3` | `--pq-testnet-3` | `testnet-3` | `qaspa-qual3` / 10 | 3 | 2, ML-DSA-87 | QuHash |

The distinct HRP preserves rejection of `qaspa-test3`. Prefixes 7 and 8
stay retired. The legacy Testnet flag plus a suffix cannot select this
profile. Use a separate `qaspa-pq-testnet-3/datadir` with a matching profile
marker. Reject other or unidentified nonempty directories.

| Qualification input | Exact value |
|---|---|
| Chain ID preimage | ASCII `Qaspa/pq-testnet-3/2026-12-26` without terminator |
| Chain ID, SHA-256 of that preimage | `cd2d91a713fa299331623da3b2c29eacc9437796339e91306ea30b189d2bebce` |
| Genesis hash | `af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5` |
| Genesis transaction Merkle root | `527288a8e1539a5f3cf27f3b1ed497ba9ff49403e1fa108396b77367153390a2` |
| Initial QuHash commitment | `0501b8c515611cd123ba16b25872250c2c5d7259b64f7fbd4c669fffce5ed133` |
| Timestamp in ms, bits, nonce | `1798243200000`, `0x1e1bf647`, `0` |
| Genesis / ordinary header versions | 0 / 1 |
| P2P network name | `qaspa-pq-v3-<chain-id>-<genesis-hash>` with both hashes in lowercase hex |
| Timing and maturity | 10 blocks/s target, real PoW, 1,000 DAA reward maturity |

Genesis contains one coinbase transaction with zero outputs. Its 101-byte
payload concatenates 16 zero bytes, `01 00 20`, 32 zero bytes, ASCII
`Qaspa/PQTestnet/3`, one NUL and the 32 raw Chain ID bytes. The Merkle root
is the full hash of the transaction. The metadata creates no spendable value.
The profile fixes QuHash from genesis. There is no runtime algorithm switch.

## Key material, outputs and signatures

Use the [closed payment suite](../../crypto/addresses/src/payment_contract.rs)
selected by the profile. Suite byte `02` is a protocol identifier independent
of the library's security-level enum. Keep signing version 1, ALL mode 1,
script version 1, address version 3 and material version 1. These versions
are independent of the admission revision.

| Field | ML-DSA-87 qualification encoding |
|---|---|
| Payment key | `ml-dsa-seed` kind 1, material version 1, suite 2, 32 seed bytes |
| Public key / signature | 2,592 / 4,627 raw bytes |
| Commitment | BLAKE2b with 32-byte output and ASCII key `QaspaPaymentKeyV1`, over `02` followed by the complete encoded public key |
| Payment, change or reward | ScriptPublicKey version 1 containing only the 32 commitment bytes, script class 6 |
| Address | Bech32m, HRP `qaspa-qual3`, data bytes `03` followed by the commitment, 71 characters |

The shared compact representation carries no suite tag. Both the commitment
and the message bind the selected suite. Encode the address version as a full
byte before converting to 5-bit symbols. Apply the existing v1 padding, case
and checksum rules. Reject foreign destinations for this profile even when
the address is valid on another profile.

For custody use independent random batches with verified backup coverage
before issuing destinations. Refuse root-based issuance and recovery on
this profile. Match the inventory chain, material kind, material version,
suite and exact seed length before reconstruction. Recompute the public
commitment and compare it to the retained authorization before signing or
export. A suite-2 record remains invalid on either older profile. Never
reinterpret a suite-1 seed as suite 2 or truncate an expanded legacy key.

The payment backend is `ml-dsa =0.1.3` with `alloc`, `rand_core` and
`zeroize`. Public key generation and signing require native Linux x86_64.
Use fresh fallible OS randomness for generation and each hedged signature.
Failure returns no key or signature. Reconstruction and deterministic
verification need no randomness. No retry may change the mode, suite or
context. The chain-only compatibility helpers always select ML-DSA-44,
even if a caller supplies the byte string of the new chain.

## Signed bytes and witness

For each input use pure ML-DSA-87 with the full
[v1 message](PQ_PAYMENT_V1.md#exact-signing-message) and the separate
18-byte ASCII context `Qaspa/PQPayment/v1`. Pass the context once through
the library's external API. Reject prehash, empty context and inherited
sighash modes. All integers below are unsigned little endian. Ranges are
zero-based and half open.

| Message range | Value |
|---|---|
| 0..27 | ASCII `Qaspa/PQPayment/Message/v1` followed by one NUL |
| 27..59 | Raw 32-byte qualification Chain ID |
| 59..62 | `02 01 01` for suite, signing version and ALL |
| 62..66 | Selected input index, u32 |
| 66..end | Unchanged v1 fields from transaction version through the signed payload |

For N inputs, M outputs and P payload bytes the message length is
`116 + 91*N + 46*M + P`. Every signature binds every ordered outpoint,
sequence, signature-operation count, populated amount and prevout script,
all outputs, lock time, subnetwork, gas and the payload length and bytes.
Require the actual complete prevout view before either script dispatch.
Missing entries fail. Changes to DAA and coinbase metadata require renewed
spendability checks. Witnesses, mass and cached IDs stay outside the message.
Re-signing may preserve the transaction ID while changing the full hash.
Finalization refreshes the ID only. Retry the exact prepared bytes.

| Witness range | Contents |
|---|---|
| 0..3 | `4d 14 12`, PUSHDATA2 of 4,628 bytes |
| 3..4630 | 4,627-byte signature |
| 4630..4631 | `01`, ALL |
| 4631..4634 | `4d 20 0a`, PUSHDATA2 of 2,592 bytes |
| 4634..7226 | 2,592-byte public key |

Every ordinary input must have exactly 7,226 witness bytes in isolation,
including trusted bodies. This preserves the per-input cost used to bound
QuHash history. Check the exact headers and ALL byte at fixed offsets
before borrowing either value. Reject truncation, alternate pushes,
trailing bytes and mixed suites. Check the commitment, encode the full
message, consume one runtime signature operation and verify. The strict VM
dispatch precedes stealth and forward-version handling. The generic
2,500-byte element and 10,000-byte script limits stay unchanged.

## Consensus and standard relay

Ordinary transactions use version 0, native subnetwork, zero gas, 1–6
inputs, one signature operation per input and 1–2 outputs. Permit only
compact outputs, including coinbase rewards. Coinbase retains its separate
zero-input and K+2 output rules. No classical, direct-key, delegation,
script-hash, stealth or unknown-version payment path is eligible.

Require compact spent outputs, maturity, conserved amounts and sequence
locks before relying on any reused script verdict. Full validation checks
mass and scripts. The internal mempool flag skips only the mass commitment
check after setting that value. Authorized selected-parent reuse skips only
scripts. A cached transaction ID never substitutes for signature verification.

For ordinary payments the size meter is `S = 94 + 7278*N + 50*M + P`,
compute mass is `S + 800*N + 68*M`, and transient mass is `4*S`.
Transport sizes use their own encodings. The table gives empty-payload
examples under the retained coefficients.

| Inputs / outputs | S | Compute | Transient | Payload headroom from transient cap |
|---|---:|---:|---:|---:|
| 1 / 1 | 7,422 | 8,290 | 29,688 | 17,578 |
| 1 / 2 | 7,472 | 8,408 | 29,888 | 17,528 |
| 2 / 2 | 14,750 | 16,486 | 59,000 | 10,250 |
| 3 / 2 | 22,028 | 24,564 | 88,112 | 2,972 |
| 4 / 1 | 29,256 | 32,524 | 117,024 | Exceeds cap |
| 6 / 2 | 43,862 | 48,798 | 175,448 | Exceeds cap |

Standard relay limits each mass dimension to 100,000. The block budget
remains 2,000,000 per dimension. Four inputs already exceed the transient
relay limit with one output. A wallet must reject an unsupported shape
before signing. Keep the six-input consensus ceiling and historical relay
behavior. The default relay rate of 1,000 sompi per 1,000 compute mass
units gives a minimum fee equal to compute mass. The compact dust threshold
is `3 * (50 + 7278) = 21984` sompi. Reaching it still requires sufficient
fee and acceptable storage mass.

For compact outputs of plurality one, take C = 1,000,000,000,000. Sum
`floor(C / value)` over outputs. Subtract the sum of `floor(C / amount)`
over inputs for a single input, single output or 2/2. Otherwise subtract
`N * floor(C / floor(sum(inputs) / N))`. Clamp the difference at zero.
For the frozen 100,000,000-sompi input and outputs of 50,000,000 and
49,991,592, the fee is 8,408 and storage mass is 30,003. Increasing
change by one sompi and signing again falls below the relay fee.

## Reproducible references

SHA-256 covers exact file bytes including the final newline.

| Artifact | SHA-256 |
|---|---|
| [Qualification identity](../../testing/fixtures/pq_testnet3.json) | `0b8c0513b6878565c73d93b761b8a9a9a9b9b21dcd74b36f213e20d64b0058e8` |
| [Payment corpus pq-payment-87-r1](../../testing/fixtures/pq_payment_87.json) | `a132e662ddfbbc8f0b739754bcaf5c931a8a5d0e8bed726f3062f368a3223237` |
| [Historical pq-payment-v1-r1](../../testing/fixtures/pq_payment_v1.json) | `cb1d258df7d0ef05d2182e21b7bc8494078bfaecc9120e0bdfda1256df71edef` |

The qualification corpus contains 20 cases and 40 independent hedged
witnesses produced with OpenSSL 4.1.1. All fixture keys are public,
disposable data. Never fund them. The Python reference checks encoding,
commitments, IDs, hashes, expected masses and policy results. Use the
OpenSSL option to verify signatures separately. The Rust integration test
checks the frozen bytes through the actual VM.

```sh
python3 -B testing/fixtures/pq_testnet3_reference.py --check
python3 -B testing/fixtures/pq_payment_v1.py
python3 -B testing/fixtures/pq_payment_87.py
python3 -B testing/fixtures/pq_payment_87.py --verify-openssl
cargo test --locked -p kaspa-txscript --test pq_payment_87
```

These definitions and static examples establish no deployment, entropy
certification, throughput, independent audit or public launch approval.
Record signing, consensus, peer relay, accepted history, reopen, wallet
recovery and load observations separately against their exact source.
