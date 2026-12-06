# Mining/network — first execution receipt

**Date:** 6 December 2026. **Owner:** N / project implementer; C owns the shared
contract and integration owns parent updates. **Status:** bounded harness and reward
tests implemented in [draft PR #34](https://github.com/qaspa-org/qaspa/pull/34);
runtime qualification is pending and remains **NOT RUN** below.

This receipt implements the first bounded assignment in [MINING_NETWORK](MINING_NETWORK.md)
and follows [execution coordination](README.md). It belongs to P2-01/P2-02 preparation
and P2-03/P2-07 reward-source qualification. It does not close those full packages,
H3/H4, D07, G1/G5/G7 or public B. Keep publication inside `qaspa-org/qaspa`.

## 1. Source, scope and ordered implementation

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

**Allowed production/test surfaces:** the existing daemon helper and directly related
integration tests; coinbase module tests; a focused CI entry only if needed to execute
those actual tests. Root manifests, protocol bytes, wallet storage/signing, service
projections, public economics and selected synchronization fixes retain their owners.
No second launcher, funding service, configuration registry or generic reward framework.

**Estimate:** 300–550 changed handwritten code/test lines, plus this receipt; part of
Phase 2's existing envelope, not an additional package budget. Complexity **5/10**;
expected reliability **8/10 after the stated checks**; estimate confidence **7/10**.
These are planning judgments, not measured reliability or completed work. Record actual
diff size after implementation. Hardware, full B inputs and release work are separate.

## 2. Inspected consumer and authority map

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

## 3. Development profile: retained values and pending B selection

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

| Exact command / target | Result at initial receipt | Evidence limit |
|---|---|---|
| `cargo test -p kaspa-consensus --lib processes::coinbase::tests` | **NOT RUN** | Existing subsidy/payload plus added reward-construction assertions; no live H3 |
| `cargo test --release -p kaspa-testing-integration --lib daemon_integration_tests::daemon_mining_test -- --exact` | **NOT RUN** | Inherited simnet/classical template/notification regression, skipped PoW |
| `cargo test --release -p kaspa-testing-integration --lib daemon_integration_tests::daemon_utxos_propagation_test -- --exact` | **NOT RUN** | Inherited classical payment and test-policy override; not normal B relay |
| `cargo test --release --locked -p kaspa-testing-integration --lib daemon_integration_tests::daemon_local_three_node_reopen_test -- --exact --nocapture` | **NOT RUN** | Seven sequential legacy simnet blocks, explicit peers, full indexed reward maps, late third-node sync, original-directory reopen before reconnect, then catch-up; no spend or policy override |
| `cargo test --release --locked -p kaspa-testing-integration --lib common::daemon::tests::directory_cleanup_preserves_failure -- --exact --nocapture` | **NOT RUN** | Existing marker bytes survive initialization unwinding; successful disposable-directory cleanup remains enabled |
| `cargo test -p kaspa-stratum-bridge --bin stratum-bridge` | **NOT RUN; only needed if bridge boundary changes** | Existing component/lifecycle evidence, no physical ASIC |
| Rust 1.93.0 formatting, whitespace, Cargo metadata and CI YAML parsing | **PASS locally** | Syntax/format/configuration checks only; not compilation/runtime qualification |
| Affected compilation and independent diff review | **PENDING** | Record actual source and outcomes; compile-only is not runtime acceptance |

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

## 6. Open inputs and next handoff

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
