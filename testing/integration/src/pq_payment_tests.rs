//! Controlled Linux core qualification with disposable keys, real PoW, two
//! nodes, gRPC, mempool relay and accepted UTXOs. No wallet storage/H3 claim.

use crate::common::daemon::{ClientManager, Daemon};
use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    config::params::{Params, pq_devnet_params},
    constants::PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE,
    hashing::sighash::pq_payment_signing_message,
    header::Header,
    mass::MassCalculator as NodeMassCalculator,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutput},
};
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_mldsa::{PaymentKey, payment_commitment};
use kaspa_rpc_core::{RpcBlockColor, RpcUtxosByAddressesEntry, api::rpc::RpcApi};
use kaspa_txscript::{pay_to_address_script, pq_signature_script, script_class::ScriptClass};
use kaspa_utils::networking::ContextualNetAddress;
use kaspa_wallet_core::tx::{MassCalculator, PqPaymentSigner, SignerT};
use kaspa_wrpc_server::address::WrpcNetAddress;
use kaspad_lib::args::Args;
use std::{future::Future, sync::Arc, time::Duration};

fn isolated_daemon(mut args: Args) -> Daemon {
    Daemon::fill_args_with_random_ports(&mut args);
    // The common harness binds wildcard interfaces. Keep this qualification
    // pair's unsafe RPC and P2P listeners on loopback, preserving random ports.
    for listener in [&mut args.rpclisten, &mut args.listen] {
        let address = listener.as_mut().expect("the harness must allocate an explicit listener");
        *address = ContextualNetAddress::loopback().with_port(address.normalize(0).port);
    }
    for listener in [&mut args.rpclisten_json, &mut args.rpclisten_borsh] {
        let Some(WrpcNetAddress::Custom(address)) = listener.as_mut() else {
            panic!("the harness must allocate an explicit WRPC listener");
        };
        *address = ContextualNetAddress::loopback().with_port(address.normalize(0).port);
    }
    Daemon::with_manager(Arc::new(ClientManager::new(args)), 32)
}

async fn eventually<F, Fut>(mut check: F, explanation: &str)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    tokio::time::timeout(Duration::from_secs(20), async {
        while !check().await {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{explanation}"));
}

fn address(key: &PaymentKey) -> Address {
    Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &payment_commitment(key.public_key().as_bytes()).unwrap()).unwrap()
}

fn unsigned_payment(funding: &[RpcUtxosByAddressesEntry], outputs: Vec<TransactionOutput>, params: &Params) -> SignableTransaction {
    let inputs = funding.iter().map(|entry| TransactionInput::new(entry.outpoint.into(), vec![], 0, 1)).collect();
    let entries = funding.iter().map(|entry| entry.utxo_entry.clone().into()).collect::<Vec<_>>();
    let tx = Transaction::new(0, inputs, outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
    let storage = NodeMassCalculator::new_with_consensus_params(params)
        .calc_contextual_masses(&PopulatedTransaction::new(&tx, entries.clone()))
        .unwrap();
    tx.set_mass(storage.storage_mass);
    SignableTransaction::with_entries(tx, entries)
}

async fn mine(client: &GrpcClient, peer: &GrpcClient, payout: &Address, expected_transaction: Option<Hash>) -> Hash {
    // A block template is not a mined block. Solve the actual kHeavyHash target
    // and submit through the ordinary RPC/consensus boundary with PoW enabled.
    let mut block = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let candidate = client.get_block_template(payout.clone(), vec![]).await.unwrap().block;
            if expected_transaction.is_none_or(|expected| {
                candidate.transactions.iter().any(|tx| Transaction::try_from(tx.clone()).unwrap().id() == expected)
            }) {
                break candidate;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the valid relayed payment was not selected for a block template");
    for transaction in &block.transactions {
        assert!(
            transaction
                .outputs
                .iter()
                .all(|output| { ScriptClass::from_script(&output.script_public_key) == ScriptClass::PubKeyMLDSAHash })
        );
    }
    let header = Header::try_from(&block.header).unwrap();
    let state = kaspa_pow::State::new(&header);
    block.header.nonce = (0..1_000_000).find(|nonce| state.check_pow(*nonce).0).expect("controlled easy-PoW target was not solved");
    let solved = Header::try_from(&block.header).unwrap();
    assert!(kaspa_pow::State::new(&solved).check_pow(solved.nonce).0);
    let hash = solved.hash;
    let report = client.submit_block(block, false).await.unwrap().report;
    assert!(report.is_success(), "ordinary block admission rejected solved block: {report:?}");
    for node in [client, peer] {
        eventually(
            || async { node.get_block_dag_info().await.unwrap().sink == hash },
            "solved block did not become the virtual sink on both peers",
        )
        .await;
    }
    hash
}

async fn wait_for_utxo(client: &GrpcClient, owner: &Address, transaction_id: Hash) -> RpcUtxosByAddressesEntry {
    eventually(
        || async {
            client
                .get_utxos_by_addresses(vec![owner.clone()])
                .await
                .unwrap()
                .iter()
                .any(|entry| entry.outpoint.transaction_id == transaction_id)
        },
        "accepted compact payment did not reach the indexed UTXO view",
    )
    .await;
    client
        .get_utxos_by_addresses(vec![owner.clone()])
        .await
        .unwrap()
        .into_iter()
        .find(|entry| entry.outpoint.transaction_id == transaction_id)
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_payment_two_node_relay_and_spend() {
    tokio::time::timeout(Duration::from_secs(180), run_core_payment()).await.expect("controlled PQ payment scenario timed out");
}

async fn run_core_payment() {
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = pq_devnet_params();
    assert!(!params.skip_proof_of_work);
    let chain = params.pq_chain_id.expect("PQ qualification profile must identify its signing domain");
    let args = Args {
        pq_devnet: true,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        outbound_target: 0,
        ..Default::default()
    };
    // Daemon creates separate TempDirs and ephemeral ports. Missing node setup
    // is an error; this scenario has no executable-absent or ignored fallback.
    let mut node = isolated_daemon(args.clone());
    let mut peer = isolated_daemon(args);
    let client = node.start().await;
    let peer_client = peer.start().await;
    for rpc in [&client, &peer_client] {
        let info = rpc.get_server_info().await.unwrap();
        assert_eq!(info.pq_chain_id, Some(Hash::from_bytes(chain)));
        assert_eq!(info.genesis_hash, Some(params.genesis.hash));
        assert_eq!(info.pq_payment_version, Some(1));
        assert!(info.has_utxo_index);
        info.verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
    }
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), true).await.unwrap();
    eventually(
        || async {
            client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
                && peer_client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
        },
        "isolated PQ-profile peers did not connect",
    )
    .await;

    let miner = PaymentKey::generate().unwrap();
    let wrong_domain_key = PaymentKey::from_seed(miner.seed()).unwrap();
    let recipient = PaymentKey::generate().unwrap();
    let miner_address = address(&miner);
    let recipient_address = address(&recipient);
    let miner_signer = PqPaymentSigner::new(chain, vec![miner]).unwrap();
    let recipient_signer = PqPaymentSigner::new(chain, vec![recipient]).unwrap();
    let mut wrong_chain = chain;
    wrong_chain[0] ^= 1;
    assert!(PqPaymentSigner::new(wrong_chain, vec![]).is_err());

    let legacy_address = Address::new(Prefix::Devnet, Version::PubKey, &[1; 32]);
    assert!(
        client.get_block_template(legacy_address.clone(), vec![]).await.is_err(),
        "PQ rewards must reject a legacy payout destination"
    );
    let mut first_two_blocks = Vec::with_capacity(2);
    for _ in 0..params.coinbase_maturity() + 6 {
        let hash = mine(&client, &peer_client, &miner_address, None).await;
        if first_two_blocks.len() < 2 {
            first_two_blocks.push(hash);
        }
    }
    // Compare a real positive blue reward with the accepting PQ block's
    // actual coinbase, on both connected nodes (not a copied RPC fixture).
    let merger = client.get_block(first_two_blocks[1], true).await.unwrap();
    let actual_reward = merger.transactions[0].outputs[0].value;
    assert!(actual_reward > 0, "real PQ blue reward must be nonzero");
    for rpc in [&client, &peer_client] {
        let reward = rpc.get_block_reward_info(first_two_blocks[0]).await.unwrap();
        assert_eq!(reward.block_color, RpcBlockColor::Blue);
        assert_eq!(reward.merging_chain_block_hash, Some(first_two_blocks[1]));
        assert_eq!(reward.reward_amount, Some(actual_reward));
        assert!(reward.confirmation_count.is_some());
    }
    // An unmerged tip has no reward allocation yet; no synthetic payout.
    let tip = client.get_block_dag_info().await.unwrap().sink;
    let unknown = client.get_block_reward_info(tip).await.unwrap();
    assert_eq!(unknown.block_color, RpcBlockColor::Unknown);
    assert_eq!(unknown.reward_amount, None);

    let score = client.get_block_dag_info().await.unwrap().virtual_daa_score;
    eventually(
        || async {
            client
                .get_utxos_by_addresses(vec![miner_address.clone()])
                .await
                .unwrap()
                .iter()
                .filter(|entry| entry.utxo_entry.is_coinbase && entry.utxo_entry.block_daa_score + params.coinbase_maturity() <= score)
                .count()
                >= 2
        },
        "two mature real rewards did not reach the indexed UTXO view",
    )
    .await;
    let funding = client
        .get_utxos_by_addresses(vec![miner_address.clone()])
        .await
        .unwrap()
        .into_iter()
        .filter(|entry| entry.utxo_entry.is_coinbase && entry.utxo_entry.block_daa_score + params.coinbase_maturity() <= score)
        .take(2)
        .collect::<Vec<_>>();
    assert_eq!(funding.len(), 2, "two real mature reward UTXOs are required");
    for entry in &funding {
        assert_eq!(entry.address.as_ref(), Some(&miner_address));
        assert_eq!(entry.utxo_entry.script_public_key, pay_to_address_script(&miner_address).unwrap());
        assert!(entry.utxo_entry.amount > 0);
    }
    let total: u64 = funding.iter().map(|entry| entry.utxo_entry.amount).sum();
    const FEE: u64 = 100_000;
    let payment_value = total / 2;
    let outputs = vec![
        TransactionOutput::new(payment_value, pay_to_address_script(&recipient_address).unwrap()),
        TransactionOutput::new(total - payment_value - FEE, pay_to_address_script(&miner_address).unwrap()),
    ];
    let unsigned = unsigned_payment(&funding, outputs.clone(), &params);
    // Give rejected variants distinct txIDs; their failure cannot be hidden by
    // duplicate-ID treatment of the later valid candidate.
    let mut wrong_outputs = outputs;
    wrong_outputs[0].value += 1;
    wrong_outputs[1].value -= 1;
    // The normal signer refuses unknown profiles. Create this deliberately
    // invalid domain witness directly to exercise node-side domain rejection.
    let mut wrong = unsigned_payment(&funding, wrong_outputs, &params);
    for index in 0..wrong.tx.inputs.len() {
        let message = pq_payment_signing_message(&wrong.as_verifiable(), index, wrong_chain).unwrap();
        let signature = wrong_domain_key.sign(&message).unwrap();
        wrong.tx.inputs[index].signature_script =
            pq_signature_script(signature.as_bytes(), wrong_domain_key.public_key().as_bytes()).unwrap();
    }
    let wrong_resources = MassCalculator::new(&params).assess_pq_transaction(&wrong.as_verifiable()).unwrap();
    wrong.tx.set_mass(wrong_resources.contextual_masses.storage_mass);
    assert_eq!(wrong.tx.mass(), wrong_resources.contextual_masses.storage_mass);
    wrong.tx.finalize();
    let wrong_rejection = client.submit_transaction((&wrong.tx).into(), false).await.unwrap_err();
    assert!(
        wrong_rejection.to_string().contains("failed to verify the signature script"),
        "expected cross-chain signature rejection after correct mass, got {wrong_rejection}"
    );
    assert!(peer_client.get_mempool_entry(wrong.tx.id(), false, false).await.is_err());
    let legacy = unsigned_payment(
        &funding,
        vec![TransactionOutput::new(total - FEE, pay_to_address_script(&legacy_address).unwrap())],
        &params,
    );
    assert!(
        client.submit_transaction((&legacy.tx).into(), false).await.is_err(),
        "legacy monetary output was accepted in strict PQ profile"
    );

    let signed = miner_signer.try_sign(unsigned, std::slice::from_ref(&miner_address)).unwrap();
    // Qualify real node-side rejection separately from the signer unit tests.
    // Distinct output values give every malformed candidate a different txID,
    // so an invalid submission cannot poison the later valid transaction's ID.
    for (offset, bad_signature) in [(2u64, true), (3, false)] {
        let mut invalid_outputs = signed.tx.outputs.clone();
        invalid_outputs[0].value += offset;
        invalid_outputs[1].value -= offset;
        let mut invalid = miner_signer.try_sign(unsigned_payment(&funding, invalid_outputs, &params), &[]).unwrap();
        let valid_resources = MassCalculator::new(&params).assess_pq_transaction(&invalid.as_verifiable()).unwrap();
        assert_eq!(valid_resources.fee, FEE);
        assert_eq!(invalid.tx.mass(), valid_resources.contextual_masses.storage_mass);
        if bad_signature {
            // The first signature byte follows the 3-byte pushdata prefix.
            invalid.tx.inputs[0].signature_script[3] ^= 1;
        } else {
            // Storage mass is checked by consensus even with a valid signature.
            let incorrect_mass = invalid.tx.mass().checked_add(1).unwrap();
            invalid.tx.set_mass(incorrect_mass);
            assert_ne!(invalid.tx.mass(), valid_resources.contextual_masses.storage_mass);
        }
        invalid.tx.finalize();
        assert_ne!(invalid.tx.id(), signed.tx.id());
        let rejected = client.submit_transaction((&invalid.tx).into(), false).await.unwrap_err();
        let expected_reason = if bad_signature { "failed to verify the signature script" } else { "calculated contextual mass" };
        assert!(
            rejected.to_string().contains(expected_reason),
            "expected {expected_reason} rejection from the real node, got {rejected}"
        );
        assert!(peer_client.get_mempool_entry(invalid.tx.id(), false, false).await.is_err());
    }
    assert_eq!(signed.tx.inputs.len(), 2);
    assert!(signed.tx.inputs.iter().all(|input| input.signature_script.len() == PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE));
    let resources = MassCalculator::new(&params).assess_pq_transaction(&signed.as_verifiable()).unwrap();
    assert_eq!(resources.fee, FEE);
    assert_eq!(signed.tx.mass(), resources.contextual_masses.storage_mass);
    let txid = signed.tx.id();
    let full_hash = kaspa_consensus_core::hashing::tx::hash(&signed.tx);
    assert_ne!(txid, full_hash);
    // Respect the native 500 ms announcement cadence after reward blocks,
    // independently of how quickly this host signs the payment.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(client.submit_transaction((&signed.tx).into(), false).await.unwrap(), txid);
    for rpc in [&client, &peer_client] {
        eventually(
            || async { rpc.get_mempool_entry(txid, false, false).await.is_ok() },
            "valid compact PQ payment did not propagate to both mempools",
        )
        .await;
    }
    let containing_block = mine(&client, &peer_client, &miner_address, Some(txid)).await;
    mine(&client, &peer_client, &miner_address, None).await;
    let accepted = peer_client.get_block(containing_block, true).await.unwrap();
    let observed = accepted.transactions.into_iter().map(|tx| Transaction::try_from(tx).unwrap()).find(|tx| tx.id() == txid).unwrap();
    assert_eq!(
        kaspa_consensus_core::hashing::tx::hash(&observed),
        full_hash,
        "peer must retain the finalized signature bytes and storage commitment"
    );
    let received = wait_for_utxo(&peer_client, &recipient_address, txid).await;
    let change = wait_for_utxo(&peer_client, &miner_address, txid).await;
    assert_eq!(received.utxo_entry.amount, payment_value);
    assert_eq!(change.utxo_entry.amount, total - payment_value - FEE);
    assert!(!received.utxo_entry.is_coinbase);
    let remaining = peer_client.get_utxos_by_addresses(vec![miner_address.clone()]).await.unwrap();
    assert!(funding.iter().all(|spent| remaining.iter().all(|entry| entry.outpoint != spent.outpoint)));

    // Spend the actual received output using its independent payment key.
    let spend = unsigned_payment(
        std::slice::from_ref(&received),
        vec![TransactionOutput::new(payment_value - FEE, pay_to_address_script(&miner_address).unwrap())],
        &params,
    );
    let spend = recipient_signer.try_sign(spend, std::slice::from_ref(&recipient_address)).unwrap();
    let spend_id = spend.tx.id();
    // Native relay batches announcements for 500 ms after block broadcasts.
    // Both peers have accepted the preceding block; respect that cadence before
    // the reverse submission, which must still reach the other real mempool.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(peer_client.submit_transaction((&spend.tx).into(), false).await.unwrap(), spend_id);
    eventually(
        || async { client.get_mempool_entry(spend_id, false, false).await.is_ok() },
        "recipient spend did not relay back to the first node",
    )
    .await;
    mine(&client, &peer_client, &miner_address, Some(spend_id)).await;
    mine(&client, &peer_client, &miner_address, None).await;
    let returned = wait_for_utxo(&client, &miner_address, spend_id).await;
    assert_eq!(returned.utxo_entry.amount, payment_value - FEE);
    eventually(
        || async {
            peer_client
                .get_utxos_by_addresses(vec![recipient_address.clone()])
                .await
                .unwrap()
                .iter()
                .all(|entry| entry.outpoint != received.outpoint)
        },
        "spent recipient output remained in the peer UTXO view",
    )
    .await;

    // Qualify the largest supported shape with six distinct mature rewards.
    let score = client.get_block_dag_info().await.unwrap().virtual_daa_score;
    let funding = client
        .get_utxos_by_addresses(vec![miner_address.clone()])
        .await
        .unwrap()
        .into_iter()
        .filter(|entry| entry.utxo_entry.is_coinbase && entry.utxo_entry.block_daa_score + params.coinbase_maturity() <= score)
        .take(6)
        .collect::<Vec<_>>();
    assert_eq!(funding.len(), 6, "six unspent mature real rewards are required");
    let total: u64 = funding.iter().map(|entry| entry.utxo_entry.amount).sum();
    let maximum = unsigned_payment(
        &funding,
        vec![
            TransactionOutput::new(total / 2, pay_to_address_script(&recipient_address).unwrap()),
            TransactionOutput::new(total - total / 2 - FEE, pay_to_address_script(&miner_address).unwrap()),
        ],
        &params,
    );
    let maximum = miner_signer.try_sign(maximum, std::slice::from_ref(&miner_address)).unwrap();
    let resources = MassCalculator::new(&params).assess_pq_transaction(&maximum.as_verifiable()).unwrap();
    assert_eq!(resources.estimated_serialized_size, 22_940);
    assert_eq!(resources.non_contextual_masses.compute_mass, 27_876);
    assert_eq!(resources.non_contextual_masses.transient_mass, 91_760);
    assert_eq!(resources.fee, FEE);
    let maximum_id = maximum.tx.id();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(client.submit_transaction((&maximum.tx).into(), false).await.unwrap(), maximum_id);
    for rpc in [&client, &peer_client] {
        eventually(
            || async { rpc.get_mempool_entry(maximum_id, false, false).await.is_ok() },
            "six-input payment did not reach both real mempools",
        )
        .await;
        let entry = rpc.get_mempool_entry(maximum_id, false, false).await.unwrap();
        assert_eq!(entry.fee, resources.fee);
        assert_eq!(entry.transaction.mass, resources.contextual_masses.storage_mass);
        assert_eq!(entry.transaction.verbose_data.unwrap().compute_mass, resources.non_contextual_masses.compute_mass);
    }
    mine(&client, &peer_client, &miner_address, Some(maximum_id)).await;
    mine(&client, &peer_client, &miner_address, None).await;
    assert_eq!(wait_for_utxo(&peer_client, &recipient_address, maximum_id).await.utxo_entry.amount, total / 2);
    assert_eq!(wait_for_utxo(&peer_client, &miner_address, maximum_id).await.utxo_entry.amount, total - total / 2 - FEE);
    let remaining = peer_client.get_utxos_by_addresses(vec![miner_address.clone()]).await.unwrap();
    assert!(funding.iter().all(|spent| remaining.iter().all(|entry| entry.outpoint != spent.outpoint)));

    client.disconnect().await.unwrap();
    peer_client.disconnect().await.unwrap();
    drop(client);
    drop(peer_client);
    node.shutdown();
    peer.shutdown();
}


// RQ01 transport-only research. Reuses the loopback daemon harness above.
// This is ordinary accelerated DEVNET, not strict PQ devnet, and skips PoW.
// A full-history archive provides the independent full-record oracle.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "isolated RQ01 pruning transport research, not a required release gate"]
async fn rq01_pruned_transport_probe() {
    use kaspa_consensus_core::{
        config::params::{DEVNET_PARAMS, OverrideParams},
        muhash::MuHashExtensions,
        tx::{TransactionOutpoint, UtxoEntry},
    };
    use kaspa_consensusmanager::{ConsensusManager, ConsensusResetHandler};
    use kaspa_muhash::MuHash;
    use std::sync::atomic::{AtomicUsize, Ordering};

    type Records = Vec<(TransactionOutpoint, UtxoEntry)>;
    struct ResetCounter(AtomicUsize);
    impl ConsensusResetHandler for ResetCounter {
        fn handle_consensus_reset(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn manager(daemon: &Daemon) -> Arc<ConsensusManager> {
        Arc::downcast::<ConsensusManager>(daemon.core.find(ConsensusManager::IDENT).unwrap().into_any_arc()).unwrap()
    }
    fn full_key(o: &TransactionOutpoint) -> [u8; 36] {
        let mut k = [0u8; 36];
        k[..32].copy_from_slice(&o.transaction_id.as_bytes());
        k[32..].copy_from_slice(&o.index.to_le_bytes());
        k
    }
    fn root(rows: &Records) -> Hash {
        let mut m = MuHash::new();
        for (o, e) in rows {
            m.add_utxo(o, e);
        }
        m.finalize()
    }
    async fn virtual_records(m: &ConsensusManager) -> Records {
        let session = m.consensus().session().await;
        let mut rows = session.async_get_virtual_utxos(None, 10_000, false).await;
        assert!(rows.len() < 10_000, "test fixture must fit complete scan");
        rows.sort_unstable_by_key(|(o, _)| full_key(o));
        assert!(rows.windows(2).all(|w| full_key(&w[0].0) < full_key(&w[1].0)));
        rows
    }
    async fn snapshot_records(m: &ConsensusManager, pp: Hash) -> Records {
        let mut rows = Vec::new();
        let mut cursor = None;
        loop {
            let session = m.consensus().session().await;
            let chunk = session.async_get_pruning_point_utxos(pp, cursor, 7, cursor.is_some()).await.unwrap();
            assert!(chunk.len() <= 7);
            for (o, e) in &chunk {
                assert!(cursor.is_none_or(|prev| full_key(&prev) < full_key(o)), "non-increasing page");
                cursor = Some(*o);
                rows.push((*o, e.clone()));
            }
            assert!(rows.len() < 10_000, "bounded fixture");
            if chunk.len() < 7 {
                break;
            }
        }
        let session = m.consensus().session().await;
        assert_eq!(session.async_pruning_point().await, pp);
        let header = session.async_get_header(pp).await.unwrap();
        assert_eq!(root(&rows), header.utxo_commitment, "complete pruning opening must match native trusted header");
        rows
    }
    async fn submit_same(source: &GrpcClient, archive: &GrpcClient, payout: &Address) -> Hash {
        let block = source.get_block_template(payout.clone(), vec![]).await.unwrap().block;
        let header = Header::try_from(&block.header).unwrap();
        let hash = header.hash;
        assert!(source.submit_block(block.clone(), false).await.unwrap().report.is_success());
        assert!(archive.submit_block(block, false).await.unwrap().report.is_success());
        for rpc in [source, archive] {
            eventually(|| async { rpc.get_block_dag_info().await.unwrap().sink == hash }, "directly submitted block did not reach sink").await;
        }
        hash
    }

    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("info");
    tokio::time::timeout(Duration::from_secs(420), async {
        let mut params = DEVNET_PARAMS;
        params.skip_proof_of_work = true;
        params.blockrate.ghostdag_k = 2;
        params.blockrate.max_block_parents = 4;
        params.blockrate.mergeset_size_limit = 4;
        params.blockrate.merge_depth = 8;
        params.blockrate.finality_depth = 32;
        params.blockrate.pruning_depth = 160;
        params.blockrate.coinbase_maturity = 0;
        // The shortened pruning fixture must also retain complete sampled windows.
        // The normal 10-BPS DAA window spans 661 * 40 = 26,440 blocks; a
        // 160-block pruning depth cannot support that at a late receiver.
        // Keep validation enabled, with bounded coherent test-only windows.
        params.blockrate.difficulty_sample_rate = 1;
        params.blockrate.past_median_time_sample_rate = 1;
        params.difficulty_window_size = 32;
        params.min_difficulty_window_size = 8;
        params.past_median_time_window_size = 11;
        assert!(params.difficulty_window_duration_in_block_units() < params.pruning_depth());
        assert!((params.past_median_time_window_size as u64) * params.past_median_time_sample_rate() < params.pruning_depth());
        params.pruning_proof_m = 4;
        params.max_block_level = 8;
        let file = tempfile::NamedTempFile::new().unwrap();
        serde_json::to_writer(file.as_file(), &OverrideParams::from(params.clone())).unwrap();
        let args = Args {
            devnet: true,
            pq_devnet: false,
            override_params_file: Some(file.path().to_string_lossy().into_owned()),
            utxoindex: true,
            unsafe_rpc: true,
            enable_unsynced_mining: true,
            disable_dns_seeding: true,
            disable_upnp: true,
            outbound_target: 0,
            ..Default::default()
        };
        let mut source = isolated_daemon(args.clone());
        let mut archive = isolated_daemon(Args { archival: true, ..args.clone() });
        let mut receiver = isolated_daemon(args);
        let source_m = manager(&source);
        let archive_m = manager(&archive);
        let receiver_m = manager(&receiver);
        let resets = Arc::new(ResetCounter(AtomicUsize::new(0)));
        receiver_m.register_consensus_reset_handler(resets.clone());
        let source_rpc = source.start().await;
        let archive_rpc = archive.start().await;
        let payout = Address::new(Prefix::Devnet, Version::PubKey, &[1; 32]);

        // Source and archive are disconnected; archive independently validates every block.
        assert!(source_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        assert!(archive_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        let first = submit_same(&source_rpc, &archive_rpc, &payout).await;
        for _ in 1..(params.pruning_depth() + params.finality_depth() + 100) {
            submit_same(&source_rpc, &archive_rpc, &payout).await;
        }
        eventually(|| async {
            let c = source_m.consensus().session().await;
            let a = archive_m.consensus().session().await;
            c.async_pruning_point().await != params.genesis.hash
                && !c.async_get_block_status(first).await.is_some_and(|s| s.has_block_body())
                && a.async_get_block_status(first).await.is_some_and(|s| s.has_block_body())
        }, "source must actually prune old body while archive retains full replay").await;

        // The normal relay-request flow announces the current sink on connection
        // (v7/blockrelay/handle_requests.rs::send_sink). Do not mine while initial
        // IBD is in progress: an out-of-sync receiver may intentionally ignore
        // relay inventory during IBD. Freeze the exact independently replayed tip.
        let tip = source_rpc.get_block_dag_info().await.unwrap().sink;
        assert_eq!(archive_rpc.get_block_dag_info().await.unwrap().sink, tip);
        let receiver_rpc = receiver.start().await;
        assert_eq!(receiver_rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
        assert_eq!(resets.0.load(Ordering::SeqCst), 0);
        receiver_rpc.add_peer(format!("127.0.0.1:{}", source.p2p_port).try_into().unwrap(), true).await.unwrap();
        eventually(|| async {
            source_rpc.get_connected_peer_info().await.unwrap().peer_info.len() == 1
                && receiver_rpc.get_connected_peer_info().await.unwrap().peer_info.len() == 1
        }, "late receiver did not connect").await;
        let ready = tokio::time::timeout(Duration::from_secs(180), async {
            loop {
                let c = receiver_m.consensus().session().await;
                let rpp = c.async_pruning_point().await;
                let state_ready = c.async_get_sink().await == tip
                    && rpp != params.genesis.hash
                    && !c.async_is_consensus_in_transitional_ibd_state().await
                    && resets.0.load(Ordering::SeqCst) >= 2;
                drop(c);
                // RpcPeerInfo.is_ibd_peer is derived from the actual FlowContext
                // IBD running guard; a stable snapshot alone can precede the guard's drop.
                let peers = receiver_rpc.get_connected_peer_info().await.unwrap().peer_info;
                if state_ready && peers.len() == 1 && !peers[0].is_ibd_peer { break; }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }).await;
        if ready.is_err() {
            let c = receiver_m.consensus().session().await;
            panic!("late receiver did not complete IBD: expected={tip} actual={} pp={} transitional={} resets={} tip_status={:?}",
                c.async_get_sink().await, c.async_pruning_point().await,
                c.async_is_consensus_in_transitional_ibd_state().await,
                resets.0.load(Ordering::SeqCst), c.async_get_block_status(tip).await);
        }
        println!("RQ01_PRUNED_INITIAL_IBD tip={tip} resets={} PASS", resets.0.load(Ordering::SeqCst));

        // A sink match alone is insufficient. Compare full values, metadata, scripts and roots.
        let expected = virtual_records(&archive_m).await;
        assert!(!expected.is_empty());
        assert_eq!(virtual_records(&source_m).await, expected);
        assert_eq!(virtual_records(&receiver_m).await, expected);
        let pp = source_rpc.get_block_dag_info().await.unwrap().pruning_point_hash;
        eventually(|| async {
            archive_rpc.get_block_dag_info().await.unwrap().pruning_point_hash == pp
                && receiver_rpc.get_block_dag_info().await.unwrap().pruning_point_hash == pp
        }, "all three nodes must expose same frozen pruning point").await;
        let snapshot = snapshot_records(&archive_m, pp).await;
        assert!(!snapshot.is_empty());
        assert_eq!(snapshot_records(&source_m, pp).await, snapshot);
        assert_eq!(snapshot_records(&receiver_m, pp).await, snapshot);
        assert_eq!(receiver_rpc.get_utxos_by_addresses(vec![payout.clone()]).await.unwrap().len(), expected.len());
        // One subsequent ordinary block must extend the synchronized receiver,
        // after initial IBD has finished, without another staging reset.
        let reset_count = resets.0.load(Ordering::SeqCst);
        let next = submit_same(&source_rpc, &archive_rpc, &payout).await;
        eventually(|| async { receiver_rpc.get_block_dag_info().await.unwrap().sink == next }, "receiver did not extend after IBD").await;
        assert_eq!(resets.0.load(Ordering::SeqCst), reset_count);
        let continued = virtual_records(&archive_m).await;
        assert_eq!(virtual_records(&source_m).await, continued);
        assert_eq!(virtual_records(&receiver_m).await, continued);
        println!("RQ01_PRUNED_TRANSPORT pp={pp} snapshot_records={} snapshot_root={} virtual_records={} resets={} continued_tip={next} PASS",
                 snapshot.len(), root(&snapshot), expected.len(), resets.0.load(Ordering::SeqCst));
        for rpc in [&source_rpc, &archive_rpc, &receiver_rpc] { rpc.disconnect().await.unwrap(); }
        receiver.shutdown();
        archive.shutdown();
        source.shutdown();
    }).await.expect("RQ01 pruning transport probe timed out");
}
