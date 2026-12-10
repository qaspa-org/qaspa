# Mining and Network — Owner Execution Card

**Implementation owner:** N for remaining Mining/network gates; the original Mining delivery #34 is merged. C owns the shared payment contract; integration owns parent intake. The project owner retains consensus, D07 economics, scope and release decisions.
**Status:** #62 merged at `0df51ede`; its software continuation is qualified on `717eea28`: all six continuation rows PASS, including full-depth real-PoW pruning/archive/P2P-IBD/reopen/spend. All seven current-source PR workflows are SUCCESS. Exact source, artifacts and limits are in [receipt §46](MINING_NETWORK_RECEIPT.md#46-mining-software-continuation-qualified-through-full-depth-recovery--10-december-2026). Physical ASIC is owner-deferred and nonblocking; public decisions and final W/S/pilot/release joins retain their owners.
**Stage:** transparent B; existing P2-01–P2-09 work, with no additional work packages.
**Initial profile:** native Linux x86_64, controlled local development network, separate data directories. This does not qualify other platforms or authorize a public network launch.

## Qualified N software continuation — 10 December 2026

**Merge provenance:** [normal merge `0df51edea5844c8e739e3ff16fd417c76a122080`](https://github.com/qaspa-org/qaspa/commit/0df51edea5844c8e739e3ff16fd417c76a122080) preserves parents `be1ff550bf76acdcb31b2f062a346d2acfda61a2` and `717eea28fafb6667d2a5da6422e4e8f426d4f728`. The actual merge tree is exactly `b86a1432bb32a0653c5cdc358a101b15a05c3a55`, the qualified source tree. This receipt is published afterward as a separate two-file documentation update; it does not claim execution of a newly rebuilt merge/docs binary.

The owner requested completion of the remaining Mining plan. The follow-up branch
`mvp/mining-recovery-e2e` starts from master `f701e1e0`; it does not reopen the merged
#34 or take over Artem's Wallet #58 / Services #55. Follow-up [PR #62](https://github.com/qaspa-org/qaspa/pull/62)
also incorporates master's `6ab79924` closed-pilot clarification and integrates master
`be1ff550`. **The six rows below executed and passed on source `717eea28`, tree
`b86a1432bb32a0653c5cdc358a101b15a05c3a55`.** Mining run
[48405850236](https://github.com/qaspa-org/qaspa/actions/runs/48405850236) completed
SUCCESS at **00:08 UTC / 02:08 Kyiv on 10 December 2026**. The full test executed
1 passed / 0 failed / 0 ignored in 6,111.19 seconds, including cleanup.
The owner explicitly deferred ASIC execution on 9 December: unavailable hardware
does **not** block this software continuation or the closed pilot; G5 remains NOT RUN.

| Existing acceptance | Follow-up evidence | Qualified acceptance | Result |
|---|---|---|---|
| P2-01, identity before working P2P flows | `pq_identity_tests::pq_p2p_identity_rejects_mismatches_before_ready_and_reconnects` | Same-protocol peers advertising a different Chain ID, genesis or inherited network receive the exact network-mismatch rejection before Ready; the real persisted peer reconnects afterward. | **PASS** |
| P2-04, ordinary supported input shapes | Existing `pq_payment_tests::pq_payment_three_node_relay_and_reopen`, extended with 3/4/5-input payments and the 7-input resource rejection | Real mature rewards, ordinary signer/mempool/P2P/PoW, exact bytes/masses/fees and accepted outpoints. The 7-input negative deliberately checks resource rejection before signature validation; it is not a supported signed payment. | **PASS** |
| P2-04, relay-policy boundaries and bounded workload | `pq_payment_tests::pq_payment_policy_boundaries_and_bounded_workload` | The same genuinely signed low-fee payment passes the node's consensus validator and fails ordinary relay; exact minimum fee succeeds. Dust rejection preserves funds. Eight independent real payments fill both peers' mempools, drain into accepted effects, survive reopen and fund a reverse-relayed spend. | **PASS** |
| P2-01/P2-08, software miner identity and node restart | `miner::tests::pq_solo_miner_reconnects_and_refuses_wrong_identity` in the existing `miner-agent` | Verify the shared immutable PQ identity before work; after disconnection discard old work, establish a fresh verified transport and resume mining on the same node directory. A replacement endpoint with another identity cannot receive work. | **PASS** |
| P2-08, unchanged-profile resource calibration | `pq_recovery_tests::pq_recovery_prefix_calibration` | 10,000 normal templates, real PoW and normal validation on separate archive/pruned stores. Record elapsed time and resources; this alone never qualifies pruning. | **PASS** |
| P2-08, full-depth recovery | `pq_recovery_tests::pq_full_depth_pruning_archive_ibd_reopen_and_spend` | Advance beyond the actual first non-genesis pruning sample; compare full archive history with pruned capability, synchronize a clean peer through P2P, reopen the same directory, resume history and spend the recovered reward normally. | **PASS** |

The controlled PQ profile already has its own Chain ID/genesis, immutable directory
binding and a P2P network name containing the full identity. The follow-up tests that
existing contract; it adds no parallel identity protocol. This development profile is
loopback-only and does not provide the separately approved Public Testnet manifest or
bootstrap configuration.

The full-depth fixture preserves the profile's **1,080,000-block pruning depth** and
**432,000-block finality interval**, producing **1,512,200 valid blocks**. Historical
timestamps follow the unchanged target interval; PoW and validation remain enabled.
After recovery a current-time block enables ordinary live transaction relay. Limits are
declared before execution: 15 minutes for the 10k prefix, three hours for the full
prefix and four hours for the complete full-depth scenario. A timeout is failure;
reducing consensus depths or substituting the short-depth test cannot close this row.

The existing Mining workflow runs identity, payment and calibration checks. Its separate
full-depth job consumes the **same run's hashed executed integration binary** and checks
the exact source identity. Recovery/profile/pruning/IBD source changes select that job
automatically; `workflow_dispatch` with `full_depth=true` explicitly selects it for a
release candidate. Both ignored recovery tests are invoked with
`--ignored --exact --nocapture --test-threads=1`, and CI requires one executed passing
test plus the applicable marker. A skipped full-depth job supplies no recovery PASS.

Estimated continuation: **1,800–2,100 changed lines**, principally tests, CI, operator instructions and this
existing evidence card; complexity **7/10**, expected reliability **8/10**, estimate
confidence **7/10**. These are planning judgments, not executed qualification results.
No new service, signer, storage owner or release package is introduced.

The remaining later inputs stay explicit: named ASIC/firmware and an authorized
device session for the deferred P2-06/G5 run; owner-selected public parameters and real bootstrap
locations for the Public Testnet profile; final W/S recovery joins and publication
authorization for H6. The owner assignment in `QASPA_MVP.md` §7 does not select those
public values or authorize deployment. Missing inputs do not prevent the software
continuation above, and software evidence does not stand in for them.

## Historical implementation and integration checkpoint — 9 December 2026

**Post-merge checkpoint — 9 December 2026.** Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash.

Mining #34 `97a38771` / H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042); Wallet #37 `bf43457d` / H4 and supplement [48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962); Services #35 `d41d5f26` / H5 [48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332). The actual H5 job 148335904577 logged H5_JOIN=PASS in sibling mode against those H3/H4 runs; Chromium 7 passed, zero skipped/failed/flaky. Wallet H4 artifact 16290807481 has GitHub-reported SHA-256 7052ba6d4695d785e35dbf30f7975e1587c772a6321ceb587dbc3adb2e8e08c9. This is recorded producer-source evidence, not a new independent download/hash verification or a combined master receipt.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

**Qualification at that historical snapshot:** see [STATUS.md](../STATUS.md#qualification-at-this-snapshot) for the dated exact-head run/job results, including failed tests hidden by a green workflow. Preserve the final producer receipts above as historical source evidence; they do not qualify #55, #58 or a new combined master. The failed final #37/#35 Package Trial lanes remain recorded there.

Historical exact receipts and measured pruning-import cost remain in [MINING_NETWORK_RECEIPT.md](MINING_NETWORK_RECEIPT.md), especially §§44–45. Current controlled-profile full-depth recovery is qualified in §46. The original #34 remains merged; do not recreate it. The #62 → #65 integration preserves original producer SHAs with normal merges. Original intake/implementation text below remains acceptance guidance; public economics, physical ASIC and release authorization keep their stated boundaries.

## 1. Delivery boundary and current inputs

Sync #29 and Core #33 are merged to master; Core merge commit is
`ae341d771216d7c165e356e673a3cf06b1b9cdfa`. Mining #34 is merged at `d0412f4e`;
consume that delivery from master. The original `mvp/mining-network` branch is historical.
Remaining N-owned gates stay with N/C; do not replay the parent stack or merged feature. The code-bearing checkpoint and exact checks are at the top of
this card; the append-only source/artifact evidence is in `MINING_NETWORK_RECEIPT.md`.
The earlier intake refs below remain provenance, not the active branch base.

| Input / handoff | Current state | Evidence and remaining boundary |
|---|---|---|
| H0 / integration | **DONE** | Sync #29 and Core #33 are merged to master; Core merge `ae341d771216d7c165e356e673a3cf06b1b9cdfa`. |
| H1 / C | **CONSUMED BY N** | The shared identity, profile, compact-output and RPC contract was supplied by C and integrated through normal parent merges; details and exact source SHAs are in receipt §7. Do not recreate a Mining-specific contract. |
| D07 / owner with N | **OWNER DECISION PENDING** | Fresh genesis/no premine is the accepted direction; public numerical economics and the release manifest still require explicit derivation/approval. This does not block bounded software qualification. |
| H2 / W, P1-04 | **CONSUMED BY N** | Wallet #37's non-secret covered-payout fixture is consumed by Mining. No private key, backup or passphrase belongs in this PR. |
| P1-01 / C with N | **IMPLEMENTED ON THE PRIOR QUALIFIED CANDIDATE** | Mining uses the shared canonical output path. The current candidate requalifies the H3 handoff and its stricter artifact checks. |
| P1-01–03 / C | **SHARED IMPLEMENTATION AVAILABLE** | Ordinary signer/witness/resource ownership remains with C/W; Mining must not duplicate it. Final producer sources are Mining `97a38771` and Wallet `bf43457d`; older pairs in receipt §42 remain historical. |
| H3 / N | **PASS — current software producer** | Mining `717eea28`, Baseline run `48405850236`, independently verified artifact `16342471576`; see receipt §46. The historical H3/H4/H5 chain below retains its original producer identities. |
| H4 / C+W+N | **PASS — historical merged producer pair** | Wallet `bf43457d`, run `48307677962`, consumes Mining run `48224576042`; #37 is merged. W-owned residual recovery stays in #58. |
| H5 / S | **PASS — historical sibling-source join** | Services `d41d5f26`, run `48313247332`, joins the final H3/H4 pair. Remaining service acceptance and G7/G8/G9 stay in #55; combined master qualification is separate. |
| Named ASIC / N | **NOT RUN — owner-deferred, nonblocking** | Physical-device P2-06 / G5 requires an authorized named model/firmware and actual device evidence. Simulator or software bridge CI is not a substitute. |
| H6 / integration | **NOT RUN** | Public B compatibility/release evidence and publication references remain separate; no public launch is authorized by this PR. |

Sync #29 owns its selected upstream routes and regressions. Consume its bridge, database,
RPC, dependency and guard work once. Relevant parent fixes enter through the integration
owner; do not independently replay cherry-picks or expand the selected synchronization scope.
Keep discussion/publication inside Qaspa. Upstream provenance uses plain SHAs and paths;
reading source does not authorize upstream publication or contact.

## 2. Package ownership and first useful results

| Existing package | N-owned result | Required join / limit |
|---|---|---|
| P2-01 | Consistent node/RPC/bridge profile and identity checks | H1; W/S own their consumers of the same fields |
| P2-02 | Reproducible genesis/manifest and independent supply/DAA calculations | D07 and H1; candidate values are not approved public values |
| P2-03 | Compact rewards and early H3, then funded spend/restore | H1 + implementation + H2; full completion joins H4 |
| P2-04 | Normal relay/template/resource qualification | C owns P1-03 primitives; N supplies measurements/network results |
| P2-05 | Existing Stratum/job/payout integration | Profile/template and relevant sync fixes; no complete-wallet prerequisite |
| P2-06 | Named ASIC accepted-block/reward/spend evidence | Real hardware and money path; no software substitute |
| P2-07 | Independent DAG contribution/ownership/maturity ledger | Reward/acceptance fixtures and actual processing context |
| P2-08 | Restart/reorg/IBD/pruning and multi-node recovery | Declared source capabilities and working money path |
| P2-09 | Preserved qualified B artifacts/data and publication references | H6; first A qualification remains later work |

C owns payment primitives. W owns secret storage, coverage, reservations and wallet
availability. S owns DB projections, cursors/checkpoints and browser presentation. N owns
node reward/acceptance facts, profile/reward fixtures and jobs. One implementation may
satisfy both a P-package and a source route; do not duplicate its code or evidence budget.

## 3. Original intake slice — historical, completed

The initial P2-01/P2-02 profile and harness intake has already been implemented in PR #34.
Do not assign it again as new work. The source/consumer map, development-profile receipt,
H1 integration, H2 payout consumption, independent reward fixtures and initial three-node
harness are recorded in receipt §§2–8 and the later exact-head checkpoints.

For the current assignment, start with the live checkpoint at the top of this card and
current master and the N-owned remaining gates. Continue with demonstrated residual defects, exact-source qualification and
the handoffs in §1; do not repeat the initial source inventory or create another launcher,
funding service or task backlog.

The original intake sequence remains useful as implementation provenance: it required a
source/consumer map, explicit provenance for development-profile values, reuse of the
existing daemon/client helpers, an independent integer reward ledger and a three-node
scenario. Those bounded results are now present in the existing PR/receipt. The detailed
implementation and acceptance order in §5 remains normative.

H1 still controls byte-dependent parsers, payout destinations and public parameters.
H2 is still required for covered-wallet H3; direct UTXO insertion, preallocation or a
classical faucet never qualify as H3. Missing inputs block only their dependent assertion.
Public D07 values, physical ASIC qualification and release measurements remain separate gates.

## 4. Source surfaces verified at the intake revision

These paths exist at the sync SHA above. Reinspect the selected head before editing;
source observations do not qualify the new B contract.

| Boundary | Existing paths |
|---|---|
| Identity/parameters | `consensus/core/src/network.rs`, `consensus/core/src/config/params.rs`, `consensus/core/src/config/genesis.rs` |
| Rewards/payload | `consensus/src/processes/coinbase.rs` |
| Maturity | `consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs` |
| Accepted UTXOs/context | `consensus/src/pipeline/virtual_processor/utxo_validation.rs`, `consensus/src/pipeline/virtual_processor/processor.rs` |
| Admission/templates | `mining/src/mempool/check_transaction_standard.rs`, `mining/src/manager.rs` |
| RPC | `rpc/core/src/model/message.rs`; follow generated consumers from source definitions |
| Bridge config/API | `bridge/src/app_config.rs`, `bridge/src/kaspaapi.rs`, `bridge/src/stratum_context.rs` |
| Job/submission lifecycle | `bridge/src/mining_state.rs`, `bridge/src/share_handler.rs`, `bridge/src/client_handler.rs` |
| Existing bridge qualification | `bridge/src/tests.rs`, `bridge/docs/README.md` |

The inspected coinbase builder separates eligible blue outputs and a red aggregate.
Maturity uses the actual UTXO entry and validator point of view. Preserve these distinctions;
the current miner's username alone does not establish every reward's recipient.

The existing reusable daemon/RPC harness lives in
`testing/integration/src/common/{daemon,client,args,utils}.rs`; its cases are in
`testing/integration/src/{daemon_integration_tests,rpc_tests,consensus_integration_tests}.rs`.
Follow their actual setup/teardown and source configuration before extending them. Several
inherited tests deliberately use simnet, skipped proof of work, classical destinations or
test-policy overrides. Their regression success is not a B funding/relay qualification.

## 5. Ordered implementation and joins

### 5.1 Profile and genesis — P2-01/P2-02

1. Receive H1's identity construction, supported networks, trusted configuration, monetary
   policy and concrete qualification-profile values.
2. Bind node/RPC/bridge, discovery and separate data directories to the same identity.
   Recheck on reconnect/replacement; a display prefix or `isSynced` is insufficient.
3. Reject wrong-profile directories without deleting or rewriting them. Local profiles use
   explicit local peers and cannot accidentally discover a public network.
4. Materialize one parameter manifest with units/derivations for genesis, emission, DAA,
   maturity, block timing, activation choices and pruning/history assumptions.
5. Reconstruct identical genesis bytes/hash on clean builds. Independently calculate integer
   subsidy/supply, phase boundaries, rounding and terminal behavior.
6. Run bounded low-hashrate/stall/recovery cases for selected DAA. Report observed intervals
   separately from throughput/confirmation guarantees.
7. Record development overrides. Changing a prelaunch genesis changes its profile and
   invalidates dependent evidence; a durable public chain cannot be reset as routine rollback.

For the local profile, select only the values needed by its next assertion and label their
scope. Lower test difficulty or shorter declared maturity can make controlled tests practical;
they never select mainnet economics or weaken PQ authorization. H3 still mines valid work
through the actual selected kHeavyHash/template path with applicable PoW and normal B
monetary validation enabled. Inherited simnet `skip_proof_of_work` or direct preallocation
can support narrowly labeled component tests, not H3 or the ordinary B money-path receipt.

**Profile-binding acceptance:** on clean and reopened directories, node information and
bridge configuration resolve to the same expected immutable identity; a deliberately wrong
profile is rejected without changing its existing directory. Keep pending public parameters
explicit. Do not mark B02/G1 or D07 closed from this earlier development-profile result.

### 5.2 Common reward output and early funding — P2-03 / H3

1. Consume C's canonical builder and W's H2 payout destination. Check chain, class, script
   version, length and authorization under the same contract as ordinary B payments.
2. Trace template request, payload encoding/decoding and actual coinbase construction.
   Derive limits from the selected profile/corpus, not historical candidate byte counts.
3. Cover reward paths using earlier recorded miner scripts as well as current payout.
   Unsupported destinations fail without silently substituting another receiver.
4. Mine through the actual node/template path on the controlled profile. Obtain accepted
   outpoints from authoritative state; a raw block or valid share is not a balance credit.
5. Publish H3 once real accepted funds and maturity metadata exist. Do not wait for the
   complete wallet UI/restore, every P2 edge case or a physical ASIC.
6. W consumes H3 for H4. Later append immature rejection, mature spend, peer confirmation
   and restored-wallet spending to the same fixture receipt instead of replacing its IDs.

Wait for the chosen reward to appear in the declared authoritative accepted/UTXO view;
the freshly constructed coinbase in a raw block is not sufficient. Use a bounded condition
wait with the observed identity/score/outpoint in failure diagnostics, not a fixed sleep or
assumed number of seconds. H3 may report an immature accepted output and its exact future
eligibility condition; a spend PASS is appended only after that spend actually succeeds.

The receipt includes profile/genesis/config/corpus/source revisions; destination and covered-key
reference; source/producing blocks; coinbase ID/output index/atomic amount; accepting or explicit
virtual context; actual `is_coinbase` and entry DAA score; containing-header score separately;
selected maturity and validator point of view. Disposable secrets/backups stay out of public logs.
H3 remains incomplete without H2. Independent core test-key results retain their narrower label.
No direct UTXO insertion, classical faucet or validation bypass supplies this funding handoff.

### 5.3 Relay and resources — P2-04

1. Use P1-01–03's actual signer/witness/fee logic and H3 funds through normal candidate
   mempool/P2P/template rules. A permissive flag is not ordinary B relay evidence.
2. Distinguish element, whole-witness, transaction and block limits. Cover supported single-
   and multi-input shapes, change/send-all and exact dust/fee boundaries from the contract.
3. Compare wallet estimate, finalized transaction, node accounting, peer admission and miner
   selection for the same fixture. Consensus validity and relay policy are different outcomes.
4. Measure verification-time distribution, CPU/RAM/bandwidth and bounded-workload recovery
   on the named host/build. Record observations/errors; one run does not establish sustained TPS.
5. Return measurements and justified candidates to P0-10/P0-15. Do not raise a failed limit
   solely for PASS or globally relax unrelated transaction classes.

### 5.4 Stratum and actual hardware — P2-05/P2-06

1. Reuse sync's existing bridge lifecycle and bounded controls. Add only required Qaspa
   identity/payout/template adaptation; preserve selected kHeavyHash/header/job semantics.
2. Bind each job to exact destination, node/profile, template, mode and configuration.
   Check target/difficulty representation, byte order and device username/address limits.
3. Invalidate affected work on endpoint/profile/payout/mode changes in the existing lifecycle.
   Reconnect retains work only when permitted and the original binding remains valid.
4. Exercise disconnect/reconnect, stale work, duplicate submission and lost acknowledgement.
   Reconcile the original block identity; a repeated submission is not another monetary effect.
5. Distinguish valid share, node-accepted block and intended wallet's mature reward.
   A connection or dashboard counter cannot establish those separate results.
6. With authorized hardware, record model/firmware/configuration and candidate artifacts;
   mine a node-accepted block, identify rewards, mature/spend and verify on another node.
7. Join S for the corresponding explorer assertion. Restart device/bridge and verify new
   valid work/payout; retain sanitized configuration and repeatable instructions.

Software funding unblocks development. Missing hardware is `NOT RUN` for P2-06/G5;
it does not stop unrelated code/local tests and cannot be credited as physical-device PASS.
This card authorizes no hardware purchase, paid hashrate or public-network publication.

Before the physical run, confirm only its concrete prerequisites: named model/firmware,
supported job mode, actual address length/username parsing, controlled endpoint/ports,
the candidate node/bridge artifacts and a covered payout. Capture share, block and reward
identifiers separately. Stop an incompatible device path with its exact mismatch; do not
silently shorten an address, substitute a classical payout or change the PoW for a green test.

### 5.5 Reward ownership and maturity — P2-07

1. Build a small deterministic DAG with distinct covered test destinations. Calculate expected
   contributions independently of the production reward function.
2. At the inspected base, eligible blues pay the source destination; excluded non-DAA blues
   have no output in that branch. Eligible reds contribute subsidy plus accepted fees to one
   output for the merging miner; non-DAA reds contribute fees only. Zero aggregate means no
   output. Reconcile selected rule changes before freezing expected values.
3. Count only fees accepted in the actual processing context. Repeated raw appearances do
   not create repeated fees/payments/UTXOs. Preserve contribution rows beneath an aggregate.
4. Assert recipient script/version, output count/order where required, atomic amounts and
   total. Current payload subsidy is not automatically the current reward-output sum.
5. For actual entry score E, maturity M and validator score Q, the inspected condition is
   mature at Q >= E + M within the valid arithmetic domain. Check before/at/after using
   distinct unspent fixtures/contexts; other spend-validity checks still apply.
6. Keep containing-header score separate from E. Mempool and block validation may use
   different Q; compare equivalent contexts and recalculate after reorg/reacceptance.
7. Give W/S one ledger revision with source contributions, actual outpoints, acceptance,
   maturity and expected present/spent/removed/reaccepted transitions; never include secrets.

Use the following minimum branches within the existing B09 fixture. Expected arithmetic
is written independently from the production reward function; compare it with the actual
constructed transaction and then its accepted effects. These rows add no new reward rule.

| Controlled input at the selected source | Expected construction/attribution check |
|---|---|
| Eligible blue with subsidy S and accepted fees F | Its recorded source destination receives S + F when positive |
| Excluded non-DAA blue, or eligible blue with zero total | No output for that blue; later output positions must not be inferred from its unfiltered source position |
| Eligible red | S + F contributes to the single current-merging-miner aggregate |
| Non-DAA red | Accepted fees F alone contribute to that aggregate |
| No positive red aggregate | No red output; do not manufacture a zero-valued receiver record |
| Distinct sources sharing a payout script, including an earlier zero/excluded source | Preserve source contributions and actual output identities; matching an address or raw array index alone cannot prove attribution |
| A transaction observed repeatedly but accepted only in the relevant context | Count its fee/effect according to the acceptance ledger once, not once per raw appearance |

A reward-attribution RPC is a consumer to check against this independent ledger. Its returned
amount is not its own oracle. Keep source block, constructed output, accepting context and
current UTXO entry distinct, particularly after reacceptance or a changed view.

### 5.6 Network convergence and recovery — P2-08

1. Run at least three independent node instances with separate storage and the same profile.
   Compare accepted transactions/outpoints at a declared common checkpoint.
2. Exercise delayed peers, restart, bounded partition/reconnect and fresh-node sync.
   Retain failure diagnostics; do not reset fixtures to hide failed convergence.
3. Join W for restore/spend and pending/accepted/removed/reaccepted transitions. Compare
   equivalent monetary categories, not displayed tips or unexplained balance totals.
4. Declare current-UTXO versus full-history capabilities of each pruned/archive/indexed source.
   Check identity and available range before reconnect/backfill or using a recovery cursor.
5. An unavailable cursor/incomplete source reports its missing capability. Use supported
   recovery sources/checkpoints without wiping data or silently replacing genesis.
6. Preserve selected database-version/profile rules from sync; no independent storage
   migration redesign or duplicate upstream fixes belong here.

Use three independently persisted instances on the local host; three hosts or a new cluster
framework are not required. Assign their ports/directories through the existing harness and
record the expected chain. Compare specific transaction/outpoint states at an agreed view;
equal tips alone do not prove equality. A bounded pause of controlled mining while draining
notifications, or detected view change followed by reconciliation, is enough for the fixture.

| Existing B11/B12 scenario | Action and observable completion |
|---|---|
| Relay and persisted restart | Submit one real supported payment through node 1; observe acceptance and the same relevant outpoints on nodes 2/3. Restart one node with its existing directory and recover the same declared state |
| Bounded partition/reconnect | Disconnect one instance, advance the controlled network and reconnect it; converge to the actual accepted state, with no duplicate monetary effect |
| Controlled reorganization | Produce the selected fixture's competing branches through normal candidate rules; after reconnection assert removed/reaccepted transactions, spent/unspent state and recalculated maturity context rather than assuming all states are monotonic |
| Fresh synchronization | Add a clean instance with the intended identity and declared source capabilities; reach the defined checkpoint and validate current funds independently of historical completeness |
| Pruned or unavailable history | Request a declared historical range/cursor the source cannot provide; report the missing capability and supported recovery source, without resetting history or reporting an empty complete result |

Retain failure state and diagnostics before cleanup. Do not replace the assertion with an
unconditional retry, extend a deadline only to hide non-convergence, or wipe/reseed the nodes
between the failure and its recovery assertion. New test names are chosen only when the
actual test is added to the existing harness and recorded in its package receipt.

### 5.7 Preserve qualified artifacts — P2-09 / H6

1. Preserve actual qualified candidate binaries/configuration/corpus and populated public-test
   fixture references: ordinary receives/change and immature/mature rewards.
2. W owns backup coverage/credentials and S owns DB/checkpoint recovery. Link their evidence;
   do not create another backup system.
3. Attach release references only after authorized publication of the qualified set.
   A later rebuild with the same label is not the unchanged released B artifact.
4. First A later proves normal acceptance using unchanged B binaries/rules. N adds no
   invoice-only output, hidden activation, new genesis, mandatory sweep or forced reindex.

## 6. Acceptance and evidence

| Case | Required result / honest limit |
|---|---|
| Identity/profile or reconnect mismatch | Affected operation unavailable; existing data/ownership preserved |
| Unsupported payout or malformed bounded payload | Clear rejection at the applicable boundary; no substituted destination |
| Reward/maturity | Exact accepted outpoint/owner/amount; premature rejection and mature valid spend once H4 inputs exist |
| DAG reward/fees | Independent contribution/output ledger; excluded/zero branches assert absence |
| Relay/resources | Consumers agree on the applicable rule and final shape; unsupported policy remains rejected |
| Duplicate/lost submission reply | Original block reconciled; no duplicate money claim |
| Reorg/restart/IBD/pruning | Correct current state and explicit history limits at the recorded view |
| Hardware unavailable | P2-06 remains NOT RUN; software/bridge evidence keeps its narrower scope |

Each completed slice records package IDs, source/contract/profile/artifact revisions, command,
environment, expected/actual observations and limits in the existing PR/evidence record.
Queued/skipped/missing components are not PASS. Changes reopen affected consumers/checks;
outstanding material review and release parameters remain attached to their gates.
A foundation merge closes its advertised core acceptance only. Full P2/H4/H5/public B stays
open until the applicable wallet, services, network, hardware and review evidence joins.

## 7. Verified test entry points and their limits

The commands below are source-inspected regression entry points, not a live status board.
The latest Mining executed results and exact SHAs are in [MINING_NETWORK_RECEIPT.md §46](MINING_NETWORK_RECEIPT.md#46-mining-software-continuation-qualified-through-full-depth-recovery--10-december-2026). Historical H3/H4/H5 producer pairs remain in §§44–45.
They were not executed by this planning change. Run from the repository root on the actual
implementation revision, with the recorded toolchain/features. Select the affected baseline;
the list is not a requirement to rerun every suite after every document or unrelated edit.

| Existing command | Useful evidence and important limit |
|---|---|
| `cargo test -p kaspa-consensus --lib processes::coinbase::tests` | Existing subsidy and payload regression baseline; it does not select D07 values or cover the new compact B reward by itself |
| `cargo test --release -p kaspa-testing-integration --lib daemon_integration_tests::daemon_mining_test -- --exact` | Existing daemon/template/notification baseline. At the inspected source it uses simnet and a classical public-key payout; it is not H3 |
| `cargo test --release -p kaspa-testing-integration --lib daemon_integration_tests::daemon_utxos_propagation_test -- --exact` | Existing UTXO/peer regression baseline. It includes classical keys and a test-policy override; it is not normal B relay or wallet qualification |
| `cargo test -p kaspa-stratum-bridge --bin stratum-bridge` | Existing bridge component/lifecycle tests; no physical ASIC evidence |
| `cargo test -p kaspa-stratum-bridge --features rkstratum_cpu_miner --bin stratum-bridge` | Existing optional CPU-miner feature tests if that route is selected; running this command alone is not accepted-block/reward evidence |

The actual B H3/H4, reward matrix and three-node assertions must be added/adapted to the
selected existing harness with real B inputs. Record their exact test names, feature/profile
settings, invocation, executed-test count and relevant assertion results when implemented. A successful filter
matching zero tests, a compile-only result or a skipped case cannot close the assigned result.

Relevant source manifests are `consensus/Cargo.toml`, `testing/integration/Cargo.toml` and
`bridge/Cargo.toml`. The existing ignored emission verification is historical-regression
material; do not treat an ignored/default-not-run case as a fresh-chain supply audit.

## 8. Scope, estimates and next handoff

Reuse Phase 2's 1,650–3,750 changed-LOC planning envelope, estimate confidence 5/10.
This card partitions existing work and adds no budget. Hardware access/time is separate.
Pool accounting, public faucet, new PoW, permissioned launch, A privacy implementation,
new orchestration/migration frameworks and a second wallet/signer are outside this card.
