//! Qaspa: one acceptance transaction per selected-chain answer (I3.2; F33-F40, B11, review A3; Python
//! `VirtualChainProcessor.apply_virtual_chain_response` at #55 befb5a13). Upstream removed and added acceptances in
//! separate pool commits, then saved a `vcp_checkpoint` whose failure was only logged, and adjusted a tip distance
//! from reorg counts. Here removals, accepted additions, UTXO/spend/address/stealth state, chain flags, coverage and
//! the durable cursor are written in the caller's transaction, under the acceptance lock, only while the answer's
//! start is still the durable cursor; `apply_delta` fences and commits it as one unit.
use crate::blocks::fetch_blocks::RawError;
use crate::recovery::{Backoff, Retry};
use crate::vars::{RAW_GAP_KEY, RAW_GAP_REASON, chain_identity, get, lock_coverage, record_coverage, set, set_coverage};
use crate::virtual_chain::accept_transactions::{accept, add_address_history, create_utxos, spend_inputs_of, sql_error};
use crate::virtual_chain::add_chain_blocks::set_chain_blocks;
use crate::virtual_chain::fetch_virtual_chain::{AcceptingBlock, ChainAnswer, ChainSource, DbChain, fetch_delta};
use crate::virtual_chain::remove_chain_blocks::unaccept_blocks;
use log::{debug, error, info, warn};
use simply_kaspa_database::client::{Epoch, KaspaDbClient};
use simply_kaspa_database::failure::Failure;
use simply_kaspa_database::query::insert::select_transaction_payloads;
use sqlx::PgConnection;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// Transaction-scoped advisory lock: one acceptance updater per database (Python `ACCEPTANCE_LOCK_ID`).
#[allow(clippy::unusual_byte_groupings)] // spelled as in VirtualChainProcessor.py
pub const ACCEPTANCE_LOCK_ID: i64 = 0x7161737061_01;
/// The sole authoritative acceptance cursor (implementation-and-sync §4.5).
pub const CURSOR_KEY: &str = "vspc_last_start_hash";
pub const BACKFILL_TARGET_KEY: &str = "backfill_target_daa";
pub const MAX_ACCEPTED_BLOCKS_PER_BATCH: usize = 5000;

/// What one answer did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applied {
    /// Its start is no longer the durable cursor (duplicate, stale or out of order, or another updater was first):
    /// nothing is written; the next request starts at `durable`.
    Stale { durable: String },
    /// No added chain block could be applied; only the acceptance coverage (`gap`, "" when covered) is written.
    Nothing { gap: String },
    /// The stored prefix up to `cursor` is applied with its effects, coverage and cursor.
    Prefix { cursor: String, blocks: usize, removed: usize, accepted: usize, gap: String },
}

/// Apply `answer`, requested from `start`, in the caller's transaction (no commit). An error is a refusal: the caller
/// rolls back and nothing of the answer is durable.
pub async fn apply_answer(c: &mut PgConnection, start: &str, answer: &ChainAnswer, max_blocks: usize) -> Result<Applied, Failure> {
    // The cursor read after the lock must see a commit made while this transaction waited: true under READ
    // COMMITTED (each statement takes a new snapshot), not under REPEATABLE READ, so anything else is refused.
    let isolation: String = sqlx::query_scalar("SELECT current_setting('transaction_isolation') FROM pg_advisory_xact_lock($1)")
        .bind(ACCEPTANCE_LOCK_ID)
        .fetch_one(&mut *c)
        .await
        .map_err(sql_error)?;
    if isolation != "read committed" {
        return Err(format!("acceptance requires READ COMMITTED, not {isolation}").into());
    }
    let durable = chain_identity(&mut *c).await?.ok_or("the index is not bound")?.cursor.to_string();
    if start != durable {
        warn!("Ignoring a selected-chain delta from {start}; the durable cursor is {durable}");
        return Ok(Applied::Stale { durable });
    }
    let nothing = |gap: &str| Ok(Applied::Nothing { gap: gap.to_string() });
    // a failed or incomplete answer is never mistaken for an empty successful one
    let delta = match answer {
        Err(e) => {
            warn!("The selected-chain request failed: {e}");
            set_coverage(c, "acceptance", "acceptance_rpc_unavailable").await?;
            return nothing("acceptance_rpc_unavailable");
        }
        Ok(d) => d,
    };
    if delta.malformed || !delta.accepted.iter().map(|b| &b.hash).eq(delta.added.iter()) {
        set_coverage(c, "acceptance", "acceptance_data_incomplete").await?;
        return nothing("acceptance_data_incomplete");
    }
    let accepted = &delta.accepted[..delta.accepted.len().min(max_blocks)];
    let hashes: Vec<&String> = accepted.iter().map(|b| &b.hash).collect();
    let daa: HashMap<String, i64> = sqlx::query_as("SELECT hash, daa_score FROM blocks WHERE hash = ANY($1)")
        .bind(&hashes)
        .fetch_all(&mut *c)
        .await
        .map_err(sql_error)?
        .into_iter()
        .collect();
    let ids: Vec<&String> = accepted.iter().flat_map(|b| b.transactions.iter().map(|(id, _)| id)).collect();
    let stored: HashSet<String> = sqlx::query_scalar("SELECT transaction_id FROM transactions WHERE transaction_id = ANY($1)")
        .bind(&ids)
        .fetch_all(&mut *c)
        .await
        .map_err(sql_error)?
        .into_iter()
        .collect();

    // the stored prefix: each accepting block and every transaction it accepts must be stored
    let (mut prefix, mut gap) = (Vec::<&AcceptingBlock>::new(), String::new());
    for (i, block) in accepted.iter().enumerate() {
        if !daa.contains_key(&block.hash) {
            // A trailing run of unstored chain blocks is raw lag at the tip (applied on a later pass; freshness bounds
            // it). An unstored chain block followed by a stored one was passed over by the raw walk: a gap.
            if accepted[i + 1..].iter().any(|b| daa.contains_key(&b.hash)) {
                gap = "missing_accepting_block".into();
            } else {
                debug!("{} newest chain block(s) not stored yet; applying the stored prefix", accepted.len() - i);
            }
            break;
        }
        if !block.transactions.iter().all(|(id, _)| stored.contains(id)) {
            gap = "missing_accepted_transactions".into();
            break;
        }
        prefix.push(block);
    }
    // Removals with no applicable added prefix cannot move the cursor past the removed blocks (A4): money and cursor
    // stay and the same cursor is retried (fetch_delta reconciles a removal-only answer once an ancestor is proved).
    // The applied cursor is no longer on the node's selected chain, so the stored money is known stale even when the
    // new chain blocks are only not fetched yet and their DAA is within the readiness tolerance: not ready until a
    // unit applies the new prefix or the chain flips back (review 4915145227). Append-only tip lag stays healthy.
    if prefix.is_empty() && !delta.removed.is_empty() && gap.is_empty() {
        // the reason strings of #55 VirtualChainProcessor (7e3ff1a3): a removal with added blocks not stored yet is a
        // pending reorg; a removal with nothing added is incomplete acceptance data
        gap = if accepted.is_empty() { "acceptance_data_incomplete" } else { REORG_PENDING }.into();
    }
    if gap.is_empty() {
        // the raw walk waits at a block whose body was not served: the history is not complete (#55 930ada68). Read
        // under the coverage lock, after a concurrent raw report committed.
        lock_coverage(c).await?;
        if get(c, RAW_GAP_KEY).await?.is_some_and(|g| !g.is_empty()) {
            gap = RAW_GAP_REASON.into();
        }
    }
    // only a change is written: an idle poll every few seconds otherwise rewrote the coverage rows (review L2). The
    // aggregate stays right: every coverage change recomputes it under the same lock.
    if get(c, "coverage_acceptance").await?.as_deref() != Some(gap.as_str()) {
        set_coverage(c, "acceptance", &gap).await?;
    }
    if !gap.is_empty() {
        warn!("Incomplete index coverage: {gap}; preserving the accepted prefix");
    }
    let Some(last) = prefix.last() else { return nothing(&gap) };

    // V2 may corroborate the observed payload of an accepted transaction, never write or rewrite it (F-payload)
    let ids: Vec<String> = prefix.iter().flat_map(|b| b.transactions.iter().map(|(id, _)| id.clone())).collect();
    let payloads = select_transaction_payloads(&ids, &mut *c).await.map_err(sql_error)?;
    for (id, served) in prefix.iter().flat_map(|b| &b.transactions) {
        if let (Some(served), Some(Some(observed))) = (served, payloads.get(id))
            && served != observed
        {
            return Err(format!("the selected-chain payload of accepted transaction {id} contradicts its observed payload").into());
        }
    }

    // 1. undo removed chain blocks
    let removed = unaccept_blocks(c, &delta.removed).await?;
    // 2. accept the prefix: each transaction at the first prefix block that accepts it
    let (mut seen, mut ids, mut blocks) = (HashSet::new(), vec![], vec![]);
    for block in &prefix {
        for (id, _) in &block.transactions {
            if seen.insert(id) {
                ids.push(id.clone());
                blocks.push(block.hash.clone());
            }
        }
    }
    let newly = accept(c, &ids, &blocks).await?;
    create_utxos(c, &newly).await?;
    add_address_history(c, &newly).await?;
    let chain: Vec<String> = prefix.iter().map(|b| b.hash.clone()).collect();
    set_chain_blocks(c, &chain).await?;
    // outputs created anywhere in this prefix exist before its spends are applied
    spend_inputs_of(c, &newly).await?;

    // 3. the cursor and the backfill view, in the same transaction; the target is the captured sink DAA
    set(c, CURSOR_KEY, &last.hash).await?;
    let target = get(c, BACKFILL_TARGET_KEY).await?;
    let target = target
        .map(|t| t.parse::<i64>().map_err(|_| Failure::invariant(format!("invalid {BACKFILL_TARGET_KEY} {t:?}"))))
        .transpose()?;
    if target.is_some_and(|t| daa[&last.hash] >= t) && get(c, "coverage_backfill").await?.is_some_and(|g| !g.is_empty()) {
        set_coverage(c, "backfill", "").await?;
    }
    Ok(Applied::Prefix { cursor: last.hash.clone(), blocks: prefix.len(), removed, accepted: newly.len(), gap })
}

/// The applied cursor was removed and no new prefix is applicable yet (review 4915145227; #55 `REORG_PENDING`).
pub const REORG_PENDING: &str = "acceptance_reorg_pending";

/// One fenced acceptance unit: `apply_answer` in its own READ COMMITTED transaction, fenced against a successor and
/// committed (Python: caller's `commit`). `Ok` only after the commit; a stale answer writes nothing. On an error the
/// outcome is read from the database by the next request, which always starts at the durable cursor (F34, I3.3).
/// `epoch`: the writer epoch under which `start` was read; an answer read under an earlier epoch is refused.
pub async fn apply_delta(database: &KaspaDbClient, epoch: Epoch, start: &str, answer: &ChainAnswer) -> Result<Applied, Failure> {
    let mut tx = database.pool().begin().await.map_err(sql_error)?;
    let applied = apply_answer(&mut tx, start, answer, MAX_ACCEPTED_BLOCKS_PER_BATCH).await?;
    if let Applied::Stale { .. } = applied {
        return Ok(applied); // rolled back: nothing was written
    }
    database.fence_write(&mut tx, epoch).await?;
    tx.commit().await.map_err(|e| Failure::sql("acceptance commit failed", e))?;
    Ok(applied)
}

/// One acceptance pass (Python `yield_to_database`): the durable cursor is read, the delta requested from it on a
/// verified connection and applied in one fenced unit. Nothing is kept in memory between passes: after a lost commit
/// acknowledgement or another updater, the next pass still starts at the durable cursor, and progress is reported
/// only after the commit (I3.3; F31, F34, B13). A failed unit is `RawError::Database` when transient (nothing of it
/// committed; the caller retries from the durable cursor) and `Fatal` on an invariant violation.
pub async fn accept_once<S: ChainSource>(source: &mut S, database: &KaspaDbClient) -> Result<Applied, RawError> {
    let epoch = database.epoch();
    let mut c = database.pool().acquire().await.map_err(|e| Failure::sql("index metadata cannot be read", e))?;
    let start = chain_identity(&mut c).await?.ok_or(RawError::Fatal("the index is not bound".into()))?.cursor;
    drop(c);
    let answer = fetch_delta(source, &DbChain(database), start).await?;
    let applied = apply_delta(database, epoch, &start.to_string(), &answer).await?;
    if let Applied::Prefix { cursor, blocks, removed, accepted, .. } = &applied {
        info!("Applied {blocks} chain blocks ({removed} transactions unaccepted, {accepted} accepted); cursor {cursor}");
    }
    Ok(applied)
}

/// The acceptance task: one pass per wake-up (after a raw commit or an idle poll). A wake-up during a pass is kept,
/// not dropped, so the last stored blocks never wait for unrelated later commits (Python `on_blocks_committed`); an
/// applied prefix wakes the next pass itself. A lost source names its state in the acceptance coverage and waits for
/// the next wake-up. A transient database failure is logged and retried from the durable cursor after a bounded
/// backoff (`retry`), so a database outage never ends the process (Python `_drain` logged it and retried); only an
/// invariant violation ends the task with its error.
pub async fn run_acceptance<S: ChainSource>(
    source: &mut S,
    database: &KaspaDbClient,
    wake: &Notify,
    retry: Retry,
) -> Result<(), String> {
    let mut backoff = Backoff::new(retry);
    loop {
        wake.notified().await;
        let failed = match accept_once(source, database).await {
            Ok(Applied::Prefix { .. }) => {
                wake.notify_one();
                continue;
            }
            Ok(_) => continue,
            Err(RawError::Source(lost)) => {
                warn!("No verified source for acceptance ({lost}); nothing applied");
                match record_coverage(database, "acceptance", &format!("source_{}", lost.state.as_str())).await {
                    Ok(()) => continue,
                    Err(f) => RawError::from(f),
                }
            }
            Err(e) => e,
        };
        match failed {
            RawError::Database(e) => {
                warn!(
                    "An acceptance pass failed on a transient database error ({e}); nothing of it is applied, retrying from the durable cursor"
                );
                backoff.recover(database, None).await?;
                wake.notify_one();
            }
            e => return Err(e.to_string()),
        }
    }
}

/// On SIGTERM the final acceptance attempt ends within this bound, well below the operator's stop wait (release-bundle
/// `pilot.sh`: `stop_service indexer 120`); what it does not apply resumes from the durable cursor.
pub const SHUTDOWN_ACCEPTANCE: Duration = Duration::from_secs(60);

/// After the raw loop stored its staged cluster on SIGTERM (Python `SourceFollower.shutdown`, #55 00fba229): the
/// running acceptance task is cancelled (a pass in flight rolls back and applies nothing; its pending wake-up is
/// dropped), then at most one acceptance attempt runs, bounded by `deadline`. It starts after every commit, so it sees
/// all stored blocks.
pub async fn final_acceptance<S: ChainSource>(
    running: JoinHandle<Result<(), String>>,
    source: &mut S,
    database: &KaspaDbClient,
    deadline: Duration,
) {
    running.abort();
    if let Ok(Err(e)) = running.await {
        error!("Acceptance had stopped: {e}");
    }
    match tokio::time::timeout(deadline, accept_once(source, database)).await {
        Ok(Ok(_)) => {}
        Ok(Err(RawError::Source(lost))) => info!("No verified source for a final acceptance pass ({lost})."),
        Ok(Err(e)) => error!("Final acceptance pass failed: {e}; it resumes from the durable cursor"),
        Err(_) => warn!("Final acceptance pass did not finish within {deadline:?}; it resumes from the durable cursor"),
    }
}
