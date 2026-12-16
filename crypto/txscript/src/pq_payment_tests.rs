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
            for prefix in [Prefix::PqDevnet, Prefix::PqT32Devnet, Prefix::PqTestnet] {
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
