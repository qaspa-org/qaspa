# Rust indexer implementation boundaries and repeatable upstream updates

**Planning-only follow-up to Draft #95.** Selected **Simply Kaspa Indexer v2.3.1-beta1/current main** at `5e7ffb7ee2f154ca9f18ff89e527440ca849bbf3`, tree `2ccdca151f54ce2654ecf4c02c4d68eec840ecaa`. This is the owner's explicitly selected newest source, superseding v2.3.0; it is a prerelease, not a qualified stable runtime. [Adaptation plan](RUST_INDEXER_ADAPTATION_PLAN.md) defines the delivery/gates/LOC; [F01–F60 preservation matrix](RUST_INDEXER_PRESERVATION_MATRIX.md) defines retained behavior; [test ledger](RUST_INDEXER_TEST_LEDGER.md) defines named regressions. This document defines where the code may change, the smallest transaction/transport seams and how to maintain the upstream-derived source. It introduces no additional product, tracker service, public launch gate, package framework, or automatic synchronization workflow. All proposals remain unimplemented. Follow [AGENTS.md](../../../AGENTS.md) and existing Services ownership.

## 1. Design decisions and scope guard

**One executable. One active writer. One database schema owner. One node RPC authority.** Reuse upstream's six existing crate families (cli, kaspad, mapping, database, indexer, signal); keep names and directory hierarchy unless a build or distribution collision proves necessary. The only fundamental changes to upstream processing are those needed for the verified Qaspa source, complete raw/accepted transactions and current projections. Do not create a new orchestrator, generic domain/event framework, per-table repository/service pairs or parallel implementations for every RPC/DB version.

| Scope class | Allowed area | Rule |
|---|---|---|
| IN — indexer source | Proposed stable path `services/indexer/rust/`, existing indexer reference/probes/tests | Import once, adapt existing Rust modules; keep Python reference until parity. Do not rename unrelated files or mass-format imported source. |
| IN — DB writer | SQLx queries/models, verified identity and cursor/coverage, accepted projection transactions | Preserve F01–F46. Qaspa SQL adapter is a narrow storage boundary, not a generic ORM or second schema. |
| IN — build/release | Existing Services Docker/Compose, live-chain and release workflows, runbook/pilot, manifest and diagnostic probes | Only changes required to launch, seal, verify, recover and test Rust writer. Retain existing topology and process ownership; no new role/installer. |
| CONDITIONAL — root build | A minimal workspace exclusion or dependency/path adjustment needed for the chosen import layout | Show exact compiler failure and smallest fix; coordinate with integration. No root toolchain/lockfile refresh or other crates rebuilt merely for style. |
| CONDITIONAL — API/SQL | Actual incompatible SQL query or approved physical-layout choice at I0 | Go API stays the same service, DTOs, errors, semantics and readiness. Existing Goose authority. No unrelated endpoint additions. Do not implement a second physical backend to compare choices. |
| CONDITIONAL — diagnostics | Existing internal counters/logs and read-only probes | Existing Go /ready remains authoritative. No new HTTP server, Swagger, metrics stack or dashboard just because upstream has one; enable a listener only for an identified existing consumer. |
| OUT | Consensus, RPC producer protocol changes, genesis/profile definitions, PoW, Wallet/custody, Bridge, #91, pool, faucet, Stage A, RBF | Report concrete producer gaps to respective owner. Do not independently change shared protocol or pull unrelated work into this migration. |
| OUT | New message broker, custom job system, plugin runtime, distributed locks, multi-writer indexing, dual production databases, live code hot-swap, new migration engine, automatic upstream deploy | Not needed for single-host derived indexer. Preserve safe restart/replay and existing maintenance window, not zero-downtime claims. |

A proposed change belongs only when it is required by an existing F-ID, resolves an evidenced incompatibility, or makes the next upstream update demonstrably smaller without modifying behavior. Record one of these reasons in the PR. Reject stylistic refactors, generalization for hypothetical consumers, feature flags for permanently excluded behavior, and speculative optimizations. If scope must expand, show the exact failing probe, a minimal alternative, extra changed LOC and owner decision before implementing it. Do not confuse a large planning ledger with a requirement to create many runtime layers.

### 1.1 Keep current work intact

At planning snapshot #55 and #84 are still open Draft, with the reference heads in the parent plan. Source research/isolated I0 probes may proceed after implementation authorization, but no competing edit on Artem's branch or product integration based on unfinished changes. Refresh the F/test ledgers from final merged trees, including #55's open schema admission and Socket.IO identity findings, and review new deltas since snapshot. Do not re-import old stacked commits after squash. One eventual implementation PR on the reconciled master; push small reviewable commits, use current repository merge policy, no forced review assignment or protection bypass. No public deployment implied.

## 2. Minimal source layout and dependency strategy

Proposed layout (not created yet):

    services/indexer/
        rust/                   # single upstream-derived workspace; stable path
            Cargo.toml
            Cargo.lock
            rust-toolchain.toml
            LICENSE
            cli/
            kaspad/
            mapping/
            database/
            indexer/
            signal/
            UPSTREAM.md         # one small source pin/update receipt
        tests/                  # existing independent Python/SQL/E2E assets
        ...                     # existing Python reference and read-only probes during transition

Prefer an isolated nested Cargo workspace because upstream already has one, with local Qaspa path crates and its own locked dependency/toolchain set. Verify with actual `cargo metadata` and build; add only a necessary root exclude if Cargo requires it. Do not duplicate the node/RPC/consensus crates from the original Kaspa upstream. Local path dependencies must resolve to the actual Qaspa workspace and compatible feature set; a dependency graph can have multiple unrelated third-party versions but must not link a second competing consensus/RPC implementation. Pin and test the actual local toolchain choice; current upstream advertises Rust 1.96 and SQLx 0.9, current root declares 1.88 minimum. No automatic root MSRV bump. If isolated workspace is not viable, evaluate a minimal root membership alternative and get shared-file review; support only one build path after I0.

Keep the upstream source once, not one vendor copy plus a modified copy, submodule plus fork, or installed dynamic plugin. A pristine imported snapshot is an ordinary Git commit; the adapted working tree replaces it in subsequent commits. Retain the exact upstream commit and tree pin even if the final PR is squash-merged. Do not require special persistent integration branches. During development import the full source tree for provenance, then remove/exclude unused runtime/packaging pieces only when needed and record dispositions. Nested upstream workflows/examples are inert reference, not active root CI or shipped operator commands. Actual release archive contains required verified binary/support files, not an upstream developer checkout. Preserve legal notices; never claim all old GPL Python source is newly MIT.

Use one installed executable name/path and one canonical invocation under existing Services launcher (name proposed `qaspa-indexer`, internal crate names need not change). Existing Python read-only probes can remain if release/preflight/tests depend on them; the writer is removed from the active runtime path only after parity and rollback proof. Avoid a prolonged two-product mode. Keep source provenance and old test meaning without a new permanent Python backend.

## 3. Exact responsibility seams

These are intended destinations within the imported structure, not new mandatory abstractions. Prefer extending existing functions with a small transaction/client argument; extract a local helper only when shared invariants otherwise duplicate. Do not invent a trait per table, DI container, message bus or additional scheduler.

| Existing upstream owner | Keep | Small required adaptation | Must not own |
|---|---|---|---|
| cli/src/cli_args.rs, indexer/src/settings.rs | Clap and existing settings | Translate actual Qaspa launch env to a single validated settings struct; reject unsupported modes before writer start | RPC trust, database mutation or automatic schema upgrade |
| kaspad/src/manager.rs | One existing RPC pool/connection mechanism | Bind identity and data to actual session/epoch and trusted configured source; verified failover | SQL/cursor, consensus policy or public node discovery |
| mapping/src/{blocks,transactions,mapper}.rs | Existing typed mapping functions | Qaspa fields, checked widths, script/version and appearance data from local RPC types | Network I/O, independent script codec, monetary acceptance |
| database/src/client.rs and query/* | SQLx connection pool and batch SQL | Single writer session/fence, explicit raw and accepted transaction units, caller-owned transaction and checked DB ranges | Consensus inference, independent scheduling, hidden auto-DDL |
| indexer/src/blocks/{fetch_blocks,process_blocks}.rs and transactions/process_transactions.rs | Fetch/batch/preparation pipeline and bounded backpressure | Coherent raw cluster and one commit, complete parent/tx appearance staging, durable acknowledgement | UTXO spending or accepting transactions |
| indexer/src/virtual_chain/{fetch_virtual_chain,process_virtual_chain,accept_transactions,add_chain_blocks,remove_chain_blocks}.rs | Existing fetch and apply loop structure | Verified ordered delta, atomic remove/add/projection/coverage/cursor unit; reuse batch helpers with caller transaction | Signing, maturity derivation, separate cursor database |
| indexer/src/{checkpoint,vars}.rs | Coordination and existing settings/metrics hooks | Current Qaspa metadata keys and one authoritative acceptance cursor; raw progress is separate | A second periodic authoritative cursor or cursor reset to tip |
| signal/src/signal_handler.rs and main.rs | Existing shutdown/tasks | Bound cancellation/drain, actual process failure and restart behavior | A second supervisor or systemd replacement |
| existing Go API, Socket.IO, Explorer | Current authority/presentation separation | Only necessary existing SQL/launch consumer adaptation | Independent money ledger, direct writes from Explorer |
| existing release bundle, pilot, preflight | Existing source/binary identity and maintenance | Seal Rust binary, schema range and single writer invocation | New installer, node/miner upgrades, public launch |

### 3.1 Transport choice: preserve deployment, not upstream defaults

Actual inspected `services/release-bundle/services.env.example` binds `KASPAD_HOST_1=127.0.0.1:16610` (gRPC); `ops.sh` uses the same node RPC, and `pilot.sh` supplies multiple same-chain gRPC sources. Compose currently uses qaspad:16110 for the indexer and has a Borsh port configuration. Local crates include `rpc/grpc/client` (kaspa-grpc-client) and `rpc/wrpc/client` (kaspa-wrpc-client). Selected beta uses wRPC/Borsh with a default resolver. Do not infer that changing transport is required just because the Rust upstream chooses wRPC.

I0 first probe the existing local typed gRPC route and actual PQ profile with a real installed-compatible node. Probe local wRPC only if already supported/available in that profile and it meaningfully preserves the upstream code with no deployment/ownership change. Select **one** production transport for this slice, not two full clients, automatic protocol negotiation or a new fallback abstraction. Default to the actual deployed route if comparable; do not expose/open another node port, alter firewall/topology or add network resolver to make a library work. If both fail, return exact local producer incompatibility to C/N; do not change consensus/RPC producer scope.

For selected transport, verify chain/profile/genesis, connection/session identity and actual data on same verified connection epoch; generation changes discard in-flight data. Local typed response with a familiar NetworkId or correct-looking address is not proof of expected chain. Preserve old endpoint classification and bounded retries (F08–F14). For V2 acceptance probe compare actual required fields and selected-chain semantics to the existing qualified V1 path on the same checkpoint; if incompatible, use the existing V1 method with the same upstream scheduling. Select one supported acceptance contract, no permanent dual schema/processor or fallback based on ambiguous error. No new upstream protocol features, covenant/compute-budget support, or public identity decision as a side effect.

### 3.2 Configuration compatibility table (inspect final consumers first)

| Input already consumed / upstream option | Qaspa behavior |
|---|---|
| SQL_URI / DATABASE_URL | Snapshot dbsession.py L11 resolves SQL_URI first, then DATABASE_URL; preserve actual final precedence (or explicit conflict refusal if required by final contract). Installed configure writes both to one DB. Do not introduce another credentials source/default; no secrets in receipts. |
| KASPAD_HOST_1..n | Preserve ordered explicit host/port list used by pilot; no external resolver/mainnet default. Additional hosts must be verified same-chain and allowed by actual deployment. |
| EXPECTED_GENESIS_HASH / ADDRESS_PROFILE | Preserve expected genesis supplied by verified release; profile/Chain ID from existing Qaspa trusted contract; do not invent a new constant/selector or use network display name alone. |
| ENABLE_UTXO_TABLE / ENABLE_ADDRESS_TX | Existing required Stage B projections; false refuses before writes. No hidden compatibility flag that marks incomplete as current. |
| ENABLE_STEALTH_INDEXING | Retain current inactive compatibility and final configured behavior; shipped Stage B sample false. No Stage A activation or new privacy protocol. |
| Existing DEBUG/LOG_LEVEL / upstream batch and poll settings | Determine actual current consumers and select one explicit bounded supported set. Keep useful upstream batch scale, cache and polling only when they preserve finite resource/flush guarantees; do not add per-table config catalog. |
| Upstream --initialize-db, --upgrade-db, --ignore-checkpoint, pruning/retention, exclude/disable required fields, ignore-self-sends/rejected filtering | Remove/reject reachable unsupported modes before any mutation. Existing Goose and verified operator reset own DDL/destructive operation. No alternate hidden runtime path, even if defaults leave it disabled. |
| Upstream --listen/base-path/Swagger | No new active HTTP listener by default; preserve only internal counters and existing diagnostic consumer, if identified. Go readiness remains sole public readiness authority. |

Do not mechanically preserve a Python option with no caller or an upstream option outside product contract. Record disposition (retained/adapted/unsupported) and one focused startup regression for supported/unsupported configurations. Existing config names and actual installed invocation are the public operator contract, not a reason to keep all historical implementation defaults.

## 4. Transaction and lifecycle boundaries — minimum concrete design

The selected beta uses `ArrayQueue` for block/transaction batches and separate raw/VCP progress. `fetch_blocks.rs` publishes block and transaction work separately; `process_transactions.rs` stages/cache before SQL completion and waits for VCP to run ahead; `checkpoint.rs` periodically saves raw progress; `process_virtual_chain.rs` removes and accepts in different calls and then separately saves its own VCP checkpoint. Keep the removal of raw-resume acceptance clearing. The raw↔VCP wait is incompatible with Qaspa's required stored prefix: remove it instead of adding scheduling layers. Reuse scheduling and batching, but do not retain these separate **durability** boundaries where they violate Qaspa. There is no need to implement a new reliable queue: durable source is the node plus existing PostgreSQL committed cursor. All in-memory work can be fetched again.

### 4.1 Raw block group

1. Fetch a bounded range from a verified source at the durable start, validate returned block hashes and required data, retain current ancestor-before-descendant ordering and all required tx/block appearances. Read actual typed RPC fields; do not default missing required data to empty/zero.
2. Prepare blocks, parents, txs, inputs/outputs, appearances and applicable compatibility rows in memory using existing upstream mapping. Parallel preparation permitted. A single logical group must carry enough block/transaction identity to correlate its pieces without a new durable staging table.
3. Acquire one SQLx transaction under existing writer exclusion/fence; insert complete group in FK-safe/order-preserving order using existing batch helpers and conflict keys. Change per-table helpers from owning independent pool commits to using caller transaction where necessary. Do not spawn independent committable writes in this unit; parallelize fetch/parse rather than violating durability.
4. Update only raw progress (not accepted cursor) in the transaction. Check actual writer ownership at commit and return success only after commit. A cached tx still adds its missing block appearance; cache is not proof of previous persistence. Keep required witness/provenance boundary (not a new archive of every distinct witness).
5. Acknowledge/clear batch and wake accepted processing **after** commit. On uncertain commit read durable state, invalidate/revalidate affected cache/queue, replay idempotently from accepted cursor. No new journal/table or exactly-once broker.
6. Low traffic and shutdown must drain a partial batch without waiting for another block. Keep a finite measured flush time and bound queue count plus aggregate bytes for large PQ witnesses. Start from existing upstream queue mechanism; introduce one simple byte/size budget only if measured workload demonstrates count bounds insufficient. No speculative per-peer QoS system.

I0/I2 compare the smallest implementation: combine the existing block and tx preparation into one existing persistence worker if this makes the transaction boundary simpler; do not add another coordinator task just to keep two independently writing workers. Preserve the fetcher and usable mapping/batch algorithms. A change to the number of tasks is allowed only to enforce atomicity or a measured resource bound; no separate generic orchestration library.

### 4.2 Accepted prefix

1. Fetch one actual selected-chain response from current durable acceptance cursor, on verified connection. Prefer a single fetch/apply loop using existing upstream functions, or the existing bounded channel with one in-flight response and confirmed commit acknowledgement if the smaller diff. Carry request start and verified epoch into apply. Do not use speculative fetch-ahead, advance on enqueue, or ignore removed-only/empty/error results. A valid stored prefix may be shorter than the response; always re-fetch from committed prefix. No independent checkpoint thread as source of truth.
2. In one READ COMMITTED SQLx transaction under current acceptance lock, re-read durable cursor and reject stale/future delta. Validate added/accepted relation, stored block+required tx presence, select bounded valid ordered prefix. Missing interior history or invalid response is a gap; trailing raw lag is not necessarily a permanent gap. Removal without an applicable new prefix does not silently partially change money.
3. Undo removed accepted effects using current Qaspa semantics; update chain flags, acceptance metadata, spend refs, UTXOs, address history and applicable stealth compatibility. Add accepted outputs, then spends including same-batch spends, exact address amounts and selected-chain flags. Keep observed block/tx rows and all appearances. Reuse SQLx set/batch operations in the same transaction; do not independently decide acceptance/maturity or derive monetary deltas from event counters.
4. Write coverage and durable `vspc_last_start_hash` with all effects. Fence commit. Only after durable success publish local progress/wake readers. On failure/unknown, inspect actual persisted cursor and replay; do not double-apply a response.
5. Existing address mapping may continue as a bounded worker using durable counters/overflow state, or be simplified within the existing batch path if equivalent behavior and readiness are proven. Do not maintain both implementations. Preserve raw mapping vs accepted address amounts; late previous output and missing-history semantics are mandatory. Keep `history_capabilities` and aggregate coverage updated under existing lock ordering; no duplicate authoritative metadata.

### 4.3 Writer fencing and schema

Use existing DB-scoped writer identity, acceptance exclusion and commit fence from the final baseline. Snapshot IDs in dbsession.py / VirtualChainProcessor.py are `WRITER_LOCK_ID=0x7161737061_00`, acceptance `0x7161737061_01`, write fence `0x7161737061_02`. They are compatibility anchors, not new design values; refresh after #55/#84. Existing pilot reset uses the writer lock. A dedicated checked-out ownership session is not a worker pool connection. Every real write (including mapper/coverage/identity) uses fence-before-commit semantics; releasing/loss of session prevents old writer committing after replacement. Preserve established DB lock order and isolation, test old/new mutual exclusion against a disposable DB. No etcd/Redis, distributed lease, file-only lock, new registry or custom transactional storage.

Use a single Rust schema-range declaration checked against final Goose migration version and release manifest (existing schema_from_source currently parses Python require_schema). Reuse existing release metadata path and verify the actual writer declaration/receipt. Do not execute an unverified artifact to discover supported schema. Runtime validates actual Goose state read-only before writing. No second schema_version authority, schema-auto-upgrade option, broad data migrations or generic version negotiation.

### 4.4 Failure and restart contract

| Observed condition | Required result | Resume boundary |
|---|---|---|
| Missing/unsupported configuration, schema or legacy binding | Explicit startup refusal/nonzero, no data mutation | Correct config/migration using existing owner; retry fresh operation |
| Same-chain source lag/outage | Bounded backoff; coverage unavailable/lag, existing committed data preserved | Reverify actual endpoint; durable cursor |
| Unknown or mismatched chain/source generation | Do not consume ambiguous response; fail closed, use another verified configured source only | Whole verified operation from durable state |
| Missing required historical block/tx | Declare incomplete/partial, preserve valid prefix, do not invent zero | Qualified archive or supported partial recovery |
| SQL failure before/after commit acknowledgement | No unsupported partial effects, no cache-as-proof, no advancing durable acceptance cursor on failed unit | Re-read committed state; idempotent replay |
| Writer lock/session lost | No further commits; worker exits or existing process stops safely, never two writers | Verified replacement obtains actual writer lock/fence |
| Graceful termination | Stop fetching, drain bounded queued complete units when safe, leave honest coverage, close sessions | Durable committed cursor; no indefinite drain |
| Abrupt process loss | Existing launcher sees actual exit; data and cursor coherent; readiness does not fabricate success | Restart same verified artifact/config, catch up from stored state |

Do not add a generalized retry/error framework or queue persistence for these cases. Use existing local client, SQLx errors and current startup/launcher states. Keep useful upstream diagnostics; distinguish retryable source failure from fatal schema/writer errors. Runtime supervision is the existing Services launcher, not a new daemon. No automatic destructive reset as a recovery action.


### 4.5 Exact checkpoint contract — do not recreate the beta's second authoritative key

| State / key | Authority, update and recovery | Prohibited interpretation |
|---|---|---|
| `history_start_hash`, `network_name`, `expected_genesis_hash`, `history_from_genesis` | Existing KeyValueStore binding; set once only for proven empty DB in one transaction, read before any writer. Validate final legacy-state rules. | Derive new genesis or change range from currently connected node on restart. |
| `raw_last_block_hash` | Last complete raw cluster's stored progress; update with raw rows. Retain as diagnostic progress. Current Python restart uses durable accepted cursor/history start. | Treat raw telemetry or last sorted block as a qualified selected-chain cursor; auto-initialize accepted cursor from this key. |
| `vspc_last_start_hash` | Sole authoritative accepted cursor; use bound history start before first accepted commit if valid. Write with removals/additions/projections/coverage/fence. | Separate periodic commit, VCP alias dual-write, response tail before partial-prefix commit, fallback to pruning/virtual tip after DB read failure. |
| Upstream in-memory Settings.block_checkpoint / vcp_checkpoint | Retain separate progress concepts, initialize from validated Qaspa state and use actual committed results; names may remain internal to reduce source delta. | Create upstream block_checkpoint/vcp_checkpoint vars as competing persisted truth. |
| RPC low_hash, fetch batch tail, response added chain tail | Only in-memory continuation; source-specific, not DB acceptance. Preserve RPC continuation order separately from ancestry-sorted insertion. Discard/rebuild from durable state after source loss/ambiguous commit. | Use order by blue work to invent next RPC continuation or skip a missed response. |
| `coverage_acceptance`, `coverage_backfill`, `coverage_address_mapping`, `index_incomplete_reason`, `history_capabilities` | Existing aggregate row lock plus per-view coverage in appropriate DB unit; raw lag and incomplete coverage remain distinguishable. | A successful raw write, process health, a VCP metric or upstream synced boolean clears all gaps. |
| `last_id_counter_inputs/outputs`, unresolved IDs/rescan boundary | One existing mapper transaction, actual monotonic committed ID ranges; no lost overflow. | Counter updated before mapping commit or clearing unresolved merely because raw cursor moved. |

The beta's split is welcome, but Qaspa already distinguishes raw progress and accepted cursor. Do not implement extra durable raw-resume state as part of this migration: replay from the existing accepted cursor is the default. A faster independently proven restart-from-raw optimization requires separate evidence that the range is complete and source continuation safe, and owner decision if it changes retained behavior. This prevents accidental startup backfill gaps and unnecessary migration metadata. The actual accepted prefix and its effects, not the cadence of progress reporting, govern availability.

### 4.6 Concrete event-order matrix (normal and recovery, source-level requirements)

| Situation | What raw worker may commit | What acceptance may commit | Next action / invariant |
|---|---|---|---|
| Fresh validated history start; first block has accepted txs | Complete raw group independent of VCP | Only stored valid prefix; exact current binding and cursor | No mutual raw/VCP wait; initial history anchor is not raw fallback for already processed DB |
| Block and tx group prepared, SQL not yet confirmed | Nothing externally announced as durable | Previously stored prefix only | Replay complete group if needed; raw ACK only after commit |
| Acceptance request from C, response additions D1,D2,D3, D1/D2 stored and D3 trailing not yet stored | Catch up independently | Apply valid stored prefix up to D2 (including corresponding removals), not D3 | Next request starts at committed D2, no data loss by advancing to returned D3 |
| Internal missing accepting block or required accepted tx | Continue only valid verified raw group | Preserve applied prefix; mark appropriate incomplete reason, no fabricated absence | Re-fetch required history; do not mark complete simply because node is synced |
| Removal-only response, no applicable addition | No acceptance deletion by raw | Preserve money/cursor and current explicit incomplete state | Retry same cursor; no empty-added skip or false ready |
| Empty successful response at verified quiet tip | Idle flush any already prepared complete group | Current empty/no-op semantics, existing aggregate coverage still applies | No artificial VCP confirmation delay or wait for a new block |
| Accepted block removed then reaccepted | Raw observation/appearance rows retained | Undo and reapply monetary effects in same valid transition transaction | Exact node/SQL outpoint and received/spent amounts, no duplicate |
| Peer changes while request is outstanding | Reject mixed-epoch group | Reject stale/unverified delta | Reverify actual source; discard uncommitted staged result and restart from DB |
| SQL failure during accepted checkpoint write | Previously committed raw group remains | Roll back whole accepted transition, or resolve ambiguity from actual committed DB | No independent cursor save or continue from metrics |
| SIGTERM / SIGKILL in low traffic | Bounded graceful complete-batch flush; abrupt stop leaves prior committed group | Final verified pass if safe; otherwise leave unapplied suffix for restart | Actual restart from durable cursor, no required fresh node block to drain |
| Ownership transfer / lost writer session | No stale writes after fence check | Same guard for accepted/mapper/coverage writes | New owner waits for in-flight fenced transaction and revalidates state |

These examples are test scenarios for existing F-IDs, not a new state-machine subsystem or separate persisted event log.

### 4.7 Narrow implementation choices inside the original source

Prefer the following minimal layout changes, subject to the I0 compile probe and actual upstream types. A helper name here is an implementation responsibility, not a mandatory new public API.

- **Composition root:** modify `indexer/src/main.rs::start_processing` and `settings.rs` to use one validated local config, selected node transport and DB binding, existing task joins. Remove excluded prune/auto-DDL/web listener wiring; keep upstream source provenance for excluded paths. No new controller/supervisor.
- **One raw persistence boundary:** reuse `KaspaBlocksFetcher::handle_blocks`, `map_block`, `map_block_parents`, `map_transaction` and existing SQLx batch helpers. The simplest candidate is one bounded raw work item containing the block and its transaction data; one existing persistence worker inserts complete batch. The existing transaction-processor module can provide preparation/batch helpers rather than an independently committing worker. If equivalent correlation of existing queues is demonstrably smaller, use it instead; choose one, no generalized join coordinator.
- **One accepted worker:** reuse `fetch_virtual_chain` and `process_virtual_chain` functions. Prefer one request/apply cycle with actual committed prefix result rather than a new acknowledgement bus. If retaining the existing channel, one outstanding request/response and a small result for actual committed cursor is sufficient; don't build fetch-ahead invalidation machinery. Remove VCP→raw wait and unsupported dynamic tip-distance control from active path.
- **One SQL transaction context:** use caller's `sqlx::Transaction<Postgres>` (or its existing executor interface) inside existing database/query modules; do not build repository trait for every table. Keep reusable SQLx batching and conflict keys, extend only needed fields, commit once at raw/accepted/mapper unit. Existing writer-session/fence helper called at each commit, no independently committing nested pool operation.
- **One mapper:** current late-prevout/counter/overflow logic is a required behavior, not necessarily a new crate. Keep one bounded pass in existing mapping/database ownership with existing aggregate coverage. If actual local V2 resolves prevouts and can eliminate delayed work, prove all existing late/partial/overflow/reorg tests and data compatibility before replacing the pass. Do not implement V2 path and a general fallback mapper as two permanent production paths.
- **One read-only diagnostics source:** actual Go /ready and current launcher probes are product authority. Keep useful existing metrics fields internally, derive applied progress after commit. No new health service, dashboard, schema API or feature flag to select old/new writer.


## 5. Physical database decision without scope creep

The user selected newer **source**, not a mandatory newer physical schema. The pinned beta retains the v2.3.0 composite-array layout and single representative transactions.block_hash; the latter alone is not an all-appearances relation. Its blocks.transaction_ids array may already preserve the relation if completeness and query equivalence are proven. Do not automatically create duplicate relations or change schema. Default A is current Goose schema, adapted upstream SQLx writer and projections. I0 performs a narrow schema/query comparison, not two full Rust writers:

| Choice | I0 work | Allowed outcome |
|---|---|---|
| A: existing schema | Compare actual fields and representative raw/accepted batch SQL using disposable DB, existing migrations and consumers; count touched upstream modules | Default implementation if compatible, no in-place migration |
| B: upstream layout plus minimal Qaspa fields | Inspect upstream schema and actual Go query consumers, estimate needed appearance/projection extensions; at most a representative isolated SQL/query spike only if it may materially reduce diff or improve bottleneck | Separate owner-reviewed choice on measured benefit and scope; not a second implementation or generic schema compatibility framework |

If A wins, do not add B support or a future-schema feature flag. If B wins, use one chosen fresh Goose-owned schema/contract, one narrow SQL query adaptation and one verified rebuild/rollback path. Do not preserve redundant upstream table + Qaspa table copies of the same fact to avoid changing a few queries; materialized UTXO/address views already required are intentional derived projections. Existing tables outside writer use (anchor/delegation/network info) remain unchanged unless actual consumer requires a narrowly agreed fix. Keep every indexed tx/block appearance; no silent field removal, schema-version alias or compatibility-view forest. Rebuild is derived index only, from verified archive, never chain or wallet reset. Old DB remains intact until qualified cutover.

## 6. Executable delivery order, explicit stops and minimal tests

This is the existing I0–I6 plan with entry/exit decisions, not new parallel work packages. No product code is part of this documentation PR. Estimates remain in parent plan; do not add this table's implementation details as a second LOC budget.

| Slice | Do in this order | Exit evidence / do not proceed if |
|---|---|---|
| I0 source intake | Reconcile final #55/#84 and actual scope. Pin pristine v2.3.1-beta1 snapshot, compile with local crates/toolchain, probe transport + V1/V2 equivalence, compare schema seams. Refresh F/test ledger. | Actual compile/contract result; one chosen build/transport/storage path; estimated changed files/LOC and provenance. If required broad producer/root/schema change, owner decision rather than parallel implementation. |
| I1 startup and RPC | Adapt existing CLI/settings/manager, schema/binding and source admission; use one verified client path. | Real local node identity, reconnect/failover, wrong-chain and legacy DB refusal with no writes; no invented configuration. |
| I2 raw ingest | Adapt existing poller/mappers/SQLx, complete transaction group and post-commit acknowledgement. | Actual PostgreSQL raw replay, duplicate appearance, PQ exact fields, low-traffic flush, crash before/after commit; no monetary side effects from raw. |
| I3 acceptance | Replace only incompatible persistence seam, retain fetch/apply structure; transaction/cursor/projection/fence. | Real DB accepted/spend/reorg/replay and lock handoff, stale response/refusal; no separate checkpoint writer. |
| I4 recovery and mapping | Keep one coverage/late-prevout mechanism; bounded source loss/restart/shutdown and incomplete history. | Existing recovery DB and oracle assertions, source identity changes, archive/partial coverage and final-batch/overflow cases. |
| I5 integration | Existing launch, Docker, sealed manifest, preflight/runbook/restore. Preserve diagnostic Python helpers as necessary, API/socket/browser contracts. | Clean install, actual Rust process, no Python production writer, schema mismatch refusal, exact current H5 on same source. |
| I6 qualification/cutover | Compare independent node + Python/Rust reference on separate DBs, benchmark same workload; installed distinct A→B real pilot, payment and recovery, independent operator/review. | All applicable F/test rows have actual evidence, no unresolved critical/high, recorded scope and measured performance; retire old writer only after accepted cutover/rollback path. |

Push small reviewable commits after coherent slices; no duplicate PR for each step. Use existing CI entrypoints and named tests from test ledger. Do not convert every Python test into an additional Rust duplicate: reuse black-box assertions, port white-box assertions that need actual Rust/SQL, retire only with explicit equivalent/N/A reason. A test merely exercising old Python is reference evidence, not a Rust PASS. Do not add broad cross-product test matrix for every option because excluded modes do not exist. Run focused tests per patch, full required integration before first production cutover; subsequent update gates below. Physical ASIC/full-depth producer/public-launch acceptance not automatically demanded by a narrow indexer source update; preserve their existing separate ownership and exercise actual archive/recovery capability relevant to the writer.


### 6.1 Detailed ordered work packages (same I0–I6 budget, no additional implementation scope)

A substep is a reviewable change/test group, not a new PR, package, tracking service or independent CI workflow. The primary F-IDs identify preservation obligations. After each coherent slice publish its exact source and relevant checks; do not mark downstream behavior PASS before it actually runs.

| Substep | Concrete changes, allowed destination | Required evidence / completion | Scope stop |
|---|---|---|---|
| I0.1 Baseline freeze | Fetch live #55/#84, compare final merged trees and intervening paths. Preserve exact reference source, final review and regression register. | Updated F/test ledger; every new relevant path/commit disposition; no unknown ownership. | If source is still changing, continue only isolated intake/probes, no competing production edit. |
| I0.2 Pristine import | Pin beta commit/tree/tag, import stable prefix once, preserve MIT/other notices and separate old GPL reference. | Imported tree matches pin before adaptations; local provenance; exact 101 paths with disposition. | No upstream write, no second source copy or rewrite of history. |
| I0.3 Build graph | Prefer nested workspace; replace upstream Rusty Kaspa dependency refs with actual local path crates; run selected toolchain metadata/tree/locked build after resolving needed deps. | Actual build diagnostics, local Qaspa source SHA, lockfile and binary identity; one selected workspace. | No broad root upgrade, duplicate consensus graph or unrelated dependency refresh. |
| I0.4 RPC probe | In isolated real controlled node, exercise current local gRPC typed API, optional existing wRPC comparison only if useful, then compare actual V1/V2 accepted set and required fields at same checkpoint. | Genesis/network/session, getBlocks, selected-chain delta, actual compact PQ bytes, IBD/error and quiet-tip result; choose one transport/API. | No new listening port, node protocol/consensus change or dual transport feature. |
| I0.5 SQL shape | Inspect final Goose schema, actual Go consumers, field types and affected v2.3 layout. Representative isolated query/write probe only if needed. | Explicit A/B decision, relation/field coverage, estimated touched files and LOC; retain one schema owner. | No second full writer or in-place production migration; schema alternative needs owner approval. |
| I0.6 Re-estimate | Map U/F/B and tests to actual selected code seams, record compilation/contract results and exclusions. | Updated single budget and chosen build/transport/storage; no silent downgrade. | Stop scope expansion, not independent useful work; report concrete incompatibility. |
| I1.1 Config and startup | Adapt existing CLI/settings/main, schema range/refusal, lock ownership and trusted binding order. | Real Postgres refused-start unchanged; valid old state/empty bind; projection flags; no hidden DDL. F01–F07. | No config framework, new migration owner or destructive init. |
| I1.2 Verified transport | Existing manager and local typed client; explicit endpoints, classification, checked anchor, epoch binding and bounded retry. | Current identity/source-loss test family against actual chosen transport; wrong/unknown/lagging distinguished. F08–F14. | Do not implement new network discovery or producer RPC. |
| I1.3 Startup cursor/coverage | Use actual Qaspa vars, validated history start before first acceptance, real sink target; raw replay starts accepted cursor. | Existing bound/legacy/partial and stationary backfill checks. F06,F07,F12,F34,F44–F46. | No raw→accepted fallback, new persisted alias or auto-reset. |
| I2.1 Field mapping | Modify upstream mapper/model/SQL bindings for exact Qaspa fields, types, canonical IDs, addresses and script versions; preserve defaults for not-yet-used fields. | Field crosswalk and real node corpus, numeric/optional field roundtrip; exact all-appearance tests. F19–F30. | No new feature from unused DB columns or Toccata data. |
| I2.2 Raw queue dependency | Reuse existing fetch/preparation and bounded queue, remove raw wait on VCP and raw acceptance clearing; one complete persistence work item/worker if simpler. | Fresh start, low traffic, full queue and no-VCP-progress raw commit; not stuck at quiet tip. F15–F18,B03,B08. | No custom scheduler or durable queue. |
| I2.3 Raw DB unit | Adapt existing SQLx helpers to caller transaction, insert full cluster, metadata and required relations; fence commit then ACK. | Duplicate/reobserve, crash before/after raw commit, all appearances and no money change; exact DB comparison. F04,F05,F17,F18,F21. | No raw acceptance writes or independent per-table commit. |
| I2.4 Flush/replay | Preserve raw progress and accepted replay anchor; idle/time/shutdown flush outside queue-pop-only branch; verified source failure invalidates staged work. | Existing idle-tail/crash/restart tests including no later block. F14,F16,F17,F51. | No separate raw resume engine, byte-budget abstraction only if measurements require simple limit. |
| I3.1 VCP request | Retain poller, one request from committed cursor, checked request start/epoch and result, no speculative tail advance. | Empty/removed-only, invalid data, stale request, prefix shorter than response, quiet tip. F31–F33,B10. | No unbounded fetch-ahead, permanent dual V1/V2 processors or dynamic delay knob. |
| I3.2 Accepted transaction | Existing accepted processor/database query ownership; validate prefix, undo/remap accepted metadata, UTXO and history/spend effects, exact coverage/cursor/fence. | Real Postgres accepted/spend/reorg/reaccept/missing-prefix oracle; failure before cursor/commit leaves coherent state. F33–F40. | No separate acceptance checkpoint write or raw replay clearing. |
| I3.3 Commit outcome | Confirm actual committed prefix, update metrics afterwards; ambiguous failure reads DB and retries verified operation. | Existing stale/replay/lock-transfer and commit-failure tests; no cursor skip or double monetary effect. F04,F05,F31,F34. | No exactly-once broker, new transaction log or coordinator. |
| I4.1 Mapping | Adapt one existing mapper/SQL pass for late prevout, range/counters and unresolved overflow; equivalent V2 simplification only with evidence. | Actual mapping overflow/partial/prehistory/unaccepted input/counter tests. F41–F43. | No duplicate mapper, new address-index platform or new history policy. |
| I4.2 Coverage/recovery | Existing vars aggregate lock, source failure status, retry and verified replay. Bound graceful shutdown and task failure propagation. | Actual real DB/source outage/replacement/restart, incomplete/unknown readiness; old committed prefix intact. F14,F44–F47,F51. | No second readiness API or independent recovery service. |
| I4.3 Review first live data | Reuse existing node/DB oracle to compare required canonical sets at same checkpoint before changing packaging. | Real controlled money/appearance/address/UTXO/reorg results; any non-parity issue traced to F-ID. | Do not declare parity from Python-only tests or synthetic ledger. |
| I5.1 Build/release seam | Replace writer artifact entry and runtime deps in existing sealed Services workflow; source/schema range, verification before execution. | Exact locked artifact/seal and native install; final schema proof. F53,F55,F57. | No new installer, cross-platform packaging expansion or node role changes. |
| I5.2 Launch and diagnostic consumers | Update actual Docker/Compose/runbook/pilot/start/restore/test command paths and only necessary read-only probes; keep Go API/Socket/Explorer. | Existing startup/error/catchup/restore and external process ownership checks exercise Rust; no Python writer in live path. F47–F55. | No second server/SDK or broad Python removal. |
| I5.3 Integration baseline | Run real Services pipeline with selected storage and existing H5 harness, correct all applicable tests/receipts. | Actual indexer binary invoked by all required paths, exact combined source/corpus/checkpoint, node/SQL/REST/socket/browser agree. | Do not re-run unrelated Core research or alter physical ASIC acceptance. |
| I6.1 Full parity/recovery | Separate disposable Python and Rust DBs plus independent node oracle, identical coverage/checkpoint, existing test register. | All relevant F/test rows classified with actual Rust evidence; preserve raw and derived semantics through crash/reorg/restore. | No second long-lived production deployment. |
| I6.2 Measured throughput | Same hardware, actual populated PQ workload and archive coverage, compare backlog/lag, CPU/RAM/DB WAL and query behavior. | Actual measured results and bottleneck; do not extrapolate empty BPS or upstream TPS. | No speculative optimization framework, no pruning/filtering to win benchmark. |
| I6.3 Installed transition | Existing verified distinct A→B Services update, backup/recovery, real pilot and node/miner continued ownership, post-update actual PQ payment. | Exact artifacts/profile/DB/cursor/process identity and independent runbook evidence; old DB/release preserved for compatible rollback. | No live code hot-swap, public launch or new process manager. |
| I6.4 Maintainability/review | One bounded real adapted-tree three-way patch exercise (or synthetic example if no appropriate new release), independent review, exact merge-candidate CI. | Source pin+delta receipt, explicit conflict disposition, affected tests, no open critical/high or unqualified behavior. | No updater bot, permanent integration branch or auto-deploy. |
| I6.5 Retire old writer | After owner-approved adoption/qualification only, remove old writer from active launch/artifact, retain required licensed probes/reference history. | One actual production executable and migration authority; no accidental second writer; tested rollback boundary. | No deletion of old data or unrelated Python sources merely for language purity. |

### 6.2 Evidence and scope accounting per commit

Use one concise implementation receipt table in the eventual PR (not a new generated tracker). Each completed slice records exact Qaspa baseline/HEAD, selected beta pin, changed upstream path and F/B IDs, new handwritten lines, changed/deleted lines, imported unchanged and generated/lockfile lines separately, actual command and test receipt. The detailed 60-row matrix and existing named-test ledger remain the single preservation reference; link rows instead of copying them into a new tracker.

Suggested columns: slice / source path(s) / reason and F-ID / actual code SHA / verification command and nonzero executed assertions / PASS, FAIL, NOT RUN / residual. No fixed LOC target per source file and no demand to modify every ADAPT row. Choose the smallest change that satisfies the contract; if local diff grows because of a real incompatible schema, transport or ownership seam, show measured evidence and explicit scope decision instead of adding more layers.

### 6.3 Acceptance boundary for newer upstream features

The five-commit beta intake is explicitly in scope; any feature merely present in the newer source remains inactive unless already part of the accepted Qaspa behavior. Keep no-acceptance-clearing and separate progress concepts. Reject auto-migration/prune, filtered history, raw→accepted fallback and independent checkpoint writes. Reuse actual typed local transport and SQLx; preserve Qaspa's stricter semantics. All 15 changed beta paths are individually classified in the preservation matrix (B01–B15). If a future upstream release implements a stronger equivalent of one local patch, remove that patch after actual parity proof; do not retain redundant compatibility code for hypothetical old versions.


## 7. Upstream source synchronization from the first import

### 7.1 One pin, one downstream delta, ordinary Git

The existing Qaspa sync tooling (`scripts/upstream-sync/README.md`, [upstream sync history](UPSTREAM_SYNC_HISTORY.md)) is for a shared-ancestor Rusty Kaspa repository comparison. This indexer is a different upstream repository embedded under a path; **do not run the root shared-ancestor sync algorithm against its unrelated history or build another elaborate inventory tool**. Reuse the decision vocabulary and existing repo review policy, not the root 397-row machinery.

Proposed `services/indexer/rust/UPSTREAM.md` is a short source provenance/update receipt maintained with actual import, not a new registry or automated service. Record:

| Field | Value / rule |
|---|---|
| Source | Plain project/repository identity, release tag (explicit prerelease here), exact commit and upstream tree object ID; initially v2.3.1-beta1 / 5e7ffb7ee2f154ca9f18ff89e527440ca849bbf3 / 2ccdca151f54ce2654ecf4c02c4d68eec840ecaa. Verify tree identity from Git at import. |
| Local source | Stable import prefix and actual adapted code subtree identity or commit preceding the receipt; pristine import commit as recorded provenance (may be squashed by normal feature PR policy). Do not require a document to contain the hash of a tree/commit that includes that very document: record code subtree excluding the receipt, or reference the already-created code commit. Final merged SHA and artifact belong to the external PR/release receipt. |
| Build | Actual selected Rust toolchain, local Qaspa source SHA, resolved lockfile identity and build command, supported RPC/storage/schema range. |
| Downstream patch summary | Small mapping of touched upstream files or groups to F-IDs and reason; link existing preservation/test ledger for detailed contract, no duplicate copy of all tests. |
| Exclusions | Deliberately unsupported runtime modes, unshipped source/packaging paths, license notices. |
| Last update receipt | Previous/current pin, local final tree/diff, PORT/ADAPT/REJECT/DEFER decision for changed/conflicting paths, actual tests/CI and artifact; append meaningful history rather than edit older evidence. |

One source tree, no hidden mutable vendor branch, no periodic clone dependency at runtime, no patch-stack framework, no submodule update service. Internal crate names and upstream formatting remain unchanged where possible. Reuse upstream functions; isolate Qaspa-only extensions in the already owning crate/module, with small explicit call sites. Do not spread identity checks through every mapper or write logic through the CLI. Imported code can remain in Git provenance even when removed from active artifact.

### 7.2 Routine upgrade procedure (manual PR, repeatable and auditable)

Triggered by a relevant stable release, dependency fix or actual need, not automatic installation. Check source releases and actual changed files when preparing an update. Future prerelease/main only with a specifically needed fix, evidence and explicit decision. The initial v2.3.1-beta1 is the owner-selected newest pinned source; do not automatically follow main after this pin. Do not publish upstream comments/PRs or notify maintainers; follow repository rules. No background bot/cron for this plan.

1. Read the last accepted UPSTREAM.md pin and the actual current Qaspa master (not an old source branch). Fetch upstream source read-only into a development checkout, resolve the selected release tag or explicitly approved source SHA to exact commit/tree. Verify expected identity and notices; do not rely on moving tags/branches without a pinned revision. Work on an ordinary scoped draft update branch/worktree, never directly on master. Confirm #55 successor/current Services ownership and clean working tree.
2. Review **old upstream -> new upstream** diff (including additions, deletions, renamed paths, manifests, features, dependency lock and migrations). Also compare **old upstream -> current adapted local subtree** to see Qaspa delta. Classify intersections before resolving them. Source tree and path prefixes are not common Git ancestry; never import whole upstream history into Qaspa root or blindly merge an unrelated branch.
3. Apply only the pinned upstream tree delta to the stable prefix with ordinary Git three-way patching (or manual resolution for overlapping paths). With old/new upstream blobs available locally, one candidate method in an isolated clean worktree is:

       git diff --binary --full-index --no-renames "$OLD_UPSTREAM_SHA" "$NEW_UPSTREAM_SHA" > "$PATCH"
       git apply --3way --index --directory=services/indexer/rust "$PATCH"

   This ordinary Git workflow has a synthetic mechanics receipt below. Recheck it on the actual imported/adapted source during I0; the synthetic result is not upstream compatibility evidence. No force, reset, auto-push or blanket ours/theirs. A conflict or excluded upstream path requires explicit review; manually resolve against existing Qaspa invariant. A nonzero apply can leave nonconflicting additions/deletions staged alongside unmerged entries: inspect the entire staged/unmerged diff, never treat a failed apply as atomic or proceed with a partially applied patch. If abandoning the attempt, discard only the disposable worktree. Validate all changed paths stay under the intended import prefix (plus separately reviewed local integration files), not merely that Git reports success. An upstream-added feature is not activated automatically. Preserve any independent local fix that arrived after previous pin. The same method works from pins after normal squash merge, because original upstream blobs are fetched read-only and the actual adapted tree remains in Qaspa.
4. Decide each changed behavior: PORT unchanged-compatible fix; ADAPT at existing seam; KEEP_QASPA when local stronger contract differs; REJECT incompatible feature/DDL/filter; DEFER not needed. Use commit/path/F-ID evidence. Do not generate a duplicate all-history register for every update. Record only new/touched paths and reasons in update PR/UPSTREAM.md. For retained local patch that upstream now satisfies, remove it only after equivalent tests prove no loss. For previous exclusion removed upstream, inspect new wiring before deleting local guard. Never count clean Git apply as correctness.
5. Re-resolve only necessary service dependencies with local Qaspa crates, verify lockfile/toolchain/provenance and actual locked build. No opportunistic whole-workspace upgrades. Check raw/accepted transaction boundary, source/session binding, all appearances, archive exclusion and schema range even if their paths appear unchanged but upstream callers/dependencies changed. Update manifest/diagnostic consumer if necessary; one runtime writer still.
6. Run relevant existing test groups (next section), inspect actual logs and receipts, independent review and exact final merge/required checks. Update pin and subtree receipt in same PR, not before candidate is accepted. No CI protection weakening, no skipped/queued result as PASS. Preserve full first-cutover evidence separately from narrower update evidence.
7. Produce sealed release through existing pipeline only after compatible artifact qualification; do not deploy on source merge. Reuse current backup/preflight/maintenance and same-schema refusal boundary. Verify exact running writer version/identity and real ready/cursor observation. If unsupported schema or partial history, refuse and keep old release/database; no silent reindex or downgrade.

### 7.3 Review classifier: smallest useful checks per upstream change

Always do the cheap common layer: pinned source diff/provenance, exact locked build, local crate/feature graph, unsupported runtime mode admission, required test gates and no unresolved material review. The following table **adds affected checks**, not a new workflow for each row. Heavy scenarios are reused, not multiplied.

| Change family in upstream or local adaptation | Qaspa contracts at risk | Minimum additional evidence |
|---|---|---|
| Formatting/docs only, no compiled/build/behavior changes | None, provenance | Confirm actual diff scope and existing required policy; no new expensive live-chain run solely for a comment |
| Cargo/toolchain/RPC client or local dependency changes | F01,F08–F14,F27,F57 | Local build, real identity/reconnect/source-generation probe, affected typed corpus/DB and integration |
| Fetch queues/cache/batches/mapping | F15–F30,F41–F43,F59 | Real raw duplicate/appearance/exact-byte/idle-tail/replay test, accepted oracle and representative load if performance changed |
| VCP/checkpoint/SQL transaction/locking | F04,F05,F31–F46 | Actual PostgreSQL atomicity, stale/reorg/replay and writer transfer; combined H5 money/restart on exact candidate |
| Schema/model/query/projection | F02,F19–F45,F47,F48,F52,F58 | Schema admission, actual API/SQL parity, archive/partial coverage, backup/restore/cutover; explicit decision for physical change |
| Shutdown/diagnostics/health | F14,F47,F51,F55 | Real source loss and bounded shutdown/restart; actual Go readiness and launcher behavior |
| Packaging/config/CI/release only | F01,F53–F56 | Affected existing clean install, seal/schema manifest, real compatible A→B and process ownership when relevant; no fake readiness |
| New upstream feature outside scope | F03,F45,F60 | Explicit exclusion, prove it does not become an active runtime path or add unsupported data; no full feature implementation |

Before distributing an update, apply existing applicable service/release requirements and evidence from the parent plan; no bypass of required checks. No need to re-run an unchanged physical ASIC/consensus research experiment as an indexer-specific check. Full old-vs-new parity baseline needed at first Rust cutover and when an affected contract changes, not a forced second production indexer for routine patch releases. Preserve previous artifact and data snapshot for real rollback, and requalify the changed seams. If update cannot be safely admitted, retain previous qualified version and record concrete unresolved gap; no artificial ahead/behind count target.

### 7.4 Separate source update, release and runtime cutover

Source synchronization is a Git PR. Release is a sealed binary built from reviewed exact source. Runtime cutover is a separate owner-authorized maintenance action via the existing Services pilot/runbook. Do not conflate Git merge with production deployment, and do not hot-load a second Rust writer. Node/miners continue on independent external node-bin; Services may have their existing short maintenance window and show stale/unavailable until ready. Preserve in-flight durable transaction semantics through graceful stop and rollback, not a zero-downtime promise.

Same compatible schema: verify candidate and actual DB/identity before stopping A; stop owned Services/indexer through existing lifecycle, observe writer released, start verified B, resume stored cursor without destructive reindex, verify actual B executable and exact node/SQL/API/socket/browser money observation. On refusal leave A usable. On start failure follow verified final #55 recovery, use old bundle only with compatible data/backup, not unsupported downgrade.

Different approved schema: prepare isolated B database from verified archive or existing supported restore path while old DB is preserved; comparison writers cannot share a DB. No dual production writer or automated replication/migration engine. Check B at same named checkpoint, then switch only existing connection/config under maintenance after verification; old DB/bundle retained until confirmed, rollback explicitly reconciles newer chain observations. Do not delete old history because new source cannot serve it.

### 7.5 Synthetic Git mechanics receipt and actual migration acceptance

**Planning smoke: PASS (synthetic, disposable repositories only).** Executed the exact proposed prefix-scoped diff/apply sequence with two unrelated local Git repositories: the target contained a single squashed import plus Qaspa-like adaptation; upstream old/new blobs were available via a local fetch. Case 1: an upstream edit on one line and an independent local edit on another were retained, upstream added/deleted files changed only inside services/indexer/rust/, and an outside sentinel file was unchanged. Case 2: an overlapping edit returned exit 1 with unresolved index stages at the prefixed file; outside sentinel remained unchanged. Both assertions passed. No production repo, network, actual upstream code, database or Rust runtime was modified or exercised. Scratch directories were removed. This verifies the Git mechanics across a squash-style snapshot, not source-level or runtime compatibility.


One bounded development exercise after first adaptation: in a disposable worktree with pristine old/new upstream objects, apply a real small subsequent upstream delta (e.g. a non-activated checkpoint/maintenance patch reviewed from later source) or a clearly synthetic benign overlapping patch if no safe stable successor exists. Check that the selected ordinary Git path identifies overlap, keeps local Qaspa invariant and makes the actual changed module/test visible. Do not promote prerelease code or create a new product test framework merely for this exercise. Record actual conflict/disposition, changed file/LOC and focused test or mark the exercise NOT RUN. No automatic merge/update/deploy. This validates maintainability procedure, not future release compatibility.

## 8. Source inventory of pinned v2.3.1-beta1

Actual source tree: 101 tracked blobs, 65 Rust files. This is a path disposition ledger for import/update review, not a requirement to edit each file. A KEEP IF USED row means leave the compatible module alone or exclude unused wiring; an ADAPT row means modify only the cited capability seam. Reference-only entries can remain in immutable history and need not be copied into an installed artifact. Inspect actual dependency closure before deletion. No new production code or upstream commit imported by this planning file.

| Upstream relative path | Planned treatment | Boundary / preservation IDs |
|---|---|---|
| `.github/workflows/binaries.yml` | REFERENCE ONLY | Upstream workflows/docker examples not active Qaspa deployment; use existing Services workflow/bundle. F53–F55 |
| `.github/workflows/docker.yml` | REFERENCE ONLY | Upstream workflows/docker examples not active Qaspa deployment; use existing Services workflow/bundle. F53–F55 |
| `.gitignore` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `.rustfmt.toml` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `Cargo.lock` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `Cargo.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `LICENSE` | KEEP EXACT | MIT notice; preserve applicable Qaspa and Python provenance separately. F57,F60 |
| `README.md` | REFERENCE + LOCAL ENTRY | Keep upstream provenance; one Qaspa support boundary and launch guide, not copied obsolete defaults. F55,F60 |
| `cli/Cargo.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `cli/build.rs` | ADAPT IF NEEDED | Keep upstream build metadata where valid; sealed Qaspa source/build receipt remains authority. F53,F57 |
| `cli/src/cli_args.rs` | ADAPT | Explicit Qaspa configuration and narrow supported flag set; reject non-scope modes. F01–F03,F45 |
| `cli/src/lib.rs` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `clippy.toml` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `database/Cargo.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `database/migrations/schema/down.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/up.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v10_to_v20.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v1_to_v2.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v20_to_v21.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v21_to_v22.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v22_to_v23.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v2_to_v3.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v3_to_v4.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v4_to_v5.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v5_to_v6.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v6_to_v7.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v7_to_v8.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v8_to_v9.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/migrations/schema/v9_to_v10.sql` | REFERENCE ONLY | Keep provenance in original snapshot/history; never execute/ship as second migrator. F02,F58 |
| `database/src/client.rs` | ADAPT | Keep SQLx pooling/retry infrastructure; schema validation, transaction ownership/fencing, no auto-DDL. F02,F04,F05,F17,F34 |
| `database/src/lib.rs` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `database/src/models/address_transaction.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/block.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/block_parent.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/mod.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/query/database_details.rs` | KEEP IF USED | Read-only diagnostics only; avoid rewriting unused model fields, no new API. F47,F59 |
| `database/src/models/query/mod.rs` | KEEP IF USED | Read-only diagnostics only; avoid rewriting unused model fields, no new API. F47,F59 |
| `database/src/models/query/table_details.rs` | KEEP IF USED | Read-only diagnostics only; avoid rewriting unused model fields, no new API. F47,F59 |
| `database/src/models/script_transaction.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/subnetwork.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/transaction.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/transaction_acceptance.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/transaction_input.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/transaction_output.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/types/blue_work.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/types/hash.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/types/mod.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/types/nonce.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/types/payload.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/models/var.rs` | ADAPT AT FIELD SEAM | Preserve upstream typed structs where possible; map required Qaspa types/keys/projections, no generic repository layer. F19–F30,F35–F45,F58 |
| `database/src/query/common.rs` | KEEP IF COMPATIBLE | Reuse existing SQL bind/batch helpers; verify actual parameter bounds. F17,F59 |
| `database/src/query/delete.rs` | ADAPT / REMOVE PRUNING PATH | Keep only used transactional reorg operations; no runtime history pruning or reset. F36,F45 |
| `database/src/query/insert.rs` | ADAPT AT SQL SEAM | Queries take caller's actual transaction where needed; preserve fields/keys and explicit errors. F17,F34–F45 |
| `database/src/query/misc.rs` | ADAPT AT SQL SEAM | Queries take caller's actual transaction where needed; preserve fields/keys and explicit errors. F17,F34–F45 |
| `database/src/query/mod.rs` | ADAPT AT SQL SEAM | Queries take caller's actual transaction where needed; preserve fields/keys and explicit errors. F17,F34–F45 |
| `database/src/query/select.rs` | ADAPT AT SQL SEAM | Queries take caller's actual transaction where needed; preserve fields/keys and explicit errors. F17,F34–F45 |
| `database/src/query/upsert.rs` | ADAPT AT SQL SEAM | Queries take caller's actual transaction where needed; preserve fields/keys and explicit errors. F17,F34–F45 |
| `docker/.gitignore` | REFERENCE ONLY | Upstream workflows/docker examples not active Qaspa deployment; use existing Services workflow/bundle. F53–F55 |
| `docker/Dockerfile` | REFERENCE ONLY | Upstream workflows/docker examples not active Qaspa deployment; use existing Services workflow/bundle. F53–F55 |
| `docker/build.sh` | REFERENCE ONLY | Upstream workflows/docker examples not active Qaspa deployment; use existing Services workflow/bundle. F53–F55 |
| `examples/light-integrator/docker-compose.yaml` | REFERENCE ONLY | Upstream workflows/docker examples not active Qaspa deployment; use existing Services workflow/bundle. F53–F55 |
| `examples/light-integrator/postgresql.conf` | REFERENCE ONLY | Upstream workflows/docker examples not active Qaspa deployment; use existing Services workflow/bundle. F53–F55 |
| `indexer/Cargo.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `indexer/src/blocks/fetch_blocks.rs` | ADAPT | Retain poller/order/batching, move durable boundary to complete raw group. F15–F21 |
| `indexer/src/blocks/mod.rs` | ADAPT | Retain poller/order/batching, move durable boundary to complete raw group. F15–F21 |
| `indexer/src/blocks/process_blocks.rs` | ADAPT | Retain poller/order/batching, move durable boundary to complete raw group. F15–F21 |
| `indexer/src/checkpoint.rs` | ADAPT | Reuse coordination only where safe; one durable accepted cursor plus raw progress and coverage. F34,F44–F46 |
| `indexer/src/lib.rs` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `indexer/src/macros.rs` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `indexer/src/main.rs` | ADAPT | One composition root, existing tasks, verified bootstrap, disable extra writer/server paths; no new orchestrator. F01–F07,F12,F14,F51 |
| `indexer/src/prune.rs` | EXCLUDE RUNTIME | No archive deletion feature in supported product; eliminate reachable call/config/dependencies. F45 |
| `indexer/src/settings.rs` | ADAPT | One composition root, existing tasks, verified bootstrap, disable extra writer/server paths; no new orchestrator. F01–F07,F12,F14,F51 |
| `indexer/src/transactions/mod.rs` | ADAPT | Preserve batching/staging; complete appearance/field mapping and late-prevout coverage. F17–F24,F41–F43 |
| `indexer/src/transactions/process_transactions.rs` | ADAPT | Preserve batching/staging; complete appearance/field mapping and late-prevout coverage. F17–F24,F41–F43 |
| `indexer/src/vars.rs` | ADAPT | Reuse coordination only where safe; one durable accepted cursor plus raw progress and coverage. F34,F44–F46 |
| `indexer/src/virtual_chain/accept_transactions.rs` | ADAPT | Verified RPC delta, one accepted transaction and cursor, existing rollback semantics. F31–F40,F46 |
| `indexer/src/virtual_chain/add_chain_blocks.rs` | ADAPT | Verified RPC delta, one accepted transaction and cursor, existing rollback semantics. F31–F40,F46 |
| `indexer/src/virtual_chain/fetch_virtual_chain.rs` | ADAPT | Verified RPC delta, one accepted transaction and cursor, existing rollback semantics. F31–F40,F46 |
| `indexer/src/virtual_chain/mod.rs` | ADAPT | Verified RPC delta, one accepted transaction and cursor, existing rollback semantics. F31–F40,F46 |
| `indexer/src/virtual_chain/process_virtual_chain.rs` | ADAPT | Verified RPC delta, one accepted transaction and cursor, existing rollback semantics. F31–F40,F46 |
| `indexer/src/virtual_chain/remove_chain_blocks.rs` | ADAPT | Verified RPC delta, one accepted transaction and cursor, existing rollback semantics. F31–F40,F46 |
| `indexer/src/web/endpoint/health.rs` | NO NEW LISTENER BY DEFAULT | Reuse internal diagnostics where needed; HTTP/router/Swagger only if existing consumer proves need. No second readiness authority. F47,F59 |
| `indexer/src/web/endpoint/metrics.rs` | NO NEW LISTENER BY DEFAULT | Reuse internal diagnostics where needed; HTTP/router/Swagger only if existing consumer proves need. No second readiness authority. F47,F59 |
| `indexer/src/web/endpoint/mod.rs` | NO NEW LISTENER BY DEFAULT | Reuse internal diagnostics where needed; HTTP/router/Swagger only if existing consumer proves need. No second readiness authority. F47,F59 |
| `indexer/src/web/mod.rs` | NO NEW LISTENER BY DEFAULT | Reuse internal diagnostics where needed; HTTP/router/Swagger only if existing consumer proves need. No second readiness authority. F47,F59 |
| `indexer/src/web/model/health.rs` | KEEP IF USED | Retain existing internally consumed metrics/state model; adjust meanings only; no new public endpoint. F47,F59 |
| `indexer/src/web/model/metrics.rs` | KEEP IF USED | Retain existing internally consumed metrics/state model; adjust meanings only; no new public endpoint. F47,F59 |
| `indexer/src/web/model/mod.rs` | KEEP IF USED | Retain existing internally consumed metrics/state model; adjust meanings only; no new public endpoint. F47,F59 |
| `indexer/src/web/web_server.rs` | NO NEW LISTENER BY DEFAULT | Reuse internal diagnostics where needed; HTTP/router/Swagger only if existing consumer proves need. No second readiness authority. F47,F59 |
| `kaspad/Cargo.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `kaspad/src/lib.rs` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `kaspad/src/manager.rs` | ADAPT | Existing client pool seam; local typed RPC and verified endpoint/session. F08–F14 |
| `mapping/Cargo.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `mapping/src/blocks.rs` | ADAPT AT FIELD SEAM | Local typed RPC and exact Qaspa field contracts; no new domain DTO hierarchy. F19–F30 |
| `mapping/src/lib.rs` | ADAPT AT FIELD SEAM | Local typed RPC and exact Qaspa field contracts; no new domain DTO hierarchy. F19–F30 |
| `mapping/src/mapper.rs` | ADAPT AT FIELD SEAM | Local typed RPC and exact Qaspa field contracts; no new domain DTO hierarchy. F19–F30 |
| `mapping/src/transactions.rs` | ADAPT AT FIELD SEAM | Local typed RPC and exact Qaspa field contracts; no new domain DTO hierarchy. F19–F30 |
| `rust-toolchain.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `signal/Cargo.toml` | ADAPT | Local Qaspa path crates, pinned isolated toolchain/lock; remove only unreachable feature deps. F57 |
| `signal/src/lib.rs` | KEEP / MINIMAL WIRING | Module exports, build/format metadata or small helpers; retain layout and style; change only affected references. F57,F60 |
| `signal/src/signal_handler.rs` | KEEP IF QUALIFIED | Use existing termination mechanism; prove bounded drain and failure propagation. F51 |

## 9. Final anti-overengineering review checklist

A reviewer should be able to answer from actual diff and tests:

- [ ] Imported source/tag/tree is pinned, original path layout preserved; no second copy, moving runtime dependency or accidental active upstream CI.
- [ ] Every local touched behavior has an F-ID/evidence or a measured compatibility reason. No unrelated formatting, renaming, generic layers, new feature flag or product expansion.
- [ ] Only one selected transport, schema writer and runtime indexer; no hidden DDL/pruning/filter or resolver route.
- [ ] One raw and one accepted transaction boundary retain correct identity, all appearances, exact PQ amounts, UTXO/address/coverage/cursor and fence. In-memory cache/queue never becomes independent durable authority.
- [ ] Final #55/#84 changes, external diagnostic consumers, SQL/Go readiness/Socket.IO/browser contracts and named regressions preserved; actual Rust exercised rather than Python-only green result.
- [ ] Source update can be reviewed as ordinary pinned three-way diff; no new update bot/registry or root shared-ancestor sync machinery. At least a bounded dry-run documented when implementation is qualified.
- [ ] Deployment uses verified existing release, actual process ownership, explicit maintenance/rollback; no public launch, chain/wallet/miner change or forced schema migration.
- [ ] LOC estimate remains an engineering budget, not a reason to discard a requirement; measure actual unchanged import, handwritten delta, lockfiles and tests separately.

**Planning review record:** inspected original v2.3.0 and selected beta trees (same 101 paths, 15 changed paths), all stable-to-beta patches and its main task wiring, SQLx client auto-schema methods, fetch/transaction queues, checkpoint and CLI/health paths; checked current Qaspa gRPC/Compose/pilot env, DB precedence/locks and existing root upstream-sync instructions. The proposed nested workspace, local transport and schema route remain subject to I0 compile/contract probes. Three-way application mechanics passed a synthetic smoke; actual source-overlap compatibility and the real adapted-worktree exercise remain NOT RUN. This document changes no executable, branch protection, upstream source, test result or deployment. See existing parent plan for accepted implementation gates and owners.
