# RQ-19 — Public network bootstrap, peer diversity and routing resilience

**Status:** source collection v6, implementation-status refresh 9 December 2026 at master `f294ded87468b69edb025a2bca72f7e541f284b6`. The detailed table preserves the 8 December source audit. Public Mainnet/Testnet profiles retain inherited genesis/seeds and `pq_chain_id: None`; the controlled PQ devnet has an existing Chain ID + genesis binding in the Version network string. Mining #34, Wallet #37 and Services #35 are now merged. Their bounded local evidence does not close public P0-03/G1. Comparative sources establish no Qaspa-specific public-network thresholds; no public network design is selected here.

**Existing authority:** [QASPA MVP — P0 network identity](../QASPA_MVP.md), [D02/D13/D17](../DECISION_REGISTER.md), [R12/R19](../RISK_REGISTER.md), [Testnet/Mainnet readiness checklist](../LAUNCH_READINESS_CHECKLIST.md), [current status](../STATUS.md), [RQ-18 mining and pool research](MINING_DECENTRALIZATION_AND_POOLS_2026-12-08.md). [Stage B integration/recovery Goal](../execution/NETWORK_RECOVERY_RELEASE_GOAL.md).
**9 Dec execution-boundary cross-check:** the new [Stage B End-to-End Integration, System Integrity and Recovery Goal](../execution/NETWORK_RECOVERY_RELEASE_GOAL.md) consumes the existing immutable identity contract for service-side source verification (including G7.3), but explicitly leaves the independent public Qaspa Genesis/Chain ID/bootstrap implementation (P0-03/G1) with Core/Network owners. Therefore, service-side endpoint identity checks must not be reported as closure of the public P2P identity gap documented here. The Goal is an implementation/recovery handoff, not a new wire-format decision or approval of a particular Chain ID encoding.


**Current source clarification:** `Params::network_name()` returns a string containing the PQ Chain ID and genesis hash when `pq_chain_id` is configured; `FlowContext::initialize_connection` compares that full value and rejects a mismatch before normal peer operation. Thus the absence of separate protobuf fields does **not** mean the controlled PQ devnet has no immutable identity binding. Public profiles without a configured PQ Chain ID retain the legacy name path. This distinction was under-specified in the original source table and supersedes any broader absence claim below. Sources: [profile identity](https://github.com/qaspa-org/qaspa/blob/f294ded87468b69edb025a2bca72f7e541f284b6/consensus/core/src/config/params.rs), [handshake comparison](https://github.com/qaspa-org/qaspa/blob/f294ded87468b69edb025a2bca72f7e541f284b6/protocol/flows/src/flow_context.rs), [merged Mining receipt](../execution/MINING_NETWORK_RECEIPT.md).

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
## 4. Historical Qaspa public-profile source audit — 8 Dec snapshot

**Audit snapshot:** Qaspa master `8b8133efa56d998b0e3ad20af5dc639f5e4b9865` (8 Dec 2026, commit timestamp 21:29:07 UTC). This is a source/configuration audit, not a live DNS query or a deployed-network measurement. The upstream comparison remains `kaspanet/rusty-kaspa` master `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` (latest upstream master checked in this pass).

**Historical candidate cross-check (8 Dec earlier snapshot; do not treat these SHAs as current heads):** Sync #29 and Core #33 were merged into Qaspa master (merge commits `9997a346e848ca256df853244f53c9aaf878c8c7` and `ae341d771216d7c165e356e673a3cf06b1b9cdfa`). At that audit point, Mining #34 was `27ea2316ae354b98570e910aa986eac87d793b36`, Services #35 was `a5ce161aa0ae472a3185c00aea639c3f520ab0a8`, and Wallet #37 was `ef9447d9f878c1b2f5b8b70edc188c4246cbbd67`. The nine audited network/identity code-file blobs were identical across that master and those candidate snapshots. This establishes a dated source comparison only; it is not a claim about later branch heads.

| Source surface | Exact source observation | 8 Dec public-profile snapshot evidence and interpretation |
|---|---|---|
| Mainnet genesis | Qaspa `GENESIS.hash` begins `58 c2 d4 19 ... 99`; the exact 32-byte constant matches the inspected upstream Kaspa Mainnet genesis bytes. | [Qaspa genesis.rs](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/consensus/core/src/config/genesis.rs#L116-L145) (`fb8aff2e`); [upstream genesis.rs](https://github.com/kaspanet/rusty-kaspa/blob/68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1/consensus/core/src/config/genesis.rs#L116-L145) (`3af172fc`). This is inherited Kaspa Mainnet genesis data, not a fresh Qaspa production/testnet genesis. |
| Mainnet/Testnet seed lists and chain-ID configuration | `MAINNET_PARAMS` still names Kaspa-operated DNS domains; `TESTNET_PARAMS` still names Kaspa Testnet seed domains. `MAINNET_PARAMS` sets `pq_chain_id: None` and uses the inherited `GENESIS`. | [Current params.rs](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/consensus/core/src/config/params.rs#L549-L675) (`7b98ffc7`). No live DNS answer set was captured; this is a code/configuration finding only. |
| Network ID, name, ports and address prefix | `NetworkId` is `{ network_type, suffix }`, documents itself as a Kaspa network instance and `to_prefixed()` emits `kaspa-`. It is not the accepted immutable Qaspa Chain ID. | [Current network.rs](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/consensus/core/src/network.rs#L28-L115) and [NetworkId](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/consensus/core/src/network.rs#L198-L280) (`3e2be95b`). |
| P2P version message | The wire `VersionMessage` contains a protocol version and a `network` string, but no immutable Chain ID or genesis-hash field. | [Current p2p.proto](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/protocol/p2p/proto/p2p.proto#L145-L157) (`d8a35cac`); [version conversion](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/protocol/p2p/src/convert/model/version.rs#L10-L48) (`02a14aaa`). |
| Handshake validation | The initializer compares `config.network_name()` with the peer Version network value. For a configured PQ devnet, that value binds Chain ID + genesis; for the inherited public profiles it is a legacy network name. The original audit omitted this configuration distinction. | [Pinned flow_context.rs](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/protocol/flows/src/flow_context.rs#L707-L746) and [current Params::network_name](https://github.com/qaspa-org/qaspa/blob/f294ded87468b69edb025a2bca72f7e541f284b6/consensus/core/src/config/params.rs). |
| DNS resolution and outbound selection | The connection manager resolves each configured seeder with the OS `ToSocketAddrs` resolver and inserts returned IPs into the address manager. No signed seed record or seed-source provenance is persisted in this path. | [Current DNS seeding](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/components/connectionmanager/src/lib.rs#L294-L330) (`f3d270e4`). OS resolver/DNSSEC configuration is outside this code's explicit verification contract. |
| Peer address gossip and source provenance | An accepted peer can return up to 2,500 addresses; the node sends up to 1,000 stored addresses. The address-store entry records the address and connection-failure count, not the peer/source that supplied it. | [Address exchange](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/protocol/flows/src/v7/address.rs#L14-L95) (`98fdf5fe`); [stored entry](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/components/addressmanager/src/stores/address_store.rs#L12-L24) (`fe4ddb24`). |
| Public address admission | `AddressManager.add_address` rejects loopback and unspecified addresses, but does not itself require a publicly routable address. Private/link-local/documentation/multicast/reserved handling needs an explicit public-profile policy and tests; private/dev profiles may intentionally need local addresses. | [Current admission](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/components/addressmanager/src/lib.rs#L261-L275) (`a230d78a`). Do not label private-network support a defect without checking profile context. |
| IP-prefix diversity | Outbound selection weights peers by connection-failure history and normalizes over an IP prefix bucket: IPv4 first 2 octets (/16), IPv6 first 8 octets (/64). It does not measure ASN, hosting provider, legal operator, region or physical/network-path independence. | [PrefixBucket](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/utils/src/networking.rs#L35-L65) (`b7a33977`); [selection](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/components/addressmanager/src/lib.rs#L340-L460) (`a230d78a`). |
| DNS seeding controls | When explicit `--connect` peers are absent and DNS seeding is enabled, the daemon passes configured DNS seeders to ConnectionManager. `--connect` disables ordinary DNS seeding and inbound/outbound peer targets for connect-only mode. | [Current daemon selection](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/kaspad/src/daemon.rs#L575-L585) (`7e1da500`); [Args field](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/kaspad/src/args.rs#L80-L100) (`8f8350c9`). |
| Existing network E2E scope | The shell network E2E starts local devnet nodes, disables DNS seeding and connects peers through loopback addresses. This proves a local harness path, not public DNS, independent operators, ASNs, routing or cross-network identity. | [Current network_e2e.sh](https://github.com/qaspa-org/qaspa/blob/8b8133efa56d998b0e3ad20af5dc639f5e4b9865/tests/network_e2e.sh#L85-L170) (`8abd85fa`). |

**Historical code-blob equality at the 8 December candidate snapshot:** `genesis.rs` `fb8aff2e`, `params.rs` `7b98ffc7`, `network.rs` `3e2be95b`, `p2p.proto` `d8a35cac`, `flow_context.rs` `b9c4c886`, `version.rs` `02a14aaa`, `connectionmanager` `f3d270e4`, `addressmanager` `a230d78a`, and `utils/networking.rs` `b7a33977` matched between the pinned master and the then-current PRs #34/#35/#37.

These were unmerged candidate snapshots on 8 December. All three PRs have since merged. The remaining public-profile genesis/bootstrap gap must be separated from the controlled devnet identity contract, which is already implemented.
### Source-audit conclusion boundary

This audit identifies a **pre-launch identity/bootstrap gap**, not a selected fix:

- The accepted independent public identity/bootstrap direction is not established by the inherited Mainnet/Testnet genesis, seed lists and legacy profile names. The controlled PQ devnet binding is a separate existing implementation.
- Kaspa seed domains are not a Qaspa seed-provider set. Current upstream protocol-version differences may cause connection failures, but version mismatch is incidental and cannot establish cryptographic network separation.
- Prefix-bucket balancing reduces one narrow form of IP concentration; it does not establish ASN/operator/hosting diversity or resist a coordinated eclipse by an adversary controlling several prefixes.
- Current local E2E evidence does not qualify DNS bootstrap, peer-source poisoning, cross-network rejection or public Internet propagation.

Do not solve this by merely renaming the HRP, changing a port, replacing a DNS hostname or bumping PROTOCOL_VERSION. P0-03/D02 requires one consistent expected identity across genesis, P2P handshake, RPC, wallet/signing, mining, services and the release manifest. The exact byte/field construction remains governed by the normative P0-03 contract and owner decisions; this research report does not invent it.

### Public identity requirements to qualify — no wire redesign selected

Use the canonical Chain ID and genesis identity already owned by P0-03 across the node, signing domain, P2P handshake, RPC, bridge, Wallet, Services and release manifest. The controlled profile already encodes the tuple into the Version network string. A separate protobuf field is one possible representation, not a new requirement imposed by this research; do not add a second identity authority merely because the current wire message has a field named `network`.

For the approved public profile, demonstrate that absent or mismatched identity fails before normal gossip/IBD/relay, and that each RPC/watch/bridge connection verifies its own endpoint. Dedicated Qaspa genesis and bootstrap configuration remain necessary public-profile evidence. The existing private/dev workflow must retain its bounded scope.

The Version value is self-asserted by a peer. Matching the expected identity prevents accidental cross-network operation; it does not authenticate an honest operator or make invalid headers, transactions or state acceptable. Normal consensus validation remains mandatory.

Qualification should cover correct identity, wrong Chain ID, wrong genesis, a legacy/missing identity, and an endpoint that changes identity across reconnect. These are existing identity requirements to qualify, not authorization for a new transport-authentication system or wire format.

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

## 8. Historical exact-source recheck — 8 December 2026

Qaspa master advanced to 8b8133efa56d998b0e3ad20af5dc639f5e4b9865 after the documentation-only research merge and a CI-only devnet-prealloc workflow change. The following table records the master and active implementation heads checked then:

| Source file | master 8b8133 | Mining #34 a73bdaa | Services #35 a5ce161 | Wallet #37 edc3abde |
|---|---|---|---|---|
| protocol/p2p/proto/p2p.proto | d8a35cac6ed31b13cf2b7db1b2fdbd3ca4042085 | same | same | same |
| protocol/p2p/src/convert/model/version.rs | 02a14aaa9cb890ddbbd7cb55aee279b6fe18befa | same | same | same |
| protocol/flows/src/flow_context.rs | b9c4c886c9f0513e6e61aa39446902aa11b34bba | same | same | same |

The P2P version message carries a protocol version and network string without separate Chain ID/genesis fields. The `network_name()` configuration path nevertheless embeds both for the controlled PQ devnet, as clarified at the top of this report. The historical Mining RPC non-loopback guard and UTXO-index error propagation are additional service-layer checks; neither alone describes the complete handshake identity behavior.

The matching blob SHAs establish the exact historical source snapshot. They do not prove absence of identity data inside the network string. Public Mainnet configuration and inherited seeds/genesis still require public-profile qualification.

This re-check does not select a new wire format or operator model. P0-03/G1 remains the owner-facing closure boundary.

## 9. Agent handoff

Next useful work is to qualify the owner-approved public P0-03 profile against the existing identity implementation, then prepare a repeatable multi-operator Testnet measurement plan. Do not introduce new discovery infrastructure, mandatory operator identities, peer allowlists, routing dependencies or consensus changes from this report alone.

**Research boundary:** RQ-19A–F is a source and evidence collection lane under existing D02/D13/D17 and R12/R19, with the identity/bootstrap gap routed to existing P0-03/G1. It does not reopen the accepted kHeavyHash/GHOSTDAG direction, select a seed operator or authorize a new network architecture, and it does not block independent Core, Wallet, Mining or Services implementation.
