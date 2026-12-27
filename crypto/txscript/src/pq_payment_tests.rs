//! Disposable keys through the actual payment signer and VM. No mock verifier.

use super::*;
use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    hashing::sighash::pq_payment_signing_message,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{Transaction, TransactionInput, TransactionOutpoint, TransactionOutput},
};
use kaspa_hashes::Hash;
use kaspa_mldsa::{PaymentKey, payment_commitment};

const TEST_CHAIN: [u8; 32] = [0x42; 32];

fn signed_payment(inputs: usize) -> (Transaction, Vec<UtxoEntry>) {
    // These publicly reproducible seeds are only disposable test material.
    let keys: Vec<_> = (0..inputs).map(|i| PaymentKey::from_seed(&[10 + i as u8; 32]).unwrap()).collect();
    let entries: Vec<_> = keys
        .iter()
        .map(|key| {
            UtxoEntry::new(1_000_000, pay_to_pq_commitment(&payment_commitment(key.public_key().as_bytes()).unwrap()), 0, false)
        })
        .collect();
    let mut tx = Transaction::new(
        0,
        (0..inputs)
            .map(|i| TransactionInput::new(TransactionOutpoint::new(Hash::from_bytes([i as u8 + 1; 32]), 0), vec![], u64::MAX, 1))
            .collect(),
        vec![TransactionOutput::new(inputs as u64 * 1_000_000 - 100_000, entries[0].script_public_key.clone())],
        0,
        SUBNETWORK_ID_NATIVE,
        0,
        vec![],
    );
    for (index, key) in keys.iter().enumerate() {
        let message = pq_payment_signing_message(&PopulatedTransaction::new(&tx, entries.clone()), index, TEST_CHAIN).unwrap();
        tx.inputs[index].signature_script =
            pq_signature_script(key.sign(&message).unwrap().as_bytes(), key.public_key().as_bytes()).unwrap();
    }
    tx.finalize();
    (tx, entries)
}

fn verify(tx: &Transaction, entries: &[UtxoEntry], chain_id: [u8; 32]) -> Result<(), TxScriptError> {
    let populated = PopulatedTransaction::new(tx, entries.to_vec());
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(0);
    for (index, input) in tx.inputs.iter().enumerate() {
        TxScriptEngine::from_transaction_input(&populated, input, index, &entries[index], &reused, &cache)
            .with_pq_chain_id(Some(chain_id))
            .execute()?;
    }
    Ok(())
}

#[test]
fn compact_payment_uses_shared_codec_and_actual_multi_input_vm() {
    for count in [1, 2, 6] {
        let (tx, entries) = signed_payment(count);
        verify(&tx, &entries, TEST_CHAIN).unwrap();
        for entry in entries {
            assert_eq!(entry.script_public_key.version(), PQ_SCRIPT_VERSION);
            assert_eq!(entry.script_public_key.script().len(), PQ_OUTPUT_SIZE);
            assert_eq!(ScriptClass::from_script(&entry.script_public_key), ScriptClass::PubKeyMLDSAHash);
            for prefix in [Prefix::PqDevnet, Prefix::PqTestnet] {
                let address = extract_script_pub_key_address(&entry.script_public_key, prefix).unwrap();
                assert_eq!(address.version, Version::PubKeyMLDSAHash);
                assert_eq!(address.prefix, prefix);
                let decoded = Address::try_from(address.to_string().as_str()).unwrap();
                assert_eq!(pay_to_address_script(&decoded).unwrap(), entry.script_public_key);
            }
        }
        for input in tx.inputs {
            assert_eq!(input.signature_script.len(), PQ_SIGNATURE_SCRIPT_SIZE);
            let (sig, pk) = parse_pq_signature_script(&input.signature_script).unwrap();
            assert_eq!((sig.len(), pk.len()), (2420, 1312));
        }
    }
}

#[test]
fn compact_vm_rejects_wrong_chain_ownership_and_changed_confirmed_fields() {
    let (tx, entries) = signed_payment(2);
    assert!(verify(&tx, &entries, [0x43; 32]).is_err());
    let mut changed = tx.clone();
    changed.outputs[0].value -= 1;
    assert!(verify(&changed, &entries, TEST_CHAIN).is_err());
    let mut changed_entries = entries.clone();
    changed_entries[1].amount += 1;
    assert!(verify(&tx, &changed_entries, TEST_CHAIN).is_err());
    changed_entries = entries.clone();
    changed_entries[0].script_public_key = pay_to_pq_commitment(&[0x81; 32]);
    assert!(verify(&tx, &changed_entries, TEST_CHAIN).is_err());
    changed = tx.clone();
    changed.inputs[0].signature_script[3] ^= 1;
    assert!(verify(&changed, &entries, TEST_CHAIN).is_err());
    changed = tx.clone();
    changed.inputs.swap(0, 1);
    let mut swapped = entries.clone();
    swapped.swap(0, 1);
    assert!(verify(&changed, &swapped, TEST_CHAIN).is_err());
    // Original bytes continue to verify; no stale subhash/cache crossed drafts.
    verify(&tx, &entries, TEST_CHAIN).unwrap();
}

#[test]
fn compact_vm_rejects_noncanonical_witness_and_inherited_modes() {
    let (tx, entries) = signed_payment(1);
    for mode in [0, 2, 4, 0x81, 0x82, 0x84] {
        let mut changed = tx.clone();
        changed.inputs[0].signature_script[2423] = mode;
        assert!(verify(&changed, &entries, TEST_CHAIN).is_err());
    }
    let mut changed = tx.clone();
    changed.inputs[0].signature_script.push(0);
    assert!(verify(&changed, &entries, TEST_CHAIN).is_err());
    changed = tx.clone();
    changed.inputs[0].signature_script[0] = codes::OpPushData4;
    assert!(verify(&changed, &entries, TEST_CHAIN).is_err());
    changed = tx.clone();
    changed.inputs[0].signature_script.truncate(2420);
    assert!(verify(&changed, &entries, TEST_CHAIN).is_err());
    for count in [0, 2] {
        changed = tx.clone();
        changed.inputs[0].sig_op_count = count;
        assert!(verify(&changed, &entries, TEST_CHAIN).is_err());
    }
}

#[test]
fn strict_vm_rejects_unknown_and_legacy_versions_before_forward_success() {
    let (tx, entries) = signed_payment(1);
    for (version, bytes) in [(0, vec![codes::OpTrue]), (16, vec![0; 66]), (17, vec![codes::OpTrue]), (65535, vec![]), (1, vec![0; 31])]
    {
        let mut changed = entries.clone();
        changed[0].script_public_key = ScriptPublicKey::new(version, bytes.into());
        assert!(verify(&tx, &changed, TEST_CHAIN).is_err());
    }
}

#[test]
fn compact_class_borsh_and_constructor_contract() {
    for (class, byte) in [
        (ScriptClass::NonStandard, 0),
        (ScriptClass::PubKey, 1),
        (ScriptClass::PubKeyECDSA, 2),
        (ScriptClass::PubKeyMLDSA, 3),
        (ScriptClass::ScriptHash, 4),
        (ScriptClass::Stealth, 5),
        (ScriptClass::PubKeyMLDSAHash, 6),
    ] {
        assert_eq!(borsh::to_vec(&class).unwrap(), [byte]);
        assert_eq!(class.to_string().parse::<ScriptClass>().unwrap(), class);
    }
    let malformed = Address { prefix: Prefix::PqDevnet, version: Version::PubKeyMLDSAHash, payload: [0u8; 31].as_slice().into() };
    assert!(pay_to_address_script(&malformed).is_err());
    assert!(extract_script_pub_key_address(&pay_to_pq_commitment(&[7; 32]), Prefix::Mainnet).is_err());
    assert!(extract_script_pub_key_address(&ScriptPublicKey::new(0, vec![codes::OpTrue].into()), Prefix::PqDevnet).is_err());
}

#[test]
fn pq_witness_framing_requires_the_profile_and_both_canonical_pushes() {
    use kaspa_addresses::PaymentSuite::{Mldsa44, Mldsa87};
    for (suite, sig_len, key_len, first, second) in
        [(Mldsa44, 2420, 1312, [0x4d, 0x75, 0x09], [0x4d, 0x20, 0x05]), (Mldsa87, 4627, 2592, [0x4d, 0x14, 0x12], [0x4d, 0x20, 0x0a])]
    {
        let sig = vec![0xa7; sig_len];
        let key = vec![0x8d; key_len];
        let witness = pq_signature_script_for_suite(suite, &sig, &key).unwrap();
        let expected = [first.as_slice(), &sig, &[1], &second, &key].concat();
        assert_eq!(witness, expected);
        let (borrowed_sig, borrowed_key) = parse_pq_signature_script_for_suite(suite, &witness).unwrap();
        assert_eq!(borrowed_sig, &sig);
        assert_eq!(borrowed_key, &key);
        let other = if suite == Mldsa44 { Mldsa87 } else { Mldsa44 };
        assert!(parse_pq_signature_script_for_suite(other, &witness).is_err());
        assert!(pq_signature_script_for_suite(suite, &vec![0; other.signature_len()], &key).is_err());
        assert!(pq_signature_script_for_suite(suite, &sig, &vec![0; other.public_key_len()]).is_err());
        let mode = sig_len + 3;
        for at in [0, 1, 2, mode, mode + 1, mode + 2, mode + 3] {
            let mut damaged = witness.clone();
            damaged[at] ^= 1;
            assert!(parse_pq_signature_script_for_suite(suite, &damaged).is_err());
        }
        for len in 0..witness.len() {
            assert!(parse_pq_signature_script_for_suite(suite, &witness[..len]).is_err());
        }
        let mut oversized = witness;
        oversized.push(0);
        assert!(parse_pq_signature_script_for_suite(suite, &oversized).is_err());
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn pq_testnet3_direct_vm_binds_the_full_message_and_selected_input() {
    use kaspa_consensus_core::{
        config::params::PqProfile,
        hashing::{sighash::pq_payment_signing_message_with_context, tx::hash},
    };
    use kaspa_mldsa::payment_commitment_for_suite;
    let context = PqPaymentContext::from_profile(PqProfile::Testnet3);
    let suite = context.suite();
    let key = PaymentKey::from_seed_for_suite(suite, &[0x2a; 32]).unwrap();
    let pk = key.public_key().as_bytes();
    let script = pay_to_pq_commitment(&payment_commitment_for_suite(suite, pk).unwrap());
    // Same key on each input isolates selector binding from ownership checks.
    let entries = vec![UtxoEntry::new(10_000_000, script.clone(), 8, false); 3];
    let mut tx = Transaction::new(
        0,
        (0..3).map(|i| TransactionInput::new(TransactionOutpoint::new(Hash::from_bytes([2; 32]), i), vec![], 7, 1)).collect(),
        vec![TransactionOutput::new(10_000_000, script.clone()), TransactionOutput::new(19_000_000, script)],
        5,
        SUBNETWORK_ID_NATIVE,
        0,
        vec![0, 0xff, 0x80, 1],
    );
    let sign = |message: &[u8]| pq_signature_script_for_suite(suite, key.sign(message).unwrap().as_bytes(), pk).unwrap();
    let message = |tx: &Transaction, index| {
        pq_payment_signing_message_with_context(&PopulatedTransaction::new(tx, entries.clone()), index, context).unwrap()
    };
    for i in 0..tx.inputs.len() {
        tx.inputs[i].signature_script = sign(&message(&tx, i));
    }
    tx.finalize();
    let cache = Cache::new(16);
    let reused = SigHashReusedValuesUnsync::new();
    let execute = |tx: &Transaction, entries: &[UtxoEntry], index: usize, context| {
        let populated = PopulatedTransaction::new(tx, entries.to_vec());
        let mut vm = TxScriptEngine::from_transaction_input(&populated, &tx.inputs[index], index, &entries[index], &reused, &cache)
            .with_pq_payment_context(Some(context));
        let result = vm.execute();
        (result, vm.used_sig_ops())
    };
    for i in 0..tx.inputs.len() {
        assert_eq!(execute(&tx, &entries, i, context), (Ok(()), 1));
        for j in 0..entries.len() {
            let mut different = entries.clone();
            different[j].amount += 1;
            assert_eq!(execute(&tx, &different, i, context), (Err(TxScriptError::EvalFalse), 1));
            different = entries.clone();
            different[j].script_public_key = pay_to_pq_commitment(&[6; 32]);
            if j == i {
                assert!(matches!(execute(&tx, &different, i, context), (Err(TxScriptError::PqPayment(_)), 0)));
            } else {
                assert_eq!(execute(&tx, &different, i, context), (Err(TxScriptError::EvalFalse), 1));
            }
        }
    }
    for mutate in [
        |tx: &mut Transaction| tx.inputs[1].previous_outpoint.transaction_id = Hash::from_bytes([3; 32]),
        |tx: &mut Transaction| tx.inputs[1].previous_outpoint.index += 5,
        |tx: &mut Transaction| tx.inputs[1].sequence += 1,
        |tx: &mut Transaction| tx.inputs[0].signature_script = tx.inputs[1].signature_script.clone(),
        |tx: &mut Transaction| tx.inputs.swap(1, 2),
        |tx: &mut Transaction| tx.outputs.swap(0, 1),
        |tx: &mut Transaction| tx.outputs[1].value -= 1,
        |tx: &mut Transaction| tx.outputs[1].script_public_key = pay_to_pq_commitment(&[4; 32]),
        |tx: &mut Transaction| tx.lock_time += 1,
        |tx: &mut Transaction| tx.payload[0] ^= 1,
        |tx: &mut Transaction| tx.payload.push(0),
    ] {
        let mut changed = tx.clone();
        mutate(&mut changed);
        changed.finalize();
        assert_eq!(execute(&changed, &entries, 0, context), (Err(TxScriptError::EvalFalse), 1));
    }
    let old = PqPaymentContext::from_profile(PqProfile::Devnet1);
    assert!(matches!(execute(&tx, &entries, 0, old), (Err(TxScriptError::PqPayment(_)), 0)));
    // The same suite on another chain parses and fails the signature check.
    let same_suite = PqPaymentContext::from_profile(PqProfile::Testnet2);
    assert_eq!(execute(&tx, &entries, 0, same_suite), (Err(TxScriptError::EvalFalse), 1));
    let mut changed = tx.clone();
    for at in [27, 59, 60, 61] {
        let mut wrong_domain = message(&tx, 0);
        wrong_domain[at] ^= 1;
        changed.inputs[0].signature_script = sign(&wrong_domain);
        assert_eq!(execute(&changed, &entries, 0, context), (Err(TxScriptError::EvalFalse), 1));
    }
    changed.inputs[0].signature_script = sign(&message(&tx, 0));
    changed.finalize();
    assert_eq!(changed.id(), tx.id());
    assert_ne!(hash(&changed), hash(&tx));
    assert_eq!(execute(&changed, &entries, 0, context), (Ok(()), 1));
    changed.set_mass(913);
    assert_eq!(message(&changed, 0), message(&tx, 0));
    assert_eq!(execute(&changed, &entries, 0, context), (Ok(()), 1));
    let (old_tx, old_entries) = signed_payment(1);
    assert!(matches!(execute(&old_tx, &old_entries, 0, context), (Err(TxScriptError::PqPayment(_)), 0)));
    // The compatibility wrapper must not resolve a new suite from a known ID.
    assert!(verify(&tx, &entries, context.chain_id()).is_err());
}
