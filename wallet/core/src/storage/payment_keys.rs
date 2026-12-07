//!
//! Typed compact PQ payment keys (P1-04): a bounded inventory of independently generated keys inside the existing
//! encrypted wallet payload, their verified backup coverage and their allocation to one logical operation each.
//!
//! Key material is Core's payment contract v1 (`docs/protocol/PQ_PAYMENT_V1.md`): ML-DSA-44 suite 1, a 32-byte
//! `ml-dsa-seed` of version 1, reconstructed only by [`PaymentKey::from_seed`] and identified by its
//! [`payment_commitment`]. Every key is generated independently; nothing here derives keys from a master seed.
//!
//! A batch is committed **uncovered**. It becomes covered only after an exported artifact was imported into an
//! isolated profile and found to hold exactly this batch ([`Coverage`]), and the user separately acknowledged keeping
//! that artifact outside this device ([`Custody`]). Only keys of covered batches are allocated, and an allocation is
//! durable before its destination is returned.
//!

use crate::imports::*;
use kaspa_addresses::Version;
use kaspa_mldsa::{PAYMENT_SEED_LEN, PAYMENT_SEED_VERSION, PAYMENT_SUITE, PaymentKey, payment_commitment};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

fn mldsa(err: kaspa_mldsa::MlDsaError) -> Error {
    Error::custom(format!("payment key: {err}"))
}

/// Material kind `ml-dsa-seed`.
pub const MATERIAL_ML_DSA_SEED: u8 = 1;
/// Keys in one generated batch.
pub const MAX_BATCH_KEYS: usize = 64;
/// Keys in one wallet. One record is about 110 bytes, so a full inventory adds about 110 KiB to the snapshot. Spent
/// and allocated keys are never removed; generation stops here instead.
pub const MAX_INVENTORY_KEYS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyRole {
    Receive,
    Change,
    /// a deliberately configured mining payout destination; may receive many rewards
    Payout,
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
    seed: [u8; PAYMENT_SEED_LEN],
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
        let seed: [u8; PAYMENT_SEED_LEN] =
            key.seed().try_into().map_err(|_| Error::custom("payment key seed has an unexpected length"))?;
        let commitment = payment_commitment(key.public_key().as_bytes()).map_err(mldsa)?;
        Ok(Self {
            material: MATERIAL_ML_DSA_SEED,
            version: PAYMENT_SEED_VERSION,
            suite: PAYMENT_SUITE,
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

    /// Reconstructs the key and checks that it is the one this record names. Rejects any other material.
    pub fn reconstruct(&self) -> Result<PaymentKey> {
        if (self.material, self.version, self.suite) != (MATERIAL_ML_DSA_SEED, PAYMENT_SEED_VERSION, PAYMENT_SUITE) {
            return Err(Error::custom(format!(
                "unsupported payment key material kind {} version {} suite {}",
                self.material, self.version, self.suite
            )));
        }
        let key = PaymentKey::from_seed(&self.seed).map_err(mldsa)?;
        if payment_commitment(key.public_key().as_bytes()).map_err(mldsa)? != self.commitment {
            return Err(Error::custom(format!("payment key {} does not match its commitment", self.commitment.as_slice().to_hex())));
        }
        Ok(key)
    }

    /// The compact PQ destination of this key on `chain`.
    pub fn address(&self, chain: &[u8; 32]) -> Result<Address> {
        Ok(Address::new(prefix_for_chain(chain)?, Version::PubKeyMLDSAHash, &self.commitment))
    }

    /// Everything but the seed and the state: what a backup must reproduce exactly.
    fn identity(&self) -> impl Iterator<Item = u8> + '_ {
        [self.material, self.version, self.suite, self.role as u8].into_iter().chain(self.commitment).chain(self.batch.to_le_bytes())
    }
}

/// The address prefix of a supported chain. Only `pq-devnet-1` is defined by payment contract v1.
pub fn prefix_for_chain(chain: &[u8; 32]) -> Result<Prefix> {
    match kaspa_consensus_core::config::params::pq_devnet_params().pq_chain_id {
        Some(devnet) if &devnet == chain => Ok(Prefix::PqDevnet),
        _ => Err(Error::custom(format!("unsupported payment chain {}", chain.as_slice().to_hex()))),
    }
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
}

impl PaymentKeyInventory {
    pub fn batches(&self) -> &[KeyBatch] {
        &self.batches
    }

    pub fn keys(&self) -> &[PaymentKeyRecord] {
        &self.keys
    }

    pub fn is_empty(&self) -> bool {
        self.batches.is_empty() && self.keys.is_empty()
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
        self.generate_batch_with(chain, roles, || PaymentKey::generate().map_err(mldsa))
    }

    pub(crate) fn generate_batch_with(
        &mut self,
        chain: &[u8; 32],
        roles: &[(KeyRole, usize)],
        mut generate: impl FnMut() -> Result<PaymentKey>,
    ) -> Result<u32> {
        prefix_for_chain(chain)?;
        let count: usize = roles.iter().map(|(_, n)| n).sum();
        if count == 0 || count > MAX_BATCH_KEYS {
            return Err(Error::custom(format!("a payment key batch holds 1 to {MAX_BATCH_KEYS} keys, not {count}")));
        }
        if self.keys.len() + count > MAX_INVENTORY_KEYS {
            return Err(Error::custom(format!("the wallet holds at most {MAX_INVENTORY_KEYS} payment keys")));
        }
        let id = self.batches.iter().map(|b| b.id + 1).max().unwrap_or(0);
        let mut keys = Vec::with_capacity(count);
        for (role, n) in roles {
            for _ in 0..*n {
                keys.push(PaymentKeyRecord::new(&generate()?, *role, id)?);
            }
        }
        self.keys.extend(keys);
        let digest = self.batch_digest(id, chain);
        self.batches.push(KeyBatch { id, chain: *chain, digest, coverage: None });
        Ok(id)
    }

    /// Checks every key and batch: material, reconstruction, unique commitments and unchanged batch digests.
    pub fn validate(&self) -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        for key in &self.keys {
            key.reconstruct()?;
            if !seen.insert(key.commitment) {
                return Err(Error::custom(format!("payment key {} appears twice", key.commitment.as_slice().to_hex())));
            }
            self.batch(key.batch)?;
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
        Ok(())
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
            b.reconstruct()?;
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

    /// Reserves a covered key of `role` for `operation`, or returns the key it already holds. The caller must durably
    /// commit before using the destination.
    pub fn reserve(&mut self, role: KeyRole, operation: &str) -> Result<&PaymentKeyRecord> {
        if operation.is_empty() {
            return Err(Error::custom("an operation id is required"));
        }
        let held = KeyState::Allocated(operation.to_string());
        let index = match self.keys.iter().position(|k| k.role == role && k.state == held) {
            Some(index) => index,
            None => {
                let covered: Vec<u32> = self.batches.iter().filter(|b| b.is_covered()).map(|b| b.id).collect();
                let index = self
                    .keys
                    .iter()
                    .position(|k| k.role == role && k.state == KeyState::Fresh && covered.contains(&k.batch))
                    .ok_or(Error::PaymentKeysExhausted(role))?;
                self.keys[index].reconstruct()?;
                self.keys[index].state = held;
                index
            }
        };
        Ok(&self.keys[index])
    }

    /// After restoring from a backup: every key the backup lists as fresh may have been handed out after the backup
    /// was made. Keep them owned and watched, but never hand them out again.
    pub fn retire_fresh_keys(&mut self) -> usize {
        let mut retired = 0;
        for key in self.keys.iter_mut().filter(|k| k.state == KeyState::Fresh) {
            key.state = KeyState::Retired;
            retired += 1;
        }
        retired
    }

    /// Every owned destination, for discovery: all keys in every state.
    pub fn addresses(&self) -> Result<Vec<(Address, &PaymentKeyRecord)>> {
        self.keys.iter().map(|k| Ok((k.address(&self.batch(k.batch)?.chain)?, k))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devnet() -> [u8; 32] {
        kaspa_consensus_core::config::params::pq_devnet_params().pq_chain_id.unwrap()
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
    fn records_bind_contract_material_and_reconstruct() {
        let inv = inventory(&[(KeyRole::Receive, 1), (KeyRole::Change, 1), (KeyRole::Payout, 1)]);
        inv.validate().unwrap();
        for key in &inv.keys {
            assert_eq!((key.material, key.version, key.suite), (1, 1, 1));
            let rebuilt = key.reconstruct().unwrap();
            assert_eq!(payment_commitment(rebuilt.public_key().as_bytes()).unwrap(), key.commitment);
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
                i.keys.iter().map(|k| (k.commitment, k.seed, k.role, k.batch, k.state.clone())).collect::<Vec<_>>(),
                i.batches.iter().map(|b| (b.id, b.chain, b.digest, b.coverage.clone())).collect::<Vec<_>>(),
            )
        };
        assert_eq!(view(&back), view(&inv));
        let mut dup = inv.clone();
        let batch = dup.batches[0].clone();
        dup.batches.push(batch);
        assert!(dup.validate().is_err(), "duplicate batch id");
    }

    #[test]
    fn inventory_is_bounded() {
        let mut inv = PaymentKeyInventory::default();
        assert!(inv.generate_batch_with(&devnet(), &[(KeyRole::Receive, MAX_BATCH_KEYS + 1)], || unreachable!()).is_err());
        assert!(inv.generate_batch_with(&devnet(), &[(KeyRole::Receive, 0)], || unreachable!()).is_err());
    }
}
