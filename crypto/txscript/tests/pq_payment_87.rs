//! Exact OpenSSL-produced vectors across core, the compact parser and uncached VM.
#[path = "../../../testing/fixtures/pq_payment.rs"]
mod fixture;

use fixture::{bytes, number};
use kaspa_consensus_core::{
    config::params::PqProfile,
    hashing::{
        sighash::{SigHashReusedValuesUnsync, pq_payment_signing_message_with_context},
        tx::hash,
    },
    mass::{MassCalculator, transaction_estimated_serialized_size},
    pq_payment::PqPaymentContext,
    tx::SignableTransaction,
};
use kaspa_txscript::{
    TxScriptEngine, caches::Cache, extract_script_pub_key_address, parse_pq_signature_script_for_suite, pq_signature_script_for_suite,
};
use kaspa_txscript_errors::TxScriptError;

const PROFILE: PqProfile = PqProfile::Testnet3;
const CONTEXT: PqPaymentContext = PqPaymentContext::from_profile(PROFILE);

fn verify(tx: &SignableTransaction, profile: PqProfile) -> Result<(), TxScriptError> {
    let populated = tx.as_verifiable();
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(0);
    for (i, input) in tx.tx.inputs.iter().enumerate() {
        TxScriptEngine::from_transaction_input(&populated, input, i, tx.entries[i].as_ref().unwrap(), &reused, &cache)
            .with_pq_payment_context(Some(PqPaymentContext::from_profile(profile)))
            .execute()?;
    }
    Ok(())
}

#[test]
fn pq_testnet3_openssl_corpus_matches_signed_transaction_bytes_and_masses() {
    let corpus = fixture::corpus_87();
    let params = PROFILE.params();
    assert_eq!(corpus["genesis"], params.genesis.hash.to_string());
    assert_eq!(corpus["admission"], PROFILE.admission_version());
    assert_eq!(bytes(&corpus["chain_id_hex"]), CONTEXT.chain_id());
    for key in corpus["keys"].as_array().unwrap() {
        let address = extract_script_pub_key_address(&fixture::script(key), PROFILE.prefix()).unwrap();
        assert_eq!(address.to_string(), key["address"].as_str().unwrap());
    }
    let calculator = MassCalculator::new_with_consensus_params(&params);
    for case in corpus["cases"].as_array().unwrap() {
        let signed = fixture::transaction(case);
        let expected = &case["expected"];
        let tx = &signed.tx;
        assert_eq!(expected["transaction_id_hex"], tx.id().to_string());
        assert_eq!(expected["full_hash_hex"], hash(tx).to_string());
        assert_eq!(transaction_estimated_serialized_size(tx), number(&expected["estimated_serialized_size"]));
        let masses = calculator.calc_non_contextual_masses(tx);
        assert_eq!(masses.compute_mass, number(&expected["compute_mass"]));
        assert_eq!(masses.transient_mass, number(&expected["transient_mass"]));
        let storage = calculator.calc_contextual_masses(&signed.as_verifiable()).unwrap().storage_mass;
        assert_eq!(storage, number(&expected["storage_mass"]));
        assert_eq!(tx.mass(), storage);
        for (index, input) in tx.inputs.iter().enumerate() {
            let msg = pq_payment_signing_message_with_context(&signed.as_verifiable(), index, CONTEXT).unwrap();
            assert_eq!(msg, bytes(&case["signing"][index]["message_hex"]));
            let witness = &input.signature_script;
            let (sig, key) = parse_pq_signature_script_for_suite(CONTEXT.suite(), witness).unwrap();
            assert_eq!((sig, key), (&witness[3..4630], &witness[4634..7226]));
            assert_eq!(&pq_signature_script_for_suite(CONTEXT.suite(), sig, key).unwrap(), witness);
        }
        // Policy-only rejects must still be cryptographically valid.
        verify(&signed, PROFILE).unwrap();
    }
}

#[test]
fn pq_testnet3_frozen_authorizations_cannot_cross_profiles_or_inputs() {
    let corpus = fixture::corpus_87();
    let original = fixture::transaction(&corpus["cases"][2]);
    let old = fixture::transaction(&fixture::corpus()["cases"][2]);
    verify(&old, PqProfile::Devnet1).unwrap();
    assert!(verify(&old, PROFILE).is_err());
    for legacy in [PqProfile::Devnet1, PqProfile::Testnet2] {
        assert!(verify(&original, legacy).is_err());
    }
    let mut swapped = original.clone();
    let [first, second] = swapped.tx.inputs.as_mut_slice() else { panic!("expected two inputs") };
    std::mem::swap(&mut first.signature_script, &mut second.signature_script);
    assert!(verify(&swapped, PROFILE).is_err());
    for position in [0, 1, 2, 4630, 4631, 4632, 4633] {
        let mut changed = original.clone();
        changed.tx.inputs[0].signature_script[position] ^= 1;
        assert!(verify(&changed, PROFILE).is_err());
    }
    for len in [3739, 7225, 7227] {
        let mut changed = original.clone();
        changed.tx.inputs[0].signature_script.resize(len, 0);
        assert!(verify(&changed, PROFILE).is_err());
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn pq_testnet3_fresh_signatures_preserve_id_and_change_full_hash() {
    use kaspa_mldsa::PaymentKey;
    let corpus = fixture::corpus_87();
    let mut signed = fixture::transaction(&corpus["cases"][1]);
    let id = signed.id();
    let full_hash = hash(&signed.tx);
    let key = PaymentKey::from_seed_for_suite(CONTEXT.suite(), &bytes(&corpus["keys"][0]["test_only_seed_hex"])).unwrap();
    let message = pq_payment_signing_message_with_context(&signed.as_verifiable(), 0, CONTEXT).unwrap();
    let sig = key.sign(&message).unwrap();
    signed.tx.inputs[0].signature_script =
        pq_signature_script_for_suite(CONTEXT.suite(), sig.as_bytes(), key.public_key().as_bytes()).unwrap();
    signed.tx.finalize();
    verify(&signed, PROFILE).unwrap();
    assert_eq!(signed.id(), id);
    assert_ne!(hash(&signed.tx), full_hash);
}
