use kaspa_rpc_core::{RpcBlock, RpcTransaction};
use simply_kaspa_database::models::block::Block as SqlBlock;
use simply_kaspa_database::models::block_parent::BlockParent as SqlBlockParent;
use simply_kaspa_database::models::transaction::Transaction as SqlTransaction;

use crate::{MappingError, blocks, transactions};

/// Qaspa: upstream's `--ignore-self-sends` filter (U13, refused since I1.1) is removed: every transaction is indexed.
#[derive(Clone, Default)]
pub struct KaspaDbMapper;

impl KaspaDbMapper {
    /// Qaspa: the raw maps take no field exclusions (`--exclude-fields`/`--disable` are refused, I1.1): every column
    /// the Goose schema requires is always written.
    pub fn new() -> KaspaDbMapper {
        KaspaDbMapper
    }

    pub fn map_block(&self, block: &RpcBlock) -> Result<SqlBlock, MappingError> {
        blocks::map_block(block)
    }

    pub fn map_block_parents(&self, block: &RpcBlock) -> Result<Vec<SqlBlockParent>, MappingError> {
        blocks::map_block_parents(block)
    }

    pub fn map_transaction(&self, transaction: &RpcTransaction) -> Result<SqlTransaction, MappingError> {
        transactions::map_transaction(transaction)
    }
}
