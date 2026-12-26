//!
//! Ephemeral key storage for stealth transactions.
//!
//! Stores the pre-computed spending keys for received stealth UTXOs.
//! Keys are encrypted at rest using the wallet secret.
//!

use crate::deterministic::AccountId;
use crate::encryption::{Decrypted, Encrypted, EncryptionKind, sha256_hash};
use crate::error::Error;
use crate::result::Result;
use borsh::{BorshDeserialize, BorshSerialize};
use dashmap::DashMap;
use kaspa_consensus_core::network::NetworkId;
use kaspa_consensus_core::tx::TransactionOutpoint;
use kaspa_utils::hex::ToHex;
use kaspa_wallet_keys::secret::Secret;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use workflow_log::log_debug;
use workflow_store::fs;
use zeroize::{Zeroize, Zeroizing};

// ============================================================================
// DATA STRUCTURES
// ============================================================================

/// Status of an ephemeral key
#[derive(Clone, Debug, BorshSerialize, BorshDeserialize, Serialize, Deserialize, PartialEq, Eq)]
pub enum EphemeralKeyStatus {
    /// UTXO is in mempool or recently added (not yet confirmed)
    Pending { added_daa_score: u64 },
    /// UTXO has sufficient confirmations
    Confirmed { confirmed_daa_score: u64 },
    /// The delegation does not cover the UTXO, but the key is kept
    Orphaned { reason: OrphanReason },
    /// The key was removed after the validity window expired
    Expired,
}

#[derive(Clone, Debug, BorshSerialize, BorshDeserialize, Serialize, Deserialize, PartialEq, Eq)]
pub enum OrphanReason {
    DelegationExpired,
    DelegationRevoked,
    AnchorMismatch,
    NoDelegation,
}

impl Default for EphemeralKeyStatus {
    fn default() -> Self {
        Self::Pending { added_daa_score: 0 }
    }
}

/// Data needed to spend a stealth UTXO
#[derive(Clone, BorshSerialize, BorshDeserialize, Serialize, Deserialize)]
pub struct EphemeralKeyData {
    /// Pre-computed spending secret key (32 bytes)
    #[serde(with = "kaspa_utils::serde_bytes")]
    pub spending_secret: Vec<u8>,
    /// Blinding factor used in derivation (32 bytes)
    #[serde(with = "kaspa_utils::serde_bytes")]
    pub blinding_factor: Vec<u8>,
    /// Destination public key P_dest (33 bytes compressed)
    #[serde(with = "kaspa_utils::serde_bytes")]
    pub destination_pubkey: Vec<u8>,
}

impl EphemeralKeyData {
    /// Creates a new EphemeralKeyData from fixed-size arrays (compressed pubkey 33 bytes)
    pub fn new(spending_secret: [u8; 32], blinding_factor: [u8; 32], destination_pubkey: [u8; 33]) -> Self {
        Self {
            spending_secret: spending_secret.to_vec(),
            blinding_factor: blinding_factor.to_vec(),
            destination_pubkey: destination_pubkey.to_vec(),
        }
    }

    /// Creates a new EphemeralKeyData with x-only pubkey (32 bytes)
    pub fn new_xonly(spending_secret: [u8; 32], blinding_factor: [u8; 32], destination_pubkey: [u8; 32]) -> Self {
        Self {
            spending_secret: spending_secret.to_vec(),
            blinding_factor: blinding_factor.to_vec(),
            destination_pubkey: destination_pubkey.to_vec(),
        }
    }

    /// Returns the spending secret as a fixed-size array
    pub fn spending_secret_bytes(&self) -> Option<[u8; 32]> {
        self.spending_secret.as_slice().try_into().ok()
    }

    /// Returns the blinding factor as a fixed-size array
    pub fn blinding_factor_bytes(&self) -> Option<[u8; 32]> {
        self.blinding_factor.as_slice().try_into().ok()
    }

    /// Returns the destination pubkey as a fixed-size array (compressed, 33 bytes)
    pub fn destination_pubkey_bytes(&self) -> Option<[u8; 33]> {
        self.destination_pubkey.as_slice().try_into().ok()
    }

    /// Returns the destination pubkey as a fixed-size array (x-only, 32 bytes)
    pub fn destination_pubkey_xonly_bytes(&self) -> Option<[u8; 32]> {
        self.destination_pubkey.as_slice().try_into().ok()
    }
}

impl Zeroize for EphemeralKeyData {
    fn zeroize(&mut self) {
        self.spending_secret.zeroize();
        self.blinding_factor.zeroize();
    }
}

impl Drop for EphemeralKeyData {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl std::fmt::Debug for EphemeralKeyData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EphemeralKeyData")
            .field("spending_secret", &"[REDACTED]")
            .field("blinding_factor", &"[REDACTED]")
            .field("destination_pubkey", &faster_hex::hex_string(&self.destination_pubkey))
            .finish()
    }
}

/// Entry stored on disk (encrypted)
#[derive(Clone, BorshSerialize, Serialize, Deserialize)]
pub struct EphemeralKeyEntry {
    pub outpoint: TransactionOutpoint,
    pub data: EphemeralKeyData,
    pub status: EphemeralKeyStatus,
    /// Optional master anchor associated with this UTXO (Iteration 4)
    pub master_anchor: Option<[u8; 32]>,
    /// Optional delegation id associated with this UTXO (Iteration 4)
    pub delegation_id: Option<u64>,
    /// DAA height at which the wallet recorded the UTXO (Iteration 5)
    pub created_daa_score: u64,
    /// DAA after which the delegation stops covering the UTXO (Iteration 5)
    pub valid_until_daa: Option<u64>,
}

impl Zeroize for EphemeralKeyEntry {
    fn zeroize(&mut self) {
        self.data.zeroize();
    }
}

impl std::fmt::Debug for EphemeralKeyEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EphemeralKeyEntry")
            .field("outpoint", &self.outpoint)
            .field("data", &self.data)
            .field("status", &self.status)
            .field("master_anchor", &self.master_anchor.as_ref().map(|a| a.to_vec().to_hex()))
            .field("delegation_id", &self.delegation_id)
            .finish()
    }
}

impl borsh::BorshDeserialize for EphemeralKeyEntry {
    fn deserialize_reader<R: std::io::Read>(reader: &mut R) -> std::io::Result<Self> {
        use std::io::ErrorKind;

        fn is_optional_field_missing(err: &std::io::Error) -> bool {
            matches!(err.kind(), ErrorKind::UnexpectedEof)
                || (err.kind() == ErrorKind::InvalidData && err.to_string().contains("Unexpected length of input"))
        }

        let outpoint = TransactionOutpoint::deserialize_reader(reader)?;
        let data = EphemeralKeyData::deserialize_reader(reader)?;
        let status = EphemeralKeyStatus::deserialize_reader(reader)?;

        let master_anchor = match Option::<[u8; 32]>::deserialize_reader(reader) {
            Ok(anchor) => anchor,
            Err(err) if is_optional_field_missing(&err) => None,
            Err(err) => return Err(err),
        };

        let delegation_id = match Option::<u64>::deserialize_reader(reader) {
            Ok(id) => id,
            Err(err) if is_optional_field_missing(&err) => None,
            Err(err) => return Err(err),
        };

        let created_daa_score = match u64::deserialize_reader(reader) {
            Ok(score) => score,
            Err(err) if is_optional_field_missing(&err) => 0,
            Err(err) => return Err(err),
        };

        let valid_until_daa = match Option::<u64>::deserialize_reader(reader) {
            Ok(value) => value,
            Err(err) if is_optional_field_missing(&err) => None,
            Err(err) => return Err(err),
        };

        Ok(Self { outpoint, data, status, master_anchor, delegation_id, created_daa_score, valid_until_daa })
    }
}

// ============================================================================
// EPHEMERAL KEY STORE
// ============================================================================

// The existing Borsh Encrypted envelope starts with encryption kind 0.
pub(crate) const PAYMENT_PROTECTED_V1: &[u8] = b"\x01stealth-keys";

pub(crate) enum EphemeralKeyStorageSecret {
    Wallet(Secret),
    PaymentProtected(Secret),
}

impl EphemeralKeyStorageSecret {
    pub(crate) fn protected(source_scan_key: &[u8; 32], payment: &Secret) -> Self {
        let payment: &[u8] = payment.as_ref();
        let mut input = Zeroizing::new(Vec::with_capacity(PAYMENT_PROTECTED_V1.len() + source_scan_key.len() + payment.len()));
        input.extend_from_slice(PAYMENT_PROTECTED_V1);
        input.extend_from_slice(source_scan_key);
        input.extend_from_slice(payment);
        Self::PaymentProtected(sha256_hash(&input))
    }
}

/// In-memory store for ephemeral keys with disk persistence.
const STALE_ENTRY_MAX_AGE_DAA: u64 = 200_000;
pub struct EphemeralKeyStore {
    account_id: AccountId,
    // Serializes key access and mutation with session revocation.
    revoked: Mutex<bool>,
    persistence: async_lock::Mutex<()>,

    /// In-memory cache (decrypted keys)
    keys: DashMap<TransactionOutpoint, EphemeralKeyData>,

    /// Status tracking
    statuses: DashMap<TransactionOutpoint, EphemeralKeyStatus>,

    /// Delegation metadata (Iteration 4)
    delegations: DashMap<TransactionOutpoint, (Option<[u8; 32]>, Option<u64>)>,

    /// DAA metadata (Iteration 5)
    created_daa_scores: DashMap<TransactionOutpoint, u64>,
    valid_until_daa: DashMap<TransactionOutpoint, Option<u64>>,

    /// Dirty flag for persistence
    modified: AtomicBool,
    // A failed or cancelled write must leave its snapshot eligible for retry.
    saving: AtomicBool,
}

impl EphemeralKeyStore {
    pub fn new(account_id: AccountId) -> Self {
        Self {
            account_id,
            revoked: Mutex::new(false),
            persistence: async_lock::Mutex::new(()),
            keys: DashMap::new(),
            statuses: DashMap::new(),
            delegations: DashMap::new(),
            created_daa_scores: DashMap::new(),
            valid_until_daa: DashMap::new(),
            modified: AtomicBool::new(false),
            saving: AtomicBool::new(false),
        }
    }

    pub(crate) fn new_revoked(account_id: AccountId) -> Self {
        let mut store = Self::new(account_id);
        *store.revoked.get_mut().unwrap() = true;
        store
    }

    /// Revoke every handle to this store and wipe its plaintext. Preserve any
    /// unsaved entries as ciphertext before clearing the store. With no disk
    /// backing, preserve all entries.
    pub(crate) async fn revoke(&self, secret: &EphemeralKeyStorageSecret, has_disk_storage: bool) -> Result<Option<Vec<u8>>> {
        let _persistence = self.persistence.lock().await;
        let mut revoked = self.revoked.lock().unwrap();
        if *revoked {
            return Ok(None);
        }
        let snapshot = if self.is_modified() || (!has_disk_storage && !self.is_empty()) {
            Some(Self::encrypt_entries(self.snapshot_entries(), secret)?)
        } else {
            None
        };
        *revoked = true;
        self.clear_entries();
        self.mark_saved();
        self.saving.store(false, Ordering::SeqCst);
        Ok(snapshot)
    }

    pub(crate) fn restore_snapshot(&self, snapshot: &[u8], secret: &EphemeralKeyStorageSecret) -> Result<()> {
        let encoded = snapshot.strip_prefix(PAYMENT_PROTECTED_V1).unwrap_or(snapshot);
        let key = match secret {
            EphemeralKeyStorageSecret::Wallet(key) | EphemeralKeyStorageSecret::PaymentProtected(key) => key,
        };
        let entries: Decrypted<Vec<EphemeralKeyEntry>> = Encrypted::try_from_slice(encoded)?.decrypt(key)?;
        self.load_entries(entries.0);
        self.modified.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn encrypt_entries(entries: Vec<EphemeralKeyEntry>, secret: &EphemeralKeyStorageSecret) -> Result<Vec<u8>> {
        let (mut bytes, key) = match secret {
            EphemeralKeyStorageSecret::Wallet(key) => (Vec::new(), key),
            EphemeralKeyStorageSecret::PaymentProtected(key) => (PAYMENT_PROTECTED_V1.to_vec(), key),
        };
        let encrypted = Decrypted::new(entries).encrypt(key, EncryptionKind::XChaCha20Poly1305)?;
        BorshSerialize::serialize(&encrypted, &mut bytes)?;
        Ok(bytes)
    }

    /// Returns the account ID this store belongs to
    pub fn account_id(&self) -> &AccountId {
        &self.account_id
    }

    // ========================================================================
    // IN-MEMORY OPERATIONS
    // ========================================================================

    /// Stores an ephemeral key in memory
    pub async fn store(
        &self,
        outpoint: TransactionOutpoint,
        data: EphemeralKeyData,
        daa_score: u64,
        master_anchor: Option<[u8; 32]>,
        delegation_id: Option<u64>,
    ) -> Result<()> {
        self.store_with_metadata(outpoint, data, daa_score, master_anchor, delegation_id, None).await
    }

    /// Stores an ephemeral key with explicit metadata
    pub async fn store_with_metadata(
        &self,
        outpoint: TransactionOutpoint,
        data: EphemeralKeyData,
        created_daa_score: u64,
        master_anchor: Option<[u8; 32]>,
        delegation_id: Option<u64>,
        valid_until_daa: Option<u64>,
    ) -> Result<()> {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return Err(crate::error::Error::AccountLocked);
        }
        self.keys.insert(outpoint, data);
        self.statuses.insert(outpoint, EphemeralKeyStatus::Pending { added_daa_score: created_daa_score });
        self.delegations.insert(outpoint, (master_anchor, delegation_id));
        self.created_daa_scores.insert(outpoint, created_daa_score);
        self.valid_until_daa.insert(outpoint, valid_until_daa);
        self.modified.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// Retrieves an ephemeral key
    pub async fn get(&self, outpoint: &TransactionOutpoint) -> Option<EphemeralKeyData> {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return None;
        }
        self.keys.get(outpoint).map(|r| (*r).clone())
    }

    /// Checks if an outpoint is stored
    pub fn contains(&self, outpoint: &TransactionOutpoint) -> bool {
        self.keys.contains_key(outpoint)
    }

    /// Returns delegation metadata for an outpoint, if present.
    pub fn delegation_metadata(&self, outpoint: &TransactionOutpoint) -> Option<(Option<[u8; 32]>, Option<u64>)> {
        self.delegations.get(outpoint).map(|v| *v.value())
    }

    /// Removes an ephemeral key
    pub async fn remove(&self, outpoint: &TransactionOutpoint) -> Result<()> {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return Err(crate::error::Error::AccountLocked);
        }
        self.keys.remove(outpoint);
        self.statuses.remove(outpoint);
        self.delegations.remove(outpoint);
        self.created_daa_scores.remove(outpoint);
        self.valid_until_daa.remove(outpoint);
        self.modified.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// Confirms an ephemeral key (UTXO has sufficient confirmations)
    pub fn confirm(&self, outpoint: &TransactionOutpoint, daa_score: u64) {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return;
        }
        self.statuses.entry(*outpoint).and_modify(|status| {
            *status = EphemeralKeyStatus::Confirmed { confirmed_daa_score: daa_score };
        });
        self.modified.store(true, Ordering::SeqCst);
    }

    /// Force set status (used by delegation/orphan logic)
    pub fn set_status(&self, outpoint: TransactionOutpoint, status: EphemeralKeyStatus) {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return;
        }
        self.statuses.insert(outpoint, status);
        self.modified.store(true, Ordering::SeqCst);
    }

    /// Returns status if present
    pub fn status(&self, outpoint: &TransactionOutpoint) -> Option<EphemeralKeyStatus> {
        self.statuses.get(outpoint).map(|s| s.clone())
    }

    /// Marks an entry as removed in a reorg-safe manner
    pub async fn mark_removed(&self, outpoint: &TransactionOutpoint, current_daa_score: u64) -> Result<()> {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return Err(crate::error::Error::AccountLocked);
        }
        let valid_until = self.valid_until_daa.get(outpoint).and_then(|v| *v.value());
        let status = self.statuses.get(outpoint).map(|s| s.clone()).unwrap_or_default();

        // If an output has no `valid_until_daa`, it will not be removed by the validity window.
        // After a spend/reorg the key is no longer needed (except within the reorg window), so
        // set a best-effort TTL to avoid endless growth.
        //
        // Important: do NOT use `created_daa_score` as a TTL for live UTXOs, otherwise
        // keys for old but still unspent outputs may be lost.
        let ttl_daa = current_daa_score.saturating_add(STALE_ENTRY_MAX_AGE_DAA);
        let planned_expiry = match valid_until {
            Some(limit) => Some(limit.min(ttl_daa)),
            None => Some(ttl_daa),
        };
        self.valid_until_daa.insert(*outpoint, planned_expiry);

        let new_status = match (valid_until, status.clone()) {
            (Some(limit), _) if current_daa_score > limit => EphemeralKeyStatus::Expired,
            // Already expired/orphaned – leave as-is to avoid oscillation on reorg
            (_, EphemeralKeyStatus::Expired) | (_, EphemeralKeyStatus::Orphaned { .. }) => status,
            // Otherwise keep current status to allow reorg recovery
            _ => status,
        };

        self.statuses.insert(*outpoint, new_status);
        self.modified.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// Best-effort cleanup based on DAA heights
    pub fn cleanup_expired(&self, current_daa_score: u64) {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return;
        }
        let mut to_remove = vec![];
        for entry in self.statuses.iter() {
            let outpoint = *entry.key();
            let status = entry.value();
            let valid_until = self.valid_until_daa.get(&outpoint).and_then(|v| *v.value());

            let expired_by_window = valid_until.map(|limit| current_daa_score > limit).unwrap_or(false);
            let explicitly_expired = matches!(status, EphemeralKeyStatus::Expired);
            let created = self.created_daa_scores.get(&outpoint).map(|v| *v.value()).unwrap_or(0);

            // `created` stays for backward compatibility/diagnostics, but is not used as a TTL for live UTXOs.
            let _ = created;

            if expired_by_window || explicitly_expired {
                to_remove.push(outpoint);
            }
        }

        if to_remove.is_empty() {
            return;
        }

        for outpoint in to_remove {
            if let Some(mut data) = self.keys.get_mut(&outpoint) {
                data.value_mut().zeroize();
            }
            self.keys.remove(&outpoint);
            self.statuses.remove(&outpoint);
            self.delegations.remove(&outpoint);
            self.created_daa_scores.remove(&outpoint);
            self.valid_until_daa.remove(&outpoint);
        }
        self.modified.store(true, Ordering::SeqCst);
    }

    /// Returns all outpoints
    pub fn outpoints(&self) -> Vec<TransactionOutpoint> {
        self.keys.iter().map(|r| *r.key()).collect()
    }

    /// Returns count of stored keys
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Returns true if no keys are stored
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Returns true if the store has been modified since last save
    pub fn is_modified(&self) -> bool {
        self.modified.load(Ordering::SeqCst) || self.saving.load(Ordering::SeqCst)
    }

    /// Returns all entries as a vector (for serialization)
    pub fn entries(&self) -> Vec<EphemeralKeyEntry> {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return Vec::new();
        }
        self.snapshot_entries()
    }

    fn snapshot_entries(&self) -> Vec<EphemeralKeyEntry> {
        self.keys
            .iter()
            .map(|r| {
                let outpoint = *r.key();
                let data = r.value().clone();
                let status = self.statuses.get(&outpoint).map(|s| s.clone()).unwrap_or_default();
                let (master_anchor, delegation_id) = self.delegations.get(&outpoint).map(|v| *v.value()).unwrap_or((None, None));
                let created_daa_score = self.created_daa_scores.get(&outpoint).map(|v| *v.value()).unwrap_or_default();
                let valid_until_daa = self.valid_until_daa.get(&outpoint).map(|v| *v.value()).unwrap_or(None);
                EphemeralKeyEntry { outpoint, data, status, master_anchor, delegation_id, created_daa_score, valid_until_daa }
            })
            .collect()
    }

    /// Loads entries into the store (for deserialization)
    pub fn load_entries(&self, entries: Vec<EphemeralKeyEntry>) {
        let revoked = self.revoked.lock().unwrap();
        if !*revoked {
            self.insert_entries(entries);
        }
    }

    /// Adds the entries this store does not have. What is unsaved stays unsaved.
    pub(crate) fn add_missing_entries(&self, entries: Vec<EphemeralKeyEntry>) {
        let revoked = self.revoked.lock().unwrap();
        if !*revoked {
            entries.into_iter().filter(|entry| !self.keys.contains_key(&entry.outpoint)).for_each(|entry| self.insert_entry(entry));
        }
    }

    fn insert_entry(&self, entry: EphemeralKeyEntry) {
        self.keys.insert(entry.outpoint, entry.data);
        self.statuses.insert(entry.outpoint, entry.status);
        self.delegations.insert(entry.outpoint, (entry.master_anchor, entry.delegation_id));
        self.created_daa_scores.insert(entry.outpoint, entry.created_daa_score);
        self.valid_until_daa.insert(entry.outpoint, entry.valid_until_daa);
    }

    fn insert_entries(&self, entries: Vec<EphemeralKeyEntry>) {
        entries.into_iter().for_each(|entry| self.insert_entry(entry));
        self.mark_saved();
        self.saving.store(false, Ordering::SeqCst);
    }

    /// Marks the store as saved
    fn mark_saved(&self) {
        self.modified.store(false, Ordering::SeqCst);
    }

    /// Clears all keys (zeroizing memory)
    pub fn clear(&self) {
        let _guard = self.revoked.lock().unwrap();
        self.clear_entries();
    }

    fn clear_entries(&self) {
        for mut entry in self.keys.iter_mut() {
            entry.value_mut().zeroize();
        }
        self.keys.clear();
        self.statuses.clear();
        self.delegations.clear();
        self.created_daa_scores.clear();
        self.valid_until_daa.clear();
    }

    // ========================================================================
    // PERSISTENCE OPERATIONS
    // ========================================================================

    /// Returns the file path for storing ephemeral keys
    fn storage_path(wallet_folder: &str, account_id: &AccountId, network_id: NetworkId) -> PathBuf {
        PathBuf::from(wallet_folder).join("stealth").join(network_id.to_string()).join(format!("{}.keys", account_id.to_hex()))
    }

    /// Saves keys for an account without payment protection.
    pub async fn save_to_storage(&self, wallet_folder: &str, network_id: NetworkId, wallet_secret: &Secret) -> Result<()> {
        self.save_with_storage_secret(wallet_folder, network_id, &EphemeralKeyStorageSecret::Wallet(wallet_secret.clone())).await
    }

    pub(crate) async fn save_with_storage_secret(
        &self,
        wallet_folder: &str,
        network_id: NetworkId,
        storage_secret: &EphemeralKeyStorageSecret,
    ) -> Result<()> {
        let _persistence = self.persistence.lock().await;
        let encrypted = {
            let revoked = self.revoked.lock().unwrap();
            if *revoked || !self.is_modified() {
                return Ok(());
            }
            let encrypted = Self::encrypt_entries(self.snapshot_entries(), storage_secret)?;
            self.saving.store(true, Ordering::SeqCst);
            self.mark_saved();
            encrypted
        };
        self.write_snapshot(wallet_folder, network_id, &encrypted).await?;
        self.saving.store(false, Ordering::SeqCst);
        Ok(())
    }

    pub(crate) async fn write_snapshot(&self, wallet_folder: &str, network_id: NetworkId, bytes: &[u8]) -> Result<()> {
        let path = Self::storage_path(wallet_folder, &self.account_id, network_id);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }
        Self::write_encoded_snapshot(&path, bytes).await
    }

    async fn write_encoded_snapshot(path: &Path, bytes: &[u8]) -> Result<()> {
        if bytes.starts_with(PAYMENT_PROTECTED_V1) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                use std::io::Write;
                return crate::storage::local::wallet::durable::replace(path, |file| Ok(file.write_all(bytes)?));
            }
            #[cfg(target_arch = "wasm32")]
            if workflow_core::runtime::is_node() || workflow_core::runtime::is_nw() {
                let temp = path.with_extension(format!("{}.tmp", rand::random::<u64>()));
                fs::write(&temp, bytes).await?;
                if let Err(err) = fs::rename(temp.as_path(), path).await {
                    let _ = fs::remove(&temp).await;
                    return Err(err.into());
                }
                return Ok(());
            }
        }
        fs::write(path, bytes).await?;
        Ok(())
    }

    /// Loads keys for an account without payment protection.
    pub async fn load_from_storage(&self, wallet_folder: &str, network_id: NetworkId, wallet_secret: &Secret) -> Result<usize> {
        self.load_with_storage_secret(
            wallet_folder,
            network_id,
            wallet_secret,
            &EphemeralKeyStorageSecret::Wallet(wallet_secret.clone()),
        )
        .await
    }

    /// The caller must authenticate the source private key before allowing migration.
    pub(crate) async fn load_with_storage_secret(
        &self,
        wallet_folder: &str,
        network_id: NetworkId,
        wallet_secret: &Secret,
        storage_secret: &EphemeralKeyStorageSecret,
    ) -> Result<usize> {
        let _persistence = self.persistence.lock().await;
        if *self.revoked.lock().unwrap() {
            return Err(Error::AccountLocked);
        }
        let path = Self::storage_path(wallet_folder, &self.account_id, network_id);
        let protected = matches!(storage_secret, EphemeralKeyStorageSecret::PaymentProtected(_));

        if !fs::exists(&path).await? {
            let _guard = self.revoked.lock().unwrap();
            self.clear_entries();
            self.mark_saved();
            self.saving.store(false, Ordering::SeqCst);
            return Ok(0);
        }

        let bytes = fs::read(&path).await?;
        let (encoded, secret, migrate) = match (bytes.strip_prefix(PAYMENT_PROTECTED_V1), storage_secret) {
            (Some(encoded), EphemeralKeyStorageSecret::PaymentProtected(secret)) => (encoded, secret, false),
            (None, _) => (bytes.as_slice(), wallet_secret, protected),
            (Some(_), EphemeralKeyStorageSecret::Wallet(_)) => {
                return Err(Error::Custom("stealth key cache requires payment protection".into()));
            }
        };
        // Borsh envelope (kind and length), followed by an XChaCha20 nonce and authentication tag.
        if encoded.len() < 1 + 4 + 24 + 16 {
            return Err(Error::Custom("truncated stealth key cache".into()));
        }
        let encrypted = Encrypted::try_from_slice(encoded)?;
        let decrypted: Decrypted<Vec<EphemeralKeyEntry>> = encrypted.decrypt(secret).map_err(|err| {
            Error::Custom(format!(
                "unable to read the stealth key cache {}: {err}. If an older version changed the wallet password, \
                 move this file away and unlock the account again to rebuild the cache",
                path.display()
            ))
        })?;
        if migrate {
            Self::write_encoded_snapshot(&path, &Self::encrypt_entries(decrypted.0.clone(), storage_secret)?).await?;
        }

        // A failed read, decryption or migration must leave the current cache intact.
        let _guard = self.revoked.lock().unwrap();
        self.clear_entries();
        self.insert_entries(decrypted.0);
        log_debug!("Loaded {} ephemeral keys for account {}", self.len(), self.account_id.to_hex());
        Ok(self.len())
    }

    /// Deletes the ephemeral keys storage file.
    pub async fn delete_storage(wallet_folder: &str, account_id: &AccountId, network_id: NetworkId) -> Result<()> {
        let path = Self::storage_path(wallet_folder, account_id, network_id);
        if fs::exists(&path).await? {
            fs::remove(&path).await?;
            log_debug!("Deleted ephemeral keys for account {}", account_id.to_hex());
        }
        Ok(())
    }

    /// Checks if storage file exists
    pub async fn storage_exists(wallet_folder: &str, account_id: &AccountId, network_id: NetworkId) -> Result<bool> {
        let path = Self::storage_path(wallet_folder, account_id, network_id);
        Ok(fs::exists(&path).await?)
    }
}

impl Drop for EphemeralKeyStore {
    fn drop(&mut self) {
        self.clear_entries();
    }
}

// ============================================================================
// EPHEMERAL KEY PROVIDER IMPLEMENTATION
// ============================================================================

use crate::tx::generator::stealth_signer::EphemeralKeyProvider;
use async_trait::async_trait;

#[async_trait]
impl EphemeralKeyProvider for EphemeralKeyStore {
    async fn get_ephemeral_key(&self, outpoint: &TransactionOutpoint) -> Option<EphemeralKeyData> {
        self.get(outpoint).await
    }

    async fn get_ephemeral_entry(&self, outpoint: &TransactionOutpoint) -> Option<(EphemeralKeyData, Option<u64>)> {
        let revoked = self.revoked.lock().unwrap();
        if *revoked {
            return None;
        }
        let key = self.keys.get(outpoint).map(|r| (*r).clone())?;
        let delegation = self.delegation_metadata(outpoint).and_then(|(_, id)| id);
        Some((key, delegation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deterministic::AccountId;
    use borsh::{BorshDeserialize, BorshSerialize};
    use kaspa_hashes::Hash;
    use kaspa_utils::hex::FromHex;

    fn test_account_id(suffix: &str) -> AccountId {
        // Create a valid 64-char hex string for AccountId
        let hex = format!("cafe0000000000000000000000000000000000000000000000000000{}", suffix);
        AccountId::from_hex(&hex).unwrap()
    }

    #[test]
    fn legacy_entries_deserialize_with_empty_delegation_metadata() {
        let outpoint = TransactionOutpoint::new(Hash::from_bytes([9u8; 32]), 1);
        let data = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);
        let status = EphemeralKeyStatus::Pending { added_daa_score: 777 };

        let mut bytes = Vec::new();
        BorshSerialize::serialize(&outpoint, &mut bytes).expect("serialize outpoint");
        BorshSerialize::serialize(&data, &mut bytes).expect("serialize data");
        BorshSerialize::serialize(&status, &mut bytes).expect("serialize status");

        let entry = EphemeralKeyEntry::try_from_slice(&bytes).expect("deserialize");
        assert_eq!(entry.outpoint, outpoint);
        assert_eq!(entry.data.spending_secret, data.spending_secret);
        assert_eq!(entry.status, status);
        assert_eq!(entry.master_anchor, None);
        assert_eq!(entry.delegation_id, None);
    }

    #[tokio::test]
    async fn store_and_load_preserve_delegation_metadata() {
        let account_id = test_account_id("00000005");
        let store = EphemeralKeyStore::new(account_id);

        let tx_id = Hash::from_bytes([8u8; 32]);
        let outpoint = TransactionOutpoint::new(tx_id, 2);
        let key_data = EphemeralKeyData::new([11u8; 32], [22u8; 32], [33u8; 33]);
        let anchor = [99u8; 32];
        let delegation_id = Some(123_u64);

        store.store(outpoint, key_data.clone(), 555, Some(anchor), delegation_id).await.unwrap();

        let metadata = store.delegation_metadata(&outpoint).unwrap();
        assert_eq!(metadata.0, Some(anchor));
        assert_eq!(metadata.1, delegation_id);

        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].master_anchor, Some(anchor));
        assert_eq!(entries[0].delegation_id, delegation_id);

        let clone_store = EphemeralKeyStore::new(account_id);
        clone_store.load_entries(entries);
        let cloned_metadata = clone_store.delegation_metadata(&outpoint).unwrap();
        assert_eq!(cloned_metadata.0, Some(anchor));
        assert_eq!(cloned_metadata.1, delegation_id);

        // Ensure provider API exposes delegation id as well
        use crate::tx::generator::stealth_signer::EphemeralKeyProvider;
        let (retrieved, retrieved_delegation) = clone_store.get_ephemeral_entry(&outpoint).await.unwrap();
        assert_eq!(retrieved.spending_secret, key_data.spending_secret);
        assert_eq!(retrieved_delegation, delegation_id);
    }

    #[tokio::test]
    async fn test_ephemeral_key_store_basic() {
        let account_id = test_account_id("00000001");
        let store = EphemeralKeyStore::new(account_id);

        let tx_id = Hash::from_bytes([1u8; 32]);
        let outpoint = TransactionOutpoint::new(tx_id, 0);
        let key_data = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);

        // Test store
        store.store(outpoint, key_data.clone(), 100, None, None).await.unwrap();
        assert!(store.contains(&outpoint));
        assert_eq!(store.len(), 1);
        assert!(store.is_modified());

        // Test get
        let retrieved = store.get(&outpoint).await.unwrap();
        assert_eq!(retrieved.spending_secret, key_data.spending_secret);

        // Test confirm
        store.confirm(&outpoint, 200);
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert!(matches!(entries[0].status, EphemeralKeyStatus::Confirmed { confirmed_daa_score: 200 }));

        // Test remove
        store.remove(&outpoint).await.unwrap();
        assert!(!store.contains(&outpoint));
        assert_eq!(store.len(), 0);
    }

    #[tokio::test]
    async fn test_ephemeral_key_store_serialization() {
        let account_id = test_account_id("00000002");
        let store = EphemeralKeyStore::new(account_id);

        // Add some entries
        for i in 0..5u8 {
            let tx_id = Hash::from_bytes([i; 32]);
            let outpoint = TransactionOutpoint::new(tx_id, i as u32);
            let key_data = EphemeralKeyData::new([i; 32], [i + 1; 32], [i + 2; 33]);
            store.store(outpoint, key_data, 100 + i as u64, None, None).await.unwrap();
        }

        // Get entries
        let entries = store.entries();
        assert_eq!(entries.len(), 5);

        // Load into new store
        let store2 = EphemeralKeyStore::new(account_id);
        store2.load_entries(entries);
        assert_eq!(store2.len(), 5);
        assert!(!store2.is_modified()); // Should not be modified after load
    }

    #[test]
    fn test_ephemeral_key_data_accessors() {
        let spending = [1u8; 32];
        let blinding = [2u8; 32];
        let pubkey = [3u8; 33];

        let data = EphemeralKeyData::new(spending, blinding, pubkey);

        assert_eq!(data.spending_secret_bytes(), Some(spending));
        assert_eq!(data.blinding_factor_bytes(), Some(blinding));
        assert_eq!(data.destination_pubkey_bytes(), Some(pubkey));
    }

    #[tokio::test]
    async fn test_ephemeral_key_provider_impl() {
        use crate::tx::generator::stealth_signer::EphemeralKeyProvider;

        let account_id = test_account_id("00000003");
        let store = EphemeralKeyStore::new(account_id);

        let tx_id = Hash::from_bytes([5u8; 32]);
        let outpoint = TransactionOutpoint::new(tx_id, 0);
        let key_data = EphemeralKeyData::new([10u8; 32], [20u8; 32], [30u8; 33]);

        // Store a key
        store.store(outpoint, key_data.clone(), 100, None, None).await.unwrap();

        // Retrieve via EphemeralKeyProvider trait
        let provider: &dyn EphemeralKeyProvider = &store;
        let retrieved = provider.get_ephemeral_key(&outpoint).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().spending_secret, key_data.spending_secret);

        // Non-existent outpoint should return None
        let other_outpoint = TransactionOutpoint::new(Hash::from_bytes([99u8; 32]), 0);
        let not_found = provider.get_ephemeral_key(&other_outpoint).await;
        assert!(not_found.is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn test_ephemeral_key_store_persistence() {
        use kaspa_wallet_keys::secret::Secret;
        use std::env;

        let account_id = test_account_id("00000004");
        let network_id =
            kaspa_consensus_core::network::NetworkId::with_suffix(kaspa_consensus_core::network::NetworkType::Testnet, 11);
        let wallet_secret = Secret::from("test-secret-for-stealth-keys");

        // Use temp directory
        let temp_dir = env::temp_dir().join("kaspa-test-stealth-keys");
        let wallet_folder = temp_dir.to_str().unwrap();

        // Cleanup before test
        let _ = EphemeralKeyStore::delete_storage(wallet_folder, &account_id, network_id).await;

        // Create and populate store
        let store1 = EphemeralKeyStore::new(account_id);
        for i in 0..3u8 {
            let tx_id = Hash::from_bytes([i + 10; 32]);
            let outpoint = TransactionOutpoint::new(tx_id, i as u32);
            let key_data = EphemeralKeyData::new([i; 32], [i + 1; 32], [i + 2; 33]);
            store1.store(outpoint, key_data, 100 + i as u64, None, None).await.unwrap();
        }

        // Confirm one entry
        let confirmed_outpoint = TransactionOutpoint::new(Hash::from_bytes([10; 32]), 0);
        store1.confirm(&confirmed_outpoint, 200);

        assert!(store1.is_modified());
        assert_eq!(store1.len(), 3);

        // Save to storage
        store1.save_to_storage(wallet_folder, network_id, &wallet_secret).await.unwrap();
        assert!(!store1.is_modified());

        // Verify storage exists
        assert!(EphemeralKeyStore::storage_exists(wallet_folder, &account_id, network_id).await.unwrap());

        // Create new store and load from storage
        let store2 = EphemeralKeyStore::new(account_id);
        let loaded_count = store2.load_from_storage(wallet_folder, network_id, &wallet_secret).await.unwrap();

        assert_eq!(loaded_count, 3);
        assert_eq!(store2.len(), 3);
        assert!(!store2.is_modified());

        // Verify data integrity
        let retrieved = store2.get(&confirmed_outpoint).await.unwrap();
        assert_eq!(retrieved.spending_secret, vec![0u8; 32]);

        // Verify status was preserved
        let entries = store2.entries();
        let confirmed_entry = entries.iter().find(|e| e.outpoint == confirmed_outpoint).unwrap();
        assert!(matches!(confirmed_entry.status, EphemeralKeyStatus::Confirmed { confirmed_daa_score: 200 }));

        // Migrate the same legacy snapshot, then check its actual ciphertext.
        let protected = EphemeralKeyStorageSecret::protected(&[23; 32], &Secret::from("test payment passphrase"));
        assert_eq!(store2.load_with_storage_secret(wallet_folder, network_id, &wallet_secret, &protected).await.unwrap(), 3);
        let path = EphemeralKeyStore::storage_path(wallet_folder, &account_id, network_id);
        let bytes = fs::read(&path).await.unwrap();
        let envelope = Encrypted::try_from_slice(bytes.strip_prefix(PAYMENT_PROTECTED_V1).unwrap()).unwrap();
        assert!(envelope.decrypt::<Vec<EphemeralKeyEntry>>(&wallet_secret).is_err());
        let wrong_payment = EphemeralKeyStorageSecret::protected(&[23; 32], &Secret::from("wrong payment passphrase"));
        assert!(store2.load_with_storage_secret(wallet_folder, network_id, &wallet_secret, &wrong_payment).await.is_err());
        let restored = EphemeralKeyStore::new(account_id);
        // The wallet password is only used by this method to read a legacy file.
        let rotated_wallet_secret = Secret::from("rotated wallet password");
        assert_eq!(restored.load_with_storage_secret(wallet_folder, network_id, &rotated_wallet_secret, &protected).await.unwrap(), 3);
        assert_eq!(restored.status(&confirmed_outpoint), Some(EphemeralKeyStatus::Confirmed { confirmed_daa_score: 200 }));

        // Cleanup
        EphemeralKeyStore::delete_storage(wallet_folder, &account_id, network_id).await.unwrap();
        assert!(!EphemeralKeyStore::storage_exists(wallet_folder, &account_id, network_id).await.unwrap());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn failed_load_preserves_existing_entries() {
        use kaspa_wallet_keys::secret::Secret;

        let account_id = test_account_id("00000009");
        let network_id =
            kaspa_consensus_core::network::NetworkId::with_suffix(kaspa_consensus_core::network::NetworkType::Testnet, 11);
        let wallet_secret = Secret::from("test-secret-for-stealth-keys");
        let temp_dir = tempfile::tempdir().unwrap();
        let wallet_folder = temp_dir.path().to_str().unwrap();
        let path = EphemeralKeyStore::storage_path(wallet_folder, &account_id, network_id);

        let _ = EphemeralKeyStore::delete_storage(wallet_folder, &account_id, network_id).await;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await.unwrap();
        }
        fs::write(&path, b"not a valid encrypted key store").await.unwrap();

        let store = EphemeralKeyStore::new(account_id);
        let outpoint = TransactionOutpoint::new(Hash::from_bytes([44u8; 32]), 0);
        let key_data = EphemeralKeyData::new([4u8; 32], [5u8; 32], [6u8; 33]);
        store.store(outpoint, key_data, 300, None, None).await.unwrap();

        assert!(store.load_from_storage(wallet_folder, network_id, &wallet_secret).await.is_err());
        assert!(store.contains(&outpoint), "failed disk load must not discard existing in-memory keys");
        assert!(store.is_modified(), "failed disk load must preserve the unsaved state flag");

        EphemeralKeyStore::delete_storage(wallet_folder, &account_id, network_id).await.unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn load_from_storage_clears_existing_entries() {
        use kaspa_wallet_keys::secret::Secret;
        use std::env;

        let account_id = test_account_id("00000008");
        let network_id =
            kaspa_consensus_core::network::NetworkId::with_suffix(kaspa_consensus_core::network::NetworkType::Testnet, 11);
        let wallet_secret = Secret::from("test-secret-for-stealth-keys");

        // Use temp directory
        let temp_dir = env::temp_dir().join("kaspa-test-stealth-keys-clear");
        let wallet_folder = temp_dir.to_str().unwrap();

        // Cleanup before test
        let _ = EphemeralKeyStore::delete_storage(wallet_folder, &account_id, network_id).await;

        // Create store with one entry and persist it
        let store_disk = EphemeralKeyStore::new(account_id);
        let outpoint_disk = TransactionOutpoint::new(Hash::from_bytes([42u8; 32]), 0);
        let key_data_disk = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);
        store_disk.store(outpoint_disk, key_data_disk, 100, None, None).await.unwrap();
        store_disk.save_to_storage(wallet_folder, network_id, &wallet_secret).await.unwrap();

        // Create another store instance with different in-memory entry (must be cleared on load)
        let store_mem = EphemeralKeyStore::new(account_id);
        let outpoint_mem = TransactionOutpoint::new(Hash::from_bytes([43u8; 32]), 0);
        let key_data_mem = EphemeralKeyData::new([9u8; 32], [8u8; 32], [7u8; 33]);
        store_mem.store(outpoint_mem, key_data_mem, 200, None, None).await.unwrap();
        assert!(store_mem.contains(&outpoint_mem));
        assert_eq!(store_mem.len(), 1);

        let loaded_count = store_mem.load_from_storage(wallet_folder, network_id, &wallet_secret).await.unwrap();
        assert_eq!(loaded_count, 1);
        assert!(store_mem.contains(&outpoint_disk));
        assert!(!store_mem.contains(&outpoint_mem));
        assert_eq!(store_mem.len(), 1);

        // Cleanup
        EphemeralKeyStore::delete_storage(wallet_folder, &account_id, network_id).await.unwrap();
    }

    #[tokio::test]
    async fn cleanup_removes_expired_entries() {
        let account_id = test_account_id("00000006");
        let store = EphemeralKeyStore::new(account_id);

        let outpoint = TransactionOutpoint::new(Hash::from_bytes([7u8; 32]), 0);
        let key_data = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);
        store.store_with_metadata(outpoint, key_data, 5, None, Some(1), Some(10)).await.expect("store");
        store.set_status(outpoint, EphemeralKeyStatus::Orphaned { reason: OrphanReason::DelegationExpired });

        store.cleanup_expired(20);
        assert!(!store.contains(&outpoint));
    }

    #[tokio::test]
    async fn mark_removed_respects_valid_until_and_ttl() {
        let account_id = test_account_id("00000007");
        let store = EphemeralKeyStore::new(account_id);

        let outpoint1 = TransactionOutpoint::new(Hash::from_bytes([1u8; 32]), 0);
        let key_data1 = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);
        store.store_with_metadata(outpoint1, key_data1, 50, None, None, Some(60)).await.unwrap();
        store.confirm(&outpoint1, 55);
        store.mark_removed(&outpoint1, 70).await.unwrap();
        // valid_until passed -> status becomes Expired and cleanup removes
        assert!(matches!(store.status(&outpoint1).unwrap(), EphemeralKeyStatus::Expired));
        store.cleanup_expired(71);
        assert!(!store.contains(&outpoint1));

        let outpoint2 = TransactionOutpoint::new(Hash::from_bytes([2u8; 32]), 0);
        let key_data2 = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);
        store.store_with_metadata(outpoint2, key_data2, 10, None, None, None).await.unwrap();
        store.mark_removed(&outpoint2, 15).await.unwrap();
        // without valid_until keep prior status (Pending) and schedule cleanup by TTL
        assert!(matches!(store.status(&outpoint2).unwrap(), EphemeralKeyStatus::Pending { .. }));
        store.cleanup_expired(15 + STALE_ENTRY_MAX_AGE_DAA + 1);
        assert!(!store.contains(&outpoint2));
    }

    #[tokio::test]
    async fn cleanup_does_not_remove_active_entries_without_window() {
        let account_id = test_account_id("00000008");
        let store = EphemeralKeyStore::new(account_id);

        let outpoint = TransactionOutpoint::new(Hash::from_bytes([3u8; 32]), 0);
        let key_data = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);

        // Entry has no `valid_until_daa` and is not marked removed; it represents a live UTXO.
        store.store_with_metadata(outpoint, key_data, 10, None, None, None).await.unwrap();
        assert!(store.contains(&outpoint));

        // Even after a long time, live entries without window must not be deleted automatically.
        store.cleanup_expired(10 + STALE_ENTRY_MAX_AGE_DAA + 1);
        assert!(store.contains(&outpoint));
    }
}
