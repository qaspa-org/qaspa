# Chain, Reward and Service Accounting Contracts

**Status:** Detailed implementation proposal and source review. No production code, runtime PASS, public network or qualification result is created by this document.

**Scope:** The money/state boundaries inside [Phase 2](../phases/PHASE_2_MINING_NETWORK.md) and [Phase 3](../phases/PHASE_3_SERVICES_RELEASE.md). This expands their existing packages; it does not add packages to the 49-package plan. [Team handoffs](../TEAM_EXECUTION.md), [qualification cases](../QUALIFICATION_PLAN.md), [D01–D19](../DECISION_REGISTER.md) and [B-to-A compatibility](../UPGRADE_COMPATIBILITY.md) remain authoritative for ownership, gates and scope.

**Decision boundary:** First A changes wallet/invoice behavior over the exact released B output, witness, verifier and relay contract. This document does not introduce an A transaction type, new chain flag, mandatory full reindex, pool accounting, administrative consensus control or invoice registry.

Logical field/operation names below describe requirements. They are not mandatory SQL table names, RPC methods or a new platform. Use existing consensus, bridge, indexer, relational transactions, wallet queries and workflow artifacts. The canonical protocol bytes remain in the planned `docs/protocol/PQ_PAYMENT_V1.md` and common corpus; no competing payment specification is defined here.

## 1. What the source actually establishes

Inspection was refreshed for this detail pass: `master` is `66aef64f3830a4b5bdc5431bdf27c54f59c43fca`; open PR #20 is `30b16d0f6f046d64e62fb3314b1798cad66faa85`. They are distinct source baselines. Inspect the selected implementation revision again at intake; source presence is not runtime evidence.

| Boundary | Observed source behavior | Required implementation consequence |
|---|---|---|
| Reward construction | Eligible blue rewards use earlier blocks' recorded miner scripts; the red aggregate uses the current merging miner's script | One current payout address does not cover all reward authorization/ownership paths. [Coinbase builder][coinbase] |
| Accepted transactions and fees | UTXO processing accepts the selected-parent coinbase, evaluates normal transactions in merge-set order/context, and sums fees of the transactions accepted in that context | Do not credit every observed coinbase or every fee appearing in a block. [UTXO processing][utxo-validation], [acceptance entries][acceptance] |
| UTXO DAA metadata | `add_transaction` writes the supplied processing DAA score into created entries; the caller supplies the block/virtual point of view | The containing block's header DAA score is not automatically the UTXO entry's maturity origin. [UTXO diff][utxo-diff], [processor][virtual-processor] |
| Maturity | The validator rejects a coinbase input while `entry.block_daa_score + coinbase_maturity > pov_daa_score` | Test the node entry and the actual validation point of view; do not substitute blue score, container score or elapsed time. [Contextual validator][maturity] |
| Current funds versus selected-chain history | Current virtual UTXO notifications and selected-chain acceptance notifications are distinct outputs; selected-chain RPC returns accepted IDs associated with added chain blocks | An index cursor and a current wallet UTXO snapshot are not automatically the same accounting view. [Processor notifications][virtual-processor], [RPC service][rpc-service] |
| Raw ingestion and spending | `commit_txs` marks referenced output rows spent from observed inputs and clears its queues; the ordinary loop later calls `commit_utxos`, whose deletion loop uses those cleared queues | Correct the effect boundary using durable accepted inputs, not the incidental lifetime of a raw queue. Qualify current balances independently. [Block processor][blocks-processor] |
| Acceptance and cursor | Removal/addition commits and the key/value cursor commit are separate in the inspected code | Put the complete accepted effect and its progress in one recoverable unit. [Virtual-chain processor][virtual-chain], [cursor helper][cursor-store] |
| Address mapping | Input mappings join previously stored outputs and advance separate counters | A missing predecessor cannot be permanently skipped and later presented as complete address history. [Address mapper][address-mapper] |
| Numeric/storage representations | Amounts and scores use SQL `BIGINT`; aggregate queries cast to `bigint`; Go balance DTOs use JSON numeric `uint64` | Prove the selected ranges and exact external representation, including cumulative totals, before reusing those fields unchanged. [Models][tx-model], [schema][sql-schema], [queries][address-queries], [DTO][address-dto] |
| Script representation | The inspected UTXO DTO assigns a script-type label to a field named `scriptPublicKey` | A type label cannot satisfy a wallet/parser contract requiring actual script version and bytes. [DTO][address-dto] |
| Address identity | The balance use case uses a prefix/character regex and rewrites Qaspa prefixes to Kaspa aliases | Replace alias normalization with the actual frozen codec and exact expected-chain rules. [Address use case][get-balance] |
| Mining work identity | The bridge has a bounded job store and separate job identifiers; current lookup does not establish full requested/stored identifier equality | A retrieved slot is not proof that the submission refers to the intended job. Require exact job/configuration binding in the existing lifecycle. [Mining state][mining-state] |

### PR #20 reuse, without assuming its contents

The refreshed PR #20 Makefile already starts services with a bounded Compose wait and explicitly consumes live indexed devnet data instead of pretending to seed fixtures. Keep those improvements; add the actual PQ reward/payment/restore fixture assertions to that harness. Its readiness helper checks database error and node-connected state; that is useful dependency evidence, but not immutable chain identity, index coverage or monetary readiness. Its bridge listener adds bounded line/connection handling; consume and measure the relevant controls instead of writing a second listener. [PR #20 harness][pr20-makefile], [readiness helper][pr20-health], [listener][pr20-listener]

The inspected `BlocksProcessor.py`, `VirtualChainProcessor.py`, transaction model and address DTO have the same blob contents at master and the refreshed PR #20 head. Their accounting/representation obligations above therefore remain relevant after simply taking those PR #20 files. This is a source comparison, not a finding that an integrated runtime has been tested. [PR #20 block processor][pr20-blocks], [virtual processor][pr20-virtual], [model][pr20-tx-model], [DTO][pr20-address-dto]

## 2. Separate the six state meanings

The implementation must name the authority and observation point whenever it says “accepted,” “balance” or “confirmed.” A single `synced` flag cannot encode these distinctions.

| Meaning | Minimum identity and authority | What it does not imply |
|---|---|---|
| Block observed | Block hash, raw header/body provenance and node observation | Its transactions or coinbase have accepted monetary effects |
| Transaction appearance | Canonical transaction ID, containing block, position where available, observed full-hash/byte provenance under UC-13 | Another payment for every appearance or witness representation |
| Accepted receipt at a chain view | Canonical transaction/outpoint and its authoritative accepting context in the selected view | The output is still unspent or currently mature |
| Current virtual UTXO | Node-reported outpoint, amount, script/version, coinbase flag and entry DAA score at the recorded virtual observation | Full receipt history, invoice labels, a stable global snapshot across unrelated requests or wallet ownership |
| Consensus-mature owned UTXO | Current owned outpoint plus the applicable maturity/context check | The wallet may use it while locked, reserved by another send or outside the selected transaction policy |
| Wallet-available funds | P1's eligible current UTXOs after its key, reservation, fee and transaction-shape rules | Equality with an explorer's total accepted/unspent amount or a promise that all funds fit one transaction |

Use the same category on both sides of a qualification comparison. For example, compare the node's total current unspent set with an equivalent complete view, and separately compare maturity and wallet reservations. An explorer total including immature rewards can legitimately exceed the wallet's currently available amount. Do not hide that difference by changing the definition of “balance.”

### Selected-chain acceptance can lag current virtual funds semantically

The inspected processor builds current virtual UTXOs from the selected-parent state and merge set. The historical acceptance RPC reports acceptance associated with chain blocks; it is not an implicit dump of every current virtual effect. A newly observed selected-parent transaction can therefore appear in current virtual UTXOs before it is represented in the indexer's closed historical acceptance prefix. The precise adapter contract must be verified on the selected baseline. [UTXO processing][utxo-validation], [virtual processing][virtual-processor], [RPC service][rpc-service]

For the smallest B implementation, keep these authorities explicit:

1. The wallet uses its qualified current-UTXO source for spending decisions; it does not infer spendability from explorer history.
2. The explorer serves accepted history/accounting at its declared processed checkpoint. If it also offers “current UTXOs,” that view must be reconciled with the qualified node authority or explicitly described as the indexed checkpoint view.
3. The service does not silently call an observed-input table a current UTXO set.
4. Qualification closes the relevant historical target, records the actual virtual observation and compares the same target outpoints/category. It does not assume that two matching tip labels make all state identical.

In controlled fixtures, direct further housekeeping rewards to a separate covered test destination, advance enough accepted history to close the target payment/reward cases, and quiesce fixture production while comparing them. This avoids unrelated new rewards changing the tested wallet totals. Record any remaining virtual-tail effects explicitly. No production-wide pause, distributed snapshot service or new consensus finality rule is required.

## 3. Reward construction is a source-to-effect calculation

**Existing owners:** P2-02/P2-03/P2-07, with P1-01 authorization review. **Evidence:** B02/B09/B10/B11/B16; H3/H4/H5.

The inspected implementation has two distinct operations: it computes the reward data of merged blocks from their accepted transactions, and it constructs a coinbase paying those data under the selected DAG rules. The candidate must preserve that separation when compact PQ destinations are introduced. [UTXO processing][utxo-validation], [coinbase builder][coinbase]

### 3.1 Source-to-effect map

| Source fact | Transformation | Result that can be asserted |
|---|---|---|
| Previously validated block coinbase payload | Extract its subsidy and recorded miner destination under the selected payload contract | Reward contribution metadata for that source block; not immediate credit to every payload destination |
| Normal transactions accepted from that source block in the current processing context | Populate prevouts, validate, and sum their actual calculated fees | The fee contribution of accepted transactions in that context, not the sum of every advertised fee in the raw block |
| Eligible blue source block in the reward builder | Add subsidy plus accepted fee contribution when positive | A reward output to that source block's recorded destination |
| Blue source excluded from the DAA set | The inspected eligible-blue loop omits it | No output from that branch; assert absence rather than trying to spend a nonexistent reward |
| Eligible red source block | Contribute subsidy plus accepted fees to the red aggregate | Part of one output to the current merging miner |
| Non-DAA red source block | Contribute fees only in the inspected builder | The selected fees-only branch; no copied subsidy contribution |
| Zero red aggregate | Omit the red output | Exact output count and no fabricated zero-valued allocation |
| Current block's payload | Record current subsidy/miner data for the appropriate later processing | Current payload subsidy is not the sum of current coinbase output values |
| Coinbase transaction accepted into a UTXO context | Create its actual outpoints with processing-context metadata | Spendable ownership exists only for those accepted outputs, subject to maturity and the shared PQ rules |

The blue/red/non-DAA behavior above describes the pinned baseline. Any upstream change is reconciled through D01/D07 before its expected ledger is frozen. The service consumes the resulting acceptance and outpoints; it must not invent an independent reward algorithm for production balances.

The selected-parent coinbase is handled specially in `calculate_utxo_state`; normal transactions are processed separately. Do not generalize “every observed block contains a coinbase” into “every observed coinbase contributes funds.” Likewise, a transaction appearing in two source blocks does not give two fee or payment credits merely because both raw appearances were indexed. The node's selected-context acceptance decides the monetary effect. [UTXO processing][utxo-validation]

### 3.2 Independent expected reward ledger

Extend the existing fixture/evidence record with these logical fields. The reward test author computes the expected values from the published rules and fixture inputs, independently of the production reward builder. The node then supplies the actual values being tested.

| Field group | Required contents | Why it is needed |
|---|---|---|
| Provenance | Fixture revision, selected code/parameter revision, chain/genesis, observation/view identity | Prevents reusing an expected ledger from another profile or rule set |
| Source block | Source block hash, recorded miner destination/script/version, source header DAA score | Identifies who contributed the reward metadata and retains the raw observation separately |
| Acceptance context | Accepting/processing block or explicit virtual context, selected-parent/merge-set relationship, ordering, blue/red/non-DAA classification | Determines the relevant reward and fee branch |
| Fee inputs | Accepted normal transaction IDs for that source/context, independently known input/output values and exact fee sum | Excludes unaccepted/conflicting/duplicate raw appearances from revenue |
| Expected contribution | Subsidy, fees, included/excluded status, expected recipient and amount | Makes each branch auditable without reading a final balance screenshot |
| Resulting reward | Constructed coinbase ID, output index, canonical script/address, exact atomic value | Identifies the actual ownership object; a miner payload alone is insufficient |
| UTXO context | Actual node entry `is_coinbase`, entry DAA score, validation point of view, selected maturity parameter | Distinguishes maturity metadata from raw source/header values |
| Transitions | Expected present/unspent, immature/mature, spent, removed and reaccepted states at named checkpoints | Links reward arithmetic to wallet/network/service recovery |
| Ownership evidence | Non-secret covered-key reference, backup-coverage fixture reference, spend/restore transaction IDs | Reuses P1 storage; does not put a private key or backup into public logs |

Keep the original source contribution rows when several red contributions become one output. The output row has one outpoint, and its contribution rows explain the sum; they are not separate UTXOs or separate database balance credits.

### 3.3 Small arithmetic example, not launch parameters

The following invented atomic values illustrate the test oracle only. They do not select an emission schedule or form an executable chain fixture.

| Source | Branch | Subsidy | Accepted fees | Expected contribution |
|---|---|---:|---:|---|
| Blue A | Eligible blue | 50 | 3 | 53 to A's recorded PQ destination |
| Blue B | Eligible blue | 50 | 0 | 50 to B's recorded PQ destination |
| Red C | Eligible red | 50 | 2 | 52 to the red aggregate |
| Red D | Non-DAA red | 50 | 4 | 4 to the red aggregate |

For this illustrative input, the expected outputs are 53, 50 and a single red aggregate of 56, totaling 159. The current block's separately recorded subsidy can still be 50 in the example. The independent assertions cover source contributions, output count/order where required, destination scripts and the total. A test that only compares total 159 would miss a payout assigned to the wrong miner. A test that expects output total to equal the current payload subsidy would misunderstand the reward construction.

### 3.4 Exact maturity and context

Let `E` be the actual UTXO entry's `block_daa_score`, `M` the selected coinbase-maturity parameter and `Q` the validator's point-of-view DAA score. Within the selected valid arithmetic domain, the inspected predicate permits the maturity check at `Q >= E + M`. This is a necessary maturity condition, not proof that the input is still unspent, owned, properly signed or otherwise valid. [Contextual validator][maturity]

The origin of `E` matters: `UtxoDiff::add_transaction` receives a DAA score from its caller and writes it into newly created UTXO entries. During historical block processing that caller uses the processing block's DAA score; during virtual processing it uses the virtual DAA score. The original containing block's header score is a separate fact. The current indexer reads a raw block header score while queuing UTXO rows, so that value must not become the unreviewed authority for coinbase maturity. [UTXO diff][utxo-diff], [UTXO processing][utxo-validation], [processor][virtual-processor], [indexer][blocks-processor]

Qualification must therefore:

1. Record the raw containing-header score, actual UTXO entry score, selected maturity and actual validation point of view as distinct fields.
2. Check immediately before, at and after the valid boundary, using separate controlled validation contexts or unspent fixture outputs as appropriate. Do not spend one output twice to manufacture the after-boundary case.
3. Cover normal mempool validation against virtual state and block validation against its own context. Matching arithmetic with different `Q` values is not a disagreement.
4. Recheck the actual entry and point of view after reorg/reacceptance. Do not retain a stale maturity result merely because an outpoint has the same canonical ID.
5. Preserve selected consensus arithmetic/score-domain rules. This document does not authorize introducing overflow behavior, changing maturity, or using a shortened development parameter as public-profile evidence.

P2-03 can hand off a real accepted reward and these metadata before P1's final spend/restore implementation is complete. Later spend/restore and physical-miner evidence extend that record. No direct database funding or prerequisite physical ASIC is added to H3.

## 4. Minimal logical data contract in the existing database

**Existing owners:** P3-01/P3-02/P3-04; N supplies acceptance/UTXO semantics. **Evidence:** B03/B12/B13/B14 and the first-A unchanged-core-service matrix.

Use one configured chain per existing database for the first release. Bind the database once to immutable chain/genesis and schema/contract metadata. The conceptual identities below include that chain, but this does not require adding a chain column to every existing table or implementing multi-chain tenancy.

| Logical entity | Identity / uniqueness | Facts and permitted updates | Existing surface |
|---|---|---|---|
| Block observation | Block hash within the bound chain | Header/body provenance, parents, declared transaction list; completeness is distinct from mere row existence | `blocks`, `block_parents` |
| Canonical transaction | UC-13 canonical transaction ID | Consensus-identity-bearing fields, parsed inputs/outputs; accepted context is mutable derived state | `transactions` |
| Transaction appearance | Canonical ID plus block hash; retain position/provenance when the claimed endpoint needs it | Multiple appearances remain observable without duplicating monetary identity | `transaction_blocks` |
| Output | Canonical transaction ID plus output index | Exact amount, actual script version/bytes, canonical address if representable | `tx_outputs` |
| Input | Canonical transaction ID plus input index | Referenced outpoint and canonical input fields; referenced-output resolution may be pending | `tx_inputs` |
| Current acceptance | Canonical ID within a declared processed view | Accepted/not accepted, authoritative accepting context and the relevant score/time metadata | Existing transaction acceptance fields, with a small addition only where necessary |
| Indexed unspent output | Outpoint within the declared accepted view | Present iff accepted creation and no accepted spend; contextual entry metadata is not copied from an arbitrary appearance | Existing `utxos` or an equivalent accepted-state query over existing rows |
| Address receipt/spend observation | Canonical destination, transaction ID and direction, with outpoint detail preserved in base rows | Exact summed effect for that address; acceptance filtering and receipt history are explicit | `address_tx`, output/input joins, existing address mapping |
| Progress / coverage | The bound database's processing state | Raw resume position, applied acceptance cursor, required derived progress, range, readiness and local view revision | Existing `vars` or equivalent metadata; not a job/event platform |

The inspected ORM already provides canonical transaction primary keys, unique output/input pairs, transaction/block relationships, and address/transaction/direction uniqueness. Reuse those keys rather than inventing a new monetary identity. Audit actual deployed schema against the selected model/migrations: a Python model, SQLC schema and an existing database can differ. `create_all` is not evidence that an already-created database has been migrated. [Transaction model][tx-model], [appearance model][tx-block-model], [UTXO/address models][derived-model], [schema][sql-schema], [indexer startup][indexer-main]

### 4.1 Canonical identity and witness provenance

UC-13/P0 defines whether and how canonical ID, full hash and witness bytes differ. The inspected schema has both `transaction_id` and `hash`, while inputs also retain signature bytes. Do not let a single hash column silently change the meaning of a canonical transaction. [Transaction model][tx-model], [schema][sql-schema]

Required behavior:

- Same canonical transaction in another block: add/preserve its appearance, not another output or receipt.
- Same canonical ID with a different valid witness representation permitted by the frozen contract: keep monetary identity unchanged. Preserve which representation was indexed/tested; do not claim ID equality proves byte equality or equivalent signature-validation inputs.
- Conflicting purported immutable canonical fields under one ID: stop that ingestion result and surface a contract/source error; do not overwrite accounting rows to make them fit.
- A transaction endpoint returning only one representative witness must say what it represents. Do not claim a complete archive of every raw appearance unless the chosen storage/source actually supplies it.

For the first release, provenance can use existing raw block evidence, a representative transaction plus its documented source, or a small field on an existing appearance record when that endpoint truly needs it. A new witness-history table or public API is not mandatory. Qualification retains the exact signed bytes/full hash separately from canonical ID where P0 requires that distinction.

### 4.2 One clear owner for each derived value

Raw ingestion owns observations. The acceptance updater owns accepted monetary effects. A mapper may derive address associations, but it cannot turn an observed spend into an accepted spend. API/socket/browser present the declared resulting view; they do not maintain a competing balance ledger.

In the inspected normal loop, `commit_txs` processes observed inputs and clears `self.txs`/`self.txs_input` before `commit_utxos` later tries to use those queues for UTXO deletion. Separately, raw transaction ingestion sets output spending flags before the acceptance processor runs. These concrete boundaries require correction even if a happy-path transaction list is visible. Prefer deriving the affected outpoints from durable input/output/acceptance rows, or retaining one bounded immutable batch until its complete application, rather than depending on a cleared mutable queue. [Block processor][blocks-processor]

Raw replay must also preserve relationships. The inspected block path deletes existing block rows before reinsertion, while transaction/block relationships can have cascading foreign keys. Use idempotent insert/update behavior appropriate to immutable observations, or a transaction proven to preserve all affected relationships; do not erase previously completed associations as a side effect of seeing the same block again. [Block processor][blocks-processor], [appearance model][tx-block-model], [schema][sql-schema]

## 5. Exact accounting rules, including receipts after spending

For one declared view `V`, define these logical predicates from authoritative acceptance, without prescribing new production function names:

- `Created(o,V)`: the transaction creating outpoint `o` is accepted in `V`.
- `Spent(o,V)`: an accepted transaction in `V` references `o` as an input.
- `Unspent(o,V) = Created(o,V) and not Spent(o,V)`.
- `Received(a,V)`: the exact sum of outputs to canonical destination `a` whose creating transactions are accepted in `V`, within the explicitly advertised history range.
- `Balance(a,V)`: the exact sum of unspent outputs to `a` in that same view.

`Received` is historical flow and `Balance` is current stock at the view. They are not interchangeable. Current node UTXO discovery can establish current stock without reconstructing all past flow. A missing historical range makes the total received unknown/partial; it does not authorize inventing zero or claiming the entire invoice journal was recovered.

### 5.1 A small receipt/spend/reorg example

This is a logical test example, using symbolic outpoints and invented amounts rather than real transaction identifiers:

| State | Accepted observations | Receipt total at invoice destination I | Unspent balance at I |
|---|---|---:|---:|
| Initial payment | `pay:0` sends 100 to I | 100 | 100 |
| Owner spends receipt | An accepted spend consumes `pay:0`, sends 70 elsewhere, 28 to a separate covered change destination and pays fee 2 | 100 | 0 |
| Late payment | Distinct `late:0` sends 25 to I | 125 | 25 |
| Spend acceptance removed | The receipt and late payment remain accepted; the spend is no longer accepted | 125 | 125 |
| Spend reaccepted | The same spend becomes accepted again | 125 | 25 |
| Late receipt removed | `late:0` is no longer accepted while the spend remains accepted | 100 | 0 |

Duplicate notifications about `late:0` never add another 25. A second real outpoint of value 25 does. Spending the receipt must not make the invoice unpaid, and replaying the spend must not debit twice. P4 owns business-request labels; this public monetary model does not store invoice/customer identifiers.

### 5.2 Recompute affected effects from accepted facts

The smallest safe first implementation can use accepted-state joins for balance/history, or maintain the existing materialized `utxos`/address tables. If materialized tables are kept for query cost, rebuild the affected outpoint/address effects from canonical accepted facts inside the application unit. Do not rely on a chain of unchecked `balance += amount` notifications.

For each changed transaction, affected outpoints include its outputs and every referenced input outpoint. For a removed accepted spend, restore an input only when its creating transaction is still accepted and no other accepted spend consumes it in the resulting view. For a removed creation, remove its derived current ownership even if an old raw output row remains. For the same transaction removed from one accepting context and added in another, apply the final accepted context once; retain appearance history separately.

Whether an input's owner/address is known depends on its referenced output. If that predecessor is outside available history, report the limitation or obtain it from the supported source. An unresolved input owner is not an input value of zero and does not justify a guessed fee. A full accounting claim requires the required predecessor data or an explicitly qualified authoritative current-UTXO alternative.

### 5.3 Script bytes and address strings

The B contract needs actual output/script version and bytes, the selected suite/class interpretation, and a canonical address where supported. Keep these distinct from a human-readable class label. The inspected API sets `UTXOEntryDTO.ScriptPublicKey` from `u.ScriptType`; that assignment cannot serve a contract that promises the actual script. Correct the representation or explicitly narrow/rename the field before B release, then keep that released representation stable for A. [Address DTO][address-dto]

Apply the same codec to all address-taking endpoints, including balance, bulk balance, UTXO and history. A regex or `qaspa`→`kaspa` prefix rewrite is not chain validation or Bech32m decoding. Parse canonical destination identity once, validate it against the trusted profile, and use its canonical representation for lookup. Do not treat aliases or different case/padding interpretations as distinct monetary accounts. The exact accepted textual forms remain P0's decision. [Address use case][get-balance], [bulk balances][bulk-balances]

## 6. Smallest consistent persistence and cursor unit

**Existing owners:** P3-02/P3-04. **Evidence:** B13/B14; R11/R12. Use the existing database/session facilities and one acceptance updater.

### 6.1 Keep three kinds of progress distinct

| Progress | What it certifies | What it cannot certify |
|---|---|---|
| Raw ingestion resume | The declared returned block/transaction observations before this resume position are durably represented to the promised completeness level | Accepted effects, resolved input owners or a current balance |
| Applied acceptance cursor | Every removal/addition included in the committed accepted prefix has its required durable monetary effects | That every raw observed block is accepted or the current virtual tail has been indexed |
| Required derived-view coverage | The requested address/history/balance representation has all dependencies through its advertised accepted view | Completeness outside the range or of a different view |

These may be fields in one small existing metadata record. They need not be three new services or three schemas. Do not compare unrelated cursors numerically or take a minimum DAA score and call it complete: DAG block enumeration, acceptance path and mapper row counters have different meanings.

A local monotonically changing view revision can identify a committed accounting view for API/socket invalidation. It is a database presentation token, not a new consensus score, chain ID, confirmation count or protocol activation. Select its storage/overflow behavior as an ordinary implementation detail and keep the wire meaning explicit.

### 6.2 Raw writes may precede acceptance

Persist a complete canonical transaction's inputs/outputs together where practical. A block row may precede other raw dependencies during a bounded batch, but its existence cannot certify body/transaction completeness. Derive completeness from the returned transaction list and successfully persisted dependencies, or use the smallest explicit completion marker in the existing records.

A missing input predecessor remains unresolved. The input/address mapper must either stop its complete-prefix counter at that dependency or retain an explicit bounded revisit obligation that prevents the affected view from becoming ready. Rechecking only future row IDs is insufficient if the unresolved input's ID was already passed. Do not introduce a generic job queue: an existing missing-reference query/reconciliation pass is sufficient when its range and readiness effect are explicit. [Address mapper][address-mapper]

Flush the last raw sub-batch on a selected idle deadline and graceful shutdown. A crash need not execute graceful flushing; replay from the last durable raw position must still reconstruct it. The timer is separate from acceptance: flushing raw rows does not make their transactions accepted.

### 6.3 Recommended default: one accepted delta application transaction

The smallest default is one SQL transaction for a bounded, fully prepared accepted unit. The conceptual unit contains:

- expected current applied cursor and local view revision;
- checked chain/profile and endpoint-session identity;
- the authoritative removed accepting-block contexts;
- a complete prefix of added accepting contexts and their accepted canonical transaction IDs;
- all raw/predecessor facts needed for the effects being published;
- the proved next resume point, resulting coverage and affected outpoint/address set.

Its preparation and commit order is:

1. **Single updater:** acquire the existing local updater exclusion and read the durable acceptance state. Do not launch overlapping mutations against a shared response buffer. A process-local lock does not cover a second indexer writing the same chain/profile DB, so step 5 also takes a database-level exclusion before its recheck. Use an existing transaction-scoped advisory lock or lock the canonical cursor row; a row-lock design must also establish that row safely at first startup, since selecting a missing row does not lock a future updater. A second writer may be refused rather than supported concurrently; no HA or zero-downtime deployment mechanism is required.
2. **Fetch:** query the selected RPC from that cursor outside the SQL transaction. Validate its actual response contract, identity/session and bounded resource conditions. Raw ingestion may run concurrently only if it does not mutate accepted monetary state. The inspected code violates this (§1, §4.2): raw ingestion sets output spending flags, and the block path deletes and reinserts rows with cascading keys. Before concurrency is allowed, move authoritative spending/acceptance transitions into this accepted-delta transaction and make raw re-ingestion preserve accepted metadata and referenced rows. Inserting a new unaccepted raw record may initialize its state; replay must not reset an existing accepted/spent record.
3. **Prepare:** fetch/persist missing raw dependencies and resolve the complete added prefix. Use the selected source's chain path; do not derive acceptance from raw block timestamps or blue color. Stop at the first dependency that prevents a complete accepted unit.
4. **Choose resume:** use the last fully applied added context, or a proved common-ancestor resume point for a removal-only transition. Establish that point from the selected RPC/path semantics and validated parent data. If it cannot be established with available data, remain unready and obtain a supported recovery source; never guess the latest raw block as the new cursor.
5. **Begin SQL transaction:** take the database-level updater exclusion from step 1, then recheck the expected durable cursor/view revision and that the complete immutable raw prerequisites prepared in step 3 still match this unit. A changed cursor or missing/mismatched prerequisite rolls back this attempt and requires reconciliation. Loss or refusal of the exclusion cannot permit money/progress writes; hold it through commit or rollback.
6. **Apply acceptance:** remove old accepted contexts and apply the complete added prefix. A transaction moving between accepting contexts has one resulting accepted identity. Update the necessary acceptance metadata, including the proper DAA context where the declared view needs it.
7. **Apply derived effects:** reconcile affected created/spent outpoints and address accounting from the resulting accepted facts, or use queries that join those accepted facts directly. Any redundant `is_accepted`/`is_spent` representation used by readers must agree at this boundary.
8. **Advance progress in that transaction:** write the next cursor, coverage and local view revision only after all required effects are durable in the same unit. Commit once.
9. **Notify after commit:** emit/coalesce an existing socket refresh hint referencing the committed view. If notification is lost, API refresh/reconnect repairs the client. Notification delivery is not part of the money transaction and needs no durable event bus.

For an empty unchanged delta, update liveness/freshness observations without manufacturing monetary work. For a removal-only delta, repeat/restart safety and the next-cursor meaning must be explicitly tested. A cursor referring to a former branch is not itself evidence of current view completeness.

The node RPC's inspected batch limit bounds added work, not necessarily the removed-block list. A service-side bound must therefore cover removal data, predecessor resolution and SQL mutation cost as well. Never truncate a valid removal list and call the resulting balance complete. [RPC service][rpc-service]

### 6.4 A bounded large-recovery path, not a second processing framework

Measure and select a maximum normal application unit before qualification. If a valid delta cannot be safely applied within that deployment's memory/transaction deadline, refuse the affected current-readiness claim before partially publishing it. Preserve the prior durable state, report the concrete required recovery range, and use the documented maintenance path.

The maintenance path uses existing database backups/checkpoints and bounded replay from an available source. Select a checkpoint on a proved usable ancestry/range, restore to a separate recovery copy when needed, replay complete units, and publish readiness only after comparison with the required node/view. If a larger measured deployment configuration is the supported solution, state that resource requirement explicitly. If no suitable history or backup exists, report the missing recovery prerequisite; do not invent progress or silently wipe/reindex the live DB.

The first implementation does not need a generic resumable-work engine or an event-sourced ledger to cover every size. A more elaborate incremental mutation scheme is justified only if measured required workloads cannot use the above existing mechanisms. It must then name its durable pending state and crash proof; “split a reorg into chunks” alone is not a recovery algorithm.

### 6.5 Crash cuts and expected durable state

| Interruption | Permitted state after reopening | Required next action |
|---|---|---|
| Some raw rows committed; accepted application not begun | Raw observations may be ahead; accepted cursor/effects remain the previous coherent view | Complete missing raw dependencies and replay idempotently |
| Source response obtained but endpoint/session changes | No unverified new accepted state | Recheck identity/range and refetch/reconcile from the durable cursor |
| During the recommended SQL application transaction | Previous complete committed state after rollback, or the new complete state if commit succeeded | Reopen metadata and reconcile; never infer outcome from a missing client acknowledgement |
| Commit succeeds; process dies before socket notification | New effects/cursor are durable; some clients still show the prior view | API refresh/reconnect reads the committed revision |
| Cursor storage fails | Accepted application cannot be acknowledged as committed without its matching progress | Roll back the unit; retain the original cursor and retry |
| Mapper cannot resolve an earlier input | Canonical observations may exist; affected address/fee/history view is incomplete | Resolve/revisit that dependency before advancing its completeness claim |
| Normal application budget is exceeded before commit | Prior state remains available as explicitly stale/historical data | Execute the bounded maintenance/recovery route; wallet direct-node funds are not rewritten |

The legacy code's separate commits may be reused only after a concrete equivalent recovery proof. A fresh implementation should prefer the one-transaction rule above because it removes several ambiguity states instead of adding more machinery.

## 7. Initial history, live cutover, pruning and failover

### 7.1 First-start contract

Select one advertised history promise before starting an empty database:

| Promise | Required source/baseline | Result if prerequisites are missing |
|---|---|---|
| Full public history from this genesis | Source can serve the genesis/start boundary, required block bodies/acceptance and referenced outputs | Full-history readiness remains false; a recent-tip bootstrap cannot substitute |
| History from a declared checkpoint | Start checkpoint identity, inclusive/exclusive query semantics and retained range are explicit | Earlier receipts/fees/history remain unknown, not zero |
| Current funds from a qualified UTXO source | Expected chain, required UTXO index/capabilities, complete requested-destination response and recorded current observation | Current-funds query is unavailable/incomplete if the source cannot answer; full receipt history is a separate promise |

A partial history index cannot derive all current balances simply by summing outputs seen after its start. Older unspent outputs may exist. The minimal path is to keep that index's scope explicit and use the wallet's qualified node UTXO route for current funds. Do not invent a mandatory UTXO-snapshot importer or a second indexer merely to avoid saying that a partial historical view is partial.

Record the exact starting object, whether the selected enumeration RPC includes it, and how genesis/no-output metadata is represented. The first accepted context and first block body are not automatically the same starting boundary. Test the first and last fixture transactions explicitly; a nonempty table does not prove either endpoint is included.

### 7.2 Backfill/live cutover procedure

1. Validate database chain/schema and source identity/capabilities. Determine whether the requested historical range is actually available before advertising that range.
2. Capture a target chain/acceptance reference for this pass. It is a coverage target, not a promise that the live DAG stops changing.
3. Enumerate raw data in bounded pages through the existing processor. Retain completed raw progress and unresolved-reference state. Canonical observations may be ahead of accepted accounting.
4. Process authoritative acceptance from the last durable accepted cursor using complete units from §6. Do not jump to the captured target merely because the raw ingestion loop observed it.
5. While backfill proceeds, coalesce live notifications as hints to continue polling. A volatile notification cannot be the sole record of a payment or reorg; restart queries the canonical source from the durable cursor.
6. If live acceptance changes during the pass, reconcile the resulting path from the persisted point. Validate dependencies for new contexts and reverse removed effects. A target that left the current chain cannot remain the claimed current endpoint simply because it was once reached.
7. Close the target only when raw prerequisites, acceptance and the requested derived views cover it. Then recheck current source position and record measured lag. If live state keeps moving, report the latest complete checkpoint with lag rather than waiting indefinitely for exact equality.
8. Switch from initial catch-up pacing to ordinary polling using the same cursor/application rule. Overlapping replay is safe through canonical keys and the durable unit; no separate live writer is needed.

This design permits raw backfill and acceptance preparation to overlap but gives accepted monetary mutation one writer. It prevents an older response from overwriting a newer accepted view or a task clearing a shared response while another task still consumes it. If the current worker structure cannot enforce that order, simplify the existing worker lifecycle before adding concurrency.

### 7.3 Endpoint changes are a new source check

Keep the expected chain/profile in trusted configuration, separately from the endpoint's advertised fields. On reconnect, failover or operator URL change, check immutable identity, required RPC behavior, UTXO capability and the needed resume/history range before using the response for readiness. Server version, P2P instance ID and `isSynced` are useful diagnostics, not substitutes. The inspected Python multi-client selects using synchronized/UTXO-indexed flags; add the small explicit checks to that existing route. [Multi-client][multi-client], [client ping][node-client]

Matching identity does not authenticate or prove the truth of an RPC endpoint's reported funds, acceptance or history. The qualified own-node/approved-source and transport model remains an explicit assumption, as defined in [protocol authority §3.1](PROTOCOL_BOUNDARIES.md#31-different-sources-of-authority); these checks do not implement a trustless light client.

| Replacement source | Permitted continuation | Prohibited shortcut |
|---|---|---|
| Wrong immutable chain | Refuse affected queries/jobs; preserve the local DB and expected profile | Adopt the new identity because its display name or prefix is familiar |
| Same chain, current and sufficient history | Continue from the durable cursor after verifying response semantics | Reset a valid populated index merely because an endpoint changed |
| Same chain, lagging | Wait/catch up within the selected deadline or expose stale readiness | Move the durable complete view backwards to the replacement's tip without reconciliation |
| Same chain, pruned before required cursor | Use a configured archive/checkpoint recovery route or report unavailable history | Start at a recent virtual parent and keep the old full-history claim |
| Current UTXOs available, old receipts unavailable | Permit the qualified current-funds capability and label history limits | Report a complete historical receipt total from current UTXOs |
| Transitioning IBD or required index disabled | Return a typed unavailable capability state | Treat empty/error output as a complete zero balance |

The inspected node RPC explicitly refuses UTXO queries without its UTXO index and during transitional IBD. Preserve those errors through adapters and UI instead of flattening them into an empty list. The address-UTXO response also does not promise request-address order: match entries to their returned script/address and outpoint, not by zipping lists. [RPC service][rpc-service]

### 7.4 Bounded recovery and cancellation

Each pass has an explicit work/page budget, deadline, cancellation point and durable resume position. On cancellation, stop launching new fetches, finish or roll back the current small SQL unit, retain the last verified metadata and return a resumable incomplete state. Do not delete owned wallet keys, mark all absent results spent, or advance completeness because the user closed a progress window.

If a source fails midway through a multi-address scan, only completed queries have evidence. Preserve prior verified outpoints and identify the unresolved range/destination batches; reconcile before asserting current completeness. A retry can repeat a completed batch safely through outpoint identity. A source change restarts the identity/range check, not the wallet's ownership model.

For a populated complete index whose cursor is still serviceable, an archive outage need not destroy existing history or block normal tail processing. For a clean restore needing that archive, the same outage is a real missing prerequisite. Readiness is determined by the requested capability and retained data, not a global rule that every archive must always be online.

## 8. SQL, typed fields and exact external values

**Existing owners:** P3-01/P3-04 with P0's numeric/byte contract. **Evidence:** B03/B05/B13/B14/B15.

### 8.1 Resolve ranges from valid protocol values

The inspected SQL/ORM representations include signed `BIGINT` amounts/scores and `SMALLINT` versions, while node/RPC types include unsigned fields. Do not assume either every protocol value needs full `u64`, or that an observed small value proves a signed column is sufficient. Freeze the valid range of each field, including accepted consensus limits, then choose exact storage. [Transaction model][tx-model], [schema][sql-schema], [RPC transaction types][rpc-tx]

| Field/category | Required range decision | Smallest suitable treatment |
|---|---|---|
| Individual atomic output/fee | Valid protocol minimum/maximum, with checked fee arithmetic | Keep signed `BIGINT` only if the valid range provably fits; otherwise use an exact sufficient representation such as constrained `NUMERIC(20,0)` for full unsigned 64-bit values |
| Current unspent total | Bound by the selected valid supply/accounting model, counted once per outpoint | Exact aggregate; range-check any cast instead of wrapping a negative/out-of-range result into `uint64` |
| Cumulative received/fees/turnover | Repeated transfers can make cumulative flow exceed current circulating stock | Use an adequately wide exact aggregate; a current-supply bound does not justify narrowing historical totals |
| DAA/blue scores, sequence, lock time and other counters | Exact admitted field range and wire units | Test maximum supported values; signed storage cannot silently truncate the allowed unsigned domain |
| Output/input indices and script/transaction versions | Actual supported consensus count/version bounds | Preserve admitted values; `INT`/`SMALLINT` width is an implementation choice, not permission to wrap or redefine version semantics |
| Nonce / work quantities | Existing exact representation versus display-only approximations | Keep consensus/identity data exact; approximate chart metrics cannot feed monetary or validation decisions |
| Timestamps | Selected unit/range and UTC interpretation | Preserve the integer/time value; local formatting is presentation only |

For script/transaction versions, a wire `u16` type does not imply that every value 0–65,535 is admitted by the selected protocol. Signed SQL `SMALLINT` can preserve nonnegative versions only through 32,767. Keep it only if every version the supported index/API contract must preserve fits that range; if an admitted version or explicitly supported raw observation can exceed it, use a sufficient exact column/generated type such as `INTEGER` with the applicable range constraint. Reject unsupported or out-of-range values explicitly at the declared boundary; never reinterpret 32,768–65,535 as negative versions or silently wrap a cast. The planned B03/B13/B14 cases classify the allowed identifiers and relevant 32,767/32,768/65,535 boundaries as exact round trips or explicit rejection according to the frozen contract. This is a conditional schema decision, not a requirement to support every `u16` value or migrate all version columns.

`NUMERIC(20,0)` is an example of a storage capacity, not a selected monetary supply. For a full unsigned 64-bit field it still needs the declared nonnegative/upper-bound validation. If the frozen valid monetary range fits existing signed columns, retain them and document the proof; no speculative whole-schema widening is required.

The existing address queries use `SUM(... )::bigint`; the Go repository converts results to `uint64` and the DTO serializes amounts as JSON numbers. Review the entire route together. Removing one cast while leaving a lossy consumer does not close the contract. [Queries][address-queries], [repository][address-repository], [DTO][address-dto]

### 8.2 Minimal wire rule

Select one canonical exact external representation for monetary integers, normally decimal integer strings where JavaScript participates. Specify whether zero is `"0"`, leading zeros are rejected/canonicalized, negative values are forbidden, and exponent/fraction syntax is unsupported. These are examples of rules to freeze in the common contract, not authorization to invent a second amount parser per service.

Rust/Go/Python parse and range-check into the selected exact type; SQL preserves the same value; the browser retains an exact representation until formatting. A displayed localized string must not be parsed back into an authorized send amount. Cover values around the browser's exact-integer boundary, signed SQL boundary and each field's permitted maximum when valid for that field. Invalid values must fail explicitly, never round/clamp into a different payment.

For a list response, amount values, totals and view metadata come from one coherent database read. A single query or an ordinary consistent SQL read transaction is sufficient. If the selected adapter instead checks a view revision before/after reading, bound retries and return a stale/retry result when the view moves; do not claim a cross-query snapshot that was never established.

### 8.3 Schema reconciliation before migration design

Compare the chosen ORM definitions, SQLC schema/generated types, migration files and an actual test database. The inspected definitions already differ in some representation choices, including SQL enum versus string script types and acceptance-time fields. Choose the supported release schema first; do not build an automatic migration from every historical development variant. [Models][tx-model], [derived models][derived-model], [schema][sql-schema]

For each necessary change, list the old supported representation, new representation, exact conversion/range checks, affected reader/writer and recovery path. A fresh B database may use the resolved schema directly. A supported populated upgrade requires a small tested migration. First A's unchanged public data does not create a new migration requirement.

Keep only indexes justified by the actual first-release queries and existing uniqueness requirements: canonical/outpoint lookup, accepted-context lookup, address/outpoint retrieval and stable history order. Use measured query plans on the declared data sizes before adding more indexes. An index that speeds raw observations does not correct missing acceptance filters.

## 9. Query budgets and readiness by capability

**Existing owners:** P2-04/P2-08, P3-01/P3-03/P3-05; W owns wallet scan behavior. **Evidence:** B06/B08/B12/B13/B14.

### 9.1 Count limits are not complete resource limits

The inspected API limits bulk balance input to 100 addresses, caps a UTXO page at 500 and an address-history page at 100. These are inherited code values, not automatically approved Qaspa capacity promises. They differ from the node's address-UTXO RPC, whose inspected path returns the available entries for requested scripts without promising the same pagination/order contract. [Bulk balances][bulk-balances], [UTXO use case][get-utxos], [history use case][get-transactions], [RPC service][rpc-service]

For the first candidate, reuse existing bounds where they fit the frozen codec and measured workload. Record actual selected values, source configuration, measured host and deadline before qualification. Resolve each budget below without creating a new generic scheduler:

| Budget | What must be bounded/measured | Failure behavior |
|---|---|---|
| Address request | Number of canonical destinations and total request bytes; parsing before database work | Explicit invalid/too-large request, no silent dropped destinations |
| Response | Returned rows/outpoints and serialized bytes, independently of address count | Supported pagination/streaming behavior or explicit incomplete/resource-limit error; never silent truncation |
| Client scan | Outstanding batches, retained responses and reconciliation work | Bounded concurrency and resumable progress; cancellation does not erase ownership |
| Database query | Query duration, rows scanned, sort/aggregate cost, connection occupancy | Deadline with a typed unavailable/retry outcome, not zero |
| Raw/accepted ingestion | Page bytes, pending dependencies, accepted application size and idle-flush deadline | Backpressure or explicit recovery state without advancing false progress |
| Node verification/relay | Actual signature work, transaction shape, mass and admission behavior | Selected class/policy result, with ordinary valid traffic recovering within the measured bound |
| Bridge | Connections, per-message/queued bytes, retained jobs, work lifetime and node-call deadlines | Bounded rejection/disconnect/stale result; no default payout or identity fallback |
| Browser/socket | Payload size, pending refresh work and reconnect deadline | Coalesced refresh from authoritative API; retained stale indicator when recovery cannot finish |

A single reused payout address can contain many reward outputs. Therefore “one address” is not a small-response guarantee. A large covered key inventory with mostly unpaid keys exercises a different cost from one address with many UTXOs. Test both, using controlled funds and finite workloads.

### 9.2 Small and large wallet-query cases

| Controlled case | Required assertion |
|---|---|
| One covered receive/payout address | Correct exact outpoints and amounts, including immature/mature distinction |
| One address with enough UTXOs to require the supported pagination/response boundary | No loss/duplication across the boundary; explicit result if the selected RPC cannot serve that size within its qualified contract |
| Many retained unpaid addresses | Successful complete requests establish their zero current UTXOs without treating the whole wallet complete before all batches finish |
| Inventory larger than one request cap | Deterministic partitioning, bounded concurrency, progress by requested destination set and safe restart/retry |
| Duplicated destination in the caller's list | One ownership set per canonical destination/outpoint; response ordering/duplicate-input behavior is documented |
| Receipt or reorg during a multi-batch scan | Final reconciliation closes the declared observation; absence from an earlier batch does not permanently hide a later receipt |
| Failure after some batches complete | Completed results retained as observed; incomplete batches visible; no full-zero or full-completeness claim |
| Cancel then resume | No key retirement/deletion caused by cancellation; repeat batches idempotently and close completeness only after supported reconciliation |

For UTXO responses that legitimately omit addresses with no outputs, a successful complete query can establish zero for the requested address set at that query's observation. It cannot establish zero for unqueried/failed batches or full historical receipts. The current API's “fill missing address with zero” behavior is only sound after identity, scope and completeness of its underlying view are established. [Address repository][address-repository]

Do not derive a global atomic wallet snapshot by concatenating unrelated RPC pages. Use the selected RPC's actual notification/snapshot ordering and a bounded final reconciliation, as P1-06 requires. If the view keeps changing or the provider cannot supply the required range, return the latest verified progress and an actionable incomplete result. Do not query a broad global script-version index as an undeclared privacy/recovery substitute for known-destination scanning.

### 9.3 Stable page and view semantics

The inspected queries order UTXOs by amount and history by DAA score without a unique tie-breaker. Resolve deterministic total order in the existing queries, for example by adding canonical transaction ID/output index where appropriate. Select a cursor/view policy: preserve a coherent read view when supported, or invalidate/refetch pages when the accepted view changes. An offset alone does not freeze a changing list. [Address queries][address-queries]

Totals and page contents must share the advertised view. A total from one SQL read followed by a page from another moving view may be useful as an approximate UI hint, but cannot be labeled an exact snapshot. Prefer the existing database's ordinary consistent read or a bounded view-revision check; no persistent snapshot service is needed.

### 9.4 Capability readiness matrix

These are logical states to expose through existing status/query responses. They do not require a new status subsystem or a separate endpoint per row.

| Situation | Historical explorer | Current wallet funds / send | Mining jobs | Required presentation |
|---|---|---|---|---|
| Expected chain mismatch | Refuse data as the requested chain; retained old data stays separate | No signing/submission against the mismatched connection | No new jobs for that profile | Wrong-chain error with expected versus observed public identity |
| Node in transitional IBD or required UTXO index unavailable | Retained verified history may be shown at its old checkpoint | Current discovery unavailable; key/backup preparation can continue | Only the qualified mining-readiness policy permits work; no synced assumption | Explicit capability missing/initializing, never empty-success balance |
| Raw ingestion ahead of acceptance | Raw block observations may be visible as observations | Direct-node wallet continues independently; indexed money views keep their declared checkpoint | Independent qualified node/bridge path continues | Accepted-state lag separate from raw progress |
| Acceptance ready, required address mapping incomplete | Transaction view may be ready; affected address/history view is incomplete | Direct-node path remains independent; unresolved indexed balance is not authoritative | Unaffected | Name the incomplete view, not a global false zero |
| Full historical DB retained, archive unavailable, tail cursor still usable | Existing range and live tail may remain qualified | Qualified current UTXO route may remain available | Unaffected if node/template path is healthy | Archive-dependent clean restore is unavailable; retained history is not erased |
| Current UTXOs available, historical range missing | Partial history only | Current-funds recovery can be complete under its separate source contract | Independent | State both guarantees separately |
| Socket disconnected, API/database view healthy | Existing API refresh remains usable | Wallet's own discovery path determines its status | Independent | No live-notification claim; stale/reconnect indicator until refreshed |
| Database acceptance update failed | Last complete checkpoint may be shown as stale/historical | Direct-node wallet remains separate; service cannot authorize current indexed money | Independent | Error/recovery state and last verified view |
| Real reward present but immature | Exact reward/acceptance visible | Total ownership includes reward; available spend excludes it until the actual predicate passes | New mining can continue | Distinct owned/immature/available quantities |

Readiness checks include actual application RPC behavior and trusted expected identity, not just TCP connection or a cached flag. A broad health result is only as strong as its declared dependencies. PR #20's improved connection/database check is retained as one input, then supplemented with identity and per-view coverage before claiming B money readiness. [PR #20 readiness][pr20-health]

Logs/evidence report public fixture identifiers, counts, view positions, errors and selected budgets. Do not publish private invoice-to-owner mappings, secret backup material or a wallet's full watch set merely to explain progress. Address-query grouping and endpoint metadata have the privacy limits already stated in P1/P4.

## 10. Miner job, payout and accepted-reward handoffs

**Existing owners:** P2-03/P2-05/P2-06/P2-07 with P1-04. **Evidence:** B02/B09/B10/B11; H2/H3/H4/H6.

The bridge already requests templates using a parsed payout address, stores a block/pre-PoW hash per job and submits resulting blocks through node RPC. Extend those existing boundaries. No new PoW, pool wallet, payout service or durable queue for every share is needed. [Bridge node adapter][bridge-api], [job state][mining-state], [share handler][share-handler]

### 10.1 Inputs and outputs at each boundary

| Boundary | Required input | Concrete output / assertion |
|---|---|---|
| W → N payout preparation | Existing P1 covered key, canonical destination and expected profile | Non-secret destination/script and coverage reference; the bridge does not receive a private key or independently attest the user's backup |
| Operator → bridge | Expected immutable node/chain, explicit payout, chosen device mode and bounded configuration | Validated configuration; failed parsing/identity does not fall back to a default destination |
| Bridge → node template | Parsed B destination and permitted miner data on a checked connection | Template whose current miner-data destination is the intended script and whose bytes satisfy the actual payload rules |
| Template → device job | Exact template/block identity, selected PoW/header/pre-PoW representation, target and mode | Job bound to the original template and configuration; valid worker/username transport without address truncation |
| Device submission → bridge | Authorized session, exact retained job identity and permitted work fields | Original template reconstructed with only permitted work changes; invalid/stale identity is rejected |
| Bridge → node submission | Exact candidate block bytes/hash and original checked profile | Node result or explicit unknown response; duplicate/retry stays attached to that block identity |
| Node → reward ledger | Actual block and later accepted reward construction/context | Real outpoint/script/value owned by the intended covered key, then actual maturity and spend |
| N → S evidence | The same block/reward/spend IDs and observation points | Explorer/accounting checks reuse the reward fixture instead of interpreting share counters as money |

The template may legitimately pay blue rewards to earlier miners. Validate the requested **current miner-data destination**, the node's reward construction and later actual payout; do not rewrite every coinbase output to the current configured address. The common compact script must pass both its specific miner-script limit and the total coinbase payload rules. Current proposal byte counts remain candidates until P0 freezes the actual layout. [Coinbase builder][coinbase]

### 10.2 Minimal job binding in existing state

For each retained job, the implementation must be able to establish its full job identifier, session/configuration generation, checked chain/node binding, template/block identity, payout script, device mode and permitted target/work interpretation. Some facts may already be carried by the stored block or session; duplicate only what cannot otherwise be validated safely.

Lookup must verify the requested identifier belongs to the retained job, not merely that a bounded cache slot contains some job. The current `MiningState` lookup does not establish that full equality, so make that correction before treating a stale-work result as qualified. This is an existing job-lifecycle fix, not a new job registry. [Mining state][mining-state]

On payout/profile/endpoint or incompatible device-mode changes, invalidate affected old work before issuing new jobs. After reconnect, recheck the expected immutable identity; do not reinterpret an old job under newly selected defaults. A same-chain stale template follows the selected normal stale-work policy, while a wrong-chain or wrong-configuration job cannot become current through relabeling.

Invalidating local jobs cannot recall work already submitted to the network. Retain the old covered payout key and recognize any real later-accepted reward to it. A configuration change does not authorize deleting old ownership or relabeling an earlier block's payout as the new destination.

The numeric target conversion, header fields, byte order, nonce/extranonce handling and timestamp rules are qualified against node-validated work for the selected device mode. Source support for a format is not physical-device evidence. Inspect the exact selected adapter and preserve the chosen PoW; privacy introduces no new work header.

### 10.3 Separate acknowledgements from money

| Observation | Safe claim | Remaining check |
|---|---|---|
| Device authenticated/connected | Protocol connection works | Correct job, work, accepted block and reward |
| Bridge accepted a share | That share satisfied the bridge's selected criteria | Node block acceptance and actual reward |
| Submission response lost | Original candidate block status is unknown | Reconcile by original block identity; never invent a second reward claim |
| Node knows/accepts the submitted block | That concrete block passed the reported node processing boundary | Correct selected-context reward allocation and UTXO acceptance |
| Reward outpoint exists | The intended script controls a real accepted output | Actual maturity and genuine wallet spend |
| PQ wallet spends mature reward | Concrete end-to-end reward path works on that profile/artifact set | Restore, network/service checks and any other public-profile gates |

Keep block-attempt diagnostics sufficient to identify the original candidate and reconcile a lost acknowledgement. Do not write a durable ledger for every share merely to obtain this evidence. After a bridge crash, the wallet/node accepted ledger remains the money authority; lost bridge counters cannot create or erase funds. If an attempt's detailed journal is unavailable, report that operational uncertainty and discover actual rewards through the covered destination.

### 10.4 Software and physical joins

The early software path gives H3: accepted compact reward outpoints, exact context/maturity metadata and non-secret ownership references. This lets W finish genuine send/change/restore while N develops device formatting and S develops accounting. It does not wait for ASIC access or a final public launch decision.

The physical-device join then uses the exact candidate node/bridge/wallet artifacts, recorded model/firmware/mode and controlled profile. Trace job → original submitted block → node accepted state → actual reward outpoint → maturity → wallet spend, and link the same records into service checks. Repeat the relevant restart/reconnect/configuration checks. A connected device or accepted share is insufficient, and absence of hardware leaves that specific qualification open without blocking software preparation.

A deliberately configured covered mining address may receive many rewards; no key allocation/backup per block is required. Fresh payout creation and explicit payout changes still use P1's covered-key boundary. Reuse is publicly linkable and does not acquire an A unlinkability claim.

## 11. Candidate promotion, consistent restore and first A

**Existing owners:** P2-09/P3-04/P3-06–P3-09. **Evidence:** B15/B16, A10 and the unchanged-B component matrix; H6/H7.

### 11.1 Candidate artifacts are qualified before publication

The candidate manifest binds exact binary/container hashes, source/toolchain/lockfiles/build features, chain/profile/parameter and corpus revisions, database/wallet compatibility, fixture provenance and actual scenario results. Hardware and service qualification use those candidate artifacts before they are published. Publication records release references for the **same qualified set**; a materially changed artifact/configuration returns to affected checks.

Keep the actual released B artifacts and representative populated data/backup fixtures for A. Rebuilding an old source branch with a new dependency set is not proof that the released binary accepted A transactions. The unchanged B node/relay and core-service run remains separate from any optional A UI/service presentation update.

### 11.2 What a service recovery copy must contain

Use the existing database's consistent backup facilities and record, with the copy:

- immutable chain/genesis, schema/contract and producing artifact identity;
- raw/accepted/derived progress and declared coverage from that same consistent database state;
- the configured source capabilities/ranges needed to resume;
- any selected maintenance/recovery limits and supported reader/writer versions.

A dump of data plus an unrelated later cursor is not a consistent backup. Restore to a separate instance, verify metadata before writes, resume against the expected chain and compare known accepted/outpoint/address results at a declared observation. If a history source has since pruned past the required resume point, report that dependency and use the supported recovery route; do not silently start at the tip.

Service backups contain public chain state and operator configuration. User wallet keys/backups remain P1/P4-owned; the service does not collect them to claim recoverability. Public history can reconstruct only data actually available from the declared source, never missing private keys or off-chain invoice/send intent journals.

### 11.3 Rollback is constrained by data and chain semantics

Before the durable public chain exists, explicitly identified disposable candidates can be regenerated under their recorded reset policy, invalidating affected evidence. Once public B history/funds exist, preserve chain identity, valid UTXOs and the accepted authorization semantics. Stopping one local component does not stop an open PoW network.

For a service regression, revert only to a compatible reader/writer or restore a consistent supported copy and replay the available range. For wallet/A regressions, use P1/P4 recovery that preserves all issued keys and pending records; an old B backup may omit later A keys. For an incompatible future consensus activation, a separately scoped activation/recovery design is needed. First A does not use that route.

Current funds, historical receipts, private metadata and operational counters have different recovery sources. The incident report identifies which capability is affected and which remains verified; it cannot call every disconnected component a loss of funds or claim a reset repairs durable monetary history.

### 11.4 First A adds no new public accounting semantics

An A invoice payment produces an ordinary B outpoint. Its amount, script, identity, maturity if applicable, acceptance, spend and reorg behavior use this same model. Existing released B indexer/API/socket components must parse and account for it without public invoice metadata or an “A chain” switch.

Keep the B data and artifacts populated before the test. Upgrade only the components that implement optional invoice behavior; verify old B payment/reward spends, A receive/spend, late payments, restore, reorg and unchanged-core-service accounting. If some unrelated historical service bug requires recovery, document its concrete semantic reason and scope; do not turn it into a mandatory invoice reindex or token conversion.

## 12. Exact implementation closures

These contracts refine existing P2/P3 work, without a second estimate, backlog or platform. The owning package records the concrete choice and the consumer reproduces its relevant evidence.

| Definition / owner | Smallest closure artifact | Existing qualification |
|---|---|---|
| Reward/context semantics — P2-03/P2-07 | Independent source-to-effect ledger with separate raw-header, acceptance and actual UTXO DAA metadata | B09/B10/B11; H3 remains an early software handoff |
| Selected acceptance adapter — P3-01/P3-02 with N | Exact RPC/version, start inclusion, delta ordering, removal-only next cursor and virtual-tail meaning | B12–B14; no cursor guessed from a raw tip |
| Canonical rows and actual bytes — P3-01/P3-02 | Existing-schema projection of ID/outpoint, witness provenance and actual script version/bytes | B03/B13/B14 and unchanged-B service compatibility |
| Numeric representation — P3-01/P3-04 with C | Valid-range proof, SQL/generated-type/JSON/browser projection and exact aggregate behavior | B05/B13; no widening or migration without demonstrated need |
| Persistence/read views — P3-02/P3-03 | One complete accepted application unit, raw/mapping coverage, consistent API read/page semantics and crash receipts | B13/B14 |
| Source/recovery budgets — P2-04/P2-08/P3-05 | Qualified current/history capabilities, small/large request measurements, normal application limit and maintenance checkpoint route | B06/B08/B11–B15 |
| Job/payout identity — P2-05/P2-06 | Exact existing-state binding and original block/reward trace; device evidence only when actually obtained | B02/B09/B10 |
| Publication/recovery — P2-09/P3-04/P3-06–P3-09 | Qualified candidate hashes, actual release references, consistent backup/restore inputs and unchanged released-B proof | B15/B16/A10; H6/H7 |

Remaining numerical limits, selected RPC capability details, public balance-view names, final SQL representations and initial physical-device mode must be resolved from the chosen implementation/profile and measurements. They are not silently assigned by this document. Exact definitions unblock dependent code; applicable runtime/review evidence closes qualification. Ordinary reversible engineering choices do not require reopening the accepted B-first/A-later scope.

## Sources

All implementation links below are pinned snapshots. Proposal text describes work still required unless explicitly labeled as an observed source fact.

[coinbase]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/coinbase.rs
[acceptance]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/acceptance_data.rs
[utxo-validation]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/pipeline/virtual_processor/utxo_validation.rs
[utxo-diff]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/core/src/utxo/utxo_diff.rs
[virtual-processor]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/pipeline/virtual_processor/processor.rs
[maturity]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs
[rpc-service]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/rpc/service/src/service.rs
[rpc-tx]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/rpc/core/src/model/tx.rs
[indexer-main]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/main.py
[blocks-processor]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/BlocksProcessor.py
[virtual-chain]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/VirtualChainProcessor.py
[cursor-store]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/helper/KeyValueStore.py
[address-mapper]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/TxAddrMappingUpdater.py
[multi-client]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/kaspad/KaspadMultiClient.py
[node-client]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/kaspad/KaspadClient.py
[tx-model]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/models/Transaction.py
[tx-block-model]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/models/TransactionBlock.py
[derived-model]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/indexer/models/Stealth.py
[sql-schema]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/db/sqlc/schema.sql
[address-queries]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/db/sqlc/queries/addresses.sql
[address-repository]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/internal/features/addresses/adapters/postgres/repository.go
[address-dto]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/internal/features/addresses/transport/http/dto.go
[get-balance]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/internal/features/addresses/app/get_balance.go
[bulk-balances]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/internal/features/addresses/app/search_balances.go
[get-utxos]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/internal/features/addresses/app/get_utxos.go
[get-transactions]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/api/internal/features/addresses/app/get_transactions.go
[mining-state]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/bridge/src/mining_state.rs
[bridge-api]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/bridge/src/kaspaapi.rs
[share-handler]: https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/bridge/src/share_handler.rs
[pr20-makefile]: https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/services/e2e-tests/explorer/Makefile
[pr20-health]: https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/services/api/cmd/api/health.go
[pr20-listener]: https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/bridge/src/stratum_listener.rs
[pr20-blocks]: https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/services/indexer/BlocksProcessor.py
[pr20-virtual]: https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/services/indexer/VirtualChainProcessor.py
[pr20-tx-model]: https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/services/indexer/models/Transaction.py
[pr20-address-dto]: https://github.com/qaspa-org/qaspa/blob/30b16d0f6f046d64e62fb3314b1798cad66faa85/services/api/internal/features/addresses/transport/http/dto.go
