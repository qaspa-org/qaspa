//! Qaspa: the address mapper (I4.1; F41-F43), a port of Python `TxAddrMappingUpdater` at #55 befb5a13. Upstream has
//! no analogue: its `addresses_transactions` index was written by the acceptance workers and is removed. One pass maps
//! the outputs and inputs in the next id ranges, the stored inputs whose previous output arrived in this output range,
//! tracks unresolved inputs (with a durable rescan boundary on overflow), records the `address_mapping` coverage and
//! both id counters, in one fenced transaction. `tx_id_address_mapping` stays separate from the accepted `address_tx`
//! (D2: the mapper is kept; V2-resolved prevouts would cover accepted spends only).
use crate::recovery::{Backoff, Retry};
use crate::vars::{get, set, set_coverage};
use log::{debug, info, warn};
use simply_kaspa_database::client::{BLOCK_TIME_LOCK_ID, KaspaDbClient};
use simply_kaspa_database::failure::Failure;
use simply_kaspa_signal::signal_handler::SignalHandler;
use sqlx::PgConnection;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

pub const INPUT_COUNTER_KEY: &str = "last_id_counter_inputs";
pub const OUTPUT_COUNTER_KEY: &str = "last_id_counter_outputs";
pub const UNRESOLVED_KEY: &str = "address_mapping_unresolved_input_ids";
/// Exclusive lower bound of a recovery sweep. Kept as a plain integer for existing databases.
pub const UNRESOLVED_RESCAN_KEY: &str = "address_mapping_unresolved_rescan_from";
const RESCAN_PROGRESS_KEY: &str = "address_mapping_unresolved_rescan_progress";
const OVERFLOW_GAP: &str = "address_mapping_unresolved_overflow";

#[derive(serde::Deserialize, serde::Serialize)]
struct RescanProgress {
    /// `mapper_state` of the pass that wrote this record. Absent in records of the first release with sweeps, which
    /// therefore never match and restart the sweep.
    #[serde(default)]
    state: Option<u64>,
    after: i64,
    through: i64,
    next_from: Option<i64>,
    accepted_overflow: bool,
}

/// Identifies what a pass left behind. A release without recovery sweeps rewrites these values but not the saved
/// progress, so after a rollback and a new upgrade the cursor no longer describes them and the sweep must restart.
/// The hash may differ between Rust releases; that only restarts a sweep.
fn mapper_state(rescan: Option<&str>, input_counter: i64, unresolved: Option<&str>) -> u64 {
    let mut hasher = DefaultHasher::new();
    (rescan, input_counter, unresolved).hash(&mut hasher);
    hasher.finish()
}

/// Python `LIMIT`, `UNRESOLVED_LIMIT` and the 10 s pause after a pass that was not a full batch.
#[derive(Clone, Copy, Debug)]
pub struct MapperLimits {
    pub batch: i64,
    pub unresolved: usize,
    pub idle: Duration,
}

impl Default for MapperLimits {
    fn default() -> MapperLimits {
        MapperLimits { batch: 1000, unresolved: 10_000, idle: Duration::from_secs(10) }
    }
}

/// What one committed pass did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MappingPass {
    pub inputs: u64,
    pub outputs: u64,
    /// The input and output counters after the pass.
    pub counters: (i64, i64),
    /// Both counters advanced by less than a batch: the mapper caught up and pauses.
    pub caught_up: bool,
    /// A recovery sweep has more pages: the pause is shorter.
    pub sweeping: bool,
    pub gap: String,
}

fn sql(e: sqlx::Error) -> Failure {
    Failure::sql("address mapping failed", e)
}

async fn counter(c: &mut PgConnection, key: &str) -> Result<i64, Failure> {
    match get(c, key).await? {
        None => Ok(0),
        Some(v) if v.is_empty() => Ok(0),
        Some(v) => v.parse().map_err(|_| Failure::invariant(format!("invalid {key} {v:?}"))),
    }
}

/// One mapping pass in one fenced transaction (Python `step`). The counters are read from the database, never kept in
/// memory, so a lost commit acknowledgement only repeats a pass (every insert is `ON CONFLICT DO NOTHING`). The
/// counters can pass an input whose previous output is not stored yet without losing it: the pass that stores that
/// output maps the input. A previous output outside the indexed history is never stored and its input stays unmapped.
pub async fn map_once(database: &KaspaDbClient, limits: MapperLimits) -> Result<MappingPass, Failure> {
    let epoch = database.epoch();
    let mut tx = database.pool().begin().await.map_err(sql)?;
    // held for the pass: a raw commit that lowers a copied block_time waits for it, then corrects what it inserted
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(BLOCK_TIME_LOCK_ID).execute(&mut *tx).await.map_err(sql)?;
    let (old_in, old_out) = (counter(&mut tx, INPUT_COUNTER_KEY).await?, counter(&mut tx, OUTPUT_COUNTER_KEY).await?);
    let latest_in: i64 = sqlx::query_scalar("SELECT coalesce(max(id), 0) FROM tx_inputs").fetch_one(&mut *tx).await.map_err(sql)?;
    let latest_out: i64 = sqlx::query_scalar("SELECT coalesce(max(id), 0) FROM tx_outputs").fetch_one(&mut *tx).await.map_err(sql)?;
    let (max_in, max_out) = ((old_in + limits.batch).min(latest_in), (old_out + limits.batch).min(latest_out));
    let outputs = update_outputs(&mut tx, old_out, max_out).await?;
    let inputs = update_inputs(&mut tx, old_in, max_in).await? + update_inputs_of_outputs(&mut tx, old_out, max_out).await?;

    let (mut gap, sweeping) = unresolved_gap(&mut tx, old_in, max_in, max_out, limits).await?;
    if gap.is_empty() && (max_in, max_out) != (latest_in, latest_out) {
        gap = "address_mapping_behind".into();
    }
    // also when the key was never written: /ready lists a view only once its coverage key exists
    if get(&mut tx, "coverage_address_mapping").await?.as_deref() != Some(gap.as_str()) {
        set_coverage(&mut tx, "address_mapping", &gap).await?;
    }
    set(&mut tx, INPUT_COUNTER_KEY, &max_in.to_string()).await?;
    set(&mut tx, OUTPUT_COUNTER_KEY, &max_out.to_string()).await?;
    database.fence_write(&mut tx, epoch).await?;
    tx.commit().await.map_err(|e| Failure::sql("address mapping commit failed", e))?;
    let caught_up = old_in + limits.batch > max_in && old_out + limits.batch > max_out;
    Ok(MappingPass { inputs, outputs, counters: (max_in, max_out), caught_up, sweeping, gap })
}

/// Own outputs with an address in `(min, max]` (Python `update_outputs`; the mapping address is NOT NULL).
async fn update_outputs(c: &mut PgConnection, min: i64, max: i64) -> Result<u64, Failure> {
    sqlx::query(
        "INSERT INTO tx_id_address_mapping (transaction_id, address, block_time) \
         (SELECT sq.*, transactions.block_time FROM (SELECT transaction_id, script_public_key_address FROM tx_outputs \
         WHERE tx_outputs.id > $1 AND tx_outputs.id <= $2 AND tx_outputs.script_public_key_address IS NOT NULL \
         ORDER BY tx_outputs.id DESC) AS sq JOIN transactions ON transactions.transaction_id = sq.transaction_id) \
         ON CONFLICT DO NOTHING",
    )
    .bind(min)
    .bind(max)
    .execute(c)
    .await
    .map(|r| r.rows_affected())
    .map_err(sql)
}

/// Inputs in `(min, max]` whose previous output is stored with an address (Python `update_inputs`).
async fn update_inputs(c: &mut PgConnection, min: i64, max: i64) -> Result<u64, Failure> {
    sqlx::query(
        "INSERT INTO tx_id_address_mapping (transaction_id, address, block_time) \
         SELECT DISTINCT * FROM (SELECT tx_inputs.transaction_id, tx_outputs.script_public_key_address, transactions.block_time \
         FROM tx_inputs LEFT JOIN tx_outputs ON tx_outputs.transaction_id = tx_inputs.previous_outpoint_hash \
         AND tx_outputs.output_index = tx_inputs.previous_outpoint_index \
         LEFT JOIN transactions ON transactions.transaction_id = tx_inputs.transaction_id \
         WHERE tx_inputs.id > $1 AND tx_inputs.id <= $2 AND tx_outputs.script_public_key_address IS NOT NULL \
         ORDER BY tx_inputs.id) AS distinct_query \
         ON CONFLICT DO NOTHING",
    )
    .bind(min)
    .bind(max)
    .execute(c)
    .await
    .map(|r| r.rows_affected())
    .map_err(sql)
}

/// Already stored inputs that spend outputs with ids in `(min, max]` (Python `update_inputs_of_outputs`): the late
/// previous output of an input the counter passed earlier.
async fn update_inputs_of_outputs(c: &mut PgConnection, min: i64, max: i64) -> Result<u64, Failure> {
    sqlx::query(
        "INSERT INTO tx_id_address_mapping (transaction_id, address, block_time) \
         SELECT DISTINCT tx_inputs.transaction_id, tx_outputs.script_public_key_address, transactions.block_time \
         FROM tx_outputs JOIN tx_inputs ON tx_inputs.previous_outpoint_hash = tx_outputs.transaction_id \
         AND tx_inputs.previous_outpoint_index = tx_outputs.output_index \
         JOIN transactions ON transactions.transaction_id = tx_inputs.transaction_id \
         WHERE tx_outputs.id > $1 AND tx_outputs.id <= $2 AND tx_outputs.script_public_key_address IS NOT NULL \
         ON CONFLICT DO NOTHING",
    )
    .bind(min)
    .bind(max)
    .execute(c)
    .await
    .map(|r| r.rows_affected())
    .map_err(sql)
}

/// Keep a bounded set of unresolved inputs, accepted first, and revisit omitted inputs one page per pass.
/// A sweep stops at a fixed high water mark even as ingestion advances. New inputs and retained IDs are checked
/// every pass. An omitted input may wait for its next page to be checked after acceptance; late output mapping
/// itself does not wait for recovery (see `update_inputs_of_outputs`). Returns the gap and whether pages remain.
async fn unresolved_gap(
    c: &mut PgConnection,
    old_in: i64,
    max_in: i64,
    max_out: i64,
    limits: MapperLimits,
) -> Result<(String, bool), Failure> {
    if get(c, "history_from_genesis").await?.as_deref() != Some("true") {
        return Ok((String::new(), false));
    }
    let (stored_from, stored_ids) = (get(c, UNRESOLVED_RESCAN_KEY).await?, get(c, UNRESOLVED_KEY).await?);
    let mut from = stored_from
        .as_deref()
        .filter(|v| !v.is_empty())
        .map(|v| v.parse::<i64>().map_err(|_| Failure::invariant(format!("invalid {UNRESOLVED_RESCAN_KEY} {v:?}"))))
        .transpose()?;
    let mut ids = match stored_ids.as_deref().map(serde_json::from_str::<Vec<i64>>) {
        None => vec![],
        Some(Ok(ids)) => ids,
        Some(Err(_)) => {
            from = Some(0); // an earlier count-only value: rebuild in pages
            vec![]
        }
    };
    let saved = get(c, RESCAN_PROGRESS_KEY).await?.filter(|v| !v.is_empty());
    let resumed = saved
        .as_deref()
        .map(serde_json::from_str::<RescanProgress>)
        .transpose()
        .map_err(|e| Failure::invariant(format!("invalid {RESCAN_PROGRESS_KEY}: {e}")))?
        .filter(|p| p.state == Some(mapper_state(stored_from.as_deref(), old_in, stored_ids.as_deref())));
    if saved.is_some() && resumed.is_none() {
        // An interrupted count-only rebuild has no boundary, so without its cursor only a full sweep is safe.
        from = from.or(Some(0));
    }
    let sweep = from.is_some() || resumed.is_some();
    let mut progress = resumed.unwrap_or(RescanProgress {
        state: None, // set when the record is written
        after: from.unwrap_or(old_in),
        through: old_in,
        next_from: None,
        accepted_overflow: false,
    });
    let mut more = false;
    if sweep {
        // A saved page also resumes a count-only rebuild, which may have no legacy boundary.
        // Page raw IDs before any acceptance or prevout checks. A limit on *unresolved results* could still
        // scan the entire history to fill one page. The primary key supplies both the seek and ordering.
        let mut page: Vec<i64> = sqlx::query_scalar("SELECT id FROM tx_inputs WHERE id > $1 AND id <= $2 ORDER BY id LIMIT $3")
            .bind(progress.after)
            .bind(progress.through)
            .bind(limits.batch.saturating_add(1))
            .fetch_all(&mut *c)
            .await
            .map_err(sql)?;
        more = page.len() as i64 > limits.batch;
        if more {
            page.pop(); // lookahead only
        }
        if let Some(&last) = page.last() {
            progress.after = last;
        }
        ids.extend(page);
    }
    // Deduplicate before probing the unique indexes. OFFSET 0 keeps the input lookup parameterized.
    let found: Vec<(i64, bool)> = sqlx::query_as(
        "WITH candidates AS (SELECT unnest($1::bigint[]) AS id UNION \
         SELECT id FROM tx_inputs WHERE id > $2 AND id <= $3) \
         SELECT c.id, coalesce((SELECT t.is_accepted FROM transactions t WHERE t.transaction_id = i.transaction_id), false) \
         FROM candidates c CROSS JOIN LATERAL (SELECT transaction_id, previous_outpoint_hash, previous_outpoint_index \
         FROM tx_inputs WHERE id = c.id OFFSET 0) i \
         WHERE (SELECT o.id FROM tx_outputs o WHERE o.transaction_id = i.previous_outpoint_hash \
         AND o.output_index = i.previous_outpoint_index AND o.id <= $4) IS NULL \
         ORDER BY 2 DESC, c.id",
    )
    .bind(&ids)
    .bind(old_in)
    .bind(max_in)
    .bind(max_out)
    .fetch_all(&mut *c)
    .await
    .map_err(sql)?;
    let (kept, dropped) = found.split_at(found.len().min(limits.unresolved));
    let mut kept_ids: Vec<i64> = kept.iter().map(|(id, _)| *id).collect();
    kept_ids.sort_unstable();
    // json.dumps(list) as Python writes it: "[1, 2]"
    let json = format!("[{}]", kept_ids.iter().map(i64::to_string).collect::<Vec<_>>().join(", "));
    set(c, UNRESOLVED_KEY, &json).await?;
    if let Some(lowest) = dropped.iter().map(|(id, _)| *id).min() {
        let bound = lowest - 1;
        progress.next_from = Some(progress.next_from.map_or(bound, |previous| previous.min(bound)));
    }
    progress.accepted_overflow |= dropped.iter().any(|(_, accepted)| *accepted);
    let overflow = if more {
        progress.state = Some(mapper_state(stored_from.as_deref(), max_in, Some(&json)));
        let json = serde_json::to_string(&progress).map_err(|e| Failure::invariant(e.to_string()))?;
        set(c, RESCAN_PROGRESS_KEY, &json).await?;
        // Do not clear a known accepted overflow while its page may still be ahead of the cursor.
        progress.accepted_overflow || get(c, "coverage_address_mapping").await?.as_deref() == Some(OVERFLOW_GAP)
    } else {
        if saved.is_some() {
            set(c, RESCAN_PROGRESS_KEY, "").await?;
        }
        if from.is_some() || progress.next_from.is_some() {
            let bound = progress.next_from.map(|id| id.to_string()).unwrap_or_default();
            set(c, UNRESOLVED_RESCAN_KEY, &bound).await?;
        }
        progress.accepted_overflow
    };
    let gap = if overflow {
        OVERFLOW_GAP.into()
    } else if kept.iter().any(|(_, accepted)| *accepted) {
        "address_mapping_unresolved_inputs".into()
    } else {
        String::new()
    };
    Ok((gap, more))
}

/// The mapper task (Python `loop`): one pass after another, pausing `limits.idle` after a pass that was not a full
/// batch, or a fiftieth of it (0.2 s) while a recovery sweep has more pages: ten million inputs take under an hour
/// instead of a day, and a sweep that a miner keeps alive with junk still leaves the database mostly idle. A stop request ends it at the next pass boundary or during the pause (it subscribes before checking the
/// flag, review X6/F51). A transient database failure is retried after a bounded backoff (Python retried three
/// times, 10 s apart, then crashed the thread); an invariant violation ends the task with its error, and the process
/// exits nonzero.
pub async fn run_mapper(database: &KaspaDbClient, signal: &SignalHandler, limits: MapperLimits, retry: Retry) -> Result<(), String> {
    let mut backoff = Backoff::new(retry);
    loop {
        let mut stop = signal.subscribe();
        if signal.is_shutdown() {
            return Ok(());
        }
        let pass = tokio::select! {
            pass = map_once(database, limits) => pass,
            _ = stop.recv() => return Ok(()), // a pass in flight rolls back; the next process repeats it
        };
        match pass {
            Ok(pass) => {
                if pass.inputs + pass.outputs > 0 {
                    info!("Mapped {} input and {} output addresses", pass.inputs, pass.outputs);
                }
                debug!("Address mapping counters: inputs {}, outputs {}", pass.counters.0, pass.counters.1);
                let pause = if pass.sweeping { limits.idle / 50 } else { limits.idle };
                if pass.caught_up && signal.pause(pause).await {
                    return Ok(());
                }
            }
            Err(f) if f.transient => {
                warn!("An address mapping pass failed on a transient database error ({f}); retrying from the durable counters");
                if backoff.recover(database, Some(signal)).await? {
                    return Ok(());
                }
            }
            Err(f) => return Err(format!("address mapping: {f}")),
        }
    }
}
