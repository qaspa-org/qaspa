# Mining/network — execution receipts

**Latest qualified software receipt:** §46, source `717eea28`, full-depth recovery PASS on 10 December 2026. Physical ASIC remains owner-deferred and nonblocking.

**Initial receipt — historical:**

**Date:** 6 December 2026. **Owner:** N / project implementer; C owns the shared
contract and integration owns parent updates. **Status:** bounded harness and reward
tests implemented in [draft PR #34](https://github.com/qaspa-org/qaspa/pull/34);
the first baseline is runtime-qualified at `2a18fa649c9afdd31743271b6c710da4edfc0e62`.
The later H1 profile-binding slice is implemented and runtime-qualified locally.
Exact source, native results and CI limits are recorded in section 8.

This receipt implements the first bounded assignment in [MINING_NETWORK](MINING_NETWORK.md)
and follows [execution coordination](README.md). It belongs to P2-01/P2-02 preparation
and P2-03/P2-07 reward-source qualification. It does not close those full packages,
H3/H4, D07, G1/G5/G7 or public B. Keep publication inside `qaspa-org/qaspa`.

**Current-state rule:** §§1–45 below are historical, append-only implementation and qualification snapshots. Earlier uses of “current” refer to their dated source SHA, not today's branch. §46 records the qualified #62 software continuation and full-depth recovery. Historical H3/H4/H5 producer/consumer identities remain unchanged. Never promote a PASS from an older SHA to a newer candidate without matching source/artifact evidence.

## 1. Initial intake: source, scope and ordered implementation

| Input | Selected revision / disposition |
|---|---|
| Foundation / PR #33 | `mvp/core`, `ddde778a08f3bafda30444ae8eb3cefa36050f65` |
| Foundation tree | `031c8ab020f7c8ab27cc8bf88aeb6adda169efb7` |
| Consumed synchronization snapshot | `f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b`, already in the selected foundation; later fixes enter through integration |
| Contribution | `mvp/mining-network`, based on that foundation; record subsequent parent changes before consuming them |
| Contract / corpus | H1 not supplied at intake; no settled B bytes or corpus revision claimed |
| Runtime | Native Linux x86_64, three local independent node directories; no public endpoints or paid infrastructure |

The first implementation uses existing modules, with this order:

1. Publish this source/consumer/profile receipt and the exact missing inputs.
2. Correct the existing `testing/integration/src/common/daemon.rs` harness to use
   loopback endpoints, its existing startup notification and explicit directory
   ownership for reopening persisted state. Keep setup and cleanup in that harness.
3. Add a bounded three-node baseline in the existing integration package. Observe
   actual accepted outpoints at a shared checkpoint and reopen one retained directory.
   Keep its inherited profile and payout limitations explicit.
4. Add independent integer reward-construction cases in
   `consensus/src/processes/coinbase.rs`, including excluded/zero blues, shared payout
   scripts and the red aggregate. Compare with the actual constructed transaction.
5. Run the affected focused tests, inspect actual counts, review the complete diff
   independently and fix material findings. Record exact source/commands/results here
   or in the linked PR before qualifying the named boundaries.
6. Advance to B profile binding only when C/N supplies the concrete H1 identity and
   trusted configuration inputs below. H2 is not required for that next slice.

**Initial-baseline production/test surfaces (extended only by the H1 slice in section 7):** the existing daemon helper and directly related
integration tests; coinbase module tests; a focused CI entry only if needed to execute
those actual tests. Root manifests, protocol bytes, wallet storage/signing, service
projections, public economics and selected synchronization fixes retain their owners.
No second launcher, funding service, configuration registry or generic reward framework.

**Estimate:** 300–550 changed handwritten code/test lines, plus this receipt; part of
Phase 2's existing envelope, not an additional package budget. Complexity **5/10**;
expected reliability **8/10 after the stated checks**; estimate confidence **7/10**.
These are planning judgments, not measured reliability or completed work. Record actual
diff size after implementation. Baseline actual: 324 changed code/test lines, 74 CI lines
and 201 receipt lines. Hardware, full B inputs and release work are separate.

## 2. Consumer and authority map at initial intake

| Boundary / source | Present trusted input and check | Configuration / storage | Missing B input; owner |
|---|---|---|---|
| `consensus/core/src/network.rs`, `config/params.rs`, `config/genesis.rs` | Inherited `NetworkId`, selected `Params` and genesis constants | Daemon network flags and parameter configuration | Exact immutable Chain ID construction, supported profile and genesis binding; C/N |
| `kaspad/src/daemon.rs` | Selected genesis is looked up in an existing development/test database | `appdir / network.to_prefixed() / datadir`; inherited missing-genesis path offers deletion | Wrong-profile rejection without data modification and trusted profile binding; C/N with integration review |
| `rpc/core/src/model/message.rs` | `GetServerInfoResponse` has network enum, capabilities, sync state and score; DAG response has mutable view fields | Selected node endpoint; node storage is authoritative | Chain ID/genesis/configuration and required capability/range semantics; C/N, transport consumers follow C |
| `bridge/src/app_config.rs`, `kaspaapi.rs` | Endpoint, connection/sync observations and network label; no configured expected immutable identity | `GlobalConfig.kaspad_address`; bridge has no node database | Trusted expected identity and reconnect/replacement rules; N consumes H1 |
| `bridge/src/{mining_state,share_handler,client_handler,stratum_context}.rs` | Existing template/job/submission lifecycle | Existing bridge and payout settings | Bind settled profile/destination/mode to jobs; N after H1; consume sync lifecycle fixes once |
| `consensus/src/processes/coinbase.rs` | Recorded blue-source script and accepted fee inputs; red aggregate pays the merging miner | Selected consensus parameters | Common output builder/eligibility; C supplies P1-01, N owns branch fixtures |
| `tx_validation_in_utxo_context.rs`, virtual processor | Actual populated UTXO entry, accepting context and validator score | Consensus and current UTXO state | Settled public representation and actual B spend; C/N |
| `testing/integration/src/common/{daemon,client,args,utils}.rs` | Existing daemon/RPC helpers; tests select inherited profiles | Temporary directories, assigned ports and explicit peers | B profile and payout inputs remain external; N owns harness correction |

Network labels, address prefixes and `isSynced` are not immutable identity evidence.
No missing H1 value is filled from those fields. W and S own their consumers of the
eventual shared fields; this contribution does not implement their adapters.

### Inherited boundaries to preserve or return to the producer

At intake the harness binds its four listener types to `0.0.0.0`, waits one second
in `start()`, and creates a fresh `TempDir` in every `with_manager()` call. The bounded
patch addresses local isolation, readiness and genuine persisted reopen in that helper.

`common/utils.rs::fetch_spendable_utxos` has a raw-block fallback when the UTXO index is
unavailable. Its reconstructed entry score is the containing-header score. The new
accepted-outpoint check must require `utxoindex: true` and query the authoritative
UTXO view directly. Raw output appearances cannot become H3 or its acceptance oracle.

`rpc/service/src/service.rs::get_block_reward_info_call` indexes blue rewards by an
unfiltered mergeset position and checks the script afterward. Earlier zero/excluded
sources can shift positions; equal payout scripts do not prove source attribution.
Own-red detection also uses the unfiltered blue count. This selected synchronization
consumer needs an integration-owner disposition/fix before reward-RPC attribution is
qualified. N supplies independent ledger cases and consumes the agreed parent fix;
this contribution does not implement a second RPC correction or use that RPC as oracle.

## 3. Initial baseline profile (available H1 fields superseded by section 7)

The immediate harness baseline retains **simnet component-test semantics**. It is not
the future controlled B money profile. The table records source values so that regression
success cannot be mistaken for a fresh genesis, approved emission or ordinary PQ funding.

| Value / unit | Immediate baseline and provenance | B qualification disposition |
|---|---|---|
| Network / genesis | `SIMNET_PARAMS`, `SIMNET_GENESIS`; retained source constants | Immutable B identity/genesis pending C/N; no genesis change in this slice |
| Network exposure | Explicit loopback endpoints/peers, isolated directories; local harness change | Reuse isolation, then bind the actual H1 identity |
| DNS seeds / UPnP | Simnet seeds `[]`; disable UPnP in test args | No public discovery authorized |
| Nominal block rate | 10 blocks/s; `BlockrateParams::new::<10>()` | Retained test parameter; not observed throughput or a D07 choice |
| Target interval | 100 ms; `1000 / 10` from `config/bps.rs` | No timing or confirmation guarantee |
| Proof of work | `skip_proof_of_work = true`; inherited simnet | **Cannot qualify H3**; B must mine valid kHeavyHash work with PoW enabled |
| Maturity | 1,000 DAA-score units; `10 * COINBASE_MATURITY_SECONDS`, source constant 100 | Actual B value pending; no wall-clock maturity assertion |
| Pre-deflation subsidy | 5,000,000,000 atomic units per block; `50,000,000,000 / 10` | Inherited component value; no approved public emission |
| Deflation start | 155,196,000 DAA-score units; `10 * (15,778,800 - 259,200)` | Retained historical schedule; no fresh-chain supply audit |
| Monetary unit | 100,000,000 atomic units per nominal coin; `SOMPI_PER_KASPA` | Amount assertions use integers, not floating-point coin values |
| Coinbase payload bounds | Script 150 bytes; whole payload 204 bytes; `SIMNET_PARAMS` | Shared compact B output/payload fit awaits C's exact bytes |
| Resource values | Mass/tx byte 1, mass/script byte 2, mass/sigop 800; max block mass 2,000,000 | Retained units/formulas; no B calibration or sustained-load result |
| Activation selections | Crescendo and ML-DSA master activation `always()` in simnet | Neither is proof of strict B monetary eligibility |
| Pruning/history | Inherited simnet parameters; current UTXO index explicitly required | Full-history/archive availability remains separately declared and tested |
| Payout / policy | Existing component scenarios use classical destinations; new baseline must record its actual destination and flags | No substitute for H1 common output, normal B relay or H2 covered payout |

No new numerical production value is selected here. A later provisional B manifest must
materialize its identity, genesis, DAA, emission, maturity, activation and history values
with units/derivations under the one shared contract. Changing that manifest reopens its
dependent evidence. Public D07 economics remain pending and do not block this intake.

## 4. Independent reward and three-node cases

Reward expectations are handwritten integer contributions, not values obtained by calling
the production reward function. Preserve source hash, branch, subsidy, accepted fee input,
recipient script/version and actual output index. Construction-only fixtures do not claim
that supplied fees were accepted by a live node or that a payout key is covered.

| Source case | Independent expectation |
|---|---|
| Positive eligible blue | Its source destination receives subsidy plus accepted fees |
| Non-DAA blue or zero-total blue | No output; subsequent positions follow actual emitted outputs |
| Positive eligible red | Subsidy plus accepted fees contributes to the one merging-miner output |
| Non-DAA red | Accepted fees alone contributes to that aggregate |
| Zero red aggregate | No aggregate output or synthetic zero receiver |
| Shared payout scripts after an excluded/zero source | Distinct contributions and actual output identities remain distinct |
| Repeated raw transaction appearances | Later accepted-effect scenario counts the actual accepted fee/effect once; construction test alone cannot establish it |

For maturity retain actual entry score `E`, configured `M` and validator point of view `Q`.
Within the valid arithmetic domain the inspected predicate is `Q >= E + M`. Before/at/after
cases use distinct unspent contexts. Record containing-header score separately.

| Three-node scenario | Observable completion / current scope |
|---|---|
| Baseline relay and persisted reopen | Three independent local directories; same relevant accepted outpoints at a bounded common checkpoint; reopen one existing directory and recover that state. Immediate evidence remains inherited-profile regression |
| Delayed peer / bounded partition | Advance the controlled network, reconnect the peer, reconcile actual accepted outpoints with no duplicate effect; later B money path required for B11/B12 qualification |
| Controlled reorganization | Competing valid branches; assert removed/reaccepted transactions, spent/unspent state and recomputed maturity; awaits actual selected B money fixtures |
| Fresh-node synchronization | Clean separate directory with trusted intended identity; reach checkpoint and query current funds independently; history completeness is a separate capability |
| Pruned/unavailable history | Required missing range/cursor is explicit, with supported recovery source; no wipe/reseed or empty-complete result; awaits settled public capability contract |

Use bounded condition waits and retain view/score/outpoint failure diagnostics. Reopening
means reusing the original persisted directory, not launching a fresh node under its name.
Equal tips alone do not establish accepted-state equality. Do not retry unconditionally,
wipe failed state or extend deadlines merely to hide a failed assertion.

## 5. Checks and results

| Exact command / target | Result on baseline `2a18fa64` | Evidence limit |
|---|---|---|
| `cargo test --release --locked -p kaspa-consensus --lib processes::coinbase::tests -- --nocapture` | **PASS: 7 passed, 1 historical ignored** | Existing subsidy/payload plus added reward-construction assertions; no live H3 |
| `cargo test --release --locked -p kaspa-testing-integration --lib daemon_integration_tests::daemon_mining_test -- --exact --nocapture` | **PASS: 1 passed, 3.09 s** | Inherited simnet/classical template/notification regression, skipped PoW |
| `cargo test --release -p kaspa-testing-integration --lib daemon_integration_tests::daemon_utxos_propagation_test -- --exact` | **NOT RUN** | Inherited classical payment and test-policy override; not normal B relay |
| `cargo test --release --locked -p kaspa-testing-integration --lib daemon_integration_tests::daemon_local_three_node_reopen_test -- --exact --nocapture` | **PASS: 1 passed, 2.22 s** | Seven sequential legacy simnet blocks, explicit peers, full indexed reward maps, late third-node sync, original-directory reopen before reconnect, then catch-up; no spend or policy override |
| `cargo test --release --locked -p kaspa-testing-integration --lib common::daemon::tests::directory_cleanup_preserves_failure -- --exact --nocapture` | **PASS: 1 passed** | Existing marker bytes survive initialization unwinding; successful disposable-directory cleanup remains enabled |
| `cargo test -p kaspa-stratum-bridge --bin stratum-bridge` | **NOT RUN on this baseline** | The subsequent H1 bridge results are recorded separately in section 8; no physical ASIC |
| Rust 1.93.0 formatting, whitespace, Cargo metadata and CI YAML parsing | **PASS locally** | Syntax/format/configuration checks only; not compilation/runtime qualification |
| Baseline compilation and independent diff review | **PASS** | All eight standard jobs passed in [run 47664774925](https://github.com/qaspa-org/qaspa/actions/runs/47664774925), including the Test Suite, workspace check, Clippy, release build, no_std and WASM jobs. Two source-review rounds had no remaining critical/high/medium finding. This qualifies the named baseline SHA only |

The new construction tests are
`processes::coinbase::tests::reward_ledger_filters_blues_and_preserves_red_contributions`
and `processes::coinbase::tests::reward_ledger_omits_zero_red_aggregate`. The mixed
ledger expects outputs **53, 17, 211 and 58 atomic units**, total **339**; the zero-red
case expects only the **9-unit** blue output. Both use supplied synthetic reward data.

The focused `Mining Network Baseline` workflow records exact source/toolchain/host,
runs the coinbase suite and the named daemon tests, rejects zero-test matches and
preserves logs. The three-node test prints each stable indexed checkpoint. The existing
harness preserves a failed test's directory on panic and reports only its path; normal
successful cleanup still removes disposable data. CI uploads sanitized logs only; raw
database directories remain on that test host and are not retained after runner disposal.
No backup/private-key content is logged.

Before marking any row qualified, record source SHA, toolchain/features, exact command,
nonzero executed counts, failures/skips, expected/actual observations and logs. A successful
zero-match filter, ignored case or setup skip is not PASS. Parent CI qualifies its own SHA.

## 6. Input ownership at initial intake (updated by section 7)

| Producer / package | Exact missing input | Dependent result |
|---|---|---|
| C/N, P0-03 and P2-01/02 | Immutable identity construction; trusted expected value; genesis binding; concrete qualification profile; supported network interpretation | Node/RPC/bridge profile binding, clean/reopened mismatch checks |
| C, P0-04/06/07/09 and P1-01 | Canonical output/address/version/opcode/commitment and allowed monetary classes; callable builder and reject corpus | Real B reward construction, payout parsing and validation |
| C/N, P0-12 | Identity/capability fields, integer units, outpoints, accepted-state and maturity/view semantics across included RPC transports | Authoritative public H3 receipt and W/S consumers |
| C, P0-08/10 and P1-02/03 | Actual signer/witness/resource/fee/preflight implementation and vectors | Ordinary B spend/relay, resource measurements and H4 |
| W, P1-04 / H2 | Real durably committed key, independently verified covering backup, committed payout reservation and public fixture reference | Covered-wallet H3; disposable component keys do not close it |
| Integration / sync #29 | Agreed disposition of reward-RPC attribution and other relevant parent changes | Consume one reviewed implementation; no parallel replay |
| N/operator, P2-06 | Named authorized ASIC model/firmware/configuration and actual device access | **Hardware NOT RUN**; no purchase, paid hashrate or substitute software PASS |
| Owner with C/N, D07 | Derived and approved public genesis/economics | Public release qualification; not required for independent harness work |
| Integration, H6 | Qualified combined candidate and subsequent authorized publication references | Release/unchanged-B compatibility; no publication in this slice |

**Stopping point for this slice:** reproducible receipt, implemented and checked advertised
harness/construction changes, material review findings resolved, each remaining input with
its producer. Then consume the specific H1 profile fields for the next N slice. Full P2,
H3/H4, hardware and public release remain open until their actual evidence exists.


## 7. H1 intake and profile-binding implementation

The H1 producer published the actual profile, genesis, compact output and RPC contract
in `78e159460b9807d3d495193ff0e9c9242ef5555a`. N merged it at
`db1082ec5a6137448046cced8dd52c9d05cdec6a`, then consumed signer/harness updates
through `2f93b664f89291878d8b31e0260aadc53877c9ca` at
`6e345235da4ae9b36002de3f946e17c14411f233`. Later normal parent merges consumed
`9e07c084504b0356122eff34f00182cda1838acf` at `9373f9aa4fd1aa1b13222f0d06d47ce2fdb54d55`
and `c5ac28028a3bf7a09ca030297b450ce8922c3e74` at
`529b6c7a21812f1a4d899a9a9e052f1e41b5d1fc`. No independent synchronization replay.
The last parent adds corpus/golden checks and a wallet fee-rate correction; it does not
change the profile identity, parameters, node or RPC contracts. This supersedes the H1-absent rows
above for the specific implemented APIs. The shared specification remains
[`PQ_PAYMENT_V1`](../../protocol/PQ_PAYMENT_V1.md); its candidate status is unchanged.

### Bound consumers and local storage

| Consumer | Trusted expected identity | Check and storage |
|---|---|---|
| Node CLI and embedded daemon | Compiled `pq_devnet_params()` ChainID, genesis, payment v1 | Read-only preflight before logs/reset/writable DB; exclusive `qaspa-pq-devnet-1/datadir/pq-profile` creation only on a fresh empty directory |
| Reopened node | Same compiled values | Exact marker bytes; mismatch, malformed marker or populated unmarked directory rejected unchanged, including `--yes --reset-db` |
| Node discovery and RPC AddPeer | The selected PQ config | Loopback listeners/explicit peers only, DNS and UPnP disabled, automatic outbound target zero; dynamic non-loopback peer requests rejected before queueing |
| Bridge | `expected_pq_identity: {chain_id: <64 hex>, genesis_hash: <64 hex>}` from the operator's trusted candidate | Core `verify_pq_identity` on the same non-reconnecting transport used by each protected operation; fresh replacements checked before publication |
| Template/reward destination | Core's compact address/output implementation | Unsupported legacy payout rejected without substitution; placeholder commitment fixture only requests templates |

The marker is a small local binding, not a migration or configuration registry. Existing
unmarked populated PQ candidate directories are preserved and require an explicitly fresh
appdir; they are never automatically adopted or rewritten. Retained legacy directories without
a PQ marker keep their prior rules. Public economics and automatic data migrations are not selected.

The bridge retains its existing sync policy. Direct API template qualification with the
node's explicit `enable_unsynced_mining` does not prove a fresh unsynced node is Stratum-ready.
Endpoint/profile configuration is immutable for an API instance. A replacement process must
pass configured identity before templates, submissions, balances or block-color queries resume.
Full payout/mode job invalidation and lost-acknowledgement qualification remain P2-05 follow-on.

### Provisional manifest: `pq-devnet-1`

| Value | Unit and provenance |
|---|---|
| Chain ID | SHA-256 of ASCII `Qaspa/pq-devnet-1/2026-12-06`: `3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d`; supplied by C and independently recalculated |
| Genesis | C's `pq_devnet_genesis()`; version 0, timestamp 1796515200000 ms, bits `0x207fffff`, nonce/DAA/blue score/work 0, no parents, one input-free/output-free coinbase; no funded premine |
| Genesis identity | `1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8`; observed in the passing real-daemon profile test and reproduced independently by `testing/fixtures/pq_genesis_reference.py` |
| Proof of work | Enforced (`skip_proof_of_work=false`); inherited kHeavyHash; easy provisional target, not simnet bypass |
| Timing | Nominal 10 blocks/s, 100 ms target; inherited development blockrate, not a measured throughput or confirmation guarantee |
| Maturity | 10 DAA-score units, explicit C development override; eligibility remains actual entry score plus maturity under the validator's score |
| Emission | Deflation starts at DAA 0; inherited 426-entry monthly table, per-block reward `ceil(table[month]/10)`; first reward 4,400,000,000 atomic units; stored 50,000,000,000 pre-deflation value is unreachable before start 0 |
| Month/terminal boundary | 2,629,800 nominal seconds × 10 = 26,298,000 DAA units per schedule month; month 424 last positive, month 425 and later zero, starting DAA 11,176,650,000 |
| Independent integer schedule sum | 2,061,644,244,967,998,000 atomic units for the complete nominal table-slot sum; ceiling adjustment is 5,172,816,600 atoms relative to 1-BPS table scaling. This is arithmetic over inherited table slots, not accepted/spendable supply or a selected public cap |
| DAA | Minimum 150 samples; 661-sample window; sampling uses the eligible DAA index modulo 40; retained development algorithm. Low-hashrate/stall/recovery observations remain NOT RUN |
| History/depth | Finality 432,000, merge 36,000, pruning 1,080,000 blue-score depth parameters; these are not interchangeable with arbitrary DAA-score differences |
| Activation | Crescendo active from start; legacy ML-DSA master disabled permanently; compact payment v1 rules active for this profile |
| Resource bounds | Script metadata 150 bytes / coinbase payload 204 bytes; inherited mass coefficients 1 per tx byte, 2 per script byte, 800 per sigop, block mass maximum 2,000,000; common P0 contract owns class-specific rules |

The independent integer calculation parses only the literal subsidy table as input, uses
`(value + 9) // 10`, sums those values times 26,298,000 and locates the first zero entry.
It never calls `calc_block_subsidy` as its own oracle. DAG eligibility and actual accepted
rewards still require the separate contribution/UTXO ledger. No public D07 decision is inferred.

### New checks, review and limits

The focused workflow now includes the shared genesis/profile tests, eight node directory/
network tests, six bridge config/identity/cancellation/retirement tests, the retained bridge component
suite and `bridge/tests/profile_binding.rs::pq_profile_bridge_reopen_and_replacement`.
The real-daemon scenario covers missing/wrong trust, clean identity, compact template request,
actual verbose fee RPC, unsupported payout, an explicit loopback-only AddPeer error, same-directory
reopen, and a different network replacing the same endpoint. It then requires identity-specific
rejection of template, balance and old-work submission calls, followed by shutdown cancellation.
Wrong-directory byte preservation is covered separately by the marker/startup fixtures; the live
scenario does not claim a byte snapshot of a closed production database.
**New-slice runtime result: PASS locally**, with exact source/commands and nonzero counts
in section 8. The native development/test build is not presented as a release-CI result.

Review found an inherited candidate bug in the verbose fee-estimate template builder:
constructing a classical dummy address with the PQ prefix panicked, and normal CLI panic
handling terminates the process. The narrow correction uses C's existing compact-output
builder for that prefix; the real RPC regression exercises the full consumer path. No protocol
rule or fee policy changes. The retained bridge in-process-node regression now explicitly binds
P2P/Stratum to loopback and disables DNS/UPnP/outbound discovery; the passing rerun has no DNS
discovery messages. Inherited formatting errors exposed by combined CI are also fixed.

Baseline evidence: [push run 47664775000](https://github.com/qaspa-org/qaspa/actions/runs/47664775000)
and [PR run 47664780115](https://github.com/qaspa-org/qaspa/actions/runs/47664780115),
both successful at exact baseline `2a18fa64`. Later parent and binding changes reopen the
affected checks. H2 remains absent, so covered H3, H4, hardware G5 and released-B evidence
remain open. No secret, backup, payout reservation or funded-wallet claim is manufactured.

## 8. Final qualification receipt

**Final code candidate:** `e4855ddf55ac7f9614f3c02dd163eadbdc069d70`, tree
`e9cfd031db3fd628cb9fa302d3e6856d1a4d43a8`, stacked on Core
`c5ac28028a3bf7a09ca030297b450ce8922c3e74`. The complete affected native rerun is
at `529b6c7a21812f1a4d899a9a9e052f1e41b5d1fc`, tree
`bc8f19a72efb10134d61688770c090ccca3bf4f3`; the only subsequent code change is the
equivalent ASCII prefix comparison described below. Receipt-only commits do not
change code. Native environment: Linux x86_64, Rust 1.93.0, protoc 27.1,
default package features, Cargo.lock enforced, development/test profile with debug
information and incremental compilation disabled; workspace package optimization
overrides are retained. This is not a release build or hardware result.

| Check / exact command | Executed result and source | Qualification boundary |
|---|---|---|
| `cargo check --locked -p kaspa-stratum-bridge --tests` | **PASS** at `6e476336` | Production and test type checking; exposed and fixed the test's compressed-header parent accessor before runtime |
| `cargo test --locked -p kaspa-stratum-bridge --test profile_binding -- --nocapture` | **PASS: 1 passed, 0 failed, 0 ignored; 2.31 s** at `6e476336` | Real clean node, template/fee RPC, same-directory reopen, replacement identity and stale submission rejection; no mined funding |
| `cargo test --locked -p kaspa-stratum-bridge --lib identity -- --nocapture` | **PASS: 6 passed, 0 failed, 0 ignored** at `6e476336` | Trusted config, identity contract, shutdown and retired-client lifecycle |
| `cargo test --locked -p kaspa-stratum-bridge -p kaspad --lib --bin stratum-bridge -- --nocapture` | **PASS** at `7cf7a40d`: bridge library **10 passed, 2 historical ignored**; bridge binary **119 passed**; node library **9 passed**; zero failed | Includes eight new node guards plus the retained database-version check. The ignored hasher cases qualify no target/difficulty or hardware behavior |
| `cargo test --locked -p kaspa-stratum-bridge -p kaspad --lib --bin stratum-bridge --test profile_binding -- --nocapture` | **PASS** at `529b6c7a`: bridge library **10 passed / 2 historical ignored**, bridge binary **119 passed**, node library **9 passed**, real profile scenario **1 passed (2.36 s)**; zero failed | Final parent-integration rerun on the same affected native feature graph; **139 passed / 2 ignored** across these four targets, with no DNS discovery messages |
| `python3 -B testing/fixtures/pq_genesis_reference.py` | **PASS** at `529b6c7a` | Independent header/coinbase encoding and BLAKE2b calculation agree with the observed genesis; single-coinbase full hash / Merkle root `c2d6bda9f3051c4cfa51f0b83f59aa1782e6f7413a0b010ccbd399fbbf7cfa7e` |
| `python3 -B testing/fixtures/pq_payment_v1.py` | **PASS: 6 keys, 5 shapes, 16 witnesses** at `529b6c7a` | Encoding/commitment/resource checks only; Python does not verify ML-DSA and no corpus regeneration was performed |
| `cargo clippy --locked -p kaspa-stratum-bridge -p kaspad --tests --benches --examples -- -D warnings` | **PASS** on the `e4855ddf` code tree | Strict native lint check of the selected node/bridge targets and their dependencies; not the entire workspace's test/example targets |
| `cargo test --locked -p kaspa-addresses --lib payment:: -- --nocapture` | **PASS: 5 passed, 0 failed, 0 ignored** at `e4855ddf` | Existing codec regression after the equivalent prefix comparison change; native development/test profile |
| `cargo fmt --all -- --check`; `git diff --check` | **PASS** at `e4855ddf` | Source formatting and whitespace only; no runtime claim |

The imported `pq-payment-v1-r1` corpus has SHA-256
`cb1d258df7d0ef05d2182e21b7bc8494078bfaecc9120e0bdfda1256df71edef`.
Its outpoints and public disposable seeds do not establish H2/H3. At this consumed
parent, the actual wallet generator blob is `3322f047efd73ad2efc7f805b63b4c5cf8fd5480`;
the producer document's older `92b04f32a27627cb06dd35ddee83d66335698416` handoff
reference still requires C/W provenance reconciliation. N binds the exact parent
above and makes no new wallet qualification claim.

The strict local Clippy run found the inherited `manual_ignore_case_cmp` warning in
`crypto/addresses/src/payment.rs`. Commit `e4855ddf` changes only the HRP check from
lowercasing and comparing with `qaspa-dev1` to `eq_ignore_ascii_case` against that
same value. The existing ASCII bound and Bech32m checks already precede it. Independent
review confirmed identical accepted/rejected addresses and no format/protocol change;
the existing five `payment::` cases cover the affected boundary.

The original harness/reward checks also passed after Core integration at `6e345235`
in [run 47667268538](https://github.com/qaspa-org/qaspa/actions/runs/47667268538):
coinbase **8 passed / 1 historical ignored**, three-node **1 passed**, original-directory
preservation **1 passed**, inherited template/notification **1 passed**. Release CI for
the final profile-binding candidate is tracked in [PR #34](https://github.com/qaspa-org/qaspa/pull/34).
Queued, running, superseded/cancelled or earlier-SHA jobs are not final-candidate PASS.

Independent source review of the final code candidate and parent merge found **no
remaining critical/high/medium findings**. Resolved findings include constructor-unwind
directory preservation, identity verification on the actual operation transport,
bounded shutdown-aware connection replacement and retirement, the verbose PQ fee-RPC
panic, correct compressed-header test access, isolated retained bridge test endpoints
and the independently reviewed equivalent address-prefix lint correction.
The scope audit separately checked manifest units, emission arithmetic and evidence limits.
No H2/H3, H4, full P2-05, physical ASIC/G5 or public release claim is added by this receipt.

## 9. Current stacked candidate / P2-05 follow-up (supersedes "final" language above)

Section 8 is a **historical result at its named SHAs**, not the qualification of the
current branch. After its 139-pass local run, Core #33 advanced to
`6263acac201be29f470c534bce949ddff69f1d43`; Mining consumed that parent via
normal merge `48d3ac5a4df0b6d302406d6aa07f5536211adf11`, with no force-push,
replayed parent ownership or new monetary rules. The latest Mining code at that merge
contains additional **unqualified** P2-05 corrections:

| Code revision | Scoped correction | Executed evidence on that revision |
|---|---|---|
| `125b5e52` | Reject stale job IDs after the 300-slot ring reuses a slot; regression tests old/new IDs | **Not yet PASS on current head** |
| `59211a8d` | Do not acknowledge an in-flight duplicate submit as accepted; regression of in-flight/accepted states | **Not yet PASS on current head** |
| `941572ed` | Include original pre-PoW template hash in duplicate identity; regression for same worker/job/nonce with distinct templates | **Not yet PASS on current head** |
| `0857b93a` | After lost `submit_block` response, reconcile the exact submitted block hash using existing identity-verified merged-block RPC: BLUE and RED both establish known DAG presence; absent/error remains `Unconfirmed`, never fabricated `Bad`/accepted reward. Duplicate retries do not receive early success | **Not yet PASS on current head** |

The exact branch candidate before this receipt update is
`48d3ac5a4df0b6d302406d6aa07f5536211adf11`.
GitHub Actions PR runs [Mining 47675358469](https://github.com/qaspa-org/qaspa/actions/runs/47675358469),
[Core 47675358415](https://github.com/qaspa-org/qaspa/actions/runs/47675358415)
and [Tests 47675358378](https://github.com/qaspa-org/qaspa/actions/runs/47675358378)
were **queued** when this section was written; a queued job is not PASS. Existing
`Mining Network Baseline` runs the Stratum binary test target containing the added
unit regressions and the separate real-node bridge profile integration. Final evidence
must be linked against the final code SHA and actual completed jobs.

Review: two source-review passes on PR #34 found no remaining critical/high *in the
reviewed P2-05 edits*; this does not substitute for runtime qualification. Core #33
and Sync #29 remain separate stacked draft owners; later parent changes must be consumed
without duplicating their files. H2 covered key/backup/reserved payout is not delivered:
funded H3, mature H4, physical ASIC/G5, D07 release economics, and public H6 remain
**NOT RUN / OPEN**, not simulated or marked complete here.

### Reconciliation follow-up and full-header identity

After the first receipt of this candidate, the review found a remaining P2-05 lost-
acknowledgement corner case. Commit `54656983` rechecks the original submitted block
hash when an operator/miner retries an `Unconfirmed` submission. If the existing
identity-verified RPC returns a known merged BLUE/RED block, the existing duplicate
guard changes to `Accepted`; if the RPC returns an error, the outcome remains
`Unconfirmed`. **No second `submit_block` call or new background worker is made.**
The helper and nonce regression were added at `6656c8b8`.

Review of existing `bridge/src/hasher.rs` then established that the *pre-PoW hash
excludes both timestamp and nonce*. Thus a duplicate key built solely from
pre-PoW hash, worker and job ID could alias different timestamped templates.
Commit `cf3bba03cd1d734fb22b9a1ff81d567294705f04` fixes the identity
to use the **full header hash with the actual submitted nonce**, computed using
the existing canonical header hasher; the regression asserts differing nonce
or timestamp changes the submitted block identity and duplicate key. The
Stratum wire protocol, PoW, payout and consensus rules are unchanged.

**CI boundary:** all of these follow-ups are currently unqualified on the
latest exact SHA. The earlier 139-pass native run and earlier-SHA GitHub Actions
remain historical-only. The full-header code must complete the bridge binary
test target plus the current profile, core and standard checks before any
new PASS claim. No wallet H2, accepted funded H3, mature H4, physical ASIC or
public D07/H6 evidence is added here.

## 10. P2-05 payout-binding follow-up — unqualified candidate

The next source review found a concrete stale-payout window in the inherited
Stratum lifecycle: a miner could reauthorize with a new destination while an
older template was stored or still being fetched. A work ID is not a recipient
authorization. The bounded fix uses the existing `Job` and per-client
`MiningState` only, with no new runtime/service:

- `73a4a5bd`: each job retains its exact template-request `payout_address`
  and checks it against the current authorization; the core ring regression
  includes a matching/mismatching payout assertion.
- `af4f71f7`: both immediate and notification-driven template paths hold the
  existing client payout mutex when checking and storing a job. A late response
  for an older authorization is discarded before its ID is published.
- `13e35522`: the submit handler rejects mismatched jobs as stale at initial
  lookup, on the ASIC previous-job fallback, immediately before submission
  and before recording a valid share. An older template is not relabeled
  with a newer receiver. The original `Job` ID/PoW/wire format remains
  unchanged.
- `c5c64f29`: the retained test fixtures now carry an explicit payout;
  `252aedf8` adds a focused canonical 70-character `qaspa-dev1` address
  acceptance test, including no prefix substitution or truncation.
  Follow-up formatting commits affect no runtime behavior.

These are source-reviewed **candidate changes**, not a funded block or actual
ASIC authorization result. The remaining full P2-05 binding of physical device
mode/firmware, actual device username limits and covered payout is still
`NOT RUN`. No preallocated funds or classical substitute has been credited.
Rustfmt, Clippy and the Stratum binary regression at the eventual final head
must be observed as completed jobs before promotion of this slice. Historical
native 139 PASS / 2 ignored and earlier Actions never qualify these new changes.

## 11. P2-05 canonical PoW decision correction — pending CI

Source audit on the inherited bridge identified a consensus mismatch. Although
`share_handler` already invoked `kaspa_pow::State::check_pow` and assigned
its result to `pow_passed`, block submission still branched on its **separate**
`BigUint` calculation from `bridge/src/hasher.rs::calculate_target`. That
diagnostic decoder lacks the sign-bit rule enforced by
`math/src/lib.rs::Uint256::from_compact_target_bits`, which
`consensus/pow/src/lib.rs::State::new` uses. For example, compact
`0x1e800001` has a negative/signed mantissa: consensus uses target zero,
while the diagnostic BigUint shift is nonzero.

Commits `7282f2f5` and `c19d3cb6` make **only the canonical
`check_pow` boolean** authorize a block submission. The BigUint result
remains diagnostic; no new target algorithm, mining protocol, PoW variant or
consensus rule is introduced. The new deterministic unit test
`share_handler::canonical_pow_tests::signed_compact_mantissa_is_not_an_accepted_network_target`
pins the mismatch. Local source review checked both the real decoder and
the updated decision branch, including log consistency.

**Evidence limit:** the corrected bridge source and new regression have
not yet obtained a completed final-SHA CI run, so no PASS or hardware claim
is attached to this section. The existing historical 139-pass run predates
the fix. The current draft PR and parent stacks remain unmerged.

## 12. Software-only real kHeavyHash block submission (awaiting CI)

Commit `68067eb0516a9385ba8675f755158429f2989c5d` expands the **existing**
`bridge/tests/profile_binding.rs::pq_profile_bridge_reopen_and_replacement`
scenario, rather than introducing a launcher, wallet or new work package.
After verifying trusted profile and actual persisted node reopening, it:

1. Takes a real node-generated PQ block template for the provisional
   `pq-devnet-1` and a **disposable, non-covered** 70-character destination.
2. Solves the template's actual `kaspa_pow::State::check_pow` (kHeavyHash)
   with a bounded nonce search, without `skip_proof_of_work`, preallocation
   or manually inserted UTXOs.
3. Finalizes the modified header's cached hash, submits the block with
   the existing identity-verified `KaspaApi::submit_block`, requires the
   node's **successful** submit report, and waits conditionally for the
   exact accepted hash in the authoritative DAG tip set.
4. Then continues the existing wrong-profile endpoint-replacement tests
   to verify protected operations still reject an incompatible node.

The test runs inside the existing
`cargo test --release --locked -p kaspa-stratum-bridge --test profile_binding`
CI step. It is a narrow **software-only actual-PoW/accepted-block smoke**;
it does **not** establish paid hashrate, ASIC share submission, H2 secret
coverage or payout reservation, H3 accepted funded reward outpoints or
maturity, H4 spending/restore, B release economics or hardware G5.
The 100,000-nonce bound and 10-second DAG-view deadline are explicit.
The new code and CI step are **not yet PASS**; only a completed run of
the latest code tree can qualify this additional assertion.


## 13. Software-only compact reward ownership / accepted-index assertion

Extend the existing profile-binding test (no new harness or dependencies): use the
real bridge template/submit path to mine source A, wait for its actual virtual
sink, then request and mine a child whose payout is a distinct compact B.
The two disposable commitments are deliberately non-covered. Independently
expect a single blue reward to A: version 1, 32 bytes of 0x07, amount
4,400,000,000 sompi (month-zero literal 44,000,000,000 divided by 10,
receipt §7), no fee or red aggregate. Require the exact constructed coinbase
transaction ID/output index in the node's authoritative UTXO index at a stable
virtual sink/score; assert recipient, amount, script, coinbase flag, entry DAA,
and the computed maturity threshold (entry DAA + development maturity).
Containing-header DAA is logged separately. No reward for B is expected at
this checkpoint. The new candidate preserves the real PoW, reconnect and
wrong-chain replacement assertions. Existing 90 s outer bound, 100,000
nonces per block and 10 s condition deadlines remain explicit.

This is a P2-03/P2-07 **candidate test, not a completed runtime result**. It
uses no H2 backup or reservation, cannot qualify H3/H4, does not test an actual
immature rejection or mature spend, and cannot qualify ASIC, D07 or release.
Run the existing profile-binding CI entry against this exact code; record
actual observations only after success. No new production code or wallet
logic is introduced.


## 14. P2-07 attribution consumer and P2-08 compact reward recovery candidate

The existing profile-binding scenario now additionally compares the node's
reward-attribution RPC against the independently derived amount and actual
merging block, reopens the populated PQ directory before connecting any peers,
and compares the exact same UTXO entry (script, amount, coinbase flag and
accepting DAA) on two additional fresh, independent local PQ nodes. Both fresh
nodes are verified against the compiled identity and initially empty current
UTXO index. Mining pauses while all three converge to the recorded sink and
stable virtual score. The single existing condition-wait helper is reused for
all four observations; every wait retains its 10-second bound and diagnostic
state, and the 90-second scenario bound is unchanged. Template cache lifetime
is set to zero as in the existing three-node baseline, not a PoW or monetary
validation override. No new network framework, database, wallet or dependency.

This is test-only candidate evidence, **NOT RUN on the new SHA**. The test
covers one isolated blue reward, persisted restart and fresh synchronization;
it is not an ordinary signed payment, controlled reorg, pruned-history recovery,
full DAA stall/recovery measurement, H2/H3/H4 or actual ASIC qualification.
The previous receipt sections and their exact-source runtime limits still apply.


## 15. P2-08 bounded partition and catch-up candidate

Extend the existing real-PoW PQ fixture, with no new production path or
dependencies. At the first shared checkpoint all three independent nodes have
the exact A reward. Stop node 3, retaining its directory; mine one additional
real kHeavyHash block on node 1 with the previously specified B payout. The
new coinbase must contain exactly the B reward of 4,400,000,000 sompi (version
1, commitment 0x08 repeated 32 times). Compare both exact outpoints on nodes
1 and 2 at the advanced sink, including the original entry's unchanged DAA
score and the new entry's actual accepting score. Reopen node 3 in isolation
and require its old checkpoint before reconnecting. Explicitly reconnect and
require exact equality of the advanced two-entry ledger and virtual score.
The existing condition wait now returns the expected entries in declared
outpoint order; it does not treat index ordering or equal tips as money state.
No added time allowance, validation override, synthetic UTXO or separate harness.

This remains **NOT RUN** on the new candidate and is software-only partition
recovery, not a competing-branch reorg, signed payment, covered H3/H4 or ASIC
qualification. Integrate the nonoverlapping Core snapshot 2b65b2669a12c064a01aef3934eb73221bdc48be
in the same commit (inherited CI and WASM example only), preserving both
parents and avoiding a second CI restart for a parent-only merge.


## 16. P2-08 authoritative read errors and history capability candidate

The current node RPC read adapters used `unwrap_or_default()` on index
`StoreResult` for address UTXO and balance queries. The existing index
proxy can report a failed task/read as an error; swallowing it fabricated
a successful empty view. Preserve the existing database-error mapping
already used by the script-version query, with a single private result
mapper reused by those three read paths. Successful empty maps retain
their previous semantics. This changes failure reporting only, not
index keys, persistence, monetary rules or consumer schemas. The scoped
unit regression distinguishes returned errors from successful empty maps;
it is not a live disk-fault injection.

Extend the current PQ three-node fixture at the advanced checkpoint:
compare selected-chain history from the previous known block, its
accepting block/transaction IDs, and the distinct current virtual reward.
The latter is not selected-chain acceptance history yet. Reject a
deliberately absent history checkpoint and block hash on all three nodes.
Record actual pruning point and compare bridge balances with the two
independently expected reward amounts. The missing-hash case is not a
pruned-range test; full archival coverage, real reorg and covered-wallet
H3/H4 remain unqualified. No history service, extra index or wallet.
The current tests are **NOT RUN** until the exact candidate executes.
Consumed nonoverlapping Core snapshot `f31c43610b069f9cf5ad1223e83fef0e2ec21175`; root manifest, inherited
CI, transport, connection and pruning/index tests remain parent-owned.


## 17. P2-02 selected-profile DAA component qualification candidate

Use the existing `SampledDifficultyManager` and existing temporary
header/ghostdag stores; no changes to consensus production code, profile
constants, proof of work or monetary rules. The actual selected sample
interval is 4,000 ms (40 × 100 ms), minimum window 150, full window 661.
Test the below-minimum parent/genesis fallback and independent compact-target
expectations for equal bits across controlled timestamp windows:

| Case | Samples | Input bits | Sample spacing / extra gap | Expected bits |
|---|---:|---|---|---|
| Nominal | 150 | 0x20080000 | 4,000 ms | 0x20080000 |
| Low hashrate | 150 | 0x20080000 | 16,000 ms | 0x20200000 |
| Stall | 150 | 0x20080000 | 4,000 ms plus 31 nominal window durations | 0x207fffff (profile maximum) |
| Recovery | 661 | 0x20200000 | 1,000 ms | 0x20080000 |

All inputs use the same compact exponent; expected mantissas follow the
independent interval ratios, including the profile maximum 2^255−1.
The test prints actual synthetic window spans and returned bits. This is
deterministic algorithm coverage, not a measured network hashrate,
actual stall/recovery runtime, or a proposed public difficulty parameter.
The existing Mining Baseline workflow now executes the exact new DAA
case and the index-error regression, with nonzero named-test checks.
Both are **NOT RUN on this candidate**. Runtime DAA, ordinary spend,
actual ASIC, covered H3/H4 and public D07/H6 are still separate gates.


## 18. P2-07/P2-08 real-PoW reward reorganization candidate

The existing profile-binding integration target gains one separately filtered
scenario, `pq_reward_reorg_recalculates_virtual_entry_score`. Two isolated
PQ nodes share one normally admitted block, mine distinct sibling blocks
with different payout commitments, then extend the competing branch to
strictly greater blue work. Every block uses the existing real kHeavyHash
solver and ordinary RPC admission; no synthetic UTXO, validation bypass,
new production dependency or network framework. Explicit delivery of the
valid branch bodies makes the consensus reorganization deterministic and
separates this assertion from the existing P2P/reconnect scenario.

The old selected-chain coinbase outpoint must disappear even though its
block remains retrievable. The replacement coinbase rewards the same common
source, with a different transaction ID. The winning tip's coinbase retains
its amount/script but is reaccepted in the virtual view with the additional
blue block's DAA contribution. Require the actual removed/added chain path,
exact indexed reward entries, matching reacceptance score on both nodes and
recomputed maturity threshold. The checkpoint helper additionally waits for
the selected-parent coinbase's current entry score so a stale index cannot
satisfy a same-sink assertion. Each profile test runs separately with exact
nonzero test-count checks in Mining Baseline.

This candidate is **NOT RUN** on this source. It qualifies neither actual
P2P competing-branch delivery nor signed payment reorg/spend, wallet H2/H3/H4,
pruned-range recovery, physical ASIC, D07 or public release. The existing
Core two-node signed-payment and VM-calibration tests remain the single
producer of their respective component evidence; do not duplicate them here.


## 19. P2-04 bounded resource evidence candidate

Reuse C's existing `pq_payment_two_node_relay_and_spend` scenario for
Mining's resource observation; do not add a competing wallet signer or
mempool test. The focused Linux workflow resolves the exact release test
binary from Cargo's build output, hashes it and the canonical corpus,
then runs the single named test under GNU time. Compilation is excluded.
Record elapsed time, user/system CPU time, maximum resident memory, host
CPU/memory information and the runner's loopback RX/TX byte deltas. Both
traffic directions are recorded separately and include all activity on
the runner's loopback interface, not just one daemon or the P2P protocol.
The existing test mines real kHeavyHash blocks with an ephemeral in-memory
`PaymentKey::generate()`, waits for the profile's maturity interval, then
requires two actual coinbase UTXOs from the node's indexed view. It signs a
compact PQ payment, checks invalid output/domain/signature cases, verifies
normal admission and peer relay, observes recipient and change UTXOs, spends
the received output back, and exercises the existing six-input mass boundary.
There is no preallocation or direct UTXO insertion. The key is not persisted
or backup-covered, so this is a real software-only funded/relay/spend scenario,
not H2-covered H3 or H4 restore evidence. It filters mature entries but does
not replace the exact before/at/after maturity-boundary qualification. No
fabricated bandwidth/TPS target.

Run the existing uncached VM calibration binary twenty times with one
iteration per case. Preserve raw JSON samples and per-case/scenario
min, nearest-rank p50/p95 and max elapsed nanoseconds, including its
existing valid, invalid-signature and malformed-length scenarios.
This is VM transaction-case time, not network latency; malformed
witnesses need not execute signature verification. These samples and
process-level measurements are provisional development-host observations,
not per-node RAM estimates, a long-running stress result, or a release
resource-policy selection. All outputs are preserved in the existing
Mining Baseline artifact. No new runtime dependency or test framework.

Current measurements and new reorg runtime checks remain **NOT RUN**
until their actual results are available. H2 covered-key/backup evidence,
H3's covered payout, H4's durable spend/restore, physical ASIC, approved D07
and H6 remain external joins.


## 20. P2-05 actual Stratum wire candidate and strict payout authorization

The production bridge previously acknowledged any parseable legacy payout in
the authorization handler even when configured for the PQ profile. The later
node template request rejected it. Make the configured PQ requirement
available through the existing API trait, and validate the raw destination
with the canonical address codec before successful authorization or mutation
of the job generation. A wrong class, prefix or malformed compact address
gets an explicit JSON-RPC error; legacy bridge behavior is unchanged. A
rejected request leaves an existing valid authorization unchanged.

The additional exact-test scenario uses the actual loopback TCP listener,
JSON-RPC subscribe/authorize/notify/submit handlers and verified node
connection. It checks legacy-payout rejection, the wire pre-PoW hash and
timestamp against a separate node template, real canonical PoW submission,
idempotent same-job retry, stale-job rejection after changing payout A to B,
and the actual reward outpoint paid to A by B's accepted block. No synthetic
funding, validation override, new dependency or device claim. The software
client selects the existing Bitmain-compatible legacy notification layout;
physical ASIC firmware/username support remains NOT RUN. The new native test
and runtime outcome are NOT RUN on this candidate.

A follow-up source review found that repeated subscribe could rotate the
extranonce or change miner mode while old jobs were still authorized. The
existing subscription handler now preserves mode/extranonce after successful
authorization. The same application can subscribe again with the existing
subscription result; a different application must reconnect. This is a
connection invariant shared by the retained Stratum formats, not a new mode
or a new job/session store. The wire fixture checks both replies before
submitting its original job. This follow-up remains NOT RUN.


## 21. P2-05 lost acknowledgement and unmerged-tip reconciliation candidate

The selected tip is already accepted but `GetCurrentBlockColor` deliberately
fails until a merging chain block exists. Do not confuse absence of a reward
color with absence of the submitted block. Reuse the existing verified
connection and DAG-info query: the exact current sink establishes observation;
otherwise require the existing successful merged-context query. A header-only
or merely stored side block does not establish that result. Reward color and
maturity remain separate checks. Both immediate uncertainty and later retry
use the same observation method.

Extend the real TCP fixture with a test-only adapter that discards the first
successful node submission reply, then makes the first reconciliation
unavailable. The miner must receive an unconfirmed response, observe that
the real unmerged tip has no color, retry successfully through the real
production observation method, and receive the cached duplicate reply without
another submission. The next distinct block proceeds normally and the
existing indexed reward and independent color assertions still apply.
The fault is injected at the bridge adapter boundary, not at TCP packet level.
No production dependency, new service, monetary change or hardware claim.
This candidate remains **NOT RUN** pending native execution.

Incorporate the nonoverlapping Core snapshot `534bfe67a4b3914d7b74a689a89148b1f877252c` in the same commit.


## 22. P2-09 development evidence preservation candidate

Preserve the exact profile integration executable that runs all three named
checks (fresh sync/restart, reward reorg, Stratum wire), plus the exact signed
relay test and VM calibration executables already used by the focused
workflow. The tests execute the retained copies, rather than rebuilding them
later for upload. Keep the actual checkout SHA/tree, toolchain, host,
Cargo.lock/protocol/corpus digests and independent genesis JSON.
The artifact name now uses the checked-out PR head, not its merge-ref SHA.

Every successful reward checkpoint records public JSONL: sink, virtual DAA,
canonical outpoint, receiver, script version/bytes, integer amount and actual
entry/maturity context. Atomic values/scores are decimal strings. These
observations are not wallet ownership, backup or full history. Preserve
only the public frozen corpus (explicitly synthetic test keys, never fund)
and public ledger observations; no runtime wallet seeds, backups or
database dump. Retain same-source Linux release node/bridge binaries with
CLI version smoke and a checksum manifest. Their separate `built-cli`
label is intentional: the in-process qualification harness does not prove
external-process equivalence. The existing CI artifact is the only delivery
mechanism; no new release/backup service or publication.

These changes are a development evidence candidate, **NOT RUN** on this
source. Full preserved populated B data, H2-covered funding and H4 restored
spend, actual ASIC, selected release parameters and unchanged H6 release
artifacts remain open with their existing owners. Consumed nonoverlapping
Core snapshot `392de506ef1d1e3f35845ff6b03b2ba1cf9e5a08` (consensus tests/logging and services handoff only).


## 23. Current head and P2-05 reconciliation review (7 December 2026)

Current Mining implementation checkpoint before Core intake:
`25f5e2917a5ab367119c897369a3fbcf4e98050f`.
The previous §21–22 Core references are historical checkpoints, not the
current base. The latest Core candidate is `5bae279aa707a640c571639dec6fb08522171281`, based on Sync #29
`84d7a2a1b3641e353fda9cdd9a243d7bc7e1c0e1`; its delta from the current Mining checkpoint is
limited to three non-overlapping execution/CI files and is consumed below.

A final bridge lifecycle review found three edge cases in the uncertain
submission path. A local duplicate-guard rejection was previously stored as
the same `Unconfirmed` state as a lost transport acknowledgement. If the
first observation was unavailable, a later retry could misclassify that
already-attempted duplicate as a newly accepted share. The state now preserves
the actual submitted hash, duplicate origin, nonce and blue score. A confirmed
duplicate becomes stale and is not credited; a confirmed lost acknowledgement
credits share and block accounting exactly once.

Reconciliation now atomically claims the `Unconfirmed` state as `InFlight`
while querying the node. Concurrent retries cannot both credit the same
accepted block. If observation remains unavailable, the exact original state
is restored for a later retry. Refreshing a guard outcome also moves its key
to the FIFO tail; otherwise a recent entry at the front could hide older
expired entries behind it and defeat TTL pruning. The normal accepted path,
immediate lost-ack recovery and delayed retry share the same block-confirmation
and share-accounting helpers.

Focused regression coverage was added for atomic claim/retry, duplicate-origin
preservation, FIFO expiry, and worker/overall accepted-share accounting. The
existing TCP fault-injection test still exercises a real accepted block with
a lost adapter reply and an unavailable first observation. All these native
tests remain **NOT RUN** on this source until the exact-head workflow executes.

## 24. Twenty-pass implementation/review matrix

| Pass | Boundary reviewed | Outcome |
|---:|---|---|
| 1 | Scope, ownership and changed-file boundary | 28 changed paths within Mining's delegated boundary; no Core/Wallet implementation ownership copied |
| 2 | Sync #29 → Core #33 → Mining ancestry | Latest parent intake checked and updated |
| 3 | PQ identity configuration and reconnect | Source-reviewed; trusted expected identity required |
| 4 | Data-directory marker and reset ordering | Source-reviewed; mismatch preflight precedes reset |
| 5 | Genesis bytes and independent reference | Independent genesis and emission references; no public D07 claim |
| 6 | Blue reward output accounting | Independent integer ledger test retained |
| 7 | Red reward aggregation and non-DAA exclusions | Covered by reward-ledger component cases |
| 8 | Strict PQ output destinations | Shared compact script contract checked |
| 9 | Reward ownership and actual UTXO indexing | Existing real-PoW node/index scenario retained |
| 10 | Maturity context and DAA entry score | Recorded separately; spend maturity not claimed |
| 11 | Sampled DAA threshold/slowdown/stall/recovery | Independent compact arithmetic and component test added; live measurement NOT RUN |
| 12 | UTXO-index error versus successful empty result | Error-preservation regression added |
| 13 | Three-node persistence and restart | Existing isolated-node scenario retained |
| 14 | Partition and catch-up after restart | Exact old/new reward ledger comparison added |
| 15 | Selected-chain history and missing checkpoint | RPC history/capability scenario added; pruning not claimed |
| 16 | Competing-branch reward reorganization | Real PoW, normal RPC admission and maturity-context regression added; runtime NOT RUN |
| 17 | Stratum payout authorization and mode lifecycle | Compact address validation and subscription freeze added |
| 18 | Wire pre-PoW identity, submit retry and duplicate classification | TCP fault-injection scenario plus atomic retry-state regressions |
| 19 | Share/block metrics, duplicate TTL and resource sampling | Idempotent accounting/FIFO tests and bounded resource workflow |
| 20 | Artifact integrity and release boundary | Exact test binaries/checksums/public evidence candidate; H6 not claimed |

These are 20 distinct source/test/workflow review passes, not 20 runtime
passes. Source and arithmetic checks do not replace compilation or execution.
No CI result is inferred from a queued/pending state.

### Remaining owner-gated evidence

H2 covered wallet/backup/reservation remains W-owned. H3 funded reward and
H4 signed spend/restore require the actual H2 destination and Core's common
money path. A software Stratum client does not qualify a physical ASIC.
Actual pruned-range recovery, signed P2P competing-branch spend, full-window
live DAA/resource measurement, approved D07 economics and H6 publication
remain unqualified. Preserve these as explicit NOT RUN rather than replacing
them with synthetic keys, short test maturity or CLI version smoke.


## 25. Latest Core intake and definitive submit-rejection precedence (7 December 2026)

The Mining branch consumed the current Core #33 head `86d38e502fbdc12da425e5bf51f70f346c07b9a7` as a normal
two-parent merge, preserving Mining's existing files and combining the two
non-overlapping changes to `rpc/service/src/service.rs`. The Core delta from
the previously consumed `5bae279a` contains 14 commits across seven paths.
No cherry-pick, force-push, dependency deletion or ownership transfer was used.

A final P2-05 review found that the error path queried DAG presence before
classifying an explicit `SubmitBlockReport::Reject`. A block already present
from an earlier attempt could therefore make a new `Reject(BlockInvalid)`
look like a lost acknowledgement and credit a second share. Reconciliation
now runs only for ambiguous transport errors and the local duplicate guard.
Explicit `BlockInvalid`, `IsInIBD` and `RouteIsFull` reports are handled as
authoritative node rejections and cannot be converted to accepted shares by
a positive DAG lookup. A focused regression covers all three explicit
rejections plus timeout and local-duplicate reconciliation eligibility.

The production share path also finalizes the cached in-memory header hash after
setting the submitted nonce. The raw RPC header intentionally omits this cache
and the node recomputes it on ingress, so this is an internal `Block::hash()`
invariant correction, not a claimed cause of the earlier RPC failure. A
regression now verifies the cached hash matches the canonical header hash.

The previous exact-head Mining job failed before executing tests because
Cargo wanted to update `Cargo.lock` while the workflow passed `--locked`.
The committed lockfile has not been guessed at or weakened. The existing
Mining workflow now captures Cargo's resolver diff and stderr after a failed
locked gate, restores the original lockfile before artifact upload, and
retains `--locked` on all qualification commands. The exact resolver delta
and any resulting lockfile correction remain pending that diagnostic run.

No new H2-covered payout, funded H3, mature H4 spend/restore, physical ASIC
G5, approved D07 economics, pruned-history recovery or H6 release evidence
is claimed. These remain owner-gated or NOT RUN under the existing plan.


## 26. Current Core parent refresh (7 December 2026)

Core #33 advanced from `86d38e502fbdc12da425e5bf51f70f346c07b9a7` to
`279a3e8d79c4387b9494c336baec7ec4de90d9a0` in four commits across two paths:
`.github/workflows/upstream-sync-package-trial.yml` and
`build-info/build.rs`. The Mining branch consumes this exact Core head as
its second parent. The workflow now selects the full set of relevant workspace
consumers, and the build-info entry point calls the retained manifest resolver
directly. Neither path overlaps Mining-owned files; no Mining implementation
was replaced and no Cargo dependency or lockfile change was introduced by
this parent refresh.

This supersedes the parent SHA recorded in §25; the earlier integration and
its submit-rejection/hash-invariant fixes remain unchanged.


## 27. CI path coverage for the current parent (7 December 2026)

The Mining Baseline and PQ core workflows now include `build-info/**` in
their relevant path filters. Core #33's current parent refresh changes the
build-info crate, which is a workspace dependency of the native qualification
targets; those changes must therefore trigger the same locked build/test
gates rather than relying only on a generic Tests workflow. The change is
limited to existing workflow filters; no new job, dependency or service was
introduced.


## 28. Immutable profile override boundary (7 December 2026)

A final P2-01 review found that the generic `override_params_file` path can
change consensus parameters such as blockrate, maturity, emission, DAA and
pruning while leaving the compiled Chain ID and genesis hash unchanged. That
would let two nodes pass the existing identity check while running different
rules. The PQ devnet startup now rejects external parameter override files
before creating or opening its profile directory. Builds with
`devnet-prealloc` also reject preallocated UTXOs for this profile, preserving
the no-premine boundary. Regression tests cover the CLI override rejection
and verify it has no directory side effect; the preallocation guard has a
feature-gated test. The selected provisional values remain compiled in
`pq_devnet_params()` and documented in §7; no profile fingerprint, registry
or new configuration service was introduced.


The Mining Baseline workflow's startup-test expected count now includes both
new PQ override regressions. It also runs the feature-gated
`devnet-prealloc` rejection test explicitly, rather than leaving that guard
covered only by a test that may not compile under default features.


## 30. Correct focused startup test count (7 December 2026)

The earlier six-test correction was incorrect. The filter matches the
`args::pq_network_tests` module path itself, so it includes four
default-feature argument tests (including
`retained_profile_network_settings_are_not_rewritten`) plus the three
`daemon::pq_startup_tests`: **seven tests total**. The preallocation test
is feature-gated and runs separately with `--features devnet-prealloc`.
The workflow correctly asserts seven default-feature tests and one explicit
preallocation test; the exact-head artifact confirms both counts.



## 31. Reward attribution semantics revalidated (7 December 2026)

A block's coinbase output is constructed from its eligible blue mergeset: it
pays the recorded miner destinations of source blocks, not necessarily the
destination currently authorizing the block being mined. The current block's
payout commitment is recorded for its descendants. In the competing-branch
fixture, the common source block records A; both sibling blocks therefore pay
A even though the replacement sibling is mined with current payout B. The
winning child then pays B. The original assertions (`replacement_outpoint`
to A and `winner_outpoint` to B) were correct and have been restored after
checking the production coinbase builder and the real template construction.
The Stratum wire fixture likewise correctly checks that B's block pays the
previous A source reward. No consensus or reward expectation was changed.


## 32. Reproducible independent emission arithmetic (7 December 2026)

The earlier §7 emission totals were independently calculated but were not
reproduced by a committed executable reference. Added
`testing/fixtures/pq_emission_reference.py`: it parses the literal 426-entry
monthly table and selected DEVNET/PQ profile declarations, then independently
computes the 10-BPS ceiling schedule, first/last nonzero month, first zero DAA,
nominal table-slot total and rounding delta. It does not call
`CoinbaseManager::calc_block_subsidy`. The Mining Baseline records its JSON
output and hashes both the script and result; `testing/fixtures/**` now
triggers that workflow. This is still nominal schedule arithmetic, not
accepted/spendable supply, DAG reward attribution or a public D07 decision.


The source-input digest also covers the frozen payment schema and both
independent genesis/emission reference scripts, so the retained evidence
identifies the executable references as well as their data inputs.


The reference also asserts the production table's integer-ceiling conversion,
DAA-to-month calculation and terminal-table clamp, plus the exact DEVNET
inheritance used by `pq_devnet_params()`. A change to either the source formula
or selected profile declaration now invalidates this independent check rather
than silently retaining old arithmetic.



## 33. Side-tip observation boundary retained (7 December 2026)

A proposed extension to treat every `tip_hashes` entry as proof of a submitted
block was rejected after checking the existing P2-05 decision in §21. Only the
current sink or a successful merged-context query establishes the required
observation. A non-sink side tip may still be header-only or merely stored and
must not be credited from DAG-tip membership alone. The implementation and
reorg fixture retain that stricter rule; the existing lost-ack test proves
sink observation before a merger context and successful color observation
after the child block merges it. No broader acceptance inference is added.


## 34. Fail-closed rejection recognition through error context (7 December 2026)

P2-05's definitive rejection check now finds the adapter's explicit
`Block rejected by node:` marker even when an outer transport/context error
prefix is present. Reconciliation eligibility fails closed for every explicit
node rejection, including a future reason not yet mapped to a Stratum response;
known `BlockInvalid`, `IsInIBD` and `RouteIsFull` retain their existing
invalid/temporary handling. Regression coverage includes a nested explicit
rejection and an unknown future reason. This prevents a prior matching DAG
hash from turning an authoritative refusal into an accepted share.


## 35. Current Core parent refresh — 7 December 2026

Core #33 advanced from `94215cd25755460c7951280a8e0bafb2b0ad1905` to
`410e883abd4e3fcca85aee551e141291a1381b68` in two commits across four files. The delta is formatting-only:
three unrelated consensus/RPC test files and two rustfmt changes in
`rpc/service/src/service.rs`. The Mining branch consumes this exact Core head
as its second parent. The two RPC formatting changes are applied to the
Mining-owned service file without dropping its index-error propagation,
loopback AddPeer guard or transitional-IBD check. The remaining Core files
are inherited unchanged from the current parent. This supersedes §26's
`279a3e8d` parent.

## 36. Exact-head native qualification and timeout diagnosis

Mining HEAD `f3b511d496093dd11bf2a59ca7d067c413534719` ran in
[Actions run 47794694113](https://github.com/qaspa-org/qaspa/actions/runs/47794694113).
The artifact `mining-network-f3b511d4` was successfully uploaded. Steps 1–15
passed, including eight coinbase tests (one inherited ignored test), sampled
DAA recovery, index-error propagation, the three-node simnet reopen baseline,
seven PQ startup tests, one feature-gated preallocation test, 119 bridge
component tests, real PQ profile/reopen/replacement, real-PoW reward reorg,
and the Stratum wire/lost-ack/re-authorization scenario. Step 16 was cancelled
while compiling the relay/resource test binary; steps 17–19 were skipped.
This is **not** a relay/resource PASS and not a code-test failure.

The native job's 45-minute timeout was exhausted after runner setup/queue time
and the completed preceding gates. The Mining Baseline timeout is raised to
90 minutes; no test is removed, weakened or changed from `--locked`. The
failure-only Cargo resolver diagnostic remains in place and now writes a
normal newline-terminated status file. The next exact-head run must complete
steps 16–20 before the relay/resource evidence is claimed.

## 37. Stratum ASIC mode consistency

A final P2-05 review found that job parameter construction recognized
IceRiver/IceMining/ICM identifiers case-insensitively, but the subsequent
notification branch used a case-sensitive `contains("IceRiver")` check.
The same client could therefore receive one wire format for its initial job
and a different format for subsequent jobs. ASIC mode detection is now
centralized and case-insensitive across extranonce selection, initial jobs,
subsequent jobs and notification framing; the BzMiner/IceRiverMiner
large-job regex is case-insensitive as well. A focused regression covers
mixed-case identifiers. No Stratum protocol, consensus or payout semantics
are changed.

## 38. Locked dependency resolution revalidated

The earlier `--locked` failure is resolved in the current parent stack.
The Mining `Cargo.lock` matches current Core's lockfile plus the single
expected `kaspa-testing-integration` dev-dependency edge for
`kaspa-stratum-bridge`. The exact-head native run passed all locked Cargo
commands through step 15; the only incomplete command was the step-16
integration-test binary compilation stopped by the 45-minute job timeout.
No dependency was removed and `--locked` remains enabled.

## 39. Current Mining E2E and parent-stack checkpoint — 7 December 2026

Snapshot taken at Mining HEAD `87b7b9f4339c02d365258eb638c5d7957ac49425` (PR #34, Draft). This section supersedes the older live-branch status in §35–38 without rewriting the historical results recorded there.

### Native evidence

- The latest completed **Mining Network Baseline** run is [47814202508](https://github.com/qaspa-org/qaspa/actions/runs/47814202508), on source SHA `fca091622293db94fe9900b0e2778274928a30a4`, conclusion **success**. The job completed the real profile/reopen/replacement, reward reorg, Stratum authorize/submit/reauthorize, signed two-node PQ relay/spend, 20-sample uncached PQ VM calibration, same-source CLI build/version checks, and artifact upload. The failure-only Cargo resolver-diff step was skipped by its `if: failure()` condition; this is expected, not a failed test.
- The workflow artifact for that run was uploaded. The run is a real PASS for that SHA and that workflow only.
- No workflow runs are currently returned for the exact Mining HEAD `87b7b9f4339c02d365258eb638c5d7957ac49425`.
- The separate general **Tests** run [47814202470](https://github.com/qaspa-org/qaspa/actions/runs/47814202470) and **PQ core qualification** run [47814202503](https://github.com/qaspa-org/qaspa/actions/runs/47814202503) remain queued on `fca09162`. Queued is not PASS; neither result is promoted to the current HEAD.

### Source applicability

The compare from `fca09162` to this Mining HEAD contains 26 commits limited to workflow files, README/product/research documentation and the research-only Python hash-queue model fixture. No Rust runtime source or Rust test file changed in that interval. Therefore the Baseline PASS remains relevant evidence for the unchanged Mining implementation, but it is **not** an exact-current-HEAD CI result and does not qualify the changed workflow definitions.

### Parent stack and merge gate

At this snapshot:
- Sync #29 head: `4d0f2d20fbcb909b5ebd6fb3a88e2974460f52ae`.
- Core #33 head: `9e89aad7d26a804b29be4f24310e3e4cb42cf144`; Core is 7 commits behind current Sync.
- Mining #34 head: `87b7b9f4339c02d365258eb638c5d7957ac49425`; Mining is 134 commits behind current Core from merge base `410e883abd4e3fcca85aee551e141291a1381b68`.
- PR #34 remains Draft and GitHub reports it not mergeable. No independent APPROVED is claimed.

Do not merge or force-update the child around this dependency chain. Reconcile Sync → Core first, then perform the ordinary two-parent Core → Mining intake and resolve the overlapping source files.

### Required Stratum merge invariants

The source review recorded on PR #34 must be preserved during that intake:
- Wallet-scoped worker statistics and duplicate identity (`wallet|worker`), while retaining Mining's full submitted-header `Hash` rather than reverting to a nonce-only key.
- Mining's `Unconfirmed` state, actual submitted fallback hash, and atomic unconfirmed claimant/reservation.
- Sync's timestamp-generation FIFO (`VecDeque<(String, Instant)>`) so outcome refresh/forget does not perform an O(n) `retain` while holding the shared submission mutex.
- The parent tests for wallet separation, concurrent reservation, refreshed-generation TTL pruning and oldest-live capacity eviction, alongside Mining's fallback/lost-ack tests.

No public-network, funded-wallet H2/H3, production release, or full-PQ-state claim follows from these development-only results.

## 40. Parent refresh and stale-run cleanup follow-up — 7 December 2026

Snapshot at Mining PR #34 head `38a8b0233ddd97005943af746fbf072306292a16`.

- Sync #29 head is `875fde594cd939a5ccbe7e5e136eb6286f461730`, based on current master `53600bc7d926a7c696b9f3867603d1edd15f4cf0`.
- Core #33 now contains Sync as its second parent: Core merge commit `7792bbcbcf27d20748bd235aeb097b2d5155fa96` has parents Core `a25573b3e0a24e7159b14ac6329348ef0698d9c6` and Sync `875fde594cd939a5ccbe7e5e136eb6286f461730`. The branch comparison reports Core 0 commits behind Sync.
- PR #34 still reports its cached base SHA as `410e883abd4e3fcca85aee551e141291a1381b68`; current Core is newer. Its synthetic merge ref is therefore still the old merge against Core `76ce7d21` and Mining `fca09162`, not a valid current-parent integration result. Do not use that old merge tree or merge #34 until GitHub recalculates the PR against the current Core head.
- Stale-run cleanup workflow failure `47856654481` was diagnosed: an empty status bucket omitted `workflow_runs`. The workflow now treats missing/non-array buckets as empty and filters malformed entries. A later run `47857525927` was queued for the guarded implementation; it is not yet a PASS at this snapshot.
- The prior Mining Baseline PASS on `fca09162` remains the latest real native evidence; it does not qualify current workflow changes or the current exact head. The general Tests and PQ core runs remain queued on that older SHA.

Next required operation: refresh PR #34's base snapshot against current `mvp/core`, then use the resulting exact two-parent merge context to reconcile shared files. Preserve the Stratum invariants in §39 and run the current-head gates before removing Draft status.


## 41. Current exact-head checkpoint — 8 December 2026, 16:02 EET

This section is the latest live snapshot and supersedes the older current-state descriptions in §§39–40 and earlier PR-body checkpoints. It does not rewrite historical results.

### Source, parent and review state

- Repository: `qaspa-org/qaspa`; PR [#34](https://github.com/qaspa-org/qaspa/pull/34), branch `mvp/mining-network`, base `master`.
- Current code-bearing HEAD: **`27ea2316ae354b98570e910aa986eac87d793b36`**. Base/master: **`ae341d771216d7c165e356e673a3cf06b1b9cdfa`**. Git compare: **203 ahead / 0 behind**, merge base is the current master commit. GitHub reports the PR open, ready for review and mergeable at this snapshot.
- All **4/4 inline review threads are resolved** (3 outdated, 1 current). There is **no independent APPROVED review** yet. Do not merge or bypass required review/branch protection.
- The standalone PR diff at this snapshot contains 33 implementation/fixture paths. This documentation update adds the Mining execution card and execution navigation as documentation-only paths; it does not change runtime source, test code, manifests or workflows.

### Changes after the previously qualified combined candidate

- `f2fb51aa` classifies reconnect/identity failures that occur before submission as `BLOCK_NOT_SENT`. Those failures release the reservation for a genuine retry; a block actually sent with an ambiguous/lost acknowledgement must still remain `Unconfirmed` and reconcile by the original full header hash.
- `32f6e17a` changes the profile-binding test's error assertion to `.expect_err()` after strict Clippy rejected `.err().expect()`; it does not weaken the assertion or change production behavior.
- `27ea2316` hardens the H3 offline converter. It now verifies `receipt.sha256`, requires `node-data.sha256` to enumerate exactly the retained files with matching hashes, and binds the sole `pq-profile` marker to the receipt's Chain ID/genesis. Synthetic tests cover changed, missing and extra files, a bad receipt hash, an empty manifest and a foreign marker. The retained older H3 artifact passes the converter; a one-byte node-data mutation is rejected.

### Exact-head CI at this snapshot

| Gate | Run | State at capture |
|---|---:|---|
| General Tests | [48077578467](https://github.com/qaspa-org/qaspa/actions/runs/48077578467) | In progress. WASM32 test, no_std and WASM32 check passed; Lints, Test Suite, WASM SDK build, Check and Linux Release were still running. |
| Mining Network Baseline / H3 | [48077578698](https://github.com/qaspa-org/qaspa/actions/runs/48077578698) | In progress; local profile/bridge/persistence/reward job running. No new exact-head H3 PASS yet. |
| PQ Core | [48077578600](https://github.com/qaspa-org/qaspa/actions/runs/48077578600) | Native qualification in progress. |
| ML-DSA E2E | [48077578454](https://github.com/qaspa-org/qaspa/actions/runs/48077578454) | Unit tests passed; integration tests running; nightly Wallet Core Fuzz skipped by its schedule condition (not a PASS). |
| Sync Package Trial | [48077578647](https://github.com/qaspa-org/qaspa/actions/runs/48077578647) | **7/7 PASS**, including Rust 1.88 MSRV, Linux/Windows package builds, macOS/Windows TLS, SDK/pool contracts and ML-DSA/airgap. |
| Stale-run cleanup | [48077578887](https://github.com/qaspa-org/qaspa/actions/runs/48077578887) | Success. |

The current candidate is not fully qualified while Tests, Mining Baseline, PQ and ML-DSA integration are running. Queue/in-progress/skipped is never promoted to PASS.

### Previously qualified H3/H4 — exact source limits

The last fully qualified combined Mining/Wallet candidate remains:

- Mining source: **`d7079f7ffcedb45ec83fa376702c71f8d395acb6`**.
- Mining Baseline [48046976893](https://github.com/qaspa-org/qaspa/actions/runs/48046976893) — PASS; H3 artifact [16165891400](https://github.com/qaspa-org/qaspa/actions/runs/48046976893/artifacts/16165891400). Independently verified 66/66 artifact-input hashes and 34/34 node-data hashes; real kHeavyHash/production-bridge accepted reward of 4,400,000,000 sompi to the H2-covered payout, entry DAA 2, maturity DAA 12.
- Mining PQ [48046976758](https://github.com/qaspa-org/qaspa/actions/runs/48046976758) — PASS; general Tests [48046976908](https://github.com/qaspa-org/qaspa/actions/runs/48046976908) — 8/8 PASS; ML-DSA [48046977009](https://github.com/qaspa-org/qaspa/actions/runs/48046977009) — unit/integration/Docker E2E PASS, nightly fuzz skipped; Package Trial [48046976812](https://github.com/qaspa-org/qaspa/actions/runs/48046976812) — 7/7 PASS.
- Paired Wallet H4 run [48047112333](https://github.com/qaspa-org/qaspa/actions/runs/48047112333) — PASS; H4 artifact [16165529796](https://github.com/qaspa-org/qaspa/actions/runs/48047112333/artifacts/16165529796), 42/42 manifest hashes verified. The real-node rehearsal covered reconnect/resubscribe, reorg, immature-spend refusal, mature spend, receive, backup restore and spending recovered outputs.

These results are valid for the exact `d7079f7` Mining source and its paired Wallet source only. They are not current-head H3/H4 results for `27ea2316`.

### Required continuation and remaining gates

1. Finish the exact-head checks above without cancelling healthy jobs or weakening commands/assertions.
2. Inspect the newly generated H3 artifact from `27ea2316`; verify its receipt and complete node-data manifests with the hardened converter, exact profile marker, covered payout, accepted outpoint, amount and maturity. Record its artifact ID and SHA256.
3. Hand that exact artifact to Wallet #37 and obtain a new H4 result bound to the same Mining SHA/artifact. Do not modify Wallet from this PR.
4. Keep H5 Services under S ownership; it does not block Mining's own bounded completion.
5. Keep these gates explicitly open until separately evidenced: physical ASIC P2-06/G5; full selected-profile pruning/archive-history recovery (short-depth pruning is not full-history qualification); public D07 economics; H6 and public release. No public Mainnet/testnet launch is authorized by this software PR.

This checkpoint distinguishes previous qualified evidence from the current candidate. The next receipt entry must append the actual terminal results and exact artifact identities; do not edit this snapshot after later checks finish.



## 42. Exact-head Mining and Wallet E2E qualification — 8 December 2026, 23:56 EET

This entry supersedes §41's in-progress snapshot without rewriting it. The code-bearing
Mining candidate is PR #34 HEAD `a73bdaa29371cc02828b87c1e5f2888ae4fc1b48`.
The branch was subsequently integrated with current master
`8b8133efa56d998b0e3ad20af5dc639f5e4b9865` by a normal two-parent merge. That
integration and this receipt/card refresh change docs and workflow files only; no
Mining Rust runtime or test source changed. H3/H4 below remain explicitly bound to
the code-bearing SHA, not silently promoted to the later documentation merge head.

### Exact-head CI

On Mining code-bearing SHA `a73bdaa2`:

| Gate | Run | Result |
|---|---:|---|
| Mining Network Baseline / H3 | [48148614571](https://github.com/qaspa-org/qaspa/actions/runs/48148614571) | **SUCCESS** |
| General Tests | [48148615018](https://github.com/qaspa-org/qaspa/actions/runs/48148615018) | **SUCCESS** |
| PQ Core | [48148614988](https://github.com/qaspa-org/qaspa/actions/runs/48148614988) | **SUCCESS** |
| ML-DSA E2E | [48148614904](https://github.com/qaspa-org/qaspa/actions/runs/48148614904) | **SUCCESS** for unit/integration/Docker; nightly fuzz is schedule-skipped |
| Sync Package Trial | [48148614590](https://github.com/qaspa-org/qaspa/actions/runs/48148614590) | **7/7 PASS**, including MSRV and Linux/Windows/macOS package/TLS gates |
| Stale-run cleanup | [48148614676](https://github.com/qaspa-org/qaspa/actions/runs/48148614676) | **SUCCESS** |

The Mining Baseline completed the immutable profile/reopen/replacement, real kHeavyHash
reward, three-node convergence/reopen, signed PQ relay, conflict reorg, Stratum
authorize/submit/reauthorize, short-depth pruning component, 20-sample uncached PQ VM
calibration and artifact retention. The native job's skipped failure-only resolver
diagnostic is conditional cleanup, not a failed test. The short-depth pruning case
does not qualify the selected profile's full 1,080,000-DAA pruning/archive recovery.

### H3 — genuine Mining-to-Wallet handoff

- Mining source: `a73bdaa29371cc02828b87c1e5f2888ae4fc1b48`.
- Baseline run: `48148614571`; artifact: `16213810749`.
- ZIP SHA-256: `e20a43971f58432b9e3f0033422b319959c95e34303004c5a93b3823a309670e`.
- Artifact-input manifest: **66/66** hashes verified.
- Node-data manifest: **34/34** hashes verified; exact file membership, with no missing or extra files.
- H3 receipt SHA-256: `d9db4ea4cac8668e5443da27550c3515d6acb64e3176b229f245d9429f824a4a`; receipt manifest matches.
- Immutable profile marker matches Chain ID `3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d` and genesis `1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8`.
- Actual accepted H2-covered reward: outpoint `ab377766780fecb5e52a449e7574a9f5a96cc80c44741903df69f8833fe6e2c7:0`, amount **4,400,000,000 sompi**, entry DAA 2, containing-header DAA 1, maturity DAA 12.
- Baseline log records `H3 PASS`, persisted snapshot reopen and three-node reward convergence. The retained artifact explicitly labels H4 spend and physical ASIC G5 as outside H3.

The downloaded artifact was independently checked in this run: the ZIP hash, all 66
artifact-input entries, all 34 node-data entries and exact membership, and receipt
hash all match. This is not inferred from a green workflow alone.

### H4 — exact consumer of this H3

- Wallet PR #37 code-bearing HEAD: `edc3abde030008399ce777712b2f2384eea62f70`.
- Wallet Stage B run: [48144353071](https://github.com/qaspa-org/qaspa/actions/runs/48144353071), success.
- H4 artifact: `16214861521`; ZIP SHA-256:
  `386f50c59630a61fa081e4a09f4b004018e3a71711c4d1abc773b99f4748ce8c`.
- H4 manifest: **42/42** hashes verified; embedded H3 receipt SHA equals the exact
  Mining receipt SHA above.
- H4 receipt binds Mining run `48148614571`, Mining SHA `a73bdaa2`, Wallet SHA
  `edc3abde`, the same chain/genesis, payout address and 4,400,000,000-sompi reward.
- Real-node rehearsal: immature spend refused before virtual DAA 12; mature reward
  spent; ordinary pay-with-change and receive succeeded; backup restore recovered
  the expected outputs; recovered outputs were spent. The lost-ack supplement resumed
  the same txid/full hash/witnesses and passed. Wallet's selected-chain watch/reorg
  regression also passed.

The H4 artifact was downloaded and independently checked: all 42 manifest hashes
match, the H3 receipt SHA is exact, and the Mining run/SHA and Wallet SHA in the
receipt are the intended pair. This is H4 for this exact pair only.

### Review and remaining acceptance

All 4/4 inline PR #34 review threads are resolved. Reviewer `artemrootman` is
requested, but no independent `APPROVED` review is present. No self-approval or
branch-protection bypass is claimed.

The following remain deliberately open and are not represented as software CI failures:
- P2-06/G5 physical ASIC: no named authorized model/firmware and real-device evidence.
- P2-08/G7 full selected-profile pruning/archive-history, fresh-node IBD and cursor
  recovery: the short-depth component test is narrower and cannot substitute.
- D07 public numerical economics/release manifest: owner decision and independent
  derivation remain separate from local software qualification.
- H5 Services: separately owned by S; exact-current H5 join remains outside this PR.
- H6/public release: no public launch or release approval is implied.

The latest master refresh also advances CI workflow definitions and the package-trial
path scope. Those workflow changes require their own exact-merge-head checks; they do
not alter the code-bearing Mining/H3/H4 sources above. Do not merge PR #34 until its
required independent review is recorded and current merge-head checks satisfy policy.


## 43. IBD pruning UTXO import integrity hardening — 9 December 2026

This entry records a bounded code correction in Mining PR #34 for the shared inherited
IBD import path. It does not alter MuHash construction, commitment bytes, protocol wire
format or consensus reward rules.

### Source and implementation

- Rust code-bearing source at this checkpoint: `0cdc9651fda1e5dc37100627e6b4d68ff9184dca`; later branch commits are documentation-only checkpoint updates. The code includes the Rust IBD result-type correction, no-cache chunk writes, production duplicate/persisted-store regressions, 10k benchmark and propagated virtual-store clear errors. Bind H3 to the live PR HEAD and its exact Mining Baseline run, not to a historical artifact.
- The implementation history includes `55640163e9c9b11f730c312a837f149bc0a4afed` (duplicate rejection), `8e9e7efdd81140c12f20fb57fd346e12c966ed72` (persisted-store rehash), `2775fdbad327c2eedf8b7d399bba82dc1fcc8aa7` (real RocksDB production-path regression), `29a04386b90d6aa2e6f9ab72321701ce4202fb8f` (10k benchmark), and `7c6668569668836a0b13f55623c46b9d6f1cb6c3` (IBD closure result type).
- Core implementation: `55640163e9c9b11f730c312a837f149bc0a4afed`; persisted-store rehash and test helper: `8e9e7efdd81140c12f20fb57fd346e12c966ed72`; production-path regression: `2775fdbad327c2eedf8b7d399bba82dc1fcc8aa7`; 10,000-entry comparison benchmark: `29a04386b90d6aa2e6f9ab72321701ce4202fb8f`.
- Parent intake: ordinary two-parent merge `73ef482527002aa5010febcc70c1179ef4c1f67f` (Mining `8e9e7efd` + current master `bc8f0e04`).

The import path now:
1. Uses a temporary `HashSet<TransactionOutpoint>` sized from the incoming chunk to reject duplicates within that chunk.
2. Checks each outpoint against the already imported pruning UTXO store to reject duplicates spanning earlier chunks. A DB read error is propagated as an import error; it is never treated as a missing key.
3. Performs all duplicate checks before persisting the chunk and before combining its MuHash contribution.
4. Propagates append errors through the IBD flow. The pruning UTXO stable flag is raised only after the entire import succeeds; rejected/failed imports remain unstable.
5. During the existing 1,000-entry copy pass into virtual UTXO storage, recomputes MuHash from the actual persisted entries and compares it with the authenticated incoming multiset. This adds no second full UTXO-set copy in memory and no additional DB scan. Iterator/write failures and mismatches abort before virtual-state processing proceeds.

### Added regressions and measurement

- `pruning_point_utxo_import_tests::rejects_duplicate_outpoints_within_one_chunk`
- `pruning_point_utxo_import_tests::rejects_duplicate_outpoints_across_chunks`
- `pruning_point_utxo_import_tests::accepts_unique_outpoints_across_chunks`
- `pruning_point_utxo_import_tests::aborts_when_existing_outpoint_lookup_fails`
- `pruning_point_utxo_import_tests::production_append_rejects_duplicates_before_store_or_multiset_mutation` — real temporary RocksDB-backed `TestConsensus`, cross-chunk and same-chunk rejection, unchanged MuHash on failure, and unique control after rejected write
- `pruning_point_utxo_import_tests::measures_duplicate_preflight_overhead_against_streaming_store_write` — 10,000 unique outpoints, previous no-cache streaming write + MuHash baseline versus checked no-cache append, equal final MuHash, measured microseconds without a flaky timing threshold
- `pruning_utxo_multiset_tests::persisted_store_multiset_matches_the_exact_imported_outpoint_set` — positive exact-set control and negative truncated-store assertion
- `pruning_utxo_multiset_tests::import_rejects_a_persisted_store_that_differs_from_the_authenticated_multiset` — real `TestConsensus` import path, writes an extra persisted outpoint and verifies the authenticated empty-genesis multiset is rejected by the production persisted-store rehash

These tests and benchmark are **implemented but not yet claimed PASS** at this receipt snapshot. Exact-head workflows were triggered for `9cb41fa2`: Mining Baseline `48193831632`, PQ Core `48193831710`, Tests `48193831590`, ML-DSA `48193831600` and Package Trial `48193831640`. Check PR #34's live checks for their current states; queued/in-progress is not PASS. Queued/in-progress is not PASS. The benchmark output is retained in the Mining Baseline artifact.

### Scope and limits

This addresses issue [#54](https://github.com/qaspa-org/qaspa/issues/54) as a bounded inherited IBD data-integrity hardening. It does not demonstrate a commitment collision or theft. The per-outpoint persisted-store lookup adds read work during import; the benchmark records the incremental cost against the same no-cache writer path. No-cache writes also prevent a failed chunk from populating cache entries for keys that may not have reached durable storage. Memory remains bounded to the current chunk plus the existing 1,000-entry copy buffer.

This does not close full selected-profile pruning/archive-history recovery, fresh-node IBD/cursor recovery, physical ASIC G5, D07, exact-current H4/H5 or H6.


## 44. Mining MVP B merged to master and exact H3/H4/H5 qualification — 9 December 2026

This entry supersedes the open-PR and historical qualification status in earlier sections. It records the final Mining #34 merge and the exact producer/consumer evidence. Historical sections remain intact as provenance; their old “do not merge” or “pending” statements apply only to their dated checkpoints.

### Merge destination and branch topology

- PR [#34 — MVP B mining](https://github.com/qaspa-org/qaspa/pull/34) is **CLOSED / MERGED** into `master`.
- Source branch: `mvp/mining-network`; final PR head: `97a38771b7c398debd0b7f71505522093f624214`.
- Merge method: **Squash**. Merge commit: `d0412f4e5eeb95e58ac1fc62fc28de1c3386834b`.
- GitHub reports `merged=true`; comparing `master` with the merge commit reports `identical` (0 ahead / 0 behind).
- Parent chain: Sync #29 and Core #33 were already merged into `master`; PR #40 merged `master` into the Mining child branch; PR #34 then merged the Mining feature into `master`. These are distinct directions and are not interchangeable.
- After the squash, comparing the old source branch to current master reports divergence because the source branch retains its original commits and the target has a new squash commit plus later documentation-only updates. The merge commit remains an ancestor of current master. This is expected because squash creates a new target commit; it does not mean the PR's file changes are absent. **Do not merge `mvp/mining-network` into `master` again.** Verify the merge commit/tree instead. Retire the source branch only as a separate cleanup after checking for dependents.

### Exact Mining qualification — source `97a38771`

| Gate | Run / result |
|---|---|
| Mining Baseline / H3 | [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042) — SUCCESS; H3 PASS |
| General Tests | [48224576046](https://github.com/qaspa-org/qaspa/actions/runs/48224576046) — all 8 jobs SUCCESS |
| PQ Core | [48224576134](https://github.com/qaspa-org/qaspa/actions/runs/48224576134) — native SUCCESS |
| ML-DSA | [48224576094](https://github.com/qaspa-org/qaspa/actions/runs/48224576094) — unit, integration and Docker E2E SUCCESS; nightly fuzz schedule-skipped |
| Package Trial | [48224576084](https://github.com/qaspa-org/qaspa/actions/runs/48224576084) — 7/7 SUCCESS |

The Mining Baseline log records:
- Real kHeavyHash and production bridge submission; the H2-covered reward outpoint `ab377766780fecb5e52a449e7574a9f5a96cc80c44741903df69f8833fe6e2c7:0`, amount 4,400,000,000 sompi, entry DAA 2, containing-header DAA 1 and maturity DAA 12.
- Three independent node convergence and persisted snapshot reopen (`H3_SNAPSHOT_REOPEN PASS`).
- Signed PQ relay, conflicting reorg, Stratum authorize/submit/reauthorize and short-depth pruning component evidence. The short-depth component does not qualify full selected-profile pruning/archive-history recovery.
- IBD pruning UTXO import-integrity regressions: 3/3 PASS. The 10,000-outpoint benchmark measured 31,093 μs for the streaming-write/MuHash baseline and 37,102 μs for duplicate-checked import, a 6,009 μs delta on that runner. No flaky timing threshold was imposed.

### H3 artifact integrity

- Artifact `16249431026`, name `mining-network-97a38771b7c398debd0b7f71505522093f624214`.
- ZIP SHA-256: `bc90e233e9ab68b809ac1cad9ee1e61dc1d945331a899bb14a4f9168bc9a38c6` (matches GitHub artifact digest).
- ZIP CRC passed; artifact-input manifest **66/66** and node-data manifest **34/34** hashes matched; exact manifest membership was present.
- H3 receipt SHA-256: `f1bffb70eeeabe7c83566e666842733e1354d3e875550721c8c486c69529ddbe`.
- H3 explicitly qualifies the software Mining reward and node persistence/convergence; it does not claim H4 spend or physical ASIC qualification.

### H4 exact consumer — Wallet `2893c852`

- Wallet Stage B run [48280402572](https://github.com/qaspa-org/qaspa/actions/runs/48280402572), job [148221289196](https://github.com/qaspa-org/qaspa/actions/runs/48280402572/job/148221289196) — SUCCESS.
- H4 artifact `16272789686`; ZIP SHA-256 `5235bd05dbefc2058a566af55ba5fa2f09a5115cac90addbb5dfcad8da291833`; ZIP CRC passed; H4 manifest **43/43** hashes matched.
- H4 receipt binds Mining commit `97a38771b7c398debd0b7f71505522093f624214`, Mining run `48224576042`, H3 receipt SHA above, and Wallet commit `2893c852227e45c066331c4c97ec33f9e7c43239`.
- Native wallet tests: 246/246 PASS; additional groups: 6/6 and 6/6 PASS.
- Real-node H4 PASS: immature reward spend refused before maturity, mature reward spent, ordinary pay-with-change and receive succeeded, backup restore recovered expected outputs, recovered outputs were spent. Lost-ack supplement PASS: original transaction bytes resumed; duplicate second payment was refused.

### H5 exact consumer — Services `77715f81`

- Services run [48268286593](https://github.com/qaspa-org/qaspa/actions/runs/48268286593), job [148247609072](https://github.com/qaspa-org/qaspa/actions/runs/48268286593/job/148247609072) — actual `H5_JOIN=PASS`.
- Exact producer heads: Mining `97a38771b7c398debd0b7f71505522093f624214`; Wallet `2893c852227e45c066331c4c97ec33f9e7c43239`; Services `77715f8119b5164c76d99866925d3441b0cffa79`.
- Node/SQL/REST/Socket/browser money checkpoint and restart passed; Chromium 7/7, zero skipped/failed/flaky.
- Services PR #35 remains open and is owned separately by S. H5 qualification is not a merge of #35.

### Post-merge and remaining boundaries

Post-merge CI note: the original merge-commit Mining Baseline and Tests runs were cancelled by stale-run cleanup after subsequent documentation-only pushes. Those pushes triggered replacement runs on newer master commits. These docs-only changes do not change the Mining source qualified by H3/H4/H5; nevertheless, query the live master Actions runs for terminal post-merge status. Do not claim post-merge CI complete from earlier PR-event results or cancelled runs.

The following remain outside this bounded software MVP B completion:
- P2-01/P2-02 independent Qaspa identity/Genesis and Qaspa-specific bootstrap release closure.
- P2-06 physical ASIC/firmware accepted-block and reward evidence: **NOT RUN**.
- P2-08 full selected-profile pruning/archive-history, fresh-node IBD and cursor recovery: **NOT QUALIFIED**; short-depth component tests are not a substitute.
- D07 public numerical economics/release manifest: owner approval and independent derivation remain open.
- H6/public release and public launch authorization: **NOT RUN**.

The H3/H4/H5 software money path is therefore qualified for the exact producer set above. This does not claim full Public Testnet/Mainnet readiness or physical-miner readiness.


## 45. Current child-branch integration and exact Wallet head requalification — 9 December 2026

This entry supplements §44 without changing its historical exact-pair evidence.

### Current PR heads and branch ancestry

- Mining #34 remains merged to `master`: final source `97a38771b7c398debd0b7f71505522093f624214`, squash merge `d0412f4e5eeb95e58ac1fc62fc28de1c3386834b`.
- Wallet #37 remains open on `mvp/wallet-storage`; current head is `2f2456e8b0dc610ac96e60f0cf0fec5049257347`. Compared with its previously H4-qualified head `2893c852227e45c066331c4c97ec33f9e7c43239`, the current commit changes only `.github/workflows/wallet-stage-b.yml` and `wallet/e2e/h4_from_artifact.sh`; no Rust runtime source changed in that one-commit delta.
- Services #35 remains open on `mvp/services`, head `77715f8119b5164c76d99866925d3441b0cffa79`.
- Both child branches still have merge base `bc8f0e04983adb68fb9f4f6d0d1bff3ff7835f75`, which predates Mining #34's merge to master. They do not yet contain merge commit `d0412f4e`. Before merging either child PR, merge current `master` into the child branch using a **merge commit**, not squash; then rerun the branch's own checks. This preserves parent/child integration topology.

### Current Wallet qualification

- The previously qualified exact pair remains valid as historical evidence: Mining `97a38771` H3 → Wallet `2893c852` H4 → Services `77715f81` H5. H5 run `48268286593` / job `148247609072` explicitly reports `H5_JOIN=PASS` with H4 run `48280402572` and Mining run `48224576042`.
- Wallet current HEAD `2f2456e8` triggered Wallet Stage B run `48305591087` / job `148309040670`. At this snapshot, native wallet regressions were in progress; binary builds, real-node rehearsal and H4 artifact consumption had not yet completed. Do not call H4 PASS for `2f2456e8` until that run publishes a matching receipt/artifact.
- A Mining Network Baseline workflow also ran on the Wallet child branch: run `48305590893` / job `148309040519` failed during initial evidence capture because the old child checkout lacks `testing/fixtures/pq_emission_reference.py`, which arrived on master with the Mining merge. This is evidence of the branch's stale parent base, not a failure of the already-qualified Mining source `97a38771`. Integrate master into Wallet before interpreting or rerunning this branch-scoped Mining workflow.
- Tests `48305590877` were queued; PQ Core `48305590894` was in progress; Package Trial `48305590958` was queued at the last check.
- After Wallet's exact current H4 completes and the child branch is integrated with master, rerun Services H5 so the H5 receipt binds the final Wallet head and current Mining/master source set.

### Scope boundary

No Mining runtime change is implied by the Wallet workflow-only delta. Do not rewrite §44's exact H3/H4/H5 source identities: they remain valid for the exact producer pair stated there. This section records the newer open-branch state and the additional qualification needed before merging Wallet/Services.

## 46. Mining software continuation qualified through full-depth recovery — 10 December 2026

**Result:** the six Mining/N software continuation rows in the owner card are **PASS** on the exact source below. This closes the controlled-profile software recovery acceptance in #62, including the previously unqualified full-depth P2-08 route. P2-06/G5 physical ASIC execution remains **NOT RUN, owner-deferred and nonblocking**. Wallet #58, Services #55 and the combined persistent pilot #65 retain their separate owners and receipts.

### 46.1 Source, execution identity and integration

| Identity | Qualified value |
|---|---|
| Producer PR | [#62](https://github.com/qaspa-org/qaspa/pull/62), branch `mvp/mining-recovery-e2e` |
| Executed Mining source | `717eea28fafb6667d2a5da6422e4e8f426d4f728` |
| Qualified source tree | `b86a1432bb32a0653c5cdc358a101b15a05c3a55` |
| Base integrated before qualification | `be1ff550bf76acdcb31b2f062a346d2acfda61a2` |
| General CI synthetic merge | `b7e132aa47eff04b757fcdeecb2dee30dae4d68b`; parents are the recorded base and source; tree exactly equals the qualified tree |
| Development Chain ID | `3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d` |
| Development genesis | `1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8` |

Mining and Wallet Stage B check out source `717eea28` directly. Tests, PQ Core, Package Trial and ML-DSA use the recorded synthetic merge, with the same complete tree. This identifies the tested inputs rather than attributing a previous candidate's result to a new SHA.

#65 observed source `7878379faf0223d690e11da71123225c3d2993a5` already has `717eea28` as its second parent, following pilot source `8127c563847cf6957009eaaa013b29aae8905af6`. Preserve the original producer ancestry with a normal merge commit. Do not squash/rebase this producer or reverse-merge pilot implementation into it. The producer result does not replace the pilot's separate combined-source qualification.

**Merge provenance:** [normal merge `0df51edea5844c8e739e3ff16fd417c76a122080`](https://github.com/qaspa-org/qaspa/commit/0df51edea5844c8e739e3ff16fd417c76a122080) preserves parents `be1ff550bf76acdcb31b2f062a346d2acfda61a2` and `717eea28fafb6667d2a5da6422e4e8f426d4f728`. The actual merge tree is exactly `b86a1432bb32a0653c5cdc358a101b15a05c3a55`, the qualified source tree. This receipt is published afterward as a separate two-file documentation update; it does not claim execution of a newly rebuilt merge/docs binary.

### 46.2 Full-depth recovery — actual completed execution

[Mining run 48405850236](https://github.com/qaspa-org/qaspa/actions/runs/48405850236), full-depth [job 148715457789](https://github.com/qaspa-org/qaspa/actions/runs/48405850236/job/148715457789): **SUCCESS**. The job ran from **9 December 2026 22:25:56 UTC** to **10 December 2026 00:08:00 UTC**; completion was **02:08:00 Kyiv**.

The exact ignored test `pq_recovery_tests::pq_full_depth_pruning_archive_ibd_reopen_and_spend` was explicitly invoked with `--ignored --exact --nocapture --test-threads=1`. It executed **once: 1 passed, 0 failed, 0 ignored**, with 101 unrelated cases filtered. Native test time was **6,111.19 seconds**, including cleanup. The subsequent CI grep repeats of the result and final marker are not additional executions.

The test retained **pruning depth 1,080,000** and **finality interval 432,000**, with **1,512,200 valid real-PoW prefix blocks**. Its predeclared budgets remained 10,800 seconds for prefix construction and 14,400 seconds for the complete scenario. Historical timestamps follow the unchanged target interval; PoW, normal block validation and consensus depths remain enabled and unchanged. Live blocks after recovery exercise ordinary current-time payment relay.

| Executed gate | Observed result |
|---|---|
| Prefix construction | 1,512,200 blocks in **3,444,886 ms** (57 min 24.886 s) |
| Actual pruning | Non-genesis pruning point at score **432,000**, with prefix tip score **1,512,200**; old body unavailable in pruned consensus storage and retained in archive |
| Archive cursor | **1,512,198** blocks after the old cursor, **71,259 ms** |
| Fresh-peer P2P IBD | Fresh genesis-only peer reached the source sink and pruning point and recovered the same reward |
| Recovered cursor | **1,080,200** blocks after the pruning point, **90,914 ms** |
| Same-directory peerless reopen | Preserved sink, pruning point and reward without reimporting a fixture or relying on a live peer |
| Reopened cursor | **1,080,200** blocks, **67,308 ms**, same checkpoint |
| Ordinary recovered-reward spend | Signed, relayed and accepted; source and recovered nodes reached the same final sink |
| Final execution guard | Actual `PQ_FULL_DEPTH_RECOVERY PASS:`, actual 1/0/0 test result and process exit 0 |

The logged IBD interval was **9 December 23:26:27.2768535 UTC → 10 December 00:04:36.8785347 UTC**, approximately **38 min 9.60 s**. This is the observed interval between those two markers, not an isolated networking throughput benchmark.

The archive and recovered cursor checks walk all pages at a frozen checkpoint, assert no removed blocks, unique added blocks, exact range counts and an empty terminal page. They inspect one accepted coinbase entry per added block. Header retention alone is not treated as body retention; pruned historical body/cursor capability is checked separately in consensus storage and through RPC. This qualification concerns the selected-chain history cursor, not every unrelated UTXO pagination API.

| Checkpoint | Identifier |
|---|---|
| Actual pruning point | `72a75974c1e609789a43b7808cfcc0e2b6218d7f3c8e2e11e2fcfcafc9088085` |
| Old archive block/cursor | `546aa5c5fe237e50ddc4fe290cafb613a428603ad40f55dae107d1540401e44e` |
| Original recovered coinbase txid | `a1f4b8fa5ecfbe3a0976452af241208445ec1c675eb399b66c5280692b2fe9a7` |
| Prefix / IBD / reopen sink | `f4e7612fb67c6a9a8c8b024c2d61a538db841987a90d2ba17cd82ebc678d0df8` |
| Recovered spend txid | `baf3a88645893f7a163a9f8e9778d439c6c1f77f8340e3ef77a99a81d9ad17e6` |
| Final common sink | `93a85158cc9985a1abf9e3aab2511f8769b259c6f7d443b8d3a7886f5a0c5ed3` |

The recovered reward had entry DAA score 2 and value **4,400,000,000 atoms**. The passed test asserts that the original owner output is spent, and that accepted recipient output 0 has the expected script, value **4,399,900,000 atoms** and non-coinbase status. This is an ordinary signed recovered-funds payment, not merely successful database opening or a balance display.

### 46.3 Independently verified artifacts and executable

Both artifacts were downloaded independently. The ZIP digest, exact source/tree identity and every entry of their respective SHA256SUMS manifests matched.

| Artifact | ZIP bytes | SHA256SUMS entries verified | ZIP SHA-256 |
|---|---:|---:|---|
| [Baseline 16342471576](https://github.com/qaspa-org/qaspa/actions/runs/48405850236/artifacts/16342471576), `mining-network-717eea28fafb6667d2a5da6422e4e8f426d4f728` | 98,931,935 | **75/75** | `23a5dca432a97d8d0099c42cee58e34229a70946cd9ea60c05d703b92828b2b2` |
| [Full-depth 16348179888](https://github.com/qaspa-org/qaspa/actions/runs/48405850236/artifacts/16348179888), `mining-full-depth-717eea28fafb6667d2a5da6422e4e8f426d4f728` | 18,988 | **18/18** | `27da55ff0fe58c44622a822ddd1fc8497763ce88251fb8fa9f439128c63d0f3e` |

The full-depth job consumed the same run's already built and hashed integration executable, without rebuilding it. Independently verified executable SHA-256:

`b98cf456ca3dfdd570560884e24a0ebf9dd191ed6f81cb8b38af1939ed3d48e5`

This is the hash of `executables/signed-relay`, the executable used for both the 10k calibration and full recovery. It is not the hash of the text file `executable.sha256`, nor the separate VM/corpus calibration executable. The full artifact's `recovery.log` SHA-256 is `14d7095bfa9fd50e3d4cb7240954bd7b9a1287a6b514af2358646e75a8e78bd6`.

| Other baseline executable / receipt | Independently verified SHA-256 |
|---|---|
| Solo lifecycle executable | `aeb9d52dc251921c557355a8dc31d5920909247977e879f30bde71d0e94f87ad` |
| Profile-binding executable | `9aec46230d81a3ef664e9f9820740835a7ee6d89b884a02206e2cc0db3aae511` |
| VM/corpus calibration executable | `a64ccc5e2523ce51a57735ffbf2001ccdd054d4a64db404368e124e680a21bc9` |
| Node CLI | `48a29990c821d2f00059ff79fb632874b1e15afce960b3631cbd597481d8b971` |
| Miner CLI | `d284d18a5834531dee64116532637bc6065e155163dcad40d76f3055cf667acf` |
| Bridge CLI | `8a58b2e250606d309f67a038ac9cd164d95b30894450542c21072fd64d0061c8` |
| Current `h3/h3-receipt.json` | `54322d97fccc194bbba8a4be1ab50f083dc5019c252be4164aab6f5352eba024` |

The artifact API recorded expiry **9 March 2027 21:09:25 UTC** at verification. These Actions artifacts are evidence with finite retention, not a permanent published release archive.

### 46.4 Current baseline and money-path coverage

The same run's baseline [job 148667777095](https://github.com/qaspa-org/qaspa/actions/runs/48405850236/job/148667777095) completed **SUCCESS on 9 December at 22:20:45 UTC**. Actual native logs contain **24 Rust result groups: 205 passed, 0 failed, 3 inherited ignored**; Python handoff-contract checks executed **5 passed**. Result groups are not represented as a count of Cargo commands.

Ignored and not credited as execution: `processes::coinbase::tests::verify_crescendo_emission_schedule` (long), `hasher::tests::test_calculate_target`, and `hasher::tests::test_diff_to_target`.

| Exact scenario | Actual native result / elapsed time |
|---|---|
| Existing solo miner identity, fresh reconnect, same-directory node restart and prompt pacing stop | 1 passed / 0 failed / 0 ignored; **2.76 s** |
| Three-node ordinary payments, conflict/reorg/reopen, 3/4/5-input shapes and seven-input resource rejection | 1/0/0; **8.77 s** |
| Consensus-versus-relay fee boundary, dust, eight-payment queue and recovered-output spend | 1/0/0; **9.07 s** |
| Full Chain ID / genesis / inherited-network rejection before Ready, then persisted valid-peer reconnect | 1/0/0; **1.64 s** |
| Separate 10,000-block unchanged-profile real-PoW calibration | 1/0/0; **9.10 s**, prefix **7,927 ms** |

The genuinely signed **4,802-atom fee** transaction passed consensus validation and failed ordinary relay policy; **4,803 atoms** passed ordinary relay. A **11,522-atom** dust output was refused without consuming the intended funds. Eight independently funded ordinary payments reached both mempools, drained from peak **8 to 0** in **4,912 ms**, produced exact accepted effects, survived reopen and funded a reverse-relayed spend.

The existing 1/2/6-input payments are retained and the 3/4/5-input shapes use real mature rewards, ordinary signing, relay and real-PoW inclusion. The seven-input negative rejects the resource boundary before signature validation; it does not qualify a supported signed seven-input payment. The separate new-shape matrix recorded 2,240 ms. The 10k calibration and earlier short-depth component are retained as supporting results, not substituted for §46.2.

Current H3 contains reward outpoint `ab377766780fecb5e52a449e7574a9f5a96cc80c44741903df69f8833fe6e2c7:0`, **4,400,000,000 atoms**, coinbase entry DAA 2, maturity DAA 12, accepting virtual DAA 3 and containing-header DAA 1. Its accepting block is `4650f217b007a83654e846600646af57a928879155a87bf0fefb11d5fa813e87`. Isolated snapshot reopen and three-node convergence passed. Its non-secret H2 payout fixture records Wallet source `a36359f5e17b585c8a5cfbb37f97b3c6b83c6436`; this receipt does not claim a new H4 consumer of the current H3.

Reference Python outputs were independently regenerated and matched CI byte-for-byte: genesis reference SHA-256 `9a17c5820fe4ee0af2d870e3e0585817d91b037e7020ae0f4fc771aa10fb6db9`; emission reference `c7c742d7aa1d6e83cd7211f092da75258dca3fbe82ee38f5086f75a283daac28`. Emission output is nominal table-slot arithmetic, not measured accepted supply or approval of public economics.

### 46.5 Observed resources and interpretation

The full-depth process ran on Ubuntu 24.04 x86_64 with Intel Xeon 6975P-C, **four logical CPUs**, `MemTotal=16,078,396 KiB`, `MemAvailable=15,096,560 KiB` and `SwapTotal=3,145,724 KiB` at capture. Its executable was built with Rust 1.93.0 by the baseline job.

| GNU time observation, full recovery | Value |
|---|---:|
| Wall time | **1:41:51** |
| User CPU time | 10,750.24 s |
| System CPU time | 2,459.82 s |
| CPU utilization | 216% |
| Maximum resident set size | **10,193,108 KiB** |
| Reported swaps | 0 |
| Exit status | 0 |

After successful cleanup, the retained temporary directory was **8.0 KiB**. The filesystem's rounded `df` display was **145G total / 57G used / 88G available** before and after. These are endpoint and post-cleanup observations, **not peak database size**, minimum host requirements or a retention capacity estimate.

The baseline host had the same CPU model and logical count but a separate `MemTotal=16,078,388 KiB` reading. Its 10k calibration measured 9.14 s GNU wall time and maximum RSS 557,828 KiB; relay/reopen measured 8.78 s and 349,972 KiB; policy/workload measured 9.08 s and 201,736 KiB. The baseline's whole-runner loopback counters reported 1,186,692 bytes in each direction, and VM/corpus cases used 20 samples per shape/scenario. These bounded observations do not establish sustained transactions per second, a public-network operating envelope, minimum RAM or production node capacity.

### 46.6 Completed repository qualification

All seven PR-event workflows for `717eea28` are **completed / SUCCESS**. Actual relevant jobs and execution logs were inspected; skipped/ignored/filtered cases remain separate.

| Workflow | Completed evidence |
|---|---|
| [Mining Network Baseline 48405850236](https://github.com/qaspa-org/qaspa/actions/runs/48405850236) | Baseline and full-depth jobs SUCCESS; exact-source evidence in §§46.2–46.5 |
| [Tests 48405850238](https://github.com/qaspa-org/qaspa/actions/runs/48405850238) | All 8 jobs SUCCESS. Workspace nextest **1,325 passed / 29 skipped**, separate no-assembly configuration **29 passed / 0 skipped**. Doctests **18 passed / 0 failed / 16 ignored** across 62 result groups. Documentation, example, fmt/Clippy, native/no_std/WASM checks and release builds succeeded. |
| [PQ Core 48405850267](https://github.com/qaspa-org/qaspa/actions/runs/48405850267) | 14 actual Rust result groups: **140 passed / 0 failed / 0 ignored**; four real-node scenarios and explicit legacy compatibility execution included |
| [Package Trial 48405850229](https://github.com/qaspa-org/qaspa/actions/runs/48405850229) | All **7/7 jobs SUCCESS**, including actual Linux, Windows and macOS ARM64 TLS/hash coverage where selected, MSRV 1.88, live SDK/pool consumer and compatibility checks |
| [ML-DSA E2E 48405850274](https://github.com/qaspa-org/qaspa/actions/runs/48405850274) | Unit **99 passed**; integration **3 + 16 passed**; Docker **6 comprehensive + 3 real legacy transaction E2Es passed**. Nightly fuzz was skipped by PR-event selection and is not qualified by this run. |
| [Wallet Stage B 48405850877](https://github.com/qaspa-org/qaspa/actions/runs/48405850877) | Direct source checkout `717eea28`; native groups **248 + 6 = 254 passed** and separate real-node rehearsal PASS. Repeated grep summaries are not extra tests. H4/supplement consumes the historical sibling Mining run described below. |
| [Cancel stale workflow runs 48405850210](https://github.com/qaspa-org/qaspa/actions/runs/48405850210) | SUCCESS; administrative workflow, not an additional test suite |

The general native suite actually executed the latest two fixture regressions: `common::daemon::tests::random_ports_are_distinct_across_unstarted_daemons` passed in 0.030 s and `rpc_tests::test_utxo_index_view_tag_query` in 0.603 s. No local duplicate of those two runs is attributed to this receipt.

Package compatibility used **four Cargo commands producing seven result groups**, **118 passed / 0 failed / 0 ignored**, plus three independently executed native UTXO checks at 6.266 / 6.552 / 6.214 s. The SDK/pool lane passed three chart TAP cases, strict TypeScript consumer checks, live Borsh/JSON mempool/reward checks and pool type checking; this is not production pool accounting. WASM tests executed **15 passed** with one inherited ignored doctest. Build-only jobs are compile/package evidence, not additional runtime tests.

The repository Lints job used Rust 1.93.0 and passed workspace fmt and Clippy with warnings denied. Several generic build jobs used their resolved stable Rust 1.100.1, while the designated MSRV/legacy lanes used Rust 1.88.0. An optional LLVM setup command in WASM tests failed under its existing continue-on-error policy; the actual preinstalled-toolchain WASM suites completed successfully. No successful setup or build is counted as an executed behavioral test.

Current Wallet Stage B's H4 and supplement reference Mining **run 48224576042 / source `97a38771`**, not the new current-source H3 from run 48405850236. This successful workflow is a repository compatibility result; it does not close Artem's Wallet #58 or claim a new current-source H3 → H4 → H5 join. Historical exact producer/consumer receipts in §§44–45 keep their original identities.

### 46.7 Changes, reviews and boundaries

The implementation repairs the existing PQ solo miner's immutable identity verification, stale-work discard, fresh verified reconnect, prompt stop and fatal-error propagation. It adds the acceptance cases above to the existing harness and a separate full-depth CI job that consumes the same run's verified binary. Operator commands remain in `bridge/docs/README.md`. No second miner service, signer, identity protocol, storage owner or consensus-parameter framework was added.

Necessary qualification fixes preserve the normal 600 ms announcement cadence and standard mass policy in legacy transaction fixtures; allocate distinct automatic ports across unstarted in-process test daemons; apply Rustfmt 1.93 import formatting; and wait at most ten seconds for the exact three asynchronous coinbase-index entries after the same four accepted blocks. The registry is process-local, not a cross-process OS port reservation.

Independent engineering reviews covered the implementation, source integration, monetary assertions, port isolation, exact index wait and final receipt. Those reviews are not GitHub review submissions. Pre-merge GitHub review submissions and inline threads were empty; repository protections/rules were not removed or weakened.

The index-wait regression preserves its existing assertions but does not prove complete script-version UTXO pagination. The existing first-unreturned-row pagination defect is tracked separately in [issue #71](https://github.com/qaspa-org/qaspa/issues/71), with a bounded fix and acceptance. It affects a different UTXO discovery API; the full-depth selected-chain cursor and address-based recovered-reward queries above do not use it. This receipt does not qualify complete paginated legacy-stealth discovery.

Before the closeout documentation, #62 changed 17 files: Rust 1,520 additions / 76 deletions across 11 files; CI 176 / 1 in one file; documentation 330 / 6 in two files; manifests 12 / 0 in three files. Total **2,038 additions / 83 deletions**. The original continuation estimate was 1,800–2,100 changed lines, complexity 7/10, expected reliability 8/10 and estimate confidence 7/10; these are planning judgments, not runtime guarantees.

Remaining boundaries are explicit: physical ASIC/firmware P2-06/G5 is owner-deferred and nonblocking; public economics/bootstrap/release values require their owner decisions; installed combined pilot #65, Wallet #58, Services #55 and final H3/H4/H5/H6 release joins keep their own qualification. No public deployment or launch is implied. Superseded/cancelled earlier full-depth runs remain non-PASS historical evidence.

The software source was qualified before publishing this receipt. Its normal merge and the separate two-file documentation commit are recorded in #62's closure evidence. Any later rebuild embeds its own Git identity and must not be described as byte-identical merely because executable source files are unchanged.
