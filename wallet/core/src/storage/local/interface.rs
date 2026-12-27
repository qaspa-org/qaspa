//!
//! Storage interface implementation capable of storing wallet data
//! in a local file system, web browser localstorage and chrome
//! extension storage.
//!

use crate::imports::*;
use crate::storage::interface::{
    AddressBookStore, CreateArgs, OpenArgs, StorageDescriptor, StorageStream, WalletDescriptor, WalletExportOptions,
};
use crate::storage::local::Payload;
use crate::storage::local::Storage;
use crate::storage::local::cache::*;
use crate::storage::local::sidecars::Rotation;
use crate::storage::local::streams::*;
use crate::storage::local::transaction::*;
use crate::storage::local::wallet::WalletStorage;
use slugify_rs::slugify;
use std::path::PathBuf;
use std::sync::Weak;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use workflow_core::runtime::is_web;
use workflow_core::time::unixtime_as_millis_u64;
use workflow_store::fs;

pub fn make_filename(title: &Option<String>, filename: &Option<String>) -> String {
    if let Some(filename) = filename {
        filename.to_string()
    } else if let Some(title) = title {
        slugify!(title)
    } else {
        super::default_wallet_file().to_string()
    }
}

#[derive(Clone)]
pub enum Store {
    Resident,
    Storage(Storage),
}

impl Store {
    fn filename(&self) -> Option<String> {
        match self {
            Store::Resident => None,
            Store::Storage(storage) => Some(storage.filename_as_string()),
        }
    }

    pub fn is_resident(&self) -> bool {
        matches!(self, Store::Resident)
    }
}

/// Exclusive lock on one native wallet profile (`<name>.wallet`), held while the profile is open.
///
/// The lock is `flock(2)` on a separate, never-deleted `<name>.wallet.lock` file, so replacing the wallet file's inode
/// does not affect it; it is released when the process exits. A second writer (another process, or another open of the
/// same profile in this process) fails with [`Error::WalletProfileInUse`]. Local Linux filesystems only: no guarantee
/// is claimed for network shares.
pub(crate) struct ProfileLock {
    #[cfg(not(target_arch = "wasm32"))]
    _file: std::fs::File,
}

impl ProfileLock {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn lock_path(wallet_path: &std::path::Path) -> PathBuf {
        let mut name = wallet_path.file_name().unwrap_or_default().to_os_string();
        name.push(".lock");
        wallet_path.with_file_name(name)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn try_acquire(wallet_path: &std::path::Path) -> Result<Self> {
        let path = Self::lock_path(wallet_path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        let file = options.open(&path).map_err(|err| match err.raw_os_error() {
            #[cfg(windows)]
            Some(32) => Error::WalletProfileInUse(path.display().to_string()),
            _ => Error::from(err),
        })?;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            unsafe extern "C" {
                fn flock(fd: std::os::raw::c_int, operation: std::os::raw::c_int) -> std::os::raw::c_int;
            }
            const LOCK_EX: std::os::raw::c_int = 2;
            const LOCK_NB: std::os::raw::c_int = 4;
            // SAFETY: `file` owns a valid open descriptor for the duration of the call.
            if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
                let err = std::io::Error::last_os_error();
                return Err(if err.kind() == std::io::ErrorKind::WouldBlock {
                    Error::WalletProfileInUse(path.display().to_string())
                } else {
                    err.into()
                });
            }
        }
        Ok(Self { _file: file })
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn try_acquire(_wallet_path: &std::path::Path) -> Result<Self> {
        Ok(Self {})
    }
}

type SealedSidecar = AsyncMutex<Option<Vec<u8>>>;
type RekeyedSidecar = (Arc<SealedSidecar>, Vec<u8>);

pub(crate) struct LocalStoreInner {
    pub cache: Arc<RwLock<Cache>>,
    pub store: RwLock<Arc<Store>>,
    pub transactions: Arc<dyn TransactionRecordStore>,
    /// incremented by every cache mutation
    revision: AtomicU64,
    /// the revision of the last snapshot durably written
    committed: AtomicU64,
    /// serializes every write of the wallet file, and close
    writer: AsyncMutex<()>,
    sidecar_secret: Mutex<Weak<Mutex<Secret>>>,
    sealed_sidecars: Mutex<Vec<Weak<SealedSidecar>>>,
    lock: Mutex<Option<ProfileLock>>,
    closed: AtomicBool,
    /// set when a write may or may not have replaced the file; no further writes until the profile is reopened
    uncertain: AtomicBool,
}

impl LocalStoreInner {
    async fn try_create(wallet_secret: &Secret, folder: &str, args: CreateArgs, is_resident: bool) -> Result<Self> {
        let (store, wallet_title, filename, lock) = if is_resident {
            (Store::Resident, Some("Resident Wallet".to_string()), "resident".to_string(), None)
        } else {
            // log_info!("LocalStoreInner::try_create: folder: {}, args: {:?}, is_resident: {}", folder, args, is_resident);

            let title = args.title.clone();
            let filename = make_filename(&title, &args.filename);

            let storage = Storage::try_new_with_folder(folder, &format!("{filename}.wallet"))?;
            let lock = ProfileLock::try_acquire(storage.filename())?;
            if storage.exists().await? && !args.overwrite_wallet {
                return Err(Error::WalletAlreadyExists);
            }
            (Store::Storage(storage), title, filename, Some(lock))
        };

        let payload = Payload::default();
        let cache =
            Arc::new(RwLock::new(Cache::from_payload(wallet_title, args.user_hint, payload, wallet_secret, args.encryption_kind)?));
        let transactions: Arc<dyn TransactionRecordStore> = if store.is_resident() {
            Arc::new(memory::TransactionStore::default())
        } else if !is_web() {
            Arc::new(fsio::TransactionStore::new(folder, &filename))
        } else {
            Arc::new(indexdb::TransactionStore::new(&filename))
        };

        Ok(Self::new(cache, store, transactions, lock))
    }

    /// Loads a profile. `held` is the profile's lock when this process already holds it (reopening the open profile).
    async fn try_load(wallet_secret: &Secret, folder: &str, args: OpenArgs, held: Option<&LocalStoreInner>) -> Result<Self> {
        let filename = make_filename(&None, &args.filename);
        let storage = Storage::try_new_with_folder(folder, &format!("{filename}.wallet"))?;
        let lock = if held.is_none() { Some(ProfileLock::try_acquire(storage.filename())?) } else { None };

        let wallet = WalletStorage::try_load(&storage).await?;
        let mut cache = Cache::from_wallet(wallet.clone(), wallet_secret)?;
        let mut payment_keys = cache.payment_keys.decrypt::<PaymentKeyInventory>(wallet_secret)?;
        if let Some(profile) = args.payment_profile {
            payment_keys.ensure_chain(&profile.chain_id())?;
        }
        payment_keys.validate()?;
        // a recovery-mode copy opened in place of a wallet (not imported) may predate later issuance: watch the whole
        // supported range from the first scan; the next durable update writes it (root wallet plan A5)
        if payment_keys.materialize_root_range_if_recovery()? > 0 {
            payment_keys.validate()?;
            cache.payment_keys.replace(payment_keys.encrypt(wallet_secret, cache.encryption_kind)?);
        }
        Rotation::recover(&storage, &wallet).await?;
        let cache = Arc::new(RwLock::new(cache));

        let transactions: Arc<dyn TransactionRecordStore> = if !is_web() {
            Arc::new(fsio::TransactionStore::new(folder, &filename))
        } else {
            Arc::new(indexdb::TransactionStore::new(&filename))
        };

        let lock = match held {
            Some(previous) => previous.lock.lock().unwrap().take(),
            None => lock,
        };
        Ok(Self::new(cache, Store::Storage(storage), transactions, lock))
    }

    fn wallet_path(&self) -> Option<PathBuf> {
        match &*self.storage() {
            Store::Storage(storage) => Some(storage.filename().clone()),
            Store::Resident => None,
        }
    }

    fn is_uncertain(&self) -> bool {
        self.uncertain.load(Ordering::SeqCst)
    }

    async fn try_import(wallet_secret: &Secret, folder: &str, serialized_wallet_storage: &[u8]) -> Result<Self> {
        let wallet = WalletStorage::try_from_slice(serialized_wallet_storage)?;
        // Try to decrypt the wallet payload with the provided
        // secret. This will block import if the secret is
        // not correct.
        let _ = wallet.payload(wallet_secret)?;

        let filename = make_filename(&wallet.title, &None);
        let storage = Storage::try_new_with_folder(folder, &format!("{filename}.wallet"))?;
        let lock = ProfileLock::try_acquire(storage.filename())?;
        if storage.exists_sync()? {
            return Err(Error::WalletAlreadyExists);
        }

        let mut cache = Cache::from_wallet(wallet, wallet_secret)?;
        // A restored backup cannot know which of its fresh keys were handed out after it was made: keep them all
        // owned and watched, and never hand them out again. New destinations need a new verified batch.
        let mut payment_keys = cache.payment_keys.decrypt::<PaymentKeyInventory>(wallet_secret)?;
        payment_keys.validate()?;
        payment_keys.retire_fresh_keys();
        payment_keys.restore_operations(rand::random::<u64>() | 1);
        if payment_keys.materialize_root_range_if_recovery()? > 0 {
            // a root backup may predate later issuance: retain its whole supported range (root wallet plan A5)
            payment_keys.validate()?;
        }
        cache.payment_keys.replace(payment_keys.encrypt(wallet_secret, cache.encryption_kind)?);
        let cache = Arc::new(RwLock::new(cache));

        let transactions: Arc<dyn TransactionRecordStore> = if !is_web() {
            Arc::new(fsio::TransactionStore::new(folder, &filename))
        } else {
            Arc::new(indexdb::TransactionStore::new(&filename))
        };

        let inner = Self::new(cache, Store::Storage(storage), transactions, Some(lock));
        inner.set_modified(true); // nothing is on disk yet
        Ok(inner)
    }

    fn new(cache: Arc<RwLock<Cache>>, store: Store, transactions: Arc<dyn TransactionRecordStore>, lock: Option<ProfileLock>) -> Self {
        Self {
            cache,
            store: RwLock::new(Arc::new(store)),
            transactions,
            revision: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            writer: AsyncMutex::new(()),
            sidecar_secret: Mutex::new(Weak::new()),
            sealed_sidecars: Mutex::new(Vec::new()),
            lock: Mutex::new(lock),
            closed: AtomicBool::new(false),
            uncertain: AtomicBool::new(false),
        }
    }

    /// Takes the writer. Fails once the profile is closed (a stale completion) or a write left the file uncertain.
    pub(crate) async fn writer(&self) -> Result<AsyncMutexGuard<'_, ()>> {
        let guard = self.writer.lock().await;
        if self.closed.load(Ordering::SeqCst) {
            return Err(Error::WalletNotOpen);
        }
        if self.uncertain.load(Ordering::SeqCst) {
            return Err(Error::WalletStorageUncertain("an earlier write was not acknowledged".to_string()));
        }
        Ok(guard)
    }

    // These helpers are used under the profile writer. The store keeps only a weak
    // reference so that locking the last stealth account drops the password.
    pub(crate) fn cache_sidecar_secret(&self, secret: &Secret) -> Arc<Mutex<Secret>> {
        let mut cached = self.sidecar_secret.lock().unwrap();
        if let Some(secret) = cached.upgrade() {
            return secret;
        }
        let secret = Arc::new(Mutex::new(secret.clone()));
        *cached = Arc::downgrade(&secret);
        secret
    }

    pub(crate) fn register_sealed_sidecar(&self, snapshot: &Arc<SealedSidecar>) {
        let mut snapshots = self.sealed_sidecars.lock().unwrap();
        snapshots.retain(|entry| entry.strong_count() > 0);
        let weak = Arc::downgrade(snapshot);
        if !snapshots.iter().any(|entry| entry.ptr_eq(&weak)) {
            snapshots.push(weak);
        }
    }

    async fn prepare_sealed_sidecars(&self, old: &Secret, new: &Secret) -> Result<Vec<RekeyedSidecar>> {
        let snapshots = self.sealed_sidecars.lock().unwrap().iter().filter_map(Weak::upgrade).collect::<Vec<_>>();
        let mut rekeyed = Vec::new();
        for snapshot in snapshots {
            let current = snapshot.lock().await;
            if let Some(bytes) = current.as_ref()
                && !bytes.starts_with(crate::storage::ephemeral_keys::PAYMENT_PROTECTED_V1)
            {
                let encrypted = Encrypted::try_from_slice(bytes)?.reencrypt(old, new)?;
                rekeyed.push((snapshot.clone(), borsh::to_vec(&encrypted)?));
            }
        }
        Ok(rekeyed)
    }

    async fn commit_sealed_sidecars(snapshots: Vec<RekeyedSidecar>) {
        for (snapshot, bytes) in snapshots {
            *snapshot.lock().await = Some(bytes);
        }
    }

    pub(crate) fn owns_sidecar_secret(&self, secret: &Arc<Mutex<Secret>>) -> bool {
        self.sidecar_secret.lock().unwrap().ptr_eq(&Arc::downgrade(secret))
    }

    pub(crate) fn authenticate_sidecar_secret(&self, secret: &Secret) -> Result<()> {
        self.cache.read().unwrap().prv_key_data.decrypt::<PrvKeyDataMap>(secret)?;
        Ok(())
    }

    fn refresh_sidecar_secret(&self, secret: &Secret) {
        if let Some(cached) = self.sidecar_secret.lock().unwrap().upgrade() {
            *cached.lock().unwrap() = secret.clone();
        }
    }

    /// Writes `wallet` (the cache at `revision`) under the writer guard and records the outcome.
    async fn write(&self, storage: &Storage, wallet: WalletStorage, revision: u64) -> Result<()> {
        match wallet.try_store(storage).await {
            Ok(()) => {
                self.committed.fetch_max(revision, Ordering::SeqCst);
                Ok(())
            }
            Err(err) => {
                if matches!(err, Error::WalletStorageUncertain(_)) {
                    self.uncertain.store(true, Ordering::SeqCst);
                }
                Err(err)
            }
        }
    }

    /// The decrypted payment key inventory.
    pub fn payment_keys(&self, secret: &Secret) -> Result<PaymentKeyInventory> {
        Ok(self.cache.read().unwrap().payment_keys.decrypt::<PaymentKeyInventory>(secret)?.unwrap())
    }

    /// Applies `update` to the payment key inventory and durably writes the snapshot under the writer before
    /// returning. If the write fails before replacing the file, the inventory in memory is restored; if it is
    /// uncertain, the session refuses further writes until it is reopened.
    pub(crate) async fn update_payment_keys<T>(
        &self,
        secret: &Secret,
        update: impl FnOnce(&mut PaymentKeyInventory) -> Result<T>,
    ) -> Result<T> {
        let store = self.storage();
        // payment keys are only handed out from a durably stored profile
        let Store::Storage(storage) = &*store else { return Err(Error::ResidentWallet) };
        let _writer = self.writer().await?;
        let was_clean = !self.is_modified();
        let (out, wallet, revision, previous) = {
            let mut cache = self.cache.write().unwrap();
            let mut inventory = cache.payment_keys.decrypt::<PaymentKeyInventory>(secret)?;
            let out = update(&mut inventory)?;
            inventory.validate_binding()?;
            if let Some(root) = inventory.root() {
                root.validate(inventory.keys())?; // never publish an inconsistent root
            }
            let previous = cache.payment_keys.clone();
            let encrypted = inventory.encrypt(secret, cache.encryption_kind)?;
            cache.payment_keys.replace(encrypted);
            let wallet = match cache.to_wallet(None, secret) {
                Ok(wallet) => wallet,
                Err(err) => {
                    cache.payment_keys.replace(previous);
                    return Err(err);
                }
            };
            self.set_modified(true);
            (out, wallet, self.revision.load(Ordering::SeqCst), previous)
        };
        match self.write(storage, wallet, revision).await {
            Ok(()) => Ok(out),
            Err(err) => {
                if !matches!(err, Error::WalletStorageUncertain(_)) {
                    let mut cache = self.cache.write().unwrap();
                    if self.revision.load(Ordering::SeqCst) == revision {
                        cache.payment_keys.replace(previous);
                        if was_clean {
                            self.committed.store(revision, Ordering::SeqCst); // memory equals the file again
                        }
                    } else {
                        self.uncertain.store(true, Ordering::SeqCst);
                    }
                }
                Err(err)
            }
        }
    }

    /// Imports `artifact` into a new profile in an isolated directory through the ordinary import and durable write,
    /// reopens it from disk and returns its payment keys. The directory is removed afterwards.
    #[cfg(not(target_arch = "wasm32"))]
    async fn restore_in_isolation(parent: &std::path::Path, secret: &Secret, artifact: &[u8]) -> Result<PaymentKeyInventory> {
        // a new private directory next to the wallet: never shared /tmp, never an existing directory
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = parent.join(format!(".verify-{}-{nanos}", std::process::id()));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&dir)?;
        let folder = dir.to_string_lossy().to_string();
        let result = async {
            let imported = Self::try_import(secret, &folder, artifact).await?;
            imported.store(secret).await?;
            let name = imported.descriptor().filename;
            imported.close().await?;
            drop(imported);
            let reopened = Self::try_load(secret, &folder, OpenArgs::new(Some(name)), None).await?;
            let inventory = reopened.payment_keys(secret);
            reopened.close().await?;
            inventory
        }
        .await;
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    /// Verifies that `artifact` (an export of this wallet, read back from where it is kept) restores payment key batch
    /// `batch` exactly, and records it as the batch's backup. Returns the artifact's SHA-256. The batch is covered only
    /// after [`Self::acknowledge_payment_key_custody`].
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn verify_payment_key_backup(&self, secret: &Secret, batch: u32, artifact: &[u8], now_ms: u64) -> Result<[u8; 32]> {
        use sha2::{Digest, Sha256};
        let live = self.payment_keys(secret)?;
        let digest = live.batch(batch)?.digest;
        let parent = self.wallet_path().and_then(|p| p.parent().map(|p| p.to_path_buf())).ok_or(Error::ResidentWallet)?;
        let restored = Self::restore_in_isolation(&parent, secret, artifact).await?;
        live.verify_restored_batch(batch, &restored)?;
        let artifact_sha256: [u8; 32] = Sha256::digest(artifact).into();
        self.update_payment_keys(secret, |inventory| inventory.record_coverage(batch, &digest, artifact_sha256, now_ms)).await?;
        Ok(artifact_sha256)
    }

    /// The exported artifact. Its payment keys that are fresh now are marked retired in the artifact: whatever
    /// restores it (import, or copying it in place of the wallet file) cannot know which of them were handed out later.
    async fn try_export(&self, wallet_secret: &Secret, _options: WalletExportOptions) -> Result<Vec<u8>> {
        // only durably committed state is exported: nothing a failed write may still roll back
        let _writer = if let Store::Storage(_) = &*self.storage() { Some(self.writer().await?) } else { None };
        if self.is_modified() {
            return Err(Error::custom("the wallet has unsaved changes; commit them before exporting"));
        }
        let mut wallet = self.cache.read().unwrap().to_wallet(None, wallet_secret)?;
        let mut payload = wallet.payload(wallet_secret)?;
        payload.payment_keys.retire_fresh_keys();
        payload.payment_keys.restore_operations(0); // each copy draws its scope at its first new operation
        // the copy is a recovery-mode root: it carries the whole supported range, whoever opens it (plan A5)
        payload.payment_keys.materialize_root_range_if_recovery()?;
        wallet.payload = payload.encrypt(wallet_secret, wallet.encryption_kind)?;
        Ok(borsh::to_vec(&wallet)?)
    }

    fn storage(&self) -> Arc<Store> {
        self.store.read().unwrap().clone()
    }

    async fn rename(&self, filename: &str) -> Result<()> {
        let _writer = self.writer().await?;
        let store = (**self.store.read().unwrap()).clone();
        let filename = make_filename(&None, &Some(filename.to_string()));
        if filename.is_empty() {
            return Err(Error::InvalidFilename("filename is empty".to_string()));
        }
        if filename.contains('/') || filename.contains('\\') {
            return Err(Error::InvalidFilename("filename must not contain path separators".to_string()));
        }
        match store {
            Store::Resident => Err(Error::ResidentWallet),
            Store::Storage(mut storage) => {
                let current = storage.filename().clone();
                let parent = current.parent().ok_or_else(|| Error::InvalidFilename("invalid wallet path".to_string()))?;
                let old_stem = current
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| Error::InvalidFilename("invalid wallet filename".to_string()))?;

                // No-op rename.
                if filename == old_stem {
                    return Ok(());
                }

                let target_wallet_path = parent.join(format!("{filename}.wallet"));
                let target_lock = ProfileLock::try_acquire(&target_wallet_path)?;
                if fs::exists_sync(&target_wallet_path)? {
                    return Err(Error::WalletAlreadyExists);
                }

                let old_data_root = parent.join(old_stem);
                let new_data_root = parent.join(&filename);
                if fs::exists_sync(&new_data_root)? {
                    return Err(Error::WalletAlreadyExists);
                }

                // Rename wallet file first; if moving the auxiliary data dir fails, rollback.
                storage.rename_sync(target_wallet_path.to_string_lossy().as_ref())?;
                if fs::exists_sync(&old_data_root)?
                    && let Err(err) = fs::rename_sync(&old_data_root, &new_data_root)
                {
                    // Best-effort rollback: move wallet file back.
                    let _ = storage.rename_sync(current.to_string_lossy().as_ref());
                    return Err(err.into());
                }
                *self.store.write().unwrap() = Arc::new(Store::Storage(storage));
                *self.lock.lock().unwrap() = Some(target_lock);
                Ok(())
            }
        }
    }

    async fn change_secret(&self, old_secret: &Secret, new_secret: &Secret) -> Result<()> {
        let _writer = self.writer().await?;
        let sealed = self.prepare_sealed_sidecars(old_secret, new_secret).await?;
        match &*self.storage() {
            Store::Resident => {
                Self::rekey(&mut self.cache.write().unwrap(), old_secret, new_secret)?;
                self.refresh_sidecar_secret(new_secret);
                Self::commit_sealed_sidecars(sealed).await;
                Ok(())
            }
            Store::Storage(storage) => {
                self.authenticate_sidecar_secret(old_secret)?;
                let mut rotation = Rotation::prepare(storage, old_secret, new_secret).await?;
                let (wallet, revision, previous) = {
                    let mut cache = self.cache.write().unwrap();
                    let previous = Self::rekey(&mut cache, old_secret, new_secret)?;
                    let wallet = match cache.to_wallet(None, new_secret) {
                        Ok(wallet) => wallet,
                        Err(err) => {
                            cache.prv_key_data.replace(previous.0);
                            cache.payment_keys.replace(previous.1);
                            return Err(err);
                        }
                    };
                    (wallet, self.revision.load(Ordering::SeqCst), previous)
                };
                let result = async {
                    if let Some(rotation) = &mut rotation {
                        rotation.stage(storage, &wallet).await?;
                    }
                    #[cfg(target_arch = "wasm32")]
                    let write_result = if rotation.is_some() {
                        // Filesystem-backed WASM also needs an atomic switch of the main file.
                        // Browser storage (no journal) uses its usual single-key update.
                        super::sidecars::replace(storage.filename(), &borsh::to_vec(&wallet)?).await.map(|()| {
                            self.committed.fetch_max(revision, Ordering::SeqCst);
                        })
                    } else {
                        self.write(storage, wallet, revision).await
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    let write_result = self.write(storage, wallet, revision).await;
                    if let Err(err) = write_result {
                        if rotation.is_some() && !matches!(err, Error::WalletStorageUncertain(_)) {
                            Rotation::discard(storage).await.map_err(|err| Error::WalletStorageUncertain(err.to_string()))?;
                        }
                        return Err(err);
                    }
                    if let Some(rotation) = rotation {
                        rotation.finish(storage).await.map_err(|err| Error::WalletStorageUncertain(err.to_string()))?;
                    }
                    Ok(())
                }
                .await;

                match &result {
                    Ok(()) => {
                        self.refresh_sidecar_secret(new_secret);
                        Self::commit_sealed_sidecars(sealed).await;
                    }
                    Err(Error::WalletStorageUncertain(_)) => self.uncertain.store(true, Ordering::SeqCst),
                    Err(_) => {
                        // The files still use the old password. Restore the cache unless a concurrent
                        // mutation makes the snapshot ambiguous, in which case require a reopen.
                        let mut cache = self.cache.write().unwrap();
                        if self.revision.load(Ordering::SeqCst) == revision {
                            cache.prv_key_data.replace(previous.0);
                            cache.payment_keys.replace(previous.1);
                        } else {
                            self.uncertain.store(true, Ordering::SeqCst);
                        }
                    }
                }
                result
            }
        }
    }

    /// Re-encrypts the cache's secrets from `old` to `new`; returns the previous ciphertexts.
    fn rekey(cache: &mut Cache, old_secret: &Secret, new_secret: &Secret) -> Result<(Encrypted, Encrypted)> {
        let old_prv_key_data: Decrypted<PrvKeyDataMap> = cache.prv_key_data.decrypt(old_secret)?;
        let mut prv_key_map = old_prv_key_data.unwrap();
        Self::reencrypt_master_payloads(&mut prv_key_map, old_secret, new_secret)?;
        let new_prv_key_data = Decrypted::new(prv_key_map).encrypt(new_secret, cache.encryption_kind)?;
        let new_payment_keys =
            cache.payment_keys.decrypt::<PaymentKeyInventory>(old_secret)?.encrypt(new_secret, cache.encryption_kind)?;
        let previous = (cache.prv_key_data.clone(), cache.payment_keys.clone());
        cache.prv_key_data.replace(new_prv_key_data);
        cache.payment_keys.replace(new_payment_keys);
        Ok(previous)
    }

    fn reencrypt_master_payloads(map: &mut PrvKeyDataMap, old_secret: &Secret, new_secret: &Secret) -> Result<()> {
        for prv in map.values_mut() {
            prv.reencrypt_mldsa_master_seed(old_secret, new_secret)?;
        }
        Ok(())
    }

    pub async fn update_stored_metadata(&self) -> Result<()> {
        match &*self.storage() {
            Store::Resident => Ok(()),
            Store::Storage(storage) => {
                // take current metadata, load wallet, replace metadata, store wallet
                // this bypasses the cache payload and wallet encryption
                let _writer = self.writer().await?;
                let metadata: Vec<AccountMetadata> = (&self.cache.read().unwrap().metadata).try_into()?;
                let mut wallet = WalletStorage::try_load(storage).await?;
                wallet.replace_metadata(metadata);
                self.write(storage, wallet, 0).await
            }
        }
    }

    // pub fn cache(&self) -> &Cache {
    //     &self.cache
    // }

    // pub fn cache_read(&self) -> RwLockReadGuard<Cache> {
    //     self.cache.read().unwrap()
    // }

    // pub fn cache_write(&self) -> RwLockWriteGuard<Cache> {
    //     self.cache.write().unwrap()
    // }

    pub(crate) async fn commit_delegations(&self, wallet_secret: &Secret, network: NetworkId, bytes: Vec<u8>) -> Result<()> {
        let _writer = self.writer().await?;
        self.authenticate_sidecar_secret(wallet_secret)?;
        let storage = self.storage();
        let Store::Storage(storage) = &*storage else {
            return Ok(());
        };
        let (wallet, revision) = {
            let cache = self.cache.read().unwrap();
            (cache.to_wallet(None, wallet_secret)?, self.revision.load(Ordering::SeqCst))
        };
        let mut update = Rotation::delegation_update(storage, network, bytes).await?;
        if let Err(err) = update.stage(storage, &wallet).await {
            if matches!(err, Error::WalletStorageUncertain(_)) {
                self.uncertain.store(true, Ordering::SeqCst);
            }
            return Err(err);
        }
        #[cfg(target_arch = "wasm32")]
        let written = super::sidecars::replace(storage.filename(), &borsh::to_vec(&wallet)?).await.map(|()| {
            self.committed.fetch_max(revision, Ordering::SeqCst);
        });
        #[cfg(not(target_arch = "wasm32"))]
        let written = self.write(storage, wallet, revision).await;
        if let Err(err) = written {
            if matches!(err, Error::WalletStorageUncertain(_)) {
                self.uncertain.store(true, Ordering::SeqCst);
            }
            if !matches!(err, Error::WalletStorageUncertain(_))
                && let Err(discard) = Rotation::discard(storage).await
            {
                self.uncertain.store(true, Ordering::SeqCst);
                return Err(Error::WalletStorageUncertain(discard.to_string()));
            }
            return Err(err);
        }
        if let Err(err) = update.finish(storage).await {
            self.uncertain.store(true, Ordering::SeqCst);
            return Err(Error::WalletStorageUncertain(err.to_string()));
        }
        Ok(())
    }

    pub async fn store(&self, wallet_secret: &Secret) -> Result<()> {
        match &*self.storage() {
            Store::Resident => Ok(()),
            Store::Storage(storage) => {
                let _writer = self.writer().await?;
                let (wallet, revision) = {
                    let cache = self.cache.read().unwrap();
                    (cache.to_wallet(None, wallet_secret)?, self.revision.load(Ordering::SeqCst))
                };
                self.write(storage, wallet, revision).await
            }
        }
    }

    /// Records a cache mutation (`true`). Call after the mutation is visible in the cache.
    #[inline]
    pub fn set_modified(&self, modified: bool) {
        if modified {
            self.revision.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Whether the cache holds changes not yet durably written.
    #[inline]
    pub fn is_modified(&self) -> bool {
        match &*self.storage() {
            Store::Resident => false,
            Store::Storage(_) => self.revision.load(Ordering::SeqCst) != self.committed.load(Ordering::SeqCst),
        }
    }

    /// Waits for an in-flight write, then ends the session: later writes through this instance fail, and the profile
    /// lock is released.
    async fn close(&self) -> Result<()> {
        let _writer = self.writer.lock().await;
        self.closed.store(true, Ordering::SeqCst);
        self.lock.lock().unwrap().take();
        Ok(())
    }

    fn descriptor(&self) -> WalletDescriptor {
        let filename = self
            .storage()
            .filename()
            .and_then(|f| PathBuf::from(f).file_stem().and_then(|f| f.to_str().map(String::from)))
            .unwrap_or_else(|| "resident".to_string());
        WalletDescriptor { title: self.cache.read().unwrap().wallet_title.clone(), filename }
    }

    pub(crate) fn location(&self) -> Result<StorageDescriptor> {
        let store = self.storage();
        match &*store {
            Store::Resident => Ok(StorageDescriptor::Resident),
            Store::Storage(storage) => Ok(StorageDescriptor::Internal(storage.filename_as_string())),
        }
    }
}

impl Drop for LocalStoreInner {
    fn drop(&mut self) {
        if self.is_modified() && !self.uncertain.load(Ordering::SeqCst) {
            log_error!("LocalStoreInner::drop called while modified flag is true");
        }
    }
}

pub struct Location {
    pub folder: String,
}

impl Location {
    pub fn new(folder: &str) -> Self {
        Self { folder: folder.to_string() }
    }
}

impl Default for Location {
    fn default() -> Self {
        Self { folder: super::default_storage_folder().to_string() }
    }
}

#[derive(Clone)]
pub(crate) struct LocalStore {
    location: Arc<Mutex<Option<Arc<Location>>>>,
    inner: Arc<Mutex<Option<Arc<LocalStoreInner>>>>,
    is_resident: bool,
    batch: Arc<AtomicBool>,
}

impl LocalStore {
    pub fn try_new(is_resident: bool) -> Result<Self> {
        Ok(Self {
            location: Arc::new(Mutex::new(Some(Arc::new(Location::default())))),
            inner: Arc::new(Mutex::new(None)),
            is_resident,
            batch: Arc::new(AtomicBool::new(false)),
        })
    }

    /// A store whose wallet files live in `folder`.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn at_folder(folder: &str) -> Self {
        let store = Self::try_new(false).unwrap();
        *store.location.lock().unwrap() = Some(Arc::new(Location::new(folder)));
        store
    }

    pub fn inner(&self) -> Result<Arc<LocalStoreInner>> {
        self.inner.lock().unwrap().as_ref().cloned().ok_or(Error::WalletNotOpen)
    }

    fn location(&self) -> Option<Arc<Location>> {
        self.location.lock().unwrap().clone()
    }

    #[allow(dead_code)]
    async fn wallet_export_impl(&self, wallet_secret: &Secret, _options: WalletExportOptions) -> Result<Vec<u8>> {
        self.inner()?.try_export(wallet_secret, _options).await
    }

    async fn wallet_import_impl(&self, wallet_secret: &Secret, serialized_wallet_storage: &[u8]) -> Result<WalletDescriptor> {
        let location = self.location().expect("initialized wallet storage location");
        let inner = LocalStoreInner::try_import(wallet_secret, &location.folder, serialized_wallet_storage).await?;
        inner.store(wallet_secret).await?;
        let wallet_descriptor = inner.descriptor();
        Ok(wallet_descriptor)
    }
}

#[async_trait]
impl Interface for LocalStore {
    fn as_prv_key_data_store(&self) -> Result<Arc<dyn PrvKeyDataStore>> {
        Ok(self.inner()?)
    }

    fn as_account_store(&self) -> Result<Arc<dyn AccountStore>> {
        Ok(self.inner()?)
    }

    fn as_address_book_store(&self) -> Result<Arc<dyn AddressBookStore>> {
        Ok(self.inner()?)
    }

    fn as_transaction_record_store(&self) -> Result<Arc<dyn TransactionRecordStore>> {
        Ok(self.inner()?.transactions.clone())
    }

    fn descriptor(&self) -> Option<WalletDescriptor> {
        self.inner.lock().unwrap().as_ref().map(|inner| inner.descriptor())
    }

    fn encryption_kind(&self) -> Result<EncryptionKind> {
        Ok(self.inner()?.cache.read().unwrap().encryption_kind)
    }

    async fn rename(&self, wallet_secret: &Secret, title: Option<&str>, filename: Option<&str>) -> Result<()> {
        let inner = self.inner.lock().unwrap().clone().ok_or(Error::WalletNotOpen)?;
        if let Some(title) = title {
            inner.cache.write().unwrap().wallet_title = Some(title.to_string());
            self.commit(wallet_secret).await?;
        }

        if let Some(filename) = filename {
            inner.rename(filename).await?;
        }
        Ok(())
    }

    fn verify_wallet_secret(&self, wallet_secret: &Secret) -> Result<()> {
        let inner = self.inner()?;
        let _: Decrypted<PrvKeyDataMap> = inner.cache.read().unwrap().prv_key_data.decrypt(wallet_secret)?;
        Ok(())
    }

    /// change the secret of the currently open wallet
    async fn change_secret(&self, old_wallet_secret: &Secret, new_wallet_secret: &Secret) -> Result<()> {
        let inner = self.inner.lock().unwrap().clone().ok_or(Error::WalletNotOpen)?;
        inner.change_secret(old_wallet_secret, new_wallet_secret).await?;
        Ok(())
    }

    async fn exists(&self, name: Option<&str>) -> Result<bool> {
        let location = self.location.lock().unwrap().clone().unwrap();
        let store =
            Storage::try_new_with_folder(&location.folder, &format!("{}.wallet", name.unwrap_or(super::default_wallet_file())))?;
        store.exists().await
    }

    async fn create(&self, wallet_secret: &Secret, args: CreateArgs) -> Result<WalletDescriptor> {
        let location = self.location().expect("initialized wallet storage location");

        let inner = Arc::new(LocalStoreInner::try_create(wallet_secret, &location.folder, args, self.is_resident).await?);
        let descriptor = inner.descriptor();
        self.batch.store(false, Ordering::SeqCst);
        let previous = self.inner.lock().unwrap().replace(inner);
        if let Some(previous) = previous {
            previous.close().await?;
        }

        Ok(descriptor)
    }

    async fn open(&self, wallet_secret: &Secret, args: OpenArgs) -> Result<()> {
        let previous = self.inner.lock().unwrap().clone();
        // an uncertain session may be replaced with unwritten changes: reopening is how it is reconciled
        if previous.as_ref().is_some_and(|inner| inner.is_modified() && !inner.is_uncertain()) {
            return Err(Error::Custom("LocalStore::open called while modified flag is true".to_string()));
        }

        let location = self.location.lock().unwrap().clone().unwrap();
        let target = Storage::try_new_with_folder(&location.folder, &format!("{}.wallet", make_filename(&None, &args.filename)))?;
        let inner = match previous {
            // reopening the open profile: load under its lock, and move the lock only once the load succeeded
            Some(previous) if previous.wallet_path().as_ref() == Some(target.filename()) => {
                let _writer = previous.writer.lock().await;
                let inner = LocalStoreInner::try_load(wallet_secret, &location.folder, args, Some(&previous)).await?;
                previous.closed.store(true, Ordering::SeqCst);
                inner
            }
            // the previous session stays open if the new profile fails to load
            previous => {
                let inner = LocalStoreInner::try_load(wallet_secret, &location.folder, args, None).await?;
                if let Some(previous) = previous {
                    previous.close().await?;
                }
                inner
            }
        };
        self.batch.store(false, Ordering::SeqCst);
        self.inner.lock().unwrap().replace(Arc::new(inner));
        Ok(())
    }

    async fn wallet_list(&self) -> Result<Vec<WalletDescriptor>> {
        let location = self.location.lock().unwrap().clone().unwrap();

        let folder = fs::resolve_path(&location.folder)?;
        let files = fs::readdir(folder.clone(), false).await?;
        let wallets = files
            .iter()
            .filter_map(|de| {
                let file_name = de.file_name();
                file_name.ends_with(".wallet").then(|| file_name.trim_end_matches(".wallet").to_string())
            })
            .collect::<Vec<_>>();

        let mut descriptors = vec![];
        for filename in wallets.into_iter() {
            let path = folder.join(format!("{}.wallet", filename));
            // TODO - refactor on native to read directly from file (skip temporary buffer creation)
            let wallet_data = fs::read(&path).await;
            let title =
                wallet_data.ok().and_then(|data| WalletStorage::try_from_slice(data.as_slice()).ok()).and_then(|wallet| wallet.title);
            descriptors.push(WalletDescriptor { title, filename });
        }

        Ok(descriptors)
    }

    fn is_open(&self) -> bool {
        self.inner.lock().unwrap().is_some()
    }

    fn location(&self) -> Result<StorageDescriptor> {
        self.inner()?.location()
    }

    async fn batch(&self) -> Result<()> {
        self.batch.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn flush(&self, wallet_secret: &Secret) -> Result<()> {
        if !self.batch.load(Ordering::SeqCst) {
            return Err(Error::Custom("flush() called while not in batch mode".to_string()));
        }

        self.batch.store(false, Ordering::SeqCst);
        self.commit(wallet_secret).await?;
        Ok(())
    }

    async fn commit(&self, wallet_secret: &Secret) -> Result<()> {
        if !self.batch.load(Ordering::SeqCst) {
            self.inner()?.store(wallet_secret).await?;
        }
        Ok(())
    }

    async fn close(&self) -> Result<()> {
        let current = self.inner()?;
        // an uncertain profile may be closed with unwritten changes: reopening is how it is reconciled
        if current.is_modified() && !current.is_uncertain() {
            return Err(Error::Custom("LocalStore::close called while modified flag is true".to_string()));
        }

        if !self.is_open() {
            return Err(Error::WalletNotOpen);
        }

        let inner = self.inner.lock().unwrap().take().ok_or(Error::WalletNotOpen)?;
        inner.close().await?;
        self.batch.store(false, Ordering::SeqCst);

        Ok(())
    }

    async fn get_user_hint(&self) -> Result<Option<Hint>> {
        Ok(self.inner()?.cache.read().unwrap().user_hint.clone())
    }

    async fn set_user_hint(&self, user_hint: Option<Hint>) -> Result<()> {
        self.inner()?.cache.write().unwrap().user_hint = user_hint;
        Ok(())
    }

    async fn wallet_export(&self, wallet_secret: &Secret, options: WalletExportOptions) -> Result<Vec<u8>> {
        self.wallet_export_impl(wallet_secret, options).await
    }

    async fn wallet_import(&self, wallet_secret: &Secret, serialized_wallet_storage: &[u8]) -> Result<WalletDescriptor> {
        self.wallet_import_impl(wallet_secret, serialized_wallet_storage).await
    }

    async fn payment_keys(&self, wallet_secret: &Secret) -> Result<PaymentKeyInventory> {
        self.inner()?.payment_keys(wallet_secret)
    }

    async fn generate_payment_key_batch(&self, wallet_secret: &Secret, chain: [u8; 32], roles: Vec<(KeyRole, usize)>) -> Result<u32> {
        self.inner()?.update_payment_keys(wallet_secret, |keys| keys.generate_batch(&chain, &roles)).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn verify_payment_key_backup(&self, wallet_secret: &Secret, batch: u32, artifact: &[u8]) -> Result<[u8; 32]> {
        self.inner()?.verify_payment_key_backup(wallet_secret, batch, artifact, unixtime_as_millis_u64()).await
    }

    async fn acknowledge_payment_key_custody(
        &self,
        wallet_secret: &Secret,
        batch: u32,
        artifact_sha256: [u8; 32],
        statement: &str,
    ) -> Result<()> {
        let now = unixtime_as_millis_u64();
        self.inner()?
            .update_payment_keys(wallet_secret, |keys| keys.acknowledge_custody(batch, &artifact_sha256, statement, now))
            .await
    }

    async fn reserve_payment_key(&self, wallet_secret: &Secret, role: KeyRole, operation: &str) -> Result<Address> {
        self.inner()?
            .update_payment_keys(wallet_secret, |keys| {
                let key = keys.reserve(role, operation)?.clone();
                key.address(&keys.batch(key.batch)?.chain)
            })
            .await
    }
}

#[async_trait]
impl PrvKeyDataStore for LocalStoreInner {
    async fn is_empty(&self) -> Result<bool> {
        Ok(self.cache.read().unwrap().prv_key_data_info.is_empty())
    }

    async fn iter(&self) -> Result<StorageStream<Arc<PrvKeyDataInfo>>> {
        Ok(Box::pin(PrvKeyDataInfoStream::new(self.cache.clone())))
    }

    async fn load_key_info(&self, prv_key_data_id: &PrvKeyDataId) -> Result<Option<Arc<PrvKeyDataInfo>>> {
        Ok(self.cache.read().unwrap().prv_key_data_info.map.get(prv_key_data_id).cloned())
    }

    async fn load_key_data(&self, wallet_secret: &Secret, prv_key_data_id: &PrvKeyDataId) -> Result<Option<PrvKeyData>> {
        let prv_key_data_map: Decrypted<PrvKeyDataMap> = self.cache.read().unwrap().prv_key_data.decrypt(wallet_secret)?;
        Ok(prv_key_data_map.get(prv_key_data_id).cloned())
    }

    async fn store(&self, wallet_secret: &Secret, prv_key_data: PrvKeyData) -> Result<()> {
        let mut cache = self.cache.write().unwrap();
        let encryption_kind = cache.encryption_kind;
        let mut prv_key_data_map: Decrypted<PrvKeyDataMap> = cache.prv_key_data.decrypt(wallet_secret)?;
        let prv_key_data_info = Arc::new((&prv_key_data).into());
        cache.prv_key_data_info.insert(prv_key_data.id, prv_key_data_info)?;
        prv_key_data_map.insert(prv_key_data.id, prv_key_data);
        cache.prv_key_data.replace(prv_key_data_map.encrypt(wallet_secret, encryption_kind)?);
        self.set_modified(true);
        Ok(())
    }

    async fn remove(&self, wallet_secret: &Secret, prv_key_data_id: &PrvKeyDataId) -> Result<()> {
        let mut cache = self.cache.write().unwrap();
        let encryption_kind = cache.encryption_kind;
        let mut prv_key_data_map: Decrypted<PrvKeyDataMap> = cache.prv_key_data.decrypt(wallet_secret)?;
        prv_key_data_map.remove(prv_key_data_id);
        cache.prv_key_data.replace(prv_key_data_map.encrypt(wallet_secret, encryption_kind)?);
        self.set_modified(true);
        Ok(())
    }
}

#[async_trait]
impl AccountStore for LocalStoreInner {
    async fn is_empty(&self) -> Result<bool> {
        Ok(self.cache.read().unwrap().accounts.is_empty())
    }

    async fn iter(
        &self,
        prv_key_data_id_filter: Option<PrvKeyDataId>,
    ) -> Result<StorageStream<(Arc<AccountStorage>, Option<Arc<AccountMetadata>>)>> {
        Ok(Box::pin(AccountStream::new(self.cache.clone(), prv_key_data_id_filter)))
    }

    async fn len(&self, prv_key_data_id_filter: Option<PrvKeyDataId>) -> Result<usize> {
        let len = match prv_key_data_id_filter {
            Some(filter) => {
                self.cache.read().unwrap().accounts.vec.iter().filter(|account| account.prv_key_data_ids.contains(&filter)).count()
            }
            None => self.cache.read().unwrap().accounts.vec.len(),
        };

        Ok(len)
    }

    async fn load_single(&self, ids: &AccountId) -> Result<Option<(Arc<AccountStorage>, Option<Arc<AccountMetadata>>)>> {
        let cache = self.cache.read().unwrap();
        if let Some(account) = cache.accounts.load_single(ids)? {
            Ok(Some((account, cache.metadata.load_single(ids)?)))
        } else {
            Ok(None)
        }
    }

    async fn load_multiple(&self, ids: &[AccountId]) -> Result<Vec<(Arc<AccountStorage>, Option<Arc<AccountMetadata>>)>> {
        let cache = self.cache.read().unwrap();
        let accounts = cache.accounts.load_multiple(ids)?;
        accounts
            .into_iter()
            .map(|account| {
                cache.metadata.load_single(account.id()).map(|metadata| (account.clone(), metadata)).or_else(|_| Ok((account, None)))
            })
            .collect::<Result<Vec<_>>>()
    }

    async fn store_single(&self, account: &AccountStorage, metadata: Option<&AccountMetadata>) -> Result<()> {
        let mut cache = self.cache.write().unwrap();
        cache.accounts.store_single(account)?;
        if let Some(metadata) = metadata {
            cache.metadata.store_single(metadata)?;
        }
        self.set_modified(true);
        Ok(())
    }

    async fn store_multiple(&self, data: Vec<(AccountStorage, Option<AccountMetadata>)>) -> Result<()> {
        let mut cache = self.cache.write().unwrap();
        let (accounts, metadata): (Vec<_>, Vec<_>) = data.into_iter().unzip();
        cache.accounts.store_multiple(accounts)?;
        cache.metadata.store_multiple(metadata.into_iter().flatten().collect())?;
        self.set_modified(true);
        Ok(())
    }

    async fn remove(&self, ids: &[&AccountId]) -> Result<()> {
        let mut cache = self.cache.write().unwrap();
        cache.accounts.remove(ids)?;
        cache.metadata.remove(ids)?;

        self.set_modified(true);

        Ok(())
    }

    async fn update_metadata(&self, metadata: Vec<AccountMetadata>) -> Result<()> {
        self.cache.write().unwrap().metadata.store_multiple(metadata)?;
        self.update_stored_metadata().await?;
        Ok(())
    }
}

#[async_trait]
impl AddressBookStore for LocalStoreInner {
    async fn iter(&self) -> Result<StorageStream<Arc<AddressBookEntry>>> {
        Ok(Box::pin(AddressBookEntryStream::new(self.cache.clone())))
    }

    async fn search(&self, search: &str) -> Result<Vec<Arc<AddressBookEntry>>> {
        let matches = self
            .cache
            .read()
            .unwrap()
            .address_book
            .iter()
            .filter_map(|entry| if entry.alias.contains(search) { Some(Arc::new(entry.clone())) } else { None })
            .collect();

        Ok(matches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn transaction_history_encryption_request_is_rejected_on_open_and_import() -> Result<()> {
        futures::executor::block_on(async {
            let dir = tempfile::tempdir()?;
            let store = LocalStore::at_folder(dir.path().to_str().unwrap());
            let secret = Secret::from("test-secret");
            let kind = EncryptionKind::XChaCha20Poly1305;
            let payload = Payload { encrypt_transactions: Some(kind), ..Payload::default() };
            let wallet = WalletStorage::try_new(Some("protected".to_string()), None, &secret, kind, payload, vec![])?;
            let bytes = borsh::to_vec(&wallet)?;
            let path = dir.path().join("protected.wallet");

            assert!(matches!(store.wallet_import(&secret, &bytes).await, Err(Error::TransactionHistoryEncryptionUnsupported)));
            assert!(!path.exists(), "a refused import must not write a wallet");

            std::fs::write(&path, &bytes)?;
            assert!(matches!(
                store.open(&secret, OpenArgs::new(Some("protected".to_string()))).await,
                Err(Error::TransactionHistoryEncryptionUnsupported)
            ));
            assert!(matches!(store.as_transaction_record_store(), Err(Error::WalletNotOpen)));
            assert_eq!(std::fs::read(path)?, bytes);
            Ok(())
        })
    }

    #[test]
    fn invalid_calls_return_errors_instead_of_panicking() -> Result<()> {
        futures::executor::block_on(async {
            let store = LocalStore::try_new(true)?;
            let wallet_secret = Secret::from("test");

            let err = store.flush(&wallet_secret).await.expect_err("must fail when not in batch mode");
            assert!(err.to_string().contains("batch"));

            let err = store.close().await.expect_err("must fail when wallet is not open");
            assert!(matches!(err, Error::WalletNotOpen));

            Ok(())
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn resident_transaction_history_stays_in_session() -> Result<()> {
        futures::executor::block_on(async {
            let dir = tempfile::tempdir()?;
            let store = LocalStore::try_new(true)?;
            *store.location.lock().unwrap() = Some(Arc::new(Location::new(dir.path().to_str().unwrap())));
            let secret = Secret::from("test");
            let args = || CreateArgs::new(None, None, EncryptionKind::XChaCha20Poly1305, None, false);

            store.create(&secret, args()).await?;
            assert_eq!(Interface::location(&store)?, StorageDescriptor::Resident);
            let binding = Binding::Account(AccountId([1; 32].into()));
            let network = NetworkId::new(NetworkType::Devnet);
            let record = TransactionRecord {
                id: [2; 32].into(),
                unixtime_msec: Some(10),
                value: 1,
                binding: binding.clone(),
                block_daa_score: 2,
                network_id: network,
                transaction_data: TransactionData::Incoming { utxo_entries: vec![], aggregate_input_value: 1 },
                note: None,
                metadata: None,
            };
            let history = store.as_transaction_record_store()?;
            history.store(&[&record]).await?;
            history.store_transaction_note(&binding, &network, record.id, Some("private note".into())).await?;
            history.store_transaction_metadata(&binding, &network, record.id, Some("private metadata".into())).await?;
            let page = history.load_range(&binding, &network, Some(vec![TransactionKind::Incoming]), 0..1).await?;
            assert_eq!(page.total, 1);
            assert_eq!(page.transactions[0].note.as_deref(), Some("private note"));
            assert_eq!(page.transactions[0].metadata.as_deref(), Some("private metadata"));
            let other_network = NetworkId::new(NetworkType::Simnet);
            assert!(matches!(history.load_single(&binding, &other_network, &record.id).await, Err(Error::NoRecordsFound)));
            let other_binding = Binding::Account(AccountId([3; 32].into()));
            assert!(matches!(history.load_single(&other_binding, &network, &record.id).await, Err(Error::NoRecordsFound)));

            drop(history);
            store.close().await?;
            assert!(dir.path().read_dir()?.next().is_none(), "resident history must create no files or directories");

            store.create(&secret, args()).await?;
            let history = store.as_transaction_record_store()?;
            assert!(matches!(history.load_single(&binding, &network, &record.id).await, Err(Error::NoRecordsFound)));
            assert_eq!(history.load_range(&binding, &network, None, 0..1).await?.total, 0);
            store.close().await?;
            Ok(())
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn rename_moves_aux_data_root_dir() -> Result<()> {
        use std::path::Path;
        use tempfile::tempdir;

        futures::executor::block_on(async {
            let temp = tempdir().expect("tempdir");
            let folder = temp.path().to_string_lossy().to_string();
            let wallet_secret = Secret::from("test-secret");

            let args =
                CreateArgs::new(Some("test".to_string()), Some("old".to_string()), EncryptionKind::XChaCha20Poly1305, None, true);
            let inner = LocalStoreInner::try_create(&wallet_secret, &folder, args, false).await?;
            inner.store(&wallet_secret).await?;

            let old_wallet = Path::new(&folder).join("old.wallet");
            assert!(old_wallet.exists(), "wallet file must exist before rename");

            // Simulate cached auxiliary data (stealth keys, delegations, etc.).
            let old_data_root = Path::new(&folder).join("old");
            std::fs::create_dir_all(&old_data_root).expect("create old data root");
            std::fs::write(old_data_root.join("dummy"), b"1").expect("write dummy");

            inner.rename("new").await?;

            let new_wallet = Path::new(&folder).join("new.wallet");
            assert!(new_wallet.exists(), "wallet file must be renamed");
            assert!(!old_wallet.exists(), "old wallet file must be gone");

            let new_data_root = Path::new(&folder).join("new");
            assert!(new_data_root.exists(), "data root dir must be renamed");
            assert!(!old_data_root.exists(), "old data root dir must be gone");
            assert!(new_data_root.join("dummy").exists(), "data root contents must be preserved");

            Ok(())
        })
    }

    /// Native durable writer (P1-04 W1). Disposable profiles in temporary directories only.
    #[cfg(not(target_arch = "wasm32"))]
    mod durability {
        use super::*;
        use crate::storage::local::wallet::durable::{Stage, hook};
        use crate::storage::payment_keys;
        use kaspa_consensus_core::config::params::PqProfile;
        use std::path::{Path, PathBuf};
        use std::time::{Duration, Instant};

        const NAME: &str = "w";
        const CHILD: &str = "storage::local::interface::tests::durability::child";

        fn pw(s: &str) -> Secret {
            Secret::from(s)
        }

        fn key(n: u8) -> PrvKeyData {
            let sk = secp256k1::SecretKey::from_slice(&[n; 32]).unwrap();
            PrvKeyData::try_new_from_secret_key(sk, None, EncryptionKind::XChaCha20Poly1305).unwrap()
        }

        fn store_at(folder: &Path) -> LocalStore {
            let store = LocalStore::try_new(false).unwrap();
            *store.location.lock().unwrap() = Some(Arc::new(Location::new(folder.to_str().unwrap())));
            store
        }

        fn wallet_path(folder: &Path) -> PathBuf {
            folder.join(format!("{NAME}.wallet"))
        }

        /// Enumerates the actual random temporary files for this wallet; temp_path() intentionally returns a new name.
        fn temp_paths(wallet: &Path) -> Vec<PathBuf> {
            let parent = wallet.parent().unwrap_or(Path::new("."));
            let prefix = format!("{}.", wallet.file_name().unwrap().to_string_lossy());
            let mut paths = std::fs::read_dir(parent)
                .unwrap()
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| {
                    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                        return false;
                    };
                    name.starts_with(&prefix) && name.ends_with(".tmp")
                })
                .collect::<Vec<_>>();
            paths.sort();
            paths
        }

        async fn add_key(store: &LocalStore, secret: &Secret, n: u8) -> Result<()> {
            PrvKeyDataStore::store(&*store.inner()?, secret, key(n)).await
        }

        /// Record A: one key, durably committed. Returns the open store.
        async fn create_a(folder: &Path) -> Result<LocalStore> {
            let store = store_at(folder);
            let args = CreateArgs::new(Some("A".into()), Some(NAME.into()), EncryptionKind::XChaCha20Poly1305, None, false);
            store.create(&pw("a"), args).await?;
            add_key(&store, &pw("a"), 1).await?;
            store.commit(&pw("a")).await?;
            Ok(store)
        }

        async fn open(folder: &Path, secret: &Secret) -> Result<LocalStore> {
            let store = store_at(folder);
            store.open(secret, OpenArgs::new(Some(NAME.into()))).await?;
            Ok(store)
        }

        /// The key ids in the file on disk, read without taking the profile lock.
        async fn disk_keys(folder: &Path, secret: &Secret) -> Result<Vec<PrvKeyDataId>> {
            let storage = Storage::try_new_with_folder(folder.to_str().unwrap(), &format!("{NAME}.wallet"))?;
            let wallet = WalletStorage::try_load(&storage).await?;
            let mut ids = wallet.payload(secret)?.0.prv_key_data.iter().map(|k| k.id).collect::<Vec<_>>();
            ids.sort();
            Ok(ids)
        }

        fn ids(ns: &[u8]) -> Vec<PrvKeyDataId> {
            let mut ids = ns.iter().map(|n| key(*n).id).collect::<Vec<_>>();
            ids.sort();
            ids
        }

        #[test]
        fn failure_before_replacement_keeps_a_and_retry_writes_b() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1]));

                add_key(&store, &pw("a"), 2).await?;
                hook::fail_at(Some(Stage::TempSynced));
                let err = store.commit(&pw("a")).await.expect_err("injected failure");
                assert!(!matches!(err, Error::WalletStorageUncertain(_)), "the old file was never touched: {err}");
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1]), "A survives");
                assert!(temp_paths(&wallet_path(dir.path())).is_empty(), "the failed write removes its owned temporary file");
                assert!(store.inner()?.is_modified(), "B is not acknowledged");

                store.commit(&pw("a")).await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2]));
                assert!(!store.inner()?.is_modified());
                store.close().await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2]), "an acknowledged B reopens as B");
                Ok(())
            })
        }

        #[test]
        fn lost_acknowledgement_after_replacement_is_uncertain_until_reopen() -> Result<()> {
            futures::executor::block_on(async {
                for stage in [Stage::Renamed, Stage::DirSynced] {
                    let dir = tempfile::tempdir().unwrap();
                    let store = create_a(dir.path()).await?;
                    add_key(&store, &pw("a"), 2).await?;
                    hook::fail_at(Some(stage));
                    let err = store.commit(&pw("a")).await.expect_err("injected failure");
                    assert!(matches!(err, Error::WalletStorageUncertain(_)), "{stage:?}: {err}");

                    // no further writes on the uncertain session
                    add_key(&store, &pw("a"), 3).await?;
                    let err = store.commit(&pw("a")).await.expect_err("refused");
                    assert!(matches!(err, Error::WalletStorageUncertain(_)), "{stage:?}: {err}");
                    assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2]), "{stage:?}: key 3 was not written");

                    // reconcile: close and reopen reads what is actually on disk
                    store.close().await?;
                    let store = open(dir.path(), &pw("a")).await?;
                    let mut cached = store.inner()?.cache.read().unwrap().prv_key_data_info.map.keys().cloned().collect::<Vec<_>>();
                    cached.sort();
                    assert_eq!(cached, ids(&[1, 2]), "{stage:?}");
                    add_key(&store, &pw("a"), 3).await?;
                    store.commit(&pw("a")).await?;
                    assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2, 3]));
                    store.close().await?;
                }
                Ok(())
            })
        }

        #[test]
        fn second_writer_in_process_is_refused() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let first = create_a(dir.path()).await?;
                let err = open(dir.path(), &pw("a")).await.err().expect("second open must fail");
                assert!(matches!(err, Error::WalletProfileInUse(_)), "{err}");
                let err = store_at(dir.path())
                    .create(&pw("a"), CreateArgs::new(None, Some(NAME.into()), EncryptionKind::XChaCha20Poly1305, None, true))
                    .await
                    .expect_err("overwrite while open must fail");
                assert!(matches!(err, Error::WalletProfileInUse(_)), "{err}");
                first.close().await?;
                open(dir.path(), &pw("a")).await?.close().await?;
                Ok(())
            })
        }

        #[test]
        fn stale_completion_after_close_and_reopen_is_rejected() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let stale = store.inner()?;
                store.open(&pw("a"), OpenArgs::new(Some(NAME.into()))).await?; // reopen ends the old session

                PrvKeyDataStore::store(&*stale, &pw("a"), key(9)).await?;
                let err = stale.store(&pw("a")).await.expect_err("stale session");
                assert!(matches!(err, Error::WalletNotOpen), "{err}");
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1]));

                add_key(&store, &pw("a"), 2).await?;
                store.commit(&pw("a")).await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2]));
                store.close().await?;
                Ok(())
            })
        }

        #[test]
        fn password_rotation_is_durable_before_memory_changes() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;

                // a failed rotation leaves the file and the session on the old password
                hook::fail_at(Some(Stage::TempSynced));
                store.change_secret(&pw("a"), &pw("b")).await.expect_err("injected failure");
                assert!(disk_keys(dir.path(), &pw("b")).await.is_err());
                add_key(&store, &pw("a"), 2).await?;
                store.commit(&pw("a")).await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2]));

                // after a rotation, a completion still holding the old password cannot write (the cache no longer
                // decrypts with it; the writer orders it after the rotation's write)
                store.change_secret(&pw("a"), &pw("b")).await?;
                assert!(store.commit(&pw("a")).await.is_err());
                assert!(disk_keys(dir.path(), &pw("a")).await.is_err(), "the file is not rewritten with the old password");
                assert_eq!(disk_keys(dir.path(), &pw("b")).await?, ids(&[1, 2]));
                store.close().await?;
                Ok(())
            })
        }

        #[test]
        fn password_rotation_rekeys_sidecars_and_the_open_session() -> Result<()> {
            use kaspa_consensus_core::tx::TransactionOutpoint;
            use kaspa_hashes::Hash;

            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let root = Interface::location(&store)?.data_root().unwrap();
                let account_id = AccountId(Hash::from_bytes([1; 32]));
                let active = NetworkId::with_suffix(NetworkType::Testnet, 11);
                let inactive = NetworkId::new(NetworkType::Simnet);
                let keys = EphemeralKeyStore::new(account_id);
                let outpoint = TransactionOutpoint::new(Hash::from_bytes([2; 32]), 0);
                let data = EphemeralKeyData::new([3; 32], [4; 32], [5; 33]);
                keys.store(outpoint, data.clone(), 10, None, None).await?;
                keys.save_to_storage(&root, inactive, &pw("a")).await?;
                let delegations = DelegationStore::new();
                delegations.save_to_storage(&root, active, &pw("a")).await?;

                let inner = store.inner()?;
                let cached = inner.cache_sidecar_secret(&pw("a"));

                // A sidecar that cannot be authenticated prevents any rotation from being committed.
                delegations.save_to_storage(&root, active, &pw("unrelated")).await?;
                assert!(store.change_secret(&pw("a"), &pw("b")).await.is_err());
                assert_eq!(cached.lock().unwrap().as_ref(), b"a");
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1]));
                let loaded = EphemeralKeyStore::new(account_id);
                assert_eq!(loaded.load_from_storage(&root, inactive, &pw("a")).await?, 1);
                delegations.save_to_storage(&root, active, &pw("a")).await?;

                store.change_secret(&pw("a"), &pw("b")).await?;
                assert!(inner.authenticate_sidecar_secret(&pw("a")).is_err());
                assert!(loaded.load_from_storage(&root, inactive, &pw("a")).await.is_err());
                assert_eq!(loaded.load_from_storage(&root, inactive, &pw("b")).await?, 1);
                assert_eq!(loaded.get(&outpoint).await.unwrap().spending_secret, data.spending_secret);
                assert!(delegations.load_from_storage(&root, active, &pw("a")).await.is_err());
                delegations.load_from_storage(&root, active, &pw("b")).await?;

                // An account that stayed unlocked saves with the replacement secret.
                let next = TransactionOutpoint::new(Hash::from_bytes([6; 32]), 0);
                keys.store(next, data, 11, None, None).await?;
                let current = cached.lock().unwrap().clone();
                keys.save_to_storage(&root, inactive, &current).await?;
                assert!(loaded.load_from_storage(&root, inactive, &pw("a")).await.is_err());
                assert_eq!(loaded.load_from_storage(&root, inactive, &pw("b")).await?, 2);
                store.close().await?;
                Ok(())
            })
        }

        #[test]
        fn password_rotation_recovers_on_either_side_of_main_commit() -> Result<()> {
            futures::executor::block_on(async {
                for main_committed in [false, true] {
                    let dir = tempfile::tempdir().unwrap();
                    let store = create_a(dir.path()).await?;
                    let root = Interface::location(&store)?.data_root().unwrap();
                    let storage = Storage::try_new_with_folder(dir.path().to_str().unwrap(), &format!("{NAME}.wallet"))?;
                    let network = NetworkId::new(NetworkType::Simnet);
                    let delegations = DelegationStore::new();
                    delegations.save_to_storage(&root, network, &pw("a")).await?;
                    let inner = store.inner()?;
                    let wallet = {
                        let mut cache = inner.cache.write().unwrap();
                        LocalStoreInner::rekey(&mut cache, &pw("a"), &pw("b"))?;
                        cache.to_wallet(None, &pw("b"))?
                    };
                    let mut rotation = Rotation::prepare(&storage, &pw("a"), &pw("b")).await?.unwrap();
                    rotation.stage(&storage, &wallet).await?;
                    if main_committed {
                        wallet.try_store(&storage).await?;
                    }
                    store.close().await?;

                    let (current, retired) = if main_committed { (pw("b"), pw("a")) } else { (pw("a"), pw("b")) };
                    let reopened = open(dir.path(), &current).await?;
                    delegations.load_from_storage(&root, network, &current).await?;
                    assert!(delegations.load_from_storage(&root, network, &retired).await.is_err());
                    assert!(!dir.path().join(format!("{NAME}.wallet.sidecar-rotation")).exists());
                    reopened.close().await?;
                }
                Ok(())
            })
        }

        #[test]
        fn failed_open_keeps_the_open_session() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                // the same profile with a wrong password, and a missing profile
                assert!(store.open(&pw("wrong"), OpenArgs::new(Some(NAME.into()))).await.is_err());
                assert!(store.open(&pw("a"), OpenArgs::new(Some("missing".into()))).await.is_err());
                assert!(store.is_open());
                add_key(&store, &pw("a"), 2).await?;
                store.commit(&pw("a")).await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2]));
                // the lock is still held, by the session that stayed open
                assert!(matches!(open(dir.path(), &pw("a")).await.err(), Some(Error::WalletProfileInUse(_))));
                store.close().await?;
                Ok(())
            })
        }

        #[cfg(unix)]
        #[test]
        fn wallet_file_is_private() -> Result<()> {
            use std::os::unix::fs::PermissionsExt;
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                create_a(dir.path()).await?.close().await?;
                assert_eq!(std::fs::metadata(wallet_path(dir.path()))?.permissions().mode() & 0o777, 0o600);
                Ok(())
            })
        }

        #[test]
        fn batch_commit_is_deferred_until_flush_and_reset_on_close() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;

                store.batch().await?;
                add_key(&store, &pw("a"), 2).await?;
                store.commit(&pw("a")).await?; // deferred: not an acknowledgement
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1]));
                assert!(store.close().await.is_err(), "unwritten changes cannot be closed away");
                store.flush(&pw("a")).await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2]));

                // a batch abandoned without flush does not outlive the session
                store.batch().await?;
                store.close().await?;
                store.open(&pw("a"), OpenArgs::new(Some(NAME.into()))).await?;
                add_key(&store, &pw("a"), 3).await?;
                store.commit(&pw("a")).await?;
                assert_eq!(disk_keys(dir.path(), &pw("a")).await?, ids(&[1, 2, 3]));
                store.close().await?;
                Ok(())
            })
        }

        /// The public H2 fixture handed to Mining (wallet/e2e/h2): its backup restores through the ordinary import, holds
        /// the covered batch it names, and the payout address is a key of that batch (retired by the restore, so it
        /// stays owned and watched for rewards).
        #[test]
        fn h2_payout_fixture_restores_its_payout_key() -> Result<()> {
            let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../../e2e/h2/wallet_h2_payout.json")).unwrap();
            let artifact = include_bytes!("../../../../e2e/h2/wallet_h2_payout.backup");
            let sha: [u8; 32] = sha2::Digest::finalize(<sha2::Sha256 as sha2::Digest>::new_with_prefix(artifact)).into();
            assert_eq!(sha.as_slice().to_hex(), fixture["backup"]["sha256"].as_str().unwrap());
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = store_at(dir.path());
                let secret = pw(fixture["backup"]["password"].as_str().unwrap());
                let descriptor = store.wallet_import(&secret, artifact).await?;
                store.open(&secret, OpenArgs::new(Some(descriptor.filename))).await?;
                let inventory = store.payment_keys(&secret).await?;
                let batch = inventory.batch(0)?;
                assert_eq!(batch.digest().as_slice().to_hex(), fixture["batch"]["digest"].as_str().unwrap());
                assert_eq!(batch.coverage().map(|c| c.artifact_sha256), None, "the artifact predates its own verification");
                let payout = Address::try_from(fixture["payout_address"].as_str().unwrap())?;
                let key = inventory.keys().iter().find(|k| k.commitment.as_slice() == payout.payload.as_slice()).expect("payout key");
                assert_eq!((key.role, key.batch, key.state().clone()), (KeyRole::Payout, 0, KeyState::Retired));
                key.reconstruct(&batch.chain)?;
                assert_eq!(inventory.keys().len(), 9);
                store.close().await?;
                Ok(())
            })
        }

        /// A backup bound to another chain is refused by the ordinary import (the `pq restore` path) and leaves no
        /// profile behind; the same backup bound to the wallet's PQ profile imports. The H2 fixture is re-bound to a
        /// chain ID one bit away from the profile's, with batch digests recomputed so the chain binding is the only
        /// difference. That chain ID is a test value standing for "any other network", not a network definition.
        #[test]
        fn a_backup_bound_to_another_chain_is_refused_by_import() -> Result<()> {
            let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../../e2e/h2/wallet_h2_payout.json")).unwrap();
            let artifact = include_bytes!("../../../../e2e/h2/wallet_h2_payout.backup");
            let secret = pw(fixture["backup"]["password"].as_str().unwrap());
            let mut foreign = devnet();
            foreign[0] ^= 1;
            let mut wallet = WalletStorage::try_from_slice(artifact)?;
            let mut payload = wallet.payload(&secret)?;
            assert!(payload.payment_keys.batches.iter().all(|b| b.chain == devnet()), "the fixture is bound to the profile");
            let original = payload.payment_keys.clone();
            for batch in payload.payment_keys.batches.iter_mut() {
                batch.chain = foreign;
                batch.digest = original.batch_digest(batch.id, &foreign);
            }
            wallet.payload = payload.encrypt(&secret, wallet.encryption_kind)?;
            let rebound = borsh::to_vec(&wallet)?;
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = store_at(dir.path());
                let err = store.wallet_import(&secret, &rebound).await.expect_err("a backup of another chain must not import");
                assert!(err.to_string().contains("unsupported payment chain"), "{err}");
                let wallets = || {
                    std::fs::read_dir(dir.path())
                        .unwrap()
                        .filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "wallet"))
                        .count()
                };
                assert_eq!(wallets(), 0, "a refused import leaves no profile");
                let descriptor = store.wallet_import(&secret, artifact).await?;
                store.open(&secret, OpenArgs::new(Some(descriptor.filename))).await?;
                assert!(store.payment_keys(&secret).await?.batches.iter().all(|b| b.chain == devnet()));
                store.close().await?;
                assert_eq!(wallets(), 1);
                Ok(())
            })
        }

        /// Kills and reaps the child if a test fails before waiting for it.
        struct Child(std::process::Child);

        impl Drop for Child {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        // ~~~ H2: typed payment keys, verified backup coverage and allocation (P1-04 W2)

        fn devnet() -> [u8; 32] {
            payment_keys::pq_profile().pq_chain_id.unwrap()
        }

        /// The inventory in the file on disk, read without taking the profile lock.
        async fn disk_inventory(folder: &Path, secret: &Secret) -> Result<PaymentKeyInventory> {
            let storage = Storage::try_new_with_folder(folder.to_str().unwrap(), &format!("{NAME}.wallet"))?;
            Ok(WalletStorage::try_load(&storage).await?.payload(secret)?.unwrap().payment_keys.clone())
        }

        type Summary = (Vec<([u8; 32], KeyRole, u32, KeyState)>, Vec<(u32, [u8; 32], Option<payment_keys::Coverage>)>);

        /// Everything a round trip must preserve: each key's commitment, role, batch and state, each batch's coverage.
        fn summary(inv: &PaymentKeyInventory) -> Summary {
            (
                inv.keys.iter().map(|k| (k.commitment, k.role, k.batch, k.state.clone())).collect(),
                inv.batches.iter().map(|b| (b.id, b.digest, b.coverage.clone())).collect(),
            )
        }

        /// Exports, keeps the artifact in a separate directory, reads it back, verifies it and acknowledges custody.
        async fn back_up(store: &LocalStore, secret: &Secret, batch: u32) -> Result<Vec<u8>> {
            let artifact = store.wallet_export(secret, WalletExportOptions { include_transactions: false }).await?;
            let elsewhere = tempfile::tempdir().unwrap();
            std::fs::write(elsewhere.path().join("backup.wallet"), &artifact)?;
            let artifact = std::fs::read(elsewhere.path().join("backup.wallet"))?;
            let sha = store.verify_payment_key_backup(secret, batch, &artifact).await?;
            store.acknowledge_payment_key_custody(secret, batch, sha, "test: disposable copy in a separate directory").await?;
            Ok(artifact)
        }

        fn originals_digest(inventory: &PaymentKeyInventory) -> [u8; 32] {
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            for operation in inventory.operations() {
                hash.update(operation.id.as_bytes());
                hash.update(borsh::to_vec(&operation.transaction).unwrap());
            }
            hash.finalize().into()
        }

        /// Cross-check the actual CLI restore against the fixture, independently of its first transcript.
        /// Canonical ASCII rows: operation ID, txid, full hash and witness SHA-256, separated by one space,
        /// followed by LF; sort lexicographically by operation ID. The Borsh-original digest remains separate.
        fn cli_originals_digest(inventory: &PaymentKeyInventory) -> [u8; 32] {
            use sha2::{Digest, Sha256};
            let mut operations = inventory.operations().iter().collect::<Vec<_>>();
            operations.sort_unstable_by(|left, right| left.id.cmp(&right.id));
            let mut hash = Sha256::new();
            for operation in operations {
                let row = format!(
                    "{} {} {} {}\n",
                    operation.id,
                    operation.txid().expect("capacity fixture retains its signed transaction"),
                    operation.full_hash().expect("capacity fixture retains its full transaction hash"),
                    operation.witness_sha256().expect("capacity fixture retains its witnesses").as_slice().to_hex()
                );
                hash.update(row.as_bytes());
            }
            hash.finalize().into()
        }

        /// Optional artifact for capacity.sh. The password and every seed are public test material. Only the normal
        /// CLI spends actual mined funds; all retained originals here are explicitly synthetic and Cancelled.
        async fn emit_capacity_fixture(
            store: &LocalStore,
            secret: &Secret,
            covering_artifact: &[u8],
            profile: PqProfile,
            subdir: &str,
        ) -> Result<()> {
            use std::io::Write;
            let Some(folder) = std::env::var_os("QASPA_CAPACITY_FIXTURE_DIR") else { return Ok(()) };
            let mut folder = PathBuf::from(folder);
            if profile == PqProfile::Testnet3 {
                folder.push(profile.name());
            }
            folder.push(subdir);
            std::fs::create_dir_all(&folder)?;
            super::super::super::wallet::durable::publish_new(&folder.join("coverage.wallet"), |file| {
                Ok(file.write_all(covering_artifact)?)
            })?;
            let sha = store.verify_payment_key_backup(secret, 0, covering_artifact).await?;
            store
                .acknowledge_payment_key_custody(secret, 0, sha, "disposable fixture: coverage.wallet in a separate test directory")
                .await?;
            let payout = store.reserve_payment_key(secret, KeyRole::Payout, "payout").await?;
            let receive = store.reserve_payment_key(secret, KeyRole::Receive, "receive:legacy").await?;
            let artifact = store.wallet_export(secret, WalletExportOptions { include_transactions: false }).await?;
            super::super::super::wallet::durable::publish_new(&folder.join("capacity.wallet"), |file| Ok(file.write_all(&artifact)?))?;
            let inventory = store.payment_keys(secret).await?;
            let keys = inventory
                .keys()
                .iter()
                .map(|key| {
                    let state = match key.state() {
                        KeyState::Fresh => "fresh".to_string(),
                        KeyState::Retired => "retired".to_string(),
                        KeyState::Allocated(operation) => format!("allocated to {operation}"),
                    };
                    Ok(serde_json::json!([
                        key.address(&inventory.batch(key.batch)?.chain)?.to_string(),
                        format!("{:?}", key.role),
                        key.batch,
                        state
                    ]))
                })
                .collect::<Result<Vec<_>>>()?;
            let batches = inventory
                .batches()
                .iter()
                .map(|batch| serde_json::json!([batch.id, batch.digest().as_slice().to_hex()]))
                .collect::<Vec<_>>();
            let manifest = serde_json::json!({
                "profile": profile.params().network_name(),
                "cli_keys_projection": { "keys": keys, "batches": batches },
                "synthetic_cancelled_records": inventory.operations().len(),
                "key_count": inventory.keys().len(),
                "next_batch": inventory.batches().iter().map(|batch| batch.id + 1).max().unwrap_or(0),
                "password": "a",
                "payout": payout.to_string(),
                "old_receive": receive.to_string(),
                "originals_sha256": originals_digest(&inventory).as_slice().to_hex(),
                "cli_originals_sha256": cli_originals_digest(&inventory).as_slice().to_hex(),
                "format": WalletStorage::format(),
                "scope": "public disposable keys; synthetic cancelled history; real mined payments required separately"
            });
            let bytes = serde_json::to_vec_pretty(&manifest)?;
            super::super::super::wallet::durable::publish_new(&folder.join("capacity.json"), |file| Ok(file.write_all(&bytes)?))?;
            Ok(())
        }

        /// Measures the ordinary encrypted outer file, durable writer, reopening, export and import. The retained
        /// originals are synthetic; the separate CLI scenario must prove continuation with actual mined funds.
        /// These fixture budgets are not universal import limits or a production hardware/latency promise.
        #[test]
        fn h2_native_capacity_snapshot_measurements() -> Result<()> {
            futures::executor::block_on(async {
                let pilot = [(5, 1024), (1024, 1024), (1024, 2048), (2048, 1024), (2048, 2048)];
                let candidate = [(5, 2048), (1024, 1024), (2048, 2048)];
                for (profile, (keys, payments)) in pilot
                    .into_iter()
                    .map(|shape| (PqProfile::Devnet1, shape))
                    .chain(candidate.into_iter().map(|shape| (PqProfile::Testnet3, shape)))
                {
                    let dir = tempfile::tempdir().unwrap();
                    let store = create_a(dir.path()).await?;
                    let secret = pw("a");
                    let inventory = payment_keys::capacity_fixture_for_profile(profile, keys, payments);
                    let witness = &inventory.operations()[0].transaction.as_ref().unwrap().inputs;
                    let dimensions = (witness.len(), witness[0].signature_script.len());
                    assert_eq!(dimensions, if profile == PqProfile::Testnet3 { (3, 7226) } else { (6, 3739) });
                    let expected_keys = summary(&inventory);
                    let originals = originals_digest(&inventory);
                    let start = Instant::now();
                    store
                        .inner()?
                        .update_payment_keys(&secret, |current| {
                            *current = inventory;
                            Ok(())
                        })
                        .await?;
                    let populate_ms = start.elapsed().as_millis();
                    let file_bytes = std::fs::metadata(wallet_path(dir.path()))?.len();
                    assert!(file_bytes < 64 * 1024 * 1024, "encrypted fixture {keys}/{payments}: {file_bytes} bytes");
                    let start = Instant::now();
                    store
                        .inner()?
                        .update_payment_keys(&secret, |current| {
                            current.operations.last_mut().unwrap().attempts += 1;
                            Ok(())
                        })
                        .await?;
                    let update_ms = start.elapsed().as_millis();
                    assert!(temp_paths(&wallet_path(dir.path())).is_empty());
                    store.close().await?;
                    let start = Instant::now();
                    let store = open(dir.path(), &secret).await?;
                    let reopen_ms = start.elapsed().as_millis();
                    let reopened = store.payment_keys(&secret).await?;
                    assert_eq!(summary(&reopened), expected_keys);
                    assert_eq!(originals_digest(&reopened), originals);
                    drop(reopened);
                    let start = Instant::now();
                    let artifact = store.wallet_export(&secret, WalletExportOptions { include_transactions: false }).await?;
                    let export_ms = start.elapsed().as_millis();
                    assert!(artifact.len() < 64 * 1024 * 1024, "export fixture {keys}/{payments}: {} bytes", artifact.len());
                    let restore_dir = tempfile::tempdir().unwrap();
                    let restored = store_at(restore_dir.path());
                    let start = Instant::now();
                    let descriptor = restored.wallet_import(&secret, &artifact).await?;
                    restored.open(&secret, OpenArgs::new(Some(descriptor.filename))).await?;
                    let import_open_ms = start.elapsed().as_millis();
                    let recovered = restored.payment_keys(&secret).await?;
                    let mut expected_restored = expected_keys.clone();
                    for (_, _, _, state) in &mut expected_restored.0 {
                        if *state == KeyState::Fresh {
                            *state = KeyState::Retired;
                        }
                    }
                    assert_eq!(summary(&recovered), expected_restored);
                    assert_eq!(originals_digest(&recovered), originals);
                    assert!(recovered.keys().iter().all(|key| key.state == KeyState::Retired));
                    assert!(
                        recovered.operations().iter().all(|op| op.restored && op.state == payment_keys::OperationState::Cancelled)
                    );
                    assert_eq!(recovered.capacity().remaining_payments(), payment_keys::MAX_OPERATIONS.saturating_sub(payments));
                    drop(recovered);
                    restored.close().await?;
                    let peak_rss_kib = std::fs::read_to_string("/proc/self/status").ok().and_then(|status| {
                        status
                            .lines()
                            .find(|line| line.starts_with("VmHWM:"))
                            .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
                    });
                    println!(
                        "{} {}",
                        if profile == PqProfile::Testnet3 { "WALLET_87_CAPACITY_MEASUREMENT" } else { "WALLET_CAPACITY_MEASUREMENT" },
                        serde_json::json!({
                            "profile": profile.name(), "input_count": dimensions.0, "witness_bytes_per_input": dimensions.1,
                            "keys": keys, "synthetic_cancelled_records": payments, "full_wallet_bytes": file_bytes,
                            "export_bytes": artifact.len(), "replacement_two_file_bytes": file_bytes * 2,
                            "populate_ms": populate_ms, "update_ms": update_ms, "reopen_ms": reopen_ms,
                            "export_ms": export_ms, "import_open_ms": import_open_ms,
                            "process_peak_rss_kib": peak_rss_kib, "format": WalletStorage::format()
                        })
                    );
                    let subdir = match (profile, keys, payments) {
                        (PqProfile::Devnet1, 5, 1024) => Some(""),
                        (PqProfile::Testnet3, 5, 2048) => Some("full-cap"),
                        (_, 1024, 1024) => Some("retained-cap"),
                        _ => None,
                    };
                    if let Some(subdir) = subdir {
                        emit_capacity_fixture(&store, &secret, &artifact, profile, subdir).await?;
                    }
                    store.close().await?;
                }
                Ok(())
            })
        }

        /// Root wallet plan A7: the full candidate range (2,048 root-derived keys, words-only recovery) through the real
        /// encrypted store. Prints WALLET_ROOT_MEASUREMENT for the Wallet Stage B evidence; release builds measure, the
        /// assertions only bound the file and check the round trips. Public disposable test root.
        #[test]
        fn root_full_range_resources() -> Result<()> {
            use kaspa_wallet_keys::pq_payment_derivation::{PQ_ROOT_SLOT_COUNT, PqRoot};
            use std::time::Instant;
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let secret = pw("a");
                let words = PqRoot::from_entropy(&[0x5a; 32]).unwrap().words().unwrap();
                let start = Instant::now();
                let retained = store.inner()?.update_payment_keys(&secret, |inv| inv.restore_root(&words, &devnet())).await?;
                let restore_ms = start.elapsed().as_millis();
                assert_eq!(retained, PQ_ROOT_SLOT_COUNT as usize);
                let file_bytes = std::fs::metadata(wallet_path(dir.path()))?.len();
                assert!(file_bytes < 64 * 1024 * 1024, "encrypted full-range root wallet: {file_bytes} bytes");
                let start = Instant::now();
                store.inner()?.update_payment_keys(&secret, |inv| inv.confirm_root(&words, "measurement", 1)).await?;
                let update_ms = start.elapsed().as_millis();
                store.close().await?;
                let start = Instant::now();
                let store = open(dir.path(), &secret).await?;
                let reopen_ms = start.elapsed().as_millis();
                let start = Instant::now();
                let addresses = store.payment_keys(&secret).await?.addresses()?.len();
                let addresses_ms = start.elapsed().as_millis();
                assert_eq!(addresses, PQ_ROOT_SLOT_COUNT as usize);
                let start = Instant::now();
                let artifact = store.wallet_export(&secret, WalletExportOptions { include_transactions: false }).await?;
                let export_ms = start.elapsed().as_millis();
                store.close().await?;
                let restore_dir = tempfile::tempdir().unwrap();
                let restored = store_at(restore_dir.path());
                let start = Instant::now();
                let descriptor = restored.wallet_import(&secret, &artifact).await?;
                restored.open(&secret, OpenArgs::new(Some(descriptor.filename))).await?;
                let import_open_ms = start.elapsed().as_millis();
                let recovered = restored.payment_keys(&secret).await?;
                assert_eq!(recovered.root().unwrap().slots().len(), PQ_ROOT_SLOT_COUNT as usize);
                assert!(recovered.root().unwrap().coverage().is_none(), "the copy is acknowledged anew");
                drop(recovered);
                restored.close().await?;
                let peak_rss_kib = std::fs::read_to_string("/proc/self/status").ok().and_then(|status| {
                    status
                        .lines()
                        .find(|line| line.starts_with("VmHWM:"))
                        .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
                });
                println!(
                    "WALLET_ROOT_MEASUREMENT {}",
                    serde_json::json!({
                        "root_slots": retained, "full_wallet_bytes": file_bytes, "export_bytes": artifact.len(),
                        "words_restore_ms": restore_ms, "update_ms": update_ms, "reopen_ms": reopen_ms,
                        "addresses_ms": addresses_ms, "export_ms": export_ms, "import_open_ms": import_open_ms,
                        "process_peak_rss_kib": peak_rss_kib, "build": if cfg!(debug_assertions) { "debug" } else { "release" },
                        "format": WalletStorage::format()
                    })
                );
                Ok(())
            })
        }

        #[test]
        fn unsupported_wallet_formats_leave_existing_file_unchanged() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let secret = pw("a");
                let original = std::fs::read(wallet_path(dir.path()))?;
                let mut future_outer = original.clone();
                future_outer[4..8].copy_from_slice(&(WalletStorage::STORAGE_VERSION + 1).to_le_bytes());
                let mut future_payload = WalletStorage::try_from_slice(&original)?;
                let mut bytes = borsh::to_vec(&future_payload.payload(&secret)?.unwrap())?;
                bytes[4..8].copy_from_slice(&(Payload::STORAGE_VERSION + 1).to_le_bytes());
                future_payload.payload =
                    Encrypted::new(EncryptionKind::XChaCha20Poly1305, crate::encryption::encrypt_xchacha20poly1305(&bytes, &secret)?);
                for artifact in [future_outer, borsh::to_vec(&future_payload)?] {
                    let importer = store_at(dir.path());
                    assert!(importer.wallet_import(&secret, &artifact).await.is_err());
                    assert_eq!(std::fs::read(wallet_path(dir.path()))?, original);
                }
                store.close().await?;
                Ok(())
            })
        }

        #[test]
        fn h2_last_payment_slot_is_atomic_and_failed_admission_keeps_retry_scope() -> Result<()> {
            for profile in [PqProfile::Devnet1, PqProfile::Testnet3] {
                h2_last_payment_slot_is_atomic_and_failed_admission_keeps_retry_scope_on(profile)?;
            }
            Ok(())
        }

        fn h2_last_payment_slot_is_atomic_and_failed_admission_keeps_retry_scope_on(profile: PqProfile) -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let secret = pw("a");
                store
                    .inner()?
                    .update_payment_keys(&secret, |inventory| {
                        *inventory = payment_keys::capacity_fixture_for_profile(profile, 5, payment_keys::MAX_OPERATIONS - 1);
                        Ok(())
                    })
                    .await?;
                let inner = store.inner()?;
                let admit = || {
                    inner.update_payment_keys(&secret, |inventory| {
                        let id = inventory.new_operation_id();
                        let to = Address::new(profile.prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &[0x55; 32]);
                        inventory.begin_sweep(&id, &profile.chain_id(), &to.to_string(), 10, 1)?;
                        Ok(id)
                    })
                };
                let (first, second) = futures::join!(admit(), admit());
                assert_eq!(usize::from(first.is_ok()) + usize::from(second.is_ok()), 1);
                let winner = first.or(second).unwrap();
                let before = std::fs::read(wallet_path(dir.path()))?;
                let inventory = store.payment_keys(&secret).await?;
                assert_eq!(inventory.operations().len(), payment_keys::MAX_OPERATIONS);
                assert_eq!(inventory.next_operation, payment_keys::MAX_OPERATIONS as u64);
                assert_eq!(inventory.operation(&winner)?.state, payment_keys::OperationState::Preparing);
                let before_keys = summary(&inventory);
                let error = admit().await.unwrap_err();
                assert!(error.to_string().contains("retained payment records"), "{error}");
                assert_eq!(std::fs::read(wallet_path(dir.path()))?, before);
                let inventory = store.payment_keys(&secret).await?;
                assert_eq!(inventory.next_operation, payment_keys::MAX_OPERATIONS as u64);
                assert_eq!(summary(&inventory), before_keys);
                let artifact = store.wallet_export(&secret, WalletExportOptions { include_transactions: false }).await?;
                assert!(!artifact.is_empty(), "capacity does not block backup export");
                drop(inner);
                store.close().await?;
                Ok(())
            })
        }

        #[cfg_attr(
            not(all(target_os = "linux", target_arch = "x86_64")),
            ignore = "Core's PaymentKey::generate supports Linux x86_64 only"
        )]
        #[test]
        fn h2_generate_verify_cover_reserve_and_round_trip() -> Result<()> {
            for profile in [PqProfile::Devnet1, PqProfile::Testnet3] {
                h2_generate_verify_cover_reserve_and_round_trip_on(profile)?;
            }
            Ok(())
        }

        // A real hedged signature against a synthetic populated reward. Node acceptance is tested separately.
        async fn save_original_payment(
            store: &LocalStore,
            secret: &Secret,
            profile: PqProfile,
            payout: &payment_keys::PaymentKeyRecord,
            recipient: &Address,
        ) -> Result<Vec<u8>> {
            use crate::tx::{PqPaymentSigner, SignerT};
            use kaspa_consensus_core::{subnets::SUBNETWORK_ID_NATIVE, tx::*};
            use kaspa_txscript::pay_to_pq_commitment;
            let chain = profile.chain_id();
            let amount = 40_000_000;
            let fee = 100_000;
            let input = payment_keys::ReservedInput {
                transaction_id: [0x44; 32],
                index: 1,
                amount: 100_000_000,
                commitment: payout.commitment,
            };
            let change = store
                .inner()?
                .update_payment_keys(secret, |inventory| {
                    inventory.begin_operation("payment", &chain, &recipient.to_string(), amount, fee)
                })
                .await?;
            let change_amount = input.amount - amount - fee;
            let change_commitment: [u8; 32] = change.payload.as_slice().try_into().unwrap();
            let unsigned = SignableTransaction::with_entries(
                Transaction::new(
                    0,
                    vec![TransactionInput::new(
                        TransactionOutpoint::new(kaspa_hashes::Hash::from_bytes(input.transaction_id), input.index),
                        vec![],
                        0,
                        1,
                    )],
                    vec![
                        TransactionOutput::new(amount, pay_to_pq_commitment(recipient.payload.as_slice().try_into().unwrap())),
                        TransactionOutput::new(change_amount, pay_to_pq_commitment(&change_commitment)),
                    ],
                    0,
                    SUBNETWORK_ID_NATIVE,
                    0,
                    vec![0, 255, 7],
                ),
                vec![UtxoEntry::new(input.amount, pay_to_pq_commitment(&payout.commitment), 1, true)],
            );
            let signed = PqPaymentSigner::new(chain, vec![payout.reconstruct(&chain)?])?.try_sign(unsigned, &[])?.tx;
            assert_eq!(signed.inputs[0].signature_script.len(), profile.payment_suite().witness_len());
            let bytes = borsh::to_vec(&signed)?;
            store
                .inner()?
                .update_payment_keys(secret, |inventory| {
                    inventory.attach_signed("payment", vec![input], Some((change_commitment, change_amount)), fee, signed)
                })
                .await?;
            Ok(bytes)
        }

        fn h2_generate_verify_cover_reserve_and_round_trip_on(profile: PqProfile) -> Result<()> {
            futures::executor::block_on(async {
                use sha2::{Digest, Sha256};
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let a = pw("a");
                let batch = store
                    .generate_payment_key_batch(
                        &a,
                        profile.chain_id(),
                        vec![(KeyRole::Receive, 2), (KeyRole::Change, 2), (KeyRole::Payout, 1)],
                    )
                    .await?;

                // committed uncovered: on disk, nothing allocatable
                let disk = disk_inventory(dir.path(), &a).await?;
                let mut foreign = OpenArgs::new(Some(NAME.to_string()));
                foreign.payment_profile = Some(PqProfile::Testnet2);
                assert!(store.open(&a, foreign).await.is_err());
                assert_eq!(summary(&store.payment_keys(&a).await?), summary(&disk));
                assert_eq!(disk.keys.len(), 5);
                assert!(disk.keys.iter().all(|key| key.suite == profile.payment_suite().suite_byte()));
                assert!(disk.keys.iter().all(|k| k.state == KeyState::Fresh) && disk.batch(batch)?.coverage.is_none());
                disk.validate()?;
                assert!(matches!(
                    store.reserve_payment_key(&a, KeyRole::Payout, "mining-payout").await,
                    Err(Error::PaymentKeysExhausted(KeyRole::Payout))
                ));

                // damaged, truncated or wrong-password artifacts are rejected and change nothing
                let artifact = store.wallet_export(&a, WalletExportOptions { include_transactions: false }).await?;
                let mut tampered = artifact.clone();
                let at = tampered.len() - 40;
                tampered[at] ^= 1;
                assert!(store.verify_payment_key_backup(&a, batch, &tampered).await.is_err());
                assert!(store.verify_payment_key_backup(&a, batch, &artifact[..artifact.len() / 2]).await.is_err());
                assert!(store.verify_payment_key_backup(&pw("wrong"), batch, &artifact).await.is_err(), "wrong live password");
                assert!(disk_inventory(dir.path(), &a).await?.batch(batch)?.coverage.is_none());

                // verified, but not covered until custody is acknowledged
                let sha = store.verify_payment_key_backup(&a, batch, &artifact).await?;
                assert_eq!(sha, <[u8; 32]>::from(Sha256::digest(&artifact)));
                for role in [KeyRole::Receive, KeyRole::Change, KeyRole::Payout] {
                    assert!(
                        matches!(store.reserve_payment_key(&a, role, "uncovered").await, Err(Error::PaymentKeysExhausted(r)) if r == role)
                    );
                }
                store.acknowledge_payment_key_custody(&a, batch, sha, "test: disposable copy in a separate directory").await?;

                // the payout destination is durable before it is returned, and a retry gets the same one
                let payout = store.reserve_payment_key(&a, KeyRole::Payout, "mining-payout").await?;
                assert_eq!((payout.prefix, payout.version), (profile.prefix(), kaspa_addresses::Version::PubKeyMLDSAHash));
                let disk = disk_inventory(dir.path(), &a).await?;
                let held = disk.keys.iter().find(|k| k.state == KeyState::Allocated("mining-payout".into())).unwrap();
                assert_eq!(held.commitment.as_slice(), payout.payload.as_slice());
                assert_eq!(store.reserve_payment_key(&a, KeyRole::Payout, "mining-payout").await?, payout);
                assert!(store.reserve_payment_key(&a, KeyRole::Payout, "other").await.is_err(), "one payout key in the batch");

                // a later batch is not covered by the earlier artifact
                let second = store.generate_payment_key_batch(&a, profile.chain_id(), vec![(KeyRole::Receive, 1)]).await?;
                assert!(store.verify_payment_key_backup(&a, second, &artifact).await.is_err());
                let receive = store.reserve_payment_key(&a, KeyRole::Receive, "receive-1").await?; // from batch 0
                let original = save_original_payment(&store, &a, profile, held, &receive).await?;
                let saved = store.payment_keys(&a).await?.operation("payment")?.clone();
                let before = summary(&store.payment_keys(&a).await?);

                // reopen, password change, export and restore preserve keys, commitments, reservations and coverage
                store.close().await?;
                let store = open(dir.path(), &a).await?;
                assert_eq!(summary(&store.payment_keys(&a).await?), before);
                store.change_secret(&a, &pw("b")).await?;
                assert!(store.payment_keys(&a).await.is_err());
                store.close().await?;
                let store = open(dir.path(), &pw("b")).await?;
                assert_eq!(summary(&store.payment_keys(&pw("b")).await?), before);
                let rekeyed = store.payment_keys(&pw("b")).await?;
                assert_eq!(borsh::to_vec(rekeyed.operation("payment")?.transaction.as_ref().unwrap())?, original);
                // the old artifact still opens with the old password only
                assert!(LocalStoreInner::restore_in_isolation(dir.path(), &a, &artifact).await.is_ok());
                assert!(LocalStoreInner::restore_in_isolation(dir.path(), &pw("b"), &artifact).await.is_err());
                // so it cannot be verified as a backup of the wallet under its new password
                assert!(store.verify_payment_key_backup(&pw("b"), batch, &artifact).await.is_err());
                assert!(std::fs::read_dir(dir.path())?.all(|e| !e.unwrap().file_name().to_string_lossy().starts_with(".verify")));

                // an artifact copied in place of the wallet file (not imported) does not hand out its fresh keys either
                let copied = tempfile::tempdir().unwrap();
                std::fs::write(copied.path().join(format!("{NAME}.wallet")), &artifact)?;
                let copy = open(copied.path(), &a).await?;
                assert!(copy.payment_keys(&a).await?.keys().iter().all(|k| *k.state() != KeyState::Fresh));
                assert!(copy.reserve_payment_key(&a, KeyRole::Receive, "receive-2").await.is_err());
                copy.close().await?;

                let restored_dir = tempfile::tempdir().unwrap();
                let exported = store.wallet_export(&pw("b"), WalletExportOptions { include_transactions: false }).await?;
                store.close().await?;
                let restored = store_at(restored_dir.path());
                if profile == PqProfile::Testnet3 {
                    // Authenticated but incompatible copies must fail before publication.
                    for wrong_key in [true, false] {
                        let mut wallet = WalletStorage::try_from_slice(&exported)?;
                        let mut payload = wallet.payload(&pw("b"))?;
                        let inventory = &mut payload.payment_keys;
                        if wrong_key {
                            inventory.keys[0].suite = PqProfile::Testnet2.payment_suite().suite_byte();
                            inventory.batches[0].digest = inventory.batch_digest(batch, &profile.chain_id());
                        } else {
                            let tx = inventory.operations[0].transaction.as_mut().unwrap();
                            tx.inputs[0].signature_script.truncate(PqProfile::Testnet2.payment_suite().witness_len());
                        }
                        wallet.payload = payload.encrypt(&pw("b"), wallet.encryption_kind)?;
                        let incompatible = borsh::to_vec(&wallet)?;
                        let error = restored.wallet_import(&pw("b"), &incompatible).await.expect_err("refuse incompatible copy");
                        let reason = if wrong_key { "unsupported payment key material" } else { "noncanonical payment witness" };
                        assert!(error.to_string().contains(reason), "{error}");
                        assert!(restored.wallet_list().await?.is_empty());
                    }
                }
                let descriptor = restored.wallet_import(&pw("b"), &exported).await?;
                restored.open(&pw("b"), OpenArgs::new(Some(descriptor.filename))).await?;
                let inv = restored.payment_keys(&pw("b")).await?;
                let (keys, batches) = summary(&inv);
                assert_eq!(batches, before.1);
                for ((c, role, b, state), (c0, role0, b0, state0)) in keys.iter().zip(&before.0) {
                    assert_eq!((c, role, b), (c0, role0, b0));
                    // allocated keys keep their reservation; fresh ones are retired on restore
                    assert_eq!(state, &if *state0 == KeyState::Fresh { KeyState::Retired } else { state0.clone() });
                }
                assert_eq!(inv.operation("payment")?.full_hash(), saved.full_hash());
                assert_eq!(inv.operation("payment")?.witness_sha256(), saved.witness_sha256());
                let inner = restored.inner()?;
                let rejected = inner.update_payment_keys(&pw("b"), |keys| keys.mark_submitting("payment", false)).await;
                assert!(matches!(rejected, Err(Error::Custom(message)) if message.contains("explicitly as restored")));
                for allow_restored in [true, false] {
                    let retry = inner.update_payment_keys(&pw("b"), |keys| keys.mark_submitting("payment", allow_restored)).await?;
                    assert_eq!(borsh::to_vec(&retry)?, original);
                }
                drop(inner);
                assert_eq!(restored.reserve_payment_key(&pw("b"), KeyRole::Receive, "receive-1").await?, receive);
                assert!(restored.reserve_payment_key(&pw("b"), KeyRole::Receive, "receive-2").await.is_err());
                restored.close().await?;
                Ok(())
            })
        }

        #[cfg_attr(
            not(all(target_os = "linux", target_arch = "x86_64")),
            ignore = "Core's PaymentKey::generate supports Linux x86_64 only"
        )]
        #[test]
        fn h2_concurrent_last_key_reservation_commits_once() -> Result<()> {
            for profile in [PqProfile::Devnet1, PqProfile::Testnet3] {
                h2_concurrent_last_key_reservation_commits_once_on(profile)?;
            }
            Ok(())
        }

        fn h2_concurrent_last_key_reservation_commits_once_on(profile: PqProfile) -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let a = pw("a");
                let batch = store.generate_payment_key_batch(&a, profile.chain_id(), vec![(KeyRole::Receive, 1)]).await?;
                back_up(&store, &a, batch).await?;
                let (x, y) = futures::join!(
                    store.reserve_payment_key(&a, KeyRole::Receive, "x"),
                    store.reserve_payment_key(&a, KeyRole::Receive, "y")
                );
                assert!(x.is_ok() != y.is_ok(), "exactly one reservation commits");
                assert!(matches!(x.err().or(y.err()), Some(Error::PaymentKeysExhausted(KeyRole::Receive))));
                let disk = disk_inventory(dir.path(), &a).await?;
                assert_eq!(disk.keys.iter().filter(|k| matches!(k.state, KeyState::Allocated(_))).count(), 1);
                store.close().await?;
                Ok(())
            })
        }

        #[cfg_attr(
            not(all(target_os = "linux", target_arch = "x86_64")),
            ignore = "Core's PaymentKey::generate supports Linux x86_64 only"
        )]
        #[test]
        fn h2_lost_reservation_acknowledgement_recovers_the_same_key() -> Result<()> {
            for profile in [PqProfile::Devnet1, PqProfile::Testnet3] {
                h2_lost_reservation_acknowledgement_recovers_the_same_key_on(profile)?;
            }
            Ok(())
        }

        fn h2_lost_reservation_acknowledgement_recovers_the_same_key_on(profile: PqProfile) -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let a = pw("a");
                let batch = store.generate_payment_key_batch(&a, profile.chain_id(), vec![(KeyRole::Receive, 2)]).await?;
                back_up(&store, &a, batch).await?;

                // the reservation reached the disk but its acknowledgement was lost
                hook::fail_at(Some(Stage::Renamed));
                assert!(matches!(store.reserve_payment_key(&a, KeyRole::Receive, "op1").await, Err(Error::WalletStorageUncertain(_))));
                assert!(store.reserve_payment_key(&a, KeyRole::Receive, "op1").await.is_err(), "no exposure while uncertain");
                store.close().await?;
                let store = open(dir.path(), &a).await?;
                let op1 = store.reserve_payment_key(&a, KeyRole::Receive, "op1").await?;
                let disk = disk_inventory(dir.path(), &a).await?;
                let held = disk.keys.iter().find(|k| k.state == KeyState::Allocated("op1".into())).unwrap();
                assert_eq!(held.commitment.as_slice(), op1.payload.as_slice(), "the same intact reservation");

                // a reservation that never reached the disk is rolled back in memory too
                hook::fail_at(Some(Stage::TempSynced));
                assert!(store.reserve_payment_key(&a, KeyRole::Receive, "op2").await.is_err());
                assert!(!store.inner()?.is_modified());
                assert!(store.payment_keys(&a).await?.keys.iter().all(|k| k.state != KeyState::Allocated("op2".into())));
                let op2 = store.reserve_payment_key(&a, KeyRole::Receive, "op2").await?;
                assert_ne!(op1, op2, "another operation cannot take op1's key");
                assert!(store.reserve_payment_key(&a, KeyRole::Receive, "op3").await.is_err(), "exhausted");

                // a verification still holding the pre-rotation password cannot record coverage
                let artifact = store.wallet_export(&a, WalletExportOptions { include_transactions: false }).await?;
                store.change_secret(&a, &pw("b")).await?;
                assert!(store.verify_payment_key_backup(&a, batch, &artifact).await.is_err());
                store.close().await?;
                Ok(())
            })
        }

        fn spawn_child(env: &[(&str, &str)]) -> Child {
            let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
            cmd.args([CHILD, "--exact", "--nocapture", "--test-threads=1"]);
            for (k, v) in env {
                cmd.env(k, v);
            }
            cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            Child(cmd.spawn().unwrap())
        }

        fn wait_for(path: &Path) {
            let start = Instant::now();
            while !path.exists() {
                assert!(start.elapsed() < Duration::from_secs(60), "child did not reach {}", path.display());
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        /// Helper process for the tests below; does nothing unless they start it.
        #[test]
        fn child() -> Result<()> {
            let Ok(folder) = std::env::var("KASPA_WALLET_TEST_PROFILE") else { return Ok(()) };
            let folder = PathBuf::from(folder);
            futures::executor::block_on(async {
                let store = open(&folder, &pw("a")).await?;
                if std::env::var("KASPA_WALLET_TEST_HOLD").is_ok() {
                    std::fs::write(folder.join("held"), b"")?;
                    wait_for(&folder.join("release"));
                    return store.close().await;
                }
                add_key(&store, &pw("a"), 2).await?;
                store.commit(&pw("a")).await?; // aborts at KASPA_WALLET_TEST_ABORT_AT
                unreachable!("the write must abort the process");
            })
        }

        #[test]
        fn process_killed_at_each_write_boundary_reopens_consistently() -> Result<()> {
            futures::executor::block_on(async {
                for (stage, expect) in
                    [(Stage::TempSynced, ids(&[1])), (Stage::Renamed, ids(&[1, 2])), (Stage::DirSynced, ids(&[1, 2]))]
                {
                    let dir = tempfile::tempdir().unwrap();
                    create_a(dir.path()).await?.close().await?;
                    let folder = dir.path().to_str().unwrap();
                    let status =
                        spawn_child(&[("KASPA_WALLET_TEST_PROFILE", folder), ("KASPA_WALLET_TEST_ABORT_AT", &format!("{stage:?}"))])
                            .0
                            .wait()
                            .unwrap();
                    assert!(!status.success(), "{stage:?}: the child must die mid-write");
                    assert_eq!(disk_keys(dir.path(), &pw("a")).await?, expect, "{stage:?}");
                    let wallet = wallet_path(dir.path());
                    let orphaned = temp_paths(&wallet);
                    assert_eq!(orphaned.len(), if stage == Stage::TempSynced { 1 } else { 0 }, "{stage:?}");

                    // A fresh exclusive random path is used after the crash. A TempSynced orphan is harmless,
                    // remains untouched, and is not mistaken for the new write's temporary file.
                    let store = open(dir.path(), &pw("a")).await?;
                    add_key(&store, &pw("a"), 3).await?;
                    store.commit(&pw("a")).await?;
                    let mut want = expect.clone();
                    want.extend(ids(&[3]));
                    want.sort();
                    assert_eq!(disk_keys(dir.path(), &pw("a")).await?, want, "{stage:?}");
                    assert_eq!(temp_paths(&wallet), orphaned, "{stage:?}: recovery never overwrites the crashed writer's orphan");
                    store.close().await?;
                }
                Ok(())
            })
        }

        /// The in-memory cache re-encrypts the inventory on every update and the file is reopened from disk: chain
        /// records must survive both, not only a payload round trip.
        #[test]
        fn operation_chain_records_survive_updates_and_reopen() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let record = payment_keys::OperationChain { id: "s-1".into(), anchor: Some([1; 32]), accepting_block: Some([2; 32]) };
                let pushed = record.clone();
                store
                    .inner()?
                    .update_payment_keys(&pw("a"), |inv| {
                        inv.chain.push(pushed);
                        Ok(())
                    })
                    .await?;
                store.inner()?.update_payment_keys(&pw("a"), |_| Ok(())).await?;
                assert_eq!(store.inner()?.payment_keys(&pw("a"))?.operation_chain("s-1"), Some(&record));
                store.close().await?;
                let store = open(dir.path(), &pw("a")).await?;
                assert_eq!(store.inner()?.payment_keys(&pw("a"))?.operation_chain("s-1"), Some(&record));
                store.close().await?;
                Ok(())
            })
        }

        /// Root wallet plan A3.3–A3.6: the root lives in the one encrypted inventory and survives every real path;
        /// an export copy and an import are recovery-mode copies while the live root stays as it was.
        #[test]
        fn a_payment_root_survives_reopen_rekey_export_and_import() -> Result<()> {
            use crate::storage::payment_root::{PaymentRoot, RootMode};
            use kaspa_wallet_keys::pq_payment_derivation::{PQ_ROOT_DERIVATION_VERSION, PqRoot, PqRootContext};
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let context = PqRootContext::new(PQ_ROOT_DERIVATION_VERSION, devnet(), kaspa_mldsa::PAYMENT_SUITE).unwrap();
                let root = PqRoot::from_entropy(&[0x5a; 32]).unwrap(); // public disposable test root
                store
                    .inner()?
                    .update_payment_keys(&pw("a"), |inv| {
                        inv.set_root(PaymentRoot::new(&root, &context, RootMode::Normal))?;
                        inv.materialize_root_slots(&[(0, KeyRole::Receive), (1, KeyRole::Change), (3, KeyRole::Receive)])
                    })
                    .await?;
                let live = |inv: &PaymentKeyInventory| {
                    let r = inv.root().expect("the root is retained");
                    (r.mode(), r.next_slot(), r.slots().to_vec(), summary(inv))
                };
                let committed = live(&disk_inventory(dir.path(), &pw("a")).await?);
                assert_eq!((committed.0, committed.1, committed.2.len()), (RootMode::Normal, 4, 3));

                // an inconsistent root is never published: the update fails and the file keeps the committed root
                let err = store
                    .inner()?
                    .update_payment_keys(&pw("a"), |inv| {
                        inv.root.as_mut().unwrap().next_slot = 3;
                        Ok(())
                    })
                    .await
                    .expect_err("slot 3 is above a counter of 3");
                assert!(err.to_string().contains("issued range"), "{err}");
                assert_eq!(live(&disk_inventory(dir.path(), &pw("a")).await?), committed);

                store.close().await?;
                let store = open(dir.path(), &pw("a")).await?;
                assert_eq!(live(&store.inner()?.payment_keys(&pw("a"))?), committed, "an ordinary reopen is not a restore");
                store.change_secret(&pw("a"), &pw("b")).await?;
                store.close().await?;
                assert!(open(dir.path(), &pw("a")).await.is_err());
                let store = open(dir.path(), &pw("b")).await?;
                assert_eq!(live(&store.inner()?.payment_keys(&pw("b"))?), committed, "a new password keeps the root");

                let artifact = store.wallet_export(&pw("b"), WalletExportOptions { include_transactions: false }).await?;
                assert_eq!(live(&disk_inventory(dir.path(), &pw("b")).await?), committed, "export leaves the live root alone");
                store.close().await?;
                let other = tempfile::tempdir().unwrap();
                let imported = store_at(other.path());
                let descriptor = imported.wallet_import(&pw("b"), &artifact).await?;
                imported.open(&pw("b"), OpenArgs::new(Some(descriptor.filename))).await?;
                let restored = imported.payment_keys(&pw("b")).await?;
                let root = restored.root().expect("the copy keeps the root");
                // A5: the import retains the whole supported range; the known associations stay as they were
                assert_eq!(root.mode(), RootMode::Recovery);
                assert_eq!(root.slots().len(), kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_SLOT_COUNT as usize);
                assert!(committed.2.iter().all(|known| root.slots().contains(known)));
                assert!(restored.keys().iter().all(|k| k.state() == &KeyState::Retired));
                restored.validate()?;
                imported.close().await?;
                Ok(())
            })
        }

        /// Root wallet plan A4: a root created and confirmed through the durable writer derives a receive address that
        /// a reopen and a retry of the same operation return again; a pending root exposes none.
        #[test]
        fn a_confirmed_root_issues_durable_addresses_across_reopen() -> Result<()> {
            use kaspa_wallet_keys::pq_payment_derivation::PqRoot;
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let root = PqRoot::from_entropy(&[0x5a; 32]).unwrap(); // public disposable test root
                store.inner()?.update_payment_keys(&pw("a"), |inv| inv.create_root(&root, &devnet())).await?;
                let pending = store
                    .inner()?
                    .update_payment_keys(&pw("a"), |inv| inv.reserve(KeyRole::Receive, "receive:x").map(|k| k.commitment))
                    .await;
                assert!(pending.is_err(), "a pending root exposes no address");
                let words = root.words().unwrap();
                store.inner()?.update_payment_keys(&pw("a"), |inv| inv.confirm_root(&words, "test: disposable", 1)).await?;
                let first = store
                    .inner()?
                    .update_payment_keys(&pw("a"), |inv| inv.reserve(KeyRole::Receive, "receive:x").map(|k| k.commitment))
                    .await?;
                assert_eq!(
                    disk_inventory(dir.path(), &pw("a")).await?.find_key(&first).map(|k| k.state().clone()),
                    Some(KeyState::Allocated("receive:x".into())),
                    "durable before it is returned"
                );
                store.close().await?;
                let store = open(dir.path(), &pw("a")).await?;
                let again = store
                    .inner()?
                    .update_payment_keys(&pw("a"), |inv| inv.reserve(KeyRole::Receive, "receive:x").map(|k| k.commitment))
                    .await?;
                assert_eq!(again, first);
                let inventory = store.inner()?.payment_keys(&pw("a"))?;
                assert_eq!(inventory.root().unwrap().next_slot(), 4);
                inventory.validate()?;
                store.close().await?;
                Ok(())
            })
        }

        /// Review of #161: a root copy opened in place of the wallet file (never imported) still watches the whole
        /// range: the export carries it, and a recovery inventory loaded without it is completed on open.
        #[test]
        fn a_root_copy_opened_in_place_watches_the_whole_range() -> Result<()> {
            use kaspa_wallet_keys::pq_payment_derivation::{PQ_ROOT_SLOT_COUNT, PqRoot};
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let store = create_a(dir.path()).await?;
                let root = PqRoot::from_entropy(&[0x5a; 32]).unwrap(); // public disposable test root
                let words = root.words().unwrap();
                store.inner()?.update_payment_keys(&pw("a"), |inv| inv.create_root(&root, &devnet())).await?;
                store.inner()?.update_payment_keys(&pw("a"), |inv| inv.confirm_root(&words, "test", 1)).await?;
                for op in ["receive:a", "receive:b"] {
                    store.inner()?.update_payment_keys(&pw("a"), |inv| inv.reserve(KeyRole::Receive, op).map(|_| ())).await?;
                }
                let artifact = store.wallet_export(&pw("a"), WalletExportOptions { include_transactions: false }).await?;
                let exported = WalletStorage::try_from_slice(&artifact)?.payload(&pw("a"))?.unwrap().payment_keys.clone();
                assert_eq!(exported.root().unwrap().slots().len(), PQ_ROOT_SLOT_COUNT as usize, "the export carries the range");
                // an older copy without the range: the live wallet itself turned into a recovery copy with 2 slots
                store
                    .inner()?
                    .update_payment_keys(&pw("a"), |inv| {
                        inv.retire_fresh_keys();
                        Ok(())
                    })
                    .await?;
                assert_eq!(disk_inventory(dir.path(), &pw("a")).await?.root().unwrap().slots().len(), 2);
                store.close().await?;
                let reopened = open(dir.path(), &pw("a")).await?;
                let inventory = reopened.inner()?.payment_keys(&pw("a"))?;
                assert_eq!(inventory.root().unwrap().slots().len(), PQ_ROOT_SLOT_COUNT as usize, "completed on open");
                assert_eq!(inventory.addresses()?.len(), PQ_ROOT_SLOT_COUNT as usize);
                reopened.close().await?;
                // the exported file copied in place of a wallet, opened directly
                let elsewhere = tempfile::tempdir().unwrap();
                std::fs::write(wallet_path(elsewhere.path()), &artifact)?;
                let copied = open(elsewhere.path(), &pw("a")).await?;
                assert_eq!(copied.inner()?.payment_keys(&pw("a"))?.root().unwrap().slots().len(), PQ_ROOT_SLOT_COUNT as usize);
                copied.close().await?;
                Ok(())
            })
        }

        #[test]
        fn second_writer_process_is_refused_while_the_first_holds_the_profile() -> Result<()> {
            futures::executor::block_on(async {
                let dir = tempfile::tempdir().unwrap();
                create_a(dir.path()).await?.close().await?;
                let mut child =
                    spawn_child(&[("KASPA_WALLET_TEST_PROFILE", dir.path().to_str().unwrap()), ("KASPA_WALLET_TEST_HOLD", "1")]);
                wait_for(&dir.path().join("held"));
                let err = open(dir.path(), &pw("a")).await.err().expect("profile held by another process");
                assert!(matches!(err, Error::WalletProfileInUse(_)), "{err}");
                std::fs::write(dir.path().join("release"), b"")?;
                assert!(child.0.wait().unwrap().success());
                open(dir.path(), &pw("a")).await?.close().await?;
                Ok(())
            })
        }
    }
}
