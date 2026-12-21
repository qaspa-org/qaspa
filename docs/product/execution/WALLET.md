# Wallet execution: durable ownership, ordinary payments and recovery

**Owner:** Artem (`artemrootman`), W, for active recovery follow-up #58. C owns the payment/crypto contract; C/N and the integration owner assemble the money path.
**State (9 December 2026):** #37 merged at `8956a469`; final Wallet source `bf43457d` qualified in H4 run 48307677962, including the supplement. [Wallet #58](https://github.com/qaspa-org/qaspa/pull/58) is the only active Wallet recovery follow-up. Scope and exact evidence: [STATUS.md](../STATUS.md) and [WALLET_GOAL.md](WALLET_GOAL.md).
**Historical intake:** sync `f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b`, product `a306bbc0cf11716c99c99d6bceb938d136a7d2e0`; provenance only. Active recovery branch is derived from current master.
**Active branch:** `mvp/wallet-recovery` (#58), base master. Original `mvp/wallet-storage` is merged; do not reopen or re-merge it.
**Initial execution profile:** native Linux x86_64, controlled local/dev network and separate data directories. W selects and records the actual local filesystem/lock primitives within this profile; public launch and additional-platform support are outside this assignment.

**Pre-Mainnet owner decision (13 December 2026):** [PQ root wallet plan](PQ_ROOT_WALLET_PLAN.md) describes the bounded native mnemonic-recovery increment. Existing Testnet qualification and historical acceptance below remain unchanged; no second writer or consensus work.

## Goal and authority

Deliver the existing B wallet requirements in bounded changes: safe payment-key ownership first, ordinary sending next, then complete restoration and the real funded join.
B is transparent PQ payment. A is a later invoice feature using the same keys, destinations and storage boundary; this task does not implement A.

**Executable agent goal:** [WALLET_GOAL.md](WALLET_GOAL.md). Start there, then follow this detailed implementation card and the existing acceptance/failure plans.

Read [foundation execution](CORE_FOUNDATION.md), [Phase 1](../phases/PHASE_1_PQ_WALLET.md), [wallet recovery](../details/WALLET_RECOVERY.md), [composed failures](../details/COMPOSED_FAILURES.md) and [H2–H4](../details/DELIVERY_HANDOFFS.md) together.
The eventual `docs/protocol/PQ_PAYMENT_V1.md` and shared corpus own exact payment bytes. This card does not allocate constants, Rust types or a second wallet specification.
Follow [repository instructions](../../../AGENTS.md): publish issues, plans and reviews only in `qaspa-org/qaspa`; no upstream publication/contact or automatic cross-repository references. Record upstream provenance as plain SHAs and paths. Pass this rule to any helper.

| Existing package | Responsibility in this card | Completion boundary |
|---|---|---|
| P1-04 | Native durable writer, typed payment keys, verified covered inventory and allocation | Early H2 can be consumed independently; its funded-loss acceptance remains pending H4 |
| P1-05 | Authoritative ordinary-send record, reservations, cancellation and same-byte retry | Real signer/resource integration and interruption behavior |
| P1-06 | Clean restore, complete retained-key discovery and honest coverage | Qualified source/ordering plus funded recovery evidence |
| P1-07 | One supported CLI/API path using the same backend | Actual client confirmation, status, resume and recovery behavior |
| P1-08 | Wallet contribution to integrated qualification | Mine → mature → pay → spend → restore → spend through real entry points |

### Original implementation and qualification history (Wallet PR #37)

Defined, Implemented and Qualified are separate. "Rehearsed" means run end to end through `kaspa-cli pq` on a disposable pq-devnet-1 node funded by this repository's own miner (`wallet/e2e/run.sh`); it is not H4.

| Package | Implemented | Independently checked | Waits for |
|---|---|---|---|
| P1-04 writer | atomic temp/fsync/rename/dir-fsync write; `flock` profile lock; one writer; uncertain-write lockout; stale-session rejection | process kill at each write boundary; second writer process; injected failures; Linux x86_64 tests | — |
| P1-04 keys/H2 | Core `PaymentKey` inventory in the encrypted payload; verified isolated-restore backup + custody before allocation; durable reservation; restore/export retirement; bounded inventory and records (measured) | H2 fixture `wallet/e2e/h2` (consumed by Mining); unit + Linux storage tests | funded-loss acceptance: H4 |
| P1-05 send | intent-bound operations with wallet-issued ids; durable signed bytes before submission; possibly-submitted marker before RPC; same-byte resume; cancel before submission; send-all; coin control (`from=`, stored with the intent); reconciliation incl. reorg reopening | rehearsed: lost submission + killed CLI + same witnesses on the node; refused second payment; maturity; send-all; reorg | — |
| P1-06 restore/discovery | clean-profile restore; retry scopes; `pq balance` over every retained key; `pq watch` (subscription → snapshot → deduplicated notifications; periodic drain + fresh query with re-snapshot on any difference; reconnect, identity/sync re-check and resubscribe after a lost connection; final reconciliation) | rehearsed: restore of an early backup, recovered funds equal the node, watch through a node restart with notifications after the resubscription | funded H4 |
| P1-07 client | `kaspa-cli pq` (create, open, restore, keys, backup, receive, payout, balance, watch, send, send-all, status, resume, cancel) | every E2E step is a fresh CLI process | — |
| P1-08 / H4 | `wallet/e2e/h4_from_artifact.sh` resumes Mining's retained H3 node (successful exact-head Baseline artifact only) and runs `wallet/e2e/h4.sh`; `h4_standin.sh` rehearses the same path (labelled STAND-IN) | **H4 PASS** on the qualified H3 reward `ab377766…e2c7:0` (run 47915825074, Mining `af0289a5`, Wallet `0d471052`): restore from H2, premature spend refused (virtual DAA < 12), reward spent exactly by p1 with change, receive after backup B1, profile deleted and B1 restored, change and receive recovered and spent again; every amount and the selected-chain acceptance confirmed over the node's gRPC | — |

**H4 acceptance (unchanged scope, exact check list in `wallet/e2e/h4.sh`):** the H3 receipt names pq-devnet-1 (chain ID, genesis; the node holds that parentless genesis), a coinbase reward outpoint and amount actually on the node at the H2 payout address, its DAA score and maturity predicate. The wallet restores the **H2 backup** into a clean profile and discovers that reward; a spend is refused before maturity when observable; after maturity a new covered batch is backed up **before** later allocations, the reward is spent through Core's `PqPaymentSigner` to a second wallet with change, the second wallet pays back to a receive address allocated after that backup, the profile is deleted and that earlier backup restored into a clean profile, the change and receipt are recovered from it, and the recovered funds are spent again; every amount and outpoint is confirmed independently over the node's gRPC.

These are subdivisions of existing packages, not new backlog IDs. The original Wallet feature is merged. The table above is historical and does not override the final producer receipt. In #58, preserve all existing regressions and close only demonstrably missing W3–W5 acceptance, including distinct node-accepted/lost-acknowledgement recovery and cancellation/restore behavior. Requalify current exact source; do not create a second wallet authority.

### #58 residual W3/W4 recovery matrix

Native tests run in Wallet Stage B as `cargo test --release --locked -p kaspa-wallet-core --lib` and `--test pq_payment`, both with `--test-threads=1`, on Linux x86_64. CLI cases are fresh `kaspa-cli pq` processes on a disposable pq-devnet-1 node: `wallet/e2e/run.sh` (the rehearsal, funded by its own miner) and `wallet/e2e/h4_supplement.sh` (the genuine H4 chain). The node is checked through `wallet/e2e/observe.py` over gRPC, with no wallet code. Results are listed in the qualification record below.

| Case | Existing test | Property checked | Gap and #58 change |
|---|---|---|---|
| Pre-submission cancellation | `only_a_never_submitted_operation_can_be_cancelled`, `cancelling_an_unsigned_operation_returns_its_change_key` (native) | A Preparing or Signed operation cancels, releases its inputs and is never submitted afterwards. An unsigned operation returns its change key; a signed one keeps it. Submitting, Submitted and Accepted operations refuse cancellation. | None for the state machine. A cancellation that succeeds through the CLI is not exercised, because the CLI cannot leave a signed, unsubmitted operation without a crash between signing and the marker. |
| Cancellation after the durable possibly-submitted marker | `run.sh` a6cancel/a6check, `h4_supplement.sh` s2cancel/s2check (`09ef27e3`) | `pq cancel` is refused with "may have reached a node and cannot be cancelled". After reopening, `pq status` shows the same txid, full hash and witness digest. The node's mempool still lacks the held transaction, so cancel and status did not submit it. | None. Qualified below. |
| Restore of a signed or possibly-submitted operation | `a_restore_starts_a_new_retry_scope_and_never_revives_stale_operations`, `every_copy_of_an_exported_artifact_draws_its_own_retry_scope`, `reconciliation_follows_the_node_through_a_reorg_and_distrusts_restored_records` (native); `run.sh` r1 (backup made before any operation: `pq resume` says "no payment operation") | Restore starts a new retry scope. An unsigned operation is abandoned. A restored signed operation is resubmitted only on an explicit `restored` request. A possibly-submitted one may resend only its original bytes. A restored record becomes accepted only on exact evidence: its own output or the selected chain, never spent inputs alone. | Missing: a CLI restore of a backup that holds a possibly-submitted operation. **Added** in `run.sh` la1/la2/la5: a backup exported while the operation is possibly submitted is restored into a clean profile. It shows the operation `[restored]` with the same txid, full hash and witness digest; `pq resume` there reports accepted with `attempts=1`. A restored *signed-only* operation through the CLI stays native-only, for the reason given in the first row. |
| Lost preparation handle | `an_operation_is_bound_to_its_intent_and_its_change_key` (a retry of the same operation resumes it with the same change key), `h2_lost_reservation_acknowledgement_recovers_the_same_key`, `lost_acknowledgement_after_replacement_is_uncertain_until_reopen` (native, real store) | A lost write acknowledgement locks the session until reopen. The reopened profile shows what is on disk and reuses the same reservation. | None at the backend. A CLI kill before the marker is not exercised. |
| Lost acknowledgement, held before the node | `run.sh` a5–a8, `h4_supplement.sh` s1–s4 | The marker is durable and the frame never reaches the node. After the kill the operation is possibly submitted, and a second payment is refused. `pq resume` sends identical bytes: the node's mempool witnesses equal the saved digest. | None. |
| Lost acknowledgement, **accepted by the node** | none before #58 | — | **Added**: `run.sh` la0–la5 (below). |
| Changed intent or fee | `an_operation_is_bound_to_its_intent_and_its_change_key`, `a_send_all_has_no_change_and_spends_exactly_its_total`, `coin_control_is_confirmed_with_the_intent_and_survives_storage` (native) | A changed amount, destination or fee envelope cannot continue an operation. A fee above the envelope, or change to any other key, is refused at signing. Signed bytes are never replaced. The send-all total and coin-control inputs are part of the intent. | Missing: proof through the CLI that a new fee envelope cannot bypass an unresolved payment. **Added** in `run.sh` la1: `pq send` with the same destination and amount and a doubled max fee is refused as "unresolved payment", and no operation is created. |
| Concurrent confirmation | `concurrent_operations_cannot_share_inputs_or_change` (native), `h2_concurrent_last_key_reservation_commits_once`, `second_writer_in_process_is_refused`, `second_writer_process_is_refused_while_the_first_holds_the_profile` (real store, real second process) | Two operations cannot reserve the same input or change key. Two concurrent reservations of the last key commit exactly once. A second CLI process, or a second in-process writer, cannot open a held profile, so one profile confirms one command at a time. A duplicate intent is refused under the same writer (`matching_unresolved`): `run.sh` a6/la1, `h4_supplement.sh` s2 and the native `the_send_gate_*` tests. | No test races two same-intent `pq_send` calls inside one process. The supported client cannot issue them, because each process takes the profile lock and runs one command at a time. Recorded as a limitation; no test was added. |

**Node-accepted lost acknowledgement (`run.sh`, after p3).** A proxy (`hold_proxy.py … drop-reply`) forwards Alice's submission to the node, then drops everything the node sends back on that connection. Before the wallet runs again, `observe.py mempool-all` must show exactly one new mempool transaction paying the amount. The CLI is then killed; its transcript must hold no `submitted: txid=` acknowledgement.

After restart, `pq status` shows the operation possibly submitted. Its txid, full hash, witness SHA-256, inputs, change output and fee equal the node's mempool entry, and `attempts=1`. `pq send` with the same intent is refused, both at the original fee and at a doubled fee. No operation is created and the saved line is unchanged.

A backup exported then restores the same operation `[restored]` into a clean profile. `pq status <op>` reconciles it to `submitted` from the node's mempool. After mining, `pq resume` from the original profile and from the restored one both report accepted, with the same bytes and `attempts=1`: no resubmission.

The node shows the recipient's only output, `<txid>:0` with the exact amount. The selected chain accepts the transaction, and no mempool transaction spends its inputs. `hold_proxy.py` without a mode keeps the held-before-node behavior used by the existing cases.

**#58 qualification record (code `39aff3ea`, which is the last code change; later commits on this branch change documentation only).** [Wallet Stage B 48342941835](https://github.com/qaspa-org/qaspa/actions/runs/48342941835) (job 148442147640) concluded success on `39aff3ea986505a92963a2d40dde38f52c24270f`. Artifacts: `wallet-stage-b-39aff3ea…` and `wallet-h4-39aff3ea…`.

- Native tests: `--lib` ran 246, 246 passed, 0 failed, 0 ignored. `--test pq_payment` ran 6, 6 passed.
- Rehearsal (`wallet/e2e/run.sh`): `== PASS`.
  - Held submission p2 `7c788bd3…72ffdf`: cancellation refused and bytes unchanged (`a6cancel`/`a6check`), then resumed with the same bytes.
  - Node-accepted lost acknowledgement: operation `910231dac9b6deed-2`, tx `3e197ca490c68447705e0dd4df563cc62ba792b9cc5e8fea586c95c1cc148f2b`.
    - Input: `f8fd084a…b8136:0`. Outputs: 250000000 to the fixture key 5 address and change 4150000000. Fee: 15940.
    - Wallet and node agree on the txid, full hash, witness digest, inputs, outputs and fee.
    - `<tx>:0 = 250000000` is the recipient's only output, accepted on the selected chain. Both profiles report accepted with `attempts=1`.
  - The send-all, watch/restart, reorg and conflicting-reorg regressions passed unchanged.
- Genuine H3→H4, sibling mode: H3 artifact of Mining Network Baseline run 48224576042 at merged #34 head `97a38771b7c398debd0b7f71505522093f624214`.
  - H3 reward: `ab377766…e2c7:0` = 4400000000, coinbase, DAA 2, maturity 10.
  - p1 `a37b7b45…5b1d`: bob 1100000000 + fee 15940 + change 3299984060.
  - B1 covers change `a37b7b45…:1` = 3299984060 and receive `a8fda451…:0` = 550000000.
  - Result: `H4=PASS (sibling mode; Mining run 48224576042; source 97a38771…)`.
- Supplement: `== H4 SUPPLEMENT PASS`, op `5e9c1a089a522ddf-2`, tx `54ee9bd69fed13860475560460c59c70e10eabfe3344daf6a68aac9ae9afc965`. Cancellation was refused (`s2cancel`/`s2check`), and the operation resumed with the same bytes; bob holds 100000000.
- Earlier evidence: Iliya's 20 lines (`09ef27e3`) ran on `ac906524` (first parent `09ef27e3` plus nine documentation files) in run 48329619078 and passed, with the same counts. Run 48323562595 on `09ef27e3` was cancelled by concurrency and is not counted.

**Limitations and NOT RUN:**
- Combined (master) mode H4 was not run here. Its final provenance check is fixed separately in #60 (`0cdcd12c`).
- H5/Services qualification belongs to #55.
- The node-accepted lost-acknowledgement case runs in the rehearsal on the rehearsal chain, not on the H4 chain. The supplement on the H4 chain still covers only the held-before-node case.
- These CLI cases are not exercised: a successful pre-submission cancel, a CLI restore of a signed-only operation, a kill during preparation, and a race between two same-intent sends inside one process.
- `Tests` run 48342941884 failed in `kaspad/tests/newer_db_version.rs` (`newer_db_requires_confirmation_and_preserves_refused_data`: the child exit code was `None`). The change under test does not touch that code, and it passed on `ac906524`.

## Testnet consumer contract (preparation in #58)

The owner (C/N) supplies one versioned Public Testnet profile ([QASPA_MVP.md, "Public Testnet — owner-approved execution split"](../QASPA_MVP.md)). The Wallet consumes that profile and does not define a network, genesis, chain ID, address format or signing domain of its own. Until the profile lands, the only PQ profile is the controlled `pq-devnet-1` (`pq_devnet_params()`); nothing here qualifies a Testnet.

**Inputs the Wallet needs from the owner's profile.**

1. One Core `Params` value for the Testnet, exported by Core like `pq_devnet_params()`. The Wallet reads these fields from it: `net` (network id), `genesis.hash`, `pq_chain_id` (the immutable chain ID and the PQ signing domain) and `coinbase_maturity()`.
2. The compact PQ address binding for that network: a `Prefix` and its string form, returned by `Params::prefix()` for the profile, and accepted by the address type together with `Version::PubKeyMLDSAHash`.
3. The node identity a Testnet node advertises in `GetServerInfo`: `network_id`, `pq_chain_id`, `genesis_hash` and the shared `PQ_PAYMENT_CONTRACT_VERSION` (admission revision 2 for signed native payloads). `GetServerInfoResponse::verify_pq_identity` must accept that profile. Admission revision 1 nodes are incompatible; the ML-DSA signing format/context, keys and output/witness representation remain version 1.
4. The node selection and data directory for the profile (today `kaspad --pq-devnet`, data network `qaspa-pq-devnet-1`), and the wallet `network <id>` value that equals the profile's `net`.
5. For H2/H4 evidence: the profile's chain ID and genesis hex, its coinbase maturity, a payment corpus (`testing/fixtures/pq_payment_v1.*`) for the profile's chain, and an H3 receipt that names the profile.

Admission revision 2 also binds the node's `pq-profile` disk marker. Current binaries
refuse retained revision 1 node directories without changing them. Matching binaries
alone do not qualify reuse of an old H3 snapshot or operational pilot database:
that requires an explicit, tested retained-data upgrade/import, not implemented in
this increment. Keep historical directories and receipts with their original source;
qualify the current candidate on separate disposable state. The unchanged wallet
key and signing formats do not establish node-database compatibility.

**How the Wallet consumes them.** `wallet/core/src/storage/payment_keys.rs` `pq_profile()` is the single lookup. To consume the owner's profile, replace its one line. Every other Wallet binding reads that lookup:

| Binding | Where it is enforced |
|---|---|
| Key batches, and the destinations derived from them, are bound to the profile's chain ID; the batch digest commits to that chain | `payment_keys.rs` `prefix_for_chain`, `KeyBatch.chain`, `batch_digest`, `generate_batch_with`, `validate` |
| A backup, a restore or the opening of a profile bound to another chain is refused | `validate()` in `LocalStoreInner::try_load` and `try_import` (`storage/local/interface.rs`); `verify_restored_batch` compares chain and digest |
| The wallet's own network setting must equal the profile's `net` | `payments.rs` `check_pq_network`, called from `pq_verify_node` |
| The node must advertise the profile's network id, chain ID, genesis and contract, and be synced. This is checked before every scan, submit and reconcile, and on every watch connection and reconnect | `payments.rs` `verify_pq_server_info` and `pq_verify_node`; `open_watch_client` |
| `pq send` and `pq send-all` accept only the profile's prefix with the compact PQ version | `payments.rs` `check_pq_destination` |
| The signing domain is the profile's chain ID; maturity is the profile's coinbase maturity | `PqPaymentSigner::new(chain_id()?, …)` and `params().coinbase_maturity()` in `payments.rs` |

**Wrong-network regression tests (native `--lib`).** These use only networks that already exist:

- `a_node_of_another_network_is_refused` refuses ordinary devnet, simnet, testnet and mainnet nodes, and a node that claims the profile's chain under another network id.
- `a_wallet_set_to_another_network_is_refused`.
- `a_destination_of_another_network_is_refused` refuses mainnet, testnet, simnet and devnet addresses.
- `a_backup_bound_to_another_chain_is_refused_by_import` imports the H2 backup re-bound to a chain ID one bit away from the profile's, with its digests recomputed. That chain ID is a test value, not a network definition.
- Existing tests: `a_watch_connection_to_another_chain_is_refused_before_any_subscription_and_stopped`, `every_watch_reconnect_revalidates_its_peer_and_every_end_stops_the_client`, `watch_connection_identity_rejects_wrong_chain_genesis_and_unsynced_peer` and the "unknown chain" case of `payment_keys` validation.

**Rerun when the profile lands.** Rerun on the exact profile revision, on Linux x86_64 in Wallet Stage B:

- `cargo test --release --locked -p kaspa-wallet-core --lib` and `--test pq_payment` (the latter needs the profile's corpus).
- `wallet/e2e/run.sh` (identity, payments, backup/restore, lost-acknowledgement retry, reorgs, spend after recovery).
- A new H2 (`wallet/e2e/h2_payout.sh`). The current H2 backup is bound to `pq-devnet-1` and is refused by design on any other profile.
- `wallet/e2e/h4.sh` through `h4_from_artifact.sh`, and `h4_supplement.sh`, on the owner's H3 for the profile.

The constants those scripts carry today are data, not logic, and change with the profile:

- the `CHAIN`/`GENESIS` hex and the maturity of 10 in `h4.sh`;
- the `qaspa-dev1` address pattern;
- `network devnet` in `lib.sh` and `h2_payout.sh`;
- `--pq-devnet` in the node start lines;
- `"network": "pq-devnet-1"` in the H2 fixture.

**Limitations.**

- One wallet build consumes one PQ profile. A wallet holding batches of two profiles is unsupported, and is refused at open.
- `pq-devnet-1` and ordinary devnet share the network id `devnet`. Only the chain ID and genesis in the node identity tell them apart.
- These Core/Network definitions must change before a Testnet profile can work at all; the Wallet does not change them:
  - `Params::prefix()` returns `Prefix::PqDevnet` for every profile with a chain ID.
  - The address type ties the compact PQ version to `Prefix::PqDevnet`.
  - `verify_pq_identity` requires `NetworkType::Devnet`.
  - `PqPaymentSigner` (`signer.rs`) and the compact PQ change check in `generator.rs` accept only `Prefix::PqDevnet`.
  - `get_consensus_params_by_address` (`tx/consensus.rs`) maps only `Prefix::PqDevnet` to the PQ params.
  - The node's PQ profile flag, its data directory name and the loopback-only `AddPeer` rule are `pq-devnet-1`-specific.

## Allowed paths and ownership

| Surface | Owner and permitted work |
|---|---|
| `wallet/core/src/storage/local/{wallet,payload,cache,interface}.rs` | W: one authoritative encrypted snapshot, cache conversion, actual durable commit, export/import |
| `wallet/core/src/storage/interface.rs`, `wallet/core/src/storage/keydata/data.rs` | W: minimal typed key/storage API and coverage interpretation after the C contract |
| Selected ordinary account records | W: consume the shared allocator; name exact files in the implementation PR |
| `wallet/core/src/encryption.rs` | W: inspect and adapt only a required reviewed storage boundary; no new crypto scheme |
| `wallet/core/src/tx/generator/{generator,pending}.rs`, transaction record adapters | W in the later payment slice, with C interface review; do not edit these concurrently with C |
| `wallet/core/src/utxo/scan.rs`, UTXO processor, `wallet/core/src/api/**`, selected CLI/RPC bindings | W in restoration/client slices; declare the exact binding files and source dependencies |
| `crypto/mldsa/**`, output/address/script rules, `wallet/core/src/tx/generator/signer.rs`, transaction mass rules | C; W consumes agreed APIs and supplies key lookup, never invents cryptographic behavior |
| Shared manifests, lockfiles and generated bindings | One named integration/source owner; request the narrow change instead of making parallel edits |

One writer owns each shared source file per change and one process owns each active native wallet profile. Agree file handoff before a second lane edits it.
Specifically, C owns initial resource/signing integration in `wallet/core/src/tx/generator/generator.rs`; transfer that named file to W with the actual primitive/source revision and method/error contract before W's payment-workflow edits. Include `wallet/core/src/tx/generator/pending.rs` in that transfer only if C also changes it; otherwise W owns its operation work from the start. This does not transfer the whole directory: `wallet/core/src/tx/generator/signer.rs` and `wallet/core/src/tx/mass.rs` remain C-owned, with later changes coordinated through C.
W owns authoritative wallet snapshot/cache changes; optional transaction-history files remain derived and cannot bypass its reservation/commit boundary.
The inspected sync change to `storage/local/interface.rs` only substitutes the test executor in two tests; refresh this observation against the actual parent before editing.
Applicable Qaspa PR #20 secret-lifetime and generator changes require an adopt/adapt/defer decision through C/foundation. Do not reimplement their fixes independently or import that entire PR for wallet storage.

**Excluded:** payment-consensus design; a new database; distributed coordination; generic migration/provider/event frameworks; new PQ derivation; mandatory backup cloud; graphical/mobile/hardware clients; invoice/A implementation; RBF, fee bump or on-chain abandon.
Wallet RBF remains outside first B under the existing prioritization rationale. Fast intended blocks do not prove a send arrived; durable uncertainty and safe retry remain required.

## Required inputs and independent continuation

Record received revisions in the existing handoff receipt. A missing field blocks its dependent operation, not every activity in this card.

| Required field/artifact | Producer | When it blocks | Work that continues independently |
|---|---|---|---|
| Exact implementation source/build refs and accepted adjacent changes | Foundation / H0 | Claiming compatibility or qualification for a build | Inspect selected files; map existing storage, cache and exports |
| Linux x86_64 local filesystem/profile location and selected existing storage-crypto profile | Linux target is selected; W records concrete primitives/profile | Claiming the actual lock/replace/durability guarantee | Begin native inspection and writer implementation now; no wait for another OS decision or cross-platform promise |
| New-B key tuple: material kind, encoding version, suite, exact length and canonical public reconstruction | C / P0-05, consumed by P0-11 | Freezing typed key storage/export bytes | Implement independent locking/atomic storage behavior with disposable existing records |
| Key creation/reconstruction/validation and signer key-lookup API; explicit errors and secret ownership | C with W / P0-05/P0-11 | Real typed-key generation, import validation and signer integration | Map payload/cache; prepare allocation and export verification assertions |
| Expected chain identity, owner/account association, output/address version and public commitment vectors | C / H1, P0-11 | Exposing a real destination or accepting imported key interpretation | Prove the generic durable barrier without asserting payment compatibility |
| Exact changed record versions, authenticated placement and supported legacy-import/downgrade boundary | W + C / P0-11 | Persisted schema/import implementation | Inspect current versions; preserve original recovery artifacts |
| Independent-copy custody policy and verification meaning | W within selected client/profile scope | Marking a batch covered for outward allocation | Commit an uncovered batch and test failed export; no exposed fresh key |
| Candidate inventory/operation/snapshot bounds and measurement method | W within P1-04/05; C supplies actual key representation | Bounded implementation and capacity behavior | Measure disposable snapshots; final measured limits can close before release |
| Real signer, frozen message/modes, destination/output builder, transaction identity/full-byte semantics | C / P1-01/02 | Preparing a production send or asserting same-byte retry identity | Durable operation record and cancellation tests with clearly disposable fixtures |
| Supported transaction shapes, populated-prevout requirements, maturity/eligibility, mass/fee API and checked amounts | C/N / P1-02/03, H1/H3 | Constructing/pricing and signing real sends | Client error contract and unbroadcast storage tests |
| Trusted node identity, current-UTXO coverage and actual subscription/snapshot/reconciliation ordering | C/N, W verifies selected RPC | Claiming complete funds discovery or a verified zero balance | Isolated key-set import verification; scan race tests against explicit doubles |
| Real dev reward, outpoint/context, amount and maturity evidence | N / H3 | Funded restore/spend and H4 qualification | All H2 storage, allocator and export/import work |

P0-11 explicitly permits independent atomic-write work before the key-material contract settles. It does not permit guessing that contract.
Prefer the qualified library's agreed independent per-key representation; do not derive the persisted format from an internal Rust object or installed crate version.
Supporting an experimental predecessor representation is an explicit input, not a requirement to support every historical format.

## Mandatory Core cryptographic consumption boundary

Follow the hard gate in [WALLET_GOAL.md](WALLET_GOAL.md#core-cryptography-integration--non-negotiable). The concrete current Core API has been source-checked on #33 `2cf18cb3`: use `kaspa_mldsa::PaymentKey` for independent ordinary B payment keys, `payment_commitment()` / `verify_payment()` for the canonical public authorization checks, and Core's `PqPaymentSigner` for complete transaction signing. The signer is exported from the existing generator module at `wallet/core/src/tx/generator/signer.rs`; C retains ownership of that file and hands W the exact revision/interface before integration. Use the shared Core destination/output and mass/fee implementations and corpus.

The new B storage record is a versioned authenticated envelope around the explicit 32-byte `ml-dsa-seed` v1 / suite 1 material and its owner, account, chain/profile, output and public-commitment interpretation. Reconstruct with `PaymentKey::from_seed()` and verify the public key/commitment before exposure. Do not serialize the `PaymentKey` object, implement crypto locally, use legacy classical signers, turn expanded keys into seeds, or silently regenerate/migrate unsupported keys. PQ transaction signing must fail closed if the Core API, profile, key, prevouts or platform is unsupported.

The current Core payment-key generation/signing target is Linux x86_64, matching this card's initial profile. At the checked revision, `PqPaymentSigner::new()` also accepts only `PQ_DEVNET_CHAIN_ID` (`pq-devnet-1`); this is not production-mainnet support. Other platforms are out of scope until Core support and real tests exist; no classical fallback is permitted. Also keep the claim precise: ML-DSA payment signatures are PQ signatures, but existing wallet-file encryption, password KDF, backup transport and entropy-source assurance are separate properties. Do not call the entire wallet quantum-resistant until those layers have their own review and qualification; do not add a second encryption scheme in W.

Before H2, execute the real Core-key generate → encrypted persist → close/reopen → reconstruct → public-key/commitment match → shared address/output → Core signer → real node acceptance/relay path, plus fail-closed negative cases. Record exact source/corpus revisions and executed assertions. Mocks or a locally duplicated signer/codec do not qualify.

## First assignable task now: the existing native commit boundary

Assign the **writer-only part of P1-04** first. It consumes the selected Linux profile and existing wallet records; it does not require a new PQ schema. Work only in disposable profiles under isolated test directories. Record filesystem/locking assumptions and preserve the original fixture; loss/corruption scenarios never target a user's wallet.

1. Trace the selected `LocalStore::commit` → inner `store` → `WalletStorage::try_store` path, including batching and cache publication. At the inspected source, a batch-mode `commit` may return without writing, while native `try_store` creates/truncates the destination file. Identify the actual durable acknowledgement before changing callers.
2. Implement the smallest native replacement/locking correction within this path. Preserve the declared encrypted representation and ordinary create/open/export behavior; do not add payment-key fields, a second state store or cross-platform support in this slice.
3. Exercise a known existing record A, a replacement B and restart at each meaningful write/acknowledgement boundary. A durably acknowledged B must reopen as B. An interrupted unacknowledged update must preserve recoverable data and report uncertainty where necessary; it cannot silently authorize a fresh payment action from an assumed older generation.
4. Test a second writer, failed synchronization/replacement, lost acknowledgement and stale cache completion through the real native boundary. An injected process interruption tests that boundary; describe the filesystem primitives separately rather than claiming that process termination simulates every power-loss condition.
5. Deliver the patch, the exact supported write/return/reopen behavior and reproducible focused results. This can complete an independent P1-04 slice after the parent merges. **H2 remains open** until real PQ keys, covered export/import and allocation are connected below.

Source-verified starting points on the recorded sync revision are `wallet/core/src/storage/local/interface.rs` (`commit`, `flush`, its existing test module) and `wallet/core/src/storage/local/wallet.rs` (`WalletStorage::try_store`). From repository root, `cargo test -p kaspa-wallet-core --lib storage::local::interface::tests:: -- --list` enumerates that existing module; the same command without `-- --list` runs it. Check that the intended cases actually ran, and add the narrowly required native durability regressions in the owning tests. These commands were inspected, not executed by this planning change, and the existing two interface tests alone do not qualify durability.

W may choose the smallest suitable lock/temp-file helpers and local test seams without reopening product decisions. C owns the new key-material/crypto contract. For the first client, use the existing encrypted file-export/import path and an explicitly recorded independent-copy custody acknowledgement; no new backup provider is implied. Verification of file contents and the user's declared storage custody remain separate facts.

## First slice: durable ownership and early H2 — P1-04

**Start now:** source inspection and native durable-writer work. **Start typed PQ records after:** the exact P0-05/P0-11 tuple, APIs and interpretation are received.

1. Record the selected source/build/platform and map load → cache → save → export/import → password change. Identify encrypted/authenticated fields, deferred commits and any competing metadata writer.
2. Select the existing native Linux lock/replace primitives for the declared local filesystem and isolated profile directory. Hold a stable exclusive profile lock unaffected by replacement of the wallet-file inode; a second writer fails clearly.
3. Serialize short commits through one wallet boundary. Capture profile/session, operation revision and immutable inputs for asynchronous work; reject stale completion after close/reopen, cancellation or password rotation.
4. Implement encrypted temporary write, required file synchronization, atomic replacement and required directory synchronization. Publish the new committed in-memory state only after the durable acknowledgement.
5. Preserve a recoverable known-good state. If replacement or acknowledgement is uncertain, stop dependent exposure and reopen/reconcile; do not silently label an older valid snapshot complete/current.
6. Exercise the boundary with disposable existing records before the PQ schema is ready. Do not hold the short state mutex while waiting for user input, backup transport or network I/O.
7. After the C input arrives, extend the existing typed key/payload/cache representation together. Preserve stable owner/account, chain/suite/output association, key-material kind/version and validated public commitment.
8. Implement one bounded independently generated key inventory for receive, change and configured payout. Commit an immutable batch as uncovered; no address or transaction can expose it yet.
9. Export through the ordinary authenticated path, import in isolation and verify the exact recovered key set and interpretation. Bind the coverage receipt to that immutable set and artifact, then record the selected custody acknowledgement separately.
10. Reserve a covered key for one logical operation under the writer and durably commit before returning/configuring/using its destination. An intact retry uses its reservation; a different operation cannot consume it as fresh.
11. On exhaustion or failed replenishment, stop only actions needing a new covered key. Existing ownership, supported use of existing destinations, monitoring and reconciliation remain available.
12. Keep committed or possibly exposed keys. A restored batch with uncertain allocation remains owned/watched and is retired from fresh allocation; a new verified batch supplies new requests.
13. Verify unlock/lock, reopen, export/import and password changes preserve the same typed keys and coverage interpretation. An old backup retains its old credentials until a replacement export is verified.
14. Give N a deliberately configured covered payout destination and public fixture. Reusing that configured payout for rewards needs no fresh key/backup per block and makes no unlinkability claim.

The independent copy must cover the selected device-loss failure domain: a second local file alone is insufficient. Successful decryption/import proves recoverable contents; custody acknowledgement is separate evidence, and neither promises eternal medium availability.
Do not generate a fresh backup for every normal payment. Allocate from the verified bounded batch; replenish only when needed under the same rules.

### Focused acceptance and early handoff

- Interrupt before/after durable replacement, directory persistence and coverage acknowledgement; reopen through the supported recovery procedure with no uncovered exposure or guessed current generation.
- Race two callers for the last covered key, including receive/change/payout setup. At most one reservation commits; the other gets actionable exhaustion.
- Lose the allocation or backup acknowledgement and retry. Recover the same intact reservation or reverify the exact artifact; do not create silent replacement ownership or credit a different batch.
- Test wrong password, truncation/tampering, unsupported schema, conflicting key/public interpretation and low disk space without overwriting the only recoverable original.
- Test profile close/reopen and password rotation while a backup task finishes. A stale result cannot mark a different profile/batch covered.
- Verify every new field survives payload/cache/export/import/password-change round trips. `store()` or a deferred `commit()` success is not sufficient evidence.

Produce **H2**, with exact source/platform, input contract/vector revision, changed files, actual invocations/results, sanitized key-set/artifact references and the covered payout fixture.
Real disposable keys generated and reconstructed through the selected API are sufficient for this early boundary; placeholder keys or mocked import do not qualify H2. Mergeable H2 does not claim funded-loss recovery: the real receive/change/reward restore-and-spend assertions remain open for H4.
No funding cycle is permitted: W produces H2 before funds; N consumes it with C's output builder to produce H3; wallet funding qualification then joins H4.

## Next slice: durable ordinary sending — P1-05, client preparation from P1-07

**Start design/tests:** existing storage and explicit candidate method/error interfaces. **Integrate real sends after:** C's real signer, resource/fee and populated-prevout inputs, plus P1-04 primitives.

1. Use one backend for ordinary receive, balance, send, send-all and status. Keep its minimum authoritative operation/reservation record inside the authenticated snapshot; optional history is not the authority.
2. Reserve eligible owned inputs and covered fresh change under the same writer. Two local sends cannot commit overlapping input reservations independently.
3. Bind one scoped operation handle to the confirmed destination, amount, network and fee envelope. Concurrent confirmation and a lost initial acknowledgement resume the saved operation rather than automatically creating another.
4. Sign the captured confirmed revision through Core's `PqPaymentSigner` with the actual populated prevouts and trusted chain/profile context; use Core's shared builder and resource/mass/fee APIs. Recheck session/revision, finalized shape and actual fee. Changed intent or fee requiring confirmation cannot pass through an old acknowledgement. Never call a Wallet-local signer or use a classical fallback.
5. Durably persist original signed bytes, P0-defined identifiers, input/change associations and operation state before any first broadcast. Keep exact-byte comparison evidence separately where transaction identity does not cover all witness bytes.
6. Serialize pre-submission cancellation and the first-attempt transition. Commit the possibly-submitted marker before RPC, release the writer for network I/O and conservatively handle a crash between marker and call.
7. Treat timeout/lost reply as unknown/pending. Reconcile the original identity and outpoints; any permitted rebroadcast uses identical original bytes, never automatic re-signing, fee/input replacement or a second payment.
8. Distinguish resume from a separately confirmed payment. A separate explicit intent may use eligible unreserved inputs after related uncertainty is disclosed; both independent payments may be accepted.
9. Release reservations only under the documented never-submitted cancellation or definitive reconciliation rule. Rejection or absence at one endpoint does not prove that an earlier submission never propagated.
10. Reject unsupported intermediate transaction shapes before any submission. If the selected supported generator has multiple steps, use its existing journal to retain each original step and truthful partial completion; do not add a new execution engine.

### Focused acceptance

- Interrupt around every authoritative send transition and the RPC call; restart through the actual backend and confirm preservation of exact bytes, original inputs and change.
- Race cancellation with signing completion/first submission; a committed pre-submission cancellation cannot be followed by an unchecked late broadcast.
- Lose preparation and send replies; duplicate/concurrent confirmation within one workflow returns or resumes the same operation, including before the first handle arrives.
- Exercise concurrent independent sends, storage failure, final-fee change, rejection/conflict and reorg. Verify reservation and user-visible status against actual evidence rather than assuming an RPC reply proves final payment.
- Keep unsupported-shape rejection before broadcast; any explicitly supported multi-step flow must preserve an accepted prefix after interruption.

Submit the operation/error contract and test evidence for review by C and the integration owner. Client work may proceed from that stable public interface without a competing send or backup engine.
Use [wallet recovery §5](../details/WALLET_RECOVERY.md#5-linearization-of-operations) and [CF-03](../details/COMPOSED_FAILURES.md#cf-03--unknown-submission-and-a-changing-chain-view) as the detailed authority.

## Next slice: recovery and the selected client — P1-06/P1-07

**Start now:** isolated import/discovery design and client shell against explicit interfaces. **Claim funds completeness after:** real key storage, qualified RPC semantics and actual source identity; funded acceptance waits H3.

1. Reuse P1-04's verified key-set import/export primitive. Restore into a clean directory, preserve the original artifact and require retirement of the controlled previous writer; independent active clones remain unsupported.
2. Recover all covered keys and their chain/account interpretation without changing key bytes or destinations. Retire uncertain allocation, including zero-balance/unpaid destinations, from new issuance.
3. State key, operation/metadata and historical coverage separately. A pre-backed random-key batch may recover funds without containing a later send intent or original signed transaction.
4. Restore surviving outgoing records conservatively under the documented fresh local retry scope. A stale record is not proof of never-submitted state; absent intent/bytes cannot be reconstructed or resent automatically.
5. Register and scan every retained destination using the actual RPC ordering: registration, initial UTXOs, buffered/live notifications, deduplication and final reconciliation. Do not invent an atomic remote snapshot or apply an HD gap window to independent keys.
6. Validate returned outpoints/destinations and expected chain. Reconcile reconnect, restart and reorg; incomplete/unavailable coverage stays incomplete, never a verified zero balance.
7. Distinguish current funds from full historical transactions and lifetime receipt totals. Preserve keys after spending for reorgs and late receipts; disclose remote-query visibility and pruned-source limits.
8. Expose create/open/unlock, covered receive/payout, balance, send/status/resume and backup/restore through one selected CLI/API path. Name the exact included bindings; no new graphical client is implied.
9. Check expected chain/genesis before payment construction. Round-trip addresses and atomic amounts without truncation or lossy conversion; show actionable exhaustion, unsupported-type, locked-key, unknown-send and incomplete-sync states.
10. If the client loses its handle, show saved prepared/pending operations or explicit uncertainty. Ordinary reconfirmation never means a newly authorized second payment; preparation adds no manual step to normal sending.

### Focused acceptance

- Isolated import verifies key identity and rejects invalid interpretation without replacing the sole original. Watch-only imports cannot sign.
- A receipt and reorg during initial discovery, repeated notifications and reconnect converge to one current record per outpoint with honest completeness.
- A key-covered but journal-stale restore neither claims to recover absent original bytes nor automatically pays again. Two sequential restores get distinct local retry scopes while surviving original records remain inspectable.
- Run duplicate confirmation, lost handle/reply and close/reopen through the actual selected client, not only backend mocks or a disabled button.
- Verify old credentials/new-password backup behavior and inventory exhaustion messages; preserve supported existing-key operations without claiming missing independent keys can be regenerated from a master mnemonic.

The first supported client must use the same allocator, send record and scanner. Explorer availability is not a prerequisite for holding keys or signing; any recovery data source must meet its declared coverage contract.

## Funded join — P1-08 and outstanding P1-04/P1-06 acceptance

This is integration evidence, not a reason to serialize all earlier development behind mining or full ASIC qualification.

1. Receive H3: actual dev-chain reward outpoint, accepted context/amount, maturity predicate and real node/build identity. No synthetic database credit or classical faucet substitutes for it.
2. Use production CLI/API to spend legitimate matured funding, including ordinary receive, multiple inputs where supported, change and send-all. Confirm accepted results through an independent node under the chosen chain rules.
3. Start from a verified batch backup, allocate receive/change/reward destinations afterward, obtain their real funds, remove the working copy and restore into a clean profile.
4. Discover and spend the recovered funds through the ordinary path; prove that the earlier batch actually covered each later exposed destination and that uncertain allocation is retired on restore.
5. Run applicable B07/B08/B11/B12 and composed interruption/reorg cases across the real entry points. Preserve original operations when records survive; report limitations when a stale backup lacks them.
6. Give the integration owner H4 evidence and update the existing package/qualification statuses. Keep any absent resource, hardware, crypto-review or source-coverage evidence explicitly open.

C's output builder can reach N before the full signer; W's H2 can reach N before funded restoration. C/N implementation and independent service work do not wait for a complete wallet.
Final B qualification still depends on this money-path join. Separate development concurrency from permission to claim a completed MVP.

## Delivery receipt and review

Each bounded PR states: existing package(s), owner, exact parent/source revision, contract/corpus revision, included platform/client and changed-file ownership.
Include the relevant H2/H4 receipt: received inputs, produced behavior, actual test invocation/result, sanitized artifacts, exclusions, consumer's first assertion and remaining prerequisite.
Use disposable keys for public fixtures. Do not publish production secrets, passwords, private backup locations or customer metadata in commits, logs or receipts.
Record **Defined**, **Implemented** and **Qualified** separately in the existing execution/progress mechanism. Documentation, compilation and a tiny import fixture are different evidence from restart/device-loss/reorg qualification.
After a contract or parent change, identify the affected evidence and rerun those checks. Do not restart unrelated completed work or hide a missing gate behind an aggregate green result.

## No-go conditions and rework triggers

| Condition | Required response |
|---|---|
| Key material tuple/API, chain/output interpretation or supported import policy is missing | Stop dependent typed encoding/exposure; continue independent writer work and request the exact C input |
| Parent/source or PR #20 disposition changes shared semantics | Reconcile affected files/contracts once with foundation; retain unaffected evidence |
| Cache/deferred commit, metadata writer or optional history can bypass authority | Route the required mutation through the existing snapshot/writer; do not create a second authority |
| Native lock, rename or durability behavior is unqualified for a target | Keep support limited to the declared target; establish that platform's actual behavior before claiming support |
| Backup custody is only same-device storage, or the verified key set differs | Keep the batch uncovered for the required failure domain; fix verification/custody before allocation |
| New snapshot uncertain/damaged or an older copy is restored | Preserve originals and available keys; report recovery limits, retire uncertain allocation and reconcile |
| Original send outcome/record is unavailable | Preserve ambiguity; no automatic second payment or guessed reconstruction; explicit separate intent is a different action |
| Snapshot/key inventory growth exceeds measured bounds | Stop new issuance safely, preserve keys/monitoring and re-estimate the scoped cost; never delete old spending authority to fit |
| RPC cannot establish current-funds completeness or expected identity | Report incomplete/wrong-source status; do not claim zero balance or successful recovery |

Do not change suite/security claims, derive seeds from expanded bytes, regenerate replacement keys during migration, or add A/RBF to resolve an implementation inconvenience.
Resolve bounded implementation choices in their assigned package; bring a material scope/guarantee change to C/integration with concrete impact rather than silently weakening acceptance.

## Existing estimates, not a new budget

These are the provisional Phase 1 estimates for changed handwritten implementation plus focused tests/configuration. Subdividing delivery does not add their amounts again.

| Existing package | LOC | Complexity /10 | Estimate confidence /10 |
|---|---:|---:|---:|
| P1-04 durable keys and covered inventory | 650–1,250 | 8 | 6 |
| P1-05 payment workflow | 400–850 | 7 | 6 |
| P1-06 backup/discovery | 450–900 | 8 | 5.5 |
| P1-07 CLI/API | 250–550 | 6 | 6 |
| P1-08 integrated qualification | 450–900 | 8 | 5 |

The plan gives no separate LOC estimate for the pre-contract atomic-write portion. P1-08 counts integrated scenario work, not another copy of package tests.
Scores are planning judgments, not security probabilities or a promise of autonomous completion. Re-estimate after the selected storage/key prototype and durable timeout-recovery integration; preserve the required recovery guarantees.
