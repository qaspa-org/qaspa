# Study of a stale preview

See §P of [the report](../../../QASPA_TS_WALLET_SPIKE_RUST_NAPI_ELECTRON_2026-12-20.md). `setup-fresh.cjs` creates and backs up a new test profile; `race-fresh.cjs` performs **two real sends** in sequence with previews. Run only with a separate localhost Devnet node, a fresh disposable profile, synthetic funds and a separate backup directory. Do not use real profiles, networks or funds. Secrets, test profiles, the backup and the node are not included here.

Reproduction requires putting two confirmed test UTXOs of 4 and 3 billion sompi into the fresh profile beforehand. The addon source is `../addon/lib-reorg.rs` plus the research patch `../stages/wallet-fault-injection.patch` (pause points disabled). The specific values, the two separate operations and the recipient checks are given in the report; the scenario does not open a system dialog and is not a double-spend check.
