//! Controlled Linux qualification with disposable keys, real PoW, gRPC,
//! mempool relay and accepted UTXOs. Mining also checks a third node's
//! persisted payment state. No wallet storage/H3 claim.

pub(crate) mod load;
pub(crate) mod testnet3;

use crate::common::daemon::{ClientManager, Daemon};
use crate::profile_evidence;
use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus::processes::coinbase::CoinbaseManager;
use kaspa_consensus_core::{
    api::args::TransactionValidationArgs,
    block::{TemplateBuildMode, TemplateTransactionSelector},
    blockstatus::BlockStatus,
    coinbase::MinerData,
    config::params::{Params, PqProfile, pq_devnet_params},
    constants::{PQ_PAYMENT_CONTRACT_VERSION, PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE},
    hashing::sighash::pq_payment_signing_message,
    header::Header,
    mass::MassCalculator as NodeMassCalculator,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{MutableTransaction, PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutput},
};
use kaspa_consensusmanager::ConsensusManager;
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_mldsa::{PaymentKey, payment_commitment_for_suite};
use kaspa_notify::scope::UtxosChangedScope;
use kaspa_rpc_core::{RpcBlockColor, RpcRawBlock, RpcTransactionOutpoint, RpcUtxosByAddressesEntry, api::rpc::RpcApi};
use kaspa_txscript::{pay_to_address_script, pq_signature_script, script_class::ScriptClass};
use kaspa_utils::networking::ContextualNetAddress;
use kaspa_wallet_core::tx::{MassCalculator, PqPaymentSigner, SignerT};
use kaspa_wrpc_server::address::WrpcNetAddress;
use kaspad_lib::args::Args;
use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

fn isolated_daemon(mut args: Args) -> Daemon {
    Daemon::fill_args_with_random_ports(&mut args);
    // Explicitly retain loopback for this qualification pair's unsafe RPC and P2P
    // listeners even if the shared harness defaults change, preserving random ports.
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
    address_for_profile(PqProfile::Devnet1, key)
}

fn address_for_profile(profile: PqProfile, key: &PaymentKey) -> Address {
    assert_eq!(profile.payment_suite(), key.suite());
    let commitment = payment_commitment_for_suite(profile.payment_suite(), key.public_key().as_bytes()).unwrap();
    Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &commitment).unwrap()
}

fn profile_args(profile: PqProfile) -> Args {
    Args {
        pq_devnet: profile == PqProfile::Devnet1,
        pq_testnet: profile == PqProfile::Testnet2,
        pq_testnet_3: profile == PqProfile::Testnet3,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        outbound_target: 0,
        ..Default::default()
    }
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
    mine_payments_with_pool(client, peer, payout, expected_transactions, None).await
}

async fn mine_payments_with_pool(
    client: &GrpcClient,
    peer: &GrpcClient,
    payout: &Address,
    expected_transactions: &[Hash],
    pool: Option<Arc<rayon::ThreadPool>>,
) -> Hash {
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
    block.header.nonce = if let Some(pool) = pool {
        tokio::task::spawn_blocking(move || load::solve(&header, &pool, Instant::now() + Duration::from_secs(120))).await.unwrap()
    } else {
        let state = kaspa_pow::State::new(&header);
        (0..1_000_000).find(|nonce| state.check_pow(*nonce).0).expect("controlled easy-PoW target was not solved")
    };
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

/// This public-profile fixture needs roughly 600,000 nonce checks per block on average.
/// The controlled pilot's one-million-nonce limit would randomly fail about 19% of blocks.
/// Keep searching the ordinary template without changing its timestamp, target or consensus params.
struct PublicMiningProgress {
    deadline: Instant,
    blocks: u64,
    nonce_checks: u64,
    search_elapsed: Duration,
    pool: Option<Arc<rayon::ThreadPool>>,
}

async fn mine_public_payment_block(
    client: &GrpcClient,
    peer: &GrpcClient,
    payout: &Address,
    expected_transaction: Option<Hash>,
    progress: &mut PublicMiningProgress,
) -> Hash {
    assert!(progress.blocks < 1_020, "bounded public maturity/payment scenario mined too many blocks");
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
    .expect("public-profile payment did not reach an ordinary mining template");
    // This linear scenario stays below the minimum sampled DAA window. Neither
    // easier bits nor the pilot's shortened maturity may silently substitute for the public profile.
    assert_eq!(block.header.bits, 0x1e1b_f647);
    for transaction in &block.transactions {
        assert!(
            transaction
                .outputs
                .iter()
                .all(|output| { ScriptClass::from_script(&output.script_public_key) == ScriptClass::PubKeyMLDSAHash })
        );
    }
    let header = Header::try_from(&block.header).unwrap();
    let deadline = progress.deadline.min(Instant::now() + Duration::from_secs(120));
    let pool = progress.pool.clone();
    let (nonce, checks, elapsed) = tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        if let Some(pool) = pool {
            let (nonce, checks) = load::solve_counted(&header, &pool, deadline);
            return (nonce, checks, started.elapsed());
        }
        let state = kaspa_pow::State::new(&header);
        let mut nonce = 0u64;
        loop {
            // A cancelled async test must not leave an unbounded blocking miner behind.
            // This wall-time bound is a harness limit, never an alternate PoW rule.
            if nonce & 0xfff == 0 {
                assert!(Instant::now() < deadline, "public-profile PoW search exceeded its wall-time budget");
            }
            if state.check_pow(nonce).0 {
                return (nonce, nonce.checked_add(1).unwrap(), started.elapsed());
            }
            nonce = nonce.checked_add(1).expect("public-profile nonce space exhausted");
        }
    })
    .await
    .expect("bounded public-profile mining worker failed");
    block.header.nonce = nonce;
    let solved = Header::try_from(&block.header).unwrap();
    assert!(kaspa_pow::State::new(&solved).check_pow(solved.nonce).0);
    let hash = solved.hash;
    let report = client.submit_block(block, false).await.unwrap().report;
    assert!(report.is_success(), "public-profile ordinary block admission rejected solved block: {report:?}");
    for rpc in [client, peer] {
        eventually(
            || async { rpc.get_block_dag_info().await.unwrap().sink == hash },
            "public-profile solved block did not become both peers' sink",
        )
        .await;
    }
    progress.blocks += 1;
    progress.nonce_checks += checks;
    progress.search_elapsed += elapsed;
    if progress.blocks.is_multiple_of(100) {
        eprintln!(
            "PQ_TESTNET_MINING_PROGRESS blocks={} nonce_checks={} search_ms={} daa={}",
            progress.blocks,
            progress.nonce_checks,
            progress.search_elapsed.as_millis(),
            client.get_block_dag_info().await.unwrap().virtual_daa_score
        );
    }
    hash
}

async fn verify_public_payment_history(client: &GrpcClient, start: Hash, containing_block: Hash, expected: &Transaction) -> Hash {
    let block = client.get_block(containing_block, true).await.unwrap();
    let observed =
        block.transactions.into_iter().map(|tx| Transaction::try_from(tx).unwrap()).find(|tx| tx.id() == expected.id()).unwrap();
    assert_eq!(&observed, expected);
    assert_eq!(kaspa_consensus_core::hashing::tx::hash(&observed), kaspa_consensus_core::hashing::tx::hash(expected));
    let history = client.get_virtual_chain_from_block(start, true, None).await.unwrap();
    assert!(history.removed_chain_block_hashes.is_empty());
    assert!(history.added_chain_block_hashes.contains(&containing_block));
    let expected_id = expected.id();
    let accepting_blocks = history
        .accepted_transaction_ids
        .iter()
        .flat_map(|entry| {
            entry.accepted_transaction_ids.iter().filter(move |id| **id == expected_id).map(move |_| entry.accepting_block_hash)
        })
        .collect::<Vec<_>>();
    assert_eq!(accepting_blocks.len(), 1, "payment must appear exactly once in actual accepted-ID history");
    accepting_blocks[0]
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
            let actual_by_outpoint = actual.iter().map(|entry| (entry.outpoint, entry)).collect::<HashMap<_, _>>();
            after.sink == sink
                && after.virtual_daa_score == before.virtual_daa_score
                && actual.len() == expected.1.len()
                && actual_by_outpoint.len() == actual.len()
                && expected.1.iter().all(|entry| {
                    actual_by_outpoint
                        .get(&entry.outpoint)
                        .is_some_and(|other| other.address == entry.address && other.utxo_entry == entry.utxo_entry)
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
    assert!(
        signing_error.to_string().contains("unsupported or inconsistent PQ payment resource shape"),
        "expected signer preflight to reject the seven-input resource shape, got {signing_error}"
    );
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
    let mut qualification = Box::pin(run_core_payment(PqProfile::Devnet1, false, &[]));
    let completed = tokio::time::timeout(Duration::from_secs(180), qualification.as_mut()).await;
    assert!(completed.is_ok(), "controlled PQ payment scenario timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_payment_three_node_relay_and_reopen() {
    let mut qualification = Box::pin(run_core_payment(PqProfile::Devnet1, true, &[]));
    let completed = tokio::time::timeout(Duration::from_secs(180), qualification.as_mut()).await;
    assert!(completed.is_ok(), "controlled PQ payment scenario timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_payload_three_node_relay_and_reopen() {
    // Binary application data, including zero and non-UTF8 bytes, must survive
    // signing, real RPC/P2P relay, mining, accepted state and persisted reopen.
    let payload = b"Qaspa signed application data\x00\xff";
    let mut qualification = Box::pin(run_core_payment(PqProfile::Devnet1, true, payload));
    let completed = tokio::time::timeout(Duration::from_secs(180), qualification.as_mut()).await;
    assert!(completed.is_ok(), "controlled PQ payload scenario timed out");
    eprintln!(
        "PQ_PAYLOAD_RELAY_REOPEN PASS: payload_bytes={} archive_nodes=3; finite fixture, not full-genesis retention",
        payload.len()
    );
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
#[ignore = "real public target and 1000-DAA maturity; run explicitly from the retained release integration binary"]
async fn pq_testnet_payment_maturity_peer_reopen_and_spend() {
    // Keep the future owned until timeout unwinding so the existing daemon guard
    // retains failed fixture directories. No changed consensus rules or synthetic clock.
    const BUDGET: Duration = Duration::from_secs(60 * 60);
    let mut qualification = Box::pin(run_public_payment_qualification(PqProfile::Testnet2, Instant::now() + BUDGET));
    tokio::time::timeout(BUDGET, qualification.as_mut()).await.expect("public-profile qualification exceeded one hour");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "private Testnet3 real PoW, 1000 DAA and retained payment state, run in release mode"]
async fn pq_testnet3_payment_maturity_peer_reopen_and_spend() {
    const BUDGET: Duration = Duration::from_secs(60 * 60);
    let mut qualification = Box::pin(run_public_payment_qualification(PqProfile::Testnet3, Instant::now() + BUDGET));
    tokio::time::timeout(BUDGET, qualification.as_mut()).await.expect("Testnet3 payment qualification exceeded one hour");
}

async fn run_public_payment_qualification(profile: PqProfile, deadline: Instant) {
    const FEE: u64 = 100_000;
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let started = Instant::now();
    let params = profile.params();
    let candidate = profile == PqProfile::Testnet3;
    if candidate {
        testnet3::verify_profile(&params);
    } else {
        assert_eq!(profile, PqProfile::Testnet2);
        assert_eq!(params.genesis.hash.to_string(), "b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4");
        assert_eq!(params.genesis.timestamp, 1_797_724_800_000);
    }
    assert_eq!(params.genesis.bits, 0x1e1b_f647);
    assert_eq!(params.target_time_per_block(), 100);
    assert_eq!(params.coinbase_maturity(), 1_000);
    assert!(!params.skip_proof_of_work);
    assert!(params.dns_seeders.is_empty());
    assert!(params.genesis.build_genesis_transactions().iter().all(|tx| tx.outputs.is_empty()));
    assert!(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() >= params.genesis.timestamp as u128
    );
    eprintln!("PQ_EFFECTIVE_PROFILE {}", profile_evidence::effective_profile(&params));
    let chain = params.pq_chain_id.unwrap();
    let args = Args { ram_scale: 0.25, async_threads: 2, ..profile_args(profile) };
    let mut node = isolated_daemon(args.clone());
    let mut peer = isolated_daemon(args);
    let client = node.start().await;
    let peer_client = peer.start().await;
    let (backup, miner, recipient) = if candidate {
        let (backup, miner, recipient) = testnet3::Backup::covered_keys();
        (Some(backup), miner, recipient)
    } else {
        (None, PaymentKey::generate().unwrap(), PaymentKey::generate().unwrap())
    };
    let miner_address = address_for_profile(profile, &miner);
    let recipient_address = address_for_profile(profile, &recipient);
    let addresses = [miner_address.clone(), recipient_address.clone()];
    let miner_signer = PqPaymentSigner::new(chain, vec![miner]).unwrap();
    let original_recipient = (!candidate).then_some(recipient);
    for rpc in [&client, &peer_client] {
        let info = rpc.get_server_info().await.unwrap();
        info.verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
        assert!(info.has_utxo_index);
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
        assert!(rpc.get_utxos_by_addresses(addresses.to_vec()).await.unwrap().is_empty());
    }
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
    eventually(
        || async {
            client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
                && peer_client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
        },
        "public-profile loopback peer pair did not connect",
    )
    .await;
    let mut mining = PublicMiningProgress {
        deadline,
        blocks: 0,
        nonce_checks: 0,
        search_elapsed: Duration::ZERO,
        pool: candidate.then(load::pool),
    };
    let first_block = mine_public_payment_block(&client, &peer_client, &miner_address, None, &mut mining).await;
    let reward_block = mine_public_payment_block(&client, &peer_client, &miner_address, None, &mut mining).await;
    let reward = Transaction::try_from(client.get_block(reward_block, true).await.unwrap().transactions[0].clone()).unwrap();
    assert!(reward.is_coinbase());
    let funding = wait_for_utxo(&client, &miner_address, reward.id()).await;
    assert!(funding.utxo_entry.is_coinbase);
    assert!(funding.utxo_entry.amount > 2 * FEE);
    assert_eq!(funding.address.as_ref(), Some(&miner_address));
    assert_eq!(funding.utxo_entry.script_public_key, pay_to_address_script(&miner_address).unwrap());
    for rpc in [&client, &peer_client] {
        let reward_info = rpc.get_block_reward_info(first_block).await.unwrap();
        assert_eq!(reward_info.block_color, RpcBlockColor::Blue);
        assert_eq!(reward_info.merging_chain_block_hash, Some(reward_block));
        assert_eq!(reward_info.reward_amount, Some(funding.utxo_entry.amount));
    }

    let maturity_score = funding.utxo_entry.block_daa_score + params.coinbase_maturity();
    let mut sink = reward_block;
    loop {
        let score = client.get_block_dag_info().await.unwrap().virtual_daa_score;
        assert!(score < maturity_score, "linear mining skipped the exact pre-maturity boundary");
        if score == maturity_score - 1 {
            break;
        }
        sink = mine_public_payment_block(&client, &peer_client, &miner_address, None, &mut mining).await;
    }
    for rpc in [&client, &peer_client] {
        assert!(rpc.get_server_info().await.unwrap().is_synced, "public-profile pair must be ready before payment relay");
    }
    let before = capture_payment_checkpoint(&client, sink, &addresses).await;
    assert_eq!(before.0, maturity_score - 1);
    verify_payment_checkpoint(&peer_client, sink, &addresses, &before).await;
    let total = funding.utxo_entry.amount;
    let payment_value = total / 2;
    let payment = |value| {
        let mut unsigned = unsigned_payment(
            std::slice::from_ref(&funding),
            vec![
                TransactionOutput::new(value, pay_to_address_script(&recipient_address).unwrap()),
                TransactionOutput::new(total - value - FEE, pay_to_address_script(&miner_address).unwrap()),
            ],
            &params,
        );
        if candidate {
            unsigned.tx.payload = (0..17_528).map(|i| i as u8).collect();
            unsigned.tx.finalize();
        }
        miner_signer.try_sign(unsigned, std::slice::from_ref(&miner_address)).unwrap()
    };
    // Distinct output values keep rejection caching from masking the later boundary acceptance.
    let immature = payment(payment_value + 1);
    let immature_id = immature.tx.id();
    let rejection = client.submit_transaction((&immature.tx).into(), false).await.unwrap_err();
    assert!(
        rejection.to_string().contains("coinbase maturity period of 1000"),
        "expected ordinary maturity rejection, got {rejection}"
    );
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    for rpc in [&client, &peer_client] {
        verify_payment_checkpoint(rpc, sink, &addresses, &before).await;
    }
    let boundary_sink = mine_public_payment_block(&client, &peer_client, &miner_address, None, &mut mining).await;
    assert_eq!(client.get_block_dag_info().await.unwrap().virtual_daa_score, maturity_score);
    assert_eq!(peer_client.get_block_dag_info().await.unwrap().virtual_daa_score, maturity_score);
    let signed = payment(payment_value);
    let payment_id = signed.tx.id();
    assert_ne!(payment_id, immature_id);
    let resources = MassCalculator::new(&params).assess_pq_transaction(&signed.as_verifiable()).unwrap();
    assert_eq!(resources.fee, FEE);
    assert_eq!(signed.tx.mass(), resources.contextual_masses.storage_mass);
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(client.submit_transaction((&signed.tx).into(), false).await.unwrap(), payment_id);
    wait_for_mempool_ids(&[&client, &peer_client], &[payment_id]).await;
    if candidate {
        testnet3::check_relay([&client, &peer_client], &signed, FEE).await;
    }
    // The peer mines the payment it learned through real relay, not through a copied RPC submission.
    let containing_block = mine_public_payment_block(&peer_client, &client, &miner_address, Some(payment_id), &mut mining).await;
    sink = mine_public_payment_block(&peer_client, &client, &miner_address, None, &mut mining).await;
    let received = wait_for_utxo(&client, &recipient_address, payment_id).await;
    assert_eq!(received.utxo_entry.amount, payment_value);
    assert!(!received.utxo_entry.is_coinbase);
    let change = wait_for_utxo(&client, &miner_address, payment_id).await;
    assert_eq!(change.utxo_entry.amount, total - payment_value - FEE);
    let checkpoint = capture_payment_checkpoint(&client, sink, &addresses).await;
    assert!(checkpoint.1.iter().all(|entry| entry.outpoint != funding.outpoint));
    verify_payment_checkpoint(&peer_client, sink, &addresses, &checkpoint).await;
    let payment_accepting_block = verify_public_payment_history(&client, boundary_sink, containing_block, &signed.tx).await;
    assert_eq!(
        verify_public_payment_history(&peer_client, boundary_sink, containing_block, &signed.tx).await,
        payment_accepting_block
    );
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;

    let mut matrix_history = Vec::new();
    let checkpoint = if let Some(backup) = backup.as_ref() {
        testnet3::check_outputs([&client, &peer_client], &checkpoint, &addresses, &signed.tx).await;
        let matrix = testnet3::Matrix { nodes: [&client, &peer_client], addresses: &addresses, signer: &miner_signer, backup };
        (sink, matrix_history) = matrix.run(sink, change, &mut mining).await;
        capture_payment_checkpoint(&client, sink, &addresses).await
    } else {
        checkpoint
    };

    let directory = peer.args.read().appdir.clone();
    peer_client.disconnect().await.unwrap();
    drop(peer_client);
    peer = peer.reopen(32);
    assert_eq!(peer.args.read().appdir, directory);
    let peer_client = peer.start().await;
    peer_client.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
    assert!(peer_client.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    // Verify persisted state while disconnected: a subsequent resync cannot hide missing disk state.
    verify_payment_checkpoint(&peer_client, sink, &addresses, &checkpoint).await;
    assert_eq!(
        verify_public_payment_history(&peer_client, boundary_sink, containing_block, &signed.tx).await,
        payment_accepting_block
    );
    for (tx, containing, accepting) in &matrix_history {
        assert_eq!(verify_public_payment_history(&peer_client, boundary_sink, *containing, tx).await, *accepting);
    }
    let recipient = match backup.as_ref() {
        Some(backup) => backup.restored_key(kaspa_wallet_core::storage::KeyRole::Receive),
        None => original_recipient.unwrap(),
    };
    assert_eq!(address_for_profile(profile, &recipient), recipient_address);
    let recipient_signer = PqPaymentSigner::new(chain, vec![recipient]).unwrap();
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
    eventually(
        || async {
            peer_client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
                && peer_client.get_server_info().await.unwrap().is_synced
                && client.get_server_info().await.unwrap().is_synced
        },
        "reopened public-profile peer did not become connected and ready",
    )
    .await;
    let spend_fee = if candidate { 8290 } else { FEE };
    let spend = recipient_signer
        .try_sign(
            unsigned_payment(
                std::slice::from_ref(&received),
                vec![TransactionOutput::new(payment_value - spend_fee, pay_to_address_script(&miner_address).unwrap())],
                &params,
            ),
            std::slice::from_ref(&recipient_address),
        )
        .unwrap();
    let spend_id = spend.tx.id();
    assert_eq!(MassCalculator::new(&params).assess_pq_transaction(&spend.as_verifiable()).unwrap().fee, spend_fee);
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(peer_client.submit_transaction((&spend.tx).into(), false).await.unwrap(), spend_id);
    wait_for_mempool_ids(&[&client, &peer_client], &[spend_id]).await;
    if candidate {
        testnet3::check_relay([&client, &peer_client], &spend, spend_fee).await;
    }
    let spend_block = mine_public_payment_block(&client, &peer_client, &miner_address, Some(spend_id), &mut mining).await;
    sink = mine_public_payment_block(&client, &peer_client, &miner_address, None, &mut mining).await;
    let returned = wait_for_utxo(&client, &miner_address, spend_id).await;
    assert_eq!(returned.utxo_entry.amount, payment_value - spend_fee);
    assert!(!returned.utxo_entry.is_coinbase);
    let final_checkpoint = capture_payment_checkpoint(&client, sink, &addresses).await;
    assert!(final_checkpoint.1.iter().all(|entry| entry.outpoint != received.outpoint));
    assert!(final_checkpoint.1.iter().all(|entry| entry.outpoint != funding.outpoint));
    verify_payment_checkpoint(&peer_client, sink, &addresses, &final_checkpoint).await;
    if candidate {
        testnet3::check_outputs([&client, &peer_client], &final_checkpoint, &addresses, &spend.tx).await;
    }
    let spend_accepting_block = verify_public_payment_history(&client, boundary_sink, spend_block, &spend.tx).await;
    assert_eq!(verify_public_payment_history(&peer_client, boundary_sink, spend_block, &spend.tx).await, spend_accepting_block);
    for rpc in [&client, &peer_client] {
        assert_eq!(verify_public_payment_history(rpc, boundary_sink, containing_block, &signed.tx).await, payment_accepting_block);
        let history = rpc.get_virtual_chain_from_block(boundary_sink, true, None).await.unwrap();
        assert!(history.accepted_transaction_ids.iter().all(|entry| !entry.accepted_transaction_ids.contains(&immature_id)));
    }
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    client.disconnect().await.unwrap();
    peer_client.disconnect().await.unwrap();
    drop(client);
    drop(peer_client);
    node.shutdown();
    peer.shutdown();
    let mut report = serde_json::json!({
        "schema": "qaspa.pq-testnet-payment-qualification.v1", "profile": profile.name(),
        "chain_id": Hash::from_bytes(chain).to_string(), "genesis_hash": params.genesis.hash.to_string(),
        "genesis_timestamp_ms": params.genesis.timestamp, "startup_bits": "0x1e1bf647", "target_interval_ms": 100,
        "state_commitment": "muhash3072-blake2b256", "maturity_daa": 1000,
        "reopened_without_peers": true, "accepted_occurrences_per_payment": 1,
        "topology": "two loopback daemons, one host; ephemeral payment keys; ordinary RPC templates and unmodified real clock",
        "qualification_limit": "selected public consensus parameters and persisted peer payment state; no public deployment, WAN, production hashrate, durable wallet or arbitrary release-compatibility claim"
    });
    report["reward_and_maturity"] = serde_json::json!({
        "reward_entry_daa": funding.utxo_entry.block_daa_score, "rejected_at_daa": before.0, "accepted_submission_daa": maturity_score,
        "reward_atoms": total.to_string(), "payment_atoms": payment_value.to_string(), "fee_per_payment_atoms": FEE.to_string()
    });
    report["payment"] = serde_json::json!({
        "id": payment_id.to_string(), "containing_block": containing_block.to_string(), "accepting_block": payment_accepting_block.to_string()
    });
    report["post_reopen_payment"] = serde_json::json!({
        "id": spend_id.to_string(), "containing_block": spend_block.to_string(), "accepting_block": spend_accepting_block.to_string()
    });
    report["final_checkpoint"] = serde_json::json!({
        "sink": sink.to_string(), "daa": final_checkpoint.0, "indexed_entries": final_checkpoint.1.len()
    });
    report["mining"] = serde_json::json!({
        "real_mined_blocks": mining.blocks, "observed_nonce_checks": mining.nonce_checks,
        "observed_pow_search_ms": mining.search_elapsed.as_millis(), "elapsed_ms": started.elapsed().as_millis()
    });
    if candidate {
        matrix_history.insert(0, (signed.tx, containing_block, payment_accepting_block));
        matrix_history.push((spend.tx, spend_block, spend_accepting_block));
        assert_eq!(matrix_history.len(), 4);
        report["schema"] = serde_json::json!("qaspa.pq-testnet3-payment-qualification.v1");
        report["state_commitment"] = profile_evidence::effective_profile(&params)["state_commitment"]["scheme"].clone();
        report["suite"] = serde_json::json!(2);
        report["mining"]["pow_threads"] = serde_json::json!(mining.pool.as_ref().unwrap().current_num_threads());
        report["mining"]["sync_threshold_ms"] = serde_json::json!(params.expected_difficulty_window_duration_in_milliseconds() / 4);
        report["admission_version"] = serde_json::json!(3);
        report["qualification_limit"] = serde_json::json!(
            "private loopback Testnet3, encrypted disposable batch, no public deployment or durable CLI wallet claim"
        );
        report["reward_and_maturity"].as_object_mut().unwrap().remove("fee_per_payment_atoms");
        report["reward_and_maturity"]["reward_outpoint"] = serde_json::json!(funding.outpoint);
        report["reward_and_maturity"]["originating_block"] = serde_json::json!(first_block.to_string());
        report["reward_and_maturity"]["reward_block"] = serde_json::json!(reward_block.to_string());
        report["accepted_payments"] = serde_json::json!(
            matrix_history
                .iter()
                .map(|(tx, containing, accepting)| serde_json::json!({
                    "id": tx.id().to_string(), "full_hash": kaspa_consensus_core::hashing::tx::hash(tx).to_string(),
                    "inputs": tx.inputs.len(), "outputs": tx.outputs.len(), "payload_bytes": tx.payload.len(),
                    "containing_block": containing.to_string(), "accepting_block": accepting.to_string(),
                }))
                .collect::<Vec<_>>()
        );
        eprintln!("PQ_TESTNET3_PAYMENT_REPORT {report}");
        eprintln!(
            "PQ_TESTNET3_PAYMENT_E2E PASS: profile=pq-testnet-3 maturity_daa=1000 payments=4 reopened=true blocks={}",
            mining.blocks
        );
        return;
    }
    eprintln!("PQ_TESTNET_PAYMENT_REPORT {report}");
    eprintln!("PQ_TESTNET_PAYMENT_E2E PASS: profile=pq-testnet-2 maturity_daa=1000 payments=2 reopened=true blocks={}", mining.blocks);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_payment_policy_boundaries_and_bounded_workload() {
    // Keep the fixture alive until a timeout panics, so owned daemon data is
    // dropped during unwinding and the existing failure-preservation guard runs.
    let mut qualification = Box::pin(run_payment_policy_workload(PqProfile::Devnet1));
    tokio::time::timeout(Duration::from_secs(180), qualification.as_mut())
        .await
        .expect("bounded PQ policy/workload scenario timed out");
}

async fn run_payment_policy_workload(profile: PqProfile) {
    const MINIMUM_FEE: u64 = 4_803; // One canonical compact input and one output.
    const WORKLOAD_FEE: u64 = 100_000;
    const PAYMENTS: usize = 8;
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = profile.params();
    eprintln!("PQ_EFFECTIVE_PROFILE {}", profile_evidence::effective_profile(&params));
    let chain = params.pq_chain_id.unwrap();
    assert!(!params.skip_proof_of_work);
    let args = profile_args(profile);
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
    let miner_address = address_for_profile(profile, &miner);
    let recipient_address = address_for_profile(profile, &PaymentKey::generate().unwrap());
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
            "profile": profile.name(), "chain_id": Hash::from_bytes(chain).to_string(), "genesis_hash": params.genesis.hash.to_string(),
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

// This fixed workload is deliberately separate from both the eight-payment
// policy fixture and the durable wallet's operation/key lifetime qualification.
const SUSTAINED_PAYMENTS: usize = 36_000;
const SUSTAINED_INPUTS: usize = 43_200;
const SUSTAINED_PERIOD: Duration = Duration::from_millis(100);
const SUSTAINED_WINDOW: Duration = Duration::from_secs(60 * 60);
const SUSTAINED_DRAIN: Duration = Duration::from_secs(120);
const SUSTAINED_FEE: u64 = 100_000;

struct SustainedPayment {
    sequence: usize,
    preparation: Duration,
    scheduled: Instant,
    acknowledged_at: Option<Instant>,
    peer_seen_at: Option<Instant>,
    accepting_block: Option<Hash>,
    source_accepted_at: Option<Instant>,
    peer_accepted_at: Option<Instant>,
    serialized_size: u64,
    witness_bytes: usize,
    transaction_hash: Hash,
    spent: Vec<RpcTransactionOutpoint>,
    outputs: Vec<TransactionOutput>,
    input_atoms: u64,
    submitted_at: Instant,
    accepted_at: Option<Instant>,
    containing_block: Option<Hash>,
}

#[derive(Default)]
struct SustainedLedger {
    payments: HashMap<Hash, SustainedPayment>,
    submitted: usize,
    accepted: usize,
    pending_peak: usize,
    arrivals_done: Option<Instant>,
    mining_done: bool,
}

/// Prepare independent mature rewards with both ordinary validators and actual PoW.
/// Only the pilot uses historical spacing. For Testnet3 preserve every native
/// template timestamp so the sampled DAA observes the miner's actual rate.
async fn seed_sustained_funding(
    profile: PqProfile,
    node: &Daemon,
    peer: &Daemon,
    payout: &Address,
    pool: Option<Arc<rayon::ThreadPool>>,
) -> (Hash, u64) {
    struct EmptySelector;
    impl TemplateTransactionSelector for EmptySelector {
        fn select_transactions(&mut self) -> Vec<Transaction> {
            vec![]
        }
        fn reject_selection(&mut self, _: Hash) {
            panic!("empty funding selector cannot reject a transaction");
        }
        fn is_successful(&self) -> bool {
            true
        }
    }
    let managers = [node, peer]
        .map(|node| Arc::downcast::<ConsensusManager>(node.core.find(ConsensusManager::IDENT).unwrap().into_any_arc()).unwrap());
    let payout = pay_to_address_script(payout).unwrap();
    tokio::task::spawn_blocking(move || {
        let params = profile.params();
        let blocks = SUSTAINED_INPUTS as u64 + params.coinbase_maturity() + 2;
        assert!(!params.skip_proof_of_work);
        assert_eq!(profile.uses_quhash(), pool.is_some());
        let required_time = if pool.is_some() { 0 } else { blocks * params.target_time_per_block() };
        assert!(params.genesis.timestamp + required_time <= kaspa_core::time::unix_now(),
            "the immutable epoch must allow the selected funding method");
        let source = managers[0].consensus().unguarded_session_blocking();
        let peer = managers[1].consensus().unguarded_session_blocking();
        let started = Instant::now();
        let deadline = started + Duration::from_secs(if profile.uses_quhash() { 4 * 60 * 60 } else { 45 * 60 });
        let mut sink = params.genesis.hash;
        let mut nonce_checks = 0u64;
        let mut search_time = Duration::ZERO;
        for height in 1..=blocks {
            assert!(Instant::now() < deadline, "funding exceeded its setup budget at height {height}");
            let mut block = source
                .build_block_template(MinerData::new(payout.clone(), vec![]), Box::new(EmptySelector), TemplateBuildMode::Standard)
                .unwrap()
                .block;
            assert_eq!(block.header.direct_parents(), &[sink]);
            assert_eq!(block.header.blue_score, height);
            assert_eq!(block.transactions.len(), 1);
            assert!(block.transactions[0].is_coinbase());
            block.header.nonce = if let Some(pool) = &pool {
                let search_started = Instant::now();
                let (nonce, checks) = load::solve_counted(&block.header, pool, deadline);
                nonce_checks += checks;
                search_time += search_started.elapsed();
                nonce
            } else {
                block.header.timestamp = params.genesis.timestamp + height * params.target_time_per_block();
                let pow = kaspa_pow::State::new(&block.header);
                (0..1_000_000).find(|nonce| pow.check_pow(*nonce).0).expect("real funding PoW was not solved")
            };
            block.header.finalize();
            assert!(kaspa_pow::State::new(&block.header).check_pow(block.header.nonce).0);
            sink = block.header.hash;
            let block = block.to_immutable();
            let source_task = source.validate_and_insert_block(block.clone()).virtual_state_task;
            let peer_task = peer.validate_and_insert_block(block.clone()).virtual_state_task;
            let (source_result, peer_result) = futures::executor::block_on(async { futures::join!(source_task, peer_task) });
            assert_eq!(source_result.unwrap(), BlockStatus::StatusUTXOValid);
            assert_eq!(peer_result.unwrap(), BlockStatus::StatusUTXOValid);
            if pool.is_some() && (height == 100 || height % 1000 == 0 || height == blocks) {
                eprintln!(
                    "PQ_SUSTAINED_FUNDING blocks={height} elapsed_ms={} profile={} timestamp_ms={} bits={} nonce_checks={nonce_checks} search_ms={}",
                    started.elapsed().as_millis(),
                    profile.name(),
                    block.header.timestamp,
                    block.header.bits,
                    search_time.as_millis(),
                );
            } else if height % 10_000 == 0 || height == blocks {
                eprintln!(
                    "PQ_SUSTAINED_FUNDING blocks={height} elapsed_ms={} profile={}",
                    started.elapsed().as_millis(),
                    profile.name()
                );
            }
        }
        (sink, blocks)
    })
    .await
    .unwrap()
}

/// Logical regular-file lengths, not allocated blocks or physical write I/O.
/// A paused node may still compact RocksDB, so retain the number of files that
/// disappeared during the walk instead of describing the walk as atomic.
pub(super) fn workload_directory_bytes(path: &Path) -> (u64, usize) {
    let mut bytes = 0u64;
    let mut vanished = 0usize;
    for entry in std::fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let metadata = match std::fs::symlink_metadata(entry.path()) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                vanished += 1;
                continue;
            }
            Err(error) => panic!("cannot measure workload data: {error}"),
        };
        assert!(!metadata.file_type().is_symlink(), "fixture data must not alias another directory");
        if metadata.is_dir() {
            let (nested_bytes, nested_vanished) = workload_directory_bytes(&entry.path());
            bytes = bytes.checked_add(nested_bytes).unwrap();
            vanished += nested_vanished;
        } else if metadata.is_file() {
            bytes = bytes.checked_add(metadata.len()).unwrap();
        }
    }
    (bytes, vanished)
}

fn workload_process_swap_bytes() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .expect("this explicit resource qualification requires Linux procfs")
        .lines()
        .find_map(|line| {
            line.strip_prefix("VmSwap:").map(|value| value.split_whitespace().next().unwrap().parse::<u64>().unwrap() * 1024)
        })
        .expect("Linux must report this process's VmSwap")
}

fn workload_percentile(values: &mut [u128], percent: usize) -> u128 {
    assert!(!values.is_empty());
    values.sort_unstable();
    values[(values.len() * percent).div_ceil(100) - 1]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit 36000-payment real 60-minute arrival qualification; two-hour total budget"]
async fn pq_muhash_sustained_payment_resource_qualification() {
    assert_eq!(std::env::consts::OS, "linux");
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let mut qualification = Box::pin(run_sustained_payment_resource_qualification(PqProfile::Devnet1));
    tokio::time::timeout(Duration::from_secs(2 * 60 * 60), qualification.as_mut())
        .await
        .expect("sustained PQ qualification exceeded its declared total budget");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Testnet3 44,202 real funding blocks followed by the complete 60-minute workload"]
async fn pq_testnet3_sustained_payment_resource_qualification() {
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let mut qualification = Box::pin(run_sustained_payment_resource_qualification(PqProfile::Testnet3));
    tokio::time::timeout(Duration::from_secs(330 * 60), qualification.as_mut())
        .await
        .expect("Testnet3 funding and sustained qualification exceeded five and a half hours");
}

async fn run_sustained_payment_resource_qualification(profile: PqProfile) {
    let params = profile.params();
    let candidate = profile == PqProfile::Testnet3;
    let pool = candidate.then(|| {
        testnet3::verify_profile(&params);
        let pool = load::pool();
        eprintln!("PQ_TESTNET3_LOAD_HOST threads={} {}", pool.current_num_threads(), load::observe_host());
        pool
    });
    let chain = params.pq_chain_id.unwrap();
    assert_eq!(params.target_time_per_block(), SUSTAINED_PERIOD.as_millis() as u64);
    eprintln!("PQ_EFFECTIVE_PROFILE {}", profile_evidence::effective_profile(&params));
    let args = Args { ram_scale: 0.25, perf_metrics_interval_sec: 1, ..profile_args(profile) };
    let mut node = isolated_daemon(args.clone());
    let mut peer = isolated_daemon(args);
    let client = node.start().await;
    let peer_client = peer.start().await;
    for rpc in [&client, &peer_client] {
        let info = rpc.get_server_info().await.unwrap();
        info.verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
        assert!(info.has_utxo_index);
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
    }
    let directories = [node.args.read().appdir.clone().unwrap(), peer.args.read().appdir.clone().unwrap()];
    let empty_bytes = directories.each_ref().map(|path| workload_directory_bytes(Path::new(path)));
    let miner = PaymentKey::generate_for_suite(profile.payment_suite()).unwrap();
    let miner_address = address_for_profile(profile, &miner);
    let recipient_address = address_for_profile(profile, &PaymentKey::generate_for_suite(profile.payment_suite()).unwrap());
    let addresses = [miner_address.clone(), recipient_address.clone()];
    let signer = PqPaymentSigner::new(chain, vec![miner]).unwrap();
    let setup_started = Instant::now();
    if candidate {
        load::sample_storage([&client, &peer_client], &directories, setup_started).await;
    }
    let (mut funding_sink, funding_blocks) = seed_sustained_funding(profile, &node, &peer, &miner_address, pool.clone()).await;
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
    eventually(
        || async {
            client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
                && peer_client.get_connected_peer_info().await.unwrap().peer_info.len() == 1
        },
        "sustained fixture peers did not connect",
    )
    .await;
    // Exercise actual peer propagation and readiness after disconnected funding.
    // The pilot additionally needs these blocks to refresh its historical tip.
    let mut warmup_blocks = 0u64;
    loop {
        let source_info = client.get_server_info().await.unwrap();
        let peer_info = peer_client.get_server_info().await.unwrap();
        if warmup_blocks > 0 && source_info.is_synced && peer_info.is_synced {
            break;
        }
        assert!(warmup_blocks < 32, "real-clock setup did not make both connected nodes ready");
        funding_sink = load::mine(&peer_client, &client, &miner_address, None, &pool).await;
        warmup_blocks += 1;
        tokio::time::sleep(SUSTAINED_PERIOD).await;
    }
    let before = capture_payment_checkpoint(&client, funding_sink, &addresses).await;
    verify_payment_checkpoint(&peer_client, funding_sink, &addresses, &before).await;
    let mut funding = before
        .1
        .iter()
        .filter(|entry| entry.utxo_entry.is_coinbase && entry.utxo_entry.block_daa_score + params.coinbase_maturity() <= before.0)
        .cloned()
        .collect::<Vec<_>>();
    funding.sort_unstable_by_key(|entry| (entry.utxo_entry.block_daa_score, entry.outpoint.transaction_id, entry.outpoint.index));
    funding.truncate(SUSTAINED_INPUTS);
    assert_eq!(funding.len(), SUSTAINED_INPUTS);
    assert_eq!(funding.iter().map(|entry| entry.outpoint).collect::<HashSet<_>>().len(), SUSTAINED_INPUTS);
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    if candidate {
        load::plan(&funding, &addresses, &params);
    }
    let prepared_bytes = directories.each_ref().map(|path| workload_directory_bytes(Path::new(path)));
    let setup_elapsed_ms = setup_started.elapsed().as_millis();
    let system = client.get_system_info().await.unwrap();
    let baseline_metrics = client.get_metrics(true, true, true, true, false, false).await.unwrap();
    let baseline_peer_metrics = peer_client.get_metrics(false, true, true, true, false, false).await.unwrap();
    let funding_label = if candidate { "real_clock_funding_blocks" } else { "historical_funding_blocks" };
    let funding_scope = if candidate {
        "unmodified real-clock templates and ordinary PoW on both validators, excluded from live arrival timing"
    } else {
        "valid historical prefix at immutable genesis + height * target interval; ordinary PoW and validators; excluded from live arrival timing"
    };
    eprintln!(
        "PQ_SUSTAINED_BEGIN {}",
        serde_json::json!({
            "profile": profile.name(), "system": system,
            "approved_target": {"payments_per_second": 10, "arrival_seconds": 3600, "linux_arch": "x86_64", "cpus": 4, "ram_gib": 16, "storage": "SSD", "bandwidth_mbit_per_second": 100},
            "actual": {"os": std::env::consts::OS, "arch": std::env::consts::ARCH, "logical_cpus_available": std::thread::available_parallelism().map(|n| n.get()).ok(), "nodes": 2, "placement": "one process; signer and miner co-located; one loopback P2P connection", "ram_scale_per_node": 0.25, "storage_class_verified": false, "bandwidth_limit_verified": false},
            (funding_label): funding_blocks, "real_clock_warmup_blocks": warmup_blocks, "mature_inputs": funding.len(), "setup_elapsed_ms": setup_elapsed_ms,
            "funding_timestamp_scope": funding_scope,
            "public_profile_qualification": false, "durable_wallet_qualification": false
        })
    );
    let ledger = parking_lot::Mutex::new(SustainedLedger::default());
    let started = Instant::now() + Duration::from_secs(1);

    let producer = async {
        let mut funding_cursor = 0;
        let mut counts = [0usize; 2];
        let mut shapes = HashMap::new();
        let mut arrival_lateness_ms = Vec::with_capacity(SUSTAINED_PAYMENTS);
        let mut submit_ack_ms = Vec::with_capacity(SUSTAINED_PAYMENTS);
        let mut preparation_ms = Vec::with_capacity(SUSTAINED_PAYMENTS);
        for sequence in 0..SUSTAINED_PAYMENTS {
            let prepared_at = Instant::now();
            let inputs = load::inputs_for(sequence);
            let coins = &funding[funding_cursor..funding_cursor + inputs];
            funding_cursor += inputs;
            let amount = coins.iter().map(|entry| entry.utxo_entry.amount).sum::<u64>();
            let signed = signer.try_sign(load::unsigned(coins, &addresses, &params), &[]).unwrap();
            let assessment = MassCalculator::new(&params).assess_pq_transaction(&signed.as_verifiable()).unwrap();
            assert_eq!(assessment.fee, SUSTAINED_FEE);
            assert!(assessment.minimum_relay_fee <= SUSTAINED_FEE);
            let shape = serde_json::json!({
                "inputs": inputs, "outputs": 2,
                "witness_bytes": signed.tx.inputs.iter().map(|input| input.signature_script.len()).sum::<usize>(),
                "estimated_serialized_bytes": assessment.estimated_serialized_size,
                "compute_mass": assessment.non_contextual_masses.compute_mass,
                "transient_mass": assessment.non_contextual_masses.transient_mass,
                "storage_mass": assessment.contextual_masses.storage_mass,
                "fee_atoms": assessment.fee.to_string(), "minimum_relay_fee_atoms": assessment.minimum_relay_fee.to_string()
            });
            assert_eq!(*shapes.entry(inputs).or_insert_with(|| shape.clone()), shape);
            counts[inputs - 1] += 1;
            let preparation = prepared_at.elapsed();
            preparation_ms.push(preparation.as_millis());
            let scheduled = started + SUSTAINED_PERIOD * sequence as u32;
            tokio::time::sleep_until(scheduled.into()).await;
            let submitted_at = Instant::now();
            let lateness = submitted_at.duration_since(scheduled);
            // A complete missed slot is a failed offered-load contract. Never
            // conceal it by firing a catch-up burst or extending the window.
            assert!(lateness < SUSTAINED_PERIOD, "producer missed arrival slot {sequence}: {lateness:?}");
            arrival_lateness_ms.push(lateness.as_millis());
            let id = signed.tx.id();
            {
                let mut state = ledger.lock();
                let record = SustainedPayment {
                    sequence,
                    preparation,
                    scheduled,
                    acknowledged_at: None,
                    peer_seen_at: None,
                    accepting_block: None,
                    source_accepted_at: None,
                    peer_accepted_at: None,
                    serialized_size: bincode::serialized_size(&signed.tx).unwrap(),
                    witness_bytes: signed.tx.inputs.iter().map(|input| input.signature_script.len()).sum(),
                    transaction_hash: kaspa_consensus_core::hashing::tx::hash(&signed.tx),
                    spent: coins.iter().map(|coin| coin.outpoint).collect(),
                    outputs: signed.tx.outputs.clone(),
                    input_atoms: amount,
                    submitted_at,
                    accepted_at: None,
                    containing_block: None,
                };
                assert!(state.payments.insert(id, record).is_none());
                state.pending_peak = state.pending_peak.max(state.payments.len() - state.accepted);
                assert!(state.pending_peak <= 1_000, "authorized pending work exceeded the declared bounded fixture envelope");
            }
            // Exactly one attempt. Unexpected rejection is evidence of a
            // failed workload, not a request to retry or replace a payment.
            assert_eq!(client.submit_transaction((&signed.tx).into(), false).await.unwrap(), id);
            submit_ack_ms.push(submitted_at.elapsed().as_millis());
            let mut state = ledger.lock();
            state.payments.get_mut(&id).unwrap().acknowledged_at = Some(Instant::now());
            state.submitted += 1;
        }
        assert_eq!(funding_cursor, SUSTAINED_INPUTS);
        assert_eq!(counts, [28_800, 7_200]);
        tokio::time::sleep_until((started + SUSTAINED_WINDOW).into()).await;
        ledger.lock().arrivals_done = Some(Instant::now());
        (counts, shapes, arrival_lateness_ms, submit_ack_ms, preparation_ms)
    };

    let miner = async {
        let coinbase_manager = CoinbaseManager::new(
            params.coinbase_payload_script_public_key_max_len,
            params.max_coinbase_payload_len,
            params.deflationary_phase_daa_score,
            params.pre_deflationary_phase_base_subsidy,
            params.bps_history(),
        )
        .with_pq_chain_id(params.pq_chain_id);
        let previous = peer_client.get_block(funding_sink, true).await.unwrap();
        let mut previous_ids =
            previous.transactions.iter().map(|tx| Transaction::try_from(tx.clone()).unwrap().id()).collect::<Vec<_>>();
        assert_eq!(previous_ids.len(), 1);
        let mut previous_subsidy = coinbase_manager.calc_block_subsidy(previous.header.daa_score);
        let mut cursor = funding_sink;
        let mut block_count = 0u64;
        let mut subsidy_atoms = 0u64;
        let mut redistributed_fee_atoms = 0u64;
        let mut reward_outputs = HashMap::new();
        let mut maximum_block_cycle_ms = 0;
        let mut cadence = tokio::time::interval_at(started.into(), SUSTAINED_PERIOD);
        cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            cadence.tick().await;
            let block_started = Instant::now();
            // The receiver is the miner: a transaction must cross the normal
            // P2P relay before it can enter this node's ordinary template.
            let sink = load::mine(&peer_client, &client, &miner_address, None, &pool).await;
            let actual = peer_client.get_block(sink, true).await.unwrap();
            let header = Header::try_from(&actual.header).unwrap();
            assert_eq!(header.direct_parents(), &[cursor], "the declared single-miner workload must remain a linear DAG");
            let transactions = actual.transactions.into_iter().map(|tx| Transaction::try_from(tx).unwrap()).collect::<Vec<_>>();
            let ((left, source_at), (right, peer_at)) =
                tokio::join!(async { (client.get_virtual_chain_from_block(cursor, true, None).await, Instant::now()) }, async {
                    (peer_client.get_virtual_chain_from_block(cursor, true, None).await, Instant::now())
                });
            previous_ids.sort_unstable();
            for page in [left.unwrap(), right.unwrap()] {
                assert!(page.removed_chain_block_hashes.is_empty());
                assert_eq!(page.added_chain_block_hashes, vec![sink]);
                assert_eq!(page.accepted_transaction_ids.len(), 1);
                let accepted = &page.accepted_transaction_ids[0];
                assert_eq!(accepted.accepting_block_hash, sink);
                let mut ids = accepted.accepted_transaction_ids.clone();
                ids.sort_unstable();
                assert_eq!(ids, previous_ids, "both nodes must accept every exact transaction from the previous real block");
            }
            let observed_at = source_at.max(peer_at);
            let mut accepted_fees = 0u64;
            {
                let mut state = ledger.lock();
                for id in &previous_ids {
                    if let Some(payment) = state.payments.get_mut(id) {
                        assert_eq!(payment.containing_block, Some(cursor));
                        payment.accepting_block = Some(sink);
                        payment.source_accepted_at = Some(source_at);
                        payment.peer_accepted_at = Some(peer_at);
                        assert!(payment.accepted_at.replace(observed_at).is_none(), "payment accepted more than once");
                        accepted_fees += payment.input_atoms - payment.outputs.iter().map(|output| output.value).sum::<u64>();
                        state.accepted += 1;
                    }
                }
                for transaction in transactions.iter().skip(1) {
                    let payment = state.payments.get_mut(&transaction.id()).expect("template contained an unaccounted payment");
                    assert_eq!(kaspa_consensus_core::hashing::tx::hash(transaction), payment.transaction_hash);
                    payment.peer_seen_at.get_or_insert(observed_at);
                    assert!(payment.containing_block.replace(sink).is_none(), "payment included more than once");
                }
            }
            let coinbase = &transactions[0];
            assert!(coinbase.is_coinbase());
            assert_eq!(coinbase.outputs.len(), 1);
            assert_eq!(coinbase.outputs[0].script_public_key, pay_to_address_script(&miner_address).unwrap());
            assert_eq!(coinbase.outputs[0].value, previous_subsidy + accepted_fees);
            assert!(
                reward_outputs
                    .insert(RpcTransactionOutpoint { transaction_id: coinbase.id(), index: 0 }, coinbase.outputs[0].clone())
                    .is_none()
            );
            subsidy_atoms += previous_subsidy;
            redistributed_fee_atoms += accepted_fees;
            previous_subsidy = coinbase_manager.calc_block_subsidy(header.daa_score);
            assert_eq!(coinbase_manager.deserialize_coinbase_payload(&coinbase.payload).unwrap().subsidy, previous_subsidy);
            previous_ids = transactions.iter().map(Transaction::id).collect();
            cursor = sink;
            block_count += 1;
            maximum_block_cycle_ms = maximum_block_cycle_ms.max(block_started.elapsed().as_millis());
            let mut state = ledger.lock();
            if let Some(done) = state.arrivals_done {
                assert!(done.elapsed() <= SUSTAINED_DRAIN, "workload did not drain within the declared budget");
                if state.accepted == SUSTAINED_PAYMENTS {
                    assert_eq!(state.submitted, SUSTAINED_PAYMENTS);
                    assert_eq!(previous_ids.len(), 1, "drained tip must not contain a still-unaccepted payment");
                    state.mining_done = true;
                    break;
                }
            }
        }
        (cursor, block_count, subsidy_atoms, redistributed_fee_atoms, reward_outputs, maximum_block_cycle_ms, Instant::now())
    };

    let sampler = async {
        let mut cadence = tokio::time::interval_at(started.into(), Duration::from_secs(1));
        cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut samples = 0u64;
        let mut missed = 0u64;
        let mut rss_peak = 0;
        let mut swap_peak = 0;
        let mut queue_peaks = [0u64; 2];
        let mut cpu_peak_raw = 0.0f32;
        let mut next_log = Duration::ZERO;
        loop {
            cadence.tick().await;
            let (source, receiver) = tokio::join!(
                client.get_metrics(true, true, true, true, false, false),
                peer_client.get_metrics(false, true, true, true, false, false)
            );
            let (source, receiver) = (source.unwrap(), receiver.unwrap());
            let process = source.process_metrics.as_ref().unwrap();
            assert!(process.resident_set_size > 0, "existing process metrics have not initialized");
            rss_peak = rss_peak.max(process.resident_set_size);
            cpu_peak_raw = cpu_peak_raw.max(process.cpu_usage);
            swap_peak = swap_peak.max(workload_process_swap_bytes());
            for (index, metrics) in [&source, &receiver].into_iter().enumerate() {
                assert_eq!(metrics.connection_metrics.as_ref().unwrap().active_peers, 1);
                queue_peaks[index] = queue_peaks[index].max(metrics.consensus_metrics.as_ref().unwrap().network_mempool_size);
            }
            missed = missed.max(started.elapsed().as_secs().saturating_sub(samples));
            samples += 1;
            if candidate && started.elapsed() >= next_log {
                load::sample_storage([&client, &peer_client], &directories, started).await;
            }
            let state = ledger.lock();
            if started.elapsed() >= next_log || state.mining_done {
                eprintln!(
                    "PQ_SUSTAINED_SAMPLE {}",
                    serde_json::json!({
                        "elapsed_ms": started.elapsed().as_millis(), "submitted": state.submitted, "accepted": state.accepted,
                        "source": source, "receiver": receiver,
                        "process_scope": "aggregate of both daemons, miner and signer in this one process; source process counters must not be summed with another node",
                        "vm_swap_bytes": swap_peak
                    })
                );
                next_log = started.elapsed() + Duration::from_secs(60);
            }
            if state.mining_done {
                break;
            }
        }
        (samples, rss_peak, swap_peak, queue_peaks, cpu_peak_raw, missed)
    };
    let peer_observer = async {
        if candidate {
            load::observe_peer(&peer_client, &ledger).await;
        }
    };
    let (produced, mined, sampled, ()) = tokio::join!(producer, miner, sampler, peer_observer);
    let (shape_counts, shapes, mut arrival_lateness_ms, mut submit_ack_ms, mut preparation_ms) = produced;
    let (sink, block_count, subsidy_atoms, redistributed_fee_atoms, reward_outputs, maximum_block_cycle_ms, mining_finished) = mined;
    let (sample_count, rss_peak, swap_peak, queue_peaks, cpu_peak_raw, missed_samples) = sampled;
    let state = ledger.into_inner();
    assert_eq!(state.payments.len(), SUSTAINED_PAYMENTS);
    assert_eq!(state.submitted, SUSTAINED_PAYMENTS);
    assert_eq!(state.accepted, SUSTAINED_PAYMENTS);
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    let drain_ms = state.arrivals_done.unwrap().elapsed().as_millis();
    if candidate {
        assert_eq!(state.payments.values().map(|p| p.witness_bytes).sum::<usize>(), 312_163_200);
        for (id, payment) in &state.payments {
            load::record(*id, payment, started);
        }
    }
    let after = capture_payment_checkpoint(&client, sink, &addresses).await;
    verify_payment_checkpoint(&peer_client, sink, &addresses, &after).await;
    let after_by_point = after.1.iter().map(|entry| (entry.outpoint, entry)).collect::<HashMap<_, _>>();
    let mut wanted = before
        .1
        .iter()
        .map(|entry| {
            (
                entry.outpoint,
                (
                    entry.address.clone().unwrap(),
                    TransactionOutput::new(entry.utxo_entry.amount, entry.utxo_entry.script_public_key.clone()),
                    entry.utxo_entry.is_coinbase,
                ),
            )
        })
        .collect::<HashMap<_, _>>();
    assert_eq!(wanted.len(), before.1.len());
    let mut consumed = HashSet::new();
    let mut observed_fee_atoms = 0u64;
    let mut latency_ms = Vec::with_capacity(SUSTAINED_PAYMENTS);
    for (id, payment) in &state.payments {
        let mut input_atoms = 0;
        for spent in &payment.spent {
            assert!(consumed.insert(*spent), "funding outpoint consumed more than once");
            let (_, output, is_coinbase) = wanted.remove(spent).expect("payment must spend a real prepared reward exactly once");
            assert!(is_coinbase);
            input_atoms += output.value;
            assert!(!after_by_point.contains_key(spent));
        }
        assert_eq!(input_atoms, payment.input_atoms);
        observed_fee_atoms += input_atoms - payment.outputs.iter().map(|output| output.value).sum::<u64>();
        for (index, output) in payment.outputs.iter().enumerate() {
            let owner = if index == 0 { &recipient_address } else { &miner_address };
            assert!(
                wanted
                    .insert(
                        RpcTransactionOutpoint { transaction_id: *id, index: index as u32 },
                        (owner.clone(), output.clone(), false)
                    )
                    .is_none()
            );
        }
        latency_ms.push(payment.accepted_at.unwrap().duration_since(payment.submitted_at).as_millis());
    }
    assert_eq!(consumed.len(), SUSTAINED_INPUTS);
    assert_eq!(consumed, funding.iter().map(|coin| coin.outpoint).collect());
    let reward_atoms = reward_outputs.values().map(|output| output.value).sum::<u64>();
    for (point, output) in &reward_outputs {
        assert!(wanted.insert(*point, (miner_address.clone(), output.clone(), true)).is_none());
    }
    assert_eq!(wanted.len(), before.1.len() - SUSTAINED_INPUTS + 2 * SUSTAINED_PAYMENTS + block_count as usize);
    assert_eq!(after_by_point.len(), after.1.len());
    assert_eq!(after_by_point.len(), wanted.len());
    for entry in &after.1 {
        let (owner, output, is_coinbase) = wanted.get(&entry.outpoint).expect("unexpected accepted UTXO");
        assert_eq!(entry.address.as_ref(), Some(owner));
        assert_eq!(entry.utxo_entry.amount, output.value);
        assert_eq!(entry.utxo_entry.script_public_key, output.script_public_key);
        assert_eq!(entry.utxo_entry.is_coinbase, *is_coinbase);
        assert!(entry.utxo_entry.block_daa_score <= after.0);
    }
    for entry in before.1.iter().filter(|entry| !consumed.contains(&entry.outpoint)) {
        assert_eq!(after_by_point[&entry.outpoint].utxo_entry, entry.utxo_entry, "untouched reward metadata changed");
    }
    assert_eq!(observed_fee_atoms, SUSTAINED_PAYMENTS as u64 * SUSTAINED_FEE);
    assert_eq!(redistributed_fee_atoms, observed_fee_atoms);
    assert_eq!(reward_atoms, subsidy_atoms + redistributed_fee_atoms);
    let before_atoms = before.1.iter().map(|entry| entry.utxo_entry.amount).sum::<u64>();
    let after_atoms = after.1.iter().map(|entry| entry.utxo_entry.amount).sum::<u64>();
    assert_eq!(after_atoms, before_atoms + reward_atoms - observed_fee_atoms);
    assert_eq!(after_atoms - before_atoms, subsidy_atoms, "fees transferred to the miner are not newly issued supply");
    let drained_bytes = directories.each_ref().map(|path| workload_directory_bytes(Path::new(path)));
    let final_metrics = client.get_metrics(true, true, true, true, false, false).await.unwrap();
    let final_peer_metrics = peer_client.get_metrics(false, true, true, true, false, false).await.unwrap();

    // Reopen the receiving/mining node with its actual on-disk state, before
    // reconnecting it. A fresh normal spend must work without a new snapshot.
    let pruning_point = client.get_block_dag_info().await.unwrap().pruning_point_hash;
    let next_root = if candidate {
        assert_eq!(peer_client.get_block_dag_info().await.unwrap().pruning_point_hash, pruning_point);
        let root = load::next_template(&client, &addresses, sink).await;
        assert_eq!(load::next_template(&peer_client, &addresses, sink).await, root);
        Some(root)
    } else {
        None
    };
    let directory = peer.args.read().appdir.clone();
    peer_client.disconnect().await.unwrap();
    drop(peer_client);
    peer = peer.reopen(32);
    assert_eq!(peer.args.read().appdir, directory);
    let peer_client = peer.start().await;
    peer_client.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
    assert!(peer_client.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    verify_payment_checkpoint(&peer_client, sink, &addresses, &after).await;
    let client = if let Some(root) = next_root {
        assert_eq!(load::next_template(&peer_client, &addresses, sink).await, root);
        client.disconnect().await.unwrap();
        drop(client);
        node = node.reopen(32);
        assert_eq!(node.args.read().appdir.as_ref(), Some(&directories[0]));
        let client = node.start().await;
        client.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
        assert!(client.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        verify_payment_checkpoint(&client, sink, &addresses, &after).await;
        assert_eq!(load::next_template(&client, &addresses, sink).await, root);
        client
    } else {
        client
    };
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
    eventually(
        || async { peer_client.get_connected_peer_info().await.unwrap().peer_info.len() == 1 },
        "postload peer did not reconnect",
    )
    .await;
    if candidate {
        // Reopening both databases and replaying the ledger may age out the tip.
        // Refresh with actual work outside the measured and reconciled window.
        if !client.get_server_info().await.unwrap().is_synced || !peer_client.get_server_info().await.unwrap().is_synced {
            load::mine(&peer_client, &client, &miner_address, None, &pool).await;
        }
        eventually(
            || async { client.get_server_info().await.unwrap().is_synced && peer_client.get_server_info().await.unwrap().is_synced },
            "reopened workload nodes did not regain readiness",
        )
        .await;
    }
    let first_id = *state.payments.keys().min().unwrap();
    let change = *after_by_point.get(&RpcTransactionOutpoint { transaction_id: first_id, index: 1 }).unwrap();
    let resumed = signer
        .try_sign(
            unsigned_payment(
                std::slice::from_ref(change),
                vec![TransactionOutput::new(
                    change.utxo_entry.amount - SUSTAINED_FEE,
                    pay_to_address_script(&recipient_address).unwrap(),
                )],
                &params,
            ),
            &[],
        )
        .unwrap();
    let resumed_id = resumed.tx.id();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(client.submit_transaction((&resumed.tx).into(), false).await.unwrap(), resumed_id);
    wait_for_mempool_ids(&[&client, &peer_client], &[resumed_id]).await;
    let recovery_block = load::mine(&peer_client, &client, &miner_address, Some(resumed_id), &pool).await;
    let recovery_sink = load::mine(&peer_client, &client, &miner_address, None, &pool).await;
    if candidate {
        for node in [&client, &peer_client] {
            assert_eq!(verify_public_payment_history(node, sink, recovery_block, &resumed.tx).await, recovery_sink);
        }
    }
    let recovered = capture_payment_checkpoint(&client, recovery_sink, &addresses).await;
    verify_payment_checkpoint(&peer_client, recovery_sink, &addresses, &recovered).await;
    wait_for_mempool_ids(&[&client, &peer_client], &[]).await;
    assert!(recovered.1.iter().all(|entry| entry.outpoint != change.outpoint));
    let recovery_outputs = recovered.1.iter().filter(|entry| entry.outpoint.transaction_id == resumed_id).collect::<Vec<_>>();
    assert_eq!(recovery_outputs.len(), 1);
    assert_eq!(recovery_outputs[0].outpoint.index, 0);
    assert_eq!(recovery_outputs[0].address.as_ref(), Some(&recipient_address));
    assert_eq!(recovery_outputs[0].utxo_entry.amount, change.utxo_entry.amount - SUSTAINED_FEE);
    assert_eq!(recovery_outputs[0].utxo_entry.script_public_key, resumed.tx.outputs[0].script_public_key);
    assert!(!recovery_outputs[0].utxo_entry.is_coinbase);
    client.disconnect().await.unwrap();
    peer_client.disconnect().await.unwrap();
    drop(client);
    drop(peer_client);
    node.shutdown();
    peer.shutdown();
    let stopped_bytes = directories.each_ref().map(|path| workload_directory_bytes(Path::new(path)));
    let p50 = workload_percentile(&mut latency_ms, 50);
    let p95 = workload_percentile(&mut latency_ms, 95);
    let p99 = workload_percentile(&mut latency_ms, 99);
    let engineering_envelope_met = p95 <= 5_000
        && drain_ms <= SUSTAINED_DRAIN.as_millis()
        && queue_peaks.iter().all(|peak| *peak <= 1_000)
        && rss_peak <= 12 * 1024 * 1024 * 1024
        && swap_peak == 0;
    // Keep each report object small: the complete evidence remains one JSON
    // record without raising the crate's macro-recursion limit.
    let mut report = serde_json::json!({
        "schema": "qaspa.pq-node-sustained-workload.v1", "profile": profile.name(),
        "chain_id": Hash::from_bytes(chain).to_string(), "genesis_hash": params.genesis.hash.to_string(),
        "public_profile_qualification": false, "approved_hardware_qualification": false,
        "durable_wallet_qualification": false,
        "producer": "direct ephemeral PqPaymentSigner; finite independent mined rewards; no wallet caps changed or journal discarded"
    });
    report["topology"] = serde_json::json!({
        "nodes": 2, "placement": "one Linux process; loopback P2P; signer and miner co-located",
        "peer_connections_per_node": 1, "ram_scale_per_node": 0.25
    });
    report["arrival"] = serde_json::json!({
        "payments": SUSTAINED_PAYMENTS, "scheduled_period_ms": SUSTAINED_PERIOD.as_millis(),
        "scheduled_window_ms": SUSTAINED_WINDOW.as_millis(),
        "observed_window_ms": state.arrivals_done.unwrap().duration_since(started).as_millis(),
        "observed_payments_per_second": state.submitted as f64 / state.arrivals_done.unwrap().duration_since(started).as_secs_f64(),
        "first_submission_ms": state.payments.values().map(|payment| payment.submitted_at.duration_since(started).as_millis()).min(),
        "last_submission_ms": state.payments.values().map(|payment| payment.submitted_at.duration_since(started).as_millis()).max(),
        "missed_full_slots": 0, "lateness_p95_ms": workload_percentile(&mut arrival_lateness_ms, 95),
        "lateness_max_ms": arrival_lateness_ms.last()
    });
    report["counts"] = serde_json::json!({
        "submitted": state.submitted, "accepted": state.accepted, "unexpected_rejections": 0,
        "inputs_consumed": consumed.len(), "one_input_two_outputs": shape_counts[0], "two_inputs_two_outputs": shape_counts[1]
    });
    report["shapes"] = serde_json::json!(shapes);
    report["latency"] = serde_json::json!({
        "scope": "actual submission start to both-node accepted-ID checkpoint observation; includes relay, mining, validation and observer delay; excludes prior signing; not economic finality",
        "p50_ms": p50, "p95_ms": p95, "p99_ms": p99, "max_ms": latency_ms.last(),
        "submit_ack_p95_ms": workload_percentile(&mut submit_ack_ms, 95),
        "preparation_p95_ms": workload_percentile(&mut preparation_ms, 95)
    });
    report["queue"] = serde_json::json!({
        "source_sampled_peak": queue_peaks[0], "receiver_sampled_peak": queue_peaks[1],
        "authorized_unaccepted_peak": state.pending_peak, "final_source": 0, "final_receiver": 0, "complete_drain_ms": drain_ms
    });
    report["mining"] = serde_json::json!({
        "mode": "ordinary peer RPC templates, unmodified real clock, actual PoW and P2P", "blocks": block_count,
        "elapsed_ms": mining_finished.duration_since(started).as_millis(), "maximum_cycle_ms": maximum_block_cycle_ms,
        "workload_sink": sink.to_string(), "checkpoint_daa_score": after.0.to_string()
    });
    report["ledger"] = serde_json::json!({
        "initial_atoms": before_atoms.to_string(), "final_atoms": after_atoms.to_string(),
        "new_subsidy_atoms": subsidy_atoms.to_string(), "payment_fee_atoms": observed_fee_atoms.to_string(),
        "fees_redistributed_to_miner_atoms": redistributed_fee_atoms.to_string(), "coinbase_output_atoms": reward_atoms.to_string(),
        "initial_utxos": before.1.len(), "final_utxos": after.1.len()
    });
    report["process"] = serde_json::json!({
        "scope": "aggregate of both daemons, signer, miner and harness; cached one-second perf samples",
        "window": "live arrivals and drain only; outer process-time evidence also covers funding, complete-checkpoint verification and reopen",
        "samples": sample_count, "sampled_rss_peak_bytes": rss_peak, "sampled_cpu_usage_raw_peak": cpu_peak_raw,
        "cpu_unit": "unmodified GetMetrics process_metrics.cpu_usage; raw samples and external process time retained",
        "sampled_vm_swap_peak_bytes": swap_peak
    });
    report["metrics_baseline"] = serde_json::json!({"source": baseline_metrics, "receiver": baseline_peer_metrics});
    report["metrics_final"] = serde_json::json!({"source": final_metrics, "receiver": final_peer_metrics});
    report["storage"] = serde_json::json!({
        "scope": "per-daemon appdir logical regular-file bytes, including DB/WAL; pairs are [bytes, files that disappeared during non-atomic walk]; service shutdown does not imply closed DB handles",
        "empty": empty_bytes, "prepared": prepared_bytes, "drained": drained_bytes, "after_service_shutdown": stopped_bytes
    });
    report["state_transition_observation"] = serde_json::json!(
        "real block cycles include persistence and synchronous reclamation costs; no isolated transition/GC timing claim"
    );
    report["live_gc_counters"] = serde_json::Value::Null;
    report["live_gc_scope"] =
        serde_json::json!("not exposed by current consensus/session or RPC; no inferred zero and no synthetic resource counters");
    let setup_label = if candidate { "real_clock_funding_blocks" } else { "historical_blocks" };
    report["setup"] = serde_json::json!({
        (setup_label): funding_blocks, "real_clock_warmup_blocks": warmup_blocks,
        "elapsed_ms": setup_elapsed_ms, "mature_inputs": funding.len(),
        "timestamp_mode": if candidate { funding_scope } else { "historical nominal-interval funding followed by ordinary unmodified-clock readiness blocks; all excluded from live arrival timing" }
    });
    report["reopened"] = serde_json::json!(true);
    report["post_reopen_payment"] = serde_json::json!(resumed_id.to_string());
    report["recovery_sink"] = serde_json::json!(recovery_sink.to_string());
    report["engineering_envelope"] = serde_json::json!({
        "p95_ms_max": 5000, "sampled_queue_max": 1000, "drain_ms_max": 120000,
        "aggregate_sampled_rss_bytes_max": 12u64 * 1024 * 1024 * 1024, "process_swap_bytes_max": 0,
        "met": engineering_envelope_met
    });
    report["qualification_limit"] = serde_json::json!(
        "approved target is separate from actual host/placement; this controlled local profile is not public Testnet, WAN topology, hardware certification, durable-wallet throughput, or a cryptographic proof"
    );
    if candidate {
        report["schema"] = serde_json::json!("qaspa.pq-testnet3-sustained-workload.v1");
        report["effective_profile"] = profile_evidence::effective_profile(&params);
        report["host_after"] = load::observe_host();
        report["wire"] = serde_json::json!({
            "witness_bytes": state.payments.values().map(|p| p.witness_bytes).sum::<usize>(),
            "bincode_bytes": state.payments.values().map(|p| p.serialized_size).sum::<u64>(),
            "scope": "Bincode serialization of submitted transactions. Actual gRPC and P2P include framing and control, see bandwidth deltas."
        });
        report["pruning_point"] = serde_json::json!(pruning_point.to_string());
        report["sampling"] = serde_json::json!({
            "process_interval_ms": 1000, "missed_whole_intervals": missed_samples, "host_storage_pruning_interval_ms": 60000,
            "memory_scope": "co-located processes, host memory and visible cgroup events. Host OOM and per-daemon peaks need operator evidence."
        });
        report["reopened_nodes"] = serde_json::json!(2);
        report["next_template_root"] = serde_json::json!(next_root.unwrap().to_string());
        report["peer_seen_scope"] =
            serde_json::json!("First observed in 100ms peer mempool samples or decoded peer block. Upper bound on first receipt.");
        eprintln!("PQ_TESTNET3_SUSTAINED_RESOURCE_REPORT {report}");
    } else {
        eprintln!("PQ_SUSTAINED_RESOURCE_REPORT {report}");
    }
    assert!(
        engineering_envelope_met,
        "sustained run completed but missed its declared engineering envelope; inspect retained observations"
    );
    let marker = if candidate { "PQ_TESTNET3_SUSTAINED_WORKLOAD" } else { "PQ_MUHASH_SUSTAINED_WORKLOAD" };
    eprintln!(
        "{marker} PASS: submitted={} accepted={} inputs={} arrivals_s=3600 shape_1in2out=28800 shape_2in2out=7200 p95_ms={p95} drain_ms={drain_ms} reopened=true profile={} public_hardware_qualification=false",
        state.submitted,
        state.accepted,
        consumed.len(),
        profile.name()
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

async fn run_core_payment(profile: PqProfile, with_observer: bool, payload: &[u8]) {
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = profile.params();
    eprintln!("PQ_EFFECTIVE_PROFILE {}", profile_evidence::effective_profile(&params));
    assert!(!params.skip_proof_of_work);
    let chain = params.pq_chain_id.expect("PQ qualification profile must identify its signing domain");
    let args = Args { archival: !payload.is_empty(), ..profile_args(profile) };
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
        assert_eq!(info.pq_payment_version, Some(PQ_PAYMENT_CONTRACT_VERSION));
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
    let miner_address = address_for_profile(profile, &miner);
    let recipient_address = address_for_profile(profile, &recipient);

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
    let mut unsigned = unsigned_payment(&funding, outputs.clone(), &params);
    unsigned.tx.payload = payload.to_vec();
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
    assert_eq!(signed.tx.payload, payload);
    if !payload.is_empty() {
        // Keep size, fee and prevouts unchanged: the actual node must reject
        // a changed byte because the original PQ signature no longer matches.
        let mut changed = signed.tx.clone();
        changed.payload[0] ^= 1;
        changed.finalize();
        assert_ne!(changed.id(), signed.tx.id());
        let rejection = client.submit_transaction((&changed).into(), false).await.unwrap_err();
        assert!(
            rejection.to_string().contains("failed to verify the signature script"),
            "expected signature rejection for modified payload, got {rejection}"
        );
        assert!(peer_client.get_mempool_entry(changed.id(), false, false).await.is_err());
    }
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
    assert_eq!(observed.payload, payload);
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
    let mut maximum = unsigned_payment(
        &funding,
        vec![
            TransactionOutput::new(total / 2, pay_to_address_script(&recipient_address).unwrap()),
            TransactionOutput::new(total - total / 2 - FEE, pay_to_address_script(&miner_address).unwrap()),
        ],
        &params,
    );
    maximum.tx.payload = payload.to_vec();
    let maximum = miner_signer.try_sign(maximum, std::slice::from_ref(&miner_address)).unwrap();
    let resources = MassCalculator::new(&params).assess_pq_transaction(&maximum.as_verifiable()).unwrap();
    assert_eq!(resources.estimated_serialized_size, 22_940 + payload.len() as u64);
    assert_eq!(resources.non_contextual_masses.compute_mass, 27_876 + payload.len() as u64);
    assert_eq!(resources.non_contextual_masses.transient_mass, 91_760 + 4 * payload.len() as u64);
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
        assert_eq!(entry.transaction.payload, payload);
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

        let reopened_block = rpc.get_block(maximum_block, true).await.unwrap();
        let reopened_payment = reopened_block
            .transactions
            .into_iter()
            .map(|tx| Transaction::try_from(tx).unwrap())
            .find(|tx| tx.id() == maximum_id)
            .expect("reopened archive lost the payload payment body");
        assert_eq!(reopened_payment.payload, payload);
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(&reopened_payment), kaspa_consensus_core::hashing::tx::hash(&maximum.tx));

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
