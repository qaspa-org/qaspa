//! Fixture-only producer. Every seed is public, fixed and unfit for real funds.
//! Signing uses the production hedged API; regenerated signatures will differ.

use kaspa_mldsa::PaymentKey;
use serde::Deserialize;
use serde_json::json;
use std::io::{self, Read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    key_index: usize,
    message_hex: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    io::stdin().take(131_073).read_to_string(&mut input)?;
    if input.len() > 131_072 {
        return Err("fixture request exceeds its fixed bound".into());
    }
    let requests: Vec<Request> = serde_json::from_str(&input)?;
    if requests.len() > 20 {
        return Err("too many fixture signatures".into());
    }
    let keys: Vec<_> = (1u8..=6).map(|i| PaymentKey::from_seed(&[i; 32])).collect::<Result<_, _>>()?;
    let mut signatures = Vec::new();
    for request in requests {
        let key = keys.get(request.key_index).ok_or("unknown disposable key")?;
        let message = hex::decode(request.message_hex)?;
        if message.len() > 754 || !message.starts_with(b"Qaspa/PQPayment/Message/v1\0") {
            return Err("unsupported fixture message".into());
        }
        signatures.push(hex::encode(key.sign(&message)?.as_bytes()));
    }
    let public_keys: Vec<_> = keys
        .iter()
        .enumerate()
        .map(|(index, key)| {
            json!({"key_index": index, "test_only_seed_hex": hex::encode(key.seed()),
                "public_key_hex": hex::encode(key.public_key().as_bytes())})
        })
        .collect();
    println!("{}", json!({"keys": public_keys, "signatures": signatures}));
    Ok(())
}
