# RQ-18 — Mining launch distribution, pool concentration and PoW attack economics

**Status:** source collection v1, 8 December 2026. The additional source notes below were checked against primary project/paper pages and market-source snapshots on 8 December; they remain non-conclusive. **No recommendation or design selected.** This dossier gathers and classifies sources before a deeper comparison. It does not add a D-item, MVP package, implementation assignment, CI gate or approved consensus change.

**Existing authority:** [QASPA MVP](../QASPA_MVP.md), [OPEN_DECISIONS §6 and §17](../OPEN_DECISIONS.md), [D07/D17/D18](../DECISION_REGISTER.md), [R19/R20](../RISK_REGISTER.md), [Phase 2](../phases/PHASE_2_MINING_NETWORK.md), [Launch Readiness Checklist](../LAUNCH_READINESS_CHECKLIST.md).

## 1. Why this is a separate research direction

Qaspa's current accepted direction is open kHeavyHash participation, no hidden premine, reproducible public genesis and a solo-first Stage B reward path. Pool accounting is currently P1/later after the PQ reward E2E. That sequence is **not** a conclusion that solo-only public Mainnet is optimal.

The concern has several distinct layers that must not be conflated:

1. **Hashpower ownership:** which people/companies control the physical ASICs, hosting contracts and electricity.
2. **Pool/operator concentration:** which pool servers aggregate miners' shares and submit blocks under a common coinbase tag.
3. **Template authority:** who selects transactions and constructs the block template; this can be the pool, the miner, a local node or a separate template provider.
4. **Share accounting and payout custody:** who measures work, decides accepted shares, calculates payouts and holds funds before payment.
5. **Consensus security:** how much effective hashpower can be mobilized, rented or redirected; how propagation, DAA and GHOSTDAG react to it.
6. **Initial distribution:** who can access software, hardware, power, hosting and the public start at the same time.

A pool's observed block share is not a direct measurement of the ultimate hardware owner. A pool can aggregate independently owned miners who may switch; one farm can split its hashrate across several pools. A template-selection protocol can reduce pool control over block contents without reducing the total hashpower held by one industrial operator. A decentralized payout/sharechain can change accounting and custody without imposing a cap on physical hashrate. Each property needs separate evidence.

## 2. Research questions — collect evidence first

### RQ-18A — Fair launch and initial distribution

- What does “fair launch” mean for Qaspa in measurable terms: no premine, equal public start time, no privileged early access, accessible mining software, distributed ownership, or some combination?
- How do launch announcement lead time, genesis publication, miner software availability, initial difficulty and emission schedule affect early access?
- Would a slow-start emission or difficulty ramp change incentives in a way that actually improves participation, or simply give large miners more time to deploy? What simulations and adversarial assumptions are needed?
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

### Hardware and hashrate market

| Source | Type / what it contributes | Limits for Qaspa |
|---|---|---|
| [BITMAIN KS7 official product page](https://i.bitmain.com/product/detail?pid=00020260117112013790E51Wz5930608) | Manufacturer-listed kHeavyHash model, nominal 40 TH/s, 3,080 W and 77 J/TH; useful for an exact model-specific test matrix. | Vendor specifications/availability are not independent measurements or evidence of how many units are shipped/operating. Recheck before each snapshot. |
| [BITMAIN KS5 official specifications](https://support.bitmain.com/hc/en-us/articles/29471533336345-KS5-Specifications) | Earlier kHeavyHash model and nominal hashrate/power profile; supports generation and efficiency comparisons. | Does not measure real-world fleet distribution or current secondary-market capacity. |
| [IMF Working Paper — What Drives Crypto Mining? Evidence from Hardware Imports (July 2026)](https://doi.org/10.5089/9798229051736.001) | Recent trade-data method using ASIC export/import records across 45 countries; relates mining activity to hardware costs, electricity prices and climate. | Country-level trade proxy is not direct pool/hash-owner attribution and is not kHeavyHash-only. |
| [Bitcoin: A Natural Oligopoly (Management Science, 2022)](https://doi.org/10.1287/mnsc.2021.4095) | Economic model of mining hardware manufacture/ownership; studies how small operating-cost asymmetries can concentrate hardware ownership and why efficient manufacturers may also mine. | Bitcoin-era model and hardware market, not a Qaspa launch forecast; use to formulate ASIC ownership questions, not as a numeric prediction. |
| [Kaspa Mining Wiki](https://wiki.kaspa.org/en/mining) | Ecosystem overview of kHeavyHash mining, supported miners and mining operation. | Community-maintained; verify hardware claims against manufacturer docs and real device tests. |
| [NiceHash kHeavyHash marketplace](https://www.nicehash.com/algorithm/kheavyhash) | Evidence that kHeavyHash has a rental/marketplace channel; useful for recording availability, order depth and prices at a timestamp. | Marketplace UI/quotes are volatile; a listing is not guaranteed fillable capacity, and an old snapshot is not current attack economics. |
| [Kaspa REST API documentation mirror](https://kaspa.coin.ledger.com/docs) — GET /info/hashrate, GET /info/hashrate/history, GET /info/kaspad | Identifies public network hashrate and history endpoints to collect time-series baselines. | The documentation host is a mirror; query the actual API, archive raw responses and verify method/units/source revision. |

### Pool statistics — operator data and observability caveats

| Source | Snapshot / use | Limits |
|---|---|---|
| [Hashly Kaspa pool overview](https://app.hashly.net/projects/kaspa?algorithm=kHeavyHash) | Snapshot retrieved 7 Dec 2026 21:55 UTC: network estimate 230 PH/s; 15 listed pools; available pool shares sum to about 81.7%; page identifies operator-reported readings and says its list is partial and not rescaled to 100%. | Different pools can have different observation times/windows; remaining 18.3% is unassigned, not a pool. Not a complete or audited ownership map. |
| [MiningChamp Kaspa pool telemetry](https://miningchamp.com/coin/kaspa) | Separate telemetry source exposes network hashrate and a subset of verified pool endpoints; useful for cross-source comparison. | Coverage differs from Hashly and may omit most operators. Do not combine percentages or treat the listed pools as the whole network. |
| [D-Central Bitcoin Pool Centralization Tracker](https://d-central.tech/bitcoin-pool-centralization/) | Secondary Bitcoin snapshot/methodology, updated 6 Aug 2026: 23 identified pools; Nakamoto coefficient 3; HHI 1,516; top pool 26.8%; top three 61.5%; 4.59% of attributed hashrate on pools that permit miner-built templates. Useful as a candidate measurement schema. | It explicitly says template capability is not proof of actual miner use; coinbase-tag attribution is a proxy; 1.1% was unknown. Bitcoin only, not Qaspa. |
| [D-Central Bitcoin Mining Pool Database](https://d-central.tech/data/mining-pool-database/) | Secondary comparison of 23 pools with payout scheme, fee, custody, minimum payout and reported SV2/template support; network share is sourced from a separate block-attribution tracker (snapshot 6 Dec 2026). | Fees and feature support can change; verify every claim at each pool's official docs. It is not a neutral audited registry or Qaspa pool survey. |
| [D-Central Stratum V2 Deployment Tracker](https://d-central.tech/stratum-v2-deployment-tracker/) | Secondary snapshot of SV2 transport and Job Declaration adoption, including which pools/firmware actually support miner-built templates. | Verify against official SV2/pool/firmware sources. Adoption snapshot is Bitcoin-only and dated mid-2026. |
| [K1Pool Kaspa statistics](https://k1pool.com/pool/kaspa) | Operator-reported pool hashrate/worker and block data; useful as one independently sourced pool series. | One operator's own feed cannot independently establish network totals or unique hardware ownership. |

The Hashly pool snapshot and conflicting Mining Rig Rentals captures are data-quality examples, not concentration or attack-capacity conclusions. The D-Central tracker is included as a measurement-method source, not as Qaspa network data. Pool shares, reported hashrate, worker counts and actual hardware ownership are different measurements. Preserve each source's raw value, unit, observation timestamp, update time, sampling window and unknown coverage.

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
| [BITMAIN KS7 official shop listing](https://shop.bitmain.com/product/detail?pid=00020260117112013790E51Wz5930608) | KS7 kHeavyHash listing: 40 TH/s, 3,080 W, 77 J/TH. | Manufacturer specification, not independent field measurement or proof of deployed fleet size. |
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

#### What the collection does not establish

- It does not reveal actual kHeavyHash hardware ownership or the fraction of ASICs that can/will switch to Qaspa.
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

**Until those outputs exist:** do not select a pool protocol, promise equal hashrate distribution, introduce whitelist/identity mining, alter PoW, change emission/difficulty, or create a pool implementation branch. Continue existing solo/ASIC/reward E2E work under Phase 2.
