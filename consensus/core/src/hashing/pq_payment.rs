//! Full canonical ordinary-PQ payment message for the pure ML-DSA interface.
//!
//! This is deliberately independent of the inherited classical sighash and its
//! cached 32-byte subhashes. Every supported transaction field and every actual
//! previous output's authorization/value is encoded directly. Validation of the
//! source/currentness of those entries belongs to the caller's consensus view.

use crate::{
    constants::{PQ_PAYMENT_COMMITMENT_SIZE, PQ_PAYMENT_MAX_INPUTS, PQ_PAYMENT_MAX_OUTPUTS, PQ_PAYMENT_SCRIPT_VERSION},
    pq_payment::PqPaymentContext,
    tx::{ScriptPublicKey, VerifiableTransaction},
};
use thiserror::Error;

pub const PQ_PAYMENT_MESSAGE_DOMAIN: &[u8] = b"Qaspa/PQPayment/Message/v1\0";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PqSigningError {
    #[error("PQ payment signing requires an explicit nonzero chain identity")]
    MissingChainIdentity,
    #[error("PQ payments require version 0, native subnetwork and zero gas")]
    UnsupportedTransaction,
    #[error("PQ payload length does not fit its u32 signing-message field")]
    PayloadLengthOverflow,
    #[error("unsupported PQ payment input/output count")]
    UnsupportedShape,
    #[error("PQ payment input index {0} is out of range")]
    InvalidInputIndex(usize),
    #[error("missing authoritative previous output for input {0}")]
    MissingPrevout(usize),
    #[error("input {0} does not reference a compact PQ output")]
    UnsupportedPrevout(usize),
    #[error("input {0} must declare exactly one PQ signature operation")]
    InvalidSigOpCount(usize),
    #[error("output {0} is not a compact PQ output")]
    UnsupportedOutput(usize),
}

/// Original ML-DSA-44 API, including synthetic chain IDs.
pub fn pq_payment_signing_message(
    transaction: &impl VerifiableTransaction,
    input_index: usize,
    chain_id: [u8; 32],
) -> Result<Vec<u8>, PqSigningError> {
    pq_payment_signing_message_with_context(transaction, input_index, PqPaymentContext::legacy_44(chain_id))
}

/// Encode the full ALL message for the trusted payment profile.
///
/// Witness bytes, storage-mass commitment and cached transaction ID are omitted.
/// Recompute this message after any draft/prevout mutation; it keeps no cache.
/// Missing entries return an error without calling the potentially panicking
/// `populated_input` accessor. The VM separately checks the witness mode byte.
pub fn pq_payment_signing_message_with_context(
    transaction: &impl VerifiableTransaction,
    input_index: usize,
    context: PqPaymentContext,
) -> Result<Vec<u8>, PqSigningError> {
    let chain_id = context.chain_id();
    let suite = context.suite();
    if chain_id == [0; 32] {
        return Err(PqSigningError::MissingChainIdentity);
    }
    let tx = transaction.tx();
    if tx.version != 0 || !tx.subnetwork_id.is_native() || tx.gas != 0 {
        return Err(PqSigningError::UnsupportedTransaction);
    }
    let payload_length = u32::try_from(tx.payload.len()).map_err(|_| PqSigningError::PayloadLengthOverflow)?;
    if !(1..=PQ_PAYMENT_MAX_INPUTS).contains(&tx.inputs.len()) || !(1..=PQ_PAYMENT_MAX_OUTPUTS).contains(&tx.outputs.len()) {
        return Err(PqSigningError::UnsupportedShape);
    }
    if input_index >= tx.inputs.len() {
        return Err(PqSigningError::InvalidInputIndex(input_index));
    }

    let mut message = PQ_PAYMENT_MESSAGE_DOMAIN.to_vec();
    message.extend_from_slice(&chain_id);
    message.extend_from_slice(&[suite.suite_byte(), suite.signing_version(), suite.signing_mode()]);
    message.extend_from_slice(&(input_index as u32).to_le_bytes());
    message.extend_from_slice(&tx.version.to_le_bytes());
    message.extend_from_slice(&(tx.inputs.len() as u32).to_le_bytes());
    for (index, input) in tx.inputs.iter().enumerate() {
        let entry = transaction.utxo(index).ok_or(PqSigningError::MissingPrevout(index))?;
        if !compact_output(&entry.script_public_key) {
            return Err(PqSigningError::UnsupportedPrevout(index));
        }
        if input.sig_op_count != 1 {
            return Err(PqSigningError::InvalidSigOpCount(index));
        }
        message.extend_from_slice(&input.previous_outpoint.transaction_id.as_bytes());
        message.extend_from_slice(&input.previous_outpoint.index.to_le_bytes());
        message.extend_from_slice(&input.sequence.to_le_bytes());
        message.push(input.sig_op_count);
        message.extend_from_slice(&entry.amount.to_le_bytes());
        append_script(&mut message, &entry.script_public_key);
    }
    message.extend_from_slice(&(tx.outputs.len() as u32).to_le_bytes());
    for (index, output) in tx.outputs.iter().enumerate() {
        if !compact_output(&output.script_public_key) {
            return Err(PqSigningError::UnsupportedOutput(index));
        }
        message.extend_from_slice(&output.value.to_le_bytes());
        append_script(&mut message, &output.script_public_key);
    }
    message.extend_from_slice(&tx.lock_time.to_le_bytes());
    message.extend_from_slice(tx.subnetwork_id.as_ref());
    message.extend_from_slice(&tx.gas.to_le_bytes());
    message.extend_from_slice(&payload_length.to_le_bytes());
    message.extend_from_slice(&tx.payload);
    Ok(message)
}

fn compact_output(script: &ScriptPublicKey) -> bool {
    script.version() == PQ_PAYMENT_SCRIPT_VERSION && script.script().len() == PQ_PAYMENT_COMMITMENT_SIZE
}

fn append_script(message: &mut Vec<u8>, script: &ScriptPublicKey) {
    message.extend_from_slice(&script.version().to_le_bytes());
    message.extend_from_slice(&(script.script().len() as u32).to_le_bytes());
    message.extend_from_slice(script.script());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        subnets::{SUBNETWORK_ID_COINBASE, SUBNETWORK_ID_NATIVE},
        tx::{PopulatedTransaction, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
    };
    use kaspa_hashes::Hash;

    const CHAIN: [u8; 32] = [0x51; 32];

    fn fixture(inputs: usize, outputs: usize) -> (Transaction, Vec<UtxoEntry>) {
        let output_script = ScriptPublicKey::new(PQ_PAYMENT_SCRIPT_VERSION, vec![0x82; 32].into());
        let tx = Transaction::new(
            0,
            (0..inputs)
                .map(|i| TransactionInput::new(TransactionOutpoint::new(Hash::from_bytes([i as u8 + 1; 32]), i as u32), vec![], 7, 1))
                .collect(),
            (0..outputs).map(|_| TransactionOutput::new(1_000_000, output_script.clone())).collect(),
            5,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        );
        let entries = (0..inputs)
            .map(|i| {
                UtxoEntry::new(3_000_000, ScriptPublicKey::new(PQ_PAYMENT_SCRIPT_VERSION, vec![i as u8 + 0x61; 32].into()), 4, false)
            })
            .collect();
        (tx, entries)
    }

    fn message(tx: &Transaction, entries: &[UtxoEntry]) -> Vec<u8> {
        pq_payment_signing_message(&PopulatedTransaction { tx, entries: entries.to_vec() }, 0, CHAIN).unwrap()
    }

    #[test]
    fn canonical_message_pins_framing_and_supported_shapes() {
        for (inputs, outputs) in [(1, 1), (1, 2), (2, 2), (6, 1), (6, 2)] {
            let (tx, entries) = fixture(inputs, outputs);
            let encoded = message(&tx, &entries);
            // Contract bytes: 116 fixed, 91 per populated input, 46 per output.
            assert_eq!(encoded.len(), 116 + 91 * inputs + 46 * outputs);
            assert_eq!(&encoded[..27], b"Qaspa/PQPayment/Message/v1\0");
            assert_eq!(&encoded[27..59], &CHAIN);
            assert_eq!(&encoded[59..62], &[1, 1, 1]);
            assert_eq!(&encoded[62..66], &0u32.to_le_bytes());
            assert_eq!(&encoded[66..68], &0u16.to_le_bytes());
            assert_eq!(&encoded[68..72], &(inputs as u32).to_le_bytes());
        }
    }

    #[test]
    fn pq_testnet3_message_and_legacy_chain_adapter() {
        use crate::config::params::PqProfile;
        let (mut tx, entries) = fixture(1, 1);
        tx.payload = vec![0, 0xff, 0x80, 1];
        let populated = PopulatedTransaction::new(&tx, entries);
        let context = PqPaymentContext::from_profile(PqProfile::Testnet3);
        let message = pq_payment_signing_message_with_context(&populated, 0, context).unwrap();
        // Public encoding trace. Dummy compact outputs isolate encoding from
        // key generation. Integers below are written in wire order.
        assert_eq!(message.len(), 257);
        assert_eq!(
            faster_hex::hex_string(&message),
            concat!(
                "51617370612f50515061796d656e742f4d6573736167652f763100",
                "cd2d91a713fa299331623da3b2c29eacc9437796339e91306ea30b189d2bebce",
                "02010100000000000001000000",
                "0101010101010101010101010101010101010101010101010101010101010101",
                "00000000070000000000000001c0c62d0000000000010020000000",
                "6161616161616161616161616161616161616161616161616161616161616161",
                "0100000040420f0000000000010020000000",
                "8282828282828282828282828282828282828282828282828282828282828282",
                "0500000000000000",
                "0000000000000000000000000000000000000000",
                "00000000000000000400000000ff8001",
            )
        );
        let legacy = pq_payment_signing_message(&populated, 0, context.chain_id()).unwrap();
        assert_eq!(legacy[59], 1);
        assert_eq!(&message[..59], &legacy[..59]);
        assert_eq!(&message[60..], &legacy[60..]);
        for profile in [PqProfile::Devnet1, PqProfile::Testnet2] {
            let old = PqPaymentContext::from_profile(profile);
            assert_eq!(
                pq_payment_signing_message_with_context(&populated, 0, old),
                pq_payment_signing_message(&populated, 0, old.chain_id())
            );
        }
    }

    #[test]
    fn payload_bytes_and_length_are_bound_without_changing_empty_framing() {
        let (mut tx, entries) = fixture(2, 2);
        let empty = message(&tx, &entries);
        assert_eq!(&empty[empty.len() - 4..], &0u32.to_le_bytes());
        tx.payload = vec![0, 0xff, 0x80, 1];
        let encoded = message(&tx, &entries);
        assert_eq!(&encoded[..empty.len() - 4], &empty[..empty.len() - 4]);
        assert_eq!(&encoded[empty.len() - 4..empty.len()], &4u32.to_le_bytes());
        assert_eq!(&encoded[empty.len()..], &tx.payload);
        assert_eq!(encoded.len(), empty.len() + tx.payload.len());
        tx.payload[0] ^= 1;
        assert_ne!(encoded, message(&tx, &entries));
        tx.payload.pop();
        assert_ne!(encoded, message(&tx, &entries));
        tx.payload.clear();
        assert_eq!(empty, message(&tx, &entries));
    }

    #[test]
    fn chain_selector_and_all_spent_authority_are_bound() {
        let (mut tx, entries) = fixture(2, 2);
        let original = message(&tx, &entries);
        let populated = PopulatedTransaction::new(&tx, entries.clone());
        assert_ne!(original, pq_payment_signing_message(&populated, 1, CHAIN).unwrap());
        assert_ne!(original, pq_payment_signing_message(&populated, 0, [0x52; 32]).unwrap());
        for index in 0..entries.len() {
            let mut altered = entries.clone();
            altered[index].amount += 1;
            assert_ne!(original, message(&tx, &altered));
            altered[index].amount -= 1;
            altered[index].script_public_key = ScriptPublicKey::new(PQ_PAYMENT_SCRIPT_VERSION, vec![0x96; 32].into());
            assert_ne!(original, message(&tx, &altered));
        }
        tx.inputs[1].previous_outpoint.index += 1;
        assert_ne!(original, message(&tx, &entries));
        tx.inputs[1].previous_outpoint.index -= 1;
        tx.inputs[1].previous_outpoint.transaction_id = Hash::from_bytes([0x36; 32]);
        assert_ne!(original, message(&tx, &entries));
    }

    #[test]
    fn draft_mutation_never_reuses_cached_id_or_subhashes() {
        let (tx, entries) = fixture(2, 2);
        let original = message(&tx, &entries);
        let mut changed = tx.clone();
        changed.inputs[1].sequence += 1;
        assert_ne!(original, message(&changed, &entries));
        changed = tx.clone();
        changed.outputs[1].value += 1;
        assert_eq!(changed.id(), tx.id()); // deliberately stale inherited ID
        assert_ne!(original, message(&changed, &entries));
        changed = tx.clone();
        changed.outputs[1].script_public_key = ScriptPublicKey::new(PQ_PAYMENT_SCRIPT_VERSION, vec![0x97; 32].into());
        assert_ne!(original, message(&changed, &entries));
        changed = tx.clone();
        changed.lock_time += 1;
        assert_ne!(original, message(&changed, &entries));
        changed = tx.clone();
        changed.inputs[1].signature_script = vec![1, 2, 3];
        changed.set_mass(9_000);
        changed.finalize();
        assert_eq!(original, message(&changed, &entries));
        let mut later_view = entries.clone();
        later_view[0].block_daa_score += 10;
        later_view[0].is_coinbase = true;
        // Current maturity/acceptance is checked separately by consensus; it is
        // not an immutable authorization field or a cached signature verdict.
        assert_eq!(original, message(&tx, &later_view));
    }

    #[test]
    fn missing_context_and_unsupported_shapes_fail_without_panicking() {
        let (tx, entries) = fixture(1, 1);
        let populated = PopulatedTransaction::new(&tx, entries.clone());
        assert_eq!(pq_payment_signing_message(&populated, 0, [0; 32]), Err(PqSigningError::MissingChainIdentity));
        assert_eq!(pq_payment_signing_message(&populated, 1, CHAIN), Err(PqSigningError::InvalidInputIndex(1)));
        let missing = PopulatedTransaction { tx: &tx, entries: vec![] };
        assert_eq!(pq_payment_signing_message(&missing, 0, CHAIN), Err(PqSigningError::MissingPrevout(0)));
        let (two_inputs, mut one_entry) = fixture(2, 1);
        one_entry.pop();
        let missing_other = PopulatedTransaction { tx: &two_inputs, entries: one_entry };
        assert_eq!(pq_payment_signing_message(&missing_other, 0, CHAIN), Err(PqSigningError::MissingPrevout(1)));
        for (inputs, outputs) in [(0, 1), (7, 1), (1, 0), (1, 3)] {
            let (tx, entries) = fixture(inputs, outputs);
            assert_eq!(
                pq_payment_signing_message(&PopulatedTransaction::new(&tx, entries), 0, CHAIN),
                Err(PqSigningError::UnsupportedShape)
            );
        }
    }

    #[test]
    fn rejects_unqualified_transaction_and_monetary_classes() {
        let (tx, entries) = fixture(1, 1);
        for mutate in [
            |t: &mut Transaction| t.version = 1,
            |t: &mut Transaction| t.gas = 1,
            |t: &mut Transaction| t.subnetwork_id = SUBNETWORK_ID_COINBASE,
        ] {
            let mut changed = tx.clone();
            mutate(&mut changed);
            assert_eq!(
                pq_payment_signing_message(&PopulatedTransaction::new(&changed, entries.clone()), 0, CHAIN),
                Err(PqSigningError::UnsupportedTransaction)
            );
        }
        let mut changed = tx.clone();
        changed.inputs[0].sig_op_count = 0;
        assert_eq!(
            pq_payment_signing_message(&PopulatedTransaction::new(&changed, entries.clone()), 0, CHAIN),
            Err(PqSigningError::InvalidSigOpCount(0))
        );
        for (version, size) in [(0, 32), (1, 31), (2, 32)] {
            let script = ScriptPublicKey::new(version, vec![0; size].into());
            let mut changed = tx.clone();
            changed.outputs[0].script_public_key = script.clone();
            assert_eq!(
                pq_payment_signing_message(&PopulatedTransaction::new(&changed, entries.clone()), 0, CHAIN),
                Err(PqSigningError::UnsupportedOutput(0))
            );
            let mut altered_entries = entries.clone();
            altered_entries[0].script_public_key = script;
            assert_eq!(
                pq_payment_signing_message(&PopulatedTransaction::new(&tx, altered_entries), 0, CHAIN),
                Err(PqSigningError::UnsupportedPrevout(0))
            );
        }
    }
}
