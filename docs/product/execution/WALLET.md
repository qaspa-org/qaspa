# Wallet execution: durable ownership, ordinary payments and recovery

**Owner:** W, assigned to a person when implementation starts. C owns the payment/crypto contract; C/N and the integration owner assemble the money path.
**State (7–8 December 2026):** implemented in Draft PR #37 (`mvp/wallet-storage`); H2 produced and consumed by Mining #34; **H4 PASS** on Mining's current exact-head H3 (Mining Network Baseline run 47949567970 at #34 head `4373de7a`) in Wallet Stage B CI run 47967625138 at Wallet `53878113`, with the H4 supplement and retained H4 handoff; earlier local H4 PASS on run 47915825074 (`af0289a5`). See the status table below; PR #37 holds the exact receipts, SHAs and test counts. H1 is not frozen by this document.
**Historical source intake:** sync parent `f9e14aa70fd548a9c395a0ebe8804e12ce4c8e4b`; master/product intake `a306bbc0cf11716c99c99d6bceb938d136a7d2e0`. These are provenance, not the active dispatch base. **Dispatch snapshot checked 7 December 2026 immediately before this clarification:** #29 `dfa15046`, Core #33 `2cf18cb3`, Mining #34 `7105226f`, Services #35 `3bc6b416`. Revalidate live PR heads and the actual `mvp/core` branch before creating or updating the wallet branch.
**Branch when implementation starts:** `mvp/wallet-storage`, based on `mvp/core`; the foundation targets `sync/rusty-kaspa-integration`. Wallet is reviewed as a child, not merged back into either parent branch.
**Initial execution profile:** native Linux x86_64, controlled local/dev network and separate data directories. W selects and records the actual local filesystem/lock primitives within this profile; public launch and additional-platform support are outside this assignment.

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

### Current status (Wallet PR #37)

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

These are subdivisions of existing packages, not new backlog IDs or additional phases. Cut PRs at observable behavior; one slice need not mean one PR per substep.
Review the first wallet PR against `mvp/core` while the parents remain open; do not merge it into `mvp/core` or the synchronization branch.
After #29 and core merge, the integration owner coordinates rebasing/retargeting the wallet PR to current `master`. Verify that its diff contains only its own intended changes, including after a parent squash/rebase, and rerun affected checks.
The bounded H2 slice can then merge on its own acceptance and repository review/checks without waiting for H3 funding or H4. The later funded P1-04 acceptance remains open; early H2 does not mark the full package qualified.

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
