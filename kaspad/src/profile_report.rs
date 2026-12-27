//! Compiled executable profile facts; the pure Params report has one shared source.
//! This module neither selects configuration nor attests live node state.

use kaspa_consensus_core::config::params::PqProfile;

mod effective;
pub use effective::effective_profile;
use serde_json::{Value, json};

/// The normal executable's profile/format report with selected effective settings. Validate ordinary profile admission first;
/// never reinterpret an unmarked directory, start a network service, or open a DB to answer this query.
pub fn executable_profile(args: &crate::args::Args) -> std::io::Result<Value> {
    args.validate_pq_network()?;
    if args.reset_db {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "profile report refuses database reset"));
    }
    let params = args.pq_params().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "--print-pq-profile requires a known explicit PQ profile")
    })?;
    params.pq_payment_context().map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    let mut report = effective_profile(&params);
    report["unsafe_rpc"] = json!(args.unsafe_rpc);
    report["node_storage"] = json!({
        "write_version": kaspa_consensus::consensus::factory::LATEST_DB_VERSION,
        "data_directory_name": args.data_network_name(),
        "policy": "existing startup migration/refusal; equal node version alone is not wallet or SQL compatibility"
    });
    if params.uses_quhash() {
        report["node_storage"]["format"] = json!("quhash-v1");
        report["node_storage"]["policy"] = json!(if args.pq_profile().is_some_and(PqProfile::is_public) {
            "fresh instance only, no migration from another state format"
        } else {
            "fresh private instance only, no migration or reset"
        });
        report["identity"]["default_borsh_rpc_port"] = json!(params.net.default_borsh_rpc_port());
        report["identity"]["default_json_rpc_port"] = json!(params.net.default_json_rpc_port());
    }
    report["build_features"] = json!({
        "devnet_prealloc": cfg!(feature = "devnet-prealloc"),
        "heap": cfg!(feature = "heap"),
        "semaphore_trace": cfg!(feature = "semaphore-trace"),
        "debug_assertions": cfg!(debug_assertions)
    });
    // A short-depth harness binary must never be mistaken for a release build,
    // even when the invocation itself uses the ordinary profile.
    #[cfg(feature = "quhash-test-fixture")]
    {
        report["build_features"]["quhash_test_fixture"] = json!(true);
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::config::{
        genesis::PQ_TESTNET_CHAIN_ID,
        params::{ForkActivation, SubsidySchedule, pq_devnet_params, pq_testnet_params},
    };
    use kaspa_hashes::Hash;

    #[test]
    fn pq_testnet3_executable_profile_matches_independent_anchor_without_opening_data() {
        let vector: Value = serde_json::from_str(include_str!("../../testing/fixtures/pq_testnet3.json")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let appdir = format!("--appdir={}", dir.path().display());
        let args = crate::args::Args::parse(["kaspad", &appdir, "--pq-testnet-3", "--print-pq-profile"]).unwrap();
        let report = executable_profile(&args).unwrap();
        let identity = &report["identity"];
        assert_eq!(identity["profile_name"], vector["profile"]);
        assert_eq!(identity["release_class"], "local-qualification");
        assert_eq!(identity["network_id"], vector["network_id"]);
        assert_eq!(identity["address_hrp"], vector["hrp"]);
        assert_eq!(identity["chain_id"], vector["chain_id"]);
        assert_eq!(identity["genesis"]["hash"], vector["genesis_hash"]);
        assert_eq!(identity["genesis"]["utxo_commitment"], vector["utxo_commitment"]);
        assert_eq!(identity["genesis"]["coinbase_payload_hex"], vector["coinbase_payload_hex"]);
        assert_eq!(identity["p2p_network_name"], vector["network_name"]);
        assert_eq!(identity["admission_contract_version"], 3);
        assert_eq!(report["authorization"]["suite"], 2);
        assert_eq!(report["authorization"]["signature_script_bytes"], 7226);
        assert_eq!(report["timing_and_consensus"]["coinbase_maturity_daa_score"], "1000");
        assert_eq!(report["timing_and_consensus"]["skip_proof_of_work"], false);
        assert_eq!(report["state_commitment"]["scheme"], "quhash-v1");
        assert_eq!(report["state_commitment"]["digest_bytes"], 48);
        assert_eq!(report["node_storage"]["data_directory_name"], vector["directory"]);
        assert_eq!(report["node_storage"]["write_version"], 6);
        assert!(executable_profile(&crate::args::Args { pq_testnet: true, ..args }).is_err());
        assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
    }

    #[test]
    fn executable_report_tracks_effective_unsafe_rpc() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("node.toml");
        let configfile = format!("--configfile={}", path.display());
        std::fs::write(&path, "pq-testnet = true\nunsaferpc = false\n").unwrap();
        let safe = crate::args::Args::parse(["kaspad", configfile.as_str()]).unwrap();
        assert_eq!(executable_profile(&safe).unwrap()["unsafe_rpc"], json!(false));

        let overridden = crate::args::Args::parse(["kaspad", configfile.as_str(), "--unsaferpc"]).unwrap();
        assert_eq!(executable_profile(&overridden).unwrap()["unsafe_rpc"], json!(true));

        std::fs::write(&path, "pq-testnet = true\n\"unsaferp\\u0063\" = true\n").unwrap();
        let escaped = crate::args::Args::parse(["kaspad", configfile.as_str()]).unwrap();
        assert_eq!(executable_profile(&escaped).unwrap()["unsafe_rpc"], json!(true));
    }

    #[test]
    fn effective_values_and_score_units_follow_the_given_params() {
        let mut params = pq_devnet_params();
        params.blockrate.coinbase_maturity = 17;
        params.blockrate.pruning_depth = 1_234;
        params.deflationary_phase_daa_score = 9_007_199_254_740_993;
        params.crescendo_activation = ForkActivation::new(100);
        let report = effective_profile(&params);
        let timing = &report["timing_and_consensus"];
        assert_eq!(timing["coinbase_maturity_daa_score"], "17");
        assert_eq!(timing["pruning_depth_blue_score"], "1234");
        assert_eq!(timing["effective_bps_at_genesis"], 1);
        assert_eq!(timing["effective_bps_after_activation"], 10);
        assert_eq!(report["monetary_inputs"]["deflationary_phase_daa_score"], "9007199254740993");
        assert_eq!(timing["mldsa_master_activation"]["mode"], "never");
        assert_eq!(timing["mldsa_master_activation"]["daa_score"], u64::MAX.to_string());
    }

    #[test]
    fn only_a_new_subsidy_schedule_adds_report_fields() {
        let mut params = pq_testnet_params();
        assert!(effective_profile(&params)["monetary_inputs"].get("subsidy_schedule").is_none());
        params.subsidy_schedule = SubsidySchedule::Capped69B;
        let report = effective_profile(&params);
        assert_eq!(report["monetary_inputs"]["subsidy_schedule"], "Capped69B");
        assert_eq!(report["monetary_inputs"]["max_supply_atoms"], "6900000000000000000");
    }

    #[test]
    fn identity_and_root_width_come_from_the_given_genesis() {
        let mut params = pq_testnet_params();
        params.genesis.hash = Hash::from_bytes([8; 32]);
        let report = effective_profile(&params);
        assert_eq!(report["identity"]["chain_id"], Hash::from_bytes(PQ_TESTNET_CHAIN_ID).to_string());
        assert_eq!(report["identity"]["profile_name"], "pq-testnet-2");
        assert_eq!(report["identity"]["genesis"]["hash"], "08".repeat(32));
        assert_eq!(report["identity"]["genesis"]["spendable_outputs"], 0);
        assert_eq!(report["state_commitment"]["root_bytes"], 32);
        assert_eq!(report["state_commitment"]["scheme"], "quhash-v1");
        assert_eq!(report["authorization"]["suite"], 2);
        assert_eq!(report["authorization"]["max_payment_inputs"], 6);
        assert_eq!(report["authorization"]["signature_script_bytes"], 7226);
        let pilot = effective_profile(&pq_devnet_params());
        assert_eq!(pilot["state_commitment"]["scheme"], "muhash3072-blake2b256");
        assert!(pilot["state_commitment"]["serialized_version"].is_null());
        assert_eq!(pilot["authorization"]["signature_script_bytes"], 3739);
    }
}
