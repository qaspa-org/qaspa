//! Qaspa: the applied selected chain's flag, written with its effects and cursor (Python `is_chain_block`, F35).
use crate::virtual_chain::accept_transactions::sql_error;
use sqlx::PgConnection;

pub async fn set_chain_blocks(c: &mut PgConnection, hashes: &[String]) -> Result<(), String> {
    sqlx::query("UPDATE blocks SET is_chain_block = true WHERE hash = ANY($1)").bind(hashes).execute(c).await.map_err(sql_error)?;
    Ok(())
}
