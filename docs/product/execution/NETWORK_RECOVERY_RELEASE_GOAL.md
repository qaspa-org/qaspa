# Goal: Stage B End-to-End Integration, System Integrity and Recovery Qualification

**Accountable implementation owner:** Artem (`artemrootman`), with Wallet changes in #58 (W) and Services changes in #55 (S).
**Repository:** `qaspa-org/qaspa`.  
**Product stage:** Stage B — transparent PQ payments.  
**Existing package scope:** P2-08 service-side consumption and qualification; P3-02, P3-03, P3-05, P3-06 and P3-07. Merged #37/#35 are the baseline; residual Wallet qualification is #58, service recovery/release is #55.  
**Release gates:** G7 network recovery, G8 services consistency and G9 release/operations preparation.  
**Planning envelope:** **3,400–5,250 new handwritten LOC**, including production code, tests, workflows, scripts and operator documentation. Target approximately 2,050–3,150 LOC of tests and qualification code; the remaining 1,350–2,100 LOC is production code, narrowly scoped scripts/configuration and operational material. This is the original whole-goal estimate, including work now implemented; it is not a fresh remaining-work allowance or a LOC quota. Re-estimate demonstrated residual gaps using the Remaining Work Ledger.
**Complexity:** 8/10 overall. **Target reliability after qualification:** 9/10. **Estimate confidence:** 5/10.

This is a continuation of the accepted MVP, not a new product phase, protocol, infrastructure platform or release authorization.

**Immediate environment — owner clarification (9 December 2026):** first operate the [closed shared pilot](../QASPA_MVP.md#closed-shared-pilot--owner-clarification-9-december-2026) for the owner and Artem on one server. Reuse the existing PQ devnet contract, real PoW/rewards/payments, separate node processes/data directories and the persistent bundle lifecycle. C/N supply the controlled inputs and H3 receipts now; W/S consume them without waiting for public genesis or seeds. Keep normal stop/restart separate from an explicit coordinated reset, preserve wallet backups, and record actual miner pacing and history coverage. This intermediate pilot receipt does not weaken the full DONE criteria below or qualify public network/independent-operator claims; public-profile integration remains a subsequent milestone.

## 1. Goal and exact finish line

**The central purpose of this Goal is to integrate the actual Stage B components into one coherent candidate and prove end-to-end that the complete system behaves as designed.** It is not a collection of isolated Wallet, API, Indexer or Explorer checks. The decisive result is one reproducible run in which the real node/mining path, PQ Wallet, accepted-state indexer, PostgreSQL, REST API, Socket.IO and Explorer all observe the same chain identity, accepted transactions, outpoints, exact amounts and recovery transitions.

Complete the existing Wallet and Services contributions, consume the actual C/N producer contracts and H3/H4 evidence, then assemble and qualify the combined system. Network recovery, service reliability and release operations are supporting requirements that prove this integrated system remains correct under failure and can be reproduced by an independent operator.

The resulting system must be able to:

1. Start three or more independent Qaspa nodes on the same declared controlled profile and compare their actual accepted state, not merely their displayed tips.
2. Add a fresh node and a fresh service database after chain history already exists; synchronize the declared history range and make the coverage boundary explicit.
3. Survive node/indexer/API restarts, delayed peers, temporary partitions, reconnects, selected-chain reorganization, duplicate or reordered observations and an unavailable RPC source.
4. Preserve the exact distinction between observed block data, selected-chain accepted transactions, current virtual UTXOs, wallet-spendable funds and historical receipt coverage.
5. Apply accepted creation/spend/reorg effects and advance the durable index cursor as one coherent, replayable prefix.
6. Keep PostgreSQL, REST, Socket.IO and Explorer consistent with the authoritative node at the same declared observation checkpoint.
7. Restore service data and configuration from a real backup into an isolated environment, resume indexing without losing or duplicating monetary effects, and verify a subsequent real PQ payment.
8. Build a release bundle from an exact source revision, record artifact hashes and configuration provenance, install it on a clean Linux x86_64 environment and execute the documented recovery procedure.
9. Retain honest unsupported states whenever the selected node/source cannot provide the history or proof required by a claim.

**DONE means:** all applicable steps in this Goal are implemented and qualified on exact recorded source revisions; the merged #35/#37 invariants remain intact and current #55/#58 review findings are resolved; current H3/H4/H5 receipts have verified producer provenance; G7 service-side recovery scenarios and G8 cross-component comparisons pass; G9 bundle/installation/operator-recovery rehearsal is reproducible; independent review has no unresolved critical/high issue in this contributor's scope; and every excluded or unavailable capability is explicitly recorded rather than silently promoted to PASS.

A green build, a healthy process, a matching tip, isolated subsystem PASS, an old H3/H4/H5 receipt, an API response, a screenshot, an uploaded archive or a successful restore command alone does not satisfy this Goal. The final acceptance is a combined, exact-head end-to-end result across the real component path and the required failure/recovery cases.

## 2. Authoritative project documents

Read and follow these documents; this Goal refines their existing packages and does not override their contracts:

- [Repository agent instructions](../../../AGENTS.md)
- [Product scope and accepted Stage B direction](../QASPA_MVP.md)
- [Current project status](../STATUS.md) — dated snapshot; verify live GitHub state before relying on its SHA/status fields
- [Remaining work and acceptance ledger](../REMAINING_WORK_LEDGER.md)
- [Public Testnet and Mainnet readiness checklist](../LAUNCH_READINESS_CHECKLIST.md)
- [Phase 2 — mining/network](../phases/PHASE_2_MINING_NETWORK.md), especially P2-08
- [Phase 3 — services/release](../phases/PHASE_3_SERVICES_RELEASE.md), especially P3-02 through P3-08
- [Services Goal](SERVICES_GOAL.md) and [Services implementation card](SERVICES_RELEASE.md)
- [Wallet Goal](WALLET_GOAL.md) and [Wallet implementation card](WALLET.md)
- [Chain/reward/service accounting](../details/CHAIN_ACCOUNTING.md)
- [Composed failure scenarios](../details/COMPOSED_FAILURES.md)
- [Wallet recovery contract](../details/WALLET_RECOVERY.md)
- [H0–H7 delivery handoffs](../details/DELIVERY_HANDOFFS.md)
- [Team execution and ownership rules](../TEAM_EXECUTION.md)
- [Execution map and branch rules](README.md)

The existing package IDs and G-gates remain authoritative. This Goal does not add a P2-10, P3-10, new D-item, new protocol field or new release gate.

## 3. Current source snapshot and follow-up ownership

**Post-merge checkpoint — 9 December 2026.** Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash.

Mining #34 `97a38771` / H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042); Wallet #37 `bf43457d` / H4 and supplement [48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962); Services #35 `d41d5f26` / H5 [48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332). The actual H5 job 148335904577 logged H5_JOIN=PASS in sibling mode against those H3/H4 runs; Chromium 7 passed, zero skipped/failed/flaky. Wallet H4 artifact 16290807481 has GitHub-reported SHA-256 7052ba6d4695d785e35dbf30f7975e1587c772a6321ceb587dbc3adb2e8e08c9. This is recorded producer-source evidence, not a new independent download/hash verification or a combined master receipt.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

**Current qualification:** see [STATUS.md](../STATUS.md#qualification-at-this-snapshot) for the dated exact-head run/job results, including failed tests hidden by a green workflow. Preserve the final producer receipts above as historical source evidence; they do not qualify #55, #58 or a new combined master. The failed final #37/#35 Package Trial lanes remain recorded there.

| PR | Final producer source / merge | Evidence / remaining boundary |
|---|---|---|
| #34 Mining | `97a38771` / `d0412f4e` | H3 PASS; physical ASIC, full-depth node IBD/pruning/archive and public launch remain separate. |
| #37 Wallet | `bf43457d` / `8956a469` | Wallet Stage B/H4 and supplement PASS; residual qualification in #58. |
| #35 Services | `d41d5f26` / `3504f693` | H5_JOIN=PASS, sibling mode; G7/G8/G9 follow-up in #55. |

Use historical Stage 0 checklists below as regression requirements only. Do not reopen merged #35/#37 or repeat their completed implementation. For remaining G7/G8/G9 work use #55 and for Wallet recovery use #58. Review current head, base, exact-run results and receipts before every integration step. A same-checkout combined result is required before claiming integrated qualification.

## 4. Responsibility and source ownership

Artem (`artemrootman`) owns the residual Wallet acceptance in #58 and the original Services residuals plus service-side/release portions of this Goal in #55. The project owner retains C, N and overall integration/release authorization.

**Owner-approved Public Testnet continuation (9 December 2026):** [owner-approved Public Testnet execution split](../QASPA_MVP.md#public-testnet--owner-approved-execution-split-9-december-2026). Finish #55/#58 and prepare the existing Wallet, Explorer, API, Socket.IO, Indexer and PostgreSQL configuration/packaging for the single owner-provided Testnet profile. Include operational monitoring, backup/restore, secure configuration and the documented deployment/recovery path; keep development and Testnet data/configuration separated. The owner/C/N supply public genesis, immutable identity, profile, bootstrap/seeds and node-side history/recovery evidence. Continue independent W/S preparation before those inputs arrive, then qualify the affected consumers on the actual profile. #60 fixes the existing same-checkout H4 join; integration coordinates the final H3/H4/H5 evidence and a non-author runbook rehearsal. #55 remains Artem's implementation responsibility; no competing writer or redundant Services PR. Defer faucet; fund test wallets by ordinary PQ transfers of matured test mining rewards. Actual public deployment and paid infrastructure remain separately authorized.

| Surface | Owner | Contributor's permitted work |
|---|---|---|
| Wallet storage, key inventory, backup, payment operation state and CLI | W | Preserve merged #37 invariants; close residual W3–W5/G4 cases in #58 and qualify current-source H4. Do not redefine key material, signer, witness or consensus bytes. |
| Indexer, SQL schema/checkpoint, API, Socket.IO and Explorer | S | Own the existing P3 service path, accepted-state projections, readiness, history coverage, recovery and UI state. |
| Node consensus, P2P handshake, Genesis, Chain ID construction, mining bridge, reward construction, DAA/maturity rules | N with C review | Consume the existing contract and producer artifacts; report a concrete defect to N/C. Do not independently change these files. |
| Shared PQ payment spec/corpus, signer, validation policy, monetary classes, resource constants | C | Consume the canonical source and corpus; report consumer mismatch to C. No service- or wallet-local protocol fork. |
| Root CI, common lockfiles, shared release manifest and cross-branch evidence | Integration or one explicitly delegated writer | Coordinate before editing; do not race another owner. |
| Public Testnet/Mainnet launch, public Genesis values, public seed operator choice, ASIC purchasing, release authorization | Project owner / N / C as already assigned | Prepare evidence and operator materials; do not deploy, spend funds or make irreversible owner decisions. |

### 4.1 Allowed code areas

Primary S areas:

- services/indexer/
- services/api/
- services/socket/
- services/explorer/
- services/e2e-tests/live-chain/
- existing service tests, migrations, Compose and release files where required

Primary W areas for Wallet recovery follow-up #58:

- wallet/core/src/storage/
- wallet/core/src/wallet/
- wallet/e2e/
- relevant CLI registration and wallet-owned workflow paths

Shared workflow and root files require explicit coordination. Consensus, P2P, bridge and reward production paths are not transferred by this Goal.

### 4.2 Architecture boundaries

Reuse the existing node → indexer → PostgreSQL → REST/Socket.IO → Explorer architecture.

Do not add:

- A second indexer or a parallel accepted-state store.
- A new event bus, durable streaming platform or background-job framework.
- A new payment gateway, invoice registry or wallet-key service.
- A generic migration orchestrator or second schema/version registry.
- A distributed snapshot/backup service.
- A trustless light client or an invented proof system.
- A new network discovery service, seed infrastructure or peer allowlist.
- A new mining pool, payout system, faucet, new PoW or pool/sharechain.
- A hash queue, SMT or other accumulator implementation.
- Stage A invoice/privacy behavior, RBF/fee-bump/on-chain abandon or mobile/Flutter support.

Use existing RPC, SQLAlchemy/PostgreSQL, Go API, Python Socket.IO, React Explorer, Docker/Compose, current node integration harnesses and existing GitHub workflows.

## 5. Execution order

Do not start by implementing G9 in isolation. Finish the existing money/review findings, establish the current H3/H4/H5 producer chain, and then build recovery and release evidence around the same supported Stage B profile.

| Order | Work package | Main owner | Expected result | Approx. LOC |
|---|---|---|---|---:|
| 0 | Preserve merged #37/#35 regressions; close current #58/#55 findings and bind H3/H4/H5 provenance | W + S, N produces H3 | Residual cases qualified and current producer receipts verified | 500–800 original Stage 0 envelope; re-estimate only residual gaps |
| 1 | G7 / P2-08 service-side recovery: accepted state, cursor, backfill, failover, pruning boundary, DB recovery | S, N supplies node behavior | Restart/reorg/IBD/source failure never creates a false complete or false monetary view | 1,100–1,650 |
| 2 | G8 / P3-05 integrated exact-head service qualification | S + integration; W/N supply current H4/H3 | Same checkpoint agrees across node, SQL, REST, Socket and browser | 500–800 |
| 3 | G9 / P3-06 reproducible bundle and configuration preflight | S + integration | Exact build inputs, artifacts, hashes and supported configuration | 600–950 |
| 4 | G9 / P3-07 clean-machine and operator recovery rehearsal | S + W/N inputs | Reproducible install, restore, restart and post-recovery payment | 700–1,050 |
| | **Total** | | **Estimate, not a quota** | **3,400–5,250** |

A slice can be reviewed and accepted independently when its contract and evidence are complete. Do not hold independent DB, API, UI, build or operator work for a later hardware or public-launch dependency.

---

## 6. Stage 0 — Historical Wallet #37 review and retained regressions

**Estimate for the combined Stage 0 closeout:** 200–300 production LOC plus 300–500 test/qualification LOC across #37 and #35. This is one shared estimate, not a separate allowance per PR.

These findings are preserved from pre-merge #37 review. Keep the regressions; fix only demonstrated residual issues in #58, not the closed PR. Historical run/head references in this section are not current status.

### W0.1 — Preserve the selected-chain NotAccepted correction

Relevant source: wallet/core/src/storage/payment_keys.rs and its reconciliation tests.

**Implementation status:** the correction is already present on the Wallet branch and its review thread was resolved on the c6d409c4 revision. Do not rewrite it without a regression.

1. Verify the current 29102b3d implementation still treats explicit NotAccepted as authoritative over stale positive UTXO observations.
2. Confirm that the operation returns to Submitted/unknown as appropriate, retains its original signed bytes and input reservations, and does not become accepted from stale own-output/descendant evidence.
3. Confirm the deterministic regression with positive stale UTXO evidence plus explicit NotAccepted is present and actually runs on the current exact head.
4. Preserve the same behavior through reorg, reacceptance and wallet reopen.

Acceptance: exact-current-head tests prove stale UTXO observations cannot override explicit selected-chain NotAccepted. No duplicate implementation change is required if the code and regression remain correct.

### W0.2 — Finish watch-RPC identity and bounded shutdown qualification

Relevant source: wallet/core/src/wallet/payments.rs and watch/reconnect tests.

**Implementation status:** the current code verifies server identity on the actual temporary watch RPC and explicitly disconnects on setup failure/exit. The review thread remains open because the negative peer and cancellation/cleanup regressions are missing, and disconnect is awaited without a demonstrated bound.

1. Keep identity verification on the actual second connection; do not substitute verification of the primary wallet RPC or matching URL strings.
2. Add a negative test where the wallet's primary RPC reaches the expected chain but the second watch connection reaches a different chain. No subscription or trusted snapshot may be accepted.
3. Add a deliberately stalled/cancelled connect test and prove the temporary client's background services stop.
4. Exercise cleanup after identity mismatch, subscription failure, normal disconnect and a broken transport.
5. Prove shutdown completes within a bounded deadline. A timeout around disconnect alone is not sufficient if it leaves background services running; use the client's actual stop/abort mechanism and verify termination.
6. Verify reconnect repeats identity/sync validation and never reuses trust from an earlier connection.
7. Keep the change local to the existing temporary watch client; do not add a new connection manager or lifecycle framework.

Acceptance: a wrong second peer cannot feed the wallet, and every failed/cancelled/finished watch path terminates its temporary client within a measured bound.

### W0.3 — Preserve the fixed backup publication invariant

Relevant source: wallet/core/src/storage/local/wallet.rs and Unix storage tests.

**Implementation status:** the unique same-directory exclusive temp creation, no-clobber publication and cleanup ownership correction are already present on the Wallet branch; the corresponding review threads were resolved. Do not reimplement them.

1. Inspect the exact 29102b3d implementation and confirm exclusive creation, restrictive permissions (0600), no-follow semantics where supported and same-directory publication remain intact.
2. Confirm cleanup is armed only after successful creation and never removes a pre-existing file/symlink after AlreadyExists.
3. Confirm existing backup destinations are not overwritten.
4. Retain deterministic tests for a planted symlink, collision at the selected temp path, pre-existing regular temp, existing destination and write/sync/publication failure.
5. Verify victim/destination bytes and symlink targets remain unchanged on the supported Unix target.

Acceptance: exact-current-head tests prove no-clobber/no-follow/owned-cleanup behavior. Do not repeat the already-landed production fix unless a regression is found.

### W0.4 — Verify the public acceptance bypass is gone

Relevant source: wallet/core/src/storage/payment_keys.rs and public API tests.

**Implementation status:** public mark_accepted has been removed on the current branch and its review thread was resolved. The earlier exact-head compile failure was reported on c6d409c4; the current source no longer contains mark_accepted references, but the current native test run must still prove this.

1. Search the full repository and public exports for any equivalent method that can transition a production operation to Accepted without evidence.
2. Verify every production Accepted transition passes through evidence-based reconciliation.
3. Keep test fixtures on explicit NodeEvidence/reconcile paths; do not reintroduce an unsafe test helper into the public API.
4. Run the exact current Wallet native suite and verify the old E0599 compile failure is gone.

Acceptance: no public acceptance bypass remains and all current Wallet tests compile and execute.

### W0.5 — Verify the H4 gate and producer recheck already added

Relevant source: .github/workflows/wallet-stage-b.yml and wallet/e2e/h4_from_artifact.sh.

**Implementation status:** the H4=NOT_RUN green-check path and the post-run Mining-head recheck were corrected on c6d409c4; the corresponding review threads were resolved.

1. Inspect the exact current workflow/script and verify the diagnostic stand-in cannot satisfy the required H4 gate.
2. Verify missing/expired/invalid H3 artifacts cannot produce a green required H4 result.
3. Verify artifact name, run, SHA, source commit, receipt schema, profile identity and checksum before consumption.
4. Verify the live Mining head is re-read after the full H4 scenario and before publishing H4=PASS.
5. Verify the H4 supplement is bound to the same source/receipt and exact transaction identity.
6. Preserve the current real H4 run 48181012880 only if its actual logs/artifact confirm the exact Wallet 29102b3d and Mining 8fb8d6e producer pair; otherwise report the precise NOT_RUN/failure reason and run the next valid exact pair.

Acceptance: no H4 PASS can be emitted for a missing/stale producer, diagnostic stand-in or changed Mining head.

### W0.6 — Complete the Wallet Stage B path filter

Relevant source: .github/workflows/wallet-stage-b.yml.

The current filter covers storage, wallet, encryption and CLI paths, but it omits wallet/core/src/error.rs, which is changed by this PR and is part of the wallet public error contract.

1. Add wallet/core/src/error.rs to both pull_request and push filters, or use wallet/core/src/** in both if the resulting trigger remains appropriately scoped.
2. Verify that storage, wallet, encryption, error and CLI registration changes all trigger the intended Wallet Stage B qualification.
3. Preserve the existing branch/event/concurrency behavior; do not duplicate common CI logic.
4. Keep the already-correct stale reconciliation comment and H4 behavior intact.

Acceptance: an isolated change to wallet/core/src/error.rs triggers Wallet Stage B on both PR and master push paths.

### W0.7 — Qualify v2 accepted-operation migration after a reorg

Relevant source: wallet/core/src/storage/payment_keys.rs and v2/v3 payload compatibility tests.

**Open P1 finding in the latest #37 review.** V2 payloads contain existing PaymentOperation records but no selected-chain anchor records. The current converter deliberately demotes cached Accepted operations to Submitted because their old Accepted state cannot be independently trusted without chain evidence. Keep that safe behavior unless a better source-bound migration is proven.

1. Add a real v2 payload fixture containing an Accepted operation with original signed transaction bytes and reserved inputs.
2. Migrate/open the v2 payload using the current v3 reader.
3. Simulate the case where the original accepted transaction's outputs were later spent and a conflicting reorg removes its accepting block while the original input remains spent.
4. Verify the migrated operation is not treated as currently Accepted merely because the v2 payload cached that state.
5. Preserve the original signed bytes, transaction identity and input reservations; do not invent an accepting block or anchor.
6. Reconcile against the current selected chain. If proof is unavailable, retain an explicit Submitted/unknown state and do not create a second payment automatically.
7. Verify a later exact selected-chain proof can move the operation to the correct state.
8. Keep v2 byte compatibility and existing payload migration behavior for all non-affected states.

Acceptance: a v2 Accepted record cannot remain falsely paid after a conflicting reorg; exact signed bytes/reservations survive and the state is justified only by current evidence.

### W0.8 — Test pre-send reconciliation after a conflicting reorg

Relevant source: wallet/core/src/wallet/payments.rs and real-node/payment intent tests.

**Open P1 finding in the latest #37 review.** The current 29102b3d implementation now calls pq_revalidate_accepted_for_intent before creating a new operation and releases the inventory snapshot before awaiting chain RPC. The missing part is the direct regression for the new pre-send path.

1. Keep the current pre-send revalidation for both pq_send and pq_send_all.
2. Add a real or deterministic controlled test where an operation was Accepted, then a conflicting reorg removes its accepting block while the original input remains spent.
3. Call pq_send directly with the same destination/amount without first invoking pq status or pq resume. It must reconcile the old operation and refuse a duplicate send unless the caller explicitly confirms a separate payment.
4. Add the equivalent direct pq_send_all test.
5. Add the positive control: a still-accepted operation with exact selected-chain proof is treated as resolved and does not block an unrelated valid intent.
6. Add an unreadable/unstable selected-chain response case; fail closed and do not create a new operation while the previous matching operation cannot be safely resolved.
7. Verify the inventory snapshot/lock is not held across asynchronous RPC reads.
8. Preserve the explicit separate-payment confirmation behavior; do not silently create a second payment.

Acceptance: the direct send path itself prevents duplicate payment after a conflicting reorg; the test must not rely on a prior manual status/reconcile command.

### W0.9 — Exact-current-head Wallet qualification

At the latest check, Wallet Stage B run 48181012880 was in progress on HEAD 29102b3d, Tests run 48181012786 was in progress, PQ Core run 48181012881 was pending, and Upstream Sync Package Trial run 48181013205 was queued.

1. Wait for the exact-head runs through their normal mechanisms; queued/in-progress is not PASS.
2. Inspect actual executed test counts and failure logs.
3. Verify the Wallet Stage B run consumes Mining H3 from current Mining HEAD 8fb8d6e, not a historical a73bdaa2 artifact.
4. Verify H4 and H4 supplement receipts and their artifact hashes.
5. If the producer moves while H4 runs, retain the result as historical and requalify the current pair.
6. Do not weaken the package matrix or substitute an unrelated green workflow.

Acceptance: exact-current Wallet native tests, H4 and supplement are PASS with verified current Mining provenance and all required review findings resolved.

---

## 7. Stage 0 — Historical Services #35 review and retained regressions

**Estimate accounting:** included in the combined Stage 0 estimate above; do not add a second 500–800 LOC allowance for #35.

Three original review threads on legacy identity binding, API-node identity and pruned/incomplete history have already been resolved with focused regression evidence. Do not reopen them without a new regression. The following pre-merge findings remain regression requirements; any demonstrated residual issue belongs in #55. Do not reopen #35.

### S0.1 — Selected-chain StealthOutput state

Relevant source: services/indexer/VirtualChainProcessor.py, BlocksProcessor.py, existing StealthOutput model and API queries.

**New finding from the 9 December five-pass review; already posted in PR #35.**

The block processor persists StealthOutput rows when a block is observed, while selected-chain acceptance currently updates TxOutput/Utxo/AddressTx but does not consistently update or remove StealthOutput rows. The API's unspent/statistics queries trust the stale is_spent field.

Implement the smallest correction using existing models and helpers:

1. Trace how stealth rows are created, linked to their source transaction/block and queried by list/stats endpoints.
2. When a transaction becomes accepted and spends a stealth output, update its spent state in the same selected-chain accepted-effect unit as the related UTXO changes.
3. When the spending transaction is removed from the selected chain, reverse the spend state only if the authoritative selected-chain state proves the output is unspent again.
4. When the transaction/block that created the stealth output is removed, prevent the orphaned row from appearing as a live selected-chain output.
5. On reacceptance, restore the correct selected-chain association and spent state without duplicate rows or duplicate statistics.
6. Ensure scan/list/statistics endpoints use the same selected-chain semantics. A stale row must not be counted as current/unspent merely because it exists in the raw observation table.
7. Keep raw block observations for history/diagnostics; do not erase raw evidence to hide reorgs.
8. Add real PostgreSQL regressions for:
   - Observed but unaccepted output.
   - Accepted output.
   - Accepted spend.
   - Removal of the spending transaction.
   - Removal of the output-creating block.
   - Reacceptance on a different block.
   - Duplicate event/replay.
   - API list and statistics equality with selected-chain state.

If a specific legacy stealth surface is explicitly unsupported in the selected B profile, it must be visibly unavailable and must not report false current/unspent state. Do not expand Stage B into a new stealth protocol or Stage A implementation.

Acceptance: selected-chain stealth state, UTXO state and API/statistics results agree through accepted spend, removal and reacceptance.

### S0.2 — Rate limiter must not trust spoofed forwarding headers

Relevant source: services/api/internal/platform/httpserver/server.go and middleware.go, plus existing API tests.

This finding was already recorded in the earlier #35 review/comment history; do not duplicate the review comment.

1. Trace middleware ordering. In particular, chi middleware.RealIP rewrites RemoteAddr from forwarding headers before the existing rate limiter calls getIP.
2. Remove unconditional trust of RealIP/forwarding headers in the default direct-peer configuration.
3. Use the actual socket peer address for per-peer limiting unless the deployment explicitly has a trusted proxy configuration.
4. If an existing deployment needs a proxy, trust only the explicitly configured proxy boundary; do not accept arbitrary caller-supplied X-Forwarded-For, X-Real-IP or Forwarded values.
5. Do not add a new reverse-proxy topology or a generic proxy trust service.
6. Avoid a mutable package-global trust switch if a bounded immutable server configuration can express the existing behavior.
7. Add tests where many requests use the same RemoteAddr but rotate spoofed forwarding headers. They must still share the same rate-limit identity.
8. Add tests for different actual RemoteAddr values, malformed headers, multiple XFF values, direct-peer mode and the explicitly supported trusted-proxy mode if one exists.
9. Verify RequestLogger and rate limiting use a consistent, clearly defined client/peer identity; do not log attacker-controlled header text as verified peer identity.

Acceptance: arbitrary client headers cannot rotate or spoof the per-peer limiter identity.

### S0.3 — H5 producer-head race

Relevant source: .github/workflows/services-live-chain.yml.

**New finding from the 9 December five-pass review; already posted in PR #35.**

The workflow captures Wallet and Mining heads before the long H5 execution, but does not recheck them after the live node/SQL/browser assertions and before writing H5_JOIN=PASS.

1. Keep the current pre-run Wallet/Mining SHA capture.
2. Verify the selected H4 artifact, its checksum, Wallet source SHA, H3 receipt, Mining source SHA and corresponding successful producer run.
3. Execute the real H5 checkpoint/restart/browser tests.
4. Immediately before emitting H5_JOIN=PASS or uploading the PASS receipt, re-read both live PR heads.
5. Compare both to the exact producer SHAs recorded in the consumed receipts.
6. If either moved, retain the run/logs as historical evidence, but do not label the current producer pair qualified.
7. Keep the current bounded producer wait/checksum behavior. Do not introduce polling loops or repeated workflow dispatches.
8. Preserve a clear distinction between an independent Services rehearsal passing and the H5 producer join being NOT_RUN.

Acceptance: H5 cannot outlive the exact producer pair it claims to qualify.

### S0.4 — Same-checkout combined H5 mode and fail-closed semantics

This requirement is already recorded in #35 review/history and the existing integration notes.

1. Keep the existing sibling-PR qualification mode for the independent Services contribution. It may prove Services behavior against exact current sibling H3/H4 receipts.
2. Add/finish the existing combined-master qualification path so all components and H3/H4 provenance are tied to the same exact checkout/source SHA.
3. The combined mode must not silently select unrelated PR heads when the workflow is running on master.
4. Validate the receipt's wallet/mining commits and artifacts against the intended combined source. If the existing producer workflow cannot produce a same-checkout receipt, mark the combined join NOT_RUN/failed; do not infer it from a green sibling run.
5. Distinguish independent Services test success from H5 join success in the workflow summary.
6. In a mode where H5 is a required gate, NOT_RUN cannot leave the required H5 check green. Keep the independent component test result separately visible.
7. Re-read producer refs after any bounded wait, after artifact download and after the long H5 run.
8. Preserve exact artifact hashes and all test logs.
9. Do not create a second live-chain workflow, new artifact service or new CI orchestration system.

Acceptance: sibling PR H5 and combined-master H5 have explicit, reproducible provenance; missing or stale H3/H4 cannot be reported as current combined PASS.

### S0.5 — Reconcile the parent and requalify

1. Refresh #35 from the current master after the required parent updates, without importing Mining or Wallet code.
2. Compare the resulting diff against the last reviewed Services-owned paths.
3. Ensure the three resolved original findings remain fixed.
4. Ensure the three original inline findings remain resolved (legacy DB identity, API-node identity and pruned-history fail-closed behavior); fix both new inline findings above; and close the earlier proxy/IP and same-checkout/fail-closed H5 concerns. Do not count an unresolved review state as approved.
5. Re-run affected Python/PostgreSQL, Go API, Explorer, workflow and live-chain checks on the exact new head.
6. Request/obtain the required independent review through normal repository process. Do not assign reviewers automatically or treat a COMMENTED review as APPROVED.

---

## 8. Stage 1 — G7 / P2-08 service-side Network Recovery

**Estimate:** 1,100–1,650 LOC. **Complexity:** 8/10. **Reliability target:** 9/10.  
**Boundary:** S implements service/indexer/API recovery and cross-component assertions. N owns node consensus, P2P, mining, Genesis and reward behavior. Reuse N's existing multi-node harness and producer receipts.

### G7.0 — Build one independent expected-state oracle

Before adding more scenarios, define the expected data for one controlled fixture.

1. Reuse the existing shared Stage B money fixture and actual H3/H4 transaction/outpoint identifiers.
2. Record profile/configuration digest, node source SHA, chain identity, observation checkpoint, DAA context and fixture provenance.
3. Keep distinct sets for:
   - Raw observed blocks/transactions.
   - Selected-chain accepted transactions.
   - Created outputs.
   - Currently unspent outputs.
   - Accepted spends.
   - Removed/reaccepted transactions.
   - Wallet-spendable funds, when supplied by the actual wallet.
   - Historical range and derived-view coverage.
4. Use integer sompi and exact unsigned counters throughout. No floating-point or JavaScript Number conversion for arbitrary u64 amounts.
5. The oracle must be independent of the PostgreSQL/API rows under test. Derive expected values from the controlled transaction plan and authoritative node RPC observations.
6. Record the exact checkpoint/point-of-view at which each comparison is valid. If the DAG advances during comparison, detect it and reconcile; do not compare unrelated snapshots.
7. Keep the fixture deterministic and disposable. Do not insert fake spendable rows directly into the database.

Acceptance: every later recovery test can name its expected transactions, outpoints, values, selected-chain state, checkpoint and coverage boundary without reading expected values back from the implementation under test.

### G7.1 — Durable accepted effects and cursor atomicity

Primary source seams:

- services/indexer/VirtualChainProcessor.py
- services/indexer/helper/KeyValueStore.py
- services/indexer/main.py
- services/indexer/BlocksProcessor.py
- services/indexer/TxAddrMappingUpdater.py
- existing SQLAlchemy models/session code

1. Trace the full order of raw ingestion, transaction/output persistence, input/spend updates, address mapping, selected-chain additions/removals and cursor persistence.
2. Identify every SQL transaction boundary and every independent session/commit. The durable cursor must not advance beyond the fully applied accepted prefix.
3. Fix the smallest existing seam so accepted monetary effects and their cursor are committed atomically where practical. If the current representation requires multiple commits, document every crash window and prove replay equivalence before advertising the prefix.
4. Do not permanently mark an output spent merely because an observed transaction references it. The accepted selected-chain spend is authoritative.
5. Apply removals and additions in deterministic order. A removed transaction must reverse only the effects that it previously applied.
6. Preserve raw block/transaction observations even when selected-chain acceptance changes.
7. Keep unresolved previous-output/address references retryable. Do not advance a mapping cursor permanently past a missing prerequisite.
8. Ensure only one ordered acceptance updater advances a given prefix. Do not add a distributed lock service.
9. Duplicate notifications and duplicate block appearances must not create duplicate monetary effects.
10. Out-of-order responses must be rejected, buffered or replayed through the existing ordered path; they must not advance the durable cursor past missing predecessors.
11. Add real PostgreSQL tests around before/after each commit boundary and compare the recovered DB with a clean replay.

Required regressions:

- Crash before raw rows commit.
- Crash after raw rows but before accepted effects.
- Crash after accepted effects but before cursor.
- Crash after cursor commit attempt.
- Duplicate delta.
- Empty delta.
- Removed then reaccepted transaction.
- Accepted spend then conflicting reorg.
- Missing previous output.
- Missing address mapping prerequisite.
- Two queued batches completing out of order.
- Final batch below the normal batch threshold.

Acceptance: cursor and accepted effects describe the same durable prefix; crash/replay equals clean replay; no duplicate or lost monetary effect.

### G7.2 — Clean history backfill and live cutover

1. Define the exact first-start modes already supported by the node/service contract: full history from genesis or a declared partial range/source.
2. On a fresh database, capture the source identity and target checkpoint before beginning the initial backfill.
3. Verify the source can actually serve the required history range. A synchronized node or a non-empty RPC response is not enough.
4. Persist history start, source identity, whether history is from genesis, last fully applied acceptance cursor and required derived-view progress.
5. Backfill raw block/transaction/output/input data through existing ingestion.
6. Apply selected-chain accepted state and address mappings only when all prerequisites are available.
7. Bridge backfill to live polling with an idempotent overlap/replay from the durable checkpoint. Do not create a new stream or event bus.
8. Include acceptance changes/reorgs that occur while backfill is running.
9. Publish readiness only after raw ingestion, accepted effects and required derived views cover the declared target.
10. Flush the final low-traffic batch within a bounded idle interval and during supported graceful shutdown. A final payment must not need unrelated future blocks to become visible.
11. Add tests for a one-payment quiet network, live acceptance change during backfill, last partial batch, restart during cutover and duplicate overlap.

Acceptance: no gap between backfill and live processing; the declared cursor is a complete durable prefix; a low-traffic tail becomes visible within the recorded bound.

### G7.3 — Node source identity, failover and history capability

1. Reuse the existing RPC client and immutable identity contract from C/N.
2. Verify every endpoint on initial connect, reconnect and failover using the endpoint's actual connection.
3. Compare the endpoint to the configured expected chain identity/genesis and the existing index's stored identity.
4. Verify the endpoint can serve the cursor/history range required for the requested capability.
5. Distinguish same-chain but lagging, wrong-chain, pruned/unavailable-history and unavailable endpoints.
6. Do not infer identity from network display name, port, protocol version, isSynced or DAA similarity alone.
7. A lagging replacement must not reset a verified cursor to its own tip.
8. On wrong-chain or unknown identity, fail closed before accepting data into the index.
9. On unavailable historical data, preserve the verified DB and mark the affected history capability incomplete/unavailable.
10. If an endpoint is replaced while a readiness cache is active, invalidate the cache and reverify identity before advertising ready.

Add tests for:

- Correct chain, complete range.
- Correct chain, insufficient range.
- Correct chain, behind cursor.
- Wrong genesis/network.
- Unknown/partial identity.
- Endpoint identity changes after reconnect.
- Primary endpoint fails and secondary is valid.
- Both endpoints unavailable.
- Secondary endpoint returns a different chain.
- Source becomes unavailable while a batch is in progress.

Acceptance: no source change can silently mix chains or reset history progress; readiness truthfully reflects the source actually used.

### G7.4 — Pruning, archive and explicit history boundaries

Apply the [owner-approved project-operated history policy](../QASPA_MVP.md#project-operated-history-retention--owner-direction-13-december-2026), using existing native archival/backup and service ingestion paths. Project-operated launch/reference/archive nodes must run with `--archival` from genesis, with at least two complete copies in independent host/storage failure domains and verified restorable backups. Ordinary user nodes may prune. This refines existing G7–G9 and D10/D13; it does not create a new archive platform or consensus retention rule. The requirement is accepted; actual launch deployment/independence and restoration remain to be evidenced.

1. Inspect the actual node's existing pruning/history interfaces and the available archive/indexer sources.
2. Declare separately:
   - Current UTXO/funds capability.
   - Accepted transaction history coverage.
   - Address/derived-view coverage.
   - Full genesis-to-checkpoint history capability.
3. Test a genesis-backed source and the existing non-genesis/pruned fixture.
4. Verify the native archive's identity, block/body integrity, accepted ordering/effects, served range and continuity before using it for backfill. Native chain history is authoritative under the selected consensus rules; Explorer/PostgreSQL is a supplementary derived index. Neither a URL, an archival flag nor matching tips establish trusted, genesis-complete contents.
5. Test archive outage, missing old cursor, stale archive, wrong-chain archive and partial range. A late/pruned IBD node cannot claim missing historical bodies merely because archival mode is enabled.
6. Preserve the old database for diagnosis and recovery.
7. Never reset the cursor to tip, invent zero balances for missing history or label a partial index as genesis-complete.
8. If the required history cannot be obtained through an existing supported source, return an explicit incomplete/unavailable result and document the operator action. Do not implement a new archive server or snapshot protocol to force a PASS.
9. Do not claim that current UTXO verification reconstructs every historical receipt.
10. Record the independently stored full copies, backup owner/cadence, actual range and common protected checkpoint; retain a complete source while restoring a consistent native backup to separate storage. Verify genesis-to-checkpoint continuity and accepted effects, resume forward ingestion and rebuild the required service views. A single-host rehearsal or SQL-only backup does not establish the launch archive guarantee.

Acceptance: each advertised capability has an explicit source/range and test; unsupported pruned-history behavior fails visibly and preserves verified data. Public launch qualification additionally includes the project-operated full native archives, independent copies and restoration receipt for the exact candidate/profile. Missing complete history remains an open launch obligation; it is not waived by a correctly displayed partial index.

### G7.5 — Three-node, restart, partition and reorg service qualification

Use the existing Rust node integration harness and current Mining/N scenarios for node lifecycle and accepted-chain behavior. The S contribution adds service/indexer assertions; it must not duplicate consensus logic.

1. Start at least three independent nodes with separate data directories and the same selected controlled profile.
2. Record each node's exact binary/source, identity, genesis, RPC endpoint and initial checkpoint.
3. Broadcast the real controlled PQ transactions through one node and verify accepted inclusion/UTXO state through independent peers.
4. Delay one peer, then reconnect it.
5. Stop/restart one node with persisted data.
6. Create a controlled temporary partition using the existing harness.
7. Allow the selected chain to reorganize under the existing node rules.
8. Reconnect all nodes and wait for convergence against authoritative accepted-state queries.
9. Run the Services indexer through the same changes and verify the exact expected accepted transaction/outpoint state at each checkpoint.
10. Compare the service state after a normal restart and after abrupt process termination.
11. Verify the wallet-reported spendable state only through the real Wallet path; S must not create a second wallet-balance authority.
12. Retain diagnostics and last checkpoints on failure; do not reset the fixture and report success.

Acceptance: node and service observations converge for the same accepted transactions and UTXOs after restart/partition/reorg, within a bounded deadline declared before the run.

### G7.6 — PostgreSQL backup, restore and resume

Use standard PostgreSQL tools and the existing schema/migration path.

1. Capture a consistent backup of the disposable service DB with its schema version, chain identity, history start, cursor, coverage and source configuration recorded.
2. Restore to a separate isolated database; never overwrite the source backup or source DB during the test.
3. Verify schema version and expected identity before starting the indexer/API.
4. Start the indexer against the restored DB and the same chain/source.
5. Verify it resumes from the durable cursor, reconciles any intervening acceptance changes and does not duplicate effects.
6. Compare restored DB rows, accepted balances, address mappings and cursor with the independent expected ledger and authoritative node.
7. Repeat with a backup taken during an incomplete-history state; it must restore the incomplete status, not upgrade it to complete.
8. Repeat with a wrong-chain RPC endpoint; readiness must remain unavailable and the restored DB must remain intact.
9. Record the exact restore command, version compatibility, measured duration and required operator input.
10. Do not build a general backup orchestrator, distributed backup service or schema migration framework.

Acceptance: a real restored database resumes safely and produces the same declared view; wrong-source and incomplete-history cases remain visibly non-ready.

---

## 9. Stage 2 — G8 / P3-05 integrated exact-head qualification

**Estimate:** 500–800 LOC, primarily workflow hardening, test assertions and diagnostics.

Use the existing **services/e2e-tests/live-chain/run.sh** and **.github/workflows/services-live-chain.yml**. Do not create another end-to-end framework.

### G8.1 — Explicit qualification modes

Keep two distinct modes:

**Sibling PR mode**

- Services is tested against current sibling Mining and Wallet PRs.
- Capture exact producer heads and successful producer runs.
- Verify artifact names, expiry, checksums, receipt fields and source commits.
- Recheck both producer heads before and after every long wait and before final H5 PASS.
- A successful independent Services rehearsal may be reported separately from an H5 join that is NOT_RUN.

**Combined master mode**

- The candidate is one exact checkout/source SHA.
- Node, Wallet, Services and their qualification inputs must be proven to correspond to that intended checkout.
- Do not silently select PR #34/#37 heads when the workflow runs on master.
- Require genuine H3/H4 evidence with matching source/configuration provenance.
- Missing, stale, expired, malformed or mismatched artifacts cannot produce H5 PASS.
- If the current workflow cannot establish same-checkout provenance, report NOT_RUN/failed for the combined gate; do not infer it from sibling PR results.

Do not add a second workflow or a new CI orchestration platform. Extend the existing workflow and scripts in the smallest reviewable way.

### G8.2 — Producer artifact validation

Before running H5:

1. Read the current Wallet and Mining heads.
2. Select only a successful Wallet Stage B/H4 run bound to the intended Wallet SHA.
3. Select only a successful Mining Baseline/H3 run bound to the intended Mining SHA.
4. Download the exact named artifacts.
5. Verify artifact checksums and internal manifest entries.
6. Verify H4's embedded H3 receipt digest and Mining source/run identity.
7. Verify chain identity, genesis, profile/configuration digest and expected reward outpoint.
8. Reject duplicate, expired, missing or ambiguous artifacts.
9. Record the producer pair in the H5 evidence output.

After the long H5 run, repeat the live producer-head reads. If either producer moved, preserve logs as historical evidence but do not publish current-pair PASS.

### G8.3 — One exact money checkpoint

Use the actual H3/H4 shared ledger and exact transaction/outpoint IDs.

At one stable or explicitly revalidated observation checkpoint compare:

| Surface | Required assertions |
|---|---|
| Node RPC | Accepted transaction IDs, selected-chain UTXOs, exact values and maturity/context |
| PostgreSQL | Canonical transaction/outpoint rows, accepted effects, spend state and exact integer values |
| Indexer | Durable cursor, identity, history coverage, raw/accepted/derived progress |
| REST API | Same transaction IDs, outpoints, values, address/script and accepted/spent state |
| Socket.IO | Event identity/version/checkpoint; duplicate and missed events trigger authoritative refetch |
| Explorer | Correct exact amount, transaction history, pending/accepted/removed/reaccepted and stale/incomplete labels |
| Wallet receipt | Real H4 source transaction and restore/spend provenance; S does not rederive wallet ownership |

Assert both presence and absence. A removed transaction must disappear from the current accepted view while remaining available as a raw observation where appropriate. A reaccepted transaction must not be counted twice.

### G8.4 — Socket and browser recovery

Exercise:

- Duplicate event.
- Out-of-order event.
- Missed reorg event.
- Socket disconnect/reconnect.
- API remains available while socket is down.
- Reconnect triggers authoritative refresh.
- A stale cached balance remains labelled stale.
- A verified zero balance is distinct from unavailable/unknown.
- Wrong-chain, unsupported and incomplete-history states are visible.
- Large exact amounts survive SQL → Go JSON → JavaScript → rendering without precision loss.

Socket events are hints to refresh authoritative state, not an independent balance ledger.

### G8.5 — No skipped/empty success

1. Verify the live node, miner, PostgreSQL, migrations, indexer, API, socket and browser are actually started.
2. Verify the required fixture and source history exist before running assertions.
3. Use bounded condition-based readiness, not a fixed sleep followed by a success message.
4. Verify each intended test executed and report actual passed/failed/skipped counts.
5. A missing binary, unavailable RPC, missing H4 or missing browser assertion cannot be warning-only when that case is required.
6. Preserve failure status even if cleanup succeeds.
7. Retain sanitized logs, exact source SHA, producer run IDs, artifact hashes, checkpoint and fixture values.

Acceptance: exact current H5 is reproducible and its receipt proves the producer pair and all required node/SQL/API/socket/browser assertions.

---

## 10. Stage 3 — G9 / P3-06 reproducible release bundle

**Estimate:** 600–950 LOC, including scripts, manifest/configuration validation and tests.  
**Initial supported target:** native Linux x86_64, controlled Stage B development/demo profile only.

This is release preparation, not public Testnet/Mainnet authorization.

### G9.1 — Reuse one manifest and artifact format

Inspect the current release/evidence manifests and reuse the existing format where possible. Do not create a second registry or version authority.

The bundle must identify:

- Repository and exact source commit/tree.
- Build toolchain versions.
- Cargo.lock, Go module sums, npm lockfile and Python dependency inputs.
- Build target, features and profile.
- Node, CLI wallet, miner/bridge and service component identities.
- SHA-256 of every produced binary/package.
- PQ protocol and shared corpus revision/digest.
- Chain identity, Genesis and configuration/profile digest.
- PostgreSQL schema version and supported reader/writer compatibility.
- Supported runtime/platform assumptions.
- Required environment/configuration inputs, with secrets excluded.
- Known limitations and unqualified capabilities.

Separate consensus/relay compatibility from local wallet/DB schema compatibility. A binary speaking the same network protocol does not prove it can safely open a newer local database.

### G9.2 — Reproducible build and verification

1. Start from a clean checkout of the exact source SHA.
2. Verify lockfiles and toolchain versions before building.
3. Build the selected Linux x86_64 artifacts with the repository's existing locked build commands/workflows.
4. Record build inputs, target/features and resulting artifact hashes.
5. Generate the manifest from actual build outputs, not manually copied version strings.
6. Run a verifier that checks every listed artifact exists and matches its SHA-256.
7. Verify that manifest source SHA, profile digest, protocol/corpus revision and artifact list are internally consistent.
8. Repeat the build/verification on a second clean environment or documented independent runner where feasible.
9. Explain any nondeterministic packaging metadata; do not claim byte-for-byte reproducibility if it was not demonstrated.
10. Retain the exact qualified artifacts and the commands needed to reproduce/verify them.

Negative tests:

- Modified binary.
- Missing artifact.
- Extra unlisted artifact where the manifest claims a closed set.
- Incorrect SHA-256.
- Different source commit.
- Different profile/configuration digest.
- Wrong Genesis/Chain ID.
- Incompatible PostgreSQL schema.
- Modified dependency lockfile.
- Unsupported platform/feature combination.

Acceptance: a clean verifier rejects each altered/mismatched artifact and accepts the exact qualified bundle.

### G9.3 — Configuration preflight

Use the existing configuration surfaces and add only the smallest preflight checks needed.

Before starting services, validate:

1. Intended network/profile is explicitly selected.
2. All components agree on the same immutable identity and Genesis.
3. Node RPC endpoint is reachable and identity-verified.
4. PostgreSQL is reachable and has the expected schema version.
5. The index's stored identity/cursor/coverage is compatible with the selected source.
6. Required directories are distinct for the chosen profile and are not accidentally reused across networks.
7. Public-facing RPC/P2P/Stratum exposure matches the documented topology.
8. Secrets are read from the supported secret/configuration mechanism and are never printed.
9. Development-only overrides cannot silently become public-profile settings.
10. The configured history source can satisfy the declared service view.

An invalid configuration must fail before mutating an existing wallet/database or advertising readiness.

### G9.4 — Bundle contents and installation order

Bundle or reference:

- Node/CLI-wallet/miner bridge artifacts required by the selected profile.
- API/indexer/socket/Explorer artifacts or exact reproducible build references.
- Immutable network/profile manifest.
- Dependency/runtime requirements.
- Database schema compatibility information.
- Configuration example without secrets.
- Checksums and verification instructions.
- Installation, startup, shutdown, backup and recovery runbook.
- Known limitations and unsupported modes.

Document the working order:

1. Verify bundle and configuration.
2. Start the identity-checked node/source.
3. Establish sync and declared history availability.
4. Start/resume PostgreSQL and indexer.
5. Verify readiness and accepted/derived-view progress.
6. Start API and Socket.IO.
7. Open Explorer.
8. Connect Wallet to its own configured, identity-checked discovery source.

A direct-node Wallet must not depend on Explorer or the indexer being online. Do not introduce unnecessary service dependencies.

Acceptance: a clean environment can verify and install the selected profile using only the documented bundle and inputs.

---

## 11. Stage 4 — G9 / P3-07 clean-machine and operator recovery rehearsal

**Estimate:** 700–1,050 LOC including scripts, test assertions, runbook and recorded evidence.

Use a disposable clean Linux x86_64 VM/container or existing CI environment. No paid hosting, public deployment or production funds are authorized by this Goal.

### G9.5 — Clean installation rehearsal

1. Begin with a clean environment that does not contain the developer's hidden SDK checkout, prior database, wallet files or cached local configuration.
2. Obtain the exact bundle and verify every checksum.
3. Install the node, wallet CLI, miner/bridge and services using only the documented procedure.
4. Apply the selected controlled profile and validate identity before starting stateful writes.
5. Start the node and synchronize to the declared checkpoint.
6. Start PostgreSQL and apply the supported migration path.
7. Start/resume the indexer and verify declared coverage.
8. Start API/socket and verify readiness.
9. Open Explorer and verify the actual current checkpoint.
10. Connect the Wallet directly to its supported source and verify the expected chain.
11. Record every manual action or missing dependency. A step not present in the runbook is a documentation defect, not an operator assumption.

Acceptance: a second operator can repeat the installation from the documented artifacts without access to the original development environment.

### G9.6 — Full controlled Stage B demonstration

Use the actual H3/H4 fixture or a newly qualified equivalent on the selected controlled profile.

1. Start the network with the exact profile and identity.
2. Mine a real PQ reward using the supported software-mining path.
3. Verify the accepted reward outpoint and authoritative maturity context.
4. Refuse a premature spend.
5. Spend the mature reward through the ordinary PQ Wallet path.
6. Receive the payment in a second Wallet.
7. Spend the received output and verify change.
8. Confirm the exact transaction/outpoint/value in Node, SQL, REST, Socket and Explorer.
9. Save a supported Wallet backup.
10. Restore into a clean Wallet profile.
11. Discover funds using the supported source/history boundary.
12. Spend a recovered output through the ordinary Wallet path.
13. Verify no duplicate payment/reward or missing accepted effect.

A mock, preallocated DB row, classical faucet or synthetic reward does not qualify this demonstration.

### G9.7 — Service and node recovery rehearsal

Perform each scenario against disposable data and preserve the source backup:

- Normal node restart.
- Abrupt node process termination.
- Node replacement with a same-chain source.
- Wrong-chain replacement refusal.
- Indexer graceful restart.
- Indexer SIGKILL/restart.
- PostgreSQL backup/restore to a separate DB.
- Resume from the restored cursor.
- RPC outage and recovery.
- Lagging source failover.
- Incomplete/pruned history source.
- Socket outage/reconnect.
- Browser reload after missed events.
- Reorg after the last recorded checkpoint.
- Reacceptance after reconnect.
- Post-recovery real PQ payment/spend.

After every recovery, compare the resulting state to the independent expected ledger and authoritative node. A successful process restart without a state comparison is not recovery evidence.

### G9.8 — Resource and operational measurements

Measure the selected profile instead of inventing targets.

Record:

- Hardware/VM CPU and memory allocation.
- Peak and steady-state RAM.
- Node and PostgreSQL disk use.
- Index growth per declared history range.
- Backfill throughput and duration.
- Indexer catch-up lag.
- API/Explorer readiness and observed freshness.
- Recovery duration for each supported scenario.
- Network bandwidth during initial sync and steady state.
- Backup size and restore duration.

Record commands, sample duration, source/configuration SHA and limitations. Do not turn a short local LAN measurement into a public network latency, TPS or security guarantee.

### G9.9 — Operator runbook

Write or update the existing runbook with executable steps for:

1. Verify bundle checksums and profile identity.
2. Install supported artifacts.
3. Configure node, RPC, PostgreSQL and services.
4. Start/stop components in the correct order.
5. Check identity, readiness, cursor and coverage.
6. Back up PostgreSQL and configuration.
7. Restore to an isolated database.
8. Resume/rebuild the index only through the documented supported path.
9. Replace an unavailable node/RPC source.
10. Handle wrong-chain and incomplete-history errors.
11. Diagnose stale API/socket/browser views.
12. Preserve logs and database state during an incident.
13. Restore Wallet from its independently managed backup.
14. Verify a real post-recovery transaction before declaring service restored.
15. Record unsupported recovery cases and escalation owner.

Do not collect user Wallet backups or private keys as part of service recovery. Service backup and Wallet key backup remain separate responsibilities.

Acceptance: the runbook has been executed end-to-end by someone who did not author the implementation, and the final post-recovery payment is verified.

---

## 12. Required test matrix

A test counts only when the intended assertion actually executes and its result is retained. Filtered commands with zero tests, skipped prerequisites or warning-only assertions are not PASS.

| Area | Required cases | Independent expected result |
|---|---|---|
| Wallet reconciliation | Positive stale UTXO + explicit NotAccepted; conflicting spend; removed/reaccepted transaction | Original operation state, signed bytes and reservations |
| Wallet watch transport | Primary correct/watch wrong; reconnect to changed identity; timeout/shutdown | No trusted data from wrong/unverified connection |
| Wallet backup | Symlink, exclusive-create collision, existing destination, write/sync failure | Original target and destination bytes unchanged |
| Wallet H4 | Missing/stale H3, producer changes during run, invalid artifact, real funded restore/spend | H4 only for exact current producer and genuine money path |
| Services stealth state | Observed, accepted, spent, removed, reaccepted, duplicate replay | Selected-chain rows and API/statistics |
| API rate limiter | Spoofed XFF/X-Real-IP/Forwarded, direct peer, configured trusted proxy | Stable peer identity and correct limit behavior |
| Indexer atomicity | Crash at every SQL/cursor boundary, replay, duplicate and out-of-order batch | Clean-replay-equivalent DB and cursor |
| Backfill | Genesis history, partial range, live cutover, reorg during backfill | Declared complete/incomplete coverage and exact ledger |
| Low-traffic tail | One final payment below batch threshold | Visibility within declared bounded interval |
| RPC source | Wrong chain, lagging, missing cursor, source failover, reconnect | No mixed chain or silent cursor reset |
| Pruning/archive | Complete source, incomplete source, archive outage, wrong source | Explicit history capability and safe refusal |
| Multi-node | 3+ nodes, delayed peer, partition, restart, reorg/reconnect | Accepted transaction/outpoint convergence |
| PostgreSQL restore | Backup, separate restore, schema/identity validation, resume | Same declared state and no duplicate effects |
| REST/API | Exact amounts, accepted/spent state, readiness, wrong-chain response | Same canonical ledger as node/SQL |
| Socket.IO | Duplicate, reordered, missed event, reconnect | Authoritative refetch and no local double-count |
| Explorer | Verified zero, stale, incomplete, wrong-chain, unsupported, reorg states | Truthful UI state and exact amounts |
| H5 | Sibling mode, same-checkout mode, missing/stale H3/H4, producer moves before/after test | Exact provenance or NOT_RUN/failed; never false PASS |
| Release manifest | Missing/modified/extra artifact, wrong digest/profile/schema/lockfile | Verifier rejects invalid bundle |
| Clean install | No hidden local dependencies, invalid config, wrong identity | Documented install or safe refusal |
| Operator recovery | DB restore, node replacement, indexer resume, post-recovery spend | Reproducible restored service and real PQ payment |

### 12.1 Existing command entry points

Validate each command against the exact branch and current package scripts before execution. Known starting points from the existing Services Goal/workflow:

- API: in services/api, run the existing **make test-unit** and **make build**.
- Explorer: in services/explorer, run **npm ci**, **npm test**, **npm run typecheck** and **npm run build**.
- Live Services: run the existing **services/e2e-tests/live-chain/run.sh** through its supported prepared environment.
- Python/indexer: use the existing pytest suite with a disposable real PostgreSQL database and the current test environment variables. Verify that the selected accepted-state/identity tests actually ran.
- Wallet: use the existing Wallet Stage B workflow and its exact H4 artifact path; do not substitute a diagnostic run.
- Mining/node: consume the actual exact-head Mining workflow/harness result; N owns changes to its producer tests and binaries.

Do not invent test target names or report an unexecuted command as evidence. Add new test files alongside the existing package tests and use current package conventions.

---

## 13. Review procedure

For the high-risk money, storage, history and qualification changes, use five focused review passes. These are review questions, not five mandatory full-suite reruns.

1. **Contract and ownership:** confirm the producer of every identity, accepted-state, amount, cursor, history and artifact field. Check that no second authority or unsupported claim was introduced.
2. **State and atomic ordering:** inspect operation ordering, transaction boundaries, cursor advancement, cleanup ownership, retries and idempotency.
3. **Composed failures:** combine timeout, crash, reorg, missing source, restore and producer-head movement. Verify the safe resulting state.
4. **Independent consumer:** test the next real consumer — Wallet, Node, SQL, API, Socket or browser — against the same exact data and contract.
5. **Integrated evidence and scope:** inspect the full diff, workflow triggers, artifact provenance, failure logs, release claim and affected exact-head checks.

Use independent reviewers whose active writing paths do not overlap. Fix all reproducible critical/high findings. Do not fabricate APPROVED, treat COMMENTED as approval, auto-assign reviewers or bypass branch protection. A source review does not replace a required independent cryptographic review.

After each material fix, run the smallest focused regression and the affected integration check. Do not rerun unrelated expensive suites solely because a documentation or UI-only file changed.

## 14. Branch, PR and merge rules

1. Keep merged #34/#35/#37 intact; active work is #58 (Wallet) and #55 (Services), separately based on master. Do not re-merge old feature branches or stack follow-ups on each other.
2. Push incremental bounded commits, preserve shared workflow triggers and producer provenance, never overwrite a concurrently changed head.
3. Keep Draft until owned implementation and qualification are complete; no duplicate PR per checklist item, no automatic reviewer assignment.
4. Verify exact-head required checks, review, and the real combined-candidate H3/H4/H5 and G7–G9 outcomes. Queued/in-progress/skipped is not PASS. Independent work continues while checks run.
5. Integration retains root/shared workflow arbitration, final evidence and public-release decisions; N/C retain node/consensus/identity and physical-mining gates.

## 15. LOC, complexity and reliability estimates

The following are handwritten changed LOC estimates, including tests/configuration, excluding generated code, vendored code, copied upstream code, dependency sources and formatting-only changes. Shared fixtures/manifests are counted once.

| Work group | Production/scripts/docs | Tests/qualification | Total LOC | Complexity /10 | Reliability target /10 | Confidence /10 |
|---|---:|---:|---:|---:|---:|---:|
| Stage 0 — Wallet #37 and Services #35 review closure | 200–300 | 300–500 | 500–800 | 7 | 9 | 6 |
| G7 — accepted-state, cursor, backfill, failover, pruning and DB recovery | 350–550 | 750–1,100 | 1,100–1,650 | 8 | 9 | 5 |
| G8 — exact-head H5 and cross-component recovery qualification | 150–250 | 350–550 | 500–800 | 8 | 9 | 5 |
| G9 — reproducible bundle and config preflight | 350–550 | 250–400 | 600–950 | 6 | 9 | 6 |
| G9 — clean install, operator rehearsal and recovery runbook | 300–450 | 400–600 | 700–1,050 | 7 | 9 | 5 |
| **Total** | **1,350–2,100** | **2,050–3,150** | **3,400–5,250** | **8 overall** | **9 target** | **5 overall** |

Re-estimate after the first real PostgreSQL crash/replay slice and the first clean-machine build. If existing code already satisfies a row, provide exact source/test evidence instead of rewriting it. If a genuine additional subsystem appears necessary, identify the affected existing package, alternatives, LOC and owner before expanding scope.

Do not add code to reach the estimate. Correctness and reproducible evidence determine completion.

## 16. Explicit exclusions and gates that remain outside this Goal

This Goal does not qualify or authorize:

- Independent public Qaspa Genesis/Chain ID/bootstrap implementation (P0-03/G1), which remains C/N-owned.
- Public supply/emission/DAA/economic decisions (D07).
- A final Mainnet solo-only or pool policy, pool accounting or pool payout implementation.
- Physical ASIC qualification (P2-06/G5) or purchase/hosting.
- Full public network operator/ASN/seed diversity or public propagation guarantees.
- Full selected-profile pruning/archive recovery if no supported archive source exists. In that case the supported incomplete-history boundary must be explicit.
- Final protocol freeze, independent cryptographic review or a claim that the entire L1 is quantum-secure.
- D19/MuHash replacement or a new accumulator.
- Actual public Testnet/Mainnet deployment, irreversible Genesis publication, public announcements or real-funds operation. Preparation of Testnet-only consumer configuration, artifacts and runbooks is assigned above; execution against an approved public target is a separate owner decision.
- Stage A invoice/private-receive work (P3-09/P4).
- New PoW, merge mining, slow-start, whitelist, identity caps or pool/sharechain.

The G9 work here prepares and rehearses a controlled candidate bundle and the assigned Testnet consumer deployment path once the owner-supplied public profile is available. The project owner retains the actual public release decision and all remaining applicable G0–G9 gates.

## 17. Progress and handoff receipt

Keep one progress record in the existing coordinated PR/workstream. Do not create a new task tracker.

At every meaningful handoff, report:

- Current branch, PR and exact base/head SHA.
- Completed stage/package and whether it is Defined, Implemented or Qualified.
- Changed paths and production/test LOC estimate.
- Exact commands/workflows and actual executed, passed, failed, skipped and NOT RUN counts.
- PostgreSQL fixture/profile, node identities, checkpoint, cursor and declared history coverage.
- Exact transaction IDs, outpoints and integer amounts used for live assertions.
- H3/H4/H5 run IDs, producer SHAs, artifact names and verified digests.
- Backup/restore source and destination, schema version and post-recovery transaction result.
- Manifest/artifact hashes, toolchain and clean-machine rehearsal record.
- Independent review findings and their disposition.
- Unsupported cases, remaining producer inputs and next independent action.

Never report only “green” or “done”. Separate:

- **Defined** — contract and expected behavior are specified.
- **Implemented** — code/configuration exists.
- **Qualified** — the required scenario actually executed and passed on the exact source/profile.
- **NOT RUN** — prerequisite or execution is missing.
- **Unsupported** — intentionally outside the selected profile, with an explicit user/operator-visible boundary.

The final completion report must identify the exact qualified candidate and the claims it does not establish. Public release readiness is not inferred from this Goal alone.
