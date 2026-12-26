//! Test-only PQ payment sender for the services money E2E (`services/e2e-tests/live-chain/run.sh`).
//!
//! It signs with the Core signer (`kaspa_wallet_core::tx::PqPaymentSigner`) and a PUBLIC DISPOSABLE seed from
//! the selected profile fixture (`pq_payment_v1.json` or `pq_payment_87.json`). No key storage and no new crypto:
//! this is not a wallet. Funding is the sender's spendable UTXOs on the selected node: mature coinbase and ordinary
//! outputs, largest first. Outputs are the payment and, if any is left, change back to the sender. It prints one JSON
//! line with the transaction id and the exact amounts.
//!
//! cargo run --release -p kaspa-testing-integration --example pq_pay -- \
//!     --rpc grpc://127.0.0.1:26610 --seed <hex> --to <qaspa-dev1...> --amount <sompi> [--fee 100000]

use clap::Parser;
use kaspa_addresses::{Address, Version};
use kaspa_consensus_core::{
    config::params::PqProfile,
    mass::MassCalculator as NodeMassCalculator,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutput},
};
use kaspa_grpc_client::GrpcClient;
use kaspa_mldsa::{PaymentKey, payment_commitment_for_suite};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_txscript::pay_to_address_script;
use kaspa_wallet_core::tx::{PqPaymentSigner, SignerT};

#[derive(Parser)]
struct Args {
    /// Select the disposable fixture before connecting to RPC.
    #[arg(long, default_value = "pq-devnet-1", value_parser = ["pq-devnet-1", "pq-testnet-3"])]
    profile: String,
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
    let profile = match args.profile.as_str() {
        "pq-devnet-1" => PqProfile::Devnet1,
        "pq-testnet-3" => PqProfile::Testnet3,
        _ => unreachable!("clap restricts the disposable fixture profiles"),
    };
    let params = profile.params();
    let chain = profile.chain_id();
    let suite = profile.payment_suite();
    let to = Address::try_from(args.to.as_str()).expect("recipient address");
    assert_eq!(to.prefix, profile.prefix(), "recipient is on another network");
    assert_eq!(to.version, Version::PubKeyMLDSAHash);
    let client = GrpcClient::connect(args.rpc.clone()).await.expect("node rpc");
    let info = client.get_server_info().await.unwrap();
    info.verify_pq_identity(kaspa_hashes::Hash::from_bytes(chain), params.genesis.hash).expect("unexpected node identity");
    assert_eq!(args.seed.len(), 64, "expected a disposable 32-byte payment seed");
    let mut seed = [0u8; 32];
    faster_hex::hex_decode(args.seed.as_bytes(), &mut seed).expect("seed hex");
    let key = PaymentKey::from_seed_for_suite(suite, &seed).expect("payment seed");
    let commitment = payment_commitment_for_suite(suite, key.public_key().as_bytes()).unwrap();
    let from = Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &commitment).unwrap();
    let signer = PqPaymentSigner::new(chain, vec![key]).unwrap();
    let score = client.get_block_dag_info().await.unwrap().virtual_daa_score;

    let mut utxos = client.get_utxos_by_addresses(vec![from.clone()]).await.unwrap();
    utxos.retain(|e| {
        !e.utxo_entry.is_coinbase
            || e.utxo_entry.block_daa_score.checked_add(params.coinbase_maturity()).is_some_and(|maturity| maturity <= score)
    });
    utxos
        .sort_by(|a, b| b.utxo_entry.amount.cmp(&a.utxo_entry.amount).then(a.outpoint.transaction_id.cmp(&b.outpoint.transaction_id)));
    let need = args.amount.checked_add(args.fee).expect("payment amount and fee overflow");
    let (mut funding, mut total) = (Vec::new(), 0u64);
    for e in utxos {
        if total >= need {
            break;
        }
        total = total.checked_add(e.utxo_entry.amount).expect("invalid funding amount");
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
