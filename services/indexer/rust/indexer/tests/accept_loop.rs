//! The acceptance loop against a real PostgreSQL (I3.3; F16, F31, F34, F51, B13, Tβ01/Tβ05): the raw loop wakes
//! acceptance, every pass starts at the durable cursor, a wake-up during a pass is kept, a lost source names its
//! state, and SIGTERM makes at most one bounded final attempt. Ports of Python test_accepted_state_db.py,
//! test_recovery_db.py and test_shutdown.py cases at #55 befb5a13. Disposable database.
mod common;

use common::TestDb;
use common::chain::{h, hex_of, origin};
use common::plan::*;
use kaspa_rpc_core::{GetBlocksResponse, RpcBlock, RpcHash};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_indexer::blocks::fetch_blocks::{RawError, RawSource, RawTiming, RawWalk, SourceLost, run_raw};
use simply_kaspa_indexer::recovery::Retry;
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::{ChainAnswer, ChainSource};
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::{
    Applied, SHUTDOWN_ACCEPTANCE, accept_once, apply_delta, final_acceptance, run_acceptance,
};
use simply_kaspa_kaspad::manager::SourceState;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

const SPEND_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])];
const PAY_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY])];

/// getBlocks over the plan blocks the node has observed so far (Python PlanNode `getBlocksRequest`).
#[derive(Clone)]
struct PlanRaw {
    blocks: Arc<Mutex<HashMap<u8, RpcBlock>>>,
    observed: Arc<Mutex<Vec<u8>>>,
}

impl PlanRaw {
    fn new(observed: &[u8]) -> PlanRaw {
        PlanRaw { blocks: Arc::new(Mutex::new(plan())), observed: Arc::new(Mutex::new(observed.to_vec())) }
    }
    fn serve(&self, n: u8, block: Option<RpcBlock>) {
        if let Some(b) = block {
            self.blocks.lock().unwrap().insert(n, b);
        }
        self.observed.lock().unwrap().push(n);
    }
}

impl RawSource for PlanRaw {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        tokio::time::sleep(Duration::from_millis(5)).await;
        let (observed, blocks) = (self.observed.lock().unwrap().clone(), self.blocks.lock().unwrap().clone());
        // inclusive of low, as the node: from the history start (not an observed block) its own block comes first
        let page: Vec<RpcBlock> = match observed.iter().position(|n| h(*n) == low) {
            Some(from) => observed[from..].iter().map(|n| blocks[n].clone()).collect(),
            None => std::iter::once(origin(low.as_bytes()[0])).chain(observed.iter().map(|n| blocks[n].clone())).collect(),
        };
        Ok(GetBlocksResponse { block_hashes: page.iter().map(|b| b.header.hash).collect(), blocks: page })
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(self.observed.lock().unwrap().last().map(|n| h(*n)))
    }
}

/// The selected chain, shared with the test; each call counted. `gate`: the first call waits for it. `stall`: never
/// answers. `lose`: that many calls find no verified source. `delay`: before each answer.
#[derive(Clone)]
struct Chain {
    node: Arc<Mutex<PlanNode>>,
    calls: Arc<AtomicUsize>,
    gate: Option<Arc<Notify>>,
    stall: bool,
    lose: Arc<AtomicUsize>,
    delay: Duration,
}

impl Chain {
    fn new(chain: &[(u8, &[u8])]) -> Chain {
        let mut node = PlanNode::new();
        node.select(chain);
        Chain {
            node: Arc::new(Mutex::new(node)),
            calls: Default::default(),
            gate: None,
            stall: false,
            lose: Default::default(),
            delay: Duration::ZERO,
        }
    }
    fn select(&self, chain: &[(u8, &[u8])]) {
        self.node.lock().unwrap().select(chain);
    }
    fn asked(&self) -> Vec<RpcHash> {
        self.node.lock().unwrap().asked.clone()
    }
}

impl ChainSource for Chain {
    async fn chain_from(&mut self, start: RpcHash) -> Result<ChainAnswer, SourceLost> {
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        if let (0, Some(gate)) = (n, &self.gate) {
            gate.notified().await;
        }
        if self.stall {
            std::future::pending::<()>().await;
        }
        tokio::time::sleep(self.delay).await;
        if self.lose.load(Ordering::SeqCst) > 0 {
            self.lose.fetch_sub(1, Ordering::SeqCst);
            return Err(SourceLost::new(SourceState::Unavailable, "transport error"));
        }
        let mut node = self.node.lock().unwrap();
        node.asked.push(start);
        Ok(Ok(node.delta(start.as_bytes()[0])))
    }
}

fn fast() -> RawTiming {
    RawTiming {
        cluster_initial: 3600,
        cluster_synced: 1000, // never full: only idle polls and the queue age store
        idle_poll: Duration::from_millis(10),
        cluster_wait: Duration::from_millis(10),
        max_queue: Duration::from_millis(300),
        cluster_bytes: 256 << 20,
    }
}

/// The raw loop and the acceptance task with one wake-up, as `main` runs them.
struct Indexer {
    signal: SignalHandler,
    raw: tokio::task::JoinHandle<Result<(), RawError>>,
    acceptance: tokio::task::JoinHandle<Result<(), String>>,
}

fn start(w: &KaspaDbClient, raw: PlanRaw, chain: Chain) -> Indexer {
    let (signal, wake) = (SignalHandler::new(), Arc::new(Notify::new()));
    let raw = {
        let (w, signal, wake, mut raw) = (w.clone(), signal.clone(), wake.clone(), raw);
        tokio::spawn(async move {
            let mut walk = RawWalk::new(h(GENESIS), None);
            run_raw(&mut raw, &mut walk, &w, w.epoch(), &mapper(), &signal, fast(), &wake).await
        })
    };
    let acceptance = {
        let (w, mut chain) = (w.clone(), chain);
        tokio::spawn(async move { run_acceptance(&mut chain, &w, &wake, Retry::default()).await })
    };
    Indexer { signal, raw, acceptance }
}

impl Indexer {
    async fn stop(self) {
        self.signal.request_shutdown();
        self.raw.await.unwrap().unwrap();
        self.acceptance.abort();
        assert!(self.acceptance.await.unwrap_err().is_cancelled());
    }
}

async fn until_cursor(db: &TestDb, block: u8, bound: Duration) -> Duration {
    let t = Instant::now();
    while cursor(db).await != hex_of(block) {
        assert!(t.elapsed() < bound, "cursor {} is not {} within {bound:?}", cursor(db).await, hex_of(block));
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    t.elapsed()
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_final_payment_is_applied_within_the_flush_bound() {
    // a last payment needs no unrelated later blocks; with traffic that never leaves a poll idle and never fills a
    // cluster, the queue-age bound stores it, and the commit wakes acceptance
    for traffic in [false, true] {
        let (db, w) = bound().await;
        let (raw, chain) = (PlanRaw::new(&[B1, B2, B3]), Chain::new(PAY_CHAIN));
        let indexer = start(&w, raw.clone(), chain.clone());
        until_cursor(&db, B3, Duration::from_secs(10)).await;
        let feeder = traffic.then(|| {
            let raw = raw.clone();
            tokio::spawn(async move {
                for i in 0..40u8 {
                    tokio::time::sleep(Duration::from_millis(15)).await; // one new block per poll or so
                    raw.serve(30 + i, Some(pblock(30 + i, 10 + i as u64, B4, vec![ptx(180 + i, &[(1, MINER)], &[], true)])));
                }
            })
        });
        chain.select(SPEND_CHAIN);
        raw.serve(B4, None);
        let took = until_cursor(&db, B4, Duration::from_secs(10)).await;
        // the raw bound (age 300 ms + polls) plus one acceptance pass; generous for a debug build
        assert!(took < Duration::from_secs(2), "traffic {traffic}: {took:?}");
        assert_eq!(state(&db).await.balances.values().sum::<i64>(), 48_000);
        if let Some(f) = feeder {
            f.abort();
        }
        indexer.stop().await;
        db.drop().await;
    }
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_final_batch_below_threshold_reaches_accepted_state() {
    // five blocks never fill a cluster: the idle poll stores them and wakes acceptance, without later blocks
    let (db, w) = bound().await;
    let chain = [SPEND_CHAIN, &[(B5, &[LATE][..])]].concat();
    let indexer = start(&w, PlanRaw::new(&[B1, B2, B3, B4, B5]), Chain::new(&chain));
    until_cursor(&db, B5, Duration::from_secs(10)).await;
    indexer.stop().await;
    assert_eq!(incomplete(&db).await, "");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_in_memory_cursor_moves_only_after_commit() {
    // also Python test_crash_after_cursor_commit_attempt: every pass starts at the durable cursor
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    let mut chain = Chain::new(PAY_CHAIN);
    sqlx::raw_sql(
        "CREATE FUNCTION fail() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected at commit'; END $$; \
         CREATE CONSTRAINT TRIGGER fail_commit AFTER INSERT OR UPDATE ON vars DEFERRABLE INITIALLY DEFERRED FOR EACH ROW \
         WHEN (NEW.key = 'vspc_last_start_hash') EXECUTE FUNCTION fail()",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    match accept_once(&mut chain, &w).await {
        Err(RawError::Fatal(e)) => assert!(e.contains("acceptance commit failed"), "{e}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(state(&db).await.cursor, None);
    sqlx::raw_sql("DROP TRIGGER fail_commit ON vars").execute(&db.pool).await.unwrap();
    assert!(matches!(accept_once(&mut chain, &w).await.unwrap(), Applied::Prefix { cursor, .. } if cursor == hex_of(B3)));
    assert_eq!(chain.asked(), [h(GENESIS), h(GENESIS)]);

    // the unit commits but its acknowledgement is lost: the caller never sees the result
    chain.select(SPEND_CHAIN);
    let delta = chain.node.lock().unwrap().delta(B3);
    let _lost = apply_delta(&w, w.epoch(), &hex_of(B3), &Ok(delta.clone())).await;
    assert_eq!(accept_once(&mut chain, &w).await.unwrap(), Applied::Nothing { gap: String::new() });
    assert_eq!(chain.asked()[2], h(B4)); // resynced from the durable cursor, not the stale B3
    assert_eq!(apply_delta(&w, w.epoch(), &hex_of(B3), &Ok(delta)).await.unwrap(), Applied::Stale { durable: hex_of(B4) });
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_wake_up_during_a_pass_is_kept_not_dropped() {
    let (db, w) = bound().await;
    let gate = Arc::new(Notify::new());
    let mut chain = Chain::new(&[]); // a quiet tip: every pass is an empty success, nothing wakes itself
    chain.gate = Some(gate.clone());
    let wake = Arc::new(Notify::new());
    let task = {
        let (w, wake, mut chain) = (w.clone(), wake.clone(), chain.clone());
        tokio::spawn(async move { run_acceptance(&mut chain, &w, &wake, Retry::default()).await })
    };
    wake.notify_one();
    while chain.calls.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    for _ in 0..3 {
        wake.notify_one(); // raw commits while the pass waits on its RPC: coalesced into one more pass
    }
    gate.notify_one();
    // exactly one more pass: wait (bounded) for it, then make sure no third one follows (the bound only absorbs a
    // loaded machine; a dropped wake-up never reaches 2)
    let t = std::time::Instant::now();
    while chain.calls.load(Ordering::SeqCst) < 2 && t.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(chain.calls.load(Ordering::SeqCst), 2);
    task.abort();
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_lost_source_names_its_state_until_a_pass_applies() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    let chain = Chain::new(PAY_CHAIN);
    chain.lose.store(1, Ordering::SeqCst);
    let wake = Arc::new(Notify::new());
    let task = {
        let (w, wake, mut chain) = (w.clone(), wake.clone(), chain.clone());
        tokio::spawn(async move { run_acceptance(&mut chain, &w, &wake, Retry::default()).await })
    };
    wake.notify_one();
    let t = Instant::now();
    while var(&db, "coverage_acceptance").await.is_none() {
        assert!(t.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(incomplete(&db).await, "source_unavailable");
    assert_eq!(state(&db).await.cursor, None);
    wake.notify_one();
    until_cursor(&db, B3, Duration::from_secs(5)).await;
    assert_eq!(incomplete(&db).await, "");
    task.abort();
    db.drop().await;
}

async fn stopping(stall: bool, deadline: Duration) -> (Duration, usize, TestDb) {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    let mut chain = Chain::new(PAY_CHAIN);
    chain.stall = stall;
    chain.delay = Duration::from_millis(100);
    let wake = Arc::new(Notify::new());
    let running = {
        let (w, wake, mut chain) = (w.clone(), wake.clone(), chain.clone());
        tokio::spawn(async move { run_acceptance(&mut chain, &w, &wake, Retry::default()).await })
    };
    wake.notify_one(); // a pass is in flight when SIGTERM arrives
    while chain.calls.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    wake.notify_one(); // and another wake-up is pending behind it
    let t = Instant::now();
    final_acceptance(running, &mut chain, &w, deadline).await;
    let elapsed = t.elapsed();
    tokio::time::sleep(Duration::from_millis(300)).await; // nothing of the cancelled task runs on
    (elapsed, chain.calls.load(Ordering::SeqCst), db)
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_stalled_source_cannot_hold_shutdown_past_the_bound() {
    let (elapsed, calls, db) = stopping(true, Duration::from_millis(200)).await;
    assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
    assert_eq!(calls, 2); // the pass already in flight, then exactly one final attempt
    assert_eq!(state(&db).await.cursor, None);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_responsive_source_gets_exactly_one_final_attempt() {
    let (_, calls, db) = stopping(false, Duration::from_secs(5)).await;
    assert_eq!(calls, 2); // the in-flight pass is cancelled; the final one applies
    assert_eq!(state(&db).await.cursor, Some(hex_of(B3)));
    db.drop().await;
}

#[test]
fn test_the_bound_is_below_the_operator_stop_wait() {
    assert!(SHUTDOWN_ACCEPTANCE < Duration::from_secs(120));
}
