pub mod errors;
#[cfg(test)]
mod pq_payment_tests;
pub mod tx_validation_in_header_context;
pub mod tx_validation_in_isolation;
pub mod tx_validation_in_utxo_context;
use std::sync::Arc;

use kaspa_txscript::{
    SigCacheKey,
    caches::{Cache, TxScriptCacheCounters},
};

use kaspa_consensus_core::{KType, mass::MassCalculator, pq_payment::PqPaymentContext};

#[derive(Clone)]
pub struct TransactionValidator {
    max_tx_inputs: usize,
    max_tx_outputs: usize,
    max_signature_script_len: usize,
    max_script_public_key_len: usize,
    coinbase_payload_script_public_key_max_len: u8,
    coinbase_maturity: u64,
    ghostdag_k: KType,
    sig_cache: Cache<SigCacheKey, bool>,
    pq_payment_context: Option<PqPaymentContext>,

    pub(crate) mass_calculator: MassCalculator,
}

impl TransactionValidator {
    pub(crate) fn requires_committed_pq_mass(&self) -> bool {
        self.pq_payment_context.is_some()
    }

    /// Chain-only compatibility adapter for ML-DSA-44.
    pub fn with_pq_chain_id(self, chain_id: Option<[u8; 32]>) -> Self {
        self.with_pq_payment_context(chain_id.map(PqPaymentContext::legacy_44))
    }

    /// Enable strict PQ rules for the selected profile.
    pub fn with_pq_payment_context(mut self, context: Option<PqPaymentContext>) -> Self {
        self.pq_payment_context = context;
        self
    }

    pub fn new(
        max_tx_inputs: usize,
        max_tx_outputs: usize,
        max_signature_script_len: usize,
        max_script_public_key_len: usize,
        coinbase_payload_script_public_key_max_len: u8,
        coinbase_maturity: u64,
        ghostdag_k: KType,
        counters: Arc<TxScriptCacheCounters>,
        mass_calculator: MassCalculator,
    ) -> Self {
        Self {
            max_tx_inputs,
            max_tx_outputs,
            max_signature_script_len,
            max_script_public_key_len,
            coinbase_payload_script_public_key_max_len,
            coinbase_maturity,
            ghostdag_k,
            sig_cache: Cache::with_counters(10_000, counters),
            pq_payment_context: None,
            mass_calculator,
        }
    }

    pub fn new_for_tests(
        max_tx_inputs: usize,
        max_tx_outputs: usize,
        max_signature_script_len: usize,
        max_script_public_key_len: usize,
        coinbase_payload_script_public_key_max_len: u8,
        coinbase_maturity: u64,
        ghostdag_k: KType,
        counters: Arc<TxScriptCacheCounters>,
    ) -> Self {
        Self {
            max_tx_inputs,
            max_tx_outputs,
            max_signature_script_len,
            max_script_public_key_len,
            coinbase_payload_script_public_key_max_len,
            coinbase_maturity,
            ghostdag_k,
            sig_cache: Cache::with_counters(10_000, counters),
            pq_payment_context: None,
            mass_calculator: MassCalculator::new(0, 0, 0, 0),
        }
    }
}
