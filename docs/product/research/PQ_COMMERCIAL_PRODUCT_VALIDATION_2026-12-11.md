# Qaspa commercial PQ products: reuse-first buyer validation

**Cut-off:** 2026-12-11; initial product-market validation research (pass 4). Companion to [funding dossier](FAIR_LAUNCH_FUNDING_AND_PQ_MARKET_2026-12-11.md) and [market access dossier](MARKET_ACCESS_AND_INDEPENDENT_TRADING_2026-12-11.md). No approved product implementation, entity, commercial offer, solicitation, price, funding or partnership. No change to Stage B → A or protocol decisions. No interviews or customer contracts have been conducted. Price and effort estimates below are experiments, not quotations or expected revenue.

## 1. Market thesis and negative evidence

Qaspa's differentiator is not merely having an implementation of ML-DSA. OpenSSL, RustCrypto, Open Quantum Safe and other established ecosystems already offer implementations; [Cloudflare's compatibility matrix](https://developers.cloudflare.com/ssl/post-quantum-cryptography/pqc-support/) and [liboqs](https://openquantumsafe.org/liboqs/) illustrate breadth. OQS explicitly [states its research/prototyping boundary](https://openquantumsafe.org/liboqs/security.html). Do not market another raw signature API as proprietary, independently audited, NIST-certified or a defensible moat. Do not infer the value of inherited open-source code from its size.

A narrower possible wedge is independent, reproducible **PQ digital-asset transaction interoperability, lifecycle and recovery qualification**. This matches existing skills and artifacts: signing semantics, chain/domain separation, fee/resource constraints, safe recovery, exact acceptance/reconciliation and real wallet→node→services E2E. [NIST NCCoE PQ migration](https://www.nccoe.nist.gov/applied-cryptography/migration-to-pqc) has distinct visibility/risk management and interoperability/benchmarking workstreams. These are evidence of technical needs, not a promise of funding or a buyer relationship. The current Qaspa controlled-profile evidence is useful for research, not production custody or a claim of whole-chain PQ security.

### 1.1 Competitive map and actual public price anchors

| Existing product | Public scope/price (retrieved Dec 11) | Implication |
|---|---|---|
| [OpenSSL commercial support](https://www.openssl-corporation.org/post-quantum.html) | Open PQ primitives, extended support via contracts | Free implementation + paid reliability/support is a precedent; no generic ML-DSA moat. |
| [OQS](https://openquantumsafe.org/liboqs/) | Open-source PQ APIs, wrappers, test and benchmarks | Do not rebuild general benchmark library. Differentiate at transaction/recovery integration. |
| [PQShield](https://pqshield.com/) | Embedded/system-level software and hardware PQ IP, no public price on returned page | Different engineering scale and assurance; do not compete in HSM/ASIC IP now. |
| [Q.security](https://www.q.security/platform) | Corporate cryptographic inventory, risk, remediation, governance; no public price verified | Avoid another generic enterprise inventory/dashboard product. |
| [Project Eleven Strongpoint](https://www.projecteleven.com/blog/project-eleven-launches-strongpoint-for-post-quantum-custody-with-zcash-foundation-as-initial-development-partner) | Institutional custody control layer; initial development partner Zcash Foundation | Possible complement via independent chain integration/test package. Commercial consideration unknown. |
| [Project Eleven / Quantus](https://www.projecteleven.com/blog/project-eleven-and-quantus-plan-strongpoint-integration-with-quantus-joining-as-a-development-partner) | Network support targeted Q1 2027, announced Oct 7 2026; still prospective | Direct precedent for PQ-native network partnership. Not proof of a released integration, payment or Qaspa eligibility. |
| [Project Eleven / Relm](https://www.projecteleven.com/blog/project-eleven-and-relm-insurance-partner-to-explore-quantum-risk-in-digital-asset-insurance) | Exploring security controls as insurance underwriting inputs | Evidence of demand exploration for controls; no insurer acceptance, policy or premium savings. |
| [DFNS pricing](https://dfns.co/pricing) | $800/$8k/$35k annually for starter/basic/pro; custom enterprise; wallet usage and SLA differentiate | Customers buy wallet infrastructure and operations, not only cryptography. Not a directly comparable Qaspa price. |
| [Fireblocks pricing](https://www.fireblocks.com/pricing) | Essentials $999/month up to six months; custom from $36k/year | High-value customer category with much higher assurance and integrations than Qaspa has. No near-term feature parity claim. |
| [Chainstack pricing](https://chainstack.com/pricing/?tab=add-ons) | Monthly Growth $49, Pro $199, Business $499, Enterprise $990; free tier | Generic RPC is a crowded, commoditizing market; single-chain product needs actual demand and differentiation. |
| [GetBlock pricing](https://getblock.io/pricing-new/) | Retrieved starter display $39/month with $10/month saving; billing-toggle state matters | Illustrative discounted price, not universally applicable monthly rate. Do not compare different CU/RU/RPS plans as equal. |

Price anchors are vendors' offers at retrieval, not independent evidence of sales, margins or willingness to buy a Qaspa product. Customer segments and use cases are hypotheses. Partnering with a funded company may be more rational than recreating its whole platform; competing portfolio conflicts can still block collaboration.

## 2. Source inventory and limits

| Reusable current component | Source | Commercial evidence boundary |
|---|---|---|
| PQ payment suite | [Candidate spec](../../protocol/PQ_PAYMENT_V1.md), controlled-profile compact ML-DSA-44 and full-message ALL | Chain-specific candidate, not universal wallet format, public protocol freeze or validated module. |
| Cryptographic interoperability | [Assurance checks](CRYPTO_ASSURANCE_CHECKS_2026-12-09.md): exact reference checks and 70 selected NIST vector cases | Independent reference implementation functional evidence, not independent audit, FIPS 140-3 certification, side-channel assurance or generic NIST validation. |
| Rust and C binding | [ML-DSA manifest](../../../crypto/mldsa/Cargo.toml), [FFI manifest](../../../crypto/mldsa-ffi/Cargo.toml) | Current manifests have inherited package names/metadata; packaging and portability require review; FFI existence does not certify ABI/secret custody. |
| Wallet recovery and spend lifecycle | [Wallet execution](../execution/WALLET.md), [research index](README.md) retained H3→H4→H5 same-source evidence | Controlled test assets, not cross-network production recovery or seed portability. Existing random covered key batches differ from many deterministic HD wallets. |
| RPC and read-only services | [Service overview](../../../services/README.md), [monorepo](../../monorepo.md) | Reusable source and test paths; no public uptime, multitenant isolation or production SLA established. |
| Network pilot | [Status](../STATUS.md), [release checklist](../LAUNCH_READINESS_CHECKLIST.md) | Controlled software qualification only; independent public identity, infrastructure and release gates remain. |
| Licensing | [Apache root license](../../../LICENSE), [monorepo provenance](../../monorepo.md#source-preservation-and-provenance) | Component/dependency licenses differ (notably GPL indexer); paid support/hosting and independent new code are possible in principle; legal review for distributions, notices, modifications, trademarks and IP ownership. No exclusive sale of rights to shared Apache-licensed code. |

## 3. Ranked experiments: sell outcomes rather than a second blockchain

Scoring 1–10 is heuristic (10 = higher demand potential, stronger reuse, larger confidence; complexity 10 = hardest). LOC estimates are **additional** implementation/test/doc changes after reuse, excluding external audits/integration timelines. They are not implementation assignments, and only relevant after owner decision and demand proof. No new protocol/backlog ID.

| Candidate | Actual buyer problem / paid outcome | Demand / reuse / complexity / confidence | Added LOC | Proposed pricing test (USD) |
|---|---|---|---:|---:|
| A. PQ transaction compatibility & recovery kit | Wallet/custody/L1 team needs repeatable cross-implementation results, recovery and resource accounting before shipping | 9 / 9 / 5 / 7 | 500–1,800 | $3–8k fixed pilot; $300–1k/month maintenance hypothesis |
| B. Fixed-scope PQ migration assessment | Protocol team needs inventory of signature paths, compatibility, exposure/recovery limitations and options, not vague fear-based report | 8 / 8 / 5 / 6 | 200–800 docs/tools | $5–15k project |
| C. External network/custody adapter | Custody or wallet vendor needs support for a PQ network or payment scheme without a second wallet implementation | 9 / 8 / 7 / 5 | 600–2,500 per adapter | $8–25k scoped engineering plus support |
| D. Reproducible PQ transaction benchmark / data | Labs, standards teams, protocols need independently repeatable full-path size/latency/storage and resource results | 8 / 9 / 5 / 7 | 300–1,500 | $3–10k commissioned run or funded open deliverable |
| E. Managed read-only Qaspa node/API/indexer | Developers and payment providers need durable accepted-state API, monitoring, updates, history | 7 / 9 / 5 / 5 | 500–1,800 | $29–99/month shared, $199–499 dedicated pilot; after usage validation |
| F. Noncustodial merchant SDK | Business wants native invoice/payment status without custody | 6 / 7 / 6 / 4 | 700–2,500 | $19–99/month or fixed integration, after real payment demand |
| G. Customer-owned PQ signing SDK and support | Integrators need locally operated transaction signing/recovery integration | 7 / 7 / 7 / 4 | 800–3,000 | $5–20k integration / $500–2k monthly support hypothesis |
| H. PQ notarization or signed artifact service | Enterprises need durable independent verification of signed records | 5 / 4 / 7 / 3 | Not estimated until separate use case/protocol fit | No build or price assumption |
| I. Enterprise custody/HSM or generic cryptographic discovery | Customers need complete security governance and key controls | 8 / 3 / 10 / 3 | Not estimated | Partner rather than build; regulated/security assurance and capital far beyond current scope |
| J. White-label private PQ chain | Organization requests independent controlled chain deployment | 5 / 6 / 8 / 3 | Scope-dependent, no estimate | Only quote after paid discovery; no private-ledger diversion |

A–D can have value before native listing. E–G depend on real demand, qualified deployment and security boundaries. H–J are discovery only. Avoid splitting near-identical test tools into multiple products or charging two sponsors for the same deliverable. Do not describe A or B as independent audit when Qaspa is the author or has a conflict; for independent assurance engage qualified external reviewer.

### 3.1 Minimum paid pilot (preferred research hypothesis A)

One client, one supported payment/signature profile, one controlled environment, two implementation/reference paths, public or client-approved synthetic fixture data. Explicit outputs:

- compatibility manifest and versioned fixture pack, candidate scheme/transaction context and authoritative references;
- positive/negative interoperability checks and measured signed transaction overhead;
- loss/restart/restore/reconciliation scenario results where supported by the client's protocol, with non-universal recovery limitations;
- reproducible runbook, versioned evidence bundle, scope and known unknowns; independent review optional and separately budgeted;
- no customer secrets sent to a managed Qaspa service; customer retains deployment and key ownership. Do not use production balances, private keys or third-party systems without authorization.

First determine whether the client's issue is already addressed by its own SDK or free tooling. If standard vectors alone are enough, do not propose a custom product. A candidate fixed pilot of $5k with 50 engineering hours at an illustrative $60 internal fully loaded cost and $500 direct reviewer/infra cost yields $1,500 before overhead/tax (30%). At 90 hours it is already negative ($5,000-$5,400-$500=-$900). External audit is not included; a genuinely independent audit requires a separate quote. This guards against underpriced bespoke consulting. No code before written scope and buyer validation.

### 3.2 Recurring-revenue hypotheses

Maintenance subscription must have real ongoing value: versioned compatibility results when protocol/library updates, documented regression evidence, support response targets, delivery of fixes within scope, reproducible CI artifacts. No paywall on existing public consensus or self-custody functionality. Prefer customer-operated tools; managed service only if recurring support justifies operational burden. Illustrative mix: two $5k pilots per quarter and three $500/month support clients yields $14,500 gross/quarter; not guaranteed revenue. At 50% direct project cost and $1k/month fixed operating cost, $4,250 remains before other expenses if 50% applies to all gross receipts; re-evaluate actual labor and churn.

## 4. Qualified candidate buyers / channel partners, not a contact list or commitments

| Segment | Publicly evidenced example | Hypothesis / proof needed |
|---|---|---|
| PQ digital-asset integration | Project Eleven with Zcash/Quantus development partners (above) | Does its engineering team need independent transaction/recovery evidence or a new-network adapter? Existing competitors may make this a poor fit. |
| Multi-chain custody/wallet technology | DFNS, Fireblocks (above) | Determine PQ support roadmap and signer/curve constraints; no claim they need ML-DSA or will accept Qaspa. |
| Enterprise PQ vendors | Q.security, PQShield, other NCCoE participants | Narrow complement (payment/wallet lifecycle), not generic replacement. Test whether they already cover it. |
| Public research/standards | NCCoE [project](https://www.nccoe.nist.gov/applied-cryptography/migration-to-pqc), including real consortium collaborators | Participate only via eligible official routes and genuine shared benefit; CRADA collaboration is not a grant award or procurement contract. |
| RPC and indexing operators | Chainstack, GetBlock | Interest in supporting a new chain is contingent on usage/security and sustainable operating costs. |
| Independent wallets, payment operators and exchanges | Existing native-asset integrators from [market dossier](MARKET_ACCESS_AND_INDEPENDENT_TRADING_2026-12-11.md) | Actual recurring users, legal availability and native support needed before commercial integration. |

No contact, outreach or applications performed. No upstream contact authorized (root AGENTS.md). Do not publish a partner logo, implied affiliation or commitment without permission.

### 4.1 Validation sequence before new development

1. Prepare a factual one-page capability sheet (existing controlled evidence, explicit remaining gaps, no investment or price pitch).
2. Conduct owner-authorized discovery conversations with 8–12 independent protocol/wallet/security engineering leads; ask what they must test, what they use now, actual budget owner and timing, audit independence needs and who pays. A generic expression of interest is not demand.
3. Seek at least two independently scoped problems and one actual written paid-pilot proposal from an authorized counterparty; buyer-owned environment, legal recipient, IP/license boundaries and cost acceptance. No unsolicited bulk messages.
4. Reuse a fixture pack/proof of capability on synthetic assets after scope decision. Estimate labor honestly and require measurable acceptance.
5. Measure delivered revenue, delivery hours, direct cost, acceptance, renewal and repeatable maintenance value. Stop/pivot after 10+ qualified conversations without a credible paid problem, or if client needs unaffordable assurance/regulated custody. This is a proposed validation threshold, not a statistic or mandatory protocol gate.

## 5. Low-capital prioritization and separation of concerns

Public protocol work and commercial work can use shared open evidence without giving customers protocol veto, privileged issuance, mandatory service routing or wallet backdoors. Do not establish a second implementation of consensus, wallet authority or chain identity. Separate restricted funding from business receipts. No commercial feature should delay or weaken security qualification. Use grants for agreed public deliverables, paid contracts for clearly scoped value, and optional hosting/support for actual recurring demand. Track costs, IP and conflict disclosures. A commercial recipient/legal form and tax treatment require owner/counsel decision; no entity is selected.

Potential 30-day experiments (from an owner-approved start): existing evidence packaging, targeted discovery, official sponsor/grant eligibility verification, one pilot scope proposal. Set all revenue to zero in runway planning until agreements and cash receipts exist. No need to spend listing or liquidity funds before a real market. Later fund/accelerator research should be conditional on validated customer needs rather than a generic PQ narrative.

## 6. Open items

- No verified customer interviews, RFPs, signed contracts, pricing acceptance or production paid pilot; cannot claim product-market fit.
- Exact investor intake/mandates, grant jurisdiction and legal entity constraints remain in companion research.
- Mining economics/adoption and integrated funding/operating model still need separate research.
- Validate primary URLs and formulas before external use; independent reviewer needed. No protocol or runtime edits in this research.
