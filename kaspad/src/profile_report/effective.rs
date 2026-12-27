//! Output-only Params report shared verbatim with qualification examples.
//! This source has no daemon runtime, build-feature, or storage dependencies.

use kaspa_consensus_core::{
    config::params::{ForkActivation, Params, PqProfile, SubsidySchedule},
    constants::{
        BLOCK_VERSION, MAX_SOMPI, PQ_PAYMENT_MAX_INPUTS, PQ_PAYMENT_MAX_OUTPUTS, SOMPI_PER_KASPA, TRANSIENT_BYTE_TO_MASS_FACTOR,
    },
    hashing::pq_payment::PQ_PAYMENT_MESSAGE_DOMAIN,
};
use kaspa_hashes::Hash;
use kaspa_utils::hex::ToHex;
use serde_json::{Value, json};

fn activation(value: ForkActivation) -> Value {
    let mode = if value == ForkActivation::always() {
        "always"
    } else if value == ForkActivation::never() {
        "never"
    } else {
        "at_daa_score"
    };
    json!({"mode": mode, "daa_score": value.daa_score().to_string()})
}

pub fn effective_profile(params: &Params) -> Value {
    // Exhaustive on purpose: a new Params field requires an explicit reporting disposition.
    let Params {
        dns_seeders,
        net,
        genesis,
        pq_chain_id,
        timestamp_deviation_tolerance,
        max_difficulty_target,
        max_difficulty_target_f64,
        past_median_time_window_size,
        difficulty_window_size,
        min_difficulty_window_size,
        coinbase_payload_script_public_key_max_len,
        max_coinbase_payload_len,
        max_tx_inputs,
        max_tx_outputs,
        max_signature_script_len,
        max_script_public_key_len,
        mass_per_tx_byte,
        mass_per_script_pub_key_byte,
        mass_per_sig_op,
        max_block_mass,
        storage_mass_parameter,
        deflationary_phase_daa_score,
        pre_deflationary_phase_base_subsidy,
        subsidy_schedule,
        skip_proof_of_work,
        max_block_level,
        pruning_proof_m,
        blockrate,
        pre_crescendo_target_time_per_block,
        crescendo_activation,
        mldsa_master_activation,
    } = params;
    let chain = pq_chain_id.expect("PQ qualification must use an explicit profile");
    let profile = PqProfile::ALL.into_iter().find(|p| p.chain_id() == chain).expect("PQ qualification must use a known profile");
    let suite = profile.payment_suite();
    let history = params.bps_history();
    let identity = json!({
        "profile_name": profile.name(),
        "release_class": if profile.is_public() { "public-testnet-candidate" } else { "local-qualification" },
        "network_id": net.to_string(), "p2p_network_name": params.network_name(),
        "chain_id": Hash::from_bytes(chain).to_string(), "address_hrp": params.prefix().to_string(),
        "admission_contract_version": profile.admission_version(),
        "dns_seeders": dns_seeders, "default_p2p_port": params.default_p2p_port(),
        "default_rpc_port": params.default_rpc_port(),
        "genesis": {
            "hash": genesis.hash.to_string(), "version": genesis.version,
            "hash_merkle_root": genesis.hash_merkle_root.to_string(),
            "utxo_commitment": genesis.utxo_commitment.to_string(),
            "timestamp_ms": genesis.timestamp.to_string(), "bits": genesis.bits,
            "nonce": genesis.nonce.to_string(), "daa_score": genesis.daa_score.to_string(),
            "coinbase_payload_hex": genesis.coinbase_payload.to_hex(),
            "spendable_outputs": genesis.build_genesis_transactions().iter().map(|tx| tx.outputs.len()).sum::<usize>()
        }
    });
    let timing = json!({
        "target_time_per_block_ms": blockrate.target_time_per_block,
        "declared_pre_crescendo_target_time_per_block_ms": pre_crescendo_target_time_per_block,
        "effective_bps_at_genesis": history.get(genesis.daa_score),
        "effective_bps_before_activation": history.before(), "effective_bps_after_activation": history.after(),
        "crescendo_activation": activation(*crescendo_activation),
        "mldsa_master_activation": activation(*mldsa_master_activation),
        "timestamp_deviation_tolerance_seconds": timestamp_deviation_tolerance,
        "median_window_samples": past_median_time_window_size,
        "median_sample_rate_blocks": blockrate.past_median_time_sample_rate,
        "difficulty_window_samples": difficulty_window_size,
        "minimum_difficulty_window_samples": min_difficulty_window_size,
        "difficulty_sample_rate_blocks": blockrate.difficulty_sample_rate,
        "coinbase_maturity_daa_score": blockrate.coinbase_maturity.to_string(),
        "ghostdag_k": blockrate.ghostdag_k, "max_block_parents": blockrate.max_block_parents,
        "mergeset_size_limit": blockrate.mergeset_size_limit,
        "merge_depth_blue_score": blockrate.merge_depth.to_string(),
        "finality_depth_blue_score": blockrate.finality_depth.to_string(),
        "pruning_depth_blue_score": blockrate.pruning_depth.to_string(),
        "pruning_proof_m": pruning_proof_m, "max_block_level": max_block_level,
        "skip_proof_of_work": skip_proof_of_work, "max_difficulty_target_hex": max_difficulty_target.to_hex(),
        "max_difficulty_target_f64_approximation": max_difficulty_target_f64
    });
    let resource_rules = json!({
        "max_tx_inputs": max_tx_inputs, "max_tx_outputs": max_tx_outputs,
        "max_signature_script_bytes": max_signature_script_len, "max_script_public_key_bytes": max_script_public_key_len,
        "max_coinbase_payload_script_public_key_bytes": coinbase_payload_script_public_key_max_len,
        "max_coinbase_payload_bytes": max_coinbase_payload_len,
        "mass_per_tx_byte": mass_per_tx_byte, "mass_per_script_public_key_byte": mass_per_script_pub_key_byte,
        "mass_per_sig_op": mass_per_sig_op, "max_block_mass": max_block_mass,
        "storage_mass_parameter": storage_mass_parameter.to_string(),
        "transient_byte_to_mass_factor": TRANSIENT_BYTE_TO_MASS_FACTOR,
        "dimensions": ["compute_mass", "transient_mass", "contextual_storage_mass"],
        "estimated_serialized_size_is_transport_bytes": false
    });
    let mut fields = vec![
        "txid32",
        "index_le32",
        "accepting_daa_le64",
        "amount_le64",
        "coinbase_u8",
        "script_version_le16",
        "script_length_le64",
        "script_bytes",
    ];
    let state_commitment = if profile.uses_quhash() {
        fields.push("absent_id_u8");
        json!({
            "scheme": "quhash-v1", "serialized_version": 1,
            "root_bytes": genesis.utxo_commitment.as_bytes().len(),
            "digest_bytes": 48, "record_codec": "quhash-v1",
            "codec": "consensus/core/src/quhash.rs::write_record", "codec_fields": fields,
            "selection": "fixed QuHash commitment from genesis"
        })
    } else {
        json!({
            "scheme": "muhash3072-blake2b256", "serialized_version": Value::Null,
            "root_bytes": genesis.utxo_commitment.as_bytes().len(),
            "digest_bytes": 32, "record_codec": "outpoint-daa-amount-coinbase-script-v1",
            "codec": "consensus/core/src/muhash.rs::write_utxo", "codec_fields": fields,
            "selection": "fixed MuHash commitment"
        })
    };
    let mut report = json!({
        "schema": "qaspa.pq-effective-profile.v1", "scope": "compiled Params; not live-node attestation or public-launch approval",
        "identity": identity, "timing_and_consensus": timing, "resource_rules": resource_rules,
        "monetary_inputs": {
            "atoms_per_coin": SOMPI_PER_KASPA.to_string(),
            "per_transaction_amount_cap_atoms": MAX_SOMPI.to_string(),
            "deflationary_phase_daa_score": deflationary_phase_daa_score.to_string(),
            "pre_deflationary_phase_base_subsidy_atoms": pre_deflationary_phase_base_subsidy.to_string(),
            "supply_claim": "parameters only; neither nominal issuance nor accepted/spendable supply"
        },
        "authorization": {
            "block_version": BLOCK_VERSION, "ordinary_transaction_version": 0,
            "script_version": suite.script_version(), "suite": suite.suite_byte(),
            "signing_context_utf8": std::str::from_utf8(suite.signing_context()).unwrap(),
            "message_domain_utf8": std::str::from_utf8(PQ_PAYMENT_MESSAGE_DOMAIN).unwrap(),
            "output_commitment_bytes": suite.commitment_len(),
            "signature_script_bytes": suite.witness_len(),
            "max_payment_inputs": PQ_PAYMENT_MAX_INPUTS, "max_payment_outputs": PQ_PAYMENT_MAX_OUTPUTS,
            "ordinary_payload": "opaque signed bytes within the standard transaction mass and fee rules (transient_byte_to_mass_factor)",
            "signing_platform": "linux-x86_64",
            "source": "consensus/core/src/hashing/pq_payment.rs and crypto/mldsa/src/payment.rs"
        },
        "state_commitment": state_commitment,
        "hash_widths": {"header_id_bytes": Hash::default().as_bytes().len(), "transaction_id_bytes": Hash::default().as_bytes().len()},
        "integer_encoding": "atomic amounts, DAA/depth scores and nonces are decimal strings; limits/counts are JSON integers"
    });
    // Reported only when it differs from the inherited rule, so existing profile reports stay byte-identical.
    if *subsidy_schedule != SubsidySchedule::Inherited {
        report["monetary_inputs"]["subsidy_schedule"] = json!(format!("{subsidy_schedule:?}"));
        report["monetary_inputs"]["max_supply_atoms"] = json!(subsidy_schedule.max_supply().to_string());
    }
    report
}
