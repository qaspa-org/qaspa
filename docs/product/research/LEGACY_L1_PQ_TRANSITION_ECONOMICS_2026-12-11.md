# Legacy L1 post-quantum transition debt and monetary continuity

**Research snapshot:** 11 December 2026. **Status:** non-normative strategic evidence dossier; not a price forecast, investment recommendation, protocol specification, launch gate or independent cryptographic audit.

**Owner thesis being investigated:** Existing large networks may face a discontinuity in ownership, financial sovereignty, governance legitimacy and economic credibility when replacing their original cryptography. Qaspa treats the initial classical-wallet migration liability as a major structural risk to the monetary contract, not merely a software-upgrade cost. Mandatory migration backed by loss of spendability is a fundamental negative for financial sovereignty, even when enforced through a public consensus rule. A new network designed for post-quantum ownership from genesis avoids the initial classical-wallet migration liability. A wave of new PQ-native chains could follow or precede incumbent migrations. Qaspa's intended differentiation is a clean PQ genesis, PoW/blockDAG, fair launch and later optional receiving privacy.

**The design conclusion is firm: do not inherit this initial monetary liability.** A practical break of classical authorization without sufficiently complete migration can break exclusive ownership and disrupt established wealth distribution even if nominal issuance stays unchanged. Whether an incumbent actually suffers that outcome or survives a successful migration remains an empirical question; this is not a claim of a demonstrated present-day quantum theft or inevitable collapse. The dossier preserves the strongest evidence, objections and falsification criteria. Do not turn it into a protocol decision, add an RQ/D-item or represent a draft proposal as deployed consensus.

## 1. Executive findings

1. **Adding a PQ verifier is not completing a migration.** Every remaining classical authorization route, validator identity, proof system, bridge and wallet recovery path has to be evaluated independently.
2. **Legacy ownership is the hard problem.** If a historical credential ceases to distinguish the owner from a forger, preserving the old rule and preserving exclusive ownership become different objectives. A rescue rule needs additional owner-specific evidence. For some legacy keys there is no known universally applicable independent evidence.
3. **The economic consequences are real but conditional.** A legacy freeze changes spendability without necessarily changing total issuance; unauthorized recirculation redistributes already-issued coins and can increase economically available supply. Neither alone proves a violation of the nominal cap or a future price collapse.
4. **There is a genuine public debate.** Bitcoin BIP-361 proposes a sunset and discusses abandoned supply; Ethereum EIP-8425 specifies a freeze and admits unsupported recovery cases. Solana and XRPL have explicit contingency recovery tracks; BSC documents resource costs and multi-stage migration.
5. **The threat is not hypothetical in the sense of being mathematically invented, but the timing is uncertain.** No cited evidence establishes a publicly demonstrated practical break of production elliptic-curve signatures on these chains. Engineering should respond before such a break, not predict a date from a resource-estimation paper.
6. **Qaspa avoids the initial legacy migration problem only if the independent public genesis actually enforces PQ spending for all monetary outputs.** It does not thereby prove the security of inherited state commitments, mining, implementations, key entropy, wallets or future cryptographic migrations.
7. **Incumbents have powerful counterweights:** existing users, liquidity, custody, mature applications, security budgets, client teams and the ability to retain account identity while changing authorization. Competition must be evaluated on completed, independently qualified products rather than a list of promises.
8. **A forced migration is a sovereignty cost, not merely an operational cost.** A holder who retains the original authorization material but loses all usable spending paths after a deadline has suffered a real loss of control, irrespective of whether the rule was adopted by a decentralized process. The owner considers this a major reason to prefer a new PQ-native monetary history. See §3.4 and §13.4 for the value judgment, evidence, counterargument and design boundaries.

## 2. Scope, evidence hierarchy and selection

Top five by market capitalization **among native, non-stablecoin L1 assets**, not the top five of every token type: BTC, ETH, BNB, XRP, SOL. The 11 Dec 2026 [CoinGecko listing][M1] showed these at overall positions 1, 2, 5, 6 and 7 respectively, with USDT and USDC excluded. The ranking is intraday and the linked market page is mutable; omit unpinned price/capitalization amounts. It is a selection method, not an exposure calculation. The five span UTXO PoW, programmable PoS/EVM and account-based validator systems. NEAR is an additional production migration example because it motivated this investigation; Kaspa is a Qaspa-specific comparison, not a sixth ranked case.

Evidence labels used below:
- **Specification / current behavior:** protocol rule or official documentation. A proposed specification describes its proposed behavior only.
- **Measured:** numbers from a named implementation/test, not necessarily an independent replication or a mainnet outcome.
- **Roadmap:** target or proposed design, not an activation.
- **Community position:** attributed statement by a participant, not a vote, survey, legal ruling or community consensus.
- **Inference / scenario:** our analysis of consequences conditional on a defined premise.

Primary proposal repositories, original discussion threads, official engineering reports and standards outrank promotional or derivative reporting. Market data is secondary. All public sources below were inspected in this research session; mutable documents may change. Dates in headings refer to events or publications, not assumed activation dates. No secrets, operational attack steps, live exploitation or user-level key collection are part of this research.

## 3. The underlying ownership discontinuity

### 3.1 What quantum risk does and does not mean

NIST finalized ML-DSA (FIPS 204) in August 2024 [C1]. The 2026 peer-reviewed Google Quantum AI / collaborating researchers' work surveys reduced estimated resources for breaking elliptic-curve cryptography and consequences for signatures, consensus and long-lived assets [C2]. It is a resource-model study, not a demonstration that an attacker has a machine capable of doing so. The 2 Dec 2026 ONCD/NSA/CISA statement urges accelerated infrastructure hardening while explicitly distinguishing recent AI-related discoveries from an immediate widespread compromise [C3].

For a classical public-key scheme affected by Shor, the security premise is that a public verification credential does not confer private signing authority. Once that premise fails at practical cost, a valid old-format signature no longer establishes that the historic owner authorized a transaction. An immutable ledger cannot, from such a signature alone, distinguish two parties who can both satisfy the rule.

Hash commitments, PoW, lattice signatures and proof systems require different security analyses. Revealing a public key is not equivalent to revealing a seed. A genuinely independent high-entropy secret, already committed recovery key or recovery proof may preserve an asymmetry between owner and forger. A hidden public key can postpone exposure but cannot replace a quantum-resistant spend rule. Do not extrapolate a curve break into a blanket failure of all hashing or all PoW.

### 3.2 Why software updates cannot automatically repair every old wallet

A protocol can add new keys and sometimes preserve the exact account/address and all existing contract state. Custodians may rotate keys on behalf of many customers. Users do not necessarily have to transfer coins, log into a particular website or purchase a new token.

But neither a software update nor a consensus vote can invent a new private secret exclusively known to an unknown historical owner. Lost or destroyed backups, raw-key imports, unsupported derivation paths, inherited wallets, offline signing devices and unreachable signers may lack the information required by a replacement authorization rule. Some people are alive and hold a previously sufficient key, yet cannot satisfy a new predicate. A missing seed is not proof that coins are abandoned.

A bounded impossibility argument: if the only admissible historical authorization evidence is now equally available to an owner and a forger, a deterministic validator given that same evidence has no information with which to prefer the owner. This is an indistinguishability argument under that premise, not a theorem that all conceivable recovery approaches fail. Additional independent evidence, commitments or adjudication can change the premise.

### 3.3 The policy choices

| Legacy treatment | Security gain | Monetary/property downside |
|---|---|---|
| Leave classical spendability unchanged | No forced lockout | Exclusive historic ownership may fail after a practical break |
| Sunset/freeze old signatures | Reduces forgery-based loss after activation | Some otherwise valid holders may be unable to spend |
| Cryptographic rescue | Preserves eligible ownership without trusting an old signature alone | Coverage, proof cost and long-term soundness; unsupported wallets remain |
| Throttled legacy redemption | May limit immediate market flow | Does not by itself restore historic ownership; creates allocation and timing questions |
| Reassign/burn/treasury allocation | Can make residual balances inaccessible or redirect them | Changes access or distribution; legitimacy, legal and governance dispute |
| Off-chain or discretionary adjudication | May consider additional evidence | Trust, privacy, inconsistent rulings, fraudulent claims, jurisdiction and finality concerns |
| New chain/snapshot | Can design new rules | Deciding which claimant receives copied balances recreates migration problem; a fresh fair launch is different |

These categories can be combined. Freeze is not necessarily confiscation in a legal sense; that depends on jurisdiction, remedies and facts. A frozen balance is not necessarily a burned balance. A lost key is not necessarily a lost seed. No legal or investment conclusion is implied.

### 3.4 Decentralization, financial sovereignty and the right to remain offline

**Qaspa's position (11 Dec 2026):** a monetary system should be judged by who actually controls validly acquired funds over time, not only by the number of nodes or the distribution of block production. A balance without an independently usable spending path does not deliver financial sovereignty. A deadline under which genuine holders can permanently lose an existing spending path is a serious failure of the self-custody promise. Avoiding this initial forced-migration liability is a first-order reason to build a clean PQ genesis, and a major competitive advantage for Qaspa's intended monetary architecture.

There are three different questions often conflated under the word decentralization:

| Dimension | Question | Why a compulsory migration matters |
|---|---|---|
| Consensus and verification | Can independent participants validate and enforce the same rules? | A signature sunset may still be verified by many independent nodes; that does not resolve the loss of old authorization. |
| Governance and rule neutrality | Who proposes, adopts and can alter the eligibility of historical claims? Are rules general, predictable and publicly auditable? | An emergency cutoff, rescue predicate or allocation rule places a consequential property decision in the hands of the upgrade process. That may be collectively adopted rather than centrally imposed. |
| Financial sovereignty | Can a legitimate holder exercise control without another party's discretionary consent or a deadline that destroys access? | Previously sufficient credentials may become unusable; recovery may require evidence, devices or services not previously necessary. |

A network-wide rule that rejects a broken signature scheme is not the same as a selectively administered blacklist. A protocol can enforce the first without introducing a single administrator. Conversely, a discretionary recovery approver, address-specific exception or authority to reassign balances would add a different trust relationship. Do not infer any particular network has such unilateral powers merely because it has a migration roadmap. Also distinguish node-level transaction rejection, wallet-service refusal, custodian freezes and changes to consensus validity.

The concern is sharper for money than for a conventional software service. An offline wallet is not an inactive subscription. People may legitimately hold value for decades, move infrequently, use a cold device no longer supported, rely on an inheritance arrangement or lack timely access to connectivity or expensive proof generation. A missing migration transaction says nothing definitive about whether an owner has consented to lose the asset. Advance notice, multiple years to migrate and an audited open recovery implementation can reduce exclusion, but cannot supply a missing independent secret or guarantee that every genuine owner can act.

A chain may continue operating and maintain a nominal monetary cap while changing the **effective conditions of ownership**. If preservation of access depends on coordinated emergency decisions, narrowly supported recovery proofs, off-chain approvals or custody-provider intervention, holders bear new burdens. Inaccessible small balances and long-tail wallets matter even if large institutions migrate most economically relevant value; aggregate-value success is not individual ownership success.

#### Evidence and criticality across the five networks

| Network | Documented pressure on ownership continuity | What Qaspa considers the decentralization/sovereignty concern | Status boundary |
|---|---|---|---|
| Bitcoin | BIP-361 proposes a phased legacy-signature sunset; no known rescue covers every historical output class [B2]. Direct dissent rejects consensus-level interference [B4]; a co-author addresses the conflicting ownership and system-security objectives [B6]. | A formerly sufficient key may cease to confer a spending path; miners, users, nodes and custodians would have to coordinate over the treatment of historical claims. | Draft; no enacted PQ cutoff or proven future fork in this dossier. |
| Ethereum | EIP-8425 proposes rejecting classical protocol signatures at a cutoff, preserving state and adding limited seed-proof recovery [E1]; original forum discusses the emergency response and objections [E2]. | Holding a balance and even the original leaf key may no longer be enough. Some contracts can lose their only authorization path. A proof-based route can remain permissionless but has meaningful eligibility and resource barriers. | Draft with unset activation time; not evidence of current freezing. |
| BNB Chain | The earlier Beacon Chain final sunset permanently excluded specified unbound token and small staking-balance classes [N7]. The FAQ describes a ledger snapshot and governance proposal setting a recovery Merkle root and approver account; later tooling changes are documented [N8][N9]. | A real transition demonstrates that access can depend on a cutoff, the eligibility rules and successor recovery infrastructure. Inspect approval powers separately; do not infer a centralized PQ freeze from this non-PQ example. | Historical implemented migration, not a future PQ-mainnet policy. |
| XRP Ledger | Ripple's published Q-Day contingency explicitly anticipates rejecting classical signatures and migrating funds; seed-based ownership proofs are an explored solution [X1]. Native key rotation can preserve account identity [X2]. | Rotation helps active holders but does not establish universal access for inactive or unsupported holders after retirement. | Official contingency roadmap, not an activated amendment or measured loss. |
| Solana | Seed-derived authorization can support proof recovery; imported-key users require another approach [S1][S2]. Developer discussion exposes unresolved dormant-account and proof/fee questions [S5]. | A permissionless rescue must be available to different legitimate wallet classes; tool compatibility and practical ability to migrate are separate from cryptographic proof existence. | Research, roadmap and individual proposal; no adopted blanket freeze shown. |

BNB's official FAQ is especially informative because it does not merely describe a theoretical risk: it identifies unmirrored/unbound BEP2/BEP8 tokens and certain residual BEP153 staking amounts as permanently unrecoverable after the non-PQ cutoff. It also records a governance-mediated recovery setup. This supports the plausibility of real exclusion and long-tail recovery dependency, not a claim that every migration requires a trusted approver or that those restrictions apply to current BNB PQ plans.

#### The strongest counterargument

The choice is not between a perfectly free status quo and an unnecessary restriction. Under a practical classical-signature break, permitting the compromised authorization indefinitely can itself destroy exclusive ownership, including for people who never agreed to any change. A publicly reviewed, general cryptographic sunset with a long transition period and permissionless, independently verifiable recovery may be the least harmful response. The pro-sunset case is explicitly discussed by Jameson Lopp [B6], a co-author of BIP-361. Freezing is not necessarily reassignment of value, and there is no evidence here that every legacy network must resort to targeted administrative freezes.

That counterargument explains why incumbent developers face a genuine dilemma rather than simply making a bad choice. **It does not remove the original architectural debt.** They need to alter the authority over previously distributed money or accept the security consequences of keeping a vulnerable authorization rule. Our preference is not to create that initial dilemma at genesis.

## 4. Bitcoin (BTC): UTXO ownership, lost coins and the monetary contract

**Primary evidence:** [BIP-360][B1], [BIP-361][B2], [Bitcoin development mailing list: Hourglass V2][B3], [Light's alternative][B4], [PWLR discussion][B5], [Lopp's migration-debate synthesis][B6].

### 4.1 Technical and activation status

BIP-360 introduces a Merkle-root script output that removes Taproot's exposed key path. Its security section distinguishes prolonged exposure from exposure during spending. It does not itself introduce a PQ signature. Outputs with permanently public keys and some reused keys are a different exposure class from outputs whose spending key remains hidden.

BIP-361 is a **proposal**, not an activated migration. It depends on a PQ output capability. Its phased sunset would first restrict new vulnerable destinations, then restrict classical spends using a rescue protocol; the second stage is proposed roughly five years after activation. Check the current draft's block heights/conditions before using that timing. The authors report that over 34% of issued BTC had exposed public keys as of 1 Mar 2026. This is the proposal authors' dated estimate, not a calculation we replicated, a lost-coin estimate, a current theft forecast or a value of permanently inaccessible coins.

The draft expressly acknowledges that no rescue asymmetry is presently known for old P2PK outputs and discusses Hourglass as a separate proposal. Its proposed rescue for some BIP-32 wallets relies on additional hierarchical key knowledge; eligibility is not equivalent to possessing any valid leaf key. The authors leave actual coverage open.

### 4.2 Community objections and alternatives

- **Property rights:** in the May 2026 Lost and Found mailing-list contribution, Light rejects intervention in legacy spendability at consensus level and proposes an application-layer alternative [B4]. This is direct evidence of dissent, not a claim that most Bitcoin users agree.
- **Redistribution and throttling:** Hourglass V2 (10 Feb 2026) aims to limit aggregate movement from affected P2PK outputs [B3]. It trades instantaneous liquidation risk for delayed access; it cannot prove that the first claimant is the original owner.
- **Miner-directed alternative:** a December 2026 PWLR draft discussion [B5] proposes routing restricted legacy redemption into mining-related rewards instead of leaving all such value frozen. The author raises pool bargaining, timing and owner exclusion. This illustrates why a dispute can be about the allocation of already-issued value rather than only signature design.
- **Legitimacy and ownership dispute:** Jameson Lopp's 17 Sep 2026 essay [B6] reviews both sides and frames the conflict between retaining owners' valid spending rights and preventing a systemic quantum-driven redistribution. It is valuable evidence that this tension is recognized by a sunset proponent, not merely by competing projects. It is an author's analysis, not community-wide agreement or an enacted rule.
- **Counterargument:** BIP-361's stated objective is to protect ownership and avoid a windfall for parties with early quantum capability. A known migration window and a widely available rescue could reduce both risk and loss. BIP-360 supplies a narrower, less disruptive protection step.

### 4.3 Economic exposure

The issuance cap can remain exactly the same while economically available float changes. If dormant balances become spendable by unauthorized parties, market supply assumptions and wealth distribution may change; a coordinated freeze produces the opposite availability effect. Neither direction predicts price by itself.

PoW security revenue is denominated partly in BTC. A sustained drop in fiat purchasing power or fees can reduce miner revenue and alter mining participation. Larger authorization data also competes for scarce block space; a mass migration can coincide with fee increases or time-bound channel/contract obligations. Lightning, timelocks and multi-party scripts cannot be treated as ordinary single-key UTXOs.

The strongest concern for the Qaspa thesis is not a number of allegedly lost BTC. It is the absence of an agreed treatment that can simultaneously retain every historical authorization rule, exclude all forgeries after a practical break, and guarantee access for every genuine holder without extra evidence.

**What would weaken the thesis:** independently validated rescue coverage for the value and wallet types actually at risk; a long, effective migration period; quantified fee/capacity headroom; broadly accepted residual policy; continued liquidity and robust miner security funding.

## 5. Ethereum (ETH): frozen EOAs, smart-contract dependencies and consensus

**Primary evidence:** [EIP-8425][E1], [Ethereum Magicians discussion][E2], [EF transition][E3], [EF plan][E4], [EF FAQ][E5].

### 5.1 Recovery and freeze design

EIP-8425, created 27 Sep 2026, is a **Draft** emergency-response design. It contemplates migration to successor wallet code at the same address under EIP-8298, followed if activated by a cutoff for protocol-validated secp256k1 signatures. Existing state is retained. A qualifying owner can submit a proof of the original BIP-32 seed and derivation path to recover authorization. The draft also removes the ecRecover precompile. The activation timestamp remains TBD, and its Motivation explicitly leaves the choice of whether to activate, the timing and alternative responses to a separate decision.

| Historical evidence | Under this particular draft |
|---|---|
| Original supported seed and complete derivation path | Eligible in principle, subject to state and proof conditions |
| Seed phrase without necessary BIP-39 passphrase | Insufficient unless the actual seed can be recovered |
| Only an individual private key or xprv | Must migrate before cutoff; not a supported post-cutoff rescue |
| Non-BIP-32 derivation | Not universally covered |
| Already-installed regular successor code | Seed rescue ends; successor's rules govern |
| Lost seed and key | No new authorization is created by the draft |

An address-preserving route is significant progress; a holder need not move every asset into a new externally owned account. The restriction is nevertheless a change in the conditions under which existing assets are controlled.

### 5.2 Published reference measurements, not future mainnet fees

| EIP-8425 reference case | Result |
|---|---:|
| Succinct proof | 222,668 bytes |
| RECOVER frame data | 222,760 bytes |
| Generation + verification, Apple M2 Max, two-step test path | 17 min 38 s |
| Peak prover RSS | 6.96 GiB |
| Median reference verification | 11.66 ms |
| RECOVER calldata floor | 14,256,640 gas |
| Zero-value VERIFY + RECOVER floor, before sponsor data/signatures | 14,269,590 gas |

Source: the draft's Rationale and Reference Implementation [E1]. The gas floor is not a gas-price prediction; the benchmark is not a phone benchmark or a final multi-client measurement. A full proof generation time for the long 255-step guest case is not published. Hardware wallet support and seed isolation matter: external proving can introduce custody risk. The draft explicitly leaves full quantum knowledge soundness and independent review of the proving stack unresolved. It identifies two distinct security limitations: the 160-bit address permits an idealized generic quantum preimage cost of about 2^80 queries, while the current FRI profile has a conjectured 97-bit target, not a proven full-protocol quantum bound. These are different security games, not hardware cost estimates or a prediction of compromise. Actual seed entropy also matters. As of November 2026 the proposal notes that Ethereum has no active native verifier for this recovery statement [E1].

### 5.3 Community criticism

In the Ethereum Magicians thread [E2], participant TrentwilliamH (28 Sep 2026) argues that an unresolved owner should not be treated as ownerless or have value reassigned, and objects that disabling the only original spending condition changes practical ownership. This is a direct normative objection; it is not a court decision. The competing argument is that leaving a broken signing condition active exposes assets to forgeries. Preserving balances while allowing future recovery is different from either burning them or guaranteeing that every person can recover.

In the same thread (25–26 Sep), SergeevDmitry and chugarchugarr point out that a recovery commitment made before a public cutoff does not necessarily establish that its registration preceded a private compromise. The disagreement is not only over whether to freeze; it is also over what constitutes trustworthy authorization evidence when the first public proof of a break can lag its actual availability [E2]. This is a design concern, not evidence of an existing quantum compromise.

The concern extends to long-lived delegated accounts, retained contract storage and wallets whose authorization/recovery rules differ. The required economic denominator is **affected value and ability to recover**, not the number of addresses or an assumption that every dormant EOA is lost.

### 5.4 The application and consensus migration

EF's transition inventory [E3][E5] separates ECDSA-based account authorization, BLS validator votes and KZG data commitments. Each needs a matching replacement. Applications may independently verify classical signatures; modifying one native precompile neither automatically upgrades these applications nor ensures that every withdrawal path remains usable.

Ethereum's live roadmap [E4] reports consensus PQ devnets from 27 Nov and 8 Dec 2026 and an execution devnet from September. Its current target is H1 2027, with review in January. The plan's proposed PQ Gasper route would exit validators without registered successor keys; the alternative PQ Orbit route trades aggregation dependency for a limited attester set and explicitly acknowledges temporarily reduced economic security. Neither is a completed validator migration or the final chosen fork [E4]. Targets, scoped upgrades and a complete retirement of legacy authority are different states. The roadmap also gives a much lower estimate, around **0.1% of ETH supply**, for long-dormant likely abandoned ETH than broad claims of mass stranded supply might suggest. That estimate is not all exposed ETH, not an independently verified freeze-eligibility count, and not directly comparable to BTC's exposed-key fraction.

Economic concerns include DeFi collateral/withdrawals, bridge and oracle authorization, staking/validator security, sponsor and recovery fees, and changes in liquidity across L1/L2. A protocol that preserves account identity and contract state could mitigate much of the direct migration cost. Whether it achieves that at scale remains an empirical question.

### 5.5 Historical governance analogues (not PQ incidents)

Ethereum has already experienced two distinct choices about historical asset access. Its official fork history [E6] dates the DAO-related corrective fork to 20 July 2016: the intervention was adopted on Ethereum, while dissenting miners continued on Ethereum Classic. This is a real precedent for network fragmentation over a disputed state remedy, not a forecast that a PQ freeze will create the same outcome. EIP-999 [E7], created April 2018 and now Withdrawn, proposed restoring shared wallet code so owners of dependent multisignature wallets could regain access to otherwise inaccessible funds. The proposal's withdrawal establishes that this particular remedy did not become an adopted EIP, not that all future recovery is impossible. Together these cases demonstrate that preserving balances and preserving a usable spending path are distinct, and that an economically material remedy can require controversial governance even without a quantum computer.

**What would weaken the thesis:** audited recovery covering high-value account classes and contract dependencies; cheap device-safe proving; actual opt-in adoption followed by a legitimate and minimally disruptive cutover; qualified consensus and data-commitment replacements; retained application liquidity.

## 6. BNB Smart Chain (BNB): measured cost of retrofitting high throughput

**Primary evidence:** [14 May 2026 migration report][N1], [BEP-713 draft and discussion][N2], [BEP-736][N3], [3 Dec roadmap announcement][N4], [10 Dec New L1 devnet notice][N5].

### 6.1 What the engineering experiment measured

The May BSC report tests ML-DSA-44 transactions and a pqSTARK-based vote aggregation alternative.

| Quantity | Classical / PQ experimental result |
|---|---|
| Typical transaction bytes | 110 B / about 2.5 KB |
| Public key bytes | 64 / 1,312 |
| Signature bytes | 65 / 2,420 |
| Block data at stated transfer workload | about 130 KB / about 2 MB |
| Native transfer TPS | about 40% lower |
| Native transfer million gas/s | about 50% lower |
| Mixed workload TPS | about 35% lower |
| Mixed workload million gas/s | about 22% lower |
| Median finality | 2 slots in both cases |
| Native transfer cross-region finality P99 | 2 slots / 11 slots |
| Vote-proof aggregation | reported compression about 43:1 |

These are author-reported measurements under the tested configuration, not general limits of ML-DSA or Qaspa measurements. The report identifies block data/propagation rather than nominal gas limits as a bottleneck. The unchanged median must not hide the measured 5.5× P99 increase for native transfers; the report attributes that tail effect to cross-region propagation. This does not establish a permanent increase on a subsequently optimized network. Approximate byte figures and its workload-specific multipliers are not all directly comparable. Efficient proof aggregation is a positive result; it does not remove the transaction data cost.

### 6.2 Live roadmap and critical points

The September BEP-713 is still an open draft. The December update lays out native PQ verification first, then transport, account/node/validator keys and finally remaining consensus/proof systems. The initial smart-account path is opt-in; address-preserving registration is later, and the announcement did not supply a mainnet activation date. Testnet tools were targeted in 4–8 weeks from 3 Dec.

The BEP's own inventory includes EVM authorization, node transport/discovery, validator votes, BLS aggregation, blob commitments and cross-chain verification. This is evidence of a broad compatibility surface rather than evidence of a particular attack or a future halt.

A higher per-operation data burden can increase infrastructure cost, alter resource-based fee economics, reduce throughput under unchanged limits and disproportionately affect smaller nodes. Counterweights include optimized cryptography, account-stored keys, caching, fee policy and proof compression. Qaspa must also pay real PQ bandwidth and validation costs; starting fresh removes retrofitting debt, not physics.

The 10 Dec separate New L1 Devnet-3 notice calls for migration of **test tokens** before the 14 Dec reset. It demonstrates explicit state-transition logistics on a disposable devnet, but is **not** evidence of a mainnet BNB freeze or lost real assets.

In the BEP-713 thread, MuncleUscles (8 Dec 2026) identifies unfinished or research-dependent work and offers formal verification of account key binding, classical retirement, verifier conformance and consensus/data commitments [N2]. This is direct engineering discussion of open assurance work, not opposition to the roadmap. The review still found no evidence of a representative anti-freeze consensus in BNB.

### 6.3 Historical evidence: BNB already had a real legacy-chain sunset

This is the closest directly documented operational analogy in the five-chain cohort, but it was **not** a post-quantum transition. BNB's own Fusion history [N6] records the Beacon Chain final sunset on 19 Nov 2024 and shutdown/recovery arrangements in December. The official post-fusion FAQ [N7] explicitly states that unbound BEP2/BEP8 assets and certain small residual staking amounts cannot be recovered after the final cutoff. Eligible bound assets had a recovery path; the original native asset ecosystem continued. This is evidence of a real eligibility boundary, not an estimate of the total lost value or a claim that all BNB became worthless.

The recovery channel itself changed over time. The 4 Mar 2026 sunset announcement [N8] restricts recovery to previously mirrored assets, extends service times from seven days to one month during May–June and announces a move to manual recovery from July. The 1 Jul 2026 self-service guide [N9] documents retirement of the hosted tool and requirements for local software, compatible wallets and gas. Thus a legacy migration can retain an asset's intended 1:1 continuity while leaving some classes permanently inaccessible, imposing new tooling costs on late users, and requiring recovery support years after a cutover.

Do not transplant the Beacon Chain eligibility rules or recovery infrastructure into a future BSC PQ design. The value of this precedent is that the exclusion and long-tail support questions are documented operational realities, not solely theoretical consequences of Shor's algorithm.

**What would weaken the thesis:** a final account migration and residual-wallet policy, independent production-scale throughput/latency/cost measurements, tested compatibility for contracts and bridges, an actual mainnet migration without material user exclusion.

## 7. XRP Ledger (XRP): native key rotation helps, but legacy master authority remains

**Primary evidence:** [Ripple 20 Apr 2026 roadmap][X1], [XRPL key documentation][X2], [XRPL Standards discussion #79][X3], [Confidential MPT specification FAQ][X4], [account reserve documentation][X5].

### 7.1 Existing architectural advantage

XRPL already separates master, regular and multisign authorities. A regular key may be changed without creating a new account, and the master can be disabled. The current documented ordinary signing schemes are secp256k1 and Ed25519. The distinction is important: keeping an old master enabled as a fallback is a different policy from actually eliminating its ability to authorize. Native key rotation reduces disruption; it does not automatically rotate every dormant account or secure every independent signer.

The documentation describes standard seed material of 16 bytes. Any proposed rescue must assess effective original entropy, not infer PQ security from the length of a newly generated verification key. Different derivations, imported keys, forgotten backups and multi-sign rules require distinct eligibility analysis.

### 7.2 Ripple's own contingency plan

Ripple's April 2026 roadmap targets full transition by 2028, with experimentation, hybrid use and validator/custody tests beforehand. It explicitly includes a Q-Day contingency that would stop accepting classical public-key signatures and explores ownership proofs for recovery. The published plan does not establish that every account is recoverable or that the hard shift has activated.

The XRPL Standards Next-Generation Cryptography discussion began in 2022 [X3]. It inventories quantum-sensitive uses beyond wallet signing, including payment channels, validators and peer communications. Treat the thread as historical engineering evidence, not the present status of every item. The confidential MPT specification [X4] acknowledges that its current EC-ElGamal foundation is not quantum-safe; this is an application-design issue distinct from ordinary XRP transfers.

### 7.3 Economic continuity questions

Preserving account identity could retain trust lines, issuer relationships and other state without costly reconstruction. Account reserves, escrow, issued assets, DEX/AMM positions, payment channels and custody agreements make account counts a weak measure of exposure. Recovery coverage must track which balances and control rights remain exercisable, including across issuer dependencies. An inaccessible issuer or admin authority can affect assets owned by other people.

### 7.4 Direct developer criticism of the PQ-signature draft

XRPL Standards discussion #295, authored by Denis Angell, was created in July 2025 and its draft metadata was updated on 20 May 2026 [X6]. Its own sections 8.9–8.11 document an unresolved reference-tool key-derivation disagreement, continued exposure of accounts that do not rotate, and larger transaction/storage demands without a corresponding fee-schedule change. These are draft-level acknowledgments, not an activated amendment.

In November 2026, douglasborthwick-crypto questioned whether internal test-vector agreement establishes actual FIPS 204 conformance; quantova-inc reported incomplete enforcement of PQ-only policy and a mismatch between pre-standard Dilithium and FIPS 204 in an experimental fork. A later inventory comment distinguishes the older experimental fork from the newer XRPL quantum branch and reports missing end-user/validator tooling at inspected revisions. These are participant-reported findings in an evolving draft; this dossier did not reproduce them or establish that they remain present on current code, and makes no production vulnerability claim. They show why independent interoperability vectors, end-to-end policy checks and wallet/device readiness are necessary beyond adding an algorithm [X6].

**Community evidence limit:** these are direct technical objections, not a community vote for or against a freeze. The April contingency is Ripple's published plan, not proof of an adopted XRPL amendment or a prediction of XRP supply loss. No representative dormant-account or unsupported-recovery value estimate was located.

**What would weaken the thesis:** PQ regular-key/validator migration adopted on mainnet, classical fallback safely retired, independent evidence of recovery eligibility and issuer/application continuity, acceptable reserve/fee costs.

## 8. Solana (SOL): broad historical key exposure, but a strong seed-rescue counterargument

**Primary evidence:** [Jump Crypto migration study][S1], [Solana Foundation 3 Dec roadmap][S2], [9 Dec working group][S3], [transaction limits][S4], [developer forum proposal][S5].

### 8.1 Account and validator differences

Ordinary externally controlled signer addresses directly expose Ed25519 public keys. Program-derived addresses are not ordinary keypair-owned wallets and must be analyzed separately through program authority. Current Foundation material describes Ed25519 authorization and BLS12-381 consensus. It distinguishes asset security targeted by 31 Mar 2027 and consensus targeted by end-2027.

Jump's April study argues that a curve break need not disclose the seed from which a conventional Ed25519 signing key was derived. That retained secret can support a recovery proof. This is a substantial counterargument to the claim that legacy migrations cannot work. The December Foundation announcement explicitly distinguishes seed-derived keys from imported keys without a seed and says the latter require a separate path. It is not evidence that all legacy assets are already secured.

The Foundation reports a 4,096-byte v1 transaction format from 15 Sep 2026 (legacy packet payload 1,232 bytes) and an October prototype cluster at 18.5k TPS. This is encouraging measured development reported by the project, not a production PQ throughput guarantee.

### 8.2 Trade-offs and public discussion

| Signature family | Public key | Signature | Source / qualification |
|---|---:|---:|---|
| Ed25519 | 32 B | 64 B | Classical baseline |
| Falcon-512 | 897 B | 666 B | Jump candidate encoding; not proof of a final standard |
| ML-DSA-44 | 1,312 B | 2,420 B | FIPS 204; data cost relative to legacy transaction envelope |

Source: [S1], [C1]. Scheme-level sizes do not equal complete on-wire transaction sizes. State-stored keys can trade bandwidth for state growth, lookups and account funding requirements.

The December Solana developer forum thread [S5] proposes registered keys under existing addresses, different per-account schemes and seed-proof recovery outside the normal transaction envelope. It raises explicit open questions about dormant accounts, verification lookups, fee design, mobile proving and how long proofs should be kept. The post identifies AI assistance; it is an individual proposal, not an accepted SIMD or Foundation plan.

### 8.3 Economic considerations

The migration could require revised account state, fee/resource rules and wallet UX. Multisig, token authorities, bridges, externally signed orders and programs that use old signatures have their own authorization edges. Proof rescue could help long-offline seed holders, but permanently unavailable evidence still cannot be recreated by consensus. The very high value of preserving addresses and application state makes an incremental path credible.

**What would weaken the thesis:** an implemented and tested non-seed import policy; mass migration and usable mobile/hardware-wallet recovery; measured mainnet-scale costs and validator participation; independently reviewed consensus cutover; continued DeFi/payment activity.

## 9. Additional comparators: NEAR and Kaspa

NEAR [NE1] is a production counterexample to the idea that every PQ step requires a new chain. NEP-645 adds ML-DSA-65 access keys in protocol version 85 / neard 2.13 without a state migration. Account identity and the asset can remain. Classical access keys are still supported in that milestone; validator signing is out of its scope. New PQ verification has an additional resource price, and protection depends on which keys remain authorized. A holder who keeps classical signing authority cannot infer protection merely from also having a PQ key.

That supports both sides of the strategic thesis: incumbents can ship useful protection and preserve value continuity, yet mixed legacy authority and a separate consensus migration remain relevant. NEAR was not in the five-asset market-cap cohort above.

For Kaspa-specific source evidence, use the existing [trajectory deep review](PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md) and [critical synthesis](CRITICAL_RESEARCH_SYNTHESIS_2026-12-08.md). Key-hiding scripts are not themselves PQ signatures; integration of new verification paths does not imply retirement of older outputs. Do not duplicate the detailed KIP/implementation inventory or notify upstream.

## 10. Cross-chain comparison of the legacy liability

| Network | Historical authorization issue | Documented response | Distinct economic pressure | Evidence status |
|---|---|---|---|---|
| Bitcoin | Exposed public keys; old P2PK / unsupported rescue | BIP-360, BIP-361, alternative residual redemption | UTXO spendability, recirculation, block space, miner revenue | Proposals and public disagreement |
| Ethereum | EOA seed vs leaf-key eligibility; old contract authorization | EIP-8425 and execution/consensus roadmap | DeFi availability, proof fees, staking, L2/bridge dependencies | Draft, measured prototype, devnets |
| BSC | EVM authority, validator and cross-chain components | BEP-713/736 phased adoption | Measured transaction and throughput cost, node participation | Draft and test results |
| XRPL | Enabled old master/regular/multisign routes | Key rotation + proposed Q-Day contingency | Account reserves, issuer/asset dependencies, recovery eligibility | Existing classical rotation; roadmap |
| Solana | Ordinary Ed25519 signer exposure, seed/import distinction | Seed proofs, backup keys, consensus work | Data/state/fee cost, program compatibility | Prototypes, published targets, forum proposal |
| NEAR (extra) | Mixed access keys; independent validator keys | Production additive ML-DSA-65 support | Additional per-key verification cost, residual legacy | Account capability shipped, not complete consensus migration |
| Qaspa (target) | No inherited classical spendable balances at fresh strict-PQ genesis | Native ML-DSA-44 candidate for payment/change/reward | PQ resource cost from day one; bootstrap and security funding | Development/pilot qualification, not public Mainnet |

Cross-chain status uses the source-specific scope above. No ordinal vulnerability ranking or speculative number of victims is assigned. A PoW chain has no PoS validator-signature dependency, but can still have quantum-sensitive state, P2P, bridges or cryptography.

## 11. Economics: what exactly can be disrupted?

### 11.1 Supply, spendability and distribution are different

Define a snapshot of already-issued units N. Partition it into P (PQ-controlled and spendable), L (classical-only and not yet migrated), F (frozen/unspendable under the currently adopted rules), O (other restrictions such as timelocks), without double counting. Track which balances are actually liquid separately; these sets are a schematic classification, not a chain accounting standard.

For example, suppose N = 100 units, 70 already PQ-spendable, 20 legacy units with a qualified route to recovery, 10 legacy units without a known independent recovery path. Ignore new issuance and other restrictions for this example.

| Hypothetical outcome | Issued supply | Spendable units after treatment | Units at unresolved ownership risk |
|---|---:|---:|---:|
| All 30 migrate before break | 100 | 100 | 0 |
| Freeze then all 20 eligible recover | 100 | 90 | 10 frozen |
| Freeze without any rescue | 100 | 70 | 30 frozen |
| Legacy spends remain allowed after a practical break | 100 | 100 | Up to 30 whose exclusive ownership premise fails |

The last row does not assume every unit will be stolen or sold. If 10 previously economically dormant units enter market circulation, the increase in tradable float depends on the earlier actual float, not on nominal issued supply. If actual float was 40 units, that would be a 25% increase (all else equal); if 90, about 11.1%. These are invented sensitivity inputs, not market estimates.

A nominal cap can remain unchanged in every row. A freeze may reduce effective float; recirculation may increase it; both affect distribution and liquidity. The direction of price is indeterminate without demand, depth, market expectations, custody constraints, timing and policy assumptions. Market capitalization is not equivalent to cash available to absorb sales.

### 11.1a Monetary credibility is also a property-rights issue

The owner's concern that legacy tokenomics could be broken is most defensible when stated conditionally: if a practical break arrives while substantial classical authority remains, the monetary contract can fail to preserve exclusive control over historically distributed assets. If a subsequent sunset prevents rightful holders from spending, the original spendability assumption is changed even without theft. Both scenarios are material to evaluating digital money, not merely a new transaction format.

Separate three claims: (a) nominal supply/emission integrity; (b) economic availability, distribution and market depth; (c) practical security and predictability of ownership. A network can preserve (a) and survive as software while suffering serious damage to (b) or (c). A coordinated freeze may reduce float without improving the position of the excluded holder. Neither changes in float nor migration announcements alone establish an asset's future market price.

In an illustrative, **non-empirical** cohort of 100 legitimate historical holders, assume 80 migrate before cutoff, 15 can recover later without privileged permission, and 5 retain their old valid-under-prior-rules credentials but cannot meet the replacement predicate. Even if the 95 migrating/recoverable holders own 99% of the value, the remaining five face real individual exclusion. Value-weighted recovery coverage, holder coverage, availability of recovery tooling and governance legitimacy must be assessed separately. Do not infer these proportions or ownership counts from on-chain inactivity.

### 11.2 Migration capacity and access cost

If K operations are required and an additional sustained capacity r operations/s is actually available to migration, the idealized lower bound is K/r seconds. For illustration, 10 million operations at 10/s take about 11.6 days; at 1/s about 116 days. This ignores normal traffic, retries, multisig approvals, batching, proof generation and time-locked funds. An account operation may cover many users; UTXO counts are not wallet counts. A network that can migrate in batches is not equivalent to one requiring an individual transaction for every output.

Migration is a potential regressive burden: a fixed fee/proof cost is proportionally greater for small balances, and inaccessible tools or unsafe backup handling can exclude some users. A sponsor can reduce direct fee friction but still consumes system resources. A deadline must be compared with real support, capacity and recovery eligibility.

### 11.3 Security-budget and financial-network feedback

For PoW, if miner revenue in the native asset per interval is subsidy plus fees, fiat revenue is that sum multiplied by asset price. E.g., a hypothetical 40% lower price with unchanged coin revenue produces 40% lower gross fiat revenue; actual hashpower depends on costs, difficulty, alternative mining revenue and timing. This is not a price forecast. PoS has different exposure: participation, stake concentration, slashing and finality assurance depend on the adopted validator/security model and external value. Neither follows mechanically from the signature-size ratio.

Potential reinforcing channels to investigate (not observed causal outcomes):
- uncertainty in recoverability, exchanges tightening custody/deposit rules and lower market depth;
- involuntary asset redistribution, liquidation, collateral repricing and bad debt in interconnected applications;
- higher state/network/proof costs changing fees and validator/node participation;
- competing fork rules fragmenting liquidity and application guarantees;
- an emergency migration that prioritizes large custodians over small or unreachable holders;
- reputational damage when a chain's ordinary ownership promise changes.

A network may instead preserve trust by acting early, providing easy migration, independently auditing recovery and keeping asset identity and application state intact. That is a plausible competing scenario.

### 11.4 Evidence ladder: real precedents vs prospective PQ consequences

| Observation | Evidence strength | What it supports | What it does not establish |
|---|---|---|---|
| BNB Beacon Chain sunset and restricted residual recovery (2024–26) [N6]–[N9] | Official implemented transition documentation | Some historical asset classes can lose spendability and late recovery can impose long-lived costs | Amount of future PQ losses or failure of BSC |
| Ethereum DAO fork (2016) and EIP-999 (2018) [E6][E7] | Historical fork and withdrawn proposal | A contested remedy can split governance; ledger balances do not guarantee access | A necessary fork or identical outcome under EIP-8425 |
| Bitcoin BIP-361 and Ethereum EIP-8425 [B2][E1] | Primary proposed specifications | Real proposals to alter legacy authorization and known limitations of recovery | An enacted cutoff or observed PQ asset loss |
| BSC migration report [N1] | Project-measured experiment | Nonzero bandwidth, throughput and tail-latency costs | Permanent network degradation or a Qaspa throughput advantage |
| Q-Day XRP/Solana plans [X1][S2] | Official roadmaps | Projects recognize the legacy migration/recovery problem | Recovery coverage for all users or adoption dates guaranteed |

The historical cases provide stronger evidence that exclusion and governance costs can occur in live networks than hypothetical supply tables alone. They also provide a counterexample to inevitable failure: Ethereum and the BNB ecosystem continued operating after those earlier disruptions. Neither history nor the theoretical ownership argument is a calibrated probability of future survival.

## 12. What to measure before calling legacy tokenomics broken

A reproducible future dataset should pin chain height/time and document classification rules. Publish aggregate data and uncertainty rather than targetable wallet inventories.

| Metric | Correct denominator / required method |
|---|---|
| Classical authority exposure | Native asset value under each authorization class, distinguishing exposed and unexposed public keys, active fallback and contracts |
| Adoption | Value and account/UTXO counts with exclusive PQ authority; merely adding a key is not enough |
| Residual eligible rescue | Supported derivation/commitment classes, device/backup availability and proof validity; distinguish known eligibility from unknown real holder access |
| Dormancy | Age/behavior proxy only, not proof of death, loss or abandonment |
| Access cost | Fee and proof-time distributions, device requirements, sponsor cost, median/tail and small-balance impact |
| Migration capacity | Observed additional throughput under normal load and actual batching, tail latency, backlog and state growth |
| Consensus | Real qualified validator/peer/commitment upgrades and residual classical components |
| Economic outcomes | Actual liquid float, market depth, custody/bridge availability, security revenue and application collateral stress; no inference from market cap alone |
| Governance | Adopted consensus changes, documented dissent, fork effects, operational agreements and legal uncertainty |
| Sovereign access | Count/estimate affected value and eligible holder classes separately; legacy cutoff, recovery without discretionary permission, safe offline tooling, deadlines, unsupported credentials, small balances and unresolved claims. On-chain inactivity is not consent or abandonment. |
| Discretionary authority | Identify actual actors and precise powers (if any) to approve claims, change eligibility, blacklist, reassign balances or override recovery; distinguish consensus-enforced general predicates from privileged decisions. |

Historical dormant balances cannot reliably be mapped to unique persons or known backup status from chain data. The BIP-361 exposed-key percentage and EF abandoned-ETH estimate have different denominators and must not be combined into one comparative statistic. No validated cross-chain recovery-coverage or dormant-float measurement is present in this dossier.

## 13. Qaspa: what follows and what does not

The existing [product execution map](../README.md), [PQ Payment v1 candidate](../../protocol/PQ_PAYMENT_V1.md) and [B-to-A compatibility contract](../UPGRADE_COMPATIBILITY.md) already specify the relevant design boundaries:

- Independent public genesis and strict PQ payment/change/reward authorization, no imported classical balances or privileged allocation in the selected fair-launch direction.
- ML-DSA-44 ordinary payment candidate and compact commitment/witness contract. Legacy compatibility in other development profiles is not a public strict-PQ claim.
- Stage B transparent payments first, then Stage A optional receiving privacy over the same asset and unchanged released B consensus/relay rules. Preserve ownership and backups rather than creating a second currency.
- Full-chain assurance remains separate: existing D19/MuHash question, ML-DSA implementation review, entropy, public network identity, mining economics/decentralization, capacity, backup lifetime and final release qualification. See the [current status](../STATUS.md), [launch checklist](../LAUNCH_READINESS_CHECKLIST.md) and [critical research synthesis](CRITICAL_RESEARCH_SYNTHESIS_2026-12-08.md).
- Cryptographic agility is a long-run need even for a clean genesis. A future PQ primitive could weaken, so Qaspa itself may someday face a rotation/migration dilemma. Do not claim immunity to every future cryptographic transition.

### 13.1 Strategic advantages and limits

| Dimension | Qaspa clean-PQ-genesis design | Incumbent advantage / counterweight |
|---|---|---|
| Initial ownership migration | No mandatory transfer from legacy signatures if all public monetary paths start strict PQ | Account-preserving migration and funded wallet teams |
| Historical legacy coin treatment | No inherited class requiring special cutoff or rescue | New rescue systems may cover much historic value |
| Engineering | Can choose wire limits and costs around PQ from the start; focused PoW payments | Existing infrastructure, optimized clients, large engineering resources |
| Monetary distribution | Fresh fair-launch policy avoids importing ownership disputes | Incumbents already have distribution, demand, liquidity and security funding |
| Privacy | Intended compatible optional receiver privacy | Incumbents may have broader programmability and existing privacy projects |
| Security | Narrower payment-specific architecture can simplify analysis | New network has less battle-tested code and weak initial network effects; independent assurance remains necessary |

No claim that Qaspa is the first PQ blockchain globally. Other PQ-native networks exist. Being early is a time-sensitive market hypothesis, not a protocol property. A clean PQ genesis is a structural differentiation, not proof of future adoption.

### 13.2 Scenarios and falsification

| Scenario | Expected strategic implication |
|---|---|
| Early coordinated incumbent migration, high recovery coverage, manageable costs | Legacy debt is temporary for most economically relevant holdings; Qaspa must compete on payment UX, performance, decentralization and privacy |
| Partial migration with unresolved long-tail balances and contract dependencies | Structural clean-genesis advantage persists; markets may still value incumbents |
| Practical curve break before broad migration | Emergency choices intensify; trust/market disruptions plausible; exact winners and losses unknown |
| PQ cryptanalysis changes confidence or implementation failures emerge | All PQ networks need agility and review; choosing a standardized suite early is not immunity |
| New PQ-native chain wave | More competition for Qaspa as well as validation of the product category |

The strongest bearish claim is falsifiable: if large chains preserve broad user access, viable custody/application economics, independently qualified security and robust network operation through cutover, then a claim of inevitable incumbent failure is wrong. Conversely, documented material unrecoverable value, governance splits and actual economic stress would strengthen it. Record evidence of both outcomes.

### 13.3 Safe public wording

> Your money. Your keys. Built for the quantum era. Qaspa is building post-quantum digital cash from genesis, with a new monetary history and no inherited classical-wallet migration debt. A balance you cannot spend is not financial sovereignty.

Use the present tense only for verified implementation facts and state the public-release/whole-chain assurance boundary. Do not say that BTC/ETH/BNB/XRP/SOL are doomed, that users' funds are currently stolen, that all old keys must be frozen, that incumbent issuance schedules automatically change, or that Qaspa's value will rise as a result. Do not imply any new protocol change or launch criterion is approved by this research.

### 13.4 Ownership-first vision: the reason for our direction

The [public Qaspa vision](../../../README.md#ownership-first-why-start-with-a-pq-genesis) records the owner's strategic position. We believe decentralized digital cash should preserve the ability to hold value offline, use self-custody and exercise legitimate spending rights without an externally imposed migration obligation inherited from classical cryptography. A network that requires a previously legitimate holder to act before a deadline or permanently lose access imposes a major sovereignty cost. That remains a serious criticism even if the chain survives, the cap stays unchanged and the rule was adopted by distributed consensus.

We favor an independent, clean-PQ genesis and fair launch over copying old balances with unresolved classical authorization. The existing Stage B payment/change/reward contract and Stage A compatibility direction express that preference. Privacy by choice and an independently verifiable PoW/blockDAG are complementary product goals, not substitutes for credible property rights. We aim for no discretionary recovery authority or inactivity-based confiscation/redistribution as part of the intended monetary ownership model.

Our strategic thesis is firm: a new PQ-native monetary history is a better starting point for sovereignty-focused digital cash than inheriting classical claims that may later require forced migration. PQ ownership from genesis, predictable monetary rules, permissionless self-custody and a usable payment stack are our intended competitive advantages. The documented recovery exclusions and governance dilemmas establish the initial architectural distinction; market adoption and actual incumbent outcomes are not yet established. Evaluate Qaspa by the same standard: no claim that the current code is already immune to quantum attacks, governance capture, concentrated mining, key loss or every future migration.

For future upgrades our preference is owner-controlled, permissionless and independently verifiable evolution, continuity of valid ownership, safe offline recovery and explicit review of any exception. If a future cryptographic emergency makes those objectives conflict, disclose the unresolved trade-off rather than promising that no possible consensus upgrade could ever restrict an old spending condition. There is no new migration mechanism, irrevocable governance rule, supply change or implementation gate authorized by this addendum. Existing release scope and assurance obligations remain in the [product MVP](../QASPA_MVP.md) and decision register.

## 14. Source register and limitations

The sources are direct public links; primary proposals and discussion pages are mutable. The date below is the publication/creation date where observed, not an activation date. This is a structured literature/source review, not a chain-wide empirical wallet census, community survey, legal opinion, independent implementation benchmark or investment thesis validation. It found especially strong direct dissent for Bitcoin and Ethereum, explicit individual Solana and BSC design/assurance discussions, and direct XRPL conformance and readiness criticism. The BNB historical sunset and Ethereum historical fork/recovery cases are non-PQ precedents, not observations of a quantum-driven market loss. It does not fabricate a comparable level of anti-freeze sentiment where the evidence is weaker.

| ID | Source | Evidence kind |
|---|---|---|
| M1 | [CoinGecko all cryptocurrencies][M1] (retrieved 11 Dec 2026) | Dynamic ranking only |
| C1 | [NIST FIPS 204][C1] (13 Aug 2024) | Final standard, errata noted |
| C2 | [Google Quantum AI et al., PRX Quantum 7, 031001][C2] (2026) | Peer-reviewed theoretical resource/mitigation analysis |
| C3 | [ONCD/NSA/CISA joint statement][C3] (2 Dec 2026) | Primary government statement, not a Q-Day announcement |
| B1 | [BIP-360][B1] | Primary proposal, key-exposure scope |
| B2 | [BIP-361][B2] | Primary sunset proposal, rescue and supply discussion |
| B3 | [Hourglass V2 mailing-list thread][B3] (10 Feb 2026) | Primary alternative proposal |
| B4 | [Bitcoin Lost and Found mailing-list thread][B4] (2026) | Direct dissent and alternative |
| B5 | [PWLR draft mailing-list discussion][B5] (Dec 2026) | Direct alternative and distribution concerns |
| B6 | [Jameson Lopp, Bitcoin's Quantum Migration Debate][B6] (17 Sep 2026) | BIP-361 co-author's discussion of competing ownership, governance and security objectives |
| E1 | [EIP-8425][E1] (27 Sep 2026) | Draft, explicit exclusions and reference benchmark |
| E2 | [Ethereum Magicians discussion][E2] (Sep 2026 onward) | Direct attributed community critique |
| E3 | [EF transition inventory][E3] | Technical component inventory |
| E4 | [EF plan][E4] (Dec 2026 snapshot) | Targets and devnet progress |
| E5 | [EF PQ FAQ][E5] (Dec 2026) | Foundation view and remaining risks |
| E6 | [Ethereum fork history][E6] (DAO fork, 20 Jul 2016) | Historical intervention and split |
| E7 | [EIP-999][E7] (4 Apr 2018; Withdrawn) | Historical recovery proposal |
| N1 | [BNB migration report][N1] (14 May 2026) | Project-measured prototype costs |
| N2 | [BEP-713 PR][N2] (10 Sep 2026) | Draft, component inventory and discussion |
| N3 | [BEP-736][N3] | Proposed native verification tools; publication not activation |
| N4 | [BNB next steps][N4] (3 Dec 2026) | Official rollout target |
| N5 | [BNB New L1 devnet notice][N5] (10 Dec 2026) | Testnet migration only |
| N6 | [BNB Chain Fusion chronology][N6] (2024) | Actual non-PQ legacy chain sunset |
| N7 | [Post-fusion FAQ][N7] | Explicit recovery exclusions |
| N8 | [Recovery tool sunset plan][N8] (4 Mar 2026) | Eligibility and phased service changes |
| N9 | [Recovery self-service guide][N9] (1 Jul 2026) | Actual late-recovery tooling requirements |
| X1 | [Ripple XRPL roadmap][X1] (20 Apr 2026) | Official target/contingency |
| X2 | [XRPL cryptographic keys][X2] | Native authority and seed documentation |
| X3 | [XRPL next-generation crypto discussion][X3] (2022 onward) | Technical community evidence |
| X4 | [Confidential MPT proposal][X4] | Explicit non-PQ caveat |
| X5 | [XRPL reserve rules][X5] | Account economics context |
| X6 | [XRPL Standards discussion #295][X6] (draft updated May 2026; November comments) | Direct technical critique and draft limitations |
| S1 | [Jump Quantum Migration Paths for Solana][S1] (Apr 2026) | Primary research and counterargument |
| S2 | [Solana roadmap][S2] (3 Dec 2026) | Foundation-reported milestones |
| S3 | [Solana PQ working group][S3] (9 Dec 2026) | Coordination and targets |
| S4 | [Solana constants reference][S4] | Transaction-format resource limits |
| S5 | [Solana developer forum thread][S5] (Dec 2026) | Individual community design and open questions |
| NE1 | [NEP-645][NE1] | Additive production account-signing scope |

[M1]: https://www.coingecko.com/en/all-cryptocurrencies
[C1]: https://csrc.nist.gov/pubs/fips/204/final
[C2]: https://research.google/pubs/securing-elliptic-curve-cryptocurrencies-against-quantum-vulnerabilities-resource-estimates-and-mitigations-2/
[C3]: https://www.nsa.gov/Press-Room/Press-Releases-Statements/Press-Release-View/Article/4662453/joint-statement-from-oncd-nsa-and-cisa-on-recent-advances-in-cryptographic-and/
[B1]: https://github.com/bitcoin/bips/blob/master/bip-0360.mediawiki
[B2]: https://github.com/bitcoin/bips/blob/master/bip-0361.mediawiki
[B3]: https://groups.google.com/g/bitcoindev/c/0E1UyyQIUA0
[B4]: https://groups.google.com/g/bitcoindev/c/YQmrRN0aRvE/m/cj4L3ypqAQAJ
[B5]: https://groups.google.com/g/bitcoindev/c/a3IbLUTnxHU/m/3uk6TSKECQAJ
[B6]: https://blog.lopp.net/bitcoin-quantum-migration-debate/
[E1]: https://eips.ethereum.org/EIPS/eip-8425
[E2]: https://ethereum-magicians.org/t/eip-8425-quantum-freeze-and-account-recovery/29770
[E3]: https://pq.ethereum.org/transition/
[E4]: https://pq.ethereum.org/plan/
[E5]: https://pq.ethereum.org/faq/
[E6]: https://ethereum.org/ethereum-forks/
[E7]: https://eips.ethereum.org/EIPS/eip-999
[N1]: https://www.bnbchain.org/en/blog/bsc-post-quantum-cryptography-migration-report
[N2]: https://github.com/bnb-chain/BEPs/pull/713
[N3]: https://github.com/bnb-chain/BEPs/blob/master/BEPs/BEP-736.md
[N4]: https://www.bnbchain.org/en/blog/bnb-chains-next-steps-in-post-quantum-security
[N5]: https://www.bnbchain.org/en/blog/new-l1-devnet-3-is-coming-whats-new-and-migration-guidance
[N6]: https://www.bnbchain.org/en/bnb-chain-fusion
[N7]: https://docs.bnbchain.org/bc-fusion/post-fusion/faq/
[N8]: https://www.bnbchain.org/en/blog/bnb-beacon-chain-token-recovery-tool-sunset-plan
[N9]: https://www.bnbchain.org/en/blog/bnb-beacon-chain-token-recovery-tool-self-service-user-guide
[X1]: https://ripple.com/insights/post-quantum-readiness-on-the-xrp-ledger/
[X2]: https://xrpl.org/docs/concepts/accounts/cryptographic-keys
[X3]: https://github.com/XRPLF/XRPL-Standards/discussions/79
[X4]: https://github.com/XRPLF/XRPL-Standards/blob/master/XLS-0096-confidential-mpt/README.md
[X5]: https://xrpl.org/docs/concepts/accounts/reserves
[X6]: https://github.com/XRPLF/XRPL-Standards/discussions/295
[S1]: https://jumpcrypto.com/resources/quantum-migration-paths-for-solana
[S2]: https://solana.com/news/solana-is-going-post-quantum
[S3]: https://solana.com/news/announcing-solanas-post-quantum-working-group
[S4]: https://solana.com/developers/docs/core/constants-reference
[S5]: https://forum.solana.com/t/suggestion-to-register-post-quantum-public-keys-under-existing-solana-addresses-in-account-state-data/5461
[NE1]: https://github.com/near/NEPs/blob/master/neps/nep-0645.md
