# Goal: Stage B Services — Indexer to Explorer

**Accountable owner:** Artem (`artemrootman`), Services (S), in #55. **Repo:** `qaspa-org/qaspa`. **Execution scope:** existing P3-01–P3-05. This is a full implementation-and-qualification goal for the service path, NOT the public Stage B launch or a new product scope.

**Authoritative instructions:** [`SERVICES_RELEASE.md`](SERVICES_RELEASE.md) for ordered implementation, source entry points, dependencies, scope and acceptance; [`PHASE_3_SERVICES_RELEASE.md`](../phases/PHASE_3_SERVICES_RELEASE.md) for package ownership; [`CHAIN_ACCOUNTING.md`](../details/CHAIN_ACCOUNTING.md) for accepted-state, UTXO, cursor, history and exact-money semantics; [`README.md`](README.md) for stacking, review and handoff; repository [`AGENTS.md`](../../../AGENTS.md) applies to root and every subagent. This GOAL is the starting instruction, not a competing protocol or replacement of those documents.

**7 December 2026 non-blocking R&D handoff:** [criticality and S/Explorer consumer boundaries](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md). Continue accepted-only indexer → DB → API/socket → browser; keep script versions/bytes, canonical outpoints/txIDs, precise sompi and explicit history-completeness/reorg states. **Do not** compute/specify MuHash or a future hash-only root in S's SQL schema without a genuine client requirement; an accumulator choice is not a new prerequisite to existing S fixes. Disposable-key Core-signed E2E is useful S evidence but not H2 backed-wallet restore or N's H3.

## Goal and exact finish line

Make the **existing** Node → Python Indexer → PostgreSQL → Go REST API / Python Socket.IO → React Explorer correctly handle the same transparent Stage B PQ chain. Implement and test clean historical backfill, accepted-only monetary effects, restart/reorg/failover reconciliation, exact data exchange, honest availability and browser recovery. Once C/N/W supply real H3/H4 funding and wallet fixtures, prove the full node → SQL → API/socket → browser path on real accepted outpoints and amounts.

**DONE means:** P3-01–P3-05 implemented, their focused real tests PASS at recorded SHAs, a reproducible integrated E2E has nonzero executed assertions for a real PQ reward/payment/change/receive/spend and necessary restart/reorg/recovery cases, and independent review has no unresolved critical/high findings. Record exact tests, builds, checkpoint, outpoints, integer amounts, state/coverage, failures and exclusions in the PR. DO NOT declare E2E complete from docs, passing mocks, simulated coins, a green parent PR, screenshots, or an ignored/skipped/zero-test scenario.

**Pending input is not an excuse to stop independent S work.** If real H3/H4 is unavailable, finish the independent/indexer/API/explorer slices, keep the PR Draft, mark the live-money join NOT RUN, name the exact producer and required input and continue useful unrelated steps. Full S E2E depends on producers; it cannot be claimed complete before they deliver. Owner-approved integration/merge follows actual reviews and repository protection, never bypass required checks.

## Live inputs and branch rules — post-merge

**Post-merge checkpoint — 9 December 2026.** Master source snapshot `f294ded87468b69edb025a2bca72f7e541f284b6` already includes Mining #34 (`d0412f4e`), Wallet #37 (`8956a469`) and Services #35 (`3504f693`). Sync #29 and Core #33 are merged. All follow-ups use master; never re-merge the original feature branches after squash.

Mining #34 `97a38771` / H3 [48224576042](https://github.com/qaspa-org/qaspa/actions/runs/48224576042); Wallet #37 `bf43457d` / H4 and supplement [48307677962](https://github.com/qaspa-org/qaspa/actions/runs/48307677962); Services #35 `d41d5f26` / H5 [48313247332](https://github.com/qaspa-org/qaspa/actions/runs/48313247332). The actual H5 job 148335904577 logged H5_JOIN=PASS in sibling mode against those H3/H4 runs; Chromium 7 passed, zero skipped/failed/flaky. Wallet H4 artifact 16290807481 has GitHub-reported SHA-256 7052ba6d4695d785e35dbf30f7975e1587c772a6321ceb587dbc3adb2e8e08c9. This is recorded producer-source evidence, not a new independent download/hash verification or a combined master receipt.

[Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) (`mvp/wallet-recovery`, observed head `09ef27e3`) is assigned to **Artem (`artemrootman`), W**, for residual W3–W5/G4 qualification and narrow Wallet fixes. [Services #55](https://github.com/qaspa-org/qaspa/pull/55) (`mvp/services-recovery`, observed head `e469c7a2`) is assigned to **Artem (`artemrootman`), S**, for the remaining original P3-01–P3-05 acceptance together with the already assigned service-side G7/G8/G9 recovery, integrated E2E, release bundle and runbook. Both are Draft and target master; at this snapshot both contain master `f294ded8` with zero commits behind. This is one Services continuation, not a reason to create a third Services PR. Wallet implementation stays in #58. Independent public identity, full-depth node pruning, physical ASIC, public economics and release authorization retain their C/N/owner boundaries.

**Current qualification:** see [STATUS.md](../STATUS.md#qualification-at-this-snapshot) for the dated exact-head run/job results, including failed tests hidden by a green workflow. Preserve the final producer receipts above as historical source evidence; they do not qualify #55, #58 or a new combined master. The failed final #37/#35 Package Trial lanes remain recorded there.

Services #35 is merged. Continue the remaining original P3-01–P3-05 acceptance and S-owned G7/G8/G9 in the same #55; use [NETWORK_RECOVERY_RELEASE_GOAL.md](NETWORK_RECOVERY_RELEASE_GOAL.md) as the current recovery acceptance contract. The S0–S4 implementation steps below are preserved as scope/regression requirements, not an order to repeat the original implementation. Wallet #58 owns its own recovery cases; S consumes real node and Wallet evidence only. Do not change crypto, signer, consensus, bridge or reward logic. Use master and current exact contract/corpus.

## Execution order — do not skip prerequisites

### S0. Intake, source and public consumer mapping (P3-01)

1. Read the authoritative docs above and actual `services/` code at the selected Core SHA. Inspect relevant PR #20 code/tests before adopting anything; no wholesale PR import. Record source, contract/corpus, expected Chain ID/genesis/profile, actual RPC capabilities, existing migrations and build/test commands.
2. Map the real flow for accepted transactions, UTXOs, amounts, address/script versions, transaction/outpoint IDs, reward and maturity projections, history coverage and browser DTOs. Distinguish observed block, selected-chain accepted transaction, current virtual UTXO, spendable wallet balance and completed historical receipt.
3. Write a short P3-01 intake/decisions table **inside the Services PR**, not another tracker: field, source of truth, S consumer, missing input and test. Name overlaps with #20/#29/#33/#34 without duplicating their implementation.

### S1. First independent code delivery — Indexer and PostgreSQL (P3-02)

1. Start with `services/indexer/VirtualChainProcessor.py`, `helper/KeyValueStore.py`, `main.py`, `BlocksProcessor.py`, `TxAddrMappingUpdater.py`, existing models and SQL sessions. Use isolated, disposable PostgreSQL test databases; never drop production data.
2. Fix or prove correct the accepted-effect and durable checkpoint unit. A previously observed but not accepted transaction cannot spend an output. Accepted removals/additions, required rows/mappings and the checkpoint must be one consistent, replayable prefix. Stop raw ingestion and accepted effects from counting the same money twice.
3. Check the concrete raw-input bug: `commit_txs` marks referenced outputs spent from observed inputs, clears queues, and `commit_utxos` later consumes those queues. Repair the smallest existing code seam and assert accepted-only spend/reorg semantics, not a new indexing framework.
4. Test crash before/after SQL commit, duplicate notifications, out-of-order batches, missing previous outputs, incomplete last batch/idle tail, restart, clean backfill, live catch-up and reconnection. A fresh DB starting at latest tip cannot claim full genesis-to-tip history. A pruned/unavailable source must mark coverage incomplete, not return verified zero.
5. First independent receipt: real SQL batch/replay/interruption tests PASS with expected and actual rows, balances, outpoints, full cursor and coverage. This is a reviewable P3-02 slice; full PQ money E2E remains open.

### S2. Core candidate consumption and service API (P3-01/P3-03/P3-04)

1. Consume only the actual Core address/script/identity/amount/ID fields and public corpus. Use shared vectors in existing Python/Go/React tests; do not invent S-only crypto rules.
2. Replace old permissive prefix/regex/alias assumptions where they conflict with `qaspa-dev1...`; reject wrong-chain/malformed/unsupported classes. Correct existing API `scriptPublicKey` fields that return only a script-type label rather than actual script bytes/version.
3. Preserve exact atomic amounts and unsigned counters through native Rust/Go, PostgreSQL aggregates and JavaScript: JS `number` is not a general u64 money type; use one explicitly tested service wire representation (e.g. decimal strings) without changing the node RPC independently. Cover valid maxima, sums, overflow, negative/malformed values, canonical pagination and stable view/cursor keys.
4. Verify node identity and declared history capability at connect, reconnect and failover. Use existing schema and migrations; add only necessary compatible columns/changes. No blanket reindex or multi-generation migration framework.

### S3. Socket.IO and existing Explorer (P3-03)

1. Reuse existing API/socket/browser and route structure. Do not rebuild the explorer or create a second data service.
2. Events are hints to refetch authoritative indexed state. Reconcile missed/duplicate/out-of-order events, reconnect and reorg. Display loading, stale, incomplete-history, wrong-chain, unsupported and verified-zero states distinctly.
3. Show real transparent Stage B transactions, rewards, UTXOs and exact amounts. Keep optional A invoices deferred; legacy stealth UI/settings are not proof of A. Do not reimplement wallet balances, fee estimation, signing or reward attribution in frontend.
4. Readiness is not process liveness: assert DB connection, expected chain/profile, required RPC capabilities and persisted acceptance/derived-view progress. Add error, reconnection and browser E2E checks with real fixture IDs.

### S4. Full S-owned E2E join after producer H3/H4 (P3-05)

1. Obtain from C/N/W the **actual** supported combined candidate, trusted identity/genesis/config, mining reward outpoint and maturity predicate (H3), saved wallet operation and PQ receive/change/spend/restore transaction IDs (H4). Do not infer these from #34 profile/bridge smoke tests.
2. Run the existing actual service pipeline on a controlled chain with valid PoW and ordinary B PQ monetary validation. Compare node accepted state, independently queried PostgreSQL rows, Go REST, socket/reconnect state and React browser for the **same** outpoints, atomic values and declared checkpoint.
3. Include clean history backfill, final low-traffic payment, indexer crash/restart, browser missed socket events, rejected/pending vs accepted effects, reorg removed/reaccepted spend, incomplete/pruned history and wrong-chain/source replacement.
4. Verify real test counts, conditions and failures. The existing `services/e2e-tests/explorer/Makefile` has a fixed sleep and a `seed` target that prints success; replace or qualify that boundary against real readiness and fixture existence before counting any E2E PASS.
5. Deliver reproducible service run instructions and evidence receipt for P3-01–P3-05. Integration owner retains P3-08 public-release authorization. P3-06/P3-07 packaging may be prepared only where already necessary and within their existing owner boundary; full launch, hardware purchases and Stage A are not assigned to S.

## Tests, reviews and evidence

- Validate tests and commands against the actual source. Starting points: `services/api/`: `make test-unit`, `make build`; `services/explorer/`: `npm ci`, `npm test`, `npm run typecheck`, `npm run build`, then `npm run test:e2e` with a real prepared profile; `services/e2e-tests/explorer/`: `make test-only`. Add real PostgreSQL/Python restart cases; there is no presupposed magic existing command. State whether test prerequisites were actually present.
- Prefer a short Markdown plan in the Services PR for each bounded code slice: changed LOC estimate, complexity/reliability/confidence 1–10, specific acceptance and actual executed commands. Implement the smallest patch, run focused tests, review and fix; repeat for each slice, then do integrated E2E. Do not wait idly on CI/runner/deploy; continue other independent checks. CI in queue, skipped jobs or docs-only evidence is not PASS.
- At least one independent security/data-correctness review and one cross-service API/UI review, using agents whose files do not overlap active writers. Fix every reproducible critical/high finding and rerun affected checks; do not fabricate `APPROVED` or claim tests executed solely from tool responses.
- Keep the owner informed in the PR: tested SHA, evidence, progress under P3-01–05, input blocked by C/N/W with exact producer, and next independent step. No new tracker, protocol, wallet database, message broker, payment gateway, parallel indexer, pool/faucet, public launch or upstream PR/public comments.

## Suggested agent allocation, not a product requirement

**Claude Code:** root/lead `opus` (prefer current Opus 5 where available) with `high` effort, owning boundary decisions and the integrated review. Two parallel bounded helpers at most initially: Indexer/PostgreSQL correctness `sonnet` with `high` effort and Go API/React consumer audit `sonnet` with `medium` effort. Use another independent `opus` with `high` effort for critical monetary/reorg/security review before qualification, but do not have multiple writers edit the same files. A focused test/CI helper may use `sonnet` with `medium` effort after the implementation ownership is clear.

**Codex alternative:** lead GPT-6.2 Astra `high`; focused implementation GPT-6.2 Sol `medium` (raise to `high` for accepted-state/reorg); independent final audit Astra `high`. Use only models/effort levels actually supported by the runner. The stronger model does not substitute for tests or source verification.

## Completion report format

At each meaningful handoff, state: actual Services branch/PR and base SHA; implemented P3 slices; tests with actual executed/skipped counts; exact H1/H3/H4 revisions consumed; node/DB/API/browser assertions and observed money data; independent review result; remaining scope and the next independent action. Final service DONE only after the full S-owned E2E and applicable branch checks; otherwise keep the precise limited claim and Draft.
