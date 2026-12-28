# QuHash v1 for private Testnet3

QuHash commits to the ordered history of accepted UTXO changes. A header
contains a **32-byte commitment**. Two histories ending with identical live
outputs can have different commitments. A receiver needs authenticated queue
history as well as the live UTXOs to continue a chain.

## Activation and scope

The `pq-testnet-2` and private `pq-testnet-3` profiles use this format, each
from its own fresh genesis. For `pq-testnet-2` see its [fixed values](PQ_PAYMENT_V1.md#known-profile-bindings-in-the-prelaunch-candidate).
For `pq-testnet-3` the [profile and genesis](PQ_PAYMENT_87.md#profile-and-genesis)
fix Network ID `testnet-3`, Chain ID, genesis, admission revision 3 and
payment suite 2. [Params](../../consensus/core/src/config/params.rs)
validates that tuple locally before dispatch. Neither a block version,
transaction, peer message nor database row selects the commitment algorithm.
Genesis has header version 0 and no spendable output. Ordinary headers keep
version 1 and the existing `utxo_commitment` field. The other profiles,
including `pq-devnet-1`, retain MuHash.

This specification covers private qualification. There is no migration,
fallback, public activation or Mainnet selection here. The format provides
a full snapshot check. It defines no compact proof for an arbitrary UTXO,
and the internal digest width alone says nothing about the security of
the full network.

## Bytes committed by the header

Use raw bytes in the indicated order. `||` concatenates without a separator.
All integers in hash preimages are unsigned little-endian. `u64(n)` always
takes eight bytes. Hex in examples is a display convention only.

* `H(label, data)` uses unkeyed BLAKE2b with a 48-byte output and the ASCII
  label in the personalization field, padded on the right to 16 bytes with
  zeros.
* `R(data)` uses BLAKE2b with a 32-byte output and the ten ASCII bytes
  `QuHashRoot` as its key, with default personalization. This is a public
  domain label. Both functions set the output length during initialization.

See [the primitive implementation](../../crypto/quhash/src/lib.rs) and
[the root hasher](../../crypto/hashes/src/hashers.rs).

### Record and event

For a script of `s` bytes the record has `64 + s` bytes. Offsets are
half-open. [The record writer](../../consensus/core/src/quhash.rs) uses
[the existing MuHash writer](../../consensus/core/src/muhash.rs) for all
fields through the script, then writes the final byte only for QuHash.

| Offset | Bytes |
|---|---|
| 0..32 | Raw transaction ID of the creating outpoint |
| 32..36 | Full u32 output index |
| 36..44 | u64 accepting DAA score |
| 44..52 | u64 amount in atomic units |
| 52..53 | Coinbase flag, 00 for false or 01 for true |
| 53..55 | u16 script public key version |
| 55..63 | u64 script length `s` |
| 63..63+s | Exact script bytes |
| 63+s..64+s | 00, the absent optional ID tag. Qaspa has no covenant ID field |

The digest `D = H("QuHashRecord", record)` is identical for creation and
spend. Use the stored historical entry for a spend. For a new output use
the accepting block's DAA score, or the virtual DAA score when computing
virtual, with the creating transaction's coinbase flag, output amount and
script. A different acceptance score changes the record.

An event is exactly 49 bytes, `tag || D`. For both signs use the first byte
`b` of the **creating** transaction ID. The bucket is `b >> 1` in 0..127.
The tag is `(b & 0xfe) | kind` where creation is 1 and spend is 0. Every
tag byte has a meaning. The outpoint index participates in the digest.

### Frame, link and cursor

Each nonempty pending batch becomes one immutable frame. Page boundaries
start at event zero of the original frame, even after consuming a prefix.

1. Split the events in FIFO order into pages of at most 64. A page of
   `n` events hashes to `H("QuHashPage", u64(n) || events)`.
2. Combine adjacent hashes left to right with
   `H("QuHashNode", left || right)`. Carry an unpaired last hash unchanged
   to the next level. Repeat to one root. A single page is its own root.
3. Given the previous endpoint `p`, full event count `n` and frame root
   `r`, the next endpoint is `H("QuHashLinkFrame", p || u64(n) || r)`.
   No empty frame or empty page is emitted.

The head is the endpoint immediately **before** the oldest retained frame.
The tail is the endpoint **after** the newest. The header commits to
exactly the following 120 bytes, in order.

```text
metadata = head[48] || tail[48] || u64(length) || u64(frame_count) || u64(skip)
utxo_commitment = R(metadata)
```

`length` counts active events. `frame_count` includes a partially consumed
oldest frame. `skip` counts its consumed prefix and must leave at least one
active event in that frame. Summing all retained frame sizes,
including that prefix, gives `length + skip` events. Each retained frame contributes at least one active
event. An empty queue has equal endpoints and three zero counters. At
genesis both endpoints are `E = H("QuHashInit", empty)`. Draining a queue
keeps the resulting common endpoint.

The local ordinal `next_seq` is outside the preimage. The retained interval
is `[next_seq - frame_count, next_seq)`. Rebasing all ordinals consistently
leaves the commitment unchanged. Check count, offset, size and ordinal
arithmetic for overflow or underflow.

## One mergeset transition

A block commits to its accepted past relative to its selected parent.
Its own transactions are checked against that view and enter a later
acceptance calculation. The [virtual processor](../../consensus/src/pipeline/virtual_processor/utxo_validation.rs)
produces the UTXO diff and ordered events from the same accepted transactions.

1. Accumulate the selected parent coinbase first. Include no other mergeset
   coinbase. Process the selected parent's ordinary transactions, then the
   remaining mergeset blocks in ascending blue work with ascending raw
   block hash as the tie-breaker. Keep accepted transactions in block order.
2. Within each transaction, emit spends in input order, then creations in
   output order. Parallel workers concatenate consecutive ranges in order.
3. Retain outpoints until the final mergeset diff is available. Remove
   both events for each output created and spent within this mergeset.
   Keep surviving creations from the add set and spends from the remove
   set in their original order. Each surviving digest occurs at most once.
4. Read the inherited cursor, frame sequence and spend markers from the
   selected parent's history. A marker means both a creation and its later
   spend remain active. Apply the [queue algorithm](../../crypto/quhash/src/queue.rs)
   once to the complete net sequence.

```text
mark every net spend in the local overlay before processing any event
pending = []
for event in net sequence:
    append event to pending
    if event is a spend:
        repeat min(6, inherited active length) times:
            take the next inherited event from the head
            if it is a spend, discard it
            else if its digest is marked, consume its marker and discard it
            else append the unchanged creation to pending
if the inherited queue is exhausted:
    retain only creations in pending, preserving their order
if pending is nonempty:
    append it as one frame
```

Taking an event decrements length and increments skip. When skip reaches
the original frame size, advance the head over the whole frame, decrement
frame count and reset skip. Appending a frame advances the tail, adds its
size to length and increments frame count and next ordinal. Rotations
never inspect the pending batch. First consult newly marked spends, then
the inherited set. A marker added and consumed in one transition needs no
persistent write. An empty net sequence performs no queue reads. A failed
read aborts the update.

For example, with active creations `a b c d e f g h` and net spends
`-a -b`, the first six inspections discard both `a` and `b`, because both
were marked up front. The second spend inspects `g h`. Exhaustion leaves
exactly `+c +d +e +f +g +h` in one frame.

### Worked byte trace

The [frozen vectors](../../testing/fixtures/quhash_v1.json) use an example
outpoint with transaction ID `ab` repeated 32 times, index 7, accepting DAA
1,001, amount 100,000, coinbase false, script version 1 and script
`00 01 … 1f`. The record is 96 bytes. Bucket 85 gives creation tag `ab`
and spend tag `aa`. This trace isolates one record across two transitions.

| Quantity | Expected hex |
|---|---|
| Initial endpoint E | `9924dd0e4a691feed4349a68409079d9202c0f1577eb429b1067fce29cc853caa9001c28a10656d97ac466b01b8b56ec` |
| Initial commitment | `0501b8c515611cd123ba16b25872250c2c5d7259b64f7fbd4c669fffce5ed133` |
| Record digest D | `2b3e0a5fd562b2a27a75618bdbf962f524a1a1856d50bcf201cd7d6825f685a265fd1a5a5ce3519187c942d6832e8028` |
| Page root for one creation | `c53103531b1db3e85bf2dc90295e1be17d979757c282cecfdb6e5ba1bb4e9561092c5f6066a4d726e012e8bcf96b261c` |
| Endpoint T after linking the page from E | `cea959e663bb588d6a809724ff2ef42198a216e6d2609993a388852a1b4089e1e86eae329fea5c1095e29f5eb519ca84` |
| Commitment for E, T, 1, 1, 0 | `d8b1c086b5a982e78f51f09c9745743c0284b7472129062e535541def447f16e` |
| Commitment after spending that output alone, T, T, 0, 0, 0 | `6a5ff74c63f77760d309164bb6e04c437508b07695d72deca6d75cefb051c427` |

The spend consumes the only inherited creation. Exhaustion removes the
pending spend, so the final step appends no frame. Creating and spending
the same output within the **same** mergeset would instead cancel before
queue processing and preserve the initial root.

## Durable state and ownership

The node uses a fresh `qaspa-pq-testnet-3/datadir`. The
[outer profile marker](../../kaspad/src/profile.rs) binds Chain ID, genesis,
payment version 3, `state-commitment=quhash-v1` and `db-version=6`.
Management schema 6 is separate from the QuHash format. The
[factory](../../consensus/src/consensus/factory/quhash.rs) binds each
consensus directory to its management entry and requires its spend column
family on reopen. A missing or conflicting identity does not authorize
resetting or converting a database.

The [registry](../../database/src/registry.rs) assigns these one-byte
prefixes in the default RocksDB family. Ordinal keys use **big-endian**
u64 for range order. Stored unsigned counters use little-endian encoding.

| Prefix, decimal | Key suffix | Value |
|---|---|---|
| 80 | Block hash, 32 bytes | 128-byte cursor, metadata followed by u64 next_seq |
| 81 | Ordinal then 48-byte tail | Previous tail and frame root, 48 bytes each, then all 49-byte events. Count follows from value length |
| 82 | Ordinal | Active tail, 48 bytes |
| 83 | Record digest, 48 bytes | Unmatched event tag, or zero-length value for a matched pair during import |
| 84 | Empty | Import checkpoint with `QIC\x01` format tag and 32-byte checksum |
| 85 | Empty | `QVS\x01` then the local bincode virtual state with commitment variant 1 and the virtual root |
| 86 | Empty | `QDB\x01`, u64 management key, u64 creation timestamp, raw Chain ID and genesis hash, 84 bytes total |

The separate `quhash_spend_set` column family uses the 48-byte record
digest alone as key and an empty value. The virtual row for older networks
keeps its original key and bare MuHash encoding. Local row encodings are
distinct from peer messages. On stable reopen the factory checks the
selected-chain tip, sink cursor and oldest and newest frame boundaries.
Complete persisted-state reconciliation is a separate check at import
and pruning.

* **Block history.** A validated block owns its cursor, including when it
  appends no frame. Stage the optional immutable frame, cursor, UTXO diff,
  acceptance data, pruning sample and valid status in one block batch.
  Siblings may share identical frame bytes at the same ordinal and tail.
  Conflicting bytes at an existing immutable key are an error.
* **Selected chain.** Active mappings and spend markers track the sink.
  [QueueDiff](../../consensus/quhash-store/src/view.rs) overlays the common
  prefix and replacement suffix for a candidate branch. For cached
  transitions from `C || S` to `S || A`, reconstruct marker changes from
  consumed events C and the optional appended frame A. Detaching reverses
  those changes. Retain the frames needed to reattach another branch.
* **Virtual.** The virtual UTXO set advances through its own mergeset.
  Templates use its resulting root. The pending virtual frame and markers
  never advance the persisted sink queue. The [virtual commit](../../consensus/src/pipeline/virtual_processor/processor.rs)
  publishes the UTXO edits, selected-chain changes, active suffix, spend
  changes and virtual state in one batch under the write guards. Earlier
  valid block history can exist even if this separate publication fails.
* **Retention.** The [pruning processor](../../consensus/src/pipeline/pruning_processor/processor.rs)
  reconciles the pruning point with persisted frames and UTXOs. The
  retention root determines the safe ordinal for deleting frame variants
  and active mappings strictly below its first retained frame. Verify the
  cursor and boundary links first. Keep the entire partially consumed
  frame. A missing cursor or empty queue supplies no deletion boundary.
  Archival mode skips history deletion.

## Pruning-point protocol

Testnet3 checks the exact network name
`qaspa-pq-v3-<chain-id>-<genesis-hash>` with lowercase hex values and
requires P2P version **10**. This uses compressed headers and one combined
queue stream. Split link/event requests and the legacy whole-set request
are unavailable here. Historical profiles keep their existing negotiation.
See [the handshake](../../protocol/flows/src/flow_context.rs),
[message tags](../../protocol/p2p/proto/messages.proto) and
[payload fields](../../protocol/p2p/proto/p2p.proto).

A responder serves a specific non-genesis pruning point P whose header is
version 1. It checks the point, stable flag and UTXO position between local
reads. The export releases database iterators and pruning guards before
waiting for network credit. A changed point aborts the transfer. Request
and response IDs are both zero. The following numbers are protobuf oneof
field numbers. Request and credit envelopes are limited to 128 bytes.

| Tag | Message and fields |
|---|---|
| 68 | `requestPruningPointQuHash`, required hash P (1), uint64 start frame (2), uint64 exclusive end (3) |
| 71 | `quHashMetadata`, bytes (1) containing the full cursor preimage |
| 72 | `quHashChunk`, bytes (1) containing the next stream bytes |
| 73 | `requestNextPruningPointQuHashChunk`, empty credit message |
| 74 | `requestPruningPointUtxoRange`, required hash P (1), required inclusive start prefix (2), optional exclusive end prefix (3) |
| 25 | `pruningPointUtxoSetChunk`, repeated outpoint and UTXO pairs (1) |
| 33, 34 | `requestNextPruningPointUtxoSetChunk` credit and `donePruningPointUtxoSetChunks` terminal reply |
| 27 | `unexpectedPruningPoint`, abort for a changed point |

### Queue stream and bounds

Frame offsets start at zero at the **newest** retained frame. End zero
means through the oldest. Require a nonempty range within the cursor,
except that an empty queue takes `(0, 0)` and returns metadata alone.
The receiver requests from its number of verified frames to end zero.
Authenticate the 120-byte metadata against P's accepted header before
using counts. Require `frame_count <= length`, valid empty state and
checked `length + skip`. Set local `next_seq = frame_count` on import.

The [exporter](../../consensus/src/consensus/quhash_export.rs) sends frames
newest first, each as the 104-byte link preimage
`prev_tail[48] || u64(full_count) || frame_root[48]`, followed by the
original FIFO event bytes. For the complete queue the combined byte count
after metadata is `104 * frame_count + 49 * (length + skip)`. For a resumed
suffix use the remaining frame and full event counts. A chunk can split
a link or an event, or span multiple frames.

* Each queue chunk has exactly `min(1,048,576, remaining)` data bytes
  while bytes remain. A full protobuf envelope is 1,048,585 bytes.
  Grant another window after 10 chunks only if more bytes remain. The
  byte count ends the stream without a Done message.
* The [decoder](../../crypto/quhash/src/wire/decoder.rs) checks each link
  against the expected tail before accumulating its payload. Require a
  positive count within the frame limit. Leave at least one active event
  per older frame plus the oldest skip. Recompute the full page tree,
  including skipped events, before advancing to the preceding tail.
  The oldest frame must consume exactly the remaining events, exceed
  skip and lead back to the committed head.
* Use one decoder for a position with the same event cap until the frame
  completes. On error discard partial bytes, reopen the metadata and
  retry from the last durable whole-frame position, including its next
  link. Never carry partial bytes between peers.

The [full-frame bound](../../consensus/core/src/quhash.rs) follows from
the Testnet3 [payment rules](PQ_PAYMENT_87.md#consensus-and-standard-relay).
Each ordinary input costs at least `4 * (52 + 7,226)` transient mass, even
where an earlier script check is reused. The block limit permits at most
`floor(2,000,000 / 29,112) = 68` such inputs. A mergeset has at most 248
blocks. Charge each input one spend, up to six rotations and at most two
creations, plus one selected parent coinbase of at most `K + 2` outputs.
With `K = 124` this gives **151,902 events**, or 7,443,198 event bytes,
including any skipped prefix. The limit applies to each original frame.
A change to the witness, mass, admission or mergeset rules requires
rechecking this derivation.

### Ordered UTXOs and transfer limits

A hash or prefix is exactly 32 bytes. Compare outpoints by the raw
[UTXO key](../../consensus/src/model/stores/utxo_set.rs) in strictly
increasing lexicographic order across chunks. This key is the transaction
ID followed by the little-endian output index with trailing high zero
bytes removed, retaining at least one byte. Thus index 256 (`00 01`)
precedes index 1 (`01`) for the same ID. Always restore the full four
index bytes when hashing a record.

The range covers transaction IDs from the start prefix inclusive to the
end prefix exclusive. Omit the end to read to completion. Bucket `b`
starts at byte `2*b` followed by 31 zero bytes. The initial scan starts
at bucket zero. A resumed scan starts at the first incomplete bucket.
There is no row request when no live creations remain outstanding.

A row chunk carries at most 1,000 pairs and the complete encoded message
must fit in 1,048,576 bytes. Split at either limit. Reject any individual
row that cannot fit. The receiver permits an empty terminal chunk only
before Done. Credit is due after every 99 chunks, even if Done follows
immediately. The [receiver](../../protocol/flows/src/ibd/quhash.rs)
refreshes its 120-second progress deadline on accepted queue chunks and
nonempty row batches.

The [responder](../../protocol/flows/src/quhash/responder.rs) serializes
one export per peer. Its node-wide reservation permits eight concurrent
exports, each budgeting four maximum queue envelopes for production,
two buffered replies and transport dequeue. The [router](../../protocol/p2p/src/core/quhash.rs)
enforces receive phases and credits on decoded messages. Those limits
do not bound the full process footprint. The general transport retains
a separate 1 GiB decode limit. A frame under reconstruction, database
caches, scratch storage and transport allocations require separate sizing.

## Verification, resume and publication

[The importer](../../consensus/src/consensus/quhash_import.rs) owns an
exclusive lease on the unstable target, including blocking writes. The
same rules apply to proof sync and catch-up.

1. Bind the checkpoint to the instance marker, directory name, P and
   its commitment. The fixed-integer bincode body includes the binding,
   phase, position and 128 u64 bucket counts. Position records the rebased
   cursor, number of verified frames, expected next tail and remaining
   event count including the consumed prefix. The body limit is
   4,096 bytes before the appended `R(body)` checksum. The checksum
   detects local inconsistency. The accepted header anchors verification.
2. Process only the active suffix of each fully authenticated frame, going
   backwards within frames as well as across frames. For a new digest
   store its event tag and count unmatched creations by bucket. A creation
   matching a previously seen spend in that bucket closes the pair and
   restores a spend marker. Reject other repeats, mismatched buckets and
   third occurrences. A spend alone can remain active after its creation
   has left the head. It has no marker and authorizes no live UTXO.
3. Write verified frames, active mappings, import index, spend markers
   and checkpoint together in batches of up to 64 whole frames. Match each
   new live UTXO to an unmatched creation by digest and bucket. Remove
   that index entry and decrement its count in the same batch as the row
   and checkpoint. Reject passing an incomplete bucket, missing or extra
   rows and conflicting replays. Only the original resume bucket may
   replay already stored identical rows, without counting them twice.
4. Require a completed frame walk, no open range and every bucket count
   zero. Reread the persisted frames and UTXOs using a separate temporary
   index. Verify root, links, boundary, membership and complete coverage.
   During installation check exact active mapping and spend-set contents.
   During ordinary pruning those indexes describe the later sink instead.
5. Install P's cursor, copy and compare the physical UTXO stores through
   both ends, validate P's ordinary transactions and recompute virtual
   with P as sole parent. Persist `ResetPending` before resetting the
   matching consensus generation's indexes. Only after successful reset
   clear the import index and checkpoint and publish stability together.
   An interrupted reset must retry. A partially installed target remains
   unavailable for template construction.

## Provenance and repeatable checks

The source transfer spans the changes after
`045eb46a470612b87fe80cb1b0cbbd5b54763614` through
`08c686251478ae7523ed8b6d5c994fa3eecf3c54`. The latter tree fixes the
reference bytes. These are provenance identifiers, independent of the
actual build revision used for qualification.

| Donor revision | Relevant paths and local disposition |
|---|---|
| `ecc77c8bc26ea8a534b0e5a40cd3a00491a815af` | `crypto/quhash/src/`, `consensus/core/src/hashing/utxo.rs`, `consensus/core/src/quhash.rs`. Local record writer keeps the absent-ID tag and preserves MuHash bytes |
| `b8461100074791888915b556c1a55b903bf9d8c7` | `consensus/quhash-store/src/`. Local prefixes, fresh instance binding and management schema 6 |
| `09e0976bbfdb500f3d00b3a5b417b5f126728209` | `crypto/quhash/src/lib.rs`. Seven bucket bits and one sign bit in the event tag |
| `08c686251478ae7523ed8b6d5c994fa3eecf3c54` | `crypto/quhash/src/wire.rs`, `consensus/src/consensus/quhash_import.rs`, `protocol/flows/src/v12/request_pruning_point_quhash.rs`. Local combined v10 stream, bounds and publication rules |

| Frozen input | SHA-256 of the file |
|---|---|
| [QuHash v1 vectors](../../testing/fixtures/quhash_v1.json) | `dd68b44e6f3b3a1f4ae00d7efb07aa690c22b29ede0fb26a1e4b2785adb798e8` |
| [Testnet3 identity](../../testing/fixtures/pq_testnet3.json) | `0b8c0513b6878565c73d93b761b8a9a9a9b9b21dcd74b36f213e20d64b0058e8` |

From the repository root on a supported Linux x86_64 test host, compare
the independent Python results before the Rust checks. The 20 QuHash
vectors include the 67-byte donor record, the 96-byte local example,
page sizes 1, 63, 64, 65, 129 and 257 events, split frames and partial
consumption. The protobuf test `combined_wire_vectors_and_routes` checks
the message tags against fixed bytes.

```sh
git rev-parse HEAD 'HEAD^{tree}'
rustc -Vv
sha256sum Cargo.lock testing/fixtures/quhash_v1.json testing/fixtures/pq_testnet3.json
python3 -B testing/fixtures/quhash_reference.py
python3 -B testing/fixtures/pq_testnet3_reference.py --check
cargo test --locked -p kaspa-quhash --lib
cargo test --locked -p kaspa-quhash --no-default-features --features std --lib
cargo test --locked -p kaspa-consensus-core --lib quhash
cargo test --locked -p kaspa-quhash-store --lib
cargo test --locked -p kaspa-consensus --lib quhash
cargo test --locked -p kaspa-p2p-lib -p kaspa-p2p-flows --lib quhash
```

Run the abbreviated daemon cases separately in a disposable environment.
Require one passing test, zero ignored and zero failed for each exact name.

```sh
cargo test --locked --release -p kaspa-testing-integration --lib --features quhash-test-fixture \
  daemon_integration_tests::quhash::daemon_quhash_pruning_proof_sync -- --exact --nocapture
cargo test --locked --release -p kaspa-testing-integration --lib --features quhash-test-fixture \
  daemon_integration_tests::quhash::daemon_quhash_pruning_catchup -- --exact --nocapture
```

The test-only feature shortens pruning depth and changes other timing
and consensus parameters. A filtered run with zero tests proves nothing.
Record the source, binary, fixture and test output for each actual run.
Full-depth recovery, sustained operation, independent replay, wallet
spending after reopen and release qualification require separate evidence.
