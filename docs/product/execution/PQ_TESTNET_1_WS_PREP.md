# pq-testnet-1: W+S preparation on draft #90 (17 December 2026)

Branch `prep/pq-testnet-1`, prepared ahead of the owner's draft #90 so that Wallet + Services can run the
`pq-testnet-1` Public Testnet candidate as soon as #90 merges. **Not for merge.** The two `TEMP` commits carry the
Core/Node, wallet and CLI sources of #90 at `2985c982` and the refreshed nested indexer lockfile. After #90 merges,
they are dropped and the W+S commits are moved onto the real base. Stacked on #108 (Rust-only writer) and #110
(network-agnostic socket and landing DAG). Iliya's code is not changed.

## W+S changes

| Area | Change |
|---|---|
| Rust indexer | `TrustedProfile` covers every Core `PqProfile` (`pq-devnet-1`, `pq-t32-devnet-1`, `pq-testnet-1`). Name, Chain ID and Genesis come from Core's parameters; any other `ADDRESS_PROFILE` is refused, and the refusal lists the supported names. |
| `release.py` | `build/generate --profile`. The Genesis comes from the reference script's profile; the kaspad flag is refused unless `kaspad/src/args.rs` declares it. The bundle records the profile's data directory and scope statements. `verify` recomputes the manifest profile's Genesis and refuses a flag that does not select it. The profile digest now also covers the empty-state source of the Genesis (MuHash, or the T32 hasher domains), so the pq-devnet-1 digest changes. `PROFILES` (flag, CLI network, HRP, coinbase maturity) lives in `release.py`, because the verifier runs as `python3 -I` and imports nothing from the bundle. |
| `ops.sh` / `pilot.sh` | The node flag (and `NODE_NETWORK`) come from the installed manifest. An unreadable manifest or a foreign flag stops the step. |
| RUNBOOK `configure` | `with_bundle_profile` writes the bundle's `ADDRESS_PROFILE` and Genesis into `services.env`. |
| `preflight.py` | Refuses the flag of any other PQ profile. |
| Wallet demo and rehearsal | Use the profile's CLI network, HRP and maturity: 1000 DAA on pq-testnet-1, 10 elsewhere. |
| Compose | `services/profiles/<profile>.env` (`--env-file`) sets the node flag, `ADDRESS_PROFILE`, `EXPECTED_NETWORK_NAME` and the Genesis together. Without an env file, Compose stays on pq-devnet-1. |
| Docs | RUNBOOK and README name both profiles, the payout HRP and the maturity. RUNBOOK §4.1 records the peer requirement below. |

## Evidence

**CI** (`workflow_dispatch` on `daca0269`; the branch has no PR):
- Services release bundle passed: builds A and B, their comparison, the clean install from the bundle and the closed pilot rehearsal with 3 nodes.
- Services Python passed: release-bundle manifest/verifier/preflight on real PostgreSQL, the socket, the indexer probes, and the Rust indexer on real PostgreSQL.
- The earlier dispatch on `bee637ab` failed. Verification imported a sibling `profiles.py` under `python3 -I`, and a #108 Compose test pinned the literal profile. Both are fixed, and a regression test runs `release.py` isolated.

**Local runs:**
- All 144 release-bundle tests passed in a Linux container (`python:3.11-bookworm`); 12 were skipped, because they need a live database.
- The new and changed tests were checked by mutation.

**Live, Compose with `--env-file services/profiles/pq-testnet-1.env --profile mining`** (17 December 2026; node built from #90's sources):
- Node and miner ran `--pq-testnet`; about 600 blocks were mined in 23 minutes.
- Writer: bound to Genesis `a8f7f78e…e2a8`, `network_name=kaspa-testnet-1`, `history_from_genesis=true`, history capabilities complete.
  - 627 blocks, 626 accepted transactions, 625 address-mapping rows.
  - UTXOs pay `qaspa-test11qvrswpc8…`, a reference-script vector address with no known key. The address is 71 characters long, so #109 is not needed for this profile.
- Socket.IO: `Block subscription established` with `EXPECTED_NETWORK_NAME=kaspa-testnet-1`.
- The stack, its volume, the extra node, its images and the build cache were removed afterwards.

## Findings for the owner (C/N behaviour, not changed here)

**A lone pq-testnet-1 node is never "synced".** `MiningRuleEngine::has_sufficient_peer_connectivity` requires peers for the `Testnet` network type, and `pq-testnet-1` is `testnet-1`.
- Effect: with one node, the writer waited 23 minutes (`an unbound index waits for a synced node`) and the socket stream never started.
- A second node connected to the first unblocked both at once.
- So a single-host install or Compose stack on pq-testnet-1 needs a peer. That holds for the public network, but local stacks and the bundle's single-host topology need a peer too.
- Mining itself is not affected: `--enable-unsynced-mining` lets the lone node mine.

## NOT RUN

- **The REST API on pq-testnet-1.** It refuses `ADDRESS_PROFILE=pq-testnet-1` until #90's API profile change (`KnownPQProfile`, `ValidateAddressProfile`) is in. This branch takes only #90's non-services sources.
- **The Explorer on pq-testnet-1.** It depends on that API.
- **A pq-testnet-1 bundle through the CI clean install and pilot rehearsal.** Those jobs build the default profile. The testnet bundle is covered by unit tests and a local `release.verify`.
- **The wallet demo on pq-testnet-1.** It needs a bundle install with a peer.
