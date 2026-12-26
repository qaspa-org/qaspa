use crate::{
    mempool::{
        model::{map::MempoolTransactionCollection, tx::MempoolTransaction},
        tx::Priority,
    },
    model::{TransactionIdSet, owner_txs::GroupedOwnerTransactions, topological_index::TopologicalIndex},
};
use kaspa_consensus_core::tx::{MutableTransaction, TransactionId};
use std::collections::{HashMap, HashSet, VecDeque, hash_set::Iter};

pub(crate) type TransactionsEdges = HashMap<TransactionId, TransactionIdSet>;

pub(crate) trait Pool {
    fn all(&self) -> &MempoolTransactionCollection;

    fn chained(&self) -> &TransactionsEdges;

    fn has(&self, transaction_id: &TransactionId) -> bool {
        self.all().contains_key(transaction_id)
    }

    fn get(&self, transaction_id: &TransactionId) -> Option<&MempoolTransaction> {
        self.all().get(transaction_id)
    }

    /// Returns the number of transactions in the pool
    fn len(&self) -> usize {
        self.all().len()
    }

    /// Returns an index over either high or low priority transaction ids which can
    /// in turn be topologically ordered.
    #[allow(dead_code)]
    fn index(&self, priority: Priority) -> PoolIndex {
        let transactions: TransactionIdSet =
            self.all().iter().filter_map(|(id, tx)| if tx.priority == priority { Some(*id) } else { None }).collect();
        let chained_transactions = transactions
            .iter()
            .filter_map(|id| {
                self.chained()
                    .get(id)
                    .map(|chains| (*id, chains.iter().filter_map(|chain| transactions.get(chain).copied()).collect()))
            })
            .collect();
        PoolIndex::new(transactions, chained_transactions)
    }

    /// Returns the ids of all transactions being parents of `transaction` and existing in the pool.
    fn get_parent_transaction_ids_in_pool(&self, transaction: &MutableTransaction) -> TransactionIdSet {
        let mut parents = HashSet::with_capacity(transaction.tx.inputs.len());
        for input in transaction.tx.inputs.iter() {
            if self.has(&input.previous_outpoint.transaction_id) {
                parents.insert(input.previous_outpoint.transaction_id);
            }
        }
        parents
    }

    /// Returns the ids of all transactions being directly and indirectly chained to `transaction_id`
    /// and existing in the pool.
    ///
    /// The transactions are traversed in BFS mode. The returned order is not guaranteed to be
    /// topological.
    ///
    /// NOTE: this operation's complexity might become linear in the size of the mempool if the mempool
    /// contains deeply chained transactions
    fn get_redeemer_ids_in_pool(&self, transaction_id: &TransactionId) -> Vec<TransactionId> {
        // TODO: study if removals based on the results of this function should occur in reversed
        // topological order to prevent missing outpoints in concurrent processes.
        let mut visited = TransactionIdSet::new();
        let mut descendants = vec![];
        if let Some(transaction) = self.get(transaction_id) {
            let mut queue = VecDeque::new();
            queue.push_back(transaction);
            while let Some(transaction) = queue.pop_front() {
                if let Some(chains) = self.chained().get(&transaction.id()) {
                    chains.iter().for_each(|redeemer_id| {
                        if let Some(redeemer) = self.get(redeemer_id)
                            && visited.insert(*redeemer_id)
                        {
                            descendants.push(*redeemer_id);
                            queue.push_back(redeemer);
                        }
                    })
                }
            }
        }
        descendants
    }

    /// Returns a vector with clones of all the transactions in the pool.
    fn get_all_transactions(&self) -> Vec<MutableTransaction> {
        self.all().values().map(|x| x.mtx.clone()).collect()
    }

    /// Returns a vector with ids of all the transactions in the pool.
    fn get_all_transaction_ids(&self) -> Vec<TransactionId> {
        self.all().keys().cloned().collect()
    }

    /// Adds matches for the scripts already present in the owner map.
    fn fill_owner_set_transactions(&self, owner_set: &mut GroupedOwnerTransactions) {
        for (id, transaction) in self.all() {
            let mut matched = false;
            for entry in transaction.mtx.entries.iter().flatten() {
                if let Some(owner) = owner_set.owners.get_mut(&entry.script_public_key) {
                    owner.sending_txs.insert(*id);
                    matched = true;
                }
            }
            for output in &transaction.mtx.tx.outputs {
                if let Some(owner) = owner_set.owners.get_mut(&output.script_public_key) {
                    owner.receiving_txs.insert(*id);
                    matched = true;
                }
            }
            if matched {
                owner_set.transactions.entry(*id).or_insert_with(|| transaction.mtx.clone());
            }
        }
    }
}

pub(crate) struct PoolIndex {
    transactions: TransactionIdSet,
    chained_transactions: TransactionsEdges,
}

impl PoolIndex {
    #[allow(dead_code)]
    pub(crate) fn new(transactions: TransactionIdSet, chained_transactions: TransactionsEdges) -> Self {
        Self { transactions, chained_transactions }
    }
}

type IterTxId<'a> = Iter<'a, TransactionId>;

impl<'a> TopologicalIndex<'a, IterTxId<'a>, IterTxId<'a>, TransactionId> for PoolIndex {
    fn topology_nodes(&'a self) -> IterTxId<'a> {
        self.transactions.iter()
    }

    fn topology_node_edges(&'a self, key: &TransactionId) -> Option<IterTxId<'a>> {
        self.chained_transactions.get(key).map(|x| x.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mempool::tx::RbfPolicy;
    use kaspa_consensus_core::{
        subnets::SUBNETWORK_ID_NATIVE,
        tx::{ScriptPublicKey, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
    };
    use smallvec::smallvec;

    #[derive(Default)]
    struct TestPool {
        transactions: MempoolTransactionCollection,
        chained: TransactionsEdges,
    }

    impl Pool for TestPool {
        fn all(&self) -> &MempoolTransactionCollection {
            &self.transactions
        }

        fn chained(&self) -> &TransactionsEdges {
            &self.chained
        }
    }

    #[test]
    fn groups_populated_inputs_and_outputs_by_requested_script() {
        let sender = ScriptPublicKey::new(0, smallvec![1]);
        let recipient = ScriptPublicKey::new(0, smallvec![2]);
        let unmatched = ScriptPublicKey::new(1, smallvec![1]);
        let unrequested = ScriptPublicKey::new(0, smallvec![4]);
        let inputs = (0..3)
            .map(|index| TransactionInput::new(TransactionOutpoint::new(TransactionId::default(), index), vec![], 0, 0))
            .collect();
        let outputs = [&sender, &recipient, &recipient, &unrequested]
            .into_iter()
            .map(|script| TransactionOutput::new(1, script.clone()))
            .collect();
        let mut transaction = MutableTransaction::from_tx(Transaction::new(0, inputs, outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]));
        for entry in &mut transaction.entries[..2] {
            *entry = Some(UtxoEntry::new(10, sender.clone(), 0, false));
        }
        let id = transaction.id();
        let unrelated = MutableTransaction::from_tx(Transaction::new(
            0,
            vec![],
            vec![TransactionOutput::new(1, unrequested.clone())],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        ));

        let mut pool = TestPool::default();
        pool.transactions.insert(id, MempoolTransaction::new(transaction, Priority::Low, RbfPolicy::Allowed, 0));
        pool.transactions.insert(unrelated.id(), MempoolTransaction::new(unrelated, Priority::Low, RbfPolicy::Allowed, 0));

        let mut grouped = GroupedOwnerTransactions::default();
        for script in [&sender, &recipient, &unmatched] {
            grouped.owners.insert(script.clone(), Default::default());
        }
        pool.fill_owner_set_transactions(&mut grouped);

        assert_eq!(grouped.owners[&sender].sending_txs, HashSet::from([id]));
        assert_eq!(grouped.owners[&sender].receiving_txs, HashSet::from([id]));
        assert_eq!(grouped.owners[&recipient].receiving_txs, HashSet::from([id]));
        assert!(grouped.owners[&recipient].sending_txs.is_empty());
        assert!(grouped.owners[&unmatched].is_empty());
        assert!(!grouped.owners.contains_key(&unrequested));
        assert_eq!(grouped.transactions.len(), 1);
        assert!(grouped.transactions.contains_key(&id));
    }
}
