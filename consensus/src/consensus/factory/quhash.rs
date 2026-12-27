//! Fresh-only QuHash v1 instance format. Schema 6 still describes the management
//! database, never an instruction to convert an old consensus database.
use super::{ConsensusEntry, LATEST_DB_VERSION, MultiConsensusMetadata, U64Key};
use crate::{
    consensus::quhash_import,
    model::stores::{
        headers::{DbHeadersStore, HeaderStoreReader},
        pruning::{DbPruningStore, PruningStoreReader},
        quhash::{ActiveFrameStore, BlockQueueStore, FrameDataStore, SpendSetStore},
        selected_chain::{DbSelectedChainStore, SelectedChainStoreReader},
        virtual_state::{DbVirtualStateStore, LkgVirtualState, VirtualStateStoreReader},
    },
};
use bincode::Options;
use kaspa_consensus_core::config::{Config, params::Params};
use kaspa_database::{
    prelude::{CachePolicy, ConnBuilder, DB, DbKey},
    registry::DatabaseStorePrefixes as Key,
};
use kaspa_quhash_store::{ActiveFrameStoreReader, BlockQueueStore as _, FrameDataStore as _};
use std::{path::Path, sync::Arc};

pub fn configure_consensus_db<P, const STATS: bool, S, F>(
    builder: ConnBuilder<P, STATS, S, F>,
    params: &Params,
    is_new: bool,
) -> ConnBuilder<P, STATS, S, F> {
    if !params.uses_quhash() {
        return builder;
    }
    builder
        .with_create_if_missing(is_new)
        .with_column_family(SpendSetStore::CF_NAME, SpendSetStore::configure_cf)
        .with_create_missing_column_families(is_new)
}

fn marker(entry: &ConsensusEntry, params: &Params) -> Vec<u8> {
    let mut value = Vec::with_capacity(84);
    value.extend_from_slice(b"QDB\x01");
    value.extend_from_slice(&entry.key.to_le_bytes());
    value.extend_from_slice(&entry.creation_timestamp.to_le_bytes());
    value.extend_from_slice(&params.pq_chain_id.expect("validated QuHash Chain ID"));
    value.extend_from_slice(&params.genesis.hash.as_bytes());
    value
}

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(super) fn bind_instance(db: &DB, entry: &ConsensusEntry, params: &Params, fresh: bool) -> Result<(), String> {
    if !params.validate_pq_profile()?.is_some_and(|p| p.uses_quhash()) {
        return Err("QuHash instance requires a validated QuHash profile".into());
    }
    if db.cf_handle(SpendSetStore::CF_NAME).is_none() {
        return Err("missing QuHash spend family".into());
    }
    let expected = marker(entry, params);
    let key = Key::QuHashInstanceMarker.as_ref();
    if fresh {
        if db.iterator(rocksdb::IteratorMode::Start).next().transpose().map_err(error)?.is_some()
            || db
                .iterator_cf(&db.cf_handle(SpendSetStore::CF_NAME).unwrap(), rocksdb::IteratorMode::Start)
                .next()
                .transpose()
                .map_err(error)?
                .is_some()
        {
            return Err("refusing to initialize a populated QuHash slot".into());
        }
        db.put(key, expected).map_err(error)?;
    } else if db.get(key).map_err(error)?.as_deref() != Some(expected.as_slice()) {
        return Err("QuHash instance marker does not match management entry, profile and genesis".into());
    }
    if db.get_pinned(Key::VirtualState.as_ref()).map_err(error)?.is_some() {
        return Err("unexpected legacy virtual state in QuHash database".into());
    }
    Ok(())
}

/// Reserve slot zero for test and simulator databases without a management store.
/// Production instances are bound by Factory to the actual allocated slot.
pub fn bind_test_instance(db: &DB, params: &Params) {
    if params.uses_quhash() {
        let fresh = db.get_pinned(Key::QuHashInstanceMarker.as_ref()).unwrap().is_none();
        bind_instance(db, &ConsensusEntry::new(0, String::new(), 0), params, fresh).expect("invalid QuHash test DB");
    }
}

/// Called only after checking the outer profile marker, before any mutating
/// startup step, including reset, logging, WAL setup or metadata initialization.
pub fn check_quhash_storage(meta_dir: &Path, consensus_dir: &Path, params: &Params, wal_dir: Option<&Path>) -> Result<(), String> {
    if !params.validate_pq_profile().map_err(error)?.is_some_and(|p| p.uses_quhash()) {
        return Err("QuHash storage requires the compiled QuHash profile".into());
    }
    let metadata = ConnBuilder::default()
        .with_db_path(meta_dir.to_owned())
        .with_files_limit(10)
        .with_wal_dir(wal_dir.map(Path::to_owned))
        .build_readonly()
        .map_err(|e| format!("QuHash metadata: {e}"))?;
    check_management(&metadata, consensus_dir, &Config::new(params.clone()), wal_dir, false)
}

// Legacy CachedDb* records permit extension bytes. A fresh-only candidate must
// reject incomplete, malformed or extended rows before startup can write defaults.
fn require<T: serde::de::DeserializeOwned>(db: &DB, key: DbKey) -> Result<T, String> {
    let row = db.get_pinned(&key).map_err(error)?.ok_or_else(|| format!("missing QuHash row {key}"))?;
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(row.len() as u64)
        .reject_trailing_bytes()
        .deserialize(&row)
        .map_err(|e| format!("invalid QuHash row {key}: {e}"))
}

pub(super) fn entry(db: &DB, key: u64) -> Result<ConsensusEntry, String> {
    require(db, DbKey::new(Key::ConsensusEntries.as_ref(), U64Key::from(key)))
}

pub(super) fn check_management(
    db: &DB,
    consensus_dir: &Path,
    config: &Config,
    wal_dir: Option<&Path>,
    allow_fresh: bool,
) -> Result<(), String> {
    if allow_fresh && db.iterator(rocksdb::IteratorMode::Start).next().transpose().map_err(error)?.is_none() {
        return Ok(());
    }
    let data: MultiConsensusMetadata = require(db, DbKey::prefix_only(Key::MultiConsensusMetadata.as_ref()))?;
    if data.version != LATEST_DB_VERSION || db.get_pinned(b"multi-consensus-metadata-key").map_err(error)?.is_some() {
        return Err("incompatible QuHash management schema".into());
    }
    if allow_fresh && data.max_key_used == 0 && data.current_consensus_key.is_none() && data.staging_consensus_key.is_none() {
        return Ok(());
    }
    let key = data.current_consensus_key.ok_or("incomplete initialization: no published QuHash consensus")?;
    if key == 0 || key > data.max_key_used || data.staging_consensus_key == Some(key) {
        return Err("invalid QuHash consensus slot allocation".into());
    }
    let entry = entry(db, key)?;
    if entry.key != key {
        return Err("QuHash management key mismatch".into());
    }
    check_existing(consensus_dir, &entry, config, wal_dir, false)
}

pub(super) fn check_existing(
    dir: &Path,
    entry: &ConsensusEntry,
    config: &Config,
    wal_dir: Option<&Path>,
    staging: bool,
) -> Result<(), String> {
    if entry.directory_name != ConsensusEntry::directory_name(entry.key) {
        return Err("noncanonical consensus directory".into());
    }
    let path = dir.join(&entry.directory_name);
    if !std::fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", entry.directory_name))?.is_dir() {
        return Err("invalid consensus directory".into());
    }
    let builder = ConnBuilder::default().with_db_path(path).with_files_limit(10).with_wal_dir(wal_dir.map(Path::to_owned));
    let db = configure_consensus_db(builder, &config.params, false).build_readonly().map_err(error)?;
    bind_instance(&db, entry, &config.params, false)?;
    check_state(&db, config, staging)
}

pub(super) fn check_state(db: &Arc<DB>, config: &Config, staging: bool) -> Result<(), String> {
    let stable: bool = require(db, DbKey::prefix_only(Key::PruningUtxosetSyncFlag.as_ref()))?;
    let _: kaspa_hashes::Hash = require(db, DbKey::prefix_only(Key::PruningUtxosetPosition.as_ref()))?;
    let _: Vec<kaspa_hashes::Hash> = require(db, DbKey::prefix_only(Key::BodyMissingAnticone.as_ref()))?;
    let checkpoint = quhash_import::check_resume(db, config).map_err(error)?;
    if staging && (stable || !checkpoint) {
        return Err("staging lacks an eligible QuHash checkpoint".into());
    }
    let store = DbVirtualStateStore::open(db.clone(), LkgVirtualState::default(), true).map_err(error)?;
    let point_store = DbPruningStore::new(db.clone());
    let point = point_store.pruning_point().map_err(error)?;
    point_store.retention_period_root().map_err(error)?;
    point_store.retention_checkpoint().map_err(error)?;
    let headers = DbHeadersStore::new(db.clone(), CachePolicy::Empty, CachePolicy::Empty);
    if !headers.has(config.genesis.hash).map_err(error)? {
        return Err("QuHash genesis header missing".into());
    }
    if staging && !store.is_initialized().map_err(error)? {
        // Q4 validated the retained phase and its binding before this exception.
        return Ok(());
    }
    let state = store.get().map_err(|e| format!("QuHash virtual state: {e}"))?;
    let sink = state.ghostdag_data.selected_parent;
    let (_, tip) = DbSelectedChainStore::new(db.clone(), CachePolicy::Empty).get_tip().map_err(error)?;
    if tip != sink || !state.parents.contains(&sink) {
        return Err("QuHash selected chain and virtual state disagree".into());
    }
    let header = headers.get_header(sink).map_err(error)?;
    if !stable {
        if !checkpoint && (sink != point || state.utxo_commitment.hash() != header.utxo_commitment) {
            return Err("unbound unstable QuHash consensus".into());
        }
        return Ok(());
    }
    let cursor = BlockQueueStore::new(db.clone(), CachePolicy::Empty).block_cursor(sink).map_err(error)?;
    if cursor.frame_count > cursor.next_seq
        || kaspa_quhash::wire::open_cursor(&kaspa_quhash::wire::encode_metadata(&cursor), header.utxo_commitment).is_none()
    {
        return Err("invalid QuHash sink cursor".into());
    }
    if cursor.frame_count != 0 {
        let active = ActiveFrameStore::new(db.clone(), CachePolicy::Empty);
        let frames = FrameDataStore::new(db.clone(), CachePolicy::Empty);
        let last = cursor.next_seq - 1;
        for seq in [cursor.first_seq(), last] {
            let tail = active.active_tail(seq).map_err(error)?;
            let frame = frames.frame(seq, tail).map_err(error)?;
            quhash_import::verify_frame(&frame, tail).map_err(error)?;
            if (seq == last && tail != cursor.tail_hash)
                || (seq == cursor.first_seq() && (frame.prev_tail() != cursor.head_hash || cursor.skip >= frame.events().len() as u64))
            {
                return Err("incomplete QuHash active frame boundary".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ConsensusEntry, Key, bind_instance, configure_consensus_db};
    use kaspa_consensus_core::config::params::PqProfile;
    use kaspa_database::prelude::ConnBuilder;

    #[test]
    fn rejects_mismatched_profile_before_writing_marker() {
        let dir = tempfile::tempdir().unwrap();
        let params = PqProfile::Testnet3.params();
        let builder = ConnBuilder::default().with_db_path(dir.path().join("consensus-001")).with_files_limit(10);
        let db = configure_consensus_db(builder, &params, true).try_build().unwrap();
        let entry = ConsensusEntry::new(1, "consensus-001".into(), 11);
        let pilot = PqProfile::Testnet2.params();
        let mut wrong_network = params.clone();
        wrong_network.net = pilot.net;
        let mut wrong_genesis = params.clone();
        wrong_genesis.genesis = pilot.genesis.clone();
        let mut missing_chain = params.clone();
        missing_chain.pq_chain_id = None;
        for invalid in [pilot, wrong_network, wrong_genesis, missing_chain] {
            assert!(bind_instance(&db, &entry, &invalid, true).is_err());
            assert!(db.get(Key::QuHashInstanceMarker.as_ref()).unwrap().is_none());
        }
        bind_instance(&db, &entry, &params, true).unwrap();
        bind_instance(&db, &entry, &params, false).unwrap();
    }
}
