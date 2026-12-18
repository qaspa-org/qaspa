# Phase 1 — Shared PQ Payment Core and the Stage B Wallet

**Status:** Implementation plan; no runtime result is claimed.

**Release:** Stage B, with the same payment foundation retained for Stage A.

**Parents:** [Product scope](../QASPA_MVP.md), [acceptance](../MVP_ACCEPTANCE.md), [upgrade compatibility](../UPGRADE_COMPATIBILITY.md).

**Implementation detail:** [Wallet ownership, durable operations and recovery](../details/WALLET_RECOVERY.md) defines minimal records, authenticated storage placement, writer/commit boundaries, coverage receipts, snapshot selection and bounded retention for these same packages.

**Avoid recovery refactors without delaying implementation:** follow the [Wallet handoff / RQ-06/RQ-13 timing matrix](../research/MVP_DECISION_IMPACT_AND_HANDOFFS_2026-12-07.md). W1 native atomic writer begins independently; W2 persists C's exact `ml-dsa-seed` material-kind/version, suite, chain and validated commitment, and exposes fresh keys only after verified backup coverage. Compare deterministic root→child keys *before final public wallet-backup freeze*, not before W1 or ongoing H2 work; the accepted independent random covered-key design remains the implementation baseline unless explicitly changed by an owner-reviewed decision. No extra signer/KDF/backup authority. **RQ-15 capacity note:** Wallet #37's present bounded key inventory (`MAX_BATCH_KEYS=64`, `MAX_INVENTORY_KEYS=1024`, spent/allocated retained) requires an explicit **pre-public user wallet** lifetime/capacity policy and measured snapshot/scan/backup tests, but no change to the existing safe H2 proof. Never delete potentially funded keys to raise the cap. See [source-grounded RQ-15 alternatives](../research/PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md).

**New bounded P1-05/H4 source-review case (not a new package or a W1/H2 block):** [RQ-16/RQ-17 evidence and PoC](../research/PQ_UNCERTAINTY_ASSURANCE_REGRESSION_2026-12-07.md) notes that current Wallet #37 `PaymentKeyInventory::reconcile` may infer `Accepted` merely from all inputs being spent, even if a competing TxB spent them and original TxA was not selected-chain accepted. The final client must prove **acceptance of the exact saved signed transaction ID** (or equally authoritative same-transaction evidence), report Unknown if history/RPC is incomplete, handle accepted-then-reorg and outputs spent later, and confirm actual serialized recipient/input/amount/fee matches the user's durable intent before broadcast. Test with normal C signer and actual node/selected-chain evidence in **P1-05/H4**. Research PoCs are Python toy checks only, not native E2E. Current W1 atomic persistence and W2 backup-covered key allocation proceed unaffected.

**13 December owner amendment:** [root recovery for Mainnet](../execution/PQ_ROOT_WALLET_PLAN.md) is a bounded follow-on within P1-04–P1-08/D08–D10; preserve existing random-key Testnet/H2/H4. Earlier “no HD” wording excludes it from initial Testnet, not the separately approved pre-Mainnet increment. One writer/signer/inventory/payment engine; no generic HD framework.

## 1. Required outcome

A user creates a PQ wallet, receives ordinary transparent payments and mining rewards, sends payments with correct fees and change, restarts the application, restores an encrypted backup on a clean installation, and spends the recovered funds. Transactions pass real consensus, ordinary mempool policy and P2P relay.

Implement the compact destination, signing contract, fee model and key storage here once. Stage A later assigns fresh destinations to invoices using these same components. B does not require invoice issuance, expiry or a receiver-unlinkability claim.

## 2. Source evidence and entry requirements

Inspected source: [master `66aef64f`][base]. Design proposal: [PR #19 at `3696ea16`][invoice-spec]. These are pinned observations; reconcile the implementation branch with the Phase 0 baseline before editing.

| Source | Observed gap and implementation consequence |
|---|---|
| [Address versions][addresses] | Direct `PubKeyMLDSA` uses a 1,312-byte public-key payload. Implement the frozen compact PQ destination; the current direct address is not that contract. |
| [Generic signer][signer] and [pending transactions][pending] | The ordinary signer holds 32-byte classical keys and calls `sign_with_multiple_v2`. Add explicit PQ input routing and full-signature requirements. |
| [Mass calculator][mass] and [generator][generator] | Signature estimation uses `1 + 64 + 1` bytes and a precomputed signature mass per input. Use actual approved PQ witness sizes and class costs. |
| [Mempool standardness][mempool] | Whole signature-script bounds use `MAX_SCRIPT_ELEMENT_SIZE`; nonstandard classes are rejected. VM success does not establish relay. |
| [Master account][master-account] | Anchor/delegation behavior and a direct Level 2 receive/change address exist. They do not implement ordinary compact PQ payments. |
| [Storage interface][storage-api] and [native persistence][wallet-storage] | Key/account stores, commit and export/import exist; native persistence writes with `File::create`. Prove atomic replacement and durability before exposing a new destination. |
| [Encrypted payload][payload] and [key variants][keydata] | Storage formats already have versions. Extend them with a typed payment-key record, rather than adding a database/framework. |
| [Address-set scanner][scan] and [RPC wrapper][rpc] | Address registration and `get_utxos_by_addresses` already provide a discovery path. Extend it with chain checks, completeness evidence and honest query-privacy limits. |

Phase 0 provides the proposed `docs/protocol/PQ_PAYMENT_V1.md` and `testing/fixtures/pq_payment_v1.json`, with a small schema/README. Its implementation-ready contract fixes identity, suite, signing context/preimage/mode, commitment, output/witness bytes and codec, with explicit resource candidates and calibration criteria. P1-03 measurements close the remaining resource values before the release freeze; they are not required before implementation can start. These are proposed artifacts, not claims of existing implementation. Address encoding and digest size must be decided together; do not assume the inherited codec, a candidate opcode or a proposed fixed script length is final.

Phase 2 consumes this phase's output builder for coinbase and supplies valid dev reward funding/maturity for integrated tests. Unit, storage and miner work can proceed in parallel against the frozen interface. Phase 3 consumes the same RPC/address fixtures. Required review findings affecting authorization, randomness or storage must be resolved before the corresponding release gate passes.

## 3. Work packages

### P1-01 — Implement the frozen compact PQ contract

**Depends on:** Phase 0 output/signing/address freeze.

**Touch:** [addresses][addresses], existing `crypto/txscript` classification/verifier integration and consensus validation call sites identified on the selected baseline; the shared fixture corpus.

**Deliver:** one reviewed output/address implementation and its fixture revision, with the supported monetary-path table and exact candidate byte lengths. Hand the builder and public vectors to Phase 2 before waiting for the complete wallet.

1. Add one strictly decoded compact PQ address/output class and one builder/extractor for receive, change, rewards and later invoices.
2. Implement the selected commitment and spend verifier exactly. The payer needs the compact destination/hash, not the recipient's full public key; the spender provides the key and signature required by the contract.
3. Enforce the chain-bound signing domain and strict PQ policy across supported monetary paths. Wallet defaults alone cannot exclude legacy/classical bypasses.
4. Share public serialization and validation vectors with every released client. Keep test-only legacy allowances separate from release defaults.
5. Keep invoice IDs, labels, account identifiers and receiving purposes out of transaction bytes.

**Acceptance:** canonical address/output round trips and cross-client byte equality; real consensus accepts valid spends and rejects wrong chain, key, suite, version, context, signature and alternate encoding. B's resulting contract supports A without a new invoice opcode.

### P1-02 — Add ordinary PQ transaction signing

**Depends on:** P1-01 and selected signing/RNG APIs with explicit qualification requirements. Required independent review closes before release, not before writing the integration needed to test it.

**Touch:** [signer][signer], [pending transaction][pending], ordinary key/account lookup and the existing ML-DSA wrapper. A narrow PQ signer is sufficient; no plugin framework is needed.

**Deliver:** full PQ signing through the ordinary wallet API, explicit typed failures and tests against the shared preimage/witness vectors. The output of signing is a finalized transaction for P1-05 to persist and submit; signing itself is not submission.

1. Resolve each referenced UTXO to its approved script class and owned key record. Recompute the public-key commitment before signing.
2. Build the canonical preimage/context from the finalized transaction and trusted chain configuration; do not reuse the legacy generic sighash merely because it compiles.
3. Apply the selected hedged signing contract. RNG, decryption or unsupported-suite errors stop signing without a classical/deterministic fallback.
4. Require every input to satisfy the allowed authorization policy before submission. Partial-sign helpers cannot silently turn an unsupported input into success.
5. Locally verify the finished transaction, minimize secret copies and zeroize temporary secret material through the reviewed API.
6. Changing destination, amount, fee or network after confirmation invalidates that confirmation; confirm the replacement transaction explicitly.

**Acceptance:** ordinary and matured reward inputs spend through the public wallet path. Missing keys, mismatched commitments, RNG failure or altered finalized transactions cannot produce a successful send result. Public logs contain no secrets.

### P1-03 — Make relay, resources and fee estimates agree

**Depends on:** P1-01 and the Phase 0 resource envelope.

**Touch:** [mempool][mempool], [mass calculator][mass], [generator][generator], fee/dust logic and the selected node mass/sigop implementation.

**Deliver:** a supported-shape table, node/wallet calculator agreement and measured resource results returned to Phase 0 for the release freeze. List unsupported over-limit shapes rather than silently splitting a requested payment.

1. Identify the compact PQ class from the referenced UTXO; apply its reviewed witness bound without globally increasing legacy bounds.
2. Replace classical size assumptions with class-specific complete witness estimates: public key, signature, push/length fields, sighash marker, outputs, change and any actual payload.
3. Check signed transaction mass/fees against the confirmed estimate. Unexpected excess requires a clear failure/rebuild, not an underpriced broadcast.
4. Calibrate verification costs on minimum supported hardware and keep wallet/node calculations consistent.
5. Handle send-all and change with bounded calculation, correct arithmetic and explicit dust policy; do not silently reduce the intended recipient payment. Preserve the distinction between an exact-amount request and an explicitly selected send-all operation. If additional inputs or a different change amount alter the confirmed fee, return to confirmation.

**Acceptance:** test exact final PQ bounds on the actual B profile, not permanently copied proposal numbers. If 4,000 remains the chosen compact-PQ limit and the final witness is roughly 3,739 bytes, that valid witness relays and 4,001 fails. Public B rejects unsupported legacy monetary classes at every witness size; preserving a historical size bound does not admit those classes. Test any retained 2,500-byte legacy bound and 2,501-byte rejection only in an explicitly supporting development/compatibility profile or a focused policy test. Cover 1–7 PQ inputs, matured rewards, change/no-change, dust, insufficient funds and send-all on B, recording which shapes actually fit. Serialized size, fee arithmetic and node mass agree; all arithmetic uses the frozen exact atomic-unit representation.

### P1-04 — Persist ordinary PQ keys safely

**Depends on:** Phase 0's minimal key-record/backup contract; can start beside P1-01.

**Touch:** [keydata][keydata], [payload][payload], [storage interface][storage-api], [native persistence][wallet-storage], ordinary account records and [encryption][encryption].

Implement the small key-set export/import verification primitive here before exposing fresh keys. P1-06 later adds full funds/discovery restoration qualification; completing that later payment scenario is not a prerequisite for building this storage primitive.

**Deliver:** typed keys, a bounded covered inventory and one allocation/commit boundary used by receive, change and reward callers; authenticated export/import with an exact coverage record. Keep these in the existing wallet representation.

1. Add a typed payment-key record distinct from master/delegation authority. Preserve stable owner/account association, exact chain, suite/output version, commitment and secret/key reference. Sensitive ownership mappings stay authenticated and encrypted.
2. Provide one fresh-key primitive for receive/change/reward use, reusable later for invoice purpose. No new HD derivation scheme or separate invoice wallet is needed.
3. Persist secret and recovery metadata and establish the declared independent backup coverage before returning a new address or using a fresh key for change/rewards. Local persistence alone cannot protect a new random change key when the device is lost.
4. Own the common bounded pre-backed key inventory here: generate a small random batch, commit it and verify an encrypted backup covering its keys before allocating them for receive/change/reward use. Consume the covered batch across normal operations without manual backup per payment. Allocation never reuses a destination reserved for another logical request; restoration with uncertain allocation state retains/scans the old batch and retires it from fresh allocation.
5. If no covered key is available and backup fails, stop the new-address/change/payout operation before exposure or broadcast with a clear batch-backup action. Existing addresses, funds, scanning and operations needing no new key remain usable. An old backup cannot cover a later independent batch.
6. Extend the existing storage boundary with the smallest atomic procedure for the selected native platform: encrypted temporary write, flush/sync, atomic replacement and directory synchronization where required. Preserve a known-good version across interruption.
7. Serialize allocation/commit through one writer for the wallet profile, including simultaneous UI/API requests, background change allocation and mining-payout setup. Give each supported logical operation a stable retry identity. A second local writer fails clearly instead of bypassing the lock; do not claim that a local lock coordinates independent copied wallets.
8. Bind backup coverage to an exact immutable key set and its account/chain/suite/output interpretation, not just an export timestamp or a successful file-write call. Verify authenticated decryption/import and the recovered public commitments before acknowledging coverage. Record the selected independent-copy policy separately: readable bytes and a user acknowledgement are different evidence. A coverage record does not guarantee future availability of the backup medium.
9. Version only the data that changes. Unsupported versions fail without modifying the wallet; keep local purpose metadata small and avoid a general migration engine. Exercise ordinary unlock/lock, password change and export/import with the new key variant. Stage A reuses this inventory and adds invoice-specific reservation/journal fields.

Use the following ordered milestones in the existing records. They describe required behavior, not a new state-machine service:

| Milestone | Durable input/output and permitted action |
|---|---|
| Generated, uncommitted | Fresh random keys exist only in the generation operation. No address, payout configuration or transaction may expose them. |
| Locally committed, uncovered | Authenticated wallet record contains the immutable batch and interpretation metadata. Export can be attempted; allocation for outward use remains blocked. |
| Backup verified | Recover the exact covered key set through the ordinary import path in an isolated context; record the artifact/coverage association and declared custody acknowledgement. Add no subsequently generated keys to this receipt. |
| Available | The live wallet has trusted current allocation state and verified coverage. A normal operation may reserve a key under the single writer. The offline recovery medium need not be remounted for every payment. |
| Reserved | Persist the key-to-operation association before use. A retry of that operation may use its reservation; another request cannot take it. A committed reservation is conservatively retained if cancellation or disclosure is uncertain. |
| Possibly exposed / retained | Keep the key and watch its destination after address return, change construction for submission or payout configuration. Payment, spending, expiry of local UI state and cancellation never make it a fresh key again. |
| Restored with uncertain allocation | Retain and scan all keys, including unpaid destinations. Retire the uncertain inventory from fresh allocation and replenish a separately verified batch when needed. Chain inactivity is not evidence that a destination was never disclosed. |

| Failure or retry | Required continuation |
|---|---|
| Crash before local durable commit | Return no destination; retry may generate a new unexposed batch. |
| Export fails, or acknowledgement is lost | Keep the committed keys uncovered. Reverify the existing artifact or perform a fresh verified export; do not infer coverage from an attempted write or expose a key meanwhile. |
| Two callers compete for the last covered key | At most one reservation commits; the other receives the explicit exhaustion result. Do not silently reuse that key or allocate an uncovered replacement. |
| Cancellation before any reservation commits | Discard the draft; no inventory key has been consumed. Once a reservation commits, retain it for its operation or retire it conservatively. |
| Second local writer or known cloned profile | Refuse concurrent local writing. Tell a user restoring/copying a profile to retire the prior active writer; simultaneous independent clones are unsupported, not made safe by a new local epoch. |

A configured mining destination may intentionally receive multiple rewards. Cover and commit it before giving it to a miner/bridge; no fresh-key allocation or manual backup is required for every block. Automatic silent fallback to that destination when a *fresh* key was requested remains prohibited. Repeated payout/receive-address use is visible on chain and carries no unlinkability claim.

**Acceptance:** terminate/restart at persistence/exposure/backup boundaries, including lost acknowledgement and concurrent allocation of the last key. Every exposed destination retains a recoverable key under the stated coverage guarantee. Take a batch backup, create fresh receive/change/reward destinations, simulate loss of the working copy and restore/spend all resulting funds from that backup. Inventory exhaustion/backup failure cannot create unprotected change or payout destinations. Tampering, truncation, wrong password or unsupported version preserves a recoverable wallet. Password change and reopen retain the same keys; an older backup is not represented as re-encrypted until its replacement export is actually verified. Review current encryption/KDF/nonce/secret ownership with applicable PR #20 evidence rather than assuming its existence means qualification.

### P1-05 — Complete ordinary payments and transaction status

**Depends on:** P1-02–P1-04.

**Touch:** [generator][generator], [pending transaction][pending], existing [transaction-record/storage interfaces][storage-api], account receive/change methods and API/CLI surfaces.

**Deliver:** a persisted ordinary send operation with a bounded retry/reconciliation procedure and explicit user-visible outcomes. Reuse the wallet's records; do not add a distributed outbox, scheduler or replacement-payment protocol.

Keep the minimum authoritative send/reservation record inside the authenticated wallet snapshot, independent of optional transaction-history files/export. The [storage detail](../details/WALLET_RECOVERY.md#2-what-the-inspected-storage-actually-provides) documents why the inspected separate history store and export options do not establish the required pre-broadcast durability or backup coverage.

1. Implement create/open/unlock, ordinary receive, balance/UTXOs, send, send-all and status through one backend path.
2. Select mature, eligible, owned PQ UTXOs on the expected chain. Reserve them under the same profile writer used by background wallet operations; two sends cannot independently commit the same input set.
3. Allocate durable, backup-covered fresh change keys through P1-04. B's transparent scope does not force address reuse or a manual backup on every send.
4. Confirm destination, amount, fee and network; report insufficient funds or policy failure before claiming submission.
5. After signing and final size/fee checks, durably store the original signed bytes, their Phase 0-defined identity, operation/intent association, input outpoints and reserved change key before the first broadcast. Store any needed exact-byte comparison separately if the selected transaction ID does not identify all witness bytes; do not assume its hashing semantics here.
6. Track prepared, possibly submitted, observed, accepted, rejected/conflicted and reorged results against actual node evidence. Serialize cancellation and the first-submission transition under the profile writer, then persist a possibly-submitted marker before invoking the send RPC; a crash between that marker and the call is conservatively ambiguous. A committed pre-submission cancellation cannot race with an unchecked later broadcast. Release the writer while waiting on network I/O. A timeout or lost reply never means a payment failed.
7. Reconcile by the original identity and outpoints; if rebroadcast is appropriate, use the original bytes. Do not re-sign, change inputs/fees or build a second payment automatically. Retrying or reconfirming the same unresolved request resumes its existing operation. A separate explicitly confirmed intent may use eligible, unreserved inputs after any related unresolved outcome is disclosed; both independent payments could be accepted. Keep resume/status and the explicit separate-payment action distinct; ordinary reconfirmation never creates the latter. Wallet RBF, fee-bump replacement and on-chain abandon are not planned for first B under the prioritization rationale in [wallet recovery §5.1](../details/WALLET_RECOVERY.md#51-signing-cancellation-and-broadcast). Retain the original operation and apply that section's reorg/reservation rules.
8. Define reservation release for never-submitted cancellation, definitive rejection/conflict and reorg reconciliation. A missing transaction at one endpoint, a disconnected peer or rejection of one retry does not prove that an earlier broadcast never propagated. Keep the original change key retained in every case.

Reject a shape requiring an unsupported intermediate flow before the first broadcast. If the selected existing generator flow explicitly includes intermediate transactions, persist each step's original bytes/identity, inputs, covered change and attempt state; apply the same cancellation/reconciliation rules per step. Make dependencies, confirmed total cost and partial completion explicit. Do not automatically restart the chain or call an accepted prefix cancelled. Reuse the existing generator/journal; a new multi-step engine is outside this requirement.

| Ordered state | Durable record and next permitted action |
|---|---|
| Draft / input selection | No network effect. Durably allocate the operation/handle and reserve eligible inputs and a covered change key before another caller can claim them. One client workflow shares its in-flight preparation and resulting handle across concurrent confirmations, including before the first response; follow [wallet recovery §5.2](../details/WALLET_RECOVERY.md#52-scoped-handles-without-eternal-retry-logs). |
| User confirmed | Record exact intent, network, recipient and fee envelope. A changed transaction returns to confirmation. |
| Signed and checked | The entire transaction passes local authorization, arithmetic and policy preflight. Failed signing has no submission outcome. |
| Prepared durably | Commit original bytes, defined identity, input/change associations and operation state. Failure stops before the network call. |
| Possibly submitted | Persist the attempt marker, then call RPC. After timeout/crash/restart, query and reconcile or rebroadcast the identical bytes. |
| Observed / accepted | Store the node's actual acceptance evidence; a mempool acknowledgement or block appearance alone is not an irreversible payment result. Reconcile wallet outputs and reservations. |
| Rejected/conflicted / reorged | Keep the original record and keys; refresh the authoritative input/output state. A reorg can make the transaction pending or absent again, not a new payment intent. |

| Failure, cancellation or retry | Expected wallet behavior |
|---|---|
| Locked key, RNG/signing failure, final fee exceeds confirmation | No broadcast. Report the cause and preserve recoverable reservations; a changed fee requires confirmation. |
| Durable transaction-record write fails | No broadcast and no successful-send message. Retry the same operation after storage recovery. |
| Initial operation preparation/create acknowledgement is lost | Inspect saved prepared/pending operations and resume a selected record, or report unresolved preparation. Do not automatically create another operation; identify the saved operation before allowing submission. |
| User cancels before any possible submission | Release eligible input reservations through a committed cancellation; retain any committed change-key reservation conservatively. |
| User cancels or closes UI after possible submission | Stop waiting if requested, but explain that this cannot recall a network transaction. Continue reconciliation on the next open; do not label it safely cancelled. |
| RPC times out or process dies before response | Report unknown/pending. Reopen the original persisted operation; query/rebroadcast the same bytes under supported policy. |
| Duplicate confirmation/send/retry within one workflow | Return the same operation/result, including concurrent first confirmation. Reusing its retry identity with changed destination, amount or network fails clearly. |
| A retry endpoint rejects or cannot find the transaction | Preserve ambiguity about prior propagation until the documented reconciliation rule resolves it. Never allocate another change key or pay a second time merely to obtain success. |
| Inputs become unavailable or accepted state reorganizes | Reconcile actual spent/unspent state, retain history and keys, and show the resolved conflict/pending state. No hidden fee bump, split or replacement. |

**Acceptance:** ordinary, multiple-input, change and send-all flows succeed through the user-facing entry point. Interrupt after each durable state and before/after the RPC call, lose the acknowledgement, then restart/retry. The persisted attempt retains identical transaction bytes, original inputs and change; it does not generate a second payment. Distinct concurrent sends cannot consume the same reservation. Verify cancellation messages and balances against the actual accepted state, not just a mocked send response. An unsupported intermediate shape fails before any submission; for an explicitly supported flow, interrupt between steps and verify truthful partial completion, preserved original transactions and no automatic restart of its accepted prefix.

### P1-06 — Close backup, restore and discovery

**Depends on:** P1-04–P1-05 and usable node UTXO queries.

**Touch:** [export/import][storage-api], [local storage][local-storage-api], [address-set scan][scan], UTXO processor and transaction records.

**Deliver:** clean-machine key/funds restoration with an explicit completeness checkpoint, plus a separate statement of metadata/pending-operation coverage. A chain scan discovers outputs for recovered keys; it cannot recreate missing private keys or a missing invoice/send journal.

1. Define complete backup closure: every key that can receive/hold funds, account/key association, chain/suite/output identifiers, encryption/KDF metadata and required discovery state. A static seed export is not a backup of independently generated keys.
2. Reuse P1-04's already verified authenticated export/import primitive, format version and non-secret key-inventory coverage marker. This package adds full funds/discovery restoration evidence; it is not a prerequisite for P1-04's earlier key-set verification. Never mark keys created later as covered by an older backup.
3. Explain the selected backup failure domain. A second local file is not protection against losing the device.
4. Restore into a clean directory without overwriting the only recovery copy. Validate/decrypt the backup, reconstruct its key set and chain interpretation, retire uncertain allocation state, then connect to the expected chain and scan every retained destination. Do not limit independent keys to a deterministic derivation gap window.
5. Define the existing RPC scan/subscription handoff explicitly: registration, initial snapshot, notifications during the scan, deduplication and a final reconciliation/completeness check. Use the selected RPC's actual ordering guarantees; do not invent an atomic global snapshot. Test a receipt and a reorg during initial discovery so neither a missed notification nor replay permanently loses an outpoint.
6. Validate returned UTXOs against requested destinations and the selected chain; reconcile reconnect/restart/reorg without duplicate outpoints or phantom balances. Keep keys after spending so reorgs or later payments cannot strand funds. An unavailable/incomplete source returns an incomplete state with a retry/resume action, not a complete zero balance.
7. Distinguish current-funds recovery from complete historical transaction reconstruction. State pruned-node/indexer limitations without implying that missing old history means missing spendable outputs.
8. Distinguish funds-key coverage from outgoing-operation coverage. A pre-backed key batch may not contain a later signed transaction, reservation journal or business intent. Restore all covered keys and discover their funds, but do not recreate or automatically resend an old intent from guesses. If the original record survives, follow P1-05; if it is missing, report the recovery limitation and require fresh explicit confirmation for a new send. Absence from one scan does not prove that an earlier payment never propagated.
9. Export watch-only public destinations/chain metadata without spending authority. Disclose that remote address queries and subscriptions reveal interests to the RPC operator. A restored wallet must retire the previous active writer; a local restore epoch cannot prevent a stale independent clone from issuing or spending.

**Acceptance:** a clean restore discovers and spends expected receive/change/reward outputs. Tampered or wrong-password backups fail safely. Stale backups report key, metadata and pending-operation coverage honestly. Repeated scans, receipts during initial scanning and reorgs converge to one record per outpoint; watch-only imports cannot sign. A key-covered but journal-stale restore never claims to recover an absent signed transaction or automatically repeats its payment.

### P1-07 — Expose a simple CLI/API flow

**Depends on:** P1-01, P1-05 and P1-06.

**Touch:** [wallet API][wallet-api], [RPC wrapper][rpc], selected CLI command bindings and only SDK bindings used by the first released client. Name exact binding files in the implementation PR.

**Deliver:** a short command/API example using the same backend for create, covered receive/payout, send/status and backup/restore. Include actionable backup-exhaustion, incomplete-sync and unknown-send outcomes; no internal database manipulation is part of the example.

1. Expose the complete workflow without test-only accounts or database edits; retain stable account identity and explicit supported address/suite/schema versions.
2. Verify exact chain/genesis identity on connection and before payment construction. Prefixes or generic network labels alone are insufficient; use the frozen network profile and address vectors.
3. Carry compact destinations through RPC, SDK serialization and notifications without truncation or implicit legacy conversion.
4. Return actionable locked-key, unsupported output/account/network and connection errors.
5. Keep B's create/receive/send/recover flow ordinary. It needs no invoice onboarding, scan secret or Stage A account. Future invoice payments use this same builder.
6. Implement [wallet recovery §5.2](../details/WALLET_RECOVERY.md#52-scoped-handles-without-eternal-retry-logs) in the selected CLI/API entry point: retain one operation through initial confirmation, lost replies, restart and resume. Show saved prepared/pending operations when the handle is unavailable; make a separate payment an explicit action with any related uncertainty disclosed. Operation preparation is internal and adds no manual step to normal send. This requirement uses the selected first client; it does not add a graphical/mobile client or a second send engine.

**Acceptance:** a clean installation completes the documented commands without internal helpers or a dummy faucet. Supported clients round-trip the public vectors. Wrong-network or unsupported destinations stop before signing. Run the client cases in [CF-03](../details/COMPOSED_FAILURES.md#cf-03--unknown-submission-and-a-changing-chain-view) through this real entry point: concurrent first confirmation, lost preparation/send replies, close/reopen and a lost client handle do not create a second payment. A deliberately separate payment remains possible after the relevant warning. A disabled button or backend-only mock does not establish this client result.

### P1-08 — Demonstrate the mined-funding money path

**Depends on:** P1-01–P1-07 and Phase 2's valid dev PQ coinbase/maturity fixture. This shared dependency does not require finishing all physical hardware configurations first.

**Touch:** existing integration harness; proposed `testing/integration/src/pq_money_path.rs` and test fixtures if that harness location is selected.

**Deliver:** the E1 money-path evidence bundle and populated fixtures usable by Phase 2/3. This package integrates completed component assertions; it does not implement a second wallet or count its source work again.

1. Build actual node/wallet binaries at the tested SHA; record arguments, network/genesis manifest, versions and prerequisites.
2. Start two independent dev nodes under normal planned B transaction policy. Explicit dev mining/maturity settings must not override PQ authorization or ordinary relay.
3. Mine valid PQ rewards and wait for maturity. A classical faucet, in-memory balance or direct UTXO database insertion cannot supply qualifying funding.
4. Execute the scenario below; retain transaction bytes/IDs, outpoints, expected balances, node acceptance and recovery logs.
5. Missing binaries, peers, mature funding or RPC capabilities fail the test with diagnostics. Phase 2/3 extend this result to physical ASICs, three-node/reorg topology, services and deployment.

## 4. Required integrated scenario

| Step | Operation | Expected evidence |
|---|---|---|
| 1 | Create payer and recipient through the ordinary client | Exact B network and approved payment keys |
| 2 | Mine/mature PQ funding | Accepted coinbase, immature-spend rejection and mature UTXO |
| 3 | Send to compact destination with fresh change | Final bytes, correct output classes, exact amount and fee |
| 4 | Observe both nodes | Normal-policy admission, relay and accepted inclusion agree |
| 5 | Spend recipient output | Second valid PQ payment; correct balance/change arithmetic |
| 6 | Restart nodes/wallets | Keys, reservations and status reconcile |
| 7 | Restore a verified batch backup after new receive/change/reward keys were used | Every covered destination retained and expected unspent outputs found and spent; uncertain keys not reissued |
| 8 | Exercise controlled reorg/reconnect | No duplicate outpoints, lost keys or phantom balances |
| 9 | Try wrong-chain/signature/version/classical fallback cases | Rejection by the required real boundaries |
| 10 | Interrupt send before/after durable preparation and RPC, then retry | No network call before durable original bytes; ambiguous retries reuse exactly those bytes and preserve change |
| 11 | Race receive/change/payout callers for the last covered key, then fail replenishment | At most one allocation; no uncovered exposure or silent reuse, clear exhaustion action |
| 12 | Restore key-covered backup lacking a later outgoing journal | Funds recover according to scan capability; missing pending intent is disclosed, not recreated |
| 13 | Publish scoped evidence | Exact SHA, commands, environment, logs/artifacts and gate result |

## 5. Completion and simplicity

G2–G4 require actual consensus, relay and recovery evidence. This slice contributes to G5/G7; it does not replace hardware, full multi-node, service or launch qualification. Resolve required review findings before marking the affected gate PASS.

Hand Phase 2 one compact reward output builder and covered payout keys, Phase 3 consistent RPC/address/state fixtures, and Phase 4 stable payment keys, the bounded backed-up inventory, durable allocation and honest coverage. Count this shared work once; Phase 4 adds invoice reservations and recovery semantics rather than another key-pool implementation.

One selected native CLI target is the first deliverable. Additional mobile/browser storage guarantees, hardware wallets, distributed multi-device issuance and new deterministic PQ derivation are separate work. Do not add a generic plugin framework, new database, event-sourcing platform or migration engine to make a single ordinary wallet path work.

### Work split, parallel starts and handoffs

Use two implementation lanes and one integration responsibility, which can be held by the same people at different times. Assign one owner to shared generator/storage files per change; agree on the artifact boundary before parallel edits.

| Lane / packages | Can start with | Concrete handoff and join condition |
|---|---|---|
| Payment contract: P1-01 | Phase 0 implementation-ready bytes, supported-type map and vectors | Output builder/extractor and vector revision go to P2 reward construction immediately; full wallet signing is not a prerequisite for that handoff. |
| Signing/resources: P1-02–P1-03 | Frozen contract/API candidates; key-lookup interface agreed with the wallet lane | Finalized signed fixture, explicit errors, actual resource measurements and supported-shape table. Final signing/storage integration waits for the real typed key implementation, not a fake release signer. |
| Wallet storage: P1-04 | Minimal key/schema/backup contract, beside P1-01 | Verified covered inventory and durable allocation/export primitives. P1-06's later funded restore test does not block creation/testing of these primitives. |
| Wallet workflow: P1-05–P1-06 | Existing storage/RPC interfaces for design; real P1-02–P1-04 results for integration | Persisted send/ambiguity semantics and current-funds restore contract. CLI shell and scan tests may be prepared earlier; successful money-path evidence waits for valid funding. |
| Client: P1-07 | Public method/error contract; bindings can proceed alongside wallet internals | One supported CLI/SDK path and exact identity/amount fixtures for Phase 3. Avoid separate competing send or backup logic in the client. |
| Integration: P1-08 | P1 components plus P2's early valid dev reward/maturity fixture | E1 mine → mature → pay → spend → restore → spend evidence. Do not wait for P2's final ASIC qualification; P2's completed reward-spend check consumes this join in turn. |

Storage faults and parser/vector tests run without mined funds. Fee calibration and real relay require the actual candidate implementation. External review and physical hardware work can progress beside these lanes; neither absent evidence may be relabeled PASS. Phase 4 can design its parser against the stable candidate, but B release has no dependency on invoice work and A qualification waits for the actual released B artifacts.

## 6. Estimates

Changed handwritten implementation plus focused tests/configuration; excludes copied upstream code, generated bindings and dependency churn. Each package includes its own focused tests; P1-08 counts integrated scenario work only. Re-estimate after contract/storage prototypes.

Scores are subjective: reliability assumes correct implementation and required review; confidence is scope/estimate confidence; complexity measures difficulty. They are not measured production security.

| Package | LOC | Complexity /10 | Reliability /10 | Confidence /10 |
|---|---:|---:|---:|---:|
| P1-01 compact contract | 550–1,050 | 9 | 9 | 6 |
| P1-02 signer | 350–700 | 8 | 9 | 6 |
| P1-03 relay/fees | 400–800 | 8 | 9 | 6 |
| P1-04 durable keys and covered inventory | 650–1,250 | 8 | 9 | 6 |
| P1-05 payment workflow | 400–850 | 7 | 8.5 | 6 |
| P1-06 backup/discovery | 450–900 | 8 | 9 | 5.5 |
| P1-07 CLI/API | 250–550 | 6 | 8.5 | 6 |
| P1-08 integrated qualification | 450–900 | 8 | 9 | 5 |
| **Phase envelope** | **3,500–7,000** | **8.5** | **9 conditional** | **5.5** |

These estimates are shared foundation work, not additional to an earlier combined B+A total. Stage A estimates exclude this implementation.

The lifecycle tables refine the existing package acceptance scope; they do not add packages or a new framework. Keep the envelope provisional: prototype P1-04's verified inventory and P1-05's durable timeout recovery early, then revise LOC if the selected storage/API baseline requires more work. Do not absorb a demonstrated increase by dropping the recovery guarantees.

[base]: https://github.com/qaspa-org/qaspa/tree/66aef64f3830a4b5bdc5431bdf27c54f59c43fca
[invoice-spec]: https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/docs/plans/PQ_STEALTH_RECEIVE_V1.md
[addresses]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/crypto/addresses/src/lib.rs
[signer]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/tx/generator/signer.rs
[pending]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/tx/generator/pending.rs
[mass]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/tx/mass.rs
[generator]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/tx/generator/generator.rs
[mempool]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/mining/src/mempool/check_transaction_standard.rs
[master-account]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/account/variants/mldsa_master.rs
[storage-api]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/interface.rs
[wallet-storage]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/wallet.rs
[local-storage-api]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/interface.rs
[payload]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/payload.rs
[keydata]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/keydata/data.rs
[scan]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/utxo/scan.rs
[rpc]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/rpc.rs
[encryption]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/encryption.rs
[wallet-api]: https://github.com/qaspa-org/qaspa/tree/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/api
