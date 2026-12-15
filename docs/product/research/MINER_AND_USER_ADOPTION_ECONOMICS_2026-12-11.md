# Qaspa miner and user adoption economics — research pass 6

**Evidence date:** 2026-12-11. **Research only:** no PoW, emission, pool, mining subsidy, privileged distribution, public launch or implementation decision. Existing [RQ-18](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md), [RQ-19](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md), [MVP](../QASPA_MVP.md) and [Decision Register](../DECISION_REGISTER.md) govern technical choices. Solo-first Stage B is retained; public-mainnet pool architecture is not selected. This report adds business/customer evidence, not attack simulations or operational attack instructions.

## 1. What miners buy, and what Qaspa actually earns

Miners exchange power, hardware lifetime and operational effort for uncertain rewards, not a guaranteed yield. A compatible ASIC owner has an alternative use for hardware, so evaluate opportunity cost as well as electric expense. Native rewards pay miners; they do not automatically finance maintainers. More hashrate is not the same thing as independent ownership, merchant usage, liquid trading or cash revenue.

Relevant comparable primary evidence:

- [Kaspa history](https://www.kaspa.org/lore): November 2021 fair launch without premine, insider allocation or presale. Today's compatible ASIC ecosystem is unlike the early Kaspa launch. Do not extrapolate early distribution.
- [Quantus week-one report, 16 Sep 2026](https://www.quantus.com/blog/weekly-update-09-16-2026/): team reports 7,000+ GPUs at launch on 9 Sep, 2,371 mobile-wallet DAU on launch day, 3,546 accounts in first-week summary, 11,645 transparent transfers and separate private payouts. GPUs, accounts, transfers and wallet DAU are different units; self-reported, not audited unique humans or independent operators. Its PoW/hardware and genesis distribution differ from Qaspa. See [market access comparison](MARKET_ACCESS_AND_INDEPENDENT_TRADING_2026-12-11.md). Do not treat estimated rental expenditure in that report as verified mining costs.
- [Bitmain KS5 Pro manufacturer specifications](https://support.bitmain.com/hc/en-us/articles/29937567040153-KS5-Pro-Specifications): typical 21 TH/s, 3,150 W on wall at 25 C, 150 J/TH; actual hash and power tolerances, site constraints. Rated KAS support does not prove Qaspa firmware/bridge compatibility. This is a known hardware example, not a current purchase quotation.
- [MiningPoolStats KAS](https://miningpoolstats.stream/kaspa), retrieved 11 Dec, page observation explicitly dated 9 Dec 2026, listed 38 pools and top two at 30.0% and 28.2% of known hashrate. Snapshot includes different estimation methods and changing pool data. Top-two aggregate 58.2% of *known* hashrate in that observation is a concentration signal, not common ownership, permanent control or evidence of malicious conduct. Do not use it as an attack threshold or Qaspa security forecast.

## 2. Miner cost model and uncertainty

For one ASIC with power draw W watts, active hours H, electricity tariff E in USD/kWh, site-energy multiplier M and operating hours consistent with measured utilization:

electricity cost = W / 1000 × H × E × M.

KS5 Pro example: 3.15 kW × 24 h = 75.6 kWh/day; 2,268 kWh over 30 days at constant rated draw and 100% uptime. The following illustration uses M=1, no purchase price, no extra site overhead:

| Power rate USD/kWh | USD/day | USD/30d | Electricity-only USD per TH/s per day |
|---:|---:|---:|---:|
| 0.04 | 3.024 | 90.72 | 0.144 |
| 0.07 | 5.292 | 158.76 | 0.252 |
| 0.10 | 7.56 | 226.80 | 0.360 |
| 0.15 | 11.34 | 340.20 | 0.540 |

At $0.07/kWh and illustrative site multiplier 1.10, electricity/site energy becomes $5.8212/day or $174.636/30d. Add downtime, depreciation, financing, repair, site rent and applicable taxes rather than equating gross reward with profit. No current device acquisition price assumed. Real prices, shipping, power, tariffs, firmware, performance and warranty require independent verification.

Expected miner gross receipts = realized reward attributable to miner × executable realized net coin sale price (where actually sold). Net operating margin deducts electricity, site costs, pool charges, realized slippage, operational costs and other obligations. For pool credits, avoid deducting fees twice. Actual BlockDAG reward attribution and issuance must use qualified blue/red/non-DAA and maturity semantics rather than a naive block-count model. The nominal emission table does not independently prove actual aggregate issuance. A hypothetical market price times nominal block reward is not a forecast.

For a switch from another coin, compare expected risk-adjusted net income on both paths and actual ability to realize rewards. Include the downside of no executable market: cash receipts zero, power/operations remain payable, inventory may become worthless. No guaranteed returns or purchase/mining recommendation.

## 3. Pool and third-party mining operator economics

Public fee examples:

- [2Miners KAS PPLNS](https://2miners.com/kas-mining-pool): 1.0% advertised fee; separate [solo page](https://2miners.com/solo-kas-mining-pool) advertises 1.5%. Public minimum payout and payout cadence are provider rules, not consensus.
- [ViaBTC official 5 Nov 2026 explanation](https://www.viabtc.com/en/blog/Mining-evaluating-kaspa-mining-pool-fees-what-low-fees-actually-means-1057): 2% PPLNS on combined reward/fee components; PPS+ 4% on block-reward component and 2% on transaction-fee component. Higher PPS-type fees can compensate operator risk and working capital. Do not treat percentages as interchangeable.
- MiningPoolStats 9 Dec observation includes f2pool, ViaBTC, K1Pool, 2Miners, HeroMiners and smaller operators. These are evidence of an existing ecosystem and potential operator interview categories, not endorsements, verified support for Qaspa, or permission to contact.

With a hypothetical pool retaining 1% of gross realized reward value, before operator costs:

| Gross rewards routed through pool / month | Gross operator fee / month |
|---:|---:|
| $10,000 | $100 |
| $50,000 | $500 |
| $100,000 | $1,000 |
| $500,000 | $5,000 |
| $1,000,000 | $10,000 |

If monthly operating costs are $300, $1,000 or $3,000, break-even reward throughput is respectively $30,000, $100,000 or $300,000 at 1% before extra working capital, payout losses, taxes, staff and volatility. These operating-cost levels are arbitrary sensitivity scenarios, not infrastructure quotations. If reward value is illiquid, the nominal fee may be uncollectable in cash. A solo service differs from pooled accounting; avoid assuming same payouts and expenses.

This supports a later independent multichain pool more strongly than a dedicated Qaspa-only commercial pool at genesis. Operator earns operator fees; project revenue is zero absent a distinct, voluntary and disclosed commercial agreement or sponsorship. Qaspa should not adopt compulsory fees or make a pool selected operator the gatekeeper of software releases. The existing solo-first milestone is not replaced.

Potential independent services: compatible pool adapter support (when selected and qualified), node diagnostics, transparent reward-reconciliation tooling, firmware integration assistance, read-only observability and independent hosting. Prefer existing code and documented interfaces. PPS-like reserves/custody and payouts require separate risk and compliance assessment; do not implement or offer in this research.

## 4. Adoption strategy: usage, not manufactured volume

Different cohorts have different reasons to stay:

| Cohort | Actual user problem | Acquisition experiment | Retention / acceptance evidence |
|---|---|---|---|
| Miners | Know miner compatibility, valid reward path, status, realized operating cost | Reproducible controlled-network miner kit; open public instructions and equal access; documented tested devices | Independent repeat operation, valid PQ reward and spend, successful backup/recovery, support cost |
| Node operators | Maintain their own verifiable ledger without privileged service | Reproducible build, node setup and observability guide; public identity and network checks when qualified | Nodes maintained independently across providers/networks; successful resync and reorg recovery |
| Wallet users | Own native PQ assets and recover/spend without relying on exchange custody | Self-custody walkthrough using valueless controlled-network assets before public launch | First independent recovery and send/receive; voluntary 7/30-day repeat use; no sensitive key collection |
| PQ engineers and academic researchers | Reproducible integration benchmarks, signing and recovery evidence | Publish pinned fixture corpus, comparative results and reproducible scripts; invite opt-in feedback | Independent reproduction, issue quality, external patches or evaluation reports |
| Wallet/custody/infra providers | Add safe native support or evaluate migration | B2B problem interviews and bounded technical integration package | Paid or explicitly scoped evaluation; acceptance receipt, maintenance demand |
| Traders and service users | Real withdrawal/deposit access, fair execution and liquidity | Independently operated and lawful native venues after readiness; disclose venue risk | Successful deposits and native withdrawals, actual independent counterparties, repeat legitimate usage |
| Merchants | Predictable settlement, receipt verification and recovery | Only after market and technical qualification: small independently requested integration pilot | Repeat real invoices, correct finality/refund handling, realized service cost |

Testnet assets have no promised cash value, token award, future redemption or guaranteed mainnet allocation. No speculative “airdrop farming” or promise of rewards. Do not use fake accounts, referral pyramids, wash trades, concealed paid shilling or a volume-target market maker. Promotions should identify sponsor relationships, be truthful about risks, and respect local rules.

## 5. Metrics that cannot be substituted for each other

Publish evidence in a privacy-preserving, consent-respecting way; avoid key material, unnecessary personal data or tracking cross-chain ownership. Set targets after baseline measurements.

- Acquisition: visitors to published docs, opt-in downloads, independent reproducible start completion; distinguish downloads from distinct persons.
- Activation: first independently confirmed test spend, miner's first valid reward, first operator-run recovery/reconciliation.
- Retention: repeated voluntary activity over 7/30 days; wallet/address counts are not unique people. Exclude internal fixtures, automation, faucet loops and known test activity from adoption estimates.
- Decentralization: known pool/operator concentration, network/hosting diversity, template control and public participation. Unknown ultimate owner concentration must remain unknown. Follow RQ-18/19.
- Economics: measured direct support time, realized operator revenue, separately contracted project revenue, grant receipts/restrictions, net cash flow. Trading volume and coin price are not revenue.
- Market readiness: truthful identity/contract, real deposits and withdrawals, independently observed liquidity, spreads and withdrawal interruptions. No promises of volume or return.
- Reliability: failed first-use steps, wallet restore success, reward maturity/reorg accounting, user-reported incidents, reproducible failure cases. Controlled tests are not proof of production.

Before public launch, focus on independent third-party reproduction of existing bounded evidence. No private privileged mining or artificial scarcity to create a marketing narrative. If public launch gates are not satisfied, adoption work remains documentation, controlled tests and research.

## 6. Lean experiment sequence, not approved spend or backlog

1. Publish accurate ownership-first PQ story with caveats; build a read-only evidence index rather than promising absolute quantum immunity.
2. Verify existing miner families / bridge / wallet evidence and a generic independent-operator readiness guide, without adding code under this report.
3. Collect opt-in feedback from small and large independent operators; learn their actual setup time, opportunity cost, required payout format and rejection reasons. No outreach made here.
4. Prioritize usability/documentation improvements against recurring friction; implementation only under existing approved packages or a separate owner decision.
5. If B2B product validation reveals a paying operator, scope a fixed-price interoperability/diagnostic support engagement before custom build. Keep it independent of token distribution or mainnet timing.
6. After production gates and legal review, independent providers decide whether they will support native markets and services. No promise of listing, hashpower or payment.

Stop paid acquisition if measured support cost exceeds validated contribution or revenue, if users only participate for speculative rewards, or if independence deteriorates. Do not use concentrated mining as a substitute for community adoption. A small self-sustaining technical community with verifiable usage can be more valuable than an advertised number of accounts.

## 7. Decision boundary and evidence gaps

No current Qaspa executable coin market, independently verified miner demand, ASIC profitability, pool partner, public launch permission or fee arrangement is established by this research. Cost/fee tables are arithmetic, not quotations or profit expectations. Actual pool/payout and network decisions remain in existing RQ-18/19 and D07/D17/D18. Further work: consolidate funding and independent service/product paths into a scenario-based operating plan; establish evidence-first research and financial acceptance checks. No mining purchases, funds movement, trades, new pool deployment, provider outreach or changes to accepted launch protocol.
