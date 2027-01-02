//!
//! Typed compact PQ payment keys (P1-04): a bounded inventory of independently generated keys inside the existing
//! encrypted wallet payload, their verified backup coverage and their allocation to one logical operation each.
//!
//! Core's payment contract selects one suite per chain. The encrypted v1 seed is reconstructed under that
//! suite and checked against the retained commitment. A supported root uses a separate derivation descriptor.
//!
//! A batch is committed **uncovered**. It becomes covered only after an exported artifact was imported into an
//! isolated profile and found to hold exactly this batch ([`Coverage`]), and the user separately acknowledged keeping
//! that artifact outside this device ([`Custody`]). Only keys of covered batches are allocated, and an allocation is
//! durable before its destination is returned.
//!

use crate::imports::*;
use kaspa_addresses::{PaymentSuite, Version};
use kaspa_consensus_core::config::params::PqProfile;
use kaspa_mldsa::{PAYMENT_SEED_LEN, PaymentKey, payment_commitment_for_suite};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

pub use crate::storage::payment_root::{PaymentRoot, RootCoverage, RootMode, SlotAssociation};

fn mldsa(err: kaspa_mldsa::MlDsaError) -> Error {
    Error::custom(format!("payment key: {err}"))
}

/// Material kind `ml-dsa-seed`.
pub const MATERIAL_ML_DSA_SEED: u8 = 1;
/// Keys in one generated batch.
pub const MAX_BATCH_KEYS: usize = 64;
/// Retained keys in one wallet. Receive, change and payout share this finite budget; it is not a promised number of
/// payments. Allocated and retired keys are never removed; generation stops here instead. The native encrypted
/// snapshot and CLI continuation fixtures are used to qualify growth from the original 1024-key envelope.
pub const MAX_INVENTORY_KEYS: usize = 2048;
/// Payment operation records in one wallet, resolved ones included: they keep the original signed bytes for reorgs
/// and are never dropped to make room. At the limit new payments stop (existing ones can still be resumed, reconciled
/// and cancelled). The serialized shape and full encrypted LocalStore have separate measurement fixtures; neither
/// this count nor the fixture byte budget is a universal bound on every possible imported wallet.
pub const MAX_OPERATIONS: usize = 2048;

/// Admission capacity derived from the retained inventory, never separately persisted. These are finite product
/// limits, not deserialization bounds: an older reader may parse a larger inventory written by a newer release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PaymentCapacity {
    pub keys: usize,
    pub key_limit: usize,
    pub payments: usize,
    pub payment_limit: usize,
    pub covered_fresh_receive: usize,
    pub covered_fresh_change: usize,
    pub covered_fresh_payout: usize,
    pub unresolved_payments: usize,
    pub restored_payments: usize,
}

impl PaymentCapacity {
    pub fn remaining_keys(&self) -> usize {
        self.key_limit.saturating_sub(self.keys)
    }

    pub fn remaining_payments(&self) -> usize {
        self.payment_limit.saturating_sub(self.payments)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyRole {
    Receive,
    Change,
    /// a deliberately configured mining payout destination; may receive many rewards
    Payout,
    /// a root slot reconstructed during recovery whose earlier role is unknown; owned and watched, never fresh
    Recovered,
}

#[derive(Clone, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "state", content = "operation")]
pub enum KeyState {
    /// never handed out
    Fresh,
    /// reserved for one logical operation; its destination may have been exposed
    Allocated(String),
    /// restored from a backup that cannot know whether it was handed out later: owned and watched, never fresh again
    Retired,
}

/// One independently generated payment key.
#[derive(Clone, BorshSerialize, BorshDeserialize)]
pub struct PaymentKeyRecord {
    pub material: u8,
    pub version: u8,
    pub suite: u8,
    /// boxed: moving or reallocating records moves the pointer, never copies of the seed
    seed: Box<[u8; PAYMENT_SEED_LEN]>,
    pub commitment: [u8; 32],
    pub role: KeyRole,
    pub batch: u32,
    pub(crate) state: KeyState,
}

impl std::fmt::Debug for PaymentKeyRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaymentKeyRecord")
            .field("commitment", &self.commitment.as_slice().to_hex())
            .field("role", &self.role)
            .field("batch", &self.batch)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Drop for PaymentKeyRecord {
    fn drop(&mut self) {
        self.seed.zeroize();
    }
}

impl PaymentKeyRecord {
    fn new(key: &PaymentKey, role: KeyRole, batch: u32) -> Result<Self> {
        if key.seed().len() != PAYMENT_SEED_LEN {
            return Err(Error::custom("payment key seed has an unexpected length"));
        }
        let suite = key.suite();
        let commitment = payment_commitment_for_suite(suite, key.public_key().as_bytes()).map_err(mldsa)?;
        // written straight into its heap slot: no stack copy of the seed
        let mut seed = Box::new([0u8; PAYMENT_SEED_LEN]);
        seed.copy_from_slice(key.seed());
        Ok(Self {
            material: MATERIAL_ML_DSA_SEED,
            version: suite.material_version(),
            suite: suite.suite_byte(),
            seed,
            commitment,
            role,
            batch,
            state: KeyState::Fresh,
        })
    }

    pub fn state(&self) -> &KeyState {
        &self.state
    }

    /// Whether this record holds exactly `seed` (a root-derived child is checked against its derivation).
    pub(crate) fn has_seed(&self, seed: &[u8; PAYMENT_SEED_LEN]) -> bool {
        self.seed.as_slice() == seed.as_slice()
    }

    fn check_material(&self, profile: PqProfile) -> Result<()> {
        let suite = profile.payment_suite();
        if (self.material, self.version, self.suite) != (MATERIAL_ML_DSA_SEED, suite.material_version(), suite.suite_byte()) {
            return Err(Error::custom(format!(
                "unsupported payment key material kind {} version {} suite {}",
                self.material, self.version, self.suite
            )));
        }
        Ok(())
    }

    /// The chain selects the suite. The record alone cannot select a signing algorithm.
    pub fn reconstruct(&self, chain: &[u8; 32]) -> Result<PaymentKey> {
        let profile = profile_for_chain(chain)?;
        self.check_material(profile)?;
        let suite = profile.payment_suite();
        let key = PaymentKey::from_seed_for_suite(suite, self.seed.as_slice()).map_err(mldsa)?;
        if payment_commitment_for_suite(suite, key.public_key().as_bytes()).map_err(mldsa)? != self.commitment {
            return Err(Error::custom(format!("payment key {} does not match its commitment", self.commitment.as_slice().to_hex())));
        }
        Ok(key)
    }

    /// The compact PQ destination of this key on `chain`.
    pub fn address(&self, chain: &[u8; 32]) -> Result<Address> {
        let profile = profile_for_chain(chain)?;
        self.check_material(profile)?;
        Ok(Address::new(profile.prefix(), Version::PubKeyMLDSAHash, &self.commitment))
    }

    /// Everything but the seed and the state: what a backup must reproduce exactly.
    fn identity(&self) -> impl Iterator<Item = u8> + '_ {
        [self.material, self.version, self.suite, self.role as u8].into_iter().chain(self.commitment).chain(self.batch.to_le_bytes())
    }
}

/// The original controlled pilot profile, retained for existing fixtures and callers that explicitly need it.
/// Runtime wallet selection uses Core's closed `PqProfile` resolver with the wallet's exact `NetworkId`.
pub fn pq_profile() -> kaspa_consensus_core::config::params::Params {
    kaspa_consensus_core::config::params::pq_devnet_params()
}

/// The prefix of an explicitly supported chain. Existing batches and backups retain their original chain binding.
pub fn prefix_for_chain(chain: &[u8; 32]) -> Result<Prefix> {
    Ok(profile_for_chain(chain)?.prefix())
}

fn profile_for_chain(chain: &[u8; 32]) -> Result<PqProfile> {
    PqProfile::from_chain_id(chain).ok_or_else(|| Error::custom(format!("unsupported payment chain {}", chain.as_slice().to_hex())))
}

/// An exported artifact that was imported into an isolated profile and held exactly this batch.
#[derive(Clone, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
pub struct Coverage {
    /// SHA-256 of the exact exported bytes
    pub artifact_sha256: [u8; 32],
    pub verified_at_ms: u64,
    pub custody: Option<Custody>,
}

/// The user's statement that the verified artifact is kept outside this device. Not verified by the wallet.
#[derive(Clone, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
pub struct Custody {
    pub statement: String,
    pub at_ms: u64,
}

#[derive(Clone, Debug, BorshSerialize, BorshDeserialize)]
pub struct KeyBatch {
    pub id: u32,
    /// chain ID the batch's destinations belong to
    pub chain: [u8; 32],
    /// [`PaymentKeyInventory::batch_digest`] at generation; the batch is immutable
    pub(crate) digest: [u8; 32],
    pub(crate) coverage: Option<Coverage>,
}

impl KeyBatch {
    pub fn digest(&self) -> &[u8; 32] {
        &self.digest
    }

    pub fn coverage(&self) -> Option<&Coverage> {
        self.coverage.as_ref()
    }

    pub fn is_covered(&self) -> bool {
        self.coverage.as_ref().is_some_and(|c| c.custody.is_some())
    }
}

/// The wallet's payment keys. Stored inside the encrypted payload.
#[derive(Clone, Debug, Default, BorshSerialize, BorshDeserialize)]
pub struct PaymentKeyInventory {
    pub(crate) batches: Vec<KeyBatch>,
    pub(crate) keys: Vec<PaymentKeyRecord>,
    /// ordinary payment operations (P1-05), the authority for their input and change reservations
    pub(crate) operations: Vec<PaymentOperation>,
    /// this profile's local retry scope: every operation id is `<scope>-<sequence>`; a restore starts a new scope
    pub(crate) retry_scope: u64,
    pub(crate) next_operation: u64,
    /// each submitted operation's place on the selected chain (payload version 3; a version 2 payload reads with none)
    pub(crate) chain: Vec<OperationChain>,
    /// the PQ root this inventory derives keys from, if any (payload version 4; older payloads read with none)
    pub(crate) root: Option<PaymentRoot>,
}

/// The operation as payload versions 2 to 4 stored it, before the bounded source address.
#[derive(Clone, Debug, BorshSerialize, BorshDeserialize)]
pub(crate) struct PaymentOperationV4 {
    pub id: String,
    pub chain: [u8; 32],
    pub destination: String,
    pub amount: u64,
    pub sweep: bool,
    pub from: Vec<([u8; 32], u32)>,
    pub max_fee: u64,
    pub state: OperationState,
    pub inputs: Vec<ReservedInput>,
    pub change: Option<([u8; 32], u64)>,
    pub fee: u64,
    pub transaction: Option<kaspa_consensus_core::tx::Transaction>,
    pub attempts: u32,
    pub restored: bool,
}

impl From<PaymentOperationV4> for PaymentOperation {
    fn from(v4: PaymentOperationV4) -> Self {
        let PaymentOperationV4 {
            id,
            chain,
            destination,
            amount,
            sweep,
            from,
            max_fee,
            state,
            inputs,
            change,
            fee,
            transaction,
            attempts,
            restored,
        } = v4;
        Self {
            id,
            chain,
            destination,
            amount,
            sweep,
            from,
            max_fee,
            state,
            inputs,
            change,
            fee,
            transaction,
            attempts,
            restored,
            source: None,
        }
    }
}

impl From<&PaymentOperation> for PaymentOperationV4 {
    fn from(op: &PaymentOperation) -> Self {
        Self {
            id: op.id.clone(),
            chain: op.chain,
            destination: op.destination.clone(),
            amount: op.amount,
            sweep: op.sweep,
            from: op.from.clone(),
            max_fee: op.max_fee,
            state: op.state.clone(),
            inputs: op.inputs.clone(),
            change: op.change,
            fee: op.fee,
            transaction: op.transaction.clone(),
            attempts: op.attempts,
            restored: op.restored,
        }
    }
}

/// The inventory as payload version 4 stored it, before operation source addresses.
#[derive(BorshDeserialize)]
pub(crate) struct PaymentKeyInventoryV4 {
    batches: Vec<KeyBatch>,
    keys: Vec<PaymentKeyRecord>,
    operations: Vec<PaymentOperationV4>,
    retry_scope: u64,
    next_operation: u64,
    chain: Vec<OperationChain>,
    root: Option<PaymentRoot>,
}

impl From<PaymentKeyInventoryV4> for PaymentKeyInventory {
    fn from(v4: PaymentKeyInventoryV4) -> Self {
        let PaymentKeyInventoryV4 { batches, keys, operations, retry_scope, next_operation, chain, root } = v4;
        Self {
            batches,
            keys,
            operations: operations.into_iter().map(PaymentOperation::from).collect(),
            retry_scope,
            next_operation,
            chain,
            root,
        }
    }
}

/// The inventory as payload version 3 stored it, before the optional root.
#[derive(BorshDeserialize)]
pub(crate) struct PaymentKeyInventoryV3 {
    batches: Vec<KeyBatch>,
    keys: Vec<PaymentKeyRecord>,
    operations: Vec<PaymentOperationV4>,
    retry_scope: u64,
    next_operation: u64,
    chain: Vec<OperationChain>,
}

impl From<PaymentKeyInventoryV3> for PaymentKeyInventory {
    fn from(v3: PaymentKeyInventoryV3) -> Self {
        let PaymentKeyInventoryV3 { batches, keys, operations, retry_scope, next_operation, chain } = v3;
        Self {
            batches,
            keys,
            operations: operations.into_iter().map(PaymentOperation::from).collect(),
            retry_scope,
            next_operation,
            chain,
            root: None,
        }
    }
}

/// The inventory as payload version 2 stored it, before chain records.
#[derive(BorshDeserialize)]
pub(crate) struct PaymentKeyInventoryV2 {
    batches: Vec<KeyBatch>,
    keys: Vec<PaymentKeyRecord>,
    operations: Vec<PaymentOperationV4>,
    retry_scope: u64,
    next_operation: u64,
}

impl From<PaymentKeyInventoryV2> for PaymentKeyInventory {
    fn from(v2: PaymentKeyInventoryV2) -> Self {
        let PaymentKeyInventoryV2 { batches, keys, operations, retry_scope, next_operation } = v2;
        // V2 has no selected-chain anchors. Never trust its cached Accepted state as current payment proof:
        // retain the exact signed transaction and reservations, but require reconciliation before it is treated as paid.
        // Every operation that may have reached a node gets a chain record with neither an anchor nor an accepting
        // block (none is invented, and a later resubmission adds none): from then on only a selected-chain block that
        // accepts it makes it Accepted, never UTXO evidence alone.
        let mut chain = vec![];
        let mut converted = Vec::with_capacity(operations.len());
        for mut operation in operations {
            if operation.state == OperationState::Accepted {
                operation.state = OperationState::Submitted;
            }
            if matches!(operation.state, OperationState::Submitting | OperationState::Submitted) {
                chain.push(OperationChain { id: operation.id.clone(), anchor: None, accepting_block: None });
            }
            converted.push(PaymentOperation::from(operation));
        }
        Self { batches, keys, operations: converted, retry_scope, next_operation, chain, root: None }
    }
}

/// Wipes every payment key seed (the records also wipe their own seed when dropped).
impl Zeroize for PaymentKeyInventory {
    fn zeroize(&mut self) {
        for key in &mut self.keys {
            key.seed.zeroize();
        }
        if let Some(root) = &mut self.root {
            root.zeroize();
        }
    }
}

impl PaymentKeyInventory {
    /// Reports retained records and currently covered fresh keys without exposing key material or changing state.
    /// Accepted is a cached chain observation, not irreversible finality; reconciliation can reopen it later.
    pub fn capacity(&self) -> PaymentCapacity {
        let mut capacity = PaymentCapacity {
            keys: self.keys.len(),
            key_limit: MAX_INVENTORY_KEYS,
            payments: self.operations.len(),
            payment_limit: MAX_OPERATIONS,
            covered_fresh_receive: 0,
            covered_fresh_change: 0,
            covered_fresh_payout: 0,
            unresolved_payments: 0,
            restored_payments: 0,
        };
        for key in &self.keys {
            if key.state != KeyState::Fresh || !self.batches.iter().any(|batch| batch.id == key.batch && batch.is_covered()) {
                continue;
            }
            match key.role {
                KeyRole::Receive => capacity.covered_fresh_receive += 1,
                KeyRole::Change => capacity.covered_fresh_change += 1,
                KeyRole::Payout => capacity.covered_fresh_payout += 1,
                KeyRole::Recovered => {}
            }
        }
        for operation in &self.operations {
            if matches!(
                operation.state,
                OperationState::Preparing | OperationState::Signed | OperationState::Submitting | OperationState::Submitted
            ) {
                capacity.unresolved_payments += 1;
            }
            capacity.restored_payments += usize::from(operation.restored);
        }
        capacity
    }

    pub fn batches(&self) -> &[KeyBatch] {
        &self.batches
    }

    pub fn keys(&self) -> &[PaymentKeyRecord] {
        &self.keys
    }

    pub fn is_empty(&self) -> bool {
        self.batches.is_empty() && self.keys.is_empty() && self.operations.is_empty() && self.root.is_none()
    }

    pub fn batch(&self, id: u32) -> Result<&KeyBatch> {
        self.batches.iter().find(|b| b.id == id).ok_or_else(|| Error::custom(format!("no payment key batch {id}")))
    }

    fn batch_mut(&mut self, id: u32) -> Result<&mut KeyBatch> {
        self.batches.iter_mut().find(|b| b.id == id).ok_or_else(|| Error::custom(format!("no payment key batch {id}")))
    }

    pub fn batch_keys(&self, id: u32) -> impl Iterator<Item = &PaymentKeyRecord> {
        self.keys.iter().filter(move |k| k.batch == id)
    }

    /// Commits to the batch's chain and its keys' identities, in order.
    pub fn batch_digest(&self, id: u32, chain: &[u8; 32]) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"Qaspa/WalletPaymentKeyBatch/v1");
        hash.update(id.to_le_bytes());
        hash.update(chain);
        for key in self.batch_keys(id) {
            hash.update(key.identity().collect::<Vec<_>>());
        }
        hash.finalize().into()
    }

    /// Generates an uncovered batch of independent keys with Core's key generator. Nothing is exposed.
    pub fn generate_batch(&mut self, chain: &[u8; 32], roles: &[(KeyRole, usize)]) -> Result<u32> {
        let suite = profile_for_chain(chain)?.payment_suite();
        self.generate_batch_with(chain, roles, || PaymentKey::generate_for_suite(suite).map_err(mldsa))
    }

    pub(crate) fn generate_batch_with(
        &mut self,
        chain: &[u8; 32],
        roles: &[(KeyRole, usize)],
        mut generate: impl FnMut() -> Result<PaymentKey>,
    ) -> Result<u32> {
        self.ensure_chain(chain)?;
        if self.root.is_some() {
            return Err(Error::custom(
                "this wallet derives its payment keys from its root; independent random keys are not added to it",
            ));
        }
        let count = roles
            .iter()
            .try_fold(0usize, |count, (_, n)| count.checked_add(*n))
            .ok_or_else(|| Error::custom("payment key batch size overflow"))?;
        if count == 0 || count > MAX_BATCH_KEYS {
            return Err(Error::custom(format!("a payment key batch holds 1 to {MAX_BATCH_KEYS} keys, not {count}")));
        }
        if self.keys.len() + count > MAX_INVENTORY_KEYS {
            return Err(Error::custom(format!(
                "the wallet holds {} retained payment keys (limit {MAX_INVENTORY_KEYS}); new key generation is stopped; existing keys, original payments and backup export remain available",
                self.keys.len()
            )));
        }
        let id = match self.batches.iter().map(|b| b.id).max() {
            Some(id) => id.checked_add(1).ok_or_else(|| Error::custom("payment batch ID exhausted"))?,
            None => 0,
        };
        let suite = profile_for_chain(chain)?.payment_suite();
        let mut seen = self.keys.iter().map(|key| key.commitment).collect::<std::collections::HashSet<_>>();
        let mut keys = Vec::with_capacity(count);
        for (role, n) in roles {
            for _ in 0..*n {
                let key = generate()?;
                if key.suite() != suite {
                    return Err(Error::custom("generated key does not match the selected payment suite"));
                }
                let record = PaymentKeyRecord::new(&key, *role, id)?;
                if !seen.insert(record.commitment) {
                    return Err(Error::custom("duplicate generated payment key"));
                }
                keys.push(record);
            }
        }
        self.keys.extend(keys);
        let digest = self.batch_digest(id, chain);
        self.batches.push(KeyBatch { id, chain: *chain, digest, coverage: None });
        Ok(id)
    }

    /// An inventory belongs to one known chain. Opening another profile never relabels existing keys or originals.
    pub fn ensure_chain(&self, chain: &[u8; 32]) -> Result<()> {
        let profile = profile_for_chain(chain)?;
        if self.batches.iter().any(|batch| &batch.chain != chain)
            || self.operations.iter().any(|op| &op.chain != chain)
            || self.root.as_ref().is_some_and(|root| &root.chain != chain)
        {
            return Err(Error::custom(format!(
                "this wallet retains payment keys or operations of another PQ chain; use its original profile instead of {}",
                chain.as_slice().to_hex()
            )));
        }
        if let Some(root) = &self.root {
            root.context()?;
        }
        for key in &self.keys {
            key.check_material(profile)?;
        }
        Ok(())
    }

    /// In-memory updates preserve the profile even when no key is allocated.
    pub(crate) fn validate_binding(&self) -> Result<()> {
        let chain = self.root.as_ref().map(|root| &root.chain);
        if let Some(chain) =
            chain.or_else(|| self.batches.first().map(|batch| &batch.chain)).or_else(|| self.operations.first().map(|op| &op.chain))
        {
            self.ensure_chain(chain)?;
        } else if !self.keys.is_empty() {
            return Err(Error::custom("unbound payment key inventory"));
        }
        Ok(())
    }

    /// Checks the single-chain binding, material, reconstruction, unique commitments and unchanged batch digests.
    pub fn validate(&self) -> Result<()> {
        self.validate_binding()?;
        let mut seen = std::collections::HashSet::new();
        for key in &self.keys {
            key.reconstruct(&self.batch(key.batch)?.chain)?;
            if !seen.insert(key.commitment) {
                return Err(Error::custom(format!("payment key {} appears twice", key.commitment.as_slice().to_hex())));
            }
        }
        let mut ids = std::collections::HashSet::new();
        for batch in &self.batches {
            if !ids.insert(batch.id) {
                return Err(Error::custom(format!("payment key batch {} appears twice", batch.id)));
            }
            prefix_for_chain(&batch.chain)?;
            if self.batch_digest(batch.id, &batch.chain) != batch.digest {
                return Err(Error::custom(format!("payment key batch {} does not match its digest", batch.id)));
            }
        }
        for op in self.operations.iter().filter(|op| op.holds_inputs()) {
            // A retained original may be resubmitted without signing again. Check the
            // candidate's framing and binding even for an authenticated imported copy.
            if profile_for_chain(&op.chain)?.payment_suite() == PaymentSuite::Mldsa87 {
                let tx = op.transaction.as_ref().ok_or_else(|| Error::custom("signed operation without its transaction"))?;
                op.check_original_inputs(&op.inputs, tx)?;
            }
        }
        if let Some(root) = &self.root {
            root.validate(&self.keys)?;
        }
        Ok(())
    }

    pub fn root(&self) -> Option<&PaymentRoot> {
        self.root.as_ref()
    }

    /// Binds a root to an inventory that has none, on the root's own chain. Nothing is derived or exposed.
    pub(crate) fn set_root(&mut self, root: PaymentRoot) -> Result<()> {
        if self.root.is_some() {
            return Err(Error::custom("this wallet already has a payment root"));
        }
        self.ensure_chain(&root.chain)?;
        root.validate(&self.keys)?;
        self.root = Some(root);
        Ok(())
    }

    /// Adds the root's keys of `slots`, each with its role, as one new uncovered batch, and records each slot's
    /// association. A slot already retained, a recovery slot with another role or a slot outside the range refuses
    /// before anything changes. An ordinary slot at or past the counter moves it past that slot (it never decreases).
    /// The keys are not usable until the root's coverage allows it (A4).
    pub(crate) fn materialize_root_slots(&mut self, slots: &[(u32, KeyRole)]) -> Result<u32> {
        let root = self.root.as_ref().ok_or_else(|| Error::custom("this wallet has no payment root"))?;
        if slots.is_empty() || slots.len() > MAX_BATCH_KEYS {
            return Err(Error::custom(format!("a payment key batch holds 1 to {MAX_BATCH_KEYS} keys, not {}", slots.len())));
        }
        if self.keys.len() + slots.len() > MAX_INVENTORY_KEYS {
            return Err(Error::custom(format!(
                "the wallet holds {} retained payment keys (limit {MAX_INVENTORY_KEYS})",
                self.keys.len()
            )));
        }
        let mut seen = std::collections::HashSet::new();
        for &(slot, role) in slots {
            if slot >= kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_SLOT_COUNT
                || !seen.insert(slot)
                || root.slots.iter().any(|a| a.slot == slot)
                || PaymentRoot::designated_role(slot).is_some_and(|designated| designated != role)
            {
                return Err(Error::custom(format!("payment root slot {slot} cannot be added as a {role:?} key")));
            }
        }
        let (chain, session) = (root.chain, root.session()?);
        let mut keys = Vec::with_capacity(slots.len());
        for &(slot, role) in slots {
            let key = session.child_key(slot).map_err(|e| Error::custom(format!("payment root: {e}")))?;
            keys.push((slot, PaymentKeyRecord::new(&key, role, 0)?));
        }
        if keys.iter().any(|(_, key)| self.find_key(&key.commitment).is_some()) {
            return Err(Error::custom("a derived payment key is already retained"));
        }
        let id = self.batches.iter().map(|b| b.id + 1).max().unwrap_or(0);
        let root = self.root.as_mut().expect("checked above");
        for (slot, key) in &mut keys {
            key.batch = id;
            root.slots.push(SlotAssociation { slot: *slot, commitment: key.commitment });
            if *slot >= root.next_slot {
                root.next_slot = *slot + 1;
            }
        }
        self.keys.extend(keys.into_iter().map(|(_, key)| key));
        let digest = self.batch_digest(id, &chain);
        self.batches.push(KeyBatch { id, chain, digest, coverage: None });
        Ok(id)
    }

    /// Checks that `restored` (decrypted from an artifact) holds batch `id` exactly as this inventory does: the same
    /// digest, the same keys and seeds, each reconstructing to its commitment.
    pub fn verify_restored_batch(&self, id: u32, restored: &PaymentKeyInventory) -> Result<()> {
        let ours = self.batch(id)?;
        let theirs = restored.batch(id)?;
        if (theirs.chain, theirs.digest) != (ours.chain, ours.digest) {
            return Err(Error::custom(format!("the artifact holds a different payment key batch {id}")));
        }
        let (ours_keys, theirs_keys): (Vec<_>, Vec<_>) = (self.batch_keys(id).collect(), restored.batch_keys(id).collect());
        if ours_keys.len() != theirs_keys.len() {
            return Err(Error::custom(format!("the artifact holds {} of {} keys of batch {id}", theirs_keys.len(), ours_keys.len())));
        }
        for (a, b) in ours_keys.iter().zip(&theirs_keys) {
            if a.identity().ne(b.identity()) || a.seed != b.seed {
                return Err(Error::custom(format!(
                    "the artifact holds different material for key {}",
                    a.commitment.as_slice().to_hex()
                )));
            }
            b.reconstruct(&theirs.chain)?;
        }
        if restored.batch_digest(id, &theirs.chain) != theirs.digest {
            return Err(Error::custom(format!("the artifact's batch {id} does not match its digest")));
        }
        Ok(())
    }

    /// Records a verified artifact for batch `id`. `digest` is the batch digest the verification checked: a result
    /// for any other batch content is refused. Replaces an earlier coverage only with a new verified artifact.
    pub fn record_coverage(&mut self, id: u32, digest: &[u8; 32], artifact_sha256: [u8; 32], now_ms: u64) -> Result<()> {
        let batch = self.batch_mut(id)?;
        if &batch.digest != digest {
            return Err(Error::custom(format!("the verified artifact is for a different payment key batch {id}")));
        }
        if batch.coverage.as_ref().is_some_and(|c| c.artifact_sha256 == artifact_sha256) {
            return Ok(()); // the same artifact verified again: keep its custody acknowledgement
        }
        batch.coverage = Some(Coverage { artifact_sha256, verified_at_ms: now_ms, custody: None });
        Ok(())
    }

    /// Records the user's custody statement for the verified artifact `artifact_sha256` of batch `id`.
    pub fn acknowledge_custody(&mut self, id: u32, artifact_sha256: &[u8; 32], statement: &str, now_ms: u64) -> Result<()> {
        if statement.trim().is_empty() {
            return Err(Error::custom("a custody statement is required"));
        }
        let batch = self.batch_mut(id)?;
        match &mut batch.coverage {
            Some(coverage) if &coverage.artifact_sha256 == artifact_sha256 => {
                coverage.custody = Some(Custody { statement: statement.to_string(), at_ms: now_ms });
                Ok(())
            }
            _ => Err(Error::custom(format!(
                "artifact {} is not the verified backup of batch {id}",
                artifact_sha256.as_slice().to_hex()
            ))),
        }
    }

    fn check_reservation_key(&self, index: usize) -> Result<()> {
        let key = &self.keys[index];
        key.reconstruct(&self.batch(key.batch)?.chain)?;
        Ok(())
    }

    /// Reserves a covered key of `role` for `operation`, or returns the key it already holds. The caller must durably
    /// commit before using the destination.
    pub fn reserve(&mut self, role: KeyRole, operation: &str) -> Result<&PaymentKeyRecord> {
        self.validate_binding()?;
        if operation.is_empty() {
            return Err(Error::custom("an operation id is required"));
        }
        // an acknowledged recovery's payout is always the designated recovery payout (slot 2); a payout key configured
        // before (e.g. kept in a backup) stays owned and watched, but is not what `pq payout` hands out any more
        if role == KeyRole::Payout && self.recovery_ready() {
            let index = self.recovery_key(role)?;
            self.check_reservation_key(index)?;
            return Ok(&self.keys[index]);
        }
        let held = KeyState::Allocated(operation.to_string());
        let index = match self.keys.iter().position(|k| k.role == role && k.state == held) {
            Some(index) => {
                self.check_reservation_key(index)?;
                index
            }
            None => {
                let covered: Vec<u32> = self.batches.iter().filter(|b| b.is_covered()).map(|b| b.id).collect();
                let issuing = self.root.as_ref().is_some_and(|root| root.issues_fresh_slots());
                let ordinary = if issuing { self.ordinary_root_keys() } else { Default::default() };
                let index = match self.keys.iter().position(|k| {
                    k.role == role && k.state == KeyState::Fresh && (covered.contains(&k.batch) || ordinary.contains(&k.commitment))
                }) {
                    Some(index) => index,
                    // a covered root derives the next ordinary slot for this role, in the same durable update
                    None if issuing => self.derive_next_root_key(role)?,
                    // an acknowledged recovery reuses the designated recovery key of the role (root wallet plan A6):
                    // it stays non-fresh and shared, never Allocated to one operation
                    None if self.recovery_ready() => {
                        let index = self.recovery_key(role)?;
                        self.check_reservation_key(index)?;
                        return Ok(&self.keys[index]);
                    }
                    None => return Err(self.exhausted(role)),
                };
                self.check_reservation_key(index)?;
                self.keys[index].state = held;
                index
            }
        };
        Ok(&self.keys[index])
    }

    /// Commitments of root keys in ordinary slots: their eligibility is the root's coverage, not a file artifact. The
    /// reusable recovery slots 0, 1 and 2 are never ordinary fresh addresses.
    fn ordinary_root_keys(&self) -> std::collections::HashSet<[u8; 32]> {
        let first = kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_FIRST_FRESH_SLOT;
        self.root.iter().flat_map(|root| root.slots.iter()).filter(|a| a.slot >= first).map(|a| a.commitment).collect()
    }

    /// A recovery-mode root whose owner re-entered the words and acknowledged reusing its recovery addresses.
    pub fn recovery_ready(&self) -> bool {
        self.root.as_ref().is_some_and(|root| root.mode == RootMode::Recovery && root.coverage.is_some())
    }

    /// Refuses a new payment from a recovery-mode root whose reuse is not acknowledged yet; every other wallet passes.
    pub fn check_recovery_acknowledged(&self) -> Result<()> {
        match &self.root {
            Some(root) if root.mode == RootMode::Recovery && !self.recovery_ready() => Err(self.exhausted(KeyRole::Change)),
            _ => Ok(()),
        }
    }

    /// The retained key of the recovery slot designated for `role` (0 receive, 1 change, 2 payout).
    fn recovery_key(&self, role: KeyRole) -> Result<usize> {
        use kaspa_wallet_keys::pq_payment_derivation::*;
        let slot = match role {
            KeyRole::Receive => PQ_ROOT_RECOVERY_RECEIVE_SLOT,
            KeyRole::Change => PQ_ROOT_RECOVERY_CHANGE_SLOT,
            KeyRole::Payout => PQ_ROOT_RECOVERY_PAYOUT_SLOT,
            KeyRole::Recovered => return Err(Error::custom("no recovery slot is designated for a recovered key")),
        };
        let root = self.root.as_ref().ok_or_else(|| Error::custom("this wallet has no payment root"))?;
        let commitment = root.slots.iter().find(|a| a.slot == slot).map(|a| a.commitment);
        commitment
            .and_then(|c| self.keys.iter().position(|k| k.commitment == c && k.role == role))
            .ok_or_else(|| Error::custom(format!("the recovery slot {slot} is not retained; recover the root's whole range first")))
    }

    fn exhausted(&self, role: KeyRole) -> Error {
        match &self.root {
            Some(root) if root.mode == RootMode::Recovery => Error::custom(
                "this wallet's root is in recovery mode: which of its slots were issued after this copy is unknown, so \
                 no fresh address is derived. Its funds stay spendable: `pq root confirm` acknowledges reusing its \
                 recovery receive, change and payout addresses",
            ),
            Some(root) if root.coverage.is_none() => {
                Error::custom("this wallet's root is not confirmed yet: confirm the recovery words before any address is issued")
            }
            _ => Error::PaymentKeysExhausted(role),
        }
    }

    /// Derives the next ordinary root slot as a one-key batch with `role` and returns its index in `keys`.
    fn derive_next_root_key(&mut self, role: KeyRole) -> Result<usize> {
        let slot = self.root.as_ref().map(|root| root.next_slot).unwrap_or_default();
        if slot >= kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_SLOT_COUNT {
            return Err(Error::custom(format!(
                "every ordinary slot of this wallet's root has been issued (slots {}..{}); existing keys and funds stay \
                 spendable: `pq root confirm` continues with the reusable recovery addresses",
                kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_FIRST_FRESH_SLOT,
                kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_SLOT_COUNT - 1
            )));
        }
        self.materialize_root_slots(&[(slot, role)])?;
        Ok(self.keys.len() - 1)
    }

    /// Recovery (root wallet plan A5): retains every supported slot of a recovery-mode root that is not retained yet,
    /// in bounded batches, as owned non-fresh keys: slots 0, 1 and 2 with their designated roles, every other missing
    /// slot as `Recovered` (its earlier role is unknown). Known records stay as they are. Returns the number added.
    pub(crate) fn materialize_root_range(&mut self) -> Result<usize> {
        use kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_SLOT_COUNT;
        let root = self.root.as_ref().ok_or_else(|| Error::custom("this wallet has no payment root"))?;
        if root.mode != RootMode::Recovery {
            return Err(Error::custom("only a recovery-mode root is materialized over its whole range"));
        }
        let retained: std::collections::HashSet<u32> = root.slots.iter().map(|a| a.slot).collect();
        let missing: Vec<(u32, KeyRole)> = (0..PQ_ROOT_SLOT_COUNT)
            .filter(|slot| !retained.contains(slot))
            .map(|slot| (slot, PaymentRoot::designated_role(slot).unwrap_or(KeyRole::Recovered)))
            .collect();
        for chunk in missing.chunks(MAX_BATCH_KEYS) {
            let first = self.keys.len();
            self.materialize_root_slots(chunk)?;
            for key in &mut self.keys[first..] {
                key.state = KeyState::Retired;
            }
        }
        Ok(missing.len())
    }

    /// [`Self::materialize_root_range`] for a recovery-mode root; nothing for any other inventory.
    pub(crate) fn materialize_root_range_if_recovery(&mut self) -> Result<usize> {
        if self.root.as_ref().is_some_and(|root| root.mode == RootMode::Recovery) { self.materialize_root_range() } else { Ok(0) }
    }

    /// Words-only recovery into an empty wallet: the root in recovery mode, its whole range retained (no slot fresh).
    pub(crate) fn restore_root(&mut self, words: &str, chain: &[u8; 32]) -> Result<usize> {
        if !self.is_empty() {
            return Err(Error::custom("a root is restored only into an empty wallet (create a new one for it)"));
        }
        let root = kaspa_wallet_keys::pq_payment_derivation::PqRoot::from_words(words)
            .map_err(|e| Error::custom(format!("payment root: {e}")))?;
        let context = crate::wallet::payments::pq_root_context_for_chain(chain)?;
        self.set_root(PaymentRoot::new(&root, &context, RootMode::Recovery))?;
        self.materialize_root_range()
    }

    /// A new root for this wallet: only on an inventory with no key, batch, operation or root. Not covered yet:
    /// nothing is derived or exposed until [`Self::confirm_root`].
    pub(crate) fn create_root(&mut self, root: &kaspa_wallet_keys::pq_payment_derivation::PqRoot, chain: &[u8; 32]) -> Result<()> {
        if !self.is_empty() {
            return Err(Error::custom(
                "a root is created only in an empty wallet; this one already holds payment keys or operations, which stay \
                 as they are (create a new wallet for a root)",
            ));
        }
        let context = crate::wallet::payments::pq_root_context_for_chain(chain)?;
        self.set_root(PaymentRoot::new(root, &context, RootMode::Normal))
    }

    /// The user re-entered the recovery words and stated where they are kept. A normal root becomes covered and issues
    /// fresh slots; for a recovery-mode or exhausted root ([`PaymentRoot::confirmation_acknowledges_reuse`]) it
    /// acknowledges reusing the recovery addresses. Returns the resulting mode. Words of another root or an empty
    /// statement refuse without changes.
    pub(crate) fn confirm_root(&mut self, words: &str, statement: &str, now_ms: u64) -> Result<RootMode> {
        if statement.trim().is_empty() {
            return Err(Error::custom("a custody statement is required"));
        }
        let entered = kaspa_wallet_keys::pq_payment_derivation::PqRoot::from_words(words)
            .map_err(|e| Error::custom(format!("payment root: {e}")))?;
        let root = self.root.as_mut().ok_or_else(|| Error::custom("this wallet has no payment root"))?;
        // in recovery mode the same confirmation acknowledges reusing the recovery addresses; it never re-enables fresh
        // issuance (root wallet plan §2.3, A6)
        if !root.matches(&entered) {
            return Err(Error::custom("the entered words are not this wallet's root; nothing changed"));
        }
        // a covered normal root with every ordinary slot issued continues the same way (A6.3): it enters recovery mode,
        // keeps every known key and operation, retains its recovery slots and reuses them after this acknowledgement
        if root.is_exhausted() {
            root.mode = RootMode::Recovery;
            root.coverage = None;
            self.materialize_root_range()?;
        }
        let root = self.root.as_mut().expect("checked above");
        if root.coverage.is_none() {
            root.coverage =
                Some(RootCoverage { confirmed_at_ms: now_ms, custody: Custody { statement: statement.to_string(), at_ms: now_ms } });
        }
        Ok(root.mode)
    }

    /// After restoring from a backup: every key the backup lists as fresh may have been handed out after the backup
    /// was made. Keep them owned and watched, but never hand them out again.
    pub fn retire_fresh_keys(&mut self) -> usize {
        // the same uncertainty for a root: which of its slots were issued after this copy is unknown
        if let Some(root) = &mut self.root {
            root.mode = RootMode::Recovery;
            // a copy's owner acknowledges reuse anew (root wallet plan A6): the original's confirmation is not carried
            root.coverage = None;
        }
        let mut retired = 0;
        for key in self.keys.iter_mut().filter(|k| k.state == KeyState::Fresh) {
            key.state = KeyState::Retired;
            retired += 1;
        }
        retired
    }

    pub fn find_key(&self, commitment: &[u8; 32]) -> Option<&PaymentKeyRecord> {
        self.keys.iter().find(|k| &k.commitment == commitment)
    }

    /// Public diagnostics can track a new candidate key across reopen without
    /// handing out an address before the batch has verified custody. Keep the
    /// historical listing format and all prior allocations visible.
    pub fn listed_destination(&self, key: &PaymentKeyRecord) -> Result<String> {
        let batch = self.batch(key.batch)?;
        let address = key.address(&batch.chain)?.to_string();
        if key.state == KeyState::Fresh
            && !batch.is_covered()
            && profile_for_chain(&batch.chain)?.payment_suite() == PaymentSuite::Mldsa87
        {
            return Ok(format!("hidden-{:x}", Sha256::digest(address.as_bytes())));
        }
        Ok(address)
    }

    /// Every owned destination, for discovery: all keys in every state.
    pub fn addresses(&self) -> Result<Vec<(Address, &PaymentKeyRecord)>> {
        self.validate_binding()?;
        self.keys.iter().map(|k| Ok((k.address(&self.batch(k.batch)?.chain)?, k))).collect()
    }
}

/// Public disposable test material and cancelled synthetic originals for storage/capacity calibration only.
/// These records are not a claim of accepted history and can never be resumed. Production admission is not bypassed.
#[cfg(test)]
pub(crate) fn capacity_fixture(key_count: usize, payment_count: usize) -> PaymentKeyInventory {
    capacity_fixture_for_profile(PqProfile::Devnet1, key_count, payment_count)
}

#[cfg(test)]
pub(crate) fn capacity_fixture_for_profile(profile: PqProfile, key_count: usize, payment_count: usize) -> PaymentKeyInventory {
    use kaspa_consensus_core::{mass::pq_standard_max_inputs, subnets::SUBNETWORK_ID_NATIVE, tx::*};
    let chain = profile.chain_id();
    let suite = profile.payment_suite();
    let mut inventory = PaymentKeyInventory { retry_scope: 1, next_operation: payment_count as u64, ..Default::default() };
    for index in 0..key_count {
        let mut seed = [0u8; PAYMENT_SEED_LEN];
        seed[..8].copy_from_slice(&(index as u64 + 1).to_le_bytes());
        let role = match index {
            0 => KeyRole::Payout,
            1 => KeyRole::Receive,
            _ => KeyRole::Change,
        };
        let key = PaymentKey::from_seed_for_suite(suite, &seed).unwrap();
        inventory.keys.push(PaymentKeyRecord::new(&key, role, (index / MAX_BATCH_KEYS) as u32).unwrap());
    }
    for id in 0..key_count.div_ceil(MAX_BATCH_KEYS) as u32 {
        let digest = inventory.batch_digest(id, &chain);
        inventory.batches.push(KeyBatch { id, chain, digest, coverage: None });
    }
    let destination = Address::new(profile.prefix(), Version::PubKeyMLDSAHash, &[0x55; 32]).to_string();
    for index in 0..payment_count {
        let inputs = (0..pq_standard_max_inputs(suite) as u8)
            .map(|i| ReservedInput { transaction_id: [i; 32], index: 0, amount: 1, commitment: [0x55; 32] })
            .collect::<Vec<_>>();
        let transaction = Transaction::new(
            0,
            inputs
                .iter()
                .map(|input| {
                    TransactionInput::new(
                        TransactionOutpoint::new(kaspa_hashes::Hash::from_bytes(input.transaction_id), 0),
                        vec![0; suite.witness_len()],
                        0,
                        1,
                    )
                })
                .collect(),
            vec![TransactionOutput::new(1, ScriptPublicKey::from_vec(1, vec![0x55; 32])); 2],
            index as u64,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        );
        inventory.operations.push(PaymentOperation {
            id: format!("{:016x}-{}", 1u64, index + 1),
            chain,
            destination: destination.clone(),
            amount: 1,
            sweep: false,
            from: vec![],
            max_fee: 1,
            state: OperationState::Cancelled,
            inputs,
            change: Some(([0x55; 32], 1)),
            fee: 1,
            transaction: Some(transaction),
            attempts: 0,
            restored: false,
            source: None,
        });
    }
    inventory
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devnet() -> [u8; 32] {
        pq_profile().pq_chain_id.unwrap()
    }

    /// Deterministic disposable keys (`from_seed`), so these tests run on every platform. Core's `generate` is
    /// exercised by the storage tests on Linux x86_64.
    fn inventory(roles: &[(KeyRole, usize)]) -> PaymentKeyInventory {
        let mut inv = PaymentKeyInventory::default();
        add_batch(&mut inv, roles);
        inv
    }

    fn add_batch(inv: &mut PaymentKeyInventory, roles: &[(KeyRole, usize)]) -> u32 {
        let mut n = inv.keys.len() as u8;
        inv.generate_batch_with(&devnet(), roles, || {
            n += 1;
            PaymentKey::from_seed(&[n; 32]).map_err(mldsa)
        })
        .unwrap()
    }

    fn cover(inv: &mut PaymentKeyInventory, id: u32) {
        let digest = inv.batch(id).unwrap().digest;
        inv.record_coverage(id, &digest, [id as u8; 32], 1).unwrap();
        inv.acknowledge_custody(id, &[id as u8; 32], "kept offline", 2).unwrap();
    }

    #[test]
    fn known_profiles_keep_separate_inventory_bindings_and_refuse_mixing_without_mutation() {
        use kaspa_consensus_core::config::params::PqProfile;
        for (profile, other) in [
            (PqProfile::Testnet2, PqProfile::Devnet1),
            (PqProfile::Devnet1, PqProfile::Testnet2),
            (PqProfile::Testnet3, PqProfile::Testnet2),
        ] {
            let chain = profile.params().pq_chain_id.unwrap();
            let foreign = other.params().pq_chain_id.unwrap();
            let mut inv = PaymentKeyInventory::default();
            let batch = inv
                .generate_batch_with(&chain, &[(KeyRole::Change, 1)], || {
                    PaymentKey::from_seed_for_suite(profile.payment_suite(), &[1; 32]).map_err(mldsa)
                })
                .unwrap();
            cover(&mut inv, batch);
            let address = inv.keys()[0].address(&chain).unwrap();
            assert_eq!(address.prefix, profile.prefix());
            inv.begin_operation("original", &chain, &address.to_string(), 10, 1).unwrap();
            inv.validate().unwrap();
            let original = borsh::to_vec(&inv).unwrap();

            assert!(inv.generate_batch_with(&foreign, &[(KeyRole::Receive, 1)], || unreachable!()).is_err());
            assert!(inv.begin_operation("foreign", &foreign, &address.to_string(), 10, 1).is_err());
            assert!(inv.begin_sweep("foreign", &foreign, &address.to_string(), 10, 1).is_err());
            assert_eq!(borsh::to_vec(&inv).unwrap(), original, "wrong-profile admission must not change a retained wallet");
            assert!(inv.ensure_chain(&foreign).is_err());

            // A known foreign operation is just as invalid as a foreign batch; restore must not normalize either.
            let mut mixed = inv.clone();
            mixed.operations[0].chain = foreign;
            assert!(mixed.validate().is_err());
            let mut restored = PaymentKeyInventory::try_from_slice(&original).unwrap();
            restored.retire_fresh_keys();
            restored.restore_operations(2);
            restored.validate().unwrap();
            assert_eq!(restored.batches()[0].chain, chain);
            assert_eq!(restored.operations()[0].chain, chain);
            assert_eq!(restored.keys()[0].address(&chain).unwrap(), address);
        }
    }

    #[test]
    fn candidate_records_require_matching_material_commitment_and_profile_before_issuance() {
        let profile = PqProfile::Testnet3;
        let chain = profile.params().pq_chain_id.unwrap();
        let mut inv = PaymentKeyInventory::default();
        let roles = [(KeyRole::Receive, 2)];
        let before = borsh::to_vec(&inv).unwrap();
        let generate = || PaymentKey::from_seed_for_suite(profile.payment_suite(), &[1; 32]).map_err(mldsa);
        assert!(inv.generate_batch_with(&chain, &roles, || PaymentKey::from_seed(&[1; 32]).map_err(mldsa)).is_err());
        let mut first = true;
        assert!(
            inv.generate_batch_with(&chain, &roles, || {
                if std::mem::take(&mut first) { generate() } else { Err(Error::custom("entropy unavailable")) }
            })
            .is_err()
        );
        assert_eq!(borsh::to_vec(&inv).unwrap(), before);
        let batch = inv.generate_batch_with(&chain, &[(KeyRole::Receive, 1)], generate).unwrap();
        let destination = inv.addresses().unwrap()[0].0.to_string();
        let hidden = inv.listed_destination(&inv.keys[0]).unwrap();
        assert!(hidden.starts_with("hidden-") && !hidden.contains(&destination));
        let digest = *inv.batch(batch).unwrap().digest();
        inv.record_coverage(batch, &digest, [1; 32], 1).unwrap();
        assert_eq!(inv.listed_destination(&inv.keys[0]).unwrap(), hidden);
        inv.acknowledge_custody(batch, &[1; 32], "kept offline", 2).unwrap();
        assert_eq!(inv.listed_destination(&inv.keys[0]).unwrap(), destination);
        let record = &inv.keys[0];
        assert_eq!((record.material, record.version, record.suite), (1, 1, 2));
        assert_eq!(record.reconstruct(&chain).unwrap().public_key().as_bytes().len(), 2592);
        assert!(record.address(&devnet()).is_err());
        let mut relabelled = inventory(&[(KeyRole::Receive, 1)]).keys[0].clone();
        relabelled.suite = 2;
        assert!(relabelled.reconstruct(&chain).is_err());
        for tamper in [
            (|k: &mut PaymentKeyRecord| k.suite = 1) as fn(&mut PaymentKeyRecord),
            |k| k.suite = 255,
            |k| k.version = 2,
            |k| k.material = 2,
            |k| k.commitment[0] ^= 1,
        ] {
            let mut mixed = inv.clone();
            tamper(&mut mixed.keys[0]);
            mixed.batches[0].digest = mixed.batch_digest(batch, &chain);
            let bytes = borsh::to_vec(&mixed).unwrap();
            assert!(mixed.validate().is_err());
            assert!(mixed.reserve(KeyRole::Receive, "x").is_err());
            assert_eq!(borsh::to_vec(&mixed).unwrap(), bytes);
        }
    }

    #[test]
    fn capacity_distinguishes_coverage_allocation_and_restored_records() {
        let mut inv = inventory(&[(KeyRole::Receive, 2), (KeyRole::Change, 2), (KeyRole::Payout, 1)]);
        assert_eq!(inv.capacity().covered_fresh_receive, 0);
        let digest = *inv.batch(0).unwrap().digest();
        inv.record_coverage(0, &digest, [0; 32], 1).unwrap();
        assert_eq!(inv.capacity().covered_fresh_receive, 0, "verification without custody is not coverage");
        cover(&mut inv, 0);
        inv.reserve(KeyRole::Receive, "receive:old").unwrap();
        inv.reserve(KeyRole::Payout, "payout").unwrap();
        inv.begin_operation("pending", &devnet(), "qaspa-dev1x", 1, 1).unwrap();
        let before = borsh::to_vec(&inv).unwrap();
        let capacity = inv.capacity();
        assert_eq!((capacity.keys, capacity.payments, capacity.unresolved_payments), (5, 1, 1));
        assert_eq!((capacity.covered_fresh_receive, capacity.covered_fresh_change, capacity.covered_fresh_payout), (1, 1, 0));
        assert_eq!(borsh::to_vec(&inv).unwrap(), before, "reporting must be read-only");
        inv.retire_fresh_keys();
        inv.restore_operations(2);
        let restored = inv.capacity();
        assert_eq!((restored.keys, restored.payments, restored.restored_payments), (5, 1, 1));
        assert_eq!((restored.covered_fresh_receive, restored.covered_fresh_change, restored.unresolved_payments), (0, 0, 0));
    }

    #[test]
    fn capacity_reports_above_limit_inventory_without_underflow() {
        let mut inv = capacity_fixture(1, MAX_OPERATIONS + 1);
        inv.validate().unwrap();
        let capacity = inv.capacity();
        assert_eq!(capacity.payments, MAX_OPERATIONS + 1);
        assert_eq!(capacity.remaining_payments(), 0);
        let before = borsh::to_vec(&inv).unwrap();
        let error = inv.begin_sweep("new", &devnet(), "qaspa-dev1x", 10, 1).unwrap_err();
        assert!(error.to_string().contains("retained payment records"), "{error}");
        assert_eq!(borsh::to_vec(&inv).unwrap(), before);
        let mut report = capacity;
        report.keys = report.key_limit + 1;
        assert_eq!(report.remaining_keys(), 0);
    }

    #[test]
    fn records_bind_contract_material_and_reconstruct() {
        let inv = inventory(&[(KeyRole::Receive, 1), (KeyRole::Change, 1), (KeyRole::Payout, 1)]);
        inv.validate().unwrap();
        for key in &inv.keys {
            assert_eq!((key.material, key.version, key.suite), (1, 1, 1));
            let rebuilt = key.reconstruct(&devnet()).unwrap();
            assert_eq!(kaspa_mldsa::payment_commitment(rebuilt.public_key().as_bytes()).unwrap(), key.commitment);
            let address = key.address(&devnet()).unwrap();
            assert_eq!(address.prefix, Prefix::PqDevnet);
            assert_eq!(address.version, Version::PubKeyMLDSAHash);
            assert_eq!(address.payload.as_slice(), key.commitment);
            assert_eq!(Address::try_from(address.to_string().as_str()).unwrap(), address);
        }
        assert!(!format!("{:?}", inv.keys[0]).contains(&inv.keys[0].seed.as_slice().to_hex()), "Debug never prints the seed");
    }

    #[test]
    fn malformed_or_conflicting_material_is_rejected() {
        let base = inventory(&[(KeyRole::Receive, 2)]);
        for tamper in [
            (|k: &mut PaymentKeyRecord| k.material = 2) as fn(&mut PaymentKeyRecord),
            |k| k.version = 2,
            |k| k.suite = 2,
            |k| k.seed[0] ^= 1,
            |k| k.commitment[0] ^= 1,
        ] {
            let mut inv = base.clone();
            tamper(&mut inv.keys[0]);
            assert!(inv.validate().is_err());
        }
        let mut inv = base.clone();
        let dup = inv.keys[0].clone();
        inv.keys[1] = dup;
        assert!(inv.validate().is_err(), "duplicate commitment");
        let mut inv = base.clone();
        inv.keys[1].role = KeyRole::Change;
        assert!(inv.validate().is_err(), "a batch is immutable: its digest covers each key's role");
        let mut inv = base.clone();
        inv.batches[0].chain = [7; 32];
        assert!(inv.validate().is_err(), "unknown chain");
        assert!(PaymentKeyInventory::default().generate_batch_with(&[7; 32], &[(KeyRole::Receive, 1)], || unreachable!()).is_err());
    }

    #[test]
    fn only_covered_batches_are_allocated_and_a_retry_reuses_its_key() {
        let mut inv = inventory(&[(KeyRole::Receive, 1), (KeyRole::Payout, 1)]);
        assert!(matches!(inv.reserve(KeyRole::Receive, "op1"), Err(Error::PaymentKeysExhausted(KeyRole::Receive))), "uncovered");
        let digest = inv.batch(0).unwrap().digest;
        inv.record_coverage(0, &digest, [9; 32], 1).unwrap();
        assert!(inv.reserve(KeyRole::Receive, "op1").is_err(), "verified but no custody statement yet");
        assert!(inv.acknowledge_custody(0, &[8; 32], "offline", 2).is_err(), "custody of a different artifact");
        assert!(inv.acknowledge_custody(0, &[9; 32], " ", 2).is_err(), "empty statement");
        inv.acknowledge_custody(0, &[9; 32], "offline", 2).unwrap();

        let first = inv.reserve(KeyRole::Receive, "op1").unwrap().commitment;
        assert_eq!(inv.reserve(KeyRole::Receive, "op1").unwrap().commitment, first, "an intact retry reuses its reservation");
        assert!(matches!(inv.reserve(KeyRole::Receive, "op2"), Err(Error::PaymentKeysExhausted(KeyRole::Receive))));
        assert!(inv.reserve(KeyRole::Payout, "op1").is_ok(), "roles are separate");
        assert!(inv.reserve(KeyRole::Receive, "").is_err());
    }

    #[test]
    fn coverage_is_bound_to_the_exact_batch() {
        let mut inv = inventory(&[(KeyRole::Receive, 2)]);
        let old_digest = inv.batch(0).unwrap().digest;
        let id = add_batch(&mut inv, &[(KeyRole::Receive, 1)]);
        assert!(inv.record_coverage(id, &old_digest, [1; 32], 1).is_err(), "a stale result cannot cover another batch");

        // a restored copy missing one key, or holding a different seed, does not verify
        let mut restored = inv.clone();
        restored.keys.pop();
        assert!(inv.verify_restored_batch(id, &restored).is_err());
        let mut restored = inv.clone();
        restored.keys[0].seed[0] ^= 1;
        assert!(inv.verify_restored_batch(0, &restored).is_err());
        let restored = inventory(&[(KeyRole::Receive, 2)]); // batch 0 only
        assert!(inv.verify_restored_batch(id, &restored).is_err(), "an older backup does not hold the new batch");
        inv.verify_restored_batch(0, &restored).unwrap();

        // re-verifying the same artifact keeps its custody; a new artifact needs a new statement
        cover(&mut inv, 0);
        let digest = inv.batch(0).unwrap().digest;
        inv.record_coverage(0, &digest, [0; 32], 5).unwrap();
        assert!(inv.batch(0).unwrap().is_covered());
        inv.record_coverage(0, &digest, [3; 32], 6).unwrap();
        assert!(!inv.batch(0).unwrap().is_covered());
    }

    #[test]
    fn restore_retires_every_fresh_key() {
        let mut inv = inventory(&[(KeyRole::Receive, 2), (KeyRole::Change, 1)]);
        cover(&mut inv, 0);
        let held = inv.reserve(KeyRole::Receive, "op1").unwrap().commitment;
        assert_eq!(inv.retire_fresh_keys(), 2);
        assert_eq!(inv.reserve(KeyRole::Receive, "op1").unwrap().commitment, held, "a restored reservation stays");
        assert!(inv.reserve(KeyRole::Receive, "op2").is_err() && inv.reserve(KeyRole::Change, "op2").is_err());
        assert_eq!(inv.addresses().unwrap().len(), 3, "retired keys stay owned and watched");
        let id = add_batch(&mut inv, &[(KeyRole::Change, 1)]);
        cover(&mut inv, id);
        assert!(inv.reserve(KeyRole::Change, "op2").is_ok(), "a new verified batch supplies new requests");
    }

    #[test]
    fn a_non_empty_inventory_survives_the_version_2_payload() {
        use crate::storage::local::Payload;
        let mut inv = inventory(&[(KeyRole::Receive, 2), (KeyRole::Payout, 1)]);
        cover(&mut inv, 0);
        inv.reserve(KeyRole::Payout, "payout").unwrap();
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inv.clone();
        let back = Payload::try_from_slice(&borsh::to_vec(&payload).unwrap()).unwrap().payment_keys.clone();
        back.validate().unwrap();
        let view = |i: &PaymentKeyInventory| {
            (
                i.keys.iter().map(|k| (k.commitment, *k.seed, k.role, k.batch, k.state.clone())).collect::<Vec<_>>(),
                i.batches.iter().map(|b| (b.id, b.chain, b.digest, b.coverage.clone())).collect::<Vec<_>>(),
            )
        };
        assert_eq!(view(&back), view(&inv));
        let mut dup = inv.clone();
        let batch = dup.batches[0].clone();
        dup.batches.push(batch);
        assert!(dup.validate().is_err(), "duplicate batch id");
    }

    // ~~~ payment operations (P1-05)

    fn tx(n: u8) -> kaspa_consensus_core::tx::Transaction {
        use kaspa_consensus_core::{subnets::SUBNETWORK_ID_NATIVE, tx::*};
        let input = TransactionInput::new(TransactionOutpoint::new(kaspa_hashes::Hash::from_bytes([n; 32]), 0), vec![n; 8], 0, 1);
        Transaction::new(
            0,
            vec![input],
            vec![TransactionOutput::new(1, ScriptPublicKey::from_vec(1, vec![n; 32]))],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        )
    }

    fn input(n: u8) -> ReservedInput {
        ReservedInput { transaction_id: [n; 32], index: 0, amount: 1000, commitment: [0; 32] }
    }

    fn with_change_keys(n: usize) -> PaymentKeyInventory {
        let mut inv = inventory(&[(KeyRole::Change, n)]);
        cover(&mut inv, 0);
        inv
    }

    fn signed(inv: &mut PaymentKeyInventory, id: &str, inputs: Vec<ReservedInput>) -> Result<()> {
        let change = inv.keys.iter().find(|k| k.state == KeyState::Allocated(id.into())).map(|k| (k.commitment, 5));
        inv.attach_signed(id, inputs, change, 10, tx(1))
    }

    #[test]
    fn an_operation_is_bound_to_its_intent_and_its_change_key() {
        let mut inv = with_change_keys(2);
        let to = "qaspa-dev1example";
        let change = inv.begin_operation("p1", &devnet(), to, 100, 50).unwrap();
        assert_eq!(inv.begin_operation("p1", &devnet(), to, 100, 50).unwrap(), change, "a retry resumes the same operation");
        assert!(inv.begin_operation("p1", &devnet(), to, 101, 50).is_err(), "a changed amount is a new operation");
        assert!(inv.begin_operation("p1", &devnet(), "qaspa-dev1other", 100, 50).is_err());
        assert!(inv.begin_operation("p1", &devnet(), to, 100, 51).is_err(), "a changed fee envelope needs confirmation");
        assert_eq!(inv.operations().len(), 1);
        assert!(inv.begin_operation("p0", &devnet(), to, 0, 50).is_err(), "zero amount");
        // a change output to anything but the reserved key, or a fee above the envelope, is refused
        assert!(inv.attach_signed("p1", vec![input(1)], Some(([9; 32], 5)), 10, tx(1)).is_err());
        let held = inv.keys.iter().find(|k| k.state == KeyState::Allocated("p1".into())).unwrap().commitment;
        assert!(inv.attach_signed("p1", vec![input(1)], Some((held, 5)), 51, tx(1)).is_err());
        inv.attach_signed("p1", vec![input(1)], Some((held, 5)), 50, tx(1)).unwrap();
        assert!(signed(&mut inv, "p1", vec![input(2)]).is_err(), "signed once: the original bytes are never replaced");
        assert_eq!(inv.operation("p1").unwrap().transaction, Some(tx(1)));
    }

    #[test]
    fn a_bounded_operation_keeps_its_source_through_the_payload() {
        use crate::storage::local::Payload;
        let mut inv = with_change_keys(2);
        inv.begin_operation("p1", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        let addresses = inv.addresses().unwrap();
        let (source, other) = (addresses[0].0.clone(), addresses[1].0.clone());
        inv.set_operation_source("p1", &source).unwrap();
        inv.set_operation_source("p1", &source).unwrap();
        assert!(inv.set_operation_source("p1", &other).is_err(), "a source is fixed with the intent");
        inv.begin_operation("p2", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inv.clone();
        let back = Payload::try_from_slice(&borsh::to_vec(&payload).unwrap()).unwrap().payment_keys.clone();
        back.validate().unwrap();
        assert_eq!(back.operation("p1").unwrap().source.as_deref(), Some(source.to_string().as_str()));
        assert_eq!(back.operation("p2").unwrap().source, None);
    }

    #[test]
    fn concurrent_operations_cannot_share_inputs_or_change() {
        let mut inv = with_change_keys(2);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        inv.begin_operation("b", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        assert!(matches!(
            inv.begin_operation("c", &devnet(), "qaspa-dev1x", 100, 50),
            Err(Error::PaymentKeysExhausted(KeyRole::Change))
        ));
        signed(&mut inv, "a", vec![input(1), input(2)]).unwrap();
        assert!(signed(&mut inv, "b", vec![input(2)]).is_err(), "input 2 is held by a");
        assert_eq!(inv.operation("b").unwrap().state, OperationState::Preparing);
        signed(&mut inv, "b", vec![input(3)]).unwrap();
        assert_eq!(inv.reserved_outpoints(None).len(), 3);
    }

    #[test]
    fn only_a_never_submitted_operation_can_be_cancelled() {
        let mut inv = with_change_keys(2);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "a", vec![input(1)]).unwrap();
        inv.cancel_operation("a").unwrap();
        assert!(inv.reserved_outpoints(None).is_empty(), "a cancelled operation releases its inputs");
        assert!(inv.mark_submitting("a", false).is_err(), "a cancelled operation is never submitted");
        assert!(inv.keys.iter().any(|k| k.state == KeyState::Allocated("a".into())), "its change key is never reused");

        inv.begin_operation("b", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "b", vec![input(1)]).unwrap();
        assert_eq!(inv.mark_submitting("b", false).unwrap(), tx(1));
        assert!(inv.cancel_operation("b").is_err(), "possibly submitted: may have reached a node");
        // a lost reply: resubmission sends the same bytes again, and the inputs stay reserved throughout
        assert_eq!(inv.mark_submitting("b", false).unwrap(), tx(1));
        assert_eq!(inv.operation("b").unwrap().attempts, 2);
        inv.mark_submitted("b").unwrap();
        assert!(inv.cancel_operation("b").is_err());
        inv.reconcile("b", &NodeEvidence { chain: Some(ChainAcceptance::AcceptedBy([2; 32])), ..Default::default() }).unwrap();
        assert!(inv.reserved_outpoints(None).contains(&([1; 32], 0)), "accepted inputs are spent, never offered again");
        assert!(inv.mark_submitting("b", false).is_err());
    }

    #[test]
    fn a_restore_starts_a_new_retry_scope_and_never_revives_stale_operations() {
        let mut inv = with_change_keys(3);
        let first = inv.new_operation_id();
        assert_ne!(inv.new_operation_id(), first);
        inv.begin_operation("unsigned", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        inv.begin_operation("signed", &devnet(), "qaspa-dev1y", 100, 50).unwrap();
        signed(&mut inv, "signed", vec![input(1)]).unwrap();
        inv.begin_operation("sent", &devnet(), "qaspa-dev1z", 100, 50).unwrap();
        signed(&mut inv, "sent", vec![input(2)]).unwrap();
        inv.mark_submitting("sent", false).unwrap();
        assert_eq!(inv.matching_unresolved("qaspa-dev1y", 100, false).unwrap().id, "signed");

        let scope = inv.retry_scope;
        inv.restore_operations(scope + 2);
        assert_ne!(inv.retry_scope, scope);
        assert!(!inv.new_operation_id().starts_with(&format!("{scope:016x}")), "ids of the lost timeline are never issued again");
        assert_eq!(inv.operation("unsigned").unwrap().state, OperationState::Abandoned);
        assert!(inv.attach_signed("unsigned", vec![input(3)], None, 1, tx(3)).is_err(), "an abandoned operation is never prepared");
        assert!(inv.mark_submitting("signed", false).is_err(), "a restored signed operation needs an explicit request");
        assert_eq!(inv.mark_submitting("signed", true).unwrap(), tx(1));
        assert_eq!(inv.mark_submitting("sent", false).unwrap(), tx(1), "possibly submitted: the same bytes may always go again");
        inv.reconcile("sent", &NodeEvidence { chain: Some(ChainAcceptance::AcceptedBy([3; 32])), ..Default::default() }).unwrap();
        inv.reconcile("sent", &NodeEvidence { chain: Some(ChainAcceptance::NotAccepted), ..Default::default() }).unwrap();
        assert_eq!(inv.operation("sent").unwrap().state, OperationState::Submitted, "a reorg reopens it");
    }

    #[test]
    fn a_send_all_has_no_change_and_spends_exactly_its_total() {
        let mut inv = with_change_keys(1);
        assert!(inv.begin_sweep("s", &devnet(), "qaspa-dev1x", 50, 50).is_err(), "nothing left after the fee");
        inv.begin_sweep("s", &devnet(), "qaspa-dev1x", 2000, 50).unwrap();
        inv.begin_sweep("s", &devnet(), "qaspa-dev1x", 2000, 50).unwrap();
        assert!(inv.begin_sweep("s", &devnet(), "qaspa-dev1x", 2001, 50).is_err(), "the total is part of the intent");
        assert!(inv.begin_operation("s", &devnet(), "qaspa-dev1x", 2000, 50).is_err());
        assert!(inv.keys.iter().all(|k| k.state == KeyState::Fresh), "no change key is reserved");
        assert!(inv.attach_signed("s", vec![input(1)], None, 10, tx(1)).is_err(), "inputs total 1000, not 2000");
        inv.attach_signed("s", vec![input(1), input(2)], None, 10, tx(1)).unwrap();
    }

    #[test]
    fn reconciliation_follows_the_node_through_a_reorg_and_distrusts_restored_records() {
        let e = |unspent: bool, output: bool, mempool: bool| NodeEvidence {
            any_input_unspent: unspent,
            own_output_present: output,
            spent_by_later_operation: false,
            in_mempool: mempool,
            chain: None,
        };
        let mut inv = with_change_keys(2);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "a", vec![input(1)]).unwrap();
        inv.reconcile("a", &e(false, false, false)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Signed, "never submitted: evidence does not apply");
        inv.mark_submitting("a", false).unwrap();
        inv.reconcile("a", &e(true, false, false)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Submitting, "no evidence: still unknown");
        inv.reconcile("a", &e(true, false, true)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Submitted);
        // A conflicting transaction may consume the input. Without exact evidence this payment stays unknown.
        inv.reconcile("a", &e(false, false, false)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Submitted);
        assert!(inv.reserved_outpoints(None).contains(&([1; 32], 0)));
        inv.reconcile("a", &e(false, true, false)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted);
        // A current, exact descendant output can prove acceptance after the root's outputs are spent.
        inv.reconcile("a", &NodeEvidence { spent_by_later_operation: true, ..e(false, false, false) }).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted);
        // Once accepted, outputs spent later (the recipient spends, no change) do not reopen it: only an input back
        // in the UTXO set (a reorg) does. Without that, the paid operation would stay unresolved forever.
        inv.reconcile("a", &e(false, false, false)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted);
        assert!(inv.matching_unresolved("qaspa-dev1x", 100, false).is_none(), "a paid operation does not block its intent");
        inv.reconcile("a", &e(false, true, false)).unwrap();
        // removed by a reorg: its input is back
        inv.reconcile("a", &e(true, false, false)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Submitted);
        assert!(inv.reserved_outpoints(None).contains(&([1; 32], 0)), "the inputs stay reserved");
        assert_eq!(inv.mark_submitting("a", false).unwrap(), tx(1), "the original bytes may go again");
        inv.reconcile("a", &e(false, true, false)).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted, "re-accepted");

        // a restored record: spent inputs alone do not prove that this transaction spent them
        inv.begin_operation("b", &devnet(), "qaspa-dev1y", 100, 50).unwrap();
        signed(&mut inv, "b", vec![input(2)]).unwrap();
        inv.restore_operations(0);
        inv.mark_submitting("b", true).unwrap();
        inv.reconcile("b", &e(false, false, false)).unwrap();
        assert_eq!(inv.operation("b").unwrap().state, OperationState::Submitting, "inputs spent, outcome unknown");
        inv.reconcile("b", &e(false, true, false)).unwrap();
        assert_eq!(inv.operation("b").unwrap().state, OperationState::Accepted, "its own output proves it");
    }

    #[test]
    fn the_selected_chain_reopens_an_acceptance_replaced_by_a_conflicting_spend() {
        let spent = |chain: Option<ChainAcceptance>| NodeEvidence { chain, ..Default::default() };
        let mut inv = with_change_keys(2);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "a", vec![input(1)]).unwrap();
        assert!(inv.anchor_operation("missing", [9; 32]).is_err());
        inv.anchor_operation("a", [1; 32]).unwrap();
        inv.mark_submitting("a", false).unwrap();
        inv.anchor_operation("a", [7; 32]).unwrap();
        assert_eq!(inv.operation_chain("a").unwrap().anchor, Some([1; 32]), "the first submission's anchor is kept");

        // accepted on the selected chain, and its outputs spent since: the chain still proves it
        assert!(inv.reconcile_observed("a", &spent(Some(ChainAcceptance::AcceptedBy([2; 32])))).unwrap());
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted);
        assert_eq!(inv.operation_chain("a").unwrap().accepting_block, Some([2; 32]));
        assert_eq!(inv.accepted_intent_ids("qaspa-dev1x", Some(100), false), vec!["a".to_string()]);
        // no chain answer (unreadable, or below the node's retention root): unchanged, as before
        let before = borsh::to_vec(&inv).unwrap();
        assert!(!inv.reconcile_observed("a", &spent(None)).unwrap());
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted);
        assert!(before == borsh::to_vec(&inv).unwrap());
        assert!(inv.reconcile_observed("a", &NodeEvidence { own_output_present: true, ..spent(None) }).unwrap());
        assert!(inv.reconcile_observed("a", &NodeEvidence { spent_by_later_operation: true, ..spent(None) }).unwrap());
        // a reorg replaced its accepting block with a branch where a conflicting transaction spends the same input:
        // the input stays spent and no output of it remains, but the chain no longer accepts it
        // Even stale positive UTXO evidence cannot override the selected chain's explicit negative.
        assert!(
            !inv.reconcile_observed(
                "a",
                &NodeEvidence {
                    own_output_present: true,
                    spent_by_later_operation: true,
                    ..spent(Some(ChainAcceptance::NotAccepted))
                },
            )
            .unwrap()
        );
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Submitted);
        assert_eq!(inv.operation_chain("a").unwrap().accepting_block, None);
        assert!(inv.reserved_outpoints(None).contains(&([1; 32], 0)), "the inputs stay reserved");
        assert!(inv.accepted_intent_ids("qaspa-dev1x", Some(100), false).is_empty());
        assert!(inv.matching_unresolved("qaspa-dev1x", 100, false).is_some(), "unpaid again: the intent is unresolved");
        // re-accepted by a block of the new chain
        inv.reconcile("a", &spent(Some(ChainAcceptance::AcceptedBy([3; 32])))).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted);
        assert_eq!(inv.operation_chain("a").unwrap().accepting_block, Some([3; 32]));
        // an input back in the UTXO set still reopens it, whatever the chain read said a moment earlier
        inv.reconcile("a", &NodeEvidence { any_input_unspent: true, ..spent(Some(ChainAcceptance::AcceptedBy([3; 32]))) }).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Submitted);
        assert_eq!(inv.operation_chain("a").unwrap().accepting_block, None);
    }

    #[test]
    fn descendants_follow_exact_signed_inputs_not_local_reservations() {
        use kaspa_consensus_core::{subnets::SUBNETWORK_ID_NATIVE, tx::*};
        let spending = |parent: TransactionId, marker: u8| {
            Transaction::new(
                0,
                vec![TransactionInput::new(TransactionOutpoint::new(parent, 0), vec![marker; 8], 0, 1)],
                vec![TransactionOutput::new(1, ScriptPublicKey::from_vec(1, vec![marker; 32]))],
                0,
                SUBNETWORK_ID_NATIVE,
                0,
                vec![],
            )
        };
        let mut inv = with_change_keys(3);
        inv.begin_operation("root", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "root", vec![input(1)]).unwrap();
        let root = inv.operation("root").unwrap().clone();
        let root_id = root.txid().unwrap();
        inv.begin_operation("child", &devnet(), "qaspa-dev1y", 100, 50).unwrap();
        let child = spending(root_id, 2);
        let child_id = child.id();
        inv.attach_signed("child", vec![input(2)], None, 10, child).unwrap();
        inv.begin_operation("grandchild", &devnet(), "qaspa-dev1z", 100, 50).unwrap();
        inv.attach_signed("grandchild", vec![input(3)], None, 10, spending(child_id, 3)).unwrap();
        let descendants = inv.descendant_operations(&root);
        assert_eq!(descendants.iter().map(|op| op.id.as_str()).collect::<Vec<_>>(), vec!["child", "grandchild"]);
        assert!(descendants.iter().all(|op| op.state == OperationState::Signed), "local candidates are not acceptance");
    }

    #[test]
    fn every_copy_of_an_exported_artifact_draws_its_own_retry_scope() {
        let mut exported = with_change_keys(1);
        exported.new_operation_id();
        exported.restore_operations(0); // as try_export does
        let (mut a, mut b) = (exported.clone(), exported.clone());
        assert_ne!(a.new_operation_id(), b.new_operation_id());
    }

    #[test]
    fn cancelling_an_unsigned_operation_returns_its_change_key() {
        let mut inv = with_change_keys(1);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        inv.cancel_operation("a").unwrap();
        inv.begin_operation("b", &devnet(), "qaspa-dev1x", 100, 50).expect("the only change key is free again");
        signed(&mut inv, "b", vec![input(1)]).unwrap();
        inv.cancel_operation("b").unwrap();
        assert!(inv.begin_operation("c", &devnet(), "qaspa-dev1x", 100, 50).is_err(), "a signed operation's change key stays");
        assert!(inv.matching_unresolved("qaspa-dev1x", 100, false).is_some(), "c is preparing");
        assert!(inv.matching_unresolved("qaspa-dev1x", 7, true).is_none(), "send-all matches only send-all");
    }

    #[test]
    fn coin_control_is_confirmed_with_the_intent_and_survives_storage() {
        use crate::storage::local::Payload;
        let mut inv = with_change_keys(1);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        inv.set_operation_inputs("a", vec![([1; 32], 0)]).unwrap();
        inv.set_operation_inputs("a", vec![([1; 32], 0)]).unwrap();
        assert!(inv.set_operation_inputs("a", vec![([2; 32], 0)]).is_err(), "confirmed inputs are part of the intent");
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inv.clone();
        let back = Payload::try_from_slice(&borsh::to_vec(&payload).unwrap()).unwrap().payment_keys.clone();
        assert_eq!(back.operation("a").unwrap().from, vec![([1; 32], 0)], "a resumed preparation keeps the coin control");
        signed(&mut inv, "a", vec![input(1)]).unwrap();
        assert!(inv.set_operation_inputs("a", vec![]).is_err(), "not after signing");
    }

    #[test]
    fn operations_survive_the_version_2_payload() {
        use crate::storage::local::Payload;
        let mut inv = with_change_keys(1);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "a", vec![input(1)]).unwrap();
        inv.mark_submitting("a", false).unwrap();
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inv.clone();
        let back = Payload::try_from_slice(&borsh::to_vec(&payload).unwrap()).unwrap().payment_keys.clone();
        let (a, b) = (inv.operation("a").unwrap(), back.operation("a").unwrap());
        assert_eq!(
            (&a.state, &a.inputs, &a.change, a.fee, &a.transaction, a.attempts),
            (&b.state, &b.inputs, &b.change, b.fee, &b.transaction, b.attempts)
        );
        assert_eq!(borsh::to_vec(a.transaction.as_ref().unwrap()).unwrap(), borsh::to_vec(b.transaction.as_ref().unwrap()).unwrap());
    }

    /// The bytes a version 2 writer stored, written field by field in the version 2 layout (header, the four
    /// account fields, then the inventory without chain records) rather than derived from the current writer.
    fn version_2_bytes(inv: &PaymentKeyInventory) -> Vec<u8> {
        use crate::storage::{AccountStorage, AddressBookEntry, PrvKeyData};
        let mut bytes = borsh::to_vec(&(0x41544144u32, 2u32)).unwrap();
        borsh::to_writer(&mut bytes, &(Vec::<PrvKeyData>::new(), Vec::<AccountStorage>::new(), Vec::<AddressBookEntry>::new()))
            .unwrap();
        borsh::to_writer(&mut bytes, &Option::<EncryptionKind>::None).unwrap();
        let operations: Vec<PaymentOperationV4> = inv.operations.iter().map(PaymentOperationV4::from).collect();
        borsh::to_writer(&mut bytes, &(&inv.batches, &inv.keys, &operations, inv.retry_scope, inv.next_operation)).unwrap();
        bytes
    }

    #[test]
    fn v2_accepted_operation_requires_current_chain_proof_after_migration() {
        use crate::storage::local::Payload;
        // A version 2 wallet: payment "a" was accepted (an ordinary send with reserved inputs and change), "b" was
        // only submitted. Version 2 kept no selected-chain records.
        let mut inv = with_change_keys(2);
        inv.begin_operation("a", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "a", vec![input(1), input(2)]).unwrap();
        inv.mark_submitting("a", false).unwrap();
        inv.reconcile("a", &NodeEvidence { own_output_present: true, ..Default::default() }).unwrap();
        assert_eq!(inv.operation("a").unwrap().state, OperationState::Accepted);
        inv.begin_operation("b", &devnet(), "qaspa-dev1y", 7, 50).unwrap();
        signed(&mut inv, "b", vec![input(3)]).unwrap();
        inv.mark_submitting("b", false).unwrap();
        inv.mark_submitted("b").unwrap();
        assert!(inv.chain.is_empty());
        let original = inv.operation("a").unwrap().clone();
        let signed_bytes = borsh::to_vec(original.transaction.as_ref().unwrap()).unwrap();

        // opened by the current reader, through Payload::deserialize_reader's version 2 branch
        let bytes = version_2_bytes(&inv);
        assert_eq!(bytes[4..8], 2u32.to_le_bytes());
        let mut migrated = Payload::try_from_slice(&bytes).unwrap().payment_keys.clone();
        migrated.validate().unwrap();
        let reserved = |inv: &PaymentKeyInventory| inv.reserved_outpoints(None);
        let preserved = |inv: &PaymentKeyInventory| {
            let op = inv.operation("a").unwrap();
            assert_eq!(borsh::to_vec(op.transaction.as_ref().unwrap()).unwrap(), signed_bytes, "the original signed bytes");
            assert_eq!(op.txid(), original.txid());
            assert_eq!((&op.inputs, &op.change, op.fee), (&original.inputs, &original.change, original.fee));
            assert!(op.holds_inputs());
            for outpoint in [([1; 32], 0), ([2; 32], 0)] {
                assert!(reserved(inv).contains(&outpoint), "input reservations survive");
            }
        };

        // the cached Accepted is not current proof: the operation is unresolved, its acceptance must be proven again,
        // and no anchor or accepting block is invented for it
        assert_eq!(migrated.operation("a").unwrap().state, OperationState::Submitted);
        let record = migrated.operation_chain("a").unwrap();
        assert_eq!((record.anchor, record.accepting_block), (None, None));
        assert!(record.needs_chain_proof());
        preserved(&migrated);
        assert!(migrated.matching_unresolved("qaspa-dev1x", 100, false).is_some(), "a new send of the same intent is refused");
        // every other state and record migrates as it was
        let b = migrated.operation("b").unwrap();
        assert_eq!((&b.state, &b.inputs), (&OperationState::Submitted, &inv.operation("b").unwrap().inputs));
        assert!(migrated.operation_chain("b").unwrap().needs_chain_proof(), "possibly submitted, never anchored: same rule");
        assert_eq!((migrated.retry_scope, migrated.next_operation), (inv.retry_scope, inv.next_operation));

        // After the backup: the outputs of "a" were spent, then a conflicting reorg removed its accepting block while
        // the input stays spent (by the conflicting transaction). No anchor means no chain read: UTXO evidence only.
        migrated.reconcile("a", &NodeEvidence::default()).unwrap();
        assert_eq!(migrated.operation("a").unwrap().state, OperationState::Submitted);
        // Stale positive UTXO evidence (an own output or descendant from an outdated view) cannot re-promote a
        // migrated acceptance without a selected-chain block.
        migrated
            .reconcile("a", &NodeEvidence { own_output_present: true, spent_by_later_operation: true, ..Default::default() })
            .unwrap();
        assert_eq!(migrated.operation("a").unwrap().state, OperationState::Submitted, "needs selected-chain proof");
        // the chain read from the node's retention root finds no block accepting it
        migrated
            .reconcile(
                "a",
                &NodeEvidence { own_output_present: true, chain: Some(ChainAcceptance::NotAccepted), ..Default::default() },
            )
            .unwrap();
        assert_eq!(migrated.operation("a").unwrap().state, OperationState::Submitted);
        assert!(migrated.operation_chain("a").unwrap().needs_chain_proof());
        assert!(migrated.accepted_intent_ids("qaspa-dev1x", Some(100), false).is_empty());
        preserved(&migrated);
        assert!(migrated.matching_unresolved("qaspa-dev1x", 100, false).is_some(), "still no automatic second payment");

        // a later exact selected-chain proof: a block of the current chain accepts it
        migrated.reconcile("a", &NodeEvidence { chain: Some(ChainAcceptance::AcceptedBy([9; 32])), ..Default::default() }).unwrap();
        assert_eq!(migrated.operation("a").unwrap().state, OperationState::Accepted);
        let record = migrated.operation_chain("a").unwrap();
        assert_eq!((record.anchor, record.accepting_block), (None, Some([9; 32])), "only the proven block is recorded");
        assert_eq!(migrated.accepted_intent_ids("qaspa-dev1x", Some(100), false), vec!["a".to_string()]);
        assert!(migrated.matching_unresolved("qaspa-dev1x", 100, false).is_none());
        preserved(&migrated);
        // and it survives the version 3 payload as proven
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = migrated.clone();
        let back = Payload::try_from_slice(&borsh::to_vec(&payload).unwrap()).unwrap().payment_keys.clone();
        assert_eq!(back.operation_chain("a"), migrated.operation_chain("a"));
        assert_eq!(back.operation("a").unwrap().state, OperationState::Accepted);
    }

    /// Resuming a migrated operation (`pq resume` submits it again, which anchors a fresh operation at the node's sink)
    /// never anchors it: an anchor after an earlier acceptance would hide that acceptance from every chain read and
    /// clear the migrated marker. Both outcomes: it was in fact accepted before the resume (the resubmission is
    /// refused), or it never was and the resubmission is accepted later.
    #[test]
    fn resuming_a_migrated_operation_keeps_it_unanchored_until_the_chain_proves_it() {
        use crate::storage::local::Payload;
        let mut inv = with_change_keys(2);
        inv.begin_operation("accepted", &devnet(), "qaspa-dev1x", 100, 50).unwrap();
        signed(&mut inv, "accepted", vec![input(1)]).unwrap();
        inv.mark_submitting("accepted", false).unwrap();
        inv.reconcile("accepted", &NodeEvidence { own_output_present: true, ..Default::default() }).unwrap();
        inv.begin_operation("pending", &devnet(), "qaspa-dev1y", 7, 50).unwrap();
        signed(&mut inv, "pending", vec![input(2)]).unwrap();
        inv.mark_submitting("pending", false).unwrap();
        inv.mark_submitted("pending").unwrap();
        let mut migrated = Payload::try_from_slice(&version_2_bytes(&inv)).unwrap().payment_keys.clone();

        for id in ["accepted", "pending"] {
            let bytes = borsh::to_vec(migrated.operation(id).unwrap().transaction.as_ref().unwrap()).unwrap();
            // what pq_resume -> pq_submit does: the possibly-submitted marker, then the anchor at the current sink
            let resent = migrated.mark_submitting(id, false).unwrap();
            assert_eq!(borsh::to_vec(&resent).unwrap(), bytes, "{id}: the original bytes go again");
            migrated.anchor_operation(id, [5; 32]).unwrap();
            let record = migrated.operation_chain(id).unwrap();
            assert_eq!((record.anchor, record.accepting_block), (None, None), "{id}: no anchor is added by a resume");
            assert!(record.needs_chain_proof(), "{id}");
            // the chain cannot be read: UTXO evidence alone (an own output) does not make it Accepted
            migrated
                .reconcile(id, &NodeEvidence { own_output_present: true, spent_by_later_operation: true, ..Default::default() })
                .unwrap();
            assert_ne!(migrated.operation(id).unwrap().state, OperationState::Accepted, "{id}");
        }

        // accepted before the resume: the node refuses the resubmission (inputs spent), and the read from the retention
        // root finds the original acceptance
        migrated
            .reconcile("accepted", &NodeEvidence { chain: Some(ChainAcceptance::AcceptedBy([8; 32])), ..Default::default() })
            .unwrap();
        assert_eq!(migrated.operation("accepted").unwrap().state, OperationState::Accepted);
        assert_eq!(migrated.operation_chain("accepted").unwrap().accepting_block, Some([8; 32]));
        assert!(migrated.matching_unresolved("qaspa-dev1x", 100, false).is_none(), "resolved: no push to a separate payment");

        // never accepted before: not yet on the chain, in the mempool after the resubmission, then accepted
        migrated
            .reconcile("pending", &NodeEvidence { in_mempool: true, chain: Some(ChainAcceptance::NotAccepted), ..Default::default() })
            .unwrap();
        assert_eq!(migrated.operation("pending").unwrap().state, OperationState::Submitted);
        assert!(migrated.operation_chain("pending").unwrap().needs_chain_proof());
        migrated
            .reconcile("pending", &NodeEvidence { chain: Some(ChainAcceptance::AcceptedBy([12; 32])), ..Default::default() })
            .unwrap();
        assert_eq!(migrated.operation("pending").unwrap().state, OperationState::Accepted);
        assert_eq!(migrated.operation_chain("pending").unwrap().anchor, None);

        // a version 3 operation still gets its first anchor, and keeps it
        migrated.begin_sweep("new", &devnet(), "qaspa-dev1z", 1000, 50).unwrap();
        migrated.attach_signed("new", vec![input(3)], None, 10, tx(3)).unwrap();
        migrated.anchor_operation("new", [6; 32]).unwrap();
        migrated.anchor_operation("new", [7; 32]).unwrap();
        assert_eq!(migrated.operation_chain("new").unwrap().anchor, Some([6; 32]));
    }

    /// Checks the serialized PQ payload budget for a synthetic six-input shape at the admitted key/operation caps.
    /// Variable metadata and other wallet records are not universally bounded by this fixture. The native LocalStore
    /// measurement separately covers the full encrypted file, durable replacement and restore.
    #[test]
    fn snapshot_bounds_are_measured() {
        use crate::storage::local::Payload;
        use kaspa_consensus_core::{subnets::SUBNETWORK_ID_NATIVE, tx::*};
        let mut inv = PaymentKeyInventory::default();
        for batch in 0..MAX_INVENTORY_KEYS / MAX_BATCH_KEYS {
            let mut n = 0u32;
            inv.generate_batch_with(&devnet(), &[(KeyRole::Change, MAX_BATCH_KEYS)], || {
                n += 1;
                let mut seed = [0u8; 32];
                seed[..4].copy_from_slice(&(batch as u32 * 1000 + n).to_le_bytes());
                PaymentKey::from_seed(&seed).map_err(mldsa)
            })
            .unwrap();
        }
        let before = borsh::to_vec(&inv).unwrap();
        let error = inv.generate_batch_with(&devnet(), &[(KeyRole::Receive, 1)], || unreachable!()).unwrap_err();
        assert!(error.to_string().contains("retained payment keys"), "{error}");
        assert_eq!(borsh::to_vec(&inv).unwrap(), before, "key-cap refusal changed the retained inventory");
        let keys_only = before.len();
        let largest = Transaction::new(
            0,
            (0..6u8)
                .map(|i| {
                    TransactionInput::new(TransactionOutpoint::new(kaspa_hashes::Hash::from_bytes([i; 32]), 0), vec![0; 3739], 0, 1)
                })
                .collect(),
            vec![TransactionOutput::new(1, ScriptPublicKey::from_vec(1, vec![0; 34])); 2],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        );
        for i in 0..MAX_OPERATIONS {
            inv.operations.push(PaymentOperation {
                id: format!("{:016x}-{i}", 1u64),
                chain: devnet(),
                destination: "qaspa-dev1".to_string() + &"q".repeat(60),
                amount: 1,
                sweep: false,
                max_fee: 1,
                state: OperationState::Accepted,
                inputs: (0..6).map(input).collect(),
                change: Some(([0; 32], 1)),
                fee: 1,
                transaction: Some(largest.clone()),
                attempts: 1,
                restored: false,
                from: vec![],
                source: None,
            });
        }
        assert!(inv.begin_operation("over", &devnet(), "qaspa-dev1x", 1, 1).is_err(), "operation limit");
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inv;
        let full = borsh::to_vec(&payload).unwrap().len();
        let start = std::time::Instant::now();
        let encrypted =
            crate::encryption::Decrypted::new(payload).encrypt(&Secret::from("x"), EncryptionKind::XChaCha20Poly1305).unwrap();
        let elapsed = start.elapsed();
        drop(encrypted);
        println!(
            "snapshot bounds: {MAX_INVENTORY_KEYS} keys = {keys_only} bytes; + {MAX_OPERATIONS} synthetic six-input operations = {full} bytes; serialize+encrypt {elapsed:?}"
        );
        // Native 1024-key/2048-record calibration measured 48,362,699 outer bytes. Another 1024 fresh keys with
        // sixteen uncovered batches add 75,856 serialized bytes. Keep explicit headroom and remeasure the full
        // 2048-by-2048 corner in LocalStore; this arithmetic is a projection, not a new native timing result.
        assert!(keys_only < 256 * 1024, "{keys_only}");
        assert!(full < 64 * 1024 * 1024, "{full}");
    }

    #[test]
    fn payload_zeroize_wipes_payment_key_seeds() {
        use crate::storage::local::Payload;
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inventory(&[(KeyRole::Receive, 2), (KeyRole::Payout, 1)]);
        assert!(payload.payment_keys.keys.iter().all(|k| *k.seed != [0; 32]));
        payload.zeroize();
        assert!(payload.payment_keys.keys.iter().all(|k| *k.seed == [0; 32]), "Payload::zeroize left payment key seeds");
    }

    #[test]
    fn inventory_is_bounded() {
        let mut inv = PaymentKeyInventory::default();
        assert!(inv.generate_batch_with(&devnet(), &[(KeyRole::Receive, MAX_BATCH_KEYS + 1)], || unreachable!()).is_err());
        assert!(inv.generate_batch_with(&devnet(), &[(KeyRole::Receive, 0)], || unreachable!()).is_err());
    }
}

// ~~~ ordinary payment operations (P1-05)

/// An operation's place on the node's selected chain. A record with neither an anchor nor an accepting block marks an
/// operation migrated from a version 2 payload (possibly submitted, or with its cached acceptance dropped): it needs a
/// selected-chain block accepting it (read from the node's retention root) before it is Accepted.
#[derive(Clone, Debug, Default, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub struct OperationChain {
    pub id: String,
    /// the node's sink when the operation was first submitted: its transaction can only be accepted after it
    pub anchor: Option<[u8; 32]>,
    /// the selected-chain block that accepted the transaction, as last reconciled
    pub accepting_block: Option<[u8; 32]>,
}

/// What the selected chain says about a transaction, read from the operation's accepting block or anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainAcceptance {
    /// this selected-chain block accepts the transaction now
    AcceptedBy([u8; 32]),
    /// no block of the current selected chain after the anchor (or replacing the old accepting block) accepts it
    NotAccepted,
}

/// What the node shows about an operation's transaction, gathered by the wallet backend for [`PaymentKeyInventory::reconcile`].
#[derive(Clone, Debug, Default)]
pub struct NodeEvidence {
    /// one of the operation's inputs is in the node's UTXO set
    pub any_input_unspent: bool,
    /// an output of this transaction (payment or change) is in the node's UTXO set
    pub own_output_present: bool,
    /// a descendant's exact transaction output is present in the current node UTXO view
    pub spent_by_later_operation: bool,
    /// the node's mempool holds the transaction
    pub in_mempool: bool,
    /// the selected chain's answer; None when the operation has no anchor or the chain could not be read
    pub chain: Option<ChainAcceptance>,
}

/// A spent outpoint and what it held, as the node reported it when the operation was prepared.
#[derive(Clone, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
pub struct ReservedInput {
    pub transaction_id: [u8; 32],
    pub index: u32,
    pub amount: u64,
    pub commitment: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationState {
    /// intent confirmed and change key reserved; nothing signed
    Preparing,
    /// signed bytes persisted, never handed to a node
    Signed,
    /// the possibly-submitted marker: committed before every submission attempt. A crash or a lost reply leaves
    /// the operation here: unknown, never released
    Submitting,
    /// a node accepted the submission into its mempool
    Submitted,
    /// Last known acceptance. Retained if later checks lack evidence, still subject to reorg.
    Accepted,
    /// cancelled before any submission; its inputs are released
    Cancelled,
    /// restored from a backup before it was signed: what happened to it later is unknown, so it is never prepared
    /// again. A payment with the same intent is a separate, newly confirmed operation.
    Abandoned,
}

/// One logical payment: the confirmed intent, its reservations and the exact signed transaction.
#[derive(Clone, Debug, BorshSerialize, BorshDeserialize)]
pub struct PaymentOperation {
    pub id: String,
    pub chain: [u8; 32],
    pub destination: String,
    /// what leaves the wallet: the payment output for an ordinary send; inputs total for a send-all (`sweep`), whose
    /// single output is `amount - fee`
    pub amount: u64,
    /// send-all: spends exactly the selected outputs, no change, the recipient's output pays the fee
    pub sweep: bool,
    /// coin control confirmed with the intent: only these outputs may fund it (empty: any eligible output)
    pub from: Vec<([u8; 32], u32)>,
    /// the confirmed fee envelope: a signed transaction paying more is never accepted for this operation
    pub max_fee: u64,
    pub state: OperationState,
    pub inputs: Vec<ReservedInput>,
    /// the reserved change key's commitment and the change amount
    pub change: Option<([u8; 32], u64)>,
    pub fee: u64,
    /// the original signed transaction; every (re)submission sends exactly this
    pub transaction: Option<kaspa_consensus_core::tx::Transaction>,
    pub attempts: u32,
    /// restored from a backup: the record may be stale. A restored signed operation is resubmitted only on an explicit
    /// request, since it may have been cancelled or superseded after the backup.
    pub restored: bool,
    /// the single source address of a bounded `send-from` payment (payload version 5); a preparation interrupted before
    /// signing is resumed only against this source, never from the whole wallet
    pub source: Option<String>,
}

impl PaymentOperation {
    fn check_original_inputs(&self, reserved: &[ReservedInput], tx: &kaspa_consensus_core::tx::Transaction) -> Result<()> {
        let suite = profile_for_chain(&self.chain)?.payment_suite();
        if reserved.is_empty() || reserved.len() != tx.inputs.len() {
            return Err(Error::custom("payment original does not match its reserved inputs"));
        }
        for (record, input) in reserved.iter().zip(&tx.inputs) {
            let (_, public_key) = kaspa_txscript::parse_pq_signature_script_for_suite(suite, &input.signature_script)
                .map_err(|err| Error::custom(err.to_string()))?;
            if record.index != input.previous_outpoint.index
                || record.transaction_id != input.previous_outpoint.transaction_id.as_bytes()
                || record.commitment != payment_commitment_for_suite(suite, public_key).map_err(mldsa)?
            {
                return Err(Error::custom("payment original does not match its reserved inputs"));
            }
        }
        Ok(())
    }

    /// Whether its inputs are reserved: signed and not cancelled. Accepted operations keep them (they are spent).
    pub fn holds_inputs(&self) -> bool {
        matches!(
            self.state,
            OperationState::Signed | OperationState::Submitting | OperationState::Submitted | OperationState::Accepted
        )
    }

    /// The transaction ID, once signed.
    pub fn txid(&self) -> Option<kaspa_consensus_core::tx::TransactionId> {
        self.transaction.as_ref().map(|tx| tx.id())
    }

    /// The full transaction hash, covering witnesses: evidence that the saved bytes are the ones first signed (a new
    /// signature over the same transaction has the same ID but another full hash).
    pub fn full_hash(&self) -> Option<kaspa_hashes::Hash> {
        self.transaction.as_ref().map(kaspa_consensus_core::hashing::tx::hash)
    }

    /// SHA-256 over the inputs' signature scripts in order: comparable with what a node holds for the transaction.
    pub fn witness_sha256(&self) -> Option<[u8; 32]> {
        self.transaction.as_ref().map(|tx| {
            let mut hash = Sha256::new();
            for input in &tx.inputs {
                hash.update(&input.signature_script);
            }
            hash.finalize().into()
        })
    }
}

impl OperationChain {
    /// The migrated-acceptance marker: no anchor and no accepting block.
    pub fn needs_chain_proof(&self) -> bool {
        self.anchor.is_none() && self.accepting_block.is_none()
    }
}

impl PaymentKeyInventory {
    pub fn operations(&self) -> &[PaymentOperation] {
        &self.operations
    }

    /// Candidate descendants from the original signed transactions, not cached status or reservation metadata.
    /// Their presence in storage is not acceptance evidence; the caller must observe an exact descendant output
    /// in the same current node snapshot as the root's inputs.
    pub(crate) fn descendant_operations(&self, root: &PaymentOperation) -> Vec<&PaymentOperation> {
        let Some(root_txid) = root.txid() else { return Vec::new() };
        let mut reachable = std::collections::HashSet::from([root_txid]);
        let mut descendants = Vec::new();
        loop {
            let count = descendants.len();
            for op in &self.operations {
                if op.chain != root.chain || !op.holds_inputs() {
                    continue;
                }
                let Some(tx) = &op.transaction else { continue };
                let txid = tx.id();
                if !reachable.contains(&txid)
                    && tx.inputs.iter().any(|input| reachable.contains(&input.previous_outpoint.transaction_id))
                {
                    reachable.insert(txid);
                    descendants.push(op);
                }
            }
            if descendants.len() == count {
                return descendants;
            }
        }
    }

    pub fn operation(&self, id: &str) -> Result<&PaymentOperation> {
        self.operations.iter().find(|o| o.id == id).ok_or_else(|| Error::custom(format!("no payment operation {id}")))
    }

    fn operation_mut(&mut self, id: &str) -> Result<&mut PaymentOperation> {
        self.operations.iter_mut().find(|o| o.id == id).ok_or_else(|| Error::custom(format!("no payment operation {id}")))
    }

    /// Outpoints reserved by signed, not cancelled operations other than `except`.
    pub fn reserved_outpoints(&self, except: Option<&str>) -> std::collections::HashSet<([u8; 32], u32)> {
        self.operations
            .iter()
            .filter(|o| o.holds_inputs() && Some(o.id.as_str()) != except)
            .flat_map(|o| o.inputs.iter().map(|i| (i.transaction_id, i.index)))
            .collect()
    }

    /// Starts (or finds) the operation `id` for this exact intent and reserves its change key. Returns the change
    /// destination. The same id with a different intent is refused: a changed intent is a new operation.
    pub fn begin_operation(&mut self, id: &str, chain: &[u8; 32], destination: &str, amount: u64, max_fee: u64) -> Result<Address> {
        self.ensure_chain(chain)?;
        match self.operations.iter().find(|o| o.id == id) {
            Some(op) if (&op.chain, op.destination.as_str(), op.amount, op.max_fee) != (chain, destination, amount, max_fee) => {
                return Err(Error::custom(format!("payment operation {id} was confirmed with a different intent")));
            }
            Some(_) => {}
            None => {
                self.check_operation_capacity()?;
                if amount == 0 {
                    return Err(Error::custom("the payment amount must be positive"));
                }
                self.operations.push(PaymentOperation {
                    id: id.to_string(),
                    chain: *chain,
                    destination: destination.to_string(),
                    amount,
                    max_fee,
                    state: OperationState::Preparing,
                    inputs: vec![],
                    change: None,
                    fee: 0,
                    transaction: None,
                    attempts: 0,
                    restored: false,
                    sweep: false,
                    from: vec![],
                    source: None,
                });
            }
        }
        if self.operation(id)?.sweep {
            return Err(Error::custom(format!("payment operation {id} is a send-all")));
        }
        let change = self.reserve(KeyRole::Change, id)?.clone();
        change.address(chain)
    }

    /// Records the coin control confirmed with operation `id` (set once, before it is prepared).
    pub fn set_operation_inputs(&mut self, id: &str, mut from: Vec<([u8; 32], u32)>) -> Result<()> {
        from.sort();
        from.dedup();
        let op = self.operation_mut(id)?;
        if op.state != OperationState::Preparing || (!op.from.is_empty() && op.from != from) {
            return Err(Error::custom(format!("payment operation {id} already has its inputs confirmed")));
        }
        op.from = from;
        Ok(())
    }

    /// Records the single source address a bounded payment `id` draws from (set once, before it is prepared).
    pub fn set_operation_source(&mut self, id: &str, source: &Address) -> Result<()> {
        let op = self.operation_mut(id)?;
        if op.state != OperationState::Preparing || op.source.as_deref().is_some_and(|stored| stored != source.to_string()) {
            return Err(Error::custom(format!("payment operation {id} already has its source fixed")));
        }
        op.source = Some(source.to_string());
        Ok(())
    }

    /// Starts (or finds) the send-all `id` of `total` sompi of selected outputs to `destination`. It has no change.
    pub fn begin_sweep(&mut self, id: &str, chain: &[u8; 32], destination: &str, total: u64, max_fee: u64) -> Result<()> {
        self.ensure_chain(chain)?;
        // a new payment from a recovered root, send-all included, follows the explicit reuse acknowledgement (A6.3)
        if !self.operations.iter().any(|o| o.id == id) {
            self.check_recovery_acknowledged()?;
        }
        match self.operations.iter().find(|o| o.id == id) {
            Some(op)
                if (&op.chain, op.destination.as_str(), op.amount, op.max_fee, op.sweep)
                    != (chain, destination, total, max_fee, true) =>
            {
                Err(Error::custom(format!("payment operation {id} was confirmed with a different intent")))
            }
            Some(_) => Ok(()),
            None if total <= max_fee => Err(Error::custom("the spendable total does not exceed the fee envelope")),
            None => {
                self.check_operation_capacity()?;
                self.operations.push(PaymentOperation {
                    id: id.to_string(),
                    chain: *chain,
                    destination: destination.to_string(),
                    amount: total,
                    sweep: true,
                    max_fee,
                    state: OperationState::Preparing,
                    inputs: vec![],
                    change: None,
                    fee: 0,
                    transaction: None,
                    attempts: 0,
                    restored: false,
                    from: vec![],
                    source: None,
                });
                Ok(())
            }
        }
    }

    fn check_operation_capacity(&self) -> Result<()> {
        if self.operations.len() >= MAX_OPERATIONS {
            return Err(Error::custom(format!(
                "the wallet holds {} retained payment records (limit {MAX_OPERATIONS}); new payments, including spending late funds, are stopped; existing original retries, reconciliation and backup export remain available",
                self.operations.len()
            )));
        }
        Ok(())
    }

    /// Records the signed transaction of a `Preparing` operation. Refuses a cancelled or already signed operation,
    /// inputs another operation holds, a change output to any but the reserved key, and a fee above the envelope.
    pub fn attach_signed(
        &mut self,
        id: &str,
        inputs: Vec<ReservedInput>,
        change: Option<([u8; 32], u64)>,
        fee: u64,
        transaction: kaspa_consensus_core::tx::Transaction,
    ) -> Result<()> {
        let taken = self.reserved_outpoints(Some(id));
        if let Some(input) = inputs.iter().find(|i| taken.contains(&(i.transaction_id, i.index))) {
            return Err(Error::custom(format!(
                "input {}:{} is reserved by another payment",
                input.transaction_id.as_slice().to_hex(),
                input.index
            )));
        }
        let change_key = KeyState::Allocated(id.to_string());
        // an acknowledged recovery binds every operation's change to the one designated recovery change key
        let recovery_change = if self.recovery_ready() { self.recovery_key(KeyRole::Change).ok() } else { None };
        if let Some((commitment, _)) = &change
            && !self.keys.iter().any(|k| &k.commitment == commitment && k.role == KeyRole::Change && k.state == change_key)
            && recovery_change.is_none_or(|index| &self.keys[index].commitment != commitment)
        {
            return Err(Error::custom("the change output does not use the operation's reserved change key"));
        }
        let op = self.operation_mut(id)?;
        if op.sweep && (change.is_some() || inputs.iter().map(|i| i.amount).sum::<u64>() != op.amount) {
            return Err(Error::custom("a send-all spends exactly its confirmed total and has no change"));
        }
        if op.state != OperationState::Preparing {
            return Err(Error::custom(format!("payment operation {id} is {:?}, not preparing", op.state)));
        }
        if fee > op.max_fee {
            return Err(Error::custom(format!("the fee {fee} exceeds the confirmed maximum {}", op.max_fee)));
        }
        if profile_for_chain(&op.chain)?.payment_suite() == PaymentSuite::Mldsa87 {
            op.check_original_inputs(&inputs, &transaction)?;
        }
        op.inputs = inputs;
        op.change = change;
        op.fee = fee;
        op.transaction = Some(transaction);
        op.state = OperationState::Signed;
        Ok(())
    }

    /// Commits the possibly-submitted marker before a submission of the original bytes; returns them. A restored
    /// operation that was only signed needs `allow_restored`.
    pub fn mark_submitting(&mut self, id: &str, allow_restored: bool) -> Result<kaspa_consensus_core::tx::Transaction> {
        let op = self.operation_mut(id)?;
        if op.restored && op.state == OperationState::Signed && !allow_restored {
            return Err(Error::custom(format!(
                "payment operation {id} was restored from a backup and may have been cancelled or superseded since; resume it explicitly as restored"
            )));
        }
        match op.state {
            OperationState::Signed | OperationState::Submitting | OperationState::Submitted => {
                op.state = OperationState::Submitting;
                op.attempts += 1;
                op.transaction.clone().ok_or_else(|| Error::custom("signed operation without its transaction"))
            }
            ref state => Err(Error::custom(format!("payment operation {id} is {state:?} and cannot be submitted"))),
        }
    }

    /// The operation's selected-chain record, if it has one.
    pub fn operation_chain(&self, id: &str) -> Option<&OperationChain> {
        self.chain.iter().find(|c| c.id == id)
    }

    fn chain_mut(&mut self, id: &str) -> &mut OperationChain {
        match self.chain.iter().position(|c| c.id == id) {
            Some(i) => &mut self.chain[i],
            None => {
                self.chain.push(OperationChain { id: id.to_string(), ..Default::default() });
                self.chain.last_mut().unwrap()
            }
        }
    }

    /// Records the node's sink before the operation's first submission; later submissions keep the first anchor.
    /// Only an operation without a chain record gets one: an existing record keeps its anchor, and a migrated record
    /// (no anchor) never gets one. A resubmission's sink says nothing about an acceptance before it, and anchoring
    /// there would hide an earlier acceptance from every later chain read and clear the migrated marker.
    pub fn anchor_operation(&mut self, id: &str, sink: [u8; 32]) -> Result<()> {
        self.operation(id)?;
        if self.operation_chain(id).is_none() {
            self.chain.push(OperationChain { id: id.to_string(), anchor: Some(sink), accepting_block: None });
        }
        Ok(())
    }

    pub fn mark_submitted(&mut self, id: &str) -> Result<()> {
        let op = self.operation_mut(id)?;
        if op.state == OperationState::Submitting {
            op.state = OperationState::Submitted;
        }
        Ok(())
    }

    /// The node's view no longer shows the transaction accepted (a reorg): back to submitted, inputs still reserved.
    pub fn mark_unaccepted(&mut self, id: &str) -> Result<()> {
        let op = self.operation_mut(id)?;
        if op.state == OperationState::Accepted {
            op.state = OperationState::Submitted;
        }
        Ok(())
    }

    /// A new operation id in this profile's retry scope.
    pub fn new_operation_id(&mut self) -> String {
        if self.retry_scope == 0 {
            self.retry_scope = rand::random::<u64>() | 1;
        }
        self.next_operation += 1;
        format!("{:016x}-{}", self.retry_scope, self.next_operation)
    }

    /// Accepted records with the exact send intent. Callers must revalidate these against the current selected chain
    /// before treating them as resolved and allowing a new operation with the same intent.
    pub(crate) fn accepted_intent_ids(&self, destination: &str, amount: Option<u64>, sweep: bool) -> Vec<String> {
        self.operations
            .iter()
            .filter(|operation| {
                operation.state == OperationState::Accepted
                    && operation.destination == destination
                    && operation.sweep == sweep
                    && amount.is_none_or(|amount| operation.amount == amount)
            })
            .map(|operation| operation.id.clone())
            .collect()
    }

    /// An unresolved operation (not yet known accepted, not cancelled) with the same intent: an ordinary payment of
    /// the same amount to the same destination, or (`sweep`) any send-all to the same destination.
    pub fn matching_unresolved(&self, destination: &str, amount: u64, sweep: bool) -> Option<&PaymentOperation> {
        self.operations.iter().find(|o| {
            o.destination == destination
                && o.sweep == sweep
                && (sweep || o.amount == amount)
                && matches!(
                    o.state,
                    OperationState::Preparing | OperationState::Signed | OperationState::Submitting | OperationState::Submitted
                )
        })
    }

    /// After a restore: a new retry scope, and the restored operations marked stale. Unsigned ones are abandoned (their
    /// later fate is unknown and nothing signed survives); signed ones need an explicit request before resubmission.
    /// `scope` 0 defers the scope to the first new operation, so every copy of an exported artifact draws its own.
    pub fn restore_operations(&mut self, scope: u64) {
        self.retry_scope = scope;
        self.next_operation = 0;
        for op in &mut self.operations {
            op.restored = true;
            if op.state == OperationState::Preparing {
                op.state = OperationState::Abandoned;
            }
        }
    }

    /// Applies current node evidence to a submitted, possibly submitted or accepted operation. Spent inputs alone
    /// never identify their spender, even without a restore: entering Accepted requires exact evidence, an output of
    /// this transaction or a proven descendant in the node's UTXO view, or a selected-chain block accepting it.
    /// An accepted operation reopens when one of its inputs is unspent again, or when the selected chain no longer
    /// accepts it (its accepting block was reorganized away and no replacement block accepts it, as after a
    /// conflicting spend). Outputs spent later are not a reason. Inputs stay reserved throughout.
    pub fn reconcile(&mut self, id: &str, evidence: &NodeEvidence) -> Result<()> {
        self.reconcile_observed(id, evidence).map(|_| ())
    }

    /// True only if this observation proves acceptance. An inconclusive observation can leave a prior
    /// Accepted journal entry in place without confirming it again.
    pub(crate) fn reconcile_observed(&mut self, id: &str, evidence: &NodeEvidence) -> Result<bool> {
        let needs_chain_proof = self.operation_chain(id).is_some_and(OperationChain::needs_chain_proof);
        let op = self.operation_mut(id)?;
        if !matches!(op.state, OperationState::Submitting | OperationState::Submitted | OperationState::Accepted) {
            return Ok(false);
        }
        let on_chain = match evidence.chain {
            Some(ChainAcceptance::AcceptedBy(block)) => Some(Some(block)),
            Some(ChainAcceptance::NotAccepted) => Some(None),
            None => None,
        };
        // An explicit selected-chain negative is authoritative over a stale UTXO snapshot. Only when the
        // chain read is unavailable may an own output or exact descendant prove acceptance by UTXO evidence, and
        // never for an operation whose cached acceptance was dropped by a migration.
        let accepted = !evidence.any_input_unspent
            && match on_chain {
                Some(Some(_)) => true,
                Some(None) => false,
                None => !needs_chain_proof && (evidence.own_output_present || evidence.spent_by_later_operation),
            };
        if accepted {
            op.state = OperationState::Accepted;
        } else {
            // Without a selected-chain answer, once its outputs are spent (by the recipient, or a send-all without
            // change) UTXO evidence is gone for good: only an input back in the UTXO set reopens it.
            if op.state == OperationState::Accepted && (evidence.any_input_unspent || on_chain == Some(None)) {
                op.state = OperationState::Submitted;
            }
            if evidence.in_mempool && op.state == OperationState::Submitting {
                op.state = OperationState::Submitted;
            }
        }
        let retained_acceptance = op.state == OperationState::Accepted;
        if let Some(block) = on_chain {
            self.chain_mut(id).accepting_block = if retained_acceptance { block } else { None };
        } else if !retained_acceptance && let Some(chain) = self.chain.iter_mut().find(|c| c.id == id) {
            chain.accepting_block = None;
        }
        Ok(accepted)
    }

    /// Cancels an operation that was never handed to a node. Its inputs are released. Its change key is released too
    /// if nothing was ever signed (its destination never left memory); once signed, it stays allocated.
    pub fn cancel_operation(&mut self, id: &str) -> Result<()> {
        let op = self.operation_mut(id)?;
        match op.state {
            OperationState::Preparing => {
                op.state = OperationState::Cancelled;
                let held = KeyState::Allocated(id.to_string());
                for key in self.keys.iter_mut().filter(|k| k.state == held && k.role == KeyRole::Change) {
                    key.state = KeyState::Fresh;
                }
                Ok(())
            }
            OperationState::Signed | OperationState::Cancelled => {
                op.state = OperationState::Cancelled;
                Ok(())
            }
            ref state => {
                Err(Error::custom(format!("payment operation {id} is {state:?}: it may have reached a node and cannot be cancelled")))
            }
        }
    }
}
