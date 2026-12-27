//! Actual owned-key signer and VM boundary. All seeds here are public test data.

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

#[path = "../../../testing/fixtures/pq_payment.rs"]
mod fixture;

use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    config::{genesis::PQ_DEVNET_CHAIN_ID, params::pq_devnet_params},
    constants::TRANSIENT_BYTE_TO_MASS_FACTOR,
    hashing::{sighash::SigHashReusedValuesUnsync, tx::hash},
    pq_payment::PqPaymentContext,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{ScriptPublicKey, SignableTransaction, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
};
use kaspa_hashes::Hash;
use kaspa_mldsa::{PaymentKey, payment_commitment};
use kaspa_txscript::{TxScriptEngine, caches::Cache, pay_to_pq_commitment};
use kaspa_wallet_core::{
    error::Error,
    tx::{KeydataSigner, MassCalculator, PqPaymentSigner, SignerT, mass::MAXIMUM_STANDARD_TRANSACTION_MASS},
};

fn key(index: usize) -> PaymentKey {
    PaymentKey::from_seed(&[index as u8 + 1; 32]).unwrap()
}

fn signer(inputs: usize) -> PqPaymentSigner {
    PqPaymentSigner::new(PQ_DEVNET_CHAIN_ID, (0..inputs).map(key).collect()).unwrap()
}

fn destination(index: usize) -> ScriptPublicKey {
    pay_to_pq_commitment(&payment_commitment(key(index).public_key().as_bytes()).unwrap())
}

fn draft(inputs: usize, outputs: usize) -> SignableTransaction {
    let value = (inputs as u64 * 100_000_000).saturating_sub(100_000) / outputs.max(1) as u64;
    SignableTransaction::with_entries(
        Transaction::new(
            0,
            (0..inputs)
                .map(|index| {
                    TransactionInput::new(
                        TransactionOutpoint::new(Hash::from_bytes([index as u8 + 0xa0; 32]), index as u32 + 1),
                        vec![],
                        u64::MAX,
                        1,
                    )
                })
                .collect(),
            (0..outputs).map(|index| TransactionOutput::new(value, destination(if index == 0 { 5 } else { 0 }))).collect(),
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        ),
        (0..inputs).map(|index| UtxoEntry::new(100_000_000, destination(index), 0, false)).collect(),
    )
}

fn verify(transaction: &SignableTransaction, chain: [u8; 32]) -> bool {
    verify_in(transaction, PqPaymentContext::legacy_44(chain))
}

fn verify_in(transaction: &SignableTransaction, context: PqPaymentContext) -> bool {
    let populated = transaction.as_verifiable();
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(0);
    transaction.tx.inputs.iter().enumerate().all(|(index, input)| {
        TxScriptEngine::from_transaction_input(&populated, input, index, transaction.entries[index].as_ref().unwrap(), &reused, &cache)
            .with_pq_payment_context(Some(context))
            .execute()
            .is_ok()
    })
}

#[test]
fn pq_signer_uses_owned_prevouts_and_verifies_all_supported_shapes() {
    let calculator = MassCalculator::new(&pq_devnet_params());
    for (inputs, outputs) in [(1, 1), (1, 2), (2, 2), (6, 1), (6, 2)] {
        let mut unsigned = draft(inputs, outputs);
        unsigned.calculated_fee = Some(1);
        unsigned.tx.set_mass(999);
        let signed = signer(inputs).try_sign(unsigned, &[]).unwrap();
        assert!(verify(&signed, PQ_DEVNET_CHAIN_ID));
        assert_eq!(signed.calculated_fee, Some(100_000));
        let assessment = calculator.assess_pq_transaction(&signed.as_verifiable()).unwrap();
        assert_eq!(signed.tx.mass(), assessment.contextual_masses.storage_mass);
        assert_eq!(signed.calculated_non_contextual_masses, Some(assessment.non_contextual_masses));
        assert_eq!(assessment.estimated_serialized_size, 94 + 3791 * inputs as u64 + 50 * outputs as u64);
    }
}

#[test]
fn pq_payload_is_signed_and_metered_without_changing_spending_authority() {
    let params = pq_devnet_params();
    let calculator = MassCalculator::new(&params);
    for (inputs, outputs) in [(1, 1), (6, 2)] {
        let signer = signer(inputs);
        let empty = signer.try_sign(draft(inputs, outputs), &[]).unwrap();
        let empty_assessment = calculator.assess_pq_transaction(&empty.as_verifiable()).unwrap();
        let mut unsigned = draft(inputs, outputs);
        unsigned.tx.payload = (0..=255).collect();
        let signed = signer.try_sign(unsigned, &[]).unwrap();
        let assessment = calculator.assess_pq_transaction(&signed.as_verifiable()).unwrap();
        assert!(verify(&signed, PQ_DEVNET_CHAIN_ID));
        assert_eq!(signed.tx.payload, (0..=255).collect::<Vec<u8>>());
        assert_ne!(signed.id(), empty.id());
        assert_eq!(assessment.estimated_serialized_size, empty_assessment.estimated_serialized_size + 256);
        assert_eq!(
            assessment.non_contextual_masses.compute_mass,
            empty_assessment.non_contextual_masses.compute_mass + 256 * params.mass_per_tx_byte
        );
        assert_eq!(
            assessment.non_contextual_masses.transient_mass,
            empty_assessment.non_contextual_masses.transient_mass + 256 * TRANSIENT_BYTE_TO_MASS_FACTOR
        );
        assert_eq!(assessment.contextual_masses, empty_assessment.contextual_masses);
        assert!(assessment.minimum_relay_fee > empty_assessment.minimum_relay_fee);
        for mutate in [
            |payload: &mut Vec<u8>| payload[0] ^= 1,
            |payload: &mut Vec<u8>| payload.push(0),
            |payload: &mut Vec<u8>| {
                payload.pop();
            },
            |payload: &mut Vec<u8>| payload.clear(),
        ] {
            let mut changed = signed.clone();
            mutate(&mut changed.tx.payload);
            changed.tx.finalize();
            assert!(!verify(&changed, PQ_DEVNET_CHAIN_ID));
        }
        assert!(verify(&signed, PQ_DEVNET_CHAIN_ID));
    }
}

#[test]
fn known_profile_signatures_and_address_hints_stay_in_their_own_domain() {
    use kaspa_consensus_core::config::params::PqProfile;
    for (profile, other) in [(PqProfile::Testnet2, PqProfile::Devnet1), (PqProfile::Devnet1, PqProfile::Testnet2)] {
        let chain = profile.params().pq_chain_id.unwrap();
        let suite = profile.payment_suite();
        let key = PaymentKey::from_seed_for_suite(suite, &[7; 32]).unwrap();
        let commitment = kaspa_mldsa::payment_commitment_for_suite(suite, key.public_key().as_bytes()).unwrap();
        let signer = PqPaymentSigner::new(chain, vec![key]).unwrap();
        let own = Address::new(profile.prefix(), Version::PubKeyMLDSAHash, &commitment);
        let draft = || {
            let mut unsigned = draft(1, 2);
            unsigned.entries[0] = Some(UtxoEntry::new(100_000_000, pay_to_pq_commitment(&commitment), 0, false));
            unsigned
        };
        let signed = signer.try_sign(draft(), &[own]).unwrap();
        assert!(verify_in(&signed, PqPaymentContext::from_profile(profile)));
        for foreign in PqProfile::ALL.into_iter().filter(|foreign| *foreign != profile) {
            assert!(!verify_in(&signed, PqPaymentContext::from_profile(foreign)));
        }
        let foreign_hint = Address::new(other.prefix(), Version::PubKeyMLDSAHash, &commitment);
        assert!(signer.try_sign(draft(), &[foreign_hint]).is_err());
        let assessment = MassCalculator::new(&profile.params()).assess_pq_transaction(&signed.as_verifiable()).unwrap();
        assert_eq!(signed.tx.mass(), assessment.contextual_masses.storage_mass);
    }
}

/// PQ root wallet plan A2.4: a root-derived child is an ordinary payment key of its profile. The commitments are the
/// fixture's implementation values (testing/fixtures/pq_root_wallet_v1.json); the child seeds there are independent.
#[test]
fn root_derived_children_are_ordinary_keys_of_their_profile() {
    use kaspa_consensus_core::config::params::PqProfile;
    use kaspa_wallet_core::wallet::payments::pq_root_context;
    use kaspa_wallet_keys::pq_payment_derivation::PqRoot;
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../testing/fixtures/pq_root_wallet_v1.json")).unwrap();
    let hex = |v: &serde_json::Value| {
        let s = v.as_str().unwrap();
        let mut out = vec![0u8; s.len() / 2];
        faster_hex::hex_decode(s.as_bytes(), &mut out).unwrap();
        out
    };
    let entries = fixture["implementation_commitments"].as_array().unwrap();
    for entry in entries {
        let (profile, other) = match entry["chain"].as_str().unwrap() {
            "pq-devnet-1" => (PqProfile::Devnet1, PqProfile::Testnet2),
            // These vectors belong to the retired ML-DSA-44 instance; wallet/keys checks them.
            "pq-testnet-2" => {
                assert!(pq_root_context(PqProfile::Testnet2).is_err());
                continue;
            }
            name => panic!("unknown chain {name}"),
        };
        let root = PqRoot::from_entropy(&hex(&entry["entropy"])).unwrap();
        let slot = entry["slot"].as_u64().unwrap() as u32;
        let child = root.session(pq_root_context(profile).unwrap()).unwrap().child_key(slot).unwrap();
        let commitment = payment_commitment(child.public_key().as_bytes()).unwrap();
        assert_eq!(commitment.to_vec(), hex(&entry["commitment"]));
        let chain = profile.params().pq_chain_id.unwrap();
        let own = Address::new(profile.prefix(), Version::PubKeyMLDSAHash, &commitment);
        let mut unsigned = draft(1, 2);
        unsigned.entries[0] = Some(UtxoEntry::new(100_000_000, pay_to_pq_commitment(&commitment), 0, false));
        let signed = PqPaymentSigner::new(chain, vec![child]).unwrap().try_sign(unsigned, &[own]).unwrap();
        assert!(verify(&signed, chain));
        assert!(!verify(&signed, other.params().pq_chain_id.unwrap()));
    }
    assert_eq!(entries.len(), 12);
}

#[test]
fn pq_payload_respects_existing_mass_and_fee_boundaries() {
    let calculator = MassCalculator::new(&pq_devnet_params());
    for (inputs, outputs) in [(1, 1), (6, 2)] {
        let signer = signer(inputs);
        let empty = signer.try_sign(draft(inputs, outputs), &[]).unwrap();
        let baseline = calculator.assess_pq_transaction(&empty.as_verifiable()).unwrap();
        let maximum_payload = ((MAXIMUM_STANDARD_TRANSACTION_MASS - baseline.non_contextual_masses.transient_mass)
            / TRANSIENT_BYTE_TO_MASS_FACTOR) as usize;
        let mut boundary = draft(inputs, outputs);
        boundary.tx.payload = vec![0xab; maximum_payload];
        let signed = signer.try_sign(boundary.clone(), &[]).unwrap();
        let assessment = calculator.assess_pq_transaction(&signed.as_verifiable()).unwrap();
        assert_eq!(assessment.non_contextual_masses.transient_mass, MAXIMUM_STANDARD_TRANSACTION_MASS);
        assert!(verify(&signed, PQ_DEVNET_CHAIN_ID));
        boundary.tx.payload.push(0);
        assert!(matches!(signer.try_sign(boundary, &[]), Err(Error::GeneratorTransactionIsTooHeavy)));
    }

    let signer = signer(1);
    let empty = signer.try_sign(draft(1, 1), &[]).unwrap();
    let baseline = calculator.assess_pq_transaction(&empty.as_verifiable()).unwrap();
    let mut underpriced = draft(1, 1);
    underpriced.tx.outputs[0].value = 100_000_000 - baseline.minimum_relay_fee;
    underpriced.tx.payload = vec![1; 256];
    assert!(matches!(signer.try_sign(underpriced, &[]), Err(Error::Custom(message)) if message.contains("minimum relay fee")));
}

#[test]
fn pq_signer_rejects_missing_wrong_or_duplicate_keys_and_incomplete_context() {
    assert!(PqPaymentSigner::new([0; 32], vec![key(0)]).is_err());
    assert!(PqPaymentSigner::new([0x42; 32], vec![key(0)]).is_err());
    assert!(PqPaymentSigner::new(PQ_DEVNET_CHAIN_ID, vec![key(0), key(0)]).is_err());
    for keys in [vec![], vec![key(3)]] {
        let missing = PqPaymentSigner::new(PQ_DEVNET_CHAIN_ID, keys).unwrap();
        let claimed = Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, destination(0).script()).unwrap();
        assert!(missing.try_sign(draft(1, 1), &[claimed]).is_err());
    }
    let signer = signer(2);
    let mut missing = draft(2, 2);
    missing.entries[1] = None;
    assert!(signer.try_sign(missing, &[]).is_err());
    missing = draft(2, 2);
    missing.entries.pop();
    assert!(signer.try_sign(missing, &[]).is_err());
    missing = draft(2, 2);
    missing.entries.push(missing.entries[0].clone());
    assert!(signer.try_sign(missing, &[]).is_err());
    let wrong_network = Address::new(Prefix::Mainnet, Version::PubKey, &[7; 32]);
    assert!(signer.try_sign(draft(2, 2), &[wrong_network]).is_err());
    assert!(signer.try_sign_partial(draft(2, 2), &[], false).is_err());
    assert!(KeydataSigner::new(vec![]).try_sign_partial(draft(1, 1), &[], false).is_err());
}

#[test]
fn pq_signer_never_returns_unsupported_or_unpayable_shapes() {
    let signer = signer(7);
    for (inputs, outputs) in [(0, 1), (7, 1), (1, 0), (1, 3)] {
        assert!(signer.try_sign(draft(inputs, outputs), &[]).is_err());
    }
    let mut malformed = draft(2, 2);
    malformed.tx.inputs[1].previous_outpoint = malformed.tx.inputs[0].previous_outpoint;
    assert!(signer.try_sign(malformed, &[]).is_err());
    malformed = draft(1, 1);
    malformed.entries[0].as_mut().unwrap().amount = 0;
    assert!(signer.try_sign(malformed, &[]).is_err());
    for value in [0, 11_522, 100_000_000, u64::MAX] {
        malformed = draft(1, 1);
        malformed.tx.outputs[0].value = value;
        assert!(signer.try_sign(malformed, &[]).is_err());
    }
    for version in [0, 16, 17, u16::MAX] {
        malformed = draft(1, 1);
        malformed.tx.outputs[0].script_public_key = ScriptPublicKey::new(version, vec![0; 32].into());
        assert!(signer.try_sign(malformed, &[]).is_err());
        malformed = draft(1, 1);
        malformed.entries[0].as_mut().unwrap().script_public_key = ScriptPublicKey::new(version, vec![0; 32].into());
        assert!(signer.try_sign(malformed, &[]).is_err());
    }
}

#[test]
fn pq_signed_fields_and_current_prevouts_invalidate_verification_on_mutation() {
    let signed = signer(2).try_sign(draft(2, 2), &[]).unwrap();
    let mut wrong_chain = PQ_DEVNET_CHAIN_ID;
    wrong_chain[0] ^= 1;
    assert!(!verify(&signed, wrong_chain));
    let mut mutated = signed.clone();
    mutated.tx.outputs[1].value -= 1;
    assert!(!verify(&mutated, PQ_DEVNET_CHAIN_ID));
    mutated = signed.clone();
    mutated.tx.inputs[1].previous_outpoint.index += 1;
    assert!(!verify(&mutated, PQ_DEVNET_CHAIN_ID));
    mutated = signed.clone();
    mutated.entries[1].as_mut().unwrap().amount += 1;
    assert!(!verify(&mutated, PQ_DEVNET_CHAIN_ID));
    mutated = signed.clone();
    mutated.entries[1].as_mut().unwrap().script_public_key = destination(4);
    assert!(!verify(&mutated, PQ_DEVNET_CHAIN_ID));
    mutated = signed.clone();
    mutated.tx.inputs[1].sequence -= 1;
    assert!(!verify(&mutated, PQ_DEVNET_CHAIN_ID));
    mutated = signed.clone();
    mutated.tx.lock_time += 1;
    assert!(!verify(&mutated, PQ_DEVNET_CHAIN_ID));
    assert!(verify(&signed, PQ_DEVNET_CHAIN_ID));
}

#[test]
fn pq_txid_full_hash_and_resource_commitment_have_distinct_lifetimes() {
    let signer = signer(1);
    let original = draft(1, 2);
    let first = signer.try_sign(original.clone(), &[]).unwrap();
    let second = signer.try_sign(original.clone(), &[]).unwrap();
    assert_eq!(first.id(), second.id());
    assert_eq!(first.id(), original.id());
    assert_ne!(hash(&first.tx), hash(&second.tx));
    assert!(verify(&first, PQ_DEVNET_CHAIN_ID) && verify(&second, PQ_DEVNET_CHAIN_ID));
    let mut witness_changed = first.clone();
    witness_changed.tx.inputs[0].signature_script[3] ^= 1;
    witness_changed.tx.finalize();
    assert_eq!(first.id(), witness_changed.id());
    assert_ne!(hash(&first.tx), hash(&witness_changed.tx));
    assert!(!verify(&witness_changed, PQ_DEVNET_CHAIN_ID));
    let mass_changed = first.clone();
    mass_changed.tx.set_mass(first.tx.mass() + 1);
    assert_eq!(first.id(), mass_changed.id());
    assert_ne!(hash(&first.tx), hash(&mass_changed.tx));
    assert!(verify(&mass_changed, PQ_DEVNET_CHAIN_ID));
    let mut new_intent = original;
    new_intent.tx.outputs[0].value -= 1;
    assert_eq!(new_intent.id(), first.id());
    let changed = signer.try_sign(new_intent, &[]).unwrap();
    assert_ne!(changed.id(), first.id());
    assert!(verify(&changed, PQ_DEVNET_CHAIN_ID));
}

#[test]
fn candidate_corpus_and_new_signatures_agree_on_authorization_and_relay() {
    use kaspa_consensus_core::{config::params::PqProfile, pq_payment::PqPaymentContext};
    use kaspa_mldsa::payment_commitment_for_suite;
    let corpus = fixture::corpus_87();
    let profile = PqProfile::Testnet3;
    let context = PqPaymentContext::from_profile(profile);
    let calculator = MassCalculator::new(&profile.params());
    assert_eq!(profile.chain_id().as_slice(), fixture::bytes(&corpus["chain_id_hex"]));
    let keys = corpus["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| {
            let key = PaymentKey::from_seed_for_suite(context.suite(), &fixture::bytes(&record["test_only_seed_hex"])).unwrap();
            let commitment = payment_commitment_for_suite(context.suite(), key.public_key().as_bytes()).unwrap();
            assert_eq!(commitment.as_slice(), fixture::bytes(&record["commitment_hex"]));
            let address = Address::new(profile.prefix(), Version::PubKeyMLDSAHash, &commitment);
            assert_eq!(address.to_string(), record["address"].as_str().unwrap());
            key
        })
        .collect::<Vec<_>>();
    assert!(PqPaymentSigner::new(profile.chain_id(), vec![key(0)]).is_err());
    let signer = PqPaymentSigner::new(profile.chain_id(), keys).unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let signed = fixture::transaction(case);
        let expected = &case["expected"];
        assert_eq!(hash(&signed.tx).to_string(), expected["full_hash_hex"].as_str().unwrap());
        let populated = signed.as_verifiable();
        let reused = SigHashReusedValuesUnsync::new();
        let cache = Cache::new(0);
        for (index, input) in signed.tx.inputs.iter().enumerate() {
            assert_eq!(input.signature_script.len(), 7226);
            let entry = signed.entries[index].as_ref().unwrap();
            TxScriptEngine::from_transaction_input(&populated, input, index, entry, &reused, &cache)
                .with_pq_payment_context(Some(context))
                .execute()
                .unwrap();
        }
        assert!(!verify(&signed, profile.chain_id()), "the legacy 44 wrapper cannot authorize an 87 payment");
        let mut unsigned = signed.clone();
        for input in &mut unsigned.tx.inputs {
            input.signature_script.clear();
        }
        let rebuilt = signer.try_sign(unsigned, &[]);
        let assessment = calculator.assess_pq_transaction(&populated);
        match expected["standard_relay"].as_str().unwrap() {
            "accept" => {
                let rebuilt = rebuilt.unwrap();
                assert_eq!(rebuilt.id(), signed.id());
                assert_ne!(hash(&rebuilt.tx), hash(&signed.tx), "hedged signatures");
                assert_eq!(rebuilt.tx.mass(), signed.tx.mass());
                let assessment = assessment.unwrap();
                assert_eq!(assessment.estimated_serialized_size, fixture::number(&expected["estimated_serialized_size"]));
                assert_eq!(assessment.minimum_relay_fee, fixture::number(&expected["minimum_relay_fee"]));
            }
            "transient" | "storage" => {
                assert!(matches!(assessment, Err(Error::GeneratorTransactionIsTooHeavy)));
                assert!(matches!(rebuilt, Err(Error::GeneratorTransactionIsTooHeavy)));
            }
            "dust" | "fee" => {
                assert!(matches!(assessment, Err(Error::Custom(_))));
                assert!(matches!(rebuilt, Err(Error::Custom(_))));
            }
            unknown => panic!("unknown policy result {unknown}"),
        }
    }
}

#[test]
fn common_corpus_agrees_with_wallet_message_codec_vm_ids_and_resources() {
    use kaspa_consensus_core::hashing::sighash::pq_payment_signing_message;
    use kaspa_txscript::{extract_pq_commitment, pay_to_address_script};
    use sha2::{Digest, Sha256};
    let corpus = fixture::corpus();
    let chain: [u8; 32] = fixture::bytes(&corpus["chain_id_hex"]).try_into().unwrap();
    assert_eq!(chain, PQ_DEVNET_CHAIN_ID);
    for key in corpus["keys"].as_array().unwrap() {
        let address = Address::try_from(key["address"].as_str().unwrap()).unwrap();
        assert_eq!(address.prefix, Prefix::PqDevnet);
        assert_eq!(pay_to_address_script(&address).unwrap(), fixture::script(key));
    }
    let calculator = MassCalculator::new(&pq_devnet_params());
    for case in corpus["cases"].as_array().unwrap() {
        let signed = fixture::transaction(case);
        assert!(verify(&signed, chain), "{}", case["name"]);
        let expected = &case["expected"];
        assert_eq!(signed.id().to_string(), expected["transaction_id_hex"].as_str().unwrap());
        assert_eq!(hash(&signed.tx).to_string(), expected["full_hash_hex"].as_str().unwrap());
        let assessment = calculator.assess_pq_transaction(&signed.as_verifiable()).unwrap();
        assert_eq!(assessment.estimated_serialized_size, fixture::number(&expected["estimated_serialized_size"]));
        assert_eq!(assessment.non_contextual_masses.compute_mass, fixture::number(&expected["compute_mass"]));
        assert_eq!(assessment.non_contextual_masses.transient_mass, fixture::number(&expected["transient_mass"]));
        assert_eq!(assessment.contextual_masses.storage_mass, fixture::number(&expected["storage_mass"]));
        assert_eq!(assessment.fee, fixture::number(&expected["fee"]));
        assert_eq!(assessment.minimum_relay_fee, fixture::number(&expected["minimum_relay_fee"]));
        for record in case["signing"].as_array().unwrap() {
            let index = record["input_index"].as_u64().unwrap() as usize;
            let message = pq_payment_signing_message(&signed.as_verifiable(), index, chain).unwrap();
            assert_eq!(message, fixture::bytes(&record["message_hex"]));
            assert_eq!(format!("{:x}", Sha256::digest(&message)), record["message_sha256"].as_str().unwrap());
            assert_eq!(
                format!("{:x}", Sha256::digest(&signed.tx.inputs[index].signature_script)),
                record["witness_sha256"].as_str().unwrap()
            );
        }
        for chain in corpus["reject"]["chain_ids_hex"].as_array().unwrap() {
            assert!(!verify(&signed, fixture::bytes(chain).try_into().unwrap()));
        }
    }
    for address in corpus["reject"]["addresses"].as_array().unwrap() {
        assert!(Address::try_from(address["text"].as_str().unwrap()).is_err());
    }
    for output in corpus["reject"]["outputs"].as_array().unwrap() {
        assert!(extract_pq_commitment(&fixture::script(output)).is_err());
    }
    for mode in corpus["reject"]["sighash_modes"].as_array().unwrap() {
        let mut unsupported = fixture::transaction(&corpus["cases"][0]);
        unsupported.tx.inputs[0].signature_script[2423] = mode.as_u64().unwrap() as u8;
        assert!(!verify(&unsupported, chain));
    }
}
