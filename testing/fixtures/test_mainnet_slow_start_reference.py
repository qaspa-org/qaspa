"""Checks of the exact-rational Mainnet slow-start reference (proposal only, no activation).

    python3 -m unittest discover -s testing/fixtures -p test_mainnet_slow_start_reference.py -v
"""
from fractions import Fraction
import json
import unittest

import mainnet_slow_start_reference as ref
from mainnet_slow_start_reference import C, M, K, budget, regular, slot_amount, variant, variant_rate

# Plan section 1 table: floor(V) in atomic units.
PLAN_TABLE = {
    0: 0,
    1: 2186831471357261,
    6: 29522224863323033,
    23: 168932731162348466,
    276: 1725000000000000000,
    828: 3450000000000000000,
}
UNITS_PER_MILLION_COINS = 10**6 * ref.UNITS_PER_COIN
EPS = Fraction(1, 10**12)  # months; used only to probe one-sided limits


class PlanTableTest(unittest.TestCase):
    def test_table_reproduces_exactly(self):
        for month, expected in PLAN_TABLE.items():
            self.assertEqual(int(variant(month) // 1), expected, month)

    def test_constants(self):
        self.assertEqual(C, 6_900_000_000_000_000_000)
        self.assertEqual(K, Fraction(4255, 4207))
        self.assertEqual(K * (Fraction(C, 4) - Fraction(12, 5) * M), Fraction(C, 4))

    def test_regular_boundaries(self):
        for n in range(0, 40):
            self.assertEqual(regular(23 * n), Fraction(C * n, n + 36))

    def test_no_ramp_control(self):
        # Without a ramp, month six has issued 6M (about 486.486 million coins).
        self.assertEqual(regular(6), 6 * M)
        self.assertEqual(int(regular(6) // 1), 48648648648648648)
        self.assertLess(variant(6), regular(6))
        self.assertEqual(variant(6), Fraction(36, 10) * K * M)
        self.assertEqual(int(regular(276) // 1), PLAN_TABLE[276])
        for t in [Fraction(1, 2), 6, 23, 100, 275]:
            self.assertLess(variant(t), regular(t), t)
        for t in [276, 300, 828, 10_000]:
            self.assertEqual(variant(t), regular(t), t)


class TransitionTest(unittest.TestCase):
    def test_month_six_value_and_rate_are_continuous(self):
        self.assertEqual(K * M * (Fraction(6, 5) + Fraction(36, 15)), K * (regular(6) - Fraction(12, 5) * M))
        self.assertEqual(variant_rate(6, "-"), variant_rate(6, "+"))
        self.assertEqual(variant_rate(6, "+"), K * M)
        # About 82.006180 million coins per month, both sides.
        self.assertEqual(round(K * M / UNITS_PER_MILLION_COINS, 6), Fraction(82006180, 10**6))
        self.assertEqual(variant_rate(0, "+"), K * M / 5)
        self.assertLess(abs(variant(6) - variant(6 - EPS)), K * M * 2 * EPS)

    def test_every_23_month_step_through_276_and_828(self):
        for month in list(range(23, 277, 23)) + [828]:
            left, right = variant(month - EPS), variant(month + EPS)
            self.assertLess(left, variant(month), month)
            self.assertLess(variant(month), right, month)
            self.assertLess(right - left, K * M * 2 * EPS, month)  # no jump in value
            self.assertLess(variant_rate(month, "+"), variant_rate(month, "-"), month)

    def test_first_reduction_is_one_nineteenth(self):
        self.assertEqual(1 - variant_rate(23, "+") / variant_rate(23, "-"), Fraction(1, 19))
        self.assertEqual(1 - (regular(24) - regular(23)) / (regular(23) - regular(22)), Fraction(1, 19))

    def test_compensation_ends_at_276(self):
        self.assertEqual(variant(276), regular(276))
        self.assertEqual(variant(276), Fraction(C, 4))
        # Multiplier ends together with the normal reduction at month 276.
        self.assertEqual(variant_rate(276, "-"), K * (regular(276) - regular(275)))
        self.assertEqual(variant_rate(276, "+"), regular(277) - regular(276))


class BudgetTest(unittest.TestCase):
    def test_monotone_telescoping_and_bounded_toy_schedules(self):
        for t in [1, 2, 3, 7, 23]:
            horizon = 900 * t
            b = [budget(i, t) for i in range(horizon + 1)]
            self.assertEqual(b[0], 0)
            amounts = [b[i + 1] - b[i] for i in range(horizon)]
            self.assertTrue(all(a >= 0 for a in amounts), t)
            self.assertTrue(all(x <= C for x in b), t)
            for start, end in [(0, horizon), (5 * t, 7 * t + 1), (22 * t, 24 * t), (275 * t, 277 * t)]:
                self.assertEqual(sum(amounts[start:end]), b[end] - b[start])
            self.assertEqual(slot_amount(6 * t - 1, t), b[6 * t] - b[6 * t - 1])

    def test_slot_amount_rises_during_ramp_and_falls_at_reductions(self):
        t = 23
        ramp = [slot_amount(i, t) for i in range(6 * t)]
        self.assertEqual(ramp, sorted(ramp))
        self.assertGreater(slot_amount(23 * t - 1, t), slot_amount(23 * t, t))

    def test_tail_stays_below_cap(self):
        for i in [10**9, 2**63, 2**64 - 1]:
            self.assertLess(budget(i, 1), C)
        self.assertEqual(budget(0, 1), 0)
        with self.assertRaises(ValueError):
            budget(1, 0)

    def test_vector_file_matches_reference(self):
        data = json.loads(ref.VECTORS.read_text())
        self.assertEqual(data, ref.generate())
        for row in data["months"]:
            self.assertEqual(int(row["floor_v"]), PLAN_TABLE[row["month"]])
        self.assertEqual(data["definitions"]["C"], str(C))
        for t, i, b in data["budgets"]:
            self.assertEqual(budget(int(i), t), int(b))


if __name__ == "__main__":
    unittest.main()
