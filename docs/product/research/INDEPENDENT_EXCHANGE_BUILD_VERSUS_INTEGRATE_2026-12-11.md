# Qaspa — independent exchange: integrate, license or build (pass 10)

**Date:** 2026-12-11. **Status:** non-normative research. Not an authorization to establish a venue, hold or move customer assets, buy liquidity, contact vendors, list coins, spend money or change protocol. An independent operator must genuinely control its organization, custody, contracts, licensing, operations and risk. Contributor status does not remove legal or operational obligations.

## 1. Software source audit

Primary GitHub repository metadata and one latest default-branch commit were queried on 11 Dec 2026. Distinguish default-branch commit date from repository push date (which can reflect other refs); archive status and license metadata are not security assurances. No installation, code audit, runtime or custody qualification performed.

| Candidate | Primary source / default-branch evidence | Scope and limitations | Disposition |
|---|---|---|---|
| OPEX | [MIT core repository](https://github.com/opexdev/core), main [c246a3c](https://github.com/opexdev/core/commit/c246a3cf6d1662a2e6048fc7a247add3a91c767e), 6 Oct 2026, not archived | Kotlin exchange core; [project site](https://opex.dev/) describes wallet/gateway/identity/matching features. Verify exact linked component revisions, licenses, maintenance, dependencies, tests and native connector capability independently. | Candidate for bounded valueless evaluation by a future operator, not production recommendation. |
| Exchange Core | [Apache-2.0 repository](https://github.com/exchange-core/exchange-core), master [400eacc](https://github.com/exchange-core/exchange-core/commit/400eacc95e322a39514efa302396a3f941328c0f), 10 Dec 2026, not archived | Matching, risk/accounting, journaling, API. Current commit disproves a blanket claim of no recent default-branch development. No inference of a supported production wallet/custody, full venue or independently verified throughput. | Component candidate only; larger integration burden. |
| Open Exchange | [Project documentation](https://openexchange.dev/docs/introduction) describes Apache-2.0 trading core and 5 Nov 2026 nightly; gateway in separate repo | Infrastructure deliberately excludes KYC, coin custody and bank integration. Nightly not proof of production readiness. Exact repository and independent maintenance/security audit not completed in this pass. | Monitor only. |
| OpenDAX | [Apache-2.0 archive](https://github.com/openware/opendax), 2-6-stable [e204b56](https://github.com/openware/opendax/commit/e204b565e6879bf5afcd3450a93e5d226262d6a6), 23 Feb 2023 | Archived; multi-service platform. Old dependencies and maintenance burden require full requalification. | Exclude as default new-production base. |
| Peatio | [MIT archive](https://github.com/openware/peatio), 2-6-stable [bafe530](https://github.com/openware/peatio/commit/bafe53030bfeaef1655154cc53b60ddaf3f74dcf), 22 Feb 2023 | Archived exchange core. | Exclude as default new-production base. |
| OpenCEX | [Apache-2.0 repository](https://github.com/Polygant/OpenCEX), master [12d7214](https://github.com/Polygant/OpenCEX/commit/12d721419cc4cf1378f43be3514cfe982a3d3515), 19 Mar 2026 | README explicitly says unmaintained; recent README update is not active security maintenance. | Exclude as default new-production base. |
| HollaEx | [Current plans](https://docs.hollaex.com/faq/exchange-plans), [pricing](https://www.hollaex.com/pricing), [coin listing](https://docs.hollaex.com/faq/coin-listing-pricing) | Current offering is vendor-hosted Cloud; 2-week free trial by approval, paid Enterprise plan and advertised 15% revenue share. Exact subscription/custom-chain quote not published in retrieved page. Historic DIY/open-source documentation is not current support evidence; former bitholla/hollaex-kit API path returned 404. Native chain requires technical feasibility/activation. Included major-market liquidity does not establish Qaspa liquidity. | Commercial alternative conditional on vendor diligence, actual terms and native support; not a self-hosted free exchange. |
| BasicSwap | [Current docs](https://docs.basicswapdex.com/), [coin integration requirements](https://docs.basicswapdex.com/docs/user-guides/integrate-coin/), [protocol overview](https://docs.basicswapdex.com/docs/about/under-the-hood/) | Beta peer-to-peer atomic swaps, no trading fee; existing adaptor signature / hash-timelock / escrow primitives have chain-specific requirements. No ordinary ML-DSA-44 Qaspa swap qualification, no approved conditional script extension, and no automatic operator revenue. | Separate future research, not drop-in DEX. |
| Bisq | [Altcoins documentation](https://bisq.wiki/altcoins/) | BTC-centric altcoin trading; restored documentation records indefinite hold on adding new altcoins. Confirm policy and supported methods directly before any proposal. | No assumed listing; not a ready independent Qaspa venue. |

A source license may permit modification, but does not establish permission for third-party trademarks, bundled dependencies, hosted services or regulated business. Do not rely on claimed throughput, feature lists, demonstration deployments or vendor marketing for accounting, custody or security guarantees.

## 2. Prioritize existing operator, not new organization

| Route | Incremental deliverable | Risk/capital boundary | Relative fit after public network qualification |
|---|---|---|---|
| Existing lawful multi-asset exchange adds native Qaspa | Native-asset dossier, tested deposit/withdrawal integration and support | Operator already handles accounting, custody and customers; confirm real capacity, contract, authorization and no listing guarantee | Highest |
| Existing swap/merchant operator adds native support | Adapter or integration support, transparent optional referrals | Quote source, market liquidity, custody/settlement and provider approval needed | High if eligible |
| Independent contributor licenses hosted white-label product | Vendor terms, native asset feasibility, operator-run business | Subscription/revenue sharing, lock-in, liquidity, legal/custody and liability still required | Medium/low |
| Independent contributor evaluates reusable exchange core | Valueless test accounting/connector integration | Larger operations, security, maintenance and licensing burden; no custody of production assets | Low until committed qualified operator and capital |
| New Qaspa-only venue from scratch | Entire product and operation | Single-pair volume concentration, customer acquisition, custody, regulatory and capital risks | Lowest |
| Native atomic-swap DEX | Separate cryptographic/settlement research | Incompatible or unproven prerequisites under approved Stage B; no protocol decisions here | Deferred |

The project can offer documentation, reproducible public fixtures and nonexclusive integration support. It should not secretly operate the independent venue, guarantee liquidity/returns, appoint a sole privileged venue, or route developer revenue via undisclosed insider arrangements. Software and trading infrastructure remain distinct businesses. A genuinely independent operator can voluntarily sponsor public development or purchase support under a disclosed contract; project revenue is zero by default.

## 3. Illustrative operator break-even

Assume $1,000,000/month eligible matched notional (each fill counted once) and 0.2% combined effective collected trading fee, no rebates. Gross fees $2,000; if a vendor takes 15% of fee revenue, $1,700 remains before all other costs. This is only an illustrative fee-sharing assumption, **not** verified HollaEx contract terms, offer or forecast. The exact subscription price, custody, liquidity, support and fee base must be confirmed.

| Total monthly fixed costs USD | Effective contribution on matched notional | Required monthly notional USD |
|---:|---:|---:|
| 2,000 | 0.20% | 1,000,000 |
| 5,000 | 0.20% | 2,500,000 |
| 5,000 | 0.17% (hypothetical 15% of 0.20% vendor share) | 2,941,176 |
| 5,000 | 0.10% | 5,000,000 |
| 15,000 | 0.10% | 15,000,000 |

Rounded to nearest dollar, not guaranteed profitable thresholds. Fixed costs exclude variable costs unless already reflected in effective contribution rate; include actual subscription, independent audit, compliance, staffing, infrastructure, insurance, taxes, reconciliation and liquidity-related costs in a real plan. Customer funds, liabilities, operator capital, inventory and fee income are separate. No fake trade volume, wash trading, concealed subsidies or invented listings. Independent market maker risk and legitimate liquidity are not replaced by a bot or matching engine.

## 4. Operator qualification boundary

Before any decision to integrate an actual venue, require evidence of:

- legal entity, jurisdiction and applicable permission, ownership/control independence, disclosed conflicts, fees, complaint and customer-fund arrangements;
- exact supported public network identity, approved PQ address/payment and recovery model; no classical signing fallback, wrapped substitution or unapproved protocol feature;
- independent controlled-network reproduction of accepted deposit, rejected wrong-network payment, withdrawal authorization, duplicate event/restart recovery, ledger reconciliation and relevant finality/reorg handling; no real customer funds in evaluation;
- custody/recovery assurance, balance/liability reconciliation, accountable withdrawal controls, maintenance/security process, incident response and independent review; a matching engine's performance benchmark does not satisfy these;
- actual cost, organic market depth, spread, uptime, repeat customers and compliant deposit/withdrawal availability; no reliance on a speculative coin price or artificial activity.

These are research acceptance criteria for a future operator evaluation, not new Qaspa release gates or instructions to implement a trading platform. See [market access](MARKET_ACCESS_AND_INDEPENDENT_TRADING_2026-12-11.md), [funding/entity boundaries](FUNDING_ACCESS_AND_ENTITY_BOUNDARIES_2026-12-11.md), [merchant economics](NATIVE_PAYMENT_ADOPTION_AND_MERCHANT_ECONOMICS_2026-12-11.md), [PQ payment contract](../../protocol/PQ_PAYMENT_V1.md) and [launch readiness](../LAUNCH_READINESS_CHECKLIST.md).

**Decision:** retain the existing strategy ranking. Active OSS maintenance improves the evidence for a future bounded operator evaluation, not evidence of customer demand or reduced custody/licensing risk. Existing multi-asset operators remain the strongest venue hypothesis; new standalone exchange and protocol-changing DEX remain low priorities for Qaspa. No software installed, operator contacted, market created or funds committed.
