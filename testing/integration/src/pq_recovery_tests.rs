//! Full-depth recovery qualification on the fixed local PQ profile.
//! Real PoW and ordinary validation. Devnet1 uses historical timestamps and
//! Testnet3 uses native template time through two samples. This is not a public
//! network throughput measurement, a hardware test, or Wallet H4 evidence.
//! The MuHash case joins its actual imported state to an ordinary restored CLI wallet.

mod archives;
mod history;
pub(crate) mod quhash;
use crate::common::daemon::Daemon;
use crate::profile_evidence;

use kaspa_addresses::{Address, Version};
use kaspa_consensus_core::{
    block::{TemplateBuildMode, TemplateTransactionSelector},
    blockstatus::BlockStatus,
    coinbase::MinerData,
    config::params::{Params, PqProfile},
    header::Header,
    mass::MassCalculator,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{
        PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry,
    },
};
use kaspa_consensusmanager::ConsensusManager;
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_mldsa::{PaymentKey, payment_commitment_for_suite};
use kaspa_rpc_core::{RpcTransaction, RpcUtxosByAddressesEntry, api::rpc::RpcApi};
use kaspa_txscript::pay_to_address_script;
use kaspa_wallet_core::tx::{PqPaymentSigner, SignerT};
use kaspad_lib::args::Args;
use std::{
    collections::HashSet,
    future::Future,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

// Keep finite hosted-runner budgets for the complete recovery, including IBD.
const FULL_BUDGET: Duration = Duration::from_secs(330 * 60);
const SEED_BUDGET: Duration = Duration::from_secs(210 * 60);
const FEE: u64 = 100_000;
const HISTORICAL_PAYLOAD: &[u8] = b"qaspa archive receipt\x00\xff\x80";

async fn recovery_wallet_phase(node: &Daemon, work: &Path, phase: &'static str, extra: Vec<String>) -> serde_json::Value {
    use kaspa_wrpc_server::address::WrpcNetAddress;
    let endpoint = match node.args.read().rpclisten_borsh.as_ref().unwrap() {
        WrpcNetAddress::Custom(address) => format!("ws://127.0.0.1:{}", address.normalize(0).port),
        _ => panic!("the recovered wallet requires the explicit loopback wRPC listener"),
    };
    let driver = PathBuf::from(std::env::var("QASPA_RECOVERY_WALLET_DRIVER").expect("real CLI driver is required for recovery"));
    assert!(driver.is_absolute() && driver.is_file());
    let work = work.to_owned();
    let profile = node.args.read().pq_profile().unwrap().name();
    // PTY coordination must not occupy either of the two async node workers.
    tokio::task::spawn_blocking(move || {
        let output = Command::new("python3")
            .arg(driver)
            .env("QASPA_RECOVERY_PROFILE", profile)
            .arg(phase)
            .arg("--work")
            .arg(work)
            .arg("--endpoint")
            .arg(endpoint)
            .args(extra)
            .output()
            .expect("real wallet CLI coordination could not start");
        assert!(output.status.success(), "real wallet CLI phase {phase} failed: {}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice(&output.stdout).expect("CLI coordination must emit one public JSON object")
    })
    .await
    .expect("real wallet CLI coordination failed")
}

async fn muhash_pruning_readback(node: &Daemon, profile: PqProfile, expected_point: Hash, expected_sink: Hash) -> serde_json::Value {
    use kaspa_consensus_core::{api::ConsensusApi, errors::consensus::ConsensusError, muhash::MuHashExtensions};

    let manager = manager(node);
    tokio::task::spawn_blocking(move || {
        let instance = manager.consensus();
        let (header, generation, daa_score) = {
            let session = futures::executor::block_on(instance.session_blocking());
            assert_eq!(session.pruning_point(), expected_point);
            assert_eq!(session.get_sink(), expected_sink);
            assert_eq!(session.get_block_status(expected_point), Some(BlockStatus::StatusUTXOValid));
            assert!(session.is_pruning_utxoset_stable());
            assert!(!session.is_consensus_in_transitional_ibd_state());
            let header = session.get_header(expected_point).unwrap();
            assert_eq!(header.hash, expected_point);
            (header, session.utxo_set_generation(), session.get_virtual_daa_score())
        };
        let unchanged = |session: &dyn ConsensusApi| -> Result<(), ConsensusError> {
            if session.pruning_point() != expected_point
                || session.get_sink() != expected_sink
                || session.utxo_set_generation() != generation
                || session.get_virtual_daa_score() != daa_score
                || !session.is_pruning_utxoset_stable()
                || session.is_consensus_in_transitional_ibd_state()
            {
                return Err(ConsensusError::General("receiver checkpoint changed during pruning readback"));
            }
            Ok(())
        };

        // Each short page read holds the normal pruning session. MuHash
        // retains a fixed accumulator plus this one bounded page.
        let mut page = Vec::<(TransactionOutpoint, UtxoEntry)>::new().into_iter();
        let mut cursor = None;
        let mut done = false;
        let entries = std::iter::from_fn(|| loop {
            if let Some(entry) = page.next() {
                return Some(Ok(entry));
            }
            if done {
                return None;
            }
            let next = {
                let session = futures::executor::block_on(instance.session_blocking());
                unchanged(&*session)
                    .and_then(|()| session.get_pruning_point_utxos(expected_point, cursor, 1024, cursor.is_some()))
            };
            match next {
                Ok(entries) if entries.is_empty() => {
                    done = true;
                    return None;
                }
                Ok(entries) => {
                    cursor = Some(entries.last().unwrap().0);
                    page = entries.into_iter();
                }
                Err(error) => {
                    done = true;
                    return Some(Err(error));
                }
            }
        });
        let mut rebuilt = kaspa_muhash::MuHash::new();
        let mut records = 0u64;
        for entry in entries {
            let (outpoint, entry) = entry.expect("persisted pruning records must be readable");
            rebuilt.add_utxo(&outpoint, &entry);
            records += 1;
        }
        assert!(records > 0);
        let commitment = rebuilt.finalize();
        assert_eq!(commitment, header.utxo_commitment);
        {
            let session = futures::executor::block_on(instance.session_blocking());
            unchanged(&*session).unwrap();
            assert_eq!(session.get_block_status(expected_point), Some(BlockStatus::StatusUTXOValid));
            assert_eq!(session.get_header(expected_point).unwrap().utxo_commitment, commitment);
        }

        serde_json::json!({
            "profile": profile.name(),
            "scheme": "muhash3072-blake2b256",
            "pruning_point": expected_point.to_string(),
            "accepted_pruning_header": header.hash.to_string(),
            "accepted_header_commitment": header.utxo_commitment.to_string(),
            "persisted_records": records,
            "persisted_rebuilt_commitment": commitment.to_string(),
            "sink": expected_sink.to_string(),
            "virtual_daa_score": daa_score.to_string(),
            "utxo_set_generation": generation.to_string(),
            "pruning_utxoset_stable": true,
            "transitional_ibd": false,
            "scope": "local accepted-header comparison and bounded persisted-map readback after fresh-peer IBD and reopen; not wallet-side proof verification"
        })
    })
    .await
    .expect("reopened receiver state readback failed")
}

struct FixedSelector(Vec<Transaction>);

impl TemplateTransactionSelector for FixedSelector {
    fn select_transactions(&mut self) -> Vec<Transaction> {
        std::mem::take(&mut self.0)
    }
    fn reject_selection(&mut self, _: Hash) {
        panic!("recovery prefix contains a rejected transaction");
    }
    fn is_successful(&self) -> bool {
        true
    }
}

struct Seed {
    sink: Hash,
    old_block: Hash,
    historical_payment_block: Hash,
    historical_payment_id: Hash,
    historical_payment_hash: Hash,
    first_block: Hash,
    first_point: Option<Hash>,
    history_sha256: Option<String>,
    historical_payment_coinbase_id: Hash,
    historical_payment_accepting_block: Hash,
    reward: RpcUtxosByAddressesEntry,
    blocks: u64,
    elapsed: Duration,
}

fn args(profile: PqProfile, archival: bool) -> Args {
    Args {
        pq_devnet: profile == PqProfile::Devnet1,
        pq_testnet: profile == PqProfile::Testnet2,
        pq_testnet_3: profile == PqProfile::Testnet3,
        archival,
        utxoindex: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        outbound_target: 0,
        ram_scale: 0.25,
        ..Default::default()
    }
}

fn manager(node: &Daemon) -> Arc<ConsensusManager> {
    Arc::downcast::<ConsensusManager>(node.core.find(ConsensusManager::IDENT).unwrap().into_any_arc()).unwrap()
}

fn transaction_hashes(transactions: Vec<RpcTransaction>) -> Vec<Hash> {
    transactions.into_iter().map(|tx| kaspa_consensus_core::hashing::tx::hash(&Transaction::try_from(tx).unwrap())).collect()
}

pub(crate) fn address(profile: PqProfile, key: &PaymentKey) -> Address {
    assert_eq!(key.suite(), profile.payment_suite());
    Address::try_new(
        profile.prefix(),
        Version::PubKeyMLDSAHash,
        &payment_commitment_for_suite(profile.payment_suite(), key.public_key().as_bytes()).unwrap(),
    )
    .unwrap()
}

fn solve(header: &mut Header, pool: Option<&rayon::ThreadPool>) {
    if let Some(pool) = pool {
        header.nonce = crate::pq_payment_tests::load::solve(header, pool, Instant::now() + Duration::from_secs(120));
        header.finalize();
        assert!(kaspa_pow::State::new(header).check_pow(header.nonce).0);
        return;
    }
    let pow = kaspa_pow::State::new(header);
    header.nonce = (0..1_000_000).find(|nonce| pow.check_pow(*nonce).0).expect("unchanged easy-PoW profile was not solved");
    header.finalize();
    assert!(kaspa_pow::State::new(header).check_pow(header.nonce).0);
}

async fn seed(
    profile: PqProfile,
    (source, archive, archive_b): (Arc<ConsensusManager>, Arc<ConsensusManager>, Option<Arc<ConsensusManager>>),
    owner: Address,
    filler: Address,
    blocks: u64,
    budget: Duration,
    mut journal: Option<history::Journal>,
) -> Seed {
    tokio::task::spawn_blocking(move || {
        let params = profile.params();
        assert!(!params.skip_proof_of_work);
        let pool = if profile.uses_quhash() {
            Some(rayon::ThreadPoolBuilder::new().build().unwrap())
        } else {
            let last_timestamp = params.genesis.timestamp.checked_add(blocks * params.target_time_per_block()).unwrap();
            assert!(last_timestamp <= kaspa_core::time::unix_now(), "fixture needs enough real time since the immutable genesis");
            None
        };
        let owner_script = pay_to_address_script(&owner).unwrap();
        let filler_script = pay_to_address_script(&filler).unwrap();
        // A separate early reward funds the ordinary archival test payment;
        // do not spend or replace the original recovery owner's reward.
        let history_key = PaymentKey::generate_for_suite(profile.payment_suite()).unwrap();
        let history_owner = address(profile, &history_key);
        let history_script = pay_to_address_script(&history_owner).unwrap();
        let history_signer = PqPaymentSigner::new(params.pq_chain_id.unwrap(), vec![history_key]).unwrap();
        let history_payment_height = 4 + params.coinbase_maturity() + 2;
        if journal.is_some() {
            assert!(history_payment_height < history::SEGMENT, "first sealed segment must contain the historical spend");
        }
        assert!(history_payment_height < blocks);
        let mut history_funding: Option<(TransactionOutpoint, UtxoEntry)> = None;
        let mut historical_payment = None;
        let mut historical_payment_accepting_block = None;
        // Unguarded sessions hold no pruning lock across this long prefix.
        // Each ordinary builder/validator takes its own required locks.
        let source = source.consensus().unguarded_session_blocking();
        let archive = archive.consensus().unguarded_session_blocking();
        let archive_b = archive_b.map(|node| node.consensus().unguarded_session_blocking());
        let started = Instant::now();
        let mut old_block = None;
        let mut reward = None;
        let mut sink = params.genesis.hash;
        let mut first_point = None;
        let mut first_block = None;
        for height in 1..=blocks {
            assert!(started.elapsed() < budget, "valid prefix exceeded its declared budget at block {height}");
            let payout = match height {
                1 => owner_script.clone(),
                3 => history_script.clone(),
                _ => filler_script.clone(),
            };
            let replay = journal.as_mut().and_then(|journal| journal.replay(height));
            let replaying = replay.is_some();
            let selected = if height == history_payment_height && !replaying {
                let (outpoint, entry) = history_funding.take().unwrap();
                let tx = Transaction::new(
                    0,
                    vec![TransactionInput::new(outpoint, vec![], 0, 1)],
                    vec![TransactionOutput::new(entry.amount - FEE, filler_script.clone())],
                    0,
                    SUBNETWORK_ID_NATIVE,
                    0,
                    HISTORICAL_PAYLOAD.to_vec(),
                );
                let storage = MassCalculator::new_with_consensus_params(&params)
                    .calc_contextual_masses(&PopulatedTransaction::new(&tx, vec![entry.clone()]))
                    .unwrap();
                tx.set_mass(storage.storage_mass);
                let signed = history_signer
                    .try_sign(SignableTransaction::with_entries(tx, vec![entry]), std::slice::from_ref(&history_owner))
                    .unwrap();
                vec![signed.tx]
            } else {
                vec![]
            };
            let mut block = replay.unwrap_or_else(|| {
                source
                    .build_block_template(
                        MinerData::new(payout, vec![]),
                        Box::new(FixedSelector(selected)),
                        TemplateBuildMode::Standard,
                    )
                    .unwrap()
                    .block
            });
            let selected_id = (height == history_payment_height).then(|| block.transactions[1].id());
            assert_eq!(block.header.blue_score, height);
            assert_eq!(block.header.direct_parents(), &[sink]);
            assert_eq!(block.transactions.len(), if selected_id.is_some() { 2 } else { 1 });
            if let Some(id) = selected_id {
                let payment = block.transactions.iter().find(|tx| tx.id() == id).unwrap();
                assert!(!payment.is_coinbase());
                assert_eq!(payment.payload, HISTORICAL_PAYLOAD);
                if replaying {
                    let (outpoint, entry) = history_funding.take().unwrap();
                    assert_eq!(payment.inputs.len(), 1);
                    assert_eq!(payment.inputs[0].previous_outpoint, outpoint);
                    assert_eq!(payment.outputs, [TransactionOutput::new(entry.amount - FEE, filler_script.clone())]);
                }
            }
            assert!(block.transactions[0].is_coinbase());
            if pool.is_none() {
                block.header.timestamp = params.genesis.timestamp + height * params.target_time_per_block();
            }
            if replaying {
                assert!(kaspa_pow::State::new(&block.header).check_pow(block.header.nonce).0);
            } else {
                solve(&mut block.header, pool.as_ref());
            }
            sink = block.header.hash;
            if height == 1 {
                first_block = Some(sink);
            }
            let outpoint = (height == 2).then(|| {
                assert_eq!(block.transactions[0].outputs.len(), 1);
                assert_eq!(block.transactions[0].outputs[0].value, 4_400_000_000);
                assert_eq!(block.transactions[0].outputs[0].script_public_key, owner_script);
                TransactionOutpoint::new(block.transactions[0].id(), 0)
            });
            if let Some(id) = selected_id {
                historical_payment =
                    Some((sink, id, block.transactions[0].id(), kaspa_consensus_core::hashing::tx::hash(&block.transactions[1])));
            }
            if height == history_payment_height + 1 {
                historical_payment_accepting_block = Some(sink);
            }
            let history_outpoint = (height == 4).then(|| {
                assert_eq!(block.transactions[0].outputs.len(), 1);
                if !replaying {
                    assert_eq!(block.transactions[0].outputs[0].script_public_key, history_script);
                }
                assert_ne!(block.transactions[0].outputs[0].script_public_key, owner_script);
                assert_ne!(block.transactions[0].outputs[0].script_public_key, filler_script);
                TransactionOutpoint::new(block.transactions[0].id(), 0)
            });
            let block = block.to_immutable();
            let source_validation = source.validate_and_insert_block(block.clone()).virtual_state_task;
            let archive_validation = archive.validate_and_insert_block(block.clone()).virtual_state_task;
            let verify_b = async {
                if let Some(archive) = &archive_b {
                    let status = archive.validate_and_insert_block(block.clone()).virtual_state_task.await.unwrap();
                    assert_eq!(status, BlockStatus::StatusUTXOValid);
                }
            };
            let (left, right, ()) =
                futures::executor::block_on(async { futures::join!(source_validation, archive_validation, verify_b) });
            assert_eq!(left.unwrap(), BlockStatus::StatusUTXOValid);
            assert_eq!(right.unwrap(), BlockStatus::StatusUTXOValid);
            if let Some(journal) = &mut journal {
                journal.accepted(&block, blocks, started.elapsed());
            }
            if let Some(outpoint) = history_outpoint {
                let entry = source.get_virtual_utxos(None, 10, false).into_iter().find(|(key, _)| *key == outpoint).unwrap().1;
                assert!(entry.is_coinbase);
                assert_eq!(entry.script_public_key, block.transactions[0].outputs[0].script_public_key);
                history_funding = Some((outpoint, entry));
            }
            if let Some(outpoint) = outpoint {
                let entry = source.get_virtual_utxos(None, 10, false).into_iter().find(|(key, _)| *key == outpoint).unwrap().1;
                assert!(entry.is_coinbase);
                assert_eq!(entry.amount, 4_400_000_000);
                reward = Some(RpcUtxosByAddressesEntry {
                    address: Some(owner.clone()),
                    outpoint: outpoint.into(),
                    utxo_entry: entry.into(),
                });
                old_block = Some(sink);
            }
            if profile.uses_quhash() && height == params.pruning_depth() + params.finality_depth() + history::SEGMENT {
                let observed = Instant::now();
                while source.pruning_point() == params.genesis.hash
                    || !source.is_pruning_utxoset_stable()
                    || source.get_block_status(old_block.unwrap()).is_some_and(|s| s.has_block_body())
                    || source.get_block_status(historical_payment.unwrap().0).is_some_and(|s| s.has_block_body())
                {
                    assert!(observed.elapsed() < Duration::from_secs(3600), "first pruning sample never stabilized");
                    std::thread::sleep(Duration::from_millis(100));
                }
                let point = source.pruning_point();
                assert_eq!(source.get_header(point).unwrap().blue_score, params.finality_depth());
                eprintln!("QUHASH_FIRST_POINT point={point} sink={sink} height={height} elapsed_ms={}", started.elapsed().as_millis());
                first_point = Some(point);
                if let Some(journal) = &mut journal
                    && let Some(pause) = journal.pause.take()
                {
                    let (historical_payment_block, historical_payment_id, historical_payment_coinbase_id, historical_payment_hash) =
                        historical_payment.unwrap();
                    let first = Seed {
                        historical_payment_hash,
                        first_point,
                        first_block: first_block.unwrap(),
                        history_sha256: Some(journal.finish()),
                        sink,
                        old_block: old_block.unwrap(),
                        historical_payment_block,
                        historical_payment_id,
                        historical_payment_coinbase_id,
                        historical_payment_accepting_block: historical_payment_accepting_block.unwrap(),
                        reward: reward.clone().unwrap(),
                        blocks: height,
                        elapsed: started.elapsed(),
                    };
                    let (resume, wait) = tokio::sync::oneshot::channel();
                    assert!(pause.send((first, resume)).is_ok());
                    wait.blocking_recv().expect("first-point observer stopped before validation");
                }
            }
            if height % 10_000 == 0 || height == blocks || (profile.uses_quhash() && height < 10_000 && height % 500 == 0) {
                if profile.uses_quhash() {
                    let header = source.get_header(sink).unwrap();
                    eprintln!(
                        "QUHASH_PREFIX height={height} timestamp={} daa={} cumulative_work={:?}",
                        header.timestamp, header.daa_score, header.blue_work
                    );
                }
                eprintln!(
                    "PQ_RECOVERY_PREFIX blocks={height} elapsed_ms={} sink={sink} profile={}",
                    started.elapsed().as_millis(),
                    profile.name()
                );
            }
        }
        if let Some(point) = first_point {
            let observed = Instant::now();
            while source.pruning_point() == point
                || !source.is_pruning_utxoset_stable()
                || source.get_block_status(point).is_some_and(|s| s.has_block_body())
            {
                assert!(observed.elapsed() < Duration::from_secs(3600), "second pruning sample never stabilized");
                std::thread::sleep(Duration::from_millis(100));
            }
            assert_eq!(source.get_header(source.pruning_point()).unwrap().blue_score, params.finality_depth() * 2);
        }
        let (historical_payment_block, historical_payment_id, historical_payment_coinbase_id, historical_payment_hash) =
            historical_payment.unwrap();
        Seed {
            historical_payment_hash,
            first_point,
            first_block: first_block.unwrap(),
            history_sha256: journal.map(|j| j.finish()),
            sink,
            old_block: old_block.unwrap(),
            historical_payment_block,
            historical_payment_id,
            historical_payment_coinbase_id,
            historical_payment_accepting_block: historical_payment_accepting_block.unwrap(),
            reward: reward.unwrap(),
            blocks,
            elapsed: started.elapsed(),
        }
    })
    .await
    .expect("valid-prefix worker failed")
}

async fn eventually<F, Fut>(budget: Duration, mut check: F, label: &str)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    tokio::time::timeout(budget, async {
        while !check().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{label}"));
}

async fn assert_archived_payment(client: &GrpcClient, result: &Seed) {
    let block = client.get_block(result.historical_payment_block, true).await.unwrap();
    let payment = block
        .transactions
        .into_iter()
        .map(|rpc| Transaction::try_from(rpc).unwrap())
        .find(|tx| tx.id() == result.historical_payment_id)
        .unwrap();
    assert!(!payment.is_coinbase());
    assert_eq!(payment.payload, HISTORICAL_PAYLOAD);
    assert_eq!(kaspa_consensus_core::hashing::tx::hash(&payment), result.historical_payment_hash);
    let history = client.get_virtual_chain_from_block(result.historical_payment_block, true, None).await.unwrap();
    assert!(history.removed_chain_block_hashes.is_empty());
    let accepted = history
        .accepted_transaction_ids
        .iter()
        .find(|accepted| accepted.accepting_block_hash == result.historical_payment_accepting_block)
        .expect("historical payment accepting block is missing");
    assert_eq!(accepted.accepted_transaction_ids.len(), 2);
    assert!(accepted.accepted_transaction_ids.contains(&result.historical_payment_coinbase_id));
    assert!(accepted.accepted_transaction_ids.contains(&result.historical_payment_id));
}

async fn identity(client: &GrpcClient, params: &Params) {
    let info = client.get_server_info().await.unwrap();
    info.verify_pq_identity(Hash::from_bytes(params.pq_chain_id.unwrap()), params.genesis.hash).unwrap();
    assert!(info.has_utxo_index);
}

async fn checkpoint(client: &GrpcClient, sink: Hash, owner: &Address, expected: &RpcUtxosByAddressesEntry, budget: Duration) {
    let mut last_view = None;
    let mut last_entries = vec![];
    let result = tokio::time::timeout(budget, async {
        loop {
            let before = client.get_block_dag_info().await.unwrap();
            // A genuine new-node IBD temporarily withholds the indexed view.
            // Retry only this observation until the declared checkpoint exists.
            if let Ok(entries) = client.get_utxos_by_addresses(vec![owner.clone()]).await {
                let after = client.get_block_dag_info().await.unwrap();
                let matched = before.sink == sink
                    && after.sink == sink
                    && before.virtual_daa_score == after.virtual_daa_score
                    && entries.len() == 1
                    && entries[0].address == expected.address
                    && entries[0].outpoint == expected.outpoint
                    && entries[0].utxo_entry == expected.utxo_entry;
                last_view = Some(after);
                last_entries = entries;
                if matched {
                    return;
                }
            } else {
                last_view = Some(before);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await;
    assert!(result.is_ok(), "checkpoint {sink} failed; last view {last_view:?}; indexed entries {last_entries:?}");
}

async fn history_is_pruned(node: &Daemon, client: &GrpcClient, old_block: Hash) -> bool {
    let session = manager(node).consensus().unguarded_session();
    // Establish actual storage absence independently of a transport error.
    if session.async_get_block_status(old_block).await.is_some_and(|status| status.has_block_body())
        || session.async_get_block(old_block).await.is_ok()
        || session.async_get_virtual_chain_from_block(old_block, Some(1)).await.is_ok()
    {
        return false;
    }
    let body_unavailable = match client.get_block(old_block, true).await {
        // Pruning proofs may retain a header without retaining its body.
        Ok(block) => block.transactions.is_empty() && block.verbose_data.is_some_and(|data| data.is_header_only),
        Err(_) => true,
    };
    body_unavailable && client.get_virtual_chain_from_block(old_block, true, None).await.is_err()
}

/// Exercise every RPC page on the controlled linear prefix, including its single ordinary payment.
/// The absent old cursor must never be re-labelled a complete retained range.
async fn resume_history(client: &GrpcClient, start: Hash, sink: Hash, stage: &str, seed: &Seed) {
    let start_score = client.get_block(start, false).await.unwrap().header.blue_score;
    let sink_score = client.get_block(sink, false).await.unwrap().header.blue_score;
    let expected_count = sink_score.checked_sub(start_score).expect("cursor is beyond the frozen tip");
    let mut seen = HashSet::with_capacity(expected_count as usize + 1);
    seen.insert(start);
    let started = Instant::now();
    let mut cursor = start;
    let mut count = 0u64;
    while cursor != sink {
        let page = client.get_virtual_chain_from_block(cursor, true, None).await.unwrap();
        assert!(page.removed_chain_block_hashes.is_empty());
        assert!(!page.added_chain_block_hashes.is_empty(), "incomplete history returned an empty page at {cursor}");
        assert_eq!(page.added_chain_block_hashes.len(), page.accepted_transaction_ids.len());
        for (hash, acceptance) in page.added_chain_block_hashes.iter().zip(&page.accepted_transaction_ids) {
            assert!(seen.insert(*hash), "history replayed chain block {hash}");
            assert_eq!(*hash, acceptance.accepting_block_hash);
            // Only the direct successor of the historical payment block accepts
            // both its coinbase and the signed payment. Every other block in this
            // linear prefix must still accept exactly one coinbase and not replay the payment.
            if *hash == seed.historical_payment_accepting_block {
                assert_eq!(acceptance.accepted_transaction_ids.len(), 2, "incorrect payment acceptance at {hash}");
                assert!(acceptance.accepted_transaction_ids.contains(&seed.historical_payment_coinbase_id));
                assert!(acceptance.accepted_transaction_ids.contains(&seed.historical_payment_id));
            } else {
                assert_eq!(acceptance.accepted_transaction_ids.len(), 1, "incorrect coinbase acceptance at {hash}");
                assert!(!acceptance.accepted_transaction_ids.contains(&seed.historical_payment_id), "payment replay at {hash}");
            }
        }
        let next = *page.added_chain_block_hashes.last().unwrap();
        assert_ne!(next, cursor);
        count += page.added_chain_block_hashes.len() as u64;
        assert!(count <= expected_count, "cursor replayed or exceeded the frozen chain");
        cursor = next;
    }
    assert_eq!(count, expected_count);
    let end = client.get_virtual_chain_from_block(cursor, true, None).await.unwrap();
    assert!(
        end.added_chain_block_hashes.is_empty()
            && end.removed_chain_block_hashes.is_empty()
            && end.accepted_transaction_ids.is_empty()
    );
    eprintln!(
        "PQ_RECOVERY_CURSOR PASS: stage={stage} start={start} sink={sink} blocks={count} elapsed_ms={}",
        started.elapsed().as_millis()
    );
}

async fn mine_rpc(client: &GrpcClient, payout: &Address, expected: Option<Hash>) -> Hash {
    let mut template = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let template = client.get_block_template(payout.clone(), vec![]).await.unwrap().block;
            if expected.is_none_or(|id| template.transactions.iter().any(|tx| Transaction::try_from(tx.clone()).unwrap().id() == id)) {
                break template;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("ordinary RPC template did not include the recovered-funds spend");
    let mut header = Header::try_from(&template.header).unwrap();
    let candidate = payout.prefix == PqProfile::Testnet3.prefix();
    let header = tokio::task::spawn_blocking(move || {
        let pool = candidate.then(|| rayon::ThreadPoolBuilder::new().build().unwrap());
        solve(&mut header, pool.as_ref());
        header
    })
    .await
    .unwrap();
    template.header = header.clone().into();
    assert!(client.submit_block(template, false).await.unwrap().report.is_success());
    eventually(
        Duration::from_secs(30),
        || async { client.get_block_dag_info().await.unwrap().sink == header.hash },
        "mined RPC block did not reach virtual",
    )
    .await;
    header.hash
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit short real-PoW archive restore smoke test"]
async fn pq_quhash_native_backup_restore_smoke() {
    let profile = PqProfile::Testnet3;
    let params = profile.params();
    let payout = address(profile, &PaymentKey::generate_for_suite(profile.payment_suite()).unwrap());
    let mut archive = Daemon::new_random_with_args(args(profile, true), 64);
    let rpc = archive.start().await;
    let first = mine_rpc(&rpc, &payout, None).await;
    let second = mine_rpc(&rpc, &payout, None).await;
    identity(&rpc, &params).await;
    let block = rpc.get_block(first, true).await.unwrap();
    assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, second);
    let template = rpc.get_block_template(payout.clone(), vec![]).await.unwrap().block;
    rpc.disconnect().await.unwrap();
    drop(rpc);
    let retained = tempfile::tempdir().unwrap();
    let backup = retained.path().join("archive-a-backup");
    let (digest, _) = archive.with_stopped_directory(|dir| archives::backup(dir, &backup).unwrap());
    let mut restored = Daemon::new_random_with_prepared_directory(args(profile, true), 64, |dir| {
        archives::restore(&backup, dir, &digest).unwrap();
    });
    let rpc = restored.start().await;
    identity(&rpc, &params).await;
    assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, second);
    assert_eq!(transaction_hashes(rpc.get_block(first, true).await.unwrap().transactions), transaction_hashes(block.transactions));
    let restored = rpc.get_block_template(payout, vec![]).await.unwrap().block;
    assert_eq!(restored.header.utxo_commitment, template.header.utxo_commitment);
    assert_eq!(restored.header.accepted_id_merkle_root, template.header.accepted_id_merkle_root);
    rpc.disconnect().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit 10k unchanged-profile resource calibration; not full-depth qualification"]
async fn pq_recovery_prefix_calibration() {
    run_calibration(PqProfile::Devnet1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit 10k native-clock private QuHash calibration, no pruning claim"]
async fn pq_quhash_recovery_prefix_calibration() {
    run_calibration(PqProfile::Testnet3).await;
}

async fn run_calibration(profile: PqProfile) {
    assert!(!profile.is_public(), "the public genesis does not have the controlled full-depth historical epoch");
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = profile.params();
    eprintln!("PQ_EFFECTIVE_PROFILE {}", profile_evidence::effective_profile(&params));
    let mut source = Daemon::new_random_with_args(args(profile, false), 64);
    let mut archive = Daemon::new_random_with_args(args(profile, true), 64);
    let source_rpc = source.start().await;
    let archive_rpc = archive.start().await;
    let owner = address(profile, &PaymentKey::generate_for_suite(profile.payment_suite()).unwrap());
    let filler = address(profile, &PaymentKey::generate_for_suite(profile.payment_suite()).unwrap());
    // The first 6,000 linear blocks precede the initial sampled DAA adjustment.
    // At 600k attempts per block and 640k attempts/s they alone take about 94 minutes.
    let seconds = if profile.uses_quhash() { 3 * 3600 } else { 15 * 60 };
    let result =
        seed(profile, (manager(&source), manager(&archive), None), owner.clone(), filler, 10_000, Duration::from_secs(seconds), None)
            .await;
    for rpc in [&source_rpc, &archive_rpc] {
        identity(rpc, &params).await;
        checkpoint(rpc, result.sink, &owner, &result.reward, Duration::from_secs(60)).await;
    }
    assert_archived_payment(&archive_rpc, &result).await;
    resume_history(&archive_rpc, result.old_block, result.sink, "calibration-prefix", &result).await;
    if profile.uses_quhash() {
        let source = PathBuf::from(source.args.read().appdir.clone().unwrap());
        let archive = PathBuf::from(archive.args.read().appdir.clone().unwrap());
        let sample = tokio::task::spawn_blocking(move || history::observed_storage(&source, &archive, None)).await.unwrap();
        eprintln!("QUHASH_STORAGE height={} {sample}", result.blocks);
    }
    let label = match profile {
        PqProfile::Devnet1 => "PQ_RECOVERY_CALIBRATION",
        PqProfile::Testnet3 => "PQ_QUHASH_RECOVERY_CALIBRATION",
        PqProfile::Testnet2 => {
            unreachable!("historical full-depth qualification uses only the controlled elapsed epochs")
        }
    };
    eprintln!(
        "{label} blocks={} elapsed_ms={} scope=valid_prefix_only profile={}",
        result.blocks,
        result.elapsed.as_millis(),
        profile.name()
    );
    source_rpc.disconnect().await.unwrap();
    archive_rpc.disconnect().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit full 1.08M-depth profile plus finality sample; 330-minute budget"]
async fn pq_full_depth_pruning_archive_ibd_reopen_and_spend() {
    qualify_full_depth(PqProfile::Devnet1, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit private two-point native-clock recovery, real wallet and PoW, multi-day budget"]
async fn pq_quhash_full_depth_archive_ibd_reopen_and_spend() {
    qualify_full_depth(PqProfile::Testnet3, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit private history production only, no receiver qualification"]
async fn pq_quhash_prepare_native_history() {
    qualify_full_depth(PqProfile::Testnet3, true).await;
}

fn budgets(profile: PqProfile) -> (Duration, Duration) {
    if profile.uses_quhash() {
        // 1,944,200 blocks at 10 BPS, plus PoW variance, two stops and IBD.
        (Duration::from_secs(96 * 3600), Duration::from_secs(84 * 3600))
    } else {
        (FULL_BUDGET, SEED_BUDGET)
    }
}

async fn qualify_full_depth(profile: PqProfile, prepare_only: bool) {
    assert!(!profile.is_public(), "the public genesis does not have the controlled full-depth historical epoch");
    kaspa_alloc::init_allocator_with_default_settings();
    // Match the actual kaspa-p2p-flows crate target so a stalled proof or
    // header/body download leaves stage-level evidence in the recovery log.
    kaspa_core::log::try_init_logger("warn,kaspa_p2p_flows::ibd=info,kaspa_consensus::pipeline::pruning_processor=info");
    assert!(log::log_enabled!(target: "kaspa_p2p_flows::ibd::flow", log::Level::Info), "IBD stage diagnostics must be enabled");
    // Keep ownership outside Timeout: on a budget failure the named future is
    // dropped during panic, allowing DaemonDirectory to preserve diagnostics.
    let mut scenario = Box::pin(run_full_depth(profile, prepare_only));
    let (full_budget, _) = budgets(profile);
    let completed = tokio::time::timeout(full_budget, scenario.as_mut()).await;
    assert!(completed.is_ok(), "full-depth recovery exceeded its declared {}-minute budget", full_budget.as_secs() / 60);
}

async fn run_full_depth(profile: PqProfile, prepare_only: bool) {
    let (full_budget, seed_budget) = budgets(profile);
    let params = profile.params();
    assert!(!params.skip_proof_of_work);
    // The first non-genesis pruning sample is one finality interval above
    // genesis. Merely producing `pruning_depth` blocks cannot qualify pruning.
    let blocks = params.pruning_depth() + params.finality_depth() * (if profile.uses_quhash() { 2 } else { 1 }) + 200;
    assert_eq!(
        blocks,
        if profile.uses_quhash() { 1_944_200 } else { 1_512_200 },
        "controlled profile retains its full-depth qualification obligation"
    );
    assert_eq!(params.target_time_per_block(), 100);
    eprintln!("PQ_EFFECTIVE_PROFILE {}", profile_evidence::effective_profile(&params));
    eprintln!(
        "PQ_RECOVERY_BEGIN chain_id={} genesis={} blocks={blocks} pruning_depth={} finality_depth={} real_pow=true full_budget_s={} seed_budget_s={} profile={}",
        Hash::from_bytes(params.pq_chain_id.unwrap()),
        params.genesis.hash,
        params.pruning_depth(),
        params.finality_depth(),
        full_budget.as_secs(),
        seed_budget.as_secs(),
        profile.name()
    );
    let mut source = Daemon::new_random_with_args(args(profile, false), 64);
    let mut archive = Daemon::new_random_with_args(args(profile, true), 64);
    assert_ne!(source.args.read().appdir, archive.args.read().appdir);
    let source_rpc = source.start().await;
    let archive_rpc = archive.start().await;
    for rpc in [&source_rpc, &archive_rpc] {
        identity(rpc, &params).await;
        assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
    }
    let history = if profile.uses_quhash() { Some(history::History::open(&source, &params, blocks).await) } else { None };
    let legacy_work = (!profile.uses_quhash()).then(|| tempfile::tempdir().unwrap());
    let wallet = if matches!(profile, PqProfile::Devnet1 | PqProfile::Testnet3) {
        let receipt = if prepare_only {
            history.as_ref().unwrap().attempt.join("unused-receipt.json")
        } else {
            PathBuf::from(std::env::var("QASPA_RECOVERY_WALLET_RECEIPT").expect("public joined receipt path is required"))
        };
        assert!(receipt.is_absolute() && !receipt.exists());
        let (work, prepared) = if let Some(h) = &history {
            (h.attempt.clone(), h.manifest["prepared"].clone())
        } else {
            let work = legacy_work.as_ref().unwrap().path().to_owned();
            let prepared = recovery_wallet_phase(&source, &work, "prepare", vec![]).await;
            (work, prepared)
        };
        assert_eq!(prepared["profile"], profile.name());
        Some((work, prepared, receipt))
    } else {
        None
    };
    let key = wallet.is_none().then(|| PaymentKey::generate_for_suite(profile.payment_suite()).unwrap());
    let owner = match &wallet {
        Some((_, prepared, _)) => Address::try_from(prepared["payout"].as_str().unwrap()).unwrap(),
        None => address(profile, key.as_ref().unwrap()),
    };
    let destination = |role: &str| {
        if let Some(h) = &history {
            Address::try_from(h.manifest[role].as_str().unwrap()).unwrap()
        } else {
            address(profile, &PaymentKey::generate_for_suite(profile.payment_suite()).unwrap())
        }
    };
    let filler = destination("filler");
    let recipient = destination("recipient");
    if profile.uses_quhash() {
        for addr in [&owner, &recipient, &filler] {
            assert_eq!(addr.prefix, profile.prefix());
        }
        assert!(owner != recipient && owner != filler && recipient != filler);
    }
    let mut archive_b = history.as_ref().map(|_| Daemon::new_random_with_args(args(profile, true), 64));
    let archive_b_rpc = if let Some(node) = &mut archive_b {
        let rpc = node.start().await;
        identity(&rpc, &params).await;
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
        assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        Some(rpc)
    } else {
        None
    };
    let mut journal = history.as_ref().map(history::History::journal);
    if let Some(j) = &mut journal {
        j.nodes = Some([&source, &archive].map(|node| PathBuf::from(node.args.read().appdir.clone().unwrap())));
    }
    let first_review = if let Some(journal) = &mut journal
        && !prepare_only
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        journal.pause = Some(tx);
        Some(rx)
    } else {
        None
    };
    let mut producer = Box::pin(seed(
        profile,
        (manager(&source), manager(&archive), archive_b.as_ref().map(manager)),
        owner.clone(),
        filler.clone(),
        blocks,
        seed_budget,
        journal,
    ));
    if let Some(first_review) = first_review {
        let (first, resume) = tokio::select! {
            snapshot=first_review=>snapshot.expect("native history ended before first-point handoff"),
            _=&mut producer=>panic!("first pruning sample was skipped"),
        };
        let history = history.as_ref().unwrap();
        for rpc in [&source_rpc, &archive_rpc].into_iter().chain(archive_b_rpc.as_ref()) {
            checkpoint(rpc, first.sink, &owner, &first.reward, Duration::from_secs(300)).await;
        }
        assert_archived_payment(&archive_rpc, &first).await;
        assert_archived_payment(archive_b_rpc.as_ref().unwrap(), &first).await;
        assert_eq!(
            quhash::compare_next(&archive_rpc, archive_b_rpc.as_ref().unwrap(), &owner).await,
            quhash::compare_next(&source_rpc, &archive_rpc, &owner).await
        );
        eventually(
            Duration::from_secs(60 * 60),
            || async {
                history_is_pruned(&source, &source_rpc, first.old_block).await
                    && history_is_pruned(&source, &source_rpc, first.historical_payment_block).await
            },
            "first pruning sample still has an old body or accepts its cursor",
        )
        .await;
        quhash::observe_first(history, &source, &source_rpc, &params, &owner, &first).await;
        resume.send(()).unwrap();
    }
    let result = producer.await;
    for rpc in [&source_rpc, &archive_rpc] {
        identity(rpc, &params).await;
        checkpoint(rpc, result.sink, &owner, &result.reward, Duration::from_secs(5 * 60)).await;
    }
    // The first checkpoint replays a full finality interval (432,000 blocks).
    // Its catch-up has a separate bound inside the shared overall scenario budget.
    eventually(
        Duration::from_secs(60 * 60),
        || async {
            history_is_pruned(&source, &source_rpc, result.old_block).await
                && history_is_pruned(&source, &source_rpc, result.historical_payment_block).await
        },
        "the real full-depth source never pruned both known historical bodies/cursors",
    )
    .await;
    let view = source_rpc.get_block_dag_info().await.unwrap();
    let pruning_point = view.pruning_point_hash;
    assert_ne!(pruning_point, params.genesis.hash);
    let pruning_header = source_rpc.get_block(pruning_point, false).await.unwrap().header;
    let tip = source_rpc.get_block(result.sink, false).await.unwrap().header;
    assert!(tip.blue_score - pruning_header.blue_score >= params.pruning_depth());
    let old = archive_rpc.get_block(result.old_block, true).await.unwrap();
    assert_eq!(Transaction::try_from(old.transactions[0].clone()).unwrap().id(), result.reward.outpoint.transaction_id);
    let old_history = archive_rpc.get_virtual_chain_from_block(result.old_block, true, None).await.unwrap();
    assert!(!old_history.added_chain_block_hashes.is_empty());
    assert!(old_history.removed_chain_block_hashes.is_empty());
    assert!(
        old_history
            .accepted_transaction_ids
            .iter()
            .any(|accepted| accepted.accepted_transaction_ids.contains(&result.reward.outpoint.transaction_id))
    );

    eprintln!(
        "PQ_RECOVERY_PRUNING PASS: pruning_point={pruning_point} pruning_score={} tip_score={} old_block={} reward_txid={} reward_daa={} seed_elapsed_ms={}",
        pruning_header.blue_score,
        tip.blue_score,
        result.old_block,
        result.reward.outpoint.transaction_id,
        result.reward.utxo_entry.block_daa_score,
        result.elapsed.as_millis()
    );
    assert_archived_payment(&archive_rpc, &result).await;
    resume_history(&archive_rpc, result.old_block, result.sink, "archive", &result).await;

    // Reopen the actual retained archive, not a fresh or reconstructed short-depth fixture.
    let archive_directory = archive.args.read().appdir.clone();
    archive_rpc.disconnect().await.unwrap();
    drop(archive_rpc);
    archive = archive.reopen(64);
    assert_eq!(archive.args.read().appdir, archive_directory);
    let archive_rpc = archive.start().await;
    identity(&archive_rpc, &params).await;
    checkpoint(&archive_rpc, result.sink, &owner, &result.reward, Duration::from_secs(60)).await;
    assert_archived_payment(&archive_rpc, &result).await;
    eprintln!(
        "PQ_HISTORICAL_PAYLOAD_ARCHIVE_REOPEN PASS: block={} txid={} bytes={}; pruned source, retained archive, persisted reopen",
        result.historical_payment_block,
        result.historical_payment_id,
        HISTORICAL_PAYLOAD.len()
    );

    let (archive, archive_rpc, native_backup) = if let Some(history) = &history {
        history.verify_archive(&archive, &result).await;
        let peer = archive_b_rpc.as_ref().unwrap();
        checkpoint(peer, result.sink, &owner, &result.reward, Duration::from_secs(60)).await;
        assert_archived_payment(peer, &result).await;
        history.verify_archive(archive_b.as_ref().unwrap(), &result).await;
        let target = history.attempt.join("archive-a-backup");
        let backup_target = target.clone();
        archive_rpc.disconnect().await.unwrap();
        drop(archive_rpc);
        let (digest, files) = tokio::task::spawn_blocking(move || {
            archive.with_stopped_directory(|path| archives::backup(path, &backup_target).unwrap())
        })
        .await
        .unwrap();
        let expected = digest.clone();
        let mut restored = tokio::task::spawn_blocking(move || {
            Daemon::new_random_with_prepared_directory(args(profile, true), 64, |path| {
                archives::restore(&target, path, &expected).unwrap()
            })
        })
        .await
        .unwrap();
        let rpc = restored.start().await;
        identity(&rpc, &params).await;
        assert!(rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        checkpoint(&rpc, result.sink, &owner, &result.reward, Duration::from_secs(60)).await;
        assert_archived_payment(&rpc, &result).await;
        let state = quhash::compare_next(peer, &rpc, &owner).await;
        history.verify_archive(&restored, &result).await;
        (
            restored,
            rpc,
            serde_json::json!({"manifest_sha256":digest,"files":files,
            "archive_a_blocks":result.blocks,"archive_b_blocks":result.blocks,
            "restored_c_blocks":result.blocks,"state":state}),
        )
    } else {
        (archive, archive_rpc, serde_json::Value::Null)
    };

    if let Some(history) = &history {
        history.check_artifacts(result.blocks).await;
        assert!(history_is_pruned(&source, &source_rpc, result.first_point.unwrap()).await);
        let evidence = serde_json::json!({
            "history_sha256":result.history_sha256,"source":history.manifest["inputs"],
            "first_block":result.first_block.to_string(),"first_pruning_point":result.first_point.unwrap().to_string(),
            "second_pruning_point":pruning_point.to_string(),"second_score":pruning_header.blue_score,
            "blocks":result.blocks,"sink":result.sink.to_string(),"reward":result.reward,"owner":owner.to_string(),
            "historical_id":result.historical_payment_id.to_string(),"historical_hash":result.historical_payment_hash.to_string(),
            "historical_payload_hex":faster_hex::hex_string(HISTORICAL_PAYLOAD),
            "historical_block":result.historical_payment_block.to_string(),
            "historical_acceptance":result.historical_payment_accepting_block.to_string(),
            "archive_reopened_blocks_verified":result.blocks,"native_backup":native_backup,
            "replayed_blocks":history.replay_blocks
        });
        history.checkpoint("archive-reopened", &evidence);
        if prepare_only {
            eprintln!("QUHASH_HISTORY_PREPARED {evidence}");
            source_rpc.disconnect().await.unwrap();
            archive_rpc.disconnect().await.unwrap();
            return;
        }
    }
    let mut recovered = Daemon::new_random_with_args(args(profile, false), 64);
    let directory = recovered.args.read().appdir.clone();
    assert_ne!(directory, source.args.read().appdir);
    assert_ne!(directory, archive.args.read().appdir);
    let recovered_rpc = recovered.start().await;
    identity(&recovered_rpc, &params).await;
    assert_eq!(recovered_rpc.get_block_dag_info().await.unwrap().sink, params.genesis.hash);
    assert!(recovered_rpc.get_utxos_by_addresses(vec![owner.clone()]).await.unwrap().is_empty());
    eprintln!("PQ_RECOVERY_IBD begin: fresh_sink={} target={}", params.genesis.hash, result.sink);
    let (mut recovered, recovered_rpc) = if let Some(history) = &history {
        history.prepare_catchup(&recovered, pruning_point, pruning_header.blue_score).await;
        assert!(recovered_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        assert!(archive_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        quhash::interrupt(recovered, recovered_rpc, &params, pruning_point, &owner, source.p2p_port, history).await
    } else {
        (recovered, recovered_rpc)
    };
    // Capture the offline instance before reconnect. A successful fresh
    // proof after discarding our checkpoint would not demonstrate resume.
    let offline_instance = manager(&recovered).consensus().weak_consensus();
    let offline_generation = manager(&recovered).consensus().unguarded_session().utxo_set_generation();
    recovered_rpc.add_peer(format!("127.0.0.1:{}", source.p2p_port).try_into().unwrap(), false).await.unwrap();
    // Header sync, pruning-state import and retained bodies share this wait.
    // Its deadline is still bounded by the remaining full_budget.
    checkpoint(&recovered_rpc, result.sink, &owner, &result.reward, Duration::from_secs(120 * 60)).await;
    assert!(history_is_pruned(&recovered, &recovered_rpc, result.old_block).await);
    assert!(history_is_pruned(&recovered, &recovered_rpc, result.historical_payment_block).await);
    assert_eq!(recovered_rpc.get_block_dag_info().await.unwrap().pruning_point_hash, pruning_point);
    eprintln!(
        "PQ_RECOVERY_IBD PASS: sink={} pruning_point={pruning_point} reward_txid={}",
        result.sink, result.reward.outpoint.transaction_id
    );
    resume_history(&recovered_rpc, pruning_point, result.sink, "recovered", &result).await;
    let installed_generation = manager(&recovered).consensus().unguarded_session().utxo_set_generation();
    if let Some(history) = &history {
        assert!(archive_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        assert!(offline_instance.ptr_eq(&manager(&recovered).consensus().weak_consensus()));
        assert_eq!(offline_generation, installed_generation);
        history.checkpoint(
            "second-installed",
            &serde_json::json!({
                "history_sha256":result.history_sha256,"sink":result.sink.to_string(),"point":pruning_point.to_string(),
                "generation":installed_generation,"same_reopened_instance":true,"resumed_generation":offline_generation,
                "owner":owner.to_string(),"reward":result.reward
            }),
        );
    }
    recovered_rpc.disconnect().await.unwrap();
    drop(recovered_rpc);
    recovered = recovered.reopen(64);
    assert_eq!(recovered.args.read().appdir, directory);
    let mut recovered_rpc = recovered.start().await;
    identity(&recovered_rpc, &params).await;
    assert!(recovered_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
    checkpoint(&recovered_rpc, result.sink, &owner, &result.reward, Duration::from_secs(60)).await;
    assert!(history_is_pruned(&recovered, &recovered_rpc, result.old_block).await);
    resume_history(&recovered_rpc, pruning_point, result.sink, "reopened", &result).await;
    eprintln!(
        "PQ_RECOVERY_REOPEN PASS: sink={} pruning_point={pruning_point} reward_txid={}",
        result.sink, result.reward.outpoint.transaction_id
    );
    let imported_state = if profile.uses_quhash() {
        assert_ne!(installed_generation, manager(&recovered).consensus().unguarded_session().utxo_set_generation());
        assert!(history_is_pruned(&recovered, &recovered_rpc, result.historical_payment_block).await);
        let source_view = quhash::readback(&source, pruning_point, result.sink).await;
        let restored = quhash::readback(&recovered, pruning_point, result.sink).await;
        assert_eq!(source_view, restored);
        let index = quhash::verify_index(&recovered_rpc, &owner, &restored).await;
        let next = quhash::compare_next(&source_rpc, &recovered_rpc, &owner).await;
        history.as_ref().unwrap().checkpoint(
            "second-receiver-reopened",
            &serde_json::json!({
                "history_sha256":result.history_sha256,"state":restored,"next":next,"index":index,"offline":true,
                "owner":owner.to_string(),"reward":result.reward,
                "generation":manager(&recovered).consensus().unguarded_session().utxo_set_generation()
            }),
        );
        Some(restored)
    } else if wallet.is_some() {
        Some(muhash_pruning_readback(&recovered, profile, pruning_point, result.sink).await)
    } else {
        None
    };
    let directories = [
        ("pruned_source", source.args.read().appdir.clone().unwrap()),
        ("archive_source", archive.args.read().appdir.clone().unwrap()),
        ("reopened_receiver", recovered.args.read().appdir.clone().unwrap()),
    ];
    for rpc in [&source_rpc, &archive_rpc, &recovered_rpc] {
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, result.sink);
    }
    let directory_samples = tokio::task::spawn_blocking(move || {
        directories.map(|(role, path)| {
            let (bytes, vanished) = crate::pq_payment_tests::workload_directory_bytes(Path::new(&path));
            serde_json::json!({ "role": role, "logical_regular_file_bytes": bytes, "vanished_files": vanished })
        })
    })
    .await
    .expect("live full-depth storage sampling failed");
    for rpc in [&source_rpc, &archive_rpc, &recovered_rpc] {
        assert_eq!(rpc.get_block_dag_info().await.unwrap().sink, result.sink);
    }
    let live_storage = serde_json::json!({
        "schema": "qaspa.full-depth-live-storage.v1",
        "source": std::env::var("EXPECTED_SOURCE").ok(),
        "source_tree": std::env::var("QASPA_RECOVERY_SOURCE_TREE").ok(),
        "profile": profile.name(),
        "pruning_point": pruning_point.to_string(),
        "sink": result.sink.to_string(),
        "stage": "receiver reopened with no peers, before reconnect or live mining",
        "nodes": directory_samples,
        "scope": "non-atomic walk of live node appdirs while background compaction may continue; logical regular-file lengths and vanished-file counts, not allocated bytes, peak storage, WAL or device-write bytes",
    });
    eprintln!("PQ_RECOVERY_LIVE_STORAGE_REPORT {live_storage}");
    recovered_rpc.add_peer(format!("127.0.0.1:{}", source.p2p_port).try_into().unwrap(), false).await.unwrap();
    eventually(
        Duration::from_secs(20),
        || async { !recovered_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty() },
        "reopened peer did not reconnect",
    )
    .await;

    // Both historical Devnet1 and a replayed native Testnet3 prefix can
    // have an old sink. Extend through RPC before ordinary transaction relay.
    let live_sink = mine_rpc(&source_rpc, &filler, None).await;
    checkpoint(&recovered_rpc, live_sink, &owner, &result.reward, Duration::from_secs(60)).await;
    for rpc in [&source_rpc, &recovered_rpc] {
        eventually(
            Duration::from_secs(30),
            || async { rpc.get_server_info().await.unwrap().is_synced },
            "the live sink did not enable ordinary transaction relay",
        )
        .await;
    }

    assert!(view.virtual_daa_score >= result.reward.utxo_entry.block_daa_score + params.coinbase_maturity());
    // The fresh block also advances the native 500ms announcement cadence.
    // Respect it before submitting: a queued inventory has no timer-only flush.
    tokio::time::sleep(Duration::from_millis(600)).await;
    let reward_outpoint = format!("{}:{}", result.reward.outpoint.transaction_id, result.reward.outpoint.index);
    let mut wallet_payment = None;
    let mut change = None;
    let (txid, value, transaction) = if let Some((work, prepared, _)) = &wallet {
        if let Some(history) = &history {
            history.check_artifacts(result.blocks).await;
            history.fence_spend(&reward_outpoint, result.history_sha256.as_deref().unwrap());
        }
        let payment = recovery_wallet_phase(
            &recovered,
            work.as_path(),
            "spend",
            vec![
                "--recipient".into(),
                recipient.to_string(),
                "--outpoint".into(),
                reward_outpoint.clone(),
                "--reward-amount".into(),
                result.reward.utxo_entry.amount.to_string(),
            ],
        )
        .await;
        assert_eq!(&payment["prepared"], prepared);
        assert_eq!(payment["discovered_outpoint"], reward_outpoint);
        assert_eq!(payment["discovered_amount"], result.reward.utxo_entry.amount);
        assert_eq!(payment["discovered_reward_daa"], result.reward.utxo_entry.block_daa_score.to_string());
        let operation = &payment["operation"];
        let txid: Hash = operation["txid"].as_str().unwrap().parse().unwrap();
        let pending = recovered_rpc.get_mempool_entry(txid, false, false).await.unwrap();
        let transaction = Transaction::try_from(pending.transaction).unwrap();
        let value = operation["amount"].as_u64().unwrap();
        let fee = operation["fee"].as_u64().unwrap();
        let change_value = operation["change"].as_u64().unwrap();
        let change_address = Address::try_from(operation["change_address"].as_str().unwrap()).unwrap();
        let expected_outpoint: TransactionOutpoint = result.reward.outpoint.into();
        assert_eq!(transaction.id(), txid);
        assert_eq!(transaction.inputs.len(), 1);
        assert_eq!(transaction.inputs[0].previous_outpoint, expected_outpoint);
        assert_eq!(transaction.outputs.len(), 2);
        assert_eq!(transaction.outputs[0].value, value);
        assert_eq!(transaction.outputs[0].script_public_key, pay_to_address_script(&recipient).unwrap());
        assert_eq!(transaction.outputs[1].value, change_value);
        assert_eq!(transaction.outputs[1].script_public_key, pay_to_address_script(&change_address).unwrap());
        assert_eq!(value + fee + change_value, result.reward.utxo_entry.amount);
        assert_eq!(pending.fee, fee);
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(&transaction).to_string(), operation["full_hash"].as_str().unwrap());
        change = Some((change_address, change_value));
        wallet_payment = Some(payment);
        (txid, value, transaction)
    } else {
        let entry: UtxoEntry = result.reward.utxo_entry.clone().into();
        let value = result.reward.utxo_entry.amount - FEE;
        let tx = Transaction::new(
            0,
            vec![TransactionInput::new(result.reward.outpoint.into(), vec![], 0, 1)],
            vec![TransactionOutput::new(value, pay_to_address_script(&recipient).unwrap())],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        );
        let storage = MassCalculator::new_with_consensus_params(&params)
            .calc_contextual_masses(&PopulatedTransaction::new(&tx, vec![entry.clone()]))
            .unwrap();
        tx.set_mass(storage.storage_mass);
        let signed = PqPaymentSigner::new(params.pq_chain_id.unwrap(), vec![key.unwrap()])
            .unwrap()
            .try_sign(SignableTransaction::with_entries(tx, vec![entry]), std::slice::from_ref(&owner))
            .unwrap();
        let txid = signed.tx.id();
        assert_eq!(recovered_rpc.submit_transaction((&signed.tx).into(), false).await.unwrap(), txid);
        (txid, value, signed.tx)
    };
    eventually(
        Duration::from_secs(30),
        || async { source_rpc.get_mempool_entry(txid, false, false).await.is_ok() },
        "recovered-funds spend did not relay through the real P2P peer",
    )
    .await;
    let full_hash = kaspa_consensus_core::hashing::tx::hash(&transaction);
    let relayed = Transaction::try_from(source_rpc.get_mempool_entry(txid, false, false).await.unwrap().transaction).unwrap();
    assert_eq!(kaspa_consensus_core::hashing::tx::hash(&relayed), full_hash);
    let containing_block = mine_rpc(&source_rpc, &filler, Some(txid)).await;
    let final_sink = mine_rpc(&source_rpc, &filler, None).await;
    for rpc in [&source_rpc, &recovered_rpc] {
        eventually(
            Duration::from_secs(30),
            || async {
                let view = rpc.get_block_dag_info().await.unwrap();
                let spent = rpc.get_utxos_by_addresses(vec![owner.clone()]).await.unwrap();
                let received = rpc.get_utxos_by_addresses(vec![recipient.clone()]).await.unwrap();
                let change_matches = if let Some((address, amount)) = &change {
                    let entries = rpc.get_utxos_by_addresses(vec![address.clone()]).await.unwrap();
                    entries.len() == 1
                        && entries[0].outpoint.transaction_id == txid
                        && entries[0].outpoint.index == 1
                        && entries[0].utxo_entry.amount == *amount
                        && !entries[0].utxo_entry.is_coinbase
                        && entries[0].utxo_entry.script_public_key == pay_to_address_script(address).unwrap()
                } else {
                    true
                };
                view.sink == final_sink
                    && change_matches
                    && spent.is_empty()
                    && received.len() == 1
                    && received[0].outpoint.transaction_id == txid
                    && received[0].outpoint.index == 0
                    && received[0].utxo_entry.amount == value
                    && !received[0].utxo_entry.is_coinbase
                    && received[0].utxo_entry.script_public_key == pay_to_address_script(&recipient).unwrap()
            },
            "post-recovery ordinary spend did not produce the exact accepted effect",
        )
        .await;
        let path = rpc.get_virtual_chain_from_block(containing_block, true, None).await.unwrap();
        assert!(
            path.accepted_transaction_ids
                .iter()
                .any(|ids| ids.accepting_block_hash == final_sink && ids.accepted_transaction_ids.contains(&txid))
        );
        let block = rpc.get_block(containing_block, true).await.unwrap();
        let accepted = block.transactions.into_iter().map(|tx| Transaction::try_from(tx).unwrap()).find(|tx| tx.id() == txid).unwrap();
        assert_eq!(kaspa_consensus_core::hashing::tx::hash(&accepted), full_hash);
    }
    if let Some((work, prepared, receipt_path)) = &wallet {
        let witness_hex = transaction.inputs[0].signature_script.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let accepted = recovery_wallet_phase(
            &recovered,
            work.as_path(),
            "accepted",
            vec!["--node-full-hash".into(), full_hash.to_string(), "--node-witness".into(), witness_hex],
        )
        .await;
        assert_eq!(&accepted["prepared"], prepared);
        assert_eq!(accepted["operation"], wallet_payment.as_ref().unwrap()["operation"]);
        assert_eq!(accepted["accepted"], true);
        assert_eq!(accepted["journal_reopened_after_submission"], true);
        let (change_address, change_amount) = change.as_ref().unwrap();
        let schema =
            if profile.uses_quhash() { "qaspa.quhash-joined-wallet-recovery.v1" } else { "qaspa.muhash-joined-wallet-recovery.v1" };
        let mut receipt = serde_json::json!({
            "schema": schema,
            "source": prepared["source"],
            "source_tree": prepared["source_tree"],
            "profile": profile.name(),
            "network_id": params.net.to_string(),
            "chain_id": Hash::from_bytes(params.pq_chain_id.unwrap()).to_string(),
            "genesis": params.genesis.hash.to_string(),
            "node": imported_state.as_ref().unwrap(),
            "live_storage": live_storage,
            "reward": {
                "outpoint": reward_outpoint,
                "address": owner.to_string(),
                "amount": result.reward.utxo_entry.amount,
                "block_daa_score": result.reward.utxo_entry.block_daa_score.to_string(),
                "credited_after_covering_backup": true,
            },
            "wallet": accepted,
            "accepted_spend": {
                "transaction_id": txid.to_string(),
                "full_hash": full_hash.to_string(),
                "containing_block": containing_block.to_string(),
                "selected_sink": final_sink.to_string(),
                "source_peer_relay_verified": true,
                "source_and_receiver_effects_verified": true,
                "recipient": { "address": recipient.to_string(), "outpoint": format!("{txid}:0"), "amount": value },
                "change": { "address": change_address.to_string(), "outpoint": format!("{txid}:1"), "amount": change_amount },
            },
            "scope": "same full-depth prefix, independently accepted pruning header and persisted-map reconstruction, clean encrypted-wallet restore, real CLI journal and continued accepted spend; no wallet-side proof protocol or public deployment claim",
        });
        if profile.uses_quhash() {
            recovered_rpc.disconnect().await.unwrap();
            drop(recovered_rpc);
            recovered = recovered.reopen(64);
            assert_eq!(recovered.args.read().appdir, directory);
            recovered_rpc = recovered.start().await;
            identity(&recovered_rpc, &params).await;
            assert!(recovered_rpc.get_connected_peer_info().await.unwrap().peer_info.is_empty());
            assert_eq!(recovered_rpc.get_block_dag_info().await.unwrap().sink, final_sink);
            assert!(recovered_rpc.get_utxos_by_addresses(vec![owner.clone()]).await.unwrap().is_empty());
            recovered_rpc.add_peer(format!("127.0.0.1:{}", source.p2p_port).try_into().unwrap(), false).await.unwrap();
            eventually(
                Duration::from_secs(60),
                || async {
                    recovered_rpc.get_server_info().await.unwrap().is_synced && source_rpc.get_server_info().await.unwrap().is_synced
                },
                "post-payment node did not reconnect",
            )
            .await;
            receipt["accepted_change_spend"] =
                quhash::spend_change(&recovered, &recovered_rpc, &source_rpc, work.as_path(), &filler, &accepted).await;
            let change_receipt = &receipt["accepted_change_spend"];
            let change_sink: Hash = change_receipt["selected_sink"].as_str().unwrap().parse().unwrap();
            let change_block: Hash = change_receipt["containing_block"].as_str().unwrap().parse().unwrap();
            let expected_transactions = transaction_hashes(source_rpc.get_block(change_block, true).await.unwrap().transactions);
            let mut checks = Vec::new();
            for rpc in [archive_b_rpc.as_ref().unwrap(), &archive_rpc] {
                rpc.add_peer(format!("127.0.0.1:{}", source.p2p_port).try_into().unwrap(), false).await.unwrap();
                eventually(
                    Duration::from_secs(300),
                    || async { rpc.get_block_dag_info().await.unwrap().sink == change_sink },
                    "retained archive did not sync the accepted change spend",
                )
                .await;
                assert_eq!(transaction_hashes(rpc.get_block(change_block, true).await.unwrap().transactions), expected_transactions);
                assert_archived_payment(rpc, &result).await;
                checks.push(quhash::compare_next(&source_rpc, rpc, &filler).await);
            }
            assert_eq!(checks[0], checks[1]);
            receipt["native_archives_after_change"] = serde_json::json!({"sink":change_sink.to_string(),"change_block":change_block.to_string(),
                    "archive_b":checks[0],"restored_c":checks[1]});
            receipt["history_sha256"] = serde_json::json!(result.history_sha256);
            receipt["replayed_blocks"] = serde_json::json!(history.as_ref().unwrap().replay_blocks);
            history.as_ref().unwrap().check_artifacts(result.blocks).await;
            history.as_ref().unwrap().checkpoint("wallet-complete", &receipt);
            eprintln!("PQ_QUHASH_CHANGE_SPEND {}", receipt["accepted_change_spend"]);
        }
        std::fs::write(receipt_path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
        eprintln!(
            "{} PASS: reward={} txid={txid} sink={final_sink} profile={}",
            if profile.uses_quhash() { "PQ_QUHASH_JOINED_WALLET_RECOVERY" } else { "PQ_MuHash_JOINED_WALLET_RECOVERY" },
            result.reward.outpoint.transaction_id,
            profile.name()
        );
    }
    let label = match profile {
        PqProfile::Devnet1 => "PQ_FULL_DEPTH_RECOVERY",
        PqProfile::Testnet3 => "PQ_QUHASH_FULL_DEPTH_RECOVERY",
        PqProfile::Testnet2 => {
            unreachable!("historical full-depth qualification uses only the controlled elapsed epochs")
        }
    };
    eprintln!(
        "{label} PASS: blocks={} pruning_depth={} pruning_point={pruning_point} old_cursor={} recovered_spend={txid} sink={final_sink} profile={}; real PoW, archive history, actual P2P IBD, persisted reopen; no hardware/public-release/Wallet-H4 claim",
        result.blocks,
        params.pruning_depth(),
        result.old_block,
        profile.name()
    );
    recovered_rpc.disconnect().await.unwrap();
    source_rpc.disconnect().await.unwrap();
    archive_rpc.disconnect().await.unwrap();
}
