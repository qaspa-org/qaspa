# Qaspa — Composed Failure Scenarios and Independent Oracles

**Status:** Detailed qualification design, not executed tests. These cases refine existing B01–B16/A01–A10 and the 49 work packages. They do not create a new test platform, product feature or alternative protocol.

**Parents:** [Qualification](../QUALIFICATION_PLAN.md), [risk controls](../RISK_REGISTER.md), [delivery handoffs](DELIVERY_HANDOFFS.md). **Mechanisms:** [protocol boundaries](PROTOCOL_BOUNDARIES.md), [wallet recovery](WALLET_RECOVERY.md), [chain accounting](CHAIN_ACCOUNTING.md).

## 1. Why composition needs its own assertions

Passing a save test, a timeout test and a reorg test separately does not establish the result when the timeout happens after persistence, the local journal is then lost, and the accepted chain changes before recovery. The useful test specifies the knowledge that survives each boundary and the result the system can actually justify.

Run these cases with controlled test funds and isolated data. Existing harnesses supply node/DB/process interruption and selected adapter failure hooks. No scenario requires crafted traffic against a public target, production keys, a fault-injection framework or a new distributed transaction system.

Use a small explicit scenario record:

| Field | Required meaning |
|---|---|
| Contract/profile | Exact candidate/released artifact digests, chain/genesis, corpus revision and test-only overrides |
| Starting state | Durable wallet/key/coverage/journal revision; node acceptance/UTXO view; index checkpoint and claimed range |
| Operations and cuts | Ordered user operations, persistence boundaries, controlled failures and recovery actions |
| Expected surviving knowledge | Which keys, bytes, reservations, observations and metadata actually remain available |
| Independent oracle | Public expected ledger plus authoritative qualified node observations at the specified view; storage/export content checks where relevant |
| Assertions | Ownership, permitted actions, exact accounting, incomplete/unknown states and no hidden fallback |
| Finish boundary | Actual recovery/spend or an explicit safe incomplete result and its missing prerequisite |

Never label an intentionally missing key/history source as successfully recovered. A failure-path case can PASS by producing its specified safe refusal, but that does not pass the happy-path money/release gate. A required starting fixture missing before the case begins is NOT RUN/FAIL with a reason, not a simulated successful outage test.

## 2. Common model and oracle rules

Use these logical sets only inside the fixture/oracle; they are not a proposed runtime schema:

- `K`: recovered/durably retained key identities and exact chain/suite interpretation.
- `C`: the keys proven present in the named verified recovery artifact; media availability remains a stated assumption.
- `R`: reservations and possibly disclosed destinations known to the current journal.
- `O`: surviving outgoing operations with original signed bytes and current local submission knowledge.
- `A(v)`: distinct monetary outputs/receipts accepted at authoritative view `v` under the selected node rules.
- `U(v)`: outputs unspent at that view; maturity/other eligibility further restrict spendability.
- `P`: durable index progress and declared raw/acceptance/derived-view coverage.

Important invariants:

1. Fresh exposure requires the selected key to be durably owned and covered under the declared policy. A later unavailable backup does not retroactively prove an earlier verification was false, but current disaster recovery cannot promise availability it does not have.
2. An in-place retry with a surviving operation uses its original signed bytes. Missing operation history is an information limit, not permission to reconstruct a payment from guesses.
3. Replaying one accepted outpoint never adds a second monetary contribution. Two distinct valid payment outpoints remain two receipts even if amounts/destination match.
4. Spending changes `U(v)` without deleting the corresponding accepted receipt from `A(v)`. A reorg can change acceptance itself; reconcile using the authoritative view.
5. A complete current-UTXO response does not establish complete historical receipt data. Missing invoice terms/journal remain unknown even if funds are spendable.
6. Report a public view complete only for its declared range and required derived components. A progress cursor is evidence of the stated durable work, not of unrelated workers.
7. Endpoint identity checks compare against trusted expected configuration. They do not prove a malicious RPC endpoint tells the truth; the chosen own-node/approved-RPC trust and transport model must be explicit. Adding a trustless light-client proof system is outside these cases.

For amounts, derive ordinary transaction conservation from frozen rules with exact integers: input total equals output total plus fee. Reward expectations come from the separate selected DAG reward ledger, not from applying the ordinary equation to coinbase. When every test output is partitioned into owned and external sets at one view, the independent fixture can also compare owned unspent value by that partition. Do not conflate total issuance, received history and current wallet balance.

## 3. Scenario selection

| Case | Composition | Existing evidence / owner |
|---|---|---|
| CF-01 | Lost backup acknowledgement + last-key race + refill failure | B07/B08/A03; W |
| CF-02 | Invalid newest wallet copy + older valid copy + later exposed key | B08/A10; W |
| CF-03 | Send timeout + restart + changed accepted context | B07/B08/B11; W + C/N |
| CF-04 | Key-only backup + lost pending-send journal + late network observation | B08/A07; W |
| CF-05 | Cancellation/lock + asynchronous signing + first-submit race | B07/B08; W |
| CF-06 | Concurrent invoice retry + changed terms + publication uncertainty | A02/A04/A05; W |
| CF-07 | A feature rollback + newer keys + late payment | A01/A10; W + S |
| CF-08 | Initial scan/subscription overlap + receipt + reorg + reconnect | B08/B11/B12/A06; W + N |
| CF-09 | Backfill/live cutover + partial durable effects + replay/reorg | B13/B14; S + N |
| CF-10 | Missing referenced output + quiet tail + pruned failover | B12/B14; S + N |
| CF-11 | Same monetary identity + alternate witness + multiple appearances | B03/B04/B13; C + S |
| CF-12 | Reward maturity transition + reorg + stale eligibility result | B04/B09/B11; C + N/W |
| CF-13 | Mining endpoint/payout change + old work + lost submission reply | B02/B09/B10; N |
| CF-14 | Exact-value boundary + language conversion + reorg aggregate | B05/B13; S + C |
| CF-15 | Password change + older backup + interrupted export/restore | B08/A10; W |
| CF-16 | Candidate rebuild/publication mismatch + populated A rollback | B15/A10; Integration |
| CF-17 | Receipt spent + key-only restore + incomplete history | B08/B12/A04/A05; W + S |
| CF-18 | Many retained unpaid keys + bounded scans/journals + exhaustion | B06/B08/B12/A03/A04; W + S/N |

The B release runs the B-relevant portions; invoice-only variations remain A requirements. A shared recovery case is not deferred merely because an additional invoice variant exists.

## 4. Wallet durability, sending and restoration

### CF-01 — Lost coverage acknowledgement and competing allocation

**Prepare:** a live wallet with known inventory/coverage, two independent logical operations needing fresh keys, and a bounded batch export whose recovered contents can be inspected in isolation.

1. Commit the batch and create a valid encrypted recovery artifact; lose the local acknowledgement before the coverage transition is known to have committed.
2. Start the two callers and make an attempted replacement export fail. Verify neither guesses that an attempted export established coverage.
3. Reverify the existing artifact against the exact immutable key set/chain/suite. Record the actual declared custody acknowledgement separately from content verification.
4. With one available covered key, race both allocators. At most one reservation commits; the other receives exhaustion. A retry of the winning operation observes its original reservation.
5. Restore the verified artifact and qualify control of any subsequently funded exposed destination. Retain keys even when allocation/exposure acknowledgement was lost.

**Oracle:** exact recovered commitments/key identities, committed reservation uniqueness, outward-return log and actual spend after restoration. Do not infer backup existence from a timestamp or require the backup medium to be mounted for every subsequent payment.

### CF-02 — Newest copy invalid, older copy valid

1. Save a valid earlier snapshot; later add a covered key and expose a destination under the newer state.
2. Make the newest local copy invalid or its replacement outcome ambiguous in the isolated fixture, preserving every candidate file for inspection.
3. Reopen. A syntactically valid older snapshot must not silently become authoritative evidence that later keys/reservations never existed.
4. Follow the selected platform's verified recovery procedure. If a complete current representation is recoverable, use it. Otherwise retain candidates, enter an explicit degraded/recovery state and import appropriate verified recovery material without overwriting the only copy.
5. Fund the later destination and prove recovery only when the retained/imported material actually contains its key. If no surviving artifact contains it, report that fact; no chain scan reconstructs a private key.

**Oracle:** key-set inclusion and rollback provenance, not just decryption success. The acceptance result may be safe refusal when necessary material is absent; the ordinary lost-device recovery gate separately requires a successful covered-key restore/spend.

### CF-03 — Unknown submission and a changing chain view

1. Persist a fully confirmed/signed operation and its input/change associations; record the possibly-submitted transition before RPC.
2. Let the controlled network receive the original transaction but drop the acknowledgement; terminate/restart the wallet.
3. Move the controlled acceptance view through pending/accepted/reverted or a conflicting-input case supported by the fixture.
4. Reconcile the original transaction/outpoints under the current trusted view. If rebroadcast is appropriate, send the original bytes only; evaluate current eligibility again.
5. Assert no automatic new payment, fee bump, input set or change key. Display unknown/conflicted/pending state until available evidence supports another state.

Exercise the selected real CLI/API entry point at these client boundaries, using the same existing operation/snapshot and money-path harness:

| Client boundary | Required result |
|---|---|
| Concurrent first confirmation while preparation response is delayed | One workflow shares one preparation and durable handle; at most one operation becomes eligible for submission. No second input selection or payment is created by the duplicate confirmation. |
| Preparation/create acknowledgement is lost | Preparation does not broadcast. Resume a selected saved prepared/pending operation or report unresolved preparation; no automatic second creation or submission of an unidentified operation. |
| Send acknowledgement is lost, then client closes/reopens and retries | Resume the same operation and original signed bytes/input/change associations. Repeated transmission is permitted; a second independent payment is not. |
| Client loses its handle while the wallet journal remains intact | Present saved operations for selection; an unavailable retry handle never falls through to new-payment creation. |
| Fresh send matches a saved unresolved destination and amount | Show that record and distinguish resume from an explicitly separate payment after the both-may-land warning; the match alone does not establish intent identity. |

For the supported single-transaction payment fixture, repeat confirmation and resume after eventual acceptance and assert exactly one accepted payment effect at the current checkpoint, together with one operation and unchanged transaction bytes. This is not a promise that the network receives only one transmission or that every submitted payment eventually confirms. Exercise an explicitly separate payment with eligible unreserved inputs and verify the warning for a related unresolved attempt. Unrelated payments remain available. Reorgs reopen the affected current-view reconciliation. Wallet RBF/fee-bump replacement and on-chain abandon are not required by this case under the [first-B prioritization](WALLET_RECOVERY.md#51-signing-cancellation-and-broadcast); [CF-04](#cf-04--restore-keys-without-the-later-operation-journal) covers an actually missing wallet journal.

If the selected profile supports generator intermediate transactions, repeat the cut at an individual step with an earlier step already accepted. Persist and reconcile the original bytes/identity and input/change associations per step; preserve accepted dependencies and report partial completion/fees. Do not restart the whole operation as a fresh sequence. An excluded intermediate flow instead proves refusal before its first broadcast; this case does not add that feature to B.

**Oracle:** one stored logical operation with exact original bytes for every included transaction step; canonical accounting at each view; retained ownership and reservations under their documented release rules. A remote not-found response alone does not establish nonpropagation. No claim of irreversible finality follows from one acknowledgement or a temporary accepted state.

### CF-04 — Restore keys without the later operation journal

1. Verify a key-batch backup, then construct/possibly submit a later payment whose signed operation record is absent from that backup.
2. Lose local state; restore only that earlier artifact while the original transaction's network visibility is delayed or changes with a reorg.
3. Recover keys and discover current funds at the declared completeness boundary. Keep unknown outgoing intent/metadata explicitly unknown.
4. Deliver a later observation of the original payment and reconcile owned inputs/change without fabricating a historical retry record or automatically creating another payment.

**Oracle:** covered keys/funds can be recovered independently of business-intent knowledge. The test must not demand reconstruction of information the artifact never contained or advertise exactly-once intent recovery from current UTXOs.

### CF-05 — Cancellation/lock races with signing and submission

1. Begin a send, reserve inputs/change and start a slow controlled signing operation without holding the writer through network I/O.
2. Commit cancellation or the relevant lock/profile-generation transition before the signing result returns.
3. Deliver that stale completion; recheck the authoritative operation state before any durable possibly-submitted transition and network call. A cancelled never-submitted operation cannot broadcast later merely because a worker completed.
4. Exercise the reverse ordering: the possible-submission transition commits first. A subsequent cancellation/lock may stop future work but cannot claim the already possible network effect was recalled.
5. Restart at both boundaries and check original bytes, key retention and user-visible outcome.

**Oracle:** a single serialized order at the commit/submission boundary. The selected implementation may use existing writer/operation identity checks; no distributed fencing service or new scheduler is implied. Wallet locking and network cancellation guarantees are specified separately.

## 5. Invoice state and discoverability

### CF-06 — Concurrent request, changed terms and uncertain publication

1. Use a durably allocated current-scope request handle retained by the client through its existing flow. Submit two identical issuance calls with it while a third call reuses it with changed terms. Losing the handle itself is a separate recovery case; automatic repetition of a new-operation call cannot substitute for retry.
2. Interrupt after the durable key/request/canonical-byte commit but before a confirmed outward return. Reopen with the intact journal and preserved durable retry scope, while the in-memory open-session fence is renewed.
3. Identical retries read the same committed result; changed terms conflict. No caller allocates another destination simply because its response was lost.
4. Cancel/archive the committed request, then deliver a real late payment to its destination. Retain the key, original bytes and accounting; administrative status does not invalidate chain funds.
5. Repeat from a stale backup that lacks the journal. The old handle returns unavailable/superseded and allocates nothing. A deliberately new request uses a new current scope and fresh covered destination.
6. Restore the same stale artifact again in a separately controlled recovery run with one active writer. The fresh recovery scope cannot repeat merely because the restored sequence, filename or timestamp repeats. Replay old, retired and unallocated handles: none creates a new operation. Failure to establish the new scope blocks fresh issuance while preserving recovered keys and supported read/reconciliation work.

**Oracle:** canonical bytes and key ownership survive when their records survive; missing records are reported honestly. Re-export of one request is distinct from another business request using its destination. Do not interpret a payment-notification replay as a second payment.

### CF-07 — Disable A after issuance, without losing later funds

1. Populate B funds and an actual A wallet; issue invoices using both already covered B inventory and a separately covered later batch where the fixture needs one.
2. Disable new invoice issuance or attempt a supported software rollback after one invoice is paid and another remains unpaid.
3. Validate reader/writer/schema capability before opening data. Retain the current key-containing representation and original pending sends; an older B snapshot lacking later keys cannot replace it silently.
4. Pay the previously unpaid invoice after disablement. Discover and spend the output over unchanged released B node/core-service binaries.
5. Unsupported old writers refuse safely; optional presentation rollback does not authorize old code to overwrite unknown key/journal state.

**Oracle:** unchanged chain/artifact identity, key-set preservation, actual late-payment spend and explicit supported-version result. No sweep, new account, index rebuild or mandatory node rollout is introduced.

### CF-08 — Snapshot/subscription overlap with a reorg

1. Start restoration/scanning of all retained destinations, including keys with no observed payment and no reliable issuance journal.
2. Arrange a receipt during the initial snapshot/subscription overlap, a duplicated notification, and a controlled reorg before completion.
3. Disconnect/reconnect the source while following its real ordering/cursor guarantees. Use bounded reconciliation to establish the declared current-funds completeness point.
4. Check that every relevant accepted unspent outpoint appears once, reverted observations are removed and a late payment to a previously inactive retained key is still discovered.
5. Make the required resumption/history capability unavailable. Report the affected incomplete view rather than complete zero balance or indefinite silent scanning.

**Oracle:** an independent expected outpoint set at a stable observation point; no assumed atomic RPC snapshot or lossless notification queue. This case qualifies the declared own-node/approved-source contract, not truthfulness of an arbitrary malicious endpoint.

## 6. Durable public accounting and consensus context

### CF-09 — Backfill/live cutover interrupted during acceptance changes

1. Build a small independently expected chain/transaction ledger and start backfill from the declared supported point.
2. At the live cutover, interrupt around the existing raw-record, acceptance-removal/addition and progress commits. The implementation's smallest safe durable unit is specified in the accounting detail.
3. Restart with a replayed delta and a controlled reorg. Required raw records/derived dependencies must exist before affected progress is advertised complete.
4. Reconcile to one checkpoint and compare clean replay, interrupted execution, SQL and API/browser accounting.
5. Also exercise an empty delta, absent prerequisite and worker error. None may advance an unrelated view's readiness or silently discard pending work.

**Oracle:** same accepted monetary effects and declared coverage as clean processing of the same view. Intermediate incomplete views can be unavailable; they cannot be labeled complete with partially applied money effects. Do not require a transaction spanning unrelated processes or a new global event log.

### CF-10 — Missing predecessor, final small batch and failover

1. Deliver a transaction/address-mapping dependency before its referenced output is available, then stop new fixture traffic while the final raw batch is below its normal size trigger.
2. Exercise the declared bounded tail flush and missing-reference recovery. Waiting for an unrelated future block is not the recovery mechanism.
3. Fail over to the same configured chain with insufficient historical data or an unusable resume point. Keep already verified data and make affected coverage/readiness explicit.
4. Resume from an approved source with the needed data; complete the mapping and checkpoint without duplicate money effects.
5. Repeat with a wrong-chain endpoint and require rejection before adopting its data. A synced flag alone must not satisfy identity or coverage.

**Oracle:** per-view progress and exact transaction/outpoint/address mapping. A source that can answer current UTXOs but not full history is described by those separate capabilities; no obligatory full reindex is inferred from every failed request.

### CF-11 — One monetary identity, multiple byte/appearance records

1. Use reviewed corpus cases for the selected transaction-ID/full-hash/witness relationship, including valid randomized signing where supported. No new sighash mode or signature cache is needed.
2. Observe the same transaction's monetary outputs through repeated notifications or multiple block appearances in the controlled DAG fixture.
3. Verify that any retained raw/full-hash record identifies the bytes and source it actually represents. Do not substitute a later witness under an old byte-integrity claim.
4. Reconcile acceptance and outpoints once under the node rules; neither witness variation nor another appearance adds another payment.
5. Reorg and reapply the monetary observation; compare canonical effect with the independent expected ledger.

**Oracle:** UC-13 plus unique monetary identity/accepted-state rules, while raw-data provenance remains separate. A database need not retain every historical witness variant merely because the distinction is tested.

### CF-12 — Maturity/context changes after an eligibility result

1. Produce a valid reward fixture with its actual source context and selected maturity predicate.
2. Evaluate immediately before, at and after the permitted boundary, recording the same contextual units used by consensus.
3. Change the controlled accepted/UTXO context before a prepared spend is finally checked. Exercise relevant existing optimized paths and a fresh validation path.
4. The current full eligibility decision must agree with fresh authoritative inputs. A reusable cryptographic sub-result cannot establish current maturity, unspent status or other contextual rules.
5. Restart/reconcile wallet state and actually spend only under a permitted view; no stale UI eligible flag authorizes a successful-send claim.

**Oracle:** finalized rule/corpus and independently observed context. Do not invent a new PQ validation cache to obtain a cache test; qualify only implemented optimizations and the necessary current checks.

## 7. Mining, representations, backups and release

### CF-13 — Old mining work after a configuration change

1. Establish a covered payout destination and identity-checked node/bridge configuration; obtain a real job under that configuration generation.
2. Change endpoint or payout configuration, invalidate local stale work as specified, and lose an old submission acknowledgement.
3. Reconcile the original block/work identity where the protocol permits. Do not invent a second reward or treat every accepted share as an accepted block.
4. Separate local job validity from consensus validity: an older same-chain block can still be consensus-valid and pay the previously configured covered destination. Retain that key and account for the actual accepted reward. Local configuration changes do not rewrite the network's block rules.
5. Reject wrong-chain adoption; qualify actual ASIC/firmware separately from software job replay. One physical device configuration does not qualify every model/firmware.

**Oracle:** job/configuration provenance, actual accepted block/reward path, before/at/after maturity and spend. Repeated rewards to the deliberate covered mining address do not consume one fresh key per block.

### CF-14 — Integer precision and reverted aggregates

1. Select exact valid boundary amounts and aggregate sizes from the final field/range contract, including the smallest relevant values and upper limits for each published view.
2. Round-trip through actual node/RPC, SQL, language adapters, API/socket and browser representation. Explicitly exercise a value that would lose precision in a default floating-point path when within the declared representation range.
3. If a representation probe lies outside actual economic/transaction limits, label it a component parser/range test, not a funded mainnet transaction. Live E2E uses valid funded amounts.
4. Apply/remove/reapply accepted effects and recompute exact aggregates. Checked overflow or unsupported values fail explicitly; no silent clamp, rounding or JSON conversion is allowed.
5. Compare against an independent integer ledger, including serialized types, not only formatted decimals.

**Oracle:** equal exact atomic integers and specified rejection at unsupported boundaries. SQL aggregate capacity and individual value storage are separate checks; one correct column type does not prove a whole query's range.

### CF-15 — Password change and old recovery artifacts

1. Export a verified encrypted backup, then change the live wallet password and interrupt a replacement export.
2. Prove the live committed wallet reopens under its supported current credentials without changing key identities. An interrupted transition preserves the documented recovery path.
3. Restore the older artifact using the credentials that actually encrypted it. A password change to the live file does not re-encrypt remote copies or revoke private keys contained in them.
4. Verify a replacement export and its actual key/journal coverage before describing that artifact as updated. Interrupt before the required independent-copy acknowledgement and durable coverage receipt; the old qualified covering copy must remain usable. Retire it only after the replacement satisfies the declared custody and coverage policy.
5. Never claim all old copies have been erased or invalidated. Key-compromise response/coin movement is a distinct explicit operation, not an automatic consequence of password change or A enablement.
6. Include one test key in both an older artifact and a verified new-credential artifact, then mark the older artifact potentially compromised. The same key remains retired from new allocation despite its new coverage; preserve existing keys/funds and use only independently generated unaffected keys with verified coverage for new destinations.
7. Restore a cumulative artifact and compare its exact captured key set. A later key or operation absent from that generation remains outside its recovery claim; unavailable required credentials are reported without a successful-recovery claim.

**Oracle:** artifact-specific encryption/coverage and unchanged key ownership. Backup availability, encryption-key knowledge and absence of unauthorized copies are separate assumptions; no new cloud revocation service is part of this plan.

### CF-16 — Artifact drift and populated rollback

1. Qualify a candidate and record binary/container/config/corpus digests, platform/features and schema capability.
2. Introduce a differing rebuild/configuration under the same friendly version label. Publication/install verification identifies the mismatch; affected evidence must be revisited before that changed set is represented as qualified.
3. Rehearse distribution/verification with the actual qualified set in the controlled release environment. After separately authorized real publication, append the actual released B references for A. Release-candidate qualification does not depend on prior publication, and executing this case is not authorization to publish a production release.
4. Upgrade a populated wallet and optional presentation components while leaving the baseline B node/core services unchanged. Disable new A issuance or use a proven supported rollback with late funds and pending operations present.
5. Preserve current keys, monetary history and accepted B rules. Unsupported older schema writers refuse; generic rollback-to-old-snapshot instructions cannot pass.

**Oracle:** artifact identity plus actual retained funds behavior. Existing trusted release distribution/verification is used; no new PKI, consensus activation or mandatory multi-version service deployment is required.

### CF-17 — A receipt is spent before a key-only restore

1. Receive two payments to a retained destination and spend one output through an ordinary valid transaction.
2. Restore keys from a backup that lacks the later invoice terms/payment journal. Supply a source that qualifies current UTXOs but lacks complete spent-receipt history.
3. Recover/spend the remaining owned output. Report the actual current-funds completeness separately from unknown historical received amount, requested amount and customer association.
4. Do not infer unpaid status from zero remaining outputs or subtract a spent receipt from known accepted invoice history when that history is available.
5. If an approved historical source or surviving journal becomes available, reconcile without duplicate credit; otherwise retain the explicit historical limitation and keep watching late payments.

**Oracle:** current owned UTXOs and artifact-specific metadata knowledge. Complete invoice history is not recoverable from a key plus a current balance alone.

### CF-18 — Retention growth, query budgets and exhaustion

1. Generate a declared test volume of retained unpaid/cancelled/expired destinations and resolved/unresolved operations, using isolated disposable test keys. Storage/resource evidence uses the actual supported key representation; mock key sizes cannot qualify it. Any later payment uses controlled network funds.
2. Measure snapshot/export/open/scan cost and query batching under the selected profile budgets. Unpaid destinations remain watched; no deterministic derivation gap rule applies to unrelated independent keys.
3. Exhaust an allocation, pending-operation or resource bound. Reject/stop only the affected new work with a clear recovery instruction; existing ownership and supported read/monitoring operations remain recoverable.
4. Apply the selected eligible metadata-compaction policy. Preserve all required keys, unresolved original transaction records and coverage semantics. Expired retry scopes must fail explicitly, never be reinterpreted as fresh requests.
5. Restart/restore and pay a previously unpaid retained destination; reconcile scan pagination/reconnect without silently dropping that key or overstating completeness.

**Oracle:** bounded configured work, measured cost, retained key set and truthful query progress. Do not require every raw witness/event or completed business journal forever; do not delete fund-control material to make a benchmark pass. More storage scale may later justify another design, but v1 first measures and exposes its supported bound.

## 8. Worked accounting example

The following is a **synthetic arithmetic oracle**, not selected Qaspa emission, fees, maturity values or a claim that these transactions ran. Real fixtures substitute valid funded values under their profile. It illustrates CF-03/09/11/17 and the difference between invoice receipts and wallet UTXOs.

| Ordinary transaction | Inputs | Outputs | Fee |
|---|---:|---|---:|
| T — first payment | 10,000 | 2,300 to destination I; 7,679 sender change | 21 |
| S — recipient spends T's output | 2,300 | 500 external; 1,787 fresh recipient change | 13 |
| L — later payment to I | 1,000 | 200 to I; 791 donor change | 9 |

All values are atomic integers. Destination I's accepted receipt history includes T and L; S's fresh change belongs to the recipient wallet but is not another receipt to I.

| Accepted fixture view | Received at I | Recipient wallet unspent value | Reason |
|---|---:|---:|---|
| T | 2,300 | 2,300 | Initial receipt remains unspent |
| T, S | 2,300 | 1,787 | Spending changes the wallet balance, not received history |
| T, S, L | 2,500 | 1,987 | Another actual payment adds 200 once |
| T, L after S loses acceptance | 2,500 | 2,500 | T's output returns to the unspent set; S's outputs disappear |
| T, S, L after S is accepted again | 2,500 | 1,987 | Reapplication restores the same effects |
| Same final view with duplicate notifications | 2,500 | 1,987 | Notification count is not payment count |

With all three ordinary transactions accepted, participant/output value is 7,679 + 1,987 + 791 + 500 = 10,957, and fees total 43: together 11,000 original input units. With S removed, output value is 7,679 + 2,500 + 791 = 10,970 and fees are 30. This slice treats fees leaving these participants separately; actual coinbase distribution follows the selected reward rules and its own fixture ledger.

A keys-only restore covering all those owned keys can discover 1,987 current units if its source supports complete current UTXOs. It cannot infer I's 2,500 historical receipts, old requested amount or business identity solely from that balance. These are separate assertions with separate data prerequisites.

The six arithmetic views and ordinary-transaction conservation were checked during this planning update. That static example check does not execute Qaspa consensus, signing, network, wallet or service code.

## 9. Evidence and completion

Map each case to its listed B/A IDs and changed code boundary. Record the exact injected cut, surviving artifacts, expected/actual state and observation point. Classify every result as executed PASS/FAIL or NOT RUN with the actual missing prerequisite. None is marked executed by writing this plan.

Run a focused case after its owning boundary changes, then the affected integrated join. Reuse the same public fixture ledger across wallet/node/services. Repeated green runs without a changed input or diagnosed intermittent condition add no new scope evidence. A deliberate outage test passing its safe-state assertions does not authorize omitting ordinary healthy-path qualification.

Required closure is bounded: these are assertions inside the existing B/A cases mapped in the case index above, not separate release gates. A release-applicable case without real evidence leaves its mapped owning B/A cases incomplete. A reviewer can request another composed case for a concrete uncovered interaction, but no exhaustive Cartesian product of every failure/platform/configuration is required.
