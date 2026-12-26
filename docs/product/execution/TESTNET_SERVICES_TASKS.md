# Artem's Services tasks for Testnet preparation

26 December 2026 · [Start the closed host rehearsal](CONTABO_TESTNET_RUNBOOK.md) · [Deployment checklist](PQ_TESTNET_2_CUTOVER.md) · [PostgreSQL storage investigation](INDEXER_STORAGE_RESEARCH.md)

**Check local SSD capacity before Testnet backfill.** Prepare a [combined workload](INDEXER_STORAGE_RESEARCH.md#combined-load-test) for Storage VPS 30 with PostgreSQL and the writer on its own SSD. Check the [Contabo host roles](INDEXER_STORAGE_RESEARCH.md#contabo-host-roles) before assuming VDS S has room for an archive. [Measure which tables and indexes consume space](INDEXER_STORAGE_RESEARCH.md#reducing-local-space-use) and compare local storage options. Prepare the [startup checks](#storage-prototype) and [Explorer delay scenarios](INDEXER_STORAGE_RESEARCH.md#explorer-during-a-delay) on fixtures. The eight tasks below can proceed on fixtures or an isolated local stack. Explorer and the indexer are already deployed. Leave the running system untouched. No server access, new wallet, final images, proxy deployment or PostgreSQL backup scheduler is required.

These findings come from reading master `4f119ef7656389c36c768b7f0d12c69f07b0d431`. Confirm them on the working revision. Prioritize the storage checks and 07. Group the Explorer work with 01–05. Do 02 and 03 in sequence because they touch the same page. Recheck [#304](https://github.com/qaspa-org/qaspa/pull/304) and any newer package changes before 08.

| Work item | Code | Tests | Total changed lines | Active hours |
|---|---:|---:|---:|---:|
| 01 · Live transaction amount | 40–85 | 55–105 | 95–190 | 2–4 |
| 02 · Last page of address history | 35–80 | 55–110 | 90–190 | 2–4 |
| 03 · Miner UTXOs and address tab errors | 110–210 | 110–210 | 220–420 | 5–9 |
| 04 · REST address errors | 30–65 | 60–120 | 90–185 | 2–4 |
| 05 · TPS and block rate | 100–210 | 110–200 | 210–410 | 5–10 |
| 06 · Switching networks in an open tab | 90–190 | 150–290 | 240–480 | 6–12 |
| 07 · Single source and optional standby | 60–170 | 170–320 | 230–490 | 6–12 |
| 08 · Configuration checks before switching | 100–200 | 100–180 | 200–380 | 4–8 |
| **Eight tasks** | **565–1,210** | **810–1,535** | **1,375–2,745** | **32–63** |

Estimates cover additions and deletions excluding documentation and generated files. The storage study is separate. For each item first reproduce the symptom locally. Supply the SHA, test command, before/after result and a screenshot for UI changes. Reuse existing checks. If an issue is already covered, report the evidence and skip redundant work.

## Storage prototype

Additional estimates for isolated work, outside the eight-task total. Allow 12–24 hours for the [inventory and database rehearsal](INDEXER_STORAGE_RESEARCH.md#isolated-rehearsal) including the host layout. No long-range forecast needed. The additional implementation estimates below exclude that rehearsal.

| Deliverable | Code | Tests | Total changed lines | Active hours |
|---|---:|---:|---:|---:|
| [Local storage checks](INDEXER_STORAGE_RESEARCH.md#local-storage-setup), placement report and reserve alerts | 80–160 | 100–200 | 180–360 | 4–8 |
| [Slow history and recovery](INDEXER_STORAGE_RESEARCH.md#explorer-during-a-delay) across API and Explorer beyond 03 and 06 | 120–250 | 150–300 | 270–550 | 6–12 |

Show that a network share is rejected for live data, that the index works while backup storage is offline and that a delayed history page recovers in place. Report actual index sizes and query trade-offs on a fixture. Record any missing real workload evidence. Attach a test log and screenshots. Reuse 03 for tab errors and 06 for network isolation. Exclude provider automation, resizing, periodic transfers, live host changes and schema migrations. On the assigned hosts, repeat with and without archive load. Report backlog drain, query latency and usable space. Real-host validation is outside these estimates.

## 01 · Use the complete output sum

[Socket](../../../services/socket/sockets/blocks.py#L102-L114) sends at most the last 20 outputs. [Transactions](../../../services/explorer/app/routes/transactions.tsx#L58-L74) sums that preview. [node_activity](../../../services/socket/sockets/activity.py) already provides `outputTotalSompi`.

- [ ] An event with 21 outputs of one coin each shows 21, even with only 20 preview rows. Label it as the sum of outputs, including change.
- [ ] Preserve integer precision above 2^53 sompi. With missing or unknown totals never present a partial preview sum as a full amount.

## 02 · Match the last page to its data

[Last](../../../services/explorer/app/routes/addressdetails.tsx#L97-L117) sets after to 1. The [query](../../../services/explorer/app/hooks/useTransactions.ts#L12-L44) then computes offset zero for a ten-row page.

- [ ] With 23 transactions, Last requests offset 20 and displays the last three. Previous then requests offset 10.
- [ ] Check 0, 1, 10, 11, 20 and 23 rows and a change of address. Derive the displayed number and requested offset from the same page state.

## 03 · Paginate miner outputs and distinguish errors from empty results

The [API](../../../services/api/internal/features/addresses/transport/http/handler.go#L207-L232) returns a total plus a page of 50 by default. The [hook](../../../services/explorer/app/hooks/useAddressUtxos.ts) drops the total. The [view](../../../services/explorer/app/routes/addressdetails.tsx#L263-L327) also claims additional rows at exactly 50.

- [ ] Test 49, 50, 51 and 125 outputs. For 125, show the total and make the last 25 accessible without downloading everything. Preserve the [server order](../../../services/api/db/sqlc/queries/addresses.sql#L24-L40) across pages.
- [ ] On both tabs distinguish loading, failed requests, incomplete coverage and verified empty results. Test slow responses, HTTP 503 and network loss.

## 04 · Return consistent errors for invalid addresses

[Address validation](../../../services/api/internal/features/addresses/app/get_balance.go#L52-L69) produces ErrInvalidAddress. The [handlers](../../../services/api/internal/features/addresses/transport/http/handler.go#L184-L279) for UTXOs, history and count can send that error to InternalError.

- [ ] A Devnet address on Testnet and an invalid checksum give 400 for balance, UTXOs, full transactions and count. Database failures still produce 5xx.
- [ ] Preserve valid inputs and existing stealth behavior. Confirm Explorer shows an actionable error rather than a zero balance.

## 05 · Make rate labels match the observation window

[Average TPS (1 hr)](../../../services/explorer/app/routes/transactions.tsx#L38-L52) divides a [calendar-date count](../../../services/api/db/sqlc/queries/transactions.sql#L139-L151) by 3,600. [BPS](../../../services/explorer/app/hooks/useIncomingBlocks.ts#L57-L77) can freeze when new blocks stop arriving.

- [ ] With 36,000 transactions today and 3,600 matching transactions in the last hour, a rolling-hour measure reads 1.0 TPS. State whether rewards count. If only daily data is available, show a dated count and estimate any new aggregation separately.
- [ ] Test midnight, an empty interval, stalled blocks, Socket loss and recovery. Distinguish zero observed activity from an unavailable feed.

## 06 · Change network with a tab still open

[Two tooltips](../../../services/explorer/app/components/Tag.tsx#L65-L87) name Devnet. Cross-network retention in [query state](../../../services/explorer/app/utils/indexState.ts#L116-L162) or [live events](../../../services/explorer/app/hooks/useIncomingBlocks.ts) is a hypothesis to test.

- [ ] Simulate Devnet → source unavailable → Testnet without reload. Delay a response from the old network. No old balance, block, event or link should appear current on the new network.
- [ ] Test unknown identity and reconnection to the same chain. Correct misleading tooltips. If isolation already works, keep the regression focused.

## 07 · Recover with one primary node, then verify an optional standby

Reuse [single-source loss](../../../services/e2e-tests/live-chain/run.sh#L398-L424), [indexer failover](../../../services/e2e-tests/live-chain/integrated.sh#L688-L735) and [browser recovery](../../../services/explorer/tests/e2e/live-chain.spec.ts#L410-L494). Start with only A configured. Record whether manual intervention is needed.

- [ ] Start while A is unavailable, bring A up, interrupt it during catch-up and restore it. Check degraded readiness, preserved state and catch-up from the durable cursor.
- [ ] In a separate run configure B. Try a healthy same-chain B, a lagging B and a wrong-network B. Verify source eligibility and the outcome with no eligible source.
- [ ] Compare the cursor, unique rows and selected transaction IDs against a control index. Check API and Socket separately. Measure recovery time and document manual endpoint changes where needed. Keep the existing topology.

## 08 · Check proposed settings without touching hosts

[Indexer](../../../services/indexer/rust/indexer/src/settings.rs#L25-L63) gives SQL_URI precedence over DATABASE_URL. [Socket](../../../services/socket/sockets/blocks.py#L54-L63) uses a distinct network name and its [gRPC client](../../../services/socket/kaspad/KaspadThread.py#L48-L79) uses TLS off loopback.

- [ ] Reuse [existing preflight](../../../services/release-bundle/preflight.py) where applicable. On synthetic configurations compare profile, genesis, database targets, A, optional B, API endpoint, EXPECTED_NETWORK_NAME=kaspa-testnet-2 and browser URLs.
- [ ] Detect mixed networks, leftover pilot values, conflicting database targets and incompatible transport. No database writes, restarts, secret output or access to deployed services.

## Handoff

For host verification use the [cutover checklist](PQ_TESTNET_2_CUTOVER.md) for real network paths, primary and optional backup sources, Testnet database separation, rollback and recovery. Run the complete payment path on the final candidate. Leave the Devnet index intact.
