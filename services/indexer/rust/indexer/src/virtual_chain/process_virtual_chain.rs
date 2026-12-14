//! Qaspa: one acceptance transaction per selected-chain answer (I3.2; F33-F40, B11, review A3; Python
//! `VirtualChainProcessor.apply_virtual_chain_response` at #55 befb5a13). Upstream removed and added acceptances in
//! separate pool commits, then saved a `vcp_checkpoint` whose failure was only logged, and adjusted a tip distance
//! from reorg counts. Here removals, accepted additions, UTXO/spend/address/stealth state, chain flags, coverage and
//! the durable cursor are written in the caller's transaction, under the acceptance lock, only while the answer's
//! start is still the durable cursor; `apply_delta` fences and commits it as one unit.
use crate::vars::{RAW_GAP_KEY, RAW_GAP_REASON, chain_identity, get, lock_coverage, set, set_coverage};
use crate::virtual_chain::accept_transactions::{accept, add_address_history, create_utxos, spend_inputs_of, sql_error};
use crate::virtual_chain::add_chain_blocks::set_chain_blocks;
use crate::virtual_chain::fetch_virtual_chain::{AcceptingBlock, ChainAnswer};
use crate::virtual_chain::remove_chain_blocks::unaccept_blocks;
use log::{debug, warn};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_database::query::insert::select_transaction_payloads;
use sqlx::PgConnection;
use std::collections::{HashMap, HashSet};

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
pub async fn apply_answer(c: &mut PgConnection, start: &str, answer: &ChainAnswer, max_blocks: usize) -> Result<Applied, String> {
    // The cursor read after the lock must see a commit made while this transaction waited: true under READ
    // COMMITTED (each statement takes a new snapshot), not under REPEATABLE READ, so anything else is refused.
    let isolation: String = sqlx::query_scalar("SELECT current_setting('transaction_isolation') FROM pg_advisory_xact_lock($1)")
        .bind(ACCEPTANCE_LOCK_ID)
        .fetch_one(&mut *c)
        .await
        .map_err(sql_error)?;
    if isolation != "read committed" {
        return Err(format!("acceptance requires READ COMMITTED, not {isolation}"));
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
    // Removals without any added block cannot move the cursor past the removed blocks (A4): money and cursor stay,
    // the gap is reported and the same cursor is retried (fetch_delta reconciles it once an ancestor is proved).
    if prefix.is_empty() && !delta.removed.is_empty() && gap.is_empty() && accepted.is_empty() {
        gap = "acceptance_data_incomplete".into();
    }
    if gap.is_empty() {
        // the raw walk waits at a block whose body was not served: the history is not complete (#55 930ada68). Read
        // under the coverage lock, after a concurrent raw report committed.
        lock_coverage(c).await?;
        if get(c, RAW_GAP_KEY).await?.is_some_and(|g| !g.is_empty()) {
            gap = RAW_GAP_REASON.into();
        }
    }
    set_coverage(c, "acceptance", &gap).await?;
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
            return Err(format!("the selected-chain payload of accepted transaction {id} contradicts its observed payload"));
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
    let target = target.map(|t| t.parse::<i64>().map_err(|_| format!("invalid {BACKFILL_TARGET_KEY} {t:?}"))).transpose()?;
    if target.is_some_and(|t| daa[&last.hash] >= t) && get(c, "coverage_backfill").await?.is_some_and(|g| !g.is_empty()) {
        set_coverage(c, "backfill", "").await?;
    }
    Ok(Applied::Prefix { cursor: last.hash.clone(), blocks: prefix.len(), removed, accepted: newly.len(), gap })
}

/// One fenced acceptance unit: `apply_answer` in its own READ COMMITTED transaction, fenced against a successor and
/// committed (Python: caller's `commit`). `Ok` only after the commit; a stale answer writes nothing. On an error the
/// outcome is read from the database by the next request, which always starts at the durable cursor (F34, I3.3).
pub async fn apply_delta(database: &KaspaDbClient, start: &str, answer: &ChainAnswer) -> Result<Applied, String> {
    let mut tx = database.pool().begin().await.map_err(sql_error)?;
    let applied = apply_answer(&mut tx, start, answer, MAX_ACCEPTED_BLOCKS_PER_BATCH).await?;
    if let Applied::Stale { .. } = applied {
        return Ok(applied); // rolled back: nothing was written
    }
    database.fence_write(&mut tx).await?;
    tx.commit().await.map_err(|e| format!("acceptance commit failed: {e}"))?;
    Ok(applied)
}
