//! What happened to every payment: when it was sent, what the node answered and which chain block accepted it on
//! each observed node.

use kaspa_consensus_core::tx::TransactionOutpoint;
use kaspa_hashes::Hash;
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Submission {
    InFlight,
    Acknowledged,
    /// The node refused it or the answer was lost. The chain decides whether it was paid.
    Failed(String),
}

pub struct Payment {
    pub sequence: usize,
    pub spent: Vec<TransactionOutpoint>,
    pub amount: u64,
    pub change: u64,
    pub fee: u64,
    pub sent_at: Instant,
    pub answered_at: Option<Instant>,
    pub submission: Submission,
    /// The accepting chain block, per node.
    pub accepted_by: Vec<Option<Hash>>,
    pub first_accepted_at: Vec<Option<Instant>>,
}

pub struct Ledger {
    pub payments: HashMap<Hash, Payment>,
    nodes: usize,
    pub duplicates: usize,
    pub reorged: usize,
    pub pending_peak: usize,
    pending: usize,
}

impl Ledger {
    pub fn new(nodes: usize) -> Self {
        Self { payments: HashMap::new(), nodes, duplicates: 0, reorged: 0, pending_peak: 0, pending: 0 }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sent(
        &mut self,
        id: Hash,
        sequence: usize,
        spent: Vec<TransactionOutpoint>,
        amount: u64,
        change: u64,
        fee: u64,
        now: Instant,
    ) {
        let payment = Payment {
            sequence,
            spent,
            amount,
            change,
            fee,
            sent_at: now,
            answered_at: None,
            submission: Submission::InFlight,
            accepted_by: vec![None; self.nodes],
            first_accepted_at: vec![None; self.nodes],
        };
        assert!(self.payments.insert(id, payment).is_none(), "a payment is sent once");
        self.recount();
    }

    pub fn answered(&mut self, id: Hash, submission: Submission, now: Instant) {
        let payment = self.payments.get_mut(&id).expect("only a sent payment is answered");
        payment.answered_at = Some(now);
        payment.submission = submission;
        self.recount();
    }

    /// Apply one virtual chain page of `node`: blocks that left the chain first, then the new ones.
    pub fn chain_changed(&mut self, node: usize, removed: &[Hash], accepted: &[(Hash, Vec<Hash>)], now: Instant) {
        if !removed.is_empty() {
            let removed = removed.iter().collect::<HashSet<_>>();
            for payment in self.payments.values_mut() {
                if payment.accepted_by[node].is_some_and(|block| removed.contains(&block)) {
                    payment.accepted_by[node] = None;
                    self.reorged += 1;
                }
            }
        }
        for (block, ids) in accepted {
            for id in ids {
                let Some(payment) = self.payments.get_mut(id) else { continue };
                if payment.accepted_by[node].replace(*block).is_some() {
                    self.duplicates += 1;
                }
                payment.first_accepted_at[node].get_or_insert(now);
            }
        }
        self.recount();
    }

    /// Payments that the node may still accept: not refused, and not accepted on every node yet.
    pub fn pending(&self) -> usize {
        self.pending
    }

    fn recount(&mut self) {
        self.pending = self.payments.values().filter(|payment| !payment.failed() && !payment.accepted()).count();
        self.pending_peak = self.pending_peak.max(self.pending);
    }
}

impl Payment {
    pub fn accepted(&self) -> bool {
        self.accepted_by.iter().all(Option::is_some)
    }

    /// The submission failed and no node has accepted it.
    pub fn failed(&self) -> bool {
        matches!(self.submission, Submission::Failed(_)) && self.accepted_by.iter().all(Option::is_none)
    }
}

/// The value at `percent` of the sorted samples (nearest rank).
pub fn percentile(sorted: &[u128], percent: usize) -> Option<u128> {
    (!sorted.is_empty()).then(|| sorted[(sorted.len() * percent).div_ceil(100).max(1) - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(value: u8) -> Hash {
        Hash::from_bytes([value; 32])
    }

    fn ledger(nodes: usize, ids: &[u8]) -> Ledger {
        let mut ledger = Ledger::new(nodes);
        for (sequence, id) in ids.iter().enumerate() {
            ledger.sent(hash(*id), sequence, vec![], 5, 4, 1, Instant::now());
        }
        ledger
    }

    #[test]
    fn a_payment_is_accepted_only_when_every_node_accepted_it() {
        let mut ledger = ledger(2, &[1]);
        ledger.answered(hash(1), Submission::Acknowledged, Instant::now());
        ledger.chain_changed(0, &[], &[(hash(10), vec![hash(9), hash(1)])], Instant::now());
        assert_eq!(ledger.pending(), 1);
        ledger.chain_changed(1, &[], &[(hash(10), vec![hash(1)])], Instant::now());
        assert_eq!((ledger.pending(), ledger.duplicates, ledger.pending_peak), (0, 0, 1));
    }

    #[test]
    fn a_reorg_reopens_a_payment_and_is_not_a_duplicate() {
        let mut ledger = ledger(1, &[1]);
        ledger.chain_changed(0, &[], &[(hash(10), vec![hash(1)])], Instant::now());
        ledger.chain_changed(0, &[hash(10)], &[], Instant::now());
        assert_eq!((ledger.pending(), ledger.reorged), (1, 1));
        // The replacement chain accepts it again in the same page that removes the old block.
        ledger.chain_changed(0, &[hash(10)], &[(hash(11), vec![hash(1)])], Instant::now());
        assert_eq!((ledger.pending(), ledger.duplicates), (0, 0));
        // Without a removal, a second acceptance is a defect.
        ledger.chain_changed(0, &[], &[(hash(12), vec![hash(1)])], Instant::now());
        assert_eq!(ledger.duplicates, 1);
    }

    #[test]
    fn a_lost_answer_does_not_hide_an_accepted_payment() {
        let mut ledger = ledger(1, &[1, 2]);
        for id in [1, 2] {
            ledger.answered(hash(id), Submission::Failed("timeout".into()), Instant::now());
        }
        assert_eq!(ledger.pending(), 0);
        ledger.chain_changed(0, &[], &[(hash(10), vec![hash(1)])], Instant::now());
        assert!(ledger.payments[&hash(1)].accepted() && !ledger.payments[&hash(1)].failed());
        assert!(ledger.payments[&hash(2)].failed());
    }

    #[test]
    fn percentiles_use_the_nearest_rank() {
        assert_eq!(percentile(&[], 50), None);
        assert_eq!(percentile(&[7], 99), Some(7));
        let samples = (1..=100).collect::<Vec<u128>>();
        assert_eq!([50, 95, 99].map(|percent| percentile(&samples, percent).unwrap()), [50, 95, 99]);
    }
}
