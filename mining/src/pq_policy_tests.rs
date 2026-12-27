//! Manager, pool and template-selector regressions with frozen signed payments.
//! This view uses disposable prevouts, the real mass calculator and the uncached
//! script engine. Block, maturity and peer acceptance require the daemon tests.
#[path = "../../testing/fixtures/pq_payment.rs"]
mod fixture;

use crate::{
    MiningCounters,
    manager::MiningManager,
    mempool::tx::{Orphan, Priority, RbfPolicy},
    model::tx_query::TransactionQuery::{All, OrphansOnly, TransactionsOnly},
};
use fixture::{number, transaction};
use kaspa_consensus_core::{
    api::{
        ConsensusApi,
        args::{TransactionValidationArgs, TransactionValidationBatchArgs},
    },
    config::params::PqProfile,
    errors::tx::{TxResult, TxRuleError},
    hashing::sighash::SigHashReusedValuesUnsync,
    mass::{MassCalculator, NonContextualMasses},
    pq_payment::PqPaymentContext,
    tx::{MutableTransaction, SignableTransaction, Transaction, TransactionOutpoint, UtxoEntry},
};
use kaspa_mining_errors::{
    manager::MiningManagerError::MempoolError,
    mempool::{NonStandardError, RuleError},
};
use kaspa_txscript::{TxScriptEngine, caches::Cache};
use serde_json::Value;
use std::{collections::HashMap, sync::Arc};

const CONTEXT: PqPaymentContext = PqPaymentContext::from_profile(PqProfile::Testnet3);

fn manager() -> MiningManager {
    MiningManager::new_with_payment_context_and_stealth_policy(
        100,
        true,
        2_000_000,
        1.0,
        Some(CONTEXT),
        false,
        None,
        Arc::new(MiningCounters::default()),
    )
}

struct PaymentView {
    entries: HashMap<TransactionOutpoint, UtxoEntry>,
    calculator: MassCalculator,
}

impl PaymentView {
    fn funded(signed: &SignableTransaction) -> Self {
        let entries = signed
            .tx
            .inputs
            .iter()
            .zip(&signed.entries)
            .map(|(input, entry)| (input.previous_outpoint, entry.clone().unwrap()))
            .collect();
        Self { entries, calculator: MassCalculator::new_with_consensus_params(&PqProfile::Testnet3.params()) }
    }
}

impl ConsensusApi for PaymentView {
    fn calculate_transaction_non_contextual_masses(&self, tx: &Transaction) -> NonContextualMasses {
        self.calculator.calc_non_contextual_masses(tx)
    }

    fn get_virtual_daa_score(&self) -> u64 {
        1001
    }

    fn validate_mempool_transaction(&self, tx: &mut MutableTransaction, _: &TransactionValidationArgs) -> TxResult<()> {
        let mut total = 0;
        for (entry, input) in tx.entries.iter_mut().zip(&tx.tx.inputs) {
            if entry.is_none() {
                *entry = self.entries.get(&input.previous_outpoint).cloned();
            }
            total += entry.as_ref().ok_or(TxRuleError::MissingTxOutpoints)?.amount;
        }
        tx.calculated_fee = Some(total - tx.tx.outputs.iter().map(|out| out.value).sum::<u64>());
        let populated = tx.as_verifiable();
        let storage = self.calculator.calc_contextual_masses(&populated).unwrap().storage_mass;
        assert_eq!(storage, tx.tx.mass());
        let cache = Cache::new(0);
        let reused = SigHashReusedValuesUnsync::new();
        for (i, input) in tx.tx.inputs.iter().enumerate() {
            TxScriptEngine::from_transaction_input(&populated, input, i, tx.entries[i].as_ref().unwrap(), &reused, &cache)
                .with_pq_payment_context(Some(CONTEXT))
                .execute()
                .map_err(TxRuleError::SignatureInvalid)?;
        }
        Ok(())
    }

    fn validate_mempool_transactions_in_parallel(
        &self,
        txs: &mut [MutableTransaction],
        args: &TransactionValidationBatchArgs,
    ) -> Vec<TxResult<()>> {
        txs.iter_mut().map(|tx| self.validate_mempool_transaction(tx, args.get(&tx.id()))).collect()
    }
}

fn named(corpus: &Value, name: &str) -> SignableTransaction {
    transaction(corpus["cases"].as_array().unwrap().iter().find(|case| case["name"] == name).unwrap())
}

#[test]
fn pq_testnet3_manager_admission_matches_independent_policy_boundaries() {
    for case in fixture::corpus_87()["cases"].as_array().unwrap() {
        let signed = transaction(case);
        let view = PaymentView::funded(&signed);
        let pool = manager();
        let id = signed.id();
        let expected = &case["expected"];
        let result =
            pool.validate_and_insert_transaction(&view, signed.tx.clone(), Priority::Low, Orphan::Forbidden, RbfPolicy::Forbidden);
        let error = match expected["standard_relay"].as_str().unwrap() {
            "transient" => NonStandardError::RejectTransientMass(id, number(&expected["transient_mass"]), 100_000),
            "storage" => NonStandardError::RejectStorageMass(id, number(&expected["storage_mass"]), 100_000),
            "dust" => NonStandardError::RejectDust(id, 0, 21_983),
            "fee" => NonStandardError::RejectInsufficientFee(id, number(&expected["fee"]), number(&expected["minimum_relay_fee"])),
            "accept" => {
                let accepted = result.unwrap().accepted;
                assert_eq!(accepted.len(), 1);
                assert_eq!(*accepted[0], signed.tx);
                let tx = pool.get_transaction(&id, TransactionsOnly).unwrap();
                assert_eq!(tx.calculated_fee, Some(number(&expected["fee"])));
                assert_eq!(pool.build_selector().select_transactions(), vec![signed.tx]);
                continue;
            }
            _ => panic!("unexpected verdict"),
        };
        let Err(MempoolError(actual)) = result else { panic!("expected rejection for {}", case["name"]) };
        assert_eq!(actual, RuleError::from(error));
        assert_eq!(pool.transaction_count(All), 0);
        assert!(pool.build_selector().select_transactions().is_empty());
    }
}

#[test]
fn pq_testnet3_orphan_arrival_rechecks_fee_and_vm_before_relay() {
    let corpus = fixture::corpus_87();
    let parent = named(&corpus, "inputs_1_outputs_2");
    let view = PaymentView::funded(&parent);
    for (case, corrupt) in [("change_child", false), ("change_child_low_fee", false), ("change_child", true)] {
        let mut child = named(&corpus, case).tx;
        let pool = manager();
        let id = child.id();
        if corrupt {
            child.inputs[0].signature_script[3] ^= 1;
        }
        let insert = |tx, orphan| pool.validate_and_insert_transaction(&view, tx, Priority::Low, orphan, RbfPolicy::Allowed);
        let mut oversized = child.clone();
        oversized.inputs[0].signature_script.push(0);
        let Err(MempoolError(error)) = insert(oversized, Orphan::Allowed) else { panic!("oversized orphan") };
        assert_eq!(error, RuleError::from(NonStandardError::RejectSignatureScriptSize(id, 0, 7227, 7226)));
        assert!(
            matches!(insert(child.clone(), Orphan::Forbidden), Err(MempoolError(RuleError::RejectDisallowedOrphan(tx))) if tx == id)
        );
        assert_eq!(pool.transaction_count(All), 0);
        assert!(insert(child, Orphan::Allowed).unwrap().accepted.is_empty());
        assert!(pool.has_transaction(&id, OrphansOnly));
        let accepted = insert(parent.tx.clone(), Orphan::Forbidden).unwrap().accepted;
        let valid = case == "change_child" && !corrupt;
        assert_eq!(accepted.len(), if valid { 2 } else { 1 });
        assert_eq!(accepted.iter().any(|tx| tx.id() == id), valid);
        assert_eq!(pool.has_transaction(&id, TransactionsOnly), valid);
        assert!(!pool.has_transaction(&id, OrphansOnly));
    }
}

#[test]
fn pq_testnet3_batch_and_failed_replacements_preserve_parent_and_child() {
    let corpus = fixture::corpus_87();
    let parent = named(&corpus, "inputs_1_outputs_2");
    let child = named(&corpus, "change_child").tx;
    let view = PaymentView::funded(&parent);
    let pool = manager();
    // Even with multiple missing outpoints, isolation must win before orphan handling.
    let oversized = named(&corpus, "inputs_4_outputs_1").tx;
    let rejected_id = oversized.id();
    let result = pool.validate_and_insert_transaction_batch(
        &view,
        vec![oversized, parent.tx.clone()],
        Priority::Low,
        Orphan::Allowed,
        RbfPolicy::Allowed,
    );
    assert_eq!(result.len(), 2);
    let expected = RuleError::from(NonStandardError::RejectTransientMass(rejected_id, 117_024, 100_000));
    assert!(result.iter().any(|r| matches!(r, Err(MempoolError(err)) if *err == expected)));
    assert!(result.iter().any(|r| matches!(r, Ok(tx) if tx.id() == parent.id())));
    assert!(!pool.has_transaction(&rejected_id, All));
    let submit = |tx, rbf| pool.validate_and_insert_transaction(&view, tx, Priority::High, Orphan::Forbidden, rbf);
    submit(child.clone(), RbfPolicy::Forbidden).unwrap();
    let conflict = named(&corpus, "inputs_1_outputs_1").tx;
    assert!(
        matches!(submit(conflict.clone(), RbfPolicy::Forbidden), Err(MempoolError(RuleError::RejectDoubleSpendInMempool(_, id))) if id == parent.id())
    );
    for policy in [RbfPolicy::Allowed, RbfPolicy::Mandatory] {
        let mut corrupted = conflict.clone();
        corrupted.inputs[0].signature_script[3] ^= 1;
        let mut foreign = conflict.clone();
        foreign.inputs[0].signature_script = transaction(&fixture::corpus()["cases"][0]).tx.inputs.remove(0).signature_script;
        for invalid in [corrupted, foreign] {
            assert!(matches!(submit(invalid, policy), Err(MempoolError(RuleError::RejectTxRule(TxRuleError::SignatureInvalid(_))))));
        }
        for case in ["fee_minus_one", "dust_minus_one", "storage_plus_one", "payload_1_plus_one"] {
            let invalid = named(&corpus, case).tx;
            let id = invalid.id();
            assert!(matches!(submit(invalid, policy), Err(MempoolError(RuleError::RejectNonStandard(tx, _))) if tx == id));
            assert!(!pool.has_transaction(&id, All));
        }
        assert_eq!(pool.transaction_count(All), 2);
        assert!(pool.has_transaction(&parent.id(), TransactionsOnly));
        assert!(pool.has_transaction(&child.id(), TransactionsOnly));
        assert_eq!(pool.build_selector().select_transactions(), vec![parent.tx.clone()]);
    }
}
