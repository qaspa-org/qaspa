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

#[test]
fn pq_testnet3_openssl_87_vectors_require_exact_suite_context_and_key() {
    use kaspa_addresses::PaymentSuite::{Mldsa44, Mldsa87};
    use kaspa_mldsa::{payment_commitment_for_suite, verify_payment_for_suite};
    use ml_dsa::MlDsa87;

    let corpus: Value = serde_json::from_str(include_str!("../../../testing/fixtures/pq_payment_87.json")).unwrap();
    assert_eq!(corpus["profile"], "pq-testnet-3");
    assert_eq!(bytes(&corpus["context_hex"]), Mldsa87.signing_context());
    for record in corpus["keys"].as_array().unwrap() {
        let key = PaymentKey::from_seed_for_suite(Mldsa87, &bytes(&record["test_only_seed_hex"])).unwrap();
        let public = key.public_key().as_bytes();
        assert_eq!(public, bytes(&record["public_key_hex"]));
        assert_eq!(payment_commitment_for_suite(Mldsa87, public).unwrap().as_slice(), bytes(&record["commitment_hex"]));
        assert!(payment_commitment_for_suite(Mldsa44, public).is_err());
    }
    let mut verified = 0;
    for case in corpus["cases"].as_array().unwrap() {
        for (index, signing) in case["signing"].as_array().unwrap().iter().enumerate() {
            let mut message = bytes(&signing["message_hex"]);
            let witness = bytes(&case["transaction"]["inputs"][index]["witness_hex"]);
            assert_eq!(witness.len(), 7226);
            let (signature, public) = (&witness[3..4630], &witness[4634..]);
            assert_eq!(public, bytes(&corpus["keys"][index]["public_key_hex"]));
            assert!(verify_payment_for_suite(Mldsa87, &message, signature, public));
            assert!(!verify_payment_for_suite(Mldsa44, &message, signature, public));
            let wrong_key = bytes(&corpus["keys"][(index + 1) % 6]["public_key_hex"]);
            assert!(!verify_payment_for_suite(Mldsa87, &message, signature, &wrong_key));
            let key = VerifyingKey::<MlDsa87>::decode(&EncodedVerifyingKey::<MlDsa87>::try_from(public).unwrap());
            let parsed = ml_dsa::Signature::<MlDsa87>::try_from(signature).unwrap();
            assert!(!key.verify_with_context(&message, b"", &parsed));
            assert!(!key.verify_with_context(&message, b"Qaspa/PQPayment/v2", &parsed));
            message[27] ^= 1;
            assert!(!verify_payment_for_suite(Mldsa87, &message, signature, public));
            verified += 1;
        }
    }
    assert_eq!(verified, 40);
}

#[test]
fn pq_testnet3_lamps_published_seed_reconstructs_the_expected_authorization() {
    use kaspa_addresses::PaymentSuite::Mldsa87;

    // LAMPS ML-DSA-87 public example pair distributed in ml-dsa 0.1.3
    // tests/examples/ML-DSA-87-seed.priv and ML-DSA-87.pub. This disposable
    // seed has no monetary use. Independently obtain the expected hash via
    // hashlib.blake2b(b"\x02" + spki_der[22:], key=b"QaspaPaymentKeyV1", digest_size=32).
    let seed = hex::decode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").unwrap();
    let key = PaymentKey::from_seed_for_suite(Mldsa87, &seed).unwrap();
    let actual = kaspa_mldsa::payment_commitment_for_suite(Mldsa87, key.public_key().as_bytes()).unwrap();
    assert_eq!(hex::encode(actual), "c8e55393da583d34a1e5e456628da5918a6c106b54e58ad225d9c9ac9b50a420");
}
