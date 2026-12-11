# Qaspa — native payment adoption and independent merchant economics (pass 9)

**Date:** 2026-12-11. **Status:** non-normative strategic research. No merchant, payment operator, commercial contract, payment volume, production deployment or integration is established. Public-network qualification, existing PQ payment contract, wallet recovery policy and legal review remain authoritative. No consensus or implementation expansion is approved.

## 1. Evidence: demand exists, but settlement matters

| Source | Observed fact | Implication / limitation |
|---|---|---|
| [CoinGate H1 2026 report](https://coingate.com/blog/post/crypto-payments-data-report-h1-2026), updated 5 Oct 2026 | 782,403 paid orders, +21.4% YoY, about EUR 95 average order. 75.4% settled in fiat vs 24.6% in crypto. Reported payment mix USDC 22.1%, BTC 21.0%, LTC 18%, TRX 16.5%. | Self-reported single provider, not whole-market demand. Payment-asset choice and merchant settlement choice differ. Existing stablecoins, liquidity and off-ramp capability are substantial competitive advantages. No inference of Qaspa share. |
| [CoinGate 2025 report](https://coingate.com/blog/post/crypto-payments-data-report-2025) | Reported 1,424,519 completed payments including 100,114 off-chain; about EUR 108 average payment; 15% fewer orders than 2024. | Do not extrapolate a monotonic growth curve or compare partial periods as annual totals. |
| [CoinGate pricing](https://coingate.com/pricing) | Published standard transaction fee 1%; enterprise terms custom. | Market pricing anchor, not a Qaspa quote; separate settlement, conversion and contractual costs. |
| [BTCPay Server FAQ](https://docs.btcpayserver.org/FAQ/General/) | Free open-source self-hosted noncustodial payment processing without processor fees. Hosting, network fees and support remain. | Basic invoicing competes with free software. Charge for deployment, reliability, reconciliation or support, not for protocol access. Bitcoin implementation is not automatically PQ compatible. |
| [KasperoPay merchant offering](https://www.kasperopay.com/merchant) | Merchant-facing payment links, invoices and integration workflows around Kaspa. | Comparable independent ecosystem business model. No verified revenue, active merchants, Qaspa support or partnership. |
| [KPay](https://k-pay.app/) | Markets Kaspa-native payments, POS, links and invoice management. | Comparable category, not proof of real traction or profitability. |
| [KaspaPayApp](https://www.kaspapayapp.com/) | Describes MVP/test deployment and proposed settlement options. | Do not mistake a test product for qualified mainnet/fiat support. |
| [Monero merchant documentation](https://www.getmonero.org/get-started/accepting/index.html) | Self-custody acceptance and third-party merchant integration guidance. | Native payment adoption can be independently integrated; Monero-specific wallet/view-key mechanisms are not transferable to Qaspa. |

## 2. Distinct routes and recipients

| Model | Paying party | Revenue recipient | Prerequisites / limits |
|---|---|---|---|
| Free native payment integration and open docs | Nobody by default | None | Qualified native network and wallet; adoption/public good, not cash. |
| Merchant-managed node/wallet; independent integration support | Merchant or service operator | Developer/entity contracted for support | Repeatable deployment and evidence; no merchant private keys held; no guaranteed uptime before operations qualification. |
| Optional hosted read-only invoice tracking/reconciliation | Merchant | Independent provider | Consent/data controls, reliable acceptance events, support budget, legal classification. |
| Independent multi-asset merchant gateway | Merchant | Gateway operator | Actual merchant demand, lawful scope, payment integration and economics; Qaspa receives zero absent a separate transparent agreement. |
| Optional fiat or stablecoin conversion | Merchant or payer | Qualified conversion provider; contracted referral if lawful/disclosed | Qualified market, actual quotes, counterparty and jurisdiction checks, settlement/reconciliation, fees, volatility. Do not advertise price stability or fiat settlement without this. |

No mandatory protocol fee, developer tax, private coin allocation or restriction on competing merchant integrations. Founder or project income requires an actual contract/payment and an authorized recipient, not aggregate network volume.

## 3. Unit economics (illustrations, not forecasts)

USD denominated examples assume collected eligible completed merchant volume and 0.5% realized gross operator fee. No asset-price forecast.

| Active merchants | Orders/merchant/month | Average order USD | Monthly volume USD | Gross fee USD |
|---:|---:|---:|---:|---:|
| 20 | 50 | 50 | 50000 | 250 |
| 100 | 100 | 50 | 500000 | 2500 |
| 500 | 100 | 50 | 2500000 | 12500 |
| 1000 | 200 | 50 | 10000000 | 50000 |

If fixed cost is $1,500/month and effective fee after variable costs is 0.3% of eligible volume, break-even is $500,000/month before tax and reserves. A subscription alternative of 20 merchants x $49 = $980 monthly gross; 50 x $49 = $2,450. At $1,500 fixed costs and zero variable costs it takes 31 such subscriptions, but real costs raise this threshold. A hypothetical $500 integration project with 8 h at $60/h plus $40 direct cost loses $20 before overhead. Do not add volume fees and subscriptions unless the same customer actually agrees to both.

The operator may incur hosting/node/indexer costs, payment monitoring, support, refunds/disputes, security review, legal/compliance, business taxes and exchange/settlement costs. Native-asset receipts may not convert to cash. A coin transfer from a seller to a buyer or a self-transfer is not evidence of additional economic demand. A real sale can increase transaction utility while the merchant's subsequent conversion creates sell pressure. No deterministic price effect.

## 4. Best early validation segment

Prioritize small digital-service, hosting/infrastructure and technically literate merchant candidates already comfortable with direct crypto settlement. These are hypotheses, not identified committed customers. Compare the native Qaspa workflow against BTC/LTC/stablecoins and ordinary fiat invoicing. A better PQ ownership story does not itself establish better merchant conversion, price predictability or usability.

After owner approval, interview 5–10 independent merchants/operators: actual invoice counts, accepted assets, settlement preference, charge/refund frequency, support time, integration cost, willingness to pay, and operational reasons for rejection. Do not ask for private keys, customer records or deposits. Seek two distinct repeatable problems or one accepted paid scoped support pilot before custom product implementation. Before public-network readiness, use only explicitly valueless controlled-network exercises with test data.

## 5. Integration acceptance requirements (candidate checklist, not implementation)

- Reuse the approved PQ payment format and accepted wallet/node/indexer interfaces; identify chain/genesis and reject network confusion. No classical-signature fallback, bridge, conditional script, consensus or Stage A scope extension.
- Merchant controls receiving keys and signing. Invoice receivers must be created and covered durably under the actual approved wallet backup/restore model. The currently documented 1,024-key lifetime issue must not be silently treated as infinite invoice capacity. Bound the pilot and retain recovery evidence; resolve public lifetime policy separately in existing roadmap.
- Record immutable invoice reference, requested native amount, validity window and status. Fiat display and conversion are optional distinct concepts; use a disclosed reference quote only when a reliable source exists. Do not mark payment accepted on an unconfirmed transaction alone; use authoritative acceptance state and reconcile reversals/restart.
- Explicitly cover duplicate events, partial/over/late payment, wrong amount/network, refund consent and merchant-issued refund; no automatic irreversible refund based solely on an unauthenticated request. Refunds are separate authorized payments, not a promise of reversal.
- Keep event delivery, authentication, idempotency, audit logs and reconciliation consistent across restart. Minimize stored customer data; no merchant spending secrets in service or webhooks. Validate operational limits with controlled fixtures and independent reproduction.
- Before production: public protocol/network qualification, exact wallet key-life/recovery guarantees, operator authorization, legal and custody review, actual merchant terms, realistic quote/liquidity behavior and disclosed fees. No production assets in a test acceptance exercise.

See [launch readiness](../LAUNCH_READINESS_CHECKLIST.md), [PQ payment specification](../../protocol/PQ_PAYMENT_V1.md), [current status](../STATUS.md), [commercial validation](PQ_COMMERCIAL_PRODUCT_VALIDATION_2026-12-11.md) and [market access](MARKET_ACCESS_AND_INDEPENDENT_TRADING_2026-12-11.md). The research does not replace any release criterion.

## 6. Adoption metrics and decision

Track separately consenting independent activated merchants, unique paid invoices excluding self-payments/test traffic, returning merchants, repeat customers where privacy-preserving measurement is possible, requested vs accepted payment success, late/partial payment rate, settlement/reconciliation errors, collected fees, service costs, refunds and contribution margin. Do not fabricate volume, reward churn, or count testnet events as users. Do not collect identities unnecessarily.

Merchant integration is a promising **adoption** channel alongside independent venues, not an immediate pre-mainnet fundraising replacement. Initial preference is documentation and reusable noncustodial support for an independently operated product; no dedicated new gateway code until a real operator/customer need and existing engineering gates justify it. Stop expanding if real demand does not survive competitor comparison or sustainable unit economics. Maintain an unrestricted-cash scenario of zero payment revenue. No counterparties were contacted, assets acquired, payments processed or contractual terms accepted.
