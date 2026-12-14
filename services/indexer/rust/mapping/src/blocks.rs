use kaspa_rpc_core::{RpcBlock, ToRpcHex};

use simply_kaspa_database::models::block::Block as SqlBlock;
use simply_kaspa_database::models::block_parent::BlockParent as SqlBlockParent;

use crate::{MappingError, checked};

/// Qaspa: the Python writer's block row (`BlocksProcessor.__add_block_to_queue`, F19). Every field is a required
/// observation: a missing verbose part or an out-of-range integer is an error, never a default (F27).
pub fn map_block(block: &RpcBlock) -> Result<SqlBlock, MappingError> {
    let h = &block.header;
    let verbose_data = block.verbose_data.as_ref().ok_or_else(|| MappingError::missing("block verbose data", h.hash))?;
    Ok(SqlBlock {
        hash: h.hash.to_string(),
        accepted_id_merkle_root: h.accepted_id_merkle_root.to_string(),
        difficulty: verbose_data.difficulty,
        selected_parent_hash: verbose_data.selected_parent_hash.to_string(),
        bits: h.bits.into(),
        blue_score: checked(h.blue_score, "blue_score")?,
        blue_work: h.blue_work.to_rpc_hex(),
        daa_score: checked(h.daa_score, "daa_score")?,
        hash_merkle_root: h.hash_merkle_root.to_string(),
        nonce: h.nonce,
        pruning_point: h.pruning_point.to_string(),
        timestamp: checked(h.timestamp, "timestamp")?,
        utxo_commitment: h.utxo_commitment.to_string(),
        version: checked(h.version, "version")?,
    })
}

/// Qaspa: parents of every level with `parent_level` (upstream kept level 0 only, F20). The key is
/// (block, parent): a parent repeated on a higher level keeps its first (lowest) level, as Python stores it.
pub fn map_block_parents(block: &RpcBlock) -> Result<Vec<SqlBlockParent>, MappingError> {
    let mut seen = std::collections::HashSet::new();
    let mut parents = vec![];
    for (level, hashes) in block.header.parents_by_level.iter().enumerate() {
        for parent in hashes.iter().filter(|p| seen.insert(**p)) {
            parents.push(SqlBlockParent {
                block_hash: block.header.hash.to_string(),
                parent_hash: parent.to_string(),
                parent_level: checked(level, "parent_level")?,
            });
        }
    }
    Ok(parents)
}
