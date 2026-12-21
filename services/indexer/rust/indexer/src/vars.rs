// Qaspa: the durable keys of Python helper/KeyValueStore.py (implementation-and-sync §4.5). The upstream
// block_checkpoint/vcp_checkpoint keys are never read or written (their loaders took any read error for "missing",
// review 4906506348; the separate VCP checkpoint save is replaced by the cursor in the acceptance transaction, I3.2).
use kaspa_hashes::Hash as KaspaHash;
use simply_kaspa_database::client::{BindingCheck, Epoch, KaspaDbClient};
use simply_kaspa_database::failure::Failure;
use simply_kaspa_kaspad::manager::{Anchor, Bootstrap, BoxFuture, IndexAnchors};
use sqlx::PgConnection;
use std::collections::{BTreeSet, HashMap};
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

fn read_error(e: sqlx::Error) -> Failure {
    Failure::sql("index metadata cannot be read", e)
}

/// `None` only for a truly empty unbound index. A read error is an error, and unbound observed data or incomplete,
/// partial or invalid metadata is refused, never taken as absent (F06/F07, review 4906506348; Python `_chain_identity`).
pub async fn chain_identity(c: &mut PgConnection) -> Result<Option<ChainIdentity>, Failure> {
    let metadata = chain_metadata(c).await?;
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

async fn chain_metadata(c: &mut PgConnection) -> Result<HashMap<String, Option<String>>, Failure> {
    let rows: Vec<(String, Option<String>)> = sqlx::query_as("SELECT key, value FROM vars WHERE key = ANY($1)")
        .bind(&CHAIN_KEYS[..])
        .fetch_all(&mut *c)
        .await
        .map_err(read_error)?;
    Ok(rows.into_iter().collect())
}

/// Before any node request or write: the stored binding must be the configured expected genesis. A legacy
/// full-history index may prove it from its immutable genesis start; a partial one cannot (Python
/// `verify_expected_genesis`, F07).
pub async fn verify_expected_genesis(c: &mut PgConnection, expected: &str) -> Result<(), Failure> {
    let metadata = chain_metadata(c).await?;
    if metadata.is_empty() {
        return Ok(());
    }
    let get = |key: &str| metadata.get(key).cloned().flatten();
    let stored = get("expected_genesis_hash");
    if stored.is_none()
        && get("history_from_genesis").as_deref() == Some("true")
        && get("history_start_hash").as_deref() == Some(expected)
    {
        return Ok(());
    }
    match stored.filter(|s| !s.is_empty()) {
        None => Err("Partial/legacy index has no stored expected Genesis; explicit reindex into an empty database required".into()),
        Some(stored) if stored != expected => {
            Err(format!("The index is bound to expected Genesis {stored}, EXPECTED_GENESIS_HASH is {expected}").into())
        }
        Some(_) => Ok(()),
    }
}

/// The blocks whose body the raw walk could not observe ("" or absent when none); acceptance reports
/// `RAW_GAP_REASON` while it is set (Python `KeyValueStore.RAW_GAP_KEY`, #55 930ada68). One owed block is stored as
/// its hash, exactly as before; several are stored sorted and comma-separated (review 4917516174: every unresolved
/// obligation stays durable until its own body commits). See `owed_blocks`.
pub const RAW_GAP_KEY: &str = "raw_body_unavailable_block";
pub const RAW_GAP_REASON: &str = "raw_body_unavailable";

pub async fn get(c: &mut PgConnection, key: &str) -> Result<Option<String>, Failure> {
    let value: Option<Option<String>> =
        sqlx::query_scalar("SELECT value FROM vars WHERE key = $1").bind(key).fetch_optional(c).await.map_err(read_error)?;
    Ok(value.flatten())
}

pub async fn set(c: &mut PgConnection, key: &str, value: &str) -> Result<(), Failure> {
    sqlx::query("INSERT INTO vars (key, value) VALUES ($1, $2) ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value")
        .bind(key)
        .bind(value)
        .execute(c)
        .await
        .map(|_| ())
        .map_err(|e| Failure::sql("index metadata cannot be written", e))
}

/// Bind an empty index once, in one fenced transaction: network, history start and mode, expected genesis, the
/// reachable backfill target (sink DAA) and the backfill coverage gap (Python `initialize_chain_identity`, F06/F12).
pub async fn initialize_chain_identity(database: &KaspaDbClient, b: &Bootstrap, expected: &str) -> Result<(), Failure> {
    if b.network.is_empty() || !is_hash_hex(expected) || (b.from_genesis && b.start.to_string() != expected) {
        return Err(Failure::invariant(
            "Genesis-backed history must start at the expected Genesis; partial history needs the expected Genesis",
        ));
    }
    let epoch = database.epoch();
    let mut tx = database.pool().begin().await.map_err(read_error)?;
    if chain_identity(&mut tx).await?.is_some() {
        return Err("Index identity is already bound".into());
    }
    set(&mut tx, "network_name", &b.network).await?;
    set(&mut tx, "history_start_hash", &b.start.to_string()).await?;
    set(&mut tx, "history_from_genesis", if b.from_genesis { "true" } else { "false" }).await?;
    set(&mut tx, "expected_genesis_hash", expected).await?;
    set(&mut tx, "backfill_target_daa", &b.target_daa.to_string()).await?;
    set_coverage(&mut tx, "backfill", "backfill_in_progress").await?;
    database.fence_write(&mut tx, epoch).await?;
    tx.commit().await.map_err(|e| Failure::sql("index binding commit failed", e))
}

/// The owed blocks a `RAW_GAP_KEY` value names: absent or "" for none, one hash, or several joined by ","; empty
/// parts are dropped (#55 53374b13 `KeyValueStore.raw_gaps`, the same row and encoding).
pub fn owed_blocks(value: Option<&str>) -> BTreeSet<String> {
    value.unwrap_or_default().split(',').filter(|h| !h.is_empty()).map(String::from).collect()
}

/// The `RAW_GAP_KEY` value of `owed`: lowercase hex hashes, deduplicated, sorted ascending, joined by "," without
/// spaces, "" when none; one hash alone is the single-hash value of earlier releases (#55 `format_raw_gaps`).
pub fn format_owed(owed: &BTreeSet<String>) -> String {
    owed.iter().cloned().collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod owed_tests {
    use super::*;

    #[test]
    fn the_owed_record_is_the_python_encoding() {
        let (a, b) = ("aa".repeat(32), "0b".repeat(32));
        // a value the #55 Python writer formats: sorted, ","-joined; empty parts (none expected) are dropped
        assert_eq!(owed_blocks(Some(&format!("{b},{a}"))), BTreeSet::from([a.clone(), b.clone()]));
        assert_eq!(owed_blocks(Some(&format!(",{b},,{a},"))), BTreeSet::from([a.clone(), b.clone()]));
        assert_eq!(owed_blocks(Some("")), BTreeSet::new());
        assert_eq!(owed_blocks(None), BTreeSet::new());
        assert_eq!(format_owed(&BTreeSet::from([a.clone(), b.clone(), a.clone()])), format!("{b},{a}"));
        assert_eq!(format_owed(&BTreeSet::from([a.clone()])), a); // the single-hash value, unchanged
        assert_eq!(format_owed(&BTreeSet::new()), "");
    }
}

/// Rewrite `RAW_GAP_KEY` inside the caller's transaction: `add` joins, `remove` leaves the durable owed set. Returns
/// whether anything is still owed.
pub async fn update_owed(c: &mut PgConnection, add: &[String], remove: &[String]) -> Result<bool, Failure> {
    let before = get(&mut *c, RAW_GAP_KEY).await?;
    let mut owed = owed_blocks(before.as_deref());
    owed.extend(add.iter().cloned());
    for hash in remove {
        owed.remove(hash);
    }
    let value = format_owed(&owed);
    if before.as_deref().unwrap_or_default() != value {
        set(&mut *c, RAW_GAP_KEY, &value).await?;
    }
    Ok(!owed.is_empty())
}

/// Durably name the blocks whose body the source does not serve and mark acceptance coverage incomplete, and drop the
/// owed blocks whose body is observed already (stored before), in one fenced transaction (Python `_report_raw_gap`,
/// #55 930ada68). An owed block already recorded is never replaced by a newer one (review 4917516174). The raw walk
/// waits at them; acceptance reports the reason while the key is set. `epoch`: the writer epoch of the walk.
pub async fn report_raw_gaps(database: &KaspaDbClient, add: &[String], remove: &[String], epoch: Epoch) -> Result<(), Failure> {
    let mut tx = database.pool().begin().await.map_err(read_error)?;
    if update_owed(&mut tx, add, remove).await? && !add.is_empty() {
        set_coverage(&mut tx, "acceptance", RAW_GAP_REASON).await?;
    }
    database.fence_write(&mut tx, epoch).await?;
    tx.commit().await.map_err(|e| Failure::sql("raw gap commit failed", e))
}

/// Where the raw walk (re)starts: the durable acceptance cursor (or the bound history start), never the raw progress
/// key, and the partial-history anchor whose body lies before the range (Python `durable_cursor`,
/// `_partial_history_anchor`; implementation-and-sync §4.5).
pub async fn raw_start(c: &mut PgConnection) -> Result<(KaspaHash, Option<KaspaHash>), Failure> {
    let identity = chain_identity(&mut *c).await?.ok_or("the index is not bound")?;
    let partial = get(&mut *c, "history_from_genesis").await? != Some("true".into());
    let start = get(&mut *c, "history_start_hash").await?.filter(|_| partial);
    let anchor = start.map(|s| KaspaHash::from_str(&s).map_err(|e| format!("Invalid stored history start: {e}"))).transpose()?;
    Ok((identity.cursor, anchor))
}

/// Views whose coverage gaps /ready reports through `index_incomplete_reason`, in this order.
pub const COVERAGE_VIEWS: [&str; 3] = ["acceptance", "backfill", "address_mapping"];

/// Lock the aggregate coverage row until the caller's transaction ends; every coverage writer takes it first (Python
/// `lock_coverage`).
pub async fn lock_coverage(c: &mut PgConnection) -> Result<(), Failure> {
    let e = |e: sqlx::Error| Failure::sql("index coverage cannot be locked", e);
    sqlx::query("INSERT INTO vars (key, value) VALUES ('index_incomplete_reason', '') ON CONFLICT DO NOTHING")
        .execute(&mut *c)
        .await
        .map_err(e)?;
    sqlx::query("SELECT value FROM vars WHERE key = 'index_incomplete_reason' FOR UPDATE").execute(&mut *c).await.map_err(e)?;
    Ok(())
}

/// One view's gap ("" when covered) plus the aggregate reason and capabilities, under the aggregate row lock so
/// concurrent writers cannot lose each other's gap (Python `set_coverage`, F44). Joins the caller's transaction.
pub async fn set_coverage(c: &mut PgConnection, view: &str, reason: &str) -> Result<(), Failure> {
    let e = |e: sqlx::Error| Failure::sql("index coverage cannot be written", e);
    lock_coverage(c).await?;
    set(c, &format!("coverage_{view}"), reason).await?;
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT key, value FROM vars WHERE key LIKE 'coverage\\_%' OR key IN ('history_start_hash', 'history_from_genesis')",
    )
    .fetch_all(&mut *c)
    .await
    .map_err(e)?;
    let vars: HashMap<String, String> = rows.into_iter().map(|(k, v)| (k, v.unwrap_or_default())).collect();
    let gaps: Vec<String> = COVERAGE_VIEWS.iter().map(|v| vars.get(&format!("coverage_{v}")).cloned().unwrap_or_default()).collect();
    set(c, "index_incomplete_reason", &gaps.iter().filter(|g| !g.is_empty()).cloned().collect::<Vec<_>>().join(",")).await?;
    let from_genesis = vars.get("history_from_genesis").map(String::as_str) == Some("true");
    set(c, "history_capabilities", &capabilities(vars.get("history_start_hash").map(String::as_str), from_genesis, &gaps)).await
}

/// What the index can claim at its applied cursor, as Python `json.dumps(capabilities(...), sort_keys=True)` writes
/// it (G7.4, F45): a gap makes a view incomplete; a checkpoint start is complete only in its range and never
/// derives current funds.
pub fn capabilities(history_start: Option<&str>, from_genesis: bool, gaps: &[String]) -> String {
    let (acceptance, backfill, mapping) = (&gaps[0], &gaps[1], &gaps[2]);
    let accepted_gap = !acceptance.is_empty() || !backfill.is_empty();
    let in_range = if from_genesis { "complete" } else { "complete_in_range" };
    let sorted = [
        ("accepted_transactions", serde_json::json!(if accepted_gap { "incomplete" } else { in_range })),
        ("address_history", serde_json::json!(if accepted_gap || !mapping.is_empty() { "incomplete" } else { in_range })),
        ("current_funds", serde_json::json!(if from_genesis && !accepted_gap { "indexed" } else { "unavailable" })),
        ("full_history_to_checkpoint", serde_json::json!(from_genesis && gaps.iter().all(|g| g.is_empty()))),
        ("history_from_genesis", serde_json::json!(from_genesis)),
        ("history_start_hash", serde_json::json!(history_start)),
    ];
    format!("{{{}}}", sorted.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect::<Vec<_>>().join(", "))
}

/// A coverage change in its own fenced transaction (Python `set_coverage` without a session).
pub async fn record_coverage(database: &KaspaDbClient, view: &str, reason: &str) -> Result<(), Failure> {
    let epoch = database.epoch();
    let mut tx = database.pool().begin().await.map_err(read_error)?;
    set_coverage(&mut tx, view, reason).await?;
    database.fence_write(&mut tx, epoch).await?;
    tx.commit().await.map_err(|e| Failure::sql("index coverage commit failed", e))
}

/// The binding this process writes under: verified again after the writer lock was taken again (the database
/// client's `restore_writer_lock`), before any write of the new epoch. The index must still be bound to the same
/// network and the configured expected genesis; anything else (an unbound, reset-and-not-rebound or rebound index) is
/// an invariant violation.
pub struct BoundIdentity {
    pub network: String,
    pub expected_genesis: String,
}

impl BindingCheck for BoundIdentity {
    fn verify<'a>(&'a self, c: &'a mut PgConnection) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let changed =
                |what: String| Failure::invariant(format!("the index binding changed while the writer lock was not held: {what}"));
            let identity = chain_identity(&mut *c).await.map_err(|f| if f.transient { f } else { changed(f.message) })?;
            match identity {
                None => Err(changed("the index is not bound".into())),
                Some(i) if i.network != self.network => Err(changed(format!("network {}, bound {}", i.network, self.network))),
                Some(_) => verify_expected_genesis(c, &self.expected_genesis)
                    .await
                    .map_err(|f| if f.transient { f } else { changed(f.message) }),
            }
        })
    }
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
                .map_err(|e| read_error(e).into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::capabilities;

    #[test]
    fn capabilities_are_written_byte_for_byte_like_the_python_writer() {
        let gaps = |a: &str, b: &str, m: &str| vec![a.to_string(), b.to_string(), m.to_string()];
        // python3: json.dumps(KeyValueStore.capabilities(...), sort_keys=True)
        assert_eq!(
            capabilities(Some("ab"), true, &gaps("", "backfill_in_progress", "")),
            r#"{"accepted_transactions": "incomplete", "address_history": "incomplete", "current_funds": "unavailable", "full_history_to_checkpoint": false, "history_from_genesis": true, "history_start_hash": "ab"}"#
        );
        assert_eq!(
            capabilities(Some("cd"), false, &gaps("", "", "")),
            r#"{"accepted_transactions": "complete_in_range", "address_history": "complete_in_range", "current_funds": "unavailable", "full_history_to_checkpoint": false, "history_from_genesis": false, "history_start_hash": "cd"}"#
        );
        assert_eq!(
            capabilities(None, true, &gaps("", "", "")),
            r#"{"accepted_transactions": "complete", "address_history": "complete", "current_funds": "indexed", "full_history_to_checkpoint": true, "history_from_genesis": true, "history_start_hash": null}"#
        );
    }
}
