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

/// The direct parents, level 0 of the header, as upstream stores them (F20). Higher levels belong to the pruning proof:
/// nothing reads them from the index, and they were 90 % of the table.
pub fn map_block_parents(block: &RpcBlock) -> Result<Vec<SqlBlockParent>, MappingError> {
    Ok(block
        .header
        .parents_by_level
        .first()
        .into_iter()
        .flatten()
        .map(|parent| SqlBlockParent { block_hash: block.header.hash.to_string(), parent_hash: parent.to_string(), parent_level: 0 })
        .collect())
}
