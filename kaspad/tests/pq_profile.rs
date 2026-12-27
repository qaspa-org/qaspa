//! Probe the real command boundary. In particular the profile diagnostic must
//! not initialize logging, create the data directory, or emit partial JSON.
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn report(root: &Path, flags: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kaspad"));
    // Do not let a developer's inherited daemon flags select a different network.
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("KASPAD_") {
            command.env_remove(name);
        }
    }
    let output = command
        .current_dir(root)
        .env("HOME", root)
        .arg("--appdir")
        .arg(root.join("app"))
        .arg("--print-pq-profile")
        .args(flags)
        .output()
        .unwrap();
    assert!(!root.join("app").exists());
    output
}

#[test]
fn pq_profile_binary_reports_only_the_selected_identity() {
    let dir = tempfile::tempdir().unwrap();
    let expected: Value = serde_json::from_str(include_str!("../../testing/fixtures/pq_testnet3.json")).unwrap();
    let output = report(dir.path(), &["--pq-testnet-3", "--enable-mainnet-mining"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let profile: Value = serde_json::from_slice(&output.stdout).unwrap();
    let identity = &profile["identity"];
    assert_eq!(identity["chain_id"], expected["chain_id"]);
    assert_eq!(identity["genesis"]["hash"], expected["genesis_hash"]);
    assert_eq!(identity["p2p_network_name"], expected["network_name"]);
    assert_eq!(profile["node_storage"]["format"], "quhash-v1");
    assert_eq!(profile["authorization"]["signature_script_bytes"], 7226);
    let shared: Value = serde_json::from_str(include_str!("../../testing/fixtures/pq_address_profiles_v1.json")).unwrap();
    for (index, flag, admission, commitment, script_bytes) in
        [(0, "--pq-devnet", 2, "muhash3072-blake2b256", 3739), (1, "--pq-testnet", 3, "quhash-v1", 7226)]
    {
        let output = report(dir.path(), &[flag]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        let expected = &shared["profiles"][index];
        assert_eq!(report["identity"]["chain_id"], expected["chain_id"]);
        assert_eq!(report["identity"]["genesis"]["hash"], expected["genesis_hash"]);
        assert_eq!(report["identity"]["admission_contract_version"], admission);
        assert_eq!(report["state_commitment"]["scheme"], commitment);
        assert_eq!(report["authorization"]["signature_script_bytes"], script_bytes);
    }
}

#[test]
fn pq_profile_binary_refuses_conflicts_before_opening_data() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("other.toml"), "pq-testnet = true\n").unwrap();
    for (flags, diagnostic) in [
        (&[][..], "Profile report refused:"),
        (&["--pq-testnet-3", "--configfile=other.toml"][..], "select only one PQ profile"),
        (&["--pq-testnet-3", "--reset-db"][..], "--reset-db"),
        (&["--pq-testnet-3", "--testnet"][..], "--testnet"),
        (&["--pq-testnet-3", "--listen=0.0.0.0:26413"][..], "loopback"),
    ] {
        let output = report(dir.path(), flags);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(diagnostic), "{stderr}");
    }
}
