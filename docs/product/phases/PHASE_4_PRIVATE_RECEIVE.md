# Phase 4 — Optional Private Receiving on the Released B Chain

**Status:** Implementation and qualification plan; no privacy or migration test is claimed complete.

**Release:** First Stage A update, after a qualified Stage B.

**Parents:** [Product scope](../QASPA_MVP.md), [acceptance](../MVP_ACCEPTANCE.md), [upgrade compatibility](../UPGRADE_COMPATIBILITY.md), [shared wallet foundation](PHASE_1_PQ_WALLET.md).

**Implementation detail:** [Wallet ownership, durable operations and recovery](../details/WALLET_RECOVERY.md) specifies invoice-record placement, late asynchronous results, scoped retries, retention, credentials and recovery limits without adding another storage system.

## 1. Product outcome and hard boundary

An existing B user updates the wallet and can optionally issue a fresh one-time receiving invoice. The same account, funds, chain and ordinary payment flow continue to work. There is no mandatory new wallet, token swap, transfer of all coins, new genesis or full chain reindex just to enable A.

**First A is a wallet/service feature over the exact released B consensus and relay contract.** Released B node binaries must accept, relay, mine and validate A-generated transactions. A change requiring a new opcode, commitment, signing domain, suite, address/output class, witness rule or relay limit is a separate future protocol proposal; it is not a fallback implementation of this phase.

The invoice carries a fresh compact PQ destination and the selected payment metadata. It does not put invoice identity, a persistent recipient identifier or a new discovery payload on chain. The payer needs the destination/key hash; the public key is supplied by the owner when spending under the same B contract.

A makes a conditional claim about linking fresh received outputs to a persistent recipient. Amounts, transaction edges, timing and network/RPC observations remain visible. Publicly disclosed invoices, reused destinations and co-spending can reveal associations. Historical B transactions remain public.

## 2. Evidence and dependencies

The [PR #19 design snapshot][spec] describes key-hash invoices, persistence before export, advisory expiry, ordinary matching of known hashes and backup/recovery requirements. It also warns that address checksums do not authenticate payer metadata. Its Genesis wording and draft constants must be reconciled with the accepted B-first plan; this phase does not import them as final parameters.

Existing [address-set scanning][scan], [storage export/import][storage-api], [encrypted payload][payload] and [wallet API][wallet-api] are integration points. Phase 1 qualifies their PQ payment, durable storage and recovery behavior. Do not create a second private-receive transaction engine or reuse the classical ECDH stealth scanner.

Parser, UX and journal development can start against an explicitly identified stable B candidate and the agreed Phase 1 storage/API contracts. Record those revisions and recheck affected fixtures if the candidate changes. Keep the first-client scope and shared single-writer constraints explicit during development; pending release artifacts or independent review do not block unrelated implementation.

Final qualification evidence required for P4-07 and release:

- Exact released B node, wallet and service versions, binary checksums and source SHAs.
- Frozen `docs/protocol/PQ_PAYMENT_V1.md` and public vector corpus from Phase 0/1.
- Qualified B payment/reward/backup path and recorded wallet schema/coverage semantics.
- A populated B fixture containing normal history, old UTXOs, rewards, change and a B-format backup.
- Reviewed receiver threat model and a bounded first-client scope.
- One writer for a wallet profile's issuance state. Distributed multi-device issuance is outside this release.

Only local invoice metadata, workflow and any necessary wallet/service presentation changes belong here. All shared PQ core and fee/storage primitives are counted in Phase 1.

## 3. Work packages

### P4-01 — Freeze a minimal invoice format and strict parser

**Depends on:** an identified stable B address/payment candidate and the reconciled invoice/privacy design for development. Final P4-07/release qualification requires the actual released B contract/artifacts and required review disposition; it does not substitute a candidate build for released-B compatibility evidence.

**Touch:** existing wallet API/CLI parsing; a small new invoice type/module as needed. Proposed artifacts: `docs/protocol/PQ_INVOICE_V1.md` and `testing/fixtures/pq_invoice_v1.json`, with format and negative-vector descriptions.

**Deliver:** the exact envelope grammar, canonical byte/text fixtures, supported constraints and typed parser errors. A local issuance retry handle belongs to the wallet journal; it need not become a public invoice field or any on-chain identifier.

1. Bind the invoice to the exact chain and B-supported suite/destination version. The format must not infer an ambiguous network instance from a generic prefix.
2. Use the canonical compact destination, not a full public key. Include only required version/network/destination information and explicitly selected optional amount, expiry and display metadata. Add an invoice identifier only where needed by the application; do not invent an on-chain nonce or identity.
3. Freeze decimal units/precision, supported amount range, size limits, text/binary encoding, duplicate fields, unknown optional versus required fields and canonical round trips. Define zero/omitted amount, expiry units/time interpretation, text normalization and escaping for included URI/QR surfaces explicitly. Preserve exact atomic amounts; reject negative, overflowing or over-precision inputs rather than rounding them into another request. CLI copy/paste testing is required for the CLI release; test QR round trips only when a QR surface is actually included. This package does not require a new QR application or client.
4. Keep amount/expiry/label advisory and unauthenticated unless a separately reviewed authenticated request protocol is introduced. Address checksum validity is not merchant authentication.
5. Parse locally without fetching arbitrary remote URLs, executing metadata or disclosing the invoice to another service. Render untrusted text safely.
6. Confirm exact destination, network and amount before payment. Reject malformed or unsupported required information rather than silently discarding it. Keep parsing, displaying a request and authorizing a send separate; changing a decoded request invalidates any previous send confirmation.

The parser consumes untrusted local text and produces a validated request with explicit supported constraints. It must not create keys, mark an invoice paid, fetch a supplied URL or submit a payment. The sender obtains recipient authenticity through the chosen trusted delivery/verification process; this phase adds no invoice signature protocol. A valid checksum proves neither the merchant's identity nor the truth of a label.

**Acceptance:** deterministic round trips and cross-client fixtures; malformed, oversized, duplicate, wrong-chain and unsupported-version inputs fail clearly. Parsing cannot alter a previously confirmed payment or automatically broadcast one.

### P4-02 — Issue fresh invoices with recoverable keys

**Depends on:** Phase 1 durable key allocation/export; P4-01.

**Touch:** existing encrypted key/account storage and a small local invoice journal. Reuse the same compact PQ output builder and random key generator used by B.

**Deliver:** one committed mapping from a local retry handle and canonical issuance intent to a covered key and immutable invoice bytes. The journal uses P1's wallet writer and commit, not a separate service or reservation database.

1. Validate the issuance intent first: selected chain/contract, requested amount, expiry and selected metadata. Only the explicit new-request path durably allocates a wallet-issued current-scope handle and its canonical intent record under [the shared retry contract](../details/WALLET_RECOVERY.md#52-scoped-handles-without-eternal-retry-logs). An existing handle with different terms conflicts; an unknown, retired or unavailable old-scope handle fails without creating an operation.
2. Under the shared P1 writer, load that known operation and return any prior committed result. Otherwise complete its existing draft once: reserve one available covered key, construct the complete canonical invoice, and commit the reservation, intent, exact bytes and watched-key association together. Only a successful durable commit permits returning text, displaying a QR code, copying to the clipboard or an API response. Retries return the same committed bytes for that handle without reallocating a key.
3. Treat every committed invoice as possibly disclosed, including a crash before the caller saw its result. No delivery-acknowledgement protocol is needed to make this safe. Retain its destination permanently for that request; cancellation, expiry, failed export and absence of chain activity cannot return it to fresh inventory.
4. Keep issuance state separate from observed payments. A single invoice can receive multiple valid UTXOs; expiry and “used” labels cannot delete keys or prevent discovery. Re-exporting an existing invoice returns its original bytes and current local status, not a silently extended expiry or changed amount.
5. Store invoice-to-key ownership, retry intent and sensitive labels inside authenticated encryption. The public destination is allowed to leave the wallet; secrets and internal owner identifiers are not. Editing the business request after commitment creates a separately confirmed new request with a new destination; retain and watch the old one.
6. Reuse Phase 1's backup-covered inventory of independently random keys to avoid manual backup per payment. A adds invoice reservation and journal semantics; it does not implement another generator, storage commit or key-pool backup primitive.
7. When the covered inventory is exhausted, invoke Phase 1's batch replenishment/verified backup path or ask for one batch export. If coverage cannot be confirmed, stop new private-invoice issuance with a clear recovery action. Existing funds, scanning and ordinary B operations needing no new key remain usable; B fresh-key operations retain their existing coverage requirements.
8. Do not label a background copy “backed up” before it succeeds. A backup in the same failure domain has limited protection; make that visible. An acknowledged backup of the batch covers funds keys; it does not automatically cover invoice records created afterward.

Use the smallest local journal scope needed for safe retries. A restored/stale journal starts a new local issuance scope; old retry handles return an explicit history-unavailable/superseded result instead of being mistaken for new requests. A deliberately compacted record similarly returns retired/unavailable while its key remains retained; the [retention contract](../details/WALLET_RECOVERY.md#9-bounded-retention-without-deleting-money-authority) does not require eternal full invoice journals. This is a local recovery boundary, not a multi-device coordination protocol or a new field in transaction bytes. A user may explicitly issue a new request in the current scope, using a new covered key while all old keys remain watched.

| Ordered transition | Input and durable result | Outward behavior |
|---|---|---|
| Draft → validated intent | Canonical terms and durably allocated current-scope operation handle; no key allocation yet | Validation failure reveals no new destination. |
| Validated → committed | One P1 wallet commit binds covered key, request/intent, immutable invoice bytes and retained watch association | Only now may the invoice leave the wallet. Concurrent same-handle calls resolve to this one result. |
| Committed → returned or return uncertain | The same committed bytes remain authoritative regardless of whether the caller received them | Retry/re-export reads the original result. Do not infer non-disclosure from a lost acknowledgement. |
| Committed → locally cancelled/expired/archived | Status metadata changes; key/request association and original bytes remain | Report status before re-export. Never auto-renew, auto-publish a cancelled invoice or recycle its destination. |
| Any retained invoice → payment observation | Separate per-outpoint accepted/pending/reverted records from P4-04 | Any late/repeated real payment is discoverable; issuance labels do not control chain validity. |

| Failure, cancellation or retry | Required result |
|---|---|
| Crash before the atomic invoice commit | No invoice bytes have been returned. Retry of a known durable draft may complete that operation once; an unknown handle allocates nothing. Any already committed shared reservation remains bound to its operation. |
| Crash after commit but before/during return | Original bytes and key survive; same-handle retry returns them with current status, not a new invoice. |
| Same handle and same intent arrive concurrently | One durable invoice and one destination; both responses refer to the same result. |
| Same handle has changed amount, expiry, label or chain | Explicit conflict; caller must deliberately create a new request. No overwrite or silent reuse. |
| User cancels a draft versus a committed invoice | Uncommitted draft consumes no exposed key. Committed invoice is retained as possibly disclosed, even when cancelled before a confirmed return. |
| Covered inventory is exhausted or its backup acknowledgement is uncertain | Do not publish. Use P1's verified replenishment/reverification path; no hidden fallback to an old destination. |
| Retry comes from before a stale-backup restore | Explain that the old result journal is unavailable; do not reconstruct its terms or allocate under its old handle. New issuance uses the new local scope and a fresh covered destination. |

**Acceptance:** distinct requests in the supported single-writer profile get distinct destinations, including races with B receive/change/payout allocation; same-handle replay is byte-identical and changed intent conflicts. Interrupt before/after the wallet commit and every outward return, lose the response, then retry. No exposed key lacks durable ownership and the stated backup coverage. Inventory exhaustion/failure and stale-journal replay cannot silently issue an unprotected or previously assigned destination.

### P4-03 — Make payer compatibility explicit

**Depends on:** P4-01–P4-02 and the B payment builder.

**Touch:** selected wallet/CLI invoice import and confirmation UI, not consensus or node validation.

**Deliver:** full-invoice and explicitly supported address-only sender flows, with a capability/constraint table usable in the release instructions.

1. An A-capable sender validates the invoice, creates an ordinary B transaction to its compact destination and uses normal B fee/change handling.
2. A sender without invoice parsing can still pay the underlying B destination only through an explicit address-only export/flow that preserves or separately confirms the intended amount and exact network. Do not silently strip required metadata from an unsupported invoice.
3. Unknown required fields or ambiguous networks produce an unsupported-request error with an update/manual-address alternative. Updating recipient/sender wallet UI does not require updating B node binaries.
4. Advisory expiry warns before payment; a late on-chain payment remains valid. Requested amounts do not change consensus validity. If an amount is omitted, require explicit sender entry; if the sender changes a requested amount or pays after expiry, show that difference in the final confirmation instead of silently treating it as the original request.
5. Show the amount actually being sent and the fee. Invoice labels must not override the trusted network/destination or imply authenticated merchant identity.

**Acceptance:** upgraded sender and recipient complete a payment through unchanged B nodes. A legacy B sender can pay the explicitly exported canonical destination after ordinary confirmation; unsupported full invoices never become silently altered payments.

### P4-04 — Discover every payment and reconcile lifecycle state

**Depends on:** P4-02–P4-03 and Phase 1 UTXO discovery.

**Touch:** [address-set scanning][scan], existing UTXO subscriptions/processor, local invoice observations and service presentation only where needed.

**Deliver:** an outpoint-based payment view with explicit scan completeness and invoice status derived from observations, not an irreversible `paid` flag.

1. Match outputs against all retained invoice destinations using the existing B class. No ML-KEM payload, ECDH scan key, view tag or new on-chain invoice field is needed. The durable key/watch association precedes export; online subscription and subsequent snapshot/reconciliation must cover any interval before notifications are ready. Offline issuance does not imply immediate online payment detection.
2. Track actual payments by outpoint and node acceptance state. One invoice may be unpaid, partially paid, overpaid or reused; all owned outputs remain discoverable and spendable under normal B eligibility rules. Deduplicate notifications about one outpoint, but count two distinct payment outpoints even when their amounts match. If surviving invoice records assign one destination to distinct requests, report that association conflict: wallet funds still count each accepted outpoint once, while business attribution remains unresolved instead of automatically satisfying both requests. Missing earlier records cannot be detected from chain data alone.
3. Mark reuse as a privacy downgrade, retain history and issue a new destination for a new request. Do not enforce a global spent-key registry or refuse valid late/repeated funds.
4. Treat expiry as an annotation. An expired unpaid invoice remains watched because someone can still pay it.
5. Reorg/reconnect reverses payment observations as needed, without recycling a possibly disclosed destination or deleting its key.
6. Report current funds independently from invoice business metadata. Missing old labels/requested amounts do not justify omitting recovered UTXOs or inventing invoice details. Derive received amount from accepted observations within the declared history coverage (not from current unspent state; after a keys-only restore, report history outside coverage as unavailable); keep it separate from the remaining unspent balance so spending a receipt does not make the invoice appear unpaid.
7. Treat overpayment as a visible accounting condition, without automatic refund. If the user chooses to return funds, use a separate ordinary send with a separately verified recipient destination, amount and fee. Do not infer a safe refund destination from transaction inputs or untrusted invoice metadata, and do not add a refund engine to this release.

| Observation | Invoice/accounting action | Key retention |
|---|---|---|
| No payment, including expired request | Unpaid/expired annotation; incomplete scan remains explicit | Keep watching; no fresh reallocation. |
| Pending versus accepted payment | Show actual state; count received amount under the selected node acceptance contract | Keep key regardless of label. |
| Replayed notification for the same outpoint | Update its state without adding another credit | Unchanged. |
| Another distinct partial/excess/late payment | Add the real outpoint and update request/reuse warnings | Both payments remain owned. |
| Receipt later spent by the owner | Update UTXOs/balance while retaining the received-payment observation | Retain key for reorg or later payments. |
| Acceptance removed and later restored | Reverse/reapply that observation exactly once; re-evaluate displayed received amount | Never recycle the destination. |
| Restored keys with missing invoice terms | Recover funds; display unknown business metadata instead of reconstructing an amount/identity | Watch every key, including unpaid ones. |

**Acceptance:** ordinary, replayed-notification, distinct repeated, late, partial and overpayments reconcile to the exact outpoint set and balance. A reorg removes/reinstates observations without losing keys, double-counting money or reissuing an old destination as fresh. Spending a receipt changes spendable balance without erasing its accepted receipt history; lost business metadata is reported as unknown.

### P4-05 — Preserve B wallets and make backup restoration safe

**Depends on:** Phase 1 storage/coverage contract; P4-02 issuance model.

**Touch:** existing wallet open/import/export and encrypted local metadata. Change the schema only if needed; use one explicit atomic version transition.

**Deliver:** an in-place open/migration procedure, a clean-restore procedure and a declared downgrade result. A supported rollback must preserve all current keys; safe refusal is preferable to pretending that an older snapshot is a complete rollback.

1. Open existing B wallets with the same account identity, keys, chain, balances and pending state. Keep ordinary receive/send usable whether private receiving is enabled or not.
2. If migration is needed, acquire the same profile writer, validate/decrypt the source, preserve a verified encrypted recovery copy, build/validate the new representation and atomically commit. Compare key/account identities, pending original transaction records and required metadata before allowing further writes. Interruption leaves either the old valid state or the complete new state. The local recovery copy protects the migration procedure; it is not automatically an independent device-loss backup.
3. Distinguish **funds-key coverage** from **invoice metadata coverage**. A pre-backed batch recovers every destination key even if later labels, issuance history or requested amounts were absent from that backup. Never claim complete invoice-history recovery from key coverage alone.
4. On restoring such a batch, retain and watch **every** key, including destinations with no current payment. An unpaid invoice may already have been exported; the chain cannot prove the key was never disclosed.
5. Retire the restored batch from new issuance when its journal is stale, missing or untrusted. Start a new local issuance scope and generate a fresh backed-up batch when new invoices are needed. Do not reuse keys because a scan found zero payments; do not infer an old retry result from those keys alone.
6. Preserve B UTXOs and restore B-format backups using A software. A B backup cannot contain independent A keys generated later; show that coverage boundary.
7. Require verified encrypted backup coverage for the first A batch before export. Already verified B coverage is sufficient when it includes the intended unused keys and their chain/suite interpretation; enabling A alone does not require a redundant export. Create or update a backup only when the intended keys are not covered. Payments then consume the covered batch without new manual steps. Refresh metadata backups automatically only where acknowledged, or through an explicit export.
8. Define downgrade support. Old software cannot write an unsupported schema or overwrite new keys. If a representation is claimed backward-writable, prove that the old writer preserves the new keys and metadata; merely accepting the same version number is insufficient. Otherwise refuse the unsupported write. Rollback preserves the current key-containing wallet and backup; it cannot blindly replace them with an older B copy.
9. Keep one active writer per profile. Restoration starts a new issuance scope/batch and requires retiring the prior active copy; local scope changes cannot coordinate or disable a stale independent clone. Distributed multi-device issuance is separate work.
10. Preserve P1-05's original outgoing bytes and retry identities during in-place upgrade. A stale backup may recover keys without those later operation records; use P1-06's explicit recovery limitation rather than automatically recreating a missing invoice payment or refund.

Perform recovery in this order: validate the backup and chain interpretation → recover all covered keys → retire uncertain allocation/retry state → scan/reconcile every retained destination → report funds and metadata completeness separately → enable new issuance only from a trusted covered inventory. Recovery is not contingent on creating a new account or moving recovered funds. A current live B wallet with a trusted journal can keep using its already-covered unexposed keys; conservative retirement applies to uncertain restoration, not every normal B-to-A open.

**Acceptance:** interrupt each migration boundary; B funds/backups and surviving pending-send records remain usable. Restore a batch backup from before two invoices were exported, pay both after restoration, and recover/spend both outputs. New issuance uses a different destination. An absent/stale journal causes all covered keys to be retained and retired, not recycled; an old request retry cannot masquerade as a new request. Any supported rollback retains new A keys, and unsupported old writes leave the current wallet intact.

### P4-06 — Keep privacy behavior honest and practical

**Depends on:** P4-03–P4-05.

**Touch:** existing coin selection/change, confirmations, scan transport settings and invoice presentation.

**Deliver:** a short threat-model/behavior matrix tying each claimed benefit to an actual wallet behavior and an observable limit. Keep merchant/customer metadata private; do not add a public identity directory.

1. Deliver invoices privately through the user's chosen channel. Public posting exposes recipient associations; the wallet cannot undo that.
2. Use fresh normal change keys from the shared covered inventory and avoid automatic consolidation of unrelated receipts. Prefer a suitable single input when feasible within ordinary fee/eligibility limits; disclose linkage when a payment requires combining invoice outputs. Reuse the bounded coin selector instead of adding a mixing/search engine; any changed payment or fee still requires the ordinary confirmation.
3. Keep B funds spendable without a mandatory transfer/private account. Moving B funds to a fresh destination leaves a visible transaction edge.
4. Explain RPC disclosure: watching hashes through a third-party endpoint can associate them with one client. Batching alone is not anonymity. Support the existing own-node path and disclose remote-service trust.
5. Keep invoice-to-owner mappings, sensitive labels and private key material out of analytics, public explorer requests, logs and crash reports. Watch-only exports disclose their included public destination set.
6. Do not automatically refund overpayments, mix coins, add transactions or introduce hidden privacy fees. No amount, sender/graph or IP-hiding claim belongs here.

**Acceptance:** transaction bytes and public chain/RPC/explorer requests contain no new persistent owner/invoice field; legitimate private wallet metadata stays inside its authenticated local boundary. Tests cover fresh change, multi-input linkage disclosure and RPC behavior. Independent review evaluates the actual claim rather than inferring privacy from random-looking destinations.

**Remote-scanning disclosure (P4-06):** recovery/discovery retains covered keys, including unpaid or retired invoice keys. Disclose before enabling invoices that an RPC operator can associate destinations observed in the same watch-set query or correlated wallet session; this includes retained invoice destinations but need not reveal which keys are invoices, their private contents or real-world ownership. A trusted own node changes that operator assumption, not the public graph or network-privacy limits. Measure scanning cost for a large retained watch set without dropping keys to improve the result (R07).

### P4-07 — Prove A against unchanged B binaries

**Depends on:** P4-01–P4-06, required privacy review and populated B fixture.

**Touch:** Phase 1's integration harness with upgrade scenarios; proposed `testing/integration/src/pq_invoice_upgrade.rs` and `wallet/core/src/tests/pq_invoice_lifecycle.rs` if those locations fit the harness.

**Deliver:** the E4 evidence bundle, including exact old B artifacts, retained data/backup fixtures, acceptance/amount assertions and exclusions. Invoice parser and local fault tests can run earlier, but they cannot replace this old-binary join.

1. Pin **released B** node and core indexer/API/socket binaries/configuration by checksum and source SHA; keep them unchanged in the baseline compatibility run. Optional A presentation updates have a separate regression result.
2. Begin with B history, ordinary funds, rewards, change and a B backup. Record genesis/Chain ID, supply rules, balances and outpoints.
3. Update only wallet/service components needed for A. Preserve state without reinitializing the chain, requiring full index rebuild or moving user coins.
4. Spend old B UTXOs, issue/pay/discover an A invoice and spend its output through the same B nodes and core services. Verify identical consensus/relay policy, script class, fees and accepted-state indexing; matching database schemas alone are not binary compatibility evidence.
5. Restore a B backup with A software and spend B funds; restore an updated A backup and spend A funds. Include the stale-batch restore test from P4-05.
6. Repeat restart, reconnect, controlled reorg, duplicate/late payments, backup failure, issuance retry and migration interruption. Include lost issuance response, changed-intent retry, publication followed by cancellation, background allocation races and a send timeout whose retry preserves P1's original bytes.
7. Requalify affected G2–G5/G7–G9 plus G6, including B reward maturity and spending through the updated wallet. Reuse the physical-ASIC work-production evidence when its mining/bridge binaries, interfaces and configuration are unchanged; repeat the affected reward-spend assertions when wallet/signing inputs change. A wallet-only first A must not require a mining/bridge update.
8. If released B nodes reject intended A transactions or require policy exceptions, this phase fails compatibility. Fix wallet behavior or re-plan a separate future protocol change; do not quietly update test nodes to obtain PASS.

**Acceptance:** exact-SHA evidence proves old/new flows with unchanged B node/core-service binaries and normal policy. A new-genesis demo, VM result or run with every component updated is insufficient.

### P4-08 — Release the optional feature with a narrow promise

**Depends on:** P4-07 evidence and resolved review findings.

**Deliver:** canonical invoice specification/vectors, scoped compatibility matrix, upgrade/recovery instructions and user-visible privacy explanation.

1. Provide an ordinary wallet update; B balances and operations remain available without extra onboarding.
2. Enable private invoice issuance after its batch's funds-key backup coverage is ready. The initial batch may require one backup setup/export; never imply an old B backup covers future keys.
3. Document supported senders and the explicit canonical-address alternative, preserving network/amount confirmation.
4. State which invoice metadata restoration reconstructs and what remains unknown. Explain retained monitoring of old batch keys and fresh issuance from a new batch.
5. Describe privacy limits and rollback support. Do not market confidential amounts, full anonymity or historical erasure.

**Acceptance:** an independent operator follows upgrade/restoration instructions, including a supported sender without invoice parsing, without developer intervention or a new chain.

## 4. Required qualification scenarios

| Scenario | Expected result |
|---|---|
| B user updates without enabling invoices | Same account, funds and ordinary send/receive |
| First A invoice | Fresh key durable and covered by verified recovery material before exposure |
| Repeated issuance/export retry or lost return | Same handle/intent returns byte-identical committed invoice; distinct request gets another destination |
| Same retry handle with changed terms | Explicit conflict; no overwrite, renewal or silent fresh issuance |
| Committed invoice cancelled before a confirmed return | Retained as possibly disclosed; no destination recycling or automatic republishing |
| Invoice and B receive/change/payout callers race for the last covered key | One shared allocation winner; no cross-purpose key reuse |
| Backup unavailable or covered pool exhausted | New issuance stops clearly; funds and monitoring remain usable |
| B backup restored by A software | B funds recover; independent later A keys are not falsely reported recoverable |
| Batch backup restored with stale/missing journal | All destinations retained/watched; batch retired for new issuance, including unpaid keys |
| Late payment to a pre-restore invoice | Funds found and spendable despite unknown business metadata |
| Old retry handle after stale restore | Clear unavailable/superseded journal result; new issuance uses a new local scope and fresh covered key |
| Partial, overpaid or duplicate invoice | Every valid outpoint credited; advisory status/reuse warning, no lost funds or automatic refund |
| Owner spends a receipt or chooses a refund | Received history and spendable balance remain distinct; refund is a separately confirmed ordinary payment to a verified destination |
| Controlled reorg | Observations reverse/reapply; no key recycling or duplicate balances |
| B nodes relay/mine A payment and spend | Same released consensus, policy and fees |
| Unsupported invoice/required field | Clear error or explicit address workflow; no silently lost amount/network requirements |
| Old wallet attempts unsupported schema write | Refused without corrupting current keys or recovery copy |
| In-place upgrade with a pending ambiguous send | Original bytes/input/change reservations preserved; retry does not create a new payment |
| Old-to-new transfer or co-spending | Visible linkage disclosed, never described as erased |

Use the common evidence contract: exact repository/SHA, released B checksums, commands, environment, public test transactions, expected/actual outpoints and balances, logs and exclusions. Fixtures use test funds/keys only.

## 5. Simple implementation choices

Reuse B's account, storage, backed-up key inventory, transaction builder, scanner, fees and output type. Add a bounded invoice record/parser and ordinary API/UI methods. Keep issuance separate from payment observations so duplicate payments do not require a large workflow engine.

Use a single-writer wallet and conservative restored-batch retirement. No distributed invoice service, mandatory cloud backup, on-chain invoice registry, new crypto suite, multi-device synchronization, generic migration framework or new database is required. Pool accounting and payout batching are separate integrations; their absence does not block this wallet feature.

### Parallel work and bounded teammate handoffs

| Work / owner boundary | Earliest useful input | Handoff and actual blocking dependency |
|---|---|---|
| Format/client: P4-01 and P4-03 | Stable B destination/amount contract and explicit first-client scope | Canonical invoice fixtures and confirmation/error behavior to the wallet owner. Parser work can precede B release; its final vectors must match the actual released contract. |
| Wallet journal: P4-02 | P1's allocation/coverage/commit interface plus P4-01 intent fields | One atomic issuance/retry contract and fault results. Do not implement another inventory while waiting for the shared primitive. |
| Discovery/recovery: P4-04–P4-05 | P1 scanner/restore contract and the journal representation | Outpoint/state cases, restored-inventory rules and safe schema/downgrade procedure. Test-only key and metadata fixtures permit early work; end-to-end recovery needs real B-funded outputs. |
| Privacy review: P4-06 | Concrete format, coin-selection behavior and query flow | Scoped claims, review findings and observable tests. Review may run alongside implementation; required findings close before release. |
| Compatibility integrator: P4-07 | Completed invoice path, populated B fixture and actual released B node/core-service artifacts | E4 baseline run with unchanged binaries and separate optional presentation regression. No waiting for a pool/mobile rollout, and no updating B nodes to make the test pass. |
| Release/runbook: P4-08 | Error/coverage contract for drafts, qualified P4-07 result for completion | Independently followed update/payment/restore instructions and the published supported-sender matrix. |

One wallet owner coordinates journal/storage/scanner edits; a client owner can implement parsing and presentation against the agreed fixture/API. The integrator assembles real compatibility evidence. These are responsibilities, not a requirement for a new team or service. Optional A presentation changes may proceed in parallel, but invoice customer IDs and delivery metadata do not become public indexer dependencies. None of this invoice work is a Stage B release prerequisite.

## 6. Estimates

Incremental A-only changed handwritten code plus focused tests/configuration. Phase 1's shared output/signer/fees/storage and covered key-inventory primitive are excluded; P4-02 counts invoice-specific reservation/journal integration, not a second pool implementation. Scores are subjective planning judgments; reliability is conditional on correct implementation and independent review. LOC is not a calendar commitment.

| Package | LOC | Complexity /10 | Reliability /10 | Confidence /10 |
|---|---:|---:|---:|---:|
| P4-01 format/parser | 180–400 | 5 | 9 | 7 |
| P4-02 invoice reservation/journal | 350–750 | 8 | 9 | 6 |
| P4-03 payer compatibility | 180–400 | 5 | 9 | 7 |
| P4-04 discovery/lifecycle | 250–500 | 7 | 9 | 6 |
| P4-05 migration/restore/coverage | 250–550 | 8 | 9 | 5.5 |
| P4-06 privacy behavior | 150–350 | 6 | 8.5 | 6 |
| P4-07 upgrade qualification | 400–850 | 8 | 9 | 5.5 |
| P4-08 release/documentation | 100–250 | 4 | 9 | 7 |
| **Incremental A envelope** | **1,860–4,050** | **7.5** | **9 conditional** | **5.5** |

Re-estimate after the covered-batch restore prototype and first unchanged-B-node payment. Do not add the old full invoice-subsystem estimate without removing shared Phase 1 work.

These transitions/failure cases refine the same eight packages. The shared allocation, export verification and outgoing-send recovery remain Phase 1 costs; Phase 4 owns only their invoice integration and focused compatibility tests. If prototyping reveals a larger journal/migration change, revise the estimate explicitly rather than introducing an unplanned framework or weakening the recovery boundary.

[spec]: https://github.com/qaspa-org/qaspa/blob/3696ea1683149d370ec1a84a90e84235a77f0592/docs/plans/PQ_STEALTH_RECEIVE_V1.md
[scan]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/utxo/scan.rs
[storage-api]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/interface.rs
[payload]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/storage/local/payload.rs
[wallet-api]: https://github.com/qaspa-org/qaspa/tree/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/wallet/core/src/api
