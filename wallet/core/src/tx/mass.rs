//!
//! Transaction mass calculator.
//!

use crate::error::Error;
use crate::result::Result;
use kaspa_addresses::PaymentSuite;
use kaspa_consensus_client as kcc;
use kaspa_consensus_client::UtxoEntryReference;
use kaspa_consensus_core::mass::{
    self as consensus_mass, ContextualMasses, NonContextualMasses, calc_storage_mass as consensus_calc_storage_mass,
};
use kaspa_consensus_core::tx::{
    PopulatedTransaction, SCRIPT_VECTOR_SIZE, Transaction, TransactionInput, TransactionOutput, VerifiableTransaction,
};
use kaspa_consensus_core::{config::params::Params, constants::*, subnets::SUBNETWORK_ID_SIZE};
use kaspa_hashes::HASH_SIZE;
use kaspa_txscript::script_class::ScriptClass;

// pub const ECDSA_SIGNATURE_SIZE: u64 = 64;
// pub const SCHNORR_SIGNATURE_SIZE: u64 = 64;
pub const SIGNATURE_SIZE: u64 = 1 + 64 + 1; //1 byte for OP_DATA_65 + 64 (length of signature) + 1 byte for sig hash type

/// MINIMUM_RELAY_TRANSACTION_FEE specifies the minimum transaction fee for a transaction to be accepted to
/// the mempool and relayed. It is specified in sompi per 1kg (or 1000 grams) of transaction mass.
pub(crate) const MINIMUM_RELAY_TRANSACTION_FEE: u64 = 1000;

/// MAXIMUM_STANDARD_TRANSACTION_MASS is the maximum mass allowed for transactions that
/// are considered standard and will therefore be relayed and considered for mining.
pub use consensus_mass::MAXIMUM_STANDARD_TRANSACTION_MASS;

/// minimum_required_transaction_relay_fee returns the minimum transaction fee required
/// for a transaction with the passed mass to be accepted into the mempool and relayed.
pub fn calc_minimum_required_transaction_relay_fee(mass: u64) -> u64 {
    consensus_mass::minimum_relay_fee(mass, MINIMUM_RELAY_TRANSACTION_FEE)
}

/// is_transaction_output_dust returns whether or not the passed transaction output
/// amount is considered dust or not based on the configured minimum transaction
/// relay fee.
///
/// Dust is defined in terms of the minimum transaction relay fee. In particular,
/// if the cost to the network to spend coins is more than 1/3 of the minimum
/// transaction relay fee, it is considered dust.
///
/// It is exposed by `MiningManager` for use by transaction generators and wallets.
/// Compatibility helper for classical or historical suite-44 outputs. For compact
/// payments use the profile-aware calculator, since the script alone has no suite.
pub fn is_transaction_output_dust(transaction_output: &TransactionOutput) -> bool {
    // Unspendable outputs are considered dust.
    //
    // TODO: call script engine when available
    // if txscript.is_unspendable(transaction_output.script_public_key.script()) {
    //     return true
    // }
    // TODO: Remove this code when script engine is available
    let is_pq = ScriptClass::from_script(&transaction_output.script_public_key) == ScriptClass::PubKeyMLDSAHash;
    if is_pq {
        return consensus_mass::is_pq_dust(transaction_output, PaymentSuite::Mldsa44, MINIMUM_RELAY_TRANSACTION_FEE);
    }
    if transaction_output.script_public_key.script().len() < 33 {
        return true;
    }

    // The total serialized size consists of the output and the associated
    // input script to redeem it. Since there is no input script
    // to redeem it yet, use the minimum size of a typical input script.
    //
    // Pay-to-pubkey bytes breakdown:
    //
    //  Output to pubkey (43 bytes):
    //   8 value, 1 script len, 34 script [1 OP_DATA_32,
    //   32 pubkey, 1 OP_CHECKSIG]
    //
    //  Input (105 bytes):
    //   36 prev outpoint, 1 script len, 64 script [1 OP_DATA_64,
    //   64 sig], 4 sequence
    //
    // The most common scripts are pay-to-pubkey, and as per the above
    // breakdown, the minimum size of a p2pk input script is 148 bytes. So
    // that figure is used.
    // let output = transaction_output.clone().try_into().unwrap();
    let input_size = 148;
    let total_serialized_size = consensus_mass::transaction_output_estimated_serialized_size(transaction_output) + input_size;

    // The output is considered dust if the cost to the network to spend the
    // coins is more than 1/3 of the minimum free transaction relay fee.
    // mp.config.MinimumRelayTransactionFee is in sompi/KB, so multiply
    // by 1000 to convert to bytes.
    //
    // Using the typical values for a pay-to-pubkey transaction from
    // the breakdown above and the default minimum free transaction relay
    // fee of 1000, this equates to values less than 546 sompi being
    // considered dust.
    //
    // The following is equivalent to (value/total_serialized_size) * (1/3) * 1000
    // without needing to do floating point math.
    //
    // Since the multiplication may overflow a u64, 2 separate calculation paths
    // are considered to avoid overflowing.
    let value = transaction_output.value;
    match value.checked_mul(1000) {
        Some(value_1000) => value_1000 / (3 * total_serialized_size) < MINIMUM_RELAY_TRANSACTION_FEE,
        None => (value as u128 * 1000 / (3 * total_serialized_size as u128)) < MINIMUM_RELAY_TRANSACTION_FEE as u128,
    }
}

// The most common scripts are pay-to-pubkey, and as per the above
// breakdown, the minimum size of a p2pk input script is 148 bytes. So
// that figure is used.
pub const STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE: u64 = transaction_standard_output_serialized_byte_size() + 148;
pub const STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE_3X: u64 = STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE * 3;

/// Resource results are separate: the transaction commits storage mass, while
/// relay/template selection uses the maximum of storage, compute and transient.
#[derive(Clone, Debug)]
pub struct PqResourceAssessment {
    pub estimated_serialized_size: u64,
    pub non_contextual_masses: NonContextualMasses,
    pub contextual_masses: ContextualMasses,
    pub fee: u64,
    pub minimum_relay_fee: u64,
}

impl PqResourceAssessment {
    pub fn overall_mass(&self) -> u64 {
        self.contextual_masses.max(self.non_contextual_masses)
    }
}

// pub fn is_standard_output_amount_dust(value: u64) -> bool {
//     match value.checked_mul(1000) {
//         Some(value_1000) => value_1000 / STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE_3X < MINIMUM_RELAY_TRANSACTION_FEE,
//         None => (value as u128 * 1000 / STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE_3X as u128) < MINIMUM_RELAY_TRANSACTION_FEE as u128,
//     }
// }

// pub fn is_standard_output_amount_dust(network_params: &NetworkParams, value: u64) -> bool {
// pub fn is_dust(_network_params: &NetworkParams, value: u64) -> bool {
//     // if let Some(dust_threshold_sompi) = network_params.dust_threshold_sompi {
//     //     return value < dust_threshold_sompi;
//     // } else {
//     match value.checked_mul(1000) {
//         Some(value_1000) => value_1000 / STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE_3X < MINIMUM_RELAY_TRANSACTION_FEE,
//         None => (value as u128 * 1000 / STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE_3X as u128) < MINIMUM_RELAY_TRANSACTION_FEE as u128,
//     }
//     // }
// }

// transaction_estimated_serialized_size is the estimated size of a transaction in some
// serialization. This has to be deterministic, but not necessarily accurate, since
// it's only used as the size component in the transaction and block mass limit
// calculation.
pub fn transaction_serialized_byte_size(tx: &Transaction) -> u64 {
    // let inner = tx.inner();

    let mut size: u64 = 0;
    size += 2; // Tx version (u16)
    size += 8; // Number of inputs (u64)
    let inputs_size: u64 = tx.inputs.iter().map(transaction_input_serialized_byte_size).sum();
    size += inputs_size;

    size += 8; // number of outputs (u64)
    let outputs_size: u64 = tx.outputs.iter().map(transaction_output_serialized_byte_size).sum();
    size += outputs_size;

    size += 8; // lock time (u64)
    size += SUBNETWORK_ID_SIZE as u64;
    size += 8; // gas (u64)
    size += HASH_SIZE as u64; // payload hash

    size += 8; // length of the payload (u64)
    size += tx.payload.len() as u64;
    size
}

pub const fn blank_transaction_serialized_byte_size() -> u64 {
    let mut size: u64 = 0;
    size += 2; // Tx version (u16)
    size += 8; // Number of inputs (u64)
    // ~ skip input size for blank tx
    size += 8; // number of outputs (u64)
    // ~ skip output size for blank tx
    size += 8; // lock time (u64)
    size += SUBNETWORK_ID_SIZE as u64;
    size += 8; // gas (u64)
    size += HASH_SIZE as u64; // payload hash

    size += 8; // length of the payload (u64)
    // ~ skip payload size for blank tx
    size
}

fn transaction_input_serialized_byte_size(input: &TransactionInput) -> u64 {
    let mut size = 0;
    size += outpoint_estimated_serialized_size();

    size += 8; // length of signature script (u64)
    size += input.signature_script.len() as u64;

    size += 8; // sequence (uint64)
    size
}

const fn outpoint_estimated_serialized_size() -> u64 {
    let mut size: u64 = 0;
    size += HASH_SIZE as u64; // Previous tx ID
    size += 4; // Index (u32)
    size
}

pub fn transaction_output_serialized_byte_size(output_inner: &TransactionOutput) -> u64 {
    let mut size: u64 = 0;
    size += 8; // value (u64)
    size += 2; // output.ScriptPublicKey.Version (u16)
    size += 8; // length of script public key (u64)
    size += output_inner.script_public_key.script().len() as u64;
    size
}

pub const fn transaction_standard_output_serialized_byte_size() -> u64 {
    let mut size: u64 = 0;
    size += 8; // value (u64)
    size += 2; // output.ScriptPublicKey.Version (u16)
    size += 8; // length of script public key (u64)
    //max script size as per SCRIPT_VECTOR_SIZE
    size += SCRIPT_VECTOR_SIZE as u64;
    size
}

pub struct MassCalculator {
    pq_suite: std::result::Result<PaymentSuite, &'static str>,
    mass_per_tx_byte: u64,
    mass_per_script_pub_key_byte: u64,
    mass_per_sig_op: u64,
    storage_mass_parameter: u64,
}

impl MassCalculator {
    pub fn new(consensus_params: &Params) -> Self {
        Self {
            pq_suite: consensus_params
                .pq_payment_context()
                .and_then(|context| context.map(|selected| selected.suite()).ok_or("PQ payment requires a validated profile")),
            mass_per_tx_byte: consensus_params.mass_per_tx_byte,
            mass_per_script_pub_key_byte: consensus_params.mass_per_script_pub_key_byte,
            mass_per_sig_op: consensus_params.mass_per_sig_op,
            storage_mass_parameter: consensus_params.storage_mass_parameter,
        }
    }

    pub fn is_dust(&self, value: u64) -> bool {
        match value.checked_mul(1000) {
            Some(value_1000) => value_1000 / STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE_3X < MINIMUM_RELAY_TRANSACTION_FEE,
            None => (value as u128 * 1000 / STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE_3X as u128) < MINIMUM_RELAY_TRANSACTION_FEE as u128,
        }
    }

    pub fn calc_compute_mass_for_signed_consensus_transaction(&self, tx: &Transaction) -> u64 {
        let payload_len = tx.payload.len();
        self.blank_transaction_compute_mass()
            + self.calc_compute_mass_for_payload(payload_len)
            + self.calc_compute_mass_for_client_transaction_outputs(&tx.outputs)
            + self.calc_compute_mass_for_client_transaction_inputs(&tx.inputs)
    }

    pub(crate) fn blank_transaction_compute_mass(&self) -> u64 {
        blank_transaction_serialized_byte_size() * self.mass_per_tx_byte
    }

    pub(crate) fn calc_compute_mass_for_payload(&self, payload_byte_size: usize) -> u64 {
        payload_byte_size as u64 * self.mass_per_tx_byte
    }

    pub(crate) fn calc_compute_mass_for_client_transaction_outputs(&self, outputs: &[TransactionOutput]) -> u64 {
        outputs.iter().map(|output| self.calc_compute_mass_for_client_transaction_output(output)).sum()
    }

    pub(crate) fn calc_compute_mass_for_client_transaction_inputs(&self, inputs: &[TransactionInput]) -> u64 {
        inputs.iter().map(|input| self.calc_compute_mass_for_client_transaction_input(input)).sum::<u64>()
    }

    pub(crate) fn calc_compute_mass_for_client_transaction_output(&self, output: &TransactionOutput) -> u64 {
        // +2 for u16 version
        self.mass_per_script_pub_key_byte * (2 + output.script_public_key.script().len() as u64)
            + transaction_output_serialized_byte_size(output) * self.mass_per_tx_byte
    }

    pub(crate) fn calc_compute_mass_for_client_transaction_input(&self, input: &TransactionInput) -> u64 {
        input.sig_op_count as u64 * self.mass_per_sig_op + transaction_input_serialized_byte_size(input) * self.mass_per_tx_byte
    }

    pub(crate) fn calc_compute_mass_for_signature(&self, minimum_signatures: u16) -> u64 {
        SIGNATURE_SIZE * self.mass_per_tx_byte * minimum_signatures.max(1) as u64
    }

    pub(crate) fn pq_suite(&self) -> Result<PaymentSuite> {
        self.pq_suite.map_err(|message| Error::Custom(message.into()))
    }

    pub(crate) fn is_pq_dust(&self, output: &TransactionOutput) -> bool {
        self.pq_suite.map_or(true, |suite| consensus_mass::is_pq_dust(output, suite, MINIMUM_RELAY_TRANSACTION_FEE))
    }

    pub(crate) fn calc_compute_mass_for_pq_signature(&self) -> Result<u64> {
        Ok(self.pq_suite()?.witness_len() as u64 * self.mass_per_tx_byte)
    }

    /// Assesses the bounded ordinary B shape using the node's mass calculator.
    /// This is resource/preflight validation, not cryptographic verification.
    pub fn assess_pq_transaction(&self, populated: &impl VerifiableTransaction) -> Result<PqResourceAssessment> {
        let suite = self.pq_suite()?;
        let tx = populated.tx();
        let invalid = || Error::Custom("unsupported or inconsistent PQ payment resource shape".into());
        if tx.version != 0
            || tx.subnetwork_id != kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE
            || tx.gas != 0
            || !(1..=PQ_PAYMENT_MAX_INPUTS).contains(&tx.inputs.len())
            || !(1..=PQ_PAYMENT_MAX_OUTPUTS).contains(&tx.outputs.len())
        {
            return Err(invalid());
        }
        let mut inputs = 0u64;
        let mut outpoints = std::collections::HashSet::new();
        for (index, input) in tx.inputs.iter().enumerate() {
            let entry = populated.utxo(index).ok_or_else(invalid)?;
            if input.signature_script.len() != suite.witness_len()
                || input.sig_op_count != 1
                || ScriptClass::from_script(&entry.script_public_key) != ScriptClass::PubKeyMLDSAHash
                || !outpoints.insert(input.previous_outpoint)
                || entry.amount == 0
            {
                return Err(invalid());
            }
            inputs = inputs.checked_add(entry.amount).filter(|sum| *sum <= MAX_SOMPI).ok_or_else(invalid)?;
        }
        let mut outputs = 0u64;
        for output in &tx.outputs {
            if ScriptClass::from_script(&output.script_public_key) != ScriptClass::PubKeyMLDSAHash {
                return Err(invalid());
            }
            if self.is_pq_dust(output) {
                return Err(Error::Custom("PQ payment or change is below the profile dust threshold".into()));
            }
            outputs = outputs.checked_add(output.value).filter(|sum| *sum <= MAX_SOMPI).ok_or_else(invalid)?;
        }
        let fee = inputs.checked_sub(outputs).ok_or_else(invalid)?;
        let calculator = consensus_mass::MassCalculator::new(
            self.mass_per_tx_byte,
            self.mass_per_script_pub_key_byte,
            self.mass_per_sig_op,
            self.storage_mass_parameter,
        );
        let non_contextual_masses = calculator.calc_non_contextual_masses(tx);
        let contextual_masses = calculator.calc_contextual_masses(populated).ok_or_else(invalid)?;
        if contextual_masses.max(non_contextual_masses) > MAXIMUM_STANDARD_TRANSACTION_MASS {
            return Err(Error::GeneratorTransactionIsTooHeavy);
        }
        // Match current node admission: minimum relay fee is based on compute
        // mass; transient and storage still independently constrain admission.
        let minimum_relay_fee = calc_minimum_required_transaction_relay_fee(non_contextual_masses.compute_mass);
        if fee < minimum_relay_fee {
            return Err(Error::Custom("PQ payment fee is below the node minimum relay fee".into()));
        }
        Ok(PqResourceAssessment {
            estimated_serialized_size: consensus_mass::transaction_estimated_serialized_size(tx),
            non_contextual_masses,
            contextual_masses,
            fee,
            minimum_relay_fee,
        })
    }

    /// Exact size-only estimate for an unsigned transaction. Placeholder witness
    /// bytes never leave this function and never establish signature validity.
    pub fn estimate_pq_transaction(&self, tx: &Transaction, utxos: &[UtxoEntryReference]) -> Result<PqResourceAssessment> {
        if !(1..=PQ_PAYMENT_MAX_INPUTS).contains(&tx.inputs.len())
            || !(1..=PQ_PAYMENT_MAX_OUTPUTS).contains(&tx.outputs.len())
            || tx.inputs.len() != utxos.len()
            || tx.inputs.iter().zip(utxos).any(|(input, utxo)| {
                !input.signature_script.is_empty() || input.previous_outpoint != utxo.utxo.outpoint.clone().into()
            })
        {
            return Err(Error::Custom("PQ estimate requires unsigned inputs and matching prevouts".into()));
        }
        let witness_len = self.pq_suite()?.witness_len();
        let mut shape = tx.clone();
        for input in &mut shape.inputs {
            input.signature_script = vec![0; witness_len];
        }
        self.assess_pq_transaction(&PopulatedTransaction::new(&shape, utxos.iter().map(Into::into).collect()))
    }

    pub fn calc_signature_compute_mass_for_inputs(&self, number_of_inputs: usize, minimum_signatures: u16) -> u64 {
        SIGNATURE_SIZE * self.mass_per_tx_byte * minimum_signatures.max(1) as u64 * number_of_inputs as u64
    }

    pub fn calc_minimum_transaction_fee_from_mass(&self, mass: u64) -> u64 {
        calc_minimum_required_transaction_relay_fee(mass)
    }

    pub fn calc_compute_mass_for_unsigned_consensus_transaction(&self, tx: &Transaction, minimum_signatures: u16) -> u64 {
        self.calc_compute_mass_for_signed_consensus_transaction(tx)
            + self.calc_signature_compute_mass_for_inputs(tx.inputs.len(), minimum_signatures)
    }

    // provisional
    #[inline(always)]
    pub fn calc_fee_for_mass(&self, mass: u64) -> u64 {
        mass
    }

    pub fn combine_mass(&self, compute_mass: u64, storage_mass: u64) -> u64 {
        compute_mass.max(storage_mass)
    }

    /// Calculates the overall mass of this transaction, combining both compute and storage masses.
    pub fn calc_overall_mass_for_unsigned_client_transaction(&self, tx: &kcc::Transaction, minimum_signatures: u16) -> Result<u64> {
        let cctx = Transaction::from(tx);
        let utxos = tx.utxo_entry_references()?;
        if utxos.iter().any(|entry| ScriptClass::from_script(&entry.utxo.script_public_key) == ScriptClass::PubKeyMLDSAHash) {
            return self.calc_overall_mass_for_unsigned_consensus_transaction(&cctx, &utxos, minimum_signatures);
        }
        let storage_mass = self.calc_storage_mass_for_transaction(tx)?.ok_or(Error::MassCalculationError)?;
        let compute_mass = self.calc_compute_mass_for_unsigned_consensus_transaction(&cctx, minimum_signatures);
        Ok(self.combine_mass(compute_mass, storage_mass))
    }

    pub fn calc_overall_mass_for_unsigned_consensus_transaction(
        &self,
        tx: &Transaction,
        utxos: &[UtxoEntryReference],
        minimum_signatures: u16,
    ) -> Result<u64> {
        if utxos.iter().any(|entry| ScriptClass::from_script(&entry.utxo.script_public_key) == ScriptClass::PubKeyMLDSAHash) {
            if minimum_signatures != 1 {
                return Err(Error::Custom("PQ payments require one signature per input".into()));
            }
            return Ok(self.estimate_pq_transaction(tx, utxos)?.overall_mass());
        }
        let storage_mass = self.calc_storage_mass_for_transaction_parts(utxos, &tx.outputs).ok_or(Error::MassCalculationError)?;
        let compute_mass = self.calc_compute_mass_for_unsigned_consensus_transaction(tx, minimum_signatures);
        Ok(self.combine_mass(compute_mass, storage_mass))
    }

    pub fn calc_storage_mass_for_transaction(&self, tx: &kcc::Transaction) -> Result<Option<u64>> {
        let utxos = tx.utxo_entry_references()?;
        let outputs = tx.outputs();
        Ok(self.calc_storage_mass_for_transaction_parts(&utxos, &outputs))
    }

    pub fn calc_storage_mass_for_transaction_parts(
        &self,
        inputs: &[UtxoEntryReference],
        outputs: &[TransactionOutput],
    ) -> Option<u64> {
        consensus_calc_storage_mass(
            false,
            inputs.iter().map(|entry| entry.into()),
            outputs.iter().map(|out| out.into()),
            self.storage_mass_parameter,
        )
    }

    pub fn calc_storage_mass_output_harmonic(&self, outputs: &[TransactionOutput]) -> Option<u64> {
        outputs
            .iter()
            .map(|out| self.storage_mass_parameter.checked_div(out.value))
            .try_fold(0u64, |total, current| current.and_then(|current| total.checked_add(current)))
    }

    pub fn calc_storage_mass_output_harmonic_single(&self, output_value: u64) -> u64 {
        self.storage_mass_parameter / output_value
    }

    pub fn calc_storage_mass_input_mean_arithmetic(&self, total_input_value: u64, number_of_inputs: u64) -> u64 {
        let mean_input_value = total_input_value / number_of_inputs;
        number_of_inputs.saturating_mul(self.storage_mass_parameter / mean_input_value)
    }

    pub fn calc_storage_mass(&self, output_harmonic: u64, total_input_value: u64, number_of_inputs: u64) -> u64 {
        let input_arithmetic = self.calc_storage_mass_input_mean_arithmetic(total_input_value, number_of_inputs);
        output_harmonic.saturating_sub(input_arithmetic)
    }
}

#[cfg(test)]
mod pq_resource_tests {
    use super::*;
    use kaspa_consensus_core::{
        config::params::PqProfile,
        subnets::SUBNETWORK_ID_NATIVE,
        tx::{ScriptPublicKey, TransactionOutpoint, UtxoEntry},
    };

    fn shape(inputs: usize, outputs: usize) -> (Transaction, Vec<UtxoEntry>) {
        let script = ScriptPublicKey::from_vec(PQ_PAYMENT_SCRIPT_VERSION, vec![0x6a; PQ_PAYMENT_COMMITMENT_SIZE]);
        let entries = vec![UtxoEntry::new(1_000_000_000, script.clone(), 0, false); inputs];
        let inputs = (0..inputs)
            .map(|index| {
                TransactionInput::new(
                    TransactionOutpoint::new(kaspa_hashes::Hash::from_u64_word(index as u64 + 1), 0),
                    vec![0; PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE],
                    0,
                    1,
                )
            })
            .collect();
        let outputs = vec![TransactionOutput::new(100_000_000, script); outputs];
        (Transaction::new(0, inputs, outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]), entries)
    }

    #[test]
    fn pq_size_and_mass_agree_with_node_for_supported_shapes() {
        let params = PqProfile::Devnet1.params();
        let wallet = MassCalculator::new(&params);
        let node = consensus_mass::MassCalculator::new_with_consensus_params(&params);
        for (inputs, outputs, size, compute, transient) in
            [(1, 1, 3935, 4803, 15740), (1, 2, 3985, 4921, 15940), (6, 1, 22890, 27758, 91560), (6, 2, 22940, 27876, 91760)]
        {
            let (tx, entries) = shape(inputs, outputs);
            let populated = PopulatedTransaction::new(&tx, entries);
            let result = wallet.assess_pq_transaction(&populated).unwrap();
            assert_eq!(result.estimated_serialized_size, size);
            assert_eq!(result.non_contextual_masses, NonContextualMasses::new(compute, transient));
            assert_eq!(result.non_contextual_masses, node.calc_non_contextual_masses(&tx));
            assert_eq!(result.contextual_masses.storage_mass, node.calc_contextual_masses(&populated).unwrap().storage_mass);
            assert_eq!(result.minimum_relay_fee, compute);
            assert!(result.overall_mass() <= MAXIMUM_STANDARD_TRANSACTION_MASS);
        }
    }

    #[test]
    fn candidate_estimates_exact_witness_payload_and_relay_boundaries() {
        let calculator = MassCalculator::new(&PqProfile::Testnet3.params());
        let mut crossed = PqProfile::Testnet3.params();
        crossed.pq_chain_id = Some(PqProfile::Testnet2.chain_id());
        assert!(MassCalculator::new(&crossed).pq_suite().is_err());
        let script = ScriptPublicKey::from_vec(PQ_PAYMENT_SCRIPT_VERSION, vec![0x6a; 32]);
        assert!(calculator.is_pq_dust(&TransactionOutput::new(21_983, script.clone())));
        assert!(!calculator.is_pq_dust(&TransactionOutput::new(21_984, script)));
        for (inputs, outputs, payload, expected) in [
            (1, 1, 0, Some((7422, 8290, 29688))),
            (3, 2, 0, Some((22028, 24564, 88112))),
            (3, 2, 2972, Some((25000, 27536, 100000))),
            (3, 2, 2973, None),
            (4, 1, 0, None),
            (6, 2, 0, None),
        ] {
            let (mut tx, entries) = shape(inputs, outputs);
            assert!(calculator.assess_pq_transaction(&PopulatedTransaction::new(&tx, entries.clone())).is_err());
            tx.payload = vec![0x5a; payload];
            for input in &mut tx.inputs {
                input.signature_script = vec![0; 7226];
            }
            let result = calculator.assess_pq_transaction(&PopulatedTransaction::new(&tx, entries));
            if let Some((size, compute, transient)) = expected {
                let assessment = result.unwrap();
                assert_eq!(assessment.estimated_serialized_size, size);
                assert_eq!(assessment.non_contextual_masses, NonContextualMasses::new(compute, transient));
                assert_eq!(assessment.minimum_relay_fee, compute);
            } else {
                assert!(matches!(result, Err(Error::GeneratorTransactionIsTooHeavy)));
            }
        }
    }

    #[test]
    fn pq_preflight_rejects_invalid_resources_without_guessing() {
        let calc = MassCalculator::new(&PqProfile::Devnet1.params());
        for (inputs, outputs) in [(0, 1), (7, 1), (1, 0), (1, 3)] {
            let (tx, entries) = shape(inputs, outputs);
            assert!(calc.assess_pq_transaction(&PopulatedTransaction::new(&tx, entries)).is_err());
        }
        let (mut tx, entries) = shape(2, 1);
        tx.inputs[1].previous_outpoint = tx.inputs[0].previous_outpoint;
        assert!(calc.assess_pq_transaction(&PopulatedTransaction::new(&tx, entries)).is_err());
        let (mut tx, entries) = shape(1, 1);
        tx.inputs[0].signature_script.pop();
        assert!(calc.assess_pq_transaction(&PopulatedTransaction::new(&tx, entries)).is_err());
        let (mut tx, entries) = shape(1, 1);
        tx.outputs[0].value = 1_000_000_000;
        assert!(calc.assess_pq_transaction(&PopulatedTransaction::new(&tx, entries)).is_err());
        let script = ScriptPublicKey::from_vec(PQ_PAYMENT_SCRIPT_VERSION, vec![0x6a; PQ_PAYMENT_COMMITMENT_SIZE]);
        assert!(is_transaction_output_dust(&TransactionOutput::new(11_522, script.clone())));
        assert!(!is_transaction_output_dust(&TransactionOutput::new(11_523, script)));
    }
}
