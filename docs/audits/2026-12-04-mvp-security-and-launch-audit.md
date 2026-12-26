# Qaspa MVP: technical audit and launch plan (2026-12-04)

> **Historical audit — reconciled 9 December 2026.** This records the 4–5 December baseline, not the current launch status or a completed security review. Master has since integrated Sync #29, Core #33, Mining #34, Services #35 and Wallet #37. Current product status and accepted Stage B scope are in [STATUS](../product/STATUS.md), [MVP](../product/QASPA_MVP.md), and [remaining acceptance ledger](../product/REMAINING_WORK_LEDGER.md). Old branch code and test claims are not current-head qualification. This integration retains only source-reviewed compatible fixes; the remainder of the original paused implementation is tracked separately. The original source remains pinned at `9d8c141f53bb12b5a1e49841254f737c6f66386c`.

> Document status: a working source audit, not a security certification and not a statement of mainnet readiness.
> Initial audit base: `master` / `e671e73775ea1a82fd066b29a162589edf77770a` (before the services were restored). Latest re-check: `master` / `d32b0316c63b20b87f9bd3341f498c777317cc72` and the service workflow runs `47381314529`, `47381314582`, `47381314658`, `47381314879` (2026-12-04). Changes/new checks of PR #20 are marked separately and do not count as passed until CI finishes.
> Goal: a minimal independent PoW mainnet with mandatory post-quantum protection of all spendable funds, a CLI wallet, no premine and no public testnet lasting many months. Checks of the critical money path must not be cut.

## 1. Executive summary

**Recommendation: do not launch mainnet on the current HEAD.** The base is substantial and needs no rewrite from scratch, but the repository is currently an advanced Kaspa fork with PQ/stealth experiments and devnet tooling, not a verified independent mainnet.

Assessment at the time of the audit:
- Rust/Kaspa architecture base: strong; reuse it.
- PQ primitive: the right modern standardised class is chosen (ML-DSA / FIPS 204), but its integration into the coinbase + the whole wallet + the consensus money path is not proven.
- Privacy: stealth primitives and wallet integration exist, but a stealth spend uses secp256k1/Schnorr. So privacy and PQ spending do not currently form one PQ-safe scheme.
- Mining: the Stratum Bridge and a test miner agent are present; compatibility of real Kaspa ASICs with a Qaspa mainnet is not confirmed yet.
- Explorer: the initial check found only a specification; after the services were restored, `master` has a React Router frontend, a Qaspa API client, a Docker build and a separate frontend CI. This is a development snapshot, not a confirmed deployment or an end-to-end chain explorer; the current limits are listed in Section 23.
- Testnet: there is a Docker Compose stand and E2E drafts. However, one script, `tests/network_e2e.sh`, states directly that ML-DSA transaction testing is not implemented, and in fact checks RPC/processes, not mining and a transfer.
- Public release: the Releases API returned an empty list. This is not a problem in itself, but there is no published reproducible mainnet release.

**MVP principle:** one reliable way to receive, store and spend coins with ML-DSA; one verified network; one supported way of mining; a minimal explorer; a fair launch. Postpone stealth/privacy, delegations, master-account governance UI, Flutter, pool payout accounting, rich analytics and the rest until they are needed for a basic safe launch.

## 2. Repository discovery: wallet, explorer, miner, pool

### 2.1 Main repository

- [777genius/qaspa](https://github.com/777genius/qaspa)
- Default branch: `master`
- HEAD: `e671e73775ea1a82fd066b29a162589edf77770a`
- Fork parent: `kaspanet/rusty-kaspa`
- Repo metadata: updated/pushed 2026-04-10; size 67,983 KB.
- Branches include historical Claude branch, merge branch and Kaspa upstream sync branches through 2026-02-14. No protected default branch at audit time.
- No GitHub Releases were found.

### 2.2 CLI wallet exists — use it, do not build a UI

The tree includes `wallet/native`, `wallet/core`, `wallet/keys`, `wallet/wasm`, and `wallet/flutter`. `wallet/README.md` documents a native interactive shell via `cd wallet/native && cargo run`, with mnemonic-based local wallet creation. That is a usable starting interface, but its own README still describes basic operations as development instructions and the documented flow is Kaspa-style BIP32. Presence of `mldsa_master.rs` and `stealth.rs` account variants does not prove that the default CLI can receive a mining reward and spend it with ML-DSA. MVP should expose a deliberately small set of CLI commands and default to PQ-safe addresses; no Flutter work.

### 2.3 Explorer: initial audit baseline (superseded by Section 23)

The repo contains `docs/explorer/00_scope_and_nongoals.md` through `10_security_privacy.md`. They describe an intended stack:
- frontend fork: `lAmeR1/kaspa-explorer-ng`
- indexer: `lAmeR1/kaspa-db-filler`
- realtime: `lAmeR1/kaspa-socket-server`
- new Go REST API: `qaspa-rest-api`

The documents explicitly describe setup commands as steps to create/clone those repositories, and the checklist is unchecked. The GitHub repository search did not find a public `777genius/qaspa-explorer-ng`, `qaspa-rest-api`, `qaspa-db-filler`, or `qaspa-socket-server`. `repos/` is absent from the GitHub tree (likely intended as local/ignored workspace). The upstream repositories are:
- [lAmeR1/kaspa-explorer-ng](https://github.com/lAmeR1/kaspa-explorer-ng)
- [lAmeR1/kaspa-db-filler](https://github.com/lAmeR1/kaspa-db-filler) — GPL-3.0, review license obligations before copying/forking.
- [lAmeR1/kaspa-socket-server](https://github.com/lAmeR1/kaspa-socket-server) — MIT.

Important: do not claim the Qaspa explorer is implemented. For MVP start with a minimal read-only explorer that queries a Qaspa node/RPC and indexes only what is necessary. Do not implement stealth recipient tracing. Re-evaluate the proposed DB/indexer only after license and data-model review. A simple public block/transaction view is sufficient initially; address history can follow if it requires complex indexing.

### 2.4 Mining software / pool: initial audit baseline (superseded by Section 23)

Found:
- `bridge/` — Kaspa Stratum Bridge source and docs. Docs state support for IceRiver, Bitmain/Antminer/GodMiner, BzMiner and Goldshell protocol variants. This is the most promising route to reuse Kaspa-compatible Stratum clients.
- `testnet/miner_agent/` — Rust devnet miner agent with solo gRPC mining and Stratum modes; this is test tooling, not evidence of a production pool.
- `testnet/controller/` — local Docker orchestration/monitoring.
- `testnet/compose/docker-compose.devnet.yml` — seed + two peers, optional tx generator/controller/miner profiles, plus unused-looking pool DB volumes. No complete production pool service/payout accounting was established by this audit.
- No public `qaspa-pool` repository found.

**Distinguish three things:** (1) ASIC/desktop miner speaks Stratum to a bridge, (2) bridge forwards valid work/block to Qaspa node, (3) a pool accounts shares and pays many miners. The repository has evidence for bridge code and a dev miner; it does not prove a live pool with reliable multi-user payout accounting. A solo Stratum bridge can support first launch but does not give pooled miners proportional payouts.

### 2.5 Critical E2E false confidence in the legacy `tests/network_e2e.sh` harness

`tests/network_e2e.sh` header says it tests ML-DSA transactions, but the body says:
- Phase 3 only tests RPC calls;
- it explicitly says actual ML-DSA wallet integration is still required;
- mining/block propagation sections are TODO/commentary;
- final PASS checks node process alive and zero log lines matching error/panic/fatal, not successful block propagation or a payment.
This is a **smoke test**, not transaction E2E. Do not cite its PASS as proof of functioning payment flow.

`docs/NETWORK_TESTING.md` describes richer scenarios, but documentation and sample output are not proof those scenarios pass on current HEAD. The separate ignored Rust E2E test needs direct execution and review; its RPC helpers should assert semantic results, not merely HTTP success.

The last retrieved ML-DSA workflow run on 2026-06-10 had unit/integration/Docker jobs successful, but the wallet core fuzz job failed in `wallet_mldsa_master_state`; summary job failed. Logs endpoint returned 410, so exact crash cause remains unknown. This must be rerun on current dependency/toolchain before launch. Historical success is not current release qualification.



### 2.6 Important: test miner Stratum client is not production-ready

A closer read of `testnet/miner_agent/src/stratum.rs` shows that its Stratum client is explicitly test-oriented:
- `difficulty_to_target` uses `Uint256::MAX / difficulty` and comments that production should use the standard target formula.
- It submits shares to a Stratum endpoint; this does not prove the bridge/pool validates shares and creates accepted Qaspa blocks correctly.
- The mining loop searches sequentially and does not actually use the configured `THREADS` value in this Stratum path.
- The client has only a simple line-oriented JSON-RPC exchange and needs protocol compatibility tests for job changes, extranonce handling, reconnects, rejected shares and stale work.

Therefore `testnet/miner_agent` is a useful dev/test harness, **not a production Kaspa ASIC miner or pool implementation**. The production candidate remains the upstream-derived Stratum Bridge; qualify that separately with real hardware and Qaspa payout scripts. Do not point external miners at the test miner-agent endpoint or market it as the production miner.

## 3. Cryptography and quantum resistance

### 3.1 ML-DSA is a good primitive choice, not a complete security guarantee

The code uses ML-DSA, NIST FIPS 204 standardized, and the test documentation refers to Level 2 / ML-DSA-44. This is a defensible performance-oriented choice. It is not an invented or obsolete quantum algorithm.

Raw sizes (RFC 9881 / FIPS 204):
| Parameter set | NIST category | Public key | Signature |
|---|---:|---:|---:|
| ML-DSA-44 | 2 | 1,312 B | 2,420 B |
| ML-DSA-65 | 3 | 1,952 B | 3,309 B |
| ML-DSA-87 | 5 | 2,592 B | 4,627 B |

ML-DSA-65 signatures are ~37% larger than ML-DSA-44; public keys ~49% larger. ETSI 2026 guidance describes ML-DSA-65 as generally appropriate for most applications and ML-DSA-44 where smaller keys/signatures are needed. Decision should be explicit:
- ML-DSA-44: reasonable lean MVP if measured block mass/throughput remains acceptable and category-2 risk profile is accepted.
- ML-DSA-65: stronger conservative default for a high-value public money system, at extra bandwidth/storage/mass.
Do not market either as “unbreakable”; state FIPS 204 algorithm, parameter set, security category, implementation version and audit status.

### 3.2 Mandatory PQ coverage must be end-to-end

A PQ wallet alone does not make a coin quantum-resistant. Verify every way to control or spend funds:
- coinbase/mining reward output script;
- ordinary receive addresses and all address versions;
- transaction signature validation in consensus and script engine;
- change outputs and multi-input transaction construction;
- wallet restore/import, watch-only and hardware/offline signing if supported;
- delegation/rotation/recovery paths;
- stealth outputs and stealth spend path;
- any legacy Schnorr/ECDSA fallback or mixed-signature path.

At current HEAD the stealth crate explicitly documents secp256k1 ECDH, and the stealth signer imports secp256k1 `calc_schnorr_signature_hash` and signs with Schnorr. The crate README's claim that hiding a public key until spend provides quantum security is not sufficient for spend security: once a stealth UTXO is spent, the Schnorr public key is revealed and the spend remains quantum-vulnerable. Thus **stealth payments are not PQ-safe today**. For the MVP either disable stealth outputs/spending completely or implement and independently review a PQ-safe stealth construction; disabling is the smaller and safer scope.

The repo's prior plan mentions compact commitment / anchor concepts for avoiding huge direct ML-DSA keys in output scripts. This is promising but must be proven in consensus. Do not accept a master-anchor or delegation indirection unless consensus validation can bind the exact spend authority, reject revoked/rotated masters correctly, and remain deterministic across all nodes.

### 3.3 ML-DSA-44 vs 65 recommendation

**Current cross-document proposal (not owner-approved): ML-DSA-44 for Genesis v1.** This supersedes the earlier preliminary lean in this audit toward evaluating ML-DSA-65 as default. The current consensus opcode verifies only ML-DSA-44 and the compact invoice design uses its 1,312-byte public key / 2,420-byte signature sizes. ML-DSA-65 remains a valid alternative with a higher NIST security category, but it requires a coordinated consensus verifier, script-element/signature-script limits, address/hash commitment analysis, wallet signer, fee/mass accounting, benchmarks and vectors before Genesis. Do not silently mix parameter sets or treat the current wrapper's library-level Level3 support as consensus support. Final selection remains an owner decision; see [Genesis v1 PQ invoice proposal (PR #19)](https://github.com/qaspa-org/qaspa/pull/19).

### 3.4 Performance and transaction size

Transactions will not be as small as Kaspa Schnorr transactions. A 2,420-byte signature alone is ~38x a 64-byte Schnorr signature, before public-key/script and transaction overhead. This does **not** mean confirmation is 38x slower: BlockDAG ordering/propagation and signature verification throughput are separate. But larger transactions increase bandwidth, storage, mempool/block mass, fee and validation CPU. Need benchmark:
- 1/10/100/1000 PQ transactions per block;
- 1, 2, 10 input transactions;
- block propagation p50/p95 across 5 nodes;
- signature verify throughput and CPU saturation;
- mempool memory and reorg/parallel validation;
- fee/mass correctness and DoS bounds.
Do not claim “fast and lightweight” without these measurements. The chain may still confirm quickly, but each transaction is heavier than native Kaspa Schnorr.

### 3.5 Algorithm review / implementation assurance

The primitive choice is good; the project-specific integration is the critical risk. Require:
- upstream, version-pinned and audited ML-DSA implementation (no homegrown arithmetic);
- known-answer tests from FIPS 204 vectors;
- deterministic serialization/domain separation;
- malformed key/signature fuzzing and boundary tests;
- constant-time / side-channel review for signing implementation;
- hedged ML-DSA transaction signing with fresh randomness by default; the current `kaspa_mldsa::try_sign` uses the deterministic `signature::Signer` path and empty FIPS 204 context, so it is not the proposed Genesis signing contract;
- a fixed ML-DSA application context and a Qaspa chain-bound transaction-signing preimage, verified identically by wallet, consensus and offline signing;
- zeroizing guards for RNG error paths and minimal cloning/serialization of `MasterSeed` and invoice private keys;
- seed backup/restore and zeroization review;
- consensus cross-implementation vectors;
- no fallback to Schnorr for funds advertised as PQ protected.
No formal third-party cryptographic audit was located. AI review is useful but does not replace independent cryptographic review.

## 4. Privacy: what is implemented vs what is promised

The stealth design is a recognizable one-time-address pattern:
- sender creates ephemeral secp256k1 key;
- ECDH with recipient scan key;
- derives view tag and blinding factor;
- creates one-time destination;
- recipient scans outputs and derives spending key.

This gives **recipient unlinkability at the address/output layer** when implemented correctly, but is not full transaction privacy. Public observers can still see transaction graph, amounts, timing, inputs, change patterns, network metadata and potentially link activity heuristically. View tags are a scan optimization, not a privacy guarantee by themselves.

Known issues/limitations:
- secp256k1 ECDH is quantum-vulnerable; future quantum adversary can retrospectively correlate scan-key-based announcements if the relevant public material is exposed.
- stealth spend signer is Schnorr; spend is not PQ-safe.
- public explorer docs correctly say stealth address balance/history should not be exposed without scan key. Keep that rule.
- view tag filter can reduce scanning work, but collisions and full ownership verification must be handled correctly.
- metadata/amount privacy is not provided by one-time outputs.

**Current separate proposal:** [PR #19](https://github.com/qaspa-org/qaspa/pull/19) specifies interactive one-time ML-DSA key-hash invoices with transparent amounts. This is not a reusable static stealth address and does not make the existing secp256k1 ECDH/Schnorr stealth path PQ-safe. If the owner selects this proposal, it can provide receiver unlinkability for privately delivered one-time invoices; it remains unimplemented, unaudited and subject to the unresolved Genesis choices in that PR.

**MVP recommendation:** keep the existing legacy stealth outputs/spending disabled for PQ mainnet claims. Prioritize the separately specified one-time PQ invoice path only after its context-bound signing domain, chain identity, wallet recovery, mempool and multi-node E2E are qualified. Do not describe legacy stealth as quantum-resistant or let it bypass a Strict PQ-only policy. A future reusable non-interactive payment code could use a PQ KEM such as ML-KEM for recipient discovery plus ML-DSA for spending, but that is a separate protocol requiring payload-size and scanning-performance review.

Privacy quality rating for the current overall project: **4/10 as a production privacy system** (not a judgment that the primitive is useless). It has meaningful building blocks and a reasonable one-time-address concept, but lacks full confidentiality, PQ-safe spend, published threat model and independent audit. For the narrow “unlinkable receiver address” goal, the concept is stronger than the overall privacy claim.

## 5. PoW, Kaspa miner compatibility and concentration

### 5.1 Compatibility trade-off

Current PoW is inherited kHeavyHash. Retaining it is the only straightforward way to reuse existing Kaspa ASICs/Stratum clients. The bridge docs list common ASIC protocol variants and CPU/GPU miner clients. However:
- ASIC compatibility requires Qaspa node's job/template/hash validation and address payout handling to work with the bridge;
- the bridge's current examples use Kaspa address prefixes; Qaspa prefix/validation must be tested;
- verify ASICs submit valid Qaspa blocks on a private network using the exact released binaries;
- bridge is beta software and should be pinned/forked/qualified, not assumed production-safe.

### 5.2 Major unresolved security trade-off

A new low-hashrate chain using the same kHeavyHash algorithm is exposed to rented/redirected external hashpower and majority-hash attacks. ASIC compatibility and ASIC resistance are contradictory goals:
- change PoW to a unique algorithm → existing Kaspa ASICs no longer mine Qaspa;
- keep kHeavyHash → existing Kaspa ASICs can mine Qaspa, but the network may be economically cheap to overwhelm.

Fair launch and smooth emission do **not** solve a 51% attack. Per-wallet/IP caps are sybilable and should not be protocol rules. A reward ramp only affects early distribution; it cannot cap hashpower or guarantee equal ownership.

Merge-mining could potentially reuse external hashpower without forcing miners to choose one chain, but requires actual parent-chain/pool adoption and correct AuxPoW validation. Do not count it as delivered or assume it protects Qaspa until the protocol and at least one independent pool integration are proven.

**Recommendation:** keep kHeavyHash for MVP only if the project accepts and publicly discloses the initial low-security window, avoids high-value exchange deposits until sufficient independent hashpower, and has an explicit attack/confirmation policy. Do not promise 51% resistance. Before mainnet, quantify attacker cost and expected honest hashrate; if unacceptable, delay mainnet or secure committed merge-mining support. No amount of VPS hardening substitutes for hashpower.

### 5.3 Fair launch

Recommended transparent rules:
- no premine, founder allocation, private sale or hidden developer fee;
- public genesis hash and reproducible binaries published before launch;
- exact emission/initial difficulty/reward schedule committed before start;
- founders mine under the same consensus rules and disclose any founder-operated infrastructure;
- no hidden allocation through early private mining or secret launch;
- avoid arbitrary address/IP caps;
- initial reward ramp may reduce extreme first-minute advantage, but is not a sybil-resistant fairness mechanism.
A fair launch does not itself guarantee equal distribution.

## 6. Critical findings / launch blockers

| Priority | Finding | Evidence / impact | Required action |
|---|---|---|---|
| P0 | Mainnet genesis/network identity still inherited from Kaspa | `consensus/core/src/config/params.rs` mainnet params | New genesis, network magic/id, address prefix, ports, seeds, DNS, checkpoints, replay separation; verify clean sync |
| P0 | PQ coinbase-to-spend path unproven | ML-DSA account exists; test guide examples do not prove mainnet payout | Mine reward to PQ address, maturity, spend, receive, spend again on independent nodes |
| P0 | Independent cryptographic/protocol review not completed | AI review and internal E2E do not establish cryptographic assurance | Obtain independent review of the exact Genesis protocol, ML-DSA implementation, sighash/domain, key lifecycle and consensus rules; resolve all critical/high findings before launch |
| P0 | Stealth spends are Schnorr | `crypto/stealth` documents secp256k1 ECDH; `stealth_signer.rs` uses Schnorr | Disable stealth for MVP or design/review PQ-safe spend |
| P0 | Existing network E2E can false-pass | `tests/network_e2e.sh` does not mine/transfer; final PASS checks node liveness/log grep | Replace with assertions on RPC semantic results, block hashes, txids, UTXOs and balances |
| P0 | ML-DSA wallet fuzz failure unresolved | 2026-06-10 workflow failed in `wallet_mldsa_master_state`; logs now 410 | Re-run current fuzz target, reproduce/fix or explain minimized failure, add regression |
| P0 | PoW attack economics unresolved | kHeavyHash reused; new chain initially tiny hashrate | Explicit risk decision; hashrate/attack-cost model; no exchange deposits until adequate security |
| P1 | Real ASIC compatibility not demonstrated | Bridge docs support Kaspa ASIC variants, but no Qaspa hardware E2E evidence | Test at least one ASIC/real miner software against Qaspa node and PQ payout |
| P1 | Explorer is a spec, not a verified deployed app | docs/explorer files exist; repos/ absent from public tree | Start minimal read-only explorer; verify upstream license; do not port entire analytics stack |
| P1 | Testnet txgen contains a hard-coded private key | `testnet/compose/docker-compose.devnet.yml` rothschild service passes `--private-key=...` | Remove committed key; generate ephemeral test key per run; never reuse it outside disposable devnet |
| P1 | Testnet controller mounts Docker socket | Compose gives controller Docker socket access and root user | Do not expose controller in public production; local-only; remove from mainnet deployment |
| P1 | Devnet defaults/flags can mask mainnet assumptions | `--devnet`, `--enable-unsynced-mining`, `--nodnsseed` | Explicitly test mainnet config and clean bootstrap, not just devnet |
| P1 | No release artifacts found | GitHub Releases list empty | Reproducible release build and checksums; pin dependencies/commit |
| P2 | Explorer data model includes privacy-sensitive fields | spec includes view_tag/ephemeral/destination pubkey and scan endpoint | Threat-model what is public; never expose scan keys or stealth history |
| P2 | Repo branch protection absent | master reported unprotected | Protect main/master, require CI and review before public launch |

## 7. Minimal MVP architecture

### Required at genesis
1. Qaspa full node with unique genesis/network identity and deterministic consensus parameters.
2. One mandatory PQ spend path (ML-DSA-44 or 65 chosen before genesis).
3. Coinbase reward outputs spendable only through that PQ path.
4. CLI wallet only: create/restore, show address, receive, balance, send, fee estimate, backup/export.
5. kHeavyHash + qualified Stratum Bridge for solo mining; verify actual Kaspa-compatible ASIC/software.
6. Seed nodes in separate regions, RPC not publicly writable, P2P ports, DNS seeds, basic monitoring.
7. Minimal read-only explorer (blocks + transactions + network status; address balance/history only if privacy-safe).
8. Fair launch manifest, reproducible binaries, checksums, source tag, genesis hash and exact launch time.
9. A private local multi-node E2E that mines and spends real PQ funds.

### Explicitly defer
- Flutter wallet / mobile app.
- Full mining pool and payout accounting unless an existing pool operator commits.
- Stealth/private transactions until PQ-safe design and audit.
- ML-DSA master delegation/rotation if not required for the basic spend path.
- Token/NFT, rich analytics, charts, websocket extras, admin dashboards.
- New PoW/ASIC-resistant algorithm, unless the security decision rejects inherited kHeavyHash.
- Multi-month public testnet. But do not replace validation with a single smoke test.

## 8. Revised LOC estimate (CLI-only)

These are incremental changed hand-written LOC, including tests/config/docs; excludes the inherited Rusty Kaspa codebase, generated code, lockfile churn and third-party dependencies. Explorer is separated because no Qaspa implementation was found.

| Workstream | Estimated LOC |
|---|---:|
| Unique genesis/network identity, seeds, ports, address prefix, mainnet isolation | 350–800 |
| End-to-end PQ coinbase/reward + transaction script/consensus integration | 700–1,600 |
| CLI wallet PQ default path, UTXO selection, fees, change, send/receive, backup/restore | 900–1,800 |
| Fuzz/regression/consensus vectors + real multi-node monetary E2E | 500–1,200 |
| Bridge/Qaspa integration, config, miner compatibility fixes | 250–700 |
| Emission/difficulty genesis parameters and deterministic tests | 200–500 |
| Release/deployment/monitoring/minimal docs | 250–500 |
| **Core CLI mainnet subtotal** | **3,150–7,100** |
| Minimal explorer if none of prior work is recoverable | +900–2,200 |
| **CLI + minimal explorer total** | **4,050–9,300** |

Working estimate: **5–10k LOC, confidence 5/10** until the exact PQ coinbase/output design and local explorer/pool workdirs are recovered. The range is not a commitment or a line-count target. Existing code could reduce it; a change in transaction script/coinbase design, incompatible bridge or missing explorer code could increase it substantially. Avoid implementing to hit an LOC quota.

## 9. Test plan: private validation without months of public testnet

Do not call a test “E2E pass” unless it checks the final state. Minimum launch qualification:
1. Build current HEAD from clean checkout with locked dependencies.
2. Start 3–5 independent nodes with Qaspa mainnet-like parameters, no Kaspa DNS/genesis fallback.
3. Confirm each node reports same network ID/genesis and reaches same DAG state from fresh data dirs.
4. Mine real blocks to an ML-DSA-44/65 address through the same miner/bridge binaries intended for release.
5. Wait coinbase maturity; query UTXOs on another node.
6. Create PQ-signed transaction using CLI wallet; submit to node A; assert transaction appears in mempool/accepted state on B/C.
7. Mine/accept the transaction; assert block contains txid and recipient balance/UTXO updates on all nodes.
8. Restart a node from persisted data and verify state.
9. Restore wallet from backup on a clean machine/profile and repeat a spend.
10. Test malformed/forged signatures, wrong network, old Schnorr spend attempt, invalid script version, oversized sig/key, double spend, replay and fee/mass boundary.
11. Run ML-DSA KAT, unit/integration tests, fuzz targets and sanitizers where available.
12. Benchmark transaction size, validation CPU, block propagation and mempool limits.
13. Test real ASIC/miner protocol and payout address, not only the internal CPU miner.
14. Verify no test key, private key, mnemonic, controller socket or admin RPC is exposed in release config.

This is a compact closed qualification loop, not a months-long public testnet. A short public observation period and external review are still prudent for a public money network; if skipped, that is an explicit risk acceptance, not equivalent assurance.

## 10. Launch infrastructure

Budget VPS plan (illustrative, not a live quote):
- 2–3 seed/full nodes in separate regions/providers, 2–4 vCPU and 4–8 GB RAM to start; adjust after benchmark.
- one monitoring/explorer host or shared small instance initially;
- RPC bound to localhost/private network or authenticated reverse proxy; never expose unrestricted mining/admin RPC;
- firewall: P2P public, Stratum only if operating bridge, RPC private; SSH restricted;
- systemd/Docker restart, disk/DB monitoring, backup of configs and indexer only (not plaintext wallet secrets);
- public node list and DNS seeds with independent operators.
Do not select a provider or claim “anonymous hosting” as a security control. Hosting identity/privacy is separate from network security, legal obligations, and operational resilience. Never use false identities or stolen payment instruments. Avoid relying on a single host/provider.

## 11. External standards/references

- NIST FIPS 204: ML-DSA standard.
- RFC 9881: ML-DSA key/signature sizes and parameter sets.
- ETSI TR 104 239-3 V1.1.1 (2026-09): ML-DSA implementation guidance; ML-DSA-65 generally appropriate for most applications, ML-DSA-44 for smaller key/signature needs.
- Kaspa Stratum Bridge documentation in this repository; bridge is explicitly marked beta.
- Kaspa mining wiki: ASICs dominate current Kaspa mining; Stratum adapter bridges node-native work to ASIC/software miners.

## 12. Open questions to resolve from local workspaces / team

- Where is the historical local `repos/` directory? GitHub public tree excludes it; likely ignored/untracked. Recover before recreating explorer/pool.
- Was a Qaspa fork of `kaspa-explorer-ng` ever pushed under another owner/name?
- Does a local pool implementation exist, or were only pool DB volumes and a miner agent scaffolded?
- Which exact ML-DSA parameter set and address/output design was intended to ship?
- Did the last successful local `make testnet` exercise real PQ sends, or only node/Stratum mining?
- Which miner(s)/ASIC(s) were physically tested and against which commit?
- Is the chosen initial difficulty and emission schedule specified elsewhere, and is it reproducible from genesis?

## 13. Decision log / current recommendation

| Decision | Current recommendation | Status |
|---|---|---|
| Wallet UI | CLI only | Agreed for MVP |
| PQ primitive | ML-DSA, choose 44 vs 65 before genesis | Open |
| Stealth/privacy | Disable for first mainnet unless PQ-safe spend is independently reviewed | Recommended |
| PoW | Keep kHeavyHash only if ASIC compatibility is a priority and 51% risk is accepted/mitigated | Open P0 |
| Pool | Do not promise pooled payouts; start solo bridge unless pool code/operator verified | Open |
| Explorer | Minimal read-only explorer; verify recoverable local work first | Open |
| Public testnet | No multi-month requirement; closed private E2E is mandatory | Agreed direction |
| Fair launch | No premine/founder allocation/hidden fees; publish genesis and schedule | Agreed direction |
| Mainnet go/no-go | Only after all P0 checks above pass | Not ready |

**Bottom line:** Qaspa has a substantial reusable codebase and good direction for a PQ BlockDAG, but it is not yet a complete, production-qualified quantum-resistant coin. The best path is to narrow scope sharply, settle the owner decision between Strict PQ-only and Mixed mainnet policy, implement the corresponding consensus rules without ambiguity, disable the current Schnorr-based stealth path for PQ claims, verify the mainnet identity and actual Kaspa ASIC flow, and replace smoke-test PASS with a true multi-node coinbase-to-wallet-to-wallet E2E.


## 14. CLI wallet: precise readiness assessment

### What is actually present

The native executable `wallet/native/src/main.rs` is a thin entry point that calls the shared `kaspa_cli` runtime. The CLI is not a bespoke Qaspa wallet implementation; it inherits a mature Kaspa command shell and a large amount of wallet-core infrastructure.

The command tree includes wallet create/import/open/close/list, account create/select, address display/new, send, estimate, history, export/import, connect/disconnect, network/server selection, miner start/stop and monitoring. This is a meaningful starting point; do not rewrite a CLI from scratch.

### What is not yet ready for the Qaspa PQ MVP

The standard wallet creation wizard creates a BIP32 mnemonic and then calls `create_account_bip32`. `wallet import` help explicitly says mnemonic import is BIP32 only. `account create` defaults to BIP32. The account command has explicit branches for stealth and MLDSA master account creation, but the MLDSA master is a root/anchor account used to sign delegation records; it is not automatically a spendable ML-DSA payment account.

The generic `send` command obtains the selected account and calls `account.send`. The generic `Signer` derives private keys from addresses and invokes `sign_with_multiple_v2` using 32-byte secp256k1 private keys. The stealth signer separately signs with Schnorr. Therefore the mere existence of an MLDSA master account, MLDSA keypair library, address/script support or CLI command does not prove that `send` spends PQ outputs.

The `address` command calls the selected account's `receive_address()`; `address new` requires a derivation-capable account. A new PQ address type must be integrated into this UX and validated on the Qaspa network prefix. The CLI `miner` command starts the inherited CPU miner using the selected account receive address; it is not the Stratum ASIC bridge.

### Readiness rating

- Underlying native CLI shell and wallet lifecycle (BIP32): **7/10** as an inherited Kaspa starting point.
- Qaspa-specific ML-DSA wallet creation / receive / spend / recovery: **3/10** based on source inspection; full spend path not proven.
- Overall CLI wallet readiness for the stated Qaspa MVP: **3/10** (revised after confirming the Schnorr-sized 66-byte mass estimator and P2PK dust assumptions).

This is a source-based estimate, not an executed wallet test. Before raising it, implement and test:
1. A deliberate PQ wallet/account creation path and documented ML-DSA level.
2. PQ receive address generation with the new Qaspa prefix and network binding.
3. PQ UTXO discovery, balance and history.
4. PQ transaction construction, fee/mass estimation, change selection and ML-DSA signing for one or more inputs.
5. A hard rejection of legacy Schnorr/ECDSA spends for outputs advertised as PQ-protected.
6. Mnemonic/seed backup and clean restore of the PQ key material; verify restored wallet derives the same address and can spend.
7. Clear CLI commands/help and explicit warnings before sending; avoid ambiguous default BIP32 account creation.
8. E2E from coinbase maturity through two successive PQ spends across independent nodes.

**MVP approach:** reuse `kaspa_cli` and wallet-core; add a small Qaspa-specific PQ account flow and make PQ the explicit/default account for the new network. Do not build a new terminal UI or include Flutter. Disable stealth for first mainnet unless its spend path is replaced with PQ-safe signing.

## 15. Stratum Bridge: role, value and integration decision

### What it does

The Stratum Bridge is an adapter between two different interfaces:
- Qaspa full node: produces block templates / mining jobs and accepts a valid solved block through its node RPC.
- Existing mining hardware/software: expects the Stratum JSON-RPC protocol (subscribe, authorize, set difficulty, notify jobs, submit shares).

The bridge obtains work from the node, translates it into Stratum jobs, sends jobs to connected ASIC/GPU miners, validates/forwards submitted work as appropriate, and submits a valid network solution to the node. The bridge is not the consensus engine, not a wallet, and not itself a complete public mining pool.

Why it matters: it can save us from writing and maintaining ASIC protocol handling and makes it possible to target existing Kaspa-compatible miners if Qaspa retains the compatible kHeavyHash work format and the bridge is correctly adapted. **Keep and evaluate this as the preferred MVP mining integration. Do not forget or replace it with a custom miner without evidence that the bridge cannot support Qaspa.**

### Important boundaries

1. **Bridge != pool.** A bridge connected to one node can expose Stratum work to miners, but a public pooled-mining service also needs share accounting, worker identities, vardiff, stale/duplicate share handling, payout thresholds, durable accounting, anti-abuse controls and payment reconciliation. No production Qaspa pool with these functions was verified.
2. **Bridge != ASIC compatibility guarantee.** The docs list IceRiver, Bitmain/Antminer/GodMiner, BzMiner and Goldshell protocol variants, but those are upstream bridge capabilities. Test the exact bridge build against a real ASIC and Qaspa node; verify accepted blocks and correct Qaspa PQ payout.
3. **Bridge is documented as beta.** Pin an exact commit and qualify/fork it; don't blindly track upstream latest.
4. **Qaspa address support is a gate.** Bridge docs examples use `kaspa:` payout strings. Confirm the bridge forwards Qaspa network ID/prefix and coinbase script correctly; do not assume a Kaspa address will work on Qaspa.
5. **Share difficulty is not network consensus difficulty.** A Stratum share can be below the network target and only count for pool accounting; only a network-valid block advances Qaspa.
6. **Solo vs pooled mining.** For an initial solo bridge, a miner receives the block reward directly if it finds a network-valid block. This is not proportional pooled payout and has high variance. A real pool is a separate service and a separate launch requirement if we promise pool mining.

### Recommended decision

- Retain kHeavyHash initially if Kaspa ASIC compatibility is a hard product requirement.
- Build/test the existing Stratum Bridge against Qaspa's own node and PQ payout scripts.
- First MVP may expose a documented **solo Stratum endpoint** (one payout address per miner/operator) if the bridge path passes qualification.
- Do not claim “Kaspa miners can mine Qaspa” until at least one real ASIC/software miner has submitted a valid Qaspa block on an isolated Qaspa network.
- Do not claim pooled mining until share accounting and payouts have been separately implemented and tested.
- **Independent cryptographic/protocol review is a P0 launch gate:** obtain review by a qualified reviewer independent of the implementation team, publish the reviewed scope and disposition, and resolve or explicitly reject every critical/high finding before Genesis/mainnet launch. AI review and internal E2E do not satisfy this gate.
- Record the 51%/hashrate concentration risk as an explicit mainnet go/no-go decision; ASIC compatibility means the same external hash market can potentially attack a small Qaspa network.

### Bridge qualification test

1. Start a clean Qaspa node with final network ID, genesis, address prefix and RPC settings.
2. Start a pinned Stratum Bridge configured to that node.
3. Connect a real Kaspa-compatible ASIC/miner using the documented Stratum host/port and a Qaspa PQ payout address.
4. Confirm subscription/authorization and repeated job notifications.
5. Confirm share submission response semantics, including low-difficulty shares vs network-valid block solutions.
6. Mine at least one actual network-valid block; verify node accepts it and the coinbase output belongs to the intended PQ address.
7. Wait for maturity and spend the reward with the CLI PQ wallet.
8. Restart bridge and node; verify reconnection and no stale-job or payout corruption.
9. Record miner model/firmware, bridge commit, node commit, config, logs and accepted block hash.

## 16. Whole-system consistency checks still required

The following are easy to miss when reviewing modules independently. They must agree before genesis is frozen:

- **One source of truth for network identity:** genesis hash, network ID/magic, address prefix, P2P/RPC/Stratum ports, DNS seeds, data directory, wallet network selection, explorer config, mining bridge config and release metadata must all identify the same Qaspa network.
- **No accidental Kaspa mainnet fallback:** default CLI server, RPC resolver, node seeds and bridge defaults must not silently connect to Kaspa mainnet or accept Kaspa addresses.
- **Consensus activation schedule:** every ML-DSA opcode/script version, master/delegation rule and stealth feature must have identical activation parameters on every node. Prefer PQ rules active from genesis; avoid a late activation that creates legacy spendable funds.
- **No mixed protection loophole (policy choice must be explicit):** Under **Strict PQ-only**, consensus must reject every non-PQ spendable output at creation (including coinbase/miner outputs) and reject every legacy/non-PQ spend path; mempool policy alone is insufficient. Non-spendable data outputs may be allowed only if they cannot carry spendable value or bypass validation. Under **Mixed**, classical outputs may exist, but the wallet/Explorer must label them as not PQ-protected and product claims must not say every spendable coin is quantum-resistant. The selected policy is an owner decision tracked in [Genesis v1 PQ invoice proposal (PR #19)](https://github.com/qaspa-org/qaspa/pull/19); do not silently assume one policy. In either mode, an output labelled PQ-protected must have no alternate Schnorr/ECDSA spend path.
- **Block/transaction limits:** max script size, max block mass, sig-op accounting, mempool limits, RPC limits, P2P message limits, relay policy and miner template selection must all accommodate PQ key/signature sizes while rejecting oversized DoS payloads.
- **Wallet key lifecycle:** creation, encryption, backup, restore, password changes, account rotation, watch-only, address reuse and accidental BIP32 account selection must be consistent with the PQ security promise.
- **Explorer privacy boundary:** public API must not reveal stealth scan keys or falsely offer stealth address history; hide/defer stealth entirely if disabled for MVP.
- **Mining reward maturity and accounting:** coinbase maturity, subsidy schedule, fee attribution, block reorg handling and pool payouts (if any) must not diverge between consensus, wallet, explorer and pool.
- **Operational security:** no hard-coded dev keys, default passwords, publicly writable RPC, Docker socket controller, exposed metrics without controls, or private wallet files on seed nodes.
- **Reproducible build and release:** pin upstream commit, Rust toolchain, dependency lockfile, build flags and binaries; publish hashes and source tag before launch.
- **Upgrade and incident plan:** node upgrade compatibility, emergency stop/communication plan, checkpoint/recovery policy, seed rotation, wallet warning and exploit disclosure channel.
- **Fair launch verification:** publish genesis hash, reward schedule, launch time and binary hashes in advance; founders must not have private early access or undisclosed allocations.
- **Independent assurance:** AI review and internal E2E are useful, but PQ signature/consensus changes warrant an external cryptography/protocol review. If the team chooses to skip public testnet, document the residual risk and keep initial exchange exposure low.

## 17. Updated concise status

| Component | What exists | MVP status |
|---|---|---|
| Full node / DAG / kHeavyHash | Large inherited Kaspa Rust node | Reuse; Qaspa genesis/network still required |
| ML-DSA primitives / script work | FIPS 204 library and consensus/script work | Verify full spend coverage |
| Native CLI | Inherited Kaspa CLI and wallet-core | Reuse; PQ path not integrated end-to-end |
| ML-DSA master account | Anchor/delegation management | Not a normal spend wallet |
| Stealth account | ECDH one-time outputs and scan support | Schnorr spend; defer/disable for PQ MVP |
| Stratum Bridge | Upstream-derived bridge code and ASIC protocol support | Preferred mining adapter; qualify on Qaspa |
| Test miner agent | Solo gRPC + test Stratum client | Test tooling only, not production pool/miner |
| Pool | No verified Qaspa payout service | Not in first MVP unless separately recovered |
| Explorer | React Router source snapshot, Qaspa API client, tests and service CI now exist; current CI builds/tests the frontend | Development snapshot only; no verified deployed endpoint, Qaspa chain identity or full-stack E2E in CI |
| Go REST API | Tracked Go service, PostgreSQL migrations, SQLC, feature handlers and Kaspad adapter; short tests/build plus four Testcontainers-backed block-handler E2E cases | Transaction/address/stealth handler E2E remains uncovered; API process/Kaspad are not started by Testcontainers tests; production chain identity/transport still required |
| Indexer / socket | Python indexer and Socket.IO source restored | Indexer parser tests pass; socket CI is syntax-only; no PQ output/reorg behavior qualification |
| Pool | TypeScript/Prisma/Stratum/share accounting/payout source and devnet E2E tests restored | Manual-only CI runs unit subset/build; E2E is not in PR CI and current stealth payout is classical, not PQ-safe |
| Faucet | Rust/Axum API, database/Redis, rate limiting and testcontainers integration tests restored | Manual-only CI runs library tests only; current signer/secondary-key placeholder does not qualify PQ payouts |
| Local devnet | Compose cluster, controller, txgen/miner profiles | Useful harness; fix test gaps/secrets before reuse |
| Release | No GitHub release artifacts found | Build/release pipeline required |




## 18. Additional critical findings from deeper whole-repo review

### 18.1 `repos/` is intentionally Git-ignored — recovery target is now known

The root `.gitignore` explicitly contains:

```gitignore
# Local forks/clones for explorer work (kept as separate git repos, not tracked here)
repos/
```

Therefore the absence of `repos/` from the GitHub tree does **not** mean those repositories were never cloned or that the work was abandoned. The repo design intentionally keeps them as separate local Git repositories.

The historical audit identifies these exact expected directories:
- `repos/qaspa-explorer-ng`
- `repos/qaspa-db-filler`
- `repos/qaspa-socket-server`
- `repos/qaspa-rest-api`
- `repos/qaspa-pool`

The strongest recovery target is the original Qaspa project directory on the development machine, specifically its ignored `repos/` subdirectory. The current connected GitHub source cannot read arbitrary ignored files on that computer. Do not recreate these repositories or overwrite the old directory until it is inspected and copied safely.

The Makefile confirms that pool functionality was planned beyond a bare volume:
- `build-pool` builds `../repos/qaspa-pool/docker/Dockerfile`;
- `pool-dev` expects `npm run dev`;
- `e2e-test`, `e2e-test-full`, and `e2e-real-test` execute npm E2E scripts from that directory;
- `up-full` starts nodes + pool + miner in pool mode;
- Compose expects `sql/init.sql`, pool app and Redis/Postgres services.

So the accurate conclusion is: **a Qaspa pool implementation was clearly planned and wired into local orchestration/E2E commands, but its source code and test results are not available in the tracked public repository.** It is an unresolved local recovery item, not proof that no pool was ever implemented.

### 18.2 Mainnet is still the Kaspa mainnet, not an independent Qaspa mainnet

Direct source inspection confirms:
- `MAINNET_PARAMS.net = NetworkId::new(NetworkType::Mainnet)`;
- `MAINNET_PARAMS.genesis = GENESIS`;
- `GENESIS` is the inherited Kaspa mainnet genesis (timestamp 1637609671037 and Kaspa checkpoint data in its coinbase payload);
- the mainnet DNS seed list contains Kaspa-operated domains such as `kaspanet.org`, `kaspad.net`, `kaspa.ws`, and `kaspacalc.net`;
- `NetworkType` currently has only Mainnet, Testnet, Devnet and Simnet;
- conversion from NetworkType to address Prefix maps Mainnet to the existing Kaspa Mainnet prefix;
- default RPC/P2P ports are the inherited Kaspa ports.

This is a stronger finding than merely saying that the genesis needs replacement. Qaspa currently has no first-class independent mainnet identity in the shared network model. A safe mainnet requires a coherent Qaspa identity design spanning consensus serialization, network handshake, NetworkId, address prefix/checksum, CLI parsing, wallet network binding, data directories, RPC defaults, P2P ports, seed discovery, explorer and bridge config. A string label or changing DNS entries alone is not enough. This is a **P0 protocol design and implementation blocker**.

### 18.3 Direct ML-DSA coinbase payout does not fit the current coinbase script limit

The standard ML-DSA pay-to-address script is 1,316 bytes (pushdata opcode + 2-byte length + 1,312-byte public key + ML-DSA check opcode). However `MAINNET_PARAMS.coinbase_payload_script_public_key_max_len` is still 150 bytes. The ML-DSA script is therefore too large for the current direct coinbase miner payout field.

This makes the earlier “mine a block directly to a PubKeyMLDSA address” plan unproven and likely invalid under current mainnet parameters. Do not simply raise the limit without assessing block/coinbase payload limits and serialization/DoS consequences.

Potential compact solution to evaluate before changing consensus:
- pay the coinbase to a short script-hash / commitment output;
- make the redeem/spend script enforce ML-DSA signature verification and bind the intended public key/commitment;
- ensure the wallet can derive, restore and spend it;
- prove all nodes validate the same script and miner template;
- benchmark script execution, mass and relay limits.

An ML-DSA master anchor may be relevant, but the existing master account is a delegation/metadata account and must not be assumed to be a compact spendable coinbase script until its actual script semantics are demonstrated. This is a hard P0 dependency between miner payout, consensus and CLI wallet.

### 18.4 Mainnet and devnet parameters differ in ways that can hide launch bugs

Mainnet, testnet and devnet currently contain ML-DSA-related mass settings (`mass_per_script_pub_key_byte=2`, `mass_per_sig_op=800`, `max_block_mass=2,000,000`) but also retain the 150-byte coinbase miner script limit. Devnet has a custom genesis and ML-DSA master activation always on; that does not prove mainnet payout behavior.

The local Compose cluster launches nodes with `--devnet`, `--enable-unsynced-mining` and `--nodnsseed`. It therefore cannot qualify the mainnet network identity, mainnet coinbase constraints, real DNS/P2P bootstrap or production sync path. A private rehearsal must use a dedicated Qaspa mainnet-like parameter set and fresh data directories after the final protocol design is fixed.

### 18.5 The local pool path is a separate integration and security boundary

Compose pool profile expects:
- a PostgreSQL pool DB with a password defaulting to `pool_secret`;
- SQL init mounted from ignored `repos/qaspa-pool`;
- Redis and a pool app image built from the ignored repository;
- Stratum ports 3333/3334/3335 and metrics/health on 9300;
- miner agent configured for pool mode and Qaspa payout address.

Before reusing recovered pool code, inspect:
- share validation against Qaspa's exact PoW target and block template;
- stale/duplicate share and vardiff behavior;
- block candidate submission and block reward reconciliation;
- durable share accounting and crash/restart idempotency;
- payout batching, minimum thresholds and fee accounting;
- SQL migrations, auth/admin API, rate limits and exposed metrics;
- whether the test miner client is compatible with this pool's exact Stratum dialect;
- secret handling: remove default passwords and do not reuse devnet credentials.

If pool source cannot be recovered quickly, solo Bridge is a narrower launch option; do not advertise pooled payouts until this integration is qualified.

### 18.6 Updated P0 launch blockers

Add these explicit P0 gates to the earlier table:
1. Define and implement a unique Qaspa NetworkType/NetworkId and address prefix; prevent any Qaspa node/wallet from silently connecting to Kaspa.
2. Replace inherited mainnet genesis and all network identity constants as one reviewed protocol change.
3. Resolve the 150-byte coinbase miner script limit vs 1,316-byte direct ML-DSA pay-to-address script; prove a compact PQ-safe payout path.
4. Recover and inspect ignored local `repos/qaspa-pool` before deciding whether a pool can be included in MVP.
5. Run mainnet-like multi-node E2E using the exact independent Qaspa identity and actual miner payout path, not only `--devnet`.

These findings supersede any earlier wording that treated independent mainnet configuration or direct ML-DSA coinbase payouts as straightforward small changes.



### 18.7 ML-DSA master account can display a PQ receive address, but that is not proof it can spend it

A more precise wallet finding from `wallet/core/src/account/variants/mldsa_master.rs`:
- `MldsaMasterAccount::receive_address()` returns a `Version::PubKeyMLDSA` address for Level2 (and rejects Level3/5 because the current address version is fixed to the Level2 public-key length).
- The account's purpose and methods are explicitly master anchor / metadata / delegation signing.
- The generic wallet `Signer` in `wallet/core/src/tx/generator/signer.rs` derives secp256k1 secret keys and calls `sign_with_multiple_v2`; it does not sign ML-DSA.
- The account implementation does not provide a demonstrated ML-DSA `create_address_private_keys` spend path.
- Separately, the coinbase script length limit (150 bytes) prevents treating this 1,316-byte direct ML-DSA script as a proven miner payout.

Thus the CLI can create a master account and display a PQ address, but **the end-to-end path “mine to this address → mature → spend with ML-DSA” is not established and appears incomplete**. This is the exact acceptance test, not something to infer from the address display.

### 18.8 Clarification: some mainnet ML-DSA mass parameters are already changed

The audit should not imply every ML-DSA consensus parameter is untouched on mainnet. `MAINNET_PARAMS` already has `mass_per_script_pub_key_byte=2`, `mass_per_sig_op=800`, and `max_block_mass=2,000,000`, with comments describing ML-DSA optimization. The critical remaining mainnet issues identified here are the inherited network/genesis identity and the 150-byte coinbase miner-script limit, plus proof of the actual PQ spend path. Keep the favorable existing mass changes, but benchmark and independently review them before launch.



## 19. Upstream divergence and security maintenance (new P0/P1 finding)

The Qaspa fork's latest tracked upstream sync is the 2026-04-10 merge commit `3306e991e83f1d175dbe660cc962546648321569` (HEAD `e671e737...`). The current `kaspanet/rusty-kaspa` master was pushed 2026-12-02. Cross-repository comparison reports a diverged history: approximately **172 upstream commits are not in Qaspa's baseline**, while Qaspa also has substantial fork-specific commits. This is not a safe one-click merge; it is a real maintenance/rebase workstream.

### Concrete upstream changes to review before mainnet

- **2026-11-12 — mempool spent-outpoint index cleanup**: upstream commit `bb738ee0d789344234666e4497864a2086f0f4a2` simplifies the old `MempoolUtxoSet` to an outpoint-spender index and removes stale/unused UTXO-set bookkeeping. Qaspa still has the older `MempoolUtxoSet` implementation. Upstream's own commit message says the stale UTXO removal was a latent correctness/symmetry issue with no current runtime effect because that field was write-only; do not overstate it as a demonstrated exploit, but review and port the cleanup/tests.
- **2026-09-20 — reject coinbase transactions from mempool**: upstream commit `eb0a856d4e1ef9d884c5997bc43408091f5a5632` adds explicit `RejectCoinbase` validation and a regression test. Qaspa's current `validate_and_insert_transaction.rs` and mempool errors do not contain that explicit guard. Review and port unless Qaspa has an equivalent invariant elsewhere.
- **2026-07-27 — Stratum Bridge observability/load hardening**: upstream commit `7de0d4ac4013b2081f3c3c924109a8f2e7824432` updates dashboard behavior under load and bounds Prometheus metric cardinality. Qaspa's bridge files differ and still need a targeted diff review; don't assume the local bridge has the later upstream fix.
- **2026-11-15 — upstream SECURITY.md**: upstream now documents private vulnerability reporting and supported versions. Qaspa has no corresponding `SECURITY.md`. Add a Qaspa-specific disclosure policy before public mainnet.
- **2026-11-29 — dependency updates**: upstream has newer Cargo.toml/Cargo.lock dependency updates. Qaspa's lockfile is from April. Review security advisories and compatibility; do not blindly copy the upstream lockfile across the PQ fork.

### Required process

1. Create a fork-maintenance inventory of all upstream commits since the April sync, grouped by consensus, mempool, wallet, RPC/P2P, mining/bridge, dependencies and CI.
2. Identify security fixes and correctness fixes first; inspect patches and tests.
3. Port changes selectively into a dedicated integration branch while preserving Qaspa ML-DSA/stealth code and consensus behavior.
4. Run the full Rust CI, consensus/integration tests, wallet fuzzers, network E2E and bridge tests after each logical batch.
5. Compare consensus behavior and serialized protocol vectors before/after; never change network rules accidentally as part of an upstream sync.
6. Record deferred upstream changes and rationale; add SECURITY.md and pin the exact upstream base commit in project metadata.

**Launch gate:** no public mainnet release should be built from a fork that is roughly seven months behind upstream without a reviewed security/correctness delta. This does not mean blindly merging 172 commits; it means understanding and resolving the delta before exposing a public money network.




## 20. Static contradiction in the ignored Rust ML-DSA transaction E2E

A full read of `crypto/txscript/tests/mldsa_transactions_e2e.rs` reveals a more precise result than simply “ignored tests need running”:

- `test_mldsa_transaction_creation_and_mining` is marked `#[ignore]`.
- It returns successfully without exercising anything if `./target/release/kaspad` is absent.
- If the binary exists, it calls `generate_blocks(&wallet.address_string(), 10)` where the wallet address is `Version::PubKeyMLDSA`.
- `pay_to_pub_key_mldsa` creates a 1,316-byte script.
- `CoinbaseManager::serialize_coinbase_payload` and `modify_coinbase_payload` reject any miner script larger than `coinbase_payload_script_public_key_max_len`; current DEVNET/TESTNET/MAINNET value is 150 bytes.
- The Rust E2E helper uses the node's `generateBlock` RPC and `expect("Failed to generate blocks")`.

Therefore, from static source analysis, the first funding step is expected to return `PayloadScriptPublicKeyLenAboveMax` and panic at the `expect` unless the test uses a compact script or the parameter is changed. It is not evidence of a passing coinbase-to-PQ-wallet path. This is a deterministic code-path contradiction, not a runtime reproduction; record it as **P0 static finding pending execution**.

The same file's propagation test is also `#[ignore]`; if node 2/3 does not see the transaction it prints “(in mempool)” and continues without failing, so its “PASSED” message is not a strict propagation assertion.

Required fixes to the test suite:
1. Make missing `kaspad` a hard test failure in CI, not a successful early return.
2. Resolve compact PQ coinbase payout before the test attempts to mine directly to a PubKeyMLDSA address.
3. Assert coinbase script acceptance and actual UTXO discovery.
4. Assert transaction is present on every peer; no “mempool” fallback that passes silently.
5. Mine the transaction, assert its txid is in an accepted block, and verify recipient balance on a second node.
6. Restore a fresh CLI wallet from backup and spend the received funds again; the current test uses a custom `MLDSAWallet` helper and does not exercise the CLI.
7. Run the test from clean CI-built release artifacts with explicit test reports and no ignored/skipped status treated as PASS.



## 21. Revised LOC confidence after the new P0 findings

The earlier `4,050–9,300 LOC` (rounded as 4–9k) is **not a reliable complete-mainnet estimate** now that the independent network identity, coinbase size contradiction, ignored local pool/explorer sources and upstream divergence have been examined in more detail.

Keep that earlier range only as a provisional implementation estimate for a narrow scenario where:
- the existing PQ spend/consensus work can be completed without redesign;
- a compact, consensus-safe PQ coinbase payout already exists or is a small extension;
- the Qaspa NetworkId/prefix changes are contained;
- the ignored local pool/explorer repositories are recovered and reusable;
- upstream maintenance can be handled as a small selective patch set.

Those assumptions are not yet proven. The current mainnet task breakdown is:
1. Qaspa network identity + new genesis + wallet/RPC/bridge/seed integration.
2. Compact PQ miner payout + ML-DSA spendable account + CLI send/recovery.
3. Selective upstream security/correctness sync.
4. Production qualification of Stratum Bridge and (only if source recovered) pool.
5. Minimal explorer recovery/adaptation.
6. Real no-skip multi-node coinbase-to-CLI-spend E2E, fuzzing and benchmarks.

Do **not** set a hard LOC target or tell contributors the MVP is definitely 4–9k LOC. Confidence in that range falls to **2/10 for full mainnet scope**. Re-estimate after (a) recovering `repos/`, (b) deciding the compact coinbase script design, and (c) scoping the exact NetworkId/prefix change. Counting lines is secondary to proving the P0 money path.



## 22. Wallet fee/mass estimator is still hard-coded for Schnorr

A further critical CLI-wallet integration issue is in `wallet/core/src/tx/mass.rs`:
- `SIGNATURE_SIZE = 1 + 64 + 1` is hard-coded to the legacy 64-byte signature plus hash-type encoding.
- `calc_compute_mass_for_signature` and `calc_signature_compute_mass_for_inputs` use this constant for unsigned transaction estimates.
- `is_transaction_output_dust` and `STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE` assume a typical 148-byte Schnorr/P2PK input.
- An ML-DSA-44 signature is 2,420 bytes before the hash-type byte and script push encoding, and the ML-DSA public key/script is much larger than the P2PK case.

This means a future ML-DSA signer alone is insufficient: the CLI may under-estimate unsigned transaction mass and fees, calculate incorrect dust thresholds, or construct a transaction that is rejected by mempool policy after signing. Consensus computes actual serialized transaction mass, so wallet pre-estimation must match the final script size and signature class.

Required MVP change:
1. Make signature/script size estimation depend on the actual input script type and parameter set, not a single global constant.
2. Use the real encoded ML-DSA signature-script size, including pushdata and sighash bytes.
3. Rework dust calculation for PQ spends; do not blindly retain the 148-byte input assumption.
4. Add tests comparing estimated mass against the actual signed transaction mass for one/multiple PQ inputs, change, and near-dust outputs.
5. Verify fee selection is sufficient under the exact Qaspa mainnet parameters and relay policy.

This is a P0 wallet usability/transaction-acceptance blocker and is now included in the critical work breakdown.



### Readiness scores updated after fee/mass and integration review

- Existing inherited CLI shell: **7/10** as a Kaspa-derived BIP32 wallet interface.
- Qaspa PQ CLI MVP: **3/10**; no complete native CLI PQ send/restore path, and fee/mass/dust estimation remains Schnorr-sized.
- Stratum Bridge code availability: **7/10** as a reusable upstream-derived adapter with several ASIC protocol handlers.
- Qaspa mainnet Bridge qualification: **3/10** until unique network ID, PQ coinbase payout, real hardware block acceptance and reward spending are proven.



### 18.9 Flutter wallet is not a shortcut for the MVP

The repository contains a substantial Flutter UI, but the prior component inventory counted 196 handwritten Dart files / 18,612 physical lines, while the native and web Rust bridge implementations each contain 52 `UnimplementedError` sites; the bridge factory does not yet create a working backend and the app module still defers Rust connection to a later phase. Its default configuration points to `mainnet.kaspa.org`.

This reinforces the scope decision: **do not spend MVP time reviving Flutter**. The native Rust CLI is the intended first wallet surface, but it still needs the PQ account, signer, fee/mass, recovery and coinbase payout work documented above. Flutter can be revisited only after the same Rust wallet API is proven and the Qaspa network identity is implemented.


## 23. Re-audit after the services monorepo restore on current master (2026-12-04)

The initial sections above were written against the pre-restore audit baseline. Master now includes the services restoration from PR #17 at commit `d32b0316c63b20b87f9bd3341f498c777317cc72`. The prior statement that the Explorer/API existed only as plans is no longer accurate. This section supersedes the earlier repository-discovery and concise-status wording where they conflict.

### 23.1 What now exists in tracked source

- **Go REST API:** `services/api/` contains a Go HTTP API, PostgreSQL/SQLC schema and migrations, repositories/use-cases/handlers for blocks, transactions, addresses, stats, search, stealth and info, plus a Kaspad gRPC adapter and WebSocket broadcaster.
- **Explorer frontend:** `services/explorer/` contains a React Router application, a Qaspa API client, configuration, unit tests, Playwright smoke tests and a Docker build. PR #20 replaces the generic React Router starter README with Qaspa-specific setup/configuration and explicit qualification limits; it still does not establish a production deployment.
- **Indexer and socket:** Python indexer source and socket service are present. Current CI runs parser tests for the indexer, but only `compileall` for the socket service.
- **Pool:** `services/pool/` contains a substantial TypeScript/Prisma/Stratum implementation, payment worker, share/reward accounting, PPLNS/PPS/Solo strategies, payout code and a separate Vitest devnet E2E suite. It is a restored development snapshot, not a qualified PQ payout service: current payouts use legacy secp256k1 ECDH/Schnorr stealth, and the E2E suite is not run by CI. Source review also found the pool adapter still maps `mainnet/testnet/devnet` to `kaspa:/kaspatest:/kaspadev:` and passes only the generic network type to `kaspa-wasm`; its readiness check validates only `isSynced`, not an expected genesis hash/immutable chain ID. The wallet uses the inherited `PrivateKey`/`Generator` signer and ScriptPublicKey v16 stealth outputs. It cannot currently validate a unique Qaspa chain ID or create the proposed PQ invoice payout.
- **Faucet:** `services/faucet/` contains a Rust/Axum API, migrations, Redis integration, rate limiting, idempotency and testcontainers-based integration tests. It still uses a classical transaction builder with a placeholder secondary-key derivation and cannot spend the proposed PQ invoice outputs.
- **Explorer full-stack test harness:** `services/e2e-tests/explorer/` contains pytest helpers/tests and a Docker Compose overlay for testnet + indexer + REST API. This is a tracked harness, not evidence that the complete suite has been run or is enforced in CI.

### 23.2 What the current CI actually proves

For restored master commit `d32b0316c63b20b87f9bd3341f498c777317cc72`, GitHub Actions returned these completed results:

| Workflow | Result | Actual coverage |
|---|---|---|
| Services explorer — run `47381314529` | PASS | `npm ci`, `npm test`, `npm run typecheck`, `npm run build` |
| Services API — run `47381314582` | PASS | Go short/unit tests (infrastructure integration excluded) and build |
| Services Python — run `47381314658` | PASS | Indexer pytest suite; socket syntax compilation only |
| Rust Tests — run `47381314879` | PASS | Existing Rust workspace checks/tests, WASM checks/build and lints |

These are useful build/unit/parser checks. They do **not** prove the end-to-end path node → indexer → PostgreSQL → API → Explorer against an independent Qaspa network. The API root workflow previously called only `make test-unit` and `make build`; it omitted the database-backed HTTP tests whose names end in `_E2E` (those tests self-skip in short mode). The restored nested workflow under `services/api/.github/workflows/test.yml` is not automatically discovered by GitHub Actions and also pins Go 1.22 despite the service module requiring Go 1.24. **PR #20 removes that dead nested workflow and adds `make test-e2e` to the root Services API workflow**. The target now selects both `_E2E` and `_Integration` tests outside short mode: four Testcontainers-backed block-handler E2E cases, block-repository integration cases, and the network-info PostgreSQL E2E case. These tests do not start the `cmd/api` process or connect to Kaspad, so they are DB-backed handler integration tests, not process-level or node-to-Explorer E2E. This is a meaningful service-level coverage improvement, pending CI. **PR #20 also adds a separate `Services Explorer Full-Stack E2E` workflow** for the pytest/Compose devnet → indexer → PostgreSQL → REST API path. It builds the miner-agent image, starts the devnet/controller/miners, runs the Explorer E2E suite, and cleans up. This is deliberately separate from the API-only Testcontainers job. A final static review found that the new `services/api/Makefile` had an unterminated `test-e2e` regex and a duplicated trailing target block, which would prevent the new API E2E target from running. PR #20 now reconstructs the Makefile with unique targets and `go test -v -race -count=1 -run '(_E2E|_Integration)' ./...`; a GNU Make dry-run of the corrected target succeeds. At the time of the API Makefile repair, PR #20 HEAD was `73a2a8637d0e6b84cadd81167c3d56e68203aaa3`; Services explorer `47450661212`, Services API `47450661202`, Services Python `47450661218`, Services Explorer Full-Stack E2E `47450661197`, and root Tests `47450661265` were queued. This is a historical run snapshot; the live PR checks are authoritative for the current HEAD.

### 23.2.0 Root Rust integration notification race

PR #20 also hardens `testing/integration/src/daemon_integration_tests.rs`: the two-node UTXO propagation test now starts its multi-listener subscriptions before the initial long mining run, explicitly waits for the final BlockAdded and VirtualDaaScoreChanged notifications on both nodes, then drains stale events before installing address-filtered UTXO subscriptions. The prior ordering subscribed only after the initial maturity mining and could miss the notifications needed for the subsequent assertions. This is an E2E determinism fix; the full root Rust workflow must still pass before it is considered verified.

### 23.2.1 The tracked Explorer E2E harness is not yet a strict release gate

A closer source read of `services/e2e-tests/explorer/` shows it is more useful than a README-only plan, but it must not be described as a qualified PQ payment E2E:
- The Compose overlay expects an already-running devnet and an external Docker network with hard-coded node/database IPs. It sets `ENABLE_STEALTH_INDEXING=true` and uses development database credentials; it is not an independent Qaspa-mainnet rehearsal.
- The original Makefile's `up` target invoked a `seed` target that only printed `All seed data applied!` and did not insert or verify any fixture data. **PR #20 removes this misleading no-op seed target** and states that tests rely on live indexed devnet data. The current testnet startup now waits for Docker health checks on seed/peer nodes, waits for the controller API, creates three uniquely named miner agents, verifies each miner container reaches the running state, and fails with logs if startup does not complete. The E2E Compose overlay uses `--wait` for its service health checks. No synthetic fixture data or transaction seeding is claimed.
- The fixture's `wait_for_blocks` now queries the Testnet Controller's live seed-node DAG endpoint, PostgreSQL `blocks` count and REST API independently. It requires at least 10 blocks on both sides, exact API-vs-DB count agreement, and an indexer lag of no more than 10 blocks. Block-production tests take their baseline from the live node, require a new node block, and then wait for the corresponding indexed/API count to advance; DAA progression is read from the node, not inferred from the indexer DB. The continuous-production test samples the live node DAG. The data-consistency test compares node block count with DB and API/DB count, while block DAA/blue-score are cross-checked between the live node and API. This replaces the earlier API-vs-same-DB tautology.
- The `sample_transaction` fixture now fails the E2E run if the live indexed block has no transaction IDs, and core API/transaction tests no longer skip missing sample transactions, missing transaction-search IDs, missing block references or missing coinbase data. A dedicated `test_live_devnet.py` smoke check verifies that the controller registered three miners and that a live coinbase transaction is retrievable through the REST API. Optional address-analytics and multi-transaction scenarios can still skip when the devnet has not produced the relevant optional datasets; there is no generated non-coinbase transaction corpus.
- The Python tests are marked legacy and point to Go unit/integration tests as replacements. The Go tests are not substitutes for node→indexer→DB→API→Explorer E2E.
- The Playwright stage now covers homepage/navigation, indexed block-list rendering, live Socket.IO `new-block` receipt and rendering, and navigation from an indexed block to its coinbase transaction and payout address with balance/UTXO panels. It also checks JavaScript page errors, API 404s and that no unverified legacy donation address is exposed. This is useful devnet browser coverage, but it still does not exercise wallet signing, stealth spends, PQ invoice creation/receipt/spend, coinbase maturity, cross-node reorg recovery or a production Qaspa chain.
- The suite does not create a PQ invoice, receive a miner reward to a compact PQ output, mature it, spend it with ML-DSA, or assert cross-node propagation/reorg recovery.

Thus the harness now covers devnet → miners → indexer → PostgreSQL → API → Socket.IO → Explorer block/transaction/address navigation, but it still does not qualify the Genesis v1 PQ money path. The Makefile no longer pretends to seed fixtures; its `up-dag` recipe correctly escapes all shell command substitutions and jq variables as `$$` so GNU Make leaves them for the shell. The full-stack workflow runs `make -n -C testnet up-dag` and asserts that the expanded command still contains the jq `$payout_address`, `$name` and `$target_node` expressions, guarding against regressions in Make expansion. Startup waits for healthy nodes/controller and verifies three miner containers; pytest requires fresh node block/DAA and indexed/API progress. Optional multi-transaction/address analytics cases can still skip when the devnet has not produced those datasets. Do not count queued CI or the devnet browser flow as complete PQ/mainnet E2E.


The pool and faucet root workflows are `workflow_dispatch` only. The Pool workflow runs a unit subset and build (not its `test:e2e` devnet suite, type-check or lint); the Faucet workflow runs `cargo test --lib` only (not its testcontainers integration tests). Neither is a required PR check, and neither proves production share accounting/payout or faucet coinbase-to-spend qualification.

### 23.3 API operational/security findings from source

- `services/api/internal/platform/config/config.go` defaults HTTP host to `0.0.0.0`, CORS origins to `*`, WebSocket enabled, rate limiting enabled, stealth enabled, and Kaspad integration disabled. The wildcard CORS path logs a warning but does not fail startup. Production deployment must explicitly set trusted CORS origins and disable legacy stealth for PQ mainnet.
- `services/api/internal/platform/kaspad/client.go` uses gRPC `insecure.NewCredentials()`. Keep this RPC hop on a trusted private network or add authenticated transport before exposing it across untrusted networks.
- **P1: API per-IP rate limiting was spoofable.** On master `d32b0316`, `services/api/go.mod` pinned `github.com/go-chi/chi/v5 v5.1.0`; `server.go` installed deprecated `middleware.RealIP` unconditionally before the rate limiter, while `middleware.go` claimed `TrustProxy=false` made `RemoteAddr` trustworthy. The middleware rewrote `RemoteAddr` from caller-controlled forwarding headers, defeating that check. This matches [GHSA-3fxj-6jh8-hvhx](https://github.com/go-chi/chi/security/advisories/GHSA-3fxj-6jh8-hvhx), fixed in v5.3.0. **A second issue was then found in the proposed remediation:** `ClientIPFromXFF` in Chi v5.3.0–v5.3.2 did not verify that the direct TCP peer was itself in the trusted proxy CIDRs, allowing an untrusted direct client to append a trusted-looking XFF hop. This matches [GHSA-j6qf-3m9c-vwj3](https://github.com/advisories/GHSA-j6qf-3m9c-vwj3) / CVE-2026-114437, fixed in v5.4.0. **Current PR #20 remediation:** upgrade to Chi v5.5.0 (includes both fixes), remove `middleware.RealIP`, use `ClientIPFromRemoteAddr` by default, and use `ClientIPFromXFF` only with explicit proxy CIDRs; v5.4+ treats the TCP peer as the rightmost hop and ignores XFF when that peer is not trusted. Tests cover spoofed headers without proxy configuration, valid trusted-proxy chains and an untrusted direct peer attempting to spoof a trusted hop. CI is pending; do not count the fix as PASS until it completes.
- In `services/api/cmd/api/main.go`, Kaspad connection failure is logged and the API process continues starting without the node adapter. **PR #20 fixes the readiness contract:** `/ping` remains liveness-only; `/health` now reports database and node transport status and returns HTTP 503 if PostgreSQL is unavailable or if Kaspad is enabled but its gRPC transport is not in `Ready`. The Kaspad client no longer treats `grpc.NewClient`/`NewStream` construction as proof of connectivity: it waits for the transport handshake, retries when unavailable, and has bufconn tests for ready/unavailable states. The Dockerfile and Compose healthchecks use `/health`. This verifies transport readiness, not a successful chain-info RPC or expected Qaspa genesis hash/immutable ChainId; those remain separate mainnet gates.
- The Explorer's build-time defaults are `https://api.qaspa.org`, network label `qaspa-mainnet` and address prefix `qaspa`. The API info adapter previously hard-coded `qaspa-mainnet` even when the full-stack harness was connected to devnet; PR #20 now reads an informational `NETWORK_NAME` setting (default `qaspa-mainnet`) and sets `qaspa-devnet` in the E2E Compose environment, with a regression assertion. These labels are configuration only, not proof that a live service is deployed or that the backend is connected to a unique Qaspa genesis. The current Rust address prefix maps `qaspa` as an alias of the inherited Mainnet prefix; a UI label cannot establish chain identity.
- The API `.env.example` includes development database credentials and `ENABLE_STEALTH=true`. Never use these sample values in production; explicitly disable the legacy secp256k1 ECDH/Schnorr stealth API for a PQ-only mainnet profile.

### 23.4 Corrected current readiness statement

The repository now has more than design documents: it has a tracked Go API and React Explorer snapshot, a Testcontainers-backed API/database E2E stage, and a full-stack devnet → miners → indexer → PostgreSQL → API → Socket.IO → Explorer workflow with strict startup/progress gates. Playwright now covers indexed block-list rendering, live Socket.IO `new-block` delivery, and block → coinbase transaction → payout address navigation with balance/UTXO panels. The `73a2a863` API Makefile repair snapshot had Services explorer `47450661212`, Services API `47450661202`, Services Python `47450661218`, Services Explorer Full-Stack E2E `47450661197`, and root Tests `47450661265` queued. This is historical; use the live PR #20 check status for the current HEAD and do not infer PASS from these pending runs. Treat this as a historical snapshot; the live PR checks on the latest HEAD are authoritative, and no PASS is claimed until they complete. PR #19's latest Rust Tests run `47435601841` is also queued. The right conclusion is **implemented development components with stronger devnet E2E gates, not a production-qualified Qaspa stack**. Missing proof remains: deployment/configuration against the final independent Qaspa chain ID and genesis, production node RPC/TLS and authoritative DAG tip-set semantics, PQ invoice creation/receipt, coinbase maturity and ML-DSA spend, cross-node reorg recovery, privacy-safe output classification, pool payout qualification, and successful completion of the current CI/full-stack runs.

Do not repeat the old claim that the Explorer/API source does not exist. Equally, do not upgrade the readiness rating merely because source and unit workflows now exist.


## 24. Additional cross-check: PQ key-hash spends are not yet relayable under current mempool policy

This is a concrete gap between the proposed compact PQ receive output and the existing network policy. It is not solved by the VM proof-of-concept or by the existing direct-P2PK ML-DSA support.

### 24.1 Consensus accepts a larger script than the mempool relays

Current master source establishes:
- `consensus/core/src/config/params.rs` sets `max_signature_script_len = 10_000` for the current mainnet parameter set.
- `mining/src/mempool/check_transaction_standard.rs` sets `MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE` to `kaspa_txscript::MAX_SCRIPT_ELEMENT_SIZE`, currently 2,500 bytes.
- The same mempool file's dust estimator explicitly handles `ScriptClass::PubKeyMLDSA` with a 2,466-byte input estimate, then falls back to 148 bytes for every other script class.

For the proposed ML-DSA-44 key-hash input:
- signature+sighash element: 2,421 bytes;
- pushed signature script contribution: 2,424 bytes;
- public key element: 1,312 bytes;
- pushed public-key contribution: 1,315 bytes;
- complete push-only scriptSig: **3,739 bytes**.

Therefore the current consensus ceiling is sufficient, but the 2,500-byte standard mempool ceiling rejects this valid-in-principle key-hash spend before relay/mining. The direct ML-DSA P2PK case fits because it pushes only the signature; it is not evidence that the key-hash design works.

### 24.2 Required implementation before the key-hash output can be used

Do not raise `MAX_SCRIPT_ELEMENT_SIZE`: neither individual pushed element exceeds 2,500 bytes. Instead, after the v1 output/opcode format is frozen:
1. Use a **class-aware** cap: raise the pre-context/isolation-stage coarse ceiling to 4,000 bytes, then in `check_transaction_standard_in_context` allow up to 4,000 only when the referenced UTXO is the new `ScriptClass::PubKeyMLDSAHash`; preserve the existing 2,500-byte cap for all legacy classes. The context stage has the UTXO script class; the isolation stage does not. This avoids globally relaxing unrelated signature scripts.
2. Keep the per-element cap at 2,500 bytes. Add contextual boundary tests: 3,739 bytes accepted for `PubKeyMLDSAHash`, 4,001 rejected for it, and 2,501 still rejected for legacy input classes.
3. Add the new key-hash script class to both input/output standardness matches and the dust estimator. The current context match enumerates `PubKey`, `PubKeyECDSA`, `PubKeyMLDSA`, `Stealth` and `ScriptHash`; the new class must be explicitly accepted. The current generic 148-byte dust fallback materially underestimates its spend cost; estimate the full signature + public-key scriptSig and keep wallet/consensus dust calculations aligned.
4. Add exact transaction-mass and 1–7-input boundary tests. Current standard transaction mass is 100,000 and the plan's source estimate uses transient-mass factor 4; roughly 3,791 serialized bytes per key-hash input before other transaction overhead means the multi-input boundary must be calculated by the actual consensus mass calculator, not by a hand estimate.
5. Benchmark ML-DSA-44 verification on minimum supported hardware and confirm the existing mainnet `mass_per_sig_op = 800` bounds CPU cost. The script parser's sigop upper-bound counter and runtime sigop counter must both count the new versioned opcode exactly once.
6. Verify the exact wallet fee estimator and pool batching calculations against consensus mass, including worst-case block/mempool verification CPU.
7. Resolve Qaspa's default mempool privacy policy. `mining/src/mempool/config.rs` sets both `stealth_only_inputs` and `stealth_only_outputs` to true by default unless `KASPA_DISABLE_STEALTH_POLICY` is set; the current standardness checks therefore reject a non-Stealth key-hash invoice output and reject spending its UTXO even after the 4,000-byte class-aware cap is implemented. Define an explicit policy for the approved PQ class without accidentally permitting legacy classical inputs/outputs. This depends on the owner decision between strict-PQ-only and mixed cryptography.

**Status:** identified and specified; not implemented in PR #20 because the new opcode, key-hash output and chain-bound sighash are still part of the unmerged Genesis v1 protocol proposal in PR #19. Changing generic mempool policy before that format is frozen would create protocol surface without a spendable end-to-end implementation.

## 25. Decisions that must be frozen before Genesis v1

These are product/protocol choices, not facts inferred from the existing code. Recommendations are proposals for the owner to accept or reject.

### 25.1 Cryptography policy for every spendable coin

- **A — Strict PQ-only (recommended if the promise is that every spendable Qaspa coin is quantum-resistant):** consensus rejects legacy classical spendable outputs and legacy spend paths from Genesis; only reviewed, chain-bound ML-DSA spend templates are accepted. Generic ScriptHash remains disabled unless a PQ-only redeem-script policy is reviewed. PQ multisig can be deferred. Explicitly unspendable data outputs may remain.
- **B — Mixed cryptography:** retain classical PubKey/Schnorr/ECDSA, generic ScriptHash and legacy stealth for compatibility. Wallet and Explorer must label each output's security class; product claims must say Qaspa *supports PQ-protected outputs*, not that every coin is quantum-resistant.

This is the highest-impact decision because it determines consensus compatibility and what the project can honestly promise.

### 25.2 Immutable chain identity, address prefix and replay protection

- **A — Explicit immutable 32-byte ChainId (recommended):** choose it before genesis construction and commit it into genesis metadata/parameters; use the same value in P2P, RPC, signing domains, invoices and wallet configuration. This supports explicit identity even if networks share/import similar state.
- **B — Derive the signing replay domain from the final genesis block hash:** simpler, but only safe if every Qaspa network instance is guaranteed to have a unique genesis hash and every signer/verifier uses the exact canonical hash.
- Separately choose the canonical Qaspa HRP/prefix. Keeping the inherited `kaspa:` HRP as an alias is possible but risks confusing Qaspa with Kaspa; a dedicated Qaspa HRP is clearer for an independent chain. The current pool adapter still hardcodes `kaspa:`, `kaspatest:`, `kaspadev:` and the generic SDK NetworkId, so it cannot express a unique Qaspa identity yet.

Whichever option is selected, the chain ID must be in the actual signed preimage, not only address metadata or UI labels. A versioned ML-DSA signing domain must bind ChainId, algorithm/suite, sighash version/type and transaction/input context; publish known-answer vectors and replay tests across Kaspa and two Qaspa networks.

### 25.3 ML-DSA parameter set

- **A — ML-DSA-44 (recommended for Genesis v1):** matches the current Level-2 verification work and smaller signature/public-key sizes. Freeze the suite explicitly; do not imply that the current consensus supports Level 3/5.
- **B — ML-DSA-65:** higher NIST security category, but requires consensus verifier, script limits, wallet, fees, mass, benchmarks and vectors to be upgraded before Genesis. It is not a drop-in configuration change.

For a Category 2 claim with ML-DSA-44, the approved RBG must provide at least 192-bit security strength. FIPS 204 permits a minimum of 128 bits for ML-DSA-44 but recommends 192; NIST IR 8547 (October 2026) explicitly reduces the claimed category to 1 when the approved RBG provides less than 192 bits. Do not infer RBG strength from a 32-byte seed buffer or from the fact that the OS exposes a cryptographic RNG; document the approved RBG construction/entropy source and platform assurance. References: [NIST FIPS 204 §3.6.1](https://doi.org/10.6028/NIST.FIPS.204), [NIST IR 8547 Table 3 note 2](https://doi.org/10.6028/NIST.IR.8547).

### 25.4 Invoice-key recovery

- **A — Random keypair per invoice, encrypted and journaled before export (recommended for v1):** simplest and avoids inventing an HD derivation/counter protocol. Every outstanding and historical unspent invoice key must be in encrypted backups.
- **B — Deterministic per-invoice derivation from MasterSeed:** easier recovery and batch generation, but requires a versioned domain-separated KDF, exact network/account/index encoding, rollback-safe counters, cross-language vectors and careful seed zeroization. Do not reuse the existing `kaspa.mldsa.master` derivation directly; repeated use of the same seed/context can reproduce the same keypair.

### 25.5 Invoice expiry and pool batching

- **Expiry A (recommended):** advisory wallet/pool expiry only; never consensus invalidation. A late on-chain payment remains spendable.
- **Expiry B:** omit expiry entirely; simpler protocol, less convenient for operational payout batches.
- **Batching A (recommended):** miners pre-generate one-time invoice batches; pool stores public descriptors only and atomically consumes each once. Supports offline miners.
- **Batching B:** pool requests a fresh invoice for every payout; simpler initial state model, but requires the miner wallet to be online during payout.

### 25.6 Payment URI

- **A:** define a versioned `qaspa:` URI only after the canonical HRP/ChainId is selected; strictly parse amount, denomination, label/message, expiry and invoice ID, reject duplicate fields, use RFC 3986 encoding, require payer confirmation, and never fetch remote payment instructions.
- **B (simplest Genesis v1):** ship canonical Bech32 addresses only and defer amount/label/expiry URI metadata to a later wallet UX release.

Do not silently inherit the upstream `kaspa:` URI proposal as a Qaspa standard. It remains provisional and is not an implemented Qaspa payment protocol.



## 26. Additional wallet secret-lifetime finding: keypair cloning and serialization

Current source review of `crypto/mldsa/src/keypair.rs` and `wallet/keys/src/keypair_mldsa.rs` confirms a security-hardening gap:
- `SecretKey` itself deliberately does not implement `Clone` and zeroizes its byte vector on drop.
- The parent crypto `MlDsaKeypair` previously implemented a manual `Clone` that directly duplicated `SecretKey.bytes` into a second allocation, bypassing that explicit non-Clone boundary. **PR #20 removes this implementation.**
- The wallet-level `kaspa_wallet_keys::keypair_mldsa::MlDsaKeypair` previously derived `Clone`, transitively permitting the same secret duplication. **PR #20 removes that derive as well.**
- `MasterSeed` previously derived `Clone`; PR #20 removes implicit cloning from this secret-bearing seed too. Its test now uses an explicit `from_slice` copy to exercise zeroization.
- `try_generate_keypair` previously used a stack seed and explicitly wiped it only after successful `getrandom`; an RNG error returned before the wipe. PR #20 now wraps both the entropy seed and derived 32-byte seed in `Zeroizing`, covering early returns and normal scope exit.
- The crypto keypair/secret types also implement generic Serde serialization of secret bytes. This is not encryption; any caller that serializes them outside an authenticated encrypted-storage envelope can write plaintext key material to a file, debug artifact, RPC payload or backup.
- The pinned RustCrypto `ml-dsa 0.1.0-rc.7` `KeyPair` wrapper itself stores a raw 32-byte seed without `Drop`/`ZeroizeOnDrop` (source: https://docs.rs/ml-dsa/0.1.0-rc.7/src/ml_dsa/lib.rs.html). **PR #20 avoids that wrapper** and constructs `SigningKey::<P>::from_seed` directly; it also wraps the converted `ml_dsa::Seed` in `Zeroizing`. The `SigningKey`/`ExpandedSigningKey` zeroize feature is compile-time asserted for all parameter sets.

This does not prove that a current call site is leaking a key, but it makes accidental duplication/plaintext serialization possible and contradicts the adjacent comments that secret keys are intentionally non-Clone. Before the production wallet path:
1. Remove implicit `Clone` from secret-bearing keypair wrappers unless a concrete, reviewed caller requires it. If duplication is genuinely required, expose an explicitly named fallible operation with documented memory-lifetime consequences.
2. Keep public-key cloning separate from secret-key cloning.
3. Replace generic secret Serde with an explicitly named encrypted-storage adapter, or make plaintext serialization unavailable at the wallet boundary. Only serialize secret bytes after the authenticated envelope is applied.
4. Add tests proving lock/drop clears owned secret buffers, wrong-password/tampered backups fail, and no debug/log/IPC path serializes raw private material.
5. Audit temporary expanded signing-key and seed buffers when migrating from the current prerelease ML-DSA wrapper to the selected stable implementation; enable and test zeroize-on-drop features rather than assuming the outer `SecretKey::drop` clears internal crate copies.

**Status:** PR #20 removes implicit `Clone` from the crypto keypair, wallet keypair wrapper and master seed; wraps the original entropy seed, converted `ml_dsa::Seed`, derived seed and wallet HKDF output in `Zeroizing`; avoids the rc.7 `KeyPair` wrapper that retains a raw seed without zeroization; explicitly wipes expanded secret-key encodings; and enables the `ml-dsa` crate's `zeroize` feature so `SigningKey`/`ExpandedSigningKey` internals are wiped on drop. Compile-time assertions cover all three parameter sets. CI must confirm the feature/lockfile changes and public API removal compile across the full workspace. Generic Serde serialization remains available for compatibility; wallet code must keep it strictly inside authenticated encrypted storage until a dedicated encrypted-storage adapter replaces raw serialization.


## 27. Explorer realtime path: API contract and Socket.IO lifecycle

A fresh end-to-end source trace found a mismatch that was not visible from the REST API tests alone:

- The Python Socket.IO service emits each block transaction output as an object with `address`, `amount` and `isStealth`.
- The Explorer's `useIncomingBlocks` hook declared the same output as a positional tuple and `getOutputAmount` read index `1`. This silently converted the actual object payload to zero in live transaction totals.
- The Socket.IO room join handler called the asynchronous `enter_room` without awaiting it, and there was no matching `leave-room` handler. A browser test that only opened the page could therefore miss lifecycle failures.
- The browser workflow originally checked REST pages but did not prove a live Kaspad block notification reached the Explorer and was rendered.

**Changes in PR #20:** align the shared output model with the actual object payload; add pure unit tests for numeric, string and invalid amounts; await room joins and implement room departure; add a Playwright check that captures a real `new-block` event from the E2E Socket.IO service and verifies the corresponding highlighted block row appears; then navigate through an indexed block, its coinbase transaction and payout address. The E2E compose overlay starts the Socket.IO service on loopback port 8082 and points the browser at that service.

**Protocol distinction:** the Python Socket.IO service used by the Explorer E2E is separate from the Go API's optional Socket.IO handler. The Go handler was also corrected to pass structured payloads into go-socket.io instead of JSON-encoding them into a string first. Do not treat a passing REST test as proof of either Socket.IO path; the browser E2E is the required evidence for the Python live feed, while the Go service build compiles its handler; no dedicated Go Socket.IO behavioral integration test is claimed yet.

**Verification state:** implementation and tests are committed; the current PR #20 CI and full-stack E2E must complete on the final HEAD before this integration can be marked PASS.


## 28. Testnet controller contract and E2E miner bootstrap

A deeper trace of the full-stack harness found two test-fixture contract mismatches:

- `TestnetClient.add_miner()` sent `{threads, node}`, while the controller requires `{target_node: <container id>, payout_address, threads}`. The controller's `/api/v1/cluster` response already exposes the network-correct `default_address`; the client now resolves node name/ID and uses that configured address.
- `TestnetClient.get_block()` used the human-readable node name in a route that looks up the controller's node ID. It now resolves the ID first.
- The controller router had no root `/health` endpoint although the Makefile health command and test client expected one. Added a lightweight liveness response and a unit test.
- `make up-dag` hardcoded a Kaspa-devnet payout address. It now reads `default_address` from the controller's cluster endpoint, preventing the E2E harness from silently depending on a legacy network prefix.

Added isolated HTTP contract tests for miner creation, node-ID resolution and the controller health endpoint. The full-stack workflow runs these tests before building/starting the devnet, so failures are reported without waiting for Docker image builds.

**Verification state:** changes are committed; the latest Rust, Python, Explorer, API and full-stack E2E workflows must complete on the final HEAD. No PASS is claimed yet.

### Go API startup race: node-backed routes were conditionally omitted

`kaspad.NewClient` deliberately returns immediately and establishes its gRPC transport asynchronously in `receiveLoop`; `/health` reports 503 until `IsConnected()` becomes true. `registerRoutes` previously used `kaspadClient != nil && kaspadClient.IsConnected()` at startup to decide whether to register mempool and hashrate routes. A slow but healthy node therefore caused those routes to be omitted permanently for the lifetime of the API process, even after the client reconnected. The route-registration gates now check only whether the optional client was successfully constructed (`kaspadClient != nil`). Requests may correctly report a temporary node-unavailable error while readiness is false, and begin working once the same client connects. `/health` continues to use `IsConnected()` as the readiness signal.
### P1 RPC cursor allocation bound

Revalidated the `RpcScriptVersionCursor` path highlighted by the sync reconciliation review. Its custom deserializer previously trusted an untrusted `u32` length and allocated `vec![0; key_len]` before reading the payload. The canonical UTXO index key is `[script version: u16][script length: u64][script bytes][transaction id: 32][output index: u32]`; with the existing 10,000-byte script-public-key limit, the valid cursor-key range is 46–10,046 bytes. The deserializer now rejects lengths outside that range before allocation, reads only the bounded payload, and validates that the embedded script length exactly matches the key length. Added six regression tests for `u32::MAX`, one byte above the maximum, mismatched embedded length, truncated payload, valid minimum/maximum keys, and rejection through the public `GetUtxosByScriptVersionRequest` decoder. This is a bounded RPC resource-hardening change; its CI and wRPC exposure tests remain pending.
### BIP32 extended-private-key equality correction

Cross-checked the independent BIP32 finding from the sync reconciliation review against the current PR branch. `ExtendedPrivateKey::ct_eq` previously initialized both secret-key buffers with `self.to_bytes()`, so different private keys with identical metadata could compare equal. The second buffer now comes from `other.to_bytes()`, and both temporary buffers continue to be zeroized after the constant-time comparison. Added a regression test that checks equality for identical keys and inequality when only the private-key bytes differ while all extended-key attributes remain identical. CI is pending.
### E2E miner cleanup container-name mismatch

Rechecked cleanup against `DockerManager::create_miner`: the controller creates actual Docker container names as `qaspa_miner_{requested_name.replace('-', '_')}`. The earlier E2E cleanup filter `name=e2e-miner-` therefore matched no containers and leaked the three harness-created miners. Corrected the filter to `name=qaspa_miner_e2e_miner_`, while retaining both cluster and miner-role labels so unrelated miners remain untouched. Added a CI dry-run assertion for the exact controller-generated prefix.
### Trusted proxy CIDR startup validation

Source review of Chi v5.5.0's `ClientIPFromXFF` contract confirms that it panics during middleware construction when a configured CIDR is invalid. `TRUSTED_PROXY_CIDRS` is environment-controlled, and the prior config loader accepted arbitrary strings, so a typo could terminate startup with an unstructured panic. Added `Config.Validate()` using `net/netip.ParsePrefix`, called it before database startup and again from `httpserver.NewServer` (which now returns a construction error). Added tests for empty configuration, valid IPv4/IPv6 prefixes, missing prefix length, malformed CIDR, and server-constructor rejection. This preserves fail-closed behavior while making configuration errors explicit.
### Rate-limiter state eviction under source-IP churn

Further review of the bounded per-IP visitor map found that evicting the oldest active limiter at capacity lets a distributed source-IP churn attack erase a victim's accumulated rate budget. Replaced eviction with a bounded shared overflow limiter: existing visitor entries are never displaced by new IPs, while unknown IPs share one aggregate limiter until normal cleanup frees map capacity. Added a regression test that fills the map, churns new IPs, and proves the victim's limiter pointer and exhausted budget remain unchanged. This trades fairness among overflow IPs for preserving active per-IP enforcement and a strict memory bound.
### Keep Testcontainers E2E isolated from the short unit suite

The dedicated `make test-e2e` target runs tests matching `_E2E`/`_Integration`, while `make test-unit` uses `go test -short`. The newly added `TestNetworkInfo_E2E` did not check `testing.Short()`, so the nominal unit-only step also required Docker/Testcontainers and ran the database E2E before the explicit E2E step repeated it. Added a `testing.Short()` skip with an explicit instruction to run `make test-e2e`; the dedicated E2E command does not set short mode and still executes the real PostgreSQL container test.

### P2 RPC UTXO-index failure semantics (2026-12-05)

A further source-level reliability issue was found in the address-based UTXO and balance helpers in `rpc/service/src/service.rs`: both converted errors from the UTXO index into empty maps with `unwrap_or_default()`. This made an unavailable/corrupt index indistinguishable from a valid zero-UTXO/zero-balance response. The current PR branch now propagates these failures as `RpcError::General` with operation-specific context (commit `c120f2fdf54914d3002581b502ded68af9d49103`). The change preserves the existing `NoUtxoIndex` error when the index is not configured. Exact-head Rust checks and full service E2E are still pending; do not count this finding as verified until those checks pass.


### P1 Wallet ephemeral-key reload must be atomic (2026-12-05)

Review of the delegation/stealth wallet history found a data-loss edge in `EphemeralKeyStore::load_from_storage`: it zeroized and cleared the in-memory key map before attempting file read, Borsh decode and authenticated decryption. The unlock path also discarded the returned error, so a transient storage failure could silently leave the wallet unlocked without the in-memory ephemeral keys needed to recognize/spend stealth outputs. This is not a consensus issue, but it is a wallet recovery/correctness risk.

PR #20 fixes this in the current PR #20 branch: disk bytes are read, decoded and authenticated before the current in-memory snapshot is replaced; missing files still intentionally clear stale entries; failed reads/decryption preserve the prior in-memory snapshot and its modified flag; unlock now logs the failure instead of silently discarding it. A regression test asserts corrupt storage does not erase an existing in-memory entry. Exact-head Rust tests are pending; do not count the fix as qualified until they pass.


### P1 Address constructor invariants in release builds (2026-12-05)

The stealth/address refactor downgraded two `Address::new` runtime assertions to `debug_assert!`. In optimized builds, mismatched stealth prefix/version pairs and invalid ML-DSA payload lengths could therefore construct malformed `Address` values instead of preserving the previous fail-fast invariant. Parser/Borsh validation protects external decoding paths, but the public constructor is used throughout Rust and wallet code, so release behavior must not depend on debug assertions.

PR #20 restores the original all-build assertions and adds regression tests for mismatched stealth prefix/version and invalid ML-DSA payload length in the current PR #20 branch. This preserves the previous constructor contract; untrusted strings should continue to enter through fallible parsing APIs. Exact-head Rust tests are pending.


### P1 Musl release toolchain OpenSSL supply-chain and support status (2026-12-05)

The musl release helper downloaded OpenSSL 3.2.1 directly from the upstream URL without verifying a pinned digest. OpenSSL 3.2 reached end of support on 2025-11-23; it is not an acceptable production build dependency for a 2026 release. The CI cache also reused a shared `~/openssl-musl` directory with a broad restore key, so an older cached install could satisfy the directory-exists check after a version bump.

PR #20 replaces this with OpenSSL 3.5.10 LTS, pins the upstream tarball SHA-256 (`809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03`), verifies it before extraction, uses a version-specific install directory and completion marker, and removes the broad cache restore key. This closes the unverified-download and stale-cache paths. The musl cross-build must still pass on the exact new HEAD; do not count the toolchain as qualified until it does.


### P2 Wallet submit/reconnect/PSKT failure semantics (2026-12-05)

The wallet notification and pending-transaction changes are intentionally defensive, but their recovery semantics need explicit E2E coverage:

- `PendingTransaction::try_submit` sets its one-shot atomic guard before the RPC call. A failed or ambiguous RPC attempt leaves that object non-retryable. This prevents accidental double submission, but the UI/caller must be able to rebuild or reconcile by deterministic txid; test definite rejection, transport timeout after possible acceptance, and retry/recovery.
- `UtxoProcessor` ignores notifications once the connection is marked disconnected. This avoids racing shutdown, but missed events must be recovered by a full/resume sync after reconnect. Test disconnect during stealth-output creation, reconnect, and eventual UTXO/ephemeral-key convergence over gRPC and wRPC.
- PSKT wasm getters return empty string/undefined for uninitialized or serialization failure instead of panicking. Callers must distinguish these sentinels from valid serialized data and surface a clear error; add explicit JS bridge tests.

These are qualification gates, not confirmed consensus vulnerabilities. Do not call wallet E2E complete until the recovery cases pass.
