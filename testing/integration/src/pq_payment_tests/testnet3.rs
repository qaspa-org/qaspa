//! ML-DSA-87 payment qualification of pq-testnet-2 and the private Testnet3. These disposable, encrypted batches
//! exercise actual wallet material validation. The separate CLI flow owns H2-H5.

use super::*;
use kaspa_addresses::PaymentSuite;
use kaspa_consensus_core::{hashing::sighash::pq_payment_signing_message_with_context, pq_payment::PqPaymentContext};
use kaspa_txscript::pq_signature_script_for_suite;
use kaspa_wallet_core::{
    encryption::{Decrypted, Encrypted, EncryptionKind, sha256_hash},
    prelude::Secret,
    storage::{KeyRole, PaymentKeyInventory},
};
use std::io::Write;

const PROFILE: PqProfile = PqProfile::Testnet3;
const SUITE: PaymentSuite = PaymentSuite::Mldsa87;

pub(crate) fn verify_profile(params: &Params) {
    let vector: serde_json::Value = serde_json::from_str(include_str!("../../../fixtures/pq_testnet3.json")).unwrap();
    let context = params.pq_payment_context().unwrap().unwrap();
    assert_eq!(context.suite(), SUITE);
    assert_eq!(vector["chain_id"], Hash::from_bytes(context.chain_id()).to_string());
    assert_eq!(vector["genesis_hash"], params.genesis.hash.to_string());
    assert_eq!(vector["timestamp_ms"], params.genesis.timestamp);
    assert_eq!(vector["suite_byte"], context.suite().suite_byte());
    assert!(params.uses_quhash());
    assert!(!params.skip_proof_of_work);
    assert_eq!(params.coinbase_maturity(), 1000);
    assert_eq!(params.target_time_per_block(), 100);
    let report = profile_evidence::effective_profile(params);
    assert_eq!(report["identity"]["profile_name"], vector["profile"]);
    assert_eq!(report["identity"]["admission_contract_version"], 3);
    assert_eq!(report["authorization"]["suite"], 2);
    assert_eq!(report["authorization"]["signature_script_bytes"], 7226);
}

/// The start of the log lines of a profile, as its CI step reads them.
pub(super) fn marker(profile: PqProfile) -> &'static str {
    if profile == PROFILE { "PQ_TESTNET3" } else { "PQ_TESTNET" }
}

pub(crate) struct Backup {
    profile: PqProfile,
    artifact: tempfile::NamedTempFile,
    password: Secret,
}

impl Backup {
    pub(crate) fn covered_keys(profile: PqProfile) -> (Self, PaymentKey, PaymentKey) {
        let chain = profile.chain_id();
        let mut wallet = Decrypted::new(PaymentKeyInventory::default());
        let batch = wallet.generate_batch(&chain, &[(KeyRole::Payout, 1), (KeyRole::Receive, 1)]).unwrap();
        let password = Secret::new(rand::random::<[u8; 32]>().to_vec());
        let encrypted = wallet.encrypt(&password, EncryptionKind::XChaCha20Poly1305).unwrap();
        let bytes = serde_json::to_vec(&encrypted).unwrap();
        let mut artifact = tempfile::NamedTempFile::new().unwrap();
        artifact.write_all(&bytes).unwrap();
        artifact.as_file().sync_all().unwrap();
        let backup = Self { profile, artifact, password };
        wallet.verify_restored_batch(batch, &backup.restore()).unwrap();
        let digest = wallet.batch_digest(batch, &chain);
        let checksum = sha256_hash(&bytes);
        let checksum = checksum.as_ref().try_into().unwrap();
        let now = kaspa_core::time::unix_now();
        wallet.record_coverage(batch, &digest, checksum, now).unwrap();
        wallet.acknowledge_custody(batch, &checksum, "Isolated disposable test artifact only", now).unwrap();
        let payout = wallet.reserve(KeyRole::Payout, "qualification-payout").unwrap().reconstruct(&chain).unwrap();
        let receive = wallet.reserve(KeyRole::Receive, "qualification-receive").unwrap().reconstruct(&chain).unwrap();
        (backup, payout, receive)
    }

    fn restore(&self) -> PaymentKeyInventory {
        let encrypted: Encrypted = serde_json::from_reader(self.artifact.reopen().unwrap()).unwrap();
        let wallet = encrypted.decrypt::<PaymentKeyInventory>(&self.password).unwrap().unwrap();
        wallet.ensure_chain(&self.profile.chain_id()).unwrap();
        wallet.validate().unwrap();
        wallet
    }

    pub(crate) fn restored_key(&self, role: KeyRole) -> PaymentKey {
        self.restore().keys().iter().find(|key| key.role == role).unwrap().reconstruct(&self.profile.chain_id()).unwrap()
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn testnet3_backup_restores_both_payment_roles() {
    verify_profile(&PROFILE.params());
    for profile in [PqProfile::Testnet2, PROFILE] {
        let (backup, payout, recipient) = Backup::covered_keys(profile);
        let original = [payout, recipient].map(|key| address_for_profile(profile, &key));
        assert_ne!(original[0], original[1]);
        let recovered = [KeyRole::Payout, KeyRole::Receive].map(|role| address_for_profile(profile, &backup.restored_key(role)));
        assert_eq!(recovered, original);
    }
}

pub(super) async fn check_relay(profile: PqProfile, nodes: [&GrpcClient; 2], signed: &SignableTransaction, fee: u64) {
    let tx = &signed.tx;
    let n = tx.inputs.len() as u64;
    let m = tx.outputs.len() as u64;
    assert!(tx.inputs.iter().all(|input| input.signature_script.len() == 7226 && input.sig_op_count == 1));
    let size = 94 + n * 7278 + m * 50 + tx.payload.len() as u64;
    let compute = size + 800 * n + 68 * m;
    let inputs = signed.entries.iter().map(|entry| entry.as_ref().unwrap().amount).collect::<Vec<_>>();
    let total = inputs.iter().sum::<u64>();
    const C: u64 = 1_000_000_000_000;
    let credit = if n <= 2 || m == 1 { inputs.iter().map(|v| C / v).sum() } else { n * (C / (total / n)) };
    let storage = tx.outputs.iter().map(|output| C / output.value).sum::<u64>().saturating_sub(credit);
    assert_eq!(total - tx.outputs.iter().map(|o| o.value).sum::<u64>(), fee);
    assert_eq!(storage, tx.mass());
    let meter = MassCalculator::new(&profile.params()).assess_pq_transaction(&signed.as_verifiable()).unwrap();
    assert_eq!(meter.estimated_serialized_size, size);
    assert_eq!(meter.non_contextual_masses.compute_mass, compute);
    assert_eq!(meter.non_contextual_masses.transient_mass, 4 * size);
    assert_eq!(meter.contextual_masses.storage_mass, storage);
    assert_eq!(meter.minimum_relay_fee, compute);
    assert_eq!(meter.fee, fee);
    for node in nodes {
        let entry = node.get_mempool_entry(tx.id(), true, false).await.unwrap();
        assert!(!entry.is_orphan);
        assert_eq!(entry.fee, fee);
        assert_eq!(entry.transaction.verbose_data.as_ref().unwrap().compute_mass, compute);
        let observed = Transaction::try_from(entry.transaction).unwrap();
        assert_eq!(observed, *tx);
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(&observed), kaspa_consensus_core::hashing::tx::hash(tx));
    }
    eprintln!(
        "{}_RELAY {}",
        marker(profile),
        serde_json::json!({
            "id": tx.id().to_string(), "full_hash": kaspa_consensus_core::hashing::tx::hash(tx).to_string(),
            "inputs": n, "outputs": m, "payload_bytes": tx.payload.len(), "compute": compute,
            "transient": size * 4, "storage": storage, "input_atoms": total.to_string(), "fee_atoms": fee.to_string()
        })
    );
}

pub(super) async fn check_outputs(
    nodes: [&GrpcClient; 2],
    checkpoint: &(u64, Vec<RpcUtxosByAddressesEntry>),
    addresses: &[Address; 2],
    tx: &Transaction,
) {
    for input in &tx.inputs {
        assert!(checkpoint.1.iter().all(|entry| entry.outpoint != RpcTransactionOutpoint::from(input.previous_outpoint)));
    }
    let created = checkpoint.1.iter().filter(|entry| entry.outpoint.transaction_id == tx.id()).collect::<Vec<_>>();
    assert_eq!(created.len(), tx.outputs.len());
    for (index, output) in tx.outputs.iter().enumerate() {
        let entry = created.iter().find(|entry| entry.outpoint.index == index as u32).unwrap();
        assert_eq!(entry.utxo_entry.amount, output.value);
        assert_eq!(entry.utxo_entry.script_public_key, output.script_public_key);
        assert!(!entry.utxo_entry.is_coinbase);
        let owner = if index == 0 && tx.outputs.len() == 2 { &addresses[1] } else { &addresses[0] };
        assert_eq!(entry.address.as_ref(), Some(owner));
    }
    for address in addresses {
        let balance = checkpoint.1.iter().filter(|e| e.address.as_ref() == Some(address)).map(|e| e.utxo_entry.amount).sum::<u64>();
        for node in nodes {
            assert_eq!(node.get_balance_by_address(address.clone()).await.unwrap(), balance);
        }
    }
}

fn split(
    profile: PqProfile,
    funding: &[RpcUtxosByAddressesEntry],
    addresses: &[Address; 2],
    fee: u64,
    payload_len: usize,
) -> SignableTransaction {
    let total = funding.iter().map(|coin| coin.utxo_entry.amount).sum::<u64>();
    let mut payment = unsigned_payment(
        funding,
        vec![
            TransactionOutput::new(total / 2, pay_to_address_script(&addresses[1]).unwrap()),
            TransactionOutput::new(total - total / 2 - fee, pay_to_address_script(&addresses[0]).unwrap()),
        ],
        &profile.params(),
    );
    payment.tx.payload = (0..payload_len).map(|i| i as u8).collect();
    payment.tx.finalize();
    payment
}

// Negative fixtures deliberately bypass wallet policy. They still use valid
// signatures and exact mass over real, current funding entries.
fn sign_negative(profile: PqProfile, mut tx: SignableTransaction, key: &PaymentKey) -> Transaction {
    let context = match key.suite() {
        PaymentSuite::Mldsa87 => PqPaymentContext::from_profile(profile),
        PaymentSuite::Mldsa44 => PqPaymentContext::legacy_44(profile.chain_id()),
    };
    for index in 0..tx.tx.inputs.len() {
        let message = pq_payment_signing_message_with_context(&tx.as_verifiable(), index, context).unwrap();
        let sig = key.sign(&message).unwrap();
        let pk = key.public_key().as_bytes();
        assert!(kaspa_mldsa::verify_payment_for_suite(key.suite(), &message, sig.as_bytes(), pk));
        tx.tx.inputs[index].signature_script = pq_signature_script_for_suite(key.suite(), sig.as_bytes(), pk).unwrap();
    }
    tx.tx.finalize();
    tx.tx
}

pub(super) struct Matrix<'a> {
    pub profile: PqProfile,
    pub nodes: [&'a GrpcClient; 2],
    pub addresses: &'a [Address; 2],
    pub signer: &'a PqPaymentSigner,
    pub backup: &'a Backup,
}

pub(super) type Accepted = (Transaction, Hash, Hash);

impl Matrix<'_> {
    pub(super) async fn run(
        &self,
        mut sink: Hash,
        change: RpcUtxosByAddressesEntry,
        progress: &mut PublicMiningProgress,
    ) -> (Hash, Vec<Accepted>) {
        let profile = self.profile;
        let [client, peer] = self.nodes;
        let payout = &self.addresses[0];
        let (before, coins) = loop {
            let before = capture_payment_checkpoint(client, sink, self.addresses).await;
            let coins = before
                .1
                .iter()
                .filter(|e| e.utxo_entry.is_coinbase && e.utxo_entry.block_daa_score + 1000 <= before.0)
                .take(4)
                .cloned()
                .collect::<Vec<_>>();
            if coins.len() == 4 {
                break (before, coins);
            }
            sink = mine_public_payment_block(client, peer, payout, None, progress).await;
        };
        verify_payment_checkpoint(peer, sink, self.addresses, &before).await;
        let key = self.backup.restored_key(KeyRole::Payout);
        let foreign = PaymentKey::generate().unwrap();
        let output = |value| TransactionOutput::new(value, pay_to_address_script(&self.addresses[1]).unwrap());
        let first = &coins[..1];
        let dust = unsigned_payment(
            first,
            vec![
                output(21_983),
                TransactionOutput::new(first[0].utxo_entry.amount - 21_983 - 100_000, pay_to_address_script(payout).unwrap()),
            ],
            &profile.params(),
        );
        let four = unsigned_payment(
            &coins,
            vec![output(coins.iter().map(|coin| coin.utxo_entry.amount).sum::<u64>() - 100_000)],
            &profile.params(),
        );
        let mut rejected = HashSet::new();
        for (case, tx, reason) in [
            (
                "fee",
                sign_negative(profile, split(profile, first, self.addresses, 8407, 0), &key),
                "transaction has 8407 fees which is under the required amount of 8408",
            ),
            ("dust", sign_negative(profile, dust, &key), "transaction output #0: payment of 21983 is dust"),
            (
                "payload",
                sign_negative(profile, split(profile, first, self.addresses, 100_000, 17_529), &key),
                "transient (storage) mass of 100004 is larger than max allowed size of 100000",
            ),
            (
                "four_one",
                sign_negative(profile, four, &key),
                "transient (storage) mass of 117024 is larger than max allowed size of 100000",
            ),
            (
                "four_two",
                sign_negative(profile, split(profile, &coins, self.addresses, 100_000, 0), &key),
                "transient (storage) mass of 117224 is larger than max allowed size of 100000",
            ),
            (
                "wrong_suite",
                sign_negative(profile, split(profile, first, self.addresses, 100_000, 1), &foreign),
                "noncanonical payment witness",
            ),
        ] {
            assert!(rejected.insert(tx.id()));
            let error = client.submit_transaction((&tx).into(), false).await.unwrap_err();
            assert!(error.to_string().contains(reason), "{case}: unexpected refusal: {error}");
            for node in self.nodes {
                assert!(node.get_mempool_entries(true, false).await.unwrap().is_empty());
                let template = node.get_block_template(payout.clone(), vec![]).await.unwrap();
                assert_eq!(template.block.transactions.len(), 1);
                verify_payment_checkpoint(node, sink, self.addresses, &before).await;
            }
            eprintln!("{}_REFUSAL {case} id={} reason={reason}", marker(profile), tx.id());
        }
        let start = sink;
        let mut history = Vec::new();
        for (inputs, payload_len, fee) in [(vec![change, coins[0].clone()], 10_250, 26_736), (coins[1..4].to_vec(), 2_972, 27_536)] {
            let signed = self.signer.try_sign(split(profile, &inputs, self.addresses, fee, payload_len), &[]).unwrap();
            let id = signed.tx.id();
            tokio::time::sleep(Duration::from_millis(600)).await;
            assert_eq!(client.submit_transaction((&signed.tx).into(), false).await.unwrap(), id);
            wait_for_mempool_ids(&self.nodes, &[id]).await;
            check_relay(profile, self.nodes, &signed, fee).await;
            let block = mine_public_payment_block(peer, client, payout, Some(id), progress).await;
            sink = mine_public_payment_block(peer, client, payout, None, progress).await;
            let checkpoint = capture_payment_checkpoint(client, sink, self.addresses).await;
            verify_payment_checkpoint(peer, sink, self.addresses, &checkpoint).await;
            check_outputs(self.nodes, &checkpoint, self.addresses, &signed.tx).await;
            for node in self.nodes {
                assert_eq!(verify_public_payment_history(node, start, block, &signed.tx).await, sink);
            }
            wait_for_mempool_ids(&self.nodes, &[]).await;
            history.push((signed.tx, block, sink));
        }
        for node in self.nodes {
            let page = node.get_virtual_chain_from_block(start, true, None).await.unwrap();
            assert!(
                page.accepted_transaction_ids
                    .iter()
                    .flat_map(|block| &block.accepted_transaction_ids)
                    .all(|id| !rejected.contains(id))
            );
        }
        (sink, history)
    }
}
