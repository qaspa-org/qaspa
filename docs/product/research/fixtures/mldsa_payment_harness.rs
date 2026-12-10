//! Bounded interoperability harness for public, disposable fixture keys only.
//! Link the unchanged production `kaspa-mldsa` crate; no copied crypto or mock.

use kaspa_mldsa::{PAYMENT_CONTEXT, PaymentKey, verify_payment};
use serde_json::{Value, json};

fn bytes(record: &Value, field: &str) -> Vec<u8> {
    hex::decode(record[field].as_str().expect("hex fixture field")).expect("valid fixture hex")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("provide the independent public fixture path")?;
    let fixture: Value = serde_json::from_slice(&std::fs::read(path)?)?;
    assert_eq!(fixture["schema_version"], 1);
    assert_eq!(bytes(&fixture, "context_hex"), PAYMENT_CONTEXT);
    let mut cases = Vec::new();
    for case in fixture["cases"].as_array().expect("fixture cases") {
        let key = PaymentKey::from_seed(&bytes(case, "seed_hex"))?;
        let public_key = bytes(case, "public_key_hex");
        let message = bytes(case, "message_hex");
        assert_eq!(key.public_key().as_bytes(), public_key, "{}", case["id"]);
        for field in ["signature_hex", "openssl_signature_hex"] {
            assert!(verify_payment(&message, &bytes(case, field), &public_key), "{} {field}", case["id"]);
        }
        let signature = key.sign(&message)?;
        assert!(verify_payment(&message, signature.as_bytes(), &public_key));
        cases.push(json!({
            "id": case["id"],
            "public_key_hex": hex::encode(&public_key),
            "message_hex": hex::encode(&message),
            "signature_hex": hex::encode(signature.as_bytes()),
        }));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "producer": "kaspa_mldsa::PaymentKey::sign",
            "signature_mode": "hedged_os_rng",
            "context_hex": hex::encode(PAYMENT_CONTEXT),
            "cases": cases,
        }))?
    );
    Ok(())
}
