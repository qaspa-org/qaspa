# Private Testnet3 installation

This Linux x86_64 rehearsal uses disposable test coins. It has no public peers, DNS seeds, proxy or published ports. It cannot join Testnet2 or any public network. A fresh public genesis requires its own approval. Keep all databases and wallet material private.

## Verify the package

Use a clean checkout of the exact commit named by the successful private image job in [testnet-release.yml](../../../.github/workflows/testnet-release.yml). Verify the producer repository, commit, run and attempt in Qaspa. Obtain the SHA256SUMS digest from that run's summary separately from the artifact. Use Docker Engine with Compose v2, GNU tar, GNU coreutils, Bash and Python 3.11 or later.

From this checkout's `testnet/deploy/pq-testnet-3` directory, run `./install.sh "$PACKAGE" "$DIGEST"` with the unpacked private workflow artifact directory and the trusted digest. The script checks the manifest, source commit, tree, join guide and executable hashes before loading images. It refuses an existing build directory. Use a new checkout for each installation.

## Prepare the instance

1. Copy `.env.example` to `.env` and `kaspad.toml.example` to `kaspad.toml`. Set `QASPA_SOURCE_SHA` to the complete checkout commit. Do not export competing variables. Keep the reviewed node settings.
2. Set `QASPA_DATA_DIR` to a fresh absolute directory on a disk with room for archival growth. On Linux create it with `sudo install -d -o 65532 -g 65532 -m 755 "$NEW_DIRECTORY"` on a private parent path. Use a separate directory for every independent archive. Never repoint an older profile or reset a failed installation.
3. For a mining exercise, generate a qualification payout with the packaged CLI. Select `network testnet-3`, create a disposable wallet, generate random payment keys including a payout key, export the encrypted backup to separate storage, verify its exact bytes and record custody before `pq payout`. Put only that public address in `PAYOUT_ADDRESS`. Do not use root recovery, a fixture payout or real funds for a spend exercise. See the [wallet rehearsal](../../../wallet/e2e/run.sh) for the tested command sequence.
4. Run `./preflight.sh` or `./preflight.sh --mining`. Expect `PREFLIGHT PASS pq-testnet-3` with the reviewed commit and tree. Compare [the private identity](../../../testing/fixtures/pq_testnet3.json) with the intended instance. Admission is 3, payment suite 2, witness size 7,226 bytes and state format QuHash v1. A refusal leaves the database unopened.

## Run and recover

Start with `docker compose -f docker-compose.yml up -d node`. After a mining preflight, use `docker compose -f docker-compose.yml --profile mining up -d` for the optional solo miner. This isolated exercise permits unsynced mining. The miner shares the node's loopback namespace. Inside it, P2P uses port 26413, gRPC 26213, Borsh 27213 and JSON 28213. No listener is published on the host. A wallet client must use that same namespace and `connect ws://127.0.0.1:27213`. Keep wallet storage separate from the node.

Wait for the reward to mature by 1,000 DAA points. Verify the indexed outpoint, amount, recipient, change and fee before sending. Record the operation ID and inspect its status after any interruption. Resume only the recorded original payment. Check recipient and change before and after a clean restart.

Stop the miner and then the node with `docker compose -f docker-compose.yml --profile mining stop`. Check clean exit before copying the complete stopped archive and its identity marker. Restore into a separate empty path, verify the package and directory again, then compare the sink, root and watched outputs against the saved checkpoint. Preserve the original backup. On mismatches, stop and retain both copies. Report the commit, run, public checkpoint and sanitized error to the Qaspa project maintainer. Never send wallet files, secrets, databases or raw session logs.
