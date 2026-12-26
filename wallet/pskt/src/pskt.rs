//!
//! Partially Signed Kaspa Transaction (PSKT)
//!

use kaspa_bip32::{DerivationPath, KeyFingerprint, secp256k1};
use kaspa_consensus_core::{Hash, hashing::sighash::SigHashReusedValuesUnsync};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};
use std::{collections::BTreeMap, fmt::Display, fmt::Formatter, future::Future, marker::PhantomData, ops::Deref};

use crate::error::ConstructorError;
pub use crate::error::Error;
pub use crate::global::{Global, GlobalBuilder};
pub use crate::input::{Input, InputBuilder};
pub use crate::output::{Output, OutputBuilder};
pub use crate::role::{Combiner, Constructor, Creator, Extractor, Finalizer, Signer, Updater};
use kaspa_consensus_core::config::params::Params;
use kaspa_consensus_core::mass::{MassCalculator, NonContextualMasses, UtxoPlurality};
use kaspa_consensus_core::{
    hashing::sighash_type::SigHashType,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{MutableTransaction, SignableTransaction, Transaction, TransactionId, TransactionInput, TransactionOutput},
};
use kaspa_txscript::{TxScriptEngine, caches::Cache};
use kaspa_txscript_errors::TxScriptError;

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Inner {
    /// The global map.
    pub global: Global,
    /// The corresponding key-value map for each input in the unsigned transaction.
    pub inputs: Vec<Input>,
    /// The corresponding key-value map for each output in the unsigned transaction.
    pub outputs: Vec<Output>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum Version {
    #[default]
    Zero = 0,
    One = 1,
}

impl Display for Version {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Version::Zero => write!(f, "{}", Version::Zero as u8),
            Version::One => write!(f, "{}", Version::One as u8),
        }
    }
}

/// Full information on the used extended public key: fingerprint of the
/// master extended public key and a derivation path from it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KeySource {
    #[serde(with = "kaspa_utils::serde_bytes_fixed")]
    pub key_fingerprint: KeyFingerprint,
    pub derivation_path: DerivationPath,
}

impl KeySource {
    pub fn new(key_fingerprint: KeyFingerprint, derivation_path: DerivationPath) -> Self {
        Self { key_fingerprint, derivation_path }
    }
}

pub type PartialSigs = BTreeMap<secp256k1::PublicKey, Signature>;

#[derive(Debug, Serialize, Deserialize, Eq, PartialEq, Copy, Clone)]
#[serde(rename_all = "camelCase")]
pub enum Signature {
    ECDSA(secp256k1::ecdsa::Signature),
    Schnorr(secp256k1::schnorr::Signature),
}

impl Signature {
    pub fn into_bytes(self) -> [u8; 64] {
        match self {
            Signature::ECDSA(s) => s.serialize_compact(),
            Signature::Schnorr(s) => s.serialize(),
        }
    }
}

///
/// A Partially Signed Kaspa Transaction (PSKT) is a standardized format
/// that allows multiple participants to collaborate in creating and signing
/// a Kaspa transaction. PSKT enables the exchange of incomplete transaction
/// data between different wallets or entities, allowing each participant
/// to add their signature or inputs in stages. This facilitates more complex
/// transaction workflows, such as multi-signature setups or hardware wallet
/// interactions, by ensuring that sensitive data remains secure while
/// enabling cooperation across different devices or platforms without
/// exposing private keys.
///
/// Please note that due to transaction mass limits and potential of
/// a wallet aggregating large UTXO sets, the PSKT [`Bundle`](crate::bundle::Bundle) primitive
/// is used to represent a collection of PSKTs and should be used for
/// PSKT serialization and transport. PSKT is an internal implementation
/// primitive that represents each transaction in the bundle.
///
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PSKT<ROLE> {
    #[serde(flatten)]
    inner_pskt: Inner,
    #[serde(skip_serializing, default)]
    role: PhantomData<ROLE>,
}

impl<ROLE> From<Inner> for PSKT<ROLE> {
    fn from(inner_pskt: Inner) -> Self {
        PSKT { inner_pskt, role: Default::default() }
    }
}

impl<ROLE> Clone for PSKT<ROLE> {
    fn clone(&self) -> Self {
        PSKT { inner_pskt: self.inner_pskt.clone(), role: Default::default() }
    }
}

impl<ROLE> Deref for PSKT<ROLE> {
    type Target = Inner;

    fn deref(&self) -> &Self::Target {
        &self.inner_pskt
    }
}

impl<R> PSKT<R> {
    fn unsigned_tx(&self) -> Transaction {
        Transaction::new(
            self.global.tx_version,
            self.inputs
                .iter()
                .map(|Input { previous_outpoint, sequence, sig_op_count, .. }| TransactionInput {
                    previous_outpoint: *previous_outpoint,
                    signature_script: vec![],
                    sequence: sequence.unwrap_or(u64::MAX),
                    sig_op_count: sig_op_count.unwrap_or(0),
                })
                .collect(),
            self.outputs
                .iter()
                .map(|Output { amount, script_public_key, .. }: &Output| TransactionOutput {
                    value: *amount,
                    script_public_key: script_public_key.clone(),
                })
                .collect(),
            self.determine_lock_time(),
            SUBNETWORK_ID_NATIVE,
            0,
            // Only include payload if version supports it (Version::One or higher)
            if self.global.version >= Version::One { self.global.payload.clone().unwrap_or_default() } else { vec![] },
        )
    }

    fn populated_unsigned_tx(&self) -> Result<SignableTransaction, MissingUtxoEntry> {
        let entries = self
            .inputs
            .iter()
            .enumerate()
            .map(|(index, input)| input.utxo_entry.clone().ok_or(MissingUtxoEntry(index)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SignableTransaction::with_entries(self.unsigned_tx(), entries))
    }

    fn determine_lock_time(&self) -> u64 {
        self.inputs.iter().filter_map(|input| input.min_time).max().or(self.global.fallback_lock_time).unwrap_or(0)
    }

    pub fn to_hex(&self) -> Result<String, Error> {
        Ok(format!("PSKT{}", hex::encode(serde_json::to_string(self)?)))
    }

    pub fn from_hex(hex_data: &str) -> Result<Self, Error> {
        if let Some(hex_data) = hex_data.strip_prefix("PSKT") {
            Ok(serde_json::from_slice(hex::decode(hex_data)?.as_slice())?)
        } else {
            Err(Error::PsktPrefixError)
        }
    }
}

impl Default for PSKT<Creator> {
    fn default() -> Self {
        PSKT { inner_pskt: Default::default(), role: Default::default() }
    }
}

impl PSKT<Creator> {
    /// Sets the fallback lock time.
    pub fn fallback_lock_time(mut self, fallback: u64) -> Self {
        self.inner_pskt.global.fallback_lock_time = Some(fallback);
        self
    }

    /// Sets the PSKT version.
    pub fn set_version(mut self, version: Version) -> Self {
        self.inner_pskt.global.version = version;
        self
    }

    // todo generic const
    /// Sets the inputs modifiable bit in the transaction modifiable flags.
    pub fn inputs_modifiable(mut self) -> Self {
        self.inner_pskt.global.inputs_modifiable = true;
        self
    }
    // todo generic const
    /// Sets the outputs modifiable bit in the transaction modifiable flags.
    pub fn outputs_modifiable(mut self) -> Self {
        self.inner_pskt.global.outputs_modifiable = true;
        self
    }

    pub fn constructor(self) -> PSKT<Constructor> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }
}

impl PSKT<Constructor> {
    // todo generic const
    /// Marks that the `PSKT` can not have any more inputs added to it.
    pub fn no_more_inputs(mut self) -> Self {
        self.inner_pskt.global.inputs_modifiable = false;
        self
    }
    // todo generic const
    /// Marks that the `PSKT` can not have any more outputs added to it.
    pub fn no_more_outputs(mut self) -> Self {
        self.inner_pskt.global.outputs_modifiable = false;
        self
    }

    /// Adds an input to the PSKT if input additions are enabled.
    pub fn input(mut self, input: Input) -> Result<Self, Error> {
        if !self.global.inputs_modifiable {
            return Err(ConstructorError::InputNotModifiable.into());
        }
        self.inner_pskt.inputs.push(input);
        self.inner_pskt.global.input_count += 1;
        Ok(self)
    }

    /// Adds an output to the PSKT if output additions are enabled.
    pub fn output(mut self, output: Output) -> Result<Self, Error> {
        if !self.global.outputs_modifiable {
            return Err(ConstructorError::OutputNotModifiable.into());
        }
        self.inner_pskt.outputs.push(output);
        self.inner_pskt.global.output_count += 1;
        Ok(self)
    }

    pub fn payload(mut self, payload: Option<Vec<u8>>) -> Result<Self, Error> {
        // Only allow setting payload if version is One or greater
        if payload.is_some() && self.inner_pskt.global.version < Version::One {
            return Err(Error::PayloadRequiresVersion1(self.inner_pskt.global.version));
        }
        self.inner_pskt.global.payload = payload;
        Ok(self)
    }

    /// Returns a PSKT [`Updater`] once construction is completed.
    pub fn updater(self) -> PSKT<Updater> {
        let pskt = self.no_more_inputs().no_more_outputs();
        PSKT { inner_pskt: pskt.inner_pskt, role: Default::default() }
    }

    pub fn signer(self) -> PSKT<Signer> {
        self.updater().signer()
    }

    pub fn combiner(self) -> PSKT<Combiner> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }
}

impl PSKT<Updater> {
    pub fn set_sequence(mut self, n: u64, input_index: usize) -> Result<Self, Error> {
        self.inner_pskt.inputs.get_mut(input_index).ok_or(Error::OutOfBounds)?.sequence = Some(n);
        Ok(self)
    }

    pub fn signer(self) -> PSKT<Signer> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }

    pub fn combiner(self) -> PSKT<Combiner> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }
}

impl PSKT<Signer> {
    // todo use iterator instead of vector
    pub fn pass_signature_sync<SignFn, E>(mut self, sign_fn: SignFn) -> Result<Self, SignError<E>>
    where
        E: Display,
        SignFn: FnOnce(SignableTransaction, Vec<SigHashType>) -> Result<Vec<SignInputOk>, E>,
    {
        let unsigned_tx = self.populated_unsigned_tx().map_err(SignError::MissingUtxoEntry)?;
        let sighashes = self.inputs.iter().map(|input| input.sighash_type).collect();
        let signatures = sign_fn(unsigned_tx, sighashes).map_err(SignError::Callback)?;
        self.inner_pskt.inputs.iter_mut().zip(signatures).for_each(|(input, SignInputOk { signature, pub_key, key_source })| {
            input.bip32_derivations.insert(pub_key, key_source);
            input.partial_sigs.insert(pub_key, signature);
        });

        Ok(self)
    }
    // todo use iterator instead of vector
    pub async fn pass_signature<SignFn, Fut, E>(mut self, sign_fn: SignFn) -> Result<Self, SignError<E>>
    where
        E: Display,
        Fut: Future<Output = Result<Vec<SignInputOk>, E>>,
        SignFn: FnOnce(SignableTransaction, Vec<SigHashType>) -> Fut,
    {
        let unsigned_tx = self.populated_unsigned_tx().map_err(SignError::MissingUtxoEntry)?;
        let sighashes = self.inputs.iter().map(|input| input.sighash_type).collect();
        let signatures = sign_fn(unsigned_tx, sighashes).await.map_err(SignError::Callback)?;
        self.inner_pskt.inputs.iter_mut().zip(signatures).for_each(|(input, SignInputOk { signature, pub_key, key_source })| {
            input.bip32_derivations.insert(pub_key, key_source);
            input.partial_sigs.insert(pub_key, signature);
        });
        Ok(self)
    }

    /// Computes the unsigned transaction ID without requiring spent output data.
    pub fn calculate_id(&self) -> TransactionId {
        self.unsigned_tx().id()
    }

    pub fn finalizer(self) -> PSKT<Finalizer> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }

    pub fn combiner(self) -> PSKT<Combiner> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }

    // Unorphan batch transaction UTXO.
    pub fn set_input_prev_transaction_id(self, transaction_id: Hash) -> PSKT<Signer> {
        let mut new_inputs = self.inner_pskt.inputs.clone();

        new_inputs.iter_mut().for_each(|input| {
            input.previous_outpoint.transaction_id = transaction_id;
        });

        let mut updated_inner = self.inner_pskt.clone();
        updated_inner.inputs = new_inputs;

        PSKT { inner_pskt: updated_inner, role: Default::default() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInputOk {
    pub signature: Signature,
    pub pub_key: secp256k1::PublicKey,
    pub key_source: Option<KeySource>,
}

impl<R> std::ops::Add<PSKT<R>> for PSKT<Combiner> {
    type Output = Result<Self, CombineError>;

    fn add(mut self, mut rhs: PSKT<R>) -> Self::Output {
        // Only the proposal with fewer records would gain records of that kind.
        // Check each proposal's flags before merging them.
        if (self.inputs.len() < rhs.inputs.len() && !self.global.inputs_modifiable)
            || (rhs.inputs.len() < self.inputs.len() && !rhs.global.inputs_modifiable)
        {
            return Err(CombineError::InputNotModifiable);
        }
        if (self.outputs.len() < rhs.outputs.len() && !self.global.outputs_modifiable)
            || (rhs.outputs.len() < self.outputs.len() && !rhs.global.outputs_modifiable)
        {
            return Err(CombineError::OutputNotModifiable);
        }
        self.inner_pskt.global = (self.inner_pskt.global + rhs.inner_pskt.global)?;
        macro_rules! combine {
            ($left:expr, $right:expr, $err: ty) => {
                if $left.len() > $right.len() {
                    $left.iter_mut().zip($right.iter_mut()).try_for_each(|(left, right)| -> Result<(), $err> {
                        *left = (std::mem::take(left) + std::mem::take(right))?;
                        Ok(())
                    })?;
                    $left
                } else {
                    $right.iter_mut().zip($left.iter_mut()).try_for_each(|(left, right)| -> Result<(), $err> {
                        *left = (std::mem::take(left) + std::mem::take(right))?;
                        Ok(())
                    })?;
                    $right
                }
            };
        }
        // todo add sort to build deterministic combination
        self.inner_pskt.inputs = combine!(self.inner_pskt.inputs, rhs.inner_pskt.inputs, crate::input::CombineError);
        self.inner_pskt.outputs = combine!(self.inner_pskt.outputs, rhs.inner_pskt.outputs, crate::output::CombineError);
        Ok(self)
    }
}

impl PSKT<Combiner> {
    pub fn signer(self) -> PSKT<Signer> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }
    pub fn finalizer(self) -> PSKT<Finalizer> {
        PSKT { inner_pskt: self.inner_pskt, role: Default::default() }
    }
}

impl PSKT<Finalizer> {
    pub fn finalize_sync<E: Display>(
        self,
        final_sig_fn: impl FnOnce(&Inner) -> Result<Vec<Vec<u8>>, E>,
    ) -> Result<Self, FinalizeError<E>> {
        let sigs = final_sig_fn(&self);
        self.finalize_internal(sigs)
    }

    pub async fn finalize<F, Fut, E>(self, final_sig_fn: F) -> Result<Self, FinalizeError<E>>
    where
        E: Display,
        F: FnOnce(&Inner) -> Fut,
        Fut: Future<Output = Result<Vec<Vec<u8>>, E>>,
    {
        let sigs = final_sig_fn(&self).await;
        self.finalize_internal(sigs)
    }

    pub fn id(&self) -> Option<TransactionId> {
        self.global.id
    }

    pub fn extractor(self) -> Result<PSKT<Extractor>, TxNotFinalized> {
        if self.global.id.is_none() {
            Err(TxNotFinalized {})
        } else {
            Ok(PSKT { inner_pskt: self.inner_pskt, role: Default::default() })
        }
    }

    fn finalize_internal<E: Display>(mut self, sigs: Result<Vec<Vec<u8>>, E>) -> Result<Self, FinalizeError<E>> {
        let sigs = sigs?;
        if sigs.len() != self.inputs.len() {
            return Err(FinalizeError::WrongFinalizedSigsCount { expected: self.inputs.len(), actual: sigs.len() });
        }
        self.inner_pskt.inputs.iter_mut().enumerate().zip(sigs).try_for_each(|((idx, input), sig)| {
            if sig.is_empty() {
                return Err(FinalizeError::EmptySignature(idx));
            }
            input.sequence = Some(input.sequence.unwrap_or(u64::MAX)); // todo discussable
            input.final_script_sig = Some(sig);
            Ok(())
        })?;
        self.inner_pskt.global.id = Some(self.populated_unsigned_tx().map_err(FinalizeError::MissingUtxoEntry)?.id());
        Ok(self)
    }
}

impl PSKT<Extractor> {
    /// Extracts the transaction without executing scripts.
    ///
    /// Returns an error if final signatures or UTXO entries are missing, there are no inputs,
    /// an input or output amount is zero, or arithmetic storage mass has an overflowing
    /// input sum or zero integer input mean.
    pub fn extract_tx_unchecked(self, params: &Params) -> Result<MutableTransaction<Transaction>, ExtractError> {
        let tx = self.populated_unsigned_tx()?;
        if tx.tx.inputs.is_empty() {
            return Err(ExtractError::NoInputs);
        }
        if let Some(index) = tx.entries.iter().position(|entry| entry.as_ref().is_some_and(|entry| entry.amount == 0)) {
            return Err(ExtractError::ZeroInputAmount(index));
        }
        if let Some(index) = tx.tx.outputs.iter().position(|output| output.value == 0) {
            return Err(ExtractError::ZeroOutputAmount(index));
        }
        // Match calc_storage_mass's relaxed branch before guarding the arithmetic
        // denominator. A zero integer mean is valid on the harmonic path.
        let input_plurality: u64 = tx.entries.iter().flatten().map(UtxoPlurality::plurality).sum();
        let output_plurality: u64 = tx.tx.outputs.iter().map(UtxoPlurality::plurality).sum();
        let relaxed_formula = output_plurality == 1
            || (tx.tx.inputs.len() <= 2 && (input_plurality == 1 || (output_plurality == 2 && input_plurality == 2)));
        if !relaxed_formula {
            let input_amount = tx
                .entries
                .iter()
                .flatten()
                .try_fold(0u64, |total, entry| total.checked_add(entry.amount))
                .ok_or(ExtractError::InputAmountOverflow)?;
            if input_amount < input_plurality {
                return Err(ExtractError::ZeroInputMean);
            }
        }
        let entries = tx.entries;
        let mut tx = tx.tx;
        tx.inputs.iter_mut().zip(self.inner_pskt.inputs).try_for_each(|(dest, src)| {
            dest.signature_script = src.final_script_sig.ok_or(TxNotFinalized {})?;
            Ok::<(), TxNotFinalized>(())
        })?;
        let tx = MutableTransaction { tx, entries, calculated_fee: None, calculated_non_contextual_masses: None };
        let calculator = MassCalculator::new_with_consensus_params(params);
        let storage_mass = calculator.calc_contextual_masses(&tx.as_verifiable()).map(|mass| mass.storage_mass).unwrap_or_default();
        let NonContextualMasses { compute_mass, transient_mass } = calculator.calc_non_contextual_masses(&tx.tx);
        let mass = storage_mass.max(compute_mass).max(transient_mass);
        tx.tx.set_mass(mass);
        Ok(tx)
    }

    pub fn extract_tx(self, params: &Params) -> Result<MutableTransaction<Transaction>, ExtractError> {
        // Check supplied scripts before cloning the unsigned transaction, calculating
        // mass, or executing any input. Wallet UTXOs did not pass node validation.
        let check_size = |len, max| {
            if len > max { Err(TxScriptError::ScriptSize(len, max)) } else { Ok(()) }
        };
        for input in &self.inputs {
            let sig = input.final_script_sig.as_ref().ok_or(TxNotFinalized {})?;
            check_size(sig.len(), params.max_signature_script_len)?;
            if let Some(entry) = &input.utxo_entry {
                check_size(entry.script_public_key.script().len(), params.max_script_public_key_len)?;
            }
        }
        for output in &self.outputs {
            check_size(output.script_public_key.script().len(), params.max_script_public_key_len)?;
        }

        let tx = self.extract_tx_unchecked(params)?;
        use kaspa_consensus_core::tx::VerifiableTransaction;
        {
            let tx = tx.as_verifiable();
            let cache = Cache::new(10_000);
            let reused_values = SigHashReusedValuesUnsync::new();

            tx.populated_inputs().enumerate().try_for_each(|(idx, (input, entry))| {
                TxScriptEngine::from_transaction_input(&tx, input, idx, entry, &reused_values, &cache).execute()?;
                <Result<(), ExtractError>>::Ok(())
            })?;
        }
        Ok(tx)
    }
}

/// Error combining pskt.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CombineError {
    #[error("Cannot combine PSKTs: input additions are disabled for the proposal with fewer inputs")]
    InputNotModifiable,
    #[error("Cannot combine PSKTs: output additions are disabled for the proposal with fewer outputs")]
    OutputNotModifiable,
    #[error(transparent)]
    Global(#[from] crate::global::CombineError),
    #[error(transparent)]
    Inputs(#[from] crate::input::CombineError),
    #[error(transparent)]
    Outputs(#[from] crate::output::CombineError),
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("Missing UTXO entry for input {0}")]
pub struct MissingUtxoEntry(pub usize);

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum SignError<E> {
    #[error(transparent)]
    MissingUtxoEntry(MissingUtxoEntry),
    #[error("{0}")]
    Callback(E),
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum FinalizeError<E> {
    #[error(transparent)]
    MissingUtxoEntry(MissingUtxoEntry),
    #[error("Signatures count mismatch")]
    WrongFinalizedSigsCount { expected: usize, actual: usize },
    #[error("Signatures at index: {0} is empty")]
    EmptySignature(usize),
    #[error(transparent)]
    FinalaziCb(#[from] E),
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum ExtractError {
    #[error(transparent)]
    MissingUtxoEntry(#[from] MissingUtxoEntry),
    #[error(transparent)]
    TxScriptError(#[from] TxScriptError),
    #[error(transparent)]
    TxNotFinalized(#[from] TxNotFinalized),
    #[error("Transaction has no inputs")]
    NoInputs,
    #[error("Input {0} has a zero amount")]
    ZeroInputAmount(usize),
    #[error("Output {0} has a zero amount")]
    ZeroOutputAmount(usize),
    #[error("Input amounts overflow the storage mass sum")]
    InputAmountOverflow,
    #[error("Input mean per storage unit is zero")]
    ZeroInputMean,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("Transaction is not finalized")]
pub struct TxNotFinalized {}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::{
        config::params::{MAINNET_PARAMS, TESTNET_PARAMS},
        constants::{LOCK_TIME_THRESHOLD, TX_VERSION},
        tx::{ScriptPublicKey, TransactionOutpoint, UtxoEntry},
    };

    fn input(index: u32) -> Input {
        InputBuilder::default()
            .previous_outpoint(TransactionOutpoint::new(TransactionId::from_bytes([1; 32]), index))
            .utxo_entry(UtxoEntry::new(100 + u64::from(index), ScriptPublicKey::from_vec(0, vec![]), 0, false))
            .build()
            .unwrap()
    }

    #[test]
    fn incomplete_pskt_rejects_operations_requiring_utxos() {
        let mut incomplete = input(1);
        incomplete.utxo_entry = None;
        let signer = PSKT::default()
            .inputs_modifiable()
            .constructor()
            .input(input(0))
            .unwrap()
            .input(incomplete)
            .unwrap()
            .input(input(2))
            .unwrap()
            .signer();

        let unexpected_signing =
            || -> Result<Vec<SignInputOk>, String> { panic!("incomplete inputs must not reach the signing callback") };
        let sync_result = signer.clone().pass_signature_sync(|_, _| unexpected_signing());
        assert!(matches!(sync_result, Err(SignError::MissingUtxoEntry(MissingUtxoEntry(1)))));

        let async_result = futures::executor::block_on(signer.clone().pass_signature(|_, _| async { unexpected_signing() }));
        assert!(matches!(async_result, Err(SignError::MissingUtxoEntry(MissingUtxoEntry(1)))));

        let finalization = signer.clone().finalizer().finalize_sync(|_| Ok::<_, String>(vec![vec![1]; 3]));
        assert!(matches!(finalization, Err(FinalizeError::MissingUtxoEntry(MissingUtxoEntry(1)))));

        let extractor = PSKT::<Extractor>::from((*signer).clone());
        assert!(matches!(extractor.extract_tx_unchecked(&TESTNET_PARAMS), Err(ExtractError::MissingUtxoEntry(MissingUtxoEntry(1)))));
    }

    #[test]
    fn id_does_not_depend_on_utxos_and_signing_preserves_entry_order() {
        let signer = PSKT::default().inputs_modifiable().constructor().input(input(0)).unwrap().input(input(1)).unwrap().signer();
        let mut incomplete = (*signer).clone();
        incomplete.inputs[0].utxo_entry = None;
        assert_eq!(PSKT::<Signer>::from(incomplete).calculate_id(), signer.calculate_id());

        let result = signer.pass_signature_sync(|tx, _| {
            assert_eq!(tx.entries[0].as_ref().unwrap().amount, 100);
            assert_eq!(tx.entries[1].as_ref().unwrap().amount, 101);
            Err("signing declined")
        });
        assert!(matches!(result, Err(SignError::Callback("signing declined"))));
    }

    use kaspa_txscript::opcodes::codes::OpTrue;

    #[test]
    fn checked_extraction_enforces_configured_script_sizes() {
        let params = Params { max_script_public_key_len: 10, max_signature_script_len: 10, ..MAINNET_PARAMS };
        let make_pskt = |utxo_len, output_len, sig_len| PSKT::<Extractor> {
            inner_pskt: Inner {
                inputs: vec![Input {
                    utxo_entry: Some(UtxoEntry::new(200, ScriptPublicKey::new(0, vec![OpTrue; utxo_len].into()), 0, false)),
                    final_script_sig: Some(vec![OpTrue; sig_len]),
                    ..Default::default()
                }],
                outputs: vec![Output {
                    amount: 100,
                    script_public_key: ScriptPublicKey::new(0, vec![OpTrue; output_len].into()),
                    ..Default::default()
                }],
                ..Default::default()
            },
            role: Default::default(),
        };
        assert!(make_pskt(1, 10, 0).extract_tx(&params).is_ok());
        for (utxo_len, output_len, sig_len) in [(11, 10, 0), (1, 11, 0), (1, 10, 11)] {
            assert!(matches!(
                make_pskt(utxo_len, output_len, sig_len).extract_tx(&params),
                Err(ExtractError::TxScriptError(TxScriptError::ScriptSize(11, 10)))
            ));
        }
    }

    #[test]
    fn constructor_enforces_each_addition_flag() {
        let default = PSKT::<Creator>::default().constructor();
        assert!(matches!(default.clone().input(Input::default()), Err(Error::ConstructorError(ConstructorError::InputNotModifiable))));
        assert!(matches!(default.output(Output::default()), Err(Error::ConstructorError(ConstructorError::OutputNotModifiable))));

        let open = PSKT::<Creator>::default().inputs_modifiable().outputs_modifiable().constructor();
        let inputs_closed = open.clone().no_more_inputs().output(Output::default()).unwrap();
        assert_eq!((inputs_closed.inputs.len(), inputs_closed.global.input_count), (0, 0));
        assert_eq!((inputs_closed.outputs.len(), inputs_closed.global.output_count), (1, 1));
        assert!(matches!(inputs_closed.input(Input::default()), Err(Error::ConstructorError(ConstructorError::InputNotModifiable))));

        let outputs_closed = open.no_more_outputs().input(Input::default()).unwrap();
        assert_eq!((outputs_closed.inputs.len(), outputs_closed.global.input_count), (1, 1));
        assert_eq!((outputs_closed.outputs.len(), outputs_closed.global.output_count), (0, 0));
        assert!(matches!(
            outputs_closed.output(Output::default()),
            Err(Error::ConstructorError(ConstructorError::OutputNotModifiable))
        ));
    }

    #[test]
    fn combiner_rejects_additions_to_closed_proposals_in_either_order() {
        let base = PSKT::<Creator>::default()
            .inputs_modifiable()
            .outputs_modifiable()
            .constructor()
            .input(Input::default())
            .unwrap()
            .output(Output::default())
            .unwrap();
        let extra_input = base.clone().input(Input::default()).unwrap().combiner();
        let inputs_closed = base.clone().no_more_inputs().combiner();
        assert!(matches!(inputs_closed.clone() + extra_input.clone(), Err(CombineError::InputNotModifiable)));
        assert!(matches!(extra_input + inputs_closed, Err(CombineError::InputNotModifiable)));

        let extra_output = base.clone().output(Output::default()).unwrap().combiner();
        let outputs_closed = base.no_more_outputs().combiner();
        assert!(matches!(outputs_closed.clone() + extra_output.clone(), Err(CombineError::OutputNotModifiable)));
        assert!(matches!(extra_output + outputs_closed, Err(CombineError::OutputNotModifiable)));
    }

    #[test]
    fn combiner_allows_extension_of_open_proposals_and_merges_closed_metadata() {
        let base = PSKT::<Creator>::default().outputs_modifiable().constructor().output(Output::default()).unwrap();
        let extra = Output { amount: 42, ..Output::default() };
        let longer = base.clone().output(extra).unwrap().no_more_outputs().combiner();
        let combined = (base.combiner() + longer.clone()).unwrap();
        assert_eq!((combined.outputs.len(), combined.global.output_count), (2, 2));
        assert_eq!(combined.outputs[1].amount, 42);
        assert!(!combined.global.outputs_modifiable);

        let mut with_metadata = longer.inner_pskt.clone();
        with_metadata.outputs[0].redeem_script = Some(vec![1]);
        let combined = (longer + PSKT::<Combiner>::from(with_metadata)).unwrap();
        assert_eq!(combined.outputs[0].redeem_script.as_deref(), Some([1].as_slice()));
        assert!(!combined.global.outputs_modifiable);
    }

    #[test]
    fn uses_fallback_only_when_no_input_requires_a_lock_time() {
        let fallback = LOCK_TIME_THRESHOLD + 100;
        for (min_times, configured_fallback, expected) in [
            (vec![], Some(fallback), fallback),
            (vec![None, None], Some(fallback), fallback),
            (vec![None, Some(fallback - 10), Some(fallback - 20)], Some(fallback), fallback - 10),
            (vec![None], None, 0),
        ] {
            let mut creator = PSKT::<Creator>::default().inputs_modifiable();
            if let Some(lock_time) = configured_fallback {
                creator = creator.fallback_lock_time(lock_time);
            }
            let pskt = min_times.into_iter().fold(creator.constructor(), |pskt, min_time| {
                pskt.input(InputBuilder::default().min_time(min_time).build().unwrap()).unwrap()
            });
            assert_eq!(pskt.determine_lock_time(), expected);
        }
    }

    #[test]
    fn client_input_keeps_fallback_lock_time_effective() {
        let outpoint: kaspa_consensus_client::TransactionOutpoint = TransactionOutpoint::default().into();
        let utxo = kaspa_consensus_client::UtxoEntry {
            address: None,
            outpoint: outpoint.clone(),
            amount: 1000,
            script_public_key: ScriptPublicKey::new(0, vec![0x51].into()),
            block_daa_score: 10,
            is_coinbase: false,
        };
        let input = kaspa_consensus_client::TransactionInput::new(outpoint, None, 42, 0, Some(utxo.into()));
        let fallback = LOCK_TIME_THRESHOLD + 100;
        let tx = PSKT::<Creator>::default()
            .inputs_modifiable()
            .fallback_lock_time(fallback)
            .constructor()
            .input(input.try_into().unwrap())
            .unwrap()
            .unsigned_tx();

        assert_eq!(tx.lock_time, fallback);
        assert_eq!(tx.inputs[0].sequence, 42);
    }

    #[test]
    fn reconstructs_populated_transaction_with_its_original_timing() {
        let inputs: Vec<_> = [u64::MAX, 42]
            .into_iter()
            .enumerate()
            .map(|(index, sequence)| {
                TransactionInput::new(TransactionOutpoint::new(Hash::from_bytes([1; 32]), index as u32), vec![], sequence, 0)
            })
            .collect();
        let script = ScriptPublicKey::new(0, vec![0x51].into());
        let entry = UtxoEntry::new(1000, script.clone(), 10, false);
        let original = Transaction::new(
            TX_VERSION,
            inputs.clone(),
            vec![TransactionOutput::new(1500, script)],
            LOCK_TIME_THRESHOLD + 100,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        );
        let inner = Inner::try_from((original.clone(), inputs.iter().map(|input| (input, &entry)).collect::<Vec<_>>())).unwrap();
        let reconstructed = PSKT::<Signer>::from(inner).unsigned_tx();

        assert_eq!(reconstructed.lock_time, original.lock_time);
        assert_eq!(reconstructed.inputs.iter().map(|input| input.sequence).collect::<Vec<_>>(), [u64::MAX, 42]);
        assert_eq!(reconstructed.id(), original.id());
    }

    fn transaction(input_amount: Option<u64>, output_amount: u64) -> Inner {
        let script_public_key = ScriptPublicKey::from_vec(0, vec![]);
        Inner {
            inputs: vec![Input {
                utxo_entry: input_amount.map(|amount| UtxoEntry::new(amount, script_public_key.clone(), 0, false)),
                ..Default::default()
            }],
            outputs: vec![OutputBuilder::default().amount(output_amount).script_public_key(script_public_key).build().unwrap()],
            ..Default::default()
        }
    }

    fn finalized(inner: Inner) -> PSKT<Extractor> {
        PSKT::<Finalizer>::from(inner)
            .finalize_sync(|inner| Ok::<_, &'static str>(vec![vec![0]; inner.inputs.len()]))
            .unwrap()
            .extractor()
            .unwrap()
    }

    #[test]
    fn extraction_rejects_invalid_mass_inputs_before_script_validation() {
        let mut no_inputs = transaction(Some(1_000), 500);
        no_inputs.inputs.clear();
        for (inner, expected) in [
            (transaction(Some(1_000), 0), ExtractError::ZeroOutputAmount(0)),
            (transaction(Some(0), 500), ExtractError::ZeroInputAmount(0)),
            (transaction(None, 500), ExtractError::MissingUtxoEntry(MissingUtxoEntry(0))),
            (no_inputs, ExtractError::NoInputs),
        ] {
            // Invalid imported PSKTs bypass the finalizer's UTXO checks.
            let mut inner = inner;
            for input in &mut inner.inputs {
                input.final_script_sig = Some(vec![0]);
            }
            let pskt = PSKT::<Extractor>::from(inner);
            assert_eq!(pskt.clone().extract_tx_unchecked(&MAINNET_PARAMS).unwrap_err(), expected);
            assert_eq!(pskt.extract_tx(&MAINNET_PARAMS).unwrap_err(), expected);
        }
    }

    #[test]
    fn unchecked_extraction_retains_storage_mass_for_positive_amounts() {
        let tx = finalized(transaction(Some(1_000), 500)).extract_tx_unchecked(&MAINNET_PARAMS).unwrap();
        assert_eq!(tx.tx.mass(), 1_000_000_000);
    }

    fn multi_unit_transaction(input_amount: u64, output_count: usize) -> Inner {
        use kaspa_txscript::opcodes::codes::OpDrop;

        // Consume the finalizer's OP_FALSE and finish with one true stack item.
        let mut script = vec![OpDrop];
        script.extend([OpTrue, OpDrop].repeat(49));
        script.push(OpTrue);
        let script_public_key = ScriptPublicKey::from_vec(0, script);
        assert_eq!(script_public_key.plurality(), 2);
        Inner {
            inputs: (0..2)
                .map(|index| Input {
                    previous_outpoint: TransactionOutpoint::new(TransactionId::from_bytes([1; 32]), index),
                    utxo_entry: Some(UtxoEntry::new(input_amount, script_public_key.clone(), 0, false)),
                    ..Default::default()
                })
                .collect(),
            outputs: (0..output_count)
                .map(|_| Output {
                    amount: input_amount * (2 / output_count as u64),
                    script_public_key: ScriptPublicKey::from_vec(0, vec![OpTrue]),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn extraction_rejects_zero_input_mean_for_positive_multi_unit_inputs() {
        let pskt = finalized(multi_unit_transaction(1, 2));
        assert_eq!(pskt.clone().extract_tx_unchecked(&MAINNET_PARAMS).unwrap_err(), ExtractError::ZeroInputMean);
        assert_eq!(pskt.extract_tx(&MAINNET_PARAMS).unwrap_err(), ExtractError::ZeroInputMean);
    }

    #[test]
    fn extraction_preserves_harmonic_and_positive_mean_multi_unit_cases() {
        for (input_amount, output_count) in [(1, 1), (2, 2)] {
            let pskt = finalized(multi_unit_transaction(input_amount, output_count));
            let unchecked = pskt.clone().extract_tx_unchecked(&MAINNET_PARAMS).unwrap();
            let checked = pskt.extract_tx(&MAINNET_PARAMS).unwrap();
            assert_eq!(checked.tx.mass(), unchecked.tx.mass());
            assert_eq!(checked.tx.inputs.len(), 2);
        }
    }

    #[test]
    fn extraction_rejects_overflowing_arithmetic_input_sum() {
        let pskt = finalized(multi_unit_transaction(u64::MAX, 2));
        assert_eq!(pskt.clone().extract_tx_unchecked(&MAINNET_PARAMS).unwrap_err(), ExtractError::InputAmountOverflow);
        assert_eq!(pskt.extract_tx(&MAINNET_PARAMS).unwrap_err(), ExtractError::InputAmountOverflow);
    }
}
