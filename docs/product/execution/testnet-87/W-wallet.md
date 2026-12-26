# W: wallet, custody and recovery job cards

[Execution index](README.md) · [Consumer source map](../TESTNET_87_CONSUMERS.md) · [Payment contract and limits](../TESTNET_87_PAYMENT.md)

Source checked at `622d3c1548cd2621ffe3a916c630d7afc36c1943`. These cards refine the existing W/P1 work; they are instructions for a later implementation, not evidence that 87 works. Read the index's pinned intake and producer contracts first. Preserve the exact 44 meanings of `pq-devnet-1` and `pq-testnet-2`, including root derivation, backups and pending originals. Never contact, tag or publish to upstream; provenance here is a plain SHA and repository-relative path.

## W0. Intake the producer contract before changing wallet dispatch

**Start:** Core has fixed its candidate payment/profile contract and canonical fixtures; W may inspect source before that, but must not invent missing suite values, address versions, selectors or a root descriptor. **Own:** `wallet/keys`, wallet storage/payment callers, `cli/src/modules/pq.rs`, wallet test harnesses. Payment signer/mass implementation and node identity are producer-owned; report a defect there rather than copying their rules into W.

1. Read `TESTNET_87_CONSUMERS.md` section 2 and `TESTNET_87_PAYMENT.md` sections 2-5. Record the actual producer SHA, suite binding, material/seed interpretation, commitment/address APIs, per-input signer, output extraction, fee/dust/resource functions and ordinary relay envelope.
2. Obtain known-profile fixtures: exact Chain ID/genesis/admission, destination, reward and normal-payment prevouts, complete signed transaction, full hash and witness digest. Use explicit profile selection; neither an endpoint response nor a key length selects the suite.
3. Run `git status --short` and inspect current W heads before editing. Recheck the symbols below against the actual implementation head. Keep other agents' changes and assign shared signer/report edits to their existing owner.
4. Take read-only hashes of preserved 44 fixture files and retain old-reader binaries with source SHA, binary digest and input kind. The current fixtures include `testing/fixtures/pq_root_wallet_v1.json`, `testing/fixtures/pq_payment_v1.json` and `wallet/e2e/h2`.
5. Use the [first-release choice](ENGINEERING.md#payment-custody-and-resources) of covered random batches and explicit candidate root refusal. W2 implementation beyond refusal is off the first-release path. Root support is conditional on an explicitly supported 87 descriptor and full-range evidence; if unavailable, refuse candidate root create/restore/show/confirm before mutation while keeping 44 root recovery working. Do not call an unqualified mode supported merely because 32-byte seeds fit.

**Done:** W can name one producer contract and independently expected fixture set; absent producer decisions are recorded as dependencies. No candidate addresses have been exposed.

## W1. Make random key records suite-aware before wallet issuance

**Start:** W0 and Core's suite-aware key/output interface. **Own:** `wallet/core/src/storage/payment_keys.rs`; coordinate interface parameters with W3/W5. **Reuse:** existing record, batch digest, coverage, allocation and capacity design. Do not replace it with a new account system.

1. Change `PaymentKeyRecord::new` to record the key's checked suite, compute its commitment through Core and preserve the seed/material ownership rules. Retain existing material/version semantics unless the producer requires a versioned representation change.
2. Change `reconstruct` to validate the recorded material/version/suite tuple, reconstruct that exact supported suite and compare its commitment with the stored one. Keep 44 reconstruction byte-for-byte; changing only the suite field of a 44 record must fail, never convert it.
3. Change `address` to use Core's canonical profile/output/address mapping after checking record-suite compatibility with its batch chain. Replace assumptions around `Version::PubKeyMLDSAHash` only if the approved producer representation requires it. Do not duplicate commitment construction or infer a suite from payload width.
4. Thread the trusted profile/suite into `PaymentKeyInventory::generate_batch`; retain the existing `generate_batch_with` test seam and fallible OS randomness. Validate `ensure_chain`, `validate`, `reserve` and `addresses` for candidate-only inventories and historical 44 inventories. An empty rooted inventory is already chain-bound and must also be suite-bound.
5. Preserve `KeyRole::{Receive,Change,Payout,Recovered}` and `KeyState::{Fresh,Allocated,Retired}`. Keep allocated operation destinations stable across retry and retain retired records for balance discovery. Random and root keys cannot mix.
6. Preserve `batch_digest` identity inputs and old digests. A candidate digest must include the exact recorded suite as existing record identity does; verification must compare the whole batch, not just destination count.
7. Test a 44 seed reconstructed as 87, unknown material/version/suite, incompatible known profile, commitment tamper, mixed records and RNG failure. Compare before/after inventory bytes on refusals; generator closure must not run when admission already fails.

**Done:** independent 44 and candidate records round-trip; candidate operations cannot reserve historical material; refusal leaves retained originals and coverage unchanged. No signing backend or fee formula is reimplemented here.

## W2. Bind the optional root path to an approved descriptor

**Start:** W1 plus the explicit candidate root descriptor, or take the fail-closed branch in W0. **Own:** `wallet/keys/src/pq_payment_derivation.rs`, `wallet/core/src/storage/payment_root.rs`, root inventory callers. **Reuse:** existing words, KDF, bounded scan, mode and slots; these are implemented, not proposed from scratch.

1. In `PqRootContext::new`, accept exactly approved version/chain/suite combinations; expose only the checked metadata needed by storage. In `PqRootSession::child_key` and `child_commitment`, use that suite's producer API instead of global `PAYMENT_SUITE` and `PaymentKey::from_seed` defaults.
2. Preserve the historical `child_info` bytes, salts, canonical word rules and empty BIP39 passphrase. The old namespace is 2,048 slots: recovery receive/change/payout at 0/1/2, fresh slots 3..2047. Candidate range/version are descriptor inputs, not permission to rewrite the old constants globally.
3. In `PaymentRoot::new`, persist the checked context suite rather than `kaspa_mldsa::PAYMENT_SUITE`. `context` must reconstruct the descriptor, including an otherwise empty root. Validate every `SlotAssociation` against the derived seed, commitment, role and monotonic counter on load/import/update.
4. Update wallet `pq_root_context`, `pq_root_context_for_chain`, `create_root` and `restore_root` callers through this one context. Chain ID and suite remain derivation inputs; genesis display text, HRP, password, admission revision and current node observations do not become KDF inputs.
5. Preserve generation from fallible OS randomness on the supported signing platform; no plaintext Serde, Debug output or ordinary log may include entropy, seeds or words. The legacy `keypair_mldsa.rs` delegation/BIP39 path is not this payment root.
6. Add independent candidate info/child-seed vectors for slots 0/1/2/3, a middle slot and the last slot. Use the existing standard-library reference pattern in `testing/fixtures/pq_root_wallet_v1.py`; retain its frozen 44 outputs. Label commitments generated by the pinned backend as implementation agreement rather than independent primitive evidence.
7. Check changed suite/chain/version and out-of-range slot refusals. Compare old vectors independently and confirm candidate words alone do not encode the descriptor or discover a different selected chain.

**Done:** descriptor, keys, storage and wallet report agree. Candidate root issuance remains unavailable until W3/W6 prove durability and full-range recovery; random-key delivery can proceed independently.

## W3. Preserve durable custody and backup publication

**Start:** W1 and W2 for an offered root mode. **Own:** `wallet/core/src/storage/local/{interface,payload,cache,wallet}.rs`, key/root validation. **Reuse:** one writer, process lock, isolated restore and durable publication.

Use these existing transitions; suite adaptation must not create a shortcut:

| State | Required next action and observable boundary |
|---|---|
| Random batch saved, uncovered | `pq_generate_keys` durably saves records; receive, payout and payment change cannot reserve them. |
| Backup exported | `pq_export_backup` uses nonoverwriting `publish_new`; a digest alone grants no coverage. |
| Backup verified | `pq_verify_backup` restores in isolation and compares the selected batch, then records its artifact digest. No user custody acknowledgement yet. |
| Custody acknowledged | `pq_acknowledge_custody` checks that exact verified digest and nonempty statement; only then does `is_covered` permit reservation. |
| Root normal, pending | Saved root may re-display words through `pq_pending_root_words`; no address before words plus custody confirmation. |
| Root normal, confirmed | Derive and reserve the next fresh slot in the same durable mutation; same operation reuses its reservation. |
| Root copy/restored/exhausted | Recovery mode watches all supported slots; a copy carries no prior confirmation. No fresh issuance; explicit reuse confirmation permits only designated recovery addresses. |
| Any uncertain write | Refuse further writes until close/reopen resolves disk state; do not rerun generation or reserve another destination. |

1. Keep `update_payment_keys` under the existing writer and validation-before-publication path. Failures before replacement restore prior memory; errors after rename remain `WalletStorageUncertain`. Do not hold the writer across an RPC call.
2. In `restore_in_isolation`, backup-profile preflight and actual import/open, validate the full supported suite/descriptor and root associations before publishing the copy. A wrong password, malformed/unknown tuple or wrong profile must not close/replace a working CLI wallet or mutate source backup bytes.
3. Keep container/payload readers and historical bytes; payload 4 already stores an optional root, while 0..3 remain readable. Do not increment payload merely because a supported suite changes if existing fields express it. If representation changes, add a narrowly versioned reader/writer and old-reader refusal evidence.
4. Preserve retired fresh keys on random backup import, restored-operation retry scope and root recovery conversion. Opening a root copy in place must complete its supported range before the first scan. Exporting a root creates a recovery-mode copy while leaving the live original's mode/counter unchanged.
5. Extend `WalletStorage::format` only enough to report actual readable material/suites and selected write binding, plus supported root descriptor/range. Its current singular `payment_suite` cannot truthfully describe two suites as one global default. Coordinate the existing release-bundle report consumer; no secret is part of this report.
6. Add candidate cases at changed dispatch boundaries in existing `h2_generate_verify_cover_reserve_and_round_trip`, `h2_lost_reservation_acknowledgement_recovers_the_same_key`, root reopen/rekey/import and incompatible-profile tests. Keep meaningful single-writer/process-kill tests; do not clone every unrelated writer test.
7. Verify password rotation opens with the new password only, old backups still require their own saved password, and rekey/export/import preserve every retained commitment and original signed transaction.

**Done:** all four combinations (random/root 44 and random/root candidate when offered) load/update/reopen/rekey/export/import correctly. Old CLI refusal of unsupported candidate bytes preserves both wallet and backup; never equate an old reader accepting a container version with suite support.

## W4. Keep the native CLI custody order explicit

**Start:** W3. **Own:** `cli/src/modules/pq.rs`; no new wallet application. The qualified signer baseline is native Linux x86_64. Platform-independent reconstruction tests do not qualify macOS/WASM/mobile signing.

1. Keep profile selection in the existing CLI network configuration; show known selected profile, suite and root descriptor/range in nonsecret status/keys output. Use the producer's selector; do not add arbitrary chain/suite strings as trusted configuration.
2. Preserve random onboarding order through actual commands: `pq create <name>` -> `pq keys generate <receive-count> <change-count> <payout-count>` -> `pq backup export <new-path>` -> `pq backup verify <batch> <path>` -> `pq backup custody <batch> <artifact-sha256> <statement>` -> `pq receive <operation-label>` / `pq payout`.
3. Prove receive/payout/payment-change refusal after generation, after export alone and after verify alone. Only the custody step unlocks the covered batch. Retrying receive with the same label and payout across reopen returns the same destination.
4. For supported root mode: `pq create <name>` -> `pq root create` -> offline word storage -> `pq root confirm <statement>` with hidden word re-entry -> `pq receive <label>` / `pq payout`. `pq root show` is pending-only; failed/interrupted confirmation exposes no address.
5. For words-only recovery: create an empty wallet on the explicitly selected profile -> `pq root restore` hidden prompt -> `pq balance` full-range discovery -> reuse warning -> `pq root confirm <statement>` hidden prompt -> payment. Balance may be read before confirmation; both `send` and `send-all` must refuse before any funding/count shortcut.
6. Recovery warnings must name the selected chain and suite and explain repeated recovery receive/change/payout addresses. An empty balance on the wrong chain cannot be described as finding an empty original wallet. Do not add words/seed CLI arguments, shell environment shortcuts or release-manifest secrets.
7. Keep `pq restore <backup-path>` preflight before `wallet.close`. Test wrong-chain and unsupported-suite import while a funded wallet is open: same open wallet, same disk hashes, usable existing balance afterwards.

**Done:** transcripts show the custody refusals and exact transition that permits issuance; hidden prompts remain redacted. A root mode that is not qualified produces a specific unsupported-mode refusal.

## W5. Adapt payment callers without weakening original-only retry

**Start:** Core signer, profile resource/dust/fee functions and W3. **Own:** `wallet/core/src/wallet/payments.rs` callers/operations; Core owns `wallet/core/src/tx` signer, estimator and generator policy changes. Supply it failing wallet cases when an API still assumes 44.

1. Keep `pq_profile` -> trusted profile/suite -> `pq_inventory`/`ensure_chain` -> `pq_verify_node` ordering at scan/construction/submission and reconnect boundaries. All retained destinations, including retired/recovered keys, go through `pq_scan`; reject malformed/foreign entries, retain one record per outpoint and report immature/reserved amounts separately.
2. Keep `pq_send` destination check -> recovery acknowledgement -> duplicate-intent check -> complete mature/unreserved balance and optional `from` validation -> durable `begin_operation` with reserved change -> `pq_prepare_from` -> durable `attach_signed` -> `pq_submit`. No requested coin-control output may be silently dropped.
3. In `pq_prepare_from`, reconstruct only selected keys with W1; consume the shared suite-aware signer/calculator. Keep one final transaction, canonical recipient first, optional change second, no extra output, actual populated inputs, fee <= confirmed maximum and exact change commitment.
4. An ordinary send pays the requested integer sompi and sender fee; send-all spends the confirmed complete mature/unreserved set, produces one recipient output of total minus fee and no change. Preserve both distinctions in operation persistence and CLI display.
5. Do not advertise six candidate inputs from the old `PQ_PAYMENT_MAX_INPUTS` constant. Core must expose the accepted profile's ordinary relay envelope. Under the companion's unchanged conditional coefficients, three inputs fit and four/six exceed transient standardness; actual limits come from the approved calibrated contract.
6. Check fragmented balance where total funds suffice but no supported one-transaction selection can pay amount plus fee, explicit `from` over the limit, send-all over the limit, fee-cap refusal, dust change and unavailable change capacity. Refuse with the actual reason; no silent splitting, auto-consolidation, new destination or misleading insufficient-total claim.
7. Reject known size/input/mass/fee failures before signing where the shared generator can establish them. A later preparation failure cancels only an unsigned operation; preserve retained records and do not broadcast. A crash while Preparing retains the original intent/coin control for resume.
8. Keep `pq_submit`: verify identity -> read sink -> durable `mark_submitting` plus first `anchor_operation` -> send saved transaction outside writer -> require returned txid equality -> mark Submitted. Lost reply or RPC rejection leaves potentially submitted state; reconciliation can still discover acceptance.

| Persisted operation | Allowed continuation and acceptance oracle |
|---|---|
| Preparing | Resume prepares the same intent/reserved change/coin control; cancel may release unsigned change. A restored unsigned record is Abandoned, never prepared again. |
| Signed | Original bytes are durable; resume never re-signs. Restored Signed requires explicit `pq resume <id> restored`. Cancel leaves once-signed change allocated. |
| Submitting / Submitted | Preserve input reservation and original bytes. Resume resends them; cancellation refuses. A missing reply is not evidence of non-submission. |
| Accepted | Exact own output, linked descendant or selected-chain acceptance proves this tx; spent inputs alone do not. Reorg may return it to Submitted, with inputs still reserved. |
| Cancelled / Abandoned | No submission; same-intent new payment requires a new explicit operation under existing rules. |

9. Keep duplicate-intent guarding in `pq_check_new_intent` and revalidation of prior Accepted records. Incomplete selected-chain history must remain unavailable; do not declare accepted, unaccepted or reusable funds from missing evidence. A separate-payment confirmation is a new payment, never an automatic retry.
10. Compare persisted transaction/full hash/ordered witness digest before and after resume, reopen, export and restore. Under hedged signing txid equality alone misses changed witnesses. Include raw full input scripts; no projection may truncate to 44 lengths.

**Done:** candidate recipient/change/fee agree with the node and saved bytes; retry cannot generate another signature or duplicate logical payment. Historical six-input 44 fixtures retain their approved behavior.

## W6. Build disposable fixtures and measure actual recovery capacity

**Start:** W1-W5 and accepted candidate descriptor if offered. **Own:** wallet tests/fixture builders and `wallet/e2e/{lib.sh,cli_session.py,key_projection.py,observe.py,capacity.sh,root.sh}`. These are new candidate adaptations of existing harnesses, not already supported invocations.

1. Add the exact known candidate to `wallet_select_profile` before any workdir/node/container creation. Keep old mappings unchanged. `run.sh` already accepts `WALLET_E2E_PROFILE`; `root.sh` currently forces `pq-devnet-1` and maturity 10, so explicitly adapt it before using that variable for candidate root runs.
2. Replace candidate-specific hardcoded prefix/chain/genesis/maturity assumptions with producer fixture/report values, checked against trusted known profile data. Do not trust receipt-supplied maturity without that comparison or carry the pilot's short mining waits into the candidate.
3. Keep `capacity_fixture` synthetic originals marked Cancelled and non-resumable. It currently creates six inputs of 3,739 witness bytes and a devnet destination: retain historical cases and add candidate-size records from the frozen contract. Synthetic records measure storage; they prove no node acceptance or signing correctness.
4. Generate candidate fixture directories through the existing test-only `QASPA_CAPACITY_FIXTURE_DIR` hook, isolated from 44 outputs. Test batch/key/payment admission at limit and limit+1, concurrent last reservation and original retry/export at full capacity. Never delete old keys or journal records to make candidate admission pass.
5. Extend `root_full_range_resources` for the actual candidate descriptor. Measure complete derive/retain, encrypted update, reopen, address enumeration, export/import, disk bytes and process peak RSS in release mode. Its existing `<64 MiB` check and old sample are not new suite qualification by themselves.
6. Measure full-range node scan/watch and the operation journal separately using the existing capacity harness. Report actual retained keys/payments, signed-byte lengths, scan duration/completeness and hardware/toolchain. A metadata getter, a reduced range or a no-funds gap scan does not establish complete bounded recovery.
7. Preserve the root E2E scenarios: no address before confirmation; payout distinct from receive; mature real reward; words-only restore; stale pre-funding backup restore; late funds at middle/end slots; no gap stopping; acknowledgement-gated spending; change fixed to recovery change slot; later receipt and repeated spend; immature refusal, eventual spend, reorg and restart.

**Done:** candidate resource receipts name descriptor/range/profile/source, contain no words, and distinguish storage fixtures from real money evidence. Cold words-only restoration covers every supported slot without SQL/indexer dependence.

## W7. Run the actual native tests and funded H4 join

**Start:** implemented candidate branches share one source and W6 harness selection is complete. Execute on disposable Linux x86_64 with repository-pinned Rust/dependencies, `protoc` and the build prerequisites used by `.github/workflows/wallet-stage-b.yml`. macOS listing/zero selected tests is not signing evidence. Commands below exist today; candidate coverage must be added to their assertions first.

```sh
cargo test --locked -p kaspa-wallet-keys --lib pq_payment_derivation -- --test-threads=1
cargo test --locked -p kaspa-wallet-core --lib payment_keys -- --test-threads=1
cargo test --locked -p kaspa-wallet-core --lib payment_root -- --test-threads=1
cargo test --release --locked -p kaspa-wallet-core --lib -- --nocapture --test-threads=1
cargo test --release --locked -p kaspa-wallet-core --test pq_payment -- --test-threads=1
cargo build --release --locked -p kaspad -p kaspa-cli -p miner-agent --bin kaspad --bin kaspa-cli --bin miner-agent
```

1. The full wallet `--lib` run includes `root_full_range_resources`, `a_payment_root_survives_reopen_rekey_export_and_import`, `a_root_copy_opened_in_place_watches_the_whole_range` and writer tests. Set `QASPA_CAPACITY_FIXTURE_DIR` to a fresh absolute disposable directory when producing capacity fixtures; otherwise the export hook returns without producing them. Capture `WALLET_ROOT_MEASUREMENT` after successful assertions and peak RSS externally as the current workflow does.
2. Export `KASPAD_BIN`, `MINER_BIN`, `CLI_LINUX_BIN` as exact built executable paths, and `OBSERVER_PYTHON` as the existing observer environment with grpcio/protobuf. Docker must run linux/amd64; `lib.sh` uses a Python PTY container and mounts only disposable wallets. Set nonconflicting loopback ports and verify all binaries/receipts are from the same approved source.
3. After adding explicit candidate selection, run `WALLET_E2E_PROFILE="$CANDIDATE_PROFILE" bash wallet/e2e/run.sh`; likewise run adapted `root.sh` only when candidate root is offered. `CANDIDATE_PROFILE` is the actual compiled producer selector, not a proposed new identifier. Preserve separate old-profile runs.
4. Adapt capacity mode preconditions before candidate execution: `capacity.sh refusal` currently requires the historical 1024/1024 binary caps, whereas this source has 2048/2048 and `continuation` requires those caps. Do not run unchanged refusal mode against the new binary and call its cap-mismatch failure admission evidence. Preserve historical refusal; add a candidate full-current-limit fixture/refusal assertion, deriving expected limits from its actual wallet report. Run `bash wallet/e2e/capacity.sh refusal` only after that candidate seam exists.
5. Run `bash wallet/e2e/capacity.sh continuation` with `QASPA_CAPACITY_FIXTURE_DIR` set to the generated profile's `retained-cap` subdirectory and the required `QASPA_OLD_CLI_BIN`, `QASPA_OLD_CLI_SOURCE`, `QASPA_OLD_CLI_SHA256`, `QASPA_OLD_CLI_KIND` (`pinned-source-build` or `verified-release-bundle`). Candidate incompatibility requires refusal/preservation, not a claim of downgrade support. Do not change wallet caps to satisfy a historical script.
6. Adapt the closed profile checks in `testing/fixtures/pq_mining_h3_handoff.py`, `wallet/e2e/{h4_from_artifact,h4,h4_supplement}.sh` together with [N9](N-mining.md). Keep the pilot paths. Bind the candidate H2 backup and payout, command, prefix, Chain ID, genesis, maturity, reference payout and source to the reviewed candidate. Replace the fixed devnet assumptions on the candidate branch only. Test wrong-source, wrong-profile and mismatched maturity refusals before funding. The raw H3 record does not contain the resumed node endpoints.
7. After adaptation use the combined-source path from `.github/workflows/wallet-stage-b.yml` with the exact successful Mining Network Baseline run that produced H3. Set `H4_MINING_COMMIT` to the verified integrated checkout SHA, `MINING_RUN_ID` to that run ID and `H4_OUTPUT_DIR` to a fresh, absent absolute directory. With step 2's binaries and the wrapper prerequisites in place, run the wrapper once.

   ```sh
   test "$(git rev-parse HEAD)" = "${H4_MINING_COMMIT:?}" &&
     H4_MINING_COMMIT="$H4_MINING_COMMIT" RUN_H4_SUPPLEMENT=1 H4_OUTPUT_DIR="${H4_OUTPUT_DIR:?}" \
       bash wallet/e2e/h4_from_artifact.sh --run "${MINING_RUN_ID:?}"
   ```

   The wrapper checks the run and retained files, starts a copy, binds both endpoints via the converter and passes `h4-input.json` to `h4.sh`. Supplying an extracted directory selects replay only. A direct invocation with the raw H3 record cannot qualify. Verify payout equality, receipt provenance, actual maturity, first payment/change, recipient receipt, restart, earlier-backup restore into a clean wallet and a subsequent spend against independent node gRPC observations.
8. The wrapper stops the node cleanly and runs the supplement on copies. Require the qualified H4 receipt, matching supplement receipt and verified `h4-artifact.sha256` for the closed H5 handoff. Do not invoke the supplement twice or accept `H4-REPLAY`. Preserve held-before-node submission, process kill, durable possibly-submitted state, duplicate-intent refusal, original-only resume, exact full hash/witness match in node mempool and accepted recipient/change/fee assertions.
9. Extend at the existing reconciliation test seam for competing spend, missing history and accepted-then-reorg. A proxy parse failure, timeout, all-inputs-spent observation or absent transaction is not the expected success/refusal oracle. Record exact refusal/state and unchanged originals.

**Done:** expected tests ran (nonzero selected counts), native scripts reached their substantive pass markers, and receipts bind actual candidate bytes and amounts. Failed runs keep evidence; restart only the affected unproven phase, never manufacture a new payment to resolve an unknown submission.

Suggested review checkpoints, preserving the order above:

| Checkpoint | Smallest useful boundary |
|---|---|
| W1 + relevant W3 tests | Candidate random record reconstruction and durable storage, with unchanged 44 vectors; candidate issuance still gated. |
| W2 + root W3 tests | Optional descriptor-bound root support and full-range local round trips; omit only with explicit unsupported-mode behavior. |
| W4 + W5 | One native wallet/CLI usable path through covered keys, shared signer/limits, fee/change and original-only retry. |
| W6 + W7 | Harness/profile fixtures and real reward/restore/retry receipts; no protocol or production signer edits hidden in test changes. |

## W8. Handoff without overstating qualification

Deliver source/binary digests, profile and producer revision, preserved-44 results, supported wallet read/write report, descriptor/range or explicit root-mode refusal, random custody/backup evidence, mature reward/payment/change evidence, exact original retry hashes, cold-restore results and measured capacity limits. Use the existing H3 -> H4 plus supplement -> H5 handoff; integration owns the final combined rehearsal and release decision.

Keep pending limitations explicit: unqualified root support, missing old-reader evidence, unsupported fragmented balance shapes, unavailable exact history and unqualified platforms. These cards authorize no implementation by themselves, public endpoint, release, new protocol number or Mainnet wallet conversion. Completion of W does not qualify QuHash recovery, peer isolation, Services or public launch.
