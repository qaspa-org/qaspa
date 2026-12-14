//! Qaspa: undo the accepted effects of chain blocks that left the selected chain (Python `_unaccept`, F36). Upstream
//! deleted its acceptance rows per block in their own commits; here the caller's acceptance transaction owns it.
use crate::virtual_chain::accept_transactions::{UTXO_INSERT, sql_error};
use simply_kaspa_database::failure::Failure;
use sqlx::PgConnection;

/// Transactions accepted by `removed` blocks become unaccepted: their acceptance metadata is cleared, their outputs
/// leave the UTXO set and their address history goes; the outputs they spent are unspent again (and back in the
/// UTXO set when their creator is still accepted). The blocks lose their chain flag. Raw rows stay. Returns how many
/// transactions were unaccepted.
pub async fn unaccept_blocks(c: &mut PgConnection, removed: &[String]) -> Result<usize, Failure> {
    if removed.is_empty() {
        return Ok(0);
    }
    let ids: Vec<String> = sqlx::query_scalar("SELECT transaction_id FROM transactions WHERE accepting_block_hash = ANY($1)")
        .bind(removed)
        .fetch_all(&mut *c)
        .await
        .map_err(sql_error)?;
    let statements = [
        "UPDATE transactions SET is_accepted = false, accepting_block_hash = NULL, accepting_block_blue_score = NULL, \
         accepting_block_time = NULL WHERE transaction_id = ANY($1)",
        "UPDATE stealth_outputs SET is_accepted = false WHERE transaction_id = ANY($1)",
        "DELETE FROM utxos WHERE transaction_id = ANY($1)",
        "DELETE FROM address_tx WHERE transaction_id = ANY($1)",
    ];
    for sql in statements {
        sqlx::query(sql).bind(&ids).execute(&mut *c).await.map_err(sql_error)?;
    }
    let restored: Vec<(String, i32)> = sqlx::query_as(
        "UPDATE tx_outputs SET is_spent = false, spending_tx_id = NULL, spending_input_index = NULL \
         WHERE spending_tx_id = ANY($1) RETURNING transaction_id, output_index",
    )
    .bind(&ids)
    .fetch_all(&mut *c)
    .await
    .map_err(sql_error)?;
    let (txs, indexes): (Vec<String>, Vec<i32>) = restored.into_iter().unzip();
    sqlx::query(
        "UPDATE stealth_outputs s SET is_spent = false FROM unnest($1::text[], $2::int[]) r(t, i) \
         WHERE s.transaction_id = r.t AND s.output_index = r.i",
    )
    .bind(&txs)
    .bind(&indexes)
    .execute(&mut *c)
    .await
    .map_err(sql_error)?;
    let sql = format!(
        "{UTXO_INSERT} AND (o.transaction_id, o.output_index) IN (SELECT * FROM unnest($1::text[], $2::int[])) ON CONFLICT DO NOTHING"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql)).bind(&txs).bind(&indexes).execute(&mut *c).await.map_err(sql_error)?;
    sqlx::query("UPDATE blocks SET is_chain_block = false WHERE hash = ANY($1)")
        .bind(removed)
        .execute(&mut *c)
        .await
        .map_err(sql_error)?;
    Ok(ids.len())
}
