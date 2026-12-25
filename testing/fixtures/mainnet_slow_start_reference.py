#!/usr/bin/env python3
"""Independent exact-rational reference for the proposed Mainnet slow start.

Source: docs/product/execution/MAINNET_SLOW_START_PLAN.md, sections 1 and 2
(revision 4b6067348a046e38fe7ffcd833143e329be955ec). Engineering proposal
only: nothing here is approved, activated or bound to a network profile.

Uses only the Python standard library and fractions.Fraction. It evaluates the
plan's definitions literally (C, M, k, piecewise-linear F and the three-part V)
and never reads or calls the Rust implementation. All amounts are atomic units
(1 coin = 100,000,000 units); t is elapsed nominal months.

    python3 testing/fixtures/mainnet_slow_start_reference.py            # check vectors
    python3 testing/fixtures/mainnet_slow_start_reference.py --regenerate
"""
from fractions import Fraction
import json
from pathlib import Path
import sys

UNITS_PER_COIN = 100_000_000
C = 69_000_000_000 * UNITS_PER_COIN  # cap in atomic units
M = Fraction(C, 851)  # original first-period monthly rate
K = Fraction(C, 4) / (Fraction(C, 4) - Fraction(12, 5) * M)
PERIOD = 23  # months per regular period
RAMP_END = 6  # months
COMPENSATION_END = 276  # month 23 * 12 (year 23)
VECTORS = Path(__file__).with_name("mainnet_slow_start_vectors.json")
SOURCE = "docs/product/execution/MAINNET_SLOW_START_PLAN.md@4b6067348a046e38fe7ffcd833143e329be955ec sections 1-2"

assert K == Fraction(4255, 4207)


def _f_boundary(n):
    return Fraction(C * n, n + 36)


def regular(t):
    """F(t): regular cumulative subsidy, linear between 23-month boundaries."""
    t = Fraction(t)
    if t < 0:
        raise ValueError("t must be non-negative")
    n = t.numerator // (t.denominator * PERIOD)
    lo, hi = _f_boundary(n), _f_boundary(n + 1)
    return lo + (hi - lo) * (t - PERIOD * n) / PERIOD


def variant(t):
    """V(t): proposed cumulative subsidy before rounding."""
    t = Fraction(t)
    if t < 0:
        raise ValueError("t must be non-negative")
    if t < RAMP_END:
        return K * M * (t / 5 + t * t / 15)
    if t < COMPENSATION_END:
        return K * (regular(t) - Fraction(12, 5) * M)
    return regular(t)


def variant_rate(t, side):
    """dV/dt from the left ("-") or right ("+") of t, in units per month."""
    t = Fraction(t)
    if t < RAMP_END or (t == RAMP_END and side == "-"):
        return K * M * (Fraction(1, 5) + 2 * t / 15)
    n = t.numerator // (t.denominator * PERIOD)
    if side == "-" and t == PERIOD * n and n > 0:
        n -= 1
    slope = (_f_boundary(n + 1) - _f_boundary(n)) / PERIOD
    return K * slope if t < COMPENSATION_END or (t == COMPENSATION_END and side == "-") else slope


def budget(i, slots_per_month, curve=variant):
    """B(i) = floor(curve(i / T)): cumulative nominal budget at slot index i."""
    if slots_per_month <= 0 or i < 0:
        raise ValueError("need T > 0 and i >= 0")
    return int(curve(Fraction(i, slots_per_month)) // 1)


def slot_amount(i, slots_per_month, curve=variant):
    return budget(i + 1, slots_per_month, curve) - budget(i, slots_per_month, curve)


U64_MAX = 2**64 - 1
# 1 (monthly), 7 (odd), 23, and 10 blocks/s for 365-day (2,628,000 s) and
# inherited (2,629,800 s) months. The slot rate is not an approved parameter.
SLOTS_PER_MONTH = [1, 7, 23, 26_280_000, 26_298_000]
TRANSITION_MONTHS = [1, 6] + list(range(23, 277, 23)) + [828, 23 * 1000, 23 * 100_000]


def vector_indices(slots_per_month):
    t = slots_per_month
    out = {0, 1, 2, U64_MAX - 1, U64_MAX}
    for month in TRANSITION_MONTHS:
        for delta in (-1, 0, 1):
            if 0 <= month * t + delta <= U64_MAX:
                out.add(month * t + delta)
    return sorted(out)


def generate():
    budgets = [[t, str(i), str(budget(i, t))] for t in SLOTS_PER_MONTH for i in vector_indices(t)]
    return {
        "schema": "qaspa.mainnet-slow-start-reference.v1",
        "status": "engineering proposal; not approved, not activated, not bound to any profile",
        "source": SOURCE,
        "generator": "testing/fixtures/mainnet_slow_start_reference.py (fractions.Fraction, standard library only)",
        "units": "atomic units (1 coin = 100000000); u64 values are unsigned decimal strings",
        "budget_columns": ["slots_per_month", "slot_index", "budget"],
        "definitions": {
            "C": str(C),
            "M": "C/851",
            "k": "4255/4207",
            "F": "F(23n) = C*n/(n+36), linear between adjacent 23-month boundaries",
            "V": "t<6: k*M*(t/5+t^2/15); 6<=t<276: k*(F(t)-12M/5); t>=276: F(t)",
            "B": "B(i) = floor(V(i/T)) for T slots per nominal month",
        },
        "months": [
            {"month": m, "floor_v": str(int(variant(m) // 1)), "floor_f": str(int(regular(m) // 1))}
            for m in [0, 1, 6, 23, 276, 828]
        ],
        "budgets": budgets,
    }


def main(argv):
    data = generate()
    rows = data.pop("budgets")
    text = json.dumps(data, indent=1)[:-2] + ',\n "budgets": [\n'
    text += ",\n".join("  " + json.dumps(row) for row in rows) + "\n ]\n}\n"
    data["budgets"] = rows
    if "--regenerate" in argv:
        VECTORS.write_text(text)
        print(f"wrote {VECTORS.name}: {len(data['budgets'])} budget vectors")
        return 0
    if VECTORS.read_text() != text:
        print(f"{VECTORS.name} differs from the reference; review before regenerating", file=sys.stderr)
        return 1
    print(f"{VECTORS.name} matches: {len(data['budgets'])} budget vectors")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
