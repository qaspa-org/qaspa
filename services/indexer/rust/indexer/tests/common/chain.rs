//! Typed getBlocks fixtures (the shapes the local gRPC client returns) for the raw-path tests.
#![allow(dead_code)]

use kaspa_rpc_core::{
    RpcAddress, RpcBlock, RpcBlockVerboseData, RpcBlueWorkType, RpcHash, RpcHeader, RpcScriptClass, RpcScriptPublicKey,
    RpcSubnetworkId, RpcTransaction, RpcTransactionInput, RpcTransactionOutpoint, RpcTransactionOutput,
    RpcTransactionOutputVerboseData, RpcTransactionVerboseData,
};

/// Core corpus key 0 (testing/fixtures/pq_payment_v1.json).
pub const CORPUS_ADDRESS: &str = "qaspa-dev11qvqcut7vj7e6ff2c4rk0xd03l37lhggd7mzq75qyeffavwfd8m6tkj8u7j3";
pub const CORPUS_SCRIPT: &str = "018e2fcc97b3a4a558a8ecf335f1fc7dfba10df6c40f5004ca53d6392d3ef4bb";

pub fn h(n: u8) -> RpcHash {
    RpcHash::from_bytes([n; 32])
}

pub fn hex_of(n: u8) -> String {
    h(n).to_string()
}

pub fn pq_output(value: u64) -> RpcTransactionOutput {
    RpcTransactionOutput {
        value,
        script_public_key: RpcScriptPublicKey::from_vec(1, hex::decode(CORPUS_SCRIPT).unwrap()),
        verbose_data: Some(RpcTransactionOutputVerboseData {
            script_public_key_type: RpcScriptClass::PubKeyMLDSAHash,
            script_public_key_address: RpcAddress::try_from(CORPUS_ADDRESS).unwrap(),
        }),
    }
}

/// A transaction `id` with one PQ output; `spends` adds inputs (txid, index). Coinbase if `coinbase`.
pub fn tx(id: u8, coinbase: bool, payload: &[u8], spends: &[(u8, u32)]) -> RpcTransaction {
    RpcTransaction {
        version: 0,
        inputs: spends
            .iter()
            .map(|(t, i)| RpcTransactionInput {
                previous_outpoint: RpcTransactionOutpoint { transaction_id: h(*t), index: *i },
                signature_script: vec![0xab; 3739],
                sequence: 0,
                sig_op_count: 1,
                verbose_data: None,
            })
            .collect(),
        outputs: vec![pq_output(1_000 * id as u64)],
        lock_time: 0,
        subnetwork_id: RpcSubnetworkId::from_byte(if coinbase { 1 } else { 0 }),
        gas: 0,
        payload: payload.to_vec(),
        mass: 0,
        verbose_data: Some(RpcTransactionVerboseData {
            transaction_id: h(id),
            hash: h(id.wrapping_add(100)),
            compute_mass: 4921,
            block_hash: h(0),
            block_time: 1_700_000_000_000 + id as u64,
        }),
    }
}

/// A block `n` (blue work = blue score = daa = n) with parents and body; `header_only` serves it without a body.
pub fn block(n: u8, parents: &[u8], mut transactions: Vec<RpcTransaction>) -> RpcBlock {
    let hash = h(n);
    for t in &mut transactions {
        // as a node serves it: a transaction's block_time is its containing block's header timestamp
        t.verbose_data.as_mut().unwrap().block_time = 1_700_000_000_000 + n as u64;
    }
    RpcBlock {
        header: RpcHeader {
            hash,
            version: 1,
            parents_by_level: vec![parents.iter().map(|p| h(*p)).collect()],
            hash_merkle_root: h(201),
            accepted_id_merkle_root: h(202),
            utxo_commitment: h(203),
            timestamp: 1_700_000_000_000 + n as u64,
            bits: 0x1e7fffff,
            nonce: u64::MAX - n as u64,
            daa_score: n as u64,
            blue_work: RpcBlueWorkType::from_u64(n as u64),
            blue_score: n as u64,
            pruning_point: h(1),
        },
        verbose_data: Some(RpcBlockVerboseData {
            hash,
            difficulty: 1.5,
            selected_parent_hash: parents.first().map(|p| h(*p)).unwrap_or_default(),
            transaction_ids: transactions.iter().map(|t| t.verbose_data.as_ref().unwrap().transaction_id).collect(),
            is_header_only: false,
            blue_score: n as u64,
            children_hashes: vec![],
            merge_set_blues_hashes: vec![],
            merge_set_reds_hashes: vec![],
            is_chain_block: false,
        }),
        transactions,
    }
}

/// The same block as the node serves it while only its header is stored (getBlocks, `isHeaderOnly`).
pub fn header_only(mut b: RpcBlock) -> RpcBlock {
    b.transactions.clear();
    b.verbose_data.as_mut().unwrap().is_header_only = true;
    b
}

/// The block a node serves first when getBlocks starts at a history start `n` (the producer's page always begins with
/// the requested low hash, review 4915100562): parentless, DAA score and blue work 0, its own coinbase.
pub fn origin(n: u8) -> RpcBlock {
    let mut b = block(n, &[], vec![tx(n, true, b"", &[])]);
    b.header.daa_score = 0;
    b.header.blue_score = 0;
    b.header.blue_work = RpcBlueWorkType::from_u64(0);
    b
}
