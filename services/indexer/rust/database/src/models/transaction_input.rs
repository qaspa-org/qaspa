/// Qaspa: a `tx_inputs` row (F24): INT indexes, the exact signature script and the sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionInput {
    pub input_index: i32,
    pub previous_outpoint_hash: String,
    pub previous_outpoint_index: i32,
    pub signature_script: Vec<u8>,
    pub sig_op_count: i32,
    pub sequence: i64,
}
