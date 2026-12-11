# Qaspa market access, liquidity and independent trading

**Evidence cut-off:** 2026-12-11. **Research pass:** 3. **Status:** non-normative market/architecture analysis. Companion to [funding and PQ market](FAIR_LAUNCH_FUNDING_AND_PQ_MARKET_2026-12-11.md). No listing, affiliation, partner agreement, production funds, legal clearance, new protocol work or pool decision. Existing [launch checklist](../LAUNCH_READINESS_CHECKLIST.md), [PQ Payment v1](../../protocol/PQ_PAYMENT_V1.md), RQ-18 and root AGENTS.md remain authoritative for engineering boundaries.

## 1. Recommendation: optimize access, not speculative price

First qualify the public native chain and publish a reusable integration dossier. Then pursue one or more independent, legally eligible native-asset venues and a nonexclusive wallet swap-provider relationship. Native withdrawal and verified self-custody are essential. A bridge can extend distribution, but wrapped assets and custodial balances are not equivalent to native PQ ownership. No hidden insider allocation, wash trading, false volume, artificial price target, forced exchange routing, token sale or privileged protocol fee.

A listing is access, not funding. The operator earns its trading fees. Qaspa earns only contracted integration/support revenue, transparent app/referral fees attributable to actual eligible transactions, voluntary sponsorship, or realized proceeds from legitimately owned coins (net of costs). No claim on exchange fees exists absent a contract. Do not build a dedicated exchange for a single immature coin as the default.

## 2. Historical first-market trajectories and uncertainty

| Event | Kaspa | Quantus |
|---|---|---|
| Genesis | 2021-11-07 (also confirmed in [KuCoin 2023 listing](https://www.kucoin.com/announcement/es-es-en-kaspa-kas-gets-listed-on-kucoin)) | 2026-09-09, [project week-one report](https://www.quantus.com/blog/weekly-update-09-16-2026/) |
| Earliest identified exchange | Txbit, 2022-05-24 (+198 days), [KAS Magazine retrospective](https://kasmagazine.com/article/kaspa-turns-three), corroborated by [community timeline](https://buykas.com/en/timeline/2021-2024.html). Primary archived listing still missing. | [SafeTrade](https://support.safetrade.com/hc/en-us/articles/48787585602317-Quantus-QUANTUS-has-been-listed-on-SafeTrade), confirmed live 2026-09-19 (+10 days); exact first trade not independently verified. |
| Subsequent market | [MEXC](https://www.mexc.com/announcements/article/mexc-will-list-kaspa-kas-in-innovation-zone-10846772499993), spot opens 2022-09-27 (+324 days). | [Ourbit](https://www.ourbit.com/support/articles/17827791513826), announced spot 2026-10-14 (+35 days), withdrawal Oct 15. |
| Expansion | [KuCoin](https://www.kucoin.com/announcement/es-es-en-kaspa-kas-gets-listed-on-kucoin), 2023-05-06 (+545 days); [Kraken](https://blog.kraken.com/product/asset-listings/kas-now-available-for-trading), USD/EUR 2024-11-19 (+1,108 days). | [Project Eleven development partnership](https://www.projecteleven.com/blog/project-eleven-and-quantus-plan-strongpoint-integration-with-quantus-joining-as-a-development-partner), 2026-10-07; [wallet swap guide](https://www.quantus.com/blog/how-to-swap-qtc-quantus-wallet/), 2026-11-11 (+63 days). |

Kaspa secondary history identifies community fundraising beginning April 2022, after genesis, and a $50k fundraiser for exchange access in Aug 2022 (see companion dossier). [MEXC's 2022-09-27 campaign results](https://www.mexc.com/en-GB/announcements/article/draw-results-for-the-new-m-day-program-kaspa-kas-10920775633561) explicitly stated that the project team would provide KAS and USDT liquidity; this is evidence of the stated commitment, not proof of the amount, its source, fulfillment, or a present-day listing quote. [MEXC M-Day](https://www.mexc.com/announcements/article/mexc-new-m-day-kaspa-kas-is-launching-10818530076185) advertised a 3,570,000 KAS campaign pool. Do not infer an equivalent required campaign or trade incentives for Qaspa. Historic surviving records do not establish founder mining holdings, realized developer profit or the first 100 days' price/demand trajectory. A [community chart](https://kastool.com/) reports limited early price history and disagrees on earliest exchange; preserve uncertainty rather than manufacture a price series.

Quantus's [whitepaper](https://www.quantus.com/whitepaper/) and exchange notice establish a material difference: 27% genesis issuance, including 1% of maximum supply available for initial liquidity, versus 73% allocated to mining. At a 21m maximum supply, that 1% is 210,000 units, not an independently observed liquid market depth. Qaspa cannot assume access to such inventory under its intended fair-launch model. Quantus's first-week GPU/account counts are issuer reports, not independently audited retention data. The 2026-12-11 cut-off is only 93 elapsed days from genesis; a complete 100-day period does not yet exist.

### 2.1 Snapshot: market access is not the same as liquid or secure custody

[CoinGecko Quantus market page](https://www.coingecko.com/en/coins/quantus), retrieved 11 Dec 2026 (dynamic, source internally updated during retrieval): reported roughly $1.4m rolling 24h volume; examples from the returned market table:

| Pair / venue | Spread | +2% depth | -2% depth | Reported 24h volume |
|---|---:|---:|---:|---:|
| QTC/USDC, NEAR Intents | 0.60% | $175,746 | $175,218 | $271,308 |
| QTC/USDC, Raydium CLMM | 0.60% | $20,992 | $20,929 | $389,818 |
| QTC/USDC, Rhea | 0.60% | $20,433 | $20,371 | $236,265 |
| QTC/USDT, BigONE | 0.91% | $643 | $517 | $237,933 |

Rounded where useful. These are aggregator-reported market observations, not executed orders, independent audit, a forecast, native withdrawal proof, or additive liquidity across interconnected venues/solver routes. The reported depth for one centralized pair is small relative to its reported turnover. [SafeTrade CoinGecko profile](https://www.coingecko.com/en/exchanges/safe-trade) returned a 2/10 Trust Score at retrieval; the score is not a regulator's determination and can change. A [third-party Dec 3–6 review](https://www.quantumcrypto.dev/coins/quantus/) also reported limited CEX depth and discrepancies between wallet guide and bridge docs; treat its figures as secondary, not an independent on-chain verification.

The Quantus [Nov 11 user guide](https://www.quantus.com/blog/how-to-swap-qtc-quantus-wallet/) describes live native-wallet swaps. Its [bridge technical page](https://docs.quantus.com/deep-dives/near-integration/) still labels threshold implementation and Intents integration in development, testnet integration planned; [audit status](https://docs.quantus.com/reference/audits/) lists threshold audit in progress and certain completed audit links pending. This may be stale or reflect different routes, but the documents alone do not resolve the contradiction. No actual swap or custody test was performed in this research. Do not claim a mature PQ-secure bridge, full atomicity across independent chains, or Qaspa support from this precedent.

## 3. Venue candidate matrix (not approved counterparties)

Ratings are analyst judgments of technical/market research relevance, not safety ratings or probabilities of approval. Operator legal name, exact authorizations in user jurisdictions, deposit/withdrawal behavior, chain security policy, solvency/segregation, incident history, cost and commercial contracts must be checked before cooperation. No payment or application made.

| Venue or route | Public evidence / route | Price information | Fit / material risk |
|---|---|---|---|
| CoinEx | [Official application](https://www.coinex.com/en/apply/create), requires project/chain, distribution, issuance, source/explorer, legal/audit attachments | No quote verified | 8/10 research fit; native chain onboarding candidate; eligibility unknown. |
| MEXC | Historical native blockDAG listing (§2) | No current quote verified | 7/10; precedent, not current approval; promotions and liquidity terms require scrutiny. |
| KuCoin | Historical native listing and separate deposit/trade/withdrawal opening (§2) | No current quote verified | 7/10; later-stage option, legal/entity review. |
| Kraken | [Official single application](https://www.kraken.com/get-listed); [roadmap FAQ](https://www.kraken.com/listings) | Explicitly no listing/fast-track fee; optional marketing; liquidity and internal readiness still matter | 7/10 early, 9/10 after traction; no community application spam; no guaranteed approval. |
| SafeTrade | Recent PQ native listing (§2); [status](https://safetrade.com/status/), [fees](https://safetrade.com/Fees), [terms](https://safetrade.com/terms) | Public market fee examples 0.10% each side; no listing fee verified | 6/10 as technical precedent, **hold** commercial approval; low reported trust score, restricted markets and professional-activity attestation in terms. Do not assume general retail availability. |
| Ourbit / BigONE | Ourbit official notice; BigONE aggregator market only | No current quote verified | 5/10; additional diligence; aggregation listing does not establish native support or legal eligibility. |
| XeggeX | [Listing page](https://xeggex.com/listing) displays $5,000 and $400 pool per market; [operator channel](https://t.me/s/xeggex) reports serious incident and inability to restore prior backup | Advertised terms are not a reliable payable offer | **Exclude from active shortlist.** [CoinPaprika 11 Dec snapshot](https://coinpaprika.com/exchange/xeggex) reports insolvency warning and no rated volume. New site/announcement is not proof of recovery. No payment or contact recommended. |
| TradeOgre | [Canadian RCMP September 2025 notice](https://rcmp.ca/en/news/2025/09/rcmp-executes-record-seizure-more-56-million-dollars-cryptocurrency) states platform dismantled and seizure >C$56m, investigation ongoing | Not a candidate | **Exclude.** Historical listing is not an available venue. |
| ChangeNOW | [Asset listing](https://changenow.io/asset-listing), [partner](https://changenow.io/for-partners) | Case-specific native integration quote; separately published partner rate (§4) | 9/10 strategic fit after genuine liquidity; intermediary/refund and AML risks. |
| Changelly | [B2B](https://changelly.com/business), [API](https://docs.changelly.com/faq) | Partner extra fee; listing quote unknown | 8/10; similar, compare actual execution/refund quality and commercial terms. |
| NEAR Intents | [Chain integration](https://intents.near.org/use-cases/chain-integration); [supported chains/signing](https://docs.agentsonintents.com/resources/chain-support) | Public API fee schedule, new-chain qualification cost unknown | 9/10 research priority; **not a simple widget integration** for an unsupported strict-PQ native chain. Bridge and signer risk (§5). |
| BasicSwap / Bisq | Existing open P2P code and different trust models (§5) | BasicSwap no trading fee; Bisq protocol-specific | 6/10 research fit; not drop-in native PQ atomic swap. |

ESMA's [MiCA register](https://www.esma.europa.eu/esmas-activities/digital-finance-and-innovation/markets-crypto-assets-regulation-mica) distinguishes authorized service providers and non-compliant entities; check exact contracting entity and services, not brand name. EU authorization does not itself establish permission in Moldova or all target countries. Counsel review required for any actual referral, operator or admission-to-trading model. Do not disguise an affiliated exchange as independent or route around KYC or regional rules. The historical TradeOgre enforcement and XeggeX incident show why a cheap initial listing is not necessarily the best listing.

## 4. Monetize actual user services, not total market volume

| Model / published terms | Revenue recipient | Example with $100k eligible completed monthly volume | Caveat |
|---|---|---:|---|
| ChangeNOW [affiliate terms](https://changenow.io/terms-of-use/affiliate-program), default 0.4% | Approved partner | $400 | Crypto-to-crypto successful eligible transactions only, exclusions and possible negotiated rates; no Qaspa agreement. |
| Changelly [affiliate tools](https://changelly.com/earn/tools), default example ~0.125% exchange turnover, typical API extra fee 0.1–1% | Approved partner | $125 at 0.125%, or $200 at a hypothetical 0.2% extra fee | Different products/rules, no additive assumption; extra fee increases customer cost; referral time window and payout thresholds. |
| NEAR Intents [fee config](https://docs.agentsonintents.com/integration/distribution-channels/1click-api/fee-config), authenticated default split 50/50, normal API minimum provider share 20 bps | Wallet/distribution channel | $200 if 40 bps total app fee and 20 bps partner share | Special stablecoin/same-asset routes, auth and custom terms change rates. Network/bridge costs and spread separate. |
| Independent CEX, illustrative 10 bps maker + 10 bps taker | External operator | $200 if matched notional counted once and both fees paid | Discounts, rebates, partial fills and reported-volume convention matter. Qaspa earns $0 absent separate contract. |
| [BasicSwap](https://basicswapdex.com/faq), zero trading fee | No fee recipient | $0 | [Donations](https://basicswapdex.com/donations.html) fund maintenance; not Qaspa income. |

ChangeNOW [commission documentation](https://support.changenow.io/hc/en-us/articles/22686447453596-Integration-Commissions-fees-and-payouts) and [integration guide](https://support.changenow.io/hc/en-us/articles/20066260886556-ChangeNOW-Integration-guide) describe fees, payout minima and KYB for fiat functionality. Changelly [FAQ](https://docs.changelly.com/faq) documents AML holds, refunds and payout minimums. NEAR Intents [fees](https://docs.agentsonintents.com/resources/fees) and [API terms](https://docs.agentsonintents.com/security-compliance/terms-of-service) distinguish protocol, application and distribution charges; current special-route and contract terms must be confirmed. User consent, full quote cost, provider identity, destination network, refund responsibility, affiliate disclosures, cancellation, support escalation and self-custody withdrawal must be clear. A wallet must remain usable for normal payments without using any partner.

### 4.1 Volume sensitivity (gross monthly revenue)

| Attributable completed monthly volume | 0.125% | 0.2% | 0.4% | 0.5% |
|---:|---:|---:|---:|---:|
| $10,000 | $12.50 | $20 | $40 | $50 |
| $100,000 | $125 | $200 | $400 | $500 |
| $500,000 | $625 | $1,000 | $2,000 | $2,500 |
| $1,000,000 | $1,250 | $2,000 | $4,000 | $5,000 |
| $2,500,000 | $3,125 | $5,000 | $10,000 | $12,500 |

Example: 500 monthly swap users x two successful swaps x $100 mean notional = $100k attributable volume, yielding $400 gross at 0.4%. To cover $5k/month at that effective rate requires $1.25m completed volume; if direct cost consumes 25% of gross, break-even is $1.667m. At $100k completed volume, an assumed $300 fixed support cost leaves only $100 before other costs. A high-volume market elsewhere yields zero direct referral revenue unless the qualifying flow actually uses the channel. Do not count gross coin price appreciation, market-making inventory, user deposits, pass-through fees or fiat reserves as revenue. No real-volume estimate for Qaspa is available.

## 5. Independent trading model and PQ architecture fit

| Model | Who bears cost / receives revenue | Main trust and security boundary | Fit now / later |
|---|---|---|---|
| Independent native-asset CEX | Operator capital, licensed service, fee revenue | Operator controls wallet and internal ledger; insolvency, key loss, reorg and withdrawal suspension | Best near-term route after native readiness if diligence passes. |
| Existing provider / wallet swap aggregator | Provider handles routing and execution; app fee by agreement | Intermediaries, solver/bridge, refund and regional availability; nonexclusive route | High priority for market validation, not production integration now. |
| Independent peer-to-peer offer marketplace, no asset custody | Operator may earn lawful subscription, sponsorship, or matching fee | Payment fraud, counterparty nonperformance, dispute handling, possible regulatory perimeter | Explore feasibility; do not promise atomicity or license exemption. |
| Independent native atomic swap | Users control native assets; separate support/sponsorship/optional fee | Both chain scripts or reviewed adaptor primitive, liveness, timelocks, refund/reorg correctness | Research only; no approved Stage B/A mechanism. |
| External wrapped Qaspa on EVM/NEAR/Solana | Bridge and external liquidity providers | Native reserves, bridge signing and redemption, wrapped-chain signatures and smart contract risk | Later only after independent security/ownership review; not equivalent to native PQ. |
| New full custodial exchange for Qaspa alone | Separate operator needs liquidity, staffing, licensing and capital | All CEX risk plus one-asset market concentration | Poor near-term fit. |

### 5.1 Why BasicSwap is not a drop-in adapter

[BasicSwap integration guide](https://docs.basicswapdex.com/docs/user-guides/integrate-coin/) and [protocol descriptions](https://basicswapdex.com/docs/about/under-the-hood) use UTXO conditions, timelocks, wallet/watcher support or adaptor signatures for scriptless coins. [Bisq docs](https://bisq.wiki/trading-costs/) describe a separate BTC/BSQ fee mechanism and Bitcoin transactions for deposits/payouts; [Bisq Easy](https://bisq.wiki/wiki/bisq-easy/) relies on reputation and has no deposit or trade fee. Neither proves atomic Qaspa settlement. Bisq fee tables and FAQ differ; use qualitative funding mechanism, not an unverified precise current rate.

Qaspa candidate [PQ Payment v1](../../protocol/PQ_PAYMENT_V1.md) is strict compact ML-DSA-44, one full-message ALL mode, 1–6 inputs, 1–2 outputs, with arbitrary/script-hash/classical paths rejected in the controlled profile. Merely having inherited Kaspa script opcodes, lock_time fields or a JSON-RPC interface does not establish a spendable conditional PQ escrow. Existing classical adaptor signatures cannot be assumed to operate on ML-DSA or be PQ-secure. Generalized multisig/threshold signing, hash-lock/refund script or adaptor variants are separate crypto/consensus research, not authorized new Stage B/A scope. Review chain-bound settlement/recovery, both chain finality policies and independent cryptographic assurance before any later decision.

### 5.2 Intents: separate the user interface from native asset onboarding

[NEAR Intents bridge documentation](https://docs.agentsonintents.com/integration/bridging/overview) describes multiple bridge trust models (including proof-of-authority); [supported chain standards](https://docs.agentsonintents.com/resources/chain-support) does not show Qaspa or ML-DSA as a supported signing standard in the returned page. An existing supported-asset widget may be integrated quickly; adding a new PQ network is a different engineering and assurance scope. [Quickstart](https://docs.agentsonintents.com/integration/distribution-channels/1click-api/quickstart/introduction) says there is no testnet version of the Intents service. No mainnet trial or funds transfer is authorized. For research, request a future controlled pilot specification, provider's exact bridge/custody implementation, signer suite, reserve/redemption, audit, independent recovery, solver/liquidity access, fees, downtime and applicable service terms before commercial evaluation. No affiliation assumed.

## 6. Economics for an independent exchange operator

External contributor incentive needs to stand on its own. Illustrative, **not** a budget quote or investment recommendation: fee yield = effective collected fees divided by uniquely counted matched notional; gross revenue = eligible matched notional x fee yield. With 0.2% combined yield and $5k/$15k/$50k monthly fixed operating expense, break-even is $2.5m/$7.5m/$25m monthly notional before variable costs. A $100k monthly market yields only $200. With 0.1% net realized yield, required turnover doubles. Regulatory capital, security audits, reserves, bank/stablecoin access, insurance, asset loss and inventory are not captured by that simplified expense assumption.

A multi-network operator can spread fixed costs over existing markets, acquire users beyond Qaspa and add Qaspa when justified; a Qaspa-only venue has no such advantage. No mandatory Qaspa fee share is proposed. Better models for independent contributors: a paid integration from their own approved sponsor, transparent listing/maintenance services, opt-in support contracts, or a clearly disclosed app revenue share; keep independent control and no exclusive user access. Require explicit beneficial ownership and conflict disclosures, real economic independence, clear agreement, separate accounting and a compliant operator. Nominal separation with hidden founder control is not acceptable.

### 6.1 Initial liquidity without premine

Possible lawful sources: independently mined coins offered by miners on voluntary terms; openly purchased inventory after a genuine market exists; independently financed market makers buying/holding inventory at their own risk; disclosed voluntary community contributions for concrete integration costs. Sponsor fiat used for development is not automatically trading capital. No grants or public donations may be redirected contrary to their terms. No mining advantage, guaranteed return, developer allocation, concealed insider inventory, circular trades or arrangements to sustain a target price.

Illustrative liquidity needs are not exchange requirements: to offer $1k near-mid executable depth on each side of one pair requires at least $1k quote-side capital plus $1k marked-value base inventory (both subject to market movement and refresh/replenishment). That is a lower-bound inventory thought experiment, not assurance of sustained depth, price, volume, withdrawal ability or regulatory adequacy. Concentrated depth can disappear instantly and wrapped liquidity can share the same underlying inventory. No public venue target, approved capital or commitment exists.

## 7. Exchange readiness package (research proposal, not a new launch gate)

Reuse existing product/launch qualification, do not write a second wallet or consensus policy. Scope estimates below are tentative additional LOC after reuse, not new committed work. Prioritize docs and controlled test evidence before provider-specific adapter code.

| Integration deliverable | Acceptance evidence | Added LOC estimate | Complexity / confidence |
|---|---|---:|---:|
| Public integration dossier | Verified immutable chain/genesis and native address/amount rules; node binary provenance, fee/mass limits, finality/reorg/reward maturity, supply methodology, contacts and release policy | 200–500 docs | 4 / 7 |
| Read-only chain/payment adapter | Reuse current RPC/indexer; authoritative accepted-state events, pagination, restart and idempotency; wrong-network and reorg fixtures | 400–1,500 | 6 / 5 |
| Deposit/withdrawal qualification | Independent devnet operator; client-owned native custody, backup/restore, accepted vs pending, reconcile duplicate/timeout, mature outputs, exact signed-byte resume | 500–2,000 tests/adapter | 7 / 4 |
| Optional wallet quote UI | Clearly disclose provider, all-in cost, destination network, quote expiration/refund, minimums, service status; core wallet remains provider-independent | 400–1,500 | 6 / 4 |
| Partner settlement/reconciliation | Contracted eligible fees, independent records, no custody of customer funds in Qaspa app; auditable reconciliation and disputes | 300–1,000 | 6 / 4 |

No actual provider adapter is selected or written. Existing E2E receipts are for controlled profiles and do not qualify exchange deposits with production balances. Chain-level atomic swap/bridge engineering is deliberately unestimated until a compatible audited design exists. Do not let a commercial partner dictate consensus or bypass launch assurance.

After a public chain exists: first collect interest and validate integration terms; then controlled native deposit/withdrawal evidence and independent operator runbook; confirm mainnet asset identity, published security posture, legal permission and operational safeguards; only then consider approved low-risk live qualification. Measure real native withdrawals, completed swaps, refund/support rate, quote coverage, p50/p95 execution and net revenue. Do not advertise listing before formal venue confirmation.

## 8. Independent adoption and discovery

[CoinGecko listing guide, updated 23 Nov 2026](https://support.coingecko.com/articles/9489827481-how-to-list-a-new-cryptocurrency-on-coingecko) requires active trading on a tracked exchange and prohibits application spam. [Token rejection guide](https://support.coingecko.com/articles/5547344066-why-is-my-token-not-listed-on-coingecko) flags insufficient organic demand and liquidity; [exchange rejection guide](https://support.coingecko.com/articles/2131953804-why-is-my-exchange-not-listed-on-Coingecko) notes that OTC/P2P models are currently unsupported for exchange listings; [trust score](https://support.coingecko.com/articles/8147192550-trading-pair-trust-score) considers spread, depth and genuine activity. [CoinMarketCap methodology overview](https://coinmarketcap.com/academy/article/how-coinmarketcap-and-coingecko-validate-the-numbers-they-show-you) distinguishes liquidity and confidence. Therefore a custom listing website or unverified order board does not establish aggregator eligibility. Independent exchange must publish a reliable market API; token circulation claims must be derived from actual consensus data and disclosed methodology. No spam, paid false endorsements or trade-volume targets that incentivize fake activity.

## 9. Research ledger and stop criteria

- B: historical trajectories materially expanded; exact first-100-day Kaspa telemetry and complete 100-day Quantus series unavailable at cut-off. Preserve absence; do not infer user retention or founder profit.
- D: official intake/fee pages and examples verified for several venues; no KYC/KYB, entity or regulator-level approval, commercial quote or production chain readiness established.
- E: independent-operator economics and six architecture/trust models compared; no compatible native trustless swap protocol selected, no new roadmap gate.
- G: voluntary liquidity sources and organic adoption measurement defined; further mining cost/operator-market research remains.
- H: entity/license due diligence identified; precise Moldova/international legal treatment remains separate.
- Stop any market integration lacking native withdrawal qualification, transparent custody and fees, genuine demand, lawful venue access, conflict disclosure or a viable budget. Stop if partner fee revenue cannot plausibly cover measured maintenance/support, even if listing looks attractive.
- Next research: investor intake and actual check sizes; B2B product market/competitive positioning; sustainable mining/adoption economics; corporate/foundation legal model; consolidated 3/6/12/24-month financial roadmap. No application, trade, legal formation, market maker funding or commercial commitment.
