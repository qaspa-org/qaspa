# N: payout, mining and reward execution cards

[Execution index and shared contract](README.md) · [Consumer map](../TESTNET_87_CONSUMERS.md#3-mining-payout-and-solo-reward-consumers) · [Integrated plan](../TESTNET_87_QUHASH.md)

Planning source: `622d3c1548cd2621ffe3a916c630d7afc36c1943`. These cards describe future implementation and private qualification; no mining, test run or handoff PASS is recorded here. Recheck the exact integrated source before execution. N owns payout consumers, templates/miner/bridge adaptation and reward evidence. The profile/RPC producer owns identifiers and trusted mapping, C owns authorization and consensus rules, Q owns QuHash, W owns wallet/H2 custody and H4, S owns H5, and integration owns the final combined run.

Keep kHeavyHash, GHOSTDAG, the accepted Testnet emission and maturity rules, real PoW and solo-first sequencing. This is no pool/sharechain implementation, bridge deployment, new mining parameter, unsynced-mining permission, physical ASIC qualification or Mainnet policy decision. Preserve all historical 44/MuHash fixtures and receipts. No candidate profile name, flag, HRP, port, suite number or script version is assigned below.

## N0. Freeze inputs before editing money or work paths

**Inputs for implementation** are the intake receipt, technical profile/payment/header contract and Q template/root fixtures. Develop checks with the canonical public example first. The verified public H2 coverage receipt is mandatory before actual funded work and H3, not a prerequisite for compiling the producer. This prevents an H2 → miner build → H2 cycle. No pilot fixture can stand in for a candidate receipt.

1. Read current `STATUS.md`, `QASPA_MVP.md`, `DECISION_REGISTER.md`, `OPEN_DECISIONS.md`, `RISK_REGISTER.md`, the launch checklist and research index under `docs/product/`; then Phase 2 P2-02/P2-03/P2-07/P2-08 and `details/CHAIN_ACCOUNTING.md`. Resolve any discrepancy through the existing owner before freezing expectations.
2. Record `git rev-parse HEAD`, `git rev-parse 'HEAD^{tree}'`, `git status --short`, Cargo.lock hash and exact producer fixture/report hashes. Reconcile active shared-file edits before changing them; never overwrite another lane's fix.
3. Copy into the run receipt the trusted tuple: profile, Chain ID, genesis hash, header/version contract, suite/output class, signing/message format, admission contract, state/record format and DB marker. All values come from the approved compiled producer contract.
4. Obtain public canonical payout/address/script vectors, rejection vectors, unsigned/populated/signed 87 transactions, txid/full hash, fee/mass expectations, genesis/next-template roots and actual maturity from producers. Keep numeric version domains separate.
5. Record which current test cases select `PqProfile::Devnet1` or `Testnet2`. Existing green output is compatibility evidence until the same seam explicitly selects the new known profile and its real rules.
6. Before running a private daemon scenario, declare fresh owned directories, local endpoints, source/binaries, peers, timeout and cleanup owner. Keep original failed directories and logs for diagnosis. Do not start existing deployment files or reuse pilot storage.

**Deliverable:** source/fixture dependency receipt consumed by N1-N9. **Stop:** absent or contradictory contract, stale fixture, unreviewed profile mapping or unknown selection. Report the exact missing producer input; do not invent a temporary network identity or weaken verification.

## N1. Consume W's H2 covered payout before any reward is directed outward

**Paths:** `wallet/e2e/h2_payout.sh`, `wallet/e2e/h2/`, `testing/fixtures/pq_mining_h2_payout.json`; producer changes remain W-owned.

1. Ask W's existing lane to adapt the supported CLI H2 producer to the actual known candidate. Current `h2_payout.sh` hardcodes `network devnet`, `qaspa-dev1`, `pq-devnet-1` and the public fixture password. Running it unchanged cannot produce candidate H2.
2. W must create the disposable wallet through `kaspa-cli pq`, generate the batch, export, read back from an off-profile location, restore in isolation, verify, acknowledge custody and only then allocate payout. For root mode use W's separately qualified covered-root path; do not assume random-batch coverage proves root coverage.
3. Preserve the current random H2 sequence: `pq keys generate 4 4 1`, backup export, `pq backup verify 0 ...`, `pq backup custody 0 ...`, `pq payout`, then key-list allocation evidence. W changes selection only through the approved CLI, without secret command arguments.
4. W's future producer invocation remains `CLI_LINUX_BIN="$CLI_LINUX_BIN" bash wallet/e2e/h2_payout.sh "$H2_OUT"` after its selector support is reviewed. `H2_OUT` must already exist and be an isolated owned output directory; no invocation is authorized by this planning document alone.
5. N checks network, payout, batch ID/digest, key coverage, backup digest/size, wallet source, producer/transcript references and that custody preceded payout exposure. Recompute public artifact hashes against W's receipt rather than trusting a pasted address.
6. Publish only the sanitized mining H2 projection: schema/network, address, batch provenance, backup digest/size and public source references. The current wallet fixture contains a password; do not copy it, the backup or secret transcript material into the new shared evidence/CI artifacts.
7. Retain W's recovery meaning: the historical backup predates its own verification, so isolated restore watches retired keys and can receive funds but must not issue that payout again. N configures the already covered public address string; N does not mark restored keys covered or create a second key inventory.

**Acceptance:** candidate public payout is canonical and backed by W's verified coverage; all old H2 fixture bytes remain unchanged. **Stop:** uncovered payout, wrong network/suite, changed backup digest, secret-bearing projection, or exposure before custody. Return custody failures to W; mining must wait.

## N2. Make the payout check consume the producer's exact mapping

**Paths:** `testnet/miner_agent/src/{payout,config,main}.rs`, especially `check_payout` and `report`.

1. Inspect `check_payout`: standard `Address` decoding, `PqProfile::from_prefix`, then `Version::PubKeyMLDSAHash`. Its current comment names 44; neither that comment nor a 32-byte payload establishes candidate compatibility.
2. Consume the producer's closed profile/output mapping. Require the suite/output class that belongs to the selected payout. Preserve historical known-profile decoding; do not reinterpret old addresses, accept arbitrary configured profiles or introduce a parallel codec.
3. Keep `--check-payout` offline: `main` validates configuration, decodes, prints a JSON report and exits before binding stats, connecting or mining. Current JSON fields are `address`, `profile`, `prefix`, `version`; extend only through the reviewed existing report contract if suite/output reporting is needed.
4. Add fixed producer-vector assertions for candidate round trip and old vectors; reject corrupt checksum, short/prefix-only address, unsupported version/type/length, unknown profile and classical inherited-network payout. A valid old payout still decodes as old; pairing it with a candidate node must later fail identity admission.
5. Preserve `Config::validate`: positive threads, finite positive pacing; bridge-only oracle, loopback bridge, one bridge thread and dot-free worker/payout identity. Preserve occupied-stats-port refusal before mining starts.

Future focused commands, run from repository root with logs and exit status retained:

```sh
cargo test --release --locked -p miner-agent --bin miner-agent payout::tests -- --nocapture
cargo test --release --locked -p miner-agent --bin miner-agent config::tests -- --nocapture
cargo run --release --locked -p miner-agent --bin miner-agent -- --check-payout --payout-address "$PAYOUT"
```

`PAYOUT` comes from N1's verified public receipt. **Acceptance:** exact report agrees with producer values, valid candidate passes, each malformed case fails for the expected decoder/profile/type reason. **Stop:** no-op filtered tests, panic, unrelated configuration error presented as a payout refusal, or silent suite fallback.

## N3. Preserve canonical reward templates and whole header bytes

**Paths:** `mining/src/block_template/builder.rs::{build_block_template,modify_block_template}`, `consensus/src/processes/coinbase.rs`, RPC template conversion and Q's reviewed template seam.

1. Establish producer agreement before editing: `build_block_template` delegates to consensus; it is not a second reward/output builder. Keep it unchanged if the consensus dispatch already supplies the correct candidate output and commitment.
2. For canonical candidate payout/tag, inspect full template header and transactions. Compare suite/output script/version and payload against Core fixtures; compare root/header bytes against Q fixtures. Preserve root bytes opaquely through miner and bridge conversions.
3. Exercise both fresh build and cached-template modification. The modifier changes coinbase payload; replaces only the last red-reward script when `coinbase_has_red_reward`; recomputes transaction Merkle root; advances timestamp only when later; finalizes header; updates miner data.
4. Build blue-only, red aggregate and zero-red fixtures with distinct recorded destinations. Ensure changing current miner data does not redirect prior blue miners' outputs. Assert output count/order, exact scripts/amounts and new header hash; retain the correct state commitment from Q.
5. Test malformed/current/earlier-miner payout scripts at consensus payload and eventual reward-output construction, including imported/synced source blocks. Use the same allowed monetary contract for every route, with no classical/old-suite bypass.
6. Retain the existing integration seam: `cargo test --release --locked -p kaspa-testing-integration --lib daemon_integration_tests::daemon_mining_test -- --exact --nocapture`. Add candidate assertions at the existing test boundary rather than assuming its baseline profile qualifies the candidate.

**Deliverable:** canonical template/modified-template vector comparison and node-accepted solved block references. **Stop:** commitment truncation/recomputation in a consumer, stale Merkle root, redirected blue payout, invalid inherited miner script accepted, or mismatched producer bytes. Route consensus failures to C and commitment failures to Q.

## N4. Qualify solo reconnect and identity refusal before new work

**Paths:** `testnet/miner_agent/src/miner.rs::{connect_verified,Miner::new,run,mine_block}` and its `run_lifecycle` tests.

1. Extend the existing lifecycle seam for the new known profile using N1's payout and actual params. Retain `pq_solo_miner_reconnects_and_refuses_wrong_identity` and `pq_testnet_solo_miner_reconnects_and_refuses_wrong_identity` unchanged in meaning.
2. Trace `connect_verified`: create a fresh `GrpcClient`, get server info, derive expected tuple from local payout profile, call `verify_pq_identity`, disconnect on failure. Transparent reconnect stays disabled; each replacement connection is reverified before templates.
3. Before ordinary work, require `Miner::new`/reconnect to use the same canonical payout acceptance as N2 or prove equivalent enforcement. Current `Miner::new` directly parses `Address`, while `--check-payout` is separate; do not assume invoking mining performs that offline check automatically.
4. Start a private fixture, obtain a real template, solve unchanged kHeavyHash, submit with ordinary validation and require `submit_block(..., false)` success plus authoritative block/UTXO evidence. Do not infer reward credit from the process counter.
5. Stop/restart the same isolated node, lose the connection and require a fresh verified template after reconnect. On template/submit RPC failure, current PQ loop retires connection and never replays an old template after reconnect; preserve that behavior.
6. Replace the local endpoint with Devnet1, Testnet2 and a foreign-network/mismatched tuple fixture. Require identity refusal before any new work/template use. Distinguish temporary unavailability retries from terminal `IdentityMismatch` and preserve both logs.
7. Exercise stale/duplicate submission and cancellation with expected outcomes. An uncertain lost submission acknowledgement is not permission to credit a new reward or replay work blindly; query the exact block and accepted context.
8. Preserve actual hash accounting tests and stats semantics: solo `blocks_found` counts successful node reports, hash rate counts searched nonces, and `--target-bps` paces iterations. Pacing is not the network's consensus BPS or a measured hardware capability.

Future command family: `cargo test --release --locked -p miner-agent --bin miner-agent miner::tests -- --nocapture --test-threads=1`. Record every selected test and profile; a candidate scenario must actually execute, not match zero tests. **Stop:** wrong endpoint delivers new work, stale template replay, counter-only funding claim or unknown acceptance result.

## N5. Qualify the existing bridge route without creating pool accounting

**Paths:** `testnet/miner_agent/src/bridge.rs`, `bridge/src/{kaspaapi,mining_state}.rs`, `bridge/tests/profile_binding.rs`.

1. Reuse verified bridge node identity and payout/job binding; propagate only the approved known profile. Keep the software bridge client distinct from `MiningMode::Pool`, which uses another wire/target convention and is outside this delivery.
2. Keep bridge endpoint loopback validation and one worker task. The optional `--bridge-node-oracle` is a test fixture: its verified node must reproduce the bridge job for the same payout and coinbase tag before the consensus target is searched.
3. In `NodeOracle::match_job`, compare `hash_override_nonce_time(header, 0, 0)` to job `pre_pow_hash`; preserve complete candidate header/root bytes. A nonmatching job must not gain the oracle's easier target. Reconnect retires the previous oracle connection.
4. Retain independent nonce-prefix reconstruction, lossless hash-word/timestamp transport, bounded job IDs, request-ID correlation, separate subscribe/set-extranonce behavior and the bridge target base tests. No target, nonce layout or PoW redesign accompanies QuHash.
5. Extend existing Stratum/private-daemon scenarios to candidate authorization, valid work submission, stale/duplicate job, changed nonce prefix, reconnect/reauthorization and lost node acknowledgement. A lost reply after real acceptance must not yield duplicate monetary credit.
6. Require exact node-observed block hash and subsequent accepted reward outpoint for any block claim. Bridge counters distinguish submitted/accepted/rejected/unanswered; accepted bridge share/submission alone proves neither consensus block acceptance nor a mature spendable reward.
7. Preserve baseline private-daemon tests `pq_stratum_wire_authorize_submit_and_reauthorize` and `pq_testnet_stratum_wire_authorize_submit_and_reauthorize`; add candidate selection through the same seam, retaining node verification on every replacement connection.

Future checks: `cargo test --release --locked -p miner-agent --bin miner-agent bridge::tests -- --nocapture`; `cargo test --release --locked -p kaspa-stratum-bridge --lib --bin stratum-bridge -- --nocapture`; then the profile-binding test binary described in N9. **Stop:** mismatched job accepted as canonical, identity bypass, stale work after reconnect, or share-success described as reward evidence. No physical device or remote bridge is activated by these cards.

## N6. Reconcile the independent reward ledger before wallet comparisons

**Paths:** `consensus/src/processes/coinbase.rs::{expected_coinbase_transaction,tests}`, `testing/integration/src/consensus_integration_tests.rs`, `bridge/tests/profile_binding.rs::reward_checkpoint`, `testing/fixtures/pq_emission_reference.py`.

1. Create/reuse a controlled DAG with distinct public covered miner destinations, accepted fee-paying transactions, a conflicting/unaccepted appearance and explicit blue/red/non-DAA classification. Freeze independent expected rows before calling the production builder.
2. Assert each eligible blue source pays its recorded script subsidy plus accepted fees, unless the total is zero. Excluded non-DAA blues produce no output. Eligible reds contribute subsidy plus accepted fees to one merging-miner output; non-DAA reds contribute fees only. Zero red aggregate creates no output.
3. Keep one row per source contribution plus separate resulting coinbase/outpoint rows. Assert exact output count, consensus order, recipient script/version and integer value; checking only the total misses ownership errors. Repeated raw appearances do not multiply accepted fees or receipt credit.
4. Record source block/destination/header DAA; accepting block or virtual context and branch; accepted fee txids/prevout values; subsidy and fees separately; resulting coinbase txid/output index/value/script; node `is_coinbase`/entry DAA; current checkpoint and expected present/spent state.
5. Compare independent nominal issuance to accepted reward effects and balances. Fees are redistributed revenue, not new issuance. Current payload subsidy need not equal the sum of that block's coinbase outputs. Genesis remains unfunded; no direct DB allocation/preallocation substitutes for real rewards.
6. Reuse `reward_ledger_filters_blues_and_preserves_red_contributions`, `reward_ledger_omits_zero_red_aggregate`, nominal subsidy boundary tests and `merged_reward_omits_zero_blue_without_shifting_fee_attribution`. Extend candidate coverage without changing expected economics.
7. Inspect `pq_emission_reference.py` before using it: current parser asserts `pq_devnet_params`, maturity 10 and fixed source patterns. C/N coordinate a producer-selected independent reference alongside old goldens; a devnet JSON relabeled as candidate is not an emission oracle.

Future commands:

```sh
cargo test --release --locked -p kaspa-consensus --lib processes::coinbase::tests -- --nocapture
cargo test --release --locked -p kaspa-testing-integration --lib consensus_integration_tests::merged_reward_omits_zero_blue_without_shifting_fee_attribution -- --exact --nocapture
```

**Acceptance:** independent source-to-effect rows match exact node outputs and accepted fee attribution at a declared checkpoint. **Stop:** wrong recipient, fee double count, omitted branch, non-PQ reward or unexplained issuance discrepancy; fix the first differing rule/effect before proceeding.

## N7. Prove maturity, ordinary payment and reorg with W

**Inputs:** N1/N6, candidate C signer/resource fixtures, Q rollback support and W ordinary wallet. W owns private custody, signed operations, restore and H4; N supplies authoritative reward/context evidence.

1. Track the actual reward outpoint, containing-header DAA `H`, UTXO entry DAA `E`, maturity `M` and validation point-of-view `Q` separately. The predicate is immature while `E + M > Q`; a displayed height, source header or wall-clock delay cannot replace these values.
2. Extend `pq_coinbase_maturity_at_entry_boundary_and_reacceptance` for actual candidate params. Existing test selects devnet, asserts `M=10` and checks the maturity helper with unsigned fixture inputs; it does not prove a real signed candidate reward spend.
3. In controlled independent contexts check `Q=E+M-1`, `E+M`, `E+M+1` without attempting to spend the same already-spent UTXO twice. Cover mempool virtual point of view and block-validation context; retain exact expected `ImmatureCoinbaseSpend` refusal.
4. With W, reject premature normal spend, then submit a supported 87 reward spend at actual maturity. Record full original signed bytes/hash, txid, actual accepting block/context, inputs, recipient/change outpoints, integer amounts, fee and all mass dimensions. Wait for exact acceptance, not merely spent inputs or RPC acknowledgement.
5. Relay to independent node directories, close the target historical checkpoint and compare reward/payment/change state there. Quiesce controlled production or redirect housekeeping rewards to a separate covered destination; explain any virtual-tail difference instead of forcing total balances to agree.
6. Force the existing controlled acceptance/reorg scenario, retain removed/replacement reward outpoints, re-read each entry DAA and recompute maturity. For removed funding, pending spend becomes unavailable; for reaccepted funding, re-evaluate eligibility and count the receipt once.
7. Reopen the private node and compare the same ledger/checkpoint. W then proves recovered ownership and ordinary change spend through its existing H4/supplement path. Hand public IDs/checkpoints to S for H5; N must not duplicate W's recovery or declare Services agreement from node-only tests.

Future component command: `cargo test --release --locked -p kaspa-consensus --lib processes::transaction_validator::tx_validation_in_utxo_context::tests::pq_coinbase_maturity_at_entry_boundary_and_reacceptance -- --exact --nocapture`. Pair with candidate `profile_binding` reorg and W receipts. **Stop:** stale entry score, premature spend, wrong actual acceptance, unexplained amount/fee, removed reward counted as available or recovered wallet mismatch.

## N8. Requalify unchanged startup/difficulty rules on the candidate

**Paths:** `consensus/src/processes/difficulty.rs::qualify_sampled_daa_cases`, `testing/fixtures/pq_startup_reference.py`, profile/genesis producer fixtures.

1. Take actual candidate genesis bits, sampling/window/minimum sizes, target interval, maturity and PoW settings from the approved tuple. N does not select replacements. New genesis/header bytes require new real PoW and producer vectors even when economic/rate rules stay fixed.
2. Preserve independent integer expected bits for insufficient samples, nominal rate, lower/higher hash-rate sensitivity, fast full window, stall and recovery. Do not compute expected target through the same difficulty manager or copy the old genesis hash/bits blindly.
3. Retain `pq_sampled_daa_stall_and_recovery` as devnet evidence and `pq_testnet_startup_target_and_sampled_daa` as Testnet2 evidence. Extend the existing helper/profile selection with fixed candidate references rather than changing old goldens.
4. In private runtime measure observed accepted blocks/DAA and hardware/threads against the configured rule; keep software benchmark, owner sensitivity assumptions and actual hash rate separate. Finite CPU pacing does not prove sustained 10 BPS or ASIC compatibility.
5. Check source emission schedule, zero premine, actual maturity and no PoW skip alongside the startup reference. Leave full-duration workload and full-depth recovery to integration's existing cards.

Future commands: `cargo test --release --locked -p kaspa-consensus --lib processes::difficulty::tests::pq_sampled_daa_stall_and_recovery -- --exact --nocapture` and the same command with `pq_testnet_startup_target_and_sampled_daa`. Run the separately reviewed candidate case too. **Stop:** absent independent reference, wrong selected params, PoW bypass, changed economics or zero-test output.

## N9. Produce H3 once and preserve its exact artifact lineage

**Paths:** `bridge/tests/profile_binding.rs::pq_profile_bridge_reopen_and_replacement`, `.github/workflows/mining-network.yml`, `testing/fixtures/{pq_mining_h3_handoff,test_pq_mining_h3_handoff}.py`, `wallet/e2e/{h3_producer.py,h4_from_artifact.sh}`.

1. Extend the existing retained-node producer for candidate H2/profile. Current test embeds devnet H2, asserts that network, and emits `qaspa.mining.h3-node.v1` under `QASPA_H3_ARTIFACT_DIR`; preserve the historical path as a separate fixture/run.
2. Produce real source block, later coinbase-producing block and distinct accepting block. Record canonical reward txid/index, value, `is_coinbase`, script/version, `E`, `H`, initial/accepting virtual DAA, `M` and `E+M`, plus payout/batch/backup digest/wallet source and trusted identity. Preserve decimal-string amount/score conventions.
3. Stop the original daemon completely before copying its directory. Reopen only a disposable exported copy and compare exact indexed reward/state on three nodes. Fresh `node-data` creation must fail on a stale capture directory; never merge two runs' snapshots.
4. Produce `h3/h3-receipt.json`, `h3/node-data/`, `h3/node-data.sha256`, `h3/receipt.sha256`, source/tree/input hashes, genesis report, public H2 projection under `corpus/` and binary/version hashes. Bind every retained file and exactly one profile marker to the receipt; exclude wallet material.
5. Adapt the existing converter using producer fixtures: it currently hardcodes `pq-devnet-1`, maturity 10, address byte `0x03`, script version 1 and admission 2. Do not infer any replacement number from “87”. Preserve closed known-profile validation, field/type/range checks, hash manifests and symlink/file-set refusal.
6. Expand `test_pq_mining_h3_handoff.py` with candidate valid and wrong profile/genesis/admission/payout/script/maturity/hash/marker/missing-extra-file failures; keep all legacy cases. Run `python3 -m unittest discover -s testing/fixtures -p test_pq_mining_h3_handoff.py -v` and `python3 -m unittest discover -s wallet/e2e/tests -p test_h3_producer.py -v`.
7. Offline future check is `python3 -B "$H3_DIR/pq_mining_h3_handoff.py" "$H3_DIR/h3-receipt.json" --check` after copying the exact converter and its dependency as the existing workflow does. It proves artifact consistency only; it does not prove node liveness or H4 spend.
8. For native private execution use `cargo test --release --locked -p kaspa-stratum-bridge --test profile_binding --no-run --message-format=json`, select the unique compiler-artifact executable, hash/preserve it, then invoke the named tests with `--exact --nocapture --test-threads=1` from `bridge/`, matching the workflow. Set `QASPA_H3_ARTIFACT_DIR` to a new absolute owned directory before the retained producer only.
9. Update applicable existing workflow selectors, source-input hashes, candidate fixture paths/profile log assertions and artifact names with integration. Retain pilot jobs and legacy root evidence. Do not hardcode baseline test counts as candidate counts or treat skipped required work as PASS.
10. H4's selector must see whole-run `Mining Network Baseline` success for the exact required SHA, then independently verify artifact provenance/manifest. Preserve `h3_producer.py` outcomes: 0 success; 10 absent; 11 still running; 12 terminal failure; 13 head changed; 14 API error. A watcher timeout is not producer failure or permission to start duplicate work.
11. Hand integration/W source/build/fixture hashes, run ID/attempt/conclusion, preserved binary hashes, H2 coverage reference, stopped-node snapshot, reward ledger and all exclusions. W owns resumed endpoints and H4; integration owns H3→H4/supplement→H5 final qualification on one source.

**Acceptance:** actual candidate retained-node producer, independent ledger/maturity evidence and offline tamper checks pass on the exact same source; full signed spend/recovery comes from W and joined H5 from S. **Stop:** lineage/head change, stale H2, mismatched marker/root, partial snapshot, missing files, unavailable acceptance/history or incomplete producer run. Preserve failed artifacts and rerun only the affected unproved phase. No public release readiness is inferred from H3 alone.
