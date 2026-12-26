//! Eligibility checks remain enforced when a previously proved script result is reused.

use super::{TransactionValidator, errors::TxRuleError, tx_validation_in_utxo_context::TxValidationFlags};
use kaspa_consensus_core::{
    subnets::{SUBNETWORK_ID_COINBASE, SUBNETWORK_ID_NATIVE},
    tx::{PopulatedTransaction, ScriptPublicKey, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
};
use kaspa_hashes::Hash;
use kaspa_txscript::pay_to_pq_commitment;

fn validator() -> TransactionValidator {
    TransactionValidator::new_for_tests(100, 100, 10_000, 10_000, 150, 100, 18, Default::default()).with_pq_chain_id(Some([0x42; 32]))
}

fn candidate() -> Transaction {
    Transaction::new(
        0,
        vec![TransactionInput::new(TransactionOutpoint::new(Hash::from_bytes([1; 32]), 0), vec![], u64::MAX, 1)],
        vec![TransactionOutput::new(900_000, pay_to_pq_commitment(&[7; 32]))],
        0,
        SUBNETWORK_ID_NATIVE,
        0,
        vec![],
    )
}

#[test]
fn strict_consensus_creation_rejects_every_unsupported_monetary_class() {
    let validator = validator();
    validator.validate_tx_in_isolation(&candidate()).unwrap();
    for (version, script) in
        [(0, vec![0x51]), (0, vec![0; 1316]), (16, vec![0; 66]), (17, vec![0x51]), (u16::MAX, vec![]), (1, vec![0; 31])]
    {
        for coinbase in [false, true] {
            let mut tx = candidate();
            tx.outputs[0].script_public_key = ScriptPublicKey::new(version, script.clone().into());
            if coinbase {
                tx.inputs.clear();
                tx.subnetwork_id = SUBNETWORK_ID_COINBASE;
            }
            assert_eq!(validator.validate_tx_in_isolation(&tx), Err(TxRuleError::UnsupportedPqOutput(0)));
        }
    }
    let mut tx = candidate();
    tx.outputs[0].value = 0;
    assert_eq!(validator.validate_tx_in_isolation(&tx), Err(TxRuleError::TxOutZero(0)));
    tx = candidate();
    tx.subnetwork_id = SUBNETWORK_ID_COINBASE;
    tx.inputs.clear();
    tx.outputs.clear(); // The exact no-premine genesis is constructed separately.
    validator.validate_tx_in_isolation(&tx).unwrap();
}

#[test]
fn strict_consensus_shape_limits_are_enforced_before_signatures() {
    let validator = validator();
    for outputs in [0, 3] {
        let mut tx = candidate();
        tx.outputs = vec![TransactionOutput::new(1, pay_to_pq_commitment(&[7; 32])); outputs];
        assert_eq!(validator.validate_tx_in_isolation(&tx), Err(TxRuleError::UnsupportedPqShape));
    }
    let mut tx = candidate();
    tx.inputs =
        (0..7).map(|i| TransactionInput::new(TransactionOutpoint::new(Hash::from_bytes([i; 32]), 0), vec![], u64::MAX, 1)).collect();
    assert_eq!(validator.validate_tx_in_isolation(&tx), Err(TxRuleError::UnsupportedPqShape));
    tx = candidate();
    tx.gas = 1;
    assert_eq!(validator.validate_tx_in_isolation(&tx), Err(TxRuleError::UnsupportedPqShape));
}

#[test]
fn strict_consensus_payload_does_not_relax_monetary_eligibility() {
    let validator = validator();
    let mut tx = candidate();
    tx.payload = vec![0, 0xff, 0x80, 1];
    validator.validate_tx_in_isolation(&tx).unwrap();
    tx.outputs[0].script_public_key = ScriptPublicKey::new(0, vec![0x51].into());
    assert_eq!(validator.validate_tx_in_isolation(&tx), Err(TxRuleError::UnsupportedPqOutput(0)));
}

#[test]
fn strict_prevout_eligibility_and_maturity_survive_reused_script_verdict() {
    let validator = validator();
    let tx = candidate();
    let invalid_entry = UtxoEntry::new(1_000_000, ScriptPublicKey::new(17, vec![0x51].into()), 0, false);
    let populated = PopulatedTransaction::new(&tx, vec![invalid_entry]);
    for flags in [TxValidationFlags::Full, TxValidationFlags::SkipMassCheck, TxValidationFlags::SkipScriptChecks] {
        assert_eq!(
            validator.validate_populated_transaction_and_get_fee(&populated, 100, flags, None),
            Err(TxRuleError::UnsupportedPqInput(0))
        );
    }
    let entry = UtxoEntry::new(1_000_000, pay_to_pq_commitment(&[7; 32]), 0, true);
    let populated = PopulatedTransaction::new(&tx, vec![entry]);
    assert!(matches!(
        validator.validate_populated_transaction_and_get_fee(&populated, 99, TxValidationFlags::SkipScriptChecks, None),
        Err(TxRuleError::ImmatureCoinbaseSpend(..))
    ));
    assert_eq!(
        validator.validate_populated_transaction_and_get_fee(&populated, 100, TxValidationFlags::SkipScriptChecks, None),
        Ok(100_000)
    );
    // This fixture intentionally has no signature; Full cannot qualify it.
    assert!(validator.validate_populated_transaction_and_get_fee(&populated, 100, TxValidationFlags::Full, None).is_err());
}

fn testnet3_validator() -> TransactionValidator {
    use kaspa_consensus_core::{config::params::PqProfile, mass::MassCalculator};
    let params = PqProfile::Testnet3.params();
    TransactionValidator::new(
        params.max_tx_inputs,
        params.max_tx_outputs,
        params.max_signature_script_len,
        params.max_script_public_key_len,
        params.coinbase_payload_script_public_key_max_len,
        params.coinbase_maturity(),
        params.ghostdag_k(),
        Default::default(),
        MassCalculator::new_with_consensus_params(&params),
    )
    .with_pq_payment_context(params.pq_payment_context().unwrap())
}

#[test]
fn pq_testnet3_isolation_bounds_witness_cost_and_all_monetary_outputs() {
    use kaspa_txscript::opcodes::codes::{OpBlake2b, OpCheckSig, OpCheckSigMLDSA, OpData32, OpEqual, OpPushData2};
    let tv = testnet3_validator();
    let mut payment = candidate();
    for size in [0, 3739, 7225, 7227] {
        payment.inputs[0].signature_script = vec![0; size];
        assert!(matches!(tv.validate_tx_in_isolation(&payment), Err(TxRuleError::SignatureInvalid(_))));
        validator().validate_tx_in_isolation(&payment).unwrap();
    }
    payment.inputs[0].signature_script = vec![0; 7226];
    tv.validate_tx_in_isolation(&payment).unwrap();
    let mut reward = payment.clone();
    reward.inputs.clear();
    reward.subnetwork_id = SUBNETWORK_ID_COINBASE;
    reward.outputs = vec![payment.outputs[0].clone(); 126];
    tv.validate_tx_in_isolation(&reward).unwrap();
    reward.outputs.push(payment.outputs[0].clone());
    assert_eq!(tv.validate_tx_in_isolation(&reward), Err(TxRuleError::CoinbaseTooManyOutputs(127, 126)));
    reward.outputs.pop();

    let classical = [&[OpData32][..], &[0; 32], &[OpCheckSig]].concat();
    let script_hash = [&[OpBlake2b, OpData32][..], &[0; 32], &[OpEqual]].concat();
    let legacy = [&[OpPushData2, 0x20, 5][..], &[0; 1312], &[OpCheckSigMLDSA]].concat();
    for (version, bytes) in [
        (0, classical),
        (0, script_hash),
        (0, legacy),
        (1, vec![0; 31]),
        (1, vec![0; 33]),
        (16, vec![0; 66]),
        (17, vec![0; 32]),
        (u16::MAX, vec![0; 32]),
    ] {
        for tx in [&payment, &reward] {
            let mut bad = tx.clone();
            let index = bad.outputs.len() - 1;
            bad.outputs[index].script_public_key = ScriptPublicKey::new(version, bytes.clone().into());
            assert_eq!(tv.validate_tx_in_isolation(&bad), Err(TxRuleError::UnsupportedPqOutput(index)));
        }
    }
}

#[test]
fn pq_testnet3_partial_utxo_view_fails_before_both_script_iterators() {
    use super::tx_validation_in_utxo_context::{
        check_scripts_par_iter_with_pq_payment_context, check_scripts_sequential_with_pq_payment_context,
    };
    let tv = testnet3_validator();
    let mut tx = candidate();
    let mut entries = vec![];
    for count in 1..=3 {
        let partial = PopulatedTransaction { tx: &tx, entries: entries.clone() };
        assert_eq!(tv.check_scripts(&partial), Err(TxRuleError::MissingTxOutpoints));
        assert_eq!(
            check_scripts_sequential_with_pq_payment_context(&tv.sig_cache, &partial, tv.pq_payment_context, false),
            Err(TxRuleError::MissingTxOutpoints)
        );
        assert_eq!(
            check_scripts_par_iter_with_pq_payment_context(&tv.sig_cache, &partial, tv.pq_payment_context, false),
            Err(TxRuleError::MissingTxOutpoints)
        );
        for flags in [TxValidationFlags::Full, TxValidationFlags::SkipMassCheck, TxValidationFlags::SkipScriptChecks] {
            assert_eq!(
                tv.validate_populated_transaction_and_get_fee(&partial, 1017, flags, None),
                Err(TxRuleError::MissingTxOutpoints)
            );
        }
        entries.push(UtxoEntry::new(1_000_000, pay_to_pq_commitment(&[7; 32]), 17, false));
        let mut input = tx.inputs[0].clone();
        input.previous_outpoint.index = count;
        tx.inputs.push(input);
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn signed_testnet3_payment(tv: &TransactionValidator, count: usize) -> (Transaction, Vec<UtxoEntry>) {
    use kaspa_consensus_core::hashing::sighash::pq_payment_signing_message_with_context;
    use kaspa_mldsa::{PaymentKey, payment_commitment_for_suite};
    use kaspa_txscript::pq_signature_script_for_suite;
    let context = tv.pq_payment_context.unwrap();
    let suite = context.suite();
    let keys: Vec<_> = (0..count).map(|i| PaymentKey::from_seed_for_suite(suite, &[i as u8 + 1; 32]).unwrap()).collect();
    let entries: Vec<_> = keys
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let commitment = payment_commitment_for_suite(suite, key.public_key().as_bytes()).unwrap();
            UtxoEntry::new(100_000_000, pay_to_pq_commitment(&commitment), 17, i == 0)
        })
        .collect();
    let mut tx = candidate();
    tx.payload = vec![0, 255, 128, 1];
    tx.inputs = (0..count)
        .map(|i| TransactionInput::new(TransactionOutpoint::new(Hash::from_bytes([0x39; 32]), i as u32), vec![], 1, 1))
        .collect();
    tx.outputs[0].value = 75_000_000;
    tx.outputs.push(TransactionOutput::new(count as u64 * 100_000_000 - 76_000_000, entries[0].script_public_key.clone()));
    for (index, key) in keys.iter().enumerate() {
        let populated = PopulatedTransaction::new(&tx, entries.clone());
        let message = pq_payment_signing_message_with_context(&populated, index, context).unwrap();
        tx.inputs[index].signature_script =
            pq_signature_script_for_suite(suite, key.sign(&message).unwrap().as_bytes(), key.public_key().as_bytes()).unwrap();
    }
    tx.finalize();
    let populated = PopulatedTransaction::new(&tx, entries.clone());
    tx.set_mass(tv.mass_calculator.calc_contextual_masses(&populated).unwrap().storage_mass);
    (tx, entries)
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn pq_testnet3_real_signatures_match_across_both_script_routes_and_flags() {
    use super::tx_validation_in_utxo_context::{
        TxValidationFlags::{Full, SkipMassCheck, SkipScriptChecks},
        check_scripts_par_iter_with_pq_payment_context, check_scripts_sequential_with_pq_payment_context,
    };
    use kaspa_txscript_errors::TxScriptError;
    let tv = testnet3_validator();
    for count in [1, 2, 3, 6] {
        let (tx, entries) = signed_testnet3_payment(&tv, count);
        tv.validate_tx_in_isolation(&tx).unwrap();
        let validate = |tx: &Transaction, entries: &[UtxoEntry], daa, flags| {
            tv.validate_populated_transaction_and_get_fee(&PopulatedTransaction::new(tx, entries.to_vec()), daa, flags, None)
        };
        let compare_routes = |tx: &Transaction, expected| {
            let populated = PopulatedTransaction::new(tx, entries.clone());
            assert_eq!(
                check_scripts_sequential_with_pq_payment_context(&tv.sig_cache, &populated, tv.pq_payment_context, false),
                expected
            );
            assert_eq!(
                check_scripts_par_iter_with_pq_payment_context(&tv.sig_cache, &populated, tv.pq_payment_context, false),
                expected
            );
            assert_eq!(tv.check_scripts(&populated), expected);
        };
        compare_routes(&tx, Ok(()));
        for flags in [Full, SkipMassCheck, SkipScriptChecks] {
            assert!(matches!(validate(&tx, &entries, 1016, flags), Err(TxRuleError::ImmatureCoinbaseSpend(0, _, 17, 1016, 1000))));
            assert_eq!(validate(&tx, &entries, 1017, flags), Ok(1_000_000));
            let mut stale = entries.clone();
            stale[0].block_daa_score += 1;
            assert!(matches!(validate(&tx, &stale, 1017, flags), Err(TxRuleError::ImmatureCoinbaseSpend(..))));
            let mut bad = entries.clone();
            bad[0].script_public_key = ScriptPublicKey::new(16, vec![0; 66].into());
            assert_eq!(validate(&tx, &bad, 1017, flags), Err(TxRuleError::UnsupportedPqInput(0)));
            let mut overspend = tx.clone();
            overspend.outputs[0].value += 1_000_001;
            assert!(matches!(validate(&overspend, &entries, 1017, flags), Err(TxRuleError::SpendTooHigh(..))));
            let mut locked = tx.clone();
            locked.inputs[0].sequence = 1001;
            assert_eq!(validate(&locked, &entries, 1017, flags), Err(TxRuleError::SequenceLockConditionsAreNotMet));
        }
        let stale_mass = tx.clone();
        stale_mass.set_mass(tx.mass() + 1);
        for flags in [Full, SkipScriptChecks] {
            assert_eq!(validate(&stale_mass, &entries, 1017, flags), Err(TxRuleError::WrongMass(tx.mass(), tx.mass() + 1)));
        }
        assert_eq!(validate(&stale_mass, &entries, 1017, SkipMassCheck), Ok(1_000_000));
        let mut bad = tx.clone();
        bad.inputs[count - 1].signature_script[3] ^= 1;
        bad.finalize();
        assert_eq!(bad.id(), tx.id());
        compare_routes(&bad, Err(TxRuleError::SignatureInvalid(TxScriptError::EvalFalse)));
        for flags in [Full, SkipMassCheck] {
            assert_eq!(validate(&bad, &entries, 1017, flags), Err(TxRuleError::SignatureInvalid(TxScriptError::EvalFalse)));
        }
        assert_eq!(validate(&tx, &entries, 1017, Full), Ok(1_000_000));
    }
}
