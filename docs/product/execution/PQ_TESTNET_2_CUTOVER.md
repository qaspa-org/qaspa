# Qaspa · pq-testnet-2 cutover checklist

26 December 2026 · Working copy for the team. Use [Public Testnet readiness §2](../LAUNCH_READINESS_CHECKLIST.md#2-before-a-public-testnet), the [MVP](../QASPA_MVP.md), [team split](../TEAM_EXECUTION.md) and [decisions](../OPEN_DECISIONS.md) as authority. These work references organize existing checks and suggested operations. They create no new gates and authorize no deployment.

## Where to start

**Hosts available.** [План для Артёма](CONTABO_TESTNET_RU.md) · Follow [Artem’s closed Contabo runbook](CONTABO_TESTNET_RUNBOOK.md) in order. Start with a restricted rehearsal. Use this checklist as the evidence ledger. For outstanding work use [Artem's eight local tasks](TESTNET_SERVICES_TASKS.md) and [the PostgreSQL storage investigation](INDEXER_STORAGE_RESEARCH.md). Explorer and the indexer already run. Preserve the current deployment and prepare a separate Testnet database. The initial design uses one primary indexer source. A second archive does not automatically provide failover for every client.

**On deployment day**, use this page alongside the [host commands](../../../testnet/deploy/pq-testnet-2/README.md). Check the selected revision of the instructions against the binaries actually being deployed. Keep a private copy of the execution record for each attempt. Never use the closed rehearsal as evidence of public topology.

| When | What to check | When to hold |
|---|---|---|
| Before installing | A–C, G and J. Confirm the candidate, provider terms, archive mounts, host roles and access recovery. Check the [Contabo role proposal](INDEXER_STORAGE_RESEARCH.md#contabo-host-roles). Verify usable space per host and archive region separation. | Wrong identity, unavailable mount, missing mining permission or unprotected payout keys |
| Before first mining | K01–K05. Start **both** archives first. Verify their peer connection, then enable only B's miner. | Either archive is missing, identity differs or the payout address is wrong |
| With final candidate images | E, F, H and K06–K08. Reuse the CLI and disposable keys for the final money-path test. Run fault injections on an isolated copy. | No evidence of a mature reward spend, recovery or agreement at a common checkpoint |
| Before switching the existing Explorer | D and L. Validate API, Socket and the index against the same Testnet checkpoint through a restricted client. Retain the old targets and database. | Missing history, inconsistent balances, unrecoverable data or no tested route back |
| Before public opening | M, N and P01–P05. Review the actual evidence against the release checklist. | Missing applicable evidence or no owner decision for this exact manifest |
| After switching | P06 and Q. Watch progress and keep the rollback operator available. | Withdraw an affected route on bad data. Preserve the chain and databases. |

**Scope.** E covers the test CLI on candidate artifacts. No user wallet development is assigned. Reuse working DNS, TLS, proxy and application deployments. Adapt only the settings that must change. A restore rehearsal uses the existing tools. Building a new backup scheduler is outside this handoff. The storage investigation informs placement and capacity planning without approving a schema change.

## Evidence and baseline

**Version boundary.** This checklist records the existing pq-testnet-2 ML-DSA-44 / MuHash implementation. [Draft PR 305](https://github.com/qaspa-org/qaspa/pull/305) proposes a different first public profile. Resolve the current decision and implementation before public qualification. Update every identity, admission, signing, state, wallet, recovery and Services expectation for the selected profile. Never carry a passing result across profiles.

- Read-only source snapshot [master 4f119ef76](https://github.com/qaspa-org/qaspa/commit/4f119ef7656389c36c768b7f0d12c69f07b0d431). [#303](https://github.com/qaspa-org/qaspa/pull/303) merged. [#304](https://github.com/qaspa-org/qaspa/pull/304) was open at `43ecf4455763b923ee7a6400f368868bc253fe37`. [0.1.0](https://github.com/qaspa-org/qaspa/releases/tag/pq-testnet-2-0.1.0) uses `c9f0f63add818db71ecd50e753da66155cf7bc91`. Recheck all three before choosing a candidate.
- [Host instructions](../../../testnet/deploy/pq-testnet-2/README.md) cover node, miner and optional edge. [Preflight](../../../testnet/deploy/pq-testnet-2/preflight.sh) checks effective identity and unsafe RPC. [Image rehearsal](../../../testnet/deploy/pq-testnet-2/check-images.sh) passes node arguments directly, so it cannot certify host TOML, peer layout or restored history.
- [Services Compose](../../../services/docker-compose.yml) starts a local devnet. [Pilot operations](../../../services/release-bundle/ops.sh) target a separate devnet setup. Indexer, API, Socket and Explorer have Testnet support. Verify their composition. [Distribution](../../../.github/workflows/testnet-release.yml) extracts four programs from the bundle. A successful program release does not deploy the full Services stack.
- Reuse [wallet E2E](../../../.github/workflows/wallet-stage-b.yml), [live-chain assertions](../../../services/e2e-tests/live-chain/integrated.sh), [mining checks](../../../.github/workflows/mining-network.yml) and [Services handoff](../../../.github/workflows/services-live-chain.yml). Verify the actual profile. [Full-depth recovery](../../../testing/integration/src/pq_recovery_tests.rs) runs on Devnet1.
- Bound claims to solo software mining, covered key batches and MuHash with limited state assurance. Keep pool, faucet, Stage A, Mainnet monetary changes and broader wallet promises out of the critical path. Record the existing software-only exception and all limits. Do not require external certification.

### Values to compare before starting

Read again from the selected [fixture](../../../testing/fixtures/pq_address_profiles_v1.json), [profile report](../../../kaspad/src/profile_report.rs) and [deployment example](../../../testnet/deploy/pq-testnet-2/kaspad.toml.example). Replace stale evidence if the candidate changes.

| Consumer | Expected at this snapshot |
|---|---|
| Node, wallet, address, database | `--pq-testnet`, `testnet-2`, `qaspa-test2`, `qaspa-pq-testnet-2` |
| Genesis | `b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4` |
| Chain ID | `d6c302407cab7919b99e4607e5c624d80362815ae7debfadb2a5cd41126923d7` |
| Indexer and API / Socket | `ADDRESS_PROFILE=pq-testnet-2` / `EXPECTED_NETWORK_NAME=kaspa-testnet-2`. Supply `EXPECTED_GENESIS_HASH` to all three. [Socket transport](../../../services/socket/kaspad/KaspadThread.py) uses TLS off loopback. |
| Node host bindings | P2P 16411. Loopback gRPC 16210, Borsh 17210, JSON 18210 if enabled. Devnet Compose 16110 and pilot 16610 belong to other deployments. |
| Explorer | Build [browser URLs](../../../services/explorer/app/config.ts) for the target. [Genesis coverage](../../../services/explorer/app/utils/qaspa.ts) determines known profile. |
| Mining and load | 10 BPS target, 1,000 DAA maturity. Follow [§7.2](../PRELAUNCH_IMPLEMENTATION_PLAN.md#72-owner-selected-operating-target-and-engineering-experiment-for-d18) for Linux x86_64, four logical CPUs, 16 GiB RAM, SSD, 100 Mbit/s target and experimental thresholds. |

### Execution record

Use a fresh copy per candidate. Record the applicable readiness state, environment, UTC, actual result, command, sanitized evidence and reviewer before checking each item. For conditional cases record the approved scope and reason for deferral. Keep private operational details outside Git. On a change compare inputs and reopen affected checks. Estimates exclude waiting for infrastructure, CI, mining, pruning and independent operators.

| Candidate SHA / tag / image digests | Profile / manifest | Run window UTC | Environment / operators | Decision / owner / time |
|---|---|---|---|---|
| Pending | Pending | Pending | Pending | Hold pending review |

| Item | Status / actual vs expected | Command / run / artifact | Reviewer | Blocker / next action |
|---|---|---|---|---|
| … | … | … | … | … |

**Roles** · Artem checks Services and deployment settings. Core/Network owns node behavior and native archives. Integration coordinates final CLI and payment checks with the owner. Operator is a non-author. Escalate any changes to protocol, discovery or node semantics to the owner.

## A · Launch scope and responsibilities

Before the first run

- [ ] **A01 · Owner** Record the immediate scope. Two project archives from block one, one with a solo miner. Give Services and external onboarding separate milestones.
- [ ] **A02 · Owner** Keep a private roster of host, access, upgrade, backup and incident owners with alternates. Publish only roles.
- [ ] **A03 · Owner** Name a non-author to follow the instructions on a clean machine. Record who can halt rollout and who approves release.
- [ ] **A04 · Owner** Separate pilot, disposable rehearsal and persistent network. Compare paths, Compose projects, networks, container names, volumes, databases, ports, wallets and backups. Record pilot health before work.
- [ ] **A05 · Owner** Document the private rehearsal lifecycle before mining. Preserve data separately. A new public identity requires fresh state. Do not promote or reset any network implicitly.
- [ ] **A06 · Owner** Track open decisions with owners and dates. Include disk and traffic budget, provider terms, domains, discovery, tolerable backup lag and recovery time.

## B · Candidate selection and reproducibility

Before the first run

- [ ] **B01 · Owner** Refresh master, #304, later PRs, releases and affected areas through gh. Choose a full merged master SHA for deployment and justify any omitted relevant fixes.
- [ ] **B02 · Owner** Match tag, source SHA, program hashes and each image digest. Require explicit compatibility evidence before mixing the 0.1.0 CLI with a different node build.
- [ ] **B03 · Core/Network** Reproduce genesis from the manifest and independent vectors. Match Chain ID, network, HRP, zero premine, PoW, BPS, maturity, admission 2, signing v1 and disabled test features.
- [ ] **B04 · Core/Network** Compare running node responses with the executable report and fixture. Reject a pilot with incompatible admission and foreign databases without writes or automatic reset.
- [ ] **B05 · Owner** Check required results on that SHA plus PQ Core, Mining, Wallet, Services and packaging. Save run IDs and attempts. Record skips and cancellations separately.
- [ ] **B06 · Owner** Verify clean install and program reproducibility. Record platform, dependencies and discrepancies. Matching image labels alone cannot establish reproducibility.
- [ ] **B07 · Owner** Use testnet-release without a tag for a dry build. Record tooling and target revisions. For publication separately verify the signed tag and successful services-release-bundle for that exact target.
- [ ] **B08 · Artem** Inventory kaspad, miner-agent, kaspa-cli and stratum-bridge in the programs archive. Supply verified Services versions, sanitized configuration and startup steps separately.
- [ ] **B09 · Owner** Record node and PostgreSQL schemas, wallet and backup reader ranges, RPC and API versions. Identify a supported recovery path for each upgrade before installation.

## C · Artem · Deployment preflight

Before the first run

- [ ] **C01 · Artem** Prepare examples for archive A, mining archive B and ordinary C. Isolate containers, paths and ports on disposable hosts or networks. Compose fixes names and ports.
- [ ] **C02 · Artem** Compare resolved docker compose config against SHA, command, environment and mounts. Demonstrate that shell or Compose overrides cannot silently change the reviewed configuration.
- [ ] **C03 · Artem** For A and B require archival=true from first start. Coordinate effective flag reporting with Core. Refuse false or absent archive flags for these roles with a specific reason. Ordinary nodes may prune.
- [ ] **C04 · Artem** Check appdir=/app/data, persistent QASPA_DATA_DIR, owner 65532:65532 and container write access. Recreate on the fixture and read the same database.
- [ ] **C05 · Artem** Check wallet utxoindex, P2P listener and the other host in addpeer. Detect self-only, placeholder and unintended connect configurations that suppress discovery.
- [ ] **C06 · Artem** Inspect effective port bindings. Block public raw RPC, unsafe RPC, automatic yes and enabled reset-db. Keep miner stats and PostgreSQL private.
- [ ] **C07 · Artem** Check the mining role. Limit enable-unsynced-mining to the designated bootstrap node during the single-miner phase. Verify the reward address and reject another network.
- [ ] **C08 · Artem** Run test-preflight.sh and added negative cases individually on disposable images. Verify the exact rejection and a passing corrected configuration. Keep sanitized output.

## D · Artem · Connect Services to Testnet

Before the first run

- [ ] **D01 · Artem** Map existing deployment settings to a separate Testnet configuration against the running node. Exclude a second --pq-devnet daemon, fixture miner and pilot volume writes. Keep pilot startup functional.
- [ ] **D02 · Artem** Trace gRPC from each process. Verify a shared loopback namespace or protected transport for Socket. A separate container's 127.0.0.1 points to itself.
- [ ] **D03 · Artem** Use a dedicated Testnet database on [local SSD or NVMe](INDEXER_STORAGE_RESEARCH.md#local-storage-setup) with dedicated credentials. Test PostgreSQL and the indexer together on Storage VPS 30. Keep live files on the database host. Check the mount before initialization and verify table, index and WAL placement after migrations. Record a [size baseline](INDEXER_STORAGE_RESEARCH.md#read-only-baseline) before and after backfill. Verify SQL_URI and DATABASE_URL point to the intended database and cannot inherit an unrelated URL.
- [ ] **D04 · Artem** Exercise API migrations on empty storage, repeat startup and reject unsupported schemas. Start indexing after migrations. Prevent two concurrent writers.
- [ ] **D05 · Artem** Set indexer ADDRESS_PROFILE=pq-testnet-2, EXPECTED_GENESIS_HASH and KASPAD_HOST_1. Verify live Chain ID and admission. Enable ENABLE_UTXO_TABLE and ENABLE_ADDRESS_TX, disable ENABLE_STEALTH_INDEXING.
- [ ] **D06 · Artem** Set the same explicit API profile and genesis, KASPAD_ENABLED=true and KASPAD_RPC_ADDRESS. Prevent a missing ADDRESS_PROFILE from silently selecting generic behavior during deployment.
- [ ] **D07 · Artem** Set Socket EXPECTED_NETWORK_NAME=kaspa-testnet-2, EXPECTED_GENESIS_HASH and KASPAD_HOST_1. Verify subscription acknowledgement and new blocks on the validated connection.
- [ ] **D08 · Artem** Verify the deployed Explorer has browser-reachable VITE_API_BASE and VITE_SOCKET_URL. Check VITE_NETWORK_ID, VITE_ADDRESS_PREFIX and disabled VITE_ENABLE_STEALTH. Inspect rendered UI and requests from another client.
- [ ] **D09 · Artem** Test wrong genesis, devnet address, wrong Socket network, old admission and missing profile separately. Record the refusing component. Foreign chain data must never enter the index.
- [ ] **D10 · Artem** Verify cold start with node and PostgreSQL available, then migrations, writer, API, Socket and Explorer. Distinguish waiting for initial blocks from readiness.
- [ ] **D11 · Artem** Record changed settings, URLs, versions, stop, restart and recovery instructions. Include an isolated regression result for the previous devnet pilot.

## E · Integration · Reward, payment and CLI recovery

On the selected release images using disposable wallets

- [ ] **E01 · Integration** Verify the distributed CLI on clean Linux x86_64 with supported glibc. Give Alice and Bob separate home directories and disposable test keys. Keep wallet files off the miner.
- [ ] **E02 · Integration** Select network testnet-2, connect over Borsh and verify identity. Generate enough receive, change and reward keys for all payments. Exercise refusal before backup coverage.
- [ ] **E03 · Integration** For each batch run pq backup export and verify. Match the independent copy's SHA-256 before confirming custody. Open the backup in a clean profile.
- [ ] **E04 · Integration** Obtain Alice's pq payout and Bob's pq receive. Match qaspa-test2 addresses and key roles. Give the miner only the public payout address.
- [ ] **E05 · Integration** Mine a real PoW reward. Record block, outpoint and DAA. Verify no premature spend. At maturity after 1,000 DAA check spendable funds and actual use of that output.
- [ ] **E06 · Integration** Send Alice → Bob and Bob → a fresh Alice address. Record operation ID, txid, amount, fee and change in sompi. Reconcile inputs and outputs across both nodes at one checkpoint.
- [ ] **E07 · Integration** Simulate lost acknowledgement on the fixture. Reopen, run pq status and if needed pq resume for the same ID. Confirm identical signed bytes and exactly one accepted payment.
- [ ] **E08 · Integration** Test single-writer exclusion, write failure and reopen. Previously issued addresses and the original pending operation must survive.
- [ ] **E09 · Integration** Restore all required batches on a clean machine. Check a late payment to an old address, change, balance and another spend. A stale backup cannot promise coverage for missing keys.
- [ ] **E10 · Integration** Exercise key and operation exhaustion, corrupt backup, wrong password and wrong network. Preserve the original and disclose incomplete history.

## F · Artem · Reconcile index, API and Explorer

Rehearse on fixtures first. Repeat payment-dependent checks with E on the selected build.

- [ ] **F01 · Artem** Start with an empty database on a short chain. Check coverage from genesis, an early block, a payload transaction body and accepted order. Record a common checkpoint and durable index cursor.
- [ ] **F02 · Artem** Inspect API /ready, identity, coverage and cursor freshness. Check Socket /ready, subscription and event freshness separately. A live HTTP process may still lag.
- [ ] **F03 · Artem** Reconcile reward, both payments, change, fee, UTXOs and balances across node, SQL, API and Explorer at one checkpoint. Separate spendable and immature amounts, principal and fee.
- [ ] **F04 · Artem** Use a clean browser to search block hash, txid and qaspa-test2 address. Check deep links, refresh, copy, Testnet label and 1,000 DAA maturity.
- [ ] **F05 · Artem** Check exact sompi amounts including a fixture above 2^53. Distinguish unknown address, zero balance, wrong network, missing data and API outage. [Delay an older history page](INDEXER_STORAGE_RESEARCH.md#explorer-during-a-delay) on a fixture and verify automatic recovery without a page reload.
- [ ] **F06 · Artem** Stop the fixture writer and continue mining and spending. Observe lag. Restart at the saved cursor and verify gap-free, duplicate-free transition to live updates.
- [ ] **F07 · Artem** Restart API, Socket and node one at a time. Validate client resubscription, repeated identity checks, API catch-up and event deduplication.
- [ ] **F08 · Artem** On the isolated network exercise a reorg. Verify removal and reacceptance, a conflicting spend, balance rollback and history matching selected-chain acceptance.
- [ ] **F09 · Artem** Use incomplete history and an invalid cursor on the fixture. Retain verified rows, expose limited coverage and recover from a complete source without silent reset.
- [ ] **F10 · Artem** Dump PostgreSQL, restore to a different database and resume. Separately rebuild an empty index from an archive. Verify early and latest payments on both paths.

## G · Monitoring and incident ownership

Before the first run

- [ ] **G01 · Core/Network** Choose sampling windows, tolerance and recipients from observations. Distinguish slow bootstrap, maintenance and unexpected stalls. Record thresholds with units.
- [ ] **G02 · Core/Network** Show profile, version, uptime, sync, DAA, BPS, block age, peers and latest common point per node. Detect persistent divergence.
- [ ] **G03 · Core/Network** Track hash rate, job age, accepted and rejected blocks and miner-agent state. Detect a running process receiving no fresh jobs.
- [ ] **G04 · Core/Network** Measure CPU, RAM, swap/OOM, I/O, disk errors, space, inodes, traffic and growth of archives, WAL, PostgreSQL and logs. Test reserve alerts per local filesystem. With Artem, simulate [incorrect data paths and unavailable backup storage](INDEXER_STORAGE_RESEARCH.md#isolated-rehearsal). Check indexing continues during a backup transfer failure.
- [ ] **G05 · Artem** Show cursor lag, history coverage, API /ready, latency and errors, DB connections, Socket subscription and age of the last verified event.
- [ ] **G06 · Artem** Track last successful backup, verified coverage and last successful restore drill. Use only public wallet observations for monitoring.
- [ ] **G07 · Owner** On the fixture stop miner, peer, indexer and telemetry individually. Verify test alert delivery, reason, owner, recovery instructions and resolution for each.
- [ ] **G08 · Owner** Show missing telemetry as unknown. Redact passwords, keys, wallet files, full environments and private addresses from reports.

## H · Integrated local rehearsal and failure drills

Prepare the isolated environment now. Run the full sequence when candidate images are available.

- [ ] **H01 · Owner** Assemble a repeatable Linux rehearsal. Bring up both archives before mining, join an empty ordinary node later and run E and F on that build. Save a stage-by-stage record.
- [ ] **H02 · Core/Network** Verify single-miner startup, loss of the second peer and recovery after a long fixture pause. Record recovery time and behavior without the bootstrap exception.
- [ ] **H03 · Core/Network** Exercise partition and reconnection. Pause fixture mining for a stable comparison of common block, DAA, state and accepted transactions. Resume and verify progress.
- [ ] **H04 · Core/Network** Cleanly stop an archive. Reopen offline, then start a restored copy on separate empty storage offline. Verify early bodies before network synchronization.
- [ ] **H05 · Owner** Rehearse a compatible rolling update and return to the previous version on a copy. Reject incompatible upgrades before database changes. Keep reset separate from rollback.
- [ ] **H06 · Owner** Simulate archive loss, write failure and disk pressure with fixture limits. Preserve the last full copy and demonstrate recovery without deletion.
- [ ] **H07 · Owner** Compare pilot health with A. Retain deviations, step timings, redacted logs and open questions for the first day on hosts.

## J · Host acceptance before the first block

On assigned hosts

- [ ] **J01 · Owner** Record role, operator, provider, region, ASN, storage, recovery access and plan-specific mining permission. Exclude mining on Storage VPS. Confirm VDS permission before J05.
- [ ] **J02 · Owner** Verify independent storage failure domains for archives A and B. Record shared dependencies, backup location, who can restore each and the effect of losing one account.
- [ ] **J03 · Core/Network** Compare OS, architecture, CPU, virtualization limits, memory, SSD and link with test targets. Compare usable storage on B with the 200 GB archive allowance. Standard VDS S has 180 GB before OS overhead. Record the capacity plan. Check Docker Compose, Python 3.11+, image, backup and growth space, clock sync and reboot behavior.
- [ ] **J04 · Owner** Verify keyed administration, recovery console, secret and log permissions, OS maintenance, log rotation and inbound rules. Retain a tested access recovery method.
- [ ] **J05 · Core/Network** Before startup run bench-miner.sh on each permitted mining host against its disposable node without a competing miner. Save CSV, threads, node load and aggregate sustained hash rate.
- [ ] **J06 · Owner** Compare measurements with the provisional 6 MH/s assumption and genesis parameters. If difficulty must change, hold for owner review and refresh identity, vectors, consumers and B evidence.
- [ ] **J07 · Core/Network** Check real addresses, routes and mutual P2P reachability on 16411. Restrict closed rehearsal ingress at the infrastructure layer. Verify IPv4 and any active IPv6 paths.
- [ ] **J08 · Core/Network** From an authorized external client verify raw RPC 16210, 17210, 18210, database, stats, dashboards and internal ports are private. Repeat against actual Docker bindings after startup.
- [ ] **J09 · Artem** Prepare a regular clone at the chosen SHA on each host. Load verified images and compare labels, digests, .env, kaspad.toml and mounted device. Remove example addresses.
- [ ] **J10 · Artem** Run ./preflight.sh on A and ./preflight.sh --mining on B. Manually cover any remaining C checks. Verify monitoring and backup destinations before starting.

## K · Closed start of two archives and one miner

On assigned hosts

- [ ] **K01 · Core/Network** Start only node on both hosts first. Verify real database paths, archive roles, clean initial history or expected restore point and matching genesis. Leave foreign data untouched.
- [ ] **K02 · Core/Network** Check getServerInfo and getBlockDagInfo on both processes, advertised addresses in logs and A↔B connection. Resolve discrepancies before mining. Initial unsynced status is possible.
- [ ] **K03 · Artem** Match payout with the backed-up wallet's pq payout. Keep keys off hosts. Verify only B is configured to mine and both archives are active.
- [ ] **K04 · Core/Network** Enable the mining profile on B. Confirm work, hash rate, accepted block paying the intended address, receipt on A and advancing DAA on both.
- [ ] **K05 · Core/Network** Measure time to first block and BPS through difficulty adjustment. Compare common accepted checkpoints allowing for propagation delay. Moving tips may differ briefly.
- [ ] **K06 · Integration** Repeat the mature reward and transfer from E on deployed hosts. Verify acceptance on both archives and wallet reopen after restart. Use test funds only.
- [ ] **K07 · Core/Network** Join a clean ordinary C using the guide. Confirm sync, current state and continued relay. Verify A recovers after a clean restart while B stays up.
- [ ] **K08 · Owner** Record the first common checkpoint and initial archive coverage. Recheck externally reachable ports and pilot health. Pause further exposure on unexpected publication.

## L · Services cutover and restore on deployed hosts

On assigned hosts

- [ ] **L01 · Artem** Verify the same local Testnet cluster reopens after a pre-launch reboot. Review [combined load results](INDEXER_STORAGE_RESEARCH.md#combined-load-test) if Services share an archive host. Stage the verified D configuration against that database. Before routing traffic save previous application and route settings, an existing-data dump where applicable and a tested rollback path.
- [ ] **L02 · Artem** Wait for genesis backfill, verify continuous coverage and live handover. Repeat F reconciliation at a shared checkpoint. Retain txids and redacted responses.
- [ ] **L03 · Artem** Recheck existing DNS, certificates, HTTPS, proxied Socket.IO, CORS origins, rate limits and trusted proxies. Confirm an external browser never calls localhost or pilot APIs.
- [ ] **L04 · Artem** Test target routes with a restricted client first. After switching check /ready, a new transfer and Explorer updates externally. On failure withdraw the Testnet route. Restore the previous route only with its correct network label, or show maintenance. Never present Devnet data as Testnet.
- [ ] **L05 · Core/Network** Take a consistent stopped-A backup to separate storage while B remains intact. Record common checkpoint, duration, range and lag. Restore A to service and catch up before testing B separately.
- [ ] **L06 · Core/Network** Restore each copy to clean storage. Before peering verify chain, range, bodies, payload, ordering and effects through the checkpoint against an independent observation. Rejoin and confirm continuation.
- [ ] **L07 · Artem** Rebuild an isolated index from one surviving archive. Match early and recent history and balance with the node. Verify SQL restore separately and time both recovery paths.
- [ ] **L08 · Owner** Record backup schedule, retention and acceptable tail loss. Check actual backup age, available space and missed-backup alert.

## M · Public discovery and independent operators

Public qualification and release

- [ ] **M01 · Core/Network** Confirm public discovery method and Qaspa endpoints with the owner. Start a clean node without cached peers. Verify profile support separately if using DNS. Two project peers suffice for rehearsal.
- [ ] **M02 · Core/Network** Exercise one unavailable source, stale answers and responses without useful peers. Verify independent peer discovery and normal address exchange after recovery.
- [ ] **M03 · Core/Network** Check public gossip handling of loopback, private, unspecified, link-local, documentation, multicast and reserved addresses. Distinguish explicitly configured local peers.
- [ ] **M04 · Core/Network** Use isolated instances to verify bilateral rejection of other networks including inherited Mainnet and Testnet by immutable identity before gossip, IBD or relay. Capture the precise rejection reason.
- [ ] **M05 · Owner** Recruit at least three independently operated nodes. Record access, upgrades, recovery control, provider, ASN, region and actual paths. Two hosts under one administrator count as one operator.
- [ ] **M06 · Core/Network** With operators verify delayed join, restart, partition, reconnect and controlled reorg in an isolated rehearsal. Record convergence points and times.
- [ ] **M07 · Core/Network** Measure block and transaction propagation p50/p95/p99 across paths with clock offsets recorded. Compare against GHOSTDAG assumptions. Label LAN and emulated results.
- [ ] **M08 · Core/Network** Check changes in mining participation, DAA response and resumption. After independent miners join remove enable-unsynced-mining and confirm a stale node stops mining.
- [ ] **M09 · Core/Network** After actual pruning-point advancement join an empty node. Check proof, state import, interrupted and resumed IBD, restart and spend. Separately check early bodies on archives.
- [ ] **M10 · Core/Network** Verify the ordinary node's limited history and repeat full archive recovery after pruning. Controlled Devnet1 and short rehearsals leave this item open.
- [ ] **M11 · Core/Network** If offering public wRPC verify a separate edge, UTXO index, TLS, advertised Borsh and JSON routes, limits and reconnect. Exercise a real proxied request beyond /healthz. Otherwise keep edge private.

## N · Qualification of the selected build

Public qualification and release

- [ ] **N01 · Core/Network** Match specification and shared vectors for the selected per-input signature (ML-DSA-44 on the rehearsal profile), addresses, signing bytes and chain binding. Verify refusal of unknown versions, unsupported platforms and entropy failure.
- [ ] **N02 · Core/Network** Check classical fallback rejection at output creation, spend, change and reward boundaries. Exercise wrong-chain and cross-network replay cases.
- [ ] **N03 · Core/Network** Verify size, fee, mass and dust boundaries with real PQ witnesses. Check signed payload relay, acceptance, exact bytes after restart and unsupported-version refusal.
- [ ] **N04 · Core/Network** Reconcile blue, red and non-DAA reward paths, fees, maturity and reorg effects. Check stale template rejection and duplicate submission without double rewards.
- [ ] **N05 · Core/Network** Record the selected mining path and payout script. For a supported bridge verify a node-accepted block. Record the physical ASIC exception for software-only launch.
- [ ] **N06 · Core/Network** On a controlled deployment prepare mature funding, fees and 43,200 inputs. Exercise 36,000 ordinary payments over one hour at 10 per second, 80/20 one or two inputs and two outputs.
- [ ] **N07 · Core/Network** Record every outcome, latency, queue peak and drain time, CPU, RAM, storage, network, peer placement and signer. Spend after reopen. Compare with plan §7.2.
- [ ] **N08 · Owner** Match the same profile and SHA across H3 Mining → H4 Wallet with supplement → H5 Services. Retain producer run IDs, artifacts and final results. An independent rehearsal cannot close H5.
- [ ] **N09 · Owner** Resolve applicable review findings and map residual risks to owner decisions. Document state and snapshot assurance limits for the selected profile. Avoid a full PQ state claim.
- [ ] **N10 · Operator** On a clean machine follow published instructions for checksums, identity, discovery, sync, wallet creation, mining, mature spend, restart and recovery. Record every undocumented intervention.

## P · Opening decision

Public qualification and release

- [ ] **P01 · Artem** Align JOIN, node, wallet and mining guides, website and release. Replace placeholders and stale links only after verifying actual endpoints. State platforms, versions, ports and limitations.
- [ ] **P02 · Artem** Explain mining or transfers of matured test funds, zero monetary value, no Mainnet carryover, possible reset, backup obligations and safe reporting.
- [ ] **P03 · Owner** Prepare the public manifest with SHA, tag, digests, checksums, genesis, Chain ID, admission, endpoints, history and support limits. Verify downloads from a clean client.
- [ ] **P04 · Owner** Cross-check all applicable section 2 readiness items against this candidate. List remaining limitations, contact, responder and rollback plan. Hold if evidence is missing.
- [ ] **P05 · Owner** Obtain the owner's decision on exact manifest, version, date and public scope. Record UTC and release or hold. Reassess affected items when the build changes.
- [ ] **P06 · Operator** After authorized opening repeat external onboarding from a clean client. Check live endpoints, identity, new block and accepted payment in Explorer. Confirm pilot isolation.

## Q · After startup and incident response

Follow-up

- [ ] **Q01 · Owner** During the first hour after each switch compare peers, DAA progress, blocks, both archives, cursor, /ready, transactions and errors. Record before and after observations.
- [ ] **Q02 · Owner** During the first day recalculate disk and traffic headroom, check backup, load and overnight alerts. Repeat deep-history checks on actual pruning regardless of elapsed time.
- [ ] **Q03 · Core/Network** No blocks. Inspect clocks, peers, templates, hash rate, rejection reasons, sync and bootstrap mining mode. Confirm recovery by progress on both nodes.
- [ ] **Q04 · Core/Network** Identity mismatch or persistent divergence. Pause onboarding and affected mining, retain data and logs, locate the common checkpoint and explain divergence before resuming.
- [ ] **Q05 · Artem** Index lag or wrong balance. Withdraw affected service readiness, compare identity, cursor and acceptance with node. Recover to separate storage and verify before restoring traffic.
- [ ] **Q06 · Integration** Unknown transfer outcome. Preserve the original operation, verify status on the intended network and resume only the same bytes. Never create a second payment.
- [ ] **Q07 · Core/Network** Archive failure or disk pressure. Protect the surviving copy, reduce load and arrange operator intervention or recover separately. Reconfirm two complete copies before returning to normal.
- [ ] **Q08 · Owner** Failed upgrade. Use the tested compatible binary and configuration rollback. On incompatibility stop and restore a verified copy separately. Reset requires a separate decision, announcement and preservation of old data.
