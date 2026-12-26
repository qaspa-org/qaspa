# Design: payment confirmation, reservation and recovery (1R-v4)

Status: research evidence from a spike/design agent, not an owner decision. Date: 20 Dec 2026. Source revision: master 2e192a382 unless stated.

---

# Splitting prepare / confirm / sign for a PQ payment: design without implementation

Date: 2026-12-20, rev. 4 (the owner's decisions of 20.12). This is research, not an owner decision. There are no changes in the repository.
Source: `origin/master` = `2e192a3823e817d679e22849c162edc5b1bb5af2` (after `git fetch`), read via `git show`.
Abbreviations: `PK` = `wallet/core/src/storage/payment_keys.rs`, `PAY` = `wallet/core/src/wallet/payments.rs`, `IF` = `wallet/core/src/storage/local/interface.rs`.
Labels: [F] fact with file:line, [M] my opinion or proposal, [N] not verified.

---

## 0. What the code does today (briefly, [F])

- `pq_send` (PAY:882-941): repeated-intent gate (893), balance scan (897), then **under the writer** `new_operation_id` + `begin_operation` (change key reservation, `Preparing` record) + `set_operation_inputs` (920-935), then `pq_prepare_from` (936) and `pq_submit` (940). On a preparation error `pq_cancel_unsigned` (937, 986-993).
- `pq_prepare_from` (PAY:1010-1119) does everything in one call: inventory snapshot + UTXO scan (1019-1020), filter `mature && !reserved` (1021-1026), key reconstruction from seed (1047-1055), `PqPaymentSigner` (1059), `Generator` (1060-1075), **signing** `pending.try_sign()` (1080), shape post-checks (1085-1117) and `attach_signed` under the writer (1118).
- The user confirms only the intent (to, amount, max_fee): the CLI prints it and asks for the secret (`cli/src/modules/pq.rs:231-238`). The real fee, change and inputs are not shown before signing.
- Each write goes through `update_payment_keys` (IF:285-330): one `AsyncMutex` writer per process, plus a `ProfileLock` per profile (IF:168). The write is durable before returning.
- The transaction ID does not include the signature script and mass commitment (`consensus/core/src/hashing/tx.rs:30-37`). So **the txid of an unsigned plan equals the txid of the signed transaction**. Plan binding rests on this (see below). The ML-DSA signature is hedged, so a repeated signature gives a different `full_hash` (PK:1276-1280).

## 1. Checking the critic's findings (1-4)

| # | Claim | Verdict | Evidence |
|---|---|---|---|
| 1a | `Preparing` already means "intent confirmed" | **Confirmed** | PK:1216 `/// intent confirmed and change key reserved; nothing signed` |
| 1b | From `pq_resume` in `Preparing` one can get to signing | **Confirmed** | PAY:1161-1165 (send-all) and 1166-1188: `begin_operation` → `pq_prepare_from` (signing) → `pq_submit`. Confirmation is not requested again |
| 1c | Inputs are reserved only in signed states | **Confirmed** | PK:1264-1269 `holds_inputs` = Signed/Submitting/Submitted/Accepted; `reserved_outpoints` (PK:1343-1349) looks only at them |
| 1d | A double reservation risk follows from this | **Partly refuted.** There is no *durable* double reservation: `attach_signed` under the writer compares inputs with `reserved_outpoints(Some(id))` and refuses (PK:1454-1461); test `concurrent_operations_cannot_share_inputs_or_change` (PK:656-668). The real problem is different: between showing the plan and signing, nothing holds the inputs, the plan can become stale, and the loser of the race has already spent a signature in memory. It is not published, but it reaches the UI only as an error | PK:1454, PAY:1080 vs 1118 |
| 2 | `sign_and_submit(plan_id)` by itself does not prove consent; `vault:get` hands out the secret | **Logically confirmed**: in Rust there is neither a session concept nor a consent token, `Secret` is passed into every call (PAY:378-383 and all `pq_*`). **I could not check the reference `apps/desktop/src/main.ts:95-98`**: the file is not in `qaspa-wt-tswallet` (`git ls-files`), the spike lies outside the repository | — |
| 3 | Durability guarantees are POSIX only | **Confirmed** | `wallet/core/src/storage/local/wallet.rs:92-95` («local POSIX filesystem… on macOS `fsync` does not flush the drive cache»), 154-157 (directory fsync only under `cfg(unix)`, «Windows… is not a supported target») |
| 4 | The format already carries suite/version, restore rejects an unknown suite | **Confirmed, with a refinement: it is stricter.** The `material/version/suite` fields exist (PK:60-62). `reconstruct` rejects any tuple other than (1,1,1) (PK:114-120). `validate` calls `reconstruct` for every key (PK:321-324), and `validate` runs **also on an ordinary open** (IF:173), and on import (IF:218). An old binary will not open a wallet with a suite 2 key at all, not only on restore. In addition, a payload with a version newer than the current one is rejected as a whole (`serializer.rs:36-44`, `payload.rs:23` = 3) | — |

One more inaccuracy in the embedding report: it says that `pq_prepare_from` occupies lines 1010-1135, and `try_sign` is at ~1086. On master it is 1010-1119 and 1080. It does not affect the conclusions.

## 2. Log of owner decisions

**20.12, rev. 2:** the change address is not shown (only the amount and «returns to your wallet»); for the desktop spike an asynchronous Electron main dialog was accepted, Rust forms the summary.

**20.12, rev. 3:**
1. **Format: 1R-v4.** A separate `Reserved` state. Old binaries must cleanly refuse to open the new format. The new client reads old wallets and backups, preserving keys, journal and current recovery guarantees. The migration **is not tied to ML-DSA-87**: the storage format version and the crypto algorithm version evolve independently and are merged only if both are ready at the same time. We do not make an intermediate 1R-v3.
2. **Confirmation is recorded together with `Signed`**, under the conditions of §5.3.
3. **Desktop trust boundary:** the spike stays on the main dialog. Goal for the product: password, mnemonic and keys never pass through JS (including main), JS receives only an opaque session id, a real payment is confirmed by trusted native UI. A general `confirm(plan_id, true)` from JS is unacceptable for the product. There is no separate full signing window.
4. **Eliminate two divergences:** retention of the change key on cancellation and consumption of `MAX_OPERATIONS`. A non-durable preview and a draft cleanup policy are needed.

Past versions of the report are saved: `confirm-flow-design.v1.bak.md` (option 1 without reservation) and `confirm-flow-design.v2.bak.md` (1R-v3). These files are not part of the repository.

**20.12, rev. 4:**
1. **Journal compaction.** 75% is a preliminary threshold for warning and compaction. 7 days is the initial retention window **only** for cancelled unsigned operations, counted from the moment of cancellation, not of draft creation. Final values after measurements. Monotonicity of identifiers is preserved, re-creation of a removed operation is ruled out; `retired_through` must be checked with interleaved removed and live records; signed and unresolved operations are not removed for space. Take into account PR #90 at `d2c068209`. Compaction is **not** a long-term capacity solution.
2. **Change keys.** The WALLET_RECOVERY:120 contract is preserved. The argument "the address did not leave Rust" is wrong. Minimise consumption, show the remaining keys. Separate the consent period and the draft lifetime.
3. **Desktop.** D1 only for Devnet/Testnet without real funds. For releases with money, D2 with platform key protection and independent native confirmation. The agent is an internal part of the application, without manual daemon launch. Amount limits are not considered compensation. The OS keystore protects local access, and recovery of funds after loss of the device does not depend on it. Linux is worked out separately.
4. **Three more items:** (a) reconcile v4 with `PQ_ROOT_WALLET_PLAN.md:343`; (b) a verifiable checkpoint before the irreversible migration without silent rollback; (c) "strong isolation on mobile" is a hypothesis.

The applicable sections of the previous version (rev. 3) that this report refers to are given in the appendix at the end.

## 3. Checking the reviewer's additional facts

| Fact | Verdict | Evidence |
|---|---|---|
| The generator's PQ mode is chosen by the change address version, prepare without a signer looks real | **Confirmed.** `pq_only = change_address.version == Version::PubKeyMLDSAHash` (`wallet/core/src/tx/generator/generator.rs:393`); signer has type `Option` (276, 369); `PendingTransaction::try_sign` requires a signer only at the moment of signing (`pending.rs:276-277`). Caveats: PQ mode is allowed only for Devnet/`PqDevnet` (generator.rs:394-396). For send-all the change address equals the recipient address (PAY:1037), so the mode is also PQ. **I did not run a build without a signer** [N] | — |
| Recovery e2e checks an already sent signed tx; recovery from `Preparing` is not covered | **Confirmed.** `wallet/e2e/run.sh:~138-165` checks a lost send and the "possibly submitted" state after restart. `git grep -i "preparing\|abandoned" wallet/e2e/` finds nothing | — |
| Main and renderer in Electron are different processes; a dialog in main protects against errors and untrusted UI, but main itself remains a trusted part | **Agreed, but this is general knowledge about the Electron process model, I did not check it in this repository** [N]. A critical refinement: Rust cannot distinguish "main showed a dialog and got Yes" from "main just called `confirm`". Consent is exactly as reliable as main with all its dependencies and the plugins in its context (finding 8) | — |

## 4. Requirements and new facts ([F])

- `PHASE_1_PQ_WALLET.md:160`: the operation and reservation of inputs + the covered change key are durable **before** another call can take them; one workflow means one preparation and one handle.
- `WALLET_RECOVERY.md:117-120`: an immutable revision is signed; the signing result is accepted after re-checking; cancellation releases inputs and «**conservatively retain committed change-key allocation**».
- `WALLET_RECOVERY.md:89-91` (§4.1 items 4-6): session token; a late result is applied only after re-checking under a short writer; the writer is not held during RPC and waiting for the user.
- `WALLET_RECOVERY.md:148, 286, 291`: a compacted handle answers «retired/unavailable», the operation is not re-created; closed records may be compacted while preserving the high-water and key allocation; unresolved ones may not.
- **"The change address did not leave Rust" is wrong, I confirm.**
  - `pq_scan` builds `owned` from `inventory.addresses()` (PAY:449-451), and that is «every owned destination… all keys in every state» (PK:441-444), including `Fresh`, and sends them to the node in one `get_utxos_by_addresses` (PAY:461).
  - `pq_watch` subscribes the node to all these addresses (PAY around 660, `UtxosChangedScope::new(owned.keys()…)`).
  - So the addresses of **all** keys, including still-free change keys, are already known to the connected node.
  - The same wrong argument is in the code comment of `cancel_operation` (PK:1648-1649, «its destination never left memory»); it has to be fixed together with the behaviour.
- **PR #90 (`d2c06820996ec74b3d3345df5b578e3e7ad4f900`, a candidate, not in master):**
  - `MAX_INVENTORY_KEYS` = `MAX_OPERATIONS` = **2048**, `MAX_BATCH_KEYS` = 64 (`payment_keys.rs:28-37` on #90). On master 1024 and 1024.
  - The payload remains **v3**: the inventory layout does not change, `FIRST_PAYMENT_KEYS_VERSION` and the `WalletStorage::format()` report were added.
  - `PaymentCapacity { remaining_keys(), remaining_payments() }` was added. It is worth reusing to show the remaining keys.
  - The refusal message on the limit: «new payments, including spending late funds, are stopped».
- **`PQ_ROOT_WALLET_PLAN.md:343` (A3.2)** proposes «Candidate writer payload v4 with one v3 reader… single current writer with optional root». This is a version number conflict with 1R-v4 (see §5.3).

## 5. 1R-v4 design (rev. 4)

### 5.1 State machine: the consent period is separated from the draft lifetime

```
 preview(intent) ── read only: no record, op_id, key reservation; cannot be confirmed
        │ explicit user action «Review and send»
        ▼
 (none) ──reserve (short writer)──▶ Reserved{rev, inputs, change, fee}  ── durable; holds inputs AND change key
                                        │
          ┌──────────── consent (RAM): one-time, (op_id, rev, session, digest), consent TTL ≈120 s ───────────┐
          │  TTL expired / dialog closed / lock / crash / stale ──▶ consent invalid; Reserved STAYS           │
          │                                                       → only a new confirmation (same rev,         │
          │                                                         if the plan did not change; else replan rev+1)│
          │  approve ──▶ checks after dialog ──▶ signing in RAM ──▶ commit ──▶ Signed ─▶ Submitting ─▶ …      │
          └──────────────────────────────────────────────────────────────────────────────────────────────────┘
                                        │ EXPLICIT cancel («Cancel payment» in the native dialog or in the draft list)
                                        ▼
                                    Cancelled{cancelled_ms}: inputs free; change key STAYS Allocated(op_id)
                                        │ after ≥7 days past cancelled_ms and only if ≥75% of the journal is occupied
                                        ▼
                                    record removed (handle retired, key still Allocated and watched)

 v3: legacy Preparing → stays Preparing; never signed automatically (only replan → Reserved, or cancel)
 restore/export: Preparing and Reserved → Abandoned (restore_operations, PK:1590-1599, extend to Reserved)
```

- **The consent period** is RAM only. When it expires a new confirmation is needed, nothing changes on disk.
- **The draft lifetime** lasts until explicit cancellation. There is no time-based auto-cancel in the first version: it would release inputs without a user action, and the owner decided that inputs are released by explicit cancellation.
- **Price:** a forgotten draft holds funds until the user cancels it. The UI must show unfinished drafts with the actions «Continue» and «Cancel» and count their amounts in the balance as "reserved".
- This removes the contradiction of rev. 3, where the diagram cancelled a draft on expiry, and test #3 kept `Reserved`.

### 5.2 Format v4

| Element | Change |
|---|---|
| `OperationState` (PK:1215-1232) | Append `Reserved` **last** (Borsh index 7). Do not touch indices 0-6 |
| Draft and cancellation metadata | A side vector `drafts: Vec<DraftRecord { id, revision: u32, cancelled_ms: Option<u64> }>` at the end of the inventory (following `chain`, PK:207-208). `PaymentOperation` does not change |
| `retired_through` | **Removed** (see §5.6) |
| `Payload::STORAGE_VERSION` | 3 → 4; read branch `3 → PaymentKeyInventoryV3` (current layout) and `.into()`; v2 and 0/1 as now (`payload.rs:85-89`; if #90 is merged first, its form with `FIRST_PAYMENT_KEYS_VERSION`) |
| Keys, batches, coverage, custody, `retry_scope`, `next_operation`, `chain`, all operations | Carried over unchanged; legacy `Preparing` stays `Preparing` |
| Refusal by old binaries | `try_version` (`serializer.rs:36-44`) returns «newer version» on open and import. Check in e2e on a real pinned old CLI, as `PQ_ROOT_WALLET_PLAN` A3.7 requires |

### 5.3 Reconciliation with `PQ_ROOT_WALLET_PLAN.md:343` (v4 for root)

**Problem:** both plans call their format «v4», but with different contents. Two incompatible «v4» are unacceptable.

**Rule [M]:**
- the version number is assigned **at the moment the writer is merged**, not in the plan;
- in plans write «next payload version»;
- each following incompatible format gets its own number and reads all previous ones.

| Order | Result |
|---|---|
| **1R first (likely: needed by the TS wallet, root comes before Mainnet)** | 1R = v4 (`Reserved`, `drafts`). Root = **v5**: reads v4, v3, v2, 0/1; adds root fields at the end of the inventory |
| Root first | Root = v4; 1R = v5 with the same rule |
| Ready at the same time | One migration and one version (the owner allowed this) |

**Proposed edit of the A3.2 text (I do not apply it):** replace «Candidate writer payload v4…» with «Candidate writer: the next unused payload version at merge time, with explicit readers for every earlier supported layout (including any intervening non-root version)».

Layout compatibility: both 1R and root add fields **at the end** of `PaymentKeyInventory`, so the next version adds one `V<n>` reader without re-encoding old fields. Orthogonality: the key's `material/version/suite` (PK:60-62) does not depend on the payload version (decision 1 of rev. 3).

### 5.4 Verifiable checkpoint before the irreversible migration

The goal is a copy, recoverable by both the old and the new client, that cannot be silently slipped in as the current wallet.

1. **Migration is an explicit step**, not a side effect of the first write. The new client opens a v3 profile but **does not write** to it until migration is done. Opening already only reads now (IF:166-187).
2. **Checkpoint = an export artifact in v3 format with conservative restore marking**, as in the existing `try_export` (IF:377-387):
   - `retire_fresh_keys()`;
   - `restore_operations(0)`: unsigned → `Abandoned`, signed ones are marked `restored`, the scope is chosen at the first new operation.
   - Even if such a copy is put in place of the live file, it behaves as a **restored copy**: free keys are not issued again, old unsigned operations do not come alive, signed ones are sent only explicitly. There is no silent rollback to a stale "authoritative" state.
   - A v3 writer is needed only for the checkpoint: the source is v3, so `Reserved` cannot be in it.
3. **Publication:** `durable::publish_new` into a file with a **non-profile** name `<profile>.v3-checkpoint-<sha8>.qaspa-backup`, so that the client never opens it as a profile. The default path is next to the profile, optionally external media.
4. **Verification:** re-read the file from disk, compare SHA-256 and restore in isolation through the existing `restore_in_isolation` (IF:334-357, `try_import` + reopen). Compare the set of keys and the digest of each batch (`verify_restored_batch`, PK:345-368), and the number and original bytes of signed operations and chain records.
5. **Only after successful verification** one durable v4 write, in whose inventory `MigrationCheckpoint { sha256, from_version: 3, created_ms }` is recorded. An error of any step before the `rename` of this write, including lack of space, means: there is no migration, v3 stays untouched. An error after `rename` (directory synchronisation) gives `WalletStorageUncertain` (`wallet/core/src/storage/local/wallet.rs:148-160`): the file may already be v4. Then one cannot consider the migration not to have happened and keep writing: the profile must be reopened and checked by the version read and `MigrationCheckpoint`.
6. Coverage receipts of old backups remain valid: the new client reads v3.

**Limitations (honestly):**
- the checkpoint becomes stale with the first new operation and does not replace a current backup;
- it lies next to the profile and does not protect against loss of the device unless taken outside;
- a manually substituted old **full copy of the profile file** (not a checkpoint) is still indistinguishable from the current one (WALLET_RECOVERY:94). The checkpoint does not remove this general limit.

### 5.5 Flow and confirmation recorded together with `Signed`

Unchanged compared with rev. 3 (appendix, §5.3), with two refinements:
- the consent period works per §5.1;
- the native dialog has two buttons: «Confirm» and «Cancel payment» (explicit cancellation). Closing the window is not cancellation.

Conditions (i)-(v) and the proposed text for `PHASE_1_PQ_WALLET.md:161` and `WALLET_RECOVERY.md:118` are kept from rev. 3 and given below.

**Proposed text for `PHASE_1_PQ_WALLET.md:161` (a proposal, not an edit):**

> | User confirmed | Consent is single-use and bound to one immutable plan revision (operation handle, revision, network/chain, exact inputs with their UTXO context, outputs, received amount, fee, total debit and change) and to the current unlock session. It is shown only after the operation and its input/change reservations are durable (`Reserved`). Consent is not stored as a separate record: it becomes durable together with the signed result. Before that result is persisted, the wallet rechecks, under the short profile writer, the session, revision, operation state and absence of cancellation; any mismatch discards the late signing result. Consent expiry, a crash or a lost write acknowledgement before the signed record is durable requires a new confirmation, never automatic signing; the reservation stays until explicit cancellation. Once the signed record is durable, only its original bytes are submitted. A changed transaction returns to confirmation. |

The send-all risk in v3 and its closure in v4 are as in rev. 3:
- **v3:** PAY:1030-1035 and 1161-1165 check the amount, not the identity of the input set.
- **v4:** an old binary does not open the file; `Reserved` stores the exact inputs; the commit requires them to equal the plan; legacy send-all goes through `replan`.

### 5.6 Change keys, journal and capacity

**Change key (decision 2):**
- after durable reservation the key **never** returns to `Fresh`: neither on cancelling `Reserved` nor (a fix of the existing code) on cancelling `Preparing` (PK:1653-1660);
- the earlier argument in the code (PK:1648-1649) is wrong (§4).

**How to minimise consumption:**
- (1) preview without writing;
- (2) `reserve` only on explicit action;
- (3) `replan` of the same operation reuses its key (`reserve` returns the held `Allocated(op_id)`, PK:409);
- (4) closing the dialog does not cancel the operation;
- (5) show the remaining covered free change keys (based on `PaymentCapacity` from #90 or its analogue) and warn in advance: at < 25% of the last batch or < 8 keys (preliminary) «create and verify a new batch of keys»; at 0 `reserve` refuses with `PaymentKeysExhausted(Change)` (PK:417).

**Compaction and monotonicity. Checking `retired_through`: I refute my own proposal of rev. 3.**
- IDs have the form `<retry_scope>-<seq>`; `seq` is monotonic (PK:1550-1556), restore chooses a new scope (PK:1590-1592, IF:220).
- An interleaving example: `seq` 3 = `Signed` (live), 5 = compacted `Cancelled`, 6 = `Reserved`. A watermark `retired_through = 5` would claim "everything ≤ 5 is retired", although 3 is live. It would become an error only if the lookup consulted the mark before the record.
- **The mark is not needed at all.** Lookup rule: the record exists → return it. The record is absent and `scope == retry_scope && seq ≤ next_operation` → «retired». The record is absent and `seq > next_operation` → «unknown, never issued». A foreign scope → «unavailable» (WALLET_RECOVERY:148).
- This is correct under any interleaving, because records disappear **only** through compaction.
- **Needed fix against re-creation:** `begin_operation`/`begin_sweep` currently **create** an operation for any unknown id (PK:1359-1380, 1412-1430). Creation must be allowed only for a just-issued id (`scope == retry_scope && seq == next_operation` in the same write, through a combined `new_operation_id` + `begin`). Otherwise a `resume` or facade path after compaction could re-create a removed operation.
- Today `pq_resume` first reads the operation (PAY:1158 → 1209) and fails on an unknown id. But this is a protection of the calling code, not an invariant.

**What can be compacted:**
- **only** `Cancelled` with `transaction == None` and `cancelled_ms` ≥ 7 days ago, at journal occupancy ≥ 75%, in the short write that creates a new `Reserved`;
- never: `Reserved`, `Preparing`, `Signed`, `Submitting`, `Submitted`, `Accepted`, `Abandoned`, `Cancelled` with a signed transaction;
- old v3 `Cancelled` records have no `cancelled_ms`: they cannot be compacted until the window is counted from the moment of migration (`cancelled_ms := migration_ms`). This is conservative.

**Capacity is a separate calculation (compaction does not solve it).**
- *Keys:* each payment with change permanently spends 1 change key; each receive address 1 key; each cancelled operation 1 change key. Keys are never removed (§9, WALLET_RECOVERY:283).
- *The profile* is exhausted at about `payments_with_change + receive_addresses + cancelled ≈ MAX_INVENTORY_KEYS − service ones` (master 1024, #90 2048). Example: 2 payments and 1 address a day is about 3 keys a day, that is ~340 days (1024) or ~680 days (2048). Plus every 64 keys a new batch with backup and custody verification.
- *Journal:* signed records are not removed; the limit is 1024 (master) or 2048 (#90); compaction of cancelled ones does not extend it.
- *Snapshot size:* each write rewrites the whole encrypted snapshot (IF:285-330). An operation with 6 ML-DSA-44 inputs stores about 6 × 3739 bytes of signature (`constants.rs:46`), that is ≈ 22-23 KB. 2048 such operations give tens of MB on **each** write, and 1R adds writes (reserve, cancel). [N] Real figures are given by `snapshot_bounds_are_measured` (PK:1085; on #90 «synthetic six-input operations»); I did not run it. For ML-DSA-87 the size will grow further.
- *Long-term options* (not decisions, [M]): profile rotation (new profile + transfer of funds); a root wallet with a deterministic range (PQ_ROOT_WALLET_PLAN §2.2, the same limit of 0..2047 slots); compaction of **resolved** records after a retention window with consequences for deep reorgs (WALLET_RECOVERY:291); moving the journal out of the monolithic snapshot. Each option is a separate decision after measurements.

## 6. Trust boundary (rev. 4)

### 6.1 Levels by release

| Release | Desktop | Mobile |
|---|---|---|
| Spike | Electron main dialog, `confirm` under the cargo feature `spike-js-confirm` | — |
| Devnet/Testnet without real funds | **D1** acceptable | Native UI in process (isolation hypothesis, §6.4) |
| Releases with money | **D2** + platform key protection + independent native confirmation. Amount limits are not considered compensation | Native UI + platform key protection + check of the hypothesis of §6.4 |

The facade contract (no `confirm` from JS, only session id, `request_confirmation` inside Rust) is as in rev. 3 §6.2.

### 6.2 D2 as an internal part of the application

- `qaspa-wallet-agent` is built and signed together with the application and lies inside the bundle. Electron main launches it automatically as a child process; there is no manual daemon launch.
- The agent owns the profile file and `ProfileLock`, `Secret`, keys, the plan registry and **its own** native window: password entry and confirmation on its own main thread.
- Main communicates with it over a pipe/unix socket (Windows: named pipe with ACL) using the protocol of §6.2 of rev. 3 and receives only view DTOs and a session id.
- **Authenticity check:** main verifies the signature of the agent binary before launch (notarisation/codesign on macOS, Authenticode on Windows; on Linux a package manager or package signature, [N]). The agent accepts a connection only from the parent: socketpair/inherited descriptor, not a named socket.
- **Anti-debugging:** Linux `prctl(PR_SET_DUMPABLE, 0)`; macOS hardened runtime without `get-task-allow`; Windows process mitigation policies ([N] do not fully protect against the same user).
- **Independent confirmation:** the summary is drawn by the agent's window. Additionally, where possible, an OS presence prompt with text from Rust: macOS `LAContext.evaluatePolicy(localizedReason:)`, Windows `UserConsentVerifier`. [N] How well this OS text is protected against forgery by another process of the same user was not checked.

### 6.3 Platform key protection, independent of recovery

**Scheme [M]:**
- **Local file:** `Enc_device(Enc_password(payload))`. The outer layer is a key `K_dev` in the platform store with an ACL on the agent's signature and a user presence check.
- **Export and backup:** **only** `Enc_password(payload)`, the current export format (IF:377-387) without the device layer. Recovery after loss of the device uses the password and backup (later the mnemonic), without the OS keystore.
- **Loss or invalidation of `K_dev`** (biometry change, OS reinstall) makes the local file unreadable. Recovery is from a backup, and **the journal not backed up** (in-flight `Signed`/`Submitting`) is lost. Therefore:
  - (a) choose the ACL so that the key is not invalidated by a biometry change: `.userPresence`, not `.biometryCurrentSet`;
  - (b) a warning in the UI;
  - (c) [M] consider a second wrapping of `K_dev` encrypted with the password, so that losing the keystore does not make the file unreadable. This weakens protection against theft of file and password; an owner decision.
- **What it gives:** a stolen file and a lured-out password are useless without `K_dev`, and `K_dev` is given only to an agent with the right signature after user presence (macOS and Windows Hello).

| OS | Mechanism | Protection against malware of the same user | Note |
|---|---|---|---|
| macOS | Keychain item with `SecAccessControl(.userPresence)` and an ACL on the agent's code signature; a Secure Enclave key for the wrapping | Good [N] | Developer ID signature needed; [N] data-protection keychain requires entitlements |
| Windows | Windows Hello `KeyCredentialManager` (TPM key, user confirmation) | Medium to good [N] | **DPAPI does not fit:** readable by any process of the same user |
| Linux, Secret Service (libsecret: gnome-keyring, KWallet) | Storing `K_dev` in an unlocked session | **Weak:** any user process reads the items via D-Bus; there is no per-app ACL | Protects only "at rest" outside a session |
| Linux, kernel keyring (`keyctl`) | Key cache in the user/session keyring during the session | Weak against the same UID; does not survive reboot | Useful as a non-swap cache, not as protection |
| Linux, TPM 2.0 (tpm2-tss): seal `K_dev` + PIN (authValue, brute-force protection) | Binding to the device, limited attempts | Medium: without a PIN a user process with access to `/dev/tpmrm0` (group `tss`) can unseal | Presence of and permissions on the TPM differ between distributions [N] |
| Linux, FIDO2 key (`hmac-secret`) | `K_dev` is derived from a hardware key with a touch | Good (physical presence) | Needs hardware; UX |
| Linux, key from password (Argon2id, as now) | Without binding to the device | No protection against "file + password" | Baseline |

**Linux [M]:** baseline is the key from the password; optionally, after practical verification, TPM2 with PIN or FIDO2. **We do not promise equal protection on all OSes**: Linux will probably remain the weakest desktop until verified.

**Price of D2 + key protection:**
- D2 ~1 800-3 000 lines: protocol, lifecycle, native windows on 3 OSes, packaging and signing of a second binary;
- key protection macOS/Windows ~400-800 lines, Linux TPM2 or FIDO2 another ~400-700;
- CI on three OSes.

### 6.4 Mobile: isolation is a HYPOTHESIS

The statement "JS cannot load native code" is true for the platform (iOS forbids execution of unsigned code). But **the boundary is defined by the set of native modules available to JS**, and it has not been checked. Specific attack paths that must be ruled out by checking:
1. **File modules** (for example `expo-file-system` or analogues): JS can read the encrypted wallet file from the application sandbox. Together with a fake JS password screen this is the same "file + password" attack as on desktop. So on mobile too a `K_dev` wrapping is needed (Keychain with `SecAccessControl`, Android Keystore with `setUserAuthenticationRequired` and `BiometricPrompt` with `CryptoObject`) and storing the file outside paths available to JS modules [N].
2. **Modules with reflection or general access** (Android JNI bridges, eval-like ones, the Hermes debug inspector in release, dev menu): check that they are absent from the product build.
3. **Re-registration of `NativeUi` or calling native confirmation from JS:** registration only from `AppDelegate`/`Application.onCreate`, a repeat is forbidden; check on the build.
4. **Overlay and tapjacking (Android):** `FLAG_SECURE`, `filterTouchesWhenObscured`, check on a real device.
5. **Secrets in memory** of a process shared with the JS engine: a native exploit of the JS engine gives access to everything. This is a residual risk without a separate process.

**Criterion for lifting the hypothesis:** an inventory of all native modules of the product build + attempts from JS to read the wallet file, invoke confirmation and replace the UI on iOS and Android. Until then, say only "presumed isolation".

## 7. Exact change locations (additions to rev. 3 §7)

- **PK:1353-1433:** `begin_operation`/`begin_sweep` create a record only for a just-issued id (combine with `new_operation_id`, PK:1550-1556).
- **PK:1648-1669 `cancel_operation`:** neither `Reserved` nor `Preparing` releases the change key; fix comment 1648-1649; record `cancelled_ms` in `drafts`.
- **PK:199-209:** `drafts` (with `cancelled_ms`) and `MigrationCheckpoint`; **without** `retired_through`. **PK:1334-1336 `operation()`:** distinguish «retired», «unknown» and «unavailable» per the rule of §5.6.
- **IF:166-187, 377-387:** a mode "v3 opened read-only until migration"; a v3 checkpoint writer based on `try_export`; verification through `restore_in_isolation` (IF:334-357).
- **`payload.rs:23, 85-89`:** version "next free at merge" (currently 4).
- **Facade:** `capacity()` (remaining keys and records), list of unfinished drafts, `migrate_with_checkpoint(path)`.
- **Documents (proposals, not edits):** `PHASE_1_PQ_WALLET.md:161`, `WALLET_RECOVERY.md:118`, `PQ_ROOT_WALLET_PLAN.md:343` (version number).

## 8. Mandatory tests (additions to rev. 3 §8, #1-15; #3 and #12-13 replaced)

- **#3 (replaced).** Stale or expired consent after the dialog: 0 signatures, `Reserved` remains, new confirmation; on a plan change, `replan` (rev+1) with the same change key.
- **#12 (replaced).** Cancelling `Reserved` and `Preparing`: inputs are free, change key `Allocated(op_id)` and never `Fresh`; a new operation takes another key.
- **#13 (replaced).** Compaction with interleaving: live `Signed` with seq 3, removed `Cancelled` 5, `Reserved` 6 → `operation(3)` and `operation(6)` return records, `operation(5)` is «retired», `seq 9 > next_operation` is «unknown»; `begin_operation("…-5")` refuses; new id = `next_operation + 1`; signed and unresolved records are not removed even at 100%; `Cancelled` younger than 7 days from **cancellation** is not removed; migrated v3 `Cancelled` are counted from the moment of migration.
- **#16.** Checkpoint: migration without a successful checkpoint (no space, wrong SHA, failed isolated restore) does not write v4, the v3 file is byte for byte the same. Separately: an error after the `rename` of the v4 write gives `WalletStorageUncertain`; after reopening both outcomes are acceptable, and the state is checked before the next write. A checkpoint put in place of the profile opens as a restored copy: free keys `Retired`, unsigned `Abandoned`, signed ones require explicit resume. The checkpoint is imported by a **real pinned old CLI**.
- **#17.** Version numbering: the next version's reader (v5) reads v4 and v3; a test enumerates all versions from 0 to the maximum (following `reported_versions_match_real_readers_and_writers` from #90).
- **#18.** Key warning: at the threshold a warning is issued, at 0 `PaymentKeysExhausted(Change)` before writing; preview does not spend keys.
- **#19.** Boundary (D1/D2, mobile): product build without `spike-js-confirm`. D2: the agent rejects a connection not from the parent; dump and `ptrace` of the agent by the same user are refused (Linux, macOS). Loss of `K_dev` does not prevent recovery from a password-only backup.
- **#20.** Mobile (hypothesis check): from JS one cannot read the wallet file, invoke confirmation or re-register the UI.

## 9. Risks and unknowns (rev. 4)

1. **Profile capacity** (keys, journal, snapshot size) is the main long-term risk. Compaction does not solve it; a separate calculation and measurements are needed (§5.6).
2. **Forgotten `Reserved`** hold funds until explicit cancellation (§5.1).
3. **Loss of `K_dev`** means recovery from a backup with loss of the journal not backed up (§6.3).
4. **Linux desktop** without verified TPM2 or FIDO2 is weaker than macOS and Windows; we do not promise equality.
5. **Isolation on mobile is not verified** (§6.4).
6. **The checkpoint** does not protect against manual substitution of a full copy of the profile (the general limit WALLET_RECOVERY:94).
7. **The format version number** conflicts with the root plan until A3.2 is fixed (§5.3).
8. **The existing code contradicts the document** (PK:1653-1660 vs WALLET_RECOVERY:120) and contains a wrong comment (PK:1648-1649). A Qaspa issue is needed (I do not publish it).
9. **The thresholds** 75%, 7 days and 8 keys / 25% are preliminary, until measurements.
10. [N] I did not run: the generator without a signer; independence of storage mass from the script; `snapshot_bounds_are_measured`; behaviour of the old CLI on v4; AppKit, Win32 and GTK in the agent; Keychain ACL and Windows Hello; TPM permissions in distributions; the set of mobile modules; `main.ts` from finding 2.
11. PR #90 is a candidate. When it is merged the limits become 2048, and the v4 readers must be built on top of its `FIRST_PAYMENT_KEYS_VERSION`.

## 10. Recommendation and size (rev. 4)

**1R-v4 (number: the next free one at merge):** `Reserved`, consent period separate from draft lifetime, explicit cancellation, change key retained, compaction only of `Cancelled` without a transaction ≥7 days after cancellation, a lookup rule without a watermark, a checkpoint before migration. Desktop: D1 only for Devnet/Testnet; for money D2 + `K_dev` + native confirmation. Mobile: native UI, isolation under verification.

| Part | Assessment | Lines |
|---|---|---|
| Core: v4, migration with checkpoint (v3 writer, verification) | `🎯 7   🛡️ 9   🧠 7` | ~400-600 |
| Core: `Reserved`, reserve/replan/commit, cancellation, compaction, lookup rule, preview, remaining keys | `🎯 7   🛡️ 8   🧠 7` | ~400-600 |
| Facade (session, registry, `NativeUi`, DTO, capacity, draft list) | `🎯 7   🛡️ 8   🧠 6` | ~400-550 |
| Tests #1-20 | — | ~900-1 300 |
| **Total core and facade (spike, Devnet/Testnet with D1)** | `🎯 7   🛡️ 8   🧠 7` | **~2 100-3 050** |
| Mobile native UI (iOS + Android) | `🎯 6   🛡️ 7   🧠 6` | ~600-1 000 |
| Check of the mobile isolation hypothesis | `🎯 6   🛡️ 8   🧠 5` | ~200-400 |
| D1 (Testnet) | `🎯 6   🛡️ 5   🧠 7` | ~700-1 100 |
| D2 (releases with money) | `🎯 5   🛡️ 7   🧠 9` | ~1 800-3 000 |
| `K_dev` for macOS and Windows | `🎯 6   🛡️ 8   🧠 7` | ~400-800 |
| `K_dev` for Linux (TPM2 / FIDO2) | `🎯 4   🛡️ 6   🧠 8` | ~400-700 |
| Mobile `K_dev` | `🎯 6   🛡️ 8   🧠 6` | ~300-500 |

D1's reliability is low because isolation from main is weak, and therefore D1 is not suitable for money.

**Decisions needed from the owner:**
1. The merge order of 1R and root, and with it the version numbers.
2. Whether a second password wrapping of `K_dev` is needed (a trade-off between availability and strength).
3. Which Linux mechanism to check first: TPM2 or FIDO2.
4. Final thresholds after measurements.
5. The approach to long-term profile capacity.

---

## Appendix: sections of rev. 3 that rev. 4 refers to

Restored from the log of the same working session; not checked against the original rev. 3 file, since it was not preserved. This is historical text: where they differ, rev. 4 above applies. The «§» references inside the appendix refer to rev. 3. In particular, replaced: tests #3, #12 and #13 (§8 above); the consent period and refusal in the dialog (§5.1: TTL expiry and dialog closing do not cancel `Reserved`); `retired_through` (removed, §5.6); desktop trust boundaries (§6).

### Rev. 3, 5.3 Flow and confirmation recorded together with `Signed`

1. **preview** (§5.5): without writing to disk.
2. **reserve(request_id, intent)**:
   - without the writer: `pq_verify_node` → scan → `Generator::try_new(.., None, ..)` (PQ mode by change address version, generator.rs:393) → unsigned `SignableTransaction` → shape checks;
   - short writer: duplicate gate (PK:1575-1585 taking `Reserved` into account), `new_operation_id`, reservation of a **specific** change key, record `Reserved{rev=1}` with `inputs`, `change`, `fee`, `from`=inputs, `max_fee`=fee;
   - if the inputs have been taken, the plan is rebuilt automatically, because the user has not seen anything yet;
   - the plan with `digest(rev)` is put into the RAM registry; `request_id` is deduplicated (WALLET_RECOVERY:152).
3. **Dialog** (asynchronous; writer and RPC are not held).
4. **The dialog response** takes the plan out of the registry (one-time use). A refusal turns the operation into `Cancelled`.
5. **Checks after the dialog, without the writer:**
   - the session is the same and not locked, the profile is the same and not `uncertain` (IF:250-258), TTL has not expired;
   - `pq_verify_node` (chain id, genesis, synced) and `network_id`;
   - every input exists at the node with the same UTXO entry and is mature;
   - the digest is recomputed and has not changed.
   On any discrepancy there is no signature and no auto-rebuild: the operation stays `Reserved`, then `replan` (rev+1) and a **new** confirmation.
6. **Signing in RAM** and verification: the tx without scripts and mass is byte for byte equal to the plan, the fee equals the plan, the txid matches (additionally).
7. **Short writer, commit:** session, `rev` and `Reserved` state have not changed, there is no cancellation, only this operation holds the inputs, change is `Allocated(op_id)` → `attach_signed` → `Signed`. Otherwise the late result is thrown away.
8. **`pq_submit`** unchanged (PAY:1122-1152).

**Conditions under which confirmation without a separate record is correct** (decision 2):
- (i) `Reserved` with reservations is already on disk before the dialog is shown;
- (ii) consent is one-time and bound to `(op_id, rev, session_id, digest)`;
- (iii) a crash or a lost write acknowledgement before durable `Signed` requires a new confirmation;
- (iv) after durable `Signed` only the original bytes are used (PK:1488-1503);
- (v) before writing the signing result, the session, revision, state and absence of cancellation are re-checked.

**Proposed text for `PHASE_1_PQ_WALLET.md:161` (a proposal, I do not edit the file):**

> | User confirmed | Consent is single-use and bound to one immutable plan revision (operation handle, revision, network/chain, exact inputs with their UTXO context, outputs, received amount, fee, total debit and change) and to the current unlock session. It is shown only after the operation and its input/change reservations are durable (`Reserved`). Consent is not stored as a separate record: it becomes durable together with the signed result. Before that result is persisted, the wallet rechecks, under the short profile writer, the session, revision, operation state and absence of cancellation; any mismatch discards the late signing result. A crash or lost write acknowledgement before the signed record is durable requires a new plan revision and a new confirmation, never automatic signing. Once the signed record is durable, only its original bytes are submitted. A changed transaction returns to confirmation. |

Accompanying edit for `WALLET_RECOVERY.md:118` (also as a proposal): add to the «Accept signing result» row «…and consent for that revision is persisted only with the signed result; no separate pre-signing consent record».

### Rev. 3, 5.4 The send-all risk in v3 and how v4 closes it

- **[F] Risk in v3.** `pq_resume` for send-all (PAY:1161-1165) calls `pq_prepare(.., None)` → `pq_prepare_from(.., only=None)`. There **all** available outputs are chosen anew, and only their count ≤ 6 and `total == amount` are checked (PAY:1030-1035). The identity of the original input set is not checked: another set with the same sum will pass.
- **Why it is dangerous.** In 1R-v3 an old binary, seeing a send-all draft, would sign on an explicit `resume` a different input set from the confirmed one. Plus the general risk of auto-signing any `Preparing`.
- **How v4 closes it:**
  - an old binary does not open a v4 file at all (`serializer.rs:36-44`);
  - the new binary never signs on `resume` either `Preparing` or `Reserved`;
  - `Reserved` stores the **exact** inputs, and the commit (§5.3 item 7) requires them to equal the plan;
  - a legacy send-all `Preparing` from v3 passes only through `replan` → `Reserved` with an explicit set → confirmation, where the summary shows the exact amount to receive `total − fee`.
- **Residual risk:** old binaries continue to behave this way with their **own** v3 files until updated. This is existing behaviour, v4 does not touch it.

### Rev. 3, 5.5 Non-durable preview (fee preview)

`preview_payment(intent) -> PreviewView {receive_amount, fee, total_debit, change_amount, inputs_count, warnings, estimate: true}`:
- without the writer, without `op_id`/`plan_id`, without key reservation, without writing;
- called on every form change, with debounce on the UI side.
- **Change in the preview:** a placeholder script of the same class and length (PQ, 32-byte commitment). Compute mass depends on the script length (`wallet/core/src/tx/mass.rs:287-289`), and the dust rule on the script class (mass.rs:68-69). So the fee matches the real one. [N] That storage mass does not depend on the script content (only on amounts) I did not check in the code; a test "preview fee == reserve fee" is mandatory.
- The preview does not guarantee the result: inputs may change. The binding summary is only in the dialog after `reserve`.

### Rev. 3, 5.6 Change key on cancellation and journal consumption

**Divergence 1, [F].** `WALLET_RECOVERY.md:120` requires keeping the change key on cancellation. The current code **already** violates this for `Preparing`: `cancel_operation` returns the key to `Fresh` (PK:1653-1660). The previous version of my design inherited this.

**Solution for v4 [M]:** cancelling `Reserved` moves the operation to `Cancelled`, inputs are released, **the change key stays `Allocated(op_id)`** (per the document, without weakening it on my own). Bring the `Preparing` branch of `cancel_operation` to the same rule. This is a code change; a Qaspa issue about the existing divergence is needed (I do not publish it).

The price is burnt keys. Each cancelled draft permanently occupies one change key. Covered batches: up to 64 keys, up to 1024 in total (PK:28-31). Each new batch requires a verified backup and custody.

Measures so that keys burn rarely:
- (a) keys are not spent on preview (§5.5);
- (b) `replan` of the same operation reuses its key (`reserve` returns the already held key, PK:409);
- (c) "back to editing" without changing the intent keeps `Reserved` until TTL and does not cancel it;
- (d) changing the amount or recipient is a new operation (PK:1355-1357), and the old one is cancelled.

If the owner finds the consumption unacceptable, an **explicit document edit** is needed: allow releasing a key that was never signed and whose address did not leave Rust. This is the previous behaviour of the code, but the decision is the owner's.

**Divergence 2: `MAX_OPERATIONS` = 1024, records are not removed (PK:32-35).** Retention policy [M], based on §9 (WALLET_RECOVERY:286):
- drafts are created only by explicit user action, preview does not consume the journal;
- **only** `Cancelled` without `transaction` **may be compacted**, that is, never signed and never «possibly submitted». The record is removed; `next_operation` is monotonic and the handle is not reused (PK:1550-1556); `retired_through` or a retired set answers «retired/unavailable»; the key stays `Allocated(op_id)` (ownership and watching are preserved);
- **do not compact:** `Reserved`, `Signed`, `Submitting`, `Submitted`, `Accepted` (unresolved or with original bytes), `Abandoned` (restore evidence), `Cancelled` with a signed transaction (it may have leaked);
- **when:** in the same short write that creates a new `Reserved`, if ≥ 75% of the limit is occupied. The oldest suitable records older than the retention window are removed (I propose 7 days; the window is the owner's decision).
- at 100% of the limit without compaction candidates the current behaviour is kept: new payments stop with a clear message (PK:1435-1442).

### Rev. 3, 6.2 Product: minimal implementation

**Facade contract without trusted confirmation from JS:**

```
unlock() -> SessionId                 // Rust calls NativeUi::password(); JS receives only an opaque id
lock(session_id)
preview_payment(session_id, intent) -> PreviewView
reserve_payment(session_id, request_id, intent) -> ReservedView{op_id, rev}
request_confirmation(session_id, op_id, rev) -> OperationView | Denied | Stale | SessionLocked
replan(session_id, op_id) -> ReservedView{rev+1}
cancel / resume / operation / operations
```

There is neither `confirm(plan_id, true)`, nor password acceptance, nor a consent token. `request_confirmation` inside Rust calls `NativeUi::confirm(summary)`, waits for the answer of the **native** component and continues with §5.3 items 4-8.

**Where `NativeUi` is implemented** (a Rust trait; registered **from native code at startup**, not from JS; re-registration is forbidden so that JS cannot replace the UI):

| Platform | Minimum in one process | What it gives against compromised JS | Lines |
|---|---|---|---|
| **iOS** | UniFFI callback interface in Swift: a `UIViewController` with `UITextField(isSecureTextEntry)` for the password and a summary screen; `LocalAuthentication` optional. Registration in `AppDelegate` | **Strong.** JS (Hermes) cannot load native code: iOS forbids it, LMU is off. Without a native exploit JS cannot read memory or press the button | ~300-500 |
| **Android** | Kotlin: `Activity` or `DialogFragment` with `FLAG_SECURE` and `filterTouchesWhenObscured` (overlay/tapjacking protection); `BiometricPrompt` optional. Registration in `Application.onCreate` | **Strong**, provided that no native module gives JS code loading or arbitrary JNI. [N] This has to be checked against the set of modules | ~300-500 |
| **Desktop (Electron), D1** | The addon itself draws native windows via OS APIs: macOS `NSAlert` + `NSSecureTextField` (objc2), Windows `TaskDialogIndirect` + `CredUIPromptForWindowsCredentials` (windows-rs), Linux GTK4 or a separate pinentry-like process | **Weak.** Protects against the renderer, against errors of main and against JS without native capabilities. But Node in main **by itself** can run native code (`process.dlopen`, `child_process`). A compromised main can read the addon's memory, replace it or invoke a native click | ~700-1 100 |

**Unknowns for D1 [N]:** on macOS AppKit requires the main thread, and that is the thread of Electron and Node; a modal `runModal` blocks main's event loop for the duration of the dialog. Linux: GTK is already initialised by Electron on the main thread, a second GTK loop from an addon is risky; a separate small pinentry-style process for the UI is safer.

### Rev. 3, 7. Exact change locations (1R-v4)

- **PK:1215-1232:** variant `Reserved` last; doc comments of `Preparing` («legacy v3 intent; never signed automatically») and `Reserved`.
- **PK:1264-1269:** `holds_inputs` + `Reserved`.
- **PK:199-209:** fields `drafts` and `retired_through`; **PK:211-240:** add `PaymentKeyInventoryV3` and `From`. Re-check the V2 → current chain: V2 currently maps directly to current.
- **`wallet/core/src/storage/local/payload.rs:23, 85-89`:** version 4, branch 3.
- **PK:1353-1433:** `reserve_draft`/`replan` based on `begin_operation`, `begin_sweep`, `set_operation_inputs`, `reserve` (PK:404-424, the "expected commitment" variant).
- **PK:1446-1484 `attach_signed`:** accept only `Reserved` with equal inputs/change/fee and rev; `Preparing` → refusal.
- **PK:1575-1585 `matching_unresolved`:** + `Reserved`. **PK:1590-1599 `restore_operations`:** + `Reserved` → `Abandoned`. **PK:1650-1669 `cancel_operation`:** `Reserved`/`Preparing` → `Cancelled`, do **not** release the key.
- **PK:1435-1442:** compaction before refusal on the limit; **PK:1085-1147:** re-measure the limits.
- **PAY:1010-1119:** split into `pq_build_plan` (`signer=None`), `pq_preview` (placeholder change) and `pq_sign_plan`.
- **PAY:882-982:** wrappers reserve → confirmation (CLI: y/N). **PAY:1157-1191:** `Preparing`/`Reserved` → `NeedsConfirmation`. **PAY:986-993:** use on deny and TTL.
- **`cli/src/modules/pq.rs:209-305`:** summary, y/N, display of `reserved` and of the legacy intent.
- **New:** facade with session, registry and `NativeUi`; napi (main only); UniFFI; native UIs.
- **Do not touch:** consensus, platform gate, `signer.rs`, `reconcile`, `PaymentKeyRecord` and suite.

### Rev. 3, 8. Mandatory tests

1. **One-time use:** two parallel responses to one confirmation give exactly one `Signed`; one `request_id` gives one `op_id`; deny with a repeat gives `PlanGone`.
2. **Competing operations:** durable reservations of inputs and change do not overlap.
3. **Stale after the dialog** (input, node, TTL, profile, plan substitution in memory): 0 signatures, operation `Reserved`, only `replan` with a new confirmation.
4. **Lock while the dialog is open:** `SessionLocked`, `Secret` zeroised, registry empty, `Reserved` in place.
5. **Signing completed after cancellation:** the commit refuses, there is no `Signed`, the key stays `Allocated`.
6. **Lost response after `Signed`:** a repeat gives `PlanGone`, `operation_by_request` shows `Signed`, `resume` sends the same `full_hash`, there is no second operation.
7. **Write stages** (wallet.rs:142/153/158), separately for `reserve` and for `Signed`:
   - **TempSynced:** an ordinary error and memory rollback (IF:310-320), the session keeps writing, the previous state is on disk;
   - **Renamed:** `Uncertain`, writes are forbidden, sending is impossible; after reopen check **both** outcomes: previous state → new confirmation, `Signed` → the same bytes;
   - **DirSynced:** `Uncertain`, although the data is durable; after reopen `Signed`, the same `full_hash`;
   - plus killing the process at each stage.
8. **Migration:** fixtures v0/v1/v2/v3 (including legacy `Preparing`, send-all `Preparing`, `Signed`, `Submitting`, `Accepted` with a chain record) → reading by the new client → keys, coverage, custody, `retry_scope`, `next_operation` and chain records preserved byte for byte → first v4 write → repeated reading.
9. **Clean refusal of the old format:** a v4 file and a v4 backup read by code with `STORAGE_VERSION=3` give the error «newer version», not a panic or a partial read. In the repo this is checked by substituting the constant; a real old binary in e2e [N].
10. **Legacy `Preparing` is never signed:** `resume` → `NeedsConfirmation`. For send-all, `replan` fixes the exact set, the commit refuses a different set with the same sum (the §5.4 regression).
11. **Restore e2e from `Preparing`/`Reserved`:** `Abandoned`, without signing; run.sh does not cover this path.
12. **Cancellation retains the change key:** `Reserved` → `Cancelled`, key `Allocated(op_id)`, a new operation takes another key, `replan` reuses the same one.
13. **Compaction:** only `Cancelled` without a transaction are removed; the handle answers «retired», the sequence is not reused, the key stays `Allocated` and watched; at 100% without candidates new payments stop.
14. **Preview:** writes nothing (the file revision does not change, `operations().len()` is the same); the preview fee equals the `reserve` fee with unchanged UTXOs.
15. **Boundary:** the product build has no `confirm(plan_id, approved)` symbol (feature gate); there are no secrets or change address in the DTO; `NativeUi` cannot be re-registered.
