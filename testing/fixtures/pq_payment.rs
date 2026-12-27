//! Shared fixture-only loader for Rust transaction consumers and calibration.
//! This is not an untrusted transaction importer or a production wallet API.

use kaspa_consensus_core::{
    subnets::SubnetworkId,
    tx::{ScriptPublicKey, SignableTransaction, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
};
use kaspa_hashes::Hash;
use serde_json::Value;

pub const JSON: &str = include_str!("pq_payment_v1.json");

pub fn corpus() -> Value {
    serde_json::from_str(JSON).unwrap()
}

// Legacy-only wallet and calibration targets also include this loader.
#[allow(dead_code)]
pub const JSON_87: &str = include_str!("pq_payment_87.json");

#[allow(dead_code)]
pub fn corpus_87() -> Value {
    let corpus: Value = serde_json::from_str(JSON_87).unwrap();
    assert_eq!(corpus["revision"], "pq-payment-87-r1");
    assert_eq!(corpus["profile"], "pq-testnet-3");
    assert_eq!(corpus["suite"], 2);
    assert_eq!(corpus["cases"].as_array().unwrap().len(), 20);
    corpus
}

pub fn bytes(value: &Value) -> Vec<u8> {
    let text = value.as_str().unwrap();
    assert!(text.len().is_multiple_of(2));
    text.as_bytes().chunks_exact(2).map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect()
}

pub fn number(value: &Value) -> u64 {
    value.as_str().unwrap().parse().unwrap()
}

pub fn script(value: &Value) -> ScriptPublicKey {
    ScriptPublicKey::new(value["script_version"].as_u64().unwrap().try_into().unwrap(), bytes(&value["script_hex"]).into())
}

pub fn transaction(case: &Value) -> SignableTransaction {
    let tx = &case["transaction"];
    let inputs: Vec<_> = tx["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|input| {
            TransactionInput::new(
                TransactionOutpoint::new(
                    Hash::from_bytes(bytes(&input["transaction_id_hex"]).try_into().unwrap()),
                    input["index"].as_u64().unwrap().try_into().unwrap(),
                ),
                bytes(&input["witness_hex"]),
                number(&input["sequence"]),
                input["sig_op_count"].as_u64().unwrap().try_into().unwrap(),
            )
        })
        .collect();
    let prevouts = case["prevouts"].as_array().unwrap();
    assert_eq!(inputs.len(), prevouts.len());
    let entries = inputs
        .iter()
        .zip(prevouts)
        .map(|(input, prevout)| {
            assert_eq!(input.previous_outpoint.transaction_id.as_bytes().as_slice(), bytes(&prevout["transaction_id_hex"]));
            assert_eq!(input.previous_outpoint.index as u64, prevout["index"].as_u64().unwrap());
            UtxoEntry::new(
                number(&prevout["amount"]),
                script(prevout),
                number(&prevout["block_daa_score"]),
                prevout["is_coinbase"].as_bool().unwrap(),
            )
        })
        .collect();
    let transaction = Transaction::new(
        tx["version"].as_u64().unwrap().try_into().unwrap(),
        inputs,
        tx["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|output| TransactionOutput::new(number(&output["value"]), script(output)))
            .collect(),
        number(&tx["lock_time"]),
        SubnetworkId::from_bytes(bytes(&tx["subnetwork_hex"]).try_into().unwrap()),
        number(&tx["gas"]),
        bytes(&tx["payload_hex"]),
    );
    transaction.set_mass(number(&tx["mass_commitment"]));
    SignableTransaction::with_entries(transaction, entries)
}
