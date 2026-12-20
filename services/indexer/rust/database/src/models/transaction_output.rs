/// Qaspa: a `tx_outputs` row (F23/F25): exact amount, script bytes with their version and the `script_type` enum
/// label, and the canonical address with its prefix (`None` when the node reports no address). Spend columns stay at
/// their defaults: only acceptance sets them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionOutput {
    pub output_index: i32,
    pub amount: i64,
    pub script_public_key: Vec<u8>,
    pub script_version: i16,
    pub script_type: &'static str,
    pub script_public_key_address: Option<String>,
}
