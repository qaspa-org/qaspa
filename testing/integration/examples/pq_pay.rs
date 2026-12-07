//! Test-only PQ payment sender for the services money E2E (`services/e2e-tests/live-chain/run.sh`).
//!
//! It signs with the Core signer (`kaspa_wallet_core::tx::PqPaymentSigner`) and a PUBLIC DISPOSABLE seed from
//! `testing/fixtures/pq_payment_v1.json`, exactly as `src/pq_payment_tests.rs` does. No key storage and no new crypto:
//! this is not a wallet. Funding is the sender's spendable UTXOs on a pq-devnet-1 node: mature coinbase and ordinary
//! outputs, largest first. Outputs are the payment and, if any is left, change back to the sender. It prints one JSON
//! line with the transaction id and the exact amounts.
//!
//! cargo run --release -p kaspa-testing-integration --example pq_pay -- \
//!     --rpc grpc://127.0.0.1:26610 --seed <hex> --to <qaspa-dev1...> --amount <sompi> [--fee 100000]

use clap::Parser;
use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    config::params::pq_devnet_params,
    mass::MassCalculator as NodeMassCalculator,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutput},
};
use kaspa_grpc_client::GrpcClient;
use kaspa_mldsa::{PaymentKey, payment_commitment};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_txscript::pay_to_address_script;
use kaspa_wallet_core::tx::{PqPaymentSigner, SignerT};

#[derive(Parser)]
struct Args {
    #[arg(long)]
    rpc: String,
    /// test-only payment seed (hex) from the public corpus
    #[arg(long)]
    seed: String,
    #[arg(long)]
    to: String,
    /// sompi
    #[arg(long)]
    amount: u64,
    /// sompi
    #[arg(long, default_value_t = 100_000)]
    fee: u64,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let params = pq_devnet_params();
    let chain = params.pq_chain_id.expect("pq-devnet-1 names its signing domain");
    let mut seed = vec![0u8; args.seed.len() / 2];
    faster_hex::hex_decode(args.seed.as_bytes(), &mut seed).expect("seed hex");
    let key = PaymentKey::from_seed(&seed).expect("payment seed");
    let from =
        Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &payment_commitment(key.public_key().as_bytes()).unwrap())
            .unwrap();
    let to = Address::try_from(args.to.as_str()).expect("recipient address");
    let signer = PqPaymentSigner::new(chain, vec![key]).unwrap();

    let client = GrpcClient::connect(args.rpc.clone()).await.expect("node rpc");
    let info = client.get_server_info().await.unwrap();
    info.verify_pq_identity(kaspa_hashes::Hash::from_bytes(chain), params.genesis.hash).expect("node is not pq-devnet-1");
    let score = client.get_block_dag_info().await.unwrap().virtual_daa_score;

    let mut utxos = client.get_utxos_by_addresses(vec![from.clone()]).await.unwrap();
    utxos.retain(|e| {
        !e.utxo_entry.is_coinbase || e.utxo_entry.block_daa_score + params.coinbase_maturity() <= score
    });
    utxos.sort_by(|a, b| b.utxo_entry.amount.cmp(&a.utxo_entry.amount).then(a.outpoint.transaction_id.cmp(&b.outpoint.transaction_id)));
    let need = args.amount + args.fee;
    let (mut funding, mut total) = (Vec::new(), 0u64);
    for e in utxos {
        if total >= need {
            break;
        }
        total += e.utxo_entry.amount;
        funding.push(e);
    }
    assert!(total >= need, "not enough spendable funds at {from}: have {total}, need {need}");
    let change = total - need;

    let mut outputs = vec![TransactionOutput::new(args.amount, pay_to_address_script(&to).unwrap())];
    if change > 0 {
        outputs.push(TransactionOutput::new(change, pay_to_address_script(&from).unwrap()));
    }
    let inputs = funding.iter().map(|e| TransactionInput::new(e.outpoint.into(), vec![], 0, 1)).collect();
    let entries = funding.iter().map(|e| e.utxo_entry.clone().into()).collect::<Vec<_>>();
    let tx = Transaction::new(0, inputs, outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
    let masses = NodeMassCalculator::new_with_consensus_params(&params)
        .calc_contextual_masses(&PopulatedTransaction::new(&tx, entries.clone()))
        .unwrap();
    tx.set_mass(masses.storage_mass);
    let signed = signer.try_sign(SignableTransaction::with_entries(tx, entries), std::slice::from_ref(&from)).unwrap();
    let txid = client.submit_transaction((&signed.tx).into(), false).await.expect("node rejected the payment");
    assert_eq!(txid, signed.tx.id());

    let spent: Vec<String> = funding.iter().map(|e| format!("{}:{}", e.outpoint.transaction_id, e.outpoint.index)).collect();
    println!(
        "{}",
        serde_json::json!({
            "txid": txid.to_string(), "from": from.to_string(), "to": to.to_string(),
            "amount": args.amount.to_string(), "fee": args.fee.to_string(), "change": change.to_string(),
            "inputs_total": total.to_string(), "spent": spent,
        })
    );
}
