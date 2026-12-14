use crate::models::transaction_input::TransactionInput;
use crate::models::transaction_output::TransactionOutput;

/// Qaspa: a `transactions` row as the raw path observes it (F21/F22). `hash` is the verbose (witness) hash, `mass`
/// the verbose compute mass, `subnetwork_id` the node's full 40-hex encoding. `version`, `lock_time` and `gas` are
/// written as the Python writer writes them (its model default 0), not from the transaction. `payload` is the raw
/// observation: `Some(b"")` is known empty, `None` is unavailable (never normalised; F-payload). The acceptance
/// columns stay at their defaults: only acceptance sets them (F18).
#[derive(Clone, Debug, PartialEq)]
pub struct Transaction {
    pub transaction_id: String,
    pub hash: String,
    pub version: i16,
    pub lock_time: i64,
    pub subnetwork_id: String,
    pub gas: i64,
    pub payload: Option<Vec<u8>>,
    pub mass: i64,
    pub block_time: i64,
    pub inputs: Vec<TransactionInput>,
    pub outputs: Vec<TransactionOutput>,
}

/// Qaspa: one `transaction_blocks` appearance; every (transaction, block) pair observed is kept (F21).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TransactionBlock {
    pub transaction_id: String,
    pub block_hash: String,
}
