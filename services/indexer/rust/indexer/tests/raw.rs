//! Raw ingestion against a real PostgreSQL with the Goose schema (F15-F27, F-payload; Python BlocksProcessor.py and
//! test_accepted_state_db.py / test_recovery_db.py raw cases). Disposable database, see tests/common.
mod common;

use common::TestDb;
use common::chain::{CORPUS_ADDRESS, CORPUS_SCRIPT, block, hex_of, tx};
use simply_kaspa_database::models::transaction::{Transaction, TransactionBlock};
use simply_kaspa_database::query::insert;
use simply_kaspa_mapping::mapper::KaspaDbMapper;

fn mapper() -> KaspaDbMapper {
    use clap::Parser;
    KaspaDbMapper::new(simply_kaspa_cli::cli_args::CliArgs::parse_from(["indexer"]))
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn numeric_and_optional_fields_roundtrip_exactly() {
    let db = TestDb::new(Some(4)).await;
    let m = mapper();
    let mut rpc = block(7, &[5, 6], vec![tx(7, true, b"\x00\xff\x80\x41", &[]), tx(8, false, b"", &[(7, 0)])]);
    rpc.header.parents_by_level.push(vec![common::chain::h(6), common::chain::h(4)]);
    let b = m.map_block(&rpc).unwrap();
    let mut txs: Vec<Transaction> = rpc.transactions.iter().map(|t| m.map_transaction(t).unwrap()).collect();
    txs[1].outputs[0].script_public_key_address = None; // as for a script without an address
    txs[1].outputs[0].script_type = "non_standard";
    let mut legacy = txs[1].clone(); // a row stored as unavailable (NULL) by an earlier writer
    legacy.transaction_id = hex_of(9);
    legacy.payload = None;
    txs.push(legacy);
    let appearances: Vec<_> =
        txs.iter().map(|t| TransactionBlock { transaction_id: t.transaction_id.clone(), block_hash: b.hash.clone() }).collect();

    let mut c = db.pool.begin().await.unwrap();
    for h in [5, 6, 4] {
        common::insert_block(&db.pool, &hex_of(h), h as i64).await; // parents (no FK; stored for realism)
    }
    insert::insert_blocks(std::slice::from_ref(&b), &mut c).await.unwrap();
    insert::insert_block_parents(&m.map_block_parents(&rpc).unwrap(), &mut c).await.unwrap();
    assert_eq!(insert::insert_new_transactions(&txs, &mut c).await.unwrap(), 3);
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
    assert_eq!((outs[1].6.as_str(), outs[1].7.as_deref()), ("non_standard", None));
    let inputs: Vec<(String, i32, String, i32, i32, i64, i32)> = sqlx::query_as(
        "SELECT transaction_id, input_index, previous_outpoint_hash, previous_outpoint_index, sig_op_count, sequence,
                length(signature_script) FROM tx_inputs ORDER BY id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(inputs[0], (hex_of(8), 0, hex_of(7), 0, 1, 0, 3739));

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
