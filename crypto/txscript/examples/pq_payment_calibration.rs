//! Bounded core calibration: actual VM verification, no PQ signature cache.
//! Candidate-specific local measurement; this does not set production limits.

#[path = "../../../testing/fixtures/pq_payment.rs"]
mod fixture;
#[path = "../../../kaspad/src/profile_report/effective.rs"]
mod profile_evidence;

use kaspa_consensus_core::{
    config::{genesis::PQ_DEVNET_CHAIN_ID, params::pq_devnet_params},
    hashing::sighash::SigHashReusedValuesUnsync,
    mass::{MassCalculator, transaction_estimated_serialized_size},
};
use kaspa_txscript::{TxScriptEngine, caches::Cache};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{hint::black_box, process::Command, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if cfg!(debug_assertions) {
        return Err("run this calibration with --release".into());
    }
    let iterations: u32 = std::env::args().nth(1).map(|text| text.parse()).transpose()?.unwrap_or(20);
    if !(1..=10_000).contains(&iterations) {
        return Err("iterations must be in 1..=10000".into());
    }
    let corpus = fixture::corpus();
    let params = pq_devnet_params();
    assert_eq!(fixture::bytes(&corpus["chain_id_hex"]), PQ_DEVNET_CHAIN_ID);
    let rustc = Command::new("rustc").arg("--version").output()?;
    if !rustc.status.success() {
        return Err("could not record the calibration toolchain".into());
    }
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let cpu = cpu.lines().find(|line| line.starts_with("model name")).unwrap_or("unavailable");
    println!(
        "{}",
        json!({
            "kind": "environment", "corpus_revision": corpus["revision"],
            "corpus_sha256": format!("{:x}", Sha256::digest(fixture::JSON.as_bytes())),
            "build_mode": "release", "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "cpu": cpu, "toolchain": String::from_utf8(rustc.stdout)?.trim(),
            "ml_dsa": "0.1.3", "pq_signature_cache": false,
            "effective_profile": profile_evidence::effective_profile(&params),
            "logical_cpus_available": std::thread::available_parallelism().map(|n| n.get()).ok(),
            "measurement_scope": "single-process uncached VM corpus; no relay, durable wallet or sustained TPS claim",
            "warmup_iterations": 0, "requested_iterations_per_scenario": iterations
        })
    );
    let calculator = MassCalculator::new_with_consensus_params(&params);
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
            let start = Instant::now();
            for _ in 0..iterations {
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
                    .with_pq_chain_id(Some(PQ_DEVNET_CHAIN_ID))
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
            }
            let elapsed = start.elapsed();
            let masses = calculator.calc_non_contextual_masses(&transaction.tx);
            let storage = calculator.calc_contextual_masses(&populated).ok_or("invalid fixture mass")?;
            println!(
                "{}",
                json!({
                    "kind": "vm_measurement", "case": case["name"], "scenario": scenario, "iterations": iterations,
                    "inputs": transaction.tx.inputs.len(), "outputs": transaction.tx.outputs.len(),
                    "witness_bytes": transaction.tx.inputs.iter().map(|input| input.signature_script.len()).sum::<usize>(),
                    "elapsed_scope": "all VM input attempts in this scenario; includes parsing and verification",
                    "transport_bytes": serde_json::Value::Null,
                    "vm_input_attempts": attempts,
                    "signature_verification_attempts": if scenario == "malformed_length" { 0 } else { attempts },
                    "elapsed_ns": elapsed.as_nanos(), "estimated_serialized_size": transaction_estimated_serialized_size(&transaction.tx),
                    "compute_mass": masses.compute_mass, "transient_mass": masses.transient_mass,
                    "storage_mass": storage.storage_mass
                })
            );
        }
    }
    Ok(())
}
