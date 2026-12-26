//! The address mapper and the history capabilities against a real PostgreSQL (I4.1/I4.2; F41-F45, F51). Ports of
//! Python test_recovery_db.py mapping and capability cases at #55 befb5a13; blocks are stored through the real raw unit
//! and accepted through the real acceptance unit. Expected mappings come from an independent oracle over the plan
//! (Python `Oracle.address_mapping`), not from the mapper's SQL. Every plan block also has a coinbase of its own (a
//! body always holds one), so literal counts differ from Python where noted. Disposable database.
mod common;

use common::TestDb;
use common::chain::hex_of;
use common::plan::*;
use kaspa_rpc_core::{RpcAddress, RpcHash, RpcScriptClass, RpcTransactionOutpoint};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_indexer::address_mapping::{MapperLimits, MappingPass, map_once, run_mapper};
use simply_kaspa_indexer::blocks::fetch_blocks::SourceLost;
use simply_kaspa_indexer::blocks::process_blocks::RawCluster;
use simply_kaspa_indexer::recovery::Retry;
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::{ChainAnswer, ChainSource, DbChain, fetch_delta};
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::{apply_delta, run_acceptance};
use simply_kaspa_kaspad::manager::SourceState;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::collections::{BTreeSet, HashMap};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Notify;

const PAY_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY])];
const SPEND_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])];
const LATE_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND]), (B5, &[LATE])];

type Pairs = BTreeSet<(String, String)>;

fn limits() -> MapperLimits {
    MapperLimits { idle: Duration::from_millis(10), ..MapperLimits::default() }
}

/// Independent oracle (Python `Oracle.address_mapping`): over the observed blocks, every transaction with the address
/// of each of its outputs and of each output its inputs spend, if that output was observed and has an address.
fn expected(names: &[u8]) -> Pairs {
    let plan = plan();
    let txs: Vec<_> = names.iter().flat_map(|n| plan[n].transactions.clone()).collect();
    let mut outputs: HashMap<RpcTransactionOutpoint, Option<String>> = HashMap::new();
    for t in &txs {
        let id = t.verbose_data.as_ref().unwrap().transaction_id;
        for (i, o) in t.outputs.iter().enumerate() {
            let address = o.verbose_data.as_ref().map(|v| v.script_public_key_address.to_string());
            outputs.insert(RpcTransactionOutpoint { transaction_id: id, index: i as u32 }, address);
        }
    }
    let mut pairs = Pairs::new();
    for t in &txs {
        let id = t.verbose_data.as_ref().unwrap().transaction_id.to_string();
        for o in &t.outputs {
            if let Some(v) = &o.verbose_data {
                pairs.insert((id.clone(), v.script_public_key_address.to_string()));
            }
        }
        for i in &t.inputs {
            if let Some(Some(a)) = outputs.get(&i.previous_outpoint) {
                pairs.insert((id.clone(), a.clone()));
            }
        }
    }
    pairs
}

async fn mapping(db: &TestDb) -> Pairs {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT transaction_id, address FROM tx_id_address_mapping").fetch_all(&db.pool).await.unwrap();
    rows.into_iter().collect()
}

/// One committed mapping pass (Python `mapping_pass`), then the stored mapping.
async fn pass(db: &TestDb, w: &KaspaDbClient, limits: MapperLimits) -> Pairs {
    map_once(w, limits).await.unwrap();
    mapping(db).await
}

async fn unresolved(db: &TestDb) -> Vec<i64> {
    serde_json::from_str(&var(db, "address_mapping_unresolved_input_ids").await.unwrap_or("[]".into())).unwrap()
}

async fn counter(db: &TestDb, key: &str) -> i64 {
    var(db, key).await.unwrap_or("0".into()).parse().unwrap()
}

async fn capabilities(db: &TestDb) -> serde_json::Value {
    serde_json::from_str(&var(db, "history_capabilities").await.unwrap()).unwrap()
}

fn pair(tx: u8, address_of: u8) -> (String, String) {
    (hex_of(tx), address(address_of))
}

/// The acceptance updater until the durable cursor stops moving (as in accept.rs).
async fn accept(db: &TestDb, w: &KaspaDbClient, chain: &[(u8, &[u8])], start: u8) {
    let mut node = PlanNode::new();
    node.start = start;
    node.select(chain);
    for _ in 0..20 {
        let before = cursor(db).await;
        let answer = fetch_delta(&mut node, &DbChain(w), RpcHash::from_str(&before).unwrap()).await.unwrap();
        apply_delta(w, w.epoch(), &before, &answer).await.unwrap();
        if cursor(db).await == before {
            return;
        }
    }
    panic!("acceptance did not settle");
}

/// A bound partial history starting at `start` (Python `initialize_chain_identity(..., False, expected_genesis=GENESIS)`).
async fn bound_partial(start: u8) -> (TestDb, KaspaDbClient) {
    let db = TestDb::current().await;
    common::set_vars(
        &db.pool,
        &[
            ("network_name", "test"),
            ("history_start_hash", &hex_of(start)),
            ("history_from_genesis", "false"),
            ("expected_genesis_hash", &hex_of(GENESIS)),
        ],
    )
    .await;
    let mut w = KaspaDbClient::new(&db.url, 4).await.unwrap();
    w.hold_writer_lock().await.unwrap();
    (db, w)
}

/// A trigger failing the n-th write of `key` with `errcode` (a sequence counts firings; it survives the rollback).
async fn fail_write_of(db: &TestDb, key: &str, nth: i64, errcode: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE SEQUENCE injected; CREATE FUNCTION inject() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
         IF nextval('injected') = {nth} THEN RAISE EXCEPTION 'injected' USING ERRCODE = '{errcode}'; END IF; RETURN NEW; END $$; \
         CREATE TRIGGER inject BEFORE INSERT OR UPDATE ON vars FOR EACH ROW WHEN (NEW.key = '{key}') EXECUTE FUNCTION inject();"
    )))
    .execute(&db.pool)
    .await
    .unwrap();
}

async fn drop_trigger(db: &TestDb) {
    sqlx::raw_sql("DROP TRIGGER inject ON vars").execute(&db.pool).await.unwrap();
}

/// By construction (no upstream mapper; the counters and the late-prevout pass are ports).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_missing_address_mapping_prerequisite() {
    let (db, w) = bound().await;
    // The spender is stored and passed by the input counter before the output it spends exists. It is not accepted
    // (its predecessor is not stored, so acceptance cannot reach it): tracked, but readiness is not held.
    ingest(&w, &[B3, B4]).await;
    let first = pass(&db, &w, limits()).await;
    assert_eq!(first, expected(&[B3, B4]));
    assert!(first.contains(&pair(SPEND, BOB)) && !first.contains(&pair(SPEND, ALICE)));
    assert_eq!(counter(&db, "last_id_counter_inputs").await, 1);
    assert_eq!((unresolved(&db).await, incomplete(&db).await), (vec![1], String::new()));

    // The pass storing that output can fail at its commit: nothing of it is kept, and the retry completes the mapping.
    ingest(&w, &[B1, B2]).await;
    let outputs_before = counter(&db, "last_id_counter_outputs").await;
    fail_write_of(&db, "last_id_counter_outputs", 1, "unique_violation").await;
    assert!(map_once(&w, limits()).await.is_err());
    drop_trigger(&db).await;
    assert_eq!((counter(&db, "last_id_counter_outputs").await, mapping(&db).await), (outputs_before, first));
    let recovered = pass(&db, &w, limits()).await;
    assert!(recovered.contains(&pair(SPEND, ALICE)));
    assert_eq!(recovered, expected(&[B1, B2, B3, B4]));
    assert_eq!((unresolved(&db).await, incomplete(&db).await), (vec![], String::new()));

    // An accepted spend of an output that a genesis-history index never stored is a real coverage gap.
    ingest(&w, &[B5]).await;
    accept(&db, &w, LATE_CHAIN, GENESIS).await;
    let late = pass(&db, &w, limits()).await;
    assert_eq!(&late - &recovered, BTreeSet::from([pair(LATE, DAVE), pair(155, MINER)])); // 155: B5's own coinbase
    assert_eq!(incomplete(&db).await, "address_mapping_unresolved_inputs");
    db.drop().await;

    // a clean replay of the same observations maps the same pairs and reports the same gap
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4, B5]).await;
    accept(&db, &w, LATE_CHAIN, GENESIS).await;
    assert_eq!(pass(&db, &w, limits()).await, late);
    assert_eq!(late, expected(&[B1, B2, B3, B4, B5]));
    assert_eq!(incomplete(&db).await, "address_mapping_unresolved_inputs");
    db.drop().await;
}

/// Python regression: on overflow only the lowest ids were kept while the input counter moved on, so the omitted
/// accepted input was forgotten. Limit 1: spend (input 1) is kept, late (input 2) is omitted. Mutation M-I4.1a (no
/// rescan boundary) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_unresolved_overflow_is_kept_until_the_omitted_inputs_are_reconciled() {
    let one = MapperLimits { unresolved: 1, ..limits() };
    let (db, w) = bound().await;
    ingest(&w, &[B4, B5]).await;
    pass(&db, &w, one).await;
    // neither spend nor late is accepted yet: late (input 2) is not kept but rescanned, and nothing pins readiness
    assert_eq!(unresolved(&db).await, vec![1]);
    assert_eq!(var(&db, "address_mapping_unresolved_rescan_from").await, Some("1".into()));
    assert_eq!(incomplete(&db).await, "");
    pass(&db, &w, one).await; // a pass without new inputs (each pass reads its state anew, as after a restart)
    assert_eq!((unresolved(&db).await, incomplete(&db).await), (vec![1], String::new()));

    // spend's predecessor arrives and late is accepted; the pass that resolves the kept id must still find late
    ingest(&w, &[B1, B2, B3]).await;
    accept(&db, &w, LATE_CHAIN, GENESIS).await;
    pass(&db, &w, one).await;
    assert_eq!(unresolved(&db).await, vec![2]);
    assert_eq!(incomplete(&db).await, "address_mapping_unresolved_inputs");
    assert_eq!(capabilities(&db).await["address_history"], "incomplete");
    pass(&db, &w, one).await;
    assert_eq!(incomplete(&db).await, "address_mapping_unresolved_inputs");
    assert_eq!(pass(&db, &w, one).await, expected(&[B1, B2, B3, B4, B5]));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_unresolved_overflow_clears_only_when_every_omitted_input_resolves() {
    let one = MapperLimits { unresolved: 1, ..limits() };
    let (db, w) = bound().await;
    ingest(&w, &[B4, B4B]).await; // spend and conflict (inputs 1 and 2) both wait for pay
    pass(&db, &w, one).await;
    assert_eq!((unresolved(&db).await, incomplete(&db).await), (vec![1], String::new())); // neither is accepted
    ingest(&w, &[B1, B2, B3]).await;
    accept(&db, &w, SPEND_CHAIN, GENESIS).await;
    pass(&db, &w, one).await;
    assert_eq!((unresolved(&db).await, incomplete(&db).await), (vec![], String::new()));
    assert_eq!(var(&db, "address_mapping_unresolved_rescan_from").await, Some(String::new()));
    assert_eq!(capabilities(&db).await["address_history"], "complete");
    assert_eq!(pass(&db, &w, one).await, expected(&[B1, B2, B3, B4, B4B]));
    db.drop().await;
}

/// A block may carry a transaction spending an output that never existed; it is never accepted. By construction.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_unaccepted_junk_spend_does_not_hold_readiness() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B7]).await;
    accept(&db, &w, &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B7, &[])], GENESIS).await;
    pass(&db, &w, limits()).await;
    let junk = unresolved(&db).await;
    assert_eq!(junk.len(), 1);
    for _ in 0..2 {
        assert_eq!(incomplete(&db).await, "");
        pass(&db, &w, limits()).await;
    }
    assert_eq!(unresolved(&db).await, junk); // still tracked, still not blocking
    assert_eq!(mapping(&db).await, expected(&[B1, B2, B3, B7]));
    db.drop().await;
}

/// By construction.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_partial_history_does_not_track_pre_history_predecessors() {
    let (db, w) = bound_partial(GENESIS).await;
    ingest(&w, &[B1, B2, B3, B4, B5]).await;
    accept(&db, &w, LATE_CHAIN, GENESIS).await;
    pass(&db, &w, limits()).await;
    assert_eq!((unresolved(&db).await, incomplete(&db).await), (vec![], String::new()));
    db.drop().await;
}

/// By construction: the mapping address is NOT NULL; an output without one is skipped, never stalls the counter.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_output_without_address_does_not_stall_the_mapping() {
    let (db, w) = bound().await;
    ingest(&w, &[B6]).await;
    let m = pass(&db, &w, limits()).await;
    assert_eq!(m, expected(&[B6]));
    assert!(m.contains(&pair(NONSTD, ALICE)));
    assert_eq!(counter(&db, "last_id_counter_outputs").await, 3); // B6's coinbase output + both nonstd outputs
    db.drop().await;
}

/// Batches of 1 (Python `LIMIT = 1`). Mutation M-I4.1b (no `address_mapping_behind` while counters lag) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_mapping_backlog_and_coverage_views_join_in_the_readiness_reason() {
    let single = MapperLimits { batch: 1, ..limits() };
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B3C]).await;
    // B3b is not stored but the later chain block B3c is (a gap, not tip lag): acceptance stops at B2
    accept(&db, &w, &[(B1, &[]), (B2, &[CB1]), (B3B, &[PAY]), (B3C, &[])], GENESIS).await;
    let first: MappingPass = map_once(&w, single).await.unwrap();
    assert!(!first.caught_up);
    assert_eq!(incomplete(&db).await, "missing_accepting_block,address_mapping_behind");
    let t = Instant::now();
    while map_once(&w, single).await.unwrap().gap == "address_mapping_behind" {
        assert!(t.elapsed() < Duration::from_secs(5));
    }
    assert_eq!(incomplete(&db).await, "missing_accepting_block");
    accept(&db, &w, PAY_CHAIN, GENESIS).await;
    assert_eq!(incomplete(&db).await, "");
    assert_eq!(mapping(&db).await, expected(&[B1, B2, B3, B3C]));
    db.drop().await;
}

/// Python regression (one SQLAlchemy Connection shared by threads): the mapper runs while raw clusters commit; each
/// writer checks ownership on its own connection. Here by construction (the lock session is never used after it is
/// taken); the test checks that concurrent mapping and raw commits lose nothing.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_overlapping_mapper_and_raw_writers_never_share_the_lock_connection() {
    let (db, w) = bound().await;
    let signal = SignalHandler::new();
    let mapper = {
        let (w, signal) = (w.clone(), signal.clone());
        tokio::spawn(async move { run_mapper(&w, &signal, MapperLimits { idle: Duration::ZERO, ..limits() }, Retry::default()).await })
    };
    for n in [B1, B2, B3, B4, B5] {
        ingest(&w, &[n]).await;
    }
    accept(&db, &w, LATE_CHAIN, GENESIS).await;
    signal.request_shutdown();
    mapper.await.unwrap().unwrap();
    assert_eq!(pass(&db, &w, limits()).await, expected(&[B1, B2, B3, B4, B5]));
    db.drop().await;
}

/// F51 guard (review X6): a stop sent before the mapper starts, or during its pause, ends it at once. Mutation
/// M-I4.2a (the flag checked before subscribing, and the pause not interruptible) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn the_mapper_stops_on_a_stop_request_sent_before_it_started_or_during_its_pause() {
    let (db, w) = bound().await;
    let early = SignalHandler::new();
    early.request_shutdown();
    run_mapper(&w, &early, limits(), Retry::default()).await.unwrap();
    assert_eq!(var(&db, "last_id_counter_inputs").await, None, "no pass after the stop");

    let signal = SignalHandler::new();
    let slow = MapperLimits { idle: Duration::from_secs(60), ..limits() };
    let mapper = {
        let (w, signal) = (w.clone(), signal.clone());
        tokio::spawn(async move { run_mapper(&w, &signal, slow, Retry::default()).await })
    };
    let t = Instant::now();
    while var(&db, "last_id_counter_inputs").await.is_none() {
        assert!(t.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await; // now in its 60 s pause
    let t = Instant::now();
    signal.request_shutdown();
    tokio::time::timeout(Duration::from_secs(2), mapper).await.expect("the mapper ignored the stop").unwrap().unwrap();
    assert!(t.elapsed() < Duration::from_secs(1));
    db.drop().await;
}

/// I3 follow-up classes for the mapper: a serialization failure is retried, a constraint violation ends the task.
/// Mutation M-I4.1c (every mapper failure fatal, Python's crash after three retries) fails the first part.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_transient_mapping_failure_is_retried_and_an_invariant_one_ends_the_mapper() {
    let quick = Retry { min: Duration::from_millis(10), max: Duration::from_millis(40) };
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    fail_write_of(&db, "last_id_counter_inputs", 1, "serialization_failure").await;
    let signal = SignalHandler::new();
    let mapper = {
        let (w, signal) = (w.clone(), signal.clone());
        tokio::spawn(async move { run_mapper(&w, &signal, limits(), quick).await })
    };
    let t = Instant::now();
    while mapping(&db).await != expected(&[B1, B2, B3, B4]) {
        assert!(!mapper.is_finished(), "a transient failure ended the mapper");
        assert!(t.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    signal.request_shutdown();
    mapper.await.unwrap().unwrap();
    db.drop().await;

    let (db, w) = bound().await;
    ingest(&w, &[B1, B2]).await;
    fail_write_of(&db, "last_id_counter_inputs", 1, "unique_violation").await;
    let err = tokio::time::timeout(Duration::from_secs(5), run_mapper(&w, &SignalHandler::new(), limits(), quick)).await.unwrap();
    assert!(err.unwrap_err().contains("injected"));
    assert_eq!(mapping(&db).await, BTreeSet::new(), "nothing of the failed pass is kept");
    db.drop().await;
}

/// By construction (capabilities are byte-identical to Python, vars.rs unit test); the whole chain of views here.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_genesis_backed_history_claims_every_capability() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    accept(&db, &w, SPEND_CHAIN, GENESIS).await;
    pass(&db, &w, limits()).await;
    assert_eq!(
        capabilities(&db).await,
        serde_json::json!({"history_start_hash": hex_of(GENESIS), "history_from_genesis": true,
            "accepted_transactions": "complete", "address_history": "complete",
            "current_funds": "indexed", "full_history_to_checkpoint": true})
    );
    assert_eq!(incomplete(&db).await, "");
    db.drop().await;
}

/// History from a pruning point (B2): cb1 and its reward output predate it. By construction.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_pruned_start_declares_its_range_and_never_invents_balances() {
    let (db, w) = bound_partial(B2).await;
    ingest(&w, &[B2, B3, B4]).await;
    accept(&db, &w, &[(B3, &[PAY]), (B4, &[SPEND])], B2).await;
    pass(&db, &w, limits()).await;
    let s = state(&db).await;
    assert_eq!(s.cursor, Some(hex_of(B4)));
    // the miner's spent pre-history output is neither an indexed balance nor a negative one
    assert_eq!(s.balances, [(address(BOB), 29_000), (address(MINER), 19_000)].into());
    assert!(!s.history.keys().any(|(a, t, input)| *a == address(MINER) && *t == hex_of(PAY) && *input));
    assert_eq!(
        capabilities(&db).await,
        serde_json::json!({"history_start_hash": hex_of(B2), "history_from_genesis": false,
            "accepted_transactions": "complete_in_range", "address_history": "complete_in_range",
            "current_funds": "unavailable", "full_history_to_checkpoint": false})
    );
    db.drop().await;
}

/// The selected chain, unless the source is lost (then `state`).
struct Archive {
    node: PlanNode,
    lost: Option<SourceState>,
}

impl ChainSource for Archive {
    async fn chain_from(&mut self, start: RpcHash) -> Result<ChainAnswer, SourceLost> {
        match self.lost {
            Some(state) => Err(SourceLost::new(state, "no verified endpoint serves the range")),
            None => self.node.chain_from(start).await,
        }
    }
}

/// Python parameterizes the endpoints (pruned primary, archive down/lagging/wrong chain/unknown); their
/// classification is I1.2. Here each resulting source state. By construction.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_unusable_archive_keeps_the_verified_index_and_cursor() {
    for lost in [
        SourceState::HistoryUnavailable,
        SourceState::Unavailable,
        SourceState::Lagging,
        SourceState::WrongChain,
        SourceState::UnknownIdentity,
    ] {
        let (db, w) = bound().await;
        ingest(&w, &[B1, B2, B3, B4]).await;
        accept(&db, &w, PAY_CHAIN, GENESIS).await;
        pass(&db, &w, limits()).await;
        let kept = (state(&db).await, mapping(&db).await);

        let mut node = PlanNode::new();
        node.select(SPEND_CHAIN);
        let wake = Arc::new(Notify::new());
        let task = {
            let (w, wake) = (w.clone(), wake.clone());
            let mut archive = Archive { node, lost: Some(lost) };
            tokio::spawn(async move { run_acceptance(&mut archive, &w, &wake, Retry::default()).await })
        };
        wake.notify_one();
        let reason = format!("source_{}", lost.as_str());
        let t = Instant::now();
        while incomplete(&db).await != reason {
            assert!(t.elapsed() < Duration::from_secs(5), "{reason}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        task.abort();
        assert_eq!((state(&db).await, mapping(&db).await), kept);
        let caps = capabilities(&db).await;
        assert_eq!(
            (caps["accepted_transactions"].as_str(), caps["current_funds"].as_str()),
            (Some("incomplete"), Some("unavailable"))
        );

        accept(&db, &w, SPEND_CHAIN, GENESIS).await; // a verified archive continues
        pass(&db, &w, limits()).await;
        assert_eq!(capabilities(&db).await["full_history_to_checkpoint"], true);
        assert_eq!(state(&db).await.cursor, Some(hex_of(B4)));
        db.drop().await;
    }
}

/// A mapper that never had a gap still records its coverage view (`coverage_address_mapping` = ""), so `/ready` lists
/// `address_mapping` as complete instead of omitting it. Mutation: writing the key only when it differs from the absent
/// value read as "" (the previous rule) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_covered_mapping_records_its_coverage_view_from_the_first_pass() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2]).await;
    assert_eq!(map_once(&w, limits()).await.unwrap().gap, "");
    let vars = db.vars().await;
    assert!(vars.contains(&("coverage_address_mapping".to_string(), Some(String::new()))), "{vars:?}");
    db.drop().await;
}

/// Independent review M2: inputs of transactions that are not accepted (a miner can merge any number spending outputs
/// that never existed) must not pin readiness through the retention limit, and one that is accepted later must still
/// be found. Limit 0 keeps nothing. Mutation: reporting the overflow for any id not kept (the previous rule) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn unaccepted_unresolved_inputs_beyond_the_limit_never_pin_readiness() {
    let none = MapperLimits { unresolved: 0, ..limits() };
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B7]).await; // B7: junk spends an output that never existed; never accepted
    accept(&db, &w, &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B7, &[])], GENESIS).await;
    for _ in 0..2 {
        pass(&db, &w, none).await;
        assert_eq!((unresolved(&db).await, incomplete(&db).await), (vec![], String::new()));
        assert_ne!(var(&db, "address_mapping_unresolved_rescan_from").await.unwrap_or_default(), "");
    }
    assert_eq!(capabilities(&db).await["address_history"], "complete");
    db.drop().await;

    // an accepted input that does not fit is still the overflow gap; one accepted only later is found by the rescan
    let (db, w) = bound().await;
    ingest(&w, &[B4, B5]).await;
    pass(&db, &w, none).await;
    assert_eq!(incomplete(&db).await, "");
    ingest(&w, &[B1, B2, B3]).await;
    accept(&db, &w, LATE_CHAIN, GENESIS).await;
    pass(&db, &w, none).await;
    assert_eq!(incomplete(&db).await, "address_mapping_unresolved_overflow");
    assert_eq!(capabilities(&db).await["address_history"], "incomplete");
    db.drop().await;
}

/// An old overflow boundary must resume in bounded pages, including after a rolled-back pass. Junk on
/// earlier pages must neither prevent progress to a later accepted input nor make readiness incomplete.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn overflow_recovery_advances_across_pages_and_revisits_later_acceptance() {
    const PROGRESS: &str = "address_mapping_unresolved_rescan_progress";
    let (db, w) = bound().await;
    let none = MapperLimits { unresolved: 0, ..limits() };
    let single = MapperLimits { batch: 1, ..none };
    ingest(&w, &[B4B, B7, B5, B4]).await;
    pass(&db, &w, none).await;
    assert_eq!(incomplete(&db).await, "");

    ingest(&w, &[B1, B2, B3]).await;
    accept(&db, &w, LATE_CHAIN, GENESIS).await;
    pass(&db, &w, single).await;
    assert_ne!(var(&db, PROGRESS).await.unwrap(), "");
    assert_ne!(incomplete(&db).await, "address_mapping_unresolved_overflow");

    let before = var(&db, PROGRESS).await;
    fail_write_of(&db, "last_id_counter_outputs", 1, "unique_violation").await;
    assert!(map_once(&w, single).await.is_err());
    assert_eq!(var(&db, PROGRESS).await, before);
    drop_trigger(&db).await;

    let mut saw_accepted_overflow = false;
    for _ in 0..20 {
        pass(&db, &w, single).await;
        saw_accepted_overflow |= incomplete(&db).await == "address_mapping_unresolved_overflow";
    }
    assert!(saw_accepted_overflow);
    assert_eq!(incomplete(&db).await, "address_mapping_unresolved_overflow");
    assert!(mapping(&db).await.contains(&pair(SPEND, ALICE))); // late output mapped despite zero retained IDs
    db.drop().await;
}

/// Older databases stored a count instead of retained IDs, with no overflow boundary.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn count_only_rebuild_resumes_without_a_legacy_overflow_boundary() {
    let (db, w) = bound().await;
    ingest(&w, &[B4B, B7, B5]).await;
    pass(&db, &w, limits()).await;
    sqlx::query("UPDATE vars SET value = '3' WHERE key = 'address_mapping_unresolved_input_ids'").execute(&db.pool).await.unwrap();
    let single = MapperLimits { batch: 1, ..limits() };
    pass(&db, &w, single).await;
    assert_eq!(unresolved(&db).await, vec![1]);
    pass(&db, &w, single).await;
    assert_eq!(unresolved(&db).await, vec![1, 2]);
    pass(&db, &w, single).await;
    assert_eq!(unresolved(&db).await, vec![1, 2, 3]);
    db.drop().await;
}

/// A rollback to a release without sweeps, then a new upgrade: the older release rescans everything itself and rewrites
/// the boundary, the retained ids or only the counter. The saved cursor must not skip the inputs it dropped.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_sweep_restarts_when_an_older_release_changed_the_state_in_between() {
    const RESCAN: &str = "address_mapping_unresolved_rescan_from";
    // (changed key, its value, retained ids and whether pages remain after the next pass); a stale cursor would read
    // input 3 as the last page in every case
    for (key, value, ids, sweeping) in [
        (RESCAN, "1", vec![1, 2], true),
        (RESCAN, "", vec![1, 2], true), // no boundary: a full sweep
        ("address_mapping_unresolved_input_ids", "[]", vec![1], true),
        ("last_id_counter_inputs", "2", vec![1, 2, 3], true),
    ] {
        let (db, w) = bound().await;
        ingest(&w, &[B4B, B7, B5]).await; // unresolved inputs 1, 2 and 3
        pass(&db, &w, MapperLimits { unresolved: 0, ..limits() }).await;
        assert_eq!(var(&db, RESCAN).await.unwrap(), "0");
        let single = MapperLimits { batch: 1, ..limits() };
        for _ in 0..2 {
            assert!(map_once(&w, single).await.unwrap().sweeping);
        }
        assert_eq!(unresolved(&db).await, vec![1, 2]);

        sqlx::query("UPDATE vars SET value = $2 WHERE key = $1").bind(key).bind(value).execute(&db.pool).await.unwrap();
        let next = map_once(&w, single).await.unwrap();
        assert_eq!((unresolved(&db).await, next.sweeping), (ids, sweeping), "{key} {value:?}");
        db.drop().await;
    }
}

/// The first release with sweeps saved its progress without `state`. An upgrade in the middle of such a sweep cannot tell
/// whether the cursor still holds, so it starts the sweep again instead of refusing the record.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_sweep_saved_without_a_state_restarts_and_completes() {
    const PROGRESS: &str = "address_mapping_unresolved_rescan_progress";
    let (db, w) = bound().await;
    ingest(&w, &[B4B, B7, B5]).await; // unresolved inputs 1, 2 and 3
    pass(&db, &w, MapperLimits { unresolved: 0, ..limits() }).await;
    let old = r#"{"after":2,"through":3,"next_from":null,"accepted_overflow":false}"#;
    common::set_vars(&db.pool, &[(PROGRESS, old)]).await;

    let single = MapperLimits { batch: 1, ..limits() };
    // with the overflow boundary, then without one (an interrupted count-only rebuild)
    for boundary in ["0", ""] {
        for (key, value) in
            [(PROGRESS, old), ("address_mapping_unresolved_rescan_from", boundary), ("address_mapping_unresolved_input_ids", "[]")]
        {
            sqlx::query("UPDATE vars SET value = $2 WHERE key = $1").bind(key).bind(value).execute(&db.pool).await.unwrap();
        }
        for (ids, sweeping) in [(vec![1], true), (vec![1, 2], true), (vec![1, 2, 3], false)] {
            let next = map_once(&w, single).await.unwrap();
            assert_eq!((unresolved(&db).await, next.sweeping), (ids, sweeping), "boundary {boundary:?}");
        }
        assert_eq!(var(&db, PROGRESS).await.unwrap(), "");
    }
    db.drop().await;
}

/// The idle pause is not spent between the pages of a sweep (Mutation: pausing `idle` after each page times out).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn the_mapper_does_not_wait_the_idle_pause_between_sweep_pages() {
    let (db, w) = bound().await;
    ingest(&w, &[B4B, B7, B5]).await;
    pass(&db, &w, MapperLimits { unresolved: 0, ..limits() }).await;
    let signal = SignalHandler::new();
    let task = {
        let (w, signal) = (w.clone(), signal.clone());
        let slow = MapperLimits { batch: 1, idle: Duration::from_secs(10), ..limits() };
        tokio::spawn(async move { run_mapper(&w, &signal, slow, Retry::default()).await })
    };
    let t = Instant::now();
    while unresolved(&db).await != vec![1, 2, 3] {
        assert!(t.elapsed() < Duration::from_secs(5), "the sweep waits for the idle pause");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    task.abort();
    db.drop().await;
}

/// The longest output address a node serves: a raw ML-DSA-44 key (1312 bytes) under the longest regular prefix
/// (`extract_script_pub_key_address` refuses raw keys under qaspa-dev1 and every class under the stealth prefixes).
fn longest_address() -> RpcAddress {
    let prefix = TryFrom::try_from("kaspatest").unwrap();
    let version = TryFrom::try_from("PubKeyMLDSA").unwrap();
    RpcAddress::new(prefix, version, &[7; 1312])
}

async fn rows_with(db: &TestDb, table: &str, column: &str, address: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table} WHERE {column} = $1")))
        .bind(address)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

/// Migration 005: alice's address replaced by the longest one a node serves is stored whole in every address column
/// the writer fills: the output (raw unit), the UTXO and both history rows (acceptance: received in pay, spent in
/// spend) and the mapping of both transactions. Under 004's VARCHAR(128) the raw commit fails ("value too long").
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn the_longest_node_address_is_stored_whole_in_every_address_column() {
    let long = longest_address().to_string();
    assert_eq!(long.len(), 2119, "kaspatest: + Bech32 of the version byte and the key + checksum");
    let mut blocks = plan();
    for o in blocks.values_mut().flat_map(|b| &mut b.transactions).flat_map(|t| &mut t.outputs) {
        if let Some(v) = o.verbose_data.as_mut().filter(|v| v.script_public_key_address.to_string() == address(ALICE)) {
            (v.script_public_key_type, v.script_public_key_address) = (RpcScriptClass::PubKeyMLDSA, longest_address());
        }
    }
    let (db, w) = bound().await;
    let (m, mut cluster) = (mapper(), RawCluster::default());
    for n in [B1, B2, B3, B4] {
        cluster.add_block(&m, &blocks[&n]).unwrap();
    }
    cluster.commit(&w, w.epoch()).await.unwrap();
    assert_eq!(rows_with(&db, "tx_outputs", "script_public_key_address", &long).await, 1);

    accept(&db, &w, PAY_CHAIN, GENESIS).await;
    assert_eq!(rows_with(&db, "utxos", "address", &long).await, 1);
    accept(&db, &w, SPEND_CHAIN, GENESIS).await;
    assert_eq!(rows_with(&db, "utxos", "address", &long).await, 0, "spent");
    let history: Vec<(String, bool, i64)> =
        sqlx::query_as("SELECT transaction_id, is_input, amount FROM address_tx WHERE address = $1 ORDER BY is_input")
            .bind(&long)
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(history, vec![(hex_of(PAY), false, 30_000), (hex_of(SPEND), true, 30_000)]);

    map_once(&w, limits()).await.unwrap();
    let mapped: BTreeSet<String> = mapping(&db).await.into_iter().filter(|(_, a)| *a == long).map(|(t, _)| t).collect();
    assert_eq!(mapped, [hex_of(PAY), hex_of(SPEND)].into());
    db.drop().await;
}
