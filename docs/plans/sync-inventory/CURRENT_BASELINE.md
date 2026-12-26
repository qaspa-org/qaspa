# CURRENT_BASELINE — verified source baseline 625f

Full Git objects were compared. The canonical ledger was updated to 397 = 172 upstream  + 225 Qaspa-side rows; previous source decisions are preserved, new SHAs received their own disposition/evidence. This report pins master 625f after PR #22/#24 and does not promise to follow a future branch automatically. Runtime qualification is tracked separately.

## 1. Previous and current source snapshots

| Purpose | Exact revision |
|---|---|
| Previous Qaspa snapshot, 200 Qaspa-side rows | `66aef64f3830a4b5bdc5431bdf27c54f59c43fca` |
| Unchanged upstream snapshot, 172 upstream rows | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` |
| Common ancestor | `3be6630fea6eccc87c906b632f3cd1ec2152907a` |
| Verified current master after PR #22 and PR #24 | `625fba6976268fe26ec49806ab3f97ab8fdecd85` |
| Tree of the current master | `600cf4d3a9adb2f02117d52c6f7a4109524f218a` |
| Historical PR #18 handoff source before refresh625f | `1fd161c01d70be2cef1743e03d4888be93dbd142` |

Historically 369 = 172 upstream  + 197 Qaspa, then 372 = 172 + 200 at 66aef64f.
This refresh adds 25 Qaspa commits with the previous upstream decisions unchanged:
**11 PORT / 44 ADAPT / 23 REJECT / 94 DEFER**. The full current delta contains
669 upstream paths, 2495 Qaspa paths and 141 overlaps. One overlap blob changed
(daemon test), its source evidence was updated; all 8 one-sided bindings are preserved.
The zero unreviewed count of the new inventory applies to these pins, not to future commits.

## 2. Exact size and preservation of the production tree

Commands: `git rev-list --reverse --topo-order BASE..TIP`, `git diff --no-renames --numstat BASE TIP`, a full `git ls-tree -r -z` of both endpoints. Neither the Compare API nor limited output of the first 300 files was used here.

| Metric | Value |
|---|---|
| New unique commits, each SHA counted once | 25 |
| Of them, merge commits | 4 |
| First-parent master merges | PR #22 `32994f08`, PR #24 `625fba69` |
| Endpoint paths | 24: 20 added, 4 modified, 0 deleted |
| Endpoint additions / deletions / net | +5636 / -19 / +5617 |
| Markdown documentation | 22 paths, +5593 / -4 |
| Rust test source | 2 paths, +43 / -15 |
| Production source / manifests / lockfiles / build / workflows | 0 changed paths |
| Full-tree entries frozen → current | 3459 → 3479 |
| Existing entries with identical mode/type/blob | 3455 |

The claim about production is based on comparing every tree entry. The only differing non-Markdown paths are `crypto/txscript/tests/mldsa_transactions_e2e.rs` and `testing/integration/src/daemon_integration_tests.rs`. The first is in a Cargo integration-test directory; the second is included in `testing/integration/src/lib.rs` under `#[cfg(test)]`. All other existing non-Markdown paths keep their mode/type/blob, and there are no new non-Markdown paths. This is a source-preservation proof; it does not imply that a runtime E2E was executed.

The sum of the first-parent path inventories of all 25 commits contains 25 distinct paths: `services/README.md` appears in addition. It is imported in `2a0cf5ee` from the second parent and was already present in the frozen baseline; the endpoint diff of this file is empty. Summing merge diffstats would count the same changes twice.

## 3. Ancestry and merge provenance

`merge-base(66aef64f3830a4b5bdc5431bdf27c54f59c43fca, 625fba6976268fe26ec49806ab3f97ab8fdecd85) = 66aef64f3830a4b5bdc5431bdf27c54f59c43fca`. All 25 new SHAs are absent from the history of the pinned upstream; we account for them as a separate Qaspa intake.

| Merge | Parents in Git order | Verified result |
|---|---|
| `2a0cf5ee` | `6184f024` + frozen `66aef64f` | Its own combined delta in the ML-DSA test. Restores the strict frozen fixture and fixes newline/formatting. |
| `32994f08` (PR #22) | `66aef64f` + `7c0d07bb` | The full tree equals the second parent; combined diff is empty. |
| `c6320d37` | product head `5cd269ba` + test head `7c0d07bb` | Its own combined delta in 11 Markdown paths; imports the two already counted test changes. |
| `625fba69` (PR #24) | `32994f08` + `c6320d37` | The full tree equals the second parent; combined diff is empty. |

PR #24 already includes PR #22 via `c6320d37`; this is not a second set of test fixes. The intermediate `6184f024` did weaken the fixture, but the final master does not keep that weakening: the endpoint test diff is listed separately and contains only the restoration of the fee declaration and formatting.

## 4. What has already changed relative to the old execution map

### 4.1. Upstream 530402be: the readiness barrier is already there, the whole patch is not closed

Upstream: [`530402be4824a50d2f5914af96246df27f207121`](https://github.com/kaspanet/rusty-kaspa/commit/530402be4824a50d2f5914af96246df27f207121), `stabilize daemon utxo propagation notifications (#1003)`.
Current intake: [`7c0d07bb301b9b95466b254790be9418b79414c7`](https://github.com/qaspa-org/qaspa/commit/7c0d07bb301b9b95466b254790be9418b79414c7), `test: await initial notification delivery`.

In the current `daemon_utxos_propagation_test`, clients and subscriptions are created before maturity mining. For each client the test waits for the last initial BlockAdded and the expected VirtualDaaScoreChanged. The main readiness barrier is present; porting it again as a whole is not needed.

But a comparison of all three upstream paths shows the remaining differences:

| Contract | Upstream 530402be | Current master 625fba69 |
|---|---|
| Waiting for the warmup notification | `wait_for_notification`, timeout per next event | Inline loops, one shared 10-second timeout for both streams of each client |
| Draining before each `mine_block` | BlockAdded + VirtualDaaScoreChanged | BlockAdded only (`common/utils.rs`, lines 350–351) |
| Draining right after the warmup barrier | Both streams explicitly drained | No explicit draining of both streams at this point |
| UTXO subscription | After maturity mining | Before maturity mining |

In the current test the UTXO and DAA streams are drained later, after `EXTRA_BLOCKS` (lines 307–309). So it is wrong to say there is no draining at all. A separate reusable helper is not in itself required: what matters is to align the behaviour of timeout, freshness and subscription timing. This intake does not prove a new runtime failure.

**Action: keep the partial equivalent and qualify the remainder.** Keep the already ported readiness barrier; assess the remainder of the upstream patch separately. Gate: an explicitly chosen freshness/timeout/subscription contract, then a repeatable run of the existing daemon UTXO notification test on the actual integration tree. Do not mark the whole canonical PORT as DONE based only on a matching goal/subject. The canonical ledger and execution map now account for partial equivalence; a historical reference to PR #20 does not mean the whole patch is present in master.

The paths of all 11 canonical PORT commits were compared. Only 530402be intersects the new endpoint delta. For the other ten this intake provides no new evidence of implementation; it does not cancel the already known functionality of the frozen baseline. The full 11-row intersection is preserved in the proof.

### 4.2. ML-DSA fixture: the compile/format repair is already present

Final fixture blob: `e5d20183df6406bd045dc04975f2879e56430bb9`. It matches the same path in the PR #18 source `1fd161c01d70be2cef1743e03d4888be93dbd142` and the PR #23 source `5042da0801103d57ec78c2809a6f781d53f27ace`.

On the frozen baseline a literal `\n` left the existing `let fee = 100_000u64;` inside a comment. `2a0cf5ee` replaces it with a real newline and performs two rustfmt wraps. Comparing the endpoints confirms that the devnet setup, the connectivity assertion, the mempool propagation check and the seed/peer recipient UTXO assertions are preserved. The intermediate revert `6184f024` does not need to be reproduced.

**Action: keep the fixed fixture, no repeat patch is needed.** This is an already present compilation and formatting fix. `test_mldsa_transaction_creation_and_mining` remains `#[ignore]` (lines 388–390); neither source equality nor this intake proves that the ignored multi-node E2E was executed.

### 4.3. Product documentation: take the final contracts into account

20 new product Markdown files and two modified README/strategy documents become part of the current source state. Their content describes the plan and acceptance contracts; the number of added lines is not the amount of runtime already implemented. For the execution guide, use the final documents at `625fba69`, not intermediate revisions of individual commits. The final product scope, protocol, wallet/mining/services and compatibility contracts were cross-checked against the handoff by specialised source reviews. For large intermediate docs bundles the ledger states bounded document-family/provenance coverage; a full line review of all 5593 added Markdown lines and an independent cryptographic qualification are not claimed.

## 5. All 25 new commits

Full parents, canonical decision, source method, detailed disposition and evidence
are in the [commit ledger](./commit-review-ledger.tsv). This is navigation over the new
delta; intermediate revisions of the product plan are not ported again.

| SHA | Subject | First-parent paths |
|---|---|---:|
| [`6184f024fd014e2b45fcc0f1b9e3ff886ed28eb1`](https://github.com/qaspa-org/qaspa/commit/6184f024fd014e2b45fcc0f1b9e3ff886ed28eb1) | revert: restore ML-DSA E2E test pending owner review | 1 |
| [`2a0cf5ee0dddb840342e9ee2c5fb69f4a97f7675`](https://github.com/qaspa-org/qaspa/commit/2a0cf5ee0dddb840342e9ee2c5fb69f4a97f7675) | fix: repair ML-DSA E2E fee declaration | 3 |
| [`7c0d07bb301b9b95466b254790be9418b79414c7`](https://github.com/qaspa-org/qaspa/commit/7c0d07bb301b9b95466b254790be9418b79414c7) | test: await initial notification delivery | 1 |
| [`32994f0873dbd71417d7c377b36c1d9d23b1b8a7`](https://github.com/qaspa-org/qaspa/commit/32994f0873dbd71417d7c377b36c1d9d23b1b8a7) | Merge pull request #22: repair test compilation and notification readiness | 2 |
| [`18cacf6913b6d35740154fc8e2d7bbca6905d71a`](https://github.com/qaspa-org/qaspa/commit/18cacf6913b6d35740154fc8e2d7bbca6905d71a) | docs(product): define Qaspa Genesis MVP scope and roadmap | 1 |
| [`82d49bbde155ca49fa12c3055ab397cfdf820a88`](https://github.com/qaspa-org/qaspa/commit/82d49bbde155ca49fa12c3055ab397cfdf820a88) | docs(product): specify Qaspa MVP E2E acceptance gates | 1 |
| [`2712b7a7cbcfece548e5773827462b67cc33e130`](https://github.com/qaspa-org/qaspa/commit/2712b7a7cbcfece548e5773827462b67cc33e130) | docs(product): score unresolved Qaspa Genesis decisions | 1 |
| [`7b43a3658e350bb8d0ba40898b124c46f149299f`](https://github.com/qaspa-org/qaspa/commit/7b43a3658e350bb8d0ba40898b124c46f149299f) | docs(product): map Qaspa MVP requirements to current evidence | 1 |
| [`6cedd640e657951ae5f5cc46c70c22ae859716a5`](https://github.com/qaspa-org/qaspa/commit/6cedd640e657951ae5f5cc46c70c22ae859716a5) | docs(product): link canonical Qaspa MVP plan | 1 |
| [`58750fcda379ee9c3ebb9ccc9889c38657c3535e`](https://github.com/qaspa-org/qaspa/commit/58750fcda379ee9c3ebb9ccc9889c38657c3535e) | docs(privacy): mark legacy strategy as non-normative for Genesis v1 | 1 |
| [`745890033bf7b021c12540695cdb95c636abc71b`](https://github.com/qaspa-org/qaspa/commit/745890033bf7b021c12540695cdb95c636abc71b) | docs(product): keep PR status snapshot accurate | 1 |
| [`dbeb70f67f4061b471e1027d78f38d42521e1ec4`](https://github.com/qaspa-org/qaspa/commit/dbeb70f67f4061b471e1027d78f38d42521e1ec4) | docs(product): cover critical Genesis opcode, mempool and RNG decisions | 1 |
| [`8a8e248370bf5db7d8210923ad5f644cfa46865d`](https://github.com/qaspa-org/qaspa/commit/8a8e248370bf5db7d8210923ad5f644cfa46865d) | docs(product): resolve invoice discovery spec mismatch as explicit owner decision | 1 |
| [`642a913e3864090e99a36e4faf28b7f970540f3f`](https://github.com/qaspa-org/qaspa/commit/642a913e3864090e99a36e4faf28b7f970540f3f) | docs(product): record conflicting PQ invoice discovery proposals | 1 |
| [`54017abca17f8641b9dd49f31edaff747febe299`](https://github.com/qaspa-org/qaspa/commit/54017abca17f8641b9dd49f31edaff747febe299) | docs(product): tighten Genesis acceptance around invoice and funding paths | 1 |
| [`8227c4181dd5808430f064f5afc0001ba3a6d3e4`](https://github.com/qaspa-org/qaspa/commit/8227c4181dd5808430f064f5afc0001ba3a6d3e4) | docs(product): stage transparent PQ launch before receiver privacy | 6 |
| [`9d9ba8a19fdf90a2ad78a56f7de864ae5dde0afa`](https://github.com/qaspa-org/qaspa/commit/9d9ba8a19fdf90a2ad78a56f7de864ae5dde0afa) | docs(product): detail PQ delivery phases and compatible privacy upgrade | 15 |
| [`46c0c2b69d30b52dc9f604c33798a05a33b98aa8`](https://github.com/qaspa-org/qaspa/commit/46c0c2b69d30b52dc9f604c33798a05a33b98aa8) | docs(product): deepen critical flows and parallel execution handoffs | 15 |
| [`f1d697e35eeabb335fa9974e49d83cc30875783d`](https://github.com/qaspa-org/qaspa/commit/f1d697e35eeabb335fa9974e49d83cc30875783d) | docs(product): deepen protocol, recovery and accounting contracts | 18 |
| [`199f081fb12c0006e56ddda0934a77dce2ce22df`](https://github.com/qaspa-org/qaspa/commit/199f081fb12c0006e56ddda0934a77dce2ce22df) | docs(product): clarify full B scope and defer A compatibility proof | 1 |
| [`9dd986f21473c10f0eef9542b7a0afa518c18393`](https://github.com/qaspa-org/qaspa/commit/9dd986f21473c10f0eef9542b7a0afa518c18393) | docs(product): reconcile cross-document contradictions and traceability | 11 |
| [`6e0a93c94c9ea9ca3ad273493fde915af6f6f1a5`](https://github.com/qaspa-org/qaspa/commit/6e0a93c94c9ea9ca3ad273493fde915af6f6f1a5) | docs(product): close wallet recovery and indexer concurrency holes | 4 |
| [`5cd269ba15b8e30249ec0bbe8abba92bf556dca6`](https://github.com/qaspa-org/qaspa/commit/5cd269ba15b8e30249ec0bbe8abba92bf556dca6) | docs(product): record launch-blocking decisions found in planning review | 6 |
| [`c6320d378ba8a82c0c626369830cd526d78ce99d`](https://github.com/qaspa-org/qaspa/commit/c6320d378ba8a82c0c626369830cd526d78ce99d) | docs(product): integrate reviewed plan corrections | 13 |
| [`625fba6976268fe26ec49806ab3f97ab8fdecd85`](https://github.com/qaspa-org/qaspa/commit/625fba6976268fe26ec49806ab3f97ab8fdecd85) | Merge pull request #24: reviewed staged PQ delivery plan | 22 |

## 6. All 24 endpoint paths

The numbers were obtained with `--no-renames`; `A`/`M` is the endpoint status. The canonical qaspa-changed-paths.tsv links common base 3be → current 625f. The table here shows the separate endpoint delta 66aef64f → 625fba69; its old/new blob IDs and numstat are reproduced by the Git commands of §8.

| Status | Path | + | − |
|---|---|---:|---:|
| M | `README.md` | 5 | 3 |
| M | `crypto/txscript/tests/mldsa_transactions_e2e.rs` | 6 | 7 |
| M | `docs/PRIVACY_AND_QUANTUM_STRATEGY.md` | 5 | 1 |
| A | `docs/product/DECISION_REGISTER.md` | 358 | 0 |
| A | `docs/product/IMPLEMENTATION_MATRIX.md` | 87 | 0 |
| A | `docs/product/MVP_ACCEPTANCE.md` | 261 | 0 |
| A | `docs/product/OPEN_DECISIONS.md` | 249 | 0 |
| A | `docs/product/QASPA_MVP.md` | 207 | 0 |
| A | `docs/product/QUALIFICATION_PLAN.md` | 264 | 0 |
| A | `docs/product/README.md` | 166 | 0 |
| A | `docs/product/RISK_REGISTER.md` | 161 | 0 |
| A | `docs/product/TEAM_EXECUTION.md` | 149 | 0 |
| A | `docs/product/UPGRADE_COMPATIBILITY.md` | 343 | 0 |
| A | `docs/product/details/CHAIN_ACCOUNTING.md` | 597 | 0 |
| A | `docs/product/details/COMPOSED_FAILURES.md` | 305 | 0 |
| A | `docs/product/details/DELIVERY_HANDOFFS.md` | 247 | 0 |
| A | `docs/product/details/PROTOCOL_BOUNDARIES.md` | 350 | 0 |
| A | `docs/product/details/WALLET_RECOVERY.md` | 316 | 0 |
| A | `docs/product/phases/PHASE_0_PROTOCOL_FREEZE.md` | 370 | 0 |
| A | `docs/product/phases/PHASE_1_PQ_WALLET.md` | 305 | 0 |
| A | `docs/product/phases/PHASE_2_MINING_NETWORK.md` | 263 | 0 |
| A | `docs/product/phases/PHASE_3_SERVICES_RELEASE.md` | 297 | 0 |
| A | `docs/product/phases/PHASE_4_PRIVATE_RECEIVE.md` | 288 | 0 |
| M | `testing/integration/src/daemon_integration_tests.rs` | 37 | 8 |

## 7. Applying this to the handoff

1. Use the canonical 397-row ledger and [START_HERE](./START_HERE.md), linked
   to the accepted [product plan](../../product/README.md). Do not re-audit old unchanged SHAs.
2. Check the actual Git parents/tree: connector metadata earlier showed base 66
   for an already created PR merge with 625f. The documentation HEAD is not a runtime pin.
3. The ML-DSA newline/format repair is already present; do not port the intermediate revert.
   For 530402be, keep the readiness and close the remaining freshness/timeout/subscription contract.
4. Source preservation does not mean that the ignored ML-DSA E2E, ASIC/services
   qualification or production readiness were achieved. Exact-source CI is tracked separately.
5. The historical PR18 source 1fd checked 372-row inputs. The new 397-row snapshot
   requires its own exact-head CI/artifact qualification; its source SHA,
   results and digest are recorded in [PR #18](https://github.com/qaspa-org/qaspa/pull/18).
   The historical 1fd result does not replace checking the new snapshot.
6. [PR #23](https://github.com/qaspa-org/qaspa/pull/23) was updated by a normal merge
   5042da08  + 625fba69 → 153e6d920c9480cd6922cb526f1b5f68627626e1;
   tree c9e8dc66e434e9d34e9a65218c1e55d55c29a801. Against the current master
   the diff contains only Cargo.toml/Cargo.lock/focused workflow (+102/−2).
   Production and tests are byte-identical to master; the new qualification uses its own 4 CI runs.

## 8. Reproducing the source evidence

Use the full Git history and these exact refs (old = 66aef64f..., current = 625fba69...):

~~~bash
git merge-base 66aef64f3830a4b5bdc5431bdf27c54f59c43fca 625fba6976268fe26ec49806ab3f97ab8fdecd85
git rev-list --reverse --topo-order 66aef64f3830a4b5bdc5431bdf27c54f59c43fca..625fba6976268fe26ec49806ab3f97ab8fdecd85
git diff --no-renames --numstat 66aef64f3830a4b5bdc5431bdf27c54f59c43fca 625fba6976268fe26ec49806ab3f97ab8fdecd85
git ls-tree -r 66aef64f3830a4b5bdc5431bdf27c54f59c43fca
git ls-tree -r 625fba6976268fe26ec49806ab3f97ab8fdecd85
~~~

All entries were compared by path+mode/type/blob without the Compare limit
to the first files. Parents and full merge trees were checked; the source method/coverage
for each new commit is recorded in the ledger. The inventory command from START_HERE
reproduces membership/path/overlap. This report describes source inspection,
and the runtime tests that were executed have separate source/CI links.

### Source references

- [Current notification test](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/daemon_integration_tests.rs).
- [Current mine_block helper](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/common/utils.rs).
- [Current ListeningClient](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/common/client.rs).
- [cfg(test) module gate](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/lib.rs).
- [Current ML-DSA fixture](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/crypto/txscript/tests/mldsa_transactions_e2e.rs).
