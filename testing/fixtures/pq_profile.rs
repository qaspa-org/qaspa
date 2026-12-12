//! Derived evidence for the Params actually used by PQ qualification.
//! This is an output-only report, not a profile registry, configuration loader or live-node attestation.

use kaspa_consensus_core::{
    config::params::{ForkActivation, Params},
    constants::{
        BLOCK_VERSION, MAX_SOMPI, PQ_PAYMENT_COMMITMENT_SIZE, PQ_PAYMENT_MAX_INPUTS, PQ_PAYMENT_MAX_OUTPUTS,
        PQ_PAYMENT_SCRIPT_VERSION, PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE, SOMPI_PER_KASPA, TRANSIENT_BYTE_TO_MASS_FACTOR,
    },
    hashing::pq_payment::PQ_PAYMENT_MESSAGE_DOMAIN,
};
use kaspa_hashes::Hash;
use kaspa_mldsa::{PAYMENT_CONTEXT, PAYMENT_SUITE};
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
        skip_proof_of_work,
        max_block_level,
        pruning_proof_m,
        blockrate,
        pre_crescendo_target_time_per_block,
        crescendo_activation,
        mldsa_master_activation,
    } = params;
    let chain = pq_chain_id.expect("PQ qualification must use an explicit profile");
    let history = params.bps_history();
    let identity = json!({
        "network_id": net.to_string(), "p2p_network_name": params.network_name(),
        "chain_id": Hash::from_bytes(chain).to_string(), "address_hrp": params.prefix().to_string(),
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
    json!({
        "schema": "qaspa.pq-effective-profile.v1", "scope": "compiled qualification Params; not public-launch approval",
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
            "script_version": PQ_PAYMENT_SCRIPT_VERSION, "suite": PAYMENT_SUITE,
            "signing_context_utf8": std::str::from_utf8(PAYMENT_CONTEXT).unwrap(),
            "message_domain_utf8": std::str::from_utf8(PQ_PAYMENT_MESSAGE_DOMAIN).unwrap(),
            "output_commitment_bytes": PQ_PAYMENT_COMMITMENT_SIZE,
            "signature_script_bytes": PQ_PAYMENT_SIGNATURE_SCRIPT_SIZE,
            "max_payment_inputs": PQ_PAYMENT_MAX_INPUTS, "max_payment_outputs": PQ_PAYMENT_MAX_OUTPUTS,
            "ordinary_payload_bytes": 0, "signing_platform": "linux-x86_64",
            "source": "consensus/core/src/hashing/pq_payment.rs and crypto/mldsa/src/payment.rs"
        },
        // Current source has no state-scheme/version field in Params. Do not infer a future scheme from Chain ID.
        // Replace this source-qualified descriptor with the canonical accessor when a new scheme is implemented.
        "state_commitment": {
            "scheme": "MuHash3072", "serialized_version": Value::Null,
            "root_bytes": genesis.utxo_commitment.as_bytes().len(),
            "codec": "consensus/core/src/muhash.rs::write_utxo",
            "codec_fields": ["txid32", "index_le32", "accepting_daa_le64", "amount_le64", "coinbase_u8",
                "script_version_le16", "script_length_le64", "script_bytes"],
            "selection": "current compiled implementation; no serialized scheme/version selector"
        },
        "hash_widths": {"header_id_bytes": Hash::default().as_bytes().len(), "transaction_id_bytes": Hash::default().as_bytes().len()},
        "integer_encoding": "atomic amounts, DAA/depth scores and nonces are decimal strings; limits/counts are JSON integers"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::config::params::pq_devnet_params;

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
    fn identity_and_root_width_come_from_the_given_genesis() {
        let mut params = pq_devnet_params();
        params.pq_chain_id = Some([7; 32]);
        params.genesis.hash = Hash::from_bytes([8; 32]);
        let report = effective_profile(&params);
        assert_eq!(report["identity"]["chain_id"], "07".repeat(32));
        assert_eq!(report["identity"]["genesis"]["hash"], "08".repeat(32));
        assert_eq!(report["identity"]["genesis"]["spendable_outputs"], 0);
        assert_eq!(report["state_commitment"]["root_bytes"], 32);
        assert!(report["state_commitment"]["serialized_version"].is_null());
        assert_eq!(report["authorization"]["max_payment_inputs"], 6);
        assert_eq!(report["authorization"]["signature_script_bytes"], 3739);
    }
}
