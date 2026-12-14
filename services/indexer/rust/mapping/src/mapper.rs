use kaspa_rpc_core::{RpcBlock, RpcOptionalTransaction, RpcTransaction};
use simply_kaspa_cli::cli_args::CliArgs;
use simply_kaspa_database::models::address_transaction::AddressTransaction as SqlAddressTransaction;
use simply_kaspa_database::models::block::Block as SqlBlock;
use simply_kaspa_database::models::block_parent::BlockParent as SqlBlockParent;
use simply_kaspa_database::models::script_transaction::ScriptTransaction as SqlScriptTransaction;
use simply_kaspa_database::models::transaction::Transaction as SqlTransaction;
use std::collections::HashSet;

use crate::{MappingError, blocks, transactions};

#[derive(Clone)]
pub struct KaspaDbMapper {
    ignore_self_sends_groups: Vec<HashSet<String>>,
}

impl KaspaDbMapper {
    /// Qaspa: the raw maps take no field exclusions (`--exclude-fields`/`--disable` are refused, I1.1): every column
    /// the Goose schema requires is always written.
    pub fn new(cli_args: CliArgs) -> KaspaDbMapper {
        KaspaDbMapper {
            ignore_self_sends_groups: cli_args
                .ignore_self_sends
                .unwrap_or_default()
                .into_iter()
                .map(|s| s.split(',').filter(|a| !a.is_empty()).map(str::to_owned).collect::<HashSet<String>>())
                .filter(|g| !g.is_empty())
                .collect(),
        }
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

    pub fn map_optional_transaction_inputs_address(&self, transaction: &RpcOptionalTransaction) -> Vec<SqlAddressTransaction> {
        transactions::map_optional_transaction_inputs_address(transaction)
    }

    pub fn map_optional_transaction_outputs_address(&self, transaction: &RpcOptionalTransaction) -> Vec<SqlAddressTransaction> {
        transactions::map_optional_transaction_outputs_address(transaction)
    }

    pub fn map_optional_transaction_inputs_script(&self, transaction: &RpcOptionalTransaction) -> Vec<SqlScriptTransaction> {
        transactions::map_optional_transaction_inputs_script(transaction)
    }

    pub fn map_optional_transaction_outputs_script(&self, transaction: &RpcOptionalTransaction) -> Vec<SqlScriptTransaction> {
        transactions::map_optional_transaction_outputs_script(transaction)
    }

    /// Returns `true` if all outputs of this transaction belong to a single ignore-self-sends group.
    /// Used in the rejected-transactions phase where input addresses are unavailable.
    /// Coinbase transactions are never filtered.
    pub fn is_self_send_outputs_only(&self, transaction: &RpcTransaction) -> bool {
        if self.ignore_self_sends_groups.is_empty() || transaction.outputs.is_empty() {
            return false;
        }
        if transaction.subnetwork_id.is_builtin() {
            return false;
        }
        let output_addrs: Vec<String> = transaction
            .outputs
            .iter()
            .map(|o| o.verbose_data.as_ref().unwrap().script_public_key_address.address_to_string())
            .collect();
        self.ignore_self_sends_groups.iter().any(|group| output_addrs.iter().all(|a| group.contains(a)))
    }

    /// Returns `true` if all inputs and outputs of this transaction belong to a single ignore-self-sends group.
    /// Used in the virtual-chain acceptance phase where both sides are available.
    /// Coinbase transactions are never filtered.
    pub fn is_self_send_full(&self, transaction: &RpcOptionalTransaction) -> bool {
        if self.ignore_self_sends_groups.is_empty() || transaction.outputs.is_empty() {
            return false;
        }
        if transaction.subnetwork_id.as_ref().unwrap().is_builtin() {
            return false;
        }
        let all_addrs: Vec<String> = transaction
            .outputs
            .iter()
            .map(|o| o.verbose_data.as_ref().unwrap().script_public_key_address.as_ref().unwrap().address_to_string())
            .chain(transaction.inputs.iter().map(|i| {
                i.verbose_data
                    .as_ref()
                    .unwrap()
                    .utxo_entry
                    .as_ref()
                    .unwrap()
                    .verbose_data
                    .as_ref()
                    .unwrap()
                    .script_public_key_address
                    .as_ref()
                    .unwrap()
                    .address_to_string()
            }))
            .collect();
        self.ignore_self_sends_groups.iter().any(|group| all_addrs.iter().all(|a| group.contains(a)))
    }
}
