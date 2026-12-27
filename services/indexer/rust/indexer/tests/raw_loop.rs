//! The raw loop against a real PostgreSQL: flush bounds, shutdown, source loss and the header-only gap (F14, F16,
//! F17, F51, B08, Tβ01; Python test_recovery_db.py raw cases and test_shutdown.py at #55 140ec102).
mod common;

use common::TestDb;
use common::chain::{block, h, header_only, hex_of, tx};
use kaspa_rpc_core::{GetBlocksResponse, RpcBlock, RpcHash};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_indexer::blocks::fetch_blocks::{RawError, RawSource, RawTiming, RawWalk, SourceLost, run_raw};
use simply_kaspa_indexer::vars::raw_start;
use simply_kaspa_kaspad::manager::SourceState;
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn page(blocks: Vec<RpcBlock>) -> GetBlocksResponse {
    GetBlocksResponse { block_hashes: blocks.iter().map(|b| b.header.hash).collect(), blocks }
}

fn full(n: u8) -> RpcBlock {
    block(n, &[n.saturating_sub(1)], vec![tx(n, true, b"", &[])])
}

fn chain(range: std::ops::RangeInclusive<u8>) -> Vec<RpcBlock> {
    range.map(full).collect()
}

/// Queued pages, then (unless `hang`) idle polls forever, or a request that never answers.
struct Feed {
    pages: VecDeque<Result<GetBlocksResponse, SourceLost>>,
    lows: Arc<Mutex<Vec<RpcHash>>>,
    tip: Option<RpcHash>,
    hang: bool,
    delay: Duration,
}

fn feed(pages: Vec<Result<GetBlocksResponse, SourceLost>>) -> Feed {
    Feed { pages: pages.into(), lows: Default::default(), tip: None, hang: false, delay: Duration::ZERO }
}

impl RawSource for Feed {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        self.lows.lock().unwrap().push(low);
        tokio::time::sleep(self.delay).await;
        match self.pages.pop_front() {
            Some(p) => p,
            None if self.hang => std::future::pending().await,
            None => Ok(page(vec![full(low.as_bytes()[0])])), // an idle poll: the node answers with low alone
        }
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(self.tip)
    }
}

/// Endless traffic: every page names one new block after `low`, so the walk never sees an idle poll.
struct Busy;

impl RawSource for Busy {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        tokio::time::sleep(Duration::from_millis(20)).await;
        let n = low.as_bytes()[0];
        Ok(page(vec![full(n), full(n + 1)]))
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(None)
    }
}

fn fast() -> RawTiming {
    RawTiming {
        cluster_initial: 3600,
        cluster_synced: 5,
        idle_poll: Duration::from_millis(10),
        cluster_wait: Duration::from_millis(10),
        max_queue: Duration::from_secs(10),
        cluster_bytes: 256 << 20,
    }
}

async fn writer(db: &TestDb) -> KaspaDbClient {
    let mut c = KaspaDbClient::new(&db.url, 4).await.unwrap();
    c.hold_writer_lock().await.unwrap();
    c
}

fn mapper() -> KaspaDbMapper {
    KaspaDbMapper::new()
}

async fn stored(db: &TestDb) -> Vec<String> {
    sqlx::query_scalar("SELECT hash FROM blocks ORDER BY daa_score").fetch_all(&db.pool).await.unwrap()
}

async fn var(db: &TestDb, key: &str) -> Option<String> {
    db.vars().await.into_iter().find(|(k, _)| k == key).and_then(|(_, v)| v)
}

/// Run the raw loop in the background from `start`.
fn spawn<S: RawSource + 'static>(
    mut source: S,
    w: KaspaDbClient,
    signal: SignalHandler,
    timing: RawTiming,
    start: u8,
) -> tokio::task::JoinHandle<Result<(), RawError>> {
    tokio::spawn(async move {
        let mut walk = RawWalk::new(h(start), None);
        run_raw(&mut source, &mut walk, &w, w.epoch(), &mapper(), &signal, timing, &tokio::sync::Notify::new()).await
    })
}

/// Wait (bounded) until the stored blocks satisfy `done`.
async fn until(db: &TestDb, bound: Duration, done: impl Fn(&[String]) -> bool) -> Duration {
    let t = Instant::now();
    while !done(&stored(db).await) {
        assert!(t.elapsed() < bound, "not stored within {bound:?}: {:?}", stored(db).await);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    t.elapsed()
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_idle_tail_is_stored_without_later_blocks() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    // a fresh start, three blocks (far below a cluster), then a quiet tip: no later block ever arrives
    let source = feed(vec![Ok(page(chain(1..=3))), Ok(page(chain(3..=3)))]);
    let lows = source.lows.clone();
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 3).await;
    assert_eq!(var(&db, "raw_last_block_hash").await, Some(hex_of(3)));
    assert_eq!(var(&db, "vspc_last_start_hash").await, None); // no acceptance involved: raw does not wait for it
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    assert_eq!(lows.lock().unwrap()[..2], [h(1), h(3)]);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_final_payment_is_applied_within_the_flush_bound() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    // steady traffic never gives an idle poll and never fills a cluster: the oldest staged block's age stores it
    let timing = RawTiming { max_queue: Duration::from_millis(300), ..fast() };
    let task = spawn(Busy, writer(&db).await, signal.clone(), timing, 1);
    let took = until(&db, Duration::from_secs(5), |s| !s.is_empty()).await;
    assert!(took < Duration::from_secs(2), "{took:?}");
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_full_cluster_is_stored_without_an_idle_poll() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    let mut source = feed(vec![Ok(page(chain(1..=6)))]);
    source.tip = Some(h(1)); // synced at the tip: clusters of two
    source.hang = true; // and the next request never answers
    let task = spawn(source, writer(&db).await, signal.clone(), RawTiming { cluster_synced: 2, ..fast() }, 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 6).await;
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    db.drop().await;
}

/// A page that grew while the index was behind costs one transaction, not one per `cluster_synced` blocks: with those the
/// index fell further behind on a slow disk as soon as blocks came faster than it could commit.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_page_at_the_tip_is_stored_in_one_transaction() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    let mut source = feed(vec![Ok(page(chain(1..=1))), Ok(page(chain(1..=61)))]);
    source.tip = Some(h(1)); // synced by the first page, before the long one
    source.hang = true;
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 61).await;
    let transactions: i64 = sqlx::query_scalar("SELECT count(DISTINCT xmin::text) FROM blocks").fetch_one(&db.pool).await.unwrap();
    assert!(transactions <= 2, "61 blocks were stored in {transactions} transactions");
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    db.drop().await;
}

/// Independent review, second pass M1: a backfill cluster is stored once its staged bytes reach the bound, long before
/// 3600 blocks (full pq-devnet blocks would be gigabytes). Mutation: dropping the byte bound leaves the six blocks
/// staged (no idle poll, the next request hangs, the queue age is 10 s) and fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_cluster_is_stored_once_its_staged_bytes_reach_the_bound() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    let mut source = feed(vec![Ok(page(chain(1..=6)))]);
    source.hang = true; // backfill (not synced): the cluster size is 3600 blocks, and the next request never answers
    let task = spawn(source, writer(&db).await, signal.clone(), RawTiming { cluster_bytes: 1, ..fast() }, 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 6).await;
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_shutdown_stores_the_staged_cluster_while_a_request_is_in_flight() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    let mut source = feed(vec![Ok(page(chain(1..=3)))]);
    source.hang = true;
    let lows = source.lows.clone();
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    while lows.lock().unwrap().len() < 2 {
        tokio::time::sleep(Duration::from_millis(5)).await; // the second request is in flight
    }
    assert_eq!(stored(&db).await, Vec::<String>::new()); // staged only
    signal.request_shutdown();
    tokio::time::timeout(Duration::from_secs(5), task).await.expect("stop is bounded").unwrap().unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1), hex_of(2), hex_of(3)]);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_source_loss_drops_staged_work_and_resumes_from_the_durable_cursor() {
    let db = TestDb::current().await;
    common::set_vars(
        &db.pool,
        &[("network_name", "kaspa-devnet"), ("history_start_hash", &hex_of(1)), ("history_from_genesis", "true")],
    )
    .await;
    let w = writer(&db).await;
    let lost = SourceLost::new(SourceState::Unavailable, "stream failed");
    let source = feed(vec![Ok(page(chain(1..=3))), Err(lost.clone())]);
    match spawn(source, w.clone(), SignalHandler::new(), fast(), 1).await.unwrap() {
        Err(RawError::Source(e)) => assert_eq!(e, lost),
        other => panic!("expected the lost source, got {other:?}"),
    }
    assert_eq!(stored(&db).await, Vec::<String>::new()); // blocks staged from the lost source are not stored
    // the walk resumes from the durable cursor, never from raw progress
    let mut c = db.pool.acquire().await.unwrap();
    assert_eq!(raw_start(&mut c).await.unwrap(), (h(1), None));
    let source = feed(vec![Ok(page(chain(1..=3)))]);
    let signal = SignalHandler::new();
    let task = spawn(source, w.clone(), signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 3).await;
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    assert_eq!(var(&db, "raw_last_block_hash").await, Some(hex_of(3)));
    assert_eq!(raw_start(&mut c).await.unwrap(), (h(1), None));
    sqlx::query("INSERT INTO vars (key, value) VALUES ('vspc_last_start_hash', $1)").bind(hex_of(2)).execute(&db.pool).await.unwrap();
    assert_eq!(raw_start(&mut c).await.unwrap(), (h(2), None));
    // a partial history names its start as the anchor whose body lies before the range
    sqlx::query("UPDATE vars SET value = 'false' WHERE key = 'history_from_genesis'").execute(&db.pool).await.unwrap();
    sqlx::query("INSERT INTO vars (key, value) VALUES ('expected_genesis_hash', $1)").bind(hex_of(0)).execute(&db.pool).await.unwrap();
    assert_eq!(raw_start(&mut c).await.unwrap(), (h(2), Some(h(1))));
    drop(c);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_header_only_body_is_not_archived_and_is_recovered_with_its_exact_appearances() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    let pay = tx(30, false, b"\x07", &[(1, 0)]);
    let b2 = block(2, &[1], vec![tx(2, true, b"", &[]), pay.clone()]);
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), pay]);
    let gap = || page(vec![full(1), header_only(b2.clone()), b3.clone()]);
    let mut source = feed(vec![Ok(gap()), Ok(gap())]);
    source.hang = true;
    let lows = source.lows.clone();
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 1).await; // the prefix before the gap is stored
    while lows.lock().unwrap().len() < 3 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1)]); // nothing at or after the header-only block
    assert_eq!(lows.lock().unwrap()[..3], [h(1), h(1), h(1)]); // low_hash did not move past it
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(2)));
    assert_eq!(var(&db, "coverage_acceptance").await.as_deref(), Some("raw_body_unavailable"));
    assert!(var(&db, "index_incomplete_reason").await.unwrap().contains("raw_body_unavailable"));

    // the source serves the body again: the block and both appearances of pay are stored, the raw gap is cleared
    let signal = SignalHandler::new();
    let source = feed(vec![Ok(page(vec![full(1), b2, b3]))]);
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 3).await;
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    let appearances: Vec<String> =
        sqlx::query_scalar("SELECT block_hash FROM transaction_blocks WHERE transaction_id = $1 ORDER BY 1")
            .bind(hex_of(30))
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(appearances, vec![hex_of(2), hex_of(3)]);
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(String::new()));
    db.drop().await;
}

/// Review 4915100562 against the database: an empty page, a page without the low hash and a page repeating a hash
/// end the walk as a lost source before anything is staged; no block row and no metadata (cursor, raw progress,
/// coverage) is written, so nothing claims a healthy index from them.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_malformed_page_stores_nothing_and_claims_no_coverage() {
    let mut repeated = page(vec![full(1), full(2), full(3)]);
    repeated.block_hashes[2] = h(2);
    repeated.blocks[2] = full(2);
    for bad in [page(vec![]), page(vec![full(2), full(3)]), repeated] {
        let db = TestDb::current().await;
        let before = (db.snapshot().await, db.vars().await);
        let task = spawn(feed(vec![Ok(bad)]), writer(&db).await, SignalHandler::new(), fast(), 1);
        // bounded: an invalid page taken for an idle poll would keep the walk polling forever
        match tokio::time::timeout(Duration::from_secs(5), task).await.expect("the walk ended on the invalid page").unwrap() {
            Err(RawError::Source(e)) => assert!(e.reason.starts_with("invalid getBlocks response"), "{e}"),
            other => panic!("expected a lost source, got {other:?}"),
        }
        assert_eq!(stored(&db).await, Vec::<String>::new());
        assert_eq!((db.snapshot().await, db.vars().await), before);
        db.drop().await;
    }
}

/// Endpoint A answers every page from `a` (then idle pages); each other verified endpoint in `others` answers the
/// same page once, after a page of A left a required body missing (`page_elsewhere`, review 4915054214).
struct Endpoints {
    a: VecDeque<GetBlocksResponse>,
    others: Vec<GetBlocksResponse>,
    asked: usize,
    lows: Arc<Mutex<Vec<RpcHash>>>,
    elsewhere: Arc<Mutex<usize>>,
    /// Blocks a verified endpoint serves by hash (`getBlock`); none unless set.
    archive: Vec<RpcBlock>,
    /// If set, A answers getBlocks(low) with the page starting at low (a node's bounded pages), else an idle page.
    by_low: Vec<GetBlocksResponse>,
    lookups: Arc<Mutex<Vec<RpcHash>>>,
}

impl Endpoints {
    fn new(a: Vec<GetBlocksResponse>, others: Vec<GetBlocksResponse>) -> Endpoints {
        Endpoints {
            a: a.into(),
            others,
            asked: 0,
            lows: Default::default(),
            elsewhere: Default::default(),
            archive: vec![],
            by_low: vec![],
            lookups: Default::default(),
        }
    }
}

impl RawSource for Endpoints {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        self.lows.lock().unwrap().push(low);
        self.asked = 0;
        if !self.by_low.is_empty() {
            return Ok(self
                .by_low
                .iter()
                .find(|p| p.block_hashes[0] == low)
                .cloned()
                .unwrap_or_else(|| page(vec![full(low.as_bytes()[0])])));
        }
        Ok(self.a.pop_front().unwrap_or_else(|| page(vec![full(low.as_bytes()[0])])))
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(None)
    }
    async fn page_elsewhere(&mut self, _low: RpcHash) -> Result<Option<GetBlocksResponse>, SourceLost> {
        *self.elsewhere.lock().unwrap() += 1;
        self.asked += 1;
        Ok(self.others.get(self.asked - 1).cloned())
    }
    async fn block(&mut self, hash: RpcHash) -> Result<Option<RpcBlock>, SourceLost> {
        self.lookups.lock().unwrap().push(hash);
        Ok(self.archive.iter().find(|b| b.header.hash == hash).cloned())
    }
}

async fn appearances(db: &TestDb, tx: u8) -> Vec<String> {
    sqlx::query_scalar("SELECT block_hash FROM transaction_blocks WHERE transaction_id = $1 ORDER BY 1")
        .bind(hex_of(tx))
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

/// Review 4915054214 (a): pruned A serves block 2 header-only, archival B serves it in full. The body is stored from B
/// with both appearances of `pay`, and no raw gap is recorded. Fails without `page_elsewhere` in the walk (A's gap is
/// recorded and nothing at or after block 2 is stored).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_body_missing_on_one_verified_source_is_read_from_another() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    let pay = tx(30, false, b"\x07", &[(1, 0)]);
    let b2 = block(2, &[1], vec![tx(2, true, b"", &[]), pay.clone()]);
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), pay]);
    let pruned = page(vec![full(1), header_only(b2.clone()), b3.clone()]);
    let source = Endpoints::new(vec![pruned], vec![page(vec![full(1), b2, b3])]);
    let elsewhere = source.elsewhere.clone();
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 3).await;
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1), hex_of(2), hex_of(3)]);
    assert_eq!(appearances(&db, 30).await, vec![hex_of(2), hex_of(3)]);
    assert_eq!(var(&db, "raw_body_unavailable_block").await, None);
    assert_ne!(var(&db, "coverage_acceptance").await.as_deref(), Some("raw_body_unavailable"));
    assert_eq!(*elsewhere.lock().unwrap(), 1);
    db.drop().await;
}

/// Review 4915054214 (b): every verified source serves block 2 header-only. The gap is recorded, low_hash does not move
/// past it and nothing at or after it is stored (no appearance of `pay`).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_body_missing_on_every_verified_source_stays_a_gap() {
    let db = TestDb::current().await;
    let signal = SignalHandler::new();
    let pay = tx(30, false, b"\x07", &[(1, 0)]);
    let b2 = block(2, &[1], vec![tx(2, true, b"", &[]), pay.clone()]);
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), pay]);
    let pruned = || page(vec![full(1), header_only(b2.clone()), b3.clone()]);
    let source = Endpoints::new(vec![pruned(), pruned()], vec![pruned(), pruned()]);
    let (lows, elsewhere) = (source.lows.clone(), source.elsewhere.clone());
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 1).await;
    while lows.lock().unwrap().len() < 3 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1)]);
    assert_eq!(lows.lock().unwrap()[..3], [h(1), h(1), h(1)]);
    assert_eq!(appearances(&db, 30).await, Vec::<String>::new());
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(2)));
    assert_eq!(var(&db, "coverage_acceptance").await.as_deref(), Some("raw_body_unavailable"));
    // both other endpoints were asked for each gap page, and then no more (bounded)
    assert!(*elsewhere.lock().unwrap() >= 6, "{}", elsewhere.lock().unwrap());
    db.drop().await;
}

/// Review 4915559065: B is verified and same-chain but its page omits block 2 (its own sink and anticone): a complete
/// page without the missing body does not discharge A's gap. The gap is recorded, low_hash stays, block 5 of B's page
/// is not taken in A's place and the duplicate appearances of `pay` are not lost. After a restart, a source serving
/// block 2's body closes the gap with both exact appearances. Fails on 1d07634b (B's page replaced A's: blocks 1 and
/// 5 were stored, no gap was recorded and the walk moved on to 5).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_page_that_omits_the_missing_block_never_discharges_its_gap() {
    let db = TestDb::current().await;
    let pay = tx(30, false, b"\x07", &[(1, 0)]);
    let b2 = block(2, &[1], vec![tx(2, true, b"", &[]), pay.clone()]);
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), pay]);
    let b5 = block(5, &[1], vec![tx(5, true, b"", &[])]);
    let pruned = || page(vec![full(1), header_only(b2.clone()), b3.clone()]);

    let signal = SignalHandler::new();
    let source = Endpoints::new(vec![pruned(), pruned()], vec![page(vec![full(1), b5])]);
    let lows = source.lows.clone();
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| !s.is_empty()).await;
    while lows.lock().unwrap().len() < 3 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1)]);
    assert_eq!(lows.lock().unwrap()[..3], [h(1), h(1), h(1)]);
    assert_eq!(appearances(&db, 30).await, Vec::<String>::new());
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(2)));
    assert_eq!(var(&db, "coverage_acceptance").await.as_deref(), Some("raw_body_unavailable"));

    // restart: A is still pruned, another source now serves block 2 in full
    let signal = SignalHandler::new();
    let source = Endpoints::new(vec![pruned()], vec![page(vec![full(1), b2, b3])]);
    let task = spawn(source, writer(&db).await, signal.clone(), fast(), 1);
    until(&db, Duration::from_secs(5), |s| s.len() == 3).await;
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1), hex_of(2), hex_of(3)]);
    assert_eq!(appearances(&db, 30).await, vec![hex_of(2), hex_of(3)]);
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(String::new()));
    db.drop().await;
}

/// Review 4915559065, across a restart (#55 7e3ff1a3 keeps the owed hash in `raw_body_unavailable_block`): the body
/// reported missing before the restart is still owed. A page that omits the block (here A's own next page, listing
/// block 5 instead) stages nothing, block 5 is not stored and low_hash stays; only a page with block 2's body clears it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_owed_body_survives_a_restart_and_a_page_that_omits_it() {
    let db = TestDb::current().await;
    // a bound genesis-backed index from block 1, as raw_pass (the restart path) reads it
    let one = hex_of(1);
    let binding = [("network_name", "kaspa-devnet"), ("history_start_hash", one.as_str()), ("history_from_genesis", "true")];
    common::set_vars(&db.pool, &[binding.as_slice(), &[("expected_genesis_hash", one.as_str())]].concat()).await;
    let pay = tx(30, false, b"\x07", &[(1, 0)]);
    let b2 = block(2, &[1], vec![tx(2, true, b"", &[]), pay.clone()]);
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), pay]);
    let b5 = block(5, &[1], vec![tx(5, true, b"", &[])]);
    let run = |pages: Vec<GetBlocksResponse>, polls: usize| {
        let db = &db;
        async move {
            let signal = SignalHandler::new();
            let source = Endpoints::new(pages, vec![]);
            let lows = source.lows.clone();
            // the restarted walk loads what is owed from the database (raw_pass), as main does
            let w = writer(db).await;
            let task = {
                let signal = signal.clone();
                let mut source = source;
                tokio::spawn(async move {
                    simply_kaspa_indexer::blocks::fetch_blocks::raw_pass(
                        &mut source,
                        &w,
                        &mapper(),
                        &signal,
                        fast(),
                        &tokio::sync::Notify::new(),
                    )
                    .await
                })
            };
            while lows.lock().unwrap().len() < polls && !task.is_finished() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            signal.request_shutdown();
            task.await.unwrap().unwrap();
            lows.lock().unwrap().clone()
        }
    };
    run(vec![page(vec![full(1), header_only(b2.clone()), b3.clone()])], 3).await;
    assert_eq!((stored(&db).await, var(&db, "raw_body_unavailable_block").await), (vec![hex_of(1)], Some(hex_of(2))));
    let lows = run(vec![page(vec![full(1), b5.clone()]), page(vec![full(1), b5])], 3).await;
    assert_eq!(stored(&db).await, vec![hex_of(1)]); // block 5 is not taken in place of the owed block 2
    assert!(lows.iter().all(|l| *l == h(1)), "{lows:?}");
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(2)));
    assert_eq!(appearances(&db, 30).await, Vec::<String>::new());
    run(vec![page(vec![full(1), b2, b3])], 3).await;
    assert_eq!(stored(&db).await, vec![hex_of(1), hex_of(2), hex_of(3)]);
    assert_eq!(appearances(&db, 30).await, vec![hex_of(2), hex_of(3)]);
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(String::new()));
    db.drop().await;
}

/// The live DAG shape of the I3 run: cursor C on the selected chain, sink S, one tip X in the sink's anticone.
/// getBlocks(low) = low + past(sink) minus past(low) + anticone(sink) (rpc/service `get_blocks_call`), so at an
/// unchanged DAG the RPC continuation alternates X, S, X, ... (Python #55 `blockiter` does the same: 9 commits of
/// already stored blocks in 21 polls, receipt I4).
const C: u8 = 40;
const A: u8 = 41;
const B: u8 = 42;
const S: u8 = 43;
const X: u8 = 44;

struct Anticone(Arc<Mutex<Vec<RpcHash>>>);

impl RawSource for Anticone {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        self.0.lock().unwrap().push(low);
        tokio::time::sleep(Duration::from_millis(2)).await;
        let names: &[u8] = match low.as_bytes()[0] {
            C => &[C, A, B, S, X],
            X => &[X, A, B, S],
            _ => &[S, X],
        };
        let parents = |n: u8| match n {
            A => vec![C],
            B => vec![A],
            S => vec![B],
            X => vec![A],
            _ => vec![1],
        };
        Ok(page(names.iter().map(|n| block(*n, &parents(*n), vec![tx(*n, true, b"", &[])])).collect()))
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(Some(h(S)))
    }
}

/// Raw commits so far (each writes `raw_last_block_hash` once).
async fn count_raw_commits(db: &TestDb) {
    sqlx::raw_sql(
        "CREATE SEQUENCE raw_commits; CREATE FUNCTION count_raw_commit() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN PERFORM nextval('raw_commits'); RETURN NEW; END $$; CREATE TRIGGER count_raw_commit BEFORE INSERT OR UPDATE \
         ON vars FOR EACH ROW WHEN (NEW.key = 'raw_last_block_hash') EXECUTE FUNCTION count_raw_commit();",
    )
    .execute(&db.pool)
    .await
    .unwrap();
}

async fn raw_commits(db: &TestDb) -> i64 {
    sqlx::query_scalar("SELECT CASE WHEN is_called THEN last_value ELSE 0 END FROM raw_commits").fetch_one(&db.pool).await.unwrap()
}

async fn polls(lows: &Arc<Mutex<Vec<RpcHash>>>, n: usize) {
    let t = Instant::now();
    while lows.lock().unwrap().len() < n {
        assert!(t.elapsed() < Duration::from_secs(10), "fewer than {n} polls");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// I3 owner question 3. Mutation M-I4R.a (the walk hands stored blocks out again, as Python and I2) fails the first
/// part; M-I4R.b (a page with nothing new is not an idle poll) fails the second.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_an_unchanged_page_writes_nothing() {
    // synced clusters of 5: the first page is stored once; the alternating pages that follow write nothing
    let db = TestDb::current().await;
    count_raw_commits(&db).await;
    let (signal, lows) = (SignalHandler::new(), Arc::new(Mutex::new(vec![])));
    let task = spawn(Anticone(lows.clone()), writer(&db).await, signal.clone(), fast(), C);
    until(&db, Duration::from_secs(5), |s| s.len() == 5).await;
    polls(&lows, 40).await;
    assert_eq!(raw_commits(&db).await, 1, "an unchanged page must not store its blocks again");
    assert_eq!(lows.lock().unwrap()[..5], [h(C), h(X), h(S), h(X), h(S)], "the RPC continuation is unchanged");
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    db.drop().await;

    // clusters never full, a long age bound: the staged first page is stored at the first poll with nothing new
    let db = TestDb::current().await;
    count_raw_commits(&db).await;
    let (signal, lows) = (SignalHandler::new(), Arc::new(Mutex::new(vec![])));
    let timing = RawTiming { cluster_synced: 1000, max_queue: Duration::from_secs(60), ..fast() };
    let task = spawn(Anticone(lows.clone()), writer(&db).await, signal.clone(), timing, C);
    let took = until(&db, Duration::from_secs(5), |s| s.len() == 5).await;
    assert!(took < Duration::from_secs(2), "{took:?}");
    polls(&lows, 20).await;
    assert_eq!(raw_commits(&db).await, 1);
    signal.request_shutdown();
    task.await.unwrap().unwrap();
    db.drop().await;
}

/// A genesis-backed index bound at block 1 (what `raw_pass`, the restart path, reads).
async fn bind_at_one(db: &TestDb) {
    let one = hex_of(1);
    let binding = [("network_name", "kaspa-devnet"), ("history_start_hash", one.as_str()), ("history_from_genesis", "true")];
    common::set_vars(&db.pool, &[binding.as_slice(), &[("expected_genesis_hash", one.as_str())]].concat()).await;
}

/// One process: `raw_pass` (it loads what is owed from the database, as `main` does) over A's `pages` and the other
/// endpoints' `others`, until `polls` pages were asked or the pass ended; returns the pass result and the low hashes.
async fn restart(
    db: &TestDb,
    pages: Vec<GetBlocksResponse>,
    others: Vec<GetBlocksResponse>,
    timing: RawTiming,
    polls: usize,
) -> (Result<(), RawError>, Vec<RpcHash>) {
    restart_with(db, Endpoints::new(pages, others), timing, polls).await
}

async fn restart_with(db: &TestDb, mut source: Endpoints, timing: RawTiming, polls: usize) -> (Result<(), RawError>, Vec<RpcHash>) {
    let signal = SignalHandler::new();
    let lows = source.lows.clone();
    let w = writer(db).await;
    let task = {
        let signal = signal.clone();
        tokio::spawn(async move {
            simply_kaspa_indexer::blocks::fetch_blocks::raw_pass(
                &mut source,
                &w,
                &mapper(),
                &signal,
                timing,
                &tokio::sync::Notify::new(),
            )
            .await
        })
    };
    let t = Instant::now();
    while lows.lock().unwrap().len() < polls && !task.is_finished() {
        assert!(t.elapsed() < Duration::from_secs(10), "fewer than {polls} polls");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    signal.request_shutdown();
    let result = task.await.unwrap();
    let lows = lows.lock().unwrap().clone();
    (result, lows)
}

/// The owed blocks as `raw_body_unavailable_block` names them.
async fn owed(db: &TestDb) -> Vec<String> {
    var(db, "raw_body_unavailable_block").await.unwrap_or_default().split(',').filter(|h| !h.is_empty()).map(String::from).collect()
}

/// Review 4917516174 (P1): block 2 (X) is durably owed. A's next page omits X and serves block 6 (Y) header-only: that
/// page must not stage anything (it has not discharged X) and Y must not replace X in the durable record. After a
/// restart a page that serves Y's body but still omits X certifies nothing: nothing is stored, low_hash stays and
/// both stay owed. Once both bodies arrive, every block and the exact appearances of both payments are stored and
/// the key clears. Fails on a7a5d513 (block 5 was stored from the page omitting X, the key named Y alone, and after
/// the restart the page with Y but without X stored blocks 5–7 and cleared the key with X's appearances missing).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_older_owed_body_is_kept_when_a_later_page_omits_it_and_owes_another() {
    let db = TestDb::current().await;
    bind_at_one(&db).await;
    let (pay, pay2) = (tx(30, false, b"\x07", &[(1, 0)]), tx(31, false, b"\x08", &[(5, 0)]));
    let b2 = block(2, &[1], vec![tx(2, true, b"", &[]), pay.clone()]);
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), pay]);
    let b5 = block(5, &[1], vec![tx(5, true, b"", &[])]);
    let b6 = block(6, &[5], vec![tx(6, true, b"", &[]), pay2.clone()]);
    let b7 = block(7, &[6], vec![tx(7, true, b"", &[]), pay2]);

    // X = block 2 is reported
    restart(&db, vec![page(vec![full(1), header_only(b2.clone()), b3.clone()])], vec![], fast(), 3).await.0.unwrap();
    assert_eq!((stored(&db).await, owed(&db).await), (vec![hex_of(1)], vec![hex_of(2)]));

    // a page that omits X and has Y = block 6 header-only: nothing staged, X is still owed (and Y with it)
    let omits_x = || page(vec![full(1), b5.clone(), header_only(b6.clone()), b7.clone()]);
    let (result, lows) = restart(&db, vec![omits_x(), omits_x()], vec![], fast(), 3).await;
    result.unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1)], "block 5 was staged through a page that omits the owed block 2");
    assert!(lows.iter().all(|l| *l == h(1)), "{lows:?}");
    assert!(owed(&db).await.contains(&hex_of(2)), "the durable owed block 2 was replaced: {:?}", owed(&db).await);
    assert_eq!(var(&db, "coverage_acceptance").await.as_deref(), Some("raw_body_unavailable"));

    // restart: a page with Y's body that still omits X certifies nothing
    let y_not_x = || page(vec![full(1), b5.clone(), b6.clone(), b7.clone()]);
    let (result, lows) = restart(&db, vec![y_not_x(), y_not_x()], vec![], fast(), 3).await;
    result.unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1)], "Y alone certified coverage past the owed block 2");
    assert!(lows.iter().all(|l| *l == h(1)), "{lows:?}");
    assert!(owed(&db).await.contains(&hex_of(2)), "{:?}", owed(&db).await);
    assert_eq!((appearances(&db, 30).await, appearances(&db, 31).await), (vec![], vec![]));

    // both bodies: every block and the exact appearances of both payments, nothing owed
    let all = page(vec![full(1), b2, b3, b5, b6, b7]);
    restart(&db, vec![all], vec![], fast(), 3).await.0.unwrap();
    assert_eq!(stored(&db).await.len(), 6);
    assert_eq!(appearances(&db, 30).await, vec![hex_of(2), hex_of(3)]);
    assert_eq!(appearances(&db, 31).await, vec![hex_of(6), hex_of(7)]);
    assert_eq!(owed(&db).await, Vec::<String>::new());
    db.drop().await;
}

/// Review 4917516174, clusters of one: a page stores blocks 1–3 one commit at a time and serves block 4 header-only.
/// The process is interrupted at the commit of block 3, after earlier commits of the same page: the missing body of
/// block 4 is already durable (it is published before the page's blocks are committed), so after the restart a page
/// that omits block 4 stores nothing past it; its body clears it. Fails on a7a5d513 (the gap was published only after
/// the page's commits, so the interrupted process left nothing owed and the restart stored block 5 past block 4).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_gap_is_durable_before_the_commits_of_its_page_with_clusters_of_one() {
    let db = TestDb::current().await;
    bind_at_one(&db).await;
    let ones = RawTiming { cluster_initial: 1, cluster_synced: 1, ..fast() };
    let pay = tx(30, false, b"\x07", &[(1, 0)]);
    let b4 = block(4, &[3], vec![tx(4, true, b"", &[]), pay.clone()]);
    let b5 = block(5, &[3], vec![tx(5, true, b"", &[]), pay]);
    // the commit of block 3 fails: the process stops between the page's raw commits and anything after them
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE FUNCTION interrupt() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'interrupted'; END $$; \
         CREATE TRIGGER interrupt BEFORE INSERT OR UPDATE ON vars FOR EACH ROW \
         WHEN (NEW.key = 'raw_last_block_hash' AND NEW.value = '{}') EXECUTE FUNCTION interrupt();",
        hex_of(3)
    )))
    .execute(&db.pool)
    .await
    .unwrap();
    let (result, _) = restart(&db, vec![page(vec![full(1), full(2), full(3), header_only(b4.clone())])], vec![], ones, 2).await;
    assert!(result.is_err(), "the interrupted commit must end the pass");
    sqlx::raw_sql("DROP TRIGGER interrupt ON vars; DROP FUNCTION interrupt();").execute(&db.pool).await.unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1), hex_of(2)]);
    assert_eq!(owed(&db).await, vec![hex_of(4)], "the missing body of block 4 was not durable before the page's commits");

    // restart: the page omits block 4 and lists its sibling 5: nothing is stored past block 4
    let omits = || page(vec![full(1), full(2), full(3), b5.clone()]);
    restart(&db, vec![omits(), omits()], vec![], ones, 3).await.0.unwrap();
    assert!(!stored(&db).await.contains(&hex_of(5)), "{:?}", stored(&db).await);
    assert_eq!(owed(&db).await, vec![hex_of(4)]);

    restart(&db, vec![page(vec![full(1), full(2), full(3), b4, b5])], vec![], ones, 3).await.0.unwrap();
    assert_eq!(stored(&db).await.len(), 5);
    assert_eq!(appearances(&db, 30).await, vec![hex_of(4), hex_of(5)]);
    assert_eq!(owed(&db).await, Vec::<String>::new());
    db.drop().await;
}

/// #55 53374b13 writes every owed block to the same row: sorted, ","-joined. A value the Python writer left (blocks 2
/// and 6 owed) is loaded whole after a restart: a page omitting both stores nothing; a page serving block 2's body
/// and listing block 6 header-only commits the prefix and discharges block 2 alone (the commit never clears block 6);
/// block 6's body clears the row.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_multi_hash_record_written_by_the_python_writer_is_owed_whole() {
    let db = TestDb::current().await;
    bind_at_one(&db).await;
    let python_value = format!("{},{}", hex_of(2), hex_of(6));
    common::set_vars(&db.pool, &[("raw_body_unavailable_block", python_value.as_str())]).await;
    let pay = tx(30, false, b"\x07", &[(1, 0)]);
    let b2 = block(2, &[1], vec![tx(2, true, b"", &[]), pay.clone()]);
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), pay]);
    let b5 = block(5, &[3], vec![tx(5, true, b"", &[])]);
    let b6 = block(6, &[5], vec![tx(6, true, b"", &[])]);

    let omits = || page(vec![full(1), b5.clone()]);
    let (result, lows) = restart(&db, vec![omits(), omits()], vec![], fast(), 3).await;
    result.unwrap();
    assert_eq!(stored(&db).await, Vec::<String>::new()); // not even the start block: the page stages nothing
    assert!(lows.iter().all(|l| *l == h(1)), "{lows:?}");
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(python_value.clone()));

    let six_missing = || page(vec![full(1), b2.clone(), b3.clone(), b5.clone(), header_only(b6.clone())]);
    restart(&db, vec![six_missing(), six_missing()], vec![], fast(), 3).await.0.unwrap();
    assert_eq!(stored(&db).await, vec![hex_of(1), hex_of(2), hex_of(3), hex_of(5)]);
    assert_eq!(appearances(&db, 30).await, vec![hex_of(2), hex_of(3)]);
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(6)), "committing block 2 cleared block 6");

    restart(&db, vec![page(vec![full(1), b2, b3, b5, b6])], vec![], fast(), 3).await.0.unwrap();
    assert_eq!(stored(&db).await.len(), 5);
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(String::new()));
    db.drop().await;
}

/// What a clean replay must reproduce: the raw rows without surrogate ids or timestamps.
async fn raw_rows(db: &TestDb) -> Vec<String> {
    let mut out = vec![];
    for q in [
        "SELECT ROW(hash, daa_score, blue_score, selected_parent_hash)::text FROM blocks",
        "SELECT ROW(block_hash, parent_hash)::text FROM block_parents",
        "SELECT ROW(transaction_id, hash, payload, mass, subnetwork_id)::text FROM transactions",
        "SELECT ROW(transaction_id, block_hash)::text FROM transaction_blocks",
        "SELECT ROW(transaction_id, input_index, previous_outpoint_hash, previous_outpoint_index)::text FROM tx_inputs",
        "SELECT ROW(transaction_id, output_index, amount, script_public_key_address)::text FROM tx_outputs",
    ] {
        let mut rows: Vec<String> = sqlx::query_scalar(q).fetch_all(&db.pool).await.unwrap();
        rows.sort();
        out.extend(rows);
    }
    out
}

/// The bounded archive of the pagination tests: getBlocks(1) ends at L = block 4, getBlocks(4) at block 7, getBlocks(7)
/// reaches block 9. `early` appears in blocks 3 and 4, `pay` in blocks 7 and 8 (two different pages).
fn bounded_archive() -> (Vec<GetBlocksResponse>, Vec<RpcBlock>) {
    let (early, pay) = (tx(29, false, b"\x06", &[(1, 0)]), tx(30, false, b"\x07", &[(5, 0)]));
    let b3 = block(3, &[2], vec![tx(3, true, b"", &[]), early.clone()]);
    let b4 = block(4, &[3], vec![tx(4, true, b"", &[]), early]);
    let b7 = block(7, &[6], vec![tx(7, true, b"", &[]), pay.clone()]);
    let b8 = block(8, &[7], vec![tx(8, true, b"", &[]), pay]);
    let pages = vec![
        page(vec![full(1), full(2), b3.clone(), b4.clone()]),
        page(vec![b4.clone(), full(5), full(6), b7.clone()]),
        page(vec![b7.clone(), b8.clone(), full(9)]),
    ];
    let archive = vec![full(1), full(2), b3, b4, full(5), full(6), b7, b8, full(9)];
    (pages, archive)
}

/// One healthy archive endpoint: bounded pages by low hash and every block by hash.
fn healthy(pages: Vec<GetBlocksResponse>, archive: Vec<RpcBlock>) -> Endpoints {
    let mut source = Endpoints::new(vec![], vec![]);
    (source.by_low, source.archive) = (pages, archive);
    source
}

async fn recovered(db: &TestDb, lows: &[RpcHash]) {
    assert!(lows.contains(&h(4)) && lows.contains(&h(7)), "the walk did not reach the later pages: {lows:?}");
    assert_eq!(stored(db).await.len(), 9);
    assert_eq!(appearances(db, 29).await, vec![hex_of(3), hex_of(4)]);
    assert_eq!(appearances(db, 30).await, vec![hex_of(7), hex_of(8)]);
    assert_eq!(var(db, "raw_body_unavailable_block").await, Some(String::new()));
}

/// Review 4917789254 (P1, liveness): raw ran ahead of acceptance and recorded block 7 (X) as owed; the restart walks
/// from the older acceptance cursor 1 on one healthy archive whose bounded page from 1 ends at L = 4 and omits X (X is
/// on getBlocks(4)). X is looked up by hash; its parent is not stored yet, so the omission is not a gap of this page
/// and the walk goes on to L, where X is listed. Exact appearances, the record clears and the rows equal a clean
/// replay without any owed block. Fails on 74f7dceb (every poll stayed at low 1 with nothing stored).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_owed_block_beyond_the_first_bounded_page_is_recovered_from_a_healthy_archive() {
    let (pages, archive) = bounded_archive();
    let clean = TestDb::current().await;
    bind_at_one(&clean).await;
    restart_with(&clean, healthy(pages.clone(), archive.clone()), fast(), 5).await.0.unwrap();
    assert_eq!(stored(&clean).await.len(), 9);

    let db = TestDb::current().await;
    bind_at_one(&db).await;
    common::set_vars(&db.pool, &[("raw_body_unavailable_block", hex_of(7).as_str())]).await;
    let source = healthy(pages, archive);
    let lookups = source.lookups.clone();
    let (result, lows) = restart_with(&db, source, fast(), 5).await;
    result.unwrap();
    assert_eq!(lookups.lock().unwrap()[0], h(7), "no lookup by hash");
    recovered(&db, &lows).await;
    assert_eq!(raw_rows(&db).await, raw_rows(&clean).await, "not a clean replay");
    db.drop().await;
    clean.drop().await;
}

/// Review 4917789254, two owed bodies on separate bounded pages (7 on getBlocks(4), 8 on getBlocks(7)) whose parents
/// are stored: blocks 1–6 were stored before the crash. Both are read by hash and staged in parent order (8's parent
/// 7 is queued first) before the page's own blocks; the record clears.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn two_owed_bodies_on_separate_pages_with_stored_parents_are_staged_by_hash() {
    let (pages, archive) = bounded_archive();
    let db = TestDb::current().await;
    bind_at_one(&db).await;
    let upto6 = vec![pages[0].clone(), page(vec![full(4), full(5), full(6)])];
    restart_with(&db, healthy(upto6, vec![]), fast(), 4).await.0.unwrap();
    assert_eq!(stored(&db).await.len(), 6);
    let both = format!("{},{}", hex_of(7), hex_of(8));
    sqlx::query("INSERT INTO vars (key, value) VALUES ('raw_body_unavailable_block', $1) ON CONFLICT (key) DO UPDATE SET value = $1")
        .bind(&both)
        .execute(&db.pool)
        .await
        .unwrap();
    let source = healthy(pages, archive);
    let lookups = source.lookups.clone();
    let (result, lows) = restart_with(&db, source, fast(), 5).await;
    result.unwrap();
    let asked: std::collections::HashSet<RpcHash> = lookups.lock().unwrap().iter().copied().collect();
    assert!(asked.contains(&h(7)) && asked.contains(&h(8)), "{asked:?}");
    recovered(&db, &lows).await;
    db.drop().await;
}

/// The same two owed bodies with nothing stored (their parents are on later pages): the lookups do not stage them,
/// the walk continues page by page and stores each where it is listed.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn two_owed_bodies_on_separate_pages_with_parents_on_later_pages_are_recovered_by_the_walk() {
    let (pages, archive) = bounded_archive();
    let db = TestDb::current().await;
    bind_at_one(&db).await;
    let both = format!("{},{}", hex_of(7), hex_of(8));
    common::set_vars(&db.pool, &[("raw_body_unavailable_block", both.as_str())]).await;
    let (result, lows) = restart_with(&db, healthy(pages, archive), fast(), 5).await;
    result.unwrap();
    recovered(&db, &lows).await;
    db.drop().await;
}

/// The negative of review 4917789254's lookup: no verified endpoint serves block 7's body by hash (only its header),
/// so the page omitting it still stages nothing, low_hash stays and block 7 stays owed.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_owed_block_no_endpoint_serves_by_hash_still_stops_the_page() {
    let (pages, mut archive) = bounded_archive();
    archive.retain(|b| b.header.hash != h(7));
    archive.push(header_only(block(7, &[6], vec![tx(7, true, b"", &[])])));
    let db = TestDb::current().await;
    bind_at_one(&db).await;
    common::set_vars(&db.pool, &[("raw_body_unavailable_block", hex_of(7).as_str())]).await;
    let (result, lows) = restart_with(&db, healthy(pages, archive), fast(), 3).await;
    result.unwrap();
    assert!(lows.iter().all(|l| *l == h(1)), "{lows:?}");
    assert_eq!(stored(&db).await, Vec::<String>::new());
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(7)));
    db.drop().await;
}

/// Verified endpoints for the owed-block lookup as `PoolSource::block` sees them (review 4918394555): the pool keeps
/// handing out connections to A (several idle pooled connections to A), and the different-peer retry selects, like
/// `KaspadManager::admit_other`, the first configured endpoint not asked yet in this lookup. Answers go through the
/// production `block_across_peers`/`body_answer`. Pages come by low hash from `pages` (none lists the owed block).
struct LookupRotation {
    pages: Vec<GetBlocksResponse>,
    answers: Vec<(&'static str, Result<RpcBlock, String>, bool)>,
    asked: Arc<Mutex<Vec<&'static str>>>,
    lows: Arc<Mutex<Vec<RpcHash>>>,
}

impl RawSource for LookupRotation {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        self.lows.lock().unwrap().push(low);
        Ok(self.pages.iter().find(|p| p.block_hashes[0] == low).cloned().unwrap_or_else(|| page(vec![full(low.as_bytes()[0])])))
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(None)
    }
    async fn block(&mut self, hash: RpcHash) -> Result<Option<RpcBlock>, SourceLost> {
        use simply_kaspa_indexer::blocks::fetch_blocks::block_across_peers;
        let (answers, asked) = (self.answers.clone(), self.asked.clone());
        block_across_peers(
            hash,
            || {
                let (name, answer, connected) = answers[0].clone();
                asked.lock().unwrap().push(name);
                async move { Ok((0, answer, connected)) }
            },
            |exclude| {
                let next = (0..answers.len()).find(|i| !exclude.contains(i));
                let answer = next.map(|i| {
                    let (name, answer, connected) = answers[i].clone();
                    asked.lock().unwrap().push(name);
                    (i, answer, connected)
                });
                async move { answer }
            },
        )
        .await
    }
}

/// Review 4918153567 (P1): the owed block 7 (parent 6 stored, both pages omit it) is asked by hash. A answers header-only
/// (then, in the second case, with a connected endpoint's error); the lookup must go on to B, which serves the full
/// body: block 7 and its exact appearance are committed and the record clears. Then neither serves it (A error, B
/// header-only): the lookup ends unsatisfied, nothing past the stored prefix is stored, the record and the walk's low
/// hash are preserved. The pool side always answers with A, so B is reached only through the exclusion selection
/// (review 4918394555). Fails on 7251520e (A's header-only answer or error ended the lookup: B was never asked).
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn the_owed_block_lookup_rotates_past_an_endpoint_without_its_body() {
    let pay = tx(30, false, b"\x07", &[(5, 0)]);
    let b7 = block(7, &[6], vec![tx(7, true, b"", &[]), pay]);
    let pages = vec![page(vec![full(1), full(2), full(3), full(4)]), page(vec![full(4), full(5), full(6)])];
    for a_answer in [Ok(header_only(b7.clone())), Err("cannot find header 0707".to_string())] {
        let db = TestDb::current().await;
        bind_at_one(&db).await;
        restart_with(&db, healthy(pages.clone(), vec![]), fast(), 4).await.0.unwrap();
        assert_eq!(stored(&db).await.len(), 6);
        sqlx::query(
            "INSERT INTO vars (key, value) VALUES ('raw_body_unavailable_block', $1) ON CONFLICT (key) DO UPDATE SET value = $1",
        )
        .bind(hex_of(7))
        .execute(&db.pool)
        .await
        .unwrap();
        let run = |answers: Vec<(&'static str, Result<RpcBlock, String>, bool)>| {
            let (asked, lows) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(vec![])));
            let source = LookupRotation { pages: pages.clone(), answers, asked: asked.clone(), lows: lows.clone() };
            (source, asked, lows)
        };

        // both unavailable: A's answer, then B's header-only one, in rotation
        let (source, asked, lows) = run(vec![("A", a_answer.clone(), true), ("B", Ok(header_only(b7.clone())), true)]);
        let (result, _) = restart_source(&db, source, 3, &lows).await;
        result.unwrap();
        assert!(asked.lock().unwrap().contains(&"B"), "{:?}", asked.lock().unwrap());
        assert_eq!(stored(&db).await.len(), 6);
        assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(7)));
        assert!(lows.lock().unwrap().iter().all(|l| *l == h(1)), "{:?}", lows.lock().unwrap());

        // B serves the full body: it is asked after A and its body is committed
        let (source, asked, lows) = run(vec![("A", a_answer.clone(), true), ("B", Ok(b7.clone()), true)]);
        let (result, _) = restart_source(&db, source, 3, &lows).await;
        result.unwrap();
        assert_eq!(asked.lock().unwrap()[..2], ["A", "B"]);
        assert_eq!(stored(&db).await.len(), 7);
        assert_eq!(appearances(&db, 30).await, vec![hex_of(7)]);
        assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(String::new()));
        db.drop().await;
    }
}

/// `raw_pass` over any source until `lows` saw `polls` pages or the pass ended.
async fn restart_source<S: RawSource + Send + 'static>(
    db: &TestDb,
    mut source: S,
    polls: usize,
    lows: &Arc<Mutex<Vec<RpcHash>>>,
) -> (Result<(), RawError>, ()) {
    let signal = SignalHandler::new();
    let w = writer(db).await;
    let task = {
        let signal = signal.clone();
        tokio::spawn(async move {
            simply_kaspa_indexer::blocks::fetch_blocks::raw_pass(
                &mut source,
                &w,
                &mapper(),
                &signal,
                fast(),
                &tokio::sync::Notify::new(),
            )
            .await
        })
    };
    let t = Instant::now();
    while lows.lock().unwrap().len() < polls && !task.is_finished() {
        assert!(t.elapsed() < Duration::from_secs(10), "fewer than {polls} polls");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    signal.request_shutdown();
    (task.await.unwrap(), ())
}
