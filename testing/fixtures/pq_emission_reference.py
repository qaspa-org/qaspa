#!/usr/bin/env python3
"""Independent integer reference for the PQ deflationary schedule.

Reads only the literal monthly subsidy table and the selected profile's
parameter declarations. It deliberately does not call calc_block_subsidy().
This computes a nominal schedule, not accepted or spendable chain supply.
"""
import argparse
import json
from pathlib import Path
import re

if not __debug__:
    raise SystemExit("Run without -O: source and golden checks use assertions")

ROOT = Path(__file__).resolve().parents[2]
COINBASE = (ROOT / "consensus/src/processes/coinbase.rs").read_text()
PARAMS = (ROOT / "consensus/core/src/config/params.rs").read_text()

def require(pattern, text, label):
    match = re.search(pattern, text, re.S)
    assert match is not None, f"{label} source contract changed"
    return match.group(1)

seconds_per_month = int(require(r"const SECONDS_PER_MONTH: u64 = (\d+);", COINBASE, "seconds/month"))
table_body = require(
    r"const SUBSIDY_BY_MONTH_TABLE: \[u64; 426\] = \[(.*?)\];",
    COINBASE,
    "monthly subsidy table",
)
table = [int(value) for value in re.findall(r"\b\d+\b", table_body)]
assert len(table) == 426, f"expected 426 table entries, got {len(table)}"
assert table[0] == 44_000_000_000 and table[424] > 0 and table[425] == 0
assert all(left >= right for left, right in zip(table, table[1:])), "subsidy table must be non-increasing"

devnet = require(r"pub const DEVNET_PARAMS: Params = Params \{(.*?)\n\};", PARAMS, "DEVNET_PARAMS")
assert re.search(r"\bdeflationary_phase_daa_score:\s*0\s*,", devnet)
assert re.search(r"\bpre_deflationary_phase_base_subsidy:\s*50000000000\s*,", devnet)
assert re.search(r"\bblockrate:\s*BlockrateParams::new::<10>\(\)", devnet)
assert re.search(r"\bpre_crescendo_target_time_per_block:\s*1000\s*,", devnet)
assert re.search(r"\bcrescendo_activation:\s*ForkActivation::always\(\)", devnet)

parser = argparse.ArgumentParser()
parser.add_argument("--profile", choices=("pq-devnet-1", "pq-testnet-3"), default="pq-devnet-1")
selected = parser.parse_args().profile
if selected == "pq-devnet-1":
    profile = require(r"pub fn pq_devnet_params\(\) -> Params \{(.*?)\n\}", PARAMS, "pq_devnet_params")
    assert "params.genesis = super::genesis::pq_devnet_genesis();" in profile
    assert "params.pq_chain_id = Some(super::genesis::PQ_DEVNET_CHAIN_ID);" in profile
    assert "params.blockrate.coinbase_maturity = 10;" in profile
else:
    constructor = require(r"pub fn pq_testnet3_params\(\) -> Params \{(.*?)\n\}", PARAMS, "pq_testnet3_params")
    assert "pq_testnet_rules(PqProfile::Testnet3, super::genesis::pq_testnet3_genesis())" in constructor
    profile = require(r"fn pq_testnet_rules\(.*?\) -> Params \{(.*?)\n\}", PARAMS, "pq_testnet_rules")
    assert "params.blockrate = BlockrateParams::new::<10>();" in profile
    assert "params.crescendo_activation = ForkActivation::always();" in profile
    assert "coinbase_maturity =" not in profile and "deflationary_phase_daa_score =" not in profile
assert "let mut params = DEVNET_PARAMS;" in profile
assert "params.skip_proof_of_work = false;" in profile
assert "params.mldsa_master_activation = ForkActivation::never();" in profile

# Confirm the runtime calculation path that this independent reference models.
assert "SUBSIDY_BY_MONTH_TABLE[i].div_ceil(bps_history.after())" in COINBASE
assert "(daa_score - self.deflationary_phase_daa_score) / self.bps_history.after()" in COINBASE
assert "seconds_since_deflationary_phase_started / SECONDS_PER_MONTH" in COINBASE
assert "subsidy_table[subsidy_month.min(subsidy_table.len() - 1)]" in COINBASE

# pq-devnet inherits DEVNET's always-active 10 BPS schedule. The runtime
# table divides each 1-BPS entry by 10 with integer ceiling.
bps = 10
month_daa = seconds_per_month * bps
per_block = [(value + bps - 1) // bps for value in table]
total = sum(value * month_daa for value in per_block)
one_bps_total = sum(value * seconds_per_month for value in table)
rounding_delta = total - one_bps_total
first_zero_month = next(index for index, value in enumerate(table) if value == 0)
last_positive_month = first_zero_month - 1
first_reward = per_block[0]
first_zero_daa = first_zero_month * month_daa

assert seconds_per_month == 2_629_800
assert month_daa == 26_298_000
assert first_reward == 4_400_000_000
assert last_positive_month == 424 and first_zero_month == 425
assert first_zero_daa == 11_176_650_000
assert total == 2_061_644_244_967_998_000
assert rounding_delta == 5_172_816_600

# Finite, independently calculated boundary witnesses for comparison with the
# actual selected-profile CoinbaseManager. DAA counts are not wall-clock time.
# Keep terminal and u64-boundary samples: no unbounded per-block supply loop.
boundary_scores = sorted({
    0, 1,
    month_daa - 1, month_daa, month_daa + 1,
    12 * month_daa - 1, 12 * month_daa,
    last_positive_month * month_daa - 1, last_positive_month * month_daa,
    first_zero_daa - 1, first_zero_daa, first_zero_daa + 1,
    (1 << 64) - 1,
})
boundary_samples = [{
    "daa_score": str(score),
    "subsidy_atoms": str(per_block[min(score // month_daa, len(per_block) - 1)]),
} for score in boundary_scores]
assert boundary_samples[3] == {"daa_score": "26298000", "subsidy_atoms": "4153046976"}
assert boundary_samples[-4:] == [
    {"daa_score": "11176649999", "subsidy_atoms": "1"},
    {"daa_score": "11176650000", "subsidy_atoms": "0"},
    {"daa_score": "11176650001", "subsidy_atoms": "0"},
    {"daa_score": "18446744073709551615", "subsidy_atoms": "0"},
]
assert 0 <= total <= (1 << 64) - 1, "nominal sum must fit the declared atomic representation"

print(json.dumps({
    "profile": selected,
    "source": "literal SUBSIDY_BY_MONTH_TABLE; independent integer arithmetic",
    "bps": bps,
    "seconds_per_month": seconds_per_month,
    "daa_units_per_month": month_daa,
    "table_entries": len(table),
    "first_per_block_reward_atoms": first_reward,
    "last_positive_month": last_positive_month,
    "first_zero_month": first_zero_month,
    "first_zero_daa": first_zero_daa,
    "nominal_schedule_sum_atoms": total,
    "one_bps_scaled_sum_atoms": one_bps_total,
    "ceil_rounding_delta_atoms": rounding_delta,
    "boundary_samples": boundary_samples,
    "boundary_integer_encoding": "decimal strings for exact interchange; unsigned 64-bit DAA input",
    "scope": "nominal table-slot arithmetic only; not accepted/spendable supply, DAG rewards, or public emission policy",
}, indent=2, sort_keys=True))
