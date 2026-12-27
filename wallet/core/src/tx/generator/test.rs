#![allow(clippy::inconsistent_digit_grouping)]

use crate::error::Error;
use crate::result::Result;
use crate::tx::{Fees, MassCalculator, PaymentDestination, RandomFeeSettings};
use crate::utxo::UtxoEntryReference;
use crate::{tx::PaymentOutputs, utils::kaspa_to_sompi};
use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::config::params::Params;
use kaspa_consensus_core::mass::UtxoCell;
use kaspa_consensus_core::network::{NetworkId, NetworkType};
use kaspa_consensus_core::tx::Transaction;
use kaspa_stealth::StealthSecretKey;
use rand::prelude::*;
use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;
use std::sync::Arc;
use workflow_log::style;

use super::*;

const DISPLAY_LOGS: bool = true;
const DISPLAY_EXPECTED: bool = true;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sompi(u64);

#[derive(Clone, Copy)]
struct Kaspa(f64);

impl Debug for Kaspa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sompi: Sompi = self.into();
        write!(f, "{}", sompi.0)
    }
}

impl From<Kaspa> for Sompi {
    fn from(kaspa: Kaspa) -> Self {
        Sompi(kaspa_to_sompi(kaspa.0))
    }
}

impl From<&Kaspa> for Sompi {
    fn from(kaspa: &Kaspa) -> Self {
        Sompi(kaspa_to_sompi(kaspa.0))
    }
}

#[derive(Debug)]
enum FeesExpected {
    None,
    Sender(u64),
    Receiver(u64),
}

impl FeesExpected {
    fn sender<T: Into<Sompi>>(v: T) -> Self {
        let sompi: Sompi = v.into();
        FeesExpected::Sender(sompi.0)
    }
    fn receiver<T: Into<Sompi>>(v: T) -> Self {
        let sompi: Sompi = v.into();
        FeesExpected::Receiver(sompi.0)
    }
}

trait PendingTransactionExtension {
    #[allow(dead_code)]
    fn tuple(self) -> (PendingTransaction, Transaction);
    fn expect<SOMPI>(self, expected: &Expected<SOMPI>) -> Self
    where
        SOMPI: Into<Sompi> + Debug + Copy;
    fn validate(self) -> Self;
    fn accumulate(self, accumulator: &mut Accumulator) -> Self;
}

impl PendingTransactionExtension for PendingTransaction {
    fn tuple(self) -> (PendingTransaction, Transaction) {
        let tx = self.transaction();
        (self, tx)
    }
    fn expect<SOMPI>(self, expected: &Expected<SOMPI>) -> Self
    where
        SOMPI: Into<Sompi> + Debug + Copy,
    {
        expect(&self, expected);
        self
    }
    fn validate(self) -> Self {
        validate(&self);
        self
    }
    fn accumulate(self, accumulator: &mut Accumulator) -> Self {
        accumulator.list.push(self.clone());
        self
    }
}

trait GeneratorSummaryExtension {
    fn check(self, accumulator: &Accumulator) -> Self;
}

impl GeneratorSummaryExtension for GeneratorSummary {
    fn check(self, accumulator: &Accumulator) -> Self {
        assert_eq!(self.number_of_generated_transactions, accumulator.list.len(), "number of generated transactions");
        assert_eq!(
            self.aggregated_utxos,
            accumulator.list.iter().map(|pt| pt.utxo_entries().len()).sum::<usize>(),
            "number of utxo entries"
        );
        let aggregated_fees = accumulator.list.iter().map(|pt| pt.fees()).sum::<u64>();
        assert_eq!(self.aggregate_fees, aggregated_fees, "aggregated fees");
        self
    }
}

trait FeesExtension {
    fn sender<T: Into<Sompi>>(v: T) -> Self;
    fn receiver<T: Into<Sompi>>(v: T) -> Self;
}

impl FeesExtension for Fees {
    fn sender<T: Into<Sompi>>(v: T) -> Self {
        let sompi: Sompi = v.into();
        Fees::SenderPays(sompi.0)
    }
    fn receiver<T: Into<Sompi>>(v: T) -> Self {
        let sompi: Sompi = v.into();
        Fees::ReceiverPays(sompi.0)
    }
}

trait GeneratorExtension {
    fn harness(self) -> Rc<Harness>;
}

impl GeneratorExtension for Generator {
    fn harness(self) -> Rc<Harness> {
        Harness::new(self)
    }
}

fn test_network_id() -> NetworkId {
    // TODO make this configurable
    NetworkId::with_suffix(NetworkType::Testnet, 10)
}

#[derive(Default)]
struct Accumulator {
    list: Vec<PendingTransaction>,
}

#[derive(Debug)]
pub(crate) struct Expected<SOMPI: Into<Sompi>> {
    is_final: bool,
    input_count: usize,
    aggregate_input_value: SOMPI,
    output_count: usize,
    priority_fees: FeesExpected,
}

fn validate(pt: &PendingTransaction) {
    let network_params = pt.generator().network_params();
    let tx = pt.transaction();

    let aggregate_input_value = pt.utxo_entries().values().map(|o| o.amount()).sum::<u64>();
    let aggregate_output_value = tx.outputs.iter().map(|o| o.value).sum::<u64>();
    assert_ne!(
        aggregate_input_value, aggregate_output_value,
        "[validate] aggregate input and output values can not be the same due to fees"
    );

    let calc = MassCalculator::new(&pt.network_type().into());
    let additional_mass = if pt.is_final() { 0 } else { network_params.additional_compound_transaction_mass() };
    let compute_mass = calc.calc_compute_mass_for_unsigned_consensus_transaction(&tx, pt.minimum_signatures());

    let utxo_entries = pt.utxo_entries().values().cloned().collect::<Vec<_>>();
    let storage_mass = calc.calc_storage_mass_for_transaction_parts(&utxo_entries, &tx.outputs).unwrap_or(u64::MAX);
    let calculated_mass = calc.combine_mass(compute_mass, storage_mass) + additional_mass;

    assert_eq!(pt.inner.mass, calculated_mass, "pending transaction mass does not match calculated mass");
}

fn expect<SOMPI>(pt: &PendingTransaction, expected: &Expected<SOMPI>)
where
    SOMPI: Into<Sompi> + Debug + Copy,
{
    let network_params = pt.generator().network_params();
    let tx = pt.transaction();

    let aggregate_input_value = pt.utxo_entries().values().map(|o| o.amount()).sum::<u64>();
    let aggregate_output_value = tx.outputs.iter().map(|o| o.value).sum::<u64>();
    assert_ne!(aggregate_input_value, aggregate_output_value, "aggregate input and output values can not be the same due to fees");
    assert_eq!(pt.is_final(), expected.is_final, "expected final transaction");

    let expected_aggregate_input_value: Sompi = expected.aggregate_input_value.into();
    assert_eq!(tx.inputs.len(), expected.input_count, "expected input count");
    assert_eq!(aggregate_input_value, expected_aggregate_input_value.0, "expected aggregate input value");
    assert_eq!(tx.outputs.len(), expected.output_count, "expected output count");

    let pt_fees = pt.fees();
    let calc = MassCalculator::new(&pt.network_type().into());
    let additional_mass = if pt.is_final() { 0 } else { network_params.additional_compound_transaction_mass() };

    let compute_mass = calc.calc_compute_mass_for_unsigned_consensus_transaction(&tx, pt.minimum_signatures());

    let utxo_entries = pt.utxo_entries().values().cloned().collect::<Vec<_>>();
    let storage_mass = calc.calc_storage_mass_for_transaction_parts(&utxo_entries, &tx.outputs).unwrap_or(u64::MAX);
    if DISPLAY_LOGS && storage_mass != 0 {
        println!("calculated storage mass: {} calculated_compute_mass: {}", storage_mass, compute_mass,);
    }

    let calculated_mass = calc.combine_mass(compute_mass, storage_mass) + additional_mass;
    let calculated_fees = calc.calc_minimum_transaction_fee_from_mass(calculated_mass);

    if storage_mass != 0 {
        println!("PT outputs: {}", tx.outputs.len());
        println!("PT storage mass: {:?}", storage_mass);
    }

    assert_eq!(pt.inner.mass, calculated_mass, "pending transaction mass does not match calculated mass");

    match expected.priority_fees {
        FeesExpected::Sender(priority_fees) => {
            let total_fees_expected = priority_fees + calculated_fees;
            assert!(
                total_fees_expected <= pt_fees,
                "[Fees SENDER] total fees expected: {} are greater than the PT fees: {}",
                total_fees_expected,
                pt_fees
            );

            // test that fee difference is below dust value as this condition can
            // occur if a dust output has been consumed to fees, resulting in
            // mismatch between calculated fees and PT fees
            let dust_disposal_fees = pt_fees - total_fees_expected;
            if !calc.is_dust(dust_disposal_fees) {
                panic!(
                    "[Fees SENDER] dust_disposal_fees test failure - pt fees: {pt_fees}  expected fees: {total_fees_expected} difference: {dust_disposal_fees}"
                );
            }

            assert_eq!(
                aggregate_input_value,
                aggregate_output_value + pt_fees,
                "aggregate input value vs total output value with fees"
            );
        }
        FeesExpected::Receiver(priority_fees) => {
            let total_fees_expected = priority_fees + calculated_fees;
            assert!(
                total_fees_expected <= pt_fees,
                "[Fees RECEIVER] total fees expected: {} is greater than PT fees: {}",
                total_fees_expected,
                pt_fees
            );

            // test that fee difference is below dust value as this condition can
            // occur if a dust output has been consumed to fees, resulting in
            // mismatch between calculated fees and PT fees
            let dust_disposal_fees = pt_fees - total_fees_expected;
            if !calc.is_dust(dust_disposal_fees) {
                panic!(
                    "[Fees RECEIVER] dust_disposal_fees test failure - pt fees: {pt_fees}  expected fees: {total_fees_expected} difference: {dust_disposal_fees}"
                );
            }

            assert_eq!(
                aggregate_input_value - pt_fees,
                aggregate_output_value,
                "aggregate input value without fees vs total output value with fees"
            );
        }
        FeesExpected::None => {
            assert!(calculated_fees <= pt_fees, "total fees expected: {} is greater than PT fees: {}", calculated_fees, pt_fees);

            // test that fee difference is below dust value as this condition can
            // occur if a dust output has been consumed to fees, resulting in
            // mismatch between calculated fees and PT fees
            let dust_disposal_fees = pt_fees - calculated_fees;
            if !calc.is_dust(dust_disposal_fees) {
                panic!(
                    "[Fees NONE] dust_disposal_fees test failure - pt fees: {pt_fees}  calculated fees: {calculated_fees} difference: {dust_disposal_fees}"
                );
            }

            let total_output_with_fees = aggregate_output_value + pt_fees;
            assert_eq!(aggregate_input_value, total_output_with_fees, "aggregate input value vs total output value with fees");
        }
    };
}

pub(crate) struct Harness {
    generator: Generator,
    accumulator: RefCell<Accumulator>,
}

impl Harness {
    pub fn new(generator: Generator) -> Rc<Self> {
        Rc::new(Harness { generator, accumulator: RefCell::new(Accumulator::default()) })
    }

    pub fn fetch<SOMPI>(self: &Rc<Self>, expected: &Expected<SOMPI>) -> Rc<Self>
    where
        SOMPI: Into<Sompi> + Debug + Copy,
    {
        if DISPLAY_LOGS {
            println!("{}", style(format!("fetch - checking transaction: {}", self.accumulator.borrow().list.len())).magenta());

            if DISPLAY_EXPECTED {
                println!("{:#?}", expected);
            }
        }
        self.generator.generate_transaction().unwrap().unwrap().accumulate(&mut self.accumulator.borrow_mut()).expect(expected);
        self.clone()
    }

    #[allow(dead_code)]
    pub fn drain<SOMPI>(self: &Rc<Self>, count: usize, expected: &Expected<SOMPI>) -> Rc<Self>
    where
        SOMPI: Into<Sompi> + Debug + Copy,
    {
        for _n in 0..count {
            if DISPLAY_LOGS {
                println!(
                    "{}",
                    style(format!("drain checking transaction: {} ({})", _n, self.accumulator.borrow().list.len())).magenta()
                );
            }
            self.generator.generate_transaction().unwrap().unwrap().accumulate(&mut self.accumulator.borrow_mut()).expect(expected);
        }
        self.clone()
    }

    #[allow(dead_code)]
    pub fn accumulate(self: &Rc<Self>, count: usize) -> Rc<Self> {
        for _n in 0..count {
            if DISPLAY_LOGS {
                println!(
                    "{}",
                    style(format!("accumulate gathering transaction: {} ({})", _n, self.accumulator.borrow().list.len())).magenta()
                );
            }
            let ptx = self.generator.generate_transaction().unwrap().unwrap();
            ptx.accumulate(&mut self.accumulator.borrow_mut());
        }
        // println!("accumulated `{}` transactions", self.accumulator.borrow().list.len());
        self.clone()
    }

    pub fn validate(self: &Rc<Self>) -> Rc<Self> {
        while let Some(pt) = self.generator.generate_transaction().unwrap() {
            pt.accumulate(&mut self.accumulator.borrow_mut()).validate();
        }
        self.clone()
    }

    pub fn finalize(self: Rc<Self>) {
        let pt = self.generator.generate_transaction().unwrap();
        if pt.is_some() {
            let mut pending = self.generator.generate_transaction().unwrap();
            let mut count = 1;
            while pending.is_some() {
                count += 1;
                pending = self.generator.generate_transaction().unwrap();
            }

            panic!("received extra `{}` unexpected transactions", count);
        }
        let summary = self.generator.summary();
        if DISPLAY_LOGS {
            println!("{:#?}", summary);
        }
        summary.check(&self.accumulator.borrow());
    }

    pub fn insufficient_funds(self: Rc<Self>) {
        match &self.generator.generate_transaction() {
            Ok(_pt) => {
                panic!("expected insufficient funds, instead received a transaction");
            }
            Err(err) => {
                assert!(matches!(&err, Error::InsufficientFunds { .. }), "expecting insufficient funds error, received: {:?}", err);
            }
        }
    }
}

pub(crate) fn generator<T, F>(
    network_id: NetworkId,
    head: &[f64],
    tail: &[f64],
    fee_rate: Option<f64>,
    fees: Fees,
    outputs: &[(F, T)],
) -> Result<Generator>
where
    T: Into<Sompi> + Clone,
    F: FnOnce(NetworkType) -> Address + Clone,
{
    let outputs = outputs
        .iter()
        .map(|(address, amount)| {
            let sompi: Sompi = (*amount).clone().into();
            (address.clone()(network_id.into()), sompi.0)
        })
        .collect::<Vec<_>>();
    make_generator(network_id, head, tail, fee_rate, fees, change_address, PaymentOutputs::from(outputs.as_slice()).into())
}

pub(crate) fn make_generator<F>(
    network_id: NetworkId,
    head: &[f64],
    tail: &[f64],
    fee_rate: Option<f64>,
    fees: Fees,
    change_address: F,
    final_transaction_destination: PaymentDestination,
) -> Result<Generator>
where
    F: FnOnce(NetworkType) -> Address,
{
    let mut values = head.to_vec();
    values.extend(tail);

    let utxo_entries: Vec<UtxoEntryReference> = values.into_iter().map(kaspa_to_sompi).map(UtxoEntryReference::simulated).collect();
    let multiplexer = None;
    let sig_op_count = 1;
    let minimum_signatures = 1;
    let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> = Box::new(utxo_entries.into_iter());
    let priority_utxo_entries = None;
    let source_utxo_context = None;
    let destination_utxo_context = None;
    let final_priority_fee = fees;
    let final_transaction_payload = None;
    let change_address = change_address(network_id.into());

    let settings = GeneratorSettings {
        network_id,
        multiplexer,
        sig_op_count,
        minimum_signatures,
        change_address,
        utxo_iterator,
        source_utxo_context,
        priority_utxo_entries,
        destination_utxo_context,
        fee_rate,
        final_transaction_priority_fee: final_priority_fee,
        final_transaction_destination,
        final_transaction_outputs: None,
        final_transaction_payload,
        stealth_change_creator: None,
        random_fee_settings: RandomFeeSettings::default(),
        include_delegation_id: true,
    };

    Generator::try_new(settings, None, None)
}

fn make_generator_with_randomization(random_fee_settings: RandomFeeSettings, priority_fee: Fees) -> Result<Generator> {
    let network_id = test_network_id();
    let network_type = NetworkType::from(network_id);
    let change_address = change_address(network_type);
    let utxo_entries = vec![UtxoEntryReference::simulated(kaspa_to_sompi(5.0))];
    let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> = Box::new(utxo_entries.into_iter());
    let payment_address = output_address(network_type);
    let outputs = PaymentOutputs::from([(payment_address, kaspa_to_sompi(2.0))].as_slice());

    let settings = GeneratorSettings {
        network_id,
        multiplexer: None,
        sig_op_count: 1,
        minimum_signatures: 1,
        change_address,
        utxo_iterator,
        source_utxo_context: None,
        priority_utxo_entries: None,
        destination_utxo_context: None,
        fee_rate: None,
        final_transaction_priority_fee: priority_fee,
        final_transaction_destination: PaymentDestination::PaymentOutputs(outputs),
        final_transaction_outputs: None,
        final_transaction_payload: None,
        stealth_change_creator: None,
        random_fee_settings,
        include_delegation_id: true,
    };

    Generator::try_new(settings, None, None)
}

#[test]
fn test_generator_include_delegation_id_toggle() -> Result<()> {
    fn base_settings(include: bool) -> GeneratorSettings {
        let network_id = test_network_id();
        let network_type = NetworkType::from(network_id);
        let change_address = change_address(network_type);
        let utxo_entries = vec![UtxoEntryReference::simulated(kaspa_to_sompi(5.0))];
        let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> = Box::new(utxo_entries.into_iter());
        let payment_address = output_address(network_type);
        let outputs = PaymentOutputs::from([(payment_address, kaspa_to_sompi(2.0))].as_slice());

        GeneratorSettings {
            network_id,
            multiplexer: None,
            sig_op_count: 1,
            minimum_signatures: 1,
            change_address,
            utxo_iterator,
            source_utxo_context: None,
            priority_utxo_entries: None,
            destination_utxo_context: None,
            fee_rate: None,
            final_transaction_priority_fee: Fees::SenderPays(0),
            final_transaction_destination: PaymentDestination::PaymentOutputs(outputs),
            final_transaction_outputs: None,
            final_transaction_payload: None,
            stealth_change_creator: None,
            random_fee_settings: RandomFeeSettings::default(),
            include_delegation_id: include,
        }
    }

    let generator = Generator::try_new(base_settings(true), None, None)?;
    assert!(generator.include_delegation_id());

    let toggled = Generator::try_new(base_settings(true).with_include_delegation_id(false), None, None)?;
    assert!(!toggled.include_delegation_id());

    Ok(())
}

pub(crate) fn change_address(network_type: NetworkType) -> Address {
    match network_type {
        NetworkType::Mainnet => Address::try_from("kaspa:qpauqsvk7yf9unexwmxsnmg547mhyga37csh0kj53q6xxgl24ydxjsgzthw5j").unwrap(),
        NetworkType::Testnet => Address::try_from("kaspatest:qqz22l98sf8jun72rwh5rqe2tm8lhwtdxdmynrz4ypwak427qed5juktjt7ju").unwrap(),
        _ => unreachable!("network type not supported"),
    }
}

pub(crate) fn output_address(network_type: NetworkType) -> Address {
    match network_type {
        NetworkType::Mainnet => Address::try_from("kaspa:qrd9efkvg3pg34sgp6ztwyv3r569qlc43wa5w8nfs302532dzj47knu04aftm").unwrap(),
        NetworkType::Testnet => Address::try_from("kaspatest:qqrewmx4gpuekvk8grenkvj2hp7xt0c35rxgq383f6gy223c4ud5s58ptm6er").unwrap(),
        _ => unreachable!("network type not supported"),
    }
}

#[test]
fn test_generator_empty_utxo_noop() -> Result<()> {
    let generator = make_generator(test_network_id(), &[], &[], None, Fees::None, change_address, PaymentDestination::Change).unwrap();
    let tx = generator.generate_transaction().unwrap();
    assert!(tx.is_none());
    Ok(())
}

#[test]
fn test_generator_sweep_single_utxo_noop() -> Result<()> {
    let generator = make_generator(test_network_id(), &[10.0], &[], None, Fees::None, change_address, PaymentDestination::Change)
        .expect("single UTXO input: generator");
    let tx = generator.generate_transaction().unwrap();
    assert!(tx.is_none());
    Ok(())
}

#[test]
fn test_generator_sweep_two_utxos() -> Result<()> {
    make_generator(test_network_id(), &[10.0, 10.0], &[], None, Fees::None, change_address, PaymentDestination::Change)
        .expect("merge 2 UTXOs without fees: generator")
        .harness()
        .fetch(&Expected {
            is_final: true,
            input_count: 2,
            aggregate_input_value: Kaspa(20.0),
            output_count: 1,
            priority_fees: FeesExpected::None,
        })
        .finalize();
    Ok(())
}

#[test]
fn test_generator_relay_must_reduce_utxo_count() -> Result<()> {
    let settings = |sig_op_count, input_count| {
        let network = test_network_id();
        let entries = (0..input_count).map(|_| UtxoEntryReference::simulated(kaspa_to_sompi(10.0)));
        GeneratorSettings::try_new_with_iterator(
            network,
            Box::new(entries),
            None,
            change_address(network.into()),
            sig_op_count,
            1,
            PaymentDestination::Change,
            None,
            Fees::None,
            None,
            None,
            None,
        )
    };

    // These settings fit one input per relay. Fail before emitting any relay.
    let generator = Generator::try_new(settings(75, 2)?, None, None)?;
    assert!(matches!(generator.generate_transaction(), Err(Error::GeneratorTransactionIsTooHeavy)));
    assert_eq!(generator.summary().number_of_generated_transactions, 0);
    assert!(generator.generate_transaction()?.is_none());

    // Two inputs fit per relay here. The last input can use a separate edge
    // because the first relay has already consolidated the stage.
    let generator = Generator::try_new(settings(50, 3)?, None, None)?;
    let transactions = generator.iter().collect::<Result<Vec<_>>>()?;
    assert_eq!(transactions.len(), 3);
    assert!(transactions[0].inner.kind.is_stage_node());
    assert!(transactions[1].inner.kind.is_stage_edge());
    assert_eq!(transactions[1].transaction().inputs.len(), 1);
    assert!(transactions[2].is_final());

    // A single input can fund the payment directly. If a payload makes the
    // final transaction too heavy, a standalone edge cannot make progress.
    for payload_size in [0, 45_000] {
        let mut payment = settings(75, 1)?;
        payment.final_transaction_destination =
            PaymentOutputs::from([(output_address(payment.network_id.into()), kaspa_to_sompi(5.0))].as_slice()).into();
        payment.final_transaction_priority_fee = Fees::SenderPays(0);
        payment.final_transaction_payload = Some(vec![0; payload_size]);
        let generator = Generator::try_new(payment, None, None)?;
        if payload_size == 0 {
            assert!(generator.generate_transaction()?.unwrap().is_final());
        } else {
            assert!(matches!(generator.generate_transaction(), Err(Error::GeneratorTransactionIsTooHeavy)));
            assert_eq!(generator.summary().number_of_generated_transactions, 0);
            assert!(generator.generate_transaction()?.is_none());
        }
    }
    Ok(())
}

#[test]
fn test_generator_sweep_two_utxos_with_priority_fees_rejection() -> Result<()> {
    let generator = make_generator(
        test_network_id(),
        &[10.0, 10.0],
        &[],
        None,
        Fees::sender(Kaspa(5.0)),
        change_address,
        PaymentDestination::Change,
    );
    match generator {
        Err(Error::GeneratorFeesInSweepTransaction) => {}
        _ => panic!("merge 2 UTXOs with fees must fail generator creation"),
    }
    Ok(())
}

#[test]
fn test_generator_compound_200k_10kas_transactions() -> Result<()> {
    generator(
        test_network_id(),
        &[10.0; 200_000],
        &[],
        None,
        Fees::sender(Kaspa(5.0)),
        [(output_address, Kaspa(190_000.0))].as_slice(),
    )
    .unwrap()
    .harness()
    .validate()
    .finalize();

    Ok(())
}

#[test]
fn test_generator_fee_rate_compound_200k_10kas_transactions() -> Result<()> {
    generator(
        test_network_id(),
        &[10.0; 200_000],
        &[],
        Some(100.0),
        Fees::sender(Sompi(0)),
        [(output_address, Kaspa(190_000.0))].as_slice(),
    )
    .unwrap()
    .harness()
    .validate()
    .finalize();

    Ok(())
}

#[test]
fn test_generator_compound_100k_random_transactions() -> Result<()> {
    let mut rng = StdRng::seed_from_u64(0);
    let inputs: Vec<f64> = (0..100_000).map(|_| rng.gen_range(0.001..10.0)).collect();
    let total = inputs.iter().sum::<f64>();
    let outputs = [(output_address, Kaspa(total - 10.0))];
    generator(test_network_id(), &inputs, &[], None, Fees::sender(Kaspa(5.0)), outputs.as_slice())
        .unwrap()
        .harness()
        .validate()
        .finalize();

    Ok(())
}

#[test]
fn test_generator_random_outputs() -> Result<()> {
    let mut rng = StdRng::seed_from_u64(0);
    let outputs: Vec<f64> = (0..30).map(|_| rng.gen_range(1.0..10.0)).collect();
    let total = outputs.iter().sum::<f64>();
    let outputs: Vec<_> = outputs.into_iter().map(|v| (output_address, Kaspa(v))).collect();

    generator(test_network_id(), &[total + 100.0], &[], None, Fees::sender(Kaspa(5.0)), outputs.as_slice())
        .unwrap()
        .harness()
        .validate()
        .finalize();

    Ok(())
}

#[test]
fn test_generator_dust_1_1() -> Result<()> {
    generator(
        test_network_id(),
        &[10.0; 20],
        &[],
        None,
        Fees::sender(Kaspa(5.0)),
        [(output_address, Kaspa(1.0)), (output_address, Kaspa(1.0))].as_slice(),
    )
    .unwrap()
    .harness()
    .fetch(&Expected {
        is_final: true,
        input_count: 4,
        aggregate_input_value: Kaspa(40.0),
        output_count: 3,
        priority_fees: FeesExpected::sender(Kaspa(5.0)),
    })
    .finalize();

    Ok(())
}

#[test]
fn test_generator_inputs_2_outputs_2_fees_exclude() -> Result<()> {
    generator(
        test_network_id(),
        &[10.0; 2],
        &[],
        None,
        Fees::sender(Kaspa(5.0)),
        [(output_address, Kaspa(10.0)), (output_address, Kaspa(1.0))].as_slice(),
    )
    .unwrap()
    .harness()
    .fetch(&Expected {
        is_final: true,
        input_count: 2,
        aggregate_input_value: Kaspa(20.0),
        output_count: 3,
        priority_fees: FeesExpected::sender(Kaspa(5.0)),
    })
    .finalize();

    Ok(())
}

#[test]
fn test_generator_inputs_100_outputs_1_fees_exclude_success() -> Result<()> {
    // With new mass parameters (mass_per_sig_op: 800, mass_per_script_pub_key_byte: 2),
    // all 100 inputs fit in a single transaction
    generator(test_network_id(), &[10.0; 100], &[], None, Fees::sender(Kaspa(0.0)), [(output_address, Kaspa(990.0))].as_slice())
        .unwrap()
        .harness()
        .fetch(&Expected {
            is_final: true,
            input_count: 100,
            aggregate_input_value: Kaspa(1000.0),
            output_count: 2,
            priority_fees: FeesExpected::sender(Kaspa(0.0)),
        })
        .finalize();

    Ok(())
}

#[test]
fn test_generator_inputs_100_outputs_1_fees_include_success() -> Result<()> {
    // With new mass parameters, all 100 inputs fit in a single transaction
    generator(test_network_id(), &[1.0; 100], &[], None, Fees::receiver(Kaspa(5.0)), [(output_address, Kaspa(100.0))].as_slice())
        .unwrap()
        .harness()
        .fetch(&Expected {
            is_final: true,
            input_count: 100,
            aggregate_input_value: Kaspa(100.0),
            output_count: 1,
            priority_fees: FeesExpected::receiver(Kaspa(5.0)),
        })
        .finalize();

    Ok(())
}

#[test]
fn test_generator_receiver_pays_tiny_output_does_not_underflow() -> Result<()> {
    // Regression: receiver-pays fee adjustment must not underflow when the destination amount is smaller than the computed fees.
    generator(test_network_id(), &[10.0], &[], None, Fees::receiver(Kaspa(5.0)), [(output_address, Kaspa(1.0))].as_slice())
        .unwrap()
        .harness()
        .insufficient_funds();

    Ok(())
}

#[test]
fn test_generator_receiver_pays_requires_at_least_one_output() -> Result<()> {
    let network_id = test_network_id();
    let network_type = NetworkType::from(network_id);
    let change_address = change_address(network_type);
    let utxo_entries = vec![UtxoEntryReference::simulated(kaspa_to_sompi(1.0))];
    let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> = Box::new(utxo_entries.into_iter());

    let settings = GeneratorSettings {
        network_id,
        multiplexer: None,
        sig_op_count: 1,
        minimum_signatures: 1,
        change_address,
        utxo_iterator,
        source_utxo_context: None,
        priority_utxo_entries: None,
        destination_utxo_context: None,
        fee_rate: None,
        final_transaction_priority_fee: Fees::ReceiverPays(0),
        final_transaction_destination: PaymentDestination::PaymentOutputs(PaymentOutputs { outputs: vec![] }),
        final_transaction_outputs: None,
        final_transaction_payload: None,
        stealth_change_creator: None,
        random_fee_settings: RandomFeeSettings::default(),
        include_delegation_id: true,
    };

    let err = match Generator::try_new(settings, None, None) {
        Ok(_) => panic!("receiver-pays without outputs must be rejected"),
        Err(err) => err,
    };
    assert!(matches!(err, Error::GeneratorIncludeFeesRequiresOneOutput));
    Ok(())
}

#[test]
fn test_generator_final_transaction_outputs_override_supports_raw_outputs() -> Result<()> {
    use kaspa_consensus_core::tx::{ScriptPublicKey, ScriptVec};
    use kaspa_txscript::STEALTH_SCRIPT_VERSION;

    let network_id = test_network_id();
    let network_type = NetworkType::from(network_id);
    let change_address = change_address(network_type);

    // Provide enough funds for the two outputs + fees.
    let utxo_entries = vec![UtxoEntryReference::simulated(kaspa_to_sompi(10.0))];
    let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> = Box::new(utxo_entries.into_iter());

    // Regular output (version 0 script).
    let regular_address = output_address(network_type);
    let regular_spk = kaspa_txscript::pay_to_address_script(&regular_address).map_err(|e| Error::Custom(e.to_string()))?;
    let regular_output = kaspa_consensus_core::tx::TransactionOutput::new(kaspa_to_sompi(1.0), regular_spk);

    // Stealth-like raw output (version 16 + 66-byte script).
    let stealth_spk = ScriptPublicKey::new(STEALTH_SCRIPT_VERSION, ScriptVec::from_slice(&[0u8; 66]));
    let stealth_output = kaspa_consensus_core::tx::TransactionOutput::new(kaspa_to_sompi(2.0), stealth_spk);

    let settings = GeneratorSettings {
        network_id,
        multiplexer: None,
        sig_op_count: 1,
        minimum_signatures: 1,
        change_address,
        utxo_iterator,
        source_utxo_context: None,
        priority_utxo_entries: None,
        destination_utxo_context: None,
        fee_rate: None,
        final_transaction_priority_fee: Fees::SenderPays(0),
        // Destination is ignored when final_transaction_outputs is set.
        final_transaction_destination: PaymentDestination::PaymentOutputs(PaymentOutputs { outputs: vec![] }),
        final_transaction_outputs: Some(vec![regular_output, stealth_output]),
        final_transaction_payload: None,
        stealth_change_creator: None,
        random_fee_settings: RandomFeeSettings::default(),
        include_delegation_id: true,
    };

    let generator = Generator::try_new(settings, None, None)?;
    let pending_tx = generator.generate_transaction()?.expect("transaction expected");
    assert!(pending_tx.is_final());

    let tx = pending_tx.transaction();
    let versions: Vec<u16> = tx.outputs.iter().map(|o| o.script_public_key.version()).collect();
    assert!(versions.contains(&0), "must contain a regular scriptPublicKey version 0 output");
    assert!(versions.contains(&STEALTH_SCRIPT_VERSION), "must contain a stealth scriptPublicKey version 16 output");

    Ok(())
}

#[test]
fn test_generator_inputs_100_outputs_1_fees_exclude_insufficient_funds() -> Result<()> {
    // With new mass parameters, all 100 inputs fit in a single transaction
    // but 1000 KAS output + 5 KAS fees > 1000 KAS available
    generator(test_network_id(), &[10.0; 100], &[], None, Fees::sender(Kaspa(5.0)), [(output_address, Kaspa(1000.0))].as_slice())
        .unwrap()
        .harness()
        .insufficient_funds();

    Ok(())
}

#[test]
fn test_generator_inputs_1k_outputs_2_fees_exclude() -> Result<()> {
    // With new mass parameters (108 inputs per stage instead of 88):
    // 1000 inputs / 108 ≈ 9.26 stages
    // Using validate() to handle dynamic stage counts
    generator(test_network_id(), &[10.0; 1_000], &[], None, Fees::sender(Kaspa(5.0)), [(output_address, Kaspa(9_000.0))].as_slice())
        .unwrap()
        .harness()
        .validate()
        .finalize();

    Ok(())
}

#[test]
fn test_generator_inputs_32k_outputs_2_fees_exclude() -> Result<()> {
    // With new mass parameters, fewer stages needed (~303 instead of 379)
    // Using validate() for robustness
    let f = 130.0;
    generator(
        test_network_id(),
        &[f; 32_747],
        &[],
        None,
        Fees::sender(Kaspa(10_000.0)),
        [(output_address, Kaspa(f * 32_747.0 - 10_001.0))].as_slice(),
    )
    .unwrap()
    .harness()
    .validate()
    .finalize();
    Ok(())
}

#[test]
fn test_generator_inputs_250k_outputs_2_sweep() -> Result<()> {
    // With new mass parameters, fewer stages needed (~2315 instead of 2875)
    // Using validate() for robustness
    let f = 130.0;
    let head = vec![f; 250_000];
    let generator = make_generator(test_network_id(), &head, &[], None, Fees::None, change_address, PaymentDestination::Change);
    generator.unwrap().harness().validate().finalize();
    Ok(())
}

#[test]
fn test_generator_fan_out_1() -> Result<()> {
    use kaspa_consensus_core::mass::calc_storage_mass;

    let network_id = test_network_id();
    let consensus_params = Params::from(network_id);

    let storage_mass = calc_storage_mass(
        false,
        [UtxoCell::new(1, 100000000), UtxoCell::new(1, 8723579967)].into_iter(),
        [UtxoCell::new(1, 20000000), UtxoCell::new(1, 25000000), UtxoCell::new(1, 31000000)].into_iter(),
        consensus_params.storage_mass_parameter,
    );

    println!("storage_mass: {:?}", storage_mass);

    // generator(test_network_id(), &[
    //     1.00000000,
    //     87.23579967,
    // ], &[], None, Fees::sender(Kaspa(1.0)), [
    //     (output_address, Kaspa(0.20000000)),
    //     (output_address, Kaspa(0.25000000)),
    //     (output_address, Kaspa(0.21000000)),
    // ].as_slice())
    //     .unwrap()
    //     .harness()
    //     // .accumulate(1)
    //     .fetch(&Expected {
    //         is_final: true,
    //         input_count: 2,
    //         aggregate_input_value: Kaspa(1.00000000 + 87.23579967),
    //         output_count: 4,
    //         priority_fees: FeesExpected::receiver(Kaspa(1.0)),
    //         // priority_fees: FeesExpected::None,
    //     })
    //     .finalize();

    Ok(())
}

#[test]
fn test_fee_randomization_disabled() -> Result<()> {
    let generator = make_generator_with_randomization(RandomFeeSettings::default(), Fees::SenderPays(1_000))?;
    for transaction in generator.iter() {
        transaction?;
    }
    let summary = generator.summary();
    assert_eq!(summary.random_fee_offset, 0);
    Ok(())
}

#[test]
fn test_fee_randomization_fixed_offset() -> Result<()> {
    let settings = RandomFeeSettings { enabled: true, min_sompi: 777, max_sompi: 777 };
    let generator = make_generator_with_randomization(settings, Fees::SenderPays(1_000))?;
    for transaction in generator.iter() {
        transaction?;
    }
    let summary = generator.summary();
    assert_eq!(summary.random_fee_offset, 777);
    Ok(())
}

#[test]
fn test_fee_randomization_rejects_priority_fee_overflow() {
    let settings = RandomFeeSettings { enabled: true, min_sompi: 1, max_sompi: 1 };
    assert!(make_generator_with_randomization(settings, Fees::SenderPays(u64::MAX)).is_err());
    assert!(make_generator_with_randomization(settings, Fees::ReceiverPays(u64::MAX)).is_err());
}

#[test]
fn test_fee_randomization_within_range() -> Result<()> {
    let settings = RandomFeeSettings { enabled: true, min_sompi: 100, max_sompi: 300 };
    for _ in 0..5 {
        let generator = make_generator_with_randomization(settings, Fees::SenderPays(1_000))?;
        for transaction in generator.iter() {
            transaction?;
        }
        let summary = generator.summary();
        assert!(
            summary.random_fee_offset >= 100 && summary.random_fee_offset <= 300,
            "offset {} outside of range",
            summary.random_fee_offset
        );
    }
    Ok(())
}

#[test]
fn test_generator_requires_stealth_change_creator() {
    let network_id = test_network_id();
    let network_type = NetworkType::from(network_id);
    let (change_address, _, _) = new_stealth_change_address(network_type);
    let utxo_entries = vec![UtxoEntryReference::simulated(kaspa_to_sompi(5.0))];
    let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> = Box::new(utxo_entries.into_iter());
    let payment_address = output_address(network_type);
    let outputs = PaymentOutputs::from([(payment_address, kaspa_to_sompi(1.0))].as_slice());

    let settings = GeneratorSettings {
        network_id,
        multiplexer: None,
        sig_op_count: 1,
        minimum_signatures: 1,
        change_address,
        utxo_iterator,
        source_utxo_context: None,
        priority_utxo_entries: None,
        destination_utxo_context: None,
        fee_rate: None,
        final_transaction_priority_fee: Fees::SenderPays(0),
        final_transaction_destination: PaymentDestination::PaymentOutputs(outputs),
        final_transaction_outputs: None,
        final_transaction_payload: None,
        stealth_change_creator: None,
        random_fee_settings: RandomFeeSettings::default(),
        include_delegation_id: true,
    };

    match Generator::try_new(settings, None, None) {
        Err(Error::StealthChangeCreatorRequired) => {}
        Ok(_) => panic!("expected stealth change creator error, got Ok"),
        Err(e) => panic!("expected stealth change creator error, got {:?}", e),
    }
}

#[test]
fn test_generator_produces_stealth_change_metadata() -> Result<()> {
    let network_id = test_network_id();
    let network_type = NetworkType::from(network_id);
    let (change_address, keys, stealth_address) = new_stealth_change_address(network_type);
    let creator: DynStealthChangeCreator = Arc::new(StealthChangeCreatorImpl::new(stealth_address, keys.spend_secret()));

    let utxo_entries = vec![UtxoEntryReference::simulated(kaspa_to_sompi(3.0)), UtxoEntryReference::simulated(kaspa_to_sompi(2.0))];
    let utxo_iterator: Box<dyn Iterator<Item = UtxoEntryReference> + Send + Sync + 'static> = Box::new(utxo_entries.into_iter());
    let payment_address = output_address(network_type);
    let outputs = PaymentOutputs::from([(payment_address, kaspa_to_sompi(2.0))].as_slice());

    let settings = GeneratorSettings {
        network_id,
        multiplexer: None,
        sig_op_count: 1,
        minimum_signatures: 1,
        change_address,
        utxo_iterator,
        source_utxo_context: None,
        priority_utxo_entries: None,
        destination_utxo_context: None,
        fee_rate: None,
        final_transaction_priority_fee: Fees::SenderPays(0),
        final_transaction_destination: PaymentDestination::PaymentOutputs(outputs),
        final_transaction_outputs: None,
        final_transaction_payload: None,
        stealth_change_creator: Some(creator),
        random_fee_settings: RandomFeeSettings::default(),
        include_delegation_id: true,
    };

    let generator = Generator::try_new(settings, None, None)?;
    let pending_tx = generator.generate_transaction()?.expect("transaction expected");
    assert!(pending_tx.is_final());

    let change_index = pending_tx.change_output_index().expect("change index");
    let pending_change = pending_tx.stealth_change().expect("stealth metadata missing");
    assert_eq!(pending_change.output_index, change_index);

    let cloned = pending_tx.clone();
    assert!(cloned.take_stealth_change().is_some());
    assert!(cloned.take_stealth_change().is_none());

    Ok(())
}

fn new_stealth_change_address(network_type: NetworkType) -> (Address, StealthSecretKey, kaspa_stealth::StealthAddress) {
    let keys = StealthSecretKey::generate().unwrap();
    let stealth_address = keys.to_address();
    let prefix = match network_type {
        NetworkType::Mainnet => Prefix::StealthMainnet,
        _ => Prefix::StealthTestnet,
    };
    let address = Address::new(prefix, Version::Stealth, &stealth_address.to_bytes());
    (address, keys, stealth_address)
}
