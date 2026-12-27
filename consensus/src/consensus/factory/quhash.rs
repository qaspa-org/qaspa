//! Fresh-only QuHash v1 instance format. Schema 6 still describes the management
//! database, never an instruction to convert an old consensus database.
use super::ConsensusEntry;
use crate::model::stores::quhash::SpendSetStore;
use kaspa_consensus_core::config::params::Params;
use kaspa_database::{
    prelude::{ConnBuilder, DB},
    registry::DatabaseStorePrefixes as Key,
};

pub(crate) fn configure_consensus_db<P, const STATS: bool, S, F>(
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
