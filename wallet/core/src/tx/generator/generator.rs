//!
//! Transaction generator module used for creating multi-stage transactions
//! optimized for parallelized DAG processing.
//!
//! The [`Generator`] intakes a set of UTXO entries and accumulates them as
//! inputs into a single transaction. If transaction hits mass boundaries
//! before 1) desired amount is reached or 2) all UTXOs are consumed, the
//! transaction is yielded and a "relay" transaction is created.
//!
//! If "relay" transactions are created, the [`Generator`] will aggregate
//! such transactions into a single transaction and repeat the process
//! until 1) desired amount is reached or 2) all UTXOs are consumed.
//!
//! This processing results in a creation of a transaction tree where
//! each level (stage) of this tree is submitted to the network in parallel.
//!
//!```text
//!
//! Tx1 Tx2 Tx3 Tx4 Tx5 Tx6     | stage 0 (relays to stage 1)
//!  |   |   |   |   |   |      |
//!  +---+   +---+   +---+      |
//!    |       |       |        |
//!   Tx7     Tx8     Tx9       | stage 1 (relays to stage 2)
//!    |       |       |        |
//!    +-------+-------+        |
//!            |                |
//!           Tx10              | stage 2 (final outbound transaction)
//!
//!```
//!
//! The generator will produce transactions in the following order:
//! Tx1, Tx2, Tx3, Tx4, Tx5, Tx6, Tx7, Tx8, Tx9, Tx10
//!
//! Transactions within a single stage are independent of one another
//! and as such can be processed in parallel.
//!
//! The [`Generator`] acts as a transaction iterator, yielding transactions
//! for each iteration. These transactions can be obtained via an iterator
//! interface or via an async Stream interface.
//!
//! Q: Why is this not implemented as a single loop?
//!
//! A: There are a number of requirements that need to be handled:
//!
//! 1. UTXO entry consumption while creating inputs may result in
//!    additional fees, requiring additional UTXO entries to cover
//!    the fees. Goto 1. (this is a classic issue, can be solved using padding)
//!
//! 2. The overall design strategy for this processor is to allow
//!    concurrent processing of a large number of transactions and UTXOs.
//!    This implementation avoids in-memory aggregation of all
//!    transactions that may result in OOM conditions.
//!
//! 3. If used with a large UTXO set, the transaction generation process
//!    needs to be asynchronous to avoid blocking the main thread. In the
//!    context of WASM32 SDK, not doing that while working with large
//!    UTXO sets will result in a browser UI freezing.
//!

use crate::imports::*;
use crate::result::Result;
use crate::tx::generator::stealth_change::DynStealthChangeCreator;
use crate::tx::{
    Fees, GeneratorSettings, GeneratorSummary, PaymentDestination, PendingTransaction, PendingTransactionIterator,
    PendingTransactionStream, RandomFeeSettings, mass::*,
};
use crate::utxo::{NetworkParams, UtxoContext, UtxoEntryReference};
use kaspa_addresses::Version;
use kaspa_consensus_client::UtxoEntry;
use kaspa_consensus_core::constants::{MAX_SOMPI, PQ_PAYMENT_MAX_OUTPUTS, UNACCEPTED_DAA_SCORE};
use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
use kaspa_consensus_core::tx::{Transaction, TransactionInput, TransactionOutpoint, TransactionOutput};
use kaspa_stealth::StealthAddress;
use kaspa_txscript::{pay_to_address_script, pay_to_stealth, script_class::ScriptClass};
use rand::{Rng, rngs::OsRng};
use std::collections::VecDeque;

use super::SignerT;

pub(crate) fn validate_payment_output_network(address: &Address, network_type: NetworkType, change_address: &Address) -> Result<()> {
    if change_address.version == Version::PubKeyMLDSAHash && address.prefix != change_address.prefix {
        return Err(Error::GeneratorPaymentOutputNetworkTypeMismatch);
    }
    let output_network = NetworkType::try_from(address.prefix)?;
    // Allow StealthTestnet prefix for all test networks (testnet, simnet, devnet).
    let is_stealth_on_test_network = address.prefix.is_stealth()
        && matches!(network_type, NetworkType::Testnet | NetworkType::Simnet | NetworkType::Devnet)
        && matches!(output_network, NetworkType::Testnet);
    if output_network != network_type && !is_stealth_on_test_network {
        return Err(Error::GeneratorPaymentOutputNetworkTypeMismatch);
    }
    Ok(())
}

// fee reduction - when a transactions has some storage mass
// and the total mass is below this threshold (as well as
// other conditions), we attempt to accumulate additional
// inputs to reduce storage mass/fees
const TRANSACTION_MASS_BOUNDARY_FOR_ADDITIONAL_INPUT_ACCUMULATION: u64 = MAXIMUM_STANDARD_TRANSACTION_MASS / 5 * 4;
// optimization boundary - when aggregating inputs,
// we don't perform any checks until we reach this mass
// or the aggregate input amount reaches the requested
// output amount
const TRANSACTION_MASS_BOUNDARY_FOR_STAGE_INPUT_ACCUMULATION: u64 = MAXIMUM_STANDARD_TRANSACTION_MASS / 5 * 4;

/// Mutable [`Generator`] state used to track the current transaction generation process.
struct Context {
    /// iterator containing UTXO entries available for transaction generation
    utxo_source_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static>,
    /// List of priority UTXO entries, that are consumed before polling the iterator
    priority_utxo_entries: Option<VecDeque<UtxoEntryReference>>,
    /// HashSet containing priority UTXO entries, used for filtering
    /// for potential duplicates from the iterator
    priority_utxo_entry_filter: Option<HashSet<UtxoEntryReference>>,
    /// total number of UTXOs consumed by the single generator instance
    aggregated_utxos: usize,
    /// total fees of all transactions issued by
    /// the single generator instance
    aggregate_fees: u64,
    /// total mass of all transactions issued by
    /// the single generator instance
    aggregate_mass: u64,
    /// number of generated transactions
    number_of_transactions: usize,
    /// Number of generated stages. Stage represents multiple transactions
    /// executed in parallel. Each stage is a tree level in the transaction
    /// tree. When calculating time for submission of transactions, the estimated
    /// time per transaction (either as DAA score or a fee-rate based estimate)
    /// should be multiplied by the number of stages.
    number_of_stages: usize,
    /// current tree stage
    stage: Option<Box<Stage>>,
    /// Rejected or "stashed" UTXO entries that are consumed before polling
    /// the iterator. This store is used in edge cases when UTXO entry from the
    /// iterator has been consumed but was rejected due to mass constraints or
    /// other conditions.
    utxo_stash: VecDeque<UtxoEntryReference>,
    /// final transaction id
    final_transaction_id: Option<TransactionId>,
    /// signifies that the generator is finished
    /// no more items will be produced in the
    /// iterator or a stream
    is_done: bool,
}

/// [`Generator`] stage. A "tree level" processing stage, used to track
/// transactions processed during a stage.
#[derive(Default)]
struct Stage {
    /// iterator containing UTXO entries from the previous tree stage
    utxo_iterator: Option<Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static>>,
    /// UTXOs generated during this stage
    utxo_accumulator: Vec<UtxoEntryReference>,
    /// Total aggregate value of all inputs consumed during this stage
    aggregate_input_value: u64,
    /// Total aggregate value of all fees incurred during this stage
    aggregate_fees: u64,
    /// Total number of transactions generated during this stage
    number_of_transactions: usize,
}

impl Stage {
    fn new(previous: Stage) -> Stage {
        let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> =
            Box::new(previous.utxo_accumulator.into_iter());

        Stage {
            utxo_iterator: Some(utxo_iterator),
            utxo_accumulator: vec![],
            aggregate_input_value: 0,
            aggregate_fees: 0,
            number_of_transactions: 0,
        }
    }
}

impl std::fmt::Debug for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stage")
            .field("aggregate_input_value", &self.aggregate_input_value)
            .field("aggregate_fees", &self.aggregate_fees)
            .field("number_of_transactions", &self.number_of_transactions)
            .finish()
    }
}

///
///  Indicates the type of data yielded by the generator
///
#[derive(Debug, Copy, Clone)]
pub enum DataKind {
    /// No operation should be performed (abort)
    /// Used for handling exceptions, such as rejecting
    /// to produce dust outputs during sweep transactions.
    NoOp,
    /// A "tree node" or "relay" transaction meant for multi-stage
    /// operations. This transaction combines multiple UTXOs
    /// into a single transaction to the supplied change address.
    Node,
    /// A "tree edge" transaction meant for multi-stage
    /// processing. Signifies completion of the tree level (stage).
    /// This operation will create a new tree level (stage).
    Edge,
    /// Final transaction combining the entire aggregated UTXO set
    /// into a single set of supplied outputs.
    Final,
}

impl DataKind {
    pub fn is_final(&self) -> bool {
        matches!(self, DataKind::Final)
    }
    pub fn is_stage_node(&self) -> bool {
        matches!(self, DataKind::Node)
    }
    pub fn is_stage_edge(&self) -> bool {
        matches!(self, DataKind::Edge)
    }
}

///
/// Single transaction data accumulator.  This structure is used to accumulate
/// and track all necessary transaction data and is then used to create
/// an actual transaction.
///
#[derive(Debug)]
struct Data {
    /// Transaction inputs accumulated during processing
    inputs: Vec<TransactionInput>,
    /// UTXO entries referenced by transaction inputs
    utxo_entry_references: Vec<UtxoEntryReference>,
    /// Addresses referenced by transaction inputs
    addresses: HashSet<Address>,
    /// Aggregate transaction mass
    aggregate_mass: u64,
    /// Transaction fees based on the aggregate mass
    transaction_fees: u64,
    /// Aggregate value of all inputs
    aggregate_input_value: u64,
    /// Optional change output value
    change_output_value: Option<u64>,
}

impl Data {
    fn new(calc: &MassCalculator) -> Self {
        let aggregate_mass = calc.blank_transaction_compute_mass();

        Data {
            inputs: vec![],
            utxo_entry_references: vec![],
            addresses: HashSet::default(),
            aggregate_mass,
            transaction_fees: 0,
            aggregate_input_value: 0,
            change_output_value: None,
        }
    }
}

/// Helper struct for passing around transaction value
#[derive(Debug)]
struct FinalTransaction {
    /// Total output value required for the final transaction
    value_no_fees: u64,
    /// Total output value required for the final transaction + priority fees
    value_with_priority_fee: u64,
}

/// Helper struct for obtaining properties related to
/// transaction mass calculations.
struct MassDisposition {
    /// Transaction mass derived from compute and storage mass
    transaction_mass: u64,
    /// Calculated storage mass
    storage_mass: u64,
    /// Calculated transaction fees
    transaction_fees: u64,
    /// Flag signaling that computed values require change to be absorbed to fees.
    /// This occurs when the change is dust or the change is below the fees
    /// produced by the storage mass.
    absorb_change_to_fees: bool,
}

///
///  Internal Generator settings and references
///
struct Inner {
    // Atomic abortable trigger that will cause the processing to halt with `Error::Aborted`
    abortable: Option<Abortable>,
    // Optional signer that is passed on to the [`PendingTransaction`] allowing [`PendingTransaction`] to expose signing functions for convenience.
    signer: Option<Arc<dyn SignerT>>,
    // Internal mass calculator (pre-configured with network params)
    mass_calculator: MassCalculator,
    // Current network id
    network_id: NetworkId,
    // Current network params
    network_params: &'static NetworkParams,

    // Source Utxo Context (Used for source UtxoEntry aggregation)
    source_utxo_context: Option<UtxoContext>,
    // Destination Utxo Context (Used only during transfer transactions)
    destination_utxo_context: Option<UtxoContext>,
    // Event multiplexer
    multiplexer: Option<Multiplexer<Box<Events>>>,
    // typically a number of keys required to sign the transaction
    sig_op_count: u8,
    // number of minimum signatures required to sign the transaction
    minimum_signatures: u16,
    // change address
    change_address: Address,
    // change_output: TransactionOutput,
    standard_change_output_compute_mass: u64,
    // signature mass per input
    signature_mass_per_input: u64,
    // The bounded compact-PQ path cannot produce intermediate batch transactions.
    pq_only: bool,
    // Coin control confirms every nominated outpoint, even if a prefix could fund the payment.
    required_inputs: usize,
    // fee rate
    fee_rate: Option<f64>,
    // final transaction amount and fees
    // `None` is used for sweep transactions
    final_transaction: Option<FinalTransaction>,
    // applies only to the final transaction
    final_transaction_priority_fee: Fees,
    // issued only in the final transaction
    final_transaction_outputs: Vec<TransactionOutput>,
    // pre-calculated partial harmonic for user outputs (does not include change)
    final_transaction_outputs_harmonic: u64,
    // mass of the final transaction
    final_transaction_outputs_compute_mass: u64,
    // final transaction payload
    final_transaction_payload: Vec<u8>,
    // final transaction payload mass
    final_transaction_payload_mass: u64,
    // Optional stealth change creator for pre-calculating spending keys
    stealth_change_creator: Option<DynStealthChangeCreator>,
    // Include delegation id TLV in stealth signatures
    include_delegation_id: bool,
    // execution context
    context: Mutex<Context>,
    // random fee configuration
    random_fee_settings: RandomFeeSettings,
    random_fee_offset: u64,
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inner")
            .field("network_id", &self.network_id)
            .field("network_params", &self.network_params)
            // .field("source_utxo_context", &self.source_utxo_context)
            // .field("destination_utxo_context", &self.destination_utxo_context)
            // .field("multiplexer", &self.multiplexer)
            .field("sig_op_count", &self.sig_op_count)
            .field("minimum_signatures", &self.minimum_signatures)
            .field("change_address", &self.change_address)
            .field("standard_change_output_compute_mass", &self.standard_change_output_compute_mass)
            .field("signature_mass_per_input", &self.signature_mass_per_input)
            // .field("final_transaction", &self.final_transaction)
            .field("fee_rate", &self.fee_rate)
            .field("final_transaction_priority_fee", &self.final_transaction_priority_fee)
            .field("final_transaction_outputs", &self.final_transaction_outputs)
            .field("final_transaction_outputs_harmonic", &self.final_transaction_outputs_harmonic)
            .field("final_transaction_outputs_compute_mass", &self.final_transaction_outputs_compute_mass)
            .field("final_transaction_payload", &self.final_transaction_payload)
            .field("final_transaction_payload_mass", &self.final_transaction_payload_mass)
            .field("include_delegation_id", &self.include_delegation_id)
            .field("random_fee_settings", &self.random_fee_settings)
            .field("random_fee_offset", &self.random_fee_offset)
            // .field("context", &self.context)
            .finish()
    }
}

///
/// Transaction generator
///
#[derive(Clone)]
pub struct Generator {
    inner: Arc<Inner>,
}

impl Generator {
    /// Create a new [`Generator`] instance using [`GeneratorSettings`].
    pub fn try_new(settings: GeneratorSettings, signer: Option<Arc<dyn SignerT>>, abortable: Option<&Abortable>) -> Result<Self> {
        Self::try_new_with_required_inputs(settings, signer, abortable, 0)
    }

    pub(crate) fn try_new_with_required_inputs(
        settings: GeneratorSettings,
        signer: Option<Arc<dyn SignerT>>,
        abortable: Option<&Abortable>,
        required_inputs: usize,
    ) -> Result<Self> {
        let GeneratorSettings {
            network_id,
            multiplexer,
            utxo_iterator,
            source_utxo_context: utxo_context,
            priority_utxo_entries,
            sig_op_count,
            minimum_signatures,
            change_address,
            fee_rate,
            final_transaction_priority_fee,
            final_transaction_destination,
            final_transaction_outputs: final_transaction_outputs_override,
            final_transaction_payload,
            destination_utxo_context,
            stealth_change_creator,
            random_fee_settings,
            include_delegation_id,
        } = settings;

        let network_type = NetworkType::from(network_id);
        let network_params = NetworkParams::from(network_id);
        let pq_only = change_address.version == Version::PubKeyMLDSAHash;
        let pq_profile = if pq_only {
            Some(
                kaspa_consensus_core::config::params::PqProfile::from_network_id(network_id)
                    .ok_or_else(|| Error::Custom("unsupported PQ payment generator network".into()))?,
            )
        } else {
            None
        };
        if pq_only
            && (pq_profile.is_none_or(|profile| change_address.prefix != profile.prefix())
                || sig_op_count != 1
                || minimum_signatures != 1
                || include_delegation_id
                || random_fee_settings.is_active()
                || matches!(
                    final_transaction_priority_fee,
                    Fees::SenderPays(value) | Fees::ReceiverPays(value) if value > MAX_SOMPI
                )
                || fee_rate.is_some_and(|rate| {
                    !rate.is_finite() || rate < 0.0 || rate > MAX_SOMPI as f64 / MAXIMUM_STANDARD_TRANSACTION_MASS as f64
                }))
        {
            return Err(Error::Custom("unsupported PQ payment generator settings".into()));
        }
        let mass_calculator = MassCalculator::new(&pq_profile.map(|profile| profile.params()).unwrap_or_else(|| network_id.into()));

        let (final_transaction_outputs, final_transaction_amount) = if let Some(outputs) = final_transaction_outputs_override {
            // sanity checks
            if final_transaction_priority_fee.is_none() {
                return Err(Error::GeneratorNoFeesForFinalTransaction);
            }

            for output in outputs.iter() {
                if output.value == 0 {
                    return Err(Error::GeneratorPaymentOutputZeroAmount);
                }
            }

            let amount = outputs
                .iter()
                .try_fold(0u64, |sum, output| sum.checked_add(output.value))
                .ok_or_else(|| Error::Custom("payment output amount overflow".into()))?;
            (outputs, Some(amount))
        } else {
            match final_transaction_destination {
                PaymentDestination::Change => {
                    if !final_transaction_priority_fee.is_none() {
                        return Err(Error::GeneratorFeesInSweepTransaction);
                    }

                    (vec![], None)
                }
                PaymentDestination::PaymentOutputs(outputs) => {
                    // sanity checks
                    if final_transaction_priority_fee.is_none() {
                        return Err(Error::GeneratorNoFeesForFinalTransaction);
                    }

                    for output in outputs.iter() {
                        validate_payment_output_network(&output.address, network_type, &change_address)?;
                        if output.amount == 0 {
                            return Err(Error::GeneratorPaymentOutputZeroAmount);
                        }
                    }

                    // Convert payment outputs to transaction outputs
                    // Stealth addresses require special handling with ephemeral key generation
                    let mut tx_outputs = Vec::with_capacity(outputs.outputs.len());
                    for output in outputs.outputs.iter() {
                        let script = if output.address.version == Version::Stealth {
                            // For stealth addresses, extract StealthAddress from payload
                            // and generate ephemeral output with random ephemeral key
                            let stealth_addr = StealthAddress::try_from_slice(&output.address.payload)
                                .map_err(|_| Error::Custom("Invalid stealth address payload".to_string()))?;
                            let ephemeral_output = kaspa_stealth::try_create_stealth_output(&stealth_addr)
                                .map_err(|e| Error::Custom(format!("Failed to create stealth output: {}", e)))?;
                            pay_to_stealth(&ephemeral_output)
                        } else {
                            pay_to_address_script(&output.address).map_err(|e| Error::Custom(e.to_string()))?
                        };
                        tx_outputs.push(TransactionOutput::new(output.amount, script));
                    }

                    let amount = outputs
                        .outputs
                        .iter()
                        .try_fold(0u64, |sum, output| sum.checked_add(output.amount))
                        .ok_or_else(|| Error::Custom("payment output amount overflow".into()))?;
                    (tx_outputs, Some(amount))
                }
            }
        };

        if final_transaction_outputs
            .iter()
            .any(|output| (ScriptClass::from_script(&output.script_public_key) == ScriptClass::PubKeyMLDSAHash) != pq_only)
            || (pq_only
                && (final_transaction_amount.is_some_and(|amount| amount > MAX_SOMPI)
                    || final_transaction_outputs.len() > PQ_PAYMENT_MAX_OUTPUTS))
        {
            return Err(Error::Custom("PQ payment/change outputs must use the same supported compact class".into()));
        }

        if pq_only && final_transaction_outputs.iter().any(|output| mass_calculator.is_pq_dust(output)) {
            return Err(Error::Custom("PQ payment output is below the profile dust threshold".into()));
        }
        let (final_transaction_priority_fee, random_fee_offset) =
            Self::randomize_priority_fee(&random_fee_settings, final_transaction_priority_fee)?;

        if final_transaction_outputs.is_empty() && matches!(final_transaction_priority_fee, Fees::ReceiverPays(_)) {
            return Err(Error::GeneratorIncludeFeesRequiresOneOutput);
        }

        // sanity check - allow StealthTestnet prefix for all test networks (testnet, simnet, devnet)
        let change_network = NetworkType::try_from(change_address.prefix)?;
        let is_stealth_on_test_network = change_address.prefix.is_stealth()
            && matches!(network_type, NetworkType::Testnet | NetworkType::Simnet | NetworkType::Devnet)
            && matches!(change_network, NetworkType::Testnet);
        if change_network != network_type && !is_stealth_on_test_network {
            return Err(Error::GeneratorChangeAddressNetworkTypeMismatch);
        }

        if change_address.version == Version::Stealth && stealth_change_creator.is_none() {
            return Err(Error::StealthChangeCreatorRequired);
        }

        // Calculate change output mass - special handling for Stealth addresses
        // which have a 66-byte script (not compatible with pay_to_address_script)
        let standard_change_output_mass = if change_address.version == kaspa_addresses::Version::Stealth {
            // Stealth output: [33B R][1B tag][32B P_dest] = 66 bytes
            use kaspa_consensus_core::tx::{ScriptPublicKey, ScriptVec};
            use kaspa_stealth::STEALTH_SCRIPT_VERSION;
            let dummy_script = ScriptPublicKey::new(STEALTH_SCRIPT_VERSION, ScriptVec::from_slice(&[0u8; 66]));
            mass_calculator.calc_compute_mass_for_client_transaction_output(&TransactionOutput::new(0, dummy_script))
        } else {
            mass_calculator.calc_compute_mass_for_client_transaction_output(&TransactionOutput::new(
                0,
                pay_to_address_script(&change_address).map_err(|e| Error::Custom(e.to_string()))?,
            ))
        };
        let signature_mass_per_input = if pq_only {
            mass_calculator.calc_compute_mass_for_pq_signature()?
        } else {
            mass_calculator.calc_compute_mass_for_signature(minimum_signatures)
        };
        let final_transaction_outputs_compute_mass =
            mass_calculator.calc_compute_mass_for_client_transaction_outputs(&final_transaction_outputs);
        let final_transaction_payload = final_transaction_payload.unwrap_or_default();
        let final_transaction_payload_mass = mass_calculator.calc_compute_mass_for_payload(final_transaction_payload.len());
        let final_transaction_outputs_harmonic =
            mass_calculator.calc_storage_mass_output_harmonic(&final_transaction_outputs).ok_or(Error::MassCalculationError)?;

        // reject transactions where the payload and outputs are more than 2/3rds of the maximum tx mass
        let final_transaction = final_transaction_amount
            .map(|amount| {
                let value_with_priority_fee = amount
                    .checked_add(final_transaction_priority_fee.additional())
                    .ok_or_else(|| Error::Custom("payment amount plus priority fee overflow".into()))?;
                Ok::<_, Error>(FinalTransaction { value_no_fees: amount, value_with_priority_fee })
            })
            .transpose()?;

        let mass_sanity_check = standard_change_output_mass + final_transaction_outputs_compute_mass + final_transaction_payload_mass;
        if mass_sanity_check > MAXIMUM_STANDARD_TRANSACTION_MASS / 5 * 4 {
            return Err(Error::GeneratorTransactionOutputsAreTooHeavy { mass: mass_sanity_check, kind: "compute mass" });
        }

        let priority_utxo_entry_filter = priority_utxo_entries.as_ref().map(|entries| entries.iter().cloned().collect());
        // remap to VecDeque as this list gets drained
        let priority_utxo_entries = priority_utxo_entries.map(|entries| entries.into_iter().collect::<VecDeque<_>>());

        let context = Mutex::new(Context {
            utxo_source_iterator: utxo_iterator,
            priority_utxo_entries,
            priority_utxo_entry_filter,
            number_of_stages: 0,
            number_of_transactions: 0,
            aggregated_utxos: 0,
            aggregate_fees: 0,
            aggregate_mass: 0,
            stage: Some(Box::default()),
            utxo_stash: VecDeque::default(),
            final_transaction_id: None,
            is_done: false,
        });

        let inner = Inner {
            network_id,
            network_params,
            multiplexer,
            context,
            signer,
            abortable: abortable.cloned(),
            mass_calculator,
            source_utxo_context: utxo_context,
            sig_op_count,
            minimum_signatures,
            change_address,
            standard_change_output_compute_mass: standard_change_output_mass,
            signature_mass_per_input,
            pq_only,
            required_inputs,
            fee_rate,
            final_transaction,
            final_transaction_priority_fee,
            final_transaction_outputs,
            final_transaction_outputs_harmonic,
            final_transaction_outputs_compute_mass,
            final_transaction_payload,
            final_transaction_payload_mass,
            stealth_change_creator,
            include_delegation_id,
            destination_utxo_context,
            random_fee_settings,
            random_fee_offset,
        };

        Ok(Self { inner: Arc::new(inner) })
    }

    /// Returns the current [`NetworkType`]
    #[inline(always)]
    pub fn network_type(&self) -> NetworkType {
        self.inner.network_id.into()
    }

    /// Returns the current [`NetworkId`]
    #[inline(always)]
    pub fn network_id(&self) -> NetworkId {
        self.inner.network_id
    }

    /// Returns current [`NetworkParams`]
    #[inline(always)]
    pub fn network_params(&self) -> &NetworkParams {
        self.inner.network_params
    }

    /// Returns owned mass calculator instance (bound to [`NetworkParams`] of the [`Generator`])
    #[inline(always)]
    pub fn mass_calculator(&self) -> &MassCalculator {
        &self.inner.mass_calculator
    }

    #[inline(always)]
    pub fn sig_op_count(&self) -> u8 {
        self.inner.sig_op_count
    }

    /// The underlying [`UtxoContext`] (if available).
    #[inline(always)]
    pub fn source_utxo_context(&self) -> &Option<UtxoContext> {
        &self.inner.source_utxo_context
    }

    /// Signifies that the transaction is a transfer between accounts
    #[inline(always)]
    pub fn destination_utxo_context(&self) -> &Option<UtxoContext> {
        &self.inner.destination_utxo_context
    }

    #[inline(always)]
    pub fn include_delegation_id(&self) -> bool {
        self.inner.include_delegation_id
    }

    /// Core [`Multiplexer<Events>`] (if available)
    #[inline(always)]
    pub fn multiplexer(&self) -> &Option<Multiplexer<Box<Events>>> {
        &self.inner.multiplexer
    }

    /// Mutable context used by the generator to track state
    #[inline(always)]
    fn context(&self) -> MutexGuard<'_, Context> {
        self.inner.context.lock().unwrap()
    }

    /// Returns the underlying instance of the [Signer](SignerT)
    #[inline(always)]
    pub(crate) fn signer(&self) -> &Option<Arc<dyn SignerT>> {
        &self.inner.signer
    }

    /// The total amount of fees in SOMPI consumed during the transaction generation process.
    #[inline(always)]
    pub fn aggregate_fees(&self) -> u64 {
        self.context().aggregate_fees
    }

    /// The total number of UTXOs consumed during the transaction generation process.
    #[inline(always)]
    pub fn aggregate_utxos(&self) -> usize {
        self.context().aggregated_utxos
    }

    /// The final transaction amount (if available).
    #[inline(always)]
    pub fn final_transaction_value_no_fees(&self) -> Option<u64> {
        self.inner.final_transaction.as_ref().map(|final_transaction| final_transaction.value_no_fees)
    }

    /// Returns the final transaction id if the generator has finished successfully.
    #[inline(always)]
    pub fn final_transaction_id(&self) -> Option<TransactionId> {
        self.context().final_transaction_id
    }

    /// Returns an async Stream causes the [Generator] to produce
    /// transaction for each stream item request. NOTE: transactions
    /// are generated only when each stream item is polled.
    #[inline(always)]
    pub fn stream(&self) -> impl Stream<Item = Result<PendingTransaction>> + 'static {
        Box::pin(PendingTransactionStream::new(self))
    }

    /// Returns an iterator that causes the [Generator] to produce
    /// transaction for each iterator poll request. NOTE: transactions
    /// are generated only when the returned iterator is iterated.
    #[inline(always)]
    pub fn iter(&self) -> impl Iterator<Item = Result<PendingTransaction>> {
        PendingTransactionIterator::new(self)
    }

    /// Get next UTXO entry. This function obtains UTXO in the following order:
    /// 1. From the UTXO stash (used to store UTxOs that were consumed during previous transaction generation but were rejected due to various conditions, such as mass overflow)
    /// 2. From the current stage
    /// 3. From priority UTXO entries
    /// 4. From the UTXO source iterator (while filtering against priority UTXO entries)
    fn get_utxo_entry(&self, context: &mut Context, stage: &mut Stage) -> Option<UtxoEntryReference> {
        context
            .utxo_stash
            .pop_front()
            .or_else(|| stage.utxo_iterator.as_mut().and_then(|utxo_stage_iterator| utxo_stage_iterator.next()))
            .or_else(|| context.priority_utxo_entries.as_mut().and_then(|entries| entries.pop_front()))
            .or_else(|| {
                loop {
                    let utxo_entry = context.utxo_source_iterator.next()?;

                    if let Some(filter) = context.priority_utxo_entry_filter.as_ref()
                        && filter.contains(&utxo_entry)
                    {
                        // skip the entry from the iterator intake
                        // if it has been supplied as a priority entry
                        continue;
                    }

                    break Some(utxo_entry);
                }
            })
    }

    /// Adds a [`UtxoEntryReference`] to the UTXO stash. UTXO stash
    /// is the first source of UTXO entries.
    pub fn stash(&self, into_iter: impl IntoIterator<Item = UtxoEntryReference>) {
        self.context().utxo_stash.extend(into_iter);
    }

    /// Calculate relay transaction mass for the current transaction `data`
    #[inline(always)]
    fn calc_relay_transaction_mass(&self, data: &Data) -> u64 {
        data.aggregate_mass + self.inner.standard_change_output_compute_mass
    }

    /// Calculate relay transaction fees for the current transaction `data`
    #[inline(always)]
    fn calc_relay_transaction_compute_fees(&self, data: &Data) -> u64 {
        let mass = self.calc_relay_transaction_mass(data);
        self.inner.mass_calculator.calc_minimum_transaction_fee_from_mass(mass).max(self.calc_fee_rate(mass))
    }

    fn calc_fees_from_mass(&self, mass: u64) -> u64 {
        self.inner.mass_calculator.calc_minimum_transaction_fee_from_mass(mass).max(self.calc_fee_rate(mass))
    }

    fn randomize_priority_fee(random_fee_settings: &RandomFeeSettings, priority_fee: Fees) -> Result<(Fees, u64)> {
        if !random_fee_settings.is_active() {
            return Ok((priority_fee, 0));
        }

        if priority_fee.is_none() {
            return Err(Error::InvalidArgument("Fee randomization requires a priority fee".to_string()));
        }

        let (min, max) = random_fee_settings
            .range()
            .ok_or_else(|| Error::InvalidArgument("Fee randomization is active but range is missing".to_string()))?;

        let offset = if min == max { min } else { OsRng.gen_range(min..=max) };

        let randomized_fee = match priority_fee {
            Fees::SenderPays(value) => Fees::SenderPays(
                value
                    .checked_add(offset)
                    .ok_or_else(|| Error::InvalidArgument("Randomized sender priority fee overflows u64".to_string()))?,
            ),
            Fees::ReceiverPays(value) => Fees::ReceiverPays(
                value
                    .checked_add(offset)
                    .ok_or_else(|| Error::InvalidArgument("Randomized receiver priority fee overflows u64".to_string()))?,
            ),
            Fees::None => Fees::None,
        };

        Ok((randomized_fee, offset))
    }

    /// Main UTXO entry processing loop. This function sources UTXOs from [`Generator::get_utxo_entry()`] and
    /// accumulates consumed UTXO entry data within the [`Context`], [`Stage`] and [`Data`] structures.
    ///
    /// The general processing pattern can be described as follows:
    ///
    /**
    loop {
       1. Obtain UTXO entry from [`Generator::get_utxo_entry()`]
       2. Check if UTXO entries have been depleted, if so, handle sweep processing.
       3. Create a new Input for the transaction from the UTXO entry.
       4. Check if the transaction mass threshold has been reached, if so, yield the transaction.
       5. Register input with the [`Data`] structures.
       6. Check if the final transaction amount has been reached, if so, yield the transaction.

    }
    */
    fn generate_transaction_data(&self, context: &mut Context, stage: &mut Stage) -> Result<(DataKind, Data)> {
        let calc = &self.inner.mass_calculator;
        let mut data = Data::new(calc);

        loop {
            if let Some(abortable) = self.inner.abortable.as_ref() {
                abortable.check()?;
            }

            let utxo_entry_reference = if let Some(utxo_entry_reference) = self.get_utxo_entry(context, stage) {
                utxo_entry_reference
            } else {
                // UTXO sources are depleted
                if let Some(final_transaction) = &self.inner.final_transaction {
                    // reject transaction
                    return Err(Error::InsufficientFunds {
                        additional_needed: final_transaction.value_with_priority_fee.saturating_sub(stage.aggregate_input_value),
                        origin: "accumulator",
                    });
                } else {
                    // finish sweep processing
                    return self.finish_relay_stage_processing(context, stage, data);
                }
            };

            if self.inner.pq_only {
                let limit = kaspa_consensus_core::mass::pq_standard_max_inputs(calc.pq_suite()?);
                if data.inputs.len() >= limit {
                    return Err(Error::Custom(format!(
                        "fragmented balance: one standard PQ payment spends at most {limit} inputs; automatic splitting is unsupported"
                    )));
                }
                if ScriptClass::from_script(&utxo_entry_reference.utxo.script_public_key) != ScriptClass::PubKeyMLDSAHash
                    || utxo_entry_reference.amount() == 0
                    || data.aggregate_input_value.checked_add(utxo_entry_reference.amount()).is_none_or(|amount| amount > MAX_SOMPI)
                {
                    return Err(Error::Custom("invalid compact PQ payment input".into()));
                }
            }

            if let Some(node) = self.aggregate_utxo(context, calc, stage, &mut data, utxo_entry_reference) {
                if self.inner.pq_only {
                    return Err(Error::GeneratorTransactionIsTooHeavy);
                }
                return Ok((node, data));
            }

            if data.inputs.len() < self.inner.required_inputs {
                continue;
            }
            if let Some(final_transaction) = &self.inner.final_transaction {
                // try finish a stage or produce a final transaction with target value
                // use basic condition checks to avoid unnecessary processing
                if (data.aggregate_mass > TRANSACTION_MASS_BOUNDARY_FOR_STAGE_INPUT_ACCUMULATION
                    || (self.inner.final_transaction_priority_fee.sender_pays()
                        && stage.aggregate_input_value >= final_transaction.value_with_priority_fee)
                    || (self.inner.final_transaction_priority_fee.receiver_pays()
                        && stage.aggregate_input_value >= final_transaction.value_no_fees.saturating_sub(context.aggregate_fees)))
                    && let Some(kind) = self.try_finish_standard_stage_processing(context, stage, &mut data, final_transaction)?
                {
                    return Ok((kind, data));
                }
            }
        }
    }

    /// Test if the current state has additional UTXOs. Use with caution as this
    /// function polls the iterator and relocates UTXO into UTXO stash.
    fn has_utxo_entries(&self, context: &mut Context, stage: &mut Stage) -> bool {
        if let Some(utxo_entry_reference) = self.get_utxo_entry(context, stage) {
            context.utxo_stash.push_back(utxo_entry_reference);
            true
        } else {
            false
        }
    }

    /// Add a single input (UTXO) to the transaction accumulator.
    fn aggregate_utxo(
        &self,
        context: &mut Context,
        calc: &MassCalculator,
        stage: &mut Stage,
        data: &mut Data,
        utxo_entry_reference: UtxoEntryReference,
    ) -> Option<DataKind> {
        let UtxoEntryReference { utxo } = &utxo_entry_reference;

        let input = TransactionInput::new(utxo.outpoint.clone().into(), vec![], 0, self.inner.sig_op_count);
        let input_amount = utxo.amount();
        let input_compute_mass = calc.calc_compute_mass_for_client_transaction_input(&input) + self.inner.signature_mass_per_input;

        // NOTE: relay transactions have no storage mass
        // mass threshold reached, yield transaction
        if data.aggregate_mass
            + input_compute_mass
            + self.inner.standard_change_output_compute_mass
            + self.inner.network_params.additional_compound_transaction_mass()
            > MAXIMUM_STANDARD_TRANSACTION_MASS
        {
            // note, we've used input for mass boundary calc and now abandon it
            // while preserving the UTXO entry reference to be used in the next iteration

            context.utxo_stash.push_back(utxo_entry_reference);
            data.aggregate_mass +=
                self.inner.standard_change_output_compute_mass + self.inner.network_params.additional_compound_transaction_mass();
            data.transaction_fees = self.calc_relay_transaction_compute_fees(data);
            stage.aggregate_fees += data.transaction_fees;
            context.aggregate_fees += data.transaction_fees;
            Some(DataKind::Node)
        } else {
            context.aggregated_utxos += 1;
            stage.aggregate_input_value += input_amount;
            data.aggregate_input_value += input_amount;
            data.aggregate_mass += input_compute_mass;
            data.utxo_entry_references.push(utxo_entry_reference.clone());
            data.inputs.push(input);
            utxo.address.as_ref().map(|address| data.addresses.insert(address.clone()));
            None
        }
    }

    /// Check current state and either 1) initiate a new stage or 2) finish stage accumulation processing
    fn finish_relay_stage_processing(&self, context: &mut Context, stage: &mut Stage, mut data: Data) -> Result<(DataKind, Data)> {
        data.transaction_fees = if self.inner.pq_only && stage.number_of_transactions == 0 {
            // This is the final sweep, which carries the payload. Intermediate
            // relay transactions still use their existing payload-free price.
            self.calc_fees_from_mass(self.calc_relay_transaction_mass(&data) + self.inner.final_transaction_payload_mass)
        } else {
            self.calc_relay_transaction_compute_fees(&data)
        };
        stage.aggregate_fees += data.transaction_fees;
        context.aggregate_fees += data.transaction_fees;

        if context.aggregated_utxos < if self.inner.pq_only { 1 } else { 2 } {
            Ok((DataKind::NoOp, data))
        } else if stage.number_of_transactions > 0 {
            data.aggregate_mass += self.inner.standard_change_output_compute_mass;
            // context.aggregate_mass += data.aggregate_mass;
            Ok((DataKind::Edge, data))
        } else if data.aggregate_input_value < data.transaction_fees {
            Err(Error::InsufficientFunds { additional_needed: data.transaction_fees - data.aggregate_input_value, origin: "relay" })
        } else {
            let change_output_value = data.aggregate_input_value - data.transaction_fees;

            if self.is_change_dust(change_output_value) {
                if self.inner.pq_only && self.inner.mass_calculator.pq_suite()? == kaspa_addresses::PaymentSuite::Mldsa87 {
                    return Err(Error::Custom("send-all would produce a dust output after fees".into()));
                }
                Ok((DataKind::NoOp, data))
            } else {
                data.aggregate_mass += self.inner.standard_change_output_compute_mass;
                data.change_output_value = Some(change_output_value);
                Ok((DataKind::Final, data))
            }
        }
    }

    /// Calculate storage mass using inputs from `Data`
    /// and `output_harmonics` supplied by the user
    fn calc_storage_mass(&self, data: &Data, output_harmonics: u64) -> u64 {
        let calc = &self.inner.mass_calculator;
        calc.calc_storage_mass(output_harmonics, data.aggregate_input_value, data.inputs.len() as u64)
    }

    fn calc_fee_rate(&self, mass: u64) -> u64 {
        self.inner.fee_rate.map(|fee_rate| (fee_rate * mass as f64) as u64).unwrap_or(0)
    }

    fn is_change_dust(&self, value: u64) -> bool {
        if self.inner.pq_only {
            // Construction was checked when the generator accepted its settings.
            match pay_to_address_script(&self.inner.change_address) {
                Ok(script) => self.inner.mass_calculator.is_pq_dust(&TransactionOutput::new(value, script)),
                Err(_) => true,
            }
        } else {
            self.inner.mass_calculator.is_dust(value)
        }
    }

    /// Check if the current state has sufficient funds for the final transaction,
    /// initiate new stage if necessary, or finish stage processing creating the
    /// final transaction.
    fn try_finish_standard_stage_processing(
        &self,
        context: &mut Context,
        stage: &mut Stage,
        data: &mut Data,
        final_transaction: &FinalTransaction,
    ) -> Result<Option<DataKind>> {
        let calc = &self.inner.mass_calculator;

        // calculate storage mass
        let MassDisposition { transaction_mass, storage_mass, transaction_fees, absorb_change_to_fees } =
            self.calculate_mass(stage, data, final_transaction.value_with_priority_fee)?;

        let total_stage_value_needed = if self.inner.final_transaction_priority_fee.sender_pays() {
            final_transaction.value_with_priority_fee + stage.aggregate_fees + transaction_fees
        } else {
            final_transaction.value_with_priority_fee
        };

        let reject = match self.inner.final_transaction_priority_fee {
            Fees::SenderPays(_) => stage.aggregate_input_value < total_stage_value_needed,
            Fees::ReceiverPays(_) => stage.aggregate_input_value + context.aggregate_fees < total_stage_value_needed,
            Fees::None => unreachable!("Fees::None can not occur for final transaction"),
        };

        if reject {
            // need more value, reject finalization (try adding more inputs)
            Ok(None)
        } else if transaction_mass > MAXIMUM_STANDARD_TRANSACTION_MASS || stage.number_of_transactions > 0 {
            self.generate_edge_transaction(context, stage, data)
        } else {
            // ---
            // attempt to aggregate additional UTXOs in an effort to have more inputs and lower storage mass
            // TODO - discuss:
            // this is of questionable value as this can result in both positive and negative impact,
            // also doing this can result in reduction of the wallet UTXO set, which later results
            // in additional fees for the user.
            if !self.inner.pq_only
                && storage_mass > 0
                && data.inputs.len() < self.inner.final_transaction_outputs.len() * 2
                && transaction_mass < TRANSACTION_MASS_BOUNDARY_FOR_ADDITIONAL_INPUT_ACCUMULATION
            {
                // fetch UTXO from the iterator and if exists, make it available on the next iteration via utxo_stash.
                if self.has_utxo_entries(context, stage) {
                    return Ok(None);
                }
            }
            // ---

            let (mut transaction_fees, change_output_value) = match self.inner.final_transaction_priority_fee {
                Fees::SenderPays(priority_fees) => {
                    let transaction_fees = transaction_fees + priority_fees;
                    let change_output_value = data.aggregate_input_value - final_transaction.value_no_fees - transaction_fees;
                    (transaction_fees, change_output_value)
                }
                // TODO - currently unreachable at the API level
                Fees::ReceiverPays(priority_fees) => {
                    let transaction_fees = transaction_fees + priority_fees;
                    let change_output_value = data.aggregate_input_value.saturating_sub(final_transaction.value_no_fees);
                    (transaction_fees, change_output_value)
                }
                Fees::None => unreachable!("Fees::None is not allowed for final transactions"),
            };

            if self.inner.pq_only && self.inner.fee_rate.is_some() {
                let mut outputs = self.inner.final_transaction_outputs.clone();
                if self.inner.final_transaction_priority_fee.receiver_pays() {
                    let output = outputs.first_mut().ok_or_else(|| Error::Custom("missing PQ payment output".into()))?;
                    // The recipient pays the fee before any sender change is absorbed.
                    output.value = output.value.checked_sub(transaction_fees).ok_or(Error::InsufficientFunds {
                        additional_needed: transaction_fees.saturating_sub(output.value),
                        origin: "pq-fee-rate",
                    })?;
                }
                let mut change_index = None;
                if !absorb_change_to_fees && change_output_value > 0 {
                    change_index = Some(outputs.len());
                    outputs.push(TransactionOutput::new(
                        change_output_value,
                        pay_to_address_script(&self.inner.change_address).map_err(|e| Error::Custom(e.to_string()))?,
                    ));
                }
                let mut candidate = Transaction::new(
                    0,
                    data.inputs.clone(),
                    outputs,
                    0,
                    SUBNETWORK_ID_NATIVE,
                    0,
                    self.inner.final_transaction_payload.clone(),
                );
                let assessment = calc.estimate_pq_transaction(&candidate, &data.utxo_entry_references)?;
                let assessment = match self.adjust_pq_fee(&mut candidate, &data.utxo_entry_references, &mut change_index, assessment) {
                    Ok(assessment) => assessment,
                    Err(Error::InsufficientFunds { .. }) if self.inner.final_transaction_priority_fee.sender_pays() => {
                        // Preserve the accumulator so another real input can fund the exact fee.
                        return Ok(None);
                    }
                    Err(err) => return Err(err),
                };
                data.aggregate_mass = assessment.overall_mass();
                data.transaction_fees = assessment.fee;
                data.change_output_value = change_index.map(|index| candidate.outputs[index].value);
                stage.aggregate_fees += assessment.fee;
                context.aggregate_fees += assessment.fee;
                return Ok(Some(DataKind::Final));
            }

            // checks output dust threshold in network params
            // if is_dust(&self.inner.network_params, change_output_value) {
            if absorb_change_to_fees || change_output_value == 0 {
                transaction_fees += change_output_value;

                // as we might absorb an input as a part of the receiver
                // pays fee reduction, we should update the mass to make
                // sure internal metrics and unit tests check out.
                let compute_mass = data.aggregate_mass
                    + self.inner.final_transaction_outputs_compute_mass
                    + self.inner.final_transaction_payload_mass;
                let storage_mass = self.calc_storage_mass(data, self.inner.final_transaction_outputs_harmonic);

                data.aggregate_mass = calc.combine_mass(compute_mass, storage_mass);

                data.transaction_fees = transaction_fees;
                stage.aggregate_fees += transaction_fees;
                context.aggregate_fees += transaction_fees;

                Ok(Some(DataKind::Final))
            } else {
                data.aggregate_mass = transaction_mass;
                data.transaction_fees = transaction_fees;
                stage.aggregate_fees += transaction_fees;
                context.aggregate_fees += transaction_fees;
                data.change_output_value = Some(change_output_value);

                Ok(Some(DataKind::Final))
            }
        }
    }

    fn adjust_pq_fee(
        &self,
        tx: &mut Transaction,
        utxos: &[UtxoEntryReference],
        change_index: &mut Option<usize>,
        mut assessment: PqResourceAssessment,
    ) -> Result<PqResourceAssessment> {
        let Some(rate) = self.inner.fee_rate else { return Ok(assessment) };
        let priority = match self.inner.final_transaction_priority_fee {
            Fees::SenderPays(value) | Fees::ReceiverPays(value) => value,
            Fees::None => 0,
        };
        let required_fee = |assessment: &PqResourceAssessment| {
            ((rate * assessment.overall_mass() as f64).ceil() as u64)
                .max(assessment.minimum_relay_fee)
                .checked_add(priority)
                .filter(|fee| *fee <= MAX_SOMPI)
                .ok_or_else(|| Error::Custom("PQ fee rate exceeds monetary bounds".into()))
        };
        // Reducing an output changes storage mass. Reassess the actual shape,
        // with a fixed bound and no underpriced result on nonconvergence.
        for _ in 0..16 {
            let required = required_fee(&assessment)?;
            let extra = required.saturating_sub(assessment.fee);
            if extra == 0 {
                // A candidate sender confirms the recipient amount plus the requested rate.
                // Never quietly turn dust or uneconomic change into an additional fee.
                if assessment.fee > required
                    && change_index.is_none()
                    && self.inner.final_transaction_priority_fee.sender_pays()
                    && self.inner.mass_calculator.pq_suite()? == kaspa_addresses::PaymentSuite::Mldsa87
                {
                    return Err(Error::Custom("PQ change is dust or too small to cover its storage cost".into()));
                }
                return Ok(assessment);
            }
            let payer = if self.inner.final_transaction_priority_fee.receiver_pays() {
                0
            } else {
                (*change_index).ok_or(Error::InsufficientFunds { additional_needed: extra, origin: "pq-fee-rate" })?
            };
            let output = &mut tx.outputs[payer];
            output.value = output
                .value
                .checked_sub(extra)
                .ok_or(Error::InsufficientFunds { additional_needed: extra.saturating_sub(output.value), origin: "pq-fee-rate" })?;
            if *change_index == Some(payer) && self.inner.mass_calculator.is_pq_dust(output) && tx.outputs.len() > 1 {
                tx.outputs.remove(payer);
                *change_index = None;
            }
            assessment = self.inner.mass_calculator.estimate_pq_transaction(tx, utxos)?;
        }
        if assessment.fee < required_fee(&assessment)? {
            return Err(Error::Custom("PQ fee rate cannot be satisfied within bounded finalization".into()));
        }
        Ok(assessment)
    }

    fn calculate_mass(&self, stage: &Stage, data: &Data, transaction_target_value: u64) -> Result<MassDisposition> {
        let calc = &self.inner.mass_calculator;

        let mut absorb_change_to_fees = false;

        let compute_mass_with_change = data.aggregate_mass
            + self.inner.standard_change_output_compute_mass
            + self.inner.final_transaction_outputs_compute_mass
            + self.inner.final_transaction_payload_mass;

        let storage_mass = if stage.number_of_transactions > 0 {
            // calculate for edge transaction boundaries
            // we know that stage.number_of_transactions > 0 will trigger stage generation
            let edge_compute_mass = data.aggregate_mass + self.inner.standard_change_output_compute_mass; //self.inner.final_transaction_outputs_compute_mass + self.inner.final_transaction_payload_mass;
            let edge_fees = self.calc_fees_from_mass(edge_compute_mass);
            let edge_output_value = data.aggregate_input_value.saturating_sub(edge_fees);
            if edge_output_value != 0 {
                let edge_output_harmonic = calc.calc_storage_mass_output_harmonic_single(edge_output_value);
                self.calc_storage_mass(data, edge_output_harmonic)
            } else {
                0
            }
        } else if data.aggregate_input_value <= transaction_target_value {
            // calculate for final transaction boundaries
            self.calc_storage_mass(data, self.inner.final_transaction_outputs_harmonic)
        } else {
            // calculate for final transaction boundaries
            let change_value = data.aggregate_input_value - transaction_target_value;

            if self.is_change_dust(change_value) {
                absorb_change_to_fees = true;
                self.calc_storage_mass(data, self.inner.final_transaction_outputs_harmonic)
            } else {
                let output_harmonic_with_change =
                    calc.calc_storage_mass_output_harmonic_single(change_value) + self.inner.final_transaction_outputs_harmonic;
                let storage_mass_with_change = self.calc_storage_mass(data, output_harmonic_with_change);

                // TODO - review and potentially simplify:
                // this profiles the storage mass with change and without change
                // and decides which one to use based on the fees
                if storage_mass_with_change == 0 || (storage_mass_with_change < compute_mass_with_change) {
                    0
                } else {
                    let storage_mass_no_change = self.calc_storage_mass(data, self.inner.final_transaction_outputs_harmonic);
                    if storage_mass_with_change < storage_mass_no_change {
                        storage_mass_with_change
                    } else {
                        let fees_with_change = calc.calc_fee_for_mass(storage_mass_with_change);
                        let fees_no_change = calc.calc_fee_for_mass(storage_mass_no_change);
                        let difference = fees_with_change.saturating_sub(fees_no_change);

                        if difference > change_value {
                            absorb_change_to_fees = true;
                            storage_mass_no_change
                        } else {
                            storage_mass_with_change
                        }
                    }
                }
            }
        };

        if storage_mass > MAXIMUM_STANDARD_TRANSACTION_MASS {
            Err(Error::StorageMassExceedsMaximumTransactionMass { storage_mass })
        } else {
            let transaction_mass = calc.combine_mass(compute_mass_with_change, storage_mass);
            let transaction_fees = self.calc_fees_from_mass(transaction_mass); //calc.calc_minimum_transaction_fee_from_mass(transaction_mass) + self.calc_fee_rate(transaction_mass);

            Ok(MassDisposition { transaction_mass, transaction_fees, storage_mass, absorb_change_to_fees })
        }
    }

    /// Generate an `Edge` transaction. This function is called when the transaction
    /// processing has aggregated sufficient inputs to match requested outputs.
    fn generate_edge_transaction(&self, context: &mut Context, stage: &mut Stage, data: &mut Data) -> Result<Option<DataKind>> {
        if self.inner.pq_only {
            return Err(Error::Custom("automatic PQ payment splitting is unsupported".into()));
        }
        // Stealth change addresses cannot be used for batch transactions because:
        // 1. Each batch output requires a unique ephemeral key (R)
        // 2. The spending key must be saved for later signing
        // 3. Batch outputs are consumed in subsequent transactions within the same batch
        // 4. We cannot sign the next batch transaction without the spending key
        if self.inner.change_address.version == kaspa_addresses::Version::Stealth {
            return Err(Error::StealthChangeBatchNotSupported);
        }

        let calc = &self.inner.mass_calculator;

        let compute_mass = data.aggregate_mass
            + self.inner.standard_change_output_compute_mass
            + self.inner.network_params.additional_compound_transaction_mass();
        // let compute_fees = calc.calc_minimum_transaction_fee_from_mass(compute_mass) + self.calc_fee_rate(compute_mass);
        let compute_fees = self.calc_fees_from_mass(compute_mass);

        // TODO - consider removing this as calculated storage mass should produce `0` value
        let edge_output_harmonic =
            calc.calc_storage_mass_output_harmonic_single(data.aggregate_input_value.saturating_sub(compute_fees));
        let storage_mass = self.calc_storage_mass(data, edge_output_harmonic);
        let transaction_mass = calc.combine_mass(compute_mass, storage_mass);

        if transaction_mass > MAXIMUM_STANDARD_TRANSACTION_MASS {
            // transaction mass is too high... if we have additional
            // UTXOs, reject and try to accumulate more inputs...
            if self.has_utxo_entries(context, stage) {
                Ok(None)
            } else {
                // otherwise we have insufficient funds
                Err(Error::GeneratorTransactionIsTooHeavy)
            }
        } else {
            data.aggregate_mass = transaction_mass;
            data.transaction_fees = self.calc_fees_from_mass(transaction_mass);
            stage.aggregate_fees += data.transaction_fees;
            context.aggregate_fees += data.transaction_fees;
            Ok(Some(DataKind::Edge))
        }
    }

    /// Generates a single transaction by draining the supplied UTXO iterator.
    /// This function is used by the by the available async Stream and Iterator
    /// implementations to generate a stream of transactions.
    ///
    /// This function returns `None` once the supplied UTXO iterator is depleted.
    ///
    /// This function runs a continuous loop by ingesting inputs from the UTXO
    /// iterator, analyzing the resulting transaction mass, and either producing
    /// an intermediate "batch" transaction sending funds to the change address
    /// or creating a final transaction with the requested set of outputs and the
    /// payload.
    pub fn generate_transaction(&self) -> Result<Option<PendingTransaction>> {
        let mut context = self.context();

        if context.is_done {
            return Ok(None);
        }

        let mut stage = context.stage.take().unwrap();
        let result = self.generate_transaction_data(&mut context, &mut stage);
        context.stage.replace(stage);
        if self.inner.pq_only && result.is_err() {
            context.is_done = true;
        }
        let (kind, data) = result?;

        match (kind, data) {
            (DataKind::NoOp, _) => {
                context.is_done = true;
                context.stage.take();
                Ok(None)
            }
            (DataKind::Final, data) => {
                context.is_done = true;
                context.stage.take();

                let Data {
                    inputs,
                    utxo_entry_references,
                    addresses,
                    aggregate_input_value,
                    change_output_value,
                    aggregate_mass: _,
                    mut transaction_fees,
                    ..
                } = data;

                let mut change_output_value = change_output_value.unwrap_or(0);

                let mut final_outputs = self.inner.final_transaction_outputs.clone();

                if self.inner.final_transaction_priority_fee.receiver_pays() {
                    let output = final_outputs
                        .get_mut(0)
                        .ok_or_else(|| Error::InvalidArgument("ReceiverPays fee policy requires at least one output".to_string()))?;

                    let absorbed_change = if self.inner.pq_only && change_output_value == 0 {
                        aggregate_input_value.saturating_sub(self.final_transaction_value_no_fees().unwrap_or(aggregate_input_value))
                    } else {
                        0
                    };
                    let receiver_fee = transaction_fees
                        .checked_sub(absorbed_change)
                        .ok_or_else(|| Error::Custom("absorbed PQ change exceeds the final fee".into()))?;
                    let base_value = aggregate_input_value.min(output.value);
                    output.value = base_value.checked_sub(receiver_fee).ok_or(Error::InsufficientFunds {
                        additional_needed: receiver_fee.saturating_sub(base_value),
                        origin: "final",
                    })?;
                }

                // Create change output - special handling for Stealth addresses
                let (mut change_output_index, pending_stealth_change) = if change_output_value > 0 {
                    let change_output_index = Some(final_outputs.len());

                    if self.inner.change_address.version == kaspa_addresses::Version::Stealth {
                        // Use stealth change creator to pre-calculate spending key
                        let creator = self.inner.stealth_change_creator.as_ref().ok_or(Error::StealthChangeCreatorRequired)?;

                        let (output, mut pending) = creator.create_change_output(change_output_value)?;
                        pending.output_index = final_outputs.len();
                        final_outputs.push(output);

                        (change_output_index, Some(pending))
                    } else {
                        final_outputs.push(TransactionOutput::new(
                            change_output_value,
                            pay_to_address_script(&self.inner.change_address).map_err(|e| Error::Custom(e.to_string()))?,
                        ));
                        (change_output_index, None)
                    }
                } else {
                    (None, None)
                };

                let aggregate_output_value = final_outputs.iter().map(|output| output.value).sum::<u64>();
                // TODO - validate that this is still correct
                // `Fees::ReceiverPays` processing can result in outputs being larger than inputs
                if aggregate_output_value > aggregate_input_value {
                    return Err(Error::InsufficientFunds {
                        additional_needed: aggregate_output_value - aggregate_input_value,
                        origin: "final",
                    });
                }

                let mut tx = Transaction::new(
                    0,
                    inputs,
                    final_outputs,
                    0,
                    SUBNETWORK_ID_NATIVE,
                    0,
                    self.inner.final_transaction_payload.clone(),
                );

                let (transaction_mass, committed_mass) = if self.inner.pq_only {
                    let mut assessment = self.inner.mass_calculator.estimate_pq_transaction(&tx, &utxo_entry_references)?;
                    if assessment.fee != transaction_fees {
                        return Err(Error::Custom("PQ generated fee does not match final inputs and outputs".into()));
                    }
                    if self.inner.fee_rate.is_some() {
                        assessment = self.adjust_pq_fee(&mut tx, &utxo_entry_references, &mut change_output_index, assessment)?;
                        context.aggregate_fees += assessment.fee - transaction_fees;
                        transaction_fees = assessment.fee;
                        change_output_value = change_output_index.map(|index| tx.outputs[index].value).unwrap_or(0);
                        tx.finalize();
                    }
                    (assessment.overall_mass(), assessment.contextual_masses.storage_mass)
                } else {
                    let mass = self.inner.mass_calculator.calc_overall_mass_for_unsigned_consensus_transaction(
                        &tx,
                        &utxo_entry_references,
                        self.inner.minimum_signatures,
                    )?;
                    (mass, mass)
                };
                if transaction_mass > MAXIMUM_STANDARD_TRANSACTION_MASS {
                    // this should never occur as we should not produce transactions higher than the mass limit
                    return Err(Error::MassCalculationError);
                }
                tx.set_mass(committed_mass);
                let aggregate_output_value = tx.outputs.iter().map(|output| output.value).sum();

                context.aggregate_mass += transaction_mass;
                context.final_transaction_id = Some(tx.id());
                context.number_of_stages += 1;
                context.number_of_transactions += 1;

                let pending_tx = PendingTransaction::try_new(
                    self,
                    tx,
                    utxo_entry_references,
                    addresses.into_iter().collect(),
                    self.final_transaction_value_no_fees(),
                    change_output_index,
                    change_output_value,
                    aggregate_input_value,
                    aggregate_output_value,
                    self.inner.minimum_signatures,
                    transaction_mass,
                    transaction_fees,
                    kind,
                )?;

                pending_tx.enforce_stealth_only_inputs()?;

                // Store pre-calculated stealth change key if present
                if let Some(stealth_change) = pending_stealth_change {
                    pending_tx.set_stealth_change(stealth_change);
                }

                Ok(Some(pending_tx))
            }
            (kind, data) => {
                if self.inner.pq_only {
                    return Err(Error::Custom("automatic PQ payment splitting is unsupported".into()));
                }
                let Data {
                    inputs,
                    utxo_entry_references,
                    addresses,
                    aggregate_input_value,
                    aggregate_mass: _,
                    transaction_fees,
                    change_output_value,
                    ..
                } = data;

                // Each node must reduce the UTXO count. A single-input edge is
                // allowed only after a node has already reduced this stage.
                // This bounds relay work by the number of supplied UTXOs.
                if inputs.len() < 2 && (kind.is_stage_node() || context.stage.as_ref().unwrap().number_of_transactions == 0) {
                    context.is_done = true;
                    context.stage.take();
                    return Err(Error::GeneratorTransactionIsTooHeavy);
                }

                assert_eq!(change_output_value, None);

                if aggregate_input_value <= transaction_fees {
                    return Err(Error::TransactionFeesAreTooHigh);
                }

                let output_value = aggregate_input_value.saturating_sub(transaction_fees);

                // Stealth change addresses cannot be used for batch transactions because:
                // 1. Each batch output requires a unique ephemeral key (R)
                // 2. The spending key must be saved for signing the next batch transaction
                // 3. Batch outputs are consumed internally - we can't save the key properly
                if self.inner.change_address.version == kaspa_addresses::Version::Stealth {
                    return Err(Error::StealthChangeBatchNotSupported);
                }

                let script_public_key = pay_to_address_script(&self.inner.change_address).map_err(|e| Error::Custom(e.to_string()))?;
                let output = TransactionOutput::new(output_value, script_public_key.clone());

                let tx = Transaction::new(0, inputs, vec![output], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);

                let mut transaction_mass = self.inner.mass_calculator.calc_overall_mass_for_unsigned_consensus_transaction(
                    &tx,
                    &utxo_entry_references,
                    self.inner.minimum_signatures,
                )?;
                transaction_mass = transaction_mass.saturating_add(self.inner.network_params.additional_compound_transaction_mass());
                if transaction_mass > MAXIMUM_STANDARD_TRANSACTION_MASS {
                    // this should never occur as we should not produce transactions higher than the mass limit
                    return Err(Error::MassCalculationError);
                }
                tx.set_mass(transaction_mass);

                context.aggregate_mass += transaction_mass;
                context.number_of_transactions += 1;

                let previous_batch_utxo_entry_reference =
                    Self::create_batch_utxo_entry_reference(tx.id(), output_value, script_public_key, &self.inner.change_address);

                match kind {
                    DataKind::Node => {
                        // store resulting UTXO in the current stage
                        let stage = context.stage.as_mut().unwrap();
                        stage.utxo_accumulator.push(previous_batch_utxo_entry_reference);
                        stage.number_of_transactions += 1;
                    }
                    DataKind::Edge => {
                        // store resulting UTXO in the current stage and create a new stage
                        let mut stage = context.stage.take().unwrap();
                        stage.utxo_accumulator.push(previous_batch_utxo_entry_reference);
                        stage.number_of_transactions += 1;
                        context.number_of_stages += 1;
                        context.stage.replace(Box::new(Stage::new(*stage)));
                    }
                    _ => unreachable!(),
                }

                let pending_tx = PendingTransaction::try_new(
                    self,
                    tx,
                    utxo_entry_references,
                    addresses.into_iter().collect(),
                    self.final_transaction_value_no_fees(),
                    None,
                    output_value,
                    aggregate_input_value,
                    output_value,
                    self.inner.minimum_signatures,
                    transaction_mass,
                    transaction_fees,
                    kind,
                )?;

                pending_tx.enforce_stealth_only_inputs()?;

                Ok(Some(pending_tx))
            }
        }
    }

    fn create_batch_utxo_entry_reference(
        txid: TransactionId,
        amount: u64,
        script_public_key: ScriptPublicKey,
        address: &Address,
    ) -> UtxoEntryReference {
        let outpoint = TransactionOutpoint::new(txid, 0);
        let utxo = UtxoEntry {
            address: Some(address.clone()),
            outpoint: outpoint.into(),
            amount,
            script_public_key,
            block_daa_score: UNACCEPTED_DAA_SCORE,
            is_coinbase: false, // entry
        };
        UtxoEntryReference { utxo: Arc::new(utxo) }
    }

    /// Produces [`GeneratorSummary`] for the current state of the generator.
    /// This method is useful for creation of transaction estimations.
    pub fn summary(&self) -> GeneratorSummary {
        let context = self.context();

        GeneratorSummary {
            network_id: self.inner.network_id,
            aggregated_utxos: context.aggregated_utxos,
            aggregate_fees: context.aggregate_fees,
            aggregate_mass: context.aggregate_mass,
            final_transaction_amount: self.final_transaction_value_no_fees(),
            final_transaction_id: context.final_transaction_id,
            number_of_generated_transactions: context.number_of_transactions,
            number_of_generated_stages: context.number_of_stages,
            random_fee_offset: self.inner.random_fee_offset,
        }
    }
}

#[cfg(test)]
mod pq_generator_tests {
    use super::*;
    use kaspa_addresses::Prefix;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    use kaspa_mldsa::{PaymentKey, payment_commitment};

    fn settings(input_count: usize, payment: u64) -> GeneratorSettings {
        let address = Address::new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &[0x6a; 32]);
        settings_for_address(address, input_count, payment)
    }

    fn settings_for_address(address: Address, input_count: usize, payment: u64) -> GeneratorSettings {
        let script = pay_to_address_script(&address).unwrap();
        let entries = (0..input_count)
            .map(|index| UtxoEntryReference {
                utxo: Arc::new(UtxoEntry {
                    address: Some(address.clone()),
                    outpoint: TransactionOutpoint::new(TransactionId::from_u64_word(index as u64 + 1), 0).into(),
                    amount: 100_000_000,
                    script_public_key: script.clone(),
                    block_daa_score: 0,
                    is_coinbase: false,
                }),
            })
            .collect::<Vec<_>>();
        GeneratorSettings {
            network_id: NetworkId::new(NetworkType::Devnet),
            multiplexer: None,
            utxo_iterator: Box::new(entries.into_iter()),
            source_utxo_context: None,
            priority_utxo_entries: None,
            sig_op_count: 1,
            minimum_signatures: 1,
            change_address: address,
            fee_rate: None,
            final_transaction_priority_fee: Fees::SenderPays(0),
            final_transaction_destination: PaymentDestination::Change,
            final_transaction_outputs: Some(vec![TransactionOutput::new(payment, script)]),
            final_transaction_payload: None,
            destination_utxo_context: None,
            stealth_change_creator: None,
            random_fee_settings: RandomFeeSettings::default(),
            include_delegation_id: false,
        }
    }

    #[test]
    fn pq_generator_reports_node_masses_and_exact_final_fee() {
        let generator = Generator::try_new(settings(1, 40_000_000), None, None).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();
        let tx = pending.transaction();
        let entries = pending.utxo_entries().values().cloned().collect::<Vec<_>>();
        let estimate = generator.mass_calculator().estimate_pq_transaction(&tx, &entries).unwrap();
        assert_eq!(tx.inputs.len(), 1);
        assert_eq!(tx.outputs.len(), 2);
        assert_eq!(pending.mass(), estimate.overall_mass());
        assert_eq!(tx.mass(), estimate.contextual_masses.storage_mass);
        assert_eq!(pending.fees(), estimate.fee);
        assert_eq!(estimate.non_contextual_masses.transient_mass, 15_940);
        assert!(generator.generate_transaction().unwrap().is_none());
    }

    #[test]
    fn pq_generator_preserves_payload_and_prices_its_actual_mass() {
        for fee_rate in [None, Some(2.0)] {
            for fees in [Fees::SenderPays(1_000), Fees::ReceiverPays(1_000)] {
                let mut candidate = settings(1, 40_000_000);
                candidate.fee_rate = fee_rate;
                candidate.final_transaction_priority_fee = fees;
                candidate.final_transaction_payload = Some((0..=255).collect());
                let generator = Generator::try_new(candidate, None, None).unwrap();
                let pending = generator.generate_transaction().unwrap().unwrap();
                let tx = pending.transaction();
                let entries = pending.utxo_entries().values().cloned().collect::<Vec<_>>();
                let assessment = generator.mass_calculator().estimate_pq_transaction(&tx, &entries).unwrap();
                assert_eq!(tx.payload, (0..=255).collect::<Vec<u8>>());
                assert_eq!(assessment.non_contextual_masses.transient_mass, 15_940 + 4 * 256);
                assert_eq!(pending.mass(), assessment.overall_mass());
                assert_eq!(pending.fees(), assessment.fee);
                assert_eq!(generator.summary().aggregate_fees, assessment.fee);
                assert!(assessment.fee >= assessment.minimum_relay_fee + 1_000);
                if fee_rate.is_some() {
                    assert!(assessment.fee >= 2 * assessment.overall_mass() + 1_000);
                }
                assert!(generator.generate_transaction().unwrap().is_none());
            }
        }
    }

    #[test]
    fn pq_generator_payload_fee_participates_in_input_selection_and_mass_limit() {
        let mut candidate = settings(2, 99_950_000);
        candidate.fee_rate = Some(2.0);
        candidate.final_transaction_payload = Some(vec![0xa5; 8_192]);
        let generator = Generator::try_new(candidate, None, None).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();
        assert_eq!(pending.transaction().inputs.len(), 2);
        assert_eq!(pending.transaction().payload, vec![0xa5; 8_192]);
        assert!(pending.fees() >= 2 * pending.mass());
        assert_eq!(generator.summary().number_of_generated_transactions, 1);

        let mut oversized = settings(1, 40_000_000);
        // Compute-only sizing would permit this, but actual transient mass does not.
        oversized.final_transaction_payload = Some(vec![0; 25_000]);
        let generator = Generator::try_new(oversized, None, None).unwrap();
        assert!(matches!(generator.generate_transaction(), Err(Error::GeneratorTransactionIsTooHeavy)));
        assert_eq!(generator.summary().number_of_generated_transactions, 0);
        assert!(generator.generate_transaction().unwrap().is_none());
    }

    #[test]
    fn pq_generator_sweep_preserves_payload_and_final_resource_fee() {
        let sweep_settings = |inputs, fee_rate, payload| {
            let source = settings(inputs, 1);
            GeneratorSettings::try_new_with_iterator(
                source.network_id,
                source.utxo_iterator,
                None,
                source.change_address,
                1,
                1,
                PaymentDestination::Change,
                fee_rate,
                Fees::None,
                Some(payload),
                None,
                None,
            )
            .unwrap()
            .with_include_delegation_id(false)
        };
        for inputs in [1, 6] {
            for fee_rate in [None, Some(1.25)] {
                let payload = (0..=255).collect::<Vec<u8>>();
                let generator = Generator::try_new(sweep_settings(inputs, fee_rate, payload.clone()), None, None).unwrap();
                let pending = generator.generate_transaction().unwrap().unwrap();
                let tx = pending.transaction();
                let entries = tx
                    .inputs
                    .iter()
                    .map(|input| {
                        pending
                            .utxo_entries()
                            .values()
                            .find(|entry| input.previous_outpoint == entry.utxo.outpoint.clone().into())
                            .unwrap()
                            .clone()
                    })
                    .collect::<Vec<_>>();
                let assessment = generator.mass_calculator().estimate_pq_transaction(&tx, &entries).unwrap();
                let expected_fee = fee_rate
                    .map(|rate| (rate * assessment.overall_mass() as f64).ceil() as u64)
                    .unwrap_or(0)
                    .max(assessment.minimum_relay_fee);
                assert_eq!((tx.inputs.len(), tx.outputs.len()), (inputs, 1));
                assert_eq!(tx.payload, payload);
                assert_eq!(pending.mass(), assessment.overall_mass());
                assert_eq!(pending.fees(), expected_fee);
                assert_eq!(tx.outputs[0].value, inputs as u64 * 100_000_000 - expected_fee);
                assert_eq!(generator.summary().aggregate_fees, expected_fee);
                assert_eq!(generator.summary().number_of_generated_transactions, 1);
                assert!(generator.generate_transaction().unwrap().is_none());
            }
        }
        let generator = Generator::try_new(sweep_settings(1, None, vec![0; 25_000]), None, None).unwrap();
        assert!(matches!(generator.generate_transaction(), Err(Error::GeneratorTransactionIsTooHeavy)));
        assert_eq!(generator.summary().number_of_generated_transactions, 0);
    }

    #[test]
    fn pq_generator_binds_exact_network_and_address_prefixes() {
        use kaspa_consensus_core::config::params::PqProfile;
        for (profile, other) in [
            (PqProfile::Testnet2, PqProfile::Devnet1),
            (PqProfile::Devnet1, PqProfile::Testnet2),
            (PqProfile::Testnet3, PqProfile::Testnet2),
        ] {
            let address = Address::new(profile.prefix(), Version::PubKeyMLDSAHash, &[0x6a; 32]);
            let mut valid = settings_for_address(address.clone(), 1, 40_000_000);
            valid.network_id = profile.network_id();
            let generator = Generator::try_new(valid, None, None).unwrap();
            let pending = generator.generate_transaction().unwrap().unwrap();
            assert!(pending.is_final());
            assert!(generator.generate_transaction().unwrap().is_none());

            let mut wrong_network = settings_for_address(address.clone(), 1, 40_000_000);
            wrong_network.network_id = other.network_id();
            assert!(Generator::try_new(wrong_network, None, None).is_err());
            let mut wrong_destination = settings_for_address(address, 1, 40_000_000);
            wrong_destination.network_id = profile.network_id();
            wrong_destination.final_transaction_outputs = None;
            wrong_destination.final_transaction_destination =
                crate::tx::PaymentOutput::new(Address::new(other.prefix(), Version::PubKeyMLDSAHash, &[0x6a; 32]), 40_000_000).into();
            assert!(Generator::try_new(wrong_destination, None, None).is_err());
        }
        let mut unknown = settings(1, 40_000_000);
        unknown.network_id = NetworkId::with_suffix(NetworkType::Devnet, 31);
        assert!(Generator::try_new(unknown, None, None).is_err());
    }

    #[test]
    fn candidate_relay_envelope_applies_before_signing_without_splitting() {
        let profile = kaspa_consensus_core::config::params::PqProfile::Testnet3;
        let address = Address::new(profile.prefix(), Version::PubKeyMLDSAHash, &[0x6a; 32]);
        let make = |inputs, payment| {
            let mut settings = settings_for_address(address.clone(), inputs, payment);
            settings.network_id = profile.network_id();
            settings.fee_rate = Some(1.);
            Generator::try_new(settings, None, None)
        };
        assert!(make(1, 21_983).is_err());
        let dust_change = make(1, 99_970_000).unwrap();
        assert!(matches!(dust_change.generate_transaction(), Err(Error::Custom(reason)) if reason.contains("dust")));
        let generator = make(3, 250_000_000).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();
        assert!(pending.is_final());
        assert_eq!(pending.transaction().inputs.len(), 3);
        assert_eq!(pending.transaction().outputs.len(), 2);
        assert_eq!(pending.mass(), 88_112);
        assert_eq!(pending.fees(), 88_112);
        let mut selected = settings_for_address(address.clone(), 3, 40_000_000);
        selected.network_id = profile.network_id();
        let selected = Generator::try_new_with_required_inputs(selected, None, None, 3).unwrap();
        assert_eq!(selected.generate_transaction().unwrap().unwrap().transaction().inputs.len(), 3);

        let fragmented = make(4, 300_000_000).unwrap();
        let error = fragmented.generate_transaction().err().unwrap();
        assert!(error.to_string().contains("at most 3 inputs"), "{error}");
        assert_eq!(fragmented.summary().number_of_generated_transactions, 0);
    }

    #[test]
    fn pq_generator_rejects_splitting_and_incompatible_settings() {
        let generator = Generator::try_new(settings(7, 650_000_000), None, None).unwrap();
        assert!(generator.generate_transaction().is_err());
        assert_eq!(generator.summary().number_of_generated_transactions, 0);
        assert!(generator.generate_transaction().unwrap().is_none());
        let mut invalid = settings(1, 40_000_000);
        invalid.minimum_signatures = 2;
        assert!(Generator::try_new(invalid, None, None).is_err());
        for fee in [Fees::SenderPays(u64::MAX), Fees::ReceiverPays(u64::MAX)] {
            let mut invalid = settings(1, 40_000_000);
            invalid.final_transaction_priority_fee = fee;
            assert!(Generator::try_new(invalid, None, None).is_err());
        }
        for rate in [f64::NAN, f64::INFINITY, -1.0] {
            let mut invalid = settings(1, 40_000_000);
            invalid.fee_rate = Some(rate);
            assert!(Generator::try_new(invalid, None, None).is_err());
        }
    }

    #[test]
    fn pq_generator_absorbs_dust_change_exactly_once() {
        let generator = Generator::try_new(settings(1, 99_990_000), None, None).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();
        assert_eq!(pending.transaction().outputs.len(), 1);
        assert_eq!(pending.fees(), 10_000);
        assert_eq!(generator.summary().aggregate_fees, 10_000);
    }

    #[test]
    fn pq_generator_fee_rate_uses_final_mass_for_both_payers_and_dust_change() {
        for (fees, payment, outputs) in [
            (Fees::SenderPays(1_000), 40_000_000, 2),
            (Fees::ReceiverPays(1_000), 40_000_000, 2),
            (Fees::SenderPays(0), 99_967_000, 1),
        ] {
            let priority = match fees {
                Fees::SenderPays(value) | Fees::ReceiverPays(value) => value,
                Fees::None => 0,
            };
            let mut settings = settings(1, payment);
            settings.fee_rate = Some(2.0);
            settings.final_transaction_priority_fee = fees;
            let generator = Generator::try_new(settings, None, None).unwrap();
            let pending = generator.generate_transaction().unwrap().unwrap();
            let tx = pending.transaction();
            let entries = pending.utxo_entries().values().cloned().collect::<Vec<_>>();
            let assessment = generator.mass_calculator().estimate_pq_transaction(&tx, &entries).unwrap();
            assert_eq!(tx.outputs.len(), outputs);
            assert!(assessment.fee >= 2 * assessment.overall_mass() + priority);
            assert_eq!(pending.fees(), assessment.fee);
            assert_eq!(generator.summary().aggregate_fees, assessment.fee);
            assert_eq!(pending.mass(), assessment.overall_mass());
            assert_eq!(tx.mass(), assessment.contextual_masses.storage_mass);
            assert_eq!(pending.aggregate_output_value(), tx.outputs.iter().map(|output| output.value).sum::<u64>());
            assert_eq!(pending.change_value(), pending.change_output_index().map(|index| tx.outputs[index].value).unwrap_or(0));
            let mut finalized = tx.clone();
            finalized.finalize();
            assert_eq!(tx.id(), finalized.id());
        }
    }

    #[test]
    fn pq_generator_accumulates_inputs_for_exact_custom_fee() {
        let mut candidate_settings = settings(2, 99_980_000);
        candidate_settings.fee_rate = Some(2.0);
        let generator = Generator::try_new(candidate_settings, None, None).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();
        let tx = pending.transaction();
        assert_eq!((tx.inputs.len(), tx.outputs.len()), (2, 2));
        assert_eq!(tx.outputs[0].value, 99_980_000);
        assert_eq!(pending.change_value(), 99_957_792);
        let entries = tx
            .inputs
            .iter()
            .map(|input| {
                pending
                    .utxo_entries()
                    .values()
                    .find(|entry| input.previous_outpoint == entry.utxo.outpoint.clone().into())
                    .unwrap()
                    .clone()
            })
            .collect::<Vec<_>>();
        let assessment = generator.mass_calculator().estimate_pq_transaction(&tx, &entries).unwrap();
        assert_eq!(assessment.overall_mass(), 31_104);
        assert_eq!(assessment.fee, 62_208);
        assert_eq!(pending.fees(), assessment.fee);
        assert_eq!(generator.summary().aggregate_fees, assessment.fee);
        assert_eq!(pending.mass(), assessment.overall_mass());
        assert_eq!(tx.mass(), assessment.contextual_masses.storage_mass);
        assert_eq!(pending.aggregate_output_value(), 200_000_000 - assessment.fee);
        let mut finalized = tx.clone();
        finalized.finalize();
        assert_eq!(tx.id(), finalized.id());
        assert!(generator.generate_transaction().unwrap().is_none());

        let mut insufficient = settings(1, 99_980_000);
        insufficient.fee_rate = Some(2.0);
        let generator = Generator::try_new(insufficient, None, None).unwrap();
        assert!(generator.generate_transaction().is_err());
        assert_eq!(generator.summary().number_of_generated_transactions, 0);
        assert!(generator.generate_transaction().unwrap().is_none());
    }

    #[test]
    fn pq_generator_receiver_pays_excludes_absorbed_change() {
        let mut settings = settings(1, 99_995_000);
        settings.fee_rate = Some(2.0);
        settings.final_transaction_priority_fee = Fees::ReceiverPays(0);
        let generator = Generator::try_new(settings, None, None).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();
        let tx = pending.transaction();
        assert_eq!(tx.outputs.len(), 1);
        assert_eq!(tx.outputs[0].value, 99_968_520);
        assert_eq!(pending.fees(), 31_480);
        assert_eq!(pending.mass(), 15_740);
        assert_eq!(generator.summary().aggregate_fees, pending.fees());
        assert_eq!(pending.aggregate_output_value(), 100_000_000 - pending.fees());
        assert_eq!(pending.change_output_index(), None);
        assert_eq!(pending.change_value(), 0);
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn pq_pending_transaction_signs_through_the_production_signer_trait() {
        use crate::tx::generator::signer::PqPaymentSigner;
        use kaspa_consensus_core::config::genesis::PQ_DEVNET_CHAIN_ID;

        let key = PaymentKey::from_seed(&[0x31; 32]).unwrap();
        let commitment = payment_commitment(key.public_key().as_bytes()).unwrap();
        let address = Address::new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &commitment);
        let signer: Arc<dyn SignerT> = Arc::new(PqPaymentSigner::new(PQ_DEVNET_CHAIN_ID, vec![key]).unwrap());
        let source = settings_for_address(address.clone(), 1, 40_000_000);
        let settings = GeneratorSettings::try_new_with_iterator(
            source.network_id,
            source.utxo_iterator,
            None,
            address.clone(),
            1,
            1,
            PaymentDestination::from(crate::tx::PaymentOutput::new(address, 40_000_000)),
            Some(1.0),
            Fees::SenderPays(0),
            Some(vec![0, 0xff, 0x80, 1]),
            None,
            None,
        )
        .unwrap()
        .with_include_delegation_id(false);
        let generator = Generator::try_new(settings, Some(signer), None).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();

        pending.try_sign().unwrap();

        let signed = pending.transaction();
        assert_eq!(signed.payload, vec![0, 0xff, 0x80, 1]);
        assert_eq!(signed.inputs.len(), 1);
        assert_eq!(signed.inputs[0].sig_op_count, 1);
        assert_eq!(signed.inputs[0].signature_script.len(), kaspa_consensus_core::constants::PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE);
        assert_eq!(signed.id(), pending.id());
    }

    #[test]
    fn pq_pending_transaction_rejects_classical_manual_signing_paths() {
        let generator = Generator::try_new(settings(1, 40_000_000), None, None).unwrap();
        let pending = generator.generate_transaction().unwrap().unwrap();
        let private_key = [7; 32];
        let all = kaspa_consensus_core::hashing::sighash_type::SIG_HASH_ALL;

        assert!(pending.create_input_signature(0, &private_key, all).is_err());
        assert!(pending.sign_input(0, &private_key, all).is_err());
        assert!(pending.try_sign_with_keys(&[private_key], Some(false)).is_err());
        assert!(pending.transaction().inputs[0].signature_script.is_empty());
    }
}
