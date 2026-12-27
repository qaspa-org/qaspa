#[cfg(feature = "devnet-prealloc")]
use super::utxo_set_override::{set_genesis_utxo_commitment_from_config, set_initial_utxo_set};
use super::{Consensus, ctl::Ctl};
use crate::{model::stores::U64Key, pipeline::ProcessingCounters};
use itertools::Itertools;
use kaspa_consensus_core::{api::ConsensusApi, config::Config, mining_rules::MiningRules};
use kaspa_consensus_notify::root::ConsensusNotificationRoot;
use kaspa_consensusmanager::{ConsensusFactory, ConsensusInstance, DynConsensusCtl, SessionLock};
use kaspa_core::{debug, time::unix_now, warn};
use kaspa_database::prelude::{ConnBuilder, DbOpenError};
use kaspa_database::{
    prelude::{
        BatchDbWriter, CachePolicy, CachedDbAccess, CachedDbItem, DB, DirectDbWriter, RocksDbPreset, StoreError, StoreResult,
        StoreResultExt,
    },
    registry::DatabaseStorePrefixes,
};

use kaspa_txscript::caches::TxScriptCacheCounters;
use kaspa_utils::mem_size::MemSizeEstimator;
use parking_lot::RwLock;
use rocksdb::WriteBatch;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, error::Error, fs, path::PathBuf, sync::Arc};

mod quhash;
pub use quhash::check_quhash_storage;
pub(crate) use quhash::configure_consensus_db;

#[cfg(test)]
pub(super) fn bind_dag_fixture(db: &DB, config: &Config) {
    let entry = ConsensusEntry::new(0, String::new(), 0);
    quhash::bind_instance(db, &entry, &config.params, config.process_genesis).expect("invalid QuHash test store");
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ConsensusEntry {
    key: u64,
    directory_name: String,
    creation_timestamp: u64,
}

impl MemSizeEstimator for ConsensusEntry {}

impl ConsensusEntry {
    pub fn new(key: u64, directory_name: String, creation_timestamp: u64) -> Self {
        Self { key, directory_name, creation_timestamp }
    }

    fn directory_name(key: u64) -> String {
        format!("consensus-{key:03}")
    }

    pub fn from_key(key: u64) -> Self {
        Self { key, directory_name: Self::directory_name(key), creation_timestamp: unix_now() }
    }
}

pub enum ConsensusEntryType {
    Existing(ConsensusEntry),
    New(ConsensusEntry),
}

#[derive(Serialize, Deserialize, Clone)]
pub struct MultiConsensusMetadata {
    current_consensus_key: Option<u64>,
    staging_consensus_key: Option<u64>,
    /// Max key used for a consensus entry
    max_key_used: u64,
    /// Memorizes whether this node was recently an archive node
    is_archival_node: bool,
    /// General serialized properties to be used cross DB versions
    props: HashMap<Vec<u8>, Vec<u8>>,
    /// The DB scheme version
    version: u32,
}

pub const LATEST_DB_VERSION: u32 = 6;
impl Default for MultiConsensusMetadata {
    fn default() -> Self {
        Self {
            current_consensus_key: Default::default(),
            staging_consensus_key: Default::default(),
            max_key_used: Default::default(),
            is_archival_node: Default::default(),
            props: Default::default(),
            version: LATEST_DB_VERSION,
        }
    }
}

#[derive(Clone)]
pub struct MultiConsensusManagementStore {
    db: Arc<DB>,
    entries: CachedDbAccess<U64Key, ConsensusEntry>,
    metadata: CachedDbItem<MultiConsensusMetadata>,
}

impl MultiConsensusManagementStore {
    pub fn new(db: Arc<DB>) -> Self {
        Self::try_new(db).expect("cannot initialize management store")
    }

    pub fn try_new(db: Arc<DB>) -> StoreResult<Self> {
        let mut store = Self::new_readonly(db);
        store.init()?;
        Ok(store)
    }

    fn new_readonly(db: Arc<DB>) -> Self {
        Self {
            db: db.clone(),
            entries: CachedDbAccess::new(db.clone(), CachePolicy::Count(16), DatabaseStorePrefixes::ConsensusEntries.into()),
            metadata: CachedDbItem::new(db, DatabaseStorePrefixes::MultiConsensusMetadata.into()),
        }
    }

    fn init(&mut self) -> StoreResult<()> {
        if self.metadata.read().optional()?.is_none() {
            let mut batch = WriteBatch::default();
            let metadata = MultiConsensusMetadata::default();
            self.metadata.write_without_cache(BatchDbWriter::new(&mut batch), &metadata)?;
            self.db.write(batch)?;
            self.metadata.cache_committed(metadata);
        }
        Ok(())
    }

    /// The directory name of the active consensus, if one exists. None otherwise
    pub fn active_consensus_dir_name(&self) -> StoreResult<Option<String>> {
        let metadata = self.metadata.read()?;
        match metadata.current_consensus_key {
            Some(key) => Ok(Some(self.entries.read(key.into())?.directory_name)),
            None => Ok(None),
        }
    }

    /// The entry type signifies whether the returned entry is an existing/new consensus
    pub fn active_consensus_entry(&mut self) -> StoreResult<ConsensusEntryType> {
        let mut metadata = self.metadata.read()?;
        match metadata.current_consensus_key {
            Some(key) => Ok(ConsensusEntryType::Existing(self.entries.read(key.into())?)),
            None => {
                metadata.max_key_used = metadata
                    .max_key_used
                    .checked_add(1)
                    .ok_or_else(|| StoreError::DataInconsistency("consensus slot exhaustion".into()))?; // Capture the slot
                let key = metadata.max_key_used;
                self.metadata.write_without_cache(DirectDbWriter::new(&self.db), &metadata)?;
                self.metadata.cache_committed(metadata);
                Ok(ConsensusEntryType::New(ConsensusEntry::from_key(key)))
            }
        }
    }

    // This function assumes metadata is already set
    pub fn staging_consensus_entry(&mut self) -> Option<ConsensusEntry> {
        let metadata = self.metadata.read().unwrap();
        match metadata.staging_consensus_key {
            Some(key) => Some(self.entries.read(key.into()).unwrap()),
            None => None,
        }
    }

    pub fn save_new_active_consensus(&mut self, entry: ConsensusEntry) -> StoreResult<()> {
        let key = entry.key;
        if self.entries.has(key.into())? {
            return Err(StoreError::KeyAlreadyExists(format!("{key}")));
        }
        let mut batch = WriteBatch::default();
        let mut data = self.metadata.read()?;
        data.current_consensus_key = Some(key);
        self.entries.stage_write(&mut batch, key.into(), entry)?;
        self.metadata.write_without_cache(BatchDbWriter::new(&mut batch), &data)?;
        self.db.write(batch)?;
        self.metadata.cache_committed(data);
        Ok(())
    }

    pub fn new_staging_consensus_entry(&mut self) -> StoreResult<ConsensusEntry> {
        let mut metadata = self.metadata.read()?;

        metadata.max_key_used =
            metadata.max_key_used.checked_add(1).ok_or_else(|| StoreError::DataInconsistency("consensus slot exhaustion".into()))?;
        let new_key = metadata.max_key_used;
        metadata.staging_consensus_key = Some(new_key);
        let new_entry = ConsensusEntry::from_key(new_key);
        if self.entries.has(new_key.into())? {
            return Err(StoreError::KeyAlreadyExists(new_entry.directory_name));
        }

        let mut batch = WriteBatch::default();
        self.metadata.write_without_cache(BatchDbWriter::new(&mut batch), &metadata)?;
        self.entries.stage_write(&mut batch, new_key.into(), new_entry.clone())?;
        self.db.write(batch)?;
        self.metadata.cache_committed(metadata);

        Ok(new_entry)
    }

    /// A stale controller must never promote a newer staging allocation.
    /// The caller holds the management write guard through durable publication.
    pub fn commit_staging_consensus_for(&mut self, directory: &std::path::Path) -> StoreResult<()> {
        let data = self.metadata.read()?;
        let key = data.staging_consensus_key.ok_or_else(|| StoreError::DataInconsistency("no staging consensus".into()))?;
        let entry = self.entries.read(key.into())?;
        if key == 0
            || key > data.max_key_used
            || data.current_consensus_key == Some(key)
            || entry.key != key
            || entry.directory_name != ConsensusEntry::directory_name(key)
            || directory.file_name() != Some(std::ffi::OsStr::new(&entry.directory_name))
        {
            return Err(StoreError::DataInconsistency("stale staging consensus instance".into()));
        }
        self.commit_staging_consensus()
    }

    pub fn commit_staging_consensus(&mut self) -> StoreResult<()> {
        let mut data = self.metadata.read()?;
        let key = data.staging_consensus_key.take().ok_or_else(|| StoreError::DataInconsistency("no staging consensus".into()))?;
        data.current_consensus_key = Some(key);
        self.metadata.write_without_cache(DirectDbWriter::new(&self.db), &data)?;
        self.metadata.cache_committed(data);
        Ok(())
    }

    pub fn cancel_staging_consensus(&mut self) -> StoreResult<()> {
        let mut data = self.metadata.read()?;
        data.staging_consensus_key = None;
        self.metadata.write_without_cache(DirectDbWriter::new(&self.db), &data)?;
        self.metadata.cache_committed(data);
        Ok(())
    }

    fn iterator(&self) -> impl Iterator<Item = Result<ConsensusEntry, Box<dyn Error>>> + '_ {
        self.entries.iterator().map(|iter_result| match iter_result {
            Ok((_, entry)) => Ok(entry),
            Err(e) => Err(e),
        })
    }

    fn iterate_inactive_entries(&self) -> impl Iterator<Item = Result<ConsensusEntry, Box<dyn Error>>> + '_ {
        let current_consensus_key = self.metadata.read().unwrap().current_consensus_key;
        self.iterator().filter(move |entry_result| {
            if let Ok(entry) = entry_result {
                return Some(entry.key) != current_consensus_key;
            }

            true
        })
    }

    fn delete_entry(&mut self, entry: ConsensusEntry) -> StoreResult<()> {
        self.entries.delete(DirectDbWriter::new(&self.db), entry.key.into())
    }

    pub fn is_archival_node(&self) -> StoreResult<bool> {
        match self.metadata.read() {
            Ok(data) => Ok(data.is_archival_node),
            Err(StoreError::KeyNotFound(_)) => Ok(false),
            Err(err) => Err(err),
        }
    }

    pub fn set_is_archival_node(&mut self, is_archival_node: bool) {
        self.try_set_is_archival_node(is_archival_node).expect("cannot update archival metadata")
    }

    fn try_set_is_archival_node(&mut self, is_archival_node: bool) -> StoreResult<()> {
        let mut metadata = self.metadata.read()?;
        if metadata.is_archival_node != is_archival_node {
            metadata.is_archival_node = is_archival_node;
            // Write directly: the previous code wrote into a local batch that was never committed,
            // so the flag was lost on restart.
            self.metadata.write_without_cache(DirectDbWriter::new(&self.db), &metadata)?;
            self.metadata.cache_committed(metadata);
        }
        Ok(())
    }

    /// Returns the current version of this database
    pub fn version(&self) -> StoreResult<u32> {
        match self.metadata.read() {
            Ok(data) => Ok(data.version),
            Err(err) => Err(err),
        }
    }

    /// Set the database version to a different one
    pub fn set_version(&mut self, version: u32) -> StoreResult<()> {
        self.metadata.update(DirectDbWriter::new(&self.db), |mut data| {
            data.version = version;
            data
        })?;
        Ok(())
    }

    pub fn should_upgrade(&self) -> StoreResult<bool> {
        match self.metadata.read() {
            Ok(data) => Ok(data.version != LATEST_DB_VERSION),
            Err(StoreError::KeyNotFound(_)) => Ok(false),
            Err(err) => Err(err),
        }
    }
}

pub struct Factory {
    management_store: Arc<RwLock<MultiConsensusManagementStore>>,
    config: Config,
    db_root_dir: PathBuf,
    db_parallelism: usize,
    notification_root: Arc<ConsensusNotificationRoot>,
    counters: Arc<ProcessingCounters>,
    tx_script_cache_counters: Arc<TxScriptCacheCounters>,
    fd_budget: i32,
    mining_rules: Arc<MiningRules>,
    rocksdb_preset: RocksDbPreset,
    wal_dir: Option<PathBuf>,
    cache_budget: Option<usize>,
}

impl Factory {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        management_db: Arc<DB>,
        config: &Config,
        db_root_dir: PathBuf,
        db_parallelism: usize,
        notification_root: Arc<ConsensusNotificationRoot>,
        counters: Arc<ProcessingCounters>,
        tx_script_cache_counters: Arc<TxScriptCacheCounters>,
        fd_budget: i32,
        mining_rules: Arc<MiningRules>,
        rocksdb_preset: RocksDbPreset,
        wal_dir: Option<PathBuf>,
        cache_budget: Option<usize>,
    ) -> Self {
        Self::try_new(
            management_db,
            config,
            db_root_dir,
            db_parallelism,
            notification_root,
            counters,
            tx_script_cache_counters,
            fd_budget,
            mining_rules,
            rocksdb_preset,
            wal_dir,
            cache_budget,
        )
        .expect("cannot initialize consensus factory")
    }

    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        management_db: Arc<DB>,
        config: &Config,
        db_root_dir: PathBuf,
        db_parallelism: usize,
        notification_root: Arc<ConsensusNotificationRoot>,
        counters: Arc<ProcessingCounters>,
        tx_script_cache_counters: Arc<TxScriptCacheCounters>,
        fd_budget: i32,
        mining_rules: Arc<MiningRules>,
        rocksdb_preset: RocksDbPreset,
        wal_dir: Option<PathBuf>,
        cache_budget: Option<usize>,
    ) -> Result<Self, String> {
        // Keep candidate startup closed until the peer protocol is integrated.
        // Do this before opening slots, metadata writes or inactive-slot cleanup.
        config.params.validate_muhash_profile()?;
        Self::open_checked(
            management_db,
            config,
            db_root_dir,
            db_parallelism,
            notification_root,
            counters,
            tx_script_cache_counters,
            fd_budget,
            mining_rules,
            rocksdb_preset,
            wal_dir,
            cache_budget,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn open_checked(
        management_db: Arc<DB>,
        config: &Config,
        db_root_dir: PathBuf,
        db_parallelism: usize,
        notification_root: Arc<ConsensusNotificationRoot>,
        counters: Arc<ProcessingCounters>,
        tx_script_cache_counters: Arc<TxScriptCacheCounters>,
        fd_budget: i32,
        mining_rules: Arc<MiningRules>,
        rocksdb_preset: RocksDbPreset,
        wal_dir: Option<PathBuf>,
        cache_budget: Option<usize>,
    ) -> Result<Self, String> {
        if fd_budget <= 0 {
            return Err("fd_budget has to be positive".into());
        }
        if config.params.validate_pq_profile()?.is_some_and(|p| p.uses_quhash()) {
            #[cfg(feature = "devnet-prealloc")]
            if !config.initial_utxo_set.is_empty() {
                return Err("QuHash preallocation is unsupported".into());
            }
            quhash::check_management(&management_db, &db_root_dir, config, wal_dir.as_deref(), true)?;
        }
        let mut config = config.clone();
        #[cfg(feature = "devnet-prealloc")]
        set_genesis_utxo_commitment_from_config(&mut config);
        config.process_genesis = false;
        let management_store =
            Arc::new(RwLock::new(MultiConsensusManagementStore::try_new(management_db).map_err(|e| e.to_string())?));
        management_store.write().try_set_is_archival_node(config.is_archival).map_err(|e| e.to_string())?;
        let factory = Self {
            management_store,
            config,
            db_root_dir,
            db_parallelism,
            notification_root,
            counters,
            tx_script_cache_counters,
            fd_budget,
            mining_rules,
            rocksdb_preset,
            wal_dir,
            cache_budget,
        };
        factory.delete_inactive_consensus_entries();
        Ok(factory)
    }

    fn open_db(&self, entry: &ConsensusEntry, is_new: bool) -> Result<Arc<DB>, String> {
        let dir = self.db_root_dir.join(&entry.directory_name);
        if self.config.uses_quhash() && is_new {
            // Reserve the new directory exclusively. An interrupted allocation
            // or a pre-existing slot is never silently adopted.
            fs::create_dir(&dir).map_err(|e| format!("cannot allocate {}: {e}", dir.display()))?;
        }
        let desired = (self.fd_budget / 2).max(1);
        let build = |limit: i32| {
            let builder = ConnBuilder::default()
                .with_db_path(dir.clone())
                .with_parallelism(self.db_parallelism)
                .with_files_limit(limit)
                .with_preset(self.rocksdb_preset)
                .with_wal_dir(self.wal_dir.clone())
                .with_cache_budget(self.cache_budget);
            configure_consensus_db(builder, &self.config.params, is_new).try_build()
        };
        let opened = match build(desired) {
            Err(DbOpenError::FdBudget(err)) => {
                let retry = desired.min(((err.limit - err.acquired) / 2).max(1));
                warn!("Consensus DB descriptor budget exceeded ({err}), retrying with {retry}");
                build(retry)
            }
            result => result,
        };
        let db = opened.map_err(|e| format!("cannot open consensus DB {}: {e}", dir.display()))?;
        if self.config.uses_quhash() {
            quhash::bind_instance(&db, entry, &self.config.params, is_new)?;
        }
        Ok(db)
    }

    // Only this factory and its unit tests can open managed slots. The public
    // constructor has already validated the profile before any database opens.
    fn open_instance(&self, db: Arc<DB>, config: Config, session: SessionLock, entry: &ConsensusEntry) -> Consensus {
        let config = Arc::new(config);
        let stores = super::storage::ConsensusStorage::open_stores(db.clone(), config.clone());
        Consensus::with_stores(
            db,
            config,
            stores,
            session,
            self.notification_root.clone(),
            self.counters.clone(),
            self.tx_script_cache_counters.clone(),
            entry.creation_timestamp,
            self.mining_rules.clone(),
        )
    }

    fn staging_slot(&self) -> Result<(ConsensusEntry, bool), String> {
        let mut management = self.management_store.write();
        if self.config.uses_quhash() {
            let data = management.metadata.read().map_err(|e| e.to_string())?;
            if let Some(key) = data.staging_consensus_key {
                let resume = quhash::entry(&management.db, key).and_then(|entry| {
                    if entry.key != key || entry.key == 0 || key > data.max_key_used || data.current_consensus_key == Some(key) {
                        return Err("inconsistent QuHash staging allocation".into());
                    }
                    quhash::check_existing(&self.db_root_dir, &entry, &self.config, self.wal_dir.as_deref(), true)?;
                    Ok(entry)
                });
                match resume {
                    Ok(entry) => return Ok((entry, false)),
                    Err(e) => warn!("Preserving unavailable QuHash staging slot {}: {}", key, e),
                }
            }
        }
        Ok((management.new_staging_consensus_entry().map_err(|e| e.to_string())?, true))
    }
}

impl ConsensusFactory for Factory {
    fn new_active_consensus(&self) -> (ConsensusInstance, DynConsensusCtl) {
        self.try_new_active_consensus().expect("cannot initialize active consensus")
    }

    fn try_new_active_consensus(&self) -> Result<(ConsensusInstance, DynConsensusCtl), String> {
        if self.notification_root.is_closed() {
            return Err("consensus factory is closed".into());
        }

        let mut config = self.config.clone();
        let mut is_new_consensus = false;
        let entry = match self.management_store.write().active_consensus_entry().map_err(|e| e.to_string())? {
            ConsensusEntryType::Existing(entry) => {
                config.process_genesis = false;
                entry
            }
            ConsensusEntryType::New(entry) => {
                // Configure to process genesis only if this is a brand new consensus
                config.process_genesis = true;
                is_new_consensus = true;
                entry
            }
        };

        let db = self.open_db(&entry, is_new_consensus)?;
        if self.config.uses_quhash() && !is_new_consensus {
            quhash::check_state(&db, &config, false)?;
        }

        let session_lock = SessionLock::new();
        let consensus = Arc::new(self.open_instance(db.clone(), config, session_lock.clone(), &entry));

        // We write the new active entry only once the instance was created successfully.
        // This way we can safely avoid processing genesis in future process runs
        if is_new_consensus {
            #[cfg(feature = "devnet-prealloc")]
            set_initial_utxo_set(&self.config.initial_utxo_set, consensus.clone(), self.config.params.genesis.hash);
            if self.config.uses_quhash() {
                quhash::check_state(&db, &self.config, false)?;
            }
            self.management_store.write().save_new_active_consensus(entry).map_err(|e| e.to_string())?;
        }

        Ok((ConsensusInstance::new(session_lock, consensus.clone()), Arc::new(Ctl::new(self.management_store.clone(), db, consensus))))
    }

    fn new_staging_consensus(&self) -> (ConsensusInstance, DynConsensusCtl) {
        self.try_new_staging_consensus().expect("cannot initialize staging consensus")
    }

    fn try_new_staging_consensus(&self) -> Result<(ConsensusInstance, DynConsensusCtl), String> {
        if self.notification_root.is_closed() {
            return Err("consensus factory is closed".into());
        }

        let (entry, is_new) = self.staging_slot()?;
        let db = self.open_db(&entry, is_new)?;
        if !is_new {
            quhash::check_state(&db, &self.config, true)?;
        }

        let session_lock = SessionLock::new();
        let consensus = Arc::new(self.open_instance(
            db.clone(),
            self.config.to_builder().skip_adding_genesis().build(),
            session_lock.clone(),
            &entry,
        ));

        // The default for the body_missing_anticone_set is an empty vector, which corresponds precisely to the state before a consensus commit
        // But The default value for the pruning_utxoset_stable_flag is true, but a staging consensus does not have a utxo and hence the flag is dropped explicitly
        if is_new {
            consensus.set_pruning_utxoset_stable_flag(false);
        }

        Ok((ConsensusInstance::new(session_lock, consensus.clone()), Arc::new(Ctl::new(self.management_store.clone(), db, consensus))))
    }

    fn close(&self) {
        debug!("Consensus factory: closing");
        self.notification_root.close();
    }

    fn delete_inactive_consensus_entries(&self) {
        if self.config.uses_quhash() {
            // An interrupted or unrecognized private instance is evidence,
            // never a disposable legacy staging directory.
            return;
        }
        // Staging entry is deleted also by archival nodes since it represents non-final data
        self.delete_staging_entry();

        if self.config.is_archival {
            return;
        }

        let mut write_guard = self.management_store.write();
        let entries_to_delete = write_guard
            .iterate_inactive_entries()
            .filter_map(|entry_result| {
                let entry = entry_result.unwrap();
                let dir = self.db_root_dir.join(entry.directory_name.clone());
                if dir.exists() {
                    match fs::remove_dir_all(dir) {
                        Ok(_) => Some(entry),
                        Err(e) => {
                            warn!("Error deleting consensus entry {}: {}", entry.key, e);
                            None
                        }
                    }
                } else {
                    Some(entry)
                }
            })
            .collect_vec();

        for entry in entries_to_delete {
            write_guard.delete_entry(entry).unwrap();
        }
    }

    fn delete_staging_entry(&self) {
        if self.config.uses_quhash() {
            // The next staging request validates the checkpoint before reuse.
            return;
        }
        let mut write_guard = self.management_store.write();
        if let Some(entry) = write_guard.staging_consensus_entry() {
            let dir = self.db_root_dir.join(entry.directory_name.clone());
            match fs::remove_dir_all(dir) {
                Ok(_) => {
                    write_guard.delete_entry(entry).unwrap();
                }
                Err(e) => {
                    warn!("Error deleting staging consensus entry {}: {}", entry.key, e);
                }
            };
            write_guard.cancel_staging_consensus().unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MultiConsensusManagementStore;
    use kaspa_database::{prelude::ConnBuilder, utils::get_kaspa_tempdir};

    /// Upstream 4e9252fb: the archival node flag must survive closing and reopening the DB.
    #[test]
    fn archival_node_flag_persists_after_reopen() {
        let db_tempdir = get_kaspa_tempdir().expect("failed to create test directory");
        let db_path = db_tempdir.path().to_owned();

        let db = ConnBuilder::default().with_db_path(db_path.clone()).with_files_limit(10).build().unwrap();
        let mut store = MultiConsensusManagementStore::new(db.clone());
        assert!(!store.is_archival_node().unwrap());
        store.set_is_archival_node(true);
        drop(store);
        drop(db);

        let db = ConnBuilder::default().with_db_path(db_path).with_files_limit(10).build().unwrap();
        let store = MultiConsensusManagementStore::new(db.clone());
        assert!(store.is_archival_node().unwrap());
    }

    use super::{
        Config, ConsensusFactory, ConsensusNotificationRoot, Factory, MiningRules, RocksDbPreset, check_quhash_storage,
        configure_consensus_db,
    };
    use kaspa_consensus_core::config::params::PqProfile;
    use kaspa_database::{prelude::DbOpenError, registry::DatabaseStorePrefixes as Key};
    use kaspa_quhash_store::DbSpendSetStore;
    use std::{path::Path, sync::Arc};

    struct LiveFactory {
        inner: Factory,
        _rx: async_channel::Receiver<kaspa_consensus_notify::notification::Notification>,
    }

    impl std::ops::Deref for LiveFactory {
        type Target = Factory;
        fn deref(&self) -> &Self::Target {
            &self.inner
        }
    }

    fn build_factory(root: &Path, config: &Config, public: bool) -> Result<LiveFactory, String> {
        let management = ConnBuilder::default().with_db_path(root.join("meta")).with_files_limit(10).build().unwrap();
        let (tx, _rx) = async_channel::unbounded();
        let consensus = root.join("consensus");
        std::fs::create_dir_all(&consensus).unwrap();
        let open = if public { Factory::try_new } else { Factory::open_checked };
        let inner = open(
            management,
            config,
            consensus,
            1,
            Arc::new(ConsensusNotificationRoot::new(tx)),
            Default::default(),
            Default::default(),
            32,
            Arc::new(MiningRules::default()),
            RocksDbPreset::Default,
            None,
            None,
        )?;
        Ok(LiveFactory { inner, _rx })
    }

    fn factory(root: &Path, config: &Config) -> LiveFactory {
        build_factory(root, config, !config.uses_quhash()).unwrap()
    }

    #[test]
    fn quhash_family_is_created_only_when_allocating_a_new_slot() {
        let dir = get_kaspa_tempdir().expect("failed to create test directory");
        let builder = |name: &str| ConnBuilder::default().with_db_path(dir.path().join(name)).with_files_limit(10);
        let params = PqProfile::Testnet3.params();
        let open = |name: &str, fresh| configure_consensus_db(builder(name), &params, fresh).try_build();
        assert!(open("new", false).is_err());
        assert!(!dir.path().join("new").exists());
        let digest = [7; 48];
        let db = open("new", true).unwrap();
        db.put_cf(&db.cf_handle(DbSpendSetStore::CF_NAME).unwrap(), digest, []).unwrap();
        drop(db);
        let db = open("new", false).unwrap();
        assert_eq!(db.get_cf(&db.cf_handle(DbSpendSetStore::CF_NAME).unwrap(), digest).unwrap(), Some(vec![]));
        for profile in [PqProfile::Devnet1, PqProfile::Testnet2] {
            let name = format!("{profile:?}");
            let old = configure_consensus_db(builder(&name), &profile.params(), true).try_build().unwrap();
            assert!(old.cf_handle(DbSpendSetStore::CF_NAME).is_none());
            old.put(b"k", b"v").unwrap();
            drop(old);
            assert!(matches!(open(&name, false), Err(DbOpenError::Open(_))));
            assert_eq!(builder(&name).build().unwrap().get(b"k").unwrap().unwrap(), b"v");
        }
    }

    #[test]
    fn pilot_factory_reopens_active_and_starts_unstable_staging() {
        for profile in [PqProfile::Devnet1, PqProfile::Testnet2] {
            let dir = get_kaspa_tempdir().expect("failed to create test directory");
            let config = Config::new(profile.params());
            {
                let instance = factory(dir.path(), &config).unwrap();
                drop(instance.try_new_active_consensus().unwrap());
                let (staging, _ctl) = instance.try_new_staging_consensus().unwrap();
                assert!(!staging.unguarded_session_blocking().is_pruning_utxoset_stable());
            }
            let reopened = factory(dir.path(), &config).unwrap();
            let (active, _ctl) = reopened.try_new_active_consensus().unwrap();
            assert_eq!(active.unguarded_session_blocking().get_sink(), config.genesis.hash);
        }
    }

    #[test]
    fn candidate_factory_refuses_before_allocating_or_cleaning_up() {
        let dir = get_kaspa_tempdir().expect("failed to create test directory");
        let root = dir.path();
        let config = Config::new(PqProfile::Testnet3.params());
        let sentinel = root.join("consensus/consensus-002");
        std::fs::create_dir_all(&sentinel).unwrap();
        std::fs::write(sentinel.join("private"), b"keep").unwrap();
        let err = build_factory(root, &config, true).err().unwrap();
        assert_eq!(err, config.params.validate_muhash_profile().unwrap_err());
        let db = ConnBuilder::default().with_db_path(root.join("meta")).with_files_limit(10).build_readonly().unwrap();
        assert!(db.get(Key::MultiConsensusMetadata.as_ref()).unwrap().is_none());
        assert!(!root.join("consensus/consensus-001").exists());
        assert_eq!(std::fs::read(sentinel.join("private")).unwrap(), b"keep");
    }

    #[test]
    fn candidate_binding_refuses_foreign_slots_and_mixed_virtual_formats() {
        let dir = get_kaspa_tempdir().expect("failed to create test directory");
        let params = PqProfile::Testnet3.params();
        let builder = |fresh| {
            configure_consensus_db(
                ConnBuilder::default().with_db_path(dir.path().join("consensus-001")).with_files_limit(10),
                &params,
                fresh,
            )
        };
        let entry = super::ConsensusEntry::new(1, "consensus-001".into(), 11);
        let db = builder(true).try_build().unwrap();
        let bind = super::quhash::bind_instance;
        bind(&db, &entry, &params, true).unwrap();
        let marker = db.get(Key::QuHashInstanceMarker.as_ref()).unwrap().unwrap();
        assert_eq!(
            marker,
            [
                &b"QDB\x01"[..],
                &1u64.to_le_bytes(),
                &11u64.to_le_bytes(),
                &params.pq_chain_id.unwrap(),
                &params.genesis.hash.as_bytes(),
            ]
            .concat()
        );
        drop(db);
        let db = builder(false).build_readonly().unwrap();
        bind(&db, &entry, &params, false).unwrap();
        for (key, created) in [(2, 11), (1, 12)] {
            let foreign = super::ConsensusEntry::new(key, "consensus-001".into(), created);
            assert!(bind(&db, &foreign, &params, false).is_err());
        }
        drop(db);
        let db = builder(false).try_build().unwrap();
        assert!(bind(&db, &entry, &params, true).is_err());
        db.put(Key::VirtualState.as_ref(), b"legacy").unwrap();
        assert!(bind(&db, &entry, &params, false).is_err());
        assert_eq!(db.get(Key::QuHashInstanceMarker.as_ref()).unwrap().unwrap(), marker);
        assert_eq!(db.get(Key::VirtualState.as_ref()).unwrap().unwrap(), b"legacy");
    }

    #[test]
    fn quhash_factory_distinguishes_restart_from_staging() {
        for profile in [PqProfile::Devnet1, PqProfile::Testnet2, PqProfile::Testnet3] {
            let dir = get_kaspa_tempdir().expect("failed to create test directory");
            let config = Config::new(profile.params());
            let create = || factory(dir.path(), &config);
            {
                let instance = create();
                drop(instance.new_active_consensus());
                let (staging, _ctl) = instance.new_staging_consensus();
                assert!(!staging.unguarded_session_blocking().is_pruning_utxoset_stable());
            }
            if profile.uses_quhash() {
                check_quhash_storage(&dir.path().join("meta"), &dir.path().join("consensus"), &config.params, None).unwrap();
            }
            let reopened = create();
            let (active, _ctl) = reopened.new_active_consensus();
            assert_eq!(active.unguarded_session_blocking().get_sink(), config.genesis.hash);
            if profile.uses_quhash() {
                let (staging, _ctl) = reopened.new_staging_consensus();
                assert!(!staging.unguarded_session_blocking().is_pruning_utxoset_stable());
                // No checkpoint was established. Keep the first private slot intact and allocate a new one.
                assert!(dir.path().join("consensus/consensus-002/CURRENT").exists());
                assert!(dir.path().join("consensus/consensus-003/CURRENT").exists());
            }
        }
    }

    #[test]
    fn quhash_refuses_occupied_fresh_directory_and_incomplete_active_without_repair() {
        let dir = get_kaspa_tempdir().expect("failed to create test directory");
        let config = Config::new(PqProfile::Testnet3.params());
        let root = dir.path();
        let path = root.join("consensus/consensus-001");
        {
            let other = root.join("occupied");
            let instance = factory(&other, &config);
            let occupied = other.join("consensus/consensus-001");
            std::fs::create_dir(&occupied).unwrap();
            let sentinel = occupied.join("private");
            std::fs::write(&sentinel, b"keep").unwrap();
            let error = instance.try_new_active_consensus().err().unwrap();
            assert!(error.contains("cannot allocate"), "{error}");
            assert_eq!(std::fs::read(sentinel).unwrap(), b"keep");
            assert!(!occupied.join("CURRENT").exists());
            assert!(instance.management_store.read().active_consensus_dir_name().unwrap().is_none());
        }
        drop(factory(root, &config).try_new_active_consensus().unwrap());
        let open = || {
            configure_consensus_db(ConnBuilder::default().with_db_path(path.clone()).with_files_limit(10), &config.params, false)
                .build()
                .unwrap()
        };
        let probe = || check_quhash_storage(&root.join("meta"), &root.join("consensus"), &config.params, None);
        probe().unwrap();
        for key in [
            Key::BodyMissingAnticone,
            Key::PruningUtxosetPosition,
            Key::PruningUtxosetSyncFlag,
            Key::QuHashVirtualState,
            Key::QuHashInstanceMarker,
        ] {
            let row = open().get(key.as_ref()).unwrap().unwrap();
            open().delete(key.as_ref()).unwrap();
            assert!(probe().is_err(), "accepted missing {key:?}");
            assert!(open().get(key.as_ref()).unwrap().is_none());
            let mut invalid = row.clone();
            invalid.push(0);
            open().put(key.as_ref(), &invalid).unwrap();
            assert!(probe().is_err(), "accepted malformed {key:?}");
            assert_eq!(open().get(key.as_ref()).unwrap().unwrap(), invalid);
            open().put(key.as_ref(), row).unwrap();
        }
        probe().unwrap();
    }

    #[test]
    fn retained_staging_requires_the_checkpoint_and_the_same_instance_marker() {
        use super::ConsensusApi;
        let dir = get_kaspa_tempdir().expect("failed to create test directory");
        let config = Config::new(PqProfile::Testnet3.params());
        let generation = {
            let instance = factory(dir.path(), &config);
            drop(instance.new_active_consensus());
            let entry = instance.management_store.write().new_staging_consensus_entry().unwrap();
            // Use genesis as a verified point in a staging slot. This exercises
            // the real import checkpoint without building a pruning proof.
            let db = instance.open_db(&entry, true).unwrap();
            let staged = instance.open_instance(db, config.clone(), Default::default(), &entry);
            staged.set_pruning_utxoset_stable_flag(false);
            let mut import = staged.open_quhash_import(config.genesis.hash).unwrap();
            import.begin_queue(&kaspa_quhash::wire::encode_metadata(&kaspa_quhash::Cursor::initial())).unwrap();
            staged.utxo_set_generation()
        };
        {
            let instance = factory(dir.path(), &config);
            let (staging, _ctl) = instance.new_staging_consensus();
            let session = staging.unguarded_session_blocking();
            assert!(!session.is_pruning_utxoset_stable());
            assert_ne!(session.utxo_set_generation(), generation);
            assert_eq!(session.resumed_quhash_import().unwrap(), Some(config.genesis.hash));
            assert!(!dir.path().join("consensus/consensus-003").exists());
        }
        let old = dir.path().join("consensus/consensus-002");
        let slot = || {
            configure_consensus_db(ConnBuilder::default().with_db_path(old.clone()).with_files_limit(10), &config.params, false)
                .build()
                .unwrap()
        };
        slot().put(Key::QuHashInstanceMarker.as_ref(), b"foreign").unwrap();
        let instance = factory(dir.path(), &config);
        drop(instance.new_staging_consensus());
        assert!(dir.path().join("consensus/consensus-003/CURRENT").exists());
        let refused = slot();
        assert_eq!(refused.get(Key::QuHashInstanceMarker.as_ref()).unwrap().unwrap(), b"foreign");
        assert!(refused.get(Key::QuHashImportCheckpoint.as_ref()).unwrap().is_some());
    }

    #[test]
    fn quhash_process_exit_does_not_publish_an_incomplete_slot() {
        const CHILD: &str = "QASPA_TEST_Q2_EXIT_ROOT";
        let config = Config::new(PqProfile::Testnet3.params());
        if let Some(path) = std::env::var_os(CHILD) {
            let path = std::path::PathBuf::from(path);
            let instance = factory(&path, &config);
            if path.ends_with("complete") {
                let _active = instance.new_active_consensus();
                std::process::exit(0);
            }
            let super::ConsensusEntryType::New(entry) = instance.management_store.write().active_consensus_entry().unwrap() else {
                panic!("expected fresh allocation")
            };
            if path.ends_with("allocated") {
                std::process::exit(0);
            }
            let db = instance.open_db(&entry, true).unwrap();
            if path.ends_with("family") {
                std::process::exit(0);
            }
            let _unpublished = instance.open_instance(db, config, Default::default(), &entry);
            std::process::exit(0);
        }
        let dir = get_kaspa_tempdir().expect("failed to create test directory");
        for phase in ["allocated", "family", "unpublished", "complete"] {
            let root = dir.path().join(phase);
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "consensus::factory::tests::quhash_process_exit_does_not_publish_an_incomplete_slot"])
                .env(CHILD, &root)
                .status()
                .unwrap();
            assert!(status.success());
            assert!(root.join("meta/CURRENT").exists(), "child did not execute");
            let check = check_quhash_storage(&root.join("meta"), &root.join("consensus"), &config.params, None);
            if phase == "complete" {
                check.unwrap();
                let (active, _ctl) = factory(&root, &config).new_active_consensus();
                assert_eq!(active.unguarded_session_blocking().get_sink(), config.genesis.hash);
            } else {
                assert!(check.unwrap_err().contains("no published QuHash consensus"));
                assert_eq!(root.join("consensus/consensus-001/CURRENT").exists(), phase != "allocated");
            }
        }
    }
}
