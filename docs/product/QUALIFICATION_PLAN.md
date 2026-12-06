# Qaspa — End-to-End Qualification and Evidence Plan

**Status:** Planned checks and required evidence. Nothing in this file is a runtime PASS.

**Parent:** [Execution map](README.md). This expands [MVP_ACCEPTANCE.md](MVP_ACCEPTANCE.md) without weakening its gates. The first A release must satisfy the wallet/service-only constraint in [UPGRADE_COMPATIBILITY.md](UPGRADE_COMPATIBILITY.md).

Use [team handoffs](TEAM_EXECUTION.md) for producer/consumer dependencies and [risk controls](RISK_REGISTER.md) for failure/stop boundaries. The existing B01–B16 and A01–A10 IDs remain stable; detailed procedures below expand their assertions rather than invent a parallel test plan.

[Composed failure cases CF-01–CF-18](details/COMPOSED_FAILURES.md) specify ordered combinations of persistence loss, timeouts, reorgs, stale recovery and service gaps, with surviving knowledge and independent oracles. They refine the existing scenarios and profile gates. [Detailed handoffs](details/DELIVERY_HANDOFFS.md) identify the actual producers and inputs needed to execute them; the protocol/wallet/accounting notes own the corresponding logical contracts.

## 1. Test the released behavior, with a small number of real environments

Reuse the repository's Rust integration harness and existing service/browser tooling. Add focused scenarios and machine-readable evidence to those tools. Do not introduce a separate test platform, generic workflow engine, public faucet or production deployment solely to qualify these changes.

| Environment | Purpose | Components and data |
|---|---|---|
| E0 — contract and component | Fast correctness feedback while implementing the finalized candidate | Native Rust tests; applicable WASM/address/service parsers; public test vectors |
| E1 — first money path | Join the wallet and reward work early | Two nodes, two real PQ wallets, valid declared dev-only reward funding; actual consensus/mempool/P2P |
| E2 — network and services | Qualify the Stage B integrated product | At least three nodes, miner/bridge as applicable, indexer, PostgreSQL, API, socket and browser; populated chain and deterministic fixture manifest |
| E3 — hardware/release rehearsal | Qualify deployment and reward behavior before publication | Named ASIC/firmware, exact release-candidate bridge/node/wallet artifacts, final candidate parameters and clean-machine procedure; publish the same qualified set |
| E4 — compatibility rehearsal | Qualify the first A update | Preserved E2/E3-derived B data and released B binaries, A wallet/services, old and new backups, existing and new UTXOs |

Use test funds and clearly separated data directories. A dev-only difficulty, maturity override, preallocation feature or relaxed policy is recorded in the run manifest and cannot qualify the corresponding production rule. A real valid dev reward is the primary money-path funding method; the inherited classical/placeholder faucet is not its substitute.

The first CLI release can qualify one explicitly declared native platform first. Publish only the platform support actually demonstrated. Native/WASM or service-language consumers that are included in that release must still pass their shared contract vectors.

## 2. Minimal evidence package

Each run must identify:

- product stage and environment profile;
- repository, exact source/test commits, dependency lock and toolchain;
- each binary/container artifact digest and build features;
- selected upstream baseline and protocol-contract/corpus revision;
- Chain ID, genesis hash, network parameters and enabled policy overrides;
- trusted expected identity separately from the endpoint's advertised identity; every endpoint/configuration change during the run;
- participating node/client/service versions and data/schema versions;
- exact command, start/end times, timeout and exit status;
- named scenario assertions, counts and PASS/FAIL/NOT-RUN outcome;
- public transaction/block IDs, relevant acceptance/maturity states and before/after balance/UTXO assertions;
- common observation checkpoint/view and measured index/derived-view lag for cross-component money comparisons;
- sanitized logs and diagnostics needed to understand a failure;
- independently reviewed contract/release findings where applicable.

The implementation should extend existing workflow artifacts with a small JSON result manifest and logs. Field names and paths may be finalized with the harness; this plan does not claim such a runner already exists. Do not upload real private keys, production credentials or unencrypted wallet backups.

A later commit requalifies affected behavior. Evidence from an unchanged binary may be retained with explicit provenance, but it must not be relabeled as a new exact-HEAD execution. Documentation-only edits do not justify rerunning expensive hardware tests whose inputs are unchanged.

## 3. Stage B scenario matrix

| ID / gate | Scenario and prerequisites | Required observation | What does not qualify |
|---|---|---|---|
| B01 / G0 | Pinned release contract, corpus and selected upstream map | Byte/field definitions agree; all release-critical values are resolved and frozen; required review disposition recorded before mainnet. Explicit open measurements are allowed only at the earlier E0 candidate checkpoint | A score, an AI approval, unresolved release-critical parameters or prose saying a review is needed |
| B02 / G1 | Two clean builds with the same identity/genesis inputs | Byte-identical genesis/manifest; distinct configured network identities recognized correctly | Renaming Kaspa strings or accepting an HRP alias |
| B03 / G2 | Supported compact payment/change/reward outputs and genuine PQ wallet signer | All paths agree on chain/suite/context and transaction ID/full-hash/witness semantics; verification decisions are deterministic across supported targets even when hedged signatures differ | VM-only success with a legacy signer, or repeated signature bytes used as a correctness requirement |
| B04 / G2 | Defensive contract validation suite | Wrong identity/context/suite, malformed encodings and unsupported semantics fail at the correct boundary; populated-prevout/context binding and cached-versus-fresh decisions agree | Mempool rejection as consensus proof, or a transaction-ID-only signature-validity assumption |
| B05 / G3 | Canonical supported transaction shapes | Wallet/generator/node calculators agree on the specified size meter, applicable mass components/plurality, dust, rounding and fee; actual transport bytes are measured separately; accepted transactions relay and are mined | A hard-coded classical-size estimate, a scalar fee value substituted for consensus dimensions or a global cap increase |
| B06 / G3 | Resource and admission boundaries from the frozen candidate | Defined limits hold across supported input/output shapes; measured verification cost supports selected resource charges | Copying historical 3,739/4,000/2,500 values after a format change |
| B07 / G4 | Ordinary address creation, payment, change and send-all, including ambiguous submission and only declared supported generator shapes | Keys are durable/covered before exposure; each supported transaction step has original bytes/identity/inputs/change recorded before its broadcast; timeout reconciles it without replacement or whole-sequence restart; excluded intermediate flows fail before any broadcast. Injected signer entropy/RNG failure aborts signing with no deterministic, classical or empty-context fallback (R04). Concurrent first confirmation, lost preparation/send replies, client reopen and a lost client handle retain or recover one operation through the real CLI/API (CF-03); retry/reconfirmation keeps its original signed bytes and does not create a second payment. A matching saved unresolved payment is shown for review; a separate intent requires its own explicit action with related uncertainty disclosed. Unrelated payments remain available. Reorg reopens affected acceptance/conflict reconciliation. Wallet RBF, fee-bump replacement and on-chain abandon are not planned for first B under the [wallet prioritization rationale](details/WALLET_RECOVERY.md#51-signing-cancellation-and-broadcast); no irreversible cancellation or guaranteed inclusion is inferred | Delegation without ordinary PQ signing, button disabling alone, two payments after one timed-out intent or an accepted prefix misreported as cancelled |
| B08 / G4 | Verify exact key-batch backup, then use covered receive/change/reward keys, lose local state and restore; interrupt writes/export acknowledgement | Restore and spend all covered funds; retain/watch uncertain inventory without reissue; failed write preserves a recoverable original; distinguish recovered keys from a missing pending-send journal. Wrong password and corrupted/truncated backup fail without modifying state; a scan-only export cannot sign or spend. With the main file deleted, startup from the known-good recovery copy retires its available keys and issues only from a newly verified batch. A potentially compromised key is not allocated even when also present in a verified new-credential export; existing keys/funds remain retained and monitored. Cumulative restore proves its captured key set, not later keys; the old covering copy survives until replacement verification, custody policy and durable coverage commit complete | Balance display alone, old copy credited with future independent keys, or exactly-once intent recovery inferred from a scan |
| B09 / G5 | Real reward funding and all required BlockDAG reward branches | Approved PQ format, independently expected totals/source context, exact before/at/after maturity boundary and actual spend for each applicable path. Wrong-network payout address and any classical payout fallback are rejected by the bridge/template path. Demonstrate a bounded multi-input spend of mature rewards under the declared workload; unsupported shapes fail before the first broadcast | Current miner address alone, share-only success or elapsed time treated as maturity |
| B10 / G5 | Named physical ASIC and exact release-candidate node/bridge/wallet artifacts; publish the same qualified set | Accepted work produces a block/reward through the intended protocol; mature reward is spent by the PQ wallet | A simulator, accepted share alone or unspent coinbase |
| B11 / G7 | Three nodes with persisted chain/wallet state | Relay/restart/partition/reconnect/reorg converge on UTXOs/balances; relevant UTXO/maturity/context changes trigger required revalidation with sound cache reuse. A wrong-chain or incompatible-protocol peer is rejected | Processes merely starting, or a stale valid label surviving changed authorization/context |
| B12 / G7 | New node and supported rescan/history source | Fresh sync and restored-wallet scan reach the declared completeness point; pruning/incomplete history is handled honestly | Recent-tip indexer bootstrap presented as complete history |
| B13 / G8 | Populated fixture manifest covering payment/reward/maturity/reorg at a common view | Independent expected ledger, node, DB, API, socket and browser agree at that checkpoint; lag/incomplete derived views are explicit | Block appearance, comparing different tips, skipped fixtures or a readiness echo |
| B14 / G8 | Restart, cursor/effect interruption, replay, backfill/live cutover, low-traffic tail, endpoint failover and a second indexer attempting writes to the same chain/profile DB | No missing/double credit; cursor and address-view coverage are honest; identity/history rechecked on switch; clients converge after reconnect. The second updater is refused or serialized by the supported DB exclusion, including initial cursor creation; no zero-downtime or mixed-version rolling-deploy guarantee is required. Readiness reports unhealthy while the DB or node is unavailable | HTTP 200, synced flag, cursor at latest tip or zero backlog alone treated as complete monetary history |
| B15 / G9 | Reproducible release build, clean install and recovery rehearsal | Artifacts/config match manifest; install/backup/recovery work; exact changed inputs map to affected retests; public-chain rollback preserves identity/history/keys. Secure RPC/P2P exposure, secrets, metrics/alerts and log retention are checked on the clean install; CPU/RAM/disk/bandwidth are measured under the release profile; operator key recovery, node replacement and the incident runbook are rehearsed | Build success with untested defaults, stale evidence relabeled for changed binaries, or public history reset called rollback |
| B16 / G9 | Supply/emission and launch procedure audit | All initial allocations/rewards accounted for; software/configuration/start procedure reproducible under the selected profile; external PoW availability/concentration risk and the confirmation policy are published with their hashrate assumptions, limits and action boundary when those assumptions no longer hold; finite depth is not represented as protection against sustained dominant hashrate | A fair-launch slogan or a promise that large miners cannot participate |

Required cases are present and asserted, not silently skipped. Optional features such as pool/faucet/Flutter are absent from the B release profile unless explicitly included and qualified. Their absence must not disable the core wallet, reward or service assertions.

## 4. First integrated slice and dependency joins

The phase numbers are planning groups, not an instruction to finish an entire group before starting the next.

1. P0 publishes a concrete candidate shared contract and fixtures. The required cryptographic review can proceed alongside implementation; public enablement still requires its resolution.
2. P1 implements the compact output/verifier/normal signer/storage/resource path while P2 implements independent dev genesis and the minimal valid compact-PQ reward path.
3. Join these branches/components at E1: mine/mature a valid test reward, pay another real wallet, receive and spend, restart, restore and spend again.
4. Measure actual transaction size/verification cost and feed findings back into the pre-release P0/P1 contract. Freeze updated vectors before treating them as the release candidate.
5. Extend E1 to E2 with three nodes, reorg/sync, explicit fixtures and live services.
6. Add E3 hardware and release qualification. Do independent service/packaging work while hardware or review evidence is pending; keep the missing result visible.
7. Record the exact qualified B binaries/configuration/data sample for the A compatibility suite.

No phase may use temporary classical funding or permissive policy to claim that the final PQ money path works. A deliberately relaxed lower-level experiment can be useful, but it has a separate profile/result.

## 5. Exact amount, state and completeness assertions

### Contract, identity and contextual validation — B01–B04/B11

1. Load expected chain/profile from trusted test configuration independently of the endpoint. Compare actual genesis/Chain ID and capabilities on startup and reconnect/failover; an advertised identity does not authorize adopting it.
2. Consume one reviewed corpus revision. Check address/output round trips, preimage/intermediate hashes, valid verifier results and supported sighash modes across every released consumer. Unsupported optional signer surfaces fail clearly.
3. Check UC-13's normal-transaction ID, full-hash and witness relationship. Correct hedged signatures need not repeat their bytes; verification decisions must be deterministic. ID equality alone does not establish validation equivalence.
4. Exercise validation with authoritative populated prevouts. Compare cached/fresh decisions through relevant UTXO, maturity and accepted-context changes. Reuse context-independent cryptographic results only where the cache key/lifetime remains sound.
5. Confirm the supported monetary creation/spend/reward table and justified genesis treatment at consensus boundaries. Wallet/mempool rejection alone cannot satisfy this assertion.
6. Record contract/corpus/baseline changes and affected consumer checks. Run defensive negative cases in the controlled harness; this plan prescribes no payloads against deployed nodes.

### First money-path procedure — B03/B05/B07–B09

1. Record H0/H1 and concrete E1 parameters. Create two independent real wallets and bounded test-key inventories; verify exact recovery contents before exposing destinations. Keep secrets out of logs/artifacts.
2. Obtain H3 valid mined reward funding to a covered destination. Record expected amount, source context, outpoint and exact selected maturity predicate.
3. Prove rejection before maturity, permitted spend at the boundary and the adjacent after-boundary case, using the actual UTXO entry score and validation point of view. Use separate validation contexts or still-unspent outputs for boundary cases; do not spend one output twice or substitute the containing block's score or elapsed time.
4. Prepare one explicit payment intent. Show exact amount, fee, inputs and covered fresh change. Independently assert `sum(inputs) = sum(outputs) + fee` under the ordinary transaction's integer/range rules.
5. Persist original signed bytes and contract-defined identity before submission. Exercise lost acknowledgement/reconnect; reconcile or rebroadcast those bytes, with no automatic second payment.
6. Observe normal admission/relay/acceptance and actual recipient spend. Check recipient funds and sender change, then spend through the second wallet's genuine signer; a balance label is insufficient.
7. Restart and compare ownership/accounting at a recorded common observation point. Retain unresolved transaction records/reservations until actual state permits a change.
8. Lose local wallets in the isolated environment; restore deliberately earlier covering backups; rediscover and spend covered receive/change/reward funds. Report missing journal/metadata and never recreate old outgoing intents automatically.
9. Save a public expected ledger and sanitized receipt for N/S. E2 later expands to all reward/reorg cases; this first slice does not qualify every DAG case.

### Amounts and resources

Use the shared fixture's exact integer type/range and canonical external representation, including SQL storage and JavaScript boundaries. The contract must specify overflow and invalid input behavior; a language's default numeric type is not the protocol. Do not silently clamp, round or parse a monetary value through floating point.

Test atomic-unit serialization and exact sums across Rust, JSON/RPC, Go/Python/JavaScript consumers and the browser where those paths exist. Cover the declared supported range and fee/change rounding. Avoid floating-point round trips for ownership/accounting values. Individual outputs, current supply and cumulative received/turnover have separate range arguments; repeated transfers can make historical flow exceed current stock. A representation probe outside valid transaction limits is a component/range test, not a funded payment result.

Record transport bytes, the specified deterministic size meter and each applicable compute/transient/storage component separately. Compare generator helpers with the finalized core formula over supported input/output script pluralities and complete signed shapes. A correct verification-cost benchmark alone does not close storage or transient limits, and a fee-selection maximum does not replace independent consensus assertions.

Construct expected accounting from the fixture manifest and independent node observations. Compare transaction amounts, reward amounts, fees and balances; do not accept two services merely agreeing with the same faulty cached value.

### Acceptance and reorg

A transaction's presence in a block is not sufficient proof of its accepted effect in a BlockDAG. The fixture manifest identifies accepted, reverted, pending and mature/immature cases according to the selected node contract.

After a reorg or delayed notification, check UTXO membership and spendability, wallet balance and transaction state, indexer records, API responses, socket-driven updates and what the browser shows. A prior paid/confirmed label must not suppress reconciliation.

### History completeness

Record the first indexed checkpoint and chain identity. Verify that a fresh indexer is actually complete for the advertised range. Check recovery from an empty database, a saved cursor, an interrupted backfill and a stale/replayed event.

For wallet restoration, explicitly prove the supported discovery guarantee. A source capable of current UTXO discovery need not claim a complete historical explorer; a source missing relevant outputs must return an actionable incomplete state.

### Bounded interruption and concurrency checks — B07/B08

Use deterministic hooks or isolated process interruption around existing storage/network boundaries, with synthetic wallets. Enumerate meaningful durable cuts; no generalized fault-injection platform or destructive tests on real wallets are required.

| Cut / race | Assertion after reopening or retry |
|---|---|
| Key generation before durable commit | No destination returned; prior committed wallet usable |
| Local key commit before verified backup coverage | Keys retained locally but unavailable for fresh exposure until declared coverage is met |
| Verified backup with lost acknowledgement | Reconcile exact artifact/key-set identity; no assumed success for unrelated keys |
| Reservation before outward address/change/reward return | One intent owns it; all possibly exposed keys retained |
| Concurrent UI/background receive/change/reward requests | One writer serializes allocation without overlapping reservations |
| Signed bytes persisted, acknowledgement absent | Recover original pending transaction and reconcile it without replacement payment |
| Older key backup lacks later send journal | Funds recovery separated from intent recovery; missing metadata explicit, no exactly-once promise |
| Exhausted inventory or failed backup | No uncovered exposure; sends needing fresh uncovered change stop; existing monitoring/ownership remain |
| Interrupted migration or unsupported schema | Safe supported recovery/refusal; original recovery copy remains usable; no downgrade rewrite |

Assert ownership, coverage, reservation, stored bytes, exposed output and authoritative chain state where applicable. Merely restarting a process does not qualify these boundaries.

### Index, service and observation procedure — B12–B14

1. Start an empty DB with an advertised history range; separately test a populated checkpoint. Record whether the source supplies that range and which recovery capability wallets actually receive.
2. Use one expected ledger from finalized reward/transaction rules and independent node observations. Include payment/change/fee, every required reward branch, maturity and acceptance/reversal. Do not obtain all expected values from the indexer under test.
3. Exercise initial/backfill ingestion through an explicit live cutover, interrupted catch-up and boundary replay. Track raw, accepted and derived address/accounting progress; latest cursor alone is insufficient.
4. Interrupt around durable effects/checkpoint persistence. Resume/replay without missing or duplicate money effect or advertised progress beyond required available data.
5. Leave a small final batch followed by quiet traffic. Prove bounded flush and address mappings without another block draining it. Missing referenced outputs remain pending/incomplete and are recovered before full readiness.
6. Fail over to wrong-chain and same-chain-but-insufficient-history endpoints. Check rejection/degraded state; never silently reset to recent tip while keeping complete-history status.
7. Compare equivalent monetary categories at a recorded observation point. Current virtual UTXOs, historical acceptance, immature ownership and wallet-available funds are distinct views; equal tip labels alone cannot establish equality. Close the target fixture's historical acceptance, direct unrelated housekeeping rewards to a separate covered test destination, and quiesce fixture production or use the supported checkpoint-aware comparison. If the view moves/reorgs, reconcile before comparing. The [accounting contract](details/CHAIN_ACCOUNTING.md) specifies this boundary without requiring a production-wide pause or global snapshot service.
8. Disconnect/reconnect clients and restart services. Restore authoritative state through existing APIs; lost/duplicate events cannot permanently lose/double-count a payment. Stale/unavailable data is not presented as current truth.
9. Restore populated service data from a consistent checkpoint and replay available chain data through and beyond it. Verify SQL and browser state; report pruning/history prerequisites that are missing.

Use bounded profile-specific waits and diagnostics. Do not invent production lag/maturity constants here, retry forever or confuse eventual convergence with immediate consistency.

## 6. A compatibility matrix: test old binaries, not a renamed new build

The first A release is not permitted to depend on changed consensus or standardness. Compare it with the recorded released B artifacts and parameters.

| Sender / recipient / node combination | Required result |
|---|---|
| B wallet → B wallet, B nodes | Existing baseline still works after any optional service rollout |
| A wallet ordinary payment → B wallet, B nodes | Same address/output/signing/relay contract; recipient remains usable |
| A-aware sender → A invoice, B nodes | Full invoice validation and fresh destination payment accepted, relayed, mined and validated by unchanged B nodes |
| B sender → validated B destination from an A invoice | Explicit supported compatibility flow; amount/chain/expiry expectations are not silently discarded |
| A wallet spends an existing B payment UTXO | Same funds/account remain spendable without a conversion transaction |
| A wallet spends an existing B mature reward | Same reward authorization and maturity contract |
| A wallet → A invoice with unchanged released B indexer/API/socket binaries | The same on-chain representation still parses and is accounted for by actual B components; existing public views remain correct and optional invoice UI metadata stays separate |
| B backup restored in A wallet | Recovers/spends the B funds actually covered by that backup |
| Updated A backup restored in A wallet | Recovers/spends invoice funds actually covered by its verified key set; reports key, invoice-metadata and outgoing-journal coverage accurately |
| Old wallet software sees a newer wallet data version | Supported read behavior or clear safe refusal; no silent data rewrite/corruption |

Publish the actual matrix outcomes. A failure involving changed transaction rules sends the feature back to its existing-contract design. A separately scoped future protocol upgrade needs its own plan; it is not an extra implicit step for first A.

## 7. A wallet and invoice recovery scenarios

All A01–A10 cases are G6 evidence. A02/A04 also cover wrong-password and corrupted invoice-backup restore, which must fail without modifying state.

| ID | Scenario | Required observation |
|---|---|---|
| A01 | Create/enable invoices in the existing B wallet | Same account, funds and shared key inventory; use already-covered unexposed keys when available, extending/backing up inventory only when needed |
| A02 | Invoice generation interrupted around persistence, return/export or acknowledgement, with an intact current-scope journal | Same retry ID/intent return identical durable bytes; changed terms conflict; no uncovered exposure or uncertain key recycling. Stale-journal recovery follows A04 |
| A03 | Backed-up key batch exhausted; backup update fails | New issuance and sends requiring uncovered change stop safely with a usable instruction; existing keys/funds remain owned and recoverable, with no unconditional promise that every send can continue |
| A04 | Restore a stale snapshot with keys but stale issuance journal | Scan/retain all potentially exported keys without reissue; old retry handle returns history unavailable/superseded and allocates nothing under that handle; new scope uses fresh covered keys |
| A05 | Partial, excess, duplicate, late payment and refund request | Distinct accepted outputs counted once; expiry/paid/cancel never erase funds; received totals differ from remaining unspent balance; no automatic refund or recipient inferred from inputs |
| A06 | Payment/reorg/reappearance and service restart | Invoice/UTXO state converges without duplicate credit, lost keys or a stuck terminal label |
| A07 | Old B backup lacks future independent A keys | The documented limitation is explicit; no false successful recovery claim |
| A08 | Invoice transport and unsupported sender | Bounded parsing; exact destination/chain and optional payment constraints remain visible; no automatic network fetch or silent downgrade |
| A09 | Existing funds to fresh destinations and co-spending | Public linkage is accurately described; no retroactive anonymity assertion |
| A10 | Populated update, crash recovery and feature disablement | No reset/sweep/new account/unconditional reindex; recovery preserves old/new funds and issued-key monitoring; public identity/history/B rules cannot be rolled back to rescue A |

These tests qualify funds control, recovery and protocol behavior. They do not prove an anonymity theorem. The reviewed privacy claim and its operational assumptions remain separate evidence.

### Concrete A lifecycle and upgrade procedure

1. Preserve H6 actual released B artifacts/configuration, populated wallets/backups and service data. Record supported software/data combinations; do not build new B binaries from A code for comparison.
2. Update the wallet over unchanged B nodes/core public-data components. Ordinary payments and old mature reward spends still work without conversion or replacement accounts.
3. Use trusted live B inventory covered by an existing verified backup when available. Contrast with restored stale inventory, retained/watched but retired from allocation. Enabling A alone does not mandate redundant backup export.
4. Issue an invoice with fixed request identity/terms. Interrupt around reservation, durable canonical invoice, outward return and acknowledgement. With the intact current-scope journal, unchanged retry returns identical bytes; changed terms conflict. After stale restoration an old handle returns history unavailable/superseded without allocation under it.
5. Keep cancelled/expired/possibly exported destinations owned. Exhaust coverage and assert refusal without reuse. Restore stale issuance metadata and later pay an old unpaid invoice.
6. Exercise A-aware payer and documented B-address compatibility flow. Preserve trusted chain/contract/destination and visible constraints. Unsupported/ambiguous input cannot silently downgrade or trigger a network fetch.
7. Pay partial/exact/excess/repeated/late amounts. Include two legitimate payments to one destination and replayed notification of one output. Count distinct accepted outputs once; later spending reduces unspent balance, not accepted received history.
8. Reverse/reapply acceptance with a controlled reorg. Compare invoice totals, UTXOs, spendability and service state at one checkpoint. Keep administrative invoice status separate from observed money state.
9. Demonstrate a refund request without automatic transfer. A refund is a new user-confirmed payment to a separately verified destination; inputs do not authenticate a return address.
10. Restore backups with known key versus metadata coverage and spend covered invoice funds. Do not claim recovery of absent independent keys or a lost pending-payment intent from a scan.
11. Disable new issuance after invoices/payments exist; continue monitoring late funds and spending. Exercise only proven software/data rollback; a pre-A snapshot lacking later keys is insufficient.
12. Complete the unchanged B matrix, including UC-13 identifier/witness/accounting behavior. Review privacy assumptions separately. Any need for changed consensus/relay returns the first A design to its agreed scope.

### Evidence retained or repeated after changes

Use Phase 0's [change-impact table](phases/PHASE_0_PROTOCOL_FREEZE.md) to identify affected contract/corpus/consumer checks. Record changed inputs, why retained evidence remains applicable and exact artifacts executed. Final combined builds need relevant integration joins; old runs cannot be relabeled new exact-HEAD runs.

Documentation edits need document checks. Invoice UI-only work does not require an unchanged physical ASIC trial to be repeated. A changed signer, dependency, output, resource or identity contract invalidates affected evidence even when its diff is small. Required regressions/repository gates remain mandatory.

## 8. Failure classification and continuation

| Observation | Recorded result | Next action |
|---|---|---|
| Required daemon, fixture, service or dataset missing | FAIL or NOT RUN with explicit reason; never PASS | Repair environment/fixture and continue independent work |
| Assertion failure | FAIL | Diagnose and fix; rerun the affected scenario and impacted dependents |
| Runner queued or job executing | QUEUED / IN PROGRESS | Wait through the normal system while doing independent work; do not create repeated replacement jobs |
| Named ASIC unavailable | Hardware qualification NOT RUN | Continue software/fixture/operator work; do not substitute a simulator as hardware proof |
| Review finding remains open | Required review incomplete | Resolve the finding while continuing unaffected work; no mainnet qualification claim |
| Optional feature excluded from profile | NOT APPLICABLE with declared scope | Keep its results separate; do not count an excluded feature as tested |
| Only documentation changed | Documentation checks | Do not rerun unrelated expensive runtime suites; preserve exact provenance of earlier results |

A required test that skipped is not a successful release gate. A demonstration profile can be complete without qualifying every mainnet requirement, but the report must identify that profile.

## 9. Existing entry points and proposed additions

The following are existing repository entry points, not commands run for this planning PR:

| Existing entry point | Useful scope | Required extension/boundary |
|---|---|---|
| `cargo test --release --locked -p kaspa-mldsa` | ML-DSA component behavior | Reviewed dependency/API/context/randomness vectors; not money E2E |
| `cargo test --release --locked -p kaspa-txscript` | Script behavior | Final shared B contract, supported monetary semantics and consensus integration |
| `kaspa-testing-integration` crate | Node/wallet integration foundation | Named B money/reward/reorg/restore scenarios with explicit prerequisites |
| Service workflows under `.github/workflows/` | API, Python, Explorer and optional pool/faucet components | Use the frozen B identity/format and profile-appropriate fixtures |
| `services/e2e-tests/explorer/Makefile` | Existing service test orchestration | Master has the earlier no-op seed boundary; inspected PR #20 already uses live indexed data and bounded Compose readiness. Preserve adopted improvements and add actual PQ reward/payment/restore assertions before claiming qualification |
| PR #20 live full-stack work | Node → indexer → DB → API → socket → browser foundation | Consume the reconciled implementation, exact SHA and results; it is not automatically B money-path qualification |

When implementing, inspect the current test names/options and document the exact invocation in that change. Avoid invented executable names in a release checklist. New scenario fixtures and the small JSON evidence output are planned artifacts, not currently passing tests.

## 10. Planning-review completion versus implementation completion

This plan is complete when every critical requirement maps to an implementation phase, a decision closure and an observable qualification scenario, with no circular dependency or hidden A requirement in B. That review can be performed on this documentation PR.

For composed cases, distinguish a safe expected refusal during a deliberately injected failure from successful healthy-path qualification. Missing starting fixtures are NOT RUN/FAIL, never a substituted outage test. Also separate limits of available information: covered keys do not reconstruct missing journals, current UTXOs do not prove complete receipt history, and matching RPC identity metadata does not authenticate arbitrary reported state. These limits must appear in both assertions and user-visible outcomes.

Implementation completion requires actual code and the applicable runtime/review evidence. Public launch additionally requires a concrete release decision and environment. Keeping these states distinct lets work proceed without turning a plan, a draft PR or an environment that merely starts into a completed network.

## Source baseline for existing entry points

- [Integration crate manifest](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/testing/integration/Cargo.toml).
- [Existing Explorer E2E Makefile](https://github.com/qaspa-org/qaspa/blob/66aef64f3830a4b5bdc5431bdf27c54f59c43fca/services/e2e-tests/explorer/Makefile).
- [Repository README test commands](https://github.com/qaspa-org/qaspa/blob/8227c4181dd5808430f064f5afc0001ba3a6d3e4/README.md).
- [Observed PR #20 integration branch](https://github.com/qaspa-org/qaspa/tree/30b16d0f6f046d64e62fb3314b1798cad66faa85). Its presence is source evidence only; live checks must be reread when used.
