//! Mainnet subsidy schedule with a six-month slow start (D07).
//!
//! `block_subsidy` is the rule behind `SubsidySchedule::Capped69B`, which no network selects yet.
//! The cumulative functions are its reference, used only by tests and checked against the independent
//! exact-rational testing/fixtures/mainnet_slow_start_reference.py. See
//! docs/product/execution/MAINNET_SLOW_START_PLAN.md.
//!
//! Definitions (atomic units, t in nominal months, T slots per month):
//! C = 6.9e18, M = C/851, k = 4255/4207, F(23n) = C*n/(n+36) with F linear
//! between 23-month boundaries, and
//! V(t) = k*M*(t/5 + t^2/15) for t < 6; k*(F(t) - 12M/5) for 6 <= t < 276;
//! F(t) for t >= 276. The cumulative budget is B(i) = floor(V(i/T)).
//!
//! Each branch is evaluated as one exact fraction C*num/den in Uint256 and
//! rounded down once. With i, T < 2^64: the ramp numerator is below
//! C*2^64*2^66 < 2^193; in the regular branches 23*T*n <= i < 2^64 bounds
//! base < 2^130, 4255*base*C < 2^206 and 4207*den < 2^153. Every step is still
//! checked, and narrowing to u64 is checked against C.
#![cfg_attr(not(test), allow(dead_code))] // The cumulative reference is used by tests only.

use kaspa_consensus_core::config::params::SubsidySchedule;
use kaspa_math::Uint256;

/// 69,000,000,000 coins in atomic units.
pub(crate) const SLOW_START_CAP: u64 = SubsidySchedule::Capped69B.max_supply();
/// Issuance ends after this many 23-month periods, about 19,167 years.
pub(crate) const REWARDED_PERIODS: u64 = 10_000;
const PERIOD_MONTHS: u128 = 23;
const RAMP_END_MONTHS: u128 = 6;
const COMPENSATION_END_MONTHS: u128 = 276;

/// Subsidy of a block whose DAA score is `slot`: the curve's rate per slot, rounded down.
///
/// Summed over every slot once, this stays 247.5 million coins below the cap. Actual rewards can
/// exceed that sum because parallel blocks share a price; the excess is bounded only while paid
/// blocks stay close to their nominal slots. No bound is proven yet for an arbitrary valid DAG,
/// so this function alone does not guarantee the cap (plan section 6). With T < 2^56 every product stays below 2^127:
/// the ramp numerator is under C*15T, its denominator under 2^14*T^2.
pub(crate) fn block_subsidy(slot: u64, slots_per_month: u64) -> u64 {
    let (cap, i, t) = (SLOW_START_CAP as u128, slot as u128, slots_per_month as u128);
    let period = PERIOD_MONTHS * t;
    let n = i / period;
    let subsidy = if i < RAMP_END_MONTHS * t {
        // k*M/T * (1/5 + 2i/(15T))
        cap * (3 * t + 2 * i) / (12_621 * t * t)
    } else if n < REWARDED_PERIODS as u128 {
        // (F(23(n+1)) - F(23n)) / 23T, times k during compensation
        let (k_num, k_den) = if i < COMPENSATION_END_MONTHS * t { (4255, 4207) } else { (1, 1) };
        cap * 36 * k_num / (k_den * period * (n + 36) * (n + 37))
    } else {
        0
    };
    subsidy as u64
}

fn wide(value: u128) -> Uint256 {
    Uint256::from_u128(value)
}

fn mul(a: Uint256, b: Uint256) -> Option<Uint256> {
    let (product, overflow) = a.overflowing_mul(b);
    (!overflow).then_some(product)
}

fn add(a: Uint256, b: Uint256) -> Option<Uint256> {
    let (sum, overflow) = a.overflowing_add(b);
    (!overflow).then_some(sum)
}

fn sub(a: Uint256, b: Uint256) -> Option<Uint256> {
    let (difference, overflow) = a.overflowing_sub(b);
    (!overflow).then_some(difference)
}

/// `B(i) = floor(V(i / T))`. Returns `None` when `slots_per_month == 0` or a
/// checked step fails (unreachable for u64 inputs per the module bound).
pub(crate) fn cumulative_budget(slot_index: u64, slots_per_month: u64) -> Option<u64> {
    if slots_per_month == 0 {
        return None;
    }
    let (i, t) = (slot_index as u128, slots_per_month as u128);
    let cap = wide(SLOW_START_CAP as u128);
    let (numerator, denominator) = if i < RAMP_END_MONTHS * t {
        // k*M*(t/5 + t^2/15) = C*i*(3T + i) / (12621*T^2), since 4255 = 5*851.
        let numerator = mul(mul(cap, wide(i))?, wide(3 * t + i))?;
        (numerator, mul(wide(12_621), mul(wide(t), wide(t))?)?)
    } else {
        let period = PERIOD_MONTHS * t;
        let n = i / period;
        let r = i - n * period;
        // F(i/T) = C*base / den: base = 23T*n*(n+37) + 36r, den = 23T*(n+36)*(n+37).
        let base = add(mul(mul(wide(period), wide(n))?, wide(n + 37))?, wide(36 * r))?;
        let den = mul(mul(wide(period), wide(n + 36))?, wide(n + 37))?;
        if i < COMPENSATION_END_MONTHS * t {
            // k*(F - 12M/5) = (4255*F - 12C) / 4207.
            let scaled = sub(mul(wide(4255), base)?, mul(wide(12), den)?)?;
            (mul(cap, scaled)?, mul(wide(4207), den)?)
        } else {
            (mul(cap, base)?, den)
        }
    };
    let budget = numerator / denominator;
    (budget <= cap).then(|| budget.as_u64())
}

/// Nominal amount of slot `i`: `B(i + 1) - B(i)`.
pub(crate) fn slot_subsidy(slot_index: u64, slots_per_month: u64) -> Option<u64> {
    range_subsidy(slot_index, slot_index.checked_add(1)?, slots_per_month)
}

/// Nominal amount of slots `[start, end)`: `B(end) - B(start)`. A reversed range is refused even where both
/// rounded budgets are equal (the subtraction alone would then return zero).
pub(crate) fn range_subsidy(start: u64, end: u64, slots_per_month: u64) -> Option<u64> {
    if start > end {
        return None;
    }
    cumulative_budget(end, slots_per_month)?.checked_sub(cumulative_budget(start, slots_per_month)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str = include_str!("../../../testing/fixtures/mainnet_slow_start_vectors.json");

    fn vectors() -> serde_json::Value {
        serde_json::from_str(VECTORS).unwrap()
    }

    #[test]
    fn matches_independent_reference_vectors() {
        let data = vectors();
        assert_eq!(data["definitions"]["C"].as_str().unwrap(), SLOW_START_CAP.to_string());
        let rows = data["budgets"].as_array().unwrap();
        assert!(rows.len() > 250);
        for row in rows {
            let t = row[0].as_u64().unwrap();
            let i: u64 = row[1].as_str().unwrap().parse().unwrap();
            let expected: u64 = row[2].as_str().unwrap().parse().unwrap();
            assert_eq!(cumulative_budget(i, t), Some(expected), "T={t} i={i}");
        }
        for row in data["months"].as_array().unwrap() {
            let month = row["month"].as_u64().unwrap();
            let expected: u64 = row["floor_v"].as_str().unwrap().parse().unwrap();
            assert_eq!(cumulative_budget(month, 1), Some(expected), "month {month}");
        }
    }

    #[test]
    fn plan_table_and_boundaries() {
        for (month, expected) in [
            (0, 0),
            (1, 2_186_831_471_357_261),
            (6, 29_522_224_863_323_033),
            (23, 168_932_731_162_348_466),
            (276, SLOW_START_CAP / 4),
            (828, SLOW_START_CAP / 2),
        ] {
            assert_eq!(cumulative_budget(month, 1), Some(expected));
            // Same nominal month at a 10-per-second, 365-day slot rate.
            assert_eq!(cumulative_budget(month * 26_280_000, 26_280_000), Some(expected));
        }
    }

    #[test]
    fn maximum_input_zero_rate_and_tail() {
        assert_eq!(cumulative_budget(1, 0), None);
        assert_eq!(slot_subsidy(u64::MAX, 1), None);
        assert_eq!(range_subsidy(2, 1, 1), None);
        // equal rounded budgets: B(1) = B(2) = 0 when one slot is a negligible fraction of a month
        assert_eq!(cumulative_budget(2, u64::MAX), Some(0));
        assert_eq!(range_subsidy(2, 1, u64::MAX), None);
        assert_eq!(range_subsidy(1, 1, u64::MAX), Some(0));
        for t in [1, 7, 26_298_000, u64::MAX] {
            let max = cumulative_budget(u64::MAX, t).unwrap();
            assert!(max < SLOW_START_CAP);
            assert_eq!(range_subsidy(0, u64::MAX, t), Some(max));
        }
        // T = u64::MAX keeps every finite slot inside the first ramp month.
        assert_eq!(cumulative_budget(u64::MAX, u64::MAX), Some(2_186_831_471_357_261));
        // Tail: amounts reach zero-subsidy slots while the budget stays below C.
        let t = 26_298_000;
        assert_eq!(slot_subsidy(u64::MAX - 1, t), Some(0));
        assert_eq!(slot_subsidy(u64::MAX - 1, 1), Some(0));
        let far = 23 * 100_000 * t;
        assert!(slot_subsidy(far, t).unwrap() > 0);
        assert!(cumulative_budget(far, t).unwrap() < cumulative_budget(u64::MAX, t).unwrap());
    }

    #[test]
    fn boundary_additions_telescope_and_are_monotone() {
        for t in [1u64, 3, 23, 26_280_000] {
            for month in [1u64, 6, 23, 46, 253, 276, 299, 828] {
                let (lo, hi) = (month * t - 1, month * t + 2);
                let parts: u64 = (lo..hi).map(|i| slot_subsidy(i, t).unwrap()).sum();
                assert_eq!(Some(parts), range_subsidy(lo, hi, t), "T={t} month={month}");
            }
        }
        // Exhaustive toy schedule: monotone, telescoping and prefix-bounded by C.
        let t = 3;
        let mut previous = 0;
        let mut total = 0u64;
        for i in 0..=1000 * t {
            let budget = cumulative_budget(i, t).unwrap();
            assert!(budget >= previous && budget <= SLOW_START_CAP);
            if i > 0 {
                total += slot_subsidy(i - 1, t).unwrap();
            }
            assert_eq!(total, budget);
            previous = budget;
        }
    }

    /// Plan section 2 steps 3-4, analysis only (reward reconstruction is not
    /// changed). DAA scores follow consensus/src/processes/difficulty.rs:
    /// selected-parent score plus the DAA merge-set size, which includes the
    /// selected parent but never genesis. Genesis G has score 0; A and B are
    /// parallel children of G (score 0 each); D has selected parent A and merges
    /// B (score 0 + 2 = 2). Pricing each eligible source by its own score pays
    /// slots 0, 0, 2 while the three sources span slots 0, 1, 2: score 0 repeats
    /// and score 1 is skipped, so per-score pricing does not telescope to a
    /// nominal range. virtual_processor/tests/emission.rs measures this on real DAGs.
    #[test]
    fn daa_score_pricing_counterexample() {
        let price = |score: u64, t: u64| slot_subsidy(score, t).unwrap();
        let fixture = [("A", 0u64), ("B", 0), ("D", 2)];
        // T = 1 puts the ramp's rising slots at scores 0-2 (underpayment).
        // T = 1 with an offset of 22 straddles the first reduction (overpayment).
        for (offset, overpays) in [(0u64, false), (22, true)] {
            let paid: u64 = fixture.iter().map(|(_, score)| price(score + offset, 1)).sum();
            let nominal = range_subsidy(offset, 3 + offset, 1).unwrap();
            assert_ne!(paid, nominal, "offset {offset}");
            assert_eq!(paid > nominal, overpays, "offset {offset}");
        }
        // Two parallel sources at one score straddling a rate change: 2x, not x + y.
        let (x, y) = (price(22, 1), price(23, 1));
        assert!(x > y);
        assert_eq!(2 * x - (x + y), x - y);
        assert_eq!(range_subsidy(22, 24, 1), Some(x + y));
        // Same hazard at a realistic slot rate, across the month-23 reduction.
        let t = 26_280_000;
        let (x, y) = (price(23 * t - 1, t), price(23 * t, t));
        assert!(2 * x > x + y);
    }
}
