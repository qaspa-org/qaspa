use sqlx::{AssertSqlSafe, Error, PgConnection};
use std::collections::HashMap;

use crate::client::BLOCK_TIME_LOCK_ID;
use crate::models::block::Block;
use crate::models::block_parent::BlockParent;
use crate::models::transaction::{Transaction, TransactionBlock};
use crate::query::common::generate_placeholders;

// Qaspa: the raw rows of the Goose schema (storage A, I0.5), written on the caller's transaction so that one raw
// cluster commits as a unit (F17). Each statement is chunked below the 65535 bind-parameter limit. Rows are inserted
// in the order given: tx_outputs/tx_inputs ids (BIGSERIAL) follow it, as the Python writer's do (F24, F41).

fn chunk_rows(columns: usize) -> usize {
    65535 / columns
}

/// Insert new blocks; a re-observed block updates its observed columns in place. It is never deleted, which would
/// cascade to its appearances and parents; `is_chain_block` and the miner columns are kept (Python `session.merge`).
pub async fn insert_blocks(blocks: &[Block], c: &mut PgConnection) -> Result<u64, Error> {
    const COLS: usize = 14;
    let mut rows = 0;
    for chunk in blocks.chunks(chunk_rows(COLS)) {
        let sql = format!(
            "INSERT INTO blocks (hash, accepted_id_merkle_root, difficulty, selected_parent_hash, bits, blue_score, blue_work,
                daa_score, hash_merkle_root, nonce, pruning_point, timestamp, utxo_commitment, version)
             SELECT h, a, d, s, b, bs, bw, ds, m, n::numeric, p, t, u, v FROM (VALUES {}) AS r(h, a, d, s, b, bs, bw, ds, m, n, p, t, u, v)
             ON CONFLICT (hash) DO UPDATE SET accepted_id_merkle_root = EXCLUDED.accepted_id_merkle_root,
                difficulty = EXCLUDED.difficulty, selected_parent_hash = EXCLUDED.selected_parent_hash, bits = EXCLUDED.bits,
                blue_score = EXCLUDED.blue_score, blue_work = EXCLUDED.blue_work, daa_score = EXCLUDED.daa_score,
                hash_merkle_root = EXCLUDED.hash_merkle_root, nonce = EXCLUDED.nonce, pruning_point = EXCLUDED.pruning_point,
                timestamp = EXCLUDED.timestamp, utxo_commitment = EXCLUDED.utxo_commitment, version = EXCLUDED.version",
            generate_placeholders(chunk.len(), COLS)
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for b in chunk {
            query = query
                .bind(&b.hash)
                .bind(&b.accepted_id_merkle_root)
                .bind(b.difficulty)
                .bind(&b.selected_parent_hash)
                .bind(b.bits)
                .bind(b.blue_score)
                .bind(&b.blue_work)
                .bind(b.daa_score)
                .bind(&b.hash_merkle_root)
                .bind(b.nonce.to_string())
                .bind(&b.pruning_point)
                .bind(b.timestamp)
                .bind(&b.utxo_commitment)
                .bind(b.version);
        }
        rows += query.execute(&mut *c).await?.rows_affected();
    }
    Ok(rows)
}

/// Parent links not stored yet; a block's parents are immutable, so none is deleted or changed.
pub async fn insert_block_parents(block_parents: &[BlockParent], c: &mut PgConnection) -> Result<u64, Error> {
    const COLS: usize = 3;
    let mut rows = 0;
    for chunk in block_parents.chunks(chunk_rows(COLS)) {
        let sql = format!(
            "INSERT INTO block_parents (block_hash, parent_hash, parent_level) VALUES {} ON CONFLICT DO NOTHING",
            generate_placeholders(chunk.len(), COLS)
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for p in chunk {
            query = query.bind(&p.block_hash).bind(&p.parent_hash).bind(p.parent_level);
        }
        rows += query.execute(&mut *c).await?.rows_affected();
    }
    Ok(rows)
}

/// The stored payload of each of `ids` that is stored (`None` = stored as unavailable).
pub async fn select_transaction_payloads(ids: &[String], c: &mut PgConnection) -> Result<HashMap<String, Option<Vec<u8>>>, Error> {
    let rows: Vec<(String, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT transaction_id, payload FROM transactions WHERE transaction_id = ANY($1)")
            .bind(ids)
            .fetch_all(c)
            .await?;
    Ok(rows.into_iter().collect())
}

/// Fill a payload stored as unavailable; a known payload is never overwritten.
pub async fn fill_transaction_payload(transaction_id: &str, payload: &[u8], c: &mut PgConnection) -> Result<u64, Error> {
    Ok(sqlx::query("UPDATE transactions SET payload = $2 WHERE transaction_id = $1 AND payload IS NULL")
        .bind(transaction_id)
        .bind(payload)
        .execute(c)
        .await?
        .rows_affected())
}

/// New transactions with all their outputs and inputs. The caller passes only transactions that are not stored: a
/// stored one keeps its rows and its accepted/spent state (Python `_add_txs`).
pub async fn insert_new_transactions(transactions: &[&Transaction], c: &mut PgConnection) -> Result<u64, Error> {
    const COLS: usize = 9;
    let mut rows = 0;
    for chunk in transactions.chunks(chunk_rows(COLS)) {
        let sql = format!(
            "INSERT INTO transactions (transaction_id, hash, version, lock_time, subnetwork_id, gas, payload, mass, block_time)
             VALUES {}",
            generate_placeholders(chunk.len(), COLS)
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for t in chunk {
            query = query
                .bind(&t.transaction_id)
                .bind(&t.hash)
                .bind(t.version)
                .bind(t.lock_time)
                .bind(&t.subnetwork_id)
                .bind(t.gas)
                .bind(&t.payload)
                .bind(t.mass)
                .bind(t.block_time);
        }
        rows += query.execute(&mut *c).await?.rows_affected();
    }
    let outputs: Vec<_> = transactions.iter().flat_map(|t| t.outputs.iter().map(move |o| (&t.transaction_id, o))).collect();
    for chunk in outputs.chunks(chunk_rows(7)) {
        let sql = format!(
            "INSERT INTO tx_outputs (transaction_id, output_index, amount, script_public_key, script_version, script_type,
                script_public_key_address)
             SELECT t, i, a, s, v, y::script_type, d FROM (VALUES {}) AS r(t, i, a, s, v, y, d)",
            generate_placeholders(chunk.len(), 7)
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for (tx_id, o) in chunk {
            query = query
                .bind(*tx_id)
                .bind(o.output_index)
                .bind(o.amount)
                .bind(&o.script_public_key)
                .bind(o.script_version)
                .bind(o.script_type)
                .bind(&o.script_public_key_address);
        }
        query.execute(&mut *c).await?;
    }
    let inputs: Vec<_> = transactions.iter().flat_map(|t| t.inputs.iter().map(move |i| (&t.transaction_id, i))).collect();
    for chunk in inputs.chunks(chunk_rows(7)) {
        let sql = format!(
            "INSERT INTO tx_inputs (transaction_id, input_index, previous_outpoint_hash, previous_outpoint_index,
                signature_script, sig_op_count, sequence) VALUES {}",
            generate_placeholders(chunk.len(), 7)
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for (tx_id, i) in chunk {
            query = query
                .bind(*tx_id)
                .bind(i.input_index)
                .bind(&i.previous_outpoint_hash)
                .bind(i.previous_outpoint_index)
                .bind(&i.signature_script)
                .bind(i.sig_op_count)
                .bind(i.sequence);
        }
        query.execute(&mut *c).await?;
    }
    Ok(rows)
}

/// Appearances (transaction, block) not stored yet: every observed pair is kept, also for a stored transaction.
pub async fn insert_transaction_blocks(appearances: &[TransactionBlock], c: &mut PgConnection) -> Result<u64, Error> {
    const COLS: usize = 2;
    let mut rows = 0;
    for chunk in appearances.chunks(chunk_rows(COLS)) {
        let sql = format!(
            "INSERT INTO transaction_blocks (transaction_id, block_hash) VALUES {} ON CONFLICT DO NOTHING",
            generate_placeholders(chunk.len(), COLS)
        );
        let mut query = sqlx::query(AssertSqlSafe(sql));
        for a in chunk {
            query = query.bind(&a.transaction_id).bind(&a.block_hash);
        }
        rows += query.execute(&mut *c).await?.rows_affected();
    }
    Ok(rows)
}

/// `transactions.block_time` of the given transactions becomes the earliest timestamp of their stored containing
/// blocks, so it no longer depends on which appearance a writer observed first (a transaction is often mined in
/// several parallel blocks). A node serves a transaction's `block_time` as its containing block's header timestamp,
/// so this is the minimum over the stored appearances. Run after the appearances are stored. A copied value in
/// `tx_id_address_mapping` follows under `BLOCK_TIME_LOCK_ID`, so a concurrent mapping pass that read the old value
/// commits first and is corrected here. Returns how many transactions changed.
pub async fn settle_block_times(ids: &[String], c: &mut PgConnection) -> Result<u64, Error> {
    if ids.is_empty() {
        return Ok(0);
    }
    let changed: Vec<String> = sqlx::query_scalar(
        "UPDATE transactions t SET block_time = m.block_time \
         FROM (SELECT tb.transaction_id, min(b.timestamp) AS block_time FROM transaction_blocks tb \
               JOIN blocks b ON b.hash = tb.block_hash WHERE tb.transaction_id = ANY($1) GROUP BY tb.transaction_id) m \
         WHERE t.transaction_id = m.transaction_id AND t.block_time IS DISTINCT FROM m.block_time \
         RETURNING t.transaction_id",
    )
    .bind(ids)
    .fetch_all(&mut *c)
    .await?;
    if changed.is_empty() {
        return Ok(0);
    }
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(BLOCK_TIME_LOCK_ID).execute(&mut *c).await?;
    sqlx::query(
        "UPDATE tx_id_address_mapping m SET block_time = t.block_time FROM transactions t \
         WHERE t.transaction_id = ANY($1) AND m.transaction_id = t.transaction_id AND m.block_time IS DISTINCT FROM t.block_time",
    )
    .bind(&changed)
    .execute(&mut *c)
    .await?;
    Ok(changed.len() as u64)
}
