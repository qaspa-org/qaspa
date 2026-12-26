# Network and launch

Qaspa's target is an independent network, with its own genesis and chain identity. A controlled DevNet is used to exercise integration before public deployment; its success is not proof that a public Testnet or Mainnet is ready.

The accepted delivery sequence starts with transparent post-quantum payments and solo mining. Optional receiving privacy is a later compatible stage. Physical ASIC compatibility, public bootstrap, independent operators, release configuration and recovery remain subject to the applicable qualification.

Read the [current status](/reference/generated/docs/product/status), [MVP scope](/reference/generated/docs/product/qaspa_mvp) and [launch readiness checklist](/reference/generated/docs/product/launch_readiness_checklist) for the current evidence and decisions. Do not use inherited network identifiers or bootstrap addresses as Qaspa launch configuration.

## Why pq-testnet-2?

The number identifies the network configuration. The experimental `pq-testnet-1` used T32. For its first public testnet, Qaspa switched to MuHash and assigned a new genesis block and Chain ID to `pq-testnet-2`. The earlier experiment does not count as a public launch.

[Start the node](/pq-testnet-2/run-a-node) with `--pq-testnet`. In the [wallet](/pq-testnet-2/create-a-wallet), select `testnet-2` and check that addresses start with `qaspa-test2`.
