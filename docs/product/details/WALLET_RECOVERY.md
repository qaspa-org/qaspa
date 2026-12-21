# Wallet Ownership, Durable Operations and Recovery Contract

**Status:** Detailed implementation proposal and qualification requirements. No storage fix, runtime recovery result or cryptographic assurance proof is claimed.

**Scope:** The existing P1-04–P1-07 shared wallet work and P4-01–P4-06 invoice additions. P1-08/P4-07 qualify their integration. These details add no work packages, database, backup service, HD derivation or separate payment engine.

**Read with:** [Phase 1](../phases/PHASE_1_PQ_WALLET.md), [Phase 4](../phases/PHASE_4_PRIVATE_RECEIVE.md), [decision register](../DECISION_REGISTER.md), [qualification](../QUALIFICATION_PLAN.md) and [upgrade compatibility](../UPGRADE_COMPATIBILITY.md).

**13 December owner amendment:** [pre-Mainnet root wallet](../execution/PQ_ROOT_WALLET_PLAN.md) is approved in goal/timing; exact KDF, storage, discovery and continuation require qualification. The independent-key contract remains applicable to Testnet/legacy. Never relabel old random keys, weaken original retry guarantees or create another encrypted authority.

## 1. The implementation choice

Keep the minimum authoritative ownership and operation state in the wallet's existing authenticated encrypted snapshot. Use its existing key/account abstractions and extend its versioned payload/cache together. Continue using the existing transaction-history store for derived history and presentation; it is not the sole authority for whether a key was exposed or a payment may have been broadcast.

One native wallet profile has one active writer. Its short serialized commits order allocation, cancellation, finalized transaction preparation and first submission. Signing, backup transport and network waits may occur outside that short commit section, but their results must be checked against the current profile/session and operation revision before they can change state. A local lock does not coordinate copied wallets on other devices.

B already owns covered random-key inventory for receive, change and payout destinations. A adds an invoice record pointing to those same keys. A user with a trusted live B inventory and sufficient verified coverage can enable invoices without a new account, coin transfer or redundant backup. Restoration of uncertain allocation state is a different operation: retain all old keys and use fresh covered inventory for new allocations.

Record names below are logical implementation contracts, not frozen Rust structs, serialized field numbers or a new object framework. P0's payment contract remains authoritative for cryptographic bytes and transaction identifiers. Choose actual versions, bounds and platform primitives in the implementing PR; no numerical default is invented here.

## 2. What the inspected storage actually provides

Source baseline: [master `66aef64f`][base]. Reconcile these observations with the selected implementation SHA before coding.

| Existing surface | Observed behavior | Required consequence |
|---|---|---|
| [WalletStorage][wallet-storage] | Contains encrypted `payload`, outer metadata/title/hint and optional transaction data; native `try_store` creates/writes the target file | Do not assume every field is confidential/authenticated or that method success proves atomic durable replacement. Put security-relevant ownership/operation state inside the authenticated payload. |
| [Payload][payload] and [Cache][cache] | Payload carries keys, accounts and address book; cache conversion reconstructs that payload | New fields must survive load, cache conversion, save, export/import and password change. A field added only to the serialized type can disappear on the next cache round trip. |
| [Local interface][local-interface] | Key `store` changes the cache; `commit` defers persistence in batch mode; `flush` resumes it | A fresh-key/exposure barrier needs a confirmed durable commit, not merely an `Ok` from a deferred commit or cache update. |
| [Export interface][storage-interface] and [local export][local-interface] | `include_transactions` exists as an option, but the inspected `try_export` ignores options and passes `None` for transaction data | Do not claim that an ordinary current export contains the later send/history journal. Recovery guarantees must be checked from actual exported contents. |
| [Native transaction store][history-store] | Transaction records are separate files; inspected write calls supply no encryption secret | Do not place private invoice labels, ownership mappings or the sole authoritative outgoing record in an assumed encrypted history note. Reuse this store only under its demonstrated privacy/export contract. |
| [Outgoing history record][history-record] | Can contain a transaction and its amounts/UTXOs | Useful data may survive there, but this is not proof of atomic pre-broadcast persistence together with key reservations. |
| [Pending transaction][pending] | A one-shot in-memory flag guards submission; the shown RPC error branch cancels outgoing UTXO tracking | Reconcile the real error taxonomy and lifecycle when adding durable retries. Transport ambiguity must not inherit unconditional reservation release; an in-memory guard does not survive process loss. |
| [Address-set scan][scan] | Registers addresses and queries UTXOs under the wallet notification boundary | Extend the existing path; its local lock does not establish an atomic remote chain snapshot or complete historical transaction retrieval. |
| [Encryption implementation][encryption] | Provides the existing encryption/KDF containers; storage headers and outer metadata have distinct placement | Pin/review the selected dependency, KDF/encryption profile, bounds and credential assumptions. The PQ signature claim does not establish backup confidentiality or password strength. |

These are source observations, not a reproduced exploit or a completed platform audit. The minimal change is a small authoritative payload extension and a qualified persistence boundary, not replacement of the storage subsystem.

## 3. Minimal logical records and ownership

### 3.1 Authoritative encrypted snapshot

| Logical record | Minimum information and invariant | Lifetime / owner |
|---|---|---|
| Profile control | Stable wallet/account association; expected chain/profile; supported schema/contract interpretation; local recovery/retry scope; committed sequence; next local operation sequence | Wallet storage owner. Renaming a file does not change spending authority. Sequence values order a trusted local lineage; they are not proof against an old valid snapshot being substituted. |
| Payment key | Existing key handle, typed PQ secret representation or authenticated secret reference, canonical public-key/commitment check, chain/suite/output interpretation, owner/account and batch association | Retain while its destination may receive funds, including after spending or expiry. A watch-only record is explicitly separate and cannot satisfy signing or secret-backup coverage. |
| Key allocation | Available, reserved for a particular operation, retained/possibly exposed, or retired from new allocation; optional local purpose | Shared by B receive/change/reward and A invoice calls. Each key has at most one fresh-allocation owner. An intentionally configured existing payout address can receive many rewards. |
| Covered batch | Immutable member-key set and its interpretation; locally committed generation; references to verified covering artifacts | No new keys are appended to an already acknowledged coverage set. A later batch needs its own verified coverage. |
| Coverage receipt | Exact artifact identity/digest, recovered key-set identity, chain/suite/schema interpretation, verification result and credential-generation reference; separate declared custody acknowledgement/status | Evidence for the stated recovery policy. No password, raw secret or private backup locator belongs in public telemetry. A receipt is not a promise that the medium will exist forever. |
| Active send operation | Scoped handle, immutable confirmed intent, input reservations, covered change-key reference, operation revision, finalized signed bytes and P0-defined identifiers when ready, submission-attempt state, latest reconciliation reference | Remains authoritative while outcome is unresolved. Actual transaction bytes and their interpretation are mandatory before first submission, even when optional history export is disabled. |
| Invoice operation — A | Scoped handle, canonical intent, assigned key, immutable canonical invoice bytes, local administrative state and metadata-coverage boundary | Same writer and snapshot as the reservation. Payment observations are separate; cancellation does not revoke a destination. |
| Retention/recovery control | Which handle ranges/scopes remain answerable, which have been retired, and any unresolved recovery/coverage limitation | Prevents a compacted or restored missing record being interpreted as a new request. Keep small; no permanent event log is required. |

Sensitive associations and integrity-critical interpretation belong inside authenticated encryption. Existing public outer metadata may remain for harmless display, but it must not override the authenticated key owner, chain, coverage or operation. Verify any repeated outer/inner identifiers consistently. Do not invent a second encryption layer or new crypto algorithm merely to organize these records.

Keep key handles as lookup identifiers, not proof of ownership. Import must reject a conflicting handle/owner/commitment interpretation rather than overwrite a different key. Validate the actual key pair and destination using the selected library and canonical payment contract. Do not infer that a mnemonic/master record can regenerate unrelated random payment keys.

### 3.2 Derived, cached and optional data

| Data | May be rebuilt or omitted from a minimal funds backup? | Limit |
|---|---|---|
| Current UTXO/balance cache | Yes, from a qualified source for all recovered destinations | The source must cover current funds; a missing/incomplete answer is not a verified zero. |
| Public accepted transaction history | Potentially, from the declared historical source/range | A current-UTXO query cannot reconstruct already spent receipts or complete historical invoice totals. |
| Confirmation/maturity and received totals | Derived from accepted observations and selected context | Do not persist a permanent `paid` truth that survives a reorg incorrectly. Preserve the observation/coverage needed to explain the displayed total. |
| Customer labels, requested amounts and invoice-to-customer association | Optional only with an explicit metadata-loss consequence | Not reconstructible from chain data. Key recovery does not imply these records are recovered. |
| Original unresolved outgoing operation | No, for the promised restart/retry guarantee | Keep it in the authoritative snapshot. A backup predating it may still recover funds keys but cannot promise recovery of that intent or original bytes. |
| Address/watch set | Rebuild from retained key records | Include all covered keys after uncertain restoration, not only addresses that currently have funds. |
| Scan cursor/checkpoint | A resumable optimization with chain/view/coverage meaning | A stale or unsupported cursor triggers supported reconciliation; it never permits dropping keys or skipping an unknown range while claiming completeness. |

The export result must state its **key coverage**, **operation/invoice metadata coverage** and **optional historical coverage** separately. There is no single all-purpose “backup complete” bit. Default funds recovery remains usable without requiring a full explorer archive in every backup.

### 3.3 Key material format and dependency transition

**Close in P0-05/P0-11 before P1 storage bytes are frozen.** C supplies the selected crypto encoding and reconstruction/validation API; W supplies its versioned authenticated storage/export mapping. Choose one representation for newly generated B keys, with explicit material kind, encoding version, suite, exact length and canonical public-key reconstruction. Prefer the qualified library's independent per-key seed representation. Never serialize an internal Rust object or infer material kind from the installed crate version. A seed belongs to one independently generated payment key and cannot regenerate later inventory.

The [wrapper inspected at `372ee33e`][current-keypair] generates a seed, stores `to_expanded()` bytes and discards the seed. Its length/level checks alone do not establish public/private correspondence. Stable [ML-DSA API documentation][stable-expanded] prefers `from_seed` and warns that the deprecated expanded-key decoder does not validate the material and can panic on malformed input. This is a source/API finding, not a reproduced exploit or a qualified migration.

Specify the supported legacy-import boundary separately. Do not recover a seed by truncating expanded bytes, assume the original seed is reversible, or generate a replacement key during migration. Unsupported/malformed material fails before exposure and leaves the recoverable original intact. Supporting an experimental predecessor format is an explicit compatibility requirement, not an automatic obligation to support every historical representation. Any supported import uses a reviewed validation path and preserves the same canonical public key, destination commitment and spending authority.

Keep small disposable-key continuity fixtures for each supported dependency/storage transition: decode or reconstruct, check the public key/commitment, save/export, reopen/import, then sign/verify under the selected contract. Include conflicting key/public data, unknown kind/version/suite and malformed input rejection. Reuse the existing corpus/storage tests and retain a known-good recovery copy until success; no new provider framework or simultaneous production secret formats are required without a concrete compatibility need.

## 4. One writer, short commits and late results

### 4.1 Native profile ownership

1. Resolve the supported profile location and acquire the platform's exclusive profile lock before opening it for mutation. Use a stable lock object unaffected by atomically replacing the wallet file; locking only the replaced inode is insufficient as an implementation design.
2. Hold that process/profile ownership until all write-capable tasks are stopped and the profile is closed. A PID file or timestamp alone is not authority to steal a live lock. Qualify the selected OS/filesystem primitive; do not claim network shares, browser tabs or another platform are supported without their own demonstrated equivalent.
3. Within that ownership, serialize short state-changing operations through one existing wallet coordination boundary. It covers account/key allocation, metadata saves, password change, rename/migration, send preparation/cancellation and invoice publication. No bypassing “metadata-only” writer may overwrite a newer authoritative snapshot.
4. Give the open profile session an in-memory generation/token. Every asynchronous task captures the profile/session, operation identity/revision and relevant immutable input. Before applying a result, reacquire the short writer and confirm those bindings still match.
5. Close/lock/recovery or password rotation invalidates affected outstanding work. A late signer, backup acknowledgement or RPC response must not mutate a reopened different profile, revive a cancelled operation or mark another batch covered. Network acceptance may still be observed later through reconciliation.
6. Do not keep the short state mutex held while awaiting RPC, user input or backup transport. CPU signing may operate on an immutable captured draft; its result becomes authoritative only after revision and confirmation checks under the writer.
7. File/profile rename must preserve exclusive ownership of source/target and auxiliary storage. The first client may require close/reopen for rename rather than inventing live lock migration. Test the actual supported path; a stale process cannot continue writing the old location after a successful handoff.

Only the process holding the actual lock may write the profile. If lock ownership becomes uncertain, stop new writes/exposure, preserve state and reopen through the supported recovery procedure. This is local fencing, not a distributed lease system. A copied profile on another device remains outside the single-writer guarantee even if both files decrypt correctly.

### 4.2 Commit boundary

Use the existing snapshot representation with a platform-qualified replacement procedure:

1. Under the writer, validate the intended transition against the last committed state and build the next coherent snapshot. Keep the last committed in-memory view distinguishable from an uncommitted candidate.
2. Serialize and encrypt the complete authoritative set with bounded allocation and the selected reviewed storage crypto profile. Do not expose keys or start network effects from candidate state.
3. Write a temporary file on the supported same-filesystem path, complete the required file flush/synchronization, validate the candidate as required by the chosen procedure, then replace the authoritative file atomically.
4. Complete the platform's required directory/persistence synchronization before reporting a durable acknowledgement. Keep a known-good recovery copy according to the tested procedure; rotation of that copy is itself ordered and must not delete the only valid current state.
5. Only after this durable point publish the new in-memory committed generation and allow its dependent outward action. A deferred batch-mode `commit` cannot satisfy this barrier; use an explicit durable flush/barrier and prove it actually persisted.
6. If replacement may have occurred but the durability acknowledgement is lost or fails, do not continue from either guessed state. Preserve candidate/prior files and reopen/reconcile. Treat exposed or possibly submitted operations conservatively.

Do not implement a multi-file transaction between the wallet and optional history store. Commit ownership/operation authority in the snapshot first; update derived history afterward and repair it from authoritative records/chain observations if interrupted. History failure must not free input/key reservations or change whether a transaction may have been sent.

## 5. Linearization of operations

“Linearization” here means the one committed transition that decides the local race. It does not imply atomicity with a remote node or backup device.

| Operation | Authoritative commit | What becomes permissible afterward |
|---|---|---|
| Generate batch | Keys, interpretation and immutable member set committed as uncovered | Export/verify that exact set; no fresh-key exposure yet. |
| Acknowledge coverage | Verified artifact/key-set association and declared custody result committed after checking the task's captured batch/profile | Allocate keys actually covered by that receipt. A stale acknowledgement cannot cover a later batch. |
| Reserve receive/payout/change key | One available covered key bound to an operation | Return/configure/use that destination for that operation; no second caller can reserve it as fresh. |
| Reserve send inputs | Eligible input set and change reservation bound to a send draft | Sign that immutable revision; no competing local send can reserve those inputs. |
| Accept signing result | Recheck current operation/revision/confirmation and persist complete signed bytes/identifiers after final local checks | Prepare for submission. A cancelled/changed draft discards a late signing result. |
| Cancel before possible submission | Commit cancellation while no submission-attempt marker exists | Release eligible input reservations; conservatively retain committed change-key allocation. A later worker cannot submit this cancelled revision. |
| Begin first submission | Commit possibly-submitted state for the already stored original bytes | Release short writer and call RPC with those bytes. A crash before the call is deliberately treated as ambiguous. |
| Reconcile submission | Commit current authoritative accepted/conflict/pending evidence for the same operation | Update displayed state/reservations according to the supported rule; do not replace the payment. |
| Issue A invoice | In one commit bind covered key, scoped handle, canonical intent, exact invoice bytes and watch association | Display/return/copy those bytes. A crash before delivery acknowledgement does not make the destination unused. |
| Cancel/archive invoice | Update administrative metadata without releasing its key or changing original bytes | Show its status; retain payment monitoring. There is no on-chain cancellation. |

### 5.1 Signing, cancellation and broadcast

The send worker captures the operation revision and immutable transaction/prevout data. It cannot silently update an amount, fee, network or input set after confirmation. A new revision goes back through the ordinary confirmation policy. Check still-relevant eligibility before submission, while recognizing that a remote state change can occur immediately afterward; report the actual node result.

Cancellation and `possibly submitted` compete under the same short writer. If cancellation commits first, no worker may begin that submission. If the attempt marker commits first, the UI can stop waiting but cannot promise network cancellation, even if the RPC has not yet visibly returned. This conservative rule removes the need to prove exactly when bytes left the process.

Separate a definitely local pre-submission failure from transport timeout/disconnection or a lost response. Rejection by one retry endpoint does not prove an earlier attempt never propagated. Reconcile the original identifiers/outpoints; rebroadcast only the original signed bytes when appropriate. Hedged re-signing is not a retry mechanism, and equal transaction IDs do not prove equal witness bytes. Fast block production does not guarantee that a particular transaction is admissible, propagated or included; elapsed time cannot turn an unknown outcome into success or failure.

On restart, reopen stored unresolved operations before making their input reservations available. A reorg can make a prior accepted transaction pending/absent or its source unavailable. Keep its original record and keys while resolving the actual state. There is no automatic replacement, fee bump, split, refund or “retry with another input.” A new payment requires new explicit intent with any unresolved prior outcome disclosed.

**One unresolved request keeps its original transaction.** Retrying or reconfirming that request resumes its recorded operation and exact signed bytes; it does not create a second payment. Opening its status or resuming it is the default continuation after an unknown outcome. A new payment from that workflow requires an explicitly separate action, with a warning that the earlier payment may also be accepted; repeating the ordinary confirmation is not that action. The new intent may use other eligible, unreserved inputs. Unrelated payments remain available. When a fresh send has the same destination and amount as a saved unresolved payment, show that record for review and require a choice between resuming it and a separate payment; do not automatically infer business-intent identity from matching values. If the original record is unavailable, report that knowledge limit instead of reconstructing it.

**Wallet RBF and on-chain abandon are not planned for first B because their expected user benefit is limited under the intended short block interval, normal admission/propagation and no sustained backlog.** This is an initial product prioritization, with no guarantee that a particular payment will be included promptly. Fee-bump replacement can become useful when fee competition or congestion delays a payment. Cancellation by a conflicting self-payment competes with the original transaction; prompt inclusion leaves a shorter opportunity to attempt it, and success cannot be promised. Reconsider these wallet features if observed conditions or concrete user needs justify them. They are not required in B's scope or estimates, and inherited node RBF support remains in place. Original-operation retry and ambiguity/reorg reconciliation remain required. Current acceptance/conflict observations reopen reconciliation when their view changes; reservation release follows the current input/operation state, and no irreversible cancellation is inferred.

Reject a payment shape requiring an unsupported generator intermediate flow before its first broadcast. If an existing intermediate flow is explicitly included, apply the same original-bytes/identity, input/change reservation, durable attempt, cancellation and reconciliation rules to every step through the existing generator and journal. Record dependencies, the confirmed total cost and any partially completed result; a later step cannot assume an uncertain prerequisite succeeded. Never automatically restart the entire chain or describe its accepted prefix as cancelled. Supporting a new multi-step engine is not a requirement of B.

### 5.2 Scoped handles without eternal retry logs

Use the smallest local handle scheme that can reject retired requests: a local scope plus a wallet-issued operation sequence is a suitable proposal. Allocate it durably, bind it to the immutable intent and keep a committed high-water mark. Exact binary types/layout belong to implementation. These handles are not public invoice identifiers or transaction fields.

The durable retry scope is distinct from the in-memory open-session fence in §4.1. Ordinary close/reopen, lock/unlock and a supported in-place B-to-A upgrade preserve the trusted persisted retry scope, sequence and retained operation records while renewing the session fence. Stale or uncertain snapshot recovery establishes a fresh retry scope under §7; metadata compaction retires handles under §9 and never reuses their sequence values.

Within a trusted scope, a durable retained handle with matching intent returns its current original result; changed intent conflicts. Retry never creates an operation: every unknown handle, including a future/unallocated sequence, an explicitly compacted handle or an unavailable old-scope handle returns an error/unavailable/retired result. Only the explicit new-operation path may allocate a handle and operation. A surviving original record remains available for lookup/reconciliation under its recorded identity; that is not permission to issue a replacement. Identical amounts and destinations alone cannot deduplicate business intent: two intentionally separate payments may have identical terms.

The supported client must retain the handle across a retry. A CLI can report/query its saved operation; a UI can retain it in its existing workflow. If the caller lost the handle, present saved pending/history records for review; do not automatically repeat the new-operation path or claim global exactly-once behavior. Restoring a stale snapshot starts a new local scope and retires uncertain allocation; it does not reconstruct missing retry results. Generate that fresh scope through the existing qualified identity/RNG facility, never solely from a restored counter, filename or timestamp. Failure to establish it blocks new issuance while leaving recovered keys, read access and original-record reconciliation available; no cross-device coordinator is implied.

**Bind the first confirmation to one operation.** Within one client send workflow, concurrent initial clicks or confirmation calls share one in-flight preparation and then one durably allocated wallet operation/handle. Identify that operation before confirmation can authorize submission; preparation alone does not broadcast. Keep this ordering internal to the ordinary send flow, with no extra manual step or separate client journal. If the preparation/create acknowledgement is lost, inspect saved prepared/pending operations and resume a selected record, or report unresolved preparation; do not automatically create another operation or submit an unidentified one. Closing/reopening the client or losing its handle follows the same recovery rule. The authoritative record and submission barrier remain in the existing wallet snapshot/backend; disabling a button alone is insufficient. Separately invoked sends without a shared operation identity are not automatically one intent; apply the saved-payment warning and explicit separate-payment choice above when relevant.

## 6. Exact backup coverage and credentials

### 6.1 Verification procedure

1. Capture the committed immutable key set and its interpretation from the authoritative snapshot. Decide which additional operation/invoice/history data this export includes and label that coverage explicitly.
2. Produce an encrypted export through the selected existing format/crypto profile. Exporting a live mutable cache without pinning its committed generation is not enough to associate the returned bytes with a coverage claim.
3. Write/transfer it through the chosen local export or configured backup path. Preserve the old verified recovery artifact until the replacement covers the required key set, passes verification and the declared custody policy, and its coverage receipt is durably committed. A failed overwrite or missing independent-copy acknowledgement must not remove the only qualified recovery copy.
4. Read back the exact artifact where the supported path permits it. In an isolated import context, authenticate/decrypt, validate format/chain/account/suite interpretation and enumerate recovered keys. Validate each included secret/public-key/destination relationship through the selected library. Compare the complete recovered set with the intended set; a successful decrypt with missing keys is not success.
5. Do not import the verification copy over the live profile. The inspected import derives a filename from the wallet title and refuses an existing target; verification needs an isolated destination or non-mutating parser/import path. It must not create a second active issuer.
6. Record the exact artifact identity, its verified key set and interpretation, and the credential-generation reference. Obtain the declared independent-copy acknowledgement separately. A browser download event, completed write or user tick alone cannot establish all of these properties.
7. Reacquire the wallet writer and verify the captured profile/session, batch and export generation still match. Commit coverage only for keys actually present. Later-created keys remain uncovered; a late acknowledgement for another profile/batch is rejected or retained only as non-authoritative evidence.
8. Only after that receipt commit and the declared custody acknowledgement (Phase 1 P1-04 "Backup verified") may fresh allocation consume those covered keys. A lost response is resolved by locating/reverifying the original artifact or making another verified export, not by assuming the old attempt succeeded.

**Recommended default: cumulative artifacts.** Each export includes the complete intended retained key set of the profile at its captured committed generation, including earlier batches. One available artifact can restore that verified captured set when all credentials required by its actual format are available; it cannot recover later keys or operation/invoice records absent from that snapshot. Verification must establish the exact recovered key/credential coverage before the UI describes the artifact as sufficient on its own. A batch is the unit of the coverage receipt, not necessarily of the artifact. Keep the previous qualified artifact until its cumulative replacement satisfies step 3. Incremental backup support is not required for B; if measured capacity later justifies it, define the complete required artifact/credential set before claiming that profile supports full recovery.

The artifact carries enough information to identify and recover its contents. It need not contain the live receipt for its own final ciphertext digest: that receipt is recorded after export/readback, avoiding a circular self-hash requirement. On restoration, the artifact's actual recovered contents establish key coverage; later custody or issuance acknowledgements may be absent.

### 6.2 What each acknowledgement establishes

| Evidence | What it establishes | What it does not establish |
|---|---|---|
| Authenticated import plus complete key/destination checks | The checked bytes contain the expected recoverable keys and interpretation under the supplied credentials | Independent storage location, future media survival or later keys/journal entries. |
| Configured destination readback | Those bytes were readable through that destination at verification time | Survival of a shared device/account failure or future deletion. |
| User-managed independent-copy acknowledgement | The user accepted custody under the stated export procedure | Cryptographic proof of physical independence or continuing accessibility. |
| Durable live coverage receipt | The wallet may apply the declared policy to that exact key set | Anti-rollback protection against replacing all local state with an older valid copy. |
| Successful current-wallet password change | The current selected representation works under the new credentials, after qualification | Re-encryption, deletion or revocation of old backup copies. |

An offline verified backup need not be mounted before each payment. Its availability is a stated recovery assumption, not a per-payment network dependency. If the wallet learns that the only covering artifact was deleted, corrupted, lost or made inaccessible by lost credentials, mark that coverage degraded and stop new allocation relying on it until a replacement is verified. Existing local keys, monitoring and eligible operations needing no new key remain usable; already published destinations cannot be revoked.

Deleting a backup outside the wallet may be undetectable. The UI must not promise continuous monitoring of a user-managed offline copy. Offer an explicit “recovery copy unavailable” status and a normal replacement export; no cloud service is required. A receipt records checked evidence and declared custody, not eternal recoverability.

### 6.3 Password change and crypto-profile boundary

Pin the selected existing encryption/KDF implementation, dependency versions/features, supported platform, serialization and resource limits. Review nonce handling, secret buffers, authentication, error handling and credential assumptions with the relevant storage work. Do not infer password-guessing resistance, backup confidentiality or a certification level from the ML-DSA signature suite. This plan adds no new KDF parameters, cipher, key server or recovery secret.

Password change is an exclusive profile transition: invalidate/drain stale signing/export results, re-encrypt all actually password-dependent key variants and authoritative records through the supported path, verify the new snapshot, then durably commit. The old valid snapshot remains recoverable until the new one is established. A failure does not leave an in-memory “new password” state claiming a durable change that never completed.

Existing backup artifacts retain their own encryption/credentials until explicitly replaced. A new current password does not unlock an old artifact automatically. Do not store old passwords in coverage receipts or expose them in recovery instructions. Identify the applicable credential generation and let the user supply it. If those credentials are lost and no usable copy contains the keys, a chain scan cannot repair that loss.

**Password change does not revoke possibly compromised keys.** When the user reports suspected compromise of an old password or backup, retire every potentially affected key from new allocation, including keys later re-encrypted or included in a verified new-credential export. New coverage does not change the secret contained in an older artifact. Identify the affected set from available records; an unknown exposure history is not proof that a key is safe. Preserve the keys, pending records and monitoring of existing destinations/funds. New allocation uses independently generated keys outside the affected set with verified coverage and the declared custody acknowledgement; replenish a fresh batch when needed. Moving existing funds is a separate explicitly confirmed compromise-recovery operation, not an automatic sweep, deletion or consequence of routine password change. Routine changes preserve eligible keys and identify their actual covering credential generation.

In the compromise case, already-published destinations and previously submitted mining work remain chain-valid. Identify affected live receive/payout configuration for an explicit update where controlled, and retain old-key monitoring; password rotation cannot revoke those destinations or recall submitted work.

Test current unlock/reopen, old-artifact restore using its applicable credentials, failed replacement backup, late old export acknowledgement and cleanup interruption. Do not delete an old covering artifact solely because the live password changed. A user who deliberately removes the last usable copy must see the resulting coverage boundary rather than a false green status.

### 6.4 ML-DSA master rotation and issued delegations

Policy chosen for [#76](https://github.com/qaspa-org/qaspa/issues/76); implemented in `Wallet::rotate_master_account`. It adds no protocol bytes and no new record kind.

1. **One writer.** Rotation, delegation signing/apply and revocation run under the same wallet guard, so a revocation either completes against the old master before rotation or sees the new one afterwards. It is never signed with a key that a concurrent rotation has already replaced in storage.
2. **One selection rule, and no orphaned authority.** For each anchor/account the highest nonce of its `Revoked` records is the revocation boundary. An `Active` grant at or below it is never selected again. A new grant above it is allowed, but its expiry or revocation does not bring back authority revoked earlier. Without a revocation, a newer grant does not retire an older one: an older grant without expiry stays in force after a newer finite grant expires. The same rule (`revocation_boundary`, `is_unrevoked_active`) is used by `select_active`, the stealth account's delegation selection, its linked-delegation checks and orphan marking, and the rotation check. A rotation that changes the master anchor (new seed, or the same seed at another level) is refused while any `Active` grant under the old anchor is above its boundary and its `valid_until_daa` is not known to have passed. Expiry is judged only against a DAA score the wallet currently knows. The error names the record to revoke for each blocking account: the newest one, because revoking an older record is refused as a stale nonce. After restart the old signing key is no longer retained, so this check is what keeps every old-anchor delegation revocable or expired.
3. **Same anchor is not a rotation of authority.** Re-encrypting the same seed at the same level keeps the anchor and is allowed with live delegations; they stay valid and revocable with the same key.
4. **Memory and storage agree.** Every in-memory object of the master is locked before the new key is committed: the running one (which is also stopped) and a selected one, which may have been stopped and so be absent from the active map. Afterwards a replacement is loaded from storage in the same state: running and selected, running, or only selected (a stopped master stays stopped). If the reload fails, the old objects stay locked, the selection is cleared and the user reopens the wallet; nothing is left able to sign with the replaced key.
5. **History is kept.** Old delegation records are neither deleted, marked revoked nor rebound to the new anchor. A revocation is a new signed record; nothing in the wallet marks a record expired.

Not covered: an external verifier or relayer that has cached an old delegation is outside the wallet, and the policy does not claim to recall one.

## 7. Selecting and restoring snapshots safely

### 7.1 Startup is not blind fallback

Preserve the main file, known-good recovery copy and any interrupted candidate until the chosen recovery path is understood. Validate file bounds/header/version, authenticated payload and internal record consistency without mutating the source. Filesystem modification time, file size, a parseable outer header or the highest untrusted counter is not sufficient to select the newest correct state.

| Available evidence | Supported behavior |
|---|---|
| Current snapshot validates and no later ambiguous commit is indicated | Open that committed lineage under the writer; reconcile its unresolved operations with the chain. |
| Incomplete/invalid temporary candidate with a valid committed current snapshot | Preserve diagnostics and use the proven committed state under the tested atomic-write procedure; do not expose a key from the invalid candidate. |
| Current state or last durable commit is ambiguous; another valid candidate is newer/different | Enter recovery handling. Do not automatically allocate from whichever file happens to decrypt. Preserve all candidates and identify their lineage/key coverage and possible exposed operations. |
| Newest file fails authentication or uses an unsupported version | Report the failure without overwriting it or silently opening an older wallet as current. Wrong credentials and damage may not be distinguishable from that result alone. |
| Main snapshot is missing and only the known-good recovery copy (or a copy from an OS/VM/sync restore) is available | Treat as an older snapshot, never as current. Keys the copy marks available may already have been issued after it was written. Retire all of them from new issuance (keep scanning them) and allocate only from a newly verified batch. |
| Only an older verified snapshot/backup is usable | Restore to a separate supported location, report its coverage boundary, retire uncertain allocations/retry scope, scan all retained keys and identify any known missing later coverage. |
| Two valid divergent copies contain different allocations/keys | No last-writer-wins merge of reservations or business state. Retire both as active issuers; recover verified keys through the supported import procedure and keep conflicts explicit. A general automatic merge engine is outside scope. |

An authenticated local sequence helps order known commits within one trusted lineage. It cannot establish that no later file ever existed, detect substitution of every local record, or invalidate a remote clone. Do not promise rollback resistance that requires an absent trusted external freshness source. A missing main file is detectable and follows the row above. A silent substitution of the whole profile by an older valid copy (OS/VM snapshot restore, file sync) is not detectable here: document it as unsupported in user and operator instructions. In A, if two surviving invoice records reference one destination, P4-04 reports the association conflict and counts each accepted outpoint once in wallet funds; it cannot automatically satisfy both requests. This check cannot detect a missing earlier invoice record or prove that silent rollback never occurred.

If a newer copy contains recoverable additional keys, do not discard it merely to make an older wallet open. Any supported recovery import validates those keys/chain/owner associations and preserves them in the recovered profile before declaring relevant funds recoverable. Where the newest damaged file's contents cannot be recovered, state the limit; do not claim that all keys must be in an older artifact. The configured verified batches are the independent recovery source for that failure, subject to their actual availability.

### 7.2 Ordered clean recovery

1. Stop/retire the old active writer where controlled. Acquire exclusive ownership of the recovery target and preserve original artifacts; a second active clone is unsupported.
2. Verify the selected artifact and supplied credentials in isolation. Record recovered key set, network/suite interpretation and metadata/operation/history coverage.
3. Reconstruct authoritative ownership without changing key bytes, account identity or B transaction semantics. Treat stale/unknown allocation as retired for new use. Establish the fresh local retry scope under §5.2; restoring the same artifact again must not recreate the earlier restore's scope. Old unknown handles fail explicitly, while surviving original records remain available for conservative reconciliation.
4. Restore surviving original outgoing records conservatively. A record that might predate a later broadcast is not proof of never-submitted state. Reconcile its exact bytes/identity and input state before deciding what action is available.
5. Register and scan every retained destination through the qualified chain/source contract. Include zero-balance keys and possibly unpaid old invoices. Reconcile notifications arriving during the scan and record current-funds completeness separately from history.
6. Report recovered funds, unresolved pending operations, unavailable business metadata and missing historical range separately. No scan reconstructs absent independent private keys or an absent original outgoing intent.
7. Resume ordinary supported operations using existing keys. New receive/change/payout/invoice allocations require trusted covered inventory; replenish one batch only when needed. An ordinary in-place B-to-A open with trustworthy current state does not perform this uncertain-restore retirement or force a backup export.

Restoring a copy does not disable another device that still holds keys. Local scope/session fencing stops stale tasks in the controlled process; it is not a cross-device reservation system. If independent copies remain active, neither unique invoice allocation nor nonconflicting spending is promised. The runbook must tell the user which writer to retire, without pretending a file import can remotely revoke it. Qualify two sequential restores of one artifact: their new scopes differ, retained originals can be inspected/reconciled, and an unavailable old handle never becomes a new operation in either restore.

## 8. Funds, history and invoice meaning

### 8.1 Recovery capability matrix

| Available material/source | Claim that can be made | Claim that remains unavailable |
|---|---|---|
| Correct keys plus complete current-UTXO source | Current owned outputs and their supported spendability can be discovered | Full received history, previously spent invoice totals or customer identity. |
| Correct keys plus retained complete accepted history | Rebuild the supported public payment history at its declared checkpoint | Missing local requested amounts, labels or proof of who delivered an invoice. |
| Keys plus original unresolved operation record | Reconcile the saved transaction; rebroadcast its exact bytes where appropriate | Exactly-once effect across unrelated user requests, missing records or active clones. |
| Keys plus stale/missing invoice journal | Discover late funds to all covered destinations | Original invoice terms/retry result; chain silence does not establish unexposed keys. |
| Invoice metadata without the private keys | Display the request and watch public effects | Spend authority or recovery of the missing secret. |
| Partial/pruned source without required current funds coverage | Report the range/capability actually verified and select a supported source | Complete recovery or a verified zero balance. |

Received amount and spendable balance are different derived values. Count accepted receipt outpoints once; spending a receipt changes available funds without making the original invoice unpaid. A reorg can reverse the receipt's accepted effect and its derived total. If history needed to reconstruct a total is missing, show unknown/partial historical coverage rather than substituting current balance for lifetime received amount.

Use the existing scanner and node/API contracts, with bounded batches of destinations and a documented snapshot/notification reconciliation boundary. Bind the source to trusted chain configuration and a completeness checkpoint. Do not require full chain reindexing merely to enable invoices; clean restoration scans the retained key set under its supported source contract. Queries to a third-party service disclose the destination interests included in them.

### 8.2 Canonical invoice and payer trust

P4-01 owns the precise envelope grammar and vectors. The local intent contains the fields that affect the request before its assigned destination is added. Freeze canonical units, omitted-versus-present amount semantics, expiry interpretation, supported metadata normalization, duplicate/unknown-field behavior and length bounds. Compare a retry against this canonical intent, not user-interface text or a lossy floating-point amount. Store the final invoice bytes once; later edits/expiry extension create a deliberate new request and fresh destination.

An invoice checksum or valid destination proves neither merchant identity nor authenticity of optional text. Parsing is local and bounded; no arbitrary URL fetch, automatic payment or executable metadata. The sender verifies the intended recipient through the declared delivery channel and confirms the actual network, destination, amount and fee. A B sender's explicit address-only flow must expose its inability to enforce invoice metadata and retain the intended amount/network confirmation.

| Event | Accounting / user behavior | Retained authority |
|---|---|---|
| Same invoice returned twice for one intact scoped request | Return original bytes/status; do not manufacture a second invoice or call transport retry a second payment | One assigned key and original request. |
| Two distinct payments to that destination | Credit each accepted outpoint once; show partial/exact/excess/reuse information as supported | Both outputs remain owned, even if amounts match. |
| Same outpoint notification repeated | Reconcile the one observation; no duplicate credit | Same outpoint identity under B rules. |
| Paid, expired, cancelled or archived request receives late funds | Continue discovery and normal B spendability; administrative status does not reject chain funds | Key/watch association remains. |
| User asks for a refund | Separate ordinary payment with new explicit confirmation, amount/fee and separately verified destination | No destination inferred from input addresses or untrusted invoice fields; no automatic refund engine. |
| Receipt is spent, then accepted history changes | Reconcile receipt history, current UTXOs and maturity independently | Never recycle the receiving key or a possibly used change key. |

Privacy remains conditional: private delivery, fresh destinations and fresh ordinary change can reduce persistent receiver linkage; transparent amounts/edges, co-spending, old-to-new transfers, repeated payout addresses and service/network observations remain visible. Backup encryption and private local labels do not erase public chain evidence.

## 9. Bounded retention without deleting money authority

The accepted independent-key design necessarily retains key material as the number of exposed destinations grows. It cannot offer unlimited fresh invoices with constant total storage and complete late-payment recovery. Bound batch size, in-memory work, concurrent operations, request/response size and supported snapshot/scan capacity; measure actual selected key representation and snapshot costs. Do not replace that measurement with a guessed key-size or an invented limit.

| Material | Minimum retention policy | Allowed bounded-growth action |
|---|---|---|
| Exposed/possibly exposed/uncertain restored keys and interpretation | Retain; spending, expiry, cancellation and zero balance are not deletion criteria | Preserve one consistent scan within the measured envelope. Split calls only after a separate consistency contract is qualified. At the supported capacity, stop new allocation with an actionable message; preserve ownership/monitoring. No new key archive service is implied. |
| Available unexposed inventory | Small verified batches, not unlimited speculative generation | Refill when needed; do not silently regenerate after lost acknowledgement. |
| Unresolved possibly submitted transaction | Retain original bytes, identity, input/change association and uncertainty | Cap new concurrent unresolved work; reconcile existing work. Do not evict it merely because it is old or a node cannot currently find it. |
| Closed local operations and original invoice bytes | Retain for the declared retry/history window or explicit encrypted metadata archive | Compact completed records while preserving handle retirement/high-water semantics and key allocation. Old handles return retired/unavailable; no automatic recreation. |
| Terminal transaction/history records | Keep according to the declared history/reorg and support policy | Prune/rebuild only with explicit coverage consequences. Never infer that a pruned journal proves an earlier business payment did not occur. |
| Derived balances/UTXO/cache events | Retain enough for the supported resume path, or rebuild from a qualified source | Bound caches and discard superseded observations; preserve checkpoints/completeness meaning. |
| Old backup artifacts | At least the usable coverage required by the declared policy; replacement verification, custody policy and durable coverage receipt complete before retiring the old covering copy | Controlled rotation with key-set/credential comparison. Do not claim secure erasure or remote deletion that the platform cannot demonstrate. |

Choose the operation-history retention boundary explicitly in P1/P4 implementation; “accepted once” is not a universal irreversible-finality condition. Unresolved operations are not eligible for ordinary compaction. If a retained record has been deliberately compacted after its supported resolution/retention criteria, a later deep reorg may require authoritative history recovery and explicit user reconciliation; do not pretend original retry bytes can always be recreated. This limits retry-history promises without deleting spending keys or introducing eternal full-journal storage.

For invoice metadata compaction, retain the key allocation/retirement fact and do not mislabel unknown requested amounts or old receipts as zero/unpaid. An explicit archive may preserve richer business history using the existing export mechanism; first A does not require automatic archival infrastructure.

Measure snapshot serialization/encryption/import time, temporary-plus-current disk demand, directory persistence behavior, lock hold time, the complete retained-address scan and restore memory for the supported native target. Test low disk space before replacement and before backup rotation. A full wallet must fail new issuance safely rather than delete old keys to make a write fit.

### 9.1 Finite native continuation candidate

The prelaunch candidate raises the two independent admission ceilings from 1,024 to **2,048 retained keys and 2,048 retained payment operations**, keeping batches at 64. Receive, change and payout share the key budget; these ceilings do not promise 2,048 successful payments or unlimited wallet lifetime. The configured payout key can keep receiving rewards, while each ordinary payment normally needs a covered fresh change key. All previous keys, allocations, original transactions, chain evidence and retry scopes remain stored. No automatic sweep, deletion, compaction, key derivation redesign or journal reset is introduced.

The [native baseline at `d56f70f8`](https://github.com/qaspa-org/qaspa/actions/runs/49036367051/job/150832065692) passed with the original limits. Its real encrypted 1,024-key/2,048-record fixture occupied 48,362,699 bytes; durable update was 392 ms, reopen 445 ms, export 353 ms and import/open 1,207 ms on that runner. These are one-run measurements of synthetic retained originals. They are not a public minimum-hardware claim. **The new 2,048-by-2,048 native corner and actual CLI continuation remain qualification requirements for the candidate.** The 256 KiB key-only and 64 MiB payload/outer-file checks are budgets for the specified fixtures, not universal import-size limits. The native test reports the complete encrypted file and process peak RSS separately.

A trustworthy live wallet is opened by the new build through the existing update path; it is not silently restored or reassigned to another chain. Keep and verify a usable cumulative backup before relying on the larger envelope. Outer version 0, payload version 3 and payment material kind/version/suite 1 remain unchanged. (The later PQ root increment raises the payload writer to version 4, which appends only an optional root record; payload 3 and older stay readable, and a payload-3 reader refuses a version-4 file before reading it. See [WALLET_PQ_ROOT_V1.md](WALLET_PQ_ROOT_V1.md).) Old format readability alone does not qualify operational downgrade: the paired real old/new CLI scenario must establish finite read/export and no-write admission refusal, or a safe explicit refusal with the qualified new reader retained.

At the new key ceiling, fresh key generation stops. At the operation ceiling, new payments stop, including spending newly arriving late funds; eligible original retries, reconciliation, scanning and backup export remain available. A stale backup restores only the independent keys and records it actually contains, retires uncertain fresh allocations, and cannot reconstruct later independent keys or missing outgoing intent. The continuation scenario must cross both original ceilings with a real mined payment, preserve all 1,024 synthetic original hashes, restore an earlier covered artifact after losing its disposable working copy, and spend new funds sent to both an old receive address and the old payout address. That is finite continuation evidence, not a claim of 1,024 prior on-chain payments.

## 10. Composed failures to qualify

These are detailed assertions within the existing B07/B08/B11 and A02–A10 scenarios, not new release gates or a generalized fault framework. Use synthetic wallets and controlled process/RPC boundaries.

| Combination | Required result and honest boundary | Existing work |
|---|---|---|
| Send timeout → stale backup restore → reorg | Surviving original record is reconciled with its exact bytes and current inputs. If absent from the backup, restore all covered keys, report lost intent/history and never automatically reconstruct the payment. Reorg reconciliation does not prove an earlier broadcast never occurred. | P1-05/06/08; B07/B08/B11 |
| Last covered key → concurrent receive/change/invoice callers → export acknowledgement lost | One allocation wins; the others fail or await verified replenishment. Reverify the exact export/key set. A late acknowledgement cannot cover an unrelated batch or cause an exhausted caller to reuse a key. | P1-04/05, P4-02; B08/A02/A03 |
| Signer finishes after cancellation or profile reopen | Session/revision check rejects the stale result; no broadcast. If a submission attempt had already committed, cancellation was never promised and its original operation remains reconciliable. | P1-04/05; B07/B08 |
| Password change → old backup lost/deleted → crash | Use an actually available verified artifact with applicable credentials. New password is not assumed to unlock old ciphertext; current encryption success does not prove independent backup coverage. Missing keys/credentials are reported honestly. | P1-04/06; B08 |
| New snapshot damaged → older snapshot opens → unpaid old invoice later receives | Do not silently call the older snapshot current/complete. Recover every available covered key, retire uncertain inventory and monitor old destinations; keys absent from every usable artifact are not recoverable from the later payment. | P1-04/06, P4-05; B08/A04/A07/A10 |
| Invoice commit → lost return → retry after metadata compaction or stale restore | Intact current record returns the original bytes. Retired/old scope returns unavailable, without allocation under that handle. A new explicit request uses a fresh covered key while the old key remains watched. | P4-02/05; A02/A04 |
| Receipt spent → history pruned/unavailable → clean funds restore | Current funds may be complete while old received totals are unknown. Do not reconstruct lifetime invoice totals from current UTXOs or issue an automatic refund based on that incomplete view. | P1-06, P4-04/05; B12/A05/A06 |
| Whole snapshot commit succeeds → optional history write fails | Ownership, original send state and invoice allocation remain authoritative. Repair derived history without freeing reservations or repeating external effects. | P1-04/05/06, P4-02/04; B07/B08/A02/A06 |
| Backup verification finishes after another wallet opens | Captured profile/session/batch mismatch prevents coverage publication into the new wallet. Preserve only appropriately scoped diagnostic evidence. | P1-04/06; B08 |
| Unsupported older writer or active copied profile | Local incompatible writes are refused; controlled stale tasks are fenced. A remote clone cannot be disabled by the restored file; simultaneous independent issuance/spending remains explicitly unsupported. | P1-04/06, P4-05; B08/A10 |

Retain pre/post committed generation, non-secret operation/key-set references, exact test transaction bytes/identifiers, authoritative checkpoints and expected/actual outcome. Do not publish production secrets, passwords or private customer metadata. A source review or successful import of a tiny fixture is not the full loss/reorg/concurrency result.

## 11. Implementation closure and handoff

| Owner / existing packages | Concrete deliverable before the consumer claims completion |
|---|---|
| P1-04 | Payload/cache round-trip map; authoritative versus derived storage placement; selected native lock/replace/flush procedure; verified key-set export and custody distinction; typed key/password-change behavior. |
| P1-05 | Small operation record, confirmation/revision rules, serialized cancel/attempt transition, error classification and original-byte reconciliation. |
| P1-06 | Isolated import verification, snapshot selection/recovery rules, scoped restored handles, complete-key scan and explicit funds/history/journal coverage. |
| P1-07 | One client workflow for retry/status, coverage exhaustion and recovery selection; no extra user step per ordinary payment and no mandatory explorer stack for keys/signing. |
| P4-01/02 | Canonical intent/result contract, same-writer atomic invoice commit and scoped retry/retention behavior. |
| P4-03/04/05/06 | Explicit sender constraints, outpoint-based received accounting, safe upgrade/restore, refund boundary and honest privacy/metadata limitations. |
| P1-08/P4-07 | Real funded loss/restore and unchanged-B compatibility evidence, including the applicable composed failures. |

Before dependent implementation, close exact record versions, authenticated placement, lock/persistence primitives and supported filesystem, retry-handle/error behavior, candidate inventory/operation/snapshot bounds and their measurement method, retention criteria and the selected existing storage crypto profile/review scope. Before release, qualify the actual implementation/platform, finalize measured limits under §9 and complete the required storage crypto review. These are bounded choices inside assigned packages. Do not use an unresolved choice to add a new database, distributed coordinator, mandatory backup cloud or new PQ key derivation scheme.

The distinction between development and release remains: implement against an identified settled contract slice, then qualify the selected actual binaries/platform and required review. This document does not approve a cryptographic construction or establish any runtime PASS. Shared implementation stays in Phase 1's envelope; Phase 4 counts invoice integration only. Re-estimate a demonstrated storage/retention cost explicitly rather than quietly dropping its guarantee or adding a second foundation budget.

[base]: https://github.com/qaspa-org/qaspa/tree/66aef64f3830a4b5bdc5431bdf27c54f59c43fca
[wallet-storage]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/wallet.rs
[payload]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/payload.rs
[cache]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/cache.rs
[local-interface]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/interface.rs
[storage-interface]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/interface.rs
[history-store]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/transaction/fsio.rs
[history-record]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/transaction/record.rs
[pending]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/tx/generator/pending.rs
[scan]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/utxo/scan.rs
[encryption]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/encryption.rs
[current-keypair]: https://github.com/qaspa-org/qaspa/blob/372ee33e3d70c7935d94542f2504191a6d6f4b62/crypto/mldsa/src/keypair.rs
[stable-expanded]: https://docs.rs/ml-dsa/0.1.2/ml_dsa/struct.ExpandedSigningKey.html
