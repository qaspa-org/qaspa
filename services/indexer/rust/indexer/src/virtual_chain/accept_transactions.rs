//! Qaspa: the accepted effects of a selected-chain prefix (Python `VirtualChainProcessor` `_create_utxos`,
//! `_spend_inputs_of`, `_add_address_history`; F35, F37-F40). Upstream wrote acceptance rows and a raw address index
//! in parallel pool commits; Qaspa's projections are set-based SQL on the caller's acceptance transaction. Only
//! accepted transactions spend or create outputs; observed rows are never rewritten here.
use simply_kaspa_database::failure::Failure;
use sqlx::PgConnection;

pub fn sql_error(e: sqlx::Error) -> Failure {
    Failure::sql("acceptance write failed", e)
}

/// Unspent, addressable, non-stealth outputs of accepted transactions into the UTXO set, at the accepting block's DAA
/// score; the caller adds which outputs (`AND ...`). Duplicates are skipped (Python checks for an existing row).
/// Script version 16 is stealth (Python `SCRIPT_VERSION_STEALTH`): never in `utxos` or `address_tx`. The coinbase
/// subnetwork is the node's 40-hex encoding (byte 0 = 1), as the raw path stores it.
pub const UTXO_INSERT: &str = "INSERT INTO utxos (transaction_id, output_index, address, amount, script_public_key, \
     script_type, is_coinbase, block_daa_score) \
     SELECT o.transaction_id, o.output_index, o.script_public_key_address, o.amount, o.script_public_key, o.script_type, \
     t.subnetwork_id = '0100000000000000000000000000000000000000', b.daa_score \
     FROM tx_outputs o JOIN transactions t ON t.transaction_id = o.transaction_id \
     JOIN blocks b ON b.hash = t.accepting_block_hash \
     WHERE t.is_accepted AND o.is_spent IS NOT TRUE AND o.script_public_key_address IS NOT NULL \
     AND o.script_version <> 16";

/// Accept each transaction at the first prefix block that accepts it, unless it is accepted already (a repeated
/// answer applies nothing twice). Returns the newly accepted IDs, in prefix order.
pub async fn accept(c: &mut PgConnection, ids: &[String], blocks: &[String]) -> Result<Vec<String>, Failure> {
    let mut newly: Vec<(i64, String)> = sqlx::query_as(
        "UPDATE transactions t SET is_accepted = true, accepting_block_hash = a.block, \
         accepting_block_blue_score = b.blue_score, accepting_block_time = b.timestamp \
         FROM unnest($1::text[], $2::text[]) WITH ORDINALITY a(id, block, n) JOIN blocks b ON b.hash = a.block \
         WHERE t.transaction_id = a.id AND t.is_accepted IS NOT TRUE RETURNING a.n, t.transaction_id",
    )
    .bind(ids)
    .bind(blocks)
    .fetch_all(&mut *c)
    .await
    .map_err(sql_error)?;
    newly.sort();
    let newly: Vec<String> = newly.into_iter().map(|(_, id)| id).collect();
    sqlx::query("UPDATE stealth_outputs SET is_accepted = true WHERE transaction_id = ANY($1)")
        .bind(&newly)
        .execute(&mut *c)
        .await
        .map_err(sql_error)?;
    Ok(newly)
}

/// The UTXO rows of newly accepted transactions.
pub async fn create_utxos(c: &mut PgConnection, ids: &[String]) -> Result<(), Failure> {
    let sql = format!("{UTXO_INSERT} AND o.transaction_id = ANY($1) ON CONFLICT DO NOTHING");
    sqlx::query(sqlx::AssertSqlSafe(sql)).bind(ids).execute(c).await.map_err(sql_error)?;
    Ok(())
}

/// Address history at the accepting block: per address, what its outputs received (`is_input` false) and what its
/// previous outputs spent by the inputs (`is_input` true). A previous output before the indexed history has no row
/// and contributes nothing; nothing is invented.
pub async fn add_address_history(c: &mut PgConnection, ids: &[String]) -> Result<(), Failure> {
    sqlx::query(
        "INSERT INTO address_tx (address, transaction_id, is_input, amount, block_daa_score, block_time) \
         SELECT address, transaction_id, is_input, sum(amount), daa_score, timestamp FROM ( \
           SELECT o.script_public_key_address address, o.transaction_id, false is_input, o.amount, b.daa_score, b.timestamp \
           FROM tx_outputs o JOIN transactions t ON t.transaction_id = o.transaction_id \
           JOIN blocks b ON b.hash = t.accepting_block_hash \
           WHERE o.transaction_id = ANY($1) AND o.script_public_key_address IS NOT NULL AND o.script_version <> 16 \
           UNION ALL \
           SELECT p.script_public_key_address, i.transaction_id, true, p.amount, b.daa_score, b.timestamp \
           FROM tx_inputs i JOIN tx_outputs p ON p.transaction_id = i.previous_outpoint_hash \
             AND p.output_index = i.previous_outpoint_index \
           JOIN transactions t ON t.transaction_id = i.transaction_id JOIN blocks b ON b.hash = t.accepting_block_hash \
           WHERE i.transaction_id = ANY($1) AND p.script_public_key_address IS NOT NULL AND p.script_version <> 16 \
         ) h GROUP BY address, transaction_id, is_input, daa_score, timestamp \
         ON CONFLICT (address, transaction_id, is_input) DO NOTHING",
    )
    .bind(ids)
    .execute(c)
    .await
    .map_err(sql_error)?;
    Ok(())
}

/// Mark the outputs the newly accepted transactions spend (after every output of the prefix exists, so a spend of an
/// output created in the same prefix is applied), and remove them from the UTXO set.
pub async fn spend_inputs_of(c: &mut PgConnection, ids: &[String]) -> Result<(), Failure> {
    let spends = "WITH s AS (SELECT transaction_id, input_index, previous_outpoint_hash h, previous_outpoint_index i \
                  FROM tx_inputs WHERE transaction_id = ANY($1))";
    for sql in [
        format!(
            "{spends} UPDATE tx_outputs o SET is_spent = true, spending_tx_id = s.transaction_id, \
             spending_input_index = s.input_index FROM s WHERE o.transaction_id = s.h AND o.output_index = s.i"
        ),
        format!("{spends} UPDATE stealth_outputs o SET is_spent = true FROM s WHERE o.transaction_id = s.h AND o.output_index = s.i"),
        format!("{spends} DELETE FROM utxos u USING s WHERE u.transaction_id = s.h AND u.output_index = s.i"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql)).bind(ids).execute(&mut *c).await.map_err(sql_error)?;
    }
    Ok(())
}
