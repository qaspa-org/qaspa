//! Qaspa I2.1: the raw field crosswalk (F19-F27) against the Python writer's stored values.
use crate::mapper::KaspaDbMapper;
use crate::{MappingError, normalize_script_type};
use kaspa_rpc_core::{
    RpcAddress, RpcBlock, RpcBlockVerboseData, RpcBlueWorkType, RpcHash, RpcHeader, RpcScriptClass, RpcScriptPublicKey,
    RpcSubnetworkId, RpcTransaction, RpcTransactionInput, RpcTransactionOutpoint, RpcTransactionOutput,
    RpcTransactionOutputVerboseData, RpcTransactionVerboseData,
};

/// Core corpus key 0 (testing/fixtures/pq_payment_v1.json): compact ML-DSA-44 commitment, script version 1.
const CORPUS_ADDRESS: &str = "qaspa-dev11qvqcut7vj7e6ff2c4rk0xd03l37lhggd7mzq75qyeffavwfd8m6tkj8u7j3";
const CORPUS_SCRIPT: &str = "018e2fcc97b3a4a558a8ecf335f1fc7dfba10df6c40f5004ca53d6392d3ef4bb";

fn h(n: u8) -> RpcHash {
    RpcHash::from_bytes([n; 32])
}

fn mapper() -> KaspaDbMapper {
    KaspaDbMapper::new()
}

fn pq_output(value: u64) -> RpcTransactionOutput {
    RpcTransactionOutput {
        value,
        script_public_key: RpcScriptPublicKey::from_vec(1, hex::decode(CORPUS_SCRIPT).unwrap()),
        verbose_data: Some(RpcTransactionOutputVerboseData {
            script_public_key_type: RpcScriptClass::PubKeyMLDSAHash,
            script_public_key_address: RpcAddress::try_from(CORPUS_ADDRESS).unwrap(),
        }),
    }
}

pub(crate) fn tx(id: u8, subnetwork: RpcSubnetworkId, payload: Vec<u8>) -> RpcTransaction {
    RpcTransaction {
        version: 1,
        inputs: vec![],
        outputs: vec![pq_output(50_000)],
        lock_time: 7,
        subnetwork_id: subnetwork,
        gas: 3,
        payload,
        mass: 898,
        verbose_data: Some(RpcTransactionVerboseData {
            transaction_id: h(id),
            hash: h(id + 100),
            compute_mass: 4921,
            block_hash: h(1),
            block_time: 1_700_000_000_123,
        }),
    }
}

pub(crate) fn block(hash: RpcHash, parents_by_level: Vec<Vec<RpcHash>>, transactions: Vec<RpcTransaction>) -> RpcBlock {
    RpcBlock {
        header: RpcHeader {
            hash,
            version: 1,
            parents_by_level,
            hash_merkle_root: h(11),
            accepted_id_merkle_root: h(12),
            utxo_commitment: h(13),
            timestamp: 1_700_000_000_123,
            bits: 0x1e7fffff,
            nonce: u64::MAX,
            daa_score: 45,
            blue_work: RpcBlueWorkType::from_u64(0x1_0000_0abc),
            blue_score: 44,
            pruning_point: h(14),
        },
        transactions,
        verbose_data: Some(RpcBlockVerboseData {
            hash,
            difficulty: 1.5,
            selected_parent_hash: h(15),
            transaction_ids: vec![],
            is_header_only: false,
            blue_score: 44,
            children_hashes: vec![],
            merge_set_blues_hashes: vec![],
            merge_set_reds_hashes: vec![],
            is_chain_block: false,
        }),
    }
}

#[test]
fn test_block_fields_match_the_python_row() {
    let b = mapper().map_block(&block(h(1), vec![vec![h(2)]], vec![])).unwrap();
    assert_eq!(b.hash, "01".repeat(32));
    assert_eq!((b.accepted_id_merkle_root, b.hash_merkle_root), ("0c".repeat(32), "0b".repeat(32)));
    assert_eq!((b.utxo_commitment, b.pruning_point, b.selected_parent_hash), ("0d".repeat(32), "0e".repeat(32), "0f".repeat(32)));
    assert_eq!((b.bits, b.blue_score, b.daa_score, b.timestamp, b.version), (0x1e7fffff, 44, 45, 1_700_000_000_123, 1));
    // the exact u64 for NUMERIC(20,0), not upstream's 8 bytes; blue work as the node's gRPC hex (Python stores that)
    assert_eq!(b.nonce, u64::MAX);
    assert_eq!(b.blue_work, "100000abc"); // gRPC `{:x}`: no leading zero (rpc/core hex_cnv)
    assert_eq!(b.difficulty, 1.5);
}

#[test]
fn test_parents_of_every_level_keep_their_first_level() {
    let parents = mapper().map_block_parents(&block(h(1), vec![vec![h(2), h(3)], vec![h(3), h(4)]], vec![])).unwrap();
    let got: Vec<_> = parents.iter().map(|p| (p.parent_hash.clone(), p.parent_level)).collect();
    // upstream stored level 0 only and had no level column
    assert_eq!(got, vec![("02".repeat(32), 0), ("03".repeat(32), 0), ("04".repeat(32), 1)]);
}

#[test]
fn test_compact_pq_output_keeps_script_bytes_version_and_class() {
    let t = mapper().map_transaction(&tx(5, RpcSubnetworkId::from_byte(0), vec![])).unwrap();
    let o = &t.outputs[0];
    assert_eq!((o.output_index, o.amount, o.script_version, o.script_type), (0, 50_000, 1, "pubkey_mldsa_hash"));
    assert_eq!(o.script_public_key, hex::decode(CORPUS_SCRIPT).unwrap());
    // the canonical address with its prefix; upstream's payload_to_string() dropped it (I0.4)
    assert_eq!(o.script_public_key_address.as_deref(), Some(CORPUS_ADDRESS));
}

#[test]
fn test_coinbase_subnetwork_matches_node_encoding() {
    // SUBNETWORK_ID_COINBASE = from_byte(1): the node's gRPC hex, which Python stores (upstream compressed it to 01)
    let t = mapper().map_transaction(&tx(5, RpcSubnetworkId::from_byte(1), b"miner".to_vec())).unwrap();
    assert_eq!(t.subnetwork_id, format!("01{}", "00".repeat(19)));
    let native = mapper().map_transaction(&tx(6, RpcSubnetworkId::from_byte(0), vec![])).unwrap();
    assert_eq!(native.subnetwork_id, "00".repeat(20)); // upstream stored NULL
}

#[test]
fn test_transaction_fields_and_payload_observation() {
    let mut t = tx(5, RpcSubnetworkId::from_byte(0), vec![0x00, 0xff, 0x80, 0x41]);
    t.inputs.push(RpcTransactionInput {
        previous_outpoint: RpcTransactionOutpoint { transaction_id: h(9), index: 2 },
        signature_script: vec![7; 3739],
        sequence: u64::MAX >> 1,
        sig_op_count: 1,
        verbose_data: None,
    });
    let m = mapper().map_transaction(&t).unwrap();
    assert_eq!((m.transaction_id, m.hash), ("05".repeat(32), "69".repeat(32)));
    // verbose compute mass (Python's gRPC tag 4), not the tx mass; zero is stored, never NULL
    assert_eq!((m.mass, m.block_time), (4921, 1_700_000_000_123));
    // Python writes its model defaults, not the transaction's version/lock_time/gas
    assert_eq!((m.version, m.lock_time, m.gas), (0, 0, 0));
    assert_eq!(m.payload, Some(vec![0x00, 0xff, 0x80, 0x41]));
    let i = &m.inputs[0];
    assert_eq!((i.input_index, i.previous_outpoint_hash.as_str(), i.previous_outpoint_index), (0, "09".repeat(32).as_str(), 2));
    assert_eq!((i.signature_script.len(), i.sig_op_count, i.sequence), (3739, 1, i64::MAX));
    // known empty is an observation (b""), never unavailable (NULL)
    assert_eq!(mapper().map_transaction(&tx(6, RpcSubnetworkId::from_byte(0), vec![])).unwrap().payload, Some(vec![]));
    let mut zero = tx(7, RpcSubnetworkId::from_byte(0), vec![]);
    zero.verbose_data.as_mut().unwrap().compute_mass = 0;
    assert_eq!(mapper().map_transaction(&zero).unwrap().mass, 0); // upstream mapped 0 to NULL
}

#[test]
fn an_output_without_an_address_is_non_standard_without_an_address() {
    // the node sends no output verbose data for a script without an address: no unwrap (review 4906506357)
    let mut t = tx(5, RpcSubnetworkId::from_byte(0), vec![]);
    t.outputs[0].verbose_data = None;
    t.outputs[0].script_public_key = RpcScriptPublicKey::from_vec(0, vec![0x6a]);
    let o = &mapper().map_transaction(&t).unwrap().outputs[0];
    assert_eq!((o.script_type, o.script_public_key_address.as_deref(), o.script_version), ("non_standard", None, 0));
}

#[test]
fn test_script_type_mapping() {
    // Python stealth_enricher.normalize_script_type, label for label
    for (label, expected) in [
        ("pubkey", "pubkey"),
        ("pubkeyecdsa", "pubkey_ecdsa"),
        ("pubkeymldsa", "pubkey_mldsa"),
        ("pubkeymldsahash", "pubkey_mldsa_hash"),
        ("PubKeyMLDSAHash", "pubkey_mldsa_hash"),
        ("scripthash", "script_hash"),
        ("stealth", "non_standard"),
        ("nonstandard", "non_standard"),
        ("", "non_standard"),
    ] {
        assert_eq!(normalize_script_type(Some(label), 1), expected, "{label}");
    }
    assert_eq!(normalize_script_type(None, 0), "non_standard");
    assert_eq!(normalize_script_type(Some("pubkeymldsahash"), 16), "stealth");
    // every class the node reports has its label in the table
    assert_eq!(normalize_script_type(Some(&RpcScriptClass::PubKeyMLDSAHash.to_string()), 1), "pubkey_mldsa_hash");
    assert_eq!(normalize_script_type(Some(&RpcScriptClass::ScriptHash.to_string()), 0), "script_hash");
}

#[test]
fn test_exact_integers_are_checked_never_wrapped_and_missing_data_is_refused() {
    let m = mapper();
    let refused = |t: RpcTransaction| m.map_transaction(&t).unwrap_err();
    let mut t = tx(5, RpcSubnetworkId::from_byte(0), vec![]);
    t.outputs[0].value = i64::MAX as u64;
    assert_eq!(m.map_transaction(&t).unwrap().outputs[0].amount, i64::MAX);
    t.outputs[0].value = i64::MAX as u64 + 1; // upstream `as i64` wrapped to a negative amount
    assert_eq!(refused(t.clone()), MappingError("amount 9223372036854775808 does not fit its column".into()));
    let mut t = tx(5, RpcSubnetworkId::from_byte(0), vec![]);
    t.inputs.push(RpcTransactionInput {
        previous_outpoint: RpcTransactionOutpoint { transaction_id: h(9), index: u32::MAX },
        signature_script: vec![],
        sequence: 0,
        sig_op_count: 0,
        verbose_data: None,
    });
    // u64/u32/u16 consensus values beyond the signed column are stored as their bit pattern, never refused (a refusal
    // is fatal and repeats on every restart): u64::MAX is consensus's final sequence, any user may send it
    t.inputs[0].sequence = u64::MAX;
    t.outputs[0].script_public_key = RpcScriptPublicKey::from_vec(u16::MAX, vec![0x51]);
    let stored = m.map_transaction(&t).unwrap();
    assert_eq!(stored.inputs[0].sequence as u64, u64::MAX);
    assert_eq!(stored.inputs[0].previous_outpoint_index as u32, u32::MAX);
    assert_eq!(stored.outputs[0].script_version as u16, u16::MAX);
    t.inputs[0].sequence = 1 << 63; // SEQUENCE_LOCK_TIME_DISABLED alone
    assert_eq!(m.map_transaction(&t).unwrap().inputs[0].sequence as u64, 1 << 63);
    let mut t = tx(5, RpcSubnetworkId::from_byte(0), vec![]);
    t.verbose_data = None;
    assert_eq!(refused(t), MappingError("transaction verbose data is missing".into()));
    let mut b = block(h(1), vec![], vec![]);
    b.verbose_data = None; // upstream panicked (expect)
    assert!(m.map_block(&b).unwrap_err().0.starts_with("block verbose data is missing"));
}
