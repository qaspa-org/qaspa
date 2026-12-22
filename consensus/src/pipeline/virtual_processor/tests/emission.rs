//! D07 experiment: the inherited reward mechanism with the proposed Mainnet curve.
//!
//! Every block is priced by its own DAA score, exactly as in the inherited code; only the
//! formula differs. Test code only: no network, profile or parameter selects this schedule.
//!
//! Why the total stays bounded. Along any selected chain the number of subsidized sources
//! merged by a chain block equals its DAA score increment, so paid sources and nominal slots
//! match one to one. Only prices can differ. If every paid source's score lies within `lag`
//! below and `lead` above its slot, the sum is at most that of a sliding maximum. For a curve
//! that rises once and then never rises again this gives, over the whole history,
//!
//!     paid <= nominal + (lag + lead) * peak
//!
//! `cap_margin_without_a_reserve` compares that excess with what the rounded-down curve never issues.

use super::*;
use crate::model::stores::{daa::DaaStoreReader, headers::HeaderStoreReader};
use crate::processes::coinbase::TestSchedule;
use crate::processes::slow_start_schedule::{SLOW_START_CAP, slot_subsidy};
use std::collections::HashSet;

/// Slots per nominal month: 2,629,800 seconds at 10 blocks per second.
const T: u64 = 26_298_000;
const PERIOD: u64 = 23 * T;

/// Per-slot rate of the proposed curve, rounded down (the inherited table rounds up).
fn rate(slot: u64) -> u64 {
    let (cap, t, i) = (SLOW_START_CAP as u128, T as u128, slot as u128);
    let value = if slot < 6 * T {
        cap * (3 * t + 2 * i) / (12_621 * t * t)
    } else {
        let n = (slot / PERIOD) as u128;
        let (k, d) = if slot < 276 * T { (4255, 4207) } else { (1, 1) };
        cap * 36 * k / (d * PERIOD as u128 * (n + 36) * (n + 37))
    };
    value as u64
}

const PEAK_SLOT: u64 = 6 * T;

/// The inherited genesis used by the fixture starts at a historical DAA score; the first slot is 0.
const BASE: u64 = MAINNET_PARAMS.genesis.daa_score;

#[test]
fn rate_is_the_rounded_down_reference_curve() {
    for month in [0, 1, 3, 6, 23, 46, 253, 276, 299, 828, 23_000] {
        for slot in (month * T).saturating_sub(3)..month * T + 3 {
            let exact = slot_subsidy(slot, T).unwrap();
            // Never above the reference: the ramp also rises inside a slot, by less than two units.
            assert!((rate(slot)..=rate(slot) + 2).contains(&exact), "slot {slot}: {exact} vs {}", rate(slot));
        }
    }
    assert_eq!([rate(0), rate(PEAK_SLOT), rate(PERIOD)], [62_366_856, 311_834_284, 295_421_953]);
    assert!(rate(PEAK_SLOT - 1) <= rate(PEAK_SLOT));
}

#[test]
fn cap_margin_without_a_reserve() {
    let peak = rate(PEAK_SLOT) as u128;
    let cap = SLOW_START_CAP as u128;
    // Upper bound of the ramp: its exact integral, V(6) = C * 6 * 9 / 12621.
    let mut issued = cap * 54 / 12_621 + 17 * T as u128 * peak;
    let mut at = std::collections::HashMap::new();
    let mut n = 1u64;
    while rate(n * PERIOD) > 0 {
        assert!(rate(n * PERIOD) <= rate((n - 1) * PERIOD + 6 * T), "must never rise after the ramp");
        issued += (PERIOD * rate(n * PERIOD)) as u128;
        n += 1;
        at.insert(n, cap - issued);
    }
    // Rounding down ends issuance by itself, below the cap.
    assert_eq!(n, 640_805);
    let margin = cap - issued;
    assert_eq!(margin / 100_000_000, 5_660_493);
    // Tolerated lag + lead, in slots, for all of history: about 50 hours at 10 blocks per second.
    assert_eq!(margin / peak, 1_815_224);

    // Harsh structural figure: 248-block mergesets on every chain block down to the merge depth.
    let bps = &MAINNET_PARAMS.blockrate;
    let harsh = (bps.mergeset_size_limit * (bps.merge_depth + 1)) as u128 * peak;
    assert!(harsh > margin, "the natural margin alone does not cover this case");
    // Ending the table after 10,000 periods (about 19,000 years), as the inherited table ends, does.
    assert!(harsh * 8 < at[&10_000]);
    println!("margin={margin} harsh={harsh} margin_at_10000={}", at[&10_000]);
}

#[derive(Debug, Default)]
struct Ledger {
    sources: u64,
    paid: u64,
    nominal: u64,
    fees: u64,
    excluded: u64,
    reds: u64,
    max_lag: u64,
    max_lead: u64,
}

impl Ledger {
    fn deviation(&self) -> i128 {
        self.paid as i128 - self.nominal as i128
    }
}

fn context(schedule: TestSchedule, edit: impl Fn(&mut kaspa_consensus_core::config::params::Params)) -> TestContext {
    let config = ConfigBuilder::new(MAINNET_PARAMS).skip_proof_of_work().edit_consensus_params(edit).build();
    let mut ctx = TestContext::new(TestConsensus::new(&config));
    ctx.miner_data = MinerData::new(ScriptPublicKey::new(0, ScriptVec::from_slice(&[0x51])), vec![]);
    ctx.consensus.virtual_processor().coinbase_manager.test_subsidy.set(schedule).unwrap();
    ctx
}

/// Independently recomputes every reward on the current selected chain from headers, colors and
/// fees, compares it with the validated coinbases and the live UTXO set, and checks the bound.
fn audit(ctx: &TestContext, schedule: TestSchedule, fees: &[(Hash, u64)], seeded: u64) -> Ledger {
    let consensus = &ctx.consensus;
    let genesis = consensus.params().genesis.hash;
    let daa = |hash: Hash| consensus.headers_store().get_daa_score(hash).unwrap();
    let fee = |hash: Hash| fees.iter().find(|(h, _)| *h == hash).map_or(0, |(_, fee)| *fee);
    let mut chain = vec![];
    let mut current = consensus.get_sink();
    while current != genesis {
        chain.push(current);
        current = consensus.get_ghostdag_data(current).unwrap().selected_parent;
    }

    let (mut ledger, mut seen, mut lost_fees) = (Ledger::default(), HashSet::new(), 0);
    let mut peak = 0;
    for &block in chain.iter().rev() {
        let ghostdag = consensus.get_ghostdag_data(block).unwrap();
        let excluded = consensus.virtual_processor().daa_excluded_store.get_mergeset_non_daa(block).unwrap();
        let (start, end) = (daa(ghostdag.selected_parent), daa(block));
        let mut expected = 0;
        let mut scores = vec![];
        for (hash, blue) in
            ghostdag.mergeset_blues.iter().map(|h| (*h, true)).chain(ghostdag.mergeset_reds.iter().map(|h| (*h, false)))
        {
            assert!(seen.insert(hash), "a source is merged once per chain");
            ledger.reds += !blue as u64;
            if excluded.contains(&hash) {
                ledger.excluded += (hash != genesis) as u64;
                // Excluded reds still pass their fees on; excluded blues pay nothing.
                if blue {
                    lost_fees += fee(hash)
                } else {
                    expected += fee(hash)
                }
                continue;
            }
            let payload = &consensus.get_block(hash).unwrap().transactions[0].payload;
            let announced = u64::from_le_bytes(payload[8..16].try_into().unwrap());
            assert_eq!(announced, schedule(daa(hash)), "the source announces the price of its own score");
            ledger.paid += announced;
            ledger.sources += 1;
            expected += announced + fee(hash);
            scores.push(daa(hash));
        }
        // Paid sources tile the DAA range exactly; only their prices can differ.
        assert_eq!(scores.len() as u64, end - start);
        scores.sort_unstable();
        for (slot, score) in (start..end).zip(scores) {
            ledger.nominal += schedule(slot);
            ledger.max_lag = ledger.max_lag.max(slot.saturating_sub(score));
            ledger.max_lead = ledger.max_lead.max(score.saturating_sub(slot));
            peak = peak.max(schedule(slot)).max(schedule(score));
        }
        let outputs = &consensus.get_block(block).unwrap().transactions[0].outputs;
        assert_eq!(outputs.iter().map(|o| o.value).sum::<u64>(), expected, "announced equals received");
    }
    assert_eq!(ledger.sources, daa(consensus.get_sink()) - BASE);
    ledger.fees = seen.iter().map(|h| fee(*h)).sum();

    let unspent: u64 = consensus.get_virtual_utxos(None, usize::MAX, false).iter().map(|(_, entry)| entry.amount).sum();
    // Virtual has already accepted its mergeset's transactions; their fees await the next block.
    let pending: u64 = consensus.virtual_stores().read().state.get().unwrap().ghostdag_data.unordered_mergeset().map(fee).sum();
    assert_eq!(unspent + lost_fees + pending, seeded + ledger.paid, "UTXO supply equals issued subsidies");

    let bound = (ledger.max_lag + ledger.max_lead) as i128 * peak as i128;
    assert!(ledger.deviation().abs() <= bound, "{ledger:?} exceeds {bound}");
    ledger
}

/// Parallel blocks across every transition of the curve, with real 10 BPS slot numbering.
#[tokio::test]
async fn parallel_blocks_across_every_transition() {
    // Rows of three start at multiples of three, so each transition falls inside a row.
    const MID: u64 = 16;
    let cases: [(&str, TestSchedule); 5] = [
        ("launch", |d| rate(d - BASE)),
        ("ramp, month 3", |d| rate(3 * T - MID + d - BASE)),
        ("ramp end, month 6", |d| rate(6 * T - MID + d - BASE)),
        ("first reduction, month 23", |d| rate(23 * T - MID + d - BASE)),
        ("compensation end, month 276", |d| rate(276 * T - MID + d - BASE)),
    ];
    for (name, schedule) in cases {
        for k in [124, 1] {
            let mut ctx = context(schedule, |p| p.blockrate.ghostdag_k = k);
            for _ in 0..10 {
                ctx.build_block_template_row(0..3).validate_and_insert_row().await.assert_valid_utxo_tip();
            }
            ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
            let ledger = audit(&ctx, schedule, &[], 0);
            println!("{name}, k={k}: deviation {} units, {ledger:?}", ledger.deviation());
            assert_eq!(ledger.sources, 30);
            assert_eq!(ledger.reds > 0, k == 1);
            // One of the row's three slots is before the transition; all three blocks get its price.
            let step = |month: u64| rate(month * T - 1) as i128 - rate(month * T) as i128;
            match name {
                "first reduction, month 23" => assert_eq!(ledger.deviation(), 2 * step(23)),
                "compensation end, month 276" => assert_eq!(ledger.deviation(), 2 * step(276)),
                _ => assert!((-60..0).contains(&ledger.deviation()), "a rising rate underpays parallel blocks"),
            }
        }
    }
}

/// Blocks mined before the first reduction and withheld: paid at the old price while inside the
/// difficulty window, and not subsidized at all once below it.
#[tokio::test]
async fn withheld_blocks_keep_the_old_price_only_inside_the_window() {
    const BEFORE: u64 = 4;
    let schedule: TestSchedule = |d| rate(23 * T - BEFORE + d - BASE);
    for (delay, subsidized) in [(6, true), (30, false)] {
        let mut ctx = context(schedule, |p| {
            p.difficulty_window_size = 20;
            p.min_difficulty_window_size = 20;
            p.blockrate.difficulty_sample_rate = 1;
        });
        ctx.build_block_template_row(0..1).validate_and_insert_row().await;
        ctx.build_block_template_row(10..13);
        let withheld: Vec<_> = ctx.current_templates.drain(..).map(|t| t.block.to_immutable()).collect();
        for _ in 0..delay {
            ctx.build_block_template_row(0..1).validate_and_insert_row().await;
        }
        for block in &withheld {
            ctx.validate_and_insert_block(block.clone()).await;
        }
        for _ in 0..2 {
            ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        }
        let ledger = audit(&ctx, schedule, &[], 0);
        println!("withheld for {delay}: deviation {} units, {ledger:?}", ledger.deviation());
        assert_eq!(ledger.excluded, if subsidized { 0 } else { 3 });
        let step = (rate(23 * T - 1) - rate(23 * T)) as i128;
        assert_eq!(ledger.deviation(), if subsidized { 3 * step } else { 0 });
    }
}

/// Fees travel separately from issuance, and a reorg reprices nothing: every source keeps its
/// announced subsidy and is paid once on whichever chain is selected.
#[tokio::test]
async fn fees_and_reorg_keep_one_payment_per_source() {
    let schedule: TestSchedule = |d| rate(23 * T - 2 + d - BASE);
    let mut ctx = context(schedule, |p| p.blockrate.coinbase_maturity = 0);
    let params = ctx.consensus.params().clone();
    let script = ctx.miner_data.script_public_key.clone();
    let funding: Vec<_> = (1..=2u8)
        .map(|tag| {
            let entry = UtxoEntry::new(1_000_000, script.clone(), params.genesis.daa_score, false);
            (TransactionOutpoint::new(Hash::from_bytes([tag; 32]), 0), entry)
        })
        .collect();
    seed_test_utxos(&ctx.consensus, &funding);
    let txs = [17, 31].iter().zip(&funding).map(|(fee, (o, e))| vec![fee_transaction(&params, *o, e, *fee, &script)]);
    let row = ctx.build_and_insert_row_with_transactions(std::iter::once(vec![]).chain(txs).collect()).await;
    let fees = [(row[1], 17), (row[2], 31)];
    for _ in 0..2 {
        ctx.build_block_template_row(0..2).validate_and_insert_row().await.assert_valid_utxo_tip();
    }
    let before = audit(&ctx, schedule, &fees, 2_000_000);
    assert_eq!(before.fees, 48);
    let old_sink = ctx.consensus.get_sink();

    // A heavier empty chain from genesis replaces the first one.
    let mut tip = params.genesis.hash;
    for tag in 101..=112u8 {
        let next = Hash::from_bytes([tag; 32]);
        ctx.consensus.add_empty_utxo_valid_block_with_parents(next, vec![tip]).await.unwrap();
        tip = next;
    }
    assert_eq!(ctx.consensus.get_sink(), tip);
    let replaced = audit(&ctx, schedule, &fees, 2_000_000);
    assert_eq!((replaced.fees, replaced.deviation()), (0, 0));

    // The new chain then merges the abandoned blocks: accepted again, paid once, at their own scores.
    ctx.simulated_time = ctx.consensus.get_block(tip).unwrap().header.timestamp + 1;
    ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    assert!(!ctx.consensus.is_chain_block(old_sink).unwrap());
    let merged = audit(&ctx, schedule, &fees, 2_000_000);
    println!("before {before:?}\nreplaced {replaced:?}\nmerged {merged:?}, deviation {}", merged.deviation());
    assert_eq!(merged.fees, 48);
    assert!(merged.sources > replaced.sources + 5);
}
