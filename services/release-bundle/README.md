# Stage B release bundle (G9.1–G9.3, P3-06)

Controlled `pq-devnet-1` development/demo candidate only. This prepares and checks a bundle; it does not
authorize a public Testnet/Mainnet release.

| File | Purpose |
|---|---|
| `release.py build` | Runs the existing locked build commands from a clean checkout, stages outputs, then `generate` |
| `release.py generate` | Describes already staged build outputs from their canonical sources |
| `release.py verify` | Accepts only the exact sealed bundle; `--repo` recomputes every source-derived value |
| `preflight.py` | G9.3 configuration preflight; fails before any wallet/DB mutation or readiness claim |

## Bundle layout (reuses the Mining H3 / Wallet H4 evidence format)

`source.txt`, `source-tree.txt`, `toolchain.txt`, `source-inputs.sha256`, `genesis.json` and
`artifact-scope.txt` have the same meaning as in `mining-network-logs/`. `artifact-inputs.sha256` is a
`sha256sum` list of every other file in the bundle and is a **closed set**: a missing, extra or modified file
rejects the bundle. `release-manifest.json` (`qaspa.services.release-bundle.v1`) binds these values; it is
not a version registry:

- Chain identity and Genesis: `testing/fixtures/pq_genesis_reference.py` (Core's genesis source);
  the profile data directory comes from `kaspad/src/daemon.rs`. The profile digest is SHA-256 over
  `genesis.json` and the digests of the genesis reference, `genesis.rs`, `params.rs` and `daemon.rs`.
- PostgreSQL schema: newest goose migration in `services/api/db/migrations` (bundled as
  `services/migrations/`), with the indexer writer minimum (`dbsession.REQUIRED_SCHEMA_VERSION`) and API
  reader minimum (`ready.go requiredSchemaVersion`). This is local storage compatibility, separate from
  consensus/relay compatibility.
- Lockfiles, PQ spec/corpus: digests in `source-inputs.sha256`.
- Indexer and Socket.IO run from source: their identity is the git tree id at the bundle commit.

## Build (Linux x86_64, glibc)

Toolchains are the existing workflow pins: Rust `1.93.0` (`services-live-chain.yml`, checked by `build`),
`protoc` 27.1, Go from `services/api/go.mod`, Node 22, Python 3.11. From a clean checkout of the exact SHA:

```bash
python3 -B services/release-bundle/release.py build --repo . --bundle /path/to/empty-bundle
```

which runs exactly:

```bash
cargo build --release --locked -p kaspad -p kaspa-cli -p miner-agent -p kaspa-stratum-bridge \
  --bin kaspad --bin kaspa-cli --bin miner-agent --bin stratum-bridge   # Mining/Wallet/Services workflows
make -C services/api build                                              # services-api.yml
(cd services/explorer && npm ci && npm run build)                       # services-explorer.yml
```

Default Cargo features only. Byte-for-byte reproducibility is **not** claimed: Go VCS stamps and npm build
metadata may differ between rebuilds; compare a second build's manifest fields, not archive bytes.

## Verify

```bash
python3 -B services/release-bundle/release.py verify --bundle B --expect-commit SHA   # installer, no checkout
python3 -B services/release-bundle/release.py verify --bundle B --repo .              # clean checkout of SHA
```

Without `--repo` the verifier checks the closed hash set, internal consistency (source, toolchain, lockfile,
corpus, Genesis/profile digest, schema range, components) and the platform/ELF architecture; a consistently
forged Genesis can only be detected with `--repo`, which re-runs the canonical sources.

## Preflight

```bash
python3 -B services/release-bundle/preflight.py --bundle B --env services.env [--bridge-config bridge.yaml] \
  [--allow-dev-override NAME ...] -- --pq-devnet --utxoindex --appdir=/srv/qaspa/node --rpclisten=127.0.0.1:16110
```

`--env` is a `KEY=VALUE` file with the existing variables (`ADDRESS_PROFILE`, `EXPECTED_GENESIS_HASH`,
`KASPAD_HOST_n`, `KASPAD_RPC_ADDRESS`, `KASPAD_ENABLED`, `DATABASE_URL`/`SQL_URI`, ...); without it the process
environment is used. A file holding database credentials must be mode 600. Live checks need the indexer
requirements (run with the indexer's Python). Output is `PREFLIGHT=PASS`, `PREFLIGHT=FAILED` or, with
`--static-only`, `PREFLIGHT=STATIC_OK` (live checks NOT RUN; never a readiness claim).

Documented topology: node P2P and the API/Socket/Explorer may listen publicly; node gRPC/wRPC and Stratum
bind loopback or private addresses only; services reach the node over loopback/private addresses or a
private service name. `--unsaferpc`, `--enable-unsynced-mining`, `RATE_LIMIT_ENABLED=false`, a `*` CORS origin
and the example database password are development overrides: each must be acknowledged and is refused for a
non-development bundle. UTXO preallocation is always refused.

## Tests

```bash
python3 -B -m unittest discover -s services/release-bundle -p 'test_*.py' -v
PREFLIGHT_TEST_DATABASE_URL=postgresql://... # optional disposable DB; needs psycopg2
```
