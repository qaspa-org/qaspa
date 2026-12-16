//! The acceptance transaction against a real PostgreSQL with the Goose schema (I3.2; F33-F40, F-payload, B11,
//! Tβ03-Tβ05, review A3/A4). Ports of Python test_accepted_state_db.py and the acceptance cases of
//! test_recovery_db.py at #55 befb5a13; blocks are stored through the real raw unit. Disposable database.
mod common;

use common::TestDb;
use common::chain::{h, hex_of};
use common::plan::*;
use kaspa_rpc_core::RpcHash;
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_indexer::blocks::fetch_blocks::{Attempt, SourceLost};
use simply_kaspa_indexer::vars::set_coverage;
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::{
    ChainAnswer, ChainDelta, ChainSource, DbChain, chain_with_failover, fetch_delta,
};
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::{Applied, MAX_ACCEPTED_BLOCKS_PER_BATCH, apply_answer, apply_delta};
use std::collections::BTreeMap;
use std::str::FromStr;

const T: i64 = 1_700_000_000_000;

fn out(t: u8, i: i32) -> (String, i32) {
    (hex_of(t), i)
}

/// Apply as if the node answered for the current durable cursor.
async fn apply(db: &TestDb, w: &KaspaDbClient, d: ChainDelta) -> Applied {
    apply_delta(w, w.epoch(), &cursor(db).await, &Ok(d)).await.unwrap()
}

async fn apply_from(w: &KaspaDbClient, start: u8, d: ChainDelta) -> Applied {
    apply_delta(w, w.epoch(), &hex_of(start), &Ok(d)).await.unwrap()
}

fn prefix(cursor: u8) -> impl Fn(&Applied) -> bool {
    move |a| matches!(a, Applied::Prefix { cursor: c, .. } if *c == hex_of(cursor))
}

fn nothing(gap: &str) -> Applied {
    Applied::Nothing { gap: gap.to_string() }
}

/// The acceptance updater (fetch from the durable cursor, apply) until the durable cursor stops moving.
async fn accept<S: ChainSource>(db: &TestDb, w: &KaspaDbClient, node: &mut S) {
    for _ in 0..20 {
        let before = cursor(db).await;
        let answer = fetch_delta(node, &DbChain(w), RpcHash::from_str(&before).unwrap()).await.unwrap();
        apply_delta(w, w.epoch(), &before, &answer).await.unwrap();
        if cursor(db).await == before {
            return;
        }
    }
    panic!("acceptance did not settle");
}

/// The same observations and selected chain replayed into a fresh database, uninterrupted.
async fn clean(names: &[u8], chain: &[(u8, &[u8])]) -> State {
    let (db, w) = bound().await;
    ingest(&w, names).await;
    let mut node = PlanNode::new();
    node.select(chain);
    accept(&db, &w, &mut node).await;
    let s = state(&db).await;
    db.drop().await;
    s
}

const PAY_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY])];
const SPEND_CHAIN: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])];

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_accepted_effects_and_cursor() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    // observed alone: nothing spent, unspent, accepted or on the chain, no cursor (by construction: raw path, I2)
    assert_eq!(
        state(&db).await,
        State {
            utxos: [].into(),
            spent: [].into(),
            accepted: [].into(),
            history: [].into(),
            chain_blocks: [].into(),
            cursor: None,
            balances: [].into()
        }
    );
    let a = apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    assert_eq!(a, Applied::Prefix { cursor: hex_of(B3), blocks: 2, removed: 0, accepted: 2, gap: String::new() });
    let s = state(&db).await;
    let (alice, miner) = (address(ALICE), address(MINER));
    assert_eq!(
        s.utxos,
        BTreeMap::from([(out(PAY, 0), (alice.clone(), 30_000, false, 3)), (out(PAY, 1), (miner.clone(), 19_000, false, 3))])
    );
    assert_eq!(s.spent, BTreeMap::from([(out(CB1, 0), out(PAY, 0))]));
    assert_eq!(s.accepted, BTreeMap::from([(hex_of(CB1), (hex_of(B2), 2, T + 2)), (hex_of(PAY), (hex_of(B3), 3, T + 3))]));
    assert_eq!(s.chain_blocks, [hex_of(B2), hex_of(B3)].into());
    assert_eq!(s.balances, BTreeMap::from([(alice, 30_000), (miner, 19_000)]));
    assert_eq!(s.cursor, Some(hex_of(B3)));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_duplicate_response_is_idempotent() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    let response = accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]);
    apply(&db, &w, response.clone()).await;
    let once = state(&db).await;
    assert!(matches!(apply(&db, &w, response).await, Applied::Prefix { accepted: 0, .. }));
    apply(&db, &w, accepted(&[(B3, &[PAY])], &[])).await; // overlapping, out-of-order repeat
    assert_eq!(state(&db).await, once);
    assert_eq!(once.balances.values().sum::<i64>(), 49_000);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_chained_spend_in_one_batch() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])], &[])).await;
    let s = state(&db).await;
    assert_eq!(
        s.utxos,
        BTreeMap::from([(out(PAY, 1), (address(MINER), 19_000, false, 3)), (out(SPEND, 0), (address(BOB), 29_000, false, 4))])
    );
    assert_eq!(s.spent, BTreeMap::from([(out(CB1, 0), out(PAY, 0)), (out(PAY, 0), out(SPEND, 0))]));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_reorg_reverts_and_reaccepts() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4, B3B]).await;
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])], &[])).await;
    // B3 and B4 leave the selected chain; pay is reaccepted by competing B3b, spend is not accepted
    assert!(prefix(B3B)(&apply(&db, &w, accepted(&[(B3B, &[PAY])], &[B4, B3])).await));
    let s = state(&db).await;
    assert_eq!(s.accepted, BTreeMap::from([(hex_of(CB1), (hex_of(B2), 2, T + 2)), (hex_of(PAY), (hex_of(B3B), 3, T + 3))]));
    assert_eq!(s.spent, BTreeMap::from([(out(CB1, 0), out(PAY, 0))]));
    assert_eq!(
        s.utxos,
        BTreeMap::from([(out(PAY, 0), (address(ALICE), 30_000, false, 3)), (out(PAY, 1), (address(MINER), 19_000, false, 3))])
    );
    assert_eq!(s.chain_blocks, [hex_of(B2), hex_of(B3B)].into());
    // B3b is replaced by B3c, which accepts nothing: the coinbase output is restored with its accepting DAA score
    ingest(&w, &[B3C]).await;
    apply(&db, &w, accepted(&[(B3C, &[])], &[B3B])).await;
    let s = state(&db).await;
    assert_eq!(s.accepted, BTreeMap::from([(hex_of(CB1), (hex_of(B2), 2, T + 2))]));
    assert!(s.spent.is_empty());
    assert_eq!(s.utxos, BTreeMap::from([(out(CB1, 0), (address(MINER), 50_000, true, 2))]));
    db.drop().await;
}

/// Answers removal-only from `cut` (as a node whose added list was cut off), else as `node`.
struct Truncating(PlanNode, u8);

impl ChainSource for Truncating {
    async fn chain_from(&mut self, start: RpcHash) -> Result<ChainAnswer, SourceLost> {
        let mut d = self.0.delta(start.as_bytes()[0]);
        if start == h(self.1) {
            (d.added, d.accepted) = (vec![], vec![]);
        }
        self.0.asked.push(start);
        Ok(Ok(d))
    }
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_reorg_to_unstored_blocks_applies_nothing_and_flip_back_matches_clean_replay() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    let before = state(&db).await;
    // reorg to B3b, which is not stored yet: nothing may change, and the removed cursor is not ready (4915145227)
    assert_eq!(apply(&db, &w, accepted(&[(B3B, &[PAY])], &[B3])).await, nothing("acceptance_reorg_pending"));
    assert_eq!((state(&db).await, incomplete(&db).await), (before, "acceptance_reorg_pending".into()));
    // the chain flips back; the answer from the unchanged cursor B3 only adds B4, which clears the gap
    apply(&db, &w, accepted(&[(B4, &[SPEND])], &[])).await;
    assert_eq!(incomplete(&db).await, "");
    let flipped = state(&db).await;
    assert_eq!(flipped, clean(&[B1, B2, B3, B4], &SPEND_CHAIN[1..]).await);
    assert_eq!(flipped.balances.values().sum::<i64>(), 48_000);

    // A4: the chain moves to B3b and the node answers from the cursor B4 with removals only. Applied alone, it is a
    // gap and changes nothing ...
    ingest(&w, &[B3B]).await;
    let only = accepted(&[], &[B4, B3]);
    assert_eq!(apply(&db, &w, only.clone()).await, nothing("acceptance_data_incomplete"));
    assert_eq!(state(&db).await, flipped);
    assert_eq!(incomplete(&db).await, "acceptance_data_incomplete");
    // ... and the recovered transition through the proved ancestor B2 equals a clean replay of the new chain
    let mut node = Truncating(PlanNode::new(), B4);
    node.0.select(&[(B2, &[CB1]), (B3B, &[PAY])]);
    assert_eq!(node.chain_from(h(B4)).await.unwrap(), Ok(only));
    accept(&db, &w, &mut node).await;
    assert_eq!(node.0.asked[1..3], [h(B4), h(B2)]);
    assert_eq!(state(&db).await, clean(&[B1, B2, B3, B4, B3B], &[(B2, &[CB1]), (B3B, &[PAY])]).await);
    assert_eq!(incomplete(&db).await, "");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_incomplete_prefix_stops_and_resumes() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2]).await; // B3/B4 not fetched yet: the newest chain blocks
    assert!(prefix(B2)(&apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])], &[])).await));
    assert_eq!(state(&db).await.accepted.keys().collect::<Vec<_>>(), [&hex_of(CB1)]);
    assert_eq!(incomplete(&db).await, ""); // trailing lag is no gap
    // B4 stored while B3 is not: the raw walk passed over B3, a real gap
    ingest(&w, &[B4]).await;
    assert_eq!(apply(&db, &w, accepted(&[(B3, &[PAY]), (B4, &[SPEND])], &[])).await, nothing("missing_accepting_block"));
    assert_eq!(cursor(&db).await, hex_of(B2));
    assert_eq!(incomplete(&db).await, "missing_accepting_block");
    // B3 stored but the transaction it accepts is not
    ingest(&w, &[B3]).await;
    sqlx::query("DELETE FROM transactions WHERE transaction_id = $1").bind(hex_of(PAY)).execute(&db.pool).await.unwrap();
    assert_eq!(apply(&db, &w, accepted(&[(B3, &[PAY])], &[])).await, nothing("missing_accepted_transactions"));
    assert_eq!(cursor(&db).await, hex_of(B2));
    ingest(&w, &[B1, B2, B3, B4]).await;
    apply(&db, &w, accepted(&[(B3, &[PAY]), (B4, &[SPEND])], &[])).await;
    assert_eq!(incomplete(&db).await, "");
    assert_eq!(state(&db).await.balances, BTreeMap::from([(address(MINER), 19_000), (address(BOB), 29_000)]));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_busy_chain_tip_lag_is_not_a_gap() {
    let (db, w) = bound().await;
    let chain: &[(u8, &[u8])] = &[(B2, &[CB1]), (B3, &[PAY]), (B4, &[SPEND])];
    for (stored, from, applied) in [(2usize, 0usize, B2), (3, 1, B3), (4, 2, B4)] {
        ingest(&w, &[B1, B2, B3, B4][..stored]).await;
        assert!(prefix(applied)(&apply(&db, &w, accepted(&chain[from..], &[])).await));
        assert_eq!(incomplete(&db).await, "");
    }
    assert_eq!(state(&db).await.balances, BTreeMap::from([(address(MINER), 19_000), (address(BOB), 29_000)]));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_tip_reorg_to_unfetched_blocks_and_removal_without_added_blocks_are_not_ready() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    let before = state(&db).await;
    // review 4915145227: the applied cursor B3 is removed and B3b is not fetched yet. Money and cursor stay, but the
    // index is not ready (it was "" before: /ready could certify B3's money within the DAA tolerance)
    assert_eq!(apply(&db, &w, accepted(&[(B3B, &[PAY])], &[B3])).await, nothing("acceptance_reorg_pending"));
    assert_eq!((state(&db).await, incomplete(&db).await), (before.clone(), "acceptance_reorg_pending".into()));
    assert_eq!(apply(&db, &w, accepted(&[], &[B3])).await, nothing("acceptance_data_incomplete"));
    assert_eq!((state(&db).await, incomplete(&db).await), (before, "acceptance_data_incomplete".into()));
    db.drop().await;
}

/// Review 4915145227: the applied chain B2, B3, B4 (B4 accepts SPEND of PAY:0) is replaced by B4b, which accepts the
/// conflicting CONFLICT of the same output and is not fetched yet. B4b has B4's DAA score, so the stored cursor is
/// within any DAA tolerance. The unit keeps every effect and the cursor but marks the index not ready in the row the
/// Go /ready reads (`index_incomplete_reason`); once B4b is stored the same cursor reconciles, the gap clears and the
/// state equals a clean replay of the new chain. Plain tip lag (`test_busy_chain_tip_lag_is_not_a_gap`) stays ready.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_conflicting_reorg_to_an_unfetched_block_keeps_money_but_is_not_ready_until_reconciled() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    apply(&db, &w, accepted(SPEND_CHAIN, &[])).await;
    let before = state(&db).await;
    assert_eq!(incomplete(&db).await, "");
    let reorg = accepted(&[(B4B, &[CONFLICT])], &[B4]);
    assert_eq!(apply(&db, &w, reorg.clone()).await, nothing("acceptance_reorg_pending"));
    assert_eq!(state(&db).await, before); // SPEND stays applied, BOB keeps 29,000, CAROL has nothing, cursor B4
    let reason: Option<String> =
        sqlx::query_scalar("SELECT value FROM vars WHERE key = 'index_incomplete_reason'").fetch_optional(&db.pool).await.unwrap();
    assert!(reason.is_some_and(|r| r.split(',').any(|v| v == "acceptance_reorg_pending")));
    ingest(&w, &[B4B]).await;
    assert!(prefix(B4B)(&apply(&db, &w, reorg).await));
    assert_eq!(incomplete(&db).await, "");
    let new_chain: &[(u8, &[u8])] = &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4B, &[CONFLICT])];
    assert_eq!(state(&db).await, clean(&[B1, B2, B3, B4, B4B], new_chain).await);
    db.drop().await;
}

/// Verified endpoints as `PoolSource::chain_from` sees them (review 4918394555): the pool keeps handing out connections
/// to endpoint 0 (several idle pooled connections to A), and the different-peer retry selects, like
/// `KaspadManager::admit_other`, the first configured endpoint not asked yet in this request. Each endpoint's answer is
/// a node answer (`Ok`, a delta or a deterministic error) or a temporary refusal (`Err`).
struct Rotation {
    endpoints: Vec<Result<ChainAnswer, String>>,
    asked: std::sync::Arc<std::sync::Mutex<Vec<usize>>>,
}

impl ChainSource for Rotation {
    async fn chain_from(&mut self, _start: RpcHash) -> Result<ChainAnswer, SourceLost> {
        let (endpoints, asked) = (self.endpoints.clone(), self.asked.clone());
        chain_with_failover(
            || {
                asked.lock().unwrap().push(0);
                let answer = endpoints[0].clone();
                async move { Ok::<_, Attempt>((0, answer)) }
            },
            |exclude| {
                let next = (0..endpoints.len()).find(|i| !exclude.contains(i));
                if let Some(i) = next {
                    asked.lock().unwrap().push(i);
                }
                let answer = next.map(|i| (i, endpoints[i].clone()));
                async move { answer }
            },
        )
        .await
    }
}

impl Rotation {
    fn asked(&self) -> Vec<usize> {
        self.asked.lock().unwrap().clone()
    }
}

fn rotation(endpoints: Vec<Result<ChainAnswer, String>>) -> Rotation {
    Rotation { endpoints, asked: Default::default() }
}

/// Review 4915100573: A answers on its live connection with the producer's transitional-IBD refusal, B serves the
/// delta: acceptance is applied once, from B, equal to a clean replay, although the pool keeps handing out connections
/// to A (review 4918394555: B is selected by excluding the endpoints already asked). When every endpoint refuses, the
/// refusal is the answer (each endpoint once): no money or cursor changes and the coverage names it, never an empty
/// delta. A
/// deterministic error (an unknown start) is returned at once, without rotation. Fails before the fix: A's refusal
/// was the outer answer of the first attempt, so B was never asked and nothing was applied.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_temporary_acceptance_refusal_rotates_to_another_verified_endpoint() {
    let ibd = || {
        let e = kaspa_rpc_core::RpcError::from(kaspa_rpc_core::RpcError::ConsensusInTransitionalIbdState.to_string());
        Err(format!("kaspad A (epoch 1): {e}"))
    };
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    let mut node = rotation(vec![ibd(), Ok(Ok(accepted(PAY_CHAIN, &[])))]);
    assert!(accept_with(&db, &w, &mut node).await.is_ok());
    assert_eq!(node.asked(), [0, 1]); // B asked although the pool would hand out A again
    let applied = state(&db).await;
    assert_eq!(applied, clean(&[B1, B2, B3, B4], PAY_CHAIN).await);
    assert_eq!(incomplete(&db).await, "");

    // every endpoint refuses: bounded, fail closed, nothing applied
    let mut node = rotation(vec![ibd(), ibd(), ibd()]);
    let answer = accept_with(&db, &w, &mut node).await;
    assert!(matches!(&answer, Err(e) if e.contains("transitional ibd state")), "{answer:?}");
    assert_eq!(node.asked(), [0, 1, 2]); // each endpoint once, then fail closed
    assert_eq!(state(&db).await, applied);
    assert_eq!(incomplete(&db).await, "acceptance_rpc_unavailable");

    // a deterministic node error is that node's answer: no rotation, no money
    let mut node = rotation(vec![Ok(Err("kaspad A (epoch 1): block 0303 is not in the chain".into()))]);
    assert!(accept_with(&db, &w, &mut node).await.is_err());
    assert_eq!((node.asked(), state(&db).await), (vec![0], applied.clone()));

    // the next pass from the durable cursor B3 applies B4 exactly once
    let mut node = rotation(vec![ibd(), Ok(Ok(accepted(&[(B4, &[SPEND])], &[])))]);
    assert!(accept_with(&db, &w, &mut node).await.is_ok());
    assert_eq!(state(&db).await, clean(&[B1, B2, B3, B4], SPEND_CHAIN).await);
    assert_eq!(incomplete(&db).await, "");
    db.drop().await;
}

/// One acceptance pass through `source` from the durable cursor; returns the answer it applied.
async fn accept_with<S: ChainSource>(db: &TestDb, w: &KaspaDbClient, source: &mut S) -> ChainAnswer {
    let before = cursor(db).await;
    let answer = fetch_delta(source, &DbChain(w), RpcHash::from_str(&before).unwrap()).await.unwrap();
    apply_delta(w, w.epoch(), &before, &answer).await.unwrap();
    answer
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_crash_before_commit_leaves_no_partial_effects_and_replay_matches_clean_run() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    let response = accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]);
    let mut tx = db.pool.begin().await.unwrap();
    assert!(prefix(B3)(&apply_answer(&mut tx, &hex_of(GENESIS), &Ok(response.clone()), 5000).await.unwrap()));
    tx.rollback().await.unwrap(); // effects and cursor were written in the transaction, never committed
    assert!(state(&db).await.accepted.is_empty() && state(&db).await.cursor.is_none());
    apply(&db, &w, response.clone()).await;
    let (db2, w2) = bound().await;
    ingest(&w2, &[B1, B2, B3]).await;
    apply(&db2, &w2, response).await;
    assert_eq!(state(&db).await, state(&db2).await);
    db.drop().await;
    db2.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_crash_after_accepted_effects_before_cursor() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    // the cursor write itself fails, after every effect statement ran in the transaction
    sqlx::raw_sql(
        "CREATE FUNCTION fail_cursor() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected at the cursor'; END $$; \
         CREATE TRIGGER fail_cursor BEFORE INSERT OR UPDATE ON vars FOR EACH ROW \
         WHEN (NEW.key = 'vspc_last_start_hash') EXECUTE FUNCTION fail_cursor()",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let err = apply_delta(&w, w.epoch(), &hex_of(GENESIS), &Ok(accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]))).await.unwrap_err();
    assert!(err.contains("injected at the cursor"), "{err}");
    let s = state(&db).await;
    assert!(s.accepted.is_empty() && s.utxos.is_empty() && s.spent.is_empty() && s.history.is_empty() && s.cursor.is_none());
    // the commit itself fails (a deferred check at COMMIT): still nothing
    sqlx::raw_sql(
        "DROP TRIGGER fail_cursor ON vars; CREATE CONSTRAINT TRIGGER fail_commit AFTER INSERT OR UPDATE ON vars \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.key = 'vspc_last_start_hash') EXECUTE FUNCTION fail_cursor()",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let err = apply_delta(&w, w.epoch(), &hex_of(GENESIS), &Ok(accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]))).await.unwrap_err();
    assert!(err.contains("acceptance commit failed"), "{err}");
    assert_eq!(state(&db).await.cursor, None);
    sqlx::raw_sql("DROP TRIGGER fail_commit ON vars").execute(&db.pool).await.unwrap();
    let mut node = PlanNode::new();
    node.select(PAY_CHAIN);
    accept(&db, &w, &mut node).await;
    let s = state(&db).await;
    assert_eq!(s.balances, BTreeMap::from([(address(ALICE), 30_000), (address(MINER), 19_000)]));
    assert_eq!(s, clean(&[B1, B2, B3], PAY_CHAIN).await);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_stale_writer_never_commits_acceptance_after_its_replacement_started() {
    let (db, old) = bound().await;
    ingest(&old, &[B1, B2, B3]).await;
    let pid = old.writer_session_pid().unwrap();
    sqlx::query("SELECT pg_terminate_backend($1)").bind(pid).execute(&db.pool).await.unwrap();
    let mut new = KaspaDbClient::new(&db.url, 2).await.unwrap();
    new.hold_writer_lock().await.unwrap();
    let response = Ok(accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]));
    assert!(apply_delta(&old, old.epoch(), &hex_of(GENESIS), &response).await.is_err());
    assert_eq!(state(&db).await.cursor, None);
    assert!(prefix(B3)(&apply_delta(&new, new.epoch(), &hex_of(GENESIS), &response).await.unwrap()));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_address_history_follows_acceptance_with_received_and_spent_rows() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4, B3B]).await;
    assert!(state(&db).await.history.is_empty()); // observation alone writes no history
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    let (miner, alice) = (address(MINER), address(ALICE));
    let row = |a: &String, t: u8, input: bool| (a.clone(), hex_of(t), input);
    assert_eq!(
        state(&db).await.history,
        BTreeMap::from([
            (row(&miner, CB1, false), (50_000, 2, T + 2)),
            (row(&miner, PAY, true), (50_000, 3, T + 3)),  // spent the coinbase output
            (row(&miner, PAY, false), (19_000, 3, T + 3)), // change
            (row(&alice, PAY, false), (30_000, 3, T + 3)),
        ])
    );
    apply(&db, &w, accepted(&[(B3, &[PAY])], &[])).await; // repeat: no duplicate rows
    assert_eq!(state(&db).await.history.len(), 4);
    // pay moves to B3b: its rows follow, at the new accepting block
    apply(&db, &w, accepted(&[(B3B, &[PAY])], &[B3])).await;
    assert_eq!(state(&db).await.history[&row(&alice, PAY, false)], (30_000, 3, T + 3));
    ingest(&w, &[B3C]).await;
    apply(&db, &w, accepted(&[(B3C, &[])], &[B3B])).await;
    assert_eq!(state(&db).await.history, BTreeMap::from([(row(&miner, CB1, false), (50_000, 2, T + 2))]));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_incomplete_rpc_never_moves_cursor_or_claims_complete_history() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    apply(&db, &w, accepted(&[(B2, &[CB1])], &[])).await;
    let before = state(&db).await;
    let mismatched = ChainDelta { added: vec![hex_of(B3)], ..Default::default() };
    let mut malformed = accepted(&[(B3, &[PAY])], &[]);
    malformed.malformed = true;
    for (answer, reason) in [
        (Err("kaspad 127.0.0.1:1 (epoch 1): cannot find header".to_string()), "acceptance_rpc_unavailable"),
        (Ok(mismatched), "acceptance_data_incomplete"),
        (Ok(malformed), "acceptance_data_incomplete"),
    ] {
        assert_eq!(apply_delta(&w, w.epoch(), &hex_of(B2), &answer).await.unwrap(), nothing(reason));
        assert_eq!((state(&db).await, incomplete(&db).await), (before.clone(), reason.to_string()));
    }
    apply(&db, &w, accepted(&[(B3, &[PAY])], &[])).await;
    assert_eq!((incomplete(&db).await, cursor(&db).await), (String::new(), hex_of(B3)));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_pruned_start_missing_accepted_transaction_keeps_history_unverified() {
    let db = TestDb::new(Some(4)).await;
    common::set_vars(
        &db.pool,
        &[
            ("network_name", "test"),
            ("history_start_hash", &hex_of(B2)),
            ("history_from_genesis", "false"),
            ("expected_genesis_hash", &hex_of(GENESIS)),
        ],
    )
    .await;
    let mut w = KaspaDbClient::new(&db.url, 4).await.unwrap();
    w.hold_writer_lock().await.unwrap();
    // B2 and B3 without the merged block that holds pay
    let (m, mut cluster) = (mapper(), simply_kaspa_indexer::blocks::process_blocks::RawCluster::default());
    for (n, p) in [(B2, B1), (B3, B2)] {
        cluster.add_block(&m, &pblock(n, n as u64, p, vec![ptx(150 + n, &[(1, MINER)], &[], true)])).unwrap();
    }
    cluster.commit(&w, w.epoch()).await.unwrap();
    let before = state(&db).await;
    for _ in 0..2 {
        assert_eq!(apply(&db, &w, accepted(&[(B3, &[PAY])], &[])).await, nothing("missing_accepted_transactions"));
        assert_eq!(state(&db).await, before);
        assert_eq!(incomplete(&db).await, "missing_accepted_transactions");
        assert_eq!(
            (var(&db, "history_start_hash").await, var(&db, "history_from_genesis").await),
            (Some(hex_of(B2)), Some("false".into()))
        );
    }
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_delta_from_a_stale_or_future_start_is_rejected() {
    // also Python test_two_batches_completing_out_of_order
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    let (first, second) = (accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]), accepted(&[(B4, &[SPEND])], &[]));
    let stale = |d: u8| Applied::Stale { durable: hex_of(d) };
    assert_eq!(apply_from(&w, B3, second.clone()).await, stale(GENESIS)); // no spend without pay accepted
    assert!(state(&db).await.accepted.is_empty() && state(&db).await.cursor.is_none());
    assert!(prefix(B3)(&apply_from(&w, GENESIS, first.clone()).await));
    assert_eq!(apply_from(&w, GENESIS, first.clone()).await, stale(B3)); // duplicate
    assert!(prefix(B4)(&apply_from(&w, B3, second).await));
    assert_eq!(apply_from(&w, GENESIS, first).await, stale(B4)); // a late duplicate cannot move the cursor back
    assert_eq!(cursor(&db).await, hex_of(B4));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_second_updater_waits_for_the_first() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    let delta = Ok(accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]));
    let start = hex_of(GENESIS);
    let mut first = db.pool.begin().await.unwrap();
    assert!(prefix(B3)(&apply_answer(&mut first, &start, &delta, 5000).await.unwrap()));
    let mut second = db.pool.begin().await.unwrap();
    sqlx::query("SET LOCAL lock_timeout = '200ms'").execute(&mut *second).await.unwrap();
    let err = apply_answer(&mut second, &start, &delta, 5000).await.unwrap_err();
    assert!(err.contains("lock timeout"), "{err}");
    second.rollback().await.unwrap();
    first.commit().await.unwrap();
    let mut second = db.pool.begin().await.unwrap();
    assert_eq!(apply_answer(&mut second, &start, &delta, 5000).await.unwrap(), Applied::Stale { durable: hex_of(B3) });
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_acceptance_refuses_a_snapshot_that_could_predate_the_lock() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    let mut tx = db.pool.begin().await.unwrap();
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ").execute(&mut *tx).await.unwrap();
    let err = apply_answer(&mut tx, &hex_of(GENESIS), &Ok(accepted(&[(B2, &[CB1])], &[])), 5000).await.unwrap_err();
    assert!(err.contains("READ COMMITTED"), "{err}");
    tx.rollback().await.unwrap();
    assert_eq!(cursor(&db).await, hex_of(GENESIS));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_removed_then_reaccepted_and_accepted_spend_then_conflicting_reorg() {
    let names = [B1, B2, B3, B4, B3B, B3C, B4B];
    let (db, w) = bound().await;
    ingest(&w, &names).await;
    let mut node = PlanNode::new();
    for chain in [
        PAY_CHAIN,
        &[(B1, &[][..]), (B2, &[CB1]), (B3B, &[PAY])][..], // pay moves to B3b
        &[(B1, &[]), (B2, &[CB1]), (B3C, &[])],            // pay leaves the selected chain
        PAY_CHAIN,                                         // and is reaccepted by B3
        SPEND_CHAIN,
        &[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4B, &[CONFLICT])],
        SPEND_CHAIN,
    ] {
        node.select(chain);
        accept(&db, &w, &mut node).await;
        assert_eq!(state(&db).await, clean(&names, chain).await);
    }
    // spend -> conflict -> spend: the replaced spend leaves no stale rows (checked against the clean replays above)
    let s = state(&db).await;
    assert_eq!(s.spent[&out(PAY, 0)], out(SPEND, 0));
    assert_eq!(s.balances, BTreeMap::from([(address(BOB), 29_000), (address(MINER), 19_000)]));
    node.select(&[(B1, &[]), (B2, &[CB1]), (B3, &[PAY]), (B4B, &[CONFLICT])]);
    accept(&db, &w, &mut node).await;
    let s = state(&db).await;
    assert_eq!(s.spent[&out(PAY, 0)], out(CONFLICT, 0));
    assert_eq!(s.balances, BTreeMap::from([(address(CAROL), 29_500), (address(MINER), 19_000)]));
    assert!(!s.history.contains_key(&(address(BOB), hex_of(SPEND), false)) && !s.utxos.contains_key(&out(SPEND, 0)));
    assert!(!s.accepted.contains_key(&hex_of(SPEND)) && s.utxos.contains_key(&out(CONFLICT, 0)));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_missing_previous_output() {
    let (db, w) = bound().await;
    // inside history: the creating transaction's block is not stored yet, so neither it nor the spend is applied
    ingest(&w, &[B1, B3, B4]).await;
    let mut node = PlanNode::new();
    node.select(SPEND_CHAIN);
    accept(&db, &w, &mut node).await;
    let s = state(&db).await;
    assert_eq!((cursor(&db).await, s.spent.len(), incomplete(&db).await), (hex_of(B1), 0, "missing_accepting_block".into()));
    ingest(&w, &[B2]).await;
    accept(&db, &w, &mut node).await;
    assert_eq!(incomplete(&db).await, "");
    // outside history: the spent output can never be stored; nothing is marked and no value is invented
    ingest(&w, &[B5]).await;
    let chain = [SPEND_CHAIN, &[(B5, &[LATE][..])]].concat();
    node.select(&chain);
    accept(&db, &w, &mut node).await;
    let s = state(&db).await;
    assert_eq!(s.balances, BTreeMap::from([(address(BOB), 29_000), (address(MINER), 19_000), (address(DAVE), 10_000)]));
    assert!(!s.history.contains_key(&(address(DAVE), hex_of(LATE), true)));
    assert!(!s.spent.values().any(|(t, _)| *t == hex_of(LATE)));
    assert_eq!(s, clean(&[B1, B2, B3, B4, B5], &chain).await);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_small_batches_match_one_batch() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    let mut node = PlanNode::new();
    node.select(SPEND_CHAIN);
    for _ in 0..6 {
        let start = cursor(&db).await;
        let answer = node.chain_from(RpcHash::from_str(&start).unwrap()).await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        apply_answer(&mut tx, &start, &answer, 1).await.unwrap();
        tx.commit().await.unwrap();
    }
    assert_eq!(cursor(&db).await, hex_of(B4));
    assert_eq!(state(&db).await, clean(&[B1, B2, B3, B4], SPEND_CHAIN).await);
    assert_eq!(MAX_ACCEPTED_BLOCKS_PER_BATCH, 5000);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_raw_body_gap_keeps_acceptance_incomplete_while_the_prefix_applies() {
    // #55 930ada68: acceptance reads raw_body_unavailable_block under the coverage lock
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    common::set_vars(&db.pool, &[("raw_body_unavailable_block", &hex_of(B4))]).await;
    let a = apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    assert_eq!(a, Applied::Prefix { cursor: hex_of(B3), blocks: 2, removed: 0, accepted: 2, gap: "raw_body_unavailable".into() });
    assert_eq!(incomplete(&db).await, "raw_body_unavailable");
    assert_eq!(var(&db, "coverage_acceptance").await.as_deref(), Some("raw_body_unavailable"));
    sqlx::query("UPDATE vars SET value = '' WHERE key = 'raw_body_unavailable_block'").execute(&db.pool).await.unwrap();
    assert_eq!(apply(&db, &w, ChainDelta::default()).await, nothing("")); // quiet tip: empty success
    assert_eq!(incomplete(&db).await, "");
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_stationary_tip_backfill_uses_reachable_sink_daa_below_virtual_daa() {
    // also the backfill part of Python test_acceptance_change_during_backfill
    let (db, w) = bound().await;
    common::set_vars(&db.pool, &[("backfill_target_daa", "4")]).await;
    let mut c = db.pool.begin().await.unwrap();
    set_coverage(&mut c, "backfill", "backfill_in_progress").await.unwrap();
    c.commit().await.unwrap();
    ingest(&w, &[B1, B2, B3, B4]).await;
    let mut node = PlanNode::new();
    node.select(PAY_CHAIN);
    accept(&db, &w, &mut node).await;
    assert_eq!(incomplete(&db).await, "backfill_in_progress"); // DAA 3 < target 4
    node.select(SPEND_CHAIN);
    accept(&db, &w, &mut node).await;
    assert_eq!(cursor(&db).await, hex_of(B4));
    assert_eq!((var(&db, "coverage_backfill").await, incomplete(&db).await), (Some(String::new()), String::new()));
    let before = (state(&db).await, db.vars().await);
    accept(&db, &w, &mut node).await; // an empty authoritative answer at the stationary tip
    assert_eq!((state(&db).await, db.vars().await), before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_a_v2_payload_corroborates_and_never_rewrites_the_observation() {
    // I0.7 F-payload: a V2 corroboration that disagrees is a refusal, never a rewrite; V2 never fills a NULL
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3]).await;
    let mut wrong = accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[]);
    wrong.accepted[0].transactions[0].1 = Some(b"other".to_vec());
    let err = apply_delta(&w, w.epoch(), &hex_of(GENESIS), &Ok(wrong)).await.unwrap_err();
    assert!(err.contains("contradicts its observed payload"), "{err}");
    assert!(state(&db).await.accepted.is_empty() && state(&db).await.cursor.is_none());
    sqlx::query("UPDATE transactions SET payload = NULL WHERE transaction_id = $1").bind(hex_of(CB1)).execute(&db.pool).await.unwrap();
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    let payload: Option<Vec<u8>> = sqlx::query_scalar("SELECT payload FROM transactions WHERE transaction_id = $1")
        .bind(hex_of(CB1))
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!((payload, cursor(&db).await), (None, hex_of(B3)));
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_stealth_outputs_follow_selected_chain_acceptance_spends_and_reorgs() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4, B3B]).await;
    // a compatibility row for pay:0, observed with its transaction (stealth ingestion itself is refused, D3)
    sqlx::query(
        "INSERT INTO stealth_outputs (transaction_id, output_index, view_tag, ephemeral_pubkey, destination_pubkey, amount, \
         block_hash, block_daa_score, block_time) VALUES ($1, 0, 7, $2, $2, 30000, $3, 2, 0)",
    )
    .bind(hex_of(PAY))
    .bind("02".repeat(33))
    .bind(hex_of(B2))
    .execute(&db.pool)
    .await
    .unwrap();
    let flags = || async {
        sqlx::query_as::<_, (bool, bool)>("SELECT is_accepted, is_spent FROM stealth_outputs").fetch_one(&db.pool).await.unwrap()
    };
    assert_eq!(flags().await, (false, false));
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    assert_eq!(flags().await, (true, false));
    apply(&db, &w, accepted(&[(B4, &[SPEND])], &[])).await;
    assert_eq!(flags().await, (true, true));
    apply(&db, &w, accepted(&[(B3B, &[PAY])], &[B4, B3])).await; // spend leaves the chain, pay stays accepted
    assert_eq!(flags().await, (true, false));
    ingest(&w, &[B3C]).await;
    apply(&db, &w, accepted(&[(B3C, &[])], &[B3B])).await;
    assert_eq!(flags().await, (false, false));
    db.drop().await;
}

/// Review L2: an acceptance unit whose coverage does not change writes no coverage row (an idle poll every few
/// seconds rewrote them). The rows keep their xmin. Mutation: writing unconditionally (the previous rule) fails it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn an_unchanged_coverage_is_not_rewritten() {
    let (db, w) = bound().await;
    ingest(&w, &[B1, B2, B3, B4]).await;
    apply(&db, &w, accepted(&[(B2, &[CB1]), (B3, &[PAY])], &[])).await;
    let versions = || async {
        sqlx::query_scalar::<_, String>(
            "SELECT string_agg(key || '@' || xmin::text, ',' ORDER BY key) FROM vars \
             WHERE key LIKE 'coverage\\_%' OR key IN ('index_incomplete_reason', 'history_capabilities')",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap()
    };
    let before = versions().await;
    for _ in 0..3 {
        assert_eq!(apply(&db, &w, accepted(&[], &[])).await, nothing("")); // idle: nothing added or removed
    }
    assert_eq!(versions().await, before);
    db.drop().await;
}
