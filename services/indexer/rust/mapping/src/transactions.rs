use kaspa_rpc_core::RpcTransaction;

use simply_kaspa_database::models::transaction::Transaction as SqlTransaction;
use simply_kaspa_database::models::transaction_input::TransactionInput as SqlTransactionInput;
use simply_kaspa_database::models::transaction_output::TransactionOutput as SqlTransactionOutput;

use crate::{MappingError, checked};

/// Script version of the inherited stealth output format (Python `SCRIPT_VERSION_STEALTH`).
pub const SCRIPT_VERSION_STEALTH: u16 = 16;

/// Python `stealth_enricher.normalize_script_type`: the node's script class label and the script version to the
/// `script_type` enum of the Goose schema (001 + 003 `pubkey_mldsa_hash`). Unknown or absent is `non_standard` (F25).
pub fn normalize_script_type(class: Option<&str>, version: u16) -> &'static str {
    if version == SCRIPT_VERSION_STEALTH {
        return "stealth";
    }
    match class.unwrap_or("").to_lowercase().as_str() {
        "pubkey" => "pubkey",
        "pubkeyecdsa" => "pubkey_ecdsa",
        "pubkeymldsa" => "pubkey_mldsa",
        "pubkeymldsahash" => "pubkey_mldsa_hash",
        "scripthash" => "script_hash",
        _ => "non_standard",
    }
}

/// Qaspa: one observed transaction with its outputs and inputs as the Python raw writer stores them
/// (`BlocksProcessor.__add_tx_to_queue`, F21-F27). The typed gRPC transaction always carries its payload (hex, "" for
/// empty), so a raw observation is never unavailable here: `Some(bytes)`, `Some(vec![])` for known empty.
pub fn map_transaction(transaction: &RpcTransaction) -> Result<SqlTransaction, MappingError> {
    let verbose_data = transaction.verbose_data.as_ref().ok_or(MappingError("transaction verbose data is missing".into()))?;
    let tx_id = verbose_data.transaction_id;
    let outputs = transaction
        .outputs
        .iter()
        .enumerate()
        .map(|(i, output)| {
            let spk = &output.script_public_key;
            let verbose = output.verbose_data.as_ref();
            Ok(SqlTransactionOutput {
                output_index: checked(i, "output_index")?,
                amount: checked(output.value, "amount")?,
                script_public_key: spk.script().to_vec(),
                // a consensus u16 in a SMALLINT column: stored as its bit pattern (read back with `as u16`), never refused:
                // a refusal is fatal and every restart meets the same block again
                script_version: spk.version() as i16,
                script_type: normalize_script_type(verbose.map(|v| v.script_public_key_type.to_string()).as_deref(), spk.version()),
                // the canonical address with its prefix (upstream `payload_to_string` dropped it); none for a script
                // without an address (the node then sends no output verbose data)
                script_public_key_address: verbose.map(|v| v.script_public_key_address.to_string()),
            })
        })
        .collect::<Result<_, MappingError>>()?;
    let inputs = transaction
        .inputs
        .iter()
        .enumerate()
        .map(|(i, input)| {
            Ok(SqlTransactionInput {
                input_index: checked(i, "input_index")?,
                previous_outpoint_hash: input.previous_outpoint.transaction_id.to_string(),
                // u32 in an INTEGER column, bit pattern (`as u32` back): an index above i32::MAX cannot name a stored
                // output (output_index is a usize position checked above), so it simply stays unresolved
                previous_outpoint_index: input.previous_outpoint.index as i32,
                signature_script: input.signature_script.clone(),
                sig_op_count: input.sig_op_count.into(),
                // u64 in a BIGINT column, bit pattern (`as u64` back). u64::MAX is consensus's final sequence
                // (MAX_TX_IN_SEQUENCE_NUM) and bit 63 is SEQUENCE_LOCK_TIME_DISABLED: any standard transaction may carry
                // it, so refusing it would let anyone stop the writer for good (independent review H1)
                sequence: input.sequence as i64,
            })
        })
        .collect::<Result<_, MappingError>>()?;
    Ok(SqlTransaction {
        transaction_id: tx_id.to_string(),
        hash: verbose_data.hash.to_string(),
        version: 0,
        lock_time: 0,
        subnetwork_id: transaction.subnetwork_id.to_string(),
        gas: 0,
        payload: Some(transaction.payload.clone()),
        mass: checked(verbose_data.compute_mass, "mass")?,
        block_time: checked(verbose_data.block_time, "block_time")?,
        inputs,
        outputs,
    })
}
