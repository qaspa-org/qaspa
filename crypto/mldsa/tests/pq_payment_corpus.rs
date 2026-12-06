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
