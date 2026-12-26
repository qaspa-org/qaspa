# Q5 task cards: QuHash peer synchronization

Back to the [execution index](README.md). Read [the transfer guide](../TESTNET_QUHASH_PORT.md#6-q5--network-protocol-adaptation) and [the profile contract](../TESTNET_87_QUHASH.md#3-identity-and-compatibility-contract) first.

**Status: implementation instructions, not implemented or tested evidence.** This card expands Q5 only. Q4 owns local export, verified import, checkpoints, durable installation and index reset. Q6 owns full daemon qualification. N owns peer behavior; C reviews the Q4 interface and commitment checks. Integration supplies the approved profile manifest and records actual destination SHAs.

The inspected destination is `622d3c1548cd2621ffe3a916c630d7afc36c1943`. Donor paths below mean the tree at `08c686251478ae7523ed8b6d5c994fa3eecf3c54`, not a moving branch. The read-only release tree is `e14645cb9ff99d0d01ad10f3ac5833a7791ee2ff`; the series diff starts after `045eb46a470612b87fe80cb1b0cbbd5b54763614`. Use plain SHAs and paths for donor provenance. Do not publish, tag, mention, notify or cross-link the original project. Do not change its checkout.

## Q5.0: freeze the narrow wire contract before editing Rust

**Inputs for isolated design** are Q1 byte vectors, the reviewed qualification tuple, current destination SHA and current overlapping integration changes. Q4a export is required for the real responder. Q4b install is required for the receiver and the complete join. See the [dependency table](PARALLEL.md#dependency-graph). **Output:** a reviewed table in the existing protocol contract/successor with every value below filled in. This is an existing contract review, not a new decision register item or release gate.

1. Recheck `protocol/p2p/proto/{messages,p2p}.proto`, `protocol/flows/src/{lib,flow_context}.rs`, `consensus/core/src/config/params.rs` and `protocol/p2p/src/convert/header.rs` at the implementation base. Reconcile landed fixes before applying a donor hunk.
2. Record separately the profile identity, ordinary block version, P2P negotiation rule, protobuf oneof fields, state format, header encoding, chunk limits and timeouts. Do not use any one version number as an alias for the others.
3. **Candidate for review:** support the combined queue stream plus ordered UTXO ranges first. Keep the current Qaspa proof/header transport and compressed-parent conversion. Do not import donor v10/v11, SMT, covenants or sequencing just to make v12 compile. This does not claim donor v12 interoperability.
4. Donor oneof numbers are comparison candidates only: combined request 68, split links 69, split events 70, metadata 71, byte chunk 72, queue credit 73, UTXO range 74. Local inspected oneof ends at 58; that observation is not an allocation or proof that intervening numbers are available. Audit current reservations and branches. Approve exact local numbers before generating bytes. Do not silently reserve 69/70 if split mode is omitted.
5. For that narrow candidate, explicitly mark split links/events unsupported and define their rejection; do not advertise them. If review instead requires split mode, implement and test its own byte accounting before claiming support. The combined receiver does not exercise split modes.
6. Approve one local negotiation mapping to these exact semantics. Do not simply advertise 12, accept `peer >= 12`, or reuse 9 as evidence of support. For the candidate, reject peers without the reviewed mapping before Ready and flow launch. Preserve legacy 7/8/9 behavior on existing profiles. Unknown future versions need the approved compatibility rule, not a guessed fallback.
7. Approve the candidate identity binding under P0-03/D02. Prefer deriving required state/wire behavior from the closed trusted profile tuple when sufficient; add a field only if that reviewed contract needs it. A remote network string or capability claim never selects the local accumulator.
8. Review the bounds: 120 metadata bytes, 104 link bytes, 49 event bytes, 1,048,576 raw queue bytes per nonfinal chunk, queue credit window 10, at most 1,000 UTXO rows per chunk. These donor values are proposed inputs, not newly approved Qaspa constants. Record actual protobuf envelope lengths and the separate per-frame event/memory bound from Q1/Q3.

**Stop:** if numbers, identity binding, header mapping or bounds remain undecided, submit the filled candidate table and the precise unresolved row for contract review. Continue byte fixtures and isolated tests with clearly private test constants; do not enable candidate startup, publish interoperability claims or allocate production IDs by this task card.

## Q5.1: implement message conversions and retain local transport defenses

**Edit order:** schema -> conversions -> payload classification -> envelope limits -> conversion tests. Keep node activation unavailable during this card.

| Source symbol/path | Destination action |
|---|---|
| Donor `protocol/p2p/proto/p2p.proto`: `QuHashRange`, `QuHashMetadataMessage`, `QuHashChunkMessage`, `RequestNextPruningPointQuHashChunkMessage`, `RequestPruningPointUtxoRangeMessage` | Add the reviewed supported messages to the local file. Keep request field widths and optional-message semantics explicit. |
| Donor `protocol/p2p/proto/messages.proto`: new `KaspadMessage.payload` alternatives | Add only approved alternatives with approved local numbers; preserve `response_id = 101`, `request_id = 102` and all existing fields. |
| Donor `protocol/p2p/src/convert/messages.rs`: `TryFrom<QuHashRange>`, `TryFrom<RequestPruningPointUtxoRangeMessage>` | Port conversions beside local `TryFrom<RequestPruningPointUtxoSetMessage>`. Require point and inclusive start prefix; accept omitted exclusive end only. Hash values must decode to 32 bytes. |
| `protocol/p2p/src/core/payload_type.rs` | Extend every exhaustive payload conversion/classification for supported messages. Verify each payload routes once. Do not add unrelated donor SMT alternatives. |
| Local `protocol/p2p/build.rs` | Let the existing `tonic_prost_build` generate types from `messages.proto` and imported `p2p.proto`. Do not hand-edit generated Rust or copy donor generated output. |
| Local `protocol/p2p/src/common.rs`, `core/connection_handler.rs` | If exporters need a shared max-size constant, move the existing constant without changing its value first, then use one authority in client, server and exporter. Review a size change separately against all existing messages. |

Wire request interpretation must be documented and tested:

- `QuHashRange.start_frame` is an offset counted from newest frame zero, not a local DB ordinal. `end_frame` is exclusive; zero means through the oldest frame. Reject reversed, empty nonempty-cursor or out-of-cursor ranges in the Q4 export API. An empty cursor permits `(0, 0)` and metadata only.
- UTXO range is `[start_prefix, end_prefix)` in the first 32 outpoint bytes. End omitted means through the end. Reject `start >= end`. Sender scan and receiver monotonicity must use the actual persisted key bytes from `consensus/src/model/stores/utxo_set.rs::UtxoKey::as_ref()`: txid followed by little-endian index bytes with high trailing zero bytes removed, retaining at least one index byte. Never sort by numeric index or compare a different serialization. Record hashing separately uses the full u32le index; this storage-key rule does not change Q1 record bytes.
- Keep envelope route IDs zero for these uncorrelated per-peer streams, as in donor `make_message!`. The candidate serializes requests per responder; one request must finish or terminate before the next begins. Do not accept stale credits as a new request.

**Current transport differences to preserve deliberately:** Qaspa currently sets a private **1 GiB** decoded-message limit in `connection_handler.rs`; donor shares **40 MiB** through `common.rs`. Do not blindly reduce Qaspa to 40 MiB: its proof/trusted-data path differs. Qaspa already bounds inbound handshake allocation with `hub_sender.try_reserve()`; retain it. Retain safe timestamp subtraction, bounded reject reasons and escaped WrongNetwork diagnostics. New envelope tests must include route fields if the implementation later uses nonzero IDs.

Use `prost::Message::encoded_len` on the complete `KaspadMessage`, not only a row or raw byte buffer. The queue chunk's protobuf bytes field plus oneof envelope exceed 1 MiB. For UTXOs, split on either the row cap or complete-envelope byte limit; a single oversized row fails before send. Preserve source order across byte-driven splits. The donor `utxo_chunk_message_len` assumes existing UTXO chunk oneof field 25 and blank route IDs; verify these assumptions locally rather than copying arithmetic unchecked.

**Exit proof:** exact encoded fixtures round-trip through generated types, conversion and payload classification; malformed/missing hashes fail with conversion errors; over-limit rows never reach an outgoing route. Existing header and reject-reason tests remain passing.

## Q5.2: make one registration own the new streams

**Current junctions:** `FlowContext::initialize_connection` advertises 9, accepts higher advertised values through the same v8 registration at applied 9, selects v8 at 8 and v7 at 7. `v8::register(ctx, router, protocol_version)` creates `IbdFlow` with `body_only_ibd_permitted` and `HeaderFormat`. Donor v12 delegates to `v10::register_flows(..., 12)`, whose constructor passes `use_ibd_chunks` and `supports_quhash`. Those arguments are not interchangeable.

1. Keep `v7` and the public legacy v8 registration unchanged in behavior. **Candidate internal organization:** add `protocol/flows/src/quhash/mod.rs` and `quhash/request_pruning_point_quhash.rs`; factor the shared v8 registration body into one helper that takes an explicit local pruning-sync selection. Legacy wrapper selects MuHash; candidate wrapper selects QuHash. Internal names are proposed, not protocol identifiers. Do not clone the entire registration body into a second file.
2. Extend `IbdFlow::new` with the explicit accepted sync selection while retaining `body_only_ibd_permitted` and `HeaderFormat`. Compute selection from trusted local profile plus accepted peer mapping, never from the received pruning header alone. Leave the `HeaderFormat::from` rule (`>= 9` compressed) intact for legacy profiles; record the reviewed candidate format explicitly.
3. For candidate IBD, add exactly `QuHashMetadata` and `QuHashChunk` to the existing response subscription, retaining UTXO chunk, Done and UnexpectedPruningPoint responses. The responder owns combined request, queue credit, UTXO range and UTXO credit together. Register legacy whole-UTXO request only in the legacy responder, or explicitly reject it in the candidate responder as the contract specifies.
4. Do not register `RequestNextPruningPointUtxoSetChunk` twice. Local `Router::subscribe_with_capacity` panics on duplicate payload subscriptions. Add a registration test that constructs both profile modes and observes their route ownership.
5. Keep duplicate-peer, loopback, timestamp and network checks in `initialize_connection`. `Params::network_name()` already binds PQ admission contract v2, full Chain ID and genesis at this base; preserve every legacy name byte-for-byte. Apply approved candidate identity and required-sync checks before `exchange_ready_messages()` and before launching flows. Preserve inbound and outbound symmetry.
6. A supported wire version paired with the wrong chain/genesis/admission/state contract is rejected. A correct profile name with missing sync support is rejected. A peer that claims support but sends a legacy stream is a protocol failure; never retry that stream through MuHash.

**Exit proof:** same-profile control peers reach Ready and run a request. Every negative identity/support case emits the expected refusal and closes before Ready, gossip, IBD or relay. Reconnect a valid control peer after the negative probes so a broken listener cannot pass as successful rejection.

## Q5.3: adapt the responder with bounded production and cancellation

Start from donor `RequestPruningPointQuHashFlow::{start,serve,send_quhash,send_utxos}`, `export_utxo_chunks` and its two tests. Adapt beside local `v7/request_pruning_point_utxo_set.rs`; do not transplant its legacy-only sender into candidate fallback.

1. Decode the request before starting work. Reject genesis requests, unsupported mode, malformed range and profile mismatch. Read the locally accepted pruning point/header. If the requested point is no longer current, send `UnexpectedPruningPoint` and finish that request without serving another point's bytes.
2. Use Q4 `stream_pruning_point_quhash` or `stream_pruning_point_utxo_range`; Q4 rechecks stability/point during short guarded reads. Replace donor `header.version >= BLOCK_VERSION_PQ` tests with the approved local profile and exact expected header-version checks. Qaspa ordinary blocks currently use version 1; donor 2/3 meanings are not local assignments.
3. Run blocking export work off the async executor. The donor uses a capacity-2 producer channel and an unguarded export session. Preserve bounded producer buffering and Q4's short read guards. No pruning lock or DB iterator survives a callback waiting for peer/network credit.
4. Send metadata once, then queue chunks in frame order newest to oldest. A combined frame is its 104-byte link followed by all its 49-byte events, including the authenticated skipped prefix of the boundary frame. Chunks may split links, events and frames; chunk boundaries convey no frame semantics.
5. Do not emit an empty queue chunk or a queue Done. Its authenticated total byte count is the terminator. Send up to 10 data chunks, then await queue credit only if another response exists. Exact ten-chunk completion must not wait for unused credit.
6. For a UTXO range, emit zero or more bounded nonempty row chunks, then `DonePruningPointUtxoSetChunks`. Empty ranges may be Done only. The receiver also accepts one empty terminal row chunk followed by Done for compatibility; no later row chunk is valid. Row chunk size may shrink for envelope bytes, so a short chunk is not end-of-range.
7. **Different windows:** queue credit is 10. Local `IBD_BATCH_SIZE` is **99**, used for row-chunk credit; do not replace it with 10 or confuse either with the 1,000-row cap. On a full row window, receive its credit before the next reply, including Done or UnexpectedPruningPoint. This prevents a final credit being consumed as the next request.
8. Await credits with the bounded timeout and expected payload. If point advancement follows a full queue window, the pending UnexpectedPruningPoint also respects that credit boundary. A new range/request received where a credit is expected fails the stream.
9. On timeout, send error or connection close, drop the reply receiver **before** awaiting the blocking worker. Its blocked send must wake with cancellation. Join the worker and propagate both transport and worker failures. Never detach a producer retaining a session/import lease indefinitely. Add a cancellation test with a producer blocked on the third buffered reply.

The capacity-2 producer channel alone does not bound queued network memory. Local incoming routes default to 256 messages and the outgoing network channel holds `(1 << 17) + 256` messages. At 1 MiB per queue chunk, message counts are a material byte budget. Set/review the candidate route capacity against the accepted credit window, account for metadata and terminal replies, and measure all queues together under a slow reader. Preserve router queue-full errors and shutdown behavior. Do not increase global capacities or silently change unrelated flow policy to make a test pass.

**Enforce the [frame and transport budgets](ENGINEERING.md#frame-memory-and-transport).** Acquire candidate-specific byte capacity before building or admitting the response and retain it through transport dequeue or cancellation. An arriving credit authorizes progress only within the stream protocol. It does not release bytes still queued locally. Test separately a no-credit pause and a downstream consumer that stops reading while credit is available. With the #304 wrappers use `IncomingRoute::recv` and integrate with `OutgoingRoute`. Its block-response slot alone does not cover queue transfers. Require bounded aggregate occupancy and a working next transfer after cancellation.

**Exit proof:** transport trace matches Q5.5, memory remains bounded while the peer withholds credit, pruning can advance during a paused transfer, and every failure removes the session's producer/channel resources without reporting installation success.

## Q5.4: adapt the receiver at the existing IBD junction

**Edit order:** add `protocol/flows/src/ibd/quhash.rs` and declare it in `ibd/mod.rs`; adapt only the dispatch in `ibd/flow.rs`; preserve the existing proof, timestamp, staging and catch-up logic. The donor `sync_new_smt_state` calls and v11 chunked-proof prerequisite are outside this port.

1. At the beginning of local `sync_new_utxo_set`, dispatch the trusted candidate to `sync_pruning_point_quhash`. Do this **before** `async_clear_pruning_utxo_set`. Existing legacy flow continues its current clear/import/reset/stable/notify ordering. Do not make a peer-supplied header version choose the state rule.
2. Verify dispatch coverage for all three local callers: unstable `IbdType::Sync`, `DownloadHeadersProof` after staging commit/reacquiring the session, and `PruningCatchUp` after missing trusted bodies. The staging path already validates pruning proof/history/timestamps; catch-up already calls consensus `async_intrusive_pruning_point_update`. Preserve those checks and their errors.
3. Call Q4 `open_quhash_import(pruning_point)` in blocking work. The returned import lease belongs to this exact consensus instance/point/profile. It must remain alive with its session through each write. If `queue_start()` returns an offset, request `(start_frame = offset, end_frame = 0)`; it is the count of fully verified frames, not a byte offset.
4. Expect exactly 120 metadata bytes. Call `begin_queue(metadata)` to authenticate against the accepted header before trusting counts or allocating frame memory. It returns remaining bytes. Reset transient decoder state on every new queue connection; retain only Q4's durable verified checkpoint.
5. For each chunk require exactly `min(remaining_bytes, 1_048_576)` bytes under the reviewed chunk contract, then call `append_queue` in blocking work. Decrement only validated progress. Grant queue credit on every tenth accepted chunk **only while bytes remain**. Extra/zero/short/long chunks fail. Stop queue receipt exactly at zero; no queue Done is expected.
6. For each `begin_utxo_range()` result `a..b`, request inclusive `bucket_prefix(a)` and exclusive `bucket_prefix(b)`. `bucket_prefix(k)` is 32 zero bytes with first byte `2*k`, for `0 <= k < 128`; `bucket_prefix(128)` is absent. Do not truncate 256 to zero.
7. Check row count <= 1,000 before conversion/import, preserve cross-chunk key ordering via Q4, and call `append_utxos` off the executor. Credit each 99th row chunk, including an accepted empty terminal chunk; do not reset the network window per database batch. Done triggers `end_utxo_range`, whose reconciliation must succeed before the next range.
8. Reuse local bounded-progress semantics in `streams.rs`: valid new queue bytes or nonempty validated rows can move the progress deadline; metadata, empty rows and credits cannot keep a stalled stream alive. The donor helper resets a receive timeout for each message; do not regress local protection against empty/no-progress traffic. Propagate `UnexpectedPruningPoint` immediately through the normal consensus error path.
9. Use the Q4 finish contract for install/reset/stability and call `on_pruning_point_utxoset_override()` only after confirmed success. Donor `QuHashImport::finish(self, &dyn Fn())` cannot express a failed reset; Q4 proposes `finish(self: Box<Self>, reset_indexes: &dyn Fn() -> PruningImportResult<()>) -> PruningImportResult<()>`. Treat this as an internal API proposal pending Q4 review. The final Q4 durable write owns stable=true. Do not publish readiness before reset or swallow a worker join error with `unwrap`.
10. On disconnect/timeout/point change, terminate this attempt and release its lease. Reconnect opens a fresh attempt against the accepted point, reuses only validated full-frame/bucket checkpoints and requests the first incomplete portion. Same-point retry may use another compatible peer. Changed-point retry must not splice old metadata, credits or rows into the new import.

**Q4 cutover handoff:** current proof sync calls `staging.commit()` before `sync_new_utxo_set`, promoting the verified headers/placeholder and reacquiring the active session. Keep that order so the manager's reset handlers target the importing instance. Do not import into unpromoted staging and then invoke manager reset against the old active instance. Coordinate Q4's result-bearing `StagingConsensus::commit` and manager-reset path with Q5: handle both the blocking task's join result and the inner operation result, then reacquire the new session only on success. A join success with an inner failure is not a successful promotion or reset.

**Exit proof:** both proof sync and in-place catch-up enter this path and finish with Q4's persisted-state verification; legacy tests still use MuHash. Failure leaves the old consistent state or an explicitly unstable/retryable state, never a published partial balance/template/index.

## Q5.5: create exact fixtures and state-machine tests

Keep public fixture bytes, accepted profile manifest hash and expected trace beside their generator in the existing test fixture convention. Proposed logical case IDs below are test names/labels, not protocol allocations. Bind them to source SHA and approved local field numbers; do not derive expected protobuf bytes with the same encoder being tested.

| Case | Exact input / boundary | Required assertion |
|---|---|---|
| `metadata_layout` | 48-byte head, 48-byte tail, u64le length/count/skip at offsets 96/104/112 | 120 bytes; Q1 independent expected commitment; changing each byte fails authentication. Local `next_seq` absent. |
| `combined_frame` | Link `prev_tail[48] \|\| u64le(count)[8] \|\| root[48]`, then `count * 49` event bytes | 104-byte link; newest first; retained skipped prefix checked; chunk splits inside every field reconstruct the same verified frame. |
| `queue_sizes` | Remaining 0, 1, `S-1`, `S`, `S+1`, `10*S`, `10*S+1`, with `S = 1_048_576` | 0 sends metadata only; positive final exact length; one credit only at 10*S when another byte remains; no Done; extra chunk rejected. Use a separate window unit test for synthetic byte sizes. |
| `queue_bad_chunks` | Expected S then lengths 0/1/S+1; expected final 1 then 0/2 | Reject before checkpoint advancement. Wrong metadata length 119/121 and wrong accepted commitment also fail. |
| `prefixes` | All 128 buckets, then end 128; missing point/start, 31/33-byte hashes, equal/reversed endpoints | Prefix first byte 0,2,...,254 with zero remainder; omitted end at 128; malformed required fields/ranges fail. |
| `utxo_order` | Same txid, indices 0, 65536, 256, 1, 65537, 257, 2 in that persisted-key order, split between chunks | Index suffixes are `00`, `000001`, `0001`, `01`, `010001`, `0101`, `02`. Preserve prefix keys and longer successors; numeric reordering, duplicate/unexpected row and out-of-range row fail Q4 reconciliation. Record-hash indices still contain four bytes. |
| `utxo_envelope` | Exactly 1,000 rows, 1,001 rows; one row too large; exact envelope byte limit and +1 | Sender splits count/bytes, receiver rejects >1,000, oversized row sends nothing; full `KaspadMessage.encoded_len()` <= limit. |
| `range_terminals` | No rows then Done; rows then Done; empty chunk then Done; 98 row chunks + empty terminal + Done; 99 row chunks + Done | Empty range works; credit issued/consumed at 99 before terminal reply; another chunk after empty or a new request in place of credit fails. |
| `point_move` | Point changes before metadata, mid-queue, after a full 10-chunk window, mid-range, after 99 row chunks | Expected UnexpectedPruningPoint, correct terminal-credit ordering, no success notification or mixed-point installation. |
| `retry` | Cut a link/event/frame across chunks; stop after verified frame and halfway through bucket; retry through another peer | Full-frame checkpoint survives, partial decoder discarded, initial resumed-bucket identical replay only; final stored state equals uninterrupted run. |
| `cancel` | Peer withholds credit; disconnect with producer channel full; worker fails during append or reset | Bounded timeout/progress deadline, worker joins, lease released, no stable flag/notification on failure. |

The protobuf corpus must contain a request/metadata/chunk/credit/range frame with exact oneof tag, inner field tags, length delimiters and blank route IDs. Check round-trip and independent expected hex. Include negative unsupported split requests only if their tags are defined by the approved contract; unknown local numbers must not acquire accidental semantics.

Trace these two sequences with a loopback peer, including exact message counts:

```text
Version/Verack -> identity + sync mapping accepted -> Ready
accepted pruning header/proof/history -> RequestPruningPointQuHash(point, offset, 0)
QuHashMetadata -> QuHashChunk x 10 -> queue credit -> remaining chunks
  [no extra credit when the final byte lands on the window boundary; no queue Done]
RequestPruningPointUtxoRange(point, inclusive_start, exclusive_end_or_absent)
row chunks x 99 -> UTXO credit -> remaining rows -> Done
  [Done waits for credit if the previous row chunk completed the 99-chunk window]
Q4 end-range reconciliation -> Q4 finish/reset/stable -> one override notification
```

Add the **missing-support** peer to the existing raw-peer technique in `testing/integration/src/pq_identity_tests.rs`: offer the exact candidate network identity but legacy/missing/unreviewed synchronization negotiation. Require the reviewed reason, no Ready, no gossip/IBD/relay, unchanged sink and no learned address. Separately mutate the last byte of Chain ID and genesis, admission/state contract identity, pair with Devnet1/Testnet2 and inherited Mainnet/Testnet names, and use otherwise accepted wire versions. Retain positive handshake/request/reconnect controls. A closed socket or empty peer list alone is insufficient evidence.

## Q5.6: commands, review receipt and handoff

These are commands for the future implementation checkout, **not claims that they passed here**. Package names and the existing identity test below were checked at the inspected base. The `quhash` filter becomes meaningful only after the planned tests exist: first list it and require a nonzero selected count. If the integration module adds a prefix, use the name printed by `--list`; do not accept a zero-test green run.

```sh
cargo test --locked -p kaspa-p2p-lib --lib
cargo test --locked -p kaspa-p2p-flows --lib
cargo test --locked -p kaspa-p2p-flows --lib quhash -- --list
cargo test --locked -p kaspa-p2p-flows --lib quhash
cargo test --release --locked -p kaspa-testing-integration --lib pq_identity_tests::pq_p2p_identity_rejects_mismatches_before_ready_and_reconnects -- --exact
cargo test --release --locked -p kaspa-testing-integration --lib daemon_quhash -- --list
cargo test --release --locked -p kaspa-testing-integration --lib daemon_quhash -- --test-threads=1
```

Port donor `daemon_quhash_pruning_proof_sync` and `daemon_quhash_pruning_catchup` into local `testing/integration/src/daemon_integration_tests.rs` with Qaspa profile/args and no donor SMT/config overrides. The missing-support candidate test needs its own listed command after naming it. Q6 repeats both modes across multiple pruning points, reopen, an alternate selected tip and mature reward spend; the short fixture run is not full-depth qualification.

Before handoff, review the final diff against these explicit hazards: doubled subscriptions, constructor argument swaps, loss of compressed headers, header-version-selected accumulator, legacy fallback, credits left in the request queue, producer deadlock, trusted metadata counts, stalled-stream deadline reset and readiness before index reset.

Receipt to Q6/integration: destination/build SHA; donor SHA/path disposition; approved contract and manifest hashes; exact field-number and negotiated-support table; preserved pilot fixture hashes; complete protobuf/queue fixture hashes; selected test names/counts and exits; positive/negative wire traces; both IBD-mode paths; restart/retry result; measured peak buffers and worker/lease cleanup; any test-only rules or shortened pruning depth. Mark tests not run and unresolved limits explicitly. Do not claim candidate Public Testnet readiness or Mainnet state selection from Q5 completion.
