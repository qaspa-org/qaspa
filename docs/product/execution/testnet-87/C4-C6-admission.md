# C4–C6: resource admission, reference evidence and actual payment

[Execution map and shared rules](README.md) · [Payment companion](../TESTNET_87_PAYMENT.md) · [Integrated candidate](../TESTNET_87_QUHASH.md)

**State:** implementation instructions, not completed work or approved numeric policy. Source audit:
`622d3c1548cd2621ffe3a916c630d7afc36c1943`; the parent companion's arithmetic was derived at
`4f119ef7656389c36c768b7f0d12c69f07b0d431`. Re-check the actual implementation base before editing. Preserve
both 44/MuHash profiles, frozen fixtures, directories, backups and historical result labels. C4–C6 are the
existing payment slices, not new protocol IDs or launch gates.

## Inputs, ownership and order

- Read `docs/product/STATUS.md`, the current decision register/open decisions, relevant Phase 0/1/2 obligations
  and the launch checklist before implementation. Resolve changed source or contract assumptions with the
  integration owner.
- Start production C4 edits only after C1 supplies the trusted closed profile contract and C3 supplies a real 87
  message/witness/VM path. Arithmetic and test case preparation can start earlier; do not freeze identifiers or
  coefficients.
- Own policy changes in `mining/src/mempool/check_transaction_standard.rs`, associated mempool regressions,
  corpus consumers and payment integration tests. Coordinate `config.rs`, `mining/src/manager.rs`, daemon wiring
  and effective reports with C1/network owners. One writer edits each shared file.
- Wallet owns `wallet/core/src/tx/mass.rs`, signer/generator/selection and durable wallet work. Give that owner
  the handoff below rather than editing those files concurrently. C4 and wallet compare actual signed bytes
  against one contract.
- C5 freezes reviewed public reference artifacts and calibration before C6 uses them. C6 joins with the real
  candidate identity and QuHash integration; a payment-only harness with a placeholder state implementation
  cannot qualify it.
- Work only in isolated test directories. No deployment, pilot reset, upstream contact, protocol allocation,
  generic stack-limit increase or new fee policy.

## C4 task card: profile-aware resource admission

**Deliverable:** profile-derived witness estimates/limits and consistent resource refusal, preserving
existing consensus and legacy standardness rules.

1. Audit every use of `PQ_SIGNATURE_SCRIPT_SIZE`, `pq_only`, mass and dust in mining composition, standardness
   and wallet preflight. Record each caller's trusted profile source. Replace 44-only assumptions with C1's
   metadata; never select 87 by observed signature/key length or an RPC-provided default.
2. Use C1's proposed `Config.pq_payment_suite: Option<PaymentSuite>` and `suite.witness_len()` at the existing
   composition seam; derive `pq_only` consistently there. Keep old bool constructors explicitly 44. Retain
   `accept_non_standard` semantics and the existing non-PQ 2,500-byte standard signature-script limit. Both old
   PQ profiles retain 3,739 bytes.
3. Update both `check_transaction_standard_in_isolation` and `check_transaction_standard_in_context`; the
   candidate cap is 7,226 only if the reviewed framing remains unchanged. A cap is a maximum, not proof of a
   canonical witness: a short 44 witness must still fail C3 validation on 87.
4. Update compact-output dust's estimated future input witness using the same selected contract. Preserve
   overflow-safe integer paths and output-class restrictions. Do not alter legacy direct-ML-DSA estimates or
   generic scripts.
5. Keep `consensus/core/src/mass/mod.rs` formulas authoritative. They already charge actual witness lengths.
   Change a coefficient only when the approved candidate contract and measured calibration require it; isolate
   that change to the candidate and regenerate all dependent vectors and consumer fixtures.
6. Recalculate non-contextual mass from the actual signed transaction. Calculate contextual/storage mass from
   authoritative populated UTXOs; set/check the storage-mass commitment through existing consensus logic.
   Neither a cached txID nor unsigned dummy-witness estimation proves a signature or final mass.
7. Add the boundary tests below, then exercise manager entry points to prove ordering and state effects. Use
   exact error variants at component boundaries and the existing stable mapped RPC reason where available. A
   generic failure or changed balance alone is insufficient evidence of the intended refusal.
8. Complete the wallet handoff and compare independently calculated expectations, wallet estimate, signed
   assessment, node mempool and actual block effects.

### Baseline arithmetic to encode independently

Conditional on two minimal PUSHDATA2 pushes, ALL mode, 32-byte compact output scripts, one sigop/input, byte
coefficient 1, script-byte coefficient 2, sigop coefficient 800 and transient factor 4:

```text
witness87 = 4627 + 2592 + 1 + 3 + 3 = 7226 bytes
S         = 94 + (52 + 7226)*inputs + (18 + 32)*outputs + payload_bytes
compute   = S + 68*outputs + 800*inputs
transient = 4*S
```

`S` is the deterministic meter, not actual P2P/gRPC/Borsh serialized size. These source-derived coefficients
are qualification inputs, not measured 87 cost. The independent standard cap is 100,000 for each of compute,
transient and storage mass; the current inherited block cap is 2,000,000. Do not interpret a transaction
passing one dimension as passing admission.

| Inputs / outputs, no payload | S | Compute | Transient | Transient result |
|---|---:|---:|---:|---|
| 1 / 1 | 7,422 | 8,290 | 29,688 | Within cap |
| 1 / 2 | 7,472 | 8,408 | 29,888 | Within cap |
| 2 / 2 | 14,750 | 16,486 | 59,000 | Within cap |
| 3 / 2 | 22,028 | 24,564 | 88,112 | Within cap |
| 4 / 1 | 29,256 | 32,524 | 117,024 | Refuse standard relay |
| 4 / 2 | 29,306 | 32,642 | 117,224 | Refuse standard relay |
| 6 / 2 | 43,862 | 48,798 | 175,448 | Refuse standard relay |

With two outputs, transient-only payload headroom is 17,528 / 10,250 / 2,972 bytes for one / two / three
inputs. Test headroom and headroom+1 after signing, and check other dimensions independently. Four inputs
cannot fit even with one output. Keep existing 44 six-input tests; do not silently lower its envelope or
change the consensus shape ceiling to match the candidate's relay envelope.

Compact plurality is `ceil((63+32)/100)=1`. Storage mass is amount-dependent: use integer divisions in their
actual order, the relaxed harmonic input path for one input, one output, or 2/2 plurality, and the existing
arithmetic path otherwise. Zero amounts/missing entries must be refused before calculation.

At minimum relay fee 1,000, compact dust estimate is `50 + 36 + 8 + 7226 + 8 = 7328`; threshold is `3*7328 =
21,984` sompi. Test 21,983/21,984 for 87 and preserve 11,522/11,523 for 44. At this setting, minimum relay fee
equals compute mass. Preserve integer floor scaling, zero-result floor and MAX_SOMPI saturation for other
configured fees; retain existing fee-function tests. Selection/RBF feerate accounts for maximum relevant mass;
it is not the compute-only minimum-fee rule.

### Worked example with actual amounts

Use a canonical candidate 1-input/2-output transaction, empty native payload, input amount **100,000,000**
sompi, recipient **50,000,000**, change **49,991,592**, and fee **8,408**. Both outputs have compact 32-byte
scripts. Assume the retained storage parameter `C=1,000,000,000,000`:

```text
S = 94 + 7278 + 2*50 = 7472
compute = 7472 + 2*68 + 800 = 8408
transient = 4*7472 = 29888
storage = max(0, floor(C/50000000) + floor(C/49991592) - floor(C/100000000))
        = 20000 + 20003 - 10000 = 30003
fee = 100000000 - 50000000 - 49991592 = 8408
```

Each dimension is within 100,000 and each output exceeds dust. Signed witness and consensus eligibility must
still pass. For the fee-minus-one case, increase change to 49,991,593, recalculate mass commitment and
re-sign: consensus may accept the valid spend, while standard relay must refuse fee 8,407 versus 8,408. Do not
mutate outputs after signing and mistake a signature failure for fee proof. For the payload boundary, add
17,528 bytes and adjust fee/change before signing: `S=25000`, compute `25936`, transient `100000`. At 17,529
bytes transient is 100,004, so standardness refuses even when fee, signatures and storage are valid. The dust
threshold alone does not guarantee a large-reward split passes storage.

### Admission-order regressions and refusal effects

Inspect and retain these existing call chains before changing their wiring:

| Path | Baseline sequence and assertion to retain |
|---|---|
| Single submit | `pre_validate_and_populate_transaction`: reject coinbase/already accepted, calculate non-contextual masses, isolation standardness, RBF constraint, populate mempool entries; manager then runs consensus; post-validation runs contextual standardness before RBF eviction/insertion. |
| Missing prevout | Prevalidation isolation still runs before consensus reports `RejectMissingOutpoint`; only an allowed orphan can then enter the orphan pool. Oversized witness/transient failures cannot hide behind the missing prevout. |
| Unorphan | `get_unorphaned_transactions_after_accepted_transaction` fills entries; `unorphan_transaction` removes the orphan and checks acceptance/RBF; manager re-runs consensus and post-validation/contextual standardness before ordinary pool insertion. |
| Batch submit | `validate_and_insert_transaction_batch` uses the same pre/post rules with parallel consensus validation. Verify per-item failures and successful siblings; no invalid member becomes relayable because another member supplies its parent. |
| RBF | Constraint calculation is read-only; contextual standardness precedes `execute_replace_by_fee`. Invalid signature, wrong suite, excessive mass or fee/dust refusal must preserve the original conflict and its descendants. |

Add real manager-level regressions for known and missing prevouts, orphan allowed/forbidden, parent arrival,
batch and RBF allowed/mandatory/forbidden. Use distinct outpoints/IDs so duplicate/already-accepted checks do
not mask the intended failure. Canonical cap/cap+1 tests need a shape whose total mass still fits, otherwise
earlier mass rejection correctly wins. Record that precedence.

For wrong-suite witnesses, distinguish structural early refusal from the later populated consensus refusal.
Never describe size-only standardness as crypto validation; no rejected witness may become a valid
relay/template candidate. Assert ordinary pool/orphan membership, conflict/descendant preservation, empty
relay observation for rejected transactions, unchanged UTXOs and next-template absence. Do not broaden this
work into unrelated mempool eviction redesign.

### Wallet/mining handoff required before C4 closure

Give the wallet owner the exact contract/profile, witness length, current coefficients, caps, dust arithmetic,
fee rule and reference cases. Update `assess_pq_transaction`, `estimate_pq_transaction`, signature estimates
and selection through that owner: baseline wallet logic hardcodes 3,739 bytes and six inputs. Preflight must
reject a four-input 87 selection before signing/broadcast where possible, explain fragmentation/unsupported
shape, and never switch suite, raise caps, omit required outputs or loop through unusable dust consolidations.
Re-check signed mass and fee after construction. Estimator dummy bytes remain private to estimation and cannot
be exported as a signed witness.

Record whether actual rewards can fund supported payment/change shapes and whether fragmented balances remain
spendable within the reviewed envelope. Unusable reward distribution or ambiguous recovery/selection behavior
blocks qualification and returns to the existing owner decision; do not invent a consolidation protocol, pool
accounting or new monetary policy.

## C5 task card: independent corpus and uncached calibration

**Deliverable:** reviewed 87 reference artifacts/costs with explicit provenance and immutable 44 attribution.

1. Preserve `pq_payment_v1.{json,schema.json,py}` and 44 independent fixtures. Add a separate explicitly
   selected 87 corpus/reference artifact beside them; choose its actual name during implementation and record it
   in the workflow. Do not imply a filename allocates a consensus or admission version.
2. Independently implement the reviewed commitment, full message, canonical witness, transaction ID/full-hash
   serialization and resource arithmetic. Expected values must not call production encoder/parser/mass code.
   Reuse algorithms already specified by the contract; do not research new crypto.
3. Include public disposable key material, source SHA, reference/backend version,
   profile/contract/context/chain, scripts, prevouts, per-input messages, signed witnesses, txID/full hash,
   exact amounts, fee, mass commitment and dimensions. Expand reference limits only as needed for 87 and payload
   cases; old six-key roster/request/message limits are fixture constraints, not node policy.
4. Use a pinned established independent 87 implementation for interoperation and applicable published primitive
   vectors. Record actual producer and commands. Production-generated signatures checked by production
   verification are useful regression data but do not count as independent interoperability.
5. Verify every frozen hedged signature; never require fresh signing to reproduce its bytes. Check fresh
   signatures verify the exact message/context/key and preserve txID while witness/full hash may differ.
   Preserve exact submitted bytes across transport/retry; do not reconstruct them by fresh signing.
6. Cover supported 1/1, 1/2, 2/2, 3/2; policy-negative 4/1, 4/2; retained 44 6/1, 6/2; all bound-field
   mutations; swapped input witness; wrong chain/context/key; 44-on-87/87-on-44 and malformed
   pushes/truncation/trailing bytes. Include all C4 numeric boundaries, missing entries without panic, and
   storage-dominated cases. Separate consensus rejection from standardness-only refusal.
7. Extend `testing/fixtures/pq_payment.rs`, `pq_payment_corpus.rs` and existing core/VM consumers using C1's
   proposed `PaymentSuite::{Mldsa44,Mldsa87}`, trusted `PqPaymentContext`, suite-aware
   key/verify/commitment/witness APIs and `pq_payment_signing_message_with_context`/`with_pq_payment_context`.
   Keep all 44 compatibility wrappers explicit. Check witness offsets and lengths against independently encoded
   bytes, not shared production constants.
8. Extend `pq_payment_calibration` for explicit candidate selection and corpus; baseline always uses
   `pq_devnet_params()`/44 and `Cache::new(0)`. Keep release builds and the no-PQ-cache property. Measure valid,
   invalid-signature and malformed-length scenarios separately and check each expected verdict.
9. Record source/corpus/binary/lockfile hashes, toolchain/backend, OS/CPU/RAM, process placement,
   iterations/warmup and actual VM/verification attempts. Malformed cases perform zero crypto verification;
   invalid cases stop at the first failed input, so do not divide by the full advertised input count. Add
   sampled p50/p95/p99 and RSS with declared sampling/timing scope. Preserve total elapsed figures; actual
   transport bytes are separately measured.
10. Give measurements and uncertainty to the integration owner for D18 review. A 20-iteration uncached sample is
    neither a production coefficient decision nor sustained throughput, wallet continuation or QuHash capacity
    evidence.

## C6 task card: candidate node admission, relay and reopen

**Deliverable:** exact 87 bytes admitted, accepted in history, reflected in balances and spendable after reopen.

1. Extend existing helpers in `testing/integration/src/pq_payment_tests.rs` for explicit profile/contract
   selection. Preserve historical test names/results for 44; add separately identifiable candidate executions
   and effective report.
2. Start isolated candidate nodes with actual genesis, real PoW, UTXO index and normal policy
   (`accept_non_standard` disabled). Check trusted identity before funding. Match source/build/manifest with the
   state and wallet lanes.
3. Mine covered rewards and mature them using actual DAA. Test maturity-minus-one refusal and the exact maturity
   boundary. Public qualification must not reduce maturity, substitute synthetic UTXOs or skip PoW. Fast helper
   tests may be retained with their narrower attribution.
4. Construct 1/1, 1/2, 2/2 and 3/2 spends; independently reconcile actual UTXO amounts/fee/storage and signed
   resources. Submit to one node; observe exact txID/full hash on another via ordinary P2P, then in a
   template/real block.
5. Use the existing accepted-history lookup, not mere block inclusion. Record containing and accepting block
   references; compare integer balances and all outpoints/scripts/coinbase flags. Spend recipient output and
   accepted change.
6. Exercise C4 fee/dust/payload and four-input negatives using valid signatures where necessary; test wrong 44
   authorization without masking it behind another failure. Preserve checkpoint and pool state for each rejected
   submission.
7. Disconnect and reopen the same owned peer directory without clearing it. Before reconnecting, compare saved
   checkpoint/UTXOs and effective identity; reconnect and submit a new spend through the reopened node. Compare
   exact signed transaction bytes/full hashes in persisted history and after relay.
8. Join wallet's encrypted restore/actual send scenario and state lane's reorg, full-depth pruning, resumed IBD
   and archive exercises on the same source. This card's ordinary reopen cannot substitute for any of those
   scenarios.

## Commands and evidence classification

The following commands already name baseline targets. This planning document has not run them. Run
signing-dependent checks on supported native Linux x86_64; macOS compilation or generic verifier support does
not qualify public signing.

```sh
python3 -B testing/fixtures/pq_payment_v1.py
cargo test --locked -p kaspa-mldsa --test pq_payment_corpus
cargo test --locked -p kaspa-consensus-core --lib pq_
cargo test --locked -p kaspa-txscript --lib pq_payment_tests::
cargo test --locked -p kaspa-mining --lib pq_
cargo test --locked -p kaspa-wallet-core --lib pq_
cargo test --locked -p kaspa-wallet-core --test pq_payment
cargo run --locked --release -p kaspa-txscript --example pq_payment_calibration -- 20
cargo test --locked -p kaspa-testing-integration --lib pq_payment_tests::pq_payment_policy_boundaries_and_bounded_workload -- --exact --nocapture
cargo test --locked -p kaspa-testing-integration --lib pq_payment_tests::pq_payment_three_node_relay_and_reopen -- --exact --nocapture
cargo test --locked --release -p kaspa-testing-integration --lib pq_payment_tests::pq_testnet_payment_maturity_peer_reopen_and_spend -- --ignored --exact --nocapture --test-threads=1
```

The last baseline test is ignored and hardcodes Testnet2/44. The calibration command also hardcodes 44. Add
the actual 87 reference command, explicit calibration selector and separately named candidate tests only after
implementing them; these commands alone cannot supply 87 evidence. Inventory exact registered test names with
`-- --list` before execution and require nonzero executed counts.

Extend the existing `.github/workflows/pq-core.yml` and `mining-network.yml` steps with real new targets,
source/corpus hashes and profile-specific assertions. Keep pilot coverage and ignore expensive tests only in
the bounded job, with separate explicit release execution. Require expected verdicts, nonzero test counts and
exact candidate result markers; skipped jobs, zero matches, ignored candidate tests and old `PQ_MUHASH_*`
markers are not candidate success.

For C4–C6 closure, retain one receipt tying commands/test counts and raw log hashes to source, artifact,
contract/manifest, old-fixture hashes, independent reference provenance, actual limits, calibration scope,
admission negatives and pool effects, reward/maturity/payment/change IDs, acceptance references and reopen
payment. Report exclusions/failures honestly. Root mismatch, inconsistent spend, changed legacy bytes,
unsupported signing target or missing actual execution stops the affected qualification; diagnose the first
divergence without resetting pilots.
