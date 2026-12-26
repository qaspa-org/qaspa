//! Testnet3 workload helpers. All timestamps here are observations in the
//! integration process. Remote node clock readings never drive scheduling.

use super::*;
use rayon::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) fn pool() -> Arc<rayon::ThreadPool> {
    let threads = std::thread::available_parallelism().unwrap().get().min(4);
    Arc::new(rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap())
}

pub(super) fn solve_counted(header: &Header, pool: &rayon::ThreadPool, deadline: Instant) -> (u64, u64) {
    // A parallel search visits nonces out of order. The winning nonce is not
    // the attempt count. Include other workers' actual checks until they stop.
    let checks = AtomicU64::new(0);
    let nonce = search(header, pool, deadline, Some(&checks));
    (nonce, checks.into_inner())
}

pub(crate) fn solve(header: &Header, pool: &rayon::ThreadPool, deadline: Instant) -> u64 {
    search(header, pool, deadline, None)
}

fn search(header: &Header, pool: &rayon::ThreadPool, deadline: Instant, checks: Option<&AtomicU64>) -> u64 {
    let pow = kaspa_pow::State::new(header);
    let deadline = deadline.min(Instant::now() + Duration::from_secs(120));
    pool.install(|| {
        let mut start = 0u64;
        loop {
            assert!(Instant::now() < deadline, "funding or live PoW exceeded the search budget");
            let end = start.checked_add(262_144).expect("PoW nonce space exhausted");
            if let Some(nonce) = (start..end).into_par_iter().find_any(|nonce| {
                if let Some(checks) = checks {
                    checks.fetch_add(1, Ordering::Relaxed);
                }
                pow.check_pow(*nonce).0
            }) {
                assert!(Instant::now() < deadline, "PoW search finished after the deadline");
                return nonce;
            }
            start = end;
        }
    })
}

/// Preserve the historical one-reward-per-input control. Testnet3 targets
/// cannot use the pilot's one-million nonce cutoff or fixed startup bits.
pub(super) async fn mine(
    client: &GrpcClient,
    peer: &GrpcClient,
    payout: &Address,
    expected: Option<Hash>,
    pool: &Option<Arc<rayon::ThreadPool>>,
) -> Hash {
    match pool {
        None => super::mine(client, peer, payout, expected).await,
        Some(pool) => mine_payments_with_pool(client, peer, payout, expected.as_slice(), Some(pool.clone())).await,
    }
}

pub(super) fn plan(funding: &[RpcUtxosByAddressesEntry], addresses: &[Address; 2], params: &Params) {
    let meter = MassCalculator::new(params);
    let mut cursor = 0;
    let mut by_shape = [0usize; 2];
    let mut total_atoms = 0;
    for sequence in 0..SUSTAINED_PAYMENTS {
        let n = inputs_for(sequence);
        let coins = &funding[cursor..cursor + n];
        let mut payment = unsigned(coins, addresses, params);
        // Local preflight only. The producer independently signs and reassesses
        // every actual transaction during its assigned slot.
        for input in &mut payment.tx.inputs {
            input.signature_script = vec![0u8; 7226];
        }
        let assessment = meter.assess_pq_transaction(&payment.as_verifiable()).unwrap();
        assert_eq!(assessment.fee, SUSTAINED_FEE);
        assert_eq!(assessment.non_contextual_masses.compute_mass, if n == 1 { 8408 } else { 16486 });
        assert_eq!(assessment.non_contextual_masses.transient_mass, if n == 1 { 29888 } else { 59000 });
        assert_eq!(assessment.contextual_masses.storage_mass, payment.tx.mass());
        total_atoms += coins.iter().map(|c| c.utxo_entry.amount).sum::<u64>();
        cursor += n;
        by_shape[n - 1] += 1;
    }
    assert_eq!(cursor, 43_200);
    assert_eq!(by_shape, [28_800, 7_200]);
    assert_eq!(cursor * 7226, 312_163_200);
    eprintln!("PQ_TESTNET3_FUNDING_READY inputs={cursor} input_atoms={total_atoms} ordinary_outputs=72000 witness_bytes=312163200");
}

pub(super) fn inputs_for(sequence: usize) -> usize {
    if sequence % 5 == 4 { 2 } else { 1 }
}

pub(super) fn unsigned(coins: &[RpcUtxosByAddressesEntry], addresses: &[Address; 2], params: &Params) -> SignableTransaction {
    let amount = coins.iter().map(|entry| entry.utxo_entry.amount).sum::<u64>();
    let change = (amount - amount / 2).checked_sub(SUSTAINED_FEE).expect("reward cannot fund recipient, change and fee");
    unsigned_payment(
        coins,
        vec![
            TransactionOutput::new(amount / 2, pay_to_address_script(&addresses[1]).unwrap()),
            TransactionOutput::new(change, pay_to_address_script(&addresses[0]).unwrap()),
        ],
        params,
    )
}

pub(super) fn observe_host() -> serde_json::Value {
    let read = |path: &str| std::fs::read_to_string(path).ok().map(|s| s.trim().to_owned());
    let field = |path: &str, key: &str| read(path)?.lines().find_map(|line| line.strip_prefix(key).map(|s| s.trim().to_string()));
    serde_json::json!({
        "kernel": read("/proc/sys/kernel/osrelease"),
        "cpu_model": field("/proc/cpuinfo", "model name").map(|s| s.trim_start_matches(':').trim().to_string()),
        "allowed_cpus": field("/proc/self/status", "Cpus_allowed_list:"),
        "ram": field("/proc/meminfo", "MemTotal:"), "ram_available": field("/proc/meminfo", "MemAvailable:"),
        "host_swap_free": field("/proc/meminfo", "SwapFree:"),
        "cgroup_v2_cpu_max": read("/sys/fs/cgroup/cpu.max"), "cgroup_v2_memory_max": read("/sys/fs/cgroup/memory.max"),
        "cgroup_v2_memory_current": read("/sys/fs/cgroup/memory.current"), "cgroup_v2_memory_events": read("/sys/fs/cgroup/memory.events"),
        "clock_source": read("/sys/devices/system/clocksource/clocksource0/current_clocksource"),
        "schedule": "Rust Instant monotonic, loopback P2P. Any external traffic shaping is recorded by the runner."
    })
}

pub(super) async fn observe_peer(peer: &GrpcClient, ledger: &parking_lot::Mutex<SustainedLedger>) {
    let mut cadence = tokio::time::interval(SUSTAINED_PERIOD);
    cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        cadence.tick().await;
        if ledger.lock().mining_done {
            break;
        }
        let entries = peer.get_mempool_entries(false, false).await.unwrap();
        let now = Instant::now();
        for entry in entries {
            let tx = Transaction::try_from(entry.transaction).unwrap();
            let hash = kaspa_consensus_core::hashing::tx::hash(&tx);
            let mut state = ledger.lock();
            let payment = state.payments.get_mut(&tx.id()).expect("peer mempool contains an unauthorized transaction");
            assert_eq!(payment.transaction_hash, hash);
            payment.peer_seen_at.get_or_insert(now);
        }
    }
}

pub(super) fn record(id: Hash, payment: &SustainedPayment, start: Instant) {
    let micros = |time: Instant| time.duration_since(start).as_micros();
    eprintln!(
        "PQ_TESTNET3_OBSERVATION {}",
        serde_json::json!({
            "id": id.to_string(), "full_hash": payment.transaction_hash.to_string(), "inputs": payment.spent,
            "sequence": payment.sequence, "scheduled_us": micros(payment.scheduled),
            "preparation_us": payment.preparation.as_micros(), "submitted_us": micros(payment.submitted_at),
            "acknowledged_us": micros(payment.acknowledged_at.unwrap()), "first_peer_observation_us": micros(payment.peer_seen_at.unwrap()),
            "containing_block": payment.containing_block.unwrap().to_string(), "accepting_block": payment.accepting_block.unwrap().to_string(),
            "both_accepted_us": micros(payment.accepted_at.unwrap()), "source_accepted_us": micros(payment.source_accepted_at.unwrap()),
            "peer_accepted_us": micros(payment.peer_accepted_at.unwrap()), "detached": false,
            "bincode_bytes": payment.serialized_size, "witness_bytes": payment.witness_bytes
        })
    );
}

pub(super) async fn next_template(node: &GrpcClient, addresses: &[Address; 2], sink: Hash) -> Hash {
    let template = node.get_block_template(addresses[0].clone(), vec![]).await.unwrap().block;
    let header = Header::try_from(&template.header).unwrap();
    assert_eq!(header.direct_parents(), &[sink]);
    assert_eq!(template.transactions.len(), 1);
    header.utxo_commitment
}

/// RPC storage metrics are currently placeholders. Sample each owned appdir
/// directly, with filesystem space distinct from logical file lengths.
pub(super) async fn sample_storage(nodes: [&GrpcClient; 2], directories: &[String; 2], started: Instant) {
    let paths = directories.to_owned();
    let files = tokio::task::spawn_blocking(move || {
        let sizes = paths.each_ref().map(|path| workload_directory_bytes(Path::new(path)));
        let available_kib = paths.each_ref().map(|path| {
            let output = std::process::Command::new("df").args(["-Pk", path]).output().ok()?;
            if !output.status.success() {
                return None;
            }
            String::from_utf8(output.stdout).ok()?.lines().last()?.split_whitespace().nth(3)?.parse::<u64>().ok()
        });
        (sizes, available_kib)
    });
    let mut pruning = Vec::new();
    for node in nodes {
        let dag = node.get_block_dag_info().await.unwrap();
        let point = node.get_block(dag.pruning_point_hash, false).await.unwrap();
        pruning.push(serde_json::json!({
            "virtual_daa": dag.virtual_daa_score, "pruning_point": dag.pruning_point_hash.to_string(),
            "point_daa": point.header.daa_score, "distance_daa": dag.virtual_daa_score.checked_sub(point.header.daa_score).unwrap()
        }));
    }
    let (sizes, available_kib) = files.await.unwrap();
    eprintln!(
        "PQ_TESTNET3_LOAD_STORAGE {}",
        serde_json::json!({
            "elapsed_ms": started.elapsed().as_millis(), "host": observe_host(),
            "appdir_logical_bytes_and_vanished": sizes, "filesystem_available_kib": available_kib,
            "pruning": pruning,
        })
    );
}
