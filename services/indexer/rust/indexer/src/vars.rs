use simply_kaspa_database::client::KaspaDbClient;

pub const VAR_KEY_BLOCK_CHECKPOINT: &str = "block_checkpoint";
pub const VAR_KEY_VCP_CHECKPOINT: &str = "vcp_checkpoint";

pub async fn load_block_checkpoint(database: &KaspaDbClient) -> Result<String, ()> {
    database.select_var(VAR_KEY_BLOCK_CHECKPOINT).await.map_err(|_| ())
}

pub async fn load_vcp_checkpoint(database: &KaspaDbClient) -> Result<String, ()> {
    database.select_var(VAR_KEY_VCP_CHECKPOINT).await.map_err(|_| ())
}

pub async fn save_block_checkpoint(block_hash: &String, database: &KaspaDbClient) -> Result<u64, ()> {
    database.upsert_var(VAR_KEY_BLOCK_CHECKPOINT, block_hash).await.map_err(|_| ())
}

pub async fn save_vcp_checkpoint(block_hash: &String, database: &KaspaDbClient) -> Result<u64, ()> {
    database.upsert_var(VAR_KEY_VCP_CHECKPOINT, block_hash).await.map_err(|_| ())
}

// Qaspa: the durable keys of Python helper/KeyValueStore.py (implementation-and-sync §4.5). The upstream
// block_checkpoint/vcp_checkpoint keys above are never the Qaspa cursor.
use kaspa_hashes::Hash as KaspaHash;
use simply_kaspa_kaspad::manager::{Anchor, BoxFuture, IndexAnchors};
use sqlx::PgConnection;
use std::collections::HashMap;
use std::str::FromStr;

pub const CHAIN_KEYS: [&str; 5] =
    ["network_name", "history_start_hash", "history_from_genesis", "vspc_last_start_hash", "expected_genesis_hash"];

/// The bound identity of an index: its network and where acceptance continues (cursor, else the history start).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainIdentity {
    pub network: String,
    pub cursor: KaspaHash,
}

pub fn is_hash_hex(v: &str) -> bool {
    v.len() == 64 && v.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn read_error(e: sqlx::Error) -> String {
    format!("index metadata cannot be read: {e}")
}

/// `None` only for a truly empty unbound index. A read error is an error, and unbound observed data or incomplete,
/// partial or invalid metadata is refused, never taken as absent (F06/F07, review 4906506348; Python `_chain_identity`).
pub async fn chain_identity(c: &mut PgConnection) -> Result<Option<ChainIdentity>, String> {
    let rows: Vec<(String, Option<String>)> = sqlx::query_as("SELECT key, value FROM vars WHERE key = ANY($1)")
        .bind(&CHAIN_KEYS[..])
        .fetch_all(&mut *c)
        .await
        .map_err(read_error)?;
    let metadata: HashMap<String, Option<String>> = rows.into_iter().collect();
    if metadata.is_empty() {
        let observed: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM blocks) OR EXISTS (SELECT 1 FROM transactions)")
            .fetch_one(&mut *c)
            .await
            .map_err(read_error)?;
        return if observed {
            Err("Unbound existing index; explicit reindex into an empty database required".into())
        } else {
            Ok(None)
        };
    }
    let get = |key: &str| metadata.get(key).cloned().flatten().filter(|v| !v.is_empty());
    let (network, start, cursor) = (get("network_name"), get("history_start_hash"), get("vspc_last_start_hash"));
    let from_genesis = get("history_from_genesis");
    if network.is_none()
        || start.is_none()
        || !matches!(from_genesis.as_deref(), Some("true" | "false"))
        || (metadata.contains_key("vspc_last_start_hash") && cursor.is_none())
    {
        return Err("Incomplete legacy index identity; explicit reindex into an empty database required".into());
    }
    let expected = get("expected_genesis_hash");
    if from_genesis.as_deref() == Some("false") && expected.is_none() {
        return Err("Partial legacy index has no verified expected Genesis; explicit reindex into an empty database required".into());
    }
    if expected.as_deref().is_some_and(|e| !is_hash_hex(e)) {
        return Err("Invalid stored expected Genesis; explicit reindex into an empty database required".into());
    }
    let cursor = cursor.or(start).unwrap();
    let cursor =
        KaspaHash::from_str(&cursor).ok().filter(|_| is_hash_hex(&cursor)).ok_or(format!("Invalid stored cursor {cursor:?}"))?;
    Ok(Some(ChainIdentity { network: network.unwrap(), cursor }))
}

/// The index position every node connection is classified against (Python `KeyValueStore.anchor`/`block_stored`).
pub struct DbAnchors(pub KaspaDbClient);

impl IndexAnchors for DbAnchors {
    fn anchor(&self) -> BoxFuture<'_, Result<Option<Anchor>, String>> {
        Box::pin(async move {
            let mut c = self.0.pool().acquire().await.map_err(read_error)?;
            let Some(identity) = chain_identity(&mut c).await? else { return Ok(None) };
            let daa: Option<i64> = sqlx::query_scalar("SELECT daa_score FROM blocks WHERE hash = $1")
                .bind(identity.cursor.to_string())
                .fetch_optional(&mut *c)
                .await
                .map_err(read_error)?;
            Ok(Some(Anchor { network: identity.network, hash: identity.cursor, daa_score: daa.and_then(|d| u64::try_from(d).ok()) }))
        })
    }

    fn block_stored(&self, hash: KaspaHash) -> BoxFuture<'_, Result<bool, String>> {
        Box::pin(async move {
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM blocks WHERE hash = $1)")
                .bind(hash.to_string())
                .fetch_one(self.0.pool())
                .await
                .map_err(read_error)
        })
    }
}
