use crate::mempool::{
    Mempool,
    errors::{NonStandardError, NonStandardResult},
};
use kaspa_addresses::PaymentSuite;
use kaspa_consensus_core::{
    constants::MAX_SCRIPT_PUBLIC_KEY_VERSION,
    mass::{self, MAXIMUM_STANDARD_TRANSACTION_MASS},
    tx::{MutableTransaction, PopulatedTransaction, TransactionOutput},
};
use kaspa_consensus_core::{hashing::sighash::SigHashReusedValuesUnsync, mass::NonContextualMasses};
use kaspa_txscript::{get_sig_op_count_upper_bound, is_unspendable, script_class::ScriptClass};

/// MAX_STANDARD_P2SH_SIG_OPS is the maximum number of signature operations
/// that are considered standard in a pay-to-script-hash script.
const MAX_STANDARD_P2SH_SIG_OPS: u8 = 15;

/// MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE is the maximum size allowed for a
/// transaction input signature script to be considered standard. Legacy
/// multisig cases fit well below 2 KB, but ML-DSA signatures require ~2424
/// bytes (plus opcode overhead). We therefore align the limit with the script
/// element cap so post-quantum inputs remain relayable.
const MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE: u64 = kaspa_txscript::MAX_SCRIPT_ELEMENT_SIZE as u64;

impl Mempool {
    fn maximum_standard_signature_script_size(&self) -> u64 {
        self.config.pq_payment_suite.map_or(MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE, |suite| suite.witness_len() as u64)
    }

    pub(crate) fn check_transaction_standard_in_isolation(&self, transaction: &MutableTransaction) -> NonStandardResult<()> {
        let transaction_id = transaction.id();

        // The transaction must be a currently supported version.
        //
        // This check is currently mirrored in consensus.
        // However, in a later version of Kaspa the consensus-valid transaction version range might diverge from the
        // standard transaction version range, and thus the validation should happen in both levels.
        if transaction.tx.version > self.config.maximum_standard_transaction_version
            || transaction.tx.version < self.config.minimum_standard_transaction_version
        {
            return Err(NonStandardError::RejectVersion(
                transaction_id,
                transaction.tx.version,
                self.config.minimum_standard_transaction_version,
                self.config.maximum_standard_transaction_version,
            ));
        }

        // Since extremely large transactions with a lot of inputs can cost
        // almost as much to process as the sender fees, limit the maximum
        // size of a transaction. This also helps mitigate CPU exhaustion
        // attacks.
        let NonContextualMasses { compute_mass, transient_mass } = transaction.calculated_non_contextual_masses.unwrap();
        if compute_mass > MAXIMUM_STANDARD_TRANSACTION_MASS {
            return Err(NonStandardError::RejectComputeMass(transaction_id, compute_mass, MAXIMUM_STANDARD_TRANSACTION_MASS));
        }
        if transient_mass > MAXIMUM_STANDARD_TRANSACTION_MASS {
            return Err(NonStandardError::RejectTransientMass(transaction_id, transient_mass, MAXIMUM_STANDARD_TRANSACTION_MASS));
        }

        for (i, input) in transaction.tx.inputs.iter().enumerate() {
            // Each transaction input signature script must not exceed the
            // maximum size allowed for a standard transaction.
            let signature_script_len = input.signature_script.len() as u64;
            let maximum = self.maximum_standard_signature_script_size();
            if signature_script_len > maximum {
                return Err(NonStandardError::RejectSignatureScriptSize(transaction_id, i, signature_script_len, maximum));
            }
        }

        // None of the output public key scripts can be a non-standard script or be "dust".
        for (i, output) in transaction.tx.outputs.iter().enumerate() {
            if output.script_public_key.version() > MAX_SCRIPT_PUBLIC_KEY_VERSION {
                return Err(NonStandardError::RejectScriptPublicKeyVersion(transaction_id, i));
            }

            let class = ScriptClass::from_script(&output.script_public_key);
            if self.config.pq_only() {
                if class != ScriptClass::PubKeyMLDSAHash {
                    return Err(NonStandardError::RejectOutputScriptClass(transaction_id, i));
                }
            } else if class == ScriptClass::PubKeyMLDSAHash {
                return Err(NonStandardError::RejectOutputScriptClass(transaction_id, i));
            } else if self.config.stealth_only_outputs {
                match class {
                    ScriptClass::Stealth => {}
                    _ => return Err(NonStandardError::RejectNonStealthOutput(transaction_id, i)),
                }
            }

            if class == ScriptClass::NonStandard {
                return Err(NonStandardError::RejectOutputScriptClass(transaction_id, i));
            }

            if self.is_transaction_output_dust(output) {
                return Err(NonStandardError::RejectDust(transaction_id, i, output.value));
            }
        }

        Ok(())
    }

    /// is_transaction_output_dust returns whether or not the passed transaction output
    /// amount is considered dust or not based on the configured minimum transaction
    /// relay fee.
    ///
    /// Dust is defined in terms of the minimum transaction relay fee. In particular,
    /// if the cost to the network to spend coins is more than 1/3 of the minimum
    /// transaction relay fee, it is considered dust.
    ///
    /// It is exposed by [MiningManager] for use by transaction generators and wallets.
    pub(crate) fn is_transaction_output_dust(&self, transaction_output: &TransactionOutput) -> bool {
        // Stealth outputs (version 16) have raw data instead of opcodes,
        // so they would incorrectly fail is_unspendable check. Skip that check for stealth.
        let class = ScriptClass::from_script(&transaction_output.script_public_key);
        let is_raw_output =
            transaction_output.script_public_key.version() == MAX_SCRIPT_PUBLIC_KEY_VERSION || class == ScriptClass::PubKeyMLDSAHash;

        // Unspendable outputs are considered dust (but skip for stealth scripts).
        if !is_raw_output
            && is_unspendable::<PopulatedTransaction, SigHashReusedValuesUnsync>(transaction_output.script_public_key.script())
        {
            return true;
        }

        // The total serialized size consists of the output and the associated
        // input script to redeem it. Since there is no input script yet, we estimate
        // its size based on the script class. ML-DSA signatures are ~2424 bytes, so
        // their spend cost is much higher than Schnorr/ECDSA.
        let input_estimate = match class {
            ScriptClass::PubKeyMLDSAHash => {
                // The standalone legacy dust query predates profile selection.
                // Non-PQ admission rejects compact outputs before this query.
                let suite = self.config.pq_payment_suite.unwrap_or(PaymentSuite::Mldsa44);
                return mass::is_pq_dust(transaction_output, suite, self.config.minimum_relay_transaction_fee);
            }
            ScriptClass::PubKeyMLDSA => {
                // 36 prevout + 1 script len + (2424 sig + 1 push opcode) + 4 sequence
                // = 36 + 1 + 2425 + 4 = 2466 bytes
                2466
            }
            _ => 148, // legacy p2pk estimate
        };

        let total_serialized_size = mass::transaction_output_estimated_serialized_size(transaction_output) + input_estimate;

        // The output is considered dust if the cost to the network to spend the
        // coins is more than 1/3 of the minimum free transaction relay fee.
        // mp.config.MinimumRelayTransactionFee is in sompi/KB, so multiply
        // by 1000 to convert to bytes.
        //
        // Using the typical values for a pay-to-pubkey transaction from
        // the breakdown above and the default minimum free transaction relay
        // fee of 1000, this equates to values less than 546 sompi being
        // considered dust.
        //
        // The following is equivalent to (value/total_serialized_size) * (1/3) * 1000
        // without needing to do floating point math.
        //
        // Since the multiplication may overflow a u64, 2 separate calculation paths
        // are considered to avoid overflowing.
        match transaction_output.value.checked_mul(1000) {
            Some(value_1000) => value_1000 / (3 * total_serialized_size) < self.config.minimum_relay_transaction_fee,
            None => {
                (transaction_output.value as u128 * 1000 / (3 * total_serialized_size as u128))
                    < self.config.minimum_relay_transaction_fee as u128
            }
        }
    }

    /// check_transaction_standard_in_context performs a series of checks on a transaction's
    /// inputs to ensure they are "standard". A standard transaction input within the
    /// context of this function is one whose referenced public key script is of a
    /// standard form and, for pay-to-script-hash, does not have more than
    /// maxStandardP2SHSigOps signature operations.
    /// In addition, makes sure that the transaction's fee is above the minimum for acceptance
    /// into the mempool and relay.
    pub(crate) fn check_transaction_standard_in_context(&self, transaction: &MutableTransaction) -> NonStandardResult<()> {
        let transaction_id = transaction.id();
        let contextual_mass = transaction.tx.mass();
        if contextual_mass > MAXIMUM_STANDARD_TRANSACTION_MASS {
            return Err(NonStandardError::RejectStorageMass(transaction_id, contextual_mass, MAXIMUM_STANDARD_TRANSACTION_MASS));
        }
        for (i, input) in transaction.tx.inputs.iter().enumerate() {
            // It is safe to elide existence and index checks here since
            // they have already been checked prior to calling this
            // function.
            let entry = transaction.entries[i].as_ref().unwrap();
            let class = ScriptClass::from_script(&entry.script_public_key);
            if self.config.pq_only() {
                if class != ScriptClass::PubKeyMLDSAHash {
                    return Err(NonStandardError::RejectInputScriptClass(transaction_id, i));
                }
            } else if class == ScriptClass::PubKeyMLDSAHash {
                return Err(NonStandardError::RejectInputScriptClass(transaction_id, i));
            } else if self.config.stealth_only_inputs {
                match class {
                    ScriptClass::Stealth => {}
                    _ => return Err(NonStandardError::RejectNonStealthInput(transaction_id, i)),
                }
            }

            let maximum = self.maximum_standard_signature_script_size();
            if input.signature_script.len() as u64 > maximum {
                return Err(NonStandardError::RejectSignatureScriptSize(
                    transaction_id,
                    i,
                    input.signature_script.len() as u64,
                    maximum,
                ));
            }

            match class {
                ScriptClass::NonStandard => {
                    return Err(NonStandardError::RejectInputScriptClass(transaction_id, i));
                }
                ScriptClass::PubKey => {}
                ScriptClass::PubKeyECDSA => {}
                ScriptClass::PubKeyMLDSA => {}
                ScriptClass::PubKeyMLDSAHash => {}
                ScriptClass::Stealth => {} // Native SegWit: 1 Schnorr signature, same as PubKey
                ScriptClass::ScriptHash => {
                    // todo relax due to on fly calculation
                    let num_sig_ops = get_sig_op_count_upper_bound::<PopulatedTransaction, SigHashReusedValuesUnsync>(
                        &input.signature_script,
                        &entry.script_public_key,
                    );
                    if num_sig_ops > MAX_STANDARD_P2SH_SIG_OPS as u64 {
                        return Err(NonStandardError::RejectSignatureCount(transaction_id, i, num_sig_ops, MAX_STANDARD_P2SH_SIG_OPS));
                    }
                }
            }

            // TODO: For now, until wallets adapt, we only require minimum fee as function of compute mass (but the fee/mass ratio will
            // use the max over all masses and will affect tx selection to block template)
            let minimum_fee =
                self.minimum_required_transaction_relay_fee(transaction.calculated_non_contextual_masses.unwrap().compute_mass);
            if transaction.calculated_fee.unwrap() < minimum_fee {
                return Err(NonStandardError::RejectInsufficientFee(transaction_id, transaction.calculated_fee.unwrap(), minimum_fee));
            }
        }

        Ok(())
    }

    /// minimum_required_transaction_relay_fee returns the minimum transaction fee required
    /// for a transaction with the passed mass to be accepted into the mempool and relayed.
    fn minimum_required_transaction_relay_fee(&self, mass: u64) -> u64 {
        mass::minimum_relay_fee(mass, self.config.minimum_relay_transaction_fee)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MiningCounters,
        mempool::config::{Config, DEFAULT_MINIMUM_RELAY_TRANSACTION_FEE},
    };
    use kaspa_addresses::{Address, Prefix, Version};
    use kaspa_consensus_core::{
        config::params::Params,
        constants::{MAX_SOMPI, MAX_TX_IN_SEQUENCE_NUM, SOMPI_PER_KASPA, TX_VERSION},
        mass::NonContextualMasses,
        network::NetworkType,
        subnets::SUBNETWORK_ID_NATIVE,
        tx::{ScriptPublicKey, ScriptVec, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
    };
    use kaspa_txscript::{
        PQ_SIGNATURE_SCRIPT_SIZE,
        opcodes::codes::{OpReturn, OpTrue},
        pay_to_address_script,
        script_builder::ScriptBuilder,
    };
    use smallvec::smallvec;
    use std::sync::Arc;

    fn pq_policy_pool(suite: Option<PaymentSuite>) -> Mempool {
        let params: Params = NetworkType::Devnet.into();
        let mut config = Config::build_default(params.target_time_per_block(), false, params.max_block_mass);
        config.pq_payment_suite = suite;
        config.stealth_only_inputs = false;
        config.stealth_only_outputs = false;
        Mempool::new(Arc::new(config), Arc::new(MiningCounters::default()))
    }

    fn pq_policy_candidate(signature_size: usize, script: ScriptPublicKey) -> MutableTransaction {
        let input =
            TransactionInput::new(TransactionOutpoint::new(kaspa_hashes::Hash::from_u64_word(13), 0), vec![0; signature_size], 0, 1);
        let tx = Arc::new(Transaction::new(
            TX_VERSION,
            vec![input],
            vec![TransactionOutput::new(1_000_000, script.clone())],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        ));
        let calculator = mass::MassCalculator::new_with_consensus_params(&NetworkType::Devnet.into());
        let masses = calculator.calc_non_contextual_masses(&tx);
        let mut populated = MutableTransaction::with_entries(tx, vec![UtxoEntry::new(2_000_000, script, 0, false)]);
        populated.calculated_non_contextual_masses = Some(masses);
        populated.calculated_fee = Some(1_000_000);
        populated
    }

    #[test]
    fn pq_relay_caps_remain_class_and_profile_specific() {
        let compact = ScriptPublicKey::from_vec(kaspa_txscript::PQ_SCRIPT_VERSION, vec![OpReturn; 32]);
        let legacy = pay_to_address_script(&Address::new(Prefix::Devnet, Version::PubKey, &[1; 32])).unwrap();
        let pq = pq_policy_pool(Some(PaymentSuite::Mldsa44));
        let ordinary = pq_policy_candidate(PQ_SIGNATURE_SCRIPT_SIZE, compact.clone());
        // These assertions cover standardness, not signature validity.
        assert!(pq.check_transaction_standard_in_isolation(&ordinary).is_ok());
        assert!(pq.check_transaction_standard_in_context(&ordinary).is_ok());
        assert!(matches!(
            pq.check_transaction_standard_in_isolation(&pq_policy_candidate(PQ_SIGNATURE_SCRIPT_SIZE + 1, compact.clone())),
            Err(NonStandardError::RejectSignatureScriptSize(..))
        ));
        assert!(matches!(
            pq.check_transaction_standard_in_context(&pq_policy_candidate(66, legacy.clone())),
            Err(NonStandardError::RejectInputScriptClass(..))
        ));
        assert!(matches!(
            pq.check_transaction_standard_in_isolation(&pq_policy_candidate(66, legacy.clone())),
            Err(NonStandardError::RejectOutputScriptClass(..))
        ));
        let inherited = pq_policy_pool(None);
        assert!(matches!(
            inherited.check_transaction_standard_in_isolation(&pq_policy_candidate(2501, legacy.clone())),
            Err(NonStandardError::RejectSignatureScriptSize(..))
        ));
        assert!(matches!(
            inherited.check_transaction_standard_in_context(&pq_policy_candidate(2501, legacy)),
            Err(NonStandardError::RejectSignatureScriptSize(..))
        ));
        assert!(matches!(
            inherited.check_transaction_standard_in_isolation(&pq_policy_candidate(66, compact)),
            Err(NonStandardError::RejectOutputScriptClass(..))
        ));
    }

    #[test]
    fn pq_dust_uses_the_full_compact_witness_cost() {
        let mempool = pq_policy_pool(Some(PaymentSuite::Mldsa44));
        // 18+32 output bytes and 52+3739 input bytes: exactly 11,523 sompi.
        let script = ScriptPublicKey::from_vec(kaspa_txscript::PQ_SCRIPT_VERSION, vec![OpReturn; 32]);
        assert!(mempool.is_transaction_output_dust(&TransactionOutput::new(11_522, script.clone())));
        assert!(!mempool.is_transaction_output_dust(&TransactionOutput::new(11_523, script)));
    }

    #[test]
    fn pq_selected_relay_caps_and_dust_boundaries() {
        let compact = ScriptPublicKey::from_vec(1, vec![OpReturn; 32]);
        for (suite, cap, minimum, max_inputs) in [(PaymentSuite::Mldsa44, 3739, 11_523, 6), (PaymentSuite::Mldsa87, 7226, 21_984, 3)] {
            let pool = pq_policy_pool(Some(suite));
            assert_eq!(mass::pq_standard_max_inputs(suite), max_inputs);
            for size in [cap - 1, cap, cap + 1] {
                let tx = pq_policy_candidate(size, compact.clone());
                let expected = if size > cap {
                    Err(NonStandardError::RejectSignatureScriptSize(tx.id(), 0, size as u64, cap as u64))
                } else {
                    Ok(())
                };
                assert_eq!(pool.check_transaction_standard_in_isolation(&tx), expected);
                assert_eq!(pool.check_transaction_standard_in_context(&tx), expected);
            }
            for value in [minimum - 1, minimum, u64::MAX] {
                assert_eq!(pool.is_transaction_output_dust(&TransactionOutput::new(value, compact.clone())), value < minimum);
            }
        }
        assert_eq!(mass::minimum_relay_fee(100_000, u64::MAX), MAX_SOMPI);
    }

    #[test]
    fn test_calc_min_required_tx_relay_fee() {
        struct Test {
            name: &'static str,
            size: u64,
            minimum_relay_transaction_fee: u64,
            want: u64,
        }

        let tests = [
            Test {
                // Ensure combination of size and fee that are less than 1000
                // produce a non-zero fee.
                name: "250 bytes with relay fee of 3",
                size: 250,
                minimum_relay_transaction_fee: 3,
                want: 3,
            },
            Test {
                name: "100 bytes with default minimum relay fee",
                size: 100,
                minimum_relay_transaction_fee: DEFAULT_MINIMUM_RELAY_TRANSACTION_FEE,
                want: 100,
            },
            Test {
                name: "max standard tx size with default minimum relay fee",
                size: MAXIMUM_STANDARD_TRANSACTION_MASS,
                minimum_relay_transaction_fee: DEFAULT_MINIMUM_RELAY_TRANSACTION_FEE,
                want: 100000,
            },
            Test { name: "1500 bytes with 5000 relay fee", size: 1500, minimum_relay_transaction_fee: 5000, want: 7500 },
            Test { name: "1500 bytes with 3000 relay fee", size: 1500, minimum_relay_transaction_fee: 3000, want: 4500 },
            Test { name: "782 bytes with 5000 relay fee", size: 782, minimum_relay_transaction_fee: 5000, want: 3910 },
            Test { name: "782 bytes with 3000 relay fee", size: 782, minimum_relay_transaction_fee: 3000, want: 2346 },
            Test { name: "782 bytes with 2550 relay fee", size: 782, minimum_relay_transaction_fee: 2550, want: 1994 },
        ];

        for test in tests.iter() {
            for net in NetworkType::iter() {
                let params: Params = net.into();
                let mut config = Config::build_default(params.target_time_per_block(), false, params.max_block_mass);
                config.stealth_only_inputs = false;
                config.stealth_only_outputs = false;
                config.minimum_relay_transaction_fee = test.minimum_relay_transaction_fee;
                let counters = Arc::new(MiningCounters::default());
                let mempool = Mempool::new(Arc::new(config), counters);

                let got = mempool.minimum_required_transaction_relay_fee(test.size);
                if got != test.want {
                    println!("test_calc_min_required_tx_relay_fee test '{}' failed: got {}, want {}", test.name, got, test.want);
                }
                assert_eq!(test.want, got);
            }
        }
    }

    #[test]
    fn test_is_transaction_output_dust() {
        let script_public_key = ScriptPublicKey::new(
            0,
            smallvec![
                0x76, 0xa9, 0x21, 0x03, 0x2f, 0x7e, 0x43, 0x0a, 0xa4, 0xc9, 0xd1, 0x59, 0x43, 0x7e, 0x84, 0xb9, 0x75, 0xdc, 0x76,
                0xd9, 0x00, 0x3b, 0xf0, 0x92, 0x2c, 0xf3, 0xaa, 0x45, 0x28, 0x46, 0x4b, 0xab, 0x78, 0x0d, 0xba, 0x5e
            ],
        );
        let invalid_script_public_key = ScriptPublicKey::new(0, smallvec![0x01]);

        struct Test {
            name: &'static str,
            tx_out: TransactionOutput,
            minimum_relay_transaction_fee: u64,
            is_dust: bool,
        }

        let tests = vec![
            // Any value is allowed with a zero relay fee.
            Test {
                name: "zero value with zero relay fee",
                tx_out: TransactionOutput::new(0, script_public_key.clone()),
                minimum_relay_transaction_fee: 0,
                is_dust: false,
            },
            // Zero value is dust with any relay fee"
            Test {
                name: "zero value with very small tx fee",
                tx_out: TransactionOutput::new(0, script_public_key.clone()),
                minimum_relay_transaction_fee: 1,
                is_dust: true,
            },
            Test {
                name: "36 byte public key script with value 605",
                tx_out: TransactionOutput::new(605, script_public_key.clone()),
                minimum_relay_transaction_fee: 1000,
                is_dust: true,
            },
            Test {
                name: "36 byte public key script with value 606",
                tx_out: TransactionOutput::new(606, script_public_key.clone()),
                minimum_relay_transaction_fee: 1000,
                is_dust: false,
            },
            // Maximum allowed value is never dust.
            Test {
                name: "max sompi amount is never dust",
                tx_out: TransactionOutput::new(MAX_SOMPI, script_public_key.clone()),
                minimum_relay_transaction_fee: 1000,
                is_dust: false,
            },
            // Maximum uint64 value causes NO overflow.
            // Rust rewrite: caution, this differs from the golang version
            Test {
                name: "maximum uint64 value",
                tx_out: TransactionOutput::new(u64::MAX, script_public_key),
                minimum_relay_transaction_fee: u64::MAX,
                is_dust: false,
            },
            // Unspendable script_public_key due to an invalid public key script.
            Test {
                name: "unspendable script_public_key",
                tx_out: TransactionOutput::new(5000, invalid_script_public_key),
                minimum_relay_transaction_fee: 0,
                is_dust: true,
            },
        ];
        for test in tests {
            for net in NetworkType::iter() {
                let params: Params = net.into();
                let mut config = Config::build_default(params.target_time_per_block(), false, params.max_block_mass);
                config.stealth_only_inputs = false;
                config.stealth_only_outputs = false;
                config.minimum_relay_transaction_fee = test.minimum_relay_transaction_fee;
                let counters = Arc::new(MiningCounters::default());
                let mempool = Mempool::new(Arc::new(config), counters);

                println!("test_is_transaction_output_dust test '{}' ", test.name);
                let res = mempool.is_transaction_output_dust(&test.tx_out);
                if res != test.is_dust {
                    println!("test_is_transaction_output_dust test '{}' failed: got {}, want {}", test.name, res, test.is_dust);
                }
                assert_eq!(test.is_dust, res);
            }
        }
    }

    #[test]
    fn test_check_transaction_standard_in_isolation() {
        // Create some dummy, but otherwise standard, data for transactions.
        let dummy_prev_out = TransactionOutpoint::new(kaspa_hashes::Hash::from_u64_word(1), 1);
        let dummy_sig_script = vec![0u8; 65];
        let dummy_tx_input = TransactionInput::new(dummy_prev_out, dummy_sig_script, MAX_TX_IN_SEQUENCE_NUM, 1);
        let addr_hash = vec![1u8; 32];

        let addr = Address::new(Prefix::Testnet, Version::PubKey, &addr_hash);
        let dummy_script_public_key = kaspa_txscript::pay_to_address_script(&addr).expect("dummy address spk");
        let dummy_tx_out = TransactionOutput::new(SOMPI_PER_KASPA, dummy_script_public_key);

        struct Test {
            name: &'static str,
            mtx: MutableTransaction,
            is_standard: bool,
        }

        fn new_mtx(tx: Transaction, mass: u64) -> MutableTransaction {
            let mut mtx = MutableTransaction::from_tx(tx);
            mtx.calculated_non_contextual_masses = Some(NonContextualMasses::new(mass, mass));
            mtx
        }

        let tests = vec![
            Test {
                name: "Typical pay-to-pubkey transaction",
                mtx: new_mtx(
                    Transaction::new(
                        TX_VERSION,
                        vec![dummy_tx_input.clone()],
                        vec![dummy_tx_out.clone()],
                        0,
                        SUBNETWORK_ID_NATIVE,
                        0,
                        vec![],
                    ),
                    1000,
                ),
                is_standard: true,
            },
            Test {
                name: "Transaction version too high",
                mtx: new_mtx(
                    Transaction::new(
                        TX_VERSION + 1,
                        vec![dummy_tx_input.clone()],
                        vec![dummy_tx_out.clone()],
                        0,
                        SUBNETWORK_ID_NATIVE,
                        0,
                        vec![],
                    ),
                    1000,
                ),
                is_standard: false,
            },
            Test {
                name: "Transaction size is too large",
                mtx: new_mtx(
                    Transaction::new(
                        TX_VERSION,
                        vec![dummy_tx_input.clone()],
                        vec![TransactionOutput::new(
                            0u64,
                            ScriptPublicKey::new(
                                MAX_SCRIPT_PUBLIC_KEY_VERSION,
                                ScriptVec::from_vec(vec![0u8; MAXIMUM_STANDARD_TRANSACTION_MASS as usize + 1]),
                            ),
                        )],
                        0,
                        SUBNETWORK_ID_NATIVE,
                        0,
                        vec![],
                    ),
                    1000,
                ),
                is_standard: false,
            },
            Test {
                name: "Signature script size is too large",
                mtx: new_mtx(
                    Transaction::new(
                        TX_VERSION + 1,
                        vec![TransactionInput::new(
                            dummy_prev_out,
                            vec![0u8; MAXIMUM_STANDARD_SIGNATURE_SCRIPT_SIZE as usize + 1],
                            MAX_TX_IN_SEQUENCE_NUM,
                            1,
                        )],
                        vec![dummy_tx_out.clone()],
                        0,
                        SUBNETWORK_ID_NATIVE,
                        0,
                        vec![],
                    ),
                    1000,
                ),
                is_standard: false,
            },
            Test {
                name: "Valid but non standard public key script",
                mtx: new_mtx(
                    Transaction::new(
                        TX_VERSION,
                        vec![dummy_tx_input.clone()],
                        vec![TransactionOutput::new(
                            SOMPI_PER_KASPA,
                            ScriptPublicKey::new(
                                MAX_SCRIPT_PUBLIC_KEY_VERSION,
                                ScriptBuilder::new().add_op(OpTrue).unwrap().script().into(),
                            ),
                        )],
                        0,
                        SUBNETWORK_ID_NATIVE,
                        0,
                        vec![],
                    ),
                    1000,
                ),
                is_standard: false,
            },
            Test {
                name: "Dust output",
                mtx: new_mtx(
                    Transaction::new(
                        TX_VERSION,
                        vec![dummy_tx_input.clone()],
                        vec![TransactionOutput::new(0, dummy_tx_out.script_public_key)],
                        0,
                        SUBNETWORK_ID_NATIVE,
                        0,
                        vec![],
                    ),
                    1000,
                ),
                is_standard: false,
            },
            Test {
                name: "Null-data transaction",
                mtx: new_mtx(
                    Transaction::new(
                        TX_VERSION,
                        vec![dummy_tx_input],
                        vec![TransactionOutput::new(
                            SOMPI_PER_KASPA,
                            ScriptPublicKey::new(
                                MAX_SCRIPT_PUBLIC_KEY_VERSION,
                                ScriptBuilder::new().add_op(OpReturn).unwrap().script().into(),
                            ),
                        )],
                        0,
                        SUBNETWORK_ID_NATIVE,
                        0,
                        vec![],
                    ),
                    1000,
                ),
                is_standard: false,
            },
        ];

        for test in tests {
            for net in NetworkType::iter() {
                let params: Params = net.into();
                let mut config = Config::build_default(params.target_time_per_block(), false, params.max_block_mass);
                config.stealth_only_inputs = false;
                config.stealth_only_outputs = false;
                let counters = Arc::new(MiningCounters::default());
                let mempool = Mempool::new(Arc::new(config), counters);

                // Ensure standard-ness is as expected.
                println!("test_check_transaction_standard_in_isolation test '{}' ", test.name);
                let res = mempool.check_transaction_standard_in_isolation(&test.mtx);
                if res.is_ok() && test.is_standard {
                    // Test passes since function returned standard for a
                    // transaction which is intended to be standard.
                    continue;
                }
                if res.is_ok() && !test.is_standard {
                    println!("test_check_transaction_standard_in_isolation ({}): standard when it should not be", test.name);
                }
                if res.is_err() && test.is_standard {
                    println!(
                        "test_check_transaction_standard_in_isolation ({}): nonstandard when it should not be: {:?}",
                        test.name, res
                    );
                }
                assert_eq!(res.is_ok(), test.is_standard, "ensuring transaction standard-ness is as expected");
            }
        }
    }

    #[test]
    fn test_stealth_only_outputs_policy_rejects_non_stealth() {
        let dummy_prev_out = TransactionOutpoint::new(kaspa_hashes::Hash::from_u64_word(1), 1);
        let dummy_sig_script = vec![0u8; 65];
        let dummy_tx_input = TransactionInput::new(dummy_prev_out, dummy_sig_script, MAX_TX_IN_SEQUENCE_NUM, 1);
        let addr_hash = vec![1u8; 32];
        let addr = Address::new(Prefix::Testnet, Version::PubKey, &addr_hash);
        let dummy_script_public_key = pay_to_address_script(&addr).expect("dummy address spk");
        let dummy_tx_out = TransactionOutput::new(SOMPI_PER_KASPA, dummy_script_public_key);

        let mut mtx = MutableTransaction::from_tx(Transaction::new(
            TX_VERSION,
            vec![dummy_tx_input],
            vec![dummy_tx_out],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        ));
        mtx.calculated_non_contextual_masses = Some(NonContextualMasses::new(1000, 1000));

        let params: Params = NetworkType::Testnet.into();
        let mut config = Config::build_default(params.target_time_per_block(), false, params.max_block_mass);
        config.stealth_only_inputs = true;
        config.stealth_only_outputs = true;
        let counters = Arc::new(MiningCounters::default());
        let mempool = Mempool::new(Arc::new(config), counters);

        let res = mempool.check_transaction_standard_in_isolation(&mtx);
        assert!(
            matches!(res, Err(NonStandardError::RejectNonStealthOutput(_, _))),
            "expected non-stealth output to be rejected under stealth-only policy"
        );
    }

    #[test]
    fn test_stealth_only_inputs_policy_rejects_non_stealth() {
        let dummy_prev_out = TransactionOutpoint::new(kaspa_hashes::Hash::from_u64_word(2), 0);
        let dummy_sig_script = vec![0u8; 65];
        let dummy_tx_input = TransactionInput::new(dummy_prev_out, dummy_sig_script, MAX_TX_IN_SEQUENCE_NUM, 1);

        // Legacy script in UTXO entry (version 0)
        let legacy_spk = ScriptPublicKey::new(0, ScriptVec::from_vec(vec![0u8; 35]));
        let legacy_utxo = TransactionOutput::new(1000, legacy_spk.clone());

        let tx = Arc::new(Transaction::new(TX_VERSION, vec![dummy_tx_input], vec![legacy_utxo], 0, SUBNETWORK_ID_NATIVE, 0, vec![]));
        let mut mtx = MutableTransaction::with_entries(tx, vec![UtxoEntry::new(1000, legacy_spk, 0, false)]);
        mtx.calculated_non_contextual_masses = Some(NonContextualMasses::new(1000, 1000));

        let params: Params = NetworkType::Testnet.into();
        let mut config = Config::build_default(params.target_time_per_block(), false, params.max_block_mass);
        config.stealth_only_inputs = true;
        config.stealth_only_outputs = true;
        let counters = Arc::new(MiningCounters::default());
        let mempool = Mempool::new(Arc::new(config), counters);

        let res = mempool.check_transaction_standard_in_context(&mtx);
        assert!(
            matches!(res, Err(NonStandardError::RejectNonStealthInput(_, _))),
            "expected non-stealth input to be rejected under stealth-only policy"
        );
    }
}
