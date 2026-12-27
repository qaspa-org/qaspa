//! Bounded core calibration: actual VM verification, no PQ signature cache.
//! Candidate-specific local measurement; this does not set production limits.

#[path = "../../../testing/fixtures/pq_payment.rs"]
mod fixture;
#[path = "../../../kaspad/src/profile_report/effective.rs"]
mod profile_evidence;

use kaspa_consensus_core::{
    config::params::PqProfile,
    hashing::sighash::SigHashReusedValuesUnsync,
    mass::{MassCalculator, transaction_estimated_serialized_size},
    pq_payment::PqPaymentContext,
};
use kaspa_txscript::{TxScriptEngine, caches::Cache};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{hint::black_box, process::Command, time::Instant};

fn proc_field(path: &str, field: &str) -> Option<String> {
    let contents = std::fs::read_to_string(path).ok()?;
    contents.lines().find_map(|line| line.strip_prefix(field)).map(|value| value.trim().to_owned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if cfg!(debug_assertions) {
        return Err("run this calibration with --release".into());
    }
    let mut args = std::env::args().skip(1);
    let iterations: u32 = args.next().map(|text| text.parse()).transpose()?.unwrap_or(20);
    if !(1..=10_000).contains(&iterations) {
        return Err("iterations must be in 1..=10000".into());
    }
    let (profile, corpus, source) = match args.next().as_deref() {
        None | Some("pq-devnet-1") => (PqProfile::Devnet1, fixture::corpus(), fixture::JSON),
        Some("pq-testnet-3") => (PqProfile::Testnet3, fixture::corpus_87(), fixture::JSON_87),
        _ => return Err("unknown calibration profile".into()),
    };
    if args.next().is_some() {
        return Err("expected [iterations] [pq-devnet-1|pq-testnet-3]".into());
    }
    let params = profile.params();
    let context = PqPaymentContext::from_profile(profile);
    assert_eq!(corpus["profile"], profile.name());
    assert_eq!(fixture::bytes(&corpus["chain_id_hex"]), context.chain_id());
    assert_eq!(fixture::bytes(&corpus["context_hex"]), context.suite().signing_context());
    let mut binary = std::fs::File::open(std::env::current_exe()?)?;
    let mut digest = Sha256::new();
    std::io::copy(&mut binary, &mut digest)?;
    let binary_sha256 = format!("{:x}", digest.finalize());
    let rustc = Command::new("rustc").arg("--version").output()?;
    if !rustc.status.success() {
        return Err("could not record the calibration toolchain".into());
    }
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let cpu = cpu.lines().find(|line| line.starts_with("model name")).unwrap_or("unavailable");
    let report = profile_evidence::effective_profile(&params);
    if profile == PqProfile::Testnet3 {
        assert_eq!(report["identity"]["admission_contract_version"], corpus["admission"]);
        assert_eq!(report["authorization"]["suite"], corpus["suite"]);
        assert_eq!(report["authorization"]["signature_script_bytes"], 7226);
        assert_eq!(report["state_commitment"]["scheme"], "quhash-v1");
        assert_eq!(report["identity"]["genesis"]["hash"], corpus["genesis"]);
    }
    println!(
        "{}",
        json!({
            "kind": "environment", "corpus_revision": corpus["revision"],
            "profile": profile.name(), "binary_sha256": binary_sha256,
            "corpus_sha256": format!("{:x}", Sha256::digest(source.as_bytes())),
            "lockfile_sha256": format!("{:x}", Sha256::digest(include_bytes!("../../../Cargo.lock"))),
            "calibration_source_sha256": format!("{:x}", Sha256::digest(include_bytes!("pq_payment_calibration.rs"))),
            "cpu_affinity": proc_field("/proc/self/status", "Cpus_allowed_list:"),
            "host_ram": proc_field("/proc/meminfo", "MemTotal:"),
            "build_mode": "release", "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "cpu": cpu, "toolchain": String::from_utf8(rustc.stdout)?.trim(),
            "ml_dsa": "0.1.3", "pq_signature_cache": false,
            "effective_profile": report,
            "logical_cpus_available": std::thread::available_parallelism().map(|n| n.get()).ok(),
            "measurement_scope": "single-process uncached VM corpus; no relay, durable wallet or sustained TPS claim",
            "warmup_iterations": 0, "requested_iterations_per_scenario": iterations
        })
    );
    let calculator = MassCalculator::new_with_consensus_params(&params);
    let mut scenarios = 0;
    let mut verifications = 0;
    for case in corpus["cases"].as_array().unwrap() {
        for scenario in ["valid", "invalid_signature", "malformed_length"] {
            let mut transaction = fixture::transaction(case);
            if scenario == "invalid_signature" {
                transaction.tx.inputs[0].signature_script[3] ^= 1;
            } else if scenario == "malformed_length" {
                transaction.tx.inputs[0].signature_script.pop();
            }
            let populated = transaction.as_verifiable();
            let cache = Cache::new(0);
            let mut attempts = 0u64;
            let mut samples = Vec::with_capacity(iterations as usize);
            let start = Instant::now();
            for _ in 0..iterations {
                let sample_start = Instant::now();
                let reused = SigHashReusedValuesUnsync::new();
                for (index, input) in transaction.tx.inputs.iter().enumerate() {
                    attempts += 1;
                    let result = TxScriptEngine::from_transaction_input(
                        black_box(&populated),
                        input,
                        index,
                        transaction.entries[index].as_ref().unwrap(),
                        &reused,
                        &cache,
                    )
                    .with_pq_payment_context(Some(context))
                    .execute();
                    if scenario == "valid" {
                        result?;
                    } else {
                        use kaspa_txscript_errors::TxScriptError;
                        if scenario == "invalid_signature" {
                            assert_eq!(result, Err(TxScriptError::EvalFalse));
                        } else {
                            assert_eq!(result, Err(TxScriptError::PqPayment("noncanonical payment witness".into())));
                        }
                        break;
                    }
                }
                samples.push(sample_start.elapsed().as_nanos());
            }
            let elapsed = start.elapsed();
            samples.sort_unstable();
            let percentile = |p: usize| samples[(samples.len() * p).div_ceil(100) - 1];
            let masses = calculator.calc_non_contextual_masses(&transaction.tx);
            let storage = calculator.calc_contextual_masses(&populated).ok_or("invalid fixture mass")?;
            let crypto_attempts = if scenario == "malformed_length" { 0 } else { attempts };
            let expected = &case["expected"];
            if scenario == "valid" {
                assert_eq!(storage.storage_mass, fixture::number(&expected["storage_mass"]));
                assert_eq!(masses.compute_mass, fixture::number(&expected["compute_mass"]));
                assert_eq!(masses.transient_mass, fixture::number(&expected["transient_mass"]));
            }
            scenarios += 1;
            verifications += crypto_attempts;
            println!(
                "{}",
                json!({
                    "profile": profile.name(),
                    "kind": "vm_measurement", "case": case["name"], "scenario": scenario, "iterations": iterations,
                    "inputs": transaction.tx.inputs.len(), "outputs": transaction.tx.outputs.len(),
                    "witness_bytes": transaction.tx.inputs.iter().map(|input| input.signature_script.len()).sum::<usize>(),
                    "elapsed_scope": "all VM input attempts in this scenario; includes parsing and verification",
                    "sample_scope": "one transaction through first failing input or all successful inputs, nearest rank",
                    "p50_ns": percentile(50), "p95_ns": percentile(95), "p99_ns": percentile(99),
                    "process_rss_after_scenario": proc_field("/proc/self/status", "VmRSS:"),
                    "process_peak_rss_to_date": proc_field("/proc/self/status", "VmHWM:"),
                    "transport_bytes": serde_json::Value::Null,
                    "vm_input_attempts": attempts,
                    "signature_verification_attempts": crypto_attempts,
                    "elapsed_ns": elapsed.as_nanos(), "estimated_serialized_size": transaction_estimated_serialized_size(&transaction.tx),
                    "compute_mass": masses.compute_mass, "transient_mass": masses.transient_mass,
                    "storage_mass": storage.storage_mass
                })
            );
        }
    }
    if profile == PqProfile::Testnet3 {
        // 40 valid input attempts and 20 first-input signature failures per iteration.
        assert_eq!(scenarios, 60);
        assert_eq!(verifications, 60 * u64::from(iterations));
        println!(
            "{}",
            json!({"kind":"PQ_TESTNET3_VM_CALIBRATION_PASS","scenarios":scenarios,
                   "iterations":iterations, "signature_verification_attempts":verifications})
        );
    }
    Ok(())
}
