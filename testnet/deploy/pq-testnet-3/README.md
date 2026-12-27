# Private Testnet3 package checks

The [installation guide](JOIN.md) covers the checked binary and image package. This sibling preserves the isolated Testnet2 package. The private workflow accepts a full commit, `profile=pq-testnet-3` and an empty tag. Its job has read-only permissions and no publishing step. It records the checked-out source and workflow revisions separately.

| Input or result | Testnet2 | Private Testnet3 |
| --- | --- | --- |
| Source | Existing commit and tooling checkouts | One exact source commit for scripts, images, native binaries, fixture and join guide |
| Build | Node and miner, existing release bundle on publication | Pinned Rust 1.93 builder, workspace lock, default release features, all four native programs in one build |
| Identity | Existing address profiles fixture | Independently generated `pq_testnet3.json`, effective report and live RPC |
| Output | Existing Testnet2 image artifact | `pq-testnet-3-private-<commit>-<attempt>`, seven days, manual and same-repository PR checks |
| Publication | Existing manual release and tag controls | Disabled |

## Source build and smoke

On Linux amd64 with Docker BuildKit, use `./build.sh "$(git rev-parse HEAD)"` instead of installing an artifact. The builder receives a new disposable Git object database for that revision. The developer checkout, host credentials and databases stay outside the build context. The images contain the same node and miner bytes as the native archive. The program manifest also covers the CLI, Stratum bridge, license and source receipt. The toolchain and base images are pinned. APT package resolution and test-only Node 22 image resolution can vary. Compare program and image digests on a separate rebuild before claiming reproducibility.

Run `python3 -I -B test-preflight.py` for offline refusal tests. After configuring a host as in JOIN.md, use `python3 -I -B test-preflight.py --live` to check actual image identity, executable digests, selected rules and rejected payout encodings. The private workflow uses an unowned test vector only on a disposable chain and never spends those rewards.

Run `./check-images.sh "$(git rev-parse HEAD)"` for a fresh two-node rehearsal. It uses separate throwaway volumes and a network namespace with only loopback. The script observes real mining counters and compares both nodes' live identity, peer count, sink hash, committed root and a digest of indexed reward outpoints, amounts and DAA scores. It stops both nodes, restarts one alone, reconnects and checks another transition. The receipt lists block count, sink, root, indexed reward count and digest. Set `BENCH_SECONDS` to 1 through 1800 for a longer miner sample, and set `MINER_THREADS` in `.env`. This checks one host only. Full-depth recovery, mature payment, wallet restore, independent archive operation and sustained workload require their separate exercises.
