//! Offline observations only. The public 87 corpus supplies signed payments. Block envelopes, funding,
//! selected-chain responses and the database binding are synthetic and grant no runtime admission.
mod common;

use common::chain::{hex_of, pq_output};
use common::plan::{B1, B2, B3, B4, B4B, GENESIS, accepted, bound, mapper, pblock, ptx, state};
use kaspa_rpc_core::{
    RpcAddress, RpcScriptPublicKey, RpcTransaction, RpcTransactionInput, RpcTransactionOutpoint, RpcTransactionOutput,
};
use serde_json::Value;
use simply_kaspa_indexer::blocks::process_blocks::RawCluster;
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::apply_delta;
use std::collections::BTreeMap;

fn corpus() -> Value {
    let data: Value =
        serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../testing/fixtures/pq_payment_87.json")))
            .unwrap();
    assert_eq!(data["revision"], "pq-payment-87-r1");
    assert_eq!(data["profile"], "pq-testnet-3");
    assert_eq!(data["cases"].as_array().unwrap().len(), 20);
    data
}

fn number(v: &Value) -> u64 {
    v.as_str().unwrap().parse().unwrap()
}

fn output(data: &Value, script: &Value, amount: u64) -> RpcTransactionOutput {
    let key = data["keys"].as_array().unwrap().iter().find(|k| k["script_hex"] == script["script_hex"]).unwrap();
    assert_eq!(script["script_version"], 1);
    let mut out = pq_output(amount);
    out.script_public_key = RpcScriptPublicKey::from_vec(1, hex::decode(script["script_hex"].as_str().unwrap()).unwrap());
    out.verbose_data.as_mut().unwrap().script_public_key_address = RpcAddress::try_from(key["address"].as_str().unwrap()).unwrap();
    out
}

fn payment(data: &Value, case: &Value) -> RpcTransaction {
    let t = &case["transaction"];
    let expected = &case["expected"];
    let mut rpc = ptx(0, &[], &[], false);
    assert_eq!(t["subnetwork_hex"], rpc.subnetwork_id.to_string());
    assert_eq!(t["version"], 0);
    rpc.lock_time = number(&t["lock_time"]);
    rpc.gas = number(&t["gas"]);
    rpc.mass = number(&t["mass_commitment"]);
    rpc.payload = hex::decode(t["payload_hex"].as_str().unwrap()).unwrap();
    for input in t["inputs"].as_array().unwrap() {
        rpc.inputs.push(RpcTransactionInput {
            previous_outpoint: RpcTransactionOutpoint {
                transaction_id: input["transaction_id_hex"].as_str().unwrap().parse().unwrap(),
                index: input["index"].as_u64().unwrap().try_into().unwrap(),
            },
            signature_script: hex::decode(input["witness_hex"].as_str().unwrap()).unwrap(),
            sequence: number(&input["sequence"]),
            sig_op_count: input["sig_op_count"].as_u64().unwrap().try_into().unwrap(),
            verbose_data: None,
        });
    }
    rpc.outputs = t["outputs"].as_array().unwrap().iter().map(|o| output(data, o, number(&o["value"]))).collect();
    let verbose = rpc.verbose_data.as_mut().unwrap();
    verbose.transaction_id = expected["transaction_id_hex"].as_str().unwrap().parse().unwrap();
    verbose.hash = expected["full_hash_hex"].as_str().unwrap().parse().unwrap();
    verbose.compute_mass = number(&expected["compute_mass"]);
    rpc
}

#[test]
fn mapping_preserves_every_public_witness_including_nonstandard_relay_cases() {
    let data = corpus();
    let m = mapper();
    for case in data["cases"].as_array().unwrap() {
        let rpc = payment(&data, case);
        let tx = m.map_transaction(&rpc).unwrap();
        assert_eq!(tx.transaction_id, case["expected"]["transaction_id_hex"]);
        assert_eq!(tx.hash, case["expected"]["full_hash_hex"]);
        assert_eq!(tx.payload.unwrap(), rpc.payload);
        assert_eq!(tx.inputs.len(), rpc.inputs.len());
        for (input, original) in tx.inputs.iter().zip(rpc.inputs) {
            assert_eq!(input.signature_script.len(), 7226);
            assert_eq!(input.signature_script, original.signature_script);
            assert_eq!(input.sequence as u64, original.sequence);
        }
        assert_eq!(tx.outputs.len(), rpc.outputs.len());
        for (out, original) in tx.outputs.iter().zip(rpc.outputs) {
            assert_eq!(out.script_type, "pubkey_mldsa_hash");
            assert_eq!(out.script_version, 1);
            assert_eq!(out.script_public_key, original.script_public_key.script());
            assert_eq!(
                out.script_public_key_address.as_deref(),
                Some(original.verbose_data.unwrap().script_public_key_address.to_string().as_str())
            );
        }
    }
}

#[tokio::test]
#[ignore = "needs QASPA_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn signed_change_spend_reverses_and_reapplies_without_changing_observed_bytes() {
    let data = corpus();
    let named = |name: &str| data["cases"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap();
    let pay = named("inputs_1_outputs_2");
    let child = named("change_child");
    let payload = named("payload_3_exact");
    let id = |case: &Value| case["expected"]["transaction_id_hex"].as_str().unwrap().to_owned();
    let (parent_id, child_id) = (id(pay), id(child));
    let prev = &pay["prevouts"][0];
    assert_eq!(prev["transaction_id_hex"], hex_of(0xa0));
    assert_eq!(prev["index"], 1);
    assert_eq!(child["prevouts"][0]["transaction_id_hex"], parent_id);
    assert_eq!(child["prevouts"][0]["index"], 1);
    // The parent fixture spends funding output 1. Give the unrelated output 0 a separate address.
    let mut funding = ptx(0xa0, &[], &[], false);
    funding.outputs = vec![output(&data, &data["keys"][1], 1_000_000), output(&data, prev, number(&prev["amount"]))];
    let anchor: Value =
        serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../testing/fixtures/pq_testnet3.json")))
            .unwrap();
    let mut first = pblock(B1, 1, GENESIS, vec![funding]);
    first.header.utxo_commitment = anchor["utxo_commitment"].as_str().unwrap().parse().unwrap();
    let (db, w) = bound().await;
    let mut raw = RawCluster::default();
    let m = mapper();
    for block in [
        first,
        pblock(B2, 2, B1, vec![payment(&data, pay)]),
        pblock(B3, 3, B2, vec![payment(&data, child)]),
        pblock(B4, 4, B3, vec![payment(&data, payload)]),
        pblock(B4B, 4, B3, vec![]),
    ] {
        raw.add_block(&m, &block).unwrap();
    }
    raw.commit(&w, w.epoch()).await.unwrap();
    assert!(state(&db).await.balances.is_empty());
    let root: String =
        sqlx::query_scalar("SELECT utxo_commitment FROM blocks WHERE hash=$1").bind(hex_of(B1)).fetch_one(&db.pool).await.unwrap();
    assert_eq!(root, anchor["utxo_commitment"]);

    let mut delta = accepted(&[(B2, &[]), (B3, &[]), (B4, &[])], &[]);
    for (block, txid) in delta.accepted.iter_mut().zip([hex_of(0xa0), parent_id.clone(), child_id.clone()]) {
        block.transactions.push((txid, Some(vec![])));
    }
    apply_delta(&w, w.epoch(), &hex_of(GENESIS), &Ok(delta)).await.unwrap();
    let address = |i: usize| data["keys"][i]["address"].as_str().unwrap().to_owned();
    let paid = state(&db).await;
    assert_eq!(paid.balances, BTreeMap::from([(address(1), 1_000_000), (address(5), 99_983_302)]));
    assert_eq!(paid.spent[&(parent_id.clone(), 1)], (child_id.clone(), 0));
    assert_eq!(paid.history[&(address(0), child_id.clone(), true)].0, 49_991_592);
    assert!(!paid.accepted.contains_key(&id(payload)));

    apply_delta(&w, w.epoch(), &hex_of(B4), &Ok(accepted(&[(B4B, &[])], &[B4]))).await.unwrap();
    let reversed = state(&db).await;
    assert_eq!(reversed.balances[&address(0)], 49_991_592);
    assert_eq!(reversed.balances[&address(5)], 50_000_000);
    assert!(!reversed.spent.contains_key(&(parent_id, 1)) && !reversed.accepted.contains_key(&child_id));
    let mut again = accepted(&[(B4, &[])], &[B4B]);
    again.accepted[0].transactions.push((child_id, Some(vec![])));
    apply_delta(&w, w.epoch(), &hex_of(B4B), &Ok(again)).await.unwrap();
    assert_eq!(state(&db).await, paid);

    for case in [pay, child, payload] {
        let (hash, bytes): (String, Vec<u8>) = sqlx::query_as("SELECT hash, payload FROM transactions WHERE transaction_id=$1")
            .bind(id(case))
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(hash, case["expected"]["full_hash_hex"]);
        assert_eq!(hex::encode(bytes), case["transaction"]["payload_hex"]);
        let witnesses: Vec<Vec<u8>> =
            sqlx::query_scalar("SELECT signature_script FROM tx_inputs WHERE transaction_id=$1 ORDER BY input_index")
                .bind(id(case))
                .fetch_all(&db.pool)
                .await
                .unwrap();
        let inputs = case["transaction"]["inputs"].as_array().unwrap();
        assert_eq!(witnesses.len(), inputs.len());
        for (bytes, input) in witnesses.iter().zip(inputs) {
            assert_eq!(hex::encode(bytes), input["witness_hex"]);
        }
    }
    db.drop().await;
}
