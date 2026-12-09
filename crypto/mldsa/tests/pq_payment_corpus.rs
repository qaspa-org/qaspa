//! Frozen public fixture signatures are verified, never reproduced deterministically.

use kaspa_mldsa::{PAYMENT_CONTEXT, PaymentKey, payment_commitment, verify_payment};
use ml_dsa::{EncodedVerifyingKey, MlDsa44, VerifyingKey};
use serde_json::Value;

fn corpus() -> Value {
    serde_json::from_str(include_str!("../../../testing/fixtures/pq_payment_v1.json")).unwrap()
}

fn bytes(value: &Value) -> Vec<u8> {
    hex::decode(value.as_str().unwrap()).unwrap()
}

#[test]
fn common_corpus_reconstructs_every_public_disposable_payment_key() {
    let corpus = corpus();
    assert_eq!(bytes(&corpus["context_hex"]), PAYMENT_CONTEXT);
    for record in corpus["keys"].as_array().unwrap() {
        let key = PaymentKey::from_seed(&bytes(&record["test_only_seed_hex"])).unwrap();
        assert_eq!(key.public_key().as_bytes(), bytes(&record["public_key_hex"]));
        assert_eq!(payment_commitment(key.public_key().as_bytes()).unwrap().as_slice(), bytes(&record["commitment_hex"]));
    }
}

#[test]
fn independent_payment_fixtures_match_production_keygen_and_verifier() {
    // Independent Python and OpenSSL implementations generated these public fixtures.
    // Unlike the common corpus, their signatures do not originate in this crate.
    let fixture: Value =
        serde_json::from_str(include_str!("../../../docs/product/research/fixtures/mldsa_payment_independent_v1.json")).unwrap();
    assert_eq!(fixture["schema_version"], 1);
    assert_eq!(bytes(&fixture["context_hex"]), PAYMENT_CONTEXT);
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        let key = PaymentKey::from_seed(&bytes(&case["seed_hex"])).unwrap();
        let public_key = bytes(&case["public_key_hex"]);
        assert_eq!(public_key.len(), 1312);
        assert_eq!(key.public_key().as_bytes(), public_key, "{}", case["id"]);
        for field in ["signature_hex", "openssl_signature_hex"] {
            let signature = bytes(&case[field]);
            assert_eq!(signature.len(), 2420);
            assert!(verify_payment(&bytes(&case["message_hex"]), &signature, &public_key), "{} {field}", case["id"]);
        }
    }
}

#[test]
fn common_corpus_signatures_require_exact_message_key_and_nonempty_context() {
    let corpus = corpus();
    let mut verified = 0;
    for case in corpus["cases"].as_array().unwrap() {
        for signing in case["signing"].as_array().unwrap() {
            let index = signing["input_index"].as_u64().unwrap() as usize;
            let message = bytes(&signing["message_hex"]);
            let witness = bytes(&case["transaction"]["inputs"][index]["witness_hex"]);
            assert_eq!(witness.len(), 3739);
            let (signature, public_key) = (&witness[3..2423], &witness[2427..]);
            assert!(verify_payment(&message, signature, public_key));
            let verifying = VerifyingKey::<MlDsa44>::decode(&EncodedVerifyingKey::<MlDsa44>::try_from(public_key).unwrap());
            let parsed = ml_dsa::Signature::<MlDsa44>::try_from(signature).unwrap();
            for context in corpus["reject"]["contexts_hex"].as_array().unwrap() {
                assert!(!verifying.verify_with_context(&message, &bytes(context), &parsed));
            }
            let mut changed = message.clone();
            changed[27] ^= 1; // nonzero, different replay domain
            assert!(!verify_payment(&changed, signature, public_key));
            let wrong_key = bytes(&corpus["keys"][(index + 1) % 6]["public_key_hex"]);
            assert!(!verify_payment(&message, signature, &wrong_key));
            assert!(!verify_payment(&message, &signature[..2419], public_key));
            verified += 1;
        }
    }
    assert_eq!(verified, 16);
}
