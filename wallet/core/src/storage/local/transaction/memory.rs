//! Session-local transaction history for resident wallets.

use crate::imports::*;
use crate::storage::interface::{StorageStream, TransactionRangeResult};
use std::{cmp::Reverse, ops::Range};

type Records = HashMap<TransactionId, Arc<TransactionRecord>>;

#[derive(Default)]
pub(in crate::storage::local) struct TransactionStore {
    records: Mutex<HashMap<(Binding, NetworkId), Records>>,
}

impl TransactionStore {
    fn history(&self, binding: &Binding, network_id: &NetworkId, filter: Option<&[TransactionKind]>) -> Vec<Arc<TransactionRecord>> {
        let mut history = self
            .records
            .lock()
            .unwrap()
            .get(&(binding.clone(), *network_id))
            .into_iter()
            .flat_map(Records::values)
            .filter(|record| filter.is_none_or(|kinds| kinds.contains(&record.kind())))
            .cloned()
            .collect::<Vec<_>>();
        history.sort_unstable_by_key(|record| Reverse((record.unixtime_msec(), record.block_daa_score(), *record.id())));
        history
    }

    fn annotate(
        &self,
        binding: &Binding,
        network_id: &NetworkId,
        id: TransactionId,
        update: impl FnOnce(&mut TransactionRecord),
    ) -> Result<()> {
        let mut records = self.records.lock().unwrap();
        let record =
            records.get_mut(&(binding.clone(), *network_id)).and_then(|history| history.get_mut(&id)).ok_or(Error::NoRecordsFound)?;
        update(Arc::make_mut(record));
        Ok(())
    }
}

#[async_trait]
impl TransactionRecordStore for TransactionStore {
    async fn transaction_id_iter(&self, binding: &Binding, network_id: &NetworkId) -> Result<StorageStream<Arc<TransactionId>>> {
        let history = self.history(binding, network_id, None);
        Ok(Box::pin(futures::stream::iter(history.into_iter().map(|record| Ok(Arc::new(*record.id()))))))
    }

    async fn transaction_data_iter(&self, binding: &Binding, network_id: &NetworkId) -> Result<StorageStream<Arc<TransactionRecord>>> {
        Ok(Box::pin(futures::stream::iter(self.history(binding, network_id, None).into_iter().map(Ok))))
    }

    async fn load_single(&self, binding: &Binding, network_id: &NetworkId, id: &TransactionId) -> Result<Arc<TransactionRecord>> {
        self.records
            .lock()
            .unwrap()
            .get(&(binding.clone(), *network_id))
            .and_then(|history| history.get(id))
            .cloned()
            .ok_or(Error::NoRecordsFound)
    }

    async fn load_multiple(
        &self,
        binding: &Binding,
        network_id: &NetworkId,
        ids: &[TransactionId],
    ) -> Result<Vec<Arc<TransactionRecord>>> {
        Ok(self
            .records
            .lock()
            .unwrap()
            .get(&(binding.clone(), *network_id))
            .map(|history| ids.iter().filter_map(|id| history.get(id).cloned()).collect())
            .unwrap_or_default())
    }

    async fn load_range(
        &self,
        binding: &Binding,
        network_id: &NetworkId,
        filter: Option<Vec<TransactionKind>>,
        range: Range<usize>,
    ) -> Result<TransactionRangeResult> {
        let history = self.history(binding, network_id, filter.as_deref());
        let total = history.len() as u64;
        let transactions = history.into_iter().skip(range.start).take(range.len()).collect();
        Ok(TransactionRangeResult { transactions, total })
    }

    async fn store(&self, transaction_records: &[&TransactionRecord]) -> Result<()> {
        let mut records = self.records.lock().unwrap();
        for &record in transaction_records {
            records
                .entry((record.binding().clone(), *record.network_id()))
                .or_default()
                .insert(*record.id(), Arc::new(record.clone()));
        }
        Ok(())
    }

    async fn remove(&self, binding: &Binding, network_id: &NetworkId, ids: &[&TransactionId]) -> Result<()> {
        let mut records = self.records.lock().unwrap();
        if let Some(history) = records.get_mut(&(binding.clone(), *network_id)) {
            for id in ids {
                history.remove(*id);
            }
        }
        Ok(())
    }

    async fn store_transaction_note(
        &self,
        binding: &Binding,
        network_id: &NetworkId,
        id: TransactionId,
        note: Option<String>,
    ) -> Result<()> {
        self.annotate(binding, network_id, id, |record| record.note = note)
    }

    async fn store_transaction_metadata(
        &self,
        binding: &Binding,
        network_id: &NetworkId,
        id: TransactionId,
        metadata: Option<String>,
    ) -> Result<()> {
        self.annotate(binding, network_id, id, |record| record.metadata = metadata)
    }
}
