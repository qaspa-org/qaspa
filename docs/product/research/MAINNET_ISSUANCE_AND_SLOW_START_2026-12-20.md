# Mainnet issuance and launch mining

20 December 2026 · Team discussion · [D07 decision record](../DECISION_REGISTER.md#d07--monetary-parameters-and-all-reward-paths) · [Launch plan](../PRELAUNCH_IMPLEMENTATION_PLAN.md#distribution-over-decades)

**Current summary.** The owner wants to reduce the absolute number of coins earned by a large early farm before competition grows. A small initial audience makes that concern relevant even when the farm arrives on day one. The working reference remains 69 billion coins, half issued in 69 nominal years and 23-month periods. The owner currently leans toward a six-month ramp. Starting rate, duration and compensation remain undecided. No protocol or Testnet change is approved.

The [launch decisions](../OPEN_DECISIONS.md#launch-decisions-of-20-december-2026) retain a fresh Mainnet genesis with no transfer of Testnet balances. Sections 1–5 below preserve the earlier one-month analysis as a control model. Its recommendation to start at the regular rate predates this clarification.

## 0. Owner follow-up on 20 December 2026

**Absolute early issuance.** Let `M = C / (37 × 23)` be the original first-period monthly rate, approximately 81.081 million coins per nominal month. Consider a 20% to 100% linear ramp lasting `L` months, followed by equal compensation over the rest of the first 23-month period. A miner earns 60% of rewarded work during the first six months and nothing afterward in this comparison. The original rate of rewarded work and those shares are held fixed.

| Ramp length | Miner coins through month 6, millions |
|---|---:|
| No ramp | 291.892 |
| 1 month | 276.855 |
| 3 months | 242.270 |
| 6 months | 175.135 |

The ramp defers `0.4 × L × M`. Compensation then raises the original monthly rate by `0.4 × L / (23 − L)`. For six months this creates a 14.12% upward jump immediately after the ramp. It reduces early absolute earnings but makes later work more valuable. This is one compensation rule, not an approved schedule.

**Two ways to remove the jump at month 6.** Both alternatives ramp from 20% to 100% of a recalculated first-period rate over six nominal months and hold that rate until month 23.

- Normalize the first period with `k = 23 / 20.6 = 115/103`. Apply the multiplier only to its monthly rate. The original cumulative curve resumes at month 23.
- Spread compensation to year 23 with `k = (C/4) / (C/4 − 2.4M) = 4255/4207`. Multiply all twelve original period rates before year 23, including the first. Remove the multiplier at year 23 and follow the original curve thereafter. This is the proposed variant for further testing.

The following rates are coins per nominal month at the stated instant. They are not the amounts paid during the ramp.

| Checkpoint | First-period normalization | Compensation to year 23 |
|---|---:|---:|
| Multiplier | 115/103 | 4255/4207 |
| Rate at month 0, millions/month | 18.105484 | 16.401236 |
| Rate at month 6, millions/month | 90.527421 | 82.006180 |
| Rate just after month 23, millions/month | 76.813656 | 77.690065 |
| First reduction at month 23 | 15.148741% | 5.263158% |
| Issued through month 6, millions | 325.898714 | 295.222249 |
| Issued through month 23, millions | 1,864.864865 | 1,689.327312 |
| Issued by year 20 | 22.463098% of cap | 22.434153% of cap |
| Issued by year 23, billions | 17.250 | 17.250 |
| Rate reduction at year 23 | 4.081633% | 5.163673% |

Both remove the upward jump at month 6 and preserve the cap and 69-year halfway point in this idealized budget model. The first restores every original period boundary from month 23. The second changes intermediate `S(n)` values before year 23. It issues approximately 15.479565 billion by year 20, compared with 15.499537 billion originally. Its rate reduction at year 23 is `1538/29785`, including removal of the multiplier.

**A farm whose share later falls.** Suppose its share is `q` during the first six months and `r` through the rest of the first 23 years. Both variants restore the original total at year 23. Relative to the regular schedule, the miner's difference is `(q − r) × (3.6kM − 6M)`. For the proposed year-23 variant, 60% followed by 10% gives **95.632 million fewer coins**. A constant 60% share gives the same cumulative coins by year 23, with fewer received early. The effect depends on when competition grows and who receives the compensation.

**Decision boundary.** A longer ramp lowers early revenue for independent miners too. That can delay entry and prolong the concentration it is meant to limit. These scenarios assume unchanged total work progression and fixed shares within each interval. They do not model miner response, DAA timing or prices. Nominal months are not calendar 30-day intervals. Starting rate, duration, compensation, clock mapping, discrete rewards and rounding require the existing D07 review. The reference `S(n)` remains the working baseline while these variants are considered. No new decision item, release gate or implementation scope is created.

## 1. Who should have a chance to earn coins?

Qaspa aims to be money people can earn and spend across generations. Someone who hears about it in twenty years should still have a meaningful opportunity to mine. A person who goes offline for twenty years should retain control of their funds. Extending distribution by taking back dormant balances would defeat that goal. See the [ownership vision](../../../README.md#ownership-first-why-start-with-a-pq-genesis) and [fair-launch research](FAIR_LAUNCH_FUNDING_AND_PQ_MARKET_2026-12-11.md).

The aim is to limit the lasting advantage of being early while keeping mining attractive to both small operators and industrial miners. We need three different measurements.

1. **Share of the eventual supply.** How much of the ceiling can anyone earn during a period of weak competition? The issuance curve can bound this.
2. **Share of coins issued so far.** Who earned the available rewards? A miner earning 60% of every interval's subsidy receives 60% in total under any schedule. Purchases, sales, fees and pool payout rules change actual holdings.
3. **Who can direct mining.** Track independent equipment owners, hired capacity, pool payout operators and block template selection separately. More nodes or payout addresses do not demonstrate more independent miners.

A cap per address can be evaded by splitting payouts. An identity gate would require someone to decide who may participate. Neither serves the open launch goal. Give miners equal notice, reproducible software, published genesis inputs, mining instructions and time to rehearse. Keep the [existing solo-first test sequence](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md) separate from the eventual choice of Mainnet pool support.

## 2. Why these numbers and this curve?

**69 billion** is a memorable denomination. Changing a 28-billion cap to 69 billion with the same normalized curve changes unit counts, leaving every percentage below unchanged. The distribution choice lies in the timing. Retaining eight decimal places also makes the numerical limits worth checking before implementation.

**69 years** sets the halfway point. **23 months** divides it into exactly 36 equal periods. That gives a visible reduction roughly every two years, with a smaller first cut than a halving. Annual changes are more frequent. Four-year events create longer gaps. Public attention is a possible side effect and we have no evidence that this cadence increases demand or participation. The figures express a product preference, with no claim of a unique mathematical optimum.

Let C = 69,000,000,000 and n count completed periods. The model excludes fees. At a boundary the cumulative subsidy S and the amount B in the next period are

```text
S(n) = C × n / (n + 36)
B(n) = S(n+1) − S(n) = 36 × C / ((n + 36) × (n + 37))
```

Between boundaries, distribute that period's budget uniformly. For t nominal years set x = 12t/23 and n = floor(x). Cumulative issuance is S(n) + (x − n) × B(n). This interpolation matters for years such as 20 and 100.

The first 23 months issue C/37, about 1.865 billion. The next period pays 36/38 of the first rate, a **5.26% reduction**. Later percentage cuts get smaller. At the first boundary the rate falls once, with no recurring annual halving.

For example, someone earning 60% of the subsidy throughout the first 23 months would earn 60% of all coins issued by then, or **1.62% of the eventual cap**. Both figures describe the same outcome. The second measures how much future issuance remains open to others.

| Years since genesis | Issued, billions | Issued | Still available for mining |
|---:|---:|---:|---:|
| 1 | 0.973 | 1.41% | 98.59% |
| 20 | 15.500 | 22.46% | 77.54% |
| 23 | 17.250 | 25% | 75% |
| 46 | 27.600 | 40% | 60% |
| 69 | 34.500 | 50% | 50% |
| 100 | 40.828 | 59.17% | 40.83% |
| 138 | 46.000 | 66.67% | 33.33% |
| 207 | 51.750 | 75% | 25% |

The continuous budget approaches the ceiling indefinitely. Integer rewards eventually need an explicit rule for fractions and any residual. A fixed cap also rules out an unconditional positive reward forever. Future fees and coin value remain unknown.

### What the alternatives buy

For comparison, normalize every curve to the same cap. These are arithmetic examples, with no price, fees, miner response or difficulty dynamics. Fractions in the table are **already issued**. The four-year example follows the [earlier idealized comparison](../PRELAUNCH_IMPLEMENTATION_PLAN.md#distribution-over-decades). The other controls use t/(t+h) or 1 − 2^(−t/h) with t and h in years.

| Curve | Year 20 | Year 69 | Year 138 | Reason to consider it |
|---|---:|---:|---:|---|
| Four-year steps, each rate halved | 96.88% | >99.99% | >99.99% | Large early rewards, familiar events, little remaining issuance for late participants. |
| Smooth hyperbola, halfway in 34 years | 37.04% | 66.99% | 80.23% | More early funding for miners at the cost of earlier concentration exposure. |
| Exponential, halfway in 32 years | 35.16% | 77.57% | 94.97% | Simple proportional decay. The distant subsidy shrinks faster. |
| Exponential, halfway in 69 years | 18.20% | 50% | 75% | Even less early issuance, with a smaller budget for the first miners. |
| **Selected 23-month steps** | **22.46%** | **50%** | **66.67%** | More first-decade funding than the matched exponential, more still to mine after year 69. |

The matched exponential is the strongest objection if the only objective is to minimize early issuance. The selected compromise keeps more initial subsidy while reserving a longer tail. At the same price, fees, costs and share of work, fewer coins per day mean less income. We cannot predict the number of independent miners from a curve. Compare the [miner economics study](MINER_AND_USER_ADOPTION_ECONOMICS_2026-12-11.md).

## 3. What happened elsewhere?

| Source | What the source establishes | What carries over to Qaspa |
|---|---|---|
| [Zcash launch explanation](https://zodl.com/slow-start-and-mining-ecosystem/) and [initial subsidy code](https://github.com/zcash/zcash/blob/v1.0.0/src/main.cpp#L1247-L1261) | A linear rise over 20,000 blocks, about 34 days, reduced scheduled gross issuance from 250,000 to 125,000 ZEC. The first halving interval was extended by 10,000 blocks. The team sought to limit the impact of early software failures. | A month has precedent as a loss limit. The design also required explicit compensation. The source does not measure concentration of independent miners. |
| [Zclassic launch announcement](https://bitcointalk.org/index.php?topic=1671982.0) | The fork announced 12.5 ZCL per block from launch and removed the founders' share as well as the ramp. | A closely related implementation chose immediate full rewards. Multiple changes prevent a causal comparison of distribution. |
| [Dash Core's retrospective](https://dashpay.atlassian.net/wiki/spaces/OC/pages/19759164/Dash%2BInstamine%2BIssue%2BClarification) | The team reports about 1.99 million coins in 34 hours and attributes the burst to low initial difficulty and faulty reward adjustment. | Check the actual pace of rewarded work and issuance during the first hours. A lower scheduled rate alone cannot correct a broken difficulty or subsidy calculation. |
| [Grin launch notice](https://forum.grin.mw/t/floonet-release-and-upcoming-mainnet/1493) | The team announced high initial difficulty and accepted that the first blocks could take hours. This is a stated plan. | Setting the initial difficulty too high can stall a small launch. Rehearse both low and high participation before choosing it. |

These sources document designs and one incident. None establishes an optimal ramp duration or shows that a month reduced the share owned by large miners. [RQ-18](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md#fair-launch-and-initial-distribution-case-studies) contains the earlier launch review and source limitations.

## 4. The first month under the Qaspa model

Assume a 365-day year for this illustration, so one nominal month T is 365/12 days. The normal month's budget M = C/(37 × 23) ≈ 81.081 million coins. Day seven means seven complete days. No calendar, DAA conversion or block rounding is implied.

For an initial fraction a of the normal rate and elapsed fraction u = days/T, the rate rises linearly from a to 1. The cumulative first-month amount is

```text
E(u) = M × [a × u + (1 − a) × u² / 2],   0 ≤ u ≤ 1
```

| Initial rate | Issued through day 7, millions | Month total, millions | Month as share of cap | Deferred, millions |
|---|---:|---:|---:|---:|
| 100% throughout | 18.660 | 81.081 | 0.1175% | 0 |
| 20% rising to 100% | 5.450 | 48.649 | 0.0705% | 32.432 |
| Zero rising to 100% | 2.147 | 40.541 | 0.0588% | 40.541 |

A 20% start shifts 0.0470% of the ceiling out of the first month. That is small over centuries and large for the miners paying for power during launch. A zero start leaves the weakest initial incentive. Neither 20% nor one month is empirically calibrated.

### The time of entry can reverse the conclusion

Consider one miner who earns 60% of rewarded work while present and zero outside that interval. Hold the rate of network work fixed for comparison. Each cell gives that miner's subsidy in millions and its share of **everything issued by month-end**. The columns are separate scenarios.

| Starting rate | Active only for the first 7 days | Joins after 7 days and stays | Active all month |
|---|---:|---:|---:|
| Regular | 11.196 · 13.81% | 37.453 · 46.19% | 48.649 · 60% |
| From 20% | 3.270 · 6.72% | 25.919 · 53.28% | 29.189 · 60% |
| From zero | 1.288 · 3.18% | 23.036 · 56.82% | 24.324 · 60% |

To reproduce the first two columns use 0.6 × E(7/T) and 0.6 × [E(1) − E(7/T)]. Divide each by E(1) for its percentage. The first week loses the most weight under a ramp. If small miners arrive first and a large operation arrives in week two, the large operation earns fewer coins during that month yet a **larger share** of what exists. A participant present throughout retains the same share.

For a given duration of dominance anywhere in the first month, a constant rate gives each window of that length the same budget. A rising rate makes the last window the most valuable. Extending the ramp to 90 or 180 days extends the period of lower initial income without knowing who will enter when.

### Where do deferred coins go?

One possible rule spreads the gap evenly over months 2–23. The normal rate in those months rises by (1 − a)/44, or **1.8182%** after a 20% start and **2.2727%** after a zero start. This restores the original first-period total and all subsequent boundaries. It introduces another rate change, rounding cases and a reason to delay entry. Simply delaying the whole schedule would move the 69-year midpoint.

A miner joining after day seven and earning 60% through month 23 would then receive 0.6 × [C/37 − E(7/T)]. At the regular rate that is **1,107.723 million**. With a 20% start it becomes **1,115.649 million**, or **7.926 million more**. A miner who only arrives in month four would also benefit from the higher catch-up rate. Compensation is an illustration for comparison and remains open.

## 5. Earlier decision criteria retained for comparison

**Keep the regular start** if independent operators can join on comparable terms and the first hours behave as expected. It avoids a special launch rule and pays the regular rate while the network most needs participants.

**Reconsider one month from 20%** if repeated rehearsals show a short window in which only a few operators can mine, credible independent capacity is about to come online, and the lower initial income would still attract enough of it. Compare the first day, first week, full month and first period under both schedules. Check the result when early operators leave, when they stay and when large operators join late.

**Delay a monetary launch** if miners cannot join independently, starting difficulty is unreliable or rewards cannot be reconciled. A ramp cannot fix those failures. Choosing the date and approving parameters remain separate owner decisions.

Suggested evidence for the existing [readiness review](../LAUNCH_READINESS_CHECKLIST.md) and D07 discussion follows.

- Rehearse with lower and higher initial capacity, sudden arrivals and departures, interruptions and restarts. Record elapsed time, DAA progression, accepted work, actual minted amounts, maturity, spends and reorganizations. Check whether the budget holds when blocks arrive early.
- Separate payout concentration, template authority, physical ownership and rented capacity. Record what cannot be verified. Compare the income of small and large operators under the same fee, electricity and price assumptions. Verify that a lower rate would still encourage independent participation.
- Specify time boundaries, smallest-unit rounding and residuals. Independently sum rewards across accepted BlockDAG paths, including exclusions and fees. Review the [subsidy calculation](../../../consensus/src/processes/coinbase.rs#L243) and [accounting notes](../details/CHAIN_ACCOUNTING.md) before implementation.
- With [eight decimals](../../../consensus/core/src/constants.rs#L14-L25), 69 billion coins equal 6.9 × 10¹⁸ units. That fits a signed 64-bit total, but intermediate products such as C × n in those units can overflow. The inherited 29-billion limit applies to [outputs and their sum](../../../consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs#L164-L174) and [input totals](../../../consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs#L113). Decide on transaction limits separately from the aggregate cap.

**Questions for the team.** Do we expect the concentrated period to end within a week, or do we expect large miners to arrive later and stay? Which matters more in that case, the number of coins earned in the first week or the participant's share after the first 23 months? What observation from Testnet would change our answer?
