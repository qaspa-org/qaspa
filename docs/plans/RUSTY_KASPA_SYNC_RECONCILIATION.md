# Reconciliation addendum — Rusty Kaspa sync plan and Genesis v1 PQ receive proposal

**Current audit and trial evidence:** [Migration ledger qualification](./sync-inventory/VALIDATION.md) and the current machine-readable ledger supersede historical row counts, review-depth totals and CI snapshots in this chronological addendum. Earlier queued/failed runs remain historical evidence, not the current qualification status. The full migration and paused PR #20 intake retain their separate gates.

**Current product authority:** the owner-accepted [product plan](../product/README.md) and [D01–D19 decision register](../product/DECISION_REGISTER.md), integrated in master `625fba6976268fe26ec49806ab3f97ab8fdecd85`, supersede older proposed release scope and unresolved-direction statements below. The current [implementation entry](./sync-inventory/START_HERE.md) and [DEC crosswalk](./sync-inventory/DECISIONS.md) distinguish accepted full B → compatible invoice A from remaining exact protocol/measurement/launch closures. Historical PR #19 candidate bytes are not a frozen protocol contract.

**Status:** source and planning reconciliation. This addendum itself does not implement or qualify protocol behavior. Accepted product direction is recorded in the canonical product plan; runtime, independent review and public-release gates remain separate.

**Parent plan:** [RUSTY_KASPA_FULL_SYNC_PLAN.md](./RUSTY_KASPA_FULL_SYNC_PLAN.md)\
**Related design proposal:** [PR #19 — Genesis v1 PQ one-time receive invoices](https://github.com/qaspa-org/qaspa/pull/19)\
**Related audit:** [PR #16 — Qaspa MVP, post-quantum security and launch audit](https://github.com/qaspa-org/qaspa/pull/16)\
**Baseline at reconciliation:** Qaspa master `d32b0316c63b20b87f9bd3341f498c777317cc72`; Rusty Kaspa master `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`; sync-plan HEAD at time of review `084be66c12e159b7c6d8226b962198a2a66e9ea9`; PR #19 HEAD `016a582221f1162714abb23f4a0efa8365a4bdd1`.

## 1. Why this addendum exists

The main sync plan and PR #19 answer related but different questions:

- The main plan governs safe technical synchronization of the Qaspa fork with Rusty Kaspa.
- PR #16 records current MVP/security blockers and launch qualification requirements.
- PR #19 proposes a compact post-quantum one-time receive invoice design and contains a test-only VM proof of concept.

The proposal in PR #19 materially refines the earlier assumption that a PQ payment necessarily needs a direct ML-DSA public-key output script. A 32-byte public-key commitment and a 37-byte output script may avoid placing the full public key in the output. That is a promising design candidate, **not yet a qualified end-to-end payment path**.

These documents must be read together, but their status must not be conflated. A Draft design proposal does not silently amend consensus, authorize a Genesis choice, or establish implementation correctness.

## 2. Reconciled technical facts and non-equivalences

### 2.1 Direct ML-DSA output vs key-hash invoice output

Keep the two formats distinct in every estimate and test:

- Existing direct ML-DSA public-key output path: the public key is carried in the output script; PR #16/18 identify an approximately 1,316-byte public-key script and the current 150-byte coinbase miner-script bound as incompatible.
- PR #19 candidate: a 32-byte BLAKE2b-256 commitment to a canonical ML-DSA public key in a proposed address version and a 37-byte output script; the public key is revealed in the spending witness.
- PR #19 reports a 3,739-byte canonical scriptSig/witness payload for the candidate spend, against a current 2,500-byte standard mempool scriptSig cap. Its proposed 4,000-byte standard cap is a candidate requiring consensus/mempool policy review and boundary/DoS tests; it is not an accepted parameter.
- The approximately 2,420-byte ML-DSA signature component cited in the main plan is not interchangeable with the complete 3,739-byte spending scriptSig. Keep signature bytes, public-key bytes, pushdata framing, scriptSig length, transaction serialized size, and mass as separate measured quantities.

**Required reconciliation:** do not treat the 37-byte output as solving the coinbase issue until a real miner/coinbase construction path creates that output, the node accepts it, the reward matures, the wallet discovers it, and the owner can spend it. The compact output may remove the oversized-output-script problem, but does not by itself solve witness relay, mass, wallet signing, coinbase construction, or consensus policy.

### 2.2 Mempool relay and resource accounting

PR #19 identifies these current candidate constraints:

- complete canonical scriptSig: 3,739 bytes;
- `MAX_SCRIPT_ELEMENT_SIZE=2,500` is enforced on each pushed opcode element in the generic VM path;
- generic scripts are bounded by `MAX_SCRIPTS_SIZE=10,000`, and Qaspa mainnet params set `max_signature_script_len=10,000`;
- the proposed witness has two pushed elements (ML-DSA-44 signature plus sighash byte: 2,421 bytes; public key: 1,312 bytes). Each is below 2,500, while their complete 3,739-byte scriptSig is below the 10,000-byte VM/consensus bound;
- **mempool standardness separately caps the entire input `signature_script` at 2,500 bytes**: `MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE` aliases `MAX_SCRIPT_ELEMENT_SIZE`, and `check_transaction_standard_in_isolation` compares the full `input.signature_script.len()` against it. The 3,739-byte candidate therefore fails current mempool relay;
- the legacy version-16 `execute_stealth_spend` path also has its own whole-scriptSig 2,500-byte VM check; this is separate from both the generic version-0 VM path and the mempool standardness check;
- current transient factor 4 and standard mass cap 100,000 still require exact transaction/mass qualification; the six-input estimate from PR #19 must be independently reproduced;
- current `mass_per_sig_op=800` needs calibration against real ML-DSA verification cost on minimum supported hardware.

**Correction after inspecting the complete mempool call path:** the earlier statement that no whole-scriptSig mempool cap existed was incorrect. The generic version-0 VM itself allows the 3,739-byte scriptSig (each push is below 2,500 and the complete script is below 10,000), but `mining/src/mempool/check_transaction_standard.rs` separately rejects any complete input signature script above 2,500 bytes. Thus PR #19 correctly identifies a real relay blocker. A class-aware 4,000-byte standardness exception is a technically justified candidate for the proposed PQ key-hash ScriptClass, but it is not an approved parameter and must be implemented only after the script/opcode format is frozen, with 3,739/4,000/4,001 boundary tests, legacy-class 2,500-byte preservation, mass/sigop benchmarks and adversarial resource tests.

Do not raise any limit based only on the PR #19 description. Verify the exact consensus and mempool call paths, reproduce the scriptSig and individual push lengths from canonical serialization, test the existing 10,000-byte bounds and per-element boundaries, measure actual transaction mass and sigop cost, and run adversarial resource/DoS tests. Keep the 150-byte coinbase output-script constraint as a separate issue: the compact 37-byte key-hash output may address output length, but its actual coinbase/miner construction and reward-spend path remain unproven.

### 2.3 Wallet and key lifecycle

PR #18 and #19 agree that a VM opcode test is not a wallet. The ordinary native transaction signer still uses the Schnorr path, and wallet mass/dust estimates assume 66-byte signatures and 148-byte typical P2PK input cost.

A production PQ path must include, as one vertical slice:

1. first-class PQ spend account and validated address construction/parsing;
2. encrypted authenticated key persistence, backup, restore and wrong-password/tamper handling;
3. key-hash-to-keypair lookup and script-aware UTXO discovery;
4. explicit ML-DSA signer dispatch and hard failure on any classical fallback;
5. correct sighash, signature encoding and witness construction;
6. signer/output-aware fee, mass, dust and coin-selection estimates;
7. actual coinbase/miner reward funding and maturity;
8. CLI send, node submission, peer propagation, confirmation and balance checks;
9. restore into a clean profile and spend again;
10. explicit negative tests for wrong key, malformed witness, corrupted signature, unsupported suite, missing key and attempted downgrade.

The current wrapper findings also remain gates: secret-key Clone/Serialize exposure, temporary buffer wiping, key-generation error-path wiping, and enabling/verifying the upstream `ml-dsa/zeroize` feature. A stable ML-DSA dependency migration must reconcile the `signature` crate trait version and must not be a blind version bump.

### 2.4 Signing domain and cryptographic suite

PR #19 adds important requirements that the main sync plan must carry into the implementation campaign:

- use a Qaspa-specific, versioned signing domain;
- bind signatures to immutable Qaspa chain identity, ML-DSA suite, sighash version/type and transaction/input context;
- use a fixed non-empty FIPS 204 context;
- use hedged signing with fresh randomness and fail closed if the required RNG is unavailable;
- test that repeated signatures for the same key/message are not identical under the selected hedged mode and that both verify;
- qualify the RBG strength and platform behavior; PR #19 describes 192-bit strength as recommended for the ML-DSA-44 Category 2 target, with 128-bit minimum;
- review the BLAKE2b-256 public-key commitment separately for quantum preimage/second-preimage and substitution properties. Do not assign it an ML-DSA NIST category;
- measure uncached ML-DSA verification cost and set sigop mass from evidence.

The current test-only PoC is explicitly a legacy deterministic/empty-context VM harness. It proves stack/opcode behavior for its tested cases only; it does not validate the final signing contract.

### 2.5 Privacy claims

The proposed invoice model offers receiver unlinkability against chain-only observers under its stated assumptions. It does **not** provide full transaction anonymity:

- the payer knows the invoice;
- amounts, transaction graph, timing and network metadata remain public;
- co-spending multiple invoice outputs can create common-input linkage;
- “one-time” is an issuance/wallet/pool policy, not a consensus-enforced one-use property; reusing the same key-hash script can create linked outputs;
- optional amount, expiry and label fields are payer-side metadata unless a separately authenticated request format is designed;
- existing secp256k1 ECDH/Schnorr stealth and ML-DSA-master-to-Schnorr delegation remain classical spend paths and must not be represented as PQ-safe.

Do not describe this proposal as a reusable static stealth address or complete privacy system.

## 3. Owner decisions — explicit gates, not inferred defaults

The implementation plan must stop before Genesis/protocol freeze until the owner records decisions on:

| Decision | Candidate(s) / required evidence |
|---|---|
| Mainnet spend policy | Strict PQ-only vs explicitly scoped Mixed policy; define every allowed spendable output and any permitted unspendable data output |
| Chain identity | Dedicated immutable 32-byte chain ID vs derivation from final genesis hash; define dependency order and cross-chain replay vectors |
| ML-DSA suite | ML-DSA-44 proposal vs alternatives; benchmark size, verification cost, RBG and implementation maturity |
| Public-key commitment | BLAKE2b-256 candidate; independent quantum second-preimage/substitution analysis and domain separation |
| Signing mode/context | Final versioned Qaspa domain, non-empty FIPS 204 context, hedged signing and RNG qualification |
| Key lifecycle | Random encrypted per-invoice keys vs domain-separated indexed derivation; crash-safe counters, backup and restore |
| Receive format | Strictly parsed `qaspa:` URI after network identity is fixed vs address-only v1 with metadata deferred |
| Genesis lineage | Fresh genesis vs imported state snapshot; account for legacy UTXOs under the chosen PQ policy |
| Coinbase/payout | Demonstrated miner/pool invoice output path; no assumption that the VM PoC proves reward spendability |
| Mempool limits | Measured scriptSig/element limits, transaction mass and sigop cost; no unbenchmarked 4,000-byte cap |
| Privacy scope | Exact receiver-unlinkability threat model and explicit exclusions |

Recommendations in PR #19 remain proposals until these decisions are recorded. A default in a design document is not owner approval.

## 4. Required integration into the Rusty Kaspa synchronization sequence

The sync implementation should use this dependency order:

1. **Baseline/recovery:** refresh both refs, branches, tags, PRs, source bundles and local ignored service repositories; rebuild all inventories if either baseline moves.
2. **Fork invariants:** freeze a written Qaspa network/economics/PQ policy decision record before touching consensus-sensitive code.
3. **Upstream patch classification:** review every commit and merge parent in the 172/197 ledger; classify PORT / ADAPT / SKIP / DEFER with patch evidence, callers, tests and reason. Inventory completeness is not semantic review.
4. **Overlap reconciliation:** review all 141 shared paths and cross-path API/type/serialization dependencies. Do not equate same-path overlap with a textual conflict, or different-path changes with independence.
5. **Bounded non-consensus hardening:** port/adapt independently proven arithmetic, resource bounds, mempool admission and metrics fixes with regression tests, without changing Qaspa consensus parameters.
6. **PQ protocol design freeze:** resolve the owner decisions above and obtain independent cryptographic/protocol review before assigning final opcode, address version, chain ID, context, key lifecycle or Genesis semantics.
7. **Consensus and network identity:** implement the approved Qaspa-specific network identity/genesis/activation policy as a separately reviewed migration, with serialization and cross-version vectors.
8. **Wallet/coinbase vertical slice:** implement and test the complete miner reward → maturity → PQ wallet receive → spend → peer propagation → confirmation → restore/spend path.
9. **Services integration:** qualify Explorer, API, indexer, socket, pool and faucet against the frozen transaction/address/network contracts; remove or explicitly reject classical fallback where policy requires.
10. **Full migration qualification:** run differential consensus tests, replay/reorg/IBD/pruning/recovery tests, legacy compatibility tests where applicable, performance/DoS tests, multi-node E2E and independent review.
11. **Release gate:** only after all mandatory checks and owner decisions are satisfied; a green documentation CI is not a release or mainnet-readiness signal.

The migration must remain one controlled integration campaign in the Qaspa repository, with bounded work packages and a single implementation PR where practical. Do not create a second implementation stream for the same consensus ownership.

## 5. What is proven now vs what is not

### Proven at the reviewed refs

- Qaspa master and Rusty Kaspa master still match the refs recorded in the inventory README at this reconciliation.
- PR #18 is a documentation/inventory-only Draft with six changed files; no runtime or consensus changes are in its diff.
- PR #17 is merged at Qaspa master and restored the services tree.
- PR #16 is closed without merge; its base predates PR #17. Its findings remain historical evidence and are carried forward in the current-master audit/security PR #20.
- PR #19 is a separate Draft proposal with a test-only VM proof of concept and 15 changed files; it explicitly disclaims full mempool, wallet, coinbase, multi-node and production proof.
- The main inventory records 669 upstream paths, 2,475 Qaspa paths, 141 shared paths and 369 commit rows for its exact baseline refs.

### Not proven

- Semantic review of all 172 upstream-side and 200 Qaspa-side commits and all 141 overlaps.
- Current production-ready PQ receive/send or miner payout.
- Full consensus/mempool acceptance of the PR #19 candidate.
- Wallet key lifecycle, normal CLI signing, fees/mass/dust correctness or peer propagation.
- Final Qaspa network identity, Genesis lineage, PQ policy or activation parameters.
- Cryptographic approval of the commitment, signing domain, RNG, ML-DSA dependency or opcode.
- Full ASIC, pool payout, faucet, explorer and service qualification.
- Mainnet safety or launch readiness.

## 6. Acceptance criteria for declaring the plan execution-ready

The plan is execution-ready only when:

- all baselines and generated inventories are reproducible;
- each upstream commit/merge parent has a review disposition, or an explicit bounded rule explains why a class is deferred to a named phase;
- each of the 141 overlaps has an owner-neutral reconciliation instruction or a verified “no semantic coupling” reason;
- all Qaspa-side changes and restored services have preservation/consumer checks;
- every consensus-sensitive owner decision is marked DECIDED or explicitly blocks the dependent phase;
- every P0/P1 risk maps to a source location, an implementation task, a regression/E2E test and a release gate;
- the PQ one-time invoice proposal is integrated as a candidate design without being treated as approved or implemented;
- phase entry/exit criteria, rollback, data compatibility and evidence artifacts are unambiguous;
- independent reviewers can trace each important recommendation to pinned source evidence.

A document can be execution-ready while some design decisions remain unresolved **only if** the dependent work is explicitly gated and no implementation phase is allowed to guess those decisions. “All details known” does not mean cryptographic or economic choices can be made without owner approval or independent review.

## 7. Current PR validation snapshot

At the time of this reconciliation:

- PR #18 HEAD: `084be66c12e159b7c6d8226b962198a2a66e9ea9`.
- PR #18 workflow run `47405924427`: all eight jobs were queued at the last observed check; no PASS/FAIL is claimed.
- PR #18 had no submitted independent review and no review threads at the last observed check.
- PR #19 HEAD: `016a582221f1162714abb23f4a0efa8365a4bdd1`; it was Draft, with no submitted review or review threads at the last observed check.
- These are point-in-time observations. Re-fetch PR heads, reviews and workflow runs before marking this addendum or the parent plan complete.

No code implementation, Genesis decision, consensus change, merge or mainnet qualification is performed by this addendum.


## 8. Explicit conflict register between the documents

The reconciliation is not complete unless the following apparent differences remain visible to implementers:

| Topic | Main sync plan / PR #18 | PR #19 | Safe resolution |
|---|---|---|---|
| ML-DSA parameter set | ML-DSA-65 is listed as a candidate; ML-DSA-44 is an alternative | ML-DSA-44 is the current proposal | Neither is approved. Benchmark, cryptographic review and owner decision are required before suite freeze. Update all mass/size/RNG vectors to the selected suite. |
| PQ payout shape | Earlier direct ML-DSA public-key output and compact commitment/script-hash are discussed as candidates | Concrete 37-byte key-hash invoice output is proposed | Treat PR #19 as the more concrete candidate, not as an accepted replacement. Qualify coinbase creation, relay, wallet receipt and mature spend end-to-end first. |
| Privacy terminology | Existing stealth path and PQ limitations are covered | One-time invoice with receiver unlinkability is proposed | Do not call the invoice a static stealth address or full anonymity. Keep legacy ECDH/Schnorr stealth explicitly classical/non-PQ-safe. |
| Spend size | Approximately 2,420-byte ML-DSA signature component appears in the wallet/mass analysis | 3,739-byte complete scriptSig is reported for the invoice spend | Keep each encoded component separately named and measured; never compare one number as though it were the other. |
| ScriptSig limit | Main plan distinguishes VM/consensus limits from mempool standardness | PR #19 reports a 2,500-byte whole-scriptSig cap and proposes a class-aware 4,000-byte cap | Confirmed: VM per-push cap 2,500, VM/consensus whole-script cap 10,000, mempool whole-input scriptSig cap 2,500. A 3,739-byte PQ scriptSig passes VM but fails mempool; a class-aware 4,000-byte exception is a candidate only for the approved PQ class, not a global limit. |

**Required implementation hygiene:** when the selected parameter set or invoice encoding changes, regenerate canonical byte vectors and test fixtures from the implementation; do not hand-edit numeric estimates in isolation. Record the chosen suite, address version, opcode semantics, chain ID, signing context, witness encoding, mass coefficients and mempool limits together in one versioned protocol decision record.


## 9. Follow-up refresh after the first reconciliation commit

A subsequent live refresh found PR #19 advanced from the initially recorded HEAD `016a582221f1162714abb23f4a0efa8365a4bdd1` to `b21e38f551065b198f2150462c7cb8a389ed874c`.

The newly changed paths include `crypto/mldsa/src/lib.rs`; the PR description records clarification of FIPS 204 parameter-set categories and approved-RBG strength qualification. It also records a documentation-link audit and correction of the faucet README's local LICENSE link. These are documentation/source-clarification changes and do not change the qualification boundary of the VM PoC: no standard mempool relay, normal wallet signing, coinbase reward spend, multi-node acceptance or production readiness is established.

At this refresh:
- PR #19 remained open and Draft;
- no independent review or review threads were present;
- workflow run `47407409827` was queued; no PASS/FAIL is claimed;
- PR #18 HEAD was `a1dd459019697c84ebea476cb26f4e3316557ef2`;
- PR #18 workflow run `47407300941` had 16 check runs (two workflow attempts/check suites), all queued at the last observed check;
- PR #18 had no independent review or review threads.

These are point-in-time observations only. Re-fetch both PR heads, reviews and checks before any readiness or merge decision.


## 10. Two distinct readiness levels

Avoid using the phrase “plan ready” ambiguously:

**Ready to start the controlled review campaign (Phase 0/1):**
- The pinned baselines and reproducible path/commit inventories exist.
- Recovery, review, classification, evidence capture and rollback procedures are specified.
- The campaign can begin by refreshing refs and reviewing commits/overlaps without making consensus or Genesis choices.
- This is the level the current documentation is intended to enable.

**Ready to implement a specific work package:**
- Every upstream commit/merge parent and affected overlap relevant to that package has a documented PORT / ADAPT / SKIP / DEFER disposition.
- Its consumers, API/serialization dependencies, source evidence, tests, compatibility and rollback are reviewed.
- Any owner decision or independent cryptographic/protocol approval required by that package is recorded.
- The exact package gate is satisfied; no unresolved P0 dependency is guessed.

Therefore the 369-row ledger being NOT_REVIEWED does not prevent starting Phase 0/1; it prevents declaring the migration's patch selection complete or starting broad porting based on commit titles alone. Likewise, the 141 overlap inventory is a complete locator list, not completed semantic reconciliation.


## 11. Reconciled script limits: consensus VM versus mempool standardness

A second, complete source-path audit corrected the earlier conclusion in this section. The generic version-0 VM does permit the proposed 3,739-byte key-hash scriptSig, but the mempool has a separate **whole-input signature-script standardness cap** of 2,500 bytes. PR #19 correctly identifies this relay blocker.

Exact source evidence at Qaspa master `d32b0316`:

- `crypto/txscript/src/lib.rs:51`: `MAX_SCRIPTS_SIZE = 10_000`.
- `crypto/txscript/src/lib.rs:53`: `MAX_SCRIPT_ELEMENT_SIZE = 2_500`.
- `crypto/txscript/src/lib.rs:351–352`: the generic VM rejects an individual push opcode when `opcode.len() > MAX_SCRIPT_ELEMENT_SIZE`.
- `crypto/txscript/src/lib.rs:449–450`: the generic VM separately rejects a complete script chunk longer than `MAX_SCRIPTS_SIZE`.
- `crypto/txscript/src/lib.rs:533–534`: the legacy version-16 `execute_stealth_spend` path has its own 2,500-byte whole-signature-script limit; this is distinct from the generic version-0 key-hash path.
- `consensus/core/src/config/params.rs:577`: Qaspa mainnet `max_signature_script_len=10_000`, matching the consensus script-engine bound.
- `mining/src/mempool/check_transaction_standard.rs:17–18`: `MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE` is set to `MAX_SCRIPT_ELEMENT_SIZE` (2,500).
- `mining/src/mempool/check_transaction_standard.rs:52–60`: `check_transaction_standard_in_isolation` compares the **entire** `input.signature_script.len()` against that 2,500-byte standardness cap and rejects before contextual input-class checks.
- `crypto/txscript/src/mldsa_hash_tests.rs`: the PoC builds two pushes, asserts the complete scriptSig is 3,739 bytes and executes it through the generic VM path.

For the proposed ML-DSA-44 witness, the signature plus sighash byte is 2,421 bytes and the public key is 1,312 bytes. Each pushed element is below 2,500, and the complete 3,739-byte scriptSig is below the generic VM's 10,000-byte bound. **However, the current mempool rejects it because the entire signature script exceeds the separate 2,500-byte standardness cap.** Thus VM success does not imply relayability.

### Required policy design before a key-hash invoice can relay

1. Do not raise `MAX_SCRIPT_ELEMENT_SIZE`; keep the per-push 2,500-byte bound.
2. If the new `ScriptClass::PubKeyMLDSAHash` is approved, use a class-aware signature-script policy: the isolation-stage coarse ceiling may be raised to 4,000 bytes, then the contextual stage must allow up to 4,000 only for the new PQ key-hash class and preserve 2,500 for every legacy class. Add tests proving 3,739 accepted for the PQ class, 4,001 rejected for it, and 2,501 rejected for legacy classes.
3. Add the new class to both input and output standardness matches and the dust estimator; the current code explicitly enumerates existing classes.
4. Resolve the Qaspa default stealth-only policy. `mining/src/mempool/config.rs` defaults both `stealth_only_inputs` and `stealth_only_outputs` to true unless `KASPA_DISABLE_STEALTH_POLICY` is set. The standardness checks therefore reject a non-Stealth key-hash output and reject spending a key-hash UTXO even after the size cap is addressed. Define an explicit policy that permits the approved PQ invoice class without accidentally permitting legacy classical classes; this requires the owner decision on strict-PQ-only versus mixed policy.
5. Keep consensus and standardness independent: retain the 10,000-byte consensus whole-script bound and 2,500-byte per-element VM bound; add the class-aware mempool cap only after script/opcode format, mass/sigop costs, dust estimation and peer-relay tests are frozen.

**Disposition:** PR #19 has correctly identified a real 2,500-byte whole-scriptSig mempool standardness blocker. The 4,000-byte proposal is a candidate class-aware policy, not an approved global limit. The key-hash invoice is still not relay-qualified because ScriptClass standardness, Qaspa's stealth-only input/output policy, mass/CPU cost, wallet signer, coinbase construction and peer relay remain unproven.

This reconciliation supersedes the earlier incorrect statement that no whole-scriptSig mempool cap existed. The 2,500-byte VM element cap, 10,000-byte VM script cap, 10,000-byte consensus parameter, 2,500-byte mempool whole-scriptSig cap and legacy v16 stealth whole-scriptSig cap are distinct checks and must remain separately named in code and tests.


## 12. First semantic upstream commit-review batch

A first bounded source-patch review batch was completed against the exact upstream commit objects, not only commit subjects. Twelve high-impact commits from the existing 369-row ledger now have explicit review status, disposition and evidence notes in `sync-inventory/commit-review-ledger.tsv`.

| Upstream commit | Finding from patch inspection | Plan disposition |
|---|---|---|
| `3d33ae16` — covenant ID + SeqCommit | Cross-cuts consensus, UTXO, txid/sighash, script engine, P2P, RPC, PSKT, wallet and pruning | Defer as one coherent Qaspa covenant/SeqCommit protocol bundle; do not cherry-pick fragments |
| `65121fb0` — covenant fields in transaction/UTXO/PSKT/RPC/JS | Propagates consensus fields across serialization and client surfaces | Defer with the same coherent bundle; require compatibility vectors across every encoding |
| `690cf0a9` — multidimensional mass | Separates existing compute/transient/storage components into independent block limits and normalized mempool/fee comparisons, and reprices ZK verification | DEFER the activation/policy/pricing bundle until Qaspa ML-DSA resource measurements, dimension-boundary vectors and fee/RBF units are defined |
| `d1e37613` — Toccata lane/gas limits | Couples consensus limits to mempool policy, selector, mining and wallet | Defer with Toccata activation bundle |
| `5ff8c8c6` — virtual-state DB migration | Adds `PreToccataVirtualState`/nested shadow UTXO diff and opts `CachedDbItem` into live `[prefix|1]` versus legacy `[prefix]` keys; a legacy cache-miss read writes the converted live value and then deletes the old key in two separate DB operations | DEFER with transaction/UTXO schema and DB epoch changes. Constructor LKG reads can migrate; live values suppress legacy fallback, write/update may leave legacy data, and failure/restart tests must cover the non-atomic read migration |
| `aea66c80` — TN10 activation and DB epoch | Sets upstream TN10 activation DAA to 467579632, changes package versions, and raises `LATEST_DB_VERSION` from 6 to 7 | Reject upstream network/release identity; DEFER any DB epoch change with its transaction/UTXO/virtual-state migration and Qaspa-specific activation/rollback policy |
| `f94053a0` — P2P version + Toccata IBD guard | Couples protocol version and IBD behavior to upstream activation | Defer until Qaspa protocol/activation compatibility is specified |
| `f2f87ff6` — chunked IBD | Advertises P2P 11 with P2P 10 fallback, adds proof/trusted-data chunk/end messages and estimated-size header subchunks; the 20 MiB sender target allows one oversized entry, while proof accumulation limits encoded bytes rather than RSS | DEFER the protocol/IBD package until Qaspa message allocation, old/new peers, interrupted IBD, memory/backpressure/deadline and resume behavior are qualified |
| `eb0a856d` — reject coinbase from mempool | Adds an early coinbase-subnetwork rejection plus a regression test that still rejects when non-standard txs are allowed | Port as a bounded generic admission hardening change; exercise every Qaspa ingress path and prove block-context coinbase remains valid |
| `b32d832b` — txscript limit/benchmark finalization | Bundles script limits/opcodes/resource meters with Toccata behavior | Defer/adapt as part of the coherent script-metering bundle |
| `53cb0f3e` — transient-mass activation | Changes delayed consensus/mempool activation, RBF and wallet/mass behavior | Defer; Qaspa activation and mass transitions must be independently designed |
| `bd6d582f` — standard mass 1,000,000 → 500,000 | A parameter-only upstream standardness reduction | Do not copy the 500,000 value; derive Qaspa limits from its own mass profile and benchmarks |

### Specific source-confirmed port candidate: coinbase mempool rejection

The upstream patch `eb0a856d` is small and explicit:
- rejects `transaction.tx.is_coinbase()` before other pre-validation;
- returns a dedicated `RejectCoinbase(transaction_id)`;
- tests that rejection still occurs when `accept_non_standard=true`;
- asserts the coinbase transaction is absent from mempool afterwards.

The inspected Qaspa admission function at baseline `d32b0316` did not have the equivalent guard. This matches the existing source evidence in main-plan section 119. The migration task should port the invariant and error behavior, but broaden regression coverage to Qaspa's RPC, P2P and local admission entry points. Do not reject coinbase transactions in block/consensus validation; the guard is specifically for mempool admission.

### Review batch limits

This batch establishes a first evidence-backed subset, not completion of the ledger:
- 16 of 369 commit rows now have reviewed status and explicit dispositions;
- 353 rows remain unreviewed;
- the 55 merge-ancestry rows still require parent/merge topology accounting where not already covered by a reviewed feature bundle;
- the 141 overlapping paths still require per-path textual and semantic reconciliation.

The review statuses are deliberately split: `REVIEWED_SOURCE_PATCH` means the patch itself was inspected; `REVIEWED_SCOPE` means the commit's architectural coupling and safe migration disposition were assessed, but does not claim every transitive behavior/test has been fully qualified. No implementation or runtime port is claimed by this documentation PR.


## 13. Second bounded source-patch review batch

Four additional upstream commits were inspected at patch level and recorded in the ledger:

| Upstream commit | Patch finding | Plan disposition |
|---|---|---|
| `3cef6ada` — Stratum incomplete-line bound | Adds a 64 KiB incomplete-line cap, bounded append helper and client disconnect on overflow, with exact boundary tests | Port/adapt after checking legitimate ASIC message sizes; test fragmented, exact-limit, over-limit, disconnect and buffer invariants |
| `7de0d4ac` — bridge metrics/dashboard | Caps per-block gauge label history at 512, retaining lifetime total in a monotonic counter; also changes HTTP response handling and dashboard aggregation | Adapt bounded metric lifecycle; independently verify Qaspa metric labels, dashboard aggregation and HTTP behavior |
| `bb738ee0` — mempool outpoint index cleanup | Removes the write-only pool UTXO collection and retains the active outpoint-spender index | No runtime security fix claimed; keep as maintenance cleanup only after checking current and recovered local consumers, preserving spender/reorg semantics |
| `1fe3697b` — connection-manager shutdown | Replaces panic-on-closed-channel wakeup sends with non-panicking fire-and-forget sends in two shutdown-race paths | Port/adapt with AddPeer-vs-shutdown and already-closed-loop regression tests |

The Stratum and metric findings correspond to the source comparisons already recorded in main-plan sections 118 and 123. The outpoint-index disposition is intentionally low urgency: the patch's own change removes an unused collection, not a demonstrated double-spend validation defect. The connection-manager change is a bounded availability/correctness hardening fix.

### Updated ledger progress

- 16 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 353 rows remain unreviewed.
- This does not complete the full patch/merge-parent review or the 141-path semantic overlap review.


## 14. First Qaspa-history source review batch

Five Qaspa-side commits with direct bearing on PQ/privacy claims and E2E confidence were inspected and given explicit dispositions in the commit ledger:

| Qaspa commit | Patch finding | Preservation / migration disposition |
|---|---|---|
| `1dd7fd7c` — migrate to RustCrypto ML-DSA | Replaces pqcrypto-dilithium with `ml-dsa 0.1.0-rc.2`; key generation uses an `expect` path and signing uses generic `Signer` | Preserve the Qaspa PQ primitive and history; requalify the dependency/API, hedged signing, non-empty context, RBG, error handling and zeroization before Genesis |
| `0259a80a` — stealth feature | Adds secp256k1-based stealth ECDH/Schnorr, version-16 spend path and `qs/qstest` prefixes mapped to generic Mainnet/Testnet | Preserve as a deferred classical privacy feature; disable for Strict PQ-only mainnet and never claim PQ-safe spending |
| `b6758ba0` — ML-DSA master enabled by default | Changes master activation to `always` across networks and updates docs | Do not infer a mainnet PQ spend policy from this feature flag. Revalidate current params and require a distinct owner-approved consensus policy |
| `2839b7d3` — advanced ML-DSA E2E | Adds a custom `MLDSAWallet` helper and ignored multi-node tests | Retain as historical harness, not as proof of normal CLI wallet signing or a monetary E2E gate |
| `ecc75b06` — move/fix ML-DSA E2E | Moves the test into txscript integration and adjusts helpers, but does not close the ignored/false-pass gaps identified by the later audit | Keep useful VM/network fixtures; replace/extend with strict no-skip CLI coinbase → maturity → spend → peer confirmation → restore → second spend coverage |

This batch reinforces two non-equivalences:
1. ML-DSA key generation/master delegation is not a normal spendable wallet account.
2. A multi-node helper test is not an end-to-end CLI monetary flow unless it actually exercises the production account, signer, fee estimator, coinbase payout and recovery path.

### Updated ledger progress

- 21 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 348 rows remain unreviewed.
- This still does not complete all merge-parent, cross-path or 141-overlap semantic review.


## 15. Third bounded upstream review batch: network parameters, txid and relay policy

Five more upstream commits were inspected at patch level:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `998ba4fb` — wallet network params | Adds Kaspa Testnet-12 wallet maturity/stasis settings | Skip the network-specific value; Qaspa maturity must be set from Qaspa's own chain policy |
| `d3830f48` — use v0 for most tx hashing tests | Corrects fixtures that had been unintentionally using transaction version 1 | Preserve explicit v0 compatibility vectors; add v1 vectors only if/when Qaspa approves a versioned txid protocol |
| `7743351c` — remove mempool tx-version check | Removes minimum/maximum-version standardness fields and rejection; the updated policy test accepts version 2, and this patch supplies no replacement consensus version/activation gate | DEFER this actual policy relaxation until every ingress path enforces the chosen Qaspa version/activation contract; retain current checks meanwhile |
| `285fe070` — transaction v1 txid | Adds version-dispatched v0/v1 transaction IDs, distinct Blake3 domains and payload-exclusion semantics | Defer as a protocol/identity change; require Qaspa replay, serialization, activation, wallet/RPC/P2P vectors |
| `ab4c51af` — relay fee and gas selection | Raises relay fee and changes lane-local gas normalization, fee estimation and wallet calculations | Defer with multidimensional mass/Toccata policy; do not copy upstream fee constants independently |

The transaction-v1 change is especially important: it is not a harmless hash refactor. Transaction identity changes affect outpoints, mempool indexing, wallet history, P2P/RPC serialization, reorg behavior and replay/activation compatibility. Preserve Qaspa's current v0 behavior unless a separate Qaspa protocol decision explicitly introduces a new version.

### Updated ledger progress

- 26 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 343 rows remain unreviewed.


## 16. Second Qaspa-history review batch: FFI, signer and master/delegation

Six additional Qaspa commits were inspected at patch level and assigned explicit ledger dispositions (bringing the reviewed subset to 32 rows):

| Qaspa commit | Patch finding | Disposition |
|---|---|---|
| `05076a21` — node sync/error handling snapshot | Adds four source snapshots under `.tmp/upstream/` and a pre-commit PATH helper; it does not itself implement runtime sync | Preserve provenance as history/audit material; do not treat temporary snapshots as runtime source or blindly port them |
| `b2470d88` — mark ML-DSA FFI functions unsafe | Correctly makes raw-pointer FFI entry points `unsafe extern` | Preserve the caller-safety contract; separately audit pointer validity, lengths, output capacities and malformed inputs |
| `f64836c3` — FFI level-aware parsing | Infers ML-DSA level from public/signature/secret lengths and validates matching parameter sizes | Preserve level consistency checks; add cross-level, malformed-length and buffer-boundary FFI tests; length alone is not a suite identity |
| `68fc3887` — transaction signing/stealth helper | Makes the generic helper more fallible, but `sign_with_multiple_v2` and `try_sign_input` still calculate Schnorr sighashes and create Schnorr signatures | Do not mistake this for a PQ signer; it is error-handling work on the classical signing path |
| `9b6fa88a` — ML-DSA master root | Adds deterministic master derivation from mnemonic, encrypted seed storage and FFI export | Preserve the master-key foundation; audit derivation domain, automatic hydration, seed export/zeroization and backup. It is not a first-class transaction spend account |
| `456928ef` — delegation/stealth integration | Adds ML-DSA master-signed delegation metadata and storage, while the delegated stealth spend remains secp256k1/Schnorr | Preserve as deferred classical stealth/delegation history; do not allow it to satisfy a Strict PQ-only spend policy |

This patch review supports a key distinction in the plan: ML-DSA master key custody and delegation can coexist with a classical transaction spend path. A master signature authorizing a stealth delegation does not make the actual stealth UTXO spend post-quantum.

### Updated ledger progress

- 32 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 337 rows remain unreviewed.


## 17. First source-level overlap review batch

The 141-path overlap manifest now includes four review columns: `review_status`, `disposition`, `evidence` and `reviewed_at`. Five consensus/script/mempool overlap paths have been inspected on both exact baseline refs and assigned explicit dispositions; the other 136 remain `NOT_REVIEWED`.

| Overlap path | Source-level difference | Disposition |
|---|---|---|
| `consensus/core/src/config/params.rs` | Qaspa carries its ML-DSA mass fields and 150-byte coinbase payload script limit; upstream adds Toccata block mass limits | Preserve Qaspa network/economics; reconcile only through Qaspa-specific benchmarks and activation vectors |
| `consensus/core/src/network.rs` | Both sides still expose only Mainnet/Testnet/Devnet/Simnet; Qaspa stealth prefixes map onto generic Mainnet/Testnet | Add an explicit Qaspa chain identity and update every network consumer; prefixes alone are insufficient |
| `consensus/core/src/mass/mod.rs` | Qaspa already calculates compute/transient/storage mass and includes per-signature-op mass; upstream extends those dimensions with covenant-aware size/plurality, ComputeCommit costs, separate block/lane limits and cofactors/normalization | Reconcile pricing and limits as one versioned bundle; retain ML-DSA verification CPU cost and do not wholesale replace Qaspa mass |
| `crypto/txscript/src/lib.rs` | Qaspa uses 2,500-byte pushed-element limit and a special legacy stealth scriptSig bound; upstream Toccata raises element limit to 1,000,000 and adds covenant/zk metering | Preserve Qaspa limit until a versioned, benchmarked policy is approved; test element and complete-script bounds separately |
| `mining/src/mempool/check_transaction_standard.rs` | Qaspa enforces 100,000 standard transaction mass and a 2,500-byte cap on the complete input signature script; the generic VM separately caps each pushed element at 2,500. Upstream changes policy for Toccata compute/transient/gas | Keep the separate limits explicit; consider a class-aware PQ-only scriptSig exception only after the approved script class and resource benchmarks |

Exact source blobs are recorded in the overlap TSV. These five reviews are limited to the file-level behavior and migration disposition; callers, serialization, all ingress paths and cross-file semantics remain part of the full review for each path.

### Updated overlap progress

- 5 of 141 overlap paths have source-level review status and dispositions.
- 136 overlap paths remain unreviewed.
- Same-path overlap is not automatically a textual conflict; this review records semantic coupling and a safe next action, not a claim that the files can be merged mechanically.


## 18. Second source-level overlap batch: address, transaction version, signer and opcode map

Five more overlapping paths were inspected at both Qaspa and upstream baseline refs and added to the overlap ledger:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `consensus/core/src/constants.rs` | Both retain `TX_VERSION=0`; upstream adds `TX_VERSION_TOCCATA=1` | Treat transaction v1 as a consensus/txid protocol change; defer until Qaspa defines activation, hashing and compatibility |
| `consensus/core/src/sign.rs` | Both generic core signing helpers use Schnorr sighash/signatures | Keep legacy Schnorr support where policy permits; implement an explicit script-class-aware ML-DSA signer with fail-closed no-downgrade |
| `consensus/client/src/sign.rs` | Both client signing adapters are secp256k1/Schnorr | Do not infer PQ support from the client API; add an explicit typed ML-DSA signing path |
| `crypto/addresses/src/lib.rs` | Qaspa adds `qaspa` HRP aliases to generic Kaspa prefixes and direct `PubKeyMLDSA` address version 2 with a 1,312-byte payload | PR #19's 32-byte key-hash invoice requires a distinct version, validated construction, exhaustive conversion updates and cross-network round-trip vectors; HRP aliases are not chain identity |
| `crypto/txscript/src/opcodes/mod.rs` | Qaspa assigns `0xa7` to `OpCheckSigMLDSA`, while upstream assigns it to `OpBlake2bWithKey`; Qaspa `0xc4` is `OpUnknown196`, while upstream uses it for `OpTxPayloadLen` | Resolve the existing `0xa7` collision and the proposed `0xc4` collision before adopting the upstream opcode table. Preserve existing Qaspa script interpretation through a reviewed, versioned opcode map and activation policy |

### Protocol collision register: existing opcode 0xa7 and candidate opcode 0xc4

The pinned opcode tables contain an existing semantic collision and a conflict with PR #19's proposed allocation:

- Qaspa baseline `d32b0316`, `crypto/txscript/src/opcodes/mod.rs` blob `f50920c465100ef9c8f9358b5043b5983e1a9e55`: `0xa7` is `OpCheckSigMLDSA`; `0xc0` is reserved under the legacy `OpTxInputBlockDaaScore` name; `0xc4` is `OpUnknown196`.
- Rusty Kaspa upstream baseline `68cf8a51`, same file blob `60d420565ace453c2674ffd06bfa52464438e451`: `0xa7` is `OpBlake2bWithKey`; `0xc0` is activated as covenant-gated `OpTxInputDaaScore`; `0xc4` is `OpTxPayloadLen`.
- PR #19 currently describes `0xc4` as a candidate for a new context-aware Qaspa ML-DSA opcode.

| Opcode | Pinned Qaspa meaning | Pinned upstream meaning | Required version/activation gate |
|---|---|---|---|
| `0xa7` | `OpCheckSigMLDSA` | `OpBlake2bWithKey` | Preserve interpretation of existing Qaspa ML-DSA scripts. Define a collision-free allocation or explicitly versioned opcode map before introducing upstream keyed hashing; include legacy replay vectors |
| `0xc4` | `OpUnknown196`; proposed context-aware ML-DSA allocation in PR #19 | `OpTxPayloadLen` | Resolve the candidate allocation against upstream introspection before protocol freeze. Record the selected script version, opcode map and activation rules; include cross-version rejection/acceptance vectors |

Importing the upstream table unchanged would reinterpret Qaspa's existing `0xa7` byte as a different operation. Assigning the candidate `0xc4` to Qaspa ML-DSA would create another semantic collision. The adaptation package therefore requires a complete opcode-map diff, explicit version/activation semantics and compatibility vectors before freezing the invoice script. This inventory does not select new opcode numbers or authorize a consensus activation.

### Updated overlap progress

- 10 of 141 overlap paths now have source-level review status and explicit dispositions.
- 131 overlap paths remain `NOT_REVIEWED`.
- Both the existing `0xa7` collision and the proposed `0xc4` collision must be reflected in any future Genesis v1 protocol decision record and in the Toccata adaptation package.


## 19. Third source-level overlap batch: consensus validation and wallet surfaces

Five more overlap paths were inspected at both baseline refs and assigned explicit dispositions:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `consensus/src/pipeline/body_processor/body_validation_in_isolation.rs` | Qaspa sums compute/transient/storage against its existing block-mass limit; upstream adds separate lane-gas accounting and block mass dimensions | Defer lane/gas changes with the coherent Toccata mass/activation bundle; do not cherry-pick one validation layer |
| `consensus/src/processes/transaction_validator/tx_validation_in_isolation.rs` | Qaspa accepts transaction version 0 and disables subnetworks; upstream adds Toccata v1, gas and covenant field validation | Defer as one versioned protocol/consensus activation with cross-version vectors |
| `crypto/txscript/src/standard.rs` | Qaspa has direct ML-DSA pay-to-address and stealth output templates; upstream baseline is classical-only | Preserve Qaspa ML-DSA behavior; add the approved compact key-hash template and standardness only after opcode/signing protocol is frozen |
| `crypto/addresses/src/bech32.rs` | Qaspa adds stealth-prefix/version consistency, canonical 5-bit encoding and explicit payload-length validation; upstream lacks those additions | Preserve the stricter validation and add new-version/network-bound round-trip vectors |
| `wallet/core/src/tx/generator/generator.rs` | Qaspa adds stealth destination/change generation; upstream uses newer non-contextual mass flow and is classical-only | Preserve the Qaspa privacy history as deferred classical functionality; adapt fee/mass behavior and do not claim the generator is an ML-DSA spend path |

The consensus files reinforce why Toccata must be treated as a coherent migration: block-level mass checks, transaction-level version/subnetwork validation, mempool standardness and wallet fee selection must move together under one Qaspa activation design.

### Updated overlap progress

- 15 of 141 overlap paths now have source-level review status and explicit dispositions.
- 126 overlap paths remain `NOT_REVIEWED`.


## 20. Current-master API security follow-up: PR #20

The final refresh of PR #16 uncovered a concrete P1 issue in the restored Go API, and direct inspection on Qaspa master `d32b0316` confirmed it:

- `services/api/go.mod` pinned go-chi v5.1.0.
- `services/api/internal/platform/httpserver/server.go` installed deprecated `middleware.RealIP` before the rate limiter.
- `middleware.RealIP` rewrote `RemoteAddr` from caller-controlled `X-Forwarded-For` / `X-Real-IP`.
- The local `TrustProxy=false` setting in `middleware.go` therefore did not protect rate-limit keys or request logs.

The initial fix proposed in PR #20 upgraded to Chi v5.3.0 and replaced `RealIP` with `ClientIPFromXFF` behind configured CIDRs. A second source/security check found that this was still insufficient: Chi's `ClientIPFromXFF` had a separate direct-peer spoofing issue through v5.3.2, documented as [GHSA-j6qf-3m9c-vwj3 / CVE-2026-114437](https://github.com/advisories/GHSA-j6qf-3m9c-vwj3). The fix is in Chi v5.4.0, where the TCP peer is treated as the rightmost hop and XFF is ignored if that peer is not trusted.

PR #20 was therefore updated to:
- use go-chi v5.5.0 (includes both relevant security fixes);
- remove deprecated `middleware.RealIP`;
- use `ClientIPFromRemoteAddr` by default;
- enable `ClientIPFromXFF` only when explicit trusted proxy CIDRs are configured;
- test spoofed headers without proxy configuration, valid trusted proxy chains, and an untrusted direct peer attempting to inject a trusted-looking XFF hop.

At the latest live refresh (2026-12-04):
- PR #16 is closed unmerged at final HEAD `a535d40038549b3af47c46744119a5cceae037d8`; it is historical evidence, not the current audit branch.
- PR #20 is open, non-Draft, based on Qaspa master `d32b0316`, HEAD `5e2fe0eec3faee6fb8fa2d13654f0ffc3122c9ef`, with 68 changed files.
- Current runs are all queued: Services API `47451100149`, Services Python `47451100156`, Services explorer `47451100085`, Services Explorer Full-Stack E2E `47451100107`, and root Tests `47451100232` are pending/queued. No PASS is claimed.
- PR #20 has no independent review or review threads at this check.
- The full-stack harness waits for healthy seed/peer nodes and controller, starts and verifies three miner containers, requires connected PostgreSQL/Kaspad readiness, and asserts fresh node block/DAA plus indexed/API progress. Playwright covers live Socket.IO block delivery and block → coinbase transaction → payout address navigation with balance/UTXO panels. PQ invoice creation, coinbase maturity/spend, cross-node reorg recovery and production Qaspa chain identity remain unproven.

**Migration-plan disposition:** preserve this as a separate P1 services-security/E2E work package and require the security fix before public API exposure. It does not change Qaspa consensus/Genesis and does not make the API production-ready: TLS/private-network gRPC, CORS, immutable chain identity, PQ money path, deep browser workflows and reorg recovery remain separate gates.


## 21. Qaspa service-restoration baseline review

The two Qaspa-side commits that establish the post-restore baseline are now reviewed in the commit ledger:

- `c29980a4` is the provenance/build follow-up to the original service restoration in `a1702cfc`, not the commit that first imports the entire API, Explorer, indexer, socket, pool, faucet and E2E tree. It adds three historical Git bundles and their manifest, removes generated React Router types, and adjusts chart handling, container contexts/runtime setup and Socket dependency export. The bundles were checksum/object-verified in the source review; the separate recovery archive for local-only branches, stashes, worktrees and original files is described by PR #17 but was not independently verified in this pass. Four workflows / 12 jobs were reported PASS for that restoration checkpoint; pool/faucet remain manual, and full devnet/ASIC/payout/mainnet qualification was explicitly not claimed.
- `d32b0316` is the signed two-parent merge of the pre-restore master `e671e737` and restoration checkpoint `c29980a4`. It is the post-restore Qaspa baseline used by this plan's inventories and source evidence.

Disposition: preserve the restoration and provenance artifacts; do not repeat the old assumption that service source is missing. The separate service audit/security PR #20 now uses this post-restore baseline.

### Updated commit ledger progress

- 34 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 335 rows remain unreviewed.


## 22. Fourth source-level overlap batch: RPC wire contracts and IBD

Four more paths were inspected at both exact baseline refs and assigned explicit dispositions:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `rpc/grpc/core/proto/messages.proto` | Qaspa and upstream assign different RPC request/response meanings to the same protobuf field numbers 1114, 1116, 1118, 1120 and 1122 | **Hard wire-compatibility gate:** reallocate Qaspa-side messages to unused field numbers or use a versioned package/service; regenerate and test every Go/JS client. Never merge these proto definitions unchanged |
| `rpc/core/src/model/message.rs` | Qaspa adds script-version UTXO scan, stealth view-tag, ML-DSA anchor/delegation messages; upstream adds UTXO-by-address-v2 and covenant UTXO queries | Preserve Qaspa wallet/privacy/PQ RPCs and adapt upstream covenant/DAA filtering; test binary serializer versions and RPC/GRPC/WRPC parity |
| `rpc/service/src/converter/consensus.rs` | Qaspa retains Result-based conversion errors and stealth-output notifications; upstream adds covenant, storage-mass and compute-budget fields but uses unwrap/expect in conversion paths | Merge the fields without regressing fallible error handling or dropping Qaspa privacy metadata |
| `protocol/flows/src/ibd/flow.rs` | Qaspa uses `HeaderFormat` negotiation and body-only IBD; upstream adds chunked header transfer, separate SMT-stability gating, relay-block version guard and saturating arithmetic | Reconcile protocol formats, resume/reorg behavior, old/new peer compatibility, resource bounds and overflow handling; preserve body-only IBD if compatible |

### Concrete gRPC field-number collision

This is an exact schema collision, not a hypothetical API concern. In the `messages.proto` oneof:

| Field number | Qaspa baseline meaning | Upstream baseline meaning |
|---:|---|---|
| 1114 | `GetUtxosByScriptVersionRequest` | `GetVirtualChainFromBlockV2Request` |
| 1116 | `GetBlockViewTagsRequest` | `GetBlockRewardInfoRequest` |
| 1118 | `RegisterMldsaAnchorRequest` | `GetSeqCommitLaneProofRequest` |
| 1120 | `ListMldsaDelegationsRequest` | `GetUtxosByAddressesV2Request` |
| 1122 | `GetVirtualChainFromBlockV2Request` | `GetUtxosByCovenantIdsRequest` |

The response oneof has the corresponding 1115/1117/1119/1121/1123 collisions. A protobuf wire message using one of these tags would be decoded as a different request/response by the other schema. Before merging or releasing the combined schema:
1. establish whether any Qaspa clients or deployed nodes have already used these field numbers;
2. if they are not externally committed, assign the Qaspa-side extensions a non-overlapping field-number range;
3. if any are already deployed, do not reuse or reinterpret them—use a new versioned service/package or an explicit compatibility bridge;
4. regenerate Rust/Go/JS bindings and add golden wire-encoding/decoding tests for both legacy and new clients.

### IBD source deltas that must not be lost

The upstream flow adds independent SMT-stability tracking (with the invariant that UTXO stability implies SMT stability), chunked header transfer, a relay-block version check before downloading pruning proof, and saturating arithmetic around pruning/finality comparisons. Qaspa has a distinct header-format parameter and body-only IBD path. The implementation must combine these deliberately: test interrupted SMT and UTXO downloads independently, restart/resume, old/new peer negotiation, wrong-version relay rejection, malformed chunk sizes, memory ceilings, reorg and rollback. Do not replace Qaspa's body-only behavior or wire format with upstream defaults without compatibility proof.

### Updated overlap progress

- 19 of 141 overlap paths now have source-level review status and explicit dispositions.
- 122 overlap paths remain `NOT_REVIEWED`.


## 23. Fifth bounded upstream review batch: covenant, SeqCommit and PSKT policy

Eight additional upstream commits were inspected at patch level and assigned ledger dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `26b2c65e` — temporary opcode limit 2010 | Raises `MAX_OPS_PER_SCRIPT` from 201 to 2010 with explicit TODOs for activation/regulation and test correction | Skip this temporary value; keep Qaspa's existing bound until a measured, versioned policy is designed |
| `93b641be` — covenant authorization opcodes | Renames/reworks covenant output-index/count opcodes and related error/context semantics | Defer with the coherent covenant/SeqCommit bundle |
| `66c91ce1` — covenant genesis hashing | Changes covenant ID from outpoint-only to outpoint plus authorized output index/value/script | Defer as a consensus identity change; require Qaspa vectors and activation/migration plan |
| `d0c5196a` — ChainSeqCommitment digest | Adds domain-separated transaction digest over txid and version and threads it into accepted transaction commitments | Defer with transaction v1, chain identity and SeqCommit protocol |
| `16526b41` — SeqCommit pruning chain segment | Adds header-only selected-chain segment transfer and pruning retention | Defer with IBD/trusted-data/pruning changes; test memory, interruption, resume, reorg and activation |
| `a692d578` — TX_INPUT_DAA_SCORE opcode | Activates opcode `0xc0` for covenant-gated input DAA score | Resolve Qaspa's reserved legacy `0xc0` semantics and full opcode map before reusing |
| `596f37c2` — covenant RPC conversion and Rothschild tooling | Completes RPC-to-core output `CovenantBinding` preservation and adds hidden, disabled-by-default covenant/version randomization to the existing Schnorr load generator; it does not define transaction v1 | DEFER with the covenant RPC/wallet bundle; require both conversion directions, Qaspa protobuf allocation and a strict-PQ-compatible generator |
| `12db0f35` — PSKT non-SIGHASH_ALL flag | Adds explicit CLI flag for non-SIGHASH_ALL PSKT signing and displays selected sighash type | Not a default MVP need; require explicit opt-in UX, signer authorization rules, malicious PSKT vectors and independent wallet review |

### Additional opcode collision at 0xc0

The opcode map has a second Toccata collision, separate from the `0xc4` candidate:
- Qaspa baseline `d32b0316` reserves `0xc0` as `OpTxInputBlockDaaScore`.
- Upstream Toccata activates `0xc0` as covenant-gated `OpTxInputDaaScore`.

Do not assume that the shared byte is semantically compatible because Qaspa currently reserves it. A script containing `0xc0` has different behavior across the two maps once upstream activates it. The protocol plan must allocate/activate opcode meanings by an explicit script version or chain activation and include legacy script replay vectors.

### Updated ledger progress

- 42 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 327 rows remain unreviewed.


## 24. RPC handler and generated-converter follow-through

Three more gRPC overlap paths were inspected to ensure the protobuf collision is not treated as a schema-only concern:

| Overlap path | Confirmed difference | Required reconciliation |
|---|---|---|
| `rpc/grpc/server/src/request_handler/factory.rs` | Qaspa dispatches script-version UTXOs, view tags and ML-DSA anchor/delegation methods; upstream dispatches address-v2/covenant UTXOs, block reward info and SeqCommit proof | Keep both handler sets after field-number reconciliation; test every oneof request reaches the correct handler |
| `rpc/grpc/core/src/convert/message.rs` | Qaspa converters validate and encode view-tag/script-version/ML-DSA messages; upstream converters encode covenant/address-v2/reward/SeqCommit fields | Preserve Qaspa payload validation and privacy/PQ messages; add upstream fields with round-trip and malformed-input vectors |
| `rpc/grpc/core/src/convert/kaspad.rs` | Qaspa registers its ML-DSA/stealth request/response conversion macros; upstream registers Toccata covenant/SeqCommit methods | Register both complete method sets after proto tags are fixed; assert every request/response has a conversion and handler |

This makes the RPC migration dependency explicit: proto field-number allocation, generated message variants, request/response conversion, server dispatch and client registration are one atomic API compatibility package. Updating only `messages.proto` would leave clients or server dispatch inconsistent.

### Updated overlap progress

- 22 of 141 overlap paths now have source-level review status and explicit dispositions.
- 119 overlap paths remain `NOT_REVIEWED`.


## 25. P1 resource-bound finding in the Qaspa script-version UTXO cursor

A separate source review of Qaspa's custom RPC serialization found a potentially remote memory-allocation denial of service in the Qaspa-specific `GetUtxosByScriptVersion` cursor.

### Source-confirmed behavior at Qaspa master `d32b0316`

- `rpc/core/src/model/message.rs:1558–1587` defines `RpcScriptVersionCursor`.
- Its deserializer reads an untrusted `u32 key_len` and immediately allocates `vec![0u8; key_len]` before calling `read_exact`.
- `rpc/wrpc/server/src/service.rs:16,149` sets the maximum WebSocket message size to 128 MiB. This frame limit does not constrain the declared cursor key length to the number of bytes actually present in the frame.
- A small frame can therefore carry a 4-byte length prefix such as `u32::MAX`; if the cursor deserializer is reached, it attempts a multi-gigabyte allocation before `read_exact` returns an EOF/error.
- The cursor is consumed by the Qaspa `GetUtxosByScriptVersion` RPC path; the service clamps the result limit to 10,000 but does not clamp the serialized cursor-key length.
- The index key format in `indexes/utxoindex/src/stores/indexed_utxos.rs` is: 2-byte script version + 8-byte script length + script bytes + 36-byte outpoint. With Qaspa's 10,000-byte maximum script public key, a structurally valid cursor key is between 46 and 10,046 bytes.

This is a source-confirmed unbounded-allocation pattern. Its exact remote reachability through each enabled wRPC deployment must be demonstrated in the implementation E2E, but it must be treated as a P1 hardening task before exposing the script-version cursor to untrusted clients.

### Required correction and tests

1. Reject `key_len < 46` or `key_len > 10_046` (or derive both bounds from the canonical key format and consensus maximum) **before allocating**.
2. Use checked conversions and a bounded read; do not rely on the WebSocket/gRPC outer frame limit as the only bound.
3. Test the minimum valid 46-byte key, the maximum valid 10,046-byte key, one byte below/above both bounds, truncated key data and `u32::MAX`.
4. Add a wRPC integration test that submits a short frame with a huge declared key length and proves the connection receives a bounded protocol error without large allocation, panic or process termination.
5. Ensure gRPC/WRPC and the custom Rust serializer agree on the maximum cursor length and error behavior.
6. Audit all other dynamic-length RPC fields (`Vec`, `String`, optional byte arrays and nested collections) against the actual `workflow_serializer`/Borsh decoding path. Do not assume the manual cursor deserializer and generic collection decoders have identical allocation behavior; add a bounded per-message allocation budget where the shared decoder needs it.

**Disposition:** P1, Qaspa-specific API hardening. The pre-allocation 46–10,046-byte bound, embedded script-length validation and six unit tests are now implemented on PR #20 HEAD `dd3225b6aae7c9ecad006867a87920d0ae657221`. The exact-head Rust workflow `47455505296` remains queued, so this is implemented-but-unverified. A live wRPC malformed-frame integration test and the wider dynamic-length decoder audit remain open. It does not change consensus rules or upstream merge selection.

**Implementation update (2026-12-05):** PR #20 now contains a source-level correction in `rpc/core/src/model/message.rs`: it rejects script-version cursor lengths outside the canonical 46–10,046-byte key bounds before allocating, verifies the embedded script length against the actual payload, and adds six unit cases for `u32::MAX`, oversized, malformed, truncated and min/max valid keys, including rejection through the public `GetUtxosByScriptVersionRequest` decoder. The new Rust checks are pending on PR #20 HEAD `f04d27cb7ff52e372c4ceaa96400d34c9cc36592`; this does not yet replace the planned live wRPC malformed-frame E2E or broader dynamic-length decoder audit.

### Updated overlap progress

The existing `rpc/core/src/model/message.rs` overlap disposition now records this additional resource-bound finding. The reviewed-path count remains 22 of 141; this adds a new acceptance gate to one already reviewed path, not a newly reviewed path.


## 26. Pool adapter is not yet an independent Qaspa/PQ payout path

The current-master audit update in PR #20 adds a useful, source-grounded qualification of the restored pool. Direct source inspection at Qaspa master `d32b0316` confirms:

- `services/pool/src/network/qaspa-adapter.ts`, blob `41330948ae3ae7f6a34ebf8ea34cb81e19759dca`:
  - maps `mainnet` to `kaspa:`, `testnet` to `kaspatest:`, and `devnet` to `kaspadev:`;
  - `isReady()` calls `getServerInfo()` and returns only `info.isSynced`; it does not compare a configured Qaspa genesis hash or immutable chain ID;
  - `validateAddress()` accepts the stealth-address predicate or checks only the generic prefix and a minimum string length; it does not perform full network-bound address decoding.
- `services/pool/src/payment-main.ts`, blob `d79c3c4febd4096f290a41f4628edb659d43b604`, conditionally starts the stealth payout processor when `stealthPayoutsEnabled` is enabled.
- The restored pool README now correctly labels its current adapter as Kaspa-compatible development behavior, not an independent Qaspa chain or a PQ invoice payout path.

**Disposition:** pool payouts must remain disabled/deferred for an independent Qaspa PQ mainnet until the adapter:
1. uses a unique Qaspa NetworkId/HRP and validates a cryptographic chain identity (genesis hash or immutable chain ID) returned by the node, not merely `isSynced`;
2. fully decodes and validates destination addresses for the configured network; no prefix/length-only acceptance;
3. uses the approved one-time ML-DSA key-hash invoice and production PQ signer/mass estimator, not the inherited classical stealth/Schnorr spend path;
4. proves pool batch reservation, payout idempotency, reorg handling, maturity, fee/mass selection and wallet restore with multi-node E2E.

If the initial MVP uses solo mining through the Stratum Bridge, keep the pool outside that MVP and do not claim pool payout support. If pooled payouts are enabled, this becomes a P0 launch gate.

This finding does not require rewriting the pool now. It prevents the migration plan from treating restored source presence or a successful `isSynced` check as independent-chain/PQ qualification.


## 27. Dependency review and a confirmed Qaspa BIP32 equality bug

Six additional upstream commits were inspected and dispositioned:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `4969c6c3` — dependency and optional-RPC-Serde refresh | Replaces lock/casting APIs, updates tonic/prost, Prometheus and other dependencies, and adds explicit optional hex/null RPC Serde; RocksDB is unchanged | ADAPT independently scoped compatibility slices with Qaspa RPC/PQ, transport teardown/reconnect and metrics tests. The lock graph has 118 added, 80 removed and 76 changed common package identities; do not replay it wholesale or infer advisory closure from the commit subject |
| `5417ed03` — chacha20 0.10.2 | Lockfile-only crypto dependency update | Compare Qaspa's resolved version and affected dependency path; port only if Qaspa is affected, then run crypto_box and serialization vectors |
| `68cf8a51` — upstream master dependency refresh | Broad current-upstream dependency update | Audit the exact Qaspa ML-DSA prerelease, signature trait, tonic/prost, RocksDB and target-specific feature graph; upstream master is not one safe dependency bump |
| `778b21e2` — defensive guards and package v2.0.1 | Bumps workspace package versions, not RPC/P2P protocol numbers; adds compressed-parent, trusted-body/proof/IBD, outpoint, message-count and arithmetic guards | ADAPT applicable independent guards with Qaspa wire/PQ behavior preserved; DEFER Toccata-dependent checks with their protocol bundle and adapt newer string APIs to MSRV 1.88 |
| `2ea8e9d1` — RocksDB LowIo preset | Adds a per-DB memtable budget scaled from 1 GiB and clamped to 256 MiB..1 GiB, plus a separate scaled block cache with 64 MiB minimum and no upper clamp; this is not one 1 GiB process budget | DEFER until target-hardware IO/durability benchmarks and aggregate active/staging/index memory bounds qualify the optional preset |
| `c7d73f25` — BIP32 XPrv equality | Fixes a one-line constant-time equality bug | Port as a bounded correctness fix; Qaspa has the exact same defect |

### Confirmed Qaspa BIP32 bug

At Qaspa master `d32b0316`, `wallet/bip32/src/xprivate_key.rs:142–150`, `ct_eq(&self, other)` creates both temporary key buffers from `self.to_bytes()`. The second buffer must come from `other.to_bytes()`. As written, the secret-key byte comparison always compares the key with itself; two different extended private keys with matching metadata can therefore compare equal.

Upstream commit `c7d73f25` fixes this exact line. This is a small, independent correctness fix and should not wait for the Toccata consensus bundle.

Required tests:
- identical extended private keys compare equal;
- keys with matching depth/parent fingerprint/child number/chain code but different private key bytes compare unequal;
- metadata differences still compare unequal;
- temporary key buffers remain zeroized;
- test the public equality path and the constant-time trait implementation.

**Disposition:** PORT this bounded bug fix with its regression tests. **Implementation update (2026-12-05):** PR #20 now includes the one-line `other.to_bytes()` correction and a regression test holding all metadata equal while varying only the private-key bytes. CI is pending on PR #20 HEAD `f04d27cb7ff52e372c4ceaa96400d34c9cc36592`; do not mark the finding fully closed until the Rust test/lint workflow passes.

### Updated ledger progress

- 48 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 321 rows remain unreviewed.


## 28. Sixth bounded upstream review batch: compute budget, coinbase version and runtime metering

Four additional upstream commits were inspected and assigned explicit dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `2aec19db` — EngineContext SeqCommit accessor | Fixes `with_reused` dropping the SeqCommit accessor when upgrading reused sighash values | Qaspa baseline does not yet have this Toccata EngineContext; preserve this invariant when porting the coherent covenant/SeqCommit engine, not as a standalone cherry-pick |
| `a97d238f` — compute budget input mass | Adds `compute_budget` to transaction inputs, version-dependent mass, script-unit pricing and v1 sighash/PSKT/client serialization | Defer as a protocol-wide mass/txid/PSKT/RPC bundle; add Qaspa ML-DSA CPU and transaction-size vectors |
| `42282a2f` — coinbase transaction v1 | Switches coinbase transaction version after upstream covenant activation | Do not copy upstream activation or coinbase version; define Qaspa behavior from its own approved activation and replay vectors |
| `2eca0d00` — runtime resource meter | Replaces the sigop counter with a versioned script-unit resource meter and changes engine API/error semantics | Preserve Qaspa's current ML-DSA sigop enforcement; adapt only with a versioned Toccata resource policy and DoS benchmarks |

This batch confirms that compute-budget mass is not a local struct-field addition: it changes transaction input encoding, signature hash commitments, PSKT, wallet/client serialization, runtime execution metering and coinbase version selection. It must remain one coherent protocol package.

### Updated ledger progress

- 52 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 317 rows remain unreviewed.


## 29. Fifth source-level overlap batch: UTXO index, processor cache and RocksDB budgets

Three more overlap paths were inspected at both baseline refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `indexes/processor/src/processor.rs` | Qaspa adds `StealthAnchorHintCache`, an in-memory `DashMap<(txid,index),String>` with insert/get and no eviction/clear; upstream has no equivalent | Audit all call sites and lifecycle. If active, bound it with LRU/TTL or block/reorg cleanup, metrics and memory-cap tests; if unused, remove or keep dormant |
| `indexes/utxoindex/src/stores/store_manager.rs` | Qaspa exposes script-version UTXO cursor queries; upstream adds covenant-ID store, separate tips, backfill and independent reset | Preserve Qaspa script-version API; add covenant index with crash-safe backfill, independent recovery, tip consistency and reorg tests; preserve cursor length bounds |
| `database/src/db/conn_builder.rs` | Qaspa names WAL subdirectories with the DB basename plus a DB-path hash; upstream uses the basename alone and adds build_readonly with an existence check, create_if_missing(false) and fallible read-only open. Budget fields and preset application are shared | Preserve Qaspa path-based WAL separation and explicit cache/memory/FD budgets; test same-basename databases under a shared WAL root. Review the read-only API separately from preset-policy changes in rocksdb_preset.rs |

### StealthAnchorHintCache resource-risk qualification

The Qaspa source defines a `DashMap` keyed by every `(txid, output_index)` and exposes only `insert` and `get`; the inspected type has no eviction, TTL, clear or capacity bound. This is a source-confirmed unbounded data structure, but not yet a proven remotely triggerable leak because the full call-site lifecycle has not been established. The implementation campaign must trace every registration/read call and determine whether entries are bounded by active chain state or grow with all historical stealth outputs. Do not blindly port or expand this cache. If it is needed, define a bounded retention policy and prove reorg behavior; otherwise remove the unused cache.

### Updated overlap progress

- 25 of 141 overlap paths now have source-level review status and explicit dispositions.
- 116 overlap paths remain `NOT_REVIEWED`.


## 30. Seventh bounded upstream review batch: WASM/API compatibility and build tooling

Seven more upstream commits were inspected and assigned dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `580fa8b5` — WASM mempool request typings | Makes two booleans required in the generated TypeScript declarations for both mempool-list and address-filtered requests and adds an example; Rust decoding/protocol behavior is unchanged | ADAPT typings and callers to the existing Qaspa `from_value`/mandatory-Serde-bool contract; this is not a newly required runtime field or new endpoint |
| `cfafeb4c` — WASM transaction JSON | Adds the legacy `mass` alias to upstream `storage_mass`, defaults `compute_budget` in numeric/string representations and adds an optional TypeScript field plus a v0 JSON regression | Adapt compatibility in the reverse direction for Qaspa's retained `mass` field, with numeric/string and old/new round-trip vectors; defer tx-v1 compute-budget fields with their owning package |
| `2d7d5ec0` — build metadata isolation | Moves Git-version build logic into a dedicated crate to reduce Cargo rebuild invalidation | Adapt only if Qaspa clean-build measurements show a benefit without changing version metadata |
| `d5205cc7` — Alpine Rust 1.91 | Bumps Docker Alpine toolchain | Defer until Qaspa MSRV, native/WASM targets, linker and service Docker builds are verified |
| `f1d1a1ae` — pinned ZK verifier update | Pins Arkworks/RISC0 versions, retains RISC0 verification and public `zk_deps`, rejects empty Groth16 gamma data, validates Merkle digests and moves STARK seals to raw u32 with field checks delegated to the upgraded verifier; only unused root entries disappear | DEFER the absent verifier/acceptance package with later arity hardening and independent proof/error/charging vectors; do not describe it as RISC0 removal |
| `da2a3d13` — unsigned integer right-shift coverage | Replaces two erroneous `overflowing_shl` test calls with `overflowing_shr`; Qaspa retains this coverage defect | Port this bounded regression correction and run the integer test suite; production math code is unchanged |
| `b2d8759c` — Rothschild user-lane load generation | Adds `--lps`, sampled lane/gas distributions, version-dependent compute commitments and a VCCv2 example; it does not change mempool admission or fee policy | DEFER the workload tool with the chosen Qaspa transaction-v1/lane/mass feature and PQ-compatible signing; test randomized-version validity separately |

### Storage mass JSON compatibility detail

Qaspa's numeric/string serializable transaction models retain `mass` and default a missing value. Upstream's updated WASM transaction model uses `storageMass` while accepting legacy `mass` as an alias. Accepting `storageMass` in Qaspa is a reverse adaptation, not direct replay of the upstream patch. During client/API synchronization, accept both spellings deliberately and prove that:
- legacy `mass` input still round-trips;
- upstream `storageMass` input populates the intended storage-mass field;
- output does not silently zero a nonzero value;
- Qaspa compute/transient mass remains separate and is not overwritten by storage mass.

### Updated ledger progress

- 59 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 310 rows remain unreviewed.


## 32. Qaspa-side ScriptClass divergence is a storage compatibility boundary

`crypto/txscript/src/script_class.rs` is **not one of the 141 same-path overlap entries**: at the pinned common base `3be6630f` and upstream HEAD `68cf8a51`, its blob is still `9d9b84b7`; Qaspa HEAD `d32b0316` has changed it to blob `ddd8c425`. This is a Qaspa-side divergence, discovered during the wider compatibility review, not an additional overlap path. Qaspa's ScriptClass contains direct ML-DSA and stealth classes, while upstream Toccata adds covenant/authorization classes. ScriptClass is serialized and participates in index/API behavior; its variant discriminants are therefore not cosmetic enum ordering.

Required reconciliation:
- preserve all existing Qaspa discriminants and their historical decoding;
- append the new compact ML-DSA key-hash class and any approved Toccata covenant classes without inserting/reordering existing variants;
- add Borsh/serialization round-trip vectors for every old and new variant;
- test reading existing index/database records after the enum extension;
- ensure `ScriptClass::from_script`, mempool standardness, wallet selection, indexer and RPC converters agree on the same class.

### Updated overlap progress

- The overlap manifest currently has 35 of 141 source-reviewed paths; 106 remain `NOT_REVIEWED`.
- ScriptClass is separately tracked as a Qaspa-side semantic divergence. `wallet/core/src/wallet/mod.rs` is a same-path overlap and is counted within the 141-path overlap set; its master/delegation evidence is maintained in `overlap-paths.tsv`.


## 33. Wallet mass, PSKT and signer review outside the overlap set

Three wallet paths were inspected at the exact common-base, Qaspa and upstream refs and recorded in `sync-inventory/non-overlap-source-review.tsv`. They are deliberately not counted among the 141 same-path overlaps:

| Path | Tree relationship | Source finding | Disposition |
|---|---|---|---|
| `wallet/core/src/tx/mass.rs` | Qaspa is byte-identical to common base; upstream changed | Qaspa still hard-codes `SIGNATURE_SIZE=66`, a 148-byte P2PK spend estimate for dust, and sigop-count-only input compute mass. Upstream adds compute/transient/storage dimensions and compute commitments, but its generic `SIGNATURE_SIZE` remains 66 bytes | Do not claim either calculator is PQ-wallet-safe. Add script-class-specific ML-DSA witness size and verification CPU cost, then prove fee/dust/mass parity against consensus |
| `wallet/pskt/src/convert.rs` | Qaspa is byte-identical to common base; upstream changed | Qaspa PSKT conversion carries only `sig_op_count`; upstream adds `compute_budget` to transaction input mass but explicitly leaves v1 `ComputeCommit::ComputeBudget` PSKT support as TODO | Defer with tx-v1/compute-budget activation; require v0/v1 round-trip, malformed mass-variant and sighash commitment vectors |
| `wallet/core/src/tx/generator/signer.rs` | Qaspa changed; upstream remains byte-identical to common base | Qaspa adds optional partial signing for stealth inputs; both Qaspa and upstream still use `sign_with_multiple_v2` (Schnorr) for generic wallet signing | Preserve the classical partial-sign lane, but add typed script-class-aware ML-DSA signing with fail-closed no-downgrade |

`wallet/core/src/wallet/mod.rs` is a same-path overlap: both Qaspa and upstream changed the common-base file. Its source disposition and master/delegation evidence are recorded in `overlap-paths.tsv`; an earlier duplicate entry in `non-overlap-source-review.tsv` has been removed. Qaspa's ML-DSA master account can decrypt/unlock a master seed and sign delegation metadata for stealth accounts; that is key custody/delegation functionality, not a normal ML-DSA transaction spend account. The current generic signer remains Schnorr, and UTXO discovery/account selection still follows the legacy address-based path. Preserve the master/delegation lifecycle, but do not treat it as proof of PQ spend readiness.

### Wallet qualification implications

Before calling the wallet ready for Genesis v1 PQ receive/spend, one coherent E2E must prove:
1. compact key-hash address creation/decoding bound to an immutable Qaspa network identity;
2. UTXO discovery for that script class and safe account selection;
3. ML-DSA key loading, context/domain binding, signing and signature-script/witness construction;
4. script-class-specific unsigned mass, dust and fee estimation matching consensus;
5. PSKT serialization/round-trip if PSKT is in the supported client path;
6. coinbase or test-funding receipt, maturity, spend, peer confirmation, restart/restore and reorg behavior.

### Review accounting

- The 141-path overlap ledger currently stands at 35 reviewed / 106 unreviewed.
- The separate non-overlap source-review sidecar contains 6 reviewed paths: 2 upstream-only wallet deltas and 4 Qaspa-side deltas (generic signer, test-only stealth notification helper, ML-DSA master wallet/delegation, and BIP39 entropy provenance).
- The commit ledger currently stands at 65/369 reviewed (52 upstream, 13 Qaspa); these sidecar reviews do not inflate commit or overlap counts.


## 34. Sixth source-level overlap batch: WASM addresses, ScriptBuilder, wRPC lifecycle and covenant index

Five more overlap paths were inspected at both pinned baseline refs and assigned dispositions:

| Path | Source-confirmed difference | Safe disposition |
|---|---|---|
| `crypto/addresses/src/wasm.rs` | Qaspa adds fallible `Result` constructor/setPrefix, `toStringQaspa` aliases and rejects stealth-prefix/version mismatches; upstream panics on invalid constructor/prefix and has no Qaspa aliases | Preserve typed JS errors and alias round trips; add network-bound decode vectors for the new Qaspa key-hash address |
| `crypto/txscript/src/script_builder.rs` | Qaspa uses static script/element limits; upstream adds `EngineFlags` storage and an explicit `add_data_with_push_opcode` API | Preserve Qaspa's 2,500-byte element policy until a versioned activation is approved; port explicit push encoding only with byte-for-byte script vectors and full opcode-map review |
| `rpc/wrpc/server/src/service.rs` | Qaspa logs bind/listen failure and exits the detached serve task while the outer service and separate shutdown waiter can remain alive; upstream panics inside the spawned serve task | Neither supplies a typed readiness result. Propagate bind/serve failure to the supervisor and shutdown path, and join the serve task; an outer service waiting for shutdown does not prove that a listener is healthy |
| `rpc/wrpc/client/src/client.rs` | Qaspa returns typed `WebSocketError` for missing resolver NetworkId/configuration; upstream panics | Preserve fallible errors; test missing URL, missing NetworkId, resolver failure, reconnect and network mismatch |
| `indexes/utxoindex/src/index.rs` | Qaspa indexes script-version UTXOs; upstream adds optional covenant-index startup migration, per-update diffs/tips and resync persistence | Keep covenant indexing opt-in until DB migration, crash interruption, independent reset, tip consistency, reorg and restart E2E pass |

### wRPC server lifecycle readiness gap

The Qaspa wRPC `serve()` method spawns a detached serve task and a separate shutdown waiter. A bind or listen failure is logged and the serve task exits, but the `AsyncService::start` future continues waiting for shutdown without receiving that failure. The supervisor can therefore believe the service is running when no wRPC listener is available. Upstream panics inside the spawned serve task on bind/listen errors; that also does not provide a typed startup/readiness result to the supervisor.

Required behavior: return or publish a typed startup/serve result, propagate bind/listen failure to service readiness and shutdown, and test port-in-use, invalid bind address, unexpected listener termination and graceful shutdown. The RPC cursor allocation bound in §25 remains an independent P1 request-decoder gate.

### Updated overlap progress

- 31 of 141 overlap paths now have source-level review status and explicit dispositions.
- 110 overlap paths remain `NOT_REVIEWED`.


## 35. ML-DSA secret-lifetime hardening in PR #20: useful, but storage boundary remains open

Source review of `crypto/mldsa/src/keypair.rs`, `crypto/mldsa/src/master.rs`, `wallet/keys/src/keypair_mldsa.rs`, `wallet/core/src/storage/keydata/data.rs` and `wallet/core/src/wallet/mod.rs` confirms:

- `SecretKey` deliberately does not implement `Clone` or `Debug` and zeroizes its owned byte vector on drop. PR #20 removes the manual `Clone` implementation from the crypto `MlDsaKeypair` and the `Clone` derive from the wallet-level wrapper.
- PR #20 removes `Clone` from `MasterSeed`; the crypto seed has an explicit `Zeroize`/`Drop` implementation.
- `try_generate_keypair` wraps the random 32-byte entropy seed in `Zeroizing`, including the RNG-error path.
- `keypair_from_seed_bytes` wraps both its copied 32-byte seed and converted `ml_dsa::Seed` in `Zeroizing`; it constructs `SigningKey` directly instead of the pinned RustCrypto `KeyPair` wrapper that retains a raw seed without `ZeroizeOnDrop`.
- The `ml-dsa` dependency enables its `zeroize` feature; compile-time assertions cover `Seed`, `SigningKey` and `ExpandedSigningKey` for all three parameter sets. The expanded secret-key encoding is explicitly zeroized after copying into the owned `SecretKey`, which zeroizes on drop.
- `derive_keypair_from_seed` now holds the HKDF-derived 32-byte signing seed in `Zeroizing`. `MlDsaKeypair::derive_master_seed_from_bip39` holds the 48-byte HKDF output in `Zeroizing`, including error returns. The wallet's BIP39 root seed is also guarded with `Zeroizing`.
- `MlDsaMasterPayload::decrypt_seed` returns `Zeroizing<Vec<u8>>`; `MasterSeed::from_slice` copies into a `MasterSeed` whose drop zeroizes. The wallet's only in-repo `MasterSeed::into_bytes` call wraps the returned array in a mutable local and explicitly zeroizes it after encrypting the seed with the wallet secret.
- The crypto `SecretKey`/`MlDsaKeypair` and `MasterSeed` still expose generic Serde serialization of plaintext secret bytes; `MasterSeed` also supports optional Borsh serialization. This is not encryption. A repository search found no in-repo `serde_json`/`to_value` callsite serializing these key types, but the public trait implementations remain an accidental-exposure surface for downstream callers.

**Disposition:** keep the Clone removal, zeroizing guards, direct SigningKey construction and upstream zeroize feature. Do not claim the wallet secret-storage boundary is fully qualified until the generic plaintext serialization surface is either removed/gated or all allowed callers are proven to serialize only inside an authenticated encrypted envelope. Add tests for encrypted-store round-trip, wrong-password/tampered backup rejection, lock/drop behavior, and no raw key serialization in logs/IPC/backup. This is separate from the missing typed ML-DSA transaction signer and PQ fee/mass estimator; zeroizing a master key does not prove the wallet can spend a PQ UTXO.


## 36. Seventh source-level overlap batch: Kaspad configuration, mining manager and mempool policy

Four more same-path overlaps were inspected and assigned explicit dispositions:

| Path | Source-confirmed difference | Safe disposition |
|---|---|---|
| `kaspad/src/args.rs` | Upstream adds `covenant_index` (default false) and optional `ua_rule`; Qaspa lacks both | Add covenant-index CLI/config only with the optional index migration gate; treat user-agent rules as optional peer policy, not required sync scope. Both still map only generic Mainnet/Testnet/Devnet/Simnet; Qaspa needs its own immutable chain identity |
| `kaspad/src/daemon.rs` | Qaspa retains legacy pinned-key DB upgrade detection and computes the retention estimate with integer arithmetic before casting to f64. Upstream adds preset-derived RocksDB memory budgets, checked_div(...).unwrap(), and floating-point sum/product arithmetic | Preserve Qaspa legacy DB compatibility and FD-budget fallback. Evaluate retention arithmetic with input/boundary checks; checked_div followed by unwrap still requires a nonzero divisor. Qualify memory budgets/LowIo separately from migration/reset behavior |
| `mining/src/manager.rs` | Qaspa feerate estimator uses `maximum_mass_per_block`; upstream adds lane limits and derives estimates from `mempool_mass_cofactors.reference` | Defer with multidimensional mass, per-lane gas, relay-fee and tx-v1 activation; do not port the estimator alone |
| `mining/errors/src/mempool.rs` | Upstream adds coinbase/impossible-outpoint errors and reshapes compute/transient/storage/gas errors; Qaspa has explicit non-stealth input/output policy errors | Port the bounded coinbase mempool guard; preserve Qaspa stealth policy; defer enum/fee-policy restructuring with the Toccata mass/gas bundle |

### RocksDB memory-budget distinction

Qaspa's `ConnBuilder` already has a `mem_budget` field and defaults it to 64 MiB, but the current `kaspad::configure_rocksdb` path returns only preset/cache/WAL settings and does not pass a preset-derived budget. Upstream calculates `preset.mem_budget(ram_scale)` and applies it to meta/consensus DB builders. This is a resource/performance configuration difference, not a reason to copy the optional LowIo preset. First measure aggregate memory across meta, consensus and UTXO-index databases under IBD, steady state, pruning and concurrent compaction; then set explicit per-database budgets and test the total process ceiling.

### Notification test-helper clarification

The Qaspa-side `notify/src/notification.rs` delta is separately tracked in `non-overlap-source-review.tsv`, not the 141-path overlap ledger. `StealthUtxosChangedNotification` appears only inside `notify::notification::test_helpers::TestNotification`; the production `EventType`, `Scope` and subscription API do not expose a stealth-UTXO event. It is test scaffolding, not a live wallet notification feature. If a production stealth/PQ notification is required, implement and test the entire event/scope/subscription/RPC path, including reorg semantics.

### Updated review accounting

- 35 of 141 overlap paths have source-level review status and explicit dispositions; 106 remain `NOT_REVIEWED`.
- The separate non-overlap sidecar now has 4 reviewed paths (3 wallet paths and the Qaspa-side notification test helper).
- The commit ledger remains 59 of 369 reviewed; these source-path reviews do not change the commit count.


## 37. Eighth bounded upstream review batch: SMT IBD/pruning and UTXO API

Five more upstream commits were inspected and assigned explicit dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `3a8e9f00` — UTXO script-key preallocation | Fixes `Vec::with_capacity` to reserve the existing 8-byte script-length prefix in `ScriptPublicKeyBucket` | Qaspa/common-base already encode the length but omit it from capacity. Port this one-line allocation optimization; do not confuse it with the separate unbounded RPC cursor allocation in §25 |
| `9fd35342` — SMT IBD blue-score correctness | Changes streaming import to persist collapsed leaves/internal branches at their actual lane/max-descendant blue score, rather than one pruning-point blue score | Qaspa baseline has no `consensus/smt-store` streaming-import subsystem. Defer with KIP21/SeqCommit; if adopted, this is a consensus/storage correctness gate with export/import, historical branch-version, pruning and interrupted-IBD vectors |
| `08d41eb5` — SMT pruning work bound | Bounds per-block SMT pruning work by maximum touched tree depth and changes structural score-index semantics | Defer with the same SMT/SeqCommit store bundle; require adversarial touched-lane sets, pruning time/memory ceilings and restart/reorg tests |
| `d2901794` — genesis pruning-point anticone guard | Returns an explicit error when local pruning point is genesis before calculating anticone/trusted data | Qaspa has the same method without the guard at `consensus/src/processes/pruning_proof/mod.rs:356–372`. Port this bounded correctness guard and test genesis, insufficient-depth and normal non-genesis cases |
| `7cc22fea` — DAA-paginated UTXO API | Adds a DAA-score-keyed UTXO index and paginated/cursor API across Rust/gRPC/wRPC/WASM/CLI | Defer as a coherent index/API feature. Its gRPC oneof tags 1120/1121 collide with Qaspa's `ListMldsaDelegations` request/response; renumber/version protobuf first and add stable pagination/reorg/cross-client vectors |
| `530402be` — daemon UTXO notification stabilization | Starts multi-listener clients before maturity mining, waits for final BlockAdded/DAA notifications on both nodes and drains stale notifications before fresh UTXO assertions | Qaspa had the same late-subscription race. PR #20 ports the readiness barrier and DAA drain to the root daemon integration test; this is test reliability hardening, not a production consensus change |

### Distinguish three different UTXO resource issues

The source review now distinguishes:
1. **Index key capacity:** Qaspa already stores the 8-byte script length in the index key; upstream `3a8e9f00` only fixes the capacity reservation by adding those 8 bytes. This avoids an extra Vec reallocation.
2. **RPC cursor length:** Qaspa's `RpcScriptVersionCursor::deserialize` still allocates from an untrusted `u32` before enforcing the 46–10,046 byte key bounds. This remains a P1 API hardening gate (§25).
3. **DAA-paginated index/API:** upstream `7cc22fea` is a new index/query feature, not a fix for either of the above. It also collides with Qaspa's current protobuf tags 1120/1121.

### Confirmed Qaspa genesis pruning-point edge case

At Qaspa master `d32b0316`, `get_pruning_point_anticone_and_trusted_data()` reads the local pruning point and immediately proceeds to cache/depth/anticone handling. Upstream `d2901794` adds an early `pp == genesis_hash` rejection. Qaspa should port this guard as a small consensus correctness fix; do not compute or cache a pruning-point anticone while the local pruning point is genesis.

### Updated ledger progress

- 65 of 369 commit rows now have explicit reviewed status/disposition/evidence (52 upstream, 13 Qaspa); 304 remain unreviewed.

## 38. ML-DSA-44 security category must account for BIP39 source entropy

A source cross-check found a concrete gap between the wallet's accepted mnemonic lengths and the PR #20/NIST security note:

- `wallet/bip32/src/mnemonic/phrase.rs` at Qaspa `d32b0316` defines `Entropy16` for `WordCount::Words12` and `Entropy32` for `WordCount::Words24`. The 12-word path therefore starts with 128 bits of entropy; the 24-word path starts with 256 bits.
- `wallet/flutter/packages/features/onboarding/onboarding_domain/lib/src/usecases/generate_mnemonic_usecase.dart` defaults to 24 words, but exposes `wordCount` as a caller-selectable argument. The Rust mnemonic implementation accepts both 12 and 24 words.
- `wallet/keys/src/keypair_mldsa.rs` at Qaspa `d32b0316` derives an ML-DSA master seed from a fixed 64-byte BIP39 root seed and account index. That 64-byte PBKDF2 output length does not reveal or increase the original mnemonic entropy; `from_bip39_root_seed` has no word-count/entropy-provenance input.
- The PR #20 wallet documentation records the FIPS 204 / NIST IR 8547 constraint that ML-DSA-44 Category 2 requires at least 192-bit approved-RBG security strength. A 12-word BIP39 source has only 128 bits of entropy and cannot substantiate that Category 2 claim merely because HKDF expands its root seed to 48 bytes.

**Disposition:** do not infer Category 2 strength from the ML-DSA-44 parameter set, 64-byte BIP39 seed buffer, or 48-byte derived `MasterSeed`. Before making a Category 2 claim for wallet-created PQ accounts, require verifiable source entropy of at least 192 bits (the existing 24-word/256-bit mnemonic path is the available BIP39 option), or generate a separate independent CSPRNG master seed with sufficient entropy and encrypt/back it up as wallet key material. If 12-word mnemonics remain supported for PQ accounts, persist entropy provenance and explicitly avoid a Category 2 claim for those accounts.

Required E2E/regression coverage:
1. 12-word and 24-word mnemonic imports preserve their entropy-strength classification through wallet creation and restore.
2. ML-DSA master account creation either rejects 12-word provenance for Category 2 or records the lower classification.
3. A separately generated PQ master seed is backed up, restored and deterministically reproduces the same key/anchor without leaking plaintext seed material.
4. UI and API never label an account Category 2 solely from `MlDsaLevel::Level2`; classification must include key-generation entropy provenance and the approved RBG policy.

This is a wallet key-provenance gate, not a consensus parameter change. It does not alter the chosen ML-DSA parameter set or imply that a 24-word mnemonic alone proves the deployed RBG/entropy-source certification.

## 39. Sixth source-level overlap batch: consensus DB flags, WASM model compatibility and mempool policy

Four more overlap paths were inspected at both exact baseline refs and assigned explicit dispositions:

| Overlap path | Confirmed source difference | Safe disposition |
|---|---|---|
| `consensus/src/consensus/mod.rs` | Upstream persists a separate `pruning_smt_stable_flag` during transitional DB upgrades and resets it for staging consensus; Qaspa currently tracks only UTXO stability | Defer with SMT commitment/pruning and IBD/trusted-data. Do not add a default-true flag without DB migration, crash recovery and the invariant that UTXO stability implies SMT stability |
| `consensus/client/src/transaction.rs` | Upstream adds `storageMass` while accepting legacy `mass`; Qaspa has only `mass`. Qaspa returns structured errors for malformed subnetwork IDs, while upstream's setter panics on invalid values | Add backward-compatible `storageMass` alias/round-trip vectors, but preserve Qaspa's fallible validation. Do not import panic-on-invalid-input behavior. Compute-budget/v1 remains deferred |
| `consensus/client/src/utxo.rs` | Upstream adds optional `covenantId` to UTXO JS/Serde conversions; Qaspa has no field | Add only with versioned client/wire compatibility, old JSON defaults, round-trip vectors and matching index/RPC support |
| `mining/src/mempool/config.rs` | Qaspa defaults to stealth-only inputs/outputs and a 1,000 sompi/kg relay fee; upstream removes that policy, uses 100,000 sompi/kg and adds multidimensional mass/lane limits | Preserve Qaspa privacy policy and economics; redesign only with an approved PQ/privacy model, Qaspa-specific fee benchmarks and atomic mempool/block/wallet mass activation |

### Compatibility and security implications

- The new SMT stability bit is persistent consensus metadata. It cannot be copied as a field-only change: DB upgrade ordering, old database reopen, interrupted upgrade, staging consensus and IBD resume must all agree on the initial state.
- The WASM transaction/UTXO models are public client surfaces. `storageMass` and `covenantId` need old/new serialization fixtures; unknown/malformed values must return errors rather than panic in wasm-bindgen boundaries.
- Mempool stealth policy is an explicit Qaspa behavior, not incidental upstream divergence. Removing it while the PQ spend path is still incomplete could permit legacy classical spends contrary to Qaspa's intended privacy/security policy. Relay-fee constants are also not portable across Qaspa's current mass model.

### Updated overlap progress

- 39 of 141 overlap paths now have source-level review status and explicit dispositions.
- 102 overlap paths remain `NOT_REVIEWED`.

## 40. Ninth bounded upstream review batch: covenant VM APIs and client helpers

Six additional upstream commits were inspected at patch level and assigned explicit dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `728ac8b5` — execution stack snapshots | Adds `ExecutionStacks` and `execute_and_return_stacks`, which deliberately runs the VM without final error-condition checks | Defer with covenant engine integration. This is not a consensus-success API; keep it separate from `execute()` and prove normal validation always performs final checks |
| `c9f21362` — expose TxScriptEngine functions | Makes opcode parser/implementation types, stack entries and read-only stack views public | Defer with covenant VM tooling; document trust boundary and retain malformed-script/resource limits before exposing a public execution API |
| `c6819f3b` — expose i64 serialization | Makes script integer serialize/deserialize helpers public and re-exports them | Low-risk optional helper port; preserve minimal-encoding behavior and add signed-boundary/minimality vectors. No consensus activation change |
| `c11f7a61` — covenant genesis API | Adds WASM covenant binding/group types, covenant ID computation, `populateGenesisCovenants`, Borsh/Serde and wallet `PaymentOutput` integration | Defer with covenant ID hash semantics, protobuf/client compatibility and genesis activation bundle |
| `8b13ce77` — covenant introspection opcodes | Adds output covenant ID/authorizing-input introspection and changes absent input covenant ID behavior to return `ZERO_HASH` | Defer with versioned covenant/SeqCommit package; include opcode-map, absent-value and old-script replay vectors |
| `07cbcb41` — minimal data after covenants | Disables minimal data push enforcement whenever covenants are enabled | Defer with explicit Qaspa script-version/activation rule, malleability analysis and old/new script vectors |

### VM API and consensus-safety boundary

`execute_and_return_stacks` intentionally omits the final error-condition checks. It may be useful for covenant evaluation or debugging, but must never replace the normal consensus `execute()` path or be interpreted as a successful spend by itself. Public stack inspection and opcode parser exposure likewise expand the script-engine attack surface; they require bounded inputs, resource accounting and a clearly documented caller trust boundary.

The covenant genesis API changes transaction output fields and client serialization. It must be reconciled with the already identified gRPC protobuf field-number collisions, `ScriptClass` discriminants, tx-v1/txid and covenant ID domain semantics. It is not a standalone WASM helper port.

### Updated commit ledger progress

- 71 of 369 commit rows now have explicit reviewed status, disposition and evidence (58 upstream, 13 Qaspa).
- 298 rows remain unreviewed.

## 41. Tenth bounded upstream review batch: Toccata activation, script limits and header version

Six more upstream commits were inspected at patch level and assigned dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `ae36a941` — consensus-client CovenantBinding | Changes WASM `TransactionOutput` to carry the client-side covenant wrapper and updates numeric/string serialization, wallet `PaymentOutput` and PSKT conversions | Defer with covenant output schema and old/new JSON, Borsh and PSKT compatibility vectors |
| `d312fd6a` — optional transaction input mass validation | Rejects the inactive mass field only when present and nonzero, tolerating protobuf default-zero values | Defer until Qaspa adopts tx-v1/compute-budget; add absent/zero/nonzero and old-client protobuf vectors |
| `f1370755` — script pricing benchmarks | Adds a large pricing benchmark corpus, hash opcode pricing and lane limits, and changes resource-meter error semantics | Defer with the versioned resource meter; benchmark Qaspa ML-DSA CPU cost on minimum hardware and do not copy upstream lane constants |
| `4cf828f9` — activation-aware script constants | Adds pre/post Toccata script/element/opcode limits (10k/520/201 pre vs 1M/1M/1M post), EngineFlags, ScriptBuilder flags and activation-aware validation/resource accounting | Defer as one consensus fork package; preserve Qaspa's current 2,500 element/10,000 script/201-op limits until Qaspa designs its own versioned activation and DoS/CPU benchmarks |
| `c5cd6be3` — block header version | Adds forked block version 1→2 at Toccata activation and contextual header validation, with a Testnet12 compatibility exception | Defer with Qaspa network activation and historical replay; require old/new peer, reorg and genesis-specific vectors |
| `439bbf54` — Toccata activation/logger cleanup | Renames `covenants_activation` to `toccata_activation`, adds fork activation logging, gates SMT pruning and changes mainnet startup behavior; also adds `deny_unknown_fields` to config structs | Defer activation/logging/pruning/mainnet behavior as one Qaspa fork decision. Consider strict unknown-field config validation independently after checking existing Qaspa override files and backward compatibility |

### Why script limits must be activated as one package

The upstream pre/post limit switch is not just a constant update. It changes parser push limits, stack growth, opcode count, script-building helpers, runtime script-unit accounting, mempool/standardness assumptions, wallet sizing, script test vectors, block version, IBD and consensus activation. Qaspa also has ML-DSA-specific signature sizes and CPU costs. A blind adoption of the upstream 1,000,000-byte post-fork element/script limits would substantially expand the resource attack surface without proving Qaspa's hardware budget or PQ verification cost.

### Updated commit ledger progress

- 77 of 369 commit rows now have explicit reviewed status, disposition and evidence (64 upstream, 13 Qaspa).
- 292 rows remain unreviewed.

## 42. Eleventh bounded upstream review batch: DB versioning, SMT IBD, SeqCommit context and relay policy

Six additional upstream commits were inspected at patch level and assigned explicit dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `44ffdd25` — consensus DB meta version | Bumps upstream package versions and consensus DB metadata version 6→7 without a manual data rewrite | Do not copy the version number. Compare persisted schemas and test old DB reopen, interrupted upgrade, rollback and mixed-version startup against Qaspa's own DB versioning |
| `97415b68` — pre-Toccata no-op IBD SMT flag | Sets `pruning_smt_stable` on pre-Toccata no-op IBD branches where the flag could otherwise remain false | Defer with a persistent Qaspa SMT-stability flag, DB migration and UTXO-implies-SMT invariant; test no-op sync, restart and resume |
| `7a582973` — SeqCommit validation contexts | Changes SeqCommit context to the selected parent across template validation, virtual UTXO replay and pruning-point chain qualification; adds mainnet-specific pruning proof behavior | Defer with covenant/SeqCommit activation and full old/new chain replay vectors; this changes consensus validity and chain-segment import semantics |
| `ee018ee6` — pre-Toccata P2P relay fee | Allows low-priority P2P transactions to use the legacy fee before activation, keeps RPC/high-priority fee rules, and changes P2P TTL from 60 seconds to 24 hours | Do not copy upstream fee, priority or TTL constants; define Qaspa peer-vs-RPC relay policy and economics with its own activation |
| `592aef59` — CHECKSIGFROMSTACK opcodes | Adds covenant-gated Schnorr/ECDSA stack-message signature opcodes at `0xd7`/`0xd8` and changes NULLFAIL/error behavior and covenant script vectors | Defer with versioned opcode map and script activation; test message-hash domain, legacy replay and no collision with Qaspa ML-DSA opcodes |
| `366e8379` — non-minimal IF/NOTIF booleans | Allows non-minimal boolean encoding in `OP_IF`/`OP_NOTIF` only under covenant flags, changing stack conversion and error behavior | Defer with script-version activation; preserve pre-activation behavior and add old/new script replay and malleability vectors |

### Consensus and relay implications

- The SMT flag correction is not a standalone IBD line change: it depends on a persisted DB field, upgrade ordering and the state invariant linking UTXO and SMT stability.
- SeqCommit's selected-parent context is non-monotonic with DAA/blue-score progression. It must be consistent in block-template validation, virtual UTXO replay, pruning-point verification and imported chain segments; a context mismatch can make a transaction valid in one path and invalid in another.
- The P2P legacy-fee exception deliberately distinguishes relay provenance and activation state. Qaspa must not inherit this temporary transition policy or 24-hour TTL without its own release-upgrade plan and DoS/eviction analysis.
- `CHECKSIGFROMSTACK` and non-minimal IF/NOTIF are covenant-gated script semantic changes. Their byte values and behavior must be frozen together with Qaspa's script version, ML-DSA opcode map, NULLFAIL rules and activation schedule.

### Updated commit ledger progress

- 83 of 369 commit rows now have explicit reviewed status, disposition and evidence (70 upstream, 13 Qaspa).
- 286 rows remain unreviewed.

## 43. Twelfth bounded upstream review batch: KIP-17, KIP-21 and ZK precompiles

Six additional upstream commits were inspected at patch/scope level and assigned dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `e2b77bb8` — KIP-17 implementation | Adds `covenants_activation`, EngineFlags/script-validation gating, covenant opcodes and transaction/client hash/serialization changes | Defer as one consensus/script/client feature bundle; Qaspa must first define script-version activation, opcode map, txid/sighash and strict-PQ policy |
| `5e2fd7bd` — WASM covenant opcodes | Adds KIP-17 opcode names to the WASM `OpCodes` structure | Defer with opcode activation and generated JS/TS bindings; preserve legacy names/bytes with golden vectors |
| `2833bd65` — covenant opcode rename | Renames covenant output-count opcode and updates fixtures | Treat as a public API compatibility change even if byte encoding is unchanged; version or alias the client API inside the covenant bundle |
| `2cfb9be9` — non-minimal i32 encoding | Allows 5–8 byte non-minimal i32 stack encodings when minimal enforcement is disabled, with covenant-specific vectors | Defer with Qaspa script-version activation and malleability review; preserve legacy behavior |
| `fd6b386a` — KIP-21 implementation | Adds SeqCommit/SMT crates, persistent fork-aware SMT stores, lane/subnetwork semantics, streaming SMT import/export, IBD proof metadata, pruning and transaction/mempool/resource changes | Defer as an atomic consensus + DB schema + P2P/IBD + RPC/WASM + mining/wallet migration; require Qaspa state migration, wire versioning, replay/reorg, memory/DoS and PQ mass/CPU E2E |
| `72f814ed` — ZK hardening + KIP-21 shortcut | Integrates ZK precompile parsing/resource-meter hardening with KIP-21 SMT inactivity shortcut and SeqCommit context; adds strict Groth16/RISC0 field/proof bounds and script-unit charging | Defer with KIP-21 and require independent cryptographic review, adversarial proof fuzzing, deterministic resource budgets, old/new script vectors and full IBD/pruning E2E |

### KIP-21 is a full state/network migration, not just an SMT implementation

The KIP-21 source introduces SeqCommit/SMT state and its consensus/IBD integration: fork-aware blue-score-versioned stores, metadata and chunk codecs, pruning, lane validation and runtime consumers. Store deltas share the caller's WriteBatch, but caches can be populated before commit; partial streaming imports require restart cleanup. Source test evidence has distinct limits: SeqCommit includes fixed byte vectors, whereas `test_smt_leaf_hash_golden` repeats its own calculation and several SMT checks are self-consistency comparisons. `export_import_roundtrip` creates a fresh DB, checks root/readback and compares the next block; that does not qualify the later `e17d2a6e` seeded promotion cases, whose named export/import tests reuse the same store. Defer this state/network package until deterministic duplicate handling, independent vectors, actual fresh-store seeded import, crash/write-failure/reorg and pruning-drift behavior are qualified; no deferred tests were executed in this source review.

Qaspa already has its own ML-DSA, stealth and transaction-mass behavior. The KIP-21 lane model and ZK script-unit pricing must therefore be recalibrated against Qaspa's signature verification CPU and transaction corpus. The ZK precompile hardening is promising but still needs independent cryptographic review and fuzzing before any production consensus activation.

### Updated commit ledger progress

- 89 of 369 commit rows now have explicit reviewed status, disposition and evidence (76 upstream, 13 Qaspa).
- 280 rows remain unreviewed.

## 44. Go API startup race and testnet-controller contract gates

The latest current-master audit refresh identified a lifecycle race in the Go API and two E2E fixture contract mismatches. The PR #20 implementation has source changes for these; the final CI/E2E run must still prove them.

### Asynchronous Kaspad connection must not control route registration

`kaspad.NewClient` uses lazy `grpc.NewClient` and starts its transport/reconnect loop asynchronously. The client can be successfully constructed while `IsConnected()` is still false. The old `registerRoutes` implementation used `kaspadClient != nil && kaspadClient.IsConnected()` to decide whether to register mempool and hashrate routes. If the node was slow to start, those routes were omitted permanently for the lifetime of the API process even after the same client later connected.

PR #20 changes the registration condition to `kaspadClient != nil`: route existence depends on successful client construction, while `/health` continues to use `IsConnected()` as readiness. This is the correct separation between configuration/route availability and transient dependency health.

Required E2E proof:
- Start the API while the node endpoint is unavailable but client construction succeeds; `/health` must return 503 and node-backed routes must exist (not 404).
- Start/reconnect the node; `/health` becomes healthy and the same routes begin returning successful data without restarting the API.
- Stop/restart the node after readiness; routes remain registered while readiness transitions unhealthy→healthy.
- If client construction itself fails or Kaspad is disabled, the API's documented disabled-feature behavior must remain deterministic.

At the latest source check, `main.go` contains the nonnil-only registration for mempool and hashrate handlers. No dedicated route-registration regression test was found in the reviewed files; add one before calling this race fully qualified. A REST health test alone does not prove the route lifecycle.

### Testnet controller API contract

The full-stack E2E harness previously sent a miner request with `{threads, node}` while the controller requires `target_node` as a container ID plus `payout_address` and `threads`. It also used a node name where the block route requires the node ID, and expected `/health` although the controller router did not expose a root health route.

PR #20 updates `TestnetClient.add_miner` to resolve node name/ID, read the network-specific `default_address` from `/api/v1/cluster`, and send the controller's exact request schema; `get_block` resolves node ID; the controller now exposes `/health` and a unit test. The Makefile miner bootstrap uses the same controller default address rather than a hard-coded Kaspa-devnet payout string.

Keep the contract test in the full-stack workflow before Docker image startup. It must fail on a missing health route, unknown node name, wrong request fields, absent default payout address or non-running miner container.

### Go API and Python Socket.IO are separate transports

The Explorer full-stack browser test uses the Python Socket.IO service in the E2E compose overlay. The Go API has a separate optional Socket.IO handler. PR #20 fixes its structured event payload handling, but no dedicated Go Socket.IO behavioral integration test is claimed. Do not infer that Python browser coverage validates the Go Socket.IO handler; keep a Go-specific payload/room/join/leave test as a separate acceptance item.

## 31. Current implementation follow-through: PR #20 (live HEAD 2026-12-05)

The separate current-master implementation/security PR has advanced beyond the earlier snapshots. Its live state was re-fetched on 2026-12-05:

- PR #20 is open, non-Draft, mergeable, based on Qaspa master `d32b0316c63b20b87f9bd3341f498c777317cc72`.
- Current PR #20 HEAD: `dd3225b6aae7c9ecad006867a87920d0ae657221`.
- GitHub reports 70 changed files.
- No independent review or inline review threads are present.
- Five current workflow runs are all queued: Services API `47455505265`; Services Python `47455505273`; Services Explorer `47455505305`; Services Explorer Full-Stack E2E `47455505267`; root Tests `47455505296`. Their latest jobs are queued; no PASS or FAIL is claimed.

### Implemented in the PR branch (not yet merged or CI-qualified)

1. **API rate-limit identity:** upgrades Chi to v5.5.0, removes deprecated `middleware.RealIP`, resolves client IP from the socket peer by default and only trusts XFF when explicit trusted proxy CIDRs are configured. Tests cover spoofed XFF/X-Real-IP, valid trusted chains and untrusted direct peers attempting to inject trusted-looking hops.
2. **Bounded rate-limit state:** adds a shared overflow limiter rather than evicting active per-IP buckets when the visitor map is full; `Stop()` is idempotent. Response logging now preserves optional `http.Hijacker`/`http.Flusher` interfaces needed by WebSocket/streaming handlers.
3. **API readiness and Kaspad reconnect:** `/health` reports DB and Kaspad connectivity; gRPC readiness waits for `connectivity.Ready`, streams have explicit cancellation boundaries, timed-out/failed streams are reset so late responses cannot be routed to a subsequent request.
4. **Database-backed API E2E:** Services API workflow now runs Testcontainers PostgreSQL handler/use-case/repository tests before build.
5. **Full-stack Explorer E2E:** adds a devnet → three miner containers → indexer → PostgreSQL → REST API → Socket.IO → Playwright workflow. Startup checks node/controller health, verifies miner creation and running state, waits for API/DB/Kaspad readiness, compares live node DAG/sink with indexed DB/API, and requires new block and DAA progress. It collects container logs on failure and cleans up the services/miners.
6. **No false transaction pass:** missing live transaction/coinbase data now fails relevant tests rather than being silently skipped; the browser tests include live block rendering, Socket.IO block event, block → coinbase transaction → payout address navigation and address balance/UTXO visibility. Remaining skipped cases (e.g. insufficient blocks for ordering or API fields not implemented) are explicitly conditional and do not prove those features.
7. **RPC cursor allocation fix:** `RpcScriptVersionCursor::deserialize` now rejects lengths outside 46–10,046 bytes before allocation, validates the embedded script length against the canonical key layout, and has tests for u32::MAX, oversized, mismatched, truncated, minimum and maximum keys, including the public request decoder.
8. **BIP32 equality fix:** `XPrv::ct_eq` now compares `self` against `other` key bytes and has tests for equal and different secret keys with identical derivation metadata.
9. **ML-DSA secret handling:** enables the upstream `ml-dsa/zeroize` feature, wraps seed/deserialization temporaries in zeroizing guards, wipes expanded signing-key buffers after copying, and removes Clone from ML-DSA keypair/master-seed secret containers. This reduces accidental secret duplication; it still needs dependency/API compile checks and lifecycle review.

### Remaining acceptance gates for PR #20

- Wait for and inspect all five CI workflows on the exact current HEAD; queued is not PASS.
- Inspect complete job logs for any failure; do not rerun queued jobs or treat queue time as failure.
- Independently review the API rate-limit logic, Kaspad reconnect race/timeout semantics, RPC decoder, ML-DSA zeroization assumptions and all new E2E harness paths.
- Confirm the full-stack workflow actually passes on a clean runner; source assertions and Dockerfile health checks do not prove the live path.
- The browser suite currently proves live blocks/socket event and one block→coinbase→address journey, not all transaction search/detail, reorg recovery or PQ payment behavior.
- The new full-stack workflow is development-network E2E only. It does not prove immutable Qaspa chain identity, mainnet economics, coinbase maturity/spend with ML-DSA, pool payout, or Genesis v1 readiness.

**Disposition:** PR #20 now contains concrete fixes for the earlier P1 API spoofing and RPC allocation findings plus the BIP32 equality defect and stronger development E2E. None is considered merged or verified until current-head CI passes and independent review is completed. The Qaspa/Rusty full synchronization itself remains a separate, much larger migration campaign.


## 45. Ninth source-level overlap batch: RPC trait/client/WASM and wallet derivation guards

Four more overlap paths were inspected at both exact baseline refs and assigned dispositions:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `rpc/core/src/api/rpc.rs` | Qaspa adds ML-DSA anchor/delegation and script-version UTXO methods; upstream adds address-v2/covenant UTXO pagination and SeqCommit lane proof | Preserve Qaspa PQ/privacy calls and adapt upstream methods only after protobuf tags, activation and client parity are resolved |
| `rpc/grpc/client/src/lib.rs` | Qaspa routes script-version UTXO and ML-DSA calls; upstream routes address-v2/covenant UTXO and SeqCommit proof | Merge both generated client method sets only after wire-field collision resolution and compatibility vectors |
| `rpc/core/src/wasm/message.rs` | Qaspa exposes stealth view-tag and ML-DSA master/network metadata; upstream adds UTXO-by-address-v2 and covenant query bindings | Preserve Qaspa privacy/PQ metadata; add upstream APIs with JSON/binary version compatibility and generated WASM SDK tests |
| `wallet/core/src/derivation.rs` | Qaspa adds explicit checked key-range/derivation-state errors and boundary tests; upstream keeps the main flow but omits some explicit Qaspa guards | Preserve the defensive Qaspa bounds/error paths and add overflow, empty-manager and multisig-threshold regression vectors across gen0/gen1 |

The RPC additions must be treated as a full stack: core trait → protobuf message/service definitions → generated gRPC client → WASM request/response conversion → server handler/converter. A method appearing in only one layer is not an implemented API. Existing protobuf field-number collisions remain a hard prerequisite.

### Updated overlap progress

- 43 of 141 overlap paths now have source-level review status and explicit dispositions.
- 98 overlap paths remain `NOT_REVIEWED`.
- The six one-sided high-risk paths in `non-overlap-source-review.tsv` remain separate and do not inflate this count.


## 46. Tenth source-level overlap batch: notification semantics and script/client errors

Five additional overlap paths were inspected at both pinned refs and assigned explicit dispositions:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `consensus/client/src/error.rs` | Qaspa retains JS/WASM, address/network, transaction and script-builder error conversions; upstream adds `PopulateGenesisCovenantsError` | Add the covenant error without dropping Qaspa client/WASM conversion behavior; test native and WASM error mapping |
| `crypto/txscript/errors/src/lib.rs` | Qaspa has its existing script and ML-DSA verification errors; upstream adds covenant, script-unit, ZK precompile and authorization errors | Merge both error domains; preserve Qaspa error mapping and add RPC/WASM serialization compatibility tests |
| `notify/src/address/tracker.rs` | Qaspa handles non-address scripts fallibly and skips stealth addresses in address-based tracking. Upstream adds insertion-mutation and checked index/decrement operations. `RefCount` is Qaspa `u16` versus upstream `u64`; both still use unchecked increments | Preserve fallible conversion; explicitly reconcile counter width, overflow/underflow policy and indexer mutation. Require counter boundary, duplicate insertion, recycling and non-address-script checks |
| `notify/src/events.rs` | Qaspa adds `StealthUtxosChanged` event type and event-array mapping | Preserve event mapping and update every typed event array/name serialization test atomically; do not rely on enum ordinal stability without vectors |
| `notify/src/subscription/single.rs` | Qaspa adds stealth subscriptions but unnormalized version vectors make its membership-based equality and sorted hashing inconsistent for duplicates; active Start does not account for empty-as-ALL. Upstream adds mutation-aware UTXO indexing; both sources already use checked atomic decrement | Preserve the notification interface while qualifying canonical set identity, Eq/Hash laws and ALL/filtered transitions; reconcile indexer mutation and test stop/update, counters and classical compatibility. Existing stealth mutation semantics and runtime delivery are not approved by this source review |

The notification merge must be treated as one event-contract package: EventType mapping, subscription Scope, mutation state machine, per-address index tracker, listener counter and gRPC notification payloads must agree. Keeping the stealth event enum but dropping its subscription state machine (or vice versa) is not a partial feature; it is a broken contract.

### Updated overlap progress

- 48 of 141 overlap paths now have source-level review status and explicit dispositions.
- 93 overlap paths remain `NOT_REVIEWED`.
- Six one-sided high-risk paths remain separately tracked and are not included in the 141-path denominator.


## 47. Eleventh source-level overlap batch: wallet key storage, payment conversion and WASM signing

Six additional wallet overlap paths were inspected at both pinned refs and assigned explicit dispositions:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `wallet/core/src/storage/keydata/data.rs` | Qaspa adds ML-DSA master payload (level, anchor, XChaCha20-Poly1305 encrypted seed), re-encryption and zeroization; upstream baseline has no ML-DSA variant | Preserve the versioned payload and encrypted seed, but separately qualify the authenticated wallet-secret envelope, wrong-password/tamper rejection, backup/restore and no plaintext seed serialization/logging |
| `wallet/core/src/settings.rs` | Qaspa adds `EnableMldsaMaster` (default true) and delegation warning window | Keep it as explicit user-visible wallet behavior; a local setting is not consensus activation or a first-class spend account |
| `wallet/core/src/tx/payment.rs` | Qaspa rejects stealth addresses in generic payment-output conversion; upstream adds optional covenant binding to payment outputs | Preserve fail-closed rejection so ephemeral stealth metadata is not silently dropped; add a separate typed ML-DSA key-hash invoice output class only after protocol freeze |
| `wallet/core/src/wasm/signer.rs` | Qaspa uses fallible `try_sign_input`; upstream uses `sign_input`. Both explicitly zeroize the temporary `private_keys` vector only after successful `sign_transaction` | Preserve fallible error propagation and qualify cleanup on every exit path; current explicit wiping does not cover earlier key-conversion/signing errors. This remains a Schnorr-only API |
| `wallet/core/src/wasm/utxo/processor.rs` | Both WASM wrappers return `Result` and propagate invalid NetworkId errors. Qaspa also propagates fallible underlying maturity setters; upstream underlying setters return unit and panic on invalid settings. Qaspa duplicate-start handling uses atomic `swap` plus an error; upstream uses separate load/store and panic | Preserve setting/duplicate-start error propagation and the atomic guard; require JS invalid-network/setting and start/stop lifecycle checks. Upstream does not discard a `Result` |
| `wallet/core/src/utxo/sync.rs` | Qaspa logs task-stop signal errors and returns without panicking; upstream uses `expect` | Preserve non-panicking/idempotent shutdown; test double-stop, closed channel and shutdown race |

### Key custody vs spend capability

The ML-DSA master payload is encrypted seed custody and delegation scaffolding. It does not establish a normal transaction signer. The WASM `signTransaction` and `createInputSignature` paths still sign Schnorr inputs. The generic payment conversion currently has no compact ML-DSA key-hash invoice class, and deliberately rejects classical stealth addresses rather than silently converting them to an ordinary output.

The `signTransaction` temporary-key cleanup is shared by both pinned implementations and is limited to the success path: key conversion and `sign_transaction(...)?` can return before the explicit `private_keys.zeroize()`. Qaspa's generic generator signer similarly calls `fully_signed()?` before wiping its copied key vector. Record guaranteed cleanup on errors as a separate key-lifecycle qualification task, using an owned zeroizing guard or equivalent cleanup on every exit; the present code does not establish that guarantee.

### Updated overlap progress

- 54 of 141 overlap paths now have source-level review status and explicit dispositions.
- 87 overlap paths remain `NOT_REVIEWED`.
- Six one-sided high-risk paths remain separately tracked.


## 48. Twelfth source-level overlap batch: wallet payload compatibility and WASM transaction construction

Six additional wallet overlap paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `wallet/core/src/storage/local/payload.rs` | Qaspa reads `encrypt_transactions` only for payload version ≥1; upstream unconditionally reads the field | Preserve Qaspa version-gated decode or add an explicit migration. Test v0 legacy wallet load, v1 round-trip, encrypted ML-DSA payload and interrupted migration |
| `wallet/core/src/storage/mod.rs` | Qaspa exports ephemeral-key storage and ML-DSA keydata modules; upstream baseline has neither | Preserve one-time stealth ephemeral-key lifecycle and ML-DSA key storage; test encrypted persistence, spent/reorg recovery and no key reuse after restore |
| `wallet/core/src/wasm/tx/mass.rs` | Qaspa reports overall mass and writes `tx.mass`; upstream computes compute/transient/storage components, writes `storage_mass` and uses relay mass for fee calculation | Do not silently change the meaning of the existing WASM API. Add a typed/versioned mass breakdown and retain v0 compatibility; test node/wallet parity for classical and ML-DSA witness classes |
| `wallet/core/src/wasm/tx/utils.rs` | Qaspa constructs ephemeral stealth outputs from stealth addresses; upstream adds tx-v1 compute_commit validation, covenant output checks and compute-budget input fields | Preserve explicit stealth output construction; add v1/covenant support only with typed version/compute commitment and separate stealth handling |
| `wallet/core/src/wasm/tx/generator/generator.rs` | Qaspa accepts custom `scriptPublicKey` outputs and generates stealth outputs; upstream adds covenant/compute-budget settings but omits the Qaspa custom-script/stealth path | Preserve Qaspa custom script and ephemeral stealth functionality while adding versioned compute/covenant settings; test all output types and fee/mass parity |
| `wallet/core/src/wasm/utxo/context.rs` | Qaspa uses fallible slice access in `mature_range` where upstream uses `unwrap`; both reject reversed ranges and clamp endpoints first. No reachable upstream panic or race is established by this review | Preserve the defensive error path and existing range normalization; revalidate adjacent UTXO callers without describing the change as formatting-only or a demonstrated runtime failure |

### Wallet migration implications

1. A storage-layout change must preserve legacy wallet payload decoding. Never infer that the current upstream decoder is backward-compatible with Qaspa's versioned local payload.
2. A single WASM `mass` number cannot represent both the legacy Qaspa overall mass and the upstream compute/transient/storage dimensions. Version the API or add a typed breakdown; do not silently repurpose `mass`.
3. Stealth output creation requires ephemeral output data and is not equivalent to a static address script. Keep the Qaspa helper as an explicit output class and never flatten it into ordinary pay-to-address conversion.
4. Tx-v1 compute commitments and covenant outputs must be validated as a complete transaction-version package, with wallet mass/fee/PSKT and consensus vectors aligned.

### Updated overlap progress

- 60 of 141 overlap paths now have source-level review status and explicit dispositions.
- 81 overlap paths remain `NOT_REVIEWED`.


## 49. Thirteenth source-level overlap batch: wallet API/events and multisig bounds

Six more wallet overlap paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `wallet/core/src/api/message.rs` | Qaspa adds ML-DSA master seed export and delegation build/sign/apply/revoke/list plus stealth account requests; upstream adds wallet export/import and newer descriptor messages | Preserve both API families with versioned serialization; keep seed/wallet secrets out of logs and unencrypted transport; test authorization and native/WASM round-trip |
| `wallet/core/src/events.rs` | Qaspa adds master/delegation lifecycle, stealth attach/detach and network mismatch events | Preserve event semantics and update EventKind strings, WASM callback targets and serialization vectors atomically; do not reorder persisted discriminants without versioning |
| `wallet/core/src/wasm/wallet/wallet.rs` | Qaspa adds stealth unlock/lock/scan, ML-DSA master/seed export and delegation build/sign/apply APIs; upstream has newer wallet import/export IO | Preserve Qaspa feature surface and add compatible wallet IO; require explicit seed-export authorization and test listener cleanup/backup/restore |
| `wallet/core/src/account/variants/multisig.rs` | Qaspa clamps xpub count to `u8::MAX`; upstream unwraps a checked conversion | Both need explicit constructor/storage validation: clamping can undercount sigops and unwrap can panic. Reject unsupported xpub counts before account creation/load |
| `wallet/core/src/account/variants/bip32watch.rs` | Same clamp-vs-unwrap difference for watch-only BIP32 account sigop count | Enforce the same documented xpub maximum at construction and decode; test 255/256 and malformed payloads |
| `wallet/core/src/account/variants/watchonly.rs` | Same clamp-vs-unwrap difference for watch-only account sigop count | Enforce the same documented xpub maximum at construction and decode; test 255/256 and malformed payloads |

### Multisig key-count correctness

A silent clamp is not a safe policy for signature-operation accounting: if an account accepts more than 255 xpub keys, returning 255 undercounts the actual signature requirement. Replacing it with `try_from(...).unwrap()` only converts the undercount into a panic. The safe contract is to reject unsupported xpub counts at the account boundary and on persisted wallet load, with a single shared maximum used by account construction, serialization, signer and sigop calculation.

### Updated overlap progress

- 66 of 141 overlap paths now have source-level review status and explicit dispositions.
- 75 overlap paths remain `NOT_REVIEWED`.


## 50. Fourteenth source-level overlap batch: protobuf transaction mass, checked header conversion and RPC operations

Six RPC paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `rpc/grpc/core/proto/rpc.proto` | Qaspa encodes `RpcTransaction.mass` at tag 10; upstream reuses the same varint tag as `storage_mass` and adds computeBudget/covenant fields | **Wire-semantic collision:** preserve tag-10 v0 meaning as overall mass, map it to storage_mass only for tx version ≥1, and add golden wire vectors for both versions. Never treat tag 10 as one universal mass concept |
| `rpc/grpc/core/src/convert/optional/header.rs` | Qaspa casts optional header version with `as u16`; upstream uses checked `u16::try_from` | Port checked conversion and preserve out-of-range regression test; do not silently truncate untrusted u32 |
| `rpc/core/src/api/ops.rs` | Qaspa adds script-version UTXO, view-tag and ML-DSA anchor/delegation ops; upstream adds block reward, covenant UTXO and accepting-block transaction queries | Preserve Qaspa operation IDs and allocate noncolliding/versioned IDs for upstream additions; update all request dispatch and generated clients |
| `rpc/grpc/server/src/tests/rpc_core_mock.rs` | Qaspa mock implements its ML-DSA/stealth methods; upstream mock implements SeqCommit, reward and covenant/address-v2 methods | Keep the mock complete for both method sets; add parity tests so trait changes cannot be hidden behind default implementations |
| `rpc/grpc/server/src/connection_handler.rs` | Qaspa logs serve errors and ignores a failed shutdown signal send; upstream panics/expects on those paths and changes CountBytesBody wrappers to tonic::body::Body::new | Preserve nonpanicking error handling; adapt body wrappers with the Tonic/prost dependency migration. Require observable bind/serve failure, a typed readiness result and joined shutdown |
| `rpc/macros/src/wrpc/wasm.rs` | Qaspa generates subscription scopes with `Default`; upstream uses empty struct literals. Qaspa `BlockAddedScope` has `include_stealth_outputs`, defaulting to false, so this is a necessary compatibility change | Preserve default construction; verify generated subscribe/unsubscribe compilation and default-false/explicit opt-in scope behavior with both RPC method sets |

### Protobuf tag 10 must be interpreted by transaction version

Both schemas use protobuf tag 10 with the same wire type, but different field meaning:
- Qaspa v0: `mass` = overall transaction mass.
- Upstream tx v1: `storage_mass` = storage component only; compute/transient/relay mass is calculated separately.

An older Qaspa client decoding an upstream v1 response would read storage mass as if it were the legacy overall mass and could misquote fees, dust or transaction limits. Keep the wire tag for compatibility only with explicit version-aware conversion and client model fields. Golden tests must cover v0 and v1 in both directions, including nonzero compute/transient/storage values and unknown fields.

### Checked conversion finding

The Qaspa optional-header converter's `u32 as u16` truncates high bits. Upstream's `try_from` returns a structured conversion error for values above `u16::MAX`. Port the checked conversion and test `u16::MAX`, `u16::MAX + 1` and `u32::MAX`.

### Updated overlap progress

- 72 of 141 overlap paths now have source-level review status and explicit dispositions.
- 69 overlap paths remain `NOT_REVIEWED`.


## 51. Fifteenth bounded upstream review batch: unknown scripts, SMT progress and transaction-v1 migration

Eight additional upstream commits were inspected and assigned ledger dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `4e8f3135` — unknown script versions | Preserves unknown-version acceptance in upstream's split `execute_inner`/`execute` architecture by returning `AcceptedUnknownVersion` | Qaspa's current outer `execute()` already returns before final stack validation for unknown versions. Preserve that behavior; retain the explicit upstream result if adopting its engine refactor, with version/activation compatibility vectors |
| `895766fd` — SMT sync event | Adds SMT import start/progress parsing and CLI/WASM sync event | Adapt to Qaspa node log contract and test start/progress/malformed counts/old-node behavior |
| `9fdbaf1b` — covenant field in optional output | Fixes RPC conversion dropping the optional covenant binding | Add when Qaspa adopts covenant RPC model; test both conversion directions and all transports |
| `a9451167` — rename tx.mass to storage_mass | Renames consensus/client mass field and updates hashing, serialization, wallet and fee surfaces | Preserve Qaspa v0 mass semantics; introduce storage_mass only with versioned tx-v1/compute-budget activation and complete vectors |
| `c26d517a` — rename input.mass to ComputeCommit | Renames input mass type and changes consensus/client/wallet/PSKT/sighash paths | Defer with tx-v1 protocol package; preserve v0 sigop wire layout and add v1 compute-budget vectors |
| `9bd6581b` — require storage_mass in RPC JSON | Requires storage_mass, keeps deprecated mass alias and rejects conflicting values | Adapt Qaspa decoder version-aware; missing storage commitment must not silently become zero for v1, while v0 legacy clients remain compatible |
| `b8deb638` — mainnet Toccata activation | Sets upstream mainnet activation value | Skip upstream network-specific value; Qaspa activation must be independently owner-approved |
| `4e9252fb` — archival metadata fix and SMT scanner | Also replaces the never-committed local archival-flag batch with `DirectDbWriter` and adds a reopen assertion; Qaspa retains the faulty setter. The separate scanner checks archival/checkpoint state but prints stale entries with a successful exit status | ADAPT the isolated metadata persistence correction; DEFER the absent SMT scanner. Its live read-only opening remains documented as undefined/best effort and does not support custom WAL paths |

### Unknown script-version acceptance is a consensus rule

At the pinned Qaspa baseline, blob `54cc333f507d0b0bdde50c0f983110b2c8a5e7b8` has a single outer `execute()` function. After its explicit stealth-version branch, a version above `MAX_SCRIPT_PUBLIC_KEY_VERSION` returns `Ok(())` directly from that function, before script execution and `check_error_condition(true)`. There is no `execute_inner` boundary in this Qaspa implementation, so the upstream failure mode is not present in the reviewed baseline.

Upstream blob `dc2d9955083c08e7dbbb74445cd48257b546a235` splits execution into `execute_inner` and `execute`. Commit `4e8f3135` distinguishes `Executed` from `AcceptedUnknownVersion` so the outer function skips final stack validation for the latter. If that engine architecture is adopted, retain this distinction to preserve Qaspa's existing acceptance behavior. Keep known-version and stealth handling, the maximum version and activation policy explicit, and require compatibility vectors across the old and new engine APIs. This is a semantic-preservation gate for a future refactor, not evidence of a current Qaspa unknown-version rejection bug.

### Transaction mass rename must be versioned end-to-end

The upstream rename touches consensus transaction fields, txid hashing, JSON/Serde, protobuf conversion, wallet mass/fee calculation and PSKT. It is not a field-name cleanup. Qaspa must keep:
- v0 legacy `mass` semantics and historical transaction hash vectors;
- v1 `storage_mass` commitment semantics;
- input `ComputeCommit` variant and sighash binding;
- required v1 storage commitment validation, while retaining a deprecated v0 JSON alias only where explicitly supported.

### Updated commit ledger progress

- 97 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 272 rows remain unreviewed.
- The 72/141 overlap count is unchanged; this batch adds commit-patch review and two clarifications to already reviewed overlap paths.


## 52. Sixteenth bounded upstream review batch: block reward RPC and WASM script-builder flags

Four more upstream commits were inspected and assigned dispositions:

| Upstream commit | Patch finding | Disposition |
|---|---|---|
| `770e3e9d` — GetBlockRewardInfo RPC | Adds a reward query using merged-block context, coinbase output and block color; registers CLI/WASM/gRPC/protobuf routes | Add as an additive Qaspa API after resolving the existing protobuf tag collisions; define unknown, pruned, not-yet-merged and selected-parent semantics and test blue/red/unknown reward cases |
| `36126503` — internal color helper/reward context | Removes `ConsensusApi::get_current_block_color` and its session wrapper, and ties reward chain membership to the merging block's selected parent; it does not remove public RPC operation/protobuf IDs in this patch | DEFER until Qaspa's RPC consumer has a compatible replacement context; preserve the existing endpoint and test unknown, pruned, unmerged, blue/red and reorg semantics |
| `c1d81893` — WASM ScriptBuilder flags | Adds optional `covenantsEnabled` and `sigopScriptUnits` options and propagates flags into P2SH signature-script generation | Preserve default covenant-disabled behavior and strict JS argument parsing; expose explicit opt-in only for testnet/activated v1 workflows |
| `90dbf074` — Toccata upgrade guide | Documents upstream activation score/date, relay fee, one-way DB upgrade and pool/Stratum requirements | Use only as a generic checklist reference; do not copy upstream activation, fee or DB migration values into Qaspa |

### Block reward RPC has a known protobuf collision

Upstream allocates GetBlockRewardInfo request/response at fields 1116/1117 in `messages.proto`. Qaspa already uses those exact tags for `GetBlockViewTagsRequest/Response`. Therefore this RPC cannot be copied with upstream's field numbers. Allocate a new Qaspa field pair or version the service/package, regenerate every client and add golden wire tests. This is another concrete manifestation of the gRPC collision register in §§22 and 50.

### Updated commit ledger progress

- 101 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 268 rows remain unreviewed.
- The overlap manifest remains 72/141 source-reviewed; the four commits above add patch-level review, not new overlap paths.


## 53. Seventeenth source-level overlap batch: wallet errors, key IDs, generator settings and PSKT/WASM

Seven additional wallet paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `wallet/core/src/error.rs` | Qaspa adds stealth/ephemeral-key/ML-DSA delegation errors; upstream adds Toccata storage-mass/covenant errors | Merge both error domains and preserve structured conversions into RPC/WASM/CLI |
| `wallet/core/src/storage/keydata/id.rs` | Qaspa validates exactly 16 hex characters before fixed-size conversion and tests malformed input; upstream lacks the same explicit pre-check | Preserve strict length validation across JSON and JS/WASM |
| `wallet/core/src/tx/generator/settings.rs` | Qaspa adds raw ScriptPublicKey output overrides, stealth change creator and delegation TLV flag; upstream adds ComputeCommit | Merge versioned compute commitment while retaining raw stealth outputs/delegation behavior |
| `wallet/core/src/utxo/settings.rs` | Qaspa has distinct Mainnet/Testnet10/Devnet/Simnet maturity and compound-mass parameters; upstream changes Toccata testnet presets | Preserve Qaspa-specific values; never map upstream Testnet-10/12 presets by NetworkType alone |
| `wallet/core/src/wasm/notify.rs` | Qaspa exposes ML-DSA master/delegation/stealth event maps; upstream adds SMT sync state to WASM sync union | Add SmtSync without dropping Qaspa event maps; test generated TypeScript declarations and event names |
| `wallet/pskt/src/bundle.rs` | Qaspa renders version-16 stealth outputs as `<stealth-output>`; upstream adds covenant/v1 PSKT data | Preserve privacy-aware display and versioned covenant/compute fields; never expose an ephemeral output as a reusable address |
| `wallet/pskt/src/wasm/pskt.rs` | Qaspa restores PSKT state when a transition fails and uses fallible parsing; upstream adds v1 storage-mass calculation | Preserve rollback/error behavior and make mass calculation version-aware with v0/v1 vectors |

### Network parameter mapping is part of chain identity

Wallet maturity and compound mass must be selected by the full Qaspa NetworkId, not just NetworkType. Qaspa's Testnet10, Devnet and Simnet values are distinct; upstream's Testnet-10/12 presets and Toccata defaults are not automatically valid for Qaspa. Once the explicit Qaspa network identity is implemented, add one table-driven vector per supported chain for coinbase maturity, stasis, user maturity and compound mass.

### PSKT state transitions are transactional

The Qaspa WASM PSKT wrapper snapshots state before a role transition and restores it when the operation returns an error or the expected state does not match. Preserve this invariant when adding v1 ComputeCommit/covenant fields: a failed signing/update/combining attempt must not leave partially mutated PSKT state. Add round-trip and failure-injection tests for v0/v1.

### Updated overlap progress

- 79 of 141 overlap paths now have source-level review status and explicit dispositions.
- 62 overlap paths remain `NOT_REVIEWED`.


## 54. Eighteenth source-level overlap batch: RPC service and WRPC WASM client

Two additional RPC paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `rpc/service/src/service.rs` | Qaspa adds stealth output/view-tag scanning, script-version UTXO pagination, safe-RPC gating and bounded ML-DSA anchor/delegation RPC (10,000 anchors, 512-byte metadata); upstream adds block reward, SeqCommit proof and address-v2/covenant UTXO pagination | Preserve Qaspa privacy/PQ methods and bounds; add upstream endpoints only after operation/protobuf IDs, cursor bounds and v1 mass semantics are reconciled. Verify the anchor-key set remains bounded by the anchor map and that restart/cleanup semantics are explicit |
| `rpc/wrpc/wasm/src/client.rs` | Qaspa generated subscriptions omit `StealthUtxosChanged` and `MasterDelegationExpiringSoon`; generated methods omit `GetBlockViewTags`, `GetUtxosByScriptVersion`, `RegisterMldsaAnchor` and `ListMldsaDelegations` present in server routes. BlockAdded defaults the stealth flag to false. Separate RPC payload serialization exists; upstream adds reward/address-v2/covenant methods | Record explicit WASM SDK parity gaps; reconcile both method sets, subscription/flag exposure, RPC IDs and tx-v1 models. Require wasm-pack and generated TypeScript API/subscription checks before claiming complete entrypoints or delivery |

### RPC resource/privacy boundary

The Qaspa service's in-memory ML-DSA anchor map has an explicit 10,000-entry cap and metadata length cap of 512 bytes. Keep these limits when adding upstream service methods. Safe RPC mode must continue to reject stealth subscriptions because view-tag/anchor notifications expose privacy-sensitive metadata. The new address-v2/covenant query endpoints must not bypass the existing safe-RPC policy or the cursor allocation bound.

### Updated overlap progress

- 81 of 141 overlap paths now have source-level review status and explicit dispositions.
- 60 overlap paths remain `NOT_REVIEWED`.


## 55. Nineteenth source-level overlap batch: RPC operation mapping, model fixtures and resolver contracts

Six additional RPC paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `rpc/grpc/core/src/ops.rs` | Qaspa registers script-version/view-tag/ML-DSA operations; upstream registers block reward, address-v2 and covenant UTXO operations | Keep both operation maps synchronized with messages.proto and request factory; resolve the upstream reward tags 1116/1117 collision before code generation |
| `rpc/core/src/model/tests.rs` | Qaspa fixtures cover ML-DSA/stealth and legacy mass; upstream adds compute_budget, covenant, storage_mass and covenant cursor fixtures | Retain both suites and add cross-version JSON/Borsh/protobuf vectors proving v0 mass cannot be silently interpreted as v1 storage mass |
| `rpc/grpc/client/src/resolver/queue.rs` | Qaspa logs and returns on an empty/unsupported response payload; upstream unwraps/expects and can panic. Pending-request ordering and timeout expiry remain shared | Preserve nonpanicking response handling; cover malformed/unsupported responses and retain timeout/cancel tests when client methods are regenerated |
| `rpc/wrpc/client/src/resolver.rs` | Qaspa warns on Some(empty_urls); upstream panics and adds ensure_crypto_provider in Resolver::new. Parsing/filtering/failover remain shared | Preserve nonpanicking configuration handling and require typed validation for unusable empty lists; adapt provider initialization with the chosen TLS dependency graph and test configuration, failover and TLS setup |
| `rpc/service/Cargo.toml` | Qaspa adds `kaspa-stealth` as a direct RPC service dependency | Preserve explicit stealth dependency while adapting upstream service methods; verify feature gating for strict PQ-only service profiles |
| `rpc/wrpc/server/src/router.rs` | Qaspa registers view-tag/script-version/ML-DSA methods; upstream registers reward, address-v2/covenant, accepting-block and SeqCommit methods. Qaspa also lists GetVirtualChainFromBlockV2 twice | Preserve both reviewed API families after operation/schema reconciliation; verify handler coverage and registration uniqueness |

This batch completes the transport-layer trace for the RPC changes already reviewed: core operation enum → gRPC oneof and protobuf tags → gRPC client route → server request factory → service method → WRPC router/client → model fixtures. The concrete field-number and tag-10 mass collisions remain hard gates even when individual code files are mechanically easy to merge.

### Updated overlap progress

- 87 of 141 overlap paths now have source-level review status and explicit dispositions.
- 54 overlap paths remain `NOT_REVIEWED`.


## 56. Fourth Qaspa-history review batch: original ML-DSA integration and stealth hardening

Eight Qaspa-side commits were inspected at patch level and assigned explicit dispositions:

| Qaspa commit | Patch finding | Safe disposition |
|---|---|---|
| `b4ab6673` — initial ML-DSA crypto crate | Introduces first `kaspa-mldsa` wrapper using `pqcrypto-dilithium 0.5` and Level2/3/5 API | Preserve history/vectors, not the original dependency as production API; later work moved to RustCrypto `ml-dsa` and added Qaspa signing-domain/zeroization requirements |
| `a7d4db51` — txscript ML-DSA support | Adds direct ML-DSA address and signature opcode with an early `0xc5` assignment | Historical opcode only; final Qaspa ML-DSA opcode `0xa7` collides with upstream `OpBlake2bWithKey`, and candidate `0xc4` collides with `OpTxPayloadLen`. Freeze a versioned opcode map that preserves existing Qaspa scripts and retain legacy replay vectors |
| `59dd2db2` — ML-DSA integration tests/element bound | Raises pushed script element bound to 2,500 for ML-DSA public key/signature and adds VM tests | Preserve the per-element 2,500 limit separately from complete 10,000 script limit and legacy stealth scriptSig bound; add exact boundary and DoS tests |
| `7e95b780` — mass optimization | Changes script-pubkey byte mass 10→2, sigop mass 1,000→800 and max block mass 500,000→2,000,000 | Treat as consensus/economic parameter change; require independent CPU/size benchmarks, min-hardware DoS analysis, fee/dust parity and activation approval |
| `ae5afa37` — wallet ML-DSA keypair | Adds a manual `Clone` that copies the secret-key byte vector | Do not reintroduce secret-key cloning. PR #20 removes Clone and adds zeroize handling; test no accidental key copies |
| `aa115cd7` — comprehensive ML-DSA E2E checklist | Adds `crypto/txscript/tests/e2e_comprehensive.rs` and claims ready for deployment | This invokes TxScriptEngine directly; it does not exercise normal wallet signer, mempool, P2P, coinbase maturity, CLI or clean restore. Keep as VM-level coverage, not monetary E2E or release evidence |
| `8feed036` — stealth coinbase flag | Adds `is_coinbase` to RpcStealthOutputInfo and bumps custom serializer v1→v2; legacy v1 decode defaults false | Preserve versioned decode and propagate coinbase status through RPC/GRPC/WASM/wallet maturity; test v1/v2 round-trip and coinbase maturity |
| `94e6443a` — stealth UTXO handling | Adds duplicate-outpoint suppression, creation-DAA lower bound and explicit header-only/pruned-history fallback handling | Preserve idempotent UTXO handling; never treat header-only or pruned history as fully scanned; test duplicate/reorg and partial-history cases |

### Historical E2E claim correction

The old checklist's “ready for deployment” label is not evidence of a production payment path. The comprehensive test creates synthetic transactions and executes scripts in the VM; it does not call the production wallet signer or submit through mempool/network. The current PR #20 devnet full-stack E2E is a stronger service/indexing/browser gate, but still does not prove an ML-DSA coinbase receive → maturity → spend → peer confirmation → backup/restore → second spend flow. That remains a separate P0 Genesis/payment qualification gate.

### Updated ledger progress

- 109 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 260 rows remain unreviewed.


## 57. Fifth Qaspa-history review batch: ML-DSA sigop accounting, activation and delegation lifecycle

Eight more Qaspa-side commits were inspected and dispositioned:

| Qaspa commit | Patch finding | Safe disposition |
|---|---|---|
| `abd8b681` — ML-DSA sigop count | Adds `OpCheckSigMLDSA` to signature-operation counting | Preserve; otherwise ML-DSA verification work could bypass sigop accounting. Add mixed-signature resource vectors and benchmark per-sigop cost |
| `1af2e15b` — ML-DSA mempool standardness | Adds `ScriptClass::PubKeyMLDSA` to standardness acceptance | Preserve class recognition but keep mempool standardness separate from consensus activation |
| `13ba4bbd` — stealth scan progress | Adds CLI notification for processed blocks and claimed UTXOs | Preserve as non-consensus wallet UX; test listener lifecycle and mute/terminal behavior |
| `03ae4a17` — master iteration 7 | Adds daily/nightly-or-dispatch delegation/master-state fuzz targets, KAT/property/integration tests, response checksum/completeness checks, revocation unlinking and native lifetime/path fixes; master metrics, DelegationRecord v2 and the expiry watcher are introduced later by `fb315c7d` | Preserve regression sources with their actual coverage limits: the master-state target exercises an internal model, not the Wallet implementation; ordinary PR runs skip nightly fuzz, so require separate scheduled/dispatch results and real-lifecycle coverage |
| `49ebe24c` — master iteration 8 | Historically adds mainnet `never`, testnet DAA 120,000,000, simnet/devnet `always`, a future-buffer guard and wallet auto-derivation check; later `b6758ba0` changes all four networks to `always()`, as retained at pinned Qaspa `66aef64f` | Preserve activation plumbing and the current source without silently restoring historical values. Network policy approval and offline RPC-status behavior remain separate decisions; the flag alone does not qualify spendable PQ wallet or strict PQ consensus |
| `fb315c7d` — master iteration 10 | Introduces global master metrics, DelegationRecord v2 warned_at_daa/custom Borsh, the expiry watcher, warning event fields, notification types/ops and connected-wallet health checks | Preserve the source and versioned interfaces while separately qualifying signed-record compatibility, multi-wallet metrics and watcher shutdown/restart/arithmetic. The reviewed Qaspa baseline still has the watcher Arc<Wallet> cycle and ordinary DAA addition; PR #20 branch fixes described below are not part of that baseline |
| `8ae8238d` — stealth progress test stabilization | Copies the ML-DSA activation param into integration params and drains final progress events deterministically | Preserve test/production parameter parity and event-drain assertion |
| `f3887405` — unique mass-test inputs | Fixes a consensus mass test to use unique outpoint indices rather than duplicate inputs | Preserve the fixture correction and separately test duplicate-input rejection |

### Delegation watcher defects found and corrected in PR #20

The original watcher had two independent defects:
1. `current_daa_score + warn_window` could overflow `u64`; PR #20 now uses `saturating_add` and adds boundary tests at normal and `u64::MAX` values.
2. `Wallet` stored an `Arc<DelegationExpiryWatcher>`, while the watcher stored an `Arc<Wallet>`, creating a strong-reference cycle that could retain the wallet indefinitely. PR #20 now stores `Weak<Wallet>`, upgrades only during event handling and exits cleanly when the wallet has been dropped.

These code changes are present on the current PR #20 branch but remain subject to exact-head Rust CI and independent review.

### Remaining policy question: offline auto-derivation

The wallet checks `GetServerInfo.mldsa_master_enabled` before automatic master derivation when RPC is available. If no RPC exists or `get_server_info` fails, `fetch_mldsa_master_network_status` returns `None` and the current code continues with local auto-derivation. This does not make an inactive network accept ML-DSA transactions, but it can create a local master account while network activation is unknown.

Before declaring this behavior final, choose explicitly:
- **Fail closed for automatic derivation:** skip auto-derivation when network status is unknown; keep explicit manual/offline key creation separate.
- **Offline derivation allowed:** keep current behavior but surface “network activation unknown” distinctly and never imply the account is spendable on the connected chain.

This is a wallet UX/policy choice, not a consensus activation. Do not infer a mainnet enablement decision from it.

### Updated ledger progress

- 117 of 369 commit rows now have explicit reviewed status, disposition and evidence.
- 252 rows remain unreviewed.


## 58. Latest PR #20 refresh after delegation watcher fixes (2026-12-05)

The latest live refresh supersedes the earlier PR #20 snapshots in §§20 and 31:

- PR #20 remains open, non-Draft and mergeable, based on Qaspa master `d32b0316c63b20b87f9bd3341f498c777317cc72`.
- Current HEAD: `475b3d89dda49e336021dbdff96542af284fc216`.
- 71 changed files; 318 commits in the PR.
- Five exact-head workflows are queued, with no PASS/FAIL yet:
  - Services explorer: `47518390546`
  - Services API: `47518390548`
  - Services Python: `47518390557`
  - Services Explorer Full-Stack E2E: `47518390550`
  - root Tests: `47518390636`
- No independent review or inline review threads are present.

### New wallet lifecycle fixes in this HEAD

The delegation expiry watcher introduced in the earlier ML-DSA master iteration held `Arc<Wallet>`, while `Wallet` also retained `Arc<DelegationExpiryWatcher>`, forming a strong-reference cycle. The current PR now stores `Weak<Wallet>` and upgrades only while handling a DAA event. It also replaces unchecked `current_daa_score + warn_window` with `saturating_add` and adds normal-boundary and `u64::MAX` regression tests.

These fixes are present in the branch but remain unverified until the current root Rust workflow completes. Independent lifecycle review should still verify watcher task shutdown/restart, no duplicate watchers after repeated wallet start/close, and no notification after wallet destruction.

### Remaining open gates

- CI remains queued; no test success is inferred.
- The six RPC cursor serializer/request-decoder unit tests are present, but a live malformed wRPC frame test and a wider dynamic-length decoder allocation audit remain open.
- The full-stack browser E2E still does not prove the Genesis v1 PQ invoice → coinbase/miner payout → maturity → ML-DSA spend → peer confirmation → restore → second spend path.
- Mainnet chain identity, strict PQ spend policy, owner-approved activation, pool payout and reorg recovery remain independent gates.
- Automatic ML-DSA master derivation currently proceeds when RPC activation status is unavailable; the offline fail-open vs fail-closed policy remains unresolved as described in §57.

**Status:** PR #20 contains the fixes and stronger development E2E in source, but none is marked verified or merged while these exact-head workflows are queued and independent review is absent.


## 59. Sixth Qaspa-history review batch: wallet integration and secret lifecycle boundaries

Ten remaining wallet overlap paths were inspected at both pinned source refs and assigned explicit dispositions in `sync-inventory/overlap-paths.tsv`:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `wallet/core/Cargo.toml` | Qaspa carries ML-DSA/stealth, zeroize and async-std dependencies; upstream adds async-lock and wasm getrandom/build-info wiring | Preserve Qaspa crypto dependencies and public feature contract; treat async runtime changes as a crate-wide migration, not import cleanup |
| `wallet/core/src/imports.rs`, `wallet/core/src/prelude.rs` | Qaspa exports MasterMetrics and async-std lock aliases; upstream exports async-lock aliases | Preserve the Qaspa public metrics surface and chosen lock family until native/WASM callers can be migrated and compiled together |
| `wallet/core/src/tests/rpc_core_mock.rs` | Qaspa mocks ML-DSA, script-version UTXO and fee-estimate RPCs; upstream mocks SeqCommit, address-v2, covenant and block-reward RPCs | Keep both RPC families represented as their service contracts are reconciled; add trait/operation contract coverage |
| `wallet/core/src/tx/generator/pending.rs` | Qaspa adds fallible signing, atomic one-shot submission and pending stealth-change recovery; upstream has a non-atomic load/store submit guard and infallible signing | Preserve Qaspa's safer submission/signing behavior and change-key lifecycle. A new security follow-up is recorded: `PendingStealthChange::clone` and `stealth_change()` duplicate secret material, while Drop uses `non_secure_erase`; audit/remove unnecessary copies or use guaranteed zeroization |
| `wallet/core/src/tx/generator/test.rs` | Qaspa tests its current compute+storage mass and stealth outputs; upstream tests multidimensional compute/transient/storage mass and storage commitment | Keep mass expectations versioned; do not silently port transaction-v1 assumptions before activation and estimator migration |
| `wallet/core/src/utxo/test.rs` | Qaspa adds stealth-notification, disconnected-event and stasis/revive regressions; upstream test module is minimal | Preserve these tests and extend live subscription, reorg, duplicate-outpoint and restore coverage |
| `wallet/keys/Cargo.toml`, `wallet/keys/src/lib.rs` | Qaspa adds ML-DSA/HKDF/zeroize dependencies and exports `keypair_mldsa`; upstream has no equivalent module | Preserve the PQ key API and scoped dependencies, but do not conflate key derivation/master custody with a spend-capable wallet signer |
| `wallet/native/Cargo.toml` | Qaspa declares a native wallet target with native CLI/core/runtime dependencies; upstream manifest is smaller and uses async-lock | Keep native-only dependencies scoped and require native plus WASM SDK builds |

### Secret-copy and spend-coverage boundary

The pending-transaction flow stores a precomputed stealth change key and the stealth account consumes it after successful RPC submission via `take_stealth_change()`, then persists the key against the real outpoint. The source shows the intended change-recovery flow, but the public `stealth_change()` accessor clones the pending secret and the pending type implements Clone. This is a concrete secret-lifetime review item, not proof of an exploitable leak. The same wallet code still uses the classical Schnorr stealth signer; this is not ML-DSA spend support.

The current tests exercise VM scripts and wallet/UTXO components separately; they do not establish the complete spend path through wallet signing, mempool admission, peer relay, reorg, and clean backup/restore.

### Updated overlap progress

- 97 of 141 overlap paths now have source-level review status and explicit dispositions.
- 44 overlap paths remain `NOT_REVIEWED`.


## 60. Seventh source-level overlap batch: PSKB, CLI, UTXO index and integration transport

Eight additional overlap paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `wallet/core/src/account/pskb.rs` | Qaspa adds stealth-aware PSKT construction and safe error propagation; the PSKB signer remains secp256k1/Schnorr and the PSKT conversion drops pending stealth-change key metadata | Preserve current classical/stealth PSKB flow; do not claim ML-DSA spend support or automatic precomputed change-key recovery after offline PSKT handoff. Add export → offline sign → import → broadcast → change recovery E2E |
| `cli/src/cli.rs` | Qaspa adds MasterAnchorCreated, MasterSeedExported and StealthScanProgress; WalletHint display is shared. Upstream adds SMT sync output, while Qaspa retains fallible account listing and shared secret parsing | Preserve these actual master/scan handlers, error reporting and secret handling; adapt SMT output with mute/terminal, old-node and secret-free-log tests. This file does not establish dedicated delegation-lifecycle notification handling |
| `cli/src/modules/export.rs` | Qaspa replaces unwrap-based export/decryption with explicit missing-key/decrypt errors and shared secret parsing | Preserve fail-closed behavior; test missing key data, wrong passwords, watch-only and encrypted mnemonic cases |
| `indexes/utxoindex/src/core/api/mod.rs`, `indexes/utxoindex/src/stores/indexed_utxos.rs` | Upstream deletes these paths; Qaspa retains script-version UTXO pagination and its DB key store | Preserve the Qaspa index API, but harden persisted-key decoding: current ScriptPublicKeyBucket/outpoint parsing uses unchecked slices and expect/unwrap. Corrupt/truncated DB keys can panic; add checked decoding and negative tests |
| `indexes/utxoindex/src/lib.rs` | Module declarations and public exports are unchanged. Qaspa allows type_complexity/while_let_on_iterator; upstream allows arithmetic_side_effects | Preserve the shared public API; justify each lint allowance against its call sites and run index-crate clippy |
| `testing/integration/src/common/daemon.rs` | Qaspa uses OS ephemeral probe/drop allocation, replaces configured gRPC/P2P ports and retains explicit wRPC ports. Upstream uses random probe/drop allocation, retains explicit gRPC/P2P ports and exposes a wRPC Borsh client | The released probe socket does not reserve the port for later service bind. Qualify retry/socket-handoff and explicit-port behavior, plus concurrent startup/shutdown and multi-node gRPC+wRPC connect/subscribe tests |
| `testing/integration/src/rpc_tests.rs` | Qaspa has broader stealth/ML-DSA/script-version RPC tests; upstream adds reward, covenant and address-v2 cases | Preserve Qaspa coverage and merge upstream regression cases without losing Qaspa network identity or protobuf tag safety |

### Additional E2E gaps confirmed

- The PSKB signer currently signs with classical Schnorr keys; the ML-DSA master/delegation API is not a PQ transaction signer.
- Converting a generated pending transaction into PSKT does not preserve its PendingStealthChange secret metadata. A post-broadcast wallet recovery scan may recover the output, but this path is not proven by the existing tests.
- The UTXO index's script-version pagination depends on decoding persisted composite keys; malformed-key handling is not yet fail-closed.
- The daemon integration harness reduces fixed-port conflicts by choosing OS ephemeral ports, but releases the probe listener before the daemon binds. Record this reservation gap and explicit-port overrides; qualify concurrent startup and bind-failure handling as well as an explicit wRPC path where supported.

### Updated overlap progress

- 105 of 141 overlap paths now have source-level review status and explicit dispositions.
- 36 overlap paths remain `NOT_REVIEWED`.


## 61. Eighth source-level overlap batch: workspace, build, consensus and script-test contracts

Ten additional paths were inspected at both pinned refs:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| `.cargo/config.toml` | Qaspa pins wasm_js getrandom and wasm MVP/reference-types flags; upstream adds rationale for the newer rustc/wasm-bindgen requirements | Preserve the actual target flags and add rationale comments; validate wasm-pack/wasm-opt/browser compatibility |
| `.github/workflows/ci.yaml` | Qaspa excludes service-only paths, provides manual dispatch and pins Lints to Rust 1.93.0; upstream pins Lints to 1.95.0. Other toolchain-install steps request stable | Preserve service workflow ownership and check shared-path coverage. Treat Qaspa rust-version 1.88.0 as the declared MSRV; validate MSRV compatibility separately from the actual CI compiler matrix |
| `Cargo.toml` | Qaspa workspace is 1.1.0 and includes ML-DSA/stealth/FFI/testnet services; upstream 2.1.0 adds SeqCommit/SMT/covenant/ZK crates and Rust 1.95 | Preserve Qaspa product/version identity and evaluate upstream feature groups incrementally |
| `consensus/core/Cargo.toml` | Qaspa has a minimal feature graph and Qaspa-specific WASM/devnet features; upstream adds a broad std/sign/metrics/atomic-mass/workflow feature graph | Map feature dependencies per target before porting; require native, WASM and no_std builds |
| `consensus/benches/check_scripts.rs` | Qaspa benchmarks current TxScriptEngine/Schnorr flow; upstream benchmarks EngineCtx and transaction-v1 ComputeCommit/covenant | Keep baseline and add ML-DSA/mixed-script verification benchmarks when engine APIs are reconciled |
| `consensus/src/consensus/factory.rs` | Qaspa DB schema version is 6 with Qaspa RocksDB budget/WAL/cache settings; upstream is version 7 with readonly-store and metadata API changes | Do not bump DB version or copy metadata changes without a Qaspa keyspace/migration inventory and old-DB open/resync/rollback tests |
| `crypto/txscript/Cargo.toml` | Qaspa adds ML-DSA/stealth; upstream adds arkworks/Groth16 and expanded EngineCtx/WASM features | Preserve Qaspa PQ dependencies; defer the larger ZK stack absent an explicit product/protocol requirement |
| `crypto/txscript/examples/kip-10.rs` | Qaspa uses the current TxScriptEngine API; upstream uses EngineCtx and v1 transaction fields | Keep the example aligned with the Qaspa engine and add a compile/run smoke test on API migration |
| `crypto/txscript/test-data/script_tests.json` | Qaspa and upstream corpora differ in enabled/disabled opcode vectors (including CAT/SUBSTR vs BLAKE2B_WITH_KEY) | Reconcile every opcode against Qaspa's script-version map; do not merge test vectors without activation/compatibility review |
| `math/benches/bench.rs` | Qaspa explicitly uses wrapping arithmetic and masked divisors; upstream uses ordinary arithmetic and clippy allowances | Preserve defined overflow behavior so benchmark results are stable across debug/release builds |

### Updated overlap progress

- 115 of 141 overlap paths now have source-level review status and explicit dispositions.
- 26 overlap paths remain `NOT_REVIEWED`.


## 63. Seventh source-level overlap batch: staging consensus, UTXO index migration, PSKB and address manager

Five additional same-path files were inspected at both exact baseline refs and assigned explicit dispositions:

| Overlap path | Source-confirmed difference | Safe disposition |
|---|---|---|
| `consensus/src/consensus/factory.rs` | Qaspa clears only the pruning UTXO-stable flag for staging consensus; upstream also clears the pruning SMT-stable flag | Defer the additional persistent flag with the KIP-21/SeqCommit SMT store package; include versioned DB upgrade, staging/archive defaults, crash recovery and the invariant UTXO stability implies SMT stability |
| `indexes/utxoindex/src/core/api/mod.rs` | Qaspa exposes script-version UTXO lookup with a raw full-key cursor; upstream deletes this module path and moves to ordered DAA-score pagination plus covenant-ID pagination | Preserve Qaspa script-version scans for stealth/PQ wallet discovery; add DAA/covenant page APIs as versioned extensions after protobuf tag allocation is resolved |
| `indexes/utxoindex/src/stores/indexed_utxos.rs` | Qaspa stores keys as 2-byte script version + 8-byte script length + script + 36-byte outpoint; upstream removes this file and moves the shared model to `indexes/core/src/indexed_utxos.rs`, adds DAA score to ordered key suffixes and optional covenant ID to compact entries | Treat as a storage-layout migration, not a file move. Preserve script-version access and legacy DB decoding; require old-DB backfill, restart/crash/reorg and cursor-version tests |
| `wallet/core/src/account/pskb.rs` | Qaspa maps address extraction to `Option<Address>` with `.ok()`, preserving stealth/custom-script UTXOs; upstream uses `.unwrap()` and adds covenant ID | Merge covenant ID but retain optional/fallible address handling; test regular, stealth, unknown-script and covenant UTXOs |
| `components/addressmanager/src/lib.rs` | Qaspa subtracts persisted ban timestamps directly; upstream uses `saturating_sub`. Qaspa also filters iterator errors in banned-address enumeration, while upstream unwraps | Port saturating time subtraction with future-timestamp/clock-regression tests; preserve non-panicking iterator handling. Audit existing ignored DB write errors separately rather than copying panic-on-error behavior |

### Shared index-core path outside the overlap manifest

Upstream substantially rewrites the existing common-base `indexes/core/src/indexed_utxos.rs` compact-entry type into a shared DAA/covenant-aware data model; the path itself is present and unchanged in Qaspa, while Qaspa's active UTXO index remains under `indexes/utxoindex/src/stores/indexed_utxos.rs`. The upstream version defines DAA-ordered script-key groups, DAA/covenant page cursors and a `CompactUtxoEntry` with optional covenant ID. Its custom Serde deserializer and frozen bincode fixtures cover an upstream pre-Toccata two-field entry (`amount`, `is_coinbase`) and the post-Toccata addition of an optional covenant ID. This is an upstream-only content delta, recorded in `non-overlap-source-review.tsv`, not an added path or a same-path overlap.

That bincode compatibility does not establish compatibility with Qaspa's common-base three-field entry (`amount`, `block_daa_score`, `is_coinbase`). Upstream moves the DAA score into the ordered key suffix. Qaspa migration must account for both the old value layout and the new key layout; the upstream two-field compatibility decoder is not a substitute for a Qaspa-specific migration or controlled rebuild.

**Migration consequence:** before moving Qaspa's UTXO index to the shared model, freeze the database schema version, define whether to dual-read/write or perform a controlled rebuild, and test old database open, interrupted backfill, restart, reorg, cursor continuation and script-version stealth scan parity. A compile-clean crate move is not storage compatibility proof.

### Updated review progress

- The latest overlap ledger now has source-level review status and explicit dispositions for all 141/141 paths; no `NOT_REVIEWED` overlap rows remain.
- The separate non-overlap sidecar now has 9 reviewed paths; it does not inflate the overlap count.

## 64. Latest PR #20 refresh: active-stream cancellation test (2026-12-05)

The latest live refresh supersedes §58's earlier HEAD snapshot:

- PR #20 remains open, non-Draft and mergeable, based on Qaspa master `d32b0316c63b20b87f9bd3341f498c777317cc72`.
- Current HEAD at this point-in-time snapshot: `475b3d89dda49e336021dbdff96542af284fc216`; 71 changed files and 318 commits.
- This snapshot added an active-stream cancellation integration test in `services/api/internal/platform/kaspad/client_test.go`; it uses a bufconn server and asserts `context.Canceled`, stream disconnect, response-channel/cancel cleanup and server-side cancellation.
- These run IDs are historical; the latest exact-head status is recorded in §68.
- No independent review or inline review threads are present.

**Disposition:** this closes an important test gap in the cancellation path at source level, but the implementation is still not CI-qualified or independently reviewed. The full-stack devnet workflow remains development E2E, not PQ monetary E2E or mainnet readiness.


## 62. Ninth source-level overlap batch: dependency lock, test harness and CI helper contracts

The final ten previously unreviewed overlap paths were inspected at both pinned refs and dispositioned in sync-inventory/overlap-paths.tsv:

| Overlap path | Confirmed difference | Safe disposition |
|---|---|---|
| Cargo.lock | Qaspa resolves ML-DSA rc.7 and a distinct graph with both newer and older package versions: tokio is newer than pinned upstream, while bitflags and spin are older | Keep per-package decisions visible; stable ML-DSA migration remains a separate gated task with API/zeroize/known-answer/native/WASM checks, rather than a blanket graph refresh |
| check | Qaspa adds macOS wasm-capable clang selection; upstream adds lists compiled/linted by cargo clippy --target wasm32-unknown-unknown --tests, including wasm32-sdk where needed | Preserve compiler fallback and align compile-check crates/features with CI. These helper commands do not execute the separate wasm-pack test --node runtime suite |
| cli/Cargo.toml | Qaspa adds ML-DSA, zeroize, qrcode and wasm RNG dependencies | Preserve scoped CLI features and secret-handling checks |
| clippy.toml | Qaspa threshold is 12; upstream threshold is 10 with arithmetic allowances | Keep lint policy deliberate and avoid broad arithmetic-side-effects suppressions |
| indexes/utxoindex/Cargo.toml | Qaspa enables Tokio multi-thread testing; upstream adds zerocopy/itertools and feature flags | Add dependencies only when implementation requires them; validate index crate tests |
| testing/integration/Cargo.toml | Qaspa includes ML-DSA/stealth/wallet test dependencies; upstream adds SeqCommit/SMT/wRPC dependencies | Preserve Qaspa-specific suites and add upstream integration dependencies only alongside implemented features |
| testing/integration/src/common/utils.rs | Qaspa uses a rough legacy fee/mass estimate; upstream uses a fee calculator | Treat the helper as test-only approximation; PQ acceptance tests must use the actual Qaspa mass calculator |
| testing/integration/src/daemon_integration_tests.rs | This Qaspa file contains four legacy daemon tests; UTXO propagation globally sets KASPA_DISABLE_STEALTH_POLICY without restoring it. Dedicated stealth/ML-DSA suites live in separate modules | Isolate configuration for tests sharing a process, preferably per daemon; a scoped environment guard must cover all same-process readers. Do not infer leakage across separate test processes from this mutation alone |
| testing/integration/src/lib.rs | Qaspa exports stealth_flow, mldsa_master and airgap_mldsa suites | Preserve and explicitly schedule these test modules; their existence alone is not full PQ spend E2E |
| testing/integration/src/mempool_benchmarks.rs | Qaspa has a smaller legacy throughput harness; upstream adds fee/mass/covenant/lane workloads | Preserve the baseline and add class-aware ML-DSA verification/mixed-input benchmarks before changing resource limits |

### Review completion and remaining commit-level work

- All 141/141 overlap paths now have source-level dispositions; there are no NOT_REVIEWED overlap rows.
- The commit ledger remains a separate task: 117/369 commit rows have explicit source/patch dispositions, and 252 still need parent/patch review. Completing path review does not imply all commit history has been semantically reviewed.
- The Qaspa-side and upstream-only sidecar has six reviewed high-risk paths; the overlap count does not include them.
- PR #18 remains Draft: this completes the source-path inventory pass, not a production merge decision or the full semantic review of all 372 current commit rows (172 upstream-side + 200 Qaspa-side).


## 65. Eighth source-level overlap batch: notification compounding and index dependencies

Three more same-path files were inspected and dispositioned:

| Overlap path | Source-confirmed difference | Safe disposition |
|---|---|---|
| `notify/src/subscription/compounded.rs` | Qaspa adds a specialized BlockAdded state machine with independent full/reduced subscriber counters; full subscribers request stealth outputs and mask reduced subscribers | Preserve the state machine. Existing unit tests cover add/remove and interleaved full/reduced masking/reveal; add transport-level gRPC/wRPC scope round trips |
| `notify/src/events.rs` | Qaspa appends `StealthUtxosChanged` and `MasterDelegationExpiringSoon` to EventType/EventArray (11 entries vs upstream's 9) | Preserve append-only discriminants and event-array indexing. EventType presence alone does not prove production payload/handler wiring |
| `indexes/utxoindex/Cargo.toml` | Upstream adds `itertools`, `zerocopy`, zerocopy-enabled hashes and hashmap-enabled utils for the shared DAA/covenant index model | Adopt only with the reviewed shared index model and storage migration; validate native/WASM feature resolution |

### Two related Qaspa-side notification divergences

The sidecar now separately records two paths that changed only on the Qaspa side and are **not** part of the 141 overlap count:

- `notify/src/scope.rs`: Qaspa adds `include_stealth_outputs` to `BlockAddedScope` using custom serializer v2, while custom-v1 decode defaults the flag to false. It appends `StealthUtxosChangedScope` and `MasterDelegationExpiringSoonScope`. The stealth scope retains duplicate version entries and compares length plus one-way membership; canonical set identity and Eq laws require qualification at construction/deserialization and subscription-mutation boundaries. Empty means ALL and must remain consistent with subscription transitions. Preserve old custom-v1 decode and append-only Scope discriminants; require version-set/ALL and Borsh/JSON/wRPC/gRPC compatibility checks without claiming production delivery.
- `notify/src/subscription/array.rs`: Qaspa selects the specialized BlockAdded subscription for both single and compounded arrays; upstream uses the generic OverallSubscription. This is required for the full/reduced stealth-output subscription behavior.

### Notification delivery is not yet end-to-end proven

`notify/src/notification.rs` contains `StealthUtxosChangedNotification` only inside `test_helpers::TestNotification`; it is not a production Notification variant in that module. Separate RPC message types for stealth UTXO and delegation-expiry notifications exist in `rpc/core/src/model/message.rs`. Therefore the plan must not infer a production event delivery path from the EventType/Scope enum or RPC message definitions alone.

Before claiming these notifications are production-ready, trace and test:
1. producer source and lifecycle (including reorg/duplicate/out-of-order behavior);
2. event registration and subscription state;
3. script-version filtering and wallet identity isolation;
4. RPC/gRPC/wRPC request, response and payload conversion;
5. disconnect/reconnect, cancellation and clean wallet close;
6. backward-compatible v1 BlockAddedScope decode and new v2 encode.

### Updated review progress

- The latest overlap ledger has 141/141 source-reviewed paths and no `NOT_REVIEWED` rows.
- The separate non-overlap sidecar contains 9 reviewed one-sided paths; these do not inflate overlap or commit review counts.


## 66. Current audit completeness and execution boundary (2026-12-05)

The live inventory at PR #18 HEAD `363f26984a48bad6991e4b77b8652ecfe186464f` has been re-counted directly from the machine-readable files:

- **141/141 same-path overlaps** have non-empty source review status, disposition, evidence and review timestamp. No overlap row remains `NOT_REVIEWED`.
- **8 one-sided high-risk source paths** are recorded in `non-overlap-source-review.tsv`; they are separate from the overlap count.
- **217/369 commit rows** have explicit patch/scope review status (112 upstream and 105 Qaspa); **152 commit rows remain unreviewed**. Commit inventory and overlap coverage are different dimensions. The live TSV was recounted directly: 123 `REVIEWED_SOURCE_PATCH`, 51 `REVIEWED_SCOPE`, and 195 `NOT_REVIEWED` rows.
- All 669 upstream and 2,475 Qaspa changed paths are inventoried for the pinned refs. This does not prove that every commit's semantic effect, merge parent or transitive consumer has been reviewed.
- PR #18's latest exact-head root CI run `47520304546` has eight jobs queued; no PASS is claimed. PR #18 remains Draft with no independent review or inline threads.
- PR #20's latest exact HEAD is `475b3d89dda49e336021dbdff96542af284fc216`; its five workflows are queued and no independent review is present.

### What is now established

The path-level reconciliation pass has identified and documented the high-risk interfaces and incompatibilities: opcode map collisions, gRPC field-number collisions, transaction/version/mass activation coupling, UTXO index storage migration, wallet/PSKT signer and fee assumptions, network identity gaps, and service readiness/resource-bound issues. Each overlapping path now has a source-level disposition and evidence note.

The mempool-size distinction is explicitly corrected: Qaspa's VM caps each pushed element at 2,500 bytes and complete scripts at 10,000; consensus `max_signature_script_len` is 10,000; but mempool standardness separately caps the entire input `signature_script` at 2,500. The 3,739-byte PQ key-hash scriptSig therefore passes VM/consensus but fails mempool relay. A class-aware 4,000-byte exception for only the approved PQ key-hash class is a candidate policy, not an approved global change. See §§2.2 and 11.

### What is not established

- A complete semantic review of all 372 current commit rows and every merge-parent topology.
- The final owner-approved Qaspa chain ID/genesis lineage, PQ spend policy, ML-DSA suite/context/opcode, activation schedule, economics and privacy threat model.
- An independent cryptographic/protocol review of the PQ invoice design and ZK/covenant packages.
- A production ML-DSA wallet receive/spend path, coinbase maturity, peer relay, backup/restore and reorg E2E.
- Mainnet or pooled-mining readiness.

**Execution rule:** the documentation now supports starting and continuing bounded Phase 0/1 review work, and a specific implementation package may proceed only after its own commit/consumer evidence and owner decisions are satisfied. Do not treat 141/141 path review as a blanket authorization to port all upstream commits or to launch mainnet.


## 63. Ninth commit-history review batch: ML-DSA test claims, network harness and wallet/CI fixes

Eight Qaspa history commits were inspected at patch level and dispositioned in commit-review-ledger.tsv:

- ML-DSA test expansion (5dd22b3): the historical suite adds serialization/trait coverage, but its original zeroization test only verifies a copied byte vector's length after Drop, and it explicitly tests secret-key cloning. This is not cryptographic zeroization evidence; later changes remove clone paths and add zeroize-backed secret handling.
- Network E2E scaffolding (f7bba74): the bash script starts five nodes and checks RPC/peer counts; Rust tests are ignored, is_alive() is hardcoded true, and block-propagation tests explicitly do not mine or submit a transaction. It is not an ML-DSA network transaction E2E and must not be counted as such.
- Test correctness fixes (94c33ad): preserves the coinbase flag from RPC, uses monotonic node IDs after node removal and fixes Result handling. These are valid fixes; process-global stealth-policy mutation remains a separate test-isolation concern.
- Wallet mass tests (e357e8a): dynamic validate() expectations avoid brittle stage counts after Qaspa mass parameter changes; exact consensus/wallet fee-mass vectors are still required.
- Stealth UTXO fallback (95f6482): adds a block-scan fallback when the UTXO index is unavailable, including coinbase maturity and spent-output tracking. It currently relies on error-string matching, unwraps RPC errors, lacks explicit reorg snapshot restart and needs bounds/cancellation before production reliance.
- ML-DSA receive/delegation fix (b96a40e): rejects unsupported Level3/5 receive addresses while the current address version only supports Level2 and validates nonce against the maximum stored nonce, with an unsorted-store regression test.
- Fallible ML-DSA API (86bfd54): adds try_generate_keypair/try_sign and FFI error propagation; compatibility wrappers intentionally still panic and the old signing function remains deterministic/empty-context. PR #19 requires hedged/context-bound signing before any genesis claim.
- WASM/secret lifecycle fix (5660ddb): validates secret/public deserialization lengths, uses zeroize-backed SecretKey Drop and configures getrandom 0.3 for WASM. Later Zeroizing seed-lifetime work must remain in place.

A further eight Qaspa history commits covering wallet runtime startup, OS-ephemeral daemon ports, centralized getrandom configuration, Docker cache-only E2E, explicit ignored test-target selection, wasm-opt reference-types, gRPC notification conversion and Flutter wallet import were also reviewed. The complete 450-path `0f37a815` review now accounts for 448 Flutter additions and the .gitignore/Rust airgap-test changes. Source-family review covers core/bridge/entrypoint/DI and feature stores/usecases/navigation; UI templates and generated outputs have explicit path/blob-only coverage where applicable. All 198 historical .dart_tool paths are absent at pinned master, but some machine-local plugin manifests remain. The bridge is still unfinished, and displayed-backup mnemonic binding must be corrected before real Flutter qualification; this is not a demonstrated live funds-loss scenario. The Rust event-wait change retains its assertion but does not place a strict timeout around each awaited mining call. See the ledger and large-import path manifest for exact source and coverage limits.

Commit-level progress is now 133/369 reviewed (91 source/patch reviews and 42 scope dispositions); 236 rows remain. The 141/141 source-path overlap ledger is complete, but this does not substitute for the remaining commit-parent/patch review.


## 64. Tenth commit-history review batch: upstream consensus-state and RPC bundles

Eight upstream commits were inspected at patch level and dispositioned in commit-review-ledger.tsv:

- SeqCommit state migration (a92c4f9): replaces the accepted-id digest vector with a transparent single-hash type while preserving serialized sequence form and empty legacy placeholders. This is coupled to KIP-21/Toccata activation and virtual-state DB decoding; Qaspa must not port it independently of a database/restart compatibility matrix.
- ComputeCommit, mass and wallet generator bundle (6768648): changes transaction input commitments, multidimensional mass and wallet/PSKB/WASM generation. It is a coherent transaction-v1/covenant/consensus bundle; do not cherry-pick isolated pieces or claim ML-DSA spend parity from the classical wallet changes.
- Consensus no_std migration (`f7d78773`) raises workspace MSRV from 1.91 to 1.95, changes feature/collection/error graphs, and rewrites JSON transaction-map decoding to parse version-dependent input/output shapes before narrowing by version. Default atomic mass remains atomic; the reduced feature path uses Cell. Defer against Qaspa MSRV 1.88 until native concurrency, ML-DSA/error and legacy JSON/WASM vectors are preserved. The expanded no_std CI runs clippy, not embedded runtime tests.
- Covenant UTXO index (af6ff23): adds persistent index and paginated RPC. Defer until covenant script/output semantics and Qaspa DB schema migrations are approved.
- GetTransactionsByAcceptingBlock RPC (4863866): potentially useful for Explorer/indexer, but not a consensus prerequisite. Port only if the product requires acceptance-grouping semantics and can cover pagination/reorg behavior.
- R0 G16 SDK update (`68bd2e91`) upgrades the Groth16 SDK dependencies/VK/fixtures and removes Succinct Rust/WASM builder APIs and examples. Native tag 0x21 and verifier dispatch remain through `kaspa-r0-recursion-legacy =0.1.0`, with deprecation annotations; an SDK dependency upgrade does not demonstrate repair or removal of that consensus path. Defer the absent Qaspa ZK package pending explicit rule choice, external legacy-crate review and old/new verifier/SDK vectors.
- SeqCommit lane-proof RPC (2787953): depends on SeqCommit, SMT lanes, pruning/finality and selected-chain proofs. Defer as a complete KIP-21 protocol bundle, not an isolated RPC endpoint.
- WASM sighash mapping fix (3563f06): found a real Qaspa bug: AllAnyOneCanPay mapped to ANY_ONE_CAN_PAY without the ALL bit. PR #20 now fixes it to ALL | ANY_ONE_CAN_PAY and adds a regression test covering all six consensus sighash values.

Commit-history progress is now 146/369 reviewed (99 source/patch reviews and 47 scope dispositions); 223 rows remain. The remaining ledger includes merge-ancestry/conflict-resolution commits and additional docs, CI, wallet and consensus patches. The 141/141 overlap path review is complete, but full history review remains ongoing.


## 67. Ninth bounded upstream review batch: Toccata cleanup, wallet covenant and SDK migration

Sixteen additional upstream commit rows have explicit patch/scope dispositions in the commit ledger:

- The two-parent `Toccata (#1000)` merge `af1b9724` changes 357 paths against its first parent. Its tree is exactly second parent `0ae28f93`, and second-parent/combined resolution deltas are empty. All 103 imported commits have explicit source/decomposition coverage in the ledger; this proves merge provenance, not a qualified consensus rollout. DEFER the monolithic activation/state/protocol package and preserve the separately selected Qaspa reconciliation slices.
- Wallet covenant binding (#896) must preserve covenant metadata through PaymentOutput → TransactionOutput → PSKT; defer with tx-v1/PSKT/RPC and mass changes.
- The consensus-client CovenantBinding change (#935) introduces shared mutable `Arc<Mutex>` state and custom Borsh serialization with lock unwraps; defer with the WASM client API and test lock-poison, concurrency and serialization behavior.
- Toccata cleanup parts 1–6 remove activation gates, pre-Toccata validation, script limits/sigop counting, standard mass/fee transitions, protocol-version negotiation and forked parameters. They assume Toccata has already activated. Do not port them before Qaspa's own activation and legacy replay/peer compatibility are proven.
- P2P cleanup `c338d495` removes versioned legacy header conversion, v7/v8 registrations and full-block IBD client paths, then makes body-only IBD requests unconditional. The minimum-version cutoff already existed in its parent, and full-block serving remains. Defer while Qaspa still advertises protocol 9 and supports v7/v8; qualify the intended peer/header transition before removing reachable compatibility paths.
- Windows RISC0 changes have different roles: `e76968e3` adds the allocation/link stub and changes seal conversion; `98a4ccd8` removes that stub/build code; `4edcbbcc` only comments an already-present export-syscalls dependency stanza. Reject replay of the absent-platform patches in the current Qaspa baseline, and independently review allocation ownership/linking if a ZK package is later accepted.
- Separate the ZK packages: `a8951cd4` adds the Rust/WASM proof-to-script SDK and examples, while its verifier production change is whitespace; `72f814ed` hardens existing ZK parsing/metering and changes KIP-21 shortcut commitments and SMT metadata. Neither should be described as one initial precompile/streaming-import implementation. Defer each with its recorded dependencies, Qaspa activation/opcode/DB/IBD gates and independent cryptographic/pricing review.
- `4edcbbcc` couples workflow 0.19, wasm-bindgen 0.2.126, reqwest/tungstenite and wRPC TLS/ABI updates. getrandom 0.2/0.3/0.4 lock identities already exist; the patch adds per-crate WASM features/backend configuration, WasmPtr/Serde adapters and conditional native ring-provider initialization. Qaspa already has its getrandom 0.3/WASM flags. `./check` compiles/clippies the WASM test crates without executing them. Defer the coordinated migration until native/Windows/Node/browser runtime, TLS-root/provider/default-feature and serialization matrices pass; the patch does not establish removal of all C dependencies.
- The cursor-comment-only protobuf change and Toccata documentation guide do not require code ports.

### Bounded independent correctness fix identified

Upstream commit `ecb9b1f5` corrects Qaspa's exact bug in `OpTxOutputAmount` and `OpTxOutputSpk`: the error reported `tx.inputs().len()` when validating an output index. The fix uses `tx.outputs().len()`. A regression test with 3 inputs and 2 outputs was added to PR #20 for both opcodes. This is a diagnostic correctness change, not a consensus rule change; root CI is still required before it is counted as verified.

### Updated commit review progress

- 162 of 369 commit rows now have explicit patch/scope review status (112 upstream, 50 Qaspa).
- 207 commit rows remain unreviewed, including merge-parent topology and lower-priority docs/build/maintenance history.


## 68. Latest PR #20 refresh: output-index diagnostics and current verification (2026-12-05)

PR #20 has advanced beyond the §64 snapshot:

- Current HEAD: `e5f8ea54ed847f064bc3376fa57770e11f41a0ae`.
- 75 changed files and 322 commits; open, non-Draft and mergeable, based on Qaspa master `d32b0316`.
- A source-level review found Qaspa's `OpTxOutputAmount` and `OpTxOutputSpk` report `tx.inputs().len()` when an output index is invalid. Upstream commit `ecb9b1f5` corrects this to `tx.outputs().len()`. PR #20 now carries the two-line fix and a regression test with three inputs and two outputs, covering both opcodes.
- The branch also includes the request-context cancellation integration test, WASM sighash mapping correction, per-config mining test isolation and wasm-opt reference-types setting described above.
- Exact-head workflows are all queued: Full-Stack E2E `47519983176`, Explorer `47519983245`, API `47519983174`, Services Python `47519983183`, root Tests `47519983263` (eight jobs). No PASS/FAIL is claimed.
- No independent review or inline review threads are present.

**Disposition:** the output-index change is a bounded diagnostic correctness fix, not a consensus rule change. It is implemented but unverified until root Tests pass. The broader PR remains unmerged and not production-qualified.


## 65. Eleventh commit-history review batch: stealth wallet lifecycle, address scans and DB resource handling

Twelve additional Qaspa commits were reviewed at patch level:

- d2225fbe: replaces an unsafe cast-based test mutation of StealthAccount creation DAA with an AtomicU64 override and returns the matched DelegationId with the delegation record. This removes a real aliasing/UB hazard. The same commit included Flutter build/test-cache artifacts; later cleanup and the current master tree show no tracked Flutter build/test_cache/.dart_tool artifacts.
- 61f637ca: changes ML-DSA master signing to fallible try_sign and schedules best-effort TTL only when ephemeral outputs are marked removed/orphaned, not for live UTXOs. Preserve this distinction so active but old outputs do not lose keys.
- 9cd3600a: adds a wallet/daemon test that revoking a delegation marks its funded stealth UTXO Orphaned(DelegationRevoked), and a sweep test that verifies precomputed stealth change keys are stored before mining/scanning. These are meaningful wallet lifecycle regressions, not network-peer propagation proof.
- c50d7fb4: adds address-index maps to derivation scans and skips missing/unknown-address UTXOs rather than panicking. Keep fail-closed filtering and ensure skipped entries are surfaced as incomplete scans, not silently treated as a complete balance.
- 1a70d617: prevents AddressTracker refcount underflow panic. Its gRPC fallback maps unsupported stealth/master-delegation events to an empty UtxosChanged notification; that avoids panic but can mislead gRPC consumers. Prefer explicit filtering or a fallible unsupported-event conversion.
- d14f1ec3: marks Flutter ValidateAddressUseCase injectable; keep only with generated module-registration coverage and shared Rust/WASM address validation parity.
- f8d17c35: hardens legacy wallet decryption parsing and master-key derivation, but silently maps every explicit unsupported testnet suffix to testnet-10. PR #20 fixes this: absent suffix or explicit 10 may use Qaspa testnet-10 parameters; explicit unsupported suffixes now fail fast, with regression tests.
- d808060e: hashes DB paths into unique WAL subdirectories, uses saturating block-level arithmetic and maps empty optional-header parents to None. The pruning-point accessor still unwraps store reads and needs a fallible API or corruption tests.
- f47a36ad / f9ae6c3a / 8d99e780: the initial DB file-descriptor fallback used a minimum of 128 and could exceed the remaining budget; follow-ups correctly cap retry budgets to remaining descriptors for consensus and UTXO index DBs. Preserve bounded retries and stress-test concurrent DB opens under low RLIMIT_NOFILE.
- 0ec18371: replaces hand-written JSON Simnet overrides with typed Params/OverrideParams and explicit ForkActivation::never(); keep temp override filenames unique under parallel tests.

The explicit testnet suffix correction is an important chain-identity invariant: a Testnet-12 identity must never silently resolve to Testnet-10 parameters. Qaspa currently only defines Testnet-10 parameters, so unknown explicit suffixes should fail until their own parameter set is implemented.

Commit-history progress is now 158/369 reviewed (111 source/patch reviews and 47 scope dispositions); 211 rows remain. Source-path overlap remains complete at 141/141.


## 69. Live ledger and PR refresh (2026-12-05)

The previous section's count was stale relative to the committed machine-readable ledger. Recounting all 369 data rows in `commit-review-ledger.tsv` on PR #18 branch `docs/rusty-kaspa-full-sync-plan` gives:

- 217 reviewed: 164 `REVIEWED_SOURCE_PATCH` and 53 `REVIEWED_SCOPE`.
- 112 upstream reviewed (70 source/patch, 42 scope) and 105 Qaspa reviewed (96 source/patch, 9 scope).
- 152 remain `NOT_REVIEWED` (60 upstream, 92 Qaspa).
- 141/141 overlapping paths remain dispositioned; eight high-risk one-sided paths remain separately reviewed.

This is a consistency correction, not a claim that the remaining commits have been semantically reviewed. The PR #20 source branch has advanced to `812ae49b5cc37c9048e86d78c947c6cbb46b7ac2`; its 13 exact-head checks were queued at refresh time. PR #18 is at `ae62394fe3017162bb5e9abf1655a8447164e7e0`; its 16 exact-head checks were queued. Neither queued state is PASS, and neither PR has an independent APPROVED review recorded at this refresh. Refresh both HEADs and check runs again before any merge decision.


## 70. Additional Qaspa wallet/API history review and RPC error propagation (2026-12-05)

Two previously unreviewed Qaspa commits were inspected at full patch level and dispositioned in `sync-inventory/commit-review-ledger.tsv`:

- `99aabc225fc8ee3cda37df8e14c1d8b878632038` (delegation ID and store reload): the account's `delegation_id` is a local reference, not the authority itself. Missing or invalid local references are cleared; subsequent metadata resolution falls back through the master anchor and validates the stored record's anchor, account ID, public keys, active status and validity window. The `current_daa=0` case is treated as unknown rather than expired. The patch adds missing-record and repeated-storage-reload tests. Preserve this behavior only with the existing fail-closed spend checks; do not treat a local ID as proof of delegation authority.
- `c3e0e4523074a850fa83ee0329ac3901e697005f` (stealth address handling): generic address-to-script and miner/RPC paths now reject Stealth addresses that require ephemeral output data; native and RPC regression tests cover the boundary. The historical commit also carried temporary log/cache artifacts, which are absent from the current PR #20 tree.

The second review exposed a remaining API correctness issue in the current branch: address UTXO and balance RPC helpers converted UTXO-index read failures into successful empty results via `unwrap_or_default()`. This can report a zero balance when the index is unavailable or faulty. PR #20 now propagates these failures as RPC errors in commit `c120f2fdf54914d3002581b502ded68af9d49103`. This is a narrow error-semantics correction; it does not alter consensus or wallet policy and must pass the exact-head Rust/API checks before acceptance.

Ledger recount after these reviews: **176/369 reviewed** (125 source/patch, 51 scope), with **193/369 still unreviewed** (60 upstream, 133 Qaspa). The 141/141 overlap-path dispositions remain unchanged. This is not completion of the 369-commit audit.


## 71. Additional consensus, wallet, mining and WASM history review (2026-12-05)

Five more previously unreviewed Qaspa commits were inspected at patch level and recorded in the commit ledger:

- `1f44aa2f45eaf158495988aa9dc57cf862bbecac`: fixes the `TooManyOutputs` diagnostic to report the configured output limit rather than the input limit. This is not a consensus acceptance change; exact error-value regression coverage remains required.
- `9d3af17904329c885c2ae0ac570b52428e841d14`: corrects the Stratum miner's `Uint256::from_le_bytes` call to use the returned `[u8; 32]` value directly. This is a compile fix and does not alter the PoW hash or target comparison.
- `4b705b11d41af57902bf95b84c75f8e926863420`: improves fallible maturity-setting and RPC/WASM error paths, but its fallback from any unknown Testnet suffix to Testnet-10 is unsafe because it blurs network identity. Keep the Result-based API changes; reject the fallback. The current PR #20 source now fails closed for explicit unsupported suffixes.
- `e671e73775ea1a82fd066b29a162589edf77770a`: adds target-specific getrandom 0.3 WASM backend wiring. Keep it scoped to wasm32 and require WASM/native matrix checks.
- `0ea32ac082f4b84e404aa8cfabd2d30e4884bbc4`: converts UTXO-index blocking-task join panics to storage errors and returns explicit NoUtxoIndex; the remaining address-query `unwrap_or_default()` masking was separately fixed in PR #20 commit `c120f2fdf54914d3002581b502ded68af9d49103`.

The machine ledger now records **189/369 reviewed** (138 source/patch, 51 scope), including 112 upstream and 77 Qaspa rows; **180 remain NOT_REVIEWED** (60 upstream, 120 Qaspa). The review remains bounded and does not imply all merge ancestry or low-priority maintenance commits have been semantically audited.


## 72. Consensus and test-history verification (2026-12-05)

Eight additional Qaspa commits were reviewed and dispositioned in the ledger:

- The malformed stealth-address RPC test now constructs an invalid value directly so it actually reaches service validation instead of tripping the constructor's debug assertion.
- The coinbase-maturity test migrated from removed `prior_*` override fields to the current Simnet blockrate override, with Crescendo explicitly disabled.
- The ML-DSA reorg test has a larger but still finite peer-sync wait budget; the synchronization predicate is unchanged.
- FFI test calls now use required unsafe blocks after the API was marked unsafe; production FFI behavior is unchanged.
- A three-commit sig-op mass test sequence was reviewed end-to-end: the initial 1250 value does not fit the u8 field; the next attempt targets the coinbase transaction, which has no inputs; the final correction uses regular `txs[1]`, ten inputs and `sig_op_count=255`, giving 2,040,000 mass against the 2,000,000 limit. Only the final test patch is valid evidence; intermediate commits are explicitly marked superseded.
- A txscript test cleanup preserves the exact stealth script bytes while avoiding dynamic concatenation.

The ledger now records **190/369 reviewed** (139 source/patch, 51 scope): 112 upstream and 78 Qaspa; **179/369 remain NOT_REVIEWED** (60 upstream, 119 Qaspa). This review is still partial; the remaining high-risk PQ, consensus, RPC and wallet commits must be inspected before claiming the complete 369-commit audit.


## 73. Atomic ephemeral-key reload fix (2026-12-05)

A deeper read of the wallet storage path found that the 1561707 delegation/expiry change also cleared in-memory ephemeral keys before file I/O and authenticated decryption. The unlock caller ignored the load error. If the encrypted key file was temporarily unreadable or corrupt, a wallet could unlock with an empty in-memory stealth-key store while hiding the failure.

PR #20 now loads and authenticates the disk snapshot before replacing memory. If the file is absent, stale in-memory entries are still cleared intentionally; if read/decode/decrypt fails, the existing memory and modified flag are preserved. The unlock caller logs the error. A regression test covers corrupt storage preserving an existing entry. The remediation is present on the current PR #20 branch. This fix is not yet CI-qualified.

Ledger status: **210/369 reviewed** (159 source/patch, 51 scope); **159 remain NOT_REVIEWED** (60 upstream, 99 Qaspa). The remaining wallet/RPC/PQ commits still need patch-level review.


## 74. Address construction and wallet error-handling audit (2026-12-05)

Five additional Qaspa wallet/address commits were reviewed and recorded:

- The stealth account work improves RPC-not-connected handling and address prefix/version checks, but an intermediate simulated-UTXO helper generated random, unrelated stealth key material and returned an empty script for invalid regular addresses. A later patch reverted this helper to require a valid non-stealth address; current PR #20 contains no generated Dart cache/temp files.
- The address-script refactor correctly makes generic `pay_to_address_script` reject stealth addresses that require ephemeral output data, makes missing scan extents and invalid WASM UTXO ranges return errors, and validates Flutter send inputs through the wallet address parser.
- The same history downgraded `Address::new` runtime invariants to `debug_assert!`, a release-only regression. PR #20 restores all-build assertions and adds regression tests in the current PR #20 branch.
- The RPC converter now emits null for unrepresentable/nonstandard script addresses. This is acceptable for optional display metadata but must never be reused as an authorization or validity check; extraction failures remain intentionally non-fatal for block display.
- Wallet builder methods now avoid panics but silently discard setter errors because the fluent API returns Self. Keep this as best-effort convenience only; production configuration should use fallible setters or verify the final configuration. Shutdown/cancel paths now log or return errors instead of panicking; callers must not interpret best-effort stop as confirmed shutdown.

Ledger status: **217/369 reviewed** (164 source/patch, 53 scope): 112 upstream and 105 Qaspa; **152/369 remain NOT_REVIEWED** (60 upstream, 92 Qaspa). This remains a partial audit; the outstanding 114 Qaspa rows still include wallet/RPC/PQ and merge ancestry.


## 75. gRPC stealth notification parity and remaining cross-cutting review (2026-12-05)

Patch-level review of `89c9d6782994bdd203b6777996291d09d8ecc2d1` found that the gRPC server intentionally drops the dedicated `StealthUtxosChanged` and `MasterDelegationExpiringSoon` notifications because the current gRPC protobuf protocol has no corresponding payload. This is a transport difference, but not yet a proven stealth-scanning failure: `wallet/core/src/utxo/processor.rs` explicitly subscribes to both the dedicated stealth scope (wRPC) and wildcard `UtxosChangedScope` (gRPC fallback), then filters wildcard changes for stealth script version. The same processor invokes `on_daa_score_changed`, and the stealth account handles delegation expiry there. Required E2E: prove that gRPC wildcard notifications actually include stealth output additions and removals/reorgs, that the wallet updates its ephemeral-key store, and that DAA expiry updates state. The dedicated user-facing `MasterDelegationExpiringSoon` warning remains absent over gRPC; decide whether that warning is required on all transports. If wildcard fallback fails, add protobuf support or explicitly constrain stealth sessions to wRPC.

Related reviewed changes: WASM/WASI system dependencies and sysroot are build-only; ML-DSA keypair deserialization now rejects public/secret level mismatch; stealth key generation exposes a fallible RNG API; AccountKind Borsh decoding bounds length before slicing; integration daemons reduce fixed-port conflicts with OS ephemeral probe/drop allocation, but still have a gap before the service bind; RPC ML-DSA activation reads the updated Params API; Protobuf compiler setup is explicit; FFI Result<bool> fallback preserves false-on-error behavior; math errors propagate through consensus-client; crate-wide Clippy allows are overly broad and should be narrowed when practical; Rust 1.85/clang/Stratum compatibility changes are build/runtime neutral; per-UTXO logs are reduced to trace.

Ledger status: **217/369 reviewed** (164 source/patch, 53 scope): 112 upstream and 105 Qaspa; **152/369 remain NOT_REVIEWED** (60 upstream, 92 Qaspa). Remaining work is predominantly merge ancestry, dependency/CI and documentation, plus the outstanding PQ/privacy source row. The gRPC transport fallback is an E2E qualification gate, not yet a confirmed defect.


## 76. Remaining wallet/UI and address-identity history review (2026-12-05)

Seven further Qaspa commits were reviewed:

- The legacy migration strategy document proposes parallel Schnorr/ECDSA/ML-DSA support and mass incentives. It is an old, unapproved alternative (and uses the QUBIC label), not current Qaspa policy; the current PQ-only Genesis proposal and owner decision matrix supersede it until an explicit decision is made.
- The MLDSA wallet commit makes key generation/signing fallible, updates callsites and adds the testnet controller/miner to the workspace. The same broad change includes best-effort AddressManager cache writes: DB errors are ignored while the in-memory cache is updated, and iterator errors are filtered. This only affects rediscoverable peer-address state, not consensus or the ban store, but it can silently lose peer-address persistence; surface/log errors when this code is next changed.
- `f4bd76e0` and `3be18186` are equivalent siblings, with the same parent `b68c1e03` and tree `2d25dc75f107823442744f32db3ae3a4f87dc56c`; neither is a follow-up to the other. Their identical 334-path patch modifies 46 paths and deletes 288 inherited generated artifacts (232 `.dart_tool`, 56 Flutter `build/`). All 45 authored patches were read, including seven Dart files, fallible crypto/wallet APIs, RPC poisoned-mutex recovery, native/WASM gating and non-root Alpine 3.21 containers; the lockfile graph was compared separately. Both patches delete the artifacts, and all 288 remain absent at pinned master. Generated deletions were checked by path/status/provenance, without a claim of line-by-line generated-code review.
- The Qaspa address aliases are input/display compatibility aliases for existing regular prefixes, not a ChainId or independent genesis identity. The explorer documentation is mostly scaffolding/pseudocode; the `qaspa-mainnet` environment string is not authoritative until ChainId and genesis are frozen. Never use prefix aliases as a security boundary.

The ledger now records **217/369 reviewed** (164 source/patch, 53 scope), including 112 upstream and 105 Qaspa; **152 remain NOT_REVIEWED** (60 upstream, 92 Qaspa). Remaining rows are predominantly docs, merge ancestry and dependency/CI, but the outstanding source-level PQ privacy row and all merge ancestry still require review before calling the audit complete.


## 77. Classical stealth cryptographic review (2026-12-05)

A deeper review of the already-dispositioned classic stealth implementation (`0259a80ad7bf032ed40ed553cd8c4db653be8a54`) confirms the internal ECDH/Schnorr derivation is parity-consistent: sender and receiver hash the x-coordinate of the shared point, and recipient spend-key derivation uses `Keypair::add_xonly_tweak` to normalize x-only parity. The two keyed BLAKE2b domains separate the view tag and blinding tweak; the view tag is only a 1-byte prefilter and full ownership verification follows. Each output uses a fresh ephemeral key, secret key structs zeroize on drop, and the derived-key test verifies the destination x-only public key.

The implementation remains classical secp256k1 ECDH/Schnorr and is **not post-quantum safe**. The 32-byte tweak hash can very rarely exceed the curve order; the code returns a safe error rather than reducing modulo the order or using a biased conversion. Treat this as a negligible send retry condition, not a PQ guarantee. Keep this implementation only as a deferred/legacy path; the separate ML-DSA/PQ receive design still requires its own protocol, mempool and wallet E2E qualification.


## 78. Exact ledger recount and current integration state (2026-12-05)

The machine-readable `commit-review-ledger.tsv` was recounted directly from its 369 data rows at PR #18 HEAD `861f3d7e55c311c2fc8f61f2e3a7e036a7f23e87`. The latest count is **261/369 reviewed**: 181 source/patch reviews and 80 scope dispositions; **108/369 remain NOT_REVIEWED**. By source, upstream has 131 reviewed (78 source/patch, 53 scope) and 41 unreviewed; Qaspa has 130 reviewed (103 source/patch, 27 scope) and 67 unreviewed. The older 217/369 figures in §§74–76 are historical snapshots, not the current ledger state. The separate overlap ledger remains 141/141 reviewed.

Current PR #20 advanced to HEAD `3f6a7721836c567317109b460c3cf603650d4562` (82 changed files). A concrete Services API test inconsistency was found and corrected on that branch: `Config.Validate` uses `netip.ParsePrefix`, but its test had treated an IPv4 host string without a prefix length as valid. The test now explicitly expects that malformed CIDR to be rejected. Exact-HEAD workflows were triggered for this commit; at the time of this update all 13 check runs were queued/pending, so no PASS is claimed.

The current integration base is not yet aligned: PR #20, #18 and #19 still target baseline `d32b0316`, while master has advanced to `f9725e59` after PR #21 and an additional direct-to-master test commit. PR #22 proposes reverting that direct commit under the repository's PR/owner-approval process. Do not treat the direct commit as qualified PR work, and do not merge stale-base branches without reconciling this sequence and rerunning exact-HEAD checks.

The remaining audit is not merely a row-count exercise. The 131 unreviewed rows currently consist of 57 upstream and 74 Qaspa entries, mostly merge ancestry and documentation, but each merge parent relationship and any non-documentation patch still needs a recorded disposition. PR #19 remains Draft/dirty and is a proposal plus legacy VM PoC, not a wallet/mempool/coinbase PQ payment implementation. Unresolved owner choices in its decision matrix must remain explicit; they must not be silently converted into consensus defaults.

One additional durability boundary remains visible in the existing classical stealth wallet store: `save_to_storage` currently writes the encrypted snapshot directly with `fs::write`, while the new reload logic only protects in-memory state from read/decrypt failures. No atomic temp-file replacement or crash-safe write is shown in this method. Qualify this persistence path (including interruption during write and backup/restore) before claiming durable stealth-key recovery; this is distinct from the ML-DSA secret zeroization work and does not make classical stealth PQ-safe.


## 79. Seven additional commit dispositions (2026-12-05)

A further patch-level pass closed seven Qaspa ledger rows without broadening implementation scope:

- `38e3de3f`: removing `.clone()` from `Option<StealthAddress>` is semantics-preserving because the type is `Copy`.
- `c71aefab`: removes four tracked `.tmp/upstream` snapshots: consensus, database connection builder, kaspad daemon and optional gRPC header conversion. Their blobs match pinned historical canonical sources; all four canonical files are unchanged by this commit, and no outside references to the temporary tree were found. Preserve this duplicate-source cleanup and `.tmp/` ignore rule; it does not remove runtime modules.
- `95828dfb`: timestamp `Option` combinators preserve the prior behavior of ignoring invalid timestamps; the node-port release guard still releases ports only after the node is removed from state.
- `bfcd631d`: the local Clippy allow is a historical Rust 1.85 workaround. It is not a runtime change and should be removed only in a dedicated lint cleanup after the current Rust 1.88 toolchain is considered.
- `fff94f46`: let-chain refactors preserve the original nested conditions and side effects, but require the later Rust 1.88 MSRV/toolchain baseline; they must not be described as Rust 1.85-compatible.
- `ba914431`: removes only an unused logging-macro import.
- `a1702cfc`: restores the service source tree and changes root integration/CI/ignore rules across 1,481 paths. The complete path manifest records 191 exact bundled-reference matches, 150 changed/new paths against those references, 1,125 without separate history in the public manifest and 15 root integration paths. Retain the baseline with explicit provenance/source-review limits; Pool/Faucet workflows are manual development checks, not payout/production qualification. The later API/Explorer E2E changes belong to the separate PR #20 branch.

The ledger now records **251/369 reviewed** (177 source/patch, 74 scope) and **118 NOT_REVIEWED** (48 upstream, 67 Qaspa); 141/141 overlap paths remain reviewed. These are source/patch dispositions, not a substitute for exact-HEAD CI. PR #20's current HEAD `3f6a7721` has queued/pending exact-HEAD checks, and the stale-base/PR #22 reconciliation described in §78 remains open.


## 80. Upstream Testnet 12 and KIP-16 disposition (2026-12-05)

Six additional upstream commits are now dispositioned in the ledger:

- The Testnet 12 genesis commit creates a distinct genesis/hash/coinbase identity, a suffix-12 parameter set with covenants active from genesis, a dedicated P2P port and a network-specific DNS seeder. This is not a generic Testnet 10 update. Qaspa must not inherit its genesis, port or activation; unsupported network suffixes must fail closed rather than silently mapping to a different chain.
- The follow-up Testnet 12 commits alter only upstream operator documentation (sample TPS and source branch/miner instructions) or add a Testnet-12-only DNS seeder. They are not Qaspa operational instructions.
- KIP-16 is a coupled 52-file consensus/resource package: ZK precompile opcodes and verifiers, script/element limits, standard transaction mass, sigop accounting, txscript/WASM APIs, tests, benchmarks and dependency changes. Its pieces cannot be cherry-picked independently. It also adds JS example scripts containing a fixed devnet private key; those are disposable local-devnet examples and must be sanitized or clearly constrained before any product-facing reuse. No KIP-16 code is imported into Qaspa by this audit.

The current ledger count is **255/369 reviewed** (181 source/patch, 74 scope), with **114 remaining** (47 upstream, 67 Qaspa); the 141/141 overlap paths remain reviewed. Exact-HEAD CI and integration reconciliation remain separate gates.


## 81. Consensus database, pruning and P2P merge review (2026-12-05)

Four additional upstream merge commits are now source-reviewed:

- `6cc329ea` changes relation storage to a single level-0 store and adds DB scheme version 6. The corresponding Qaspa daemon migration is present: it deletes old higher-level relation ranges and only advances metadata after the delete. Qaspa uses `saturating_add(1)` for the exclusive upper prefix. This is a data migration, not a routine refactor; qualify a real v5 database with retained level-0 data, deleted higher-level data, restart/reopen, pruning-proof build/validation and interrupted-migration retry before calling it safe.
- `4e2a1f7a` moves the existing selected-parent depth traversal into `GhostdagReaderExt`; parent and merge versions show the same loop and arithmetic. Treat it as a refactor and retain pruning-proof build/validate equivalence tests.
- `6de9b799` adds `BitOr` for `SigHashType` plus an integration test for signature-hash commitment. It does not change the allowed serialized sighash values; keep `from_u8` validation.
- `399ebb57` introduces P2P protocol v9 compressed parent runs, version-aware legacy/v9 converters, and canonical run checks. Review found a malformed-input invariant hole: the first `cumulativeLevel=0` run passed validation, but `get(0)` returned that run while `expanded_iter` omitted its zero-length range. That could make direct-parent semantics diverge from the header-hash representation. PR #20 now rejects a zero first cumulative count and adds a regression test. The fix is pushed but not yet CI-qualified.

The ledger now records **261/369 reviewed** (181 source/patch, 80 scope), with **108 NOT_REVIEWED** (41 upstream, 67 Qaspa). The 141/141 overlap paths remain reviewed. DB migration E2E and exact-HEAD CI remain explicit acceptance gates; no consensus or database migration is considered qualified merely because the code compiles.


## 82. Stratum bridge resource audit and pruning-package dispositions (2026-12-05)

Merge `e7d8e588` is reviewed by provenance and resolution: all four imported children are common-base ancestors and the combined delta is empty, so its bridge is inherited baseline behavior, not a newly unported service. Retain baseline/Qaspa fixes without replay; this does not constitute a fresh audit of every inherited bridge/dashboard line. Separately, the earlier bridge resource inspection identified unbounded line/socket/task accumulation and per-block metric series, and PR #20 now contains:
- a 64 KiB per-line limit that checks both complete and partial frames while allowing batches of short lines;
- a process-wide 4,096 active-connection semaphore shared across multi-instance listeners;
- a 256-series recent block gauge with oldest-series eviction and recent-hash deduplication, while lifetime block totals come from the counter.

Regression tests cover exact/over-limit lines, unterminated frames, multiple short lines, semaphore release, gauge eviction and duplicate hashes. These changes are not yet CI-qualified. A residual remains: per-worker Prometheus counters/gauges use worker, wallet and IP labels and their series are not removed after disconnect; a churn/load test and bounded lifecycle policy are still required before claiming full cardinality safety.

The next upstream merge dispositions are deliberately package-level:
- `a552e408` and `668d44a9` import common-base pruning-proof/context and notification/bridge changes with no combined delta. The latter includes ordered local-proof comparison, cancellation, parent-work/depth checks and configured PoW handling. ADAPT means retain these existing baseline algorithms and Qaspa identity without replay; future changes still need proof/interruption/restart and stable index-reset notification tests.
- `c28f0424` imports already-baseline non-root containers and a historical WASM reversion. Retain current container behavior and Qaspa's later getrandom 0.3 backend repair; do not replay the merge or restore its older dependency downgrade. Mounted-volume ownership and native/WASM checks remain gates for future changes.
- `258d344e` imports the already-baseline optional pruning-proof descriptor and toolchain metadata with no combined delta. Missing descriptors fall back to proof construction; this is an additive optional store, not an unconditional incompatible DB migration. Retain it without replay and cover absent/legacy descriptors, external IBD and restart/reorg on later changes.
- `14a62cca` has a 402-path first-parent diff importing common-base Rust 2024/clippy commit `15cee1a4`. The actual merge resolution adjusts edition syntax/imports/formatting while retaining first-parent covenant context; it introduces no independent activation or mass policy. ADAPT by retaining baseline/Qaspa behavior without replay; the broad mechanical file count is not a new Toccata package or a fresh audit of all 402 files.

Current machine ledger: **261/369 reviewed** (181 source/patch, 80 scope), **108 NOT_REVIEWED** (41 upstream, 67 Qaspa), with 141/141 overlap paths reviewed. Scope dispositions are not source qualification; the remaining rows and exact-HEAD CI are still required.


## 83. Corrected ML-DSA P2PK mempool assessment (2026-12-05)

A previous audit note overstated the mempool limitation by treating the P2PKH-style signature-plus-public-key script as the only ML-DSA spend path. The current source has an explicit `ScriptClass::PubKeyMLDSA` branch in standard-input policy and a `MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE` of 2,500 bytes. ML-DSA-44 signatures are 2,420 bytes; a single PUSHDATA2 push is 2,423 bytes, so a P2PK ML-DSA input fits the current standard relay size. The code also estimates the PubKeyMLDSA input size for dust policy.

The remaining limitation is narrower: the ML-DSA key-hash template is not represented as a standard script class, so do not infer standard P2PKH support from P2PK support. PR #20 adds a regression test that builds a PubKeyMLDSA locking script and checks both standardness and contextual mempool relay policy at the 2,423-byte signature-script size. The test uses a placeholder signature and therefore proves policy/size only, not cryptographic validity.

Full PQ payment E2E is still outstanding: generate a real ML-DSA-44 keypair, fund a P2PK output, sign the exact consensus sighash, execute the script, admit the spend to mempool, relay it between two independent nodes, mine/mature the coinbase funding path where applicable, and verify reorg/restart recovery. Do not claim the earlier 3,739-byte estimate as a P2PK blocker; it applies to a script that places both signature and public key in the unlocking script, not the P2PK path already recognized by this implementation.


## 84. Five further upstream commit dispositions and current E2E state (2026-12-05)

Five additional upstream ledger rows have now been reviewed and dispositioned from their exact first-parent diffs:

- `6dea2bd7` is a **single-parent commit**, not merge ancestry. It adds explicit operator approval before deleting a local DB whose schema version is newer than the binary supports, and removes a stale alpha-era metadata-key check. The same commit separately reverts lane-local normalized-gas feerate ordering because lane gas is not a shared global block-mass resource. Keep the generic newer-DB fail-safe as a candidate for separate comparison with Qaspa's DB lifecycle; defer the gas/feerate revert with the complete Toccata lane-selection package.
- `0ae28f93` has no combined delta and integrates the independently reviewed bridge session, worker-name, lookup-only retention, 64 KiB pre-append buffer cap and average-worker SPM patches. The buffer cap also bounds decoded read batches before line splitting; worker changes retain separate IP/wallet labels, and free-port probes are not reservations. ADAPT the selected lifecycle/framing slices with Qaspa authorization/dedup/reconnect tests; keep TOTAL-SPM semantics DEFER and avoid monolithic replay.
- `b8146b47` integrates the reviewed tonic/prost 0.14 transport, locking/casting, Prometheus and optional-RPC-Serde changes from `4969c6c3`; 26 non-lock paths have identical added/removed lines. Extra hunks adapt imports and add already-existing `compute_budget` only to test initializers, while indexed-UTXO key changes correct capacity/documentation without changing bytes. It does not introduce the RPC compute-budget field or a new index layout. DEFER the coordinated transport/serialization package while preserving Qaspa v0/PQ compatibility.
- `1748defc` carries the same common-base script Display/parser/opt-in stack-tracing feature reviewed in `3f0ab552`, resolving branch imports/context. This is tooling rather than a new transaction wire/Borsh format. ADAPT means retain it without replay; future public use needs fallible parsing/I/O, redaction and useful round-trip coverage because the existing test skips mismatches before asserting equality.
- `cbb0fdb1` has no combined merge-only delta. Its missing feature constituent is the client `CovenantBinding` wrapper and output/RPC/payment/PSKT mapping from `ae36a941`; it does not introduce `compute_budget`. The imported musl toolchain changes are already common-base behavior. DEFER the covenant client/wallet package with its schema/PQ gates and retain musl without replay.

The machine ledger now records **266/369 reviewed** (182 source/patch, 84 scope) and **103 NOT_REVIEWED** (36 upstream, 67 Qaspa). The separate same-path overlap ledger remains **141/141 reviewed**. A scope disposition is not a code-port approval; remaining ledger rows still require source/parent review.

### Current exact-head state

- **PR #20** is open/non-Draft at `d08703346c68eaa1947510b9dd80de86fbf4d4bd` (87 files, 347 commits). Its five workflows are registered, but all 13 jobs remain queued. No PASS is claimed. It is mergeable but marked unstable and has no independent APPROVED.
- **PR #18** remains Draft at `fd2e6d83a12c5c7d642c8da096f55335a04ff3c8`; its root Tests run `47527602868` is queued. The five ledger dispositions above and refreshed counts are included in this branch.
- **PR #19** is Draft at `3696ea1683149d370ec1a84a90e84235a77f0592`, now based on current master `680d3e62` through a merge commit; the prior dirty merge conflict is resolved. Its strict ML-DSA devnet workflow run `47528169964` is queued. The workflow now runs only `test_mldsa_transaction_creation_and_mining`, not the legacy ignored propagation test that could print success without asserting peer propagation, nor the mixed-crypto placeholder. The strict test now uses the actual 10-BPS coinbase maturity of 1,000 DAA score (plus one) and filters immature coinbase UTXOs before signing. These are test-harness fixes; the exact-head run must pass before the direct P2PK devnet path is considered qualified.
- PR #19's test remains a direct ML-DSA P2PK devnet path with the stealth-only policy disabled for that isolated test. It does **not** implement the proposed Genesis v1 key-hash invoice, normal wallet signer, chain-bound signing domain, authenticated invoice delivery, production backup/restore, mainnet mempool policy or reorg recovery. Those are separate implementation and owner-decision gates.
- **PR #22** remains an open proposed revert of the earlier direct-to-master ML-DSA E2E test commit. Do not merge it after PR #19 without reconciling the test-file history; it could remove the test path PR #19 is now qualifying.

Current master is `680d3e62`. PR #20 and PR #18 still have the original `d32b0316` merge base and are two commits behind master, although GitHub reports them mergeable. Branch protection, independent review and exact-HEAD PASS remain separate merge gates. No merge or release is claimed by this update.


## 85. RPC optional-version and CI-only migration review (2026-12-05)

Six additional upstream commits are now dispositioned:

- `f643baf4` removes explicit version-1 guards and unsupported-version errors from the Borsh deserializers for optional block, header and transaction models, then reads the current field layout unconditionally. This is a wire-compatibility regression risk: unknown future versions can be silently decoded as the old layout. Qaspa should retain strict version rejection or add explicit version-specific decoders with old/new fixtures; do not port this as cleanup.
- `caef861f` replaces `cargo install` for cargo-nextest/wasm-pack with `taiki-e/install-action@v2`. CI-only; if adopted, pin the action to a reviewed commit SHA and verify tool versions/cache behavior.
- `f5f52766` adds `apt-get update` before gcc-multilib installation in a deploy workflow. CI/deploy bootstrap only; no product source change.
- `c6aa1865` removes `--release` from several CI build/test/doc commands and reformats a large wallet-generator test input without changing its semantics. This changes the test profile, not the product; preserve release qualification unless cold/warm runtime and memory measurements justify a separate profile change.
- `e76968e3` adds a Windows MSVC allocation/link stub and fallible BabyBear seal casting, but subsequently indexes an OUTPUT_SIZE prefix without adding an explicit length check. The helper supplies aligned allocation without a matching free stub. REJECT as inapplicable to the current Qaspa baseline; any later RISC0 adoption needs explicit malformed-seal length/type and Windows allocation-ownership qualification.
- `a6668552` imports common-base rust-cache and dev-profile optimization changes with no combined delta. ADAPT means retain current cache/profile choices and Qaspa package names without replay; cache success is not E2E evidence. Future profile changes still need compile/test/memory and release-parity measurements.

The machine ledger now records **272/369 reviewed** (183 source/patch, 89 scope) and **97 NOT_REVIEWED** (30 upstream, 67 Qaspa). The separate overlap ledger remains **141/141 reviewed**. These dispositions explicitly separate protocol compatibility risks from CI-only optimizations; none of the CI-only changes is required for the current product E2E.


## 86. Consensus, Stratum and notification merge-bundle dispositions (2026-12-05)

Six further upstream merge commits have been scope-reviewed against their exact first-parent diffs and current Qaspa source:

- `84ef5d27` imports eight common-base children for platform/WASM/build and related fixes; its combined resolution retains branch dependencies and Rothschild covenant behavior. Source coverage includes canonical ScriptBuilder small-integer encoding, static Windows CRT, Node20 WASM tests, saturating metrics/RPC arithmetic and PSKT empty payload handling. ADAPT by retaining inherited behavior and Qaspa fixes without merge replay; preserve script vectors and platform/WASM checks.
- `9a3af4e3` is a 37-path merge importing common-base bridge refactor, address no_std split and WASM-pin children; the combined resolution is Cargo.lock only. ADAPT means retain baseline/Qaspa bridge/address/build behavior without replay. This review does not freshly audit every inherited bridge/dashboard line; future worker/auth/payout/bounds/address/platform changes retain their own gates.
- `3f0ab552` integrates common-base `script_to_str`, short-form parser and optional opcode/stack tracing with branch context. It does not introduce transaction wire/Borsh serialization. ADAPT by retaining existing tooling without replay; unknown-token panic, writer unwraps and the round-trip test's mismatch skipping remain explicit API/test limitations.
- `9b185f80` imports an already-baseline musl toolchain/build child with no combined delta. Its preset/config hash is not independent archive authentication, and the allow-multiple-definition setting reaches all four binaries despite a bridge-specific comment. ADAPT means retain current Qaspa fixes without replay or release publication; future toolchain work must resolve provenance and scoped linker settings with native/musl checks.
- `8c8d0366`: Qaspa already has the underflow-safe `UTXOS_CHANGED_SUBSCRIPTIONS.fetch_update(checked_sub)` in `notify/src/subscription/single.rs`; `utils/src/sync/rwlock.rs` and `utils/src/fd_budget.rs` match upstream, while Qaspa's Gen1 wallet decryptor is more defensive (cipher-length guard and mapped Argon2 parameter errors). The upstream daemon test changes are older than Qaspa's WRPC-aware harness. No port needed; preserve Qaspa's richer implementation.
- `d3bf1778` retains the baseline notification/test/Gen1 fixes but additionally imports upstream's standard-mass change from 1,000,000 to 500,000. Qaspa currently uses 100,000, so replay would increase its policy limit. DEFER that override pending Qaspa PQ mass/relay/fee evidence and an explicit policy choice; retain the common baseline fixes without replay.

The machine ledger now records **278/369 reviewed** (183 source/patch, 95 scope) and **91 NOT_REVIEWED** (24 upstream, 67 Qaspa). The separate overlap ledger remains **141/141 reviewed**. These six reviews resulted in no runtime code port: two changes are already present in Qaspa, while the remaining changes are coupled protocol/build bundles or incompatible policy choices.


## 87. Covenant DB compatibility, SeqCommit, ZK and network-identity review (2026-12-05)

Nine more upstream commits were reviewed and dispositioned:

- `337df1c7` adds covenant-gated Blake3 opcodes and a keyed Blake2b key-length guard. Qaspa currently has only unkeyed Blake2b and no corresponding covenant opcode package; defer until opcode allocation and covenant activation are designed.
- `acdd9b9a` binds decoded receipt control ID to supplied metadata and changes the script ABI from seven to eight stack arguments, updating callers, fixtures and tests together. REJECT as inapplicable while the Qaspa verifier is absent. Any future accepted RISC0 package requires coherent verifier/SDK/ABI adoption and independent proof vectors; this is not an isolated constant/check update.
- `e17d2a6e` force-inserts a child tombstone during collapsed SMT promotion and adds root recomputation/seeded regression tooling. Its `export_import` seed2/4/5 cases only count exports and recompute a root in the same store; they do not import into a fresh DB. Earlier `fd6b386a` fresh-DB tests exist but do not establish these later seeded cases. DEFER with the absent SeqCommit/SMT/IBD package and require actual fresh-store seeded promotion/resplit, stateful-versus-fresh roots and restart/persistence qualification.
- `477027df` adds version-aware transaction Serde and version-suffixed UTXO-diff keys with four-field pre-Toccata shadow decoding; it preserves stored transaction IDs. Standalone UTXO/compact-UTXO trailing-field decoding converts any error to None, not only EOF; generic CachedDbAccess iteration/fallback remains non-version-aware. Store insertion/read/delete handling does not make those generic helpers format-aware. DEFER with explicit codecs, planted legacy/corrupt DB fixtures and migration/restart tests, preserving Qaspa v0/ML-DSA and its three-field compact UTXO layout.
- `85e3eb6f` changes the upstream TN12 genesis hash, merkle root and launch payload. Never copy this into Qaspa; generate and verify Qaspa's own immutable genesis/chain identity.
- `1cad10c6` is mixed: it changes upstream release versions, adds a TN12 seeder, and halves `DEFAULT_MAXIMUM_ORPHAN_TRANSACTION_NORMALIZED_MASS` from 1,000,000 to 500,000. Reject foreign version/network identity; DEFER the actual orphan admission/resource policy with Qaspa's chosen mass model and bounds. It is not merely a seeder typo or metadata fix.
- `b97d1089` upgrades Arkworks 0.5→0.6 across the ZK proof stack. Defer until Qaspa's actual proof paths, proof serialization, trusted setup, native/WASM compatibility and malformed-proof tests are qualified.
- `42b734f1` changes upstream Kaspa testnet/TN12 DNS seeders. Qaspa needs independently controlled seeders that advertise its own chain identity.
- `7b1e18cc` adds user-agent rules with allow-match then reject-veto precedence, case-insensitive names and semver matching that strips suffixes. CLI/config validation is strict, but FlowContext::parse_lossy warns and drops malformed rules. UTF-8-safe 256-byte truncation accompanies MSRV 1.90 to 1.91. DEFER this absent optional policy against Qaspa MSRV 1.88 until malformed-config behavior, peer compatibility and bounded cost are explicitly chosen.

The machine ledger now records **287/369 reviewed** (183 source/patch, 104 scope) and **82 NOT_REVIEWED** (15 upstream, 67 Qaspa). The separate overlap ledger remains **141/141 reviewed**. The newly identified UTXO DB compatibility requirement is a hard gate for any future Toccata covenant-field migration; it is not solved by the current PR #20 security/E2E work.


## 88. TN12 consensus/pruning integration merge scope review (2026-12-05)

The exact first-parent diff for `fe95b68b` spans 85 paths, not 87. It imports common-base `edb804a7` per-level proof reachability and `88a23f57` MSRV changes; the four-file combined resolution handles local proof context/retry and bounds, 1.88/rc.3 metadata, retained covenant activation and RISC0 chunk/remainder parsing. The absent RISC0/covenant feature originates on the first-parent branch, not as a new request in this merge. ADAPT by retaining baseline pruning/toolchain behavior and Qaspa fixes without replay; absent branch features remain deferred under their own rows.

The machine ledger now records **288/369 reviewed** (183 source/patch, 105 scope) and **81 NOT_REVIEWED** (14 upstream, 67 Qaspa). The separate overlap ledger remains **141/141 reviewed**.


## 89. Arithmetic-safety port and Stratum worker lifecycle findings (2026-12-05)

Eight additional upstream commits have been reviewed:

- `2a47b249` is a broad arithmetic-side-effect audit. Two directly applicable guards were ported into PR #20: a total expanded-parent bound (`255 × 2048`) for both `CompressedParents` TryFrom paths, with a new `SizeExceeded` error and exact-boundary/oversize tests; and checked BigUint division in Stratum standard/alternative target calculation, returning the configured maximum target when tiny or NaN difficulty scales to zero. Commits: `511d471f`, `42875ca6`, `eb4165a1`. The global lint policy and unrelated changes were not imported. Exact-head CI is queued, so these fixes are not yet PASS-qualified.
- `d7f9b159` reveals a worker-session metric bug: Qaspa's stats-cache hit returns before ensuring WORKER_START_TIME, and authorization does not sync it. A future small Stratum lifecycle fix should ensure metrics idempotently on cache hit and after wallet+worker authorization.
- `a07d8b38` chooses `asic-{connection_id}` or a remote-port fallback for unnamed connections and uses the result in authorization, stats and duplicate-share keys. This is not a persistent cross-reconnect identity or IP anonymization: separate Prometheus IP and wallet labels remain. ADAPT with session initialization and Qaspa dedup/auth semantics, testing duplicate names, reconnects and series migration.
- `78fc1c16` uses lookup-only stats in VarDiff/background jobs so they cannot recreate a pruned zero-share worker or refresh its activity. Qaspa still has creating lookups on those paths. ADAPT this isolated lifecycle correction with prune/job-tick/reconnect tests; no worker-retention runtime qualification is implied by source review.
- `34b6c3fe` changes TOTAL SPM from aggregate pool shares/uptime to average per-worker SPM. These are different metrics, not an unambiguous correctness fix; retain Qaspa's aggregate semantics until the product labels/desired meaning are explicit and multi-worker unequal-uptime tests exist.
- `bac62c25` is a large txscript signature/covenant refactor touching runtime, builder, opcode table, resource meter, script vectors, mempool standardness and dependencies. Defer as one protocol-sensitive bundle until Qaspa's chain-bound/context-bound ML-DSA contract and opcode/class allocation are frozen.
- `98a4ccd8` removes the Windows C allocation stub/build code and is REJECT for the absent current RISC0 path. `a41a333b` instead adds a dynamic-image-ID Groth16 SDK script fragment while the fixed-ID wrapper delegates to it; it does not change the native verifier. DEFER that SDK feature with the absent proof/activation bundle and require explicit caller image-ID policy and script/WASM vectors.

The machine ledger now records **296/369 reviewed** (184 source/patch, 112 scope) and **73 NOT_REVIEWED** (6 upstream, 67 Qaspa). The separate overlap ledger remains **141/141 reviewed**. The two arithmetic fixes are in PR #20 and require exact-head CI; the worker lifecycle/label/SPM items remain explicit follow-up candidates, not silently merged behavior changes.

## 9. Reclassification audit of the NOT_REVIEWED commit bucket (2026-12-05)

The current ledger has 73 rows marked NOT_REVIEWED (6 upstream, 67 Qaspa). The current category totals are 46 DOCS_OTHER and 27 MERGE_ANCESTRY, but **DOCS_OTHER is not a safe proxy for documentation-only**. A source-patch sample found runtime and test changes in that bucket. Keep all 73 rows unreviewed until each commit's actual file list and patch are dispositioned; do not bulk-close them based on category.

Source-confirmed examples requiring code-aware review:

- `90de5e2377ec3a5ad7dfb15db3f0d984ef18bd3c`: ML-DSA keypair doctest correction (secret-key size).
- `b72215418c04b261a649c45b407835b102259514`: wallet, PSKB, RPC gRPC client and integration-test changes under a Clippy-fix subject.
- `9dc43109b7d55b834cc98110ddd9ea7bfcd8a912`: documentation relocation plus a wallet transaction-generator test change.
- `e5b53d1b0461d23ca3beb84912cb51c7d0b4fd58`: privacy/random-fee implementation across wallet account, transaction generator, API messages, storage and WASM bindings.
- `cc6c09b8cc55a831e17905dad6b98765769291c2`: Borsh address validation, gRPC notification conversion, UTF-8 conversion and wallet derivation error handling.
- `b21bcf836b7c59fa84b1c78dc44dd7e468a33ced`: address-tracker and wRPC resolver error-path changes.
- `7205be67f242c475619c212e83ac2378dd4efbbf`: bounded JSON/base64 deserialization, delegation notification handling and wallet UI changes.
- `300331312b2238dcde941bf9f3baecd5bb8904c4`: testnet Makefile, DAG REST/WebSocket handlers and Flutter DAG rendering.
- `8d4aeb8f34e4fc046c0b70064a780e79414ab47e`: large testnet controller/admin Flutter feature; the historical commit also tracked generated `.dart_tool` files.
- `86a53356a4967442f7476478f79cdebe526d8208`: testnet controller, Docker, DAG API/WebSocket and Flutter miner/dashboard changes.
- `cb0531d17645267a5f1eb1a7a8a5bc0c073a9121`: miner-agent, Docker, RPC, wallet generator/PSKB and Flutter changes.

This sample establishes that the remaining bucket includes real runtime behavior and cannot be treated as docs-only. The rest of the 73 commits still require per-commit inspection, including merge commits where first-parent diffs may not expose all introduced ancestry changes.

### Findings carried into implementation PR #20

Two concrete random-fee issues from the older wallet implementation were fixed on PR #20:

- TypeScript exposed `feeRandomizationMinSompi` / `feeRandomizationMaxSompi` as `bigint`, but the WASM parser attempted `JsValue::as_f64()`. The current PR branch now reads these optional fields through the existing checked `get_u64` parser, avoiding BigInt rejection and floating-point precision loss (commit `16c35353e16bf03cb4ab450ab8b724f1e850f65f`).
- Random priority-fee addition used `saturating_add`, silently changing the requested offset on overflow. It now uses checked addition and has sender/receiver overflow regression tests (commit `f6632a3edadafc125aa31944ab0ef99e1818581c`).

These fixes are pushed but remain unqualified until the exact-head Rust/WASM CI completes.

### Generated frontend artifacts

The current master tree contains 55 tracked Flutter IDE/plugin artifacts (including `.iml` and `.flutter-plugins-dependencies`); no tracked `.dart_tool/` paths remain at the inspected tree. This is a repository-hygiene finding, not a reason to broaden the current security/E2E implementation PR. Assess the tracked artifacts against the current ignore policy before removing anything, because some generated files may be intentionally retained for the existing workspace.



## 18. PR #20 intake — paused implementation branch, not an upstream commit set

**Status (2026-12-05):** PR [#20](https://github.com/qaspa-org/qaspa/pull/20) has been returned to Draft and explicitly paused pending this synchronization review. Its current branch is `fix/api-realip-rate-limit-spoofing`; it is an open Qaspa implementation branch, not a Rusty Kaspa upstream ref. The PR's latest head must always be re-read before classifying it; the branch has continued to move during review.

### 18.1 Why it is included

PR #20 accumulated a broad set of changes discovered while auditing the restored Qaspa monorepo and comparing selected behavior with upstream. It includes multiple distinct work classes:

- API/service security and readiness (Chi trusted-proxy handling, rate limiter, HTTP/gRPC lifecycle, PostgreSQL readiness);
- Rust consensus, transaction, RPC, P2P and serialization fixes (including compressed-parent validation, RPC cursor bounds, mempool coinbase admission);
- mining and Stratum resource bounds / Prometheus cardinality;
- ML-DSA secret lifecycle and wallet key handling;
- WASM signer/fee mapping and transaction integration;
- Explorer, Socket.IO, indexer, Testnet Controller and full-stack devnet/browser E2E;
- audit reports, workflow changes and documentation.

This is useful evidence and a source of candidate Qaspa changes, but the PR is not itself an upstream synchronization implementation. Its changes must not be counted as upstream commits in the combined upstream/Qaspa ancestry ledger.

### 18.2 Required classification

Add a separate PR-change intake ledger (distinct from the combined upstream/Qaspa ancestry commit ledger) containing one row per PR #20 commit and changed path, with:

- PR commit SHA and parent(s), path and blob SHA;
- source provenance: upstream-equivalent commit/path if one exists, Qaspa-originated change, or newly restored service code;
- subsystem and dependency package;
- classification: `PORT`, `ADAPT`, `KEEP-QASPA`, `REPLACE-WITH-UPSTREAM`, `SKIP-MVP`, or `REVIEW-REQUIRED`;
- rationale, behavior/invariant preserved, consensus/wire/storage/API impact;
- required tests and evidence;
- disposition: merge through sync package, split into independent security PR, retain as Qaspa-side service work, or defer.

Do not infer provenance from a similar filename or commit message. Compare patch semantics and exact upstream ancestry. A fix that resembles an upstream fix is not automatically the same patch.

### 18.3 Initial package routing (provisional)

| PR #20 change family | Initial routing | Required proof before disposition |
|---|---|---|
| Compressed-parent wire validation / P2P | Sync package: P2P + header serialization | Compare exact upstream decoder/encoder, wire compatibility vectors and malformed-frame tests |
| RPC cursor allocation bounds | Sync package: RPC serialization/security | Compare upstream limits and protocol compatibility; retain Qaspa-specific bounds only with evidence |
| Consensus mass, mempool and coinbase admission | Sync package: consensus + mining | Compare call paths, preserve Qaspa economics/standardness and test block-vs-mempool distinction |
| BIP32/WASM sighash and fee parsing | Sync package: wallet/SDK + transaction API | Differential vectors across native/WASM/TypeScript and overflow/round-trip tests |
| Stratum line/connection bounds and metrics cardinality | Mining/service package | Compare upstream equivalent, prove bounds under churn and ensure no valid miner disconnect regression |
| ML-DSA zeroization/key lifecycle | Qaspa-specific crypto package, coordinated with upstream dependency versions | Compile/API compatibility, secret-copy/serialization audit, failure-path tests and independent crypto review |
| Chi/API trusted proxy and readiness | Independent restored-service security package unless upstream code dependency is demonstrated | Exact API E2E, trusted/untrusted proxy tests, Postgres/Kaspad readiness and security advisory verification |
| Explorer/indexer/Socket.IO/devnet harness | Qaspa restored-services package, outside core upstream commit ledger | Full live devnet → indexer → PostgreSQL → API → Socket.IO → browser E2E |
| Documentation/audit/workflow changes | Evidence and CI package | Verify claims against current source and ensure workflow triggers cover the owning files |

This table is only a routing hypothesis. It is not a final disposition. Each row must be confirmed at commit/path level against the current upstream baseline and Qaspa invariants.

### 18.4 Dependency ordering and merge policy

PR #20 must not be merged as one 90+ file / 300+ commit unit merely because it is mergeable or its CI eventually passes. The sync work must first:

1. Refresh Qaspa master, upstream master and the PR #20 head; record exact SHAs.
2. Split PR #20's commit/path inventory into core sync candidates, Qaspa-side crypto/security, and restored-service changes.
3. Resolve dependency order: common types/toolchain → serialization/P2P/RPC → consensus/mass/mempool → mining/Stratum → wallet/ML-DSA/WASM → services/browser E2E.
4. Identify overlapping or duplicate fixes already present on current master or upstream.
5. Choose the narrowest integration boundary that preserves ancestry and allows exact-HEAD tests.
6. Keep independent service security fixes available for a separate focused PR; do not delay unrelated sync review on those changes.
7. Re-run the relevant checks on the final integration candidate; prior PR #20 CI is not transferable to a different commit or merge result.

No branch protection, required checks, or owner approval is to be bypassed. PR #20 remains Draft until this intake and scope decision are complete.

### 18.5 Current status is not qualification

At the time this section was added, PR #20 is open and Draft. The historical CI snapshots in its description are not current evidence. Re-read its exact head, base, checks and review state before each integration decision. No PR #20 change is considered upstream-synchronized, independently reviewed, or production-qualified solely by being present in that branch.


## 19. Final six upstream ledger rows and baseline refresh (2026-12-05)

Current refs: Qaspa master `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`, Rusty Kaspa master `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`, historical common-base anchor `3be6630fea6eccc87c906b632f3cd1ec2152907a`. Current upstream and Qaspa recursive trees are non-truncated. The historical common-base tree object is no longer retrievable through the current API endpoint, so prior complete manifests were retained and the three verified Qaspa commits after the prior Qaspa snapshot were applied. This is not represented as a fresh common-base tree rebuild.

The original 369-row ledger was not 369 upstream commits: it comprised 172 upstream-side and 197 Qaspa-side commits. Three Qaspa commits after the prior snapshot were appended, so the ledger now has 372 rows (172 upstream + 200 Qaspa).

The six formerly unreviewed upstream commits were source-reviewed individually:

| Commit | Disposition | Evidence / dependency |
|---|---|---|
| `04b0d135` | `DEFER_PRE_TOCCATA_STANDARD_MASS_WINDOW_BUNDLE` | Temporary 100k standard-mass cap and 30-minute relaxation are tied to Toccata activation. Do not import independently into Qaspa's distinct mass/activation model. |
| `ae51b8a5` | `SKIP_UPSTREAM_TN10_REENABLE_GUARD_REMOVAL` | Removes upstream Testnet-10 startup refusal; Qaspa's network identity and configured testnet suffix remain independently owned. |
| `01b532e8` | `SKIP_UPSTREAM_RELEASE_VERSION_BUMP` | Package/workspace version metadata only; Qaspa release version is independent. |
| `91888a4a` | `ADAPT_SPIN_0_9_9_AND_REVIEW_PACKAGE_ARCHIVE_RULES` | Qaspa Cargo.lock still has spin 0.9.8; upstream moves to 0.9.9 for an unsound ownership-extraction fix. Adapt this dependency fix separately. |
| `24854ef8` | `ADAPT_INCLUDE_ASM_FOR_HASHES_PACKAGE` | Qaspa tracks `crypto/hashes/src/asm/keccakf1600_x86-64-msvc.asm`, but workspace package include lacks `src/**/*.asm`. Add narrow pattern and verify package archive and Windows MSVC build. |
| `338d13c1` | `ADAPT_QASPA_SECURITY_POLICY_WITHOUT_UPSTREAM_REWARD_CLAIMS` | Adapt private GitHub Security Advisory reporting guidance; omit upstream-specific Discord/reward claims. |

Three Qaspa commits after the previous snapshot were also classified:
- `f9725e59`: devnet-only two-node ML-DSA P2PK relay/peer propagation test; keep as Qaspa-specific evidence, not key-hash invoice or mainnet proof.
- `680d3e62`: Qaspa README and services README project/service documentation.
- `66aef64f`: Qaspa README positioning refinement; documentation only.

### Dependency implications and first integration trial

- `spin` 0.9.8→0.9.9 is a workspace dependency/lockfile change; qualify it independently with full workspace tests and dependency-tree review.
- MASM include depends on package archive contents and the Windows MSVC build script; verify `cargo package --list` and package build on Windows MSVC.
- The pre-Toccata cap depends on activation, transient mass and mempool standardness; keep it bundled with the full activation feature if ever adopted.
- TN10 guard removal depends on network identity, ports, seeders and genesis; not a generic daemon patch.
- SECURITY.md is governance/docs and should reflect Qaspa's actual private reporting path.

The first sync trial should be the smallest complete non-consensus package: adapt the `spin` dependency fix and MASM package-include fix together in a focused branch/PR, preserve Qaspa ML-DSA dependencies, run workspace checks plus package archive verification, and run Windows MSVC package build. It must be compared against the exact upstream patches and not import unrelated upstream release metadata.


## 20. First implementation trial — PR #23 (2026-12-05)

[PR #23](https://github.com/qaspa-org/qaspa/pull/23) is the first bounded upstream synchronization implementation, created from current Qaspa master `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`. Its current head must be re-read from GitHub before qualification; the package workflow has already exposed a real CI issue and the branch has received follow-up fixes.

It adapts two upstream commits:
- `91888a4a25ddeb941124ceaa05d7357fe72fe3d5`: lockfile-only spin 0.9.8→0.9.9, retaining Qaspa's `lock_api` edge because it is in Qaspa's resolved dependency graph;
- `24854ef83998a6da29f4012fb6d2a8e225685702`: add the upstream recursive `src/**/*.asm` package pattern only; the redundant explicit `src/asm/*.asm` pattern was removed and the exact package-list check now validates the recursive pattern alone; Qaspa has the MASM file and its hashes build script selects it on x86_64-pc-windows-msvc.

The focused Ubuntu/Windows workflow checks locked Cargo metadata for exactly `spin 0.9.9` and a matching resolved dependency node, verifies the normalized MASM package-list path, builds and verifies both interdependent archives with `cargo package -p kaspa-utils -p kaspa-hashes --locked`, compares the MASM archive member byte-for-byte with source, and runs the hashes tests. Selecting both packages lets Cargo stage the unpublished `kaspa-utils 1.1.0` dependency in its temporary local registry; verification remains enabled and nothing is published. The repository root Rust CI remains a separate gate. The first Windows failure compared a backslash path with a slash path despite the MASM file being present. Local execution also showed that `cargo tree --workspace --target all --invert spin --locked` could return empty stdout even though `cargo metadata` includes the resolved spin node; the tree output is therefore not used as an assertion. The shared Python assertions decode Cargo output as UTF-8 and preserve subprocess failures. Only the upstream recursive `src/**/*.asm` include remains. Local Linux validation does not replace Windows MSVC and root-workspace CI.

The PR remains Draft until the exact-head checks pass. If the lockfile is not reproducible with `--locked`, update it through Cargo's resolver rather than manually weakening the gate. If Windows package verification fails, inspect the emitted package file list and distinguish archive inclusion from the MSVC assembly compiler/build step. This is a successful trial only after all required checks pass on the final PR head.


## 21. Qaspa-history source-review batch 1 (15 commits)

The first Qaspa-side batch has 15 source-reviewed rows. Dispositions and exact evidence are in `commit-review-ledger.tsv`.

Key findings:
- `90de5e23`: the ML-DSA-44 secret-key size doctest correction (2528→2560) matches current `MlDsaLevel::secret_key_len()` and current keypair documentation.
- `8ded441c`: the historical report has Criterion source, generic hardware/compiler information, timing excerpts and single-thread/8-core assumptions. It lacks an exact pinned CPU/compiler build/tested commit and a durable full raw-run artifact; block/network extrapolations are not reproducible transaction E2E evidence. Retain it as historical context, not performance or release qualification.
- `eb855d9a` and `3de3ee73`: historical coverage and production-ready claims are not release evidence. The coverage report uses QUBIC terminology, claims more than 85% coverage and 57 tests without a measured coverage artifact, and its displayed section counts sum to 62. Historical Clone/zeroization assertions do not establish current key lifecycle behavior; implementation-status completion prose is superseded by later iterations and unresolved qualification gates.
- `4fdc81d9`: the two-parent Qaspa ML-DSA feature merge is Qaspa-originated product scope (crypto/FFI/address/script/wallet/network tests), not upstream code to replay. Preserve the core, but do not inherit its old QUBIC/Kasplex docs as current truth.
- `7bb9bdd8`: verified upstream merge with a 3-commit/69-path first-parent delta and 42 Qaspa-side commits/58 paths on the other parent. Imported consensus/header/validation, DB, mining, P2P, RPC and test changes are already ancestry; do not cherry-pick again.
- `692067d1`: verified upstream merge with a 2-commit/24-path first-parent delta and 56 Qaspa-side commits/175 paths on the other parent. It migrates P2P flows from v5 to v7 with IBD, relay, pruning-proof and header/RPC dependencies; treat as existing protocol baseline, not a replay candidate.
- `b7221541`: despite its lint subject, includes a real wallet fix for creating stealth change support and validating its requirement. Preserve the code; it also removes stale QUBIC docs.
- `9dc43109`: reintroduces historical docs with unsupported QUBIC/Kasplex/readiness claims; keep the behavior-neutral test cleanup but do not use the docs as evidence.
- `e5b53d1b`, `0388160a`, `b145343e`: Qaspa random-priority-fee feature plus dependent CLI/test wiring; preserve as one package, not upstream.
- `f3bd31d6`: raises clippy too-many-arguments threshold 10→12; reject this lint weakening.
- `d5a389da`: behavior-preserving lint cleanup in RPC collector and stealth integration tests.
- `860b63d3`: Qaspa ML-DSA master account iteration-3 wallet/CLI/WASM implementation; preserve as Qaspa-specific vertical feature, but do not treat same-commit docs' production claims as qualified evidence.

This batch reduces unreviewed Qaspa-history rows from 67 to 52. The next batch should focus on remaining Qaspa implementation commits and the later upstream merge ancestry, with special attention to network/testnet configuration, random-fee behavior, ML-DSA master lifecycle, and wallet/stealth integration.


## 22. Qaspa-history source-review batch 2 (15 commits)

This batch reviews 15 more Qaspa-side commits; full evidence and disposition are in the machine ledger.

Key findings:
- Iteration 5 implements Qaspa-specific stealth delegation metadata, orphan/reorg handling and versioned RPC fields. Its optional `anchor_hint` optimization is **not implemented end-to-end**: the source explicitly says the cache is empty and responses are always `None` because no authoritative outpoint→anchor source is connected. Defer the optimization; keep the core key-lifecycle/reorg work.
- Iteration 6 adds an offline ML-DSA delegation flow, CLI/FFI/WASM plumbing, wallet events, integration tests and fuzz targets. Keep it as Qaspa product scope, but require encrypted restore/tamper/wrong-password, network binding, nonce/replay and real wallet spend E2E before production claims.
- The upstream TxScript cleanup (#774), imported by merge `b2cadc67`, removes `kip10_enabled` and runtime sigop-counting parameters and makes i64 script-number decoding use 8-byte semantics. This is consensus/script behavior, not formatting. Qaspa must validate script-version/activation semantics and differential vectors before treating it as a safe generic port.
- Merge `f4042568` imports upstream GetBlocks duplicate-hash fix #779 (2 upstream commits / 1 changed path), preserving 78 Qaspa-side commits/253 paths.
- Merge `12987688` imports upstream VCCv2 aggregation (#740), with 2 upstream-side commits/69 paths and 85 Qaspa-side commits. GitHub Compare caps the Qaspa-side path list at 300; exact count is not asserted. Keep as existing RPC/consensus ancestry and verify proto, accepted transaction ordering, IBD/reorg behavior.
- A temporary gRPC panic for unsupported MasterDelegationExpiringSoon scope introduced in `ca2954c8` is not the current behavior. Current code exposes a fallible conversion returning UnsupportedFeature and uses the fallible client path; do not reintroduce panic behavior.
- The test refactor `b667ce3d` temporarily unregisters delegation_unit tests, but current master re-enables the module and contains the tests. Preserve this as an explicit test registration invariant.
- The pre-commit hook files are not active merely because they exist; require explicit hooksPath setup before treating them as enforced gates.

This batch reduces the remaining unreviewed Qaspa-history rows from 52 to 37. The next batch should cover the remaining Qaspa source changes and merge ancestry, especially Flutter wallet import, later stealth scan fixes, network parameter/activation changes and remaining RPC/consensus interactions.


## 23. Qaspa-history source-review batch 3 (15 commits)

This batch reviews 15 Qaspa history entries. Evidence is recorded in the machine ledger.

- The conflict merge `9a76f273` preserved Qaspa ML-DSA/WASM build and air-gap test fixes, but also carried generated `.dart_tool` artifacts. `f1c71d47`, `866c596c` and `831339d0` remove the tracked caches; current master has zero tracked `.dart_tool` files.
- PR #4 merge `425b4f4d` is an existing sync merge with Qaspa ML-DSA receive-address/delegation nonce and WASM/CI adaptations. Parent diffs show a 10-commit/25-path sync-side delta and 3-commit/7-path Qaspa-side delta. Keep as ancestry; do not replay.
- `cc6c09b8` adds address payload validation, fallible gRPC conversion and panic-to-error fixes. Its non-fallible gRPC helper initially retained a panic; current source now has a safe fallback and an explicit UnsupportedFeature path.
- `b21bcf83` changes empty resolver configuration from panic to warning. Current constructor still stores an empty URL vector after warning; this remains a small follow-up risk unless resolution later returns a typed error. The removed flush test is covered by a broader current local-store invalid-calls test.
- `7205be67` adds a 32-byte serde array length bound and changes stealth delegation expiry/orphan handling. Current local-store tests are present again; verify DAA expiry boundary and reorg behavior.
- `8d4aeb8f` and `5d8e79ad` introduce the same 351-path devnet/controller/miner/admin stack in sibling histories: their parent SHAs differ but parent trees and result trees match. `86a53356` is a later change. The complete inventory includes the controller/migration/miner paths after the 300-file preview boundary. Preserve current Qaspa operator source and required generated Dart/Swift, while retaining removal of all 52 historical cache paths. The reviewed JSON/state tests and Flutter navigation scenario do not qualify live container creation, mining, database history or reconnect/reorg behavior; these remain separate local-operator E2E gates.
- `940c297a` contains runtime changes as well as developer docs: fallible WASM/transaction/UTXO/mnemonic interfaces, Bech32 bounds, sigop parse-error handling, legacy decryption validation and checked fee/change arithmetic. Preserve these input/error boundaries. Its `githooks/pre-commit` runs formatting and can stage all tracked changes with `git add -u`; scope that behavior in a separate tooling correction. The `a2574719` TypeDoc configuration remains documentation/tooling work to validate against current repo paths and commands.

The current Qaspa master tree has no tracked `.dart_tool` files, confirming the cleanup sequence. This batch reduces unreviewed rows from 37 to 22. Next, review the remaining 22 Qaspa commits, many of which are upstream merge ancestry and later testnet/service updates.


## 24. Qaspa-history source-review batch 4 (22 commits)

The final 22 previously unreviewed Qaspa-side commits have been source-reviewed at commit/parent/path level. Their individual dispositions are in `commit-review-ledger.tsv`.

Important merge ancestry and dependency results:

- PR #6 / `77edeb0c` imports four upstream commits (Crescendo Cleanup Part 4, wRPC/WASM network ID/current URL, P2P mismatch log severity) across 27 paths. This includes consensus/header/merkle/coinbase/pruning, P2P and wRPC. Keep as an existing merge; Qaspa activation/mass parameters remain independently owned.
- PR #8 / `0116bbcd` wraps the Crescendo Part 6 final bundle and two Qaspa fixes (RPC parameter use and TooManyOutputs reported limit), 5 commits / 62 paths. Treat consensus, mempool, mass and P2P changes as one activation package.
- PR #9 / `6159ec8f` imports nine upstream commits / 72 paths: higher relations, pruning proof, compressed headers/parents, RocksDB presets/WAL, RPC and tests. DB migration, P2P protocol and pruning proof are coupled.
- PR #10 / `2a8d6532` adds Qaspa integration fixes for fd-budget contention, WAL/pruning points, optional headers, Simnet, getrandom and stealth tests. Preserve with PR #9 as its integration adaptation.
- Jan 25 sync / `e4e4d4f8` imports the Stratum Bridge binary and related relay, pruning-proof, UTXO resync, Docker and optional-RPC changes. Preserve the upstream bridge baseline, but keep Qaspa's later 64-KiB Stratum line/connection/cardinality bounds and do not copy upstream version bumps/toolchain settings blindly.
- Feb 14 sync / `c895b013` imports pruning-proof reachability-per-level and build/CI changes. `da3bf6f2` is the final PR wrapper with Qaspa Rust 1.88/MSRV compatibility and log-level adaptations. Preserve the ancestry and validate pruning proof/IBD on current Qaspa code.
- `3306e991` is the initial fork/common-ancestor merge (second parent `3be6630`), not the later upstream update. It is the baseline anchor, not a cherry-pick candidate.

Other Qaspa-specific findings:
- `30033131` corrects testnet DAG REST/WS data by using consensus `verbose_data` for chain membership, selected parent and blue score.
- `cb0531d1` adds stealth-aware Rothschild outputs and an explicit `--burn-stealth` option. The option is deliberately destructive/unrecoverable and must remain opt-in; Docker images in that commit use floating `rust:alpine` and need pinning for reproducible builds.
- `db8ea8ac` fixes miner-agent fixed-size hash conversion without unwrap and updates MSRV-sensitive arithmetic.
- `d89aa7c2` changes only CONTRIBUTING.md; adapt it to Qaspa's governance rather than copying upstream org instructions.
- `32f913a7` removes temporary `.tmp/upstream` files; keep source/recovery bundles outside the tracked source tree.

The 22 rows complete the Qaspa-side commit disposition pass. The combined ledger now has 372 reviewed rows and 0 remaining. The remaining work is no longer commit-ledger triage; it is cross-package validation and implementation: reconcile imported merge ancestry with upstream commit membership, refresh exact baseline manifests from a recoverable common-base Git bundle, qualify the trial PR #23, and run one consensus-sensitive integration slice with differential tests.


## 25. Repeatable synchronization mechanism and current ledger status

The current commit ledger contains 372 rows: 172 upstream-side and 200 Qaspa-side. 372 rows have explicit status, disposition, evidence and reviewer marker. The final Qaspa history batch completed the per-commit classification pass; this is a review inventory, not proof that all imported code paths are integration-qualified.

A repeatable refresh tool is now implemented in `scripts/upstream-sync/refresh_inventory.py`, with tests and an `Upstream Sync Inventory` GitHub Actions workflow. It:
- checks common-base ancestry for both pinned refs;
- calculates upstream commits separately from Qaspa-side commits, excluding upstream commits already present in Qaspa ancestry;
- retains merge parents and per-commit changed-path counts;
- rebuilds base/head blob inventories and the overlap set;
- preserves prior human dispositions by SHA/path and makes new changes REVIEW_REQUIRED;
- fails on missing/stale commit rows, missing evidence, unreviewed overlaps or stale tracked path manifests;
- does not mutate branches, merge or cherry-pick.

The pinned CI workflow is expected to validate the exact 372-row baseline and upload the generated inventory artifact. Its result must be checked before declaring the refresh mechanism qualified. Future syncs must update the pinned refs and re-run the review workflow; no decision is inferred from commit message or path similarity.


## 26. Corrected PR #23 package trial gate (2026-12-05)

The first Windows trial attempt exposed two separate issues:
- The MASM source was not found in the `cargo package --list` output with the initial inherited `src/**/*.asm` include pattern.
- The diagnostic workflow assertion was malformed by a text replacement, producing a failed workflow run with no usable job-level result.

The workflow runs on pushes to the dedicated integration branch and on PR synchronization. The final package include uses only `src/**/*.asm`; the redundant `src/asm/*.asm` pattern was removed. Portable Python steps decode UTF-8, normalize package-list separators and check both the exact archive-relative path and the actual archived bytes. Cargo packages `kaspa-utils` and `kaspa-hashes` together with `--locked` and default verification enabled, followed by the hashes crate test suite. See the executable-validation corrections in §20 for the failed tree-output assertion and unpublished-dependency cause.

The corrected workflow is queued on PR #23's current exact HEAD. The initial failed attempt remains in the history and is not counted as a passing result. The trial remains Draft until the corrected Linux and Windows package jobs and the root Rust checks pass on the final head.


## 26. Cross-package dependency graph and Qaspa feature-preservation contract

The reviewed merge ancestry shows why a file-by-file cherry-pick is unsafe. The following dependency packages must be integrated and qualified as connected units:

| Package | Dependency order | Required compatibility evidence |
|---|---|---|
| Consensus / DAA / mass | Network BPS and activation params → difficulty/PMT windows → transient/standard mass → mempool and coinbase admission → GhostDAG/pruning | Differential old/new vectors at activation boundaries; block-vs-mempool coinbase tests; Qaspa emission/reward/DAA invariants; mass/sigop limits |
| Database / IBD | StoreResult API → RocksDB presets/WAL → relation stores and DB version migration → pruning-proof reachability → IBD/resync | Open old DB, migrate, restart, WAL recovery, reindex, pruning proof validation, crash/reopen and DB version tests |
| P2P / headers | CompressedParents encoding/decoding → protocol version and message schemas → header/block relay → IBD/pruning proof | Cross-version peer vectors; malformed cumulative-level/count tests; compressed-header round trip; mixed-version peer and disconnect/reconnect tests |
| RPC / wRPC / gRPC | Consensus/UTXO inquirer and acceptance data → VCCv2 models → protobuf/wRPC field allocation → client serialization and notification mapping | Stable field numbers; generated client parity; unsupported notification returns typed error, never panic or fake data; old/new message version round trips |
| Mining / Stratum | P2P block inventory and node notifications → coinbase/UTXO/DB resync → Stratum job/share/block submission → Prometheus and container lifecycle | Multi-node share/block propagation, bounded input/connections/labels, reorg and stale job handling, clean shutdown, real pool payout accounting |
| Wallet / ML-DSA / stealth | Address/script versions → signer and sighash domain → mempool standardness/mass/fee selection → encrypted key persistence and restore → scan/reorg/spend | Native/WASM/CLI signature vectors, no classical downgrade, wrong-key/corrupt-signature rejection, encrypted backup/restore, coinbase maturity and peer spend E2E |
| Testnet / restored services | Network identity and node API → Testnet Controller → miner agent/Stratum → indexer/PostgreSQL → REST/Socket.IO → admin UI/browser | Correct chain/network identity, real miner lifecycle, indexed block/coinbase consistency, socket events, browser rendering and safe cleanup |

### Qaspa feature-preservation contract

The first synchronization trial PR #23 changes Cargo.lock, workspace package inclusion and its focused CI workflow, plus a compile/format correction to the inherited ML-DSA transaction test fixture. It preserves every production source blob in the following Qaspa-owned feature families. Exact changed paths, source/tree identities and completed CI evidence are recorded in [the qualification report](./sync-inventory/VALIDATION.md). Future sync packages must preserve these families and prove the listed acceptance criteria:

- **ML-DSA primitives and script support:** retain the Qaspa opcode, parameter-set validation, signature failure behavior and no-fallback semantics; test VM, consensus and real node relay separately.
- **PQ wallet/master account and offline delegation:** retain key derivation, encrypted persistence, air-gap request/response and explicit chain/network binding; require backup/restore and real spend E2E.
- **Stealth and one-time outputs:** retain ECDH/view-tag scanning, ephemeral-key lifecycle, orphan/reorg recovery and stealth change creation; do not claim that classical secp256k1/Schnorr spend is PQ-safe.
- **Qaspa network identity and economics:** retain genesis, network/address prefixes, DAA/BPS, emission, coinbase and activation parameters; upstream defaults are not substitutes.
- **Random priority fees and wallet privacy behavior:** retain as Qaspa-side optional behavior, with bounded ranges, overflow checks and native/WASM/CLI parity.
- **Testnet Controller, miner agent and admin UI:** retain as Qaspa-side operator tooling; validate with the real devnet stack, not synthetic readiness.
- **Restored API/Explorer/indexer/socket/pool/faucet services:** keep their ownership and API contracts separate from consensus sync; do not let a core merge silently remove service source or weaken service E2E.

The package graph is a review/dependency contract, not an authorization to activate every upstream consensus feature. Activation, chain identity and PQ protocol choices remain separate owner decisions where the source does not make them unambiguous.


## 27. Review independence and merge gate

The 372 ledger reviewer markers identify the source-review pass and evidence authoring; they are not independent human approvals. The ledger is complete as a source inventory/classification artifact, but PR #18 remains Draft until its exact-head CI and required independent approval are complete. The same applies to the trial PR #23. No branch protection or approval requirement is bypassed.


## 28. Historical inventory and validation snapshot after exact-HEAD correction (2026-12-05)

This section superseded earlier snapshots when it was written. Its review-depth totals and queued CI status are now superseded by [the current qualification report](./sync-inventory/VALIDATION.md), the current ledger and the exact-revision evidence in PR #18.

- Verified common ancestor: `3be6630fea6eccc87c906b632f3cd1ec2152907a`. The alternate value `3be6630fea6eccc87f9bd3341f498c777317cc72` was invalid and has been removed from the workflow/docs. The correct commit is resolvable from GitHub.
- Pinned Rusty Kaspa upstream: `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`.
- Pinned Qaspa master snapshot: `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`.
- The historical 369 rows were 172 upstream-side commits plus 197 Qaspa-side commits. After three additional Qaspa commits, the deduplicated ledger is 372 rows: 172 upstream-side and 200 Qaspa-side. It is incorrect to describe this as 369 upstream commits.
- Independent recount of the current TSV confirms 372 unique rows, 172 UPSTREAM and 200 QASPA; every row has a non-empty review status, disposition, evidence and reviewer marker. The upstream and Qaspa-side sets remain separately attributable.
- The upstream-side commit review is 172/172. The Qaspa-side review is 200/200. The broad upstream HEAD dependency refresh is now source-patch reviewed crate-by-crate; its 12 package decisions are recorded in `sync-inventory/dependency-refresh-review.tsv`. The path inventory records 141 same-path overlaps and eight additional high-risk one-sided paths with source review. These are source-review/classification results, not runtime integration qualification.
- Review-depth breakdown is explicit: upstream 88 `REVIEWED_SOURCE_PATCH` + 84 `REVIEWED_SCOPE`; Qaspa 166 `REVIEWED_SOURCE_PATCH` + 34 `REVIEWED_SCOPE`. Every row has a disposition and evidence, but `REVIEWED_SCOPE` is not a claim of line-by-line patch review. The 141 overlap paths and eight one-sided high-risk paths have separate source-level evidence.
- The non-overlap sidecar was checked against the pinned path manifests: one row (`wallet/core/src/wallet/mod.rs`) was actually an overlap, so its evidence was consolidated into the overlap ledger and the duplicate sidecar row removed. The remaining eight rows are genuinely one-sided.
- The inventory workflow initially contained an invalid common-base SHA. It has been corrected in PR #18 commit `7746140be23a110f7d1d56ebcbd044ee4ea77650`; exact-HEAD Upstream Sync Inventory and root Tests runs have been created and are queued. The artifact and every required job must be inspected before the inventory mechanism is called CI-qualified.
- PR #23 remains the first bounded integration trial: spin 0.9.8→0.9.9 and MASM package inclusion. Its exact-HEAD Ubuntu/Windows package jobs and root Rust checks remain pending; the first failed Windows attempt is not a pass.
- PR #20 remains open, Draft / PAUSED, as a separate Qaspa implementation/security/services source. It is not an upstream commit set and must not be merged as a monolithic bundle. Its commit/path intake ledger is still a distinct follow-up deliverable; the provisional package routing in §18 is not a completed per-commit PR #20 classification.

The dependency graph and Qaspa feature-preservation contract in §26 remain the required integration order: consensus/DAA/mass; database/IBD; P2P/headers; RPC/wRPC/gRPC; mining/Stratum; wallet/ML-DSA/stealth; then testnet/restored services. The bounded package trial does not qualify any of these runtime packages. Qaspa's ML-DSA, wallet/master/delegation, stealth, network identity/economics, random priority fees, testnet tooling and restored services remain explicit preservation obligations.

**Remaining acceptance gates:** (1) exact-HEAD inventory CI passes and its artifact matches the pinned 372-row ledger and manifests; (2) root Tests passes on PR #18; (3) PR #23 package trial passes on Ubuntu and Windows plus root Rust checks; (4) PR #20 receives a separate exact commit/path intake ledger and remains paused until scope splitting; (5) the successful package trial is reviewed against exact upstream patches and Qaspa lockfile behavior. Do not mark PR #18 ready or merge it until its CI and independent review gates are satisfied.


## 29. Windows package-trial failure diagnosis and correction (2026-12-05)

The corrected PR #23 Windows run exposed a real assertion portability bug, not a missing MASM source. The `cargo package --list -p kaspa-hashes --locked` output contained `src\\asm\\keccakf1600_x86-64-msvc.asm` on Windows, while the PowerShell assertion compared it against a slash-separated path. The file was present in the package archive list; only the string comparison failed, so package build and crate tests were skipped by the failed step.

PR #23 now normalizes each emitted path with PowerShell `String.Replace('\\', '/')` before comparing the exact portable archive path. The command exit code is captured before normalization so a failed Cargo invocation cannot be hidden by a later pipeline. The corrected workflow is on PR #23 HEAD `06687e50ab7a1ff0987ba0b1af20c432f6ecc5a0`; its new Ubuntu/Windows package trial and root Tests runs are queued. This failure is not a PASS, and the earlier failed run remains part of the audit trail.

Acceptance remains: package listing contains the normalized MASM path; `cargo package -p kaspa-utils -p kaspa-hashes --locked` verifies both package builds; the MASM archive member matches source bytes; hashes tests pass on both platforms; root Rust CI passes for the same PR revision. If Windows fails during the actual MASM build, inspect the compiler invocation/toolchain and retain the archive assertion.


## 30. Non-overlap sidecar integrity gate (2026-12-05)

A direct comparison of every `non-overlap-source-review.tsv` path against the two generated path manifests found one misclassified row: `wallet/core/src/wallet/mod.rs` appears in both upstream and Qaspa deltas and therefore belongs in the 141-row overlap ledger. Its ML-DSA master/delegation source evidence was merged into the overlap row; the duplicate sidecar row was removed. The sidecar now contains eight genuinely one-sided high-risk paths.

The inventory tool now validates this sidecar against the pinned Git trees: each path must occur on exactly one side, its classification must match that side, the recorded common-base/upstream/Qaspa blob IDs must match the tree objects (including explicit `ABSENT`), and review status, disposition and evidence must be present. Unit tests cover a valid one-sided row and reject an overlapping path. The workflow passes `--non-overlap-ledger` so CI enforces the check rather than merely retaining a manually reviewed TSV.

This correction supersedes earlier references to nine one-sided paths. It does not change the 372 commit rows or 141 same-path overlap count.


## 31. Upstream HEAD dependency refresh: crate-level decisions (2026-12-05)

The final pinned upstream commit `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` is a broad dependency refresh (#1182), not a single safe lockfile bump. Its 12 changed package decisions are now recorded in `sync-inventory/dependency-refresh-review.tsv`, after comparing the exact upstream and Qaspa Cargo.lock files:

- **ADAPT** URL/form encoding, HTTP/2, TLS/WebPKI and the newer `webpki-roots` 1.0 line selectively, with URL serde, gRPC/wRPC, TLS provider and trust-chain validation.
- **KEEP** `percent-encoding` because Qaspa already resolves 2.3.2.
- **SKIP** `pulldown-cmark` and `ruint` because they are absent from Qaspa's pinned dependency graph and have no Qaspa consumer in this sync scope.
- **DEFER** `crossbeam-epoch`, `libz-sys` and `zstd-sys` until storage/concurrency, native platform and persisted compression fixtures are qualified.

A separate upstream `chacha20` update (#1169) changes the 0.10.0 line to 0.10.2 while retaining 0.9.1. Qaspa's pinned lockfile contains only 0.9.1 and no 0.10.x consumer, so the ledger now records `KEEP_QASPA_NO_AFFECTED_0_10_CONSUMER` rather than importing an unused second version. Reassess if Qaspa adopts the upstream 0.10.x consumer.

The main commit ledger row is upgraded to `REVIEWED_SOURCE_PATCH` with `ADAPT_DEPENDENCY_REFRESH_SELECTIVELY` and points to the crate table. The inventory script now validates dependency-table required fields, unique (upstream commit, crate) rows, allowed decision prefixes and that each referenced commit belongs to the pinned upstream ancestry. This records explicit decisions without blindly importing the upstream lockfile.


## 32. Completed source review and bounded trial qualification

The [current qualification report](./sync-inventory/VALIDATION.md) replaces the
historical progress and queued-CI snapshots above. All 372 pinned commit entries
have a canonical decision and source, merge-resolution or provenance evidence.
The former 84 upstream and 34 Qaspa `REVIEWED_SCOPE` entries received further
source review with their actual coverage recorded. Exact sibling equivalence
is recorded separately from direct patch review; generated-file inventory and
unknown restoration provenance are not presented as exhaustive manual audits.

The report lists canonical action counts separately for each side. A selected
action is an integration decision with its stated package gates, not a claim
that every selected change is implemented. Rejected direct replay does not
erase historical source or waive a fix if its previously absent consumer is
adopted later.

The source pass corrected substantive descriptions, including inherited merges
misidentified as new protocol packages, DB migration side effects, current
ML-DSA activation values, opposite-direction JSON aliases, legacy-verifier
retention, runtime changes hidden by documentation/CI subjects and sibling
wallet commits incorrectly described as sequential cleanup. The affected
earlier source paragraphs and ledger rows have been corrected together.

`refresh_inventory.py --check` now enforces the explicit side-specific decision
sets and accepted review methods. Commit-level scope-only markers fail; path
sidecars require source review and cannot use merge/provenance markers. The
standard-library suite has 22 unit and real-Git CLI tests. The generated
`snapshot.json` includes decision and review-method counts, and new commits
remain `REVIEW_REQUIRED` until reviewed.

The completed implementation trial is PR #23 source
`5042da0801103d57ec78c2809a6f781d53f27ace`, tree
`7b2e8da8041b3e299165fc5ba5c2cca916e7f62f`. Its two selected upstream changes
passed Ubuntu/Windows verified packaging and both root CI events: 20 successful
jobs in four runs. The report records exact runs, executed/skipped test counts,
the inherited ignored-test limitation and the proof that every production
source blob is preserved. The separate PR #18 revision must have its own green
inventory/root runs and matching seven-file artifact; its PR description
records that revision-specific evidence.

PR #20 remains Draft/PAUSED as a separate intake and splitting task. The full
runtime migration, service deployment, Genesis/network choices and independent
merge approval remain separate gates. The first trial qualifies the selected
package/dependency slice and does not claim a full production rollout.
