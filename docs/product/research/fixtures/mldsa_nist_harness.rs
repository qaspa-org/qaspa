//! NIST sample-vector conformance through the unchanged payment key wrapper
//! and the pinned dependency's public APIs. Not an ACVP validation certificate.
//! The fixed RNG below is confined to public known-answer tests.

use kaspa_mldsa::PaymentKey;
use ml_dsa::signature::rand_core::{TryCryptoRng, TryRng};
use ml_dsa::{EncodedVerifyingKey, MlDsa44, Seed, SigningKey, VerifyingKey};
use serde_json::{Value, json};

fn bytes(value: &Value) -> Vec<u8> {
    hex::decode(value.as_str().expect("hex vector field")).expect("valid vector hex")
}

fn expected<'a>(answers: &'a Value, group: &Value, case: &Value) -> &'a Value {
    answers["testGroups"].as_array().unwrap().iter().find(|g| g["tgId"] == group["tgId"]).unwrap()["tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tcId"] == case["tcId"])
        .unwrap()
}

struct FixedRandom {
    bytes: [u8; 32],
    consumed: bool,
}

impl TryRng for FixedRandom {
    type Error = std::io::Error;
    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        Err(std::io::Error::other("vector RNG only supports one 32-byte fill"))
    }
    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        Err(std::io::Error::other("vector RNG only supports one 32-byte fill"))
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
        if self.consumed || dest.len() != 32 {
            return Err(std::io::Error::other("vector RNG only supports one 32-byte fill"));
        }
        dest.copy_from_slice(&self.bytes);
        self.consumed = true;
        Ok(())
    }
}
impl TryCryptoRng for FixedRandom {}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("provide the NIST vector directory")?);
    let mut results = Vec::new();
    let mut counts = [0; 4]; // keygen, verify, deterministic sign, randomized sign
    for (mode, directory) in
        [("keyGen", "ML-DSA-keyGen-FIPS204"), ("sigVer", "ML-DSA-sigVer-FIPS204"), ("sigGen", "ML-DSA-sigGen-FIPS204-tr1")]
    {
        let prompt: Value = serde_json::from_slice(&std::fs::read(root.join(directory).join("prompt.json"))?)?;
        let answers: Value = serde_json::from_slice(&std::fs::read(root.join(directory).join("expectedResults.json"))?)?;
        assert_eq!(prompt["algorithm"], "ML-DSA");
        assert_eq!(prompt["mode"], mode);
        assert_eq!(prompt["revision"], if mode == "sigGen" { "FIPS204-tr1" } else { "FIPS204" });
        for group in prompt["testGroups"].as_array().unwrap() {
            if group["parameterSet"] != "ML-DSA-44"
                || (mode != "keyGen" && (group["signatureInterface"] != "external" || group["preHash"] != "pure"))
                || (mode == "sigGen" && group["keyFormat"] != "seed")
            {
                continue;
            }
            for case in group["tests"].as_array().unwrap() {
                let answer = expected(&answers, group, case);
                let matched = match mode {
                    "keyGen" => {
                        counts[0] += 1;
                        let key = PaymentKey::from_seed(&bytes(&case["seed"]))?;
                        key.public_key().as_bytes() == bytes(&answer["pk"])
                    }
                    "sigVer" => {
                        counts[1] += 1;
                        let pk = bytes(&case["pk"]);
                        let signature = bytes(&case["signature"]);
                        let actual = match (
                            EncodedVerifyingKey::<MlDsa44>::try_from(pk.as_slice()),
                            ml_dsa::Signature::<MlDsa44>::try_from(signature.as_slice()),
                        ) {
                            (Ok(pk), Ok(signature)) => VerifyingKey::decode(&pk).verify_with_context(
                                &bytes(&case["message"]),
                                &bytes(&case["context"]),
                                &signature,
                            ),
                            _ => false,
                        };
                        actual == answer["testPassed"].as_bool().unwrap()
                    }
                    "sigGen" => {
                        let seed = Seed::try_from(bytes(&case["seed"]).as_slice()).unwrap();
                        let key = SigningKey::<MlDsa44>::from_seed(&seed);
                        let message = bytes(&case["message"]);
                        let context = bytes(&case["context"]);
                        let signature = if group["deterministic"] == true {
                            counts[2] += 1;
                            key.expanded_key().sign_deterministic(&message, &context).unwrap()
                        } else {
                            counts[3] += 1;
                            let mut rng = FixedRandom { bytes: bytes(&case["rnd"]).try_into().unwrap(), consumed: false };
                            let signature = key.expanded_key().sign_randomized(&message, &context, &mut rng).unwrap();
                            assert!(rng.consumed);
                            signature
                        };
                        signature.encode().as_slice() == bytes(&answer["signature"])
                    }
                    _ => unreachable!(),
                };
                results.push(json!({"mode": mode, "tgId": group["tgId"], "tcId": case["tcId"], "matches_expected": matched}));
            }
        }
    }
    assert_eq!(counts, [25, 15, 15, 15]);
    let passed = results.iter().all(|r| r["matches_expected"] == true);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "scope": "ML-DSA-44 public seed keygen and external pure sign/verify APIs",
            "keygen_public_keys": counts[0],
            "external_pure_verification": counts[1],
            "external_pure_seed_sign_deterministic": counts[2],
            "external_pure_seed_sign_fixed_randomness": counts[3],
            "all_passed": passed,
            "cases": results,
        }))?
    );
    if !passed {
        std::process::exit(1);
    }
    Ok(())
}
