# Stage B release bundle (G9.1–G9.5, G9.8, G9.9; P3-06/P3-07)

The default bundle runs the controlled `pq-devnet-1` pilot. For private qualification, pass
`--profile pq-testnet-3` to `release.py build` or `generate` and require the same profile on `verify` and
`compare`. Use a fresh home and database for that chain. Neither profile authorizes a public release.

| File | Purpose |
|---|---|
| `release.py build` | Runs the existing locked build commands from a clean checkout, stages outputs, then `generate` |
| `release.py generate` | Describes already staged build outputs from their canonical sources |
| `release.py verify` | Accepts only the exact sealed bundle; `--repo` recomputes every source-derived value |
| `release.py compare` | Independent rebuild check: identity fields equal, every differing file explained |
| `preflight.py` | G9.3 configuration preflight; fails before any wallet/DB mutation or readiness claim |
| `RUNBOOK.md`, `ops.sh` | G9.4 install order and G9.9 operator runbook; `<!-- step -->` blocks are executable |
| `services.env.example`, `qualification.env.example` | Service configuration without secrets (`configure` fills the database URL) |
| `rehearse.sh` | G9.5/G9.8 clean-install rehearsal: runs the runbook steps literally and measures |
| `EVIDENCE.md` | Coverage map of G9.5–G9.7 and the recorded CI evidence/measurements |

## Bundle layout (reuses the Mining H3 / Wallet H4 evidence format)

`source.txt`, `source-tree.txt`, `toolchain.txt`, `source-inputs.sha256`, `genesis.json` and
`artifact-scope.txt` have the same meaning as in `mining-network-logs/`. `artifact-inputs.sha256` is a
`sha256sum` list of every other file in the bundle and is a **closed set**: a missing, extra or modified file
rejects the bundle. `release-manifest.json` (`qaspa.services.release-bundle.v2`) binds these values; it is
not a version registry:

- Chain identity and Genesis come from `testing/fixtures/pq_genesis_reference.py` for the pilot and
  `testing/fixtures/pq_testnet3_reference.py` for qualification. The builder runs
  `kaspad --pq-devnet --print-pq-profile` or `kaspad --pq-testnet-3 --print-pq-profile` to capture
  `compiled-node-profile.json`, including its
  immutable identity, effective timing/DAA/maturity, authorization, resource parameters, selected state commitment,
  actual default build features, node DB write version and directory name. The builder compares its identity to
  the independent genesis reference. The profile digest also binds the source paths in `PROFILE_SOURCES`.
- `compiled-wallet-format.json` comes from the normal built `kaspa-cli --print-pq-wallet-format`, without
  opening a wallet. The v2 report records reader/writer versions, readable suites, profile-specific writes and finite admission
  limits. `wallet_formats`, `wallet_capacity` and `node_storage` in the manifest must agree with these sealed reports;
  source verification also checks the numeric owners in `FORMAT_SOURCES`. A readable file is not proof of safe
  old-writer continuation, wallet lifetime, or node/SQL downgrade compatibility.
- PostgreSQL schema: newest goose migration in `services/api/db/migrations` (bundled as
  `services/migrations/`), with the supported ranges of the indexer writer (Rust `SCHEMA_VERSIONS` in
  `services/indexer/rust/database/src/client.rs`) and the API reader (`ready.go` `requiredSchemaVersion`..`knownSchemaVersion`); `verify` rejects a bundle
  whose schema lies outside either range. This is local storage compatibility, separate from
  consensus/relay compatibility.
- Lockfiles, PQ spec/corpus: digests in `source-inputs.sha256`.
- Indexer writer: the Rust executable `services/bin/qaspa-indexer` (nested workspace `services/indexer/rust`, its
  own `Cargo.lock` and pinned toolchain), sealed by its sha256 like the other executables. It is the only writer any
  bundle step starts; its readiness line is `Indexer writer ready: chain identity verified, indexing started.`
- The indexer's read-only probes (preflight, `tests.live_check`), Socket.IO and this directory run from source: each
  is bundled as `git archive` of its tree at the bundle commit, and `verify` recomputes the git tree id from the
  bundled files (no checkout needed), so a consistently resealed edit is still rejected. The `services/indexer`
  tree holds only those probes, their shared models and gRPC client, and the Rust writer's source (the Python writer
  is deleted, I6.5).
- Explorer: `services/explorer/build/` plus `package.json`/`package-lock.json` for `npm ci --omit=dev`; the
  build bakes `VITE_API_BASE=http://127.0.0.1:8080` and `VITE_SOCKET_URL=http://127.0.0.1:8081`
  (`build_env` of the explorer component).

Contents (G9.4): `built-cli/{kaspad,kaspa-cli,miner-agent,stratum-bridge}`, `services/bin/{api,qaspa-indexer}`,
`services/migrations/`, `services/explorer/`, `services/{indexer,socket,release-bundle}/` (sources),
the identity files above. Install order, configuration, backup/restore and unsupported modes are in
`RUNBOOK.md`; the manifest `limitations` list is the authoritative known-limitations list. A wallet that talks to
its node directly needs neither the indexer nor the Explorer (proved in the clean-install job with those stopped).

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
(cd services/indexer/rust && cargo build --release --locked -p simply-kaspa-indexer)
make -C services/api build                                              # services-api.yml
(cd services/explorer && npm ci && npm run build)                       # services-explorer.yml
```

Default Cargo features only. Byte-for-byte reproducibility is **not** claimed in general; the CI workflow
`services-release-bundle.yml` rebuilds on a second runner (no cache) and runs

```bash
python3 -B services/release-bundle/release.py compare --bundle A --other B [--explained 'GLOB=reason' ...]
```

which requires the identity fields of both manifests to be equal and lists every file whose SHA-256 differs; a
difference without an explanation fails the job. The tar archive is packaging only (its bytes are not compared);
the trust anchor is the SHA-256 of `artifact-inputs.sha256`, printed by the build job.

## Verify

Installers start with RUNBOOK.md §1 `fetch`: `verify_bundle` checks the seal against the independently obtained
value and every member against the seal before any Python of the bundle runs, then runs the bundled verifier. The
first command below starts Python from the bundle itself, so it is only a recheck of an extraction that `fetch`
already authenticated (RUNBOOK.md `verify`), never the first check of a downloaded bundle.

```bash
python3 -I -B services/release-bundle/release.py verify --bundle B --expect-commit SHA   # recheck after `fetch`
python3 -I -B services/release-bundle/release.py verify --bundle B --repo .              # clean checkout of SHA
```

Without `--repo` the verifier checks the closed hash set, internal consistency (source, toolchain, lockfile,
corpus, compiled reports, Genesis/profile digest, schema range, components) and the platform/ELF architecture.
Only the builder executes its newly built binaries for these reports. Offline verification never executes the
bundle's node/CLI. A consistent forged report is not authenticated by a hash alone: the existing out-of-band seal
and source/rebuild evidence remain necessary. `--repo` additionally checks the canonical source owners.

The older v1 predecessor is verified by its own previously sealed verifier. The existing update path first checks
the candidate's trusted seal and closed file set, then invokes that candidate's verifier, so the v1-to-v2 rehearsal
does not reinterpret or rewrite old manifests. This remains an old-pilot compatible Services update; the separate
Public Testnet profiles need their own identity and native qualification.

## Preflight

```bash
python3 -B services/release-bundle/preflight.py --bundle B --env services.env [--bridge-config bridge.yaml] \
  [--allow-dev-override NAME ...] -- --pq-devnet --utxoindex --appdir=/srv/qaspa/node --rpclisten=127.0.0.1:16110
```

`--env` is a `KEY=VALUE` file with the existing variables (`ADDRESS_PROFILE`, `EXPECTED_GENESIS_HASH`,
`KASPAD_HOST_n`, `KASPAD_RPC_ADDRESS`, `KASPAD_ENABLED`, `DATABASE_URL`/`SQL_URI`, ...); without it the process
environment is used. `DATABASE_URL` is required (the API reads only it); `SQL_URI`, if set, must be equal. A file
holding database credentials must be mode 600. Live checks need the indexer requirements (run with the indexer's
Python); the PostgreSQL session is read-only, and a read blocked by a lock or a slow server past 10 s fails.
Output is `PREFLIGHT=PASS`, `PREFLIGHT=FAILED` or, with `--static-only`, `PREFLIGHT=STATIC_OK` (live checks NOT RUN;
never a readiness claim).

Documented topology: node P2P and the API/Socket/Explorer may listen publicly; node gRPC/wRPC and Stratum
bind loopback or private addresses only; services reach the node over loopback/private addresses or a
private service name. `--unsaferpc`, `--enable-unsynced-mining`, disabling the API rate limiter, a `*` CORS origin
and the example database password are development overrides: each must be acknowledged and is refused for a
non-development bundle. UTXO preallocation is always refused.

In `services.env`, set `RATE_LIMIT_ENABLED` with a literal assignment, without shell expansion.
If the file omits it, the launcher inherits it from the environment. The API enables the limiter when the effective
value is unset, empty, `true` (any case), or `1`. Every other value requires the `rate-limit-disabled` override.

## Tests

```bash
# optional, for the PostgreSQL cases (skipped without it): a disposable database whose name ends in _test, no query
# string (its tables are dropped); needs psycopg2. Replace the placeholder values with your own before running.
export PREFLIGHT_TEST_DATABASE_URL='postgresql://USER:PASSWORD@HOST:5432/NAME_test'
python3 -B -m unittest discover -s services/release-bundle -p 'test_*.py' -v
```
