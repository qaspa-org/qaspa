# RQ-19 — Public network bootstrap, peer diversity and routing resilience

**Status:** source collection v1, 8 December 2026. Non-normative research only. No network architecture, seed operator, peer-selection policy, release gate or consensus change is selected.

**Existing authority:** [QASPA MVP — P0 network identity](../QASPA_MVP.md), [D02/D13/D17](../DECISION_REGISTER.md), [R12/R19](../RISK_REGISTER.md), [Testnet/Mainnet readiness checklist](../LAUNCH_READINESS_CHECKLIST.md), [current status](../STATUS.md), [RQ-18 mining and pool research](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md).

## 1. Why this is a separate research question

A high hashrate or a large number of visible nodes does not by itself establish a resilient network. Peer discovery, routing, hosting concentration and block propagation can affect which miners and nodes see one another's blocks. An attacker may isolate a node or a group of miners, delay selected messages, or disrupt miner-to-pool connections without owning a majority of physical ASICs.

This is particularly relevant to a BlockDAG. The PHANTOM/GHOSTDAG paper models a bounded network propagation delay and ties the anticone parameter to the assumed delay bound, block rate and target failure probability. That bound is a protocol-model input, not a value that can be inferred from a node count or a single local-network test.

RQ-19 therefore studies the public network's ability to bootstrap and remain connected under ordinary failures and adversarial network conditions. It complements RQ-18: RQ-18 studies hashpower, miners, pools and reward accounting; RQ-19 studies the network paths that connect nodes, miners and pool infrastructure.

## 2. Research questions — evidence first

### RQ-19A — Bootstrap and peer discovery

- How are fresh nodes bootstrapped: DNS seeds, static seed nodes, peer exchange, hard-coded peers, operator-provided peers or a combination?
- How many independently operated seed providers exist, and who controls their domains, hosting, deployment and update process?
- What happens if one or more seeds are unavailable, stale, maliciously configured or return only attacker-controlled peers?
- Can a node recover peer diversity through authenticated chain/network identity checks and peer gossip without trusting one seed operator?
- Which DNS properties are actually available (including the limits of unauthenticated DNS answers), and what operational controls are documented for seed operators?

### RQ-19B — Peer, hosting and routing diversity

- How many independently operated nodes are visible, and how many are actually independent across owner, hosting provider, autonomous system (ASN), region and network path?
- Are mining pools, large miners, seed nodes and public RPC services concentrated in the same providers or ASNs?
- Which measurements can be obtained from public P2P observations, BGP data, operator disclosures and voluntary telemetry?
- How should unknown ownership, VPNs, proxies, multi-homing and shared hosting be represented instead of being silently counted as independent operators?
- Which node/peer diversity metrics are useful, and what can they not prove?

### RQ-19C — Propagation and GHOSTDAG assumptions

- What are real block and transaction propagation distributions across independent operators, regions, ASNs and access networks?
- How do block size, message rate, bandwidth, CPU load, peer count and network congestion affect p50/p95/p99 propagation?
- How do measured delays compare with the delay assumptions used to parameterize GHOSTDAG (including the relationship among Dmax, block rate λ, k and the target failure probability δ)?
- What happens during partitions, delayed links, peer churn, temporary overload and reconnection?
- Which measurements require a live public Testnet rather than a local synthetic network?

### RQ-19D — Routing and miner/pool connection attacks

- How do eclipse attacks, BGP route manipulation, traffic interception and selective message delay affect node isolation, mining coordination and observed confirmations?
- What attack surfaces exist between ASICs, Stratum bridges, pool endpoints, miner gateways and local nodes?
- Which protections are provided by transport authentication/encryption, and which routing or availability attacks remain possible even with encrypted transport?
- How do miners fail over after pool/bridge disconnection, stale jobs, share submission loss or a network partition?
- If a pool protocol is selected later, what is its actual trust boundary for job creation, share accounting, block validation, block submission and payouts?

### RQ-19E — Public network operations

- What minimum operator diversity, seed redundancy, version reporting and incident response are needed for Public Testnet and Mainnet?
- How are seed records and peer addresses updated, checked and withdrawn after compromise or prolonged outage?
- How are node software versions, chain identity, genesis, RPC endpoints and P2P endpoints verified during bootstrap?
- What monitoring detects abnormal peer churn, seed anomalies, routing changes, delayed propagation and network partitions?
- Which controls are operational practices, which require code changes, and which would change the trust/governance model?

## 3. Source collection (classified, not conclusions)

| Source | Type / source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [PHANTOM/GHOSTDAG paper — ePrint 2018/104](https://eprint.iacr.org/2018/104.pdf) | Primary protocol paper. Models a bounded propagation delay D; assumes D is below a protocol-used bound Dmax; relates k to Dmax, block rate λ and target failure probability δ. It also discusses the bandwidth/congestion limits of increasing block rate. | Formal assumptions and analysis are not measurements of Qaspa's live network. The current Qaspa parameter set and actual propagation distribution must be mapped before making a security claim. |
| [Eclipse Attacks on Bitcoin's Peer-to-Peer Network — ePrint 2015/263](https://eprint.iacr.org/2015/263.pdf) | Peer-reviewed attack study. Shows how an adversary with enough network identities can monopolize a victim node's inbound/outbound connections; studies consequences for confirmation-based double spending, selfish mining and adversarial forks, and discusses countermeasures. | Bitcoin topology and implementation from the study period; do not reuse its resource estimates as Qaspa thresholds. Use it as an attack taxonomy and test-design source. |
| [Hijacking Bitcoin: Routing Attacks on Cryptocurrencies — IEEE S&P 2017](https://doi.org/10.1109/SP.2017.29) | Peer-reviewed study of BGP hijacks and on-path routing manipulation. It analyzes node isolation, network partitioning and delayed block propagation. Its Bitcoin-era topology study reports that fewer than 100 BGP prefixes could isolate roughly half of the mining power under the studied conditions. | The numerical result is specific to the measured Bitcoin topology and period, not a Qaspa estimate. The transferable evidence is the attack class and the need to measure routing/ASN concentration. |
| [Routing Attacks on Cryptocurrency Mining Pools — IEEE S&P 2024](https://doi.org/10.1109/SP54263.2024.00254) | Peer-reviewed study introducing Erosion, a network-level attack against miner-to-pool connections in Stratum and Stratum V2 environments. It studies disruption of pool connections and the impact of routing concentration. | The paper's evaluated pools, chains and network topology are not Qaspa. It does not establish that every SV2 deployment is insecure; it shows that a more secure application protocol does not eliminate network-layer availability/routing risk. |
| [Information Propagation in the Bitcoin Network — Decker & Wattenhofer, IEEE P2P 2013](https://doi.org/10.1109/P2P.2013.6688704) | Peer-reviewed measurement study of multi-hop transaction/block propagation and its relationship to observed forks. Useful as an early measurement-method reference. | Old Bitcoin network and software; not current Kaspa or Qaspa telemetry. Re-measure with current node versions and BlockDAG traffic. |
| [Bitcoin Developer Guide — P2P Network](https://developer.bitcoin.org/devguide/p2p_network.html) | Technical documentation of peer discovery and DNS seeds. It explicitly warns that DNS seed results are unauthenticated and that nodes should not rely on DNS seeds exclusively; peer address gossip provides another discovery path after initial connection. | Bitcoin implementation reference only. Inspect Qaspa's actual inherited peer manager, seed configuration and address validation before assuming equivalent behavior. |
| [Bitcoin Core — DNS seed operator policy](https://github.com/bitcoin/bitcoin/blob/master/doc/dnsseed-policy.md) | Primary operational policy reference for seed operators: host security, operator control, fair selection of functioning public nodes and avoiding undisclosed preferential treatment. | Not a Qaspa policy or a ready-made seed deployment plan. It is a source for requirements to compare. |
| [Stratum V2 — Job Declaration Protocol](https://stratumprotocol.org/specification/06-job-declaration-protocol/) and [protocol security](https://stratumprotocol.org/specification/04-protocol-security/) | Primary protocol specifications. JDP can separate miner template selection from pool work assignment; protocol security covers authenticated/encrypted communication properties. | Job declaration does not itself decentralize hashpower ownership or pool payout accounting. Transport security does not prevent BGP isolation or denial of service. See RQ-18 for the full pool comparison. |
| [P2Poolv2 — P2P network of miners](https://docs.p2poolv2.org/p2p_network_of_miners.html) and [sharechain](https://docs.p2poolv2.org/architecture/sharechain.html) | Project documentation describes a peer-to-peer network of pool nodes, share gossip, per-node share validation and a sharechain consensus used to derive payout accounting. | Bitcoin-specific project and a separate consensus/sharechain. Its own topology, sharechain reorg, eclipse and withholding assumptions require independent review before any Qaspa adaptation. |
| [P2Poolv2 — known attacks](https://docs.p2poolv2.org/handling_known_attacks.html) | The project enumerates attack topics including pool hopping, block withholding, miner's dilemma, FAW, sharechain selfish mining, eclipse/BGP partitioning, Stratum hijacking and timestamp/difficulty manipulation. | The page currently says **“COMING SOON”**. Treat it as an attack checklist, not evidence that the project has implemented or audited mitigations. |

## 4. Evidence collection protocol

Every observation must retain the raw source, retrieval time, measurement window, units, node version, configuration and known coverage. Never combine observations with incompatible windows or normalize missing nodes/ASNs to a complete network total.

For a future public Testnet, collect at least:

1. **Bootstrap observations:** fresh-node success/failure by seed source; seed operator and hosting; DNS answers from multiple resolvers and times; whether peer gossip discovers additional independent peers.
2. **Topology observations:** visible node count, unique ASNs, hosting providers, regions and known operators; unknown ownership remains explicitly unknown.
3. **Propagation observations:** block/transaction propagation p50/p95/p99, stale/orphan observations, message sizes, block rate, node resource load and network conditions.
4. **Resilience observations:** seed outage, stale seed records, peer churn, isolated node, delayed link, network partition/reconnect and recovery from a clean data directory.
5. **Mining-path observations:** miner-to-node and miner-to-pool/gateway connection availability, job freshness, share submission delay/loss and failover behavior where a pool path exists.

A node count is not an independence metric. An ASN count is not a hardware-ownership census. A successful local partition test is not a live Internet routing audit. Report each observation at the level it actually measures.

## 5. Testnet/Mainnet relevance

### Public Testnet evidence

- Fresh nodes can bootstrap using the documented public discovery path and recover from an unavailable or stale seed.
- Seed results are not the sole source of peer discovery; a clean node can obtain and validate additional peers through the network.
- At least three independently operated nodes converge through restart, delayed peer, partition/reconnect and controlled reorg scenarios.
- Propagation distributions are recorded across more than one operator/network path and compared with the selected GHOSTDAG parameter assumptions.
- Peer isolation, seed poisoning/staleness and routing/connection-loss scenarios have explicit expected outcomes and recovery evidence.

### Mainnet evidence

- Public seed providers and their operators are documented; no single seed operator is an undisclosed sole bootstrap dependency.
- Hosting, ASN, region and operator diversity are measured with unknown coverage disclosed.
- The final GHOSTDAG delay assumptions are compared with measured propagation and capacity data; any remaining uncertainty is stated in the published security/confirmation guidance.
- Monitoring and incident runbooks cover seed anomalies, peer isolation/churn, routing disruption, delayed propagation and partitions.
- If pooled mining is selected, the miner-to-pool/gateway connection, job freshness, failover and share-accounting path are qualified separately; SV2/JDP or a local-template gateway is not described as a complete network-security solution.

These are evidence items within existing network identity, G7/G9, D02/D13/D17 and current launch readiness. This research creates no new consensus rule, D-item, implementation package or permissioned operator requirement.

## 6. What remains unknown

- No public Qaspa Mainnet topology exists from which to estimate actual node, ASN, operator or mining-path concentration.
- The Qaspa seed/peer configuration and inherited peer-manager behavior have not been audited in this source-collection pass.
- No live Qaspa propagation distribution exists to compare with the selected GHOSTDAG delay assumptions.
- Bitcoin-era routing attack resource estimates cannot be transferred to Qaspa without fresh topology and routing measurements.
- No source here establishes a universally safe peer count, seed count, confirmation depth or network diversity threshold.

## 7. Agent handoff

Next useful work is to inspect the exact Qaspa P2P/seed implementation and configuration, then prepare a repeatable multi-operator Testnet measurement plan. Do not introduce new discovery infrastructure, mandatory operator identities, peer allowlists, routing dependencies or consensus changes from this report alone.

**Research boundary:** RQ-19 is a source and evidence collection lane under existing D02/D13/D17 and R12/R19. It does not reopen the accepted kHeavyHash/GHOSTDAG direction and does not block independent Core, Wallet, Mining or Services implementation.
