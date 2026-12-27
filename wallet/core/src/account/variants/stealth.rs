//!
//! Stealth Address Account Implementation
//!
//! Provides privacy-preserving transactions using ECDH-based stealth addresses.
//! Each payment creates a unique one-time destination that only the recipient
//! can identify and spend.
//!

use crate::account::delegation::{DelegationId, DelegationRecordV1, DelegationStatus, is_unrevoked_active, revocation_boundary};
use crate::account::{Account, AccountKind, GenerationNotifier, Inner};
use crate::deterministic::{AccountId, make_account_hashes};
use crate::events::Events;
use crate::imports::*;
use crate::serializer::StorageHeader;
use crate::storage::account::{AccountSettings, AccountStorable, AccountStorage};
use crate::storage::delegation_store::DelegationStore;
use crate::storage::ephemeral_keys::{
    EphemeralKeyData, EphemeralKeyStatus, EphemeralKeyStorageSecret, EphemeralKeyStore, OrphanReason,
};
use crate::storage::local::interface::LocalStoreInner;
use crate::storage::{AccountMetadata, PrvKeyDataId, Storable};
use crate::tx::generator::stealth_change::{DynStealthChangeCreator, PendingStealthChange, StealthChangeCreator};
use crate::tx::generator::stealth_signer::StealthSigner;
use crate::tx::{Fees, GeneratorSettings, GeneratorSummary, PaymentDestination, RandomFeeSettings};
use crate::utxo::UtxoContext;
use crate::utxo::stealth_handler::StealthUtxoHandler;
use dashmap::DashMap;
use kaspa_addresses::{Address, Version};
use kaspa_bip32::ExtendedPrivateKey;
use kaspa_consensus_core::{
    network::NetworkId,
    subnets,
    tx::{Transaction, TransactionOutpoint},
};
#[cfg(test)]
use kaspa_rpc_core::RpcTransactionOutpoint;
use kaspa_rpc_core::{RpcBlock, RpcHash, RpcTransactionId, RpcUtxoEntry, RpcUtxosByAddressesEntry};
#[cfg(test)]
use kaspa_stealth::EPHEMERAL_OUTPUT_SIZE;
use kaspa_stealth::{StealthAddress, check_view_tag, derive_spending_key, scan_output};
use kaspa_txscript::{STEALTH_SCRIPT_VERSION, extract_stealth_output};
use kaspa_utils::hex::ToHex;
use kaspa_wallet_keys::keypair_mldsa::MasterAnchor;
use secp256k1::{PublicKey, SECP256K1, SecretKey, XOnlyPublicKey};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Error as IoError, ErrorKind as IoErrorKind, Result as IoResult};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use workflow_core::time::Instant;

// ============================================================================
// CONSTANTS
// ============================================================================

/// Account kind identifier for stealth accounts
pub const STEALTH_ACCOUNT_KIND: &str = "kaspa-stealth";

const CREATION_DAA_OVERRIDE_NONE: u64 = u64::MAX;

/// BIP-44 coin type for stealth derivation (custom, as per etap3_answers.md)
pub const STEALTH_COIN_TYPE: u32 = 111111;

/// Derivation path change index for spend key: m/44'/111111'/account'/0'/0
pub const STEALTH_SPEND_CHANGE: u32 = 0;

/// Derivation path change index for scan key: m/44'/111111'/account'/1'/0
pub const STEALTH_SCAN_CHANGE: u32 = 1;

/// How far (in DAA score) fallback scanning is allowed to rewind behind `creation_daa_score`.
const DEFAULT_FALLBACK_SCAN_LOOKBACK_DAA: u64 = 1_000_000;
const FALLBACK_PROGRESS_REPORT_INTERVAL: usize = 200;
const FALLBACK_PROGRESS_REPORT_INTERVAL_SECS: u64 = 5;
static FALLBACK_SCAN_LOOKBACK_OVERRIDE: AtomicU64 = AtomicU64::new(0);

fn fallback_scan_lookback_daa() -> u64 {
    match FALLBACK_SCAN_LOOKBACK_OVERRIDE.load(Ordering::Relaxed) {
        0 => DEFAULT_FALLBACK_SCAN_LOOKBACK_DAA,
        override_val => override_val,
    }
}

// ============================================================================
// PAYLOAD (Serializable storage data)
// ============================================================================

/// Serializable payload stored in AccountStorage.
/// Contains public keys (for identification) and account metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payload {
    /// Account index in HD derivation tree
    pub account_index: u64,

    /// Compressed scan public key (32 bytes x-only)
    pub scan_pubkey: Vec<u8>,

    /// Compressed spend public key (32 bytes x-only)
    pub spend_pubkey: Vec<u8>,

    /// DAA score when account was created (for faster restoration scanning)
    pub creation_daa_score: Option<u64>,

    /// Optional anchor of the linked MLDSA master account (Iteration 3)
    pub master_anchor: Option<[u8; 32]>,

    /// Reserved for Iteration 4 (delegations)
    pub delegation_id: Option<u64>,
}

impl Payload {
    pub fn new(
        account_index: u64,
        scan_pubkey: XOnlyPublicKey,
        spend_pubkey: XOnlyPublicKey,
        creation_daa_score: Option<u64>,
        master_anchor: Option<[u8; 32]>,
        delegation_id: Option<u64>,
    ) -> Self {
        Self {
            account_index,
            scan_pubkey: scan_pubkey.serialize().to_vec(),
            spend_pubkey: spend_pubkey.serialize().to_vec(),
            creation_daa_score,
            master_anchor,
            delegation_id,
        }
    }

    pub fn try_load(storage: &AccountStorage) -> Result<Self> {
        Ok(Self::try_from_slice(storage.serialized.as_slice())?)
    }

    pub fn scan_pubkey(&self) -> Result<XOnlyPublicKey> {
        XOnlyPublicKey::from_slice(&self.scan_pubkey).map_err(|e| Error::Custom(format!("Invalid scan pubkey: {}", e)))
    }

    pub fn spend_pubkey(&self) -> Result<XOnlyPublicKey> {
        XOnlyPublicKey::from_slice(&self.spend_pubkey).map_err(|e| Error::Custom(format!("Invalid spend pubkey: {}", e)))
    }
}

impl Storable for Payload {
    const STORAGE_MAGIC: u32 = 0x53544C48; // "STLH"
    const STORAGE_VERSION: u32 = 1;
}

impl AccountStorable for Payload {}

impl BorshSerialize for Payload {
    fn serialize<W: std::io::Write>(&self, writer: &mut W) -> std::io::Result<()> {
        StorageHeader::new(Self::STORAGE_MAGIC, Self::STORAGE_VERSION).serialize(writer)?;
        BorshSerialize::serialize(&self.account_index, writer)?;
        BorshSerialize::serialize(&self.scan_pubkey, writer)?;
        BorshSerialize::serialize(&self.spend_pubkey, writer)?;
        BorshSerialize::serialize(&self.creation_daa_score, writer)?;
        BorshSerialize::serialize(&self.master_anchor, writer)?;
        BorshSerialize::serialize(&self.delegation_id, writer)?;
        Ok(())
    }
}

impl BorshDeserialize for Payload {
    fn deserialize_reader<R: std::io::Read>(reader: &mut R) -> IoResult<Self> {
        let StorageHeader { version, .. } = StorageHeader::deserialize_reader(reader)?.try_magic(Self::STORAGE_MAGIC)?;

        let (account_index, scan_pubkey, spend_pubkey, creation_daa_score, master_anchor, delegation_id) = match version {
            0 => {
                let account_index = BorshDeserialize::deserialize_reader(reader)?;
                let scan_pubkey: Vec<u8> = BorshDeserialize::deserialize_reader(reader)?;
                let spend_pubkey: Vec<u8> = BorshDeserialize::deserialize_reader(reader)?;
                let creation_daa_score = BorshDeserialize::deserialize_reader(reader)?;
                (account_index, scan_pubkey, spend_pubkey, creation_daa_score, None, None)
            }
            1 => {
                let account_index = BorshDeserialize::deserialize_reader(reader)?;
                let scan_pubkey: Vec<u8> = BorshDeserialize::deserialize_reader(reader)?;
                let spend_pubkey: Vec<u8> = BorshDeserialize::deserialize_reader(reader)?;
                let creation_daa_score = BorshDeserialize::deserialize_reader(reader)?;
                let master_anchor = BorshDeserialize::deserialize_reader(reader)?;
                let delegation_id = BorshDeserialize::deserialize_reader(reader)?;
                (account_index, scan_pubkey, spend_pubkey, creation_daa_score, master_anchor, delegation_id)
            }
            other => return Err(IoError::new(IoErrorKind::InvalidData, format!("invalid stealth payload version {other}"))),
        };

        // Validate key lengths (must be 32 bytes for x-only)
        if scan_pubkey.len() != 32 {
            return Err(IoError::new(
                IoErrorKind::InvalidData,
                format!("invalid scan_pubkey length: expected 32, got {}", scan_pubkey.len()),
            ));
        }
        if spend_pubkey.len() != 32 {
            return Err(IoError::new(
                IoErrorKind::InvalidData,
                format!("invalid spend_pubkey length: expected 32, got {}", spend_pubkey.len()),
            ));
        }

        Ok(Self { account_index, scan_pubkey, spend_pubkey, creation_daa_score, master_anchor, delegation_id })
    }
}

// ============================================================================
// UNLOCKED KEYS (In-memory only when unlocked)
// ============================================================================

/// Decrypted stealth keys held in memory during an unlocked session.
/// These are securely erased when the account is locked.
pub struct UnlockedStealthKeys {
    /// Private key for scanning incoming transactions
    pub scan_secret: SecretKey,
    /// Private key for spending
    pub spend_secret: SecretKey,
}

impl Drop for UnlockedStealthKeys {
    fn drop(&mut self) {
        // SecretKey::non_secure_erase() is provided by secp256k1 via impl_non_secure_erase! macro.
        // It correctly overwrites the internal [u8; 32] without requiring unsafe code.
        self.scan_secret.non_secure_erase();
        self.spend_secret.non_secure_erase();
    }
}

#[derive(Default)]
struct PendingEphemeralPersist {
    queue: VecDeque<TransactionOutpoint>,
    dirty: bool,
}

impl PendingEphemeralPersist {
    fn new() -> Self {
        Self { queue: VecDeque::new(), dirty: false }
    }

    fn mark_dirty(&mut self, outpoint: TransactionOutpoint) {
        self.queue.push_back(outpoint);
        self.dirty = true;
    }

    fn len(&self) -> usize {
        self.queue.len()
    }

    fn is_dirty(&self) -> bool {
        self.dirty
    }

    async fn try_flush(
        &mut self,
        secret: Option<&EphemeralKeyStorageSecret>,
        wallet_folder: Option<&str>,
        network_id: Option<NetworkId>,
        store: &EphemeralKeyStore,
    ) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }

        let Some(secret) = secret else {
            return Err(Error::Custom("stealth key storage secret unavailable".to_string()));
        };

        let Some(wallet_folder) = wallet_folder else {
            return Ok(());
        };

        let Some(network_id) = network_id else {
            return Ok(());
        };

        store.save_with_storage_secret(wallet_folder, network_id, secret).await?;
        self.queue.clear();
        self.dirty = false;
        Ok(())
    }
}

// ============================================================================
// KEY DERIVATION
// ============================================================================

/// Derives stealth keys from an extended private key using BIP-44 paths.
pub struct StealthKeyDerivation {
    pub scan_secret: SecretKey,
    pub spend_secret: SecretKey,
    pub scan_pubkey: XOnlyPublicKey,
    pub spend_pubkey: XOnlyPublicKey,
}

impl StealthKeyDerivation {
    /// Derives stealth keys from xprv using BIP-44 paths:
    /// - Spend: m/44'/111111'/account'/0'/0
    /// - Scan:  m/44'/111111'/account'/1'/0
    pub fn from_xprv(xprv: &ExtendedPrivateKey<SecretKey>, account_index: u64) -> Result<Self> {
        use std::str::FromStr;

        // Derive spend key: m/44'/111111'/account'/0'/0
        let spend_path_str = format!("m/44'/{}'/{}'/{}'/{}", STEALTH_COIN_TYPE, account_index, STEALTH_SPEND_CHANGE, 0);
        let spend_path = kaspa_bip32::DerivationPath::from_str(&spend_path_str)
            .map_err(|e| Error::Custom(format!("Invalid spend derivation path: {}", e)))?;
        let spend_xprv = xprv.clone().derive_path(&spend_path)?;
        let spend_secret = *spend_xprv.private_key();
        let spend_pubkey_full = PublicKey::from_secret_key(SECP256K1, &spend_secret);
        let (spend_pubkey, _parity) = spend_pubkey_full.x_only_public_key();

        // Derive scan key: m/44'/111111'/account'/1'/0
        let scan_path_str = format!("m/44'/{}'/{}'/{}'/{}", STEALTH_COIN_TYPE, account_index, STEALTH_SCAN_CHANGE, 0);
        let scan_path = kaspa_bip32::DerivationPath::from_str(&scan_path_str)
            .map_err(|e| Error::Custom(format!("Invalid scan derivation path: {}", e)))?;
        let scan_xprv = xprv.clone().derive_path(&scan_path)?;
        let scan_secret = *scan_xprv.private_key();
        let scan_pubkey_full = PublicKey::from_secret_key(SECP256K1, &scan_secret);
        let (scan_pubkey, _parity) = scan_pubkey_full.x_only_public_key();

        Ok(Self { scan_secret, spend_secret, scan_pubkey, spend_pubkey })
    }

    /// Creates a StealthAddress from the derived public keys
    pub fn to_stealth_address(&self) -> StealthAddress {
        StealthAddress { scan_pubkey: self.scan_pubkey, spend_pubkey: self.spend_pubkey }
    }

    /// Creates unlocked keys structure (consumes self to avoid copies)
    pub fn into_unlocked_keys(self) -> UnlockedStealthKeys {
        UnlockedStealthKeys { scan_secret: self.scan_secret, spend_secret: self.spend_secret }
    }
}

// ============================================================================
// FACTORY
// ============================================================================

pub struct Ctor {}

#[async_trait]
impl crate::factory::Factory for Ctor {
    fn name(&self) -> String {
        "stealth".to_string()
    }

    fn description(&self) -> String {
        "Stealth Address Account (privacy-preserving)".to_string()
    }

    async fn try_load(
        &self,
        wallet: &Arc<Wallet>,
        storage: &AccountStorage,
        meta: Option<Arc<AccountMetadata>>,
    ) -> Result<Arc<dyn Account>> {
        Ok(Arc::new(StealthAccount::try_load(wallet, storage, meta).await?))
    }
}

// ============================================================================
// STEALTH ACCOUNT
// ============================================================================

pub struct StealthAccount {
    inner: Arc<Inner>,
    prv_key_data_id: PrvKeyDataId,
    account_index: u64,

    /// Public key for scanning incoming transactions (32 bytes x-only)
    scan_pubkey: XOnlyPublicKey,

    /// Public key for spending (32 bytes x-only)
    spend_pubkey: XOnlyPublicKey,

    /// Stealth address for receiving funds
    stealth_address: StealthAddress,

    /// Unlocked keys (populated after unlock())
    unlocked_keys: Arc<AsyncRwLock<Option<UnlockedStealthKeys>>>,
    wallet_secret_cache: Arc<AsyncRwLock<Option<Arc<Mutex<Secret>>>>>,
    storage_secret_cache: Arc<AsyncRwLock<Option<EphemeralKeyStorageSecret>>>,

    /// Ephemeral key store for spending received UTXOs
    ephemeral_keys: RwLock<Arc<EphemeralKeyStore>>,
    sealed_ephemeral_keys: Arc<AsyncMutex<Option<Vec<u8>>>>,
    /// Store session that the cached keys belong to. Another wallet may be open by the time the account is locked.
    unlocked_session: Mutex<Option<Arc<LocalStoreInner>>>,
    /// Network whose file holds the cached keys, or the sealed keys that could not be written. The wallet may have
    /// switched to another network by the time they are saved. None: no network was selected at unlock.
    ephemeral_network: Mutex<Option<NetworkId>>,
    pending_ephemeral_persist: Arc<AsyncMutex<PendingEphemeralPersist>>,

    /// DAA score when account was created
    creation_daa_score: Option<u64>,
    creation_daa_score_override: AtomicU64,

    /// Optional master anchor link (Iteration 3)
    master_anchor: Mutex<Option<[u8; 32]>>,

    /// Reserved for delegation id (Iteration 4)
    delegation_id: Mutex<Option<DelegationId>>,

    /// Orphan overlay map (Iteration 5)
    orphan_overlay: Arc<DashMap<TransactionOutpoint, OrphanOverlayEntry>>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct OrphanOverlayEntry {
    reason: OrphanReason,
    first_marked_daa: u64,
}

fn delegation_window_ok(record: &DelegationRecordV1, current_daa: u64) -> bool {
    if current_daa == 0 {
        return true;
    }
    if record.valid_from_daa > current_daa {
        return false;
    }
    match record.valid_until_daa {
        Some(until) => current_daa <= until,
        None => true,
    }
}

/// Whether `record` is a grant the store's records still allow: `Active` and above the revocation boundary of its
/// anchor/account ([`is_unrevoked_active`]). The validity window is checked separately.
fn is_unrevoked_in_store(store: &DelegationStore, record: &DelegationRecordV1) -> bool {
    let records = store.by_anchor(&record.anchor);
    is_unrevoked_active(record, records.iter().filter(|(_, r)| r.account_id == record.account_id).map(|(_, r)| r))
}

fn select_delegation_from_records(
    block_daa: u64,
    candidates: Vec<(DelegationId, DelegationRecordV1)>,
) -> (Option<DelegationId>, Option<DelegationRecordV1>, Option<OrphanReason>) {
    if candidates.is_empty() {
        return (None, None, Some(OrphanReason::NoDelegation));
    }

    // If the newest record (by nonce) is revoked, it overrides all earlier
    // active delegations: the UTXOs must count as orphaned (revoked), not as valid by old
    // active records.
    if let Some((_id, latest)) = candidates.iter().max_by_key(|(_, r)| r.nonce)
        && matches!(latest.status, DelegationStatus::Revoked { .. })
    {
        let max_until = candidates.iter().filter_map(|(_, r)| r.valid_until_daa).max();
        if max_until.is_some_and(|limit| block_daa > limit) {
            return (None, None, Some(OrphanReason::DelegationExpired));
        }
        return (None, Some(latest.clone()), Some(OrphanReason::DelegationRevoked));
    }

    // A revocation withdraws every older grant of this anchor/account, not only when it is the newest record: an
    // `Active` record at or below the revocation boundary is never selected again, even after a newer grant above the
    // boundary expires (#112). Candidates are all of one anchor and account.
    let boundary = candidates
        .first()
        .and_then(|(_, first)| revocation_boundary(candidates.iter().map(|(_, r)| r), &first.anchor, &first.account_id));
    let above_boundary = |rec: &DelegationRecordV1| boundary.is_none_or(|boundary| rec.nonce > boundary);

    let mut covering: Option<(DelegationId, DelegationRecordV1)> = None;
    for (id, rec) in candidates.iter().cloned() {
        if !matches!(rec.status, DelegationStatus::Active) || !above_boundary(&rec) {
            continue;
        }
        let starts = rec.valid_from_daa <= block_daa;
        let ends = rec.valid_until_daa.map(|u| block_daa <= u).unwrap_or(true);
        if starts && ends && covering.as_ref().map(|c| rec.nonce > c.1.nonce).unwrap_or(true) {
            covering = Some((id, rec));
        }
    }

    if let Some((id, rec)) = covering {
        return (Some(id), Some(rec), None);
    }

    // Only grants above the boundary decide between "expired" and "not yet valid": a revoked older grant's longer
    // window does not count.
    let max_until = candidates.iter().filter(|(_, r)| above_boundary(r)).filter_map(|(_, r)| r.valid_until_daa).max();
    if max_until.is_some_and(|limit| block_daa > limit) {
        return (None, None, Some(OrphanReason::DelegationExpired));
    }

    (None, None, Some(OrphanReason::NoDelegation))
}

impl StealthAccount {
    /// Returns the spend pubkey (XOnly) for this stealth account.
    pub fn spend_pubkey(&self) -> Result<XOnlyPublicKey> {
        Ok(self.spend_pubkey)
    }

    /// Returns the scan pubkey (XOnly) for this stealth account.
    pub fn scan_pubkey(&self) -> Result<XOnlyPublicKey> {
        Ok(self.scan_pubkey)
    }
    // ========================================================================
    // CONSTRUCTION
    // ========================================================================

    pub fn override_fallback_scan_lookback_for_testing(value: u64) {
        FALLBACK_SCAN_LOOKBACK_OVERRIDE.store(value, Ordering::Relaxed);
    }

    fn effective_creation_daa_score(&self) -> Option<u64> {
        let override_val = self.creation_daa_score_override.load(Ordering::Relaxed);
        if override_val != CREATION_DAA_OVERRIDE_NONE { Some(override_val) } else { self.creation_daa_score }
    }

    /// Creates a new stealth account
    pub async fn try_new(
        wallet: &Arc<Wallet>,
        name: Option<String>,
        prv_key_data_id: PrvKeyDataId,
        account_index: u64,
        scan_pubkey: XOnlyPublicKey,
        spend_pubkey: XOnlyPublicKey,
        creation_daa_score: Option<u64>,
    ) -> Result<Self> {
        let stealth_address = StealthAddress { scan_pubkey, spend_pubkey };

        let storable = Payload::new(account_index, scan_pubkey, spend_pubkey, creation_daa_score, None, None);

        let settings = AccountSettings { name, ..Default::default() };

        let (id, storage_key) = make_account_hashes(crate::deterministic::from_stealth(&prv_key_data_id, &storable));
        let inner = Arc::new(Inner::new(wallet, id, storage_key, settings));

        let ephemeral_keys = Arc::new(EphemeralKeyStore::new_revoked(id));

        Ok(Self {
            inner,
            prv_key_data_id,
            account_index,
            scan_pubkey,
            spend_pubkey,
            stealth_address,
            unlocked_keys: Arc::new(AsyncRwLock::new(None)),
            wallet_secret_cache: Arc::new(AsyncRwLock::new(None)),
            storage_secret_cache: Arc::new(AsyncRwLock::new(None)),
            ephemeral_keys: RwLock::new(ephemeral_keys),
            sealed_ephemeral_keys: Arc::new(AsyncMutex::new(None)),
            unlocked_session: Mutex::new(None),
            ephemeral_network: Mutex::new(None),
            pending_ephemeral_persist: Arc::new(AsyncMutex::new(PendingEphemeralPersist::new())),
            creation_daa_score,
            creation_daa_score_override: AtomicU64::new(CREATION_DAA_OVERRIDE_NONE),
            master_anchor: Mutex::new(None),
            delegation_id: Mutex::new(None),
            orphan_overlay: Arc::new(DashMap::new()),
        })
    }

    /// Testing helper: override stored creation DAA score to control fallback window.
    pub fn override_creation_daa_score_for_testing(&self, value: Option<u64>) {
        let v = value.unwrap_or(CREATION_DAA_OVERRIDE_NONE);
        self.creation_daa_score_override.store(v, Ordering::Relaxed);
    }

    /// Loads an existing stealth account from storage
    pub async fn try_load(wallet: &Arc<Wallet>, storage: &AccountStorage, _meta: Option<Arc<AccountMetadata>>) -> Result<Self> {
        let payload = Payload::try_load(storage)?;
        let prv_key_data_id: PrvKeyDataId = storage.prv_key_data_ids.clone().try_into()?;
        let inner = Arc::new(Inner::from_storage(wallet, storage));

        let scan_pubkey = payload.scan_pubkey()?;
        let spend_pubkey = payload.spend_pubkey()?;
        let stealth_address = StealthAddress { scan_pubkey, spend_pubkey };

        // Use storage.id directly since Inner.id is private
        let ephemeral_keys = Arc::new(EphemeralKeyStore::new_revoked(storage.id));

        let account = Self {
            inner,
            prv_key_data_id,
            account_index: payload.account_index,
            scan_pubkey,
            spend_pubkey,
            stealth_address,
            unlocked_keys: Arc::new(AsyncRwLock::new(None)),
            wallet_secret_cache: Arc::new(AsyncRwLock::new(None)),
            storage_secret_cache: Arc::new(AsyncRwLock::new(None)),
            ephemeral_keys: RwLock::new(ephemeral_keys),
            sealed_ephemeral_keys: Arc::new(AsyncMutex::new(None)),
            unlocked_session: Mutex::new(None),
            ephemeral_network: Mutex::new(None),
            pending_ephemeral_persist: Arc::new(AsyncMutex::new(PendingEphemeralPersist::new())),
            creation_daa_score: payload.creation_daa_score,
            creation_daa_score_override: AtomicU64::new(CREATION_DAA_OVERRIDE_NONE),
            master_anchor: Mutex::new(payload.master_anchor),
            delegation_id: Mutex::new(payload.delegation_id.map(DelegationId)),
            orphan_overlay: Arc::new(DashMap::new()),
        };

        // `delegation_id` is a local pointer to a record in DelegationStore.
        // It must not block loading the account: the store may be empty (best-effort load),
        // the record may be missing or outdated, or the metadata may be out of sync.
        // In these cases clear delegation_id and continue.
        if let Some(id) = account.delegation_id() {
            let mut should_clear = false;
            let anchor_opt = account.master_anchor();
            let Some(anchor) = anchor_opt else {
                log_warn!(
                    "Stealth account {} has delegation_id={} but no master_anchor; clearing delegation_id",
                    account.id().short(),
                    id.0
                );
                should_clear = true;
                // Avoid using anchor below
                if should_clear {
                    *account.delegation_id.lock().unwrap() = None;
                }
                return Ok(account);
            };

            let store = wallet.delegation_store();
            match store.by_id(id) {
                None => {
                    log_warn!(
                        "Stealth account {} references missing delegation_id={}; clearing delegation_id",
                        account.id().short(),
                        id.0
                    );
                    should_clear = true;
                }
                Some(record) => {
                    if let Err(err) = account.validate_delegation_record(&record, Some(anchor)) {
                        log_warn!(
                            "Stealth account {} delegation_id={} failed validation ({}); clearing delegation_id",
                            account.id().short(),
                            id.0,
                            err
                        );
                        should_clear = true;
                    } else {
                        let current_daa = account.wallet().utxo_processor().current_daa_score().unwrap_or(0);
                        if !is_unrevoked_in_store(store, &record) || !account.delegation_window_ok(&record, current_daa) {
                            log_warn!(
                                "Stealth account {} delegation_id={} inactive/outside validity window; clearing delegation_id",
                                account.id().short(),
                                id.0
                            );
                            should_clear = true;
                        }
                    }
                }
            }

            if should_clear {
                *account.delegation_id.lock().unwrap() = None;
            }
        }

        Ok(account)
    }

    // ========================================================================
    // UNLOCK / LOCK SESSION
    // ========================================================================

    /// Unlocks the account by decrypting and caching the stealth keys.
    /// Must be called before scanning or claiming UTXOs.
    pub async fn unlock(&self, wallet_secret: &Secret, payment_secret: Option<&Secret>) -> Result<()> {
        self.unlock_with_key_data(wallet_secret, payment_secret, false).await
    }

    pub(crate) async fn auto_unlock(&self, wallet_secret: &Secret) -> Result<()> {
        self.unlock_with_key_data(wallet_secret, None, true).await
    }

    async fn unlock_with_key_data(&self, wallet_secret: &Secret, payment_secret: Option<&Secret>, automatic: bool) -> Result<()> {
        let mut keys = self.unlocked_keys.write().await;
        let _pending = self.pending_ephemeral_persist.lock().await;
        let session = self.wallet().local_store_session()?;
        let (_writer, descriptor) = if let Some(session) = &session {
            (Some(session.writer().await?), session.location())
        } else {
            (None, self.wallet().store().location())
        };
        let prv_key_data = if let Some(session) = &session {
            let id = self.prv_key_data_id()?;
            session.load_key_data(wallet_secret, id).await?.ok_or(Error::PrivateKeyNotFound(*id))?
        } else {
            self.prv_key_data(wallet_secret.clone()).await?
        };
        if automatic && prv_key_data.payload.is_encrypted() {
            return Ok(());
        }
        let payload = prv_key_data.payload.decrypt(payment_secret)?;
        let xprv = payload.get_xprv(payment_secret)?;

        let derivation = StealthKeyDerivation::from_xprv(&xprv, self.account_index)?;
        if derivation.scan_pubkey != self.scan_pubkey || derivation.spend_pubkey != self.spend_pubkey {
            return Err(Error::Custom("derived stealth keys do not match account public keys".to_string()));
        }

        let protected = prv_key_data.payload.is_encrypted();
        let storage_secret = if protected {
            let payment = payment_secret.ok_or_else(|| Error::Custom("payment secret required for stealth key storage".into()))?;
            let scan_key = zeroize::Zeroizing::new(derivation.scan_secret.secret_bytes());
            EphemeralKeyStorageSecret::protected(&scan_key, payment)
        } else {
            EphemeralKeyStorageSecret::Wallet(wallet_secret.clone())
        };

        if keys.is_some() {
            return Ok(());
        }

        let mut sealed = self.sealed_ephemeral_keys.lock().await;
        let mut cached = self.storage_secret_cache.write().await;
        let store = Arc::new(EphemeralKeyStore::new(*self.id()));
        let folder = descriptor.ok().and_then(|d| d.data_root());
        let selected = self.wallet().network_id().ok();
        // Keys that an earlier lock could not write go to the file of their own network first.
        let sealed_network = *self.ephemeral_network.lock().unwrap();
        if let (Some(snapshot), Some(folder), Some(network_id)) = (sealed.as_ref(), folder.as_deref(), sealed_network)
            && selected != sealed_network
        {
            store.write_snapshot(folder, network_id, snapshot).await?;
            *sealed = None;
        }
        if let Some(snapshot) = sealed.as_ref() {
            store.restore_snapshot(snapshot, &storage_secret)?;
            if sealed_network.is_none() {
                self.adopt_selected_network(folder.as_deref(), &store, wallet_secret, &storage_secret).await?;
            }
        } else {
            if let Some((folder, network_id)) = folder.as_deref().zip(selected) {
                store.load_with_storage_secret(folder, network_id, wallet_secret, &storage_secret).await?;
            }
            *self.ephemeral_network.lock().unwrap() = selected;
        }

        *self.ephemeral_keys.write().unwrap() = store;
        *sealed = None;
        *cached = Some(storage_secret);
        *self.wallet_secret_cache.write().await = Some(match &session {
            Some(session) => session.cache_sidecar_secret(wallet_secret),
            None => Arc::new(Mutex::new(wallet_secret.clone())),
        });
        if let Some(session) = &session {
            session.register_sealed_sidecar(&self.sealed_ephemeral_keys);
        }
        *self.unlocked_session.lock().unwrap() = session.clone();
        *keys = Some(derivation.into_unlocked_keys());
        self.rebuild_orphan_overlay_from_store();
        self.register_cached_stealth_outpoints();
        Ok(())
    }

    /// Locks the account and revokes all handles to this session's spending keys.
    /// An error writing the encrypted snapshot leaves the account locked; call
    /// lock again to retry the write.
    pub async fn lock(&self) -> Result<()> {
        let mut keys = self.unlocked_keys.write().await;
        let mut pending = self.pending_ephemeral_persist.lock().await;
        let session = self.wallet().local_store_session()?;
        // Revoke keys even if a prior wallet/sidecar write requires reopening. A pending
        // encrypted snapshot still requires the writer and keeps close from dropping it.
        let writer = if let Some(session) = &session { session.writer().await.map(Some) } else { Ok(None) };
        let mut sealed = self.sealed_ephemeral_keys.lock().await;
        let mut cached = self.storage_secret_cache.write().await;
        let store = self.ephemeral_keys();
        let folder = self.ephemeral_storage_folder();
        let wallet_secret = self.wallet_secret_cache.read().await.as_ref().map(|shared| shared.lock().unwrap().clone());
        if let Some(EphemeralKeyStorageSecret::Wallet(secret)) = cached.as_mut()
            && let Some(current) = wallet_secret.as_ref()
        {
            *secret = current.clone();
        }
        // An unreadable file must not keep the account unlocked: the keys are sealed and the error is returned below.
        let adopted = match (cached.as_ref(), wallet_secret.as_ref()) {
            (Some(secret), Some(wallet_secret)) if store.is_modified() => {
                self.adopt_selected_network(folder.as_deref(), &store, wallet_secret, secret).await
            }
            _ => Ok(()),
        };
        let location = folder.zip(*self.ephemeral_network.lock().unwrap());
        if let Some(secret) = cached.as_ref() {
            *sealed = store.revoke(secret, location.is_some()).await?;
        }
        *keys = None;
        *cached = None;
        *self.wallet_secret_cache.write().await = None;
        *pending = PendingEphemeralPersist::new();
        self.orphan_overlay.clear();
        adopted?;

        // Keep the ciphertext for resident wallets and allow a failed write to
        // be retried by locking again. The old store stays revoked either way.
        if let Some(snapshot) = sealed.as_ref()
            && let Some((folder, network_id)) = location
        {
            let _writer = writer?;
            store.write_snapshot(&folder, network_id, snapshot).await?;
            *sealed = None;
        }
        *self.unlocked_session.lock().unwrap() = None;
        *self.ephemeral_network.lock().unwrap() = None;
        Ok(())
    }

    fn ephemeral_storage_folder(&self) -> Option<String> {
        let session = self.unlocked_session.lock().unwrap().clone();
        session.map_or_else(|| self.wallet().store().location(), |session| session.location()).ok()?.data_root()
    }

    /// Ties keys that belong to no network yet to the selected one. Its file was not read at unlock, so what it holds is
    /// added first, or the next save would drop it.
    async fn adopt_selected_network(
        &self,
        folder: Option<&str>,
        store: &EphemeralKeyStore,
        wallet_secret: &Secret,
        storage_secret: &EphemeralKeyStorageSecret,
    ) -> Result<()> {
        if self.ephemeral_network.lock().unwrap().is_some() {
            return Ok(());
        }
        let (Some(folder), Ok(network_id)) = (folder, self.wallet().network_id()) else {
            return Ok(());
        };
        let saved = EphemeralKeyStore::new(*self.id());
        saved.load_with_storage_secret(folder, network_id, wallet_secret, storage_secret).await?;
        store.add_missing_entries(saved.entries());
        saved.clear();
        *self.ephemeral_network.lock().unwrap() = Some(network_id);
        Ok(())
    }

    /// Returns true if the account is currently unlocked
    pub async fn is_unlocked(&self) -> bool {
        self.unlocked_keys.read().await.is_some()
    }

    // ========================================================================
    // ACCESSORS
    // ========================================================================

    pub fn stealth_address(&self) -> &StealthAddress {
        &self.stealth_address
    }

    /// Returns a store for the current session. Reacquire it after unlocking.
    pub fn ephemeral_keys(&self) -> Arc<EphemeralKeyStore> {
        self.ephemeral_keys.read().unwrap().clone()
    }

    pub fn account_index(&self) -> u64 {
        self.account_index
    }

    pub fn master_anchor(&self) -> Option<[u8; 32]> {
        *self.master_anchor.lock().unwrap()
    }

    pub fn delegation_id(&self) -> Option<DelegationId> {
        *self.delegation_id.lock().unwrap()
    }

    fn rebuild_orphan_overlay_from_store(&self) {
        self.orphan_overlay.clear();
        for entry in self.ephemeral_keys().entries() {
            if let EphemeralKeyStatus::Orphaned { reason } = entry.status {
                self.orphan_overlay.insert(entry.outpoint, OrphanOverlayEntry { reason, first_marked_daa: entry.created_daa_score });
            }
        }
    }

    fn mark_orphan_overlay(&self, outpoint: TransactionOutpoint, reason: OrphanReason, current_daa: u64) {
        self.orphan_overlay.insert(outpoint, OrphanOverlayEntry { reason, first_marked_daa: current_daa });
    }

    fn apply_orphan_filter(&self, mut settings: GeneratorSettings) -> GeneratorSettings {
        let overlay = self.orphan_overlay.clone();
        if overlay.is_empty() {
            return settings;
        }
        let iter = settings.utxo_iterator;
        let overlay_for_iter = overlay.clone();
        let filtered_iter = iter.filter(move |entry| {
            let op = entry.outpoint();
            let key = TransactionOutpoint::new(op.transaction_id(), op.index());
            !overlay_for_iter.contains_key(&key)
        });
        settings.utxo_iterator = Box::new(filtered_iter);

        if let Some(priority) = settings.priority_utxo_entries.as_mut() {
            let overlay_for_priority = overlay.clone();
            priority.retain(|entry| {
                let op = entry.outpoint();
                let key = TransactionOutpoint::new(op.transaction_id(), op.index());
                !overlay_for_priority.contains_key(&key)
            });
        }
        settings
    }

    /// Returns settings, optionally skipping the orphan UTXO filter.
    /// By default (allow_orphans = false) orphan outputs are hidden.
    pub fn apply_orphan_filter_with_override(&self, settings: GeneratorSettings, allow_orphans: bool) -> GeneratorSettings {
        if allow_orphans { settings } else { self.apply_orphan_filter(settings) }
    }

    fn select_delegation_for_utxo(&self, block_daa: u64) -> (Option<DelegationId>, Option<DelegationRecordV1>, Option<OrphanReason>) {
        let Some(anchor) = self.master_anchor() else {
            // A regular stealth account without a master: treat the UTXO as valid, do not mark it orphan.
            return (None, None, None);
        };

        let store = self.wallet().delegation_store();
        let candidates: Vec<(DelegationId, DelegationRecordV1)> =
            store.by_anchor(&anchor).into_iter().filter(|(_, rec)| rec.account_id == *self.id()).collect();

        if candidates.is_empty() {
            // No records for the expected anchor: either there are no delegations at all,
            // or delegations exist but under another anchor (mismatch).
            if store.has_any_for_account(self.id()) {
                return (None, None, Some(OrphanReason::AnchorMismatch));
            }
            return (None, None, Some(OrphanReason::NoDelegation));
        }

        select_delegation_from_records(block_daa, candidates)
    }

    fn mark_delegation_as_orphaned(&self, delegation_id: DelegationId, reason: OrphanReason, current_daa: u64) -> bool {
        let mut changed = false;
        for entry in self.ephemeral_keys().entries() {
            if entry.delegation_id == Some(delegation_id.0) {
                match entry.status {
                    EphemeralKeyStatus::Expired => continue,
                    EphemeralKeyStatus::Orphaned { reason: ref existing } if *existing == reason => continue,
                    _ => {}
                }
                changed = true;
                let reason_clone = reason.clone();
                self.ephemeral_keys().set_status(entry.outpoint, EphemeralKeyStatus::Orphaned { reason: reason_clone.clone() });
                self.mark_orphan_overlay(entry.outpoint, reason_clone, current_daa);
            }
        }
        changed
    }

    fn validate_delegation_record(&self, record: &DelegationRecordV1, expected_anchor: Option<[u8; 32]>) -> Result<()> {
        let anchor = expected_anchor.ok_or_else(|| Error::Custom("delegation_id set but master_anchor is missing".to_string()))?;
        if record.anchor != anchor {
            return Err(Error::Custom("delegation anchor mismatch".to_string()));
        }
        if record.account_id != *self.id() {
            return Err(Error::Custom("delegation account mismatch".to_string()));
        }
        if record.scan_pubkey != self.scan_pubkey.serialize() || record.spend_pubkey != self.spend_pubkey.serialize() {
            return Err(Error::Custom("delegation pubkeys mismatch".to_string()));
        }
        Ok(())
    }

    fn delegation_window_ok(&self, record: &DelegationRecordV1, current_daa: u64) -> bool {
        delegation_window_ok(record, current_daa)
    }

    async fn delegation_metadata(&self) -> Result<(Option<[u8; 32]>, Option<DelegationId>)> {
        let anchor = match self.master_anchor() {
            Some(a) => a,
            None => return Ok((None, None)),
        };

        let store = self.wallet().delegation_store().clone();
        let current_daa = self.wallet().utxo_processor().current_daa_score().unwrap_or(0);

        // Try explicit delegation id first
        if let Some(id) = self.delegation_id()
            && let Some(record) = store.by_id(id)
            && is_unrevoked_in_store(&store, &record)
            && self.delegation_window_ok(&record, current_daa)
            && self.validate_delegation_record(&record, Some(anchor)).is_ok()
        {
            return Ok((Some(anchor), Some(id)));
        }

        // Fallback to active record from store
        if let Some((id, record)) = store.active_for_account(&anchor, self.id())
            && self.delegation_window_ok(&record, current_daa)
            && self.validate_delegation_record(&record, Some(anchor)).is_ok()
        {
            let mut slot = self.delegation_id.lock().unwrap();
            *slot = Some(id);
            return Ok((Some(anchor), Some(id)));
        }

        Ok((Some(anchor), None))
    }

    pub fn attach_to_master(&self, anchor: [u8; 32]) {
        let mut anchor_slot = self.master_anchor.lock().unwrap();
        *anchor_slot = Some(anchor);
        let mut delegation_slot = self.delegation_id.lock().unwrap();
        *delegation_slot = None;
    }

    pub fn detach_master(&self) {
        let mut anchor_slot = self.master_anchor.lock().unwrap();
        *anchor_slot = None;
        let mut delegation_slot = self.delegation_id.lock().unwrap();
        *delegation_slot = None;
    }

    pub fn set_delegation(&self, anchor: [u8; 32], delegation_id: Option<DelegationId>) {
        let mut anchor_slot = self.master_anchor.lock().unwrap();
        *anchor_slot = Some(anchor);
        let mut delegation_slot = self.delegation_id.lock().unwrap();
        *delegation_slot = delegation_id;
    }

    // ========================================================================
    // STEALTH CHANGE CREATOR
    // ========================================================================

    /// Creates a StealthChangeCreator for use with Generator.
    /// Requires the account to be unlocked.
    pub async fn create_change_creator(&self) -> Result<DynStealthChangeCreator> {
        let keys = self.unlocked_keys.read().await;
        let keys_ref = keys.as_ref().ok_or(Error::AccountLocked)?;

        Ok(Arc::new(StealthChangeCreatorImpl { stealth_address: self.stealth_address, spend_secret: keys_ref.spend_secret }))
    }

    // ========================================================================
    // INTERNAL HELPERS
    // ========================================================================

    fn register_cached_stealth_outpoints(&self) {
        let processor = self.wallet().utxo_processor();
        for outpoint in self.ephemeral_keys().outpoints() {
            processor.register_stealth_outpoint(outpoint, *self.id());
        }
    }

    async fn flush_pending_ephemeral_keys(&self) -> Result<()> {
        let mut pending = self.pending_ephemeral_persist.lock().await;
        let store = self.ephemeral_keys();
        if !pending.is_dirty() && !store.is_modified() {
            return Ok(());
        }

        let session = self.wallet().local_store_session()?;
        let (_writer, descriptor) = if let Some(session) = &session {
            (Some(session.writer().await?), session.location())
        } else {
            (None, self.wallet().store().location())
        };
        let mut cached = self.storage_secret_cache.write().await;
        let shared_secret = self.wallet_secret_cache.read().await.clone();
        if let Some(EphemeralKeyStorageSecret::Wallet(secret)) = cached.as_mut()
            && let Some(shared) = shared_secret.as_ref()
        {
            if session.as_ref().is_some_and(|session| !session.owns_sidecar_secret(shared)) {
                return Err(Error::WalletNotOpen);
            }
            *secret = shared.lock().unwrap().clone();
        }
        let secret = cached.as_ref();
        let wallet_folder = descriptor.ok().and_then(|d| d.data_root());
        if let (Some(secret), Some(shared)) = (secret, shared_secret) {
            let wallet_secret = shared.lock().unwrap().clone();
            self.adopt_selected_network(wallet_folder.as_deref(), &store, &wallet_secret, secret).await?;
        }
        let network_id = *self.ephemeral_network.lock().unwrap();

        if pending.is_dirty() {
            pending.try_flush(secret, wallet_folder.as_deref(), network_id, &store).await?;
            return Ok(());
        }

        // Best-effort flush for status-only changes (orphan/expired/mark_removed):
        // these do not go through `PendingEphemeralPersist::mark_dirty`, but still must be persisted,
        // otherwise lock/unlock (or crash) can silently lose the updated status.
        let Some(secret) = secret else {
            return Ok(());
        };
        let Some(wallet_folder) = wallet_folder.as_deref() else {
            return Ok(());
        };
        let Some(network_id) = network_id else {
            return Ok(());
        };
        store.save_with_storage_secret(wallet_folder, network_id, secret).await?;

        Ok(())
    }

    async fn note_pending_ephemeral_key(&self, outpoint: TransactionOutpoint) {
        {
            let mut pending = self.pending_ephemeral_persist.lock().await;
            pending.mark_dirty(outpoint);
        }

        if let Err(err) = self.flush_pending_ephemeral_keys().await {
            let pending_len = {
                let pending = self.pending_ephemeral_persist.lock().await;
                pending.len()
            };
            log_warn!("Stealth key persistence deferred ({} pending entries): {}", pending_len, err);
        }
    }

    fn fallback_progress_event(account_id: AccountId, processed_blocks: u64, last_daa_score: u64, claimed: u64) -> Events {
        Events::StealthScanProgress { account_id, processed_blocks, last_daa_score, claimed }
    }

    fn should_emit_fallback_progress(processed_blocks: usize, elapsed_secs_since_last_emit: u64) -> bool {
        processed_blocks > 0
            && (processed_blocks.is_multiple_of(FALLBACK_PROGRESS_REPORT_INTERVAL)
                || elapsed_secs_since_last_emit >= FALLBACK_PROGRESS_REPORT_INTERVAL_SECS)
    }

    async fn emit_fallback_progress(&self, processed_blocks: u64, last_daa_score: u64, claimed: u64) {
        log_info!(
            "Stealth fallback progress for {}: processed {} blocks (daa {}), claimed {} UTXOs",
            self.id().short(),
            processed_blocks,
            last_daa_score,
            claimed
        );

        let event = Self::fallback_progress_event(*self.id(), processed_blocks, last_daa_score, claimed);
        if let Err(err) = self.wallet().notify(event).await {
            log_warn!("Failed to emit stealth fallback progress: {}", err);
        }
    }

    fn stealth_entry_from_transaction_output(
        tx_id: RpcTransactionId,
        output_index: u32,
        output: &kaspa_rpc_core::RpcTransactionOutput,
        block_daa_score: u64,
        is_coinbase: bool,
    ) -> Option<(TransactionOutpoint, RpcUtxoEntry)> {
        if output.script_public_key.version() != STEALTH_SCRIPT_VERSION {
            return None;
        }

        // Ensure script encodes a valid stealth payload before accepting it.
        extract_stealth_output(&output.script_public_key).ok()?;

        let outpoint = TransactionOutpoint::new(tx_id, output_index);
        let utxo_entry = RpcUtxoEntry::new(output.value, output.script_public_key.clone(), block_daa_score, is_coinbase);

        Some((outpoint, utxo_entry))
    }

    fn resolve_transaction_id(tx: &kaspa_rpc_core::RpcTransaction, tx_index: usize) -> Option<RpcTransactionId> {
        if let Some(verbose) = tx.verbose_data.as_ref() {
            return Some(verbose.transaction_id);
        }

        match Transaction::try_from(tx.clone()) {
            Ok(cons_tx) => Some(cons_tx.id()),
            Err(err) => {
                log_warn!("Stealth fallback: failed to derive transaction id for tx index {} (error: {})", tx_index, err);
                None
            }
        }
    }

    fn collect_live_stealth_utxos(block: &RpcBlock) -> Vec<(TransactionOutpoint, RpcUtxoEntry)> {
        let block_daa_score = block.header.daa_score;
        let mut live_entries: HashMap<TransactionOutpoint, RpcUtxoEntry> = HashMap::new();

        for (tx_index, tx) in block.transactions.iter().enumerate() {
            let Some(tx_id) = Self::resolve_transaction_id(tx, tx_index) else {
                continue;
            };

            let is_coinbase = tx.subnetwork_id == subnets::SUBNETWORK_ID_COINBASE;

            for (output_index, output) in tx.outputs.iter().enumerate() {
                if let Some((outpoint, utxo_entry)) =
                    Self::stealth_entry_from_transaction_output(tx_id, output_index as u32, output, block_daa_score, is_coinbase)
                {
                    live_entries.insert(outpoint, utxo_entry);
                }
            }

            for input in tx.inputs.iter() {
                let spent: TransactionOutpoint = input.previous_outpoint.into();
                live_entries.remove(&spent);
            }
        }

        live_entries.into_iter().collect()
    }

    async fn process_potential_entry(
        &self,
        entry: &RpcUtxosByAddressesEntry,
        updated_contexts: &mut Vec<UtxoContext>,
        current_daa_score: u64,
    ) -> Result<bool> {
        let outpoint: TransactionOutpoint = entry.outpoint.into();
        if Account::utxo_context(self).contains_outpoint(&outpoint) {
            return Ok(false);
        }

        if let Some(context) = self.try_claim_utxo(entry).await {
            let utxo_ref: crate::utxo::UtxoEntryReference = entry.into();
            context.handle_utxo_added(vec![utxo_ref], current_daa_score).await?;
            if !updated_contexts.iter().any(|c| c.id() == context.id()) {
                updated_contexts.push(context);
            }
            return Ok(true);
        }

        Ok(false)
    }

    async fn scan_via_utxoindex(&self, rpc: &Arc<DynRpcApi>, current_daa_score: u64) -> Result<bool> {
        let mut cursor = None;
        let limit = Some(1000u32);
        let mut total_claimed = 0usize;
        let mut updated_contexts: Vec<UtxoContext> = Vec::new();

        loop {
            let response = match rpc.get_utxos_by_script_version(STEALTH_SCRIPT_VERSION, cursor, limit).await {
                Ok(r) => r,
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("not yet supported over gRPC")
                        || err_str.contains("not supported")
                        || err_str.contains("utxo index")
                        || err_str.contains("utxoindex")
                        || err_str.contains("Method unavailable")
                    {
                        return Ok(false);
                    }
                    return Err(Error::Custom(format!("RPC error during stealth scan: {}", err_str)));
                }
            };

            if response.entries.is_empty() {
                break;
            }

            for entry in response.entries.iter() {
                let utxo_entry =
                    RpcUtxosByAddressesEntry { address: None, outpoint: entry.outpoint, utxo_entry: entry.utxo_entry.clone() };
                if self.process_potential_entry(&utxo_entry, &mut updated_contexts, current_daa_score).await? {
                    total_claimed += 1;
                }
            }

            cursor = response.next_cursor;
            if cursor.is_none() {
                break;
            }
        }

        for context in updated_contexts.iter() {
            context.update_balance().await?;
        }

        if total_claimed > 0 {
            log_info!("Stealth scan complete via utxoindex: claimed {} UTXOs", total_claimed);
        }

        Ok(true)
    }

    async fn scan_via_view_tags(&self, rpc: &Arc<DynRpcApi>, current_daa_score: u64) -> Result<()> {
        let mut cursor: Option<RpcHash> = None;
        let mut seen_hashes = HashSet::new();
        let mut updated_contexts: Vec<UtxoContext> = Vec::new();
        let mut total_claimed = 0usize;
        let mut encountered_full_blocks = false;
        let mut header_only_encountered = false;
        let mut header_only_before_first_full = false;
        let mut earliest_header_daa: Option<u64> = None;
        let creation_daa_score = self.effective_creation_daa_score().unwrap_or(0);
        let lookback_daa = fallback_scan_lookback_daa();
        let reference_daa = if creation_daa_score == 0 { current_daa_score } else { creation_daa_score };
        let min_daa_score = Some(reference_daa).map(|score| score.saturating_sub(lookback_daa)).filter(|score| *score > 0);
        log_info!(
            "Stealth fallback scanning with lookback DAA {} (creation_daa_score={}, current_daa_score={}, min_daa_score={:?})",
            lookback_daa,
            creation_daa_score,
            current_daa_score,
            min_daa_score
        );
        let mut processed_blocks = 0usize;
        let mut last_processed_daa_score = 0u64;
        let mut last_progress_emit = Instant::now();

        'outer: loop {
            let response =
                rpc.get_blocks(cursor, true, true).await.map_err(|e| Error::Custom(format!("GetBlocks RPC error: {}", e)))?;

            if response.block_hashes.is_empty() {
                break;
            }

            let mut processed_new = false;
            for (idx, hash) in response.block_hashes.iter().enumerate() {
                if cursor.is_some() && idx == 0 {
                    continue;
                }

                if !seen_hashes.insert(*hash) {
                    continue;
                }

                processed_new = true;
                if let Some(block) = response.blocks.get(idx) {
                    if block.transactions.is_empty() {
                        header_only_encountered = true;
                        if !encountered_full_blocks {
                            header_only_before_first_full = true;
                            earliest_header_daa = Some(block.header.daa_score);
                        }
                        log_warn!(
                            "Skipping header-only block {} during stealth fallback (node likely pruned before needed history)",
                            hash
                        );
                        continue;
                    }

                    if let Some(min_daa) = min_daa_score
                        && block.header.daa_score < min_daa
                    {
                        continue;
                    }

                    encountered_full_blocks = true;
                    last_processed_daa_score = block.header.daa_score;
                    processed_blocks += 1;
                    let live_outputs = Self::collect_live_stealth_utxos(block);
                    if !live_outputs.is_empty() {
                        log_info!(
                            "Stealth fallback: block {} (daa {}) yielded {} stealth candidates",
                            hash,
                            block.header.daa_score,
                            live_outputs.len()
                        );
                    }
                    for (outpoint, utxo_entry) in live_outputs {
                        let rpc_entry = RpcUtxosByAddressesEntry { address: None, outpoint: outpoint.into(), utxo_entry };
                        if self.process_potential_entry(&rpc_entry, &mut updated_contexts, current_daa_score).await? {
                            total_claimed += 1;
                        }
                    }
                    if Self::should_emit_fallback_progress(processed_blocks, last_progress_emit.elapsed().as_secs()) {
                        self.emit_fallback_progress(processed_blocks as u64, last_processed_daa_score, total_claimed as u64).await;
                        last_progress_emit = Instant::now();
                    }
                }
            }

            if !processed_new {
                break 'outer;
            }

            cursor = response.block_hashes.last().cloned();
            if cursor.is_none() {
                break;
            }
        }

        if !encountered_full_blocks && header_only_encountered {
            return Err(Error::Custom(
                "Stealth block replay fallback requires a node with historical block bodies (current node appears pruned)".into(),
            ));
        }
        if header_only_before_first_full && total_claimed == 0 {
            if let Some(header_daa) = earliest_header_daa
                && creation_daa_score > 0
                && creation_daa_score < header_daa
            {
                return Err(Error::Custom(
                    "Stealth fallback detected missing historical block bodies before account creation; please use archival node"
                        .into(),
                ));
            }
            return Err(Error::Custom(
                "Stealth fallback detected missing historical block bodies before available data (node pruned too aggressively)"
                    .into(),
            ));
        }

        if processed_blocks > 0 {
            self.emit_fallback_progress(processed_blocks as u64, last_processed_daa_score, total_claimed as u64).await;
        }

        for context in updated_contexts.iter() {
            context.update_balance().await?;
        }

        log_info!("Stealth scan via block replay fallback complete: claimed {} UTXOs", total_claimed);

        Ok(())
    }

    /// Internal method to check if UTXO belongs to this account and derive spending key
    fn try_claim_utxo_internal(
        &self,
        utxo: &RpcUtxosByAddressesEntry,
        keys: &UnlockedStealthKeys,
    ) -> Result<Option<EphemeralKeyData>> {
        let script = &utxo.utxo_entry.script_public_key;

        // Check script version
        if script.version() != STEALTH_SCRIPT_VERSION {
            return Ok(None);
        }

        // Parse ephemeral output from script
        let ephemeral_output = match extract_stealth_output(script) {
            Ok(output) => output,
            Err(_) => return Ok(None),
        };

        // Fast check: View Tag (1 byte comparison) - rejects 255/256 non-matching UTXOs instantly
        if !check_view_tag(&ephemeral_output.ephemeral_pubkey, ephemeral_output.view_tag, &keys.scan_secret) {
            return Ok(None);
        }

        // Full check: Compute and verify destination pubkey via ECDH
        match scan_output(&ephemeral_output, &keys.scan_secret, &self.spend_pubkey) {
            Ok(scan_result) => {
                // Derive spending key: spend_secret + blinding_factor
                let spending_secret =
                    derive_spending_key(&keys.spend_secret, &scan_result.blinding_factor).map_err(|e| Error::Custom(e.to_string()))?;

                // destination_pubkey comes from ephemeral_output, not scan_result
                // Use new_xonly for 32-byte x-only pubkey
                Ok(Some(EphemeralKeyData::new_xonly(
                    spending_secret.secret_bytes(),
                    scan_result.blinding_factor.to_be_bytes(),
                    ephemeral_output.destination_pubkey.serialize(),
                )))
            }
            Err(_) => Ok(None), // False positive from View Tag collision (~1/256 chance)
        }
    }

    /// Finalizes a stealth change output after transaction submission.
    /// Stores the pre-computed spending key for the change output.
    pub async fn finalize_stealth_change(
        &self,
        tx_id: kaspa_consensus_core::tx::TransactionId,
        pending: &PendingStealthChange,
        _wallet_secret: &Secret,
    ) -> Result<()> {
        let store = self.ephemeral_keys();
        let outpoint = TransactionOutpoint::new(tx_id, pending.output_index as u32);

        // Use new_xonly for 32-byte x-only pubkey
        let key_data = EphemeralKeyData::new_xonly(
            pending.spending_secret.secret_bytes(),
            pending.blinding_factor.to_be_bytes(),
            pending.destination_pubkey.serialize(),
        );

        let daa_score = self.wallet().utxo_processor().current_daa_score().unwrap_or(0);
        let (anchor, delegation_id) = self.delegation_metadata().await?;

        store.store(outpoint, key_data, daa_score, anchor, delegation_id.map(|d| d.0)).await?;

        // Register in UtxoProcessor's outpoint index
        self.wallet().utxo_processor().register_stealth_outpoint(outpoint, *self.id());

        self.note_pending_ephemeral_key(outpoint).await;
        Ok(())
    }
}

// ============================================================================
// ACCOUNT TRAIT IMPLEMENTATION
// ============================================================================

#[async_trait]
impl Account for StealthAccount {
    fn inner(&self) -> &Arc<Inner> {
        &self.inner
    }

    fn account_kind(&self) -> AccountKind {
        STEALTH_ACCOUNT_KIND.into()
    }

    fn prv_key_data_id(&self) -> Result<&PrvKeyDataId> {
        Ok(&self.prv_key_data_id)
    }

    fn as_dyn_arc(self: Arc<Self>) -> Arc<dyn Account> {
        self
    }

    fn sig_op_count(&self) -> u8 {
        1 // Single Schnorr signature
    }

    fn minimum_signatures(&self) -> u16 {
        1
    }

    /// Returns the stealth address encoded as bech32m (qs1...)
    fn receive_address(&self) -> Result<Address> {
        // Version::Stealth payload: [32 scan][32 spend]
        let prefix = self.wallet().address_prefix()?.to_stealth().ok_or(Error::InvalidNetworkPrefix)?;

        let mut payload = [0u8; 64];
        payload[..32].copy_from_slice(&self.scan_pubkey.serialize());
        payload[32..].copy_from_slice(&self.spend_pubkey.serialize());

        Ok(Address::new(prefix, Version::Stealth, &payload))
    }

    /// Change address is the same as receive address for stealth accounts
    fn change_address(&self) -> Result<Address> {
        self.receive_address()
    }

    fn to_storage(&self) -> Result<AccountStorage> {
        let settings = self.context().settings.clone();
        let master_anchor = *self.master_anchor.lock().unwrap();
        let delegation_id = self.delegation_id.lock().unwrap().map(|id| id.0);
        let storable = Payload::new(
            self.account_index,
            self.scan_pubkey,
            self.spend_pubkey,
            self.creation_daa_score,
            master_anchor,
            delegation_id,
        );

        AccountStorage::try_new(
            STEALTH_ACCOUNT_KIND.into(),
            self.id(),
            self.storage_key(),
            self.prv_key_data_id.into(),
            settings,
            storable,
        )
    }

    fn metadata(&self) -> Result<Option<AccountMetadata>> {
        // Stealth accounts don't use address derivation indexes
        Ok(None)
    }

    fn descriptor(&self) -> Result<AccountDescriptor> {
        let mut descriptor = AccountDescriptor::new(
            STEALTH_ACCOUNT_KIND.into(),
            *self.id(),
            self.name(),
            self.balance(),
            self.prv_key_data_id.into(),
            self.receive_address().ok(),
            self.change_address().ok(),
            None, // No derived addresses for stealth accounts
        )
        .with_property(AccountDescriptorProperty::AccountIndex, self.account_index.into());

        if let Some(anchor) = *self.master_anchor.lock().unwrap() {
            descriptor = descriptor
                .with_property(AccountDescriptorProperty::Other("master_anchor".to_string()), anchor.to_vec().to_hex().into());
        }

        if let Some(delegation_id) = *self.delegation_id.lock().unwrap() {
            descriptor =
                descriptor.with_property(AccountDescriptorProperty::Other("delegation_id".to_string()), delegation_id.0.into());
        }

        Ok(descriptor)
    }

    fn as_stealth_account(self: Arc<Self>) -> Result<Arc<StealthAccount>> {
        Ok(self)
    }

    // ========================================================================
    // LIFECYCLE OVERRIDES
    // ========================================================================

    /// Override connect to register stealth handler
    async fn connect(self: Arc<Self>) -> Result<()> {
        // Register stealth handler in UtxoProcessor
        self.wallet().utxo_processor().register_stealth_handler(self.clone()).await?;

        // Standard connect logic
        let vacated = self.wallet().active_accounts().insert(self.clone().as_dyn_arc());
        if vacated.is_none() && self.wallet().is_connected() {
            self.clone().scan(None, None).await?;
        }

        Ok(())
    }

    /// Override disconnect to unregister stealth handler
    async fn disconnect(&self) -> Result<()> {
        // Unregister stealth handler
        self.wallet().utxo_processor().unregister_stealth_handler(self.id()).await?;

        // Standard disconnect logic
        self.wallet().active_accounts().remove(self.id());

        Ok(())
    }

    /// Override stop to also lock the account
    async fn stop(self: Arc<Self>) -> Result<()> {
        self.lock().await?;
        Account::utxo_context(&*self).clear().await?;
        self.disconnect().await?;
        Ok(())
    }

    // ========================================================================
    // SENDING (override to support stealth change and stealth inputs)
    // ========================================================================

    async fn send(
        self: Arc<Self>,
        destination: PaymentDestination,
        fee_rate: Option<f64>,
        priority_fee_sompi: Fees,
        random_fee_settings: Option<RandomFeeSettings>,
        payload: Option<Vec<u8>>,
        wallet_secret: Secret,
        payment_secret: Option<Secret>,
        abortable: &Abortable,
        notifier: Option<GenerationNotifier>,
    ) -> Result<(GeneratorSummary, Vec<kaspa_hashes::Hash>)> {
        use crate::tx::generator::{Generator, GeneratorSettings, Signer};
        use futures::TryStreamExt;
        use workflow_core::task::yield_executor;

        // Ensure account is unlocked
        if !self.is_unlocked().await {
            return Err(Error::AccountLocked);
        }

        // Create signer for regular inputs
        let keydata = self.prv_key_data(wallet_secret.clone()).await?;
        let signer = Arc::new(Signer::new(self.clone().as_dyn_arc(), keydata, payment_secret));

        // Create stealth signer for stealth inputs
        let stealth_signer = StealthSigner::new(self.ephemeral_keys());

        // Configure generator with stealth change creator
        let settings = GeneratorSettings::try_new_with_account(
            self.clone().as_dyn_arc(),
            destination,
            fee_rate,
            priority_fee_sompi,
            payload,
            random_fee_settings,
        )?;
        let settings = self.apply_orphan_filter(settings);
        let settings = self.clone().ensure_stealth_change_support(settings).await?;

        let generator = Generator::try_new(settings, Some(signer), Some(abortable))?;

        let mut stream = generator.stream();
        let mut ids = vec![];
        let rpc = self.wallet().try_rpc_api().ok_or(Error::NotConnected)?;
        while let Some(transaction) = stream.try_next().await? {
            // Sign regular inputs first
            transaction.try_sign()?;

            // Sign stealth inputs if any
            if transaction.has_stealth_inputs() {
                transaction.try_sign_stealth(&stealth_signer).await?;
            }

            // Submit transaction
            let tx_id = transaction.try_submit(&rpc).await?;

            // Finalize stealth change output if present
            if let Some(pending_change) = transaction.take_stealth_change() {
                self.finalize_stealth_change(tx_id, &pending_change, &wallet_secret).await?;
            }

            ids.push(tx_id);

            if let Some(notifier) = notifier.as_ref() {
                notifier(&transaction);
            }
            yield_executor().await;
        }

        Ok((generator.summary(), ids))
    }

    async fn sweep(
        self: Arc<Self>,
        wallet_secret: Secret,
        payment_secret: Option<Secret>,
        fee_rate: Option<f64>,
        abortable: &Abortable,
        notifier: Option<GenerationNotifier>,
    ) -> Result<(GeneratorSummary, Vec<kaspa_hashes::Hash>)> {
        use crate::tx::generator::{Generator, GeneratorSettings, Signer};
        use futures::TryStreamExt;
        use workflow_core::task::yield_executor;

        if !self.is_unlocked().await {
            return Err(Error::AccountLocked);
        }

        let keydata = self.prv_key_data(wallet_secret.clone()).await?;
        let signer = Arc::new(Signer::new(self.clone().as_dyn_arc(), keydata, payment_secret));
        let stealth_signer = StealthSigner::new(self.ephemeral_keys());
        let settings = GeneratorSettings::try_new_with_account(
            self.clone().as_dyn_arc(),
            PaymentDestination::Change,
            fee_rate,
            Fees::None,
            None,
            None,
        )?;
        let settings = self.apply_orphan_filter(settings);
        let settings = self.clone().ensure_stealth_change_support(settings).await?;
        let generator = Generator::try_new(settings, Some(signer), Some(abortable))?;

        let mut stream = generator.stream();
        let mut ids = vec![];
        let rpc = self.wallet().try_rpc_api().ok_or(Error::NotConnected)?;
        while let Some(transaction) = stream.try_next().await? {
            transaction.try_sign()?;
            if transaction.has_stealth_inputs() {
                transaction.try_sign_stealth(&stealth_signer).await?;
            }
            let tx_id = transaction.try_submit(&rpc).await?;
            if let Some(pending_change) = transaction.take_stealth_change() {
                self.finalize_stealth_change(tx_id, &pending_change, &wallet_secret).await?;
            }
            ids.push(tx_id);

            if let Some(notifier) = notifier.as_ref() {
                notifier(&transaction);
            }
            yield_executor().await;
        }

        Ok((generator.summary(), ids))
    }

    // ========================================================================
    // SCANNING (simplified for MVP)
    // ========================================================================

    async fn scan(self: Arc<Self>, _window_size: Option<usize>, _extent: Option<u32>) -> Result<()> {
        if !self.is_unlocked().await {
            return Err(Error::AccountLocked);
        }

        // Try to use the get_utxos_by_script_version RPC for full historical scan
        let rpc = self.wallet().try_rpc_api().ok_or(Error::NotConnected)?;

        // Get current DAA score for maturity calculation
        let mut current_daa_score = self.wallet().utxo_processor().current_daa_score().unwrap_or(0);

        // Check server capabilities (used for logging / diagnostics)
        let server_info = rpc.get_server_info().await.map_err(|e| Error::Custom(e.to_string()))?;
        if current_daa_score == 0 {
            current_daa_score = server_info.virtual_daa_score;
        }

        if self.scan_via_utxoindex(&rpc, current_daa_score).await? {
            return Ok(());
        }

        if !server_info.has_stealth_support {
            log_warn!("Server lacks stealth-specific RPC extensions; falling back to block replay");
        } else {
            log_info!("Stealth RPC fallback: scanning blocks via block replay");
        }
        self.scan_via_view_tags(&rpc, current_daa_score).await
    }
}

// ============================================================================
// STEALTH UTXO HANDLER IMPLEMENTATION
// ============================================================================

#[async_trait]
impl StealthUtxoHandler for StealthAccount {
    async fn try_claim_utxo(&self, utxo: &RpcUtxosByAddressesEntry) -> Option<UtxoContext> {
        // Keep key derivation and the completed store entry in the same session
        // so lock cannot snapshot an entry before its delegation status is set.
        let keys = self.unlocked_keys.read().await;
        let keys_ref = keys.as_ref()?;
        let store = self.ephemeral_keys();

        match self.try_claim_utxo_internal(utxo, keys_ref) {
            Ok(Some(key_data)) => {
                let outpoint = TransactionOutpoint::new(utxo.outpoint.transaction_id, utxo.outpoint.index);

                let block_daa = utxo.utxo_entry.block_daa_score;
                let current_daa = self.wallet().utxo_processor().current_daa_score().unwrap_or(block_daa);
                let safety_margin =
                    self.wallet().utxo_processor().network_params().map(|p| p.user_transaction_maturity_period_daa()).unwrap_or(0);
                let (selected_id, record, orphan_reason) = self.select_delegation_for_utxo(block_daa);
                let anchor = self.master_anchor();
                let delegation_id = selected_id;
                let valid_until = record.as_ref().and_then(|r| r.valid_until_daa.map(|u| u.saturating_add(safety_margin)));

                if let Err(e) =
                    store.store_with_metadata(outpoint, key_data, block_daa, anchor, delegation_id.map(|d| d.0), valid_until).await
                {
                    log_error!("Failed to store ephemeral key: {}", e);
                    return None;
                }
                let status = match orphan_reason {
                    Some(reason) => {
                        let reason_for_overlay = reason.clone();
                        self.mark_orphan_overlay(outpoint, reason_for_overlay, current_daa);
                        if matches!(reason, OrphanReason::AnchorMismatch)
                            && let Some(expected) = anchor
                        {
                            let _ = self
                                .wallet()
                                .notify(Events::MasterAnchorMismatch {
                                    account_id: *self.id(),
                                    expected_anchor: expected,
                                    actual_anchor: [0u8; 32],
                                })
                                .await;
                            MasterMetrics::global().inc_anchor_mismatch();
                            log_error!(
                                "Master anchor mismatch: master_anchor_expected={} master_anchor_actual=00000000 account_id={}",
                                crate::account::variants::mldsa_master::format_master_anchor_short(&MasterAnchor::new(expected)),
                                self.id()
                            );
                        }
                        EphemeralKeyStatus::Orphaned { reason }
                    }
                    None => EphemeralKeyStatus::Pending { added_daa_score: block_daa },
                };
                store.set_status(outpoint, status);

                self.wallet().utxo_processor().register_stealth_outpoint(outpoint, *self.id());
                self.note_pending_ephemeral_key(outpoint).await;

                Some(Account::utxo_context(self).clone())
            }
            Ok(None) => None, // Not our UTXO
            Err(e) => {
                log_error!("Error claiming stealth UTXO: {}", e);
                None
            }
        }
    }

    fn utxo_context(&self) -> &UtxoContext {
        &self.inner.utxo_context
    }

    fn account_id(&self) -> &AccountId {
        self.id()
    }

    fn has_outpoint(&self, outpoint: &TransactionOutpoint) -> bool {
        Account::utxo_context(self).contains_outpoint(outpoint)
    }

    async fn handle_utxo_removed(&self, outpoint: &TransactionOutpoint) -> Result<()> {
        let current_daa = self.wallet().utxo_processor().current_daa_score().unwrap_or(0);
        match self.ephemeral_keys().mark_removed(outpoint, current_daa).await {
            Ok(()) => {}
            Err(Error::AccountLocked) => return Ok(()),
            Err(err) => return Err(err),
        }
        self.orphan_overlay.remove(outpoint);
        if let Err(err) = self.flush_pending_ephemeral_keys().await {
            log_warn!("Failed to persist stealth keys after utxo removal: {}", err);
        }
        Ok(())
    }

    fn ephemeral_key_store(&self) -> Option<Arc<EphemeralKeyStore>> {
        Some(self.ephemeral_keys())
    }

    async fn on_daa_score_changed(&self, current_daa_score: u64) -> Result<()> {
        self.ephemeral_keys().cleanup_expired(current_daa_score);

        let active: HashSet<_> = self.ephemeral_keys().outpoints().into_iter().collect();
        self.orphan_overlay.retain(|outpoint, _| active.contains(outpoint));

        if let Some(anchor) = self.master_anchor() {
            let store = self.wallet().delegation_store();
            let records: Vec<(DelegationId, DelegationRecordV1)> =
                store.by_anchor(&anchor).into_iter().filter(|(_, r)| r.account_id == *self.id()).collect();

            // 1) Expiry by valid_until for active records (per-id).
            for (id, rec) in records.iter() {
                if matches!(rec.status, DelegationStatus::Active)
                    && let Some(until) = rec.valid_until_daa
                {
                    // `valid_until_daa` is inclusive: a delegation counts as expired only when DAA > until.
                    if current_daa_score > until
                        && self.mark_delegation_as_orphaned(*id, OrphanReason::DelegationExpired, current_daa_score)
                    {
                        let _ = self
                            .wallet()
                            .notify(Events::MasterDelegationExpired {
                                account_id: *self.id(),
                                delegation_id: id.0,
                                anchor,
                                valid_until_daa: until,
                            })
                            .await;
                        log_warn!(
                            "Master delegation expired: master_anchor={} delegation_id={} valid_until_daa={} current_daa_score={}",
                            crate::account::variants::mldsa_master::format_master_anchor_short(&MasterAnchor::new(anchor)),
                            id.0,
                            until,
                            current_daa_score
                        );
                    }
                }
            }

            // 2) Revoked: a revocation withdraws every older active grant of this anchor/account, also when a newer
            // grant follows it (#112). UTXOs received under a grant at or below the revocation boundary are marked
            // orphaned (DelegationRevoked).
            if let Some(boundary) = revocation_boundary(records.iter().map(|(_, r)| r), &anchor, self.id()) {
                for (id, rec) in records.iter() {
                    if rec.nonce < boundary
                        && matches!(rec.status, DelegationStatus::Active)
                        && self.mark_delegation_as_orphaned(*id, OrphanReason::DelegationRevoked, current_daa_score)
                    {
                        let _ = self
                            .wallet()
                            .notify(Events::MasterDelegationRevoked { account_id: *self.id(), delegation_id: id.0, anchor })
                            .await;
                    }
                }
            }
        }
        if let Err(err) = self.flush_pending_ephemeral_keys().await {
            log_warn!("Failed to persist stealth keys after DAA update: {}", err);
        }
        Ok(())
    }
}

// ============================================================================
// STEALTH CHANGE CREATOR IMPLEMENTATION
// ============================================================================

struct StealthChangeCreatorImpl {
    stealth_address: StealthAddress,
    spend_secret: SecretKey,
}

impl StealthChangeCreator for StealthChangeCreatorImpl {
    fn create_change_output(&self, amount: u64) -> Result<(kaspa_consensus_core::tx::TransactionOutput, PendingStealthChange)> {
        use kaspa_stealth::try_create_stealth_output_with_blinding;
        use kaspa_txscript::pay_to_stealth;

        // Create ephemeral output with blinding factor
        let (ephemeral_output, blinding_factor) =
            try_create_stealth_output_with_blinding(&self.stealth_address).map_err(|e| Error::Custom(e.to_string()))?;

        // Pre-compute spending key immediately (critical for change recovery)
        let spending_secret = derive_spending_key(&self.spend_secret, &blinding_factor).map_err(|e| Error::Custom(e.to_string()))?;

        // Create script
        let script = pay_to_stealth(&ephemeral_output);
        let output = kaspa_consensus_core::tx::TransactionOutput::new(amount, script);

        Ok((
            output,
            PendingStealthChange {
                output_index: 0, // Will be set by Generator
                ephemeral_output,
                blinding_factor,
                spending_secret,
                destination_pubkey: ephemeral_output.destination_pubkey,
            },
        ))
    }
}

// ============================================================================
// Orphan-aware helpers (inherent methods)
// ============================================================================

impl StealthAccount {
    /// Send with an option to allow orphan UTXOs.
    pub async fn send_allowing_orphans(
        self: Arc<Self>,
        destination: PaymentDestination,
        fee_rate: Option<f64>,
        priority_fee_sompi: Fees,
        random_fee_settings: Option<RandomFeeSettings>,
        payload: Option<Vec<u8>>,
        wallet_secret: Secret,
        payment_secret: Option<Secret>,
        abortable: &Abortable,
        notifier: Option<GenerationNotifier>,
        allow_orphans: bool,
    ) -> Result<(GeneratorSummary, Vec<kaspa_hashes::Hash>)> {
        use crate::tx::generator::{Generator, GeneratorSettings, Signer};
        use futures::TryStreamExt;
        use workflow_core::task::yield_executor;

        if !self.is_unlocked().await {
            return Err(Error::AccountLocked);
        }

        let keydata = self.prv_key_data(wallet_secret.clone()).await?;
        let signer = Arc::new(Signer::new(self.clone().as_dyn_arc(), keydata, payment_secret));
        let stealth_signer = StealthSigner::new(self.ephemeral_keys());

        let settings = GeneratorSettings::try_new_with_account(
            self.clone().as_dyn_arc(),
            destination,
            fee_rate,
            priority_fee_sompi,
            payload,
            random_fee_settings,
        )?;
        let settings = self.apply_orphan_filter_with_override(settings, allow_orphans);
        let settings = self.clone().ensure_stealth_change_support(settings).await?;

        let generator = Generator::try_new(settings, Some(signer), Some(abortable))?;

        let mut stream = generator.stream();
        let mut ids = vec![];
        let rpc = self.wallet().try_rpc_api().ok_or(Error::NotConnected)?;
        while let Some(transaction) = stream.try_next().await? {
            transaction.try_sign()?;
            if transaction.has_stealth_inputs() {
                transaction.try_sign_stealth(&stealth_signer).await?;
            }
            let tx_id = transaction.try_submit(&rpc).await?;
            if let Some(pending_change) = transaction.take_stealth_change() {
                self.finalize_stealth_change(tx_id, &pending_change, &wallet_secret).await?;
            }
            ids.push(tx_id);
            if let Some(notifier) = notifier.as_ref() {
                notifier(&transaction);
            }
            yield_executor().await;
        }

        Ok((generator.summary(), ids))
    }

    /// Sweep with an option to include orphan UTXOs.
    pub async fn sweep_allowing_orphans(
        self: Arc<Self>,
        wallet_secret: Secret,
        payment_secret: Option<Secret>,
        fee_rate: Option<f64>,
        abortable: &Abortable,
        notifier: Option<GenerationNotifier>,
        allow_orphans: bool,
    ) -> Result<(GeneratorSummary, Vec<kaspa_hashes::Hash>)> {
        use crate::tx::generator::{Generator, GeneratorSettings, Signer};
        use futures::TryStreamExt;
        use workflow_core::task::yield_executor;

        if !self.is_unlocked().await {
            return Err(Error::AccountLocked);
        }

        let keydata = self.prv_key_data(wallet_secret.clone()).await?;
        let signer = Arc::new(Signer::new(self.clone().as_dyn_arc(), keydata, payment_secret));
        let stealth_signer = StealthSigner::new(self.ephemeral_keys());
        let settings = GeneratorSettings::try_new_with_account(
            self.clone().as_dyn_arc(),
            PaymentDestination::Change,
            fee_rate,
            Fees::None,
            None,
            None,
        )?;
        let settings = self.apply_orphan_filter_with_override(settings, allow_orphans);
        let settings = self.clone().ensure_stealth_change_support(settings).await?;
        let generator = Generator::try_new(settings, Some(signer), Some(abortable))?;

        let mut stream = generator.stream();
        let mut ids = vec![];
        let rpc = self.wallet().try_rpc_api().ok_or(Error::NotConnected)?;
        while let Some(transaction) = stream.try_next().await? {
            transaction.try_sign()?;
            if transaction.has_stealth_inputs() {
                transaction.try_sign_stealth(&stealth_signer).await?;
            }
            let tx_id = transaction.try_submit(&rpc).await?;
            if let Some(pending_change) = transaction.take_stealth_change() {
                self.finalize_stealth_change(tx_id, &pending_change, &wallet_secret).await?;
            }
            ids.push(tx_id);

            if let Some(notifier) = notifier.as_ref() {
                notifier(&transaction);
            }
            yield_executor().await;
        }

        Ok((generator.summary(), ids))
    }
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::delegation::DelegationId;
    use crate::deterministic::AccountId;
    use crate::storage::Hint;
    use crate::storage::ephemeral_keys::{EphemeralKeyData, EphemeralKeyStore};
    use crate::storage::interface::{
        AccountStore, AddressBookStore, CreateArgs, Interface, OpenArgs, PrvKeyDataStore, StorageDescriptor, TransactionRecordStore,
        WalletDescriptor, WalletExportOptions,
    };
    use async_trait::async_trait;
    use kaspa_consensus_core::network::{NetworkId, NetworkType};
    use kaspa_consensus_core::subnets;
    use kaspa_hashes::Hash;
    use kaspa_mldsa::MlDsaLevel;
    use kaspa_rpc_core::{RpcBlock, RpcHeader, RpcTransaction, RpcTransactionInput, RpcTransactionOutput, RpcTransactionVerboseData};
    use kaspa_stealth::create_stealth_output;
    use kaspa_txscript::pay_to_stealth;
    use kaspa_wallet_keys::secret::Secret;
    use rand::{SeedableRng, rngs::StdRng};
    use std::sync::Arc;
    #[cfg(not(target_arch = "wasm32"))]
    use tempfile::tempdir;

    fn make_record(valid_from: u64, valid_until: Option<u64>) -> DelegationRecordV1 {
        DelegationRecordV1 {
            version: 1,
            level: MlDsaLevel::Level2 as u8,
            anchor: [0u8; 32],
            account_id: AccountId(Hash::from_u64_word(1)),
            spend_pubkey: [0u8; 32],
            scan_pubkey: [0u8; 32],
            valid_from_daa: valid_from,
            valid_until_daa: valid_until,
            nonce: 0,
            status: DelegationStatus::Active,
            warned_at_daa: None,
            signature: Vec::new(),
        }
    }

    #[test]
    fn select_delegation_prefers_latest_nonce_and_handles_expiry() {
        let rec1 = DelegationRecordV1 { nonce: 1, valid_from_daa: 10, valid_until_daa: Some(20), ..make_record(10, Some(20)) };
        let rec2 = DelegationRecordV1 { nonce: 2, valid_from_daa: 10, valid_until_daa: Some(20), ..make_record(10, Some(20)) };

        let (id, rec, reason) =
            select_delegation_from_records(15, vec![(DelegationId(1), rec1.clone()), (DelegationId(2), rec2.clone())]);
        assert_eq!(id, Some(DelegationId(2)));
        assert_eq!(rec.unwrap().nonce, 2);
        assert!(reason.is_none());

        let (id2, rec2_sel, reason2) = select_delegation_from_records(30, vec![(DelegationId(1), rec1)]);
        assert!(id2.is_none());
        assert!(rec2_sel.is_none());
        assert!(matches!(reason2, Some(OrphanReason::DelegationExpired)));
    }

    #[test]
    fn select_delegation_rejects_when_latest_record_is_revoked() {
        let active = DelegationRecordV1 { nonce: 1, valid_from_daa: 10, valid_until_daa: Some(20), ..make_record(10, Some(20)) };
        let revoked = DelegationRecordV1 {
            nonce: 2,
            valid_from_daa: 10,
            valid_until_daa: Some(20),
            status: DelegationStatus::Revoked { revoked_daa: 15 },
            ..make_record(10, Some(20))
        };

        let (id, rec, reason) =
            select_delegation_from_records(15, vec![(DelegationId(1), active), (DelegationId(2), revoked.clone())]);
        assert!(id.is_none(), "revoked must supersede older active records");
        assert!(matches!(reason, Some(OrphanReason::DelegationRevoked)));
        assert_eq!(rec.unwrap().nonce, revoked.nonce);
    }

    /// The revocation boundary in the real consumer (#112 review): a revocation withdraws every older grant of the same
    /// anchor/account, a new grant above it is selectable, and that grant's expiry does not revive the revoked one.
    #[test]
    fn select_delegation_honours_the_revocation_boundary() {
        let active = |nonce: u64, until: Option<u64>| DelegationRecordV1 { nonce, ..make_record(10, until) };
        let revoked =
            |nonce: u64| DelegationRecordV1 { nonce, status: DelegationStatus::Revoked { revoked_daa: 12 }, ..make_record(10, None) };

        // Active1 -> Revoked2: nothing is selected
        let (id, _, reason) =
            select_delegation_from_records(15, vec![(DelegationId(1), active(1, None)), (DelegationId(2), revoked(2))]);
        assert!(id.is_none());
        assert!(matches!(reason, Some(OrphanReason::DelegationRevoked)), "{reason:?}");

        // Active1 -> Revoked2 -> Active3: the new grant is selected
        let records = vec![(DelegationId(1), active(1, None)), (DelegationId(2), revoked(2)), (DelegationId(3), active(3, Some(20)))];
        let (id, rec, reason) = select_delegation_from_records(15, records.clone());
        assert_eq!(id, Some(DelegationId(3)));
        assert_eq!(rec.unwrap().nonce, 3);
        assert!(reason.is_none());

        // the new grant has expired: Active1, revoked before it, does not come back
        let (id, _, reason) = select_delegation_from_records(30, records);
        assert!(id.is_none(), "a revoked grant must not be revived by a later grant's expiry");
        assert!(matches!(reason, Some(OrphanReason::DelegationExpired)), "{reason:?}");

        // the same with a finite revoked grant whose window is longer than the new one's
        let records =
            vec![(DelegationId(1), active(1, Some(100))), (DelegationId(2), revoked(2)), (DelegationId(3), active(3, Some(20)))];
        let (id, _, reason) = select_delegation_from_records(30, records);
        assert!(id.is_none());
        assert!(matches!(reason, Some(OrphanReason::DelegationExpired)), "{reason:?}");

        // an older grant without expiry and a newer expired one, no revocation: the older grant stays in force
        let (id, rec, reason) =
            select_delegation_from_records(30, vec![(DelegationId(1), active(1, None)), (DelegationId(2), active(2, Some(20)))]);
        assert_eq!(id, Some(DelegationId(1)));
        assert_eq!(rec.unwrap().nonce, 1);
        assert!(reason.is_none());
    }

    /// The same boundary for a linked `delegation_id` (transaction metadata and account load): a grant revoked by a
    /// later record is no longer usable, even with a newer grant above the revocation.
    #[test]
    fn a_linked_grant_below_the_revocation_boundary_is_not_usable() {
        let store = DelegationStore::new();
        let record = |nonce: u64, status: DelegationStatus| DelegationRecordV1 { nonce, status, ..make_record(10, None) };
        let first = record(1, DelegationStatus::Active);
        store.upsert(first.clone(), None).unwrap();
        assert!(is_unrevoked_in_store(&store, &first));

        store.upsert(record(2, DelegationStatus::Revoked { revoked_daa: 12 }), None).unwrap();
        let third = record(3, DelegationStatus::Active);
        store.upsert(third.clone(), None).unwrap();
        assert!(!is_unrevoked_in_store(&store, &first), "revoked by the record at nonce 2");
        assert!(is_unrevoked_in_store(&store, &third), "a new grant above the revocation");

        // a revocation of another account does not withdraw this one's grant
        let other = DelegationRecordV1 {
            account_id: AccountId(Hash::from_u64_word(2)),
            ..record(9, DelegationStatus::Revoked { revoked_daa: 1 })
        };
        store.upsert(other, None).unwrap();
        assert!(is_unrevoked_in_store(&store, &third));
    }

    #[test]
    fn select_delegation_anchor_mismatch_when_no_records() {
        let (id, rec, reason) = select_delegation_from_records(15, vec![]);
        assert!(id.is_none());
        assert!(rec.is_none());
        assert!(matches!(reason, Some(OrphanReason::NoDelegation)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn stealth_ephemeral_status_is_persisted_even_without_pending_queue() {
        #[derive(Clone)]
        struct TestInterface {
            folder: String,
        }

        #[async_trait]
        impl Interface for TestInterface {
            async fn wallet_list(&self) -> Result<Vec<WalletDescriptor>> {
                Ok(vec![])
            }

            fn is_open(&self) -> bool {
                true
            }

            fn location(&self) -> Result<StorageDescriptor> {
                Ok(StorageDescriptor::Internal(self.folder.clone()))
            }

            fn descriptor(&self) -> Option<WalletDescriptor> {
                None
            }

            fn encryption_kind(&self) -> Result<EncryptionKind> {
                Ok(EncryptionKind::XChaCha20Poly1305)
            }

            async fn rename(&self, _wallet_secret: &Secret, _title: Option<&str>, _filename: Option<&str>) -> Result<()> {
                Err(Error::NotImplemented)
            }

            async fn change_secret(&self, _old_wallet_secret: &Secret, _new_wallet_secret: &Secret) -> Result<()> {
                Err(Error::NotImplemented)
            }

            async fn exists(&self, _name: Option<&str>) -> Result<bool> {
                Ok(false)
            }

            async fn create(&self, _wallet_secret: &Secret, _args: CreateArgs) -> Result<WalletDescriptor> {
                Err(Error::NotImplemented)
            }

            async fn open(&self, _wallet_secret: &Secret, _args: OpenArgs) -> Result<()> {
                Err(Error::NotImplemented)
            }

            async fn batch(&self) -> Result<()> {
                Ok(())
            }

            async fn flush(&self, _wallet_secret: &Secret) -> Result<()> {
                Ok(())
            }

            async fn commit(&self, _wallet_secret: &Secret) -> Result<()> {
                Ok(())
            }

            async fn close(&self) -> Result<()> {
                Ok(())
            }

            async fn wallet_export(&self, _wallet_secret: &Secret, _options: WalletExportOptions) -> Result<Vec<u8>> {
                Err(Error::NotImplemented)
            }

            async fn wallet_import(&self, _wallet_secret: &Secret, _serialized_wallet_storage: &[u8]) -> Result<WalletDescriptor> {
                Err(Error::NotImplemented)
            }

            async fn get_user_hint(&self) -> Result<Option<Hint>> {
                Ok(None)
            }

            async fn set_user_hint(&self, _hint: Option<Hint>) -> Result<()> {
                Ok(())
            }

            fn as_prv_key_data_store(&self) -> Result<Arc<dyn PrvKeyDataStore>> {
                Err(Error::NotImplemented)
            }

            fn as_account_store(&self) -> Result<Arc<dyn AccountStore>> {
                Err(Error::NotImplemented)
            }

            fn as_address_book_store(&self) -> Result<Arc<dyn AddressBookStore>> {
                Err(Error::NotImplemented)
            }

            fn as_transaction_record_store(&self) -> Result<Arc<dyn TransactionRecordStore>> {
                Err(Error::NotImplemented)
            }
        }

        let temp = tempdir().expect("tempdir");
        let wallet_folder = temp.path().to_string_lossy().to_string();
        let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
        let store: Arc<dyn Interface> = Arc::new(TestInterface { folder: wallet_folder.clone() });
        let wallet = Arc::new(crate::wallet::Wallet::try_with_rpc(None, store, Some(network_id)).expect("wallet"));

        let wallet_secret = Secret::new(b"persist-test-secret".to_vec());

        let prv_key_data_id = crate::storage::PrvKeyDataId::new_from_slice(&[7u8; 8]);
        let scan_secret = secp256k1::SecretKey::from_slice(&[1u8; 32]).expect("scan sk");
        let spend_secret = secp256k1::SecretKey::from_slice(&[2u8; 32]).expect("spend sk");
        let scan_pubkey = scan_secret.public_key(SECP256K1).x_only_public_key().0;
        let spend_pubkey = spend_secret.public_key(SECP256K1).x_only_public_key().0;

        let stealth =
            StealthAccount::try_new(&wallet, Some("persist-test".into()), prv_key_data_id, 0, scan_pubkey, spend_pubkey, Some(0))
                .await
                .expect("create stealth");

        *stealth.ephemeral_keys.write().unwrap() = Arc::new(EphemeralKeyStore::new(*stealth.id()));

        // What an unlock sets: the network of the keys and the secret for the persistence flush.
        *stealth.ephemeral_network.lock().unwrap() = Some(network_id);
        {
            let mut cache = stealth.storage_secret_cache.write().await;
            *cache = Some(EphemeralKeyStorageSecret::Wallet(wallet_secret.clone()));
        }

        let outpoint = TransactionOutpoint::new(Hash::from_bytes([9u8; 32]), 0);
        let key_data = EphemeralKeyData::new_xonly([3u8; 32], [4u8; 32], [5u8; 32]);

        // Persist initial entry via the normal "pending" path.
        stealth.ephemeral_keys().store(outpoint, key_data, 100, None, None).await.expect("store eph");
        stealth.note_pending_ephemeral_key(outpoint).await;

        // Mutate status only (does not go through pending queue).
        stealth.ephemeral_keys().set_status(outpoint, EphemeralKeyStatus::Orphaned { reason: OrphanReason::DelegationExpired });

        // Block disk writes and check that locking still revokes the retained
        // provider, while a later retry can persist the encrypted snapshot.
        let file = std::path::Path::new(&wallet_folder)
            .join("stealth")
            .join(network_id.to_string())
            .join(format!("{}.keys", stealth.id().to_hex()));
        std::fs::remove_file(&file).expect("remove initial snapshot");
        std::fs::create_dir(&file).expect("block snapshot writes");
        let retained = stealth.ephemeral_keys();
        assert!(stealth.lock().await.is_err());
        assert!(retained.get(&outpoint).await.is_none());
        assert!(retained.entries().is_empty());
        assert!(!stealth.is_unlocked().await);
        std::fs::remove_dir(&file).expect("allow snapshot writes");
        stealth.lock().await.expect("retry persisting sealed keys");
        assert!(retained.load_from_storage(&wallet_folder, network_id, &wallet_secret).await.is_err());

        // Load from disk and verify status matches.
        let loaded = EphemeralKeyStore::new(*stealth.id());
        loaded.load_from_storage(&wallet_folder, network_id, &wallet_secret).await.expect("load");
        let entry = loaded.entries().into_iter().find(|e| e.outpoint == outpoint).expect("entry");
        assert!(matches!(entry.status, EphemeralKeyStatus::Orphaned { reason: OrphanReason::DelegationExpired }));
    }

    #[test]
    fn delegation_window_allows_when_no_daa() {
        let record = make_record(10, Some(20));
        assert!(delegation_window_ok(&record, 0));
    }

    #[test]
    fn delegation_window_blocks_before_start() {
        let record = make_record(10, Some(20));
        assert!(!delegation_window_ok(&record, 5));
    }

    #[test]
    fn delegation_window_blocks_after_end() {
        let record = make_record(10, Some(20));
        assert!(!delegation_window_ok(&record, 25));
    }

    #[test]
    fn delegation_window_allows_within_bounds() {
        let record = make_record(10, Some(20));
        assert!(delegation_window_ok(&record, 15));
    }

    #[test]
    fn delegation_window_open_ended() {
        let record = make_record(10, None);
        assert!(delegation_window_ok(&record, 50));
    }

    fn sample_header(hash_byte: u8, daa_score: u64) -> RpcHeader {
        RpcHeader {
            hash: Hash::from_bytes([hash_byte; 32]),
            version: 0,
            parents_by_level: vec![],
            hash_merkle_root: Hash::default(),
            accepted_id_merkle_root: Hash::default(),
            utxo_commitment: Hash::default(),
            timestamp: 0,
            bits: 0,
            nonce: 0,
            daa_score,
            blue_work: Default::default(),
            blue_score: 0,
            pruning_point: Hash::default(),
        }
    }

    fn make_verbose_tx(
        tx_id: Hash,
        inputs: Vec<RpcTransactionInput>,
        outputs: Vec<RpcTransactionOutput>,
        subnetwork_id: subnets::SubnetworkId,
    ) -> RpcTransaction {
        RpcTransaction {
            version: 0,
            inputs,
            outputs,
            lock_time: 0,
            subnetwork_id,
            gas: 0,
            payload: vec![],
            mass: 0,
            verbose_data: Some(RpcTransactionVerboseData {
                transaction_id: tx_id,
                hash: tx_id,
                compute_mass: 0,
                block_hash: Hash::default(),
                block_time: 0,
            }),
        }
    }

    fn sample_stealth_output(amount: u64) -> (RpcTransactionOutput, RpcTransactionOutpoint) {
        let mut rng = StdRng::seed_from_u64(42);
        let scan_secret = SecretKey::new(&mut rng);
        let spend_secret = SecretKey::new(&mut rng);
        let scan_pubkey = PublicKey::from_secret_key(SECP256K1, &scan_secret).x_only_public_key().0;
        let spend_pubkey = PublicKey::from_secret_key(SECP256K1, &spend_secret).x_only_public_key().0;
        let stealth_address = StealthAddress { scan_pubkey, spend_pubkey };
        let ephemeral_output = create_stealth_output(&stealth_address, &mut rng).expect("ephemeral output");
        let script_public_key = pay_to_stealth(&ephemeral_output);
        let tx_id = Hash::from_bytes([1u8; 32]);
        let outpoint = RpcTransactionOutpoint { transaction_id: tx_id, index: 0 };
        (RpcTransactionOutput { value: amount, script_public_key, verbose_data: None }, outpoint)
    }

    fn build_block(with_spend: bool) -> (RpcBlock, RpcTransactionOutpoint) {
        let tx_id = Hash::from_bytes([1u8; 32]);
        let (output, expected_outpoint) = sample_stealth_output(1000);
        let coinbase_tx = make_verbose_tx(tx_id, vec![], vec![output.clone()], subnets::SUBNETWORK_ID_COINBASE);

        let mut transactions = vec![coinbase_tx];
        if with_spend {
            let spend_id = Hash::from_bytes([2u8; 32]);
            let spend_input = RpcTransactionInput {
                previous_outpoint: expected_outpoint,
                signature_script: vec![],
                sequence: 0,
                sig_op_count: 0,
                verbose_data: None,
            };
            transactions.push(make_verbose_tx(spend_id, vec![spend_input], vec![], subnets::SUBNETWORK_ID_NATIVE));
        }

        let block = RpcBlock { header: sample_header(9, 5), transactions, verbose_data: None };

        (block, expected_outpoint)
    }

    fn test_account_id(suffix: &str) -> AccountId {
        let hex = format!("cafe0000000000000000000000000000000000000000000000000000{}", suffix);
        AccountId::from_hex(&hex).unwrap()
    }

    #[test]
    fn test_stealth_key_derivation() {
        use kaspa_bip32::{Language, Mnemonic, WordCount};

        let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).unwrap();
        let seed = mnemonic.to_seed("");
        let xprv = ExtendedPrivateKey::<SecretKey>::new(seed).unwrap();

        let derivation = StealthKeyDerivation::from_xprv(&xprv, 0).unwrap();

        // Verify keys are valid (32 bytes for x-only)
        assert_eq!(derivation.scan_pubkey.serialize().len(), 32);
        assert_eq!(derivation.spend_pubkey.serialize().len(), 32);

        // Verify deterministic derivation
        let derivation2 = StealthKeyDerivation::from_xprv(&xprv, 0).unwrap();
        assert_eq!(derivation.scan_pubkey, derivation2.scan_pubkey);
        assert_eq!(derivation.spend_pubkey, derivation2.spend_pubkey);

        // Verify different account_index = different keys
        let derivation3 = StealthKeyDerivation::from_xprv(&xprv, 1).unwrap();
        assert_ne!(derivation.scan_pubkey, derivation3.scan_pubkey);
        assert_ne!(derivation.spend_pubkey, derivation3.spend_pubkey);
    }

    #[test]
    fn test_payload_serialization() {
        use rand::rngs::OsRng;

        // Generate test keys
        let scan_secret = SecretKey::new(&mut OsRng);
        let spend_secret = SecretKey::new(&mut OsRng);
        let scan_pubkey_full = PublicKey::from_secret_key(SECP256K1, &scan_secret);
        let spend_pubkey_full = PublicKey::from_secret_key(SECP256K1, &spend_secret);
        let (scan_pubkey, _) = scan_pubkey_full.x_only_public_key();
        let (spend_pubkey, _) = spend_pubkey_full.x_only_public_key();

        let payload = Payload::new(42, scan_pubkey, spend_pubkey, Some(12345), None, None);

        // Serialize
        let bytes = borsh::to_vec(&payload).unwrap();

        // Deserialize
        let restored: Payload = borsh::from_slice(&bytes).unwrap();

        assert_eq!(restored.account_index, 42);
        assert_eq!(restored.creation_daa_score, Some(12345));
        assert_eq!(restored.scan_pubkey().unwrap(), scan_pubkey);
        assert_eq!(restored.spend_pubkey().unwrap(), spend_pubkey);
    }

    #[test]
    fn test_collect_live_stealth_utxos_filters_spent_outputs() {
        let (block, _) = build_block(true);
        let live_entries = StealthAccount::collect_live_stealth_utxos(&block);
        assert!(live_entries.is_empty());
    }

    #[test]
    fn test_collect_live_stealth_utxos_keeps_unspent_outputs() {
        let (block, expected_outpoint) = build_block(false);
        let tx = &block.transactions[0];
        assert_eq!(tx.outputs[0].script_public_key.version(), STEALTH_SCRIPT_VERSION);
        assert_eq!(tx.outputs[0].script_public_key.script().len(), EPHEMERAL_OUTPUT_SIZE);
        assert!(extract_stealth_output(&tx.outputs[0].script_public_key).is_ok());
        assert!(
            StealthAccount::stealth_entry_from_transaction_output(
                tx.verbose_data.as_ref().map(|v| v.transaction_id).unwrap(),
                0,
                &tx.outputs[0],
                block.header.daa_score,
                true
            )
            .is_some()
        );
        let live_entries = StealthAccount::collect_live_stealth_utxos(&block);
        assert_eq!(live_entries.len(), 1);
        let expected: TransactionOutpoint = expected_outpoint.into();
        assert!(live_entries.iter().any(|(outpoint, _)| *outpoint == expected));
    }

    #[test]
    fn test_fallback_progress_event_contents() {
        let account_id = test_account_id("00000001");
        let processed_blocks = 321;
        let last_daa = 654;
        let claimed = 7;

        let event = StealthAccount::fallback_progress_event(account_id, processed_blocks, last_daa, claimed);
        match event {
            Events::StealthScanProgress { account_id: id, processed_blocks: blocks, last_daa_score: daa, claimed: total } => {
                assert_eq!(id, account_id);
                assert_eq!(blocks, processed_blocks);
                assert_eq!(daa, last_daa);
                assert_eq!(total, claimed);
            }
            other => panic!("Unexpected event variant: {:?}", other),
        }
    }

    #[test]
    fn test_should_emit_fallback_progress_by_interval() {
        assert!(!StealthAccount::should_emit_fallback_progress(FALLBACK_PROGRESS_REPORT_INTERVAL - 1, 0));
        assert!(StealthAccount::should_emit_fallback_progress(FALLBACK_PROGRESS_REPORT_INTERVAL, 0));
    }

    #[test]
    fn test_should_emit_fallback_progress_by_timer() {
        assert!(!StealthAccount::should_emit_fallback_progress(1, FALLBACK_PROGRESS_REPORT_INTERVAL_SECS - 1));
        assert!(StealthAccount::should_emit_fallback_progress(1, FALLBACK_PROGRESS_REPORT_INTERVAL_SECS));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn test_pending_ephemeral_keys_flush_after_unlock() {
        let account_id = test_account_id("00000005");
        let store = EphemeralKeyStore::new(account_id);
        let mut pending = PendingEphemeralPersist::new();

        let tx_id = Hash::from_bytes([9u8; 32]);
        let outpoint = TransactionOutpoint::new(tx_id, 0);
        let key_data = EphemeralKeyData::new_xonly([1u8; 32], [2u8; 32], [3u8; 32]);
        store.store(outpoint, key_data, 123, None, None).await.unwrap();

        pending.mark_dirty(outpoint);

        let temp_dir = tempdir().unwrap();
        let wallet_folder = temp_dir.path().to_string_lossy().to_string();
        let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);

        let err = pending.try_flush(None, Some(wallet_folder.as_str()), Some(network_id), &store).await.unwrap_err();
        assert!(matches!(err, Error::Custom(_)));
        assert!(pending.is_dirty());
        assert_eq!(pending.len(), 1);

        let wallet_secret = Secret::from("stealth-persist-test");
        let storage_secret = EphemeralKeyStorageSecret::Wallet(wallet_secret);
        pending.try_flush(Some(&storage_secret), Some(wallet_folder.as_str()), Some(network_id), &store).await.unwrap();

        assert!(!pending.is_dirty());
        assert_eq!(pending.len(), 0);
        assert!(EphemeralKeyStore::storage_exists(&wallet_folder, &account_id, network_id).await.unwrap());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn payment_protected_stealth_cache_migrates_and_persists_received_and_change_keys() -> Result<()> {
        use crate::storage::local::interface::LocalStore;
        use kaspa_bip32::{Language, Mnemonic};

        let temp = tempdir()?;
        let store = Arc::new(LocalStore::at_folder(temp.path().to_str().unwrap()));
        let wallet_secret = Secret::from("wallet password");
        let wrong_wallet_secret = Secret::from("wrong wallet password");
        let payment_secret = Secret::from("payment passphrase");
        let encryption_kind = EncryptionKind::XChaCha20Poly1305;
        store.create(&wallet_secret, CreateArgs::new(None, Some("stealth".into()), encryption_kind, None, true)).await?;
        let mnemonic = Mnemonic::new(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
            Language::English,
        )?;
        let key_data = PrvKeyData::try_new_from_mnemonic(mnemonic, Some(&payment_secret), encryption_kind)?;
        let key_id = key_data.id;
        store.clone().as_prv_key_data_store()?.store(&wallet_secret, key_data).await?;
        let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
        let wallet = Arc::new(crate::wallet::Wallet::try_with_rpc(None, store.clone(), Some(network_id))?);
        let account =
            wallet.create_account_stealth(&wallet_secret, key_id, Some(&payment_secret), None, Some(0)).await?.as_stealth_account()?;
        let folder = Interface::location(store.as_ref())?.data_root().unwrap();

        let outpoint = TransactionOutpoint::new(Hash::from_bytes([67u8; 32]), 1);
        let legacy = EphemeralKeyStore::new(*account.id());
        legacy.store(outpoint, EphemeralKeyData::new_xonly([1; 32], [2; 32], [3; 32]), 100, None, None).await?;
        legacy.save_to_storage(&folder, network_id, &wallet_secret).await?;

        account.auto_unlock(&wallet_secret).await?;
        assert!(!account.is_unlocked().await);
        assert!(account.unlock(&wallet_secret, Some(&Secret::from("wrong payment passphrase"))).await.is_err());
        assert_eq!(legacy.load_from_storage(&folder, network_id, &wallet_secret).await?, 1);

        account.unlock(&wallet_secret, Some(&payment_secret)).await?;
        assert!(account.ephemeral_keys().contains(&outpoint));
        assert!(legacy.load_from_storage(&folder, network_id, &wallet_secret).await.is_err());

        let (output, pending_change) = account.create_change_creator().await?.create_change_output(1_000_000)?;
        let received = TransactionOutpoint::new(Hash::from_bytes([68; 32]), 0);
        let rpc_utxo = RpcUtxosByAddressesEntry {
            address: None,
            outpoint: received.into(),
            utxo_entry: RpcUtxoEntry::new(output.value, output.script_public_key, 120, false),
        };
        assert!(account.try_claim_utxo(&rpc_utxo).await.is_some());
        let change = TransactionOutpoint::new(Hash::from_bytes([69; 32]), 0);
        account.finalize_stealth_change(change.transaction_id, &pending_change, &wallet_secret).await?;

        let status = EphemeralKeyStatus::Confirmed { confirmed_daa_score: 200 };
        account.ephemeral_keys().set_status(outpoint, status.clone());
        account.flush_pending_ephemeral_keys().await?;
        account.lock().await?;
        account.ephemeral_keys().clear(); // Verify the next unlock needs to recover the disk snapshot.
        assert!(account.unlock(&wrong_wallet_secret, Some(&payment_secret)).await.is_err());
        assert!(account.unlock(&wallet_secret, None).await.is_err());
        account.unlock(&wallet_secret, Some(&payment_secret)).await?;
        assert_eq!(account.ephemeral_keys().status(&outpoint), Some(status));
        assert_eq!(account.ephemeral_keys().get(&outpoint).await.unwrap().spending_secret_bytes(), Some([1; 32]));
        for outpoint in [received, change] {
            assert_eq!(
                account.ephemeral_keys().get(&outpoint).await.unwrap().spending_secret_bytes(),
                Some(pending_change.spending_secret.secret_bytes())
            );
        }
        assert!(legacy.load_from_storage(&folder, network_id, &wallet_secret).await.is_err());
        Ok(())
    }

    /// A wallet file `name` with one stealth account that needs no payment secret.
    #[cfg(not(target_arch = "wasm32"))]
    async fn stealth_wallet_at(
        folder: &std::path::Path,
        name: &str,
        wallet_secret: &Secret,
    ) -> Result<(Arc<crate::wallet::Wallet>, Arc<StealthAccount>, String, NetworkId)> {
        use crate::storage::local::interface::LocalStore;
        use kaspa_bip32::{Language, Mnemonic, WordCount};

        let store = Arc::new(LocalStore::at_folder(folder.to_str().unwrap()));
        let encryption_kind = EncryptionKind::XChaCha20Poly1305;
        store.create(wallet_secret, CreateArgs::new(None, Some(name.into()), encryption_kind, None, true)).await?;
        let key_data =
            PrvKeyData::try_new_from_mnemonic(Mnemonic::random(WordCount::Words12, Language::English)?, None, encryption_kind)?;
        let key_id = key_data.id;
        store.clone().as_prv_key_data_store()?.store(wallet_secret, key_data).await?;
        let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
        let wallet = Arc::new(crate::wallet::Wallet::try_with_rpc(None, store.clone(), Some(network_id))?);
        let account = wallet.create_account_stealth(wallet_secret, key_id, None, None, Some(0)).await?.as_stealth_account()?;
        let folder = Interface::location(store.as_ref())?.data_root().unwrap();
        Ok((wallet, account, folder, network_id))
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn stealth_cache_with_a_previous_password_does_not_block_opening_the_wallet() -> Result<()> {
        use crate::wallet::args::WalletOpenArgs;

        let temp = tempdir()?;
        let secret = Secret::from("current password");
        let (wallet, account, folder, network_id) = stealth_wallet_at(temp.path(), "wallet", &secret).await?;
        // Password changes used to leave this file encrypted with the previous password.
        let old = EphemeralKeyStore::new(*account.id());
        let outpoint = TransactionOutpoint::new(Hash::from_bytes([72; 32]), 0);
        old.store(outpoint, EphemeralKeyData::new_xonly([1; 32], [2; 32], [3; 32]), 100, None, None).await?;
        old.save_to_storage(&folder, network_id, &Secret::from("previous password")).await?;
        let path = std::path::PathBuf::from(&folder)
            .join("stealth")
            .join(network_id.to_string())
            .join(format!("{}.keys", account.id().to_hex()));
        let bytes = std::fs::read(&path)?;

        let guard = wallet.guard();
        let guard = guard.lock().await;
        let args = WalletOpenArgs { account_descriptors: true, legacy_accounts: true };
        let descriptors = wallet.open(&secret, Some("wallet".into()), args, &guard).await?.unwrap();
        assert_eq!(descriptors.len(), 1);

        let err = account.unlock(&secret, None).await.unwrap_err().to_string();
        assert!(err.contains(path.to_str().unwrap()), "the error must name the file: {err}");
        assert!(!account.is_unlocked().await);
        assert_eq!(std::fs::read(&path)?, bytes, "an unreadable cache is never overwritten");
        std::fs::rename(&path, path.with_extension("old"))?;
        account.unlock(&secret, None).await?;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn opening_another_wallet_keeps_unsaved_stealth_keys_with_their_wallet() -> Result<()> {
        let temp = tempdir()?;
        let secret = Secret::from("first wallet");
        let other_secret = Secret::from("second wallet");
        let (other, _, other_folder, network_id) = stealth_wallet_at(temp.path(), "second", &other_secret).await?;
        other.store().close().await?;
        let (wallet, account, folder, _) = stealth_wallet_at(temp.path(), "first", &secret).await?;

        account.clone().connect().await?;
        account.unlock(&secret, None).await?;
        let outpoint = TransactionOutpoint::new(Hash::from_bytes([71; 32]), 0);
        // Not flushed yet, as after a failed write.
        account.ephemeral_keys().store(outpoint, EphemeralKeyData::new_xonly([1; 32], [2; 32], [3; 32]), 100, None, None).await?;

        let guard = wallet.guard();
        let guard = guard.lock().await;
        wallet.open(&other_secret, Some("second".into()), Default::default(), &guard).await?;

        assert!(!EphemeralKeyStore::storage_exists(&other_folder, account.id(), network_id).await?);
        let saved = EphemeralKeyStore::new(*account.id());
        assert_eq!(saved.load_from_storage(&folder, network_id, &secret).await?, 1);
        assert!(saved.contains(&outpoint));
        Ok(())
    }

    /// Two outpoints, and a wallet unlocked on the first network while the second one already has a key file.
    #[cfg(not(target_arch = "wasm32"))]
    async fn stealth_wallet_with_two_networks(
        temp: &std::path::Path,
        secret: &Secret,
    ) -> Result<(Arc<crate::wallet::Wallet>, Arc<StealthAccount>, [std::path::PathBuf; 2], [NetworkId; 2])> {
        let (wallet, account, folder, first) = stealth_wallet_at(temp, "wallet", secret).await?;
        let second = NetworkId::with_suffix(NetworkType::Testnet, 18);
        let other = EphemeralKeyStore::new(*account.id());
        other.store(stealth_outpoint(2), EphemeralKeyData::new_xonly([4; 32], [5; 32], [6; 32]), 100, None, None).await?;
        other.save_to_storage(&folder, second, secret).await?;
        let directory = |network: NetworkId| std::path::PathBuf::from(&folder).join("stealth").join(network.to_string());
        account.unlock(secret, None).await?;
        account
            .ephemeral_keys()
            .store(stealth_outpoint(1), EphemeralKeyData::new_xonly([1; 32], [2; 32], [3; 32]), 100, None, None)
            .await?;
        Ok((wallet, account, [directory(first), directory(second)], [first, second]))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn stealth_outpoint(value: u8) -> TransactionOutpoint {
        TransactionOutpoint::new(Hash::from_bytes([value; 32]), 0)
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn saved_stealth_outpoints(
        account: &StealthAccount,
        network: NetworkId,
        secret: &Secret,
    ) -> Result<Vec<TransactionOutpoint>> {
        let saved = EphemeralKeyStore::new(*account.id());
        saved.load_from_storage(&account.wallet().store().location()?.data_root().unwrap(), network, secret).await?;
        let mut outpoints = saved.outpoints();
        outpoints.sort_by_key(|outpoint| outpoint.transaction_id);
        Ok(outpoints)
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn stealth_keys_are_saved_to_the_network_they_were_unlocked_on() -> Result<()> {
        for flush_first in [false, true] {
            let temp = tempdir()?;
            let secret = Secret::from("password");
            let (wallet, account, [_, second_directory], [first, second]) =
                stealth_wallet_with_two_networks(temp.path(), &secret).await?;
            let second_file = second_directory.join(format!("{}.keys", account.id().to_hex()));
            let before = std::fs::read(&second_file)?;

            wallet.set_network_id(&second)?;
            if flush_first {
                account.flush_pending_ephemeral_keys().await?;
            }
            account.lock().await?;

            assert_eq!(std::fs::read(&second_file)?, before, "the file of the selected network is not touched");
            assert_eq!(saved_stealth_outpoints(&account, first, &secret).await?, [stealth_outpoint(1)]);
            account.unlock(&secret, None).await?;
            assert_eq!(account.ephemeral_keys().outpoints(), [stealth_outpoint(2)]);
        }
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn a_retried_save_of_stealth_keys_keeps_their_network() -> Result<()> {
        for unlock_instead_of_lock in [false, true] {
            let temp = tempdir()?;
            let secret = Secret::from("password");
            let (wallet, account, [first_directory, second_directory], [first, second]) =
                stealth_wallet_with_two_networks(temp.path(), &secret).await?;
            let second_file = second_directory.join(format!("{}.keys", account.id().to_hex()));
            let before = std::fs::read(&second_file)?;

            std::fs::write(&first_directory, b"in the way")?;
            assert!(account.lock().await.is_err());
            assert!(!account.is_unlocked().await);
            wallet.set_network_id(&second)?;
            std::fs::remove_file(&first_directory)?;
            if unlock_instead_of_lock {
                account.unlock(&secret, None).await?;
                assert_eq!(account.ephemeral_keys().outpoints(), [stealth_outpoint(2)]);
            } else {
                account.lock().await?;
            }

            assert_eq!(std::fs::read(&second_file)?, before);
            assert_eq!(saved_stealth_outpoints(&account, first, &secret).await?, [stealth_outpoint(1)]);
        }
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn stealth_keys_unlocked_before_a_network_is_selected_are_added_to_its_file() -> Result<()> {
        for flush_first in [false, true] {
            let temp = tempdir()?;
            let secret = Secret::from("password");
            let (wallet, account, [first_directory, _], [_, second]) = stealth_wallet_with_two_networks(temp.path(), &secret).await?;
            // The state after an unlock without a network: nothing was read from disk.
            *account.ephemeral_network.lock().unwrap() = None;
            wallet.set_network_id(&second)?;
            if flush_first {
                account.flush_pending_ephemeral_keys().await?;
            }
            account.lock().await?;
            assert_eq!(saved_stealth_outpoints(&account, second, &secret).await?, [stealth_outpoint(1), stealth_outpoint(2)]);
            assert!(!first_directory.exists());
        }
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn try_load_clears_missing_delegation_id_instead_of_failing() {
        let store = crate::wallet::Wallet::resident_store().expect("resident store");
        let wallet = Arc::new(
            crate::wallet::Wallet::try_with_rpc(None, store, Some(NetworkId::with_suffix(NetworkType::Testnet, 17))).expect("wallet"),
        );

        let mut rng = StdRng::seed_from_u64(123);
        let scan_secret = SecretKey::new(&mut rng);
        let spend_secret = SecretKey::new(&mut rng);
        let scan_pubkey = PublicKey::from_secret_key(SECP256K1, &scan_secret).x_only_public_key().0;
        let spend_pubkey = PublicKey::from_secret_key(SECP256K1, &spend_secret).x_only_public_key().0;

        let stealth = StealthAccount::try_new(
            &wallet,
            Some("stealth-load-test".into()),
            crate::storage::PrvKeyDataId::new(1),
            0,
            scan_pubkey,
            spend_pubkey,
            None,
        )
        .await
        .expect("create stealth");

        let anchor = [7u8; 32];
        stealth.set_delegation(anchor, Some(DelegationId(42)));
        let storage = stealth.to_storage().expect("to_storage");

        // DelegationStore is empty (best-effort load), but the payload contains delegation_id.
        // Loading the account must not fail; delegation_id is cleared.
        let loaded = StealthAccount::try_load(&wallet, &storage, None).await.expect("try_load must succeed");
        assert_eq!(loaded.master_anchor(), Some(anchor));
        assert!(loaded.delegation_id().is_none());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn select_delegation_for_utxo_returns_no_delegation_when_store_has_no_records() {
        let store = crate::wallet::Wallet::resident_store().expect("resident store");
        let wallet = Arc::new(
            crate::wallet::Wallet::try_with_rpc(None, store, Some(NetworkId::with_suffix(NetworkType::Testnet, 17))).expect("wallet"),
        );

        let mut rng = StdRng::seed_from_u64(456);
        let scan_secret = SecretKey::new(&mut rng);
        let spend_secret = SecretKey::new(&mut rng);
        let scan_pubkey = PublicKey::from_secret_key(SECP256K1, &scan_secret).x_only_public_key().0;
        let spend_pubkey = PublicKey::from_secret_key(SECP256K1, &spend_secret).x_only_public_key().0;

        let stealth = StealthAccount::try_new(
            &wallet,
            Some("stealth-select-test".into()),
            crate::storage::PrvKeyDataId::new(1),
            0,
            scan_pubkey,
            spend_pubkey,
            None,
        )
        .await
        .expect("create stealth");

        stealth.attach_to_master([1u8; 32]);

        let (_id, _rec, reason) = stealth.select_delegation_for_utxo(123);
        assert!(matches!(reason, Some(OrphanReason::NoDelegation)));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn select_delegation_for_utxo_returns_anchor_mismatch_when_records_exist_under_other_anchor() {
        let store = crate::wallet::Wallet::resident_store().expect("resident store");
        let wallet = Arc::new(
            crate::wallet::Wallet::try_with_rpc(None, store, Some(NetworkId::with_suffix(NetworkType::Testnet, 17))).expect("wallet"),
        );

        let mut rng = StdRng::seed_from_u64(789);
        let scan_secret = SecretKey::new(&mut rng);
        let spend_secret = SecretKey::new(&mut rng);
        let scan_pubkey = PublicKey::from_secret_key(SECP256K1, &scan_secret).x_only_public_key().0;
        let spend_pubkey = PublicKey::from_secret_key(SECP256K1, &spend_secret).x_only_public_key().0;

        let stealth = StealthAccount::try_new(
            &wallet,
            Some("stealth-select-test-2".into()),
            crate::storage::PrvKeyDataId::new(1),
            0,
            scan_pubkey,
            spend_pubkey,
            None,
        )
        .await
        .expect("create stealth");

        // Account expects anchor A
        let anchor_a = [1u8; 32];
        stealth.attach_to_master(anchor_a);

        // But store contains record for this account under anchor B
        let anchor_b = [2u8; 32];
        let mut rec = DelegationRecordV1::new(
            MlDsaLevel::Level2,
            anchor_b,
            *stealth.id(),
            stealth.spend_pubkey().unwrap().serialize(),
            stealth.scan_pubkey().unwrap().serialize(),
            0,
            None,
            1,
            DelegationStatus::Active,
        );
        rec.signature = vec![0u8; MlDsaLevel::Level2.signature_len()];
        wallet.delegation_store().upsert(rec, None).expect("upsert");

        let (_id, _rec, reason) = stealth.select_delegation_for_utxo(123);
        assert!(matches!(reason, Some(OrphanReason::AnchorMismatch)));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn delegation_expires_only_after_valid_until_daa() {
        let store = crate::wallet::Wallet::resident_store().expect("resident store");
        let wallet = Arc::new(
            crate::wallet::Wallet::try_with_rpc(None, store, Some(NetworkId::with_suffix(NetworkType::Testnet, 17))).expect("wallet"),
        );

        let mut rng = StdRng::seed_from_u64(999);
        let scan_secret = SecretKey::new(&mut rng);
        let spend_secret = SecretKey::new(&mut rng);
        let scan_pubkey = PublicKey::from_secret_key(SECP256K1, &scan_secret).x_only_public_key().0;
        let spend_pubkey = PublicKey::from_secret_key(SECP256K1, &spend_secret).x_only_public_key().0;

        let stealth = StealthAccount::try_new(
            &wallet,
            Some("stealth-expiry-test".into()),
            crate::storage::PrvKeyDataId::new(1),
            0,
            scan_pubkey,
            spend_pubkey,
            None,
        )
        .await
        .expect("create stealth");

        let anchor = [7u8; 32];
        stealth.attach_to_master(anchor);

        // Add delegation record which is valid through DAA=20 (inclusive)
        let valid_until = 20u64;
        let mut rec = DelegationRecordV1::new(
            MlDsaLevel::Level2,
            anchor,
            *stealth.id(),
            stealth.spend_pubkey().unwrap().serialize(),
            stealth.scan_pubkey().unwrap().serialize(),
            0,
            Some(valid_until),
            1,
            DelegationStatus::Active,
        );
        rec.signature = vec![0u8; MlDsaLevel::Level2.signature_len()];
        let delegation_id = wallet.delegation_store().upsert(rec, None).expect("upsert");

        *stealth.ephemeral_keys.write().unwrap() = Arc::new(EphemeralKeyStore::new(*stealth.id()));

        // Seed one ephemeral entry tied to this delegation id
        let outpoint = TransactionOutpoint::new(Hash::from_bytes([1u8; 32]), 0);
        let key_data = EphemeralKeyData::new([1u8; 32], [2u8; 32], [3u8; 33]);
        stealth
            .ephemeral_keys()
            .store_with_metadata(outpoint, key_data, 10, Some(anchor), Some(delegation_id.0), None)
            .await
            .expect("store eph");

        // At DAA == valid_until, delegation is still valid: must NOT orphan.
        stealth.on_daa_score_changed(valid_until).await.expect("daa changed");
        assert!(matches!(stealth.ephemeral_keys().status(&outpoint), Some(EphemeralKeyStatus::Pending { .. })));

        // At DAA == valid_until + 1, delegation expires: must orphan.
        stealth.on_daa_score_changed(valid_until + 1).await.expect("daa changed");
        assert!(matches!(
            stealth.ephemeral_keys().status(&outpoint),
            Some(EphemeralKeyStatus::Orphaned { reason: OrphanReason::DelegationExpired })
        ));
    }
}
