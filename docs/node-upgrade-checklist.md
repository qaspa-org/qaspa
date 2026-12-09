# Qaspa Node Upgrade Checklist

A generic checklist for operators, miners, pools and integrators upgrading a Qaspa
node. It describes procedure only. It does not announce a release, an activation
height, fee constants or hardware requirements: those are set per release in its
own notes once the corresponding decisions are made (see
[product decisions](product/DECISION_REGISTER.md), D07 and D18, and the
consensus-upgrade decision DEC-04 in the sync plan).

Adapted from the structure of the upstream Rusty Kaspa Toccata guide; no Kaspa
dates, constants, hardware figures or activation details apply to Qaspa.

## Before upgrading

- Read the release notes of the exact version you install, and check that it is
  built for the network you run (mainnet, testnet or devnet identity).
- Stop the node cleanly and back up its data directory, including the wallet
  files if the wallet runs on the same machine. A node database upgrade is
  one-way: after a newer version upgrades the database, an older version cannot
  open it. A node that finds a database newer than it supports asks for
  confirmation to delete it (or deletes it with `--yes`); keep the backup so that
  you can return to the previous version without a full resync.
- Keep your current command-line flags. Check the release notes for removed or
  renamed flags before restarting.
- If you use `--override-params-file`, check it against the new version: unknown
  or misspelled keys now stop the node at startup instead of being ignored (see
  [override params](override-params.md)).

## After upgrading

- Start the node with the same flags and confirm in the logs that the database
  upgrade (if any) completed and the node is syncing on the expected network.
- Confirm RPC clients can connect and that `GetServerInfo` reports the expected
  version and network.

## Integrators and services

- Regenerate gRPC clients from this repository's `rpc/grpc/core/proto` files for
  the release you deploy, and run your integration tests against it.
- JSON transaction objects use the `mass` field. JSON produced by newer upstream
  Rusty Kaspa tooling with `storageMass` is accepted on input; Qaspa's own output
  keeps `mass`. Supplying both fields is rejected.
- Derive fees from the node's fee-estimate API instead of hard-coded minimum-fee
  assumptions.

## Miners and pools

- Submit block templates unchanged apart from the nonce and the fields your
  mining protocol is meant to modify. Do not drop transaction fields you do not
  recognise; regenerate proto bindings when a release adds fields.
- Confirm the payout address belongs to the network you mine on.

## Test before production

Test the full flow on a testnet or devnet with the release you plan to deploy:
deposits and withdrawals, block template handling and mined-block submission,
transaction parsing and indexing, wallet balance tracking, and fee estimation.
