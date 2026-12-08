# RQ-19 — Public network bootstrap, peer diversity and routing resilience

**Status:** source collection v5, 8 December 2026. Adds primary-source comparisons for layered network identity (Ethereum devp2p), transport encryption versus peer authentication (Bitcoin BIP-324), address-family identifiers (BIP-155) and ASN-aware peer grouping (Bitcoin Core ASMap). It also refreshes the Qaspa source audit to the current master and current Sync candidate head. Non-normative research only. No network architecture, seed operator, peer-selection policy, release gate or consensus change is selected.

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
- Are the configured seed domains, returned peers, advertised network label, genesis and immutable Chain ID all for the same Qaspa network, or are any inherited Kaspa identities/endpoints still present?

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

### RQ-19F — Immutable chain identity and cross-network isolation

- Is one immutable Qaspa Chain ID bound non-circularly to the independently reproducible genesis and included in the peer-handshake trust decision?
- Can a node distinguish Qaspa Mainnet from Kaspa Mainnet when both use a generic mainnet label, a compatible P2P protocol version and inherited address prefixes?
- Do Testnet profiles have unique identities beyond a suffix/display name, and do wallets, RPC, miners, services and on-disk data paths all map to the same expected identity?
- Are DNS-seeded and peer-gossiped addresses accepted only after the peer's immutable network identity has been checked?
- Does a cross-network negative E2E prove rejection before address gossip, IBD, block relay, mining or wallet signing can consume the wrong network's state?

## 3. Source collection (classified, not conclusions)

| Source | Type / source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [PHANTOM/GHOSTDAG paper — ePrint 2018/104](https://eprint.iacr.org/2018/104.pdf) | Primary protocol paper. Models a bounded propagation delay D; assumes D is below a protocol-used bound Dmax; relates k to Dmax, block rate λ and target failure probability δ. It also discusses the bandwidth/congestion limits of increasing block rate. | Formal assumptions and analysis are not measurements of Qaspa's live network. The current Qaspa parameter set and actual propagation distribution must be mapped before making a security claim. |
| [Eclipse Attacks on Bitcoin's Peer-to-Peer Network — ePrint 2015/263](https://eprint.iacr.org/2015/263.pdf) | Peer-reviewed attack study. Shows how an adversary with enough network identities can monopolize a victim node's inbound/outbound connections; studies consequences for confirmation-based double spending, selfish mining and adversarial forks, and discusses countermeasures. | Bitcoin topology and implementation from the study period; do not reuse its resource estimates as Qaspa thresholds. Use it as an attack taxonomy and test-design source. |
| [Hijacking Bitcoin: Routing Attacks on Cryptocurrencies — IEEE S&P 2017](https://doi.org/10.1109/SP.2017.29) | Peer-reviewed study of BGP hijacks and on-path routing manipulation. It analyzes node isolation, network partitioning and delayed block propagation. Its Bitcoin-era topology study reports that fewer than 100 BGP prefixes could isolate up to 47% of mining power under the studied conditions; it also reports that intercepting half a node's connections can leave it uninformed of the newest blocks about 60% of the time. | The numerical result is specific to the measured Bitcoin topology and period, not a Qaspa estimate. The transferable evidence is the attack class and the need to measure routing/ASN concentration. |
| [Routing Attacks on Cryptocurrency Mining Pools — IEEE S&P 2024](https://doi.org/10.1109/SP54263.2024.00254) | Peer-reviewed study introducing Erosion, a network-level attack against miner-to-pool connections in Stratum and Stratum V2 environments. It reports that its survey found 91% of pools across the ten studied cryptocurrencies vulnerable under the tested conditions; in a focused Bitcoin evaluation, one potentially malicious AS could disrupt up to 96% of mining power. | The paper's evaluated pools, chains and network topology are not Qaspa. It does not establish that every SV2 deployment is insecure; it shows that a more secure application protocol does not eliminate network-layer availability/routing risk. |
| [Information Propagation in the Bitcoin Network — Decker & Wattenhofer, IEEE P2P 2013](https://doi.org/10.1109/P2P.2013.6688704) | Peer-reviewed measurement study of multi-hop transaction/block propagation and its relationship to observed forks. Useful as an early measurement-method reference. | Old Bitcoin network and software; not current Kaspa or Qaspa telemetry. Re-measure with current node versions and BlockDAG traffic. |
| [Bitcoin Developer Guide — P2P Network](https://developer.bitcoin.org/devguide/p2p_network.html) | Technical documentation of peer discovery and DNS seeds. It explicitly warns that DNS seed results are unauthenticated and that nodes should not rely on DNS seeds exclusively; peer address gossip provides another discovery path after initial connection. | Bitcoin implementation reference only. Inspect Qaspa's actual inherited peer manager, seed configuration and address validation before assuming equivalent behavior. |
| [Bitcoin Core — DNS seed operator policy](https://github.com/bitcoin/bitcoin/blob/master/doc/dnsseed-policy.md) | Primary operational policy reference for seed operators: host security, operator control, fair selection of functioning public nodes and avoiding undisclosed preferential treatment. | Not a Qaspa policy or a ready-made seed deployment plan. It is a source for requirements to compare. |
| [Stratum V2 — Job Declaration Protocol](https://stratumprotocol.org/specification/06-job-declaration-protocol/) and [protocol security](https://stratumprotocol.org/specification/04-protocol-security/) | Primary protocol specifications. When JDP is used, miners can declare custom block templates; the pool/JDS still handles share accounting and reward distribution, and the JDS is normally deployed on the pool side. The miner can switch to another pool/JDS or solo as a fallback. Protocol security covers authenticated/encrypted communication properties. | Job declaration does not itself decentralize hashpower ownership or pool payout accounting. Transport security does not prevent BGP isolation or denial of service. See RQ-18 for the full pool comparison. |
| [P2Poolv2 — P2P network of miners](https://docs.p2poolv2.org/p2p_network_of_miners.html) and [sharechain](https://docs.p2poolv2.org/architecture/sharechain.html) | Project documentation describes a peer-to-peer network of pool nodes, share gossip, per-node share validation and a sharechain consensus used to derive payout accounting. | Bitcoin-specific project and a separate consensus/sharechain. Its own topology, sharechain reorg, eclipse and withholding assumptions require independent review before any Qaspa adaptation. |
| [P2Poolv2 — known attacks](https://docs.p2poolv2.org/handling_known_attacks.html) | The project enumerates attack topics including pool hopping, block withholding, miner's dilemma, FAW, sharechain selfish mining, eclipse/BGP partitioning, Stratum hijacking and timestamp/difficulty manipulation. | The page currently says **“COMING SOON”**. Treat it as an attack checklist, not evidence that the project has implemented or audited mitigations. |

### Additional primary-source protocol and peer-diversity references checked 8 December 2026

| Source | Source-grounded contribution | Limits for Qaspa |
|---|---|---|
| [Ethereum devp2p `eth` Status message](https://github.com/ethereum/devp2p/blob/277ceb399c15df86efb17d51eb58200c26879784/caps/eth.md#status) | The Status packet carries protocol version, `networkid`, genesis hash and fork identifier. The specification explicitly notes that `networkid` may or may not correspond to the EIP-155 transaction Chain ID. This is a useful example of separating network/fork compatibility from transaction replay-domain identity. | A compatibility handshake is not, by itself, authenticated proof of the peer's identity or honest state. Ethereum's fields are comparison evidence, not a Qaspa wire-format recommendation. |
| [Bitcoin BIP-324 — Version 2 P2P Encrypted Transport](https://github.com/bitcoin/bips/blob/9571907539af0f46059c9446cbcb20b581fd91c3/bip-0324.mediawiki) | Specifies opportunistic encrypted P2P transport and includes `NETWORK_MAGIC` in key derivation so peers configured for different Bitcoin networks fail to establish the same transport keys. The document explicitly distinguishes encryption/integrity from authenticating who the remote peer is. | Transport encryption and network-specific magic do not replace Qaspa's immutable Chain ID/genesis contract across P2P, RPC, wallet signing and release configuration. BIP-324 is Bitcoin-specific and not a drop-in Qaspa transport. |
| [Bitcoin BIP-155 — addrv2](https://github.com/bitcoin/bips/blob/8d4ccf6e0c9622f8f809f5fc6d21103a05378057/bip-0155.mediawiki) | Defines address-network type identifiers and encodings for address families such as IPv4, IPv6, Tor and I2P. It makes address representation explicit instead of overloading one fixed IP field. | An address-family `networkID` identifies how to interpret a peer address; it is not a blockchain Chain ID, genesis commitment or peer-operator identity. |
| [Bitcoin Core embedded ASMap data and verification](https://github.com/bitcoin/bitcoin/blob/c1e9d15406fb7b46cff1cf385607a3e47fdd1bfb/doc/asmap-data.md), [ASMap grouping implementation](https://github.com/bitcoin/bitcoin/blob/0b353a9e872e81b900a543d7fedf668be3afec2c/src/netgroup.cpp) | ASMap maps IP prefixes to ASNs for peer netgroup bucketing; the implementation puts IPv4 and IPv6 addresses mapped to the same ASN into the same group. The data process is collaborative and versioned by a hash that can be logged/verified. | ASN grouping reduces one network-path concentration blind spot, but does not prove independent legal operators, hosting control, hardware ownership or regions; map coverage and age remain relevant. |
| [Bitcoin Core 31.0 release notes](https://github.com/bitcoin/bitcoin/blob/c95968f780c21728531cf93e63f20ebe3afa276c/doc/release-notes/release-notes-31.0.md) and [AddrMan grouping rules](https://github.com/bitcoin/bitcoin/blob/fa071a2c451d2cab12e1817112dd64d61f3ea18/src/addrman.h) | The release notes say embedded ASMap data is available but ASN-based bucketing remains **off by default** unless `-asmap` is enabled. AddrMan documents bucket grouping by source network range or by ASMap when supplied, alongside feeler connections for address-manager maintenance. | This is an optional Bitcoin Core mechanism, not a default guarantee or a Qaspa threshold. Do not assume that prefix buckets or ASN bucketing alone establish operator or mining diversity. |

**Layering takeaway (not a design selection):** compare separately (1) configured chain identity/genesis, (2) peer protocol/fork compatibility, (3) transport encryption and any actual peer authentication, and (4) address-family encoding and routing/ASN grouping. Reusing one field name such as `networkid`, changing an HRP, or enabling encrypted transport cannot silently satisfy all four responsibilities.
## 4. Current Qaspa source audit — inherited network identity/bootstrap baseline

**Audit snapshot:** Qaspa network code was audited at master `adbb35dbbb930b35f57c012a240ab079746bc071` (8 Dec 2026 00:58:55 UTC). Current master `b608ef70ccfc2474e1d4fd4d022d322c215cd62b` is 66 commits beyond the earlier source snapshot `e443fadee6682e4efda3366497f6d0c9cf2a8375`; the only 11 changed paths are documentation, so none of the audited network-code paths changed. Upstream comparison: kaspanet/rusty-kaspa master `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` (latest master checked 8 Dec 2026). This is a source/configuration audit, not a live DNS query or a deployed-network measurement.

**Active implementation-candidate cross-check:** rechecked the unmerged PR #29 Sync head `de1d3c3df27fec760a741f6990a7fb17c24b97fb`, PR #33 Core head `0b3fa9febafc6c49b5befdadedef55a82e08caae`, PR #34 Mining head `4373de7a2589cb8d044cfb9bbea2e2c92c8db1f8`, PR #35 Services head `0b3b0066da2efc5afbacc9fb7caf62cad79cfdb4`, and PR #37 Wallet head `7450052959520badc978da45dd0e5e284b7e3ed9` on 8 Dec 2026 01:48 UTC. PR #29's new two-parent merge commit carries current master documentation plus its prior test-fixture fix; it changes no audited network-code files. The same identity/bootstrap gap is present across all five active candidate refs:

- PR #29 still advertises P2P protocol version 9; its `VersionMessage` still carries only the network string and has no immutable Chain ID/genesis field ([flow context](https://github.com/qaspa-org/qaspa/blob/de1d3c3df27fec760a741f6990a7fb17c24b97fb/protocol/flows/src/flow_context.rs), [wire schema](https://github.com/qaspa-org/qaspa/blob/de1d3c3df27fec760a741f6990a7fb17c24b97fb/protocol/p2p/proto/p2p.proto)).
- PR #29 retains the `NetworkId { network_type, suffix }` shape and `kaspa-` network prefix, Kaspa Mainnet/Testnet DNS seeders, and the inherited Kaspa Mainnet genesis ([network ID](https://github.com/qaspa-org/qaspa/blob/de1d3c3df27fec760a741f6990a7fb17c24b97fb/consensus/core/src/network.rs), [network params](https://github.com/qaspa-org/qaspa/blob/de1d3c3df27fec760a741f6990a7fb17c24b97fb/consensus/core/src/config/params.rs), [genesis](https://github.com/qaspa-org/qaspa/blob/de1d3c3df27fec760a741f6990a7fb17c24b97fb/consensus/core/src/config/genesis.rs)).
- PR #33's Core candidate independently retains the same network-type/suffix and kaspa- prefix, Kaspa DNS seeds and inherited genesis ([Core network ID](https://github.com/qaspa-org/qaspa/blob/0b3fa9febafc6c49b5befdadedef55a82e08caae/consensus/core/src/network.rs), [Core network params](https://github.com/qaspa-org/qaspa/blob/0b3fa9febafc6c49b5befdadedef55a82e08caae/consensus/core/src/config/params.rs), [Core genesis](https://github.com/qaspa-org/qaspa/blob/0b3fa9febafc6c49b5befdadedef55a82e08caae/consensus/core/src/config/genesis.rs)).
- PRs #34/#35/#37 have the **same exact source blob SHAs as PR #33** for all audited identity/network files: genesis.rs fb8aff2, params.rs 7b98ffc, network.rs 3e2be95, flow_context.rs b9c4c88, p2p.proto d8a35ca, version.rs 02a14aa, connectionmanager f3d270e and addressmanager a230d78. Their exact candidate commits are [#34](https://github.com/qaspa-org/qaspa/commit/4373de7a2589cb8d044cfb9bbea2e2c92c8db1f8), [#35](https://github.com/qaspa-org/qaspa/commit/0b3b0066da2efc5afbacc9fb7caf62cad79cfdb4) and [#37](https://github.com/qaspa-org/qaspa/commit/7450052959520badc978da45dd0e5e284b7e3ed9). Therefore these dependent candidates do not add a distinct Qaspa genesis, seed list, Chain ID or P2P identity handshake.
 
These are unmerged candidate snapshots, not a claim that any PR has passed full integration or release qualification. The finding is not an artifact of inspecting only an old default-branch SHA: it persists across the active Sync/Core/Mining/Services/Wallet implementation refs.

The accepted Qaspa MVP requires an independent immutable Chain ID, fresh reproducible genesis, network-specific address/signing binding, P2P/RPC defaults and Qaspa seed configuration ([MVP P0](../QASPA_MVP.md), [P0-03](../phases/PHASE_0_PROTOCOL_FREEZE.md#p0-03--freeze-chain-id-construction-and-genesisnetwork-binding), [D02](../DECISION_REGISTER.md)). The current inherited code snapshot does not yet demonstrate that separation:

| Source surface | Exact source observation | Evidence and interpretation |
|---|---|---|
| Mainnet genesis | Qaspa GENESIS.hash is initialized from the 32-byte sequence beginning 58 c2 d4 19 ... 99. The same exact genesis constant/byte sequence is present in the inspected upstream Kaspa source. | [Qaspa genesis.rs blob 0c7281e](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/consensus/core/src/config/genesis.rs#L71-L121); [upstream genesis.rs blob 3af172f](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/core/src/config/genesis.rs#L71-L121). This is inherited Kaspa Mainnet genesis data, not evidence of the accepted fresh Qaspa genesis. |
| Mainnet/Testnet seed lists | MAINNET_PARAMS names Kaspa-operated domains (kaspanet.org, kaspad.net, kaspa.ws, kaspacalc.net, x-con.at); TESTNET_PARAMS names Kaspa Testnet-10 seed domains. | [Qaspa params.rs blob c868b9a](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/consensus/core/src/config/params.rs#L542-L625); [upstream params.rs blob 7fb9e24](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/core/src/config/params.rs#L542-L625). Qaspa has not yet replaced the inherited DNS seed configuration in this snapshot. No live DNS answer set was captured here. |
| Network ID, name, ports and prefix | NetworkId is only { network_type, suffix }; to_prefixed() uses the kaspa- prefix; Mainnet and Testnet retain inherited P2P ports 16111 and 16211. NetworkType maps to inherited address prefixes. | [network.rs blob 18db9a3](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/consensus/core/src/network.rs#L28-L115) and [NetworkId implementation](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/consensus/core/src/network.rs#L191-L280). This is a network-type/suffix identifier, not the accepted immutable Qaspa Chain ID. |
| P2P version message | The current wire VersionMessage carries protocol version, network string, services, timestamp, address, peer ID, user agent, relay flag and subnetwork ID; it has no Chain ID or genesis-hash field. | [p2p.proto blob d8a35ca](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/protocol/p2p/proto/p2p.proto#L145-L157); [version conversion blob 02a14aa](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/protocol/p2p/src/convert/model/version.rs#L10-L48). |
| Handshake validation | Qaspa constructs the version message from config.network_name() and rejects a peer when its network string differs. It then selects flows based on protocol version. No immutable Chain ID or genesis comparison is visible in this handshake path. | [flow_context.rs blob b9c4c88](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/protocol/flows/src/flow_context.rs#L699-L746). The current Qaspa P2P protocol version is 9; the inspected upstream source reports 11 ([upstream flow_context.rs blob f85d70a](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/protocol/flows/src/flow_context.rs#L60-L63)). That mismatch may prevent current upstream peers from completing a connection, but a protocol-version mismatch is not a chain-identity mechanism and must not be relied upon for network isolation. |
| DNS resolution and outbound selection | ConnectionManager resolves each configured seeder with the OS ToSocketAddrs resolver, inserts returned IPs into the address manager and attempts outbound connections. The application path does not verify a signed seed record or persist the DNS source/owner with each address. | [connectionmanager blob 77400e0](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/components/connectionmanager/src/lib.rs#L25-L36) and [DNS seeding implementation](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/components/connectionmanager/src/lib.rs#L230-L300). OS resolver behavior/DNSSEC configuration is outside this code's explicit verification contract. |
| Peer address gossip | An accepted peer can return up to 2,500 addresses; the node inserts them into an address store capped at 4,096 entries. The node sends up to 1,000 randomly selected stored addresses in response. The address entry records address and connection-failure count, not the peer/source that supplied it. AddressManager.add_address visibly rejects loopback and unspecified IPs, but does not itself require a publicly routable address. | [address flow blob 98fdf5f](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/protocol/flows/src/v7/address.rs#L14-L95); [address-store entry blob fe4ddb2](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/components/addressmanager/src/stores/address_store.rs#L12-L32); [address admission](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/components/addressmanager/src/lib.rs#L261-L272). This is peer exchange, not a guarantee of independent or Qaspa-only peer provenance. Private/link-local/documentation-address acceptance may be intentional for private networks; its public-network impact needs an explicit test before being classified as a defect. |
| IP-prefix diversity | Outbound selection weights addresses by failed-connection history and normalizes by IP prefix bucket: IPv4 /16, IPv6 /64. | [address manager blob a230d78](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/components/addressmanager/src/lib.rs#L340-L460); [PrefixBucket definition](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/utils/src/networking.rs#L35-L75). This is a useful IP-prefix heuristic, but it does not measure ASNs, hosting providers, legal operators, regions or physical/network-path independence. |
| Daemon seeding policy | When explicit --connect peers are absent and DNS seeding is enabled, the daemon passes config.dns_seeders into the connection manager. Explicit connect-only mode disables normal DNS and inbound/outbound peer targets. | [daemon.rs blob 7fcb0bf](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/kaspad/src/daemon.rs#L543-L550). The Rust Args struct/parser exposes --nodnsseed; its embedded usage text also mentions --dnsseed/--grpcseed, but those are not fields/options in the inspected parser and should not be assumed to be working overrides. [args.rs blob 1183b3c](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/kaspad/src/args.rs#L30-L100) and [argument parser](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/kaspad/src/args.rs#L390-L420). |
| Existing network E2E scope | The checked-in multi-node tests start 2–5 local nodes, use explicit loopback seed addresses and disable DNS seeding. They test local P2P connectivity/restart, not public DNS, independent operators, ASNs, routing or cross-network identity. | [network_integration.rs blob a279e8c](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/tests/network_integration.rs#L240-L310); [network_e2e.sh blob 8abd85f](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/tests/network_e2e.sh#L85-L170). The existing [NETWORK_TESTING.md](https://github.com/qaspa-org/qaspa/blob/e443fadee6682e4efda3366497f6d0c9cf2a8375/docs/NETWORK_TESTING.md) is a local integration guide, not public-network qualification. |

### Source-audit conclusion boundary

This audit identifies a **pre-launch identity/bootstrap gap**, not a selected fix:

- The accepted fresh-Qaspa-genesis and immutable-Chain-ID direction is not represented by the current inherited GENESIS, NetworkId, address-prefix, seed-list and P2P version-message baseline.
- Kaspa seed domains are not a Qaspa seed-provider set. Current upstream protocol-version differences may cause connection failures, but version mismatch is incidental and cannot establish cryptographic network separation.
- Prefix-bucket balancing reduces one narrow form of IP concentration; it does not establish ASN/operator/hosting diversity or resist a coordinated eclipse by an adversary controlling several prefixes.
- Current local E2E evidence does not qualify DNS bootstrap, peer-source poisoning, cross-network rejection or public Internet propagation.

Do not solve this by merely renaming the HRP, changing a port, replacing a DNS hostname or bumping PROTOCOL_VERSION. P0-03/D02 requires one consistent expected identity across genesis, P2P handshake, RPC, wallet/signing, mining, services and the release manifest. The exact byte/field construction remains governed by the normative P0-03 contract and owner decisions; this research report does not invent it.

### Required evidence to close this research lane

1. A source-backed identity map showing the selected immutable Chain ID, genesis commitment, network profile, address mapping, signing domain, P2P handshake, RPC identity and data-directory mapping.
2. A fresh-node test where Qaspa peers connect to Qaspa, while Qaspa↔Kaspa Mainnet and Qaspa↔Kaspa Testnet peers are rejected at the identity boundary before address gossip/IBD/relay.
3. A Qaspa-specific seed inventory with operator, domain/registrar, authoritative DNS, hosting/ASN, region, update process, health checks, failure contact and independent provenance. Preserve unknown ownership as unknown.
4. Seed outage/stale-answer/poisoned-answer tests, plus peer-address gossip tests for source provenance, private/link-local/documentation ranges and prefix/ASN concentration.
5. A repeatable public Testnet measurement run with independent operators and network paths; local loopback success is only a harness check.

## 5. Evidence collection protocol

Every observation must retain the raw source, retrieval time, measurement window, units, node version, configuration and known coverage. Never combine observations with incompatible windows or normalize missing nodes/ASNs to a complete network total.

For a future public Testnet, collect at least:

1. **Bootstrap observations:** fresh-node success/failure by seed source; seed operator and hosting; DNS answers from multiple resolvers and times; whether peer gossip discovers additional independent peers.
2. **Topology observations:** visible node count, unique ASNs, hosting providers, regions and known operators; unknown ownership remains explicitly unknown.
3. **Propagation observations:** block/transaction propagation p50/p95/p99, stale/orphan observations, message sizes, block rate, node resource load and network conditions.
4. **Resilience observations:** seed outage, stale seed records, peer churn, isolated node, delayed link, network partition/reconnect and recovery from a clean data directory.
5. **Mining-path observations:** miner-to-node and miner-to-pool/gateway connection availability, job freshness, share submission delay/loss and failover behavior where a pool path exists.

A node count is not an independence metric. An ASN count is not a hardware-ownership census. A successful local partition test is not a live Internet routing audit. Report each observation at the level it actually measures.

## 6. Testnet/Mainnet relevance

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

## 7. What remains unknown

- No public Qaspa Mainnet topology exists from which to estimate actual node, ASN, operator or mining-path concentration.
- The current code's handling of private, link-local, documentation and non-public peer-advertised addresses has not been qualified for a public Qaspa network; the current address-admission behavior may be intentional for private networks.
- No live Qaspa propagation distribution exists to compare with the selected GHOSTDAG delay assumptions.
- Bitcoin-era routing attack resource estimates cannot be transferred to Qaspa without fresh topology and routing measurements.
- No source here establishes a universally safe peer count, seed count, confirmation depth or network diversity threshold.

## 8. Agent handoff

Next useful work is to inspect the exact Qaspa P2P/seed implementation and configuration, then prepare a repeatable multi-operator Testnet measurement plan. Do not introduce new discovery infrastructure, mandatory operator identities, peer allowlists, routing dependencies or consensus changes from this report alone.

**Research boundary:** RQ-19A–F is a source and evidence collection lane under existing D02/D13/D17 and R12/R19, with the identity/bootstrap gap routed to existing P0-03/G1. It does not reopen the accepted kHeavyHash/GHOSTDAG direction, select a seed operator or authorize a new network architecture, and it does not block independent Core, Wallet, Mining or Services implementation.
