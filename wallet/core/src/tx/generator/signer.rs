//!
//! Transaction signing trait and generic signer implementations..
//!

use crate::imports::*;
use kaspa_addresses::Version;
use kaspa_bip32::PrivateKey;
use kaspa_consensus_core::{sign::sign_with_multiple_v2, tx::SignableTransaction};

pub trait SignerT: Send + Sync + 'static {
    fn try_sign(&self, transaction: SignableTransaction, addresses: &[Address]) -> Result<SignableTransaction>;

    /// Signs the transaction with optional full signing requirement.
    /// If `require_fully_signed` is false, allows partial signing (useful for stealth inputs).
    fn try_sign_partial(
        &self,
        transaction: SignableTransaction,
        addresses: &[Address],
        require_fully_signed: bool,
    ) -> Result<SignableTransaction>;
}

struct Inner {
    keydata: PrvKeyData,
    account: Arc<dyn Account>,
    payment_secret: Option<Secret>,
    keys: Mutex<AHashMap<Address, [u8; 32]>>,
}

pub struct Signer {
    inner: Arc<Inner>,
}

impl Signer {
    pub fn new(account: Arc<dyn Account>, keydata: PrvKeyData, payment_secret: Option<Secret>) -> Self {
        Self { inner: Arc::new(Inner { keydata, account, payment_secret, keys: Mutex::new(AHashMap::new()) }) }
    }

    fn ingest(&self, addresses: &[Address]) -> Result<()> {
        let mut keys = self.inner.keys.lock().unwrap();
        // skip address that are already present in the key map
        let addresses = addresses.iter().filter(|a| !keys.contains_key(a)).collect::<Vec<_>>();
        if !addresses.is_empty() {
            // let account = self.inner.account.clone().as_derivation_capable().expect("expecting derivation capable account");
            // let (receive, change) = account.derivation().addresses_indexes(&addresses)?;
            // let private_keys = account.create_private_keys(&self.inner.keydata, &self.inner.payment_secret, &receive, &change)?;
            let private_keys = self.inner.account.clone().create_address_private_keys(
                &self.inner.keydata,
                &self.inner.payment_secret,
                addresses.as_slice(),
            )?;
            for (address, private_key) in private_keys {
                keys.insert(address.clone(), private_key.to_bytes());
            }
        }

        Ok(())
    }
}

impl SignerT for Signer {
    fn try_sign(&self, mutable_tx: SignableTransaction, addresses: &[Address]) -> Result<SignableTransaction> {
        self.try_sign_partial(mutable_tx, addresses, true)
    }

    fn try_sign_partial(
        &self,
        mutable_tx: SignableTransaction,
        addresses: &[Address],
        require_fully_signed: bool,
    ) -> Result<SignableTransaction> {
        reject_pq_classical_fallback(&mutable_tx)?;
        self.ingest(addresses)?;

        let keys = self.inner.keys.lock().unwrap();
        let mut keys_for_signing = addresses.iter().filter_map(|address| keys.get(address).copied()).collect::<Vec<_>>();
        // TODO - refactor for multisig
        let signed = sign_with_multiple_v2(mutable_tx, &keys_for_signing);
        let signable_tx = if require_fully_signed { signed.fully_signed()? } else { signed.unwrap() };
        keys_for_signing.zeroize();
        Ok(signable_tx)
    }
}

// ---

struct KeydataSignerInner {
    keys: HashMap<Address, [u8; 32]>,
}

pub struct KeydataSigner {
    inner: Arc<KeydataSignerInner>,
}

impl KeydataSigner {
    pub fn new(keydata: Vec<(Address, secp256k1::SecretKey)>) -> Self {
        let keys = keydata.into_iter().map(|(address, key)| (address, key.to_bytes())).collect();
        Self { inner: Arc::new(KeydataSignerInner { keys }) }
    }
}

impl SignerT for KeydataSigner {
    fn try_sign(&self, mutable_tx: SignableTransaction, addresses: &[Address]) -> Result<SignableTransaction> {
        self.try_sign_partial(mutable_tx, addresses, true)
    }

    fn try_sign_partial(
        &self,
        mutable_tx: SignableTransaction,
        addresses: &[Address],
        require_fully_signed: bool,
    ) -> Result<SignableTransaction> {
        reject_pq_classical_fallback(&mutable_tx)?;
        let mut keys_for_signing = addresses.iter().filter_map(|address| self.inner.keys.get(address).copied()).collect::<Vec<_>>();
        // TODO - refactor for multisig
        let signed = sign_with_multiple_v2(mutable_tx, &keys_for_signing);
        let signable_tx = if require_fully_signed { signed.fully_signed()? } else { signed.unwrap() };
        keys_for_signing.zeroize();
        Ok(signable_tx)
    }
}

pub(super) fn reject_pq_classical_fallback(transaction: &SignableTransaction) -> Result<()> {
    if transaction.entries.iter().flatten().any(|entry| {
        kaspa_txscript::script_class::ScriptClass::from_script(&entry.script_public_key)
            == kaspa_txscript::script_class::ScriptClass::PubKeyMLDSAHash
    }) {
        return Err(Error::Custom("compact PQ inputs require the ordinary PQ signer".into()));
    }
    Ok(())
}

/// Ordinary PQ signer. W supplies owned reconstructed payment keys; persistence,
/// confirmation and submission remain with W. Optional displayed address hints
/// are checked for their profile; authoritative ownership comes from the supplied
/// prevout commitments and owned keys. The caller must obtain current prevouts
/// from its selected node and establish node identity/readiness before calling.
pub struct PqPaymentSigner {
    profile: kaspa_consensus_core::config::params::PqProfile,
    keys: HashMap<[u8; 32], kaspa_mldsa::PaymentKey>,
}

impl PqPaymentSigner {
    pub fn new(chain_id: [u8; 32], keys: Vec<kaspa_mldsa::PaymentKey>) -> Result<Self> {
        let profile = kaspa_consensus_core::config::params::PqProfile::compiled_from_chain_id(&chain_id)
            .ok_or_else(|| Error::Custom("unsupported PQ signing profile".into()))?;
        let mut owned = HashMap::new();
        for key in keys {
            if key.suite() != profile.payment_suite() {
                return Err(Error::Custom("payment key suite does not match the signing profile".into()));
            }
            let commitment = kaspa_mldsa::payment_commitment_for_suite(profile.payment_suite(), key.public_key().as_bytes())
                .map_err(|e| Error::Custom(e.to_string()))?;
            if owned.insert(commitment, key).is_some() {
                return Err(Error::Custom("duplicate PQ payment key".into()));
            }
        }
        Ok(Self { profile, keys: owned })
    }
}

impl SignerT for PqPaymentSigner {
    fn try_sign(&self, mut transaction: SignableTransaction, addresses: &[Address]) -> Result<SignableTransaction> {
        use kaspa_consensus_core::hashing::sighash::{SigHashReusedValuesUnsync, pq_payment_signing_message_with_context};
        use kaspa_txscript::{TxScriptEngine, caches::Cache, extract_pq_commitment, pq_signature_script_for_suite};
        let context = kaspa_consensus_core::pq_payment::PqPaymentContext::from_profile(self.profile);

        if transaction.entries.len() != transaction.tx.inputs.len()
            || transaction.entries.iter().any(Option::is_none)
            || addresses
                .iter()
                .any(|a| a.prefix != self.profile.prefix() || a.version != Version::PubKeyMLDSAHash || a.payload.len() != 32)
        {
            return Err(Error::Custom("missing or inconsistent PQ input context".into()));
        }
        let mut commitments = Vec::with_capacity(transaction.entries.len());
        for entry in transaction.entries.iter().flatten() {
            let commitment = extract_pq_commitment(&entry.script_public_key).map_err(|e| Error::Custom(e.to_string()))?;
            if !self.keys.contains_key(&commitment) {
                return Err(Error::Custom("missing owned PQ payment key".into()));
            }
            commitments.push(commitment);
        }
        let calculator = crate::tx::MassCalculator::new(&self.profile.params());
        // Qualify the exact full-witness resource shape before signing payload
        // bytes. These placeholders are overwritten below and never returned.
        for input in &mut transaction.tx.inputs {
            input.signature_script = vec![0; context.suite().witness_len()];
        }
        calculator.assess_pq_transaction(&transaction.as_verifiable())?;
        for (index, commitment) in commitments.iter().enumerate() {
            let message = pq_payment_signing_message_with_context(&transaction.as_verifiable(), index, context)
                .map_err(|e| Error::Custom(e.to_string()))?;
            let key = &self.keys[commitment];
            let signature = key.sign(&message).map_err(|e| Error::Custom(e.to_string()))?;
            transaction.tx.inputs[index].signature_script =
                pq_signature_script_for_suite(context.suite(), signature.as_bytes(), key.public_key().as_bytes())
                    .map_err(|e| Error::Custom(e.to_string()))?;
        }
        transaction.tx.finalize();
        let assessment = calculator.assess_pq_transaction(&transaction.as_verifiable())?;
        transaction.tx.set_mass(assessment.contextual_masses.storage_mass);
        transaction.calculated_fee = Some(assessment.fee);
        transaction.calculated_non_contextual_masses = Some(assessment.non_contextual_masses);
        {
            let populated = transaction.as_verifiable();
            let reused = SigHashReusedValuesUnsync::new();
            let cache = Cache::new(0);
            for (index, input) in transaction.tx.inputs.iter().enumerate() {
                let entry = transaction.entries[index].as_ref().expect("checked above");
                TxScriptEngine::from_transaction_input(&populated, input, index, entry, &reused, &cache)
                    .with_pq_payment_context(Some(context))
                    .execute()
                    .map_err(|e| Error::Custom(e.to_string()))?;
            }
        }
        Ok(transaction)
    }

    fn try_sign_partial(
        &self,
        transaction: SignableTransaction,
        addresses: &[Address],
        require_fully_signed: bool,
    ) -> Result<SignableTransaction> {
        if !require_fully_signed {
            return Err(Error::Custom("partial PQ payment signing is unsupported".into()));
        }
        self.try_sign(transaction, addresses)
    }
}
