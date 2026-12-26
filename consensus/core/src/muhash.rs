// Preserve the historical import path for MuHash callers.
pub use crate::utxo::UtxoAccumulator as MuHashExtensions;

use crate::{
    hashing::HasherExtensions,
    tx::{TransactionOutpoint, UtxoEntry},
    utxo::UtxoAccumulator,
};
use kaspa_hashes::HasherBase;
use kaspa_muhash::MuHash;

impl UtxoAccumulator for MuHash {
    fn with_capacity(_capacity: usize) -> Self {
        // MuHash folds each update into a fixed-size numerator or denominator.
        Self::new()
    }

    fn add_utxo(&mut self, outpoint: &TransactionOutpoint, entry: &UtxoEntry) {
        let mut writer = self.add_element_builder();
        write_utxo(&mut writer, entry, outpoint);
        writer.finalize();
    }

    fn remove_utxo(&mut self, outpoint: &TransactionOutpoint, entry: &UtxoEntry) {
        let mut writer = self.remove_element_builder();
        write_utxo(&mut writer, entry, outpoint);
        writer.finalize();
    }

    fn merge(&mut self, other: Self) {
        self.combine(&other);
    }
}

pub(crate) fn write_utxo(writer: &mut impl HasherBase, entry: &UtxoEntry, outpoint: &TransactionOutpoint) {
    writer
        // Outpoint
        .update(outpoint.transaction_id)
        .update(outpoint.index.to_le_bytes())
        // Utxo entry
        .update(entry.block_daa_score.to_le_bytes())
        .update(entry.amount.to_le_bytes())
        .write_bool(entry.is_coinbase)
        .update(entry.script_public_key.version().to_le_bytes())
        .write_var_bytes(entry.script_public_key.script());
}
