# I · Bind a fresh genesis to one local profile

[Execution index](README.md) · [Integration contract](../TESTNET_87_QUHASH.md#3-identity-and-compatibility-contract) · [Payment context](C1-C3-signing.md) · [State bytes](Q1-primitives.md) · [Storage](Q2-storage.md)

**Owner of the edit** — Core coordinates with Network on the mapping and owns its Rust implementation. Integration owns the independent input sheet and records the approved source of each value. The term *candidate* has no literal spelling on disk or on the wire in this plan. Do not assign it a public selector until the underlying contract exists.

Use the [allocation and compatibility instructions](ENGINEERING.md#identity-and-version-allocation). The technical team can define and pin an isolated qualification profile through D02/P0-03 before the public values exist. Keep both records separate. Do not wait for a launch date to test the private implementation. Only the final public values and material departures require the owner's decision.

## I0 · Separate choices, inputs and derived values

Start with [P0-03](../../phases/PHASE_0_PROTOCOL_FREEZE.md#p0-03--freeze-chain-id-construction-and-genesisnetwork-binding), [D02 and D19](../../DECISION_REGISTER.md), the existing `docs/protocol/PQ_PAYMENT_V1.md` and a copy of both historical profile reports. Make an input sheet for review. Each row needs a type, canonical bytes or exact value and units, decision/reference, responsible owner, derivation if any and one negative example. An unresolved row stays **unresolved in the working document**. Never parse that document as a runtime configuration.

| Row | What to put in the sheet | Source of truth and refusal |
|---|---|---|
| Scope | Independent fresh Testnet, 87 for each input, QuHash from origin, real kHeavyHash, compact PQ-only money including reward and change, no premine | Owner direction. No switch by DAA, negotiation, file contents or RPC |
| Network | Unique profile name, explicit node argv, NetworkId type and suffix, data name, marker format, HRP, prefix discriminant, canonical text and binary encodings | Freeze with C/N. Check collisions in all parsers, on-disk names, supported releases and deployment scripts. Do not infer the next number |
| Endpoints | Approved bind/advertise defaults, P2P and RPC ports, discovery inputs, startup peer requirements, purpose of each endpoint | N and Integration. Private test peers only during rehearsal. No inherited or donor addresses. Public targets require their own approval |
| Chain | Exact immutable Chain ID preimage, case, ASCII encoding, date convention, label bytes including terminator, derivation and stored byte order | Apply P0-03. Compute before building genesis. Never hash a final genesis that already embeds this ID to obtain its own input |
| Genesis | Transaction and header versions, timestamp in ms, compact bits, nonce, DAA, accepted root, parent list, blue work/score, pruning point, reward fields | Freeze each independently. Retain reviewed zero-output anchor semantics. No legacy distribution or preallocation |
| Block processing | Ordinary header version, emission parameters, 10 BPS target, 1,000 DAA reward maturity, initial difficulty and adjustment inputs, pruning parameters | Reproduce selected Testnet rules. Compare effective values to reviewed inputs, including `skip_proof_of_work=false`. Do not copy donor block-version dispatch |
| Payment | Suite byte, key/material version, message context/version, sighash, script and address versions, lengths, admission revision, consensus and relay limits | C1–C5 amendment and measurements. Keep existing suite 1 and both old profile meanings. No inference from key length |
| State | QuHash variant, record bytes, empty digest, queue/stream format, local store encoding, recovery behavior and peer compatibility | Q1–Q5. Keep separate identities for protocol data, wire transport and DB version. A stored 32-byte root cannot select the scheme |
| Derived | Chain ID, coinbase payload, transaction hash and ID, Merkle root, genesis header/hash, network name, directory marker, report and address fixture | Two constructions must agree. Record first differing byte and stop on disagreement |

Maintain a separate file of resolved values for comparison once approved. Compute its digest over the exact distributed bytes. Record the digest outside that file to avoid self-reference. Keep operator addresses and mutable endpoint lists separate from consensus-derived constants. A change of bootstrap host does not rewrite genesis.

**Work while values are open.** Verify historical examples, prepare parsers and failure tests, Q1/Q2 isolated tests and explicit test constructors with unfunded data. Never land a production profile with a guessed suite byte, a placeholder Chain ID, borrowed Testnet2 identifiers or a temporary state fallback. If the next task needs such a value, return the missing row to its owner and move to a dependency-free test.

## I1 · Reconstruct the anchor without the production encoder

1. Run the historical checks below. Save output and digests of `testing/fixtures/pq_genesis_reference.py`, `pq_startup_reference.py` and `pq_address_profiles_v1.json`. Keep the two existing address entries and their negative vectors byte-stable. Add a separate candidate data set and comparison invocation. Avoid rewriting the historical JSON to accommodate the new case.
2. Read `consensus/core/src/config/genesis.rs`, especially `GenesisBlock::build_genesis_transactions`. The existing Python reference also inspects Rust constants by source pattern. For the new case take raw inputs from I0 first, compute the expected bytes without reading Rust output and only then compare with the Rust report/test. Split source-shape assertions from the independent calculation so a harmless refactor is distinguishable from a byte change.
3. Use the following trace **if the existing framing is retained**. Assert the length after each append. The existing Chain ID formula is SHA-256 over the ASCII bytes of `Qaspa/{profile}/{date}`. Fill only approved tokens, without braces, newline or BOM. Test a one-byte change. Assert the two legacy inputs still reproduce their exact hashes.
4. Construct the existing unfunded payload framing. Offsets are zero-based and half-open.

| Payload range | Bytes |
|---|---|
| [0,16) | Zero blue score and zero subsidy, two little-endian u64 values |
| [16,18) | Little-endian u16 script version 1 in the existing framing |
| [18,19) | One byte with value 32 |
| [19,51) | 32 zero bytes in metadata. The genesis transaction has zero outputs |
| [51,51+L) | Approved label of L bytes including its final zero |
| [51+L,83+L) | Raw 32-byte Chain ID in digest order |

5. For the existing Testnet2 label L is 18. That gives offset 69 and payload length 101. Recalculate both for the actual label. Reject a second terminator, a missing terminator and a hex string pasted in place of raw bytes.
6. Assemble the transaction hash preimage in this order. Use LE16 version, LE64 zero input count, LE64 zero output count, LE64 zero lock time, coinbase subnetwork byte 1 and 19 zero bytes, LE64 zero gas, LE64 payload length, payload. Expect `62 + payload_len` bytes. Compute keyed BLAKE2b-256 with key `TransactionHash` for the single-leaf Merkle root. Also compute the separate `TransactionID` example. Substituting the ID as Merkle root must fail.
7. Take the verified **initial** cursor commitment from Q1. The old reference explicitly extracts `EMPTY_MUHASH`. Keep that check on old profiles and make a test that using it for the new anchor fails. A queue emptied after processing transactions is a separate Q1 case.
8. Assemble the header hash preimage with the existing zero-parent layout below. This describes bytes given to the hash function, independent of RPC serialization. Hash using keyed BLAKE2b-256 with key `BlockHash`. Compare binary bytes before formatted strings.

| Offset | Value in the existing 182-byte preimage |
|---:|---|
| 0 | LE16 genesis version, then LE64 count of parent levels equal to zero |
| 10 | 32-byte transaction Merkle root |
| 42 | 32 zero bytes for accepted-ID root |
| 74 | 32-byte initial commitment |
| 106 | LE64 timestamp then LE32 compact bits |
| 118 | LE64 nonce, LE64 DAA, LE64 blue score, LE64 zero length for zero blue work |
| 150 | 32 zero bytes for pruning point |

9. Compare the derived anchor with `GenesisBlock` and the actual genesis loaded by a clean node. Assert empty spendable UTXO set, zero inherited supply and correct first template parent and commitment. The historical v0 genesis with nonce zero is a configured anchor. Independently verify real PoW on ordinary blocks and rejection of invalid work. Do not add a genesis-mining step by assumption.
10. Recalculate the startup scenarios in `testing/fixtures/pq_startup_reference.py` and exercise `consensus/src/processes/difficulty.rs`. The Testnet2 `0x1e1bf647` at 6 MH/s is a **scenario for one shared host**. Benchmark actual aggregate work, record participating machines, gaps, minimum samples, full-window transition and recovery after a pause. Compare compact target rounding and observed template bits with the reference for the selected parameters. Do not multiply a host estimate by the number of local processes.

## I2 · Make the mapping closed in both directions

1. In `crypto/addresses/src/{lib,payment}.rs` add only the approved prefix and text encoding. Preserve discriminants 6 and 9 and old HRPs. Cover text parse/display, binary, checksum, mixed case, padding, payload shape, wrong profile and retired prefixes with independent fixtures. A valid checksum under another HRP does not authorize a payment.
2. In `consensus/core/src/network.rs` inspect prefix/type conversion, suffix parsing, default ports, serialization and display. Network type alone loses the suffix. Audit `NetworkId` conversions and `Params` construction, including the explicit Testnet suffix 2 branch. Make an unknown suffix unable to select a PQ profile. Keep non-PQ profiles on their existing path.
3. Add verified constants and constructor in `consensus/core/src/config/genesis.rs`. In `config/params.rs` extend `PqProfile`, `name`, `is_public`, `prefix`, `network_id`, `params` and inverse lookups by prefix, Chain ID and NetworkId. Define the new local policy row once. Have C1 derive the payment context and Q2 derive the state rule from that row. Check that manually inconsistent Params fail validation before use.
4. Replace use of the global admission revision at the selected `Params::network_name` boundary. Preserve exact old strings. Existing names bind admission, full Chain ID and full genesis. If retained, compare the complete string to an independently constructed expectation. Reject partial prefix matches, alternative capitalization, missing identity or trailing data.
5. Iterate every profile and verify each forward/inverse pair plus pairwise distinct names, IDs, directories, HRPs, hashes and selectors. Exercise `is_public` restrictions using actual startup arguments. Compile all exhaustive matches, including WASM and native callers in the supported build matrix. Keep unsupported signing paths explicitly unavailable.
6. Keep normal candidate startup unavailable until Q2–Q5, payment validation, identity checks and corresponding startup refusals are present together. Inject the profile in isolated tests through reviewed test-only builders meanwhile. Never wire an unfinished runtime choice to a public CLI.

## I3 · Refuse the wrong directory before the first mutation

1. In `kaspad/src/args.rs` trace declaration, defaults, configuration deserialization, clap conflicts, merged `Args::parse`, `validate_pq_network`, `network`, `pq_profile`, `data_network_name` and `with_profile_defaults`. Preserve `--pq-devnet` and `--pq-testnet`. Test a conflicting CLI/config pair in both orders and a directly constructed Args, bypassing clap.
2. In `kaspad/src/daemon.rs` enforce the same invariant in `validate_args`, `validate_startup` and `try_create_core_with_runtime`. Reject legacy network flags, raw suffix aliases, preallocation, incompatible overrides and unapproved peer defaults. A CLI-only conflict check misses programmatic starts.
3. In `kaspad/src/profile.rs` derive `identity` from the same selected profile. Preserve historical marker bytes exactly, including the final LF following `chain-id`, `genesis-hash` and `payment-version` lines. Review explicit state/format binding for the candidate with Q2. Do not append fields to a pilot marker or repair it in place.
4. Preserve `check` as a read-only operation before logging, reset or DB open. A missing marker in a nonempty PQ directory, symlink in place of the marker, size/content mismatch or legacy request against marked data must stop without mutation. For matching identity but inconsistent DB metadata, Q2 must also reject before any repair, deletion or automatic family creation. Trace the reset path separately.
5. On a fresh directory only, exercise `initialize`, exclusive creation, competing starter recheck, marker and directory sync, and a second open. Verify both daemon initialization sites. A crash with a partial marker must fail closed on the next start. Preserve failed data for inspection.
6. Coordinate with `consensus/src/consensus/factory.rs` and [Q4](Q4-recovery.md) **before** automatic staging cleanup. A matching marker is insufficient to validate an interrupted import. Determine the generation and resume status before deleting or adopting any staged state.

| Case in an isolated temporary directory | Observe before and after |
|---|---|
| Fresh, same-profile restart and concurrent creator | Exactly one valid marker, no conflicting identity, clean reopen or explicit busy failure |
| Old marker v1, current admission v2, altered genesis/chain, wrong state/DB version | Failure before destructive action even with reset and confirmation flags. Compare directory listing and content digests |
| Nonempty unmarked, truncated marker, marker symlink, unreadable marker | No marker replacement, DB creation, reset, stage deletion or first log in the refused directory |
| New binary on pilot, pilot binary on candidate | Exercise wrong-profile cases using disposable copies and the actual resolved paths. Preserve valid same-profile starts where supported |
| Matching marker, missing required family or retained half-import | Q2/Q4 refusal or verified resume. Never present incomplete state as synchronized |

## I4 · Publish observations, compare them with local expectations

1. In `kaspad/src/profile_report/effective.rs::effective_profile` replace unconditional suite, witness cap, admission, block version, state scheme, UTXO field list/codec and storage-version assumptions. Report effective settings, including real timing, resource rules and actual write format. Keep legacy output covered by snapshots. Share with `testing/fixtures/pq_profile.rs`.
2. In `profile_report.rs::executable_profile` preserve effective override reporting. Keep `kaspad/src/main.rs` early return for `--print-pq-profile` before runtime or directory creation. Capture stdout as exactly one JSON value, stderr separately and process status. Test missing selection, conflicting config and reset. Distinguish a clap parse failure from the explicit report error branch, which exits with code 2. An error must not leave usable success JSON.
3. In `rpc/service/src/service.rs` populate the selected admission value. In `rpc/core/src/model/message.rs::GetServerInfoResponse::verify_pq_identity` compare network, Chain ID, genesis, admission and incompatible capabilities before use. Derive suite and state from the known tuple where unambiguous. If insufficient, resolve the transport contract before extending fields. Never let a peer supply the expected values.
4. Check old wRPC decoders, current wRPC, JSON and actual gRPC paths in use. The existing server-info encoding revision, admission 2 and signing v1 are separate. Missing old fields must not silently qualify a candidate connection. Re-run validation on each new connection.
5. Extend `testing/integration/src/pq_identity_tests.rs::pq_p2p_identity_rejects_mismatches_before_ready_and_reconnects` beyond Devnet1. Pair true peers first. Then change one of network, chain, genesis, admission or required capability while holding unrelated fields constant. Check refusal before ready, addresses, inventory, blocks, IBD and transactions. Reconnect the valid pair and prove actual exchange. Coordinate Q5 for stream compatibility.
6. Hand the same approved manifest, independent address/genesis vectors, executable reports and both accepted and refused server-info captures to N, W and S. Record build and source hashes. Never infer support from the node printing an expected string.

## I5 · Reproducible checkpoints

These commands address existing paths. Use a fresh build of the selected source in isolation. A legacy pass checks preservation only. Run both historical and newly added named cases and check that each filter executed its intended tests.

```sh
python3 -B testing/fixtures/pq_genesis_reference.py --check-address-vectors
python3 -B testing/fixtures/pq_startup_reference.py
cargo test --locked -p kaspa-consensus-core --lib pq_
cargo test --locked -p kaspad --lib profile
cargo test --locked -p kaspa-rpc-core --lib pq_identity
cargo test --locked -p kaspa-testing-integration --lib pq_p2p_identity_rejects_mismatches_before_ready_and_reconnects
```

Use the actual binary built for the rehearsal in place of `NODE`. Run these legacy **read-only** reports from an empty scratch working directory with an isolated home. Record the exact approved candidate argv separately once allocated. Never substitute a historical flag for it.

```sh
"$NODE" --pq-devnet --print-pq-profile
"$NODE" --pq-testnet --print-pq-profile
```

**Exit evidence** includes the input sheet, independent byte traces, historical fixture comparison, two clean genesis reproductions, rejected-case before/after manifests, report versus expected tuple, first ordinary valid block, and the first invalid-work refusal. Reopen I1 on any change to genesis bytes. Reopen I2–I4 on selector, mapping, version or transport changes. Repeat every downstream check that consumed a changed digest.
