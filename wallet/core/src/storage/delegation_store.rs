use crate::account::delegation::{DelegationId, DelegationRecordV1, DelegationStatus};
use crate::deterministic::AccountId;
use crate::encryption::{Decrypted, EncryptionKind};
use crate::error::Error;
use crate::result::Result;
use borsh::{BorshDeserialize, BorshSerialize};
use dashmap::DashMap;
use kaspa_consensus_core::network::NetworkId;
use kaspa_wallet_keys::secret::Secret;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use workflow_store::fs;

const STORAGE_MAGIC: u32 = 0x444C4754; // "DLGT"
const STORAGE_VERSION: u32 = 0;

struct StoredDelegation {
    id: u64,
    record: DelegationRecordV1,
    request_id: Option<[u8; 32]>,
}

impl BorshSerialize for StoredDelegation {
    fn serialize<W: std::io::Write>(&self, writer: &mut W) -> std::io::Result<()> {
        BorshSerialize::serialize(&self.id, writer)?;
        BorshSerialize::serialize(&self.record, writer)?;
        BorshSerialize::serialize(&self.request_id, writer)?;
        Ok(())
    }
}

impl BorshDeserialize for StoredDelegation {
    fn deserialize_reader<R: std::io::Read>(reader: &mut R) -> std::io::Result<Self> {
        let id = BorshDeserialize::deserialize_reader(reader)?;
        let record = BorshDeserialize::deserialize_reader(reader)?;
        let request_id = match Option::<[u8; 32]>::deserialize_reader(reader) {
            Ok(value) => value,
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => None,
            Err(err) => return Err(err),
        };
        Ok(Self { id, record, request_id })
    }
}

#[derive(BorshSerialize, BorshDeserialize)]
struct FileEnvelope {
    magic: u32,
    version: u32,
    entries: Vec<StoredDelegation>,
}

impl FileEnvelope {
    fn new(entries: Vec<StoredDelegation>) -> Self {
        Self { magic: STORAGE_MAGIC, version: STORAGE_VERSION, entries }
    }
}

#[derive(Clone)]
struct DelegationEntry {
    record: DelegationRecordV1,
    request_id: Option<[u8; 32]>,
}

impl DelegationEntry {
    fn new(record: DelegationRecordV1, request_id: Option<[u8; 32]>) -> Self {
        Self { record, request_id }
    }
}

pub struct DelegationStore {
    by_id: DashMap<DelegationId, DelegationEntry>,
    by_anchor_account: DashMap<([u8; 32], AccountId), Vec<DelegationId>>,
    request_index: DashMap<[u8; 32], Vec<DelegationId>>,
    next_id: AtomicU64,
}

impl Default for DelegationStore {
    fn default() -> Self {
        Self::new()
    }
}

impl DelegationStore {
    pub fn new() -> Self {
        Self { by_id: DashMap::new(), by_anchor_account: DashMap::new(), request_index: DashMap::new(), next_id: AtomicU64::new(0) }
    }

    pub(crate) fn clear(&self) {
        self.by_id.clear();
        self.by_anchor_account.clear();
        self.request_index.clear();
        self.next_id.store(0, Ordering::SeqCst);
    }

    pub fn upsert(&self, record: DelegationRecordV1, request_id: Option<[u8; 32]>) -> Result<DelegationId> {
        let key = (record.anchor, record.account_id);
        let mut list = self.by_anchor_account.entry(key).or_default();

        // `last()` cannot be relied on as "the latest nonce":
        // the order of `list` may be broken after loading from the store (dashmap iteration/serialisation does not guarantee order).
        // So check against the maximum nonce among the known records.
        let current_max = list.iter().filter_map(|id| self.by_id.get(id).map(|e| e.record.nonce)).max();
        if let Some(current) = current_max
            && record.nonce <= current
        {
            return Err(Error::MasterDelegationStaleNonce { account_id: record.account_id, current, received: record.nonce });
        }

        let id_val = self.next_id.fetch_add(1, Ordering::SeqCst);
        let id = DelegationId(id_val);
        self.by_id.insert(id, DelegationEntry::new(record.clone(), request_id));
        list.push(id);

        if let Some(rid) = request_id {
            self.request_index.entry(rid).or_default().push(id);
        }

        Ok(id)
    }

    /// Withdraws a record whose durable update failed.
    pub(crate) fn remove(&self, id: DelegationId) {
        let Some((_, entry)) = self.by_id.remove(&id) else { return };
        if let Some(mut ids) = self.by_anchor_account.get_mut(&(entry.record.anchor, entry.record.account_id)) {
            ids.retain(|other| *other != id);
        }
        if let Some(request_id) = entry.request_id
            && let Some(mut ids) = self.request_index.get_mut(&request_id)
        {
            ids.retain(|other| *other != id);
        }
    }

    pub fn by_id(&self, id: DelegationId) -> Option<DelegationRecordV1> {
        self.by_id.get(&id).map(|r| r.record.clone())
    }

    pub fn mark_warned_at(&self, id: DelegationId, warned_at_daa: u64) {
        if let Some(mut entry) = self.by_id.get_mut(&id) {
            entry.record.warned_at_daa = Some(warned_at_daa);
        }
    }

    pub fn by_anchor(&self, anchor: &[u8; 32]) -> Vec<(DelegationId, DelegationRecordV1)> {
        self.by_anchor_account
            .iter()
            .filter(|k| k.key().0 == *anchor)
            .flat_map(|entry| entry.value().iter().filter_map(|id| self.by_id(*id).map(|rec| (*id, rec))).collect::<Vec<_>>())
            .collect()
    }

    pub fn active_for_account(&self, anchor: &[u8; 32], account_id: &AccountId) -> Option<(DelegationId, DelegationRecordV1)> {
        let key = (*anchor, *account_id);
        let latest = self.by_anchor_account.get(&key).and_then(|ids| {
            ids.iter()
                .filter_map(|id| self.by_id(*id).map(|rec| (*id, rec)))
                .max_by_key(|r| (r.1.nonce, r.1.valid_from_daa, r.1.valid_until_daa.unwrap_or(u64::MAX)))
        });

        latest.and_then(|pair| match pair.1.status {
            DelegationStatus::Active => Some(pair),
            _ => None,
        })
    }

    pub fn latest_nonce(&self, anchor: &[u8; 32], account_id: &AccountId) -> Option<u64> {
        let key = (*anchor, *account_id);
        self.by_anchor_account.get(&key).and_then(|ids| ids.iter().filter_map(|id| self.by_id(*id).map(|rec| rec.nonce)).max())
    }

    pub fn active_records(&self) -> Vec<(DelegationId, DelegationRecordV1)> {
        self.by_id
            .iter()
            .filter_map(|entry| {
                let rec = entry.record.clone();
                matches!(rec.status, DelegationStatus::Active).then_some((*entry.key(), rec))
            })
            .collect()
    }

    pub(crate) fn find_entry_by_anchor_account_nonce(
        &self,
        anchor: &[u8; 32],
        account_id: &AccountId,
        nonce: u64,
    ) -> Option<(DelegationId, DelegationRecordV1)> {
        let key = (*anchor, *account_id);
        self.by_anchor_account.get(&key).and_then(|ids| {
            ids.iter().find_map(|id| {
                self.by_id.get(id).and_then(|entry| (entry.record.nonce == nonce).then_some((*id, entry.record.clone())))
            })
        })
    }

    pub fn find_by_anchor_account_nonce(&self, anchor: &[u8; 32], account_id: &AccountId, nonce: u64) -> Option<DelegationRecordV1> {
        self.find_entry_by_anchor_account_nonce(anchor, account_id, nonce).map(|(_, rec)| rec)
    }

    pub fn has_request(&self, request_id: &[u8; 32]) -> bool {
        self.request_index.contains_key(request_id)
    }

    pub fn records_for_request(&self, request_id: &[u8; 32]) -> Vec<DelegationRecordV1> {
        self.request_index
            .get(request_id)
            .map(|ids| ids.iter().filter_map(|id| self.by_id(*id)).collect::<Vec<_>>())
            .unwrap_or_default()
    }

    /// Returns true if the store contains at least one record for the given account id
    /// (any anchor/status). Useful for distinguishing `NoDelegation` vs `AnchorMismatch`.
    pub fn has_any_for_account(&self, account_id: &AccountId) -> bool {
        self.by_id.iter().any(|entry| entry.record.account_id == *account_id)
    }

    /// Fails unless every record stored on disk is also in memory. Opening a wallet ignores an inventory it cannot
    /// read, and the network can change while a wallet is open: saving then would lose the history and its nonces.
    pub(crate) async fn ensure_loaded(&self, wallet_folder: &str, network_id: NetworkId, wallet_secret: &Secret) -> Result<()> {
        let path = Self::storage_path(wallet_folder, network_id);
        // A directory has no records to lose; the write itself reports it.
        #[cfg(not(target_arch = "wasm32"))]
        if path.is_dir() {
            return Ok(());
        }
        let stored = Self::new();
        stored.load_from_storage(wallet_folder, network_id, wallet_secret).await.map_err(|err| {
            Error::Custom(format!("the delegation inventory {} cannot be read and is not replaced: {err}", path.display()))
        })?;
        let loaded = stored.by_id.iter().all(|entry| {
            let record = &entry.record;
            self.find_by_anchor_account_nonce(&record.anchor, &record.account_id, record.nonce)
                .is_some_and(|known| known.signature == record.signature)
        });
        if !loaded {
            return Err(Error::Custom(format!("the delegation inventory {} is not loaded; reopen the wallet", path.display())));
        }
        Ok(())
    }

    pub(crate) fn encrypted_snapshot(&self, wallet_secret: &Secret) -> Result<Vec<u8>> {
        let entries: Vec<StoredDelegation> = self
            .by_id
            .iter()
            .map(|r| StoredDelegation { id: r.key().0, record: r.record.clone(), request_id: r.request_id })
            .collect();

        let envelope = FileEnvelope::new(entries);
        let decrypted = Decrypted::new(envelope);
        let encrypted = decrypted.encrypt(wallet_secret, EncryptionKind::XChaCha20Poly1305)?;
        borsh::to_vec(&encrypted).map_err(Into::into)
    }

    pub async fn save_to_storage(&self, wallet_folder: &str, network_id: NetworkId, wallet_secret: &Secret) -> Result<()> {
        let path = Self::storage_path(wallet_folder, network_id);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }

        let bytes = self.encrypted_snapshot(wallet_secret)?;

        #[cfg(not(target_arch = "wasm32"))]
        crate::storage::local::wallet::durable::replace(&path, |file| {
            use std::io::Write;
            Ok(file.write_all(&bytes)?)
        })?;
        #[cfg(target_arch = "wasm32")]
        if workflow_core::runtime::is_node() || workflow_core::runtime::is_nw() {
            // workflow-store writes directly to the file in Node. Stage beside the target
            // so a failed write leaves the existing sidecar intact.
            let temp = path.with_extension(format!("{:032x}.tmp", rand::random::<u128>()));
            let result = async {
                fs::write(&temp, &bytes).await?;
                fs::rename(&temp, &path).await
            }
            .await;
            if result.is_err() {
                let _ = fs::remove(&temp).await;
            }
            result?;
        } else {
            // Browser storage replaces the value via one storage operation.
            fs::write(&path, &bytes).await?;
        }
        Ok(())
    }

    pub async fn load_from_storage(&self, wallet_folder: &str, network_id: NetworkId, wallet_secret: &Secret) -> Result<usize> {
        let path = Self::storage_path(wallet_folder, network_id);

        // Replace cached records even if there is no file to load.
        self.clear();

        if !fs::exists(&path).await? {
            return Ok(0);
        }

        let bytes = fs::read(&path).await?;
        let encrypted: crate::encryption::Encrypted = BorshDeserialize::try_from_slice(&bytes)?;
        let decrypted: Decrypted<FileEnvelope> = encrypted.decrypt(wallet_secret)?;
        let envelope = decrypted.0;

        if envelope.magic != STORAGE_MAGIC {
            return Err(Error::Custom("invalid delegation storage magic".to_string()));
        }
        if envelope.version != STORAGE_VERSION {
            return Err(Error::Custom("unsupported delegation storage version".to_string()));
        }

        let mut max_id: Option<u64> = None;
        for StoredDelegation { id, record, request_id } in envelope.entries {
            max_id = Some(max_id.map(|prev| prev.max(id)).unwrap_or(id));
            let key = (record.anchor, record.account_id);
            self.by_id.insert(DelegationId(id), DelegationEntry::new(record.clone(), request_id));
            self.by_anchor_account.entry(key).or_default().push(DelegationId(id));
            if let Some(rid) = request_id {
                self.request_index.entry(rid).or_default().push(DelegationId(id));
            }
        }
        let next = max_id.map(|m| m.saturating_add(1)).unwrap_or(0);
        self.next_id.store(next, Ordering::SeqCst);
        Ok(self.by_id.len())
    }

    fn storage_path(wallet_folder: &str, network_id: NetworkId) -> PathBuf {
        PathBuf::from(wallet_folder).join("delegations").join(network_id.to_string()).join("delegations.dlgt")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    use kaspa_consensus_core::network::NetworkType;
    use kaspa_hashes::Hash;
    use kaspa_mldsa::MlDsaLevel;
    #[cfg(not(target_arch = "wasm32"))]
    use tempfile::tempdir;

    #[test]
    fn upsert_rejects_stale_even_when_list_order_is_unsorted() {
        let store = DelegationStore::new();
        let anchor = [7u8; 32];
        let account_id = AccountId(Hash::from_u64_word(1));

        let mut rec10 = DelegationRecordV1::new(
            MlDsaLevel::Level2,
            anchor,
            account_id,
            [1u8; 32],
            [2u8; 32],
            0,
            None,
            10,
            DelegationStatus::Active,
        );
        rec10.signature = vec![0u8; MlDsaLevel::Level2.signature_len()];

        let mut rec5 = rec10.clone();
        rec5.nonce = 5;

        // Simulates an inconsistent order (as after a load from the store): last() != max(nonce)
        store.by_id.insert(DelegationId(0), DelegationEntry::new(rec10.clone(), None));
        store.by_id.insert(DelegationId(1), DelegationEntry::new(rec5, None));
        store.by_anchor_account.entry((anchor, account_id)).or_default().extend([DelegationId(0), DelegationId(1)]);
        store.next_id.store(2, Ordering::SeqCst);

        let mut rec6 = rec10;
        rec6.nonce = 6;

        let err = store.upsert(rec6, None).unwrap_err();
        assert!(matches!(
            err,
            Error::MasterDelegationStaleNonce { account_id: a, current: 10, received: 6 } if a == account_id
        ));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn load_from_storage_clears_and_does_not_duplicate() {
        let store = DelegationStore::new();
        let anchor = [7u8; 32];
        let account_id = AccountId(Hash::from_u64_word(1));

        let mut rec = DelegationRecordV1::new(
            MlDsaLevel::Level2,
            anchor,
            account_id,
            [1u8; 32],
            [2u8; 32],
            0,
            None,
            1,
            DelegationStatus::Active,
        );
        rec.signature = vec![0u8; MlDsaLevel::Level2.signature_len()];
        let _id = store.upsert(rec, None).expect("upsert");
        assert_eq!(store.by_anchor(&anchor).len(), 1);

        let temp_dir = tempdir().unwrap();
        let wallet_folder = temp_dir.path().to_string_lossy().to_string();
        let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
        let wallet_secret = Secret::from("delegation-store-test");

        store.save_to_storage(&wallet_folder, network_id, &wallet_secret).await.expect("save");

        // Loading again into the same instance must not produce duplicates.
        store.load_from_storage(&wallet_folder, network_id, &wallet_secret).await.expect("load 1");
        assert_eq!(store.by_anchor(&anchor).len(), 1);

        store.load_from_storage(&wallet_folder, network_id, &wallet_secret).await.expect("load 2");
        assert_eq!(store.by_anchor(&anchor).len(), 1);
    }
}
