/// Qaspa: a `blocks` row as the Goose schema (001) defines it and the Python writer stores it (F19): lowercase-hex
/// hashes, `blue_work` as the node's RPC hex, the exact u64 nonce for `NUMERIC(20,0)`, the verbose difficulty.
/// `is_chain_block` and the miner columns are not observations: acceptance owns the first, nothing writes the others.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub hash: String,
    pub accepted_id_merkle_root: String,
    pub difficulty: f64,
    pub selected_parent_hash: String,
    pub bits: i64,
    pub blue_score: i64,
    pub blue_work: String,
    pub daa_score: i64,
    pub hash_merkle_root: String,
    pub nonce: u64,
    pub pruning_point: String,
    pub timestamp: i64,
    pub utxo_commitment: String,
    pub version: i16,
}
