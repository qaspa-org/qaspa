# Native ML-DSA assurance receipt — 9 December 2026

This is a bounded conformance and interoperability check of source baseline
`c0aef05407bc542ab1e645d6940fea5dc94ee43a`. It does not certify the implementation
or qualify a network release. Production Rust sources, dependencies, features,
workspace manifests and `Cargo.lock` were not changed.

## Results and exact scope

| Check | Observed result | Code actually exercised |
|---|---|---|
| NIST ML-DSA-44 key generation | 25/25 public keys equal the published answers | Production `PaymentKey::from_seed` |
| NIST pure external verification | 15/15 decisions match: 3 acceptance, 12 expected rejection | Pinned `ml-dsa 0.1.2` public `verify_with_context` API |
| NIST pure external seed signing | 15/15 deterministic and 15/15 fixed-randomness signatures match byte for byte | Pinned dependency's public signing APIs |
| Independent payment fixtures | Three seed-derived public keys match; all six Python/OpenSSL signatures accepted | Production `PaymentKey` and fixed-context `verify_payment` |
| Fresh payment signing | Three OS-hedged signatures produced and locally verified | Production `PaymentKey::sign`; external checks are in the independent receipt |
| Existing and added corpus tests | 3 passed, 0 failed; includes the existing 16 payment signatures | The repository's actual `pq_payment_corpus.rs` integration target |
| Existing payment unit tests | 6 passed, 0 failed; 62 unrelated tests filtered | Unchanged production `lib.rs`, compiled with `cfg(test)` |

The native unit tests include the partial-write RNG failure invariant for both
key generation and signing, OS-generated key restoration, differing hedged
signatures, wrong context/key/message/shape rejection, seed restoration,
unsupported lengths and `ZeroizeOnDrop` trait assertions. The seventh payment
test definition applies only to unsupported platforms and is correctly excluded
on Linux x86_64. Trait assertions do not establish physical memory erasure.

The arbitrary NIST contexts and deterministic/fixed-randomness signing are
confined to the research binary. Ordinary payments continue to use the fixed
nonempty context and OS-hedged signing. No production RNG injection interface,
hazardous/internal API feature or alternative signing policy was added.

All six NIST input-file SHA-256 values exactly match the independently executed
Python receipt. The official source revision is
[`usnistgov/ACVP-Server c719d09ba78c58c8a2083f0967c23fafb2e088bc`](https://github.com/usnistgov/ACVP-Server/tree/c719d09ba78c58c8a2083f0967c23fafb2e088bc/gen-val/json-files).
The selected groups are keyGen group 1, sigVer group 1 and seed sigGen groups 1
and 25. The sigGen vectors identify revision `FIPS204-tr1`; the other two suites
identify `FIPS204`.

## Reproduction

The two `.toml.example` files are research templates, not workspace packages or
CI gates. The native template depends on the actual production crate by path.
The unit template points its library target directly at the unchanged production
`crypto/mldsa/src/lib.rs`, with the same production dependency features and exact
direct dependency versions. It omits benchmark-only `criterion` because this run
does not build benchmarks. Both use `ml-dsa` with default features disabled and
only `alloc`, `rand_core` and `zeroize`, confirmed through Cargo's feature graph.

Use Rust `1.97.1 (8bab26f4f 2026-07-14)`, host
`x86_64-unknown-linux-gnu`, LLVM `22.1.6`, for the recorded environment. This is
execution provenance, not a claim that the compiler has been independently
qualified. The observed target directory occupied about 492 MiB; no complete
workspace build was performed.

The following preparation substitutes the repository path and seeds both
standalone locks from the repository lock. Paths can be changed for another
checkout. Use a separate scratch directory for a new run.

```bash
export QASPA_REPO_PATH=/workspace/scratch/2b51a86288d5/qaspa-crypto-assurance
export QASPA_ASSURANCE_PATH=/workspace/scratch/2b51a86288d5/mldsa-native-assurance
export QASPA_VECTOR_PATH=/workspace/scratch/2b51a86288d5/crypto-reference/nist-acvp-c719d09
export PATH=/workspace/scratch/0817e245300e/custody-offline-tools/payload/native-offline-rust/toolchain/bin:$PATH
export CARGO_BUILD_JOBS=2
export CARGO_TARGET_DIR="$QASPA_ASSURANCE_PATH/target"

python - <<'PY'
import os, shutil
from pathlib import Path
repo = Path(os.environ["QASPA_REPO_PATH"])
work = Path(os.environ["QASPA_ASSURANCE_PATH"])
fixtures = repo / "docs/product/research/fixtures"
for directory, template in [
    (work, "mldsa_native_manifest.toml.example"),
    (work / "unit", "mldsa_unit_manifest.toml.example"),
]:
    directory.mkdir(parents=True, exist_ok=True)
    text = (fixtures / template).read_text().replace("@REPO_ROOT@", str(repo))
    (directory / "Cargo.toml").write_text(text)
    shutil.copyfile(repo / "Cargo.lock", directory / "Cargo.lock")
PY

cargo fetch --manifest-path "$QASPA_ASSURANCE_PATH/Cargo.toml"
cargo fetch --manifest-path "$QASPA_ASSURANCE_PATH/unit/Cargo.toml"
```

Cargo must initially add the standalone root package and remove unrelated
workspace entries. Before execution, check that retained dependency versions,
sources and checksums still match the original lock:

```bash
python - <<'PY'
import os, tomllib
from pathlib import Path
repo = Path(os.environ["QASPA_REPO_PATH"])
work = Path(os.environ["QASPA_ASSURANCE_PATH"])
original = tomllib.loads((repo / "Cargo.lock").read_text())["package"]
indexed = {(p["name"], p["version"]): p for p in original}
for directory, root_name in [
    (work, "qaspa-payment-assurance"),
    (work / "unit", "qaspa-payment-unit-assurance"),
]:
    entries = tomllib.loads((directory / "Cargo.lock").read_text())["package"]
    for entry in entries:
        if entry["name"] == root_name:
            continue
        prior = indexed[entry["name"], entry["version"]]
        assert all(entry.get(k) == prior.get(k) for k in ("source", "checksum"))
    print(directory.name, len(entries) - 1, "unchanged dependency entries")
PY
```

The recorded native lock contains 244 packages: one research root plus 243
unchanged dependency entries. The unit lock contains 243 packages: one research
root plus 242 unchanged dependency entries. No retained dependency has a changed
version, source or checksum. Lock hashes, source hashes and the downloaded
`ml-dsa` crate checksum are recorded in the native JSON receipt.

Run the bounded checks with the populated cache:

```bash
cargo test --manifest-path "$QASPA_ASSURANCE_PATH/Cargo.toml" \
  --locked --offline --test pq_payment_corpus
cargo test --manifest-path "$QASPA_ASSURANCE_PATH/unit/Cargo.toml" \
  --locked --offline --lib payment::tests
cargo run --manifest-path "$QASPA_ASSURANCE_PATH/Cargo.toml" \
  --locked --offline --bin qaspa-nist-assurance -- "$QASPA_VECTOR_PATH" \
  > "$QASPA_ASSURANCE_PATH/nist-output.json"
cargo run --manifest-path "$QASPA_ASSURANCE_PATH/Cargo.toml" \
  --locked --offline --bin qaspa-payment-assurance -- \
  "$QASPA_REPO_PATH/docs/product/research/fixtures/mldsa_payment_independent_v1.json" \
  > "$QASPA_ASSURANCE_PATH/payment-output-new.json"
```

Fresh OS-hedged signature bytes are expected to differ between runs. Verify the
new output using the independent Python/OpenSSL checker; do not overwrite the
frozen receipt fixture to manufacture byte-for-byte determinism. The NIST vectors
must be obtained from the pinned source and checked against the six input hashes
before using them. The native binary emits case results; the recorded JSON
receipt additionally captures provenance and the results of the two test targets.

## Evidence files and limits

`mldsa_native_nist_results_2026-12-09.json` contains all 70 selected NIST case
verdicts, six vector-file hashes, eight unchanged production Rust source hashes,
manifest/lock/toolchain provenance, fixture hashes and test counts.
`mldsa_independent_results_2026-12-09.json` records the independent Python/OpenSSL
checks. The source, manifests, public fixtures and results are retained; target
directories, dependency caches and large NIST vector files are excluded.

An initial attempt to test a dependency package through the first standalone
manifest was rejected by Cargo before tests could execute because the package
needed dev-dependencies and was not a workspace member. The second, direct-source
unit manifest resolved that packaging constraint, and the final locked run
passed. This was not a failed cryptographic test.

These checks establish agreement on the selected functional contract and
published sample vectors. They do not establish resistance to side channels,
entropy-source quality, compiler or hardware assurance, complete FIPS conformance,
constant-time behavior, physical memory erasure, production throughput, wallet
recovery or network E2E readiness. Expanded-key signing, prehash/internal
interfaces, ML-DSA-65/87 and execution on other platforms were not tested.
