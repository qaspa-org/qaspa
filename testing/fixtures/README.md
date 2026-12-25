# Shared PQ payment v1 corpus

`pq_payment_v1.json` is the common byte corpus for
[`PQ_PAYMENT_V1.md`](../../docs/protocol/PQ_PAYMENT_V1.md), revision
`pq-payment-v1-r1`. Its SHA-256 digest is recorded in the normative document.
The JSON Schema describes transport shape; executable consumers additionally
enforce numeric bounds, field relationships and cryptographic validity.

**The six seeds are public disposable test data: 32 repetitions of 01 through
06. Never fund these keys.** Outpoint hashes are synthetic identifiers, not
accepted UTXOs or evidence of wallet coverage, maturity, H2 recovery or H3 funding.

## Provenance

`crypto/mldsa/examples/pq_payment_fixture.rs` reconstructs those seeds through
`PaymentKey` and signs through the production fallible hedged API pinned to
`ml-dsa =0.1.2`. Frozen signatures are verifier fixtures. Regeneration changes
witnesses, full hashes and corpus digest; production signing has no fixture mode.

The standard-library Python reference independently computes BLAKE2b commitments,
generic Bech32m, full messages field by field, txID/full-hash encodings and
resource values. The codec follows [BIP 350](https://bips.dev/350/) and
[BIP 173](https://bips.dev/173/); it uses a whole version byte, not Bitcoin's
witness-version symbol. Hash parameterization follows
[RFC 7693](https://www.rfc-editor.org/rfc/rfc7693.html).

Python does not verify ML-DSA. Rust consumers reconstruct the six keys, verify
all 16 frozen signatures and context/key/message failures, and check the actual
message helper, address/script codec, VM, signer, hashes and resource calculator.
The small Rust loader is shared with calibration and is not a production import
API. Values corresponding to u64 are unsigned decimal strings, at most
18446744073709551615; never convert them through floating point. Small indices
and versions are JSON integers. Hex is lowercase, with no prefix or reversal.

## Run from repository root

```sh
python3 testing/fixtures/pq_payment_v1.py
cargo test --locked -p kaspa-mldsa --test pq_payment_corpus
cargo test --locked -p kaspa-wallet-core --test pq_payment
cargo run --locked --release -p kaspa-txscript --example pq_payment_calibration -- 20
```

Signing tests target Linux x86_64; portable verification needs no RNG. Shapes
are 1→1, 1→2, 2→2, 6→1 and 6→2. Each contains public key/commitment/address/script,
complete witnesses, every signing preimage and its checksum, txID/full hash and
resource values. Reject vectors cover network/context, address canonicality,
excluded monetary classes and modes. Metered size is not network packet size.

To intentionally regenerate:

```sh
python3 testing/fixtures/pq_payment_v1.py --regenerate
```

Review the diff, run both Rust consumers and the reference check,
and update the recorded digest before publishing. Never regenerate golden
fixtures automatically to make a failing verification pass. Neither the corpus
nor local VM timing establishes independent assurance or production limits.


## Independent development emission reference

Run `python3 testing/fixtures/pq_emission_reference.py` from the repository
root. It parses the literal 426-entry monthly subsidy table and the selected
`pq-devnet-1` parameter declarations, then independently computes the 10-BPS
integer ceiling schedule, terminal month and nominal table-slot sum. It never
calls the production `calc_block_subsidy` function. The result is schedule
arithmetic only, not accepted/spendable supply, DAG reward attribution or a
public monetary-policy decision.


## H2 wallet payout provenance for Mining H3

`pq_mining_h2_payout.json` is a non-secret, metadata-only pin of Wallet's H2 handoff from `wallet/e2e/h2/` on `mvp/wallet-storage`. It records the `pq-devnet-1` payout address, batch digest, encrypted-backup SHA-256 and source Git blob/transcript identifiers. The encrypted backup and its test password are deliberately not copied into this repository fixture or Mining artifacts. The backup's 849-byte source blob was independently checked against the recorded SHA-256; the Wallet transcript records isolated restore verification and custody acknowledgement.

`bridge/tests/profile_binding.rs` consumes this fixture for the H3 real-PoW reward path. It is provenance for the covered payout destination, not proof of spending, ASIC operation, public-network maturity or production readiness.

## Resume the retained H3 node for Wallet H4

Use only an exact-source **successful** Mining Network Baseline run. An
`always()` upload from a failed/cancelled run is diagnostic, not H3 qualification.
The current converter and node require the admission-2 `payment-version=2` marker.
Revision-1 snapshots remain historical evidence for their original converter and
binaries; they cannot be reused by replacing binaries or rewriting the marker.
A retained-data upgrade/import needs separate explicit implementation and tests.
Use a new admission-2 snapshot for this candidate's H4 qualification and preserve
older artifacts unchanged.

Extract the artifact and run from its root:

```sh
sha256sum -c artifact-inputs.sha256
(cd h3 && sha256sum -c receipt.sha256 && sha256sum -c node-data.sha256)
python3 h3/pq_mining_h3_handoff.py h3/h3-receipt.json --check
```

The original receipt records the real indexed coinbase, H2 provenance and
capture-time endpoints. The capture node is stopped; its old RPC address is
**not** a live endpoint. Do not edit the original receipt or database. Copy
the entire app directory into a fresh disposable directory, restore executable
permissions lost during artifact extraction, and start the same-source node
on free loopback ports:

```sh
chmod +x built-cli/kaspad built-cli/stratum-bridge
work="$(mktemp -d)"
cp -a h3/node-data "$work/appdir"
built-cli/kaspad --pq-devnet --appdir "$work/appdir" --utxoindex \
  --enable-unsynced-mining --rpclisten=127.0.0.1:16110 \
  --rpclisten-borsh=127.0.0.1:17110 --listen=127.0.0.1:16111
```

Once the resumed node is running, from another terminal in the artifact root,
create a separate Wallet H4 input with actual reachable endpoints (the example
assumes a native Linux host, free ports and a Wallet container sharing the
node's loopback network):

```sh
python3 h3/pq_mining_h3_handoff.py h3/h3-receipt.json \
  --grpc 127.0.0.1:16110 --wrpc-borsh ws://127.0.0.1:17110 > /tmp/h4-input.json
```

The native profile-binding test must also reopen a disposable copy of the
captured database on a fresh isolated daemon and verify the exact indexed
reward and historical acceptance checkpoint. A successful baseline retains
`H3_SNAPSHOT_REOPEN PASS` in `profile-binding.log` and the selected-profile
maturity-boundary test in `maturity-boundary.log`. The restored copy is never
the original artifact; this does not replace Wallet's separate-process H4.

Mining also runs the Core disposable-key payment scenario with a fresh third
node joining before the six-input payment. It checks mempool relay on all
three nodes, actual signed bytes, spent inputs, indexed payment/change state
at the same sink, and isolated persisted reopen on the third node.
`signed-relay.log` records `PQ_PAYMENT_THREE_NODE_REOPEN PASS` and the
corresponding resource measurements if the native test succeeds. These are
controlled software results, not the covered H2-wallet spend or H4 receipt.

The converter checks schema, independent genesis identity, H2 provenance,
coinbase metadata and maturity arithmetic; it does not check node liveness
or replace Wallet's independent RPC/CLI verification. Wallet's H4 consumer
must verify the exact reward outpoint, amount, entry DAA and genesis on the
resumed node, then advance the chain and perform the spend/restore path.
The PQ profile deliberately rejects public listeners: resolve container
reachability without weakening that guard. Never reset or preallocate funds
in this handoff. Neither the offline converter nor the retained artifact
alone claims H4 success or external-process/ASIC qualification.
