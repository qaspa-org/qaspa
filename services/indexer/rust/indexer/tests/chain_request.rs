//! The selected-chain request (I3.1; F31-F33, B10, Tβ04, review A4): V2 answer mapping and the removal-only
//! reconciliation through a proved common ancestor. No database: a scripted node and an in-memory stored chain.
mod common;

use common::chain::{h, hex_of};
use kaspa_rpc_core::{
    GetVirtualChainFromBlockV2Response, RpcChainBlockAcceptedTransactions, RpcHash, RpcOptionalHeader, RpcOptionalTransaction,
    RpcOptionalTransactionVerboseData,
};
use simply_kaspa_indexer::blocks::fetch_blocks::SourceLost;
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::{
    AcceptingBlock, ChainAnswer, ChainDelta, ChainSource, StoredChain, fetch_delta,
};
use std::collections::HashMap;
use std::sync::Arc;

fn v2_tx(id: Option<u8>, payload: &[u8]) -> RpcOptionalTransaction {
    RpcOptionalTransaction {
        version: Some(0),
        inputs: vec![],
        outputs: vec![],
        lock_time: Some(0),
        subnetwork_id: None,
        gas: Some(0),
        payload: Some(payload.to_vec()),
        mass: Some(0),
        verbose_data: Some(RpcOptionalTransactionVerboseData {
            transaction_id: id.map(h),
            hash: None,
            compute_mass: None,
            block_hash: None,
            block_time: None,
        }),
    }
}

fn v2(removed: &[u8], added: &[(Option<u8>, Vec<RpcOptionalTransaction>)]) -> GetVirtualChainFromBlockV2Response {
    GetVirtualChainFromBlockV2Response {
        removed_chain_block_hashes: Arc::new(removed.iter().map(|n| h(*n)).collect()),
        added_chain_block_hashes: Arc::new(added.iter().map(|(b, _)| h(b.unwrap_or(0))).collect()),
        chain_block_accepted_transactions: Arc::new(
            added
                .iter()
                .map(|(b, txs)| RpcChainBlockAcceptedTransactions {
                    chain_block_header: RpcOptionalHeader { hash: b.map(h), ..Default::default() },
                    accepted_transactions: txs.clone(),
                })
                .collect(),
        ),
    }
}

#[test]
fn a_v2_answer_keeps_order_payloads_and_flags_a_missing_identity() {
    let d = ChainDelta::from_v2(&v2(&[9], &[(Some(3), vec![v2_tx(Some(31), b"\x01"), v2_tx(Some(32), b"")]), (Some(4), vec![])]));
    assert_eq!(d.removed, vec![hex_of(9)]);
    assert_eq!(d.added, vec![hex_of(3), hex_of(4)]);
    assert_eq!(
        d.accepted,
        vec![
            AcceptingBlock { hash: hex_of(3), transactions: vec![(hex_of(31), Some(vec![1])), (hex_of(32), Some(vec![]))] },
            AcceptingBlock { hash: hex_of(4), transactions: vec![] },
        ]
    );
    assert!(!d.malformed && !d.removal_only());
    // by construction: upstream unwrapped both (`chain_block_header.hash.unwrap()`, `transaction_id.unwrap()`) and panicked
    assert!(ChainDelta::from_v2(&v2(&[], &[(None, vec![])])).malformed);
    assert!(ChainDelta::from_v2(&v2(&[], &[(Some(3), vec![v2_tx(None, b"")])])).malformed);
    assert!(ChainDelta::from_v2(&v2(&[5, 4], &[])).removal_only());
    assert!(!ChainDelta::from_v2(&v2(&[], &[])).removal_only()); // a quiet tip is an empty success, not a removal
}

/// Answers per start hash, recording every request.
#[derive(Default)]
struct Node {
    answers: HashMap<RpcHash, ChainAnswer>,
    asked: Vec<RpcHash>,
}

impl ChainSource for Node {
    async fn chain_from(&mut self, start: RpcHash) -> Result<ChainAnswer, SourceLost> {
        self.asked.push(start);
        Ok(self.answers.get(&start).cloned().unwrap_or(Ok(ChainDelta::default())))
    }
}

/// Stored blocks and their selected parents.
struct Stored(HashMap<String, String>);

impl StoredChain for Stored {
    async fn selected_parent(&self, hash: &str) -> Result<Option<String>, simply_kaspa_database::failure::Failure> {
        Ok(self.0.get(hash).cloned())
    }
}

fn delta(removed: &[u8], added: &[(u8, &[u8])]) -> ChainDelta {
    ChainDelta {
        removed: removed.iter().map(|n| hex_of(*n)).collect(),
        added: added.iter().map(|(b, _)| hex_of(*b)).collect(),
        accepted: added
            .iter()
            .map(|(b, txs)| AcceptingBlock { hash: hex_of(*b), transactions: txs.iter().map(|t| (hex_of(*t), None)).collect() })
            .collect(),
        malformed: false,
    }
}

/// The stored selected chain 1 <- 2 <- 3 <- 4 (cursor 4).
fn stored() -> Stored {
    Stored([(2, 1), (3, 2), (4, 3)].iter().map(|(b, p)| (hex_of(*b), hex_of(*p))).collect())
}

#[tokio::test]
async fn test_removal_only_answer_is_one_transition_through_a_proved_common_ancestor() {
    // the cursor 4 and its parent 3 left the selected chain; the node's answer names no added block
    let mut node = Node::default();
    node.answers.insert(h(4), Ok(delta(&[4, 3], &[])));
    node.answers.insert(h(2), Ok(delta(&[], &[(13, &[30]), (14, &[])])));
    let d = fetch_delta(&mut node, &stored(), h(4)).await.unwrap().unwrap();
    // the removed suffix of the exact stored state and the new prefix from the proved ancestor 2, from cursor 4
    assert_eq!(d, delta(&[4, 3], &[(13, &[30]), (14, &[])]));
    assert_eq!(node.asked, vec![h(4), h(2)]);
}

#[tokio::test]
async fn test_an_unproved_removal_only_answer_is_returned_unchanged() {
    for (name, removed, ancestor_answer) in [
        ("ancestor answer removes blocks", &[4u8, 3][..], Ok(delta(&[2], &[(13, &[])]))),
        ("ancestor answer adds nothing", &[4, 3], Ok(delta(&[], &[]))),
        ("ancestor answer is an error", &[4, 3], Err("kaspad: cannot find header".to_string())),
        ("removed list skips a stored block", &[4, 2], Ok(delta(&[], &[(13, &[])]))),
        ("removed list starts below the cursor", &[3, 2], Ok(delta(&[], &[(13, &[])]))),
        ("removed block is not stored", &[4, 3, 2, 1], Ok(delta(&[], &[(13, &[])]))),
    ] {
        let first = delta(removed, &[]);
        let mut node = Node::default();
        node.answers.insert(h(4), Ok(first.clone()));
        // every other block would be proved on the selected chain: only the checks above may refuse
        for other in 0..4 {
            node.answers.insert(h(other), Ok(delta(&[], &[(13, &[])])));
        }
        node.answers.insert(h(2), ancestor_answer);
        let got = fetch_delta(&mut node, &stored(), h(4)).await.unwrap();
        assert_eq!(got, Ok(first), "{name}");
    }
}

#[tokio::test]
async fn ordinary_answers_need_no_second_request() {
    for answer in [Ok(delta(&[4], &[(13, &[30])])), Ok(delta(&[], &[])), Err("kaspad: error".to_string())] {
        let mut node = Node::default();
        node.answers.insert(h(4), answer.clone());
        assert_eq!(fetch_delta(&mut node, &stored(), h(4)).await.unwrap(), answer);
        assert_eq!(node.asked, vec![h(4)]);
    }
}
