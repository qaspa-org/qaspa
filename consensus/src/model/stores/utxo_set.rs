use kaspa_consensus_core::{
    tx::{TransactionIndexType, TransactionOutpoint, UtxoEntry},
    utxo::{
        utxo_diff::{ImmutableUtxoDiff, UtxoDiff},
        utxo_view::UtxoView,
    },
};
use kaspa_database::prelude::DB;
use kaspa_database::prelude::StoreResultExt;
use kaspa_database::prelude::{BatchDbWriter, CachedDbAccess, DirectDbWriter};
use kaspa_database::prelude::{CachePolicy, DbDecode, StoreError, StoreResult};
use kaspa_hashes::Hash;
use rocksdb::{Direction, IteratorMode, PrefixRange, ReadOptions, WriteBatch};
use std::{error::Error, fmt::Display, sync::Arc};

type UtxoCollectionIterator<'a> = Box<dyn Iterator<Item = Result<(TransactionOutpoint, UtxoEntry), Box<dyn Error>>> + 'a>;

pub trait UtxoSetStoreReader {
    fn get(&self, outpoint: &TransactionOutpoint) -> Result<Arc<UtxoEntry>, StoreError>;
    fn seek_iterator(&self, from_outpoint: Option<TransactionOutpoint>, limit: usize, skip_first: bool) -> UtxoCollectionIterator<'_>;
}

pub trait UtxoSetStore: UtxoSetStoreReader {
    /// Updates the store according to the UTXO diff -- adding and deleting entries correspondingly.
    /// Note we define `self` as `mut` in order to require write access even though the compiler does not require it.
    /// This is because concurrent readers can interfere with cache consistency.  
    fn write_diff(&mut self, utxo_diff: &UtxoDiff) -> Result<(), StoreError>;
    fn write_many(&mut self, utxos: &[(TransactionOutpoint, UtxoEntry)]) -> Result<(), StoreError>;
}

pub const UTXO_KEY_SIZE: usize = kaspa_hashes::HASH_SIZE + size_of::<TransactionIndexType>();

#[derive(Eq, Hash, PartialEq, Debug, Copy, Clone)]
pub(crate) struct UtxoKey([u8; UTXO_KEY_SIZE]);

impl AsRef<[u8]> for UtxoKey {
    fn as_ref(&self) -> &[u8] {
        // In every practical case a transaction output index needs at most 2 bytes, so the overall
        // DB key structure will be { prefix byte || TX ID (32 bytes) || TX INDEX (2) } = 35 bytes
        // which fit on the smallvec without requiring heap allocation (see key.rs)
        let rposition = self.0[kaspa_hashes::HASH_SIZE..].iter().rposition(|&v| v != 0).unwrap_or(0);
        &self.0[..=kaspa_hashes::HASH_SIZE + rposition]
    }
}

impl TryFrom<&[u8]> for UtxoKey {
    type Error = &'static str;

    fn try_from(slice: &[u8]) -> Result<Self, Self::Error> {
        if UTXO_KEY_SIZE < slice.len() {
            return Err("src slice is too large");
        }
        if slice.len() < kaspa_hashes::HASH_SIZE + 1 {
            return Err("src slice is too short");
        }
        if slice.len() > kaspa_hashes::HASH_SIZE + 1 && slice.last() == Some(&0) {
            return Err("non-canonical compressed UTXO index");
        }
        // If the slice is shorter than HASH len + u32 len then we pad with zeros, effectively
        // implementing the inverse logic of `AsRef`.
        let mut bytes = [0; UTXO_KEY_SIZE];
        bytes[..slice.len()].copy_from_slice(slice);
        Ok(Self(bytes))
    }
}

impl Display for UtxoKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let outpoint: TransactionOutpoint = (*self).into();
        outpoint.fmt(f)
    }
}

impl From<TransactionOutpoint> for UtxoKey {
    fn from(outpoint: TransactionOutpoint) -> Self {
        let mut bytes = [0; UTXO_KEY_SIZE];
        bytes[..kaspa_hashes::HASH_SIZE].copy_from_slice(&outpoint.transaction_id.as_bytes());
        bytes[kaspa_hashes::HASH_SIZE..].copy_from_slice(&outpoint.index.to_le_bytes());
        Self(bytes)
    }
}

impl From<UtxoKey> for TransactionOutpoint {
    fn from(k: UtxoKey) -> Self {
        let transaction_id = Hash::from_slice(&k.0[..kaspa_hashes::HASH_SIZE]);
        let index = TransactionIndexType::from_le_bytes(
            <[u8; size_of::<TransactionIndexType>()]>::try_from(&k.0[kaspa_hashes::HASH_SIZE..]).expect("expecting index size"),
        );
        Self::new(transaction_id, index)
    }
}

#[derive(Clone)]
pub struct DbUtxoSetStore {
    db: Arc<DB>,
    prefix: Vec<u8>,
    access: CachedDbAccess<UtxoKey, Arc<UtxoEntry>>,
}

impl DbUtxoSetStore {
    pub fn new(db: Arc<DB>, cache_policy: CachePolicy, prefix: Vec<u8>) -> Self {
        Self { db: Arc::clone(&db), access: CachedDbAccess::new(db, cache_policy, prefix.clone()), prefix }
    }

    pub fn clone_with_new_cache(&self, cache_policy: CachePolicy) -> Self {
        Self::new(Arc::clone(&self.db), cache_policy, self.prefix.clone())
    }

    pub fn stage_write_diff_batch(&self, batch: &mut WriteBatch, utxo_diff: &impl ImmutableUtxoDiff) -> StoreResult<()> {
        for outpoint in utxo_diff.removed().keys() {
            self.access.stage_delete(batch, (*outpoint).into())?;
        }
        for (outpoint, entry) in utxo_diff.added().iter() {
            self.access.stage_write(batch, (*outpoint).into(), Arc::new(entry.clone()))?;
        }
        Ok(())
    }

    /// Call after the staged diff commits under the UTXO write guard.
    pub fn invalidate_diff(&self, diff: &impl ImmutableUtxoDiff) {
        for outpoint in diff.removed().keys().chain(diff.added().keys()) {
            self.access.invalidate_key((*outpoint).into());
        }
    }

    pub fn invalidate_cache(&self) {
        self.access.invalidate_cache();
    }

    /// See comment at [`UtxoSetStore::write_diff`]
    pub fn write_diff_batch(&mut self, batch: &mut WriteBatch, utxo_diff: &impl ImmutableUtxoDiff) -> Result<(), StoreError> {
        let mut writer = BatchDbWriter::new(batch);
        self.access.delete_many(&mut writer, &mut utxo_diff.removed().keys().map(|o| (*o).into()))?;
        self.access.write_many(&mut writer, &mut utxo_diff.added().iter().map(|(o, e)| ((*o).into(), Arc::new(e.clone()))))?;
        Ok(())
    }

    pub fn iterator(&self) -> impl Iterator<Item = Result<(TransactionOutpoint, Arc<UtxoEntry>), Box<dyn Error>>> + '_ {
        self.access.iterator().map(|iter_result| match iter_result {
            Ok((key_bytes, utxo_entry)) => match UtxoKey::try_from(key_bytes.as_ref()) {
                Ok(utxo_key) => {
                    let outpoint: TransactionOutpoint = utxo_key.into();
                    Ok((outpoint, utxo_entry))
                }
                Err(e) => Err(e.into()),
            },
            Err(e) => Err(e),
        })
    }

    /// Scan by outpoint prefix, resuming strictly after the last full key of the previous batch.
    pub(crate) fn outpoint_range(
        &self,
        start_outpoint_prefix: Hash,
        end_outpoint_prefix: Option<Hash>,
        after: Option<TransactionOutpoint>,
    ) -> impl Iterator<Item = StoreResult<(TransactionOutpoint, UtxoEntry)>> + '_ {
        let mut start = self.prefix.clone();
        if let Some(outpoint) = after {
            start.extend_from_slice(UtxoKey::from(outpoint).as_ref());
            // Seeking past the exact key must still include longer keys with the same prefix.
            start.push(0);
            if outpoint.transaction_id.as_bytes() < start_outpoint_prefix.as_bytes() {
                start.truncate(self.prefix.len());
                start.extend_from_slice(&start_outpoint_prefix.as_bytes());
            }
        } else {
            start.extend_from_slice(&start_outpoint_prefix.as_bytes());
        }
        let mut opts = ReadOptions::default();
        if let Some(end_prefix) = end_outpoint_prefix {
            let mut end = self.prefix.clone();
            end.extend_from_slice(&end_prefix.as_bytes());
            opts.set_iterate_upper_bound(end);
        } else {
            opts.set_iterate_range(PrefixRange(self.prefix.as_slice()));
        }
        opts.fill_cache(false);
        let prefix_len = self.prefix.len();
        self.db.iterator_opt(IteratorMode::From(&start, Direction::Forward), opts).map(move |res| {
            let (key, entry) = res?;
            let outpoint = UtxoKey::try_from(&key[prefix_len..]).map_err(|e| StoreError::DataInconsistency(e.into()))?.into();
            Ok((outpoint, UtxoEntry::decode(&entry)?))
        })
    }

    /// Only stages deletion. Invalidate under the write guard after DB commit.
    pub(crate) fn clear_batch(&mut self, batch: &mut WriteBatch) -> StoreResult<()> {
        self.access.stage_delete_all(batch)
    }

    /// Commit verified records and their import checkpoint in the same batch.
    pub(crate) fn write_many_batch<'a>(
        &mut self,
        batch: &mut WriteBatch,
        records: impl Iterator<Item = &'a (TransactionOutpoint, UtxoEntry)>,
    ) -> StoreResult<()> {
        for (outpoint, entry) in records {
            self.access.stage_write(batch, (*outpoint).into(), Arc::new(entry.clone()))?;
        }
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), StoreError> {
        self.access.delete_all(DirectDbWriter::new(&self.db))
    }

    /// Write directly from an iterator and do not cache any data. NOTE: this action also clears the cache
    pub fn write_from_iterator_without_cache(
        &mut self,
        utxos: impl IntoIterator<Item = (TransactionOutpoint, Arc<UtxoEntry>)>,
    ) -> Result<(), StoreError> {
        let mut writer = DirectDbWriter::new(&self.db);
        self.access.write_many_without_cache(&mut writer, &mut utxos.into_iter().map(|(o, e)| (o.into(), e)))?;
        Ok(())
    }
}

impl UtxoView for DbUtxoSetStore {
    fn get(&self, outpoint: &TransactionOutpoint) -> Option<UtxoEntry> {
        UtxoSetStoreReader::get(self, outpoint).map(|v| v.as_ref().clone()).optional().unwrap()
    }
}

impl UtxoSetStoreReader for DbUtxoSetStore {
    fn get(&self, outpoint: &TransactionOutpoint) -> Result<Arc<UtxoEntry>, StoreError> {
        self.access.read((*outpoint).into())
    }

    fn seek_iterator(&self, from_outpoint: Option<TransactionOutpoint>, limit: usize, skip_first: bool) -> UtxoCollectionIterator<'_> {
        let seek_key = from_outpoint.map(UtxoKey::from);
        Box::new(self.access.seek_iterator(None, seek_key, limit, skip_first).map(|res| {
            let (key, entry) = res?;
            let outpoint: TransactionOutpoint = UtxoKey::try_from(key.as_ref())?.into();
            Ok((outpoint, UtxoEntry::clone(&entry)))
        }))
    }
}

impl UtxoSetStore for DbUtxoSetStore {
    fn write_diff(&mut self, utxo_diff: &UtxoDiff) -> Result<(), StoreError> {
        let mut writer = DirectDbWriter::new(&self.db);
        self.access.delete_many(&mut writer, &mut utxo_diff.removed().keys().map(|o| (*o).into()))?;
        self.access.write_many(&mut writer, &mut utxo_diff.added().iter().map(|(o, e)| ((*o).into(), Arc::new(e.clone()))))?;
        Ok(())
    }

    fn write_many(&mut self, utxos: &[(TransactionOutpoint, UtxoEntry)]) -> Result<(), StoreError> {
        let mut writer = DirectDbWriter::new(&self.db);
        self.access.write_many(&mut writer, &mut utxos.iter().map(|(o, e)| ((*o).into(), Arc::new(e.clone()))))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use itertools::Itertools;

    #[test]
    fn test_utxo_key_conversion() {
        let tx_id = 2345.into();
        [300u32, 1, u8::MAX as u32, u16::MAX as u32, u32::MAX - 10].into_iter().for_each(|index| {
            let outpoint = TransactionOutpoint::new(tx_id, index);
            let key: UtxoKey = outpoint.into();
            let bytes = key.as_ref().to_vec();
            assert_eq!(key, bytes.as_slice().try_into().unwrap());
            assert_eq!(outpoint, key.into());
            assert_eq!(key.0.to_vec(), tx_id.as_bytes().iter().copied().chain(index.to_le_bytes().iter().copied()).collect_vec());
        });
    }
    #[test]
    fn compressed_key_resume_preserves_prefix_extensions_and_respects_the_end() {
        use kaspa_database::{create_temp_db, prelude::ConnBuilder};
        let (_guard, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let mut store = DbUtxoSetStore::new(db.clone(), CachePolicy::Count(4), vec![27]);
        let tx = Hash::from_bytes([0xfe; 32]);
        let end = Hash::from_bytes([0xff; 32]);
        let indices = [0u32, 65536, 256, 1, 65537, 255];
        let records = indices
            .into_iter()
            .map(|i| (TransactionOutpoint::new(tx, i), UtxoEntry::default()))
            .chain([(TransactionOutpoint::new(end, 0), UtxoEntry::default())])
            .collect_vec();
        let mut batch = WriteBatch::default();
        store.write_many_batch(&mut batch, records.iter()).unwrap();
        assert!(store.outpoint_range(tx, None, None).next().is_none());
        db.write(batch).unwrap();
        store.invalidate_cache();
        let range = |after, end| store.outpoint_range(tx, end, after).map(|r| r.unwrap().0.index).collect_vec();
        assert_eq!(range(None, Some(end)), indices);
        for (offset, (outpoint, _)) in records[..6].iter().enumerate() {
            let raw = UtxoKey::from(*outpoint);
            assert!(db.get([&[27][..], raw.as_ref()].concat()).unwrap().is_some());
            assert_eq!(range(Some(*outpoint), Some(end)), indices[offset + 1..]);
        }
        assert_eq!(range(Some(records[5].0), None), [0]);
        assert_eq!(range(None, None).len(), 7);
        // Non-minimal physical keys must not decode to a second copy of a record.
        let bad = [&[27][..], &tx.as_bytes(), &[0, 0]].concat();
        db.put(bad, bincode::serialize(&UtxoEntry::default()).unwrap()).unwrap();
        assert!(store.outpoint_range(tx, Some(end), None).nth(1).unwrap().is_err());
        assert!(store.seek_iterator(None, 10, false).nth(1).unwrap().is_err());
    }
}
