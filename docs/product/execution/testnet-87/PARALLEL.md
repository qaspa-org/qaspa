# Delivery order for one public Testnet

[Execution index](README.md) · [Engineering choices](ENGINEERING.md) · [Owner decisions in Russian](OWNER.ru.md) · [Line budget](../TESTNET_87_QUHASH.md#5-changed-line-budget)

**Start with the independent work below.** Use this page as the scheduling authority for the 13 implementation guides. The guides describe what to change and how to verify it. Their whole-card inputs apply to the named integration result. A source comparison, historical fixture or independent test can start earlier where the table explicitly permits it. This page adds no approval, package, CI gate or separate protocol specification.

The [full assignment](GOAL.ru.md) runs through every row including verified private E2E. Technical sequencing does not split the assignment into optional phases. No development task needs a new product vote today. Read [the engineering choices](ENGINEERING.md) when a guide asks for an approved value. The technical owner can resolve an engineering value by the specified review and record it in the existing protocol and common corpus. A production decision stays with the product owner. Keep pending values out of real startup and preserve historical selectors.

## First assignments

After authorization to implement, use the current target, pin the donor and inspect the overlap once. Spend the next available capacity in this order. Letters below identify existing responsibilities. They are scheduling shorthand only.

| Editor | Start immediately after source intake | Own now | Deliver first | Do not touch yet |
|---|---|---|---|---|
| 1. State | [Q1](Q1-primitives.md) donor-only build and golden cases | `crypto/quhash/**`, agreed hash domain hunk | Verified empty cursor and donor vectors, measured compiler blockers. Send empty root to I before completing the local adapter | DB, public identity, live selection |
| 2. Payment | [C1–C3](C1-C3-signing.md) definitions and baseline | Signing, message and material rows for the single protocol writer, old corpus and independent trace | One proposed format with positive and negative examples, then typed suite and key owner | Profile globals, wallet records, resource policy edits |
| 3. Integration and identity | [I0–I2](I-identity.md), [source reconciliation](ENGINEERING.md#moving-source) | One source comparison, manifests and lock, protocol amendment, local profile row, inverse mapping and integration branch | Handoff of exact qualification inputs and effective rules. Build independent identity bytes as soon as Q1 supplies the initial root | Publication, final public constants, activation |
| 4. Storage and synchronization | [Q2](Q2-storage.md) existing DB open tests and [Q5](Q5-wire.md) schema survey | Existing DB test fixtures, baseline retries, storage and transport proposal. Focus on DB first | Agreed family and error mapping, baseline reopen and reset tests. Queue storage starts on the Q1 interface | Live CF creation, broad proof edits, new wire assignment in isolation |
| 5. Consumers | [W](W-wallet.md), [N](N-mining.md) and [S](S-services.md) existing 44 controls | Split existing ownership across W/N/S if available. Start with W custody, N payout and S profile refusals | Known historical fixture digests, exact negative tests, list of hardcoded assumptions and expected producer fields | Deriving a suite from payload length, replacing legacy artifacts, real funds or external hosts |

These are work assignments within the [existing ownership split](../../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet). The identity editor is the Core writer working with Network and Integration. Keep W and S under their assigned ownership even if one editor prepares fixtures for both. If staffing is tight, assign one person to the fifth row and handle its items in the stated order. If W, N and S have separate owners, they may work concurrently in their own paths. Do not create a standing worker for a dependency that has no useful work available. No additional branch is needed just to collect fixtures.

**Early checks within the full assignment.** The first two review groups HASH + RECORD and C1–C3 total about **3,815 changed lines** including tests (1,900 + 1,915). Add only the shared identity work needed for those cases from I's own allowance. These checks are part of the complete 20,670-line estimate. Continue directly to each newly available row without asking whether to proceed. Check the verified empty and nonempty queue, actual compiler support, both payment validation routes, measured witness size and old-profile controls. If a mismatch appears, isolate the relevant rule before spreading its encoding into storage, wire or consumers. Independent work continues. The next state risk to retire is STORE → OPEN with durable reopen, followed by interrupted peer recovery. No existing monetary history needs conversion.

### Team size and work queue

- **One editor.** Read the graph top to bottom. Work on the first ready row that shortens the state or payment path. Prepare the long test environment while builds run. A single editor need not execute independent tasks simultaneously.
- **Two editors.** Put one on Q1 through Q4 and one on I/C. The latter owns shared files. When the I/C interfaces settle, that editor can finish Q5 schema and consumer prerequisites while the first finishes Q4. Move to W/N/S in order of missing dependencies.
- **Three editors.** Reserve one for Q1/Q3, one for Q2/Q4/Q5 and one for I/C, then W/N/S. The Q1 editor can take N and daemon fixtures during the Q2 wait. Transfer the shared processor file explicitly from Q3 to Q4.
- **Four or five editors.** Use the dispatch table. After Q2a the state editor starts Q3 fixtures, the storage editor completes Q2b and the integration editor can take Q5 schema work when the shared files are free. After C5 the payment editor can take Q5 conversion tests or W's requested consumer fixtures. Agree ownership first.
- **More capacity.** Prefer separate W/N/S work, independent expected-byte checks and release exercises on available hosts. Do not assign two implementations of one consensus rule. The serialized parts of Q3, Q4 and H3→H4→H5 do not get faster through duplicate writers.

## Dependency graph

A dependency means that the named *output*, including its applicable local check, exists on the source being consumed. It does not mean waiting for the entire other branch, publication of a PR, a manual reply or every long-running test. For review and merge, use a real integrated branch containing the dependencies. A test-only proposal cannot unlock a production dependency.

```text
  Source and current decisions
      ├── donor primitive tests ──> local records ──> storage ──> DAG ──> export ──> install ─┐
      ├── closed contract ──> signature / VM ──> policy / corpus ──> consumers            │
      ├── identity inputs + empty commitment ──> startup guards ──> reports                │
      └── peer contract + ordered fixtures ──> conversions / responder preparation ────────┤
                                                                                         ▼
                                            complete transport and private node on one tree
                                                     ├── C6 actual payment and Q6 sync
                                                     ├── wallet / miner / Services joins
                                                     └── release packaging and long preparation
                                                                  ▼
                                   same-source H2 → H3 → H4 + supplement → H5
                                   recovery and workload run independently when ready
                                                                  ▼
                                evidence reconciliation → release decision or hold
```

The table is authoritative for prerequisites. Rows are ordered topologically. The **Ready after** column lists all required immediate predecessors, without transitive repetitions where possible. A row may begin as soon as its dependencies are ready, even if an earlier independent row is still running. Use the existing PR description or local work record for status.

| Task | Ready after | Action and existing guide | Finished when |
|---|---|---|---|
| BASE | none | [Capture actual sources](README.md#source-intake), choose current intended base, mark conditional overlaps and legacy fixtures | One checked input record shared by all editors. No branch switch on a moving review head |
| FORMAT | BASE | [I0](I-identity.md) with C1, Q1, Q2 and Q5 owners. Record isolated profile construction, payment and record framing, version and compatibility worksheet | Relevant definitions reviewed, public parameters still separate. Give independent fixture builders the frozen input bytes |
| HASH | BASE | [Q1.1](Q1-primitives.md) primitive build, initial cursor, donor tests and compiler checks | Pinned primitive output and actual supported build. No Qaspa network required |
| RECORD | FORMAT, HASH | [Q1.2–Q1.4](Q1-primitives.md) local record, net events and legacy equality | Independent and production bytes agree. Queue interfaces available |
| PROFILE | FORMAT, HASH | [I1–I2](I-identity.md) qualification identity and C1 profile/context declarations | Constructible closed test profile, independently computed anchor, historical round trips. No ordinary selector yet |
| STORE | RECORD | [Q2a](Q2-storage.md) codecs, range iteration, minimal family plumbing and cache-safe helpers | Named-store tests, reopen and rejected-write cases pass. No production DB opened |
| SIGN | PROFILE | [C1–C3](C1-C3-signing.md) typed key, canonical messages, VM and both validation paths | Actual sign/verify and old/foreign refusals. No independent config fallback |
| OPEN | PROFILE, STORE | [I3](I-identity.md) and [Q2b](Q2-storage.md) startup guard, DB schema and safe open | Candidate test harness opens and reopens. Wrong profile cannot change disk. Confirm interrupted-state detection |
| POLICY | SIGN | [C4–C5](C4-C6-admission.md) admission, independent corpus, calibration | Measured payment examples, caps, fee/dust and actual signed public fixtures delivered |
| DAG | OPEN | [Q3](Q3-virtual.md) selected-parent updates, templates, rollback and cache publication | Fixed replay and next template agree after reorg, failure and reopen. Exercise the state transition with isolated accepted-event fixtures. Repeat with validated 87 spends at NODE |
| WIRE | RECORD, PROFILE | [Q5.0–Q5.2](Q5-wire.md) review wire table, implement isolated conversions, support and negative fixtures | Reviewed envelope and bounded routes. No incomplete handshake or stream advertised. Pin final bound with DAG before joining |
| EXPORT | DAG | [Q4a](Q4-recovery.md) stable point, reconciliation, ordered export | Local fixture and paging verified. Producers can test cancellation using the actual API |
| INSTALL | EXPORT | [Q4b](Q4-recovery.md) install, result propagation, reset, checkpoint recovery | Imported state, readiness and index generation survive all required resumptions. Include all mechanical callers of any changed shared signatures |
| SERVE | EXPORT, WIRE | [Q5.3](Q5-wire.md) responder, bounded byte accounting, expiry, handoff to transport | Actual ordered stream, peer cancellation and cleanup with a local fixture. Preserve current wrappers |
| SYNC | INSTALL, SERVE | [Q5.4–Q5.6](Q5-wire.md) receiver, route registration, proof and catch-up call sites | Both routes use installed-instance reset. Interrupted join agrees with uninterrupted join. Wrong support refused |
| REPORT | POLICY, OPEN | [I4](I-identity.md) in-memory effective reports and RPC producers for the selected row | Independent expected tuple, actual payment and state metadata, fixture revisions passed to all consumers. No claim of successful network sync |
| WALLET | REPORT | [W0–W6](W-wallet.md) covered random keys, refused unsupported root operations, CLI and payment integration | Issuance, backup, restore, original-byte retry and capacity controls pass locally. H2 producer ready |
| MINER | REPORT, DAG | [N0–N8](N-mining.md) payout validation, template, miner, bridge and ledger fixtures | Identity, payout, header, reward and maturity checks wired. Use disposable public fixtures for development. Actual funded N1 and N6–N7 evidence waits for H2–H4 |
| SERVICES | REPORT | [S0–S5](S-services.md) projections, reconnects, packaging and test setup | Candidate fixtures traverse APIs and reject stale identity. Live assertions remain open |
| NODE | REPORT, SYNC | [I5](I-identity.md) integrate the guarded private executable and all selected paths on one source | No bypass, no implicit defaults. Historical starts work. Actual local identity, negative startup and peer checks pass. Repeat DAG replay and reorg with validated 87 spends |
| PAYMENT | NODE | [C6](C4-C6-admission.md) real transaction admission and ordinary peer acceptance | Exact input/output, ID, charge, payload, acceptance and persistence verified |
| DAEMONS | NODE | [Q6.1](Q6-qualification.md) short simulator and both daemon routes using test-owned payouts | Both branches proved, actual detach and correct next template, with explicit test overrides recorded |
| BUILD | PAYMENT, DAEMONS, WALLET, MINER, SERVICES | [E0–E2](E-release.md) integrate final source, build and capture one set of binaries and fixtures | Source and artifacts verified. Reconfirm applicable tests on combined tree. No external publication |
| PAYOUT | BUILD | [W H2 and N1](N-mining.md) create the real covered public payout from the measured CLI | Public projection matches the wallet. No private material transferred |
| REWARD | PAYOUT | [N9 H3](N-mining.md) produce one actual retained reward and evidence | Complete correct-source workflow, verified node snapshot and reward ledger. No peer funding substitute |
| SPEND | REWARD | [W7–W8 H4](W-wallet.md) spend, restore, retry, continued operation and supplement | Acceptance by exact IDs plus the required supplement on the same handoff |
| PROJECT | SPEND | [S6 H5](S-services.md) native history, SQL, API, Socket and browser | Projections and reorg/restart evidence match H4 and independent observations |
| HISTORY | PAYOUT | [Q6 recovery](Q6-qualification.md) real authorized history, two points, interrupted join and archive recovery | Recovered receiver spends a separately reserved output. All identity and elapsed-history limits marked |
| LOAD | BUILD | [Q6 workload](Q6-qualification.md) separate funded direct-signer cohort, full measured hour, drain and reopen | Ledger matches, exclusions and resources recorded. Report co-location or interference explicitly |
| OPERATIONS | BUILD | [E4](E-release.md) prepare archive roles, install and network exercises to the extent authorized | Private observations separated from independent public ones. Record authorization, missing resources and unresolved claims |
| DECISION | PROJECT, HISTORY, LOAD, OPERATIONS | [E3–E5](E-release.md) reconcile evidence and [remaining decisions](OWNER.ru.md) | Reconcile all rows and show any missing results. An incomplete private E2E remains unfinished. Keep final owner authorization separate before public launch |

**Readiness details.** FORMAT defines how to derive values, with precise compatible encodings. HASH supplies the verified initial digest before PROFILE fills the result. STORE covers only the locally tested persistence boundary. PROFILE owns the C1 context declaration, SIGN owns payment behavior. Each may test in isolation without a running candidate. WIRE can exercise conversions without the importer by using reviewed bytes. Q5's complete exit requires INSTALL and SERVE. Absent an interface, implement only tests or non-activating parts of the affected row.

### When one task is blocked

1. Record the earliest missing input or failed observation once. Assign it to the writer of that interface. Mark only its dependent outputs unavailable. Report an issue immediately when it affects an earlier accepted property, a release commitment, data integrity or owner control.
2. If HASH cannot build on the supported compiler, continue FORMAT, historical controls and the donor comparison. Do not invent the commitment. If INSTALL is incomplete, continue SERVE and consumer work. Do not register the live route. If the independent operators are unavailable, complete local joins and submit an explicit hold with the missing observations.
3. Take the first ready item on the longest unfinished chain with an available writer. Do not start another implementation of a blocked dependency. On a fix, validate the affected row first and apply the [retest table](#minimal-retest-rule). A missing optional exercise need not hold unrelated changes.
4. When no remaining work is authorized, deliver the evidence, the smallest unresolved decision and the exact next task. Do not let waiting for an external approval keep a build worker occupied.

## Shared edits and merge order

1. **Queue small changes, not entire teams.** Integration alone writes the workspace manifests and lock, protocol amendment and common fixture index. Other editors submit their required entries or hunks once. I owns the final edit to `config/params.rs`, address exports and daemon composition. Q2 supplies its builder changes and SIGN supplies its constructor change. Never ask three agents to independently regenerate one lock.
2. **Keep shared interfaces compilable.** Q2 owns the store and factory API. Q3 owns the ordinary virtual processor first and transfers the file to Q4. INSTALL owns the fallible manager/index signatures **and the minimal affected callers** in `ibd/flow.rs`. SYNC takes the file only after that revision. SERVE may prepare its responder concurrently in a separate module. WIRE leaves the live registration and handshake switch to SYNC/NODE.
3. **Separate fixtures by claim.** C5 publishes expected public data, not generation secrets. W/S/N consume it without redefining the contract. Integration owns shared `testing/integration/src/lib.rs` declarations, workflow changes and combined tests. C6 owns payment test cases, Q6 owns daemon and recovery cases. Agree order for edits to `pq_payment_tests.rs`, with C6 before LOAD.
4. **Use the actual branch graph.** Independent, safe changes can target current master. A dependent change may target the reviewed predecessor or a deliberately joined integration branch. Record the parent SHA. When two outputs are required, test the actual joined tree. Avoid opening a PR that cannot compile against its declared base. If a necessary declaration and its mechanical callers cannot be split safely, keep them together. Preserve useful ancestry under the repository's merge policy.
5. **Advance without a global wait.** After a parent changes, recompare only the affected interfaces and use existing exact checks where valid. If a parent was squashed, verify its resulting tree and move the dependent work without duplicating the parent diff. Never treat a green branch with different code as combined qualification. Required checks and protections still apply.
6. **Revert by dependency.** A pre-activation leaf can be reverted separately after checking callers. When an interface already has dependents, undo the dependent changes first or revert the coherent unit. An existing persistent store, signed transaction or operator installation needs its recovery procedure. A Git revert alone cannot undo those effects.

### Review budget

These are review groupings of the existing estimate. They do not prescribe a branch per row. Keep independently reviewable deliveries near or below 2,000 changed lines where coherent. Split further only at a passing useful boundary. The figures include the associated tests.

| Review ownership | Estimated changed lines | How to avoid rework |
|---|---:|---|
| HASH + RECORD | 1,900 | Q1 donor primitives first, local adapter second. One dependency resolution |
| STORE | 1,750 | Minimal family support needed by the real spend-store test belongs here |
| OPEN storage portion | 1,750 | Leave profile names and marker construction with I |
| DAG | 2,000 | Queue transition and matching durable publication stay together |
| EXPORT / INSTALL | 1,150 each | Verify the export before depending on it for local import |
| WIRE + SERVE + SYNC | 1,800 | Stage schema and responder, then join the receiver. Split by working seam if measured growth requires it |
| DAEMONS | 450 | Import the two useful scenarios, separate long-run harness |
| C1–C3 including payment declarations in PROFILE | 1,915 | Include the two actual script routes and 44 controls |
| POLICY / PAYMENT | 835 / 480 | One independent corpus, one real admission path |
| I across FORMAT, PROFILE, OPEN, REPORT and NODE | 1,180 | Record integration glue once against its owning component |
| WALLET | 1,470 | Includes the original root-adaptation allowance. Re-estimate actual changes for the random-only public path |
| MINER / RPC consumers / SERVICES | 265 / 135 / 1,230 | Keep release-bundle internals with S. Track Socket edits separately within the consumer actuals |
| BUILD and cross-system harness | 1,210 | Excludes repeated execution time, hardware and infrastructure |

The original base is **20,670**. Count changed hunks once across integrated endpoints. Re-price after the actual compiler build, first durable reopen, two-node interrupted join and first 87 reward spend. If transport byte control, package qualification or Socket needs unbudgeted code, show the measured increase. Do not pay for it by dropping a required test.

## Running the long work once

- Before BUILD, prepare the private setup, size disk, estimate time, obtain the permissions specific to the actual hosts and test cheap checks. Never use the final public domain for a convenience fixture. Keep the two release archives planned before its genesis.
- After BUILD, LOAD funding, operational preparations and PAYOUT can start independently. Start HISTORY when the covered payout is available. It may use a distinct wallet allocation or fixture on a separate private instance. Allocate **different** rewards and protected keys for HISTORY and REWARD. Never spend the H3 outpoint to fund the load generator.
- Run H2 → H3 → H4 and supplement → H5 once on the verified candidate. H5 parser checks can run before H4 using ordinary fixtures. Only the live projection depends on its actual accepted operations. Reuse the stopped H3 snapshot exactly through the supported workflow. Keep separate copies for destructive drills.
- Isolate the measured host. Concurrent full-depth mining or an archive rebuild on its CPUs, disk or network would change the experiment. With one authorized host, prepare the shared sources once, pause conflicting work at a verified checkpoint and schedule the measured hour and drain alone. Record restart times and topology. No local node count substitutes for operator independence.
- Preserve the first full-depth checkpoint for receiver tests while a separate copy advances to the next point. A pruned source that advances during the first transfer may legitimately require a new point. Do not mix snapshots. Reuse one history only when the source, identity, rules, verified checkpoint, archive state, wallet ownership and test isolation permit it. Distinct experiments need distinct output directories and receipts.
- Current planning example for history is about **54 hours through the second sample in total** at target rate. It already includes the first sample. The nominal funding prefix plus one real hour is about **2 h 14 min** before drain. On independent hosts, calendar time follows the slower simultaneous branch plus joins. Do not add 42 h and 54 h or promise a coding deadline from these counts.

## Minimal retest rule

| If this changes | Reuse if unchanged and identifiable | Re-run before making the affected claim |
|---|---|---|
| A written guide or a test filter | Existing build and raw observations where provenance permits | Links/render or actually select the missing case. Follow required CI on the new head |
| A golden expectation | Raw inputs, existing binaries | Independent calculation, comparison and affected parser/consumer checks. Reject expectation changes justified only by matching the implementation |
| A single consumer or packaging detail | Verified consensus corpus as comparison material | Consumer contract, package preflight and required same-source joins on the new candidate |
| Signing or state bytes, profile tuple or DB layout | Historical fixtures only under their original identity | Affected vectors and all dependent validation, persistence and integrated claims per [E5](E-release.md). Incompatible private instances start isolated |
| A watcher lost contact | Original job ID, run attempt and existing outputs | Reattach to that job. Retry the failed or missing work only after establishing a terminal outcome |
| A long test failed midway | Validated setup or permitted durable checkpoint | Resume where the scenario permits. An interrupted timed hour needs a new complete measured hour. Never repeat a payment as a monitoring retry |

Use the [existing handoff form](README.md#handoff-and-review). Record the current row, exact input revisions, concrete evidence or missing result, next consumer and any retained job handle. One record can satisfy multiple checks when it actually demonstrates each required observation. Do not create a second reporting system.
