# S — Services consumers, bundle and H5 adaptation

Return to the [execution index](README.md). These cards refine the Services slice of
[the consumer map](../TESTNET_87_CONSUMERS.md#4-rpc-rust-indexer-and-services).
Source inventory: `622d3c154`; recheck the actual implementation base before editing.
This is an implementation roadmap, not a successful run or launch authorization.
S owns consumer compatibility and local harness changes. Core owns profile/genesis,
RPC producers, signatures and QuHash; W owns custody/H4; integration owns final H5
execution, archive/operator qualification and preparation of the decision. The product owner authorizes release.

## S0 — Bind the assignment and freeze inputs

**Entry:** approved candidate contract and producer handoff from the execution index.
Read repository `AGENTS.md`, current `STATUS.md`, Phase 3, decision/open/risk registers,
launch checklist and research index before implementation; reconcile active Services heads.
Do not choose a candidate identifier, HRP, suite number, admission number or new RPC field.
Do not repoint `pq-devnet-1`/`pq-testnet-2`, their fixtures, databases or installed homes.
Keep all publication in Qaspa; use plain SHA/path provenance and no upstream links or mentions.

1. Record implementation base SHA/tree, producer source SHA, fixture revision/digests,
   node/wallet report digests, dependency lock digests and assigned file ownership.
2. Obtain the trusted manifest with exact profile name, node selector argv, network name,
   Chain ID, genesis, canonical address/output binding, payment suite, admission revision,
   state format, node data directory and actual maturity. Read expected values locally.
   An RPC response supplies observed values only; it cannot authorize a new profile.
3. Obtain independent public address vectors and real signed transaction fixtures:
   payout/reward, recipient/change, later spend, payload bytes, txid, full transaction hash,
   signed witness bytes, integer input/output/fee amounts and expected acceptance references.
   Obtain absent/unknown/wrong identity, wrong address type/version/padding/checksum cases.
4. Reuse the common fixture contract from the index. For each language, keep expected
   canonical address, commitment bytes, profile and rejection code literal in the fixture;
   never derive expected values by calling that language's decoder under test.
5. Preserve old vector digests and record them again after the patch. If a producer value
   is missing, mark that dependent card blocked and continue source-neutral tests only.
   Return producer defects to their owner instead of creating a competing implementation.

**Working evidence layout:** under a new task-owned artifact directory, retain
`inputs.json`, `checks/`, `checkpoints/`, `browser/` and `failures/`.
These are local test artifacts, not new protocol schemas or release gates.
`inputs.json` records source SHA/tree, trusted profile tuple, producer/fixture/report
paths and SHA-256 values, tool versions and binary SHA-256 values. Exclude credentials.
Each `checkpoints/<name>.json` records source/profile/fixture digest, node sink/hash/DAA,
index cursor/history start/coverage, txid/full hash, payload/witness digest and length,
recipient/change/reward outpoints, decimal sompi amounts, expected versus observed
acceptance/reversal, and node/SQL/REST/socket/browser comparison outcomes.
Keep captured raw public RPC/REST responses beside the comparison, with timestamp and endpoint label.
Do not put live wallet files, seeds, words, private keys, encrypted backups or database URLs
in shared artifacts. W retains private recovery material; S consumes its public receipt.

## S1 — Closed profile mapping and Rust writer identity

**Files:** `services/indexer/rust/kaspad/src/{profile,manager}.rs`,
`indexer/src/{settings,main,vars}.rs` beneath that workspace, plus focused tests.
**Entry:** S0 trusted tuple and Core's canonical `PqProfile`/RPC verifier available.

1. In `TrustedProfile::from_name`, extend the current `[Devnet1, Testnet2]` enumeration
   with only the actual producer variant. Continue deriving Chain ID/genesis from
   `profile.params()`; preserve old name-to-identity mappings and unknown-name rejection.
2. Update `QaspaConfig::from_env` supported-profile diagnostics/tests. Configuration is
   environment-only: `SQL_URI` wins over `DATABASE_URL`; node hosts are contiguous
   `KASPAD_HOST_1..N` in `host:port` form; `ADDRESS_PROFILE` and trusted
   `EXPECTED_GENESIS_HASH` must agree. A gap ends the host list. No `--network`,
   `--rpc-url`, `--database-url`, `--initialize-db` or cursor-override flag exists.
3. Keep `ENABLE_UTXO_TABLE`/`ENABLE_ADDRESS_TX` enabled and
   `ENABLE_STEALTH_INDEXING=false`; no stealth compatibility writer or second writer.
4. Reuse manager admission and recycle verification of the same gRPC connection epoch.
   Check Core's `verify_pq_identity` against the selected known profile before exposing
   the connection. Repeat on endpoint replacement and reuse; never trust URL stability.
5. Preserve `SourceState` distinctions: unavailable, lagging, history_unavailable,
   unknown_identity, wrong_chain and index_unreadable. Read failure is not an empty index.
6. Keep `verify_expected_genesis` before indexing and `initialize_chain_identity` only
   for a genuinely fresh index. A pilot-bound database or unbound database containing
   observed rows must refuse without row/vars/cursor mutation. No automatic reset/rebind.
7. Extend `startup.rs` and identity/epoch/manager tests with candidate fixtures: correct
   tuple admits; missing Chain ID/genesis/admission, wrong profile/genesis/admission and
   same URL now serving pilot fail. Snapshot tables and vars before/after every refused start.

**Done:** known candidate config resolves trusted local values; refused connections cannot
write candidate or pilot state. Existing writer fencing, session lock and startup tests pass.
**Recovery:** stop only task-owned writer processes; retain DB/logs, correct config or choose
another fresh disposable DB. Never edit `vars` to manufacture chain compatibility.

## S2 — Opaque bytes and accepted SQL projection

**Files:** `mapping/src/{mapper,transactions,blocks}.rs`, `indexer/src/address_mapping.rs`,
existing raw/virtual-chain workers and DB-backed tests, all beneath the Rust workspace.
**Entry:** S1 plus actual candidate RPC transaction/header fixtures.

1. Exercise `KaspaDbMapper::{map_transaction,map_block,map_block_parents}` before editing.
   Current `map_transaction` clones `signature_script` and payload bytes, retains full
   prefixed addresses and script bytes; `map_block` copies `utxo_commitment` to hex text.
   These must remain opaque copies. SQL must neither implement signature verification
   nor reinterpret the 32-byte header root as a selectable accumulator algorithm.
2. Compare each input witness byte-for-byte with the producer fixture, including all
   larger 87 bytes and embedded zero bytes; compare payload empty/nonempty and output
   script/version/address. Check actual output class against `normalize_script_type`.
   Add a narrow mapping only if the producer genuinely introduces a different class.
3. Validate stored column widths and decode paths against actual candidate address and
   witness lengths; existing `the_longest_node_address_is_stored_whole_in_every_address_column`
   is a seam, not proof for an untested encoding. Use existing Goose schema when it fits.
   Add a targeted migration only for a demonstrated representation mismatch, coordinated
   with API schema ranges, bundle metadata and restore/upgrade tests.
4. Drive the existing fenced acceptance worker with reward → payment → change spend.
   Compare accepted ordering, address history/balance/UTXO, resolved prevouts and fees
   to an independently constructed expected ledger. An observed raw row is not acceptance.
5. Use `accept`, `walk`, `raw`, `epoch`, `writer`, `transient` and `address_mapping` tests:
   duplicate replay counts once; reorg reverses effects while retaining observed bytes;
   reacceptance applies once; late prevouts repair coverage; commit-ack loss resumes from
   durable cursor; SIGKILL/restart and backfill/live boundary lose no accepted money.
6. Test pruned/incomplete source history and unresolved mapping separately. Capabilities
   must remain partial/unavailable where warranted; an absent historic output is not zero funds.

**Done:** exact public bytes survive RPC → mapper → PostgreSQL → readback; accepted
projection agrees with expected money before/after reorg and restart. Retain row diffs,
ledger comparison and cursor/coverage snapshots. If bytes differ, stop at the first boundary;
retain failed state and fix that boundary without rerunning already successful mutations.

## S3 — Go API address and readiness consumers

**Files:** `services/api/internal/shared/types/pqaddress.go`,
`internal/platform/{config/config,kaspad/client}.go`, existing tests/readiness consumers.
**Entry:** S0/S1 fixture binding; producer response schema agreed.

1. Extend `KnownPQProfile`, `IsPQAddressCandidate`, `ParsePQAddress` and
   `ParsePQAddressForProfile` from canonical producer vectors only. Existing codec has
   two HRPs, version `0x03`, 32 commitment bytes and text length `len(hrp)+60`.
   Preserve old encodings; use actual candidate version/length rather than assuming these.
   Unknown aliases must not fall through into a permissive legacy parser.
2. Extend `ReadinessConfig.ValidateAddressProfile`: named candidate requires its exact
   known genesis before DB/server startup. Keep old optional generic API behavior where
   already supported; candidate bundle must always configure an explicit known profile.
3. Review `verifiedNodeDAA`, `GetVerifiedVirtualDAAScore` and
   `GetVerifiedNetworkHashRate` together. Current code checks Chain ID presence, exact
   network/genesis and global `PqAdmissionContract=2`; it does not compare Chain ID value.
   Resolve the selected known trusted tuple locally and compare its exact Chain ID,
   genesis, network and approved admission. If admission differs by profile, dispatch
   through that same closed mapping. Do not compare the signature suite to admission.
4. Preserve connection epoch checks and repeat verification after reconnect before
   readiness/stats succeed. Test same-genesis/wrong-Chain-ID, right network/wrong genesis,
   missing optional identity fields, wrong admission and replacement at the same address.
5. Consume fields already supplied by the producer. If its schema changed, coordinate
   `rpc/grpc/core/proto/rpc.proto` and the explicit Go schema copy under
   `internal/platform/kaspad/protos/`, then regenerate with the repository's existing process.
   Do not hand-edit generated bindings or invent a suite/state RPC to avoid local mapping.
6. Check `/ready` coverage/cursor and address/transaction endpoints on candidate data:
   exact decimal sompi, complete witness/payload representations where exposed, known-empty
   versus unavailable, pending versus accepted/reversed and partial-history errors.
   A responsive `/ping` alone does not establish identity or readiness.

**Done:** API admits only configured candidate identity and returns canonical candidate
addresses plus truthful integer-safe ledger/coverage. Invalid fixtures reject at their
specific boundary; retain status/body and no-write snapshots for startup refusals.

## S4 — Socket verified stream and Explorer

**Files:** `services/socket/kaspad/{KaspadThread,KaspadMultiClient}.py`,
`sockets/blocks.py`, corresponding tests; `services/explorer/app/crypto/pqAddress.ts`,
address routes/API clients/`IndexStatus.tsx` and existing unit/Playwright tests.
**Entry:** S3 canonical vectors and node identity fixtures.

1. Socket currently uses `notify_verified_devnet` for a genesis-configured stream;
   the method accepts explicit `network` despite its historical name. It checks Chain ID
   presence, genesis and admission `2` on the same stream before subscribing. Consume
   the selected trusted tuple and compare exact Chain ID too, preserving same-stream
   verification, bounded acknowledgement buffer/deadline and reconnect refusal.
2. `blocks.config` currently defaults network to `kaspa-devnet`, accepts a regex of
   network names, and falls back to unverified `notify` when genesis is absent. Require
   candidate configuration to select its known profile and trusted network/genesis;
   missing candidate identity must refuse rather than take that fallback. Preserve
   deliberately supported legacy behavior outside a named candidate deployment.
3. Extend `test_verified_stream`, `test_stream_config`, `test_reconnect` and
   `test_stalled_stream`: wrong tuple never reaches `notifyBlockAddedRequest`; wrong
   replacement clears `/ready` and emits no foreign events; correct reconnect recovers.
   Keep TLS/loopback transport behavior and subscription-ack ordering intact.
4. Preserve `new-block` amounts as decimal strings and `dag_observation` exact hash,
   parents/DAA/timestamp projection. Notifications are observed-block hints, not accepted
   balance updates. API refetch after reconnect/reorg establishes accepted money state.
5. Explorer `parsePQAddress` currently allows only lengths 70/71 and two HRPs with
   version `0x03`; replace those candidate assumptions with the reviewed supported
   mapping while preserving strict checksum/case/padding/version/length tests.
   Decode the same independent valid/invalid vectors as Go; retain old fixtures.
6. Exercise search, address navigation, transaction/reward/change links, amount rendering
   beyond `2^53`, pending/accepted/reversed state and partial coverage. Keep
   `IndexStatus` outage/history warnings. No whole-network PQ or deterministic-finality claim.

**Done:** foreign stream never feeds candidate UI; valid stream recovers and refetches;
actual candidate addresses route correctly. Unit tests do not replace the live browser
checks below. Preserve screenshots and machine-readable Playwright outcomes.

## S5 — Sealed bundle, installation and diagnostics

**Files:** `services/release-bundle/{release,preflight,services_report,doctor}.py`,
`ops.sh`, `RUNBOOK.md`, env examples, pilot/rehearsal consumers and existing tests.
**Entry:** S1–S4 plus actual compiled node/wallet reports and selected selector argv.

1. Parameterize explicit known selection consistently through `genesis_from_source`,
   `capture_compiled_reports`, `generate`, `verify` and source recomputation. At baseline
   genesis reference supports `--profile`, but bundle capture/manifest `node_flag` and
   `ops.sh NODE_ARGS` hardcode `--pq-devnet`. Reuse the producer's actual selector argv;
   never collect a devnet report and seal it as candidate. Keep pilot selection available.
   If selection needs a new bundle CLI option, implement/document/test it first; current
   `release.py` accepts no `--profile`. This plan supplies no executable candidate flag.
2. Adapt `storage_from_source` and `check_compiled_reports` only to the actual approved
   wallet report. Baseline assumes numeric `format` values and one `payment_suite`.
   Preserve container/payload read/write compatibility, selected write suite, readable
   historical suites, root descriptor/range when supported and capacity. Unknown report
   schema or unsupported suite refuses; no fake universal suite or invented root support.
3. `services_report.node_view` compares literal admission `1`; `collect` retains only
   Chain ID/genesis from manifest. Carry `admission_contract` through and compare it,
   matching preflight. Add correct current admission healthy / wrong admission unhealthy
   regression before candidate coverage. Ensure doctor/pilot status consumes the same result.
4. Preflight must compare exact selected profile/selector, tuple, schema/index binding,
   node data directory and wallet/report compatibility. Test stale seal/source, dev
   report, wrong suite, foreign directory, pilot SQL binding, missing identity and unknown
   profile. `--static-only` skips live checks and never qualifies `PREFLIGHT=PASS`.
5. Update executable runbook steps and tests together. `start-socket` currently passes
   only a host; pass the selected trusted identity explicitly so a fresh shell cannot
   create an unverified candidate subscription. Ensure API, writer, Socket and preflight
   use the same profile; SQL_URI/DATABASE_URL must resolve to the same empty candidate DB.
6. Preserve verified extraction, closed file seal, source/report checks, installed receipt,
   read-only bundle and process ownership. Installer target remains qualified Linux
   x86_64; macOS source checks do not qualify Linux ELF installation. Keep the existing
   runbook preflight for Python 3.11/3.10, Node 22, libpq/compiler, session-mode PostgreSQL
   and matching-major pg_dump/pg_restore. Do not change dependency pins for this feature.
7. Rehearse in a separate empty home/database: verify artifacts → configure known profile
   → node identity readiness → schema migration → writer catch-up → API readiness →
   verified Socket → Explorer. Use W's real backed-up covered payout before mining;
   wait actual maturity, transfer, inspect all views, restart and recover. Keep secret
   custody outside bundle/manifests. Existing controlled development overrides remain
   explicitly declared; do not silently carry unsynced mining into public instructions.

**Done:** verified candidate bundle refuses incompatible inputs before start/install effects;
status and preflight agree. A fresh candidate installation is not an in-place pilot upgrade.
On failure preserve home/logs/journals and installed receipt; follow existing recovery,
use isolated restore, and never erase the pilot or downgrade its directories in place.

## S6 — Commands, H5 adaptation and handoff

Run source checks in their stated cwd using repository-pinned toolchains/dependencies.
Do not substitute top-level Cargo for the nested Rust workspace. Test admin PostgreSQL
must be disposable: Rust tests create/drop their own databases. Live scripts additionally
require a dedicated `<name>_test` DB and may wipe it and `<name>_restored_test`.

| Cwd | Existing command / expected result |
|---|---|
| `services/indexer/rust` | `cargo build --release --locked -p simply-kaspa-indexer`; executable `target/release/simply-kaspa-indexer` |
| `services/indexer/rust` | `cargo test --locked --workspace -- --include-ignored` with `QASPA_TEST_DATABASE_URL`; all DB-backed cases run, none ignored |
| `services/indexer/rust` | `cargo clippy --locked --workspace --all-targets -- -D warnings`; no warnings |
| `services/api` | `go test -short ./...` then relevant DB contract tests with workflow-provided disposable PostgreSQL; do not count skipped integration as evidence |
| `services/socket` | `python -m unittest discover -s tests -t . -v` in its hash-locked environment; verified/reconnect tests pass |
| `services/explorer` | `npm ci`, `npm run typecheck`, `npm test`; candidate/old vectors and client tests pass |
| repository root | `python3 -B -m unittest discover -s services/release-bundle -p 'test_*.py' -v`; report/preflight/bundle/runbook regressions pass |
| repository root | `for script in services/e2e-tests/live-chain/{run,integrated,browser}.sh; do bash -n "$script" \|\| exit; done`; syntax only, never qualification |

For targeted iteration use `cargo test --locked -p simply-kaspa-indexer --test startup -- --include-ignored`
(or replace `startup` with `identity`, `epoch`, `address_mapping`, `transient`) with that same disposable DB admin environment. Check nonzero executed cases and no skipped DB assertions. Setting the variable alone does not select ignored tests.
Confirm Rust 1.96.0 from nested `rust-toolchain.toml`, root build pin separately, and
actual tool availability before installing/building. Use workflow recipes for native
protoc/clang/libssl/libpq dependencies; report missing prerequisites instead of weakening tests.

1. Parameterize existing `services/e2e-tests/live-chain/{run,integrated,browser}.sh`,
   Python read-only `services/indexer/tests/{live_check,oracle,test_live_h4,test_live_integrated}.py`
   and Explorer `tests/e2e/live-chain.spec.ts`. Audit all hardcoded dev profile/genesis,
   selector, maturity `10`, default corpus payout, wallet source and report assumptions.
   Use explicit selected trusted fixtures; retain unchanged pilot scenarios.
2. H5 consumption runs via `run.sh` with `LIVE_H4_ARTIFACT` and `RUN_BROWSER=1` only
   after candidate parameterization exists. Current script is devnet-only. Require
   `KASPAD_BIN`, `MINER_BIN`, `INDEXER_BIN`, `DATABASE_URL`, `PYTHON`; follow its existing
   header for prerequisites. Verify `h4-artifact.sha256`, genuine label `H4` and producer
   metadata; resume a COPY of its node/appdir, never mutate the retained source artifact.
   `test_live_h4` absence/skip is NOT_RUN. Corpus `PQ_PAY_BIN` money is not genuine H5.
3. Integrated recovery uses `LIVE_SCENARIO=integrated` through `run.sh` and additionally
   needs `CLI_LINUX_BIN`, `WALLET_E2E`, new empty `EVIDENCE_DIR`, Docker, Go, npm/Chromium
   and matching PG tools. Preserve declared deadlines, tested counts and source/binary
   provenance; maturity comes from the candidate contract, never devnet's 10 DAA.
4. At one paused checkpoint compare real reward/maturity, H4 payments/change/recovered
   spend, exact txids/bytes/payloads, node acceptance references, SQL ledger, REST,
   Socket refetch and browser. Repeat reorg removal/reacceptance, writer SIGKILL,
   API/Socket/node restart, backup/isolated restore and wrong-chain replacement.
5. Retain existing integrated `provenance.json`, `nodes-initial.json`, `nodes-final.json`,
   `plan.jsonl`, `summary.json`, checkpoint JUnit, sanitized logs and browser artifacts.
   Add S0 bindings where absent, and check expected executed/passed/failed/skipped counts.
   Preserve test-specific expected skips but never count an unexecuted required case as green.

**Handoff:** send integration exact source/binary/fixture/report digests, consumer checks,
refusal matrix, checkpoint ledger/byte comparisons and unresolved limits. Label local
fixtures, H5 adaptation, actual H5 execution and release qualification separately.
Integration performs final one-candidate H3 → H4 (+ supplement) → H5 run and final
archive/independent-operator evidence. A green local Service suite does not authorize
public endpoints, seeds, network launch, Mainnet state choice or a release readiness claim.
