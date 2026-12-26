# E · Build, rehearse and decide on the exact candidate

[Execution index](README.md) · [Identity](I-identity.md) · [Qualification](Q6-qualification.md) · [Services](S-services.md) · [Existing Public Testnet checklist](../../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet)

Integration coordinates these steps under the existing release responsibilities. This plan does not authorize live deployment, publication, tagging, changes to branch protections, spending real funds or contacting projects or operators. Use approved isolated test environments. Any exercise requiring public infrastructure remains outstanding until authorized and actually observed.

[Resolve the evidence boundary](Q6-qualification.md#evidence-for-a-fresh-public-genesis) before scheduling public operations. The current default is hold for any missing mandatory result. The proposed qualification/public split needs a separate explicit owner decision if it changes the release checklist. Never let an automated job infer that decision from green private tests.

## E0 · Trace the inputs before editing automation

Run these read-only checks on the chosen implementation tree. Read each hit in context. Preserve historical selectors, documentation and failure fixtures. Change the actual candidate selection and expected assertions together.

```sh
git grep -nE 'pq-testnet-2|pq-devnet-1|--pq-testnet|--pq-devnet|admission_contract_version' -- .github/workflows testnet/deploy services/release-bundle
git grep -nE 'MUHASH|MuHash|muhash|RECOVERY_|--ignored|--exact' -- .github/workflows testing/integration/src
git grep -nE 'pq_address_profiles_v1|pq_genesis_reference|pq_profile|testnet-release' -- .github/workflows testnet/deploy
git ls-files -- testnet/deploy/pq-testnet-2 services/release-bundle .github/workflows
```

1. Make a two-column artifact map for old and candidate jobs. Include trigger/paths, checked-out commit and tree, tooling revision, lockfiles, compiler, features, test executable, CLI, node, miner, bridge, expected fixture and report, package/image names, retention, permissions and publication conditions.
2. Choose one reviewed integration revision. Record the actual checkout SHA and tree inside every producing job. PR head, synthetic merge, target branch and workflow tooling revision can differ. Treat a downloaded artifact name as a locator only. Verify its internal provenance and digest against the producer and expected revision before use.
3. Preserve the [internal review scope](../../DECISION_REGISTER.md#1b-owner-assigned-cryptographic-review). Attach applicable recorded reviews and limitations for this exact profile. Functional success alone never authorizes a broad security claim. Keep non-author rehearsal, independent operator evidence and public launch approval separate.
4. Start with build/check jobs only. Require no publication credentials in PR jobs. Never issue a release merely to exercise the packaging path. Retain an explicit non-publishing route for candidate rehearsals.

## E1 · Update the right workflow, then prove the test actually ran

| Existing file under `.github/workflows/` | Inspect and adapt | Evidence to reject |
|---|---|---|
| `pq-core.yml`, `mldsa-tests.yml` | Preserve old reference checks. Run C1–C5 candidate corpus, schemas and targets, independent Q1 vectors, dependency checks and selected native verifier tests. Compare declared compiler floor and actual tested toolchains | A runner compiler above the supported floor as sole compatibility proof, an unchanged 44-only corpus or cache hit |
| `mining-network.yml` | Trace both path lists and same-run binary handoff through payment, P2P, short recovery, public-profile and sustained jobs. Cover new storage/CF, hash, protocol encoding and simulator files where existing selectors miss them | A skipped relevant job, wrong profile, wrong test filter, missing receipt, or green log marker from a prior run |
| `wallet-stage-b.yml`, `shared-pilot.yml` | Keep pilot checks. Carry H2 public payout, H3, H4 and required supplement on one verified source. Validate the candidate selector, CLI, backup version, exact spend IDs and maturity | Pilot-only script result, missing continuation, plain-text secrets, proofs made under a previous source |
| `services-live-chain.yml`, `services-release-bundle.yml` and applicable API/Explorer workflows | Run [S](S-services.md) consumers against actual candidate reports and H4 receipts. Preserve build/test target coverage and runner requirements | Static sample or successful HTTP connection without the matched checkpoint, admission and writer fence |
| `testnet-release.yml` | Separate candidate build, preflight, two-node image run and output names from Testnet2. Retain same-revision verification, no-publish checks and existing authorization controls | A verified bundle for another profile, unsigned assumptions about provenance, mixed binary hashes or a stale tag |
| `ci.yaml` and existing cancellation filters | Confirm ordinary checks still cover changed packages and intended integration branches. Compare change lists to actual job runs, including a one-file change in each new subtree | Required work silently skipped because only a new crate, shared DB module or fixture changed |

**Example audit.** At intake `pq-core.yml` covers `crypto/**` and `consensus/**`. The narrower `mining-network.yml` includes selected stores, virtual/pruning processors, addresses and `protocol/flows/**`. Check new `crypto/quhash/**`, `consensus/quhash-store/**`, `database/**`, new store modules, actual protobuf/converter paths and `simpa/**` against both push and PR filters. Decide which *existing* job exercises each, avoiding broad duplicate long runs. Map edits to the existing acceptance checks. Adding a permanent required check is a separate decision.

### Reuse the full-depth and sustained job structure

1. Preserve the existing `RECOVERY_PROFILE=pq-devnet-1`, test name, historical genesis, calibration input and `PQ_MuHash_JOINED_WALLET_RECOVERY` expectations in their own run. Do the same for `pq_muhash_sustained_payment_resource_qualification` and its metrics. A text replacement of MuHash in a log is never a port.
2. Give the candidate its own exact test names, expected manifest, report schemas, allowed argv, fixture digests and output paths. List the tests in the **downloaded executable** and match the requested full name before starting. Capture the test harness summary. Require one success, zero failures and zero ignored for each one-case invocation. Preserve process status through any log pipeline.
3. Follow `QASPA_RECOVERY_CLI_BIN`, `QASPA_RECOVERY_WALLET_DRIVER`, `QASPA_RECOVERY_CLI_SESSION`, `QASPA_RECOVERY_WALLET_RECEIPT` and `QASPA_RECOVERY_SOURCE_TREE` from producer to joined readback. Resolve paths inside the job. Verify executable digests before invocation. Reject pre-existing receipt paths, missing fields, duplicate JSON results and a receipt emitted before the last required check.
4. Read the [Q6 timing analysis](Q6-qualification.md) before allocating runners. Split long history preparation from bounded joining, reopen and spend. Use only verified persistent checkpoints for resumable work. Separate unmeasured setup, warmup, measured window, drain and post-reopen. An interrupted measured hour starts over.
5. On failure preserve last stage, timing, binary/manifest hashes and sanitized diagnostics. Use an explicit allowlist for uploaded files. Keep the controlled H3 stopped-node handoff within its dedicated verified artifact workflow and access scope, separate from public release files. Treat wallet directories, keys, backups, passwords, environment files, database dumps and unreviewed terminal transcripts as private. Do not archive a whole workspace or write sensitive values to workflow outputs.

## E2 · Package a separately named, locally verifiable installation

Use `testnet/deploy/pq-testnet-2/` as a **read-only example for the existing network**. Decide after I0 whether to add a sibling package or factor shared, explicitly selected helpers. Preserve old startup, old reports and named volumes. Every example in new operator instructions must be exercised on the exact candidate.

| File in the current example | Change for the candidate package | Check on an isolated runner |
|---|---|---|
| `Dockerfile`, `Dockerfile.dockerignore` | Trace source SHA/tree, workspace, features, file inclusion and build targets `node`/`miner`. Include new crate manifests, modules and required build inputs. Exclude local wallets, databases and credentials | Clean checkout and no local untracked files builds. Compare embedded build info and binary hashes to the verified artifact map |
| `.env.example`, `kaspad.toml.example` | Use approved profile, ports, isolated data names and explicit discovery settings. Keep documentation addresses clearly non-operational. RPC private and unsafe flags off | Effective report equals I4. Missing identity, bad payout, test features or unsafe overrides refuse before network activity |
| `docker-compose.yml`, `nginx/edge.conf`, `nginx/edge-ws.inc` | Check service names, listener interfaces, volume ownership, supported proxy routes, limits and readiness. Separate public peer traffic from private administrative surfaces | Verify actual published ports, RPC reachability from allowed consumers, refusal from unauthorized test segment and stream reconnect behavior |
| `preflight.sh`, `test-preflight.sh` | Extend fixture lookup, expected admission, provenance, profile, address and image checks. Require exactly one trusted record and compare effective suite, witness, state, genesis and storage fields | Change each field alone. Include missing/duplicate record, wrong selector, old image, wrong payout, selected source mismatch, missing admission and stale directory. No start after refusal |
| `check-images.sh` | Keep two isolated nodes, valid solo payout, true work, sync, stop miner, stop peer, restart first node alone, then reconnect and mine | Compare exact sink and indexed output before/after restart. Next block and root agree. Tally real work and timeout. Separate this smoke result from Q6 and H4 |
| `bench-miner.sh`, `check-tag.sh` | Check new identity and payout in any benchmark. Preserve existing tag-to-source checks for an eventual authorized publication | Prove mining measurements have declared resources. Test negative release inputs in a local disposable fixture. Never create a real tag here |
| `JOIN.md`, `README.md` | Document exact package verification, identity, ports, trusted bootstrap, data permissions, backup procedure, mining, maturity, transfer, incident contact and limits | Non-author executes on a clean host using the package without editing source or relying on a private explanation |

**Specific stale assumptions.** Current preflight looks up Testnet2 in `pq_address_profiles_v1.json` and compares admission only when a source value was found. Keep historic compatibility isolated. On the candidate require a positively identified, locally expected admission version. A grep for a global constant cannot establish profile-aware dispatch. Current release automation also hardcodes Testnet2 paths in sparse checkout, build, payout selection, preflight, image archive, program archive, notes and join link. Trace both the tooling and source directories. Compare the exact reviewed join document at release source, not an evolving branch.

1. Build the node/miner images and the executable bundle from the chosen source. Coordinate [S5](S-services.md) on the actual installed `kaspad`, `miner-agent`, `kaspa-cli` and `stratum-bridge`. If build variants differ, record and qualify each shipping binary and its flags individually. Verify artifact manifests and digests on the receiving machine.
2. Repeat a clean build in a separate environment with pinned inputs. Compare binary/package digests and embedded source/version reports. Retain exact differences, including non-deterministic metadata, for disposition. Do not claim reproducibility from two successful builds alone.
3. Execute approved preflight before service creation. Confirm identity, archival role, permitted endpoints, storage availability and no preallocation. Run image smoke, full node and client rehearsals separately. A compose startup with all health checks green does not prove monetary continuity.
4. Keep the build/check path free of publication. Existing manual release behavior can publish when supplied a tag. Stop before that action. No build in this plan changes the release state.

## E3 · Join the owners' evidence without mixing runs

| Handoff | What the consumer must verify before continuing |
|---|---|
| I/C/Q → W/N/S | Same compiled and independently expected identity, report and fixture digests, accepted and refused bytes, build target and actual admitted shapes |
| W H2 → N H3 | Only the public covered payout and reviewed public projection cross into mining. Identity and destination match the issuing wallet. Private custody stays with W |
| N H3 → W H4 | Real eligible accepted reward, creating outpoint, exact score and amount, maturation and ledger reconciliation, accessible validated history and compatible endpoint |
| W H4 + supplement → S H5 | Restored operation, original bytes/IDs, accepted ordinary payment and change, exact public checkpoint and continuation results. Record any blocked or uncertain state |
| S H5 → Integration | Matched writer generation, SQL, REST, Socket and browser observations of the same accepted history, plus replay, unavailable-history and restart outcomes |
| Q6 + operators → Integration | Pruning and archive receipts, observed recovery, target workload, propagation, disk and host measurements, isolated clean installation and non-author report |

Run the H-series in that order on the same candidate. Local mocks can unblock isolated parser work. They cannot satisfy a later handoff. Check the stronger conditions in [N](N-mining.md), [W](W-wallet.md) and [S](S-services.md). Compare selected-chain hashes and DAA at a common checkpoint before comparing amounts. Freeze or capture coherent observations during reorg tests. A mismatch requires locating the first differing producer, preserving both observations and invalidating all consumers of that result.

### Same-source wallet and Services

Check the actual workflows at intake. On the inspected base the following differences matter for autonomous execution.

1. In `mining-network.yml` retain the controlled H3 handoff from a successful whole run on the required SHA. If the profile gains a distinct artifact name, change the lookup and all consumers with it. In `wallet-stage-b.yml` the candidate must consume that producer through [the qualified wrapper](W-wallet.md). Require both H4 and the bound supplement. A stand-in can only diagnose readiness.
2. In `services-live-chain.yml` the `live` job uses combined mode for a push or manual dispatch on `master`. Other refs can take sibling mode, read historical PR heads and finish with `H5_JOIN=NOT_RUN` without failing that step. Inspect the actual status file, H4 manifest, producer SHA, run IDs, coverage and browser results. A green job in sibling mode cannot prove a combined result.
3. During implementation, exercise [the actual H5 consumer](S-services.md) on a copy of the qualified H4 output from the integrated revision. Keep the production and pilot rules intact. For the candidate, compare the retained node marker to the compiled profile's actual admission revision. The current global constant extraction cannot be assumed to select the right row. Reject wrong-profile, replay, missing supplement and stale-source inputs before resuming the copy.
4. Also run the separate `integrated` three-node job. It builds a wallet CLI and runs its own scenario without consuming H4. It cannot replace the H4-backed comparison. Where those two exercises use distinct chains, reconcile each internally with its own ledger, never by comparing balances between them.
5. Recheck required checks and actual trigger paths on the final source. Reuse an existing eligible run. If a required same-source producer did not run, use the supported non-publishing path on the selected source, in Mining → Wallet → Services order. If coverage is missing, adapt the existing workflow for that candidate and verify the changed revision. Do not rely on merging unverified code to discover whether the money path works. After ordinary integration, verify the required combined result at the actual resulting revision. Never relabel a PR rehearsal as that result.

## E4 · Rehearse the actual network and archive roles

1. Inventory the required three or more independently operated nodes. Record operator control of updates, access and recovery, hosting/provider, network paths, dates and versions. Record template production, miners and hardware concentration separately. Multiple containers on one host provide process isolation only.
2. Before first block arrange at least two complete native archives across independent host/storage failure domains. Enable `--archival` from genesis on project launch/reference/archive nodes. Capture the effective role and first stored body. Budget growth, retention, restore time, backups and monitoring from measured data.
3. For the approved Qaspa-only discovery design verify actual listeners, advertisements and ingress. Current PQ defaults are local and disable DNS. For explicit bootstrap distinguish `--addpeer` with normal discovery from `--connect` which suppresses it. Do not silently enable inherited DNS. Validate address admission and normalization for public versus explicitly private test routes.
4. Start a clean node with empty peer storage. Verify first comparison against trusted local identity, learned peers, independent peer connections and eventual sync. Repeat with an unavailable seed, stale answers and only untrusted answers. Record failure visibility, actual recovery path and time, independent discovery after first contact, and operator action if required. Do not claim a permanent isolation issue solved by a manual peer injection alone.
5. Run same-protocol wrong-network fixtures in both directions, including independent representations of historical networks. No traffic to external public nodes is needed. Verify mismatch precedes gossip, IBD and relay. Reconnect the intended peer and observe valid block and payment propagation.
6. Isolate approved test peers, delay one node, restore connectivity, observe a competing tip and converge. Record parent sets, sink, point, queue root, watched outputs, exact accepted and removed IDs, index generation and wallet reconciliation. Repeat restart during catch-up. Keep the independent archive sources intact.
7. Collect block and transaction propagation p50/p95/p99 by path using matched object IDs and declared clock accuracy. Report clock uncertainty, missing data, output traffic, actual bandwidth shaping and resource headroom. Compare to existing assumptions without inventing a deployment threshold.
8. Select a protected common checkpoint. For each archive record first/last hash, coverage, gaps, header/body availability, transaction and payload bytes, accepted ordering, issuance and state continuity. Produce a consistent backup using the supported stopped-store or coordinated snapshot process. Never copy a moving DB file-by-file as a verified backup.
9. Restore on separate empty storage. Verify full native coverage again, extend beyond the checkpoint, rebuild the required Explorer view and compare against independent node observations. Exercise loss of one archive in a disposable rehearsal. An indexed SQL projection or newly enabled archival flag on pruned data cannot fill missing historical bodies.
10. Give the written runbook and sealed package to a non-author on a clean machine. Record every undocumented command and failure. Require verification, join, mine, spend after maturity, restart, recover and compare. Amend instructions and repeat affected steps. Record software-only scope, no production value of funds and what remains unqualified.

## E5 · Re-evaluate after a change or failure

| Change or finding | First repeat | Downstream handling |
|---|---|---|
| Chain ID, header inputs, genesis, suffix, HRP or admission | I0–I5, affected C/Q vectors, peer and client negatives | Regenerate manifests, repeat real starts, H2–H5, Q6 and release checks on a consistent fresh instance as required |
| Payment context, key format, witness, signed payload or cap | C1–C6 and affected W restore/fee tests | Rebuild public fixtures and rerun reward spend, relay, resource campaign and S projections |
| Record bytes, cursor, pruning, DB families or checkpoint | First affected Q task through Q6 | Repeat identity if anchor changes. Recheck persisted state, archive restore, publication and actual next block |
| Peer format or negotiation | I4 and Q5 | Repeat both IBD modes, interrupted join, old/foreign rejection, deployment and routed observations |
| CLI, miner, indexer, package or binary change | Affected owner tests, source/build and identity comparison | Reproduce the integrated evidence required on the new SHA. No relabeling of old runs |
| Endpoint-only change | Manifest comparison, discovery, outage, private exposure and clean installation | Record unchanged consensus facts separately. Repeat affected operator observations |
| Docs-only or measurement instrumentation change | Review exact diff and build provenance | State what is unchanged, what was measured under a different binary and what the release checklist still requires |

For every failure stop publication, retain private diagnostics and protect existing funds, wallets and directories. Classify as identity, construction, validation, persistence, transport, consumer, resource or procedure. Fix the first demonstrable fault and replay both the failing input and its positive neighbor. Never disable an assertion, reuse a wrong directory, force a consensus downgrade, reset a public chain or declare a different algorithm on the strength of a failed rehearsal.

**Final decision record.** Submit the exact release SHA/tree, manifest and artifact digests, independent genesis evidence, effective rules, checklist statuses, measured limits, archive and operator receipts, known gaps, contact and incident responsibilities, launch timing and review disposition. Mark unmet items explicitly. Leave publication on hold until the owner reviews that exact candidate and authorizes it. This does not select Mainnet state or transfer Testnet balances.
