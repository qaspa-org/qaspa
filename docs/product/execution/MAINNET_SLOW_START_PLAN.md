# Mainnet emission and six-month slow start

**21 December 2026 · Engineering proposal for [D07](../DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths) and D17.** No activation is approved. Leave the pilot, Public Testnet and all historical profiles unchanged. The owner chose a fixed ceiling and prefers six months of lower early issuance. The 69 billion / 69 years / 23 months reference still needs review before freeze. On 22 December the owners selected the 20% start, variant V, the 2,629,800-second month and the inherited reward mechanism in D07. [Section 6](#6-dag-measurement-22-december-2026) reports the DAG fixture from section 2, step 4.

## 1. What to test first

Compare regular issuance against **variant V** (the calculator's `V`, compensation through year 23) from the [launch study](../research/MAINNET_ISSUANCE_AND_SLOW_START_2026-12-20.md). Holding shares of rewarded work constant, the ramp reduces absolute early earnings. A miner with 60% of rewarded work still receives 60% of the subsidy in this model. Lower rewards can delay other miners' entry. Measure participation separately.

Use one cumulative function in the reference calculation. Derive both the slow start and ordinary reductions from it. There is no deferred balance to store, payout at the end of month six, timer service, pool requirement or miner identity check.

| Input | Working value and meaning |
|---|---|
| C | 69,000,000,000 coins × 100,000,000 atomic units = 6,900,000,000,000,000,000 units |
| t | Elapsed nominal months, including fractional months |
| F | Regular cumulative subsidy. At month `23n`, `F(23n) = C × n / (n + 36)`. Interpolate linearly between adjacent boundaries. |
| M | Original first-period monthly rate, `C / 851` |
| k | `(C/4) / (C/4 − 12M/5) = 4255/4207`. Apply to the first 12 periods only. |
| V | Proposed cumulative subsidy in atomic units, before rounding |

```text
0 ≤ t < 6       V(t) = k × M × (t/5 + t²/15)
6 ≤ t < 276     V(t) = k × (F(t) − 12M/5)
276 ≤ t         V(t) = F(t)
```

The **rate** rises linearly from 20% to 100% of the adjusted rate. The **amount issued** integrates that rate. Both sides at month six give `3.6 × k × M` issued and a rate of about 82.006180 million coins per month. No 14.12% jump. The first regular reduction at month 23 is 1/19. At month 276 the multiplier ends alongside the normal reduction. The totals meet at exactly 25% of the cap. Do not repay the difference a second time.

| Nominal month | floor(V) in atomic units | Interpretation |
|---:|---:|---|
| 0 | 0 | No genesis allocation |
| 1 | 2186831471357261 | About 21.868 million coins issued in the first month |
| 6 | 29522224863323033 | About 295.222 million versus 486.486 million without a ramp |
| 23 | 168932731162348466 | First period ends below the regular schedule |
| 276 | 1725000000000000000 | Year 23, compensation complete |
| 828 | 3450000000000000000 | Year 69, halfway point. Issuance continues. |

## 2. Settle the clock and supply accounting before changing production

1. **Fix the inputs in D07.** Confirm the curve, initial rate, duration, catch-up horizon, nominal year, Mainnet block rate and first rewarded unit. A 365-day year gives 2,628,000 seconds/month. The [inherited code](../../../consensus/src/processes/coinbase.rs) uses 2,629,800. Record one convention and any block-rate transition rule. A DAA-based schedule can drift from civil time. Never read a node's local clock to price a block.
2. **Define the nominal budget.** For a fixed positive integer `T` logical work units per nominal month, let `B(i) = floor(V(i/T))`. The nominal amount for slot `i` is `B(i+1) − B(i)`. Sum a range as `B(end) − B(start)`. Compute exact rational expressions and round cumulative endpoints down once. This preserves remainders without a mutable carry and bounds any contiguous prefix by C. Document indexing at genesis and the final fractional residual. The curve approaches C asymptotically. A finite last transfer needs an explicit rule.
3. **Prove the mapping to accepted rewards.** A slot is a bookkeeping unit. A block's header DAA score is not a unique slot index. [DAA calculation](../../../consensus/src/processes/difficulty.rs) adds the eligible merge-set size to the selected parent's score. Scores may repeat across parallel blocks and skip integers on a merge. If two eligible sources have the same score and adjacent slots pay x and y, pricing both at x pays `2x` instead of `x+y` when x differs from y. This is a test case for the design, independent of whether the ramp is selected.
4. **Run a small deterministic DAG fixture first.** Include parallel eligible sources straddling a rate change, a multi-score merge, an excluded source and a reorg. Reconstruct each accepted subsidy exactly once at a common settled view, with the inclusion lag explained. Compare its sum to the corresponding nominal range. Demonstrate conservation and an upper bound for all supported paths before freezing the rule. A sequential table alone cannot establish the accepted supply cap.
5. **Stop if the accounting fails.** Bring the counterexample to D07 review before production work. One possible alternative to assess is to distribute a disjoint budget range in deterministic acceptance order. That could change the link between the subsidy announced in a source block and the reward it earns. It requires separate approval, attribution rules, tests and a new estimate. Never silently clip a miner's last payment or correct supply in the indexer.

## 3. Smallest implementation after approval

| Order | Change | Evidence for review |
|---|---|---|
| 1. Reference | Make an independent exact-rational fixture for the chosen inputs, separate from the [existing Testnet fixture](../../../testing/fixtures/pq_emission_reference.py). Store a small set of input/output vectors with units and source. | Reproduce the table above and both sides of every transition, with a no-ramp control. Derive the values independently of Rust. |
| 2. Arithmetic | Put the pure integer calculation next to [CoinbaseManager](../../../consensus/src/processes/coinbase.rs). Use checked wide intermediates, bound products before division and prove safe narrowing. Reuse available wide integer types if needed. | Check maximum representable input, additions at a boundary, zero-subsidy slots and tail behavior. Even `C × 3` exceeds u64. Avoid floats, per-block upward rounding and lifetime tables. |
| 3. Selection | Bind the approved schedule to the immutable fresh Mainnet parameters in [params](../../../consensus/core/src/config/params.rs) and [construction](../../../consensus/src/consensus/services.rs). Keep the historical subsidy paths intact. | Old profile vectors stay byte-identical. A generic PQ flag, node option or miner setting must never select a new monetary policy. |
| 4. Integration | Use the same rule in template production and [body validation](../../../consensus/src/pipeline/body_processor/body_validation_in_context.rs). Verify [reward reconstruction](../../../consensus/src/pipeline/virtual_processor/utxo_validation.rs) against the approved slot mapping. | An incorrect subsidy by one atomic unit fails. Fees pass through unchanged. Never multiply an entire coinbase output by the ramp. |
| 5. Reconciliation | Extend the [existing reward ledger](../details/CHAIN_ACCOUNTING.md) with the exact source, accepting context, reward outpoint, subsidy and fees. Compare at the same view after restart, sync and reorg. | Eligible blues pay their designated scripts, eligible reds contribute to the aggregate, excluded blues contribute nothing and excluded reds contribute fees only under current rules. Verify zero outputs, maturity and a real spend. |

The [29-billion-coin constant](../../../consensus/core/src/constants.rs) currently serves both [transaction validation](../../../consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs) and [GetCoinSupply](../../../rpc/service/src/service.rs). Read the approved ceiling from the selected schedule in the existing supply response. Retain the transfer bound pending its separate review. Test the reported maximum, issued subsidy and UTXO-based circulating amount independently. Verify database ranges and exact API and Explorer amounts. Preserve old network responses.

## 4. Qualification and decision

- Check the tick before, at and after months 6, 23, every 23-month step through month 276, month 828 and selected distant tail points. Use range sums and small exhaustive toy schedules. Include monotonicity of the cumulative budget, telescoping, checked intermediates and deterministic replay.
- Run regular, one-month and six-month controls with the same rewarded shares. Compare a farm leaving early, arriving in months 3 or 6, or staying dominant for two years. Report coins and fraction of accepted issuance separately. Then vary participation, hashrate arrivals/departures, difficulty lag, fees and reorgs. Avoid treating fixed shares as a forecast.
- Record the exact revision, manifest, vectors, expected and actual ledger, unsupported cases and review under the [Mainnet checklist](../LAUNCH_READINESS_CHECKLIST.md#3-before-mainnet). Product decides the final parameters after reviewing participation and the independent integer supply audit. A ramp cannot replace D17 confirmation and incident policy.

## 5. Estimated handwritten changes

| Scope | Production | Tests and independent reference | Combined |
|---|---:|---:|---:|
| Regular 69 billion / 69 years / 23 months schedule and integration | 150–240 | 220–350 | 370–590 |
| Six-month ramp and year-23 compensation added to that base | 70–140 | 180–300 | 250–440 |
| **From the current inherited schedule, including both rows** | **220–380** | **400–650** | **620–1,030** |

Planning confidence 6/10. Count additions and deletions once. Assumes the existing reward attribution can satisfy the approved mapping. Excludes a redesign of BlockDAG payouts, generated data, an independent audit, a genesis ceremony, new RPCs and deployment. Re-estimate immediately after the DAG fixture. The calendar and validation effort cannot be inferred from the line count.

## 6. DAG measurement, 22 December 2026

The [fixture](../../../consensus/src/pipeline/virtual_processor/tests/emission.rs) runs real parallel blocks through the unchanged inherited mechanism with only the formula replaced. An auditor recomputes each reward from headers, colors and fees, then compares it with the validated coinbases and the live UTXO total.

**What holds on every tested chain.** The number of subsidized sources merged by a chain block equals its DAA score increment. Each source is paid once, and receives exactly what it announced. Only the price can differ from the nominal slot, because parallel blocks share a score.

| Case, 10 BPS slot numbering | Deviation from the nominal curve |
|---|---:|
| Launch, 30 blocks in rows of three | −49 units |
| Month 3 and end of the ramp, same shape | −49 and −24 units |
| First reduction, two blocks past the boundary at the old price | +0.32824662 coins |
| Compensation end, year 23, same shape | +0.19014186 coins |
| Three blocks withheld across the first reduction, still inside the difficulty window | +0.49236993 coins |
| The same three blocks below the window | 0: they earn no subsidy |
| Reorg that later merges the abandoned blocks | +0.49236993 coins, one payment per source |

Blue-only and mixed blue/red DAGs give the same numbers. Fees stay separate from issuance.

**Upper bound.** Let every paid block's score lie within `lag` below and `lead` above its nominal slot. The curve rises once and then never rises again, so over the whole history `paid ≤ nominal + (lag + lead) × 3.11834284 coins`. Deviations at successive reductions do not add up without limit.

**Selected on 22 December.** Round the per-slot rate down (the inherited table rounds up) and end rewards after 10,000 periods, about 19,167 years. At least 247,539,085 coins are then never issued, which covers a sustained `lag + lead` of about 79 million slots, or 92 days. The control totals fall by about 110 coins at year 69. No reserve and no change to the curve are needed.

**Why the end period.** Rounding down alone also ends issuance, after about 1.2 million years, but leaves only 5,660,493 coins, or about 50 hours of lag. The lag of an arbitrary adversarial DAG is not proven here. A deliberately harsh figure, 248-block mergesets on every chain block down to the merge depth, gives about 27.8 million coins. The selected end covers it more than eight times. This is one stress scenario, not a proven maximum. The owners accept this conditional bound (25 December 2026). A proof for every valid DAG is a possible later improvement, not a condition for Mainnet activation.

**Implemented, not selected.** `SubsidySchedule::Capped69B` in the network parameters applies the rule in templates, body validation and reward verification. A subsidy wrong by one unit is rejected. `GetCoinSupply` reports the schedule's ceiling. Every existing network keeps the inherited schedule, node overrides cannot change it, and existing profile reports stay byte-identical. The rule needs a genesis at DAA score 0 and one block rate from genesis; construction refuses a block-rate transition.

**Not run.** Distributing `B(end) − B(start)` in acceptance order was not built, following the decision to keep the inherited mechanism. The nominal column of the fixture is what it would pay. Excluded reds, a multi-node network and simulated centuries were not run.
