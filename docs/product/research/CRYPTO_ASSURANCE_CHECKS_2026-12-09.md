# D19 and ML-DSA assurance checks — 9 December 2026

## Scope and execution plan

Owner-requested follow-up to the merged critical research package: obtain new,
reproducible evidence about the existing MuHash state commitment and the exact
ML-DSA-44 payment implementation. Source baseline:
`c0aef05407bc542ab1e645d6940fea5dc94ee43a`.

Wallet/Services recovery, network launch integration and their open PRs belong
to the other implementation owner. This work does not select a new primitive,
change consensus, install a second signing path, or add a mandatory CI gate.

| Work | New evidence sought | Planned changed LOC | Complexity / reliability / confidence (1–10) |
|---|---|---:|---|
| ML-DSA interoperability | Independent verification of Qaspa public fixture signatures, independent key derivation and signing, and unchanged production verifier cross-check | 150–300 | 5 / 8 / 7 |
| Standard conformance | Pinned official FIPS 204 vectors and explicit external/internal API coverage | 60–150 | 4 / 8 / 7 |
| MuHash assurance | Exact source invariants and bounded independent encoding/algebra checks; revisit the target-count assumptions | 60–160 | 5 / 8 / 7 |
| Decision report | Executed evidence, source/tool hashes, residual uncertainty and conditions that would change the current choice | 120–220 | 3 / 8 / 8 |

Scores estimate the investigation method, not cryptographic security or launch
readiness. Code estimates exclude downloaded external vectors and dependencies.

## Acceptance

1. Pin source and independent reference revisions; retain commands and results.
2. Exercise normal signing and verification with public disposable test keys;
   validate exact message/context/key bindings through independent implementations.
3. Separate standard vectors, Qaspa production-code tests, retained native trace
   replay and actual node/network qualification. Never substitute one for another.
4. Report unsupported vector profiles, unavailable executions and remaining
   assumptions explicitly. A passing functional test is not a side-channel audit
   or a proof of post-quantum state authentication.
5. Review the final evidence independently and preserve a bounded recommendation
   under the existing D03–D05/D19 decisions.

## Execution record

### Decision-facing result

**Keep ML-DSA-44 and the current MuHash baseline.** The new evidence strengthens
functional confidence in the exact payment implementation; it does not establish
constant-time behavior, a qualified entropy source, or post-quantum state security.
There is no demonstrated functional mismatch in the executed checks that would
justify changing the signature family. The accumulator comparison remains open:
two previously implicit assumptions in its state-size argument are now explicit.

| Question | New finding | Consequence |
|---|---|---|
| Does Qaspa only verify its own implementation's signatures? | The unchanged production crate accepts independent Python and OpenSSL signatures; both independent implementations accept fresh Qaspa signatures. | The examined payment cases now have an independent interoperability oracle. |
| Does the pinned ML-DSA implementation agree with official vectors? | 70 selected ML-DSA-44 NIST cases pass locally: 25 key generation, 30 exact signature generation and 15 verification cases. | Stronger functional evidence for the selected API profile; not an ACVP certificate or all-profile coverage. |
| Does signing handle entropy failure explicitly? | Six existing Linux x86_64 payment tests pass against unchanged production source, including partial-write RNG failure. | The tested failures remain closed; this does not measure physical entropy quality or prove memory erasure. |
| Does independent MuHash composition agree with retained evidence? | C/Python element composition, Rust known answers and 60 retained native roots agree. | Implementation/arithmetic evidence is retained; the old traces do not exercise native Stage B script version 1. |
| Is the earlier supply-derived UTXO ceiling proved? | The existing emission fixture explicitly computes a nominal table-slot sum. The cumulative issuance-to-DAA proof was not supplied. | Keep the numerical substitution conditional; do not present it as an established consensus-wide upper bound. |
| Can a bound on historical states automatically constrain all snapshot openings? | The importer does not replay each record's historical provenance. | A separate admissible-state argument is required before applying that bound to the whole state-authentication question. |

### ML-DSA: three implementations, distinct evidence layers

The production implementation is `kaspa-mldsa` with the repository's locked
RustCrypto `ml-dsa = 0.1.2`, features `alloc`, `rand_core`, `zeroize`. It was
compiled as an actual path dependency; there is no copied crypto implementation,
replacement `PaymentKey`, or mock verifier. The small external harness avoids
building unrelated workspace packages. Its dependency versions/checksums and
source hashes are recorded in the native receipt.

Independent references are [dilithium-py at `9a462683`](https://github.com/GiacomoPope/dilithium-py/tree/9a462683e14f00bfde14e7c885569b52253cabc8)
and OpenSSL 4.0.1 through `cryptography 50.0.0`. The Python implementation is
educational and nonconstant-time; only public disposable fixture seeds are used.
It is not added as a production dependency or proposed as a production signer.

| Executed check | Observed result | Exact boundary |
|---|---|---|
| Existing Qaspa canonical corpus | Six keys independently rederived; all 16 signatures accepted by each reference; 64 message/key/context controls rejected by each reference | Five transaction shapes; canonical byte/resource checker also passed. |
| Independent fixture → production verifier | 3 Python + 3 OpenSSL signatures accepted, with matching public-key derivation | Fixed `Qaspa/PQPayment/v1` context; empty primitive message, canonical one-input payment, and 4,096-byte binary primitive message. The empty/long messages are not valid transaction claims. |
| Fresh production signer → references | 3 fresh OS-hedged Qaspa signatures accepted by both Python and OpenSSL | Actual `PaymentKey::sign`, unchanged production context and entropy path. |
| Native NIST key generation | 25/25 public-key derivations match | Through actual `PaymentKey::from_seed`; production does not export the expanded private key. Python independently matches both official public and expanded private key bytes. |
| Native NIST signature generation | 15/15 deterministic + 15/15 prescribed-randomness signatures match byte for byte | Direct public APIs of the exact locked RustCrypto dependency, with NIST contexts. Test-only prescribed randomness is never installed in production. |
| Native NIST signature verification | 15/15 expected outcomes, including 12 expected rejections | Direct public RustCrypto API and the two independent references; external pure ML-DSA-44. |
| Existing Rust corpus target | 3/3 tests pass, including the new independent-fixture regression | Existing `pq_payment_corpus` target, no new workflow or required check. |
| Existing payment unit tests | 6/6 Linux x86_64 tests pass | Other library tests were filtered; the unsupported-platform test is not applicable on this platform. No all-platform claim. |

NIST inputs are pinned to [ACVP-Server `c719d09b`](https://github.com/usnistgov/ACVP-Server/tree/c719d09ba78c58c8a2083f0967c23fafb2e088bc/gen-val/json-files):
`ML-DSA-keyGen-FIPS204`, `ML-DSA-sigGen-FIPS204-tr1`, and
`ML-DSA-sigVer-FIPS204`, each with `prompt.json` and `expectedResults.json`.
All six SHA-256 digests are retained and checked by the independent driver.
The selected groups are 1; 1 and 25; and 1, respectively. Other parameter sets,
prehash/internal/external-mu and expanded-key signing profiles were not exercised.
The local sample-vector run is not an invocation of the ACVP certification service.

The [current ACVP specification §6.2.2](https://pages.nist.gov/ACVP/draft-celi-acvp-ml-dsa.html#name-requirements-not-covered)
explicitly excludes zeroization, DRBG strength and incorrect-length inputs from
its coverage. Those properties cannot be inferred from these vector passes.
Existing Qaspa tests provide bounded functional length/RNG checks; neither those
tests nor a `ZeroizeOnDrop` type assertion establishes complete secret-memory or
side-channel assurance.

### Standards and implementation review

The [NIST FAQ, 16 June 2026 clarification](https://csrc.nist.gov/projects/post-quantum-cryptography/faqs)
allows seed-based key storage/interfaces when results agree with the standard's
corresponding procedures. The tested seed-only Qaspa approach therefore does not
need an expanded-key import feature merely to enlarge the test surface.

The specific [signing-loop correction discussed with NIST](https://groups.google.com/a/list.nist.gov/g/pqc-forum/c/BF7a9So7-1Y/m/uKFsXZx6BAAJ)
changes the cited minimum attempt cap from 814 to 821 under that statistical
model. The pinned [RustCrypto `signing_nonces` source](https://github.com/RustCrypto/signatures/blob/25e6bf946725ace2af69b15874c29131acc7db60/ml-dsa/src/signing.rs)
permits 16,384 ML-DSA-44 attempts, so this particular lower-cap discrepancy was
not found. This is a source check, not measured worst-case signing latency or a
proof of side-channel resistance. The complete official errata workbook was not
retrieved in this investigation; do not claim all errata were exhaustively closed.

The three previously reviewed maintenance advisories have fixes before 0.1.2.
The pinned [crate README](https://github.com/RustCrypto/signatures/blob/25e6bf946725ace2af69b15874c29131acc7db60/ml-dsa/README.md)
still disclaims an independent audit. No historical exploit or secret-extraction
experiment was needed to establish those version boundaries. Wycheproof's
current corpus was inspected for coverage, but was not executed in this increment;
the NIST counts above must not be advertised as Wycheproof coverage.

### MuHash: new functional evidence and corrected assumptions

The independent checker uses Python arithmetic plus libsodium 1.0.18's C
BLAKE2b/ChaCha20 implementations. It compares the actual encoding/hash composition
with Rust source known answers and replays the two retained native archives.

| Executed check | Result |
|---|---:|
| Rust singleton/cumulative known-answer pairs | 3/3 |
| Additional retained empty/add-remove vectors | 2/2 |
| Independent C/Python element compositions | 227/227 |
| Independent C/Python finalizations | 30/30 |
| Synthetic field roundtrips | 128/128, including 64 version-1 / 32-byte script shapes |
| Partition/combine layouts; permutations | 5; 8 |
| Exact removals back to the empty accumulator | 128 |
| Sample sensitivity to serialized fields | All 7 examined fields |
| Retained native block/virtual roots | 60/60 across two archives |

The two native archives contain 46 and 42 unique records respectively, **all
script version 0 with script lengths 0 or 1**, and explicitly skip PoW. The new
version-1-shaped synthetic records validate serialization/hash composition, not
native consensus acceptance. This distinction is now retained in machine-readable
results instead of assuming that all native MuHash evidence exercises Stage B.

For a canonical UTXO set reached through valid history, the elementary bound is

\[
N \le S_{\mathrm{live}}/a_{\min},\qquad
S_{\mathrm{live}}=\sum_{u\in U}u.\mathrm{amount}.
\]

The common transaction-isolation path rejects zero-value outputs, so one sompi
is the source-backed positive minimum for that claim. `MAX_SOMPI` limits a
transaction's amount; it is not a separately enforced global circulating-supply
bound. The existing [pq-devnet emission reference](../../../testing/fixtures/pq_emission_reference.py)
computes 2,061,644,244,967,998,000 sompi for its always-active 10-BPS profile and
labels it nominal table-slot arithmetic. Separately, the
[Mainnet schedule cross-check](UTXO_MUHASH_POSTQUANTUM_OPENING_RESEARCH_2026-12-08.md#emission-arithmetic-cross-check)
computes 2,837,624,244,542,025,200 sompi including its pre-deflationary phase and
1-to-10-BPS transition. Neither sum establishes accepted/spendable DAG supply.

Two further implications remain unproved in the research package:

1. **Cumulative issuance:** the nominal schedule sum bounds live accepted value
   under the actual DAA progression, accepted blue/red rewards, fees, omitted
   rewards, initial state and every issuance path. Freezing D07 parameters alone
   does not supply this proof. This is a proof gap, not a demonstrated overissuance
   finding.
2. **Admissible snapshots:** a bound for historically valid states also applies
   to the complete class of alternate openings admitted by the actual snapshot
   verifier. Root checking does not independently replay each record's history;
   historical provenance must not be assumed where it is not enforced.

Consequently, the prior `2^61.30` substitution, `2^97.35` idealized query estimate
and 10.53-bit LtHash support comparison remain **conditional arithmetic**. They
are neither proved security levels nor unconditional exclusions of every opening
admitted by the verifier. Six existing research documents are narrowed accordingly.

The source manifest maps the relevant isolation/conservation checks, DAA,
coinbase and UTXO-state processing to file and blob hashes. The concrete map from
a 256-bit seed through ChaCha expansion also differs from an ideal uniform
group-element oracle. Nonzero/unit-image assumptions and modulus certification
need explicit treatment in a cryptographic review; nonzero samples do not prove
those properties for the entire image. No collision, forged state, or practical
compromise is demonstrated by this work.

### Existing node qualification

The existing PQ Core workflow includes the ordinary two-node relay/spend and
three-node relay/reopen tests in
[`pq_payment_tests.rs`](../../../testing/integration/src/pq_payment_tests.rs).
Those two tests solve the controlled kHeavyHash target with PoW enabled, use
gRPC/mempool/ordinary block admission and compare accepted payment UTXOs. Its
separate pruning test uses shortened depths and skipped PoW; it has a narrower
claim. This investigation does not add a parallel node harness or modify the
Wallet/Services H3/H4/H5 workstream.

Final-PR workflow results and the exact tested commit must be recorded in the PR
validation record before merge. Local primitive/conformance results above do not stand in for
an unexecuted node workflow, a public deployment, sustained 10-BPS load, or
independent cryptographic review.

## Reproduction and retained evidence

1. Use the pinned Qaspa source and independent Python revision above. Download
   the six NIST JSON inputs from the pinned commit, preserving their suite
   directories; the driver checks their SHA-256 values. Keep them outside the
   repository; no production dependency or vendored cryptographic implementation
   is introduced.
2. Instantiate the two `mldsa_*manifest.toml.example` templates in separate
   scratch directories, replacing `@REPO_ROOT@` with the absolute checkout path.
   Start from the repository `Cargo.lock`, record the pruned external lock and
   confirm that retained registry versions/checksums match. Use the commands in
   the native receipt; run subsequent compilation with `--locked --offline`.
3. Run the production interoperability harness, existing corpus test and selected
   payment unit tests. Preserve fresh Rust output separately if reproducing; its
   randomized signature bytes will differ from the retained output, while cross-
   verification must still pass.
4. Run the independent checks without Python `-O`:

```sh
python3 -B docs/product/research/fixtures/mldsa_independent_checks.py \
  --reference /path/to/pinned/dilithium-py \
  --nist /path/to/pinned/nist-json \
  --rust-output /path/to/fresh-rust-output.json
python3 -B docs/product/research/fixtures/rq01_assurance_checks.py
```

| Artifact | Purpose |
|---|---|
| [ML-DSA driver](fixtures/mldsa_independent_checks.py), [result](fixtures/mldsa_independent_results_2026-12-09.json) | Independent implementation and pinned official-vector checks |
| [Independent public fixture](fixtures/mldsa_payment_independent_v1.json), [Rust output](fixtures/mldsa_payment_rust_output_v1.json) | Frozen bidirectional interoperability evidence |
| [Production harness](fixtures/mldsa_payment_harness.rs), [NIST harness](fixtures/mldsa_nist_harness.rs) | Executed native test code, with actual crate/dependency APIs |
| [Native manifest](fixtures/mldsa_native_manifest.toml.example), [unit manifest](fixtures/mldsa_unit_manifest.toml.example) | Reproducible isolated build setup; not production workspace packages |
| [Native execution receipt](fixtures/mldsa_native_receipt_2026-12-09.md), [native results](fixtures/mldsa_native_nist_results_2026-12-09.json) | Exact commands, production/dependency hashes, 70 NIST verdicts and existing test results |
| [MuHash checker](fixtures/rq01_assurance_checks.py), [result](fixtures/rq01_assurance_results_2026-12-09.json) | Bounded independent composition/encoding and retained native replay |

## Remaining decision evidence

Keep the selected ML-DSA-44 implementation while preserving the new regression.
Seek a review of its exact compiled target, side-channel properties, RNG and
secret lifecycle before strengthening production assurance claims. Functional
interoperability is now supported by three implementation families and official
vectors; it does not remove that remaining review scope.

Keep MuHash provisionally and use the same acceptance/security claim when
comparing any replacement. The next useful D19 result is a reviewable proof or
explicitly bounded claim covering cumulative state limits, actual snapshot
acceptance and the concrete element map. More finite algebra examples cannot
settle those questions, and the present evidence does not establish LtHash or
hash-queue as a safer production replacement.
