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
