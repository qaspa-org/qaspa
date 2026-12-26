# Q1 · Port the QuHash primitives and verify the record bytes

[Execution order](README.md) · [Pinned transfer inventory](../TESTNET_QUHASH_PORT.md) · [Next, durable storage](Q2-storage.md)

The first useful result is a **local, repeatable equality check** from input bytes to header commitment. A successful build without that equality does not release Q2 or Q3 byte-dependent work. No daemon, running network, new address or live database is needed here.

## Q1.1 · Materialize the exact source

**Inputs** are the read-only `DONOR` checkout, a separate implementation branch based on the reviewed Qaspa source and the current toolchain/lockfile. Use the tree at `08c686251478ae7523ed8b6d5c994fa3eecf3c54`. Its bucket format already includes the change at `09e0976bbfdb500f3d00b3a5b417b5f126728209`. Do not assemble the protocol from partial revisions.

1. Follow the [source intake](README.md#source-intake). Run the commands below from the Qaspa repository root. Keep the donor path out of Cargo dependencies, workspaces and published artifacts.
2. The seven files listed under `crypto/quhash` should be absent on the original Qaspa base. If the current target already contains a port, compare it with the pin and retain intentional local work. Avoid overlaying a second copy.
3. Bring over the crate sources, both test files, decoder and its tests from one tree. Preserve file notices. The paths below are read-only inspection commands. Import only the listed files through the normal reviewed patch workflow.
4. For each shared file in the inventory, read the donor delta first and apply its **behavior** to the existing Qaspa file. No command here authorizes overwriting a shared file.

```sh
QBASE=045eb46a470612b87fe80cb1b0cbbd5b54763614
QTIP=08c686251478ae7523ed8b6d5c994fa3eecf3c54
git -C "$DONOR" ls-tree -r --name-only "$QTIP" -- crypto/quhash
git -C "$DONOR" diff "$QBASE" "$QTIP" -- crypto/hashes/src/hashers.rs consensus/core/src/utxo
git -C "$DONOR" show "$QTIP:consensus/core/src/hashing/utxo.rs"
git -C "$DONOR" show "$QTIP:consensus/core/src/quhash.rs"
git grep -n -E 'MuHashExtensions|write_utxo|from_utxo' -- consensus crypto
```

| File or seam | Edit sequence | Check before continuing |
|---|---|---|
| `crypto/quhash/Cargo.toml`, workspace `Cargo.toml` | Add one member, one workspace dependency and only its required direct dependencies. Preserve the local license and package rules. | `cargo metadata --locked --no-deps --format-version 1` lists one local package after lock resolution. No path or patch points to the donor. |
| `crypto/hashes/src/hashers.rs` | Add `QuHashRoot` to the existing BLAKE2b macro invocation, with domain bytes `QuHashRoot`. Retain `QaspaPaymentKeyHash` and all previous domains. | Root uses the 32-byte keyed hasher. Check the initial cursor below before touching genesis. |
| `crypto/quhash/src/lib.rs` and `src/tests.rs` | Preserve the 48-byte type, all five personalized internal domains, fixed tag layout, page and link rules, cursor and reference tests. | Empty and nonempty byte examples below agree on serial and parallel builds. |
| `crypto/quhash/src/queue.rs` and `src/queue/tests.rs` | Keep reader contract, spend marker overlay, inspection bound, cleanup and FIFO comparison. | A failed frame read returns an error without committing an overlay. An empty delta performs no reads. |
| `crypto/quhash/src/wire.rs` and `src/wire/decoder.rs` | Keep explicit little-endian metadata, link parsing, partial input handling and position updates. | Every split point gives the same complete frame. A rejected prefix leaves the last durable position usable. |

**Compatibility traps.** At the inspected base `crypto/hashes/Cargo.toml` has no `std` feature. The donor requests `kaspa-hashes/std` in its crate manifest. Adapt this feature edge to the local dependency, never promise a newly supported no-std target. Keep Rayon optional at the primitive boundary. Verify `zerocopy` derive features, `hashbrown` set semantics and serialization of 48-byte values. Use workspace dependency versions compatible with Qaspa's supported compiler, checking the lock diff for unrelated changes. Test both existing workspace targets and the new crate under the project's compiler policy. If the declared floor cannot compile `strict_add/sub` or donor test-only `Cell::update`, use checked operations preserving the local failure contract and a test-only equivalent, or escalate a real compiler-floor change. Never substitute wrapping arithmetic.

## Q1.2 · Define the record boundary before wiring consensus

The donor's tagged `None` encoding is the proposed reviewed adapter. The tag is a **format decision**, not an existing Qaspa field. Confirm it in the candidate protocol specification before publishing immutable vectors. This section shows the exact candidate being compared.

1. Open `consensus/core/src/muhash.rs::write_utxo`. Factor or reuse its byte writer for the shared fields, retaining the MuHash entry point and tests. Keep the old digest free of extra bytes. Register the shared writer in `consensus/core/src/hashing/mod.rs` only if extracted.
2. In `consensus/core/src/quhash.rs::hash_utxo` use `RecordHasher` and append the single absent-field tag byte after the shared fields. No optional ID is read from a Qaspa transaction. Reuse the donor's `None` vector. Do not add a covenant field, mutate `tx.rs` or use an all-zero 32-byte ID as a replacement for absence.
3. In `consensus/core/src/utxo/accumulator.rs` adapt `add_transaction` to Qaspa's four-argument `UtxoEntry::new`. Inputs use populated historical entries. Creations use the accepting DAA, actual coinbase flag, value and locked script bytes. A changed inclusion DAA changes the record. Derive event tags from the **creating** outpoint transaction ID in both directions.
4. Preserve `MuHashExtensions` call sites or migrate them deliberately. Do not import two traits providing the same method at a call site without explicit qualification. Record consumers of `from_utxo`, `from_transaction`, `add_transaction` and `add_utxo`. Check consensus, benches, the legacy import path and existing test helpers. Wire `utxo/mod.rs`, `lib.rs` and only the needed package dependencies.
5. Keep `HashedEvent` with its outpoint until the final mergeset diff exists. Use the donor's stable `net_events` logic. The test setup must supply the same accepted transactions to the diff and event producers. Check that a creation spent in the same mergeset generates neither net event. The consumer is [Q3](Q3-virtual.md).

### Record worksheet

Half-open byte offsets refer to this proposed record only. These bytes are not a database key, RPC encoding, witness or transaction preimage.

| Offset | Contents | Example |
|---|---|---|
| 0..32 | Raw creating transaction ID | 32 copies of `ab` |
| 32..36 | Full output index, little-endian u32 | `07 00 00 00` |
| 36..44 | Accepting DAA, little-endian u64 | 1,001 |
| 44..52 | Atomic amount, little-endian u64 | 100,000 |
| 52..53 | Coinbase byte | `00` |
| 53..55 | Script version, little-endian u16 | 1, illustrative |
| 55..63 | Script byte length, little-endian u64 | 32 |
| 63..95 | Script bytes | `00 01 ... 1f` |
| 95..96 | Candidate absent-field tag | `00` |

First compare the **actual donor** test in `consensus/core/src/hashing/utxo.rs`. Its absent-ID example uses `11` repeated 32 times, index `0x12345678`, DAA `0x0102030405060708`, amount 123456789, coinbase true, script version 0, script `51 21 ac`. Length is 67 bytes with the tag. The digest is `ea9ac9047c1864439840d236cd2dbd2a69ef7d280cd9601a7ab661303fca6bd1954ba2e087a7bd997665ffdaa82fbb53`. The example tests serialization only.

### Worked single-creation and drain trace

For this worksheet define `H(label, bytes)` as BLAKE2b with digest length 48 and that ASCII personalization. Define `R(bytes)` as BLAKE2b with digest length 32 and **key** `QuHashRoot`. Use unmodified digest bytes between operations, never ASCII hex. All lengths below are little-endian u64. This is a reference example for implementation tests, not an allocation of a new live output type.

| Step | Calculation | Expected hex |
|---|---|---|
| Start | `E = H(QuHashInit, empty)` | `9924dd0e4a691feed4349a68409079d9202c0f1577eb429b1067fce29cc853caa9001c28a10656d97ac466b01b8b56ec` |
| Empty header field | `R(E ‖ E ‖ 0 ‖ 0 ‖ 0)` | `0501b8c515611cd123ba16b25872250c2c5d7259b64f7fbd4c669fffce5ed133` |
| Record | `D = H(QuHashRecord, worksheet bytes)` | `2b3e0a5fd562b2a27a75618bdbf962f524a1a1856d50bcf201cd7d6825f685a265fd1a5a5ce3519187c942d6832e8028` |
| One event | Bucket 85, create tag `ab`, spend tag `aa`. `P = H(QuHashPage, 1 ‖ ab ‖ D)` | `c53103531b1db3e85bf2dc90295e1be17d979757c282cecfdb6e5ba1bb4e9561092c5f6066a4d726e012e8bcf96b261c` |
| Link | `T = H(QuHashLinkFrame, E ‖ 1 ‖ P)` | `cea959e663bb588d6a809724ff2ef42198a216e6d2609993a388852a1b4089e1e86eae329fea5c1095e29f5eb519ca84` |
| After creation | `R(E ‖ T ‖ 1 ‖ 1 ‖ 0)` | `d8b1c086b5a982e78f51f09c9745743c0284b7472129062e535541def447f16e` |
| Next mergeset spends that output alone | The creation reaches the head. Its marker cancels. The exhausted-parent cleanup drops the pending spend. No new frame. `R(T ‖ T ‖ 0 ‖ 0 ‖ 0)` | `6a5ff74c63f77760d309164bb6e04c437508b07695d72deca6d75cefb051c427` |

The drained queue is empty **with a different endpoint**. Reinitializing it to the genesis hash loses history. If creation and spend happen within a single mergeset starting from empty, filter the pair before `Queue::apply`. That distinct fixture ends with the initial root. This trace ignores unrelated events such as coinbase and is not a complete block.

**Independent verification recipe.** Construct the preimage without calling the Rust writer. For the example above concatenate the 32 ID bytes, `struct.pack("<IQQBH", 7, 1001, 100000, 0, 1)`, `struct.pack("<Q", 32)`, `bytes(range(32))` and one zero byte. Use standard library `hashlib.blake2b` with explicit `digest_size` and either `person` or `key` as stated. Compare after each row, including the full serialized bytes before hashing. A disagreement must be traced to its first different field. Do not regenerate expected values from the production code to silence a mismatch.

## Q1.3 · Exercise the complete queue contract

- **Ordinal isolation.** For a cursor inspect `head_hash, tail_hash, length, frame_count, skip`. Rebase `next_seq` consistently and verify the same commitment and same next logical update. Do not compare local ordinals across imported databases. The first active ordinal is `next_seq - frame_count`.
- **Page boundaries.** Compare the serial and parallel implementations with a bottom-up reference. Build pages of 64 events, hash each with its own count, combine adjacent pairs in order with `QuHashNode` and carry an odd last digest unchanged. No frame for zero events. The donor's `frame_vectors` uses synthetic event bytes. Check 1, 64, 65, 129 and 257 events plus 63 at the boundary. A single 129-event frame and two frames of 64 then 65 must produce distinct endpoints as in `frame_link_and_cursor_commitment_vectors`.
- **Overlay.** Mark all net spends up front, then process in input order. For each spend inspect at most six inherited events, consuming a previously marked creation or rotating a still-live one. Preserve the order of pending events. If the inherited queue reaches zero retain pending creations only. Do not rotate entries appended during this update. Verify `earlier_inspection_consumes_a_later_spend_marker` and `exhausted_parent_drops_spends_and_preserves_creation_order`.
- **Read failure.** Use `missing_second_frame_aborts_the_update`. Expect no committed advance. Retry from the unchanged parent with a working reader. Compare the result to uninterrupted execution. An empty diff leaves the cursor unchanged with zero reader calls.
- **Wire boundary.** Use `cursor_and_link_preimages`, `every_split_and_restart` and `bad_event_in_skipped_prefix_does_not_advance`. The decoder buffers a partial frame but advances `Position` only after successful verification. Recreate the decoder after an error. Pass only completed verified frames to [Q4](Q4-recovery.md). An import of a retained prefix checks the full original frame.

## Q1.4 · Prove the handoff

After the port exists, from the target root, first list tests and then execute them. A package, filter or feature missing from the final tree is a command to reconcile, never a pass.

```sh
cargo metadata --locked --no-deps --format-version 1
cargo test --locked -p kaspa-quhash --lib -- --list
cargo test --locked -p kaspa-quhash --lib
cargo test --locked -p kaspa-quhash --no-default-features --features std --lib
cargo test --locked -p kaspa-consensus-core --lib test_utxo_hashing
cargo test --locked -p kaspa-consensus-core --lib quhash
cargo test --locked -p kaspa-hashes --lib
```

Deliver the reviewed record table, donor and independent expected bytes, compiler/features, exact test names and counts, state format disposition, and a diff of all deviations from the donor primitives. Show the legacy genesis and MuHash checks separately. Q2 can consume the cursor, frame, reader and spend-diff interfaces. Q3 needs the record/ordering decision. Identity construction needs the empty root only. If the candidate encoding changes, replace only the candidate worksheet and dependent results, preserve immutable donor and old profile vectors.
