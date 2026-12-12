//! Controlled Linux qualification with disposable keys, real PoW, gRPC,
//! mempool relay and accepted UTXOs. Mining also checks a third node's
//! persisted payment state. No wallet storage/H3 claim.

#[path = "../../fixtures/pq_profile.rs"]
mod profile_evidence;

use crate::common::daemon::{ClientManager, Daemon};
use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    api::args::TransactionValidationArgs,
    config::params::{Params, pq_devnet_params},
    constants::PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE,
    hashing::sighash::pq_payment_signing_message,
    header::Header,
    mass::MassCalculator as NodeMassCalculator,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{MutableTransaction, PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutput},
};
use kaspa_consensusmanager::ConsensusManager;
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_mldsa::{PaymentKey, payment_commitment};
use kaspa_notify::scope::UtxosChangedScope;
use kaspa_rpc_core::{RpcBlockColor, RpcRawBlock, RpcUtxosByAddressesEntry, api::rpc::RpcApi};
use kaspa_txscript::{pay_to_address_script, pq_signature_script, script_class::ScriptClass};
use kaspa_utils::networking::ContextualNetAddress;
use kaspa_wallet_core::tx::{MassCalculator, PqPaymentSigner, SignerT};
use kaspa_wrpc_server::address::WrpcNetAddress;
use kaspad_lib::args::Args;
use std::{
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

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
    mine_payments(client, peer, payout, expected_transaction.as_slice()).await
}

async fn mine_payments(client: &GrpcClient, peer: &GrpcClient, payout: &Address, expected_transactions: &[Hash]) -> Hash {
    // A block template is not a mined block. Solve the actual kHeavyHash target
    // and submit through the ordinary RPC/consensus boundary with PoW enabled.
    let mut block = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let candidate = client.get_block_template(payout.clone(), vec![]).await.unwrap().block;
            if expected_transactions
                .iter()
                .all(|expected| candidate.transactions.iter().any(|tx| Transaction::try_from(tx.clone()).unwrap().id() == *expected))
            {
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

/// The source index may trail the virtual sink. Wait for the current tip's
/// own real reward at its entry DAA before freezing the complete payment view.
async fn capture_payment_checkpoint(
    client: &GrpcClient,
    sink: Hash,
    addresses: &[Address; 2],
) -> (u64, Vec<RpcUtxosByAddressesEntry>) {
    let block = client.get_block(sink, true).await.unwrap();
    let coinbase = Transaction::try_from(block.transactions[0].clone()).unwrap();
    assert!(coinbase.is_coinbase());
    let reward = wait_for_utxo(client, &addresses[0], coinbase.id()).await;
    assert!(reward.utxo_entry.is_coinbase);
    let before = client.get_block_dag_info().await.unwrap();
    assert_eq!(before.sink, sink);
    assert_eq!(reward.utxo_entry.block_daa_score, before.virtual_daa_score);
    let entries = client.get_utxos_by_addresses(addresses.to_vec()).await.unwrap();
    let after = client.get_block_dag_info().await.unwrap();
    assert_eq!(after.sink, sink);
    assert_eq!(after.virtual_daa_score, before.virtual_daa_score);
    assert!(entries.iter().any(|entry| entry.outpoint == reward.outpoint && entry.utxo_entry == reward.utxo_entry));
    (after.virtual_daa_score, entries)
}

/// Compare the complete indexed view at a fixed sink, not just its balance.
/// Mining is paused by the fixture while the peer catches up.
async fn verify_payment_checkpoint(
    client: &GrpcClient,
    sink: Hash,
    addresses: &[Address],
    expected: &(u64, Vec<RpcUtxosByAddressesEntry>),
) {
    eventually(
        || async {
            let before = client.get_block_dag_info().await.unwrap();
            if before.sink != sink || before.virtual_daa_score != expected.0 {
                return false;
            }
            let actual = client.get_utxos_by_addresses(addresses.to_vec()).await.unwrap();
            let after = client.get_block_dag_info().await.unwrap();
            after.sink == sink
                && after.virtual_daa_score == before.virtual_daa_score
                && actual.len() == expected.1.len()
                && expected.1.iter().all(|entry| {
                    actual.iter().any(|other| {
                        other.outpoint == entry.outpoint && other.address == entry.address && other.utxo_entry == entry.utxo_entry
                    })
                })
        },
        "indexed payment outpoints/amounts/entry metadata did not converge at the recorded sink",
    )
    .await;
}

/// Fill the intermediate payment shapes using actual mature rewards. The
/// original 2/1/6-input relay and reorg fixtures run before this extension.
async fn qualify_payment_shape_matrix(
    client: &GrpcClient,
    peer: &GrpcClient,
    addresses: &[Address; 2],
    signer: &PqPaymentSigner,
    params: &Params,
    canonical_witness: &[u8],
) {
    const FEE: u64 = 100_000;
    let started = Instant::now();
    let [miner_address, recipient_address] = addresses;
    let mut funding_blocks = 0;
    // Only mine the additional rewards actually needed. All three payments
    // use disjoint inputs from this same frozen, fully indexed starting view.
    let (sink, checkpoint, funding) = loop {
        let sink = client.get_block_dag_info().await.unwrap().sink;
        let checkpoint = capture_payment_checkpoint(client, sink, addresses).await;
        let funding = checkpoint
            .1
            .iter()
            .filter(|entry| {
                entry.address.as_ref() == Some(miner_address)
                    && entry.utxo_entry.is_coinbase
                    && entry.utxo_entry.block_daa_score + params.coinbase_maturity() <= checkpoint.0
            })
            .take(3 + 4 + 5)
            .cloned()
            .collect::<Vec<_>>();
        if funding.len() == 3 + 4 + 5 {
            break (sink, checkpoint, funding);
        }
        assert!(funding_blocks < params.coinbase_maturity() + 12, "bounded mining did not provide twelve mature rewards");
        mine(client, peer, miner_address, None).await;
        funding_blocks += 1;
    };
    verify_payment_checkpoint(peer, sink, addresses, &checkpoint).await;
    let outputs = |total: u64| {
        vec![
            TransactionOutput::new(total / 2, pay_to_address_script(recipient_address).unwrap()),
            TransactionOutput::new(total - total / 2 - FEE, pay_to_address_script(miner_address).unwrap()),
        ]
    };

    // The signing contract itself ends at six inputs. A seven-input payment
    // cannot have a valid v1 signature. Use real unspent inputs and canonical
    // witness bytes from the earlier signed payment to test the resource check
    // that runs before signature verification; do not claim a valid signature.
    let oversized_total = funding[..7].iter().map(|entry| entry.utxo_entry.amount).sum();
    let mut oversized = unsigned_payment(&funding[..7], outputs(oversized_total), params);
    let signing_error = signer
        .try_sign(oversized.clone(), std::slice::from_ref(miner_address))
        .expect_err("the ordinary signer must reject seven inputs");
    assert!(signing_error.to_string().contains("unsupported PQ payment input/output count"));
    assert_eq!(canonical_witness.len(), PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE);
    for input in &mut oversized.tx.inputs {
        input.signature_script = canonical_witness.to_vec();
    }
    oversized.tx.finalize();
    let oversized_id = oversized.tx.id();
    let node_mass = NodeMassCalculator::new_with_consensus_params(params);
    // Independently fixed shape: 94 + 7*3791 + 2*50 bytes; compute adds
    // 2*(2+32)*2 script mass and 7*800 sigop mass; transient is fourfold.
    assert_eq!(kaspa_consensus_core::mass::transaction_estimated_serialized_size(&oversized.tx), 26_731);
    let oversized_mass = node_mass.calc_non_contextual_masses(&oversized.tx);
    assert_eq!(oversized_mass.compute_mass, 32_467);
    assert_eq!(oversized_mass.transient_mass, 106_924);
    assert_eq!(oversized.tx.mass(), 0);
    assert_eq!(oversized_total - oversized.tx.outputs.iter().map(|output| output.value).sum::<u64>(), FEE);
    assert!(oversized_mass.compute_mass < 100_000 && oversized_mass.transient_mass > 100_000);
    let mut before_mempools = Vec::new();
    for rpc in [client, peer] {
        let mut ids = rpc
            .get_mempool_entries(true, false)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| Transaction::try_from(entry.transaction).unwrap().id())
            .collect::<Vec<_>>();
        ids.sort_unstable();
        before_mempools.push(ids);
    }
    let rejection = client.submit_transaction((&oversized.tx).into(), false).await.unwrap_err();
    assert!(
        rejection.to_string().contains("transaction transient (storage) mass of 106924 is larger than max allowed size of 100000"),
        "expected the measured transient-mass boundary, got {rejection}"
    );
    for (rpc, before) in [client, peer].into_iter().zip(before_mempools) {
        assert!(rpc.get_mempool_entry(oversized_id, true, false).await.is_err());
        let mut after = rpc
            .get_mempool_entries(true, false)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| Transaction::try_from(entry.transaction).unwrap().id())
            .collect::<Vec<_>>();
        after.sort_unstable();
        assert_eq!(after, before, "rejected shape changed the mempool");
        verify_payment_checkpoint(rpc, sink, addresses, &checkpoint).await;
    }
    eprintln!(
        "PQ_PAYMENT_OVER_LIMIT PASS: inputs=7 outputs=2 size=26731 compute=32467 transient=106924 limit=100000 unchanged_inputs=7"
    );

    let mut offset = 0;
    for (input_count, expected_size, expected_compute, expected_transient) in
        [(3, 11_567, 14_103, 46_268), (4, 15_358, 18_694, 61_432), (5, 19_149, 23_285, 76_596)]
    {
        let inputs = &funding[offset..offset + input_count];
        offset += input_count;
        let total = inputs.iter().map(|entry| entry.utxo_entry.amount).sum();
        let signed = signer.try_sign(unsigned_payment(inputs, outputs(total), params), std::slice::from_ref(miner_address)).unwrap();
        assert_eq!(signed.tx.inputs.len(), input_count);
        assert!(signed.tx.inputs.iter().all(|input| input.signature_script.len() == PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE));
        let resources = MassCalculator::new(params).assess_pq_transaction(&signed.as_verifiable()).unwrap();
        // Literal expectations use the fixed compact-PQ layout above, not a
        // second invocation of the same estimator. Consolidating these large
        // real rewards into two outputs gives zero contextual storage mass.
        assert_eq!(resources.estimated_serialized_size, expected_size);
        assert_eq!(resources.non_contextual_masses.compute_mass, expected_compute);
        assert_eq!(resources.non_contextual_masses.transient_mass, expected_transient);
        assert_eq!(resources.contextual_masses.storage_mass, 0);
        assert_eq!(signed.tx.mass(), 0);
        assert_eq!(resources.minimum_relay_fee, expected_compute);
        assert_eq!(total - signed.tx.outputs.iter().map(|output| output.value).sum::<u64>(), FEE);
        assert_eq!(resources.fee, FEE);
        let transaction_id = signed.tx.id();
        // Native relay queues announcements within 500 ms of a block and
        // flushes only on the next broadcast call, not on a timer. Respect
        // the same cadence as the original fixture before observing relay.
        tokio::time::sleep(Duration::from_millis(600)).await;
        let case_started = Instant::now();
        assert_eq!(client.submit_transaction((&signed.tx).into(), false).await.unwrap(), transaction_id);
        for rpc in [client, peer] {
            eventually(
                || async { rpc.get_mempool_entry(transaction_id, false, false).await.is_ok() },
                "intermediate payment shape did not reach both ordinary mempools",
            )
            .await;
            let entry = rpc.get_mempool_entry(transaction_id, false, false).await.unwrap();
            assert!(!entry.is_orphan);
            assert_eq!(entry.fee, FEE);
            assert_eq!(entry.transaction.mass, 0);
            assert_eq!(entry.transaction.verbose_data.unwrap().compute_mass, expected_compute);
        }
        let relay_ms = case_started.elapsed().as_millis();
        let containing_block = mine(client, peer, miner_address, Some(transaction_id)).await;
        let accepted_sink = mine(client, peer, miner_address, None).await;
        let accepted = capture_payment_checkpoint(client, accepted_sink, addresses).await;
        verify_payment_checkpoint(peer, accepted_sink, addresses, &accepted).await;
        assert!(inputs.iter().all(|spent| accepted.1.iter().all(|entry| entry.outpoint != spent.outpoint)));
        let received = accepted.1.iter().filter(|entry| entry.outpoint.transaction_id == transaction_id).collect::<Vec<_>>();
        assert_eq!(received.len(), 2);
        for (index, owner) in [recipient_address, miner_address].into_iter().enumerate() {
            let entry = received.iter().find(|entry| entry.outpoint.index == index as u32).unwrap();
            assert_eq!(entry.address.as_ref(), Some(owner));
            assert_eq!(entry.utxo_entry.amount, signed.tx.outputs[index].value);
            assert_eq!(entry.utxo_entry.script_public_key, signed.tx.outputs[index].script_public_key);
            assert!(!entry.utxo_entry.is_coinbase);
        }
        let block = peer.get_block(containing_block, true).await.unwrap();
        let observed =
            block.transactions.into_iter().map(|tx| Transaction::try_from(tx).unwrap()).find(|tx| tx.id() == transaction_id).unwrap();
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(&observed), kaspa_consensus_core::hashing::tx::hash(&signed.tx));
        for rpc in [client, peer] {
            assert!(rpc.get_mempool_entry(oversized_id, true, false).await.is_err());
        }
        eprintln!(
            "PQ_PAYMENT_SHAPE PASS: inputs={input_count} outputs=2 size={expected_size} compute={expected_compute} \
             transient={expected_transient} storage=0 fee={FEE} transaction={transaction_id} relay_ms={relay_ms} accepted_ms={}",
            case_started.elapsed().as_millis()
        );
    }
    eprintln!(
        "PQ_PAYMENT_SHAPE_MATRIX PASS: supported_inputs=3,4,5 accepted=3 over_limit_inputs=7 rejected=1 funding_blocks={funding_blocks} elapsed_ms={}",
        started.elapsed().as_millis()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_payment_two_node_relay_and_spend() {
    let mut qualification = Box::pin(run_core_payment(false));
    let completed = tokio::time::timeout(Duration::from_secs(180), qualification.as_mut()).await;
    assert!(completed.is_ok(), "controlled PQ payment scenario timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_payment_three_node_relay_and_reopen() {
    let mut qualification = Box::pin(run_core_payment(true));
    let completed = tokio::time::timeout(Duration::from_secs(180), qualification.as_mut()).await;
    assert!(completed.is_ok(), "controlled PQ payment scenario timed out");
}

async fn wait_for_mempool_ids(clients: &[&GrpcClient], expected: &[Hash]) {
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    for client in clients {
        eventually(
            || async {
                let mut actual = client
                    .get_mempool_entries(true, false)
                    .await
                    .unwrap()
                    .into_iter()
                    .map(|entry| Transaction::try_from(entry.transaction).unwrap().id())
                    .collect::<Vec<_>>();
                actual.sort_unstable();
                actual == expected
            },
            "ordinary transaction/orphan pools did not reach the exact bounded fixture state",
        )
        .await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_payment_policy_boundaries_and_bounded_workload() {
    // Keep the fixture alive until a timeout panics, so owned daemon data is
    // dropped during unwinding and the existing failure-preservation guard runs.
    let mut qualification = Box::pin(run_payment_policy_workload());
    tokio::time::timeout(Duration::from_secs(180), qualification.as_mut())
        .await
        .expect("bounded PQ policy/workload scenario timed out");
}

async fn run_payment_policy_workload() {
    const MINIMUM_FEE: u64 = 4_803; // One canonical compact input and one output.
    const WORKLOAD_FEE: u64 = 100_000;
    const PAYMENTS: usize = 8;
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = pq_devnet_params();
    eprintln!("PQ_EFFECTIVE_PROFILE {}", profile_evidence::effective_profile(&params));
    let chain = params.pq_chain_id.unwrap();
    assert!(!params.skip_proof_of_work);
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
    let mut node = isolated_daemon(args.clone());
    let mut peer = isolated_daemon(args);
    let client = node.start().await;
    let peer_client = peer.start().await;
    for rpc in [&client, &peer_client] {
        rpc.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
    }
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
    eventually(
        || async { client.get_connected_peer_info().await.unwrap().peer_info.len() == 1 },
        "policy fixture's ordinary P2P connection was not established",
    )
    .await;
    let miner = PaymentKey::generate().unwrap();
    let policy_key = PaymentKey::from_seed(miner.seed()).unwrap();
    let miner_address = address(&miner);
    let recipient_address = address(&PaymentKey::generate().unwrap());
    let addresses = [miner_address.clone(), recipient_address.clone()];
    let signer = PqPaymentSigner::new(chain, vec![miner]).unwrap();
    let mut sink = params.genesis.hash;
    for _ in 0..params.coinbase_maturity() + PAYMENTS as u64 + 2 {
        sink = mine(&client, &peer_client, &miner_address, None).await;
    }
    let before = capture_payment_checkpoint(&client, sink, &addresses).await;
    verify_payment_checkpoint(&peer_client, sink, &addresses, &before).await;
    let funding = before
        .1
        .iter()
        .filter(|entry| entry.utxo_entry.is_coinbase && entry.utxo_entry.block_daa_score + params.coinbase_maturity() <= before.0)
        .take(PAYMENTS + 1)
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(funding.len(), PAYMENTS + 1);
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;

    // These two supported-shape negative fixtures need valid signatures even
    // though ordinary wallet policy correctly refuses their fee/dust. Reuse
    // the canonical message and witness constructors, without changing policy.
    let sign_policy_negative = |mut transaction: SignableTransaction| {
        for index in 0..transaction.tx.inputs.len() {
            let message = pq_payment_signing_message(&transaction.as_verifiable(), index, chain).unwrap();
            let signature = policy_key.sign(&message).unwrap();
            transaction.tx.inputs[index].signature_script =
                pq_signature_script(signature.as_bytes(), policy_key.public_key().as_bytes()).unwrap();
        }
        transaction.tx.finalize();
        transaction
    };
    let first = std::slice::from_ref(&funding[0]);
    let value = funding[0].utxo_entry.amount;
    let below = unsigned_payment(
        first,
        vec![TransactionOutput::new(value - (MINIMUM_FEE - 1), pay_to_address_script(&recipient_address).unwrap())],
        &params,
    );
    let preflight = signer.try_sign(below.clone(), &[]).unwrap_err();
    assert!(preflight.to_string().contains("fee is below the node minimum relay fee"));
    let below = sign_policy_negative(below);
    assert_eq!(below.tx.mass(), 0);
    let below_id = below.tx.id();
    let manager = Arc::downcast::<ConsensusManager>(node.core.find(ConsensusManager::IDENT).unwrap().into_any_arc()).unwrap();
    let consensus_candidate = below.tx.clone();
    let checked = tokio::task::spawn_blocking(move || {
        let consensus = manager.consensus().unguarded_session_blocking();
        // Start with no supplied entries. The actual node must fetch its own
        // current prevout and run isolation/header/maturity/amount/mass/script
        // validation. Relay's minimum fee is deliberately a separate check.
        let mut candidate = MutableTransaction::new(Arc::new(consensus_candidate));
        consensus.validate_mempool_transaction(&mut candidate, &TransactionValidationArgs::default()).unwrap();
        candidate
    })
    .await
    .unwrap();
    assert_eq!(checked.calculated_fee, Some(MINIMUM_FEE - 1));
    assert_eq!(checked.entries, below.entries);
    assert_eq!(kaspa_consensus_core::hashing::tx::hash(&checked.tx), kaspa_consensus_core::hashing::tx::hash(&below.tx));
    let rejection = client.submit_transaction((&below.tx).into(), false).await.unwrap_err();
    assert!(
        rejection.to_string().contains("transaction has 4802 fees which is under the required amount of 4803"),
        "expected the exact ordinary minimum-fee rejection, got {rejection}"
    );

    let dust = sign_policy_negative(unsigned_payment(
        first,
        vec![
            TransactionOutput::new(11_522, pay_to_address_script(&recipient_address).unwrap()),
            TransactionOutput::new(value - 11_522 - WORKLOAD_FEE, pay_to_address_script(&miner_address).unwrap()),
        ],
        &params,
    ));
    let rejection = client.submit_transaction((&dust.tx).into(), false).await.unwrap_err();
    assert!(rejection.to_string().contains("transaction output #0: payment of 11522 is dust"), "unexpected dust result: {rejection}");
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    for rpc in [&client, &peer_client] {
        verify_payment_checkpoint(rpc, sink, &addresses, &before).await;
    }
    // The 11523 dust predicate is covered by shared component tests. That
    // threshold alone would not make this large-reward split pass storage mass.
    eprintln!("PQ_PAYMENT_DUST_POLICY PASS: output=11522 ordinary_relay=rejected checkpoint=unchanged");

    let exact = signer
        .try_sign(
            unsigned_payment(
                first,
                vec![TransactionOutput::new(value - MINIMUM_FEE, pay_to_address_script(&recipient_address).unwrap())],
                &params,
            ),
            &[],
        )
        .unwrap();
    let resources = MassCalculator::new(&params).assess_pq_transaction(&exact.as_verifiable()).unwrap();
    assert_eq!(resources.estimated_serialized_size, 3_935);
    assert_eq!(resources.non_contextual_masses.compute_mass, MINIMUM_FEE);
    assert_eq!(resources.non_contextual_masses.transient_mass, 15_740);
    assert_eq!(resources.contextual_masses.storage_mass, 0);
    assert_eq!(resources.minimum_relay_fee, MINIMUM_FEE);
    assert_eq!(resources.fee, MINIMUM_FEE);
    let exact_id = exact.tx.id();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(client.submit_transaction((&exact.tx).into(), false).await.unwrap(), exact_id);
    wait_for_mempool_ids(&[&client, &peer_client], &[exact_id]).await;
    for rpc in [&client, &peer_client] {
        assert_eq!(rpc.get_mempool_entry(exact_id, false, false).await.unwrap().fee, MINIMUM_FEE);
    }
    mine(&client, &peer_client, &miner_address, Some(exact_id)).await;
    sink = mine(&client, &peer_client, &miner_address, None).await;
    let accepted = capture_payment_checkpoint(&client, sink, &addresses).await;
    verify_payment_checkpoint(&peer_client, sink, &addresses, &accepted).await;
    assert!(accepted.1.iter().all(|entry| entry.outpoint != funding[0].outpoint));
    let exact_outputs = accepted.1.iter().filter(|entry| entry.outpoint.transaction_id == exact_id).collect::<Vec<_>>();
    assert_eq!(exact_outputs.len(), 1, "send-all of the selected input must not manufacture change");
    assert_eq!(exact_outputs[0].outpoint.index, 0);
    assert_eq!(exact_outputs[0].address.as_ref(), Some(&recipient_address));
    assert_eq!(exact_outputs[0].utxo_entry.amount, value - MINIMUM_FEE);
    assert!(!exact_outputs[0].utxo_entry.is_coinbase);
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    eprintln!(
        "PQ_PAYMENT_FEE_BOUNDARY PASS: below=4802 consensus_validator=accepted ordinary_relay=rejected minimum=4803 accepted={exact_id} rejected={below_id} outputs=1"
    );

    // Eight separately authorized, independent real-reward payments. Keep the
    // queue finite, observe both complete mempools before mining, then require
    // an empty queue, exact accepted effects and successful post-reopen work.
    // Native relay's 500ms broadcast cadence is pacing, not a TPS measurement.
    let workload_started = Instant::now();
    let mut payments = Vec::new();
    let mut ids = Vec::new();
    let mut submission_instants = Vec::new();
    let mut assessed_shapes = Vec::new();
    for entry in &funding[1..] {
        let amount = entry.utxo_entry.amount;
        let signed = signer
            .try_sign(
                unsigned_payment(
                    std::slice::from_ref(entry),
                    vec![
                        TransactionOutput::new(amount / 2, pay_to_address_script(&recipient_address).unwrap()),
                        TransactionOutput::new(amount - amount / 2 - WORKLOAD_FEE, pay_to_address_script(&miner_address).unwrap()),
                    ],
                    &params,
                ),
                &[],
            )
            .unwrap();
        let assessment = MassCalculator::new(&params).assess_pq_transaction(&signed.as_verifiable()).unwrap();
        assert_eq!(assessment.non_contextual_masses.compute_mass, 4_921);
        assert_eq!(assessment.non_contextual_masses.transient_mass, 15_940);
        // One reward split into two outputs adds storage mass, unlike the
        // multi-input consolidation shapes. Independently apply the relaxed
        // one-input harmonic formula to the actual monetary values.
        let storage = signed.tx.outputs.iter().map(|output| params.storage_mass_parameter / output.value).sum::<u64>()
            - params.storage_mass_parameter / amount;
        assert_eq!(storage, 681);
        assert_eq!(assessment.contextual_masses.storage_mass, storage);
        assert_eq!(assessment.fee, WORKLOAD_FEE);
        assessed_shapes.push(serde_json::json!({
            "transaction_id": signed.tx.id().to_string(), "inputs": signed.tx.inputs.len(), "outputs": signed.tx.outputs.len(),
            "witness_bytes": signed.tx.inputs.iter().map(|input| input.signature_script.len()).sum::<usize>(),
            "estimated_serialized_bytes": assessment.estimated_serialized_size,
            "compute_mass": assessment.non_contextual_masses.compute_mass,
            "transient_mass": assessment.non_contextual_masses.transient_mass,
            "storage_mass": assessment.contextual_masses.storage_mass,
            "fee_atoms": assessment.fee.to_string(), "minimum_relay_fee_atoms": assessment.minimum_relay_fee.to_string()
        }));
        tokio::time::sleep(Duration::from_millis(600)).await;
        let submission_started = Instant::now();
        assert_eq!(client.submit_transaction((&signed.tx).into(), false).await.unwrap(), signed.tx.id());
        submission_instants.push(submission_started);
        ids.push(signed.tx.id());
        payments.push(signed.tx);
        wait_for_mempool_ids(&[&client, &peer_client], &ids).await;
    }
    assert_eq!(ids.len(), PAYMENTS);
    let containing_block = mine_payments(&client, &peer_client, &miner_address, &ids).await;
    sink = mine(&client, &peer_client, &miner_address, None).await;
    let expected = capture_payment_checkpoint(&client, sink, &addresses).await;
    verify_payment_checkpoint(&peer_client, sink, &addresses, &expected).await;
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    assert!(funding.iter().all(|spent| expected.1.iter().all(|entry| entry.outpoint != spent.outpoint)));
    let block = peer_client.get_block(containing_block, true).await.unwrap();
    let observed = block.transactions.into_iter().map(|tx| Transaction::try_from(tx).unwrap()).collect::<Vec<_>>();
    for payment in &payments {
        let actual = observed.iter().find(|tx| tx.id() == payment.id()).unwrap();
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(actual), kaspa_consensus_core::hashing::tx::hash(payment));
        let effects = expected.1.iter().filter(|entry| entry.outpoint.transaction_id == payment.id()).collect::<Vec<_>>();
        assert_eq!(effects.len(), 2);
        for (index, owner) in [&recipient_address, &miner_address].into_iter().enumerate() {
            let entry = effects.iter().find(|entry| entry.outpoint.index == index as u32).unwrap();
            assert_eq!(entry.address.as_ref(), Some(owner));
            assert_eq!(entry.utxo_entry.amount, payment.outputs[index].value);
            assert_eq!(entry.utxo_entry.script_public_key, payment.outputs[index].script_public_key);
            assert!(!entry.utxo_entry.is_coinbase);
        }
    }
    let queue_drained_ms = workload_started.elapsed().as_millis();
    let accepted_observation = Instant::now();
    let submit_to_observed_acceptance_ms =
        submission_instants.iter().map(|submitted| accepted_observation.duration_since(*submitted).as_millis()).collect::<Vec<_>>();
    let workload_checkpoint = sink;
    let directory = peer.args.read().appdir.clone();
    peer_client.disconnect().await.unwrap();
    drop(peer_client);
    peer = peer.reopen(32);
    assert_eq!(peer.args.read().appdir, directory);
    let peer_client = peer.start().await;
    peer_client.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
    assert!(peer_client.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    verify_payment_checkpoint(&peer_client, sink, &addresses, &expected).await;
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
    eventually(
        || async { peer_client.get_connected_peer_info().await.unwrap().peer_info.len() == 1 },
        "reopened workload peer did not reconnect",
    )
    .await;
    let change = expected.1.iter().find(|entry| entry.outpoint.transaction_id == ids[0] && entry.outpoint.index == 1).unwrap();
    let resumed = signer
        .try_sign(
            unsigned_payment(
                std::slice::from_ref(change),
                vec![TransactionOutput::new(
                    change.utxo_entry.amount - MINIMUM_FEE,
                    pay_to_address_script(&recipient_address).unwrap(),
                )],
                &params,
            ),
            &[],
        )
        .unwrap();
    let resumed_id = resumed.tx.id();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(peer_client.submit_transaction((&resumed.tx).into(), false).await.unwrap(), resumed_id);
    wait_for_mempool_ids(&[&client, &peer_client], &[resumed_id]).await;
    mine(&client, &peer_client, &miner_address, Some(resumed_id)).await;
    sink = mine(&client, &peer_client, &miner_address, None).await;
    let recovered = capture_payment_checkpoint(&client, sink, &addresses).await;
    verify_payment_checkpoint(&peer_client, sink, &addresses, &recovered).await;
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    assert!(recovered.1.iter().all(|entry| entry.outpoint != change.outpoint));
    let effects = recovered.1.iter().filter(|entry| entry.outpoint.transaction_id == resumed_id).collect::<Vec<_>>();
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].outpoint.index, 0);
    assert_eq!(effects[0].address.as_ref(), Some(&recipient_address));
    assert_eq!(effects[0].utxo_entry.amount, change.utxo_entry.amount - MINIMUM_FEE);
    assert!(!effects[0].utxo_entry.is_coinbase);
    client.disconnect().await.unwrap();
    peer_client.disconnect().await.unwrap();
    drop(client);
    drop(peer_client);
    node.shutdown();
    peer.shutdown();
    eprintln!(
        "PQ_PAYMENT_RESOURCE_REPORT {}",
        serde_json::json!({
            "schema": "qaspa.pq-node-workload.v1",
            "producer": "direct PqPaymentSigner with real mined funding; no durable wallet inventory",
            "durable_wallet_qualification": false, "sustained_capacity_qualification": false,
            "topology": {"nodes": 2, "placement": "one integration process, loopback", "peer_connections_per_node": 1},
            "logical_cpus_available": std::thread::available_parallelism().map(|n| n.get()).ok(),
            "arrival": {"kind": "finite queue before mining", "payments": PAYMENTS, "pacing_delay_ms": 600},
            "submitted": ids.len(), "accepted": payments.len(), "observed_queue_peak": PAYMENTS, "queue_final": 0,
            "arrival_and_drain_elapsed_ms": queue_drained_ms,
            "submit_to_observed_acceptance_ms": submit_to_observed_acceptance_ms,
            "latency_scope": "RPC submission start to both-node accepted checkpoint verification; own preparation excluded; includes waiting through remaining arrivals and mining to the shared observed checkpoint; no finality claim",
            "workload_checkpoint": workload_checkpoint.to_string(), "workload_checkpoint_daa_score": expected.0.to_string(),
            "shapes": assessed_shapes, "transport_bytes": serde_json::Value::Null,
            "transport_scope": "not measured by transaction size; process counters are recorded separately by the existing workflow",
            "reopened": true, "recovery_transaction": resumed_id.to_string(), "recovery_checkpoint": sink.to_string(),
            "elapsed_ms": workload_started.elapsed().as_millis()
        })
    );
    eprintln!(
        "PQ_PAYMENT_BOUNDED_WORKLOAD PASS: submitted={PAYMENTS} accepted={PAYMENTS} queue_peak={PAYMENTS} queue_final=0 queue_drained_ms={queue_drained_ms} reopened=true recovery_payment={resumed_id} elapsed_ms={}; paced finite fixture, no sustained capacity claim",
        workload_started.elapsed().as_millis()
    );
}

/// Real storage pruning with a compact PQ reward, but shortened test-only
/// depths and synthetic block hashes. This does not qualify live devnet PoW
/// or its immutable 1,080,000-blue-score pruning depth.
#[tokio::test]
async fn pq_pruned_history_preserves_compact_reward() {
    use kaspa_consensus::{config::ConfigBuilder, consensus::test_consensus::TestConsensus};
    use kaspa_consensus_core::{api::ConsensusApi, blockstatus::BlockStatus, coinbase::MinerData, tx::TransactionOutpoint};

    kaspa_alloc::init_allocator_with_default_settings();
    let config = ConfigBuilder::new(pq_devnet_params())
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.finality_depth = 2;
            p.mergeset_size_limit = 2;
            p.ghostdag_k = 2;
            p.merge_depth = 3;
            p.pruning_depth = 100;
        })
        .build();
    let consensus = TestConsensus::new(&config);
    let handles = consensus.init();
    let script = pay_to_address_script(&address(&PaymentKey::generate().unwrap())).unwrap();
    let miner = MinerData::new(script.clone(), vec![]);
    let cursor: Hash = 2u64.into();
    let mut parent = config.genesis.hash;
    let mut original_reward = None;
    for id in 1..config.pruning_depth() + config.finality_depth() + 100 {
        let hash: Hash = id.into();
        let block = consensus.build_utxo_valid_block_with_parents(hash, vec![parent], miner.clone(), vec![]);
        let reward = if hash == cursor {
            let coinbase = &block.transactions[0];
            assert_eq!(coinbase.outputs.len(), 1);
            assert_eq!(coinbase.outputs[0].script_public_key, script);
            assert_eq!(coinbase.outputs[0].value, 4_400_000_000);
            Some(TransactionOutpoint::new(coinbase.id(), 0))
        } else {
            None
        };
        assert_eq!(
            consensus.validate_and_insert_block(block.to_immutable()).virtual_state_task.await.unwrap(),
            BlockStatus::StatusUTXOValid
        );
        if let Some(outpoint) = reward {
            let entry = consensus.get_virtual_utxos(None, 1000, false).into_iter().find(|(key, _)| *key == outpoint).unwrap();
            assert!(entry.1.is_coinbase);
            assert_eq!(entry.1.script_public_key, script);
            assert_eq!(entry.1.amount, 4_400_000_000);
            original_reward = Some(entry);
            assert!(consensus.get_virtual_chain_from_block(cursor, None).is_ok());
        }
        parent = hash;
    }
    eventually(
        || async { !consensus.get_block_status(cursor).is_some_and(|status| status.has_block_body()) },
        "compact reward's producing block was not actually pruned",
    )
    .await;
    let expected = original_reward.unwrap();
    assert!(consensus.get_block(cursor).is_err());
    assert!(consensus.get_virtual_chain_from_block(cursor, None).is_err());
    assert!(consensus.get_block_acceptance_data(cursor).is_err());
    assert!(consensus.get_virtual_utxos(None, 1000, false).iter().any(|entry| entry == &expected));
    let pruning_point = consensus.pruning_point();
    assert_ne!(pruning_point, config.genesis.hash);
    assert_ne!(pruning_point, cursor);
    assert!(consensus.get_pruning_point_utxos(cursor, None, 1000, false).is_err());
    let checkpoint = consensus.get_pruning_point_utxos(pruning_point, None, 1000, false).unwrap();
    assert!(checkpoint.iter().any(|entry| entry == &expected));
    assert!(consensus.get_pruning_point_anticone_and_trusted_data().is_ok());
    assert!(consensus.get_virtual_chain_from_block(pruning_point, None).is_ok());
    consensus.shutdown(handles);
    eprintln!("PQ_PRUNED_HISTORY_COMPONENT PASS: old cursor {cursor}, current pruning point {pruning_point}");
}

async fn run_core_payment(with_observer: bool) {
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
    let mut peer = isolated_daemon(args.clone());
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

    // Disconnect with an active selected PQ subscription. Both the server's single listener and
    // its compounded parent scope must release the tracked script, without a wallet-side stop workaround.
    let subscription_context = node.rpc_core_service().subscription_context();
    let scope = UtxosChangedScope::new(vec![miner_address.clone()]);
    for _ in 0..2 {
        let subscriber = node.client_manager().new_client().await;
        subscriber.start_notify(Default::default(), scope.clone().into()).await.unwrap();
        eventually(
            || async { subscription_context.address_tracker.get_address(&miner_address).is_some_and(|(_, count)| count > 0) },
            "selected PQ subscription was not registered",
        )
        .await;
        subscriber.disconnect().await.unwrap();
        drop(subscriber);
        eventually(
            || async { subscription_context.address_tracker.get_address(&miner_address).is_none_or(|(_, count)| count == 0) },
            "disconnect did not release the selected PQ subscription",
        )
        .await;
        client.ping().await.unwrap();
    }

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
    // The N-owned extension reuses the exact Core payment fixture. Join a fresh
    // third node before submitting the maximum signed shape, so it must see
    // real mempool relay and accepted effects, not only late history sync.
    let addresses = [miner_address.clone(), recipient_address.clone()];
    let observer = if with_observer {
        let mut observer = Daemon::new_random_with_args(args, 10);
        assert_ne!(observer.args.read().appdir, node.args.read().appdir);
        assert_ne!(observer.args.read().appdir, peer.args.read().appdir);
        let rpc = observer.start().await;
        let info = rpc.get_server_info().await.unwrap();
        info.verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
        assert!(info.has_utxo_index);
        assert!(rpc.get_utxos_by_addresses(addresses.to_vec()).await.unwrap().is_empty());
        rpc.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
        let sink = client.get_block_dag_info().await.unwrap().sink;
        let expected = capture_payment_checkpoint(&client, sink, &addresses).await;
        verify_payment_checkpoint(&rpc, sink, &addresses, &expected).await;
        Some((observer, rpc))
    } else {
        None
    };
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(client.submit_transaction((&maximum.tx).into(), false).await.unwrap(), maximum_id);
    for rpc in [&client, &peer_client].into_iter().chain(observer.as_ref().map(|(_, rpc)| rpc)) {
        eventually(
            || async { rpc.get_mempool_entry(maximum_id, false, false).await.is_ok() },
            "six-input payment did not reach every connected real mempool",
        )
        .await;
        let entry = rpc.get_mempool_entry(maximum_id, false, false).await.unwrap();
        assert_eq!(entry.fee, resources.fee);
        assert_eq!(entry.transaction.mass, resources.contextual_masses.storage_mass);
        assert_eq!(entry.transaction.verbose_data.unwrap().compute_mass, resources.non_contextual_masses.compute_mass);
    }
    let maximum_block = mine(&client, &peer_client, &miner_address, Some(maximum_id)).await;
    let final_sink = mine(&client, &peer_client, &miner_address, None).await;
    assert_eq!(wait_for_utxo(&peer_client, &recipient_address, maximum_id).await.utxo_entry.amount, total / 2);
    assert_eq!(wait_for_utxo(&peer_client, &miner_address, maximum_id).await.utxo_entry.amount, total - total / 2 - FEE);
    let remaining = peer_client.get_utxos_by_addresses(vec![miner_address.clone()]).await.unwrap();
    assert!(funding.iter().all(|spent| remaining.iter().all(|entry| entry.outpoint != spent.outpoint)));

    if let Some((mut observer, rpc)) = observer {
        // Source and peer must expose the exact accepted payment and its change
        // before capturing a full indexed-state checkpoint for the third node.
        assert_eq!(wait_for_utxo(&client, &recipient_address, maximum_id).await.utxo_entry.amount, total / 2);
        assert_eq!(wait_for_utxo(&client, &miner_address, maximum_id).await.utxo_entry.amount, total - total / 2 - FEE);
        let expected = capture_payment_checkpoint(&client, final_sink, &addresses).await;
        assert!(funding.iter().all(|spent| expected.1.iter().all(|entry| entry.outpoint != spent.outpoint)));
        verify_payment_checkpoint(&peer_client, final_sink, &addresses, &expected).await;
        verify_payment_checkpoint(&rpc, final_sink, &addresses, &expected).await;
        let block = rpc.get_block(maximum_block, true).await.unwrap();
        let observed =
            block.transactions.into_iter().map(|tx| Transaction::try_from(tx).unwrap()).find(|tx| tx.id() == maximum_id).unwrap();
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(&observed), kaspa_consensus_core::hashing::tx::hash(&maximum.tx));
        let directory = observer.args.read().appdir.clone();
        rpc.disconnect().await.unwrap();
        drop(rpc);
        observer = observer.reopen(10);
        assert_eq!(observer.args.read().appdir, directory);
        let rpc = observer.start().await;
        let info = rpc.get_server_info().await.unwrap();
        info.verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
        assert!(info.has_utxo_index);
        assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        verify_payment_checkpoint(&rpc, final_sink, &addresses, &expected).await;

        // Spend the same accepted recipient output on two isolated branches.
        // Only the winning selected chain may keep a monetary effect after
        // reconnect, even though both signed transactions remain in raw blocks.
        let common_input = expected
            .1
            .iter()
            .find(|entry| entry.outpoint.transaction_id == maximum_id && entry.address.as_ref() == Some(&recipient_address))
            .unwrap();
        let conflict_value = common_input.utxo_entry.amount - FEE;
        let make_conflict = |destination: &Address| {
            recipient_signer
                .try_sign(
                    unsigned_payment(
                        std::slice::from_ref(common_input),
                        vec![TransactionOutput::new(conflict_value, pay_to_address_script(destination).unwrap())],
                        &params,
                    ),
                    std::slice::from_ref(&recipient_address),
                )
                .unwrap()
        };
        let losing = make_conflict(&recipient_address);
        let winning = make_conflict(&miner_address);
        let losing_id = losing.tx.id();
        let winning_id = winning.tx.id();
        assert_ne!(losing_id, winning_id);

        // A second, non-conflicting spend on the losing branch must be
        // reaccepted when its block is merged, not lost with the conflict.
        let independent_input = expected
            .1
            .iter()
            .find(|entry| entry.outpoint.transaction_id == maximum_id && entry.address.as_ref() == Some(&miner_address))
            .unwrap();
        let independent_value = independent_input.utxo_entry.amount - FEE;
        let independent = miner_signer
            .try_sign(
                unsigned_payment(
                    std::slice::from_ref(independent_input),
                    vec![TransactionOutput::new(independent_value, pay_to_address_script(&recipient_address).unwrap())],
                    &params,
                ),
                std::slice::from_ref(&miner_address),
            )
            .unwrap();
        let independent_id = independent.tx.id();
        assert_ne!(independent_id, losing_id);
        assert_ne!(independent_id, winning_id);
        assert_eq!(rpc.submit_transaction((&losing.tx).into(), false).await.unwrap(), losing_id);
        let losing_block = mine(&rpc, &rpc, &miner_address, Some(losing_id)).await;
        assert_eq!(rpc.submit_transaction((&independent.tx).into(), false).await.unwrap(), independent_id);
        let independent_block = mine(&rpc, &rpc, &miner_address, Some(independent_id)).await;
        let losing_tip = mine(&rpc, &rpc, &miner_address, None).await;
        assert_eq!(wait_for_utxo(&rpc, &recipient_address, losing_id).await.utxo_entry.amount, conflict_value);
        let old_independent = wait_for_utxo(&rpc, &recipient_address, independent_id).await;
        assert_eq!(old_independent.utxo_entry.amount, independent_value);
        let isolated = capture_payment_checkpoint(&rpc, losing_tip, &addresses).await;
        assert!(isolated.1.iter().all(|entry| entry.outpoint != common_input.outpoint));
        assert!(isolated.1.iter().all(|entry| entry.outpoint != independent_input.outpoint));
        assert_eq!(client.get_block_dag_info().await.unwrap().sink, final_sink);
        assert!(client.get_block(losing_block, true).await.is_err(), "partition leaked the losing branch");

        tokio::time::sleep(Duration::from_millis(600)).await;
        assert_eq!(client.submit_transaction((&winning.tx).into(), false).await.unwrap(), winning_id);
        eventually(
            || async { peer_client.get_mempool_entry(winning_id, false, false).await.is_ok() },
            "winning signed conflict did not relay to the connected peer",
        )
        .await;
        let winning_block = mine(&client, &peer_client, &miner_address, Some(winning_id)).await;
        for _ in 0..2 {
            mine(&client, &peer_client, &miner_address, None).await;
        }
        let winning_tip = mine(&client, &peer_client, &miner_address, None).await;
        assert_eq!(wait_for_utxo(&client, &miner_address, winning_id).await.utxo_entry.amount, conflict_value);
        assert!(rpc.get_block(winning_block, true).await.is_err(), "partition leaked the winning branch");
        let winning_header = Header::try_from(&client.get_block(winning_tip, true).await.unwrap().header).unwrap();
        let losing_header = Header::try_from(&rpc.get_block(losing_tip, true).await.unwrap().header).unwrap();
        assert!(winning_header.blue_work > losing_header.blue_work, "the winner must not depend on a hash tie");

        // Seed the losing bodies on the winning peer set by ordinary RPC,
        // as in the deterministic reward reorg fixture. The isolated node
        // must receive the winning branch through its actual P2P reconnect.
        for hash in [losing_block, independent_block, losing_tip] {
            let block = rpc.get_block(hash, true).await.unwrap();
            let raw = RpcRawBlock { header: Header::try_from(&block.header).unwrap().into(), transactions: block.transactions };
            let report = client.submit_block(raw, false).await.unwrap().report;
            assert!(report.is_success(), "valid competing block {hash} was rejected: {report:?}");
            eventually(
                || async { peer_client.get_block(hash, true).await.is_ok() },
                "competing block did not propagate to the connected peer",
            )
            .await;
        }
        assert_eq!(client.get_block_dag_info().await.unwrap().sink, winning_tip);
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, losing_tip);
        rpc.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
        eventually(
            || async { !rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty() },
            "isolated payment node did not reconnect",
        )
        .await;
        let merged_tip = mine(&client, &peer_client, &miner_address, None).await;
        let reconciled = capture_payment_checkpoint(&client, merged_tip, &addresses).await;
        verify_payment_checkpoint(&peer_client, merged_tip, &addresses, &reconciled).await;
        verify_payment_checkpoint(&rpc, merged_tip, &addresses, &reconciled).await;
        assert!(reconciled.1.iter().all(|entry| entry.outpoint != common_input.outpoint));
        assert!(reconciled.1.iter().all(|entry| entry.outpoint.transaction_id != losing_id));
        assert!(reconciled.1.iter().all(|entry| entry.outpoint != independent_input.outpoint));
        let reaccepted = reconciled.1.iter().filter(|entry| entry.outpoint.transaction_id == independent_id).collect::<Vec<_>>();
        assert_eq!(reaccepted.len(), 1);
        assert_eq!(reaccepted[0].outpoint, old_independent.outpoint);
        assert_eq!(reaccepted[0].address, old_independent.address);
        assert_eq!(reaccepted[0].utxo_entry.amount, independent_value);
        assert_eq!(reaccepted[0].utxo_entry.script_public_key, old_independent.utxo_entry.script_public_key);
        assert!(!reaccepted[0].utxo_entry.is_coinbase);
        assert!(reaccepted[0].utxo_entry.block_daa_score > old_independent.utxo_entry.block_daa_score);
        let accepted = reconciled.1.iter().filter(|entry| entry.outpoint.transaction_id == winning_id).collect::<Vec<_>>();
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].utxo_entry.amount, conflict_value);
        assert_eq!(accepted[0].address.as_ref(), Some(&miner_address));
        assert!(!accepted[0].utxo_entry.is_coinbase);
        let history = rpc.get_virtual_chain_from_block(losing_tip, true, None).await.unwrap();
        assert!(history.removed_chain_block_hashes.contains(&losing_block));
        assert!(history.removed_chain_block_hashes.contains(&independent_block));
        assert!(history.removed_chain_block_hashes.contains(&losing_tip));
        assert!(history.added_chain_block_hashes.contains(&winning_block));
        assert!(history.accepted_transaction_ids.iter().any(|entry| entry.accepted_transaction_ids.contains(&winning_id)));
        assert!(history.accepted_transaction_ids.iter().all(|entry| !entry.accepted_transaction_ids.contains(&losing_id)));
        assert_eq!(
            history.accepted_transaction_ids.iter().filter(|entry| entry.accepted_transaction_ids.contains(&independent_id)).count(),
            1
        );
        assert!(rpc.get_block(losing_block, true).await.is_ok(), "removed chain block must remain in the DAG");
        eprintln!(
            "PQ_PAYMENT_CONFLICT_REORG PASS: removed {losing_id}, accepted {winning_id}, reaccepted {independent_id}, sink {merged_tip}"
        );

        rpc.disconnect().await.unwrap();
        drop(rpc);
        observer.shutdown();
        eprintln!(
            "PQ_PAYMENT_THREE_NODE_REOPEN PASS: payment {maximum_id}, block {maximum_block}, sink {final_sink}, indexed entries {}",
            expected.1.len()
        );
    }

    qualify_payment_shape_matrix(&client, &peer_client, &addresses, &miner_signer, &params, &maximum.tx.inputs[0].signature_script)
        .await;

    client.disconnect().await.unwrap();
    peer_client.disconnect().await.unwrap();
    drop(client);
    drop(peer_client);
    node.shutdown();
    peer.shutdown();
}
