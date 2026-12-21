# Services money and information contract

Date: 2026-12-13. Owner: existing D11/D12, P3-02/P3-04 and prelaunch priority 6.
This is the supported Services representation contract, not a second emission specification,
new protocol decision or new analytics workstream. Native CI results must be attached to the
candidate revision; the source changes and tests below are not themselves a passing E2E run.

## 1. Exact amounts and their source

One coin is 100,000,000 sompi. Exact atomic money crosses JSON as a canonical unsigned decimal
**string**: `"9007199254740993"`, never `9007199254740993`. Go `types.Sompi` validates and
serializes that contract; the browser parses with `parseSompi` into `bigint`, calculates with
integers and formats using `formatSompi`. Do not convert an exact monetary amount to `Number`
for calculation, comparison, consent or textual rendering. Chart geometry and explicitly
approximate ratios are separate views. [Implementation: Go](../../../services/api/internal/shared/types/sompi.go),
[browser](../../../services/explorer/app/utils/sompi.ts).

| Field / use | SQL source and type | Go representation | JSON / transport | Browser contract | Supported range / loss |
|---|---|---|---|---|---|
| Transaction output `amount`, resolved input amount | `tx_outputs.amount` / resolved prevout, `bigint` | Nonnegative integer → `types.Sompi`; optional prevout remains absent when unresolved | Canonical decimal string | `parseSompi` → `bigint`; exact display | DB nonnegative `int64`; transaction consensus separately enforces its amount cap |
| Address `balance`, UTXO `amount`, per-transaction `received` | Indexed accepted effects / current `utxos`; individual or aggregate `bigint` result | `types.Sompi` after checked nonnegative conversion | Canonical decimal string | Exact integer; received history is distinct from current spendable/unspent stock | `0..9223372036854775807` for this SQL-backed path; no overflow wrap |
| Mempool transaction `fee`, `total_amount`, aggregate `total_fees` | Node RPC / mempool domain, not a SQL stock total | `uint64` → `types.Sompi` | Canonical decimal string | Exact integer fee amount; fee **rate** remains a separate estimate | Transport `0..18446744073709551615`; consensus validity and aggregation checks still apply |
| `/info/coinsupply.circulatingSompi` | `COALESCE(SUM(utxos.amount),0)::bigint` | Checked `int64` → `uint64`, decimal formatting | Canonical decimal string | Exact indexed UTXO sum; Dashboard and Analytics use bigint formatting | `0..9223372036854775807`; SQL cast overflow is an error |
| `/info/coinsupply/circulating` | Same indexed UTXO sum | Same integer | Legacy **plain-text** decimal body | Client disables Axios JSON-number conversion and validates the string | Same SQL range; an unconfigured consumer's automatic number parsing can lose precision |
| `/info/coinsupply.circulatingSupply` | Same sum, divided by 100,000,000 | Integer division | Legacy JSON integer in **whole coins** | Approximate ratios only; never reconstruct exact atomic supply from it | Fraction discarded; `circulatingSupplyRounding:"floor-whole-coins"` declares this loss |
| `/stats/network.totalVolume` | Sum of accepted, non-coinbase output amounts for the requested period, cast `bigint` | Checked integer → decimal string | Canonical decimal string | Exact aggregate within its supported range | `0..9223372036854775807`; turnover can exceed current stock and eventually this bound |
| `/stats/network.totalVolumeKAS` | Same aggregate, converted for legacy presentation | `float64 / 100000000` | JSON number plus `totalVolumeKASApproximate:true` | Chart/approximate display only; never accounting | Binary floating-point rounding; use `totalVolume` for exactness |
| `/stats/history?metric=volume` → `data[].value` | Daily accepted non-coinbase output sums, explicitly cast `float8` | `float64` | JSON number; response declares `valueUnit:"sompi"`, `valueApproximate:true` | Approximate chart series only; exact receipt/balance UI must not consume it | Atomic precision is not preserved above the exact-integer range of float64 |
| `/info/blockdag.blockCount`, `indexedChainDaaScore` | Indexed block count / latest indexed selected-chain block DAA, `bigint` | Unsigned integer after nonnegative DAA check | Decimal strings | Count display uses `BigInt`; absent chain DAA means unknown, whereas `"0"` is known zero | Index observations, not live node virtual state |

The SQL source and adapters are [info queries](../../../services/api/db/sqlc/queries/info.sql),
[stats queries](../../../services/api/db/sqlc/queries/stats.sql),
[info repository](../../../services/api/internal/features/info/adapters/postgres/repository.go),
[stats repository](../../../services/api/internal/features/stats/adapters/postgres/repository.go),
[transaction DTOs](../../../services/api/internal/features/transactions/transport/http/dto.go),
[address DTOs](../../../services/api/internal/features/addresses/transport/http/dto.go) and
[mempool DTOs](../../../services/api/internal/features/mempool/transport/http/dto.go).

The transport codec's full `uint64` range does **not** widen PostgreSQL. Individual valid
outputs, current UTXO stock and cumulative receipts/turnover have different bounds. Repeatedly
moving the same coins can increase turnover without increasing supply. The present
`SUM(...)::bigint` range limit returns a database error and HTTP 500; it does not silently clamp,
wrap or return a rounded string. This contract does not promise unlimited lifetime cumulative
totals. A demonstrated need beyond this range requires a separately reviewed aggregate
representation change, not an automatic whole-schema rewrite.

A sum is exact only for the rows actually indexed. The API does not derive global completeness,
spendability, maturity or a node's synchronization from that sum. Supply carries
`source:"indexed-utxos"` and `readinessEndpoint:"/ready"`. Consumers must honor the existing
coverage/freshness contract before presenting a complete/current view; an incomplete empty
index is not proof of zero network supply. `/ready` remains the single owner of configured
genesis, indexed history/coverage and the verified node/index DAA comparison.
[Readiness implementation](../../../services/api/cmd/api/ready.go),
[application wiring](../../../services/api/cmd/api/main.go).

## 2. Removed unsupported claims

The previous Go handlers inferred a reward from circulation, used a fixed 50-coin start and
annual halvings, and converted DAA differences directly into seconds. Those assumptions did
not implement the selected 10-BPS profile's monthly subsidy table or DAG reward allocation.
The replacement does not copy the consensus emission engine into Go. The actual subsidy and
reward rules stay in [consensus coinbase processing](../../../consensus/src/processes/coinbase.rs)
and [selected network parameters](../../../consensus/core/src/config/params.rs).

| Endpoint / field | Supported response |
|---|---|
| `/info/halving` | HTTP 200, `available:false`, reason `selected-network-emission-calendar-unavailable`; no invented time/date/amount |
| `/info/fee-estimate` | Successful RPC estimates include `available:true`; unavailable/RPC-error/nil-result responses contain only `available:false` and reason `fee-estimate-unavailable`, with no invented rates, empty mempool or timestamp |
| `/info/blockreward` | HTTP 200, `available:false`, reason `selected-network-block-reward-unavailable`; no circulating-supply heuristic |
| `/info/coinsupply/total` | HTTP 200 **JSON** unavailable envelope with reason `selected-network-total-emission-unavailable`; replaces the old numeric text |
| `/info/coinsupply` maximum fields | `maxSupplyAvailable:false`; old `maxSompi` and `maxSupply` are absent |
| `/info/network` | HTTP 200 unavailable envelope with reason `node-network-info-unavailable` and `readinessEndpoint:"/ready"`; optional `networkName` from bound `vars.network_name`, with availability still false for live node facts; no fabricated mainnet/version/synced boolean |
| `/info/blockdag` | `source:"index"`, optional `networkName` from bound `vars.network_name`, actual indexed `blockCount`, optional latest indexed chain hash/DAA, optional indexed pruning-point hash/difficulty, `/ready` link; no virtual DAA, full DAG tip list, header count or median-time claim |

`available:false` is the existing information-endpoint convention (also used by market data
and hashrate). Clients must check availability before reading optional facts. Unavailable does
not mean the reward is zero, total emission is zero, the chain is stopped or the node is
unsynchronized. Monetary reads still return an error on query failure rather than zero.
[Handlers and response types](../../../services/api/internal/features/info/transport/http/handler.go).

Two historical constants must not be confused: the removed API value of 28.7 billion coins
was an approximate inherited maximum-supply assertion. Core `MAX_SOMPI`, 29 billion coins,
is explicitly the **maximum transaction amount**, checked per output and against a
transaction's output total. Neither value computes exact eventual emission from the selected
profile, monthly integer table, per-block rounding or reward allocation. No replacement
maximum-supply number is advertised here. [Core constant](../../../consensus/core/src/constants.rs),
[transaction validation](../../../consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs).

Explorer Analytics now displays the indexed UTXO sum through exact bigint formatting and
removes the unsupported mined/remaining pie chart. Blocks displays the actual indexed block
count instead of calling DAA score a count. The direct client and hooks share the current
response types, including unavailable envelopes. The fee client rejects unavailable estimates,
so callers cannot record a new synthetic recommendation. Analytics uses a new local fee-history
key to discard observations from the former fallback. The separate transaction-count chart counts
transactions; it is not the approximate monetary `stats/history?metric=volume` series. That
monetary series currently has no Explorer consumer. A future consumer must label it approximate
and keep exact amounts on the existing string path.
[Analytics](../../../services/explorer/app/routes/analytics.tsx),
[Blocks](../../../services/explorer/app/routes/blocks.tsx),
[API client](../../../services/explorer/app/api/qaspa-api-client.ts).

## 3. Verification and release boundary

These focused regressions belong in the existing Services/native checks:

- `TestUnsupportedInfoNeverInventsValues`: unavailable endpoints expose no amount/calendar or
  guessed node identity/status, even without a repository/RPC dependency.
- `TestCoinSupplyKeepsAtomicPrecisionAndLabelsWholeCoinAlias`: JSON and plain-text atomic values
  survive `2^53-1`, `2^53+1`, zero and PostgreSQL `int64` maximum; only the documented whole-coin
  alias discards fractional coins.
- `TestBlockDAGSeparatesIndexedFromVirtualFacts`: large counts remain strings and unknown indexed
  DAA is distinguished from known zero; virtual-state fields are absent.
- `TestStatsVolumeSeparatesExactAmountFromChartApproximation`: exact aggregate and approximate
  aliases are distinct in the serialized response.
- `TestCoinSupplySQLRange_Integration`: real PostgreSQL sum checks for empty stock, `2^53+1`,
  `int64` maximum, SQL overflow (`22003`) and negative-result rejection. Synthetic rows test
  the adapter contract; they are not valid-consensus-output fixtures.
- `TestGetFeeEstimate_UnavailableDoesNotInventRatesOrFreshness`: missing RPC, RPC error and
  nil result expose no fabricated rate, mempool count or timestamp; successful estimates retain
  their observed source timestamp.
- `qaspa-api-client.test.ts`: the actual Axios response transform preserves plain-text atomic
  bodies at `2^53-1`, `2^53+1` and `int64` maximum, rejects exponent notation and rejects an
  unavailable fee estimate.

Run the SQL regression in the existing PostgreSQL Services job, not only with `go test -short`.
Keep live node → indexer → DB → API → browser supply/reorg/restart coverage on the same candidate
revision. Compilation, DTO tests and SQL boundary checks do not independently prove consensus,
crypto correctness, complete historic ingestion or release readiness.

The bounded change adds no reward forecast service, max-emission registry, new discovery
framework or database widening. Existing fee-rate estimators, hashrate and TPS remain estimates,
not exact fee amounts or promised throughput. Node status belongs to `/ready`, not `/health`
liveness or a generic network-enum label.
