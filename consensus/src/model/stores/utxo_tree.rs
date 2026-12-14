//! One derived immutable-node index with durable root ownership. No monetary map or
//! mutable read cache is introduced. Tree mutations are serialized last in the caller's
//! existing lock order and share its actual RocksDB batch.

use kaspa_consensus_core::utxo::state_commitment::{PreparedTreeUpdate, TreeNode, TreeRoot, empty_node_hash};
use kaspa_database::{
    prelude::{DB, StoreError, StoreResult},
    registry::DatabaseStorePrefixes,
};
use kaspa_hashes::{Hash, HasherBase, QaspaVirtualStateT32Hash};
use parking_lot::{Mutex, MutexGuard};
use rocksdb::{Direction, IteratorMode, ReadOptions, WriteBatch};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

const NODE: u8 = 1;
const ROOT: u8 = 2;
const GC: u8 = 3;
const GC_NEXT: u8 = 4;
/// Bounds each reclamation write batch, not the total amount of outstanding work.
const GC_BATCH_NODES: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TreeRootOwner {
    Block(Hash),
    Virtual,
    Pruning,
    Import,
}

impl TreeRootOwner {
    fn key(self) -> Vec<u8> {
        let mut key = prefix(ROOT);
        match self {
            Self::Block(hash) => {
                key.push(1);
                key.extend_from_slice(hash.as_bytes().as_slice());
            }
            Self::Virtual => key.push(2),
            Self::Pruning => key.push(3),
            Self::Import => key.push(4),
        }
        key
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedTreeRoot {
    pub root: TreeRoot,
    /// Block/pruning/import hash, or the exact serialized virtual-state checkpoint digest.
    pub checkpoint: Hash,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct StoredNode {
    node: TreeNode,
    /// Durable owners plus child edges of every stored branch, including zero-ref branches.
    references: u64,
}

fn prefix(kind: u8) -> Vec<u8> {
    vec![DatabaseStorePrefixes::UtxoTree as u8, kind]
}

fn node_key(hash: Hash) -> Vec<u8> {
    let mut key = prefix(NODE);
    key.extend_from_slice(hash.as_bytes().as_slice());
    key
}

fn gc_key(sequence: u64) -> Vec<u8> {
    let mut key = prefix(GC);
    key.extend_from_slice(&sequence.to_be_bytes());
    key
}

fn inconsistent(message: impl Into<String>) -> StoreError {
    StoreError::DataInconsistency(message.into())
}

/// Local database checkpoint only; consensus T32 record/root encoding does not use bincode.
pub fn virtual_state_checkpoint(serialized: &[u8]) -> Hash {
    let mut hasher = QaspaVirtualStateT32Hash::new();
    hasher.update(serialized);
    hasher.finalize()
}

fn encode_put(batch: &mut WriteBatch, key: impl AsRef<[u8]>, value: &impl Serialize) -> StoreResult<()> {
    batch.put(key, bincode::serialize(value)?);
    Ok(())
}

pub struct DbUtxoTreeStore {
    db: Arc<DB>,
    writer: Mutex<()>,
}

impl DbUtxoTreeStore {
    pub fn new(db: Arc<DB>) -> Self {
        Self { db, writer: Mutex::new(()) }
    }

    fn read<T: DeserializeOwned>(&self, key: impl AsRef<[u8]>) -> StoreResult<Option<T>> {
        self.db.get_pinned(key)?.map(|value| bincode::deserialize(&value).map_err(Into::into)).transpose()
    }

    fn stored_node(&self, hash: Hash) -> StoreResult<StoredNode> {
        let stored: StoredNode = self.read(node_key(hash))?.ok_or_else(|| inconsistent(format!("missing T32 node {hash}")))?;
        if !stored.node.has_valid_shape() || stored.node.hash() != hash {
            return Err(inconsistent(format!("inconsistent T32 node {hash}")));
        }
        Ok(stored)
    }

    /// Caller must keep the existing consensus/pruning lifetime for the root it traverses.
    pub fn node(&self, hash: Hash) -> StoreResult<TreeNode> {
        Ok(self.stored_node(hash)?.node)
    }

    pub fn root(&self, owner: TreeRootOwner) -> StoreResult<Option<OwnedTreeRoot>> {
        let record: Option<OwnedTreeRoot> = self.read(owner.key())?;
        if let Some(record) = record {
            if !record.root.has_valid_empty_encoding() {
                return Err(inconsistent("inconsistent T32 owner root encoding"));
            }
            if record.root.records != 0 && self.stored_node(record.root.node)?.references == 0 {
                return Err(inconsistent("T32 owner refers to an unowned root"));
            }
            if matches!(owner, TreeRootOwner::Block(hash) if record.checkpoint != hash) {
                return Err(inconsistent("T32 block owner checkpoint mismatch"));
            }
        }
        Ok(record)
    }

    pub fn required_root(&self, owner: TreeRootOwner, checkpoint: Hash) -> StoreResult<TreeRoot> {
        let record = self.root(owner)?.ok_or_else(|| inconsistent("required T32 root owner is missing"))?;
        if record.checkpoint != checkpoint {
            return Err(inconsistent("T32 root owner checkpoint mismatch"));
        }
        Ok(record.root)
    }

    /// Read the exact persisted bytes and their side root under the same writer guard.
    /// Re-serializing a decoded state is incorrect because its hash-map order can differ.
    pub fn checkpointed_virtual_state(&self) -> StoreResult<Option<(Vec<u8>, TreeRoot)>> {
        let _guard = self.writer.lock();
        match self.db.get(DatabaseStorePrefixes::VirtualState)? {
            Some(bytes) => {
                let root = self.required_root(TreeRootOwner::Virtual, virtual_state_checkpoint(&bytes))?;
                Ok(Some((bytes, root)))
            }
            None => {
                if self.root(TreeRootOwner::Virtual)?.is_some() {
                    return Err(inconsistent("T32 virtual root exists without serialized virtual state"));
                }
                Ok(None)
            }
        }
    }

    /// Owns the caller's batch. The guard is acquired after all other required store guards.
    /// Pending durable reclamation is drained before another mutation can add more debt.
    pub fn transaction(&self, batch: WriteBatch) -> StoreResult<TreeWriteTransaction<'_>> {
        self.locked_transaction(batch, true)
    }

    fn locked_transaction(&self, batch: WriteBatch, drain: bool) -> StoreResult<TreeWriteTransaction<'_>> {
        let guard = self.writer.lock();
        if drain {
            self.drain_garbage()?;
        }
        Ok(TreeWriteTransaction { store: self, _guard: guard, batch, nodes: HashMap::new(), owners: HashMap::new() })
    }

    /// Commit one block's pruning data and owner removal without draining GC under
    /// the exclusive pruning guard. The caller drains pending work outside that
    /// guard before pruning another block. Other mutations still drain first.
    pub(crate) fn prune_block(&self, batch: WriteBatch, block: Hash) -> StoreResult<bool> {
        let mut transaction = self.locked_transaction(batch, false)?;
        transaction.remove_root(TreeRootOwner::Block(block))?;
        let pending = !self.queue(1)?.is_empty() || transaction.nodes.values().any(|node| node.references == 0);
        transaction.persist()?;
        Ok(pending)
    }

    /// A single durable batch, releasing the tree writer before returning.
    pub(crate) fn collect_garbage_batch(&self) -> StoreResult<Option<usize>> {
        let _guard = self.writer.lock();
        self.reclaim_batch()
    }

    /// Startup/maintenance drains all pending work before publishing state.
    pub fn collect_garbage(&self) -> StoreResult<usize> {
        let _guard = self.writer.lock();
        self.drain_garbage()
    }

    fn queue(&self, limit: usize) -> StoreResult<Vec<(Box<[u8]>, Hash)>> {
        let prefix = prefix(GC);
        let mut options = ReadOptions::default();
        options.set_iterate_range(rocksdb::PrefixRange(prefix.as_slice()));
        self.db
            .iterator_opt(IteratorMode::From(&prefix, Direction::Forward), options)
            .take(limit)
            .map(|item| {
                let (key, value) = item?;
                if key.len() != 10 || value.len() != 32 {
                    return Err(inconsistent("invalid T32 reclamation record"));
                }
                let hash = Hash::from_bytes(value.as_ref().try_into().map_err(|_| inconsistent("invalid T32 reclamation digest"))?);
                Ok((key, hash))
            })
            .collect()
    }

    fn enqueue(&self, batch: &mut WriteBatch, hashes: impl Iterator<Item = Hash>) -> StoreResult<()> {
        let mut hashes = hashes.peekable();
        if hashes.peek().is_none() {
            return Ok(());
        }
        let mut sequence: u64 = self.read(prefix(GC_NEXT))?.unwrap_or(0);
        for hash in hashes {
            let next = sequence.checked_add(1).ok_or_else(|| inconsistent("T32 reclamation sequence overflow"))?;
            batch.put(gc_key(sequence), hash.as_bytes());
            sequence = next;
        }
        encode_put(batch, prefix(GC_NEXT), &sequence)
    }

    fn drain_garbage(&self) -> StoreResult<usize> {
        let mut reclaimed = 0usize;
        while let Some(count) = self.reclaim_batch()? {
            reclaimed = reclaimed.checked_add(count).ok_or_else(|| inconsistent("T32 reclamation count overflow"))?;
        }
        Ok(reclaimed)
    }

    /// The caller holds the writer guard. Process the durable queue first, then
    /// newly retired children in the same bounded atomic batch. Persist any
    /// remaining zero-reference nodes in the durable queue before returning.
    fn reclaim_batch(&self) -> StoreResult<Option<usize>> {
        let queued = self.queue(GC_BATCH_NODES)?;
        if queued.is_empty() {
            return Ok(None);
        }
        let mut batch = WriteBatch::default();
        let mut pending = VecDeque::new();
        for (key, hash) in queued {
            batch.delete(key);
            pending.push_back(hash);
        }

        let mut reclaimed = 0usize;
        let mut nodes: HashMap<Hash, Option<StoredNode>> = HashMap::new();
        // FIFO ensures every removed durable queue entry is considered before
        // the bound. Descendants beyond the bound remain durable below.
        for _ in 0..GC_BATCH_NODES {
            let Some(hash) = pending.pop_front() else { break };
            let current = match nodes.get(&hash) {
                Some(value) => value.clone(),
                None => self.read(node_key(hash))?,
            };
            let Some(stored) = current else { continue };
            if stored.references != 0 {
                continue; // A root reused this immutable node before its queued deletion.
            }
            if stored.node.hash() != hash || !stored.node.has_valid_shape() {
                return Err(inconsistent("invalid T32 node during reclamation"));
            }
            nodes.insert(hash, None);
            reclaimed += 1;
            if let Some(children) = stored.node.children() {
                for child in children {
                    let mut stored = match nodes.get(&child) {
                        Some(Some(value)) => value.clone(),
                        Some(None) => return Err(inconsistent("T32 reclaimed child still has a parent")),
                        None => self.stored_node(child)?,
                    };
                    stored.references =
                        stored.references.checked_sub(1).ok_or_else(|| inconsistent("T32 child reference underflow"))?;
                    if stored.references == 0 {
                        pending.push_back(child);
                    }
                    nodes.insert(child, Some(stored));
                }
            }
        }
        self.enqueue(
            &mut batch,
            nodes.iter().filter_map(|(hash, node)| node.as_ref().filter(|node| node.references == 0).map(|_| *hash)),
        )?;
        for (hash, node) in nodes {
            match node {
                Some(node) => encode_put(&mut batch, node_key(hash), &node)?,
                None => batch.delete(node_key(hash)),
            }
        }
        self.db.write(batch)?;
        Ok(Some(reclaimed))
    }
}

/// Deliberately local to tree ownership: there is no generic transaction callback registry.
/// Dropping a prepared transaction publishes no nodes, owners or cache entries.
pub struct TreeWriteTransaction<'a> {
    store: &'a DbUtxoTreeStore,
    _guard: MutexGuard<'a, ()>,
    batch: WriteBatch,
    nodes: HashMap<Hash, StoredNode>,
    owners: HashMap<TreeRootOwner, Option<OwnedTreeRoot>>,
}

impl TreeWriteTransaction<'_> {
    fn node_mut(&mut self, hash: Hash) -> StoreResult<&mut StoredNode> {
        match self.nodes.entry(hash) {
            std::collections::hash_map::Entry::Occupied(entry) => Ok(entry.into_mut()),
            std::collections::hash_map::Entry::Vacant(entry) => Ok(entry.insert(self.store.stored_node(hash)?)),
        }
    }

    fn change_reference(&mut self, hash: Hash, increment: bool) -> StoreResult<()> {
        if hash == empty_node_hash() {
            return Ok(());
        }
        let node = self.node_mut(hash)?;
        node.references = if increment { node.references.checked_add(1) } else { node.references.checked_sub(1) }
            .ok_or_else(|| inconsistent("T32 reference count overflow or underflow"))?;
        Ok(())
    }

    fn add_nodes(&mut self, update: &PreparedTreeUpdate) -> StoreResult<()> {
        if !update.root.has_valid_empty_encoding() {
            return Err(inconsistent("invalid prepared T32 root"));
        }
        let mut reachable = HashSet::new();
        let mut pending = vec![update.root.node];
        while let Some(hash) = pending.pop() {
            if let Some(node) = update.nodes.get(&hash) {
                if !reachable.insert(hash) {
                    continue;
                }
                if !node.has_valid_shape() || node.hash() != hash {
                    return Err(inconsistent("invalid prepared T32 node"));
                }
                if let Some(children) = node.children() {
                    pending.extend(children);
                }
            }
        }
        if reachable.len() != update.nodes.len() {
            return Err(inconsistent("unreachable nodes in prepared T32 transition"));
        }
        let mut inserted_branches = Vec::new();
        for (hash, node) in &update.nodes {
            let existing = match self.nodes.get(hash) {
                Some(node) => Some(node.clone()),
                None => self.store.read(node_key(*hash))?,
            };
            if let Some(existing) = existing {
                if existing.node != *node {
                    return Err(inconsistent("conflicting content at T32 node digest"));
                }
            } else {
                self.nodes.insert(*hash, StoredNode { node: node.clone(), references: 0 });
                if let Some(children) = node.children() {
                    inserted_branches.push(children);
                }
            }
        }
        // All new nodes exist in the overlay before any branch adds its child references.
        for children in inserted_branches {
            for child in children {
                self.change_reference(child, true)?;
            }
        }
        Ok(())
    }

    pub fn set_root(&mut self, owner: TreeRootOwner, checkpoint: Hash, update: &PreparedTreeUpdate) -> StoreResult<()> {
        if matches!(owner, TreeRootOwner::Block(hash) if hash != checkpoint) {
            return Err(inconsistent("T32 block owner checkpoint mismatch"));
        }
        self.add_nodes(update)?;
        let old = match self.owners.get(&owner) {
            Some(old) => *old,
            None => self.store.root(owner)?,
        };
        if old.map(|old| old.root.node) != Some(update.root.node) {
            self.change_reference(update.root.node, true)?;
            if let Some(old) = old {
                self.change_reference(old.root.node, false)?;
            }
        }
        self.owners.insert(owner, Some(OwnedTreeRoot { root: update.root, checkpoint }));
        Ok(())
    }

    pub fn remove_root(&mut self, owner: TreeRootOwner) -> StoreResult<()> {
        let old = match self.owners.get(&owner) {
            Some(old) => *old,
            None => self.store.root(owner)?,
        };
        if let Some(old) = old {
            self.change_reference(old.root.node, false)?;
        }
        self.owners.insert(owner, None);
        Ok(())
    }

    fn persist(&mut self) -> StoreResult<()> {
        self.store.enqueue(&mut self.batch, self.nodes.iter().filter_map(|(hash, node)| (node.references == 0).then_some(*hash)))?;
        for (hash, node) in &self.nodes {
            encode_put(&mut self.batch, node_key(*hash), node)?;
        }
        for (owner, root) in &self.owners {
            match root {
                Some(root) => encode_put(&mut self.batch, owner.key(), root)?,
                None => self.batch.delete(owner.key()),
            }
        }
        self.store.db.write(std::mem::take(&mut self.batch))?;
        Ok(())
    }

    pub fn commit(mut self) -> StoreResult<()> {
        self.persist()?;
        // The transition is already durable. Publish success to the caller even
        // when GC fails; the queue is durable and the next ordinary mutation
        // (or startup) must drain it successfully before publishing new state.
        if let Err(error) = self.store.drain_garbage() {
            kaspa_core::error!("committed T32 transition; reclamation remains pending: {}", error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::{
        tx::{ScriptPublicKey, TransactionOutpoint, UtxoEntry, scriptvec},
        utxo::{
            state_commitment::{prepare_update, root_from_sorted_entries},
            utxo_diff::UtxoDiff,
        },
    };
    use kaspa_database::{create_temp_db, prelude::ConnBuilder, utils::get_kaspa_tempdir};
    use std::convert::Infallible;

    fn record(index: u32) -> (TransactionOutpoint, UtxoEntry) {
        (
            TransactionOutpoint::new(Hash::from_bytes([11; 32]), index),
            UtxoEntry::new(u64::from(index) + 1, ScriptPublicKey::new(0, scriptvec![81]), 9, false),
        )
    }

    fn update(
        store: &DbUtxoTreeStore,
        root: TreeRoot,
        add: impl Iterator<Item = (TransactionOutpoint, UtxoEntry)>,
    ) -> PreparedTreeUpdate {
        prepare_update(root, &UtxoDiff::new(add.collect(), HashMap::new()), |hash| store.node(hash)).unwrap()
    }

    fn inventory(store: &DbUtxoTreeStore) -> HashMap<Hash, StoredNode> {
        let prefix = prefix(NODE);
        let mut options = ReadOptions::default();
        options.set_iterate_range(rocksdb::PrefixRange(prefix.as_slice()));
        store
            .db
            .iterator_opt(IteratorMode::From(&prefix, Direction::Forward), options)
            .map(|item| {
                let (key, value) = item.unwrap();
                (Hash::from_bytes(key[2..].try_into().unwrap()), bincode::deserialize(&value).unwrap())
            })
            .collect()
    }

    fn assert_owned_graph(store: &DbUtxoTreeStore, owners: &[TreeRootOwner]) -> usize {
        let nodes = inventory(store);
        let mut incoming: HashMap<Hash, u64> = HashMap::new();
        let mut reachable = HashSet::new();
        let mut pending = Vec::new();
        for owner in owners {
            let root = store.root(*owner).unwrap().unwrap().root;
            if root.records != 0 {
                *incoming.entry(root.node).or_default() += 1;
                pending.push(root.node);
            }
        }
        for node in nodes.values() {
            if let Some(children) = node.node.children() {
                for child in children {
                    *incoming.entry(child).or_default() += 1;
                }
            }
        }
        while let Some(hash) = pending.pop() {
            if reachable.insert(hash) {
                let node = nodes.get(&hash).unwrap();
                assert_eq!(node.node.hash(), hash);
                if let Some(children) = node.node.children() {
                    pending.extend(children);
                }
            }
        }
        assert_eq!(reachable.len(), nodes.len(), "unreachable nodes must not accumulate after commit");
        for (hash, node) in &nodes {
            assert_eq!(Some(&node.references), incoming.get(hash));
            assert!(node.references > 0);
        }
        assert!(store.queue(1).unwrap().is_empty());
        nodes.len()
    }

    #[test]
    fn discarded_and_failed_batches_publish_neither_owners_nor_nodes() {
        let directory = get_kaspa_tempdir();
        let path = directory.path().to_owned();
        let root;
        {
            let db = ConnBuilder::default().with_files_limit(10).with_db_path(path.clone()).build().unwrap();
            let store = DbUtxoTreeStore::new(db.clone());
            let prepared = update(&store, TreeRoot::empty(), [record(1), record(256)].into_iter());
            root = prepared.root;
            let mut batch = WriteBatch::default();
            batch.put(b"t32-atomic-marker", [1]);
            let mut discarded = store.transaction(batch).unwrap();
            discarded.set_root(TreeRootOwner::Virtual, 1.into(), &prepared).unwrap();
            assert!(store.root(TreeRootOwner::Virtual).unwrap().is_none());
            assert!(inventory(&store).is_empty());
            drop(discarded);
            assert!(db.get(b"t32-atomic-marker").unwrap().is_none());

            let mut batch = WriteBatch::default();
            batch.put(b"t32-atomic-marker", [2]);
            let mut transaction = store.transaction(batch).unwrap();
            transaction.set_root(TreeRootOwner::Virtual, 2.into(), &prepared).unwrap();
            transaction.commit().unwrap();
            assert_eq!(store.required_root(TreeRootOwner::Virtual, 2.into()).unwrap(), root);
            assert_eq!(db.get(b"t32-atomic-marker").unwrap().unwrap(), vec![2]);
            assert_eq!(assert_owned_graph(&store, &[TreeRootOwner::Virtual]), 3);
        }
        let inner =
            rocksdb::DBWithThreadMode::<rocksdb::MultiThreaded>::open_for_read_only(&rocksdb::Options::default(), &path, false)
                .unwrap();
        let db = Arc::new(DB::new(inner, kaspa_utils::fd_budget::acquire_guard(10).unwrap()));
        let store = DbUtxoTreeStore::new(db.clone());
        let prepared = update(&store, root, [record(65536)].into_iter());
        let mut batch = WriteBatch::default();
        batch.put(b"t32-atomic-marker", [3]);
        let mut transaction = store.transaction(batch).unwrap();
        transaction.set_root(TreeRootOwner::Virtual, 3.into(), &prepared).unwrap();
        assert!(matches!(transaction.commit(), Err(StoreError::DbError(_))));
        assert_eq!(store.required_root(TreeRootOwner::Virtual, 2.into()).unwrap(), root);
        assert_eq!(db.get(b"t32-atomic-marker").unwrap().unwrap(), vec![2]);
        assert_eq!(assert_owned_graph(&store, &[TreeRootOwner::Virtual]), 3);
    }

    #[test]
    fn shared_block_virtual_pruning_roots_release_without_unbounded_history_or_queue() {
        let (_lifetime, db) = create_temp_db!(ConnBuilder::default().with_files_limit(10));
        let store = DbUtxoTreeStore::new(db);
        let mut root = TreeRoot::empty();
        let mut owners = Vec::new();
        for block in 1..=80u32 {
            let prepared = update(&store, root, [record(block)].into_iter());
            root = prepared.root;
            let owner = TreeRootOwner::Block(u64::from(block).into());
            let mut transaction = store.transaction(WriteBatch::default()).unwrap();
            transaction.set_root(owner, u64::from(block).into(), &prepared).unwrap();
            transaction.set_root(TreeRootOwner::Virtual, u64::from(block).into(), &PreparedTreeUpdate::unchanged(root)).unwrap();
            transaction.set_root(TreeRootOwner::Pruning, u64::from(block).into(), &PreparedTreeUpdate::unchanged(root)).unwrap();
            owners.push(owner);
            if owners.len() > 5 {
                transaction.remove_root(owners.remove(0)).unwrap();
            }
            transaction.commit().unwrap();
            let retained = [owners.clone(), vec![TreeRootOwner::Virtual, TreeRootOwner::Pruning]].concat();
            assert_owned_graph(&store, &retained);
        }
        let mut transaction = store.transaction(WriteBatch::default()).unwrap();
        for owner in &owners {
            transaction.remove_root(*owner).unwrap();
        }
        transaction.remove_root(TreeRootOwner::Pruning).unwrap();
        transaction.commit().unwrap();
        assert_eq!(assert_owned_graph(&store, &[TreeRootOwner::Virtual]), 159);
        let mut sorted: Vec<_> = (1..=80).map(record).collect();
        sorted.sort_unstable_by_key(|(point, _)| kaspa_consensus_core::utxo::state_commitment::outpoint_key(point));
        assert_eq!(root, root_from_sorted_entries(sorted.into_iter().map(Ok::<_, Infallible>)).unwrap());
        let mut transaction = store.transaction(WriteBatch::default()).unwrap();
        transaction.remove_root(TreeRootOwner::Virtual).unwrap();
        transaction.commit().unwrap();
        assert_eq!(assert_owned_graph(&store, &[]), 0);
    }

    #[test]
    fn reclamation_batches_cascade_and_persist_remaining_work() {
        for count in [80u32, 600] {
            let directory = get_kaspa_tempdir();
            let path = directory.path().to_owned();
            let total = (2 * count - 1) as usize;
            let first = total.min(GC_BATCH_NODES);
            {
                let db = ConnBuilder::default().with_files_limit(10).with_db_path(path.clone()).build().unwrap();
                let store = DbUtxoTreeStore::new(db);
                let prepared = update(&store, TreeRoot::empty(), (0..count).map(record));
                let mut transaction = store.transaction(WriteBatch::default()).unwrap();
                let owner = TreeRootOwner::Block(7.into());
                transaction.set_root(owner, 7.into(), &prepared).unwrap();
                transaction.commit().unwrap();
                assert_eq!(assert_owned_graph(&store, &[owner]), total);

                let mut batch = WriteBatch::default();
                batch.put(b"t32-pruning-marker", [1]);
                assert!(store.prune_block(batch, 7.into()).unwrap());
                assert!(store.root(owner).unwrap().is_none());
                assert_eq!(store.db.get(b"t32-pruning-marker").unwrap().unwrap(), vec![1]);
                assert_eq!(store.queue(1).unwrap().len(), 1);
                assert_eq!(store.collect_garbage_batch().unwrap(), Some(first));
                assert_eq!(inventory(&store).len(), total - first);
                assert_eq!(store.queue(1).unwrap().is_empty(), total == first);
                // An already removed block still reports outstanding durable debt.
                assert_eq!(store.prune_block(WriteBatch::default(), 7.into()).unwrap(), total > first);
            }
            if total > first {
                let inner = rocksdb::DBWithThreadMode::<rocksdb::MultiThreaded>::open_for_read_only(
                    &rocksdb::Options::default(),
                    &path,
                    false,
                )
                .unwrap();
                let db = Arc::new(DB::new(inner, kaspa_utils::fd_budget::acquire_guard(10).unwrap()));
                let store = DbUtxoTreeStore::new(db);
                assert!(matches!(store.collect_garbage_batch(), Err(StoreError::DbError(_))));
                assert!(store.root(TreeRootOwner::Block(7.into())).unwrap().is_none());
                assert_eq!(store.db.get(b"t32-pruning-marker").unwrap().unwrap(), vec![1]);
                assert_eq!(inventory(&store).len(), total - first);
                assert!(!store.queue(1).unwrap().is_empty());
            }
            // A restart after the partial GC commit must retain every queued
            // descendant; an exhausted small tree needs no extra batch.
            let db = ConnBuilder::default().with_files_limit(10).with_db_path(path).build().unwrap();
            let store = DbUtxoTreeStore::new(db);
            assert_eq!(store.collect_garbage().unwrap(), total - first);
            assert_eq!(assert_owned_graph(&store, &[]), 0);
        }
    }

    #[test]
    fn committed_transition_is_not_rejected_by_reclamation_error() {
        let directory = get_kaspa_tempdir();
        let db = ConnBuilder::default().with_files_limit(10).with_db_path(directory.path().to_owned()).build().unwrap();
        let store = DbUtxoTreeStore::new(db);
        let prepared = update(&store, TreeRoot::empty(), [record(1), record(256)].into_iter());
        let mut transaction = store.transaction(WriteBatch::default()).unwrap();
        transaction.set_root(TreeRootOwner::Import, 7.into(), &prepared).unwrap();
        transaction.commit().unwrap();

        // Deliberately inject an invalid queue record in the durable transition.
        // This forces the subsequent reclamation read to fail, not the commit.
        let mut batch = WriteBatch::default();
        batch.put(gc_key(u64::MAX), [0]);
        batch.put(b"t32-committed-marker", [1]);
        let mut transaction = store.transaction(batch).unwrap();
        transaction.remove_root(TreeRootOwner::Import).unwrap();
        transaction.commit().unwrap();
        assert!(store.root(TreeRootOwner::Import).unwrap().is_none());
        assert_eq!(store.db.get(b"t32-committed-marker").unwrap().unwrap(), vec![1]);
        assert!(matches!(store.transaction(WriteBatch::default()), Err(StoreError::DataInconsistency(_))));

        // Remove only the test's injected fault. Real retirement work must survive.
        let mut repair = WriteBatch::default();
        repair.delete(gc_key(u64::MAX));
        store.db.write(repair).unwrap();
        assert_eq!(store.collect_garbage().unwrap(), 3);
        assert_eq!(assert_owned_graph(&store, &[]), 0);
    }

    #[test]
    fn restart_resumes_large_retired_root_in_bounded_batches_before_another_mutation() {
        let directory = get_kaspa_tempdir();
        let path = directory.path().to_owned();
        {
            let db = ConnBuilder::default().with_files_limit(10).with_db_path(path.clone()).build().unwrap();
            let store = DbUtxoTreeStore::new(db);
            let prepared = update(&store, TreeRoot::empty(), (0..600).map(record));
            let mut transaction = store.transaction(WriteBatch::default()).unwrap();
            transaction.set_root(TreeRootOwner::Import, 7.into(), &prepared).unwrap();
            transaction.commit().unwrap();
            assert_eq!(assert_owned_graph(&store, &[TreeRootOwner::Import]), 1199);
            let mut transaction = store.transaction(WriteBatch::default()).unwrap();
            transaction.remove_root(TreeRootOwner::Import).unwrap();
            // Exercise the real durable commit boundary before the first reclamation batch.
            transaction.persist().unwrap();
            drop(transaction);
            assert!(store.root(TreeRootOwner::Import).unwrap().is_none());
            assert_eq!(store.queue(1).unwrap().len(), 1);
        }
        let db = ConnBuilder::default().with_files_limit(10).with_db_path(path).build().unwrap();
        let store = DbUtxoTreeStore::new(db);
        let transaction = store.transaction(WriteBatch::default()).unwrap();
        assert!(store.queue(1).unwrap().is_empty());
        assert!(inventory(&store).is_empty());
        transaction.commit().unwrap();
    }
}
