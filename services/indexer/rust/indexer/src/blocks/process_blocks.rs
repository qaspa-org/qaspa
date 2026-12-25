//! Qaspa: one raw work item per block, the block with its transactions, staged into one cluster that is stored as a
//! unit (Python `BlocksProcessor` queues; F17, F21, F-payload). This replaces upstream's separate block and
//! transaction workers with their own commits, its block-id cache and the transaction worker's wait for the virtual
//! chain processor (B03, B08). Nothing staged here is durable until the cluster's commit, which writes the whole
//! cluster and the raw progress in one fenced transaction (I2.3).
use crate::blocks::fetch_blocks::BodyIndex;
use crate::vars::{RAW_GAP_KEY, get, owed_blocks, set, update_owed};
use indexmap::{IndexMap, IndexSet};
use kaspa_rpc_core::{RpcBlock, RpcHash};
use log::info;
use simply_kaspa_database::client::{Epoch, KaspaDbClient};
use simply_kaspa_database::failure::Failure;
use simply_kaspa_database::models::block::Block;
use simply_kaspa_database::models::block_parent::BlockParent;
use simply_kaspa_database::models::transaction::{Transaction, TransactionBlock};
use simply_kaspa_database::query::insert;
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use std::collections::HashSet;
use std::str::FromStr;
use std::time::Instant;

#[derive(Default)]
pub struct RawCluster {
    /// In walk order (ancestors first); a block staged again moves to the end.
    pub blocks: Vec<Block>,
    pub parents: Vec<BlockParent>,
    /// The first observation of each transaction, in walk order (its outputs/inputs get ids in this order).
    pub transactions: IndexMap<String, Transaction>,
    /// Every (transaction, block) appearance, also of a transaction staged or stored before.
    pub appearances: IndexSet<TransactionBlock>,
    /// When the oldest staged block was staged (Python `_queued_at`).
    pub queued_at: Option<Instant>,
    /// Estimated bytes of the staged transactions (scripts, payloads and a per-row allowance), so a cluster of full
    /// blocks is stored before it grows to gigabytes (independent review, second pass M1).
    pub bytes: usize,
}

/// The staged size of one transaction: its byte fields plus a fixed allowance per row for ids and numbers.
fn staged_bytes(t: &Transaction) -> usize {
    const ROW: usize = 128;
    let inputs: usize = t.inputs.iter().map(|i| i.signature_script.len() + ROW).sum();
    let outputs: usize = t.outputs.iter().map(|o| o.script_public_key.len() + ROW).sum();
    t.payload.as_ref().map_or(0, Vec::len) + inputs + outputs + ROW
}

impl RawCluster {
    /// Stage one block with its transactions (Python `__add_block_to_queue` and `__add_tx_to_queue`). A block that
    /// cannot be stored exactly, or a transaction whose payload contradicts its staged observation, is refused and
    /// leaves the cluster unchanged.
    pub fn add_block(&mut self, mapper: &KaspaDbMapper, block: &RpcBlock) -> Result<(), String> {
        let row = mapper.map_block(block).map_err(|e| e.to_string())?;
        let parents = mapper.map_block_parents(block).map_err(|e| e.to_string())?;
        let txs = block.transactions.iter().map(|t| mapper.map_transaction(t)).collect::<Result<Vec<_>, _>>();
        let txs = txs.map_err(|e| format!("block {}: {e}", row.hash))?;
        for t in &txs {
            // the transaction ID commits to the payload, whatever the witness: fill only unavailable bytes
            if let Some(staged) = self.transactions.get(&t.transaction_id)
                && let (Some(a), Some(b)) = (&staged.payload, &t.payload)
                && a != b
            {
                return Err(format!("conflicting payload for observed transaction {}", t.transaction_id));
            }
        }
        if self.blocks.is_empty() {
            self.queued_at = Some(Instant::now());
        }
        self.blocks.retain(|b| b.hash != row.hash);
        self.parents.retain(|p| p.block_hash != row.hash);
        for t in txs {
            self.appearances.insert(TransactionBlock { transaction_id: t.transaction_id.clone(), block_hash: row.hash.clone() });
            match self.transactions.get_mut(&t.transaction_id) {
                Some(staged) if staged.payload.is_none() => staged.payload = t.payload,
                Some(_) => {}
                None => {
                    self.bytes += staged_bytes(&t);
                    self.transactions.insert(t.transaction_id.clone(), t);
                }
            }
        }
        self.blocks.push(row);
        self.parents.extend(parents);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The block is staged.
    pub fn has_block(&self, block_hash: &str) -> bool {
        self.blocks.iter().any(|b| b.hash == block_hash)
    }

    /// The block's body is staged (a valid body holds a coinbase, so it has an appearance).
    pub fn has_body(&self, block_hash: &str) -> bool {
        self.appearances.iter().any(|a| a.block_hash == block_hash)
    }
}

/// What one committed cluster stored.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RawCommit {
    pub blocks: usize,
    /// Of `blocks`, how many were stored before (re-observed after a restart from the durable cursor).
    pub refetched: i64,
    pub new_transactions: u64,
    pub new_appearances: u64,
}

impl RawCluster {
    /// Store the cluster in one transaction (Python `commit_all`): blocks, parents, new transactions with all their
    /// outputs and inputs, appearances and the raw progress (`raw_last_block_hash`; a raw gap whose body is now
    /// stored is cleared) become durable together or not at all, behind the writer fence. Nothing monetary is
    /// written: acceptance owns spend, UTXO, address and chain state (F18). A stored transaction keeps its rows;
    /// only a payload stored as unavailable is filled, `block_time` becomes the earliest stored appearance's
    /// (`insert::settle_block_times`), and a contradicting payload refuses the whole cluster.
    /// `Ok` only after the commit: the caller clears the cluster then (ACK after commit, F17). `epoch`: the writer
    /// epoch the walk that staged the cluster started under; a cluster staged under an earlier epoch is refused.
    pub async fn commit(&self, database: &KaspaDbClient, epoch: Epoch) -> Result<RawCommit, Failure> {
        let e = |e: sqlx::Error| Failure::sql("raw cluster write failed", e);
        let hashes: Vec<String> = self.blocks.iter().map(|b| b.hash.clone()).collect();
        let mut tx = database.pool().begin().await.map_err(e)?;
        let refetched: i64 = sqlx::query_scalar("SELECT count(*) FROM blocks WHERE hash = ANY($1)")
            .bind(&hashes)
            .fetch_one(&mut *tx)
            .await
            .map_err(e)?;
        insert::insert_blocks(&self.blocks, &mut tx).await.map_err(e)?;
        insert::insert_block_parents(&self.parents, &mut tx).await.map_err(e)?;
        let ids: Vec<String> = self.transactions.keys().cloned().collect();
        let stored = insert::select_transaction_payloads(&ids, &mut tx).await.map_err(e)?;
        for (id, previous) in &stored {
            match (previous, &self.transactions[id].payload) {
                (None, Some(payload)) => {
                    insert::fill_transaction_payload(id, payload, &mut tx).await.map_err(e)?;
                }
                (Some(previous), Some(payload)) if previous != payload => {
                    return Err(format!("conflicting payload for stored transaction {id}").into());
                }
                _ => {}
            }
        }
        let new: Vec<_> = self.transactions.values().filter(|t| !stored.contains_key(&t.transaction_id)).collect();
        let new_transactions = insert::insert_new_transactions(&new, &mut tx).await.map_err(e)?;
        let appearances: Vec<_> = self.appearances.iter().cloned().collect();
        let new_appearances = insert::insert_transaction_blocks(&appearances, &mut tx).await.map_err(e)?;
        insert::settle_block_times(&ids, &mut tx).await.map_err(e)?;
        if let Some(last) = hashes.last() {
            // raw progress, distinct from the acceptance cursor (a restart resumes from that one)
            set(&mut tx, "raw_last_block_hash", last).await?;
            // owed blocks of this cluster leave the durable owed set (their bodies are stored with it); another owed
            // block is never discharged by this commit (#55 53374b13 commit_all, the same rule)
            let owed = owed_blocks(get(&mut tx, RAW_GAP_KEY).await?.as_deref());
            let discharged: Vec<String> = hashes.iter().filter(|h| owed.contains(*h)).cloned().collect();
            if !discharged.is_empty() {
                update_owed(&mut tx, &[], &discharged).await?;
            }
        }
        database.fence_write(&mut tx, epoch).await?;
        tx.commit().await.map_err(|e| Failure::sql("raw cluster commit failed", e))?;
        if refetched > 0 {
            info!("Re-fetched {refetched} already stored blocks (of {} in this cluster)", hashes.len());
        }
        Ok(RawCommit { blocks: hashes.len(), refetched, new_transactions, new_appearances })
    }
}

/// Bodies already observed: staged in `cluster` or with a stored appearance (Python `_body_stored`).
pub struct StoredBodies<'a> {
    pub cluster: &'a RawCluster,
    pub database: &'a KaspaDbClient,
}

impl BodyIndex for StoredBodies<'_> {
    async fn stored(&self, hashes: &[RpcHash]) -> Result<HashSet<RpcHash>, Failure> {
        let names: Vec<String> = hashes.iter().map(|h| h.to_string()).collect();
        let stored: Vec<String> = sqlx::query_scalar("SELECT DISTINCT block_hash FROM transaction_blocks WHERE block_hash = ANY($1)")
            .bind(&names)
            .fetch_all(self.database.pool())
            .await
            .map_err(|e| Failure::sql("index cannot be read", e))?;
        let found = names.into_iter().filter(|n| self.cluster.has_body(n) || stored.contains(n));
        found.map(|n| RpcHash::from_str(&n).map_err(|e| Failure::invariant(e.to_string()))).collect()
    }
}
