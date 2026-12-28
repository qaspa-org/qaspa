#!/usr/bin/env python3
"""Independent Testnet bootstrap target/DAA reference (Python standard library only).

This computes arithmetic, not a measured kHeavyHash benchmark or a public performance promise.
pq-testnet-2 starts at the 0.65 MH/s measured on the only miner of the closed network.
pq-testnet-3 keeps the owner's 6 MH/s estimate for ONE shared CPU host; multiple node/miner
processes on that host do not multiply it. No production Rust arithmetic is called.
"""
import argparse
from pathlib import Path
from decimal import Decimal, localcontext
from fractions import Fraction
import json

HASH_SPACE = 1 << 256
TARGET_BPS = 10
MAX_TARGET = (1 << 255) - 1
SAMPLE_RATE = 40
MINIMUM_SAMPLES = 150
FULL_WINDOW_SAMPLES = 661
SAMPLE_INTERVAL_MS = 4_000
# label, samples, spacing in milliseconds, additional gap in the sampled window
DAA_CASES = (
    ("nominal", 150, 4_000, 0),
    ("six-times-slower", 150, 24_000, 0),
    ("half-rate", 150, 8_000, 0),
    ("rounded-fast-spacing", 150, 2_182, 0),
    ("fast-full-window", 661, 400, 0),
    ("one-hour-stall", 661, 4_000, 3_600_000),
)
# hashes per second, compact bits, expected hashes per block, compact bits after each DAA case
STARTS = {
    "pq-testnet-2": dict(rate=650_000, bits=0x1F01021C, work="65000.4131",
                         daa=(0x1F01021C, 0x1F060CA8, 0x1F020438, 0x1F008CCC, 0x1E19CF99, 0x1F026213),
                         status="measured on the only miner of the closed network, 27 December 2026",
                         accounting="sum of the starting miners; measure again before replacing this genesis"),
    "pq-testnet-3": dict(rate=6_000_000, bits=0x1E1BF647, work="600000.1243",
                         daa=(0x1E1BF647, 0x1F00A7C5, 0x1E37EC8E, 0x1E0F40D7, 0x1E02CBD3, 0x1E421790),
                         status="conservative owner estimate; not measured full-PoW throughput",
                         accounting="one physical/shared CPU host; do not multiply by 2-3 processes"),
}


def require(condition, explanation):
    if not condition:
        raise ValueError(explanation)


def target_from_compact(bits):
    exponent, mantissa = bits >> 24, bits & 0x007FFFFF
    require(bits & 0x00800000 == 0 and mantissa != 0, "positive compact target required")
    target = mantissa >> (8 * (3 - exponent)) if exponent <= 3 else mantissa << (8 * (exponent - 3))
    require(0 < target < HASH_SPACE, "target must fit uint256")
    return target


def compact_from_target(target):
    require(0 < target < HASH_SPACE, "target must fit uint256")
    exponent = (target.bit_length() + 7) // 8
    mantissa = target << (8 * (3 - exponent)) if exponent <= 3 else target >> (8 * (exponent - 3))
    if mantissa & 0x00800000:
        exponent += 1
        mantissa >>= 8
    return (exponent << 24) | mantissa


def decimal(value, places=9):
    value = Fraction(value)
    with localcontext() as ctx:
        ctx.prec = 90
        result = Decimal(value.numerator) / Decimal(value.denominator)
        return format(result, f".{places}f")


def daa_bits(start_bits, count, spacing_ms, stall_ms=0):
    # Equal input targets; the minimum-timestamp block is excluded from the average. The remaining count
    # appears in both expected duration and average target. Integer division precedes compact rounding.
    require(count >= MINIMUM_SAMPLES, "a complete minimum sampled window is required")
    measured = (count - 1) * spacing_ms + stall_ms
    target = target_from_compact(start_bits) * max(measured, 1) // ((count - 1) * SAMPLE_INTERVAL_MS)
    return compact_from_target(min(target, MAX_TARGET))


def report(profile="pq-testnet-2"):
    require(profile in STARTS, "unknown profile")
    start = STARTS[profile]
    if profile == "pq-testnet-3":
        fixture = json.loads(Path(__file__).with_name("pq_testnet3.json").read_bytes())
        require(fixture["profile"] == profile and fixture["bits"] == start["bits"], "wrong qualification genesis")
        genesis = fixture["genesis_hash"]
    else:
        genesis = "9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0"
    requested_target = HASH_SPACE * TARGET_BPS // start["rate"] - 1
    bits = compact_from_target(requested_target)
    require(bits == start["bits"], "fixed bootstrap compact vector changed")
    target = target_from_compact(bits)
    require(target <= requested_target, "compact encoding must round the target downward")
    require(compact_from_target(target) == bits, "compact representation is not canonical")
    expected_work = Fraction(HASH_SPACE, target + 1)
    require(decimal(expected_work, 4) == start["work"], "unexpected effective work")
    cases = []
    for (label, count, spacing, stall), expected in zip(DAA_CASES, start["daa"], strict=True):
        actual = daa_bits(bits, count, spacing, stall)
        require(actual == expected, f"{label}: {actual:#010x} != {expected:#010x}")
        cases.append(dict(label=label, samples=count, spacing_ms=spacing, stall_ms=stall,
                          elapsed_ms=(count - 1) * spacing + stall, input_bits=f"{bits:#010x}",
                          output_bits=f"{actual:#010x}"))
    sensitivity = []
    for rate_mh in ("0.55", "0.65", "1", "2", "3", "6", "11", "60"):
        rate = Fraction(rate_mh) * 1_000_000
        seconds_per_block = expected_work / rate
        sensitivity.append(dict(shared_host_mh_per_second=rate_mh,
                                expected_blocks_per_second=decimal(1 / seconds_per_block),
                                expected_seconds_per_block=decimal(seconds_per_block),
                                nominal_6000_blocks_seconds=decimal(seconds_per_block * 6_000, 3),
                                nominal_1000_daa_seconds=decimal(seconds_per_block * 1_000, 3)))
    return dict(
        schema="qaspa.pq-testnet-startup-reference.v1", profile=profile,
        genesis_hash=genesis,
        owner_input=dict(shared_host_hashes_per_second=start["rate"], nominal_bps=TARGET_BPS,
                        status=start["status"], accounting=start["accounting"]),
        target_formula=f"floor(2^256 * 10 / {start['rate']}) - 1, then standard compact downward rounding",
        requested_target_hex=f"{requested_target:064x}", effective_target_hex=f"{target:064x}",
        compact_bits=f"{bits:#010x}", expected_hashes_per_block=decimal(expected_work),
        compact_work_integer=HASH_SPACE // (target + 1),
        initial_window=dict(sample_rate=SAMPLE_RATE, minimum_samples=MINIMUM_SAMPLES,
                            full_window_samples=FULL_WINDOW_SAMPLES, nominal_minimum_blocks=6_000,
                            empty_window="genesis bits", fewer_than_150_samples="selected-parent bits",
                            caveat="6000 is 150*40, a nominal startup estimate; DAG/window inclusion edges can differ"),
        daa_component_vectors=cases, sensitivity=sensitivity,
        limitations=["arithmetic reference; not live network timing or PoW benchmark",
                     "sensitivity holds the starting target fixed until DAA responds",
                     "actual time is stochastic and includes propagation/validation/host contention",
                     "1000 DAA is a consensus maturity boundary, not a wall-clock confirmation promise"],
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--profile", choices=("pq-testnet-2", "pq-testnet-3"), default="pq-testnet-2")
    print(json.dumps(report(parser.parse_args().profile), indent=2, sort_keys=True))
