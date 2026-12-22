# Persistent shared PQ devnet

This is the closed, single-server environment for two operators described in the
[MVP plan](../../docs/product/QASPA_MVP.md#closed-shared-pilot--owner-clarification-9-december-2026).
It runs three real `pq-devnet-1` nodes and two competing software miners by default.
A third miner is optional. All nodes validate real PoW and use separate databases.
Normal stop/restart preserves data; there is no automatic destructive reset.

The launcher owns node/miner processes only. Wallet, Indexer/PostgreSQL, API,
Socket.IO, Explorer, release installation and backup/restore use their existing
Wallet/Services operations. This is a private functional environment, not public
network, physical-ASIC, independent-failure-domain or full recovery qualification.

## Prepare once

Use Linux x86_64 with Python 3.11+ and Linux pidfd support. Run lifecycle commands
under one unprivileged service account with exclusive write access to its state
directory. Supply binaries from one reviewed candidate, including this miner's
`--stats-host` option. An older bundle missing the flag is rejected before launch.
Verify a release bundle through its existing runbook and trusted commit/seal;
local binary hashes recorded by this launcher establish provenance, not trust.
Stop the owned processes before replacing or upgrading their binaries.

This candidate advertises **PQ admission revision 2**, which permits signed native
payloads under the existing resource limits. The Chain ID, genesis, signing format
v1, keys and directory naming are unchanged. The node's `pq-profile` disk marker now
requires `payment-version=2`: this binary refuses an existing revision 1 directory
before any writable open or reset, and old binaries refuse revision 2 directories.
Preserve old directories and markers unchanged. Revision 1 peers are rejected before
relay, and this checkout's clients reject revision 1 RPC advertisements.

Use matching node, miner, wallet and launcher binaries/sources for a fresh disposable
candidate. Coordinated binary replacement alone does not qualify reuse of an existing
pilot database. A later operational upgrade requires an explicit, tested process to
retain and upgrade or import that state, including reopen and spend evidence; this
increment implements no such process. Do not edit or remove a marker to bypass the
refusal. This source change does not deploy, reset or requalify an existing pilot,
and old receipts retain their original source and admission revision.

For a source build on the same checkout:

```bash
cargo build --release --locked -p kaspad -p miner-agent -p kaspa-cli \
  --bin kaspad --bin miner-agent --bin kaspa-cli
```

Keep operator state outside the source checkout and outside the replaceable bundle:

```bash
export QASPA_HOME=/srv/qaspa-pilot
mkdir -p "$QASPA_HOME"
chmod 700 "$QASPA_HOME"
python3 -m venv "$QASPA_HOME/venv-pilot"
"$QASPA_HOME/venv-pilot/bin/pip" install grpcio==1.71.0 grpcio-tools==1.71.0
cp testnet/pilot/pilot.example.json "$QASPA_HOME/pilot.json"
```

Set `binary_dir` to the absolute directory containing `kaspad` and `miner-agent`.
Use the matching `kaspa-cli` for Wallet operations. No executable commands or
secrets belong in `pilot.json`. A convenient shell function, with the checkout
path filled in once, is:

```bash
pilot() {
  "$QASPA_HOME/venv-pilot/bin/python" /path/to/qaspa/testnet/pilot/pilot.py \
    --home "$QASPA_HOME" "$@"
}
pilot start --nodes-only
```

Starting nodes before miners does not require them to report `isSynced=true`:
a fresh private genesis needs mining to advance. Startup first checks expected
Chain ID/genesis/payment version and the actual local peer identities. Full
startup checks progress and synchronization after miners are running.

## Prepare distinct payout wallets

Use the supported `kaspa-cli pq` flow for each payout. Keep each participant's
wallet key store and encrypted backups separate from node/service state. The
launcher consumes only public addresses and does not verify backup custody itself.
Never use the repository's published H2 password/backup for a persistent wallet.

In an interactive matching CLI, create a separate named wallet for each miner:

```text
network devnet
connect ws://127.0.0.1:17610
pq create pilot-miner-a
pq keys generate 4 4 1
pq backup export /absolute/operator-backup-location/miner-a.backup
```

Copy that encrypted backup outside the working wallet profile, keep an independent
copy, then verify the actual copied file and acknowledge its custody:

```text
pq backup verify 0 /absolute/copied-backup-location/miner-a.backup
pq backup custody 0 <reported-sha256> <truthful custody statement>
pq payout
```

Repeat with `pilot-miner-b` and optionally `pilot-miner-c`. Repeating `pq payout`
in one wallet returns the same configured destination, not a new miner identity.
Put the two or three different `qaspa-dev1...` addresses into `payout_addresses`.
The existing Wallet path enforces covered keys before it hands out the payout.

## Operate

```bash
pilot start
pilot status
pilot status --json
pilot logs miner-1 --lines 80
pilot miner stop
pilot miner start
pilot restart
pilot stop
```

`start` is idempotent and mutations take a per-instance lock. A partial failed
start rolls back only processes created by that invocation. PID records include
process identity; stop uses Linux pidfds and refuses to signal unrelated processes.
Stop waits for exit and does not silently escalate stateful nodes to SIGKILL.
Failed processes and readiness failures remain visible in status/logs.

Change miner settings by stopping miners, editing the JSON, then starting miners.
For three, supply a third distinct payout and set `miner_count` and `mining_threads`
to 3. `pilot miner start --count 3` is also available as an explicit invocation
override; edit `miner_count` when the choice must persist across later starts.

| Setting | Initial value | Meaning |
|---|---:|---|
| `miner_count` | 2 | Two competing miners; supported values are 2 or 3. |
| `mining_threads` | 2 | Shared Rayon mining-thread budget, at least one thread per active miner. |
| `target_bps` | 10 | Aggregate nominal mining/submission-loop pacing, divided between active miners. |
| `node_ram_scale` | 0.2 | Existing node cache/allocation scale, not a hard RSS limit. |
| `node_async_threads` | 2 | Existing async-worker setting for each of the three nodes. |

At the defaults each miner requests a pause corresponding to 5 iterations/s.
With three miners the same aggregate target is split about 3.33 each. Work,
submission and RPC overhead reduce the realized rate. These settings are neither
consensus BPS nor transaction throughput; DAA does not adapt block rate to user
transaction load. Extra node/runtime threads are not covered by the mining budget.
Measure actual host RSS/CPU and node progress before raising the budget.

The existing consensus profile stays fixed. Changing pacing, threads or cache
does not change network identity. A consensus experiment needs separately approved
identity/configuration and fresh coordinated state; arbitrary overrides are not
supported by this launcher. Ports below intentionally match the existing service
runbook instead of introducing another endpoint configuration scheme.

## Endpoints and Services handoff

| Component | gRPC | P2P | Wallet Borsh |
|---|---|---|---|
| Node A, `$QASPA_HOME/node` | 127.0.0.1:16610 | 127.0.0.1:16611 | 127.0.0.1:17610 |
| Node B | 127.0.0.1:16620 | 127.0.0.1:16621 | 127.0.0.1:17620 |
| Node C | 127.0.0.1:16630 | 127.0.0.1:16631 | 127.0.0.1:17630 |

Miners 1/2/3 use nodes A/B/C respectively and loopback stats ports 19090/19091/19092.
`status --json` also reports them per component (`nodes.*.ports`, `miners.*.ports`, `miners.*.stats_endpoint`,
`miners.*.node_grpc`) for read-only tools such as the testnet admin controller.
Status labels `blocks_found` as successful node submissions, not selected-chain
rewards. Solo hash counters count completed PoW checks; hashrate is the average
since that miner process started. An unavailable measurement stays unavailable.

After installing and verifying Artem's compatible release bundle, use its existing
`RUNBOOK.md` steps for configure/preflight/migrate and start-indexer/start-api/
start-socket/start-explorer against node A. Do not run its `start-node`, `mine`,
whole rehearsal, or whole `stop` over this launcher's processes. Services remain
owned by their existing runbook; stop them there before shutting down the nodes.
Use live `/ready` while miners run. Pause miners before the runbook's strict
`wait-indexed`/`check`, which compare the index cursor with a stationary chain tip.

Status includes the existing API `http://127.0.0.1:8080/ready` response, including
the useful JSON when it returns HTTP 503. Explorer is `http://127.0.0.1:3000` and
Socket.IO is `http://127.0.0.1:8081`. Without Services installed these are reported
as unavailable; node/miner startup does not pretend they are running.

Each operator can use an SSH tunnel from their own machine:

```bash
ssh -N -L 3000:127.0.0.1:3000 -L 8080:127.0.0.1:8080 \
  -L 8081:127.0.0.1:8081 -L 17610:127.0.0.1:17610 user@server
```

The current compact signing path runs on Linux x86_64, so operate the matching CLI
on that Linux host when the local computer has an unsupported signer platform.
Use `pq receive`, `pq balance`, `pq send` and `pq status` through the existing Wallet
instructions; Explorer is a view of the chain, not the authority for wallet balance.

## Restart, reset and evidence

Normal restart uses the same data directories and public payout mapping. For a
deliberate incompatible experiment, stop mining and coordinate node state,
Services DB/cursors and Wallet operation/history reconciliation with their owners.
Preserve original wallet keys/backups and diagnostics. No reset/delete command is
provided until that combined procedure is supported. A new empty directory is
not permission to discard unrelated or unresolved wallet/service state.

Run the focused process tests with `python3 -m unittest discover -s testnet/pilot -v`.
`smoke.py --binary-dir ABS --work-dir EMPTY --evidence-dir OUTPUT` uses disposable
test wallets, real nodes/PoW, two then three miners, quiescent convergence and
persistent restart. Its public CI test password is never an operator credential.
The shared-pilot workflow also runs the native solo-miner recovery regression
from Mining #62 on the same source: a running miner reconnects after a node
restart, rechecks network identity and rejects a replacement with the wrong
identity. This is distinct from `pilot restart`, which stops miners first.
The workflow records the exact source and binary hashes. This smoke
does not replace the existing H3 → H4 → H5 payment/recovery qualification, Services
release checks, full-depth mining recovery or a measured run on the actual server.
