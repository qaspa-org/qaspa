//! Raw ingestion against a real PostgreSQL with the Goose schema (F15-F27, F-payload; Python BlocksProcessor.py and
//! test_accepted_state_db.py / test_recovery_db.py raw cases). Disposable database, see tests/common.
mod common;

use common::TestDb;
use common::chain::{CORPUS_ADDRESS, CORPUS_SCRIPT, block, h, hex_of, tx};
use kaspa_rpc_core::RpcBlock;
use simply_kaspa_database::client::{BLOCK_TIME_LOCK_ID, KaspaDbClient};
use simply_kaspa_database::models::transaction::{Transaction, TransactionBlock};
use simply_kaspa_database::query::insert;
use simply_kaspa_indexer::address_mapping::{MapperLimits, map_once};
use simply_kaspa_indexer::blocks::fetch_blocks::BodyIndex;
use simply_kaspa_indexer::blocks::process_blocks::{RawCluster, RawCommit, StoredBodies};
use simply_kaspa_mapping::mapper::KaspaDbMapper;

fn mapper() -> KaspaDbMapper {
    KaspaDbMapper::new()
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn numeric_and_optional_fields_roundtrip_exactly() {
    let db = TestDb::current().await;
    let m = mapper();
    let mut rpc = block(7, &[5, 6], vec![tx(7, true, b"\x00\xff\x80\x41", &[]), tx(8, false, b"", &[(7, 0)])]);
    // A real public fixture witness through the raw mapper and SQL. The synthetic surrounding tx is not signed.
    let corpus: serde_json::Value =
        serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../testing/fixtures/pq_payment_87.json")))
            .unwrap();
    let payment = &corpus["cases"][0]["transaction"];
    let witness = hex::decode(payment["inputs"][0]["witness_hex"].as_str().unwrap()).unwrap();
    assert_eq!(witness.len(), 7226);
    let pilot_witness = std::mem::replace(&mut rpc.transactions[1].inputs[0].signature_script, witness.clone());
    let address = corpus["keys"][5]["address"].as_str().unwrap();
    let script = hex::decode(payment["outputs"][0]["script_hex"].as_str().unwrap()).unwrap();
    assert_eq!(payment["outputs"][0]["script_hex"], corpus["keys"][5]["script_hex"]);
    let output = &mut rpc.transactions[1].outputs[0];
    output.script_public_key = kaspa_rpc_core::RpcScriptPublicKey::from_vec(1, script.clone());
    output.verbose_data.as_mut().unwrap().script_public_key_address = kaspa_rpc_core::RpcAddress::try_from(address).unwrap();
    rpc.header.parents_by_level.push(vec![common::chain::h(6), common::chain::h(4)]);
    let b = m.map_block(&rpc).unwrap();
    let mut txs: Vec<Transaction> = rpc.transactions.iter().map(|t| m.map_transaction(t).unwrap()).collect();
    let mut legacy = txs[1].clone(); // a row stored as unavailable (NULL) by an earlier writer
    legacy.transaction_id = hex_of(9);
    legacy.payload = None;
    legacy.inputs[0].signature_script = pilot_witness;
    legacy.outputs[0].script_public_key_address = None;
    legacy.outputs[0].script_type = "non_standard";
    txs.push(legacy);
    let appearances: Vec<_> =
        txs.iter().map(|t| TransactionBlock { transaction_id: t.transaction_id.clone(), block_hash: b.hash.clone() }).collect();

    let mut c = db.pool.begin().await.unwrap();
    for h in [5, 6, 4] {
        common::insert_block(&db.pool, &hex_of(h), h as i64).await; // parents (no FK; stored for realism)
    }
    insert::insert_blocks(std::slice::from_ref(&b), &mut c).await.unwrap();
    insert::insert_block_parents(&m.map_block_parents(&rpc).unwrap(), &mut c).await.unwrap();
    assert_eq!(insert::insert_new_transactions(&txs.iter().collect::<Vec<_>>(), &mut c).await.unwrap(), 3);
    assert_eq!(insert::insert_transaction_blocks(&appearances, &mut c).await.unwrap(), 3);
    c.commit().await.unwrap();

    let row: (String, String, f64, i64, i64, i64, i16, String) = sqlx::query_as(
        "SELECT nonce::text, blue_work, difficulty, bits, daa_score, timestamp, version, selected_parent_hash FROM blocks WHERE hash = $1",
    )
    .bind(&b.hash)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(row, ((u64::MAX - 7).to_string(), "7".into(), 1.5, 0x1e7fffff, 7, 1_700_000_000_007, 1, hex_of(5)));
    let parents: Vec<(String, i16)> =
        sqlx::query_as("SELECT parent_hash, parent_level FROM block_parents WHERE block_hash = $1 ORDER BY parent_hash")
            .bind(&b.hash)
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(parents, vec![(hex_of(4), 1), (hex_of(5), 0), (hex_of(6), 0)]);

    type TxRow = (String, String, i16, i64, String, i64, Option<Vec<u8>>, i64, i64, bool);
    let rows: Vec<TxRow> = sqlx::query_as(
        "SELECT transaction_id, hash, version, lock_time, subnetwork_id, gas, payload, mass, block_time, is_accepted
         FROM transactions ORDER BY transaction_id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    let coinbase = format!("01{}", "00".repeat(19));
    assert_eq!(
        rows[0],
        (hex_of(7), hex_of(107), 0, 0, coinbase, 0, Some(vec![0x00, 0xff, 0x80, 0x41]), 4921, 1_700_000_000_007, false)
    );
    assert_eq!(rows[1].6, Some(vec![])); // known empty is b"", never NULL
    assert_eq!(rows[2].6, None); // unavailable stays NULL

    type OutRow = (i64, String, i32, i64, Vec<u8>, i16, String, Option<String>, bool);
    let outs: Vec<OutRow> = sqlx::query_as(
        "SELECT id, transaction_id, output_index, amount, script_public_key, script_version, script_type::text,
                script_public_key_address, is_spent FROM tx_outputs ORDER BY id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(outs.iter().map(|o| o.1.clone()).collect::<Vec<_>>(), vec![hex_of(7), hex_of(8), hex_of(9)]); // id order = given order
    let o = &outs[0];
    assert_eq!((o.2, o.3, o.5, o.6.as_str(), o.7.as_deref(), o.8), (0, 7_000, 1, "pubkey_mldsa_hash", Some(CORPUS_ADDRESS), false));
    assert_eq!(o.4, hex::decode(CORPUS_SCRIPT).unwrap());
    assert_eq!((outs[1].6.as_str(), outs[1].7.as_deref()), ("pubkey_mldsa_hash", Some(address)));
    assert_eq!(outs[1].4, script);
    assert_eq!((outs[2].6.as_str(), outs[2].7.as_deref()), ("non_standard", None));
    let root: String =
        sqlx::query_scalar("SELECT utxo_commitment FROM blocks WHERE hash = $1").bind(&b.hash).fetch_one(&db.pool).await.unwrap();
    assert_eq!(root, rpc.header.utxo_commitment.to_string());
    type InputRow = (String, i32, String, i32, i32, i64, Vec<u8>);
    let inputs: Vec<InputRow> = sqlx::query_as(
        "SELECT transaction_id, input_index, previous_outpoint_hash, previous_outpoint_index, sig_op_count, sequence,
                signature_script FROM tx_inputs ORDER BY id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(inputs[0], (hex_of(8), 0, hex_of(7), 0, 1, 0, witness));
    assert_eq!(inputs[1].6, vec![0xab; 3739]);

    // a re-observed block updates its observation in place and keeps what acceptance and others wrote
    sqlx::query("UPDATE blocks SET is_chain_block = TRUE, miner_address = 'm' WHERE hash = $1")
        .bind(&b.hash)
        .execute(&db.pool)
        .await
        .unwrap();
    let mut c = db.pool.begin().await.unwrap();
    insert::insert_blocks(std::slice::from_ref(&b), &mut c).await.unwrap();
    assert_eq!(insert::insert_block_parents(&m.map_block_parents(&rpc).unwrap(), &mut c).await.unwrap(), 0);
    assert_eq!(insert::insert_transaction_blocks(&appearances, &mut c).await.unwrap(), 0);
    c.commit().await.unwrap();
    let kept: (bool, Option<String>, i64) =
        sqlx::query_as("SELECT is_chain_block, miner_address, (SELECT count(*) FROM transaction_blocks) FROM blocks WHERE hash = $1")
            .bind(&b.hash)
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(kept, (true, Some("m".into()), 3));
    db.drop().await;
}

async fn writer(db: &TestDb) -> KaspaDbClient {
    let mut c = KaspaDbClient::new(&db.url, 4).await.unwrap();
    c.hold_writer_lock().await.unwrap();
    c
}

fn cluster(blocks: &[RpcBlock]) -> RawCluster {
    let mut c = RawCluster::default();
    for b in blocks {
        c.add_block(&mapper(), b).unwrap();
    }
    c
}

/// Every row of every table, as text in a stable order: what an independent SQL observer sees.
async fn rows(db: &TestDb) -> Vec<String> {
    let mut out = vec![];
    for (table, _) in db.snapshot().await {
        let mut r: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT '{table} ' || (to_jsonb(t) - 'created_at')::text FROM {table} t ORDER BY 1"
        )))
        .fetch_all(&db.pool)
        .await
        .unwrap();
        out.append(&mut r);
    }
    out
}

async fn count(db: &TestDb, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&db.pool).await.unwrap()
}

async fn var(db: &TestDb, key: &str) -> Option<String> {
    db.vars().await.into_iter().find(|(k, _)| k == key).and_then(|(_, v)| v)
}

/// B1 mines cb1; B2 holds pay (spends cb1:0); B3 holds pay again (a second appearance); B4 holds spend (pay:0).
fn chain() -> Vec<RpcBlock> {
    vec![
        block(1, &[0], vec![tx(1, true, b"\x00\xff\x80\x41", &[])]),
        block(2, &[1], vec![tx(2, true, b"", &[]), tx(30, false, b"\x01", &[(1, 0)])]),
        block(3, &[2], vec![tx(3, true, b"", &[]), tx(30, false, b"\x01", &[(1, 0)])]),
        block(4, &[3], vec![tx(4, true, b"", &[]), tx(40, false, b"", &[(30, 0)])]),
    ]
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_observed_transaction_has_no_monetary_effect() {
    let db = TestDb::current().await;
    let w = writer(&db).await;
    let stored = cluster(&chain()).commit(&w, w.epoch()).await.unwrap();
    assert_eq!(stored, RawCommit { blocks: 4, refetched: 0, new_transactions: 6, new_appearances: 7 });
    // observed rows only: nothing accepted, spent or projected, no chain flag, no acceptance cursor
    for (sql, expected) in [
        ("SELECT count(*) FROM transactions WHERE NOT is_accepted AND accepting_block_hash IS NULL", 6),
        ("SELECT count(*) FROM tx_outputs WHERE NOT is_spent AND spending_tx_id IS NULL", 6),
        ("SELECT count(*) FROM tx_inputs", 2),
        ("SELECT count(*) FROM blocks WHERE NOT is_chain_block", 4),
        (
            "SELECT (SELECT count(*) FROM utxos) + (SELECT count(*) FROM address_tx) + (SELECT count(*) FROM stealth_outputs)
            + (SELECT count(*) FROM tx_id_address_mapping)",
            0,
        ),
    ] {
        assert_eq!(count(&db, sql).await, expected, "{sql}");
    }
    assert_eq!(var(&db, "raw_last_block_hash").await, Some(hex_of(4)));
    assert_eq!(var(&db, "vspc_last_start_hash").await, None);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_duplicate_delta_and_duplicate_appearance() {
    let db = TestDb::current().await;
    let w = writer(&db).await;
    let blocks = chain();
    cluster(&blocks[..2]).commit(&w, w.epoch()).await.unwrap();
    // the second appearance of pay arrives in a later cluster, after pay itself is stored
    let later = cluster(&blocks[2..]).commit(&w, w.epoch()).await.unwrap();
    assert_eq!((later.new_transactions, later.new_appearances), (3, 4)); // cb3, cb4, spend; pay is stored
    let pay = hex_of(30);
    let appearances: Vec<String> =
        sqlx::query_scalar("SELECT block_hash FROM transaction_blocks WHERE transaction_id = $1 ORDER BY 1")
            .bind(&pay)
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(appearances, vec![hex_of(2), hex_of(3)]); // every appearance, not one representative block
    assert_eq!(count(&db, &format!("SELECT count(*) FROM tx_outputs WHERE transaction_id = '{pay}'")).await, 1);
    assert_eq!(count(&db, &format!("SELECT count(*) FROM tx_inputs WHERE transaction_id = '{pay}'")).await, 1);
    // the same response again (a replay from the durable cursor): nothing new, nothing changed
    let before = rows(&db).await;
    let again = cluster(&blocks).commit(&w, w.epoch()).await.unwrap();
    assert_eq!(again, RawCommit { blocks: 4, refetched: 4, new_transactions: 0, new_appearances: 0 });
    assert_eq!(rows(&db).await, before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_crash_while_reobserving_accepted_blocks_keeps_their_rows() {
    let db = TestDb::current().await;
    let w = writer(&db).await;
    cluster(&chain()).commit(&w, w.epoch()).await.unwrap();
    // acceptance state as acceptance writes it (I3): chain flags, acceptance, spend, projections and the cursor
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "UPDATE blocks SET is_chain_block = TRUE WHERE hash IN ('{b2}', '{b3}');
         UPDATE transactions SET is_accepted = TRUE, accepting_block_hash = '{b3}', accepting_block_blue_score = 3,
             accepting_block_time = 9 WHERE transaction_id IN ('{cb1}', '{pay}');
         UPDATE tx_outputs SET is_spent = TRUE, spending_tx_id = '{pay}', spending_input_index = 0 WHERE transaction_id = '{cb1}';
         INSERT INTO utxos (transaction_id, output_index, address, amount, script_public_key, script_type, block_daa_score)
             VALUES ('{pay}', 0, 'a', 30000, '\\x01', 'pubkey_mldsa_hash', 3);
         INSERT INTO address_tx (address, transaction_id, is_input, amount, block_daa_score, block_time)
             VALUES ('a', '{pay}', FALSE, 30000, 3, 9);
         INSERT INTO vars (key, value) VALUES ('vspc_last_start_hash', '{b3}');",
        b2 = hex_of(2),
        b3 = hex_of(3),
        cb1 = hex_of(1),
        pay = hex_of(30)
    )))
    .execute(&db.pool)
    .await
    .unwrap();
    // raw progress is telemetry that a re-observation may move; everything else must stay exactly as it was
    let without_progress = |r: Vec<String>| r.into_iter().filter(|r| !r.contains("raw_last_block_hash")).collect::<Vec<_>>();
    let accepted = without_progress(rows(&db).await);
    // a restart re-observes from the durable cursor, in other cluster boundaries: no clearing, no reset (B03, Tβ02)
    for (part, last) in [(&chain()[1..3], 3), (&chain()[..], 4)] {
        cluster(part).commit(&w, w.epoch()).await.unwrap();
        assert_eq!(without_progress(rows(&db).await), accepted);
        assert_eq!(var(&db, "raw_last_block_hash").await, Some(hex_of(last)));
    }
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_crash_before_raw_commit() {
    let db = TestDb::current().await;
    let w = writer(&db).await;
    let blocks = chain();
    cluster(&blocks[..1]).commit(&w, w.epoch()).await.unwrap();
    let before = rows(&db).await;
    // the process loses its writer session just before the commit: the fence refuses, nothing is visible (a transient
    // refusal while nobody holds the lock: the lock must be taken again before a retry, I3 follow-up)
    let staged = cluster(&blocks[1..]);
    sqlx::query("SELECT pg_terminate_backend($1)").bind(w.writer_session_pid().unwrap()).execute(&db.pool).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let refused = staged.commit(&w, w.epoch()).await.unwrap_err();
    assert!(refused.transient && refused.starts_with("indexer writer session ended"), "{refused:?}");
    assert_eq!(rows(&db).await, before);
    // the replacement writer stores the same cluster again (replay from the durable state), exactly once
    let replacement = writer(&db).await;
    assert_eq!(staged.commit(&replacement, replacement.epoch()).await.unwrap().new_appearances, 6);
    assert_eq!(count(&db, "SELECT count(*) FROM transaction_blocks").await, 7);
    // a failure in the middle of the unit (a contradicting stored payload) also leaves nothing of the cluster
    let before = rows(&db).await;
    let mut conflicting = blocks[1].clone();
    conflicting.transactions[1].payload = vec![0x02];
    let bad = cluster(&[block(5, &[4], vec![tx(5, true, b"", &[])]), conflicting]);
    assert_eq!(
        bad.commit(&replacement, replacement.epoch()).await.unwrap_err(),
        format!("conflicting payload for stored transaction {}", hex_of(30))
    );
    assert_eq!(rows(&db).await, before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn test_payload_bytes_preserve_history_and_fill_only_missing_rows_on_reobservation() {
    let db = TestDb::current().await;
    let w = writer(&db).await;
    let payloads = || async {
        let r: Vec<(String, Option<Vec<u8>>)> =
            sqlx::query_as("SELECT transaction_id, payload FROM transactions ORDER BY 1").fetch_all(&db.pool).await.unwrap();
        r.into_iter().collect::<std::collections::HashMap<_, _>>()
    };
    let blocks = chain();
    cluster(&blocks[..1]).commit(&w, w.epoch()).await.unwrap();
    // pay was stored by an earlier writer without its payload (unavailable)
    sqlx::query(
        "INSERT INTO transactions (transaction_id, hash, version, lock_time, subnetwork_id, mass) VALUES ($1, 'x', 0, 0, '00', 0)",
    )
    .bind(hex_of(30))
    .execute(&db.pool)
    .await
    .unwrap();
    cluster(&blocks[1..]).commit(&w, w.epoch()).await.unwrap();
    let p = payloads().await;
    assert_eq!(p[&hex_of(1)], Some(vec![0x00, 0xff, 0x80, 0x41])); // coinbase payload (miner data), exact bytes
    assert_eq!(p[&hex_of(2)], Some(vec![])); // known empty, not NULL
    assert_eq!(p[&hex_of(30)], Some(vec![0x01])); // the unavailable payload is filled by the observation
    assert_eq!(p[&hex_of(40)], Some(vec![])); // an observed, never accepted transaction keeps its raw bytes too
    assert_eq!(count(&db, "SELECT count(*) FROM transactions WHERE is_accepted").await, 0);
    // contradictory bytes under the same transaction ID are refused against the stored row, nothing is substituted
    let before = rows(&db).await;
    let mut contradicting = blocks[3].clone();
    contradicting.transactions[1].payload = vec![0x09];
    assert!(
        cluster(&[contradicting]).commit(&w, w.epoch()).await.unwrap_err().starts_with("conflicting payload for stored transaction")
    );
    assert_eq!(rows(&db).await, before);
    db.drop().await;
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_stored_gap_body_clears_the_raw_gap_and_raw_progress_never_moves_the_cursor() {
    let db = TestDb::current().await;
    let w = writer(&db).await;
    common::set_vars(&db.pool, &[("raw_body_unavailable_block", &hex_of(3)), ("vspc_last_start_hash", &hex_of(1))]).await;
    let blocks = chain();
    cluster(&blocks[..2]).commit(&w, w.epoch()).await.unwrap();
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(hex_of(3))); // its body is still not stored
    let staged = cluster(&blocks[2..]);
    let bodies = StoredBodies { cluster: &staged, database: &w };
    assert_eq!(bodies.stored(&[h(2), h(3), h(9)]).await.unwrap(), [h(2), h(3)].into()); // stored, staged; 9 neither
    staged.commit(&w, w.epoch()).await.unwrap();
    assert_eq!(var(&db, "raw_body_unavailable_block").await, Some(String::new()));
    assert_eq!(var(&db, "raw_last_block_hash").await, Some(hex_of(4)));
    assert_eq!(var(&db, "vspc_last_start_hash").await, Some(hex_of(1)));
    db.drop().await;
}

/// Block `n` with the header timestamp `at` (ms after 1_700_000_000_000), its transactions' block_time with it.
fn timed(n: u8, parents: &[u8], at: u64, transactions: Vec<kaspa_rpc_core::RpcTransaction>) -> RpcBlock {
    let mut b = block(n, parents, transactions);
    b.header.timestamp = 1_700_000_000_000 + at;
    for t in &mut b.transactions {
        t.verbose_data.as_mut().unwrap().block_time = b.header.timestamp;
    }
    b
}

async fn block_times(db: &TestDb, table: &str, id: &str) -> Vec<Option<i64>> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT block_time FROM {table} WHERE transaction_id = $1 ORDER BY 1")))
        .bind(id)
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

/// `transactions.block_time` is the earliest stored containing block's timestamp, whatever the observation order:
/// within one cluster, and when a later cluster stores an earlier parallel block. A mapping row that copied the old
/// value follows. Mutations: dropping `settle_block_times` from the commit (first observed wins: 1_700_000_000_050
/// stays) or its mapping update (the mapping keeps 1_700_000_000_050) fail it.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn block_time_is_the_earliest_stored_appearance_in_any_observation_order() {
    let db = TestDb::new(Some(4)).await;
    let w = writer(&db).await;
    let (pay, other) = (hex_of(30), hex_of(31));
    // one cluster, the later appearance first: pay in B5 (t=50) then in the parallel B6 (t=20)
    cluster(&[
        timed(5, &[0], 50, vec![tx(5, true, b"", &[]), tx(30, false, b"", &[(5, 0)])]),
        timed(6, &[0], 20, vec![tx(6, true, b"", &[]), tx(30, false, b"", &[(5, 0)])]),
    ])
    .commit(&w, w.epoch())
    .await
    .unwrap();
    assert_eq!(block_times(&db, "transactions", &pay).await, vec![Some(1_700_000_000_020)]);

    // a stored transaction, then mapped, then an earlier parallel block in a later cluster
    cluster(&[timed(7, &[5, 6], 90, vec![tx(7, true, b"", &[]), tx(31, false, b"", &[(7, 0)])])]).commit(&w, w.epoch()).await.unwrap();
    let pass = map_once(&w, MapperLimits::default()).await.unwrap();
    assert!(pass.outputs > 0);
    assert_eq!(block_times(&db, "tx_id_address_mapping", &other).await, vec![Some(1_700_000_000_090)]);
    let changed = cluster(&[timed(8, &[5, 6], 60, vec![tx(8, true, b"", &[]), tx(31, false, b"", &[(7, 0)])])]);
    changed.commit(&w, w.epoch()).await.unwrap();
    assert_eq!(block_times(&db, "transactions", &other).await, vec![Some(1_700_000_000_060)]);
    assert_eq!(block_times(&db, "tx_id_address_mapping", &other).await, vec![Some(1_700_000_000_060)]);
    // a later appearance never raises it, and a replay changes nothing
    cluster(&[timed(9, &[8], 95, vec![tx(9, true, b"", &[]), tx(31, false, b"", &[(7, 0)])])]).commit(&w, w.epoch()).await.unwrap();
    assert_eq!(block_times(&db, "transactions", &other).await, vec![Some(1_700_000_000_060)]);
    let times = "SELECT string_agg(transaction_id || ':' || block_time, ',' ORDER BY transaction_id, block_time) \
                 FROM (SELECT transaction_id, block_time FROM transactions UNION ALL \
                       SELECT transaction_id, block_time FROM tx_id_address_mapping) t";
    let settled: String = sqlx::query_scalar(times).fetch_one(&db.pool).await.unwrap();
    changed.commit(&w, w.epoch()).await.unwrap(); // a replay moves only the raw progress marker
    assert_eq!(sqlx::query_scalar::<_, String>(times).fetch_one(&db.pool).await.unwrap(), settled);
    db.drop().await;
}

/// A mapping pass holds `BLOCK_TIME_LOCK_ID` for its whole transaction, so a raw commit that lowers a copied
/// block_time waits for the pass to commit and then corrects the rows it inserted. Mutation: the mapper without the
/// lock completes while another session holds it, and fails this test.
#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn a_mapping_pass_waits_for_the_block_time_lock() {
    let db = TestDb::new(Some(4)).await;
    let w = writer(&db).await;
    cluster(&chain()).commit(&w, w.epoch()).await.unwrap();
    let mut holder = db.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(BLOCK_TIME_LOCK_ID).execute(&mut *holder).await.unwrap();
    let waiting = tokio::time::timeout(std::time::Duration::from_secs(2), map_once(&w, MapperLimits::default())).await;
    assert!(waiting.is_err(), "the mapping pass ran while the block-time lock was held");
    holder.rollback().await.unwrap();
    assert!(map_once(&w, MapperLimits::default()).await.unwrap().outputs > 0);
    db.drop().await;
}

/// The staged size counts each transaction once, however many blocks carry it, and grows with its scripts (second
/// pass M1). B2 and B3 both carry pay (3739-byte signature script); spend has another.
#[test]
fn staged_bytes_count_each_transaction_once() {
    let blocks = chain();
    let once = cluster(&blocks).bytes;
    assert!((2 * 3739..3 * 3739).contains(&once), "{once}");
    let mut again = cluster(&blocks);
    again.add_block(&mapper(), &blocks[2]).unwrap(); // B3 staged again
    assert_eq!(again.bytes, once);
}
