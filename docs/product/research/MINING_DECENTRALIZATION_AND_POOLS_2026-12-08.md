# RQ-18 — Mining launch distribution, pool concentration and PoW attack economics

**Status:** source collection v9, 8 December 2026. Adds 2026 longitudinal miner fairness/churn and electricity-shock studies; separates Stratum V2 Mining Protocol from Job Declaration; adds formal reward-sharing and decentralized-pool incentive research plus pool-withholding/protection-racket attack literature; refreshes the kHeavyHash rental-market snapshot and Qaspa reward-code audit to current master. No launch, pool, payout or PoW design is selected. This dossier is evidence collection only; it creates no new D-item, package, implementation assignment, CI gate or consensus change.

**Existing authority:** [QASPA MVP](../QASPA_MVP.md), [OPEN_DECISIONS §6 and §17](../OPEN_DECISIONS.md), [D07/D17/D18](../DECISION_REGISTER.md), [R19/R20](../RISK_REGISTER.md), [Phase 2](../phases/PHASE_2_MINING_NETWORK.md), [Launch Readiness Checklist](../LAUNCH_READINESS_CHECKLIST.md), and complementary [RQ-19 network bootstrap/routing research](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md).

## 1. Why this is a separate research direction

Qaspa's current accepted direction is open kHeavyHash participation, no hidden premine, reproducible public genesis and a solo-first Stage B reward path. Pool accounting is currently P1/later after the PQ reward E2E. That sequence is **not** a conclusion that solo-only public Mainnet is optimal.

The concern has several distinct layers that must not be conflated:

1. **Hashpower ownership:** which people/companies control the physical ASICs, hosting contracts and electricity.
2. **Pool/operator concentration:** which pool servers aggregate miners' shares and submit blocks under a common coinbase tag.
3. **Template authority:** who selects transactions and constructs the block template; this can be the pool, the miner, a local node or a separate template provider.
4. **Share accounting and payout custody:** who measures work, decides accepted shares, calculates payouts and holds funds before payment.
5. **Consensus security:** how much effective hashpower can be mobilized, rented or redirected; how propagation, DAA and GHOSTDAG react to it.
6. **Initial distribution:** who can access software, hardware, power, hosting and the public start at the same time.

**Slow-start / ASIC-resistance distinction:** Zcash's documented slow start was an issuance ramp intended to reduce instamine suspicion and expose early hashrate before full rewards; it did not cap hashpower or establish equal hardware ownership, and Zcash also had a Founders' Reward. Ravencoin's history shows that ASIC resistance can be defeated and that changing PoW algorithms introduces recurring protocol/governance work. These are comparative case studies, not proposed Qaspa mechanisms.

**Fair-launch comparability note:** Kaspa's 2021 open/no-premine launch is a useful BlockDAG-family case study, but not a direct Qaspa launch template. The historical account says the planned optical-ASIC effort did not produce a privileged hardware fleet before launch; Qaspa's accepted kHeavyHash direction starts in an ecosystem where commercial kHeavyHash ASICs already exist. “No premine”, “same public start time”, “equal access to hardware/software/power” and “equal coin distribution” are different claims. Record and test them separately; do not treat a no-premine launch as proof that large farms cannot dominate early hashrate.

A pool's observed block share is not a direct measurement of the ultimate hardware owner. A pool can aggregate independently owned miners who may switch; one farm can split its hashrate across several pools. A template-selection protocol can reduce pool control over block contents without reducing the total hashpower held by one industrial operator. A decentralized payout/sharechain can change accounting and custody without imposing a cap on physical hashrate. Each property needs separate evidence.

## 2. Research questions — collect evidence first

### RQ-18A — Fair launch and initial distribution

- What does “fair launch” mean for Qaspa in measurable terms: no premine, equal public start time, no privileged early access, accessible mining software, distributed ownership, or some combination?
- How do launch announcement lead time, genesis publication, miner software availability, initial difficulty and emission schedule affect early access?
- Would a slow-start emission or difficulty ramp change incentives in a way that actually improves participation, or simply give large miners more time to deploy? What simulations and adversarial assumptions are needed?
- What have slow-start/reward-ramp and ASIC-resistance projects actually tried to achieve: reducing instamine suspicion, measuring initial hashrate, broadening hardware access, or changing long-run ownership? Which of those goals are distinct?
- What are the trade-offs of an ASIC-neutral/GPU-friendly PoW versus the accepted kHeavyHash direction? This is research only; no new PoW is approved.
- Which measures are compatible with permissionless mining? Any per-identity cap/whitelist needs a credible identity/Sybil model and changes the trust/governance boundary; it must not be smuggled into an “open” launch.

### RQ-18B — Hardware, supply chain and external hashrate

- Which kHeavyHash ASIC models are actually shipping, in what quantities, with what hashrate, power, efficiency, noise, price, lead time, warranty and firmware options?
- How concentrated are manufacturer, distributor, hosting and power-provider markets for kHeavyHash devices, not merely Bitcoin SHA-256 devices?
- How much existing compatible hashrate can switch from other networks, and how much is available through rental/marketplace channels at launch?
- Can Qaspa measure physical-owner concentration at all, or only pool/operator and block-attribution proxies? What uncertainty must be published?
- Which miner families/firmware can independently connect, build jobs and submit accepted blocks without a single bridge/operator?

### RQ-18C — Pool architecture and control

Compare without selecting:

- **Solo mining:** miner/node builds and submits its own block; no shared payout smoothing.
- **Conventional centralized pool:** pool server assigns work, validates shares and distributes rewards; identify exactly what the pool controls and what miners can switch.
- **Stratum V2 Job Declaration:** miners can propose/select work while the pool continues share accounting and reward distribution; study its modes, failure/fallback and security.
- **DATUM-style local template construction:** miner builds templates from its own node while a pool may still coordinate reward splits; identify remaining pool dependencies.
- **P2Pool-like decentralized sharechain:** nodes share/validate a secondary share history and recompute payouts; study its separate consensus, security, payout and operational complexity.

Questions: Can Qaspa support multiple independent pool operators? Does the pool have template censorship authority? Can miners switch without losing unpaid balances? Can a pool or a sharechain be eclipsed, withheld from, or reorganized? Who can unilaterally recover rewards? What happens when the pool operator disappears?

### RQ-18D — Payout and reward accounting

Compare PPS, FPPS, PPLNS, proportional and solo payout modes as economic/accounting contracts, not just fee percentages:

- who bears luck/variance and stale-share risk;
- whether the pool prefunds payouts or waits for accepted blocks;
- payout latency, thresholds, fees, insolvency and custody;
- share difficulty, vardiff, duplicate/withheld shares and pool-hopping incentives;
- how Qaspa's BlockDAG blue/red/non-DAA reward paths, fees, coinbase output constraints, PQ scripts, maturity and reorgs enter the payout ledger;
- whether payouts can be independently verified from public accepted data.

Bitcoin pool formulas must not be copied directly into Qaspa without mapping to its accepted DAG reward semantics.

### RQ-18E — 51%/reorganization economics and operating policy

- Compare early Qaspa network hashrate with compatible external and rented kHeavyHash capacity under explicit price, duration, availability and latency assumptions.
- Model sudden large-farm entry, redirection of existing ASICs, pool switching, network partitions, propagation delays and DAA/GHOSTDAG response.
- Quantify reorg probability/depth and attack economics under the selected assumptions; do not infer safety from a short testnet run.
- Determine what the wallet, API and Explorer can observe and what remains unknowable (hidden ownership, private rental contracts, undisclosed pool relationships).
- Feed the evidence into D17: confirmation guidance, acceptance/credit limits, alert thresholds and incident response. No finite confirmation count should be described as a universal guarantee against sustained dominant effective hashrate.

### RQ-18F — Measurement and monitoring

Define a repeatable evidence format before interpreting any dashboard:

- network hashrate and difficulty/DAA time series, with source and sampling window;
- pool/operator-attributed hashrate and block count, plus unknown/unattributed share;
- top-1/top-3/top-5 pool/operator share and HHI over 1h/24h/7d/30d windows;
- worker counts separately from unique miners, and pool identities separately from hardware owners;
- ASIC models, manufacturer/firmware mix, hosting/power geography where verifiable;
- rented-hash marketplace availability, order depth, quoted price and time-to-fill;
- stale/orphan shares, stale blocks, propagation delay, reorg depth, node diversity and payout delays.

Do not normalize partial pool lists to 100%. Keep raw source snapshots and observation timestamps. A missing pool or unknown share remains unknown, not assigned to the largest known operator.



### RQ-18G — Emission, miner incentives and security budget

- How do D07's supply/emission, block reward, fees, block rate and maturity parameters translate into miner revenue per unit of hashrate over the launch curve?
- How sensitive is effective security to coin price, electricity/hardware costs, available ASIC efficiency, fee demand and external-network switching?
- What happens to miner incentives when subsidy revenue falls or becomes small relative to volatile fees? Can fee variance, high-fee blocks or reward concentration create strategic reorg/fee-sniping incentives?
- Which security-budget indicators are measurable for Qaspa without pretending that market capitalization equals attack cost?
- How do Qaspa's GHOSTDAG/BlockDAG reward paths differ from Bitcoin's single-chain assumptions in these models?
- What does a slow-start subsidy ramp change in practice: early reward size, incentive to reveal/withhold hashpower, difficulty calibration, or the distribution of physical hashrate? What does the evidence not show?

### RQ-18H — Adversarial mining, pool and transport behavior

- Which selfish-mining, block-withholding, fork-after-withholding (FAW), pool-hopping, miner-migration and power-adjusting-withholding (PAW) strategies apply under the relevant Qaspa reward and DAA rules?
- Which assumptions in Bitcoin attack models fail or change under GHOSTDAG, mergeset rewards, blue/red accounting and Qaspa's DAA?
- How can eclipse, BGP/routing, Stratum hijacking or miner-to-pool connection disruption reduce honest effective work without an attacker owning most ASICs?
- Which responsibilities are controlled by a pool operator, a template provider, a local miner node, a Stratum bridge or a sharechain?
- What is the smallest Qaspa-specific simulator/test matrix needed before discussing a mitigation?

### RQ-18I — Real pool implementations and DAG-aware reward accounting

- Which production Kaspa pool implementations are open source and inspectable, and which parts do they actually own: Stratum, template construction, share validation, block submission, share windows, accounting, maturity tracking, treasury custody, payouts and observability?
- How do working pools represent DAA score, blue score, accepted/matured/orphaned blocks, red blocks, fees and payout windows?
- Which accounting is a share-credit mechanism, and which accounting determines whether a network block's reward is payable? Where can a pool produce correct share statistics but incorrect or incomplete DAG-aware payouts?
- What trust remains centralized in a pool operator even when the pool code is open source or uses multiple TCP edge regions?
- What historical failure modes appeared in decentralized sharechains: share variance, coinbase/output bloat, dust, sharechain reorganizations, payout proofs and small-miner participation?
- Which pieces are useful reference implementations only, and which would require a new Qaspa-specific protocol/security review?

### RQ-18J — Solo-mining variance versus pool smoothing at Qaspa block rate

- If the final network retains the current inherited 10-BPS code baseline, how much solo reward variance do different miner hash shares experience over 1h/1d/7d/30d windows?
- How do raw block-find counts differ from GHOSTDAG blue/red acceptance, mergeset reward attribution, coinbase maturity, fees and actual spendable payout?
- At what hash share and payout window does solo variance become acceptable for home/small miners, and when does pool smoothing materially improve cash-flow predictability?
- How much variance reduction is obtained by centralizing share accounting/payout, and which alternative mechanisms (PPLNS, PPS/FPPS, PROP, decentralized sharechain) introduce different risk/custody costs?
- Which Qaspa-native simulations are needed before D17 decides whether pooled mining is needed at public Mainnet?


### First-order solo block-count variance model — illustrative only

The current inherited Qaspa MAINNET_PARAMS code snapshot uses a 10-BPS block-rate setting ([pinned source snapshot](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/params.rs#L540-L625)). That is not yet a frozen public-launch parameter; the final D07/G0 decision may change it. If the network did retain 10 BPS, the nominal opportunity count would be:

\[
B_{day}=10\times 86{,}400=864{,}000\text{ blocks/day}.
\]

Under a deliberately simple constant-hashrate Poisson model, a miner with fraction \(p\) of total network hashrate finds \(\lambda=B_{day}p\) blocks/day, with count coefficient of variation \(CV=1/\sqrt{\lambda}\).

| Miner share of network | Expected raw blocks/day | Raw block-count CV/day |
|---:|---:|---:|
| 1% | 8,640 | 1.08% |
| 0.1% | 864 | 3.40% |
| 0.01% | 86.4 | 10.76% |
| 0.001% | 8.64 | 34.02% |
| 0.0001% | 0.864 | 107.58% |
| 0.00001% | 0.0864 | 340.21% |

For comparison only, 10 BPS yields 6,000 times as many raw block opportunities per day as a 10-minute/144-blocks-per-day chain; the idealized standard deviation of raw block counts at the same hash share would therefore be about \(\sqrt{6000}\approx77.5\) times lower. This does **not** imply 77.5 times lower Qaspa spendable-reward variance.

**Critical limitations:** this is a count-only Poisson baseline, not a Qaspa reward model. It assumes constant hashrate, independent finds, a stable block rate and identical reward treatment. GHOSTDAG blue/red classification, mergeset inclusion, DAA/reorg behavior, fees, maturity, coinbase spendability, and payout windows change actual reward variance. A pool smooths the timing/variance of miner payouts but does not by itself reduce the concentration of underlying physical hashpower. A Qaspa-specific simulation must replay the actual accepted DAG reward ledger before this model informs D17.

## 3. First source collection (classified, not conclusions)

### Consensus and PoW security

| Source | Type / what it contributes | Limits for Qaspa |
|---|---|---|
| [PHANTOM GHOSTDAG paper](https://eprint.iacr.org/2018/104.pdf) | Primary protocol paper. Describes honest-hashpower and network-propagation assumptions behind PHANTOM/GHOSTDAG and its security parameterization. | Formal assumptions are not a launch hashrate forecast, a pool design or a complete economic attack model. Map the exact current Qaspa implementation/parameters before drawing conclusions. |
| [Qaspa GHOSTDAG implementation](https://github.com/qaspa-org/qaspa/tree/master/consensus/src/processes/ghostdag) and [DAA implementation](https://github.com/qaspa-org/qaspa/blob/master/consensus/src/processes/difficulty.rs) | Primary source code for selected-parent/mergeset and difficulty behavior to be measured. | Code inspection does not model external miner markets, pool behavior or live propagation. |
| [MIT DCI — 51% Attacks](https://www.dci.mit.edu/projects/51-percent-attacks) | Research/monitoring project describing rented-hash economics, transient reorganizations and on-chain evidence collection for PoW attacks. | Cited empirical cases are older altcoin observations; they are not a Qaspa/kHeavyHash forecast. |
| [NBER / Review of Financial Studies — Decentralized Mining in Centralized Pools](https://doi.org/10.1093/rfs/hhaa040) | Peer-reviewed economic model and Bitcoin evidence on pool risk-sharing, miners diversifying across pools, pool fees and mining incentives. | A model with Bitcoin-era assumptions; it does not prove that all pools or all BlockDAGs are decentralized. |
| [Cambridge Digital Mining Industry Report (April 2025)](https://www.jbs.cam.ac.uk/wp-content/uploads/2025/04/2025-04-cambridge-digital-mining-industry-report.pdf) | University survey and industry data on Bitcoin pool distribution, ASIC market structure, operations, energy and economics. Its pool section reports a six-month snapshot ending 30 Dec 2024; the ASIC manufacturer survey is weighted by reported hashrate and dated 30 Jun 2024. | Bitcoin/SHA-256 context, survey sample and date limitations. Do not transfer percentages to kHeavyHash. |

**Concrete Bitcoin-only reference points from the Cambridge report (do not transfer to kHeavyHash):** Figure 16 reports Foundry 35.8%, Antpool 19.5%, ViaBTC 13.5% and F2Pool 9.4% — 78.2% combined — from a six-month pool-attribution observation ending 30 December 2024. The report explicitly discusses pool-template censorship and notes that miners can switch pools, while proxy pools using a shared template provider can make apparent pool diversity overstate actual template diversity. Figure 23(a) reports Bitcoin SHA-256 ASIC manufacturer shares of Bitmain 82.0%, MicroBT 15.0%, Canaan 2.1% and others 0.9%, weighted by reported hashrate from 46 survey respondents as of 30 June 2024. These are source-reported Bitcoin samples, not Qaspa projections.

### Fair-launch and initial-distribution case studies

| Source | Type / source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [Kaspa project/community lore — launch history](https://www.kaspa.org/lore) | Project-maintained history states that Kaspa mainnet launched in November 2021 without premine, insider allocation or pre-sales, and points to the genesis proof as a way to check the starting supply state. | Project/community-maintained source. Verify the referenced genesis proof against the actual genesis data and independent implementation before relying on it as a cryptographic audit. |
| [Kaspa News Knowledge Lab — fair launch and premine explainer](https://kaspa.news/lab/kaspa-fair-launch-premine) | Secondary explainer distinguishes “no premine” from equal distribution or identical opportunity. It quotes the founder distinguishing absence of a premine/founders' reward from the broader subjective meaning of “fair.” | Secondary editorial synthesis; follow its linked original essays and genesis sources. The useful point is the definition boundary, not its short-answer summary. |
| [Blockworks Intel — Kaspa disclosures](https://app.blockworks.com/projects/kaspa/disclosures) | Third-party disclosure page records no launch-era primary foundation/DevCo allocation, no pre-mine, pre-sale or pre-allocation, and cites project documentation and historical sources. | Analyst disclosure compiled from cited sources, not a cryptographic proof or independent ownership census. Verify the cited primary records. |
| [Zcash — archived slow-start design discussion (#762)](https://github.com/zcash/zcash/issues/762) | Original 2016 design discussion says the ramp was intended to reduce suspicion of instamine/fastmine, allow a real measurement of initial mining power before full rewards, and give later miners time to join while rewards were still small. It also explicitly discusses the risk that miners might hide hashpower if early blocks carried no reward. | Archived GitHub issue and a design rationale, not evidence that the mechanism guarantees equal hashrate distribution. Zcash also had a Founders' Reward; this is not a no-allocation fair-launch comparator. |
| [Zcash — SEC S-1 disclosure, 17 Nov 2026](https://www.sec.gov/Archives/edgar/data/2152975/000119312526465692/ck0002152975-20261117.htm) | Regulatory filing states that Zcash began with no ZEC in existence, issuance was through mining, and subsidy ramped from zero to 12.5 ZEC over 20,000 blocks; it also describes the 20% Founders' Reward during the first four years. | Issuer/sponsor disclosure for an ETF filing, not a neutral evaluation of the launch's fairness. It is a primary disclosure for the schedule, not proof that slow-start prevented concentration. |
| [OpenZcash — funding history and on-chain milestone checks](https://openzcash.org/funding-history) | Project-maintained milestone index records genesis on 28 Oct 2016, the slow-start ending at block 20,000 on 1 Dec 2016, and links to the corresponding block-level checks. It also documents the Founders' Reward at launch. | Project-maintained source, not an independent evaluation of fairness. The useful addition is a verifiable chain-height/date pointer; use raw blocks and consensus rules for an independent audit. |
| [Zcash Protocol Specification — simplified v2026.9.1 (NU7)](https://cdck-file-uploads-global.s3.dualstack.us-west-2.amazonaws.com/zcash/original/3X/f/9/f94cae3f1af67ad4441ebdec71a3705756498c90.pdf) | Current protocol specification summarizes the slow-start as issuance ramping to 12.5 ZEC over the first 20,000 blocks, and distinguishes it from subsequent halvings/funding streams. | Protocol reference for Zcash only; it does not demonstrate that slow-start prevents large miners from capturing a high share of physical hashrate. |
| [Ravencoin — official About / mining history](https://ravencoin.org/about/) and [whitepaper](https://ravencoin.org/assets/documents/Ravencoin.pdf) | Project documentation describes a no-premine/no-ICO launch and a deliberate ASIC-resistance strategy. It records that ASICs became economically viable for X16R/X16RV2 and the community performed algorithm forks, eventually adopting KAWPOW. The current About page says KAWPOW aims to discourage ASICs but acknowledges future ASIC development may still occur and says no further algorithm forks are envisaged. | Project-maintained account. This is a case study of the operational/governance cost and impermanence of ASIC resistance, not evidence that repeated PoW changes are desirable or effective forever. |
| [Kaspa WIKI — Prehistory](https://wiki.kaspa.org/prehistory) | Community-maintained historical account of the Kaspa launch. It records the project transition before mainnet, the absence of a premine/preallocation in the public-launch narrative, and quotes founder statements about an abandoned early ASIC-development/distribution plan and the decision to pursue an open fair launch. Useful as a directly relevant GHOSTDAG-family launch case study. | Secondary historical account with quoted statements and linked artifacts, not an independent audit of all early access or coin distribution. Preserve the original quotations/context and verify primary links before treating any claim as fact. This is not a Qaspa launch template. |

### What launch mechanisms can and cannot do — decision support, not selection

The owner-approved default remains an open fair launch. The following comparison separates the problem each lever can affect; none is a guarantee of equal physical hashrate ownership.

| Mechanism | What it can change | What it cannot guarantee / trade-off |
|---|---|---|
| Public, synchronized open launch with no premine | Removes hidden allocation and privileged early mining; makes genesis, software, parameters and start time independently reproducible and available under the same public conditions. | Does not make ASIC inventories, capital, electricity, hosting, firmware or deployment lead time equal. A large farm can still join immediately and dominate a young network. |
| Slow-start subsidy/emission ramp | Changes the initial reward curve; historical Zcash rationale included reducing instamine suspicion and giving later miners time to join while rewards were small. | Does not cap hashpower or identify operators. A large miner can still mine through the ramp; incentives to reveal/withhold capacity and the effect on Qaspa DAA/GHOSTDAG must be simulated. Zcash's Founders' Reward also means it is not a direct no-allocation comparator. |
| Difficulty / block-rate ramp | Can change the rate at which the network targets blocks while hashrate is changing rapidly. | Does not redistribute relative hashrate. A custom schedule changes consensus behavior and can create timing/DAA instability; it needs an explicit D07 analysis, not an ad-hoc launch script. |
| ASIC-resistant PoW or repeated algorithm changes | May temporarily broaden accessible hardware if specialized devices are not yet available. | No durable ASIC-resistance guarantee; specialized hardware can follow. Repeated changes add consensus/governance risk and can strand hardware. Not part of the accepted kHeavyHash direction. |
| Whitelisted miners / identity caps | Can restrict which identities are allowed to produce initial blocks. | Requires a trusted identity authority and credible Sybil resistance; identities do not equal physical owners. It changes the permissionless trust model and is not the accepted open-launch default. |
| Pools and payout smoothing | Can reduce an individual miner's payout timing/variance and make participation more predictable. | Does not reduce the underlying farm's share of physical hashrate. A pool may centralize share validation, templates, treasury or payouts; pool choice must be evaluated separately. |
| Miner-declared jobs / local templates (e.g. SV2 JDP or DATUM-like designs) | Can move some block-template and transaction-selection authority from a pool to the miner/local node. | Does not distribute hardware ownership or automatically decentralize share accounting/payout custody. |
| Public monitoring and confirmation policy | Detects hashpower/pool/rental concentration, reorgs and propagation problems; gives wallets/services a defensible policy for delaying or withholding credit. | Does not prevent concentration or guarantee safety. It is risk visibility and damage limitation, not a hashrate-distribution mechanism. |

**Practical boundary under the current accepted direction:** launch hygiene can make access and information transparent (no hidden premine, no privileged early mining, one public start schedule, reproducible genesis/parameters, and node/miner/bridge artifacts available on the same public terms). It cannot promise equal hashrate. The remaining non-consensus controls are monitoring, honest confirmation guidance and an explicit Mainnet solo-versus-pool decision. Slow-start, a custom difficulty schedule, whitelisting/identity caps or a new PoW require a Qaspa-specific quantitative case, the applicable D07/D17 decision and explicit owner approval before implementation.

### Hardware and hashrate market

| Source | Type / what it contributes | Limits for Qaspa |
|---|---|---|
| [BITMAIN KS7 official product/shop listing](https://i.bitmain.com/product/detail?pid=00020260117112013790E51Wz5930608) | Manufacturer lists a kHeavyHash KS7 at 40 TH/s, 3,080 W and 77 J/TH; the listing showed “Sold Out” and a stated 60-working-day shipping note when checked 7 Dec 2026. | Vendor-listed typical specifications and a time-sensitive stock page, not independent device measurements or proof of shipped/deployed fleet size. The same listing is one source, not two independent references. |
| [BITMAIN KS5 official specifications](https://support.bitmain.com/hc/en-us/articles/29471533336345-KS5-Specifications) | Earlier kHeavyHash model: nominal 20 TH/s, 3,000 W and 150 J/TH; supports generation/efficiency comparison. | Does not measure real-world fleet distribution or current secondary-market capacity. |
| [Goldshell KA BOX PRO official product page](https://www.goldshell.com/product/goldshell-ka-box-pro/) | Small-form-factor kHeavyHash device listed at 1.6 TH/s ±5%, 600 W ±5%, 375 J/TH and a retail price range on the page when checked. | Manufacturer-listed specs/retail availability only. Its efficiency differs materially from large KS7-class hardware; retail price is time-sensitive and not a fleet-size estimate. |
| [Goldshell E-KA1M official product page](https://www.goldshell.com/product/goldshell-e-ka1m/) | kHeavyHash device listed at 5.5 TH/s ±5%, 1,800 W ±5%, 327 J/TH; page showed “In stock” and a retail price when checked. | Vendor listing and stock snapshot, not independent measurements or guaranteed delivery to every jurisdiction. |
| [CloudMineCrypto — daily Bitcoin hashprice and hashpower market dataset](https://www.cloudminecrypto.com/data) | Open CC BY 4.0 dataset pairs daily Bitcoin SHA-256 hashprice, network hashrate/difficulty and transaction-fee share with sampled NiceHash/MiningRigRentals prices; explicitly leaves unreliable rental cells empty and publishes `as_of` and methodology version. Useful as a data-engineering template for time-aligned revenue-vs-rental measurement. | Bitcoin SHA-256 only; the displayed Dec 7 row had no reliable MRR value. It is not kHeavyHash/Qaspa capacity or economics. |\n| [IMF Working Paper — What Drives Crypto Mining? Evidence from Hardware Imports (July 2026)](https://doi.org/10.5089/9798229051736.001) | Recent trade-data method using ASIC export/import records across 45 countries; relates mining activity to hardware costs, electricity prices and climate. | Country-level trade proxy is not direct pool/hash-owner attribution and is not kHeavyHash-only. |
| [Bitcoin: A Natural Oligopoly (Management Science, 2022)](https://doi.org/10.1287/mnsc.2021.4095) | Economic model of mining hardware manufacture/ownership; studies how small operating-cost asymmetries can concentrate hardware ownership and why efficient manufacturers may also mine. | Bitcoin-era model and hardware market, not a Qaspa launch forecast; use to formulate ASIC ownership questions, not as a numeric prediction. |
| [Kaspa Mining Wiki](https://wiki.kaspa.org/mining) | Community-maintained kHeavyHash mining overview. It states that ASICs had taken over most Kaspa hashrate by around mid-2023 and describes solo/pool modes and the Stratum bridge needed by some ASIC/miner software. | Not an independently audited hardware census. It is evidence about the existing Kaspa ecosystem, not a guarantee of Qaspa's launch distribution. |
| [NiceHash kHeavyHash marketplace](https://www.nicehash.com/algorithm/kheavyhash) | Marketplace page snapshot for 4–5 Dec 2026 displayed about 32.7658 PH/s of kHeavyHash marketplace hashrate, a price around 4.0251 BTC/EH/day and 24h volume around 0.1319 BTC. A later crawler view displayed 35.445 PH/s, 2.8341 BTC/EH/day and 0.1005 BTC 24h volume, but its visible historical chart still covered 17–18 Oct 2026. Record these as UI snapshots, not a clean synchronized order-book series. | Displayed marketplace hashrate/volume is not guaranteed unallocated or fillable capacity; a stale chart range further weakens timestamp interpretation. It is not a Qaspa attack-capacity estimate. Verify order depth and actual fills at the time of any future measurement. |
| [Kaspa REST API](https://api.kaspa.org/) and [Kaspa REST API documentation mirror](https://kaspa.coin.ledger.com/docs) — /info/hashrate, /info/hashrate/history, /info/kaspad | Primary public API plus a documentation mirror identify network hashrate/history endpoints for collecting a reference time series. | Archive raw API responses and verify units, observation time and API version; a network-wide hashrate estimate is not a hardware-owner census. |

**Efficiency comparison from the vendor-listed specifications above:** the KS7 listing is 77 J/TH while the KA BOX PRO listing is 375 J/TH, so the KS7 is about 4.87× more energy-efficient per unit of hashpower on those stated figures. The smaller device has lower absolute power draw, but not comparable energy cost per hash. This is a vendor-spec comparison, not a field measurement or proof of which hardware will be deployed; electricity price, purchase price, cooling, delivery and uptime also matter.

### Pool statistics — operator data and observability caveats

| Source | Snapshot / use | Limits |
|---|---|---|
| [Hashly Kaspa pool overview](https://app.hashly.net/projects/kaspa?algorithm=kHeavyHash) | Three 7 Dec 2026 snapshots: 17:28 UTC showed about 224 PH/s, 15 pools and 83.2% attributed (F2Pool 26.2%, Humpool 24.0%, ViaBTC 9.5%, K1Pool 7.4%); 20:04 UTC showed F2Pool 25.0%, Humpool 23.4%, ViaBTC 9.8%, K1Pool 7.3%; a later 21:55 UTC capture showed about 230 PH/s, 81.7% attributed and top shares 25.5%, 23.4%, 9.8% and 7.2%. The page also reports operator-declared payout schemes/fees (e.g. PPLNS, PPS+ and PROP) for some pools. | Page says pool readings are operator-reported, windows may differ, list is partial and missing share is not assigned. These are pool-attribution snapshots, not hardware-owner concentration or a complete network census. Preserve each capture separately. |
| [Mining Pool Index — Kaspa](https://miningpoolindex.com/coin/kaspa) | Independent secondary aggregator snapshot retrieved 7 Dec 2026 23:42 UTC; page reported 25 pools (24 live), 59% attributed, HumPool 32.6%, NiceHash 12.0%, K1Pool 6.4%, and 40.9% unattributed. | Attribution method and observation windows are not fully specified in the page view; it classifies NiceHash alongside pools even though it is also a hashrate marketplace. Do not combine with Hashly or treat it as an audited pool census. |
| [K1Pool public JSON API](https://k1pool.org/api) | Operator documentation exposes unauthenticated HTTPS JSON endpoints for pool stats, dashboard, blocks, payouts, miners and individual miner/wallet hashrate. Useful for archiving one operator's raw time series rather than relying only on screenshots. | It is a single operator's own reporting system; it cannot establish total network hashrate, ownership or the full set of pools. |
| [MiningPoolStats — Kaspa](https://miningpoolstats.stream/kaspa) | Separate aggregator snapshot crawled 8 Dec 2026: 42 known pools, 226.28 PH/s network hashrate and 176.91 PH/s attributed to known pools (about 78.2%). | The row also showed a 103-minute last-block age, which conflicts with other fresh pool observations and signals possible stale fields. No exact measurement timestamp/methodology was visible; treat as a cross-source coverage check, not live truth. |
| [MiningChamp Kaspa pool telemetry](https://miningchamp.com/coin/kaspa) | Separate telemetry source exposes network hashrate and a subset of pool endpoints; useful for cross-source comparison. | Coverage differs from Hashly and Mining Pool Index and may omit operators. Do not combine percentages or treat the listed pools as the whole network. |
| [D-Central Bitcoin Pool Centralization Tracker](https://d-central.tech/bitcoin-pool-centralization/) | Secondary Bitcoin snapshot/methodology, updated 6 Aug 2026: 23 identified pools; Nakamoto coefficient 3; HHI 1,516; top pool 26.8%; top three 61.5%; 4.59% of attributed hashrate on pools that permit miner-built templates. Useful as a candidate measurement schema. | It explicitly says template capability is not proof of actual miner use; coinbase-tag attribution is a proxy; 1.1% was unknown. Bitcoin only, not Qaspa. |
| [D-Central Bitcoin Mining Pool Database](https://d-central.tech/data/mining-pool-database/) | Secondary comparison of 23 pools with payout scheme, fee, custody, minimum payout and reported SV2/template support; network share is sourced from a separate block-attribution tracker (snapshot 6 Dec 2026). | Fees and feature support can change; verify every claim at each pool's official docs. It is not a neutral audited registry or Qaspa pool survey. |
| [D-Central Stratum V2 Deployment Tracker](https://d-central.tech/stratum-v2-deployment-tracker/) | Secondary snapshot of SV2 transport and Job Declaration adoption, including which pools/firmware actually support miner-built templates. | Verify against official SV2/pool/firmware sources. Adoption snapshot is Bitcoin-only and dated mid-2026. |
| [K1Pool Kaspa statistics](https://k1pool.com/pool/kaspa) | Operator-reported pool hashrate/worker and block data; useful as one independently sourced pool series. | One operator's own feed cannot independently establish network totals or unique hardware ownership. |

The Hashly and Mining Pool Index snapshots disagree materially in coverage and pool attribution; that disagreement is itself evidence of incomplete observability. Do not average the percentages, select whichever looks more convenient, or infer physical ASIC ownership. Pool shares, reported hashrate, worker counts, rental-market hashrate and actual hardware ownership are different measurements. Preserve raw values, source timestamp, retrieval time, update time, sampling window, unit and unknown coverage.

### Pool protocols and payout models

| Source | Type / what it contributes | Limits for Qaspa |
|---|---|---|
| [Stratum V2 design goals](https://stratumprotocol.org/specification/02-design-goals/) | Protocol specification describing binary transport, lower overhead, miner work selection, job handling and telemetry/privacy goals. | Does not distribute physical hashrate or decentralize pool reward accounting by itself. |
| [Stratum V2 Job Declaration Protocol](https://stratumprotocol.org/specification/06-job-declaration-protocol/) | Defines miner-proposed custom jobs and separates template selection from pool share accounting; documents modes and fallback behavior. | Pool still accounts shares and distributes rewards. The spec's security handshake uses classical elliptic-curve key agreement; transport PQ properties are a separate question. |
| [Stratum V2 Template Distribution](https://stratumprotocol.org/specification/07-template-distribution-protocol/) and [protocol security](https://stratumprotocol.org/specification/04-protocol-security/) | Template provider responsibilities, work updates, authenticated encrypted sessions and message integrity. | Bitcoin-oriented fields/coinbase assumptions need a Qaspa adapter and full BlockDAG validation; not a drop-in Qaspa pool contract. |
| [OCEAN DATUM Gateway](https://github.com/OCEAN-xyz/datum_gateway) | Miner/local-node template construction with a pool link for share/reward coordination; useful as a different split of responsibilities. | Project documentation describes an evolving protocol; current pool validation/accounting still has operator dependencies. |
| [P2Poolv2 documentation](https://docs.p2poolv2.org/) | A distinct model with a peer-to-peer sharechain, local template construction, distributed share accounting and payout verification. | Bitcoin-specific design with its own sharechain and operational requirements; not assumed to transfer to Qaspa's GHOSTDAG. Its [known-attacks page](https://docs.p2poolv2.org/handling_known_attacks.html) currently labels the content “Coming Soon”, so it is not treated as a completed security audit. |
| [P2Poolv2 PPLNS accounting](https://docs.p2poolv2.org/architecture/pplns_accounting.html), [coinbase payouts](https://docs.p2poolv2.org/payouts/coinbase.html), [SV2/DATUM comparison](https://docs.p2poolv2.org/compare_datum_sv2.html) | Concrete source material on share windows, difficulty-weighted accounting, direct coinbase payouts and distinctions between template control, share accounting and custody. | Their payout formulas, sharechain assumptions, maturity and Bitcoin transaction limits must not be copied into a Qaspa BlockDAG without a separate model. |
| [Fork After Withholding (FAW) attacks on Bitcoin pools, ACM CCS 2017](https://doi.org/10.1145/3133956.3134019) | Peer-reviewed analysis of block-withholding and strategic fork behavior across pools; provides attack classes to map to share accounting and pool coordination. | Bitcoin pool model and assumptions; not a direct attack result for Qaspa/GHOSTDAG. |
| [PPLNS reward optimization under block-withholding attacks (Blockchain: Research and Applications, 22 July 2026)](https://doi.org/10.1016/j.bcra.2026.100540) | Recent model of strategic block-withholding/delay under PPLNS and proposed reward-accounting countermeasures. | Uses Bitcoin parameters and numerical analysis; not a ready-made payout formula or independently validated Qaspa defense. |
| [Blockstream mining-pool primer](https://help.blockstream.com/education/mining/mining-basics/what-are-bitcoin-mining-pools) | Accessible description of pool operation and payout models such as PPS/PPLNS. | Educational overview, not a consensus/security specification. |

### Responsibility comparison — what each model does and does not decentralize

This matrix summarizes the roles described by the cited specifications/projects. It is a taxonomy for later comparison, not a ranking or Qaspa design selection.

| Model | Block-template / transaction selection | Share accounting | Payout / custody | Variance effect | What remains centralized or risky |
|---|---|---|---|---|---|
| Solo mining | Miner builds its own block from its own node. | No pool share ledger. | Miner receives the network's coinbase/reward under consensus rules. | No pool smoothing; miner bears block/reward timing variance. | No pool operator, but physical hashpower can still be concentrated in one farm; small miners bear variance. |
| Conventional centralized pool | Usually pool-provided templates, though some pools support miner-built templates or external template providers. | Pool server validates and records shares. | Pool operator applies PPS/FPPS/PPLNS/PROP/etc., often with treasury/prefunding and payout thresholds. | Can smooth payout timing/variance, depending on scheme and capital. | Operator can control share acceptance, accounting and/or payout; template and pool concentration may differ; miners retain hardware ownership but may face switching/custody risk. |
| Stratum V2 Job Declaration | JDP allows miners to propose/select custom jobs/templates within the protocol's modes. | Pool still operates share accounting. | Pool still distributes rewards under its payout contract. | Does not itself provide payout smoothing; existing pool scheme determines variance. | Reduces pool template-selection authority when actually used, but does not decentralize physical hash ownership or the pool's share/payout ledger. |
| DATUM-style local templates | Miner/local node builds the block template and submits work through the gateway. | Pool may continue share validation/accounting and reward coordination. | Pool/counterparty still handles payouts in the documented current model. | Determined by the upstream pool/counterparty contract. | Separates template authority from share/payout roles, but leaves pool/gateway dependencies and operator risk. |
| P2Poolv2-like sharechain | Nodes/miners construct local templates. | Separate P2P sharechain validates and converges share history. | Sharechain rules derive payout distributions; docs describe direct coinbase payout. | Share difficulty/window and payout rules determine variance; sharechain does not automatically give PPS cash-flow. | Adds its own consensus, sharechain reorg, eclipse, withholding, availability and payout-proof risks. It does not cap one physical miner's hashrate. |
| Braidpool-like DAG sharechain | Design goal is miners build their own Bitcoin blocks. | Separate DAG share consensus accounts for weak-block shares. | Spec proposes payout commitments and threshold signing (FROST) with epoch-based payout. | Designed to reduce independent-miner variance through frequent shares and epoch settlement. | Research prototype, not production-qualified in inspected roadmap; adds a second DAG/consensus, signer-set availability and Sybil/withholding surface. It cannot prevent a sufficiently large physical miner/coalition from dominating. |

**Cross-cutting result:** these mechanisms act on different control planes. Template decentralization is not hashpower decentralization; share-accounting decentralization is not necessarily payout-custody decentralization; payout smoothing is not a 51% defense. Any later Qaspa comparison must score each property independently and map it to the actual Qaspa BlockDAG reward rules.

### Pool implementation case studies and DAG-aware accounting

| Source | Type / source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [Braidpool — decentralized Bitcoin pool prototype](https://github.com/braidpool/braidpool/tree/1f67d2243e0b79abc81d21510897fbfed3737a0f), [overview](https://github.com/braidpool/braidpool/blob/3f564bc9bf2661318cad6eb5d9948b76e433752f/docs/overview.md), [spec](https://github.com/braidpool/braidpool/blob/0ea84fba93b7233bdb957cd96e99a97f92e27d5e/docs/braidpool_spec.md) and [roadmap](https://github.com/braidpool/braidpool/blob/593deaa5b24fe1ec61899c3b6f28dceb02cc297d/docs/roadmap.md) | Research prototype for a separate DAG sharechain (“beads”) that aims to reduce miner variance, let miners build their own Bitcoin blocks, decentralize share accounting/payout, and aggregate payouts over a difficulty epoch. The spec describes weak blocks, share consensus/DAA, PPLNS, payout commitments, FROST threshold signing and explicit block-withholding/51% signer-set attacks. The README/roadmap still show early CPUNet/audit/data-gathering work and TODOs for P2P gossip, share validation, FROST and deployment. | Bitcoin-specific and not production-qualified in the inspected roadmap. It adds a separate sharechain consensus and threshold-signing availability/Sybil surface; it is not a pool configuration or drop-in Qaspa implementation. Its own spec acknowledges that a sufficiently large miner/coalition can still dominate and that Sybil signer identities are hard to distinguish. |
| [KatPool — open-source Kaspa mining pool](https://github.com/Nacho-the-Kat/katpool/tree/8f87a7aa2814e93bec329de67c19d762a672262e) and its [architecture snapshot](https://github.com/Nacho-the-Kat/katpool/blob/4d59a875b09bb07e35e13c0fdc0a1b2d34010b92/docs/architecture.md) | A real, self-reported live Kaspa pool implementation with a Rust Stratum bridge, share validation, block submission, a separate accountant, PROP allocation, PostgreSQL ledger, daily KAS payouts, idempotency, mass-aware transaction batching and observability. The architecture describes a single pool process/central database/treasury behind multi-region TCP edges. | It is an operator-run centralized pool, not a decentralized pool or a neutral audit. The project README/roadmap state its own live status; verify current deployment independently. Its Kaspa reward/maturity rules are not a Qaspa specification. |
| [KatPool threat model](https://github.com/Nacho-the-Kat/katpool/blob/320ac38220b433c93afc0f11f63fb19851821e22/docs/threat-model.md) and [Phase 3 acceptance evidence](https://github.com/Nacho-the-Kat/katpool/blob/4876570a86b3df5ccc429648d60b86882c963c41/docs/phase-3-acceptance.md) | Concrete threat/acceptance material for forged shares, malicious miners, pool hopping/withholding, share audit trails, block maturity (submitted_to_node → confirmed_blue → matured or orphaned), replay determinism and a real ASIC-to-pool-to-accountant E2E. | Project-authored evidence and controls, not an independent audit. Testnet-10/Kaspa evidence does not prove Qaspa PQ reward correctness or Qaspa GHOSTDAG compatibility. |
| [not-only-mining-pool Kaspa engine documentation](https://pkg.go.dev/github.com/mining-pool/not-only-mining-pool/engine/kaspa) | A third-party Go pool-engine reference documents the share difficulty convention and explicitly states that share bookkeeping can work while DAG-aware PAYMENT logic is out of scope; it notes blue-score confirmation and that red/unmerged blocks are normal. | Package documentation is not a production pool audit. Its explicit payment gap is a useful caution, not a proof that every other pool has the same gap. |
| [K1Pool Kaspa FAQ — PPLNS/RBPPS](https://vip.k1pool.com/pool/kaspa/faq) | Operator documentation describes PPLNS and RBPPS share valuation (port difficulty / network difficulty) and says orphaned-block earnings are carried forward under its RBPPS rules. It also gives its own solo-mining recommendation. | One operator's payout rules and marketing guidance; its solo threshold is not a protocol or universal statistical requirement. |
| [Mining-Dutch Kaspa pool page](https://www.miningdutch.nl/pools/kaspa.php) | Operator page advertises D-PPS/FPPS, PROP, PPLNS, SOLO and PARTY modes, fees, payout cadence, block history and support for rented hashpower marketplaces. Useful to enumerate real-world pool product features and payout contracts. | Operator-reported values and current offerings can change. Not a neutral comparison or proof of actual fillable rental capacity. |
| [P2Pool.org — history and current project map](https://p2pool.org/) | Curated history of the original 2011 P2Pool design and its reported problems for small miners: share variance, coinbase output bloat and dust economics. It also points to successor work. | Steward/curation page, not a peer-reviewed evaluation. Validate historical block/coinbase claims against chain data and original repositories before quantitative use. |

**Important separation:** a pool's share ledger proves contributed work under its share rules; it does not, by itself, prove that a network block is accepted, blue/confirmed, mature, non-orphaned or payable. Qaspa's payout path must follow the actual BlockDAG reward and maturity semantics. Open source, a multi-region TCP edge or a public dashboard does not remove the pool operator's authority over templates, share rejection, accounting, treasury or payouts.

### Additional attack and incentive research checked 8 December 2026

The following papers expand the attack taxonomy and the miner-incentive questions. Their models mostly concern Bitcoin or other linear-chain PoW systems. They are useful for identifying hypotheses and designing tests, not for copying numerical attack thresholds into Qaspa.

| Source | Type / source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [Majority Is Not Enough: Bitcoin Mining Is Vulnerable — Eyal & Sirer](https://arxiv.org/abs/1311.0243) | Foundational selfish-mining paper. Shows that a coalition can sometimes earn more than its nominal hash share by strategically withholding and releasing blocks; incentives can encourage miners to join the coalition. | Bitcoin-specific tie-breaking and propagation model. The paper's thresholds are not a Qaspa/GHOSTDAG threshold. |
| [Optimal Selfish Mining Strategies in Bitcoin — Sapirshtein, Sompolinsky & Zohar](https://arxiv.org/abs/1507.06183) | Extends selfish mining from one fixed strategy to optimal policies; studies how propagation delays affect profitability and the attack threshold. | Bitcoin model. Its main use here is to require strategy search and explicit network-delay assumptions rather than testing only one textbook attack. |
| [Eclipse Attacks on Bitcoin's Peer-to-Peer Network](https://eprint.iacr.org/2015/263.pdf) | Studies isolating a node by controlling its peer connections and the downstream effects on confirmation-based payments and mining. | Network topology and implementation are Bitcoin-era; Qaspa peer discovery and GHOSTDAG behavior must be inspected independently. See [RQ-19](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md). |
| [Hijacking Bitcoin: Routing Attacks on Cryptocurrencies](https://doi.org/10.1109/SP.2017.29) | Studies BGP/routing attacks that isolate nodes/miners or delay block propagation; identifies routing concentration as a distinct attack surface from pool/hashpower ownership. | Bitcoin topology snapshot and assumptions; no Qaspa AS-level data or transferable resource threshold. |
| [The Miner's Dilemma — Eyal, IEEE S&P 2015](https://doi.org/10.1109/SP.2015.13) | Models pool infiltration and block-withholding as a repeated strategic game. It shows why open pools can face incentives to attack one another, even when attacks reduce total system efficiency. | Game assumptions and reward rules are Bitcoin-specific; use it to formulate pool-adversary cases, not as a prediction that Qaspa pools will attack. |
| [Block Withholding Game Among Bitcoin Mining Pools](https://doi.org/10.1016/j.future.2019.03.002) | Studies a repeated multi-pool game with different pool sizes and dynamic miner migration, rather than only a one-shot two-pool model. | The paper's simulated pool market is Bitcoin-era and its 51% outcomes are not a Qaspa forecast. |
| [Fee-Free Pooled Mining for Countering Pool-Hopping Attack](https://doi.org/10.1109/TDSC.2020.3021686) | Examines incentive design intended to reduce strategic pool hopping and compares against PPS/PPLNS-style approaches. | A proposed game-theoretic mechanism, not a standard or proven universal solution; Qaspa reward accounting and miner behavior need separate evaluation. |
| [Hardening Stratum, the Bitcoin Pool Mining Protocol](https://doi.org/10.1515/popets-2017-0028) | Demonstrates security/privacy risks in legacy Stratum, including interception and manipulation of miner/pool communication and share/payout association. | Applies to the studied Stratum deployment and threat model. Compare the exact Qaspa bridge/transport implementation and do not assume all later protocols share the same defects. |
| [Routing Attacks on Cryptocurrency Mining Pools — IEEE S&P 2024](https://doi.org/10.1109/SP54263.2024.00254) | Introduces Erosion, a network-level attack that disrupts miner-to-pool connectivity in Stratum and Stratum V2 settings; emphasizes routing/AS dependencies in pool infrastructure. | The reported results belong to the study's sampled networks and topology. Encryption and JDP do not remove routing/availability risk, but the paper does not establish a Qaspa exploit. |
| [NIST — On the Profitability of Selfish Mining Against Multiple Difficulty Adjustment Algorithms](https://csrc.nist.gov/pubs/other/2020/01/29/selfish-mining/final) | Compares selfish-mining profitability across several DAAs and shows that attack incentives can differ materially with DAA and timestamp assumptions. | Qaspa's GHOSTDAG/DAA is not one of the paper's evaluated systems. Use the method to motivate a Qaspa-specific DAA simulation, not to import its reported profitability. |
| [Temporary Power Adjusting Withholding Attack — 2026 preprint](https://arxiv.org/abs/2604.14135) | Recent preprint extends pool-withholding analysis to temporary power-adjusting behavior and studies miner incentives in a pool. | Preprint, not a peer-reviewed or Qaspa-validated result. Treat as a hypothesis generator only. |

### Emission, fees and security-budget research checked 8 December 2026

| Source | Type / source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [Cambridge CCAF — Funding Bitcoin's Future: Paying for Security as the Block Subsidy Fades](https://www.jbs.cam.ac.uk/faculty-research/centres/alternative-finance/publications/funding-bitcoins-future-paying-for-security-as-the-block-subsidy-fades/) and [20 Oct 2026 research summary](https://www.jbs.cam.ac.uk/2026/paying-for-bitcoins-security-as-the-block-subsidy-fades/) | Recent empirical/industry report introduces a Security Budget Health Indicator across miner revenue, fees, attack-cost proxies and pool concentration. For Bitcoin, it reports fees averaging 0.67% of miner revenue in the 90 days to 4 Oct 2026, high fee volatility, and a recent one-month sample where the top three pools mined 60.8% of blocks and top six 83.0%. | Bitcoin/SHA-256 data only. These numbers must not be transferred to kHeavyHash or Qaspa. The indicator is a candidate measurement framework, not an adopted Qaspa score or a consensus recommendation. |
| [On the Instability of Bitcoin Without the Block Reward — Carlsten et al., ACM CCS 2016](https://doi.org/10.1145/2976749.2978408) | Theoretical and simulation study of miner incentives when transaction fees replace block subsidy; discusses fee sniping and strategic forks of unusually valuable blocks. | Bitcoin's linear-chain and fee/reward model. Qaspa must account for its DAG reward paths, maturity, fees and accepted block semantics before applying the hypothesis. |
| [From Mining to Markets: The Evolution of Bitcoin Transaction Fees — Easley, O'Hara & Basu](https://doi.org/10.1016/j.jfineco.2019.03.004) | Studies fee-market emergence and strategic interactions among miners and users, including reward, fee, price and waiting-time effects. | Bitcoin market model; useful as a source for the D07 fee/reward questions, not a Qaspa fee-market forecast. |
| [Proof-of-Work Cryptocurrencies: Does Mining Technology Undermine Decentralization? — Capponi, Ólafsson & Alsabah, Management Science 2023](https://doi.org/10.1287/mnsc.2023.4840) | Peer-reviewed game-theoretic model and empirical implications: mining centralization rises with heterogeneity in mining costs, while hardware-capacity constraints can prevent the most efficient miners from monopolizing; the authors also study how investment and hardware-acquisition advantage affect concentration. | Bitcoin-focused model and data; it does not predict Qaspa's actual concentration. Useful to design sensitivity variables for electricity cost, efficiency, capital access and hardware supply constraints. |
| [Decentralized Mining in Centralized Pools — Review of Financial Studies 2020](https://doi.org/10.1093/rfs/hhaa040) | Peer-reviewed economic model with Bitcoin empirical support. It argues cross-pool miner diversification and endogenous pool fees can slow the growth of large pools, while pooling can intensify the miners' hardware/energy arms race. | Bitcoin-specific market model; it cautions against equating pool share with underlying miner ownership but does not prove that pool concentration is harmless for Qaspa. |
| [ASIC-Resistance of Multi-Hash Proof-of-Work Mechanisms — IEEE Access 2018](https://doi.org/10.1109/ACCESS.2018.2878895) | Experimental comparison of multi-hash PoW mechanisms reports that algorithmic complexity/multiple hash functions did not reliably prevent ASIC performance advantages in the studied systems. | Study scope is a set of multi-hash algorithms and test hardware; it is not a direct kHeavyHash benchmark. Use as a warning against treating “ASIC-resistant” as a permanent property. |
| [Transaction Fee Mechanism Design — Roughgarden, JACM 2024](https://doi.org/10.1145/3674143) | Formal mechanism-design treatment of miner incentive compatibility and off-chain collusion between miners and users in fee mechanisms. | Not a complete PoW security model or a ready-made Qaspa fee rule. |
| [Optimizing Reward Mechanism in PPLNS Mining Pools under Block Withholding Attacks — 2026](https://doi.org/10.1016/j.bcra.2026.100540) | Online-first research on strategic share/block delays in PPLNS pools and proposed reward adjustments. | Bitcoin parameterization and numerical analysis; proposed percentages are not Qaspa payout settings. |



### Additional miner-distribution, pool-mechanism and attack sources checked 8 December 2026

| Source | Source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [Trends and Behaviour of Miners in Cryptocurrency Networks: A Longitudinal Study on Fairness, Centralization and Churning (2026)](https://doi.org/10.1016/j.bcra.2026.100494) | The publisher abstract describes 12 years of Bitcoin data (2009–2021) and 8 years of Ethereum data (2015–2023, including pre/post-Merge). It reports that solo miners are less centralized and have a fairer block-formation distribution than pool miners in the Bitcoin data, while pool miners receive higher average rewards and experience less churn; waiting time is a significant churn factor. | Abstract-level review; the full text was not independently inspected. Two specific networks and historical windows do not establish Qaspa behavior. Ethereum's post-Merge period is not PoW mining. Treat as a hypothesis and measurement-design source, not a recommendation for solo or pooled Mainnet. |
| [Bitcoin blackout: Proof-of-work and the risks of mining centralization (Journal of Financial Stability, 2026)](https://doi.org/10.1016/j.jfs.2026.101569), [open institutional PDF](https://madoc.bib.uni-mannheim.de/72776/1/1-s2.0-S1572308926000719-main.pdf) | Uses a local electricity-supply shock as a natural experiment. The abstract reports an approximately **24% drop in total Bitcoin network computing power** during the blackout, alongside reduced transaction-processing capacity and higher fees. This makes correlated energy/hosting outages a measurable concentration risk in the studied network. | Bitcoin/SHA-256 and one regional shock; not a kHeavyHash estimate or a Qaspa attack threshold. Use it to include power/hosting geography and correlated outage scenarios in the Testnet measurement plan. |
| [Stratum V2 Mining Protocol](https://stratumprotocol.org/specification/05-mining-protocol/) and [Job Declaration Protocol](https://stratumprotocol.org/specification/06-job-declaration-protocol/) | The Mining Protocol can operate without JDP, in which case a pool unilaterally distributes work; with JDP/Template Distribution, miners and pool coordinate valid work and miners can declare custom jobs. This separates the wire protocol for delivering shares from the mechanism that grants miners template-selection authority. | Bitcoin-specific protocol. Stratum V2 alone does not guarantee miner-selected templates: the enabled modes, pool/JDS policy, miner support and fallback behavior matter. Qaspa coinbase, DAG rewards, PQ payout and bridge behavior require separate adaptation and qualification. |
| [On reward sharing in blockchain mining pools (Games and Economic Behavior, 2022)](https://doi.org/10.1016/j.geb.2022.10.002), [author/institutional PDF](https://cris.maastrichtuniversity.nl/ws/portalfiles/portal/64723171/RM21009.pdf) | Develops formal fairness criteria for share-based pool payouts: absolute redistribution and relative redistribution when a new share extends a round; characterizes classes of reward-sharing schemes satisfying the stated conditions. | Bitcoin-oriented mechanism-design model. It addresses allocation fairness among reported shares, not physical hashpower concentration, pool template authority, solvency or Qaspa DAG reward validity. |
| [Blockchain-based Decentralized Reward Sharing: The Case of Mining Pools (ACM TEAC, 2024)](https://doi.org/10.1145/3641120), [KU research record](https://researchprofiles.ku.dk/en/publications/blockchain-based-decentralized-reward-sharing-the-case-of-mining-/) | The abstract proposes a reciprocity protocol for decentralized reward sharing and analyzes its induced non-cooperative game, reporting a symmetric equilibrium under its assumptions. | Abstract-level review; no Qaspa implementation or BlockDAG/maturity/reorg proof. A reward-sharing protocol is a separate mechanism from consensus and does not automatically solve pool-template or hardware concentration. |
| [If You Can't Beat Them, Pay Them: Bitcoin Protection Racket is Profitable (ACSAC 2022)](https://repository.sutd.edu.sg/esploro/outputs/conferenceProceeding/If-You-Cant-Beat-Them-Pay/9911630709846) | Studies Fork Withholding Attack under a Protection Racket (FWAP): a pool may have an incentive to pay an attacker to withhold a fork; the authors use formal analysis and simulation to examine incentives for both sides; in their PAW comparison, modeled cases report up to 1.8× extra reward for the paying pool and 3.8× for the attacker. These are model-specific Bitcoin results, not a Qaspa estimate. | Bitcoin-specific attack model. It does not establish that Qaspa pools face the same incentives or that its numerical gains transfer; use it to add strategic pool-to-pool collusion and attack-payment scenarios to RQ-18H. |
| [MiningRigRentals — kHeavyHash market](https://www.miningrigrentals.com/rigs/kheavyhash) | Page snapshot displayed **8 Dec 2026 07:49**: 86 rigs available / 40.54 PH/s listed available; 15 rigs rented / 104.51 TH/s rented now; 286 rentals and 50 unique renters over 30 days. A separate capture of this dynamic page returned a different 7 Dec snapshot, so preserve each retrieval timestamp and raw response rather than combining counts into one trend. The page also lists region filters and price signals. | Marketplace self-reported supply, not guaranteed executable Qaspa attack capacity, verified unique hardware ownership or the full global rental market. Check algorithm/firmware compatibility, order-fillability, duration, region, and overlap between listings before comparing with Qaspa hashrate. Preserve the timestamped raw snapshot. |
| [MiningPoolIndex — Kaspa pool directory](https://miningpoolindex.com/coin/kaspa) | Useful as a discovery/coverage source for pool names and attributed-hash estimates. Search and rendered-page captures taken during this research returned different block-height snapshots, demonstrating that dynamic aggregator data must be archived with its own timestamp and raw response. | Do not combine these inconsistent captures into one time series or treat the directory as a complete pool census. Report tracked and unattributed share separately; use operator/node observations to cross-check. |

**Collection boundary:** these sources widen the evidence base; they do not rank solo, centralized pools, Stratum V2, DATUM, P2Pool or Braidpool. Keep the separate dimensions explicit: miner/ASIC ownership, pool/operator share, template authority, share validation, payout fairness/custody, network availability and consensus attack economics.
### Additional primary-source findings and dated market snapshots — checked 8 December 2026

This subsection records what the sources themselves describe. It is not a Qaspa threat-model result, not a forecast and not a recommendation.

#### Consensus and PoW assumptions

| Source | Source-grounded detail | Limits / next use |
|---|---|---|
| [PHANTOM/GHOSTDAG paper, ePrint 2018/104](https://eprint.iacr.org/2018/104.pdf) | The paper's model assumes honest miners hold more than 50% of hashpower and communicate recent blocks within a bounded propagation delay. Its GHOSTDAG parameterization relates the anticone parameter (k) to block rate, a delay bound and a target failure probability. | This is a formal model, not a live Qaspa estimate. Map the current Qaspa parameters and measured propagation distribution to the assumptions; do not translate a paper threshold into a universal confirmation count. |
| [MIT DCI — 51% Attacks](https://www.dci.mit.edu/projects/51-percent-attacks) | The project describes how compatible miners switching from larger networks and rentable hashpower can change attack economics for smaller PoW networks. It monitors transient reorganizations and estimates attack cost using rental prices observed at the time. | The cases and monitoring system are not a Qaspa/kHeavyHash forecast. Use the method as a source for time-stamped rental-capacity and reorg observations, not as a probability model without Qaspa inputs. |
| [MIT DCI — Pool Detective](https://www.dci.mit.edu/projects/pool-detective-mining-pool-monitoring) | The project treats pool-issued work as a control surface and describes monitoring actual pool-to-miner jobs alongside full-node validation and P2P propagation. Its historical project page reports monitoring 25 pools across 10 PoW networks and archiving nearly 28 million jobs. | Historical research (launched 2019); not current kHeavyHash telemetry. It demonstrates why block coinbase tags alone are not enough to audit template behavior. |

#### Hardware and rentable hashpower — snapshot data, not guaranteed capacity

| Source | Observed source data | Limits |
|---|---|---|
| [BITMAIN KS5 official specifications](https://support.bitmain.com/hc/en-us/articles/29471533336345-KS5-Specifications) | KS5 kHeavyHash listing: 20 TH/s, 3,000 W, 150 J/TH. | Older model specification; do not infer how much active hardware remains in service. |
| [Mining Rig Rentals — kHeavyHash market](https://www.miningrigrentals.com/rigs/kheavyhash) | Search snapshot retrieved 8 Dec reported page data timestamped 6 Dec 2026 22:07 UTC: 88 available rigs, 39.69 PH/s listed available, 19 rented and 286.21 TH/s rented. A separate open-page capture of the same URL returned older data timestamped 10 Aug 2026 05:19 UTC: 73 rigs, 41.37 PH/s available, 16 rented and 4.23 PH/s rented. | **Conflicting/cached captures:** neither number is accepted as a stable current capacity estimate. Archive a direct timestamped response and verify order-fillability, duration, region and unique-rig coverage before using rental capacity in a model. |
| [NiceHash — kHeavyHash market](https://www.nicehash.com/algorithm/kheavyhash) | Public algorithm/marketplace page exposes hashrate, price and 24-hour volume indicators and offers a buy-hashrate path. | Values are live/rolling and search/open snapshots can differ. Record a timestamped raw observation before using any number in attack-cost calculations. |

#### Pool attribution — one explicitly partial Kaspa snapshot

[Hashly's Kaspa kHeavyHash pool overview](https://app.hashly.net/projects/kaspa?algorithm=kHeavyHash) returned the following source snapshot at **7 Dec 2026 21:55 UTC**:

| Metric / pool | Source-reported value |
|---|---:|
| Network hashrate estimate | 230 PH/s |
| Pools listed | 15 (explicitly a partial list) |
| Sum of available listed pool shares | approximately 81.7% |
| Unrepresented share | approximately 18.3% (unassigned; do not redistribute) |
| F2Pool | 25.5% |
| Humpool | 23.4% |
| ViaBTC | 9.8% |
| K1Pool | 7.2% |
| WhalePool | 4.2% |
| KaspaPool | 3.8% |

**Interpretation is intentionally withheld.** Hashly says values may have different observation windows, many pool readings are operator-reported, and its list is partial. These percentages are pool-attribution proxies, not verified physical-owner shares; workers are not necessarily unique miners. Preserve the raw page/snapshot and source time if using it in a later time series.

#### Pool economics and share/template protocols

| Source | Source-grounded detail | Limits / next use |
|---|---|---|
| [Cong, He & Li — Decentralized Mining in Centralized Pools (NBER WP 25592)](https://www.nber.org/papers/w25592) and [Review of Financial Studies publication](https://doi.org/10.1093/rfs/hhaa040) | The model studies risk-sharing, pool fees, miner allocation and cross-pool diversification. Its abstract argues that centralized pools do not necessarily undermine miner decentralization under the model's assumptions, while increasing the mining arms race/energy use. | The model and empirical evidence concern Bitcoin; it is not a Qaspa-specific result and should be compared with the possibility of passive-miner friction, switching costs and operator/template control. |
| [Stratum V2 Job Declaration Protocol](https://stratumprotocol.org/specification/06-job-declaration-protocol/) | JDP supports miner-declared custom jobs. Its spec describes the pool/JDS role in share accounting and reward distribution, with a client-side fallback to another pool or solo mode if a pool rejects acknowledged valid custom work. It distinguishes Coinbase-only and Full-Template modes. | It changes template authority, not underlying hardware ownership or the pool's share/payout role. The spec is Bitcoin-oriented; Qaspa coinbase, DAG reward and PQ payout rules need separate adaptation and qualification. |
| [OCEAN DATUM Gateway](https://github.com/OCEAN-xyz/datum_gateway) | Its README describes templates built from the miner's local Bitcoin node and submitted to the network directly, while a DATUM-supporting pool can coordinate reward splits. The same README states that the current implementation is Bitcoin-only, its protocol is evolving, and the pool still performs block validation in the described current version. | This is a useful responsibility split, not a drop-in Qaspa bridge or evidence that pool accounting/custody is decentralized. Its README also documents stale-work and pool-connection failover caveats. |
| [P2Poolv2 sharechain](https://docs.p2poolv2.org/architecture/sharechain.html), [PPLNS accounting](https://docs.p2poolv2.org/architecture/pplns_accounting.html), [coinbase payouts](https://docs.p2poolv2.org/payouts/coinbase.html) | The docs describe a separate P2P sharechain whose converged view lets nodes validate share payout distributions, plus a PPLNS accounting window and direct coinbase payouts. | This introduces its own consensus/sharechain, reorg, availability and payout semantics. The documented parameters are Bitcoin-specific; the known-attacks page is not a completed security audit. No formula or sharechain is selected for Qaspa. |

#### Qaspa source audit — reward attribution and coinbase maturity (read-only, current master 8 December 2026)

**Exact source snapshot:** `cc6c26cdac4b94893aa173c37cde4cf9a4d49e56`. Relevant current master blobs: `coinbase.rs` `21a1d924`, `bps.rs` `eb8982e9`, `constants.rs` `9fe4009f`, and `params.rs` `7b98ffc7`.

- **Blue mergeset:** `expected_coinbase_transaction` creates an output for each blue mergeset block in the DAA window, paying that block's subsidy plus fees to the script public key carried by that blue block ([coinbase construction](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/src/processes/coinbase.rs#L112-L131)).
- **Red mergeset:** rewards for red blocks are aggregated into one output to the current merging block's miner script. A red block inside the DAA window contributes subsidy plus fees; a red block outside it contributes fees only ([same consensus path](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/src/processes/coinbase.rs#L132-L153)).
- **Maturity:** the current `MAINNET_PARAMS` uses `BlockrateParams::new::<10>()`; the maturity formula is `BPS × COINBASE_MATURITY_SECONDS`, and the configured duration is 100 seconds. That gives **1,000 DAA-score units** for this 10-BPS code profile ([BPS conversion](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/bps.rs#L119-L121), [constant](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/constants.rs#L91), [mainnet profile](https://github.com/qaspa-org/qaspa/blob/cc6c26cdac4b94893aa173c37cde4cf9a4d49e56/consensus/core/src/config/params.rs#L549-L624)). This is a DAA-score maturity predicate, not a blue-score depth or a guarantee of exactly 100 seconds of wall-clock delay.

**Implementation implication for a future pool/accountant:** a pool's "block found" or accepted-share event is not, by itself, an exact realised payout record. Accounting must follow the actual accepted coinbase outputs/UTXOs credited to the configured payout address, preserve outpoint identity/idempotency and the accepting DAA score, and account for blue/red/non-DAA reward rules, maturity and reorgs. This is a source-derived requirement for later design comparison, not an approved Qaspa pool implementation.

**Comparative implementation failure case:** [ZKas pool ADR-0014](https://github.com/firecash/zkas-pool/blob/08eb358b795cf36b3009e607a17438a6ac3ae196/docs/decisions/0014-maturity-tracker.md) records a correction from a found-block/own-coinbase and blue-score-depth model to separate block-colour telemetry and matured coinbase UTXOs credited to the pool address as the realised-reward source, with DAA maturity and outpoint-idempotent allocation. This is project-authored comparative evidence, not an independent audit or Qaspa implementation. Its polling cadence, `--utxoindex` deployment requirement and 600-DAA PPLNS window are not Qaspa decisions.
#### What the collection does not establish

- It does not reveal actual kHeavyHash hardware ownership or the fraction of ASICs that can/will switch to Qaspa.
- It does not establish a Qaspa-specific selfish-mining, DAA-manipulation, fee-sniping, pool-infiltration or share-withholding threshold; Bitcoin studies are attack-taxonomy and simulation-method sources only.
- It does not establish Qaspa's public P2P topology, peer/ASN/hosting diversity or routing resilience; see [RQ-19](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md).
- It does not provide a Qaspa security-budget forecast: D07 parameters, asset price, actual miner costs, fees, block rewards and DAG reward semantics must be modeled together.
- A pool-share snapshot is not an ownership census; a rental listing is not guaranteed attack capacity.
- Stratum V2 Job Declaration and DATUM-style local templates concern work/template authority; they do not cap total hashpower or automatically remove pool payout/custody risk.
- A P2Pool-like sharechain decentralizes some share accounting only if its own consensus, anti-withholding, reorg and payout rules hold; it does not prevent one industrial owner from operating across many identities/pools.
- The GHOSTDAG paper's assumptions must be mapped to Qaspa's selected baseline, parameters and measured network. No paper or market snapshot here yields a Qaspa-safe confirmation depth.

## 4. Existing Qaspa decisions that this research must preserve

- OPEN_DECISIONS §17 currently recommends open fair launch (option A), with slow-start (B) only considered if quantitative simulation shows clear benefit and the owner approves; whitelisted miners (C) change the trust model.
- OPEN_DECISIONS §6 currently recommends solo-first for Stage B, then pool accounting after the PQ reward E2E. Pool accounting is P1/later in the MVP plan.
- D17/R19 require explicit hashrate assumptions, confirmation guidance and honest limits. No finite depth is a universal guarantee against sustained dominant effective hashrate.
- D07 owns monetary/emission/difficulty parameters; D18 owns measured throughput/bandwidth/reward budget. RQ-18 informs these existing decisions; it creates no D20.

## 5. Research outputs expected before a recommendation

1. A source ledger with pinned primary references, dates, units and source-quality labels.
2. A synchronized historical baseline for network hashrate, pool attribution, block tags, miner/worker counts and missing-share coverage.
3. A kHeavyHash hardware/rental inventory with model, efficiency, price/availability window and caveats.
4. A quantitative launch model covering small/home miners, large farms, pool switching, rental hash, low initial network hashrate, DAA/GHOSTDAG propagation and reorgs.
5. A pool architecture comparison that separates template control, share validation, reward accounting, payout custody and miner ownership.
6. A payout/reward model that maps candidate pool shares to Qaspa's accepted DAG reward ledger and PQ outputs.
7. A list of what each option cannot solve, followed by a separate owner decision under D17/G9.
8. A D07/D18 security-budget sensitivity model separating subsidy, fees, hashprice, miner operating costs, reward variance and Qaspa DAG reward semantics.
9. A Qaspa-specific attack matrix/simulation for GHOSTDAG, the selected DAA, propagation delay, pool infiltration/withholding and controlled reorgs; imported Bitcoin thresholds are not accepted as results.
10. A multi-operator P2P bootstrap, topology and propagation evidence package under [RQ-19](NETWORK_BOOTSTRAP_AND_ROUTING_RESILIENCE_2026-12-08.md).
11. A pool implementation comparison grounded in open-source Kaspa code and operator documentation: template authority, share validation, DAA/blue-score/maturity handling, payout accounting, custody, failover, observability and known limits.
12. A launch-mechanism evidence matrix distinguishing no-premine/open start, slow-start issuance ramp, difficulty ramp, ASIC-resistance attempts and identity/whitelist caps; record original goals, side effects, trust assumptions and evidence without selecting one.

**Until those outputs exist:** do not select a pool protocol, promise equal hashrate distribution, introduce whitelist/identity mining, alter PoW, change emission/difficulty, or create a pool implementation branch. Continue existing solo/ASIC/reward E2E work under Phase 2.
