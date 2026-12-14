//! Qaspa: one raw work item per block, the block with its transactions, staged into one cluster that is stored as a
//! unit (Python `BlocksProcessor` queues; F17, F21, F-payload). This replaces upstream's separate block and
//! transaction workers with their own commits, its block-id cache and the transaction worker's wait for the virtual
//! chain processor (B03, B08). Nothing staged here is durable until the cluster's commit (I2.3).
use indexmap::{IndexMap, IndexSet};
use kaspa_rpc_core::RpcBlock;
use simply_kaspa_database::models::block::Block;
use simply_kaspa_database::models::block_parent::BlockParent;
use simply_kaspa_database::models::transaction::{Transaction, TransactionBlock};
use simply_kaspa_mapping::mapper::KaspaDbMapper;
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

    /// The block's body is staged (a valid body holds a coinbase, so it has an appearance).
    pub fn has_body(&self, block_hash: &str) -> bool {
        self.appearances.iter().any(|a| a.block_hash == block_hash)
    }
}
