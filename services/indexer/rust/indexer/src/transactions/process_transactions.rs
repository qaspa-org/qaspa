// Qaspa: the upstream transaction worker (its own commits, a wait for the VCP to run ahead, the composite-array
// `transactions` layout) is removed: raw transactions are stored with their blocks in one raw unit (F17, B08,
// I2.2/I2.3). The two address helpers stay for the upstream acceptance path until I3 replaces it.
use futures_util::{StreamExt, stream};
use log::debug;
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_database::models::address_transaction::AddressTransaction;
use simply_kaspa_database::models::script_transaction::ScriptTransaction;
use std::cmp::min;
use std::time::Instant;

pub async fn insert_tx_addr(batch_scale: f64, batch_concurrency: i8, values: Vec<AddressTransaction>, database: KaspaDbClient) -> u64 {
    let batch_size = min((650f64 * batch_scale) as u16, 21000) as usize;
    let key = "addresses_transactions";
    let start_time = Instant::now();
    debug!("Processing {} {}", values.len(), key);
    let mut values = values;
    values
        .sort_by(|a, b| a.address.cmp(&b.address).then(a.block_time.cmp(&b.block_time)).then(a.transaction_id.cmp(&b.transaction_id)));
    let chunks: Vec<Vec<_>> = values.chunks(batch_size).map(|c| c.to_vec()).collect();
    let rows_affected = stream::iter(chunks.into_iter().map(|chunk| {
        let db = database.clone();
        async move { db.insert_address_transactions(&chunk).await.unwrap_or_else(|e| panic!("Insert {key} FAILED: {e}")) }
    }))
    .buffer_unordered(batch_concurrency as usize)
    .fold(0, |acc, rows| async move { acc + rows })
    .await;
    debug!("Committed {} {} in {}ms", rows_affected, key, start_time.elapsed().as_millis());
    rows_affected
}

pub async fn insert_tx_script(
    batch_scale: f64,
    batch_concurrency: i8,
    values: Vec<ScriptTransaction>,
    database: KaspaDbClient,
) -> u64 {
    let batch_size = min((800f64 * batch_scale) as u16, 21000) as usize;
    let key = "scripts_transactions";
    let start_time = Instant::now();
    debug!("Processing {} {}", values.len(), key);
    let mut values = values;
    values.sort_by(|a, b| {
        a.script_public_key
            .cmp(&b.script_public_key)
            .then(a.block_time.cmp(&b.block_time))
            .then(a.transaction_id.cmp(&b.transaction_id))
    });
    let chunks: Vec<Vec<_>> = values.chunks(batch_size).map(|c| c.to_vec()).collect();
    let rows_affected = stream::iter(chunks.into_iter().map(|chunk| {
        let db = database.clone();
        async move { db.insert_script_transactions(&chunk).await.unwrap_or_else(|e| panic!("Insert {key} FAILED: {e}")) }
    }))
    .buffer_unordered(batch_concurrency as usize)
    .fold(0, |acc, rows| async move { acc + rows })
    .await;
    debug!("Committed {} {} in {}ms", rows_affected, key, start_time.elapsed().as_millis());
    rows_affected
}
